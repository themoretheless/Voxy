use crate::{EditorCamera, run_mcp_stdio};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;
use v2_assets::PakWriter;
use v2_ecs::{
    CommandBus, Entity, Name, TransformComponent, capture_scene_snapshot, restore_snapshot,
    snapshot_from_json, snapshot_to_json,
};
use v2_math::{Aabb, Color, Vec2, Vec3};
use v2_physics::{BoxCollider, PickHit, pick_entity_or_voxel};
use v2_render::{GpuContext, read_texture_rgba, write_png_rgba};
use v2_runtime::{
    EngineContext, EngineRuntime, GamePlugin, InputKey, MouseBtn, map_keycode, map_mouse_btn,
};
use v2_ui::{Rect, UiContext, UiInput, UiTextState, draw_entity_inspector};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowAttributes, WindowId};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EditorMode {
    Edit,
    Play,
    Paused,
}

/// Editor state wrapping TWO isolated `EngineRuntime` instances on ONE shared `EngineContext`.
pub struct EditorState {
    pub ctx: EngineContext,
    pub edit_runtime: EngineRuntime,
    pub play_runtime: Option<EngineRuntime>,
    pub bus: CommandBus,
    pub camera: EditorCamera,
    pub mode: EditorMode,
    pub eject_camera: bool,
    pub selected: Option<Entity>,
    pub last_status: String,
    offscreen_viewport: Option<(wgpu::Texture, wgpu::TextureView, u32, u32, usize)>,
    viewport_gen: usize,
    ui_mouse_pos: Vec2,
    ui_mouse_down: bool,
    ui_mouse_pressed: bool,
    ui_mouse_released: bool,
    text_state: UiTextState,
    typed_chars: Vec<char>,
    key_backspace: bool,
    key_enter: bool,
    key_escape: bool,
    orbiting: bool,
    last_orbit_pos: Vec2,
}

impl std::fmt::Debug for EditorState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EditorState")
            .field("mode", &self.mode)
            .field("selected", &self.selected)
            .finish()
    }
}

impl EditorState {
    pub fn new(mut ctx: EngineContext, plugin: &mut dyn GamePlugin) -> Result<Self, String> {
        plugin.register_types(&mut ctx.types);
        let mut edit_runtime = EngineRuntime::new(&ctx)?;
        plugin.setup_world(&mut edit_runtime.world, &mut edit_runtime.voxels);
        let selected = edit_runtime
            .world
            .entities()
            .into_iter()
            .find(|&e| {
                edit_runtime
                    .world
                    .get::<Name>(e)
                    .is_some_and(|n| n.value.contains("Beacon"))
            })
            .or_else(|| edit_runtime.world.entities().into_iter().next());
        Ok(Self {
            ctx,
            edit_runtime,
            play_runtime: None,
            bus: CommandBus::new(),
            camera: EditorCamera::default(),
            mode: EditorMode::Edit,
            eject_camera: false,
            selected,
            last_status: "Ready".into(),
            offscreen_viewport: None,
            viewport_gen: 1,
            ui_mouse_pos: Vec2::ZERO,
            ui_mouse_down: false,
            ui_mouse_pressed: false,
            ui_mouse_released: false,
            text_state: UiTextState::default(),
            typed_chars: Vec::new(),
            key_backspace: false,
            key_enter: false,
            key_escape: false,
            orbiting: false,
            last_orbit_pos: Vec2::ZERO,
        })
    }

    pub fn active_runtime(&self) -> &EngineRuntime {
        self.play_runtime.as_ref().unwrap_or(&self.edit_runtime)
    }

    /// Starts Play-in-Editor by cloning the authored `World` + `VoxelWorld` into an isolated runtime.
    pub fn enter_play(&mut self, _plugin: &mut dyn GamePlugin) -> Result<(), String> {
        let snap = capture_scene_snapshot(&self.edit_runtime.world, &self.ctx.types);
        let mut play = EngineRuntime::new(&self.ctx)?;
        restore_snapshot(&snap, &mut play.world, &self.ctx.types).map_err(|e| e.to_string())?;
        play.voxels = self.edit_runtime.voxels.clone();
        self.play_runtime = Some(play);
        self.mode = EditorMode::Play;
        self.eject_camera = false;
        self.last_status = "Play started (isolated world snapshot)".into();
        Ok(())
    }

