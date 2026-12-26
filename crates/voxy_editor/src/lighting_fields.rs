//! Light and shadow controls are independent of the material and fog on the same node.
use crate::{
    App, DirectionalLight, DirectionalShadow, DirectionalShadowFilter, InspectorMode,
    OpaqueShadowCaster, SceneMaterial,
};
use glam::Vec2;
use voxy_scene::{NodeId, SceneObject};

pub(crate) const LIGHT: &str = "editor.light.v1";
pub(crate) const MAP: &str = "editor.directional-shadow.v1";
pub(crate) const CASTER: &str = "editor.opaque-shadow-caster.v1";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Command {
    Open,
    Left,
    High,
    Right,
    ToggleMap,
    NextFilter,
    RemoveMap,
    ToggleLit,
    ToggleCaster,
}

const FIELDS: [(&str, &str, &str); 9] = [
    ("Dir X", LIGHT, "direction"),
    ("Dir Y", LIGHT, "direction"),
    ("Dir Z", LIGHT, "direction"),
    ("Intensity", LIGHT, "intensity"),
    ("Map size", MAP, "resolution"),
    ("Bias", MAP, "bias"),
    ("Color R", LIGHT, "color"),
    ("Color G", LIGHT, "color"),
    ("Color B", LIGHT, "color"),
];

/// Maps a Lighting inspector display row to the semantic `FIELDS` index.
/// Without a shadow map the Map size/Bias rows are omitted, so Color R/G/B
/// move from raw indices 6..=8 to display rows 4..=6. With a shadow map all
/// nine rows are present and display rows equal raw indices.
fn field_index(has_map: bool, row: usize) -> Option<usize> {
    if has_map {
        (row < FIELDS.len()).then_some(row)
    } else {
        match row {
            0..=3 => Some(row),
            4..=6 => Some(row + 2),
            _ => None,
        }
    }
}

/// RGB channel displayed at a Lighting inspector row, if the row is a color row.
pub(crate) fn color_channel(object: &SceneObject, index: usize) -> Option<u8> {
    let field = field_index(object.components.contains_key(MAP), index)?;
    (6..=8).contains(&field).then(|| (field - 6) as u8)
}

/// Current authored directional light RGB, with the legacy white default.
pub(crate) fn color(object: &SceneObject) -> [f32; 3] {
    std::array::from_fn(|channel| {
        object
            .components
            .get(LIGHT)
            .and_then(|light| light["color"].get(channel))
            .and_then(serde_json::Value::as_f64)
            .map_or(1.0, |value| value as f32)
    })
}

/// Maps a physical pointer x and window scale onto a 0..=1 RGB slider value.
pub(crate) fn lighting_color_drag_value(rect: [f32; 4], cursor: Vec2, scale: f32) -> Option<f32> {
    if !cursor.is_finite() || !scale.is_finite() || scale <= 0.0 || rect[2] <= 0.0 {
        return None;
    }
    let value = ((cursor.x / scale - rect[0]) / rect[2]).clamp(0.0, 1.0);
    value.is_finite().then_some(value)
}

/// Live drag state for a Lighting RGB slider. The light is previewed in the
/// graph while dragging and committed as one history edit on release.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LightingColorDrag {
    pub(crate) node: NodeId,
    pub(crate) channel: u8,
    pub(crate) rect: [f32; 4],
    pub(crate) original: [f32; 3],
    pub(crate) changed: bool,
}

/// Validates every authored directional light. Editor authoring, MCP scene
/// edits and project validation share this rule so invalid direction, color
/// or intensity is rejected before persistence or export.
pub(crate) fn validate_lights(graph: &voxy_scene::SceneGraph) -> Result<(), &'static str> {
    for (_, light) in graph.components::<DirectionalLight>() {
        if !light.valid() {
            return Err(
                "invalid directional light: direction must be nonzero and finite, color 0..1 and intensity 0..10",
            );
        }
    }
    Ok(())
}

pub(crate) fn member(object: &SceneObject, index: usize) -> Option<(&'static str, &'static str)> {
    let field = field_index(object.components.contains_key(MAP), index)?;
    let &(_, id, name) = FIELDS.get(field)?;
    object.components.contains_key(id).then_some((id, name))
}

/// Display rows for the Lighting inspector; rows follow `values` order (the
/// no-map rows omit Map size/Bias), which `member`/`edit_light_field` decode.
pub(crate) fn values(object: &SceneObject) -> Vec<(String, f64)> {
    FIELDS
        .into_iter()
        .enumerate()
        .filter_map(|(i, (label, id, key))| {
            let data = &object.components.get(id)?[key];
            let number = match i {
                0..=2 => &data[i],
                6..=8 => &data[i - 6],
                _ => data,
            };
            Some((label.into(), number.as_f64().unwrap_or_default()))
        })
        .collect()
}

type Edit = Result<(), Box<dyn std::error::Error>>;

impl App {
    fn light_owner(&self) -> Option<usize> {
        let (owner, _) = self.scene.active_components::<DirectionalLight>().next()?;
        self.instances.iter().position(|node| *node == owner)
    }

    pub(crate) fn set_light(&mut self, node: NodeId, light: DirectionalLight) -> Edit {
        if !light.valid() {
            return Err(
                "directional light requires nonzero direction, color 0..1 and intensity 0..10"
                    .into(),
            );
        }
        if let Some(map) = self.scene.component::<DirectionalShadow>(node)? {
            map.settings(light)?;
        }
        self.scene.insert_component(node, light)?;
        Ok(())
    }

    pub(crate) fn edit_light_field(&mut self, index: usize, text: &str) -> Edit {
        let node = *self.instances.get(self.selected).ok_or("select a light")?;
        let mut light = self
            .scene
            .component::<DirectionalLight>(node)?
            .copied()
            .ok_or("selected object has no directional light")?;
        let has_map = self.scene.component::<DirectionalShadow>(node)?.is_some();
        let field = field_index(has_map, index).ok_or("unknown lighting field")?;
        match field {
            0..=2 => {
                light.direction[field] = text.parse()?;
                self.set_light(node, light)?;
            }
            3 => {
                light.intensity = text.parse()?;
                self.set_light(node, light)?;
            }
            6..=8 => {
                light.color[field - 6] = text.parse()?;
                self.set_light(node, light)?;
            }
            4 | 5 => {
                let mut map = self
                    .scene
                    .component::<DirectionalShadow>(node)?
                    .copied()
                    .ok_or("selected light has no shadow map")?;
                if field == 4 {
                    map.resolution = text.parse()?;
                } else {
                    map.bias = text.parse()?;
                }
                map.settings(light)?;
                self.scene.insert_component(node, map)?;
            }
            _ => return Err("unknown lighting field".into()),
        }
        self.commit_authoring()?;
        self.panel_cache = None;
        self.field = None;
        Ok(())
    }

    fn selected_light(&self) -> Result<(NodeId, DirectionalLight), Box<dyn std::error::Error>> {
        let node = *self.instances.get(self.selected).ok_or("select a light")?;
        let light = self
            .scene
            .component::<DirectionalLight>(node)?
            .copied()
            .ok_or("selected object has no directional light")?;
        Ok((node, light))
    }

    fn apply_lighting_color_node(&mut self, node: NodeId, light: DirectionalLight) -> Edit {
        self.set_light(node, light)?;
        self.commit_authoring()?;
        self.field = None;
        self.panel_cache = None;
        self.trace.pending = true;
        self.trace.last_outcome = None;
        Ok(())
    }

