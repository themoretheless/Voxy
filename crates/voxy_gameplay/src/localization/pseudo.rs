//! Deterministic pseudo-localization for localization QA.
//!
//! [`pseudo_localize_text`] wraps display text in `[` and `]`, maps ASCII
//! letters to accented or lookalike characters and leaves digits, punctuation,
//! whitespace and non-ASCII text unchanged. Format placeholders and directive
//! syntax (see [`super::format_localized_text_for_locale`]) are preserved: `{name}`
//! placeholders, `plural`/`ordinal`/`selectordinal`/`select` category keys and
//! `number`, `date`/`time`/`datetime` and `currency` patterns or codes are
//! never transformed, while the literal text inside `plural`/`ordinal`/`select`
//! choice bodies is pseudo-localized recursively so every branch stays
//! eligible. An authored `selectordinal` keyword is preserved as written.
//! Recognised UI rich-text tags (`<color=...>`, `</color>`, `<u>`/`</u>`,
//! `<s>`/`</s>`, `<b>`/`</b>`, `<i>`/`</i>`, see
//! `game.ui-rich-text.v1`) are preserved verbatim for the same reason, so the
//! rich-text parser can strip them after localization.
//! Substituted argument values are supplied by the formatter after the template
//! transform and therefore stay exact.
//!
//! The mapping and wrapping are deterministic. Output never exceeds
//! [`MAX_LOCALIZATION_TEXT_BYTES`] UTF-8 bytes; overlong text is truncated at a
//! UTF-8 boundary (a well-formed placeholder is kept whole or dropped whole)
//! and the closing bracket is retained. Malformed format syntax is preserved
//! literally and no input can panic.

use super::MAX_LOCALIZATION_TEXT_BYTES;
use super::format::{Directive, matching_brace, parse_directive};

const PSEUDO_OPEN: char = '[';
const PSEUDO_CLOSE: char = ']';
const PSEUDO_WRAP_BYTES: usize = 2;

/// Pseudo-localizes display text for QA.
///
/// The result is deterministic: the text is wrapped in `[` `]`, every ASCII
/// letter is replaced by an accented or lookalike character (`a` → `á`,
/// `e` → `é`, `i` → `í`, `o` → `ö`, `u` → `ü`, `c` → `ç`, `n` → `ñ`,
/// `y` → `ý`, with uppercase variants and lookalikes for the other letters),
/// and digits, punctuation, whitespace and non-ASCII characters are unchanged.
///
/// Format syntax stays valid: `{name}` placeholders, `number` directives,
/// `date`/`time`/`datetime` patterns and `currency` codes are copied verbatim,
/// while literal text inside `plural`/`ordinal`/`select` choice bodies is
/// pseudo-localized recursively and the directive keyword is preserved. Pass
/// the result to
/// [`super::format_localized_text_for_locale`] with the original arguments to render
/// it; argument values are never transformed.
///
/// The returned string is always valid UTF-8 and at most
/// [`MAX_LOCALIZATION_TEXT_BYTES`] bytes long. An oversized transform is
/// truncated at a character boundary and still ends with `]`.
#[must_use]
pub fn pseudo_localize_text(text: &str) -> String {
    let budget = MAX_LOCALIZATION_TEXT_BYTES.saturating_sub(PSEUDO_WRAP_BYTES);
    let mut body = String::new();
    let _truncated = !push_fragment(text, &mut body, budget, 0);
    let mut out = String::with_capacity(body.len() + PSEUDO_WRAP_BYTES);
    out.push(PSEUDO_OPEN);
    out.push_str(&body);
    out.push(PSEUDO_CLOSE);
    out
}

