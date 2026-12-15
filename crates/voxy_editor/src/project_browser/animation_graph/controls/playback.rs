use super::{BG, BORDER, Graph, MINT, MUTED, Rect, TEXT, Ui, canvas, pos2, preview, vec2, view};
use egui::{ComboBox, DragValue, Sense};
use voxy_animation::ParamValue;

impl Graph {
    pub(super) fn model_menu(&mut self, ui: &mut Ui) {
        ui.separator();
        ui.strong("Preview source");
        let selected = self
            .model_index
            .checked_sub(1)
            .and_then(|n| self.sources.get(n))
            .map_or("Timing · 1 s per state", |(name, _)| name.as_str());
        ComboBox::from_id_salt("model")
            .selected_text(canvas::short(selected, 26))
            .width(250.)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.model_index, 0, "Timing · 1 s per state");
                for (i, (name, source)) in self.sources.iter().enumerate() {
                    ui.selectable_value(&mut self.model_index, i + 1, canvas::short(name, 28))
                        .on_hover_text(source.as_str());
                }
            });
        if self.sources.is_empty() {
            ui.colored_label(
                MUTED,
                "Import an animated glTF or GLB and reopen the graph to preview a rig.",
            );
        }
    }

    pub(in crate::project_browser::animation_graph) fn start_preview(
        &mut self,
    ) -> Result<(), String> {
        let asset = self
            .model_index
            .checked_sub(1)
            .and_then(|i| self.sources.get(i))
            .map(|(_, source)| preview::load_model(&self.root, source))
            .transpose()?;
        let model = asset.as_ref().and_then(|a| a.animated.clone());
        let mut session = preview::Preview::new(&self.now.doc, model)?;
        if let (Some(a), Some(gpu), Some(m)) =
            (asset.as_ref(), self.gpu.as_ref(), session.model.as_ref())
            && !m.has_morph()
            && gpu
                .adapter
                .get_downlevel_capabilities()
                .flags
                .contains(wgpu::DownlevelFlags::VIEW_FORMATS)
        {
            session.view = Some(Box::new(
                super::super::model_view::ModelView::new(gpu.clone(), a, m)
                    .map_err(|e| e.to_string())?,
            ));
        }
        self.linking = None;
        self.error = None;
        self.preview = Some(session);
        self.canvas.fit = true;
        Ok(())
    }

    pub(super) fn advance_preview(&mut self, ui: &Ui) {
        if let Some(p) = self.preview.as_mut()
            && p.running
            && self.dialog.is_none()
            && !ui.is_sizing_pass()
        {
            let dt = ui.input(|i| i.stable_dt.clamp(0., 0.1));
            if let Err(e) = p.tick(f64::from(dt)) {
                p.running = false;
                self.report(e);
            } else {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(16));
            }
        }
    }

    pub(super) fn playback_tools(&mut self, ui: &mut Ui, r: Rect) {
        let Some(p) = &mut self.preview else {
            return;
        };
        let button = |ui: &mut Ui, x, text| {
            let rect = Rect::from_min_size(pos2(x, r.top() + 62.), vec2(86., 31.));
            view::button(ui, rect, text, false)
        };
        if button(ui, 16., if p.running { "Pause" } else { "Resume" }) {
            p.running = !p.running;
        }
        if button(ui, 110., "Step") {
            p.running = false;
            if let Err(e) = p.tick(1. / 60.) {
                self.error = Some(e);
            }
        }
        if button(ui, 204., "Reset") {
            match preview::Preview::new(&self.now.doc, p.model.clone()) {
                Ok(mut reset) => {
                    reset.view = p.view.take();
                    reset.angle = p.angle;
                    reset.rig_only = p.rig_only;
                    *p = reset;
                }
                Err(e) => self.error = Some(e),
            }
        }
        view::label(
            ui.painter(),
            pos2(305., r.top() + 77.),
            13.,
            &format!("{} ticks", p.samples),
            MUTED,
        );
    }

    pub(super) fn preview_inspector(&mut self, ui: &mut Ui) {
        let Some(p) = &mut self.preview else {
            return;
        };
        ui.heading("Live preview");
        if let Some(status) = p.status() {
            let name = |id: voxy_animation::StateId| {
                canvas::short(&self.now.doc.states[usize::from(id.0)].name, 18)
            };
            let text = if let Some(id) = status.fading_from {
                format!(
                    "{} to {}  ·  {:.0}%",
                    name(id),
                    name(status.current),
                    100. * status.weight
                )
            } else {
                name(status.current)
            };
            ui.colored_label(MINT, text);
        }
        if p.model.is_some() {
            pose(ui, p);
        } else {
            ui.colored_label(MUTED, "Timing only · 1 s loop per state");
        }
        ui.separator();
        ui.strong("Parameters");
        if p.params.is_empty() {
            ui.colored_label(MUTED, "No parameter inputs in this graph.");
        }
        for n in 0..p.params.len() {
            let (label, id) = &p.params[n];
            let id = *id;
            let Some(mut value) = p.param(id) else {
                continue;
            };
            ui.push_id(n, |ui| {
                ui.horizontal(|ui| {
                    ui.label(canvas::short(label, 19)).on_hover_text(label);
                    match &mut value {
                        ParamValue::Float(x) => {
                            ui.add(DragValue::new(x).speed(0.01));
                        }
                        ParamValue::Int(x) => {
                            ui.add(DragValue::new(x));
                        }
                        ParamValue::Bool(x) => {
                            ui.checkbox(x, "On");
                        }
                        ParamValue::Vec3(_) => {}
                    }
                });
            });
            if p.param(id) != Some(value)
                && let Err(e) = p.set(id, value)
            {
                self.error = Some(e);
            }
        }
        ui.add_space(9.);
        ui.label("Drag a number or click to type it. A trigger turns off when consumed.");
        if let Some(m) = &p.model {
            ui.separator();
            ui.strong("Clip indices");
            for (i, clip) in m.animations.iter().enumerate() {
                ui.label(format!(
                    "{i}   {}   ·   {:.2} s",
                    canvas::short(clip.name(), 24),
                    clip.duration()
                ));
            }
        }
    }
}

