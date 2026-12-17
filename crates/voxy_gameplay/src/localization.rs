//! Data-only localization tables, locale selection and localized UI text.
//!
//! A table is authored scene data. Extraction resolves a copy of the text for
//! display; the scene's authored [`crate::UiElement`] text remains the visible
//! fallback when a key is missing or no table is active. Templates support the
//! legacy `{name}` substitution plus the bounded `plural`, `select` and
//! `number` directives documented on [`format_localized_text_for_locale`].

use crate::GameplayError;
use crate::UiInputHints;
use crate::ui_scene::{UiDropdown, UiElement, UiTooltip};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use voxy_scene::{NodeId, SceneGraph};

mod format;
pub use format::PluralCategory;
pub use format::{format_localized_text, format_localized_text_for_locale};

/// Maximum number of nested plural/select expansions.
pub const MAX_LOCALIZATION_FORMAT_DEPTH: usize = format::MAX_LOCALIZATION_FORMAT_DEPTH;
/// Hard cap for one formatted string, aligned with the scene UI text budget.
pub const MAX_LOCALIZATION_FORMATTED_BYTES: usize = format::MAX_LOCALIZATION_FORMATTED_BYTES;

/// Returns the CLDR cardinal plural category for a finite numeric value.
#[must_use]
pub fn cardinal_plural_category(locale: &str, value: f64) -> PluralCategory {
    format::cardinal_plural_category(locale, value)
}

pub const LOCALIZATION_TABLE_SCHEMA: &str = "game.localization-table.v1";
pub const LOCALIZATION_LOCALE_SCHEMA: &str = "game.localization-locale.v1";
pub const UI_LOCALIZED_TEXT_SCHEMA: &str = "game.ui-localized-text.v1";
pub const UI_LOCALIZED_TOOLTIP_SCHEMA: &str = "game.ui-localized-tooltip.v1";
pub const UI_LOCALIZED_DROPDOWN_OPTIONS_SCHEMA: &str = "game.ui-localized-dropdown-options.v1";
pub const UI_LOCALIZED_INPUT_HINTS_SCHEMA: &str = "game.ui-localized-input-hints.v1";

pub const MAX_LOCALIZATION_ENTRIES: usize = 4096;
pub const MAX_LOCALIZATION_LOCALES: usize = 64;
pub const MAX_LOCALIZATION_KEY_BYTES: usize = 128;
pub const MAX_LOCALIZATION_LOCALE_BYTES: usize = 35;
pub const MAX_LOCALIZATION_TEXT_BYTES: usize = 4096;
pub const MAX_LOCALIZATION_ARGUMENTS: usize = 16;
pub const MAX_LOCALIZATION_ARGUMENT_KEY_BYTES: usize = 128;
pub const MAX_LOCALIZATION_ARGUMENT_VALUE_BYTES: usize = 1024;
pub const MAX_LOCALIZATION_TRANSLATIONS: usize = 16_384;
pub const MAX_LOCALIZATION_TABLE_TEXT_BYTES: usize = 1_048_576;
pub const MAX_LOCALIZATION_DROPDOWN_OPTIONS: usize = 64;

/// Stable keys mapped to translations. Locales are ASCII BCP 47-shaped tags
/// (for example `en`, `pt-BR`, `zh-Hans-CN`) and are compared case-insensitively.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalizationTable {
    pub default_locale: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback_locale: Option<String>,
    pub locales: Vec<String>,
    pub entries: Vec<LocalizationEntry>,
}

/// One stable localization key. A locale may be omitted; resolution then
/// continues along the fallback chain instead of treating that locale as empty.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalizationEntry {
    pub key: String,
    pub translations: BTreeMap<String, String>,
}

/// Active locale selection owned by the scene. The most recently authored
/// active component wins only after duplicate active selections are rejected.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalizationLocale {
    pub locale: String,
}

/// Selects the localization key for the same-owner [`UiElement`].
///
/// The element is required. An element without `text` is a validated no-op.
/// Missing keys, arguments and placeholders are deliberately non-fatal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiLocalizedText {
    pub key: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub arguments: BTreeMap<String, String>,
}

/// Localized replacement for a same-owner [`UiTooltip`]'s `text`.
///
/// Missing keys keep the authored tooltip text. The companion is resolved by
/// `resolve_scene_ui_localized_extras` / `extract_scene_ui_with_localization`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiLocalizedTooltip {
    pub key: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub arguments: BTreeMap<String, String>,
}

/// Localized labels for a same-owner [`UiDropdown`]'s `options`, index by index.
///
/// The list must have exactly the authored option count (1..=64). Missing keys
/// keep that option's authored label.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiLocalizedDropdownOptions {
    pub options: Vec<UiLocalizedText>,
}

/// Localized replacements for both same-owner [`UiInputHints`] variants.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiLocalizedInputHints {
    pub gestures: UiLocalizedText,
    pub touch_buttons: UiLocalizedText,
}

fn valid_locale(locale: &str) -> bool {
    if locale.is_empty() || locale.len() > MAX_LOCALIZATION_LOCALE_BYTES || !locale.is_ascii() {
        return false;
    }
    let mut parts = locale.split('-');
    let Some(language) = parts.next() else {
        return false;
    };
    let rest: Vec<&str> = parts.collect();
    if !(2..=8).contains(&language.len())
        || !language.bytes().all(|byte| byte.is_ascii_alphabetic())
        || rest.iter().any(|part| part.is_empty())
    {
        return false;
    }
    let alpha = |part: &str, len: std::ops::RangeInclusive<usize>| {
        len.contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_alphabetic())
    };
    let alnum = |part: &str, len: std::ops::RangeInclusive<usize>| {
        len.contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_alphanumeric())
    };
    let is_variant = |part: &str| {
        alnum(part, 5..=8)
            || (part.len() == 4
                && part.as_bytes().first().is_some_and(u8::is_ascii_digit)
                && part.bytes().all(|byte| byte.is_ascii_alphanumeric()))
    };
    let mut at = 0;
    // extlang: up to three three-letter language subtags after a 2-3 letter language.
    if language.len() <= 3 {
        let mut count = 0;
        while at < rest.len() && count < 3 && alpha(rest[at], 3..=3) {
            at += 1;
            count += 1;
        }
    }
    if at < rest.len() && alpha(rest[at], 4..=4) {
        at += 1;
    }
    if at < rest.len()
        && (alpha(rest[at], 2..=2)
            || (rest[at].len() == 3 && rest[at].bytes().all(|byte| byte.is_ascii_digit())))
    {
        at += 1;
    }
    while at < rest.len() && is_variant(rest[at]) {
        at += 1;
    }
    let mut singletons = Vec::new();
    while at < rest.len()
        && rest[at].len() == 1
        && !rest[at].eq_ignore_ascii_case("x")
        && rest[at].bytes().all(|byte| byte.is_ascii_alphanumeric())
    {
        let singleton = rest[at].to_ascii_lowercase();
        if singletons.contains(&singleton) {
            return false;
        }
        singletons.push(singleton);
        at += 1;
        let start = at;
        while at < rest.len() && alnum(rest[at], 2..=8) {
            at += 1;
        }
        if at == start {
            return false;
        }
    }
    if at < rest.len() && rest[at].eq_ignore_ascii_case("x") {
        at += 1;
        let start = at;
        while at < rest.len() && alnum(rest[at], 1..=8) {
            at += 1;
        }
        if at == start {
            return false;
        }
    }
    at == rest.len()
}

