//! Data-only localization tables, locale selection and localized UI text.
//!
//! A table is authored scene data. Extraction resolves a copy of the text for
//! display; the scene's authored [`crate::UiElement`] text remains the visible
//! fallback when a key is missing or no table is active. Templates support the
//! legacy `{name}` substitution plus the bounded `plural`, `ordinal`/
//! `selectordinal`, `select`, `number`, `date`/`time`/`datetime` and `currency`
//! directives documented on [`format_localized_text_for_locale`].
//!
//! [`LocalizationAssetTable`] applies the same locale rules to mapping
//! localization keys to asset keys: UI image textures, UI font names and audio
//! clip assets. [`UiLocalizedImage`], [`UiLocalizedFont`] and
//! [`AudioLocalizedClip`] resolve into snapshot copies only.
//!
//! An active [`LocalizationLocale`] can set `pseudo` to render resolved display
//! text through [`pseudo_localize_text`] for QA (never asset keys), and can set
//! `table` to select one named [`LocalizationTable`] when several named tables
//! are active. Asset tables stay a single scene-wide table: the selector's
//! `table` never renames or selects them and `pseudo` never rewrites asset keys.
//!
//! [`switch_scene_locale_event`], [`switch_scene_locale_for_tag_event`] and
//! [`switch_loaded_scene_locale_for_tag_event`] mirror the locale switch
//! helpers and return a [`LocalizationChange`] describing the previous
//! selector, the new selector and the resulting lookup chain, so a host can
//! publish one change notification without diffing selectors itself.

use crate::GameplayError;
use crate::UiInputHints;
use crate::ui_scene::{UiDropdown, UiElement, UiImage, UiSpriteImage, UiTooltip};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use voxy_scene::{LoadedScene, NodeId, SceneGraph};

mod events;
mod format;
mod plural;
mod pseudo;
use events::adopt_locale_selector_identity;
pub use events::{
    LocalizationChange, switch_loaded_scene_locale_for_tag_event, switch_scene_locale_event,
    switch_scene_locale_for_tag_event,
};
pub use format::{
    MAX_LOCALIZATION_DATE_PATTERN_BYTES, default_currency_code, format_localized_text,
    format_localized_text_for_locale,
};
pub use plural::PluralCategory;
pub use pseudo::pseudo_localize_text;

/// Maximum number of nested plural/ordinal/select expansions.
pub const MAX_LOCALIZATION_FORMAT_DEPTH: usize = format::MAX_LOCALIZATION_FORMAT_DEPTH;
/// Hard cap for one formatted string, aligned with the scene UI text budget.
pub const MAX_LOCALIZATION_FORMATTED_BYTES: usize = format::MAX_LOCALIZATION_FORMATTED_BYTES;

/// Returns the CLDR cardinal plural category for a finite numeric value.
///
/// See the `localization::plural` module documentation for the covered
/// languages, the regional `pt-PT` override and the decimal operand rules.
/// Unknown languages use the generic one/other fallback; non-finite values
/// return [`PluralCategory::Other`].
#[must_use]
pub fn cardinal_plural_category(locale: &str, value: f64) -> PluralCategory {
    plural::cardinal_plural_category(locale, value)
}

/// Returns the CLDR ordinal plural category for a finite numeric value.
///
/// Negative values use their absolute value. Languages without an ordinal rule
/// (including `ru`) return [`PluralCategory::Other`], as do non-finite
/// values. See the `localization::plural` module documentation for the
/// covered languages and their CLDR ordinal categories.
#[must_use]
pub fn ordinal_plural_category(locale: &str, value: f64) -> PluralCategory {
    plural::ordinal_plural_category(locale, value)
}

pub const LOCALIZATION_TABLE_SCHEMA: &str = "game.localization-table.v1";
pub const LOCALIZATION_ASSET_TABLE_SCHEMA: &str = "game.localization-asset-table.v1";
pub const LOCALIZATION_LOCALE_SCHEMA: &str = "game.localization-locale.v1";
pub const UI_LOCALIZED_TEXT_SCHEMA: &str = "game.ui-localized-text.v1";
pub const UI_LOCALIZED_FONT_SCHEMA: &str = "game.ui-localized-font.v1";
pub const UI_LOCALIZED_IMAGE_SCHEMA: &str = "game.ui-localized-image.v1";
pub const UI_LOCALIZED_TOOLTIP_SCHEMA: &str = "game.ui-localized-tooltip.v1";
pub const UI_LOCALIZED_DROPDOWN_OPTIONS_SCHEMA: &str = "game.ui-localized-dropdown-options.v1";
pub const UI_LOCALIZED_INPUT_HINTS_SCHEMA: &str = "game.ui-localized-input-hints.v1";
pub const AUDIO_LOCALIZED_CLIP_SCHEMA: &str = "game.audio-localized-clip.v1";

pub const MAX_LOCALIZATION_ENTRIES: usize = 4096;
pub const MAX_LOCALIZATION_LOCALES: usize = 64;
/// Maximum number of optional fallback tags on one [`LocalizationLocale`].
pub const MAX_LOCALIZATION_FALLBACK_LOCALES: usize = 8;
/// Hard cap for one resolved locale lookup chain: the selected locale, up to
/// [`MAX_LOCALIZATION_FALLBACK_LOCALES`] selector fallbacks, the legacy table
/// fallback and the table default.
pub const MAX_LOCALIZATION_LOCALE_CHAIN: usize = MAX_LOCALIZATION_FALLBACK_LOCALES + 3;
pub const MAX_LOCALIZATION_KEY_BYTES: usize = 128;
/// Maximum UTF-8 byte length of one optional [`LocalizationTable::name`].
pub const MAX_LOCALIZATION_TABLE_NAME_BYTES: usize = 128;
pub const MAX_LOCALIZATION_LOCALE_BYTES: usize = 35;
pub const MAX_LOCALIZATION_TEXT_BYTES: usize = 4096;
pub const MAX_LOCALIZATION_ARGUMENTS: usize = 16;
pub const MAX_LOCALIZATION_ARGUMENT_KEY_BYTES: usize = 128;
pub const MAX_LOCALIZATION_ARGUMENT_VALUE_BYTES: usize = 1024;
pub const MAX_LOCALIZATION_TRANSLATIONS: usize = 16_384;
pub const MAX_LOCALIZATION_TABLE_TEXT_BYTES: usize = 1_048_576;
pub const MAX_LOCALIZATION_DROPDOWN_OPTIONS: usize = 64;
/// Maximum UTF-8 byte length of one localized asset key (UI image texture, UI
/// font name or audio clip asset). Aligned with [`UiImage::texture`],
/// [`UiText::font`](crate::UiText::font) and [`crate::AudioSource::asset`] so a
/// resolved snapshot value always stays valid.
pub const MAX_LOCALIZATION_ASSET_KEY_BYTES: usize = crate::ui_scene::MAX_UI_IMAGE_TEXTURE_KEY_BYTES;

/// Stable keys mapped to translations. Locales are ASCII BCP 47-shaped tags
/// (for example `en`, `pt-BR`, `zh-Hans-CN`) and are compared case-insensitively.
///
/// `name` is an optional stable identifier used by [`LocalizationLocale::table`]
/// to select this table when more than one named table is active. It is at most
/// [`MAX_LOCALIZATION_TABLE_NAME_BYTES`] bytes, non-blank and free of control
/// characters, and names are compared exactly. `None` is the legacy unnamed
/// table: a lone active unnamed table behaves exactly as before.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalizationTable {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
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

/// Scene-wide mapping from localization keys to UI image asset keys.
///
/// Locale declarations, unique-key rules and budgets mirror
/// [`LocalizationTable`]; translation values are texture keys/paths validated
/// like [`UiImage::texture`]. At most one active asset table is used (the
/// table is scene-wide and is not selected by [`LocalizationLocale::table`]),
/// and the resolved key is applied to snapshot copies of [`UiImage`] only.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalizationAssetTable {
    pub default_locale: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback_locale: Option<String>,
    pub locales: Vec<String>,
    pub entries: Vec<LocalizationAssetEntry>,
}

/// One localization key mapped to per-locale image asset keys.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalizationAssetEntry {
    pub key: String,
    pub translations: BTreeMap<String, String>,
}

/// Active locale selection owned by the scene. The most recently authored
/// active component wins only after duplicate active selections are rejected.
///
/// Lookup starts with `locale`, then visits `fallback_locales` in authored
/// order before the legacy table `fallback_locale` and `default_locale`.
/// Fallback tags are validated like `locale`, bounded by
/// [`MAX_LOCALIZATION_FALLBACK_LOCALES`], unique case-insensitively and never
/// equal to the selected locale. A fallback missing from the table's declared
/// locales is harmless: lookup simply finds no translation for it.
///
/// `table` selects an active named [`LocalizationTable`] for text lookup when
/// several are active. `None` selects the lone active table (the legacy
/// single-table behavior); with several active text tables `table` must name
/// one of them. See [`validate_localization_metadata`] for the exact rules.
/// Asset tables are scene-wide and are not selected by `table`.
///
/// `pseudo` enables deterministic QA pseudo-localization of resolved display
/// text (see [`pseudo_localize_text`]). It never transforms asset keys,
/// placeholder names or format syntax, and defaults to `false` so legacy
/// documents resolve byte-for-byte as before.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalizationLocale {
    pub locale: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fallback_locales: Vec<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub pseudo: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table: Option<String>,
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

/// Replaces the snapshot [`UiText::font`](crate::UiText::font) with the font
/// asset key resolved from the active [`LocalizationAssetTable`].
///
/// The owner must also have a [`UiElement`]; an element without `text` is a
/// validated no-op. A missing key, translation or active asset table keeps the
/// authored font. Resolution runs after text content formatting on a snapshot
/// copy, so the authored descriptor is never mutated.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiLocalizedFont {
    pub key: String,
}

/// Replaces the snapshot image `texture` with the asset key resolved from the
/// active [`LocalizationAssetTable`].
///
/// The owner must also have a [`UiElement`] and an image source: a same-owner
/// [`UiImage`] or a `game.ui-sprite-image.v1` attachment (which materializes a
/// snapshot `UiImage` from its sprite). A missing key, translation or active
/// asset table keeps the authored/sprite texture. Extraction copies the image
/// before applying the resolved key, so the scene descriptor is never mutated.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiLocalizedImage {
    pub key: String,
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

/// Replaces the snapshot [`crate::AudioSource::asset`] with the clip asset key
/// resolved from the active [`LocalizationAssetTable`] during scene audio
/// extraction.
///
/// The owner must also have an [`AudioSource`](crate::AudioSource). Missing
/// keys, translations or an inactive asset table keep the authored asset. Only
/// the extracted [`AudioSourceSnapshot::descriptor`] copy is changed; the
/// authored scene remains untouched.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioLocalizedClip {
    pub key: String,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(value: &bool) -> bool {
    !value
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

fn valid_localization_table_name(name: &str) -> bool {
    !name.trim().is_empty()
        && name.len() <= MAX_LOCALIZATION_TABLE_NAME_BYTES
        && !name.chars().any(char::is_control)
}

fn valid_localization_asset_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= MAX_LOCALIZATION_ASSET_KEY_BYTES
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

fn valid_locale_fallbacks(locale: &str, fallback_locales: &[String]) -> bool {
    fallback_locales.len() <= MAX_LOCALIZATION_FALLBACK_LOCALES
        && fallback_locales
            .iter()
            .enumerate()
            .all(|(index, fallback)| {
                valid_locale(fallback)
                    && !same_locale(fallback, locale)
                    && !fallback_locales[..index]
                        .iter()
                        .any(|seen| same_locale(seen, fallback))
            })
}

fn valid_locale_declarations(
    default_locale: &str,
    fallback_locale: Option<&str>,
    locales: &[String],
) -> bool {
    if !valid_locale(default_locale) || !(1..=MAX_LOCALIZATION_LOCALES).contains(&locales.len()) {
        return false;
    }
    let mut seen_locales: Vec<&str> = Vec::with_capacity(locales.len());
    for locale in locales {
        if !valid_locale(locale) || seen_locales.iter().any(|seen| same_locale(seen, locale)) {
            return false;
        }
        seen_locales.push(locale);
    }
    if !locales
        .iter()
        .any(|locale| same_locale(locale, default_locale))
    {
        return false;
    }
    if let Some(fallback) = fallback_locale
        && !locales.iter().any(|locale| same_locale(locale, fallback))
    {
        return false;
    }
    true
}

fn locale_chain<'a>(
    default_locale: &'a str,
    fallback_locale: Option<&'a str>,
    requested_locale: Option<&'a str>,
) -> Vec<&'a str> {
    locale_chain_with_fallbacks(default_locale, fallback_locale, requested_locale, &[])
}

fn locale_chain_with_fallbacks<'a>(
    default_locale: &'a str,
    fallback_locale: Option<&'a str>,
    requested_locale: Option<&'a str>,
    fallback_locales: &'a [String],
) -> Vec<&'a str> {
    let requested = requested_locale.unwrap_or(default_locale);
    let mut chain: Vec<&str> = Vec::with_capacity(MAX_LOCALIZATION_LOCALE_CHAIN);
    for locale in std::iter::once(requested)
        .chain(fallback_locales.iter().map(String::as_str))
        .chain(fallback_locale)
        .chain(std::iter::once(default_locale))
    {
        if chain.len() >= MAX_LOCALIZATION_LOCALE_CHAIN {
            break;
        }
        if !chain.iter().any(|seen| same_locale(seen, locale)) {
            chain.push(locale);
        }
    }
    chain
}

#[cfg_attr(not(test), allow(dead_code))]
fn selector_locale_chain(selection: &LocalizationLocale) -> Vec<&str> {
    let mut chain: Vec<&str> = Vec::with_capacity(MAX_LOCALIZATION_LOCALE_CHAIN);
    for locale in std::iter::once(selection.locale.as_str())
        .chain(selection.fallback_locales.iter().map(String::as_str))
    {
        if chain.len() >= MAX_LOCALIZATION_LOCALE_CHAIN {
            break;
        }
        if !chain.iter().any(|seen| same_locale(seen, locale)) {
            chain.push(locale);
        }
    }
    chain
}

