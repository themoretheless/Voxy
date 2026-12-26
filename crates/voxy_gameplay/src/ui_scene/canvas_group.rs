//! Unity `CanvasGroup`-like modifiers for authored UI subtrees.
//!
//! A [`UiCanvasGroup`] attached to a node modifies that node's own
//! [`super::UiElement`] (when present) and every UI descendant. Effects are
//! resolved per element while extracting a snapshot; authored scene
//! descriptors are never mutated.
//!
//! Semantics:
//! - `alpha` multiplies `UiElement::color[3]`, `UiText::color[3]`,
//!   `UiTextShadow::color[3]`, `UiTextOutline::color[3]` and `UiImage::tint[3]`
//!   in the extracted [`super::UiElementSnapshot`]. Nested groups multiply.
//!   Geometry and clipping are unchanged, and a zero alpha still leaves the
//!   element visible to layout, focus and hit testing.
//! - `interactable` is combined with logical AND along the node ancestry. When
//!   `false`, the subtree is excluded from focus order, pointer activation,
//!   text focus/editing, scroll and hover input. Its hit regions stay in the
//!   pointer router as disabled occluders, so a press is consumed without
//!   reaching elements painted beneath. Focus and text focus inside the
//!   subtree are cleared by the next [`super::super::SceneUiRuntime::refresh`].
//!   Control values and visuals are retained.
//! - `blocks_raycasts` is combined with logical AND. When `false`, every
//!   element of the subtree is omitted from pointer hit regions, so presses,
//!   wheel/pinch scrolling, dropdown clicks and hover tooltips pass through
//!   to elements painted beneath. Keyboard/accessibility activation and
//!   visuals are unchanged; an `interactable = false` group continues to
//!   occlude because it is not raycast-transparent by default.
//! - `ignore_parent_groups` starts a new inheritance context at that group:
//!   its node and subtree ignore every ancestor group's alpha and flags while
//!   the group's own values still apply.
//!
//! A group may be attached to any node. It always affects UI descendants, and
//! its own node's `UiElement` participates when present (Unity's `CanvasGroup`
//! also affects its own graphic). A group whose subtree contains no UI
//! element is valid but inert.
use super::{UiElement, UiImage, UiTextOutline, UiTextShadow};
use crate::GameplayError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use voxy_scene::{NodeId, SceneGraph};

/// Scene schema name of the canvas group component.
pub const UI_CANVAS_GROUP_SCHEMA: &str = "game.ui-canvas-group.v1";
/// Maximum number of canvas groups admitted in one scene.
pub const MAX_UI_CANVAS_GROUPS: usize = 64;

const fn default_group_alpha() -> f32 {
    1.0
}

const fn default_group_flag() -> bool {
    true
}

/// Optional UI subtree modifier modelled on Unity's `CanvasGroup`.
///
/// All fields have serde defaults, so `{}` is the neutral component and legacy
/// scene JSON remains valid.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiCanvasGroup {
    /// Alpha multiplier applied to the owner and every UI descendant in `[0, 1]`.
    #[serde(default = "default_group_alpha")]
    pub alpha: f32,
    /// When `false`, the owner and every UI descendant reject UI input.
    #[serde(default = "default_group_flag")]
    pub interactable: bool,
    /// When `false`, the owner and every UI descendant are transparent to pointer
    /// hit testing.
    #[serde(default = "default_group_flag")]
    pub blocks_raycasts: bool,
    /// When `true`, ancestor canvas groups do not apply to this group's node
    /// or its subtree.
    #[serde(default)]
    pub ignore_parent_groups: bool,
}

impl Default for UiCanvasGroup {
    fn default() -> Self {
        Self {
            alpha: 1.0,
            interactable: true,
            blocks_raycasts: true,
            ignore_parent_groups: false,
        }
    }
}

impl UiCanvasGroup {
    /// Rejects a non-finite or out-of-range alpha.
    #[must_use]
    pub fn valid(self) -> bool {
        self.alpha.is_finite() && (0.0..=1.0).contains(&self.alpha)
    }
}

/// Effective canvas-group values for one UI element after resolving its
/// ancestry. `Default` is the unaffected legacy state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CanvasGroupEffect {
    pub alpha: f32,
    pub interactable: bool,
    pub blocks_raycasts: bool,
}

impl Default for CanvasGroupEffect {
    fn default() -> Self {
        Self {
            alpha: 1.0,
            interactable: true,
            blocks_raycasts: true,
        }
    }
}

