//! High-level OpenCLI workflows (`call`, `rpc`, `codemode`, `check`, `export`, `play`, `editor`)
//! backed directly by in-process [`EngineMcpServer`] and [`CodeModeHandler`].

use super::args::{ParsedFlags, apply_dot_set, expand_value_token, read_bounded_utf8};
use crate::mcp::EngineMcpServer;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use voxy_mcp::code_mode::{CODE_MODE_DEFAULT_TIMEOUT_MS, CODE_MODE_DEFAULT_TOOL_CALLS};
use voxy_mcp::{
    CallToolResult, CodeLanguage, CodeModeHandler, ContentBlock, ExecuteOptions, McpHandler,
    RequestContext, SearchOptions, base64_decode,
};

pub fn normalize_project_path(raw: &str) -> PathBuf {
    let raw_path = PathBuf::from(raw);
    let abs = if raw_path.is_absolute() {
        raw_path
    } else {
        std::env::current_dir().map_or(raw_path, |cwd| cwd.join(raw))
    };
    if abs.is_dir() {
        let candidate = abs.join("project.voxy");
        if candidate.is_file() {
            return candidate;
        }
    }
    abs
}

fn open_engine(project: Option<&str>) -> Result<Arc<EngineMcpServer>, String> {
    crate::mcp::set_stdio_quiet(true);
    let resolved = project.map(normalize_project_path);
    EngineMcpServer::new(resolved.as_deref(), None).map(Arc::new)
}

pub fn run_tools_discovery(flags: &ParsedFlags) -> Result<Value, String> {
    let server = open_engine(flags.first_opt(&["project", "p"]))?;
    let query = flags
        .positionals
        .first()
        .cloned()
        .or_else(|| flags.first_opt(&["query", "q"]).map(ToOwned::to_owned));
    let limit = flags
        .first_opt(&["limit"])
        .map(|s| {
            s.parse::<usize>()
                .map_err(|e| format!("invalid --limit: {e}"))
        })
        .transpose()?
        .unwrap_or(50);
    let opts = SearchOptions {
        query,
        domain: flags.first_opt(&["domain", "d"]).map(ToOwned::to_owned),
        read_only_only: flags.flag(&["read-only"]),
        include_schemas: flags.flag(&["schemas"]),
        include_typescript: flags.flag(&["dts"]),
        include_rush: flags.flag(&["rush"]),
        limit,
    };
    let mut payload = voxy_mcp::search_catalog(server.as_ref(), &opts)?;
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("ok".to_owned(), Value::Bool(true));
    }
    Ok(payload)
}

pub fn run_direct_call(flags: &ParsedFlags) -> Result<Value, String> {
    let tool_name = flags
        .positionals
        .first()
        .ok_or_else(|| "missing <TOOL> name for `voxy call`".to_owned())?;
    let server = open_engine(flags.first_opt(&["project", "p"]))?;
    let mut args_map = build_base_args(flags)?;
    for expr in flags.all_opts(&["set", "s"]) {
        apply_dot_set(&mut args_map, expr)?;
    }
    let ctx = RequestContext::standalone();
    let result = server.call_tool(&ctx, tool_name, Value::Object(args_map))?;
    finalize_tool_result(tool_name, result, flags.first_opt(&["output", "o"]))
}

pub fn run_rpc_domain_call(
    domain: &str,
    short_or_full: &str,
    flags: &ParsedFlags,
) -> Result<Value, String> {
    let server = open_engine(flags.first_opt(&["project", "p"]))?;
    let normalized = short_or_full.replace('-', "_");
    let prefixed = format!("{domain}_{normalized}");
    let tool_name = server
        .list_tools()
        .into_iter()
        .find(|t| t.name == short_or_full || t.name == normalized || t.name == prefixed)
        .map(|t| t.name)
        .ok_or_else(|| format!("unknown RPC tool `{short_or_full}` in domain `{domain}`"))?;

    let mut args_map = Map::new();
    for (k, vals) in &flags.options {
        if matches!(k.as_str(), "project" | "p" | "output" | "o") {
            continue;
        }
        if let Some(last) = vals.last() {
            args_map.insert(k.replace('-', "_"), expand_value_token(last)?);
        }
    }
    for (k, v) in &flags.switches {
        if matches!(k.as_str(), "compact" | "help") {
            continue;
        }
        args_map.insert(k.replace('-', "_"), Value::Bool(*v));
    }
    let ctx = RequestContext::standalone();
    let result = server.call_tool(&ctx, &tool_name, Value::Object(args_map))?;
    finalize_tool_result(&tool_name, result, flags.first_opt(&["output", "o"]))
}

