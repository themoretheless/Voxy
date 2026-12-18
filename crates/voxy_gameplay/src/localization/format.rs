//! Bounded SmartFormat-style formatting for localization templates.
//!
//! The legacy `{name}` substitution, `{{`/`}}` brace escaping and the
//! "missing placeholders stay literal" rule are unchanged. In addition a
//! placeholder may start with a name, a colon and one of these directives:
//!
//! ```text
//! {count:plural,one={count} apple|few={count} apples|many={count} apples|other={count} apples}
//! {gender:select,male=He|female=She|other=They}
//! {distance:number} {ratio:number,0.0} {amount:number,#,##0.00}
//! {when:date} {when:date,yyyy-MM-dd} {when:time,HH:mm} {when:datetime,short}
//! {price:currency} {price:currency,USD}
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
//!   the placeholder literal.
//! * `date`, `time` and `datetime` parse the argument as a UTC civil date/time
//!   and print it with a token pattern or a numeric locale preset. Accepted
//!   arguments are ISO-8601 `YYYY-MM-DD` and
//!   `YYYY-MM-DDTHH:MM:SS[.fraction][Z|±HH:MM]` (a space instead of `T`, a
//!   lowercase `t`/`z` and `±HHMM` offsets are accepted too), or a signed
//!   decimal Unix timestamp. A plain integer is Unix seconds when it lands in
//!   the supported year range and is otherwise retried as Unix milliseconds; an
//!   integer with an `ms` suffix is always Unix milliseconds. Inputs without
//!   an offset are UTC; explicit offsets and `Z` are converted to UTC. Calendar
//!   validation is proleptic Gregorian with years limited to `1..=9999` and no
//!   leap seconds; fractional seconds are truncated to milliseconds. Custom
//!   patterns support `yyyy`, `MM`/`M`, `dd`/`d`, `HH`/`H`, `mm`/`m`, `ss`/`s`,
//!   `SSS` and `'quoted'` literals (`''` is a literal apostrophe); other ASCII
//!   letters make the pattern invalid while non-ASCII characters are literal.
//!   Patterns are capped at [`MAX_LOCALIZATION_DATE_PATTERN_BYTES`] bytes.
//!   `short` and `medium` pick a locale-specific numeric date order (`en-US`
//!   `M/d/yyyy`/`MM/dd/yyyy`, `en-GB` and most western European locales
//!   `d/M/yyyy`/`dd/MM/yyyy`, `de`/`ru` and most central/eastern European
//!   locales `d.M.yyyy`/`dd.MM.yyyy`, `ja`/`zh`/`ko`
//!   `yyyy/M/d`/`yyyy/MM/dd`, ISO `yyyy-MM-dd` otherwise); `long` is always
//!   ISO `yyyy-MM-dd`. Time presets are `HH:mm`, `HH:mm:ss` and
//!   `HH:mm:ss.SSS`; `datetime` joins the date and time patterns with one
//!   space. With no preset, `date` is `yyyy-MM-dd`, `time` is `HH:mm:ss` and
//!   `datetime` is `yyyy-MM-dd HH:mm:ss`. All presets are 24-hour UTC and do
//!   not localize month or weekday names.
//! * `currency` parses a finite number and renders two decimals with comma
//!   grouping and a `.` decimal separator. An optional three-letter currency
//!   code is matched ASCII case-insensitively and uppercased; `USD`, `EUR`,
//!   `RUB` and `GBP` print `$`, `€`, `₽` and `£` before the amount and every
//!   other code is printed as a code prefix followed by one space (`JPY
//!   1,234.56`). Without a code the translation locale selects the default
//!   currency (region first, then language, then `USD`; see
//!   [`default_currency_code`]). The sign precedes the symbol or code
//!   (`-$1,234.56`, `-JPY 1,234.56`) and is omitted when the rounded amount is
//!   zero. Amounts larger than `1e15` in magnitude are rejected. Symbols,
//!   separators and symbol placement do not vary by locale.
//! * A missing argument, a non-finite number, an invalid date/time, a
//!   malformed pattern or an invalid currency code leaves the whole
//!   placeholder literal, consistent with `number`.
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
/// Maximum accepted custom date/time pattern length in bytes.
pub const MAX_LOCALIZATION_DATE_PATTERN_BYTES: usize = 64;
const MAX_NUMBER_DECIMALS: usize = 12;
const MIN_YEAR: i32 = 1;
const MAX_YEAR: i32 = 9999;
const SECONDS_PER_DAY: i64 = 86_400;
/// Largest absolute amount accepted by `currency`, in cents: `1e15` whole units.
const MAX_CURRENCY_ABS_CENTS: f64 = 100_000_000_000_000_000.0;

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
    DateTime {
        name: &'a str,
        kind: DateTimeKind,
        spec: Option<&'a str>,
    },
    Currency {
        name: &'a str,
        code: Option<&'a str>,
    },
}

