//! Debugger actions, session wiring and the bounded debug panel for the Rust
//! game workspace. Kept separate from `view.rs` so the editor layout file stays
//! focused on the source/browser chrome.
use super::super::view::{BORDER, MINT, MUTED, PANEL, TEXT};
use super::debug::{
    self, Breakpoint, DebugBackend, DebugCommand, DebugOutput, DebugSession, DebugState, DebugStop,
    LaunchSpec, MAX_BREAKPOINTS,
};
use super::{Action, Result, RustGame, cargo};
use egui::{Color32, Key, Rect, RichText, ScrollArea, TextEdit, Ui, UiBuilder, vec2};
use std::path::PathBuf;

pub(super) const PANEL_WIDTH: f32 = 360.;
const ERROR: Color32 = Color32::from_rgb(255, 159, 146);
const BREAKPOINT: Color32 = Color32::from_rgb(255, 121, 108);
const OUTPUT_DISPLAY_CHARS: usize = 4096;

/// Stable id of the breakpoint entry field so global editor shortcuts can
/// avoid stealing Delete from text input.
pub(super) fn input_id(editor_id: u64) -> egui::Id {
    egui::Id::new(("rust-debug-breakpoint-input", editor_id))
}

/// Screen rectangle of the debug panel for a given window width, file count and
/// cargo-pane top edge. Mirrors the layout in `view::editor`.
pub(super) fn panel_rect(width: f32, files: usize, top: f32) -> Rect {
    Rect::from_min_max(
        egui::pos2(width - 8. - PANEL_WIDTH, super::view::code_top(files)),
        egui::pos2(width - 8., top - 7.),
    )
}

enum PanelAction {
    None,
    Start,
    Stop,
    Continue,
    Pause,
    StepOver,
    StepInto,
    StepOut,
    AddCursor,
    AddInput,
    Remove(u64),
}

struct PanelFlags {
    session_active: bool,
    building: bool,
    locked: bool,
    can_start: bool,
}

fn tail_chars(text: &str, limit: usize) -> &str {
    let count = text.chars().count();
    if count <= limit {
        return text;
    }
    let skip = count - limit;
    let mut index = 0;
    for (seen, (byte, _)) in text.char_indices().enumerate() {
        if seen == skip {
            index = byte;
            break;
        }
    }
    &text[index..]
}

fn debug_button(ui: &mut Ui, text: &str, enabled: bool) -> bool {
    ui.add_enabled(
        enabled,
        egui::Button::new(
            RichText::new(text)
                .size(13.)
                .color(if enabled { TEXT } else { MUTED }),
        )
        .fill(PANEL)
        .stroke(egui::Stroke::new(1., BORDER))
        .corner_radius(5),
    )
    .clicked()
}

fn state_color(state: &DebugState) -> Color32 {
    match state {
        DebugState::Stopped(_) => MINT,
        DebugState::Running | DebugState::Starting => TEXT,
        DebugState::Error(_) | DebugState::Crashed(_) => ERROR,
        _ => MUTED,
    }
}

fn state_label(state: &DebugState) -> String {
    match state {
        DebugState::Idle => "Idle".into(),
        DebugState::Building => "Building debug host-game…".into(),
        DebugState::Starting => "Starting debugger…".into(),
        DebugState::Running => "Running".into(),
        DebugState::Stopped(stop) => match stop.location() {
            Some(location) => format!("{} at {location}", stop.reason.label()),
            None => stop.reason.label().to_owned(),
        },
        DebugState::Crashed(stop) => match stop.location() {
            Some(location) => format!("crashed at {location}"),
            None => "crashed".into(),
        },
        DebugState::Exited { code, success } => {
            let status = code.map_or_else(|| "no status".to_owned(), |code| format!("code {code}"));
            if *success {
                format!("Exited ({status})")
            } else {
                format!("Exited with error ({status})")
            }
        }
        DebugState::Terminated => "Terminated".into(),
        DebugState::Error(error) => format!("Error: {error}"),
    }
}

