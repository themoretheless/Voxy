//! Applies a linked `PrefabInstance`'s overrides back to its source `.prefab`/`.scene.json` asset
//! while updating all sibling instances in the active authoring scene.

use crate::prefab_authoring::{AuthoredScene, AuthoringProject};
use crate::{App, scene_limits};
use std::path::{Path, PathBuf};
use voxy_assets::{AssetId, AssetLocations, AssetSourceProvider, ImportInputs, SourcePath};
use voxy_scene::{DocumentError, PrefabSceneDocument, SceneHistory};

fn restore_prefab_error(
    path: &Path,
    original: &[u8],
    error: impl std::fmt::Display,
) -> Box<dyn std::error::Error> {
    match voxy_assets::save_atomic_file(path, original, scene_limits::DOCUMENT_BYTES) {
        Ok(()) => format!("{error}; prefab asset restored").into(),
        Err(rollback_error) => format!(
            "{error}; additionally failed to restore prefab {}: {rollback_error}",
            path.display()
        )
        .into(),
    }
}

impl AuthoringProject {
    pub(super) fn resolve_prefab_file_path(
        &self,
        asset: &str,
    ) -> Result<PathBuf, Box<dyn std::error::Error>> {
        if matches!(self.provider, AssetSourceProvider::Package(_)) {
            return Err("cannot modify prefab assets inside a read-only package".into());
        }
        let rel = if let Some(manifest) = &self.manifest {
            let mut inputs = ImportInputs::new(2, 65_536);
            let snap = inputs
                .read(manifest.clone(), |id, limit| {
                    self.provider.read(id, limit.min(65_536))
                })
                .map_err(|e| format!("prefab manifest: {e:?}"))?;
            let locations =
                AssetLocations::from_json(std::str::from_utf8(&snap.bytes)?, 128, 65_536, 65_536)?;
            locations
                .source(&AssetId(asset.to_owned()))
                .cloned()
                .ok_or_else(|| format!("unknown prefab asset `{asset}`"))?
        } else {
            SourcePath::new(asset)?
        };
        let full = self.root().join(rel.as_str()).canonicalize()?;
        if !full.starts_with(self.root()) {
            return Err("prefab path escapes project root".into());
        }
        Ok(full)
    }

    pub(super) fn publish_prefab_asset(
        &self,
        asset: &str,
        updated: &PrefabSceneDocument,
        snapshot: &AuthoredScene,
    ) -> Result<(PathBuf, Vec<u8>), Box<dyn std::error::Error>> {
        let target_path = self.resolve_prefab_file_path(asset)?;
        let original = std::fs::read(&target_path)?;
        voxy_scene::save_prefab_scene_file(
            &target_path,
            updated,
            &self.registry,
            scene_limits::PREFABS,
            scene_limits::DOCUMENT_BYTES,
            |dep| {
                snapshot.dependencies.get(dep).cloned().ok_or_else(|| {
                    DocumentError::Invalid(format!("unobserved prefab dependency `{dep}`"))
                })
            },
        )?;
        Ok((target_path, original))
    }
}

