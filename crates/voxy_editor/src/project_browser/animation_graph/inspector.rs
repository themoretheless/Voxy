use super::{
    super::view::{MINT, MUTED},
    Condition, Curve, Graph, Merge, Selection, State, SyncMode, Transition,
    canvas::{label, short},
};
use egui::{ComboBox, DragValue, TextEdit, Ui};

fn state_menu(ui: &mut Ui, id: &str, states: &[State], selected: &mut Option<usize>, any: bool) {
    let name = selected.map_or("Any state", |i| states[i].name.as_str());
    ui.horizontal(|ui| {
        ui.label(id);
        ComboBox::from_id_salt(id)
            .selected_text(short(name, 23))
            .width(190.)
            .show_ui(ui, |ui| {
                if any {
                    ui.selectable_value(selected, None, "Any state");
                }
                for (i, s) in states.iter().enumerate() {
                    ui.selectable_value(selected, Some(i), short(&s.name, 27))
                        .on_hover_text(&s.name);
                }
            });
    });
}

fn transition(ui: &mut Ui, t: &mut Transition, states: &[State]) {
    state_menu(ui, "From", states, &mut t.from, true);
    let mut to = Some(t.to);
    state_menu(ui, "To", states, &mut to, false);
    if let Some(i) = to {
        t.to = i;
    }
    ui.horizontal(|ui| {
        ui.label("Fade");
        ui.add(
            DragValue::new(&mut t.duration)
                .range(0.0..=60.)
                .speed(0.01)
                .suffix(" s"),
        );
        ui.label("Priority");
        ui.add(DragValue::new(&mut t.priority))
            .on_hover_text("Higher priority wins.");
    });
    ui.horizontal(|ui| {
        ui.label("Curve");
        ui.selectable_value(&mut t.curve, Curve::Linear, "Linear");
        ui.selectable_value(&mut t.curve, Curve::SmoothStep, "Smooth");
    });
    ui.horizontal(|ui| {
        ui.label("Sync");
        ui.selectable_value(&mut t.sync, SyncMode::Restart, "Restart");
        ui.selectable_value(&mut t.sync, SyncMode::Preserve, "Keep");
        if ui
            .selectable_label(matches!(t.sync, SyncMode::At { .. }), "Phase")
            .clicked()
            && !matches!(t.sync, SyncMode::At { .. })
        {
            t.sync = SyncMode::At { phase: 0. };
        }
        if let SyncMode::At { phase } = &mut t.sync {
            ui.add(DragValue::new(phase).range(0.0..=1.).speed(0.01));
        }
    });
    ui.checkbox(&mut t.interruptible, "Allow interruption");
    ui.separator();
    ui.strong("Condition");
    rule(ui, &mut t.condition, 0);
}

const TYPES: [&str; 9] = [
    "Always",
    "Float above",
    "Float below",
    "Boolean",
    "Integer equals",
    "Trigger",
    "Phase at least",
    "All rules",
    "Any rule",
];

fn kind(c: &Condition) -> usize {
    match c {
        Condition::Always => 0,
        Condition::FloatGt { .. } => 1,
        Condition::FloatLt { .. } => 2,
        Condition::Bool { .. } => 3,
        Condition::IntEq { .. } => 4,
        Condition::Trigger { .. } => 5,
        Condition::PhaseAtLeast { .. } => 6,
        Condition::All { .. } => 7,
        Condition::Any { .. } => 8,
    }
}

fn converted(c: &Condition, index: usize) -> Condition {
    let param = match c {
        Condition::FloatGt { param, .. }
        | Condition::FloatLt { param, .. }
        | Condition::Bool { param, .. }
        | Condition::IntEq { param, .. }
        | Condition::Trigger { param } => param.clone(),
        _ => "speed".into(),
    };
    let value = match c {
        Condition::FloatGt { value, .. } | Condition::FloatLt { value, .. } => *value,
        _ => 0.5,
    };
    let group = || match c {
        Condition::All { conditions } | Condition::Any { conditions } => conditions.clone(),
        _ => vec![c.clone()],
    };
    match index {
        1 => Condition::FloatGt { param, value },
        2 => Condition::FloatLt { param, value },
        3 => Condition::Bool { param, value: true },
        4 => Condition::IntEq { param, value: 0 },
        5 => Condition::Trigger { param },
        6 => Condition::PhaseAtLeast { phase: 0.9 },
        7 => Condition::All {
            conditions: group(),
        },
        8 => Condition::Any {
            conditions: group(),
        },
        _ => Condition::Always,
    }
}

fn parameter(ui: &mut Ui, param: &mut String) {
    ui.add(
        TextEdit::singleline(param)
            .desired_width(110.)
            .char_limit(128)
            .hint_text("Parameter"),
    );
}

