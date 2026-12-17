//! Comprehensive Voxy Engine & Editor MCP server covering projects, assets, scenes,
//! all component schemas, prefabs, HeadlessGame Play, packages, and offscreen/live rendering.

mod animation;
mod catalog;
mod play_package;
mod prefabs;
mod projects_assets;
mod render;
mod scene_ops;
pub(crate) mod schemas;
pub(crate) mod state;
mod ui;
mod world;

use serde_json::Value;
use state::{EngineState, ToolOutcome};
use std::path::Path;
use std::sync::{Arc, Mutex};
use voxy_mcp::{
    CallToolResult, CompleteParams, CompletionValues, ContentBlock, DEFAULT_PAGE_SIZE,
    GetPromptResult, LogLevel, McpHandler, PromptDef, RequestContext, ResourceContents,
    ResourceDef, ResourceTemplateDef, RpcError, ServerConfig, ToolDef, extract_codemode_flag,
    parse_transport_args, serve_maybe_codemode,
};

#[derive(Debug)]
pub struct EngineMcpServer {
    state: Mutex<EngineState>,
    config: ServerConfig,
    tools: Vec<ToolDef>,
}

impl EngineMcpServer {
    pub fn new(initial_project: Option<&Path>, page_size: Option<usize>) -> Result<Self, String> {
        let registry = Arc::new(crate::editor_component_registry().map_err(|e| e.to_string())?);
        let mut engine_state = EngineState::new(Arc::clone(&registry));
        if let Some(path) = initial_project {
            engine_state.project = Some(projects_assets::open_project_session(path, &registry)?);
        }
        let mut tools = projects_assets::tool_defs();
        tools.extend(animation::tool_defs());
        tools.extend(scene_ops::tool_defs());
        tools.extend(prefabs::tool_defs());
        tools.extend(play_package::tool_defs());
        tools.extend(render::tool_defs());
        tools.extend(ui::tool_defs());
        tools.extend(world::tool_defs());
        let config = ServerConfig::new("voxy-engine", "0.1.0")
            .with_title("Voxy Engine & Editor MCP")
            .with_instructions(
                "Unified Voxy Engine & Editor MCP (`2025-11-25`). Use semantic UI inspection and revision-checked actions to test layouts, text, hit targets and Play without images. Use world_create and world_inspect for a separate procedural terrain document with mesh, lighting, collision and persistence checks. Covers projects, asset manifests, scene graphs + undo/redo/save, all registered components, non-destructive prefab composition (create/add/override/clear/apply), HeadlessGame Play stepping/inputs/snapshots, .voxypkg package export, offscreen viewport renders (`capture: \"offscreen\"`), and live voxy_editor window status/capture/commands (`capture: \"live_window\"`) including read-only Play navigation diagnostics (`editor_play_navigation`).",
            )
            .with_page_size(page_size.unwrap_or(DEFAULT_PAGE_SIZE));
        Ok(Self {
            state: Mutex::new(engine_state),
            config,
            tools,
        })
    }

    fn apply_outcome(
        ctx: &RequestContext,
        tool_name: &str,
        outcome: ToolOutcome,
    ) -> CallToolResult {
        ctx.log(
            LogLevel::Info,
            "voxy.mcp",
            serde_json::json!({ "tool": tool_name, "updated": outcome.updated_uris }),
        );
        for uri in &outcome.updated_uris {
            ctx.notify_resource_updated(uri);
        }
        if outcome.list_changed {
            ctx.notify_resources_list_changed();
        }
        let summary_text = serde_json::to_string_pretty(&outcome.structured)
            .unwrap_or_else(|_| outcome.structured.to_string());
        let mut content = vec![ContentBlock::Text { text: summary_text }];
        content.extend(outcome.extra_content);
        CallToolResult {
            content,
            structured_content: Some(outcome.structured),
            is_error: false,
        }
    }
}

impl McpHandler for EngineMcpServer {
    fn config(&self) -> ServerConfig {
        self.config.clone()
    }

    fn list_tools(&self) -> Vec<ToolDef> {
        self.tools.clone()
    }