    pub(crate) fn apply_lighting_color_preset(&mut self, slot: u8) -> Edit {
        if self.play.playing.is_some() {
            return Err("stop Play before editing light color".into());
        }
        let preset = *crate::panels::inspector_modes::COLOR_SWATCH_PRESETS
            .get(usize::from(slot))
            .ok_or("unknown color preset")?;
        let (node, mut light) = self.selected_light()?;
        light.color = preset;
        self.apply_lighting_color_node(node, light)
    }

    fn atomic_lighting_color(&mut self, channel: u8, value: f32) -> Edit {
        if self.play.playing.is_some() {
            return Err("stop Play before editing light color".into());
        }
        if channel > 2 || !value.is_finite() || !(0.0..=1.0).contains(&value) {
            return Err("lighting color must be finite in 0..=1".into());
        }
        let (node, mut light) = self.selected_light()?;
        light.color[usize::from(channel)] = value;
        self.apply_lighting_color_node(node, light)
    }

    /// Keyboard activation for a focused RGB slider: one atomic 5% step.
    pub(crate) fn step_lighting_color(&mut self, channel: u8) -> Edit {
        if channel > 2 {
            return Err("unknown lighting color channel".into());
        }
        let (node, mut light) = self.selected_light()?;
        let channel = usize::from(channel);
        light.color[channel] = ((light.color[channel] + 0.05).min(1.0) * 100.0).round() / 100.0;
        self.apply_lighting_color_node(node, light)
    }

    fn start_lighting_color_drag(
        &mut self,
        node: NodeId,
        mut light: DirectionalLight,
        channel: u8,
        value: f32,
        rect: [f32; 4],
    ) -> Edit {
        let original = light.color;
        light.color[usize::from(channel)] = value;
        self.set_light(node, light)?;
        if let Some(panels) = self.panels.as_mut() {
            panels.lighting_drag = Some(LightingColorDrag {
                node,
                channel,
                rect,
                original,
                changed: light.color != original,
            });
        }
        self.panel_cache = None;
        self.trace.pending = true;
        self.trace.last_outcome = None;
        Ok(())
    }

    fn preview_lighting_color(&mut self, channel: u8, value: f32) -> Edit {
        if channel > 2 || !value.is_finite() || !(0.0..=1.0).contains(&value) {
            self.finish_lighting_color_drag(false)?;
            return Err("lighting color must be finite in 0..=1".into());
        }
        let Some(drag) = self.panels.as_ref().and_then(|panels| panels.lighting_drag) else {
            return self.atomic_lighting_color(channel, value);
        };
        if drag.channel != channel {
            return Err("lighting color drag channel changed".into());
        }
        if !self.instances.contains(&drag.node) {
            self.finish_lighting_color_drag(false)?;
            return Err("selected light changed during color drag".into());
        }
        let mut light = self
            .scene
            .component::<DirectionalLight>(drag.node)?
            .copied()
            .ok_or("selected light changed during color drag")?;
        light.color[usize::from(channel)] = value;
        self.set_light(drag.node, light)?;
        if let Some(panels) = self.panels.as_mut()
            && let Some(state) = panels.lighting_drag.as_mut()
        {
            state.changed = light.color != state.original;
        }
        self.panel_cache = None;
        self.trace.pending = true;
        self.trace.last_outcome = None;
        Ok(())
    }

    pub(crate) fn lighting_color_drag_action(&mut self, channel: u8, value: f32) -> Edit {
        if channel > 2 || !value.is_finite() || !(0.0..=1.0).contains(&value) {
            self.finish_lighting_color_drag(false)?;
            return Err("lighting color must be finite in 0..=1".into());
        }
        if self.play.playing.is_some() {
            return Err("stop Play before editing light color".into());
        }
        let (mut node, mut light) = self.selected_light()?;
        if let Some(drag) = self.panels.as_ref().and_then(|panels| panels.lighting_drag) {
            if drag.node == node && drag.channel == channel {
                return self.preview_lighting_color(channel, value);
            }
            self.finish_lighting_color_drag(true)?;
            (node, light) = self.selected_light()?;
        }
        let rect = self.panels.as_ref().and_then(|panels| {
            panels
                .regions
                .iter()
                .find(|(_, action)| *action == crate::panels::Action::LightingColorSlider(channel))
                .map(|(rect, _)| *rect)
        });
        let Some(rect) = rect else {
            return self.atomic_lighting_color(channel, value);
        };
        self.start_lighting_color_drag(node, light, channel, value, rect)
    }

    pub(crate) fn continue_lighting_color_drag(&mut self, cursor: Vec2) -> Edit {
        let Some(drag) = self.panels.as_ref().and_then(|panels| panels.lighting_drag) else {
            return Ok(());
        };
        let scale = self
            .window
            .as_ref()
            .map_or(1., |window| window.scale_factor() as f32);
        let Some(value) = lighting_color_drag_value(drag.rect, cursor, scale) else {
            self.finish_lighting_color_drag(false)?;
            return Err("invalid lighting color pointer coordinates".into());
        };
        self.preview_lighting_color(drag.channel, value)
    }

    pub(crate) fn finish_lighting_color_drag(&mut self, commit: bool) -> Edit {
        let Some(drag) = self
            .panels
            .as_mut()
            .and_then(|panels| panels.lighting_drag.take())
        else {
            return Ok(());
        };
        self.panel_cache = None;
        if !commit || !drag.changed {
            if self.instances.contains(&drag.node)
                && let Some(mut light) = self
                    .scene
                    .component::<DirectionalLight>(drag.node)?
                    .copied()
            {
                light.color = drag.original;
                self.set_light(drag.node, light)?;
            }
            self.trace.pending = true;
            self.trace.last_outcome = None;
            return Ok(());
        }
        self.commit_authoring()?;
        self.field = None;
        self.trace.pending = true;
        self.trace.last_outcome = None;
        Ok(())
    }

    pub(crate) fn panel_lighting_action(&mut self, action: crate::panels::Action) -> Option<Edit> {
        match action {
            crate::panels::Action::LightingColorSlider(channel) => {
                Some(self.step_lighting_color(channel))
            }
            crate::panels::Action::LightingColorDrag(channel, value) => {
                Some(self.lighting_color_drag_action(channel, value))
            }
            _ => None,
        }
    }

