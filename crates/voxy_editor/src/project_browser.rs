//! Desktop launch surface. The picker and the editor share one native event loop.
use crate::{
    App, editor_component_registry,
    project::{self, Template},
};
use egui::{TextureHandle, TextureOptions, ViewportId};
use egui_wgpu::winit::Painter;
use std::{
    error::Error,
    num::NonZeroU32,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{DeviceEvent, DeviceId, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow},
    window::{Window, WindowId},
};

mod animation_graph;
mod rust_game;
mod view;
use animation_graph::Graph;
pub(crate) use rust_game::RustGame;
type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    Rust,
    Open,
    Browse,
    Create,
}

struct Projects {
    name: String,
    parent: PathBuf,
    selected: usize,
    images: Vec<TextureHandle>,
    error: Option<String>,
}

fn initial_folder() -> Result<PathBuf> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute() && dir.is_dir());
    if let Some(home) = home {
        let docs = home.join("Documents");
        return Ok(if docs.is_dir() { docs } else { home });
    }
    Ok(std::env::current_dir()?)
}

fn target(parent: &Path, name: &str) -> Result<PathBuf> {
    let base = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let device = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|prefix| {
            base.strip_prefix(prefix)
                .is_some_and(|n| matches!(n.as_bytes(), [b'1'..=b'9']))
        });
    if name.is_empty()
        || name != name.trim()
        || name.ends_with('.')
        || name.len() > 240
        || name.chars().any(char::is_control)
        || name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        || device
    {
        return Err("Choose a project name that is valid as a folder name.".into());
    }
    let destination = parent.join(name);
    if destination.try_exists()? {
        return Err("That folder already exists. Choose a different name or location.".into());
    }
    Ok(destination)
}

impl Projects {
    fn new(ctx: &egui::Context) -> Result<Self> {
        let mut images = Vec::new();
        for (name, bytes) in [
            (
                "sky-relay",
                &include_bytes!("project_browser/sky-relay.png")[..],
            ),
            (
                "river-run",
                &include_bytes!("project_browser/river-run.png")[..],
            ),
            (
                "atelier",
                &include_bytes!("project_browser/atelier.png")[..],
            ),
        ] {
            let img = image::load_from_memory(bytes)?.into_rgba8();
            let pixels = egui::ColorImage::from_rgba_unmultiplied(
                [img.width() as usize, img.height() as usize],
                &img,
            );
            images.push(ctx.load_texture(name, pixels, TextureOptions::LINEAR));
        }
        Ok(Self {
            name: "My Game".into(),
            parent: initial_folder()?,
            selected: 0,
            images,
            error: None,
        })
    }

    fn select(&mut self, id: usize) {
        if self.name == "My Game" || Template::ALL.iter().any(|t| t.title() == self.name) {
            self.name = if id == 0 {
                "My Game"
            } else {
                Template::ALL[id - 1].title()
            }
            .into();
        }
        self.selected = id;
        self.error = None;
    }

    fn apply(&mut self, choice: Choice) -> Result<Option<PathBuf>> {
        self.error = None;
        match choice {
            Choice::Rust => Ok(None),
            Choice::Open => Ok(rfd::FileDialog::new()
                .set_title("Open Voxy project")
                .add_filter("Voxy project", &["voxy"])
                .set_directory(&self.parent)
                .pick_file()),
            Choice::Browse => {
                if let Some(dir) = rfd::FileDialog::new()
                    .set_title("Choose parent folder")
                    .set_directory(&self.parent)
                    .pick_folder()
                {
                    self.parent = dir;
                }
                Ok(None)
            }
            Choice::Create => {
                let path = target(&self.parent, &self.name)?;
                Ok(Some(if self.selected == 0 {
                    project::create(&path, &self.name)?
                } else {
                    Template::ALL[self.selected - 1].create(&path, &self.name)?
                }))
            }
        }
    }
}