impl RustGame {
    pub(super) fn debug_session_active(&self) -> bool {
        self.debug.session_active()
    }

    pub(super) fn debug_build_active(&self) -> bool {
        self.build.as_ref().is_some_and(cargo::Build::is_debug)
    }

    pub(super) fn debug_active(&self) -> bool {
        self.debug_session_active() || self.debug_build_active()
    }

    /// Terminates the debuggee (if any) and joins the session worker. Safe to
    /// call from Close/Back/drop paths.
    pub(super) fn stop_debug(&mut self) {
        if let Some(mut session) = self.debug.session.take() {
            let snapshot = session.terminate_and_join();
            self.debug.output = snapshot.output;
            if !matches!(
                self.debug.state,
                DebugState::Exited { .. } | DebugState::Crashed(_)
            ) {
                self.debug.state = DebugState::Terminated;
            }
            self.error = None;
            self.message = "Debug session terminated.".into();
        }
    }

    pub(super) fn debug_build_failed(&mut self, error: &str) {
        self.debug.session = None;
        self.debug.state = DebugState::Error(debug::bound_log(error));
    }

    pub(super) fn debug_toggle(&mut self) {
        if self.debug.open {
            if self.build.as_ref().is_some_and(cargo::Build::is_debug) {
                if let Some(build) = &self.build {
                    build.cancel();
                }
                self.debug.state = DebugState::Idle;
                self.notify("Cancelling Cargo…");
            }
            self.stop_debug();
            self.debug.open = false;
        } else {
            self.debug.open = true;
            self.debug.input_error = None;
            self.notify("Debug panel ready. Add breakpoints, then start debugging.");
        }
    }

    pub(super) fn request_debug(&mut self) -> Result<()> {
        if self.build.is_some() {
            return Err("Wait for the build to finish before debugging.".into());
        }
        if self.child.is_some() {
            return Err("Close the running game editor before debugging.".into());
        }
        if self.debug.session_active() {
            return Err("Stop the current debug session before starting another.".into());
        }
        let source = self.source.as_ref().ok_or("Choose a Rust game.")?;
        if source.dirty() {
            return Err("Save or discard unsaved edits before debugging.".into());
        }
        source.revision()?.check()?;
        self.prompt = Some(Action::Debug);
        Ok(())
    }

    pub(super) fn start_debug_build(&mut self) -> Result<()> {
        if self.build.is_some() || self.child.is_some() || self.debug.session_active() {
            return Err("A Rust game editor, build or debug session is already running.".into());
        }
        let source = self.source.as_ref().ok_or("Choose a Rust game.")?;
        let revision = source.revision()?;
        self.stop_debug();
        self.debug.open = true;
        self.debug.state = DebugState::Building;
        self.debug.stale = false;
        self.debug.output = DebugOutput::default();
        self.debug.input_error = None;
        match cargo::Build::start_debug(revision, self.offline) {
            Ok(build) => self.build = Some(build),
            Err(error) => {
                self.debug.state = DebugState::Error(debug::bound_log(&error));
                return Err(error.into());
            }
        }
        self.started = Some(std::time::Instant::now());
        self.log.clear();
        self.notify("Building debug host-game…");
        Ok(())
    }

    /// Starts a debug session for an already-built program. `backend` is
    /// injected by tests/automation; production selects LLDB or GDB.
    pub(super) fn debug_start_session(
        &mut self,
        spec: LaunchSpec,
        backend: Option<Box<dyn DebugBackend>>,
    ) -> std::result::Result<(), String> {
        self.stop_debug();
        let backend = match backend {
            Some(backend) => backend,
            None => debug::open_backend(&spec.program, &spec.cwd)?,
        };
        let session = DebugSession::start(spec, self.debug.breakpoints.clone(), backend);
        self.debug.session = Some(session);
        self.debug.state = DebugState::Starting;
        self.debug.output = DebugOutput::default();
        self.debug.stale = false;
        self.debug.open = true;
        self.debug.input_error = None;
        self.notify("Debugging host-game…");
        Ok(())
    }

