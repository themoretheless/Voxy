//! HeadlessGame Play simulation (single-thread actor), package export, and MCP client calls.

use super::state::{EngineState, ToolOutcome};
use crate::{GameHost, HeadlessGame, ModelSource};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use voxy_mcp::{CancelToken, RequestContext, ToolDef};
use voxy_scene::ComponentRegistry;
use winit::keyboard::KeyCode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct InputModifiers {
    shift: bool,
    ctrl: bool,
}

enum PlayCommand {
    Ui {
        request: super::ui::PlayUiRequest,
        reply: mpsc::Sender<Result<Value, String>>,
    },
    Step {
        ticks: u32,
        dt: f64,
        delay_ms: Option<u64>,
        cancel: CancelToken,
        progress_tx: mpsc::Sender<u32>,
        reply: mpsc::Sender<Result<Value, String>>,
    },
    Input {
        key: Option<(KeyCode, bool)>,
        text: Option<String>,
        modifiers: Option<InputModifiers>,
        pointer: Option<([f32; 2], Option<[f32; 2]>, bool)>,
        focused: Option<bool>,
        reply: mpsc::Sender<Result<Value, String>>,
    },
    Snapshot {
        animation_node_id: Option<String>,
        reply: mpsc::Sender<Result<Value, String>>,
    },
    TransitionScene {
        scene_path: String,
        reply: mpsc::Sender<Result<Value, String>>,
    },
    Stop {
        reply: mpsc::Sender<Result<Value, String>>,
    },
}

#[derive(Debug)]
pub(crate) struct PlayWorker {
    tx: Mutex<mpsc::Sender<PlayCommand>>,
    join: Mutex<Option<JoinHandle<()>>>,
    initial_summary: Value,
}

impl PlayWorker {
    pub(crate) fn spawn(
        source: PathBuf,
        from_package: bool,
        registry: Arc<ComponentRegistry>,
    ) -> Result<Self, String> {
        let (tx, rx) = mpsc::channel();
        let (init_tx, init_rx) = mpsc::channel();
        let join = thread::spawn(move || {
            let host = GameHost::new((*registry).clone());
            let open_res = if from_package {
                HeadlessGame::open_package(&source, host)
            } else {
                HeadlessGame::open_project(&source, host)
            };
            let mut game = match open_res {
                Ok(g) => g,
                Err(e) => {
                    let _ = init_tx.send(Err(e.to_string()));
                    return;
                }
            };
            let ticks = game.fixed_ticks();
            let objects = match game.snapshot() {
                Ok(s) => s.objects.len(),
                Err(e) => {
                    let _ = game.stop();
                    let _ = init_tx.send(Err(e.to_string()));
                    return;
                }
            };
            let summary = json!({
                "running": true,
                "sourceKind": if from_package { "package" } else { "project" },
                "sourcePath": source.display().to_string(),
                "activeScenePath": game.active_scene_path(),
                "fixedTicks": ticks,
                "objectCount": objects,
            });
            let _ = init_tx.send(Ok(summary));
            run_play_actor(&mut game, &source, rx);
            let _ = game.stop();
        });
        let initial_summary = init_rx
            .recv()
            .map_err(|_| "play worker exited before initialization".to_owned())??;
        Ok(Self {
            tx: Mutex::new(tx),
            join: Mutex::new(Some(join)),
            initial_summary,
        })
    }

    pub(crate) fn step(
        &self,
        ctx: &RequestContext,
        ticks: u32,
        dt: f64,
        delay_ms: Option<u64>,
    ) -> Result<Value, String> {
        let (progress_tx, progress_rx) = mpsc::channel();
        let (reply_tx, reply_rx) = mpsc::channel();
        self.send(PlayCommand::Step {
            ticks,
            dt,
            delay_ms,
            cancel: ctx.cancel_token().clone(),
            progress_tx,
            reply: reply_tx,
        })?;
        loop {
            while let Ok(done) = progress_rx.try_recv() {
                ctx.report_progress(
                    f64::from(done),
                    Some(f64::from(ticks)),
                    Some("stepping simulation"),
                );
            }
            if let Ok(res) = reply_rx.recv_timeout(Duration::from_millis(10)) {
                while let Ok(done) = progress_rx.try_recv() {
                    ctx.report_progress(
                        f64::from(done),
                        Some(f64::from(ticks)),
                        Some("stepping simulation"),
                    );
                }
                return res;
            }
        }
    }

