//! Scene authoring, component CRUD across all schemas, history, save, and spatial queries.

use super::projects_assets::open_scene_session;
use super::schemas::filter_schemas;
use super::state::{
    EngineState, MAX_DOC_BYTES, SCENE_CAPACITY, ToolOutcome, json_merge_patch, read_bounded,
    resolve_project_rel,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::PathBuf;
use voxy_mcp::{ToolAnnotations, ToolDef};
use voxy_scene::{ComponentRegistry, SceneDocument, SceneObject, save_scene_file};

pub(crate) fn tool_defs() -> Vec<ToolDef> {
    let ro = ToolAnnotations {
        read_only_hint: Some(true),
        destructive_hint: Some(false),
        idempotent_hint: Some(true),
        open_world_hint: Some(false),
    };
    let rev_guard = json!({
        "type": "object",
        "properties": { "expected_revision": { "type": "integer", "minimum": 0 } },
        "required": ["expected_revision"],
        "additionalProperties": false
    });
    vec![
        ToolDef::new(
            "component_schemas",
            "List all built-in Voxy component schemas with categories, descriptions, and valid JSON samples.",
            json!({
                "type": "object",
                "properties": {
                    "category": { "type": "string" },
                    "query": { "type": "string" }
                },
                "additionalProperties": false
            }),
        )
        .with_annotations(ro.clone()),
        ToolDef::new(
            "scene_get",
            "Read the active scene document, revision, dirty state, assets, and BLAKE3 sceneHash.",
            json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        )
        .with_annotations(ro.clone()),
        ToolDef::new(
            "scene_open_file",
            "Switch active scene editing to any .scene.json file inside the open project.",
            json!({
                "type": "object",
                "properties": { "scene_path": { "type": "string" } },
                "required": ["scene_path"],
                "additionalProperties": false
            }),
        ),
        ToolDef::new(
            "scene_apply",
            "Atomically apply 1..128 hierarchy, transform, duplicate, and component edits (component_set, component_patch, component_remove, create, duplicate, remove, reparent, rename, active, transform, material, camera, light).",
            json!({
                "type": "object",
                "properties": {
                    "expected_revision": { "type": "integer", "minimum": 0 },
                    "edits": { "type": "array", "minItems": 1, "maxItems": 128, "items": { "type": "object" } }
                },
                "required": ["expected_revision", "edits"],
                "additionalProperties": false
            }),
        ),
        ToolDef::new(
            "scene_undo",
            "Undo the last atomic edit batch in scene history.",
            rev_guard.clone(),
        ),
        ToolDef::new(
            "scene_redo",
            "Redo the previously undone batch in scene history.",
            rev_guard.clone(),
        ),
        ToolDef::new(
            "scene_save",
            "Save the active scene atomically, preserving prefab links and overrides. Rejects stale inputs.",
            rev_guard,
        ),
        ToolDef::new(
            "scene_recover_autosave",
            "Recover or discard a detected crash-recovery autosave journal for the active scene.",
            json!({
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["recover", "discard"] },
                    "force": { "type": "boolean", "default": false }
                },
                "required": ["action"],
                "additionalProperties": false
            }),
        ),
        ToolDef::new(
            "scene_query",
            "Query scene objects by component schema, name substring, active status, or 3D sphere proximity with computed world positions.",
            json!({
                "type": "object",
                "properties": {
                    "schema": { "type": "string" },
                    "name_contains": { "type": "string" },
                    "active_only": { "type": "boolean" },
                    "center": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "radius": { "type": "number", "minimum": 0 }
                },
                "additionalProperties": false
            }),
        )
        .with_annotations(ro),
    ]
}

pub(crate) fn dispatch(
    state: &mut EngineState,
    name: &str,
    arguments: Value,
) -> Result<ToolOutcome, String> {
    match name {
        "component_schemas" => component_schemas(arguments),
        "scene_get" => scene_get(state, arguments),
        "scene_open_file" => scene_open_file(state, arguments),
        "scene_apply" => scene_apply(state, arguments),
        "scene_undo" => scene_undo_redo(state, arguments, true),
        "scene_redo" => scene_undo_redo(state, arguments, false),
        "scene_save" => scene_save(state, arguments),
        "scene_recover_autosave" => scene_recover_autosave(state, arguments),
        "scene_query" => scene_query(state, arguments),
        _ => Err(format!("unknown scene tool: {name}")),
    }
}

fn component_schemas(arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        category: Option<String>,
        query: Option<String>,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let schemas = filter_schemas(args.category.as_deref(), args.query.as_deref());
    Ok(ToolOutcome::ok(json!({
        "count": schemas.len(),
        "schemas": schemas,
    })))
}

fn scene_get(state: &mut EngineState, arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Empty {}
    let _: Empty = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    scene_snapshot_outcome(state)
}

pub(crate) fn scene_snapshot_outcome(state: &EngineState) -> Result<ToolOutcome, String> {
    let session = state.require_project()?;
    let assets: Vec<String> = session
        .project
        .assets
        .bindings()
        .map(|(id, _)| id.0.clone())
        .collect();
    Ok(ToolOutcome::ok(json!({
        "revision": session.revision,
        "dirty": session.dirty(),
        "scenePath": session.scene_rel.display().to_string(),
        "isPrefabComposed": session.is_prefab_composed,
        "hasAutosaveRecovery": session.pending_autosave.is_some(),
        "autosaveError": session.autosave_error,
        "sceneHash": session.scene_hash()?,
        "assets": assets,
        "scene": session.current_scene(),
    })))
}