fn rule(ui: &mut Ui, c: &mut Condition, depth: usize) {
    let before = kind(c);
    let mut selected = before;
    ComboBox::from_id_salt("predicate")
        .width(165.)
        .selected_text(TYPES[selected])
        .show_ui(ui, |ui| {
            for (i, name) in TYPES.into_iter().enumerate() {
                if depth < 8 || i < 7 || before >= 7 {
                    ui.selectable_value(&mut selected, i, name);
                }
            }
        });
    if selected != before {
        *c = converted(c, selected);
    }
    match c {
        Condition::Always => {}
        Condition::All { conditions } | Condition::Any { conditions } => {
            let mut remove = None;
            let count = conditions.len();
            for (i, item) in conditions.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    ui.horizontal(|ui| {
                        ui.weak(format!("Rule {}.{}", depth + 1, i + 1));
                        if count > 1 && ui.small_button("Remove").clicked() {
                            remove = Some(i);
                        }
                    });
                    rule(ui, item, depth + 1);
                });
            }
            if let Some(i) = remove {
                conditions.remove(i);
            }
            if count < 16 && ui.button("+ Rule").clicked() {
                conditions.push(Condition::Bool {
                    param: "grounded".into(),
                    value: true,
                });
            }
            ui.separator();
        }
        Condition::FloatGt { param, value } | Condition::FloatLt { param, value } => {
            ui.horizontal(|ui| {
                parameter(ui, param);
                ui.add(DragValue::new(value).speed(0.01));
            });
        }
        Condition::Bool { param, value } => {
            ui.horizontal(|ui| {
                parameter(ui, param);
                ui.checkbox(value, "True");
            });
        }
        Condition::IntEq { param, value } => {
            ui.horizontal(|ui| {
                parameter(ui, param);
                ui.add(DragValue::new(value));
            });
        }
        Condition::Trigger { param } => parameter(ui, param),
        Condition::PhaseAtLeast { phase } => {
            ui.add(DragValue::new(phase).range(0.0..=1.).speed(0.01));
        }
    }
}

fn merge(ui: &Ui) -> Option<Merge> {
    ui.memory(egui::Memory::focused)
        .or_else(|| ui.ctx().dragged_id())
        .map(Merge::Field)
}

fn state(g: &mut Graph, ui: &mut Ui, i: usize) {
    let mut state = g.now.doc.states[i].clone();
    ui.label("Name");
    ui.add(
        TextEdit::singleline(&mut state.name)
            .desired_width(255.)
            .char_limit(128),
    );
    ui.horizontal(|ui| {
        ui.label("Node");
        ui.add(DragValue::new(&mut state.node));
        if g.now.doc.entry == Some(i) {
            ui.colored_label(MINT, "Entry state");
        } else if ui.button("Make entry").clicked() {
            g.edit(None, |r| r.doc.entry = Some(i));
        }
    });
    if state != g.now.doc.states[i] {
        g.edit(merge(ui), |r| r.doc.states[i] = state);
    }
    ui.colored_label(MUTED, "Node is the clip index in model preview.");
    ui.add_space(7.);
    ui.horizontal(|ui| {
        if ui.button("Link from here").clicked() {
            g.linking = Some(i);
        }
        if ui.button("From any state").clicked()
            && let Err(e) = g.link(None, i)
        {
            g.report(e);
        }
    });
}

fn index(g: &mut Graph, ui: &mut Ui) {
    let mut pick = None;
    ui.strong(format!("States   {}", g.now.doc.states.len()));
    for (i, s) in g.now.doc.states.iter().enumerate() {
        let prefix = if g.now.doc.entry == Some(i) {
            "   ·   Entry"
        } else {
            ""
        };
        let text = format!("  {}    ·    {}{prefix}", s.node, short(&s.name, 19));
        if ui
            .selectable_label(g.now.selection == Selection::State(i), text)
            .on_hover_text(&s.name)
            .clicked()
        {
            pick = Some(Selection::State(i));
        }
    }
    ui.add_space(9.);
    ui.strong(format!("Transitions   {}", g.now.doc.transitions.len()));
    if g.now.doc.transitions.is_empty() {
        ui.colored_label(
            MUTED,
            "Select a state, choose Link, then click the destination.",
        );
    }
    for (i, t) in g.now.doc.transitions.iter().enumerate() {
        let name = |n: usize| short(&g.now.doc.states[n].name, 11);
        let a = t.from.map_or_else(|| "Any".into(), name);
        let text = format!("  {a}   to   {}", name(t.to));
        if ui
            .selectable_label(g.now.selection == Selection::Edge(i), text)
            .on_hover_text(label(&t.condition))
            .clicked()
        {
            pick = Some(Selection::Edge(i));
        }
    }
    if let Some(item) = pick {
        if let Selection::State(i) = item {
            g.canvas.reveal(&g.now.doc, i);
        }
        g.select(item);
    }
}

pub(super) fn show(g: &mut Graph, ui: &mut Ui) {
    let selected = g.now.selection;
    ui.horizontal(|ui| {
        ui.heading(match selected {
            Selection::State(_) => "State",
            Selection::Edge(_) => "Transition",
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Delete").clicked()
                && let Err(e) = g.remove()
            {
                g.report(e);
            }
        });
    });
    ui.add_space(6.);
    match g.now.selection {
        Selection::State(i) => {
            ui.push_id(("state", i), |ui| state(g, ui, i));
        }
        Selection::Edge(i) => {
            let mut edge = g.now.doc.transitions[i].clone();
            ui.push_id(("edge", i), |ui| {
                transition(ui, &mut edge, &g.now.doc.states);
            });
            if edge != g.now.doc.transitions[i] {
                g.edit(merge(ui), |r| r.doc.transitions[i] = edge);
            }
        }
    }
    ui.add_space(10.);
    ui.separator();
    ui.add_space(8.);
    index(g, ui);
}
