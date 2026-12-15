//! Project lifecycle and asset manifest management tools for `voxy_mcp`.

use super::state::{
    EngineState, MAX_DOC_BYTES, ProjectSession, SCENE_CAPACITY, ToolOutcome, read_bounded,
    resolve_project_rel,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use voxy_assets::{AssetId, AssetLocations, SourcePath};
use voxy_mcp::{ToolAnnotations, ToolDef};
use voxy_scene::{ComponentRegistry, PrefabSceneDocument, SceneHistory};

pub(crate) fn tool_defs() -> Vec<ToolDef> {
    let mut defs = project_tool_defs();
    defs.extend(asset_tool_defs());
    defs
}

fn project_tool_defs() -> Vec<ToolDef> {
    let ro = ToolAnnotations {
        read_only_hint: Some(true),
        destructive_hint: Some(false),
        idempotent_hint: Some(true),
        open_world_hint: Some(false),
    };
    vec![
        ToolDef::new(
            "project_create",
            "Create a new Voxy project directory (project.voxy, assets.json, main.scene.json) and open it.",
            json!({
                "type": "object",
                "properties": {
                    "directory": { "type": "string" },
                    "name": { "type": "string" },
                    "open": { "type": "boolean", "default": true }
                },
                "required": ["directory", "name"],
                "additionalProperties": false
            }),
        ),
        ToolDef::new(
            "project_open",
            "Open an existing project.voxy file into the session, resetting unsaved history.",
            json!({
                "type": "object",
                "properties": { "path": { "type": "string" } },
                "required": ["path"],
                "additionalProperties": false
            }),
        ),
        ToolDef::new(
            "project_info",
            "Inspect currently active project metadata, scene revision, and open paths.",
            json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        )
        .with_annotations(ro.clone()),
        ToolDef::new(
            "project_validate",
            "Validate strict project assets, scene hierarchy, and gameplay descriptors.",
            json!({
                "type": "object",
                "properties": { "path": { "type": "string" } },
                "additionalProperties": false
            }),
        )
        .with_annotations(ro),
        ToolDef::new(
            "project_update_descriptor",
            "Atomically update active project.voxy fields (name, startup_scene, asset_manifest).",
            json!({
                "type": "object",
                "properties": {
                    "name": { "type": "string" },
                    "startup_scene": { "type": "string" },
                    "asset_manifest": { "type": "string" }
                },
                "additionalProperties": false
            }),
        ),
    ]
}

fn asset_tool_defs() -> Vec<ToolDef> {
    let ro = ToolAnnotations {
        read_only_hint: Some(true),
        destructive_hint: Some(false),
        idempotent_hint: Some(true),
        open_world_hint: Some(false),
    };
    vec![
        ToolDef::new(
            "asset_list",
            "List all assets registered in the active project manifest with size, kind, and BLAKE3 digest.",
            json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        )
        .with_annotations(ro.clone()),
        ToolDef::new(
            "asset_inspect",
            "Inspect detailed metadata, BLAKE3 digest, and imported model/scene structure for a project asset.",
            json!({
                "type": "object",
                "properties": { "asset": { "type": "string" } },
                "required": ["asset"],
                "additionalProperties": false
            }),
        )
        .with_annotations(ro.clone()),
        ToolDef::new(
            "asset_register",
            "Bind or update a project-relative source file in assets.json and reload the active project.",
            json!({
                "type": "object",
                "properties": {
                    "asset": { "type": "string" },
                    "source": { "type": "string" },
                    "replace": { "type": "boolean", "default": true }
                },
                "required": ["asset", "source"],
                "additionalProperties": false
            }),
        ),
        ToolDef::new(
            "asset_remove",
            "Remove an asset ID from assets.json and reload the active project.",
            json!({
                "type": "object",
                "properties": { "asset": { "type": "string" } },
                "required": ["asset"],
                "additionalProperties": false
            }),
        ),
        ToolDef::new(
            "asset_import_settings_get",
            "Read persistent .import.json sidecar settings for a 3D model or WAV audio asset. Model controls report whether geometry and base color texture settings are editable, the model's material keys (controls.materials) and the per-material override limit (controls.material_limit). Per-material overrides live in settings.materials keyed by material key.",
            json!({
                "type": "object",
                "properties": { "asset": { "type": "string" } },
                "required": ["asset"],
                "additionalProperties": false
            }),
        )
        .with_annotations(ro),
        ToolDef::new(
            "asset_import_settings_set",
            "Patch model import settings or write a WAV recipe. Textured animated models allow texture_linear, texture_mips, texture_wrap and texture_anisotropy. Per-material overrides are patched through settings.materials as a JSON map keyed by a key from controls.materials (e.g. {\"materials\":{\"bark\":{\"texture_wrap\":\"mirror\",\"texture_anisotropy\":4}}}); null removes an entry or override field, unset fields inherit model-wide values and at most 32 material entries are stored. Only static models without certified LOD allow geometry changes. Unchanged, unknown-material or unsupported model edits fail.",
            json!({
                "type": "object",
                "properties": {
                    "asset": { "type": "string" },
                    "settings": { "type": "object" }
                },
                "required": ["asset", "settings"],
                "additionalProperties": false
            }),
        ),
    ]
}

pub(crate) fn open_project_session(
    path: &Path,
    registry: &Arc<ComponentRegistry>,
) -> Result<ProjectSession, String> {
    if !path.is_absolute() {
        return Err("project path must be absolute".to_owned());
    }
    let project = crate::project::open_for_editor(path, registry).map_err(|e| e.to_string())?;
    let scene_rel = project.descriptor.startup_scene.clone();
    let scene_path = project
        .root
        .join(&scene_rel)
        .canonicalize()
        .map_err(|e| format!("resolve startup scene: {e}"))?;
    open_scene_session(project, scene_path, scene_rel, registry)
}

pub(crate) fn open_scene_session(
    project: crate::project::OpenProject,
    scene_path: PathBuf,
    scene_rel: PathBuf,
    registry: &Arc<ComponentRegistry>,
) -> Result<ProjectSession, String> {
    let manifest = project
        .descriptor
        .asset_manifest
        .to_str()
        .ok_or("asset manifest path must be UTF-8")?
        .replace(std::path::MAIN_SEPARATOR, "/");
    let id = SourcePath::new(&manifest)
        .map_err(|e| format!("{e:?}"))?
        .observation_id();
    let authoring = crate::prefab_authoring::AuthoringProject::with_package(
        &project.root,
        &crate::InputRecipe::Manifest(id),
        Arc::clone(registry),
        None,
    )
    .map_err(|error| error.to_string())?;
    let observed = authoring
        .load(&scene_path)
        .map_err(|error| error.to_string())?;
    let disk_bytes = read_bounded(&scene_path, MAX_DOC_BYTES)?;
    project.check_manifest_revision(&read_bounded(
        &project.root.join(manifest),
        crate::import::MANIFEST_BYTES,
    )?)?;
    authoring.validate(&observed).map_err(|e| e.to_string())?;
    let is_prefab_composed = !observed.value().source.instances.is_empty();
    let expanded = observed.value().expanded.clone();
    let history = SceneHistory::new(
        expanded.clone(),
        registry,
        SCENE_CAPACITY,
        64,
        crate::scene_limits::HISTORY_BYTES,
    )
    .map_err(|e| e.to_string())?;
    let mut journal = crate::autosave::JournalRevision::default();
    let (pending_autosave, autosave_error) = match crate::autosave::inspect_journal(
        &mut journal,
        &scene_path,
        registry,
        SCENE_CAPACITY,
        crate::scene_limits::PREFABS,
        MAX_DOC_BYTES,
    ) {
        Ok(recovery) => (recovery, None),
        Err(error) => (None, Some(error)),
    };
    Ok(ProjectSession {
        project,
        authoring,
        observed,
        scene_path,
        scene_rel,
        history,
        saved_scene: expanded,
        disk_bytes,
        is_prefab_composed,
        revision: 0,
        camera_override: None,
        journal,
        pending_autosave,
        autosave_error,
    })
}

pub(crate) fn dispatch(
    state: &mut EngineState,
    name: &str,
    arguments: Value,
) -> Result<ToolOutcome, String> {
    match name {
        "project_create" => project_create(state, arguments),
        "project_open" => project_open(state, arguments),
        "project_info" => project_info(state, arguments),
        "project_validate" => project_validate(state, arguments),
        "project_update_descriptor" => project_update_descriptor(state, arguments),
        "asset_list" => asset_list(state, arguments),
        "asset_inspect" => asset_inspect(state, arguments),
        "asset_register" => asset_register(state, arguments),
        "asset_remove" => asset_remove(state, arguments),
        "asset_import_settings_get" => asset_import_settings_get(state, arguments),
        "asset_import_settings_set" => asset_import_settings_set(state, arguments),
        _ => Err(format!("unknown project/asset tool: {name}")),
    }
}

fn project_create(state: &mut EngineState, arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        directory: String,
        name: String,
        #[serde(default = "yes")]
        open: bool,
    }
    const fn yes() -> bool {
        true
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    if args.open && state.terrain.is_some() {
        return Err("close the terrain with world_close before switching projects".into());
    }
    let path = crate::project::create(Path::new(&args.directory), &args.name)
        .map_err(|e| format!("project_create: {e}"))?;
    let abs = path.canonicalize().unwrap_or(path);
    if args.open {
        let session = open_project_session(&abs, &state.registry)?;
        state.project = Some(session);
        let summary = project_summary(state.require_project()?);
        return Ok(ToolOutcome::ok(json!({
            "created": abs.display().to_string(),
            "opened": true,
            "project": summary,
        }))
        .with_updates(&[
            "voxy://project/descriptor",
            "voxy://project/assets",
            "voxy://project/scene",
        ])
        .with_list_changed());
    }
    Ok(ToolOutcome::ok(json!({
        "created": abs.display().to_string(),
        "opened": false,
    })))
}

fn project_open(state: &mut EngineState, arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        path: String,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    if state.terrain.is_some() {
        return Err("close the terrain with world_close before switching projects".into());
    }
    let session = open_project_session(Path::new(&args.path), &state.registry)?;
    state.project = Some(session);
    let summary = project_summary(state.require_project()?);
    Ok(ToolOutcome::ok(summary)
        .with_updates(&[
            "voxy://project/descriptor",
            "voxy://project/assets",
            "voxy://project/scene",
        ])
        .with_list_changed())
}

fn project_info(state: &mut EngineState, arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Empty {}
    let _: Empty = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    Ok(ToolOutcome::ok(project_summary(state.require_project()?)))
}

fn project_validate(state: &mut EngineState, arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        path: Option<String>,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let target = match args.path {
        Some(p) => PathBuf::from(p),
        None => state.require_project()?.project.descriptor_path.clone(),
    };
    let opened = crate::project::open(&target, &state.registry).map_err(|e| e.to_string())?;
    let loaded = opened
        .scene
        .load(&state.registry, SCENE_CAPACITY)
        .map_err(|e| format!("scene load failed: {e}"))?;
    let graph_issue = opened
        .validate_model_graphs(&loaded.graph)
        .err()
        .map(|e| e.to_string());
    let report = crate::authoring_validate::project_report(&loaded, Some(&opened.assets));
    let valid = report.valid() && graph_issue.is_none();
    Ok(ToolOutcome::ok(json!({
        "valid": valid,
        "animationGraphIssue": graph_issue,
        "path": target.display().to_string(),
        "name": opened.descriptor.name,
        "migrated": opened.migrated,
        "objectCount": opened.scene.objects.len(),
        "assetCount": opened.assets.bindings().count(),
        "gameplayIssue": report.gameplay,
        "lightIssue": report.light,
        "authoringIssue": report.authoring,
    })))
}

fn project_update_descriptor(
    state: &mut EngineState,
    arguments: Value,
) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        name: Option<String>,
        startup_scene: Option<String>,
        asset_manifest: Option<String>,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let registry = state.registry.clone();
    let session = state.require_project_mut()?;
    session.require_clean_sources()?;
    let _guard = session.journal.lock(&session.scene_path)?;
    let _descriptor_lock = crate::autosave::lock_authoring_file(&session.project.descriptor_path)?;
    let mut descriptor = session.project.descriptor.clone();
    if let Some(name) = args.name {
        descriptor.name = name;
    }
    if let Some(startup) = args.startup_scene {
        descriptor.startup_scene = PathBuf::from(startup);
    }
    if let Some(manifest) = args.asset_manifest {
        descriptor.asset_manifest = PathBuf::from(manifest);
    }
    session
        .project
        .save_descriptor(&descriptor, &registry)
        .map_err(|e| e.to_string())?;
    let reopened = open_project_session(&session.project.descriptor_path, &registry)?;
    *session = reopened;
    Ok(ToolOutcome::ok(project_summary(session))
        .with_updates(&["voxy://project/descriptor", "voxy://project/scene"])
        .with_list_changed())
}

