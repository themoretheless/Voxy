//! Locale resolution for UI snapshots. The authored scene stays untouched.

use super::{UiAccessibility, UiDropdown, UiElement, UiTooltip};
use crate::GameplayError;
use crate::UiInputHints;
use crate::localization::{
    LocalizationLocale, LocalizationTable, UiLocalizedDropdownOptions, UiLocalizedInputHints,
    UiLocalizedText, UiLocalizedTooltip, format_localized_text_for_locale,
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
        let Some((template, locale)) = table.resolve_in_locale(&localized.key, requested) else {
            continue;
        };
        resolved.insert(
            owner,
            ResolvedUiText {
                authored: authored.content.clone(),
                content: format_localized_text_for_locale(
                    template,
                    &localized.arguments,
                    Some(locale),
                ),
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

/// Resolved localization companions that live outside `UiElement.text`.
///
/// Tooltip text, dropdown option labels and input-hint variants are authored on
/// their own components, not on the element descriptor held by
/// [`super::SceneUiSnapshot`]. This map carries their localized values for the
/// active locale, keyed by owner. A missing key or translation keeps the
/// authored fallback, exactly like snapshot text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SceneUiLocalizedExtras {
    /// `UiLocalizedTooltip` text for every owner that declared one.
    pub tooltips: HashMap<NodeId, String>,
    /// `UiLocalizedDropdownOptions` labels for every owner that declared them.
    pub dropdown_options: HashMap<NodeId, Vec<String>>,
    /// `UiLocalizedInputHints` variants for every owner that declared them.
    pub input_hints: HashMap<NodeId, UiInputHints>,
}

/// Resolves the optional localized tooltip, dropdown-option and input-hint
/// companions for the active table and locale.
///
/// Invalid metadata is rejected like in snapshot extraction. Owners without a
/// localized companion are absent from the maps; an unresolved key keeps the
/// authored text of the matching descriptor.
///
/// # Errors
/// Rejects malformed localization metadata and conflicting active owners.
pub fn resolve_scene_ui_localized_extras(
    scene: &SceneGraph,
) -> Result<SceneUiLocalizedExtras, GameplayError> {
    validate_localization_metadata(scene)?;
    let mut extras = SceneUiLocalizedExtras::default();
    let Some((_, table)) = scene.active_components::<LocalizationTable>().next() else {
        return Ok(extras);
    };
    let requested = scene
        .active_components::<LocalizationLocale>()
        .next()
        .map(|(_, locale)| locale.locale.as_str());
    for (owner, localized) in scene.components::<UiLocalizedTooltip>() {
        let Some(tooltip) = scene.component::<UiTooltip>(owner)? else {
            return Err(
                "game.ui-localized-tooltip.v1 requires a same-owner game.ui-tooltip.v1".into(),
            );
        };
        let text = table
            .resolve_in_locale(&localized.key, requested)
            .map_or_else(
                || tooltip.text.clone(),
                |(template, locale)| {
                    format_localized_text_for_locale(template, &localized.arguments, Some(locale))
                },
            );
        extras.tooltips.insert(owner, text);
    }
    for (owner, localized) in scene.components::<UiLocalizedDropdownOptions>() {
        let Some(dropdown) = scene.component::<UiDropdown>(owner)? else {
            return Err(
                "game.ui-localized-dropdown-options.v1 requires a same-owner game.ui-dropdown.v1"
                    .into(),
            );
        };
        let options = dropdown
            .options
            .iter()
            .enumerate()
            .map(|(index, authored)| {
                localized
                    .options
                    .get(index)
                    .and_then(|option| {
                        table
                            .resolve_in_locale(&option.key, requested)
                            .map(|(template, locale)| {
                                format_localized_text_for_locale(
                                    template,
                                    &option.arguments,
                                    Some(locale),
                                )
                            })
                    })
                    .unwrap_or_else(|| authored.clone())
            })
            .collect();
        extras.dropdown_options.insert(owner, options);
    }
    for (owner, localized) in scene.components::<UiLocalizedInputHints>() {
        let Some(hints) = scene.component::<UiInputHints>(owner)? else {
            return Err(
                "game.ui-localized-input-hints.v1 requires a same-owner game.ui-input-hints.v1"
                    .into(),
            );
        };
        let resolve = |fallback: &str, localized: &UiLocalizedText| {
            table
                .resolve_in_locale(&localized.key, requested)
                .map_or_else(
                    || fallback.to_owned(),
                    |(template, locale)| {
                        format_localized_text_for_locale(
                            template,
                            &localized.arguments,
                            Some(locale),
                        )
                    },
                )
        };
        extras.input_hints.insert(
            owner,
            UiInputHints {
                gestures: resolve(&hints.gestures, &localized.gestures),
                touch_buttons: resolve(&hints.touch_buttons, &localized.touch_buttons),
            },
        );
    }
    Ok(extras)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::localization::LocalizationEntry;
    use crate::ui_scene::tests::element;
    use crate::{
        UiAccessibility, UiRole, UiText, UiTextInput, UiTooltip, extract_scene_ui,
        extract_scene_ui_with_localization,
    };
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

    #[test]
    fn plural_directive_uses_the_locale_that_supplied_the_translation() {
        let mut scene = voxy_scene::SceneGraph::new(6);
        let mut localized_table = table();
        localized_table.entries.push(entry(
            "apples",
            &[
                (
                    "en",
                    "{count:plural,one={count} apple|other={count} apples}",
                ),
                (
                    "ru",
                    "{count:plural,one={count} яблоко|few={count} яблока|many={count} яблок|other={count} яблока}",
                ),
            ],
        ));
        localized_table.entries.push(entry(
            "fallback_plural",
            &[(
                "en",
                "{count:plural,one={count} apple|other={count} apples}",
            )],
        ));
        let table_owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(table_owner, localized_table)
            .unwrap();
        let owner =
            add_localized_label(&mut scene, "Authored fallback", "apples", &[("count", "1")]);
        assert_eq!(
            text_of(&extract_scene_ui(&scene, [800.0, 600.0], 4).unwrap(), owner),
            "1 apple"
        );

        let locale_owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                locale_owner,
                LocalizationLocale {
                    locale: "ru".into(),
                },
            )
            .unwrap();
        for (count, expected) in [
            ("1", "1 яблоко"),
            ("2", "2 яблока"),
            ("5", "5 яблок"),
            ("11", "11 яблок"),
            ("21", "21 яблоко"),
            ("1.5", "1.5 яблока"),
        ] {
            scene
                .component_mut::<UiLocalizedText>(owner)
                .unwrap()
                .unwrap()
                .arguments
                .insert("count".into(), count.into());
            let snapshot = extract_scene_ui(&scene, [800.0, 600.0], 4).unwrap();
            assert_eq!(text_of(&snapshot, owner), expected, "ru count {count}");
        }

        // The French fallback has no entry for this key, so the English
        // translation is used with English rules (not the requested Russian).
        let fallback = add_localized_label(
            &mut scene,
            "Authored fallback",
            "fallback_plural",
            &[("count", "2")],
        );
        assert_eq!(
            text_of(
                &extract_scene_ui(&scene, [800.0, 600.0], 5).unwrap(),
                fallback
            ),
            "2 apples"
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one authored scene covers tooltip, dropdown-option and input-hint resolution"
    )]
    fn localized_companions_resolve_into_extras_without_changing_snapshot_geometry() {
        let mut scene = voxy_scene::SceneGraph::new(10);
        let mut localized_table = table();
        localized_table.entries.extend([
            entry(
                "tip",
                &[("en", "Tip for {name}"), ("fr", "Aide pour {name}")],
            ),
            entry(
                "choice.first",
                &[("en", "First option"), ("fr", "Première option")],
            ),
            entry("choice.second", &[("en", "Second option")]),
            entry(
                "hint.gestures",
                &[("en", "Drag to move"), ("fr", "Glisser pour bouger")],
            ),
            entry(
                "hint.buttons",
                &[("en", "Use arrows"), ("fr", "Utiliser les flèches")],
            ),
        ]);
        let table_owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(table_owner, localized_table)
            .unwrap();

        let tip_owner = add_localized_label(
            &mut scene,
            "Authored fallback",
            "greeting",
            &[("name", "Ada")],
        );
        scene
            .insert_component(
                tip_owner,
                UiAccessibility {
                    role: UiRole::Button,
                    label: "Authored fallback".into(),
                    description: String::new(),
                    hidden: false,
                },
            )
            .unwrap();
        scene
            .insert_component(
                tip_owner,
                UiTooltip {
                    text: "Authored tip".into(),
                    font: "body".into(),
                    delay: 0.5,
                },
            )
            .unwrap();
        scene
            .insert_component(
                tip_owner,
                UiLocalizedTooltip {
                    key: "tip".into(),
                    arguments: BTreeMap::from([("name".into(), "Ada".into())]),
                },
            )
            .unwrap();

        let missing_tip = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(missing_tip, element(None)).unwrap();
        scene
            .insert_component(
                missing_tip,
                UiTooltip {
                    text: "Missing-authored".into(),
                    font: "body".into(),
                    delay: 0.25,
                },
            )
            .unwrap();
        scene
            .insert_component(
                missing_tip,
                UiLocalizedTooltip {
                    key: "missing.key".into(),
                    arguments: BTreeMap::new(),
                },
            )
            .unwrap();

        let dropdown_owner =
            add_localized_label(&mut scene, "Dropdown", "greeting", &[("name", "Ada")]);
        scene
            .insert_component(
                dropdown_owner,
                UiDropdown {
                    options: vec!["one".into(), "two".into()],
                    open: true,
                },
            )
            .unwrap();
        scene
            .insert_component(
                dropdown_owner,
                UiLocalizedDropdownOptions {
                    options: vec![
                        UiLocalizedText {
                            key: "choice.first".into(),
                            arguments: BTreeMap::new(),
                        },
                        UiLocalizedText {
                            key: "missing.key".into(),
                            arguments: BTreeMap::new(),
                        },
                    ],
                },
            )
            .unwrap();

        let hint_owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(hint_owner, label("WASD")).unwrap();
        scene
            .insert_component(
                hint_owner,
                UiInputHints {
                    gestures: "Authored gestures".into(),
                    touch_buttons: "Authored buttons".into(),
                },
            )
            .unwrap();
        scene
            .insert_component(
                hint_owner,
                UiLocalizedInputHints {
                    gestures: UiLocalizedText {
                        key: "hint.gestures".into(),
                        arguments: BTreeMap::new(),
                    },
                    touch_buttons: UiLocalizedText {
                        key: "hint.buttons".into(),
                        arguments: BTreeMap::new(),
                    },
                },
            )
            .unwrap();

        let plain = extract_scene_ui(&scene, [800.0, 600.0], 8).unwrap();
        let (snapshot, extras) =
            extract_scene_ui_with_localization(&scene, [800.0, 600.0], 8).unwrap();
        assert_eq!(snapshot, plain);
        assert_eq!(
            snapshot
                .elements
                .iter()
                .find(|element| element.owner == tip_owner)
                .unwrap()
                .accessibility
                .as_ref()
                .unwrap()
                .label,
            "Hello, Ada!"
        );
        assert_eq!(
            extras.tooltips.get(&tip_owner).map(String::as_str),
            Some("Tip for Ada")
        );
        assert_eq!(
            extras.tooltips.get(&missing_tip).map(String::as_str),
            Some("Missing-authored")
        );
        assert_eq!(
            extras.dropdown_options.get(&dropdown_owner),
            Some(&vec!["First option".to_owned(), "two".to_owned()])
        );
        let hints = extras.input_hints.get(&hint_owner).unwrap();
        assert_eq!(hints.gestures, "Drag to move");
        assert_eq!(hints.touch_buttons, "Use arrows");

        let geometry = |snapshot: &crate::SceneUiSnapshot| {
            snapshot
                .elements
                .iter()
                .map(|element| (element.owner, element.rect, element.clip))
                .collect::<Vec<_>>()
        };
        let english_geometry = geometry(&snapshot);

        let locale_owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                locale_owner,
                LocalizationLocale {
                    locale: "fr".into(),
                },
            )
            .unwrap();
        let (french, french_extras) =
            extract_scene_ui_with_localization(&scene, [800.0, 600.0], 8).unwrap();
        assert_eq!(geometry(&french), english_geometry);
        assert_eq!(
            french_extras.tooltips.get(&tip_owner).map(String::as_str),
            Some("Aide pour Ada")
        );
        assert_eq!(
            french_extras.dropdown_options.get(&dropdown_owner),
            Some(&vec!["Première option".to_owned(), "two".to_owned()])
        );
        let hints = french_extras.input_hints.get(&hint_owner).unwrap();
        assert_eq!(hints.gestures, "Glisser pour bouger");
        assert_eq!(hints.touch_buttons, "Utiliser les flèches");

        // Authoring is never mutated by extraction.
        assert_eq!(
            scene
                .component::<UiTooltip>(tip_owner)
                .unwrap()
                .unwrap()
                .text,
            "Authored tip"
        );
        assert_eq!(
            scene
                .component::<UiDropdown>(dropdown_owner)
                .unwrap()
                .unwrap()
                .options,
            vec!["one".to_owned(), "two".to_owned()]
        );
        assert_eq!(
            scene
                .component::<UiInputHints>(hint_owner)
                .unwrap()
                .unwrap()
                .gestures,
            "Authored gestures"
        );

        scene.set_active(table_owner, false).unwrap();
        let (_, inactive_extras) =
            extract_scene_ui_with_localization(&scene, [800.0, 600.0], 8).unwrap();
        assert_eq!(inactive_extras, SceneUiLocalizedExtras::default());
    }

    #[test]
    fn extraction_rejects_malformed_localized_companions() {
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
                UiTooltip {
                    text: "Tip".into(),
                    font: "body".into(),
                    delay: 0.5,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                UiLocalizedTooltip {
                    key: "greeting".into(),
                    arguments: BTreeMap::new(),
                },
            )
            .unwrap();
        assert!(extract_scene_ui(&scene, [800.0, 600.0], 4).is_ok());
        scene
            .component_mut::<UiLocalizedTooltip>(owner)
            .unwrap()
            .unwrap()
            .key = String::new();
        assert!(extract_scene_ui(&scene, [800.0, 600.0], 4).is_err());
        assert!(extract_scene_ui_with_localization(&scene, [800.0, 600.0], 4).is_err());
        scene
            .component_mut::<UiLocalizedTooltip>(owner)
            .unwrap()
            .unwrap()
            .key = "greeting".into();
        assert!(extract_scene_ui(&scene, [800.0, 600.0], 4).is_ok());

        let dropdown_owner =
            add_localized_label(&mut scene, "Dropdown", "greeting", &[("name", "Ada")]);
        scene
            .insert_component(
                dropdown_owner,
                UiDropdown {
                    options: vec!["One".into(), "Two".into()],
                    open: false,
                },
            )
            .unwrap();
        scene
            .insert_component(
                dropdown_owner,
                UiLocalizedDropdownOptions {
                    options: vec![UiLocalizedText {
                        key: "greeting".into(),
                        arguments: BTreeMap::new(),
                    }],
                },
            )
            .unwrap();
        assert!(extract_scene_ui(&scene, [800.0, 600.0], 4).is_err());
        assert!(extract_scene_ui_with_localization(&scene, [800.0, 600.0], 4).is_err());
    }
}