    #[expect(
        clippy::too_many_lines,
        reason = "MCP dispatch catalog is one explicit audit surface"
    )]
    fn call_tool(
        &self,
        ctx: &RequestContext,
        name: &str,
        arguments: Value,
    ) -> Result<CallToolResult, String> {
        if name == "animation_state_machine_validate" {
            let outcome = animation::run(&arguments)?;
            return Ok(Self::apply_outcome(ctx, name, outcome));
        }
        if name == "animation_state_machine_graph_svg" {
            let root = {
                let guard = self
                    .state
                    .lock()
                    .map_err(|_| "engine MCP state poisoned".to_owned())?;
                guard
                    .project
                    .as_ref()
                    .ok_or("no project is open")?
                    .project
                    .root
                    .clone()
            };
            let outcome = animation::graph_svg(&arguments, &root)?;
            return Ok(Self::apply_outcome(ctx, name, outcome));
        }
        if name == "animation_state_machine_layout" {
            let outcome = animation::layout(&arguments)?;
            return Ok(Self::apply_outcome(ctx, name, outcome));
        }
        if matches!(
            name,
            "animation_state_machine_save"
                | "animation_state_machine_load"
                | "animation_state_machine_set_position"
                | "animation_state_machine_add_state"
                | "animation_state_machine_add_transition"
                | "animation_state_machine_remove_state"
                | "animation_state_machine_set_entry"
                | "animation_state_machine_remove_transition"
                | "animation_state_machine_rename_state"
                | "animation_state_machine_update_transition"
        ) {
            let root = {
                let guard = self
                    .state
                    .lock()
                    .map_err(|_| "engine MCP state poisoned".to_owned())?;
                guard
                    .project
                    .as_ref()
                    .ok_or("no project is open")?
                    .project
                    .root
                    .clone()
            };
            let outcome = match name {
                "animation_state_machine_save" => animation::save(&arguments, &root)?,
                "animation_state_machine_load" => animation::load(&arguments, &root)?,
                "animation_state_machine_set_position" => {
                    animation::set_position(&arguments, &root)?
                }
                "animation_state_machine_add_state" => animation::add_state(&arguments, &root)?,
                "animation_state_machine_add_transition" => {
                    animation::add_transition(&arguments, &root)?
                }
                "animation_state_machine_remove_state" => {
                    animation::remove_state(&arguments, &root)?
                }
                "animation_state_machine_set_entry" => animation::set_entry(&arguments, &root)?,
                "animation_state_machine_remove_transition" => {
                    animation::remove_transition(&arguments, &root)?
                }
                "animation_state_machine_rename_state" => {
                    animation::rename_state(&arguments, &root)?
                }
                _ => animation::update_transition(&arguments, &root)?,
            };
            return Ok(Self::apply_outcome(ctx, name, outcome));
        }
        if name == "client_bridge_probe" {
            let outcome = play_package::run_client_bridge_probe(ctx, arguments)?;
            return Ok(Self::apply_outcome(ctx, name, outcome));
        }
        if name == "play_step" {
            let outcome = play_package::run_play_step_unlocked(&self.state, ctx, arguments)?;
            return Ok(Self::apply_outcome(ctx, name, outcome));
        }
        let outcome = {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| "engine MCP state poisoned".to_owned())?;
            match name {
                "project_create"
                | "project_open"
                | "project_info"
                | "project_validate"
                | "project_update_descriptor"
                | "asset_list"
                | "asset_inspect"
                | "asset_register"
                | "asset_remove"
                | "asset_import_settings_get"
                | "asset_import_settings_set" => {
                    projects_assets::dispatch(&mut guard, name, arguments)?
                }
                "component_schemas"
                | "scene_get"
                | "scene_open_file"
                | "scene_apply"
                | "scene_undo"
                | "scene_redo"
                | "scene_save"
                | "scene_recover_autosave"
                | "scene_query" => scene_ops::dispatch(&mut guard, name, arguments)?,
                "prefab_scene_get"
                | "prefab_instance_add"
                | "prefab_instance_remove"
                | "prefab_override_set"
                | "prefab_override_clear"
                | "prefab_instance_apply" => prefabs::dispatch(&mut guard, name, arguments)?,
                "play_start"
                | "play_step"
                | "play_input"
                | "play_snapshot"
                | "play_transition_scene"
                | "play_stop"
                | "package_export_project"
                | "package_export_game" => {
                    play_package::dispatch(&mut guard, ctx, name, arguments)?
                }
                "world_create" | "world_open" | "world_inspect" | "world_edit" | "world_travel"
                | "world_save" | "world_close" | "world_profile" => {
                    world::dispatch(&mut guard, ctx, name, arguments)?
                }
                "editor_ui_inspect" | "editor_ui_action" => {
                    ui::dispatch_live(&guard, ctx, name, arguments)?
                }
                "scene_ui_inspect" | "scene_ui_edit" | "play_ui_inspect" | "play_ui_click" => {
                    ui::dispatch(&mut guard, name, arguments)?
                }
                "viewport_render_offscreen"
                | "editor_window_status"
                | "editor_play_navigation"
                | "editor_window_capture"
                | "editor_window_command" => render::dispatch(&mut guard, ctx, name, arguments)?,
                _ => return Err(format!("unknown tool: {name}")),
            }
        };
        Ok(Self::apply_outcome(ctx, name, outcome))
    }

    fn list_resources(&self) -> Vec<ResourceDef> {
        self.state
            .lock()
            .map_or_else(|_| Vec::new(), |g| catalog::list_resources(&g))
    }

    fn list_resource_templates(&self) -> Vec<ResourceTemplateDef> {
        catalog::list_resource_templates()
    }

    fn read_resource(
        &self,
        _ctx: &RequestContext,
        uri: &str,
    ) -> Result<Vec<ResourceContents>, RpcError> {
        let guard = self
            .state
            .lock()
            .map_err(|_| RpcError::new(-32603, "engine MCP state poisoned"))?;
        catalog::read_resource(&guard, uri)
    }

    fn list_prompts(&self) -> Vec<PromptDef> {
        catalog::list_prompts()
    }

    fn get_prompt(
        &self,
        _ctx: &RequestContext,
        name: &str,
        arguments: Value,
    ) -> Result<GetPromptResult, RpcError> {
        catalog::get_prompt(name, arguments)
    }

    fn complete(
        &self,
        _ctx: &RequestContext,
        params: &CompleteParams,
    ) -> Result<CompletionValues, RpcError> {
        let guard = self
            .state
            .lock()
            .map_err(|_| RpcError::new(-32603, "engine MCP state poisoned"))?;
        Ok(catalog::complete(&guard, params))
    }
}

