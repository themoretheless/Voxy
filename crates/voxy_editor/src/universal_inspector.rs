//! Universal inspector for all registered durable `ComponentRegistry` schemas (built-in + custom).

use crate::panels::{Action, Panels};
use crate::{App, InspectorMode, SceneDocument};
use glam::Vec2;
use serde_json::{Value, json};
use voxy_render::SpriteBatch;
use voxy_scene::{ComponentRegistry, ObjectId, SceneObject};

pub(crate) fn seed_builtin_schema_defaults(
    registry: &mut ComponentRegistry,
) -> Result<(), voxy_scene::DocumentError> {
    for entry in crate::mcp::schemas::all_schemas() {
        registry.set_schema_default(entry.schema, entry.sample)?;
    }
    Ok(())
}

pub(crate) fn schema_action_token(object_id: &ObjectId, schema: &str) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"voxy.registry.schema:");
    hasher.update(object_id.0.as_bytes());
    hasher.update(b":");
    hasher.update(schema.as_bytes());
    *hasher.finalize().as_bytes()
}

fn resolve_schema_from_token(
    object: &SceneObject,
    registry: &ComponentRegistry,
    token: [u8; 32],
) -> Option<String> {
    registry
        .schemas()
        .find(|s| schema_action_token(&object.id, s) == token)
        .map(ToOwned::to_owned)
}

impl Panels {
    pub(crate) fn build_registry_page(
        &mut self,
        batch: &mut SpriteBatch,
        object: &SceneObject,
        page: usize,
        playing: bool,
        col: [f32; 2],
        size: Vec2,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let [rx, right] = col;
        let all_schemas: Vec<&str> = self.registry.schemas().collect();
        let total = all_schemas.len();
        let pages = total.div_ceil(6).max(1);
        let clamped_page = page % pages;
        let editable_fields = crate::component_fields::fields(object)?;
        let collection_lists = crate::component_collections::collections(object, &self.registry)?;

        for (row, schema) in all_schemas
            .iter()
            .copied()
            .skip(clamped_page * 6)
            .take(6)
            .enumerate()
        {
            let y = 116.0 + row as f32 * 26.0;
            let attached = object.components.contains_key(schema);
            let has_fields = attached
                && (editable_fields.iter().any(|f| f.schema == schema)
                    || collection_lists.iter().any(|l| l.schema == schema));
            let token = schema_action_token(&object.id, schema);
            let btn_reserve = if has_fields && !playing { 56.0 } else { 0.0 };
            let row_w = (right - 8.0 - btn_reserve).max(48.0);

            if attached {
                Self::solid(
                    batch,
                    [rx + 4.0, y, row_w, 24.0],
                    size,
                    [0.14, 0.25, 0.2, 1.0],
                )?;
            }
            let prefix = if attached { "[ON]" } else { "[+ ]" };
            let short = schema.strip_suffix(".v1").unwrap_or(schema);
            self.text(
                batch,
                &format!("{prefix} {short}"),
                Vec2::new(rx + 8.0, y + 17.0),
                row_w - 10.0,
                size,
            )?;
            if !playing {
                self.regions
                    .push(([rx + 4.0, y, row_w, 24.0], Action::RegistryToggle(token)));
            }
            if has_fields && !playing {
                let f_rect = [rx + 4.0 + row_w + 4.0, y, 52.0, 24.0];
                Self::solid(batch, f_rect, size, [0.18, 0.24, 0.34, 1.0])?;
                self.text(
                    batch,
                    "Fields",
                    Vec2::new(f_rect[0] + 5.0, y + 17.0),
                    44.0,
                    size,
                )?;
                self.regions.push((f_rect, Action::RegistryFields(token)));
            }
        }

        self.text(
            batch,
            &format!(
                "Registered: {} ({}/{pages})",
                object.components.len(),
                clamped_page + 1
            ),
            Vec2::new(rx + 10.0, 276.0),
            right - 16.0,
            size,
        )?;
        for (y, label, forward) in [
            (284.0, "Previous schemas", false),
            (310.0, "Next schemas", true),
        ] {
            self.text(
                batch,
                label,
                Vec2::new(rx + 10.0, y + 18.0),
                right - 16.0,
                size,
            )?;
            self.regions.push((
                [rx + 4.0, y, right - 8.0, 25.0],
                Action::RegistryPage(forward),
            ));
        }
        Ok(())
    }
}