    pub(super) fn ui(&self, request: super::ui::PlayUiRequest) -> Result<Value, String> {
        let (reply, rx) = mpsc::channel();
        self.send(PlayCommand::Ui { request, reply })?;
        rx.recv().map_err(|_| "play worker stopped".to_owned())?
    }

    pub(crate) fn snapshot(&self, animation_node_id: Option<&str>) -> Result<Value, String> {
        let (tx, rx) = mpsc::channel();
        self.send(PlayCommand::Snapshot {
            animation_node_id: animation_node_id.map(str::to_owned),
            reply: tx,
        })?;
        rx.recv().map_err(|_| "play worker stopped".to_owned())?
    }

    pub(crate) fn stop(&self) -> Result<Value, String> {
        let (tx, rx) = mpsc::channel();
        let _ = self.send(PlayCommand::Stop { reply: tx });
        let res = rx
            .recv()
            .unwrap_or_else(|_| Err("play worker exited".to_owned()));
        if let Ok(mut guard) = self.join.lock()
            && let Some(join) = guard.take()
        {
            let _ = join.join();
        }
        res
    }

    fn send(&self, cmd: PlayCommand) -> Result<(), String> {
        self.tx
            .lock()
            .map_err(|_| "play command channel poisoned".to_owned())?
            .send(cmd)
            .map_err(|_| "play session is not running".to_owned())
    }
}

impl Drop for PlayWorker {
    fn drop(&mut self) {
        if let Ok(tx) = self.tx.lock() {
            let (reply, _) = mpsc::channel();
            let _ = tx.send(PlayCommand::Stop { reply });
        }
        if let Ok(mut guard) = self.join.lock()
            && let Some(join) = guard.take()
        {
            let _ = join.join();
        }
    }
}

fn run_play_actor(game: &mut HeadlessGame, source: &Path, rx: mpsc::Receiver<PlayCommand>) {
    let mut viewport = [1280.0_f32, 720.0_f32];
    let mut revision = 0u64;
    while let Ok(cmd) = rx.recv() {
        if matches!(
            &cmd,
            PlayCommand::Step { .. }
                | PlayCommand::Input { .. }
                | PlayCommand::TransitionScene { .. }
        ) {
            revision = revision.saturating_add(1);
        }
        match cmd {
            PlayCommand::Ui { request, reply } => {
                let result = request
                    .service(game, &mut viewport, &mut revision)
                    .map_err(|e| e.to_string());
                let _ = reply.send(result);
            }
            PlayCommand::Step {
                ticks,
                dt,
                delay_ms,
                cancel,
                progress_tx,
                reply,
            } => {
                let res = step_game(game, ticks, dt, delay_ms, &cancel, &progress_tx);
                let _ = reply.send(res);
            }
            PlayCommand::Input {
                key,
                text,
                modifiers,
                pointer,
                focused,
                reply,
            } => {
                let res = apply_game_input(
                    game,
                    &mut viewport,
                    key,
                    text.as_deref(),
                    modifiers,
                    pointer,
                    focused,
                );
                let _ = reply.send(res);
            }
            PlayCommand::Snapshot {
                animation_node_id,
                reply,
            } => {
                let _ = reply.send(capture_game_snapshot(
                    game,
                    source,
                    animation_node_id.as_deref(),
                ));
            }
            PlayCommand::TransitionScene { scene_path, reply } => {
                let res = game
                    .transition_scene(&scene_path)
                    .map_err(|e| e.to_string())
                    .and_then(|()| {
                        let scene = game.snapshot().map_err(|e| e.to_string())?;
                        Ok(json!({
                            "transitioned": true,
                            "activeScenePath": game.active_scene_path(),
                            "fixedTicks": game.fixed_ticks(),
                            "objectCount": scene.objects.len(),
                        }))
                    });
                let _ = reply.send(res);
            }
            PlayCommand::Stop { reply } => {
                let _ = reply.send(Ok(
                    json!({ "stopped": true, "finalTicks": game.fixed_ticks() }),
                ));
                break;
            }
        }
    }
}