fn scene_open_file(state: &mut EngineState, arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        scene_path: String,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let registry = state.registry.clone();
    let current = state.require_project()?;
    let abs = resolve_project_rel(&current.project.root, &args.scene_path, true)?;
    let reopened_project =
        crate::project::open_for_editor(&current.project.descriptor_path, &registry)
            .map_err(|e| e.to_string())?;
    let next_session = open_scene_session(
        reopened_project,
        abs,
        PathBuf::from(&args.scene_path),
        &registry,
    )?;
    state.project = Some(next_session);
    Ok(scene_snapshot_outcome(state)?
        .with_updates(&["voxy://project/scene", "voxy://project/prefabs"]))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RevGuard {
    expected_revision: u64,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum SceneEditOp {
    Transform {
        node_id: String,
        translation: Option<[f32; 3]>,
        rotation: Option<[f32; 4]>,
        scale: Option<[f32; 3]>,
    },
    Rename {
        node_id: String,
        name: String,
    },
    Active {
        node_id: String,
        active: bool,
    },
    Create {
        object: SceneObject,
    },
    Duplicate {
        node_ids: Vec<String>,
        offset: Option<[f32; 3]>,
    },
    Remove {
        node_id: String,
    },
    Reparent {
        node_id: String,
        parent: Option<String>,
    },
    ComponentSet {
        node_id: String,
        schema: String,
        value: Value,
    },
    ComponentPatch {
        node_id: String,
        schema: String,
        patch: Value,
    },
    ComponentRemove {
        node_id: String,
        schema: String,
    },
    Material {
        node_id: String,
        tint: [f32; 4],
        lit: bool,
    },
    Camera {
        node_id: String,
        target: [f32; 3],
        distance: f32,
        yaw: f32,
        pitch: f32,
        perspective: bool,
    },
    Light {
        node_id: String,
        direction: [f32; 3],
        #[serde(default)]
        color: Option<[f32; 3]>,
        intensity: f32,
    },
}

fn scene_apply(state: &mut EngineState, arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        expected_revision: u64,
        edits: Vec<SceneEditOp>,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    if args.edits.is_empty() || args.edits.len() > 128 {
        return Err("edits must contain 1..=128 items".to_owned());
    }
    let registry = state.registry.clone();
    let session = state.require_project_mut()?;
    if args.expected_revision != session.revision {
        return Err(format!(
            "stale revision {}, expected {}",
            args.expected_revision, session.revision
        ));
    }
    session.require_resolved_journal()?;
    let mut candidate = session.current_scene().clone();
    for op in args.edits {
        apply_single_op(&mut candidate, op, &registry)?;
    }
    commit_candidate(state, candidate)?;
    Ok(scene_snapshot_outcome(state)?.with_updates(&["voxy://project/scene"]))
}

// All typed and generic authoring operations share a single validation,
// prefab composition, durable journal write and undo entry.
pub(super) fn commit_candidate(
    state: &mut EngineState,
    candidate: SceneDocument,
) -> Result<(), String> {
    let registry = state.registry.clone();
    let session = state.require_project_mut()?;
    session.require_resolved_journal()?;
    validate_candidate(&candidate, &registry, Some(&session.project.assets))?;
    let (canonical, payload) = build_mcp_autosave_payload(session, candidate, &registry)?;
    let dirty = canonical != session.saved_scene;
    let path = &session.scene_path;
    session
        .history
        .commit_with_journal(canonical, &registry, || {
            write_mcp_autosave(
                &mut session.journal,
                path,
                &session.disk_bytes,
                dirty,
                payload,
            )
            .map_err(voxy_scene::DocumentError::Invalid)
        })
        .map_err(|e| e.to_string())?;
    session.revision += 1;
    Ok(())
}

fn build_mcp_autosave_payload(
    session: &super::state::ProjectSession,
    candidate: SceneDocument,
    registry: &ComponentRegistry,
) -> Result<(SceneDocument, crate::autosave::AutosavePayload), String> {
    if !session.is_prefab_composed {
        return Ok((
            candidate.clone(),
            crate::autosave::AutosavePayload::Plain {
                document: candidate,
            },
        ));
    }
    // Capture edits against the exact dependencies used when this session
    // was opened. Never reinterpret a dirty scene against freshly read files.
    session
        .authoring
        .validate(&session.observed)
        .map_err(|e| e.to_string())?;
    let snapshot = session.observed.value();
    let base_source = &snapshot.source;
    let dependencies = &snapshot.dependencies;
    let resolve = |asset_id: &str| {
        dependencies.get(asset_id).cloned().ok_or_else(|| {
            voxy_scene::DocumentError::Invalid(format!("missing prefab dependency {asset_id}"))
        })
    };
    let baseline = base_source
        .instance_baseline(registry, crate::scene_limits::PREFABS, resolve)
        .map_err(|e| format!("prefab baseline: {e}"))?;
    let source = base_source
        .capture_edits(&baseline, &candidate, registry, SCENE_CAPACITY)
        .map_err(|e| format!("capture prefab edits: {e}"))?;
    let expanded = source
        .expand(registry, crate::scene_limits::PREFABS, resolve)
        .map_err(|e| format!("re-expand prefab scene: {e}"))?
        .document;
    Ok((
        expanded.clone(),
        crate::autosave::AutosavePayload::Composed {
            source,
            expanded,
            dependencies: dependencies.clone(),
        },
    ))
}

fn sync_mcp_autosave(
    session: &mut super::state::ProjectSession,
    registry: &ComponentRegistry,
) -> Result<(), String> {
    if !session.dirty() {
        return session.journal.remove_observed(&session.scene_path);
    }
    let (_, payload) =
        build_mcp_autosave_payload(session, session.current_scene().clone(), registry)?;
    write_mcp_autosave(
        &mut session.journal,
        &session.scene_path,
        &session.disk_bytes,
        true,
        payload,
    )
}

fn write_mcp_autosave(
    revision: &mut crate::autosave::JournalRevision,
    path: &std::path::Path,
    disk_bytes: &[u8],
    dirty: bool,
    payload: crate::autosave::AutosavePayload,
) -> Result<(), String> {
    if !dirty {
        return revision.remove_observed(path);
    }
    let scene_file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("scene.json")
        .to_owned();
    let base_scene_blake3 = Some(blake3::hash(disk_bytes).to_hex().to_string());
    let journal = crate::autosave::AutosaveJournal {
        version: 1,
        scene_file_name,
        base_scene_blake3,
        saved_at_unix_ms: crate::autosave::current_unix_ms(),
        payload,
    };
    revision.write(path, &journal, MAX_DOC_BYTES)?;
    Ok(())
}

fn find_obj<'a>(doc: &'a mut SceneDocument, id: &str) -> Result<&'a mut SceneObject, String> {
    doc.objects
        .iter_mut()
        .find(|o| o.id.0 == id)
        .ok_or_else(|| format!("unknown node: {id}"))
}

fn duplicate_op(
    doc: &mut SceneDocument,
    node_ids: Vec<String>,
    offset: Option<[f32; 3]>,
    registry: &ComponentRegistry,
) -> Result<(), String> {
    let selected_ids: Vec<voxy_scene::ObjectId> =
        node_ids.into_iter().map(voxy_scene::ObjectId).collect();
    let clip =
        voxy_scene::SceneClipboard::capture(doc, &selected_ids).map_err(|e| e.to_string())?;
    let mut next_id = 1_u64;
    let pasted = clip
        .paste(
            doc,
            registry,
            SCENE_CAPACITY,
            offset.unwrap_or([0.0; 3]),
            &mut next_id,
        )
        .map_err(|e| e.to_string())?;
    *doc = pasted.document;
    Ok(())
}

fn remove_subtree_op(doc: &mut SceneDocument, node_id: String) -> Result<(), String> {
    let _ = find_obj(doc, &node_id)?;
    let mut doomed = vec![node_id];
    let mut cursor = 0;
    while cursor < doomed.len() {
        let parent_id = doomed[cursor].clone();
        for obj in &doc.objects {
            if obj.parent.as_ref().is_some_and(|p| p.0 == parent_id) && !doomed.contains(&obj.id.0)
            {
                doomed.push(obj.id.0.clone());
            }
        }
        cursor += 1;
    }
    doc.objects.retain(|o| !doomed.contains(&o.id.0));
    Ok(())
}

