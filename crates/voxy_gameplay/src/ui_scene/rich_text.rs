//! Unity-style inline `<color>` markup for authored UI labels.
//!
//! [`UiRichText`] is a marker component (`game.ui-rich-text.v1`) attached to a
//! same-owner [`UiElement`]. Presence opts that element's `UiText.content` into
//! markup parsing; elements without the component keep their legacy literal
//! text bit-for-bit. Textless elements are valid no-ops. Editable
//! `game.ui-text-input.v1` owners are rejected: typed values and placeholders
//! are never parsed as markup (tooltips, dropdown option labels, input hints and
//! accessibility strings are likewise not rich on their own).
//!
//! # Supported markup
//!
//! - `<color=#RGB>`, `<color=#RRGGBB>`, `<color=#RRGGBBAA>` and a small set of
//!   basic named colours (`red`, `blue`, `green`, `white`, `black`, `yellow`,
//!   `cyan`, `magenta`, `gray`, `grey`, `orange`, `purple`, `brown`, `pink`,
//!   `lime`, `teal`, `navy`, `olive`, `maroon`, `silver`, `aqua`, `fuchsia`).
//! - `</color>` closes the innermost open colour; nested colours override the
//!   enclosing colour for the bytes between their tags.
//! - Tag names and hex digits and named colours are ASCII case-insensitive.
//!   ASCII whitespace is allowed around `=` and before the closing `>`; it is
//!   not allowed between `<` (or `</`) and the tag name.
//! - `<<` produces one literal `<` (so `<<color=red>x` displays
//!   `<color=red>x` without colouring it).
//! - An unclosed `<color=...>` extends to the end of the text. An unmatched
//!   `</color>` and every malformed tag are copied literally as plain text.
//!   A bare `<` that does not start a valid tag stays literal too.
//!
//! Parsing happens after localization formatting/placeholder substitution (and
//! pseudo-localization, which preserves recognised colour tags like format
//! syntax). `UiElement::text.content` in the authored scene is never mutated:
//! extraction replaces the snapshot's `UiText.content` with the stripped plain
//! text and records effective, non-overlapping, sorted `UiRichTextSpan` byte
//! ranges over that stripped text. Spans never split a UTF-8 character and
//! adjacent runs with the same colour are coalesced. A component present with
//! no colour tag yields `Some(empty)`; absence yields `None` (legacy).
//!
//! # Painting
//!
//! For the final main-text pass a span replaces the main glyph RGB with the tag
//! colour and multiplies the tag alpha by the snapshot `UiText.color` alpha,
//! which already includes the effective `UiCanvasGroup` alpha:
//! `alpha = tag_alpha * UiText.color.alpha`. Text outside every span keeps
//! `UiText.color` exactly. Shadow and outline decoration passes keep their own
//! pass colours and are never tinted by per-glyph spans. Glyph lookup uses the
//! shaped `PlacedGlyph.cluster`, which is a UTF-8 byte offset into the stripped
//! source text passed to the shaper (paragraph layouts account for wrapped
//! lines and collapsed whitespace); a cluster crossing a span boundary takes
//! the colour at its first source byte.
//!
//! The scene snapshot text budget counts the post-localization source text
//! (markup included) before stripping, so markup cannot bypass the 65536-byte
//! aggregate bound; snapshot preparation validates the smaller stripped text
//! and the span ranges again.
use super::localization::ResolvedUiText;
use super::{UiAccessibility, UiElement, UiElementSnapshot};
use crate::GameplayError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use voxy_scene::{NodeId, SceneGraph};

pub const UI_RICH_TEXT_SCHEMA: &str = "game.ui-rich-text.v1";

/// Marker component enabling inline `<color>` markup on the same-owner
/// `game.ui-element.v1` label. It has no fields (`{}`); attach it only to
/// elements whose `UiText.content` should be parsed. Textless elements are
/// valid no-ops; editable text-input owners are rejected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiRichText {}

/// One effective coloured run over the snapshot's stripped (`UiText.content`)
/// text. `start..end` are UTF-8 byte offsets (`start < end`, on character
/// boundaries, sorted and non-overlapping) and `color` is the tag's straight
/// RGBA in `0..=1`. The tag RGB replaces the main-text RGB; the tag alpha
/// multiplies the snapshot `UiText.color` alpha at paint time.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiRichTextSpan {
    pub start: usize,
    pub end: usize,
    pub color: [f32; 4],
}

impl UiRichTextSpan {
    /// A span is non-empty and its colour is finite and within `0..=1`.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.start < self.end
            && self
                .color
                .iter()
                .all(|value| value.is_finite() && (0.0..=1.0).contains(value))
    }
}

/// Result of parsing one `UiText.content` string.
#[derive(Clone, Debug, PartialEq)]
pub struct ParsedUiRichText {
    /// Stripped plain text for shaping, labels, accessibility and layout.
    pub text: String,
    /// Effective byte-range colour spans over `text`.
    pub spans: Box<[UiRichTextSpan]>,
}