/// Date/time presentation kind for a `date`, `time` or `datetime` directive.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum DateTimeKind {
    Date,
    Time,
    DateTime,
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
        "date" => Some(Directive::DateTime {
            name,
            kind: DateTimeKind::Date,
            spec: rest.map(str::trim).filter(|spec| !spec.is_empty()),
        }),
        "time" => Some(Directive::DateTime {
            name,
            kind: DateTimeKind::Time,
            spec: rest.map(str::trim).filter(|spec| !spec.is_empty()),
        }),
        "datetime" => Some(Directive::DateTime {
            name,
            kind: DateTimeKind::DateTime,
            spec: rest.map(str::trim).filter(|spec| !spec.is_empty()),
        }),
        "currency" => Some(Directive::Currency {
            name,
            code: rest.map(str::trim).filter(|code| !code.is_empty()),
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct CivilDateTime {
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
    millisecond: u32,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum DatePreset {
    Short,
    Medium,
    Long,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum DateOrder {
    MonthDayYear,
    DayMonthDot,
    DayMonthSlash,
    YearMonthDay,
    Iso,
}

fn parse_date_time_argument(raw: &str) -> Option<CivilDateTime> {
    let text = raw.trim();
    if text.is_empty() {
        return None;
    }
    parse_unix_time_argument(text).or_else(|| parse_iso_date_time(text))
}

fn parse_unix_time_argument(text: &str) -> Option<CivilDateTime> {
    let (digits, explicit_millis) = match text.strip_suffix("ms") {
        Some(prefix) => (prefix, true),
        None => (text, false),
    };
    if !is_signed_decimal_integer(digits) || digits.len() > 20 {
        return None;
    }
    let value: i128 = digits.parse().ok()?;
    if explicit_millis {
        civil_from_unix_millis(value)
    } else {
        civil_from_unix_seconds(value).or_else(|| civil_from_unix_millis(value))
    }
}

fn is_signed_decimal_integer(text: &str) -> bool {
    let digits = text
        .strip_prefix('+')
        .or_else(|| text.strip_prefix('-'))
        .unwrap_or(text);
    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
}

fn civil_from_unix_seconds(seconds: i128) -> Option<CivilDateTime> {
    civil_from_utc_seconds(seconds, 0)
}

fn civil_from_unix_millis(milliseconds: i128) -> Option<CivilDateTime> {
    let seconds = milliseconds.div_euclid(1000);
    let millisecond = u32::try_from(milliseconds.rem_euclid(1000)).ok()?;
    civil_from_utc_seconds(seconds, millisecond)
}

fn civil_from_utc_seconds(seconds: i128, millisecond: u32) -> Option<CivilDateTime> {
    let min_seconds = i128::from(days_from_civil(MIN_YEAR, 1, 1)) * i128::from(SECONDS_PER_DAY);
    let max_seconds =
        (i128::from(days_from_civil(MAX_YEAR, 12, 31)) + 1) * i128::from(SECONDS_PER_DAY) - 1;
    if !(min_seconds..=max_seconds).contains(&seconds) {
        return None;
    }
    let days = i64::try_from(seconds.div_euclid(i128::from(SECONDS_PER_DAY))).ok()?;
    let seconds_of_day = u32::try_from(seconds.rem_euclid(i128::from(SECONDS_PER_DAY))).ok()?;
    let (year, month, day) = civil_from_days(days);
    Some(CivilDateTime {
        year,
        month,
        day,
        hour: seconds_of_day / 3600,
        minute: (seconds_of_day / 60) % 60,
        second: seconds_of_day % 60,
        millisecond,
    })
}

fn parse_iso_date_time(text: &str) -> Option<CivilDateTime> {
    let bytes = text.as_bytes();
    if bytes.len() < 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let year = i32::try_from(parse_ascii_digits(&bytes[0..4])?).ok()?;
    if !(MIN_YEAR..=MAX_YEAR).contains(&year) {
        return None;
    }
    let month = parse_ascii_digits(&bytes[5..7])?;
    let day = parse_ascii_digits(&bytes[8..10])?;
    if !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
        return None;
    }
    if bytes.len() == 10 {
        return Some(CivilDateTime {
            year,
            month,
            day,
            hour: 0,
            minute: 0,
            second: 0,
            millisecond: 0,
        });
    }
    if !matches!(bytes[10], b'T' | b't' | b' ')
        || bytes.len() < 19
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return None;
    }
    let hour = parse_ascii_digits(&bytes[11..13])?;
    let minute = parse_ascii_digits(&bytes[14..16])?;
    let second = parse_ascii_digits(&bytes[17..19])?;
    if hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let mut rest = &bytes[19..];
    let mut millisecond = 0_u32;
    if rest.first() == Some(&b'.') {
        rest = &rest[1..];
        let digits = rest.iter().take_while(|byte| byte.is_ascii_digit()).count();
        if digits == 0 {
            return None;
        }
        for (index, byte) in rest[..digits].iter().take(3).enumerate() {
            millisecond += u32::from(byte - b'0') * 10_u32.pow(2 - index as u32);
        }
        rest = &rest[digits..];
    }
    let offset_seconds = parse_iso_offset(rest)?;
    let local_seconds = days_from_civil(year, month, day)
        .checked_mul(SECONDS_PER_DAY)?
        .checked_add(i64::from(hour) * 3600 + i64::from(minute) * 60 + i64::from(second))?;
    let utc_seconds = i128::from(local_seconds) - i128::from(offset_seconds);
    civil_from_utc_seconds(utc_seconds, millisecond)
}

fn parse_iso_offset(rest: &[u8]) -> Option<i64> {
    if rest.is_empty() || rest == b"Z" || rest == b"z" {
        return Some(0);
    }
    let sign = match rest.first()? {
        b'+' => 1_i64,
        b'-' => -1_i64,
        _ => return None,
    };
    let body = &rest[1..];
    let (hours, minutes) = if body.len() == 5 && body[2] == b':' {
        (
            parse_ascii_digits(&body[0..2])?,
            parse_ascii_digits(&body[3..5])?,
        )
    } else if body.len() == 4 {
        (
            parse_ascii_digits(&body[0..2])?,
            parse_ascii_digits(&body[2..4])?,
        )
    } else {
        return None;
    };
    if hours > 23 || minutes > 59 {
        return None;
    }
    Some(sign * (i64::from(hours) * 3600 + i64::from(minutes) * 60))
}

fn parse_ascii_digits(bytes: &[u8]) -> Option<u32> {
    if bytes.is_empty() {
        return None;
    }
    let mut value = 0_u32;
    for &byte in bytes {
        if !byte.is_ascii_digit() {
            return None;
        }
        value = value.checked_mul(10)?.checked_add(u32::from(byte - b'0'))?;
    }
    Some(value)
}

/// Days since 1970-01-01 for a proleptic Gregorian civil date.
fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let year = i64::from(year) - i64::from(month <= 2);
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let shifted_month = i64::from(if month > 2 { month - 3 } else { month + 9 });
    let day_of_year = (153 * shifted_month + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// Inverse of [`days_from_civil`]; returns `(year, month, day)`.
fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let shifted = days + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    } / 146_097;
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    };
    let year = if month <= 2 { year + 1 } else { year };
    (year as i32, month as u32, day as u32)
}

