//! Project actions share the same rectangles for display, pointer and keyboard focus.
use super::{Action, Panels, chrome};
use crate::{
    InspectorMode,
    gizmo::GizmoMode,
    lighting_fields::{CASTER, Command, LIGHT, MAP},
};
use glam::Vec2;
use voxy_render::SpriteBatch;
use voxy_scene::SceneObject;

type Draw = Result<(), Box<dyn std::error::Error>>;
const SECTION: f32 = 27.;
const ROW: f32 = 29.;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tool {
    Mode(GizmoMode),
    Snap,
    Grid,
    Navmesh,
    Frame,
    Projection,
    StoreView,
    OpenSave,
    Undo,
    Redo,
    #[cfg(feature = "project-browser")]
    AnimationGraph,
    #[cfg(feature = "project-browser")]
    BindGraph,
    #[cfg(feature = "project-browser")]
    RemoveGraph,
    Material,
    Light,
    Lighting(Command),
    Components,
    Transform,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct ToolState {
    pub mode: GizmoMode,
    pub snap: bool,
    pub grid: bool,
    pub navmesh: bool,
    pub perspective: bool,
    pub has_light: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub saved: bool,
    #[cfg(feature = "project-browser")]
    pub graph_available: bool,
}

struct Rail<'a> {
    panels: &'a mut Panels,
    batch: &'a mut SpriteBatch,
    size: Vec2,
    origin: Vec2,
    width: f32,
}

impl Rail<'_> {
    fn section(&mut self, name: &str) -> Draw {
        let Vec2 { x, y } = self.origin;
        Panels::solid(
            self.batch,
            [x + 8., y, self.width - 16., 1.],
            self.size,
            chrome::OUTLINE,
        )?;
        self.panels.label(
            self.batch,
            name,
            Vec2::new(x + 12., y + 19.),
            self.width - 22.,
            self.size,
            chrome::MUTED,
        )?;
        self.origin.y += SECTION;
        Ok(())
    }

    fn row(&mut self, buttons: &[(&str, Action, bool)]) -> Draw {
        let Vec2 { x, y } = self.origin;
        let cell = (self.width - 10.) / buttons.len() as f32;
        let tools = self.panels.tools;
        for (i, &(label, action, enabled)) in buttons.iter().enumerate() {
            let left = (x + 5. + cell * i as f32).round();
            let right = (x + 5. + cell * (i + 1) as f32).round();
            let r = [left, y, right - left, ROW - 3.];
            let active = match action {
                Action::Tool(Tool::Mode(m)) => m == tools.mode,
                Action::Tool(Tool::Snap) => tools.snap,
                Action::Tool(Tool::Grid) => tools.grid,
                Action::Tool(Tool::Navmesh) => tools.navmesh,
                _ => false,
            };
            if active && enabled {
                Panels::tile(
                    self.batch,
                    [left + 2., y, r[2] - 4., r[3] - 1.],
                    self.size,
                    chrome::SELECTED,
                )?;
                self.panels.label(
                    self.batch,
                    label,
                    Vec2::new(left + 9., y + 17.),
                    r[2] - 14.,
                    self.size,
                    chrome::MINT,
                )?;
            } else {
                self.panels
                    .toolbar_button(self.batch, self.size, r, label, action, enabled)?;
            }
            if enabled {
                self.panels.regions.push((r, action));
            }
        }
        self.origin.y += ROW;
        Ok(())
    }

    fn lighting_color_row(
        &mut self,
        presets: &[[f32; 3]],
        buttons: &[(&str, Action, bool)],
    ) -> Draw {
        let y = self.origin.y;
        let left = self.origin.x + 5.0;
        let right = self.origin.x + self.width - 5.0;
        let wide = self.width >= 260.0;
        let swatch = if wide { 16.0 } else { 13.0 };
        let gap = if wide { 3.0 } else { 2.0 };
        let strip = presets.len() as f32 * swatch + presets.len().saturating_sub(1) as f32 * gap;
        for (index, preset) in presets.iter().enumerate() {
            let rect = [
                left + index as f32 * (swatch + gap),
                y + (26.0 - swatch) * 0.5,
                swatch,
                swatch,
            ];
            Panels::solid(
                self.batch,
                rect,
                self.size,
                [preset[0], preset[1], preset[2], 1.0],
            )?;
            self.panels
                .regions
                .push((rect, Action::ColorPreset(index as u8)));
        }
        let buttons_left = left + strip + 5.0;
        let count = buttons.len().max(1) as f32;
        let cell = (right - buttons_left - 3.0 * (count - 1.0)) / count;
        for (index, &(label, action, enabled)) in buttons.iter().enumerate() {
            let rect = [
                (buttons_left + index as f32 * (cell + 3.0)).round(),
                y,
                cell.round().max(1.0),
                ROW - 3.0,
            ];
            self.panels
                .toolbar_button(self.batch, self.size, rect, label, action, enabled)?;
            if enabled {
                self.panels.regions.push((rect, action));
            }
        }
        self.origin.y += ROW;
        Ok(())
    }
}

