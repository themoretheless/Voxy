//! Saved screen-space UI and owned layout. Scene transforms remain 3D-owned;
//! normalized UI rectangles compose through the nearest UI ancestor instead.
use crate::GameplayError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use voxy_scene::{NodeId, SceneGraph};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiText {
    pub font: String,
    pub content: String,
    pub size: f32,
    pub color: [f32; 4],
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiElement {
    pub origin: [f32; 2],
    pub size: [f32; 2],
    pub color: [f32; 4],
    pub layer: i16,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<UiText>,
}
fn color_valid(color: [f32; 4]) -> bool {
    color
        .iter()
        .all(|value| value.is_finite() && (0.0..=1.0).contains(value))
}
fn default_control_max() -> f32 {
    1.0
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiControlKind {
    Checkbox,
    Slider,
}

/// Interactive value state attached to a [`UiElement`] node.
///
/// A checkbox owns `checked`; a slider owns `value` inside `[min, max]` with an
/// optional quantization step. The element still supplies the visual rect,
/// layer, action and optional label.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiControl {
    pub kind: UiControlKind,
    #[serde(default)]
    pub value: f32,
    #[serde(default)]
    pub checked: bool,
    #[serde(default)]
    pub min: f32,
    #[serde(default = "default_control_max")]
    pub max: f32,
    #[serde(default)]
    pub step: f32,
}

impl UiControl {
    #[must_use]
    pub fn checkbox(checked: bool) -> Self {
        Self {
            kind: UiControlKind::Checkbox,
            value: if checked { 1.0 } else { 0.0 },
            checked,
            min: 0.0,
            max: 1.0,
            step: 0.0,
        }
    }

    /// # Errors
    /// Rejects nonfinite/inverted ranges, negative steps or an out-of-range value.
    pub fn slider(value: f32, min: f32, max: f32, step: f32) -> Result<Self, GameplayError> {
        let control = Self {
            kind: UiControlKind::Slider,
            value,
            checked: false,
            min,
            max,
            step,
        };
        if control.valid() {
            Ok(control)
        } else {
            Err("invalid game.ui-control.v1 descriptor".into())
        }
    }

    #[must_use]
    pub fn valid(&self) -> bool {
        if !self.value.is_finite()
            || !self.min.is_finite()
            || !self.max.is_finite()
            || !self.step.is_finite()
            || self.step < 0.0
        {
            return false;
        }
        match self.kind {
            UiControlKind::Checkbox => true,
            UiControlKind::Slider => {
                self.min < self.max
                    && (self.min..=self.max).contains(&self.value)
                    && self.step <= self.max - self.min
            }
        }
    }
}

impl UiElement {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.origin
            .iter()
            .all(|x| x.is_finite() && (-2.0..=2.0).contains(x))
            && self
                .size
                .iter()
                .all(|x| x.is_finite() && *x > 0.0 && *x <= 2.0)
            && color_valid(self.color)
            && self.action.as_ref().is_none_or(|action| {
                !action.is_empty() && action.len() <= 128 && !action.chars().any(char::is_control)
            })
            && self.text.as_ref().is_none_or(|text| {
                !text.font.is_empty()
                    && text.font.len() <= 1024
                    && !text.font.chars().any(char::is_control)
                    && text.content.len() <= 4096
                    && !text.content.chars().any(char::is_control)
                    && text.size.is_finite()
                    && (1.0..=128.0).contains(&text.size)
                    && color_valid(text.color)
            })
    }
}
/// Overlay rectangles for a control's current state, in the same logical
/// coordinate space as the element clip. Each entry is `(rect, color)`.
#[must_use]
pub fn control_overlay_rects(
    control: UiControl,
    state: (f32, bool),
    clip: [f32; 4],
    enabled: bool,
) -> Vec<([f32; 4], [f32; 4])> {
    if clip.iter().any(|value| !value.is_finite()) || clip[2] <= 0.0 || clip[3] <= 0.0 {
        return Vec::new();
    }
    let alpha = if enabled { 1.0 } else { 0.35 };
    match control.kind {
        UiControlKind::Checkbox => {
            let inset = clip[2].min(clip[3]) * 0.2;
            let size = [clip[2] - 2.0 * inset, clip[3] - 2.0 * inset];
            if size[0] <= 0.0 || size[1] <= 0.0 {
                return Vec::new();
            }
            let color = if state.1 {
                [0.95, 0.95, 0.95, alpha]
            } else {
                [0.0, 0.0, 0.0, 0.3 * alpha]
            };
            vec![([clip[0] + inset, clip[1] + inset, size[0], size[1]], color)]
        }
        UiControlKind::Slider => {
            let mut rects = Vec::with_capacity(2);
            let range = control.max - control.min;
            let fraction = if range > 0.0 {
                ((state.0 - control.min) / range).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let track_height = clip[3] * 0.2;
            let track_width = clip[2] * fraction;
            if track_width > 0.0 {
                rects.push((
                    [clip[0], clip[1] + clip[3] * 0.7, track_width, track_height],
                    [0.95, 0.95, 0.95, alpha],
                ));
            }
            let knob = clip[3] * 0.45;
            if knob > 0.0 && knob <= clip[2].min(clip[3]) {
                let center = clip[0] + clip[2] * fraction;
                let x = (center - knob * 0.5).clamp(clip[0], clip[0] + clip[2] - knob);
                let y = clip[1] + (clip[3] - knob) * 0.5;
                rects.push(([x, y, knob, knob], [1.0, 1.0, 1.0, alpha]));
            }
            rects
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiRole {
    Panel,
    Button,
    Checkbox,
    Slider,
    Text,
    Image,
}

/// Platform-neutral accessibility semantics attached to a UI element.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiAccessibility {
    pub role: UiRole,
    pub label: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub hidden: bool,
}

impl UiAccessibility {
    #[must_use]
    pub fn valid(&self) -> bool {
        !self.label.is_empty()
            && self.label.len() <= 256
            && self.description.len() <= 1024
            && !self.label.chars().any(char::is_control)
            && !self.description.chars().any(char::is_control)
    }
}

/// Editable text attached to a UI element. The component is the authored
/// initial value; `SceneUiRuntime` owns cursor/selection state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiTextInput {
    pub text: String,
    pub max_bytes: usize,
}

impl UiTextInput {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.max_bytes > 0
            && self.max_bytes <= 4096
            && self.text.len() <= self.max_bytes
            && !self.text.chars().any(char::is_control)
    }
}

/// One visible accessibility node in painter order.
#[derive(Clone, Debug, PartialEq)]
pub struct UiAccessibilityNode {
    pub owner: NodeId,
    pub role: UiRole,
    pub label: String,
    pub description: String,
    pub rect: [f32; 4],
    pub clip: Option<[f32; 4]>,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct UiElementSnapshot {
    pub owner: NodeId,
    pub descriptor: UiElement,
    /// Optional checkbox/slider descriptor attached to the same node.
    pub control: Option<UiControl>,
    /// Current runtime value `(value, checked)`, when the owner is a control.
    pub control_state: Option<(f32, bool)>,
    /// Optional accessibility semantics attached to the same node.
    pub accessibility: Option<UiAccessibility>,
    /// Optional editable-text descriptor attached to the same node.
    pub text_input: Option<UiTextInput>,
    /// Logical viewport pixels, before clipping, used for text placement.
    pub rect: [f32; 4],
    /// Visible intersection with every UI ancestor and the viewport.
    pub clip: Option<[f32; 4]>,
    pub enabled: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct SceneUiSnapshot {
    pub viewport: [f32; 2],
    /// Painter order: layer first, then stable scene slot order.
    pub elements: Vec<UiElementSnapshot>,
}

impl SceneUiSnapshot {
    /// Visible accessibility nodes in painter order. Hidden nodes, clipped-away
    /// nodes and disabled ancestry are resolved before publication.
    #[must_use]
    pub fn accessibility_tree(&self) -> Vec<UiAccessibilityNode> {
        self.elements
            .iter()
            .filter_map(|element| {
                let accessibility = element.accessibility.as_ref()?;
                if accessibility.hidden || element.clip.is_none() {
                    return None;
                }
                Some(UiAccessibilityNode {
                    owner: element.owner,
                    role: accessibility.role,
                    label: accessibility.label.clone(),
                    description: accessibility.description.clone(),
                    rect: element.rect,
                    clip: element.clip,
                    enabled: element.enabled,
                })
            })
            .collect()
    }
}
fn intersection(a: [f32; 4], b: [f32; 4]) -> Option<[f32; 4]> {
    let x = a[0].max(b[0]);
    let y = a[1].max(b[1]);
    let width = (a[0] + a[2]).min(b[0] + b[2]) - x;
    let height = (a[1] + a[3]).min(b[1] + b[3]) - y;
    (width > 0.0 && height > 0.0).then_some([x, y, width, height])
}
/// Produces bounded owned data, validating inactive descriptors as well as active
/// ones. Disabled UI ancestry propagates to controls; inactive scene ancestry
/// excludes drawing and input. UI geometry is independent of 3D transform poses.
/// # Errors
/// Rejects malformed descriptors, viewport/count/text budgets, invalid handles
/// and overflow during nested layout before returning a publication.
struct UiDescriptors {
    elements: HashMap<NodeId, UiElement>,
    controls: HashMap<NodeId, UiControl>,
    accessibility: HashMap<NodeId, UiAccessibility>,
    text_inputs: HashMap<NodeId, UiTextInput>,
}

fn collect_ui_descriptors(
    scene: &SceneGraph,
    capacity: usize,
) -> Result<UiDescriptors, GameplayError> {
    let mut descriptors = UiDescriptors {
        elements: HashMap::new(),
        controls: HashMap::new(),
        accessibility: HashMap::new(),
        text_inputs: HashMap::new(),
    };
    let mut text_bytes = 0_usize;
    for (owner, descriptor) in scene.components::<UiElement>() {
        if descriptors.elements.len() >= capacity {
            return Err("scene UI element capacity".into());
        }
        if !descriptor.valid() {
            return Err("invalid scene UI descriptor".into());
        }
        text_bytes = text_bytes
            .checked_add(
                descriptor
                    .text
                    .as_ref()
                    .map_or(0, |text| text.content.len()),
            )
            .ok_or("scene UI text capacity")?;
        if text_bytes > 65536 {
            return Err("scene UI text capacity".into());
        }
        descriptors.elements.insert(owner, descriptor.clone());
    }
    for (owner, control) in scene.components::<UiControl>() {
        if !control.valid() {
            return Err("invalid game.ui-control.v1 descriptor".into());
        }
        descriptors.controls.insert(owner, *control);
    }
    for (owner, semantics) in scene.components::<UiAccessibility>() {
        if !semantics.valid() {
            return Err("invalid game.ui-accessibility.v1 descriptor".into());
        }
        descriptors.accessibility.insert(owner, semantics.clone());
    }
    for (owner, input) in scene.components::<UiTextInput>() {
        if !input.valid() {
            return Err("invalid game.ui-text-input.v1 descriptor".into());
        }
        descriptors.text_inputs.insert(owner, input.clone());
    }
    Ok(descriptors)
}

pub fn extract_scene_ui(
    scene: &SceneGraph,
    viewport: [f32; 2],
    capacity: usize,
) -> Result<SceneUiSnapshot, GameplayError> {
    if viewport
        .iter()
        .any(|x| !x.is_finite() || *x <= 0.0 || *x > 16384.0)
    {
        return Err("invalid UI viewport".into());
    }
    let descriptors = collect_ui_descriptors(scene, capacity)?;
    let viewport_rect = [0.0, 0.0, viewport[0], viewport[1]];
    let mut elements = Vec::with_capacity(descriptors.elements.len());
    for (owner, _, _) in scene.nodes() {
        let Some(descriptor) = descriptors.elements.get(&owner) else {
            continue;
        };
        if !scene.active_in_hierarchy(owner)? {
            continue;
        }
        let mut chain = Vec::new();
        let mut current = Some(owner);
        while let Some(node) = current {
            if let Some(element) = descriptors.elements.get(&node) {
                chain.push(element);
            }
            current = scene.parent(node)?;
        }
        let mut rect = viewport_rect;
        let mut clip = Some(viewport_rect);
        let mut enabled = true;
        for element in chain.into_iter().rev() {
            rect = [
                rect[0] + element.origin[0] * rect[2],
                rect[1] + element.origin[1] * rect[3],
                element.size[0] * rect[2],
                element.size[1] * rect[3],
            ];
            if rect.iter().any(|x| !x.is_finite())
                || rect[2] <= 0.0
                || rect[3] <= 0.0
                || !(rect[0] + rect[2]).is_finite()
                || !(rect[1] + rect[3]).is_finite()
            {
                return Err("scene UI layout overflow".into());
            }
            clip = clip.and_then(|parent| intersection(parent, rect));
            enabled &= element.enabled;
        }
        let control = descriptors.controls.get(&owner).copied();
        elements.push(UiElementSnapshot {
            owner,
            descriptor: (*descriptor).clone(),
            control,
            control_state: control.map(|control| (control.value, control.checked)),
            accessibility: descriptors.accessibility.get(&owner).cloned(),
            text_input: descriptors.text_inputs.get(&owner).cloned(),
            rect,
            clip,
            enabled,
        });
    }
    elements.sort_by_key(|element| element.descriptor.layer);
    Ok(SceneUiSnapshot { viewport, elements })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use voxy_scene::{ComponentRegistry, ObjectId, SceneDocument, SceneObject, Transform};
    pub(crate) fn element(action: Option<&str>) -> UiElement {
        UiElement {
            origin: [0.0; 2],
            size: [1.0; 2],
            color: [0.2, 0.3, 0.4, 1.0],
            layer: 0,
            enabled: true,
            action: action.map(str::to_owned),
            text: None,
        }
    }
    #[test]
    fn nested_layout_uses_ui_ancestry_clips_and_inherited_activity() {
        let mut scene = SceneGraph::new(3);
        let root = scene.spawn(None, Transform::default()).unwrap();
        let bridge = scene
            .spawn(
                Some(root),
                Transform {
                    translation: glam::Vec3::splat(100.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        let child = scene.spawn(Some(bridge), Transform::default()).unwrap();
        let mut parent = element(None);
        parent.origin = [0.1, 0.2];
        parent.size = [0.5, 0.5];
        parent.enabled = false;
        scene.insert_component(root, parent).unwrap();
        let mut button = element(Some("jump"));
        button.origin = [0.75, 0.0];
        button.size = [0.5, 1.0];
        button.layer = 1;
        scene.insert_component(child, button).unwrap();
        let snapshot = extract_scene_ui(&scene, [1000.0, 800.0], 2).unwrap();
        assert_eq!(snapshot.elements[1].owner, child);
        assert_eq!(snapshot.elements[1].rect, [475.0, 160.0, 250.0, 400.0]);
        assert_eq!(
            snapshot.elements[1].clip,
            Some([475.0, 160.0, 125.0, 400.0])
        );
        assert!(!snapshot.elements[1].enabled);
        scene.set_active(bridge, false).unwrap();
        assert_eq!(
            extract_scene_ui(&scene, [1000.0, 800.0], 2)
                .unwrap()
                .elements
                .len(),
            1
        );
        assert!(extract_scene_ui(&scene, [1000.0, 800.0], 1).is_err());
    }
    #[test]
    fn strict_registered_unicode_descriptors_round_trip_and_validate_bounds() {
        let mut registry = ComponentRegistry::default();
        crate::register_components(&mut registry).unwrap();
        let mut ui = element(Some("jump"));
        ui.text = Some(UiText {
            font: "fonts/interface.ttf".into(),
            content: "Играть — مرحبا".into(),
            size: 20.0,
            color: [1.0; 4],
        });
        let doc = SceneDocument {
            version: 1,
            objects: vec![SceneObject {
                id: ObjectId("menu".into()),
                parent: None,
                name: "Menu".into(),
                active: true,
                translation: [0.0; 3],
                precise_translation_bits: None,
                rotation: [0.0, 0.0, 0.0, 1.0],
                scale: [1.0; 3],
                components: std::collections::BTreeMap::from([(
                    "game.ui-element.v1".into(),
                    serde_json::to_value(&ui).unwrap(),
                )]),
            }],
        };
        let loaded = SceneDocument::from_json(&doc.to_json().unwrap())
            .unwrap()
            .load(&registry, 1)
            .unwrap();
        assert_eq!(loaded.capture(&registry).unwrap(), doc);
        crate::validate_game_descriptors(&loaded.graph, 1).unwrap();
        let mut invalid = ui.clone();
        invalid.size[0] = 0.0;
        assert!(!invalid.valid());
        invalid = ui.clone();
        invalid.action = Some("a".repeat(129));
        assert!(!invalid.valid());
        invalid = ui.clone();
        invalid.text.as_mut().unwrap().content = "a".repeat(4097);
        assert!(!invalid.valid());
        invalid = ui;
        invalid.color[0] = f32::NAN;
        assert!(!invalid.valid());
        assert!(extract_scene_ui(&loaded.graph, [0.0, 800.0], 1).is_err());
        let mut value = serde_json::to_value(element(None)).unwrap();
        value["unknown"] = true.into();
        assert!(serde_json::from_value::<UiElement>(value).is_err());
    }
    #[test]
    fn accessibility_tree_skips_hidden_nodes_and_keeps_disabled_state() {
        let mut scene = SceneGraph::new(4);
        let play = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(play, element(Some("play"))).unwrap();
        scene
            .insert_component(
                play,
                UiAccessibility {
                    role: UiRole::Button,
                    label: "Play".into(),
                    description: String::new(),
                    hidden: false,
                },
            )
            .unwrap();
        let hidden = scene.spawn(None, Transform::default()).unwrap();
        let mut hidden_element = element(None);
        hidden_element.enabled = false;
        scene.insert_component(hidden, hidden_element).unwrap();
        scene
            .insert_component(
                hidden,
                UiAccessibility {
                    role: UiRole::Panel,
                    label: "Decorative".into(),
                    description: String::new(),
                    hidden: true,
                },
            )
            .unwrap();
        let slider = scene.spawn(None, Transform::default()).unwrap();
        let mut slider_element = element(Some("volume"));
        slider_element.enabled = false;
        scene.insert_component(slider, slider_element).unwrap();
        scene
            .insert_component(
                slider,
                UiAccessibility {
                    role: UiRole::Slider,
                    label: "Volume".into(),
                    description: "Master output".into(),
                    hidden: false,
                },
            )
            .unwrap();
        let clipped = scene.spawn(None, Transform::default()).unwrap();
        let mut clipped_element = element(None);
        clipped_element.origin = [2.0, 2.0];
        scene.insert_component(clipped, clipped_element).unwrap();
        scene
            .insert_component(
                clipped,
                UiAccessibility {
                    role: UiRole::Text,
                    label: "Offscreen".into(),
                    description: String::new(),
                    hidden: false,
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 4).unwrap();
        let tree = snapshot.accessibility_tree();
        assert_eq!(tree.len(), 2);
        assert_eq!(tree[0].role, UiRole::Button);
        assert!(tree[0].enabled);
        assert_eq!(tree[1].role, UiRole::Slider);
        assert!(!tree[1].enabled);
        assert_eq!(tree[1].description, "Master output");

        scene
            .component_mut::<UiAccessibility>(play)
            .unwrap()
            .unwrap()
            .label = String::new();
        assert!(extract_scene_ui(&scene, [100.0; 2], 4).is_err());
    }

    #[test]
    fn aggregate_text_budget_counts_inactive_elements_before_publication() {
        let mut scene = SceneGraph::new(17);
        for _ in 0..17 {
            let owner = scene.spawn(None, Transform::default()).unwrap();
            let mut ui = element(None);
            ui.text = Some(UiText {
                font: "font.ttf".into(),
                content: "a".repeat(4096),
                size: 20.0,
                color: [1.0; 4],
            });
            scene.insert_component(owner, ui).unwrap();
            scene.set_active(owner, false).unwrap();
        }
        assert!(
            extract_scene_ui(&scene, [1000.0, 800.0], 17)
                .unwrap_err()
                .to_string()
                .contains("text capacity")
        );
    }
}