    /// Called when a debug-profile Cargo build completes; verifies the source
    /// revision and launches the built executable under the debugger.
    pub(super) fn finish_debug_build(&mut self, program: PathBuf) -> Result<()> {
        let result = (|| -> std::result::Result<(), String> {
            let source = self.source.as_ref().ok_or("Choose a Rust game.")?;
            source
                .revision()
                .map_err(|error| error.to_string())?
                .check()
                .map_err(|error| error.to_string())?;
            let args = self.debug.launch_args.clone().unwrap_or_else(|| {
                vec![
                    "--editor".into(),
                    source.root.join("project.voxy").display().to_string(),
                ]
            });
            let spec = LaunchSpec {
                program,
                args,
                cwd: source.root.clone(),
                stop_at_entry: self.debug.stop_at_entry,
            };
            self.debug_start_session(spec, None)
        })();
        if let Err(error) = &result {
            self.debug.state = DebugState::Error(debug::bound_log(error));
        }
        result.map_err(Into::into)
    }

    pub(super) fn poll_debug(&mut self) {
        let previous = self.debug.state.clone();
        if let Some(session) = &self.debug.session {
            let snapshot = session.snapshot();
            self.debug.state = snapshot.state;
            self.debug.output = snapshot.output;
            if !snapshot.active
                && let Some(mut session) = self.debug.session.take()
            {
                session.finish();
            }
        }
        if self.debug.state != previous {
            match &self.debug.state {
                DebugState::Running => {
                    self.error = None;
                    self.message = "Debugging host-game…".into();
                }
                DebugState::Stopped(stop) => {
                    self.error = None;
                    self.message = format!("Paused: {}", stop.summary());
                }
                DebugState::Crashed(stop) => {
                    self.error = Some(format!("Debugged game crashed: {}", stop.summary()));
                }
                DebugState::Exited { code, success } => {
                    if *success {
                        self.error = None;
                        self.message = "Debugged game exited.".into();
                    } else {
                        self.error = Some(format!(
                            "Debugged game exited with {}.",
                            code.map_or_else(|| "no status".to_owned(), |c| format!("code {c}"))
                        ));
                    }
                }
                DebugState::Terminated => {
                    self.error = None;
                    self.message = "Debug session terminated.".into();
                }
                DebugState::Error(error) => self.error = Some(error.clone()),
                DebugState::Idle | DebugState::Building | DebugState::Starting => {}
            }
        }
    }

    pub(super) fn debug_add_breakpoint(
        &mut self,
        rel: &str,
        line: u32,
    ) -> std::result::Result<u64, String> {
        let Some(source) = self.source.as_ref() else {
            return Err("Choose a Rust game first.".into());
        };
        let id = self.debug.add_breakpoint(source, rel, line);
        if id.is_ok() {
            self.debug.input_error = None;
        }
        id
    }

    pub(super) fn debug_add_breakpoint_spec(
        &mut self,
        spec: &str,
    ) -> std::result::Result<u64, String> {
        let Some(source) = self.source.as_ref() else {
            return Err("Choose a Rust game first.".into());
        };
        let id = self.debug.add_breakpoint_spec(source, spec);
        if id.is_ok() {
            self.debug.input_error = None;
        }
        id
    }

    pub(super) fn debug_add_breakpoint_at_cursor(&mut self) -> std::result::Result<u64, String> {
        let (rel, line) = match self.source.as_ref() {
            Some(source) => (source.active().rel.clone(), self.debug.cursor_line.max(1)),
            None => return Err("Choose a Rust game first.".into()),
        };
        self.debug_add_breakpoint(&rel, line)
    }

    pub(super) fn debug_remove_breakpoint(&mut self, id: u64) -> bool {
        self.debug.remove_breakpoint(id)
    }