pub(crate) fn project_summary(session: &ProjectSession) -> Value {
    json!({
        "name": session.project.descriptor.name,
        "root": session.project.root.display().to_string(),
        "descriptorPath": session.project.descriptor_path.display().to_string(),
        "startupScene": session.project.descriptor.startup_scene.display().to_string(),
        "activeScene": session.scene_rel.display().to_string(),
        "assetManifest": session.project.descriptor.asset_manifest.display().to_string(),
        "migrated": session.project.migrated,
        "revision": session.revision,
        "dirty": session.dirty(),
        "isPrefabComposed": session.is_prefab_composed,
        "hasAutosaveRecovery": session.pending_autosave.is_some(),
        "autosaveError": session.autosave_error,
        "objectCount": session.current_scene().objects.len(),
        "assetCount": session.project.assets.bindings().count(),
    })
}

fn asset_list(state: &mut EngineState, arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Empty {}
    let _: Empty = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let session = state.require_project()?;
    let items: Vec<Value> = session
        .project
        .assets
        .bindings()
        .map(|(id, source)| asset_row(&session.project.root, &id.0, source.as_str()))
        .collect();
    Ok(ToolOutcome::ok(json!({ "assets": items })))
}

fn asset_inspect(state: &mut EngineState, arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        asset: String,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let session = state.require_project()?;
    let source = session
        .project
        .assets
        .source(&AssetId(args.asset.clone()))
        .ok_or_else(|| format!("unknown asset ID: {}", args.asset))?;
    let mut row = asset_row(&session.project.root, &args.asset, source.as_str());
    let abs = session.project.root.join(source.as_str());
    if let Some(ext) = abs.extension().and_then(|e| e.to_str()) {
        match ext.to_ascii_lowercase().as_str() {
            "obj" | "gltf" | "glb" => {
                let sp = SourcePath::new(source.as_str()).map_err(|e| e.to_string())?;
                let mut inputs = voxy_assets::ImportInputs::new(
                    crate::import::MODEL_INPUTS,
                    crate::import::MODEL_INPUT_BYTES,
                );
                let provider = voxy_assets::FileInputs::new(&session.project.root)
                    .map_err(|e| e.to_string())?;
                if let Ok(imported) = crate::import::load_from(
                    &sp,
                    &|id, limit| provider.read_optional(id, limit),
                    &mut inputs,
                ) {
                    row["model"] = json!({
                        "nodes": imported.nodes.len(),
                        "vertices": imported.mesh.vertices().len(),
                        "indices": imported.mesh.indices().len(),
                        "textures": imported.images.len(),
                        "animations": imported.animated.as_ref().map_or(0, |a| a.animations.len()),
                        "materials": imported.material_keys(),
                    });
                }
            }
            "json" if abs.exists() => {
                if let Ok(raw) = read_bounded(&abs, MAX_DOC_BYTES)
                    && let Ok(doc) = serde_json::from_slice::<PrefabSceneDocument>(&raw)
                {
                    row["scene"] = json!({
                        "objects": doc.objects.len(),
                        "prefabInstances": doc.instances.len(),
                    });
                }
            }
            _ => {}
        }
    }
    Ok(ToolOutcome::ok(row))
}

