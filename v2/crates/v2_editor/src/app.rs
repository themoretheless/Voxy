use crate::edit::Stroke;
use crate::pack::build_pak;
use crate::panels::Menu;
use crate::{EditorCamera, Tool, run_mcp_stdio};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use v2_assets::FilesystemSource;
use v2_ecs::{CommandBus, Entity, Name, TransformComponent, capture_scene_snapshot};
use v2_math::{Aabb, Color, Ray, Vec2};
use v2_physics::{PickHit, collider_bounds, pick_entity_or_voxel};
use v2_render::{GpuContext, read_texture_rgba, write_png_rgba};
use v2_runtime::{
    ASSET_DIR, EngineContext, EngineRuntime, GamePlugin, PAK_FILE, SCENE_FILE, SceneDocument,
    map_mouse_btn,
};
use v2_ui::{Rect, UiContext, UiInput, UiTextState, draw_entity_inspector};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::PhysicalKey;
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
    /// Folder holding the scene, `assets/` and the packed game.
    pub project_dir: PathBuf,
    pub(crate) last_asset_poll: Instant,
    pub(crate) offscreen_viewport: Option<(wgpu::Texture, wgpu::TextureView, u32, u32, usize)>,
    pub(crate) viewport_gen: usize,
    pub(crate) ui_mouse_pos: Vec2,
    pub(crate) ui_mouse_down: bool,
    pub(crate) ui_mouse_pressed: bool,
    pub(crate) ui_mouse_released: bool,
    pub(crate) text_state: UiTextState,
    pub(crate) typed_chars: Vec<char>,
    pub(crate) key_backspace: bool,
    pub(crate) key_enter: bool,
    pub(crate) key_escape: bool,
    pub(crate) orbiting: bool,
    pub(crate) last_orbit_pos: Vec2,
    pub tool: Tool,
    pub(crate) stroke: Option<Stroke>,
    pub(crate) last_stroke_id: u64,
    pub(crate) shift: bool,
    pub(crate) command: bool,
    pub(crate) menu: Option<Menu>,
    pub(crate) scene_rect: Rect,
    pub(crate) scene_scroll: f32,
    pub(crate) inspector_rect: Rect,
    /// Pixels hidden above the top of the inspector.
    pub(crate) inspector_scroll: f32,
    /// Selection the object list has already scrolled to.
    pub(crate) revealed: Option<Entity>,
    /// Inspector edits made during Play; kept apart so Undo never replays them on the scene.
    pub(crate) play_bus: CommandBus,
    /// Selection in the edited scene, restored on Stop.
    pub(crate) edit_selection: Option<Entity>,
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
            project_dir: PathBuf::from("."),
            last_asset_poll: Instant::now(),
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
            tool: Tool::default(),
            stroke: None,
            last_stroke_id: 0,
            shift: false,
            command: false,
            menu: None,
            scene_rect: Rect::default(),
            scene_scroll: 0.0,
            inspector_rect: Rect::default(),
            inspector_scroll: 0.0,
            revealed: None,
            play_bus: CommandBus::new(),
            edit_selection: None,
        })
    }

    /// Opens a project folder: its assets, and its saved scene if there is one.
    /// A scene that cannot be read is an error, so saving can never overwrite it by accident.
    pub fn open(
        ctx: EngineContext,
        plugin: &mut dyn GamePlugin,
        project_dir: &Path,
    ) -> Result<Self, String> {
        let mut state = Self::new(ctx, plugin)?;
        state.project_dir = project_dir.to_path_buf();
        state
            .ctx
            .set_asset_source(Box::new(FilesystemSource::new(project_dir.join(ASSET_DIR))));
        let scene = state.scene_path();
        if scene.is_file() {
            state.load_scene(&scene)?;
        }
        Ok(state)
    }

    pub fn active_runtime(&self) -> &EngineRuntime {
        self.play_runtime.as_ref().unwrap_or(&self.edit_runtime)
    }

    /// Starts Play-in-Editor by cloning the authored `World` + `VoxelWorld` into an isolated runtime.
    pub fn enter_play(&mut self, _plugin: &mut dyn GamePlugin) -> Result<(), String> {
        let snap = capture_scene_snapshot(&self.edit_runtime.world, &self.ctx.types);
        let play = EngineRuntime::from_scene(&self.ctx, &snap, self.edit_runtime.voxels.clone())?;
        // Play gets fresh entity handles in the same order, so carry the selection over by row.
        self.edit_selection = self.selected;
        let row = self
            .edit_runtime
            .world
            .entities()
            .iter()
            .position(|&e| Some(e) == self.selected);
        let selected = row.and_then(|i| play.world.entities().get(i).copied());
        self.select(selected);
        self.play_bus.clear();
        self.stroke = None;
        self.play_runtime = Some(play);
        self.mode = EditorMode::Play;
        self.eject_camera = false;
        self.last_status = "Play started (isolated world snapshot)".into();
        Ok(())
    }

    /// Drops the isolated Play runtime — authored `edit_runtime` is untouched down to the last bit!
    pub fn stop_play(&mut self) {
        if self.play_runtime.take().is_some() {
            let world = &self.edit_runtime.world;
            self.select(self.edit_selection.filter(|&e| world.is_alive(e)));
        }
        self.mode = EditorMode::Edit;
        self.eject_camera = false;
        self.last_status = "Stopped — Edit world restored".into();
    }

    pub fn step_once(&mut self, plugin: &mut dyn GamePlugin) {
        if let Some(play) = self.play_runtime.as_mut() {
            play.step(&mut self.ctx, plugin, play.clock.fixed_dt);
            self.last_status = format!("Tick {}", play.clock.ticks);
        }
    }

    pub fn save_scene(&mut self, path: &Path) -> Result<(), String> {
        let runtime = &self.edit_runtime;
        let text =
            SceneDocument::capture(&runtime.world, &runtime.voxels, &self.ctx.types).to_json()?;
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        self.last_status = format!("Saved {}", path.display());
        Ok(())
    }

    pub fn load_scene(&mut self, path: &Path) -> Result<(), String> {
        let fail = |e: String| format!("{}: {e}", path.display());
        let text = std::fs::read_to_string(path).map_err(|e| fail(e.to_string()))?;
        let scene = SceneDocument::from_json(&text).map_err(fail)?;
        let note = if scene.voxels.is_none() {
            " (old format: terrain kept, save to upgrade)"
        } else {
            ""
        };
        let voxels = scene
            .voxels
            .unwrap_or_else(|| self.edit_runtime.voxels.clone());
        self.edit_runtime =
            EngineRuntime::from_scene(&self.ctx, &scene.entities, voxels).map_err(fail)?;
        self.bus.clear();
        self.stroke = None;
        self.selected = self.edit_runtime.world.entities().into_iter().next();
        self.last_status = format!("Loaded {}{note}", path.display());
        Ok(())
    }

    /// Writes a self-contained game archive and returns its number of entries.
    pub fn export_pak(&mut self, path: &Path) -> Result<usize, String> {
        let assets = self.project_dir.join(ASSET_DIR);
        let writer = build_pak(&self.ctx, &self.edit_runtime, &assets)?;
        writer
            .write_to_file(path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        self.last_status = format!("Packed {}", path.display());
        Ok(writer.len())
    }

    pub fn scene_path(&self) -> PathBuf {
        self.project_dir.join(SCENE_FILE)
    }

    pub fn pak_path(&self) -> PathBuf {
        self.project_dir.join(PAK_FILE)
    }

    /// Shows a failed UI action in the status bar instead of dropping the error.
    pub(crate) fn report<T>(&mut self, result: Result<T, String>) {
        if let Err(e) = result {
            self.last_status = format!("ERROR: {e}");
        }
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

    fn pointer_ray(&self, viewport: Rect) -> Ray {
        let local = self.ui_mouse_pos - Vec2::new(viewport.x, viewport.y);
        self.camera
            .screen_ray(local, Vec2::new(viewport.w, viewport.h))
    }

    /// Renders one editor frame off screen and returns its RGBA8 pixels.
    pub fn capture(
        &mut self,
        plugin: &mut dyn GamePlugin,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, String> {
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let target = self
            .ctx
            .gpu
            .device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("editor_capture"),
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
        self.render_editor_frame(&view, width, height, format, plugin);
        read_texture_rgba(&self.ctx.gpu, &target, width, height)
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
        let sel_aabb = if self.mode == EditorMode::Edit && matches!(self.tool, Tool::Brush(_)) {
            vp_rect
                .contains(self.ui_mouse_pos)
                .then(|| self.brush_preview(self.pointer_ray(vp_rect)))
                .flatten()
        } else if self.mode == EditorMode::Edit {
            self.selected.and_then(|e| {
                let world = &self.edit_runtime.world;
                collider_bounds(world, e).or_else(|| {
                    let tr = world.get::<TransformComponent>(e)?;
                    let half = tr.scale * 0.6;
                    Some(Aabb::from_center_half(tr.position.as_vec3(), half))
                })
            })
        } else {
            None
        };

        if self.last_asset_poll.elapsed().as_millis() >= 500 {
            self.ctx.poll_assets();
            self.last_asset_poll = Instant::now();
        }

        // Render the exact same EngineRuntime into the offscreen viewport texture!
        let cam_override = match self.mode {
            EditorMode::Edit => Some(self.camera.to_render_camera()),
            EditorMode::Play | EditorMode::Paused if self.eject_camera => {
                Some(self.camera.to_render_camera())
            }
            EditorMode::Play | EditorMode::Paused => None,
        };
        let stats = if let Some(play) = self.play_runtime.as_mut() {
            play.render_to_target(
                &mut self.ctx,
                vp_view,
                *vp_w,
                *vp_h,
                format,
                cam_override,
                None,
            )
        } else {
            self.edit_runtime.render_to_target(
                &mut self.ctx,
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

        self.draw_left_column(&mut ui, Rect::new(0.0, top_h, left_w, fh - top_h - bot_h));

        // Center 3D Viewport
        ui.viewport_slot(vp_rect);
        let vp_hovered = ui.viewport_hovered;
        self.draw_joint(&mut ui, vp_rect);
        self.draw_tool_hint(&mut ui, vp_rect);

        // Right auto-generated Reflect Inspector
        let panel = Rect::new(fw - right_w, top_h, right_w, fh - top_h - bot_h);
        self.inspector_rect = panel;
        ui.begin_panel(panel, "Inspector");
        let top = ui.cursor_y();
        ui.space(-self.inspector_scroll);
        // Rows scrolled out of sight must not react to the pointer.
        let pointer = ui.input.mouse_pos;
        if pointer.y < top || pointer.y > panel.y + panel.h {
            ui.input.mouse_pos = Vec2::new(-1.0, -1.0);
        }
        if let Some(sel) = self.selected {
            if let Some(play) = self.play_runtime.as_mut() {
                draw_entity_inspector(
                    &mut ui,
                    &mut self.text_state,
                    &mut play.world,
                    &self.ctx.types,
                    &mut self.play_bus,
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
        ui.input.mouse_pos = pointer;
        let hidden = ui.cursor_y() + self.inspector_scroll - (panel.y + panel.h - 8.0);
        self.inspector_scroll = self.inspector_scroll.min(hidden.max(0.0));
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
        let status = match self.ctx.asset_error() {
            Some(e) => format!("{status} | {e}"),
            None => status,
        };
        ui.draw
            .text(10.0, by + 7.0, &status, 1.15, Color::hex(0x9FB1C6));

        let draw_list = ui.finish();

        // Handle UI actions after finishing the draw list borrow.
        if toggle_play {
            if self.mode == EditorMode::Edit {
                let result = self.enter_play(plugin);
                self.report(result);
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
        if undo_clicked && self.mode == EditorMode::Edit {
            let result = self.undo();
            self.report(result);
        }
        if redo_clicked && self.mode == EditorMode::Edit {
            let result = self.redo();
            self.report(result);
        }
        if save_clicked {
            let result = self.save_scene(&self.scene_path());
            self.report(result);
        }
        if load_clicked && self.mode == EditorMode::Edit {
            let result = self.load_scene(&self.scene_path());
            self.report(result);
        }
        if pack_clicked {
            let result = self.export_pak(&self.pak_path());
            self.report(result);
        }

        if self.mode == EditorMode::Edit {
            let pressed = vp_hovered && self.ui_mouse_pressed;
            let ray = self.pointer_ray(vp_rect);
            if let Tool::Join(kind) = self.tool {
                if pressed {
                    let result = self.join_under(ray, kind);
                    self.report(result);
                }
            } else if self.tool != Tool::Select || self.stroke.is_some() {
                let result = self.update_brush(ray, pressed, self.ui_mouse_down);
                self.report(result);
            } else if pressed
                && let Some(PickHit::Entity { entity, .. }) = pick_entity_or_voxel(
                    &self.edit_runtime.world,
                    &self.edit_runtime.voxels,
                    ray,
                    120.0,
                )
            {
                self.select(Some(entity));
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
    project_dir: &Path,
    width: u32,
    height: u32,
    out_path: impl AsRef<Path>,
) -> Result<(), String> {
    let ctx = EngineContext::new_headless()?;
    let mut state = EditorState::open(ctx, &mut plugin, project_dir)?;
    let rgba = state.capture(&mut plugin, width, height)?;
    write_png_rgba(out_path, width, height, &rgba)
}

/// Entrypoint for editor binaries: `[--project DIR] [--mcp | --screenshot FILE]`.
/// The project folder defaults to the current directory.
pub fn run_editor<G: GamePlugin + 'static>(mut plugin: G) -> Result<(), String> {
    let mut project_dir = PathBuf::from(".");
    let mut mcp = false;
    let mut screenshot = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--project" => project_dir = PathBuf::from(value()?),
            "--screenshot" => screenshot = Some(value()?),
            "--mcp" => mcp = true,
            _ => return Err(format!("unknown argument `{arg}`")),
        }
    }
    if !project_dir.is_dir() {
        return Err(format!("no project folder `{}`", project_dir.display()));
    }
    if mcp {
        return run_mcp_stdio(plugin, &project_dir);
    }
    if let Some(out) = screenshot {
        return run_editor_screenshot(plugin, &project_dir, 1280, 720, out);
    }

    let event_loop = EventLoop::new().map_err(|e| e.to_string())?;
    let mut app = EditorWindowApp {
        plugin: &mut plugin,
        project_dir,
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
    project_dir: PathBuf,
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

        let ctx = EngineContext::with_gpu(gpu);
        let state = match EditorState::open(ctx, self.plugin, &self.project_dir) {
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
                state.pointer_moved(Vec2::new(position.x as f32, position.y as f32));
            }
            WindowEvent::ModifiersChanged(m) => {
                let m = m.state();
                state.modifiers(m.shift_key(), m.super_key() || m.control_key());
            }
            WindowEvent::MouseInput {
                state: btn_state,
                button,
                ..
            } => {
                if let Some(b) = map_mouse_btn(button) {
                    state.pointer_button(b, btn_state == ElementState::Pressed);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let s = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => (p.y / 32.0) as f32,
                };
                state.scroll(s);
            }
            WindowEvent::KeyboardInput { event: kev, .. } => {
                if let PhysicalKey::Code(code) = kev.physical_key {
                    let pressed = kev.state == ElementState::Pressed;
                    state.key(code, pressed, kev.text.as_deref(), self.plugin);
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
                        play.step(&mut state.ctx, self.plugin, play.clock.fixed_dt);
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
