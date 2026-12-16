//! Data-only localization tables, locale selection and localized UI text.
//!
//! A table is authored scene data. Extraction resolves a copy of the text for
//! display; the scene's authored [`crate::UiElement`] text remains the visible
//! fallback when a key is missing or no table is active.

use crate::GameplayError;
use crate::ui_scene::UiElement;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use voxy_scene::SceneGraph;

pub const LOCALIZATION_TABLE_SCHEMA: &str = "game.localization-table.v1";
pub const LOCALIZATION_LOCALE_SCHEMA: &str = "game.localization-locale.v1";
pub const UI_LOCALIZED_TEXT_SCHEMA: &str = "game.ui-localized-text.v1";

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
        let entry = self.entries.iter().find(|entry| entry.key == key)?;
        for locale in self.locale_chain(requested_locale) {
            if let Some(text) = entry
                .translations
                .iter()
                .find(|(candidate, _)| same_locale(candidate, locale))
                .map(|(_, text)| text.as_str())
            {
                return Some(text);
            }
        }
        None
    }
}

impl LocalizationLocale {
    #[must_use]
    pub fn valid(&self) -> bool {
        valid_locale(&self.locale)
    }
}

impl UiLocalizedText {
    #[must_use]
    pub fn valid(&self) -> bool {
        valid_localization_key(&self.key)
            && self.arguments.len() <= MAX_LOCALIZATION_ARGUMENTS
            && self.arguments.iter().all(|(name, value)| {
                valid_argument_name(name)
                    && valid_localization_text(value)
                    && value.len() <= MAX_LOCALIZATION_ARGUMENT_VALUE_BYTES
            })
    }
}

/// Replace `{name}` placeholders with literal argument values.
///
/// `{{` and `}}` emit literal braces. Unknown or missing arguments and
/// malformed/empty placeholders stay in the output unchanged. Substituted
/// values are never rescanned, so translations cannot execute formatting or
/// recursively expand braces. Missing arguments are not an error.
#[must_use]
pub fn format_localized_text(template: &str, arguments: &BTreeMap<String, String>) -> String {
    let bytes = template.as_bytes();
    let mut out = String::with_capacity(template.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'{' => {
                if bytes.get(index + 1) == Some(&b'{') {
                    out.push('{');
                    index += 2;
                    continue;
                }
                let mut close = index + 1;
                while close < bytes.len() && bytes[close] != b'{' && bytes[close] != b'}' {
                    close += 1;
                }
                if close > index + 1 && bytes.get(close) == Some(&b'}') {
                    let name = &template[index + 1..close];
                    if let Some(value) = arguments.get(name) {
                        out.push_str(value);
                    } else {
                        out.push_str(&template[index..=close]);
                    }
                    index = close + 1;
                } else {
                    out.push('{');
                    index += 1;
                }
            }
            b'}' => {
                if bytes.get(index + 1) == Some(&b'}') {
                    index += 2;
                } else {
                    index += 1;
                }
                out.push('}');
            }
            _ => {
                let start = index;
                index += 1;
                while index < bytes.len() && bytes[index] != b'{' && bytes[index] != b'}' {
                    index += 1;
                }
                out.push_str(&template[start..index]);
            }
        }
    }
    out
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
}