fn is_leap_year(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

fn format_date_time_value(
    raw: &str,
    kind: DateTimeKind,
    spec: Option<&str>,
    locale: &str,
) -> Option<String> {
    let value = parse_date_time_argument(raw)?;
    let pattern = date_time_pattern(kind, spec, locale)?;
    format_date_time_pattern(&value, &pattern)
}

fn date_time_pattern(kind: DateTimeKind, spec: Option<&str>, locale: &str) -> Option<String> {
    let preset = match spec {
        None => None,
        Some("short") => Some(DatePreset::Short),
        Some("medium") => Some(DatePreset::Medium),
        Some("long") => Some(DatePreset::Long),
        Some(custom) => {
            if custom.len() > MAX_LOCALIZATION_DATE_PATTERN_BYTES {
                return None;
            }
            return Some(custom.to_owned());
        }
    };
    Some(match kind {
        DateTimeKind::Date => date_preset_pattern(locale, preset).to_owned(),
        DateTimeKind::Time => time_preset_pattern(preset).to_owned(),
        DateTimeKind::DateTime => format!(
            "{} {}",
            date_preset_pattern(locale, preset),
            time_preset_pattern(preset)
        ),
    })
}

fn date_preset_pattern(locale: &str, preset: Option<DatePreset>) -> &'static str {
    let Some(preset) = preset else {
        return "yyyy-MM-dd";
    };
    if preset == DatePreset::Long {
        return "yyyy-MM-dd";
    }
    let padded = preset == DatePreset::Medium;
    match (date_order(locale), padded) {
        (DateOrder::MonthDayYear, false) => "M/d/yyyy",
        (DateOrder::MonthDayYear, true) => "MM/dd/yyyy",
        (DateOrder::DayMonthDot, false) => "d.M.yyyy",
        (DateOrder::DayMonthDot, true) => "dd.MM.yyyy",
        (DateOrder::DayMonthSlash, false) => "d/M/yyyy",
        (DateOrder::DayMonthSlash, true) => "dd/MM/yyyy",
        (DateOrder::YearMonthDay, false) => "yyyy/M/d",
        (DateOrder::YearMonthDay, true) => "yyyy/MM/dd",
        (DateOrder::Iso, _) => "yyyy-MM-dd",
    }
}

