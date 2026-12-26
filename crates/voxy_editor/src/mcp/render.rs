//! Offscreen SceneRenderer capture and live editor window capture bridge tools.

use super::state::{EngineState, HeadlessGpu, RenderedFrame, ToolOutcome, read_bounded};
use crate::live_bridge::{
    CaptureReply, CaptureRequest, LiveCommandPayload, LiveCommandReply, LiveCommandRequest,
    MAX_CAPTURE_BYTES, MAX_STATUS_BYTES, create_target_tex, encode_texture_to_png,
    live_dir_for_project, read_status,
};
use crate::{App, EditorCamera, Graphics};
use serde::Deserialize;
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use voxy_mcp::{ContentBlock, RequestContext, ToolAnnotations, ToolDef, base64_encode};

#[expect(
    clippy::too_many_lines,
    reason = "MCP live render, capture, command and navigation schemas are one explicit audit surface"
)]
pub(crate) fn tool_defs() -> Vec<ToolDef> {
    let ro = ToolAnnotations {
        read_only_hint: Some(true),
        destructive_hint: Some(false),
        idempotent_hint: Some(true),
        open_world_hint: Some(false),
    };
    vec![
        ToolDef::new(
            "viewport_render_offscreen",
            "Render the active session scene (including unsaved edits, glTF/GLB/OBJ/materials/lights/fog) offscreen via Voxy/Metal to PNG.",
            json!({
                "type": "object",
                "properties": {
                    "width": { "type": "integer", "minimum": 64, "maximum": 2048, "default": 512 },
                    "height": { "type": "integer", "minimum": 64, "maximum": 2048, "default": 512 },
                    "camera": { "type": "object" }
                },
                "additionalProperties": false
            }),
        )
        .with_annotations(ro.clone()),
        ToolDef::new(
            "editor_window_status",
            "Check whether a live voxy_editor window is running for the active project and inspect its live viewport state.",
            json!({
                "type": "object",
                "properties": { "live_dir": { "type": "string" } },
                "additionalProperties": false
            }),
        )
        .with_annotations(ro.clone()),
        ToolDef::new(
            "editor_window_capture",
            "Capture a PNG from the live editor. Omit both dimensions to fit the viewport within 2048 px. Give one dimension to scale proportionally or both to set the output aspect ratio.",
            json!({
                "type": "object",
                "properties": {
                    "live_dir": { "type": "string" },
                    "width": { "type": "integer", "minimum": 64, "maximum": 2048 },
                    "height": { "type": "integer", "minimum": 64, "maximum": 2048 },
                    "timeout_ms": { "type": "integer", "minimum": 100, "maximum": 15000, "default": 3000 }
                },
                "additionalProperties": false
            }),
        )
        .with_annotations(ro.clone()),
        ToolDef::new(
            "editor_play_navigation",
            "Read dynamic Play navigation diagnostics from a live voxy_editor window: revision, last refresh state, route counts, preserved/frozen (NavAgent auto_repath=false)/recomputed/removed/unreachable routes, refresh and rejection counters, and last error. Returns playing=false/available=false outside Play and errors when no fresh live window is connected.",
            json!({
                "type": "object",
                "properties": { "live_dir": { "type": "string" } },
                "additionalProperties": false
            }),
        )
        .with_annotations(ro),
        ToolDef::new(
            "editor_window_command",
            "Execute a command inside a running voxy_editor window. Use set_play_paused during Play and step_play to advance a paused scene by one fixed tick. Returns the current tick and selected local translation for Play commands.",
            json!({
                "type": "object",
                "properties": {
                    "live_dir": { "type": "string" },
                    "command": {
                        "type": "object",
                        "description": "Pass paused to set_play_paused. Pass expected_tick to step_play to reject stale or duplicate steps.",
                        "properties": {
                            "action": {
                                "type": "string",
                                "enum": [
                                    "select",
                                    "focus_bounds",
                                    "set_camera",
                                    "set_gizmo",
                                    "set_split_view",
                                    "reload_scene",
                                    "save_scene",
                                    "apply_prefab",
                                    "toggle_profiler",
                                    "undo",
                                    "redo",
                                    "set_play",
                                    "set_play_paused",
                                    "step_play"
                                ]
                            },
                            "object_ids": { "type": "array", "items": { "type": "string" } },
                            "camera": { "type": "object" },
                            "mode": { "type": "string" },
                            "snap_enabled": { "type": "boolean" },
                            "translation_step": { "type": "number" },
                            "angle_step_degrees": { "type": "number" },
                            "scale_step": { "type": "number" },
                            "enabled": { "type": "boolean" },
                            "scene_path": { "type": "string" },
                            "playing": { "type": "boolean" },
                            "paused": { "type": "boolean" },
                            "expected_tick": { "type": "integer", "minimum": 0 }
                        },
                        "required": ["action"]
                    },
                    "timeout_ms": { "type": "integer", "minimum": 100, "maximum": 15000, "default": 3000 }
                },
                "required": ["command"],
                "additionalProperties": false
            }),
        ),
    ]
}

