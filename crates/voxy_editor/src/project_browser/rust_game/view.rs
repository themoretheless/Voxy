use super::super::view::{self, BG, BORDER, MINT, MUTED, PANEL, TEXT};
use super::{Action, Result, RustGame, Source, code, debug_view, source};
use egui::{
    Align2, Color32, FontId, Key, Modifiers, Rect, RichText, ScrollArea, Sense, TextEdit, Ui,
    UiBuilder, pos2, vec2,
};
use std::time::Duration;

const FILE_LEFT: f32 = 8.;
const FILE_TOP: f32 = 70.;
const FILE_ROW: f32 = 24.;
const FILE_GAP: f32 = 2.;
const FILE_VISIBLE: usize = 4;
const CODE_GAP: f32 = 6.;
const FILE_DELETE: f32 = 22.;
const FILE_CONTROLS: f32 = 110.;
const FILE_CONTROLS_GAP: f32 = 6.;
const NEW_FILE_LABEL: &str = "New file…";
const FILE_ACTIVE: Color32 = Color32::from_rgb(30, 52, 50);
const FILE_DELETE_HOVER: Color32 = Color32::from_rgb(64, 42, 42);
const ERROR: Color32 = Color32::from_rgb(255, 159, 146);

/// Height of the bounded file list above the code editor.
pub(super) fn file_list_height(files: usize) -> f32 {
    let rows = files.clamp(1, FILE_VISIBLE) as f32;
    rows * FILE_ROW + (rows - 1.) * FILE_GAP
}

/// Top edge of the code editor for a project with `files` source files.
pub(super) fn code_top(files: usize) -> f32 {
    FILE_TOP + file_list_height(files) + CODE_GAP
}

pub(super) fn debug_button_rect(window_width: f32) -> Rect {
    Rect::from_min_size(pos2(window_width - 284., 13.), vec2(82., 34.))
}

/// Screen-space rectangle reserved for the bounded file list.
pub(super) fn file_list_area(width: f32, files: usize) -> Rect {
    Rect::from_min_max(
        pos2(FILE_LEFT, FILE_TOP),
        pos2(width - FILE_LEFT, FILE_TOP + file_list_height(files)),
    )
}

fn rows_area(area: Rect) -> Rect {
    Rect::from_min_max(
        area.min,
        pos2(
            (area.right() - FILE_CONTROLS - FILE_CONTROLS_GAP).max(area.left() + 80.),
            area.bottom(),
        ),
    )
}

fn row_rect(area: Rect, index: usize) -> Rect {
    let rows = rows_area(area);
    Rect::from_min_size(
        pos2(
            rows.left(),
            area.top() + index as f32 * (FILE_ROW + FILE_GAP),
        ),
        vec2(rows.width(), FILE_ROW),
    )
}

fn select_rect(row: Rect) -> Rect {
    Rect::from_min_max(row.min, pos2(row.right() - FILE_DELETE, row.bottom()))
}

fn delete_rect(row: Rect) -> Rect {
    Rect::from_min_size(
        pos2(row.right() - FILE_DELETE + 1., row.top() + 3.),
        vec2(FILE_DELETE - 2., row.height() - 6.),
    )
}

/// Selectable portion of a file row for an unscrolled list.
#[cfg(test)]
pub(super) fn file_select_rect(area: Rect, index: usize) -> Rect {
    select_rect(row_rect(area, index))
}

/// Delete affordance rectangle of a file row for an unscrolled list.
#[cfg(test)]
pub(super) fn file_delete_rect(area: Rect, index: usize) -> Rect {
    delete_rect(row_rect(area, index))
}

/// Compact "New file" control at the right of the file list strip.
pub(super) fn new_file_rect(area: Rect) -> Rect {
    Rect::from_min_size(
        pos2(area.right() - FILE_CONTROLS, area.top()),
        vec2(FILE_CONTROLS, FILE_ROW),
    )
}

pub(super) fn file_row_id(editor_id: u64, index: usize) -> egui::Id {
    egui::Id::new(("rust-file-row", editor_id, index))
}

