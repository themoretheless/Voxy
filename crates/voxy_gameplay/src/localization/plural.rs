//! CLDR 48.1 cardinal and ordinal plural category selection.
//!
//! [`cardinal_plural_category`] and [`ordinal_plural_category`] select a
//! [`PluralCategory`] for a numeric value. The formatter uses the same rules
//! with operands parsed from the authored argument text, so visible fraction
//! digits such as `1.0` vs `1` are preserved.
//!
//! Cardinal rules cover the original `en`, `ru`, `uk`, `be`, `pl`, `cs`, `sk`
//! and `ar` set unchanged, and add `fr`, `es`, `it`, `pt` (with a `pt-PT`
//! override), `nl`, `sv`, `da`, `no`/`nb`/`nn`, `fi`, `et`, `hu`, `tr`, `el`,
//! `he`, `hi`, `id`/`ms`, `ja`, `zh`, `ko`, `vi`, `th`, `fa`, `ro`, `bg`,
//! `hr`/`sr`/`bs`, `lt`, `lv`, `sl` and `cy`. `id`, `ms`, `ja`, `zh`, `ko`,
//! `vi` and `th` are other-only. Languages without an explicit rule use the
//! generic one/other fallback (`i = 1` and no visible fraction digits).
//!
//! Ordinal rules cover `en`, `fr`, `it`, `sv`, `hu`, `hi`, `ms`, `vi`, `ro`,
//! `uk`, `be` and `cy`; every other language (including `ru`, `es` and `bg`)
//! falls back to [`PluralCategory::Other`]. `cy` is the only covered ordinal
//! language that emits `zero`, so the six-category choice list can be
//! exercised.
//!
//! # Operands and decimals
//!
//! The rules follow the CLDR integer operands `n` (absolute value) and `i`
//! (integer part) and, where needed, the fraction operands `v` (visible
//! fraction digits), `t` (visible fraction digits without trailing zeros) and
//! `f` (the fraction digits as an integer; rules only need it modulo 10 and
//! 100). Template arguments derive those operands from the authored text, so
//! `1.0` has one visible fraction digit and `1.00` has two. The `f64` helpers
//! derive them from the shortest decimal representation of the value (`1.5`
//! has one fraction digit and `f = 5`; `1.0` has none), so an integral `f64`
//! follows integer rules while a string such as `"1.0"` can differ: English
//! cardinal `1` is `one`, but the template argument `"1.0"` is `other`.
//!
//! Compact-decimal exponent operands (`e`, `c`) are not modelled. For `fr`,
//! `es`, `it` and `pt` the `many` rule is applied to plain values whose
//! integer part is a non-zero multiple of one million and whose visible
//! fraction digits are zero.
//!
//! `ar` keeps its pre-existing decimal behaviour: its `n % 100` range tests
//! also accept fractional values inside the range (`3.5` is `few`). Its
//! integer results match CLDR 48.1, but some decimals differ.
//!
//! Ordinal rules use the absolute numeric value `n`, so `-1` is `one` in
//! English, `1.5` is `other` while `1.0` is `one`. Non-finite values return
//! [`PluralCategory::Other`].

use super::format::locale_parts;

/// CLDR plural categories understood by the formatter.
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
    /// The lowercase category key used in a `plural` or `ordinal` choice list.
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
/// Negative values use their absolute value. Integral values follow integer
/// rules; a fractional value derives `v`, `t` and `f` from its shortest
/// decimal representation (see the module documentation). Non-finite values
/// return [`PluralCategory::Other`].
///
/// Languages without an explicit rule use the generic one/other fallback:
/// an integral value of `1` is `one` and everything else is `other`. Note
/// that the `f64` value `1.0` is integral here and is `one`; use the
/// formatter for an authored `"1.0"` argument, which has a visible fraction
/// digit and is `other`.
#[must_use]
pub fn cardinal_plural_category(locale: &str, value: f64) -> PluralCategory {
    operands_from_number(value).map_or(PluralCategory::Other, |operands| {
        cardinal_category(locale, operands)
    })
}

/// Returns the CLDR ordinal plural category for a finite numeric value.
///
/// Negative values use their absolute value (`-1` is `one` in English). The
/// rules follow the CLDR `n` operand, so `1.5` is `other` in English while
/// `1.0` is `one`. Non-finite values and languages without an ordinal rule
/// return [`PluralCategory::Other`].
#[must_use]
pub fn ordinal_plural_category(locale: &str, value: f64) -> PluralCategory {
    if !value.is_finite() {
        return PluralCategory::Other;
    }
    ordinal_category(locale, value.abs())
}