fn valid_localization_key(key: &str) -> bool {
    !key.trim().is_empty()
        && key.len() <= MAX_LOCALIZATION_KEY_BYTES
        && !key.chars().any(char::is_control)
}

fn valid_localization_text(text: &str) -> bool {
    text.len() <= MAX_LOCALIZATION_TEXT_BYTES
        && !text
            .chars()
            .any(|character| character.is_control() && character != '\n' && character != '\t')
}

fn valid_argument_name(name: &str) -> bool {
    valid_localization_key(name) && !name.chars().any(|character| matches!(character, '{' | '}'))
}

fn valid_localization_arguments(arguments: &BTreeMap<String, String>) -> bool {
    arguments.len() <= MAX_LOCALIZATION_ARGUMENTS
        && arguments.iter().all(|(name, value)| {
            valid_argument_name(name)
                && valid_localization_text(value)
                && value.len() <= MAX_LOCALIZATION_ARGUMENT_VALUE_BYTES
        })
}

fn same_locale(left: &str, right: &str) -> bool {
    left.eq_ignore_ascii_case(right)
}

impl LocalizationTable {
    /// Checks declared locales, defaults, translation membership, Unicode text
    /// bounds and the table-wide translation/byte budgets.
    #[must_use]
    pub fn valid(&self) -> bool {
        if !valid_locale(&self.default_locale)
            || !(1..=MAX_LOCALIZATION_LOCALES).contains(&self.locales.len())
        {
            return false;
        }
        let mut seen_locales: Vec<&str> = Vec::with_capacity(self.locales.len());
        for locale in &self.locales {
            if !valid_locale(locale) || seen_locales.iter().any(|seen| same_locale(seen, locale)) {
                return false;
            }
            seen_locales.push(locale);
        }
        if !self
            .locales
            .iter()
            .any(|locale| same_locale(locale, &self.default_locale))
        {
            return false;
        }
        if let Some(fallback) = &self.fallback_locale
            && !self
                .locales
                .iter()
                .any(|locale| same_locale(locale, fallback))
        {
            return false;
        }
        if !(1..=MAX_LOCALIZATION_ENTRIES).contains(&self.entries.len()) {
            return false;
        }
        let mut keys: BTreeSet<&str> = BTreeSet::new();
        let mut translation_count = 0_usize;
        let mut text_bytes = 0_usize;
        for entry in &self.entries {
            if !valid_localization_key(&entry.key)
                || !keys.insert(entry.key.as_str())
                || entry.translations.is_empty()
                || entry.translations.len() > self.locales.len()
            {
                return false;
            }
            let mut entry_locales: Vec<&str> = Vec::with_capacity(entry.translations.len());
            for (locale, text) in &entry.translations {
                if !valid_locale(locale)
                    || !self
                        .locales
                        .iter()
                        .any(|declared| same_locale(declared, locale))
                    || entry_locales.iter().any(|seen| same_locale(seen, locale))
                    || !valid_localization_text(text)
                {
                    return false;
                }
                entry_locales.push(locale);
                translation_count = match translation_count.checked_add(1) {
                    Some(count) if count <= MAX_LOCALIZATION_TRANSLATIONS => count,
                    _ => return false,
                };
                text_bytes = match text_bytes.checked_add(text.len()) {
                    Some(bytes) if bytes <= MAX_LOCALIZATION_TABLE_TEXT_BYTES => bytes,
                    _ => return false,
                };
            }
        }
        true
    }

    /// The lookup order after removing repeated locale tags: requested (or the
    /// default when none is selected), table fallback, then default.
    #[must_use]
    pub fn locale_chain<'a>(&'a self, requested_locale: Option<&'a str>) -> Vec<&'a str> {
        let requested = requested_locale.unwrap_or(&self.default_locale);
        let mut chain: Vec<&str> = Vec::with_capacity(3);
        for locale in [
            Some(requested),
            self.fallback_locale.as_deref(),
            Some(self.default_locale.as_str()),
        ]
        .into_iter()
        .flatten()
        {
            if !chain.iter().any(|seen| same_locale(seen, locale)) {
                chain.push(locale);
            }
        }
        chain
    }

    /// Looks up a key through [`Self::locale_chain`]. Returns `None` when no
    /// locale in the chain has a translation; callers keep authored fallback text.
    #[must_use]
    pub fn resolve(&self, key: &str, requested_locale: Option<&str>) -> Option<&str> {
        self.resolve_in_locale(key, requested_locale)
            .map(|(text, _)| text)
    }

    /// Like [`Self::resolve`], but returns `(text, locale)` where `locale` is
    /// the tag that supplied the translation, so the formatter can use that
    /// locale's plural rules.
    #[must_use]
    pub fn resolve_in_locale(
        &self,
        key: &str,
        requested_locale: Option<&str>,
    ) -> Option<(&str, &str)> {
        let entry = self.entries.iter().find(|entry| entry.key == key)?;
        for locale in self.locale_chain(requested_locale) {
            if let Some((matched, text)) = entry
                .translations
                .iter()
                .find(|(candidate, _)| same_locale(candidate, locale))
            {
                return Some((text.as_str(), matched.as_str()));
            }
        }
        None
    }

    /// Resolves and formats a translation using the matched locale's rules.
    #[must_use]
    pub fn format_localized(
        &self,
        key: &str,
        requested_locale: Option<&str>,
        arguments: &BTreeMap<String, String>,
    ) -> Option<String> {
        let (template, locale) = self.resolve_in_locale(key, requested_locale)?;
        Some(format_localized_text_for_locale(
            template,
            arguments,
            Some(locale),
        ))
    }
}

impl LocalizationLocale {
    #[must_use]
    pub fn valid(&self) -> bool {
        valid_locale(&self.locale)
    }

