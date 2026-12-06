//! Standalone editor-free executable player (`voxy_player`).
//!
//! Launches a `.voxy` project directory/descriptor or a zero-extract `.voxypkg` / `.vpak`
//! archive with zero dependency on `voxy_editor`.

#[path = "voxy_player/loader.rs"]
mod loader;
#[path = "voxy_player/render.rs"]
mod render;
#[path = "voxy_player/runtime.rs"]
mod runtime;

use glam::Vec2;
use loader::{LoadedPlayerProject, build_player_registry};
use render::{StandaloneGraphics, capture_offscreen_png};
use runtime::{AUDIO_RATE, FIXED_DT, StandaloneRuntime};
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use voxy_audio_device::{OutputConnection, OutputDeviceWorker};
use voxy_render::{RenderOutcome, SceneSurface, SceneView};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

#[derive(Debug)]
struct PlayerCli {
    target: PathBuf,
    headless: bool,
    ticks: u32,
    capture: Option<PathBuf>,
    save: Option<PathBuf>,
    load: Option<PathBuf>,
    width: u32,
    height: u32,
    ui_click: Option<[f32; 2]>,
    press_keys: Vec<KeyCode>,
}

fn parse_cli(args: impl Iterator<Item = String>) -> Result<PlayerCli, String> {
    let mut target: Option<PathBuf> = None;
    let mut headless = false;
    let mut ticks: u32 = 0;
    let mut save = None;
    let mut load = None;
    let mut capture: Option<PathBuf> = None;
    let mut width: u32 = 960;
    let mut height: u32 = 540;
    let mut ui_click: Option<[f32; 2]> = None;
    let mut press_keys = Vec::new();
    let mut iter = args.peekable();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-h" | "--help" => return Err(usage_text()),
            "--headless" => headless = true,
            "--ticks" => {
                let val = iter.next().ok_or("--ticks requires a number")?;
                ticks = val.parse().map_err(|e| format!("invalid --ticks: {e}"))?;
            }
            "--save" => {
                save = Some(PathBuf::from(
                    iter.next().ok_or("--save requires a slot path")?,
                ));
            }
            "--load" => {
                load = Some(PathBuf::from(
                    iter.next().ok_or("--load requires a slot path")?,
                ));
            }
            "--capture" => {
                let val = iter.next().ok_or("--capture requires an output PNG path")?;
                capture = Some(PathBuf::from(val));
            }
            "--width" => {
                let val = iter.next().ok_or("--width requires pixels")?;
                width = val.parse().map_err(|e| format!("invalid --width: {e}"))?;
            }
            "--height" => {
                let val = iter.next().ok_or("--height requires pixels")?;
                height = val.parse().map_err(|e| format!("invalid --height: {e}"))?;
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
                ui_click = Some([x, y]);
            }
            "--key" => {
                let name = iter.next().ok_or("--key requires a key name")?;
                press_keys.push(parse_named_key(&name)?);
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
    let resolved_target = match target {
        Some(path) => path,
        None => default_bundled_package()?,
    };
    if headless && ticks == 0 {
        ticks = 10;
    }
    Ok(PlayerCli {
        target: resolved_target,
        headless,
        ticks,
        capture,
        save,
        load,
        width,
        height,
        ui_click,
        press_keys,
    })
}

fn usage_text() -> String {
    "Usage: voxy_player [<project.voxy | dir | game.voxypkg | game.vpak>] [--headless] [--ticks N] \
     [--save slot] [--load slot] [--capture out.png] [--width W] [--height H] [--click X Y] [--key W|S|A|D|Space]\n\
     `--ticks` applies to `--headless` and `--capture`; the window runs until it is closed.\n\
     In the window F9 restores the --load slot into the running session."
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
        "w" | "up" | "arrowup" => Ok(KeyCode::KeyW),
        "s" | "down" | "arrowdown" => Ok(KeyCode::KeyS),
        "a" | "left" | "arrowleft" => Ok(KeyCode::ArrowLeft),
        "d" | "right" | "arrowright" => Ok(KeyCode::ArrowRight),
        "space" | "jump" => Ok(KeyCode::Space),
        other => Err(format!("unsupported --key {other}")),
    }
}