pub(super) fn file_delete_id(editor_id: u64, index: usize) -> egui::Id {
    egui::Id::new(("rust-file-delete", editor_id, index))
}

fn command_key(ui: &Ui, key: Key) -> bool {
    ui.input_mut(|input| input.consume_key(Modifiers::COMMAND, key))
}

fn alt_key(ui: &Ui, key: Key) -> bool {
    ui.input_mut(|input| input.consume_key(Modifiers::ALT, key))
}

fn clipped(ui: &Ui, rect: Rect, text: &str, color: Color32) {
    let p = ui.painter().with_clip_rect(rect);
    view::label(&p, pos2(rect.left(), rect.center().y), 14., text, color);
    ui.interact(
        rect,
        ui.id().with((rect.left().to_bits(), rect.top().to_bits())),
        egui::Sense::hover(),
    )
    .on_hover_text(text);
}

fn paint_file_row(
    ui: &Ui,
    response: egui::Response,
    rect: Rect,
    file: &source::SourceFile,
    active: bool,
    enabled: bool,
) -> egui::Response {
    let dirty = file.dirty();
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!(
            "{} — {}. Click to edit; Alt+Up/Down switches files.",
            file.rel,
            if dirty { "unsaved changes" } else { "saved" }
        ));
    let p = ui.painter();
    if active {
        p.rect_filled(rect, 5, FILE_ACTIVE);
        p.rect_filled(
            Rect::from_min_size(
                pos2(rect.left() + 2., rect.top() + 4.),
                vec2(3., rect.height() - 8.),
            ),
            1,
            MINT,
        );
    } else if response.hovered() && enabled {
        p.rect_filled(rect, 5, PANEL);
    }
    if dirty {
        p.text(
            pos2(rect.left() + 15., rect.center().y),
            Align2::LEFT_CENTER,
            "•",
            FontId::proportional(15.),
            MINT,
        );
    }
    let clip = Rect::from_min_max(
        pos2(rect.left() + 24., rect.top()),
        pos2(rect.right() - FILE_DELETE - 2., rect.bottom()),
    );
    view::label(
        &p.with_clip_rect(clip),
        pos2(rect.left() + 26., rect.center().y),
        13.,
        &file.rel,
        if active { MINT } else { TEXT },
    );
    let label = if dirty {
        format!("{} (unsaved)", file.rel)
    } else {
        file.rel.clone()
    };
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            enabled,
            active,
            label.clone(),
        )
    });
    response
}

fn paint_delete_button(
    ui: &Ui,
    response: egui::Response,
    rect: Rect,
    file: &source::SourceFile,
    enabled: bool,
) -> egui::Response {
    let allowed = file.rel.as_str() != source::MAIN;
    let hover = if allowed {
        format!("Delete {}", file.rel)
    } else {
        "src/main.rs is required and cannot be deleted.".into()
    };
    let response = response
        .on_hover_cursor(if allowed && enabled {
            egui::CursorIcon::PointingHand
        } else {
            egui::CursorIcon::Default
        })
        .on_hover_text(hover);
    let p = ui.painter();
    if allowed && enabled && response.hovered() {
        p.rect_filled(rect, 4, FILE_DELETE_HOVER);
    }
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        "×",
        FontId::proportional(15.),
        if allowed && enabled { MUTED } else { BORDER },
    );
    let label = format!("Delete {}", file.rel);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, allowed && enabled, label.clone())
    });
    response
}

fn compact_button(ui: &mut Ui, rect: Rect, text: &str, tooltip: &str, enabled: bool) -> bool {
    let response = ui
        .add_enabled_ui(enabled, |ui| {
            ui.put(
                rect,
                egui::Button::new(RichText::new(text).size(13.).color(if enabled {
                    TEXT
                } else {
                    MUTED
                }))
                .min_size(rect.size())
                .fill(PANEL)
                .stroke(egui::Stroke::new(1., BORDER))
                .corner_radius(5),
            )
        })
        .inner;
    response
        .on_hover_cursor(if enabled {
            egui::CursorIcon::PointingHand
        } else {
            egui::CursorIcon::Default
        })
        .on_hover_text(tooltip)
        .clicked()
}

