//! Bounded SmartFormat-style formatting for localization templates.
//!
//! The legacy `{name}` substitution, `{{`/`}}` brace escaping and the
//! "missing placeholders stay literal" rule are unchanged. In addition a
//! placeholder may start with a name, a colon and one of three directives:
//!
//! ```text
//! {count:plural,one={count} apple|few={count} apples|many={count} apples|other={count} apples}
//! {gender:select,male=He|female=She|other=They}
//! {distance:number} {ratio:number,0.0} {amount:number,#,##0.00}
//! ```
//!
//! * `plural` selects a CLDR cardinal category from the argument text and the
//!   **locale that supplied the translation** (see [`cardinal_plural_category`]).
//!   `en`, `ru`, `uk`, `be`, `pl`, `cs`, `sk` and `ar` have exact CLDR rules;
//!   every other language uses the one/other fallback. A missing category
//!   falls back to `other`, then to the literal placeholder. A non-numeric
//!   argument falls back to `other` when present.
//! * `select` matches the argument text against a category key (exact first,
//!   then ASCII case-insensitive), then falls back to `other`, then literal.
//! * `number` parses a finite number and prints it. The optional format spec
//!   accepts `0`/`0.0`/`0.00` (fixed decimals), `#,##0.0`-style comma grouping
//!   and a leading `+` for an explicit positive sign. Unsupported specs leave
//!   the placeholder literal. Dates and currency symbols are not implemented.
//!
//! Category bodies are templates themselves: nested placeholders work, and a
//! literal brace can be written as a balanced `{{` / `}}` pair just like at
//! the top level. Nesting deeper than [`MAX_LOCALIZATION_FORMAT_DEPTH`] leaves
//! the remaining extended placeholder literal. Output is truncated at a UTF-8
//! boundary at [`MAX_LOCALIZATION_FORMATTED_BYTES`]. Malformed directives and
//! unbalanced braces never panic; they are emitted as authored. Substituted
//! argument values are never re-scanned, so arguments cannot execute or
//! recursively expand syntax.

use std::collections::BTreeMap;

/// Maximum number of nested plural/select expansions.
pub const MAX_LOCALIZATION_FORMAT_DEPTH: usize = 8;
/// Hard cap for one formatted string, aligned with the scene UI text budget.
pub const MAX_LOCALIZATION_FORMATTED_BYTES: usize = 65_536;
const MAX_NUMBER_DECIMALS: usize = 12;

/// CLDR cardinal plural categories understood by the formatter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PluralCategory {
    Zero,
    One,
    Two,
    Few,
    Many,
    Other,
}

impl PluralCategory {
    /// The lowercase category key used in a `plural` choice list.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Zero => "zero",
            Self::One => "one",
            Self::Two => "two",
            Self::Few => "few",
            Self::Many => "many",
            Self::Other => "other",
        }
    }
}

/// Returns the CLDR cardinal plural category for a finite numeric value.
///
/// A `value` with a fractional part counts as having visible fraction digits;
/// integral values (including `1.0` as an `f64`) follow the integer rules.
/// String arguments passed to the formatter keep their authored fraction
/// digits (`1.0` has one visible digit and is `other` in English).
#[must_use]
pub fn cardinal_plural_category(locale: &str, value: f64) -> PluralCategory {
    if !value.is_finite() {
        return PluralCategory::Other;
    }
    plural_category(locale, value, u32::from(value.fract() != 0.0))
}