enum Screen {
    Projects(Projects),
    Animation(Box<Graph>),
    Rust(Box<RustGame>),
}

struct Browser {
    window: Arc<Window>,
    input: egui_winit::State,
    painter: Painter,
    screen: Screen,
    capture: Option<PathBuf>,
    sent: bool,
    close_requested: bool,
    created: Instant,
    repaint: Option<Instant>,
}

impl Browser {
    fn new(
        events: &ActiveEventLoop,
        capture: Option<PathBuf>,
        screen: Option<Screen>,
    ) -> Result<Self> {
        let (title, size, min_width) = match &screen {
            Some(Screen::Animation(_)) => ("Voxy Animation", LogicalSize::new(1120., 720.), 840.),
            Some(Screen::Rust(_)) => ("Voxy Rust", LogicalSize::new(1120., 720.), 840.),
            _ => ("Voxy Projects", LogicalSize::new(976., 650.), 800.),
        };
        let window = Arc::new(
            events.create_window(
                Window::default_attributes()
                    .with_visible(false)
                    .with_title(title)
                    .with_inner_size(size)
                    .with_min_inner_size(LogicalSize::new(min_width, 590.)),
            )?,
        );
        voxy_player::desktop::placement::place_hidden(&window)?;
        let context = egui::Context::default();
        context.set_visuals(egui::Visuals::dark());
        if screen.is_some() {
            context.global_style_mut(|style| {
                style.visuals.widgets.noninteractive.fg_stroke.color = view::TEXT;
                style.visuals.widgets.inactive.fg_stroke.color = view::TEXT;
                style.visuals.widgets.inactive.weak_bg_fill = egui::Color32::from_rgb(54, 63, 74);
                style.visuals.weak_text_color = Some(view::MUTED);
            });
        }
        let mut screen = match screen {
            Some(screen) => screen,
            None => Screen::Projects(Projects::new(&context)?),
        };
        let input = egui_winit::State::new(
            context.clone(),
            ViewportId::ROOT,
            events,
            Some(window.scale_factor() as f32),
            Some(winit::window::Theme::Dark),
            None,
        );
        let mut painter = pollster::block_on(Painter::new(
            context,
            egui_wgpu::WgpuConfiguration::default(),
            false,
            egui_wgpu::RendererOptions::default(),
        ));
        pollster::block_on(painter.set_window(ViewportId::ROOT, Some(Arc::clone(&window))))?;
        if let Screen::Animation(graph) = &mut screen {
            graph.attach(painter.render_state(), capture.is_some())?;
        }
        voxy_player::desktop::placement::show(&window)?;
        window.request_redraw();
        Ok(Self {
            window,
            input,
            painter,
            screen,
            capture,
            sent: false,
            close_requested: false,
            created: Instant::now(),
            repaint: None,
        })
    }

    fn draw(&mut self) -> Result<Option<Choice>> {
        let input = self.input.take_egui_input(&self.window);
        let context = self.input.egui_ctx().clone();
        let mut choice = None;
        let mut output = context.run_ui(input, |ui| match &mut self.screen {
            Screen::Projects(projects) => choice = view::draw(projects, ui).or(choice),
            Screen::Animation(graph) => graph.draw(ui),
            Screen::Rust(game) => game.draw(ui),
        });
        self.input
            .handle_platform_output(&self.window, output.platform_output);
        let shapes = context.tessellate(output.shapes, output.pixels_per_point);
        // The first frame may still be acquiring a newly mapped surface.
        // Request a readback only after an ordinary frame has run.
        let capture = if self.capture.is_some() && self.sent {
            vec![egui::UserData::default()]
        } else {
            Vec::new()
        };
        self.painter.paint_and_update_textures(
            ViewportId::ROOT,
            output.pixels_per_point,
            [0.01, 0.01, 0.01, 1.],
            &shapes,
            &mut output.textures_delta,
            capture,
            &self.window,
        );
        if let Some(path) = &self.capture {
            if self.sent {
                let state = self
                    .painter
                    .render_state()
                    .ok_or("no project browser renderer")?;
                if !matches!(
                    state.target_format,
                    wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Bgra8Unorm
                ) {
                    return Err(
                        format!("unsupported capture format {:?}", state.target_format).into(),
                    );
                }
                state.device.poll(wgpu::PollType::Wait {
                    submission_index: None,
                    timeout: Some(Duration::from_secs(10)),
                })?;
                let mut events = Vec::new();
                self.painter.handle_screenshots(&mut events);
                for event in events {
                    if let egui::Event::Screenshot { image, .. } = event {
                        save_capture(path, &image)?;
                        self.capture = None;
                        return Ok(None);
                    }
                }
            }
            self.sent = true;
            self.window.request_redraw();
        }
        self.repaint = output
            .viewport_output
            .get(&ViewportId::ROOT)
            .and_then(|v| Instant::now().checked_add(v.repaint_delay));
        Ok(choice)
    }

