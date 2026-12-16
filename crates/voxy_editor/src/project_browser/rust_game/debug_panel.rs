//! Debug panel rendering and action dispatch for the Rust game window.
//! Split from `debug_view.rs` so orchestration and UI stay within the
//! production line budget.
use super::super::view::{BORDER, MINT, MUTED, PANEL, TEXT};
use super::debug::{
    Breakpoint, DebugCommand, DebugOutput, DebugState, DebugStop, InspectResult, MAX_BREAKPOINTS,
    MAX_THREADS, Watchpoint, bound_text, inspect,
};
use super::{Action, RustGame, cargo};
use egui::{Color32, ComboBox, Key, Rect, RichText, ScrollArea, TextEdit, Ui, UiBuilder, vec2};

pub(super) const PANEL_WIDTH: f32 = 360.;
const ERROR: Color32 = Color32::from_rgb(255, 159, 146);
const BREAKPOINT: Color32 = Color32::from_rgb(255, 121, 108);
const OUTPUT_DISPLAY_CHARS: usize = 4096;

/// Stable id of the breakpoint entry field.
pub(super) fn input_id(editor_id: u64) -> egui::Id {
    egui::Id::new(("rust-debug-breakpoint-input", editor_id))
}

pub(super) fn condition_input_id(editor_id: u64) -> egui::Id {
    egui::Id::new(("rust-debug-condition-input", editor_id))
}

pub(super) fn watch_input_id(editor_id: u64) -> egui::Id {
    egui::Id::new(("rust-debug-watch-input", editor_id))
}

pub(super) fn expr_input_id(editor_id: u64) -> egui::Id {
    egui::Id::new(("rust-debug-expr-input", editor_id))
}

pub(super) fn memory_input_id(editor_id: u64) -> egui::Id {
    egui::Id::new(("rust-debug-memory-input", editor_id))
}

/// True when any debugger text field owns keyboard focus; global editor
/// shortcuts (Delete, Ctrl/Cmd+N, Alt+Up/Down) must not steal those keys.
pub(super) fn panel_input_focused(ui: &Ui, editor_id: u64) -> bool {
    [
        input_id(editor_id),
        condition_input_id(editor_id),
        watch_input_id(editor_id),
        expr_input_id(editor_id),
        memory_input_id(editor_id),
    ]
    .iter()
    .any(|id| ui.memory(|memory| memory.has_focus(*id)))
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
    SelectThread(u32),
    SelectFrame(u32, usize),
    AddWatch,
    RemoveWatch(u64),
    Eval,
    ReadMemory,
}

struct PanelFlags {
    session_active: bool,
    building: bool,
    stopping: bool,
    locked: bool,
    can_start: bool,
    can_inspect: bool,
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

pub(super) fn draw(game: &mut RustGame, ui: &mut Ui, rect: Rect) {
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
        .show(&mut child, |ui| contents(game, ui));
}

fn contents(game: &mut RustGame, ui: &mut Ui) {
    let state = game.debug.state.clone();
    let output = game.debug.output.clone();
    let breakpoints = game.debug.breakpoints.clone();
    let watchpoints = game.debug.watchpoints.clone();
    let inspect = game.debug.inspect.clone();
    let notice = game.debug.notice.clone();
    let input_error = game.debug.input_error.clone();
    let watch_error = game.debug.watch_error.clone();
    let inspect_error = game.debug.inspect_error.clone();
    let stale = game.debug.stale;
    let session_active = game.debug.session_active();
    let stopping = game.debug.stopping_active();
    let building = game.build.as_ref().is_some_and(cargo::Build::is_debug);
    let active_rel = game
        .source
        .as_ref()
        .map(|source| source.active().rel.clone())
        .unwrap_or_default();
    let cursor_line = game.debug.cursor_line.max(1);
    let locked = game.prompt.is_some();
    let flags = PanelFlags {
        session_active,
        building,
        stopping,
        locked,
        can_start: !locked && game.build.is_none() && !session_active && !stopping,
        can_inspect: !locked && session_active && state.is_stopped(),
    };
    let mut action = PanelAction::None;

    ui.set_width((PANEL_WIDTH - 24.).max(120.));
    ui.spacing_mut().item_spacing = vec2(6., 6.);
    panel_header(ui, &state);
    controls(ui, &state, &flags, &mut action);
    if let Some(notice) = &notice {
        ui.label(
            RichText::new(format!("Notice: {notice}"))
                .size(12.)
                .color(ERROR),
        );
    }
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
        stop_section(ui, stop, &watchpoints, flags.can_inspect, &mut action);
    }
    ui.separator();
    breakpoints_section(
        game,
        ui,
        &breakpoints,
        &active_rel,
        cursor_line,
        locked,
        input_error.as_deref(),
        &mut action,
    );
    ui.separator();
    watchpoints_section(
        game,
        ui,
        &watchpoints,
        flags.can_inspect,
        locked,
        watch_error.as_deref(),
        &mut action,
    );
    ui.separator();
    inspect_section(
        game,
        ui,
        inspect.as_ref(),
        flags.can_inspect,
        locked,
        inspect_error.as_deref(),
        &mut action,
    );
    ui.separator();
    output_section(ui, &output);
    if locked {
        action = PanelAction::None;
    }
    apply_action(game, action);
}

