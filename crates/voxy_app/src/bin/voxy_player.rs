//! Standalone editor-free executable player (`voxy_player`).
//!
//! Launches a `.voxy` project directory/descriptor or a zero-extract `.voxypkg` / `.vpak`
//! archive with zero dependency on `voxy_editor`.

#[path = "voxy_player/accessibility.rs"]
mod accessibility;
#[path = "voxy_player/audio_focus.rs"]
mod audio_focus;
#[path = "voxy_player/frame_report.rs"]
mod frame_report;
#[path = "voxy_player/keyboard.rs"]
mod keyboard;
use voxy_native_player::{loader, render, runtime};
use voxy_player::desktop::slots;
#[path = "voxy_player/ui_navigation.rs"]
mod ui_navigation;
#[path = "voxy_player/window_chrome.rs"]
mod window_chrome;

use glam::Vec2;
use loader::{LoadedPlayerProject, build_player_registry};
use render::{StandaloneGraphics, capture_offscreen_png};
use runtime::{AUDIO_RATE, FIXED_DT, StandaloneRuntime};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use voxy_audio_device::{OutputConnection, OutputDeviceWorker};
use voxy_player::desktop::controls::RebindPanel;
use voxy_render::{RenderOutcome, SceneSurface};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, Ime, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

#[derive(Debug)]
struct PlayerCli {
    target: PathBuf,
    bundled: bool,
    headless: bool,
    ticks: u32,
    capture: Option<PathBuf>,
    save: Option<PathBuf>,
    load: Option<PathBuf>,
    slot_dir: Option<PathBuf>,
    save_slot: Option<String>,
    load_slot: Option<String>,
    quick_slot: Option<String>,
    width: u32,
    height: u32,
    fullscreen: bool,
    paused: bool,
    ui_click: Option<[f32; 2]>,
    press_keys: Vec<KeyCode>,
    replay: Option<voxy_player::replay::Replay>,
    profile: frame_report::FrameOptions,
}

impl PlayerCli {
    fn needs_checkpoint(&self) -> bool {
        (!self.headless && self.capture.is_none())
            || self.save.is_some()
            || self.save_slot.is_some()
    }

    fn slot_root(&self, project: &LoadedPlayerProject) -> Result<PathBuf, String> {
        if let Some(path) = &self.slot_dir {
            return Ok(path.clone());
        }
        if self.bundled
            && ((!self.headless && self.capture.is_none())
                || self.load_slot.is_some()
                || self.save_slot.is_some())
        {
            let package = project.packaged.as_ref().ok_or("missing bundled game")?;
            return slots::bundled_slot_root(&package.package);
        }
        Ok(PathBuf::from("saves"))
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "flat CLI grammar is easier to audit as one parser"
)]
fn parse_cli(args: impl Iterator<Item = String>) -> Result<PlayerCli, String> {
    let mut cli = PlayerCli {
        target: PathBuf::new(),
        bundled: false,
        headless: false,
        ticks: 0,
        capture: None,
        save: None,
        load: None,
        slot_dir: None,
        save_slot: None,
        load_slot: None,
        quick_slot: None,
        width: 960,
        height: 540,
        fullscreen: false,
        paused: false,
        ui_click: None,
        press_keys: Vec::new(),
        replay: None,
        profile: frame_report::FrameOptions::default(),
    };
    let mut manual_timing = false;
    let mut target: Option<PathBuf> = None;
    let mut iter = args.peekable();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-h" | "--help" => return Err(usage_text()),
            "--headless" => cli.headless = true,
            "--frame-report" | "--offscreen-report" => {
                if cli.profile.output.is_some() {
                    return Err("select one frame report output".into());
                }
                cli.profile.offscreen = arg == "--offscreen-report";
                cli.profile.gpu_timing |= cli.profile.offscreen;
                cli.profile.output =
                    Some(iter.next().ok_or("frame report requires a path")?.into());
            }
            "--frame-png" => {
                cli.profile.image = Some(iter.next().ok_or("--frame-png requires a path")?.into());
            }
            "--warmup" => {
                cli.profile.warmup = Some(
                    iter.next()
                        .ok_or("--warmup requires a frame count")?
                        .parse()
                        .map_err(|e| format!("invalid --warmup: {e}"))?,
                );
            }
            "--frames" => {
                cli.profile.frames = Some(
                    iter.next()
                        .ok_or("--frames requires a frame count")?
                        .parse()
                        .map_err(|e| format!("invalid --frames: {e}"))?,
                );
            }
            "--unthrottled" => cli.profile.unthrottled = true,
            "--gpu-timing" => cli.profile.gpu_timing = true,
            "--replay" => {
                if cli.replay.is_some() {
                    return Err("only one --replay is allowed".into());
                }
                let path = iter.next().ok_or("--replay requires a JSON file")?;
                cli.replay = Some(voxy_player::replay::Replay::read(path.as_ref())?);
                cli.profile.tape_path = Some(path.into());
            }
            "--user-saves" => cli.bundled = true,
            "--fullscreen" => cli.fullscreen = true,
            "--paused" => cli.paused = true,
            "--ticks" => {
                manual_timing = true;
                let val = iter.next().ok_or("--ticks requires a number")?;
                cli.ticks = val.parse().map_err(|e| format!("invalid --ticks: {e}"))?;
            }
            "--save" => {
                cli.save = Some(PathBuf::from(
                    iter.next().ok_or("--save requires a slot path")?,
                ));
            }
            "--load" => {
                cli.load = Some(PathBuf::from(
                    iter.next().ok_or("--load requires a slot path")?,
                ));
            }
            "--slot-dir" => {
                cli.slot_dir = Some(PathBuf::from(
                    iter.next().ok_or("--slot-dir requires a directory")?,
                ));
            }
            "--save-slot" => {
                cli.save_slot = Some(iter.next().ok_or("--save-slot requires a name")?);
            }
            "--load-slot" => {
                cli.load_slot = Some(iter.next().ok_or("--load-slot requires a name")?);
            }
            "--quick-slot" => {
                cli.quick_slot = Some(iter.next().ok_or("--quick-slot requires a name")?);
            }
            "--capture" => {
                let val = iter.next().ok_or("--capture requires an output PNG path")?;
                cli.capture = Some(PathBuf::from(val));
            }
            "--width" => {
                manual_timing = true;
                let val = iter.next().ok_or("--width requires pixels")?;
                cli.width = val.parse().map_err(|e| format!("invalid --width: {e}"))?;
            }
            "--height" => {
                manual_timing = true;
                let val = iter.next().ok_or("--height requires pixels")?;
                cli.height = val.parse().map_err(|e| format!("invalid --height: {e}"))?;
            }
            "--click" => {
                let x: f32 = iter
                    .next()
                    .ok_or("--click requires X Y")?
                    .parse()
                    .map_err(|e| format!("--click X: {e}"))?;
                let y: f32 = iter
                    .next()
                    .ok_or("--click requires Y")?
                    .parse()
                    .map_err(|e| format!("--click Y: {e}"))?;
                cli.ui_click = Some([x, y]);
            }
            "--key" => {
                let name = iter.next().ok_or("--key requires a key name")?;
                cli.press_keys.push(parse_named_key(&name)?);
            }
            other if other.starts_with('-') => {
                return Err(format!("unknown flag {other}\n\n{}", usage_text()));
            }
            positional => {
                if target.is_some() {
                    return Err(format!("unexpected extra argument {positional}"));
                }
                target = Some(PathBuf::from(positional));
            }
        }
    }
    if cli.bundled {
        if cli.slot_dir.is_some() {
            return Err("--user-saves and --slot-dir are mutually exclusive".into());
        }
        if target.as_ref().is_some_and(|path| {
            !matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("vpak" | "voxypkg")
            )
        }) {
            return Err("--user-saves requires a packaged game".into());
        }
    }
    cli.target = match target {
        Some(path) => path,
        None => {
            cli.bundled = true;
            default_bundled_package()?
        }
    };
    if let Some(replay) = &cli.replay {
        if manual_timing
            || !cli.press_keys.is_empty()
            || cli.ui_click.is_some()
            || cli.paused
            || cli.fullscreen
        {
            return Err("--replay supplies its own viewport, input and ticks".into());
        }
        cli.headless |= cli.profile.output.is_none();
        [cli.width, cli.height] = replay.viewport();
    } else if cli.headless && cli.ticks == 0 {
        cli.ticks = 10;
    }
    cli.profile.check(&cli)?;
    if cli.save.is_some() && cli.save_slot.is_some() {
        return Err("--save and --save-slot are mutually exclusive".into());
    }
    if cli.load.is_some() && cli.load_slot.is_some() {
        return Err("--load and --load-slot are mutually exclusive".into());
    }
    for (flag, name) in [
        ("--quick-slot", &cli.quick_slot),
        ("--load-slot", &cli.load_slot),
        ("--save-slot", &cli.save_slot),
    ] {
        if let Some(name) = name {
            slots::validate_name(name).map_err(|error| format!("{flag}: {error}"))?;
        }
    }
    Ok(cli)
}

