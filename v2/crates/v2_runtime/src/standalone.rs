use crate::{
    EngineContext, EngineRuntime, GamePlugin, GameSource, InputKey, MouseBtn, Observation,
    Overrides, PAK_FILE, SlotStore, Tape, controls_path, load_game, map_keycode, saves_path,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use v2_assets::replace_file;
use v2_ecs::{to_json_pretty, to_json_string};
use v2_math::{Color, Vec2};
use v2_render::{FrameStats, GpuContext, read_texture_rgba, write_png_rgba};
use v2_ui::{Rect, UiDrawList};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowAttributes, WindowId};

/// Renders one frame into memory as RGBA8. With a plugin the user interface and the HUD are drawn on top.
pub fn capture_frame(
    ctx: &mut EngineContext,
    runtime: &mut EngineRuntime,
    hud_plugin: Option<&mut dyn GamePlugin>,
    width: u32,
    height: u32,
) -> Result<(Vec<u8>, FrameStats), String> {
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let target = ctx.gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("headless_target"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let mut stats = runtime.render_to_target(ctx, &view, width, height, format, None, &[]);

    if let Some(plugin) = hud_plugin {
        let mut hud = runtime.draw_ui(ctx, Some(plugin), width, height);
        let area = Rect::new(0.0, 0.0, width as f32, height as f32);
        runtime.input.draw_panel(&mut hud, area);
        stats.ui_batches = hud.batches.len() as u32;
        runtime
            .renderer
            .render_ui(&ctx.gpu, &view, width, height, format, &hud, None, None);
    }

    let rgba = read_texture_rgba(&ctx.gpu, &target, width, height)?;
    Ok((rgba, stats))
}

/// What a player is asked to do on its command line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayOptions {
    pub pak: Option<PathBuf>,
    /// The player's own keys.
    pub controls: Option<PathBuf>,
    /// A picture of the last step.
    pub screenshot: Option<PathBuf>,
    /// Runs so many steps without a window.
    pub steps: Option<u32>,
    pub slot_dir: Option<PathBuf>,
    /// Written at the end of the run.
    pub save_slot: Option<String>,
    /// Where the run starts from.
    pub load_slot: Option<String>,
    /// The one of F5 and F6, or `quick`.
    pub quick_slot: Option<String>,
    /// A tape to play without a window.
    pub replay: Option<PathBuf>,
    /// Makes a tape of what is done in the window.
    pub record: Option<PathBuf>,
    /// What the replay has seen, as JSON.
    pub report: Option<PathBuf>,
}

impl PlayOptions {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut options = Self::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
            let place = match arg.as_str() {
                "--pak" => &mut options.pak,
                "--controls" => &mut options.controls,
                "--screenshot" => &mut options.screenshot,
                "--slot-dir" => &mut options.slot_dir,
                "--replay" => &mut options.replay,
                "--record" => &mut options.record,
                "--report" => &mut options.report,
                "--steps" => {
                    let steps = value()?.parse().map_err(|e| format!("--steps: {e}"))?;
                    options.steps = Some(steps);
                    continue;
                }
                "--save-slot" | "--load-slot" | "--quick-slot" => {
                    let slot = Some(value()?);
                    match arg.as_str() {
                        "--save-slot" => options.save_slot = slot,
                        "--load-slot" => options.load_slot = slot,
                        _ => options.quick_slot = slot,
                    }
                    continue;
                }
                _ => return Err(format!("unknown argument `{arg}`")),
            };
            *place = Some(PathBuf::from(value()?));
        }
        let has = |one: &Option<PathBuf>| one.is_some();
        if has(&options.replay) && options.steps.is_some() {
            return Err("a tape knows its length: leave out --steps".into());
        }
        if has(&options.report) && !has(&options.replay) {
            return Err("--report needs --replay".into());
        }
        if has(&options.record) && options.is_headless() {
            return Err("--record needs a window with somebody at the keys".into());
        }
        Ok(options)
    }

    /// Whether nobody has to see it.
    pub fn is_headless(&self) -> bool {
        self.screenshot.is_some() || self.steps.is_some() || self.replay.is_some()
    }

    fn slots(&self, game: &str) -> Option<SlotStore> {
        // Whoever names an archive tries something out and finds its saves where that was started.
        let own = || match self.pak {
            Some(_) => Some(PathBuf::from("saves")),
            None => saves_path(game),
        };
        self.slot_dir.clone().or_else(own).map(SlotStore::new)
    }

    fn tape(&self) -> Result<Option<Tape>, String> {
        let read = |path: &PathBuf| {
            let text = std::fs::read_to_string(path).map_err(|e| e.to_string());
            let tape = text.and_then(|text| Tape::from_json(&text));
            tape.map_err(|e| format!("`{}`: {e}", path.display()))
        };
        self.replay.as_ref().map(read).transpose()
    }
}