    /// Replaces this descriptor's locale tag after validating it.
    ///
    /// # Errors
    /// Rejects a malformed BCP 47-like tag and leaves the descriptor unchanged.
    pub fn set_locale(&mut self, locale: &str) -> Result<(), GameplayError> {
        if !valid_locale(locale) {
            return Err("invalid game.localization-locale.v1 descriptor".into());
        }
        self.locale.clear();
        self.locale.push_str(locale);
        Ok(())
    }
}

impl UiLocalizedText {
    #[must_use]
    pub fn valid(&self) -> bool {
        valid_localization_key(&self.key) && valid_localization_arguments(&self.arguments)
    }
}

impl UiLocalizedTooltip {
    #[must_use]
    pub fn valid(&self) -> bool {
        valid_localization_key(&self.key) && valid_localization_arguments(&self.arguments)
    }
}

impl UiLocalizedDropdownOptions {
    #[must_use]
    pub fn valid(&self) -> bool {
        !self.options.is_empty()
            && self.options.len() <= MAX_LOCALIZATION_DROPDOWN_OPTIONS
            && self.options.iter().all(UiLocalizedText::valid)
    }
}

impl UiLocalizedInputHints {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.gestures.valid() && self.touch_buttons.valid()
    }
}

/// Switches the scene's active locale without editing a component by hand.
///
/// Updates the existing active [`LocalizationLocale`], or adds one at a new
/// root node when the scene uses only the table's default locale. Lookup still
/// follows the table's locale chain, so an undeclared tag falls back normally.
///
/// # Errors
/// Rejects malformed locale tags, conflicting active locale selections and a
/// full scene graph.
pub fn switch_scene_locale(scene: &mut SceneGraph, locale: &str) -> Result<(), GameplayError> {
    if !valid_locale(locale) {
        return Err("invalid game.localization-locale.v1 descriptor".into());
    }
    let owners: Vec<NodeId> = scene
        .active_components::<LocalizationLocale>()
        .map(|(owner, _)| owner)
        .collect();
    if owners.len() > 1 {
        return Err("multiple active game.localization-locale.v1 descriptors".into());
    }
    if let Some(owner) = owners.first()
        && let Some(localized) = scene.component_mut::<LocalizationLocale>(*owner)?
    {
        localized.set_locale(locale)?;
        return Ok(());
    }
    let owner = scene.spawn(None, voxy_scene::Transform::default())?;
    scene.insert_component(
        owner,
        LocalizationLocale {
            locale: locale.to_owned(),
        },
    )?;
    Ok(())
}