fn usage_text() -> String {
    "Usage: voxy_player [<project.voxy | dir | game.voxypkg | game.vpak>] [--headless] [--ticks N] \
     [--save slot] [--load slot] [--save-slot name] [--load-slot name] [--slot-dir dir | --user-saves] [--quick-slot name] [--capture out.png] [--width W] [--height H] [--click X Y] [--key W|S|A|D|Space]\n\
     --replay FILE.json runs a fixed-step input tape headlessly with optional save, load and capture.\n\
     --frame-report FILE.json [--warmup 60] [--frames 300] [--unthrottled] [--gpu-timing] measures a window, optionally with --replay.\n\
     --offscreen-report FILE.json [--warmup 60] [--frames 300] [--replay INPUT.json] renders with GPU timestamps and no window.\n\\
     --frame-png FILE.png also captures the final frame. Offscreen reports have no presentation statistics.\n\
     `--ticks` applies to `--headless` and `--capture`; the window runs until it is closed.\n\
     Named slots use ./saves for explicit paths and per-game user data for bundled games or --user-saves.\n\
     In the window F5/F6 write/restore the quick slot (default \"quick\"); F9 restores the --load/--load-slot state."
        .to_owned()
}

fn default_bundled_package() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("executable has no parent directory")?;
    // Missing bundle data is a launch error, not help: it must exit non-zero so a
    // launcher or smoke script cannot mistake a broken bundle for a successful run.
    find_bundled_package(dir).ok_or_else(|| {
        format!(
            "no game package next to {}; pass a project path\n\n{}",
            dir.display(),
            usage_text()
        )
    })
}

/// Next to the executable for a plain folder, or in Contents/Resources for a
/// macOS app bundle (a data file in Contents/MacOS breaks codesign).
fn find_bundled_package(dir: &std::path::Path) -> Option<PathBuf> {
    [
        dir.join("game.voxypkg"),
        dir.join("game.vpak"),
        dir.join("../Resources/game.voxypkg"),
        dir.join("../Resources/game.vpak"),
    ]
    .into_iter()
    .find(|candidate| candidate.is_file())
}

fn parse_named_key(name: &str) -> Result<KeyCode, String> {
    match name.to_ascii_lowercase().as_str() {
        "w" => Ok(KeyCode::KeyW),
        "s" => Ok(KeyCode::KeyS),
        "a" => Ok(KeyCode::KeyA),
        "d" => Ok(KeyCode::KeyD),
        "up" | "arrowup" => Ok(KeyCode::ArrowUp),
        "down" | "arrowdown" => Ok(KeyCode::ArrowDown),
        "left" | "arrowleft" => Ok(KeyCode::ArrowLeft),
        "right" | "arrowright" => Ok(KeyCode::ArrowRight),
        "space" | "jump" => Ok(KeyCode::Space),
        other => Err(format!("unsupported --key {other}")),
    }
}

fn slot_store(cli: &PlayerCli, root: &std::path::Path) -> Result<Option<slots::SlotStore>, String> {
    if cli.save_slot.is_none() && cli.load_slot.is_none() {
        return Ok(None);
    }
    slots::SlotStore::new(root.to_owned(), 16, 16 * 1024 * 1024).map(Some)
}

fn save_state(
    runtime: &StandaloneRuntime,
    path: Option<&std::path::Path>,
    name: Option<&str>,
    slots: Option<&slots::SlotStore>,
) -> Result<(), String> {
    if let Some(path) = path {
        runtime.save(path).map_err(|e| e.to_string())?;
    }
    if let Some(name) = name {
        let store = slots.ok_or("save-slot store unavailable")?;
        let bytes = runtime.save_bytes().map_err(|e| e.to_string())?;
        store.write(name, &bytes)?;
    }
    Ok(())
}

fn run_headless_or_capture(
    cli: &PlayerCli,
    mut runtime: StandaloneRuntime,
    slots: Option<&slots::SlotStore>,
) -> Result<(), String> {
    let viewport = [cli.width.max(1) as f32, cli.height.max(1) as f32];
    let replay = cli
        .replay
        .as_ref()
        .map(|tape| tape.run(&mut runtime))
        .transpose()?;
    for &key in &cli.press_keys {
        runtime.set_key(key, true)?;
    }
    let half = cli.ticks / 2;
    for step in 0..cli.ticks {
        if Some(step) == cli.ui_click.map(|_| half)
            && let Some(pos) = cli.ui_click
        {
            runtime.click_ui_at(pos, viewport)?;
        }
        runtime.advance(FIXED_DT, Vec2::from_array(viewport), None)?;
    }
    if cli.ticks == 0
        && let Some(pos) = cli.ui_click
    {
        runtime.click_ui_at(pos, viewport)?;
        runtime.advance(FIXED_DT, Vec2::from_array(viewport), None)?;
    }
    let mut capture_blake3 = None;
    if let Some(out_path) = &cli.capture {
        let png = capture_offscreen_png(&mut runtime, cli.width, cli.height)?;
        capture_blake3 = Some(blake3::hash(&png).to_hex().to_string());
        if let Some(parent) = out_path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        voxy_assets::save_atomic_file(out_path, &png, 64 * 1024 * 1024)
            .map_err(|e| e.to_string())?;
    }
    save_state(
        &runtime,
        cli.save.as_deref(),
        cli.save_slot.as_deref(),
        slots,
    )?;
    let doc = runtime.capture_scene().map_err(|e| e.to_string())?;
    let graph = &runtime.project.loaded.graph;
    let mut completed_routes = 0;
    if let Some(physics) = &runtime.physics {
        for (owner, _) in graph.active_components::<voxy_gameplay::NpcRoute>() {
            if physics
                .npc_route_completed(graph, owner)
                .map_err(|e| e.to_string())?
            {
                completed_routes += 1;
            }
        }
    }
    let summary = json!({
        "name": runtime.project.descriptor.name,
        "scene": runtime.project.active_scene_path,
        "ticks": runtime.ticks,
        "sceneTransitions": runtime.scene_transitions,
        "objects": doc.objects.len(),
        "completedNpcRoutes": completed_routes,
        "triggerEvents": runtime.trigger_events.len(),
        "audioRms": runtime.audio_rms,
        "captureBlake3": capture_blake3,
        "replay": replay,
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&summary).map_err(|e| e.to_string())?
    );
    Ok(())
}