fn asset_register(state: &mut EngineState, arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        asset: String,
        source: String,
        #[serde(default = "yes")]
        replace: bool,
    }
    const fn yes() -> bool {
        true
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let registry = state.registry.clone();
    let session = state.require_project()?;
    let root = session.project.root.clone();
    let descriptor_path = session.project.descriptor_path.clone();
    let manifest_path = session.manifest_path();
    let resolved = resolve_project_rel(&root, &args.source, true)?;
    let _ = resolved;
    let source_path = SourcePath::new(args.source.clone()).map_err(|e| format!("{e:?}"))?;
    let mut next = AssetLocations::new(
        crate::import::MANIFEST_ENTRIES,
        crate::import::MANIFEST_BYTES,
    );
    let mut updated = false;
    for (id, src) in session.project.assets.bindings() {
        if id.0 == args.asset {
            if !args.replace {
                return Err(format!("asset `{}` already exists", args.asset));
            }
            updated = true;
            next.bind(id.clone(), source_path.clone())
                .map_err(|e| format!("{e:?}"))?;
        } else {
            next.bind(id.clone(), src.clone())
                .map_err(|e| format!("{e:?}"))?;
        }
    }
    if !updated {
        next.bind(AssetId(args.asset.clone()), source_path)
            .map_err(|e| format!("{e:?}"))?;
    }
    save_manifest_and_reopen(state, &descriptor_path, &manifest_path, &next, &registry)?;
    Ok(ToolOutcome::ok(json!({
        "registered": args.asset,
        "source": args.source,
        "replaced": updated,
    }))
    .with_updates(&["voxy://project/assets"])
    .with_list_changed())
}