fn step_game(
    game: &mut HeadlessGame,
    ticks: u32,
    dt: f64,
    delay_ms: Option<u64>,
    cancel: &CancelToken,
    progress_tx: &mpsc::Sender<u32>,
) -> Result<Value, String> {
    let mut executed = 0u32;
    for step in 1..=ticks {
        if cancel.is_cancelled() {
            return Err(format!("play_step cancelled after {executed} ticks"));
        }
        game.advance(dt).map_err(|e| e.to_string())?;
        executed = step;
        if step == ticks || step % 8 == 0 || delay_ms.is_some() {
            let _ = progress_tx.send(step);
        }
        if let Some(d) = delay_ms
            && d > 0
        {
            thread::sleep(Duration::from_millis(d.min(100)));
        }
    }
    Ok(json!({
        "stepped": executed,
        "fixedTicks": game.fixed_ticks(),
        "audioStats": game.audio_stats(),
        "frameAttribution": game.frame_attribution(),
    }))
}

fn apply_game_input(
    game: &mut HeadlessGame,
    viewport: &mut [f32; 2],
    key: Option<(KeyCode, bool)>,
    text: Option<&str>,
    modifiers: Option<InputModifiers>,
    pointer: Option<([f32; 2], Option<[f32; 2]>, bool)>,
    focused: Option<bool>,
) -> Result<Value, String> {
    // Modifiers apply before focus so an explicit focus-loss edge always clears
    // them, matching native window focus handling.
    if let Some(modifiers) = modifiers {
        game.set_modifiers(modifiers.shift, modifiers.ctrl);
    }
    if let Some(f) = focused {
        game.set_focused(f);
    }
    match (key, text) {
        (Some((code, pressed)), text) => game
            .text_key(code, pressed, text)
            .map_err(|e| e.to_string())?,
        (None, Some(text)) => match game.ime(text) {
            Ok(true) => {}
            Ok(false) => {
                return Err("no focused editable UI text field for text input".to_owned());
            }
            Err(error) => return Err(format!("text input rejected: {error}")),
        },
        (None, None) => {}
    }
    if let Some((point, vp, pressed)) = pointer {
        let size = vp.unwrap_or(*viewport);
        game.pointer(point, size, pressed)
            .map_err(|e| e.to_string())?;
        *viewport = size;
    }
    Ok(json!({ "applied": true, "fixedTicks": game.fixed_ticks() }))
}

fn capture_game_snapshot(
    game: &HeadlessGame,
    source: &Path,
    animation_node_id: Option<&str>,
) -> Result<Value, String> {
    let scene = game.snapshot().map_err(|e| e.to_string())?;
    let camera = game.presentation_camera();
    let char_rep = game.character_replication_snapshot().ok();
    let animation = match animation_node_id {
        Some(id) => game
            .animation_snapshot(&voxy_scene::ObjectId(id.into()))
            .map_err(|e| e.to_string())?,
        None => None,
    };
    Ok(json!({
        "sourcePath": source.display().to_string(),
        "activeScenePath": game.active_scene_path(),
        "fixedTicks": game.fixed_ticks(),
        "audioStats": game.audio_stats(),
        "camera": camera,
        "hasCharacterPhysics": char_rep.as_ref().is_some_and(|c| c.physics.is_some()),
        "animation": animation,
        "frameAttribution": game.frame_attribution(),
        "scene": scene,
    }))
}

pub(crate) fn tool_defs() -> Vec<ToolDef> {
    let mut defs = play_tool_defs();
    defs.extend(package_tool_defs());
    defs
}