    /// Drops the isolated Play runtime — authored `edit_runtime` is untouched down to the last bit!
    pub fn stop_play(&mut self) {
        self.play_runtime = None;
        self.mode = EditorMode::Edit;
        self.eject_camera = false;
        self.last_status = "Stopped — Edit world restored".into();
    }

    pub fn step_once(&mut self, plugin: &mut dyn GamePlugin) {
        if let Some(play) = self.play_runtime.as_mut() {
            play.step(plugin, play.clock.fixed_dt);
            self.last_status = format!("Tick {}", play.clock.ticks);
        }
    }

    pub fn save_scene(&mut self, path: &Path) -> Result<(), String> {
        let snap = capture_scene_snapshot(&self.edit_runtime.world, &self.ctx.types);
        let text = snapshot_to_json(&snap);
        std::fs::write(path, text).map_err(|e| e.to_string())?;
        self.last_status = format!("Saved {}", path.display());
        Ok(())
    }

    pub fn load_scene(&mut self, path: &Path) -> Result<(), String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let snap = snapshot_from_json(&text).map_err(|e| e.to_string())?;
        let mut fresh = EngineRuntime::new(&self.ctx)?;
        fresh.voxels = self.edit_runtime.voxels.clone();
        restore_snapshot(&snap, &mut fresh.world, &self.ctx.types).map_err(|e| e.to_string())?;
        self.edit_runtime = fresh;
        self.bus.clear();
        self.selected = self.edit_runtime.world.entities().into_iter().next();
        self.last_status = format!("Loaded {}", path.display());
        Ok(())
    }

    pub fn export_pak(&mut self, path: &Path) -> Result<usize, String> {
        let snap = capture_scene_snapshot(&self.edit_runtime.world, &self.ctx.types);
        let scene_json = snapshot_to_json(&snap);
        let manifest = format!(
            "{{\"format\":\"V2PK\",\"version\":1,\"entities\":{},\"chunks\":{}}}",
            snap.entities.len(),
            self.edit_runtime.voxels.chunk_count()
        );
        let mut writer = PakWriter::new();
        writer.add_bytes("scene.v2.json", scene_json.into_bytes());
        writer.add_bytes("manifest.json", manifest.into_bytes());
        writer.write_to_file(path)?;
        self.last_status = format!("Packed {}", path.display());
        Ok(2)
    }

    fn ensure_viewport_tex(&mut self, width: u32, height: u32, format: wgpu::TextureFormat) {
        let w = width.max(64);
        let h = height.max(64);
        let needs_new = self
            .offscreen_viewport
            .as_ref()
            .is_none_or(|(_, _, cw, ch, _)| *cw != w || *ch != h);
        if needs_new {
            let tex = self
                .ctx
                .gpu
                .device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("editor_viewport_tex"),
                    size: wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            self.viewport_gen += 1;
            self.offscreen_viewport = Some((tex, view, w, h, self.viewport_gen));
        }
    }

    pub fn render_editor_frame(
        &mut self,
        target_view: &wgpu::TextureView,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
        plugin: &mut dyn GamePlugin,
    ) {
        let fw = width as f32;
        let fh = height as f32;
        let top_h = 40.0;
        let bot_h = 24.0;
        let left_w = 220.0;
        let right_w = 340.0;
        let vp_rect = Rect::new(
            left_w,
            top_h,
            (fw - left_w - right_w).max(64.0),
            (fh - top_h - bot_h).max(64.0),
        );

        self.ensure_viewport_tex(vp_rect.w as u32, vp_rect.h as u32, format);
        let (_, vp_view, vp_w, vp_h, _) = self.offscreen_viewport.as_ref().unwrap();

        // Compute selection highlight AABB in Edit mode.
        let sel_aabb = if self.mode == EditorMode::Edit {
            self.selected.and_then(|e| {
                let tr = self.edit_runtime.world.get::<TransformComponent>(e)?;
                let half = self
                    .edit_runtime
                    .world
                    .get::<BoxCollider>(e)
                    .map(|c| c.half_extents * tr.scale)
                    .unwrap_or(Vec3::splat(0.6) * tr.scale);
                Some(Aabb::from_center_half(tr.position.as_vec3(), half))
            })
        } else {
            None
        };

        // Render the exact same EngineRuntime into the offscreen viewport texture!
        let cam_override = match self.mode {
            EditorMode::Edit => Some(self.camera.to_render_camera()),
            EditorMode::Play | EditorMode::Paused if self.eject_camera => {
                Some(self.camera.to_render_camera())
            }
            EditorMode::Play | EditorMode::Paused => None,
        };
        let stats = if let Some(play) = self.play_runtime.as_mut() {
            play.render_to_target(&self.ctx, vp_view, *vp_w, *vp_h, format, cam_override, None)
        } else {
            self.edit_runtime.render_to_target(
                &self.ctx,
                vp_view,
                *vp_w,
                *vp_h,
                format,
                cam_override,
                sel_aabb,
            )
        };

        // Build immediate-mode editor chrome around the viewport.
        let mut ui = UiContext::new(UiInput {
            mouse_pos: self.ui_mouse_pos,
            mouse_down: self.ui_mouse_down,
            mouse_pressed: self.ui_mouse_pressed,
            mouse_released: self.ui_mouse_released,
            screen_size: Vec2::new(fw, fh),
            typed_chars: std::mem::take(&mut self.typed_chars),
            key_backspace: std::mem::take(&mut self.key_backspace),
            key_enter: std::mem::take(&mut self.key_enter),
            key_escape: std::mem::take(&mut self.key_escape),
        });

        // Top toolbar
        ui.draw.rect(0.0, 0.0, fw, top_h, Color::hex(0x12161D));
        ui.draw
            .rect(0.0, top_h - 1.0, fw, 1.0, Color::hex(0x2E3846));
        ui.draw.text(
            12.0,
            13.0,
            &format!("VOXY V2  |  {}", plugin.name()),
            1.5,
            Color::hex(0xF0F6FC),
        );

        let mid = fw * 0.5;
        let play_label = if self.mode == EditorMode::Edit {
            "Play (F6)"
        } else {
            "Stop (F6)"
        };
        let play_color = if self.mode == EditorMode::Edit {
            Color::hex(0x238636)
        } else {
            Color::hex(0xB62324)
        };
        let toggle_play = ui.button_at(
            Rect::new(mid - 150.0, 7.0, 100.0, 26.0),
            play_label,
            play_color,
        );
        let pause_clicked = ui.button_at(
            Rect::new(mid - 42.0, 7.0, 74.0, 26.0),
            if self.mode == EditorMode::Paused {
                "Resume"
            } else {
                "Pause"
            },
            Color::hex(0x212832),
        );
        let step_clicked = ui.button_at(
            Rect::new(mid + 40.0, 7.0, 62.0, 26.0),
            "Step",
            Color::hex(0x212832),
        );
        let eject_clicked = ui.button_at(
            Rect::new(mid + 110.0, 7.0, 72.0, 26.0),
            if self.eject_camera {
                "GameCam"
            } else {
                "Eject"
            },
            Color::hex(0x212832),
        );
        let undo_clicked = ui.button_at(
            Rect::new(fw - 378.0, 7.0, 60.0, 26.0),
            "Undo",
            Color::hex(0x212832),
        );
        let redo_clicked = ui.button_at(
            Rect::new(fw - 312.0, 7.0, 60.0, 26.0),
            "Redo",
            Color::hex(0x212832),
        );
        let load_clicked = ui.button_at(
            Rect::new(fw - 246.0, 7.0, 60.0, 26.0),
            "Load",
            Color::hex(0x212832),
        );
        let pack_clicked = ui.button_at(
            Rect::new(fw - 180.0, 7.0, 60.0, 26.0),
            "Pack",
            Color::hex(0x3B4657),
        );
        let save_clicked = ui.button_at(
            Rect::new(fw - 114.0, 7.0, 102.0, 26.0),
            "Save (F5)",
            Color::hex(0x1F6FEB),
        );

        // Left Hierarchy panel
        ui.begin_panel(Rect::new(0.0, top_h, left_w, fh - top_h - bot_h), "Scene");
        let entities = self.active_runtime().world.entities();
        let mut clicked_ent = None;
        for e in entities {
            let label = self
                .active_runtime()
                .world
                .get::<Name>(e)
                .map(|n| n.value.clone())
                .unwrap_or_else(|| format!("Entity #{}", e.index));
            if ui.selectable_row(&label, self.selected == Some(e)) {
                clicked_ent = Some(e);
            }
        }
        ui.end_panel();

        // Center 3D Viewport
        ui.viewport_slot(vp_rect);
        let vp_hovered = ui.viewport_hovered;

        // Right auto-generated Reflect Inspector
        ui.begin_panel(
            Rect::new(fw - right_w, top_h, right_w, fh - top_h - bot_h),
            "Inspector",
        );
        if let Some(sel) = self.selected {
            if let Some(play) = self.play_runtime.as_mut() {
                draw_entity_inspector(
                    &mut ui,
                    &mut self.text_state,
                    &mut play.world,
                    &self.ctx.types,
                    &mut self.bus,
                    sel,
                );
            } else {
                draw_entity_inspector(
                    &mut ui,
                    &mut self.text_state,
                    &mut self.edit_runtime.world,
                    &self.ctx.types,
                    &mut self.bus,
                    sel,
                );
            }
        } else {
            ui.label("Click an entity to inspect", Color::hex(0x8B949E));
        }
        ui.end_panel();

        // Bottom Status & Frame Perf Bar
        let by = fh - bot_h;
        ui.draw.rect(0.0, by, fw, bot_h, Color::hex(0x12161D));
        ui.draw.rect(0.0, by, fw, 1.0, Color::hex(0x2E3846));
        let status = format!(
            "{:?} | {:.2} ms | chunks {} | quads {} | draws {} | undo {} | {}",
            self.mode,
            stats.cpu_render_ms,
            stats.voxel_chunks,
            stats.voxel_quads,
            stats.mesh_draws,
            self.bus.undo_len(),
            self.last_status
        );
        ui.draw
            .text(10.0, by + 7.0, &status, 1.15, Color::hex(0x9FB1C6));

        let draw_list = ui.finish();

        // Handle UI actions after finishing the draw list borrow.
        if let Some(e) = clicked_ent {
            self.selected = Some(e);
        }
        if toggle_play {
            if self.mode == EditorMode::Edit {
                let _ = self.enter_play(plugin);
            } else {
                self.stop_play();
            }
        }
        if pause_clicked && self.mode != EditorMode::Edit {
            self.mode = if self.mode == EditorMode::Play {
                EditorMode::Paused
            } else {
                EditorMode::Play
            };
        }
        if step_clicked && self.mode != EditorMode::Edit {
            self.step_once(plugin);
        }
        if eject_clicked && self.mode != EditorMode::Edit {
            self.eject_camera = !self.eject_camera;
        }
        if undo_clicked {
            let _ = self.bus.undo(&mut self.edit_runtime.world, &self.ctx.types);
        }
        if redo_clicked {
            let _ = self.bus.redo(&mut self.edit_runtime.world, &self.ctx.types);
        }
        if save_clicked {
            let _ = self.save_scene(Path::new("scene.v2.json"));
        }
        if load_clicked && self.mode == EditorMode::Edit {
            let _ = self.load_scene(Path::new("scene.v2.json"));
        }
        if pack_clicked {
            let _ = self.export_pak(Path::new("game.v2.pak"));
        }

        // Viewport click-to-pick in Edit mode.
        if self.mode == EditorMode::Edit && vp_hovered && self.ui_mouse_pressed {
            let local = self.ui_mouse_pos - Vec2::new(vp_rect.x, vp_rect.y);
            let ray = self
                .camera
                .screen_ray(local, Vec2::new(vp_rect.w, vp_rect.h));
            if let Some(PickHit::Entity { entity, .. }) = pick_entity_or_voxel(
                &self.edit_runtime.world,
                &self.edit_runtime.voxels,
                ray,
                120.0,
            ) {
                self.selected = Some(entity);
            }
        }

        let (_, vp_view, _, _, vp_gen) = self.offscreen_viewport.as_ref().unwrap();
        let vp_key = *vp_gen;
        let _ = vp_gen;
        self.edit_runtime.renderer.render_ui(
            &self.ctx.gpu,
            target_view,
            width,
            height,
            format,
            &draw_list,
            Some((vp_key, vp_view)),
            Some(wgpu::Color {
                r: 0.06,
                g: 0.08,
                b: 0.11,
                a: 1.0,
            }),
        );
        self.ui_mouse_pressed = false;
        self.ui_mouse_released = false;
    }
}