fn apply_single_op(
    doc: &mut SceneDocument,
    op: SceneEditOp,
    registry: &ComponentRegistry,
) -> Result<(), String> {
    match op {
        SceneEditOp::Transform {
            node_id,
            translation,
            rotation,
            scale,
        } => {
            let obj = find_obj(doc, &node_id)?;
            if let Some(t) = translation {
                obj.translation = t;
            }
            if let Some(r) = rotation {
                obj.rotation = r;
            }
            if let Some(s) = scale {
                obj.scale = s;
            }
        }
        SceneEditOp::Rename { node_id, name } => find_obj(doc, &node_id)?.name = name,
        SceneEditOp::Active { node_id, active } => find_obj(doc, &node_id)?.active = active,
        SceneEditOp::Create { object } => doc.objects.push(object),
        SceneEditOp::Duplicate { node_ids, offset } => {
            duplicate_op(doc, node_ids, offset, registry)?;
        }
        SceneEditOp::Remove { node_id } => remove_subtree_op(doc, node_id)?,
        SceneEditOp::Reparent { node_id, parent } => {
            find_obj(doc, &node_id)?.parent = parent.map(voxy_scene::ObjectId);
        }
        SceneEditOp::ComponentSet {
            node_id,
            schema,
            value,
        } => {
            find_obj(doc, &node_id)?.components.insert(schema, value);
        }
        SceneEditOp::ComponentPatch {
            node_id,
            schema,
            patch,
        } => {
            let obj = find_obj(doc, &node_id)?;
            let entry = obj.components.entry(schema).or_insert_with(|| json!({}));
            json_merge_patch(entry, patch);
        }
        SceneEditOp::ComponentRemove { node_id, schema } => {
            find_obj(doc, &node_id)?.components.remove(&schema);
        }
        SceneEditOp::Material { node_id, tint, lit } => {
            find_obj(doc, &node_id)?.components.insert(
                "editor.material.v1".into(),
                json!({ "tint": tint, "lit": lit }),
            );
        }
        SceneEditOp::Camera {
            node_id,
            target,
            distance,
            yaw,
            pitch,
            perspective,
        } => {
            find_obj(doc, &node_id)?.components.insert(
                "editor.camera.v1".into(),
                json!({ "legacy": false, "target": target, "distance": distance, "yaw": yaw, "pitch": pitch, "perspective": perspective }),
            );
        }
        SceneEditOp::Light {
            node_id,
            direction,
            color,
            intensity,
        } => {
            find_obj(doc, &node_id)?.components.insert(
                "editor.light.v1".into(),
                json!({
                    "direction": direction,
                    "color": color.unwrap_or([1., 1., 1.]),
                    "intensity": intensity,
                }),
            );
        }
    }
    Ok(())
}

fn validate_candidate(
    doc: &SceneDocument,
    registry: &ComponentRegistry,
    assets: Option<&voxy_assets::AssetLocations>,
) -> Result<(), String> {
    crate::authoring_validate::validate_candidate(doc, registry, assets)
}

fn scene_undo_redo(
    state: &mut EngineState,
    arguments: Value,
    undo: bool,
) -> Result<ToolOutcome, String> {
    let guard: RevGuard = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let registry = state.registry.clone();
    let session = state.require_project_mut()?;
    if guard.expected_revision != session.revision {
        return Err(format!(
            "stale revision {}, expected {}",
            guard.expected_revision, session.revision
        ));
    }
    session.require_resolved_journal()?;
    let changed = if undo {
        session.history.undo()
    } else {
        session.history.redo()
    };
    if !changed {
        return Err(if undo {
            "nothing to undo".to_owned()
        } else {
            "nothing to redo".to_owned()
        });
    }
    if let Err(error) = crate::authoring_validate::validate_candidate(
        session.current_scene(),
        &registry,
        Some(&session.project.assets),
    ) {
        let restored = if undo {
            session.history.redo()
        } else {
            session.history.undo()
        };
        if !restored {
            return Err(format!(
                "undo/redo target failed authoring validation: {error}; could not roll back history"
            ));
        }
        return Err(format!(
            "undo/redo target failed authoring validation: {error}"
        ));
    }
    if let Err(error) = sync_mcp_autosave(session, &registry) {
        let restored = if undo {
            session.history.redo()
        } else {
            session.history.undo()
        };
        if !restored {
            return Err(format!("{error}, could not roll back history"));
        }
        return Err(error);
    }
    session.revision += 1;
    Ok(scene_snapshot_outcome(state)?.with_updates(&["voxy://project/scene"]))
}

fn scene_save(state: &mut EngineState, arguments: Value) -> Result<ToolOutcome, String> {
    let guard: RevGuard = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let registry = state.registry.clone();
    let session = state.require_project_mut()?;
    if guard.expected_revision != session.revision {
        return Err(format!(
            "stale revision {}, expected {}",
            guard.expected_revision, session.revision
        ));
    }
    session.require_resolved_journal()?;
    let lock = session.journal.lock(&session.scene_path)?;
    if read_bounded(&session.scene_path, MAX_DOC_BYTES)? != session.disk_bytes {
        return Err("scene file changed externally on disk; reopen before saving".to_owned());
    }
    let current = session.current_scene().clone();
    if session.is_prefab_composed {
        let (expanded, payload) = build_mcp_autosave_payload(session, current.clone(), &registry)?;
        if expanded != current {
            return Err("prefab overrides change the expanded scene, save cancelled".into());
        }
        let crate::autosave::AutosavePayload::Composed { source, .. } = payload else {
            return Err("missing prefab composition".into());
        };
        session
            .authoring
            .save(
                &session.scene_path,
                &session.observed,
                session.observed.value(),
                &source,
            )
            .map_err(|e| e.to_string())?;
    } else {
        save_scene_file(
            &session.scene_path,
            &current,
            &registry,
            SCENE_CAPACITY,
            MAX_DOC_BYTES,
        )
        .map_err(|e| e.to_string())?;
    }
    let observed = session
        .authoring
        .load(&session.scene_path)
        .map_err(|e| e.to_string())?;
    let bytes = read_bounded(&session.scene_path, MAX_DOC_BYTES)?;
    session
        .authoring
        .validate(&observed)
        .map_err(|e| e.to_string())?;
    if observed.value().expanded != current {
        return Err("scene changed during save, reopen before editing".into());
    }
    session.observed = observed;
    session.disk_bytes = bytes;
    session.saved_scene = current;
    session.pending_autosave = None;
    session.autosave_error = None;
    lock.remove(&mut session.journal)?;
    Ok(scene_snapshot_outcome(state)?.with_updates(&["voxy://project/scene"]))
}