fn panel_header(ui: &mut Ui, state: &DebugState) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("DEBUG").size(13.).color(MUTED));
        ui.label(
            RichText::new(state.label())
                .size(13.)
                .color(state_color(state)),
        );
    });
}

fn controls(ui: &mut Ui, state: &DebugState, flags: &PanelFlags, action: &mut PanelAction) {
    let stopped = state.is_stopped();
    let running = state.is_running();
    ui.horizontal_wrapped(|ui| {
        if flags.stopping {
            let _ = debug_button(ui, "Stopping…", false);
        } else if flags.session_active || flags.building {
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

fn stop_section(
    ui: &mut Ui,
    stop: &DebugStop,
    watchpoints: &[Watchpoint],
    can_select: bool,
    action: &mut PanelAction,
) {
    let location = stop
        .location()
        .unwrap_or_else(|| "no project source location".into());
    ui.label(
        RichText::new(format!("Stopped: {} at {location}", stop.reason.label()))
            .size(13.)
            .color(MINT),
    );
    if let Some(error) = &stop.condition_error {
        ui.label(
            RichText::new(format!("Breakpoint condition error: {error}"))
                .size(12.)
                .color(ERROR),
        );
    }
    if let Some(id) = stop.watchpoint {
        let target = watchpoints
            .iter()
            .find(|watchpoint| watchpoint.id == id)
            .map_or_else(|| format!("watchpoint {id}"), Watchpoint::label);
        let value = stop.watch_value.as_deref().unwrap_or("value unavailable");
        ui.label(
            RichText::new(format!("Watchpoint #{id} {target} hit: {value}"))
                .size(12.)
                .color(ERROR),
        );
    }
    if !stop.thread.name.is_empty() {
        ui.label(
            RichText::new(format!(
                "Thread {}: {}",
                stop.thread.id,
                bound_text(&stop.thread.name, 40)
            ))
            .size(12.)
            .color(MUTED),
        );
    }
    threads_section(ui, stop, can_select, action);
    frames_section(ui, stop, can_select, action);
    locals_section(ui, stop);
}

fn threads_section(ui: &mut Ui, stop: &DebugStop, can_select: bool, action: &mut PanelAction) {
    let threads = stop.thread_list();
    if threads.is_empty() {
        return;
    }
    ui.label(
        RichText::new(format!(
            "THREADS {}/{}",
            threads.len().min(MAX_THREADS),
            MAX_THREADS
        ))
        .size(12.)
        .color(MUTED),
    );
    ui.horizontal_wrapped(|ui| {
        for thread in &threads {
            let selected = thread.id == stop.thread.id;
            let name = if thread.name.is_empty() {
                format!("Thread {}", thread.id)
            } else {
                format!("Thread {}: {}", thread.id, bound_text(&thread.name, 24))
            };
            let label = format!("{}{}", if selected { "● " } else { "" }, name);
            let response = ui.selectable_label(
                selected,
                RichText::new(label)
                    .monospace()
                    .size(12.)
                    .color(if selected { MINT } else { TEXT }),
            );
            if response.clicked() && can_select && !selected {
                *action = PanelAction::SelectThread(thread.id);
            }
        }
    });
    if stop.threads_truncated {
        ui.label(
            RichText::new(format!("(first {MAX_THREADS} threads shown)"))
                .size(11.)
                .color(MUTED),
        );
    }
}

fn frames_section(ui: &mut Ui, stop: &DebugStop, can_select: bool, action: &mut PanelAction) {
    ui.label(RichText::new("BACKTRACE").size(12.).color(MUTED));
    if stop.frames.is_empty() {
        ui.label(RichText::new("(no frames)").size(12.).color(MUTED));
    }
    for frame in &stop.frames {
        let location = frame.location().unwrap_or_else(|| "<unknown>".into());
        let selected = frame.index == stop.selected_frame;
        let text = bound_text(
            &format!(
                "{}#{} {}  {}",
                if selected { "▶ " } else { "" },
                frame.index,
                location,
                frame.function
            ),
            84,
        );
        let color = if selected { MINT } else { TEXT };
        let response = ui.selectable_label(
            selected,
            RichText::new(text).monospace().size(12.).color(color),
        );
        if response.clicked() && can_select && !selected {
            *action = PanelAction::SelectFrame(stop.thread.id, frame.index);
        }
    }
    if stop.frames_truncated {
        ui.label(
            RichText::new(format!("(first {} frames shown)", stop.frames.len()))
                .size(11.)
                .color(MUTED),
        );
    }
}

fn locals_section(ui: &mut Ui, stop: &DebugStop) {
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

#[expect(
    clippy::too_many_arguments,
    reason = "panel section needs UI context and current breakpoint state"
)]
fn breakpoints_section(
    game: &mut RustGame,
    ui: &mut Ui,
    breakpoints: &[Breakpoint],
    active_rel: &str,
    cursor_line: u32,
    locked: bool,
    input_error: Option<&str>,
    action: &mut PanelAction,
) {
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
                RichText::new(format!("● {}", bound_text(&breakpoint.describe(), 80)))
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
    let spec = ui.add(
        TextEdit::singleline(&mut game.debug.input)
            .id(input_id(game.editor_id))
            .hint_text("src/main.rs:42")
            .desired_width(190.)
            .char_limit(200)
            .interactive(!locked),
    );
    let spec_enter =
        !locked && spec.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    let condition = ui.add(
        TextEdit::singleline(&mut game.debug.condition_input)
            .id(condition_input_id(game.editor_id))
            .hint_text("Condition (optional), e.g. a > 2")
            .desired_width(250.)
            .char_limit(inspect::MAX_CONDITION_CHARS)
            .interactive(!locked),
    );
    let condition_enter =
        !locked && condition.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    if debug_button(ui, "Add", !locked) || spec_enter || condition_enter {
        *action = PanelAction::AddInput;
    }
    if let Some(error) = input_error {
        ui.label(RichText::new(error).size(12.).color(ERROR));
    }
}

fn watchpoints_section(
    game: &mut RustGame,
    ui: &mut Ui,
    watchpoints: &[Watchpoint],
    can_add: bool,
    locked: bool,
    error: Option<&str>,
    action: &mut PanelAction,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("WATCHPOINTS").size(12.).color(MUTED));
        ui.label(
            RichText::new(format!(
                "{}/{}  (stop first, then watch &var, ptr or 0x address)",
                watchpoints.len(),
                inspect::MAX_WATCHPOINTS
            ))
            .size(11.)
            .color(MUTED),
        );
    });
    if watchpoints.is_empty() {
        ui.label(
            RichText::new("No data watchpoints. Example: &total with size 4.")
                .size(12.)
                .color(MUTED),
        );
    }
    for watchpoint in watchpoints {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("● {}", watchpoint.label()))
                    .monospace()
                    .size(12.)
                    .color(ERROR),
            );
            if debug_button(ui, "Remove", !locked) {
                *action = PanelAction::RemoveWatch(watchpoint.id);
            }
        });
    }
    let field = ui.add(
        TextEdit::singleline(&mut game.debug.watch_input)
            .id(watch_input_id(game.editor_id))
            .hint_text("&total or 0x…")
            .desired_width(170.)
            .char_limit(inspect::MAX_WATCH_TARGET_CHARS)
            .interactive(!locked),
    );
    let enter = !locked && field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    ui.horizontal(|ui| {
        ComboBox::from_id_salt("voxy-debug-watch-size")
            .selected_text(format!("{} B", game.debug.watch_size))
            .width(54.)
            .show_ui(ui, |ui| {
                for size in inspect::WATCH_SIZES {
                    ui.selectable_value(&mut game.debug.watch_size, size, format!("{size} B"));
                }
            });
        if debug_button(ui, "Add watchpoint", can_add) || enter {
            *action = PanelAction::AddWatch;
        }
    });
    if let Some(error) = error {
        ui.label(RichText::new(error).size(12.).color(ERROR));
    }
}