/// Maps one character through the deterministic pseudo-localization alphabet.
const fn pseudo_char(character: char) -> char {
    match character {
        'a' => 'á',
        'b' => 'ƀ',
        'c' => 'ç',
        'd' => 'ď',
        'e' => 'é',
        'f' => 'ƒ',
        'g' => 'ĝ',
        'h' => 'ĥ',
        'i' => 'í',
        'j' => 'ĵ',
        'k' => 'ķ',
        'l' => 'ļ',
        'm' => 'ɱ',
        'n' => 'ñ',
        'o' => 'ö',
        'p' => 'ƥ',
        'q' => 'ɋ',
        'r' => 'ŕ',
        's' => 'š',
        't' => 'ţ',
        'u' => 'ü',
        'v' => 'ṽ',
        'w' => 'ŵ',
        'x' => 'ẋ',
        'y' => 'ý',
        'z' => 'ž',
        'A' => 'Á',
        'B' => 'Ɓ',
        'C' => 'Ç',
        'D' => 'Ď',
        'E' => 'É',
        'F' => 'Ƒ',
        'G' => 'Ĝ',
        'H' => 'Ĥ',
        'I' => 'Í',
        'J' => 'Ĵ',
        'K' => 'Ķ',
        'L' => 'Ļ',
        'M' => 'Ṁ',
        'N' => 'Ñ',
        'O' => 'Ö',
        'P' => 'Ƥ',
        'Q' => 'Ɋ',
        'R' => 'Ŕ',
        'S' => 'Š',
        'T' => 'Ţ',
        'U' => 'Ü',
        'V' => 'Ṽ',
        'W' => 'Ŵ',
        'X' => 'Ẋ',
        'Y' => 'Ý',
        'Z' => 'Ž',
        other => other,
    }
}

/// Appends mapped literal text while respecting `budget`; returns whether the
/// whole fragment fit.
fn push_mapped(text: &str, out: &mut String, budget: usize) -> bool {
    for character in text.chars() {
        let mapped = pseudo_char(character);
        let mut buffer = [0_u8; 4];
        let encoded = mapped.encode_utf8(&mut buffer);
        if out.len().saturating_add(encoded.len()) > budget {
            return false;
        }
        out.push(mapped);
    }
    true
}

/// Pseudo-localizes `text` as a format template fragment without adding outer
/// brackets. `depth` bounds nested `plural`/`ordinal`/`select` choice recursion.
fn push_fragment(text: &str, out: &mut String, budget: usize, depth: usize) -> bool {
    let bytes = text.as_bytes();
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'{' => {
                if bytes.get(index + 1) == Some(&b'{') {
                    if out.len().saturating_add(2) > budget {
                        return false;
                    }
                    out.push_str("{{");
                    index += 2;
                    continue;
                }
                let Some(close) = matching_brace(bytes, index) else {
                    if out.len().saturating_add(1) > budget {
                        return false;
                    }
                    out.push('{');
                    index += 1;
                    continue;
                };
                let raw = &text[index..=close];
                let body = &text[index + 1..close];
                let rebuilt = if depth < super::MAX_LOCALIZATION_FORMAT_DEPTH {
                    parse_directive(body)
                        .and_then(|directive| transform_directive(directive, depth))
                } else {
                    None
                };
                if let Some(rebuilt) = rebuilt {
                    if out.len().saturating_add(rebuilt.len()) > budget {
                        return false;
                    }
                    out.push_str(&rebuilt);
                } else {
                    if out.len().saturating_add(raw.len()) > budget {
                        return false;
                    }
                    out.push_str(raw);
                }
                index = close + 1;
            }
            b'}' => {
                if bytes.get(index + 1) == Some(&b'}') {
                    if out.len().saturating_add(2) > budget {
                        return false;
                    }
                    out.push_str("}}");
                    index += 2;
                } else {
                    if out.len().saturating_add(1) > budget {
                        return false;
                    }
                    out.push('}');
                    index += 1;
                }
            }
            b'<' => {
                // Recognised rich-text tags are structural like format
                // directives: keep the tag verbatim and only map the text
                // between tags. Malformed or non-tag `<` still maps literally.
                if let Some(length) = super::super::ui_scene::rich_text_tag_len(text, index) {
                    if out.len().saturating_add(length) > budget {
                        return false;
                    }
                    out.push_str(&text[index..index + length]);
                    index += length;
                } else {
                    if out.len().saturating_add(1) > budget {
                        return false;
                    }
                    out.push('<');
                    index += 1;
                }
            }
            _ => {
                let start = index;
                index += 1;
                while index < bytes.len()
                    && bytes[index] != b'{'
                    && bytes[index] != b'}'
                    && bytes[index] != b'<'
                {
                    index += 1;
                }
                if !push_mapped(&text[start..index], out, budget) {
                    return false;
                }
            }
        }
    }
    true
}