    /// Scriptable command entry used by the panel and tests. Commands that do
    /// not match the current session state are rejected deterministically.
    pub(super) fn debug_command(&mut self, command: DebugCommand) -> bool {
        let Some(session) = &self.debug.session else {
            return false;
        };
        if !session.active() {
            return false;
        }
        let allowed = match command {
            DebugCommand::Continue
            | DebugCommand::StepOver
            | DebugCommand::StepInto
            | DebugCommand::StepOut => self.debug.state.is_stopped(),
            DebugCommand::Pause => self.debug.state.is_running(),
            DebugCommand::Terminate => true,
        };
        if !allowed {
            return false;
        }
        if command == DebugCommand::Terminate {
            self.stop_debug();
            return true;
        }
        session.command(command)
    }

    pub(super) fn revalidate_debug_breakpoints(&mut self) {
        if let Some(source) = &self.source {
            let removed = self.debug.retain_valid_breakpoints(source);
            if removed > 0 {
                self.debug.input_error = Some(format!(
                    "Removed {removed} breakpoint(s) that no longer match a source line."
                ));
            }
        }
    }

    pub(super) fn mark_debug_stale(&mut self) {
        if self.debug.session_active() {
            self.debug.stale = true;
        }
    }

    pub(super) fn draw_debug_panel(&mut self, ui: &mut Ui, rect: Rect) {
        ui.painter().rect_filled(rect, 0, PANEL);
        ui.painter().rect_stroke(
            rect,
            0,
            egui::Stroke::new(1., BORDER),
            egui::StrokeKind::Inside,
        );
        let inner = rect.shrink2(vec2(10., 8.));
        let mut child = ui.new_child(UiBuilder::new().id_salt("debug-panel").max_rect(inner));
        child.set_clip_rect(inner);
        ScrollArea::vertical()
            .id_salt("debug-panel-scroll")
            .auto_shrink([false, false])
            .show(&mut child, |ui| self.debug_panel_contents(ui));
    }

    fn debug_panel_contents(&mut self, ui: &mut Ui) {
        let state = self.debug.state.clone();
        let output = self.debug.output.clone();
        let breakpoints = self.debug.breakpoints.clone();
        let stale = self.debug.stale;
        let session_active = self.debug.session_active();
        let building = self.build.as_ref().is_some_and(cargo::Build::is_debug);
        let active_rel = self
            .source
            .as_ref()
            .map(|source| source.active().rel.clone())
            .unwrap_or_default();
        let cursor_line = self.debug.cursor_line.max(1);
        let locked = self.prompt.is_some();
        let flags = PanelFlags {
            session_active,
            building,
            locked,
            can_start: !locked && self.build.is_none(),
        };
        let mut action = PanelAction::None;

        ui.set_width((PANEL_WIDTH - 24.).max(120.));
        ui.spacing_mut().item_spacing = vec2(6., 6.);
        panel_header(ui, &state);
        panel_controls(ui, &state, &flags, &mut action);
        if stale && session_active {
            ui.label(
                RichText::new(
                    "Source changed since this debug build; stop and start debugging to rebuild.",
                )
                .size(12.)
                .color(ERROR),
            );
        }
        if building {
            ui.label(
                RichText::new("Debug build running; Cargo output appears in the panel below.")
                    .size(12.)
                    .color(MUTED),
            );
        }
        if let Some(stop) = state.stop() {
            panel_stop_section(ui, stop);
        }
        ui.separator();
        self.debug_breakpoints_section(
            ui,
            &breakpoints,
            &active_rel,
            cursor_line,
            locked,
            &mut action,
        );
        ui.separator();
        panel_output_section(ui, &output);
        if !locked {
            self.apply_panel_action(action);
        }
    }

