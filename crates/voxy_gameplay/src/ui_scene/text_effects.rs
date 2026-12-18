//! Unity `Shadow`/`Outline`-style text decorations for authored UI labels.
//!
//! [`UiTextShadow`] and [`UiTextOutline`] are separate components on the same
//! `UiElement` node as the text they decorate. They never mutate `UiText` or
//! the scene: extraction copies them into the accepted snapshot with their
//! alpha already multiplied by the effective `UiCanvasGroup` alpha (exactly
//! like `UiText.color`). Elements without text validate as no-ops and emit no
//! extra draws.
//!
//! # Paint order
//!
//! Every decoration is a copy of the identical shaped `PreparedUiText` run at
//! a logical-pixel offset and clipped by the element's text clip. All three
//! hosts (editor, native standalone player and web) use
//! [`UiElementSnapshot::text_effect_passes`], which returns passes in paint
//! order:
//!
//! 1. the single shadow copy at `UiTextShadow::offset`;
//! 2. four outline copies at `±distance` along the horizontal and vertical
//!    axes (left, right, up and down);
//! 3. the main text at offset `[0, 0]` using the normal `UiText.color`.
//!
//! Shadow is therefore painted first, outline above it and the main glyphs
//! last. Decoration colours are independent of `UiElement.color`,
//! `UiButtonTransition` (which only replaces the element fill) and
//! `UiText.color`; only the effective `UiCanvasGroup` alpha is inherited.
use super::{UiElement, UiElementSnapshot};
use crate::GameplayError;
use serde::{Deserialize, Serialize};
use voxy_scene::SceneGraph;

pub const UI_TEXT_SHADOW_SCHEMA: &str = "game.ui-text-shadow.v1";
pub const UI_TEXT_OUTLINE_SCHEMA: &str = "game.ui-text-outline.v1";

/// Maximum absolute shadow offset in logical pixels.
pub const MAX_UI_TEXT_SHADOW_OFFSET: f32 = 1024.0;
/// Minimum outline distance in logical pixels.
pub const MIN_UI_TEXT_OUTLINE_DISTANCE: f32 = 0.5;
/// Maximum outline distance in logical pixels.
pub const MAX_UI_TEXT_OUTLINE_DISTANCE: f32 = 16.0;

/// Direction of each 4-neighbour outline copy, in paint order: left, right,
/// up, down. Multiplied by `UiTextOutline::distance`.
pub const UI_TEXT_OUTLINE_DIRECTIONS: [[f32; 2]; 4] =
    [[-1.0, 0.0], [1.0, 0.0], [0.0, -1.0], [0.0, 1.0]];

fn color_valid(color: [f32; 4]) -> bool {
    color
        .iter()
        .all(|value| value.is_finite() && (0.0..=1.0).contains(value))
}

fn default_shadow_offset() -> [f32; 2] {
    [1.0, 1.0]
}

fn default_shadow_color() -> [f32; 4] {
    [0.0, 0.0, 0.0, 0.5]
}

fn default_outline_color() -> [f32; 4] {
    [0.0, 0.0, 0.0, 1.0]
}

fn default_outline_distance() -> f32 {
    1.0
}

/// Soft single-copy drop shadow behind one element's text.
///
/// `offset` is in logical pixels (`-1024..=1024` per axis, default `[1, 1]`);
/// `color` is straight `[r, g, b, a]` in `0..=1` (default 50% black). Attach
/// to a same-owner `game.ui-element.v1`; textless elements are valid no-ops.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct UiTextShadow {
    pub offset: [f32; 2],
    pub color: [f32; 4],
}

impl Default for UiTextShadow {
    fn default() -> Self {
        Self {
            offset: default_shadow_offset(),
            color: default_shadow_color(),
        }
    }
}

impl UiTextShadow {
    /// Rejects non-finite/out-of-range offsets and non-finite or out-of-range
    /// colours.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.offset.iter().all(|value| {
            value.is_finite()
                && (-MAX_UI_TEXT_SHADOW_OFFSET..=MAX_UI_TEXT_SHADOW_OFFSET).contains(value)
        }) && color_valid(self.color)
    }
}

/// Unity `Outline`-style ring: four copies of the text at `±distance` in
/// logical pixels painted behind the main glyphs.
///
/// `distance` is in `0.5..=16` (default 1.0) and `color` is straight
/// `[r, g, b, a]` in `0..=1` (default opaque black). Attach to a same-owner
/// `game.ui-element.v1`; textless elements are valid no-ops.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct UiTextOutline {
    pub color: [f32; 4],
    pub distance: f32,
}

