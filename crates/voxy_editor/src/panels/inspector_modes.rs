//! Numeric inspector modes (transform, physics, audio, mixer, material, behavior) and action buttons.

use glam::Vec2;
use voxy_render::SpriteBatch;
use voxy_scene::SceneObject;

use super::{Action, Panels};
use crate::InspectorMode;

pub(crate) const COLOR_SWATCH_PRESETS: [[f32; 3]; 5] = [
    [1.00, 1.00, 1.00],
    [0.95, 0.35, 0.25],
    [0.30, 0.85, 0.45],
    [0.25, 0.60, 0.98],
    [1.00, 0.82, 0.30],
];

pub(super) fn material_slider_fill(index: usize, value: f64) -> Option<f32> {
    match index {
        0..=3 => Some((value as f32).clamp(0.0, 1.0)),
        5..=7 => Some(((value as f32 + 1.0) * 0.5).clamp(0.0, 1.0)),
        8 => Some(((value as f32) / 10.0).clamp(0.0, 1.0)),
        _ => None,
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
pub(super) fn collect_mode_values(
    object: &SceneObject,
    inspector: InspectorMode,
    import_config: Option<voxy_gameplay::AudioImportConfig>,
    model_import_config: Option<crate::import::ModelImportConfig>,
) -> Vec<(String, f64)> {
    let (x, y, z) = glam::Quat::from_array(object.rotation).to_euler(glam::EulerRot::XYZ);
    let transform_values = [
        object.translation[0],
        object.translation[1],
        object.translation[2],
        x.to_degrees(),
        y.to_degrees(),
        z.to_degrees(),
        object.scale[0],
        object.scale[1],
        object.scale[2],
    ];
    let transform_labels = [
        "Pos X", "Pos Y", "Pos Z", "Rot X", "Rot Y", "Rot Z", "Scale X", "Scale Y", "Scale Z",
    ];
    let mut values: Vec<(String, f64)> = transform_labels
        .into_iter()
        .zip(transform_values)
        .map(|(label, value)| (label.into(), f64::from(value)))
        .collect();
    match inspector {
        InspectorMode::Physics => {
            values.clear();
            if let Some(body) = object.components.get("game.character.v1") {
                for (index, label) in ["Half X", "Half Y", "Half Z"].into_iter().enumerate() {
                    values.push((
                        label.into(),
                        body["half_extents"][index].as_f64().unwrap_or(0.0),
                    ));
                }
                for (field, label) in [
                    ("speed", "Speed"),
                    ("gravity", "Gravity"),
                    ("jump_speed", "Jump speed"),
                ] {
                    values.push((label.into(), body[field].as_f64().unwrap_or(0.0)));
                }
            } else if let Some(collider) = object.components.get("game.box.v1") {
                for (index, label) in ["Half X", "Half Y", "Half Z"].into_iter().enumerate() {
                    values.push((
                        label.into(),
                        collider["half_extents"][index].as_f64().unwrap_or(0.0),
                    ));
                }
            }
            if let Some(trigger) = object.components.get("game.box-trigger.v1") {
                for (index, label) in ["Trigger half X", "Trigger half Y", "Trigger half Z"]
                    .into_iter()
                    .enumerate()
                {
                    values.push((
                        label.into(),
                        trigger["half_extents"][index].as_f64().unwrap_or(0.),
                    ));
                }
            }
            let layers = object.components.get("game.collision-layers.v1");
            let defaults = voxy_gameplay::CollisionLayers::default();
            for (field, label, default) in [
                ("membership", "Layer bits", defaults.membership),
                ("mask", "Mask bits", defaults.mask),
            ] {
                let value = layers
                    .and_then(|layers| layers[field].as_f64())
                    .unwrap_or(f64::from(default));
                values.push((label.into(), value));
            }
            if let Some(body) = object.components.get("game.liquid-body.v1") {
                values.push(("Mass (kg)".into(), body["mass_kg"].as_f64().unwrap_or(0.)));
                for (axis, label) in ["Velocity X", "Velocity Y", "Velocity Z"]
                    .into_iter()
                    .enumerate()
                {
                    values.push((
                        label.into(),
                        body["initial_velocity_m_s"][axis].as_f64().unwrap_or(0.),
                    ));
                }
            }
            if let Some(body) = object.components.get("game.kinematic-body.v1") {
                for (axis, label) in ["Velocity X", "Velocity Y", "Velocity Z"]
                    .into_iter()
                    .enumerate()
                {
                    values.push((
                        label.into(),
                        body["velocity_m_s"][axis].as_f64().unwrap_or(0.),
                    ));
                }
            }
        }
        InspectorMode::ImportSettings => {
            values.clear();
            if let Some(config) = import_config {
                values.extend([
                    ("Bytes".into(), config.max_input_bytes as f64),
                    ("Frames".into(), config.max_frames as f64),
                    ("Filter work".into(), config.max_filter_evaluations as f64),
                ]);
            } else if let Some(cfg) = model_import_config {
                let b = |flag: bool| if flag { 1.0 } else { 0.0 };
                values.extend([
                    ("Scale".into(), f64::from(cfg.uniform_scale)),
                    ("Swap Y/Z 0/1".into(), b(cfg.swap_yz)),
                    ("Flip V 0/1".into(), b(cfg.flip_v)),
                    ("Linear tex 0/1".into(), b(cfg.texture_linear)),
                    ("Mipmaps 0/1".into(), b(cfg.texture_mips)),
                ]);
            }
        }
        InspectorMode::Mixer => {
            values.clear();
            if let Some(bus) = object.components.get("game.audio-bus.v1") {
                for (key, label) in [("bus", "Bus 0..15"), ("gain", "Gain 0..1")] {
                    values.push((label.into(), bus[key].as_f64().unwrap_or(0.)));
                }
            }
        }
        InspectorMode::Audio => {
            values.clear();
            if let Some(source) = object.components.get("game.audio-source.v1") {
                for (field, label) in [("gain", "Gain"), ("bus", "Bus")] {
                    values.push((label.into(), source[field].as_f64().unwrap_or(0.)));
                }
                for (field, label) in [("looping", "Loop 0/1"), ("spatial", "Spatial 0/1")] {
                    values.push((
                        label.into(),
                        if source[field].as_bool().unwrap_or(false) {
                            1.
                        } else {
                            0.
                        },
                    ));
                }
                for (field, label) in [("near", "Near"), ("far", "Far")] {
                    values.push((label.into(), source[field].as_f64().unwrap_or(0.)));
                }
            }
        }
        InspectorMode::Behavior => {
            values.clear();
            if let Some(motion) = object.components.get("game.angular-motion.v1") {
                for (index, label) in ["Axis X", "Axis Y", "Axis Z"].into_iter().enumerate() {
                    values.push((label.into(), motion["axis"][index].as_f64().unwrap_or(0.)));
                }
                values.push((
                    "Radians/sec".into(),
                    motion["radians_per_second"].as_f64().unwrap_or(0.),
                ));
            }
        }
        InspectorMode::Material => {
            values.clear();
            if let Some(material) = object.components.get("editor.material.v1") {
                for (index, label) in ["Tint R", "Tint G", "Tint B", "Tint A"]
                    .into_iter()
                    .enumerate()
                {
                    values.push((label.into(), material["tint"][index].as_f64().unwrap_or(1.)));
                }
                values.push((
                    "Lit 0/1".into(),
                    if material["lit"].as_bool().unwrap_or(true) {
                        1.
                    } else {
                        0.
                    },
                ));
            }
            if let Some(light) = object.components.get("editor.light.v1") {
                for (index, label) in ["Dir X", "Dir Y", "Dir Z"].into_iter().enumerate() {
                    values.push((
                        label.into(),
                        light["direction"][index].as_f64().unwrap_or(0.5),
                    ));
                }
                values.push((
                    "Intensity".into(),
                    light["intensity"].as_f64().unwrap_or(0.8),
                ));
            }
        }
        InspectorMode::Transform
        | InspectorMode::Components(_)
        | InspectorMode::Collections(_, _)
        | InspectorMode::Registry(_)
        | InspectorMode::Profiler => {}
    }
    values
}

impl Panels {
    pub(super) fn build_material_visual_widgets(
        &mut self,
        batch: &mut SpriteBatch,
        object: &SceneObject,
        playing: bool,
        rx: f32,
        right: f32,
        size: Vec2,
    ) -> Result<(), Box<dyn std::error::Error>> {
        // A directional light has no color field; only material/fog owners get swatches.
        if !object.components.contains_key("editor.material.v1")
            && !object.components.contains_key("scene.fog-volume.v1")
        {
            return Ok(());
        }
        let rgb = if let Some(mat) = object.components.get("editor.material.v1") {
            [
                mat["tint"][0].as_f64().unwrap_or(1.0) as f32,
                mat["tint"][1].as_f64().unwrap_or(1.0) as f32,
                mat["tint"][2].as_f64().unwrap_or(1.0) as f32,
            ]
        } else if let Some(fog) = object.components.get("scene.fog-volume.v1") {
            let s = fog["single_scattering_albedo"].as_f64().unwrap_or(1.0) as f32;
            [s, s, s]
        } else {
            [1.0, 1.0, 1.0]
        };
        Self::solid(
            batch,
            [rx + 6.0, 294.0, 26.0, 22.0],
            size,
            [
                rgb[0].clamp(0.0, 1.0),
                rgb[1].clamp(0.0, 1.0),
                rgb[2].clamp(0.0, 1.0),
                1.0,
            ],
        )?;
        let avail = (right - 40.0).max(50.0);
        let sw = (avail / COLOR_SWATCH_PRESETS.len() as f32 - 3.0).max(12.0);
        for (idx, preset) in COLOR_SWATCH_PRESETS.iter().enumerate() {
            let sx = rx + 36.0 + idx as f32 * (sw + 3.0);
            let rect = [sx, 294.0, sw, 22.0];
            Self::solid(batch, rect, size, [preset[0], preset[1], preset[2], 1.0])?;
            if !playing {
                self.regions.push((rect, Action::ColorPreset(idx as u8)));
            }
        }
        Ok(())
    }

    /// Component-page toggle below the keyboard hints; adding starts the hierarchy target pick.
    fn build_joint_button(
        &mut self,
        batch: &mut SpriteBatch,
        object: &SceneObject,
        rx: f32,
        right: f32,
        size: Vec2,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let has_joint = object
            .components
            .contains_key(crate::joint_authoring::SCHEMA);
        let label = match (has_joint, right < 120.) {
            (true, true) => "Remove joint",
            (false, true) => "Add joint",
            (true, false) => "Remove physics joint",
            (false, false) => "Add physics joint",
        };
        let y = 610.0;
        self.text(
            batch,
            label,
            Vec2::new(rx + 8.0, y + 17.0),
            right - 12.0,
            size,
        )?;
        self.regions.push((
            [rx + 4.0, y, right - 8.0, 23.0],
            Action::Joint(crate::joint_authoring::request_token(object)?),
        ));
        Ok(())
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "inspector footer buttons depend on current inspector mode, playing state, and column layout"
    )]
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    pub(super) fn build_inspector_footer(
        &mut self,
        batch: &mut SpriteBatch,
        object: &SceneObject,
        inspector: InspectorMode,
        playing: bool,
        field: Option<(usize, &str)>,
        rx: f32,
        right: f32,
        size: Vec2,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let audio_mode = inspector == InspectorMode::Audio;
        for (row, label, action) in [
            (
                5,
                if inspector == InspectorMode::Physics {
                    if object.components.contains_key("game.box-trigger.v1") {
                        "Remove box trigger"
                    } else {
                        "Add box trigger"
                    }
                } else if object.components.contains_key("game.follow-camera.v1") {
                    "Remove follow camera"
                } else {
                    "Add follow camera"
                },
                if inspector == InspectorMode::Physics {
                    Action::Trigger
                } else {
                    Action::FollowCamera(crate::camera_authoring::request_token(object)?)
                },
            ),
            (
                3,
                if self.retarget_draft {
                    "Add bone pair"
                } else if inspector == InspectorMode::Physics {
                    if object.components.contains_key("game.liquid-body.v1") {
                        "Remove dynamic body"
                    } else {
                        "Add dynamic body"
                    }
                } else if matches!(
                    inspector,
                    InspectorMode::Audio | InspectorMode::ImportSettings | InspectorMode::Transform
                ) && (object.components.contains_key("game.audio-source.v1")
                    || object.components.contains_key("editor.model.v1")
                    || inspector != InspectorMode::Transform)
                {
                    "Open/reload import settings"
                } else if matches!(inspector, InspectorMode::Components(_)) {
                    if object.components.contains_key("editor.model-animation.v1") {
                        "Remove animation"
                    } else {
                        "Add animation"
                    }
                } else if object.components.contains_key("game.angular-motion.v1") {
                    "Remove angular motion"
                } else {
                    "Add angular motion"
                },
                if matches!(
                    inspector,
                    InspectorMode::Audio | InspectorMode::ImportSettings | InspectorMode::Transform
                ) && (object.components.contains_key("game.audio-source.v1")
                    || object.components.contains_key("editor.model.v1")
                    || inspector != InspectorMode::Transform)
                {
                    Action::AudioSettingsLoad
                } else if self.retarget_draft {
                    Action::RetargetPair(true)
                } else if inspector == InspectorMode::Physics {
                    Action::DynamicBody
                } else if matches!(inspector, InspectorMode::Components(_)) {
                    Action::Animation
                } else {
                    Action::Motion
                },
            ),
            (
                4,
                if self.retarget_draft {
                    "Remove last bone pair"
                } else {
                    match inspector {
                        InspectorMode::Behavior | InspectorMode::ImportSettings => "Audio fields",
                        InspectorMode::Audio => "Mixer fields",
                        InspectorMode::Mixer => "Component fields",
                        InspectorMode::Components(_) => "Collections",
                        InspectorMode::Collections(_, _) => "Registered schemas",
                        InspectorMode::Registry(_) => "CPU/GPU Profiler",
                        InspectorMode::Profiler => "Transform fields",
                        _ => "Behavior fields",
                    }
                },
                if self.retarget_draft {
                    Action::RetargetPair(false)
                } else {
                    Action::Behavior
                },
            ),
            (
                0,
                if self.retarget_draft {
                    "Apply retarget profile"
                } else if inspector == InspectorMode::ImportSettings {
                    "Save import settings"
                } else if inspector == InspectorMode::Mixer {
                    if object.components.contains_key("game.audio-bus.v1") {
                        "Remove audio bus"
                    } else {
                        "Add audio bus"
                    }
                } else if audio_mode {
                    if object.components.contains_key("game.audio-source.v1") {
                        "Remove audio source"
                    } else {
                        "Add audio source"
                    }
                } else if object.components.contains_key("game.character.v1") {
                    "Remove character (C)"
                } else {
                    "Add character (C)"
                },
                if self.retarget_draft {
                    Action::RetargetApply
                } else if inspector == InspectorMode::ImportSettings {
                    Action::AudioSettingsSave
                } else if inspector == InspectorMode::Mixer {
                    Action::AudioBus
                } else if audio_mode {
                    Action::AudioSource
                } else {
                    Action::Character
                },
            ),
            (
                1,
                if self.retarget_draft {
                    "Cancel profile edit"
                } else if matches!(inspector, InspectorMode::Components(_)) {
                    "Edit retarget profile"
                } else if audio_mode {
                    if object.components.contains_key("game.audio-listener.v1") {
                        "Remove audio listener"
                    } else {
                        "Add audio listener"
                    }
                } else if object.components.contains_key("game.box.v1") {
                    "Remove collider (B)"
                } else {
                    "Add collider (B)"
                },
                if self.retarget_draft {
                    Action::RetargetCancel
                } else if matches!(inspector, InspectorMode::Components(_)) {
                    Action::Retarget
                } else if audio_mode {
                    Action::AudioListener
                } else {
                    Action::Collider
                },
            ),
            (
                2,
                if self.retarget_draft {
                    "Remove retarget profile"
                } else if inspector == InspectorMode::Physics {
                    "Transform fields (I)"
                } else {
                    "Physics fields (I)"
                },
                if self.retarget_draft {
                    Action::RetargetRemove
                } else {
                    Action::Physics
                },
            ),
        ] {
            if row == 5
                && (self.retarget_draft
                    || !matches!(
                        inspector,
                        InspectorMode::Components(_) | InspectorMode::Physics
                    ))
            {
                continue;
            }
            let y = 354.0
                + if matches!(inspector, InspectorMode::Components(_)) && !self.retarget_draft {
                    64.0
                } else {
                    0.0
                }
                + row as f32 * 24.0
                + if matches!(inspector, InspectorMode::Collections(_, _)) {
                    30.0
                } else {
                    0.0
                };
            self.text(
                batch,
                label,
                Vec2::new(rx + 8.0, y + 17.0),
                right - 12.0,
                size,
            )?;
            self.regions
                .push(([rx + 4.0, y, right - 8.0, 23.0], action));
        }
        if inspector == InspectorMode::Physics {
            let label = if object.components.contains_key("game.kinematic-body.v1") {
                "Remove kinematic body"
            } else {
                "Add kinematic body"
            };
            let y = 498.0;
            self.text(
                batch,
                label,
                Vec2::new(rx + 8.0, y + 17.0),
                right - 12.0,
                size,
            )?;
            self.regions
                .push(([rx + 4.0, y, right - 8.0, 23.0], Action::KinematicBody));
        }
        if matches!(inspector, InspectorMode::Components(_)) && !self.retarget_draft {
            let character = object.components.contains_key("game.character.v1");
            let joint_width = if character { right * 0.5 } else { right };
            self.build_joint_button(batch, object, rx, joint_width, size)?;
            if character {
                let label = if object
                    .components
                    .contains_key(crate::navigation_authoring::SCHEMA)
                {
                    "Clear goal"
                } else {
                    "Add goal"
                };
                let x = rx + joint_width;
                let width = right - joint_width;
                let y = 610.0;
                self.text(
                    batch,
                    label,
                    Vec2::new(x + 8.0, y + 17.0),
                    width - 12.0,
                    size,
                )?;
                self.regions.push((
                    [x + 4.0, y, width - 8.0, 23.0],
                    Action::NpcDestination(crate::component_fields::morph_edit_token(object)),
                ));
            }
        }
        self.text(
            batch,
            if playing {
                "Authoring values"
            } else if field.is_none() {
                "Tab / Shift+Tab focus"
            } else {
                "Type, Enter applies"
            },
            Vec2::new(
                rx + 8.0,
                if matches!(inspector, InspectorMode::Collections(_, _)) {
                    521.0
                } else if matches!(inspector, InspectorMode::Components(_)) && !self.retarget_draft
                {
                    579.0
                } else if inspector == InspectorMode::Physics && !self.retarget_draft {
                    539.0
                } else {
                    491.0
                },
            ),
            right - 12.0,
            size,
        )?;
        self.text(
            batch,
            if playing {
                "Stop to edit"
            } else if field.is_none() {
                "Enter / Space activate"
            } else {
                "Escape cancels"
            },
            Vec2::new(
                rx + 8.0,
                if matches!(inspector, InspectorMode::Collections(_, _)) {
                    544.0
                } else if matches!(inspector, InspectorMode::Components(_)) && !self.retarget_draft
                {
                    602.0
                } else if inspector == InspectorMode::Physics && !self.retarget_draft {
                    538.0
                } else {
                    514.0
                },
            ),
            right - 12.0,
            size,
        )?;
        Ok(())
    }
}