fn asset_remove(state: &mut EngineState, arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        asset: String,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let registry = state.registry.clone();
    let session = state.require_project()?;
    let descriptor_path = session.project.descriptor_path.clone();
    let manifest_path = session.manifest_path();
    let mut next = AssetLocations::new(
        crate::import::MANIFEST_ENTRIES,
        crate::import::MANIFEST_BYTES,
    );
    let mut removed = false;
    for (id, src) in session.project.assets.bindings() {
        if id.0 == args.asset {
            removed = true;
        } else {
            next.bind(id.clone(), src.clone())
                .map_err(|e| format!("{e:?}"))?;
        }
    }
    if !removed {
        return Err(format!("unknown asset `{}`", args.asset));
    }
    save_manifest_and_reopen(state, &descriptor_path, &manifest_path, &next, &registry)?;
    Ok(ToolOutcome::ok(json!({ "removed": args.asset }))
        .with_updates(&["voxy://project/assets"])
        .with_list_changed())
}

fn save_manifest_and_reopen(
    state: &mut EngineState,
    descriptor_path: &Path,
    manifest_path: &Path,
    locations: &AssetLocations,
    registry: &Arc<ComponentRegistry>,
) -> Result<(), String> {
    let session = state.require_project()?;
    let _scene = session.journal.lock(&session.scene_path)?;
    let _manifest = crate::autosave::lock_authoring_file(manifest_path)?;
    session.require_clean_sources()?;
    let limit = crate::import::MANIFEST_BYTES;
    let before = read_bounded(manifest_path, limit)?;
    session.project.check_manifest_revision(&before)?;
    let encoded = locations
        .to_json(limit)
        .map_err(|e| format!("encode manifest: {e:?}"))?;
    voxy_assets::save_atomic_file(manifest_path, encoded.as_bytes(), limit)
        .map_err(|e| format!("save manifest: {e}"))?;
    // Reopen the active file, which may differ from the project's startup
    // scene. Both must remain valid, including their transitive prefab inputs.
    let refreshed = crate::project::open_for_editor(descriptor_path, registry)
        .map_err(|error| error.to_string())
        .and_then(|project| {
            open_scene_session(
                project,
                session.scene_path.clone(),
                session.scene_rel.clone(),
                registry,
            )
        });
    match refreshed {
        Ok(mut opened) => {
            opened.revision = session.revision + 1;
            opened.camera_override.clone_from(&session.camera_override);
            state.project = Some(opened);
            Ok(())
        }
        Err(error) => {
            if read_bounded(manifest_path, limit)? != encoded.as_bytes() {
                return Err(format!(
                    "{error}. External manifest change prevents rollback"
                ));
            }
            voxy_assets::save_atomic_file(manifest_path, &before, limit)
                .map_err(|restore| format!("{error}. Failed to restore manifest: {restore}"))?;
            Err(format!("{error}. Original manifest restored"))
        }
    }
}