impl Panels {
    pub(super) fn project_bar_height(&self, size: Vec2, width: f32, playing: bool) -> Option<f32> {
        if width < 192.
            || super::project_header_height(size) == 0.
            || playing
            || self.build_label.is_none()
            || self.load_status.is_some()
        {
            return None;
        }
        Some(3. * SECTION + 11. * ROW)
    }

    pub(super) fn project_bar(
        &mut self,
        batch: &mut SpriteBatch,
        size: Vec2,
        bounds: [f32; 2],
        selected: bool,
        parent_mode: bool,
        prefab: &str,
    ) -> Draw {
        let [width, height] = bounds;
        let build = self.build_label.unwrap_or("Building game…");
        let ready = build == "Build saved game";
        let mut bar = Rail {
            panels: self,
            batch,
            size,
            origin: Vec2::new(0., size.y - height),
            width,
        };
        bar.section("Objects")?;
        #[cfg(feature = "project-browser")]
        bar.row(&[
            ("+ Cube", Action::AddCube, ready),
            ("Import…", Action::ImportModel, ready),
        ])?;
        #[cfg(not(feature = "project-browser"))]
        bar.row(&[("+ Add cube", Action::AddCube, ready)])?;
        bar.row(&[("+ Decal", Action::AddDecal, true)])?;
        bar.row(&[("Trigger decal", Action::TriggerDecal, selected)])?;
        bar.row(&[
            (
                if selected { "Duplicate" } else { "+ Empty" },
                Action::Duplicate,
                true,
            ),
            ("Delete", Action::Delete, selected),
        ])?;
        bar.row(&[(
            if parent_mode {
                "Choose parent in tree"
            } else {
                "Parent / detach"
            },
            Action::Parent,
            selected,
        )])?;
        bar.section("Prefabs")?;
        bar.row(&[(prefab, Action::PrefabChoice, true)])?;
        bar.row(&[
            ("Place", Action::PlacePrefab, true),
            ("Create", Action::CreatePrefab, selected),
        ])?;
        bar.row(&[
            ("Revert", Action::RevertPrefab, selected),
            ("Apply", Action::ApplyPrefab, selected),
        ])?;
        bar.section("History")?;
        let tools = bar.panels.tools;
        bar.row(&[
            (
                &format!("{}  Undo  Z", super::icons::UNDO),
                Action::Tool(Tool::Undo),
                tools.can_undo,
            ),
            (
                &format!("{}  Redo  Y", super::icons::REDO),
                Action::Tool(Tool::Redo),
                tools.can_redo,
            ),
        ])?;
        let settings = bar.panels.import_settings;
        bar.row(&[(
            if settings {
                "Read settings    F9"
            } else {
                "Reload scene    F9"
            },
            Action::Load,
            true,
        )])?;
        bar.row(&[("Open saved game…", Action::Tool(Tool::OpenSave), ready)])?;
        Ok(())
    }