fn build_base_args(flags: &ParsedFlags) -> Result<Map<String, Value>, String> {
    if let Some(inline) = flags.first_opt(&["args", "a"]) {
        let val: Value =
            serde_json::from_str(inline).map_err(|e| format!("invalid `--args` JSON: {e}"))?;
        return val
            .as_object()
            .cloned()
            .ok_or_else(|| "`--args` must be a JSON object".to_owned());
    }
    if let Some(file) = flags.first_opt(&["args-file"]) {
        let text = read_bounded_utf8(Path::new(file))?;
        let val: Value =
            serde_json::from_str(&text).map_err(|e| format!("invalid JSON in `{file}`: {e}"))?;
        return val
            .as_object()
            .cloned()
            .ok_or_else(|| "`--args-file` must contain a JSON object".to_owned());
    }
    Ok(Map::new())
}

fn finalize_tool_result(
    tool_name: &str,
    result: CallToolResult,
    out_path: Option<&str>,
) -> Result<Value, String> {
    if result.is_error {
        let msg = result
            .content
            .iter()
            .find_map(|b| match b {
                ContentBlock::Text { text } => Some(text.clone()),
                _ => None,
            })
            .unwrap_or_else(|| format!("tool `{tool_name}` returned error"));
        return Err(msg);
    }
    let saved = save_first_attachment(&result.content, out_path)?;
    let data = result.structured_content.unwrap_or_else(|| {
        result
            .content
            .iter()
            .find_map(|b| match b {
                ContentBlock::Text { text } => {
                    Some(serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.clone())))
                }
                _ => None,
            })
            .unwrap_or(Value::Null)
    });
    Ok(json!({
        "ok": true,
        "tool": tool_name,
        "data": data,
        "savedAttachment": saved,
    }))
}

fn save_first_attachment(
    blocks: &[ContentBlock],
    out_path: Option<&str>,
) -> Result<Option<String>, String> {
    let Some(out) = out_path else {
        return Ok(None);
    };
    for block in blocks {
        let b64 = match block {
            ContentBlock::Image { data, .. } | ContentBlock::Audio { data, .. } => {
                Some(data.as_str())
            }
            ContentBlock::Resource { resource } => resource.blob.as_deref(),
            _ => None,
        };
        if let Some(raw_b64) = b64 {
            let decoded = base64_decode(raw_b64)?;
            let path = Path::new(out);
            if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("create dir `{}`: {e}", parent.display()))?;
            }
            voxy_assets::save_atomic_file(path, &decoded, 32 * 1024 * 1024)
                .map_err(|e| format!("save attachment `{}`: {e}", path.display()))?;
            return Ok(Some(path.display().to_string()));
        }
    }
    Ok(None)
}

pub fn run_codemode_cli(flags: &ParsedFlags) -> Result<Value, String> {
    let (code, inferred_rush) = load_codemode_source(flags)?;
    let language = match flags.first_opt(&["lang", "language"]) {
        Some("rush") => CodeLanguage::Rush,
        Some("ts" | "typescript") => CodeLanguage::Typescript,
        Some("js" | "javascript") => CodeLanguage::Javascript,
        None | Some("auto") if inferred_rush => CodeLanguage::Rush,
        None | Some("auto") => CodeLanguage::Auto,
        Some(other) => return Err(format!("unsupported `--lang {other}`")),
    };
    let input = match flags.first_opt(&["input", "i"]) {
        Some(raw) => expand_value_token(raw)?,
        None => json!({}),
    };
    if !input.is_object() {
        return Err("`--input` must evaluate to a JSON object".to_owned());
    }
    let timeout_ms = parse_u64_opt(flags, "timeout-ms")?.unwrap_or(CODE_MODE_DEFAULT_TIMEOUT_MS);
    let max_tool_calls =
        parse_usize_opt(flags, "max-calls")?.unwrap_or(CODE_MODE_DEFAULT_TOOL_CALLS);
    let server = open_engine(flags.first_opt(&["project", "p"]))?;
    let cm = CodeModeHandler::new(server);
    let ctx = RequestContext::standalone();
    let report = cm.execute(
        &ctx,
        &ExecuteOptions {
            code,
            language,
            input,
            timeout_ms,
            max_tool_calls,
            read_only: flags.flag(&["read-only"]),
            forward_attachments: true,
        },
    )?;
    let saved = save_first_attachment(&report.raw_attachments, flags.first_opt(&["output", "o"]))?;
    let mut wire = report.to_wire_json();
    if let Some(obj) = wire.as_object_mut() {
        obj.insert("ok".to_owned(), Value::Bool(true));
        if let Some(path) = saved {
            obj.insert("savedAttachment".to_owned(), Value::String(path));
        }
    }
    Ok(wire)
}