impl App {
    /// Applies the selected `PrefabInstance`'s overrides back into its source prefab asset,
    /// clears the applied overrides on that instance, and refreshes all sibling instances.
    pub(crate) fn apply_prefab(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        // The new undo history would not know the sizes that are still wanted.
        if self.parts_are_building() {
            return Err("wait until the part is built before applying the prefab".into());
        }
        let history = self.authoring.history.as_ref().ok_or("missing history")?;
        if history.metadata().is_null() {
            return Err("selected object is not a prefab instance".into());
        }
        let snapshot: AuthoredScene = serde_json::from_value(history.metadata().clone())?;
        let observed = self
            .authoring
            .authoring_source
            .as_ref()
            .ok_or("missing observed authoring publication")?;
        self.authoring.authoring_project.validate(observed)?;
        for (asset, doc) in &snapshot.dependencies {
            if observed.value().dependencies.get(asset) != Some(doc) {
                return Err("historical prefab source changed; reload before applying".into());
            }
        }
        let instance_idx = self.selected_prefab_instance_index(&snapshot)?;
        let registry = self.authoring.authoring_project.registry.clone();
        let limits = scene_limits::PREFABS;
        let baseline = snapshot
            .source
            .instance_baseline(&registry, limits, |asset| {
                snapshot.dependencies.get(asset).cloned().ok_or_else(|| {
                    DocumentError::Invalid(format!("missing historical prefab {asset}"))
                })
            })?;
        let edited = self.authoring_document()?;
        let mut source =
            snapshot
                .source
                .capture_edits(&baseline, &edited, &registry, scene_limits::OBJECTS)?;

        let asset_name = source.instances[instance_idx].asset.clone();
        let prefab_doc = snapshot
            .dependencies
            .get(&asset_name)
            .ok_or_else(|| format!("missing prefab asset `{asset_name}`"))?;
        let (updated_prefab, retained) = prefab_doc.apply_instance_overrides(
            &source.instances[instance_idx].overrides,
            &registry,
            limits,
            scene_limits::OBJECTS,
            |dep| {
                snapshot.dependencies.get(dep).cloned().ok_or_else(|| {
                    DocumentError::Invalid(format!("missing historical prefab {dep}"))
                })
            },
        )?;

        source.instances[instance_idx].overrides = retained;
        let mut next_deps = snapshot.dependencies.clone();
        next_deps.insert(asset_name.clone(), updated_prefab.clone());
        let preview_expanded = source
            .expand(&registry, limits, |dep| {
                next_deps.get(dep).cloned().ok_or_else(|| {
                    DocumentError::Invalid(format!("missing historical prefab {dep}"))
                })
            })?
            .document;
        self.validate_authoring_document(&preview_expanded)?;

        let (prefab_path, original_prefab) = self
            .authoring
            .authoring_project
            .publish_prefab_asset(&asset_name, &updated_prefab, &snapshot)?;
        let candidate = self
            .authoring
            .authoring_project
            .prepare(source, self.authoring.scene_path.as_deref())
            .map_err(|error| restore_prefab_error(&prefab_path, &original_prefab, error))?;
        let final_doc = candidate.value().expanded.clone();
        if let Err(error) = self.validate_authoring_document(&final_doc) {
            return Err(restore_prefab_error(&prefab_path, &original_prefab, error));
        }
        let metadata = serde_json::to_value(candidate.value())
            .map_err(|error| restore_prefab_error(&prefab_path, &original_prefab, error))?;
        let history = SceneHistory::new_with_metadata(
            final_doc,
            metadata,
            &registry,
            scene_limits::OBJECTS,
            64,
            scene_limits::HISTORY_BYTES,
        )
        .map_err(|error| restore_prefab_error(&prefab_path, &original_prefab, error))?;
        self.authoring.history = Some(history);
        self.authoring.parts = Default::default();
        self.authoring.authoring_source = Some(candidate);
        if let Err(error) = self.restore_authoring() {
            return Err(restore_prefab_error(&prefab_path, &original_prefab, error));
        }
        self.update_edit_title();
        Ok(())
    }