fn touch_average(points: &BTreeMap<u64, [f32; 2]>) -> [f32; 2] {
    if points.is_empty() {
        return [0.0; 2];
    }
    let mut sum = [0.0_f32; 2];
    for point in points.values() {
        sum[0] += point[0];
        sum[1] += point[1];
    }
    let count = points.len() as f32;
    [sum[0] / count, sum[1] / count]
}

fn touch_distance(points: &BTreeMap<u64, [f32; 2]>) -> f32 {
    let mut values = points.values();
    let Some(first) = values.next() else {
        return 0.0;
    };
    let Some(second) = values.next() else {
        return 0.0;
    };
    let dx = second[0] - first[0];
    let dy = second[1] - first[1];
    (dx * dx + dy * dy).sqrt()
}

fn audio_fade_duration(sample_rate: u32, capacity: usize) -> std::time::Duration {
    let frames = u32::try_from(capacity).unwrap_or(u32::MAX);
    let millis = (u64::from(frames) * 1_000 / u64::from(sample_rate.max(1))) + 100;
    std::time::Duration::from_millis(millis)
}

struct RetiredAudio {
    worker: OutputDeviceWorker,
    connection: Option<OutputConnection>,
    until: Instant,
}

struct WindowedPlayer {
    runtime: StandaloneRuntime,
    load_path: Option<PathBuf>,
    load_slot: Option<(slots::SlotStore, String)>,
    quick_slots: Option<slots::SlotStore>,
    quick_slot_name: String,
    width: u32,
    height: u32,
    fullscreen: bool,
    window: Option<Arc<Window>>,
    surface: Option<SceneSurface>,
    graphics: Option<StandaloneGraphics>,
    audio_worker: Option<OutputDeviceWorker>,
    audio_conn: Option<OutputConnection>,
    audio_reconnect_at: Option<Instant>,
    audio_focused: bool,
    audio_watchdog: voxy_audio_device::CallbackWatchdog,
    retired_audio: Vec<RetiredAudio>,
    ui_pointer_down: bool,
    touch_scroll: Option<[f32; 2]>,
    touch_points: BTreeMap<u64, [f32; 2]>,
    touch_pan_last: Option<[f32; 2]>,
    touch_pinch_last: Option<f32>,
    gamepad: Option<voxy_gamepad::GamepadAdapter>,
    accessibility: Option<accessibility::AccessibilityBridge>,
    rebind: Option<RebindPanel>,
    cursor: Option<[f32; 2]>,
    modifiers: winit::keyboard::ModifiersState,
    text_clipboard: String,
    system_clipboard: Option<arboard::Clipboard>,
    right_drag: bool,
    paused: bool,
    screenshot_pending: bool,
    notice: Option<(window_chrome::Notice, Instant)>,
    ui_pointer_hover: bool,
    stick_nav: Option<voxy_gameplay::FocusDirection>,
    stick_nav_repeat: u32,
    last_frame: Instant,
    fps_window_start: Instant,
    fps_frames: u32,
    fps: u32,
    frames: u64,
    smoke_started: Option<Instant>,
    reload_smoke: bool,
    profile: Option<frame_report::FrameReport>,
    error: Option<String>,
}