fn play_tool_defs() -> Vec<ToolDef> {
    vec![
        ToolDef::new(
            "play_start",
            "Start a HeadlessGame Play simulation from the active project, a project.voxy path, or a .voxypkg package.",
            json!({
                "type": "object",
                "properties": { "project_path": { "type": "string" }, "package_path": { "type": "string" } },
                "additionalProperties": false
            }),
        ),
        ToolDef::new(
            "play_step",
            "Advance HeadlessGame by N fixed ticks (cancellable via notifications/cancelled with _meta.progressToken progress).",
            json!({
                "type": "object",
                "properties": {
                    "ticks": { "type": "integer", "minimum": 1, "maximum": 3600, "default": 1 },
                    "step_seconds": { "type": "number", "exclusiveMinimum": 0, "maximum": 0.2, "default": 0.0166666667 },
                    "tick_delay_ms": { "type": "integer", "minimum": 0, "maximum": 100 }
                },
                "additionalProperties": false
            }),
        ),
        ToolDef::new(
            "play_input",
            "Deliver keyboard press/release, typed text, pointer click/move, modifier state, or focus change to the active HeadlessGame session. Editing keys include Backspace, Delete, Home and End. modifiers replaces the Play Shift/Ctrl state (omitted keeps current; [] clears; focus loss and Play start/stop clear it) and enables native-like Shift+Arrow/Home/End selection plus Ctrl+A/C/X/V and Ctrl+Left/Right/Backspace/Delete. Headless text input keeps an internal clipboard for Ctrl+C/X/V when no system clipboard is available (copy/cut update it). Clicking an editable UI text field places the caret at the clicked character boundary. With key, text routes like native key+text input; without key, text requires a focused editable UI text field and inserts at the caret. Text above the 256-byte input bound or the focused field's max_bytes budget is rejected explicitly without leaking the key press.",
            json!({
                "type": "object",
                "properties": {
                    "key": { "type": "string" },
                    "pressed": { "type": "boolean" },
                    "modifiers": {
                        "type": "array",
                        "items": { "type": "string", "enum": ["shift", "ctrl"] },
                        "uniqueItems": true,
                        "maxItems": 2,
                        "description": "Replace the current Play modifier state: unique shift/ctrl values. Omit to keep the current state; [] clears it. Focus loss and Play start/stop also clear modifiers."
                    },
                    "text": {
                        "type": "string",
                        "minLength": 1,
                        "maxLength": 256,
                        "description": "Printable text (no control characters) for the focused UI text field. The authoritative bound is 1..=256 UTF-8 bytes (JSON maxLength counts code points); focused fields may allow fewer bytes via max_bytes. Pair with key for native key+text routing or send alone to insert at the caret."
                    },
                    "pointer": {
                        "type": "object",
                        "properties": {
                            "point": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 },
                            "viewport": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 },
                            "pressed": { "type": "boolean" }
                        },
                        "required": ["point", "pressed"],
                        "additionalProperties": false
                    },
                    "focused": { "type": "boolean" }
                },
                "additionalProperties": false
            }),
        ),
        ToolDef::new(
            "play_snapshot",
            "Capture fixed tick count, scene document, presentation camera, audio stats, character physics, and optional skeletal animation snapshot.",
            json!({
                "type": "object",
                "properties": { "animation_node_id": { "type": "string" } },
                "additionalProperties": false
            }),
        ),
        ToolDef::new(
            "play_transition_scene",
            "Transition the active HeadlessGame Play session to another .scene.json in the project or .voxypkg package while synchronizing active background workers.",
            json!({
                "type": "object",
                "properties": { "scene_path": { "type": "string" } },
                "required": ["scene_path"],
                "additionalProperties": false
            }),
        ),
        ToolDef::new(
            "play_stop",
            "Stop the active HeadlessGame Play session and join resource workers cleanly.",
            json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        ),
    ]
}

