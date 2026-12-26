//! Edit the same game UI components used by Play, the exporter and the player.
//! Every completed change goes through the editor's ordinary prefab-aware history.
use crate::*;
use voxy_gameplay::{
    UiElement, UiText, UiTextAlign, UiTextAlignment, UiTextScale, UiTextVAlign, UiTooltip,
};

mod canvas;
mod fields;
pub(crate) use canvas::{Canvas, Drag};
pub(crate) use fields::{Caret, FieldEdit, field_value};
#[cfg(test)]
mod tests;

pub(crate) const ELEMENT: &str = "game.ui-element.v1";
pub(crate) const ALIGNMENT: &str = "game.ui-text-alignment.v1";
pub(crate) const HINT: &str = "game.ui-tooltip.v1";
const SCALE: &str = "game.ui-text-scale.v1";
pub(crate) const SWATCHES: [[f32; 4]; 5] = [
    [0.012, 0.024, 0.047, 0.94],
    [0.015, 0.27, 0.22, 1.],
    [0.032, 0.17, 0.49, 1.],
    [0.28, 0.082, 0.46, 1.],
    [0.48, 0.082, 0.03, 1.],
];

#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Widget {
    Label,
    Button,
    Panel,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Command {
    Toggle,
    Add(Widget),
    Enabled,
    Color(usize),
    Align(UiTextAlign),
}
type ResultOf<T = ()> = Result<T, Box<dyn std::error::Error>>;

pub(crate) fn read(object: &SceneObject) -> ResultOf<UiElement> {
    Ok(serde_json::from_value(
        object
            .components
            .get(ELEMENT)
            .ok_or("Select a UI element")?
            .clone(),
    )?)
}

fn insert<T: serde::Serialize>(object: &mut SceneObject, schema: &str, value: &T) -> ResultOf {
    object
        .components
        .insert(schema.into(), serde_json::to_value(value)?);
    Ok(())
}

// A panel sits behind the first title and button. Prefer a free position on
// the same layer for subsequent elements, including ones moved by the user.
fn initial_position(document: &SceneDocument, kind: Widget, size: [f32; 2]) -> [f32; 2] {
    let panel = kind == Widget::Panel;
    let y = match kind {
        Widget::Panel => 0.36,
        Widget::Label => 0.3875,
        Widget::Button => 0.52,
    };
    let center = (1. - size[0]) * 0.5;
    let occupied: Vec<_> = document
        .objects
        .iter()
        .filter(|o| o.active && o.parent.is_none())
        .filter_map(|o| read(o).ok())
        .filter(|ui| panel == ui.text.is_none())
        .collect();
    let free = |x: f32, y: f32| {
        occupied.iter().all(|other| {
            let [a, b] = other.origin;
            let [w, h] = other.size;
            a + w + 0.01 <= x
                || x + size[0] + 0.01 <= a
                || b + h + 0.01 <= y
                || y + size[1] + 0.01 <= b
        })
    };
    if free(center, y) {
        return [center, y];
    }
    for row in [6, 3, 7, 2, 8, 1, 0, 4, 5] {
        let top = row as f32 * 0.11 + 0.01;
        for x in [center, 0.02, 0.98 - size[0]] {
            if top + size[1] <= 1. && free(x, top) {
                return [x, top];
            }
        }
    }
    [center, y]
}