impl Default for UiTextOutline {
    fn default() -> Self {
        Self {
            color: default_outline_color(),
            distance: default_outline_distance(),
        }
    }
}

impl UiTextOutline {
    /// Rejects non-finite or out-of-range colours and distances.
    #[must_use]
    pub fn valid(&self) -> bool {
        color_valid(self.color)
            && self.distance.is_finite()
            && (MIN_UI_TEXT_OUTLINE_DISTANCE..=MAX_UI_TEXT_OUTLINE_DISTANCE)
                .contains(&self.distance)
    }
}

/// One text draw pass: the same shaped glyph run translated by `offset`
/// logical pixels and tinted with `color`. The main text is the final pass at
/// offset `[0, 0]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UiTextEffectPass {
    pub offset: [f32; 2],
    pub color: [f32; 4],
}

impl UiElementSnapshot {
    /// Text passes in paint order: optional shadow, four outline copies
    /// (left, right, up, down), then the main text at `[0, 0]`.
    ///
    /// Returns no passes for a textless element (the shadow/outline
    /// components remain validated no-ops) and only the main pass when no
    /// decoration is attached, so legacy draw output stays identical.
    #[must_use]
    pub fn text_effect_passes(&self) -> Vec<UiTextEffectPass> {
        let Some(text) = self.descriptor.text.as_ref() else {
            return Vec::new();
        };
        let mut passes = Vec::with_capacity(6);
        if !text.content.is_empty() {
            if let Some(shadow) = self.text_shadow {
                passes.push(UiTextEffectPass {
                    offset: shadow.offset,
                    color: shadow.color,
                });
            }
            if let Some(outline) = self.text_outline {
                for direction in UI_TEXT_OUTLINE_DIRECTIONS {
                    passes.push(UiTextEffectPass {
                        offset: [
                            direction[0] * outline.distance,
                            direction[1] * outline.distance,
                        ],
                        color: outline.color,
                    });
                }
            }
        }
        passes.push(UiTextEffectPass {
            offset: [0.0; 2],
            color: text.color,
        });
        passes
    }
}

