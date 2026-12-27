//! Translations: tables from files, templates with arguments, and plural forms.
use crate::game::{Locale, LocalizedText, TextArg};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use v2_ecs::{Entity, JsonValue, World, parse_unique_json};

const MAX_KEYS: usize = 4096;
const MAX_LANGUAGES: usize = 64;
const MAX_KEY: usize = 128;
const MAX_TEXT: usize = 4096;
const MAX_FALLBACKS: usize = 8;
const MAX_DEPTH: usize = 8;
const MAX_OUTPUT: usize = 64 * 1024;
const MAX_DECIMALS: usize = 12;

/// A file with translations:
/// `{"default": "en", "fallback": "", "strings": {"menu.start": {"en": "Start", "ru": "Начать"}}}`
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    default: String,
    fallback: String,
    /// Texts with their languages.
    strings: BTreeMap<String, Vec<(String, String)>>,
}

/// Letters, then parts of letters and digits: `en`, `pt-BR`, `zh-Hans-CN`.
fn check_tag(tag: &str) -> Result<(), String> {
    let mut parts = tag.split('-');
    let first = parts.next().unwrap_or("");
    let is_language =
        (2..=8).contains(&first.len()) && first.bytes().all(|b| b.is_ascii_alphabetic());
    let is_part =
        |p: &str| (1..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric());
    match is_language && tag.len() <= 35 && parts.all(is_part) {
        true => Ok(()),
        false => Err(format!("`{tag}` is no language like en or pt-BR")),
    }
}

impl Table {
    pub fn parse(text: &str) -> Result<Self, String> {
        let json = parse_unique_json(text).map_err(|e| e.to_string())?;
        let top = json.as_object().ok_or("a table is a JSON object")?;
        let known = ["default", "fallback", "strings"];
        if let Some(key) = top.keys().find(|k| !known.contains(&k.as_str())) {
            return Err(format!("unknown field `{key}`"));
        }
        let mut table = Self::default();
        for (name, slot) in [
            ("default", &mut table.default),
            ("fallback", &mut table.fallback),
        ] {
            let tag = match top.get(name) {
                None => "",
                Some(tag) => tag
                    .as_str()
                    .ok_or_else(|| format!("`{name}` must be a text"))?,
            };
            if !tag.is_empty() {
                check_tag(tag)?;
            }
            *slot = tag.into();
        }
        if table.default.is_empty() {
            return Err("`default` must name a language".into());
        }
        let strings = top.get("strings").and_then(JsonValue::as_object);
        let strings = strings.ok_or("`strings` must be an object")?;
        if strings.len() > MAX_KEYS {
            return Err(format!("more than {MAX_KEYS} keys"));
        }
        let mut languages = BTreeSet::new();
        for (key, texts) in strings {
            let fail = |e: String| format!("key `{key}`: {e}");
            if key.is_empty() || key.len() > MAX_KEY {
                return Err(fail(format!("must have 1 to {MAX_KEY} bytes")));
            }
            let texts = texts.as_object();
            let texts = texts.ok_or_else(|| fail("must be an object of languages".into()))?;
            let mut all: Vec<(String, String)> = Vec::new();
            for (tag, text) in texts {
                check_tag(tag).map_err(fail)?;
                if all.iter().any(|(t, _)| t.eq_ignore_ascii_case(tag)) {
                    return Err(fail(format!("`{tag}` is there twice")));
                }
                let text = text.as_str();
                let text = text.ok_or_else(|| fail(format!("`{tag}` must be a text")))?;
                if text.len() > MAX_TEXT {
                    return Err(fail(format!("`{tag}` is longer than {MAX_TEXT} bytes")));
                }
                check(text, 0).map_err(|e| fail(format!("`{tag}`: {e}")))?;
                languages.insert(tag.to_ascii_lowercase());
                all.push((tag.clone(), text.into()));
            }
            table.strings.insert(key.clone(), all);
        }
        if languages.len() > MAX_LANGUAGES {
            return Err(format!("more than {MAX_LANGUAGES} languages"));
        }
        Ok(table)
    }