fn load_codemode_source(flags: &ParsedFlags) -> Result<(String, bool), String> {
    if let Some(inline) = flags.first_opt(&["eval", "e"]) {
        return Ok((inline.to_owned(), false));
    }
    if let Some(file) = flags.first_opt(&["file", "f"]) {
        let p = Path::new(file);
        let is_rush = p.extension().is_some_and(|ext| ext == "r");
        let code = read_bounded_utf8(p)?;
        return Ok((code, is_rush));
    }
    Err("`voxy codemode` requires `-e <CODE>` or `-f <FILE>`".to_owned())
}

pub fn run_check_cli(flags: &ParsedFlags) -> Result<Value, String> {
    let raw_target = flags
        .positionals
        .first()
        .ok_or_else(|| "`voxy check` requires a <TARGET> path".to_owned())?;
    let path = PathBuf::from(raw_target);
    if path.is_dir() || path.file_name().is_some_and(|n| n == "project.voxy") {
        let desc = normalize_project_path(raw_target);
        let server = EngineMcpServer::new(Some(&desc), None)?;
        let res = server.call_tool(&RequestContext::standalone(), "project_validate", json!({}))?;
        return finalize_tool_result("project_validate", res, None);
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "voxypkg" | "vpak" => check_package_file(&path),
        "json" => check_scene_json(&path),
        "obj" | "gltf" | "glb" | "vmodel" => check_model_file(&path),
        "r" => check_rush_file(&path),
        _ => Err(format!("unsupported check target `{}`", path.display())),
    }
}

fn check_model_file(path: &Path) -> Result<Value, String> {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| e.to_string())?
            .join(path)
    };
    let parent = abs
        .parent()
        .ok_or_else(|| format!("missing parent directory for `{}`", abs.display()))?;
    let file_name = abs
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| format!("non-UTF-8 model filename `{}`", abs.display()))?;
    let provider = voxy_assets::FileInputs::new(parent).map_err(|e| e.to_string())?;
    let source = voxy_assets::SourcePath::new(file_name.to_owned()).map_err(|e| e.to_string())?;
    let mut inputs = voxy_assets::ImportInputs::new(
        crate::import::MODEL_INPUTS,
        crate::import::MODEL_INPUT_BYTES,
    );
    let asset = crate::import::load_from(
        &source,
        &|id, limit| provider.read_optional(id, limit),
        &mut inputs,
    )
    .map_err(|e| {
        format!(
            "model import validation failed for `{}`: {e}",
            path.display()
        )
    })?;
    Ok(json!({
        "ok": true,
        "kind": "model",
        "path": path.display().to_string(),
        "vertices": asset.mesh.vertices().len(),
        "indices": asset.mesh.indices().len(),
        "nodeCount": asset.nodes.len(),
        "imageCount": asset.images.len(),
        "animated": asset.animated.is_some(),
    }))
}

fn check_package_file(path: &Path) -> Result<Value, String> {
    let registry = crate::editor_component_registry().map_err(|e| e.to_string())?;
    let game = crate::HeadlessGame::open_package(path, crate::GameHost::new(registry))
        .map_err(|e| format!("invalid package `{}`: {e}", path.display()))?;
    let snap = game.snapshot().map_err(|e| e.to_string())?;
    let active_scene = game.active_scene_path().map(str::to_owned);
    let _ = game.stop();
    Ok(json!({
        "ok": true,
        "kind": "package",
        "path": path.display().to_string(),
        "activeScenePath": active_scene,
        "objectCount": snap.objects.len(),
    }))
}