impl WindowedPlayer {
    #[expect(
        clippy::too_many_arguments,
        reason = "window bootstrap keeps CLI-owned launch inputs explicit"
    )]
    fn new(
        runtime: StandaloneRuntime,
        load_path: Option<PathBuf>,
        load_slot: Option<(slots::SlotStore, String)>,
        quick_slot_dir: PathBuf,
        quick_slot_name: String,
        width: u32,
        height: u32,
        fullscreen: bool,
        paused: bool,
    ) -> Self {
        let smoke = std::env::var_os("VOXY_SMOKE_TEST").is_some();
        Self {
            runtime,
            load_path,
            load_slot,
            quick_slots: slots::SlotStore::new(quick_slot_dir, 16, 16 * 1024 * 1024).ok(),
            quick_slot_name,
            width: width.clamp(320, 3840),
            height: height.clamp(240, 2160),
            fullscreen,
            paused,
            screenshot_pending: false,
            notice: None,
            window: None,
            surface: None,
            graphics: None,
            audio_worker: None,
            audio_conn: None,
            audio_reconnect_at: Some(Instant::now()),
            audio_focused: true,
            audio_watchdog: voxy_audio_device::CallbackWatchdog::default(),
            retired_audio: Vec::new(),
            ui_pointer_down: false,
            touch_scroll: None,
            touch_points: BTreeMap::new(),
            touch_pan_last: None,
            touch_pinch_last: None,
            gamepad: None,
            accessibility: None,
            rebind: None,
            cursor: None,
            modifiers: winit::keyboard::ModifiersState::empty(),
            text_clipboard: String::new(),
            system_clipboard: None,
            ui_pointer_hover: false,
            right_drag: false,
            stick_nav: None,
            stick_nav_repeat: 0,
            last_frame: Instant::now(),
            fps_window_start: Instant::now(),
            fps_frames: 0,
            fps: 0,
            frames: 0,
            smoke_started: smoke.then(Instant::now),
            reload_smoke: std::env::var_os("VOXY_SMOKE_RELOAD").is_some(),
            profile: None,
            error: None,
        }
    }

    /// Restores the `--load` slot into the already running window. The output
    /// worker is restarted so PCM queued for the previous timeline is dropped
    /// with the old device stream; a later frame reconnects the new worker.
    fn reload_runtime(&mut self) -> Result<(), String> {
        let reloaded = if let Some((store, name)) = &self.load_slot {
            self.runtime.reloaded_slot_bytes(&store.read(name)?)?
        } else if let Some(path) = self.load_path.clone() {
            self.runtime.reloaded_slot(&path)?
        } else {
            return Ok(());
        };
        // Build the replacement graphics before swapping runtime state: if the
        // GPU rebuild fails, the running session keeps its consistent pair.
        let gfx = match (&self.surface, &self.graphics) {
            (Some(surface), Some(_)) => Some(StandaloneGraphics::build(
                surface.device(),
                surface.queue(),
                surface.create_scene_renderer(),
                &reloaded,
            )?),
            _ => None,
        };
        self.runtime = reloaded;
        if let Some(gfx) = gfx {
            self.graphics = Some(gfx);
        }
        let now = Instant::now();
        self.retire_current_audio(now);
        self.audio_reconnect_at = Some(now);
        Ok(())
    }

    fn ui_key(
        &mut self,
        event_loop: &ActiveEventLoop,
        code: KeyCode,
        state: ElementState,
        repeat: bool,
    ) -> bool {
        if self.runtime.ui.text_focus().is_some()
            || !matches!(
                code,
                KeyCode::Tab
                    | KeyCode::Enter
                    | KeyCode::Space
                    | KeyCode::ArrowLeft
                    | KeyCode::ArrowRight
                    | KeyCode::ArrowUp
                    | KeyCode::ArrowDown
            )
        {
            return false;
        }
        let Some(window) = &self.window else {
            return false;
        };
        let size = window.inner_size();
        let viewport = [size.width.max(1) as f32, size.height.max(1) as f32];
        let edge = voxy_player::desktop::KeyEdge {
            code,
            state,
            repeat,
            reverse: self.modifiers.shift_key(),
        };
        match self.runtime.ui_key_at(edge, viewport) {
            Ok((consumed, action)) => {
                if let Some(action) = action
                    && let Err(err) = self.runtime.trigger_ui_action(action)
                {
                    self.error = Some(err);
                    event_loop.exit();
                    return true;
                }
                if consumed {
                    window.request_redraw();
                }
                consumed
            }
            Err(err) => {
                self.error = Some(err);
                event_loop.exit();
                true
            }
        }
    }

    fn touch_scroll(&mut self, event_loop: &ActiveEventLoop, touch: winit::event::Touch) {
        if self.rebind.is_some() {
            return;
        }
        let Some(window) = &self.window else {
            return;
        };
        let size = window.inner_size();
        let viewport = [size.width.max(1) as f32, size.height.max(1) as f32];
        let pos = [touch.location.x as f32, touch.location.y as f32];
        match touch.phase {
            TouchPhase::Started => {
                self.touch_points.insert(touch.id, pos);
                if self.touch_points.len() == 1 {
                    match self.runtime.ui_pointer_press_at(pos, viewport) {
                        Ok(_) => {
                            self.touch_scroll = Some(pos);
                            window.request_redraw();
                        }
                        Err(error) => {
                            self.error = Some(error);
                            event_loop.exit();
                        }
                    }
                } else {
                    self.touch_pan_last = Some(touch_average(&self.touch_points));
                    self.touch_pinch_last = Some(touch_distance(&self.touch_points));
                    self.touch_scroll = None;
                }
            }
            TouchPhase::Moved => {
                self.touch_points.insert(touch.id, pos);
                if self.touch_points.len() >= 2 {
                    let average = touch_average(&self.touch_points);
                    if let Some(last) = self.touch_pan_last {
                        let delta = [average[0] - last[0], average[1] - last[1]];
                        self.touch_pan_last = Some(average);
                        if let Err(error) =
                            self.runtime
                                .scroll_ui_at(average, viewport, [-delta[0], -delta[1]])
                        {
                            self.error = Some(error);
                            event_loop.exit();
                        } else {
                            window.request_redraw();
                        }
                        let distance = touch_distance(&self.touch_points);
                        if let Some(last) = self.touch_pinch_last
                            && last > 1.0
                            && distance > 1.0
                            && (distance / last - 1.0).abs() > 0.01
                        {
                            let ratio = distance / last;
                            if let Err(error) = self.runtime.ui_pinch_at(average, viewport, ratio) {
                                self.error = Some(error);
                                event_loop.exit();
                            }
                        }
                        self.touch_pinch_last = Some(distance);
                    }
                } else if self.touch_scroll.is_some() {
                    match self.runtime.ui_drag_at(pos, viewport) {
                        Ok(true) => window.request_redraw(),
                        Ok(false) => {}
                        Err(error) => {
                            self.error = Some(error);
                            event_loop.exit();
                        }
                    }
                }
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                self.touch_points.remove(&touch.id);
                if self.touch_points.is_empty() {
                    self.touch_pan_last = None;
                    self.touch_pinch_last = None;
                    if self.touch_scroll.take().is_some() {
                        match self.runtime.ui_pointer_release_at(pos, viewport) {
                            Ok((consumed, event)) => {
                                if let Some(event) = event
                                    && let Err(error) = self.runtime.trigger_ui_action(event)
                                {
                                    self.error = Some(error);
                                    event_loop.exit();
                                    return;
                                }
                                if consumed {
                                    window.request_redraw();
                                }
                            }
                            Err(error) => {
                                self.error = Some(error);
                                event_loop.exit();
                            }
                        }
                    }
                } else if self.touch_points.len() >= 2 {
                    self.touch_pan_last = Some(touch_average(&self.touch_points));
                }
            }
        }
    }

    fn ui_mouse_button(&mut self, event_loop: &ActiveEventLoop, state: ElementState) {
        if self.rebind.is_some() {
            return;
        }
        let Some(window) = &self.window else {
            self.ui_pointer_down = false;
            return;
        };
        let Some(pos) = self.cursor else {
            self.ui_pointer_down = false;
            return;
        };
        let size = window.inner_size();
        let viewport = [size.width.max(1) as f32, size.height.max(1) as f32];
        if state == ElementState::Pressed {
            let shift = self.modifiers.shift_key();
            match self
                .runtime
                .ui_pointer_press_with_shift_at(pos, viewport, shift)
            {
                Ok(_) => {
                    self.ui_pointer_down = true;
                    window.request_redraw();
                }
                Err(error) => {
                    self.error = Some(error);
                    event_loop.exit();
                }
            }
            return;
        }
        self.ui_pointer_down = false;
        match self.runtime.ui_pointer_release_at(pos, viewport) {
            Ok((consumed, event)) => {
                if let Some(event) = event
                    && let Err(error) = self.runtime.trigger_ui_action(event)
                {
                    self.error = Some(error);
                    event_loop.exit();
                    return;
                }
                if consumed {
                    window.request_redraw();
                }
            }
            Err(error) => {
                self.error = Some(error);
                event_loop.exit();
            }
        }
    }

    fn scroll_ui(&mut self, event_loop: &ActiveEventLoop, delta: MouseScrollDelta) -> bool {
        if self.rebind.is_some() {
            return false;
        }
        let Some(window) = &self.window else {
            return false;
        };
        let Some(pos) = self.cursor else {
            return false;
        };
        let size = window.inner_size();
        let viewport = [size.width.max(1) as f32, size.height.max(1) as f32];
        let [delta_x, delta_y] = match delta {
            MouseScrollDelta::LineDelta(x, y) => [x * 40.0, y * 40.0],
            MouseScrollDelta::PixelDelta(position) => [position.x as f32, position.y as f32],
        };
        match self
            .runtime
            .scroll_ui_at(pos, viewport, [-delta_x, -delta_y])
        {
            Ok(true) => {
                window.request_redraw();
                true
            }
            Ok(false) => false,
            Err(error) => {
                self.error = Some(error);
                event_loop.exit();
                false
            }
        }
    }

    fn poll_gamepad(&mut self) {
        if let Some(gamepad) = &mut self.gamepad
            && let Err(error) = gamepad.poll(&mut self.runtime.input)
        {
            eprintln!("voxy_player: gamepad input failed: {error}");
            self.gamepad = None;
        }
        if self
            .runtime
            .input
            .state("jump")
            .is_some_and(|state| state.pressed)
        {
            if let Some(gamepad) = &mut self.gamepad {
                let _ = gamepad.rumble(0.25, 80);
            }
            self.runtime.camera_shake.add(0.25);
        }
    }

    fn poll_window_input(&mut self) -> Result<(), String> {
        self.poll_audio();
        if self.profile.is_none() {
            if self.rebind.is_none() && !self.paused {
                self.poll_gamepad();
                self.poll_game_ui_navigation()?;
            }
            self.publish_accessibility()?;
        }
        Ok(())
    }

    fn redraw(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        let frame_start = Instant::now();
        self.expire_notice(frame_start);
        self.poll_window_input()?;
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_frame).as_secs_f64().min(0.1);
        self.last_frame = now;
        let Some(window) = self.window.clone() else {
            return Ok(());
        };
        let size = window.inner_size();
        if size.width == 0 || size.height == 0 {
            event_loop.set_control_flow(window_chrome::presentation_flow(
                RenderOutcome::Suspended,
                now,
            ));
            return Ok(());
        }
        let step = match &mut self.profile {
            Some(profile) => profile.before_frame(&mut self.runtime, [size.width, size.height])?,
            None => true,
        };
        let step_dt = if self.smoke_started.is_some() || self.profile.is_some() {
            FIXED_DT
        } else {
            elapsed
        };
        if step && !self.paused {
            self.runtime.advance(
                step_dt,
                Vec2::new(size.width as f32, size.height as f32),
                self.audio_conn.as_ref().filter(|_| self.audio_focused),
            )?;
        }
        // End-to-end smoke for the F9 path: restore the --load slot once, after
        // the window, GPU resources and audio worker are already running.
        if self.reload_smoke
            && self.frames == 5
            && (self.load_path.is_some() || self.load_slot.is_some())
        {
            self.reload_runtime()?;
        }
        let (Some(surface), Some(gfx)) = (&mut self.surface, &mut self.graphics) else {
            return Ok(());
        };
        if surface.configured_size() != (size.width, size.height) {
            surface
                .resize(size.width, size.height)
                .map_err(|e| e.to_string())?;
        }
        if let Some(profile) = &self.profile {
            profile.request_final_image(surface)?;
        }
        let notice = self.notice.map(|(notice, _)| notice).filter(|_| {
            self.rebind.is_none() && !self.screenshot_pending && self.profile.is_none()
        });
        gfx.set_notice(notice, surface, &self.runtime, [size.width, size.height]);
        let (outcome, updated, prepared) = gfx.present(
            surface,
            &mut self.runtime,
            [size.width, size.height],
            self.profile
                .as_ref()
                .and_then(frame_report::FrameReport::frame_timestamps),
        )?;
        if let Some(profile) = &mut self.profile
            && profile.present(
                &self.runtime,
                outcome,
                frame_start,
                updated,
                prepared,
                surface.surface_acquire_duration().unwrap_or_default(),
            )?
        {
            event_loop.exit();
        }
        if outcome == RenderOutcome::Presented {
            self.frames = self.frames.saturating_add(1);
            self.fps_frames = self.fps_frames.saturating_add(1);
            self.update_fps_title();
            if self.screenshot_pending {
                self.finish_screenshot();
            }
            if self.smoke_started.is_some() && self.frames >= 15 {
                event_loop.exit();
            }
        }
        let flow = window_chrome::presentation_flow(outcome, Instant::now());
        event_loop.set_control_flow(flow);
        if flow == ControlFlow::Poll && !event_loop.exiting() {
            window.request_redraw();
        }
        Ok(())
    }
}

