//! Uploaded models that stay resident between scenes.
use super::{ModelKey, UploadedModel, uploads::Uploader};
use crate::loader::{
    lod::StaticLodAsset,
    models::{ModelResources, Skin},
    store::{Cache, IDLE_BYTES, Inputs},
};
use crate::runtime::{StandaloneRuntime, Upcoming};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Weak, mpsc::TryRecvError},
};
use voxy_assets::AssetLocations;
use voxy_render::SceneRenderer;

/// What an upload was made from. Simulation and drawing must share one decoded
/// skin, so a newly decoded one never pairs with an older upload.
#[derive(Debug, Default)]
pub(super) struct Origin {
    /// Asset ids are only names; another project may bind one elsewhere.
    source: String,
    skin: Weak<Skin>,
    lod: Weak<StaticLodAsset>,
}

impl Origin {
    fn current(assets: &AssetLocations, models: &ModelResources, (asset, _): &ModelKey) -> Self {
        let weak = |skin: Option<&Arc<Skin>>| skin.map_or_else(Weak::new, Arc::downgrade);
        Self {
            source: assets
                .source(&voxy_assets::AssetId(asset.clone()))
                .map(|source| source.as_str().to_owned())
                .unwrap_or_default(),
            skin: weak(models.get(asset)),
            lod: models
                .static_lod(asset)
                .map_or_else(Weak::new, Arc::downgrade),
        }
    }

    /// False once the decoded resource is gone: no later scene can match it.
    fn reusable(&self) -> bool {
        fn held<T>(weak: &Weak<T>) -> bool {
            weak.ptr_eq(&Weak::new()) || weak.strong_count() > 0
        }
        held(&self.skin) && held(&self.lod)
    }

    fn matches(&self, other: &Self) -> bool {
        self.source == other.source && self.skin.ptr_eq(&other.skin) && self.lod.ptr_eq(&other.lod)
    }
}

/// Idle models live outside the drawn set, so level-of-detail budgets and
/// choices see exactly the current scene.
#[derive(Debug, Default)]
pub(super) struct Residency {
    active: BTreeMap<ModelKey, (Origin, Inputs)>,
    idle: Cache<ModelKey, (UploadedModel, Origin)>,
    uploader: Option<Uploader>,
    /// Prepared scenes that already had their turn.
    seen: Vec<Weak<Upcoming>>,
    /// Models a scene had to upload inside its first frame.
    #[cfg(test)]
    uploads: usize,
}

impl Residency {
    /// Make `models` hold exactly `keys`, uploading only what is not resident.
    pub(super) fn switch(
        &mut self,
        models: &mut BTreeMap<ModelKey, UploadedModel>,
        keys: BTreeSet<ModelKey>,
        runtime: &StandaloneRuntime,
        renderer: &SceneRenderer,
        queue: &wgpu::Queue,
    ) -> Result<(), String> {
        self.settle(&runtime.project.active_scene_path);
        for (key, mut model) in std::mem::take(models) {
            let Some((origin, inputs)) = self.active.remove(&key) else {
                continue;
            };
            model.release_lod_levels();
            let bytes = model.resident_bytes();
            self.idle.insert(key, (model, origin), inputs, bytes);
        }
        self.active.clear();
        self.idle.begin_scene();
        let provider = &runtime.project.provider;
        let mut missing = Vec::new();
        for key in keys {
            let wanted = Origin::current(&runtime.project.assets, &runtime.models, &key);
            match self.idle.take(&key, provider) {
                Some(((model, origin), inputs)) if origin.matches(&wanted) => {
                    self.active.insert(key.clone(), (origin, inputs));
                    models.insert(key, model);
                }
                _ => missing.push((key, wanted)),
            }
        }
        // Free memory before the uploads that may need it. The loader's own
        // budget governs decoded data, so never keep it alive from here.
        self.idle.retain(|(_, origin)| origin.reusable());
        self.idle.trim(IDLE_BYTES);
        #[cfg(test)]
        {
            self.uploads += missing.len();
        }
        for (key, origin) in missing {
            let upload = || {
                let assets = &runtime.project.assets;
                Self::upload(provider, assets, &runtime.models, &key, renderer, queue)
            };
            let (model, inputs) = match upload() {
                Err(_) if !self.idle.is_empty() => {
                    // Models nobody draws must never cost the scene an upload.
                    self.idle.clear();
                    upload()?
                }
                result => result?,
            };
            self.active.insert(key.clone(), (origin, inputs));
            models.insert(key, model);
        }
        Ok(())
    }