static STDIO_QUIET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Routes diagnostic stdout banners to stderr when running inside an MCP server.
pub fn set_stdio_quiet(quiet: bool) {
    STDIO_QUIET.store(quiet, std::sync::atomic::Ordering::Relaxed);
}

pub(crate) fn stdio_quiet() -> bool {
    STDIO_QUIET.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn run_cli<I, S>(args: I) -> Result<(), Box<dyn std::error::Error>>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    set_stdio_quiet(true);
    let (mode, rest) = parse_transport_args(args)?;
    let (codemode, rest) = extract_codemode_flag(rest);
    let mut project_path: Option<String> = None;
    let mut page_size: Option<usize> = None;
    let mut iter = rest.into_iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--page-size" => {
                let raw = iter
                    .next()
                    .ok_or("--page-size requires a positive integer")?;
                page_size = Some(raw.parse::<usize>()?);
            }
            "--help" | "-h" => {
                eprintln!(
                    "usage: voxy_mcp [project.voxy] [--codemode] [--http 127.0.0.1:port | --http-port port] [--page-size N]"
                );
                return Ok(());
            }
            _ if !arg.starts_with('-') && project_path.is_none() => project_path = Some(arg),
            other => return Err(format!("unexpected argument `{other}`").into()),
        }
    }
    let resolved_project = match project_path {
        Some(raw) => {
            let candidate = std::path::PathBuf::from(&raw);
            let abs = if candidate.is_absolute() {
                candidate
            } else {
                std::env::current_dir()?.join(candidate)
            };
            Some(if abs.is_dir() && abs.join("project.voxy").is_file() {
                abs.join("project.voxy")
            } else {
                abs
            })
        }
        None => None,
    };
    let server = Arc::new(EngineMcpServer::new(
        resolved_project.as_deref(),
        page_size,
    )?);
    serve_maybe_codemode(server, mode, codemode)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use voxy_mcp::Router;

    #[test]
    fn engine_mcp_project_scene_prefab_play_and_resources_work() {
        let dir = std::env::temp_dir().join(format!(
            "voxy-engine-mcp-unit-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let server = Arc::new(EngineMcpServer::new(None, None).unwrap());
        let router = Router::new(server);
        assert_eq!(
            router.dispatch_sync(&json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}))["error"]["code"],
            -32000
        );
        let _ = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "initialize",
            "params": { "protocolVersion": "2025-06-18" }
        }));
        let schemas = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "resources/read",
            "params": { "uri": "voxy://engine/schemas" }
        }));
        let parsed: Value =
            serde_json::from_str(schemas["result"]["contents"][0]["text"].as_str().unwrap())
                .unwrap();
        assert_eq!(parsed["count"], 108);

        std::fs::create_dir_all(&dir).unwrap();
        let proj_dir = dir.join("proj");
        let created = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "project_create",
                "arguments": { "directory": proj_dir.to_string_lossy(), "name": "Unit MCP" }
            }
        }));
        assert_eq!(created["result"]["isError"], false);

        let apply = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": {
                "name": "scene_apply",
                "arguments": {
                    "expected_revision": 0,
                    "edits": [{
                        "op": "create",
                        "object": {
                            "id": "node-1",
                            "parent": null,
                            "name": "Node 1",
                            "active": true,
                            "translation": [1.0, 2.0, 3.0],
                            "rotation": [0.0, 0.0, 0.0, 1.0],
                            "scale": [1.0, 1.0, 1.0],
                            "components": {
                                "game.audio-bus.v1": { "bus": 1, "gain": 0.5 },
                                "game.audio-cone.v1": {
                                    "inner_cone_degrees": 30.0,
                                    "outer_cone_degrees": 120.0,
                                    "outer_gain": 0.25
                                }
                            }
                        }
                    }]
                }
            }
        }));
        assert_eq!(apply["result"]["isError"], false);
        assert_eq!(apply["result"]["structuredContent"]["revision"], 1);

        let save = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": { "name": "scene_save", "arguments": { "expected_revision": 1 } }
        }));
        assert_eq!(save["result"]["isError"], false);

        let comp = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "completion/complete",
            "params": {
                "ref": { "type": "ref/resource", "uri": "voxy://schemas/component/{schema}" },
                "argument": { "name": "schema", "value": "audio" }
            }
        }));
        let vals = comp["result"]["completion"]["values"].as_array().unwrap();
        assert!(vals.iter().any(|v| v == "game.audio-bus.v1"));
        assert!(vals.iter().any(|v| v == "game.audio-cone.v1"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[expect(
        clippy::too_many_lines,
        reason = "MCP JSON-RPC navmesh authoring scenario reads as one transactional script"
    )]
    #[test]
    fn engine_mcp_authors_polygon_navmesh_components_and_validates_links() {
        let dir = std::env::temp_dir().join(format!(
            "voxy-engine-mcp-navmesh-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let proj_dir = dir.join("proj");
        let schema = super::schemas::find_schema("game.decal-3d.v1").unwrap();
        assert_eq!(schema.sample["texture"], "decal");
        assert!(schema.summary.contains("texture"));
        let server = Arc::new(EngineMcpServer::new(None, None).unwrap());
        let router = Router::new(server);
        let _ = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "protocolVersion": "2025-06-18" }
        }));
        let created = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "project_create",
                "arguments": { "directory": proj_dir.to_string_lossy(), "name": "Navmesh MCP" }
            }
        }));
        assert_eq!(created["result"]["isError"], false);
        let apply = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "scene_apply",
                "arguments": {
                    "expected_revision": 0,
                    "edits": [
                        {"op": "create", "object": {
                            "id": "poly-a", "parent": null, "name": "Poly A", "active": true,
                            "translation": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0, 1.0], "scale": [1.0, 1.0, 1.0],
                            "components": {"game.nav-polygon.v1": {"vertices": [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]]}}
                        }},
                        {"op": "create", "object": {
                            "id": "poly-b", "parent": null, "name": "Poly B", "active": true,
                            "translation": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0, 1.0], "scale": [1.0, 1.0, 1.0],
                            "components": {}
                        }},
                        {"op": "create", "object": {
                            "id": "npc", "parent": null, "name": "NPC", "active": true,
                            "translation": [0.5, 0.0, 0.5], "rotation": [0.0, 0.0, 0.0, 1.0], "scale": [1.0, 1.0, 1.0],
                            "components": {"game.character.v1": {"half_extents": [0.1, 0.1, 0.1], "speed": 2.0, "gravity": -2.4, "jump_speed": 0.9}}
                        }},
                        {"op": "component_set", "node_id": "poly-b", "schema": "game.nav-polygon.v1",
                         "value": {"vertices": [[3.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 0.0, 1.0], [3.0, 0.0, 1.0]]}},
                        {"op": "component_set", "node_id": "npc", "schema": "game.npc-nav-mesh-destination.v1",
                         "value": {"goal": [1.0, 0.0, 1.0]}}
                    ]
                }
            }
        }));
        assert_eq!(apply["result"]["isError"], false);
        assert_eq!(apply["result"]["structuredContent"]["revision"], 1);
        let apply = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "scene_apply",
                "arguments": {
                    "expected_revision": 1,
                    "edits": [
                        {"op": "create", "object": {
                            "id": "link", "parent": null, "name": "Link", "active": true,
                            "translation": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0, 1.0], "scale": [1.0, 1.0, 1.0],
                            "components": {}
                        }},
                        {"op": "component_set", "node_id": "link", "schema": "game.nav-mesh-link.v1",
                         "value": {"from": "poly-a", "to": "poly-b", "midpoint": [2.0, 0.0, 0.5], "cost": 1.5, "bidirectional": true}}
                    ]
                }
            }
        }));
        assert_eq!(apply["result"]["isError"], false);
        assert_eq!(apply["result"]["structuredContent"]["revision"], 2);
        let apply = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": {
                "name": "scene_apply",
                "arguments": {
                    "expected_revision": 2,
                    "edits": [
                        {"op": "component_patch", "node_id": "link", "schema": "game.nav-mesh-link.v1",
                         "patch": {"cost": 2.0, "bidirectional": false}},
                        {"op": "component_patch", "node_id": "npc", "schema": "game.npc-nav-mesh-destination.v1",
                         "patch": {"goal": [3.5, 0.0, 0.5]}}
                    ]
                }
            }
        }));
        assert_eq!(apply["result"]["isError"], false);
        assert_eq!(apply["result"]["structuredContent"]["revision"], 3);
        let current = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": { "name": "scene_get", "arguments": {} }
        }));
        let objects = current["result"]["structuredContent"]["scene"]["objects"]
            .as_array()
            .unwrap();
        let link = objects.iter().find(|o| o["id"] == "link").unwrap();
        assert_eq!(link["components"]["game.nav-mesh-link.v1"]["cost"], 2.0);
        assert_eq!(
            link["components"]["game.nav-mesh-link.v1"]["bidirectional"],
            false
        );
        let npc = objects.iter().find(|o| o["id"] == "npc").unwrap();
        assert_eq!(
            npc["components"]["game.npc-nav-mesh-destination.v1"]["goal"],
            json!([3.5, 0.0, 0.5])
        );

        let missing = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "tools/call",
            "params": {
                "name": "scene_apply",
                "arguments": {
                    "expected_revision": 3,
                    "edits": [{
                        "op": "component_set", "node_id": "link", "schema": "game.nav-mesh-link.v1",
                        "value": {"from": "poly-a", "to": "ghost", "midpoint": [2.0, 0.0, 0.5], "cost": 1.0, "bidirectional": true}
                    }]
                }
            }
        }));
        assert_eq!(missing["result"]["isError"], true);
        let invalid_type = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 8,
            "method": "tools/call",
            "params": {
                "name": "scene_apply",
                "arguments": {
                    "expected_revision": 3,
                    "edits": [{
                        "op": "component_patch", "node_id": "link", "schema": "game.nav-mesh-link.v1",
                        "patch": {"cost": "fast"}
                    }]
                }
            }
        }));
        assert_eq!(invalid_type["result"]["isError"], true);
        let current = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 9,
            "method": "tools/call",
            "params": { "name": "scene_get", "arguments": {} }
        }));
        assert_eq!(current["result"]["structuredContent"]["revision"], 3);
        let link = current["result"]["structuredContent"]["scene"]["objects"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["id"] == "link")
            .unwrap();
        assert_eq!(link["components"]["game.nav-mesh-link.v1"]["to"], "poly-b");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[expect(
        clippy::too_many_lines,
        reason = "MCP JSON-RPC descriptor validation scenario reads as one transactional script"
    )]
    #[test]
    fn engine_mcp_rejects_invalid_decal_and_navmesh_descriptors() {
        let dir = std::env::temp_dir().join(format!(
            "voxy-engine-mcp-descriptors-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let proj_dir = dir.join("proj");
        let server = Arc::new(EngineMcpServer::new(None, None).unwrap());
        let router = Router::new(server);
        let _ = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "protocolVersion": "2025-06-18" }
        }));
        let created = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "project_create",
                "arguments": { "directory": proj_dir.to_string_lossy(), "name": "Descriptor MCP" }
            }
        }));
        assert_eq!(created["result"]["isError"], false);
        let apply = |id: u64, expected_revision: u64, edits: Value| {
            router.dispatch_sync(&json!({
                "jsonrpc": "2.0",
                "id": id,
                "method": "tools/call",
                "params": {
                    "name": "scene_apply",
                    "arguments": { "expected_revision": expected_revision, "edits": edits }
                }
            }))
        };
        let object = |id: &str, components: Value| {
            json!({
                "op": "create",
                "object": {
                    "id": id,
                    "parent": null,
                    "name": id,
                    "active": true,
                    "translation": [0.0, 0.0, 0.0],
                    "rotation": [0.0, 0.0, 0.0, 1.0],
                    "scale": [1.0, 1.0, 1.0],
                    "components": components
                }
            })
        };
        for (id, components, expected) in [
            (
                3,
                json!({"game.decal-3d.v1": {"size": [0.0, 1.0], "color": [1.0, 1.0, 1.0, 1.0], "lifetime": 5.0, "fade": true}}),
                "game.decal-3d.v1",
            ),
            (
                4,
                json!({"game.decal-3d.v1": {"size": [1.0, 1.0], "color": [1.5, 1.0, 1.0, 1.0], "lifetime": 5.0, "fade": true}}),
                "game.decal-3d.v1",
            ),
            (
                5,
                json!({"game.decal-3d.v1": {"size": [1.0, 1.0], "color": [1.0, 1.0, 1.0, 1.0], "lifetime": 0.001, "fade": true}}),
                "game.decal-3d.v1",
            ),
            (
                6,
                json!({"game.trigger-decal-3d.v1": {"decal": {"size": [1.0, 1.0], "color": [1.0, 1.5, 1.0, 1.0], "lifetime": 5.0, "fade": true}, "despawn_on_exit": true}}),
                "game.trigger-decal-3d.v1",
            ),
            (
                7,
                json!({"game.nav-polygon.v1": {"vertices": [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]]}}),
                "game.nav-polygon.v1",
            ),
            (
                20,
                json!({"game.decal-3d.v1": {"size": [1.0, 1.0], "color": [1.0, 1.0, 1.0, 1.0], "lifetime": 5.0, "fade": true, "texture": ""}}),
                "game.decal-3d.v1",
            ),
            (
                21,
                json!({"game.decal-3d.v1": {"size": [1.0, 1.0], "color": [1.0, 1.0, 1.0, 1.0], "lifetime": 5.0, "fade": true, "texture": "bad\nkey"}}),
                "game.decal-3d.v1",
            ),
            (
                22,
                json!({"game.trigger-decal-3d.v1": {"decal": {"size": [1.0, 1.0], "color": [1.0, 1.0, 1.0, 1.0], "lifetime": 5.0, "fade": true, "texture": ""}, "despawn_on_exit": true}}),
                "game.trigger-decal-3d.v1",
            ),
        ] {
            let rejected = apply(id, 0, json!([object(&format!("bad-{id}"), components)]));
            assert_eq!(rejected["result"]["isError"], true, "{rejected:?}");
            let text = rejected["result"]["content"][0]["text"].as_str().unwrap();
            assert!(text.contains(expected), "{text}");
        }
        let current = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 8,
            "method": "tools/call",
            "params": { "name": "scene_get", "arguments": {} }
        }));
        assert_eq!(current["result"]["structuredContent"]["revision"], 0);
        assert!(
            current["result"]["structuredContent"]["scene"]["objects"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        let valid_decal = json!({
            "size": [1.0, 2.0],
            "color": [0.5, 0.25, 0.75, 1.0],
            "lifetime": 2.0,
            "fade": true,
            "texture": "decals/burn"
        });
        let accepted = apply(
            9,
            0,
            json!([object(
                "good",
                json!({"game.decal-3d.v1": valid_decal.clone()})
            )]),
        );
        assert_eq!(accepted["result"]["isError"], false, "{accepted:?}");
        assert_eq!(accepted["result"]["structuredContent"]["revision"], 1);
        for (id, edit, expected) in [
            (
                10,
                json!({"op": "component_patch", "node_id": "good", "schema": "game.decal-3d.v1", "patch": {"color": [1.5, 0.0, 0.0, 1.0]}}),
                "game.decal-3d.v1",
            ),
            (
                11,
                json!({"op": "component_patch", "node_id": "good", "schema": "game.decal-3d.v1", "patch": {"lifetime": 0.001}}),
                "game.decal-3d.v1",
            ),
            (
                12,
                json!({"op": "component_set", "node_id": "good", "schema": "game.trigger-decal-3d.v1", "value": {"decal": {"size": [1.0, 1.0], "color": [1.0, 1.0, 1.0, 1.5], "lifetime": 5.0, "fade": true}, "despawn_on_exit": true}}),
                "game.trigger-decal-3d.v1",
            ),
            (
                23,
                json!({"op": "component_patch", "node_id": "good", "schema": "game.decal-3d.v1", "patch": {"texture": "bad\nkey"}}),
                "game.decal-3d.v1",
            ),
        ] {
            let rejected = apply(id, 1, json!([edit]));
            assert_eq!(rejected["result"]["isError"], true, "{rejected:?}");
            let text = rejected["result"]["content"][0]["text"].as_str().unwrap();
            assert!(text.contains(expected), "{text}");
        }
        let current = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 13,
            "method": "tools/call",
            "params": { "name": "scene_get", "arguments": {} }
        }));
        assert_eq!(current["result"]["structuredContent"]["revision"], 1);
        assert_eq!(
            current["result"]["structuredContent"]["scene"]["objects"][0]["components"]["game.decal-3d.v1"],
            valid_decal
        );
        let accepted = apply(
            14,
            1,
            json!([object(
                "poly",
                json!({"game.nav-polygon.v1": {"vertices": [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]]}})
            )]),
        );
        assert_eq!(accepted["result"]["isError"], false, "{accepted:?}");
        assert_eq!(accepted["result"]["structuredContent"]["revision"], 2);
        let rejected = apply(
            15,
            2,
            json!([{"op": "component_set", "node_id": "poly", "schema": "game.nav-polygon.v1", "value": {"vertices": [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]]}}]),
        );
        assert_eq!(rejected["result"]["isError"], true, "{rejected:?}");
        assert!(
            rejected["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("game.nav-polygon.v1")
        );
        let current = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 16,
            "method": "tools/call",
            "params": { "name": "scene_get", "arguments": {} }
        }));
        assert_eq!(current["result"]["structuredContent"]["revision"], 2);
        assert_eq!(
            current["result"]["structuredContent"]["scene"]["objects"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[expect(
        clippy::too_many_lines,
        reason = "MCP JSON-RPC liquid authoring and project validation read as one transactional script"
    )]
    #[test]
    fn engine_mcp_authors_liquid_and_point_load_projects() {
        let dir = std::env::temp_dir().join(format!(
            "voxy-engine-mcp-liquid-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let proj_dir = dir.join("proj");
        let server = Arc::new(EngineMcpServer::new(None, None).unwrap());
        let router = Router::new(server);
        let _ = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "protocolVersion": "2025-06-18" }
        }));
        let created = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "project_create",
                "arguments": { "directory": proj_dir.to_string_lossy(), "name": "Liquid MCP" }
            }
        }));
        assert_eq!(created["result"]["isError"], false);
        let apply = |id: u64, expected_revision: u64, edits: Value| {
            router.dispatch_sync(&json!({
                "jsonrpc": "2.0",
                "id": id,
                "method": "tools/call",
                "params": {
                    "name": "scene_apply",
                    "arguments": { "expected_revision": expected_revision, "edits": edits }
                }
            }))
        };
        let object = |id: &str, components: Value| {
            json!({
                "op": "create",
                "object": {
                    "id": id,
                    "parent": null,
                    "name": id,
                    "active": true,
                    "translation": [0.0, 0.0, 0.0],
                    "rotation": [0.0, 0.0, 0.0, 1.0],
                    "scale": [1.0, 1.0, 1.0],
                    "components": components
                }
            })
        };
        let applied = apply(
            3,
            0,
            json!([
                object(
                    "source",
                    json!({"game.liquid-source.v1": {
                        "pulses": [{"start_s": 0.0, "duration_s": 1.0, "volume_m3": 0.001, "speed_m_s": 2.0}],
                        "density_kg_m3": 1000.0,
                        "particle_volume_m3": 0.0001,
                        "nozzle_radius_m": 0.0,
                        "direction": [1.0, 0.0, 0.0],
                        "material_asset": "liquids/water"
                    }})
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
                    })
                )
            ]),
        );
        assert_eq!(applied["result"]["isError"], false, "{applied:?}");
        assert_eq!(applied["result"]["structuredContent"]["revision"], 1);
        let renamed = apply(
            4,
            1,
            json!([{"op": "rename", "node_id": "source", "name": "Liquid Source"}]),
        );
        assert_eq!(renamed["result"]["isError"], false, "{renamed:?}");
        assert_eq!(renamed["result"]["structuredContent"]["revision"], 2);
        // Static liquid source bounds remain enforced in authoring validation.
        let invalid = apply(
            5,
            2,
            json!([{"op": "component_patch", "node_id": "source", "schema": "game.liquid-source.v1", "patch": {"density_kg_m3": -1.0}}]),
        );
        assert_eq!(invalid["result"]["isError"], true, "{invalid:?}");
        let text = invalid["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("game.liquid-source.v1"), "{text}");
        let saved = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": { "name": "scene_save", "arguments": { "expected_revision": 2 } }
        }));
        assert_eq!(saved["result"]["isError"], false, "{saved:?}");
        let validated = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "tools/call",
            "params": { "name": "project_validate", "arguments": {} }
        }));
        assert_eq!(validated["result"]["isError"], false, "{validated:?}");
        let report = &validated["result"]["structuredContent"];
        assert_eq!(report["valid"], true, "{report:?}");
        assert_eq!(report["gameplayIssue"], Value::Null);
        assert_eq!(report["objectCount"], 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[expect(
        clippy::too_many_lines,
        reason = "MCP JSON-RPC navmesh endpoint admission and project validation read as one script"
    )]
    #[test]
    fn engine_mcp_validates_navmesh_link_endpoints() {
        let dir = std::env::temp_dir().join(format!(
            "voxy-engine-mcp-navmesh-links-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let proj_dir = dir.join("proj");
        let server = Arc::new(EngineMcpServer::new(None, None).unwrap());
        let router = Router::new(server);
        let _ = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "protocolVersion": "2025-06-18" }
        }));
        let created = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "project_create",
                "arguments": { "directory": proj_dir.to_string_lossy(), "name": "Navmesh Links MCP" }
            }
        }));
        assert_eq!(created["result"]["isError"], false);
        let apply = |id: u64, expected_revision: u64, edits: Value| {
            router.dispatch_sync(&json!({
                "jsonrpc": "2.0",
                "id": id,
                "method": "tools/call",
                "params": {
                    "name": "scene_apply",
                    "arguments": { "expected_revision": expected_revision, "edits": edits }
                }
            }))
        };
        let object = |id: &str, components: Value| {
            json!({
                "op": "create",
                "object": {
                    "id": id,
                    "parent": null,
                    "name": id,
                    "active": true,
                    "translation": [0.0, 0.0, 0.0],
                    "rotation": [0.0, 0.0, 0.0, 1.0],
                    "scale": [1.0, 1.0, 1.0],
                    "components": components
                }
            })
        };
        let polygon = json!({"vertices": [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]]});
        let applied = apply(
            3,
            0,
            json!([
                object("poly-a", json!({"game.nav-polygon.v1": polygon.clone()})),
                object("poly-b", json!({"game.nav-polygon.v1": polygon})),
                object("prop", json!({})),
                object(
                    "link",
                    json!({"game.nav-mesh-link.v1": {
                        "from": "poly-a", "to": "poly-b", "midpoint": [2.0, 0.0, 0.5],
                        "cost": 1.5, "bidirectional": true
                    }})
                )
            ]),
        );
        assert_eq!(applied["result"]["isError"], false, "{applied:?}");
        assert_eq!(applied["result"]["structuredContent"]["revision"], 1);
        let renamed = apply(
            4,
            1,
            json!([{"op": "rename", "node_id": "link", "name": "Mesh Link"}]),
        );
        assert_eq!(renamed["result"]["isError"], false, "{renamed:?}");
        assert_eq!(renamed["result"]["structuredContent"]["revision"], 2);
        let inactive = apply(
            5,
            2,
            json!([{"op": "active", "node_id": "poly-b", "active": false}]),
        );
        assert_eq!(inactive["result"]["isError"], true, "{inactive:?}");
        let text = inactive["result"]["content"][0]["text"].as_str().unwrap();
        assert!(
            text.contains("inactive navigation mesh link target"),
            "{text}"
        );
        let non_polygon = apply(
            6,
            2,
            json!([{"op": "component_patch", "node_id": "link", "schema": "game.nav-mesh-link.v1", "patch": {"to": "prop"}}]),
        );
        assert_eq!(non_polygon["result"]["isError"], true, "{non_polygon:?}");
        let text = non_polygon["result"]["content"][0]["text"]
            .as_str()
            .unwrap();
        assert!(
            text.contains("missing navigation mesh link target"),
            "{text}"
        );
        let saved = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "tools/call",
            "params": { "name": "scene_save", "arguments": { "expected_revision": 2 } }
        }));
        assert_eq!(saved["result"]["isError"], false, "{saved:?}");
        let validated = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 8,
            "method": "tools/call",
            "params": { "name": "project_validate", "arguments": {} }
        }));
        assert_eq!(validated["result"]["isError"], false, "{validated:?}");
        assert_eq!(
            validated["result"]["structuredContent"]["valid"], true,
            "{validated:?}"
        );
        // project_validate reports persisted non-polygon and inactive link targets.
        let scene_path = proj_dir.join("main.scene.json");
        let original: Value = serde_json::from_slice(&std::fs::read(&scene_path).unwrap()).unwrap();
        for (id, mutate, expected) in [
            (9, "inactive", "inactive navigation mesh link target"),
            (10, "non-polygon", "missing navigation mesh link target"),
        ] {
            let mut edited = original.clone();
            let objects = edited["objects"].as_array_mut().unwrap();
            if mutate == "inactive" {
                objects
                    .iter_mut()
                    .find(|object| object["id"] == "poly-b")
                    .unwrap()["active"] = json!(false);
            } else {
                objects
                    .iter_mut()
                    .find(|object| object["id"] == "link")
                    .unwrap()["components"]["game.nav-mesh-link.v1"]["to"] = json!("prop");
            }
            std::fs::write(&scene_path, serde_json::to_vec(&edited).unwrap()).unwrap();
            let invalid = router.dispatch_sync(&json!({
                "jsonrpc": "2.0",
                "id": id,
                "method": "tools/call",
                "params": { "name": "project_validate", "arguments": {} }
            }));
            assert_eq!(invalid["result"]["isError"], false, "{invalid:?}");
            let report = &invalid["result"]["structuredContent"];
            assert_eq!(report["valid"], false, "{report:?}");
            let issue = report["gameplayIssue"].as_str().unwrap_or_default();
            assert!(issue.contains(expected), "{issue:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