fn run_headless_or_capture(cli: &PlayerCli, mut runtime: StandaloneRuntime) -> Result<(), String> {
    let viewport = [cli.width.max(1) as f32, cli.height.max(1) as f32];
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
    if let Some(path) = &cli.save {
        runtime.save(path).map_err(|e| e.to_string())?;
    }
    let doc = runtime
        .project
        .loaded
        .capture(&runtime.registry)
        .map_err(|e| e.to_string())?;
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
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&summary).map_err(|e| e.to_string())?
    );
    Ok(())
}

struct WindowedPlayer {
    runtime: StandaloneRuntime,
    load_path: Option<PathBuf>,
    width: u32,
    height: u32,
    window: Option<Arc<Window>>,
    surface: Option<SceneSurface>,
    graphics: Option<StandaloneGraphics>,
    audio_worker: Option<OutputDeviceWorker>,
    audio_conn: Option<OutputConnection>,
    cursor: Option<[f32; 2]>,
    last_frame: Instant,
    frames: u64,
    smoke_started: Option<Instant>,
    reload_smoke: bool,
    error: Option<String>,
}

impl WindowedPlayer {
    fn new(
        runtime: StandaloneRuntime,
        load_path: Option<PathBuf>,
        width: u32,
        height: u32,
    ) -> Self {
        let smoke = std::env::var_os("VOXY_SMOKE_TEST").is_some();
        let audio_worker = match OutputDeviceWorker::spawn(16_384) {
            Ok(worker) => Some(worker),
            Err(error) => {
                eprintln!("voxy_player: no audio device: {error}");
                None
            }
        };
        Self {
            runtime,
            load_path,
            width: width.clamp(320, 3840),
            height: height.clamp(240, 2160),
            window: None,
            surface: None,
            graphics: None,
            audio_worker,
            audio_conn: None,
            cursor: None,
            last_frame: Instant::now(),
            frames: 0,
            smoke_started: smoke.then(Instant::now),
            reload_smoke: std::env::var_os("VOXY_SMOKE_RELOAD").is_some(),
            error: None,
        }
    }

    /// Restores the `--load` slot into the already running window. The output
    /// worker is restarted so PCM queued for the previous timeline is dropped
    /// with the old device stream; a later frame reconnects the new worker.
    fn reload_runtime(&mut self) -> Result<(), String> {
        let Some(path) = self.load_path.clone() else {
            return Ok(());
        };
        let reloaded = self.runtime.reloaded_slot(&path)?;
        // Build the replacement graphics before swapping runtime state: if the
        // GPU rebuild fails, the running session keeps its consistent pair.
        let gfx = match (&self.surface, &self.graphics) {
            (Some(surface), Some(_)) => Some(StandaloneGraphics::build(
                surface.device(),
                surface.queue(),
                surface.color_format(),
                &reloaded,
            )?),
            _ => None,
        };
        self.runtime = reloaded;
        if let Some(gfx) = gfx {
            self.graphics = Some(gfx);
        }
        self.audio_conn = None;
        self.audio_worker = match OutputDeviceWorker::spawn(16_384) {
            Ok(worker) => Some(worker),
            Err(error) => {
                eprintln!("voxy_player: no audio device after reload: {error}");
                None
            }
        };
        Ok(())
    }

    fn poll_audio(&mut self) {
        if self.audio_conn.is_some() {
            return;
        }
        let Some(worker) = &mut self.audio_worker else {
            return;
        };
        match worker.poll() {
            Ok(Some(conn)) if conn.sample_rate() == AUDIO_RATE => self.audio_conn = Some(conn),
            Ok(Some(conn)) => {
                // The mixer runs at a fixed 48 kHz; a silent window is worse than a
                // visible diagnostic, so report the mismatch once and stop retrying.
                eprintln!(
                    "voxy_player: output device runs at {} Hz; the player mixes at {AUDIO_RATE} Hz, \
                     so PCM is not submitted",
                    conn.sample_rate()
                );
                self.audio_worker = None;
            }
            Ok(None) => {}
            Err(error) => {
                eprintln!("voxy_player: audio device failed: {error}");
                self.audio_worker = None;
            }
        }
    }