fn scene_recover_autosave(
    state: &mut EngineState,
    arguments: Value,
) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        action: String,
        #[serde(default)]
        force: bool,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let registry = state.registry.clone();
    let session = state.require_project_mut()?;
    if session.pending_autosave.is_none() && session.autosave_error.is_none() {
        return Err("no pending autosave recovery journal".into());
    }
    let lock = session.journal.lock(&session.scene_path)?;
    match args.action.as_str() {
        "discard" => {
            lock.remove(&mut session.journal)?;
            session.pending_autosave = None;
            session.autosave_error = None;
        }
        "recover" => {
            let recovery = session
                .pending_autosave
                .as_ref()
                .ok_or_else(|| "no pending autosave recovery journal".to_owned())?;
            if read_bounded(&session.scene_path, MAX_DOC_BYTES)? != session.disk_bytes {
                return Err(
                    "scene file changed externally on disk, reopen before recovering".into(),
                );
            }
            if !recovery.base_matches_disk && !args.force {
                return Err(
                    "scene file changed on disk since crash autosave; pass force=true to recover or action='discard'"
                        .to_owned(),
                );
            }
            let candidate = recovery.document().clone();
            validate_candidate(&candidate, &registry, Some(&session.project.assets))?;
            if recovery.is_prefab_composed() != session.is_prefab_composed {
                return Err(
                    "composition differs from the autosave, use the native editor to recover"
                        .into(),
                );
            }
            if let crate::autosave::AutosavePayload::Composed {
                source,
                dependencies,
                ..
            } = &recovery.journal.payload
            {
                let (_, reconstructed) =
                    build_mcp_autosave_payload(session, candidate.clone(), &registry)?;
                if !matches!(&reconstructed, crate::autosave::AutosavePayload::Composed {
                    source: live, dependencies: deps, ..
                } if live == source && deps == dependencies)
                {
                    return Err("prefab links or dependencies differ from the autosave, use the native editor to recover".into());
                }
            }
            session
                .history
                .commit(candidate, &registry)
                .map_err(|e| e.to_string())?;
            session.revision += 1;
            session.pending_autosave = None;
            session.autosave_error = None;
        }
        other => {
            return Err(format!(
                "expected action 'recover' or 'discard', got '{other}'"
            ));
        }
    }
    Ok(scene_snapshot_outcome(state)?.with_updates(&["voxy://project/scene"]))
}

fn scene_query(state: &mut EngineState, arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        schema: Option<String>,
        name_contains: Option<String>,
        active_only: Option<bool>,
        center: Option<[f32; 3]>,
        radius: Option<f32>,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let session = state.require_project()?;
    let loaded = session
        .current_scene()
        .load(&state.registry, SCENE_CAPACITY)
        .map_err(|e| e.to_string())?;
    let active_only = args.active_only.unwrap_or(false);
    let mut matches = Vec::new();
    for obj in &session.current_scene().objects {
        if active_only && !obj.active {
            continue;
        }
        if let Some(schema) = &args.schema
            && !obj.components.contains_key(schema)
        {
            continue;
        }
        if let Some(substr) = &args.name_contains
            && !obj
                .name
                .to_ascii_lowercase()
                .contains(&substr.to_ascii_lowercase())
        {
            continue;
        }
        let world_pos = loaded
            .resolve(&obj.id)
            .and_then(|node| loaded.graph.world_matrix(node).ok())
            .map_or(obj.translation, |m| m.w_axis.truncate().to_array());
        if let (Some(c), Some(r)) = (args.center, args.radius) {
            let dx = world_pos[0] - c[0];
            let dy = world_pos[1] - c[1];
            let dz = world_pos[2] - c[2];
            if dx * dx + dy * dy + dz * dz > r * r {
                continue;
            }
        }
        matches.push(json!({
            "id": obj.id.0,
            "name": obj.name,
            "parent": obj.parent.as_ref().map(|p| &p.0),
            "active": obj.active,
            "worldPosition": world_pos,
            "schemas": obj.components.keys().collect::<Vec<_>>(),
        }));
    }
    Ok(ToolOutcome::ok(json!({
        "count": matches.len(),
        "objects": matches,
    })))
}

