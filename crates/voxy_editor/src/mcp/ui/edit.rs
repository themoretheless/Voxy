//! Author a small transaction against the same document as scene_apply.
//! Validate the full UI, including fonts, before writing history or the journal.
use super::*;
use crate::ui_design::{self, Widget};
use voxy_gameplay::{UiTextAlign, UiTextAlignment, UiTextVAlign, UiTooltip};
use voxy_scene::{ObjectId, SceneDocument, SceneObject};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Args {
    expected_revision: u64,
    edits: Vec<Edit>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    node_id: String,
    create: Option<Widget>,
    parent_id: Option<String>,
    name: Option<String>,
    origin: Option<[f32; 2]>,
    size: Option<[f32; 2]>,
    layer: Option<i16>,
    enabled: Option<bool>,
    color: Option<[f32; 4]>,
    label: Option<String>,
    text_size: Option<f32>,
    text_color: Option<[f32; 4]>,
    font: Option<String>,
    action: Option<String>,
    tooltip: Option<String>,
    align: Option<UiTextAlign>,
    vertical: Option<UiTextVAlign>,
}

impl Edit {
    fn target<'a>(
        &self,
        doc: &'a mut SceneDocument,
        default_font: Option<&str>,
    ) -> ResultOf<&'a mut SceneObject> {
        let id = ObjectId(self.node_id.clone());
        let existing = doc.objects.iter().position(|o| o.id == id);
        if let Some(kind) = self.create {
            if existing.is_some() {
                return Err(format!("duplicate UI ID {}", id.0).into());
            }
            let mut object = ui_design::widget(
                doc,
                kind,
                self.font.as_deref().or(default_font).map(String::from),
            )?;
            if kind == Widget::Button && self.action.is_none() {
                let mut button = ui_design::read(&object)?;
                button.action = Some(format!("ui.button.{}", id.0));
                if !button.valid() {
                    return Err("Provide an explicit action for this button ID".into());
                }
                object
                    .components
                    .insert(ui_design::ELEMENT.into(), serde_json::to_value(button)?);
            }
            object.id = id;
            if let Some(parent) = &self.parent_id {
                object.parent = Some(ObjectId(parent.clone()));
            }
            doc.objects.push(object);
            return doc
                .objects
                .last_mut()
                .ok_or_else(|| "missing created object".into());
        }
        if self.parent_id.is_some() {
            return Err("parent_id is only valid with create".into());
        }
        Ok(&mut doc.objects[existing.ok_or_else(|| format!("unknown UI ID {}", self.node_id))?])
    }

    fn apply(self, doc: &mut SceneDocument, default_font: Option<&str>) -> ResultOf<()> {
        let object = self.target(doc, default_font)?;
        let mut ui = ui_design::read(object)?;
        if let Some(name) = self.name {
            object.name = name;
        }
        if let Some(origin) = self.origin {
            ui.origin = origin;
        }
        if let Some(size) = self.size {
            ui.size = size;
        }
        if let Some(layer) = self.layer {
            ui.layer = layer;
        }
        if let Some(color) = self.color {
            ui.color = color;
        }
        if let Some(value) = self.enabled {
            ui.enabled = value;
        }
        if let Some(action) = self.action {
            ui.action = (!action.is_empty()).then_some(action);
        }
        if self.label.is_some()
            || self.font.is_some()
            || self.text_size.is_some()
            || self.text_color.is_some()
        {
            let text = ui.text.as_mut().ok_or("selected UI element has no text")?;
            if let Some(value) = self.label {
                text.content = value;
            }
            if let Some(value) = self.font {
                text.font = value;
            }
            if let Some(value) = self.text_size {
                text.size = value;
            }
            if let Some(value) = self.text_color {
                text.color = value;
            }
        }
        if !ui.valid() {
            return Err(format!("invalid UI values on {}", self.node_id).into());
        }
        if self.align.is_some() || self.vertical.is_some() {
            if ui.text.is_none() {
                return Err("cannot align an element without text".into());
            }
            let mut alignment: UiTextAlignment = object
                .components
                .get(ui_design::ALIGNMENT)
                .cloned()
                .map(serde_json::from_value)
                .transpose()?
                .unwrap_or_default();
            if let Some(value) = self.align {
                alignment.align = value;
            }
            if let Some(value) = self.vertical {
                alignment.vertical = value;
            }
            object.components.insert(
                ui_design::ALIGNMENT.to_owned(),
                serde_json::to_value(alignment)?,
            );
        }
        if let Some(value) = self.tooltip {
            if value.is_empty() {
                object.components.remove(ui_design::HINT);
            } else {
                let tip = if let Some(old) = object.components.get(ui_design::HINT) {
                    UiTooltip {
                        text: value,
                        ..serde_json::from_value(old.clone())?
                    }
                } else {
                    let font = ui
                        .text
                        .as_ref()
                        .map(|t| t.font.as_str())
                        .or(default_font)
                        .ok_or("missing tooltip font")?;
                    UiTooltip {
                        font: font.to_owned(),
                        text: value,
                        delay: 0.4,
                    }
                };
                object
                    .components
                    .insert(ui_design::HINT.to_owned(), serde_json::to_value(tip)?);
            }
        }
        object
            .components
            .insert(ui_design::ELEMENT.to_owned(), serde_json::to_value(ui)?);
        Ok(())
    }
}

pub(super) fn apply(state: &mut EngineState, args: Args) -> ResultOf<Value> {
    let session = state.require_project()?;
    if session.revision != args.expected_revision {
        return Err(format!("stale revision, current {}", session.revision).into());
    }
    session.require_resolved_journal()?;
    if !(1..=128).contains(&args.edits.len()) {
        return Err("edits must contain 1..128 items".into());
    }
    let mut candidate = session.current_scene().clone();
    let default_font = if args.edits.iter().any(|e| {
        e.tooltip.is_some() || e.create.is_some_and(|k| k != Widget::Panel) && e.font.is_none()
    }) {
        let initial = candidate.load(&state.registry, SCENE_CAPACITY)?;
        ui_design::default_font(&initial.graph, &session.authoring)?
    } else {
        None
    };
    let mut changed = Vec::new();
    for edit in args.edits {
        changed.push(edit.node_id.clone());
        edit.apply(&mut candidate, default_font.as_deref())?;
    }
    if &candidate == session.current_scene() {
        return Err("no UI changes to commit".into());
    }
    let loaded = candidate.load(&state.registry, SCENE_CAPACITY)?;
    let viewport = [1280., 720.];
    let prepared =
        crate::ui_text::UiTextPreparation::prepare(&loaded.graph, &session.authoring, viewport)?;
    for (owner, tip) in loaded.graph.components::<UiTooltip>() {
        let view = voxy_gameplay::UiTooltipView {
            owner,
            font: tip.font.clone(),
            text: tip.text.clone(),
            anchor: [1., 1., 100., 30.],
        };
        prepared.tooltip_meshes(&view, viewport)?;
    }
    super::super::scene_ops::commit_candidate(state, candidate)?;
    let session = state.require_project()?;
    Ok(
        json!({"revision":session.revision,"dirty":session.dirty(),"nodeIds":changed,"sceneHash":session.scene_hash()?}),
    )
}