pub(crate) fn widget(
    document: &SceneDocument,
    kind: Widget,
    font: Option<String>,
) -> ResultOf<SceneObject> {
    let (title, label, size, swatch) = match kind {
        Widget::Label => ("Label", "TITLE", [0.36, 0.09], 0),
        Widget::Button => ("Button", "START", [0.24, 0.095], 1),
        Widget::Panel => ("Panel", "", [0.40, 0.28], 0),
    };
    let used: BTreeSet<_> = document.objects.iter().map(|o| o.id.0.as_str()).collect();
    let index = (1..=document.objects.len() + 1)
        .find(|i| !used.contains(format!("ui-{i}").as_str()))
        .ok_or("UI object ID limit")?;
    let mut object = SceneObject {
        id: ObjectId(format!("ui-{index}")),
        parent: None,
        name: format!("{title} {index}"),
        active: true,
        translation: [0.; 3],
        precise_translation_bits: None,
        rotation: [0., 0., 0., 1.],
        scale: [1.; 3],
        components: BTreeMap::new(),
    };
    let text = if !label.is_empty() {
        let font = font.ok_or("Add a TTF or OTF font to the project first")?;
        insert(
            &mut object,
            ALIGNMENT,
            &UiTextAlignment {
                align: UiTextAlign::Center,
                vertical: UiTextVAlign::Center,
            },
        )?;
        insert(
            &mut object,
            SCALE,
            &UiTextScale {
                reference: [960, 540],
            },
        )?;
        Some(UiText {
            font,
            content: label.into(),
            size: if kind == Widget::Button { 18. } else { 24. },
            color: [1.; 4],
        })
    } else {
        None
    };
    let origin = initial_position(document, kind, size);
    let layer = if kind == Widget::Panel { 0 } else { 10 };
    let ui = UiElement {
        origin,
        size,
        color: if kind == Widget::Label {
            [0.; 4]
        } else {
            SWATCHES[swatch]
        },
        layer,
        enabled: true,
        action: (kind == Widget::Button).then(|| format!("ui.button.{index}")),
        text,
    };
    insert(&mut object, ELEMENT, &ui)?;
    Ok(object)
}

pub(crate) fn default_font(
    scene: &voxy_scene::SceneGraph,
    project: &crate::prefab_authoring::AuthoringProject,
) -> ResultOf<Option<String>> {
    let fonts = voxy_gameplay::scene_font_ids(scene)?;
    if let Some(font) = fonts.first() {
        return Ok(Some(font.0.clone()));
    }
    for ext in ["ttf", "otf"] {
        if let Some(id) = project.asset_choices(ext)?.into_iter().next() {
            return Ok(Some(id.0));
        }
    }
    Ok(None)
}

impl App {
    pub(crate) fn designing_ui(&self) -> bool {
        self.inspector == InspectorMode::GameUi && self.play.playing.is_none() && !self.standalone
    }

    fn default_ui_font(&self) -> ResultOf<Option<String>> {
        default_font(&self.scene, &self.authoring.authoring_project)
    }

    pub(crate) fn ui_command(&mut self, command: Command) -> ResultOf {
        if self.play.playing.is_some() || self.standalone || self.editor_file_status().is_some() {
            return Err("Stop Play and finish loading before editing UI".into());
        }
        if command == Command::Toggle {
            self.inspector = if self.designing_ui() {
                InspectorMode::Transform
            } else {
                InspectorMode::GameUi
            };
            self.tree_scroll = 0;
            self.panel_cache = None;
            if let Some(panels) = &mut self.panels {
                panels.invalidate_presentation();
            }
            self.update_edit_title();
            return Ok(());
        }
        if !self.designing_ui() {
            return Err("Open the UI editor first".into());
        }
        let mut document = self.authoring_document()?;
        if let Command::Add(kind) = command {
            let font = if kind == Widget::Panel {
                None
            } else {
                self.default_ui_font()?
            };
            let object = widget(&document, kind, font)?;
            let id = object.id.clone();
            document.objects.push(object);
            return self.accept_ui_edit(document, &id);
        }
        let object = document
            .objects
            .get_mut(self.selected)
            .ok_or("Select an element first")?;
        let id = object.id.clone();
        let mut ui = read(object)?;
        match command {
            Command::Enabled => ui.enabled = !ui.enabled,
            Command::Color(index) => ui.color = *SWATCHES.get(index).ok_or("invalid UI color")?,
            Command::Align(align) if ui.text.is_some() => {
                let mut alignment = object
                    .components
                    .get(ALIGNMENT)
                    .map(|v| serde_json::from_value::<UiTextAlignment>(v.clone()))
                    .transpose()?
                    .unwrap_or_default();
                alignment.align = align;
                insert(object, ALIGNMENT, &alignment)?;
            }
            _ => return Err("invalid UI operation".into()),
        }
        insert(object, ELEMENT, &ui)?;
        self.accept_ui_edit(document, &id)
    }