pub(super) fn cardinal_plural_category_from_text(
    locale: &str,
    raw: &str,
) -> Option<PluralCategory> {
    operands_from_text(raw).map(|operands| cardinal_category(locale, operands))
}

/// The CLDR plural operands used by the cardinal rules.
#[derive(Clone, Copy)]
struct Operands {
    n: f64,
    i: f64,
    v: u32,
    t: u32,
    f_mod10: u32,
    f_mod100: u32,
    f_nonzero: bool,
}

fn operands_from_number(value: f64) -> Option<Operands> {
    if !value.is_finite() {
        return None;
    }
    let value = value.abs();
    let rendered = format!("{value}");
    let digits = rendered
        .split_once('.')
        .map_or("", |(_, fraction)| fraction);
    Some(operands_from_parts(value, digits))
}

fn operands_from_text(raw: &str) -> Option<Operands> {
    let text = raw.trim();
    let value: f64 = text.parse().ok()?;
    if !value.is_finite() {
        return None;
    }
    let digits = authored_fraction_digits(text);
    if digits.is_empty() && value.fract() != 0.0 {
        // Scientific input such as `1e-3`: fall back to the shortest decimal
        // form so fraction-based rules still see the real answer digits.
        return operands_from_number(value);
    }
    Some(operands_from_parts(value, digits))
}

/// Fraction digits as authored (digits only, exponent and sign stripped).
fn authored_fraction_digits(text: &str) -> &str {
    let mantissa = text.split(['e', 'E']).next().unwrap_or(text);
    let fraction = mantissa
        .split_once('.')
        .map_or("", |(_, fraction)| fraction);
    let count = fraction.bytes().take_while(u8::is_ascii_digit).count();
    &fraction[..count]
}

fn operands_from_parts(value: f64, fraction_digits: &str) -> Operands {
    let n = value.abs();
    let i = n.trunc();
    let digits = fraction_digits.as_bytes();
    let v = u32::try_from(digits.len()).unwrap_or(u32::MAX);
    let trailing_zeros = digits
        .iter()
        .rev()
        .take_while(|byte| **byte == b'0')
        .count();
    let t = u32::try_from(digits.len() - trailing_zeros).unwrap_or(0);
    let mut f_mod100 = 0_u32;
    let mut f_nonzero = false;
    for &byte in digits {
        let digit = u32::from(byte - b'0');
        f_nonzero |= digit != 0;
        f_mod100 = (f_mod100 * 10 + digit) % 100;
    }
    Operands {
        n,
        i,
        v,
        t,
        f_mod10: f_mod100 % 10,
        f_mod100,
        f_nonzero,
    }
}

fn in_integer_range(value: f64, low: f64, high: f64) -> bool {
    value.fract() == 0.0 && (low..=high).contains(&value)
}