fn inspect_section(
    game: &mut RustGame,
    ui: &mut Ui,
    inspect_result: Option<&InspectResult>,
    can_inspect: bool,
    locked: bool,
    error: Option<&str>,
    action: &mut PanelAction,
) {
    ui.label(RichText::new("EXPRESSION / MEMORY").size(12.).color(MUTED));
    let expr = ui.add(
        TextEdit::singleline(&mut game.debug.expr_input)
            .id(expr_input_id(game.editor_id))
            .hint_text("Expression, e.g. a + 1 or total")
            .desired_width(250.)
            .char_limit(inspect::MAX_EXPRESSION_CHARS)
            .interactive(!locked),
    );
    let expr_enter =
        !locked && expr.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    if debug_button(ui, "Eval", can_inspect) || expr_enter {
        *action = PanelAction::Eval;
    }
    let memory = ui.add(
        TextEdit::singleline(&mut game.debug.memory_input)
            .id(memory_input_id(game.editor_id))
            .hint_text("Memory target, e.g. &total")
            .desired_width(250.)
            .char_limit(inspect::MAX_WATCH_TARGET_CHARS)
            .interactive(!locked),
    );
    let memory_enter =
        !locked && memory.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    if debug_button(ui, "Read 32 B", can_inspect) || memory_enter {
        *action = PanelAction::ReadMemory;
    }
    if let Some(result) = inspect_result {
        for line in result.lines() {
            ui.label(RichText::new(line).monospace().size(12.).color(TEXT));
        }
    }
    if let Some(error) = error {
        ui.label(RichText::new(error).size(12.).color(ERROR));
    } else if inspect_result.is_none() {
        ui.label(
            RichText::new("Stop the debuggee to evaluate expressions or read up to 32 bytes.")
                .size(12.)
                .color(MUTED),
        );
    }
}