impl App {
    pub(crate) fn registry_page(&mut self, forward: bool) {
        let InspectorMode::Registry(page) = self.inspector else {
            return;
        };
        let pages = self
            .authoring
            .authoring_project
            .registry
            .schemas()
            .len()
            .div_ceil(6)
            .max(1);
        self.inspector = InspectorMode::Registry(if forward {
            (page + 1) % pages
        } else {
            (page + pages - 1) % pages
        });
    }

    pub(crate) fn toggle_registered_component(
        &mut self,
        token: [u8; 32],
    ) -> Result<(), Box<dyn std::error::Error>> {
        if self.play.playing.is_some() {
            return Err("stop play before editing registered components".into());
        }
        let mut document = self.authoring_document()?;
        let registry = self.authoring.authoring_project.registry.clone();
        let other_ids: Vec<ObjectId> = document
            .objects
            .iter()
            .enumerate()
            .filter(|(idx, _)| *idx != self.selected)
            .map(|(_, o)| o.id.clone())
            .collect();
        let object = document
            .objects
            .get_mut(self.selected)
            .ok_or("missing selected object")?;
        let schema = resolve_schema_from_token(object, &registry, token)
            .ok_or("stale registered component target")?;

        if object.components.remove(&schema).is_none() {
            let payload = instantiate_schema_payload(&registry, &schema, &object.id, &other_ids)?;
            object.components.insert(schema, payload);
        }
        self.apply_edited_scene_document(document)
    }

    pub(crate) fn open_registered_component_fields(
        &mut self,
        token: [u8; 32],
    ) -> Result<(), Box<dyn std::error::Error>> {
        let document = self.panel_document()?;
        let registry = &self.authoring.authoring_project.registry;
        let object = document
            .objects
            .get(self.selected)
            .ok_or("missing selected object")?;
        let schema = resolve_schema_from_token(object, registry, token)
            .ok_or("stale registered component target")?;
        let fields = crate::component_fields::fields(object)?;
        if let Some(pos) = fields.iter().position(|f| f.schema == schema) {
            self.inspector = InspectorMode::Components(pos / 6);
            return Ok(());
        }
        let lists = crate::component_collections::collections(object, registry)?;
        if let Some(pos) = lists.iter().position(|l| l.schema == schema) {
            self.inspector = InspectorMode::Collections(pos, 0);
        }
        Ok(())
    }

    pub(crate) fn apply_edited_scene_document(
        &mut self,
        edited: SceneDocument,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.validate_authoring_document(&edited)?;
        let registry = self.authoring.authoring_project.registry.clone();
        let (canonical_edited, metadata) = {
            let history = self.authoring.history.as_ref().ok_or("missing history")?;
            if history.metadata().is_null() {
                (edited, Value::Null)
            } else {
                let snap: crate::prefab_authoring::AuthoredScene =
                    serde_json::from_value(history.metadata().clone())?;
                let baseline = snap.source.instance_baseline(
                    &registry,
                    crate::scene_limits::PREFABS,
                    |asset| {
                        snap.dependencies.get(asset).cloned().ok_or_else(|| {
                            voxy_scene::DocumentError::Invalid(format!(
                                "missing historical prefab {asset}"
                            ))
                        })
                    },
                )?;
                let source = snap.source.capture_edits(
                    &baseline,
                    &edited,
                    &registry,
                    crate::scene_limits::OBJECTS,
                )?;
                let expanded = source
                    .expand(&registry, crate::scene_limits::PREFABS, |asset| {
                        snap.dependencies.get(asset).cloned().ok_or_else(|| {
                            voxy_scene::DocumentError::Invalid(format!(
                                "missing historical prefab {asset}"
                            ))
                        })
                    })?
                    .document;
                let meta = serde_json::to_value(crate::prefab_authoring::AuthoredScene {
                    source,
                    expanded: expanded.clone(),
                    dependencies: snap.dependencies,
                })?;
                (expanded, meta)
            }
        };
        let history = self.authoring.history.as_mut().ok_or("missing history")?;
        if metadata.is_null() {
            history.commit(canonical_edited, &registry)?;
        } else {
            history.commit_with_metadata(canonical_edited, metadata, &registry)?;
        }
        self.restore_authoring()?;
        self.update_edit_title();
        Ok(())
    }
}