impl LocalizationTable {
    /// Checks the optional name, declared locales, defaults, translation
    /// membership, Unicode text bounds and the table-wide translation/byte
    /// budgets.
    #[must_use]
    pub fn valid(&self) -> bool {
        if self
            .name
            .as_deref()
            .is_some_and(|name| !valid_localization_table_name(name))
        {
            return false;
        }
        if !valid_locale_declarations(
            &self.default_locale,
            self.fallback_locale.as_deref(),
            &self.locales,
        ) {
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
        locale_chain(
            &self.default_locale,
            self.fallback_locale.as_deref(),
            requested_locale,
        )
    }

    /// Full lookup order for an active [`LocalizationLocale`] selection:
    /// selected locale, the selector's `fallback_locales` in order, the legacy
    /// table fallback and the table default. Repeated tags are removed
    /// case-insensitively and the chain is capped at
    /// [`MAX_LOCALIZATION_LOCALE_CHAIN`]. A fallback tag that is not declared in
    /// the table stays in the chain but is skipped by lookup.
    #[must_use]
    pub fn locale_chain_for<'a>(
        &'a self,
        selection: Option<&'a LocalizationLocale>,
    ) -> Vec<&'a str> {
        selection.map_or_else(
            || self.locale_chain(None),
            |selection| {
                locale_chain_with_fallbacks(
                    &self.default_locale,
                    self.fallback_locale.as_deref(),
                    Some(selection.locale.as_str()),
                    &selection.fallback_locales,
                )
            },
        )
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
        self.resolve_in_chain(key, requested_locale, &[])
    }

    /// Looks up a key through [`Self::locale_chain_for`], honoring the
    /// selector's `fallback_locales` before the legacy table fallback.
    /// Returns the raw template; `selection.pseudo` is applied by
    /// [`Self::format_localized_for`] and snapshot extraction, not by lookup.
    #[must_use]
    pub fn resolve_for(&self, key: &str, selection: Option<&LocalizationLocale>) -> Option<&str> {
        self.resolve_in_locale_for(key, selection)
            .map(|(text, _)| text)
    }

    /// Like [`Self::resolve_in_locale`] but honors the selector's
    /// `fallback_locales`, returning `(text, locale)` of the supplying entry.
    /// The template is raw and never pseudo-localized.
    #[must_use]
    pub fn resolve_in_locale_for(
        &self,
        key: &str,
        selection: Option<&LocalizationLocale>,
    ) -> Option<(&str, &str)> {
        let requested_locale = selection.map(|locale| locale.locale.as_str());
        let fallback_locales: &[String] =
            selection.map_or(&[], |locale| locale.fallback_locales.as_slice());
        self.resolve_in_chain(key, requested_locale, fallback_locales)
    }

    fn resolve_in_chain(
        &self,
        key: &str,
        requested_locale: Option<&str>,
        fallback_locales: &[String],
    ) -> Option<(&str, &str)> {
        let entry = self.entries.iter().find(|entry| entry.key == key)?;
        for locale in locale_chain_with_fallbacks(
            &self.default_locale,
            self.fallback_locale.as_deref(),
            requested_locale,
            fallback_locales,
        ) {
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

    /// Resolves and formats a translation using the locale that supplied it
    /// after honoring the selector's `fallback_locales`.
    ///
    /// When the selection sets `pseudo`, the resolved template is transformed
    /// with [`pseudo_localize_text`] before formatting. Placeholders, format
    /// syntax, numbers and substituted argument values stay exact, and the
    /// pseudo-localized result is capped at [`MAX_LOCALIZATION_TEXT_BYTES`].
    /// Without `pseudo` this is the legacy formatter result byte-for-byte.
    #[must_use]
    pub fn format_localized_for(
        &self,
        key: &str,
        selection: Option<&LocalizationLocale>,
        arguments: &BTreeMap<String, String>,
    ) -> Option<String> {
        let (template, locale) = self.resolve_in_locale_for(key, selection)?;
        if selection.is_some_and(|selection| selection.pseudo) {
            let template = pseudo_localize_text(template);
            return Some(pseudo::bound_pseudo_formatted_text(
                format_localized_text_for_locale(&template, arguments, Some(locale)),
            ));
        }
        Some(format_localized_text_for_locale(
            template,
            arguments,
            Some(locale),
        ))
    }
}

impl LocalizationAssetTable {
    /// Checks declared locales, defaults, unique keys, asset key validity and
    /// the shared table-wide translation/byte budgets.
    #[must_use]
    pub fn valid(&self) -> bool {
        if !valid_locale_declarations(
            &self.default_locale,
            self.fallback_locale.as_deref(),
            &self.locales,
        ) {
            return false;
        }
        if !(1..=MAX_LOCALIZATION_ENTRIES).contains(&self.entries.len()) {
            return false;
        }
        let mut keys: BTreeSet<&str> = BTreeSet::new();
        let mut translation_count = 0_usize;
        let mut asset_key_bytes = 0_usize;
        for entry in &self.entries {
            if !valid_localization_key(&entry.key)
                || !keys.insert(entry.key.as_str())
                || entry.translations.is_empty()
                || entry.translations.len() > self.locales.len()
            {
                return false;
            }
            let mut entry_locales: Vec<&str> = Vec::with_capacity(entry.translations.len());
            for (locale, asset_key) in &entry.translations {
                if !valid_locale(locale)
                    || !self
                        .locales
                        .iter()
                        .any(|declared| same_locale(declared, locale))
                    || entry_locales.iter().any(|seen| same_locale(seen, locale))
                    || !valid_localization_asset_key(asset_key)
                {
                    return false;
                }
                entry_locales.push(locale);
                translation_count = match translation_count.checked_add(1) {
                    Some(count) if count <= MAX_LOCALIZATION_TRANSLATIONS => count,
                    _ => return false,
                };
                asset_key_bytes = match asset_key_bytes.checked_add(asset_key.len()) {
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
        locale_chain(
            &self.default_locale,
            self.fallback_locale.as_deref(),
            requested_locale,
        )
    }

    /// Full lookup order for an active [`LocalizationLocale`] selection:
    /// selected locale, the selector's `fallback_locales` in order, the legacy
    /// table fallback and the table default. Repeated tags are removed
    /// case-insensitively and the chain is capped at
    /// [`MAX_LOCALIZATION_LOCALE_CHAIN`]. A fallback tag that is not declared in
    /// the table stays in the chain but is skipped by lookup.
    #[must_use]
    pub fn locale_chain_for<'a>(
        &'a self,
        selection: Option<&'a LocalizationLocale>,
    ) -> Vec<&'a str> {
        selection.map_or_else(
            || self.locale_chain(None),
            |selection| {
                locale_chain_with_fallbacks(
                    &self.default_locale,
                    self.fallback_locale.as_deref(),
                    Some(selection.locale.as_str()),
                    &selection.fallback_locales,
                )
            },
        )
    }

    /// Looks up a key through [`Self::locale_chain`]. Returns `None` when no
    /// locale in the chain has an asset key; callers keep the authored texture.
    #[must_use]
    pub fn resolve(&self, key: &str, requested_locale: Option<&str>) -> Option<&str> {
        self.resolve_in_locale(key, requested_locale)
            .map(|(asset_key, _)| asset_key)
    }

    /// Like [`Self::resolve`], but returns `(asset_key, locale)` where `locale`
    /// is the tag that supplied the asset key.
    #[must_use]
    pub fn resolve_in_locale(
        &self,
        key: &str,
        requested_locale: Option<&str>,
    ) -> Option<(&str, &str)> {
        self.resolve_in_chain(key, requested_locale, &[])
    }

    /// Looks up an asset key through [`Self::locale_chain_for`], honoring the
    /// selector's `fallback_locales` before the legacy table fallback.
    #[must_use]
    pub fn resolve_for(&self, key: &str, selection: Option<&LocalizationLocale>) -> Option<&str> {
        self.resolve_in_locale_for(key, selection)
            .map(|(asset_key, _)| asset_key)
    }

    /// Like [`Self::resolve_in_locale`] but honors the selector's
    /// `fallback_locales`, returning `(asset_key, locale)`.
    #[must_use]
    pub fn resolve_in_locale_for(
        &self,
        key: &str,
        selection: Option<&LocalizationLocale>,
    ) -> Option<(&str, &str)> {
        let requested_locale = selection.map(|locale| locale.locale.as_str());
        let fallback_locales: &[String] =
            selection.map_or(&[], |locale| locale.fallback_locales.as_slice());
        self.resolve_in_chain(key, requested_locale, fallback_locales)
    }

    fn resolve_in_chain(
        &self,
        key: &str,
        requested_locale: Option<&str>,
        fallback_locales: &[String],
    ) -> Option<(&str, &str)> {
        let entry = self.entries.iter().find(|entry| entry.key == key)?;
        for locale in locale_chain_with_fallbacks(
            &self.default_locale,
            self.fallback_locale.as_deref(),
            requested_locale,
            fallback_locales,
        ) {
            if let Some((matched, asset_key)) = entry
                .translations
                .iter()
                .find(|(candidate, _)| same_locale(candidate, locale))
            {
                return Some((asset_key.as_str(), matched.as_str()));
            }
        }
        None
    }
}

impl LocalizationLocale {
    #[must_use]
    pub fn valid(&self) -> bool {
        valid_locale(&self.locale)
            && valid_locale_fallbacks(&self.locale, &self.fallback_locales)
            && self
                .table
                .as_deref()
                .is_none_or(valid_localization_table_name)
    }

    /// Replaces this descriptor's locale tag after validating it. A fallback
    /// equal to the new locale is dropped so the descriptor stays valid;
    /// `pseudo` and `table` are left untouched.
    ///
    /// # Errors
    /// Rejects a malformed BCP 47-like tag and leaves the descriptor unchanged.
    pub fn set_locale(&mut self, locale: &str) -> Result<(), GameplayError> {
        if !valid_locale(locale) {
            return Err("invalid game.localization-locale.v1 descriptor".into());
        }
        self.locale.clear();
        self.locale.push_str(locale);
        self.fallback_locales
            .retain(|fallback| !same_locale(fallback, locale));
        Ok(())
    }
}

impl UiLocalizedText {
    #[must_use]
    pub fn valid(&self) -> bool {
        valid_localization_key(&self.key) && valid_localization_arguments(&self.arguments)
    }
}

impl UiLocalizedFont {
    #[must_use]
    pub fn valid(&self) -> bool {
        valid_localization_key(&self.key)
    }
}

impl UiLocalizedImage {
    #[must_use]
    pub fn valid(&self) -> bool {
        valid_localization_key(&self.key)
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

impl AudioLocalizedClip {
    #[must_use]
    pub fn valid(&self) -> bool {
        valid_localization_key(&self.key)
    }
}

fn active_locale_selection(scene: &SceneGraph) -> Option<&LocalizationLocale> {
    scene
        .active_components::<LocalizationLocale>()
        .next()
        .map(|(_, locale)| locale)
}

/// Returns the active text table selected by the active [`LocalizationLocale`].
///
/// * `selector.table = Some(name)` selects the active table with that exact
///   `name`; a name that matches no active table is an error.
/// * `selector.table = None` selects the sole active table, preserving the
///   legacy single-table behavior whether that table is named or unnamed.
/// * With more than one active text table, every active table must have a
///   unique `name` and the selector must set `table`; unnamed active tables,
///   duplicate active names and an omitted `table` are rejected.
/// * A scene with no active text table selects nothing, except that a
///   non-`None` `table` still has to name an active table.
///
/// Inactive tables never participate. Asset tables are scene-wide and are not
/// selected here.
pub(crate) fn selected_localization_table(
    scene: &SceneGraph,
) -> Result<Option<&LocalizationTable>, GameplayError> {
    let active: Vec<&LocalizationTable> = scene
        .active_components::<LocalizationTable>()
        .map(|(_, table)| table)
        .collect();
    if active.len() > 1 {
        if active.iter().any(|table| table.name.is_none()) {
            return Err(
                "multiple active game.localization-table.v1 descriptors must have unique names"
                    .into(),
            );
        }
        for (index, table) in active.iter().enumerate() {
            if active[..index]
                .iter()
                .any(|earlier| earlier.name == table.name)
            {
                return Err("duplicate active game.localization-table.v1 name".into());
            }
        }
    }
    match active_locale_selection(scene).and_then(|selection| selection.table.as_deref()) {
        Some(name) => active
            .iter()
            .copied()
            .find(|table| table.name.as_deref() == Some(name))
            .map(Some)
            .ok_or_else(|| {
                "game.localization-locale.v1 table does not name an active game.localization-table.v1"
                    .into()
            }),
        None if active.len() > 1 => Err(
            "multiple active game.localization-table.v1 descriptors require a game.localization-locale.v1 table selection"
                .into(),
        ),
        None => Ok(active.first().copied()),
    }
}

/// Resolves an asset key through the scene's active [`LocalizationAssetTable`].
///
/// Uses the active [`LocalizationLocale`] (when present), including its
/// `fallback_locales`, then the table's legacy fallback and default. Returns
/// `None` when no asset table is active or the key has no translation in the
/// chain, so callers keep the authored asset, font or texture. Shared by
/// localized UI images, UI fonts and audio clips.
///
/// Asset tables are scene-wide and are not selected by
/// [`LocalizationLocale::table`]; `pseudo` never rewrites asset keys.
///
/// Malformed metadata and conflicting active localization components are
/// rejected by [`validate_localization_metadata`], which snapshot extraction
/// runs before resolving.
#[must_use]
pub fn resolve_scene_localized_asset<'a>(scene: &'a SceneGraph, key: &str) -> Option<&'a str> {
    let (_, table) = scene.active_components::<LocalizationAssetTable>().next()?;
    let selection = scene
        .active_components::<LocalizationLocale>()
        .next()
        .map(|(_, locale)| locale);
    table.resolve_for(key, selection)
}

/// Switches the scene's active locale without editing a component by hand.
///
/// Updates the existing active [`LocalizationLocale`], or adds one at a new
/// root node when the scene uses only the table's default locale. Lookup still
/// follows the table's locale chain, so an undeclared tag falls back normally.
/// Existing `fallback_locales` are preserved, except an entry equal to the
/// newly selected locale is removed to keep the selector valid. The selector's
/// `pseudo` and `table` fields are preserved; a newly added selector uses
/// `pseudo: false` and `table: None`. Adding the first selector is rejected
/// when several text tables are active because the selector would not name
/// one: author `table` explicitly in that case.
///
/// # Errors
/// Rejects malformed locale tags, conflicting active locale selections, a
/// multi-table scene without a selector to carry a `table` selection and a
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
    if owners.is_empty()
        && scene
            .active_components::<LocalizationTable>()
            .take(2)
            .count()
            > 1
    {
        return Err(
            "multiple active game.localization-table.v1 descriptors require a game.localization-locale.v1 table selection"
                .into(),
        );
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
            fallback_locales: Vec::new(),
            pseudo: false,
            table: None,
        },
    )?;
    Ok(())
}

/// Returns the full locale lookup chain for the scene's selected text table
/// (or the active asset table when no text table is active): the active
/// selector's `locale`, its `fallback_locales` in authored order, the legacy
/// table `fallback_locale` and the table `default_locale`, deduplicated
/// case-insensitively and capped at [`MAX_LOCALIZATION_LOCALE_CHAIN`].
///
/// The text table is the one chosen by [`LocalizationLocale::table`]; a lone
/// active table is selected when `table` is omitted, preserving legacy
/// behavior. With no active table only the selector chain is returned; with no
/// active selector the chain is the table's default → legacy fallback order.
/// Tags not declared by the selected table stay in the chain; lookup skips
/// them because no translation can match them.
#[must_use]
pub fn scene_locale_chain(scene: &SceneGraph) -> Vec<&str> {
    let selection = scene
        .active_components::<LocalizationLocale>()
        .next()
        .map(|(_, locale)| locale);
    match selected_localization_table(scene) {
        Ok(Some(table)) => return table.locale_chain_for(selection),
        Err(_) => return selection.map_or_else(Vec::new, selector_locale_chain),
        Ok(None) => {}
    }
    if let Some((_, table)) = scene.active_components::<LocalizationAssetTable>().next() {
        return table.locale_chain_for(selection);
    }
    selection.map_or_else(Vec::new, selector_locale_chain)
}

#[cfg_attr(not(test), allow(dead_code))]
fn push_declared_locale<'a>(declared: &[&'a str], preference: &mut Vec<&'a str>, tag: &str) {
    let Some(locale) = declared
        .iter()
        .copied()
        .find(|locale| same_locale(locale, tag))
    else {
        return;
    };
    if !preference.iter().any(|seen| same_locale(seen, locale)) {
        preference.push(locale);
    }
}

#[cfg_attr(not(test), allow(dead_code))]
fn scene_locale_match_preference(scene: &SceneGraph) -> Vec<&str> {
    let selected_table = selected_localization_table(scene).ok().flatten();
    let asset_table = scene
        .active_components::<LocalizationAssetTable>()
        .next()
        .map(|(_, table)| table);
    let mut declared: Vec<&str> = Vec::new();
    for locales in selected_table
        .map(|table| table.locales.as_slice())
        .into_iter()
        .chain(asset_table.map(|table| table.locales.as_slice()))
    {
        for locale in locales {
            if !declared.iter().any(|seen| same_locale(seen, locale)) {
                declared.push(locale);
            }
        }
    }
    let mut preference: Vec<&str> = Vec::with_capacity(declared.len());
    if let Some((_, selection)) = scene.active_components::<LocalizationLocale>().next() {
        push_declared_locale(&declared, &mut preference, &selection.locale);
        for fallback in &selection.fallback_locales {
            push_declared_locale(&declared, &mut preference, fallback);
        }
    }
    if let Some(table) = selected_table {
        if let Some(fallback) = table.fallback_locale.as_deref() {
            push_declared_locale(&declared, &mut preference, fallback);
        }
        push_declared_locale(&declared, &mut preference, &table.default_locale);
    }
    if let Some(table) = asset_table {
        if let Some(fallback) = table.fallback_locale.as_deref() {
            push_declared_locale(&declared, &mut preference, fallback);
        }
        push_declared_locale(&declared, &mut preference, &table.default_locale);
    }
    for locale in &declared {
        push_declared_locale(&declared, &mut preference, locale);
    }
    preference
}