    pub fn has(&self, key: &str) -> bool {
        self.strings.contains_key(key)
    }

    /// All texts with their keys and languages.
    pub fn texts(&self) -> impl Iterator<Item = (&str, &str, &str)> {
        self.strings.iter().flat_map(|(key, texts)| {
            let texts = texts.iter();
            texts.map(move |(tag, text)| (key.as_str(), tag.as_str(), text.as_str()))
        })
    }

    /// The language of the table that is closest to a tag: the same one, else without its last
    /// part, and so on.
    pub fn matching(&self, tag: &str) -> Option<&str> {
        let mut wanted = tag.trim();
        check_tag(wanted).ok()?;
        loop {
            let own = [self.default.as_str(), self.fallback.as_str()].into_iter();
            let mut all = own.chain(self.texts().map(|(_, tag, _)| tag));
            if let Some(found) = all.find(|t| t.eq_ignore_ascii_case(wanted)) {
                return Some(found);
            }
            wanted = &wanted[..wanted.rfind('-')?];
        }
    }

    /// The text of the first language that has one, and that language.
    fn find(&self, key: &str, languages: &[&str]) -> Option<(&str, &str)> {
        let texts = self.strings.get(key)?;
        let own = [self.fallback.as_str(), self.default.as_str()];
        languages.iter().chain(&own).find_map(|wanted| {
            let mut texts = texts.iter();
            let (tag, text) = texts.find(|(tag, _)| tag.eq_ignore_ascii_case(wanted))?;
            Some((text.as_str(), tag.as_str()))
        })
    }

    /// Translates a key: into `language`, else one of `fallbacks` (with commas between them), else
    /// the languages of the table.
    pub fn text(
        &self,
        key: &str,
        language: &str,
        fallbacks: &str,
        args: &[TextArg],
    ) -> Option<String> {
        let more = fallbacks.split(',').map(str::trim).take(MAX_FALLBACKS);
        let languages: Vec<&str> = [language.trim()].into_iter().chain(more).collect();
        let (text, tag) = self.find(key, &languages)?;
        let mut out = String::with_capacity(text.len());
        expand(text, tag, args, 0, &mut out);
        Some(out)
    }
}

/// All tables that were loaded, by the name of their file.
#[derive(Clone, Debug, Default)]
pub struct Translations {
    tables: HashMap<String, Table>,
}

impl Translations {
    pub fn set(&mut self, file: &str, table: Table) {
        self.tables.insert(file.into(), table);
    }

    pub fn get(&self, file: &str) -> Option<&Table> {
        self.tables.get(file)
    }

    pub fn clear(&mut self) {
        self.tables.clear();
    }

    /// The table and languages that a world has chosen.
    pub fn speak<'a>(&'a self, world: &'a World) -> Speaker<'a> {
        let locale = Locale::of(world);
        let table = locale.and_then(|l| self.get(&l.table));
        Speaker(table.zip(locale))
    }
}

/// Translates the texts of one world.
#[derive(Clone, Copy, Debug)]
pub struct Speaker<'a>(Option<(&'a Table, &'a Locale)>);

impl<'a> Speaker<'a> {
    /// What an object shows instead of its own text, if it has a translation.
    pub fn text(&self, world: &World, entity: Entity) -> Option<Cow<'a, str>> {
        let (table, locale) = self.0?;
        let wanted = world.get::<LocalizedText>(entity)?;
        let (language, more) = (&locale.language, &locale.fallbacks);
        let text = table.text(&wanted.key, language, more, &wanted.args)?;
        Some(text.into())
    }
}