fn package_tool_defs() -> Vec<ToolDef> {
    vec![
        ToolDef::new(
            "package_export_project",
            "Export a validated Voxy project into a standalone immutable .voxypkg distribution.",
            json!({
                "type": "object",
                "properties": { "project_path": { "type": "string" }, "output_path": { "type": "string" } },
                "required": ["output_path"],
                "additionalProperties": false
            }),
        ),
        ToolDef::new(
            "package_export_game",
            "Export a model + scene pair into an immutable game package.",
            json!({
                "type": "object",
                "properties": {
                    "model_path": { "type": "string" },
                    "manifest_path": { "type": "string" },
                    "asset": { "type": "string" },
                    "scene_path": { "type": "string" },
                    "output_path": { "type": "string" }
                },
                "required": ["scene_path", "output_path"],
                "additionalProperties": false
            }),
        ),
        ToolDef::new(
            "client_bridge_probe",
            "Invoke MCP server->client capabilities (`roots`, `sampling`, `elicitation`, or `ping`) cleanly without holding server locks.",
            json!({
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["roots", "sampling", "elicitation", "ping"] },
                    "payload": { "type": "object" }
                },
                "required": ["action"],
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
        "play_start" => play_start(state, arguments),
        "play_step" => play_step(state, ctx, arguments),
        "play_input" => play_input(state, arguments),
        "play_snapshot" => play_snapshot(state, arguments),
        "play_transition_scene" => play_transition_scene(state, arguments),
        "play_stop" => play_stop(state, arguments),
        "package_export_project" => package_export_project(state, ctx, arguments),
        "package_export_game" => package_export_game(ctx, arguments),
        _ => Err(format!("unknown play/package tool: {name}")),
    }
}

pub(crate) fn run_client_bridge_probe(
    ctx: &RequestContext,
    arguments: Value,
) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        action: String,
        #[serde(default)]
        payload: Option<Value>,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    match args.action.as_str() {
        "ping" => {
            ctx.ping_client()?;
            Ok(ToolOutcome::ok(json!({ "action": "ping", "ok": true })))
        }
        "roots" => {
            let roots = ctx.list_roots()?;
            let mut projects = Vec::new();
            for root in &roots {
                if let Some(dir) = root.uri.strip_prefix("file://") {
                    let candidate = Path::new(dir).join("project.voxy");
                    if candidate.is_file() {
                        projects.push(candidate.display().to_string());
                    }
                }
            }
            Ok(ToolOutcome::ok(json!({
                "action": "roots",
                "roots": roots,
                "discoveredProjects": projects,
            })))
        }
        "sampling" => {
            let params = args.payload.unwrap_or_else(|| {
                json!({
                    "messages": [{ "role": "user", "content": { "type": "text", "text": "Inspect active Voxy scene." } }],
                    "maxTokens": 128
                })
            });
            let reply = ctx.create_sampling_message(params)?;
            Ok(ToolOutcome::ok(
                json!({ "action": "sampling", "reply": reply }),
            ))
        }
        "elicitation" => {
            let params = args.payload.unwrap_or_else(|| {
                json!({
                    "message": "Confirm Voxy project action",
                    "requestedSchema": {
                        "type": "object",
                        "properties": { "confirm": { "type": "boolean" } },
                        "required": ["confirm"]
                    }
                })
            });
            let reply = ctx.create_elicitation(params)?;
            Ok(ToolOutcome::ok(
                json!({ "action": "elicitation", "reply": reply }),
            ))
        }
        other => Err(format!("unsupported client_bridge_probe action: {other}")),
    }
}

fn play_start(state: &mut EngineState, arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        project_path: Option<String>,
        package_path: Option<String>,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    if args.project_path.is_some() && args.package_path.is_some() {
        return Err("specify either project_path or package_path, not both".to_owned());
    }
    if let Some(existing) = state.play.take() {
        existing.stop()?;
    }
    let (source, from_package) = if let Some(pkg) = args.package_path {
        (PathBuf::from(pkg), true)
    } else {
        let p = match args.project_path {
            Some(s) => PathBuf::from(s),
            None => state.require_project()?.project.descriptor_path.clone(),
        };
        (p, false)
    };
    let worker = PlayWorker::spawn(source, from_package, Arc::clone(&state.registry))?;
    let summary = worker.initial_summary.clone();
    state.play = Some(std::sync::Arc::new(worker));
    Ok(ToolOutcome::ok(summary).with_updates(&["voxy://play/state"]))
}