    pub(super) fn project_inspector(
        &mut self,
        batch: &mut SpriteBatch,
        size: Vec2,
        width: f32,
        object: &SceneObject,
        mode: InspectorMode,
    ) -> Draw {
        let mut bar = Rail {
            panels: self,
            batch,
            size,
            origin: Vec2::new(size.x - width, 355.),
            width,
        };
        let cmd = |label, action| (label, Action::Tool(action), true);
        bar.section("Viewport")?;
        bar.row(&[
            cmd("Move", Tool::Mode(GizmoMode::Translate)),
            cmd("Rotate", Tool::Mode(GizmoMode::Rotate)),
            cmd("Scale", Tool::Mode(GizmoMode::Scale)),
        ])?;
        bar.row(&[
            cmd("Snap   N", Tool::Snap),
            cmd("Grid", Tool::Grid),
            cmd("Navmesh", Tool::Navmesh),
        ])?;
        bar.row(&[
            cmd("Focus   F", Tool::Frame),
            cmd(
                if bar.panels.tools.perspective {
                    "To ortho"
                } else {
                    "Perspective"
                },
                Tool::Projection,
            ),
        ])?;
        bar.row(&[cmd("Use view as game camera", Tool::StoreView)])?;
        bar.component_tools(object, mode)
    }
}

impl Panels {
    pub(super) fn lighting_controls(
        &mut self,
        batch: &mut SpriteBatch,
        size: Vec2,
        width: f32,
        object: &SceneObject,
        mode: InspectorMode,
    ) -> Draw {
        let components = &object.components;
        let cmd = |label, action| (label, Action::Tool(Tool::Lighting(action)), true);
        let rows = if mode == InspectorMode::Lighting && components.contains_key(LIGHT) {
            crate::lighting_fields::values(object).len()
        } else {
            0
        };
        let mut bar = Rail {
            panels: self,
            batch,
            size,
            origin: Vec2::new(
                size.x - width,
                if rows > 0 {
                    116. + rows as f32 * 20. + 1.
                } else {
                    242.
                },
            ),
            width,
        };
        if mode == InspectorMode::Lighting && components.contains_key(LIGHT) {
            bar.row(&[
                cmd("Left", Command::Left),
                cmd("High", Command::High),
                cmd("Right", Command::Right),
            ])?;
            if let Some(map) = components.get(MAP) {
                let toggle = if map["enabled"] == true {
                    "Shadows on"
                } else {
                    "Shadows off"
                };
                let filter = match map["filter"].as_str() {
                    Some("pcf3x3") => "PCF 3x3",
                    Some("pcf5x5") => "PCF 5x5",
                    _ => "Hard edge",
                };
                bar.lighting_color_row(
                    &crate::panels::inspector_modes::COLOR_SWATCH_PRESETS,
                    &[
                        cmd(toggle, Command::ToggleMap),
                        cmd(filter, Command::NextFilter),
                    ],
                )?;
            } else {
                bar.lighting_color_row(
                    &crate::panels::inspector_modes::COLOR_SWATCH_PRESETS,
                    &[cmd("Add shadow map", Command::ToggleMap)],
                )?;
            }
        } else if mode == InspectorMode::Material
            && !components.contains_key(LIGHT)
            && let Some(material) = components.get("editor.material.v1")
        {
            bar.origin.y = 253.;
            let lit = if material["lit"] == true {
                "Lit"
            } else {
                "Unlit"
            };
            let mut actions = vec![cmd(lit, Command::ToggleLit)];
            if components.contains_key("editor.model.v1")
                && !components.contains_key("game.liquid-body.v1")
            {
                let cast = if components
                    .get(CASTER)
                    .is_some_and(|data| data["enabled"] == true)
                {
                    "Casts shadow"
                } else {
                    "Cast off"
                };
                actions.push(cmd(cast, Command::ToggleCaster));
            }
            bar.row(&actions)?;
        }
        Ok(())
    }
}