fn plural_category(locale: &str, value: f64, visible_fraction_digits: u32) -> PluralCategory {
    let language = locale.split(['-', '_']).next().unwrap_or("");
    let n = value.abs();
    let i = n.trunc();
    let v = visible_fraction_digits;
    let i_mod10 = i % 10.0;
    let i_mod100 = i % 100.0;
    let n_mod100 = n % 100.0;

    if language.eq_ignore_ascii_case("ru")
        || language.eq_ignore_ascii_case("uk")
        || language.eq_ignore_ascii_case("be")
    {
        if v == 0 && i_mod10 == 1.0 && i_mod100 != 11.0 {
            PluralCategory::One
        } else if v == 0 && (2.0..=4.0).contains(&i_mod10) && !(12.0..=14.0).contains(&i_mod100) {
            PluralCategory::Few
        } else if v == 0 && (i_mod10 == 0.0 || i_mod10 >= 5.0 || (11.0..=14.0).contains(&i_mod100))
        {
            PluralCategory::Many
        } else {
            PluralCategory::Other
        }
    } else if language.eq_ignore_ascii_case("pl") {
        if v == 0 && i == 1.0 {
            PluralCategory::One
        } else if v == 0 && (2.0..=4.0).contains(&i_mod10) && !(12.0..=14.0).contains(&i_mod100) {
            PluralCategory::Few
        } else if v == 0 && (i_mod10 <= 1.0 || i_mod10 >= 5.0 || (12.0..=14.0).contains(&i_mod100))
        {
            PluralCategory::Many
        } else {
            PluralCategory::Other
        }
    } else if language.eq_ignore_ascii_case("cs") || language.eq_ignore_ascii_case("sk") {
        if v == 0 && i == 1.0 {
            PluralCategory::One
        } else if v == 0 && (2.0..=4.0).contains(&i) {
            PluralCategory::Few
        } else if v != 0 {
            PluralCategory::Many
        } else {
            PluralCategory::Other
        }
    } else if language.eq_ignore_ascii_case("ar") {
        if n == 0.0 {
            PluralCategory::Zero
        } else if n == 1.0 {
            PluralCategory::One
        } else if n == 2.0 {
            PluralCategory::Two
        } else if (3.0..=10.0).contains(&n_mod100) {
            PluralCategory::Few
        } else if (11.0..=99.0).contains(&n_mod100) {
            PluralCategory::Many
        } else {
            PluralCategory::Other
        }
    } else if i == 1.0 && v == 0 {
        PluralCategory::One
    } else {
        PluralCategory::Other
    }
}

fn visible_fraction_digits(raw: &str) -> u32 {
    let mantissa = raw.split(['e', 'E']).next().unwrap_or(raw);
    let Some((_, fraction)) = mantissa.split_once('.') else {
        return 0;
    };
    fraction
        .bytes()
        .take_while(u8::is_ascii_digit)
        .count()
        .try_into()
        .unwrap_or(u32::MAX)
}

fn plural_category_from_text(locale: &str, raw: &str) -> Option<PluralCategory> {
    let value: f64 = raw.trim().parse().ok()?;
    if !value.is_finite() {
        return None;
    }
    let mut visible = visible_fraction_digits(raw.trim());
    if visible == 0 && value.fract() != 0.0 {
        visible = 1;
    }
    Some(plural_category(locale, value, visible))
}

pub(super) enum Directive<'a> {
    Plural {
        name: &'a str,
        choices: Vec<(&'a str, &'a str)>,
    },
    Select {
        name: &'a str,
        choices: Vec<(&'a str, &'a str)>,
    },
    Number {
        name: &'a str,
        pattern: Option<&'a str>,
    },
}

pub(super) fn parse_directive(body: &str) -> Option<Directive<'_>> {
    let (name, rest) = body.split_once(':')?;
    let name = name.trim();
    if name.is_empty() || name.chars().any(char::is_whitespace) {
        return None;
    }
    let (kind, rest) = match rest.split_once(',') {
        Some((kind, rest)) => (kind.trim(), Some(rest)),
        None => (rest.trim(), None),
    };
    match kind {
        "plural" => Some(Directive::Plural {
            name,
            choices: parse_choices(rest?)?,
        }),
        "select" => Some(Directive::Select {
            name,
            choices: parse_choices(rest?)?,
        }),
        "number" => Some(Directive::Number {
            name,
            pattern: rest.map(str::trim).filter(|pattern| !pattern.is_empty()),
        }),
        _ => None,
    }
}

fn parse_choices(rest: &str) -> Option<Vec<(&str, &str)>> {
    let mut choices = Vec::new();
    for part in split_top_level(rest, b'|') {
        let (key, value) = split_top_level_once(part, b'=')?;
        let key = key.trim();
        if key.is_empty()
            || !key
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
        {
            return None;
        }
        choices.push((key, value));
    }
    (!choices.is_empty()).then_some(choices)
}