impl CanvasGroupEffect {
    fn apply(&mut self, group: UiCanvasGroup) {
        self.alpha *= group.alpha;
        self.interactable &= group.interactable;
        self.blocks_raycasts &= group.blocks_raycasts;
    }
}

/// Collects and validates all authored canvas groups for one extraction.
/// Inactive groups are validated as well as active ones; the scene is read
/// only.
pub(crate) fn collect_canvas_groups(
    scene: &SceneGraph,
) -> Result<HashMap<NodeId, UiCanvasGroup>, GameplayError> {
    let mut groups = HashMap::new();
    for (owner, group) in scene.components::<UiCanvasGroup>() {
        if !group.valid() {
            return Err(format!("invalid {UI_CANVAS_GROUP_SCHEMA} descriptor").into());
        }
        if groups.len() >= MAX_UI_CANVAS_GROUPS {
            return Err("scene UI canvas group capacity".into());
        }
        groups.insert(owner, *group);
    }
    Ok(groups)
}

/// Resolves the effective alpha and interaction flags for one UI element.
///
/// The walk starts at the element's own node and climbs the scene parents. A
/// group on a node contributes before `ignore_parent_groups` can stop the
/// climb, so the group that resets inheritance still applies to itself and
/// its subtree.
pub(crate) fn resolve_canvas_group_effect(
    scene: &SceneGraph,
    groups: &HashMap<NodeId, UiCanvasGroup>,
    owner: NodeId,
) -> Result<CanvasGroupEffect, GameplayError> {
    let mut effect = CanvasGroupEffect::default();
    let mut current = Some(owner);
    while let Some(node) = current {
        if let Some(group) = groups.get(&node) {
            effect.apply(*group);
            if group.ignore_parent_groups {
                break;
            }
        }
        current = scene.parent(node)?;
    }
    Ok(effect)
}