fn check_scene_json(path: &Path) -> Result<Value, String> {
    let text = read_bounded_utf8(path)?;
    let registry = crate::editor_component_registry().map_err(|e| e.to_string())?;
    let (prefab_doc, migrated) =
        voxy_scene::PrefabSceneDocument::from_json_migrated(&text, &registry)
            .map_err(|e| format!("scene document invalid: {e}"))?;
    for inst in &prefab_doc.instances {
        if voxy_scene::has_parent_override_cycle(&inst.overrides) {
            return Err(format!(
                "parent override cycle in prefab instance `{}`",
                inst.id.0
            ));
        }
    }
    let (expanded, assets) = if prefab_doc.instances.is_empty() {
        (
            voxy_scene::SceneDocument {
                version: prefab_doc.version,
                objects: prefab_doc.objects.clone(),
            },
            None,
        )
    } else if let Some(parent) = path.parent() {
        let proj_file = normalize_project_path(&parent.display().to_string());
        if proj_file.is_file()
            && let Ok(opened) = crate::project::open_for_editor(&proj_file, &registry)
        {
            let root = opened.root.clone();
            let map: std::collections::BTreeMap<String, String> = opened
                .assets
                .bindings()
                .map(|(k, v)| (k.0.clone(), v.as_str().to_owned()))
                .collect();
            let expanded = prefab_doc
                .expand(&registry, crate::scene_limits::PREFABS, |asset_id| {
                    let rel = map
                        .get(asset_id)
                        .cloned()
                        .unwrap_or_else(|| asset_id.to_owned());
                    let raw = std::fs::read_to_string(root.join(rel))
                        .map_err(|e| voxy_scene::DocumentError::Invalid(e.to_string()))?;
                    voxy_scene::PrefabSceneDocument::from_json_migrated(&raw, &registry)
                        .map(|(d, _)| d)
                })
                .map_err(|e| format!("prefab expansion failed: {e}"))?
                .document;
            (expanded, Some(opened.assets))
        } else {
            // Without project-owned prefab assets only authored objects and
            // self-contained whole-component overrides can be validated.
            let authored = voxy_scene::SceneDocument {
                version: prefab_doc.version,
                objects: prefab_doc.objects.clone(),
            };
            crate::authoring_validate::validate_candidate(&authored, &registry, None)?;
            crate::authoring_validate::validate_prefab_overrides(&prefab_doc, &registry)?;
            return Ok(json!({
                "ok": true,
                "kind": "prefab_scene",
                "path": path.display().to_string(),
                "migrated": migrated.was_migrated(),
                "authoredObjectCount": prefab_doc.objects.len(),
                "instanceCount": prefab_doc.instances.len(),
            }));
        }
    } else {
        (
            voxy_scene::SceneDocument {
                version: prefab_doc.version,
                objects: prefab_doc.objects.clone(),
            },
            None,
        )
    };
    crate::authoring_validate::validate_candidate(&expanded, &registry, assets.as_ref())?;
    Ok(json!({
        "ok": true,
        "kind": "scene",
        "path": path.display().to_string(),
        "migrated": migrated.was_migrated(),
        "objectCount": expanded.objects.len(),
        "instanceCount": prefab_doc.instances.len(),
    }))
}

fn check_rush_file(path: &Path) -> Result<Value, String> {
    let source = read_bounded_utf8(path)?;
    voxy_mcp::check_rush_syntax(&source)?;
    Ok(json!({
        "ok": true,
        "kind": "rush",
        "path": path.display().to_string(),
        "bytes": source.len(),
    }))
}