    fn event(&mut self, events: &ActiveEventLoop, event: WindowEvent) -> Result<Option<App>> {
        if let WindowEvent::DroppedFile(path) = &event
            && matches!(self.screen, Screen::Projects(_))
        {
            return self.launch(events, path).map(Some);
        }
        let response = self.input.on_window_event(&self.window, &event);
        if response.repaint {
            self.window.request_redraw();
        }
        match event {
            WindowEvent::CloseRequested if matches!(self.screen, Screen::Projects(_)) => {
                events.exit();
            }
            WindowEvent::CloseRequested => {
                self.close_requested = true;
                self.window.request_redraw();
            }
            WindowEvent::Resized(size) => {
                if let (Some(w), Some(h)) =
                    (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
                {
                    self.painter.on_window_resized(ViewportId::ROOT, w, h);
                }
            }
            WindowEvent::RedrawRequested => {
                let choice = self.draw()?;
                if std::mem::take(&mut self.close_requested) {
                    // All keystrokes preceding the window close now belong to
                    // the document and participate in its unsaved-change check.
                    match &mut self.screen {
                        Screen::Animation(graph) => graph.request_close(),
                        Screen::Rust(game) => game.request_close(),
                        Screen::Projects(_) => events.exit(),
                    }
                    self.window.request_redraw();
                }
                if (self.sent && self.capture.is_none())
                    || matches!(&self.screen,Screen::Animation(g) if g.done)
                    || matches!(&self.screen, Screen::Rust(game) if game.finished())
                {
                    events.exit();
                } else if matches!(&self.screen, Screen::Rust(game) if game.back) {
                    self.screen = Screen::Projects(Projects::new(self.input.egui_ctx())?);
                    self.window.set_title("Voxy Projects");
                    self.window.request_redraw();
                } else if choice == Some(Choice::Rust) && self.capture.is_none() {
                    self.screen = Screen::Rust(Box::new(RustGame::new(None)?));
                    self.window.set_title("Voxy Rust");
                    self.window.request_redraw();
                } else if let Screen::Projects(projects) = &mut self.screen
                    && let Some(choice) = choice
                    && self.capture.is_none()
                {
                    if let Some(path) = projects.apply(choice)? {
                        return self.launch(events, &path).map(Some);
                    }
                    self.window.request_redraw();
                }
            }
            _ => {}
        }
        Ok(None)
    }

    fn launch(&self, events: &ActiveEventLoop, path: &Path) -> Result<App> {
        let mut app =
            App::from_project_with_model_package(path, editor_component_registry()?, None)?;
        let editor = std::env::current_exe()?;
        let player = editor.with_file_name(format!("voxy_game{}", std::env::consts::EXE_SUFFIX));
        app.build.player = Some(if player.is_file() { player } else { editor });
        if let Err(error) = app.initialize(events) {
            app.stop_workers()?;
            return Err(error);
        }
        Ok(app)
    }
}

fn save_capture(path: &Path, image: &egui::ColorImage) -> Result<()> {
    use image::ImageEncoder;
    let mut png = Vec::new();
    let pixels: Vec<u8> = image
        .pixels
        .iter()
        .flat_map(egui::Color32::to_array)
        .collect();
    image::codecs::png::PngEncoder::new(&mut png).write_image(
        &pixels,
        image.width() as u32,
        image.height() as u32,
        image::ColorType::Rgba8.into(),
    )?;
    voxy_assets::save_atomic_file(path, &png, 64 * 1024 * 1024)?;
    Ok(())
}

#[derive(Default)]
struct Desktop {
    screen: Option<Screen>,
    browser: Option<Browser>,
    editor: Option<Box<App>>,
    capture: Option<PathBuf>,
    error: Option<String>,
}

impl ApplicationHandler for Desktop {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if let Some(editor) = &mut self.editor {
            editor.resumed(events);
        } else if self.browser.is_none() {
            match Browser::new(events, self.capture.clone(), self.screen.take()) {
                Ok(browser) => self.browser = Some(browser),
                Err(error) => {
                    self.error = Some(error.to_string());
                    events.exit();
                }
            }
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if let Some(editor) = &mut self.editor {
            if editor.window.as_ref().is_some_and(|w| w.id() == id) {
                editor.window_event(events, id, event);
            }
        } else if let Some(browser) = &mut self.browser {
            if let Err(error) = voxy_player::desktop::placement::on_event(&browser.window, &event) {
                self.error = Some(error);
                events.exit();
                return;
            }
            match browser.event(events, event) {
                Ok(Some(app)) => {
                    self.editor = Some(Box::new(app));
                    self.browser = None;
                }
                Ok(None) => {}
                Err(error) if self.capture.is_some() => {
                    self.error = Some(error.to_string());
                    events.exit();
                }
                Err(error) => {
                    match &mut browser.screen {
                        Screen::Projects(projects) => projects.error = Some(error.to_string()),
                        Screen::Animation(graph) => graph.report(error.to_string()),
                        Screen::Rust(game) => game.report(error.to_string()),
                    }
                    browser.window.request_redraw();
                }
            }
        }
    }