/// Splits on `separator` only where no brace nesting is active.
fn split_top_level(text: &str, separator: u8) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0_i32;
    let mut start = 0_usize;
    for (index, byte) in text.bytes().enumerate() {
        match byte {
            b'{' => depth += 1,
            b'}' => depth = (depth - 1).max(0),
            byte if byte == separator && depth == 0 => {
                parts.push(&text[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
}

fn split_top_level_once(text: &str, separator: u8) -> Option<(&str, &str)> {
    let mut depth = 0_i32;
    for (index, byte) in text.bytes().enumerate() {
        match byte {
            b'{' => depth += 1,
            b'}' => depth = (depth - 1).max(0),
            byte if byte == separator && depth == 0 => {
                return Some((&text[..index], &text[index + 1..]));
            }
            _ => {}
        }
    }
    None
}

/// Finds the `}` matching the `{` at `open`, ignoring escaped or malformed braces.
pub(super) fn matching_brace(bytes: &[u8], open: usize) -> Option<usize> {
    let mut depth = 0_usize;
    let mut index = open;
    while index < bytes.len() {
        match bytes[index] {
            b'{' => depth += 1,
            b'}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
        index += 1;
    }
    None
}

fn choice<'a>(choices: &[(&str, &'a str)], key: &str) -> Option<&'a str> {
    choices
        .iter()
        .find_map(|(candidate, body)| candidate.eq_ignore_ascii_case(key).then_some(*body))
}

/// Appends at most the remaining output budget; returns whether room is left.
fn push_bounded(out: &mut String, text: &str) -> bool {
    let remaining = MAX_LOCALIZATION_FORMATTED_BYTES.saturating_sub(out.len());
    if text.len() <= remaining {
        out.push_str(text);
    } else {
        let mut end = remaining.min(text.len());
        while end > 0 && !text.is_char_boundary(end) {
            end -= 1;
        }
        out.push_str(&text[..end]);
    }
    out.len() < MAX_LOCALIZATION_FORMATTED_BYTES
}

fn group_thousands(digits: &str) -> String {
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, character) in digits.char_indices() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(character);
    }
    grouped
}

fn default_number(value: f64) -> String {
    if value == 0.0 {
        "0".to_owned()
    } else {
        format!("{value}")
    }
}

fn format_number_value(raw: &str, pattern: Option<&str>) -> Option<String> {
    let value: f64 = raw.trim().parse().ok()?;
    if !value.is_finite() {
        return None;
    }
    let Some(pattern) = pattern.map(str::trim).filter(|pattern| !pattern.is_empty()) else {
        return Some(default_number(value));
    };
    let (force_plus, pattern) = match pattern.strip_prefix('+') {
        Some(rest) => (true, rest),
        None => (false, pattern),
    };
    let (integer_pattern, fraction_pattern) = match pattern.split_once('.') {
        Some((integer, fraction)) => (integer, Some(fraction)),
        None => (pattern, None),
    };
    if integer_pattern.is_empty()
        || !integer_pattern
            .bytes()
            .all(|byte| matches!(byte, b'0' | b'#' | b','))
        || !integer_pattern.bytes().any(|byte| byte == b'0')
    {
        return None;
    }
    let grouping = integer_pattern.contains(',');
    let decimals = match fraction_pattern {
        None => 0,
        Some(fraction) => {
            if fraction.is_empty()
                || fraction.len() > MAX_NUMBER_DECIMALS
                || !fraction.bytes().all(|byte| byte == b'0')
            {
                return None;
            }
            fraction.len()
        }
    };

    let digits = format!("{:.*}", decimals, value.abs());
    let (integer_digits, fraction_digits) = match digits.split_once('.') {
        Some((integer, fraction)) => (integer, Some(fraction)),
        None => (digits.as_str(), None),
    };
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    let rounded_nonzero = digits
        .bytes()
        .any(|byte| byte.is_ascii_digit() && byte != b'0');
    if value < 0.0 && rounded_nonzero {
        out.push('-');
    } else if force_plus && value >= 0.0 {
        out.push('+');
    }
    if grouping {
        out.push_str(&group_thousands(integer_digits));
    } else {
        out.push_str(integer_digits);
    }
    if let Some(fraction) = fraction_digits {
        out.push('.');
        out.push_str(fraction);
    }
    Some(out)
}

struct LocalizationFormatter<'a> {
    arguments: &'a BTreeMap<String, String>,
    locale: &'a str,
}