// One match arm per CLDR language family keeps the rule table auditable.
#[allow(clippy::too_many_lines)]
fn cardinal_category(locale: &str, operands: Operands) -> PluralCategory {
    let Operands {
        n,
        i,
        v,
        t,
        f_mod10,
        f_mod100,
        f_nonzero,
    } = operands;
    let (language, region) = locale_parts(locale);
    let i_mod10 = i % 10.0;
    let i_mod100 = i % 100.0;
    let n_mod10 = n % 10.0;
    let n_mod100 = n % 100.0;
    let many_millions = v == 0 && i != 0.0 && i % 1_000_000.0 == 0.0;

    match language.as_str() {
        // Existing exact rules: keep their outputs unchanged.
        "ru" | "uk" | "be" => {
            if v == 0 && i_mod10 == 1.0 && i_mod100 != 11.0 {
                PluralCategory::One
            } else if v == 0 && (2.0..=4.0).contains(&i_mod10) && !(12.0..=14.0).contains(&i_mod100)
            {
                PluralCategory::Few
            } else if v == 0
                && (i_mod10 == 0.0 || i_mod10 >= 5.0 || (11.0..=14.0).contains(&i_mod100))
            {
                PluralCategory::Many
            } else {
                PluralCategory::Other
            }
        }
        "pl" => {
            if v == 0 && i == 1.0 {
                PluralCategory::One
            } else if v == 0 && (2.0..=4.0).contains(&i_mod10) && !(12.0..=14.0).contains(&i_mod100)
            {
                PluralCategory::Few
            } else if v == 0
                && (i_mod10 <= 1.0 || i_mod10 >= 5.0 || (12.0..=14.0).contains(&i_mod100))
            {
                PluralCategory::Many
            } else {
                PluralCategory::Other
            }
        }
        "cs" | "sk" => {
            if v == 0 && i == 1.0 {
                PluralCategory::One
            } else if v == 0 && (2.0..=4.0).contains(&i) {
                PluralCategory::Few
            } else if v != 0 {
                PluralCategory::Many
            } else {
                PluralCategory::Other
            }
        }
        "ar" => {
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
        }
        "fr" => {
            if i <= 1.0 {
                PluralCategory::One
            } else if many_millions {
                PluralCategory::Many
            } else {
                PluralCategory::Other
            }
        }
        "es" => {
            if n == 1.0 {
                PluralCategory::One
            } else if many_millions {
                PluralCategory::Many
            } else {
                PluralCategory::Other
            }
        }
        "it" => {
            if i == 1.0 && v == 0 {
                PluralCategory::One
            } else if many_millions {
                PluralCategory::Many
            } else {
                PluralCategory::Other
            }
        }
        "pt" => {
            if region == "pt" {
                if i == 1.0 && v == 0 {
                    PluralCategory::One
                } else if many_millions {
                    PluralCategory::Many
                } else {
                    PluralCategory::Other
                }
            } else if i <= 1.0 {
                PluralCategory::One
            } else if many_millions {
                PluralCategory::Many
            } else {
                PluralCategory::Other
            }
        }
        "nl" | "sv" | "fi" | "et" => {
            if i == 1.0 && v == 0 {
                PluralCategory::One
            } else {
                PluralCategory::Other
            }
        }
        "da" => {
            if n == 1.0 || (t != 0 && i <= 1.0) {
                PluralCategory::One
            } else {
                PluralCategory::Other
            }
        }
        "no" | "nb" | "nn" | "hu" | "tr" | "el" | "bg" => {
            if n == 1.0 {
                PluralCategory::One
            } else {
                PluralCategory::Other
            }
        }
        "he" => {
            if (i == 1.0 && v == 0) || (i == 0.0 && v != 0) {
                PluralCategory::One
            } else if i == 2.0 && v == 0 {
                PluralCategory::Two
            } else {
                PluralCategory::Other
            }
        }
        "hi" | "fa" => {
            if i == 0.0 || n == 1.0 {
                PluralCategory::One
            } else {
                PluralCategory::Other
            }
        }
        "id" | "ms" | "ja" | "zh" | "ko" | "vi" | "th" => PluralCategory::Other,
        "ro" => {
            if i == 1.0 && v == 0 {
                PluralCategory::One
            } else if v != 0 || n == 0.0 || (n != 1.0 && in_integer_range(n_mod100, 1.0, 19.0)) {
                PluralCategory::Few
            } else {
                PluralCategory::Other
            }
        }
        "hr" | "sr" | "bs" => {
            if (v == 0 && i_mod10 == 1.0 && i_mod100 != 11.0) || (f_mod10 == 1 && f_mod100 != 11) {
                PluralCategory::One
            } else if (v == 0
                && (2.0..=4.0).contains(&i_mod10)
                && !(12.0..=14.0).contains(&i_mod100))
                || ((2..=4).contains(&f_mod10) && !(12..=14).contains(&f_mod100))
            {
                PluralCategory::Few
            } else {
                PluralCategory::Other
            }
        }
        "lt" => {
            let excluded = in_integer_range(n_mod100, 11.0, 19.0);
            if !excluded && n_mod10 == 1.0 {
                PluralCategory::One
            } else if !excluded && in_integer_range(n_mod10, 2.0, 9.0) {
                PluralCategory::Few
            } else if f_nonzero {
                PluralCategory::Many
            } else {
                PluralCategory::Other
            }
        }
        "lv" => {
            let zero = n_mod10 == 0.0
                || in_integer_range(n_mod100, 11.0, 19.0)
                || (v == 2 && (11..=19).contains(&f_mod100));
            if zero {
                PluralCategory::Zero
            } else if (n_mod10 == 1.0 && n_mod100 != 11.0)
                || (f_mod10 == 1 && (v != 2 || f_mod100 != 11))
            {
                PluralCategory::One
            } else {
                PluralCategory::Other
            }
        }
        "sl" => {
            if v == 0 && i_mod100 == 1.0 {
                PluralCategory::One
            } else if v == 0 && i_mod100 == 2.0 {
                PluralCategory::Two
            } else if v != 0 || (3.0..=4.0).contains(&i_mod100) {
                PluralCategory::Few
            } else {
                PluralCategory::Other
            }
        }
        "cy" => {
            if n == 0.0 {
                PluralCategory::Zero
            } else if n == 1.0 {
                PluralCategory::One
            } else if n == 2.0 {
                PluralCategory::Two
            } else if n == 3.0 {
                PluralCategory::Few
            } else if n == 6.0 {
                PluralCategory::Many
            } else {
                PluralCategory::Other
            }
        }
        _ => {
            if i == 1.0 && v == 0 {
                PluralCategory::One
            } else {
                PluralCategory::Other
            }
        }
    }
}

