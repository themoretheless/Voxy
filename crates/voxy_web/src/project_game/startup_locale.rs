//! Host startup locale selection for the browser project host.
use voxy_gameplay::{LocalizationLocale, switch_loaded_scene_locale_for_tag};
use voxy_scene::LoadedScene;

/// Applies a host-requested BCP 47-like language tag to a freshly opened scene.
///
/// An authored active [`LocalizationLocale`] selection always wins and is left
/// untouched. Only scenes without an active selection consult the host tag:
/// matching is case-insensitive over declared text/asset table locales (exact
/// tag first, then shorter hyphen-delimited prefixes) using the shared
/// fallback preference chain, and a match installs the normalized declared
/// locale. A selector node created by the switch receives the deterministic
/// `runtime-locale-NNNNNN` identity required by scene capture/checkpoints.
/// Missing, empty, or unmatched tags leave the scene unchanged.
///
/// Returns the declared locale that was selected, if any.
///
/// # Errors
/// Propagates malformed localization metadata, scene-capacity and identity
/// failures from [`switch_loaded_scene_locale_for_tag`].
pub(crate) fn apply_startup_locale(
    loaded: &mut LoadedScene,
    requested_tag: Option<&str>,
) -> Result<Option<String>, String> {
    if loaded
        .graph
        .active_components::<LocalizationLocale>()
        .next()
        .is_some()
    {
        return Ok(None);
    }
    let Some(tag) = requested_tag.map(str::trim).filter(|tag| !tag.is_empty()) else {
        return Ok(None);
    };
    switch_loaded_scene_locale_for_tag(loaded, tag).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use voxy_gameplay::{LocalizationTable, switch_scene_locale_for_tag};
    use voxy_scene::{ComponentRegistry, SceneDocument};

    fn registry() -> ComponentRegistry {
        let mut registry = ComponentRegistry::default();
        registry
            .register::<LocalizationTable>("game.localization-table.v1")
            .unwrap();
        registry
            .register::<LocalizationLocale>("game.localization-locale.v1")
            .unwrap();
        registry
    }

    fn localized_scene_with_table_id(table_id: &str, selector: Option<&str>) -> LoadedScene {
        let mut objects = vec![json!({
            "id": table_id,
            "parent": null,
            "name": "LocTable",
            "active": true,
            "translation": [0.0, 0.0, 0.0],
            "rotation": [0.0, 0.0, 0.0, 1.0],
            "scale": [1.0, 1.0, 1.0],
            "components": {
                "game.localization-table.v1": {
                    "default_locale": "en",
                    "fallback_locale": "en",
                    "locales": ["en", "ru", "zh-Hans"],
                    "entries": [{
                        "key": "greeting",
                        "translations": {"en": "Hello", "ru": "Привет", "zh-Hans": "你好"}
                    }]
                }
            }
        })];
        if let Some(locale) = selector {
            objects.push(json!({
                "id": "loc-selector",
                "parent": null,
                "name": "LocSelector",
                "active": true,
                "translation": [0.0, 0.0, 0.0],
                "rotation": [0.0, 0.0, 0.0, 1.0],
                "scale": [1.0, 1.0, 1.0],
                "components": {"game.localization-locale.v1": {"locale": locale}}
            }));
        }
        let document =
            SceneDocument::from_json(&json!({"version": 1, "objects": objects}).to_string())
                .unwrap();
        document.load(&registry(), 8).unwrap()
    }

    fn localized_scene(selector: Option<&str>) -> LoadedScene {
        localized_scene_with_table_id("loc-table", selector)
    }

    fn empty_scene() -> LoadedScene {
        let document = SceneDocument::from_json(r#"{"version":1,"objects":[]}"#).unwrap();
        document.load(&registry(), 8).unwrap()
    }

    fn selected_locale(scene: &LoadedScene) -> Option<String> {
        scene
            .graph
            .active_components::<LocalizationLocale>()
            .next()
            .map(|(_, selection)| selection.locale.clone())
    }

    fn selector_owner(scene: &LoadedScene) -> voxy_scene::NodeId {
        scene
            .graph
            .active_components::<LocalizationLocale>()
            .next()
            .map(|(owner, _)| owner)
            .unwrap()
    }

    #[test]
    fn startup_locale_matches_declared_prefix_for_a_scene_without_a_selector() {
        let mut scene = localized_scene(None);
        assert_eq!(
            apply_startup_locale(&mut scene, Some("zh-Hans-CN")).unwrap(),
            Some("zh-Hans".into())
        );
        assert_eq!(selected_locale(&scene).as_deref(), Some("zh-Hans"));

        let mut scene = localized_scene(None);
        assert_eq!(
            apply_startup_locale(&mut scene, Some(" RU-ru ")).unwrap(),
            Some("ru".into())
        );
        assert_eq!(selected_locale(&scene).as_deref(), Some("ru"));
    }

    #[test]
    fn startup_locale_assigns_a_durable_identity_to_the_new_selector() {
        let mut scene = localized_scene(None);
        apply_startup_locale(&mut scene, Some("ru-RU")).unwrap();
        let owner = selector_owner(&scene);
        assert_eq!(
            scene.identity(owner).map(|id| id.0.as_str()),
            Some("runtime-locale-000000")
        );
        // `LoadedScene::capture` rejects unmapped live objects, so the
        // identity is what keeps observations and checkpoints working.
        let captured = scene.capture(&registry()).unwrap();
        assert!(
            captured
                .objects
                .iter()
                .any(|object| object.id.0 == "runtime-locale-000000")
        );

        // The deterministic id skips already-authoring identities.
        let mut collided = localized_scene_with_table_id("runtime-locale-000000", None);
        assert_eq!(
            apply_startup_locale(&mut collided, Some("ru-RU")).unwrap(),
            Some("ru".into())
        );
        assert_eq!(
            collided
                .identity(selector_owner(&collided))
                .map(|id| id.0.as_str()),
            Some("runtime-locale-000001")
        );
        collided.capture(&registry()).unwrap();
    }

    #[test]
    fn startup_locale_preserves_an_authored_active_selector() {
        let mut scene = localized_scene(Some("ru"));
        let owner = selector_owner(&scene);
        let before = scene.identity(owner).cloned();
        assert_eq!(
            apply_startup_locale(&mut scene, Some("en-US")).unwrap(),
            None
        );
        assert_eq!(selected_locale(&scene).as_deref(), Some("ru"));
        assert_eq!(
            scene
                .graph
                .active_components::<LocalizationLocale>()
                .count(),
            1
        );
        assert_eq!(scene.identity(owner).cloned(), before);
        scene.capture(&registry()).unwrap();
    }

    #[test]
    fn startup_locale_ignores_missing_empty_or_unmatched_tags() {
        for tag in [
            None,
            Some(""),
            Some("   "),
            Some("ja-JP"),
            Some("not a locale"),
        ] {
            let mut scene = localized_scene(None);
            assert_eq!(
                apply_startup_locale(&mut scene, tag).unwrap(),
                None,
                "{tag:?}"
            );
            assert_eq!(selected_locale(&scene), None, "{tag:?}");
            assert_eq!(scene.graph.nodes().count(), 1, "{tag:?}");
        }
    }

    #[test]
    fn startup_locale_is_a_noop_without_localization_tables() {
        let mut scene = empty_scene();
        assert_eq!(
            apply_startup_locale(&mut scene, Some("ru-RU")).unwrap(),
            None
        );
        assert_eq!(selected_locale(&scene), None);
        assert_eq!(scene.graph.nodes().count(), 0);
    }

    #[test]
    fn startup_locale_matches_declared_locales_only() {
        // Prefix candidates come from the requested tag; a declared `zh-Hans`
        // is not a match for the shorter request `zh`.
        let mut scene = localized_scene(None);
        assert_eq!(apply_startup_locale(&mut scene, Some("zh")).unwrap(), None);
        assert_eq!(selected_locale(&scene), None);
        // An undeclared primary language does not fall back to the table default.
        let mut scene = localized_scene(None);
        assert_eq!(apply_startup_locale(&mut scene, Some("ja")).unwrap(), None);
        assert_eq!(selected_locale(&scene), None);
        // A case-insensitive exact match selects the normalized declared spelling.
        let mut scene = localized_scene(None);
        assert_eq!(
            apply_startup_locale(&mut scene, Some("ZH-HANS")).unwrap(),
            Some("zh-Hans".into())
        );
        assert_eq!(selected_locale(&scene).as_deref(), Some("zh-Hans"));
        // The raw graph-level API remains the no-identity switch: host wrappers
        // must use the loaded-scene helper after a match that spawns a selector.
        let mut raw = localized_scene(None);
        assert_eq!(
            switch_scene_locale_for_tag(&mut raw.graph, "ru-RU").unwrap(),
            Some("ru".into())
        );
        assert!(raw.identity(selector_owner(&raw)).is_none());
        assert!(raw.capture(&registry()).is_err());
    }
}