fn output_section(ui: &mut Ui, output: &DebugOutput) {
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

fn apply_action(game: &mut RustGame, action: PanelAction) {
    match action {
        PanelAction::None => {}
        PanelAction::Start => {
            if let Err(error) = game.request(Action::Debug) {
                game.report(error.to_string());
            }
        }
        PanelAction::Stop => {
            if game.build.as_ref().is_some_and(cargo::Build::is_debug) {
                if let Some(build) = &game.build {
                    build.cancel();
                }
                game.debug.state = DebugState::Idle;
                game.notify("Cancelling Cargo…");
            } else {
                game.stop_debug();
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
            if !game.debug_command(command) {
                game.report("The debug session is not ready for that command.".into());
            }
        }
        PanelAction::AddCursor => {
            let condition = game.debug.condition_input.clone();
            match game.debug_add_breakpoint_at_cursor_with_condition(Some(condition.as_str())) {
                Ok(_) => {
                    game.debug.condition_input.clear();
                    game.debug.input_error = None;
                }
                Err(error) => game.debug.input_error = Some(error),
            }
        }
        PanelAction::AddInput => {
            let spec = game.debug.input.clone();
            let condition = game.debug.condition_input.clone();
            match game.debug_add_breakpoint_spec_with_condition(&spec, Some(condition.as_str())) {
                Ok(_) => {
                    game.debug.input.clear();
                    game.debug.condition_input.clear();
                    game.debug.input_error = None;
                }
                Err(error) => game.debug.input_error = Some(error),
            }
        }
        PanelAction::Remove(id) => {
            game.debug_remove_breakpoint(id);
        }
        PanelAction::SelectThread(thread_id) => {
            if !game.debug_select_thread(thread_id) {
                game.report("Stop the debuggee before selecting a thread.".into());
            }
        }
        PanelAction::SelectFrame(_thread_id, frame_index) => {
            if !game.debug_select_frame(frame_index) {
                game.report("Stop the debuggee before selecting a frame.".into());
            }
        }
        PanelAction::AddWatch => {
            let target = game.debug.watch_input.clone();
            let size = game.debug.watch_size;
            match game.debug_add_watchpoint(&target, size) {
                Ok(_) => {
                    game.debug.watch_input.clear();
                    game.debug.watch_error = None;
                }
                Err(error) => game.debug.watch_error = Some(error),
            }
        }
        PanelAction::RemoveWatch(id) => {
            game.debug_remove_watchpoint(id);
        }
        PanelAction::Eval => {
            let expression = game.debug.expr_input.clone();
            match game.debug_evaluate(&expression) {
                Ok(()) => game.debug.inspect_error = None,
                Err(error) => game.debug.inspect_error = Some(error),
            }
        }
        PanelAction::ReadMemory => {
            let target = game.debug.memory_input.clone();
            match game.debug_read_memory(&target, inspect::MEMORY_UI_BYTES) {
                Ok(()) => game.debug.inspect_error = None,
                Err(error) => game.debug.inspect_error = Some(error),
            }
        }
    }
}