fn time_preset_pattern(preset: Option<DatePreset>) -> &'static str {
    match preset {
        Some(DatePreset::Short) => "HH:mm",
        Some(DatePreset::Long) => "HH:mm:ss.SSS",
        None | Some(DatePreset::Medium) => "HH:mm:ss",
    }
}

fn date_order(locale: &str) -> DateOrder {
    let (language, region) = locale_parts(locale);
    match language.as_str() {
        "en" => match region.as_str() {
            "gb" | "au" | "nz" | "ie" => DateOrder::DayMonthSlash,
            "ca" => DateOrder::Iso,
            _ => DateOrder::MonthDayYear,
        },
        "ja" | "zh" | "ko" => DateOrder::YearMonthDay,
        "de" | "ru" | "uk" | "be" | "pl" | "cs" | "sk" | "hu" | "fi" | "sv" | "no" | "nb"
        | "nn" | "da" | "is" | "bg" | "hr" | "sr" | "sl" | "ro" | "tr" | "el" | "lt" | "lv"
        | "et" | "az" | "kk" => DateOrder::DayMonthDot,
        "fr" | "es" | "it" | "pt" | "nl" | "ca" | "gl" | "eu" => DateOrder::DayMonthSlash,
        _ => DateOrder::Iso,
    }
}

fn locale_parts(locale: &str) -> (String, String) {
    let mut parts = locale.split(['-', '_']);
    let language = parts.next().unwrap_or("").to_ascii_lowercase();
    let region = parts
        .find(|part| part.len() == 2 && part.bytes().all(|byte| byte.is_ascii_alphabetic()))
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    (language, region)
}