pub fn run_export_cli(flags: &ParsedFlags) -> Result<Value, String> {
    let raw_proj = flags
        .positionals
        .first()
        .map(String::as_str)
        .or_else(|| flags.first_opt(&["project", "p"]))
        .ok_or_else(|| "`voxy export` requires <PROJECT> path".to_owned())?;
    let out = flags
        .first_opt(&["output", "o"])
        .ok_or_else(|| "`voxy export` requires `-o <OUT.voxypkg | OUT.png>`".to_owned())?;
    let server = open_engine(Some(raw_proj))?;
    let ctx = RequestContext::standalone();
    if has_ext(out, &["voxypkg", "vpak"]) {
        let res = server.call_tool(
            &ctx,
            "package_export_project",
            json!({ "output_path": out }),
        )?;
        return finalize_tool_result("package_export_project", res, None);
    }
    if has_ext(out, &["png"]) {
        if let Some(scene) = flags.first_opt(&["scene"]) {
            let open_res =
                server.call_tool(&ctx, "scene_open_file", json!({ "scene_path": scene }))?;
            if open_res.is_error {
                return finalize_tool_result("scene_open_file", open_res, None);
            }
        }
        let width = parse_u64_opt(flags, "width")?.unwrap_or(800);
        let height = parse_u64_opt(flags, "height")?.unwrap_or(600);
        let res = server.call_tool(
            &ctx,
            "viewport_render_offscreen",
            json!({ "width": width, "height": height }),
        )?;
        return finalize_tool_result("viewport_render_offscreen", res, Some(out));
    }
    Err(format!(
        "unsupported export extension in `{out}`; expected .voxypkg or .png"
    ))
}

pub fn run_play_cli(flags: &ParsedFlags) -> Result<Value, String> {
    let raw_proj = flags
        .positionals
        .first()
        .map(String::as_str)
        .or_else(|| flags.first_opt(&["project", "p"]))
        .ok_or_else(|| "`voxy play` requires <PROJECT_OR_PKG>".to_owned())?;
    let is_pkg = has_ext(raw_proj, &["voxypkg", "vpak"]);
    let server = if is_pkg {
        open_engine(None)?
    } else {
        open_engine(Some(raw_proj))?
    };
    let ctx = RequestContext::standalone();
    let start_args = if is_pkg {
        let pkg_abs = normalize_project_path(raw_proj);
        json!({ "package_path": pkg_abs.display().to_string() })
    } else {
        json!({})
    };
    let started = server.call_tool(&ctx, "play_start", start_args)?;
    let _ = finalize_tool_result("play_start", started, None)?;
    if let Some(scene) = flags.first_opt(&["scene"]) {
        let tr = server.call_tool(
            &ctx,
            "play_transition_scene",
            json!({ "scene_path": scene }),
        )?;
        if let Err(err) = finalize_tool_result("play_transition_scene", tr, None) {
            let _ = server.call_tool(&ctx, "play_stop", json!({}));
            return Err(err);
        }
    }
    if let Some(key) = flags.first_opt(&["key"]) {
        let inp = server.call_tool(
            &ctx,
            "play_input",
            json!({ "focused": true, "key": key, "pressed": true }),
        )?;
        if let Err(err) = finalize_tool_result("play_input", inp, None) {
            let _ = server.call_tool(&ctx, "play_stop", json!({}));
            return Err(err);
        }
    }
    let ticks = parse_u64_opt(flags, "ticks")?.unwrap_or(60);
    let step = server.call_tool(&ctx, "play_step", json!({ "ticks": ticks }))?;
    let step_val = match finalize_tool_result("play_step", step, None) {
        Ok(v) => v["data"].clone(),
        Err(err) => {
            let _ = server.call_tool(&ctx, "play_stop", json!({}));
            return Err(err);
        }
    };
    let snap = server.call_tool(&ctx, "play_snapshot", json!({}))?;
    let snap_val = finalize_tool_result("play_snapshot", snap, None);
    let _ = server.call_tool(&ctx, "play_stop", json!({}));
    let snap_data = snap_val?["data"].clone();
    Ok(json!({
        "ok": true,
        "ticks": ticks,
        "step": step_val,
        "snapshot": snap_data,
    }))
}