pub(crate) fn dispatch(
    state: &mut EngineState,
    ctx: &RequestContext,
    name: &str,
    arguments: Value,
) -> Result<ToolOutcome, String> {
    match name {
        "viewport_render_offscreen" => viewport_render_offscreen(state, ctx, arguments),
        "editor_window_status" => editor_window_status(state, arguments),
        "editor_play_navigation" => editor_play_navigation(state, arguments),
        "editor_window_capture" => editor_window_capture(state, ctx, arguments),
        "editor_window_command" => editor_window_command(state, ctx, arguments),
        _ => Err(format!("unknown render tool: {name}")),
    }
}

fn ensure_headless_gpu(state: &mut EngineState) -> Result<&HeadlessGpu, String> {
    if state.gpu.is_none() {
        let instance = voxy_render::GraphicsOptions::default().create_instance();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
            .map_err(|e| format!("no headless GPU adapter available: {e}"))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
            .map_err(|e| format!("request headless GPU device failed: {e}"))?;
        state.gpu = Some(HeadlessGpu {
            instance,
            adapter,
            device,
            queue,
        });
    }
    Ok(state.gpu.as_ref().expect("gpu initialized"))
}

fn viewport_render_offscreen(
    state: &mut EngineState,
    ctx: &RequestContext,
    arguments: Value,
) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        #[serde(default = "default_dim")]
        width: u32,
        #[serde(default = "default_dim")]
        height: u32,
        camera: Option<EditorCamera>,
    }
    const fn default_dim() -> u32 {
        512
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let width = args.width.clamp(64, 2048);
    let height = args.height.clamp(64, 2048);
    ctx.report_progress(0.1, Some(1.0), Some("preparing headless app"));

    let (opened_descriptor, active_scene, scene_hash, session_cam, registry) = {
        let session = state.require_project()?;
        (
            session.project.descriptor_path.clone(),
            session.current_scene().clone(),
            session.scene_hash()?,
            args.camera.or_else(|| session.camera_override.clone()),
            state.registry.clone(),
        )
    };
    let _ = &ensure_headless_gpu(state)?.instance;
    let gpu = state.gpu.as_ref().expect("gpu initialized");
    let opened = crate::project::open_for_editor(&opened_descriptor, &registry)
        .map_err(|e| e.to_string())?;
    let mut app = App::from_open_project_with_model_package(&opened, registry, None)
        .map_err(|e| e.to_string())?;
    let render_res = (|| -> Result<Vec<u8>, String> {
        app.install_authored_scene(active_scene, None, None, None, true)
            .map_err(|e| e.to_string())?;
        if let Some(cam) = session_cam {
            app.camera = cam;
        } else if let Some((_, cam)) = app.scene.active_components::<EditorCamera>().next() {
            app.camera = cam.clone();
        }
        let renderer =
            voxy_render::SceneRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm);
        app.graphics = Some(
            Graphics::new(
                gpu.adapter.clone(),
                gpu.device.clone(),
                gpu.queue.clone(),
                renderer,
                None,
                None,
                (256 * 1024 * 1024, 256 * 1024 * 1024),
            )
            .map_err(|e| e.to_string())?,
        );
        ctx.report_progress(0.4, Some(1.0), Some("waiting for GPU model uploads"));
        wait_for_app_models(&mut app, ctx)?;
        ctx.report_progress(0.8, Some(1.0), Some("encoding offscreen frame"));
        render_offscreen_target_png(&mut app, width, height)
    })();
    let _ = app.stop_workers();
    let png = render_res?;
    ctx.report_progress(1.0, Some(1.0), Some("render complete"));

    let digest = blake3::hash(&png).to_hex().to_string();
    let b64 = base64_encode(&png);
    state.latest_render = Some(RenderedFrame { png });
    Ok(ToolOutcome::ok(json!({
        "capture": "offscreen",
        "width": width,
        "height": height,
        "blake3": digest,
        "sceneHash": scene_hash,
    }))
    .with_block(ContentBlock::Image {
        data: b64,
        mime_type: "image/png".to_owned(),
    })
    .with_block(ContentBlock::ResourceLink {
        uri: "voxy://renders/latest".to_owned(),
        name: "latest-render".to_owned(),
        title: Some("Latest Voxy Viewport Render".to_owned()),
        description: Some("PNG image rendered by voxy_mcp".to_owned()),
        mime_type: Some("image/png".to_owned()),
    })
    .with_updates(&["voxy://renders/latest"]))
}