    fn debug_breakpoints_section(
        &mut self,
        ui: &mut Ui,
        breakpoints: &[Breakpoint],
        active_rel: &str,
        cursor_line: u32,
        locked: bool,
        action: &mut PanelAction,
    ) {
        let input_error = self.debug.input_error.clone();
        ui.horizontal(|ui| {
            ui.label(RichText::new("BREAKPOINTS").size(12.).color(MUTED));
            ui.label(
                RichText::new(format!(
                    "{}/{}  (click a line number to add at cursor)",
                    breakpoints.len(),
                    MAX_BREAKPOINTS
                ))
                .size(11.)
                .color(MUTED),
            );
        });
        if breakpoints.is_empty() {
            ui.label(
                RichText::new("No breakpoints. Use the cursor or file:line input below.")
                    .size(12.)
                    .color(MUTED),
            );
        }
        for breakpoint in breakpoints {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("● {}", breakpoint.label()))
                        .monospace()
                        .size(12.)
                        .color(BREAKPOINT),
                );
                if debug_button(ui, "Remove", !locked) {
                    *action = PanelAction::Remove(breakpoint.id);
                }
            });
        }
        ui.label(
            RichText::new(format!("Cursor: {active_rel}:{cursor_line}"))
                .monospace()
                .size(12.)
                .color(MUTED),
        );
        ui.horizontal_wrapped(|ui| {
            if debug_button(ui, "Add at cursor", !locked && !active_rel.is_empty()) {
                *action = PanelAction::AddCursor;
            }
        });
        ui.horizontal(|ui| {
            let field = ui.add(
                TextEdit::singleline(&mut self.debug.input)
                    .id(input_id(self.editor_id))
                    .hint_text("src/main.rs:42")
                    .desired_width(190.)
                    .char_limit(200)
                    .interactive(!locked),
            );
            let enter =
                !locked && field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
            if debug_button(ui, "Add", !locked) || enter {
                *action = PanelAction::AddInput;
            }
        });
        if let Some(error) = &input_error {
            ui.label(RichText::new(error).size(12.).color(ERROR));
        }
    }

    fn apply_panel_action(&mut self, action: PanelAction) {
        match action {
            PanelAction::None => {}
            PanelAction::Start => {
                if let Err(error) = self.request(Action::Debug) {
                    self.report(error.to_string());
                }
            }
            PanelAction::Stop => {
                if self.build.as_ref().is_some_and(cargo::Build::is_debug) {
                    if let Some(build) = &self.build {
                        build.cancel();
                    }
                    self.debug.state = DebugState::Idle;
                    self.notify("Cancelling Cargo…");
                } else {
                    self.stop_debug();
                }
            }
            PanelAction::Continue
            | PanelAction::Pause
            | PanelAction::StepOver
            | PanelAction::StepInto
            | PanelAction::StepOut => {
                let command = match action {
                    PanelAction::Continue => DebugCommand::Continue,
                    PanelAction::Pause => DebugCommand::Pause,
                    PanelAction::StepOver => DebugCommand::StepOver,
                    PanelAction::StepInto => DebugCommand::StepInto,
                    _ => DebugCommand::StepOut,
                };
                if !self.debug_command(command) {
                    self.report("The debug session is not ready for that command.".into());
                }
            }
            PanelAction::AddCursor => {
                if let Err(error) = self.debug_add_breakpoint_at_cursor() {
                    self.debug.input_error = Some(error);
                }
            }
            PanelAction::AddInput => {
                let spec = self.debug.input.clone();
                match self.debug_add_breakpoint_spec(&spec) {
                    Ok(_) => self.debug.input.clear(),
                    Err(error) => self.debug.input_error = Some(error),
                }
            }
            PanelAction::Remove(id) => {
                self.debug_remove_breakpoint(id);
            }
        }
    }
}

fn panel_header(ui: &mut Ui, state: &DebugState) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("DEBUG").size(13.).color(MUTED));
        ui.label(
            RichText::new(state_label(state))
                .size(13.)
                .color(state_color(state)),
        );
    });
}

