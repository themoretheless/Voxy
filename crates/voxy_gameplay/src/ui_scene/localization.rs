//! Locale resolution for UI snapshots. The authored scene stays untouched.

use super::{UiAccessibility, UiDropdown, UiElement, UiTooltip};
use crate::GameplayError;
use crate::UiInputHints;
use crate::localization::{
    LocalizationAssetTable, LocalizationLocale, UiLocalizedDropdownOptions, UiLocalizedFont,
    UiLocalizedImage, UiLocalizedInputHints, UiLocalizedText, UiLocalizedTooltip,
    selected_localization_table, validate_localization_metadata,
};
use std::collections::{BTreeSet, HashMap};
use voxy_scene::{NodeId, SceneGraph};

pub(super) struct ResolvedUiText {
    pub(super) authored: String,
    pub(super) content: String,
}

/// Text, image texture and font resolutions for one snapshot publication.
pub(super) struct ResolvedSceneUiLocalization {
    pub(super) text: HashMap<NodeId, ResolvedUiText>,
    pub(super) image_textures: HashMap<NodeId, String>,
    pub(super) fonts: HashMap<NodeId, String>,
}

/// Resolves localized text for every same-owner `UiElement` whose key exists in
/// the selected text table and localized textures for every same-owner
/// `UiImage` (or `UiSpriteImage`-materialized snapshot image) whose key exists
/// in the active asset table. `UiLocalizedFont` resolves a font name from the
/// same active asset table for owners whose `UiText` exists. Missing keys stay
/// absent so the authored text, font or sprite texture remains visible.
///
/// The selected text table is the one chosen by the active selector's `table`
/// (the lone active table when `table` is omitted). A selector with `pseudo`
/// set produces pseudo-localized display text only; asset texture and font
/// keys are never transformed.
pub(super) fn resolve_scene_ui_localization(
    scene: &SceneGraph,
) -> Result<ResolvedSceneUiLocalization, GameplayError> {
    validate_localization_metadata(scene)?;
    let selection = scene
        .active_components::<LocalizationLocale>()
        .next()
        .map(|(_, locale)| locale);
    let mut text = HashMap::new();
    if let Some(table) = selected_localization_table(scene)? {
        for (owner, localized) in scene.components::<UiLocalizedText>() {
            let Some(element) = scene.component::<UiElement>(owner)? else {
                return Err(
                    "game.ui-localized-text.v1 requires a same-owner game.ui-element.v1".into(),
                );
            };
            let Some(authored) = element.text.as_ref() else {
                continue;
            };
            let Some(content) =
                table.format_localized_for(&localized.key, selection, &localized.arguments)
            else {
                continue;
            };
            text.insert(
                owner,
                ResolvedUiText {
                    authored: authored.content.clone(),
                    content,
                },
            );
        }
    }
    let image_textures = resolve_scene_ui_image_textures(scene, selection);
    let fonts = resolve_scene_ui_fonts(scene, selection)?;
    Ok(ResolvedSceneUiLocalization {
        text,
        image_textures,
        fonts,
    })
}

/// Resolves localized image texture keys for every same-owner `UiImage` or
/// `UiSpriteImage` owner whose key exists in the active asset table. Missing
/// keys, translations or an inactive table stay absent so the authored or
/// sprite texture remains visible.
fn resolve_scene_ui_image_textures(
    scene: &SceneGraph,
    selection: Option<&LocalizationLocale>,
) -> HashMap<NodeId, String> {
    let Some((_, table)) = scene.active_components::<LocalizationAssetTable>().next() else {
        return HashMap::new();
    };
    let mut resolved = HashMap::new();
    for (owner, localized) in scene.components::<UiLocalizedImage>() {
        if let Some((asset_key, _)) = table.resolve_in_locale_for(&localized.key, selection) {
            resolved.insert(owner, asset_key.to_owned());
        }
    }
    resolved
}

/// Image texture overrides for the active asset table and selected locale.
/// The UI runtime consults this when it reapplies a state sprite so a
/// localized texture keeps winning over the sprite's texture for every state.
pub(crate) fn runtime_ui_image_textures(scene: &SceneGraph) -> HashMap<NodeId, String> {
    let selection = scene
        .active_components::<LocalizationLocale>()
        .next()
        .map(|(_, locale)| locale);
    resolve_scene_ui_image_textures(scene, selection)
}

/// Resolves localized font names for every same-owner `UiElement` that has
/// `UiText` and whose key exists in the active asset table. Missing keys,
/// translations or an inactive asset table stay absent, so the authored font
/// remains visible. Textless elements are validated no-ops.
fn resolve_scene_ui_fonts(
    scene: &SceneGraph,
    selection: Option<&LocalizationLocale>,
) -> Result<HashMap<NodeId, String>, GameplayError> {
    let Some((_, table)) = scene.active_components::<LocalizationAssetTable>().next() else {
        return Ok(HashMap::new());
    };
    let mut fonts = HashMap::new();
    for (owner, localized) in scene.components::<UiLocalizedFont>() {
        let Some(element) = scene.component::<UiElement>(owner)? else {
            return Err(
                "game.ui-localized-font.v1 requires a same-owner game.ui-element.v1".into(),
            );
        };
        if element.text.is_none() {
            continue;
        }
        if let Some((font, _)) = table.resolve_in_locale_for(&localized.key, selection) {
            fonts.insert(owner, font.to_owned());
        }
    }
    Ok(fonts)
}

/// Resolves every localized UI image texture key for the active asset table
/// and selected locale, regardless of whether the owner is currently visible.
///
/// Snapshot extraction only carries visible elements, while hosts with a static
/// preload map also need keys for hidden tabs, closed dropdowns and inactive
/// branches. Combining these keys with authored `UiImage.texture` values gives
/// the same preload set the snapshot would eventually request.
///
/// # Errors
/// Rejects malformed localization metadata and conflicting active owners.
pub fn resolve_all_scene_ui_localized_image_keys(
    scene: &SceneGraph,
) -> Result<BTreeSet<String>, GameplayError> {
    validate_localization_metadata(scene)?;
    let selection = scene
        .active_components::<LocalizationLocale>()
        .next()
        .map(|(_, locale)| locale);
    Ok(resolve_scene_ui_image_textures(scene, selection)
        .into_values()
        .collect())
}