#[derive(Default)]
struct FileListAction {
    select: Option<usize>,
    delete: Option<usize>,
    new_file: bool,
}

struct FileListOptions {
    editor_id: u64,
    active: usize,
    reveal: Option<usize>,
    selectable: bool,
    mutations: bool,
}

fn row_action(
    ui: &mut Ui,
    row: Rect,
    file: &source::SourceFile,
    index: usize,
    options: &FileListOptions,
) -> (bool, bool) {
    let row_sense = if options.selectable {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(
        select_rect(row),
        file_row_id(options.editor_id, index),
        row_sense,
    );
    let selected = paint_file_row(
        ui,
        response,
        row,
        file,
        index == options.active,
        options.selectable,
    )
    .clicked();
    let can_delete = file.rel.as_str() != source::MAIN;
    let delete_sense = if options.mutations && can_delete {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(
        delete_rect(row),
        file_delete_id(options.editor_id, index),
        delete_sense,
    );
    let deleted = paint_delete_button(
        ui,
        response,
        delete_rect(row),
        file,
        options.mutations && can_delete,
    )
    .clicked();
    (selected, deleted)
}

fn file_list(
    ui: &mut Ui,
    files: &[source::SourceFile],
    area: Rect,
    options: FileListOptions,
) -> FileListAction {
    let rows = rows_area(area);
    let mut action = FileListAction::default();
    {
        let mut region = ui.new_child(
            UiBuilder::new()
                .id_salt(("rust-files", options.editor_id))
                .max_rect(rows),
        );
        region.set_clip_rect(rows);
        if files.len() <= FILE_VISIBLE {
            for (index, file) in files.iter().enumerate() {
                let row = row_rect(area, index);
                let (selected, deleted) = row_action(&mut region, row, file, index, &options);
                if selected {
                    action.select = Some(index);
                }
                if deleted {
                    action.delete = Some(index);
                }
            }
        } else {
            ScrollArea::vertical()
                .id_salt(("rust-files-scroll", options.editor_id))
                .max_height(area.height())
                .auto_shrink([false, true])
                .content_margin(0.)
                .show(&mut region, |ui| {
                    ui.spacing_mut().item_spacing.y = FILE_GAP;
                    for (index, file) in files.iter().enumerate() {
                        let (_, row) = ui.allocate_space(vec2(ui.available_width(), FILE_ROW));
                        if options.reveal == Some(index) {
                            ui.scroll_to_rect(row, None);
                        }
                        let (selected, deleted) = row_action(ui, row, file, index, &options);
                        if selected {
                            action.select = Some(index);
                        }
                        if deleted {
                            action.delete = Some(index);
                        }
                    }
                });
        }
    }
    if compact_button(
        ui,
        new_file_rect(area),
        NEW_FILE_LABEL,
        "Create a .rs file under src/ (Ctrl/Cmd+N)",
        options.mutations,
    ) {
        action.new_file = true;
    }
    action
}

impl RustGame {
    pub(in crate::project_browser) fn draw(&mut self, ui: &mut Ui) {
        if let Err(e) = self.poll() {
            self.report(e.to_string());
        }
        if self.build.is_some() || self.child.is_some() || self.debug_active() {
            ui.ctx().request_repaint_after(Duration::from_millis(150));
        }
        let r = ui.max_rect();
        ui.painter().rect_filled(r, 0, BG);
        ui.painter().hline(r.x_range(), 60., (1., BORDER));
        view::cube(ui.painter(), pos2(31., 30.), 15., true);
        view::label(ui.painter(), pos2(57., 30.), 21., "Rust game", TEXT);
        let draw = if self.source.is_some() {
            self.editor(ui, r)
        } else {
            self.welcome(ui, r)
        };
        if let Err(e) = draw {
            self.report(e.to_string());
        }
        let status = Rect::from_min_max(pos2(16., r.bottom() - 35.), r.max - vec2(16., 0.));
        ui.painter().hline(r.x_range(), status.top(), (1., BORDER));
        let (text, color) = if let Some(error) = &self.error {
            (error.clone(), Color32::from_rgb(255, 159, 146))
        } else if let Some(started) = self.started {
            (
                format!("{}    {} s", self.message, started.elapsed().as_secs()),
                MINT,
            )
        } else if !self.message.is_empty() {
            (self.message.clone(), MINT)
        } else if let Some(doc) = &self.source {
            (
                format!("{}    /    {}", doc.root.display(), doc.active().rel),
                MUTED,
            )
        } else {
            (
                "Rust and a local copy of Voxy are required to compile a game.".to_owned(),
                MUTED,
            )
        };
        clipped(ui, status, &text, color);
        self.modal(ui);
    }

    fn welcome(&mut self, ui: &mut Ui, rect: Rect) -> Result<()> {
        let w = (rect.width() - 128.).min(762.);
        let x = (rect.width() - w) * 0.5;
        let y = (rect.height() - 412.).max(150.) * 0.5;
        let p = ui.painter().clone();
        let field = |dx, dy, width| Rect::from_min_size(pos2(x + dx, y + dy), vec2(width, 36.));
        if view::button(
            ui,
            Rect::from_min_size(pos2(rect.right() - 130., 13.), vec2(112., 34.)),
            "Projects",
            false,
        ) {
            self.request(Action::Projects)?;
        }
        view::label(&p, pos2(x, y + 26.), 25., "Create a Rust game", TEXT);
        view::label(
            &p,
            pos2(x, y + 63.),
            15.,
            "Start with a moving triangle. Edit its behavior in src/main.rs and debug it in Play.",
            MUTED,
        );
        view::label(&p, pos2(x, y + 111.), 15., "Project folder", TEXT);
        ui.put(
            field(158., 93., w - 158.),
            TextEdit::singleline(&mut self.name)
                .char_limit(120)
                .font(FontId::proportional(16.))
                .margin(vec2(9., 9.)),
        );
        for (row, title, value) in [
            (152., "Location", Some(self.parent.clone())),
            (210., "Voxy sources", self.engine.clone()),
        ] {
            view::label(&p, pos2(x, y + row + 18.), 15., title, TEXT);
            let text = value.as_ref().map_or_else(
                || "Select the Voxy source folder".into(),
                |v| v.display().to_string(),
            );
            clipped(ui, field(158., row, w - 278.), &text, MUTED);
            if view::button(ui, field(w - 108., row, 108.), "Browse…", false)
                && let Some(path) = rfd::FileDialog::new()
                    .set_title(title)
                    .set_directory(value.unwrap_or_else(|| self.parent.clone()))
                    .pick_folder()
            {
                if title == "Location" {
                    self.parent = path;
                } else {
                    source::cargo_manifest(&path)?;
                    self.engine = Some(path);
                }
                self.error = None;
            }
        }
        if view::button(ui, field(w - 184., 276., 184.), "Create Rust game", true) {
            self.create()?;
        }
        p.hline(x..=x + w, y + 339., (1., BORDER));
        view::label(
            &p,
            pos2(x, y + 377.),
            15.,
            "Already have a host-game application?",
            MUTED,
        );
        if view::button(ui, field(w - 184., 359., 184.), "Open Cargo.toml…", false)
            && let Some(path) = rfd::FileDialog::new()
                .set_title("Open a Voxy Rust game")
                .set_directory(&self.parent)
                .add_filter("Cargo.toml", &["toml"])
                .pick_file()
        {
            self.replace(Some(Source::open(&path)?));
        }
        Ok(())
    }

    fn editor(&mut self, ui: &mut Ui, rect: Rect) -> Result<()> {
        let w = rect.width();
        let action = |x, width| Rect::from_min_size(pos2(w - x, 13.), vec2(width, 34.));
        let busy = self.build.is_some();
        let mut save = false;
        let mut request = None;
        let (marker, dirty) = self.header_marker();
        view::label(
            ui.painter(),
            pos2(184., 30.),
            15.,
            &marker,
            if dirty { MINT } else { MUTED },
        );
        if !busy {
            if view::button(ui, action(548., 86.), "Games", false) {
                request = Some(Action::New);
            }
            if view::button(ui, action(454., 82.), "Reload", false) {
                request = Some(Action::Reload);
            }
            let direct = self.prompt.is_none();
            if view::button(ui, action(364., 72.), "Save", false)
                || (direct && command_key(ui, Key::S))
            {
                save = true;
            }
            if view::button(ui, debug_button_rect(w), "Debug", self.debug.open) {
                self.debug_toggle();
            }
            if self.child.is_none() {
                if view::button(ui, action(194., 177.), "Build & open…", true)
                    || (direct && command_key(ui, Key::Enter))
                {
                    request = Some(Action::Build);
                }
            } else {
                clipped(ui, action(173., 156.), "Editor running", MINT);
            }
        } else if view::button(ui, action(194., 177.), "Cancel build", false)
            && let Some(build) = &self.build
        {
            build.cancel();
            self.notify("Cancelling Cargo…");
        }
        let panel_focused =
            ui.memory(|memory| memory.has_focus(debug_view::input_id(self.editor_id)));
        let switch_key = if self.prompt.is_none()
            && !panel_focused
            && self.source.as_ref().is_some_and(|doc| doc.files.len() > 1)
        {
            if alt_key(ui, Key::ArrowDown) {
                Some(true)
            } else if alt_key(ui, Key::ArrowUp) {
                Some(false)
            } else {
                None
            }
        } else {
            None
        };
        let mut new_file_key = false;
        let mut delete_key = None;
        if self.prompt.is_none() && !busy {
            if self.source.is_some() && !panel_focused {
                new_file_key = command_key(ui, Key::N);
            }
            if let Some(doc) = self.source.as_ref() {
                let id = code::text_id(self.editor_id, &doc.active().rel);
                let focused = ui.memory(|memory| memory.has_focus(id));
                if !focused
                    && !panel_focused
                    && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Delete))
                {
                    delete_key = Some(Action::Delete(doc.active_index()));
                }
            }
        }
        let top = self.pane_top(rect, busy);
        self.source_pane(ui, rect, top, busy, save, switch_key)?;
        if self.debug.open && self.source.is_some() {
            let files = self.source.as_ref().map_or(1, |doc| doc.files.len());
            let panel = debug_view::panel_rect(w, files, top);
            self.draw_debug_panel(ui, panel);
        }
        let request = request
            .or(new_file_key.then_some(Action::NewFile))
            .or(delete_key);
        if let Some(action) = request {
            self.request(action)?;
        }
        self.cargo_pane(ui, rect, top, busy);
        Ok(())
    }

    fn header_marker(&self) -> (String, bool) {
        let Some(doc) = self.source.as_ref() else {
            return (String::new(), false);
        };
        let active = doc.active();
        let count = doc.dirty_count();
        let marker = if count == 0 {
            active.rel.clone()
        } else if count == 1 && active.dirty() {
            format!("{}    •    Edited", active.rel)
        } else {
            format!("{}    •    {} unsaved", active.rel, count)
        };
        (marker, count > 0)
    }

    fn pane_top(&self, rect: Rect, busy: bool) -> f32 {
        let h = if self.log.is_empty() && !busy {
            68.
        } else {
            (rect.height() * 0.28).clamp(133., 260.)
        };
        rect.bottom() - 35. - h
    }

    fn source_pane(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        top: f32,
        busy: bool,
        save: bool,
        switch_key: Option<bool>,
    ) -> Result<()> {
        let w = rect.width();
        let selectable = self.prompt.is_none();
        let debug_open = self.debug.open;
        let reveal = self.file_scroll_to.take();
        let actions = {
            let Some(doc) = self.source.as_mut() else {
                return Ok(());
            };
            let list_area = file_list_area(w, doc.files.len());
            let right = if debug_open {
                w - 8. - debug_view::PANEL_WIDTH - 8.
            } else {
                w - 8.
            };
            let code_area =
                Rect::from_min_max(pos2(0., code_top(doc.files.len())), pos2(right, top - 7.));
            let actions = file_list(
                ui,
                &doc.files,
                list_area,
                FileListOptions {
                    editor_id: self.editor_id,
                    active: doc.active_index(),
                    reveal,
                    selectable,
                    mutations: !busy && selectable,
                },
            );
            let active_rel = doc.active().rel.clone();
            let breakpoints: Vec<u32> = self
                .debug
                .breakpoints
                .iter()
                .filter(|breakpoint| breakpoint.rel == active_rel)
                .map(|breakpoint| breakpoint.line)
                .collect();
            let mut region = ui.new_child(UiBuilder::new().id_salt("source").max_rect(code_area));
            region.set_clip_rect(code_area);
            let edit = code::edit(
                &mut region,
                self.editor_id,
                &active_rel,
                &mut doc.active_mut().code,
                !busy && selectable,
                &breakpoints,
            );
            if let Some(line) = edit.cursor_line {
                self.debug.cursor_line = line;
            }
            if edit.changed {
                self.message.clear();
                if self.debug.session_active() {
                    self.debug.stale = true;
                }
            }
            actions
        };
        // Text edits and shortcuts may be queued before a single redraw.
        // Save the edited buffer first, then switch documents so text typed in
        // this frame never lands in the newly selected file.
        if save {
            self.save()?;
        }
        if actions.select.is_some() || switch_key.is_some() {
            let keyboard_switch = actions.select.is_none() && switch_key.is_some();
            let switched = {
                let Some(doc) = self.source.as_mut() else {
                    return Ok(());
                };
                if let Some(index) = actions.select {
                    doc.select(index)
                } else if let Some(forward) = switch_key {
                    doc.step(forward)
                } else {
                    false
                }
            };
            if switched {
                self.message.clear();
                if let Some(doc) = self.source.as_ref() {
                    let id = code::text_id(self.editor_id, &doc.active().rel);
                    ui.memory_mut(|memory| memory.request_focus(id));
                    if keyboard_switch {
                        self.file_scroll_to = Some(doc.active_index());
                    }
                }
            }
        }
        if let Some(index) = actions.delete {
            self.request(Action::Delete(index))?;
        }
        if actions.new_file {
            self.request(Action::NewFile)?;
        }
        Ok(())
    }

    fn cargo_pane(&mut self, ui: &mut Ui, rect: Rect, top: f32, busy: bool) {
        let w = rect.width();
        ui.painter().rect_filled(
            Rect::from_min_max(pos2(0., top), pos2(w, rect.bottom() - 35.)),
            0,
            PANEL,
        );
        view::label(ui.painter(), pos2(18., top + 18.), 14., "CARGO", MUTED);
        if !busy {
            ui.put(
                Rect::from_min_size(pos2(100., top + 5.), vec2(142., 26.)),
                egui::Checkbox::new(&mut self.offline, "Offline build"),
            );
        }
        let log = Rect::from_min_max(pos2(18., top + 34.), pos2(w - 14., rect.bottom() - 42.));
        let mut region = ui.new_child(UiBuilder::new().id_salt("cargo-output").max_rect(log));
        region.set_clip_rect(log);
        let output = if self.log.is_empty() && !busy {
            "Ctrl/Cmd+S  Save     Ctrl/Cmd+Enter  Build & open     Alt+Up/Down  File     F6  Play     F3  Profiler"
        } else {
            self.log.trim_end()
        };
        ScrollArea::both()
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show(&mut region, |ui| {
                ui.label(RichText::new(output).monospace().size(13.).color(TEXT));
            });
    }

    fn modal(&mut self, ui: &Ui) {
        let Some(action) = self.prompt else { return };
        let modal = egui::Modal::new(ui.id().with("rust-action")).show(ui.ctx(), |ui| {
            ui.set_width(475.);
            ui.spacing_mut().item_spacing = vec2(10., 14.);
            if action == Action::NewFile {
                self.new_file_modal(ui);
                return;
            }
            let label = self.action_modal(ui, action);
            let confirm_key = matches!(action, Action::Delete(_))
                && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter));
            ui.horizontal(|ui| {
                if ui.button("Go back").clicked() {
                    self.prompt = None;
                }
                if self.can_save_and_continue(action) && ui.button("Save and continue").clicked() {
                    self.prompt = None;
                    if let Err(e) = self.save_all().and_then(|()| self.apply(action)) {
                        self.report(e.to_string());
                    }
                }
                if (ui.button(label).clicked() || confirm_key)
                    && let Err(e) = self.apply(action)
                {
                    self.report(e.to_string());
                }
            });
        });
        if modal.should_close() {
            self.prompt = None;
        }
    }

    fn can_save_and_continue(&self, action: Action) -> bool {
        self.dirty()
            && self.build.is_none()
            && !matches!(action, Action::Reload | Action::NewFile | Action::Delete(_))
    }

    fn action_modal(&mut self, ui: &mut Ui, action: Action) -> &'static str {
        if action == Action::Build {
            ui.heading("Build and run this Rust game?");
            if let Some(source) = &self.source {
                ui.monospace(source.root.display().to_string());
            }
            ui.label("Cargo can execute build scripts and dependencies with your permissions. Continue only if you trust this project and its dependencies.");
            if !self.offline {
                ui.label("Cargo may download missing dependencies.");
            }
            ui.monospace(
                "cargo build --locked --release --bin host-game\nhost-game --editor project.voxy",
            );
            "Trust, build and open"
        } else if action == Action::Debug {
            ui.heading("Build and debug this Rust game?");
            if let Some(source) = &self.source {
                ui.monospace(source.root.display().to_string());
            }
            ui.label("Cargo can execute build scripts and dependencies with your permissions. Continue only if you trust this project and its dependencies.");
            if !self.offline {
                ui.label("Cargo may download missing dependencies.");
            }
            ui.monospace(
                "cargo build --locked --profile dev --bin host-game\nhost-game --editor project.voxy under LLDB/GDB",
            );
            "Trust, build and debug"
        } else if let Action::Delete(index) = action {
            let file = self
                .source
                .as_ref()
                .and_then(|source| source.files.get(index));
            let rel = file.map_or("source file", |file| file.rel.as_str());
            let dirty = file.is_some_and(source::SourceFile::dirty);
            ui.heading(format!("Delete {rel}?"));
            if dirty {
                ui.label("This file has unsaved changes. Deleting it discards those edits from this window.");
                "Delete anyway"
            } else {
                ui.label("The file will be removed from disk.");
                "Delete file"
            }
        } else if self.build.is_some() {
            ui.heading("Cancel the build and close?");
            "Cancel build and close"
        } else {
            ui.heading(self.unsaved_heading());
            ui.label("Discarding changes removes unsaved edits from this window.");
            "Discard edits"
        }
    }

    fn new_file_modal(&mut self, ui: &mut Ui) {
        ui.heading("New source file");
        ui.label(
            "Enter a relative path under src/ ending in .rs, for example game.rs or player/mod.rs.",
        );
        let submit = ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter));
        let field_id = egui::Id::new(("rust-new-file-name", self.editor_id));
        let edit = ui.add(
            TextEdit::singleline(&mut self.new_file_name)
                .id(field_id)
                .char_limit(240)
                .hint_text("player/mod.rs")
                .desired_width(f32::INFINITY),
        );
        if !edit.has_focus() {
            edit.request_focus();
        }
        if edit.changed() {
            self.new_file_error = None;
        }
        if let Some(error) = &self.new_file_error {
            ui.colored_label(ERROR, error);
        }
        ui.horizontal(|ui| {
            if ui.button("Cancel").clicked() {
                self.prompt = None;
            }
            if ui.button("Create file").clicked() || submit {
                self.confirm_new_file();
            }
        });
    }

    fn confirm_new_file(&mut self) {
        let result: Result<usize> = match self.source.as_mut() {
            Some(source) => source.create_file(&self.new_file_name),
            None => Err("Choose a Rust game.".into()),
        };
        match result {
            Ok(index) => {
                let rel = self
                    .source
                    .as_ref()
                    .map(|source| source.files[index].rel.clone())
                    .unwrap_or_default();
                self.prompt = None;
                self.new_file_name.clear();
                self.new_file_error = None;
                self.file_scroll_to = Some(index);
                self.debug.cursor_line = 1;
                self.mark_debug_stale();
                self.notify(&format!("Created {rel}"));
            }
            Err(error) => self.new_file_error = Some(error.to_string()),
        }
    }
}
