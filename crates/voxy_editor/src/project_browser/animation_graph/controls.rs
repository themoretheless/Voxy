use super::{
    super::view::{self, BG, BORDER, MINT, MUTED, PANEL, TEXT},
    Dialog, Graph, Merge, Selection, canvas, inspector, preview,
};
use egui::{Color32, Key, Modifiers, Rect, ScrollArea, TextEdit, Ui, UiBuilder, pos2, vec2};

mod playback;

impl Graph {
    fn shortcuts(&mut self, ui: &Ui) {
        if self.dialog.is_some() {
            return;
        }
        let key = |k| ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, k));
        if key(Key::S)
            && let Err(e) = self.save(None)
        {
            self.report(e);
        }
        if key(Key::O) {
            self.files();
        }
        if key(Key::W) {
            self.request_close();
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            self.linking = None;
            self.preview = None;
        }
        if ui.ctx().egui_wants_keyboard_input() || self.preview.is_some() {
            return;
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z))
            || key(Key::Y)
        {
            self.history(true);
        } else if key(Key::Z) {
            self.history(false);
        } else if ui.input(|i| i.key_pressed(Key::Delete))
            && let Err(e) = self.remove()
        {
            self.report(e);
        }
    }

    fn files(&mut self) {
        self.dialog = Some(Dialog::Files);
        self.error = None;
        if let Some(file) = &self.file {
            self.path = file.name().to_owned();
        }
    }

    fn title(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        let y = r.top() + 28.;
        view::cube(&p, pos2(28., y), 14., true);
        view::label(&p, pos2(54., y), 20., "Animation", TEXT);
        let path = self
            .file
            .as_ref()
            .map_or("Untitled", crate::motion_file::MachineFile::name);
        let marker = if self.modified() {
            " • Edited"
        } else if self.saved.is_none() {
            " • New"
        } else {
            ""
        };
        let label = format!(
            "{}   /   {}{}",
            canvas::short(&self.project, 22),
            canvas::short(path, 43),
            marker
        );
        let clip = p.with_clip_rect(Rect::from_min_max(
            pos2(151., 0.),
            pos2(r.right() - 196., 56.),
        ));
        view::label(&clip, pos2(157., y), 14., &label, MUTED);
        let action = |x, w| Rect::from_min_size(pos2(r.right() - x, y - 16.), vec2(w, 32.));
        if view::button(ui, action(184., 80.), "Files…", false) {
            self.files();
        }
        if view::button(ui, action(94., 78.), "Save", true)
            && let Err(e) = self.save(None)
        {
            self.report(e);
        }
    }

    fn tools(&mut self, ui: &mut Ui, r: Rect) {
        let button = |ui: &mut Ui, x, w, text, primary| {
            let a = Rect::from_min_size(pos2(x, r.top() + 62.), vec2(w, 31.));
            view::button(ui, a, text, primary)
        };
        if self.preview.is_none() {
            if button(ui, 16., 106., "+ State", false)
                && let Err(e) = self.add_state()
            {
                self.report(e);
            }
            let label = if self.linking.is_some() {
                "Cancel"
            } else {
                "Link"
            };
            if button(ui, 130., 75., label, self.linking.is_some()) && self.linking.take().is_none()
            {
                self.linking = Some(match self.now.selection {
                    Selection::State(i) => i,
                    Selection::Edge(i) => self.now.doc.transitions[i].to,
                });
            }
            if button(ui, 213., 84., "Layout", false) {
                self.layout();
            }
            if button(ui, 305., 72., "Undo", false) {
                self.history(false);
            }
            if button(ui, 385., 72., "Redo", false) {
                self.history(true);
            }
        } else {
            self.playback_tools(ui, r);
        }
        if button(ui, 481., 60., "Fit", false) {
            self.canvas.fit = true;
        }
        if button(ui, 549., 36., "−", false) {
            self.canvas.zoom_by(0.8, egui::Vec2::ZERO);
        }
        if button(ui, 593., 36., "+", false) {
            self.canvas.zoom_by(1.25, egui::Vec2::ZERO);
        }
        view::label(
            ui.painter(),
            pos2(641., r.top() + 77.),
            13.,
            &format!("{:.0}%", 100. * self.canvas.zoom),
            MUTED,
        );
        let active = self.preview.is_some();
        if button(
            ui,
            r.right() - 140.,
            124.,
            if active { "End preview" } else { "Preview" },
            active,
        ) {
            if active {
                self.preview = None;
            } else if let Err(e) = self.start_preview() {
                self.report(e);
            }
        }
    }

    fn status(&self, ui: &Ui, r: Rect) {
        let p = ui.painter();
        let (text, color) = if let Some(error) = &self.error {
            (error.clone(), Color32::from_rgb(255, 176, 139))
        } else if let Some(i) = self.linking {
            (
                format!(
                    "Link from {}    ·    Select a destination state    ·    Esc to cancel",
                    self.now.doc.states[i].name
                ),
                MINT,
            )
        } else if self.preview.is_some() {
            (
                "Preview    ·    Changes to parameters are temporary.    ·    Esc to return"
                    .to_owned(),
                MINT,
            )
        } else {
            let note = if self.message.is_empty() {
                String::new()
            } else {
                format!("{}    ·    ", self.message)
            };
            (
                format!(
                    "{note}Drag states to move    ·    Drag canvas to pan    ·    Scroll to zoom"
                ),
                MUTED,
            )
        };
        let y = r.bottom() - 17.;
        view::label(p, pos2(19., y), 13., &text, color);
        if self.error.is_some() {
            ui.interact(
                Rect::from_min_max(pos2(0., y - 16.), r.max),
                ui.id().with("message"),
                egui::Sense::hover(),
            )
            .on_hover_text(&text);
        }
    }

    pub(in crate::project_browser) fn draw(&mut self, ui: &mut Ui) {
        let r = ui.max_rect();
        if let Some(Merge::Field(id)) = self.merge
            && ui.memory(egui::Memory::focused) != Some(id)
            && ui.ctx().dragged_id() != Some(id)
        {
            self.merge = None;
        }
        let top = r.top() + 104.;
        let bottom = r.bottom() - 34.;
        let split = r.right() - 310.;
        let canvas_rect = Rect::from_min_max(pos2(r.left(), top), pos2(split, bottom));
        let side = Rect::from_min_max(pos2(split, top), pos2(r.right(), bottom));
        let p = ui.painter().clone();
        p.rect_filled(r, 0, BG);
        p.rect_filled(side, 0, PANEL);
        p.hline(r.x_range(), r.top() + 54., (1., BORDER));
        self.tools(ui, r);
        self.advance_preview(ui);
        let mut panel = ui.new_child(
            UiBuilder::new()
                .id_salt("inspector")
                .max_rect(side.shrink(16.)),
        );
        panel.set_clip_rect(side.shrink(8.));
        panel.spacing_mut().item_spacing = vec2(7., 7.);
        let salt = if self.preview.is_some() {
            "parameters"
        } else {
            "properties"
        };
        ScrollArea::vertical()
            .id_salt(salt)
            .auto_shrink([false, false])
            .show(&mut panel, |ui| {
                if self.preview.is_some() {
                    self.preview_inspector(ui);
                } else {
                    inspector::show(self, ui);
                    self.model_menu(ui);
                }
            });
        let mut board = ui.new_child(UiBuilder::new().id_salt("canvas").max_rect(canvas_rect));
        board.set_clip_rect(canvas_rect);
        canvas::draw(self, &mut board, canvas_rect);
        p.vline(split, top..=bottom, (1., BORDER));
        for y in [top, bottom] {
            p.hline(r.x_range(), y, (1., BORDER));
        }
        self.title(ui, r);
        self.shortcuts(ui);
        self.status(ui, r);
        self.modal(ui);
    }

    fn file_options(&mut self, ui: &mut Ui) {
        ui.heading("Project animation files");
        ui.label(
            "Use a path relative to the project. Opening an unused path starts a blank graph.",
        );
        ui.add(
            TextEdit::singleline(&mut self.path)
                .desired_width(435.)
                .char_limit(1024),
        );
        ui.horizontal(|ui| {
            if ui.button("Browse…").clicked()
                && let Some(file) = rfd::FileDialog::new()
                    .set_directory(&self.root)
                    .add_filter("State machine", &["json"])
                    .pick_file()
            {
                match file
                    .strip_prefix(&self.root)
                    .ok()
                    .and_then(std::path::Path::to_str)
                {
                    Some(path) => {
                        self.path = path.replace('\\', "/");
                        self.error = None;
                    }
                    None => self.report("Choose a file inside the project.".into()),
                }
            }
            if ui.button("Open or new").clicked() {
                let path = self.path.clone();
                if self.modified() {
                    self.dialog = Some(Dialog::DiscardFor(path));
                } else if let Err(e) = self.load(&path) {
                    self.report(e);
                }
            }
            if ui.button("Save a copy").clicked() {
                let path = self.path.clone();
                if let Err(e) = self.save(Some(&path)) {
                    self.report(e);
                }
            }
            if ui.button("Cancel").clicked() {
                self.dialog = None;
            }
        });
    }

    fn modal(&mut self, ui: &Ui) {
        let Some(dialog) = self.dialog.clone() else {
            return;
        };
        let modal = egui::Modal::new(ui.id().with("graph-file")).show(ui.ctx(), |ui| {
            ui.set_width(450.);
            ui.spacing_mut().item_spacing = vec2(8., 12.);
            match dialog {
                Dialog::Files => self.file_options(ui),
                Dialog::DiscardFor(ref path) => {
                    ui.heading("Replace your edits?");
                    ui.label(format!(
                        "Opening {} will discard unsaved changes.",
                        canvas::short(path, 64)
                    ));
                    ui.horizontal(|ui| {
                        if ui.button("Keep editing").clicked() {
                            self.dialog = None;
                        }
                        if ui.button("Discard and open").clicked()
                            && let Err(e) = self.load(path)
                        {
                            self.dialog = Some(Dialog::Files);
                            self.report(e);
                        }
                    });
                }
                Dialog::Close => {
                    ui.heading("Save this animation graph?");
                    ui.label("The scene and animation graph are saved separately.");
                    ui.horizontal(|ui| {
                        if ui.button("Save and close").clicked() {
                            match self.save(None) {
                                Ok(()) => self.done = true,
                                Err(e) => self.report(e),
                            }
                        }
                        if ui.button("Keep editing").clicked() {
                            self.dialog = None;
                        }
                        if ui.button("Discard").clicked() {
                            self.done = true;
                        }
                    });
                }
            }
            if let Some(error) = &self.error {
                ui.colored_label(Color32::LIGHT_RED, error);
            }
        });
        if modal.should_close() {
            self.dialog = None;
        }
    }
}
