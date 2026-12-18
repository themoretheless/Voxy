//! Optional input legends belong to the display. A recording or save retains
//! the authored element and all its variants regardless of the current device.
use crate::{GameplayError, SceneUiLocalizedExtras, SceneUiSnapshot, UiElement, UiTextInput};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use voxy_scene::{NodeId, SceneGraph};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiInputHints {
    /// The player uses movement and camera gestures on the game surface.
    pub gestures: String,
    /// The host supplies separate direction and action buttons.
    pub touch_buttons: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiHintSource {
    Gestures,
    TouchButtons,
}

impl SceneUiSnapshot {
    /// Apply to a display snapshot extracted from the same graph.
    ///
    /// Localized input-hint companions for the active locale are resolved on
    /// demand. Callers that already hold resolved extras can use
    /// [`Self::apply_input_hints_with_extras`] instead.
    pub fn apply_input_hints(&mut self, scene: &SceneGraph, source: UiHintSource) {
        let extras = crate::ui_scene::resolve_scene_ui_localized_extras(scene).unwrap_or_default();
        self.apply_input_hints_with_extras(scene, &extras, source);
    }

    /// Apply the localized hint variants resolved by
    /// [`crate::extract_scene_ui_with_localization`].
    ///
    /// Owners without a `UiLocalizedInputHints` companion keep their authored
    /// `UiInputHints` variants. An accessibility label that mirrored the
    /// descriptor text before this call follows the applied variant, exactly
    /// like [`Self::apply_input_hints`].
    pub fn apply_input_hints_with_extras(
        &mut self,
        scene: &SceneGraph,
        extras: &SceneUiLocalizedExtras,
        source: UiHintSource,
    ) {
        for (owner, authored) in scene.components::<UiInputHints>() {
            let Some(element) = self.elements.iter_mut().find(|e| e.owner == owner) else {
                continue;
            };
            let hints = extras.input_hints.get(&owner).unwrap_or(authored);
            if element.text_input.is_none()
                && let Some(text) = &mut element.descriptor.text
            {
                let current = match source {
                    UiHintSource::Gestures => &hints.gestures,
                    UiHintSource::TouchButtons => &hints.touch_buttons,
                };
                if let Some(semantics) = &mut element.accessibility
                    && semantics.label == text.content
                {
                    semantics.label.clone_from(current);
                }
                text.content.clone_from(current);
                // Hint variants are plain display text: stale rich spans
                // from the replaced label no longer describe these bytes.
                element.rich_text = None;
            }
        }
    }
}

pub(crate) fn validate(
    scene: &SceneGraph,
    elements: &HashMap<NodeId, UiElement>,
    inputs: &HashMap<NodeId, UiTextInput>,
    mut bytes: usize,
) -> Result<(), GameplayError> {
    for (owner, hints) in scene.components::<UiInputHints>() {
        if inputs.contains_key(&owner) || elements.get(&owner).is_none_or(|e| e.text.is_none()) {
            return Err("UI input hints require a non-editable text element".into());
        }
        for variant in [&hints.gestures, &hints.touch_buttons] {
            if variant.trim().is_empty()
                || variant.len() > 256
                || variant.chars().any(char::is_control)
            {
                return Err("invalid game.ui-input-hints.v1 text".into());
            }
            bytes = bytes
                .checked_add(variant.len())
                .ok_or("scene UI text capacity")?;
            if bytes > 65536 {
                return Err("scene UI text capacity".into());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{UiText, extract_scene_ui, ui_scene::tests::element};
    use voxy_scene::Transform;

    fn hint() -> UiInputHints {
        UiInputHints {
            gestures: "Drag to move".into(),
            touch_buttons: "Use the arrows".into(),
        }
    }

    fn make(count: usize, bytes: usize) -> (SceneGraph, NodeId) {
        let mut graph = SceneGraph::new(count);
        let mut first = None;
        for _ in 0..count {
            let id = graph.spawn(None, Transform::default()).unwrap();
            first.get_or_insert(id);
            let mut label = element(None);
            label.text = Some(UiText {
                font: "body".into(),
                size: 16.,
                color: [1.; 4],
                content: "WASD".into(),
            });
            graph.insert_component(id, label).unwrap();
            graph
                .insert_component(
                    id,
                    crate::UiAccessibility {
                        role: crate::UiRole::Text,
                        label: "WASD".into(),
                        description: String::new(),
                        hidden: false,
                    },
                )
                .unwrap();
            let mut text = hint();
            if bytes != 0 {
                text.gestures = "x".repeat(bytes);
            }
            graph.insert_component(id, text).unwrap();
        }
        (graph, first.unwrap())
    }

    #[test]
    fn control_legends_change_only_the_host_view() {
        let (graph, id) = make(1, 0);
        let original = extract_scene_ui(&graph, [900., 540.], 1).unwrap();
        let content = |snapshot: &SceneUiSnapshot| {
            snapshot.elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content
                .clone()
        };
        assert_eq!(content(&original), "WASD");
        for (mode, expected) in [
            (UiHintSource::Gestures, "Drag to move"),
            (UiHintSource::TouchButtons, "Use the arrows"),
        ] {
            let mut view = original.clone();
            view.apply_input_hints(&graph, mode);
            assert_eq!(content(&view), expected);
            assert_eq!(view.elements[0].rect, original.elements[0].rect);
            assert_eq!(view.elements[0].owner, id);
            assert_eq!(view.accessibility_tree()[0].label, expected);
        }
        assert_eq!(extract_scene_ui(&graph, [900., 540.], 1).unwrap(), original);
    }

    #[test]
    fn reject_orphans_bad_text_and_total_capacity() {
        let mut graph = SceneGraph::new(1);
        let owner = graph.spawn(None, Transform::default()).unwrap();
        graph.insert_component(owner, hint()).unwrap();
        assert!(extract_scene_ui(&graph, [800., 600.], 1).is_err());
        graph.insert_component(owner, element(None)).unwrap();
        assert!(extract_scene_ui(&graph, [800., 600.], 1).is_err());
        for text in [String::new(), "a\nb".into(), "x".repeat(257)] {
            let (mut graph, id) = make(1, 0);
            graph
                .insert_component(
                    id,
                    UiInputHints {
                        touch_buttons: text,
                        ..hint()
                    },
                )
                .unwrap();
            assert!(extract_scene_ui(&graph, [800., 600.], 1).is_err());
        }
        let (too_large, _) = make(250, 256);
        assert!(extract_scene_ui(&too_large, [800., 600.], 250).is_err());
        let (mut editable, id) = make(1, 0);
        editable
            .insert_component(
                id,
                UiTextInput {
                    text: "name".into(),
                    max_bytes: 20,
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(extract_scene_ui(&editable, [800., 600.], 1).is_err());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one localized hint scene covers both variants, fallback owner and locale switch"
    )]
    fn localized_input_hints_use_resolved_extras_and_follow_locale_changes() {
        let mut graph = SceneGraph::new(5);
        let table_owner = graph.spawn(None, Transform::default()).unwrap();
        graph
            .insert_component(
                table_owner,
                crate::LocalizationTable {
                    default_locale: "en".into(),
                    fallback_locale: None,
                    locales: vec!["en".into(), "ru".into()],
                    entries: vec![
                        crate::LocalizationEntry {
                            key: "hints.gestures".into(),
                            translations: [
                                ("en".to_owned(), "Swipe to move".to_owned()),
                                ("ru".to_owned(), "Смахните для движения".to_owned()),
                            ]
                            .into_iter()
                            .collect(),
                        },
                        crate::LocalizationEntry {
                            key: "hints.buttons".into(),
                            translations: [
                                ("en".to_owned(), "Use arrows".to_owned()),
                                ("ru".to_owned(), "Используйте стрелки".to_owned()),
                            ]
                            .into_iter()
                            .collect(),
                        },
                    ],
                    ..Default::default()
                },
            )
            .unwrap();
        let make_label = |graph: &mut SceneGraph, content: &str| {
            let owner = graph.spawn(None, Transform::default()).unwrap();
            let mut label = element(None);
            label.text = Some(UiText {
                font: "body".into(),
                size: 16.,
                color: [1.; 4],
                content: content.into(),
            });
            graph.insert_component(owner, label).unwrap();
            graph
                .insert_component(
                    owner,
                    crate::UiAccessibility {
                        role: crate::UiRole::Text,
                        label: content.into(),
                        description: String::new(),
                        hidden: false,
                    },
                )
                .unwrap();
            graph.insert_component(owner, hint()).unwrap();
            owner
        };
        let id = make_label(&mut graph, "WASD");
        graph
            .insert_component(
                id,
                crate::UiLocalizedInputHints {
                    gestures: crate::UiLocalizedText {
                        key: "hints.gestures".into(),
                        arguments: Default::default(),
                    },
                    touch_buttons: crate::UiLocalizedText {
                        key: "hints.buttons".into(),
                        arguments: Default::default(),
                    },
                },
            )
            .unwrap();
        let plain = make_label(&mut graph, "Space");

        let content = |snapshot: &SceneUiSnapshot, owner| {
            snapshot
                .elements
                .iter()
                .find(|element| element.owner == owner)
                .unwrap()
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content
                .clone()
        };
        let label = |snapshot: &SceneUiSnapshot, owner| {
            snapshot
                .accessibility_tree()
                .into_iter()
                .find(|node| node.owner == owner)
                .unwrap()
                .label
        };

        let (original, extras) =
            crate::extract_scene_ui_with_localization(&graph, [900., 540.], 2).unwrap();
        assert_eq!(content(&original, id), "WASD");
        assert_eq!(extras.input_hints[&id].gestures, "Swipe to move");
        assert_eq!(extras.input_hints[&id].touch_buttons, "Use arrows");

        let mut view = original.clone();
        view.apply_input_hints_with_extras(&graph, &extras, UiHintSource::Gestures);
        assert_eq!(content(&view, id), "Swipe to move");
        assert_eq!(label(&view, id), "Swipe to move");
        assert_eq!(content(&view, plain), "Drag to move");
        assert_eq!(label(&view, plain), "Drag to move");
        assert_eq!(content(&original, id), "WASD");

        let mut view = original.clone();
        view.apply_input_hints(&graph, UiHintSource::TouchButtons);
        assert_eq!(content(&view, id), "Use arrows");
        assert_eq!(label(&view, id), "Use arrows");
        assert_eq!(content(&view, plain), "Use the arrows");

        let locale_owner = graph.spawn(None, Transform::default()).unwrap();
        graph
            .insert_component(
                locale_owner,
                crate::LocalizationLocale {
                    locale: "ru".into(),
                    fallback_locales: Vec::new(),
                    ..Default::default()
                },
            )
            .unwrap();
        let (russian, extras) =
            crate::extract_scene_ui_with_localization(&graph, [900., 540.], 2).unwrap();
        let mut view = russian.clone();
        view.apply_input_hints_with_extras(&graph, &extras, UiHintSource::Gestures);
        assert_eq!(content(&view, id), "Смахните для движения");
        assert_eq!(label(&view, id), "Смахните для движения");
        let mut view = russian.clone();
        view.apply_input_hints(&graph, UiHintSource::TouchButtons);
        assert_eq!(content(&view, id), "Используйте стрелки");
        // The authored snapshot still holds the base element text.
        assert_eq!(content(&russian, id), "WASD");
    }
}
