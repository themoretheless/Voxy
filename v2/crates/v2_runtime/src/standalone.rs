use crate::{
    EngineContext, EngineRuntime, GamePlugin, GameSource, MouseBtn, Overrides, PAK_FILE,
    controls_path, load_game, map_keycode,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use v2_math::Vec2;
use v2_render::{FrameStats, GpuContext, read_texture_rgba, write_png_rgba};
use v2_ui::{Rect, UiDrawList};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowAttributes, WindowId};

/// Renders one frame into memory as RGBA8. With a plugin its HUD is drawn on top.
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
        let mut hud = UiDrawList::new(width, height);
        plugin.draw_hud(
            &runtime.world,
            &runtime.voxels,
            stats,
            width,
            height,
            &mut hud,
        );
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

/// Headless GPU render path used for automated visual inspection and smoke tests.
pub fn run_headless_screenshot(
    plugin: &mut dyn GamePlugin,
    source: &GameSource,
    width: u32,
    height: u32,
    steps: u32,
    out_path: impl AsRef<Path>,
) -> Result<FrameStats, String> {
    let mut ctx = EngineContext::new_headless()?;
    let mut runtime = load_game(&mut ctx, plugin, source)?;
    runtime.input.viewport_size = Vec2::new(width as f32, height as f32);
    for _ in 0..steps {
        runtime.step(&mut ctx, plugin, runtime.clock.fixed_dt);
    }
    let (rgba, stats) = capture_frame(&mut ctx, &mut runtime, Some(plugin), width, height)?;
    write_png_rgba(out_path, width, height, &rgba)?;
    Ok(stats)
}

/// Command line of a shipped game: `[--pak FILE] [--controls FILE] [--screenshot FILE [--steps N]]`.
/// Without `--pak` it runs `game.v2.pak` next to the executable, else the world built in code.
/// The player's own keys are in `--controls`, else in the configuration folder of the user.
pub fn run_player<G: GamePlugin + 'static>(mut plugin: G) -> Result<(), String> {
    let mut pak = None;
    let mut controls = controls_path(plugin.name());
    let mut screenshot = None;
    let mut steps = 20;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--pak" => pak = Some(PathBuf::from(value()?)),
            "--controls" => controls = Some(PathBuf::from(value()?)),
            "--screenshot" => screenshot = Some(value()?),
            "--steps" => steps = value()?.parse().map_err(|e| format!("--steps: {e}"))?,
            _ => return Err(format!("unknown argument `{arg}`")),
        }
    }
    let bundled = || {
        let path = std::env::current_exe().ok()?.with_file_name(PAK_FILE);
        path.is_file().then_some(path)
    };
    let source = pak
        .or_else(bundled)
        .map_or(GameSource::Code, GameSource::Pak);

    let Some(out) = screenshot else {
        return run_standalone(plugin, source, controls);
    };
    let stats = run_headless_screenshot(&mut plugin, &source, 1280, 720, steps, &out)?;
    println!(
        "SCREENSHOT OK {out} ({:.2} ms, chunks={}, quads={}, draws={}, source={source:?})",
        stats.cpu_render_ms, stats.voxel_chunks, stats.voxel_quads, stats.mesh_draws
    );
    Ok(())
}

/// Runs a shipped standalone game directly on the swapchain — ZERO editor code linked!
/// The keys that the player changes are kept in `controls`.
pub fn run_standalone<G: GamePlugin + 'static>(
    mut plugin: G,
    source: GameSource,
    controls: Option<PathBuf>,
) -> Result<(), String> {
    let event_loop = EventLoop::new().map_err(|e| e.to_string())?;
    let mut app = StandaloneApp {
        plugin: &mut plugin,
        source,
        controls,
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
    match app.error {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

struct StandaloneApp<'a> {
    plugin: &'a mut dyn GamePlugin,
    source: GameSource,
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
        let mut runtime = match load_game(&mut ctx, self.plugin, &self.source) {
            Ok(r) => r,
            Err(e) => {
                self.error = Some(e);
                event_loop.exit();
                return;
            }
        };
        let _ = runtime.audio.try_start_output();
        if let Some(path) = &self.controls {
            match Overrides::load(path) {
                Ok(own) => self.saved = own,
                Err(e) => eprintln!("{e}"),
            }
            runtime.input.set_overrides(self.saved.clone());
        }
        runtime.input.viewport_size = Vec2::new(config.width as f32, config.height as f32);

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
            WindowEvent::KeyboardInput { event: kev, .. } if !kev.repeat => {
                if let PhysicalKey::Code(code) = kev.physical_key {
                    let pressed = kev.state == ElementState::Pressed;
                    if code == KeyCode::Escape && pressed && !runtime.input.panel_open() {
                        event_loop.exit();
                        return;
                    }
                    if let Some(k) = map_keycode(code) {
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
                let stats = runtime.render_to_target(
                    ctx,
                    &view,
                    config.width,
                    config.height,
                    config.format,
                    None,
                    &[],
                );
                let mut hud = UiDrawList::new(config.width, config.height);
                self.plugin.draw_hud(
                    &runtime.world,
                    &runtime.voxels,
                    stats,
                    config.width,
                    config.height,
                    &mut hud,
                );
                let size = runtime.input.viewport_size;
                let area = Rect::new(0.0, 0.0, size.x, size.y);
                runtime.input.draw_panel(&mut hud, area);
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