    pub(crate) fn lighting_command(&mut self, action: Command) -> Edit {
        use Command::{
            High, Left, NextFilter, Open, RemoveMap, Right, ToggleCaster, ToggleLit, ToggleMap,
        };
        let node = *self
            .instances
            .get(self.selected)
            .ok_or("select an object")?;
        let light = self.scene.component::<DirectionalLight>(node)?.copied();
        match action {
            Open => {
                let index = if light.is_some() {
                    self.selected
                } else {
                    self.light_owner().ok_or("no active light")?
                };
                self.select_only(index);
                self.inspector = InspectorMode::Lighting;
                self.update_edit_title();
                return Ok(());
            }
            ToggleLit => {
                let mut material = self
                    .scene
                    .component::<SceneMaterial>(node)?
                    .copied()
                    .ok_or("select a material")?;
                material.lit = !material.lit;
                self.scene.insert_component(node, material)?;
            }
            ToggleCaster => {
                if self.scene.component::<String>(node)?.is_none()
                    && self
                        .scene
                        .component::<crate::ModelInstance>(node)?
                        .is_none()
                {
                    return Err("shadow casting requires an opaque model".into());
                }
                let enabled = !self
                    .scene
                    .component::<OpaqueShadowCaster>(node)?
                    .is_some_and(|caster| caster.enabled);
                self.scene
                    .insert_component(node, OpaqueShadowCaster { enabled })?;
            }
            Left | High | Right => {
                let mut light = light.ok_or("select a light")?;
                light.direction = if action == Left {
                    [-1., 0.65, 0.4]
                } else if action == Right {
                    [1., 0.65, 0.4]
                } else {
                    [0.2, 1., 0.25]
                };
                self.set_light(node, light)?;
            }
            RemoveMap => {
                self.scene
                    .remove_component::<DirectionalShadow>(node)?
                    .ok_or("selected light has no shadow map")?;
            }
            ToggleMap | NextFilter => {
                let light = light.ok_or("select a light")?;
                let current = self.scene.component::<DirectionalShadow>(node)?.copied();
                let mut map = current.unwrap_or_default();
                if action == NextFilter {
                    use DirectionalShadowFilter::{Hard, Pcf3x3, Pcf5x5};
                    if current.is_none() {
                        return Err("add a shadow map first".into());
                    }
                    map.filter = match map.filter {
                        Hard => Pcf3x3,
                        Pcf3x3 => Pcf5x5,
                        Pcf5x5 => Hard,
                    };
                } else if current.is_some() {
                    map.enabled = !map.enabled;
                } else if map.settings(light).is_err() {
                    // The default camera up is Y. For a vertical sun, use Z.
                    map.up = [0., 0., 1.];
                }
                map.settings(light)?;
                self.scene.insert_component(node, map)?;
            }
        }
        self.commit_authoring()?;
        self.update_edit_title();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        panels::{Action, Tool},
        project_prefab_tests::Temp,
    };
    use std::collections::BTreeSet;
    use winit::keyboard::KeyCode;

    fn command(action: Command) -> Action {
        Action::Tool(Tool::Lighting(action))
    }

    fn edit_field(app: &mut App, index: usize, text: &str) {
        app.panel_action(Action::Field(index)).unwrap();
        app.field = Some((index, text.into()));
        app.field_key(KeyCode::Enter, None).unwrap();
        assert!(app.field.is_none());
    }

    fn app_with_sun_and_fog(project: &std::path::Path) -> App {
        let mut app = App::from_project(project).unwrap();
        app.edit_key(KeyCode::KeyD).unwrap();
        app.edit_key(KeyCode::KeyD).unwrap();
        let sun = app.instances[0];
        app.scene
            .insert_component(sun, voxy_scene::FogVolume::default())
            .unwrap();
        app.scene
            .insert_component(
                sun,
                DirectionalLight {
                    direction: [0., 1., 0.],
                    color: [1.; 3],
                    intensity: 1.,
                },
            )
            .unwrap();
        app.commit_authoring().unwrap();
        app.select_only(1);
        app
    }

    fn assert_light_fields_rejected(app: &mut App, created: &voxy_scene::SceneDocument) {
        for (index, text) in [
            (1, "0"),
            (3, "10.1"),
            (3, "NaN"),
            (4, "1024.5"),
            (4, "0"),
            (4, "4097"),
            (5, "-0.1"),
            (5, "1.1"),
            (6, "1.1"),
            (6, "NaN"),
            (7, "-0.1"),
            (8, "Infinity"),
            (9, "1"),
        ] {
            app.field = Some((index, text.into()));
            assert!(app.field_key(KeyCode::Enter, None).is_err());
            assert_eq!(&app.authoring_document().unwrap(), created);
        }
    }

    #[test]
    fn lighting_edits_the_sun_and_preserves_co_owned_fog_across_save_play_and_undo() {
        let temp = Temp::new();
        let project = temp.0.join("fog");
        crate::project::create(&project, "Fog").unwrap();
        let mut app = app_with_sun_and_fog(&project);
        let before = app.authoring_document().unwrap();
        app.panel_action(command(Command::Open)).unwrap();
        assert_eq!(app.selected, 0);
        assert_eq!(app.inspector, InspectorMode::Lighting);
        assert_eq!(app.authoring_document().unwrap(), before);
        app.panel_action(command(Command::ToggleMap)).unwrap();
        let created = app.authoring_document().unwrap();
        assert_eq!(
            created.objects[0].components[MAP]["up"],
            serde_json::json!([0., 0., 1.])
        );
        assert_light_fields_rejected(&mut app, &created);
        app.field = None;
        assert!(app.edit_key(KeyCode::KeyL).is_err());
        assert_eq!(app.authoring_document().unwrap(), created);
        app.panel_action(command(Command::Right)).unwrap();
        for (index, text) in [
            (0, "-0.75"),
            (3, "2.5"),
            (4, "512"),
            (5, "0.0002"),
            (6, "0.5"),
            (7, "0.25"),
            (8, "0.75"),
        ] {
            app.panel_action(Action::Field(index)).unwrap();
            app.field = Some((index, text.into()));
            app.field_key(KeyCode::Enter, None).unwrap();
            assert!(app.field.is_none());
        }
        assert_eq!(
            app.authoring_document().unwrap().objects[0].components[LIGHT]["color"],
            serde_json::json!([0.5, 0.25, 0.75])
        );
        app.panel_action(command(Command::NextFilter)).unwrap();
        let ready = app.authoring_document().unwrap();
        let obj = &ready.objects[0];
        assert_eq!(obj.components[MAP]["filter"], "pcf5x5");
        assert_eq!(
            obj.components[LIGHT]["color"],
            serde_json::json!([0.5, 0.25, 0.75])
        );
        assert_eq!(
            obj.components[crate::fog_fields::ID],
            before.objects[0].components[crate::fog_fields::ID]
        );
        assert_eq!(ready.objects[1], before.objects[1]);
        assert_eq!(values(obj)[4], ("Map size".into(), 512.));
        assert_eq!(values(obj)[6], ("Color R".into(), 0.5));
        assert_eq!(values(obj)[8], ("Color B".into(), 0.75));
        assert_eq!(member(obj, 3), Some((LIGHT, "intensity")));
        assert_eq!(member(obj, 5), Some((MAP, "bias")));
        assert_eq!(member(obj, 6), Some((LIGHT, "color")));
        assert_eq!(member(obj, 8), Some((LIGHT, "color")));
        assert_eq!(crate::fog_fields::values(obj).len(), 8);
        app.panel_action(command(Command::ToggleMap)).unwrap();
        assert_eq!(
            app.authoring_document().unwrap().objects[0].components[MAP]["enabled"],
            false
        );
        app.panel_action(command(Command::ToggleMap)).unwrap();
        assert_eq!(app.authoring_document().unwrap(), ready);
        app.panel_action(command(Command::RemoveMap)).unwrap();
        app.panel_action(Action::Tool(Tool::Light)).unwrap();
        assert!(
            !app.authoring_document().unwrap().objects[0]
                .components
                .contains_key(LIGHT)
        );
        app.edit_key(KeyCode::KeyZ).unwrap();
        app.edit_key(KeyCode::KeyZ).unwrap();
        assert_eq!(app.authoring_document().unwrap(), ready);
        app.save_authoring().unwrap();
        app.stop_workers().unwrap();
        let mut reopened = App::from_project(&project).unwrap();
        assert_eq!(reopened.authoring_document().unwrap(), ready);
        reopened.toggle_play().unwrap();
        reopened.panel_action(command(Command::RemoveMap)).unwrap();
        reopened.toggle_play().unwrap();
        assert_eq!(reopened.authoring_document().unwrap(), ready);
        reopened.stop_workers().unwrap();
    }