/// What a run without a window has come to.
#[derive(Clone, Debug, Default)]
pub struct HeadlessRun {
    pub stats: Option<FrameStats>,
    pub seen: Vec<Observation>,
}

const DEFAULT_STEPS: u32 = 20;
const DEFAULT_VIEW: Vec2 = Vec2::new(1280.0, 720.0);

/// Runs a game without a window: from its start or from a save, for some steps or along a tape. In
/// the end it is saved, looked at and drawn.
pub fn run_headless(
    plugin: &mut dyn GamePlugin,
    source: &GameSource,
    options: &PlayOptions,
) -> Result<HeadlessRun, String> {
    let tape = options.tape()?;
    let mut ctx = EngineContext::new_headless()?;
    ctx.language = tape.as_ref().and_then(|tape| tape.language.clone());
    let mut runtime = load_game(&mut ctx, plugin, source)?;
    ctx.slots = options.slots(plugin.name());
    let size = tape.as_ref().map_or(DEFAULT_VIEW, |tape| tape.viewport);
    runtime.input.viewport_size = size;
    if let Some(slot) = &options.load_slot {
        runtime.load_slot(&mut ctx, slot)?;
    }
    let mut run = HeadlessRun::default();
    if let Some(tape) = &tape {
        run.seen = runtime.replay(&mut ctx, plugin, tape)?;
    } else {
        for _ in 0..options.steps.unwrap_or(DEFAULT_STEPS) {
            runtime.finish_streaming(&ctx);
            runtime.step(&mut ctx, plugin, runtime.clock.fixed_dt);
            runtime.input.end_step();
        }
    }
    if let Some(slot) = &options.save_slot {
        runtime.save_slot(&ctx, slot)?;
    }
    if let Some(path) = &options.report {
        write_text(path, &to_json_pretty(&Observation::report(&run.seen)))?;
    }
    if let Some(path) = &options.screenshot {
        let (w, h) = (size.x.ceil() as u32, size.y.ceil() as u32);
        let (rgba, stats) = capture_frame(&mut ctx, &mut runtime, Some(plugin), w, h)?;
        write_png_rgba(path, w, h, &rgba)?;
        run.stats = Some(stats);
    }
    Ok(run)
}

/// Writes a file and the folder that it belongs into.
pub fn write_text(path: &Path, text: &str) -> Result<(), String> {
    let folder = path.parent().filter(|p| !p.as_os_str().is_empty());
    let made = folder.map_or(Ok(()), std::fs::create_dir_all);
    made.map_err(|e| e.to_string())
        .and_then(|()| replace_file(path, text.as_bytes()))
        .map_err(|e| format!("cannot write `{}`: {e}", path.display()))
}