fn format_date_time_pattern(value: &CivilDateTime, pattern: &str) -> Option<String> {
    let bytes = pattern.as_bytes();
    let mut out = String::with_capacity(pattern.len() + 16);
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'\'' => {
                index += 1;
                let mut closed = false;
                while index < bytes.len() {
                    if bytes[index] == b'\'' {
                        if bytes.get(index + 1) == Some(&b'\'') {
                            out.push('\'');
                            index += 2;
                        } else {
                            index += 1;
                            closed = true;
                            break;
                        }
                    } else {
                        let character = pattern[index..].chars().next()?;
                        out.push(character);
                        index += character.len_utf8();
                    }
                }
                if !closed {
                    return None;
                }
            }
            byte if !byte.is_ascii_alphabetic() => {
                let character = pattern[index..].chars().next()?;
                out.push(character);
                index += character.len_utf8();
            }
            _ => {
                let (token_bytes, rendered) = date_time_token(value, &bytes[index..])?;
                out.push_str(&rendered);
                index += token_bytes;
            }
        }
    }
    Some(out)
}

fn date_time_token(value: &CivilDateTime, rest: &[u8]) -> Option<(usize, String)> {
    let (token_bytes, rendered) = date_time_token_prefix(value, rest)?;
    // Reject unsupported longer runs such as `MMMM`, `dddd` or `mmm` instead
    // of rendering them as two adjacent tokens.
    if rest.get(token_bytes) == Some(&rest[0]) {
        return None;
    }
    Some((token_bytes, rendered))
}

fn date_time_token_prefix(value: &CivilDateTime, rest: &[u8]) -> Option<(usize, String)> {
    if rest.starts_with(b"yyyy") {
        Some((4, format!("{:04}", value.year)))
    } else if rest.starts_with(b"SSS") {
        Some((3, format!("{:03}", value.millisecond)))
    } else if rest.starts_with(b"MM") {
        Some((2, format!("{:02}", value.month)))
    } else if rest.starts_with(b"dd") {
        Some((2, format!("{:02}", value.day)))
    } else if rest.starts_with(b"HH") {
        Some((2, format!("{:02}", value.hour)))
    } else if rest.starts_with(b"mm") {
        Some((2, format!("{:02}", value.minute)))
    } else if rest.starts_with(b"ss") {
        Some((2, format!("{:02}", value.second)))
    } else if rest.starts_with(b"M") {
        Some((1, value.month.to_string()))
    } else if rest.starts_with(b"d") {
        Some((1, value.day.to_string()))
    } else if rest.starts_with(b"H") {
        Some((1, value.hour.to_string()))
    } else if rest.starts_with(b"m") {
        Some((1, value.minute.to_string()))
    } else if rest.starts_with(b"s") {
        Some((1, value.second.to_string()))
    } else {
        None
    }
}

/// Default ISO 4217 currency code for a translation locale.
///
/// The region subtag wins when it names a known currency region (`en-GB` →
/// `GBP`, `de-CH` → `CHF`, `ru-RU` → `RUB`), then the language (`de` → `EUR`,
/// `ru` → `RUB`, `en` → `USD`). Unknown locales fall back to `USD`. This is
/// the default used by the `currency` directive when no explicit code is
/// supplied.
#[must_use]
pub fn default_currency_code(locale: &str) -> &'static str {
    let (language, region) = locale_parts(locale);
    if let Some(code) = region_currency(&region) {
        return code;
    }
    language_currency(&language).unwrap_or("USD")
}

fn region_currency(region: &str) -> Option<&'static str> {
    Some(match region {
        "us" => "USD",
        "gb" | "uk" => "GBP",
        "ru" => "RUB",
        "de" | "fr" | "es" | "it" | "pt" | "nl" | "be" | "at" | "ie" | "fi" | "gr" | "el"
        | "sk" | "si" | "ee" | "lv" | "lt" | "lu" | "mt" | "cy" | "hr" => "EUR",
        "ca" => "CAD",
        "au" => "AUD",
        "nz" => "NZD",
        "jp" => "JPY",
        "cn" => "CNY",
        "kr" => "KRW",
        "in" => "INR",
        "br" => "BRL",
        "mx" => "MXN",
        "ch" => "CHF",
        "se" => "SEK",
        "no" | "sj" => "NOK",
        "dk" => "DKK",
        "pl" => "PLN",
        "cz" => "CZK",
        "hu" => "HUF",
        "ro" => "RON",
        "bg" => "BGN",
        "ua" => "UAH",
        "tr" => "TRY",
        "il" => "ILS",
        "za" => "ZAR",
        "sg" => "SGD",
        "hk" => "HKD",
        "th" => "THB",
        "id" => "IDR",
        "my" => "MYR",
        "ph" => "PHP",
        "vn" => "VND",
        "ae" => "AED",
        "sa" => "SAR",
        "eg" => "EGP",
        "ng" => "NGN",
        "ar" => "ARS",
        "cl" => "CLP",
        "co" => "COP",
        _ => return None,
    })
}