    #[test]
    fn light_color_edits_without_map_are_undoable_redoable_and_saved() {
        let temp = Temp::new();
        let project = temp.0.join("color");
        crate::project::create(&project, "Color").unwrap();
        let mut app = app_with_sun_and_fog(&project);
        app.panel_action(command(Command::Open)).unwrap();
        app.panel_action(command(Command::Right)).unwrap();
        let initial = app.authoring_document().unwrap();
        for (index, text) in [(4, "1.1"), (5, "NaN"), (6, "-0.1"), (7, "0.5"), (8, "0.5")] {
            app.field = Some((index, text.into()));
            assert!(app.field_key(KeyCode::Enter, None).is_err());
            assert_eq!(app.authoring_document().unwrap(), initial);
        }
        app.field = None;
        for (index, text) in [(4, "0.5"), (5, "0.25"), (6, "0.75")] {
            edit_field(&mut app, index, text);
        }
        let colored = app.authoring_document().unwrap();
        assert_eq!(
            colored.objects[0].components[LIGHT]["color"],
            serde_json::json!([0.5, 0.25, 0.75])
        );
        assert!(!colored.objects[0].components.contains_key(MAP));
        edit_field(&mut app, 6, "0.125");
        let changed = app.authoring_document().unwrap();
        assert_eq!(
            changed.objects[0].components[LIGHT]["color"],
            serde_json::json!([0.5, 0.25, 0.125])
        );
        app.edit_key(KeyCode::KeyZ).unwrap();
        assert_eq!(app.authoring_document().unwrap(), colored);
        app.edit_key(KeyCode::KeyY).unwrap();
        assert_eq!(app.authoring_document().unwrap(), changed);
        app.edit_key(KeyCode::KeyZ).unwrap();
        assert_eq!(app.authoring_document().unwrap(), colored);
        app.save_authoring().unwrap();
        app.stop_workers().unwrap();
        let mut reopened = App::from_project(&project).unwrap();
        assert_eq!(reopened.authoring_document().unwrap(), colored);
        reopened.stop_workers().unwrap();
    }

    #[test]
    fn lighting_rows_map_to_color_fields_without_and_with_shadow_map() {
        let temp = Temp::new();
        let project = temp.0.join("rows");
        crate::project::create(&project, "Rows").unwrap();
        let mut app = app_with_sun_and_fog(&project);
        app.panel_action(command(Command::Open)).unwrap();
        let object = app
            .authoring_document()
            .unwrap()
            .objects
            .into_iter()
            .find(|object| object.components.contains_key(LIGHT))
            .unwrap();
        let labels = |object: &SceneObject| {
            values(object)
                .into_iter()
                .map(|(label, _)| label)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            labels(&object),
            [
                "Dir X",
                "Dir Y",
                "Dir Z",
                "Intensity",
                "Color R",
                "Color G",
                "Color B"
            ]
        );
        assert_eq!(member(&object, 3), Some((LIGHT, "intensity")));
        for index in 4..=6 {
            assert_eq!(member(&object, index), Some((LIGHT, "color")));
        }
        assert_eq!(member(&object, 7), None);
        let mut mapped = object;
        mapped.components.insert(
            MAP.into(),
            serde_json::to_value(DirectionalShadow::default()).unwrap(),
        );
        assert_eq!(
            labels(&mapped),
            [
                "Dir X",
                "Dir Y",
                "Dir Z",
                "Intensity",
                "Map size",
                "Bias",
                "Color R",
                "Color G",
                "Color B"
            ]
        );
        assert_eq!(member(&mapped, 4), Some((MAP, "resolution")));
        assert_eq!(member(&mapped, 5), Some((MAP, "bias")));
        assert_eq!(member(&mapped, 6), Some((LIGHT, "color")));
        assert_eq!(member(&mapped, 8), Some((LIGHT, "color")));
        assert_eq!(member(&mapped, 9), None);
        app.stop_workers().unwrap();
    }

    #[test]
    fn lighting_panel_formats_rgb_and_map_rows_by_presence() {
        let temp = Temp::new();
        let project = temp.0.join("captions");
        crate::project::create(&project, "Captions").unwrap();
        let mut app = app_with_sun_and_fog(&project);
        app.panel_action(command(Command::Open)).unwrap();
        edit_field(&mut app, 4, "0.5");
        let no_map = lighting_captions(&mut app);
        assert!(
            no_map
                .iter()
                .any(|(index, text)| *index == 4 && text.contains("Color R: 0.500")),
            "{no_map:?}"
        );
        assert!(
            no_map
                .iter()
                .any(|(index, text)| *index == 6 && text.contains("Color B: 1.000")),
            "{no_map:?}"
        );
        app.panel_action(command(Command::ToggleMap)).unwrap();
        edit_field(&mut app, 4, "512");
        let with_map = lighting_captions(&mut app);
        assert!(
            with_map
                .iter()
                .any(|(index, text)| *index == 4 && text.contains("Map size: 512")),
            "{with_map:?}"
        );
        assert!(
            with_map
                .iter()
                .any(|(index, text)| *index == 6 && text.contains("Color R: 0.500")),
            "{with_map:?}"
        );
        app.stop_workers().unwrap();
    }

    fn lighting_captions(app: &mut App) -> Vec<(usize, String)> {
        let document = app.authoring_document().unwrap();
        let mut panels = crate::panels::Panels::new().unwrap();
        panels.build_label = Some("Build saved game");
        panels
            .build(
                &document,
                app.selected,
                glam::Vec2::new(1280., 800.),
                false,
                None,
                0,
                false,
                InspectorMode::Lighting,
                "",
                "",
                None,
            )
            .unwrap();
        panels
            .regions
            .iter()
            .filter_map(|(rect, action)| match action {
                Action::Field(index) => panels
                    .labels
                    .borrow()
                    .caption(*rect)
                    .map(|caption| (*index, caption.to_owned())),
                _ => None,
            })
            .collect()
    }

    fn build_lighting_panels(app: &mut App, size: glam::Vec2) {
        let document = app.authoring_document().unwrap();
        let mut panels = crate::panels::Panels::new().unwrap();
        panels.build_label = Some("Build saved game");
        panels.overridden_fields = app.prefab_overridden_fields(&document).unwrap_or_default();
        panels
            .build(
                &document,
                app.selected,
                size,
                false,
                None,
                0,
                false,
                InspectorMode::Lighting,
                "",
                "",
                None,
            )
            .unwrap();
        panels.frame_outcome(voxy_render::RenderOutcome::Presented);
        app.panels = Some(panels);
    }

    fn assert_regions_disjoint(panels: &crate::panels::Panels, size: glam::Vec2) {
        for (i, (rect, action)) in panels.regions.iter().enumerate() {
            let [x, y, w, h] = *rect;
            assert!(
                x >= 0. && y >= 0. && w > 0. && h > 0. && x + w <= size.x && y + h <= size.y,
                "outside {size:?}: {action:?} {rect:?}"
            );
            for (other, button) in &panels.regions[..i] {
                let [u, v, a, b] = *other;
                assert!(
                    x + w <= u || u + a <= x || y + h <= v || v + b <= y,
                    "{action:?} {rect:?} overlaps {button:?} {other:?}"
                );
            }
        }
    }