fn wait_for_app_models(app: &mut App, ctx: &RequestContext) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut idle_ticks = 0u32;
    loop {
        if ctx.is_cancelled() {
            return Err("offscreen render cancelled".to_owned());
        }
        app.tick().map_err(|e| e.to_string())?;
        let required = app.required_gpu_assets();
        let all_ready = required.iter().all(|id| {
            app.graphics
                .as_ref()
                .is_some_and(|g| g.models.contains_key(id))
        });
        if all_ready && app.pending_model.is_none() {
            return Ok(());
        }
        let busy = app
            .imports
            .as_ref()
            .is_some_and(voxy_assets::AssetImportWorker::is_busy)
            || app.pending_model.is_some()
            || !app.reload.is_empty();
        idle_ticks = if busy { 0 } else { idle_ticks + 1 };
        if idle_ticks > 25 || Instant::now() >= deadline {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn render_offscreen_target_png(app: &mut App, width: u32, height: u32) -> Result<Vec<u8>, String> {
    let (device, queue) = {
        let g = app.graphics.as_ref().ok_or("missing graphics")?;
        (g.device.clone(), g.queue.clone())
    };
    let color = create_target_tex(
        &device,
        width,
        height,
        1,
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    );
    let depth = create_target_tex(
        &device,
        width,
        height,
        1,
        wgpu::TextureFormat::Depth32Float,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
    );
    let color_view = color.create_view(&Default::default());
    let depth_view = depth.create_view(&Default::default());
    app.draw_frame(Some(voxy_render::SceneViewTargets {
        color: &color_view,
        depth: &depth_view,
        xray_depth: None,
        resolve: None,
        overlay_depth: &depth_view,
    }))
    .map_err(|e| e.to_string())?;
    encode_texture_to_png(
        &device,
        &queue,
        &color,
        wgpu::TextureFormat::Rgba8Unorm,
        [width, height],
    )
    .map_err(|e| e.to_string())
}

fn resolve_live_dir(state: &EngineState, explicit: Option<&str>) -> Result<PathBuf, String> {
    if let Some(dir) = explicit {
        return Ok(PathBuf::from(dir));
    }
    let root = state.project.as_ref().map(|p| p.project.root.as_path());
    live_dir_for_project(root)
        .ok_or_else(|| "open a project or specify live_dir / VOXY_EDITOR_LIVE_DIR".to_owned())
}

fn editor_window_status(state: &EngineState, arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        live_dir: Option<String>,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let dir = resolve_live_dir(state, args.live_dir.as_deref())?;
    Ok(ToolOutcome::ok(live_status_json(&dir)))
}

fn editor_play_navigation(state: &EngineState, arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        live_dir: Option<String>,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let dir = resolve_live_dir(state, args.live_dir.as_deref())?;
    Ok(ToolOutcome::ok(play_navigation_json(&dir)?))
}

/// Reads and gates dynamic Play navigation diagnostics from a live status receipt.
///
/// Missing or stale receipts are rejected (no live window); a fresh window that
/// is not playing Play remains readable but reports `available: false` with a
/// reason so automation can distinguish authoring from an older editor build.
pub(crate) fn play_navigation_json(dir: &std::path::Path) -> Result<Value, String> {
    let Some((status, fresh)) = read_status(dir) else {
        return Err(format!(
            "no live voxy_editor window detected at {}",
            dir.display()
        ));
    };
    if !fresh {
        return Err(format!(
            "live editor status at {} is stale; window may be closed",
            dir.display()
        ));
    }
    let navigation = status
        .profiler
        .as_ref()
        .and_then(|profiler| profiler.navigation.clone());
    let available = status.playing && navigation.is_some();
    let reason = if !status.playing {
        Some("live editor is not in Play")
    } else if navigation.is_none() {
        Some("live editor did not publish Play navigation diagnostics")
    } else {
        None
    };
    Ok(json!({
        "liveDir": dir.display().to_string(),
        "fresh": true,
        "playing": status.playing,
        "playPaused": status.play_paused,
        "simulationTicks": status.simulation_ticks,
        "frames": status.frames,
        "updatedAtUnixSeconds": status.updated_at_unix_seconds,
        "projectPath": status.project_path,
        "scenePath": status.scene_path,
        "available": available,
        "reason": reason,
        "navigation": navigation,
    }))
}

pub(crate) fn live_status_json(dir: &std::path::Path) -> Value {
    match read_status(dir) {
        Some((status, fresh)) => json!({
            "liveDir": dir.display().to_string(),
            "liveWindowConnected": fresh,
            "fresh": fresh,
            "status": status,
        }),
        None => json!({
            "liveDir": dir.display().to_string(),
            "liveWindowConnected": false,
            "fresh": false,
            "status": null,
        }),
    }
}

fn live_request_id(kind: &str) -> Result<String, String> {
    let nonce = getrandom::u64().map_err(|e| e.to_string())?;
    Ok(format!("{kind}-{}-{nonce:016x}", std::process::id()))
}

fn editor_window_capture(
    state: &mut EngineState,
    ctx: &RequestContext,
    arguments: Value,
) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        live_dir: Option<String>,
        width: Option<u32>,
        height: Option<u32>,
        #[serde(default = "default_timeout")]
        timeout_ms: u64,
    }
    const fn default_timeout() -> u64 {
        3000
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let dir = resolve_live_dir(state, args.live_dir.as_deref())?;
    let Some((_, fresh)) = read_status(&dir) else {
        return Err(format!(
            "no live voxy_editor window detected at {}",
            dir.display()
        ));
    };
    if !fresh {
        return Err(format!(
            "live editor status at {} is stale; window may be closed",
            dir.display()
        ));
    }
    let request_id = live_request_id("mcp")?;
    let req_dir = dir.join("requests");
    let cap_dir = dir.join("captures");
    fs::create_dir_all(&req_dir).map_err(|e| e.to_string())?;
    let req_path = req_dir.join(format!("{request_id}.req.json"));
    let req_body = serde_json::to_vec(&CaptureRequest {
        request_id: request_id.clone(),
        width: args.width,
        height: args.height,
    })
    .map_err(|e| e.to_string())?;
    voxy_assets::save_atomic_file(&req_path, &req_body, 4096).map_err(|e| e.to_string())?;

    let png_path = cap_dir.join(format!("{request_id}.png"));
    let meta_path = cap_dir.join(format!("{request_id}.meta.json"));
    let deadline = Instant::now() + Duration::from_millis(args.timeout_ms.clamp(100, 15000));
    loop {
        if ctx.is_cancelled() {
            let _ = fs::remove_file(&req_path);
            return Err("live window capture cancelled".to_owned());
        }
        if meta_path.is_file() {
            let bytes = read_bounded(&meta_path, MAX_STATUS_BYTES);
            let _ = fs::remove_file(&meta_path);
            let receipt = serde_json::from_slice::<CaptureReply>(&bytes?)
                .map_err(|e| e.to_string())?
                .into_frame(&request_id)?;
            let png = read_bounded(&png_path, MAX_CAPTURE_BYTES);
            let _ = fs::remove_file(&png_path);
            let png = png?;
            if blake3::hash(&png).to_hex().as_str() != receipt.blake3 {
                return Err("live editor capture hash mismatch".into());
            }
            let b64 = base64_encode(&png);
            state.latest_render = Some(RenderedFrame { png });
            return Ok(ToolOutcome::ok(json!({
                "capture": receipt.capture,
                "width": receipt.width,
                "height": receipt.height,
                "blake3": receipt.blake3,
                "frames": receipt.frames,
                "simulationTicks": receipt.simulation_ticks,
            }))
            .with_block(ContentBlock::Image {
                data: b64,
                mime_type: "image/png".to_owned(),
            })
            .with_updates(&["voxy://renders/latest", "voxy://editor/live-status"]));
        }
        if Instant::now() >= deadline {
            let _ = fs::remove_file(&req_path);
            return Err(format!(
                "timed out waiting for live window capture {request_id}"
            ));
        }
        std::thread::sleep(Duration::from_millis(15));
    }
}

fn editor_window_command(
    state: &mut EngineState,
    ctx: &RequestContext,
    arguments: Value,
) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        live_dir: Option<String>,
        command: LiveCommandPayload,
        #[serde(default = "default_timeout")]
        timeout_ms: u64,
    }
    const fn default_timeout() -> u64 {
        3000
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    send_live_command(
        state,
        ctx,
        args.live_dir.as_deref(),
        args.command,
        args.timeout_ms,
    )
}

