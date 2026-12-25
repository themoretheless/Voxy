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

pub(super) fn material_slider_fill(
    object: &SceneObject,
    mode: InspectorMode,
    index: usize,
    value: f64,
) -> Option<f32> {
    let index = match mode {
        InspectorMode::Lighting => index + 5,
        InspectorMode::Material if !crate::fog_fields::shown(object) => {
            if object.components.contains_key("editor.material.v1") {
                index
            } else {
                index + 5
            }
        }
        _ => return None,
    };
    match index {
        0..=3 => Some((value as f32).clamp(0.0, 1.0)),
        5..=7 => Some(((value as f32 + 1.0) * 0.5).clamp(0.0, 1.0)),
        8 => Some(((value as f32) / 10.0).clamp(0.0, 1.0)),
        _ => None,
    }
}

/// Draws one channel of the Lighting inspector's compact RGB color editor.
/// Clicking or dragging the region maps x linearly to 0..=1.
pub(super) fn draw_lighting_color_slider(
    batch: &mut SpriteBatch,
    size: Vec2,
    rect: [f32; 4],
    channel: u8,
    value: f32,
) -> Result<(), Box<dyn std::error::Error>> {
    let value = if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    };
    Panels::solid(
        batch,
        [rect[0], rect[1] + 6.0, rect[2], 8.0],
        size,
        [0.10, 0.13, 0.16, 1.0],
    )?;
    let fill = match channel {
        0 => [value, 0.16, 0.16, 1.0],
        1 => [0.16, value, 0.16, 1.0],
        _ => [0.16, 0.16, value, 1.0],
    };
    if value > 0.0 {
        Panels::solid(
            batch,
            [rect[0], rect[1] + 6.0, rect[2] * value, 8.0],
            size,
            fill,
        )?;
    }
    let knob = rect[0] + (rect[2] - 2.0).max(0.0) * value;
    Panels::solid(
        batch,
        [knob, rect[1] + 4.0, 2.0, (rect[3] - 8.0).max(2.0)],
        size,
        [0.92, 0.96, 1.0, 1.0],
    )?;
    Ok(())
}

#[expect(
    clippy::too_many_lines,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
pub(super) fn collect_mode_values(
    object: &SceneObject,
    inspector: InspectorMode,
    import_config: Option<voxy_gameplay::AudioImportConfig>,
    model_import_config: Option<(
        crate::import::ModelImportConfig,
        crate::audio_settings::ModelFields,
    )>,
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
            } else if let Some((cfg, fields)) = model_import_config {
                let b = |flag: bool| if flag { 1.0 } else { 0.0 };
                values.extend([
                    ("Scale".into(), f64::from(cfg.uniform_scale)),
                    ("Swap Y/Z 0/1".into(), b(cfg.swap_yz)),
                    ("Flip V 0/1".into(), b(cfg.flip_v)),
                ]);
                if let Some((_, material)) = fields.selected_material() {
                    let overrides = cfg.materials.get(material).copied().unwrap_or_default();
                    let effective = cfg.resolve_material(material);
                    let mark = |set: bool| if set { "*" } else { "" };
                    values.extend([
                        (
                            format!("Linear tex 0/1{}", mark(overrides.texture_linear.is_some())),
                            b(effective.texture_linear),
                        ),
                        (
                            format!("Mipmaps 0/1{}", mark(overrides.texture_mips.is_some())),
                            b(effective.texture_mips),
                        ),
                        (
                            format!(
                                "{}{}",
                                wrap_label(effective.texture_wrap),
                                mark(overrides.texture_wrap.is_some())
                            ),
                            wrap_value(effective.texture_wrap),
                        ),
                        (
                            format!(
                                "Aniso 1..16{}",
                                mark(overrides.texture_anisotropy.is_some())
                            ),
                            f64::from(effective.texture_anisotropy),
                        ),
                    ]);
                } else {
                    values.extend([
                        ("Linear tex 0/1".into(), b(cfg.texture_linear)),
                        ("Mipmaps 0/1".into(), b(cfg.texture_mips)),
                        (
                            wrap_label(cfg.texture_wrap).into(),
                            wrap_value(cfg.texture_wrap),
                        ),
                        ("Aniso 1..16".into(), f64::from(cfg.texture_anisotropy)),
                    ]);
                }
                if fields.material_count() > 0 {
                    values.push((
                        material_selector_label(&fields),
                        fields.selected_index() as f64,
                    ));
                }
            }
        }
        InspectorMode::Mixer => {
            values.clear();
            if let Some(bus) = object.components.get("game.audio-bus.v1") {
                for (key, label) in [("bus", "Bus 0..15"), ("gain", "Gain 0..1")] {
                    values.push((label.into(), bus[key].as_f64().unwrap_or(0.)));
                }
            }
            if let Some(reverb) = object.components.get("game.audio-reverb.v1") {
                for (axis, label) in ["Room X", "Room Y", "Room Z"].into_iter().enumerate() {
                    values.push((
                        label.into(),
                        reverb["room_size"][axis].as_f64().unwrap_or(1.0),
                    ));
                }
                values.push((
                    "Absorption".into(),
                    reverb["absorption"].as_f64().unwrap_or(0.3),
                ));
                values.push(("Wet 0..1".into(), reverb["wet"].as_f64().unwrap_or(0.0)));
                values.push((
                    "Damping 0..1".into(),
                    reverb["damping"].as_f64().unwrap_or(0.0),
                ));
                values.push((
                    "Pre-delay 0..0.25".into(),
                    reverb["pre_delay"].as_f64().unwrap_or(0.0),
                ));
                values.push((
                    "Falloff 0..100".into(),
                    reverb["falloff"].as_f64().unwrap_or(0.0),
                ));
            }
            if let Some(cone) = object.components.get("game.audio-cone.v1") {
                values.push((
                    "Inner cone".into(),
                    cone["inner_cone_degrees"].as_f64().unwrap_or(90.0),
                ));
                values.push((
                    "Outer cone".into(),
                    cone["outer_cone_degrees"].as_f64().unwrap_or(180.0),
                ));
                values.push((
                    "Outer gain".into(),
                    cone["outer_gain"].as_f64().unwrap_or(0.5),
                ));
            }
        }
        InspectorMode::Audio => {
            // AudioSource.reverb_send and AudioListener atmosphere are exposed
            // through the generic Components inspector and shared prefab/scene
            // descriptor validation. Keeping these audio-mode source rows
            // unchanged preserves indices and the Mixer reverb/cone row order.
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
        InspectorMode::Lighting => return crate::lighting_fields::values(object),
        InspectorMode::Material => {
            if crate::fog_fields::shown(object) {
                return crate::fog_fields::values(object);
            }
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
        | InspectorMode::PartSizes(_)
        | InspectorMode::Components(_)
        | InspectorMode::Collections(_, _)
        | InspectorMode::Registry(_)
        | InspectorMode::GameUi
        | InspectorMode::Profiler => {}
    }
    values
}