    fn slider_rect(app: &App, channel: u8) -> [f32; 4] {
        app.panels
            .as_ref()
            .unwrap()
            .regions
            .iter()
            .find(|(_, action)| *action == Action::LightingColorSlider(channel))
            .unwrap_or_else(|| panic!("missing lighting slider {channel}"))
            .0
    }

    fn slider_point(rect: [f32; 4], fraction: f32) -> glam::Vec2 {
        glam::Vec2::new(rect[0] + rect[2] * fraction, rect[1] + rect[3] * 0.5)
    }

    fn authored_light_color(app: &App) -> [f32; 3] {
        serde_json::from_value::<DirectionalLight>(
            app.authoring_document().unwrap().objects[0].components[LIGHT].clone(),
        )
        .unwrap()
        .color
    }

    fn lighting_prefab_app(with_map: bool) -> (App, Temp) {
        let temp = Temp::new();
        let root = &temp.0;
        let model = root.join("mesh.obj");
        std::fs::write(&model, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
        let mut app = App::new(&model, false).unwrap();
        let mut leaf = app.authoring_document().unwrap();
        let components = &mut leaf.objects[0].components;
        components.insert(
            LIGHT.into(),
            serde_json::to_value(DirectionalLight::default()).unwrap(),
        );
        if with_map {
            components.insert(
                MAP.into(),
                serde_json::to_value(DirectionalShadow::default()).unwrap(),
            );
        }
        std::fs::write(root.join("leaf.prefab"), leaf.to_json().unwrap()).unwrap();
        let scene_path = root.join("scene.json");
        std::fs::write(
            &scene_path,
            serde_json::json!({"version":1,"objects":[],"instances":[
                {"id":"outer","asset":"leaf.prefab","parent":null,"overrides":{}}
            ]})
            .to_string(),
        )
        .unwrap();
        app.configure_scene(&scene_path).unwrap();
        app.inspector = InspectorMode::Lighting;
        (app, temp)
    }

    fn prefab_light(app: &App) -> DirectionalLight {
        serde_json::from_value(
            app.authoring_document().unwrap().objects[0].components[LIGHT].clone(),
        )
        .unwrap()
    }

    fn overridden(app: &App) -> BTreeSet<usize> {
        app.prefab_overridden_fields(&app.authoring_document().unwrap())
            .unwrap()
    }

    #[test]
    fn prefab_light_without_map_color_rows_override_and_reset() {
        let (mut app, temp) = lighting_prefab_app(false);
        assert!(overridden(&app).is_empty());
        edit_field(&mut app, 4, "0.5");
        // The RGB vector is an atomic prefab member: any color edit marks all
        // three color rows (4/5/6 without a map) as overridden, never map rows.
        assert_eq!(overridden(&app), BTreeSet::from([4, 5, 6]));
        assert_eq!(prefab_light(&app).color, [0.5, 1., 1.]);
        // Row 6 is Color B when the Map size/Bias rows are absent.
        edit_field(&mut app, 6, "0.25");
        assert_eq!(overridden(&app), BTreeSet::from([4, 5, 6]));
        assert_eq!(prefab_light(&app).color, [0.5, 1., 0.25]);
        // Resetting Color G (row 5) restores the inherited color vector.
        app.panel_action(Action::ResetField(5)).unwrap();
        assert!(overridden(&app).is_empty());
        assert_eq!(prefab_light(&app).color, [1.; 3]);
        edit_field(&mut app, 6, "0.25");
        app.panel_action(Action::ResetField(6)).unwrap();
        assert!(overridden(&app).is_empty());
        let restored = prefab_light(&app);
        assert_eq!(
            (restored.direction, restored.color, restored.intensity),
            ([0.4, 0.8, 1.0], [1.; 3], 0.8)
        );
        // Map-only rows 7/8 do not exist without a shadow map.
        let before = app.authoring_document().unwrap();
        app.field = Some((7, "0.5".into()));
        assert!(app.field_key(KeyCode::Enter, None).is_err());
        app.field = None;
        assert!(app.panel_action(Action::ResetField(7)).is_err());
        assert_eq!(app.authoring_document().unwrap(), before);
        app.stop_workers().unwrap();
        drop(app);
        drop(temp);
    }

    #[test]
    fn prefab_light_with_map_keeps_map_and_color_row_mapping() {
        let (mut app, temp) = lighting_prefab_app(true);
        assert!(overridden(&app).is_empty());
        // With a shadow map, rows 4/5 are Map size/Bias and RGB is 6/7/8.
        for (index, text) in [(6, "0.5"), (7, "0.25"), (8, "0.75")] {
            edit_field(&mut app, index, text);
        }
        assert_eq!(overridden(&app), BTreeSet::from([6, 7, 8]));
        assert_eq!(prefab_light(&app).color, [0.5, 0.25, 0.75]);
        edit_field(&mut app, 4, "512");
        edit_field(&mut app, 5, "0.0002");
        assert_eq!(overridden(&app), BTreeSet::from([4, 5, 6, 7, 8]));
        assert_eq!(
            app.authoring_document().unwrap().objects[0].components[MAP]["resolution"],
            512
        );
        app.panel_action(Action::ResetField(8)).unwrap();
        assert_eq!(prefab_light(&app).color, [1.; 3]);
        assert_eq!(overridden(&app), BTreeSet::from([4, 5]));
        for index in [4, 5] {
            app.panel_action(Action::ResetField(index)).unwrap();
        }
        assert!(overridden(&app).is_empty());
        assert_eq!(
            app.authoring_document().unwrap().objects[0].components[MAP]["resolution"],
            1024
        );
        assert_eq!(prefab_light(&app).color, [1.; 3]);
        app.stop_workers().unwrap();
        drop(app);
        drop(temp);
    }

    #[test]
    fn legacy_light_json_loads_white_and_authored_color_round_trips() {
        let registry = crate::model_registry().unwrap();
        let scene = |light: &str| {
            format!(
                r#"{{"version":1,"objects":[{{"id":"sun","parent":null,"name":"Sun","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{{"editor.light.v1":{light}}}}}]}}"#
            )
        };
        let legacy = voxy_scene::SceneDocument::from_json(&scene(
            r#"{"direction":[0.4,0.8,1.0],"intensity":0.8}"#,
        ))
        .unwrap();
        let loaded = legacy.load(&registry, 4).unwrap();
        let (_, light) = DirectionalLight::active(&loaded.graph).unwrap();
        assert_eq!(light.color, [1.; 3]);
        let captured = loaded.capture(&registry).unwrap();
        assert_eq!(
            captured.objects[0].components[LIGHT]["color"],
            serde_json::json!([1., 1., 1.])
        );
        let colored = voxy_scene::SceneDocument::from_json(&scene(
            r#"{"direction":[0.4,0.8,1.0],"color":[0.25,0.5,0.75],"intensity":0.8}"#,
        ))
        .unwrap();
        let loaded = colored.load(&registry, 4).unwrap();
        let (_, light) = DirectionalLight::active(&loaded.graph).unwrap();
        assert_eq!(light.color, [0.25, 0.5, 0.75]);
        let captured = loaded.capture(&registry).unwrap();
        assert_eq!(
            captured.objects[0].components[LIGHT]["color"],
            serde_json::json!([0.25, 0.5, 0.75])
        );
        let reloaded = captured.load(&registry, 4).unwrap();
        let (_, light) = DirectionalLight::active(&reloaded.graph).unwrap();
        assert_eq!(light.direction, [0.4, 0.8, 1.0]);
        assert_eq!(light.color, [0.25, 0.5, 0.75]);
        assert_eq!(light.intensity, 0.8);
    }

    #[test]
    fn lighting_panel_exposes_presets_and_rgb_sliders_without_moving_fields_or_x11_targets() {
        let temp = Temp::new();
        let project = temp.0.join("layout");
        crate::project::create(&project, "Layout").unwrap();
        let mut app = app_with_sun_and_fog(&project);
        app.panel_action(command(Command::Open)).unwrap();
        for (with_map, expected_fields, rgb, map_rows) in [
            (false, 7usize, [4usize, 5, 6], None),
            (true, 9usize, [6, 7, 8], Some((4usize, 5usize))),
        ] {
            if with_map {
                app.panel_action(command(Command::ToggleMap)).unwrap();
            }
            for size in [
                glam::Vec2::new(1180., 672.),
                glam::Vec2::new(1280., 800.),
                glam::Vec2::new(1920., 1080.),
            ] {
                build_lighting_panels(&mut app, size);
                let panels = app.panels.as_ref().unwrap();
                assert_regions_disjoint(panels, size);
                let captions: Vec<_> = panels
                    .regions
                    .iter()
                    .filter_map(|(rect, action)| match action {
                        Action::Field(index) => panels
                            .labels
                            .borrow()
                            .caption(*rect)
                            .map(|caption| (*index, caption.to_owned())),
                        _ => None,
                    })
                    .collect();
                assert_eq!(captions.len(), expected_fields, "{captions:?}");
                assert_eq!(
                    captions.iter().map(|(index, _)| *index).collect::<Vec<_>>(),
                    (0..expected_fields).collect::<Vec<_>>()
                );
                for (channel, index) in rgb.into_iter().enumerate() {
                    let caption = captions
                        .iter()
                        .find(|(candidate, _)| *candidate == index)
                        .unwrap()
                        .1
                        .clone();
                    assert!(
                        caption.contains(["Color R", "Color G", "Color B"][channel]),
                        "{caption:?}"
                    );
                }
                if let Some((size_row, bias_row)) = map_rows {
                    assert!(captions.iter().any(|(index, caption)| {
                        *index == size_row && caption.contains("Map size")
                    }));
                    assert!(captions.iter().any(|(index, caption)| {
                        *index == bias_row && caption.contains("Bias")
                    }));
                }
                for slot in 0..crate::panels::inspector_modes::COLOR_SWATCH_PRESETS.len() {
                    assert!(
                        panels
                            .regions
                            .iter()
                            .any(|(_, action)| *action == Action::ColorPreset(slot as u8)),
                        "missing preset {slot}"
                    );
                }
                for channel in 0..3u8 {
                    let slider = slider_rect(&app, channel);
                    let field = panels
                        .regions
                        .iter()
                        .find(|(_, action)| *action == Action::Field(rgb[channel as usize]))
                        .unwrap()
                        .0;
                    assert_eq!(slider[1], field[1], "{channel}: {slider:?} {field:?}");
                    assert!(slider[0] >= field[0] + field[2], "{slider:?} {field:?}");
                }
            }
            build_lighting_panels(&mut app, glam::Vec2::new(1280., 800.));
            let panels = app.panels.as_mut().unwrap();
            let expected = if with_map {
                vec![(1220., 341., command(Command::NextFilter))]
            } else {
                vec![
                    (1050., 281., command(Command::Left)),
                    (1120., 311., command(Command::ToggleMap)),
                ]
            };
            for (x, y, expected) in expected {
                assert_eq!(
                    panels.hit(glam::Vec2::new(x, y)),
                    Some(expected),
                    "X11 target at ({x}, {y})"
                );
            }
        }
        app.stop_workers().unwrap();
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers swatch, slider preview/commit/cancel, invalid values, undo/redo and save/load for both layouts"
    )]
    fn lighting_color_swatch_and_slider_drag_commit_atomically_with_undo_redo_save_load() {
        for with_map in [false, true] {
            let temp = Temp::new();
            let project = temp
                .0
                .join(if with_map { "color-map" } else { "color-plain" });
            crate::project::create(&project, "Color").unwrap();
            let mut app = app_with_sun_and_fog(&project);
            app.panel_action(command(Command::Open)).unwrap();
            app.panel_action(command(Command::Right)).unwrap();
            if with_map {
                app.panel_action(command(Command::ToggleMap)).unwrap();
                edit_field(&mut app, 4, "512");
                edit_field(&mut app, 5, "0.002");
            }
            let initial = app.authoring_document().unwrap();
            let initial_map = initial.objects[0].components.get(MAP).cloned();
            let initial_fog = initial.objects[0]
                .components
                .get(crate::fog_fields::ID)
                .cloned();
            let color = |app: &App| {
                serde_json::from_value::<DirectionalLight>(
                    app.authoring_document().unwrap().objects[0].components[LIGHT].clone(),
                )
                .unwrap()
                .color
            };
            let undo_len = |app: &App| app.authoring.history.as_ref().unwrap().undo_len();

            build_lighting_panels(&mut app, glam::Vec2::new(1280., 800.));
            let swatch = app
                .panels
                .as_ref()
                .unwrap()
                .regions
                .iter()
                .find(|(_, action)| *action == Action::ColorPreset(1))
                .unwrap()
                .0;
            let point = glam::Vec2::new(swatch[0] + swatch[2] * 0.5, swatch[1] + swatch[3] * 0.5);
            assert_eq!(
                app.panel_target(point).unwrap(),
                Some(Action::ColorPreset(1))
            );
            let swatch_edits = undo_len(&app);
            app.panel_action(Action::ColorPreset(1)).unwrap();
            assert_eq!(undo_len(&app), swatch_edits + 1);
            assert_eq!(
                color(&app),
                crate::panels::inspector_modes::COLOR_SWATCH_PRESETS[1]
            );
            app.edit_key(KeyCode::KeyZ).unwrap();
            assert_eq!(app.authoring_document().unwrap(), initial);
            app.edit_key(KeyCode::KeyY).unwrap();
            assert_eq!(
                color(&app),
                crate::panels::inspector_modes::COLOR_SWATCH_PRESETS[1]
            );

            build_lighting_panels(&mut app, glam::Vec2::new(1280., 800.));
            let slider = slider_rect(&app, 0);
            let start = app
                .panel_target(slider_point(slider, 0.75))
                .unwrap()
                .unwrap();
            let Action::LightingColorDrag(channel, value) = start else {
                panic!("expected lighting color drag, got {start:?}");
            };
            assert_eq!(channel, 0);
            assert!((value - 0.75).abs() < 1e-4, "{value}");
            let before_drag = app.authoring_document().unwrap();
            let drag_edits = undo_len(&app);
            app.panel_action(start).unwrap();
            assert_eq!(undo_len(&app), drag_edits);
            assert!((color(&app)[0] - 0.75).abs() < 1e-3, "{:?}", color(&app));
            app.preview_drag(slider_point(slider, 0.25)).unwrap();
            assert_eq!(undo_len(&app), drag_edits);
            assert!((color(&app)[0] - 0.25).abs() < 1e-3, "{:?}", color(&app));
            app.finish_drag(true).unwrap();
            assert_eq!(undo_len(&app), drag_edits + 1);
            assert!((color(&app)[0] - 0.25).abs() < 1e-3, "{:?}", color(&app));
            let dragged = app.authoring_document().unwrap();
            assert_eq!(dragged.objects[0].components.get(MAP), initial_map.as_ref());
            assert_eq!(
                dragged.objects[0].components.get(crate::fog_fields::ID),
                initial_fog.as_ref()
            );
            app.edit_key(KeyCode::KeyZ).unwrap();
            assert_eq!(app.authoring_document().unwrap(), before_drag);
            app.edit_key(KeyCode::KeyY).unwrap();
            assert_eq!(app.authoring_document().unwrap(), dragged);

            build_lighting_panels(&mut app, glam::Vec2::new(1280., 800.));
            let slider = slider_rect(&app, 0);
            let start = app
                .panel_target(slider_point(slider, 0.5))
                .unwrap()
                .unwrap();
            let before_cancel = app.authoring_document().unwrap();
            let cancel_edits = undo_len(&app);
            app.panel_action(start).unwrap();
            app.preview_drag(slider_point(slider, 0.9)).unwrap();
            app.finish_drag(false).unwrap();
            assert_eq!(app.authoring_document().unwrap(), before_cancel);
            assert_eq!(undo_len(&app), cancel_edits);
            for invalid in [
                Action::LightingColorDrag(0, f32::NAN),
                Action::LightingColorDrag(0, 1.5),
                Action::LightingColorDrag(3, 0.5),
            ] {
                assert!(app.panel_action(invalid).is_err(), "{invalid:?}");
                assert_eq!(app.authoring_document().unwrap(), before_cancel);
            }
            assert!(app.panel_action(Action::ColorPreset(9)).is_err());
            assert_eq!(app.authoring_document().unwrap(), before_cancel);
            assert_eq!(undo_len(&app), cancel_edits);

            build_lighting_panels(&mut app, glam::Vec2::new(1280., 800.));
            let slider = slider_rect(&app, 0);
            let click = app
                .panel_target(slider_point(slider, 0.6))
                .unwrap()
                .unwrap();
            let before_click = app.authoring_document().unwrap();
            let click_edits = undo_len(&app);
            app.panel_action(click).unwrap();
            assert!((color(&app)[0] - 0.6).abs() < 1e-3, "{:?}", color(&app));
            app.finish_drag(true).unwrap();
            assert_eq!(undo_len(&app), click_edits + 1);
            app.edit_key(KeyCode::KeyZ).unwrap();
            assert_eq!(app.authoring_document().unwrap(), before_click);
            app.edit_key(KeyCode::KeyY).unwrap();

            app.save_authoring().unwrap();
            let saved = app.authoring_document().unwrap();
            app.stop_workers().unwrap();
            let mut reopened = App::from_project(&project).unwrap();
            assert_eq!(reopened.authoring_document().unwrap(), saved);
            reopened.stop_workers().unwrap();
        }
    }