pub(super) fn send_live_command(
    state: &EngineState,
    ctx: &RequestContext,
    live_dir: Option<&str>,
    command: LiveCommandPayload,
    timeout_ms: u64,
) -> Result<ToolOutcome, String> {
    let inspect = matches!(command, LiveCommandPayload::UiInspect { .. });
    let dir = resolve_live_dir(state, live_dir)?;
    let Some((_, fresh)) = read_status(&dir) else {
        return Err(format!(
            "no live voxy_editor window detected at {}",
            dir.display()
        ));
    };
    if !fresh {
        return Err(format!(
            "live editor status at {} is stale; window may be closed",
            dir.display()
        ));
    }
    let request_id = live_request_id("cmd")?;
    let cmd_dir = dir.join("commands");
    let rep_dir = dir.join("replies");
    fs::create_dir_all(&cmd_dir).map_err(|e| e.to_string())?;
    let cmd_path = cmd_dir.join(format!("{request_id}.cmd.json"));
    let body = serde_json::to_vec(&LiveCommandRequest {
        request_id: request_id.clone(),
        command,
    })
    .map_err(|e| e.to_string())?;
    voxy_assets::save_atomic_file(&cmd_path, &body, 64 * 1024).map_err(|e| e.to_string())?;

    let rep_path = rep_dir.join(format!("{request_id}.reply.json"));
    let deadline = Instant::now() + Duration::from_millis(timeout_ms.clamp(100, 15000));
    loop {
        if ctx.is_cancelled() {
            let _ = fs::remove_file(&cmd_path);
            return Err("live window command cancelled".to_owned());
        }
        if rep_path.is_file() {
            let rep_bytes = read_bounded(&rep_path, MAX_STATUS_BYTES)?;
            let _ = fs::remove_file(&rep_path);
            let reply: LiveCommandReply =
                serde_json::from_slice(&rep_bytes).map_err(|e| e.to_string())?;
            if reply.request_id != request_id {
                return Err("live command request ID mismatch".into());
            }
            if !reply.ok {
                return Err(reply
                    .error
                    .unwrap_or_else(|| "live editor command failed".to_owned()));
            }
            if inspect {
                return reply
                    .data
                    .map(ToolOutcome::ok)
                    .ok_or_else(|| "missing editor UI reply".to_owned());
            }
            return Ok(ToolOutcome::ok(json!({
                "ok": true,
                "requestId": reply.request_id,
                "frames": reply.frames,
                "playing": reply.playing,
                "simulationTicks": reply.simulation_ticks,
                "data": reply.data,
            }))
            .with_updates(&["voxy://editor/live-status"]));
        }
        if Instant::now() >= deadline {
            let _ = fs::remove_file(&cmd_path);
            return Err(format!(
                "timed out waiting for live window command {request_id}"
            ));
        }
        std::thread::sleep(Duration::from_millis(15));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play_session::PlayNavigationDiagnostics;
    use std::sync::Arc;
    use voxy_gameplay::NavigationRefreshState;
    use voxy_mcp::Router;

    fn live_status(
        playing: bool,
        navigation: Option<PlayNavigationDiagnostics>,
    ) -> crate::live_bridge::LiveEditorStatus {
        crate::live_bridge::LiveEditorStatus {
            version: 1,
            pid: std::process::id(),
            updated_at_unix_seconds: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs_f64(),
            frames: 42,
            playing,
            play_paused: false,
            selected_translation: None,
            simulation_ticks: 17,
            viewport_size: [1280, 720],
            color_format: "Bgra8UnormSrgb".into(),
            project_path: Some("/tmp/nav-project/project.voxy".into()),
            scene_path: Some("main.scene.json".into()),
            selected_object_id: None,
            inspected_object_id: None,
            game_ui_ready: false,
            editing_ui: false,
            ui_dragging: false,
            ui_selection_rect: None,
            game_tooltip_visible: false,
            animation_graph: None,
            selected_object_ids: Vec::new(),
            gizmo_mode: Default::default(),
            gizmo_snap: Default::default(),
            split_view: false,
            panels_visible: true,
            panels_ready: true,
            fog_preview_issue: None,
            grid_visible: false,
            object_count: 2,
            camera: crate::EditorCamera::default(),
            frame_attribution: None,
            profiler: Some(crate::ProfilerSnapshot {
                navigation,
                ..Default::default()
            }),
        }
    }

    fn write_status(dir: &std::path::Path, status: &crate::live_bridge::LiveEditorStatus) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("status.json"), serde_json::to_vec(status).unwrap()).unwrap();
    }

    fn diagnostics() -> PlayNavigationDiagnostics {
        PlayNavigationDiagnostics {
            revision: 3,
            last_state: Some(NavigationRefreshState::Rebuilt),
            refresh_attempts: 12,
            rejected_refreshes: 1,
            route_count: 1,
            grid_count: 1,
            has_navmesh: false,
            navmesh_is_baked: false,
            bake_metadata: None,
            preserved_routes: 0,
            frozen_routes: 0,
            recomputed_routes: 1,
            removed_routes: 0,
            unreachable_routes: 0,
            last_error: Some("goal is outside the destination region".into()),
        }
    }

    #[test]
    fn play_navigation_command_is_read_only_and_gates_live_state() {
        let dir = std::env::temp_dir().join(format!(
            "voxy-mcp-navigation-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        assert!(play_navigation_json(&dir).unwrap_err().contains("no live"));

        let mut stale = live_status(true, Some(diagnostics()));
        stale.updated_at_unix_seconds = 0.0;
        write_status(&dir, &stale);
        assert!(play_navigation_json(&dir).unwrap_err().contains("stale"));

        write_status(&dir, &live_status(false, None));
        let authoring = play_navigation_json(&dir).unwrap();
        assert_eq!(authoring["playing"], false);
        assert_eq!(authoring["available"], false);
        assert!(authoring["navigation"].is_null());
        assert!(
            authoring["reason"]
                .as_str()
                .unwrap()
                .contains("not in Play")
        );

        write_status(&dir, &live_status(true, None));
        let old_editor = play_navigation_json(&dir).unwrap();
        assert_eq!(old_editor["playing"], true);
        assert_eq!(old_editor["available"], false);
        assert!(
            old_editor["reason"]
                .as_str()
                .unwrap()
                .contains("did not publish")
        );

        write_status(&dir, &live_status(true, Some(diagnostics())));
        let payload = play_navigation_json(&dir).unwrap();
        assert_eq!(payload["available"], true);
        assert_eq!(payload["playing"], true);
        assert_eq!(payload["simulationTicks"], 17);
        assert_eq!(payload["navigation"]["revision"], 3);
        assert_eq!(payload["navigation"]["lastState"], "rebuilt");
        assert_eq!(payload["navigation"]["rejectedRefreshes"], 1);
        assert_eq!(
            payload["navigation"]["lastError"],
            "goal is outside the destination region"
        );

        let server = Arc::new(super::super::EngineMcpServer::new(None, None).unwrap());
        let router = Router::new(server);
        let _ = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "protocolVersion": "2025-06-18" }
        }));
        let defs = tool_defs();
        let tool = defs
            .iter()
            .find(|tool| tool.name == "editor_play_navigation")
            .expect("editor_play_navigation tool is registered");
        assert_eq!(
            tool.annotations
                .as_ref()
                .and_then(|annotations| annotations.read_only_hint),
            Some(true)
        );
        assert_eq!(
            tool.input_schema["additionalProperties"],
            serde_json::Value::Bool(false)
        );
        let call = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "editor_play_navigation",
                "arguments": { "live_dir": dir.to_string_lossy() }
            }
        }));
        assert_eq!(call["result"]["isError"], false, "{call}");
        assert_eq!(call["result"]["structuredContent"]["available"], true);
        assert_eq!(
            call["result"]["structuredContent"]["navigation"]["revision"],
            3
        );
        let missing = router.dispatch_sync(&json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "editor_play_navigation",
                "arguments": { "live_dir": dir.join("missing").to_string_lossy() }
            }
        }));
        assert_eq!(missing["result"]["isError"], true, "{missing}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