pub(crate) fn asset_row(root: &Path, id: &str, source: &str) -> Value {
    let ext = Path::new(source)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let file = resolve_project_rel(root, source, true)
        .ok()
        .and_then(|path| {
            fs::metadata(&path)
                .ok()
                .filter(fs::Metadata::is_file)
                .map(|m| (path, m.len()))
        });
    let bytes = file.as_ref().map(|(_, len)| *len);
    let digest = file
        .as_ref()
        .filter(|(_, len)| *len <= crate::import::SOURCE_BYTES as u64)
        .and_then(|(path, _)| read_bounded(path, crate::import::SOURCE_BYTES).ok())
        .map(|data| blake3::hash(&data).to_hex().to_string());
    let exists = file.is_some();
    json!({
        "asset": id,
        "source": source,
        "kind": ext,
        "exists": exists,
        "bytes": bytes,
        "blake3": digest,
    })
}

fn resolve_asset_sidecar(
    session: &ProjectSession,
    asset: &str,
) -> Result<(String, PathBuf, bool), String> {
    let source = session
        .project
        .assets
        .source(&AssetId(asset.to_owned()))
        .ok_or_else(|| format!("unknown asset `{asset}`"))?;
    let ext = Path::new(source.as_str())
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let is_audio = ext == "wav";
    if !is_audio && !matches!(ext.as_str(), "obj" | "gltf" | "glb" | "vmodel") {
        return Err(format!(
            "asset `{asset}` (`{}`) does not use model/audio import settings",
            source.as_str()
        ));
    }
    let rel = format!("{}.import.json", source.as_str());
    let abs = resolve_project_rel(&session.project.root, &rel, false)?;
    Ok((rel, abs, is_audio))
}