/// Rebuilds a `plural`/`ordinal`/`select` directive with pseudo-localized
/// choice bodies. The authored `ordinal`/`selectordinal` keyword is preserved.
/// Returns `None` for directives that must stay verbatim (`number`, date/time
/// and currency) or when the template is already at the formatter's nesting
/// limit.
fn transform_directive(directive: Directive<'_>, depth: usize) -> Option<String> {
    let (name, kind, choices) = match directive {
        Directive::Plural { name, choices } => (name, "plural", choices),
        Directive::Ordinal {
            name,
            choices,
            keyword,
        } => (name, keyword, choices),
        Directive::Select { name, choices } => (name, "select", choices),
        Directive::Number { .. } | Directive::DateTime { .. } | Directive::Currency { .. } => {
            return None;
        }
    };
    let mut rebuilt = String::new();
    rebuilt.push('{');
    rebuilt.push_str(name);
    rebuilt.push(':');
    rebuilt.push_str(kind);
    rebuilt.push(',');
    for (index, (key, body)) in choices.into_iter().enumerate() {
        if index > 0 {
            rebuilt.push('|');
        }
        rebuilt.push_str(key);
        rebuilt.push('=');
        if !push_fragment(body, &mut rebuilt, usize::MAX, depth + 1) {
            return None;
        }
    }
    rebuilt.push('}');
    Some(rebuilt)
}

