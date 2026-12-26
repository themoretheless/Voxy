use super::*;
use crate::{
    App, InspectorMode,
    gizmo::GizmoMode,
    panels::{Action, Panels, Tool},
    ui_design::{self, Command, Widget},
};
use voxy_gameplay::{UiTextAlign, UiTooltip};
use voxy_ui::HitRegion;

pub(super) fn mode(value: InspectorMode) -> &'static str {
    match value {
        InspectorMode::GameUi => "ui",
        InspectorMode::Transform => "transform",
        InspectorMode::Physics => "physics",
        InspectorMode::Material => "material",
        InspectorMode::Lighting => "lighting",
        InspectorMode::Behavior => "behavior",
        InspectorMode::Audio => "audio",
        InspectorMode::Mixer => "mixer",
        InspectorMode::ImportSettings => "import",
        InspectorMode::PartSizes(_) => "part",
        InspectorMode::Components(_) => "components",
        InspectorMode::Collections(..) => "collections",
        InspectorMode::Registry(_) => "registry",
        InspectorMode::Profiler => "profiler",
    }
}

pub(super) fn field_name(index: usize) -> Option<&'static str> {
    [
        "x",
        "y",
        "width",
        "height",
        "layer",
        "opacity",
        "label",
        "text_size",
        "action",
        "tooltip",
        "font",
    ]
    .get(index)
    .copied()
}

// Only explicit, in-process actions can be invoked. Other controls are still
// observable, but a query cannot open an OS dialog or launch a build.
#[cfg(test)]
fn action_id(app: &App, action: Action) -> Option<String> {
    action_id_for(app, action, "")
}

fn action_id_for(app: &App, action: Action, caption: &str) -> Option<String> {
    Some(
        match action {
            Action::Select(index) => {
                return Some(format!("object.{}", app.object_ids.get(index)?.0));
            }
            Action::GameUi(cmd) => match cmd {
                Command::Toggle => "ui.toggle",
                Command::Add(Widget::Label) => "ui.add.label",
                Command::Add(Widget::Panel) => "ui.add.panel",
                Command::Add(Widget::Button) => "ui.add.button",
                Command::Enabled => "ui.enabled",
                Command::Color(index) => return Some(format!("ui.color.{index}")),
                Command::Align(UiTextAlign::Start) => "ui.align.start",
                Command::Align(UiTextAlign::Center) => "ui.align.center",
                Command::Align(UiTextAlign::End) => "ui.align.end",
            },
            Action::Field(index) if app.designing_ui() => {
                return Some(format!("ui.field.{}", field_name(index)?));
            }
            Action::Play => "project.play",
            Action::Save => "project.save",
            Action::PausePlay => "play.pause",
            Action::StepPlay => "play.step",
            Action::Profiler => "view.profiler",
            Action::Duplicate => "object_duplicate",
            Action::AddCube => "object_add_cube",
            Action::AddDecal => "object_add_decal",
            Action::TriggerDecal => "object_trigger_decal",
            Action::AudioReverb => "audio_reverb",
            Action::AudioCone => "audio_cone",
            Action::ColorPreset(slot) => return Some(format!("color.preset.{slot}")),
            Action::LightingColorSlider(channel) => {
                return Some(format!("lighting.color.slider.{channel}"));
            }
            // `Action::Behavior` is dispatched by both the project-tools
            // "Behavior" shortcut (exact caption "Behavior", which enters
            // Behavior mode directly) and the inspector footer mode cycle
            // (captions "Behavior fields", "Audio fields", ...). The caption
            // is the only layout-derived discriminator exposed here; keep the
            // shortcut's id distinct from the footer cycle's `inspect.mode`.
            Action::Behavior if caption == "Behavior" => "inspect.behavior_shortcut",
            Action::Behavior => "inspect.mode",
            Action::FirstObject => "object_first",
            Action::Active => "object_active",
            Action::Tool(tool) => match tool {
                Tool::Transform => "inspect.transform",
                Tool::Components => "inspect.components",
                Tool::Material => "inspect.material",
                Tool::Light => "inspect.light",
                Tool::Lighting(crate::lighting_fields::Command::Open) => "inspect.lighting",
                Tool::Mode(GizmoMode::Translate) => "gizmo.translate",
                Tool::Mode(GizmoMode::Rotate) => "gizmo.rotate",
                Tool::Mode(GizmoMode::Scale) => "gizmo.scale",
                Tool::Snap => "gizmo.snap",
                Tool::Grid => "view.grid",
                Tool::Navmesh => "view.navmesh",
                Tool::Frame => "view.frame",
                Tool::Projection => "view.projection",
                Tool::Undo => "history.undo",
                Tool::Redo => "history.redo",
                _ => return None,
            },
            _ => return None,
        }
        .to_string(),
    )
}