    fn device_event(&mut self, events: &ActiveEventLoop, id: DeviceId, event: DeviceEvent) {
        if let Some(editor) = &mut self.editor {
            editor.device_event(events, id, event);
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        if let Some(editor) = &mut self.editor {
            editor.about_to_wait(events);
        } else if let Some(browser) = &mut self.browser {
            if browser.capture.is_some() {
                if browser.created.elapsed() > Duration::from_secs(30) {
                    self.error = Some("project browser capture timed out".into());
                    events.exit();
                }
                events.set_control_flow(ControlFlow::Poll);
                browser.window.request_redraw();
            } else if let Some(at) = browser.repaint {
                if at <= Instant::now() {
                    browser.window.request_redraw();
                    browser.repaint = None;
                } else {
                    events.set_control_flow(ControlFlow::WaitUntil(at));
                }
            } else {
                events.set_control_flow(ControlFlow::Wait);
            }
        }
    }
}

/// Start the native project chooser and continue into the selected editor on
/// the same event loop. Supplying a PNG path captures the chooser and exits.
/// # Errors
/// Reports initialization, capture and editor shutdown failures.
pub fn run_project_browser(capture: Option<PathBuf>) -> Result<()> {
    run_desktop(capture, None)
}

/// Open the project's native animation state machine editor. Capturing renders
/// the initial window once and exits without creating or updating a graph.
/// # Errors
/// Reports project, window, rendering or capture errors.
pub fn run_animation_graph(
    path: &Path,
    file: Option<&str>,
    preview: Option<&str>,
    capture: Option<PathBuf>,
) -> Result<()> {
    let project = project::open_for_editor(path, &editor_component_registry()?)?;
    let graph = Graph::new(project, file, preview)?;
    run_desktop(capture, Some(Screen::Animation(Box::new(graph))))
}

/// Open the native Rust game workspace. A project can be reviewed or
/// captured without invoking Cargo or launching project code.
/// # Errors
/// Reports invalid source files, native window or capture failures.
pub fn run_rust_game_workspace(path: Option<&Path>, capture: Option<PathBuf>) -> Result<()> {
    run_desktop(capture, Some(Screen::Rust(Box::new(RustGame::new(path)?))))
}

fn run_desktop(capture: Option<PathBuf>, screen: Option<Screen>) -> Result<()> {
    let mut desktop = Desktop {
        screen,
        capture,
        ..Desktop::default()
    };
    let result = voxy_player::desktop::event_loop()?.run_app(&mut desktop);
    if let Some(mut editor) = desktop.editor {
        editor.stop_workers()?;
        desktop.error = editor.error.take();
    }
    result?;
    if let Some(error) = desktop.error {
        return Err(error.into());
    }
    if desktop.browser.is_some_and(|b| b.capture.is_some()) {
        return Err("project browser closed before capture".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2};

    #[test]
    fn rejects_nonportable_names_and_existing_destinations() {
        let parent = Path::new(env!("CARGO_MANIFEST_DIR"));
        for name in [
            "",
            ".",
            "..",
            "../game",
            "a/b",
            "a\\b",
            "a:b",
            "game\u{1}",
            "NUL.txt",
            "prn",
            "com1",
            "LPT9.dat",
            " game",
            "game.",
            "foo?",
            "src",
            "Cargo.toml",
        ] {
            assert!(target(parent, name).is_err(), "{name:?} accepted");
        }
        let name = "Пример 01";
        assert_eq!(target(parent, name).unwrap(), parent.join(name));
    }

    fn frame(ctx: &egui::Context, projects: &mut Projects, events: Vec<Event>) -> Option<Choice> {
        let mut choice = None;
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_max(Pos2::ZERO, pos2(976., 650.))),
            events,
            ..Default::default()
        };
        // Pointer-only test. A real painter consumes these uploads on every frame.
        let mut output = ctx.run_ui(raw, |ui| choice = view::draw(projects, ui).or(choice));
        output.textures_delta.clear();
        choice
    }