/// Applies the effective canvas alpha to an extracted snapshot copy. Callers
/// must pass cloned descriptor/image values, never authored scene storage.
pub(crate) fn apply_canvas_alpha(
    descriptor: &mut UiElement,
    image: Option<&mut UiImage>,
    text_shadow: Option<&mut UiTextShadow>,
    text_outline: Option<&mut UiTextOutline>,
    alpha: f32,
) {
    if alpha == 1.0 {
        return;
    }
    descriptor.color[3] *= alpha;
    if let Some(text) = descriptor.text.as_mut() {
        text.color[3] *= alpha;
    }
    if let Some(image) = image {
        image.tint[3] *= alpha;
    }
    if let Some(shadow) = text_shadow {
        shadow.color[3] *= alpha;
    }
    if let Some(outline) = text_outline {
        outline.color[3] *= alpha;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_scene::tests::element;
    use crate::ui_scene::{UiText, UiTextAlign, UiTextVAlign, extract_scene_ui};
    use voxy_scene::Transform;

    fn spawn_element(scene: &mut SceneGraph, parent: Option<NodeId>, value: UiElement) -> NodeId {
        let node = scene
            .spawn(parent, Transform::default())
            .expect("spawn UI node");
        scene
            .insert_component(node, value)
            .expect("insert UiElement");
        node
    }

    fn group(alpha: f32, interactable: bool, blocks_raycasts: bool) -> UiCanvasGroup {
        UiCanvasGroup {
            alpha,
            interactable,
            blocks_raycasts,
            ignore_parent_groups: false,
        }
    }

    fn set_text(scene: &mut SceneGraph, node: NodeId, alpha: f32) {
        let mut value = scene.component::<UiElement>(node).unwrap().unwrap().clone();
        value.text = Some(UiText {
            font: "axis".into(),
            content: "PLAY".into(),
            size: 18.0,
            color: [0.9, 0.8, 0.7, alpha],
        });
        scene.insert_component(node, value).unwrap();
    }

    fn set_image_tint(scene: &mut SceneGraph, node: NodeId, alpha: f32) {
        let image = UiImage {
            texture: "ui/panel".into(),
            tint: [0.8, 0.6, 0.4, alpha],
            ..UiImage::default()
        };
        scene.insert_component(node, image).unwrap();
    }

    #[test]
    fn alpha_multiplies_owner_descendants_color_text_and_image_without_mutating_scene() {
        let mut scene = SceneGraph::new(8);
        let root = spawn_element(&mut scene, None, {
            let mut value = element(Some("lobby"));
            value.color[3] = 0.8;
            value
        });
        set_text(&mut scene, root, 0.6);
        set_image_tint(&mut scene, root, 0.5);
        let child = spawn_element(&mut scene, Some(root), {
            let mut value = element(None);
            value.origin = [0.1, 0.2];
            value.size = [0.5, 0.5];
            value.color[3] = 0.6;
            value
        });
        set_text(&mut scene, child, 0.4);
        let grandchild = spawn_element(&mut scene, Some(child), {
            let mut value = element(Some("start"));
            value.color[3] = 1.0;
            value
        });
        let sibling = spawn_element(&mut scene, None, element(Some("outside")));
        let authored_root = scene.component::<UiElement>(root).unwrap().unwrap().clone();
        let authored_image = scene.component::<UiImage>(root).unwrap().unwrap().clone();
        let authored_child = scene
            .component::<UiElement>(child)
            .unwrap()
            .unwrap()
            .clone();

        scene
            .insert_component(root, group(0.5, true, true))
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [960.0, 540.0], 8).unwrap();
        let by_owner = |owner: NodeId| {
            snapshot
                .elements
                .iter()
                .find(|element| element.owner == owner)
                .unwrap()
        };

        let root_snapshot = by_owner(root);
        assert_eq!(root_snapshot.descriptor.color[3], 0.4);
        assert_eq!(
            root_snapshot.descriptor.text.as_ref().unwrap().color[3],
            0.3
        );
        assert_eq!(root_snapshot.image.as_ref().unwrap().tint[3], 0.25);
        assert_eq!(root_snapshot.group_alpha, 0.5);
        assert!(root_snapshot.interactable && root_snapshot.blocks_raycasts);
        assert_eq!(by_owner(child).descriptor.color[3], 0.3);
        assert_eq!(
            by_owner(child).descriptor.text.as_ref().unwrap().color[3],
            0.2
        );
        assert_eq!(by_owner(grandchild).descriptor.color[3], 0.5);
        assert_eq!(by_owner(grandchild).group_alpha, 0.5);
        // A non-descendant sibling is untouched.
        let sibling_snapshot = by_owner(sibling);
        assert_eq!(sibling_snapshot.descriptor.color, [0.2, 0.3, 0.4, 1.0]);
        assert_eq!(sibling_snapshot.group_alpha, 1.0);
        assert!(sibling_snapshot.interactable && sibling_snapshot.blocks_raycasts);

        // Slot geometry and clipping are independent of alpha.
        assert_eq!(by_owner(child).rect, [96.0, 108.0, 480.0, 270.0]);
        assert_eq!(by_owner(child).clip, Some([96.0, 108.0, 480.0, 270.0]));
        assert_eq!(by_owner(grandchild).rect, [96.0, 108.0, 480.0, 270.0]);
        assert_eq!(by_owner(grandchild).clip, by_owner(child).clip);

        // Authored descriptors keep their original alpha.
        assert_eq!(
            scene.component::<UiElement>(root).unwrap().unwrap(),
            &authored_root
        );
        assert_eq!(
            scene.component::<UiImage>(root).unwrap().unwrap(),
            &authored_image
        );
        assert_eq!(
            scene.component::<UiElement>(child).unwrap().unwrap(),
            &authored_child
        );
        assert_eq!(authored_root.color[3], 0.8);
        assert_eq!(authored_child.color[3], 0.6);
        assert_eq!(authored_root.text.as_ref().unwrap().color[3], 0.6);
        assert_eq!(authored_image.tint[3], 0.5);
    }

    #[test]
    fn nested_groups_multiply_and_ignore_parent_groups_resets_inheritance() {
        let mut scene = SceneGraph::new(8);
        let outer = spawn_element(&mut scene, None, element(None));
        let plain_child = spawn_element(&mut scene, Some(outer), element(None));
        let inner = spawn_element(&mut scene, Some(outer), element(None));
        let inner_child = spawn_element(&mut scene, Some(inner), element(None));
        let reset = spawn_element(&mut scene, Some(outer), element(None));
        let reset_child = spawn_element(&mut scene, Some(reset), element(None));

        scene
            .insert_component(outer, group(0.5, false, true))
            .unwrap();
        scene
            .insert_component(inner, group(0.5, true, true))
            .unwrap();
        let mut reset_group = group(0.8, true, false);
        reset_group.ignore_parent_groups = true;
        scene.insert_component(reset, reset_group).unwrap();
        // A group on a non-UI bridge node still affects its UI descendants.
        let bridge = scene.spawn(Some(outer), Transform::default()).unwrap();
        let bridge_child = spawn_element(&mut scene, Some(bridge), element(None));
        scene
            .insert_component(bridge, group(0.25, true, true))
            .unwrap();

        let snapshot = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        let by_owner = |owner: NodeId| {
            snapshot
                .elements
                .iter()
                .find(|element| element.owner == owner)
                .unwrap()
        };
        // Outer 0.5 * inner 0.5; interaction is inherited from the outer group.
        assert!((by_owner(inner_child).group_alpha - 0.25).abs() < f32::EPSILON);
        assert!(!by_owner(plain_child).interactable);
        assert!(!by_owner(inner_child).interactable);
        assert!(by_owner(inner_child).blocks_raycasts);
        assert!(!by_owner(inner).interactable);
        assert_eq!(by_owner(inner).group_alpha, 0.25);
        // ignore_parent_groups starts a new context: outer alpha 0.5 and
        // interactable=false no longer apply, but the reset group's own
        // alpha/blocks_raycasts still do.
        assert_eq!(by_owner(reset).group_alpha, 0.8);
        assert_eq!(by_owner(reset_child).group_alpha, 0.8);
        assert!(by_owner(reset_child).interactable);
        assert!(!by_owner(reset_child).blocks_raycasts);
        assert_eq!(by_owner(reset_child).descriptor.color[3], 0.8);
        // The bridge node has no UiElement; its subtree still inherits both
        // the bridge group and the outer group.
        assert_eq!(by_owner(bridge_child).group_alpha, 0.125);
        assert!(!by_owner(bridge_child).interactable);
    }

    #[test]
    fn zero_alpha_keeps_snapshot_geometry_interaction_and_visual_order() {
        let mut scene = SceneGraph::new(2);
        let root = spawn_element(&mut scene, None, element(Some("fade")));
        scene
            .insert_component(root, group(0.0, true, true))
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [100.0, 100.0], 2).unwrap();
        let element = &snapshot.elements[0];
        assert_eq!(element.descriptor.color[3], 0.0);
        assert_eq!(element.rect, [0.0, 0.0, 100.0, 100.0]);
        assert_eq!(element.clip, Some([0.0, 0.0, 100.0, 100.0]));
        assert_eq!(element.group_alpha, 0.0);
        assert!(element.interactable && element.blocks_raycasts);
        assert_eq!(snapshot.elements.len(), 1);
    }

    #[test]
    fn registered_scene_document_round_trips_alpha_and_interaction_flags() {
        use std::collections::BTreeMap;
        use voxy_scene::{ComponentRegistry, ObjectId, SceneDocument, SceneObject};

        let mut registry = ComponentRegistry::default();
        crate::register_components(&mut registry).unwrap();
        let document = SceneDocument {
            version: 1,
            objects: vec![SceneObject {
                id: ObjectId("fade".into()),
                parent: None,
                name: "Fade group".into(),
                active: true,
                translation: [0.0; 3],
                precise_translation_bits: None,
                rotation: [0.0, 0.0, 0.0, 1.0],
                scale: [1.0; 3],
                components: BTreeMap::from([
                    (
                        "game.ui-element.v1".into(),
                        serde_json::to_value(element(Some("start"))).unwrap(),
                    ),
                    (
                        UI_CANVAS_GROUP_SCHEMA.into(),
                        serde_json::json!({
                            "alpha": 0.25,
                            "interactable": false,
                            "blocks_raycasts": false,
                            "ignore_parent_groups": true
                        }),
                    ),
                ]),
            }],
        };
        let loaded = SceneDocument::from_json(&document.to_json().unwrap())
            .unwrap()
            .load(&registry, 1)
            .unwrap();
        assert_eq!(loaded.capture(&registry).unwrap(), document);
        crate::validate_game_descriptors(&loaded.graph, 1).unwrap();
        let snapshot = extract_scene_ui(&loaded.graph, [100.0; 2], 1).unwrap();
        let element = &snapshot.elements[0];
        assert_eq!(element.descriptor.color[3], 0.25);
        assert_eq!(element.group_alpha, 0.25);
        assert!(!element.interactable);
        assert!(!element.blocks_raycasts);
    }

    #[test]
    fn canvas_group_defaults_serde_schema_and_unknown_fields() {
        assert_eq!(UI_CANVAS_GROUP_SCHEMA, "game.ui-canvas-group.v1");
        let parsed: UiCanvasGroup = serde_json::from_str("{}").unwrap();
        assert_eq!(parsed, UiCanvasGroup::default());
        assert_eq!(parsed.alpha, 1.0);
        assert!(parsed.interactable && parsed.blocks_raycasts);
        assert!(!parsed.ignore_parent_groups);
        let parsed: UiCanvasGroup = serde_json::from_str(
            r#"{"alpha":0.25,"interactable":false,"blocks_raycasts":false,"ignore_parent_groups":true}"#,
        )
        .unwrap();
        assert_eq!(parsed.alpha, 0.25);
        assert!(!parsed.interactable && !parsed.blocks_raycasts);
        assert!(parsed.ignore_parent_groups);
        let value = serde_json::to_value(parsed).unwrap();
        assert_eq!(
            serde_json::from_value::<UiCanvasGroup>(value).unwrap(),
            parsed
        );
        assert!(serde_json::from_str::<UiCanvasGroup>(r#"{"alpha":0.5,"extra":true}"#).is_err());
    }

    #[test]
    fn validation_rejects_nonfinite_out_of_range_alpha_and_the_group_budget() {
        let mut scene = SceneGraph::new(3);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, element(None)).unwrap();
        for alpha in [f32::NAN, f32::INFINITY, -0.01, 1.01] {
            scene
                .insert_component(owner, group(alpha, true, true))
                .unwrap();
            assert!(!group(alpha, true, true).valid());
            assert!(extract_scene_ui(&scene, [100.0; 2], 3).is_err());
            // The shared authoring/play preflight runs the same extraction.
            assert!(crate::validate_game_descriptors(&scene, 3).is_err());
        }
        for alpha in [0.0, 0.5, 1.0] {
            scene
                .insert_component(owner, group(alpha, false, false))
                .unwrap();
            assert!(group(alpha, false, false).valid());
            assert!(extract_scene_ui(&scene, [100.0; 2], 3).is_ok());
            assert!(crate::validate_game_descriptors(&scene, 3).is_ok());
        }

        let mut many = SceneGraph::new(MAX_UI_CANVAS_GROUPS + 1);
        for index in 0..=MAX_UI_CANVAS_GROUPS {
            let node = many.spawn(None, Transform::default()).unwrap();
            many.insert_component(node, element(None)).unwrap();
            many.insert_component(node, group(0.5, true, true)).unwrap();
            let result = extract_scene_ui(&many, [100.0; 2], MAX_UI_CANVAS_GROUPS + 1);
            if index < MAX_UI_CANVAS_GROUPS {
                assert!(result.is_ok(), "group {index}");
            } else {
                assert_eq!(
                    result.unwrap_err().to_string(),
                    "scene UI canvas group capacity"
                );
            }
        }
        // The budget only counts groups, not plain UI elements.
        let first = many.nodes().next().unwrap().0;
        many.remove_component::<UiCanvasGroup>(first).unwrap();
        assert!(extract_scene_ui(&many, [100.0; 2], MAX_UI_CANVAS_GROUPS + 1).is_ok());
    }

    #[test]
    fn legacy_snapshot_fields_are_bit_identical_when_no_group_is_present() {
        let mut scene = SceneGraph::new(2);
        let node = scene.spawn(None, Transform::default()).unwrap();
        let mut value = element(Some("legacy"));
        value.color = [0.2, 0.3, 0.4, 0.75];
        value.origin = [0.25, 0.5];
        value.size = [0.5, 0.25];
        scene.insert_component(node, value.clone()).unwrap();
        let snapshot = extract_scene_ui(&scene, [400.0, 200.0], 2).unwrap();
        let extracted = &snapshot.elements[0];
        assert_eq!(extracted.descriptor, value);
        assert_eq!(extracted.rect, [100.0, 100.0, 200.0, 50.0]);
        assert_eq!(extracted.group_alpha.to_bits(), 1.0_f32.to_bits());
        assert!(extracted.interactable);
        assert!(extracted.blocks_raycasts);
        assert!(extracted.image.is_none());
        assert_eq!(
            snapshot.elements,
            vec![crate::ui_scene::UiElementSnapshot {
                owner: node,
                descriptor: value,
                image: None,
                control: None,
                control_state: None,
                accessibility: None,
                text_input: None,
                text_input_placeholder_active: false,
                text_shadow: None,
                text_outline: None,
                text_spacing: None,
                text_best_fit: None,
                text_overflow: None,
                aspect_ratio_fitter: None,
                rich_text: None,
                text_align: UiTextAlign::Start,
                text_valign: UiTextVAlign::Top,
                rect: [100.0, 100.0, 200.0, 50.0],
                clip: Some([100.0, 100.0, 200.0, 50.0]),
                scroll: [0.0; 2],
                zoom: 1.0,
                scrollable: false,
                enabled: true,
                selected: None,
                group_alpha: 1.0,
                interactable: true,
                blocks_raycasts: true,
            }]
        );
    }
}