/// Command line of a shipped game, see `PlayOptions`. Without `--pak` it runs `game.v2.pak` next to
/// the executable, else the world built in code. The player's own keys are in `--controls`, else in
/// the configuration folder of the user, and the saves in `--slot-dir`, else with the other data of
/// the user.
pub fn run_player<G: GamePlugin + 'static>(mut plugin: G) -> Result<(), String> {
    let options = PlayOptions::parse(std::env::args().skip(1))?;
    let bundled = || {
        let path = std::env::current_exe().ok()?.with_file_name(PAK_FILE);
        path.is_file().then_some(path)
    };
    let source = options.pak.clone().or_else(bundled);
    let source = source.map_or(GameSource::Code, GameSource::Pak);
    if !options.is_headless() {
        return run_standalone(plugin, source, &options);
    }
    let run = run_headless(&mut plugin, &source, &options)?;
    if let Some(end) = run.seen.last() {
        println!("REPLAY OK {}", to_json_string(&end.to_value()));
    }
    if let (Some(out), Some(stats)) = (&options.screenshot, run.stats) {
        println!(
            "SCREENSHOT OK {} ({:.2} ms, chunks={}, quads={}, draws={}, triangles={}, culled={}, lights={}, decals={}, source={source:?})",
            out.display(),
            stats.cpu_render_ms,
            stats.voxel_chunks,
            stats.voxel_quads,
            stats.mesh_draws,
            stats.triangles,
            stats.culled,
            stats.lights,
            stats.decals
        );
    }
    Ok(())
}

/// Seconds that a message of `QuickSave` stays.
const MESSAGE_TIME: f32 = 2.0;

/// F5 saves and F6 goes back, in every game without a line of code.
#[derive(Clone, Debug)]
pub struct QuickSave {
    slot: String,
    wanted: Option<InputKey>,
    message: Option<(String, f32)>,
}

impl QuickSave {
    pub fn new(slot: &str) -> Self {
        Self {
            slot: slot.into(),
            wanted: None,
            message: None,
        }
    }

    /// Whether the key is one of the two, which the game does not see then. One that is held counts
    /// once.
    pub fn on_key(&mut self, key: InputKey, pressed: bool, repeat: bool) -> bool {
        let is_own = matches!(key, InputKey::F5 | InputKey::F6);
        if is_own && pressed && !repeat {
            self.wanted = Some(key);
        }
        is_own
    }

    /// Does what was asked for. Belongs between two frames, where no step is half done.
    pub fn run(&mut self, ctx: &mut EngineContext, runtime: &mut EngineRuntime, dt: f32) {
        if let Some((_, left)) = &mut self.message {
            *left -= dt;
        }
        self.message.take_if(|m| m.1 <= 0.0);
        let (done, message) = match self.wanted.take() {
            None => return,
            Some(InputKey::F5) => (runtime.save_slot(ctx, &self.slot), "Saved"),
            Some(_) => (runtime.resume_slot(ctx, &self.slot), "Restored"),
        };
        let message = done.map_or_else(|e| e, |()| message.into());
        self.message = Some((message, MESSAGE_TIME));
    }

    pub fn message(&self) -> Option<&str> {
        self.message.as_ref().map(|m| m.0.as_str())
    }

    pub fn draw(&self, ui: &mut UiDrawList, width: f32) {
        if let Some(text) = self.message() {
            let w = UiDrawList::text_width(text, 1.5) + 24.0;
            let x = ((width - w) * 0.5).max(0.0);
            ui.rect(x, 16.0, w, 28.0, Color::hex(0x12161D));
            ui.text(x + 12.0, 24.0, text, 1.5, Color::hex(0xF0F6FC));
        }
    }
}