fn panel_controls(ui: &mut Ui, state: &DebugState, flags: &PanelFlags, action: &mut PanelAction) {
    let stopped = state.is_stopped();
    let running = state.is_running();
    ui.horizontal_wrapped(|ui| {
        if flags.session_active || flags.building {
            if debug_button(ui, "Stop", !flags.locked) {
                *action = PanelAction::Stop;
            }
        } else if debug_button(ui, "Start debugging", flags.can_start) {
            *action = PanelAction::Start;
        }
        if debug_button(
            ui,
            "Continue",
            !flags.locked && flags.session_active && stopped,
        ) {
            *action = PanelAction::Continue;
        }
        if debug_button(
            ui,
            "Pause",
            !flags.locked && flags.session_active && running,
        ) {
            *action = PanelAction::Pause;
        }
        if debug_button(
            ui,
            "Step over",
            !flags.locked && flags.session_active && stopped,
        ) {
            *action = PanelAction::StepOver;
        }
        if debug_button(
            ui,
            "Step into",
            !flags.locked && flags.session_active && stopped,
        ) {
            *action = PanelAction::StepInto;
        }
        if debug_button(
            ui,
            "Step out",
            !flags.locked && flags.session_active && stopped,
        ) {
            *action = PanelAction::StepOut;
        }
    });
}

fn panel_stop_section(ui: &mut Ui, stop: &DebugStop) {
    let location = stop
        .location()
        .unwrap_or_else(|| "no project source location".into());
    ui.label(
        RichText::new(format!("Stopped: {} at {location}", stop.reason.label()))
            .size(13.)
            .color(MINT),
    );
    if !stop.thread.name.is_empty() {
        ui.label(
            RichText::new(format!("Thread {}: {}", stop.thread.id, stop.thread.name))
                .size(12.)
                .color(MUTED),
        );
    }
    ui.label(RichText::new("BACKTRACE").size(12.).color(MUTED));
    if stop.frames.is_empty() {
        ui.label(RichText::new("(no frames)").size(12.).color(MUTED));
    }
    for frame in &stop.frames {
        let location = frame.location().unwrap_or_else(|| "<unknown>".into());
        let color = if frame.index == 0 { MINT } else { TEXT };
        ui.label(
            RichText::new(format!("#{} {}  {}", frame.index, location, frame.function))
                .monospace()
                .size(12.)
                .color(color),
        );
    }
    if stop.frames_truncated {
        ui.label(
            RichText::new(format!("(first {} frames shown)", stop.frames.len()))
                .size(11.)
                .color(MUTED),
        );
    }
    ui.label(RichText::new("LOCALS").size(12.).color(MUTED));
    if stop.locals.is_empty() {
        ui.label(RichText::new("(no locals)").size(12.).color(MUTED));
    }
    for local in &stop.locals {
        let kind = if local.argument { "arg" } else { "let" };
        let type_name = if local.type_name.is_empty() {
            String::new()
        } else {
            format!(": {}", local.type_name)
        };
        ui.label(
            RichText::new(format!(
                "{kind} {}{} = {}",
                local.name, type_name, local.value
            ))
            .monospace()
            .size(12.)
            .color(TEXT),
        );
    }
    if stop.locals_truncated {
        ui.label(
            RichText::new(format!("(first {} values shown)", stop.locals.len()))
                .size(11.)
                .color(MUTED),
        );
    }
}

fn panel_output_section(ui: &mut Ui, output: &DebugOutput) {
    ui.label(RichText::new("OUTPUT").size(12.).color(MUTED));
    let mut any_output = false;
    for (title, text, truncated) in [
        ("stdout", output.stdout.as_str(), output.stdout_truncated),
        ("stderr", output.stderr.as_str(), output.stderr_truncated),
    ] {
        if text.is_empty() && !truncated {
            continue;
        }
        any_output = true;
        ui.label(RichText::new(title).size(11.).color(MUTED));
        let tail = tail_chars(text, OUTPUT_DISPLAY_CHARS);
        ui.label(RichText::new(tail).monospace().size(12.).color(TEXT));
        if truncated || tail.len() < text.len() {
            ui.label(RichText::new("(bounded tail)").size(11.).color(MUTED));
        }
    }
    if !any_output {
        ui.label(
            RichText::new("(no program output yet)")
                .size(12.)
                .color(MUTED),
        );
    }
}

/// Sleep helper for view tests waiting on the session worker.
#[cfg(test)]
pub(super) fn wait_until(mut check: impl FnMut() -> bool) -> bool {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(6);
    while std::time::Instant::now() < deadline {
        if check() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    check()
}