    /// Upload the models of prepared scenes while the current one runs.
    pub(super) fn prepare(
        &mut self,
        models: &BTreeMap<ModelKey, UploadedModel>,
        runtime: &StandaloneRuntime,
        renderer: &SceneRenderer,
        queue: &wgpu::Queue,
    ) {
        self.collect(models, false);
        // GL contexts belong to one thread at a time.
        if self.uploader.is_some() || renderer.device().adapter_info().backend == wgpu::Backend::Gl
        {
            return;
        }
        let seen = |upcoming: &Arc<Upcoming>| {
            let weak = Arc::downgrade(upcoming);
            self.seen.iter().any(|seen| seen.ptr_eq(&weak))
        };
        let Some(upcoming) = runtime.upcoming().find(|next| !seen(next)).cloned() else {
            return;
        };
        self.seen.push(Arc::downgrade(&upcoming));
        let assets = &runtime.project.assets;
        let missing: Vec<_> = upcoming
            .keys
            .iter()
            .map(|key| (key.clone(), Origin::current(assets, &upcoming.models, key)))
            .filter(|(key, wanted)| {
                let active = self.active.get(key).map(|(origin, _)| origin);
                let idle = self.idle.peek(key).map(|(_, origin)| origin);
                !active.or(idle).is_some_and(|origin| origin.matches(wanted))
            })
            .collect();
        if missing.is_empty() {
            return;
        }
        self.uploader = Uploader::spawn(
            upcoming,
            missing,
            runtime.project.provider.clone(),
            assets.clone(),
            renderer.upload_handle(),
            queue.clone(),
        );
    }

    /// Before entering `scene`: its uploads under way finish sooner than new
    /// ones would. Uploads for another scene stop after the current model.
    fn settle(&mut self, scene: &str) {
        let wanted = self.uploader.as_ref().is_some_and(|u| u.scene == scene);
        self.collect(&BTreeMap::new(), wanted);
        if let Some(uploader) = &self.uploader {
            uploader.cancel();
        }
        self.seen.clear();
    }