/// Validates all localization metadata in `scene`.
///
/// Structural rules apply to active and inactive authored components. The
/// ownership rules (at most one active table and one active locale selection,
/// and `game.ui-localized-text.v1` requiring a same-owner `UiElement`) only
/// count effectively active owners. Inactive tables never participate in lookup.
///
/// # Errors
/// Rejects malformed tables, locale selections, localized text descriptors or
/// conflicting active owners.
pub fn validate_localization_metadata(scene: &SceneGraph) -> Result<(), GameplayError> {
    if scene
        .components::<LocalizationTable>()
        .any(|(_, table)| !table.valid())
    {
        return Err("invalid game.localization-table.v1 descriptor".into());
    }
    if scene
        .active_components::<LocalizationTable>()
        .take(2)
        .count()
        > 1
    {
        return Err("multiple active game.localization-table.v1 descriptors".into());
    }
    if scene
        .components::<LocalizationLocale>()
        .any(|(_, locale)| !locale.valid())
    {
        return Err("invalid game.localization-locale.v1 descriptor".into());
    }
    if scene
        .active_components::<LocalizationLocale>()
        .take(2)
        .count()
        > 1
    {
        return Err("multiple active game.localization-locale.v1 descriptors".into());
    }
    for (owner, localized) in scene.components::<UiLocalizedText>() {
        if !localized.valid() {
            return Err("invalid game.ui-localized-text.v1 descriptor".into());
        }
        if scene.component::<UiElement>(owner)?.is_none() {
            return Err(
                "game.ui-localized-text.v1 requires a same-owner game.ui-element.v1".into(),
            );
        }
    }
    for (owner, localized) in scene.components::<UiLocalizedTooltip>() {
        if !localized.valid() {
            return Err("invalid game.ui-localized-tooltip.v1 descriptor".into());
        }
        if scene.component::<UiTooltip>(owner)?.is_none() {
            return Err(
                "game.ui-localized-tooltip.v1 requires a same-owner game.ui-tooltip.v1".into(),
            );
        }
    }
    for (owner, localized) in scene.components::<UiLocalizedDropdownOptions>() {
        if !localized.valid() {
            return Err("invalid game.ui-localized-dropdown-options.v1 descriptor".into());
        }
        let Some(dropdown) = scene.component::<UiDropdown>(owner)? else {
            return Err(
                "game.ui-localized-dropdown-options.v1 requires a same-owner game.ui-dropdown.v1"
                    .into(),
            );
        };
        if localized.options.len() != dropdown.options.len() {
            return Err(
                "game.ui-localized-dropdown-options.v1 must match the dropdown option count".into(),
            );
        }
    }
    for (owner, localized) in scene.components::<UiLocalizedInputHints>() {
        if !localized.valid() {
            return Err("invalid game.ui-localized-input-hints.v1 descriptor".into());
        }
        if scene.component::<UiInputHints>(owner)?.is_none() {
            return Err(
                "game.ui-localized-input-hints.v1 requires a same-owner game.ui-input-hints.v1"
                    .into(),
            );
        }
        if scene.component::<UiElement>(owner)?.is_none() {
            return Err(
                "game.ui-localized-input-hints.v1 requires a same-owner game.ui-element.v1".into(),
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extract_scene_ui;
    use serde_json::json;
    use voxy_scene::{NodeId, Transform};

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
                    ],
                ),
                entry("both", &[("en", "English"), ("fr", "French")]),
                entry("default_only", &[("en", "Default only")]),
                entry("fallback_only", &[("fr", "Fallback only")]),
            ],
        }
    }

    fn spawn_table(scene: &mut SceneGraph, value: LocalizationTable) -> NodeId {
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, value).unwrap();
        owner
    }

    fn spawn_ui(scene: &mut SceneGraph) -> NodeId {
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(owner, crate::ui_scene::tests::element(None))
            .unwrap();
        owner
    }

    #[test]
    fn table_validation_enforces_shape_bounds_and_unicode_text() {
        let good = table();
        assert!(good.valid());
        assert_eq!(good.locale_chain(Some("en")).len(), 2);

        let mut invalid = good.clone();
        invalid.locales.clear();
        assert!(!invalid.valid());
        let mut invalid = good.clone();
        invalid.default_locale = "xx".into();
        assert!(!invalid.valid());
        let mut invalid = good.clone();
        invalid.locales.push("EN".into());
        assert!(!invalid.valid());
        let mut invalid = good.clone();
        invalid.fallback_locale = Some("xx".into());
        assert!(!invalid.valid());
        let mut invalid = good.clone();
        invalid.entries.clear();
        assert!(!invalid.valid());
        let mut invalid = good.clone();
        invalid.entries.push(good.entries[0].clone());
        assert!(!invalid.valid());
        let mut invalid = good.clone();
        invalid.entries[0].key = "  ".into();
        assert!(!invalid.valid());
        let mut invalid = good.clone();
        invalid.entries[0].key = "k".repeat(MAX_LOCALIZATION_KEY_BYTES + 1);
        assert!(!invalid.valid());
        let mut invalid = good.clone();
        invalid.entries[0]
            .translations
            .insert("es".into(), "Hola".into());
        assert!(!invalid.valid());
        let mut invalid = good.clone();
        invalid.entries[0]
            .translations
            .insert("EN".into(), "dup".into());
        assert!(!invalid.valid());
        let mut invalid = good.clone();
        invalid.entries[0]
            .translations
            .insert("de".into(), "x".repeat(MAX_LOCALIZATION_TEXT_BYTES + 1));
        assert!(!invalid.valid());
        let mut invalid = good.clone();
        invalid.entries[0]
            .translations
            .insert("de".into(), "bad\0text".into());
        assert!(!invalid.valid());
        let mut unicode = good.clone();
        unicode.entries[0]
            .translations
            .insert("de".into(), "Привет\n\t中文 مرحبا".into());
        assert!(unicode.valid());

        let mut unicode = good;
        unicode.entries.retain(|e| e.key == "greeting");
        unicode.entries[0].translations = [
            ("en", "Hello"),
            ("fr", "Привет"),
            ("de", "こんにちは"),
            ("ru", "مرحبا"),
            ("zh-Hans", "שלום"),
            ("ar", "😀"),
        ]
        .into_iter()
        .map(|(locale, text)| (locale.to_owned(), text.to_owned()))
        .collect();
        assert!(unicode.valid());

        let mut missing_fallback = utf8_base();
        missing_fallback.fallback_locale = None;
        assert!(missing_fallback.valid());
        let mut equal_fallback = utf8_base();
        equal_fallback.fallback_locale = Some("en".into());
        assert!(equal_fallback.valid());
        assert_eq!(equal_fallback.locale_chain(Some("en")), vec!["en"]);
    }

    fn utf8_base() -> LocalizationTable {
        LocalizationTable {
            default_locale: "en".into(),
            fallback_locale: None,
            locales: vec![
                "en".into(),
                "fr".into(),
                "de".into(),
                "ja".into(),
                "ar".into(),
            ],
            entries: vec![entry("hello", &[("en", "Hello")])],
        }
    }

    #[test]
    fn table_validation_enforces_entry_locale_and_byte_budgets() {
        let mut full = LocalizationTable {
            default_locale: "en".into(),
            fallback_locale: None,
            locales: vec!["en".into()],
            entries: (0..MAX_LOCALIZATION_ENTRIES)
                .map(|index| entry(&format!("key-{index}"), &[("en", "x")]))
                .collect(),
        };
        assert!(full.valid());
        full.entries.push(entry("one-too-many", &[("en", "x")]));
        assert!(!full.valid());

        let locales: Vec<String> = (0..=MAX_LOCALIZATION_LOCALES)
            .map(|index| {
                let first = b'a' + (index / 26) as u8;
                let second = b'a' + (index % 26) as u8;
                format!("en-{}{}", char::from(first), char::from(second))
            })
            .collect();
        let mut too_many_locales = utf8_base();
        too_many_locales.locales = locales;
        too_many_locales.default_locale = too_many_locales.locales[0].clone();
        assert!(!too_many_locales.valid());

        let mut too_many_translations = LocalizationTable {
            default_locale: "en".into(),
            fallback_locale: None,
            locales: vec![
                "en".into(),
                "fr".into(),
                "de".into(),
                "ja".into(),
                "ar".into(),
            ],
            entries: (0..3300)
                .map(|index| {
                    entry(
                        &format!("key-{index}"),
                        &[
                            ("en", "x"),
                            ("fr", "x"),
                            ("de", "x"),
                            ("ja", "x"),
                            ("ar", "x"),
                        ],
                    )
                })
                .collect(),
        };
        assert!(!too_many_translations.valid());
        too_many_translations.entries.truncate(1);
        too_many_translations.entries[0]
            .translations
            .insert("ar".into(), "x".repeat(MAX_LOCALIZATION_TEXT_BYTES));
        assert!(too_many_translations.valid());

        let mut text = utf8_base();
        text.entries = (0..257)
            .map(|index| {
                entry(
                    &format!("key-{index}"),
                    &[("en", "x".repeat(MAX_LOCALIZATION_TEXT_BYTES).as_str())],
                )
            })
            .collect();
        assert!(!text.valid());
    }

    #[test]
    fn locale_tags_and_ui_localized_text_are_strictly_bounded() {
        for locale in [
            "en",
            "pt-BR",
            "zh-Hans-CN",
            "es-419",
            "sr-Cyrl",
            "ar",
            "ru",
            "en-US-u-ca-gregory",
            "en-x-private",
        ] {
            assert!(
                LocalizationLocale {
                    locale: locale.into()
                }
                .valid(),
                "{locale}"
            );
        }
        for locale in [
            "",
            "e",
            "en1",
            "en_US",
            "en--US",
            "en-US-",
            "123",
            "en-x",
            "en-u",
            "en-a-foo-a-bar",
        ] {
            assert!(
                !LocalizationLocale {
                    locale: locale.into()
                }
                .valid(),
                "{locale}"
            );
        }
        assert!(
            !LocalizationLocale {
                locale: "e".repeat(MAX_LOCALIZATION_LOCALE_BYTES + 1)
            }
            .valid()
        );

        let mut localized = UiLocalizedText {
            key: "greeting".into(),
            arguments: BTreeMap::new(),
        };
        assert!(localized.valid());
        localized
            .arguments
            .insert("name".into(), "Привет\n\tمرحبا".into());
        assert!(localized.valid());
        localized.arguments.clear();
        for index in 0..MAX_LOCALIZATION_ARGUMENTS {
            localized
                .arguments
                .insert(format!("arg{index}"), "value".into());
        }
        assert!(localized.valid());
        localized
            .arguments
            .insert("overflow".into(), "value".into());
        assert!(!localized.valid());
        localized.arguments.clear();
        localized.arguments.insert(
            "name".into(),
            "x".repeat(MAX_LOCALIZATION_ARGUMENT_VALUE_BYTES + 1),
        );
        assert!(!localized.valid());
        localized.arguments.clear();
        localized
            .arguments
            .insert("bad{name".into(), "value".into());
        assert!(!localized.valid());
        localized.arguments.clear();
        localized
            .arguments
            .insert("name".into(), "bad\0value".into());
        assert!(!localized.valid());
        localized.arguments.clear();
        localized.key = String::new();
        assert!(!localized.valid());
        localized.key = "k".repeat(MAX_LOCALIZATION_KEY_BYTES + 1);
        assert!(!localized.valid());
        localized.key = "greeting".into();
        localized.key = "bad\nkey".into();
        assert!(!localized.valid());
    }

    #[test]
    fn fallback_order_is_requested_then_table_fallback_then_default() {
        let table = table();
        assert_eq!(table.locale_chain(Some("de")), vec!["de", "fr", "en"]);
        assert_eq!(table.locale_chain(Some("fr")), vec!["fr", "en"]);
        assert_eq!(table.locale_chain(Some("en")), vec!["en", "fr"]);
        assert_eq!(table.locale_chain(None), vec!["en", "fr"]);
        assert_eq!(table.locale_chain(Some("es")), vec!["es", "fr", "en"]);
        assert_eq!(table.locale_chain(Some("DE")), vec!["DE", "fr", "en"]);
        assert_eq!(
            table.resolve("greeting", Some("de")),
            Some("Hallo, {name}!")
        );
        assert_eq!(
            table.resolve("greeting", Some("fr")),
            Some("Bonjour, {name} !")
        );
        assert_eq!(table.resolve("both", Some("de")), Some("French"));
        assert_eq!(
            table.resolve("default_only", Some("de")),
            Some("Default only")
        );
        assert_eq!(
            table.resolve("fallback_only", Some("de")),
            Some("Fallback only")
        );
        assert_eq!(table.resolve("both", None), Some("English"));
        assert_eq!(table.resolve("fallback_only", None), Some("Fallback only"));
        assert_eq!(table.resolve("missing", Some("de")), None);
        assert_eq!(
            table.resolve("greeting", Some("DE")),
            Some("Hallo, {name}!")
        );

        let no_fallback = LocalizationTable {
            fallback_locale: None,
            ..table.clone()
        };
        assert_eq!(no_fallback.locale_chain(Some("de")), vec!["de", "en"]);
        assert_eq!(no_fallback.resolve("fallback_only", Some("de")), None);

        let cyclic = LocalizationTable {
            fallback_locale: Some("en".into()),
            ..table
        };
        assert_eq!(cyclic.locale_chain(Some("en")), vec!["en"]);
        assert_eq!(cyclic.locale_chain(None), vec!["en"]);
    }

    #[test]
    fn placeholder_substitution_escapes_and_missing_arguments() {
        let args = BTreeMap::from([
            ("name".to_owned(), "Аня".to_owned()),
            ("count".to_owned(), "3".to_owned()),
            ("brace".to_owned(), "{name}".to_owned()),
        ]);
        assert_eq!(
            format_localized_text("Привет, {name}! {count} новых", &args),
            "Привет, Аня! 3 новых"
        );
        assert_eq!(
            format_localized_text("{{name}} -> {name} and }}", &args),
            "{name} -> Аня and }"
        );
        assert_eq!(
            format_localized_text("no placeholders — こんにちは — مرحبا", &args),
            "no placeholders — こんにちは — مرحبا"
        );
        assert_eq!(
            format_localized_text("{missing} {name}", &args),
            "{missing} Аня"
        );
        assert_eq!(
            format_localized_text("{} { name } {unterminated {name}", &args),
            "{} { name } {unterminated Аня"
        );
        assert_eq!(format_localized_text("{{{{}}}}", &args), "{{}}");
        assert_eq!(format_localized_text("{{{name}}}", &args), "{Аня}");
        assert_eq!(format_localized_text("{brace}", &args), "{name}");
        assert_eq!(format_localized_text("{name}", &BTreeMap::new()), "{name}");
        assert_eq!(format_localized_text("", &args), "");
    }

    #[test]
    fn serde_shapes_legacy_documents_and_unknown_fields() {
        let minimal = json!({
            "default_locale": "en",
            "locales": ["en", "fr"],
            "entries": [{"key": "hello", "translations": {"en": "Hello", "fr": "Bonjour"}}]
        });
        let table: LocalizationTable = serde_json::from_value(minimal.clone()).unwrap();
        assert!(table.valid());
        assert_eq!(table.fallback_locale, None);
        assert!(
            serde_json::to_value(&table)
                .unwrap()
                .get("fallback_locale")
                .is_none()
        );

        let mut with_unknown = minimal.clone();
        with_unknown["extra"] = true.into();
        assert!(serde_json::from_value::<LocalizationTable>(with_unknown).is_err());

        let locale_value = json!({"locale": "fr"});
        let locale: LocalizationLocale = serde_json::from_value(locale_value.clone()).unwrap();
        assert_eq!(locale.locale, "fr");
        assert_eq!(serde_json::to_value(&locale).unwrap(), locale_value);
        assert!(
            serde_json::from_value::<LocalizationLocale>(json!({"locale": "fr", "extra": 1}))
                .is_err()
        );

        let localized: UiLocalizedText =
            serde_json::from_value(json!({"key": "greeting"})).unwrap();
        assert!(localized.arguments.is_empty());
        assert!(
            serde_json::to_value(&localized)
                .unwrap()
                .get("arguments")
                .is_none()
        );
        let full: UiLocalizedText =
            serde_json::from_value(json!({"key": "greeting", "arguments": {"name": "Ada"}}))
                .unwrap();
        assert_eq!(full.arguments.get("name").map(String::as_str), Some("Ada"));
        assert_eq!(
            serde_json::from_value::<UiLocalizedText>(serde_json::to_value(&full).unwrap())
                .unwrap(),
            full
        );
        assert!(
            serde_json::from_value::<UiLocalizedText>(json!({"key": "greeting", "extra": true}))
                .is_err()
        );

        // A pre-localization UiElement document, without any localization fields, still loads.
        let legacy = json!({
            "origin": [0.0, 0.0], "size": [1.0, 1.0], "color": [1.0, 1.0, 1.0, 1.0],
            "layer": 0, "enabled": true, "action": null,
            "text": {"font": "body", "content": "Play", "size": 16.0, "color": [1.0, 1.0, 1.0, 1.0]}
        });
        let element: UiElement = serde_json::from_value(legacy).unwrap();
        assert_eq!(element.text.as_ref().unwrap().content, "Play");
        assert!(
            serde_json::from_value::<UiElement>(json!({
                "origin": [0.0, 0.0], "size": [1.0, 1.0],
                "color": [1.0, 1.0, 1.0, 1.0], "layer": 0, "enabled": true,
                "unknown": true
            }))
            .is_err()
        );
    }

    #[test]
    fn validation_rejects_conflicts_and_orphans_while_inactive_tables_are_ignored() {
        let mut scene = SceneGraph::new(8);
        let _table_owner = spawn_table(&mut scene, table());
        let locale_owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                locale_owner,
                LocalizationLocale {
                    locale: "de".into(),
                },
            )
            .unwrap();
        let label = spawn_ui(&mut scene);
        let localized = UiLocalizedText {
            key: "greeting".into(),
            arguments: BTreeMap::from([("name".into(), "Ada".into())]),
        };
        scene.insert_component(label, localized.clone()).unwrap();
        validate_localization_metadata(&scene).unwrap();

        let second_table = spawn_table(&mut scene, table());
        assert!(validate_localization_metadata(&scene).is_err());
        scene.set_active(second_table, false).unwrap();
        validate_localization_metadata(&scene).unwrap();

        let second_locale = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                second_locale,
                LocalizationLocale {
                    locale: "fr".into(),
                },
            )
            .unwrap();
        assert!(validate_localization_metadata(&scene).is_err());
        scene.set_active(second_locale, false).unwrap();
        validate_localization_metadata(&scene).unwrap();

        let mut invalid_table = table();
        invalid_table.default_locale.clear();
        let invalid_table_owner = spawn_table(&mut scene, invalid_table);
        assert!(validate_localization_metadata(&scene).is_err());
        scene.set_active(invalid_table_owner, false).unwrap();
        assert!(validate_localization_metadata(&scene).is_err());
        scene
            .remove_component::<LocalizationTable>(invalid_table_owner)
            .unwrap()
            .unwrap();
        validate_localization_metadata(&scene).unwrap();

        let lone = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(lone, localized.clone()).unwrap();
        assert!(validate_localization_metadata(&scene).is_err());
        scene
            .insert_component(lone, crate::ui_scene::tests::element(None))
            .unwrap();
        validate_localization_metadata(&scene).unwrap();

        scene
            .component_mut::<UiLocalizedText>(label)
            .unwrap()
            .unwrap()
            .key
            .clear();
        assert!(validate_localization_metadata(&scene).is_err());
    }

    #[test]
    fn shared_gameplay_validation_reaches_localization_through_ui_extraction() {
        let mut scene = SceneGraph::new(4);
        spawn_table(&mut scene, table());
        let label = spawn_ui(&mut scene);
        scene
            .insert_component(
                label,
                UiLocalizedText {
                    key: "greeting".into(),
                    arguments: BTreeMap::new(),
                },
            )
            .unwrap();
        crate::validate_game_descriptors(&scene, 8).unwrap();

        spawn_table(&mut scene, table());
        assert!(crate::validate_game_descriptors(&scene, 8).is_err());
        assert!(extract_scene_ui(&scene, [800.0, 600.0], 8).is_err());
    }

    fn format_args(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect()
    }

    fn plural(template: &str, locale: Option<&str>, count: &str) -> String {
        format_localized_text_for_locale(template, &format_args(&[("count", count)]), locale)
    }

    #[test]
    fn plural_directive_matches_cldr_cardinal_rules_for_en_ru_pl_cs_ar() {
        let en = "{count:plural,one=one item|other={count} items}";
        for (count, expected) in [
            ("1", "one item"),
            ("2", "2 items"),
            ("0", "0 items"),
            ("1.0", "1.0 items"),
            ("21", "21 items"),
            ("-1", "one item"),
        ] {
            assert_eq!(plural(en, Some("en"), count), expected, "en {count}");
        }

        let categories = "{count:plural,one=one|few=few|many=many|other=other}";
        let cases: &[(&str, &[(&str, &str)])] = &[
            (
                "ru",
                &[
                    ("1", "one"),
                    ("2", "few"),
                    ("3", "few"),
                    ("4", "few"),
                    ("5", "many"),
                    ("0", "many"),
                    ("11", "many"),
                    ("12", "many"),
                    ("14", "many"),
                    ("21", "one"),
                    ("22", "few"),
                    ("25", "many"),
                    ("101", "one"),
                    ("111", "many"),
                    ("1.5", "other"),
                    ("2.0", "other"),
                ],
            ),
            (
                "pl",
                &[
                    ("1", "one"),
                    ("2", "few"),
                    ("4", "few"),
                    ("5", "many"),
                    ("12", "many"),
                    ("21", "many"),
                    ("22", "few"),
                    ("24", "few"),
                    ("112", "many"),
                    ("1.5", "other"),
                ],
            ),
            (
                "cs",
                &[
                    ("1", "one"),
                    ("2", "few"),
                    ("4", "few"),
                    ("5", "other"),
                    ("0", "other"),
                    ("1.5", "many"),
                ],
            ),
        ];
        for (locale, cases) in cases {
            for &(count, expected) in *cases {
                assert_eq!(
                    plural(categories, Some(locale), count),
                    expected,
                    "{locale} {count}"
                );
            }
        }

        let arabic = "{count:plural,zero=zero|one=one|two=two|few=few|many=many|other=other}";
        for (count, expected) in [
            ("0", "zero"),
            ("1", "one"),
            ("2", "two"),
            ("3", "few"),
            ("10", "few"),
            ("11", "many"),
            ("99", "many"),
            ("100", "other"),
            ("103", "few"),
            ("111", "many"),
        ] {
            assert_eq!(plural(arabic, Some("ar"), count), expected, "ar {count}");
        }

        // Region subtags use the language's rules; unsupported languages fall
        // back to the generic one/other rule.
        assert_eq!(plural(categories, Some("RU-ru"), "22"), "few");
        assert_eq!(plural(categories, Some("ja"), "2"), "other");
        assert_eq!(plural(categories, Some("ja"), "1"), "one");
        assert_eq!(cardinal_plural_category("ru", 22.0), PluralCategory::Few);
        assert_eq!(cardinal_plural_category("ar", 2.0), PluralCategory::Two);
        assert_eq!(cardinal_plural_category("pl", 12.0), PluralCategory::Many);
        assert_eq!(cardinal_plural_category("cs", 1.5), PluralCategory::Many);
        assert_eq!(cardinal_plural_category("en", 1.0), PluralCategory::One);
        assert_eq!(
            cardinal_plural_category("en", f64::NAN),
            PluralCategory::Other
        );
    }

    #[test]
    fn plural_missing_category_falls_back_to_other_or_literal() {
        let only_other = "{count:plural,other={count} things}";
        assert_eq!(plural(only_other, Some("ru"), "1"), "1 things");
        assert_eq!(
            plural(only_other, Some("ru"), "not a number"),
            "not a number things"
        );
        let only_one = "{count:plural,one=one thing}";
        assert_eq!(
            plural(only_one, Some("en"), "2"),
            "{count:plural,one=one thing}"
        );
        assert_eq!(
            format_localized_text_for_locale(
                "{count:plural,one=one|other=other}",
                &BTreeMap::new(),
                Some("en"),
            ),
            "{count:plural,one=one|other=other}"
        );
        let no_other = "{count:plural,one=one}";
        assert_eq!(
            plural(no_other, Some("en"), "word"),
            "{count:plural,one=one}"
        );
    }

    #[test]
    fn select_matches_exact_then_case_insensitive_and_falls_back_to_other() {
        let template = "{gender:select,male=He liked it|female=She liked it|other=They liked it}";
        for (value, expected) in [
            ("male", "He liked it"),
            ("female", "She liked it"),
            ("unknown", "They liked it"),
            ("MALE", "He liked it"),
        ] {
            assert_eq!(
                format_localized_text_for_locale(
                    template,
                    &format_args(&[("gender", value)]),
                    None,
                ),
                expected
            );
        }
        assert_eq!(
            format_localized_text_for_locale(
                "{gender:select,male=He}",
                &format_args(&[("gender", "other")]),
                None,
            ),
            "{gender:select,male=He}"
        );
        assert_eq!(
            format_localized_text_for_locale(template, &BTreeMap::new(), None),
            template
        );
        let cased = "{g:select,Foo=upper|foo=lower|other=other}";
        assert_eq!(
            format_localized_text_for_locale(cased, &format_args(&[("g", "Foo")]), None),
            "upper"
        );
        assert_eq!(
            format_localized_text_for_locale(cased, &format_args(&[("g", "foo")]), None),
            "lower"
        );
    }

    #[test]
    fn nested_placeholders_and_escaped_braces_work_inside_choices() {
        let args = format_args(&[
            ("user", "Ada"),
            ("count", "3"),
            ("item", "apple"),
            ("gender", "female"),
        ]);
        assert_eq!(
            format_localized_text_for_locale(
                "{user} has {count:plural,one={count} {item}|other={count} {item}s} \
                 {gender:select,male=for him|female=for her|other=for them}",
                &args,
                Some("en"),
            ),
            "Ada has 3 apples for her"
        );
        assert_eq!(
            format_localized_text_for_locale(
                "{gender:select,female={user} has {count:plural,one=one {item}|other={count} {item}s}|other=none}",
                &args,
                Some("en"),
            ),
            "Ada has 3 apples"
        );
        assert_eq!(
            format_localized_text_for_locale(
                "{count:plural,one={{{count}}} item|other={{{count}}} items}",
                &format_args(&[("count", "2")]),
                Some("en"),
            ),
            "{2} items"
        );
        assert_eq!(
            format_localized_text_for_locale(
                "{count:plural,one={{literal}}|other={{literal}}s}",
                &format_args(&[("count", "1")]),
                Some("en"),
            ),
            "{literal}"
        );
        assert_eq!(
            format_localized_text_for_locale(
                "{raw}",
                &format_args(&[("raw", "{count:plural,one=x|other=y}")]),
                None,
            ),
            "{count:plural,one=x|other=y}"
        );
    }

    #[test]
    fn malformed_directives_are_literal_and_never_panic() {
        let args = format_args(&[("count", "2"), ("word", "abc"), ("gender", "x")]);
        for template in [
            "{count:plural,one}",
            "{count:plural,}",
            "{count:plural,,|x}",
            "{count:plural,=x|other=y}",
            "{count:unknown,one=x}",
            "{:select,other=x}",
            "{count:number,abc}",
            "{count:number,0.}",
            "{count:number,0.0000000000000}",
            "{unbalanced",
            "{unbalanced {count}",
            "{}",
            "{ }",
            "{{{{",
            "}}}}",
        ] {
            let formatted = format_localized_text_for_locale(template, &args, Some("en"));
            assert!(!formatted.is_empty() || template.is_empty());
        }
        assert_eq!(
            format_localized_text_for_locale("{count:number}", &args, None),
            "2"
        );
        assert_eq!(
            format_localized_text_for_locale("{word:number}", &args, None),
            "{word:number}"
        );
        assert_eq!(
            format_localized_text_for_locale("{word:plural,one=one|other=other}", &args, None),
            "other"
        );
        assert_eq!(
            format_localized_text_for_locale("{unbalanced {count}", &args, None),
            "{unbalanced 2"
        );
        assert_eq!(
            format_localized_text_for_locale("{count:plural,one=x", &args, None),
            "{count:plural,one=x"
        );
        assert_eq!(
            format_localized_text_for_locale("{gender:select,other=}", &args, None),
            ""
        );
    }

    #[test]
    fn number_directive_formats_integers_decimals_grouping_and_signs() {
        let args = format_args(&[("value", "1234.567")]);
        assert_eq!(format_localized_text("{value:number}", &args), "1234.567");
        assert_eq!(format_localized_text("{value:number,0}", &args), "1235");
        assert_eq!(format_localized_text("{value:number,0.0}", &args), "1234.6");
        assert_eq!(
            format_localized_text("{value:number,0.00}", &args),
            "1234.57"
        );
        assert_eq!(
            format_localized_text("{value:number,#,##0.0}", &args),
            "1,234.6"
        );
        assert_eq!(
            format_localized_text("{value:number,+0.0}", &args),
            "+1234.6"
        );
        assert_eq!(
            format_localized_text("{value:number,0.0}", &format_args(&[("value", "-2")])),
            "-2.0"
        );
        assert_eq!(
            format_localized_text("{value:number}", &format_args(&[("value", "1e3")])),
            "1000"
        );
        assert_eq!(
            format_localized_text("{value:number}", &format_args(&[("value", "NaN")])),
            "{value:number}"
        );
    }

    #[test]
    fn nested_directives_are_depth_limited_and_output_is_byte_bounded() {
        let mut deep = String::new();
        for _ in 0..12 {
            deep.push_str("{choice:select,x=");
        }
        deep.push_str("leaf");
        for _ in 0..12 {
            deep.push('}');
        }
        let result =
            format_localized_text_for_locale(&deep, &format_args(&[("choice", "x")]), None);
        assert!(result.contains("leaf"));
        assert_eq!(result.matches("leaf").count(), 1);
        assert_eq!(result.matches("{choice:select").count(), 4);
        assert!(result.len() < deep.len());
        assert_eq!(MAX_LOCALIZATION_FORMAT_DEPTH, 8);

        let argument = "é".repeat(1024);
        let bounded = format_localized_text_for_locale(
            &"{x}".repeat(100),
            &format_args(&[("x", &argument)]),
            None,
        );
        assert_eq!(bounded.len(), MAX_LOCALIZATION_FORMATTED_BYTES);
        assert!(bounded.chars().all(|character| character == 'é'));
        assert_eq!(
            format_localized_text_for_locale(&"{x}".repeat(100), &format_args(&[("x", "a")]), None)
                .len(),
            100
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one scene exercises every companion and ownership rule"
    )]
    fn localized_companion_components_validate_shape_and_ownership() {
        let mut scene = SceneGraph::new(8);
        let owner = spawn_ui(&mut scene);
        let localized = UiLocalizedText {
            key: "greeting".into(),
            arguments: BTreeMap::new(),
        };
        scene
            .insert_component(
                owner,
                UiLocalizedTooltip {
                    key: "greeting".into(),
                    arguments: BTreeMap::new(),
                },
            )
            .unwrap();
        assert!(validate_localization_metadata(&scene).is_err());
        scene
            .insert_component(
                owner,
                UiTooltip {
                    text: "Authored".into(),
                    font: "body".into(),
                    delay: 0.5,
                },
            )
            .unwrap();
        validate_localization_metadata(&scene).unwrap();

        scene
            .insert_component(
                owner,
                UiLocalizedDropdownOptions {
                    options: vec![localized.clone()],
                },
            )
            .unwrap();
        assert!(validate_localization_metadata(&scene).is_err());
        scene
            .insert_component(
                owner,
                crate::ui_scene::UiDropdown {
                    options: vec!["One".into(), "Two".into()],
                    open: false,
                },
            )
            .unwrap();
        assert!(validate_localization_metadata(&scene).is_err());
        scene
            .insert_component(
                owner,
                UiLocalizedDropdownOptions {
                    options: vec![localized.clone(), localized.clone()],
                },
            )
            .unwrap();
        validate_localization_metadata(&scene).unwrap();

        scene
            .insert_component(
                owner,
                UiLocalizedInputHints {
                    gestures: localized.clone(),
                    touch_buttons: localized.clone(),
                },
            )
            .unwrap();
        assert!(validate_localization_metadata(&scene).is_err());
        scene
            .insert_component(
                owner,
                crate::UiInputHints {
                    gestures: "Drag".into(),
                    touch_buttons: "Buttons".into(),
                },
            )
            .unwrap();
        validate_localization_metadata(&scene).unwrap();
        scene
            .component_mut::<UiLocalizedInputHints>(owner)
            .unwrap()
            .unwrap()
            .gestures
            .key
            .clear();
        assert!(validate_localization_metadata(&scene).is_err());
        scene
            .component_mut::<UiLocalizedInputHints>(owner)
            .unwrap()
            .unwrap()
            .gestures
            .key = "greeting".into();
        validate_localization_metadata(&scene).unwrap();

        assert!(
            !UiLocalizedTooltip {
                key: String::new(),
                arguments: BTreeMap::new()
            }
            .valid()
        );
        assert!(
            !UiLocalizedDropdownOptions {
                options: Vec::new()
            }
            .valid()
        );
    }

    #[test]
    fn localized_companion_serde_shapes_default_arguments_and_reject_unknown_fields() {
        let tip: UiLocalizedTooltip = serde_json::from_value(json!({"key": "tip"})).unwrap();
        assert!(tip.arguments.is_empty());
        assert!(
            serde_json::to_value(&tip)
                .unwrap()
                .get("arguments")
                .is_none()
        );
        assert_eq!(
            serde_json::from_value::<UiLocalizedTooltip>(serde_json::to_value(&tip).unwrap())
                .unwrap(),
            tip
        );
        assert!(
            serde_json::from_value::<UiLocalizedTooltip>(json!({"key": "tip", "extra": true}))
                .is_err()
        );
        let options: UiLocalizedDropdownOptions = serde_json::from_value(json!({
            "options": [{"key": "a"}, {"key": "b", "arguments": {"n": "2"}}]
        }))
        .unwrap();
        assert!(options.valid());
        assert_eq!(
            options.options[1].arguments.get("n").map(String::as_str),
            Some("2")
        );
        let hints: UiLocalizedInputHints = serde_json::from_value(json!({
            "gestures": {"key": "g"}, "touch_buttons": {"key": "t", "arguments": {"n": "1"}}
        }))
        .unwrap();
        assert!(hints.valid());
        assert!(
            serde_json::from_value::<UiLocalizedInputHints>(json!({"gestures": {"key": "g"}}))
                .is_err()
        );
    }

    #[test]
    fn locale_helpers_update_or_add_the_active_locale_selector() {
        let mut scene = SceneGraph::new(8);
        spawn_table(&mut scene, table());
        let label = spawn_ui(&mut scene);
        scene
            .component_mut::<UiElement>(label)
            .unwrap()
            .unwrap()
            .text = Some(crate::UiText {
            font: "body".into(),
            content: "Authored".into(),
            size: 18.0,
            color: [1.0; 4],
        });
        scene
            .insert_component(
                label,
                UiLocalizedText {
                    key: "greeting".into(),
                    arguments: format_args(&[("name", "Ada")]),
                },
            )
            .unwrap();
        switch_scene_locale(&mut scene, "de").unwrap();
        let snapshot = extract_scene_ui(&scene, [800.0, 600.0], 8).unwrap();
        assert_eq!(
            snapshot.elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "Hallo, Ada!"
        );
        switch_scene_locale(&mut scene, "fr").unwrap();
        assert_eq!(scene.active_components::<LocalizationLocale>().count(), 1);
        let snapshot = extract_scene_ui(&scene, [800.0, 600.0], 8).unwrap();
        assert_eq!(
            snapshot.elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "Bonjour, Ada !"
        );
        assert!(switch_scene_locale(&mut scene, "not a locale").is_err());
        let snapshot = extract_scene_ui(&scene, [800.0, 600.0], 8).unwrap();
        assert_eq!(
            snapshot.elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "Bonjour, Ada !"
        );
        let mut selector = LocalizationLocale {
            locale: "en".into(),
        };
        selector.set_locale("pt-BR").unwrap();
        assert_eq!(selector.locale, "pt-BR");
        assert!(selector.set_locale("bad tag").is_err());
        assert_eq!(selector.locale, "pt-BR");
    }
}
