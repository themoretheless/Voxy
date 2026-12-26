//! Unity-style max-line clipping and ellipsis for authored UI labels.
//!
//! [`UiTextOverflow`] is an optional component on the same `UiElement` node as
//! the text it limits. Extraction copies the descriptor into the accepted
//! snapshot and `prepare_ui_text*` resolves the visible text, line count and
//! truncation state at prepare time. Resolved geometry is never checkpointed.
//! Without the component the legacy layout stays bit-identical; a textless
//! element is a validated no-op.
use super::{UiElement, UiElementSnapshot};
use crate::GameplayError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use voxy_scene::{NodeId, SceneGraph};

pub const UI_TEXT_OVERFLOW_SCHEMA: &str = "game.ui-text-overflow.v1";
/// Smallest allowed visible line count.
pub const MIN_UI_TEXT_OVERFLOW_MAX_LINES: u8 = 1;
/// Largest allowed visible line count.
pub const MAX_UI_TEXT_OVERFLOW_MAX_LINES: u8 = 16;
/// Default visible line count when `max_lines` is omitted.
pub const DEFAULT_UI_TEXT_OVERFLOW_MAX_LINES: u8 = 1;
/// Unicode horizontal ellipsis appended to the last visible line.
pub const UI_TEXT_ELLIPSIS: char = '\u{2026}';

fn default_max_lines() -> u8 {
    DEFAULT_UI_TEXT_OVERFLOW_MAX_LINES
}

fn default_ellipsis() -> bool {
    true
}

/// Max-line overflow policy for one label.
///
/// `max_lines` is `1..=16` and defaults to `1`; `ellipsis` defaults to `true`.
/// Presence enables the policy (there is no extra flag); unknown fields and
/// out-of-range `max_lines` reject. `max_lines` is validated even on inactive
/// nodes. Attach to a same-owner `game.ui-element.v1`; textless elements are
/// valid no-ops. At prepare time the layout wraps at the element clip width:
/// text that requires more than `max_lines` rows is clipped to that many rows
/// and, when `ellipsis` is set, the last visible row is shortened to the
/// longest UTF-8 prefix whose shape with an appended `…` fits the width.
/// Editable single-line scrolling fields do not wrap and keep their scrolling
/// window instead of this policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct UiTextOverflow {
    pub max_lines: u8,
    pub ellipsis: bool,
}

impl Default for UiTextOverflow {
    fn default() -> Self {
        Self {
            max_lines: default_max_lines(),
            ellipsis: default_ellipsis(),
        }
    }
}

impl UiTextOverflow {
    /// Rejects `max_lines` outside `1..=16`.
    #[must_use]
    pub fn valid(&self) -> bool {
        (MIN_UI_TEXT_OVERFLOW_MAX_LINES..=MAX_UI_TEXT_OVERFLOW_MAX_LINES).contains(&self.max_lines)
    }
}

/// Effective visible line cap for an element, ignoring editable fields that
/// keep the legacy horizontally scrolling single-line window.
#[must_use]
pub(crate) fn label_max_lines(element: &UiElementSnapshot) -> Option<usize> {
    let overflow = element.text_overflow?;
    let editable = element.text_input.is_some() && !element.text_input_placeholder_active;
    (!editable).then_some(overflow.max_lines as usize)
}