impl ApplicationHandler for WindowedPlayer {
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let ControlFlow::WaitUntil(deadline) = event_loop.control_flow()
            && Instant::now() >= deadline
            && let Some(window) = &self.window
        {
            event_loop.set_control_flow(ControlFlow::Poll);
            window.request_redraw();
        }
        if let Some(profile) = &self.profile
            && profile.stalled()
        {
            self.error = Some(profile.stall_reason());
            event_loop.exit();
        }
        if self
            .smoke_started
            .is_some_and(|start| start.elapsed().as_secs() >= 30)
            && self.frames < 15
            && self.error.is_none()
        {
            self.error = Some(format!(
                "window smoke timed out after presenting {} of 15 frames",
                self.frames
            ));
            event_loop.exit();
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        self.poll_audio();
        if self.profile.is_none() {
            self.gamepad = match voxy_gamepad::GamepadAdapter::new() {
                Ok(adapter) => Some(adapter),
                Err(error) => {
                    eprintln!("voxy_player: no gamepad backend: {error}");
                    None
                }
            };
        }
        let attrs = Window::default_attributes()
            .with_visible(false)
            .with_title(window_chrome::player_window_title(
                &self.runtime.project.descriptor.name,
                self.paused,
                None,
            ))
            .with_inner_size(winit::dpi::PhysicalSize::new(self.width, self.height));
        let attrs = if self.fullscreen {
            attrs.with_fullscreen(Some(winit::window::Fullscreen::Borderless(None)))
        } else if self.profile.is_some() {
            let size = winit::dpi::PhysicalSize::new(self.width, self.height);
            attrs
                .with_window_level(
                    if std::env::var_os("VOXY_GAME_SMOKE_KEEP_VISIBLE").is_some() {
                        winit::window::WindowLevel::AlwaysOnTop
                    } else {
                        winit::window::WindowLevel::Normal
                    },
                )
                .with_min_inner_size(size)
                .with_max_inner_size(size)
                .with_resizable(false)
        } else {
            attrs
        };
        let init = (|| -> Result<(), String> {
            let window = Arc::new(event_loop.create_window(attrs).map_err(|e| e.to_string())?);
            voxy_player::desktop::placement::place_hidden(&window)?;
            self.accessibility = Some(accessibility::AccessibilityBridge::new(
                event_loop,
                window.as_ref(),
            ));
            let sz = window.inner_size();
            let target = Arc::clone(&window);
            let (width, height) = (sz.width.max(1), sz.height.max(1));
            let mut surface = if self.profile.as_ref().is_some_and(|p| p.gpu_timing) {
                pollster::block_on(SceneSurface::new_with_timestamps(target, width, height))
            } else {
                pollster::block_on(SceneSurface::new(target, width, height))
            }
            .map_err(|e| e.to_string())?;
            if let Some(profile) = &mut self.profile {
                profile.configure(&mut surface)?;
            }
            if let Err(error) = surface.enable_msaa4() {
                eprintln!("voxy_player: four-sample antialiasing unavailable: {error}");
            }
            let gfx = StandaloneGraphics::build(
                surface.device(),
                surface.queue(),
                surface.create_scene_renderer(),
                &self.runtime,
            )?;
            #[cfg(target_os = "macos")]
            if self.profile.is_some()
                && std::env::var_os("VOXY_UNATTENDED_WINDOW").as_deref()
                    == Some(std::ffi::OsStr::new("1"))
            {
                window
                    .set_cursor_hittest(false)
                    .map_err(|e| e.to_string())?;
            }
            voxy_player::desktop::placement::show(&window)?;
            window.request_redraw();
            self.window = Some(window);
            self.surface = Some(surface);
            self.graphics = Some(gfx);
            self.last_frame = Instant::now();
            Ok(())
        })();
        if let Err(err) = init {
            self.error = Some(err);
            event_loop.exit();
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "winit event fan-out is kept in one exhaustive match"
    )]
    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if let Some(window) = &self.window
            && let Err(error) = voxy_player::desktop::placement::on_event(window, &event)
        {
            self.error = Some(error);
            event_loop.exit();
            return;
        }
        if event_loop.exiting() || self.error.is_some() {
            return;
        }
        // Restoring a hidden or minimized window can interrupt the retry delay.
        if matches!(
            event,
            WindowEvent::Occluded(false) | WindowEvent::Resized(_)
        ) && matches!(event_loop.control_flow(), ControlFlow::WaitUntil(_))
            && let Some(window) = &self.window
        {
            event_loop.set_control_flow(ControlFlow::Poll);
            window.request_redraw();
        }
        // Live focus, IME, pointer and keyboard events must not change the replay.
        if self.profile.is_some()
            && !matches!(
                event,
                WindowEvent::CloseRequested | WindowEvent::RedrawRequested
            )
        {
            return;
        }
        if let Some(window) = &self.window
            && let Some(accessibility) = &mut self.accessibility
        {
            accessibility.process_event(window, &event);
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(_) if self.rebind.is_some() => self.refresh_rebind_overlay(),
            WindowEvent::MouseWheel { .. }
            | WindowEvent::MouseInput { .. }
            | WindowEvent::Touch(_)
            | WindowEvent::CursorMoved { .. }
            | WindowEvent::Ime(_)
                if self.rebind.is_some() => {}
            WindowEvent::CursorLeft { .. } => {
                self.cursor = None;
                self.right_drag = false;
                self.runtime.ui.pointer_move(None);
                if self.ui_pointer_down {
                    self.runtime.ui.cancel();
                    self.ui_pointer_down = false;
                }
                if let Some(window) = &self.window {
                    window.set_cursor(winit::window::CursorIcon::Default);
                }
                self.ui_pointer_hover = false;
            }
            WindowEvent::CursorMoved { position, .. } => {
                let next = [position.x as f32, position.y as f32];
                if self.right_drag
                    && let Some(last) = self.cursor
                {
                    self.runtime
                        .orbit_camera((next[0] - last[0]) * 0.005, (last[1] - next[1]) * 0.005);
                }
                self.cursor = Some(next);
                if !self.ui_pointer_down {
                    self.runtime.ui.pointer_move(Some(next));
                }
                self.update_ui_cursor(next);
                if self.ui_pointer_down
                    && let (Some(pos), Some(window)) = (self.cursor, &self.window)
                    && self.rebind.is_none()
                {
                    let size = window.inner_size();
                    let viewport = [size.width.max(1) as f32, size.height.max(1) as f32];
                    match self.runtime.ui_drag_at(pos, viewport) {
                        Ok(true) => window.request_redraw(),
                        Ok(false) => {}
                        Err(error) => {
                            self.error = Some(error);
                            event_loop.exit();
                        }
                    }
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Right,
                ..
            } => {
                self.right_drag = state == ElementState::Pressed;
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                if state == ElementState::Pressed {
                    self.log_cursor_pick();
                }
                self.ui_mouse_button(event_loop, state);
            }
            WindowEvent::Touch(touch) => {
                self.touch_scroll(event_loop, touch);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if !self.scroll_ui(event_loop, delta) {
                    let zoom = match delta {
                        MouseScrollDelta::LineDelta(_, y) => 1.0 - y * 0.1,
                        MouseScrollDelta::PixelDelta(position) => 1.0 - (position.y as f32) * 0.002,
                    };
                    self.runtime.zoom_camera(zoom.clamp(0.5, 2.0));
                }
            }
            WindowEvent::Focused(focused) => {
                self.runtime.set_focused(focused);
                self.set_audio_focus(focused);
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    if code == KeyCode::F12 && event.state == ElementState::Pressed && !event.repeat
                    {
                        self.request_screenshot();
                        return;
                    }
                    if code == KeyCode::F11 && event.state == ElementState::Pressed {
                        if !event.repeat {
                            self.toggle_fullscreen();
                        }
                        return;
                    }
                    if self.modal_key(code, event.state, event.repeat) {
                        return;
                    }
                    if code == KeyCode::KeyP
                        && event.state == ElementState::Pressed
                        && self.runtime.ui.text_focus().is_none()
                        && !event.repeat
                    {
                        self.paused = !self.paused;
                        self.apply_audio_controls();
                        self.refresh_title(None);
                        return;
                    }
                    if code == KeyCode::Escape && event.state == ElementState::Pressed {
                        event_loop.exit();
                        return;
                    }
                    if code == KeyCode::F9 && event.state == ElementState::Pressed {
                        if !event.repeat && self.runtime.ui.text_focus().is_none() {
                            self.reload_from_launch();
                        }
                        return;
                    }
                    if !event.repeat && self.handle_quick_slot_key(code, event.state) {
                        return;
                    }
                    if self.text_input_key(code, event.state, event.text.as_deref()) {
                        return;
                    }
                    if self.handle_page_scroll(code, event.state, event.repeat) {
                        return;
                    }
                    if self.ui_key(event_loop, code, event.state, event.repeat)
                        || event.state == ElementState::Released
                    {
                        return;
                    }
                    if !event.repeat {
                        let _ = self.runtime.set_key(code, true);
                    }
                }
            }
            WindowEvent::Ime(Ime::Commit(text)) => {
                if self.runtime.ui.text_focus().is_some()
                    && let Err(error) = self.runtime.ui.insert_text(&text)
                {
                    eprintln!("voxy_player: IME text rejected: {error}");
                }
            }
            WindowEvent::RedrawRequested => {
                if let ControlFlow::WaitUntil(deadline) = event_loop.control_flow()
                    && Instant::now() < deadline
                {
                    return;
                }
                if let Err(err) = self.redraw(event_loop) {
                    self.error = Some(err);
                    event_loop.exit();
                }
            }
            _ => {}
        }
    }
}