fn model_for_settings(
    session: &ProjectSession,
    asset: &str,
) -> Result<voxy_assets::ImportedAsset<crate::import::EditorAsset>, String> {
    session.project.check_manifest_revision(&read_bounded(
        &session.manifest_path(),
        crate::import::MANIFEST_BYTES,
    )?)?;
    let source = session
        .project
        .assets
        .source(&AssetId(asset.to_owned()))
        .ok_or("unknown model")?;
    let provider =
        voxy_assets::FileInputs::new(&session.project.root).map_err(|e| e.to_string())?;
    let mut inputs = voxy_assets::ImportInputs::new(
        crate::import::MODEL_INPUTS,
        crate::import::MODEL_INPUT_BYTES,
    );
    let model = crate::import::load_from(
        source,
        &|id, limit| provider.read_optional(id, limit),
        &mut inputs,
    )
    .map_err(|e| e.to_string())?;
    inputs
        .finish(model, |id, limit| provider.read(id, limit))
        .map_err(|e| format!("model changed during import: {e:?}"))
}

fn asset_import_settings_get(state: &EngineState, arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        asset: String,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let session = state.require_project()?;
    let (rel, _, is_audio) = resolve_asset_sidecar(session, &args.asset)?;
    let provider =
        voxy_assets::FileInputs::new(&session.project.root).map_err(|e| e.to_string())?;
    let bytes = provider.read_optional(&AssetId(rel.clone()), 4096)?;
    let exists = bytes.is_some();
    let (settings, controls) = if is_audio {
        let cfg = if let Some(raw) = bytes {
            voxy_gameplay::AudioImportConfig::from_json(&raw).map_err(|e| e.to_string())?
        } else {
            voxy_gameplay::AudioImportConfig {
                version: 1,
                max_input_bytes: 8 * 1024 * 1024,
                max_frames: 480_000,
                max_filter_evaluations: 480_000 * 65,
            }
        };
        (
            serde_json::to_value(cfg).map_err(|e| e.to_string())?,
            Value::Null,
        )
    } else {
        let controls = model_for_settings(session, &args.asset).map(|model| {
            let keys = model.value().material_keys();
            let defaults = crate::audio_settings::model_defaults(model.value());
            let fields = crate::audio_settings::ModelFields::for_asset(model.value());
            (fields, keys, defaults)
        });
        let cfg = if let Some(raw) = bytes {
            crate::import::ModelImportConfig::from_json(&raw)?
        } else {
            controls
                .as_ref()
                .ok()
                .map_or_else(Default::default, |(_, _, defaults)| *defaults)
        };
        let (geometry, texture, materials, reason) = match controls.as_ref() {
            Ok((Ok(fields), keys, _)) => (fields.allows(0), fields.allows(3), keys.clone(), None),
            Ok((Err(reason), keys, _)) => (false, false, keys.clone(), Some(reason.clone())),
            Err(reason) => (false, false, Vec::new(), Some(reason.clone())),
        };
        let details = json!({
            "geometry":geometry,
            "texture":texture,
            "materials":materials,
            "material_limit":voxy_model::MAX_MATERIAL_OVERRIDES,
            "reason":reason
        });
        (
            serde_json::to_value(cfg).map_err(|e| e.to_string())?,
            details,
        )
    };
    Ok(ToolOutcome::ok(json!({
        "asset": args.asset,
        "kind": if is_audio { "audio" } else { "model" },
        "sidecar": rel,
        "sidecarExists": exists,
        "controls": controls,
        "settings": settings,
    })))
}