/// `LC_ALL` or, if that is empty, `LANG` as a language: `ru_RU.UTF-8` is `ru-RU`.
pub fn system_language(lc_all: Option<&str>, lang: Option<&str>) -> Option<String> {
    let mut values = [lc_all, lang].into_iter().flatten().map(str::trim);
    let value = values.find(|v| !v.is_empty())?;
    let name = value.split(['.', '@']).next().unwrap_or("");
    let tag = name.replace('_', "-");
    // `C` is too short for a language; `POSIX` only looks like one.
    let is_none = tag.eq_ignore_ascii_case("posix") || check_tag(&tag).is_err();
    (!is_none).then_some(tag)
}

/// What is between a pair of braces.
enum Part<'a> {
    Name(&'a str),
    Plural(&'a str, Vec<(&'a str, &'a str)>),
    Select(&'a str, Vec<(&'a str, &'a str)>),
    Number(&'a str, NumberFormat),
}

fn part(body: &str) -> Result<Part<'_>, String> {
    let Some((name, rest)) = body.split_once(':') else {
        return Ok(Part::Name(body.trim()));
    };
    let name = name.trim();
    let (kind, rest) = rest.split_once(',').unwrap_or((rest, ""));
    match kind.trim() {
        "plural" => Ok(Part::Plural(name, choices(rest)?)),
        "select" => Ok(Part::Select(name, choices(rest)?)),
        "number" => Ok(Part::Number(name, NumberFormat::parse(rest.trim())?)),
        other => Err(format!("`{{{body}}}`: there is no `{other}`")),
    }
}

/// Places of a sign outside of all braces.
fn top_level(text: &str, sign: u8) -> impl Iterator<Item = usize> {
    let mut depth = 0_usize;
    text.bytes().enumerate().filter_map(move |(i, byte)| {
        match byte {
            b'{' => depth += 1,
            b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        (byte == sign && depth == 0).then_some(i)
    })
}

/// Reads `one=..|other=..`.
fn choices(text: &str) -> Result<Vec<(&str, &str)>, String> {
    let ends = top_level(text, b'|').chain([text.len()]);
    let mut start = 0;
    let parts = ends.map(|end| {
        let part = &text[start..end];
        start = end + 1;
        let cut = top_level(part, b'=').next();
        let (name, body) = part.split_at(cut.ok_or_else(|| format!("`{part}` has no `=`"))?);
        let name = name.trim();
        let fits = |b: u8| b.is_ascii_alphanumeric() || b"_-".contains(&b);
        match !name.is_empty() && name.bytes().all(fits) {
            true => Ok((name, &body[1..])),
            false => Err(format!("`{name}` is no name of a choice")),
        }
    });
    parts.collect()
}

/// The end of what an opening brace at the start of `text` begins.
fn closing(text: &str) -> Option<usize> {
    if !text.starts_with('{') {
        return None;
    }
    let mut depth = 0_usize;
    for (i, byte) in text.bytes().enumerate() {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Takes a template apart: plain text and what is between braces, both as written.
fn pieces<'a>(mut text: &'a str, mut each: impl FnMut(&'a str, Option<&'a str>)) {
    while let Some(at) = text.find(['{', '}']) {
        let (before, rest) = text.split_at(at);
        each(before, None);
        let used = if rest.starts_with("{{") || rest.starts_with("}}") {
            each(&rest[..1], None);
            2
        } else if let Some(end) = closing(rest) {
            each(&rest[..=end], Some(&rest[1..end]));
            end + 1
        } else {
            each(&rest[..1], None);
            1
        };
        text = &rest[used..];
    }
    each(text, None);
}

/// What is wrong with a template.
fn check(text: &str, depth: usize) -> Result<(), String> {
    if depth > MAX_DEPTH {
        return Err(format!("more than {MAX_DEPTH} choices in each other"));
    }
    let mut result = Ok(());
    pieces(text, |_, body| {
        let Some(body) = body.filter(|_| result.is_ok()) else {
            return;
        };
        result = part(body).and_then(|part| match part {
            Part::Plural(_, choices) | Part::Select(_, choices) => {
                let mut bodies = choices.iter();
                bodies.try_for_each(|(_, body)| check(body, depth + 1))
            }
            _ => Ok(()),
        });
    });
    result
}

/// Fills in a template. What cannot be filled in stays as it is written, and what was filled in is
/// not looked at again.
fn expand(text: &str, language: &str, args: &[TextArg], depth: usize, out: &mut String) {
    pieces(text, |piece, body| {
        if out.len() >= MAX_OUTPUT {
            return;
        }
        let value = |name: &str| {
            args.iter()
                .find(|a| a.name == name)
                .map(|a| a.value.as_str())
        };
        let done = body.and_then(|body| {
            let choice = match part(body).ok()? {
                Part::Name(name) => {
                    out.push_str(value(name)?);
                    return Some(());
                }
                Part::Number(name, format) => {
                    out.push_str(&format.apply(value(name)?)?);
                    return Some(());
                }
                Part::Plural(name, all) => choose(&all, plural_form(language, value(name)?))?,
                Part::Select(name, all) => choose(&all, value(name)?)?,
            };
            (depth < MAX_DEPTH).then(|| expand(choice, language, args, depth + 1, out))
        });
        if done.is_none() {
            out.push_str(piece);
        }
    });
    if out.len() > MAX_OUTPUT {
        out.truncate(out.floor_char_boundary(MAX_OUTPUT));
    }
}

/// The exact choice, else one that differs in the case of its letters, else `other`.
fn choose<'a>(choices: &[(&str, &'a str)], wanted: &str) -> Option<&'a str> {
    let find = |is_it: &dyn Fn(&str) -> bool| choices.iter().find(|c| is_it(c.0));
    let found = find(&|c| c == wanted)
        .or_else(|| find(&|c| c.eq_ignore_ascii_case(wanted)))
        .or_else(|| find(&|c| c.eq_ignore_ascii_case("other")));
    found.map(|(_, body)| *body)
}