    #[test]
    fn prefab_light_color_swatch_and_slider_track_overrides_and_reset() {
        for with_map in [false, true] {
            let (mut app, temp) = lighting_prefab_app(with_map);
            let color_rows: BTreeSet<usize> = if with_map {
                [6, 7, 8].into()
            } else {
                [4, 5, 6].into()
            };
            assert!(overridden(&app).is_empty());
            build_lighting_panels(&mut app, glam::Vec2::new(1280., 800.));
            app.panel_action(Action::ColorPreset(1)).unwrap();
            assert_eq!(
                prefab_light(&app).color,
                crate::panels::inspector_modes::COLOR_SWATCH_PRESETS[1]
            );
            assert_eq!(overridden(&app), color_rows);
            app.panel_action(Action::ResetField(if with_map { 7 } else { 5 }))
                .unwrap();
            assert!(overridden(&app).is_empty());
            assert_eq!(prefab_light(&app).color, [1.; 3]);
            app.edit_key(KeyCode::KeyZ).unwrap();
            assert_eq!(overridden(&app), color_rows);
            assert_eq!(
                prefab_light(&app).color,
                crate::panels::inspector_modes::COLOR_SWATCH_PRESETS[1]
            );
            build_lighting_panels(&mut app, glam::Vec2::new(1280., 800.));
            let slider = slider_rect(&app, 2);
            let target = app
                .panel_target(slider_point(slider, 0.75))
                .unwrap()
                .unwrap();
            assert!(matches!(
                target,
                Action::LightingColorDrag(2, value) if (value - 0.75).abs() < 1e-4
            ));
            app.panel_action(target).unwrap();
            app.preview_drag(slider_point(slider, 0.5)).unwrap();
            app.finish_drag(true).unwrap();
            let preset = crate::panels::inspector_modes::COLOR_SWATCH_PRESETS[1];
            assert_eq!(prefab_light(&app).color, [preset[0], preset[1], 0.5]);
            assert_eq!(overridden(&app), color_rows);
            app.panel_action(Action::ResetField(if with_map { 8 } else { 6 }))
                .unwrap();
            assert!(overridden(&app).is_empty());
            assert_eq!(prefab_light(&app).color, [1.; 3]);
            app.stop_workers().unwrap();
            drop(app);
            drop(temp);
        }
    }