/// Runs a shipped standalone game directly on the swapchain — ZERO editor code linked!
/// The keys that the player changes are kept in a file.
pub fn run_standalone<G: GamePlugin + 'static>(
    mut plugin: G,
    source: GameSource,
    options: &PlayOptions,
) -> Result<(), String> {
    let event_loop = EventLoop::new().map_err(|e| e.to_string())?;
    let controls = options.controls.clone();
    let mut app = StandaloneApp {
        source,
        controls: controls.or_else(|| controls_path(plugin.name())),
        plugin: &mut plugin,
        options,
        quick: QuickSave::new(options.quick_slot.as_deref().unwrap_or("quick")),
        saved: Overrides::default(),
        problem: None,
        window: None,
        surface: None,
        config: None,
        ctx: None,
        runtime: None,
        last_frame: Instant::now(),
        error: None,
    };
    event_loop.run_app(&mut app).map_err(|e| e.to_string())?;
    app.error.take().map_or_else(|| app.finish(), Err)
}

struct StandaloneApp<'a> {
    plugin: &'a mut dyn GamePlugin,
    source: GameSource,
    options: &'a PlayOptions,
    quick: QuickSave,
    controls: Option<PathBuf>,
    /// What the file has.
    saved: Overrides,
    /// Trouble with the bindings that has been reported.
    problem: Option<String>,
    window: Option<Arc<Window>>,
    surface: Option<wgpu::Surface<'static>>,
    config: Option<wgpu::SurfaceConfiguration>,
    ctx: Option<EngineContext>,
    runtime: Option<EngineRuntime>,
    last_frame: Instant,
    error: Option<String>,
}

impl StandaloneApp<'_> {
    /// Starts the game for a window of this size.
    fn start(&mut self, ctx: &mut EngineContext, size: Vec2) -> Result<EngineRuntime, String> {
        ctx.use_system_language();
        let mut runtime = load_game(ctx, self.plugin, &self.source)?;
        ctx.slots = self.options.slots(self.plugin.name());
        if let Some(path) = &self.controls {
            match Overrides::load(path) {
                Ok(own) => self.saved = own,
                Err(e) => eprintln!("{e}"),
            }
            runtime.input.set_overrides(self.saved.clone());
        }
        runtime.input.viewport_size = size;
        if let Some(slot) = &self.options.load_slot {
            runtime.resume_slot(ctx, slot)?;
        }
        if self.options.record.is_some() {
            runtime.record(ctx)?;
        }
        Ok(runtime)
    }

    /// Writes what the options want of a run that is over.
    fn finish(&mut self) -> Result<(), String> {
        let (Some(ctx), Some(runtime)) = (&self.ctx, &mut self.runtime) else {
            return Ok(());
        };
        let saved = match &self.options.save_slot {
            Some(slot) => runtime.save_slot(ctx, slot),
            None => Ok(()),
        };
        if let (Some(path), Some(recorder)) = (&self.options.record, runtime.recorder.take()) {
            if let Some(why) = recorder.problem() {
                eprintln!("the tape ends early: {why}");
            }
            write_text(path, &recorder.finish().to_json())?;
        }
        saved
    }
}