/// Truncates an already formatted pseudo-localized string at the text budget.
/// The normal formatter can expand arguments beyond the template size, so its
/// result is capped again after substitution.
pub(super) fn bound_pseudo_formatted_text(mut text: String) -> String {
    if text.len() <= MAX_LOCALIZATION_TEXT_BYTES {
        return text;
    }
    let mut end = MAX_LOCALIZATION_TEXT_BYTES;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn mapping_covers_ascii_letters_and_keeps_other_characters() {
        assert_eq!(pseudo_localize_text("Hello, {name}!"), "[Ĥéļļö, {name}!]");
        assert_eq!(
            pseudo_localize_text("abcdefghijklmnopqrstuvwxyz"),
            "[áƀçďéƒĝĥíĵķļɱñöƥɋŕšţüṽŵẋýž]"
        );
        assert_eq!(
            pseudo_localize_text("ABCDEFGHIJKLMNOPQRSTUVWXYZ"),
            "[ÁƁÇĎÉƑĜĤÍĴĶĻṀÑÖƤɊŔŠŢÜṼŴẊÝŽ]"
        );
        assert_eq!(
            pseudo_localize_text("42, Привет! — 中文 😀"),
            "[42, Привет! — 中文 😀]"
        );
        assert_eq!(pseudo_localize_text(""), "[]");
    }

    #[test]
    fn recognised_color_tags_stay_verbatim_while_their_text_is_pseudo_localized() {
        assert_eq!(
            pseudo_localize_text("Hi <color=#FF0000>Red</color> {name}"),
            "[Ĥí <color=#FF0000>Ŕéď</color> {name}]"
        );
        assert_eq!(
            pseudo_localize_text("<COLOR = red>Play</Color > and </color>"),
            "[<COLOR = red>Ƥļáý</Color > áñď </color>]"
        );
        // Malformed/non-rich angle text keeps the legacy mapping behaviour.
        assert_eq!(
            pseudo_localize_text("<color=nope>Ab</color>"),
            "[<çöļöŕ=ñöƥé>Áƀ</color>]"
        );
    }

    #[test]
    fn placeholders_directives_and_escaped_braces_are_preserved() {
        let pseudo = pseudo_localize_text("{{x}} {name} {count:number,0.0}");
        assert_eq!(pseudo, "[{{ẋ}} {name} {count:number,0.0}]");

        let plural = pseudo_localize_text(
            "{count:plural,one={count} apple|few={count} apples|other={count} apples}",
        );
        assert_eq!(
            plural,
            "[{count:plural,one={count} áƥƥļé|few={count} áƥƥļéš|other={count} áƥƥļéš}]"
        );
        let args = BTreeMap::from([("count".to_owned(), "1".to_owned())]);
        assert_eq!(
            super::super::format_localized_text_for_locale(&plural, &args, Some("en")),
            "[1 áƥƥļé]"
        );

        let select = pseudo_localize_text("{gender:select,male=He|female=She|other=They}");
        assert_eq!(select, "[{gender:select,male=Ĥé|female=Šĥé|other=Ţĥéý}]");
        let args = BTreeMap::from([("gender".to_owned(), "male".to_owned())]);
        assert_eq!(
            super::super::format_localized_text_for_locale(&select, &args, None),
            "[Ĥé]"
        );
        // Argument values are substituted after the transform and stay exact.
        assert_eq!(
            super::super::format_localized_text_for_locale(
                &pseudo_localize_text("Hello, {name}!"),
                &BTreeMap::from([("name".to_owned(), "Ada".to_owned())]),
                None,
            ),
            "[Ĥéļļö, Ada!]"
        );
        assert_eq!(
            pseudo_localize_text("{missing} { name } {unterminated {name}"),
            "[{missing} { name } {üñţéŕɱíñáţéď {name}]"
        );
    }

    #[test]
    fn date_time_and_currency_directives_stay_verbatim_with_their_digits() {
        assert_eq!(
            pseudo_localize_text("{when:date} {when:time,HH:mm} {amount:currency,EUR}"),
            "[{when:date} {when:time,HH:mm} {amount:currency,EUR}]"
        );
        assert_eq!(
            pseudo_localize_text("{when:date,yyyy-MM-dd'T'HH:mm} {when:datetime,short}"),
            "[{when:date,yyyy-MM-dd'T'HH:mm} {when:datetime,short}]"
        );
        let localized = pseudo_localize_text("Due {when:date}; pay {amount:currency,USD}");
        assert_eq!(localized, "[Ďüé {when:date}; ƥáý {amount:currency,USD}]");
        let arguments = BTreeMap::from([
            ("when".to_owned(), "2024-02-29T07:05:06Z".to_owned()),
            ("amount".to_owned(), "1234.5".to_owned()),
        ]);
        assert_eq!(
            super::super::format_localized_text_for_locale(&localized, &arguments, Some("en-US")),
            "[Ďüé 2024-02-29; ƥáý $1,234.50]"
        );
    }

    #[test]
    fn mapping_is_deterministic_and_bounded() {
        let text = "A {name} of 42 apples";
        assert_eq!(pseudo_localize_text(text), pseudo_localize_text(text));

        let long = "a".repeat(MAX_LOCALIZATION_TEXT_BYTES);
        let bounded = pseudo_localize_text(&long);
        assert_eq!(bounded.len(), MAX_LOCALIZATION_TEXT_BYTES);
        assert!(bounded.is_char_boundary(bounded.len()));
        assert!(bounded.starts_with('['));
        assert!(bounded.ends_with(']'));

        // A placeholder that does not fit in the remaining budget is dropped
        // whole rather than left malformed.
        let mut text = "a".repeat(MAX_LOCALIZATION_TEXT_BYTES - 8);
        text.push_str("{name}");
        let bounded = pseudo_localize_text(&text);
        assert!(bounded.len() <= MAX_LOCALIZATION_TEXT_BYTES);
        assert!(!bounded.contains("{na"), "{bounded}");
        assert!(bounded.starts_with('['));
        assert!(bounded.ends_with(']'));

        // Deeply nested directives are bounded by the formatter depth and
        // cannot panic or recurse without limit.
        let mut nested = String::new();
        for _ in 0..64 {
            nested.push_str("{g:select,male=");
        }
        nested.push_str("Hi");
        for _ in 0..64 {
            nested.push('}');
        }
        let bounded = pseudo_localize_text(&nested);
        assert!(bounded.len() <= MAX_LOCALIZATION_TEXT_BYTES);
        assert!(bounded.starts_with('['));
        assert!(bounded.ends_with(']'));

        // Malformed and unbalanced format syntax stays literal and never panics.
        for malformed in [
            "{",
            "}",
            "{{",
            "}}",
            "{a:plural,one=",
            "{a:ordinal,one=",
            "{a:select,x=}",
            "{{name",
            "{a:plural,one={b:select,x=y|z=w}}",
            "{a:ordinal,one={b:selectordinal,x=y|z=w}}",
        ] {
            let output = pseudo_localize_text(malformed);
            assert!(output.len() <= MAX_LOCALIZATION_TEXT_BYTES, "{malformed}");
            assert_eq!(output, pseudo_localize_text(malformed));
            let _ = super::super::format_localized_text_for_locale(&output, &BTreeMap::new(), None);
        }
    }

    #[test]
    fn ordinal_directives_preserve_their_keyword_and_pseudo_choice_bodies() {
        let ordinal = pseudo_localize_text("{n:ordinal,one={n}st|two={n}nd|few={n}rd|other={n}th}");
        assert_eq!(
            ordinal,
            "[{n:ordinal,one={n}šţ|two={n}ñď|few={n}ŕď|other={n}ţĥ}]"
        );
        let args = BTreeMap::from([("n".to_owned(), "22".to_owned())]);
        assert_eq!(
            super::super::format_localized_text_for_locale(&ordinal, &args, Some("en")),
            "[22ñď]"
        );

        // The `selectordinal` alias is preserved as authored, including its
        // recursively pseudo-localized choice bodies.
        let alias = pseudo_localize_text("{n:selectordinal,one={n}st|other={n}th}");
        assert_eq!(alias, "[{n:selectordinal,one={n}šţ|other={n}ţĥ}]");
        let args = BTreeMap::from([("n".to_owned(), "1".to_owned())]);
        assert_eq!(
            super::super::format_localized_text_for_locale(&alias, &args, Some("en")),
            "[1šţ]"
        );

        let nested = pseudo_localize_text(
            "{gender:select,male={n:ordinal,one=He came {n}st|other=He came {n}th}|other=They came {n}th}",
        );
        assert_eq!(
            nested,
            "[{gender:select,male={n:ordinal,one=Ĥé çáɱé {n}šţ|other=Ĥé çáɱé {n}ţĥ}|other=Ţĥéý çáɱé {n}ţĥ}]"
        );
        let args = BTreeMap::from([
            ("gender".to_owned(), "male".to_owned()),
            ("n".to_owned(), "21".to_owned()),
        ]);
        assert_eq!(
            super::super::format_localized_text_for_locale(&nested, &args, Some("en")),
            "[Ĥé çáɱé 21šţ]"
        );

        // Ordinal choice bodies containing plural directives are transformed
        // recursively too (the ordinal keyword stays verbatim).
        let plural_inside = pseudo_localize_text(
            "{n:ordinal,one={count:plural,one=one apple|other={count} apples}|other={count:plural,one=other apple|other={count} apples}}",
        );
        assert_eq!(
            plural_inside,
            "[{n:ordinal,one={count:plural,one=öñé áƥƥļé|other={count} áƥƥļéš}|other={count:plural,one=öţĥéŕ áƥƥļé|other={count} áƥƥļéš}}]"
        );
        let args = BTreeMap::from([
            ("n".to_owned(), "1".to_owned()),
            ("count".to_owned(), "2".to_owned()),
        ]);
        assert_eq!(
            super::super::format_localized_text_for_locale(&plural_inside, &args, Some("en")),
            "[2 áƥƥļéš]"
        );
    }
}