fn value(app: &App, action: Action) -> Option<String> {
    let Action::Field(index) = action else {
        return None;
    };
    if !app.designing_ui() {
        return None;
    }
    let owner = *app.instances.get(app.selected)?;
    let el = app.scene.component::<UiElement>(owner).ok()??;
    let hint = app.scene.component::<UiTooltip>(owner).ok()?;
    ui_design::field_value(el, hint, index).ok()
}

pub(super) struct Control {
    pub id: String,
    pub action: Action,
    pub scripted: bool,
    pub region: HitRegion,
    pub free: geometry::Exposure,
}

impl Control {
    pub fn new(app: &App, panels: &Panels, index: usize) -> ResultOf<Self> {
        let regions = panels.targets();
        let region = regions[index];
        let action = panels
            .focus
            .action_for(region.id)
            .ok_or("missing panel binding")?;
        let id = {
            let labels = panels.labels.borrow();
            action_id_for(app, action, labels.caption(rect(&region)).unwrap_or(""))
        };
        let free = exposure(rect(&region), regions[index + 1..].iter().map(rect));
        Ok(Self {
            scripted: id.is_some(),
            id: id.unwrap_or_else(|| format!("widget.{}", region.id.0)),
            action,
            region,
            free,
        })
    }

    pub fn json(&self, app: &App, panels: &Panels, scale: f32) -> Value {
        let bounds = rect(&self.region);
        let labels = panels.labels.borrow();
        let (role, object, selected) = match self.action {
            Action::Select(i) => (
                "tree_item",
                app.object_ids.get(i),
                Some(i == app.inspected_index() || app.extra_selected.contains(&i)),
            ),
            Action::Field(_) => ("text_field", app.object_ids.get(app.selected), None),
            Action::GameUi(Command::Toggle) => ("toggle", None, Some(app.designing_ui())),
            _ => ("button", None, None),
        };
        let targets = panels.targets();
        let top = panels.target_at(center(bounds)).and_then(|hit| {
            let action = panels.focus.action_for(hit.id)?;
            let region = targets.iter().find(|region| region.id == hit.id)?;
            Some((action, *region))
        });
        let caption = labels.caption(bounds);
        let center_target = top.and_then(|(action, region)| {
            action_id_for(app, action, labels.caption(rect(&region)).unwrap_or(""))
        });
        let active = self.region.enabled && self.free.point.is_some();
        json!({
            "id":self.id,"role":role,"objectId":object,"caption":caption,
            "rect":bounds, "physicalRect":bounds.map(|v|v*scale),
            "centerTarget":center_target,
            "exposedFraction":self.free.fraction,
            "clickPoint":self.free.point.filter(|_|active),
            "enabled":self.region.enabled,"canInvoke":active && self.scripted,
            "focused":panels.focus.focused()==Some(self.region.id),
            "hovered":panels.hovered()==Some(self.region.id),
            "selected":selected,"value":value(app,self.action)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_panels(app: &App) -> Panels {
        let document = app.authoring_document().unwrap();
        let mut panels = Panels::new().unwrap();
        panels
            .build(
                &document,
                app.selected,
                glam::Vec2::new(1280., 720.),
                false,
                None,
                0,
                false,
                app.inspector,
                "",
                "",
                None,
            )
            .unwrap();
        panels.frame_outcome(voxy_render::RenderOutcome::Presented);
        panels
    }

    fn build_project_panels(app: &App) -> Panels {
        let document = app.authoring_document().unwrap();
        let mut panels = Panels::new().unwrap();
        panels.build_label = Some("Build saved game");
        panels.overridden_fields = app.prefab_overridden_fields(&document).unwrap_or_default();
        panels
            .build(
                &document,
                app.selected,
                glam::Vec2::new(1280., 800.),
                false,
                None,
                0,
                false,
                app.inspector,
                "",
                "",
                None,
            )
            .unwrap();
        panels.frame_outcome(voxy_render::RenderOutcome::Presented);
        panels
    }

    fn app_with_light() -> App {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../voxy_render/examples/assets/quad.obj");
        let mut app = App::new(&fixture, false).unwrap();
        let node = app.instances[0];
        app.scene
            .insert_component(node, crate::DirectionalLight::default())
            .unwrap();
        app.commit_authoring().unwrap();
        app.select_only(0);
        app.inspector = InspectorMode::Transform;
        app
    }

    #[test]
    fn audio_reverb_footer_control_is_scripted_and_pressable() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../voxy_render/examples/assets/quad.obj");
        let mut app = App::new(&fixture, false).unwrap();
        app.inspector = InspectorMode::Audio;
        assert_eq!(
            action_id(&app, Action::AudioReverb).as_deref(),
            Some("audio_reverb")
        );
        for action in [Action::AudioSource, Action::AudioListener, Action::AudioBus] {
            assert_eq!(action_id(&app, action), None, "{action:?}");
        }
        for added in [true, false] {
            let panels = build_panels(&app);
            let index = panels
                .regions
                .iter()
                .position(|(_, action)| *action == Action::AudioReverb)
                .expect("audio reverb footer control");
            let control = Control::new(&app, &panels, index).unwrap();
            assert_eq!(control.id, "audio_reverb");
            assert!(control.scripted);
            assert!(control.region.enabled);
            assert!(control.free.point.is_some());
            let json = control.json(&app, &panels, 1.0);
            assert_eq!(json["id"], "audio_reverb");
            assert_eq!(json["canInvoke"], true);
            assert_eq!(json["centerTarget"], "audio_reverb");
            assert!(json["clickPoint"].is_array());
            app.panel_action(control.action).unwrap();
            assert_eq!(
                app.authoring_document().unwrap().objects[0]
                    .components
                    .contains_key("game.audio-reverb.v1"),
                added,
            );
        }
        app.stop_workers().unwrap();
    }

    #[test]
    fn audio_cone_footer_control_is_scripted_and_pressable() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../voxy_render/examples/assets/quad.obj");
        let mut app = App::new(&fixture, false).unwrap();
        app.inspector = InspectorMode::Audio;
        assert_eq!(
            action_id(&app, Action::AudioCone).as_deref(),
            Some("audio_cone")
        );
        for added in [true, false] {
            let panels = build_panels(&app);
            let index = panels
                .regions
                .iter()
                .position(|(_, action)| *action == Action::AudioCone)
                .expect("audio cone footer control");
            let control = Control::new(&app, &panels, index).unwrap();
            assert_eq!(control.id, "audio_cone");
            assert!(control.scripted);
            assert!(control.region.enabled);
            assert!(control.free.point.is_some());
            let json = control.json(&app, &panels, 1.0);
            assert_eq!(json["id"], "audio_cone");
            assert_eq!(json["canInvoke"], true);
            assert_eq!(json["centerTarget"], "audio_cone");
            assert!(json["clickPoint"].is_array());
            app.panel_action(control.action).unwrap();
            assert_eq!(
                app.authoring_document().unwrap().objects[0]
                    .components
                    .contains_key("game.audio-cone.v1"),
                added,
            );
        }
        app.stop_workers().unwrap();
    }

    #[test]
    fn inspector_mode_cycle_control_is_scripted_and_pressable() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../voxy_render/examples/assets/quad.obj");
        let mut app = App::new(&fixture, false).unwrap();
        assert_eq!(
            action_id_for(&app, Action::Behavior, "Behavior fields").as_deref(),
            Some("inspect.mode")
        );
        // The project-tools "Behavior" shortcut shares the action but enters
        // Behavior mode directly, so it gets its own stable id.
        assert_eq!(
            action_id_for(&app, Action::Behavior, "Behavior").as_deref(),
            Some("inspect.behavior_shortcut")
        );
        app.inspector = InspectorMode::Transform;
        let panels = build_panels(&app);
        let behavior_controls = panels
            .regions
            .iter()
            .enumerate()
            .filter(|(_, (_, action))| *action == Action::Behavior)
            .map(|(index, _)| Control::new(&app, &panels, index).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(
            behavior_controls
                .iter()
                .filter(|control| control.id == "inspect.mode")
                .count(),
            1,
            "only the inspector footer mode cycle may own inspect.mode"
        );
        let mode_control = |app: &App| {
            let panels = build_panels(app);
            let indices = panels
                .regions
                .iter()
                .enumerate()
                .filter(|(_, (_, action))| *action == Action::Behavior)
                .map(|(index, _)| index)
                .collect::<Vec<_>>();
            for index in indices {
                let control = Control::new(app, &panels, index).unwrap();
                if control.id == "inspect.mode" {
                    return Some((control, panels));
                }
            }
            None
        };
        for (from, to) in [
            (InspectorMode::Transform, InspectorMode::Behavior),
            (InspectorMode::Behavior, InspectorMode::Audio),
            (InspectorMode::Audio, InspectorMode::Mixer),
        ] {
            app.inspector = from;
            let (control, panels) = mode_control(&app).expect("mode cycle control");
            assert!(control.scripted);
            assert!(control.region.enabled);
            assert!(control.free.point.is_some());
            let json = control.json(&app, &panels, 1.0);
            assert_eq!(json["id"], "inspect.mode");
            assert_eq!(json["canInvoke"], true);
            assert_eq!(json["centerTarget"], "inspect.mode");
            assert!(json["clickPoint"].is_array());
            app.panel_action(control.action).unwrap();
            assert_eq!(app.inspector, to);
        }
        app.stop_workers().unwrap();
    }

    #[test]
    fn lighting_shortcut_probe_id_is_scripted_and_unique() {
        let mut app = app_with_light();
        let panels = build_project_panels(&app);
        let lighting_open = Action::Tool(Tool::Lighting(crate::lighting_fields::Command::Open));
        let index = panels
            .regions
            .iter()
            .position(|(_, action)| *action == lighting_open)
            .expect("lighting shortcut");
        let control = Control::new(&app, &panels, index).unwrap();
        assert_eq!(control.id, "inspect.lighting");
        assert!(control.scripted);
        assert!(control.region.enabled);
        assert!(control.free.point.is_some());
        let json = control.json(&app, &panels, 1.0);
        assert_eq!(json["canInvoke"], true);
        assert_eq!(json["centerTarget"], "inspect.lighting");
        assert!(json["clickPoint"].is_array());
        let transform_ids: Vec<String> = (0..panels.regions.len())
            .map(|index| Control::new(&app, &panels, index).unwrap().id)
            .collect();
        let mut unique = std::collections::BTreeSet::new();
        for id in &transform_ids {
            assert!(
                unique.insert(id.clone()),
                "duplicate transform control id {id}"
            );
        }
        assert!(unique.contains("inspect.lighting"));
        app.panel_action(lighting_open).unwrap();
        assert_eq!(app.inspector, InspectorMode::Lighting);
        app.stop_workers().unwrap();
    }

    #[test]
    fn lighting_color_probe_ids_are_scripted_unique_and_targeted() {
        let mut app = app_with_light();
        let lighting_open = Action::Tool(Tool::Lighting(crate::lighting_fields::Command::Open));
        app.panel_action(lighting_open).unwrap();
        assert_eq!(app.inspector, InspectorMode::Lighting);
        let panels = build_project_panels(&app);
        for slot in 0..crate::panels::inspector_modes::COLOR_SWATCH_PRESETS.len() {
            let action = Action::ColorPreset(slot as u8);
            let index = panels
                .regions
                .iter()
                .position(|(_, candidate)| *candidate == action)
                .unwrap_or_else(|| panic!("missing preset {slot}"));
            let control = Control::new(&app, &panels, index).unwrap();
            assert_eq!(control.id, format!("color.preset.{slot}"));
            assert!(control.scripted);
            let json = control.json(&app, &panels, 1.0);
            assert_eq!(json["canInvoke"], true);
            assert_eq!(json["centerTarget"], format!("color.preset.{slot}"));
        }
        for channel in 0..3u8 {
            let action = Action::LightingColorSlider(channel);
            let index = panels
                .regions
                .iter()
                .position(|(_, candidate)| *candidate == action)
                .unwrap_or_else(|| panic!("missing slider {channel}"));
            let control = Control::new(&app, &panels, index).unwrap();
            assert_eq!(control.id, format!("lighting.color.slider.{channel}"));
            assert!(control.scripted);
            let json = control.json(&app, &panels, 1.0);
            assert_eq!(json["canInvoke"], true);
            assert_eq!(
                json["centerTarget"],
                format!("lighting.color.slider.{channel}")
            );
            let click = glam::Vec2::from_array(control.free.point.unwrap());
            let mapped = panels
                .lighting_color_drag_target(Some(action), click)
                .unwrap();
            let Some(Action::LightingColorDrag(mapped_channel, value)) = mapped else {
                panic!("slider {channel} did not map to drag: {mapped:?}");
            };
            assert_eq!(mapped_channel, channel);
            assert!((0.0..=1.0).contains(&value), "{value}");
            let rect = panels.regions[index].0;
            let scaled = control.json(&app, &panels, 2.0);
            for (axis, expected) in rect.into_iter().enumerate() {
                let actual = scaled["physicalRect"][axis].as_f64().unwrap() as f32;
                assert!(
                    (actual - expected * 2.0).abs() < 0.01,
                    "channel={channel} axis={axis} scaled={scaled}"
                );
            }
            assert_eq!(scaled["clickPoint"], json["clickPoint"]);
            let physical_value =
                crate::lighting_fields::lighting_color_drag_value(rect, click * 2.0, 2.0).unwrap();
            assert!(
                (physical_value - value).abs() < 1e-4,
                "channel={channel}: {physical_value} vs {value}"
            );
        }
        let lighting_ids: Vec<String> = (0..panels.regions.len())
            .map(|index| Control::new(&app, &panels, index).unwrap().id)
            .collect();
        let mut unique = std::collections::BTreeSet::new();
        for id in &lighting_ids {
            assert!(
                unique.insert(id.clone()),
                "duplicate lighting control id {id}"
            );
        }
        for expected in [
            "color.preset.0",
            "color.preset.4",
            "lighting.color.slider.0",
            "lighting.color.slider.1",
            "lighting.color.slider.2",
        ] {
            assert!(unique.contains(expected), "missing probe id {expected}");
        }
        app.stop_workers().unwrap();
    }
}
