//! Non-destructive prefab authoring tools preserving instances and overrides.

use super::projects_assets::open_scene_session;
use super::state::{
    EngineState, MAX_DOC_BYTES, ProjectSession, ToolOutcome, read_bounded, resolve_project_rel,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use voxy_mcp::{ToolAnnotations, ToolDef};
use voxy_scene::{
    ComponentRegistry, DocumentError, ObjectId, ObjectOverride, PrefabInstance,
    PrefabSceneDocument, has_parent_override_cycle, read_prefab_scene_file_migrated,
    save_prefab_scene_file,
};

pub(crate) fn tool_defs() -> Vec<ToolDef> {
    let ro = ToolAnnotations {
        read_only_hint: Some(true),
        destructive_hint: Some(false),
        idempotent_hint: Some(true),
        open_world_hint: Some(false),
    };
    vec![
        ToolDef::new(
            "prefab_scene_get",
            "Read raw PrefabSceneDocument (instances + overrides preserved) and its expanded scene preview.",
            json!({
                "type": "object",
                "properties": { "scene_path": { "type": "string" } },
                "additionalProperties": false
            }),
        )
        .with_annotations(ro),
        ToolDef::new(
            "prefab_instance_add",
            "Instantiate a prefab asset ID non-destructively into a scene file and save atomically.",
            json!({
                "type": "object",
                "properties": {
                    "scene_path": { "type": "string" },
                    "id": { "type": "string" },
                    "asset": { "type": "string" },
                    "parent": { "type": ["string", "null"] },
                    "overrides": { "type": "object" }
                },
                "required": ["id", "asset"],
                "additionalProperties": false
            }),
        ),
        ToolDef::new(
            "prefab_instance_remove",
            "Remove a prefab instance by ID from a scene file without touching other instances.",
            json!({
                "type": "object",
                "properties": {
                    "scene_path": { "type": "string" },
                    "id": { "type": "string" }
                },
                "required": ["id"],
                "additionalProperties": false
            }),
        ),
        ToolDef::new(
            "prefab_override_set",
            "Set or replace an ObjectOverride on a target object inside a prefab instance.",
            json!({
                "type": "object",
                "properties": {
                    "scene_path": { "type": "string" },
                    "instance_id": { "type": "string" },
                    "target_id": { "type": "string" },
                    "override": { "type": "object" }
                },
                "required": ["instance_id", "target_id", "override"],
                "additionalProperties": false
            }),
        ),
        ToolDef::new(
            "prefab_override_clear",
            "Clear a single target ObjectOverride or all overrides on a prefab instance.",
            json!({
                "type": "object",
                "properties": {
                    "scene_path": { "type": "string" },
                    "instance_id": { "type": "string" },
                    "target_id": { "type": "string" }
                },
                "required": ["instance_id"],
                "additionalProperties": false
            }),
        ),
        ToolDef::new(
            "prefab_instance_apply",
            "Apply a PrefabInstance's overrides back to its source prefab asset file and refresh sibling instances.",
            json!({
                "type": "object",
                "properties": {
                    "scene_path": { "type": "string" },
                    "instance_id": { "type": "string" }
                },
                "required": ["instance_id"],
                "additionalProperties": false
            }),
        ),
    ]
}

pub(crate) fn dispatch(
    state: &mut EngineState,
    name: &str,
    arguments: Value,
) -> Result<ToolOutcome, String> {
    if name != "prefab_scene_get" {
        state.require_project()?.require_clean_sources()?;
    }
    match name {
        "prefab_scene_get" => prefab_scene_get(state, arguments),
        "prefab_instance_add" => prefab_instance_add(state, arguments),
        "prefab_instance_remove" => prefab_instance_remove(state, arguments),
        "prefab_override_set" => prefab_override_set(state, arguments),
        "prefab_override_clear" => prefab_override_clear(state, arguments),
        "prefab_instance_apply" => prefab_instance_apply(state, arguments),
        _ => Err(format!("unknown prefab tool: {name}")),
    }
}

pub(crate) fn read_active_prefab_doc(
    session: &ProjectSession,
    registry: &ComponentRegistry,
    scene_path_override: Option<&str>,
) -> Result<(PathBuf, PrefabSceneDocument, voxy_scene::SceneDocument), String> {
    let target = match scene_path_override {
        Some(rel) => resolve_project_rel(&session.project.root, rel, true)?,
        None => session.scene_path.clone(),
    };
    let (doc, _) = read_prefab_scene_file_migrated(&target, MAX_DOC_BYTES, registry)
        .map_err(|e| e.to_string())?;
    let root = session.project.root.clone();
    let asset_map = asset_source_map(session);
    let expanded = doc
        .expand(registry, crate::scene_limits::PREFABS, |asset_id| {
            resolve_prefab_asset(&root, &asset_map, registry, asset_id)
        })
        .map_err(|e| e.to_string())?;
    Ok((target, doc, expanded.document))
}

fn asset_source_map(session: &ProjectSession) -> BTreeMap<String, String> {
    session
        .project
        .assets
        .bindings()
        .map(|(id, src)| (id.0.clone(), src.as_str().to_owned()))
        .collect()
}

fn resolve_prefab_asset(
    root: &Path,
    asset_map: &BTreeMap<String, String>,
    registry: &ComponentRegistry,
    asset_id: &str,
) -> Result<PrefabSceneDocument, DocumentError> {
    let source = asset_map
        .get(asset_id)
        .ok_or_else(|| DocumentError::Invalid(format!("unknown prefab asset {asset_id}")))?;
    let path = resolve_project_rel(root, source, true).map_err(DocumentError::Invalid)?;
    read_prefab_scene_file_migrated(&path, MAX_DOC_BYTES, registry)
        .map(|(doc, _)| doc)
        .map_err(|e| DocumentError::Invalid(format!("read prefab {asset_id}: {e}")))
}

fn save_and_refresh(
    state: &mut EngineState,
    target_path: &Path,
    doc: &PrefabSceneDocument,
) -> Result<(), String> {
    let registry = state.registry.clone();
    // Prefab tools edit the disk source directly. Never drop a session's
    // unsaved edits or another editor's journal when rebuilding the scene.
    let _lock = crate::autosave::JournalRevision::default().lock(target_path)?;
    let original_scene = read_bounded(target_path, MAX_DOC_BYTES)
        .map_err(|error| format!("read scene for rollback {}: {error}", target_path.display()))?;
    let (descriptor_path, scene_rel) = {
        let session = state.require_project()?;
        if session.scene_path == target_path {
            session.require_resolved_journal()?;
            if session.dirty() || session.disk_bytes != original_scene {
                return Err(
                    "scene has unsaved or external edits, reopen before editing prefabs".into(),
                );
            }
        }
        let root = session.project.root.clone();
        let asset_map = asset_source_map(session);
        let expanded = doc
            .expand(&registry, crate::scene_limits::PREFABS, |asset_id| {
                resolve_prefab_asset(&root, &asset_map, &registry, asset_id)
            })
            .map_err(|error| format!("prefab expansion failed: {error}"))?;
        crate::authoring_validate::validate_candidate(
            &expanded.document,
            &registry,
            Some(&session.project.assets),
        )
        .map_err(|error| format!("prefab authoring validation failed: {error}"))?;
        save_prefab_scene_file(
            target_path,
            doc,
            &registry,
            crate::scene_limits::PREFABS,
            MAX_DOC_BYTES,
            |asset_id| resolve_prefab_asset(&root, &asset_map, &registry, asset_id),
        )
        .map_err(|e| format!("save prefab scene: {e}"))?;
        (
            session.project.descriptor_path.clone(),
            session.scene_rel.clone(),
        )
    };
    let active_matches = state
        .project
        .as_ref()
        .is_some_and(|p| p.scene_path == target_path);
    if active_matches {
        let reopened = crate::project::open_for_editor(&descriptor_path, &registry)
            .map_err(|error| rollback_scene_error(target_path, &original_scene, error))?;
        let refreshed =
            open_scene_session(reopened, target_path.to_path_buf(), scene_rel, &registry)
                .map_err(|error| rollback_scene_error(target_path, &original_scene, error))?;
        state.project = Some(refreshed);
    }
    Ok(())
}

fn rollback_scene_error(path: &Path, original: &[u8], error: impl std::fmt::Display) -> String {
    match voxy_assets::save_atomic_file(path, original, MAX_DOC_BYTES) {
        Ok(()) => format!("{error}; scene restored"),
        Err(rollback_error) => format!(
            "{error}; additionally failed to restore scene {}: {rollback_error}",
            path.display()
        ),
    }
}

fn prefab_scene_get(state: &mut EngineState, arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        scene_path: Option<String>,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let session = state.require_project()?;
    let (target, doc, expanded) =
        read_active_prefab_doc(session, &state.registry, args.scene_path.as_deref())?;
    Ok(ToolOutcome::ok(json!({
        "scenePath": target.display().to_string(),
        "authored": doc,
        "expanded": expanded,
    })))
}

fn prefab_instance_add(state: &mut EngineState, arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        scene_path: Option<String>,
        id: String,
        asset: String,
        #[serde(default)]
        parent: Option<String>,
        #[serde(default)]
        overrides: BTreeMap<ObjectId, ObjectOverride>,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let (target, mut doc, _) = {
        let session = state.require_project()?;
        read_active_prefab_doc(session, &state.registry, args.scene_path.as_deref())?
    };
    if doc.instances.iter().any(|i| i.id.0 == args.id) {
        return Err(format!("duplicate prefab instance ID: {}", args.id));
    }
    if has_parent_override_cycle(&args.overrides) {
        return Err("parent override cycle detected".to_owned());
    }
    doc.instances.push(PrefabInstance {
        id: ObjectId(args.id.clone()),
        asset: args.asset.clone(),
        parent: args.parent.map(ObjectId),
        overrides: args.overrides,
    });
    save_and_refresh(state, &target, &doc)?;
    Ok(ToolOutcome::ok(json!({
        "addedInstance": args.id,
        "asset": args.asset,
        "instanceCount": doc.instances.len(),
    }))
    .with_updates(&["voxy://project/prefabs", "voxy://project/scene"]))
}

fn prefab_instance_remove(
    state: &mut EngineState,
    arguments: Value,
) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        scene_path: Option<String>,
        id: String,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let (target, mut doc, _) = {
        let session = state.require_project()?;
        read_active_prefab_doc(session, &state.registry, args.scene_path.as_deref())?
    };
    let before = doc.instances.len();
    doc.instances.retain(|i| i.id.0 != args.id);
    if doc.instances.len() == before {
        return Err(format!("unknown prefab instance ID: {}", args.id));
    }
    save_and_refresh(state, &target, &doc)?;
    Ok(ToolOutcome::ok(json!({
        "removedInstance": args.id,
        "instanceCount": doc.instances.len(),
    }))
    .with_updates(&["voxy://project/prefabs", "voxy://project/scene"]))
}