    fn accept_ui_edit(&mut self, document: SceneDocument, owner: &ObjectId) -> ResultOf {
        let candidate = document.load(
            &self.authoring.authoring_project.registry,
            scene_limits::OBJECTS,
        )?;
        voxy_gameplay::extract_scene_ui(&candidate.graph, [1280., 720.], 128)?;
        voxy_gameplay::scene_font_ids(&candidate.graph)?;
        self.apply_edited_scene_document(document)?;
        if let Some(index) = self.object_ids.iter().position(|id| id == owner) {
            self.select_only(index);
        }
        self.panel_cache = None;
        self.field = None;
        Ok(())
    }

    pub(crate) fn edit_ui_field(&mut self, index: usize, value: &str) -> ResultOf {
        if !self.designing_ui() {
            return Err("UI editor is closed".into());
        }
        let mut document = self.authoring_document()?;
        let object = document
            .objects
            .get_mut(self.selected)
            .ok_or("Select a UI element")?;
        let id = object.id.clone();
        let mut ui = read(object)?;
        match index {
            0 | 1 => ui.origin[index] = value.parse::<f32>()? / 100.,
            2 | 3 => ui.size[index - 2] = value.parse::<f32>()? / 100.,
            4 => ui.layer = value.parse()?,
            5 => ui.color[3] = value.parse::<f32>()? / 100.,
            6 => ui.text.as_mut().ok_or("missing text")?.content = value.into(),
            7 => ui.text.as_mut().ok_or("missing text")?.size = value.parse()?,
            8 => ui.action = (!value.is_empty()).then(|| value.to_string()),
            9 if value.is_empty() => {
                object.components.remove(HINT);
            }
            9 => {
                let hint = if let Some(raw) = object.components.get(HINT) {
                    UiTooltip {
                        text: value.into(),
                        ..serde_json::from_value(raw.clone())?
                    }
                } else {
                    let font = match &ui.text {
                        Some(text) => text.font.clone(),
                        None => self.default_ui_font()?.ok_or("Choose a tooltip font")?,
                    };
                    UiTooltip {
                        text: value.into(),
                        font,
                        delay: 0.4,
                    }
                };
                insert(object, HINT, &hint)?;
            }
            10 => ui.text.as_mut().ok_or("missing text")?.font = value.into(),
            _ => return Err("unknown UI field".into()),
        }
        if !ui.valid() {
            return Err("Value outside the UI field range".into());
        }
        insert(object, ELEMENT, &ui)?;
        if matches!(index, 6 | 7 | 9 | 10) {
            let candidate = document.load(
                &self.authoring.authoring_project.registry,
                scene_limits::OBJECTS,
            )?;
            let prepared = ui_text::UiTextPreparation::prepare_import(
                &candidate.graph,
                &self.authoring.authoring_project,
                [1280., 720.],
            )?;
            let target = candidate.resolve(&id).ok_or("missing tooltip owner")?;
            if let Some(raw) = candidate.graph.component::<UiTooltip>(target)? {
                let view = voxy_gameplay::UiTooltipView {
                    owner: target,
                    font: raw.font.clone(),
                    text: raw.text.clone(),
                    anchor: [1., 1., 100., 30.],
                };
                prepared.value().tooltip_meshes(&view, [1280., 720.])?;
            }
        }
        self.accept_ui_edit(document, &id)
    }
}