    fn selected_prefab_instance_index(
        &self,
        snapshot: &AuthoredScene,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        let selected = self
            .object_ids
            .get(self.selected)
            .ok_or("select an instance object")?;
        if snapshot.source.objects.iter().any(|o| &o.id == selected) {
            return Err("selected object is not a prefab instance".into());
        }
        snapshot
            .source
            .instances
            .iter()
            .position(|instance| {
                let prefix = voxy_scene::instance_object_id(
                    &instance.id,
                    &voxy_scene::ObjectId(String::new()),
                );
                selected
                    .0
                    .starts_with(prefix.0.strip_suffix("0:").unwrap_or(&prefix.0))
            })
            .ok_or_else(|| "selected object is not a prefab instance".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::EngineMcpServer;
    use crate::panels::{Action, Panels};
    use serde_json::json;
    use std::sync::Arc;
    use voxy_mcp::Router;

    fn unique_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "voxy-prefab-apply-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn assert_mcp_apply_rolls_back(router: &Router<EngineMcpServer>, project: &Path) -> Vec<u8> {
        let scene_path = project.join("main.scene.json");
        let prefab_path = project.join("crate.prefab");
        let descriptor_path = project.join("project.voxy");
        let original_scene = std::fs::read(&scene_path).unwrap();
        let original_prefab = std::fs::read(&prefab_path).unwrap();
        let original_descriptor = std::fs::read(&descriptor_path).unwrap();
        std::fs::write(&descriptor_path, b"invalid project descriptor").unwrap();
        let failed_apply = router.dispatch_sync(&json!({
            "jsonrpc": "2.0", "id": 7, "method": "tools/call",
            "params": {
                "name": "prefab_instance_apply",
                "arguments": { "instance_id": "inst-a" }
            }
        }));
        std::fs::write(&descriptor_path, &original_descriptor).unwrap();
        assert_eq!(failed_apply["result"]["isError"], true);
        assert_eq!(std::fs::read(&scene_path).unwrap(), original_scene);
        assert_eq!(std::fs::read(&prefab_path).unwrap(), original_prefab);
        original_descriptor
    }

    #[test]
    fn apply_prefab_ui_action_updates_source_asset_siblings_and_clears_overrides() {
        let root = unique_dir("ui");
        let model = root.join("mesh.obj");
        std::fs::write(&model, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
        let mut app = App::new(&model, false).unwrap();
        let scene_path = root.join("scene.json");
        std::fs::write(
            &scene_path,
            app.authoring_document().unwrap().to_json().unwrap(),
        )
        .unwrap();
        app.configure_scene(&scene_path).unwrap();

        app.panel_action(Action::CreatePrefab).unwrap();
        app.panel_action(Action::PlacePrefab).unwrap();
        let first_idx = app.selected;
        app.panel_action(Action::PlacePrefab).unwrap();
        let second_idx = app.selected;
        assert_ne!(first_idx, second_idx);

        app.selected = first_idx;
        let mut edited = app.authoring_document().unwrap();
        edited.objects[first_idx].translation = [4.5, 2.0, -1.0];
        edited.objects[first_idx].components.insert(
            "game.angular-motion.v1".into(),
            json!({"axis": [0.0, 1.0, 0.0], "radians_per_second": 1.5}),
        );
        app.apply_edited_scene_document(edited).unwrap();

        let mut panels = Panels::new().unwrap();
        let doc = app.authoring_document().unwrap();
        panels
            .build(
                &doc,
                first_idx,
                glam::Vec2::new(1024.0, 768.0),
                false,
                None,
                0,
                false,
                crate::InspectorMode::Transform,
                "Texture: none",
                "prefab-1.prefab",
                None,
            )
            .unwrap();
        panels.frame_outcome(voxy_render::RenderOutcome::Presented);
        let rect = panels
            .regions
            .iter()
            .find(|(_, a)| *a == Action::ApplyPrefab)
            .unwrap()
            .0;
        let hit = panels
            .hit(glam::Vec2::new(
                rect[0] + rect[2] * 0.5,
                rect[1] + rect[3] * 0.5,
            ))
            .unwrap();
        assert_eq!(hit, Action::ApplyPrefab);
        app.panel_action(hit).unwrap();

        let after = app.authoring_document().unwrap();
        for idx in [first_idx, second_idx] {
            assert_eq!(after.objects[idx].translation, [4.5, 2.0, -1.0]);
            assert_eq!(
                after.objects[idx].components["game.angular-motion.v1"]["radians_per_second"],
                json!(1.5)
            );
        }
        let prefab_disk: PrefabSceneDocument =
            serde_json::from_slice(&std::fs::read(root.join("prefab-1.prefab")).unwrap()).unwrap();
        assert_eq!(prefab_disk.objects[0].translation, [4.5, 2.0, -1.0]);
        app.save_authoring().unwrap();
        app.load_authoring().unwrap();
        assert_eq!(app.authoring_document().unwrap(), after);
        app.stop_workers().unwrap();
        drop(app);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn mcp_prefab_instance_apply_updates_prefab_and_sibling_instances() {
        let dir = unique_dir("mcp");
        let proj = dir.join("proj");
        let router = Router::new(Arc::new(EngineMcpServer::new(None, None).unwrap()));
        let _ = router.dispatch_sync(&json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": { "protocolVersion": "2025-11-25" }
        }));
        let call = |id: i64, name: &str, args: serde_json::Value| {
            let res = router.dispatch_sync(&json!({
                "jsonrpc": "2.0", "id": id, "method": "tools/call",
                "params": { "name": name, "arguments": args }
            }));
            assert_eq!(res["result"]["isError"], false, "tool {name} failed: {res}");
            res["result"]["structuredContent"].clone()
        };
        call(
            2,
            "project_create",
            json!({ "directory": proj, "name": "Apply Test" }),
        );
        std::fs::write(
            proj.join("crate.prefab"),
            json!({
                "version": 1,
                "objects": [{
                    "id": "proto", "parent": null, "name": "Crate", "active": true,
                    "translation": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0, 1.0],
                    "scale": [1.0, 1.0, 1.0], "components": {}
                }],
                "instances": []
            })
            .to_string(),
        )
        .unwrap();
        call(
            3,
            "asset_register",
            json!({ "asset": "crate", "source": "crate.prefab" }),
        );
        call(
            4,
            "prefab_instance_add",
            json!({ "id": "inst-a", "asset": "crate" }),
        );
        call(
            5,
            "prefab_instance_add",
            json!({ "id": "inst-b", "asset": "crate" }),
        );
        call(
            6,
            "prefab_override_set",
            json!({
                "instance_id": "inst-a",
                "target_id": "proto",
                "override": { "translation": [9.0, 3.5, -2.0] }
            }),
        );
        let descriptor_path = proj.join("project.voxy");
        let original_descriptor = assert_mcp_apply_rolls_back(&router, &proj);
        std::fs::write(&descriptor_path, original_descriptor).unwrap();
        let applied = call(
            8,
            "prefab_instance_apply",
            json!({ "instance_id": "inst-a" }),
        );
        assert_eq!(applied["appliedInstance"], "inst-a");
        assert_eq!(applied["retainedOverrides"], 0);

        let scene = call(9, "prefab_scene_get", json!({}));
        assert!(
            scene["authored"]["instances"][0]["overrides"]
                .as_object()
                .unwrap()
                .is_empty()
        );
        let objects = scene["expanded"]["objects"].as_array().unwrap();
        let b_id = voxy_scene::instance_object_id(
            &voxy_scene::ObjectId("inst-b".into()),
            &voxy_scene::ObjectId("proto".into()),
        )
        .0;
        let b_found = objects.iter().find(|o| o["id"] == b_id).unwrap();
        assert_eq!(b_found["translation"], json!([9.0, 3.5, -2.0]));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