fn wrap_label(wrap: voxy_render::TextureWrap) -> &'static str {
    match wrap {
        voxy_render::TextureWrap::Clamp => "Wrap Clamp",
        voxy_render::TextureWrap::Repeat => "Wrap Repeat",
        voxy_render::TextureWrap::Mirror => "Wrap Mirror",
    }
}

fn wrap_value(wrap: voxy_render::TextureWrap) -> f64 {
    match wrap {
        voxy_render::TextureWrap::Clamp => 0.,
        voxy_render::TextureWrap::Repeat => 1.,
        voxy_render::TextureWrap::Mirror => 2.,
    }
}

fn short_material_key(key: &str) -> String {
    let mut short: String = key.chars().take(12).collect();
    if short.len() < key.len() {
        short.push_str("..");
    }
    short
}

fn material_selector_label(fields: &crate::audio_settings::ModelFields) -> String {
    let mut label = String::from("Mat 0=all");
    let mut shown = 0usize;
    for (index, key) in fields.material_keys().enumerate() {
        let piece = format!(" {}={}", index + 1, short_material_key(key));
        if label.len() + piece.len() > 38 {
            break;
        }
        label.push_str(&piece);
        shown = index + 1;
    }
    let total = fields.material_count();
    if shown < total {
        use std::fmt::Write as _;
        write!(label, " +{}", total - shown).expect("writing material selector label");
    }
    label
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
        // Swatches edit material tint or fog albedo; the Lighting inspector
        // owns its light-color swatches and per-channel RGB sliders.
        if !object.components.contains_key("editor.material.v1")
            && !object.components.contains_key(crate::fog_fields::ID)
        {
            return Ok(());
        }
        let rgb = if let Some(mat) = object.components.get("editor.material.v1") {
            [
                mat["tint"][0].as_f64().unwrap_or(1.0) as f32,
                mat["tint"][1].as_f64().unwrap_or(1.0) as f32,
                mat["tint"][2].as_f64().unwrap_or(1.0) as f32,
            ]
        } else if let Some(fog) = object.components.get(crate::fog_fields::ID) {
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
            let [r, g, b] = if crate::fog_fields::shown(object) {
                [crate::fog_fields::ALBEDO[idx]; 3]
            } else {
                *preset
            };
            Self::solid(batch, rect, size, [r, g, b, 1.0])?;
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
                } else if inspector == InspectorMode::Audio {
                    if object.components.contains_key("game.audio-reverb.v1") {
                        "Remove audio reverb"
                    } else {
                        "Add audio reverb"
                    }
                } else if object.components.contains_key("game.follow-camera.v1") {
                    "Remove follow camera"
                } else {
                    "Add follow camera"
                },
                if inspector == InspectorMode::Physics {
                    Action::Trigger
                } else if inspector == InspectorMode::Audio {
                    Action::AudioReverb
                } else {
                    Action::FollowCamera(crate::camera_authoring::request_token(object)?)
                },
            ),
            (
                3,
                if self.retarget_draft {
                    "Add bone pair"
                } else if let InspectorMode::PartSizes(_) = inspector {
                    "Reload part file"
                } else if inspector == InspectorMode::Transform && self.part.is_some() {
                    "Part sizes"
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
                if let InspectorMode::PartSizes(page) = inspector {
                    Action::PartSizes(page)
                } else if inspector == InspectorMode::Transform && self.part.is_some() {
                    Action::PartSizes(0)
                } else if matches!(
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
                } else if let InspectorMode::PartSizes(_) = inspector {
                    "Import settings"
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
                } else if let InspectorMode::PartSizes(_) = inspector {
                    Action::AudioSettingsLoad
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
                        InspectorMode::Components(_)
                            | InspectorMode::Physics
                            | InspectorMode::Audio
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
        if inspector == InspectorMode::Audio {
            let label = if object.components.contains_key("game.audio-cone.v1") {
                "Remove audio cone"
            } else {
                "Add audio cone"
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
                .push(([rx + 4.0, y, right - 8.0, 23.0], Action::AudioCone));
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