    fn redraw(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        self.poll_audio();
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_frame).as_secs_f64().min(0.1);
        self.last_frame = now;
        let Some(window) = self.window.clone() else {
            return Ok(());
        };
        let size = window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        let step_dt = if self.smoke_started.is_some() {
            FIXED_DT
        } else {
            elapsed
        };
        self.runtime.advance(
            step_dt,
            Vec2::new(size.width as f32, size.height as f32),
            self.audio_conn.as_ref(),
        )?;
        // End-to-end smoke for the F9 path: restore the --load slot once, after
        // the window, GPU resources and audio worker are already running.
        if self.reload_smoke && self.frames == 5 && self.load_path.is_some() {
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
        let device = surface.device().clone();
        let queue = surface.queue().clone();
        let (renderer, world_draws, overlays) = gfx.prepare_draws(
            &device,
            &queue,
            &mut self.runtime,
            [size.width, size.height],
        )?;
        let views = [SceneView {
            viewport: [0, 0, size.width, size.height],
            draws: &world_draws,
        }];
        let outcome = surface
            .render_scene_views(renderer, &views, &overlays)
            .map_err(|e| e.to_string())?;
        if outcome == RenderOutcome::Presented {
            self.frames = self.frames.saturating_add(1);
            if self.smoke_started.is_some() && self.frames >= 15 {
                event_loop.exit();
            }
        }
        window.request_redraw();
        Ok(())
    }
}

impl ApplicationHandler for WindowedPlayer {
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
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
        let attrs = Window::default_attributes()
            .with_title(format!(
                "Voxy Player - {}",
                self.runtime.project.descriptor.name
            ))
            .with_inner_size(winit::dpi::PhysicalSize::new(self.width, self.height));
        let init = (|| -> Result<(), String> {
            let window = Arc::new(event_loop.create_window(attrs).map_err(|e| e.to_string())?);
            let sz = window.inner_size();
            let surface = pollster::block_on(SceneSurface::new(
                Arc::clone(&window),
                sz.width.max(1),
                sz.height.max(1),
            ))
            .map_err(|e| e.to_string())?;
            let gfx = StandaloneGraphics::build(
                surface.device(),
                surface.queue(),
                surface.color_format(),
                &self.runtime,
            )?;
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

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = Some([position.x as f32, position.y as f32]);
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => {
                if let (Some(pos), Some(w)) = (self.cursor, &self.window) {
                    let sz = w.inner_size();
                    if let Err(err) = self
                        .runtime
                        .click_ui_at(pos, [sz.width.max(1) as f32, sz.height.max(1) as f32])
                    {
                        self.error = Some(err);
                        event_loop.exit();
                    }
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    if code == KeyCode::Escape && event.state == ElementState::Pressed {
                        event_loop.exit();
                        return;
                    }
                    if code == KeyCode::F9
                        && event.state == ElementState::Pressed
                        && let Err(err) = self.reload_runtime()
                    {
                        eprintln!("voxy_player reload failed: {err}");
                        return;
                    }
                    let _ = self
                        .runtime
                        .set_key(code, event.state == ElementState::Pressed);
                }
            }
            WindowEvent::RedrawRequested => {
                if let Err(err) = self.redraw(event_loop) {
                    self.error = Some(err);
                    event_loop.exit();
                }
            }
            _ => {}
        }
    }
}

fn main() {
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
        let mut runtime = if let Some(path) = &cli.load {
            StandaloneRuntime::load(path, project, registry).map_err(|e| e.to_string())?
        } else {
            StandaloneRuntime::start(registry, project, cli.save.is_some())?
        };
        runtime.target.clone_from(&cli.target);
        if cli.headless || cli.capture.is_some() {
            return run_headless_or_capture(&cli, runtime);
        }
        let event_loop = EventLoop::new().map_err(|e| e.to_string())?;
        event_loop.set_control_flow(ControlFlow::Poll);
        let mut app = WindowedPlayer::new(runtime, cli.load.clone(), cli.width, cli.height);
        event_loop.run_app(&mut app).map_err(|e| e.to_string())?;
        if let Some(err) = app.error {
            return Err(err);
        }
        if let Some(path) = &cli.save {
            app.runtime.save(path).map_err(|e| e.to_string())?;
        }
        Ok(())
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
        let saved_objects = runtime
            .project
            .loaded
            .capture(&runtime.registry)
            .unwrap()
            .objects
            .len();
        for _ in 0..5 {
            runtime.advance(FIXED_DT, viewport, None).unwrap();
        }
        assert!(runtime.ticks > saved_ticks);
        runtime = runtime.reloaded_slot(&slot).unwrap();
        assert_eq!(runtime.ticks, saved_ticks);
        assert_eq!(runtime.target, target);
        assert_eq!(
            runtime
                .project
                .loaded
                .capture(&runtime.registry)
                .unwrap()
                .objects
                .len(),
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
}
