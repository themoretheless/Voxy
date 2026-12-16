//! Locale resolution for UI snapshots. The authored scene stays untouched.

use super::{UiAccessibility, UiElement};
use crate::GameplayError;
use crate::localization::{
    LocalizationLocale, LocalizationTable, UiLocalizedText, format_localized_text,
    validate_localization_metadata,
};
use std::collections::HashMap;
use voxy_scene::{NodeId, SceneGraph};

pub(super) struct ResolvedUiText {
    pub(super) authored: String,
    pub(super) content: String,
}

/// Resolves localized text for every same-owner `UiElement` whose key exists in
/// the active table. Missing keys stay absent so the authored text remains visible.
pub(super) fn resolve_scene_ui_text(
    scene: &SceneGraph,
) -> Result<HashMap<NodeId, ResolvedUiText>, GameplayError> {
    validate_localization_metadata(scene)?;
    let Some((_, table)) = scene.active_components::<LocalizationTable>().next() else {
        return Ok(HashMap::new());
    };
    let requested = scene
        .active_components::<LocalizationLocale>()
        .next()
        .map(|(_, locale)| locale.locale.as_str());
    let mut resolved = HashMap::new();
    for (owner, localized) in scene.components::<UiLocalizedText>() {
        let Some(element) = scene.component::<UiElement>(owner)? else {
            return Err(
                "game.ui-localized-text.v1 requires a same-owner game.ui-element.v1".into(),
            );
        };
        let Some(authored) = element.text.as_ref() else {
            continue;
        };
        let Some(template) = table.resolve(&localized.key, requested) else {
            continue;
        };
        resolved.insert(
            owner,
            ResolvedUiText {
                authored: authored.content.clone(),
                content: format_localized_text(template, &localized.arguments),
            },
        );
    }
    Ok(resolved)
}