pub(crate) fn run_play_step_unlocked(
    state_mutex: &std::sync::Mutex<EngineState>,
    ctx: &RequestContext,
    arguments: Value,
) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        #[serde(default = "one")]
        ticks: u32,
        #[serde(default = "default_dt")]
        step_seconds: f64,
        #[serde(default)]
        tick_delay_ms: Option<u64>,
    }
    const fn one() -> u32 {
        1
    }
    const fn default_dt() -> f64 {
        1.0 / 60.0
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    if !(1..=3600).contains(&args.ticks) {
        return Err("ticks must be in 1..=3600".to_owned());
    }
    let worker = {
        let guard = state_mutex
            .lock()
            .map_err(|_| "engine MCP state poisoned".to_owned())?;
        std::sync::Arc::clone(
            guard
                .play
                .as_ref()
                .ok_or_else(|| "no play session running (call play_start first)".to_owned())?,
        )
    };
    let res = worker.step(ctx, args.ticks, args.step_seconds, args.tick_delay_ms)?;
    Ok(ToolOutcome::ok(res).with_updates(&["voxy://play/state"]))
}

fn play_step(
    state: &mut EngineState,
    ctx: &RequestContext,
    arguments: Value,
) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        #[serde(default = "one")]
        ticks: u32,
        #[serde(default = "default_dt")]
        step_seconds: f64,
        #[serde(default)]
        tick_delay_ms: Option<u64>,
    }
    const fn one() -> u32 {
        1
    }
    const fn default_dt() -> f64 {
        1.0 / 60.0
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    if !(1..=3600).contains(&args.ticks) {
        return Err("ticks must be in 1..=3600".to_owned());
    }
    let res = state
        .require_play()?
        .step(ctx, args.ticks, args.step_seconds, args.tick_delay_ms)?;
    Ok(ToolOutcome::ok(res).with_updates(&["voxy://play/state"]))
}

fn play_input(state: &mut EngineState, arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct PointerArgs {
        point: [f32; 2],
        viewport: Option<[f32; 2]>,
        pressed: bool,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        key: Option<String>,
        pressed: Option<bool>,
        modifiers: Option<Vec<String>>,
        text: Option<String>,
        pointer: Option<PointerArgs>,
        focused: Option<bool>,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let key = match &args.key {
        Some(name) => Some((parse_key_code(name)?, args.pressed.unwrap_or(true))),
        None => None,
    };
    let modifiers = args.modifiers.as_deref().map(parse_modifiers).transpose()?;
    let text = match &args.text {
        Some(value) => {
            validate_input_text(value)?;
            Some(value.clone())
        }
        None => None,
    };
    let pointer = args.pointer.map(|p| (p.point, p.viewport, p.pressed));
    let play = state.require_play()?;
    let (tx, rx) = mpsc::channel();
    play.send(PlayCommand::Input {
        key,
        text,
        modifiers,
        pointer,
        focused: args.focused,
        reply: tx,
    })?;
    let res = rx.recv().map_err(|_| "play worker stopped".to_owned())??;
    Ok(ToolOutcome::ok(res))
}

fn play_snapshot(state: &mut EngineState, arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        animation_node_id: Option<String>,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let snap = state
        .require_play()?
        .snapshot(args.animation_node_id.as_deref())?;
    Ok(ToolOutcome::ok(snap))
}

fn play_transition_scene(state: &mut EngineState, arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        scene_path: String,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let play = state.require_play()?;
    let (tx, rx) = mpsc::channel();
    play.send(PlayCommand::TransitionScene {
        scene_path: args.scene_path,
        reply: tx,
    })?;
    let res = rx.recv().map_err(|_| "play worker stopped".to_owned())??;
    Ok(ToolOutcome::ok(res).with_updates(&["voxy://play/state"]))
}

fn play_stop(state: &mut EngineState, arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Empty {}
    let _: Empty = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let play = state
        .play
        .take()
        .ok_or_else(|| "no play session running".to_owned())?;
    let res = play.stop()?;
    Ok(ToolOutcome::ok(res).with_updates(&["voxy://play/state"]))
}

fn package_export_project(
    state: &mut EngineState,
    ctx: &RequestContext,
    arguments: Value,
) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        project_path: Option<String>,
        output_path: String,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let source = match args.project_path {
        Some(p) => PathBuf::from(p),
        None => state.require_project()?.project.descriptor_path.clone(),
    };
    let output = PathBuf::from(&args.output_path);
    ctx.report_progress(0.25, Some(1.0), Some("validating project closure"));
    crate::export_project_package_with_components(&source, &output, (*state.registry).clone())
        .map_err(|e| e.to_string())?;
    ctx.report_progress(1.0, Some(1.0), Some("package written"));
    let bytes = std::fs::read(&output).map_err(|e| e.to_string())?;
    Ok(ToolOutcome::ok(json!({
        "exported": true,
        "projectPath": source.display().to_string(),
        "outputPath": output.display().to_string(),
        "bytes": bytes.len(),
        "blake3": blake3::hash(&bytes).to_hex().to_string(),
    })))
}