fn language_currency(language: &str) -> Option<&'static str> {
    Some(match language {
        "en" => "USD",
        "ru" | "be" | "kk" => "RUB",
        "de" | "fr" | "es" | "it" | "pt" | "nl" | "fi" | "el" | "et" | "lv" | "lt" | "sk"
        | "sl" | "hr" | "ga" | "mt" | "lb" | "ca" | "eu" => "EUR",
        "pl" => "PLN",
        "cs" => "CZK",
        "hu" => "HUF",
        "ro" => "RON",
        "bg" => "BGN",
        "sv" => "SEK",
        "no" | "nb" | "nn" => "NOK",
        "da" => "DKK",
        "is" => "ISK",
        "uk" => "UAH",
        "tr" => "TRY",
        "ja" => "JPY",
        "zh" => "CNY",
        "ko" => "KRW",
        "hi" => "INR",
        "th" => "THB",
        "id" => "IDR",
        "ms" => "MYR",
        "vi" => "VND",
        "he" | "iw" => "ILS",
        "ar" => "SAR",
        "sw" => "KES",
        _ => return None,
    })
}

fn format_currency_value(raw: &str, code_spec: Option<&str>, locale: &str) -> Option<String> {
    let value: f64 = raw.trim().parse().ok()?;
    if !value.is_finite() {
        return None;
    }
    let code = match code_spec {
        Some(code) => normalize_currency_code(code)?,
        None => default_currency_code(locale).to_owned(),
    };
    let rounded = (value * 100.0).round();
    if !rounded.is_finite() || rounded.abs() > MAX_CURRENCY_ABS_CENTS {
        return None;
    }
    Some(render_currency(rounded as i128, &code))
}

fn normalize_currency_code(code: &str) -> Option<String> {
    let code = code.trim();
    if code.len() != 3 || !code.bytes().all(|byte| byte.is_ascii_alphabetic()) {
        return None;
    }
    Some(code.to_ascii_uppercase())
}

fn render_currency(cents: i128, code: &str) -> String {
    let negative = cents < 0;
    let absolute = cents.unsigned_abs();
    let mut out = String::with_capacity(24);
    if negative {
        out.push('-');
    }
    match code {
        "USD" => out.push('$'),
        "EUR" => out.push('€'),
        "RUB" => out.push('₽'),
        "GBP" => out.push('£'),
        _ => {
            out.push_str(code);
            out.push(' ');
        }
    }
    out.push_str(&group_thousands(&(absolute / 100).to_string()));
    out.push('.');
    let fraction = format!("{:02}", absolute % 100);
    out.push_str(&fraction);
    out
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
            Directive::DateTime { name, kind, spec } => {
                let Some(value) = self.arguments.get(name) else {
                    return push_bounded(out, raw);
                };
                let Some(formatted) = format_date_time_value(value, kind, spec, self.locale) else {
                    return push_bounded(out, raw);
                };
                push_bounded(out, &formatted)
            }
            Directive::Currency { name, code } => {
                let Some(value) = self.arguments.get(name) else {
                    return push_bounded(out, raw);
                };
                let Some(formatted) = format_currency_value(value, code, self.locale) else {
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
/// requested locale when lookup fell back. It also selects the numeric date
/// presets of `date`/`time`/`datetime` and the default currency of `currency`.
/// `None` uses the generic one/other plural rules and behaves like `en` for
/// those presets and the default currency.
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