impl Rail<'_> {
    fn component_tools(&mut self, object: &SceneObject, mode: InspectorMode) -> Draw {
        let has = |name: &str| object.components.contains_key(name);
        let cmd = |label, action| (label, Action::Tool(action), true);
        self.section("Components")?;
        self.row(&[
            if matches!(mode, InspectorMode::Material | InspectorMode::Lighting) {
                cmd("Transform", Tool::Transform)
            } else {
                cmd(
                    if crate::fog_fields::shown(object) {
                        "Fog"
                    } else {
                        "Material"
                    },
                    Tool::Material,
                )
            },
            if mode == InspectorMode::Lighting && has(MAP) {
                cmd("Remove map", Tool::Lighting(Command::RemoveMap))
            } else if mode == InspectorMode::Lighting && has(LIGHT) {
                cmd("Remove light", Tool::Light)
            } else if has(LIGHT) || self.panels.tools.has_light {
                cmd("Lighting", Tool::Lighting(Command::Open))
            } else {
                cmd("Add light", Tool::Light)
            },
        ])?;
        self.row(&[
            (
                if has("game.character.v1") {
                    "− Character"
                } else {
                    "+ Character"
                },
                Action::Character,
                true,
            ),
            (
                if has("game.box.v1") {
                    "− Collider"
                } else {
                    "+ Collider"
                },
                Action::Collider,
                true,
            ),
        ])?;
        self.row(&[
            ("Physics", Action::Physics, true),
            ("Behavior", Action::Behavior, true),
        ])?;
        let imports = has("editor.model.v1") || has("game.audio-source.v1");
        self.row(&[
            if self.panels.part.is_some() {
                ("Part sizes", Action::PartSizes(0), true)
            } else if imports {
                ("Import options", Action::AudioSettingsLoad, true)
            } else if has("game.angular-motion.v1") {
                ("− Motion", Action::Motion, true)
            } else {
                ("+ Motion", Action::Motion, true)
            },
            cmd("All types…", Tool::Components),
        ])?;
        self.row(&[(
            if has("game.follow-camera.v1") {
                "Remove follow camera"
            } else {
                "Follow target…"
            },
            Action::FollowCamera(crate::camera_authoring::request_token(object)?),
            true,
        )])?;
        if self.origin.y + ROW <= self.size.y {
            let animation = (
                if has("editor.model-animation.v1") {
                    "− Animation"
                } else {
                    "+ Animation"
                },
                Action::Animation,
                true,
            );
            if imports {
                let motion = if has("game.angular-motion.v1") {
                    "− Motion"
                } else {
                    "+ Motion"
                };
                self.row(&[animation, (motion, Action::Motion, true)])?;
            } else {
                self.row(&[animation])?;
            }
        }
        #[cfg(feature = "project-browser")]
        self.graph_tools(object)?;
        Ok(())
    }

    #[cfg(feature = "project-browser")]
    fn graph_tools(&mut self, object: &SceneObject) -> Draw {
        let has = |name: &str| object.components.contains_key(name);
        let cmd = |label, action| (label, Action::Tool(action), true);
        if self.panels.tools.graph_available && self.origin.y + ROW <= self.size.y {
            self.row(&[cmd("Animation graph…", Tool::AnimationGraph)])?;
            if self.origin.y + ROW <= self.size.y && has("editor.model.v1") {
                if has(crate::ModelAnimationGraph::CODEC) {
                    self.row(&[
                        cmd("Rebind…", Tool::BindGraph),
                        cmd("Detach graph", Tool::RemoveGraph),
                    ])?;
                } else {
                    self.row(&[cmd("Bind saved graph…", Tool::BindGraph)])?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_scene::SceneDocument;

    fn assert_disjoint(panels: &Panels, size: Vec2) {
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

    #[test]
    fn project_controls_have_distinct_keyboard_and_mouse_targets() {
        let mut document = SceneDocument::from_json(r#"{"version":1,"objects":[{"id":"haze","parent":null,"name":"Облако","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{}}]}"#).unwrap();
        let mut panels = Panels::new().unwrap();
        panels.build_label = Some("Build saved game");
        panels.package_run_label = Some("Run built game");
        for size in [
            Vec2::new(1180., 672.),
            Vec2::new(1280., 800.),
            Vec2::new(1920., 1080.),
        ] {
            for mode in [
                InspectorMode::Transform,
                InspectorMode::Material,
                InspectorMode::Lighting,
            ] {
                let object = &mut document.objects[0];
                object.components.insert(
                    LIGHT.into(),
                    serde_json::to_value(crate::DirectionalLight::default()).unwrap(),
                );
                object.components.insert(
                    MAP.into(),
                    serde_json::to_value(crate::DirectionalShadow::default()).unwrap(),
                );
                object.components.insert(
                    crate::fog_fields::ID.into(),
                    serde_json::to_value(voxy_scene::FogVolume::default()).unwrap(),
                );
                panels
                    .build(
                        &document, 0, size, false, None, 0, false, mode, "", "", None,
                    )
                    .unwrap();
                assert_disjoint(&panels, size);
                let find = |a| panels.regions.iter().any(|(_, action)| *action == a);
                for action in [
                    Action::BuildGame,
                    Action::RunBuiltGame,
                    Action::Play,
                    Action::AddCube,
                    Action::AddDecal,
                    Action::TriggerDecal,
                    Action::Tool(Tool::OpenSave),
                    Action::Tool(Tool::Grid),
                    Action::Tool(Tool::Navmesh),
                    Action::Tool(Tool::StoreView),
                ] {
                    assert!(find(action), "missing {action:?} at {size:?}");
                }
                if mode == InspectorMode::Material {
                    assert!(find(Action::ColorPreset(4)) && find(Action::Field(7)));
                }
                if mode == InspectorMode::Lighting {
                    assert!(find(Action::Field(5)) && find(Action::Field(6)));
                    assert!(find(Action::Field(7)) && find(Action::Field(8)));
                    for action in [
                        Command::Left,
                        Command::Right,
                        Command::High,
                        Command::ToggleMap,
                        Command::NextFilter,
                        Command::RemoveMap,
                    ] {
                        assert!(find(Action::Tool(Tool::Lighting(action))));
                    }
                } else {
                    assert!(find(Action::Tool(Tool::Lighting(Command::Open))));
                }
            }
        }
    }

    #[test]
    fn decal_component_fields_use_human_readable_labels() {
        let decal = r#"{"version":1,"objects":[{"id":"decal","parent":null,"name":"Decal 1","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.decal-3d.v1":{"size":[1,1],"color":[1,1,1,1],"lifetime":5.0,"fade":true}}}]}"#;
        let trigger = r#"{"version":1,"objects":[{"id":"trigger","parent":null,"name":"Trigger","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.trigger-decal-3d.v1":{"decal":{"size":[1,1],"color":[1,1,1,1],"lifetime":5.0,"fade":true},"despawn_on_exit":true}}}]}"#;
        for (json, expected) in [
            (
                decal,
                vec![
                    "Color R",
                    "Color G",
                    "Color B",
                    "Color A",
                    "Size X",
                    "Size Y",
                    "Lifetime (s)",
                    "Fade with lifetime",
                ],
            ),
            (
                trigger,
                vec![
                    "Decal Color R",
                    "Decal Color G",
                    "Decal Color B",
                    "Decal Color A",
                    "Decal Size X",
                    "Decal Size Y",
                    "Decal Lifetime (s)",
                    "Decal Fade with lifetime",
                    "Despawn on trigger exit",
                ],
            ),
        ] {
            let document = SceneDocument::from_json(json).unwrap();
            let mut panels = Panels::new().unwrap();
            let mut captions = Vec::new();
            for page in 0..2 {
                panels
                    .build(
                        &document,
                        0,
                        Vec2::new(1280., 800.),
                        false,
                        None,
                        0,
                        false,
                        InspectorMode::Components(page),
                        "Texture: none",
                        "Prefab",
                        None,
                    )
                    .unwrap();
                for (rect, action) in &panels.regions {
                    if matches!(action, Action::Field(_))
                        && let Some(caption) = panels.labels.borrow().caption(*rect)
                    {
                        captions.push(caption.to_owned());
                    }
                }
            }
            for label in expected {
                assert!(
                    captions.iter().any(|caption| caption.contains(label)),
                    "missing {label} in {captions:?}"
                );
            }
            assert!(
                !captions.iter().any(|caption| caption.contains("/color/")),
                "raw path leaked in {captions:?}"
            );
        }
    }

    #[test]
    fn project_bar_exposes_readable_decal_actions() {
        let document = SceneDocument::from_json(r#"{"version":1,"objects":[{"id":"root","parent":null,"name":"Root","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{}}]}"#).unwrap();
        let mut panels = Panels::new().unwrap();
        panels.build_label = Some("Build saved game");
        panels.package_run_label = Some("Run built game");
        for size in [Vec2::new(1180., 672.), Vec2::new(1920., 1080.)] {
            panels
                .build(
                    &document,
                    0,
                    size,
                    false,
                    None,
                    0,
                    false,
                    InspectorMode::Transform,
                    "",
                    "",
                    None,
                )
                .unwrap();
            for (action, label) in [
                (Action::AddDecal, "+ Decal"),
                (Action::TriggerDecal, "Trigger decal"),
            ] {
                let (rect, _) = panels
                    .regions
                    .iter()
                    .find(|(_, candidate)| *candidate == action)
                    .unwrap_or_else(|| panic!("missing {action:?} at {size:?}"));
                let caption = panels.labels.borrow().caption(*rect).unwrap().to_owned();
                assert!(
                    caption.contains(label),
                    "clipped {label:?} at {size:?}: {caption:?}"
                );
            }
        }
    }

    #[test]
    fn animated_texture_controls_have_only_visible_focus_and_pointer_targets() {
        let document=SceneDocument::from_json(r#"{"version":1,"objects":[{"id":"fox","parent":null,"name":"Fox","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"editor.model.v1":"fox"}}]}"#).unwrap();
        let mut panels = Panels::new().unwrap();
        panels.build_label = Some("Build saved game");
        panels.package_run_label = Some("Run built game");
        panels.model_import_config = Some((
            Default::default(),
            crate::audio_settings::ModelFields::Texture,
        ));
        for size in [
            Vec2::new(640., 672.),
            Vec2::new(1180., 672.),
            Vec2::new(1280., 800.),
        ] {
            panels
                .build(
                    &document,
                    0,
                    size,
                    false,
                    None,
                    0,
                    false,
                    InspectorMode::ImportSettings,
                    "",
                    "",
                    None,
                )
                .unwrap();
            assert_disjoint(&panels, size);
            panels.frame_outcome(voxy_render::RenderOutcome::Presented);
            let fields: Vec<_> = panels
                .regions
                .iter()
                .filter_map(|(r, a)| {
                    if let Action::Field(i) = a {
                        Some((*i, *r))
                    } else {
                        None
                    }
                })
                .collect();
            assert_eq!(
                fields.iter().map(|(i, _)| *i).collect::<Vec<_>>(),
                [3, 4, 5, 6]
            );
            for (i, [x, y, w, h]) in fields {
                assert_eq!(
                    panels.hit(Vec2::new(x + w / 2., y + h / 2.)),
                    Some(Action::Field(i))
                );
            }
            panels.focus.pointer(Some(Action::Field(3))).unwrap();
            for i in [4, 5, 6] {
                panels.focus.traverse(false);
                assert!(panels.focus.is_focused(Action::Field(i)));
            }
            panels.focus.traverse(true);
            assert!(panels.focus.is_focused(Action::Field(5)));
        }
    }
}
