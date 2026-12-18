//! Locale change event-returning switch APIs.

use super::*;

/// Description of one successful explicit locale switch.
///
/// Returned by [`switch_scene_locale_event`] and its tag-matching wrappers so
/// hosts can publish a locale-change notification without diffing selectors.
/// It is a plain runtime value: no scene component or event log is added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalizationChange {
    /// The active selector's locale before the switch, or `None` when the
    /// scene had no active selector and the table's default locale was in
    /// effect.
    pub previous: Option<String>,
    /// The locale carried by the active selector after the switch.
    pub current: String,
    /// Resulting locale lookup chain in priority order: `current`, the
    /// selector's `fallback_locales`, the selected table's legacy fallback and
    /// default, deduplicated case-insensitively and capped at
    /// [`MAX_LOCALIZATION_LOCALE_CHAIN`]. The chain always starts with
    /// `current`.
    pub chain: Vec<String>,
}

/// Switches the scene locale like [`switch_scene_locale`] and reports what
/// changed.
///
/// `previous` is the active selector's tag before the call (`None` when no
/// selector existed), `current` is the validated `locale` written to the
/// selector and `chain` is the resulting [`scene_locale_chain`]. Selecting the
/// locale that is already active (ASCII case-insensitive) is a true no-op: the
/// scene is not touched and `Ok(None)` is returned. Creating the first
/// selector always reports a change, even when `locale` equals the table's
/// default locale, because the explicit selection is new.
///
/// # Errors
/// Same as [`switch_scene_locale`]: malformed locale tags, conflicting active
/// selectors, a multi-table scene without a selector to carry `table` and a
/// full scene graph are rejected without changing the scene.
pub fn switch_scene_locale_event(
    scene: &mut SceneGraph,
    locale: &str,
) -> Result<Option<LocalizationChange>, GameplayError> {
    if !valid_locale(locale) {
        return Err("invalid game.localization-locale.v1 descriptor".into());
    }
    // Keep the same conflicts-as-errors contract even on the no-op path.
    if scene
        .active_components::<LocalizationLocale>()
        .take(2)
        .count()
        > 1
    {
        return Err("multiple active game.localization-locale.v1 descriptors".into());
    }
    let previous = active_locale_selection(scene).map(|selection| selection.locale.clone());
    if previous
        .as_deref()
        .is_some_and(|previous| same_locale(previous, locale))
    {
        return Ok(None);
    }
    switch_scene_locale(scene, locale)?;
    Ok(Some(localization_change(scene, previous, locale)))
}

/// Builds the reported chain after the selector was already switched.
fn localization_change(
    scene: &SceneGraph,
    previous: Option<String>,
    current: &str,
) -> LocalizationChange {
    LocalizationChange {
        previous,
        current: current.to_owned(),
        chain: scene_locale_chain(scene)
            .into_iter()
            .map(str::to_owned)
            .collect(),
    }
}

/// Switches to the locale matched by a host-requested tag and reports the
/// change.
///
/// Runs [`match_scene_locale`] and then [`switch_scene_locale_event`] with the
/// normalized table spelling. A malformed, oversized or unmatched tag, and a
/// matched tag that is already selected (ASCII case-insensitive), returns
/// `Ok(None)` without touching the scene.
///
/// # Errors
/// Rejects malformed or conflicting localization metadata and a full scene
/// graph when a new selector must be added.
pub fn switch_scene_locale_for_tag_event(
    scene: &mut SceneGraph,
    requested_tag: &str,
) -> Result<Option<LocalizationChange>, GameplayError> {
    let Some(locale) = match_scene_locale(scene, requested_tag)? else {
        return Ok(None);
    };
    switch_scene_locale_event(scene, &locale)
}

/// Switches a loaded scene to the locale matched by a host-requested tag,
/// reports the change and gives a selector node created by the switch a
/// durable identity.
///
/// This is the event-returning counterpart of
/// [`switch_loaded_scene_locale_for_tag`]: the same deterministic
/// `runtime-locale-NNNNNN` identity is assigned to a newly spawned selector, so
/// [`LoadedScene::capture`] and checkpoints accept it. Unmatched or unchanged
/// tags return `Ok(None)` without changing the scene.
///
/// # Errors
/// Rejects malformed localization metadata, a full scene graph, an exhausted
/// runtime locale identity range and identity admission failures.
pub fn switch_loaded_scene_locale_for_tag_event(
    loaded: &mut LoadedScene,
    requested_tag: &str,
) -> Result<Option<LocalizationChange>, GameplayError> {
    let Some(change) = switch_scene_locale_for_tag_event(&mut loaded.graph, requested_tag)? else {
        return Ok(None);
    };
    adopt_locale_selector_identity(loaded)?;
    Ok(Some(change))
}

/// Gives the active locale selector a runtime identity when it lacks one.
pub(super) fn adopt_locale_selector_identity(
    loaded: &mut LoadedScene,
) -> Result<(), GameplayError> {
    let owner = loaded
        .graph
        .active_components::<LocalizationLocale>()
        .next()
        .map(|(owner, _)| owner)
        .ok_or("localization selector missing after switch")?;
    if loaded.identity(owner).is_none() {
        let mut index = 0_usize;
        let identity = loop {
            let candidate = voxy_scene::ObjectId(format!("runtime-locale-{index:06}"));
            if loaded.reserved_node(&candidate).is_none() {
                break candidate;
            }
            index = index
                .checked_add(1)
                .ok_or("runtime locale identity exhausted")?;
        };
        loaded
            .identify(owner, identity)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}