    fn collect(&mut self, active: &BTreeMap<ModelKey, UploadedModel>, wait: bool) {
        while let Some(uploader) = &self.uploader {
            match uploader.next(wait) {
                Ok(done) if active.contains_key(&done.key) || !done.origin.reusable() => {}
                Ok(done) => {
                    let bytes = done.model.resident_bytes();
                    let value = (done.model, done.origin);
                    self.idle.insert_idle(done.key, value, done.inputs, bytes);
                    // Entering a scene picks its models first and trims then.
                    if !wait {
                        self.idle.trim(IDLE_BYTES);
                    }
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => self.uploader = None,
            }
        }
    }

    #[cfg(test)]
    pub(super) fn idle(&self) -> usize {
        self.idle.len()
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        OffscreenRenderer, UploadedGeometry,
        fog::tests::{VIEWPORT, cast_shadows, frame, project, start},
    };
    use super::*;
    use voxy_render::scene_pipelines_compiled;

    #[test]
    fn an_origin_dies_with_its_decoded_resource() {
        assert!(Origin::default().reusable());
        let skin = Arc::new(Skin {
            asset: crate::loader::lod::test_support::skinned_fixture().0,
            images: Vec::new(),
            skinned_lod: None,
        });
        let origin = Origin {
            skin: Arc::downgrade(&skin),
            ..Origin::default()
        };
        assert!(origin.reusable());
        drop(skin);
        assert!(!origin.reusable());
    }

    fn geometry(target: &OffscreenRenderer) -> BTreeMap<ModelKey, usize> {
        let models = &target.graphics().models;
        models
            .iter()
            .filter_map(|(key, model)| match &model.parts.first()?.geometry {
                UploadedGeometry::Single(mesh) => Some((key.clone(), Arc::as_ptr(mesh) as usize)),
                UploadedGeometry::Lod { .. } => None,
            })
            .collect()
    }

    fn enter(runtime: &mut StandaloneRuntime, scene: &str, shadows: bool) {
        runtime.transition_to_scene(scene).unwrap();
        if shadows {
            cast_shadows(runtime);
        }
        // Direct shadows need a receiver, and this project authors none.
        let graph = &mut runtime.project.loaded.graph;
        let materials: Vec<_> = graph
            .components::<crate::loader::StandaloneMaterial>()
            .map(|(node, material)| (node, *material))
            .collect();
        for (node, mut material) in materials {
            material.lit = true;
            graph.insert_component(node, material).unwrap();
        }
    }

    #[test]
    #[ignore = "requires a real GPU adapter"]
    fn scene_changes_compile_nothing_and_reuse_uploads_with_identical_frames() {
        let mut runtime = start(&project());
        // Build in the plain scene: fog and shadows first appear later.
        enter(&mut runtime, "aftermath.scene.json", false);
        let mut target = OffscreenRenderer::create_for_test(&mut runtime, VIEWPORT).unwrap();
        frame(&mut target, &mut runtime);
        let mut seen: BTreeMap<ModelKey, usize> = geometry(&target);
        let mut images = BTreeMap::new();
        let mut reused = 0;
        for (scene, shadows) in [
            ("main.scene.json", true),
            ("aftermath.scene.json", true),
            ("main.scene.json", false),
            ("aftermath.scene.json", false),
            ("main.scene.json", true),
            ("aftermath.scene.json", true),
        ] {
            enter(&mut runtime, scene, shadows);
            // Creating a renderer also refreshes the UI snapshot both draw from.
            let mut fresh = OffscreenRenderer::create_for_test(&mut runtime, VIEWPORT).unwrap();
            let before = scene_pipelines_compiled();
            let image = frame(&mut target, &mut runtime);
            assert_eq!(scene_pipelines_compiled(), before, "compiled in {scene}");
            assert_eq!(image, frame(&mut fresh, &mut runtime), "{scene} {shadows}");
            assert_eq!(
                target.graphics().shadow.map.is_some(),
                shadows && scene != "main.scene.json"
            );
            let fog = target.graphics().fog.as_ref().unwrap();
            assert_eq!(fog.holds_shadow(), shadows && scene == "main.scene.json");
            let first = *images.entry((scene, shadows)).or_insert(image);
            assert_eq!(first, image, "revisited {scene} {shadows}");
            for (key, mesh) in geometry(&target) {
                if let Some(old) = seen.insert(key.clone(), mesh) {
                    assert_eq!(old, mesh, "uploaded {key:?} twice");
                    reused += 1;
                }
            }
        }
        assert!(reused > 0);
        assert_eq!(images.len(), 4);
        for scene in ["main.scene.json", "aftermath.scene.json"] {
            assert_ne!(images[&(scene, true)], images[&(scene, false)], "{scene}");
        }
    }

    #[test]
    #[ignore = "requires a real GPU adapter"]
    fn a_prepared_scene_draws_what_was_uploaded_ahead_with_identical_frames() {
        for wait in [true, false] {
            let mut runtime = start(&project());
            let mut target = OffscreenRenderer::create_for_test(&mut runtime, VIEWPORT).unwrap();
            for scene in ["aftermath.scene.json", "main.scene.json"] {
                runtime.finish_preparation();
                frame(&mut target, &mut runtime);
                if wait {
                    while target.graphics().residency.uploader.is_some() {
                        let graphics = target.graphics_mut();
                        graphics.residency.collect(&graphics.models, true);
                        frame(&mut target, &mut runtime);
                    }
                }
                let ahead: BTreeSet<_> = target.graphics().residency.idle.keys().cloned().collect();
                runtime.transition_to_scene(scene).unwrap();
                let keys = crate::render::model_keys(&runtime.project.loaded.graph);
                let mut fresh = OffscreenRenderer::create_for_test(&mut runtime, VIEWPORT).unwrap();
                let shown = geometry(&target);
                let started = target.graphics().residency.uploads;
                assert_eq!(
                    frame(&mut target, &mut runtime),
                    frame(&mut fresh, &mut runtime)
                );
                assert_eq!(geometry(&target).keys().count(), geometry(&fresh).len());
                if wait {
                    let ready = |key| ahead.contains(key) || shown.contains_key(key);
                    assert!(keys.iter().all(ready), "{scene}: {keys:?} {ahead:?}");
                }
                // Whatever the uploader began, the frame itself uploaded none.
                assert_eq!(target.graphics().residency.uploads, started, "{scene}");
            }
        }
    }

    #[test]
    #[ignore = "requires a real GPU adapter"]
    fn a_restored_session_keeps_programs_and_unchanged_models_with_identical_frames() {
        let root = std::env::temp_dir().join(format!("voxy-restore-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        copy(&project(), &root);
        let registry = crate::loader::build_player_registry().unwrap();
        let project = crate::loader::LoadedPlayerProject::open(&root, &registry).unwrap();
        let mut runtime = StandaloneRuntime::start(registry, project, true).unwrap();
        runtime.target.clone_from(&root);
        let slot = runtime.save_bytes().unwrap();
        // Restore from another scene, as a player often does.
        runtime.transition_to_scene("aftermath.scene.json").unwrap();
        let mut target = OffscreenRenderer::create_for_test(&mut runtime, VIEWPORT).unwrap();
        frame(&mut target, &mut runtime);
        let mut meshes = geometry(&target);
        for round in 0..2 {
            let mut restored = runtime.reloaded_slot_bytes(&slot).unwrap();
            let before = scene_pipelines_compiled();
            target.reload(&runtime, &restored).unwrap();
            assert_eq!(scene_pipelines_compiled(), before, "round {round}");
            let mut fresh = OffscreenRenderer::create_for_test(&mut restored, VIEWPORT).unwrap();
            assert_eq!(
                frame(&mut target, &mut restored),
                frame(&mut fresh, &mut restored)
            );
            for (key, mesh) in geometry(&target) {
                let old = meshes.insert(key.clone(), mesh);
                assert!(round == 0 || old == Some(mesh), "uploaded {key:?} twice");
            }
            runtime = restored;
        }

        // Rebinding an asset id must not bring back what it used to name. The
        // slot then belongs to another project, so restore one saved after it.
        let manifest = std::fs::read_to_string(root.join("assets.json")).unwrap();
        let edited = manifest.replace("models/sandstone.glb", "models/planks-copy.glb");
        assert_ne!(edited, manifest);
        let models = root.join("models");
        std::fs::copy(models.join("planks.glb"), models.join("planks-copy.glb")).unwrap();
        std::fs::write(root.join("assets.json"), edited).unwrap();
        assert!(runtime.reloaded_slot_bytes(&slot).is_err());
        let registry = crate::loader::build_player_registry().unwrap();
        let project = crate::loader::LoadedPlayerProject::open(&root, &registry).unwrap();
        let rebound = StandaloneRuntime::start(registry, project, true).unwrap();
        let slot = rebound.save_bytes().unwrap();
        let before = frame(&mut target, &mut runtime);
        let mut restored = runtime.reloaded_slot_bytes(&slot).unwrap();
        target.reload(&runtime, &restored).unwrap();
        let mut fresh = OffscreenRenderer::create_for_test(&mut restored, VIEWPORT).unwrap();
        let after = frame(&mut target, &mut restored);
        assert_eq!(after, frame(&mut fresh, &mut restored));
        assert_ne!(after, before);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[ignore = "requires a real GPU adapter"]
    fn an_edited_model_is_uploaded_again_and_an_idle_one_may_be_dropped() {
        let root = std::env::temp_dir().join(format!("voxy-residency-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        copy(&project(), &root);
        let mut runtime = start(&root);
        let mut target = OffscreenRenderer::create_for_test(&mut runtime, VIEWPORT).unwrap();
        let original = frame(&mut target, &mut runtime);
        let meshes = geometry(&target);

        let models = root.join("models");
        std::fs::copy(models.join("planks.glb"), models.join("sandstone.glb")).unwrap();
        enter(&mut runtime, "main.scene.json", false);
        let mut fresh = OffscreenRenderer::create_for_test(&mut runtime, VIEWPORT).unwrap();
        let edited = frame(&mut target, &mut runtime);
        assert_eq!(edited, frame(&mut fresh, &mut runtime));
        assert_ne!(edited, original);
        let changed = geometry(&target);
        assert!(changed.iter().any(|(key, mesh)| meshes[key] == *mesh));

        enter(&mut runtime, "aftermath.scene.json", false);
        frame(&mut target, &mut runtime);
        let residency = &mut target.graphics_mut().residency;
        assert!(residency.idle() > 0);
        residency.idle.trim(0);
        assert_eq!(residency.idle(), 0);
        enter(&mut runtime, "main.scene.json", false);
        let mut fresh = OffscreenRenderer::create_for_test(&mut runtime, VIEWPORT).unwrap();
        let again = frame(&mut target, &mut runtime);
        assert_eq!(again, frame(&mut fresh, &mut runtime));
        assert_eq!(again, edited);
        std::fs::remove_dir_all(root).unwrap();
    }

    fn copy(from: &std::path::Path, to: &std::path::Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy(&entry.path(), &target);
            } else {
                std::fs::copy(entry.path(), target).unwrap();
            }
        }
    }
}
