//! Translations.
mod common;

use common::Dice;
use v2_ecs::World;
use v2_ui::game::{Locale, LocalizedText, TextArg};
use v2_ui::locale::*;

fn args(pairs: &[(&str, &str)]) -> Vec<TextArg> {
    let pair = |(name, value): &(&str, &str)| TextArg {
        name: name.to_string(),
        value: value.to_string(),
    };
    pairs.iter().map(pair).collect()
}

fn table(strings: &str) -> Table {
    let text = format!(r#"{{"default":"en","fallback":"de","strings":{{{strings}}}}}"#);
    Table::parse(&text).unwrap()
}

/// Fills in one English template.
fn fill(template: &str, pairs: &[(&str, &str)]) -> String {
    let table = table(&format!(r#""x":{{"en":"{template}"}}"#));
    table.text("x", "", "", &args(pairs)).unwrap()
}

#[test]
fn fallback_order() {
    let all = table(
        r#""all":{"en":"E","de":"D","fr":"F","pt-BR":"P"},"some":{"en":"E","de":"D"},
        "english":{"en":"E"},"other":{"fr":"F"}"#,
    );
    let text = |key: &str, language: &str, more: &str| all.text(key, language, more, &[]);
    assert_eq!(text("all", "PT-br", "").unwrap(), "P");
    assert_eq!(text("all", "it", "es, fr").unwrap(), "F");
    assert_eq!(text("some", "it", "es, fr").unwrap(), "D");
    assert_eq!(text("english", "it", "").unwrap(), "E");
    assert_eq!(text("other", "it", ""), None);
    assert_eq!(text("nothing", "en", ""), None);
}

#[test]
fn the_text_of_an_object_is_translated() {
    let mut words = Translations::default();
    let start = r#""start":{"en":"Start","ru":"Начать"}"#;
    words.set("text/menu.json", table(start));
    let mut world = World::new();
    let [button, lost, voice] = [(); 3].map(|()| world.spawn());
    world.insert(button, LocalizedText::new("start"));
    world.insert(lost, LocalizedText::new("stop"));
    assert_eq!(words.speak(&world).text(&world, button), None);
    let locale = Locale {
        table: "text/menu.json".into(),
        language: "ru".into(),
        fallbacks: String::new(),
    };
    world.insert(voice, locale);
    assert_eq!(words.speak(&world).text(&world, button).unwrap(), "Начать");
    assert_eq!(words.speak(&world).text(&world, lost), None);
}

#[test]
fn russian_plurals() {
    let form = "{n} {n:plural,one=блок|few=блока|many=блоков|other=блока с лишним}";
    let text = format!(r#""x":{{"ru":"{form}"}}"#);
    let table = table(&text);
    for (n, wanted) in [
        ("0", "блоков"),
        ("1", "блок"),
        ("2", "блока"),
        ("4", "блока"),
        ("5", "блоков"),
        ("11", "блоков"),
        ("12", "блоков"),
        ("21", "блок"),
        ("22", "блока"),
        ("111", "блоков"),
        ("112", "блоков"),
        ("121", "блок"),
        ("-1", "блок"),
        ("1.5", "блока с лишним"),
        ("1.0", "блока с лишним"),
    ] {
        let text = table.text("x", "ru", "", &args(&[("n", n)]));
        assert_eq!(text.unwrap(), format!("{n} {wanted}"));
    }
}

#[test]
fn plural_forms_of_other_languages() {
    for (language, forms) in [
        (
            "en",
            [
                ("1", "one"),
                ("1.0", "other"),
                ("0", "other"),
                ("2", "other"),
            ],
        ),
        (
            "de-AT",
            [
                ("1", "one"),
                ("1.0", "other"),
                ("0", "other"),
                ("2", "other"),
            ],
        ),
        (
            "fr",
            [
                ("0", "one"),
                ("1.5", "one"),
                ("2", "other"),
                ("1000000", "many"),
            ],
        ),
        (
            "es",
            [
                ("1.0", "one"),
                ("0", "other"),
                ("1000000", "many"),
                ("2", "other"),
            ],
        ),
        (
            "pt",
            [
                ("0", "one"),
                ("1", "one"),
                ("2", "other"),
                ("3000000", "many"),
            ],
        ),
        (
            "pt-PT",
            [
                ("0", "other"),
                ("1", "one"),
                ("1.5", "other"),
                ("2", "other"),
            ],
        ),
        (
            "it",
            [
                ("0", "other"),
                ("1", "one"),
                ("1.0", "other"),
                ("2000000", "many"),
            ],
        ),
        (
            "pl",
            [
                ("1", "one"),
                ("21", "many"),
                ("22", "few"),
                ("1.5", "other"),
            ],
        ),
        (
            "cs",
            [("1", "one"), ("3", "few"), ("5", "other"), ("1.5", "many")],
        ),
        (
            "uk",
            [
                ("21", "one"),
                ("23", "few"),
                ("13", "many"),
                ("0.1", "other"),
            ],
        ),
        (
            "ar",
            [("0", "zero"), ("2", "two"), ("103", "few"), ("111", "many")],
        ),
        (
            "ar-EG",
            [
                ("1", "one"),
                ("100", "other"),
                ("102", "other"),
                ("3.5", "other"),
            ],
        ),
        (
            "he",
            [("1", "one"), ("0.5", "one"), ("2", "two"), ("2.0", "other")],
        ),
        (
            "da",
            [
                ("1", "one"),
                ("0.5", "one"),
                ("0", "other"),
                ("2.1", "other"),
            ],
        ),
        (
            "hi",
            [
                ("0", "one"),
                ("0.5", "one"),
                ("1.0", "one"),
                ("1.5", "other"),
            ],
        ),
        (
            "fa",
            [("0", "one"), ("1", "one"), ("2", "other"), ("1.1", "other")],
        ),
        (
            "ro",
            [("1", "one"), ("0", "few"), ("119", "few"), ("20", "other")],
        ),
        (
            "ro-MD",
            [
                ("1.5", "few"),
                ("101", "few"),
                ("100", "other"),
                ("2", "few"),
            ],
        ),
        (
            "sr",
            [
                ("21", "one"),
                ("2.1", "one"),
                ("1.14", "other"),
                ("5.23", "few"),
            ],
        ),
        (
            "hr",
            [
                ("11", "other"),
                ("22", "few"),
                ("12", "other"),
                ("5.11", "other"),
            ],
        ),
        (
            "lt",
            [
                ("21", "one"),
                ("9", "few"),
                ("11", "other"),
                ("1.5", "many"),
            ],
        ),
        (
            "lv",
            [
                ("10", "zero"),
                ("21", "one"),
                ("0.1", "one"),
                ("0.11", "zero"),
            ],
        ),
        (
            "sl",
            [
                ("101", "one"),
                ("102", "two"),
                ("104", "few"),
                ("1.5", "few"),
            ],
        ),
        (
            "cy",
            [("0", "zero"), ("3", "few"), ("6", "many"), ("4", "other")],
        ),
        (
            "tr",
            [("1.0", "one"), ("1", "one"), ("0", "other"), ("2", "other")],
        ),
        (
            "zh-Hans",
            [
                ("1", "other"),
                ("0", "other"),
                ("2", "other"),
                ("5", "other"),
            ],
        ),
        (
            "xx",
            [
                ("1", "one"),
                ("1e0", "one"),
                ("nan", "other"),
                ("many", "other"),
            ],
        ),
    ] {
        for (n, wanted) in forms {
            assert_eq!(plural_form(language, n), wanted, "{language} {n}");
        }
    }
}

#[test]
fn plural_rules_of_the_supplying_language() {
    // Chosen is Russian, but the text is English.
    let text = r#""x":{"en":"{n:plural,one=one|few=few|other=other}"}"#;
    let table = table(text);
    for (n, wanted) in [("1", "one"), ("2", "other"), ("21", "other")] {
        let text = table.text("x", "ru", "", &args(&[("n", n)]));
        assert_eq!(text.unwrap(), wanted);
    }
}

#[test]
fn braces_and_unknown_names() {
    let pairs = [("name", "Ann"), ("n", "2"), ("who", "cat")];
    for (template, wanted) in [
        ("{name}, {{name}}!", "Ann, {name}!"),
        ("{nobody} { name }", "{nobody} Ann"),
        ("a { b } c }", "a { b } c }"),
        ("}} {", "} {"),
        ("{n:plural,one=1}", "{n:plural,one=1}"),
        ("{m:plural,other=1}", "{m:plural,other=1}"),
        ("{n:plural,other={name} has {n}}", "Ann has 2"),
        ("{n:plural,other={{{n}}}}", "{2}"),
        ("{who:select,Cat=C|cat=c|other=o}", "c"),
        ("{who:select,Cat=C|dog=d}", "C"),
        ("{who:select,dog=d|other=o}", "o"),
        ("{who:select,dog=d}", "{who:select,dog=d}"),
        ("{who:select,cat={n:plural,other=a=b}|dog=}", "a=b"),
    ] {
        assert_eq!(fill(template, &pairs), wanted, "{template}");
    }
}

#[test]
fn numbers_are_grouped() {
    for (format, n, wanted) in [
        ("", "1234.50", "1234.5"),
        (",0", "1234.5", "1234"),
        (",0.00", "-1234.5", "-1234.50"),
        (",#,##0.0", "1234567.89", "1,234,567.9"),
        (",#,##0", "999", "999"),
        (",+0", "3", "+3"),
        (",0", "-0.2", "0"),
        (",0", "lots", "{n:number,0}"),
    ] {
        let template = format!("{{n:number{format}}}");
        assert_eq!(fill(&template, &[("n", n)]), wanted, "{template} {n}");
    }
}

#[test]
fn arguments_are_not_expanded() {
    let pairs = [("a", "{b} {{"), ("b", "no"), ("n", "1")];
    assert_eq!(fill("{a}", &pairs), "{b} {{");
    assert_eq!(fill("{n:plural,one={a}}", &pairs), "{b} {{");
}

#[test]
fn tag_matching() {
    let table = table(r#""x":{"en":"","ru":"","zh-Hans":"","pt-BR":""}"#);
    for (tag, wanted) in [
        ("ru-RU", Some("ru")),
        ("ZH-hans-CN", Some("zh-Hans")),
        ("zh", None),
        ("pt-PT", None),
        ("de-DE", Some("de")),
        ("e", None),
        ("", None),
    ] {
        assert_eq!(table.matching(tag), wanted, "{tag}");
    }
    for (lc_all, lang, wanted) in [
        (None, Some("ru_RU.UTF-8"), Some("ru-RU")),
        (Some("de_DE@euro"), Some("ru_RU"), Some("de-DE")),
        (Some(""), Some("fr"), Some("fr")),
        // It is set, so the other one does not count.
        (Some("C"), Some("fr"), None),
        (Some("C.UTF-8"), None, None),
        (Some("POSIX"), None, None),
        (None, None, None),
    ] {
        assert_eq!(system_language(lc_all, lang).as_deref(), wanted);
    }
}

#[test]
fn a_broken_table_names_the_key() {
    let whole = |strings: &str| format!(r#"{{"default":"en","strings":{{{strings}}}}}"#);
    let deep = "{n:plural,other=".repeat(10) + &"}".repeat(10);
    for (text, wanted) in [
        (
            whole(r#""a":{"en":"1"},"a":{"en":"2"}"#),
            "`a` is there twice",
        ),
        (
            whole(r#""a":{"en":"1","EN":"2"}"#),
            "key `a`: `en` is there twice",
        ),
        (
            whole(r#""a":{"en":"{when:date}"}"#),
            "key `a`: `en`: `{when:date}`: there is no `date`",
        ),
        (
            whole(r#""a":{"en":"{n:plural,one={n:ordinal,one=1}}"}"#),
            "there is no `ordinal`",
        ),
        (whole(r#""a":{"en":"{n:number,abc}"}"#), "no number format"),
        (whole(r#""a":{"en":"{n:plural,one}"}"#), "has no `=`"),
        (whole(&format!(r#""a":{{"en":"{deep}"}}"#)), "more than 8"),
        (whole(r#""a":{"e":"1"}"#), "no language"),
        (whole(r#""a":{"en":1}"#), "must be a text"),
        (whole(r#""a":"text""#), "must be an object"),
        (r#"{"strings":{}}"#.into(), "default"),
        (r#"{"default":"en","strings":{},"more":1}"#.into(), "`more`"),
        ("[]".into(), "object"),
    ] {
        let error = Table::parse(&text).unwrap_err();
        assert!(error.contains(wanted), "{error} has no {wanted}");
    }
}

#[test]
fn random_templates_never_panic() {
    let parts = [
        "{",
        "}",
        "|",
        "=",
        ",",
        ":",
        "n",
        "plural",
        "select",
        "number",
        "other",
        "one",
        "#,##0.0",
        "0",
        " ",
        "я",
        "{n}",
        "{{",
        "}}",
        "{n:plural,other=",
        "+",
    ];
    let mut dice = Dice(11);
    let mut good = 0;
    for _ in 0..50_000 {
        let count = dice.roll(14);
        let text: String = (0..count).map(|_| parts[dice.roll(parts.len())]).collect();
        let text = format!(r#"{{"default":"en","strings":{{"x":{{"en":"{text}"}}}}}}"#);
        if let Ok(table) = Table::parse(&text) {
            table
                .text("x", "ru", "", &args(&[("n", "1.5"), ("я", "{n}")]))
                .unwrap();
            good += 1;
        }
    }
    assert!(good > 1000);
}