/// Resolves every localized UI font name for the active asset table and
/// selected locale, regardless of whether the owner is currently visible.
///
/// Hosts load fonts from the scene's font dependency set; combining these
/// names with authored `UiText.font` values keeps a resolved font reachable
/// even when only inactive elements reference it (hidden tabs, inactive
/// branches). Font keys are part of the snapshot `UiText.font` as well, so no
/// separate host preload path is needed when this set feeds the existing font
/// loader.
///
/// # Errors
/// Rejects malformed localization metadata and conflicting active owners.
pub fn resolve_all_scene_ui_localized_font_keys(
    scene: &SceneGraph,
) -> Result<BTreeSet<String>, GameplayError> {
    validate_localization_metadata(scene)?;
    let selection = scene
        .active_components::<LocalizationLocale>()
        .next()
        .map(|(_, locale)| locale);
    Ok(resolve_scene_ui_fonts(scene, selection)?
        .into_values()
        .collect())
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
/// companions for the selected text table and locale. A selector with `pseudo`
/// set pseudo-localizes those display strings too.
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
    let Some(table) = selected_localization_table(scene)? else {
        return Ok(extras);
    };
    let selection = scene
        .active_components::<LocalizationLocale>()
        .next()
        .map(|(_, locale)| locale);
    for (owner, localized) in scene.components::<UiLocalizedTooltip>() {
        let Some(tooltip) = scene.component::<UiTooltip>(owner)? else {
            return Err(
                "game.ui-localized-tooltip.v1 requires a same-owner game.ui-tooltip.v1".into(),
            );
        };
        let text = table
            .format_localized_for(&localized.key, selection, &localized.arguments)
            .unwrap_or_else(|| tooltip.text.clone());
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
                        table.format_localized_for(&option.key, selection, &option.arguments)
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
                .format_localized_for(&localized.key, selection, &localized.arguments)
                .unwrap_or_else(|| fallback.to_owned())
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
    use crate::localization::{
        LocalizationAssetEntry, LocalizationEntry, LocalizationTable,
        format_localized_text_for_locale, pseudo_localize_text,
    };
    use crate::ui_scene::tests::element;
    use crate::ui_scene::{UiImage, UiSpriteElement, UiSpriteImage};
    use crate::{
        UiAccessibility, UiRole, UiText, UiTextInput, UiTooltip, extract_scene_ui,
        extract_scene_ui_with_localization,
    };
    use std::collections::{BTreeMap, BTreeSet};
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
            ..Default::default()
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

    fn asset_entry(key: &str, pairs: &[(&str, &str)]) -> LocalizationAssetEntry {
        LocalizationAssetEntry {
            key: key.into(),
            translations: pairs
                .iter()
                .map(|(locale, asset_key)| ((*locale).into(), (*asset_key).into()))
                .collect(),
        }
    }

    fn asset_table() -> LocalizationAssetTable {
        LocalizationAssetTable {
            default_locale: "en".into(),
            fallback_locale: Some("fr".into()),
            locales: vec!["en".into(), "fr".into(), "de".into(), "ja".into()],
            entries: vec![
                asset_entry(
                    "hero",
                    &[
                        ("en", "ui/hero-en"),
                        ("fr", "ui/hero-fr"),
                        ("de", "ui/hero-de"),
                    ],
                ),
                asset_entry("both", &[("en", "ui/both-en"), ("fr", "ui/both-fr")]),
                asset_entry("default_only", &[("en", "ui/default-only")]),
                asset_entry("fallback_only", &[("fr", "ui/fallback-only")]),
                asset_entry("ja_only", &[("ja", "ui/ja-only")]),
            ],
        }
    }

    fn add_asset_table(scene: &mut voxy_scene::SceneGraph) -> NodeId {
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, asset_table()).unwrap();
        owner
    }

    fn image_owner(scene: &mut voxy_scene::SceneGraph, texture: &str) -> NodeId {
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, element(None)).unwrap();
        scene
            .insert_component(
                owner,
                UiImage {
                    texture: texture.into(),
                    borders: [4.0; 4],
                    tint: [0.9, 0.8, 0.7, 0.6],
                    ..UiImage::default()
                },
            )
            .unwrap();
        owner
    }

    fn add_localized_image(scene: &mut voxy_scene::SceneGraph, texture: &str, key: &str) -> NodeId {
        let owner = image_owner(scene, texture);
        scene
            .insert_component(owner, UiLocalizedImage { key: key.into() })
            .unwrap();
        owner
    }

    fn texture_of(snapshot: &crate::SceneUiSnapshot, owner: NodeId) -> String {
        snapshot
            .elements
            .iter()
            .find(|element| element.owner == owner)
            .unwrap()
            .image
            .as_ref()
            .unwrap()
            .texture
            .clone()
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

    fn font_of(snapshot: &crate::SceneUiSnapshot, owner: NodeId) -> String {
        snapshot
            .elements
            .iter()
            .find(|element| element.owner == owner)
            .unwrap()
            .descriptor
            .text
            .as_ref()
            .unwrap()
            .font
            .clone()
    }

    fn font_asset_table() -> LocalizationAssetTable {
        LocalizationAssetTable {
            default_locale: "en".into(),
            fallback_locale: Some("fr".into()),
            locales: vec!["en".into(), "fr".into(), "de".into(), "ja".into()],
            entries: vec![
                asset_entry(
                    "font.hero",
                    &[
                        ("en", "fonts/hero-en.ttf"),
                        ("fr", "fonts/hero-fr.ttf"),
                        ("de", "fonts/hero-de.ttf"),
                    ],
                ),
                asset_entry(
                    "font.both",
                    &[("en", "fonts/both-en.ttf"), ("fr", "fonts/both-fr.ttf")],
                ),
                asset_entry("font.default_only", &[("en", "fonts/default-only.ttf")]),
                asset_entry("font.fallback_only", &[("fr", "fonts/fallback-only.ttf")]),
                asset_entry("font.ja_only", &[("ja", "fonts/ja-only.ttf")]),
                asset_entry(
                    "hero",
                    &[
                        ("en", "ui/hero-en"),
                        ("fr", "ui/hero-fr"),
                        ("de", "ui/hero-de"),
                    ],
                ),
            ],
        }
    }

    fn add_font_asset_table(scene: &mut voxy_scene::SceneGraph) -> NodeId {
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, font_asset_table()).unwrap();
        owner
    }

    fn localized_font_label(
        scene: &mut voxy_scene::SceneGraph,
        content: &str,
        key: &str,
    ) -> NodeId {
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, label(content)).unwrap();
        scene
            .insert_component(owner, UiLocalizedFont { key: key.into() })
            .unwrap();
        owner
    }

    fn pseudo_expected(template: &str, arguments: &[(&str, &str)], locale: &str) -> String {
        let arguments: BTreeMap<String, String> = arguments
            .iter()
            .map(|(name, value)| ((*name).into(), (*value).into()))
            .collect();
        format_localized_text_for_locale(&pseudo_localize_text(template), &arguments, Some(locale))
    }

    #[test]
    fn snapshot_formats_date_and_currency_with_pseudo_and_locale_defaults() {
        let mut scene = voxy_scene::SceneGraph::new(8);
        let table_owner = add_table(&mut scene);
        scene
            .component_mut::<LocalizationTable>(table_owner)
            .unwrap()
            .unwrap()
            .entries
            .push(entry(
                "invoice",
                &[
                    ("en", "Due {when:date}: {amount:currency}"),
                    ("de", "Fällig {when:date}: {amount:currency}"),
                ],
            ));
        let owner = add_localized_label(
            &mut scene,
            "Authored",
            "invoice",
            &[("when", "2024-02-29T07:05:06Z"), ("amount", "1234.5")],
        );
        let selector = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                selector,
                LocalizationLocale {
                    locale: "de".into(),
                    pseudo: true,
                    ..Default::default()
                },
            )
            .unwrap();

        let snapshot = extract_scene_ui(&scene, [800.0, 600.0], 8).unwrap();
        assert_eq!(text_of(&snapshot, owner), "[Ƒäļļíĝ 2024-02-29: €1,234.50]");
        // The authored scene text and descriptors stay untouched by formatting.
        assert_eq!(
            scene
                .component::<UiElement>(owner)
                .unwrap()
                .unwrap()
                .text
                .as_ref()
                .unwrap()
                .content,
            "Authored"
        );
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
                    fallback_locales: Vec::new(),
                    ..Default::default()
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
                        fallback_locales: Vec::new(),
                        ..Default::default()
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
                    fallback_locales: Vec::new(),
                    ..Default::default()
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
                    fallback_locales: Vec::new(),
                    ..Default::default()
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
                    fallback_locales: Vec::new(),
                    ..Default::default()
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
                    ..Default::default()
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
                    fallback_locales: Vec::new(),
                    ..Default::default()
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
    fn preload_font_keys_cover_hidden_localized_fonts_and_follow_active_locale() {
        let mut scene = voxy_scene::SceneGraph::new(12);
        let visible = localized_font_label(&mut scene, "Visible", "font.hero");
        let hidden = localized_font_label(&mut scene, "Hidden", "font.both");
        scene.set_active(hidden, false).unwrap();
        let textless = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(textless, element(None)).unwrap();
        scene
            .insert_component(
                textless,
                UiLocalizedFont {
                    key: "font.hero".into(),
                },
            )
            .unwrap();
        let _missing = localized_font_label(&mut scene, "Missing", "font.missing");
        assert!(
            resolve_all_scene_ui_localized_font_keys(&scene)
                .unwrap()
                .is_empty()
        );

        let table_owner = add_font_asset_table(&mut scene);
        assert_eq!(
            resolve_all_scene_ui_localized_font_keys(&scene).unwrap(),
            BTreeSet::from([
                "fonts/hero-en.ttf".to_owned(),
                "fonts/both-en.ttf".to_owned()
            ])
        );
        assert_eq!(
            font_of(
                &extract_scene_ui(&scene, [800.0, 600.0], 12).unwrap(),
                visible
            ),
            "fonts/hero-en.ttf"
        );

        crate::localization::switch_scene_locale(&mut scene, "de").unwrap();
        assert_eq!(
            resolve_all_scene_ui_localized_font_keys(&scene).unwrap(),
            BTreeSet::from([
                "fonts/hero-de.ttf".to_owned(),
                "fonts/both-fr.ttf".to_owned()
            ])
        );

        scene.set_active(table_owner, false).unwrap();
        assert!(
            resolve_all_scene_ui_localized_font_keys(&scene)
                .unwrap()
                .is_empty()
        );

        // Malformed metadata rejects as in snapshot extraction.
        scene
            .component_mut::<UiLocalizedFont>(visible)
            .unwrap()
            .unwrap()
            .key = String::new();
        assert!(resolve_all_scene_ui_localized_font_keys(&scene).is_err());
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
                    fallback_locales: Vec::new(),
                    ..Default::default()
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

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one authored scene covers asset-table fallback, locale switches and text localization coexistence"
    )]
    fn localized_image_resolves_texture_through_locale_chain_without_mutating_scene() {
        let mut scene = voxy_scene::SceneGraph::new(16);
        add_table(&mut scene);
        add_asset_table(&mut scene);

        let localized = add_localized_image(&mut scene, "ui/authored", "hero");
        scene
            .component_mut::<UiElement>(localized)
            .unwrap()
            .unwrap()
            .text = Some(UiText {
            font: "body".into(),
            content: "Authored fallback".into(),
            size: 18.0,
            color: [1.0; 4],
        });
        scene
            .insert_component(
                localized,
                UiLocalizedText {
                    key: "greeting".into(),
                    arguments: BTreeMap::from([("name".into(), "Ada".into())]),
                },
            )
            .unwrap();
        scene
            .insert_component(
                localized,
                UiAccessibility {
                    role: UiRole::Button,
                    label: "Authored fallback".into(),
                    description: "Custom description".into(),
                    hidden: false,
                },
            )
            .unwrap();

        let plain = image_owner(&mut scene, "ui/plain-authored");
        let missing = add_localized_image(&mut scene, "ui/missing-authored", "missing.key");
        let default_only = add_localized_image(&mut scene, "ui/default-authored", "default_only");
        let fallback_only =
            add_localized_image(&mut scene, "ui/fallback-authored", "fallback_only");
        let ja_only = add_localized_image(&mut scene, "ui/ja-authored", "ja_only");
        let both = add_localized_image(&mut scene, "ui/both-authored", "both");

        let english = extract_scene_ui(&scene, [800.0, 600.0], 16).unwrap();
        assert_eq!(text_of(&english, localized), "Hello, Ada!");
        let accessible = english
            .elements
            .iter()
            .find(|element| element.owner == localized)
            .unwrap()
            .accessibility
            .as_ref()
            .unwrap();
        assert_eq!(accessible.label, "Hello, Ada!");
        assert_eq!(accessible.description, "Custom description");
        assert_eq!(english.accessibility_tree().len(), 1);
        assert_eq!(english.accessibility_tree()[0].label, "Hello, Ada!");
        for (owner, expected) in [
            (localized, "ui/hero-en"),
            (plain, "ui/plain-authored"),
            (missing, "ui/missing-authored"),
            (default_only, "ui/default-only"),
            (fallback_only, "ui/fallback-only"),
            (ja_only, "ui/ja-authored"),
            (both, "ui/both-en"),
        ] {
            assert_eq!(texture_of(&english, owner), expected);
        }
        let hero = english
            .elements
            .iter()
            .find(|element| element.owner == localized)
            .unwrap()
            .image
            .as_ref()
            .unwrap();
        assert_eq!(hero.texture, "ui/hero-en");
        assert_eq!(hero.borders, [4.0; 4]);
        assert_eq!(hero.tint, [0.9, 0.8, 0.7, 0.6]);
        assert_eq!(hero.uv_min, [0.0, 0.0]);
        assert_eq!(hero.uv_max, [1.0, 1.0]);

        // Extraction never mutates authored descriptors.
        assert_eq!(
            scene
                .component::<UiImage>(localized)
                .unwrap()
                .unwrap()
                .texture,
            "ui/authored"
        );
        assert_eq!(
            scene
                .component::<UiLocalizedImage>(localized)
                .unwrap()
                .unwrap()
                .key,
            "hero"
        );
        assert_eq!(
            scene
                .component::<UiElement>(localized)
                .unwrap()
                .unwrap()
                .text
                .as_ref()
                .unwrap()
                .content,
            "Authored fallback"
        );
        assert_eq!(
            scene
                .component::<UiAccessibility>(localized)
                .unwrap()
                .unwrap()
                .label,
            "Authored fallback"
        );

        // LocalizationLocale switches image texture, text and accessible label together.
        let locale_owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                locale_owner,
                LocalizationLocale {
                    locale: "de".into(),
                    fallback_locales: Vec::new(),
                    ..Default::default()
                },
            )
            .unwrap();
        let german = extract_scene_ui(&scene, [800.0, 600.0], 16).unwrap();
        assert_eq!(text_of(&german, localized), "Hallo, Ada!");
        assert_eq!(german.accessibility_tree()[0].label, "Hallo, Ada!");
        assert_eq!(
            german
                .elements
                .iter()
                .find(|element| element.owner == localized)
                .unwrap()
                .accessibility
                .as_ref()
                .unwrap()
                .description,
            "Custom description"
        );
        for (owner, expected) in [
            (localized, "ui/hero-de"),
            (plain, "ui/plain-authored"),
            (missing, "ui/missing-authored"),
            (default_only, "ui/default-only"),
            (fallback_only, "ui/fallback-only"),
            (ja_only, "ui/ja-authored"),
            (both, "ui/both-fr"),
        ] {
            assert_eq!(texture_of(&german, owner), expected, "de");
        }

        // The shared locale switch helper updates the existing LocalizationLocale.
        crate::localization::switch_scene_locale(&mut scene, "fr").unwrap();
        let french = extract_scene_ui(&scene, [800.0, 600.0], 16).unwrap();
        assert_eq!(text_of(&french, localized), "Bonjour, Ada !");
        assert_eq!(texture_of(&french, localized), "ui/hero-fr");
        assert_eq!(texture_of(&french, both), "ui/both-fr");
        assert_eq!(texture_of(&french, default_only), "ui/default-only");
        assert_eq!(texture_of(&french, ja_only), "ui/ja-authored");

        crate::localization::switch_scene_locale(&mut scene, "ja").unwrap();
        let japanese = extract_scene_ui(&scene, [800.0, 600.0], 16).unwrap();
        assert_eq!(text_of(&japanese, localized), "Bonjour, Ada !");
        assert_eq!(texture_of(&japanese, localized), "ui/hero-fr");
        assert_eq!(texture_of(&japanese, both), "ui/both-fr");
        assert_eq!(texture_of(&japanese, ja_only), "ui/ja-only");

        crate::localization::switch_scene_locale(&mut scene, "en").unwrap();
        let back = extract_scene_ui(&scene, [800.0, 600.0], 16).unwrap();
        assert_eq!(text_of(&back, localized), "Hello, Ada!");
        assert_eq!(texture_of(&back, localized), "ui/hero-en");
        assert_eq!(texture_of(&back, both), "ui/both-en");
        assert_eq!(texture_of(&back, ja_only), "ui/ja-authored");
        assert_eq!(scene.active_components::<LocalizationLocale>().count(), 1);
    }

    #[test]
    fn localized_image_unresolved_or_inactive_table_keeps_legacy_snapshot_identical() {
        let mut scene = voxy_scene::SceneGraph::new(8);
        let owner = image_owner(&mut scene, "ui/authored");
        let plain = image_owner(&mut scene, "ui/plain");
        let legacy = extract_scene_ui(&scene, [800.0, 600.0], 8).unwrap();
        assert_eq!(legacy.elements.len(), 2);
        assert_eq!(texture_of(&legacy, owner), "ui/authored");

        // Adding an unresolved localized image leaves the owner's snapshot
        // exactly as it was before the component existed.
        let localized = add_localized_image(&mut scene, "ui/authored", "ja_only");
        let baseline = extract_scene_ui(&scene, [800.0, 600.0], 8).unwrap();
        assert_eq!(baseline.elements.len(), 3);
        assert_eq!(
            legacy
                .elements
                .iter()
                .find(|element| element.owner == owner)
                .unwrap(),
            baseline
                .elements
                .iter()
                .find(|element| element.owner == owner)
                .unwrap()
        );

        let table_owner = add_asset_table(&mut scene);
        let unresolved = extract_scene_ui(&scene, [800.0, 600.0], 8).unwrap();
        assert_eq!(unresolved, baseline);
        assert_eq!(texture_of(&unresolved, localized), "ui/authored");
        assert_eq!(texture_of(&unresolved, plain), "ui/plain");

        let locale_owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                locale_owner,
                LocalizationLocale {
                    locale: "ja".into(),
                    fallback_locales: Vec::new(),
                    ..Default::default()
                },
            )
            .unwrap();
        let selected = extract_scene_ui(&scene, [800.0, 600.0], 8).unwrap();
        assert_eq!(texture_of(&selected, localized), "ui/ja-only");
        assert_ne!(selected, baseline);

        // Inactive tables never participate in lookup.
        scene.set_active(table_owner, false).unwrap();
        assert_eq!(
            extract_scene_ui(&scene, [800.0, 600.0], 8).unwrap(),
            baseline
        );
        scene.set_active(table_owner, true).unwrap();

        // Removing the translation restores the authored texture.
        scene
            .component_mut::<LocalizationAssetTable>(table_owner)
            .unwrap()
            .unwrap()
            .entries
            .retain(|entry| entry.key != "ja_only");
        assert_eq!(
            extract_scene_ui(&scene, [800.0, 600.0], 8).unwrap(),
            baseline
        );
        assert_eq!(
            scene
                .component::<UiImage>(localized)
                .unwrap()
                .unwrap()
                .texture,
            "ui/authored"
        );
    }

    #[test]
    fn preload_keys_cover_hidden_localized_images_and_follow_active_locale() {
        let mut scene = voxy_scene::SceneGraph::new(8);
        let visible = add_localized_image(&mut scene, "ui/authored-visible", "hero");
        let hidden = add_localized_image(&mut scene, "ui/authored-hidden", "both");
        scene.set_active(hidden, false).unwrap();
        assert!(
            resolve_all_scene_ui_localized_image_keys(&scene)
                .unwrap()
                .is_empty()
        );

        let table_owner = add_asset_table(&mut scene);
        assert_eq!(
            resolve_all_scene_ui_localized_image_keys(&scene).unwrap(),
            BTreeSet::from(["ui/hero-en".to_owned(), "ui/both-en".to_owned()])
        );
        let snapshot = extract_scene_ui(&scene, [800.0, 600.0], 8).unwrap();
        assert_eq!(snapshot.elements.len(), 1);
        assert_eq!(texture_of(&snapshot, visible), "ui/hero-en");

        crate::localization::switch_scene_locale(&mut scene, "de").unwrap();
        assert_eq!(
            resolve_all_scene_ui_localized_image_keys(&scene).unwrap(),
            BTreeSet::from(["ui/hero-de".to_owned(), "ui/both-fr".to_owned()])
        );

        scene.set_active(table_owner, false).unwrap();
        assert!(
            resolve_all_scene_ui_localized_image_keys(&scene)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one scene covers font fallback, locale switches, missing keys and authored preservation"
    )]
    fn localized_font_resolves_through_locale_chain_without_mutating_scene() {
        let mut scene = voxy_scene::SceneGraph::new(24);
        add_table(&mut scene);
        add_font_asset_table(&mut scene);

        let localized = localized_font_label(&mut scene, "Authored fallback", "font.hero");
        scene
            .insert_component(
                localized,
                UiLocalizedText {
                    key: "greeting".into(),
                    arguments: BTreeMap::from([("name".into(), "Ada".into())]),
                },
            )
            .unwrap();
        scene
            .component_mut::<UiElement>(localized)
            .unwrap()
            .unwrap()
            .enabled = false;
        let plain = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(plain, label("Plain")).unwrap();
        let missing = localized_font_label(&mut scene, "Missing", "font.missing");
        let default_only = localized_font_label(&mut scene, "Default", "font.default_only");
        let fallback_only = localized_font_label(&mut scene, "Fallback", "font.fallback_only");
        let ja_only = localized_font_label(&mut scene, "Japanese", "font.ja_only");
        let both = localized_font_label(&mut scene, "Both", "font.both");
        let textless = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(textless, element(None)).unwrap();
        scene
            .insert_component(
                textless,
                UiLocalizedFont {
                    key: "font.hero".into(),
                },
            )
            .unwrap();

        let english = extract_scene_ui(&scene, [800.0, 600.0], 24).unwrap();
        assert_eq!(text_of(&english, localized), "Hello, Ada!");
        assert_eq!(font_of(&english, localized), "fonts/hero-en.ttf");
        assert!(
            !english
                .elements
                .iter()
                .find(|element| element.owner == localized)
                .unwrap()
                .enabled
        );
        assert_eq!(font_of(&english, plain), "body");
        assert_eq!(font_of(&english, missing), "body");
        assert_eq!(font_of(&english, default_only), "fonts/default-only.ttf");
        assert_eq!(font_of(&english, fallback_only), "fonts/fallback-only.ttf");
        assert_eq!(font_of(&english, ja_only), "body");
        assert_eq!(font_of(&english, both), "fonts/both-en.ttf");
        assert!(
            english
                .elements
                .iter()
                .find(|element| element.owner == textless)
                .unwrap()
                .descriptor
                .text
                .is_none()
        );

        // Extraction mutates only the snapshot copy; authored values survive.
        let authored = scene.component::<UiElement>(localized).unwrap().unwrap();
        assert_eq!(authored.text.as_ref().unwrap().font, "body");
        assert_eq!(authored.text.as_ref().unwrap().content, "Authored fallback");
        assert_eq!(
            scene
                .component::<UiLocalizedFont>(localized)
                .unwrap()
                .unwrap()
                .key,
            "font.hero"
        );

        let locale_owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                locale_owner,
                LocalizationLocale {
                    locale: "de".into(),
                    fallback_locales: Vec::new(),
                    ..Default::default()
                },
            )
            .unwrap();
        let german = extract_scene_ui(&scene, [800.0, 600.0], 24).unwrap();
        assert_eq!(text_of(&german, localized), "Hallo, Ada!");
        for (owner, expected) in [
            (localized, "fonts/hero-de.ttf"),
            (plain, "body"),
            (missing, "body"),
            (default_only, "fonts/default-only.ttf"),
            (fallback_only, "fonts/fallback-only.ttf"),
            (ja_only, "body"),
            (both, "fonts/both-fr.ttf"),
        ] {
            assert_eq!(font_of(&german, owner), expected, "de");
        }

        crate::localization::switch_scene_locale(&mut scene, "fr").unwrap();
        let french = extract_scene_ui(&scene, [800.0, 600.0], 24).unwrap();
        assert_eq!(text_of(&french, localized), "Bonjour, Ada !");
        assert_eq!(font_of(&french, localized), "fonts/hero-fr.ttf");
        assert_eq!(font_of(&french, both), "fonts/both-fr.ttf");
        assert_eq!(font_of(&french, default_only), "fonts/default-only.ttf");

        crate::localization::switch_scene_locale(&mut scene, "ja").unwrap();
        let japanese = extract_scene_ui(&scene, [800.0, 600.0], 24).unwrap();
        assert_eq!(font_of(&japanese, localized), "fonts/hero-fr.ttf");
        assert_eq!(font_of(&japanese, both), "fonts/both-fr.ttf");
        assert_eq!(font_of(&japanese, ja_only), "fonts/ja-only.ttf");

        crate::localization::switch_scene_locale(&mut scene, "en").unwrap();
        let back = extract_scene_ui(&scene, [800.0, 600.0], 24).unwrap();
        assert_eq!(font_of(&back, localized), "fonts/hero-en.ttf");
        assert_eq!(font_of(&back, both), "fonts/both-en.ttf");
        assert_eq!(back, english, "locale switch refresh is deterministic");
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one scene covers text, image, sprite and font localization precedence"
    )]
    fn localized_font_coexists_with_text_image_and_sprite_localization() {
        let mut scene = voxy_scene::SceneGraph::new(16);
        add_table(&mut scene);
        add_font_asset_table(&mut scene);
        let definition = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                definition,
                UiSpriteElement {
                    name: "panel".into(),
                    texture: "ui/atlas".into(),
                    uv_min: [0.0, 0.0],
                    uv_max: [0.5, 0.5],
                    borders: [4.0; 4],
                    source_size: None,
                    pixels_per_unit: None,
                },
            )
            .unwrap();
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(owner, label("Authored fallback"))
            .unwrap();
        scene
            .insert_component(
                owner,
                UiImage {
                    texture: "ui/authored".into(),
                    tint: [0.2, 0.4, 0.6, 0.8],
                    ..UiImage::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                UiSpriteImage {
                    sprite: "panel".into(),
                },
            )
            .unwrap();
        scene
            .insert_component(owner, UiLocalizedImage { key: "hero".into() })
            .unwrap();
        scene
            .insert_component(
                owner,
                UiLocalizedFont {
                    key: "font.hero".into(),
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                UiLocalizedText {
                    key: "greeting".into(),
                    arguments: BTreeMap::from([("name".into(), "Ada".into())]),
                },
            )
            .unwrap();

        let english = extract_scene_ui(&scene, [800.0, 600.0], 16).unwrap();
        let element = english
            .elements
            .iter()
            .find(|element| element.owner == owner)
            .unwrap();
        let text = element.descriptor.text.as_ref().unwrap();
        assert_eq!(text.content, "Hello, Ada!");
        assert_eq!(text.font, "fonts/hero-en.ttf");
        let image = element.image.as_ref().unwrap();
        assert_eq!(image.texture, "ui/hero-en");
        assert_eq!(image.uv_min, [0.0, 0.0]);
        assert_eq!(image.uv_max, [0.5, 0.5]);
        assert_eq!(image.borders, [4.0; 4]);
        assert_eq!(image.tint, [0.2, 0.4, 0.6, 0.8]);

        crate::localization::switch_scene_locale(&mut scene, "de").unwrap();
        let german = extract_scene_ui(&scene, [800.0, 600.0], 16).unwrap();
        let element = german
            .elements
            .iter()
            .find(|element| element.owner == owner)
            .unwrap();
        assert_eq!(
            element.descriptor.text.as_ref().unwrap().content,
            "Hallo, Ada!"
        );
        assert_eq!(
            element.descriptor.text.as_ref().unwrap().font,
            "fonts/hero-de.ttf"
        );
        assert_eq!(element.image.as_ref().unwrap().texture, "ui/hero-de");
        assert_eq!(element.image.as_ref().unwrap().uv_max, [0.5, 0.5]);

        // A missing font key leaves the authored font while text and image localize.
        scene
            .component_mut::<UiLocalizedFont>(owner)
            .unwrap()
            .unwrap()
            .key = "font.missing".into();
        let missing = extract_scene_ui(&scene, [800.0, 600.0], 16).unwrap();
        let element = missing
            .elements
            .iter()
            .find(|element| element.owner == owner)
            .unwrap();
        assert_eq!(
            element.descriptor.text.as_ref().unwrap().content,
            "Hallo, Ada!"
        );
        assert_eq!(element.descriptor.text.as_ref().unwrap().font, "body");
        assert_eq!(element.image.as_ref().unwrap().texture, "ui/hero-de");

        // A missing image key keeps the sprite texture without affecting font/text.
        scene
            .component_mut::<UiLocalizedFont>(owner)
            .unwrap()
            .unwrap()
            .key = "font.hero".into();
        scene
            .component_mut::<UiLocalizedImage>(owner)
            .unwrap()
            .unwrap()
            .key = "missing".into();
        let missing_image = extract_scene_ui(&scene, [800.0, 600.0], 16).unwrap();
        let element = missing_image
            .elements
            .iter()
            .find(|element| element.owner == owner)
            .unwrap();
        assert_eq!(element.image.as_ref().unwrap().texture, "ui/atlas");
        assert_eq!(
            element.descriptor.text.as_ref().unwrap().font,
            "fonts/hero-de.ttf"
        );
        assert_eq!(
            element.descriptor.text.as_ref().unwrap().content,
            "Hallo, Ada!"
        );

        // Authored descriptors are untouched: font, content, texture and sprite.
        let authored = scene.component::<UiElement>(owner).unwrap().unwrap();
        assert_eq!(authored.text.as_ref().unwrap().font, "body");
        assert_eq!(authored.text.as_ref().unwrap().content, "Authored fallback");
        assert_eq!(
            scene.component::<UiImage>(owner).unwrap().unwrap().texture,
            "ui/authored"
        );
        assert_eq!(
            scene
                .component::<UiSpriteImage>(owner)
                .unwrap()
                .unwrap()
                .sprite,
            "panel"
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one scene covers selector fallback_locales in text, image, font, extras and preload resolution"
    )]
    fn selector_fallback_locales_extend_text_image_font_and_companion_resolution() {
        let mut scene = voxy_scene::SceneGraph::new(24);
        let mut text_table = table();
        text_table.entries.extend([
            entry("ru_only", &[("ru", "Только русский")]),
            entry("ru_or_fr", &[("ru", "Русский"), ("fr", "Français")]),
            entry("tip.fallback", &[("ru", "Подсказка для {name}")]),
        ]);
        let table_owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(table_owner, text_table).unwrap();

        let mut assets = font_asset_table();
        assets.locales.push("ru".into());
        for item in &mut assets.entries {
            match item.key.as_str() {
                "hero" => {
                    item.translations.insert("ru".into(), "ui/hero-ru".into());
                }
                "font.both" => {
                    item.translations
                        .insert("ru".into(), "fonts/both-ru.ttf".into());
                }
                _ => {}
            }
        }
        assets.entries.push(asset_entry(
            "both",
            &[
                ("en", "ui/both-en"),
                ("fr", "ui/both-fr"),
                ("ru", "ui/both-ru"),
            ],
        ));
        let asset_owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(asset_owner, assets).unwrap();

        let ru_only = add_localized_label(&mut scene, "Authored ru", "ru_only", &[]);
        let ru_or_fr = add_localized_label(&mut scene, "Authored choice", "ru_or_fr", &[]);
        let legacy_only = add_localized_label(&mut scene, "Authored legacy", "french_only", &[]);
        let image_both = add_localized_image(&mut scene, "ui/authored-both", "both");
        let image_hero = add_localized_image(&mut scene, "ui/authored-hero", "hero");
        let font_both = localized_font_label(&mut scene, "Authored font", "font.both");
        let font_hero = localized_font_label(&mut scene, "Authored font", "font.hero");
        let tip_owner = add_localized_label(&mut scene, "Authored tip", "ru_only", &[]);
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
                    key: "tip.fallback".into(),
                    arguments: BTreeMap::from([("name".into(), "Ada".into())]),
                },
            )
            .unwrap();

        let locale_owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                locale_owner,
                LocalizationLocale {
                    locale: "de".into(),
                    fallback_locales: vec!["ru".into()],
                    ..Default::default()
                },
            )
            .unwrap();

        let snapshot = extract_scene_ui(&scene, [800.0, 600.0], 24).unwrap();
        assert_eq!(text_of(&snapshot, ru_only), "Только русский");
        assert_eq!(text_of(&snapshot, ru_or_fr), "Русский");
        assert_eq!(text_of(&snapshot, legacy_only), "Secours");
        assert_eq!(texture_of(&snapshot, image_both), "ui/both-ru");
        assert_eq!(texture_of(&snapshot, image_hero), "ui/hero-de");
        assert_eq!(font_of(&snapshot, font_both), "fonts/both-ru.ttf");
        assert_eq!(font_of(&snapshot, font_hero), "fonts/hero-de.ttf");
        let (_, extras) = extract_scene_ui_with_localization(&scene, [800.0, 600.0], 24).unwrap();
        assert_eq!(
            extras.tooltips.get(&tip_owner).map(String::as_str),
            Some("Подсказка для Ada")
        );
        assert!(
            resolve_all_scene_ui_localized_image_keys(&scene)
                .unwrap()
                .is_superset(&BTreeSet::from([
                    "ui/both-ru".to_owned(),
                    "ui/hero-de".to_owned()
                ]))
        );
        assert!(
            resolve_all_scene_ui_localized_font_keys(&scene)
                .unwrap()
                .is_superset(&BTreeSet::from([
                    "fonts/both-ru.ttf".to_owned(),
                    "fonts/hero-de.ttf".to_owned()
                ]))
        );

        // Fallback order beats the legacy table fallback: French comes first.
        scene
            .component_mut::<LocalizationLocale>(locale_owner)
            .unwrap()
            .unwrap()
            .fallback_locales = vec!["fr".into(), "ru".into()];
        let french_first = extract_scene_ui(&scene, [800.0, 600.0], 24).unwrap();
        assert_eq!(text_of(&french_first, ru_or_fr), "Français");
        assert_eq!(text_of(&french_first, ru_only), "Только русский");
        assert_eq!(texture_of(&french_first, image_both), "ui/both-fr");
        assert_eq!(font_of(&french_first, font_both), "fonts/both-fr.ttf");

        // Without selector fallbacks the legacy chain is unchanged.
        scene
            .component_mut::<LocalizationLocale>(locale_owner)
            .unwrap()
            .unwrap()
            .fallback_locales
            .clear();
        let legacy = extract_scene_ui(&scene, [800.0, 600.0], 24).unwrap();
        assert_eq!(text_of(&legacy, ru_only), "Authored ru");
        assert_eq!(text_of(&legacy, ru_or_fr), "Français");
        assert_eq!(texture_of(&legacy, image_both), "ui/both-fr");
        assert_eq!(
            scene
                .component::<UiElement>(ru_only)
                .unwrap()
                .unwrap()
                .text
                .as_ref()
                .unwrap()
                .content,
            "Authored ru"
        );
    }

    #[test]
    fn localized_font_requires_same_owner_element_and_textless_is_a_valid_noop() {
        let mut scene = voxy_scene::SceneGraph::new(8);
        add_font_asset_table(&mut scene);
        let bare = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                bare,
                UiLocalizedFont {
                    key: "font.hero".into(),
                },
            )
            .unwrap();
        let error = extract_scene_ui(&scene, [800.0, 600.0], 8)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("game.ui-localized-font.v1 requires a same-owner game.ui-element.v1"),
            "{error}"
        );
        scene.insert_component(bare, element(None)).unwrap();
        let snapshot = extract_scene_ui(&scene, [800.0, 600.0], 8).unwrap();
        assert!(snapshot.elements[0].descriptor.text.is_none());
        assert!(validate_localization_metadata(&scene).is_ok());

        // An invalid key still rejects; an inactive owner still requires UiElement.
        scene
            .component_mut::<UiLocalizedFont>(bare)
            .unwrap()
            .unwrap()
            .key = String::new();
        assert!(extract_scene_ui(&scene, [800.0, 600.0], 8).is_err());
        scene
            .component_mut::<UiLocalizedFont>(bare)
            .unwrap()
            .unwrap()
            .key = "font.hero".into();
        scene.set_active(bare, false).unwrap();
        let inactive = extract_scene_ui(&scene, [800.0, 600.0], 8).unwrap();
        assert!(inactive.elements.is_empty());
        scene.remove_component::<UiElement>(bare).unwrap().unwrap();
        assert!(validate_localization_metadata(&scene).is_err());
    }

    #[test]
    fn text_input_placeholder_stays_authored_and_runtime_text_resets_locally() {
        let mut scene = voxy_scene::SceneGraph::new(2);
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
                UiTextInput {
                    text: "Typed".into(),
                    max_bytes: 64,
                    placeholder: Some("greeting".into()),
                    read_only: false,
                    placeholder_color: [0.5, 0.5, 0.5, 1.0],
                    content_type: crate::UiTextInputContentType::Standard,
                    character_limit: None,
                    line_type: crate::UiTextInputLineType::SingleLine,
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [800.0, 600.0], 8).unwrap();
        let element = &snapshot.elements[0];
        assert_eq!(
            element.descriptor.text.as_ref().unwrap().content,
            "Hello, Ada!"
        );
        let input = element.text_input.as_ref().unwrap();
        assert_eq!(input.text, "Typed");
        assert_eq!(input.placeholder.as_deref(), Some("greeting"));

        let mut ui = crate::SceneUiRuntime::new(8);
        ui.refresh(&scene, [800.0, 600.0]).unwrap();
        assert_eq!(ui.text_value(owner), Some("Typed"));
        assert_eq!(ui.text_input_display(owner).as_deref(), Some("Typed"));
        ui.focus_text(Some(owner));
        ui.select_all_text();
        ui.backspace_text().unwrap();
        ui.focus_text(None);
        // Placeholder is display-only authored text and is never localized.
        assert_eq!(ui.text_input_display(owner).as_deref(), Some("greeting"));
        assert!(ui.text_input_placeholder_active(owner));
        let display = ui.snapshot_with_text().unwrap();
        assert_eq!(
            display.elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "greeting"
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one scene covers pseudo UI text, accessibility, extras, locale switching and asset-key exclusions"
    )]
    fn pseudo_localization_transforms_display_text_accessibility_and_extras_only() {
        let mut scene = voxy_scene::SceneGraph::new(24);
        let mut pseudo_table = table();
        pseudo_table.entries.extend([
            entry(
                "tip",
                &[("en", "Tip for {name}"), ("fr", "Aide pour {name}")],
            ),
            entry(
                "choice.first",
                &[("en", "First option"), ("fr", "Première option")],
            ),
            entry(
                "hint.gestures",
                &[("en", "Drag to move"), ("fr", "Glisser pour bouger")],
            ),
            entry(
                "hint.buttons",
                &[("en", "Use arrows"), ("fr", "Utiliser les flèches")],
            ),
            entry("default_only", &[("en", "Default only")]),
        ]);
        let table_owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(table_owner, pseudo_table).unwrap();
        add_font_asset_table(&mut scene);
        let image = add_localized_image(&mut scene, "ui/authored-hero", "hero");
        let font = localized_font_label(&mut scene, "Font label", "font.hero");
        let owner = add_localized_label(
            &mut scene,
            "Authored fallback",
            "greeting",
            &[("name", "Ада")],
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
                    text: "Authored tip".into(),
                    font: "body".into(),
                    delay: 0.5,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                UiLocalizedTooltip {
                    key: "tip".into(),
                    arguments: BTreeMap::from([("name".into(), "Ada".into())]),
                },
            )
            .unwrap();
        let default_owner =
            add_localized_label(&mut scene, "Authored default", "default_only", &[]);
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
        let locale_owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                locale_owner,
                LocalizationLocale {
                    locale: "en".into(),
                    pseudo: true,
                    ..Default::default()
                },
            )
            .unwrap();

        let (snapshot, extras) =
            extract_scene_ui_with_localization(&scene, [800.0, 600.0], 24).unwrap();
        let greeting = pseudo_expected("Hello, {name}!", &[("name", "Ада")], "en");
        assert_eq!(text_of(&snapshot, owner), greeting);
        let element = snapshot
            .elements
            .iter()
            .find(|element| element.owner == owner)
            .unwrap();
        let accessibility = element.accessibility.as_ref().unwrap();
        assert_eq!(accessibility.label, greeting);
        assert_eq!(accessibility.description, greeting);
        assert!(
            snapshot
                .accessibility_tree()
                .iter()
                .any(|node| node.label == greeting)
        );
        assert_eq!(
            extras.tooltips.get(&owner).map(String::as_str),
            Some(pseudo_expected("Tip for {name}", &[("name", "Ada")], "en").as_str())
        );
        assert_eq!(
            text_of(&snapshot, default_owner),
            pseudo_expected("Default only", &[], "en")
        );
        assert_eq!(
            extras.dropdown_options.get(&dropdown_owner),
            Some(&vec![
                pseudo_expected("First option", &[], "en"),
                "two".to_owned()
            ])
        );
        let hints = extras.input_hints.get(&hint_owner).unwrap();
        assert_eq!(hints.gestures, pseudo_expected("Drag to move", &[], "en"));
        assert_eq!(
            hints.touch_buttons,
            pseudo_expected("Use arrows", &[], "en")
        );
        // Asset keys are never pseudo-localized.
        assert_eq!(texture_of(&snapshot, image), "ui/hero-en");
        assert_eq!(font_of(&snapshot, font), "fonts/hero-en.ttf");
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

        // With the flag off the same scene resolves exactly like legacy.
        scene
            .component_mut::<LocalizationLocale>(locale_owner)
            .unwrap()
            .unwrap()
            .pseudo = false;
        let (plain, plain_extras) =
            extract_scene_ui_with_localization(&scene, [800.0, 600.0], 24).unwrap();
        assert_eq!(text_of(&plain, owner), "Hello, Ада!");
        assert_eq!(
            plain_extras.tooltips.get(&owner).map(String::as_str),
            Some("Tip for Ada")
        );
        assert_eq!(
            plain_extras.dropdown_options.get(&dropdown_owner),
            Some(&vec!["First option".to_owned(), "two".to_owned()])
        );
        let hints = plain_extras.input_hints.get(&hint_owner).unwrap();
        assert_eq!(hints.gestures, "Drag to move");
        assert_eq!(hints.touch_buttons, "Use arrows");
        assert_eq!(text_of(&plain, default_owner), "Default only");
        assert_eq!(
            plain
                .elements
                .iter()
                .find(|element| element.owner == owner)
                .unwrap()
                .accessibility
                .as_ref()
                .unwrap()
                .label,
            "Hello, Ада!"
        );

        // Locale switching preserves pseudo; display strings follow the new
        // locale while asset keys follow it without pseudo transformation.
        scene
            .component_mut::<LocalizationLocale>(locale_owner)
            .unwrap()
            .unwrap()
            .pseudo = true;
        crate::localization::switch_scene_locale(&mut scene, "fr").unwrap();
        let selector = scene
            .active_components::<LocalizationLocale>()
            .next()
            .unwrap()
            .1;
        assert!(selector.pseudo);
        assert_eq!(selector.table, None);
        let (french, french_extras) =
            extract_scene_ui_with_localization(&scene, [800.0, 600.0], 24).unwrap();
        assert_eq!(
            text_of(&french, owner),
            pseudo_expected("Bonjour, {name} !", &[("name", "Ада")], "fr")
        );
        assert_eq!(
            french_extras.tooltips.get(&owner).map(String::as_str),
            Some(pseudo_expected("Aide pour {name}", &[("name", "Ada")], "fr").as_str())
        );
        assert_eq!(texture_of(&french, image), "ui/hero-fr");
        assert_eq!(font_of(&french, font), "fonts/hero-fr.ttf");

        // A missing requested locale falls through to the supplied fallback or
        // default translation, and the matched text is still pseudo-localized.
        scene
            .component_mut::<LocalizationLocale>(locale_owner)
            .unwrap()
            .unwrap()
            .locale = "ja".into();
        let (missing, _) = extract_scene_ui_with_localization(&scene, [800.0, 600.0], 24).unwrap();
        assert_eq!(
            text_of(&missing, owner),
            pseudo_expected("Bonjour, {name} !", &[("name", "Ада")], "fr")
        );
        assert_eq!(
            text_of(&missing, default_owner),
            pseudo_expected("Default only", &[], "en")
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one scene covers named table text/extras, asset coexistence and selection validation"
    )]
    fn named_text_tables_drive_snapshot_text_and_extras_by_selector_table() {
        let mut hud = table();
        hud.name = Some("hud".into());
        hud.entries = vec![
            entry("greeting", &[("en", "HUD, {name}!")]),
            entry("tip", &[("en", "HUD tip for {name}")]),
        ];
        let mut dialog = table();
        dialog.name = Some("dialog".into());
        dialog.entries = vec![
            entry("greeting", &[("en", "Dialog, {name}!")]),
            entry("tip", &[("en", "Dialog tip for {name}")]),
        ];
        let mut scene = voxy_scene::SceneGraph::new(16);
        let _hud_owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(_hud_owner, hud).unwrap();
        let dialog_owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(dialog_owner, dialog).unwrap();
        add_font_asset_table(&mut scene);
        let image = add_localized_image(&mut scene, "ui/authored-hero", "hero");
        let font = localized_font_label(&mut scene, "Font", "font.hero");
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
                    text: "Authored tip".into(),
                    font: "body".into(),
                    delay: 0.5,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                UiLocalizedTooltip {
                    key: "tip".into(),
                    arguments: BTreeMap::from([("name".into(), "Ada".into())]),
                },
            )
            .unwrap();
        let selector_owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                selector_owner,
                LocalizationLocale {
                    locale: "en".into(),
                    table: Some("hud".into()),
                    ..Default::default()
                },
            )
            .unwrap();

        let (snapshot, extras) =
            extract_scene_ui_with_localization(&scene, [800.0, 600.0], 16).unwrap();
        assert_eq!(text_of(&snapshot, owner), "HUD, Ada!");
        assert_eq!(
            extras.tooltips.get(&owner).map(String::as_str),
            Some("HUD tip for Ada")
        );
        assert_eq!(texture_of(&snapshot, image), "ui/hero-en");
        assert_eq!(font_of(&snapshot, font), "fonts/hero-en.ttf");

        // Selecting the other named table changes text and extras; the shared
        // asset table is unaffected by the text table selector.
        scene
            .component_mut::<LocalizationLocale>(selector_owner)
            .unwrap()
            .unwrap()
            .table = Some("dialog".into());
        let (snapshot, extras) =
            extract_scene_ui_with_localization(&scene, [800.0, 600.0], 16).unwrap();
        assert_eq!(text_of(&snapshot, owner), "Dialog, Ada!");
        assert_eq!(
            extras.tooltips.get(&owner).map(String::as_str),
            Some("Dialog tip for Ada")
        );
        assert_eq!(texture_of(&snapshot, image), "ui/hero-en");
        assert_eq!(font_of(&snapshot, font), "fonts/hero-en.ttf");

        // switch_scene_locale preserves the selector's table field.
        crate::localization::switch_scene_locale(&mut scene, "fr").unwrap();
        let selector = scene
            .active_components::<LocalizationLocale>()
            .next()
            .unwrap()
            .1;
        assert_eq!(selector.locale, "fr");
        assert_eq!(selector.table.as_deref(), Some("dialog"));
        let (snapshot, _) = extract_scene_ui_with_localization(&scene, [800.0, 600.0], 16).unwrap();
        assert_eq!(text_of(&snapshot, owner), "Dialog, Ada!");

        // Invalid selection, duplicate active names and an ambiguous omitted
        // table all reject through the shared localization validation.
        scene
            .component_mut::<LocalizationLocale>(selector_owner)
            .unwrap()
            .unwrap()
            .table = Some("missing".into());
        assert!(extract_scene_ui(&scene, [800.0, 600.0], 16).is_err());
        scene
            .component_mut::<LocalizationLocale>(selector_owner)
            .unwrap()
            .unwrap()
            .table = Some("dialog".into());
        scene
            .component_mut::<LocalizationTable>(dialog_owner)
            .unwrap()
            .unwrap()
            .name = Some("hud".into());
        assert!(extract_scene_ui(&scene, [800.0, 600.0], 16).is_err());
        scene
            .component_mut::<LocalizationTable>(dialog_owner)
            .unwrap()
            .unwrap()
            .name = Some("dialog".into());
        scene
            .component_mut::<LocalizationLocale>(selector_owner)
            .unwrap()
            .unwrap()
            .table = None;
        assert!(extract_scene_ui(&scene, [800.0, 600.0], 16).is_err());

        // A lone remaining active table returns to legacy default selection.
        scene.set_active(dialog_owner, false).unwrap();
        let (snapshot, _) = extract_scene_ui_with_localization(&scene, [800.0, 600.0], 16).unwrap();
        assert_eq!(text_of(&snapshot, owner), "HUD, Ada!");
    }
}