/// Like `0`, `0.00`, `#,##0.0` or `+0`.
#[derive(Clone, Copy)]
struct NumberFormat {
    plus: bool,
    grouped: bool,
    /// As many as the number has if there is no format.
    decimals: Option<usize>,
}

impl NumberFormat {
    fn parse(text: &str) -> Result<Self, String> {
        let (plus, format) = match text.strip_prefix('+') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        if text.is_empty() {
            return Ok(Self {
                plus,
                grouped: false,
                decimals: None,
            });
        }
        let (whole, part) = format.split_once('.').unwrap_or((format, ""));
        let decimals = part.len();
        let is_whole = whole.contains('0') && whole.bytes().all(|b| b"0#,".contains(&b));
        let is_part = part.bytes().all(|b| b == b'0') && decimals <= MAX_DECIMALS;
        if !is_whole || !is_part || format.ends_with('.') {
            return Err(format!("`{text}` is no number format like #,##0.00"));
        }
        Ok(Self {
            plus,
            grouped: whole.contains(','),
            decimals: Some(decimals),
        })
    }

    fn apply(self, text: &str) -> Option<String> {
        let value: f64 = text.trim().parse().ok()?;
        if !value.is_finite() {
            return None;
        }
        let digits = match self.decimals {
            Some(n) => format!("{:.n$}", value.abs()),
            None => format!("{}", value.abs()),
        };
        let is_zero = digits.bytes().all(|b| b == b'0' || b == b'.');
        let sign = match value < 0.0 {
            true if !is_zero => "-",
            false if self.plus => "+",
            _ => "",
        };
        let (whole, part) = digits.split_at(digits.find('.').unwrap_or(digits.len()));
        let mut out = String::from(sign);
        for (i, digit) in whole.chars().enumerate() {
            if self.grouped && i > 0 && (whole.len() - i).is_multiple_of(3) {
                out.push(',');
            }
            out.push(digit);
        }
        Some(out + part)
    }
}