fn package_export_game(ctx: &RequestContext, arguments: Value) -> Result<ToolOutcome, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        model_path: Option<String>,
        manifest_path: Option<String>,
        asset: Option<String>,
        scene_path: String,
        output_path: String,
    }
    let args: Args = serde_json::from_value(arguments).map_err(|e| e.to_string())?;
    let source = match (args.model_path, args.manifest_path, args.asset) {
        (Some(file), None, None) => ModelSource::File(PathBuf::from(file)),
        (None, Some(manifest), Some(asset)) => ModelSource::Manifest {
            path: PathBuf::from(manifest),
            asset: voxy_assets::AssetId(asset),
        },
        _ => return Err("supply either model_path OR (manifest_path + asset)".to_owned()),
    };
    let output = PathBuf::from(&args.output_path);
    ctx.report_progress(0.25, Some(1.0), Some("exporting game package"));
    crate::export_game_package(&source, Path::new(&args.scene_path), &output)
        .map_err(|e| e.to_string())?;
    ctx.report_progress(1.0, Some(1.0), Some("package written"));
    let bytes = std::fs::read(&output).map_err(|e| e.to_string())?;
    Ok(ToolOutcome::ok(json!({
        "exported": true,
        "outputPath": output.display().to_string(),
        "bytes": bytes.len(),
        "blake3": blake3::hash(&bytes).to_hex().to_string(),
    })))
}

fn parse_key_code(name: &str) -> Result<KeyCode, String> {
    match name {
        "ArrowLeft" | "Left" => Ok(KeyCode::ArrowLeft),
        "ArrowRight" | "Right" => Ok(KeyCode::ArrowRight),
        "ArrowUp" | "Up" => Ok(KeyCode::ArrowUp),
        "ArrowDown" | "Down" => Ok(KeyCode::ArrowDown),
        "Backspace" | "Bksp" => Ok(KeyCode::Backspace),
        "Delete" | "Del" => Ok(KeyCode::Delete),
        "Home" => Ok(KeyCode::Home),
        "End" => Ok(KeyCode::End),
        "PageUp" => Ok(KeyCode::PageUp),
        "PageDown" => Ok(KeyCode::PageDown),
        "Space" | " " => Ok(KeyCode::Space),
        "Enter" | "Return" => Ok(KeyCode::Enter),
        "Escape" | "Esc" => Ok(KeyCode::Escape),
        "Tab" => Ok(KeyCode::Tab),
        "KeyW" | "W" | "w" => Ok(KeyCode::KeyW),
        "KeyA" | "A" | "a" => Ok(KeyCode::KeyA),
        "KeyS" | "S" | "s" => Ok(KeyCode::KeyS),
        "KeyD" | "D" | "d" => Ok(KeyCode::KeyD),
        "KeyQ" | "Q" | "q" => Ok(KeyCode::KeyQ),
        "KeyE" | "E" | "e" => Ok(KeyCode::KeyE),
        "KeyC" | "C" | "c" => Ok(KeyCode::KeyC),
        "KeyX" | "X" | "x" => Ok(KeyCode::KeyX),
        "KeyV" | "V" | "v" => Ok(KeyCode::KeyV),
        "KeyZ" | "Z" | "z" => Ok(KeyCode::KeyZ),
        "KeyY" | "Y" | "y" => Ok(KeyCode::KeyY),
        "Digit0" | "0" => Ok(KeyCode::Digit0),
        "Digit1" | "1" => Ok(KeyCode::Digit1),
        "Digit2" | "2" => Ok(KeyCode::Digit2),
        "Digit3" | "3" => Ok(KeyCode::Digit3),
        "F1" => Ok(KeyCode::F1),
        "F5" => Ok(KeyCode::F5),
        "F6" => Ok(KeyCode::F6),
        "F9" => Ok(KeyCode::F9),
        "F10" => Ok(KeyCode::F10),
        _ => Err(format!("unsupported key code `{name}`")),
    }
}