/// Validates every shadow/outline descriptor, active or inactive, and requires
/// a same-owner `game.ui-element.v1` for each attachment.
pub(crate) fn validate(scene: &SceneGraph) -> Result<(), GameplayError> {
    for (owner, shadow) in scene.components::<UiTextShadow>() {
        if !shadow.valid() {
            return Err("invalid game.ui-text-shadow.v1 descriptor".into());
        }
        if scene.component::<UiElement>(owner)?.is_none() {
            return Err("game.ui-text-shadow.v1 requires a same-owner game.ui-element.v1".into());
        }
    }
    for (owner, outline) in scene.components::<UiTextOutline>() {
        if !outline.valid() {
            return Err("invalid game.ui-text-outline.v1 descriptor".into());
        }
        if scene.component::<UiElement>(owner)?.is_none() {
            return Err("game.ui-text-outline.v1 requires a same-owner game.ui-element.v1".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_scene::tests::element;
    use crate::{UiCanvasGroup, UiText, extract_scene_ui};
    use voxy_scene::Transform;

    fn label_scene(shadow: Option<UiTextShadow>, outline: Option<UiTextOutline>) -> SceneGraph {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut value = element(None);
        value.text = Some(UiText {
            font: "interface".into(),
            content: "PLAY".into(),
            size: 20.0,
            color: [1.0, 0.9, 0.8, 1.0],
        });
        scene.insert_component(owner, value).unwrap();
        if let Some(shadow) = shadow {
            scene.insert_component(owner, shadow).unwrap();
        }
        if let Some(outline) = outline {
            scene.insert_component(owner, outline).unwrap();
        }
        scene
    }

    #[test]
    fn serde_defaults_are_strict_and_validation_is_bounded() {
        let shadow: UiTextShadow = serde_json::from_str("{}").unwrap();
        assert_eq!(shadow, UiTextShadow::default());
        assert_eq!(shadow.offset, [1.0, 1.0]);
        assert_eq!(shadow.color, [0.0, 0.0, 0.0, 0.5]);
        assert!(shadow.valid());
        let outline: UiTextOutline = serde_json::from_str("{}").unwrap();
        assert_eq!(outline, UiTextOutline::default());
        assert_eq!(outline.color, [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(outline.distance, 1.0);
        assert!(outline.valid());
        assert_eq!(
            serde_json::to_value(UiTextShadow::default()).unwrap(),
            serde_json::json!({"offset": [1.0, 1.0], "color": [0.0, 0.0, 0.0, 0.5]})
        );
        assert_eq!(
            serde_json::to_value(UiTextOutline::default()).unwrap(),
            serde_json::json!({"color": [0.0, 0.0, 0.0, 1.0], "distance": 1.0})
        );
        for schema in ["game.ui-text-shadow.v1", "game.ui-text-outline.v1"] {
            let mut value = if schema == UI_TEXT_SHADOW_SCHEMA {
                serde_json::to_value(shadow).unwrap()
            } else {
                serde_json::to_value(outline).unwrap()
            };
            value["unknown"] = true.into();
            let parsed = if schema == UI_TEXT_SHADOW_SCHEMA {
                serde_json::from_value::<UiTextShadow>(value).is_err()
            } else {
                serde_json::from_value::<UiTextOutline>(value).is_err()
            };
            assert!(parsed, "{schema} accepted an unknown field");
        }
        for offset in [-1024.0, 1024.0] {
            let mut value = shadow;
            value.offset = [offset, offset];
            assert!(value.valid(), "offset {offset} should be accepted");
        }
        for offset in [-1024.01, 1024.01, f32::NAN, f32::INFINITY] {
            let mut value = shadow;
            value.offset[0] = offset;
            assert!(!value.valid(), "offset {offset} should be rejected");
        }
        for channel in 0..4 {
            let mut low = shadow;
            low.color[channel] = -0.01;
            assert!(!low.valid());
            let mut high = shadow;
            high.color[channel] = 1.01;
            assert!(!high.valid());
            let mut nan = outline;
            nan.color[channel] = f32::NAN;
            assert!(!nan.valid());
        }
        for distance in [0.5, 16.0] {
            let mut value = outline;
            value.distance = distance;
            assert!(value.valid(), "distance {distance} should be accepted");
        }
        for distance in [0.49, 16.01, f32::NAN, f32::INFINITY] {
            let mut value = outline;
            value.distance = distance;
            assert!(!value.valid(), "distance {distance} should be rejected");
        }
    }

    #[test]
    fn extraction_carries_effects_in_paint_order_and_inherits_canvas_alpha() {
        let mut scene = label_scene(
            Some(UiTextShadow {
                offset: [2.5, -3.5],
                color: [0.1, 0.2, 0.3, 0.5],
            }),
            Some(UiTextOutline {
                color: [0.4, 0.5, 0.6, 1.0],
                distance: 2.0,
            }),
        );
        let owner = scene.nodes().next().unwrap().0;
        scene
            .insert_component(
                owner,
                UiCanvasGroup {
                    alpha: 0.5,
                    interactable: true,
                    blocks_raycasts: true,
                    ignore_parent_groups: false,
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 1).unwrap();
        let element = &snapshot.elements[0];
        assert_eq!(
            element.text_shadow,
            Some(UiTextShadow {
                offset: [2.5, -3.5],
                color: [0.1, 0.2, 0.3, 0.25],
            })
        );
        assert_eq!(
            element.text_outline,
            Some(UiTextOutline {
                color: [0.4, 0.5, 0.6, 0.5],
                distance: 2.0,
            })
        );
        assert_eq!(element.descriptor.text.as_ref().unwrap().color[3], 0.5);
        let passes = element.text_effect_passes();
        assert_eq!(passes.len(), 6);
        assert_eq!(passes[0].offset, [2.5, -3.5]);
        assert_eq!(passes[0].color, [0.1, 0.2, 0.3, 0.25]);
        let outline_offsets = [[-2.0, 0.0], [2.0, 0.0], [0.0, -2.0], [0.0, 2.0]];
        for (pass, offset) in passes[1..5].iter().zip(outline_offsets) {
            assert_eq!(pass.offset, offset);
            assert_eq!(pass.color, [0.4, 0.5, 0.6, 0.5]);
        }
        assert_eq!(passes[5].offset, [0.0, 0.0]);
        assert_eq!(passes[5].color, [1.0, 0.9, 0.8, 0.5]);
        // Authored descriptors stay untouched.
        assert_eq!(
            scene.component::<UiTextShadow>(owner).unwrap(),
            Some(&UiTextShadow {
                offset: [2.5, -3.5],
                color: [0.1, 0.2, 0.3, 0.5],
            })
        );
    }

    #[test]
    fn legacy_elements_without_effects_keep_a_single_main_pass() {
        let scene = label_scene(None, None);
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 1).unwrap();
        let element = &snapshot.elements[0];
        assert!(element.text_shadow.is_none());
        assert!(element.text_outline.is_none());
        let passes = element.text_effect_passes();
        assert_eq!(passes.len(), 1);
        assert_eq!(passes[0].offset, [0.0, 0.0]);
        assert_eq!(
            passes[0].color,
            element.descriptor.text.as_ref().unwrap().color
        );
    }

    #[test]
    fn textless_elements_are_validated_noops() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, element(None)).unwrap();
        scene
            .insert_component(owner, UiTextShadow::default())
            .unwrap();
        scene
            .insert_component(owner, UiTextOutline::default())
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 1).unwrap();
        assert!(snapshot.elements[0].text_shadow.is_some());
        assert!(snapshot.elements[0].text_outline.is_some());
        assert!(snapshot.elements[0].text_effect_passes().is_empty());
    }

    #[test]
    fn extraction_requires_same_owner_element_and_validates_inactive_owners() {
        let mut orphan = SceneGraph::new(1);
        let node = orphan.spawn(None, Transform::default()).unwrap();
        orphan
            .insert_component(node, UiTextShadow::default())
            .unwrap();
        assert!(
            extract_scene_ui(&orphan, [100.0; 2], 1)
                .unwrap_err()
                .to_string()
                .contains("same-owner game.ui-element.v1")
        );
        let mut orphan = SceneGraph::new(1);
        let node = orphan.spawn(None, Transform::default()).unwrap();
        orphan
            .insert_component(node, UiTextOutline::default())
            .unwrap();
        assert!(
            extract_scene_ui(&orphan, [100.0; 2], 1)
                .unwrap_err()
                .to_string()
                .contains("same-owner game.ui-element.v1")
        );

        let mut scene = label_scene(Some(UiTextShadow::default()), None);
        let owner = scene.nodes().next().unwrap().0;
        scene.set_active(owner, false).unwrap();
        scene
            .component_mut::<UiTextShadow>(owner)
            .unwrap()
            .unwrap()
            .offset = [1025.0, 0.0];
        assert!(extract_scene_ui(&scene, [100.0; 2], 1).is_err());
        scene
            .component_mut::<UiTextShadow>(owner)
            .unwrap()
            .unwrap()
            .offset = [0.0, 0.0];
        assert!(
            extract_scene_ui(&scene, [100.0; 2], 1)
                .unwrap()
                .elements
                .is_empty()
        );

        let mut scene = label_scene(None, Some(UiTextOutline::default()));
        let owner = scene.nodes().next().unwrap().0;
        scene.set_active(owner, false).unwrap();
        scene
            .component_mut::<UiTextOutline>(owner)
            .unwrap()
            .unwrap()
            .distance = 0.25;
        assert!(extract_scene_ui(&scene, [100.0; 2], 1).is_err());
        scene
            .component_mut::<UiTextOutline>(owner)
            .unwrap()
            .unwrap()
            .distance = 1.0;
        assert!(
            extract_scene_ui(&scene, [100.0; 2], 1)
                .unwrap()
                .elements
                .is_empty()
        );
    }

    #[test]
    fn registered_schemas_roundtrip_on_a_same_owner_ui_element() {
        use std::collections::BTreeMap;
        use voxy_scene::{ComponentRegistry, ObjectId, SceneDocument, SceneObject};

        let mut registry = ComponentRegistry::default();
        crate::register_components(&mut registry).unwrap();
        let mut components = BTreeMap::new();
        components.insert(
            "game.ui-element.v1".to_owned(),
            serde_json::to_value(element(Some("play"))).unwrap(),
        );
        components.insert(
            UI_TEXT_SHADOW_SCHEMA.to_owned(),
            serde_json::json!({"offset": [-2.0, 3.0], "color": [0.25, 0.5, 0.75, 0.5]}),
        );
        components.insert(
            UI_TEXT_OUTLINE_SCHEMA.to_owned(),
            serde_json::json!({"color": [0.0, 0.0, 0.0, 1.0], "distance": 2.0}),
        );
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
                components,
            }],
        };
        let loaded = doc.load(&registry, 8).unwrap();
        let snapshot = extract_scene_ui(&loaded.graph, [100.0; 2], 8).unwrap();
        assert_eq!(
            snapshot.elements[0].text_shadow,
            Some(UiTextShadow {
                offset: [-2.0, 3.0],
                color: [0.25, 0.5, 0.75, 0.5],
            })
        );
        assert_eq!(
            snapshot.elements[0].text_outline,
            Some(UiTextOutline {
                color: [0.0, 0.0, 0.0, 1.0],
                distance: 2.0,
            })
        );
        let captured = loaded.capture(&registry).unwrap();
        assert_eq!(captured, doc);
    }
}