    fn click(ctx: &egui::Context, projects: &mut Projects, pos: Pos2) -> Option<Choice> {
        let edge = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(ctx, projects, vec![Event::PointerMoved(pos)]);
        frame(ctx, projects, vec![edge(true)]);
        frame(ctx, projects, vec![edge(false)])
    }

    #[test]
    fn real_pointer_edges_select_cards_and_dispatch_distinct_actions() {
        let ctx = egui::Context::default();
        let mut projects = Projects::new(&ctx).unwrap();
        frame(&ctx, &mut projects, Vec::new());
        for (id, name) in [
            (1, "Sky Relay"),
            (2, "River Run"),
            (3, "Atelier"),
            (0, "My Game"),
        ] {
            assert_eq!(
                click(&ctx, &mut projects, pos2(145. + id as f32 * 227., 300.)),
                None
            );
            assert_eq!(projects.selected, id);
            assert_eq!(projects.name, name);
        }
        projects.name = "Custom game".into();
        click(&ctx, &mut projects, pos2(378., 287.));
        assert_eq!(projects.name, "Custom game");
        assert_eq!(
            click(&ctx, &mut projects, pos2(713., 57.)),
            Some(Choice::Rust)
        );
        assert_eq!(
            click(&ctx, &mut projects, pos2(861., 57.)),
            Some(Choice::Open)
        );
        assert_eq!(
            click(&ctx, &mut projects, pos2(883., 455.)),
            Some(Choice::Browse)
        );
        assert_eq!(
            click(&ctx, &mut projects, pos2(853., 543.)),
            Some(Choice::Create)
        );
    }
}