fn pose(ui: &mut Ui, p: &mut preview::Preview) {
    let Some(m) = &p.model else {
        return;
    };
    let (r, hit) = ui.allocate_exact_size(vec2(ui.available_width(), 195.), Sense::drag());
    let painter = ui.painter_at(r);
    painter.rect_filled(r, 8, BG);
    painter.rect_stroke(r, 8, (1., BORDER), egui::StrokeKind::Inside);
    p.angle += hit.drag_delta().x * 0.01;
    if let Some(view) = &mut p.view {
        ui.checkbox(&mut p.rig_only, "Skeleton only");
        if !p.rig_only && p.samples != 0 {
            match view.draw(p.angle) {
                Ok(image) => painter.image(
                    image,
                    r,
                    Rect::from_min_max(egui::Pos2::ZERO, pos2(1., 1.)),
                    egui::Color32::WHITE,
                ),
                Err(error) => {
                    ui.colored_label(egui::Color32::LIGHT_RED, error.to_string());
                    return;
                }
            };
            view::label(
                &painter,
                pos2(r.left() + 10., r.bottom() - 12.),
                11.,
                "Drag to orbit",
                MUTED,
            );
            return;
        }
    } else {
        ui.weak("Skeleton preview");
    }
    let (s, c) = p.angle.sin_cos();
    let points: Vec<_> = p
        .joints
        .iter()
        .map(|v| pos2(v.x * c - v.z * s, -v.y + 0.15 * (v.z * c + v.x * s)))
        .collect();
    let bounds = Rect::from_points(&points);
    if bounds.is_finite() && bounds.is_positive() {
        let scale = ((r.width() - 32.) / bounds.width()).min((r.height() - 35.) / bounds.height());
        let at = |i: usize| r.center() + (points[i] - bounds.center()) * scale - vec2(0., 6.);
        for (i, j) in m.skeleton.joints().iter().enumerate() {
            if let Some(parent) = j.parent {
                painter.line_segment([at(usize::from(parent)), at(i)], (1.6, MINT));
            }
            painter.circle_filled(at(i), 2., TEXT);
        }
    }
    view::label(
        &painter,
        pos2(r.left() + 10., r.bottom() - 12.),
        11.,
        &format!("{} joints    ·    Drag to orbit", m.skeleton.joints().len()),
        MUTED,
    );
}