fn prefab_override_set(state: &mut EngineState, arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        scene_path: Option<String>,
        instance_id: String,
        target_id: String,
        #[serde(rename = "override")]
        patch: ObjectOverride,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let (target, mut doc, _) = {
        let session = state.require_project()?;
        read_active_prefab_doc(session, &state.registry, args.scene_path.as_deref())?
    };
    let instance = doc
        .instances
        .iter_mut()
        .find(|i| i.id.0 == args.instance_id)
        .ok_or_else(|| format!("unknown prefab instance: {}", args.instance_id))?;
    instance
        .overrides
        .insert(ObjectId(args.target_id.clone()), args.patch);
    if has_parent_override_cycle(&instance.overrides) {
        return Err("parent override cycle detected".to_owned());
    }
    save_and_refresh(state, &target, &doc)?;
    Ok(ToolOutcome::ok(json!({
        "instanceId": args.instance_id,
        "targetId": args.target_id,
    }))
    .with_updates(&["voxy://project/prefabs", "voxy://project/scene"]))
}

fn prefab_override_clear(state: &mut EngineState, arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        scene_path: Option<String>,
        instance_id: String,
        target_id: Option<String>,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let (target, mut doc, _) = {
        let session = state.require_project()?;
        read_active_prefab_doc(session, &state.registry, args.scene_path.as_deref())?
    };
    let instance = doc
        .instances
        .iter_mut()
        .find(|i| i.id.0 == args.instance_id)
        .ok_or_else(|| format!("unknown prefab instance: {}", args.instance_id))?;
    if let Some(target_id) = &args.target_id {
        if instance
            .overrides
            .remove(&ObjectId(target_id.clone()))
            .is_none()
        {
            return Err(format!("no override present for target {target_id}"));
        }
    } else {
        instance.overrides.clear();
    }
    save_and_refresh(state, &target, &doc)?;
    Ok(ToolOutcome::ok(json!({
        "clearedInstance": args.instance_id,
        "targetId": args.target_id,
    }))
    .with_updates(&["voxy://project/prefabs", "voxy://project/scene"]))
}