/// Renders the entire Editor UI + live 3D PBR/Voxel Viewport headlessly to a PNG.
pub fn run_editor_screenshot<G: GamePlugin>(
    mut plugin: G,
    width: u32,
    height: u32,
    out_path: impl AsRef<Path>,
) -> Result<(), String> {
    let ctx = EngineContext::new_headless()?;
    let mut state = EditorState::new(ctx, &mut plugin)?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let target = state
        .ctx
        .gpu
        .device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("editor_screenshot_target"),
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
    state.render_editor_frame(&view, width, height, format, &mut plugin);
    let rgba = read_texture_rgba(&state.ctx.gpu, &target, width, height)?;
    write_png_rgba(out_path, width, height, &rgba)
}

/// Entrypoint for editor binaries supporting native window, `--mcp`, and `--screenshot <path>`.
pub fn run_editor<G: GamePlugin + 'static>(mut plugin: G) -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--mcp") {
        return run_mcp_stdio(plugin);
    }
    if args.first().map(String::as_str) == Some("--screenshot") {
        let out = args.get(1).map(String::as_str).unwrap_or("editor.png");
        return run_editor_screenshot(plugin, 1280, 720, out);
    }

    let event_loop = EventLoop::new().map_err(|e| e.to_string())?;
    let mut app = EditorWindowApp {
        plugin: &mut plugin,
        window: None,
        surface: None,
        config: None,
        state: None,
        last_frame: Instant::now(),
        error: None,
    };
    event_loop.run_app(&mut app).map_err(|e| e.to_string())?;
    match app.error {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

struct EditorWindowApp<'a> {
    plugin: &'a mut dyn GamePlugin,
    window: Option<Arc<Window>>,
    surface: Option<wgpu::Surface<'static>>,
    config: Option<wgpu::SurfaceConfiguration>,
    state: Option<EditorState>,
    last_frame: Instant,
    error: Option<String>,
}