const MAX_INPUT_TEXT_BYTES: usize = 256;

fn validate_input_text(text: &str) -> Result<(), String> {
    if text.is_empty() || text.len() > MAX_INPUT_TEXT_BYTES {
        return Err(format!(
            "text must contain 1..={MAX_INPUT_TEXT_BYTES} UTF-8 bytes"
        ));
    }
    if text.chars().any(char::is_control) {
        return Err("text must not contain control characters".to_owned());
    }
    Ok(())
}

fn parse_modifiers(names: &[String]) -> Result<InputModifiers, String> {
    if names.len() > 2 {
        return Err("modifiers accepts at most two unique values: shift, ctrl".to_owned());
    }
    let mut shift = false;
    let mut ctrl = false;
    for name in names {
        match name.as_str() {
            "shift" if !shift => shift = true,
            "ctrl" if !ctrl => ctrl = true,
            "shift" | "ctrl" => return Err(format!("duplicate modifier `{name}`")),
            other => {
                return Err(format!(
                    "unsupported modifier `{other}`; expected shift or ctrl"
                ));
            }
        }
    }
    Ok(InputModifiers { shift, ctrl })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_key_parser_covers_editing_keys_and_rejects_unknown() {
        assert_eq!(parse_key_code("Backspace").unwrap(), KeyCode::Backspace);
        assert_eq!(parse_key_code("Delete").unwrap(), KeyCode::Delete);
        assert_eq!(parse_key_code("Home").unwrap(), KeyCode::Home);
        assert_eq!(parse_key_code("End").unwrap(), KeyCode::End);
        assert_eq!(parse_key_code("PageUp").unwrap(), KeyCode::PageUp);
        assert_eq!(parse_key_code("PageDown").unwrap(), KeyCode::PageDown);
        assert_eq!(parse_key_code("KeyC").unwrap(), KeyCode::KeyC);
        assert_eq!(parse_key_code("KeyX").unwrap(), KeyCode::KeyX);
        assert_eq!(parse_key_code("KeyV").unwrap(), KeyCode::KeyV);
        assert!(parse_key_code("NotAKey").is_err());
    }

    #[test]
    fn input_modifiers_parse_unique_shift_ctrl_and_reject_duplicates_unknown_or_excess() {
        assert_eq!(
            parse_modifiers(&[]).unwrap(),
            InputModifiers {
                shift: false,
                ctrl: false
            }
        );
        assert_eq!(
            parse_modifiers(&["shift".into()]).unwrap(),
            InputModifiers {
                shift: true,
                ctrl: false
            }
        );
        assert_eq!(
            parse_modifiers(&["ctrl".into(), "shift".into()]).unwrap(),
            InputModifiers {
                shift: true,
                ctrl: true
            }
        );
        assert!(parse_modifiers(&["shift".into(), "shift".into()]).is_err());
        assert!(parse_modifiers(&["alt".into()]).is_err());
        assert!(parse_modifiers(&["shift".into(), "ctrl".into(), "shift".into()]).is_err());
    }

    #[test]
    fn input_text_validation_accepts_unicode_and_rejects_empty_control_or_oversized() {
        assert!(validate_input_text("Hello, мир!").is_ok());
        assert!(validate_input_text("").is_err());
        assert!(validate_input_text("bad\nline").is_err());
        assert!(validate_input_text("tab\there").is_err());
        assert!(validate_input_text(&"a".repeat(MAX_INPUT_TEXT_BYTES)).is_ok());
        assert!(validate_input_text(&"a".repeat(MAX_INPUT_TEXT_BYTES + 1)).is_err());
    }
}