    #[test]
    fn lighting_slider_visibility_is_consistent_across_narrow_widths() {
        let temp = Temp::new();
        let project = temp.0.join("narrow");
        crate::project::create(&project, "Narrow").unwrap();
        let mut app = app_with_sun_and_fog(&project);
        app.panel_action(command(Command::Open)).unwrap();
        for with_map in [false, true] {
            if with_map {
                app.panel_action(command(Command::ToggleMap)).unwrap();
            }
            let first_rgb = if with_map { 6 } else { 4 };
            for width in [
                560., 577., 580., 590., 597., 599., 600., 1180., 1280., 1920.,
            ] {
                let size = glam::Vec2::new(width, 800.);
                build_lighting_panels(&mut app, size);
                let panels = app.panels.as_ref().unwrap();
                let field_width = crate::panels::side_widths(size).1 - 8.0;
                let slider_count = panels
                    .regions
                    .iter()
                    .filter(|(_, action)| matches!(action, Action::LightingColorSlider(_)))
                    .count();
                let visible = field_width >= 172.0;
                assert_eq!(
                    slider_count,
                    if visible { 3 } else { 0 },
                    "with_map={with_map} width={width} field_width={field_width}"
                );
                for channel in 0..3u8 {
                    let index = first_rgb + usize::from(channel);
                    let field = panels
                        .regions
                        .iter()
                        .find(|(_, action)| *action == Action::Field(index))
                        .unwrap_or_else(|| panic!("missing field {index} at width {width}"))
                        .0;
                    if visible {
                        assert_eq!(field[2], 140.0, "width={width} field={field:?}");
                        let slider = panels
                            .regions
                            .iter()
                            .find(|(_, action)| *action == Action::LightingColorSlider(channel))
                            .unwrap()
                            .0;
                        assert_eq!(
                            slider[1], field[1],
                            "width={width} index={index} channel={channel}: {slider:?} {field:?}"
                        );
                        assert!(slider[0] >= field[0] + field[2]);
                        assert!(
                            (slider[2] - (field_width - 142.0)).abs() < 0.01,
                            "width={width} slider={slider:?}"
                        );
                    } else {
                        assert!(
                            (field[2] - field_width).abs() < 0.01,
                            "width={width} field={field:?} field_width={field_width}"
                        );
                    }
                }
            }
        }
        app.stop_workers().unwrap();
    }