/// True when `spans` are ordered, non-overlapping, non-empty UTF-8 byte ranges
/// of `text` with finite colours in `0..=1`.
#[must_use]
pub fn rich_text_spans_valid(spans: &[UiRichTextSpan], text: &str) -> bool {
    let mut previous_end = 0;
    for span in spans {
        if !span.valid()
            || span.start < previous_end
            || span.end > text.len()
            || !text.is_char_boundary(span.start)
            || !text.is_char_boundary(span.end)
        {
            return false;
        }
        previous_end = span.end;
    }
    true
}

/// True when the snapshot's optional spans are absent, or cover ranges of its
/// stripped `UiText.content` text. A span list without text is invalid.
#[must_use]
pub fn rich_text_valid(element: &UiElementSnapshot) -> bool {
    match (&element.rich_text, element.descriptor.text.as_ref()) {
        (None, _) => true,
        (Some(spans), Some(text)) => rich_text_spans_valid(spans, &text.content),
        (Some(_), None) => false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tag {
    Open([f32; 4]),
    Close,
}

/// ASCII case-insensitive CSS basic named colours (including `grey`, `aqua`,
/// `fuchsia` and `magenta` aliases) as 24-bit RGB.
const NAMED_COLORS: [(&str, u32); 22] = [
    ("black", 0x00_00_00),
    ("silver", 0xC0_C0_C0),
    ("gray", 0x80_80_80),
    ("grey", 0x80_80_80),
    ("white", 0xFF_FF_FF),
    ("maroon", 0x80_00_00),
    ("red", 0xFF_00_00),
    ("purple", 0x80_00_80),
    ("fuchsia", 0xFF_00_FF),
    ("magenta", 0xFF_00_FF),
    ("green", 0x00_80_00),
    ("lime", 0x00_FF_00),
    ("olive", 0x80_80_00),
    ("yellow", 0xFF_FF_00),
    ("navy", 0x00_00_80),
    ("blue", 0x00_00_FF),
    ("teal", 0x00_80_80),
    ("aqua", 0x00_FF_FF),
    ("cyan", 0x00_FF_FF),
    ("orange", 0xFF_A5_00),
    ("brown", 0xA5_2A_2A),
    ("pink", 0xFF_C0_CB),
];

fn rgb_color(rgb: u32) -> [f32; 4] {
    [
        ((rgb >> 16) & 0xFF) as u8 as f32 / 255.0,
        ((rgb >> 8) & 0xFF) as u8 as f32 / 255.0,
        (rgb & 0xFF) as u8 as f32 / 255.0,
        1.0,
    ]
}

fn hex_color(value: &str) -> Option<[f32; 4]> {
    let digits = value.strip_prefix('#')?;
    let mut channels = [0_u8; 4];
    match digits.len() {
        3 => {
            for (index, byte) in digits.bytes().enumerate() {
                let digit = (byte as char).to_digit(16)? as u8;
                channels[index] = digit * 17;
            }
        }
        6 | 8 => {
            for (index, pair) in digits.as_bytes().chunks_exact(2).enumerate() {
                let high = (pair[0] as char).to_digit(16)? as u8;
                let low = (pair[1] as char).to_digit(16)? as u8;
                channels[index] = high * 16 + low;
            }
        }
        _ => return None,
    }
    if digits.len() != 8 {
        channels[3] = 0xFF;
    }
    Some([
        f32::from(channels[0]) / 255.0,
        f32::from(channels[1]) / 255.0,
        f32::from(channels[2]) / 255.0,
        f32::from(channels[3]) / 255.0,
    ])
}

fn named_color(value: &str) -> Option<[f32; 4]> {
    NAMED_COLORS
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(value))
        .map(|&(_, rgb)| rgb_color(rgb))
}

fn color_value(value: &str) -> Option<[f32; 4]> {
    if value.starts_with('#') {
        hex_color(value)
    } else {
        named_color(value)
    }
}

/// Scans one well-formed tag starting at `start` and returns its kind and byte
/// length. Anything not matching the documented grammar returns `None` so the
/// caller keeps it literal.
fn scan_tag(source: &str, start: usize) -> Option<(Tag, usize)> {
    let bytes = source.as_bytes();
    if bytes.get(start) != Some(&b'<') {
        return None;
    }
    let mut cursor = start + 1;
    let closing = bytes.get(cursor) == Some(&b'/');
    if closing {
        cursor += 1;
    }
    let name_start = cursor;
    while bytes.get(cursor).is_some_and(u8::is_ascii_alphabetic) {
        cursor += 1;
    }
    if cursor == name_start
        || !source
            .get(name_start..cursor)?
            .eq_ignore_ascii_case("color")
    {
        return None;
    }
    while bytes.get(cursor).is_some_and(u8::is_ascii_whitespace) {
        cursor += 1;
    }
    if closing {
        if bytes.get(cursor) != Some(&b'>') {
            return None;
        }
        return Some((Tag::Close, cursor + 1 - start));
    }
    if bytes.get(cursor) != Some(&b'=') {
        return None;
    }
    cursor += 1;
    while bytes.get(cursor).is_some_and(u8::is_ascii_whitespace) {
        cursor += 1;
    }
    let value_start = cursor;
    while cursor < bytes.len() && !bytes[cursor].is_ascii_whitespace() && bytes[cursor] != b'>' {
        cursor += 1;
    }
    if cursor == value_start {
        return None;
    }
    let color = color_value(source.get(value_start..cursor)?)?;
    while bytes.get(cursor).is_some_and(u8::is_ascii_whitespace) {
        cursor += 1;
    }
    if bytes.get(cursor) != Some(&b'>') {
        return None;
    }
    Some((Tag::Open(color), cursor + 1 - start))
}

/// Byte length of the well-formed `<color=...>` or `</color>` tag starting at
/// `index`, or `None`. Used by pseudo-localization to keep markup intact while
/// mapping the text between tags.
#[must_use]
pub fn rich_text_tag_len(source: &str, index: usize) -> Option<usize> {
    scan_tag(source, index).map(|(_, length)| length)
}

fn flush_span(spans: &mut Vec<UiRichTextSpan>, stack: &[[f32; 4]], start: usize, end: usize) {
    let Some(color) = stack.last().copied() else {
        return;
    };
    if start >= end {
        return;
    }
    if let Some(last) = spans.last_mut()
        && last.end == start
        && last.color == color
    {
        last.end = end;
        return;
    }
    spans.push(UiRichTextSpan { start, end, color });
}

/// Parses one `UiText.content` string into stripped plain text and effective
/// colour spans. Malformed markup never fails: it stays literal text.
#[must_use]
pub fn parse_ui_rich_text(source: &str) -> ParsedUiRichText {
    let mut text = String::with_capacity(source.len());
    let mut spans: Vec<UiRichTextSpan> = Vec::new();
    let mut stack: Vec<[f32; 4]> = Vec::new();
    let mut run_start = 0_usize;
    let mut cursor = 0_usize;
    while cursor < source.len() {
        let Some(character) = source[cursor..].chars().next() else {
            break;
        };
        if character == '<' {
            if source.as_bytes().get(cursor + 1) == Some(&b'<') {
                text.push('<');
                cursor += 2;
                continue;
            }
            if let Some((tag, length)) = scan_tag(source, cursor) {
                match tag {
                    Tag::Open(color) => {
                        flush_span(&mut spans, &stack, run_start, text.len());
                        stack.push(color);
                        run_start = text.len();
                    }
                    Tag::Close => {
                        if stack.is_empty() {
                            text.push_str(&source[cursor..cursor + length]);
                        } else {
                            flush_span(&mut spans, &stack, run_start, text.len());
                            stack.pop();
                            run_start = text.len();
                        }
                    }
                }
                cursor += length;
                continue;
            }
        }
        text.push(character);
        cursor += character.len_utf8();
    }
    flush_span(&mut spans, &stack, run_start, text.len());
    ParsedUiRichText {
        text,
        spans: spans.into_boxed_slice(),
    }
}

impl UiElementSnapshot {
    /// Resolved main-text colour for a glyph whose source cluster begins at
    /// `cluster` (a UTF-8 byte offset in `descriptor.text.content`).
    ///
    /// Returns `None` when no `UiRichTextSpan` covers the byte — including every
    /// legacy element without `game.ui-rich-text.v1` — so callers keep the main
    /// pass colour unchanged. Span RGB replaces the main `UiText.color` RGB and
    /// alpha is `tag_alpha * UiText.color.alpha` (snapshot text alpha already
    /// includes the effective CanvasGroup alpha). Only the final main pass of
    /// [`Self::text_effect_passes`] uses this; decoration passes keep their own
    /// pass colours.
    #[must_use]
    pub fn main_text_glyph_color(&self, cluster: usize) -> Option<[f32; 4]> {
        let spans = self.rich_text.as_deref()?;
        let span = spans
            .iter()
            .find(|span| span.start <= cluster && cluster < span.end)?;
        let base = self.descriptor.text.as_ref()?.color;
        Some([
            span.color[0],
            span.color[1],
            span.color[2],
            span.color[3] * base[3],
        ])
    }
}

/// Validates every `UiRichText` owner, active or inactive: a same-owner
/// `UiElement` is required and editable text-input owners are rejected.
pub(super) fn validate(scene: &SceneGraph) -> Result<(), GameplayError> {
    for (owner, _) in scene.components::<UiRichText>() {
        if scene.component::<UiElement>(owner)?.is_none() {
            return Err("game.ui-rich-text.v1 requires a same-owner game.ui-element.v1".into());
        }
        if scene.component::<crate::UiTextInput>(owner)?.is_some() {
            return Err("game.ui-rich-text.v1 does not apply to game.ui-text-input.v1".into());
        }
    }
    Ok(())
}

/// Parses a same-owner element's post-localization text when the marker
/// component is attached. Returns `None` for elements without the component
/// and for textless elements (valid no-ops); a present component with an empty
/// or tag-free string yields `Some` with an empty span list.
pub(super) fn prepare_element(
    scene: &SceneGraph,
    owner: NodeId,
    descriptor: &mut UiElement,
) -> Result<Option<Box<[UiRichTextSpan]>>, GameplayError> {
    if scene.component::<UiRichText>(owner)?.is_none() {
        return Ok(None);
    }
    let Some(text) = descriptor.text.as_mut() else {
        return Ok(None);
    };
    let parsed = parse_ui_rich_text(&text.content);
    text.content = parsed.text;
    Ok(Some(parsed.spans))
}

/// Applies localization and, for rich-text owners, keeps the existing
/// accessibility mirror behaviour while replacing mirrored raw markup with the
/// element's stripped plain display text. Explicit custom strings stay literal.
pub(super) fn localize_accessibility(
    scene: &SceneGraph,
    owner: NodeId,
    semantics: &mut UiAccessibility,
    resolved: &HashMap<NodeId, ResolvedUiText>,
    descriptors: &super::UiDescriptors,
) -> Result<(), GameplayError> {
    super::localization::localize_accessibility(owner, semantics, resolved);
    let plain = descriptors
        .elements
        .get(&owner)
        .and_then(|element| element.text.as_ref())
        .map(|text| text.content.as_str());
    let Some(plain) = plain else {
        return Ok(());
    };
    if scene.component::<UiRichText>(owner)?.is_none() {
        return Ok(());
    }
    let authored = scene
        .component::<UiElement>(owner)?
        .and_then(|element| element.text.as_ref())
        .map(|text| text.content.as_str());
    let localized = resolved.get(&owner).map(|text| text.content.as_str());
    let mirrored = |value: &str| authored == Some(value) || localized == Some(value);
    if mirrored(&semantics.label) {
        plain.clone_into(&mut semantics.label);
    }
    if mirrored(&semantics.description) {
        plain.clone_into(&mut semantics.description);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_scene::tests::element;
    use crate::{
        LocalizationEntry, LocalizationLocale, LocalizationTable, SceneUiRuntime, UiLocalizedText,
        UiRole, UiText, UiTextInput, extract_scene_ui, prepare_ui_text,
    };
    use std::collections::BTreeMap;
    use voxy_scene::{ObjectId, Transform};

    fn text_element(content: &str, color: [f32; 4]) -> UiElement {
        let mut value = element(None);
        value.text = Some(UiText {
            font: "interface".into(),
            content: content.into(),
            size: 20.0,
            color,
        });
        value
    }

    fn rich_scene(content: &str) -> (SceneGraph, NodeId) {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(owner, text_element(content, [0.9, 0.8, 0.7, 0.5]))
            .unwrap();
        scene.insert_component(owner, UiRichText {}).unwrap();
        (scene, owner)
    }

    fn span(start: usize, end: usize, color: [f32; 4]) -> UiRichTextSpan {
        UiRichTextSpan { start, end, color }
    }

    fn red() -> [f32; 4] {
        [1.0, 0.0, 0.0, 1.0]
    }

    fn blue() -> [f32; 4] {
        [0.0, 0.0, 1.0, 1.0]
    }

    #[test]
    fn parses_hex_rgb_rgba_and_case_insensitive_tags() {
        let parsed = parse_ui_rich_text("<COLOR=#f00>a</Color><color = #00FF80>b</color>");
        assert_eq!(parsed.text, "ab");
        assert_eq!(
            parsed.spans.as_ref(),
            &[
                span(0, 1, [1.0, 0.0, 0.0, 1.0]),
                span(1, 2, [0.0, 1.0, 128.0 / 255.0, 1.0]),
            ]
        );
        let rgba = parse_ui_rich_text("<color=#11223344>x</color>");
        assert_eq!(rgba.text, "x");
        assert_eq!(
            rgba.spans.as_ref(),
            &[span(
                0,
                1,
                [17.0 / 255.0, 34.0 / 255.0, 51.0 / 255.0, 68.0 / 255.0]
            )]
        );
        let named = parse_ui_rich_text("<color=ReD>x</color><color=orange>y</color>");
        assert_eq!(named.text, "xy");
        assert_eq!(
            named.spans.as_ref(),
            &[
                span(0, 1, [1.0, 0.0, 0.0, 1.0]),
                span(1, 2, [1.0, 165.0 / 255.0, 0.0, 1.0]),
            ]
        );
        // Whitespace before `>` and around `=` is accepted on both tag kinds.
        assert_eq!(parse_ui_rich_text("<color=red >a</color >").text, "a");
    }

    #[test]
    fn nested_colors_override_and_unclosed_colors_extend_to_the_end() {
        let nested = parse_ui_rich_text("<color=red>A<color=blue>B</color>C</color>D");
        assert_eq!(nested.text, "ABCD");
        assert_eq!(
            nested.spans.as_ref(),
            &[span(0, 1, red()), span(1, 2, blue()), span(2, 3, red())]
        );
        let unclosed = parse_ui_rich_text("<color=red>A<color=blue>B");
        assert_eq!(unclosed.text, "AB");
        assert_eq!(
            unclosed.spans.as_ref(),
            &[span(0, 1, red()), span(1, 2, blue())]
        );
        // Adjacent equal runs are coalesced, including after a nested override.
        let equal = parse_ui_rich_text("<color=red>A<color=red>B</color>C</color>");
        assert_eq!(equal.text, "ABC");
        assert_eq!(equal.spans.as_ref(), &[span(0, 3, red())]);
        let split = parse_ui_rich_text("<color=red>A</color><color=red>B</color>");
        assert_eq!(split.text, "AB");
        assert_eq!(split.spans.as_ref(), &[span(0, 2, red())]);
    }

    #[test]
    fn unmatched_closing_and_malformed_tags_stay_literal() {
        for source in [
            "A</color>B",
            "<color=#ff>A</color>",
            "<colour=red>x</colour>",
            "<color=notacolor>x</color>",
            "<color=#gg0000>x</color>",
            "<color=#ff0000 x>",
            "<color=#ff0000",
            "a < b",
            "<color>plain</color>",
            "</color >x",
        ] {
            let parsed = parse_ui_rich_text(source);
            assert_eq!(parsed.text, source, "malformed source must stay literal");
            assert!(parsed.spans.is_empty(), "{source:?}");
        }
        // A second close is unmatched and literal after the first closes.
        let parsed = parse_ui_rich_text("<color=red>A</color></color>");
        assert_eq!(parsed.text, "A</color>");
        assert_eq!(parsed.spans.as_ref(), &[span(0, 1, red())]);
        // An unclosed opener extends to the end; its malformed trailing close
        // is literal text inside the active colour.
        let parsed = parse_ui_rich_text("<color=red>A</color");
        assert_eq!(parsed.text, "A</color");
        assert_eq!(parsed.spans.as_ref(), &[span(0, 8, red())]);
    }

    #[test]
    fn double_angle_escape_and_literal_less_than_keep_plain_text_safe() {
        let escaped = parse_ui_rich_text("<<color=red>x");
        assert_eq!(escaped.text, "<color=red>x");
        assert!(escaped.spans.is_empty());
        let escaped_open = parse_ui_rich_text("<<<color=red>x</color>");
        assert_eq!(escaped_open.text, "<x");
        assert_eq!(escaped_open.spans.as_ref(), &[span(1, 2, red())]);
        let no_space = parse_ui_rich_text("a << b < c");
        assert_eq!(no_space.text, "a < b < c");
        assert!(no_space.spans.is_empty());
    }

    #[test]
    fn spans_are_utf8_aligned_byte_ranges_over_stripped_text() {
        let parsed = parse_ui_rich_text("<color=#ff0000>Привет</color> 猫!");
        assert_eq!(parsed.text, "Привет 猫!");
        assert_eq!(parsed.spans.as_ref(), &[span(0, 12, red())]);
        assert!(rich_text_spans_valid(&parsed.spans, &parsed.text));
        let emoji = parse_ui_rich_text("x<color=#00ff00>😀</color>y");
        assert_eq!(emoji.text, "x😀y");
        assert_eq!(emoji.spans.as_ref(), &[span(1, 5, [0.0, 1.0, 0.0, 1.0])]);
        let empty = parse_ui_rich_text("plain <color=red></color>text");
        assert_eq!(empty.text, "plain text");
        assert!(empty.spans.is_empty());
        assert_eq!(parse_ui_rich_text("").text, "");
    }

    #[test]
    fn extraction_strips_markup_keeps_authored_text_and_only_marks_component_owners() {
        let mut scene = SceneGraph::new(3);
        let rich = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                rich,
                text_element("<color=#ff0000>Red</color> plain", [0.9, 0.8, 0.7, 0.5]),
            )
            .unwrap();
        scene.insert_component(rich, UiRichText {}).unwrap();
        let legacy = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                legacy,
                text_element("<color=#ff0000>Red</color> plain", [1.0; 4]),
            )
            .unwrap();
        let textless = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(textless, element(None)).unwrap();
        scene.insert_component(textless, UiRichText {}).unwrap();
        let snapshot = extract_scene_ui(&scene, [400.0, 200.0], 8).unwrap();
        let by_owner = |owner| snapshot.elements.iter().find(|e| e.owner == owner).unwrap();
        let rich_element = by_owner(rich);
        let text = rich_element.descriptor.text.as_ref().unwrap();
        assert_eq!(text.content, "Red plain");
        assert_eq!(text.color, [0.9, 0.8, 0.7, 0.5]);
        assert_eq!(
            rich_element.rich_text.as_deref(),
            Some(&[span(0, 3, red())][..])
        );
        // Authored scene descriptor was never mutated.
        assert_eq!(
            scene
                .component::<UiElement>(rich)
                .unwrap()
                .unwrap()
                .text
                .as_ref()
                .unwrap()
                .content,
            "<color=#ff0000>Red</color> plain"
        );
        let legacy_element = by_owner(legacy);
        assert_eq!(
            legacy_element.descriptor.text.as_ref().unwrap().content,
            "<color=#ff0000>Red</color> plain"
        );
        assert!(legacy_element.rich_text.is_none());
        let textless_element = by_owner(textless);
        assert!(textless_element.descriptor.text.is_none());
        assert!(textless_element.rich_text.is_none());
    }

    #[test]
    fn component_present_without_color_tags_yields_some_empty_spans() {
        let (scene, owner) = rich_scene("plain text");
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 2).unwrap();
        let element = &snapshot.elements[0];
        assert_eq!(element.owner, owner);
        assert_eq!(
            element.descriptor.text.as_ref().unwrap().content,
            "plain text"
        );
        assert_eq!(element.rich_text.as_deref(), Some(&[][..]));
        assert_eq!(element.main_text_glyph_color(0), None);
        let (scene, _) = rich_scene("");
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 2).unwrap();
        assert_eq!(snapshot.elements[0].rich_text.as_deref(), Some(&[][..]));
    }

    #[test]
    fn validation_checks_active_and_inactive_owners_and_rejects_text_inputs() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, UiRichText {}).unwrap();
        assert!(extract_scene_ui(&scene, [100.0; 2], 2).is_err());

        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, element(None)).unwrap();
        scene.insert_component(owner, UiRichText {}).unwrap();
        scene.set_active(owner, false).unwrap();
        assert!(extract_scene_ui(&scene, [100.0; 2], 2).is_ok());

        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(owner, text_element("x", [1.0; 4]))
            .unwrap();
        scene.insert_component(owner, UiRichText {}).unwrap();
        scene
            .insert_component(
                owner,
                UiTextInput {
                    text: "x".into(),
                    max_bytes: 8,
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(extract_scene_ui(&scene, [100.0; 2], 2).is_err());
    }

    #[test]
    fn serde_is_strict_and_span_validation_rejects_broken_ranges() {
        assert_eq!(
            serde_json::to_value(UiRichText {}).unwrap(),
            serde_json::json!({})
        );
        assert!(serde_json::from_str::<UiRichText>(r#"{"enabled":true}"#).is_err());
        assert_eq!(
            serde_json::from_value::<UiRichTextSpan>(serde_json::json!({
                "start": 1, "end": 2, "color": [1.0, 0.0, 0.0, 1.0]
            }))
            .unwrap(),
            span(1, 2, red())
        );
        assert!(!rich_text_spans_valid(&[span(0, 1, red())], "é"));
        assert!(rich_text_spans_valid(&[span(0, 2, red())], "é"));
        assert!(!rich_text_spans_valid(&[span(1, 1, red())], "a"));
        assert!(!rich_text_spans_valid(
            &[span(0, 1, red()), span(0, 1, blue())],
            "a"
        ));
        assert!(!rich_text_spans_valid(
            &[span(0, 1, [f32::NAN, 0.0, 0.0, 1.0])],
            "a"
        ));
        assert!(!rich_text_spans_valid(&[span(0, 2, red())], "a"));
    }

    #[test]
    fn main_text_glyph_color_multiplies_tag_alpha_by_snapshot_text_alpha() {
        let (scene, _) = rich_scene("<color=#ff000080>A</color>B");
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 2).unwrap();
        let element = &snapshot.elements[0];
        let expected_alpha = (128.0 / 255.0) * 0.5;
        let color = element.main_text_glyph_color(0).unwrap();
        assert_eq!([color[0], color[1], color[2]], [1.0, 0.0, 0.0]);
        assert!((color[3] - expected_alpha).abs() < f32::EPSILON);
        assert_eq!(element.main_text_glyph_color(1), None);
    }

    #[test]
    fn main_text_glyph_color_inherits_canvas_group_alpha_once() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                text_element("<color=#ff000080>A</color>", [1.0, 1.0, 1.0, 0.5]),
            )
            .unwrap();
        scene.insert_component(owner, UiRichText {}).unwrap();
        scene
            .insert_component(
                owner,
                crate::UiCanvasGroup {
                    alpha: 0.5,
                    interactable: true,
                    blocks_raycasts: true,
                    ignore_parent_groups: false,
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 2).unwrap();
        let element = &snapshot.elements[0];
        let base = element.descriptor.text.as_ref().unwrap().color[3];
        assert!((base - 0.25).abs() < f32::EPSILON);
        let color = element.main_text_glyph_color(0).unwrap();
        assert!((color[3] - (128.0 / 255.0) * 0.25).abs() < f32::EPSILON);
        assert_eq!(element.group_alpha, 0.5);
    }

    #[test]
    fn snapshot_with_text_keeps_rich_spans_and_input_hints_drop_stale_spans() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(owner, text_element("<color=red>Go</color>", [1.0; 4]))
            .unwrap();
        scene.insert_component(owner, UiRichText {}).unwrap();
        scene
            .insert_component(
                owner,
                crate::UiInputHints {
                    gestures: "Swipe".into(),
                    touch_buttons: "Tap".into(),
                },
            )
            .unwrap();
        let mut runtime = SceneUiRuntime::new(1);
        runtime.refresh(&scene, [200.0; 2]).unwrap();
        let mut snapshot = runtime.snapshot_with_text().unwrap();
        assert_eq!(
            snapshot.elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "Go"
        );
        assert_eq!(
            snapshot.elements[0].rich_text.as_deref(),
            Some(&[span(0, 2, red())][..])
        );
        snapshot.apply_input_hints(&scene, crate::UiHintSource::Gestures);
        let hinted = &snapshot.elements[0];
        assert_eq!(hinted.descriptor.text.as_ref().unwrap().content, "Swipe");
        assert!(hinted.rich_text.is_none());
    }

    #[test]
    fn accessibility_uses_stripped_text_and_localized_mirrors_follow_the_plain_form() {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(owner, text_element("<color=red>Play</color>", [1.0; 4]))
            .unwrap();
        scene.insert_component(owner, UiRichText {}).unwrap();
        let snapshot = extract_scene_ui(&scene, [200.0; 2], 4).unwrap();
        assert_eq!(snapshot.accessibility_tree()[0].label, "Play");

        scene
            .insert_component(
                owner,
                UiAccessibility {
                    role: UiRole::Button,
                    label: "<color=red>Play</color>".into(),
                    description: "<color=red>Play</color>".into(),
                    hidden: false,
                },
            )
            .unwrap();
        let mirrored = extract_scene_ui(&scene, [200.0; 2], 4).unwrap();
        let semantics = mirrored.elements[0].accessibility.as_ref().unwrap();
        assert_eq!(semantics.label, "Play");
        assert_eq!(semantics.description, "Play");
        assert_eq!(mirrored.accessibility_tree()[0].label, "Play");
        // Custom explicit strings remain literal and untouched.
        scene
            .insert_component(
                owner,
                UiAccessibility {
                    role: UiRole::Button,
                    label: "Custom".into(),
                    description: "Custom description".into(),
                    hidden: false,
                },
            )
            .unwrap();
        let custom = extract_scene_ui(&scene, [200.0; 2], 4).unwrap();
        assert_eq!(
            custom.elements[0].accessibility.as_ref().unwrap().label,
            "Custom"
        );
    }

    #[test]
    fn localized_rich_markup_is_parsed_after_format_and_accessibility_mirror_is_stripped() {
        let mut scene = SceneGraph::new(3);
        let table_owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                table_owner,
                LocalizationTable {
                    name: None,
                    default_locale: "en".into(),
                    fallback_locale: None,
                    locales: vec!["en".into()],
                    entries: vec![LocalizationEntry {
                        key: "greet".into(),
                        translations: BTreeMap::from([(
                            "en".into(),
                            "Hi <color=#00ff00>{name}</color>!".into(),
                        )]),
                    }],
                },
            )
            .unwrap();
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(owner, text_element("fallback", [1.0; 4]))
            .unwrap();
        scene.insert_component(owner, UiRichText {}).unwrap();
        scene
            .insert_component(
                owner,
                UiLocalizedText {
                    key: "greet".into(),
                    arguments: BTreeMap::from([("name".into(), "Ada".into())]),
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                UiAccessibility {
                    role: UiRole::Button,
                    label: "fallback".into(),
                    description: "fallback".into(),
                    hidden: false,
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [400.0; 2], 8).unwrap();
        let element = snapshot.elements.iter().find(|e| e.owner == owner).unwrap();
        assert_eq!(element.descriptor.text.as_ref().unwrap().content, "Hi Ada!");
        assert_eq!(
            element.rich_text.as_deref(),
            Some(&[span(3, 6, [0.0, 1.0, 0.0, 1.0])][..])
        );
        assert_eq!(snapshot.accessibility_tree()[0].label, "Hi Ada!");
        assert_eq!(element.accessibility.as_ref().unwrap().label, "Hi Ada!");

        // A format argument that itself carries markup is parsed after
        // substitution too.
        let mut arg_scene = SceneGraph::new(2);
        let table_owner = arg_scene.spawn(None, Transform::default()).unwrap();
        arg_scene
            .insert_component(
                table_owner,
                LocalizationTable {
                    name: None,
                    default_locale: "en".into(),
                    fallback_locale: None,
                    locales: vec!["en".into()],
                    entries: vec![LocalizationEntry {
                        key: "greet".into(),
                        translations: BTreeMap::from([("en".into(), "Hi {name}!".into())]),
                    }],
                },
            )
            .unwrap();
        let owner = arg_scene.spawn(None, Transform::default()).unwrap();
        arg_scene
            .insert_component(owner, text_element("fallback", [1.0; 4]))
            .unwrap();
        arg_scene.insert_component(owner, UiRichText {}).unwrap();
        arg_scene
            .insert_component(
                owner,
                UiLocalizedText {
                    key: "greet".into(),
                    arguments: BTreeMap::from([(
                        "name".into(),
                        "<color=#0000ff>Ada</color>".into(),
                    )]),
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&arg_scene, [400.0; 2], 8).unwrap();
        let element = snapshot.elements.iter().find(|e| e.owner == owner).unwrap();
        assert_eq!(element.descriptor.text.as_ref().unwrap().content, "Hi Ada!");
        assert_eq!(
            element.rich_text.as_deref(),
            Some(&[span(3, 6, blue())][..])
        );
    }

    #[test]
    fn pseudo_localization_keeps_color_tags_and_the_parser_still_strips_them() {
        let mut scene = SceneGraph::new(2);
        let table_owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                table_owner,
                LocalizationTable {
                    name: None,
                    default_locale: "en".into(),
                    fallback_locale: None,
                    locales: vec!["en".into()],
                    entries: vec![LocalizationEntry {
                        key: "play".into(),
                        translations: BTreeMap::from([(
                            "en".into(),
                            "<color=#ff0000>Play</color>".into(),
                        )]),
                    }],
                },
            )
            .unwrap();
        scene
            .insert_component(
                table_owner,
                LocalizationLocale {
                    locale: "en".into(),
                    fallback_locales: Vec::new(),
                    pseudo: true,
                    table: None,
                },
            )
            .unwrap();
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(owner, text_element("fallback", [1.0; 4]))
            .unwrap();
        scene.insert_component(owner, UiRichText {}).unwrap();
        scene
            .insert_component(
                owner,
                UiLocalizedText {
                    key: "play".into(),
                    arguments: BTreeMap::new(),
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [400.0; 2], 8).unwrap();
        let element = snapshot.elements.iter().find(|e| e.owner == owner).unwrap();
        let text = &element.descriptor.text.as_ref().unwrap().content;
        assert!(text.starts_with('[') && text.ends_with(']'), "{text}");
        assert!(!text.contains('<') && !text.contains('>'), "{text}");
        let spans = element.rich_text.as_deref().unwrap();
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].start, 1);
        assert_eq!(spans[0].end, text.len() - 1);
        assert_eq!(spans[0].color, red());
    }

    #[test]
    fn source_text_budget_counts_markup_before_stripping() {
        let mut scene = SceneGraph::new(20);
        let source = "<color=#ff0000>x</color>".repeat(148);
        assert!(source.len() <= 4096);
        for _ in 0..19 {
            let owner = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(owner, text_element(&source, [1.0; 4]))
                .unwrap();
            scene.insert_component(owner, UiRichText {}).unwrap();
        }
        // 19 * 3552 = 67488 source bytes while the stripped text is only 2812.
        let error = extract_scene_ui(&scene, [400.0; 2], 32).unwrap_err();
        assert!(
            error.to_string().contains("scene UI text capacity"),
            "{error}"
        );
    }

    #[test]
    fn snapshot_checkpoint_roundtrips_rich_spans_and_legacy_json_stays_unchanged() {
        let (scene, owner) = rich_scene("A <color=red>B</color>");
        let snapshot = extract_scene_ui(&scene, [200.0; 2], 4).unwrap();
        let id = ObjectId("rich".into());
        let saved = snapshot.checkpoint(|_| Some(id.clone()), 100_000).unwrap();
        let json = saved.to_json(100_000).unwrap();
        assert!(json.contains("\"rich_text\""), "{json}");
        let restored = saved.prepare(&scene, |_| Some(owner), 4, 100_000).unwrap();
        assert_eq!(restored, snapshot);
        assert_eq!(
            restored.elements[0].rich_text.as_deref(),
            Some(&[span(2, 3, red())][..])
        );

        // Malformed span ranges are rejected on restore.
        let mut bad: serde_json::Value = serde_json::from_str(&json).unwrap();
        bad["layout"]["elements"][0]["rich_text"][0]["end"] = serde_json::json!(99);
        let bad = crate::SceneUiSnapshotCheckpoint::from_json(&bad.to_string(), 100_000).unwrap();
        assert!(bad.prepare(&scene, |_| Some(owner), 4, 100_000).is_err());

        // Runtime checkpoints capture and restore the same spans.
        let mut runtime = SceneUiRuntime::new(4);
        runtime.refresh(&scene, [200.0; 2]).unwrap();
        let checkpoint = runtime.checkpoint(|_| Some(id.clone()), 100_000).unwrap();
        let runtime_json = checkpoint.to_json(100_000).unwrap();
        assert!(runtime_json.contains("\"rich_text\""));
        let loaded = crate::SceneUiCheckpoint::from_json(&runtime_json, 100_000).unwrap();
        let restored_runtime = loaded.prepare(&scene, |_| Some(owner), 4, 100_000).unwrap();
        assert_eq!(restored_runtime.snapshot(), runtime.snapshot());

        // Legacy snapshots carry no rich_text key.
        let mut legacy = SceneGraph::new(1);
        let legacy_owner = legacy.spawn(None, Transform::default()).unwrap();
        legacy
            .insert_component(legacy_owner, text_element("plain", [1.0; 4]))
            .unwrap();
        let snapshot = extract_scene_ui(&legacy, [100.0; 2], 2).unwrap();
        assert!(snapshot.elements[0].rich_text.is_none());
        let saved = snapshot
            .checkpoint(|_| Some(ObjectId("legacy".into())), 100_000)
            .unwrap();
        assert!(!saved.to_json(100_000).unwrap().contains("rich_text"));
        let restored = saved
            .prepare(&legacy, |_| Some(legacy_owner), 2, 100_000)
            .unwrap();
        assert_eq!(restored, snapshot);
    }

    #[test]
    fn preparation_validates_rich_spans_and_shapes_the_stripped_text() {
        let (scene, _) = rich_scene("<color=red>AB</color>");
        let snapshot = extract_scene_ui(&scene, [200.0; 2], 4).unwrap();
        let mut broken = snapshot.clone();
        broken.elements[0].rich_text = Some(Box::from([span(0, 99, red())]));
        assert!(prepare_ui_text(&broken, |_| None).is_err());
        assert!(prepare_ui_text(&snapshot, |_| None).is_err());
    }
}