#[cfg_attr(not(test), allow(dead_code))]
fn locale_match_candidates(tag: &str) -> Vec<&str> {
    let mut candidates = Vec::new();
    let mut end = tag.len();
    loop {
        candidates.push(&tag[..end]);
        match tag[..end].rfind('-') {
            Some(index) if index > 0 => end = index,
            _ => break,
        }
    }
    candidates
}

/// Matches a host-requested BCP 47-like tag against the scene's localization
/// tables without mutating the scene.
///
/// The requested tag is compared case-insensitively. The full tag is tried
/// first, then progressively shorter hyphen-delimited prefixes (for example
/// `zh-Hans-CN`, `zh-Hans`, `zh`), so an exact match in the selected text
/// table or the active asset table wins over a shorter primary-subtag match.
/// Within one candidate the scene's preference order is used: the active
/// [`LocalizationLocale`] `locale`, its `fallback_locales`, the selected text
/// table's legacy `fallback_locale` and `default_locale`, the asset table's
/// fallback and default, then the remaining declared locales in table order.
/// Only locales declared by the selected text table (see
/// [`LocalizationLocale::table`]) or by the active asset table are candidates;
/// locales declared only by an unselected named text table do not match. The
/// result is normalized to the declared table spelling (the selected text
/// table's spelling wins when both tables declare the same tag).
///
/// A malformed, oversized or unmatched tag returns `Ok(None)` without changing
/// the scene. A scene without an active localization table also returns
/// `Ok(None)`. Leading and trailing whitespace is ignored.
///
/// # Errors
/// Rejects malformed or conflicting localization metadata in the scene.
#[cfg_attr(not(test), allow(dead_code))]
pub fn match_scene_locale(
    scene: &SceneGraph,
    requested_tag: &str,
) -> Result<Option<String>, GameplayError> {
    validate_localization_metadata(scene)?;
    let requested = requested_tag.trim();
    if !valid_locale(requested) {
        return Ok(None);
    }
    let preference = scene_locale_match_preference(scene);
    if preference.is_empty() {
        return Ok(None);
    }
    for candidate in locale_match_candidates(requested) {
        if let Some(locale) = preference
            .iter()
            .copied()
            .find(|locale| same_locale(locale, candidate))
        {
            return Ok(Some(locale.to_owned()));
        }
    }
    Ok(None)
}

/// Switches the scene to the locale matched by a host-requested tag.
///
/// Runs [`match_scene_locale`] and, when a table locale matches, calls
/// [`switch_scene_locale`] with the normalized table spelling. On no match the
/// scene is left untouched and `Ok(None)` is returned. Existing
/// `fallback_locales`, `pseudo` and `table` are preserved, except an entry
/// equal to the newly selected locale is removed to keep the selector valid.
///
/// # Errors
/// Rejects malformed or conflicting localization metadata, and a full scene
/// graph when a new selector must be added.
#[cfg_attr(not(test), allow(dead_code))]
pub fn switch_scene_locale_for_tag(
    scene: &mut SceneGraph,
    requested_tag: &str,
) -> Result<Option<String>, GameplayError> {
    let Some(locale) = match_scene_locale(scene, requested_tag)? else {
        return Ok(None);
    };
    switch_scene_locale(scene, &locale)?;
    Ok(Some(locale))
}

/// Switches a loaded scene to the locale matched by a host-requested tag and
/// gives a selector node created by the switch a durable identity.
///
/// [`switch_scene_locale_for_tag`] spawns a new active [`LocalizationLocale`]
/// node when the scene only uses the table default. That node has no
/// authoring identity, so [`LoadedScene::capture`] and checkpoints would
/// reject it as an unmapped live object. This helper assigns it the first free
/// deterministic `runtime-locale-NNNNNN` identity, following the
/// runtime-decal/runtime-nav-obstacle convention; an existing selector is left
/// untouched. No match returns `Ok(None)` without changing the scene.
///
/// # Errors
/// Rejects malformed localization metadata, a full scene graph, an exhausted
/// runtime locale identity range and identity admission failures.
#[cfg_attr(not(test), allow(dead_code))]
pub fn switch_loaded_scene_locale_for_tag(
    loaded: &mut LoadedScene,
    requested_tag: &str,
) -> Result<Option<String>, GameplayError> {
    let Some(locale) = switch_scene_locale_for_tag(&mut loaded.graph, requested_tag)? else {
        return Ok(None);
    };
    adopt_locale_selector_identity(loaded)?;
    Ok(Some(locale))
}