impl ApplicationHandler for EditorWindowApp<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = WindowAttributes::default()
            .with_title(format!("Voxy V2 Editor — {}", self.plugin.name()))
            .with_inner_size(winit::dpi::LogicalSize::new(1440.0, 860.0));
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                self.error = Some(e.to_string());
                event_loop.exit();
                return;
            }
        };
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = match instance.create_surface(window.clone()) {
            Ok(s) => s,
            Err(e) => {
                self.error = Some(e.to_string());
                event_loop.exit();
                return;
            }
        };
        let gpu = match GpuContext::new_with_surface(&surface) {
            Ok(g) => g,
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

        let ctx = EngineContext::with_gpu(gpu);
        let state = match EditorState::new(ctx, self.plugin) {
            Ok(s) => s,
            Err(e) => {
                self.error = Some(e);
                event_loop.exit();
                return;
            }
        };
        self.window = Some(window);
        self.surface = Some(surface);
        self.config = Some(config);
        self.state = Some(state);
        self.last_frame = Instant::now();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let (Some(window), Some(surface), Some(config), Some(state)) = (
            self.window.as_ref(),
            self.surface.as_ref(),
            self.config.as_mut(),
            self.state.as_mut(),
        ) else {
            return;
        };

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(new_size) => {
                config.width = new_size.width.max(1);
                config.height = new_size.height.max(1);
                surface.configure(&state.ctx.gpu.device, config);
            }
            WindowEvent::CursorMoved { position, .. } => {
                let p = Vec2::new(position.x as f32, position.y as f32);
                if state.orbiting {
                    let delta = p - state.last_orbit_pos;
                    state.camera.orbit(delta);
                }
                state.last_orbit_pos = p;
                state.ui_mouse_pos = p;
                if let Some(play) = state.play_runtime.as_mut() {
                    play.input.mouse_delta += p - play.input.mouse_pos;
                    play.input.mouse_pos = p;
                }
            }
            WindowEvent::MouseInput {
                state: btn_state,
                button,
                ..
            } => {
                let pressed = btn_state == ElementState::Pressed;
                if let Some(b) = map_mouse_btn(button) {
                    if b == MouseBtn::Left {
                        state.ui_mouse_down = pressed;
                        if pressed {
                            state.ui_mouse_pressed = true;
                        } else {
                            state.ui_mouse_released = true;
                        }
                    } else if b == MouseBtn::Right {
                        state.orbiting = pressed;
                    }
                    if let Some(play) = state.play_runtime.as_mut() {
                        play.input.on_button(b, pressed);
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let s = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => (p.y / 32.0) as f32,
                };
                state.camera.zoom(s);
            }
            WindowEvent::KeyboardInput { event: kev, .. } => {
                if let PhysicalKey::Code(code) = kev.physical_key {
                    let pressed = kev.state == ElementState::Pressed;
                    if pressed && state.text_state.focused_id.is_some() {
                        match code {
                            KeyCode::Backspace => state.key_backspace = true,
                            KeyCode::Enter | KeyCode::NumpadEnter => state.key_enter = true,
                            KeyCode::Escape => state.key_escape = true,
                            _ => {
                                if let Some(txt) = &kev.text {
                                    for ch in txt.chars() {
                                        if ch.is_ascii_graphic() || ch == ' ' {
                                            state.typed_chars.push(ch);
                                        }
                                    }
                                }
                            }
                        }
                    } else if let Some(k) = map_keycode(code) {
                        if pressed && k == InputKey::F6 {
                            if state.mode == EditorMode::Edit {
                                let _ = state.enter_play(self.plugin);
                            } else {
                                state.stop_play();
                            }
                        } else if pressed && k == InputKey::F5 {
                            let _ = state.save_scene(Path::new("scene.v2.json"));
                        } else if pressed && code == KeyCode::KeyZ && state.mode == EditorMode::Edit
                        {
                            let _ = state
                                .bus
                                .undo(&mut state.edit_runtime.world, &state.ctx.types);
                        } else if pressed && code == KeyCode::KeyY && state.mode == EditorMode::Edit
                        {
                            let _ = state
                                .bus
                                .redo(&mut state.edit_runtime.world, &state.ctx.types);
                        }
                        if let Some(play) = state.play_runtime.as_mut() {
                            play.input.on_key(k, pressed);
                        }
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let dt = now.duration_since(self.last_frame).as_secs_f32();
                self.last_frame = now;
                if state.mode == EditorMode::Play
                    && let Some(play) = state.play_runtime.as_mut()
                {
                    let steps = play.clock.accumulate(dt);
                    for _ in 0..steps {
                        play.step(self.plugin, play.clock.fixed_dt);
                    }
                    play.input.end_frame();
                }

                let frame = match surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(f)
                    | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
                    wgpu::CurrentSurfaceTexture::Outdated => {
                        surface.configure(&state.ctx.gpu.device, config);
                        return;
                    }
                    _ => return,
                };
                let view = frame
                    .texture
                    .create_view(&wgpu::TextureViewDescriptor::default());
                state.render_editor_frame(
                    &view,
                    config.width,
                    config.height,
                    config.format,
                    self.plugin,
                );
                state.ctx.gpu.queue.present(frame);
            }
            _ => {}
        }
        window.request_redraw();
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}