#[cfg(test)]
mod tests {
    use super::super::EngineMcpServer;
    use serde_json::{Value, json};
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};
    use voxy_mcp::Router;

    fn router() -> Router<EngineMcpServer> {
        let router = Router::new(Arc::new(EngineMcpServer::new(None, None).unwrap()));
        let _ = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "protocolVersion": "2025-06-18" }
        }));
        router
    }

    fn call(router: &Router<EngineMcpServer>, id: u64, name: &str, arguments: Value) -> Value {
        router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": { "name": name, "arguments": arguments }
        }))
    }

    fn invoke(router: &Router<EngineMcpServer>, name: &str, arguments: Value) -> Value {
        static NEXT: AtomicU64 = AtomicU64::new(10_000);
        call(
            router,
            NEXT.fetch_add(1, Ordering::Relaxed),
            name,
            arguments,
        )
    }

    fn assert_apply_rejected(
        router: &Router<EngineMcpServer>,
        revision: u64,
        edits: Value,
        expected: &str,
    ) {
        let before = invoke(router, "scene_get", json!({}));
        let response = invoke(
            router,
            "scene_apply",
            json!({ "expected_revision": revision, "edits": edits }),
        );
        assert_eq!(response["result"]["isError"], true, "{response}");
        let text = response["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default();
        assert!(text.contains(expected), "expected {expected:?} in {text:?}");
        let after = invoke(router, "scene_get", json!({}));
        assert_eq!(
            after["result"]["structuredContent"]["revision"],
            before["result"]["structuredContent"]["revision"]
        );
        assert_eq!(
            after["result"]["structuredContent"]["scene"],
            before["result"]["structuredContent"]["scene"]
        );
    }

    fn stored_light(response: &Value) -> Value {
        response["result"]["structuredContent"]["scene"]["objects"][0]["components"]
            ["editor.light.v1"]
            .clone()
    }

    fn project_with_legacy_sun(router: &Router<EngineMcpServer>, dir: &Path) -> PathBuf {
        let project = dir.join("proj");
        let created = call(
            router,
            2,
            "project_create",
            json!({
                "directory": project.to_string_lossy(),
                "name": "Light MCP"
            }),
        );
        assert_eq!(created["result"]["isError"], false, "{created}");
        let created = call(
            router,
            3,
            "scene_apply",
            json!({
                "expected_revision": 0,
                "edits": [{
                    "op": "create",
                    "object": {
                        "id": "sun", "parent": null, "name": "Sun", "active": true,
                        "translation": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0, 1.0],
                        "scale": [1.0, 1.0, 1.0],
                        "components": {
                            "editor.light.v1": {
                                "direction": [0.4, 0.8, 1.0],
                                "intensity": 0.8
                            }
                        }
                    }
                }]
            }),
        );
        assert_eq!(created["result"]["isError"], false, "{created}");
        project
    }

    fn temp_dir() -> PathBuf {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "voxy-mcp-light-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn prefab_project(router: &Router<EngineMcpServer>, dir: &Path) -> PathBuf {
        let project = dir.join("proj");
        let created = invoke(
            router,
            "project_create",
            json!({"directory": project.to_string_lossy(), "name": "Prefab Validation"}),
        );
        assert_eq!(created["result"]["isError"], false, "{created}");
        std::fs::write(
            project.join("prop.scene.json"),
            serde_json::to_vec(&json!({
                "version": 1,
                "objects": [{
                    "id": "root", "parent": null, "name": "Root", "active": true,
                    "translation": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0, 1.0],
                    "scale": [1.0, 1.0, 1.0],
                    "components": {"editor.material.v1": {"tint": [1.0, 1.0, 1.0, 1.0], "lit": true}}
                }]
            }))
            .unwrap(),
        )
        .unwrap();
        let registered = invoke(
            router,
            "asset_register",
            json!({"asset": "prop", "source": "prop.scene.json"}),
        );
        assert_eq!(registered["result"]["isError"], false, "{registered}");
        project
    }

    fn prefab_invalid_override_cases() -> Vec<(Value, &'static str)> {
        vec![
            (
                json!({"components":{"editor.camera.v1":{"legacy":false,"perspective":true,"target":[0.0,0.0,0.0],"distance":0.0,"yaw":0.0,"pitch":0.0}}}),
                "editor.camera.v1",
            ),
            (
                json!({"components":{"editor.material.v1":{"tint":[0.5,0.5,0.5,0.5],"lit":true}}}),
                "editor.material.v1",
            ),
            (
                json!({"components":{"editor.model-retarget.v1":{"source":"rig","joints":[]}}}),
                "editor.model-retarget.v1",
            ),
            (
                json!({"components":{"game.character.v1":{"half_extents":[0.0,0.1,0.1],"speed":1.5,"gravity":-9.8,"jump_speed":3.0}}}),
                "game.character.v1",
            ),
        ]
    }

    #[test]
    fn mcp_light_edits_round_trip_authored_color() {
        let dir = temp_dir();
        let router = router();
        let _project = project_with_legacy_sun(&router, &dir);
        let legacy = call(&router, 4, "scene_get", json!({}));
        // A raw legacy component without `color` stays untouched in the stored
        // document; typed load (scene validation) accepts it with white default.
        assert_eq!(
            stored_light(&legacy),
            json!({"direction": [0.4, 0.8, 1.0], "intensity": 0.8})
        );
        let colored = call(
            &router,
            5,
            "scene_apply",
            json!({
                "expected_revision": 1,
                "edits": [{
                    "op": "light",
                    "node_id": "sun",
                    "direction": [0.4, 0.8, 1.0],
                    "color": [0.2, 0.5, 0.9],
                    "intensity": 0.8
                }]
            }),
        );
        assert_eq!(colored["result"]["isError"], false, "{colored}");
        let read = call(&router, 6, "scene_get", json!({}));
        let light: crate::DirectionalLight = serde_json::from_value(stored_light(&read)).unwrap();
        assert_eq!(light.direction, [0.4, 0.8, 1.0]);
        assert_eq!(light.color, [0.2, 0.5, 0.9]);
        assert_eq!(light.intensity, 0.8);
        let saved = call(&router, 7, "scene_save", json!({ "expected_revision": 2 }));
        assert_eq!(saved["result"]["isError"], false, "{saved}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn mcp_light_edit_without_color_defaults_to_white() {
        let dir = temp_dir();
        let router = router();
        let _project = project_with_legacy_sun(&router, &dir);
        let legacy_edit = call(
            &router,
            4,
            "scene_apply",
            json!({
                "expected_revision": 1,
                "edits": [{
                    "op": "light",
                    "node_id": "sun",
                    "direction": [0.4, 0.8, 1.0],
                    "intensity": 1.5
                }]
            }),
        );
        assert_eq!(legacy_edit["result"]["isError"], false, "{legacy_edit}");
        let read = call(&router, 5, "scene_get", json!({}));
        let light: crate::DirectionalLight = serde_json::from_value(stored_light(&read)).unwrap();
        assert_eq!(light.direction, [0.4, 0.8, 1.0]);
        assert_eq!(light.color, [1., 1., 1.]);
        assert_eq!(light.intensity, 1.5);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn mcp_scene_apply_rejects_invalid_lights_before_commit() {
        let dir = temp_dir();
        let router = router();
        let _project = project_with_legacy_sun(&router, &dir);
        let before = call(&router, 4, "scene_get", json!({}));
        let invalid = [
            json!({"op":"light","node_id":"sun","direction":[0.4,0.8,1.0],"color":[2.0,0.0,0.0],"intensity":0.8}),
            json!({"op":"light","node_id":"sun","direction":[0.4,0.8,1.0],"intensity":11.0}),
            json!({"op":"light","node_id":"sun","direction":[0.0,0.0,0.0],"intensity":0.8}),
            json!({"op":"component_set","node_id":"sun","schema":"editor.light.v1","value":{"direction":[0.4,0.8,1.0],"color":[0.5,-0.1,0.5],"intensity":0.8}}),
        ];
        for (index, edit) in invalid.into_iter().enumerate() {
            let response = call(
                &router,
                5 + index as u64,
                "scene_apply",
                json!({"expected_revision": 1, "edits": [edit]}),
            );
            assert_eq!(response["result"]["isError"], true, "{response}");
            let text = response["result"]["content"][0]["text"]
                .as_str()
                .unwrap_or_default();
            assert!(text.contains("directional light"), "{text}");
            let after = call(&router, 20 + index as u64, "scene_get", json!({}));
            assert_eq!(
                after["result"]["structuredContent"]["revision"],
                before["result"]["structuredContent"]["revision"]
            );
            assert_eq!(
                after["result"]["structuredContent"]["scene"],
                before["result"]["structuredContent"]["scene"]
            );
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn mcp_project_validate_reports_invalid_light_and_accepts_legacy_white() {
        let dir = temp_dir();
        let router = router();
        let project = project_with_legacy_sun(&router, &dir);
        let saved = call(&router, 4, "scene_save", json!({"expected_revision": 1}));
        assert_eq!(saved["result"]["isError"], false, "{saved}");
        let valid = call(&router, 5, "project_validate", json!({}));
        assert_eq!(valid["result"]["isError"], false, "{valid}");
        let report = &valid["result"]["structuredContent"];
        assert_eq!(report["valid"], true, "{report}");
        assert!(report["authoringIssue"].is_null(), "{report}");
        assert!(report["lightIssue"].is_null(), "{report}");
        let scene_path = project.join("main.scene.json");
        let original: Value = serde_json::from_slice(&std::fs::read(&scene_path).unwrap()).unwrap();
        for (index, (label, light)) in [
            (
                "invalid color",
                json!({"direction":[0.4,0.8,1.0],"color":[2.0,0.0,0.0],"intensity":0.8}),
            ),
            (
                "invalid intensity",
                json!({"direction":[0.4,0.8,1.0],"intensity":11.0}),
            ),
            (
                "zero direction",
                json!({"direction":[0.0,0.0,0.0],"intensity":0.8}),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let mut edited = original.clone();
            edited["objects"][0]["components"]["editor.light.v1"] = light;
            std::fs::write(&scene_path, serde_json::to_vec(&edited).unwrap()).unwrap();
            let response = call(&router, 11 + index as u64, "project_validate", json!({}));
            assert_eq!(response["result"]["isError"], false, "{response}");
            let report = &response["result"]["structuredContent"];
            assert_eq!(report["valid"], false, "{label}: {report}");
            let issue = report["lightIssue"].as_str().unwrap_or_default();
            assert!(issue.contains("directional light"), "{label}: {issue:?}");
            let authoring = report["authoringIssue"].as_str().unwrap_or_default();
            assert!(
                authoring.contains("directional light"),
                "{label}: {authoring:?}"
            );
            assert!(report["gameplayIssue"].is_null(), "{label}: {report}");
        }
        std::fs::write(&scene_path, serde_json::to_vec(&original).unwrap()).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn mcp_scene_apply_rejects_invalid_authoring_descriptors() {
        let dir = temp_dir();
        let router = router();
        let _project = project_with_legacy_sun(&router, &dir);
        let cases = [
            (
                json!([{"op":"component_set","node_id":"sun","schema":"editor.camera.v1","value":{"legacy":false,"perspective":true,"target":[0.0,0.0,0.0],"distance":0.0,"yaw":0.0,"pitch":0.0}}]),
                "editor.camera.v1",
            ),
            (
                json!([{"op":"component_set","node_id":"sun","schema":"editor.material.v1","value":{"tint":[0.5,0.5,0.5,0.5],"lit":true}}]),
                "editor.material.v1",
            ),
            (
                json!([{"op":"component_set","node_id":"sun","schema":"scene.fog.v1","value":{"enabled":true,"size":[0.0,4.0,4.0],"extinction_m_inverse":0.1,"single_scattering_albedo":0.5,"asymmetry":0.0,"samples":8}}]),
                "fog volume",
            ),
            (
                json!([{"op":"component_set","node_id":"sun","schema":"editor.directional-shadow.v1","value":{"enabled":true,"center":[0.5,0.5,0.5],"extent":[1.0,0.0,3.0],"up":[0.0,1.0,0.0],"resolution":256,"bias":0.0,"filter":"pcf3x3"}}]),
                "directional shadow",
            ),
            (
                json!([{"op":"create","object":{"id":"shadow-only","parent":null,"name":"Shadow","active":true,
                    "translation":[0.0,0.0,0.0],"rotation":[0.0,0.0,0.0,1.0],"scale":[1.0,1.0,1.0],
                    "components":{"editor.directional-shadow.v1":{"enabled":true,"center":[0.5,0.5,0.5],"extent":[1.0,1.0,3.0],"up":[0.0,1.0,0.0],"resolution":256,"bias":0.0,"filter":"pcf3x3"}}}}]),
                "directional shadow",
            ),
            (
                json!([{"op":"component_set","node_id":"sun","schema":"editor.model-retarget.v1","value":{"source":"rig","joints":[]}}]),
                "editor.model-retarget.v1",
            ),
            (
                json!([{"op":"component_set","node_id":"sun","schema":"editor.model-animation.v1","value":{"clip":0,"speed":20.0,"transition_seconds":0.0,"root_motion_joint":0,"root_motion_axes":[false,false,false],"root_motion_rotation":false}},
                    {"op":"component_set","node_id":"sun","schema":"editor.model.v1","value":"mesh"}]),
                "editor.model-animation.v1",
            ),
            (
                json!([{"op":"component_set","node_id":"sun","schema":"game.character.v1","value":{"half_extents":[0.0,0.1,0.1],"speed":1.5,"gravity":-9.8,"jump_speed":3.0}}]),
                "game.character.v1",
            ),
            (
                json!([{"op":"component_set","node_id":"sun","schema":"game.box.v1","value":{"half_extents":[0.1,0.0,0.1]}}]),
                "game.box.v1",
            ),
            (
                json!([{"op":"component_set","node_id":"sun","schema":"game.decal-3d.v1","value":{"size":[1.0,1.0],"color":[1.0,1.0,1.0,1.0],"lifetime":-1.0,"fade":true}}]),
                "game.decal-3d.v1",
            ),
        ];
        for (edits, expected) in cases {
            assert_apply_rejected(&router, 1, edits, expected);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn mcp_scene_apply_validates_retarget_host_and_assets() {
        let dir = temp_dir();
        let router = router();
        let project = dir.join("proj");
        let created = invoke(
            &router,
            "project_create",
            json!({"directory": project.to_string_lossy(), "name": "Retarget MCP"}),
        );
        assert_eq!(created["result"]["isError"], false, "{created}");
        for file in ["rig.obj", "mesh.obj"] {
            std::fs::write(project.join(file), "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
        }
        for (asset, source) in [("rig", "rig.obj"), ("mesh", "mesh.obj")] {
            let response = invoke(
                &router,
                "asset_register",
                json!({"asset": asset, "source": source}),
            );
            assert_eq!(response["result"]["isError"], false, "{response}");
        }
        let revision =
            invoke(&router, "scene_get", json!({}))["result"]["structuredContent"]["revision"]
                .as_u64()
                .unwrap();
        let accepted = invoke(
            &router,
            "scene_apply",
            json!({
                "expected_revision": revision,
                "edits": [{"op":"create","object":{
                    "id":"rig-node","parent":null,"name":"Rig","active":true,
                    "translation":[0.0,0.0,0.0],"rotation":[0.0,0.0,0.0,1.0],
                    "scale":[1.0,1.0,1.0],
                    "components":{
                        "editor.model.v1":"mesh",
                        "editor.model-retarget.v1":{"source":"rig","joints":[{"source":"hip","target":"pelvis"}]}
                    }
                }}]
            }),
        );
        assert_eq!(accepted["result"]["isError"], false, "{accepted}");
        let revision = revision + 1;
        assert_apply_rejected(
            &router,
            revision,
            json!([{"op":"component_set","node_id":"rig-node","schema":"editor.model-retarget.v1","value":{"source":"missing","joints":[{"source":"hip","target":"pelvis"}]}}]),
            "source asset",
        );
        assert_apply_rejected(
            &router,
            revision,
            json!([{"op":"component_set","node_id":"rig-node","schema":"editor.model.v1","value":"missing-target"}]),
            "target asset",
        );
        assert_apply_rejected(
            &router,
            revision,
            json!([{"op":"create","object":{"id":"bare","parent":null,"name":"Bare","active":true,
                "translation":[0.0,0.0,0.0],"rotation":[0.0,0.0,0.0,1.0],"scale":[1.0,1.0,1.0],
                "components":{"editor.model-retarget.v1":{"source":"rig","joints":[{"source":"hip","target":"pelvis"}]}}}}]),
            "model owner",
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn mcp_project_validate_reports_invalid_authoring_descriptors() {
        let dir = temp_dir();
        let router = router();
        let project = project_with_legacy_sun(&router, &dir);
        let saved = invoke(&router, "scene_save", json!({"expected_revision": 1}));
        assert_eq!(saved["result"]["isError"], false, "{saved}");
        let valid = invoke(&router, "project_validate", json!({}));
        let report = &valid["result"]["structuredContent"];
        assert_eq!(report["valid"], true, "{report}");
        assert!(report["authoringIssue"].is_null(), "{report}");
        let scene_path = project.join("main.scene.json");
        let original: Value = serde_json::from_slice(&std::fs::read(&scene_path).unwrap()).unwrap();
        let cases = [
            (
                "editor.camera.v1",
                json!({"legacy":false,"perspective":true,"target":[0.0,0.0,0.0],"distance":0.0,"yaw":0.0,"pitch":0.0}),
                false,
                true,
            ),
            (
                "editor.material.v1",
                json!({"tint":[0.5,0.5,0.5,0.5],"lit":true}),
                false,
                true,
            ),
            (
                "editor.model-retarget.v1",
                json!({"source":"rig","joints":[]}),
                false,
                true,
            ),
            (
                "game.character.v1",
                json!({"half_extents":[0.0,0.1,0.1],"speed":1.5,"gravity":-9.8,"jump_speed":3.0}),
                false,
                true,
            ),
            (
                "editor.directional-shadow.v1",
                json!({"enabled":true,"center":[0.5,0.5,0.5],"extent":[1.0,1.0,3.0],"up":[0.0,1.0,0.0],"resolution":256,"bias":0.0,"filter":"pcf3x3"}),
                true,
                true,
            ),
            (
                "game.decal-3d.v1",
                json!({"size":[1.0,1.0],"color":[1.0,1.0,1.0,1.0],"lifetime":-1.0,"fade":true}),
                false,
                false,
            ),
        ];
        for (schema, value, remove_light, editor_owned) in cases {
            let mut edited = original.clone();
            edited["objects"][0]["components"][schema] = value;
            if remove_light {
                edited["objects"][0]["components"]
                    .as_object_mut()
                    .unwrap()
                    .remove("editor.light.v1");
            }
            std::fs::write(&scene_path, serde_json::to_vec(&edited).unwrap()).unwrap();
            let response = invoke(&router, "project_validate", json!({}));
            assert_eq!(response["result"]["isError"], false, "{schema}: {response}");
            let report = &response["result"]["structuredContent"];
            assert_eq!(report["valid"], false, "{schema}: {report}");
            let authoring = report["authoringIssue"].as_str().unwrap_or_default();
            assert!(authoring.contains(schema), "{schema}: {authoring:?}");
            if editor_owned {
                assert!(report["gameplayIssue"].is_null(), "{schema}: {report}");
                assert!(report["lightIssue"].is_null(), "{schema}: {report}");
            } else {
                let gameplay = report["gameplayIssue"].as_str().unwrap_or_default();
                assert!(gameplay.contains(schema), "{schema}: {gameplay:?}");
            }
        }
        for (label, components, expected) in [
            (
                "invalid fog calibration",
                json!({"scene.fog.v1":{"enabled":true,"size":[0.0,4.0,4.0],"extinction_m_inverse":0.1,"single_scattering_albedo":0.5,"asymmetry":0.0,"samples":8}}),
                "fog volume",
            ),
            (
                "invalid shadow calibration",
                json!({"editor.directional-shadow.v1":{"enabled":true,"center":[0.5,0.5,0.5],"extent":[1.0,0.0,3.0],"up":[0.0,1.0,0.0],"resolution":256,"bias":0.0,"filter":"pcf3x3"}}),
                "directional shadow",
            ),
        ] {
            let mut edited = original.clone();
            for (schema, value) in components.as_object().unwrap() {
                edited["objects"][0]["components"][schema] = value.clone();
            }
            std::fs::write(&scene_path, serde_json::to_vec(&edited).unwrap()).unwrap();
            let response = invoke(&router, "project_validate", json!({}));
            assert_eq!(response["result"]["isError"], true, "{label}: {response}");
            let text = response["result"]["content"][0]["text"]
                .as_str()
                .unwrap_or_default();
            assert!(text.contains(expected), "{label}: {text:?}");
        }
        std::fs::write(&scene_path, serde_json::to_vec(&original).unwrap()).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn mcp_project_validate_accepts_reference_projects_with_authoring_issue_null() {
        for name in [
            "reference-3d-action",
            "reference-interactive-scene",
            "reference-voxel-destruction",
        ] {
            let project = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../examples")
                .join(name)
                .join("project.voxy");
            let server = Arc::new(EngineMcpServer::new(Some(&project), None).unwrap());
            let router = Router::new(server);
            let _ = router.dispatch_sync(&json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": { "protocolVersion": "2025-06-18" }
            }));
            let response = invoke(&router, "project_validate", json!({}));
            assert_eq!(response["result"]["isError"], false, "{name}: {response}");
            let report = &response["result"]["structuredContent"];
            let mut keys: Vec<&str> = report
                .as_object()
                .expect("project report object")
                .keys()
                .map(String::as_str)
                .collect();
            keys.sort_unstable();
            assert_eq!(
                keys,
                [
                    "animationGraphIssue",
                    "assetCount",
                    "authoringIssue",
                    "gameplayIssue",
                    "lightIssue",
                    "migrated",
                    "name",
                    "objectCount",
                    "path",
                    "valid"
                ],
                "{name}: {report}"
            );
            assert_eq!(report["valid"], true, "{name}: {report}");
            for field in [
                "animationGraphIssue",
                "authoringIssue",
                "gameplayIssue",
                "lightIssue",
            ] {
                assert!(report[field].is_null(), "{name}: {field}: {report}");
            }
            assert_eq!(report["migrated"], false, "{name}: {report}");
            assert!(
                report["path"]
                    .as_str()
                    .unwrap_or_default()
                    .ends_with("project.voxy"),
                "{name}: {report}"
            );
            assert!(
                report["objectCount"].as_u64().unwrap_or_default() > 0,
                "{name}: {report}"
            );
            assert!(
                report["assetCount"].as_u64().unwrap_or_default() > 0,
                "{name}: {report}"
            );
        }
    }

    #[test]
    fn mcp_prefab_tools_reject_invalid_overrides_and_accept_valid_override() {
        let dir = temp_dir();
        let router = router();
        let project = prefab_project(&router, &dir);
        let added = invoke(
            &router,
            "prefab_instance_add",
            json!({"id": "inst-1", "asset": "prop"}),
        );
        assert_eq!(added["result"]["isError"], false, "{added}");
        let scene_path = project.join("main.scene.json");
        let before_scene = std::fs::read(&scene_path).unwrap();
        let before_state = invoke(&router, "prefab_scene_get", json!({}));
        for (override_, expected) in prefab_invalid_override_cases() {
            let response = invoke(
                &router,
                "prefab_override_set",
                json!({"instance_id": "inst-1", "target_id": "root", "override": override_}),
            );
            assert_eq!(
                response["result"]["isError"], true,
                "{expected}: {response}"
            );
            let text = response["result"]["content"][0]["text"]
                .as_str()
                .unwrap_or_default();
            assert!(text.contains(expected), "expected {expected:?} in {text:?}");
            assert_eq!(
                std::fs::read(&scene_path).unwrap(),
                before_scene,
                "{expected}"
            );
            assert_eq!(
                invoke(&router, "prefab_scene_get", json!({}))["result"]["structuredContent"],
                before_state["result"]["structuredContent"],
                "{expected}"
            );
        }
        let invalid_add = invoke(
            &router,
            "prefab_instance_add",
            json!({"id": "inst-2", "asset": "prop",
                "overrides": {"root": {"components": {"editor.camera.v1": {"legacy":false,"perspective":true,"target":[0.0,0.0,0.0],"distance":0.0,"yaw":0.0,"pitch":0.0}}}}}),
        );
        assert_eq!(invalid_add["result"]["isError"], true, "{invalid_add}");
        assert_eq!(std::fs::read(&scene_path).unwrap(), before_scene);
        let valid = invoke(
            &router,
            "prefab_override_set",
            json!({"instance_id": "inst-1", "target_id": "root",
                "override": {"components": {"editor.material.v1": {"tint": [0.2, 0.7, 0.3, 1.0], "lit": true}}}}),
        );
        assert_eq!(valid["result"]["isError"], false, "{valid}");
        let state = invoke(&router, "prefab_scene_get", json!({}));
        assert_eq!(
            state["result"]["structuredContent"]["authored"]["instances"][0]["overrides"]["root"]["components"]
                ["editor.material.v1"]["tint"],
            json!([0.2, 0.7, 0.3, 1.0])
        );
        let validated = invoke(&router, "project_validate", json!({}));
        assert_eq!(
            validated["result"]["structuredContent"]["valid"], true,
            "{validated}"
        );
        let applied = invoke(
            &router,
            "prefab_instance_apply",
            json!({"instance_id": "inst-1"}),
        );
        assert_eq!(applied["result"]["isError"], false, "{applied}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn mcp_prefab_instance_apply_rejects_invalid_override_before_writing() {
        let dir = temp_dir();
        let project = dir.join("proj");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(
            project.join("project.voxy"),
            serde_json::to_vec(&json!({
                "version": 1, "name": "Prefab Apply Guard",
                "asset_manifest": "assets.json", "startup_scene": "main.scene.json"
            }))
            .unwrap(),
        )
        .unwrap();
        std::fs::write(
            project.join("assets.json"),
            serde_json::to_vec(&json!({
                "version": 1, "assets": [{"asset": "prop", "source": "prop.prefab"}]
            }))
            .unwrap(),
        )
        .unwrap();
        std::fs::write(
            project.join("prop.prefab"),
            serde_json::to_vec(&json!({
                "version": 1,
                "objects": [{
                    "id": "root", "parent": null, "name": "Root", "active": true,
                    "translation": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0, 1.0],
                    "scale": [1.0, 1.0, 1.0],
                    "components": {"editor.material.v1": {"tint": [1.0, 1.0, 1.0, 1.0], "lit": true}}
                }]
            }))
            .unwrap(),
        )
        .unwrap();
        let scene_path = project.join("main.scene.json");
        std::fs::write(
            &scene_path,
            serde_json::to_vec(&json!({
                "version": 1,
                "objects": [],
                "instances": [{
                    "id": "inst", "asset": "prop", "parent": null,
                    "overrides": {"root": {"components": {"editor.camera.v1": {
                        "legacy": false, "perspective": true, "target": [0.0, 0.0, 0.0],
                        "distance": 0.0, "yaw": 0.0, "pitch": 0.0
                    }}}}
                }]
            }))
            .unwrap(),
        )
        .unwrap();
        let prefab_before = std::fs::read(project.join("prop.prefab")).unwrap();
        let scene_before = std::fs::read(&scene_path).unwrap();
        let server =
            Arc::new(EngineMcpServer::new(Some(&project.join("project.voxy")), None).unwrap());
        let router = Router::new(server);
        let _ = router.dispatch_sync(&json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": { "protocolVersion": "2025-06-18" }
        }));
        let response = invoke(
            &router,
            "prefab_instance_apply",
            json!({"instance_id": "inst"}),
        );
        assert_eq!(response["result"]["isError"], true, "{response}");
        let text = response["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default();
        assert!(text.contains("editor.camera.v1"), "{text}");
        assert_eq!(
            std::fs::read(project.join("prop.prefab")).unwrap(),
            prefab_before
        );
        assert_eq!(std::fs::read(&scene_path).unwrap(), scene_before);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn mcp_undo_and_redo_reject_invalid_targets_and_preserve_state() {
        let dir = temp_dir();
        let router = router();
        let project = dir.join("proj");
        let created = invoke(
            &router,
            "project_create",
            json!({"directory": project.to_string_lossy(), "name": "Undo Validation"}),
        );
        assert_eq!(created["result"]["isError"], false, "{created}");
        let invalid = json!({
            "version": 1,
            "objects": [{
                "id": "cam", "parent": null, "name": "Cam", "active": true,
                "translation": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0, 1.0],
                "scale": [1.0, 1.0, 1.0],
                "components": {"editor.camera.v1": {
                    "legacy": false, "perspective": true, "target": [0.0, 0.0, 0.0],
                    "distance": 0.0, "yaw": 0.0, "pitch": 0.0
                }}
            }]
        });
        std::fs::write(
            project.join("main.scene.json"),
            serde_json::to_vec(&invalid).unwrap(),
        )
        .unwrap();
        let opened = invoke(
            &router,
            "project_open",
            json!({"path": project.join("project.voxy").to_string_lossy()}),
        );
        assert_eq!(opened["result"]["isError"], false, "{opened}");
        let fixed = invoke(
            &router,
            "scene_apply",
            json!({"expected_revision": 0, "edits": [{
                "op": "component_set", "node_id": "cam", "schema": "editor.camera.v1",
                "value": {"legacy": false, "perspective": true, "target": [0.0, 0.0, 0.0],
                    "distance": 2.5, "yaw": 0.0, "pitch": 0.0}
            }]}),
        );
        assert_eq!(fixed["result"]["isError"], false, "{fixed}");
        let before = invoke(&router, "scene_get", json!({}));
        assert_eq!(before["result"]["structuredContent"]["revision"], 1);
        let undo = invoke(&router, "scene_undo", json!({"expected_revision": 1}));
        assert_eq!(undo["result"]["isError"], true, "{undo}");
        let text = undo["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default();
        assert!(text.contains("editor.camera.v1"), "{text}");
        let after = invoke(&router, "scene_get", json!({}));
        assert_eq!(after["result"]["structuredContent"]["revision"], 1);
        assert_eq!(
            after["result"]["structuredContent"]["scene"],
            before["result"]["structuredContent"]["scene"]
        );
        let renamed = invoke(
            &router,
            "scene_apply",
            json!({"expected_revision": 1, "edits": [{"op": "rename", "node_id": "cam", "name": "Camera"}]}),
        );
        assert_eq!(renamed["result"]["isError"], false, "{renamed}");
        let undo_ok = invoke(&router, "scene_undo", json!({"expected_revision": 2}));
        assert_eq!(undo_ok["result"]["isError"], false, "{undo_ok}");
        assert_eq!(undo_ok["result"]["structuredContent"]["revision"], 3);
        let redo_ok = invoke(&router, "scene_redo", json!({"expected_revision": 3}));
        assert_eq!(redo_ok["result"]["isError"], false, "{redo_ok}");
        assert_eq!(redo_ok["result"]["structuredContent"]["revision"], 4);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