// One match arm per CLDR language family keeps the rule table auditable.
#[allow(clippy::too_many_lines)]
fn ordinal_category(locale: &str, n: f64) -> PluralCategory {
    let (language, _region) = locale_parts(locale);
    let n_mod10 = n % 10.0;
    let n_mod100 = n % 100.0;

    match language.as_str() {
        "en" => {
            if n_mod10 == 1.0 && n_mod100 != 11.0 {
                PluralCategory::One
            } else if n_mod10 == 2.0 && n_mod100 != 12.0 {
                PluralCategory::Two
            } else if n_mod10 == 3.0 && n_mod100 != 13.0 {
                PluralCategory::Few
            } else {
                PluralCategory::Other
            }
        }
        "fr" | "ms" | "ro" | "vi" => {
            if n == 1.0 {
                PluralCategory::One
            } else {
                PluralCategory::Other
            }
        }
        "it" => {
            if n == 8.0 || n == 11.0 || n == 80.0 || n == 800.0 {
                PluralCategory::Many
            } else {
                PluralCategory::Other
            }
        }
        "sv" => {
            if (n_mod10 == 1.0 || n_mod10 == 2.0) && n_mod100 != 11.0 && n_mod100 != 12.0 {
                PluralCategory::One
            } else {
                PluralCategory::Other
            }
        }
        "hu" => {
            if n == 1.0 || n == 5.0 {
                PluralCategory::One
            } else {
                PluralCategory::Other
            }
        }
        "hi" => {
            if n == 1.0 {
                PluralCategory::One
            } else if n == 2.0 || n == 3.0 {
                PluralCategory::Two
            } else if n == 4.0 {
                PluralCategory::Few
            } else if n == 6.0 {
                PluralCategory::Many
            } else {
                PluralCategory::Other
            }
        }
        "uk" => {
            if n_mod10 == 3.0 && n_mod100 != 13.0 {
                PluralCategory::Few
            } else {
                PluralCategory::Other
            }
        }
        "be" => {
            if (n_mod10 == 2.0 || n_mod10 == 3.0) && n_mod100 != 12.0 && n_mod100 != 13.0 {
                PluralCategory::Few
            } else {
                PluralCategory::Other
            }
        }
        "cy" => {
            if n == 0.0 || n == 7.0 || n == 8.0 || n == 9.0 {
                PluralCategory::Zero
            } else if n == 1.0 {
                PluralCategory::One
            } else if n == 2.0 {
                PluralCategory::Two
            } else if n == 3.0 || n == 4.0 {
                PluralCategory::Few
            } else if n == 5.0 || n == 6.0 {
                PluralCategory::Many
            } else {
                PluralCategory::Other
            }
        }
        _ => PluralCategory::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_cardinal(locale: &str, cases: &[(f64, PluralCategory)]) {
        for &(value, expected) in cases {
            assert_eq!(
                cardinal_plural_category(locale, value),
                expected,
                "cardinal {locale} {value}"
            );
        }
    }

    fn check_ordinal(locale: &str, cases: &[(f64, PluralCategory)]) {
        for &(value, expected) in cases {
            assert_eq!(
                ordinal_plural_category(locale, value),
                expected,
                "ordinal {locale} {value}"
            );
        }
    }

    fn cardinal_text(locale: &str, raw: &str) -> PluralCategory {
        cardinal_plural_category_from_text(locale, raw)
            .unwrap_or_else(|| panic!("expected numeric cardinal argument {raw:?}"))
    }

    #[allow(clippy::too_many_lines)]
    #[test]
    fn cardinal_expanded_languages_match_cldr_integers() {
        use PluralCategory::{Few, Many, One, Other, Two, Zero};

        check_cardinal(
            "fr",
            &[
                (0.0, One),
                (1.0, One),
                (2.0, Other),
                (10.0, Other),
                (1_000_000.0, Many),
                (1_000_001.0, Other),
                (2_000_000.0, Many),
            ],
        );
        check_cardinal(
            "es",
            &[
                (0.0, Other),
                (1.0, One),
                (2.0, Other),
                (1_000_000.0, Many),
                (1_000_001.0, Other),
            ],
        );
        check_cardinal(
            "it",
            &[
                (0.0, Other),
                (1.0, One),
                (2.0, Other),
                (1_000_000.0, Many),
                (1_000_001.0, Other),
            ],
        );
        check_cardinal(
            "pt",
            &[(0.0, One), (1.0, One), (2.0, Other), (1_000_000.0, Many)],
        );
        check_cardinal("pt-BR", &[(0.0, One), (1.0, One), (2.0, Other)]);
        check_cardinal(
            "pt-PT",
            &[(0.0, Other), (1.0, One), (2.0, Other), (1_000_000.0, Many)],
        );
        // Region matching is case-insensitive and tag separators are both
        // accepted; only the `PT` region uses the European one=1 rule.
        check_cardinal("pt_pt", &[(0.0, Other), (1.0, One)]);
        check_cardinal("PT-pt", &[(0.0, Other), (1.0, One)]);

        for locale in ["nl", "sv", "fi", "et"] {
            check_cardinal(locale, &[(0.0, Other), (1.0, One), (2.0, Other)]);
        }
        check_cardinal(
            "da",
            &[(0.0, Other), (1.0, One), (2.0, Other), (21.0, Other)],
        );
        for locale in ["no", "nb", "nn", "hu", "tr", "el", "bg"] {
            check_cardinal(locale, &[(0.0, Other), (1.0, One), (2.0, Other)]);
        }
        check_cardinal(
            "he",
            &[
                (0.0, Other),
                (1.0, One),
                (2.0, Two),
                (3.0, Other),
                (21.0, Other),
                (22.0, Other),
                (100.0, Other),
            ],
        );
        for locale in ["hi", "fa"] {
            check_cardinal(
                locale,
                &[(0.0, One), (1.0, One), (2.0, Other), (10.0, Other)],
            );
        }
        for locale in ["id", "ms", "ja", "zh", "ko", "vi", "th"] {
            check_cardinal(
                locale,
                &[(0.0, Other), (1.0, Other), (2.0, Other), (100.0, Other)],
            );
        }
        check_cardinal(
            "ro",
            &[
                (0.0, Few),
                (1.0, One),
                (2.0, Few),
                (12.0, Few),
                (19.0, Few),
                (20.0, Other),
                (100.0, Other),
                (101.0, Few),
                (102.0, Few),
                (119.0, Few),
                (120.0, Other),
                (1000.0, Other),
            ],
        );
        for locale in ["hr", "sr", "bs"] {
            check_cardinal(
                locale,
                &[
                    (0.0, Other),
                    (1.0, One),
                    (2.0, Few),
                    (4.0, Few),
                    (5.0, Other),
                    (11.0, Other),
                    (12.0, Other),
                    (21.0, One),
                    (22.0, Few),
                    (24.0, Few),
                    (25.0, Other),
                    (101.0, One),
                    (111.0, Other),
                    (112.0, Other),
                    (121.0, One),
                    (122.0, Few),
                ],
            );
        }
        check_cardinal(
            "lt",
            &[
                (0.0, Other),
                (1.0, One),
                (2.0, Few),
                (9.0, Few),
                (10.0, Other),
                (11.0, Other),
                (19.0, Other),
                (20.0, Other),
                (21.0, One),
                (22.0, Few),
                (29.0, Few),
                (30.0, Other),
                (101.0, One),
                (102.0, Few),
                (111.0, Other),
                (112.0, Other),
                (121.0, One),
                (122.0, Few),
            ],
        );
        check_cardinal(
            "lv",
            &[
                (0.0, Zero),
                (1.0, One),
                (2.0, Other),
                (9.0, Other),
                (10.0, Zero),
                (11.0, Zero),
                (19.0, Zero),
                (20.0, Zero),
                (21.0, One),
                (22.0, Other),
                (29.0, Other),
                (30.0, Zero),
                (101.0, One),
                (111.0, Zero),
                (121.0, One),
            ],
        );
        check_cardinal(
            "sl",
            &[
                (0.0, Other),
                (1.0, One),
                (2.0, Two),
                (3.0, Few),
                (4.0, Few),
                (5.0, Other),
                (10.0, Other),
                (100.0, Other),
                (101.0, One),
                (102.0, Two),
                (103.0, Few),
                (104.0, Few),
                (105.0, Other),
                (201.0, One),
            ],
        );
        // `cy` is the compact all-category cardinal rule used to cover zero,
        // two, few and many together.
        check_cardinal(
            "cy",
            &[
                (0.0, Zero),
                (1.0, One),
                (2.0, Two),
                (3.0, Few),
                (4.0, Other),
                (5.0, Other),
                (6.0, Many),
                (7.0, Other),
                (10.0, Other),
            ],
        );
    }

    #[test]
    fn cardinal_decimal_operands_follow_authored_fraction_digits() {
        use PluralCategory::{Few, Many, One, Other, Two, Zero};

        for (locale, raw, expected) in [
            ("en", "1.0", Other),
            ("en", "1.5", Other),
            ("en", "1", One),
            ("fr", "0.5", One),
            ("fr", "1.0", One),
            ("fr", "1.5", One),
            ("fr", "2.5", Other),
            ("es", "1.0", One),
            ("es", "1.5", Other),
            ("it", "1.0", Other),
            ("it", "1.5", Other),
            ("it", "1", One),
            ("pt", "0.5", One),
            ("pt", "1.5", One),
            ("pt", "2.0", Other),
            ("pt-PT", "0.5", Other),
            ("pt-PT", "1.0", Other),
            ("pt-PT", "1", One),
            ("pt-PT", "1.5", Other),
            ("da", "0.5", One),
            ("da", "1.5", One),
            ("da", "1.0", One),
            ("da", "1.10", One),
            ("da", "0.0", Other),
            ("da", "0.00", Other),
            ("da", "2.0", Other),
            ("he", "0.5", One),
            ("he", "1.0", Other),
            ("he", "2.0", Other),
            ("he", "2", Two),
            ("hi", "0.5", One),
            ("hi", "1.5", Other),
            ("ro", "0", Few),
            ("ro", "1", One),
            ("ro", "1.0", Few),
            ("ro", "1.5", Few),
            ("ro", "2.0", Few),
            ("ro", "20", Other),
            ("hr", "0.1", One),
            ("hr", "0.2", Few),
            ("hr", "1.0", Other),
            ("hr", "1.1", One),
            ("hr", "1.11", Other),
            ("hr", "1.2", Few),
            ("hr", "1.21", One),
            ("hr", "1.5", Other),
            ("sr", "1.2", Few),
            ("bs", "1.1", One),
            ("lt", "1.0", One),
            ("lt", "1.1", Many),
            ("lt", "1.5", Many),
            ("lt", "2.0", Few),
            ("lt", "11.0", Other),
            ("lv", "0.0", Zero),
            ("lv", "0.1", One),
            ("lv", "0.2", Other),
            ("lv", "1.0", One),
            ("lv", "1.1", One),
            ("lv", "1.10", Other),
            ("lv", "1.11", Zero),
            ("lv", "11.0", Zero),
            ("sl", "1.0", Few),
            ("sl", "1.5", Few),
            ("sl", "2.0", Few),
            ("sl", "11.0", Few),
            ("cs", "1.5", Many),
            ("ar", "3.5", Few),
            ("ar", "0.0", Zero),
        ] {
            assert_eq!(
                cardinal_text(locale, raw),
                expected,
                "cardinal text {locale} {raw}"
            );
        }

        // The f64 helpers derive operands from the shortest decimal form:
        // integral `1.0` behaves like `1`, while a fraction exposes its real
        // digits (`1.2` has f=2 for the South Slavic rules).
        for (locale, value, expected) in [
            ("en", 1.0, One),
            ("en", 1.2, Other),
            ("fr", 1.5, One),
            ("it", 1.0, One),
            ("pt", 0.5, One),
            ("pt-PT", 0.5, Other),
            ("da", 0.5, One),
            ("da", 1.5, One),
            ("da", 2.5, Other),
            ("he", 0.5, One),
            ("ro", 1.5, Few),
            ("hr", 1.1, One),
            ("hr", 1.2, Few),
            ("lt", 1.5, Many),
            ("lv", 1.1, One),
            ("lv", 1.11, Zero),
            ("sl", 1.5, Few),
            ("cs", 1.5, Many),
        ] {
            check_cardinal(locale, &[(value, expected)]);
        }
    }

    #[test]
    fn unknown_locales_use_one_other_fallback_and_nonfinite_is_other() {
        use PluralCategory::{One, Other};

        for locale in ["tlh", "xx"] {
            check_cardinal(
                locale,
                &[(0.0, Other), (1.0, One), (2.0, Other), (21.0, Other)],
            );
            assert_eq!(cardinal_text(locale, "1"), One);
            // Authored fraction digits count for the fallback too.
            assert_eq!(cardinal_text(locale, "1.0"), Other);
            assert_eq!(cardinal_text(locale, "1.5"), Other);
        }
        // CLDR German matches the one/other fallback on integers.
        check_cardinal("de", &[(0.0, Other), (1.0, One), (2.0, Other)]);

        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(cardinal_plural_category("en", value), Other);
            assert_eq!(ordinal_plural_category("en", value), Other);
        }
        for raw in ["", "word", "NaN", "inf", "-inf"] {
            assert_eq!(cardinal_plural_category_from_text("en", raw), None);
        }
        // Negative values use their absolute value for both rule families.
        check_cardinal("en", &[(-1.0, One), (-2.0, Other)]);
        check_cardinal("ru", &[(-2.0, PluralCategory::Few)]);
        check_cardinal("ar", &[(-2.0, PluralCategory::Two)]);
    }

    #[test]
    fn existing_cardinal_rules_keep_their_outputs() {
        use PluralCategory::{Few, Many, One, Other, Two, Zero};

        check_cardinal(
            "en",
            &[(0.0, Other), (1.0, One), (2.0, Other), (21.0, Other)],
        );
        for locale in ["ru", "uk", "be"] {
            check_cardinal(
                locale,
                &[
                    (1.0, One),
                    (2.0, Few),
                    (5.0, Many),
                    (11.0, Many),
                    (21.0, One),
                    (22.0, Few),
                ],
            );
            assert_eq!(cardinal_text(locale, "1.5"), Other);
            assert_eq!(cardinal_text(locale, "2.0"), Other);
        }
        check_cardinal(
            "pl",
            &[
                (1.0, One),
                (2.0, Few),
                (5.0, Many),
                (21.0, Many),
                (22.0, Few),
            ],
        );
        assert_eq!(cardinal_text("pl", "1.5"), Other);
        for locale in ["cs", "sk"] {
            check_cardinal(
                locale,
                &[
                    (1.0, One),
                    (2.0, Few),
                    (4.0, Few),
                    (5.0, Other),
                    (0.0, Other),
                ],
            );
            assert_eq!(cardinal_text(locale, "1.5"), Many);
        }
        check_cardinal(
            "ar",
            &[
                (0.0, Zero),
                (1.0, One),
                (2.0, Two),
                (3.0, Few),
                (10.0, Few),
                (11.0, Many),
                (99.0, Many),
                (100.0, Other),
                (103.0, Few),
                (111.0, Many),
            ],
        );
        assert_eq!(cardinal_text("en", "1.0"), Other);
    }

    #[allow(clippy::too_many_lines)]
    #[test]
    fn ordinal_rules_match_cldr_integers() {
        use PluralCategory::{Few, Many, One, Other, Two, Zero};

        check_ordinal(
            "en",
            &[
                (0.0, Other),
                (1.0, One),
                (2.0, Two),
                (3.0, Few),
                (4.0, Other),
                (10.0, Other),
                (11.0, Other),
                (12.0, Other),
                (13.0, Other),
                (21.0, One),
                (22.0, Two),
                (23.0, Few),
                (101.0, One),
                (111.0, Other),
                (112.0, Other),
                (113.0, Other),
            ],
        );
        check_ordinal(
            "fr",
            &[
                (0.0, Other),
                (1.0, One),
                (2.0, Other),
                (21.0, Other),
                (101.0, Other),
            ],
        );
        check_ordinal(
            "it",
            &[
                (0.0, Other),
                (1.0, Other),
                (7.0, Other),
                (8.0, Many),
                (11.0, Many),
                (80.0, Many),
                (81.0, Other),
                (800.0, Many),
                (801.0, Other),
            ],
        );
        check_ordinal(
            "sv",
            &[
                (0.0, Other),
                (1.0, One),
                (2.0, One),
                (3.0, Other),
                (11.0, Other),
                (12.0, Other),
                (21.0, One),
                (22.0, One),
                (101.0, One),
                (102.0, One),
                (111.0, Other),
                (112.0, Other),
            ],
        );
        check_ordinal(
            "hu",
            &[
                (0.0, Other),
                (1.0, One),
                (2.0, Other),
                (4.0, Other),
                (5.0, One),
                (6.0, Other),
            ],
        );
        check_ordinal(
            "hi",
            &[
                (0.0, Other),
                (1.0, One),
                (2.0, Two),
                (3.0, Two),
                (4.0, Few),
                (5.0, Other),
                (6.0, Many),
                (7.0, Other),
            ],
        );
        check_ordinal("ms", &[(0.0, Other), (1.0, One), (2.0, Other)]);
        check_ordinal("vi", &[(0.0, Other), (1.0, One), (2.0, Other)]);
        check_ordinal("ro", &[(0.0, Other), (1.0, One), (2.0, Other)]);
        check_ordinal(
            "uk",
            &[
                (0.0, Other),
                (1.0, Other),
                (2.0, Other),
                (3.0, Few),
                (4.0, Other),
                (13.0, Other),
                (23.0, Few),
                (33.0, Few),
                (103.0, Few),
                (113.0, Other),
            ],
        );
        check_ordinal(
            "be",
            &[
                (0.0, Other),
                (1.0, Other),
                (2.0, Few),
                (3.0, Few),
                (4.0, Other),
                (12.0, Other),
                (13.0, Other),
                (22.0, Few),
                (23.0, Few),
                (32.0, Few),
                (33.0, Few),
                (112.0, Other),
                (113.0, Other),
            ],
        );
        // All six categories are emitted by the Welsh ordinal rule, including
        // `zero`; this is what makes `zero=` selectable for ordinal choices.
        check_ordinal(
            "cy",
            &[
                (0.0, Zero),
                (1.0, One),
                (2.0, Two),
                (3.0, Few),
                (4.0, Few),
                (5.0, Many),
                (6.0, Many),
                (7.0, Zero),
                (8.0, Zero),
                (9.0, Zero),
                (10.0, Other),
                (21.0, Other),
            ],
        );
        for locale in ["ru", "pl", "cs", "sk", "ar", "de", "tlh", "es", "bg"] {
            check_ordinal(
                locale,
                &[(0.0, Other), (1.0, Other), (2.0, Other), (3.0, Other)],
            );
        }
    }

    #[test]
    fn ordinal_negative_and_decimal_values_use_absolute_numeric_operands() {
        use PluralCategory::{Few, Many, One, Other, Two, Zero};

        check_ordinal(
            "en",
            &[
                (-1.0, One),
                (-2.0, Two),
                (-3.0, Few),
                (-4.0, Other),
                (-11.0, Other),
                (-21.0, One),
                (1.0, One),
                (1.5, Other),
                (2.0, Two),
                (2.5, Other),
                (3.0, Few),
                (11.0, Other),
                (12.0, Other),
                (13.0, Other),
                (21.0, One),
                (22.0, Two),
                (23.0, Few),
            ],
        );
        check_ordinal("fr", &[(-1.0, One), (1.0, One), (1.5, Other), (2.0, Other)]);
        check_ordinal("es", &[(1.0, Other), (1.5, Other), (3.0, Other)]);
        check_ordinal(
            "it",
            &[
                (8.0, Many),
                (8.5, Other),
                (11.0, Many),
                (80.0, Many),
                (800.0, Many),
            ],
        );
        check_ordinal(
            "sv",
            &[
                (1.0, One),
                (1.5, Other),
                (2.0, One),
                (11.0, Other),
                (12.0, Other),
            ],
        );
        check_ordinal(
            "bg",
            &[(1.5, Other), (2.5, Other), (3.0, Other), (21.0, Other)],
        );
        check_ordinal("hi", &[(1.0, One), (1.5, Other), (2.0, Two)]);
        check_ordinal("cy", &[(7.0, Zero), (7.5, Other), (1.5, Other)]);
    }
}