fn instantiate_schema_payload(
    registry: &ComponentRegistry,
    schema: &str,
    owner_id: &ObjectId,
    other_ids: &[ObjectId],
) -> Result<Value, Box<dyn std::error::Error>> {
    let mut val = registry
        .default_component_json(schema)
        .ok_or_else(|| format!("schema `{schema}` requires explicit parameters"))?;
    if schema == "game.follow-camera.v1" {
        let target = other_ids.first().unwrap_or(owner_id);
        val["target"] = json!(target.0);
    } else if schema == crate::joint_authoring::SCHEMA {
        let target = other_ids
            .first()
            .ok_or("physics joint requires a second target object in the scene")?;
        val["target"] = json!(target.0);
    } else if schema == "game.nav-mesh-link.v1" {
        let target = other_ids
            .first()
            .ok_or("navigation mesh link requires a second object in the scene")?;
        val["from"] = json!(target.0);
        val["to"] = json!(owner_id.0);
    }
    Ok(val)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};
    use std::sync::Arc;

    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    struct QuestBeacon {
        quest_id: String,
        stage: u32,
        repeatable: bool,
    }

    fn find_registry_page(app: &mut App, panels: &mut Panels, token: [u8; 32]) -> usize {
        let total_pages = panels.registry.schemas().len().div_ceil(6);
        for p in 0..total_pages {
            app.inspector = InspectorMode::Registry(p);
            let doc = app.authoring_document().unwrap();
            panels
                .build(
                    &doc,
                    app.selected,
                    Vec2::new(1024.0, 768.0),
                    false,
                    None,
                    0,
                    false,
                    app.inspector,
                    "Texture: none",
                    "Prefab",
                    None,
                )
                .unwrap();
            if panels
                .regions
                .iter()
                .any(|(_, a)| *a == Action::RegistryToggle(token))
            {
                return p;
            }
        }
        panic!("schema token not found in Registry pages");
    }

    #[test]
    fn registry_inspector_attaches_synthesizes_jumps_to_fields_and_undoes() {
        let dir = std::env::temp_dir().join(format!(
            "voxy-univ-insp-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let project_file =
            crate::project::create(&dir.join("proj"), "Universal Inspector").unwrap();
        let mut registry = crate::editor_component_registry().unwrap();
        registry
            .register::<QuestBeacon>("custom.quest-beacon.v1")
            .unwrap();
        assert_eq!(
            registry.default_component_json("custom.quest-beacon.v1"),
            Some(json!({"quest_id": "default", "stage": 0, "repeatable": false}))
        );

        let mut app = App::from_project_with_registry(&project_file, registry.clone()).unwrap();
        app.panel_action(Action::Duplicate).unwrap();
        let target_id = app.authoring_document().unwrap().objects[app.selected]
            .id
            .clone();
        let custom_token = schema_action_token(&target_id, "custom.quest-beacon.v1");
        let mut panels = Panels::with_registry(Arc::new(registry)).unwrap();
        let page = find_registry_page(&mut app, &mut panels, custom_token);

        app.panel_action(Action::RegistryToggle(custom_token))
            .unwrap();
        let attached_doc = app.authoring_document().unwrap();
        assert_eq!(
            attached_doc.objects[app.selected].components["custom.quest-beacon.v1"],
            json!({"quest_id": "default", "stage": 0, "repeatable": false})
        );

        app.inspector = InspectorMode::Registry(page);
        panels
            .build(
                &attached_doc,
                app.selected,
                Vec2::new(1024.0, 768.0),
                false,
                None,
                0,
                false,
                app.inspector,
                "Texture: none",
                "Prefab",
                None,
            )
            .unwrap();
        assert!(
            panels
                .regions
                .iter()
                .any(|(_, a)| *a == Action::RegistryFields(custom_token))
        );
        app.panel_action(Action::RegistryFields(custom_token))
            .unwrap();
        assert!(matches!(app.inspector, InspectorMode::Components(_)));

        let listener_token = schema_action_token(&target_id, "game.audio-listener.v1");
        app.panel_action(Action::RegistryToggle(listener_token))
            .unwrap();
        assert!(
            app.authoring_document().unwrap().objects[app.selected]
                .components
                .contains_key("game.audio-listener.v1")
        );
        app.history_key(winit::keyboard::KeyCode::KeyZ).unwrap();
        assert!(
            !app.authoring_document().unwrap().objects[app.selected]
                .components
                .contains_key("game.audio-listener.v1")
        );
        app.stop_workers().unwrap();
        drop(app);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn registry_inspector_attaches_navmesh_link_with_existing_endpoints_and_removes() {
        let dir = std::env::temp_dir().join(format!(
            "voxy-univ-navmesh-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let project_file = crate::project::create(&dir.join("proj"), "Navmesh Inspector").unwrap();
        let registry = crate::editor_component_registry().unwrap();
        let mut app = App::from_project_with_registry(&project_file, registry.clone()).unwrap();
        app.panel_action(Action::Duplicate).unwrap();
        app.panel_action(Action::Duplicate).unwrap();
        let document = app.authoring_document().unwrap();
        assert_eq!(document.objects.len(), 2);
        let owner_index = app.selected;
        let other_index = 1 - owner_index;
        let owner_id = document.objects[owner_index].id.clone();
        let other_id = document.objects[other_index].id.clone();
        let (owner_node, other_node) = (app.instances[owner_index], app.instances[other_index]);
        for (node, x0) in [(owner_node, 0.0_f32), (other_node, 3.0_f32)] {
            app.scene
                .insert_component(
                    node,
                    voxy_gameplay::NavPolygonElement {
                        vertices: vec![
                            [x0, 0.0, 0.0],
                            [x0 + 1.0, 0.0, 0.0],
                            [x0 + 1.0, 0.0, 1.0],
                            [x0, 0.0, 1.0],
                        ],
                    },
                )
                .unwrap();
        }
        app.commit_authoring().unwrap();
        let error = instantiate_schema_payload(&registry, "game.nav-mesh-link.v1", &owner_id, &[])
            .unwrap_err();
        assert!(
            error.to_string().contains("requires a second object"),
            "{error}"
        );

        let token = schema_action_token(&owner_id, "game.nav-mesh-link.v1");
        let mut panels = Panels::with_registry(Arc::new(registry.clone())).unwrap();
        let _page = find_registry_page(&mut app, &mut panels, token);
        app.panel_action(Action::RegistryToggle(token)).unwrap();
        let attached = app.authoring_document().unwrap();
        let link = &attached.objects[owner_index].components["game.nav-mesh-link.v1"];
        assert_eq!(link["from"], json!(other_id.0));
        assert_eq!(link["to"], json!(owner_id.0));
        assert_ne!(link["from"], link["to"]);
        let loaded = attached.load(&registry, 8).unwrap();
        let mesh =
            voxy_gameplay::SceneNavMesh::build(&loaded.graph, |id| loaded.resolve(id)).unwrap();
        assert_eq!(mesh.polygon_count(), 2);
        assert_eq!(mesh.link_count(), 1);
        assert_eq!(loaded.capture(&registry).unwrap(), attached);

        app.panel_action(Action::RegistryToggle(token)).unwrap();
        assert!(
            !app.authoring_document().unwrap().objects[owner_index]
                .components
                .contains_key("game.nav-mesh-link.v1")
        );
        app.history_key(winit::keyboard::KeyCode::KeyZ).unwrap();
        assert!(
            app.authoring_document().unwrap().objects[owner_index]
                .components
                .contains_key("game.nav-mesh-link.v1")
        );
        app.stop_workers().unwrap();
        drop(app);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