impl LocalizationFormatter<'_> {
    /// Renders `template` into `out`; returns `false` once the byte cap is full.
    fn render(&self, template: &str, depth: usize, out: &mut String) -> bool {
        let bytes = template.as_bytes();
        let mut index = 0_usize;
        while index < bytes.len() {
            if out.len() >= MAX_LOCALIZATION_FORMATTED_BYTES {
                return false;
            }
            match bytes[index] {
                b'{' => {
                    if bytes.get(index + 1) == Some(&b'{') {
                        if !push_bounded(out, "{") {
                            return false;
                        }
                        index += 2;
                        continue;
                    }
                    let Some(close) = matching_brace(bytes, index) else {
                        if !push_bounded(out, "{") {
                            return false;
                        }
                        index += 1;
                        continue;
                    };
                    let body = &template[index + 1..close];
                    let raw = &template[index..=close];
                    if body.is_empty() {
                        if !push_bounded(out, raw) {
                            return false;
                        }
                        index = close + 1;
                        continue;
                    }
                    match parse_directive(body) {
                        Some(directive) => {
                            if !self.expand_directive(directive, raw, depth, out) {
                                return false;
                            }
                        }
                        None => {
                            if let Some(value) = self.arguments.get(body) {
                                if !push_bounded(out, value) {
                                    return false;
                                }
                            } else if !push_bounded(out, raw) {
                                return false;
                            }
                        }
                    }
                    index = close + 1;
                }
                b'}' => {
                    if bytes.get(index + 1) == Some(&b'}') {
                        index += 2;
                    } else {
                        index += 1;
                    }
                    if !push_bounded(out, "}") {
                        return false;
                    }
                }
                _ => {
                    let start = index;
                    index += 1;
                    while index < bytes.len() && bytes[index] != b'{' && bytes[index] != b'}' {
                        index += 1;
                    }
                    if !push_bounded(out, &template[start..index]) {
                        return false;
                    }
                }
            }
        }
        out.len() < MAX_LOCALIZATION_FORMATTED_BYTES
    }

    fn expand_directive(
        &self,
        directive: Directive<'_>,
        raw: &str,
        depth: usize,
        out: &mut String,
    ) -> bool {
        match directive {
            Directive::Plural { name, choices } => {
                let Some(value) = self.arguments.get(name) else {
                    return push_bounded(out, raw);
                };
                let selected = match plural_category_from_text(self.locale, value) {
                    Some(category) => {
                        choice(&choices, category.as_str()).or_else(|| choice(&choices, "other"))
                    }
                    None => choice(&choices, "other"),
                };
                let Some(body) = selected else {
                    return push_bounded(out, raw);
                };
                if depth >= MAX_LOCALIZATION_FORMAT_DEPTH {
                    return push_bounded(out, raw);
                }
                self.render(body, depth + 1, out)
            }
            Directive::Select { name, choices } => {
                let Some(value) = self.arguments.get(name) else {
                    return push_bounded(out, raw);
                };
                let value = value.trim();
                let selected = choices
                    .iter()
                    .find_map(|(candidate, body)| (*candidate == value).then_some(*body))
                    .or_else(|| choice(&choices, value))
                    .or_else(|| choice(&choices, "other"));
                let Some(body) = selected else {
                    return push_bounded(out, raw);
                };
                if depth >= MAX_LOCALIZATION_FORMAT_DEPTH {
                    return push_bounded(out, raw);
                }
                self.render(body, depth + 1, out)
            }
            Directive::Number { name, pattern } => {
                let Some(value) = self.arguments.get(name) else {
                    return push_bounded(out, raw);
                };
                let Some(formatted) = format_number_value(value, pattern) else {
                    return push_bounded(out, raw);
                };
                push_bounded(out, &formatted)
            }
        }
    }
}

/// Formats a localization template with optional locale-specific plural rules.
///
/// `locale` is the locale that supplied the translation (for example the tag
/// returned by `LocalizationTable::resolve_in_locale`), not necessarily the
/// requested locale when lookup fell back. `None` uses the generic one/other
/// rules, which match English for integers.
#[must_use]
pub fn format_localized_text_for_locale(
    template: &str,
    arguments: &BTreeMap<String, String>,
    locale: Option<&str>,
) -> String {
    let mut out = String::with_capacity(template.len().min(MAX_LOCALIZATION_FORMATTED_BYTES));
    let formatter = LocalizationFormatter {
        arguments,
        locale: locale.unwrap_or("en"),
    };
    formatter.render(template, 0, &mut out);
    out
}

/// Replace `{name}` placeholders and bounded SmartFormat-style directives.
///
/// This entry point keeps its original signature and uses the generic
/// one/other plural rules (equivalent to English for integers). Use
/// [`format_localized_text_for_locale`] to apply another language's CLDR
/// cardinal rules. See the module documentation for the supported syntax.
/// Substituted argument values are never rescanned, malformed placeholders
/// stay literal, and missing arguments are not an error.
#[must_use]
pub fn format_localized_text(template: &str, arguments: &BTreeMap<String, String>) -> String {
    format_localized_text_for_locale(template, arguments, None)
}