fn asset_import_settings_set(
    state: &mut EngineState,
    arguments: Value,
) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        asset: String,
        settings: Value,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let session = state.require_project()?;
    let (rel, abs, is_audio) = resolve_asset_sidecar(session, &args.asset)?;
    let normalized = if is_audio {
        let mut val = args.settings;
        if let Some(map) = val.as_object_mut() {
            map.entry("version").or_insert_with(|| json!(1));
        }
        let cfg: voxy_gameplay::AudioImportConfig =
            serde_json::from_value(val).map_err(|e| e.to_string())?;
        cfg.settings(48_000).map_err(|e| e.to_string())?;
        cfg.save_file(&abs).map_err(|e| e.to_string())?;
        serde_json::to_value(cfg).map_err(|e| e.to_string())?
    } else {
        let snapshot = model_for_settings(session, &args.asset)?;
        let mut draft = session
            .authoring
            .model_settings_draft(&args.asset)
            .map_err(|e| e.to_string())?;
        if draft.source != rel {
            return Err("model path changed, reopen the project".into());
        }
        if !draft.sidecar_existed {
            draft.config = crate::audio_settings::model_defaults(snapshot.value());
        }
        let before = draft.config;
        let mut base = serde_json::to_value(draft.config).map_err(|e| e.to_string())?;
        super::state::json_merge_patch(&mut base, args.settings);
        draft.config = serde_json::from_value(base).map_err(|e| e.to_string())?;
        let known = snapshot.value().material_keys();
        for (key, settings) in draft.config.materials.iter() {
            if settings.is_empty() || before.materials.get(key) == Some(settings) {
                continue;
            }
            if !known.iter().any(|candidate| candidate == key) {
                return Err(format!(
                    "unknown model material {key:?}; controls.materials lists available keys"
                ));
            }
        }
        session
            .authoring
            .save_model_settings(
                &AssetId(args.asset.clone()),
                &snapshot,
                &draft,
                &std::collections::BTreeMap::new(),
            )
            .map_err(|e| e.to_string())?;
        serde_json::to_value(draft.config).map_err(|e| e.to_string())?
    };
    Ok(ToolOutcome::ok(json!({
        "asset": args.asset,
        "sidecar": rel,
        "settings": normalized,
    }))
    .with_updates(&["voxy://project/assets"]))
}

#[cfg(test)]
#[test]
fn animated_texture_controls_reject_geometry_patches_and_keep_authored_values() {
    let temp = crate::project_prefab_tests::Temp::new();
    let root = temp.0.join("game");
    let path = crate::audio_settings::tests::textured_project(&root);
    let mut state = EngineState::new(Arc::new(crate::editor_component_registry().unwrap()));
    project_open(&mut state, json!({"path":path})).unwrap();
    let get = |state: &EngineState| {
        asset_import_settings_get(state, json!({"asset":"fox"}))
            .unwrap()
            .structured
    };
    let before = get(&state);
    assert_eq!(before["controls"]["geometry"], false);
    assert_eq!(before["controls"]["texture"], true);
    let file = root.join("fox.glb.import.json");
    let original = fs::read(&file).unwrap();
    for patch in [
        json!({"uniform_scale":1.}),
        json!({"flip_v":false,"texture_linear":false}),
        json!({"normals":"calculate"}),
        json!({"texture_mips":true}),
    ] {
        assert!(
            asset_import_settings_set(&mut state, json!({"asset":"fox","settings":patch})).is_err()
        );
        assert_eq!(fs::read(&file).unwrap(), original);
    }
    asset_import_settings_set(&mut state,json!({"asset":"fox","settings":{"texture_wrap":"mirror","texture_linear":false,"texture_mips":false}})).unwrap();
    let result = get(&state);
    for key in ["uniform_scale", "flip_v", "swap_yz", "normals"] {
        assert_eq!(result["settings"][key], before["settings"][key]);
    }
    assert_eq!(result["settings"]["texture_wrap"], "mirror");
    assert_eq!(result["settings"]["texture_mips"], false);
}

