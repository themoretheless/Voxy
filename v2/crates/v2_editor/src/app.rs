use crate::edit::Stroke;
use crate::pack::build_pak;
use crate::panels::Menu;
use crate::ui::UiDrag;
use crate::{EditorCamera, Tool, run_mcp_stdio};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use v2_assets::{FilesystemSource, replace_file};
use v2_ecs::{CommandBus, Entity, Name, World, capture_scene_snapshot, restore_snapshot};
use v2_math::{Color, Ray, Vec2};
use v2_render::{GpuContext, read_texture_rgba, write_png_rgba};
use v2_runtime::prefab::Library;
use v2_runtime::{
    ASSET_DIR, EngineContext, EngineRuntime, GamePlugin, MAIN_SCENE, Overrides, PAK_FILE,
    SCENE_FILE, SceneDocument, SlotStore, check_actions, map_mouse_btn,
};
use v2_ui::{Rect, UiContext, UiDrawList, UiInput, UiTextState, draw_entity_inspector};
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
    /// Model files that the open "Add" menu offers.
    pub(crate) models: Vec<String>,
    pub(crate) scene_rect: Rect,
    /// Where the scene or the running game is drawn.
    pub(crate) viewport_rect: Rect,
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
    /// Name of the scene that is edited.
    pub scene: String,
    /// The prefabs that it was built with.
    pub(crate) library: Library,
    /// It differs from its file.
    pub(crate) dirty: bool,
    pub(crate) scene_menu: bool,
    /// Opening another scene has been refused once because of `dirty`.
    pub(crate) discard: bool,
    pub(crate) seen_transitions: u64,
    /// Prefabs offered by the "Add" menu, read when it opens.
    pub(crate) prefabs: Vec<String>,
    /// Keys changed during Play. They last until the editor closes and never get into the scene.
    pub(crate) controls: Overrides,
    /// The user interface of the game is drawn over the edited scene and can be changed there.
    pub show_ui: bool,
    pub(crate) ui_drag: Option<UiDrag>,
    /// The running game is being recorded.
    pub(crate) recording: bool,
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
        ctx.register_game(plugin);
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
            models: Vec::new(),
            scene_rect: Rect::default(),
            viewport_rect: Rect::default(),
            scene_scroll: 0.0,
            inspector_rect: Rect::default(),
            inspector_scroll: 0.0,
            revealed: None,
            play_bus: CommandBus::new(),
            edit_selection: None,
            scene: MAIN_SCENE.into(),
            library: Library::default(),
            dirty: false,
            scene_menu: false,
            discard: false,
            seen_transitions: 0,
            prefabs: Vec::new(),
            controls: Overrides::default(),
            show_ui: true,
            ui_drag: None,
            recording: false,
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
        state.ctx.slots = Some(SlotStore::new(project_dir.join("saves")));
        state.ctx.game.version = "editor".into();
        state
            .ctx
            .set_asset_source(Box::new(FilesystemSource::new(project_dir.join(ASSET_DIR))));
        let scene = state.scene_path();
        if scene.is_file() {
            state.load_scene(&scene)?;
        }
        state.edit_runtime.sync_derived(&mut state.ctx);
        Ok(state)
    }

    pub fn active_runtime(&self) -> &EngineRuntime {
        self.play_runtime.as_ref().unwrap_or(&self.edit_runtime)
    }

    /// Starts Play-in-Editor by cloning the authored `World` + `VoxelWorld` into an isolated runtime.
    pub fn enter_play(&mut self, _plugin: &mut dyn GamePlugin) -> Result<(), String> {
        self.offer_scenes()?;
        let snap = capture_scene_snapshot(&self.edit_runtime.world, &self.ctx.types);
        let mut play =
            EngineRuntime::from_scene(&mut self.ctx, &snap, self.edit_runtime.voxels.clone())?;
        play.scene = self.scene.clone();
        play.choose_language(&mut self.ctx, "");
        self.seen_transitions = 0;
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
        play.input.set_overrides(self.controls.clone());
        play.input.viewport_size = Vec2::new(self.viewport_rect.w, self.viewport_rect.h);
        play.input.on_pointer(self.pointer_in_viewport());
        self.play_runtime = Some(play);
        self.mode = EditorMode::Play;
        self.eject_camera = false;
        self.last_status = "Play started (isolated world snapshot)".into();
        Ok(())
    }

    /// Drops the isolated Play runtime — authored `edit_runtime` is untouched down to the last bit!
    pub fn stop_play(&mut self) {
        let kept = self.stop_recording();
        if let Some(play) = self.play_runtime.take() {
            self.controls = play.input.overrides().clone();
            let world = &self.edit_runtime.world;
            self.select(self.edit_selection.filter(|&e| world.is_alive(e)));
            self.ctx.scenes.clear();
        }
        self.mode = EditorMode::Edit;
        self.eject_camera = false;
        self.last_status = kept.unwrap_or("Stopped — Edit world restored".into());
    }

    /// Loads terrain around the middle of the edited view, or around the viewer of a running game.
    /// Terrain that is waited for does not depend on how fast the machine is.
    pub(crate) fn stream_terrain(&mut self, wait: bool) {
        self.edit_runtime.viewer = Some(self.camera.target);
        let runtime = self.play_runtime.as_mut();
        let runtime = runtime.unwrap_or(&mut self.edit_runtime);
        if wait {
            runtime.finish_streaming(&self.ctx);
        } else if self.mode != EditorMode::Play {
            // A running game does it in every step.
            runtime.stream(&self.ctx, false);
        }
    }

    pub fn step_once(&mut self, plugin: &mut dyn GamePlugin) {
        self.stream_terrain(true);
        if let Some(play) = self.play_runtime.as_mut() {
            play.step(&mut self.ctx, plugin, play.clock.fixed_dt);
            play.input.end_step();
            self.last_status = format!("Tick {}", play.clock.ticks);
        }
        self.follow_scene();
    }

    pub fn save_scene(&mut self, path: &Path) -> Result<(), String> {
        let linked = self.links()?;
        let EngineRuntime { world, voxels, .. } = &self.edit_runtime;
        let text = SceneDocument::capture(world, voxels, &self.ctx.types).save_linked(linked)?;
        // Game code can put anything into a world, so make sure that it opens again.
        let (ctx, mut library) = (&self.ctx, self.library.clone());
        let again = SceneDocument::open(&text, &mut library, &ctx.types, &|k| ctx.read_text(k))?;
        restore_snapshot(&again.entities, &mut World::new(), &ctx.types)
            .map_err(|e| format!("the scene could not be opened again: {e}"))?;
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        }
        replace_file(path, text.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
        self.dirty &= path != self.scene_path();
        self.last_status = format!("Saved {}", path.display());
        Ok(())
    }

    /// Loads a file into the edited scene.
    pub fn load_scene(&mut self, path: &Path) -> Result<(), String> {
        let fail = |e: String| format!("{}: {e}", path.display());
        let text = std::fs::read_to_string(path).map_err(|e| fail(e.to_string()))?;
        let (ctx, mut library) = (&self.ctx, Library::default());
        let scene = SceneDocument::open(&text, &mut library, &ctx.types, &|k| ctx.read_text(k));
        let scene = scene.map_err(fail)?;
        let note = if scene.voxels.is_none() {
            " (old format: terrain kept, save to upgrade)"
        } else {
            ""
        };
        let voxels = scene
            .voxels
            .unwrap_or_else(|| self.edit_runtime.voxels.clone());
        let runtime =
            EngineRuntime::from_scene(&mut self.ctx, &scene.entities, voxels).map_err(fail)?;
        self.show(runtime, library);
        self.dirty = path != self.scene_path();
        self.last_status = format!("Loaded {}{note}", path.display());
        Ok(())
    }

    /// Writes a self-contained game archive and returns its number of entries.
    pub fn export_pak(&mut self, path: &Path) -> Result<usize, String> {
        let writer = build_pak(&self.ctx, self.scenes_to_pack()?)?;
        writer
            .write_to_file(path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        self.last_status = format!("Packed {}", path.display());
        Ok(writer.len())
    }

    /// File of the scene that is edited.
    pub fn scene_path(&self) -> PathBuf {
        let file = self.scene_file(&self.scene);
        file.unwrap_or_else(|_| self.project_dir.join(SCENE_FILE))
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

    pub(crate) fn pointer_in_viewport(&self) -> Vec2 {
        self.ui_mouse_pos - Vec2::new(self.viewport_rect.x, self.viewport_rect.y)
    }

    fn pointer_ray(&self, viewport: Rect) -> Ray {
        let size = Vec2::new(viewport.w, viewport.h);
        self.camera.screen_ray(self.pointer_in_viewport(), size)
    }

    /// What is wrong with the input actions of the scene or of the running game.
    pub fn input_problem(&self) -> Option<String> {
        match &self.play_runtime {
            Some(play) => play.input.problem(),
            None => check_actions(&self.edit_runtime.world).err(),
        }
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
        self.follow_scene();
        self.stream_terrain(false);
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

        self.viewport_rect = vp_rect;
        if let Some(play) = self.play_runtime.as_mut() {
            play.input.viewport_size = Vec2::new(vp_rect.w, vp_rect.h);
        }

        self.ensure_viewport_tex(vp_rect.w as u32, vp_rect.h as u32, format);
        let (_, vp_view, vp_w, vp_h, _) = self.offscreen_viewport.as_ref().unwrap();

        let outlines = if self.mode == EditorMode::Edit {
            let pointer = vp_rect.contains(self.ui_mouse_pos);
            self.outlines(pointer.then(|| self.pointer_ray(vp_rect)))
        } else {
            Vec::new()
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
        let (is_play, runtime) = match self.play_runtime.as_mut() {
            Some(play) => (true, play),
            None => (false, &mut self.edit_runtime),
        };
        runtime.renderer.options.templates = self.mode == EditorMode::Edit;
        let stats = runtime.render_to_target(
            &mut self.ctx,
            vp_view,
            *vp_w,
            *vp_h,
            format,
            cam_override,
            &outlines,
        );
        if is_play || self.show_ui {
            let (w, h) = (*vp_w, *vp_h);
            let game = is_play.then_some(&mut *plugin as &mut dyn GamePlugin);
            let list = runtime.draw_ui(&mut self.ctx, game, w, h);
            runtime
                .renderer
                .render_ui(&self.ctx.gpu, vp_view, w, h, format, &list, None, None);
        }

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
        let record_clicked = ui.button_at(
            Rect::new(mid - 224.0, 7.0, 68.0, 26.0),
            "Record",
            Color::hex(if self.recording { 0xB62324 } else { 0x212832 }),
        );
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
        let scene_clicked = ui.button_at(
            Rect::new(fw - 444.0, 7.0, 60.0, 26.0),
            "Scene",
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
        let mut vp_hovered = ui.viewport_hovered;
        self.draw_joint(&mut ui, vp_rect);
        vp_hovered &= !self.draw_ui_marks(&mut ui, vp_rect);
        self.draw_tool_hint(&mut ui, vp_rect);
        if let Some(play) = &self.play_runtime {
            play.input.draw_panel(&mut ui.draw, vp_rect);
        }
        if scene_clicked {
            self.scene_menu = !self.scene_menu;
            self.discard = false;
        }
        if self.scene_menu {
            // Inside the viewport, because the inspector is drawn later.
            let area = self.draw_scene_menu(
                &mut ui,
                plugin,
                (fw - right_w - 2.0, top_h + 2.0),
                scene_clicked,
            );
            vp_hovered &= !area.contains(self.ui_mouse_pos);
        }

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
            self.text_state.changed = match self.mode {
                EditorMode::Edit => self.own_changes(sel),
                _ => Vec::new(),
            };
            let (text, types) = (&mut self.text_state, &self.ctx.types);
            if let Some(play) = self.play_runtime.as_mut() {
                for cmd in draw_entity_inspector(&mut ui, text, &play.world, types, sel) {
                    if let Some(recorder) = &mut play.recorder {
                        recorder.stop("the inspector changed the game");
                    }
                    let _ = self.play_bus.apply(&mut play.world, types, cmd);
                }
                self.draw_animation(&mut ui, sel);
            } else {
                let world = &self.edit_runtime.world;
                for cmd in draw_entity_inspector(&mut ui, text, world, types, sel) {
                    let result = self.apply(cmd);
                    self.report(result);
                }
                self.draw_animation(&mut ui, sel);
                self.draw_prefab_buttons(&mut ui, sel);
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
        // The end of a long line is cut off, so what matters most comes first.
        let mut x = 10.0;
        let asset_error = self.ctx.asset_error().map(str::to_string);
        for e in asset_error.into_iter().chain(self.input_problem()) {
            ui.draw.text(x, by + 7.0, &e, 1.15, Color::hex(0xFF7B72));
            x += UiDrawList::text_width(&e, 1.15) + 20.0;
        }
        let missing = self.play_runtime.as_ref();
        let missing = missing.map_or(0, |play| play.audio.missing_frames());
        if missing > 0 {
            let note = format!("sound: {missing} frames too late");
            ui.draw.text(x, by + 7.0, &note, 1.15, Color::hex(0xD29922));
            x += UiDrawList::text_width(&note, 1.15) + 20.0;
        }
        if let Some(e) = self.play_runtime.as_ref().and_then(|p| p.problem()) {
            ui.draw.text(x, by + 7.0, e, 1.15, Color::hex(0xFF7B72));
            x += UiDrawList::text_width(e, 1.15) + 20.0;
        }
        let status = format!(
            "{:?} | {}{} | {} | {:.2} ms | chunks {} | quads {} | draws {} | triangles {} | culled {} | lights {}{} | decals {} | undo {}",
            self.mode,
            self.shown_scene(),
            if self.dirty { "*" } else { "" },
            self.last_status,
            stats.cpu_render_ms,
            stats.voxel_chunks,
            stats.voxel_quads,
            stats.mesh_draws,
            stats.triangles,
            stats.culled,
            stats.lights,
            match stats.lights_dropped {
                0 => String::new(),
                more => format!(" and {more} too many"),
            },
            stats.decals,
            self.bus.undo_len()
        );
        ui.draw
            .text(x, by + 7.0, &status, 1.15, Color::hex(0x9FB1C6));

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
        if record_clicked && self.recording {
            if let Some(done) = self.stop_recording() {
                self.last_status = done;
            }
        } else if record_clicked {
            let result = self.start_recording(plugin);
            self.report(result);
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
            } else if self.tool == Tool::Attach {
                if pressed {
                    let result = self.attach_under(ray);
                    self.report(result);
                }
            } else if self.tool != Tool::Select || self.stroke.is_some() {
                let result = self.update_brush(ray, pressed, self.ui_mouse_down);
                self.report(result);
            } else {
                let used = self.edits_ui().then(|| self.drag_ui(pressed));
                let used = used.unwrap_or(Ok(false));
                if pressed && used == Ok(false) {
                    self.select_under(ray);
                }
                self.report(used);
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

        let mut ctx = EngineContext::with_gpu(gpu);
        ctx.use_system_language();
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
            WindowEvent::Focused(focused) => {
                if let Some(play) = state.play_runtime.as_mut() {
                    play.input.set_focused(focused);
                }
            }
            WindowEvent::KeyboardInput { event: kev, .. } => {
                if let PhysicalKey::Code(code) = kev.physical_key {
                    let pressed = kev.state == ElementState::Pressed;
                    // Only text and Undo go on while a key is held.
                    let is_typed = state.text_state.focused_id.is_some();
                    if kev.repeat && !is_typed && state.mode != EditorMode::Edit {
                        return;
                    }
                    state.key(code, pressed, kev.text.as_deref(), self.plugin);
                }
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let dt = now.duration_since(self.last_frame).as_secs_f32();
                self.last_frame = now;
                if let Some(play) = state.play_runtime.as_mut() {
                    // Only a window makes sounds; tools and tests start the game in silence.
                    if !play.audio.is_live() {
                        let result = play.audio.try_start_output();
                        state.last_status = match result {
                            Ok(()) => std::mem::take(&mut state.last_status),
                            Err(e) => format!("No sound: {e}"),
                        };
                    }
                    play.audio.set_paused(state.mode == EditorMode::Paused);
                }
                if state.mode == EditorMode::Play
                    && let Some(play) = state.play_runtime.as_mut()
                {
                    play.advance(&mut state.ctx, self.plugin, dt);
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