#[cfg(windows)]
fn main() {
    let worker = std::thread::Builder::new()
        .name("voxy-player-main".into())
        .stack_size(voxy_native_player::runtime::SCENE_STACK_BYTES)
        .spawn(run_main)
        .expect("spawn voxy_player main worker");
    worker.join().expect("voxy_player main worker panicked");
}

#[cfg(not(windows))]
fn main() {
    run_main();
}

fn run_main() {
    let cli = match parse_cli(std::env::args().skip(1)) {
        Ok(cli) => cli,
        Err(msg) => {
            if msg.starts_with("Usage:") {
                println!("{msg}");
                return;
            }
            eprintln!("voxy_player: {msg}");
            std::process::exit(2);
        }
    };
    let run = (|| -> Result<(), String> {
        let registry = build_player_registry()?;
        let project = LoadedPlayerProject::open(&cli.target, &registry)?;
        let slot_root = cli.slot_root(&project)?;
        let slots = slot_store(&cli, &slot_root)?;
        let mut runtime = if let Some(path) = &cli.load {
            StandaloneRuntime::load(path, project, registry).map_err(|e| e.to_string())?
        } else if let Some(name) = &cli.load_slot {
            let store = slots.as_ref().ok_or("save-slot store unavailable")?;
            let bytes = store.read(name)?;
            StandaloneRuntime::load_bytes(&bytes, project, registry).map_err(|e| e.to_string())?
        } else {
            StandaloneRuntime::start(registry, project, cli.needs_checkpoint())?
        };
        runtime.target.clone_from(&cli.target);
        if cli.headless || cli.capture.is_some() {
            return run_headless_or_capture(&cli, runtime, slots.as_ref());
        }
        runtime.prepare_ahead();
        if cli.profile.offscreen {
            let report = cli
                .profile
                .begin([cli.width, cli.height], runtime.ticks, cli.replay)
                .ok_or("missing offscreen report path")?;
            report.run_offscreen(&mut runtime)?;
            return save_state(
                &runtime,
                cli.save.as_deref(),
                cli.save_slot.as_deref(),
                slots.as_ref(),
            );
        }
        let event_loop = voxy_player::desktop::event_loop()?;
        event_loop.set_control_flow(ControlFlow::Poll);
        let load_slot = cli
            .load_slot
            .as_ref()
            .map(|name| (slots.as_ref().expect("slot store").clone(), name.clone()));
        let mut app = WindowedPlayer::new(
            runtime,
            cli.load.clone(),
            load_slot,
            slot_root,
            cli.quick_slot.clone().unwrap_or_else(|| "quick".into()),
            cli.width,
            cli.height,
            cli.fullscreen,
            cli.paused,
        );
        app.profile = cli
            .profile
            .begin([cli.width, cli.height], app.runtime.ticks, cli.replay);
        if app.profile.is_some() {
            app.smoke_started = None;
            app.reload_smoke = false;
            // Fixed-tick replays mix at the game rate. A physical output
            // callback runs on a different clock and is qualified separately.
            app.audio_reconnect_at = None;
        }
        event_loop.run_app(&mut app).map_err(|e| e.to_string())?;
        if let Some(err) = app.error {
            return Err(err);
        }
        if let Some(report) = app.profile {
            report.finish(
                app.surface.as_mut().ok_or("missing profile surface")?,
                &app.runtime,
            )?;
        }
        save_state(
            &app.runtime,
            cli.save.as_deref(),
            cli.save_slot.as_deref(),
            slots.as_ref(),
        )
    })();
    if let Err(err) = run {
        eprintln!("voxy_player error: {err}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_surface_retries_are_paced_without_throttling_presented_frames() {
        use window_chrome::presentation_flow;
        let now = Instant::now();
        for outcome in [RenderOutcome::SkippedOccluded, RenderOutcome::Suspended] {
            let ControlFlow::WaitUntil(deadline) = presentation_flow(outcome, now) else {
                panic!("hidden surfaces must yield");
            };
            assert_eq!((deadline - now).as_millis(), 50);
        }
        for outcome in [
            RenderOutcome::SkippedTimeout,
            RenderOutcome::SkippedValidation,
        ] {
            assert!(
                matches!(presentation_flow(outcome, now), ControlFlow::WaitUntil(d) if d > now)
            );
        }
        for outcome in [RenderOutcome::Presented, RenderOutcome::Reconfigured] {
            assert_eq!(presentation_flow(outcome, now), ControlFlow::Poll);
        }
    }

    #[test]
    fn cli_parses_paused_flag() {
        let cli = parse_cli(["project.voxy", "--paused"].into_iter().map(String::from)).unwrap();
        assert!(cli.paused);
    }

    #[test]
    fn editor_launch_uses_installed_slot_convention_only_for_archives() {
        let cli = parse_cli(["game.vpak", "--user-saves"].into_iter().map(String::from)).unwrap();
        assert!(cli.bundled);
        assert_eq!(cli.target, PathBuf::from("game.vpak"));
        assert!(parse_cli(["--user-saves", "game.voxy"].into_iter().map(String::from)).is_err());
        assert!(
            parse_cli(
                ["game.vpak", "--slot-dir", "other", "--user-saves"]
                    .into_iter()
                    .map(String::from)
            )
            .is_err()
        );
    }

    #[test]
    fn regular_window_enables_quicksave_without_a_save_flag() {
        let target =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-3d-action");
        let cli = parse_cli([target.to_string_lossy().into_owned()].into_iter()).unwrap();
        let registry = build_player_registry().unwrap();
        let project = LoadedPlayerProject::open(&cli.target, &registry).unwrap();
        assert_eq!(cli.slot_root(&project).unwrap(), PathBuf::from("saves"));
        let mut runtime =
            StandaloneRuntime::start(registry, project, cli.needs_checkpoint()).unwrap();
        assert!(runtime.ui_fonts.contains_key("interface"));
        runtime.target = target;
        runtime
            .advance(FIXED_DT, Vec2::new(960., 540.), None)
            .unwrap();
        let bytes = runtime.save_bytes().unwrap();
        let restored = runtime.reloaded_slot_bytes(&bytes).unwrap();
        assert_eq!(restored.ticks, 1);
        assert!(restored.ui_fonts.contains_key("interface"));
        assert_eq!(bytes, restored.save_bytes().unwrap());
    }

    #[test]
    fn physical_cli_keys_stay_distinct_for_rebinding() {
        for (name, expected) in [
            ("A", KeyCode::KeyA),
            ("D", KeyCode::KeyD),
            ("W", KeyCode::KeyW),
            ("S", KeyCode::KeyS),
            ("Left", KeyCode::ArrowLeft),
            ("Right", KeyCode::ArrowRight),
            ("ArrowUp", KeyCode::ArrowUp),
            ("ArrowDown", KeyCode::ArrowDown),
        ] {
            assert_eq!(parse_named_key(name), Ok(expected));
        }
    }

    #[test]
    fn cli_parses_quick_slot_name() {
        let cli = parse_cli(
            ["project.voxy", "--quick-slot", "instant"]
                .into_iter()
                .map(String::from),
        )
        .unwrap();
        assert_eq!(cli.quick_slot.as_deref(), Some("instant"));
        assert!(
            parse_cli(
                ["project.voxy", "--quick-slot", ""]
                    .into_iter()
                    .map(String::from)
            )
            .is_err()
        );
    }

    #[test]
    fn slot_names_are_rejected_before_opening_a_game() {
        for flag in ["--quick-slot", "--save-slot", "--load-slot"] {
            for name in [
                "a b",
                "../path",
                "AUX",
                "Com9",
                "lpt1",
                "nUl",
                "prn",
                "con",
                &"x".repeat(65),
            ] {
                let error = parse_cli(["project.voxy", flag, name].into_iter().map(String::from))
                    .unwrap_err();
                assert!(error.contains(flag), "{error}");
            }
        }
    }

    #[test]
    fn usage_documents_quick_slots() {
        assert!(usage_text().contains("F5/F6"));
    }

    #[test]
    fn window_title_marks_paused_state() {
        assert_eq!(
            window_chrome::player_window_title("game", false, None),
            "Voxy Player - game"
        );
        assert_eq!(
            window_chrome::player_window_title("game", true, None),
            "Voxy Player - game [paused]"
        );
        assert_eq!(
            window_chrome::player_window_title("game", false, Some(60)),
            "Voxy Player - game 60 fps"
        );
    }

    #[test]
    fn cli_parses_fullscreen_flag() {
        let cli = parse_cli(
            ["project.voxy", "--fullscreen"]
                .into_iter()
                .map(String::from),
        )
        .unwrap();
        assert!(cli.fullscreen);
    }

    #[test]
    fn cli_parses_headless_flags_and_keys() {
        let cli = parse_cli(
            [
                "examples/follow-camera-project",
                "--headless",
                "--ticks",
                "12",
                "--key",
                "W",
                "--click",
                "40",
                "30",
            ]
            .into_iter()
            .map(String::from),
        )
        .unwrap();
        assert!(cli.headless);
        assert_eq!(cli.ticks, 12);
        assert_eq!(cli.press_keys, vec![KeyCode::KeyW]);
        assert_eq!(cli.ui_click, Some([40.0, 30.0]));
    }

    #[test]
    fn cli_parses_named_slot_options_and_rejects_conflicts() {
        let cli = parse_cli(
            [
                "examples/follow-camera-project",
                "--headless",
                "--save-slot",
                "run-1",
                "--slot-dir",
                "/tmp/voxy-slots",
            ]
            .into_iter()
            .map(String::from),
        )
        .unwrap();
        assert_eq!(cli.save_slot.as_deref(), Some("run-1"));
        assert_eq!(
            cli.slot_dir.as_deref(),
            Some(std::path::Path::new("/tmp/voxy-slots"))
        );
        let conflict = parse_cli(
            [
                "examples/follow-camera-project",
                "--save",
                "slot.save",
                "--save-slot",
                "run-1",
            ]
            .into_iter()
            .map(String::from),
        );
        assert!(conflict.is_err());
    }

    #[test]
    fn named_slot_round_trip_restores_the_complete_runtime() {
        let target =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-3d-action");
        let registry = build_player_registry().unwrap();
        let project = LoadedPlayerProject::open(&target, &registry).unwrap();
        let mut runtime = StandaloneRuntime::start(registry, project, true).unwrap();
        runtime.target = target.clone();
        runtime.key_map.insert(
            KeyCode::KeyQ as u32,
            voxy_input::Control {
                device: 0,
                code: 999,
            },
        );
        let viewport = Vec2::new(960.0, 540.0);
        for _ in 0..4 {
            runtime.advance(FIXED_DT, viewport, None).unwrap();
        }
        let saved_ticks = runtime.ticks;
        let bytes = runtime.save_bytes().unwrap();
        let root = std::env::temp_dir().join(format!("voxy-slot-e2e-{}", std::process::id()));
        let store = slots::SlotStore::new(root.clone(), 2, 16 * 1024 * 1024).unwrap();
        store.write("run-2", &bytes).unwrap();
        let read = store.read("run-2").unwrap();
        let restored = runtime.reloaded_slot_bytes(&read).unwrap();
        assert_eq!(restored.ticks, saved_ticks);
        assert_eq!(restored.target, target);
        assert_eq!(
            restored
                .key_map
                .bindings()
                .get(&(KeyCode::KeyQ as u32))
                .map(|control| control.code),
            Some(999)
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn headless_reload_restores_an_earlier_slot_without_recreating_the_process() {
        let target =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-3d-action");
        let registry = build_player_registry().unwrap();
        let project = LoadedPlayerProject::open(&target, &registry).unwrap();
        let mut runtime = StandaloneRuntime::start(registry, project, true).unwrap();
        runtime.target = target.clone();
        let viewport = Vec2::new(960.0, 540.0);
        for _ in 0..10 {
            runtime.advance(FIXED_DT, viewport, None).unwrap();
        }
        let slot = std::env::temp_dir().join(format!("voxy-reload-{}.save", std::process::id()));
        runtime.save(&slot).unwrap();
        let saved_ticks = runtime.ticks;
        let saved_objects = runtime.capture_scene().unwrap().objects.len();
        for _ in 0..5 {
            runtime.advance(FIXED_DT, viewport, None).unwrap();
        }
        assert!(runtime.ticks > saved_ticks);
        runtime = runtime.reloaded_slot(&slot).unwrap();
        assert_eq!(runtime.ticks, saved_ticks);
        assert_eq!(runtime.target, target);
        assert_eq!(
            runtime.capture_scene().unwrap().objects.len(),
            saved_objects
        );
        let _ = std::fs::remove_file(&slot);
    }

    #[test]
    fn transition_keeps_the_launch_target_and_held_controls_for_reload() {
        let target =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-3d-action");
        let registry = build_player_registry().unwrap();
        let project = LoadedPlayerProject::open(&target, &registry).unwrap();
        let mut runtime = StandaloneRuntime::start(registry, project, true).unwrap();
        runtime.target = target.clone();
        let viewport = Vec2::new(960.0, 540.0);
        runtime.set_key(KeyCode::KeyW, true).unwrap();
        for _ in 0..5 {
            runtime.advance(FIXED_DT, viewport, None).unwrap();
        }
        assert!(runtime.click_ui_at([60.0, 30.0], [960.0, 540.0]).unwrap());
        runtime.advance(FIXED_DT, viewport, None).unwrap();
        assert_eq!(runtime.scene_transitions, 1);
        assert_eq!(runtime.project.active_scene_path, "victory.scene.json");
        assert_eq!(
            runtime.target, target,
            "a scene transition must keep the launch target for F9"
        );
        assert_eq!(
            runtime.input.state("move_z").map(|state| state.value),
            Some(-1.0),
            "a scene transition must keep held controls"
        );
        let slot =
            std::env::temp_dir().join(format!("voxy-transition-{}.save", std::process::id()));
        runtime.save(&slot).unwrap();
        let restored = runtime.reloaded_slot(&slot).unwrap();
        assert_eq!(restored.project.active_scene_path, "victory.scene.json");
        assert_eq!(restored.target, target);
        let _ = std::fs::remove_file(&slot);
    }

    #[test]
    fn missing_bundled_package_reports_a_launch_error_not_help() {
        let error = parse_cli(std::iter::empty()).unwrap_err();
        assert!(!error.starts_with("Usage:"), "{error}");
        assert!(error.contains("no game package"), "{error}");
        assert!(
            error.contains("Usage: voxy_player"),
            "the usage must still be shown: {error}"
        );
    }

    #[test]
    fn bundled_package_discovery_prefers_sibling_and_falls_back_to_bundle_resources() {
        let root = std::env::temp_dir().join(format!(
            "voxy-bundle-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let macos = root.join("Contents/MacOS");
        let resources = root.join("Contents/Resources");
        std::fs::create_dir_all(&macos).unwrap();
        std::fs::create_dir_all(&resources).unwrap();
        assert!(find_bundled_package(&macos).is_none());
        std::fs::write(resources.join("game.vpak"), b"package").unwrap();
        let bundled = find_bundled_package(&macos).expect("bundle resource package");
        assert_eq!(
            bundled.canonicalize().unwrap(),
            resources.join("game.vpak").canonicalize().unwrap()
        );
        std::fs::write(macos.join("game.vpak"), b"package").unwrap();
        assert_eq!(find_bundled_package(&macos), Some(macos.join("game.vpak")));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn two_touch_average_tracks_the_gesture_center() {
        let mut points = BTreeMap::new();
        points.insert(1, [10.0, 20.0]);
        assert_eq!(touch_average(&points), [10.0, 20.0]);
        points.insert(2, [30.0, 60.0]);
        assert_eq!(touch_average(&points), [20.0, 40.0]);
        assert!((touch_distance(&points) - 44.721_36).abs() < 1e-3);
        points.clear();
        assert_eq!(touch_average(&points), [0.0, 0.0]);
        assert_eq!(touch_distance(&points), 0.0);
    }

    #[test]
    fn audio_fade_deadline_covers_the_queue_and_keeps_a_margin() {
        assert_eq!(
            audio_fade_duration(48_000, 0),
            std::time::Duration::from_millis(100)
        );
        assert_eq!(
            audio_fade_duration(48_000, 48_000),
            std::time::Duration::from_millis(1_100)
        );
        assert!(audio_fade_duration(48_000, 16_384) > std::time::Duration::from_millis(340));
    }
}