pub fn run_editor_cli(flags: &ParsedFlags) -> Result<Value, String> {
    let sub = flags.positionals.first().map_or("status", String::as_str);
    let server = open_engine(flags.first_opt(&["project", "p"]))?;
    let ctx = RequestContext::standalone();
    let live_dir = flags.first_opt(&["live-dir"]);
    match sub {
        "status" => {
            let mut a = Map::new();
            if let Some(d) = live_dir {
                a.insert("live_dir".to_owned(), json!(d));
            }
            let res = server.call_tool(&ctx, "editor_window_status", Value::Object(a))?;
            finalize_tool_result("editor_window_status", res, None)
        }
        "navigation" | "play-navigation" | "play_navigation" => {
            let mut a = Map::new();
            if let Some(d) = live_dir {
                a.insert("live_dir".to_owned(), json!(d));
            }
            let res = server.call_tool(&ctx, "editor_play_navigation", Value::Object(a))?;
            finalize_tool_result("editor_play_navigation", res, None)
        }
        "capture" => {
            let mut a = Map::new();
            if let Some(d) = live_dir {
                a.insert("live_dir".to_owned(), json!(d));
            }
            if let Some(w) = parse_u64_opt(flags, "width")? {
                a.insert("width".to_owned(), json!(w));
            }
            if let Some(h) = parse_u64_opt(flags, "height")? {
                a.insert("height".to_owned(), json!(h));
            }
            let res = server.call_tool(&ctx, "editor_window_capture", Value::Object(a))?;
            finalize_tool_result(
                "editor_window_capture",
                res,
                flags.first_opt(&["output", "o"]),
            )
        }
        other => {
            let cmd = build_editor_command_payload(other, flags)?;
            let mut a = Map::new();
            if let Some(d) = live_dir {
                a.insert("live_dir".to_owned(), json!(d));
            }
            a.insert("command".to_owned(), cmd);
            let res = server.call_tool(&ctx, "editor_window_command", Value::Object(a))?;
            finalize_tool_result("editor_window_command", res, None)
        }
    }
}

fn build_editor_command_payload(sub: &str, flags: &ParsedFlags) -> Result<Value, String> {
    match sub {
        "select" => Ok(json!({ "action": "select", "object_ids": &flags.positionals[1..] })),
        "focus" => Ok(json!({ "action": "focus_bounds" })),
        "reload" => {
            Ok(json!({ "action": "reload_scene", "scene_path": flags.first_opt(&["scene"]) }))
        }
        "save" => Ok(json!({ "action": "save_scene" })),
        "apply-prefab" | "apply_prefab" => Ok(json!({ "action": "apply_prefab" })),
        "profiler" | "toggle-profiler" | "toggle_profiler" => {
            Ok(json!({ "action": "toggle_profiler" }))
        }
        "undo" => Ok(json!({ "action": "undo" })),
        "redo" => Ok(json!({ "action": "redo" })),
        "play" => {
            let on = match flags.positionals.get(1).map(String::as_str) {
                None | Some("on" | "true" | "1" | "start") => true,
                Some("off" | "false" | "0" | "stop") => false,
                Some(other) => return Err(format!("expected `on` or `off`, got `{other}`")),
            };
            Ok(json!({ "action": "set_play", "playing": on }))
        }
        "command" => {
            let raw = flags
                .first_opt(&["json"])
                .ok_or_else(|| "`voxy editor command` requires `--json '{...}'`".to_owned())?;
            serde_json::from_str(raw).map_err(|e| format!("invalid `--json`: {e}"))
        }
        other => Err(format!("unknown `voxy editor` subcommand `{other}`")),
    }
}

fn parse_u64_opt(flags: &ParsedFlags, key: &str) -> Result<Option<u64>, String> {
    flags
        .first_opt(&[key])
        .map(|s| {
            s.parse::<u64>()
                .map_err(|e| format!("invalid `--{key}`: {e}"))
        })
        .transpose()
}

fn parse_usize_opt(flags: &ParsedFlags, key: &str) -> Result<Option<usize>, String> {
    flags
        .first_opt(&[key])
        .map(|s| {
            s.parse::<usize>()
                .map_err(|e| format!("invalid `--{key}`: {e}"))
        })
        .transpose()
}