/// Validates every overflow descriptor, active or inactive, requires a
/// same-owner `UiElement`, and returns the accepted map. Textless elements are
/// accepted as no-ops.
pub(super) fn collect(
    scene: &SceneGraph,
) -> Result<HashMap<NodeId, UiTextOverflow>, GameplayError> {
    let mut overflows = HashMap::new();
    for (owner, overflow) in scene.components::<UiTextOverflow>() {
        if !overflow.valid() {
            return Err("invalid game.ui-text-overflow.v1 descriptor".into());
        }
        if scene.component::<UiElement>(owner)?.is_none() {
            return Err("game.ui-text-overflow.v1 requires a same-owner game.ui-element.v1".into());
        }
        overflows.insert(owner, *overflow);
    }
    Ok(overflows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_scene::tests::element;
    use crate::{UiText, UiTextOverflow as Exported, extract_scene_ui};
    use voxy_scene::Transform;

    fn label_scene(overflow: Option<UiTextOverflow>) -> (SceneGraph, NodeId) {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut value = element(None);
        value.text = Some(UiText {
            font: "interface".into(),
            content: "one two three".into(),
            size: 20.0,
            color: [1.0; 4],
        });
        scene.insert_component(owner, value).unwrap();
        if let Some(overflow) = overflow {
            scene.insert_component(owner, overflow).unwrap();
        }
        (scene, owner)
    }

    #[test]
    fn serde_defaults_bounds_unknown_fields_and_roundtrip_are_strict() {
        let parsed: UiTextOverflow = serde_json::from_str("{}").unwrap();
        assert_eq!(parsed, UiTextOverflow::default());
        assert_eq!(parsed.max_lines, 1);
        assert!(parsed.ellipsis);
        assert!(parsed.valid());
        assert_eq!(
            serde_json::to_value(parsed).unwrap(),
            serde_json::json!({"max_lines": 1, "ellipsis": true})
        );
        assert_eq!(
            serde_json::from_str::<UiTextOverflow>(r#"{"max_lines":3,"ellipsis":false}"#).unwrap(),
            UiTextOverflow {
                max_lines: 3,
                ellipsis: false
            }
        );
        let partial: UiTextOverflow = serde_json::from_str(r#"{"max_lines":4}"#).unwrap();
        assert_eq!(partial.max_lines, 4);
        assert!(partial.ellipsis);
        let partial: UiTextOverflow = serde_json::from_str(r#"{"ellipsis":false}"#).unwrap();
        assert_eq!(partial.max_lines, 1);
        assert!(!partial.ellipsis);
        let mut unknown = serde_json::to_value(parsed).unwrap();
        unknown["enabled"] = true.into();
        assert!(serde_json::from_value::<UiTextOverflow>(unknown).is_err());
        assert!(serde_json::from_str::<UiTextOverflow>(r#"{"max_lines":300}"#).is_err());

        for max_lines in [
            MIN_UI_TEXT_OVERFLOW_MAX_LINES,
            MAX_UI_TEXT_OVERFLOW_MAX_LINES,
            2,
            16,
        ] {
            let overflow = UiTextOverflow {
                max_lines,
                ellipsis: max_lines % 2 == 0,
            };
            assert!(overflow.valid(), "{overflow:?}");
            let roundtrip: UiTextOverflow =
                serde_json::from_value(serde_json::to_value(overflow).unwrap()).unwrap();
            assert_eq!(roundtrip, overflow);
        }
        for bad in [
            UiTextOverflow {
                max_lines: 0,
                ..Default::default()
            },
            UiTextOverflow {
                max_lines: 17,
                ..Default::default()
            },
            UiTextOverflow {
                max_lines: u8::MAX,
                ..Default::default()
            },
        ] {
            assert!(!bad.valid(), "{bad:?}");
        }
    }

    #[test]
    fn extraction_copies_overflow_and_keeps_legacy_none_exact() {
        let overflow = UiTextOverflow {
            max_lines: 3,
            ellipsis: false,
        };
        let snapshot = extract_scene_ui(&label_scene(Some(overflow)).0, [200.0, 100.0], 4).unwrap();
        assert_eq!(snapshot.elements[0].text_overflow, Some(overflow));
        let legacy = extract_scene_ui(&label_scene(None).0, [200.0, 100.0], 4).unwrap();
        assert_eq!(legacy.elements[0].text_overflow, None);
        let defaulted = extract_scene_ui(
            &label_scene(Some(UiTextOverflow::default())).0,
            [200.0, 100.0],
            4,
        )
        .unwrap();
        assert_eq!(
            defaulted.elements[0].text_overflow,
            Some(UiTextOverflow::default())
        );
        // The descriptor is stored; resolved truncation is derived by prepare.
        assert_eq!(
            defaulted.elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "one two three"
        );
        assert_eq!(Exported::default(), UiTextOverflow::default());
        assert_eq!(UI_TEXT_ELLIPSIS, '\u{2026}');
    }

    #[test]
    fn overflow_requires_same_owner_element_and_validates_inactive_nodes() {
        let mut missing = SceneGraph::new(1);
        let orphan = missing.spawn(None, Transform::default()).unwrap();
        missing
            .insert_component(orphan, UiTextOverflow::default())
            .unwrap();
        assert!(extract_scene_ui(&missing, [100.0; 2], 4).is_err());
        missing.set_active(orphan, false).unwrap();
        assert!(extract_scene_ui(&missing, [100.0; 2], 4).is_err());

        let (mut invalid, owner) = label_scene(Some(UiTextOverflow {
            max_lines: 0,
            ellipsis: true,
        }));
        assert!(extract_scene_ui(&invalid, [100.0; 2], 4).is_err());
        invalid.set_active(owner, false).unwrap();
        assert!(extract_scene_ui(&invalid, [100.0; 2], 4).is_err());

        let mut textless = SceneGraph::new(1);
        let node = textless.spawn(None, Transform::default()).unwrap();
        textless.insert_component(node, element(None)).unwrap();
        textless
            .insert_component(
                node,
                UiTextOverflow {
                    max_lines: 2,
                    ellipsis: false,
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&textless, [100.0; 2], 4).unwrap();
        assert_eq!(snapshot.elements.len(), 1);
        assert!(snapshot.elements[0].descriptor.text.is_none());
        assert_eq!(
            snapshot.elements[0].text_overflow,
            Some(UiTextOverflow {
                max_lines: 2,
                ellipsis: false
            })
        );
    }

    #[test]
    fn overflow_cap_is_ignored_for_editable_fields_and_used_for_labels() {
        let snapshot = extract_scene_ui(
            &label_scene(Some(UiTextOverflow {
                max_lines: 2,
                ellipsis: true,
            }))
            .0,
            [200.0, 100.0],
            4,
        )
        .unwrap();
        assert_eq!(label_max_lines(&snapshot.elements[0]), Some(2));
        let mut editable = snapshot.elements[0].clone();
        editable.text_input = Some(crate::UiTextInput::default());
        assert_eq!(label_max_lines(&editable), None);
        let mut placeholder = editable.clone();
        placeholder.text_input_placeholder_active = true;
        assert_eq!(label_max_lines(&placeholder), Some(2));
        let mut plain = snapshot.elements[0].clone();
        plain.text_overflow = None;
        assert_eq!(label_max_lines(&plain), None);
    }
}