impl ApplicationHandler for StandaloneApp<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = WindowAttributes::default()
            .with_title(format!("Voxy V2 — {}", self.plugin.name()))
            .with_inner_size(winit::dpi::LogicalSize::new(1280.0, 720.0));
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                self.error = Some(e.to_string());
                event_loop.exit();
                return;
            }
        };
        let (surface, gpu) = match GpuContext::for_window(window.clone()) {
            Ok(pair) => pair,
            Err(e) => {
                self.error = Some(e);
                event_loop.exit();
                return;
            }
        };
        let size = window.inner_size();
        let caps = surface.get_capabilities(&gpu.adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(wgpu::TextureFormat::is_srgb)
            .unwrap_or(caps.formats[0]);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: caps.alpha_modes[0],
            color_space: wgpu::SurfaceColorSpace::Auto,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&gpu.device, &config);

        let mut ctx = EngineContext::with_gpu(gpu);
        let size = Vec2::new(config.width as f32, config.height as f32);
        let mut runtime = match self.start(&mut ctx, size) {
            Ok(r) => r,
            Err(e) => {
                self.error = Some(e);
                event_loop.exit();
                return;
            }
        };
        let _ = runtime.audio.try_start_output();

        self.window = Some(window);
        self.surface = Some(surface);
        self.config = Some(config);
        self.ctx = Some(ctx);
        self.runtime = Some(runtime);
        self.last_frame = Instant::now();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let (Some(window), Some(surface), Some(config), Some(ctx), Some(runtime)) = (
            self.window.as_ref(),
            self.surface.as_ref(),
            self.config.as_mut(),
            self.ctx.as_mut(),
            self.runtime.as_mut(),
        ) else {
            return;
        };

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(new_size) => {
                config.width = new_size.width.max(1);
                config.height = new_size.height.max(1);
                surface.configure(&ctx.gpu.device, config);
                runtime.input.viewport_size = Vec2::new(config.width as f32, config.height as f32);
            }
            WindowEvent::Focused(focused) => runtime.input.set_focused(focused),
            WindowEvent::KeyboardInput { event: kev, .. } => {
                if let PhysicalKey::Code(code) = kev.physical_key {
                    let pressed = kev.state == ElementState::Pressed;
                    let key = map_keycode(code);
                    if key.is_some_and(|k| self.quick.on_key(k, pressed, kev.repeat)) || kev.repeat
                    {
                        return;
                    }
                    if code == KeyCode::Escape && pressed && !runtime.input.panel_open() {
                        event_loop.exit();
                        return;
                    }
                    if let Some(k) = key {
                        runtime.input.on_key(k, pressed);
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let p = Vec2::new(position.x as f32, position.y as f32);
                runtime.input.on_pointer(p);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let pressed = state == ElementState::Pressed;
                if let Some(b) = map_mouse_btn(button) {
                    runtime.input.on_button(b, pressed);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                runtime.input.on_scroll(match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => (p.y / 32.0) as f32,
                });
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let dt = now.duration_since(self.last_frame).as_secs_f32();
                self.last_frame = now;

                runtime.advance(ctx, self.plugin, dt);
                self.quick.run(ctx, runtime, dt);
                let problem = runtime.input.problem();
                if problem != self.problem {
                    problem.iter().for_each(|p| eprintln!("{p}"));
                    self.problem = problem;
                }

                let frame = match surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(f)
                    | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
                    wgpu::CurrentSurfaceTexture::Outdated => {
                        surface.configure(&ctx.gpu.device, config);
                        return;
                    }
                    _ => return,
                };
                let view = frame
                    .texture
                    .create_view(&wgpu::TextureViewDescriptor::default());
                runtime.render_to_target(
                    ctx,
                    &view,
                    config.width,
                    config.height,
                    config.format,
                    None,
                    &[],
                );
                let mut hud = runtime.draw_ui(ctx, Some(self.plugin), config.width, config.height);
                let size = runtime.input.viewport_size;
                let area = Rect::new(0.0, 0.0, size.x, size.y);
                runtime.input.draw_panel(&mut hud, area);
                self.quick.draw(&mut hud, size.x);
                runtime.renderer.render_ui(
                    &ctx.gpu,
                    &view,
                    config.width,
                    config.height,
                    config.format,
                    &hud,
                    None,
                    None,
                );
                ctx.gpu.queue.present(frame);
            }
            _ => {}
        }
        if let Some(path) = &self.controls
            && *runtime.input.overrides() != self.saved
        {
            self.saved = runtime.input.overrides().clone();
            if let Err(e) = self.saved.save(path) {
                eprintln!("{e}");
            }
        }
        window.request_redraw();
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}

pub fn map_mouse_btn(btn: MouseButton) -> Option<MouseBtn> {
    match btn {
        MouseButton::Left => Some(MouseBtn::Left),
        MouseButton::Right => Some(MouseBtn::Right),
        MouseButton::Middle => Some(MouseBtn::Middle),
        _ => None,
    }
}