fn prefab_instance_apply(state: &mut EngineState, arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        scene_path: Option<String>,
        instance_id: String,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let registry = state.registry.clone();
    let (target, mut doc, root, asset_map) = {
        let session = state.require_project()?;
        let (target, doc, _) =
            read_active_prefab_doc(session, &registry, args.scene_path.as_deref())?;
        (
            target,
            doc,
            session.project.root.clone(),
            asset_source_map(session),
        )
    };
    let inst_idx = doc
        .instances
        .iter()
        .position(|i| i.id.0 == args.instance_id)
        .ok_or_else(|| format!("unknown prefab instance: {}", args.instance_id))?;
    let asset_id = doc.instances[inst_idx].asset.clone();
    let prefab_rel = asset_map
        .get(&asset_id)
        .ok_or_else(|| format!("unknown prefab asset `{asset_id}`"))?
        .clone();
    let prefab_path = resolve_project_rel(&root, &prefab_rel, true)?;
    let _prefab = crate::autosave::JournalRevision::default().lock(&prefab_path)?;
    state.require_project()?.require_clean_sources()?;
    let prefab_doc =
        resolve_prefab_asset(&root, &asset_map, &registry, &asset_id).map_err(|e| e.to_string())?;
    let (updated_prefab, retained) = prefab_doc
        .apply_instance_overrides(
            &doc.instances[inst_idx].overrides,
            &registry,
            crate::scene_limits::PREFABS,
            crate::scene_limits::OBJECTS,
            |dep| resolve_prefab_asset(&root, &asset_map, &registry, dep),
        )
        .map_err(|e| e.to_string())?;
    doc.instances[inst_idx].overrides = retained;
    let preview = doc
        .expand(&registry, crate::scene_limits::PREFABS, |dep| {
            if dep == asset_id {
                Ok(updated_prefab.clone())
            } else {
                resolve_prefab_asset(&root, &asset_map, &registry, dep)
            }
        })
        .map_err(|e| format!("preview scene after prefab apply failed: {e}"))?;
    let assets = state.require_project()?.project.assets.clone();
    crate::authoring_validate::validate_candidate(&preview.document, &registry, Some(&assets))
        .map_err(|error| format!("prefab authoring validation failed: {error}"))?;
    let preview_scene_bytes = serde_json::to_vec_pretty(&doc).map_err(|e| e.to_string())?;
    if preview_scene_bytes.len() > MAX_DOC_BYTES {
        return Err("scene exceeds document byte budget after prefab apply".to_owned());
    }
    let original_prefab = read_bounded(&prefab_path, MAX_DOC_BYTES)
        .map_err(|e| format!("read prefab asset `{asset_id}` for rollback: {e}"))?;
    save_prefab_scene_file(
        &prefab_path,
        &updated_prefab,
        &registry,
        crate::scene_limits::PREFABS,
        MAX_DOC_BYTES,
        |dep| resolve_prefab_asset(&root, &asset_map, &registry, dep),
    )
    .map_err(|e| format!("save prefab asset `{asset_id}`: {e}"))?;
    if let Err(error) = save_and_refresh(state, &target, &doc) {
        match voxy_assets::save_atomic_file(&prefab_path, &original_prefab, MAX_DOC_BYTES) {
            Ok(()) => {
                return Err(format!(
                    "apply prefab instance: {error}; prefab asset restored"
                ));
            }
            Err(rollback_error) => {
                return Err(format!(
                    "apply prefab instance: {error}; prefab asset rollback failed: {rollback_error}"
                ));
            }
        }
    }
    Ok(ToolOutcome::ok(json!({
        "appliedInstance": args.instance_id,
        "asset": asset_id,
        "prefabPath": prefab_path.display().to_string(),
        "retainedOverrides": doc.instances[inst_idx].overrides.len(),
    }))
    .with_updates(&["voxy://project/prefabs", "voxy://project/scene"]))
}