fn has_ext(raw: &str, candidates: &[&str]) -> bool {
    Path::new(raw)
        .extension()
        .is_some_and(|ext| candidates.iter().any(|c| ext.eq_ignore_ascii_case(c)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_prefab_tests::Temp;

    fn object(id: &str, components: Value) -> Value {
        json!({
            "id": id,
            "parent": null,
            "name": id,
            "active": true,
            "translation": [0.0, 0.0, 0.0],
            "rotation": [0.0, 0.0, 0.0, 1.0],
            "scale": [1.0, 1.0, 1.0],
            "components": components
        })
    }

    fn write_scene(temp: &Temp, name: &str, objects: Vec<Value>) -> PathBuf {
        let path = temp.0.join(name);
        let document = json!({"version": 1, "objects": objects});
        std::fs::write(&path, serde_json::to_vec(&document).unwrap()).unwrap();
        path
    }

    fn polygon() -> Value {
        json!({"vertices": [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]]})
    }

    #[test]
    fn check_scene_json_uses_authoring_validation_and_rejects_bad_navmesh_targets() {
        let temp = Temp::new();
        let liquid = write_scene(
            &temp,
            "liquid.scene.json",
            vec![
                object(
                    "source",
                    json!({"game.liquid-source.v1": {
                        "pulses": [{"start_s": 0.0, "duration_s": 1.0, "volume_m3": 0.001, "speed_m_s": 2.0}],
                        "density_kg_m3": 1000.0,
                        "particle_volume_m3": 0.0001,
                        "nozzle_radius_m": 0.0,
                        "direction": [1.0, 0.0, 0.0],
                        "material_asset": "liquids/water"
                    }}),
                ),
                object(
                    "body",
                    json!({
                        "game.liquid-body.v1": {"mass_kg": 1.0, "initial_velocity_m_s": [0.0, 0.0, 0.0]},
                        "game.liquid-mass.v1": {"parts": [{
                            "mass_kg": 1.0,
                            "center_m": [0.0, 0.0, 0.0],
                            "half_edges_m": [[0.5, 0.5, 0.5], [0.5, 0.5, 0.5], [0.5, 0.5, 0.5]]
                        }]},
                        "game.rigid-point-loads.v1": {"points": [{
                            "root_point_m": [0.0, 0.0, 0.0],
                            "world_force_n": [0.0, -1.0, 0.0],
                            "world_force_rate_n_s": [0.0, 0.0, 0.0]
                        }]}
                    }),
                ),
            ],
        );
        let reported = check_scene_json(&liquid).unwrap();
        assert_eq!(reported["ok"], true);
        assert_eq!(reported["kind"], "scene");

        let invalid_decal = write_scene(
            &temp,
            "bad-decal.scene.json",
            vec![object(
                "decal",
                json!({"game.decal-3d.v1": {
                    "size": [0.0, 1.0],
                    "color": [1.0, 1.0, 1.0, 1.0],
                    "lifetime": 5.0,
                    "fade": true
                }}),
            )],
        );
        let error = check_scene_json(&invalid_decal).unwrap_err();
        assert!(error.contains("game.decal-3d.v1"), "{error}");

        let bad_nav = write_scene(
            &temp,
            "bad-nav.scene.json",
            vec![
                object("poly", json!({"game.nav-polygon.v1": polygon()})),
                object("prop", json!({})),
                object(
                    "link",
                    json!({"game.nav-mesh-link.v1": {
                        "from": "poly",
                        "to": "prop",
                        "midpoint": [0.5, 0.0, 0.5],
                        "cost": 1.0,
                        "bidirectional": true
                    }}),
                ),
            ],
        );
        let error = check_scene_json(&bad_nav).unwrap_err();
        assert!(error.contains("scene navmesh validation failed"), "{error}");
        assert!(
            error.contains("missing navigation mesh link target"),
            "{error}"
        );

        let good_nav = write_scene(
            &temp,
            "good-nav.scene.json",
            vec![
                object("poly-a", json!({"game.nav-polygon.v1": polygon()})),
                object("poly-b", json!({"game.nav-polygon.v1": polygon()})),
                object(
                    "link",
                    json!({"game.nav-mesh-link.v1": {
                        "from": "poly-a",
                        "to": "poly-b",
                        "midpoint": [2.0, 0.0, 0.5],
                        "cost": 1.0,
                        "bidirectional": true
                    }}),
                ),
            ],
        );
        let reported = check_scene_json(&good_nav).unwrap();
        assert_eq!(reported["ok"], true);
    }

    #[test]
    fn check_scene_json_validates_editor_components() {
        let temp = Temp::new();
        let bad_camera = write_scene(
            &temp,
            "bad-camera.scene.json",
            vec![object(
                "cam",
                json!({"editor.camera.v1": {
                    "legacy": false, "perspective": true, "target": [0.0, 0.0, 0.0],
                    "distance": 0.0, "yaw": 0.0, "pitch": 0.0
                }}),
            )],
        );
        let error = check_scene_json(&bad_camera).unwrap_err();
        assert!(error.contains("editor.camera.v1"), "{error}");
        let bad_material = write_scene(
            &temp,
            "bad-material.scene.json",
            vec![object(
                "mat",
                json!({"editor.material.v1": {"tint": [0.5, 0.5, 0.5, 0.5], "lit": true}}),
            )],
        );
        let error = check_scene_json(&bad_material).unwrap_err();
        assert!(error.contains("editor.material.v1"), "{error}");
        let bad_character = write_scene(
            &temp,
            "bad-character.scene.json",
            vec![object(
                "hero",
                json!({"game.character.v1": {
                    "half_extents": [0.0, 0.1, 0.1], "speed": 1.5,
                    "gravity": -9.8, "jump_speed": 3.0
                }}),
            )],
        );
        let error = check_scene_json(&bad_character).unwrap_err();
        assert!(error.contains("game.character.v1"), "{error}");
        let valid_scene = write_scene(
            &temp,
            "valid-editor.scene.json",
            vec![
                object(
                    "cam",
                    json!({"editor.camera.v1": {
                        "legacy": false, "perspective": true, "target": [0.0, 0.0, 0.0],
                        "distance": 2.5, "yaw": 0.0, "pitch": 0.0
                    }}),
                ),
                object(
                    "hero",
                    json!({"game.character.v1": {
                        "half_extents": [0.1, 0.1, 0.1], "speed": 1.5,
                        "gravity": -9.8, "jump_speed": 3.0
                    }}),
                ),
            ],
        );
        let reported = check_scene_json(&valid_scene).unwrap();
        assert_eq!(reported["ok"], true);
        assert_eq!(reported["kind"], "scene");
    }

    #[test]
    fn check_scene_json_validates_raw_prefab_scenes_outside_project() {
        let temp = Temp::new();
        let bad_prefab = temp.0.join("bad-prefab.scene.json");
        std::fs::write(
            &bad_prefab,
            serde_json::to_vec(&json!({
                "version": 1, "objects": [],
                "instances": [{"id": "i", "asset": "missing", "parent": null,
                    "overrides": {"root": {"components": {"editor.camera.v1": {
                        "legacy": false, "perspective": true, "target": [0.0, 0.0, 0.0],
                        "distance": 0.0, "yaw": 0.0, "pitch": 0.0
                    }}}}}]
            }))
            .unwrap(),
        )
        .unwrap();
        let error = check_scene_json(&bad_prefab).unwrap_err();
        assert!(error.contains("editor.camera.v1"), "{error}");
        assert!(error.contains("prefab override"), "{error}");

        let bad_local = temp.0.join("bad-local-prefab.scene.json");
        std::fs::write(
            &bad_local,
            serde_json::to_vec(&json!({
                "version": 1,
                "objects": [object("local", json!({"editor.material.v1": {"tint": [0.5, 0.5, 0.5, 0.5], "lit": true}}))],
                "instances": [{"id": "i", "asset": "missing", "parent": null}]
            }))
            .unwrap(),
        )
        .unwrap();
        let error = check_scene_json(&bad_local).unwrap_err();
        assert!(error.contains("editor.material.v1"), "{error}");

        let good_prefab = temp.0.join("good-prefab.scene.json");
        std::fs::write(
            &good_prefab,
            serde_json::to_vec(&json!({
                "version": 1, "objects": [],
                "instances": [{"id": "i", "asset": "missing", "parent": null,
                    "overrides": {"root": {"translation": [1.0, 0.0, 0.0]}}}]
            }))
            .unwrap(),
        )
        .unwrap();
        let reported = check_scene_json(&good_prefab).unwrap();
        assert_eq!(reported["ok"], true);
        assert_eq!(reported["kind"], "prefab_scene");
        assert_eq!(reported["authoredObjectCount"], 0);
        assert_eq!(reported["instanceCount"], 1);
    }
}