    #[test]
    fn focused_rgb_slider_enter_and_space_step_atomically() {
        use winit::event::ElementState;
        let temp = Temp::new();
        let project = temp.0.join("keyboard-step");
        crate::project::create(&project, "Keyboard Step").unwrap();
        let mut app = app_with_sun_and_fog(&project);
        app.panel_action(command(Command::Open)).unwrap();
        app.panel_action(command(Command::Right)).unwrap();
        edit_field(&mut app, 4, "0.5");
        edit_field(&mut app, 5, "0.25");
        edit_field(&mut app, 6, "0.75");
        for (key, channel) in [(KeyCode::Enter, 0u8), (KeyCode::Space, 1u8)] {
            build_lighting_panels(&mut app, glam::Vec2::new(1280., 800.));
            let panels = app.panels.as_mut().unwrap();
            let action = Action::LightingColorSlider(channel);
            panels.focus.pointer(Some(action)).unwrap();
            assert!(panels.focus.is_focused(action));
            let before = app.authoring_document().unwrap();
            let before_color = authored_light_color(&app);
            let before_edits = app.authoring.history.as_ref().unwrap().undo_len();
            assert!(app.panel_key(key, ElementState::Pressed, false).unwrap());
            assert!(app.panel_key(key, ElementState::Released, false).unwrap());
            let expected =
                ((before_color[usize::from(channel)] + 0.05).min(1.0) * 100.0).round() / 100.0;
            let after = authored_light_color(&app);
            assert!(
                (after[usize::from(channel)] - expected).abs() < 1e-3,
                "{key:?}: {after:?} expected {expected}"
            );
            assert_eq!(
                app.authoring.history.as_ref().unwrap().undo_len(),
                before_edits + 1,
                "{key:?}"
            );
            app.edit_key(KeyCode::KeyZ).unwrap();
            assert_eq!(app.authoring_document().unwrap(), before, "{key:?}");
            app.edit_key(KeyCode::KeyY).unwrap();
        }
        app.stop_workers().unwrap();
    }

    #[test]
    fn play_start_mid_slider_drag_restores_light_and_cancels_preview() {
        let temp = Temp::new();
        let project = temp.0.join("play-mid-drag");
        crate::project::create(&project, "Play Mid Drag").unwrap();
        let mut app = app_with_sun_and_fog(&project);
        app.panel_action(command(Command::Open)).unwrap();
        app.panel_action(command(Command::Right)).unwrap();
        let initial = app.authoring_document().unwrap();
        let initial_color = authored_light_color(&app);
        let initial_edits = app.authoring.history.as_ref().unwrap().undo_len();
        for via_panel in [false, true] {
            build_lighting_panels(&mut app, glam::Vec2::new(1280., 800.));
            let slider = slider_rect(&app, 0);
            let start = app
                .panel_target(slider_point(slider, 0.75))
                .unwrap()
                .unwrap();
            app.panel_action(start).unwrap();
            assert!((authored_light_color(&app)[0] - 0.75).abs() < 1e-3);
            assert!(app.panels.as_ref().unwrap().lighting_drag.is_some());
            assert_eq!(
                app.authoring.history.as_ref().unwrap().undo_len(),
                initial_edits
            );
            if via_panel {
                app.panel_action(Action::Play).unwrap();
            } else {
                app.toggle_play().unwrap();
            }
            assert!(app.play.playing.is_some(), "via_panel={via_panel}");
            let node = app.instances[0];
            assert_eq!(
                app.scene
                    .component::<DirectionalLight>(node)
                    .unwrap()
                    .map(|light| light.color),
                Some(initial_color),
                "play preview light must be restored before runtime starts (via_panel={via_panel})"
            );
            assert!(
                app.panels
                    .as_ref()
                    .is_some_and(|panels| panels.lighting_drag.is_none()),
                "via_panel={via_panel}"
            );
            assert_eq!(
                app.authoring.history.as_ref().unwrap().undo_len(),
                initial_edits,
                "via_panel={via_panel}"
            );
            app.toggle_play().unwrap();
            assert!(app.play.playing.is_none(), "via_panel={via_panel}");
            assert_eq!(
                authored_light_color(&app),
                initial_color,
                "via_panel={via_panel}"
            );
            assert_eq!(
                app.authoring_document().unwrap(),
                initial,
                "via_panel={via_panel}"
            );
        }
        app.stop_workers().unwrap();
    }

    #[test]
    fn lighting_color_drag_value_maps_scaled_physical_pointer() {
        let rect = [100.0, 200.0, 120.0, 19.0];
        assert_eq!(
            lighting_color_drag_value(rect, glam::Vec2::new(340.0, 0.0), 1.0),
            Some(1.0)
        );
        assert_eq!(
            lighting_color_drag_value(rect, glam::Vec2::new(380.0, 0.0), 2.0),
            Some(0.75)
        );
        assert_eq!(
            lighting_color_drag_value(rect, glam::Vec2::new(200.0, 0.0), 2.0),
            Some(0.0)
        );
        assert_eq!(
            lighting_color_drag_value(rect, glam::Vec2::new(f32::NAN, 0.0), 2.0),
            None
        );
        assert_eq!(
            lighting_color_drag_value(rect, glam::Vec2::new(200.0, 0.0), 0.0),
            None
        );
    }

    #[test]
    fn prefab_overridden_lighting_sliders_have_no_narrow_dead_band() {
        let temp = Temp::new();
        let project = temp.0.join("overridden-narrow");
        crate::project::create(&project, "Overridden Narrow").unwrap();
        let mut app = app_with_sun_and_fog(&project);
        app.panel_action(command(Command::Open)).unwrap();
        let document = app.authoring_document().unwrap();
        let mut saw_band = false;
        let mut saw_visible = false;
        for width in (1120..=1200).step_by(5) {
            let size = glam::Vec2::new(width as f32, 800.);
            let mut panels = crate::panels::Panels::new().unwrap();
            panels.build_label = Some("Build saved game");
            panels.overridden_fields = [4, 5, 6].into_iter().collect();
            panels
                .build(
                    &document,
                    app.selected,
                    size,
                    false,
                    None,
                    0,
                    false,
                    InspectorMode::Lighting,
                    "",
                    "",
                    None,
                )
                .unwrap();
            let reset = panels
                .regions
                .iter()
                .find(|(_, action)| *action == Action::ResetField(4))
                .unwrap()
                .0;
            let field_width = crate::panels::side_widths(size).1 - (reset[2] + 12.0);
            let slider_count = panels
                .regions
                .iter()
                .filter(|(_, action)| matches!(action, Action::LightingColorSlider(_)))
                .count();
            let visible = field_width >= 172.0;
            assert_eq!(
                slider_count,
                if visible { 3 } else { 0 },
                "width={width} field_width={field_width}"
            );
            let field = panels
                .regions
                .iter()
                .find(|(_, action)| *action == Action::Field(4))
                .unwrap()
                .0;
            if visible {
                assert_eq!(field[2], 140.0, "width={width} field={field:?}");
                saw_visible = true;
            } else {
                assert!(
                    (field[2] - field_width).abs() < 0.01,
                    "width={width} field={field:?} field_width={field_width}"
                );
            }
            if (160.0..166.0).contains(&field_width) {
                saw_band = true;
                assert!(!visible, "width={width} field_width={field_width}");
            }
        }
        assert!(
            saw_band,
            "sweep did not cover the former 160..165 dead band"
        );
        assert!(saw_visible, "sweep did not cover visible sliders");
        app.stop_workers().unwrap();
    }
}