/// Plural form of a number, as the Unicode rules have it. What is no number is `other`, and so is
/// `1.0` in most languages: the digits count as they are written.
pub fn plural_form(language: &str, number: &str) -> &'static str {
    let number = number.trim();
    let Some(n) = number.parse::<f64>().ok().filter(|n| n.is_finite()) else {
        return "other";
    };
    let n = n.abs();
    let plain = match number.contains(['e', 'E']) {
        true => n.to_string(),
        false => number.into(),
    };
    let part = plain.split_once('.').map_or("", |(_, part)| part);
    let is_whole = part.is_empty();
    let whole = n.trunc();
    let (tens, hundreds) = (whole % 10.0, whole % 100.0);
    let is_few = (2.0..=4.0).contains(&tens) && !(12.0..=14.0).contains(&hundreds);
    let is_one = is_whole && whole == 1.0;
    let is_million = is_whole && whole != 0.0 && whole % 1e6 == 0.0;
    let is_teen = |v: f64| (11.0..=19.0).contains(&v) && v.fract() == 0.0;
    // The last two digits behind the point.
    let last = part.get(part.len().saturating_sub(2)..).unwrap_or("");
    let last: f64 = last.parse().unwrap_or(0.0);
    let tag = language.to_ascii_lowercase();
    match tag.split('-').next().unwrap_or("") {
        "ru" | "uk" | "be" => match is_whole {
            false => "other",
            true if tens == 1.0 && hundreds != 11.0 => "one",
            true if is_few => "few",
            true => "many",
        },
        "pl" => match is_whole {
            false => "other",
            true if is_one => "one",
            true if is_few => "few",
            true => "many",
        },
        "cs" | "sk" => match is_whole {
            false => "many",
            true if is_one => "one",
            true if (2.0..=4.0).contains(&whole) => "few",
            true => "other",
        },
        "ja" | "ko" | "zh" | "vi" | "th" | "id" | "ms" => "other",
        "fr" if whole <= 1.0 => "one",
        "pt" if whole <= 1.0 && tag != "pt-pt" => "one",
        "es" if n == 1.0 => "one",
        "fr" | "pt" | "es" | "it" if is_million => "many",
        "fr" | "es" => "other",
        "ar" | "cy" if n == 0.0 => "zero",
        "ar" | "cy" if n == 1.0 => "one",
        "ar" | "cy" if n == 2.0 => "two",
        "ar" if n.fract() == 0.0 && hundreds >= 3.0 => match hundreds <= 10.0 {
            true => "few",
            false => "many",
        },
        "cy" if n == 3.0 => "few",
        "cy" if n == 6.0 => "many",
        "ar" | "cy" => "other",
        "he" if whole == 0.0 && !is_whole => "one",
        "he" if whole == 2.0 && is_whole => "two",
        "da" if n > 0.0 && n < 2.0 => "one",
        "hi" | "fa" if n <= 1.0 => "one",
        "ro" if is_one => "one",
        "ro" if !is_whole || n == 0.0 || (1.0..=19.0).contains(&hundreds) => "few",
        "hr" | "sr" | "bs" => {
            let (tens, hundreds) = match is_whole {
                true => (tens, hundreds),
                false => (last % 10.0, last),
            };
            match tens {
                1.0 if hundreds != 11.0 => "one",
                2.0..=4.0 if !(12.0..=14.0).contains(&hundreds) => "few",
                _ => "other",
            }
        }
        "lt" if n.fract() != 0.0 => "many",
        "lt" if is_teen(hundreds) || tens == 0.0 => "other",
        "lt" if tens == 1.0 => "one",
        "lt" => "few",
        "lv" if n % 10.0 == 0.0 || is_teen(n % 100.0) => "zero",
        "lv" if part.len() == 2 && is_teen(last) => "zero",
        "lv" if n % 10.0 == 1.0 || last % 10.0 == 1.0 => "one",
        "lv" => "other",
        "sl" if !is_whole => "few",
        "sl" => match hundreds {
            1.0 => "one",
            2.0 => "two",
            3.0 | 4.0 => "few",
            _ => "other",
        },
        "tr" | "hu" | "bg" | "el" | "no" | "nb" | "nn" if n == 1.0 => "one",
        _ if is_one => "one",
        _ => "other",
    }
}