/// Explicit accessibility strings that duplicate the element's authored text
/// follow the localized snapshot text; unrelated authored strings stay intact.
pub(super) fn localize_accessibility(
    owner: NodeId,
    semantics: &mut UiAccessibility,
    resolved: &HashMap<NodeId, ResolvedUiText>,
) {
    let Some(localized) = resolved.get(&owner) else {
        return;
    };
    if localized.authored.is_empty() {
        return;
    }
    if semantics.label == localized.authored {
        semantics.label.clone_from(&localized.content);
    }
    if semantics.description == localized.authored {
        semantics.description.clone_from(&localized.content);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::localization::LocalizationEntry;
    use crate::ui_scene::tests::element;
    use crate::{UiAccessibility, UiRole, UiText, UiTextInput, UiTooltip, extract_scene_ui};
    use std::collections::BTreeMap;
    use voxy_scene::Transform;

    fn label(content: &str) -> UiElement {
        let mut value = element(None);
        value.text = Some(UiText {
            font: "body".into(),
            content: content.into(),
            size: 18.0,
            color: [1.0; 4],
        });
        value
    }

    fn entry(key: &str, pairs: &[(&str, &str)]) -> LocalizationEntry {
        LocalizationEntry {
            key: key.into(),
            translations: pairs
                .iter()
                .map(|(locale, text)| ((*locale).into(), (*text).into()))
                .collect(),
        }
    }

    fn table() -> LocalizationTable {
        LocalizationTable {
            default_locale: "en".into(),
            fallback_locale: Some("fr".into()),
            locales: vec![
                "en".into(),
                "fr".into(),
                "de".into(),
                "ru".into(),
                "zh-Hans".into(),
                "ar".into(),
            ],
            entries: vec![
                entry(
                    "greeting",
                    &[
                        ("en", "Hello, {name}!"),
                        ("fr", "Bonjour, {name} !"),
                        ("de", "Hallo, {name}!"),
                        ("ru", "Привет, {name}!"),
                        ("zh-Hans", "你好，{name}！"),
                        ("ar", "مرحبا، {name}!"),
                    ],
                ),
                entry("french_only", &[("fr", "Secours")]),
                entry("de_only", &[("de", "Nur Deutsch")]),
                entry("escaped", &[("en", "{{name}} {name} }}")]),
            ],
        }
    }

    fn add_table(scene: &mut voxy_scene::SceneGraph) -> NodeId {
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, table()).unwrap();
        owner
    }

    fn add_localized_label(
        scene: &mut voxy_scene::SceneGraph,
        authored: &str,
        key: &str,
        arguments: &[(&str, &str)],
    ) -> NodeId {
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, label(authored)).unwrap();
        scene
            .insert_component(
                owner,
                UiLocalizedText {
                    key: key.into(),
                    arguments: arguments
                        .iter()
                        .map(|(name, value)| ((*name).into(), (*value).into()))
                        .collect(),
                },
            )
            .unwrap();
        owner
    }

    fn text_of(snapshot: &crate::SceneUiSnapshot, owner: NodeId) -> String {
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
    }

    #[test]
    fn snapshot_localizes_ui_text_without_mutating_authored_scene() {
        let mut scene = voxy_scene::SceneGraph::new(4);
        let table_owner = add_table(&mut scene);
        let owner = add_localized_label(
            &mut scene,
            "Authored fallback",
            "greeting",
            &[("name", "Ада")],
        );
        let restored = extract_scene_ui(&scene, [800.0, 600.0], 4).unwrap();

        assert_eq!(
            restored.elements.len(),
            1,
            "table nodes are not UI elements"
        );
        assert_eq!(restored.elements[0].owner, owner);
        assert_eq!(text_of(&restored, owner), "Hello, Ада!");
        assert_eq!(
            restored.elements[0].descriptor.text.as_ref().unwrap().font,
            "body"
        );
        assert_eq!(
            restored.elements[0].descriptor.text.as_ref().unwrap().size,
            18.0
        );
        assert_eq!(restored.accessibility_tree()[0].label, "Hello, Ада!");
        assert_eq!(
            scene
                .component::<UiElement>(owner)
                .unwrap()
                .unwrap()
                .text
                .as_ref()
                .unwrap()
                .content,
            "Authored fallback"
        );
        assert!(scene.component::<UiElement>(table_owner).unwrap().is_none());

        // Locale selection changes only the extracted snapshot; switching back restores English.
        let locale_owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                locale_owner,
                LocalizationLocale {
                    locale: "fr".into(),
                },
            )
            .unwrap();
        assert_eq!(
            text_of(&extract_scene_ui(&scene, [800.0, 600.0], 4).unwrap(), owner),
            "Bonjour, Ада !"
        );
        for (locale, expected) in [
            ("de", "Hallo, Ада!"),
            ("ru", "Привет, Ада!"),
            ("zh-Hans", "你好，Ада！"),
            ("ar", "مرحبا، Ада!"),
            ("zh-hans", "你好，Ада！"),
        ] {
            scene
                .insert_component(
                    locale_owner,
                    LocalizationLocale {
                        locale: locale.into(),
                    },
                )
                .unwrap();
            assert_eq!(
                text_of(&extract_scene_ui(&scene, [800.0, 600.0], 4).unwrap(), owner),
                expected
            );
        }
    }

    #[test]
    fn inactive_table_or_locale_is_ignored_and_missing_key_keeps_authored_text() {
        let mut scene = voxy_scene::SceneGraph::new(6);
        let table_owner = add_table(&mut scene);
        let locale_owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                locale_owner,
                LocalizationLocale {
                    locale: "de".into(),
                },
            )
            .unwrap();
        let owner = add_localized_label(&mut scene, "Authored fallback", "missing.key", &[]);
        let escaped_owner = add_localized_label(
            &mut scene,
            "Authored fallback",
            "escaped",
            &[("name", "Ada")],
        );
        let initial = extract_scene_ui(&scene, [800.0, 600.0], 4).unwrap();
        assert_eq!(text_of(&initial, owner), "Authored fallback");
        assert_eq!(text_of(&initial, escaped_owner), "{name} Ada }");
        assert_eq!(initial.accessibility_tree()[0].label, "Authored fallback");

        scene.set_active(table_owner, false).unwrap();
        let without_table = extract_scene_ui(&scene, [800.0, 600.0], 4).unwrap();
        assert_eq!(text_of(&without_table, escaped_owner), "Authored fallback");
        scene.set_active(table_owner, true).unwrap();

        scene.set_active(locale_owner, false).unwrap();
        let default_locale = extract_scene_ui(&scene, [800.0, 600.0], 4).unwrap();
        assert_eq!(text_of(&default_locale, escaped_owner), "{name} Ada }");

        scene
            .insert_component(
                locale_owner,
                LocalizationLocale {
                    locale: "fr".into(),
                },
            )
            .unwrap();
        scene.set_active(locale_owner, true).unwrap();
        let french = extract_scene_ui(&scene, [800.0, 600.0], 4).unwrap();
        // "escaped" has no French entry, so the fallback chain reaches default English.
        assert_eq!(text_of(&french, escaped_owner), "{name} Ada }");

        let fallback = add_localized_label(&mut scene, "Authored fallback", "french_only", &[]);
        assert_eq!(
            text_of(
                &extract_scene_ui(&scene, [800.0, 600.0], 5).unwrap(),
                fallback
            ),
            "Secours"
        );
        scene
            .insert_component(
                locale_owner,
                LocalizationLocale {
                    locale: "de".into(),
                },
            )
            .unwrap();
        assert_eq!(
            text_of(
                &extract_scene_ui(&scene, [800.0, 600.0], 5).unwrap(),
                fallback
            ),
            "Secours"
        );
        let de = add_localized_label(&mut scene, "Authored fallback", "de_only", &[]);
        assert_eq!(
            text_of(&extract_scene_ui(&scene, [800.0, 600.0], 6).unwrap(), de),
            "Nur Deutsch"
        );
    }

    #[test]
    fn disabled_elements_are_still_localized_and_textless_elements_are_noops() {
        let mut scene = voxy_scene::SceneGraph::new(4);
        add_table(&mut scene);
        let disabled = add_localized_label(
            &mut scene,
            "Authored fallback",
            "greeting",
            &[("name", "Ada")],
        );
        scene
            .component_mut::<UiElement>(disabled)
            .unwrap()
            .unwrap()
            .enabled = false;
        let textless = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(textless, element(None)).unwrap();
        scene
            .insert_component(
                textless,
                UiLocalizedText {
                    key: "greeting".into(),
                    arguments: BTreeMap::from([("name".into(), "Ada".into())]),
                },
            )
            .unwrap();
        validate_localization_metadata(&scene).unwrap();
        let snapshot = extract_scene_ui(&scene, [800.0, 600.0], 4).unwrap();
        assert_eq!(snapshot.elements.len(), 2);
        let disabled_snapshot = snapshot
            .elements
            .iter()
            .find(|e| e.owner == disabled)
            .unwrap();
        assert!(!disabled_snapshot.enabled);
        assert_eq!(
            disabled_snapshot.descriptor.text.as_ref().unwrap().content,
            "Hello, Ada!"
        );
        let textless_snapshot = snapshot
            .elements
            .iter()
            .find(|e| e.owner == textless)
            .unwrap();
        assert!(textless_snapshot.descriptor.text.is_none());
    }

    #[test]
    fn explicit_accessibility_text_and_text_input_are_handled_conservatively() {
        let mut scene = voxy_scene::SceneGraph::new(4);
        add_table(&mut scene);
        let owner = add_localized_label(
            &mut scene,
            "Authored fallback",
            "greeting",
            &[("name", "Ada")],
        );
        scene
            .insert_component(
                owner,
                UiAccessibility {
                    role: UiRole::Button,
                    label: "Authored fallback".into(),
                    description: "Authored fallback".into(),
                    hidden: false,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                UiTooltip {
                    text: "Authored fallback".into(),
                    font: "body".into(),
                    delay: 0.5,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                UiTextInput {
                    text: "Typed value".into(),
                    max_bytes: 64,
                },
            )
            .unwrap();

        let snapshot = extract_scene_ui(&scene, [800.0, 600.0], 4).unwrap();
        let element = &snapshot.elements[0];
        assert_eq!(
            element.descriptor.text.as_ref().unwrap().content,
            "Hello, Ada!"
        );
        let semantics = element.accessibility.as_ref().unwrap();
        assert_eq!(semantics.label, "Hello, Ada!");
        assert_eq!(semantics.description, "Hello, Ada!");
        assert_eq!(snapshot.accessibility_tree()[0].label, "Hello, Ada!");
        assert_eq!(snapshot.accessibility_tree()[0].description, "Hello, Ada!");
        assert_eq!(element.text_input.as_ref().unwrap().text, "Typed value");
        assert_eq!(
            scene
                .component::<UiAccessibility>(owner)
                .unwrap()
                .unwrap()
                .label,
            "Authored fallback"
        );
        // Tooltips are not part of the element text and stay authored.
        assert_eq!(
            scene.component::<UiTooltip>(owner).unwrap().unwrap().text,
            "Authored fallback"
        );

        scene
            .insert_component(
                owner,
                UiAccessibility {
                    role: UiRole::Button,
                    label: "Custom name".into(),
                    description: "Custom description".into(),
                    hidden: false,
                },
            )
            .unwrap();
        let custom = extract_scene_ui(&scene, [800.0, 600.0], 4).unwrap();
        let semantics = custom.elements[0].accessibility.as_ref().unwrap();
        assert_eq!(semantics.label, "Custom name");
        assert_eq!(semantics.description, "Custom description");
        assert_eq!(custom.accessibility_tree()[0].label, "Custom name");
    }

    #[test]
    fn resolved_text_bytes_share_the_ui_snapshot_text_budget() {
        let mut scene = voxy_scene::SceneGraph::new(18);
        let long = "a".repeat(crate::localization::MAX_LOCALIZATION_TEXT_BYTES);
        let mut table = table();
        table.entries.push(entry("long", &[("en", long.as_str())]));
        let table_owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(table_owner, table).unwrap();
        for _ in 0..17 {
            add_localized_label(&mut scene, "x", "long", &[]);
        }
        assert_eq!(scene.active_components::<LocalizationTable>().count(), 1);
        assert!(extract_scene_ui(&scene, [800.0, 600.0], 17).is_err());
    }

    #[test]
    fn extraction_rejects_conflicting_active_localization_components() {
        let mut scene = voxy_scene::SceneGraph::new(5);
        let first = add_table(&mut scene);
        let _second = add_table(&mut scene);
        assert!(extract_scene_ui(&scene, [800.0, 600.0], 4).is_err());
        scene.set_active(first, false).unwrap();
        assert!(extract_scene_ui(&scene, [800.0, 600.0], 4).is_ok());
    }
}