#[cfg(test)]
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "MCP validation, merge-patch and legacy-sidecar scenarios share one project fixture"
)]
fn per_material_import_settings_roundtrip_and_validation_through_mcp() {
    let temp = crate::project_prefab_tests::Temp::new();
    let root = temp.0.join("game");
    let path = crate::audio_settings::tests::textured_project(&root);
    let mut state = EngineState::new(Arc::new(crate::editor_component_registry().unwrap()));
    project_open(&mut state, json!({"path": path})).unwrap();
    let get = |state: &EngineState| {
        asset_import_settings_get(state, json!({"asset": "fox"}))
            .unwrap()
            .structured
    };
    let set = |state: &mut EngineState, patch: Value| {
        asset_import_settings_set(state, json!({"asset": "fox", "settings": patch}))
    };
    let before = get(&state);
    assert_eq!(before["controls"]["materials"], json!(["fox_material"]));
    assert_eq!(before["controls"]["material_limit"], 32);
    assert_eq!(before["controls"]["texture"], true);
    let file = root.join("fox.glb.import.json");
    let original = fs::read(&file).unwrap();

    // Unknown material keys, invalid overrides and malformed maps fail before writing.
    for patch in [
        json!({"materials": {"missing": {"texture_wrap": "repeat"}}}),
        json!({"materials": {"fox_material": {"texture_anisotropy": 17}}}),
        json!({"materials": {"fox_material": {"texture_linear": false, "texture_anisotropy": 4}}}),
        json!({"materials": {"bad/key": {"texture_wrap": "repeat"}}}),
        json!({"materials": []}),
    ] {
        assert!(set(&mut state, patch).is_err());
        assert_eq!(fs::read(&file).unwrap(), original);
    }

    let result = set(
        &mut state,
        json!({"materials": {"fox_material": {
            "texture_wrap": "mirror",
            "texture_linear": true,
            "texture_mips": true,
            "texture_anisotropy": 4
        }}}),
    )
    .unwrap();
    assert_eq!(
        result.structured["settings"]["materials"]["fox_material"]["texture_wrap"],
        "mirror"
    );
    let after = get(&state);
    for key in [
        "uniform_scale",
        "flip_v",
        "swap_yz",
        "normals",
        "texture_wrap",
        "texture_linear",
        "texture_mips",
        "texture_anisotropy",
    ] {
        assert_eq!(after["settings"][key], before["settings"][key], "{key}");
    }
    assert_eq!(
        after["settings"]["materials"]["fox_material"]["texture_anisotropy"],
        4
    );
    assert_eq!(after["controls"]["materials"], json!(["fox_material"]));

    // Nested merge patch keeps unspecified override fields; null clears a field or entry.
    set(
        &mut state,
        json!({"materials": {"fox_material": {"texture_anisotropy": null}}}),
    )
    .unwrap();
    let cleared_field = get(&state);
    assert_eq!(
        cleared_field["settings"]["materials"]["fox_material"]["texture_wrap"],
        "mirror"
    );
    assert!(
        cleared_field["settings"]["materials"]["fox_material"]
            .get("texture_anisotropy")
            .is_none()
    );
    set(&mut state, json!({"materials": {"fox_material": null}})).unwrap();
    let cleared = get(&state);
    assert!(cleared["settings"].get("materials").is_none());
    let saved = crate::import::ModelImportConfig::from_json(&fs::read(&file).unwrap()).unwrap();
    assert_eq!(serde_json::to_value(saved).unwrap(), before["settings"]);

    // Legacy sidecars without materials load unchanged and accept new overrides.
    let legacy = crate::import::ModelImportConfig {
        texture_wrap: voxy_render::TextureWrap::Repeat,
        ..Default::default()
    };
    crate::import::save_model_settings(&legacy, &file).unwrap();
    let legacy_get = get(&state);
    assert!(legacy_get["settings"].get("materials").is_none());
    assert_eq!(legacy_get["controls"]["materials"], json!(["fox_material"]));
    set(
        &mut state,
        json!({"materials": {"fox_material": {"texture_wrap": "clamp"}}}),
    )
    .unwrap();
    let extended = get(&state);
    assert_eq!(extended["settings"]["texture_wrap"], "repeat");
    assert_eq!(
        extended["settings"]["materials"]["fox_material"]["texture_wrap"],
        "clamp"
    );
    set(&mut state, json!({"materials": {"fox_material": null}})).unwrap();
    assert!(!fs::read_to_string(&file).unwrap().contains("materials"));

    // Non-material model-wide edits and unchanged patches keep their previous behavior.
    let before_edit = get(&state)["settings"].clone();
    assert!(set(&mut state, json!({"texture_wrap": "repeat"})).is_err());
    assert_eq!(get(&state)["settings"], before_edit);
    set(&mut state, json!({"texture_wrap": "mirror"})).unwrap();
    assert_eq!(get(&state)["settings"]["texture_wrap"], "mirror");
}