/// Validates all localization metadata in `scene`.
///
/// Structural rules apply to active and inactive authored components, and
/// same-owner companion requirements apply to every authored component. At
/// most one asset table and one locale selection may be active. Multiple text
/// tables may be active only when every active table has a unique `name` and
/// the active [`LocalizationLocale`] sets `table` to one of those names; a
/// lone active table is selected when `table` is omitted, preserving legacy
/// behavior. Inactive tables never participate in lookup. Asset tables are
/// always single and scene-wide: `table` never selects them.
///
/// # Errors
/// Rejects malformed tables, locale selections, localized text, image, font or
/// audio-clip descriptors, missing same-owner companions or conflicting active
/// owners.
#[expect(
    clippy::too_many_lines,
    reason = "one validation pass covers text, asset and UI companion localization metadata"
)]
pub fn validate_localization_metadata(scene: &SceneGraph) -> Result<(), GameplayError> {
    if scene
        .components::<LocalizationTable>()
        .any(|(_, table)| !table.valid())
    {
        return Err("invalid game.localization-table.v1 descriptor".into());
    }
    if scene
        .components::<LocalizationAssetTable>()
        .any(|(_, table)| !table.valid())
    {
        return Err("invalid game.localization-asset-table.v1 descriptor".into());
    }
    if scene
        .active_components::<LocalizationAssetTable>()
        .take(2)
        .count()
        > 1
    {
        return Err("multiple active game.localization-asset-table.v1 descriptors".into());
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
    // Resolve the active text-table selection after both sides are validated:
    // this rejects unnamed or duplicate active names, an ambiguous multi-table
    // scene and a selector `table` that names no active table.
    selected_localization_table(scene)?;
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
    for (owner, localized) in scene.components::<UiLocalizedImage>() {
        if !localized.valid() {
            return Err("invalid game.ui-localized-image.v1 descriptor".into());
        }
        if scene.component::<UiImage>(owner)?.is_none()
            && scene.component::<UiSpriteImage>(owner)?.is_none()
        {
            return Err(
                "game.ui-localized-image.v1 requires a same-owner game.ui-image.v1 or game.ui-sprite-image.v1"
                    .into(),
            );
        }
        if scene.component::<UiElement>(owner)?.is_none() {
            return Err(
                "game.ui-localized-image.v1 requires a same-owner game.ui-element.v1".into(),
            );
        }
    }
    for (owner, localized) in scene.components::<UiLocalizedFont>() {
        if !localized.valid() {
            return Err("invalid game.ui-localized-font.v1 descriptor".into());
        }
        if scene.component::<UiElement>(owner)?.is_none() {
            return Err(
                "game.ui-localized-font.v1 requires a same-owner game.ui-element.v1".into(),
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
    for (owner, localized) in scene.components::<AudioLocalizedClip>() {
        if !localized.valid() {
            return Err("invalid game.audio-localized-clip.v1 descriptor".into());
        }
        if scene.component::<crate::AudioSource>(owner)?.is_none() {
            return Err(
                "game.audio-localized-clip.v1 requires a same-owner game.audio-source.v1".into(),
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
            ..Default::default()
        }
    }

    fn fallback_table() -> LocalizationTable {
        let mut table = table();
        table.entries[0]
            .translations
            .insert("ru".into(), "Привет, {name}!".into());
        table.entries[0]
            .translations
            .insert("zh-Hans".into(), "你好，{name}！".into());
        table.entries.extend([
            entry("ru_only", &[("ru", "Только русский")]),
            entry("ru_or_fr", &[("ru", "Русский"), ("fr", "Français")]),
            entry("ru_or_de", &[("ru", "Русский"), ("de", "Deutsch")]),
        ]);
        table
    }

    fn matching_table() -> LocalizationTable {
        LocalizationTable {
            default_locale: "en".into(),
            fallback_locale: Some("fr".into()),
            locales: [
                "en",
                "en-US",
                "fr",
                "fr-CA",
                "pt-BR",
                "pt",
                "ru",
                "zh-Hans",
                "zh-Hans-CN",
                "de",
            ]
            .into_iter()
            .map(str::to_owned)
            .collect(),
            entries: vec![
                entry("greeting", &[("en", "Hello"), ("ru", "Привет")]),
                entry("both", &[("en", "English"), ("fr", "French")]),
            ],
            ..Default::default()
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

    fn spawn_text_owner(scene: &mut SceneGraph, content: &str) -> NodeId {
        let owner = spawn_ui(scene);
        scene
            .component_mut::<UiElement>(owner)
            .unwrap()
            .unwrap()
            .text = Some(crate::UiText {
            font: "body".into(),
            content: content.into(),
            size: 18.0,
            color: [1.0; 4],
        });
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

    fn spawn_asset_table(scene: &mut SceneGraph, value: LocalizationAssetTable) -> NodeId {
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, value).unwrap();
        owner
    }

    fn spawn_image_owner(scene: &mut SceneGraph, texture: &str) -> NodeId {
        let owner = spawn_ui(scene);
        scene
            .insert_component(
                owner,
                UiImage {
                    texture: texture.into(),
                    ..UiImage::default()
                },
            )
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
            ..Default::default()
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
            ..Default::default()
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
            ..Default::default()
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
    fn asset_table_validation_reuses_locale_rules_and_asset_key_bounds() {
        let good = asset_table();
        assert!(good.valid());
        assert_eq!(good.locale_chain(Some("en")), vec!["en", "fr"]);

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
        invalid.entries[0].key = "bad\nkey".into();
        assert!(!invalid.valid());
        let mut invalid = good.clone();
        invalid.entries[0].translations.clear();
        assert!(!invalid.valid());
        let mut invalid = good.clone();
        invalid.entries[0]
            .translations
            .insert("es".into(), "ui/es".into());
        assert!(!invalid.valid());
        let mut invalid = good.clone();
        invalid.entries[0]
            .translations
            .insert("EN".into(), "ui/dup".into());
        assert!(!invalid.valid());
        let mut invalid = good.clone();
        invalid.entries[0]
            .translations
            .insert("de".into(), String::new());
        assert!(!invalid.valid());
        let mut invalid = good.clone();
        invalid.entries[0]
            .translations
            .insert("de".into(), "bad\0texture".into());
        assert!(!invalid.valid());
        let mut invalid = good.clone();
        invalid.entries[0].translations.insert(
            "de".into(),
            "x".repeat(MAX_LOCALIZATION_ASSET_KEY_BYTES + 1),
        );
        assert!(!invalid.valid());

        let mut longest = good.clone();
        longest.entries[0].translations.insert(
            "de".into(),
            "ui/".to_owned() + &"x".repeat(MAX_LOCALIZATION_ASSET_KEY_BYTES - 3),
        );
        assert!(longest.valid());
        let mut path_key = good.clone();
        path_key.entries[0]
            .translations
            .insert("de".into(), "textures/ui/hero@2x.png".into());
        assert!(path_key.valid());
        assert_eq!(
            MAX_LOCALIZATION_ASSET_KEY_BYTES,
            crate::ui_scene::MAX_UI_IMAGE_TEXTURE_KEY_BYTES
        );
        assert_eq!(MAX_LOCALIZATION_ASSET_KEY_BYTES, 1024);

        let mut no_fallback = asset_table();
        no_fallback.fallback_locale = None;
        assert!(no_fallback.valid());
        let mut equal_fallback = asset_table();
        equal_fallback.fallback_locale = Some("en".into());
        assert!(equal_fallback.valid());
        assert_eq!(equal_fallback.locale_chain(Some("en")), vec!["en"]);
    }

    #[test]
    fn asset_table_validation_enforces_shared_entry_locale_translation_and_byte_budgets() {
        let mut full = LocalizationAssetTable {
            default_locale: "en".into(),
            fallback_locale: None,
            locales: vec!["en".into()],
            entries: (0..MAX_LOCALIZATION_ENTRIES)
                .map(|index| asset_entry(&format!("key-{index}"), &[("en", "ui/x")]))
                .collect(),
        };
        assert!(full.valid());
        full.entries
            .push(asset_entry("one-too-many", &[("en", "ui/x")]));
        assert!(!full.valid());

        let locales: Vec<String> = (0..=MAX_LOCALIZATION_LOCALES)
            .map(|index| {
                let first = b'a' + (index / 26) as u8;
                let second = b'a' + (index % 26) as u8;
                format!("en-{}{}", char::from(first), char::from(second))
            })
            .collect();
        let mut too_many_locales = asset_table();
        too_many_locales.locales = locales;
        too_many_locales.default_locale = too_many_locales.locales[0].clone();
        too_many_locales.fallback_locale = None;
        assert!(!too_many_locales.valid());

        let mut too_many_translations = LocalizationAssetTable {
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
                    asset_entry(
                        &format!("key-{index}"),
                        &[
                            ("en", "ui/a"),
                            ("fr", "ui/a"),
                            ("de", "ui/a"),
                            ("ja", "ui/a"),
                            ("ar", "ui/a"),
                        ],
                    )
                })
                .collect(),
        };
        assert!(!too_many_translations.valid());
        too_many_translations.entries.truncate(1);
        too_many_translations.entries[0]
            .translations
            .insert("ar".into(), "x".repeat(MAX_LOCALIZATION_ASSET_KEY_BYTES));
        assert!(too_many_translations.valid());

        let mut bytes = LocalizationAssetTable {
            default_locale: "en".into(),
            fallback_locale: None,
            locales: vec!["en".into()],
            entries: (0..1024)
                .map(|index| {
                    asset_entry(
                        &format!("key-{index}"),
                        &[("en", "x".repeat(MAX_LOCALIZATION_ASSET_KEY_BYTES).as_str())],
                    )
                })
                .collect(),
        };
        assert!(bytes.valid());
        bytes.entries.push(asset_entry(
            "one-too-many-bytes",
            &[("en", "x".repeat(MAX_LOCALIZATION_ASSET_KEY_BYTES).as_str())],
        ));
        assert!(!bytes.valid());
    }

    #[test]
    fn asset_table_lookup_matches_text_table_fallback_chain() {
        let table = asset_table();
        assert_eq!(table.locale_chain(Some("de")), vec!["de", "fr", "en"]);
        assert_eq!(table.locale_chain(Some("fr")), vec!["fr", "en"]);
        assert_eq!(table.locale_chain(Some("en")), vec!["en", "fr"]);
        assert_eq!(table.locale_chain(None), vec!["en", "fr"]);
        assert_eq!(table.locale_chain(Some("es")), vec!["es", "fr", "en"]);
        assert_eq!(table.locale_chain(Some("DE")), vec!["DE", "fr", "en"]);
        assert_eq!(
            table.resolve_in_locale("hero", Some("de")),
            Some(("ui/hero-de", "de"))
        );
        assert_eq!(
            table.resolve_in_locale("hero", Some("fr")),
            Some(("ui/hero-fr", "fr"))
        );
        assert_eq!(
            table.resolve_in_locale("both", Some("de")),
            Some(("ui/both-fr", "fr"))
        );
        assert_eq!(
            table.resolve_in_locale("default_only", Some("de")),
            Some(("ui/default-only", "en"))
        );
        assert_eq!(
            table.resolve_in_locale("fallback_only", Some("de")),
            Some(("ui/fallback-only", "fr"))
        );
        assert_eq!(
            table.resolve_in_locale("both", None),
            Some(("ui/both-en", "en"))
        );
        assert_eq!(table.resolve_in_locale("ja_only", Some("de")), None);
        assert_eq!(table.resolve_in_locale("missing", Some("de")), None);
        assert_eq!(
            table.resolve_in_locale("hero", Some("DE")),
            Some(("ui/hero-de", "de"))
        );
        assert_eq!(table.resolve("hero", Some("de")), Some("ui/hero-de"));

        let no_fallback = LocalizationAssetTable {
            fallback_locale: None,
            ..asset_table()
        };
        assert_eq!(no_fallback.locale_chain(Some("de")), vec!["de", "en"]);
        assert_eq!(no_fallback.resolve("fallback_only", Some("de")), None);

        let cyclic = LocalizationAssetTable {
            fallback_locale: Some("en".into()),
            ..asset_table()
        };
        assert_eq!(cyclic.locale_chain(Some("en")), vec!["en"]);
        assert_eq!(cyclic.locale_chain(None), vec!["en"]);
    }

    #[test]
    fn asset_table_serde_defaults_unknown_fields_and_ui_localized_image_shape() {
        assert_eq!(
            LOCALIZATION_ASSET_TABLE_SCHEMA,
            "game.localization-asset-table.v1"
        );
        assert_eq!(UI_LOCALIZED_IMAGE_SCHEMA, "game.ui-localized-image.v1");

        let minimal = json!({
            "default_locale": "en",
            "locales": ["en", "fr"],
            "entries": [{
                "key": "hero",
                "translations": {"en": "ui/hero-en", "fr": "ui/hero-fr"}
            }]
        });
        let table: LocalizationAssetTable = serde_json::from_value(minimal.clone()).unwrap();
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
        assert!(serde_json::from_value::<LocalizationAssetTable>(with_unknown).is_err());
        let mut missing_translations = minimal;
        missing_translations["entries"][0]
            .as_object_mut()
            .unwrap()
            .remove("translations");
        assert!(serde_json::from_value::<LocalizationAssetTable>(missing_translations).is_err());

        let localized = serde_json::from_value::<UiLocalizedImage>(json!({"key": "hero"})).unwrap();
        assert!(localized.valid());
        assert_eq!(
            serde_json::to_value(&localized).unwrap(),
            json!({"key": "hero"})
        );
        assert!(
            serde_json::from_value::<UiLocalizedImage>(json!({"key": "hero", "extra": 1})).is_err()
        );
        assert!(serde_json::from_value::<UiLocalizedImage>(json!({})).is_err());
        let mut bad = UiLocalizedImage { key: String::new() };
        assert!(!bad.valid());
        bad.key = "k".repeat(MAX_LOCALIZATION_KEY_BYTES);
        assert!(bad.valid());
        bad.key = "k".repeat(MAX_LOCALIZATION_KEY_BYTES + 1);
        assert!(!bad.valid());
        bad.key = "bad\nkey".into();
        assert!(!bad.valid());
        bad.key = "  ".into();
        assert!(!bad.valid());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one scene covers asset table conflicts, orphans, inactive tables and key bounds"
    )]
    fn validation_rejects_conflicting_asset_tables_and_orphan_localized_images() {
        let mut scene = SceneGraph::new(8);
        let table_owner = spawn_asset_table(&mut scene, asset_table());
        let owner = spawn_image_owner(&mut scene, "ui/authored");
        scene
            .insert_component(owner, UiLocalizedImage { key: "hero".into() })
            .unwrap();
        validate_localization_metadata(&scene).unwrap();
        assert_eq!(
            extract_scene_ui(&scene, [800.0, 600.0], 8)
                .unwrap()
                .elements[0]
                .image
                .as_ref()
                .unwrap()
                .texture,
            "ui/hero-en"
        );

        let second = spawn_asset_table(&mut scene, asset_table());
        let error = validate_localization_metadata(&scene).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("multiple active game.localization-asset-table.v1")
        );
        assert!(extract_scene_ui(&scene, [800.0, 600.0], 8).is_err());
        scene.set_active(second, false).unwrap();
        validate_localization_metadata(&scene).unwrap();

        let mut invalid_table = asset_table();
        invalid_table.entries[0]
            .translations
            .insert("en".into(), String::new());
        let invalid_owner = spawn_asset_table(&mut scene, invalid_table);
        scene.set_active(invalid_owner, false).unwrap();
        assert!(validate_localization_metadata(&scene).is_err());
        scene
            .remove_component::<LocalizationAssetTable>(invalid_owner)
            .unwrap()
            .unwrap();
        validate_localization_metadata(&scene).unwrap();

        let orphan_image = spawn_ui(&mut scene);
        scene
            .insert_component(orphan_image, UiLocalizedImage { key: "hero".into() })
            .unwrap();
        let error = validate_localization_metadata(&scene).unwrap_err();
        assert!(error.to_string().contains("same-owner game.ui-image.v1"));
        assert!(
            extract_scene_ui(&scene, [800.0, 600.0], 8)
                .unwrap_err()
                .to_string()
                .contains("same-owner game.ui-image.v1")
        );
        scene
            .insert_component(
                orphan_image,
                UiImage {
                    texture: "ui/orphan".into(),
                    ..UiImage::default()
                },
            )
            .unwrap();
        validate_localization_metadata(&scene).unwrap();

        let orphan_element = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                orphan_element,
                UiImage {
                    texture: "ui/orphan".into(),
                    ..UiImage::default()
                },
            )
            .unwrap();
        scene
            .insert_component(orphan_element, UiLocalizedImage { key: "hero".into() })
            .unwrap();
        let error = validate_localization_metadata(&scene).unwrap_err();
        assert!(error.to_string().contains("same-owner game.ui-element.v1"));
        scene
            .insert_component(orphan_element, crate::ui_scene::tests::element(None))
            .unwrap();
        validate_localization_metadata(&scene).unwrap();

        for key in [
            String::new(),
            "  ".to_owned(),
            "k".repeat(MAX_LOCALIZATION_KEY_BYTES + 1),
            "bad\nkey".to_owned(),
        ] {
            scene
                .component_mut::<UiLocalizedImage>(owner)
                .unwrap()
                .unwrap()
                .key = key;
            let error = validate_localization_metadata(&scene).unwrap_err();
            assert!(
                error
                    .to_string()
                    .contains("invalid game.ui-localized-image.v1")
            );
            assert!(extract_scene_ui(&scene, [800.0, 600.0], 8).is_err());
        }
        scene
            .component_mut::<UiLocalizedImage>(owner)
            .unwrap()
            .unwrap()
            .key = "hero".into();
        validate_localization_metadata(&scene).unwrap();

        let mut inactive_bad = asset_table();
        inactive_bad.entries[0]
            .translations
            .insert("en".into(), "bad\0key".into());
        let inactive_owner = spawn_asset_table(&mut scene, inactive_bad);
        scene.set_active(inactive_owner, false).unwrap();
        assert!(validate_localization_metadata(&scene).is_err());
        scene
            .remove_component::<LocalizationAssetTable>(inactive_owner)
            .unwrap()
            .unwrap();
        validate_localization_metadata(&scene).unwrap();

        scene.set_active(table_owner, false).unwrap();
        validate_localization_metadata(&scene).unwrap();
    }

    #[test]
    fn shared_gameplay_validation_reaches_asset_localization() {
        let mut scene = SceneGraph::new(4);
        spawn_asset_table(&mut scene, asset_table());
        let owner = spawn_image_owner(&mut scene, "ui/authored");
        scene
            .insert_component(owner, UiLocalizedImage { key: "hero".into() })
            .unwrap();
        crate::validate_game_descriptors(&scene, 8).unwrap();
        scene
            .component_mut::<UiLocalizedImage>(owner)
            .unwrap()
            .unwrap()
            .key
            .clear();
        assert!(crate::validate_game_descriptors(&scene, 8).is_err());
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
                    locale: locale.into(),
                    fallback_locales: Vec::new(),
                    ..Default::default()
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
                    locale: locale.into(),
                    fallback_locales: Vec::new(),
                    ..Default::default()
                }
                .valid(),
                "{locale}"
            );
        }
        assert!(
            !LocalizationLocale {
                locale: "e".repeat(MAX_LOCALIZATION_LOCALE_BYTES + 1),
                fallback_locales: Vec::new(),
                ..Default::default()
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
    fn locale_fallback_chain_orders_selected_fallbacks_legacy_and_default() {
        let table = fallback_table();
        let selection = LocalizationLocale {
            locale: "de".into(),
            fallback_locales: vec!["ru".into()],
            ..Default::default()
        };
        assert!(selection.valid());
        assert_eq!(
            table.locale_chain_for(Some(&selection)),
            vec!["de", "ru", "fr", "en"]
        );
        assert_eq!(
            table.resolve_in_locale_for("ru_or_fr", Some(&selection)),
            Some(("Русский", "ru"))
        );
        assert_eq!(
            table.resolve_for("ru_or_fr", Some(&selection)),
            Some("Русский")
        );
        let ru_fallback = LocalizationLocale {
            locale: "es".into(),
            fallback_locales: vec!["ru".into()],
            ..Default::default()
        };
        assert_eq!(
            table.format_localized_for(
                "greeting",
                Some(&ru_fallback),
                &format_args(&[("name", "Ada")])
            ),
            Some("Привет, Ada!".to_owned())
        );

        // A fallback missing from the table stays in the chain and is skipped
        // by lookup; legacy fallback and default still apply afterwards.
        let missing = LocalizationLocale {
            locale: "de".into(),
            fallback_locales: vec!["es".into(), "ru".into()],
            ..Default::default()
        };
        assert!(missing.valid());
        assert_eq!(
            table.locale_chain_for(Some(&missing)),
            vec!["de", "es", "ru", "fr", "en"]
        );
        assert_eq!(
            table.resolve_for("ru_or_fr", Some(&missing)),
            Some("Русский")
        );
        assert_eq!(
            table.resolve_for("fallback_only", Some(&missing)),
            Some("Fallback only")
        );
        assert_eq!(
            table.resolve_for("default_only", Some(&missing)),
            Some("Default only")
        );

        // Authored fallback order is respected.
        let french_first = LocalizationLocale {
            locale: "de".into(),
            fallback_locales: vec!["fr".into(), "ru".into()],
            ..Default::default()
        };
        assert_eq!(
            table.resolve_for("ru_or_fr", Some(&french_first)),
            Some("Français")
        );
        assert_eq!(
            table.resolve_for("ru_only", Some(&french_first)),
            Some("Только русский")
        );

        // A selector without fallback_locales reproduces the legacy chain.
        let plain = LocalizationLocale {
            locale: "de".into(),
            fallback_locales: Vec::new(),
            ..Default::default()
        };
        assert_eq!(table.locale_chain_for(Some(&plain)), vec!["de", "fr", "en"]);
        assert_eq!(
            table.resolve_for("fallback_only", Some(&plain)),
            Some("Fallback only")
        );
        assert_eq!(table.locale_chain_for(None), vec!["en", "fr"]);
        assert_eq!(table.locale_chain_for(None), table.locale_chain(None));

        // Chain entries are deduplicated case-insensitively in preference order.
        let repeated = LocalizationLocale {
            locale: "de".into(),
            fallback_locales: vec!["FR".into(), "ru".into(), "EN".into()],
            ..Default::default()
        };
        assert_eq!(
            table.locale_chain_for(Some(&repeated)),
            vec!["de", "FR", "ru", "EN"]
        );

        // The scene helper exposes the active text table's chain.
        let mut scene = SceneGraph::new(4);
        spawn_table(&mut scene, fallback_table());
        assert_eq!(scene_locale_chain(&scene), vec!["en", "fr"]);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, selection).unwrap();
        assert_eq!(scene_locale_chain(&scene), vec!["de", "ru", "fr", "en"]);
    }

    #[test]
    fn locale_fallback_locales_validate_serialize_and_respect_chain_caps() {
        let legacy_value = json!({"locale": "fr"});
        let legacy: LocalizationLocale = serde_json::from_value(legacy_value.clone()).unwrap();
        assert!(legacy.fallback_locales.is_empty());
        assert!(legacy.valid());
        assert_eq!(serde_json::to_value(&legacy).unwrap(), legacy_value);
        assert!(
            serde_json::from_value::<LocalizationLocale>(json!({
                "locale": "fr", "extra": true
            }))
            .is_err()
        );
        assert_eq!(
            serde_json::to_value(LocalizationLocale {
                locale: "fr".into(),
                fallback_locales: Vec::new(),
                ..Default::default()
            })
            .unwrap(),
            legacy_value
        );

        let extended_value = json!({"locale": "fr", "fallback_locales": ["en", "de"]});
        let extended: LocalizationLocale = serde_json::from_value(extended_value.clone()).unwrap();
        assert!(extended.valid());
        assert_eq!(
            extended.fallback_locales,
            vec!["en".to_owned(), "de".to_owned()]
        );
        assert_eq!(serde_json::to_value(&extended).unwrap(), extended_value);

        let mut invalid = extended.clone();
        invalid.fallback_locales.push("FR".into());
        assert!(!invalid.valid(), "fallback equal to selected locale");
        let mut invalid = extended.clone();
        invalid.fallback_locales.push("EN".into());
        assert!(!invalid.valid(), "duplicate fallback tag");
        let mut invalid = extended.clone();
        invalid.fallback_locales[0] = "en_US".into();
        assert!(!invalid.valid(), "malformed fallback tag");
        let mut invalid = extended.clone();
        invalid.fallback_locales[0] = "e".into();
        assert!(!invalid.valid(), "too-short fallback tag");

        assert_eq!(
            MAX_LOCALIZATION_LOCALE_CHAIN,
            MAX_LOCALIZATION_FALLBACK_LOCALES + 3
        );
        let fallback_tag = |index: usize| {
            format!(
                "fr-{}{}",
                char::from(b'a' + (index / 26) as u8),
                char::from(b'a' + (index % 26) as u8)
            )
        };
        let mut at_limit = LocalizationLocale {
            locale: "de".into(),
            fallback_locales: (0..MAX_LOCALIZATION_FALLBACK_LOCALES)
                .map(fallback_tag)
                .collect(),
            ..Default::default()
        };
        assert!(at_limit.valid());
        assert_eq!(
            fallback_table().locale_chain_for(Some(&at_limit)).len(),
            MAX_LOCALIZATION_LOCALE_CHAIN
        );
        at_limit
            .fallback_locales
            .push(fallback_tag(MAX_LOCALIZATION_FALLBACK_LOCALES));
        assert!(!at_limit.valid());

        let overfull = LocalizationLocale {
            locale: "de".into(),
            fallback_locales: (0..MAX_LOCALIZATION_FALLBACK_LOCALES + 4)
                .map(fallback_tag)
                .collect(),
            ..Default::default()
        };
        assert!(!overfull.valid());
        assert_eq!(
            fallback_table().locale_chain_for(Some(&overfull)).len(),
            MAX_LOCALIZATION_LOCALE_CHAIN
        );

        // Invalid fallback metadata rejects through the shared validator.
        let mut scene = SceneGraph::new(4);
        spawn_table(&mut scene, fallback_table());
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                LocalizationLocale {
                    locale: "de".into(),
                    fallback_locales: vec!["DE".into()],
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(validate_localization_metadata(&scene).is_err());
    }

    #[test]
    fn match_scene_locale_prefers_exact_then_shorter_prefixes_case_insensitively() {
        let mut scene = SceneGraph::new(4);
        spawn_table(&mut scene, matching_table());

        assert_eq!(
            match_scene_locale(&scene, "zh-hans-cn").unwrap(),
            Some("zh-Hans-CN".to_owned())
        );
        assert_eq!(
            match_scene_locale(&scene, "PT-br").unwrap(),
            Some("pt-BR".to_owned())
        );
        assert_eq!(
            match_scene_locale(&scene, "ru-RU").unwrap(),
            Some("ru".to_owned())
        );
        assert_eq!(
            match_scene_locale(&scene, "de-AT").unwrap(),
            Some("de".to_owned())
        );
        assert_eq!(
            match_scene_locale(&scene, "zh-Hans-SG").unwrap(),
            Some("zh-Hans".to_owned())
        );
        assert_eq!(
            match_scene_locale(&scene, "fr-CA").unwrap(),
            Some("fr-CA".to_owned())
        );
        assert_eq!(
            match_scene_locale(&scene, "fr-BE").unwrap(),
            Some("fr".to_owned())
        );
        assert_eq!(
            match_scene_locale(&scene, "en-GB").unwrap(),
            Some("en".to_owned())
        );
        assert_eq!(match_scene_locale(&scene, "es-MX").unwrap(), None);
        assert_eq!(match_scene_locale(&scene, "ja").unwrap(), None);
        assert_eq!(
            match_scene_locale(&scene, " en-US ").unwrap(),
            Some("en-US".to_owned())
        );
        let oversized = "e".repeat(MAX_LOCALIZATION_LOCALE_BYTES + 1);
        for garbage in [
            "",
            "not a locale",
            "en_US",
            "en_US.UTF-8",
            "e",
            "en--US",
            "en-",
            "x-private",
            oversized.as_str(),
        ] {
            assert_eq!(
                match_scene_locale(&scene, garbage).unwrap(),
                None,
                "{garbage:?}"
            );
        }
        // A match is a pure query: no selector is installed.
        assert_eq!(scene.active_components::<LocalizationLocale>().count(), 0);
        assert_eq!(scene_locale_chain(&scene), vec!["en", "fr"]);
    }

    #[test]
    fn match_scene_locale_uses_selector_chain_and_declared_table_union() {
        let mut scene = SceneGraph::new(4);
        spawn_table(&mut scene, matching_table());
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                LocalizationLocale {
                    locale: "pt".into(),
                    fallback_locales: vec!["pt-BR".into()],
                    ..Default::default()
                },
            )
            .unwrap();
        // Exact table match wins over a shorter match preferred by the chain.
        assert_eq!(
            match_scene_locale(&scene, "pt-BR").unwrap(),
            Some("pt-BR".to_owned())
        );
        assert_eq!(
            match_scene_locale(&scene, "pt-PT").unwrap(),
            Some("pt".to_owned())
        );
        assert_eq!(
            match_scene_locale(&scene, "pt").unwrap(),
            Some("pt".to_owned())
        );
        assert_eq!(
            scene
                .active_components::<LocalizationLocale>()
                .next()
                .unwrap()
                .1
                .locale,
            "pt"
        );

        // Locales declared only by the asset table join the declared set.
        spawn_asset_table(&mut scene, asset_table());
        assert_eq!(
            match_scene_locale(&scene, "ja-JP").unwrap(),
            Some("ja".to_owned())
        );
        assert_eq!(
            match_scene_locale(&scene, "fr-CA").unwrap(),
            Some("fr-CA".to_owned())
        );

        let mut asset_only = SceneGraph::new(4);
        spawn_asset_table(&mut asset_only, asset_table());
        assert_eq!(
            match_scene_locale(&asset_only, "ja-JP").unwrap(),
            Some("ja".to_owned())
        );
        assert_eq!(
            match_scene_locale(&asset_only, "de-AT").unwrap(),
            Some("de".to_owned())
        );
        let empty = SceneGraph::new(4);
        assert_eq!(match_scene_locale(&empty, "en").unwrap(), None);

        // Malformed/conflicting metadata still reports through the shared
        // validator instead of silently matching.
        let mut conflicting = SceneGraph::new(4);
        spawn_table(&mut conflicting, matching_table());
        spawn_table(&mut conflicting, matching_table());
        assert!(match_scene_locale(&conflicting, "ru").is_err());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one scene covers matched, normalized, preserved-fallback and no-op switch cases"
    )]
    fn switch_scene_locale_for_tag_switches_normalized_locale_and_noops_on_miss() {
        let mut scene = SceneGraph::new(8);
        spawn_table(&mut scene, fallback_table());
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
        let text = |scene: &SceneGraph| {
            extract_scene_ui(scene, [800.0, 600.0], 8).unwrap().elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content
                .clone()
        };

        // A miss on an unselected scene is a no-op, not an error.
        assert_eq!(
            switch_scene_locale_for_tag(&mut scene, "es-MX").unwrap(),
            None
        );
        assert_eq!(scene.active_components::<LocalizationLocale>().count(), 0);
        assert_eq!(text(&scene), "Hello, Ada!");

        assert_eq!(
            switch_scene_locale_for_tag(&mut scene, "RU-ru").unwrap(),
            Some("ru".to_owned())
        );
        assert_eq!(scene.active_components::<LocalizationLocale>().count(), 1);
        assert_eq!(text(&scene), "Привет, Ada!");
        let (owner, selector) = scene
            .active_components::<LocalizationLocale>()
            .next()
            .unwrap();
        assert_eq!(selector.locale, "ru");
        assert!(selector.fallback_locales.is_empty());

        // Normalizes to the table spelling and preserves other fallbacks while
        // dropping a fallback that duplicates the newly selected locale.
        scene
            .component_mut::<LocalizationLocale>(owner)
            .unwrap()
            .unwrap()
            .fallback_locales = vec!["de".into(), "fr".into()];
        assert_eq!(
            switch_scene_locale_for_tag(&mut scene, "de-AT").unwrap(),
            Some("de".to_owned())
        );
        let selector = scene
            .active_components::<LocalizationLocale>()
            .next()
            .unwrap()
            .1;
        assert_eq!(selector.locale, "de");
        assert_eq!(selector.fallback_locales, vec!["fr".to_owned()]);
        assert_eq!(text(&scene), "Hallo, Ada!");

        assert_eq!(
            switch_scene_locale_for_tag(&mut scene, "zh-hans-cn").unwrap(),
            Some("zh-Hans".to_owned())
        );
        let selector = scene
            .active_components::<LocalizationLocale>()
            .next()
            .unwrap()
            .1;
        assert_eq!(selector.locale, "zh-Hans");
        assert_eq!(selector.fallback_locales, vec!["fr".to_owned()]);
        assert_eq!(text(&scene), "你好，Ada！");

        // A later miss and garbage leave the selection and snapshot untouched.
        for requested in ["es-MX", "not a locale"] {
            assert_eq!(
                switch_scene_locale_for_tag(&mut scene, requested).unwrap(),
                None
            );
            let selector = scene
                .active_components::<LocalizationLocale>()
                .next()
                .unwrap()
                .1;
            assert_eq!(selector.locale, "zh-Hans");
            assert_eq!(selector.fallback_locales, vec!["fr".to_owned()]);
            assert_eq!(text(&scene), "你好，Ada！");
        }

        // A requested region reaches the default locale through a prefix match.
        assert_eq!(
            switch_scene_locale_for_tag(&mut scene, "en-US").unwrap(),
            Some("en".to_owned())
        );
        assert_eq!(text(&scene), "Hello, Ada!");
        assert_eq!(
            switch_scene_locale_for_tag(&mut scene, "fr-CA").unwrap(),
            Some("fr".to_owned())
        );
        let selector = scene
            .active_components::<LocalizationLocale>()
            .next()
            .unwrap()
            .1;
        assert_eq!(selector.locale, "fr");
        assert!(selector.fallback_locales.is_empty());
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
                    fallback_locales: Vec::new(),
                    ..Default::default()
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
                    fallback_locales: Vec::new(),
                    ..Default::default()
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

    fn ordinal(template: &str, locale: &str, n: &str) -> String {
        format_localized_text_for_locale(template, &format_args(&[("n", n)]), Some(locale))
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

        // Region subtags use the language's rules; `ja` is other-only per
        // CLDR, and languages without an explicit rule still fall back to the
        // generic one/other rule.
        assert_eq!(plural(categories, Some("RU-ru"), "22"), "few");
        assert_eq!(plural(categories, Some("ja"), "2"), "other");
        assert_eq!(plural(categories, Some("ja"), "1"), "other");
        assert_eq!(plural(categories, Some("tlh"), "1"), "one");
        assert_eq!(plural(categories, Some("tlh"), "2"), "other");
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
    fn plural_directive_covers_expanded_cldr_language_families() {
        let categories = "{count:plural,zero=zero|one=one|two=two|few=few|many=many|other=other}";
        for (locale, count, expected) in [
            ("fr", "0", "one"),
            ("fr", "2", "other"),
            ("fr", "1000000", "many"),
            ("es", "1", "one"),
            ("it", "1", "one"),
            ("pt", "0", "one"),
            ("pt-BR", "1", "one"),
            ("pt-PT", "0", "other"),
            ("pt-PT", "1", "one"),
            ("nl", "1", "one"),
            ("sv", "1", "one"),
            ("da", "1", "one"),
            ("no", "1", "one"),
            ("nb", "1", "one"),
            ("nn", "1", "one"),
            ("fi", "1", "one"),
            ("et", "1", "one"),
            ("hu", "1", "one"),
            ("tr", "1", "one"),
            ("el", "1", "one"),
            ("he", "2", "two"),
            ("hi", "0", "one"),
            ("vi", "0", "other"),
            ("vi", "1", "other"),
            ("id", "1", "other"),
            ("ms", "1", "other"),
            ("ja", "1", "other"),
            ("zh", "1", "other"),
            ("ko", "1", "other"),
            ("th", "1", "other"),
            ("fa", "0", "one"),
            ("ro", "0", "few"),
            ("ro", "101", "few"),
            ("ro", "20", "other"),
            ("bg", "1", "one"),
            ("hr", "2", "few"),
            ("sr", "22", "few"),
            ("bs", "21", "one"),
            ("lt", "1", "one"),
            ("lt", "2", "few"),
            ("lv", "11", "zero"),
            ("lv", "21", "one"),
            ("sl", "2", "two"),
            ("sl", "3", "few"),
            ("cy", "6", "many"),
            ("cy", "0", "zero"),
            // Unknown languages keep the generic one/other fallback.
            ("tlh", "1", "one"),
            ("tlh", "0", "other"),
        ] {
            assert_eq!(
                plural(categories, Some(locale), count),
                expected,
                "{locale} {count}"
            );
        }
    }

    #[test]
    fn plural_directive_decimal_operands_use_authored_digits() {
        let categories = "{count:plural,zero=zero|one=one|two=two|few=few|many=many|other=other}";
        for (locale, count, expected) in [
            ("en", "1.0", "other"),
            ("en", "1", "one"),
            ("fr", "1.5", "one"),
            ("it", "1.0", "other"),
            ("pt", "0.5", "one"),
            ("pt-PT", "0.5", "other"),
            ("da", "0.5", "one"),
            ("da", "0.0", "other"),
            ("he", "0.5", "one"),
            ("he", "1.0", "other"),
            ("ro", "1.0", "few"),
            ("ro", "1", "one"),
            ("hr", "1.1", "one"),
            ("hr", "1.2", "few"),
            ("hr", "1.11", "other"),
            ("lt", "1.5", "many"),
            ("lv", "1.11", "zero"),
            ("lv", "1.1", "one"),
            ("sl", "1.5", "few"),
            ("cs", "1.5", "many"),
        ] {
            assert_eq!(
                plural(categories, Some(locale), count),
                expected,
                "{locale} {count}"
            );
        }
        // Scientific notation without an authored decimal part still derives
        // fraction operands from the numeric value.
        assert_eq!(plural(categories, Some("en"), "1e-3"), "other");
        assert_eq!(plural(categories, Some("lt"), "1e-3"), "many");
    }

    #[test]
    fn ordinal_directive_matches_cldr_rules_and_aliases() {
        let categories = "{n:ordinal,zero=zero|one=one|two=two|few=few|many=many|other=other}";
        for (locale, n, expected) in [
            ("en", "1", "one"),
            ("en", "2", "two"),
            ("en", "3", "few"),
            ("en", "4", "other"),
            ("en", "11", "other"),
            ("en", "12", "other"),
            ("en", "13", "other"),
            ("en", "21", "one"),
            ("en", "101", "one"),
            ("en", "111", "other"),
            ("fr", "1", "one"),
            ("fr", "2", "other"),
            ("es", "1", "other"),
            ("es", "3", "other"),
            ("it", "8", "many"),
            ("sv", "2", "one"),
            ("sv", "11", "other"),
            ("hu", "5", "one"),
            ("hi", "2", "two"),
            ("ms", "1", "one"),
            ("vi", "1", "one"),
            ("ro", "1", "one"),
            ("bg", "3", "other"),
            ("uk", "23", "few"),
            ("be", "3", "few"),
            ("cy", "0", "zero"),
            ("cy", "6", "many"),
            ("ru", "1", "other"),
            ("tlh", "1", "other"),
        ] {
            assert_eq!(
                ordinal(categories, locale, n),
                expected,
                "ordinal {locale} {n}"
            );
        }

        let suffixes = "{n:ordinal,one={n}st|two={n}nd|few={n}rd|other={n}th}";
        for (n, expected) in [
            ("1", "1st"),
            ("2", "2nd"),
            ("3", "3rd"),
            ("4", "4th"),
            ("11", "11th"),
            ("12", "12th"),
            ("13", "13th"),
            ("21", "21st"),
            ("22", "22nd"),
            ("23", "23rd"),
            ("101", "101st"),
            ("111", "111th"),
        ] {
            assert_eq!(ordinal(suffixes, "en", n), expected, "suffix {n}");
        }

        let alias = "{n:selectordinal,one=one|two=two|few=few|other=other}";
        for (n, expected) in [
            ("1", "one"),
            ("2", "two"),
            ("3", "few"),
            ("4", "other"),
            ("21", "one"),
        ] {
            assert_eq!(ordinal(alias, "en", n), expected, "selectordinal {n}");
        }
        assert_eq!(
            ordinal("{n:selectordinal,zero=zero|other=other}", "cy", "0"),
            "zero"
        );
    }

    #[test]
    fn ordinal_directive_invalid_negative_and_decimal_arguments_fall_back() {
        let template = "{n:ordinal,one=one|two=two|few=few|other=other}";
        for invalid in ["word", "", "NaN", "inf", "-inf"] {
            assert_eq!(ordinal(template, "en", invalid), "other", "{invalid}");
        }
        assert_eq!(ordinal(template, "en", "-1"), "one");
        assert_eq!(ordinal(template, "en", "-2"), "two");
        assert_eq!(ordinal(template, "en", "-3"), "few");
        assert_eq!(ordinal(template, "en", "-4"), "other");
        assert_eq!(ordinal(template, "en", "-11"), "other");
        assert_eq!(ordinal(template, "en", "-21"), "one");
        assert_eq!(ordinal(template, "en", "1.0"), "one");
        assert_eq!(ordinal(template, "en", "1.5"), "other");
        assert_eq!(ordinal(template, "en", "2.0"), "two");
        assert_eq!(ordinal(template, "en", "3.0"), "few");
        assert_eq!(ordinal(template, "en", "11.0"), "other");
        assert_eq!(ordinal(template, "fr", "1.0"), "one");
        assert_eq!(ordinal(template, "fr", "1.5"), "other");
        assert_eq!(ordinal(template, "bg", "1.5"), "other");
        assert_eq!(ordinal(template, "es", "1.0"), "other");

        // A missing argument leaves the whole placeholder literal.
        assert_eq!(
            format_localized_text_for_locale(template, &BTreeMap::new(), Some("en")),
            template
        );
        // A missing selected category falls back to `other`, then to literal.
        assert_eq!(ordinal("{n:ordinal,other=other}", "en", "1"), "other");
        assert_eq!(
            ordinal("{n:ordinal,one=one}", "en", "2"),
            "{n:ordinal,one=one}"
        );
        assert_eq!(
            ordinal("{n:ordinal,one=one}", "en", "word"),
            "{n:ordinal,one=one}"
        );
        assert_eq!(
            ordinal("{n:ordinal,one=one|other=other}", "en", "word"),
            "other"
        );

        for malformed in [
            "{n:ordinal}",
            "{n:ordinal,}",
            "{n:ordinal,one}",
            "{n:ordinal,,|x}",
            "{n:ordinal,=x|other=y}",
            "{:ordinal,other=x}",
            "{n:ordinal,one=x",
            "{n:selectordinal,other=x",
        ] {
            assert_eq!(
                format_localized_text_for_locale(
                    malformed,
                    &format_args(&[("n", "1")]),
                    Some("en")
                ),
                malformed,
                "{malformed}"
            );
        }
    }

    #[test]
    fn nested_select_plural_and_ordinal_choices_work_together() {
        let template = "{gender:select,male={count:plural,one=His {n:ordinal,one={n}st|two={n}nd|few={n}rd|other={n}th} win|other=His {count} wins}|other={count:plural,one=Her {n:ordinal,one={n}st|other={n}th} prize|other=Her {count} prizes}}";
        for (arguments, expected) in [
            (
                format_args(&[("gender", "male"), ("count", "1"), ("n", "2")]),
                "His 2nd win",
            ),
            (
                format_args(&[("gender", "male"), ("count", "2"), ("n", "1")]),
                "His 2 wins",
            ),
            (
                format_args(&[("gender", "other"), ("count", "1"), ("n", "21")]),
                "Her 21st prize",
            ),
            (
                format_args(&[("gender", "other"), ("count", "3"), ("n", "4")]),
                "Her 3 prizes",
            ),
        ] {
            assert_eq!(
                format_localized_text_for_locale(template, &arguments, Some("en")),
                expected
            );
        }

        // The reverse nesting (plural inside an ordinal body) also resolves.
        let reverse = "{n:ordinal,one={count:plural,one=one apple|other={count} apples}|other={count:plural,one=other apple|other={count} apples}}";
        for (n, count, expected) in [
            ("1", "1", "one apple"),
            ("1", "2", "2 apples"),
            ("2", "1", "other apple"),
            ("2", "2", "2 apples"),
        ] {
            assert_eq!(
                format_localized_text_for_locale(
                    reverse,
                    &format_args(&[("n", n), ("count", count)]),
                    Some("en")
                ),
                expected,
                "{n} {count}"
            );
        }
    }

    #[test]
    fn ordinal_escapes_and_depth_limit_match_plural_rules() {
        for (n, expected) in [
            ("1", "{1}st"),
            ("2", "{2}th"),
            ("21", "{21}st"),
            ("22", "{22}th"),
        ] {
            assert_eq!(
                ordinal("{n:ordinal,one={{{n}}}st|other={{{n}}}th}", "en", n),
                expected,
                "{n}"
            );
        }
        assert_eq!(
            ordinal("{n:ordinal,one={{literal}}|other={{literal}}s}", "en", "1"),
            "{literal}"
        );

        let mut deep = String::new();
        for _ in 0..12 {
            deep.push_str("{n:ordinal,one=");
        }
        deep.push_str("leaf");
        for _ in 0..12 {
            deep.push('}');
        }
        let result =
            format_localized_text_for_locale(&deep, &format_args(&[("n", "1")]), Some("en"));
        assert!(result.contains("leaf"));
        assert_eq!(result.matches("leaf").count(), 1);
        assert_eq!(result.matches("{n:ordinal").count(), 4);
        assert!(result.len() < deep.len());
    }

    #[test]
    fn ordinal_directive_uses_the_locale_that_supplied_the_translation() {
        let mut table = table();
        table.entries.push(entry(
            "placement",
            &[
                (
                    "en",
                    "{n:ordinal,one={n}st|two={n}nd|few={n}rd|other={n}th}",
                ),
                ("fr", "{n:ordinal,one={n}er|other={n}e}"),
                ("ru", "{n:ordinal,one={n}st|other={n}th}"),
            ],
        ));
        let french = LocalizationLocale {
            locale: "fr".into(),
            ..Default::default()
        };
        assert_eq!(
            table.format_localized_for("placement", Some(&french), &format_args(&[("n", "1")])),
            Some("1er".to_owned())
        );
        assert_eq!(
            table.format_localized_for("placement", Some(&french), &format_args(&[("n", "2")])),
            Some("2e".to_owned())
        );
        let russian = LocalizationLocale {
            locale: "ru".into(),
            ..Default::default()
        };
        assert_eq!(
            table.format_localized_for("placement", Some(&russian), &format_args(&[("n", "2")])),
            Some("2th".to_owned())
        );
        // German is absent from the table; the French translation is supplied
        // by fallback, so French ordinal rules apply rather than English ones.
        let german = LocalizationLocale {
            locale: "de".into(),
            ..Default::default()
        };
        assert_eq!(
            table.format_localized_for("placement", Some(&german), &format_args(&[("n", "2")])),
            Some("2e".to_owned())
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
    fn date_time_directive_formats_defaults_tokens_and_quoted_literals() {
        let args = format_args(&[("when", "2024-02-29T07:05:06.007Z")]);
        let date =
            |pattern: &str| format_localized_text(&format!("{{when:date,{pattern}}}"), &args);
        assert_eq!(format_localized_text("{when:date}", &args), "2024-02-29");
        assert_eq!(format_localized_text("{when:date,}", &args), "2024-02-29");
        assert_eq!(
            format_localized_text("{when:date,yyyy-MM-dd}", &args),
            "2024-02-29"
        );
        for (pattern, expected) in [
            ("dd.MM.yyyy", "29.02.2024"),
            ("MM/dd/yyyy", "02/29/2024"),
            ("M/d/yyyy", "2/29/2024"),
            ("yyyy/M/d", "2024/2/29"),
            ("yyyy年MM月dd日", "2024年02月29日"),
            ("yyyy-MM-dd 'at' HH:mm", "2024-02-29 at 07:05"),
            ("'It''s' HH:mm", "It's 07:05"),
        ] {
            assert_eq!(date(pattern), expected, "{pattern}");
        }
        assert_eq!(format_localized_text("{when:time}", &args), "07:05:06");
        assert_eq!(format_localized_text("{when:time,HH:mm}", &args), "07:05");
        assert_eq!(format_localized_text("{when:time,H:m:s}", &args), "7:5:6");
        assert_eq!(
            format_localized_text("{when:time,HH:mm:ss.SSS}", &args),
            "07:05:06.007"
        );
        assert_eq!(
            format_localized_text("{when:datetime}", &args),
            "2024-02-29 07:05:06"
        );
        assert_eq!(
            format_localized_text("{when:datetime,yyyy-MM-dd'T'HH:mm:ss'Z'}", &args),
            "2024-02-29T07:05:06Z"
        );
        let date_only = format_args(&[("when", "2024-02-29")]);
        assert_eq!(
            format_localized_text("{when:datetime}", &date_only),
            "2024-02-29 00:00:00"
        );
        assert_eq!(format_localized_text("{when:time}", &date_only), "00:00:00");
    }

    #[test]
    fn date_time_directive_converts_offsets_and_accepts_unix_timestamps() {
        let format = |value: &str| {
            format_localized_text_for_locale(
                "{when:datetime,yyyy-MM-dd HH:mm:ss.SSS}",
                &format_args(&[("when", value)]),
                None,
            )
        };
        for (input, expected) in [
            ("2024-03-01T00:00:00Z", "2024-03-01 00:00:00.000"),
            ("2024-03-01T01:30:45.678+01:30", "2024-03-01 00:00:45.678"),
            ("2024-02-29T23:30:00-02:30", "2024-03-01 02:00:00.000"),
            ("2024-12-31T23:30:00-01:00", "2025-01-01 00:30:00.000"),
            ("2024-01-01T00:30:00+01:00", "2023-12-31 23:30:00.000"),
            ("2024-03-01T01:30:00+0130", "2024-03-01 00:00:00.000"),
            ("2024-03-01 06:07:08", "2024-03-01 06:07:08.000"),
            ("2024-03-01t06:07:08z", "2024-03-01 06:07:08.000"),
            ("2024-03-01T06:07:08.5", "2024-03-01 06:07:08.500"),
            ("2024-03-01T06:07:08.05", "2024-03-01 06:07:08.050"),
            ("2024-03-01T06:07:08.123456789", "2024-03-01 06:07:08.123"),
            ("1709164800", "2024-02-29 00:00:00.000"),
            ("1709164800123", "2024-02-29 00:00:00.123"),
            ("1709164800000ms", "2024-02-29 00:00:00.000"),
            ("-1", "1969-12-31 23:59:59.000"),
            ("-1ms", "1969-12-31 23:59:59.999"),
            ("0", "1970-01-01 00:00:00.000"),
            ("-62135596800", "0001-01-01 00:00:00.000"),
            ("253402300799", "9999-12-31 23:59:59.000"),
            ("+1709164800", "2024-02-29 00:00:00.000"),
        ] {
            assert_eq!(format(input), expected, "{input}");
        }
    }

    #[test]
    fn date_time_directive_validates_leap_years_bounds_and_malformed_values() {
        let date = |value: &str| {
            format_localized_text_for_locale("{when:date}", &format_args(&[("when", value)]), None)
        };
        for (input, expected) in [
            ("2000-02-29", "2000-02-29"),
            ("2024-02-29", "2024-02-29"),
            ("2400-02-29", "2400-02-29"),
            ("0001-01-01", "0001-01-01"),
            ("9999-12-31", "9999-12-31"),
        ] {
            assert_eq!(date(input), expected, "{input}");
        }
        for invalid in [
            "0000-01-01",
            "10000-01-01",
            "1900-02-29",
            "2100-02-29",
            "2023-02-29",
            "2024-00-01",
            "2024-13-01",
            "2024-01-00",
            "2024-04-31",
            "2024-01-32",
            "2024-01-01T24:00:00",
            "2024-01-01T23:60:00",
            "2024-01-01T23:59:60",
            "2024-01-01T12:00",
            "2024-01-01T12:00:00+24:00",
            "2024-01-01T12:00:00+01:60",
            "2024-01-01T12:00:00+1:00",
            "2024-01-01T12:00:00Zx",
            "2024-01-01X12:00:00",
            "2024-1-01",
            "not a date",
            "NaN",
            "inf",
            "1e30",
            "",
            "1709164800.5",
            "99999999999999999999",
        ] {
            assert_eq!(date(invalid), "{when:date}", "{invalid}");
        }
        assert_eq!(date("9999-12-31T23:59:59.999Z"), "9999-12-31");
        assert_eq!(date("9999-12-31T23:59:59-00:01"), "{when:date}");
        assert_eq!(date("0001-01-01T00:00:00+00:01"), "{when:date}");
        assert_eq!(
            format_localized_text("{when:date}", &BTreeMap::new()),
            "{when:date}"
        );
    }

    #[test]
    fn date_time_directive_rejects_invalid_patterns_and_keeps_placeholder_literal() {
        let args = format_args(&[("when", "2024-02-29T07:05:06.007Z")]);
        for template in [
            "{when:date,YYYY-MM-dd}",
            "{when:date,yyyy-MM-ddT}",
            "{when:date,short|long}",
            "{when:date,'unterminated}",
            "{when:date,MMMM}",
            "{when:date,dddd}",
            "{when:time,mmm}",
            "{when:time,foo}",
            "{when:datetime,bad}",
        ] {
            assert_eq!(format_localized_text(template, &args), template);
        }
        let at_limit_pattern = format!("{}yyyy-ddMM", "yyyy-MM-dd ".repeat(5));
        assert_eq!(at_limit_pattern.len(), MAX_LOCALIZATION_DATE_PATTERN_BYTES);
        let at_limit = format!("{{when:date,{at_limit_pattern}}}");
        assert_eq!(
            format_localized_text(&at_limit, &args),
            format!("{}2024-2902", "2024-02-29 ".repeat(5))
        );
        let over_limit = format!("{{when:date,{at_limit_pattern}-}}");
        assert_eq!(format_localized_text(&over_limit, &args), over_limit);
    }

    #[test]
    fn date_time_presets_are_locale_aware_and_numeric_only() {
        let args = format_args(&[("when", "2024-03-09T07:05:06.007Z")]);
        let at = |locale: Option<&str>, template: &str| {
            format_localized_text_for_locale(template, &args, locale)
        };
        for (locale, short, medium) in [
            (Some("en-US"), "3/9/2024", "03/09/2024"),
            (Some("en-GB"), "9/3/2024", "09/03/2024"),
            (Some("en-AU"), "9/3/2024", "09/03/2024"),
            (Some("de-DE"), "9.3.2024", "09.03.2024"),
            (Some("ru-RU"), "9.3.2024", "09.03.2024"),
            (Some("fr-FR"), "9/3/2024", "09/03/2024"),
            (Some("ja-JP"), "2024/3/9", "2024/03/09"),
            (Some("en-CA"), "2024-03-09", "2024-03-09"),
            (Some("xx-YY"), "2024-03-09", "2024-03-09"),
        ] {
            assert_eq!(at(locale, "{when:date,short}"), short, "{locale:?}");
            assert_eq!(at(locale, "{when:date,medium}"), medium, "{locale:?}");
        }
        assert_eq!(at(Some("en-US"), "{when:date,long}"), "2024-03-09");
        assert_eq!(at(Some("de-DE"), "{when:date,long}"), "2024-03-09");
        assert_eq!(at(None, "{when:date,short}"), "3/9/2024");
        assert_eq!(at(Some("en-US"), "{when:time,short}"), "07:05");
        assert_eq!(at(Some("en-US"), "{when:time,medium}"), "07:05:06");
        assert_eq!(at(Some("en-US"), "{when:time,long}"), "07:05:06.007");
        assert_eq!(at(Some("de-DE"), "{when:datetime,short}"), "9.3.2024 07:05");
        assert_eq!(
            at(Some("en-US"), "{when:datetime,medium}"),
            "03/09/2024 07:05:06"
        );
        assert_eq!(
            at(Some("de-DE"), "{when:datetime,long}"),
            "2024-03-09 07:05:06.007"
        );
        assert_eq!(at(Some("de-DE"), "{when:datetime}"), "2024-03-09 07:05:06");
    }

    #[test]
    fn currency_directive_formats_symbols_codes_defaults_and_signs() {
        let at = |locale: Option<&str>, template: &str, amount: &str| {
            format_localized_text_for_locale(template, &format_args(&[("amount", amount)]), locale)
        };
        for (template, expected) in [
            ("{amount:currency,USD}", "$1,234.50"),
            ("{amount:currency,eur}", "€1,234.50"),
            ("{amount:currency,RUB}", "₽1,234.50"),
            ("{amount:currency,GBP}", "£1,234.50"),
            ("{amount:currency,jpy}", "JPY 1,234.50"),
            ("{amount:currency,CHF}", "CHF 1,234.50"),
        ] {
            assert_eq!(at(None, template, "1234.5"), expected, "{template}");
        }
        for (locale, expected) in [
            (Some("en-US"), "$1,234.50"),
            (Some("en-GB"), "£1,234.50"),
            (Some("de-DE"), "€1,234.50"),
            (Some("ru-RU"), "₽1,234.50"),
            (Some("fr-FR"), "€1,234.50"),
            (Some("ja-JP"), "JPY 1,234.50"),
            (Some("en-CA"), "CAD 1,234.50"),
            (Some("de-CH"), "CHF 1,234.50"),
            (Some("pt-BR"), "BRL 1,234.50"),
            (Some("xx-YY"), "$1,234.50"),
            (None, "$1,234.50"),
        ] {
            assert_eq!(
                at(locale, "{amount:currency}", "1234.5"),
                expected,
                "{locale:?}"
            );
        }
        assert_eq!(
            at(Some("de-DE"), "{amount:currency,USD}", "1234.5"),
            "$1,234.50"
        );
        assert_eq!(
            at(Some("en-US"), "{amount:currency,eur}", "1234.5"),
            "€1,234.50"
        );
        for (value, expected) in [
            ("0", "$0.00"),
            ("-0.004", "$0.00"),
            ("-1234.5", "-$1,234.50"),
            ("-0.01", "-$0.01"),
            ("1234567.891", "$1,234,567.89"),
            ("1.999", "$2.00"),
            ("2.006", "$2.01"),
            ("1000000000000", "$1,000,000,000,000.00"),
            ("1e15", "$1,000,000,000,000,000.00"),
        ] {
            assert_eq!(
                at(None, "{amount:currency,USD}", value),
                expected,
                "{value}"
            );
        }
        assert_eq!(
            at(None, "{amount:currency,jpy}", "-1234.5"),
            "-JPY 1,234.50"
        );
    }

    #[test]
    fn currency_directive_rejects_invalid_amounts_codes_and_bounds() {
        let amount = |template: &str, value: &str| {
            format_localized_text_for_locale(
                template,
                &format_args(&[("amount", value)]),
                Some("en-US"),
            )
        };
        let currency = "{amount:currency,USD}";
        for invalid in [
            "",
            "abc",
            "NaN",
            "inf",
            "-inf",
            "1,5",
            "1e16",
            "1000000000000001",
            "999999999999999999999999999999",
        ] {
            assert_eq!(amount(currency, invalid), currency, "{invalid}");
        }
        for code in ["US", "USDD", "U1D", "€", "US D", "USD|EUR"] {
            let template = format!("{{amount:currency,{code}}}");
            assert_eq!(amount(&template, "1"), template, "{code}");
        }
        assert_eq!(amount("{amount:currency,}", "1"), "$1.00");
        assert_eq!(
            format_localized_text("{amount:currency,USD}", &BTreeMap::new()),
            "{amount:currency,USD}"
        );
        assert_eq!(
            format_localized_text("{missing:currency}", &BTreeMap::new()),
            "{missing:currency}"
        );
    }

    #[test]
    fn pseudo_formatting_preserves_date_and_currency_digits_and_directives() {
        let mut table = table();
        table.entries.push(entry(
            "invoice",
            &[
                ("en", "Due {when:date}: {amount:currency}"),
                ("de", "Fällig {when:date}: {amount:currency}"),
            ],
        ));
        let args = format_args(&[("when", "2024-02-29"), ("amount", "1234.5")]);
        let en = LocalizationLocale {
            locale: "en".into(),
            pseudo: true,
            ..Default::default()
        };
        assert_eq!(
            table
                .format_localized_for("invoice", Some(&en), &args)
                .as_deref(),
            Some("[Ďüé 2024-02-29: $1,234.50]")
        );
        let de = LocalizationLocale {
            locale: "de".into(),
            pseudo: true,
            ..Default::default()
        };
        assert_eq!(
            table
                .format_localized_for("invoice", Some(&de), &args)
                .as_deref(),
            Some("[Ƒäļļíĝ 2024-02-29: €1,234.50]")
        );
        // A plain selector is byte-for-byte the legacy formatter output.
        let plain = LocalizationLocale {
            locale: "en".into(),
            ..Default::default()
        };
        assert_eq!(
            table
                .format_localized_for("invoice", Some(&plain), &args)
                .as_deref(),
            Some("Due 2024-02-29: $1,234.50")
        );
    }

    #[test]
    fn switch_scene_locale_event_reports_previous_current_and_chain() {
        let mut scene = SceneGraph::new(8);
        spawn_table(&mut scene, fallback_table());

        let change = switch_scene_locale_event(&mut scene, "ru")
            .unwrap()
            .expect("creating the first selector is a change");
        assert_eq!(
            change,
            LocalizationChange {
                previous: None,
                current: "ru".into(),
                chain: vec!["ru".into(), "fr".into(), "en".into()],
            }
        );
        assert_eq!(
            change.chain,
            scene_locale_chain(&scene)
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        );

        // Re-selecting the active locale (case-insensitively) is a true no-op.
        let before = scene
            .active_components::<LocalizationLocale>()
            .next()
            .unwrap()
            .1
            .clone();
        assert_eq!(switch_scene_locale_event(&mut scene, "RU").unwrap(), None);
        assert_eq!(
            scene
                .active_components::<LocalizationLocale>()
                .next()
                .unwrap()
                .1,
            &before
        );

        // Fallbacks survive (except the newly selected tag) and pseudo is kept.
        let owner = scene
            .active_components::<LocalizationLocale>()
            .next()
            .unwrap()
            .0;
        {
            let selector = scene
                .component_mut::<LocalizationLocale>(owner)
                .unwrap()
                .unwrap();
            selector.fallback_locales = vec!["de".into(), "ru".into()];
            selector.pseudo = true;
        }
        let change = switch_scene_locale_event(&mut scene, "de")
            .unwrap()
            .expect("switching to a different locale is a change");
        assert_eq!(change.previous.as_deref(), Some("ru"));
        assert_eq!(change.current, "de");
        assert_eq!(
            change.chain,
            vec![
                "de".to_owned(),
                "ru".to_owned(),
                "fr".to_owned(),
                "en".to_owned()
            ]
        );
        let selector = scene
            .active_components::<LocalizationLocale>()
            .next()
            .unwrap()
            .1
            .clone();
        assert!(selector.pseudo);
        assert_eq!(selector.fallback_locales, vec!["ru".to_owned()]);

        assert!(switch_scene_locale_event(&mut scene, "not a locale").is_err());
        assert_eq!(
            scene
                .active_components::<LocalizationLocale>()
                .next()
                .unwrap()
                .1,
            &selector
        );
    }

    #[test]
    fn switch_scene_locale_event_reports_first_selector_for_a_default_tag() {
        let mut scene = SceneGraph::new(8);
        spawn_table(&mut scene, fallback_table());
        let change = switch_scene_locale_event(&mut scene, "en")
            .unwrap()
            .unwrap();
        assert_eq!(change.previous, None);
        assert_eq!(change.current, "en");
        assert_eq!(change.chain, vec!["en".to_owned(), "fr".to_owned()]);
        assert_eq!(switch_scene_locale_event(&mut scene, "en").unwrap(), None);
        assert_eq!(scene.active_components::<LocalizationLocale>().count(), 1);
    }

    #[test]
    fn switch_scene_locale_event_rejects_conflicting_selectors_on_the_noop_path() {
        let mut scene = SceneGraph::new(8);
        spawn_table(&mut scene, fallback_table());
        for locale in ["ru", "de"] {
            let owner = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(
                    owner,
                    LocalizationLocale {
                        locale: locale.into(),
                        ..Default::default()
                    },
                )
                .unwrap();
        }
        let error = switch_scene_locale_event(&mut scene, "ru").unwrap_err();
        assert_eq!(
            error.to_string(),
            "multiple active game.localization-locale.v1 descriptors"
        );
        assert!(switch_scene_locale_for_tag_event(&mut scene, "ru").is_err());
    }

    #[test]
    fn switch_scene_locale_for_tag_event_reports_normalized_change_or_none() {
        let mut scene = SceneGraph::new(8);
        spawn_table(&mut scene, matching_table());

        let change = switch_scene_locale_for_tag_event(&mut scene, "RU-ru")
            .unwrap()
            .unwrap();
        assert_eq!(change.previous, None);
        assert_eq!(change.current, "ru");
        assert_eq!(
            change.chain,
            vec!["ru".to_owned(), "fr".to_owned(), "en".to_owned()]
        );
        assert_eq!(
            switch_scene_locale_for_tag_event(&mut scene, "ru-RU").unwrap(),
            None
        );
        assert_eq!(
            switch_scene_locale_for_tag_event(&mut scene, "es-MX").unwrap(),
            None
        );

        let change = switch_scene_locale_for_tag_event(&mut scene, "PT-br")
            .unwrap()
            .unwrap();
        assert_eq!(change.previous.as_deref(), Some("ru"));
        assert_eq!(change.current, "pt-BR");
        assert_eq!(
            change.chain,
            vec!["pt-BR".to_owned(), "fr".to_owned(), "en".to_owned()]
        );
        assert_eq!(
            scene
                .active_components::<LocalizationLocale>()
                .next()
                .unwrap()
                .1
                .locale,
            "pt-BR"
        );
    }

    #[test]
    fn switch_loaded_scene_locale_for_tag_event_assigns_a_runtime_identity() {
        let mut registry = voxy_scene::ComponentRegistry::default();
        crate::register_components(&mut registry).unwrap();
        let document = voxy_scene::SceneDocument::from_json(
            r#"{"version":1,"objects":[{"id":"table","parent":null,"name":"table","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.localization-table.v1":{"default_locale":"en","fallback_locale":"fr","locales":["en","fr","de"],"entries":[{"key":"greeting","translations":{"en":"Hello","fr":"Bonjour"}}]}}}]}"#,
        )
        .unwrap();
        let mut loaded = document.load(&registry, 8).unwrap();
        let change = switch_loaded_scene_locale_for_tag_event(&mut loaded, "fr-CA")
            .unwrap()
            .unwrap();
        assert_eq!(change.previous, None);
        assert_eq!(change.current, "fr");
        assert_eq!(change.chain, vec!["fr".to_owned(), "en".to_owned()]);
        let (owner, _) = loaded
            .graph
            .active_components::<LocalizationLocale>()
            .next()
            .unwrap();
        assert_eq!(
            loaded.identity(owner).map(|identity| identity.0.as_str()),
            Some("runtime-locale-000000")
        );
        assert_eq!(
            switch_loaded_scene_locale_for_tag_event(&mut loaded, "fr").unwrap(),
            None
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
            fallback_locales: vec!["fr".into(), "PT-br".into(), "de".into()],
            ..Default::default()
        };
        selector.set_locale("pt-BR").unwrap();
        assert_eq!(selector.locale, "pt-BR");
        assert_eq!(
            selector.fallback_locales,
            vec!["fr".to_owned(), "de".to_owned()]
        );
        assert!(selector.valid());
        assert!(selector.set_locale("bad tag").is_err());
        assert_eq!(selector.locale, "pt-BR");
        assert_eq!(
            selector.fallback_locales,
            vec!["fr".to_owned(), "de".to_owned()]
        );
    }

    #[test]
    fn localized_font_and_audio_clip_schema_shapes_deny_unknown_fields() {
        assert_eq!(UI_LOCALIZED_FONT_SCHEMA, "game.ui-localized-font.v1");
        assert_eq!(AUDIO_LOCALIZED_CLIP_SCHEMA, "game.audio-localized-clip.v1");

        let font = serde_json::from_value::<UiLocalizedFont>(json!({"key": "font.body"})).unwrap();
        assert!(font.valid());
        assert_eq!(
            serde_json::to_value(&font).unwrap(),
            json!({"key": "font.body"})
        );
        assert!(
            serde_json::from_value::<UiLocalizedFont>(json!({"key": "font.body", "extra": 1}))
                .is_err()
        );
        assert!(serde_json::from_value::<UiLocalizedFont>(json!({})).is_err());

        let clip =
            serde_json::from_value::<AudioLocalizedClip>(json!({"key": "clip.intro"})).unwrap();
        assert!(clip.valid());
        assert_eq!(
            serde_json::to_value(&clip).unwrap(),
            json!({"key": "clip.intro"})
        );
        assert!(
            serde_json::from_value::<AudioLocalizedClip>(
                json!({"key": "clip.intro", "extra": false})
            )
            .is_err()
        );
        assert!(serde_json::from_value::<AudioLocalizedClip>(json!({})).is_err());

        for key in [
            String::new(),
            "  ".into(),
            "bad\nkey".into(),
            "k".repeat(MAX_LOCALIZATION_KEY_BYTES + 1),
        ] {
            assert!(!UiLocalizedFont { key: key.clone() }.valid(), "{key:?}");
            assert!(!AudioLocalizedClip { key: key.clone() }.valid(), "{key:?}");
        }
        for key in [
            "font.body".to_owned(),
            "k".repeat(MAX_LOCALIZATION_KEY_BYTES),
        ] {
            assert!(UiLocalizedFont { key: key.clone() }.valid(), "{key:?}");
            assert!(AudioLocalizedClip { key }.valid());
        }
    }

    #[test]
    fn scene_localized_asset_lookup_follows_active_table_and_locale_chain() {
        let mut scene = SceneGraph::new(4);
        assert_eq!(resolve_scene_localized_asset(&scene, "hero"), None);
        let table_owner = spawn_asset_table(&mut scene, asset_table());
        assert_eq!(
            resolve_scene_localized_asset(&scene, "hero"),
            Some("ui/hero-en")
        );
        assert_eq!(
            resolve_scene_localized_asset(&scene, "fallback_only"),
            Some("ui/fallback-only")
        );
        assert_eq!(resolve_scene_localized_asset(&scene, "ja_only"), None);
        assert_eq!(resolve_scene_localized_asset(&scene, "missing"), None);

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
        assert_eq!(
            resolve_scene_localized_asset(&scene, "hero"),
            Some("ui/hero-de")
        );
        assert_eq!(
            resolve_scene_localized_asset(&scene, "both"),
            Some("ui/both-fr")
        );
        assert_eq!(
            resolve_scene_localized_asset(&scene, "default_only"),
            Some("ui/default-only")
        );
        assert_eq!(resolve_scene_localized_asset(&scene, "ja_only"), None);

        // Pseudo-localization never rewrites asset keys.
        scene
            .component_mut::<LocalizationLocale>(locale_owner)
            .unwrap()
            .unwrap()
            .pseudo = true;
        assert_eq!(
            resolve_scene_localized_asset(&scene, "hero"),
            Some("ui/hero-de")
        );
        assert_eq!(
            resolve_scene_localized_asset(&scene, "both"),
            Some("ui/both-fr")
        );
        scene
            .component_mut::<LocalizationLocale>(locale_owner)
            .unwrap()
            .unwrap()
            .pseudo = false;

        scene.set_active(table_owner, false).unwrap();
        assert_eq!(resolve_scene_localized_asset(&scene, "hero"), None);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one scene covers orphan, inactive-owner and invalid-key validation for both descriptors"
    )]
    fn validation_rejects_orphan_localized_fonts_and_audio_clips_including_inactive_owners() {
        let mut scene = SceneGraph::new(8);
        let ui_owner = spawn_ui(&mut scene);
        scene
            .insert_component(
                ui_owner,
                UiLocalizedFont {
                    key: "font.body".into(),
                },
            )
            .unwrap();
        let audio_owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                audio_owner,
                crate::AudioSource {
                    asset: "audio/authored.wav".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                audio_owner,
                AudioLocalizedClip {
                    key: "clip.intro".into(),
                },
            )
            .unwrap();
        validate_localization_metadata(&scene).unwrap();
        crate::validate_game_descriptors(&scene, 8).unwrap();

        // An inactive owner without its companion still rejects validation.
        let orphan_font = scene.spawn(None, Transform::default()).unwrap();
        scene.set_active(orphan_font, false).unwrap();
        scene
            .insert_component(
                orphan_font,
                UiLocalizedFont {
                    key: "font.body".into(),
                },
            )
            .unwrap();
        let error = validate_localization_metadata(&scene)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("game.ui-localized-font.v1 requires a same-owner game.ui-element.v1"),
            "{error}"
        );
        assert!(crate::validate_game_descriptors(&scene, 8).is_err());
        scene
            .remove_component::<UiLocalizedFont>(orphan_font)
            .unwrap()
            .unwrap();

        let orphan_clip = scene.spawn(None, Transform::default()).unwrap();
        scene.set_active(orphan_clip, false).unwrap();
        scene
            .insert_component(
                orphan_clip,
                AudioLocalizedClip {
                    key: "clip.intro".into(),
                },
            )
            .unwrap();
        let error = validate_localization_metadata(&scene)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(
                "game.audio-localized-clip.v1 requires a same-owner game.audio-source.v1"
            ),
            "{error}"
        );
        assert!(crate::validate_game_descriptors(&scene, 8).is_err());
        scene
            .remove_component::<AudioLocalizedClip>(orphan_clip)
            .unwrap()
            .unwrap();

        // Invalid keys reject on both active and inactive owners.
        scene.set_active(ui_owner, false).unwrap();
        scene.set_active(audio_owner, false).unwrap();
        for bad in [
            String::new(),
            "  ".into(),
            "bad\nkey".into(),
            "k".repeat(MAX_LOCALIZATION_KEY_BYTES + 1),
        ] {
            scene
                .component_mut::<UiLocalizedFont>(ui_owner)
                .unwrap()
                .unwrap()
                .key = bad.clone();
            let error = validate_localization_metadata(&scene)
                .unwrap_err()
                .to_string();
            assert!(
                error.contains("invalid game.ui-localized-font.v1 descriptor"),
                "{error}"
            );
            scene
                .component_mut::<UiLocalizedFont>(ui_owner)
                .unwrap()
                .unwrap()
                .key = "font.body".into();

            scene
                .component_mut::<AudioLocalizedClip>(audio_owner)
                .unwrap()
                .unwrap()
                .key = bad;
            let error = validate_localization_metadata(&scene)
                .unwrap_err()
                .to_string();
            assert!(
                error.contains("invalid game.audio-localized-clip.v1 descriptor"),
                "{error}"
            );
            scene
                .component_mut::<AudioLocalizedClip>(audio_owner)
                .unwrap()
                .unwrap()
                .key = "clip.intro".into();
        }
        validate_localization_metadata(&scene).unwrap();
    }

    #[test]
    fn pseudo_and_table_selection_serde_defaults_validate_and_keep_legacy_wire() {
        let legacy_locale = json!({"locale": "fr"});
        let parsed: LocalizationLocale = serde_json::from_value(legacy_locale.clone()).unwrap();
        assert!(!parsed.pseudo);
        assert_eq!(parsed.table, None);
        assert_eq!(serde_json::to_value(&parsed).unwrap(), legacy_locale);
        assert_eq!(LocalizationLocale::default().table, None);
        assert!(!LocalizationLocale::default().pseudo);
        assert_eq!(LocalizationTable::default().name, None);

        let pseudo_value = json!({"locale": "fr", "pseudo": true, "table": "hud"});
        let parsed: LocalizationLocale = serde_json::from_value(pseudo_value.clone()).unwrap();
        assert!(parsed.pseudo);
        assert_eq!(parsed.table.as_deref(), Some("hud"));
        assert!(parsed.valid());
        assert_eq!(serde_json::to_value(&parsed).unwrap(), pseudo_value);
        for table in [
            Some(String::new()),
            Some("  ".into()),
            Some("bad\nname".into()),
            Some("t".repeat(MAX_LOCALIZATION_TABLE_NAME_BYTES + 1)),
        ] {
            let mut invalid = parsed.clone();
            invalid.table = table;
            assert!(!invalid.valid());
        }

        let legacy_table = json!({
            "default_locale": "en",
            "locales": ["en"],
            "entries": [{"key": "hello", "translations": {"en": "Hello"}}]
        });
        let parsed: LocalizationTable = serde_json::from_value(legacy_table.clone()).unwrap();
        assert_eq!(parsed.name, None);
        assert_eq!(serde_json::to_value(&parsed).unwrap(), legacy_table);
        let named: LocalizationTable = serde_json::from_value(json!({
            "name": "hud",
            "default_locale": "en",
            "locales": ["en"],
            "entries": [{"key": "hello", "translations": {"en": "Hello"}}]
        }))
        .unwrap();
        assert_eq!(named.name.as_deref(), Some("hud"));
        assert!(named.valid());
        for name in [
            String::new(),
            "  ".into(),
            "bad\nname".into(),
            "n".repeat(MAX_LOCALIZATION_TABLE_NAME_BYTES + 1),
        ] {
            let mut invalid = named.clone();
            invalid.name = Some(name);
            assert!(!invalid.valid());
        }
        let mut at_limit = named;
        at_limit.name = Some("n".repeat(MAX_LOCALIZATION_TABLE_NAME_BYTES));
        assert!(at_limit.valid());
    }

    #[test]
    fn pseudo_localization_applies_after_lookup_chain_and_respects_off_flag() {
        let table = fallback_table();
        let args = format_args(&[("name", "Ada")]);
        let pseudo = LocalizationLocale {
            locale: "de".into(),
            pseudo: true,
            ..Default::default()
        };
        let legacy = table.format_localized_for("greeting", None, &args);
        assert_eq!(legacy.as_deref(), Some("Hello, Ada!"));
        let expected_de = format_localized_text_for_locale(
            &pseudo_localize_text("Hallo, {name}!"),
            &args,
            Some("de"),
        );
        assert_eq!(
            table.format_localized_for("greeting", Some(&pseudo), &args),
            Some(expected_de)
        );
        assert!(pseudo.valid());
        // Raw lookup returns the authored template; only formatting transforms.
        assert_eq!(
            table.resolve_for("greeting", Some(&pseudo)),
            Some("Hallo, {name}!")
        );
        let plain = LocalizationLocale {
            locale: "de".into(),
            ..Default::default()
        };
        assert_eq!(
            table
                .format_localized_for("greeting", Some(&plain), &args)
                .as_deref(),
            Some("Hallo, Ada!")
        );

        // A missing requested translation still falls back to the default and
        // the default translation is pseudo-localized.
        let missing = LocalizationLocale {
            locale: "ja".into(),
            pseudo: true,
            ..Default::default()
        };
        let expected_default = format_localized_text_for_locale(
            &pseudo_localize_text("Default only"),
            &args,
            Some("en"),
        );
        assert_eq!(
            table.format_localized_for("default_only", Some(&missing), &args),
            Some(expected_default)
        );
        assert_eq!(
            table.resolve_for("default_only", Some(&missing)),
            Some("Default only")
        );
        assert_eq!(
            table.format_localized_for("missing", Some(&missing), &args),
            None
        );

        // The selector fallback chain runs before table fallback, and formatting
        // uses the locale that supplied the matched translation.
        let fallback = LocalizationLocale {
            locale: "es".into(),
            fallback_locales: vec!["ru".into()],
            pseudo: true,
            ..Default::default()
        };
        let expected_ru = format_localized_text_for_locale(
            &pseudo_localize_text("Привет, {name}!"),
            &args,
            Some("ru"),
        );
        assert_eq!(
            table.format_localized_for("greeting", Some(&fallback), &args),
            Some(expected_ru)
        );

        // Argument expansion is capped at the localization text budget after
        // pseudo-localization and formatting.
        let mut big_table = fallback_table();
        big_table
            .entries
            .push(entry("repeat", &[("en", "{name}{name}{name}{name}{name}")]));
        let long = "x".repeat(MAX_LOCALIZATION_ARGUMENT_VALUE_BYTES);
        let bounded = big_table
            .format_localized_for(
                "repeat",
                Some(&pseudo),
                &format_args(&[("name", long.as_str())]),
            )
            .unwrap();
        assert_eq!(bounded.len(), MAX_LOCALIZATION_TEXT_BYTES);

        let mut selector = LocalizationLocale {
            locale: "en".into(),
            fallback_locales: vec!["fr".into(), "de".into()],
            pseudo: true,
            table: Some("hud".into()),
        };
        selector.set_locale("fr").unwrap();
        assert!(selector.pseudo);
        assert_eq!(selector.table.as_deref(), Some("hud"));
        assert_eq!(selector.fallback_locales, vec!["de".to_owned()]);
        assert!(selector.valid());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one scene covers named table validation, legacy fallbacks and inactive duplicates"
    )]
    fn named_active_tables_require_unique_names_and_selector_table() {
        let hud = LocalizationTable {
            name: Some("hud".into()),
            default_locale: "en".into(),
            fallback_locale: None,
            locales: vec!["en".into()],
            entries: vec![entry("greeting", &[("en", "HUD")])],
        };
        let dialog = LocalizationTable {
            name: Some("dialog".into()),
            default_locale: "en".into(),
            fallback_locale: None,
            locales: vec!["en".into()],
            entries: vec![entry("greeting", &[("en", "Dialog")])],
        };

        let mut scene = SceneGraph::new(8);
        let _hud_owner = spawn_table(&mut scene, hud.clone());
        let dialog_owner = spawn_table(&mut scene, dialog.clone());
        let error = validate_localization_metadata(&scene)
            .unwrap_err()
            .to_string();
        assert!(error.contains("table selection"), "{error}");
        assert!(switch_scene_locale(&mut scene, "fr").is_err());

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
        validate_localization_metadata(&scene).unwrap();

        scene
            .component_mut::<LocalizationLocale>(selector_owner)
            .unwrap()
            .unwrap()
            .table = None;
        assert!(validate_localization_metadata(&scene).is_err());
        scene
            .component_mut::<LocalizationLocale>(selector_owner)
            .unwrap()
            .unwrap()
            .table = Some("missing".into());
        let error = validate_localization_metadata(&scene)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("does not name an active game.localization-table.v1"),
            "{error}"
        );
        scene
            .component_mut::<LocalizationLocale>(selector_owner)
            .unwrap()
            .unwrap()
            .table = Some("hud".into());

        scene
            .component_mut::<LocalizationTable>(dialog_owner)
            .unwrap()
            .unwrap()
            .name = Some("hud".into());
        let error = validate_localization_metadata(&scene)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("duplicate active game.localization-table.v1 name"),
            "{error}"
        );
        scene
            .component_mut::<LocalizationTable>(dialog_owner)
            .unwrap()
            .unwrap()
            .name = None;
        let error = validate_localization_metadata(&scene)
            .unwrap_err()
            .to_string();
        assert!(error.contains("must have unique names"), "{error}");
        scene
            .component_mut::<LocalizationTable>(dialog_owner)
            .unwrap()
            .unwrap()
            .name = Some("dialog".into());
        validate_localization_metadata(&scene).unwrap();

        // A lone active table is selected when `table` is omitted, and a
        // selector still has to name it when it does set `table`.
        scene.set_active(dialog_owner, false).unwrap();
        scene
            .component_mut::<LocalizationTable>(dialog_owner)
            .unwrap()
            .unwrap()
            .name = Some("hud".into());
        validate_localization_metadata(&scene).unwrap();
        scene
            .component_mut::<LocalizationLocale>(selector_owner)
            .unwrap()
            .unwrap()
            .table = None;
        validate_localization_metadata(&scene).unwrap();
        scene
            .component_mut::<LocalizationLocale>(selector_owner)
            .unwrap()
            .unwrap()
            .table = Some("dialog".into());
        assert!(validate_localization_metadata(&scene).is_err());
        scene
            .component_mut::<LocalizationLocale>(selector_owner)
            .unwrap()
            .unwrap()
            .table = Some("hud".into());
        validate_localization_metadata(&scene).unwrap();

        // The legacy unnamed single table needs no selector and rejects a
        // selector table that names nothing.
        let mut legacy = SceneGraph::new(4);
        let _legacy_owner = spawn_table(&mut legacy, table());
        validate_localization_metadata(&legacy).unwrap();
        let legacy_selector = legacy.spawn(None, Transform::default()).unwrap();
        legacy
            .insert_component(
                legacy_selector,
                LocalizationLocale {
                    locale: "en".into(),
                    table: Some("hud".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(validate_localization_metadata(&legacy).is_err());
        legacy
            .component_mut::<LocalizationLocale>(legacy_selector)
            .unwrap()
            .unwrap()
            .table = None;
        validate_localization_metadata(&legacy).unwrap();

        // A single named table works both with an explicit `table` and with
        // the legacy omitted selector table.
        let mut single = SceneGraph::new(4);
        spawn_table(&mut single, hud);
        let selector = single.spawn(None, Transform::default()).unwrap();
        single
            .insert_component(
                selector,
                LocalizationLocale {
                    locale: "en".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        validate_localization_metadata(&single).unwrap();
        single
            .component_mut::<LocalizationLocale>(selector)
            .unwrap()
            .unwrap()
            .table = Some("hud".into());
        validate_localization_metadata(&single).unwrap();
        single
            .component_mut::<LocalizationLocale>(selector)
            .unwrap()
            .unwrap()
            .table = Some("dialog".into());
        assert!(validate_localization_metadata(&single).is_err());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one scene covers selected named lookup, locale switching, matching, pseudo and asset coexistence"
    )]
    fn selected_named_table_drives_ui_lookup_chain_and_match() {
        let hud = LocalizationTable {
            name: Some("hud".into()),
            default_locale: "en".into(),
            fallback_locale: None,
            locales: vec!["en".into(), "fr".into(), "de".into()],
            entries: vec![
                entry(
                    "greeting",
                    &[
                        ("en", "HUD {name}"),
                        ("fr", "HUD FR {name}"),
                        ("de", "HUD DE {name}"),
                    ],
                ),
                entry("tip", &[("en", "HUD tip")]),
            ],
        };
        let dialog = LocalizationTable {
            name: Some("dialog".into()),
            default_locale: "en".into(),
            fallback_locale: None,
            locales: vec!["en".into(), "ja".into()],
            entries: vec![
                entry(
                    "greeting",
                    &[("en", "Dialog {name}"), ("ja", "Dialog こんにちは {name}")],
                ),
                entry("tip", &[("en", "Dialog tip")]),
            ],
        };
        let mut scene = SceneGraph::new(16);
        let _hud = spawn_table(&mut scene, hud);
        let _dialog = spawn_table(&mut scene, dialog);
        let owner = spawn_text_owner(&mut scene, "Authored");
        scene
            .insert_component(
                owner,
                UiLocalizedText {
                    key: "greeting".into(),
                    arguments: format_args(&[("name", "Ada")]),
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
        let text = |scene: &SceneGraph| {
            extract_scene_ui(scene, [800.0, 600.0], 16)
                .unwrap()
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
        assert_eq!(text(&scene), "HUD Ada");
        assert_eq!(scene_locale_chain(&scene), vec!["en"]);
        assert_eq!(match_scene_locale(&scene, "ja").unwrap(), None);
        assert_eq!(
            match_scene_locale(&scene, "fr-CA").unwrap(),
            Some("fr".to_owned())
        );

        // switch_scene_locale keeps the selector's table (and pseudo) fields.
        switch_scene_locale(&mut scene, "de").unwrap();
        let selector = scene
            .active_components::<LocalizationLocale>()
            .next()
            .unwrap()
            .1;
        assert_eq!(selector.table.as_deref(), Some("hud"));
        assert!(!selector.pseudo);
        assert_eq!(text(&scene), "HUD DE Ada");
        assert_eq!(scene_locale_chain(&scene), vec!["de", "en"]);

        // Selecting the other named table changes match candidates and text.
        scene
            .component_mut::<LocalizationLocale>(selector_owner)
            .unwrap()
            .unwrap()
            .table = Some("dialog".into());
        assert_eq!(text(&scene), "Dialog Ada");
        assert_eq!(scene_locale_chain(&scene), vec!["de", "en"]);
        assert_eq!(
            match_scene_locale(&scene, "ja-JP").unwrap(),
            Some("ja".to_owned())
        );
        assert_eq!(match_scene_locale(&scene, "fr-CA").unwrap(), None);

        assert_eq!(
            switch_scene_locale_for_tag(&mut scene, "ja-JP").unwrap(),
            Some("ja".to_owned())
        );
        let selector = scene
            .active_components::<LocalizationLocale>()
            .next()
            .unwrap()
            .1;
        assert_eq!(selector.locale, "ja");
        assert_eq!(selector.table.as_deref(), Some("dialog"));
        assert_eq!(text(&scene), "Dialog こんにちは Ada");

        // Pseudo selection coexists with table selection and never alters
        // asset table lookup keys; the asset table stays scene-wide.
        spawn_asset_table(&mut scene, asset_table());
        scene
            .component_mut::<LocalizationLocale>(selector_owner)
            .unwrap()
            .unwrap()
            .pseudo = true;
        let expected_dialog = format_localized_text_for_locale(
            &pseudo_localize_text("Dialog こんにちは {name}"),
            &format_args(&[("name", "Ada")]),
            Some("ja"),
        );
        assert_eq!(text(&scene), expected_dialog);
        assert_eq!(
            resolve_scene_localized_asset(&scene, "hero"),
            Some("ui/hero-fr")
        );
        scene
            .component_mut::<LocalizationLocale>(selector_owner)
            .unwrap()
            .unwrap()
            .table = Some("hud".into());
        let expected_hud = format_localized_text_for_locale(
            &pseudo_localize_text("HUD {name}"),
            &format_args(&[("name", "Ada")]),
            Some("en"),
        );
        assert_eq!(text(&scene), expected_hud);
        assert_eq!(
            resolve_scene_localized_asset(&scene, "hero"),
            Some("ui/hero-fr"),
            "asset lookup ignores the text table selector"
        );
        assert_eq!(
            match_scene_locale(&scene, "ja-JP").unwrap(),
            Some("ja".to_owned())
        );
        scene
            .component_mut::<LocalizationLocale>(selector_owner)
            .unwrap()
            .unwrap()
            .pseudo = false;
        assert_eq!(text(&scene), "HUD Ada");
    }
}
