//! Unity-style inline rich-text markup for authored UI labels.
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
//! - `<u>...</u>` underline, `<s>...</s>` strikethrough, `<b>...</b>` faux
//!   bold and `<i>...</i>` faux italic. Bold is synthetic: the main pass
//!   paints one extra glyph copy at [`UI_RICH_TEXT_BOLD_OFFSET`] logical
//!   pixels, not a heavier font face. Italic is synthetic too: the main-pass
//!   glyph quad is obliquely sheared (top edge right by
//!   [`UI_RICH_TEXT_ITALIC_SLANT`] times the glyph height, bottom edge fixed),
//!   not a slanted font face; shadow/outline passes are never sheared, bold
//!   copies are sheared as well, and underline/strikethrough quads stay
//!   horizontal.
//! - `<size=N>...</size>` absolute logical-pixel font sizes: a plain unsigned
//!   ASCII decimal (integer or fraction, no sign/exponent/unit/percent) in
//!   `1.0..=128.0`. `</size>` closes the innermost open size; a nested size
//!   wins for the bytes between its tags and the outer size resumes after it.
//!   The size is absolute and never scales with `UiTextBestFit`.
//! - `</color>` closes the innermost open colour; nested colours override the
//!   enclosing colour for the bytes between their tags.
//! - `</u>`, `</s>`, `</b>`, `</i>` and `</size>` close the innermost open tag
//!   of the same kind. Each kind keeps its own stack, so properly nested tags
//!   compose and a crossing close only removes its own kind
//!   (`<u><b>x</u>y</b>` leaves `y` bold; `<u><size=30>x</u>y</size>` leaves
//!   `y` at 30 px). Inner spans inherit outer flags; their own flags are added.
//! - Tag names and hex digits and named colours are ASCII case-insensitive.
//!   ASCII whitespace is allowed around `=` and before the closing `>`; it is
//!   not allowed between `<` (or `</`) and the tag name.
//! - `<<` produces one literal `<` (so `<<color=red>x` displays
//!   `<color=red>x` without colouring it).
//! - An unclosed `<color=...>`, `<size=...>`, `<u>`, `<s>`, `<b>` or `<i>`
//!   extends to the end of the text. Unmatched closing tags and every
//!   malformed tag are copied literally as plain text. A bare `<` that does not
//!   start a valid tag stays literal too. Style tags take no value:
//!   `<u = 1>`, `<u x>` and `<b=1>` are literal; a size value must parse as a
//!   number in range (`<size=0>`, `<size=129>`, `<size=150%>`, `<size=24px>`,
//!   `<size=1e2>` are literal).
//!
//! Parsing happens after localization formatting/placeholder substitution (and
//! pseudo-localization, which preserves recognised rich-text tags like format
//! syntax). `UiElement::text.content` in the authored scene is never mutated:
//! extraction replaces the snapshot's `UiText.content` with the stripped plain
//! text and records effective, non-overlapping, sorted `UiRichTextSpan` byte
//! ranges over that stripped text. A span carries an optional colour override,
//! the accumulated underline/strikethrough/bold/italic flags and an optional
//! absolute `font_size` for its bytes; a size-only span is valid. Spans never
//! split a UTF-8 character, and adjacent runs with the same colour, flags and
//! font size are coalesced. A component present with no tag yields
//! `Some(empty)`; absence yields `None` (legacy).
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
//! Underline and strikethrough are solid quads painted after the main glyphs
//! (so they sit above the glyph coverage, not behind it), clipped to the same
//! text clip and using the glyph's main colour. Underlines sit at
//! `baseline + max(1, 0.1 * size)` with thickness `clamp(0.08 * size, 1, 3)`;
//! strikethroughs sit at the vertical middle of the line's glyph ink band.
//! Lines are recovered from glyph geometry with
//! [`voxy_text::paragraph_line_height`] and wrapped paragraphs keep their own
//! band. Contiguous styled glyphs of the same colour coalesce into one quad per
//! line (so spaces inside an underlined run are bridged); each line emits its
//! underlines then its strikethroughs, top to bottom.
//!
//! # Mixed sizes
//!
//! A `<size>` span changes glyph geometry, so the whole label is shaped as one
//! mixed-size run by `voxy_text` (the legacy uniform path still produces
//! identical bytes when no size differs from the effective base size). Lines
//! wrap at the text clip width exactly like uniform paragraphs; every glyph
//! keeps its own font size and every line shares one baseline: the block top
//! is `baseline[1] - UiText.size` (the candidate base size), each line is
//! `max(line_max_size * 1.2, 1.0) * line_spacing` tall and its baseline
//! sits `line_max_size` below the line top (`line_max_size` is the largest
//! glyph size on the line, the base size for an empty line). `UiTextBestFit`
//! candidates scale only the base `UiText.size`; `<size>` stays absolute and
//! the best-fit block height sums the per-line heights. Overflow/ellipsis
//! clipping runs on the same sized layout and appends a base-size `…`.
//! [`voxy_text::TextRun::lines`] exposes the per-line metrics and
//! `PlacedGlyph.line` the exact line index, so [`UiElementSnapshot::rich_text_decorations`]
//! places underline/strikethrough bands from real baselines (per glyph size)
//! instead of the uniform ink-geometry heuristic. Hosts keep drawing the same
//! single atlas/run: each glyph quad already carries its own raster size and
//! position, faux bold shifts by the shared logical offset, and faux italic
//! shears each glyph about its own bottom edge.
//!
//! Bold adds one more
//! main-pass glyph copy at `+0.5` logical px; shadow/outline passes stay
//! uniform colour copies and never carry styles. An italic glyph's main-pass
//! quad has its top corners shifted right by `0.2 * glyph height` (the bottom
//! corners stay on the un-sheared glyph bottom edge); the bold copy is shifted
//! and sheared too. Underline/strikethrough decoration quads are unaffected
//! by italic: they stay axis-aligned horizontal lines from
//! [`UiElementSnapshot::rich_text_decorations`].
//!
//! The scene snapshot text budget counts the post-localization source text
//! (markup included) before stripping, so markup cannot bypass the 65536-byte
//! aggregate bound; snapshot preparation validates the smaller stripped text
//! and the span ranges again.
use super::localization::ResolvedUiText;
use super::{UiAccessibility, UiElement, UiElementSnapshot};
use crate::{GameplayError, PreparedUiText};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use voxy_scene::{NodeId, SceneGraph};

pub const UI_RICH_TEXT_SCHEMA: &str = "game.ui-rich-text.v1";

/// Horizontal/vertical offset in logical pixels of the synthetic second glyph
/// copy painted for `<b>...</b>` (main pass only). Faux bold is a coverage
/// widening trick, not a heavier font face or a changed glyph advance.
pub const UI_RICH_TEXT_BOLD_OFFSET: [f32; 2] = [0.5, 0.0];

/// Faux-italic horizontal shear slope for `<i>...</i>` (main pass only): the
/// top edge of a glyph quad moves right by `UI_RICH_TEXT_ITALIC_SLANT * glyph
/// height` logical pixels while the bottom edge stays fixed. The oblique shear
/// is applied to the main-pass glyph geometry only; shadow/outline passes stay
/// un-sheared and bold copies are sheared too. It is a synthesized slant, not a
/// slanted font face or a changed glyph advance.
pub const UI_RICH_TEXT_ITALIC_SLANT: f32 = 0.2;

/// Horizontal shift of a glyph quad's top edge for `<i>` at `height` logical
/// pixels: `UI_RICH_TEXT_ITALIC_SLANT * height`. Hosts shear every main-pass
/// italic glyph quad around its bottom edge by this amount.
#[must_use]
pub fn ui_rich_text_italic_shift(height: f32) -> f32 {
    UI_RICH_TEXT_ITALIC_SLANT * height
}

/// Underline thickness as a fraction of the label font size, clamped to
/// `1..=3` logical pixels.
pub const UI_RICH_TEXT_THICKNESS_RATIO: f32 = 0.08;
/// Minimum underline/strikethrough thickness in logical pixels.
pub const UI_RICH_TEXT_MIN_THICKNESS: f32 = 1.0;
/// Maximum underline/strikethrough thickness in logical pixels.
pub const UI_RICH_TEXT_MAX_THICKNESS: f32 = 3.0;
/// Underline distance below the line baseline as a fraction of the font size.
pub const UI_RICH_TEXT_UNDERLINE_RATIO: f32 = 0.1;
/// Minimum underline distance below the line baseline in logical pixels.
pub const UI_RICH_TEXT_MIN_UNDERLINE_OFFSET: f32 = 1.0;
/// Minimum accepted `<size=...>` logical font size in pixels.
pub const UI_RICH_TEXT_MIN_SIZE: f32 = 1.0;
/// Maximum accepted `<size=...>` logical font size in pixels (the same bound
/// as `UiText.size` and the UI font admission limit).
pub const UI_RICH_TEXT_MAX_SIZE: f32 = 128.0;

/// Thickness of an underline/strikethrough quad for a label of `size` logical
/// pixels: `clamp(0.08 * size, 1, 3)`.
#[must_use]
pub fn ui_rich_text_thickness(size: f32) -> f32 {
    (size * UI_RICH_TEXT_THICKNESS_RATIO)
        .clamp(UI_RICH_TEXT_MIN_THICKNESS, UI_RICH_TEXT_MAX_THICKNESS)
}

/// Distance from the line baseline to the top of an underline quad:
/// `max(1, 0.1 * size)` logical pixels.
#[must_use]
pub fn ui_rich_text_underline_offset(size: f32) -> f32 {
    (size * UI_RICH_TEXT_UNDERLINE_RATIO).max(UI_RICH_TEXT_MIN_UNDERLINE_OFFSET)
}

/// Marker component enabling inline `<color>`/`<u>`/`<s>`/`<b>`/`<i>` markup
/// on the same-owner `game.ui-element.v1` label. It has no fields (`{}`);
/// attach it only to elements whose `UiText.content` should be parsed.
/// Textless elements are valid no-ops; editable text-input owners are rejected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiRichText {}

/// One effective styled run over the snapshot's stripped (`UiText.content`)
/// text. `start..end` are UTF-8 byte offsets (`start < end`, on character
/// boundaries, sorted and non-overlapping). `color` is the optional tag
/// straight RGBA in `0..=1`: `Some` replaces the main-text RGB and multiplies
/// its alpha by the snapshot `UiText.color` alpha at paint time; `None` keeps
/// the base text colour (a style-only run such as `<u>text</u>`).
///
/// `underline`, `strikethrough`, `bold` and `italic` are the accumulated style
/// flags for the run (all default `false`, so older snapshots/checkpoints that
/// only spelled `start`/`end`/`color` still deserialize and stay valid). `bold`
/// is faux bold: a second main-pass glyph copy, not a font weight. `italic` is
/// faux italic: the main-pass glyph quad is sheared rightward at the top by
/// `UI_RICH_TEXT_ITALIC_SLANT * glyph height`, not a slanted font face.
///
/// `font_size` is the optional absolute logical-pixel override from
/// `<size=...>` (`1.0..=128.0`, finite). `None` means the label's effective
/// base size (`PreparedUiText::font_size`, which may be a `UiTextBestFit`
/// candidate); an absolute `<size>` does not scale with best fit. A
/// size-only span such as `<size=24>text</size>` is an effective style.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiRichTextSpan {
    pub start: usize,
    pub end: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[f32; 4]>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub underline: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub strikethrough: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub bold: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub italic: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_size: Option<f32>,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(value: &bool) -> bool {
    !*value
}

impl UiRichTextSpan {
    /// A span is non-empty, its optional colour is finite and within `0..=1`,
    /// its optional font size is finite and within `1..=128`, and it carries at
    /// least one effective style (a colour override, a font-size override or
    /// one of the underline/strikethrough/bold/italic flags).
    #[must_use]
    pub fn valid(&self) -> bool {
        self.start < self.end
            && self.color.is_none_or(|color| {
                color
                    .iter()
                    .all(|value| value.is_finite() && (0.0..=1.0).contains(value))
            })
            && self.font_size.is_none_or(|size| {
                size.is_finite() && (UI_RICH_TEXT_MIN_SIZE..=UI_RICH_TEXT_MAX_SIZE).contains(&size)
            })
            && (self.color.is_some()
                || self.underline
                || self.strikethrough
                || self.bold
                || self.italic
                || self.font_size.is_some())
    }
}

/// Resolved rich-text style flags for one glyph (`<u>`, `<s>`, `<b>`, `<i>`).
/// `Default` means plain text: no decoration, no faux-bold copy and no
/// faux-italic shear.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UiRichTextStyle {
    pub underline: bool,
    pub strikethrough: bool,
    pub bold: bool,
    pub italic: bool,
}

impl UiRichTextStyle {
    /// Faux-italic shear slope for this glyph: `UI_RICH_TEXT_ITALIC_SLANT`
    /// when `italic` is set, otherwise `0.0` (unsheared legacy geometry).
    #[must_use]
    pub fn italic_shear(self) -> f32 {
        if self.italic {
            UI_RICH_TEXT_ITALIC_SLANT
        } else {
            0.0
        }
    }
}

/// Which solid quad a [`UiRichTextDecoration`] paints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiRichTextDecorationKind {
    Underline,
    Strikethrough,
}

/// One solid decoration quad for the final main text pass, in absolute logical
/// pixels (`[x, y, width, height]`), already clipped to the label's text clip.
/// Painted after the main glyphs in the order returned by
/// [`UiElementSnapshot::rich_text_decorations`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UiRichTextDecoration {
    pub kind: UiRichTextDecorationKind,
    pub rect: [f32; 4],
    pub color: [f32; 4],
}

/// Result of parsing one `UiText.content` string.
#[derive(Clone, Debug, PartialEq)]
pub struct ParsedUiRichText {
    /// Stripped plain text for shaping, labels, accessibility and layout.
    pub text: String,
    /// Effective byte-range style spans over `text`.
    pub spans: Box<[UiRichTextSpan]>,
}

/// True when `spans` are ordered, non-overlapping, non-empty UTF-8 byte ranges
/// of `text`, each with a valid optional colour, a valid optional `font_size`
/// (finite in `1..=128`) and at least one effective style (colour override,
/// font-size override or underline/strikethrough/bold/italic flag).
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
    OpenColor([f32; 4]),
    CloseColor,
    OpenSize(f32),
    CloseSize,
    OpenStyle(StyleKind),
    CloseStyle(StyleKind),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StyleKind {
    Underline,
    Strikethrough,
    Bold,
    Italic,
}

impl StyleKind {
    fn from_name(name: &str) -> Option<Self> {
        if name.eq_ignore_ascii_case("u") {
            Some(Self::Underline)
        } else if name.eq_ignore_ascii_case("s") {
            Some(Self::Strikethrough)
        } else if name.eq_ignore_ascii_case("b") {
            Some(Self::Bold)
        } else if name.eq_ignore_ascii_case("i") {
            Some(Self::Italic)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Frame {
    Color([f32; 4]),
    Size(f32),
    Style(StyleKind),
}

impl Frame {
    fn same_kind(self, other: Self) -> bool {
        match (self, other) {
            (Self::Color(_), Self::Color(_)) => true,
            (Self::Size(_), Self::Size(_)) => true,
            (Self::Style(left), Self::Style(right)) => left == right,
            _ => false,
        }
    }
}

/// Effective run state derived from all open frames: the innermost open colour,
/// the innermost open size (inner wins for its own bytes) and the union of the
/// style flags (inner inherits outer and adds its own).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct RunStyle {
    color: Option<[f32; 4]>,
    font_size: Option<f32>,
    underline: bool,
    strikethrough: bool,
    bold: bool,
    italic: bool,
}

fn run_style(stack: &[Frame]) -> RunStyle {
    let mut style = RunStyle::default();
    for frame in stack {
        match frame {
            Frame::Color(color) => style.color = Some(*color),
            Frame::Size(size) => style.font_size = Some(*size),
            Frame::Style(StyleKind::Underline) => style.underline = true,
            Frame::Style(StyleKind::Strikethrough) => style.strikethrough = true,
            Frame::Style(StyleKind::Bold) => style.bold = true,
            Frame::Style(StyleKind::Italic) => style.italic = true,
        }
    }
    style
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

/// Parses the `<size=...>` value: a plain unsigned decimal number (digits with
/// an optional fractional part, ASCII only; no sign, exponent, unit or
/// percent sign) in `UI_RICH_TEXT_MIN_SIZE..=UI_RICH_TEXT_MAX_SIZE`. `.5` and
/// `5.` parse as decimals; `0`, `129`, `NaN`, `inf`, `1e2`, `50%` and `24px`
/// are rejected so the whole tag stays literal text.
fn size_value(value: &str) -> Option<f32> {
    if value.is_empty() || value.len() > 16 {
        return None;
    }
    let mut digits = 0_usize;
    let mut dot = false;
    for byte in value.bytes() {
        if byte.is_ascii_digit() {
            digits += 1;
        } else if byte == b'.' && !dot {
            dot = true;
        } else {
            return None;
        }
    }
    if digits == 0 {
        return None;
    }
    let size = value.parse::<f32>().ok()?;
    (size.is_finite() && (UI_RICH_TEXT_MIN_SIZE..=UI_RICH_TEXT_MAX_SIZE).contains(&size))
        .then_some(size)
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
    if cursor == name_start {
        return None;
    }
    let name = source.get(name_start..cursor)?;
    while bytes.get(cursor).is_some_and(u8::is_ascii_whitespace) {
        cursor += 1;
    }
    if name.eq_ignore_ascii_case("color") {
        if closing {
            if bytes.get(cursor) != Some(&b'>') {
                return None;
            }
            return Some((Tag::CloseColor, cursor + 1 - start));
        }
        if bytes.get(cursor) != Some(&b'=') {
            return None;
        }
        cursor += 1;
        while bytes.get(cursor).is_some_and(u8::is_ascii_whitespace) {
            cursor += 1;
        }
        let value_start = cursor;
        while cursor < bytes.len() && !bytes[cursor].is_ascii_whitespace() && bytes[cursor] != b'>'
        {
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
        return Some((Tag::OpenColor(color), cursor + 1 - start));
    }
    if name.eq_ignore_ascii_case("size") {
        if closing {
            if bytes.get(cursor) != Some(&b'>') {
                return None;
            }
            return Some((Tag::CloseSize, cursor + 1 - start));
        }
        if bytes.get(cursor) != Some(&b'=') {
            return None;
        }
        cursor += 1;
        while bytes.get(cursor).is_some_and(u8::is_ascii_whitespace) {
            cursor += 1;
        }
        let value_start = cursor;
        while cursor < bytes.len() && !bytes[cursor].is_ascii_whitespace() && bytes[cursor] != b'>'
        {
            cursor += 1;
        }
        if cursor == value_start {
            return None;
        }
        let size = size_value(source.get(value_start..cursor)?)?;
        while bytes.get(cursor).is_some_and(u8::is_ascii_whitespace) {
            cursor += 1;
        }
        if bytes.get(cursor) != Some(&b'>') {
            return None;
        }
        return Some((Tag::OpenSize(size), cursor + 1 - start));
    }
    let style = StyleKind::from_name(name)?;
    if bytes.get(cursor) != Some(&b'>') {
        return None;
    }
    let tag = if closing {
        Tag::CloseStyle(style)
    } else {
        Tag::OpenStyle(style)
    };
    Some((tag, cursor + 1 - start))
}

/// Byte length of a well-formed `<color=...>`, `</color>`, `<size=...>`,
/// `</size>`, `<u>`, `<s>`, `<b>` or `<i>` (opening or closing) tag starting
/// at `index`, or `None`. Used by pseudo-localization to keep markup intact
/// while mapping the text between tags.
#[must_use]
pub fn rich_text_tag_len(source: &str, index: usize) -> Option<usize> {
    scan_tag(source, index).map(|(_, length)| length)
}

fn flush_span(spans: &mut Vec<UiRichTextSpan>, stack: &[Frame], start: usize, end: usize) {
    if start >= end {
        return;
    }
    let style = run_style(stack);
    if style.color.is_none()
        && style.font_size.is_none()
        && !style.underline
        && !style.strikethrough
        && !style.bold
        && !style.italic
    {
        return;
    }
    if let Some(last) = spans.last_mut()
        && last.end == start
        && last.color == style.color
        && last.font_size == style.font_size
        && last.underline == style.underline
        && last.strikethrough == style.strikethrough
        && last.bold == style.bold
        && last.italic == style.italic
    {
        last.end = end;
        return;
    }
    spans.push(UiRichTextSpan {
        start,
        end,
        color: style.color,
        font_size: style.font_size,
        underline: style.underline,
        strikethrough: style.strikethrough,
        bold: style.bold,
        italic: style.italic,
    });
}

/// Closes the innermost open frame of `target`'s kind, flushing the run that
/// ends at `end` before it is removed. Returns `false` (and leaves the stack
/// untouched) when no such tag is open, so the caller copies it literally.
fn close_frame(
    spans: &mut Vec<UiRichTextSpan>,
    stack: &mut Vec<Frame>,
    run_start: &mut usize,
    end: usize,
    target: Frame,
) -> bool {
    let Some(index) = stack.iter().rposition(|frame| frame.same_kind(target)) else {
        return false;
    };
    flush_span(spans, stack, *run_start, end);
    stack.remove(index);
    *run_start = end;
    true
}

/// Parses one `UiText.content` string into stripped plain text and effective
/// style spans. Malformed markup never fails: it stays literal text.
#[must_use]
pub fn parse_ui_rich_text(source: &str) -> ParsedUiRichText {
    let mut text = String::with_capacity(source.len());
    let mut spans: Vec<UiRichTextSpan> = Vec::new();
    let mut stack: Vec<Frame> = Vec::new();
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
                    Tag::OpenColor(color) => {
                        flush_span(&mut spans, &stack, run_start, text.len());
                        stack.push(Frame::Color(color));
                        run_start = text.len();
                    }
                    Tag::CloseColor => {
                        if !close_frame(
                            &mut spans,
                            &mut stack,
                            &mut run_start,
                            text.len(),
                            Frame::Color([0.0; 4]),
                        ) {
                            text.push_str(&source[cursor..cursor + length]);
                        }
                    }
                    Tag::OpenSize(size) => {
                        flush_span(&mut spans, &stack, run_start, text.len());
                        stack.push(Frame::Size(size));
                        run_start = text.len();
                    }
                    Tag::CloseSize => {
                        if !close_frame(
                            &mut spans,
                            &mut stack,
                            &mut run_start,
                            text.len(),
                            Frame::Size(0.0),
                        ) {
                            text.push_str(&source[cursor..cursor + length]);
                        }
                    }
                    Tag::OpenStyle(style) => {
                        flush_span(&mut spans, &stack, run_start, text.len());
                        stack.push(Frame::Style(style));
                        run_start = text.len();
                    }
                    Tag::CloseStyle(style) => {
                        if !close_frame(
                            &mut spans,
                            &mut stack,
                            &mut run_start,
                            text.len(),
                            Frame::Style(style),
                        ) {
                            text.push_str(&source[cursor..cursor + length]);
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
    /// The span covering a glyph whose source cluster begins at `cluster`.
    fn rich_text_span(&self, cluster: usize) -> Option<&UiRichTextSpan> {
        self.rich_text
            .as_deref()?
            .iter()
            .find(|span| span.start <= cluster && cluster < span.end)
    }

    /// Resolved main-text colour for a glyph whose source cluster begins at
    /// `cluster` (a UTF-8 byte offset in `descriptor.text.content`).
    ///
    /// Returns `None` when no `UiRichTextSpan` with a colour override covers
    /// the byte — including every legacy element without
    /// `game.ui-rich-text.v1` and style-only spans such as `<u>text</u>` — so
    /// callers keep the main pass colour unchanged. Span RGB replaces the main
    /// `UiText.color` RGB and alpha is `tag_alpha * UiText.color.alpha`
    /// (snapshot text alpha already includes the effective CanvasGroup alpha).
    /// Only the final main pass of [`Self::text_effect_passes`] uses this;
    /// decoration passes keep their own pass colours.
    #[must_use]
    pub fn main_text_glyph_color(&self, cluster: usize) -> Option<[f32; 4]> {
        let span = self.rich_text_span(cluster)?;
        let color = span.color?;
        let base = self.descriptor.text.as_ref()?.color;
        Some([color[0], color[1], color[2], color[3] * base[3]])
    }

    /// Resolved `<u>`/`<s>`/`<b>`/`<i>` style flags for a glyph whose source
    /// cluster begins at `cluster`. Plain text (including every legacy element
    /// without `game.ui-rich-text.v1`, and text outside a styled span) yields
    /// [`UiRichTextStyle::default`].
    #[must_use]
    pub fn main_text_glyph_style(&self, cluster: usize) -> UiRichTextStyle {
        self.rich_text_span(cluster)
            .map_or_else(UiRichTextStyle::default, |span| UiRichTextStyle {
                underline: span.underline,
                strikethrough: span.strikethrough,
                bold: span.bold,
                italic: span.italic,
            })
    }

    /// Resolved absolute `<size=...>` logical font size for a glyph whose
    /// source cluster begins at `cluster`, or `None` when the glyph uses the
    /// label's effective base size (`PreparedUiText::font_size`, which carries
    /// the chosen `UiTextBestFit` candidate when present). `<size>` values are
    /// absolute and never scale with best fit.
    ///
    /// Hosts combine this with `label.font_size` for per-glyph decoration
    /// offsets/thickness and for any per-glyph size metric: the glyph's own
    /// rasterized quad already carries its mixed-size geometry and baseline.
    #[must_use]
    pub fn main_text_glyph_size(&self, cluster: usize) -> Option<f32> {
        self.rich_text_span(cluster)?.font_size
    }

    /// Underline and strikethrough quads for the final main text pass of
    /// `label`, in absolute logical pixels (`[x, y, width, height]`) and
    /// already clipped to `label.clip`.
    ///
    /// The glyph-to-style mapping uses the shaped `PlacedGlyph.cluster` byte
    /// offset, exactly like [`Self::main_text_glyph_color`]. Lines are
    /// recovered from actual glyph geometry (`PlacedGlyph.origin` plus the
    /// rasterized region size and [`UiElementSnapshot::text_line_height_at`])
    /// so wrapped paragraphs get their own baseline and ink band, including
    /// `game.ui-text-spacing.v1` line spacing and the `UiTextBestFit` chosen
    /// size carried by [`PreparedUiText::font_size`]. Underline quads
    /// start at `baseline + ui_rich_text_underline_offset(size)`; strikethrough
    /// quads are centred on the line's ink band (`min origin_y` ..
    /// `max origin_y + height`). Both use the glyph's resolved main colour and
    /// `ui_rich_text_thickness(size)`.
    ///
    /// Mixed-size runs (`TextRun::lines` non-empty) use the exact per-glyph
    /// line index and per-line baseline instead: the underline y/thickness
    /// follow each glyph's own `<size>` override (or `PreparedUiText::font_size`),
    /// strikethrough stays on the line ink band with per-glyph thickness, and
    /// a segment splits whenever colour, y or thickness changes. Uniform runs
    /// keep the geometry heuristic below bit-for-bit.
    ///
    /// Consecutive glyphs of the same line with the same decoration and colour
    /// coalesce into one quad even across an omitted space (a space inside an
    /// underlined run is bridged); an unstyled or differently coloured glyph
    /// ends the segment. Per line, underlines are returned before
    /// strikethroughs and lines are ordered top to bottom. Callers paint these
    /// quads after the main glyphs (and after any bold copy), before the next
    /// element. Legacy and style-free labels return an empty list. Faux italic
    /// does not change these quads: underline and strikethrough stay
    /// axis-aligned horizontal lines from the un-sheared glyph advance boxes.
    #[must_use]
    pub fn rich_text_decorations(&self, label: &PreparedUiText) -> Vec<UiRichTextDecoration> {
        let Some(text) = self.descriptor.text.as_ref() else {
            return Vec::new();
        };
        let Some(spans) = self.rich_text.as_deref() else {
            return Vec::new();
        };
        if !spans
            .iter()
            .any(|span| span.underline || span.strikethrough)
        {
            return Vec::new();
        }
        let size = label.font_size;
        let clip = label.clip;
        if !size.is_finite()
            || size <= 0.0
            || !clip.iter().all(|value| value.is_finite())
            || clip[2] <= 0.0
            || clip[3] <= 0.0
        {
            return Vec::new();
        }
        // Mixed-size runs carry exact per-line baselines and glyph line
        // indexes; the uniform geometry heuristic below cannot recover them
        // (different sizes have different baselines inside one block).
        if !label.run.lines().is_empty() {
            return self.rich_text_decorations_sized(label, clip);
        }
        let line_height = self.text_line_height_at(size);
        let thickness = ui_rich_text_thickness(size);
        let underline_offset = ui_rich_text_underline_offset(size);
        let mut lines: BTreeMap<i32, RichTextLineBand> = BTreeMap::new();
        for glyph in label.run.glyphs() {
            let [width, height] = glyph.region.size;
            if width == 0 || height == 0 {
                continue;
            }
            let width = width as f32;
            let height = height as f32;
            let x0 = label.origin[0] + glyph.origin[0];
            let top = label.origin[1] + glyph.origin[1];
            let bottom = top + height;
            // `PlacedGlyph.origin` is the ink bitmap's top-left relative to the
            // block origin; paragraph baselines start at `size` and repeat every
            // effective `text_line_height_at(size)`. A glyph's bottom is its baseline for
            // non-descenders (and only a descent below it for descenders), so
            // rounding recovers the wrapped line index.
            let line = ((bottom - label.origin[1] - size) / line_height)
                .round()
                .max(0.0);
            if !line.is_finite() {
                continue;
            }
            let style = self.main_text_glyph_style(glyph.cluster as usize);
            let color = self
                .main_text_glyph_color(glyph.cluster as usize)
                .unwrap_or(text.color);
            let band = lines.entry(line as i32).or_insert(RichTextLineBand {
                top,
                bottom,
                glyphs: Vec::new(),
            });
            band.top = band.top.min(top);
            band.bottom = band.bottom.max(bottom);
            band.glyphs.push(RichTextGlyphBox {
                x0,
                x1: x0 + width,
                underline: style.underline,
                strikethrough: style.strikethrough,
                color,
                font_size: size,
            });
        }
        let mut decorations = Vec::new();
        for (line, band) in &lines {
            let baseline = label.origin[1] + size + *line as f32 * line_height;
            push_decoration_segments(
                &mut decorations,
                &band.glyphs,
                UiRichTextDecorationKind::Underline,
                baseline + underline_offset,
                thickness,
                clip,
            );
            let strike_top = (band.top + band.bottom) * 0.5 - thickness * 0.5;
            push_decoration_segments(
                &mut decorations,
                &band.glyphs,
                UiRichTextDecorationKind::Strikethrough,
                strike_top,
                thickness,
                clip,
            );
        }
        decorations
    }

    /// Mixed-size counterpart of [`Self::rich_text_decorations`]: lines and
    /// baselines come from the shaped run's own [`voxy_text::TextLineMetric`]
    /// list (`PlacedGlyph.line`), not from ink-geometry rounding.
    ///
    /// Each glyph's decoration size is its `<size>` override or
    /// `PreparedUiText::font_size`; underline y/thickness use that glyph's
    /// `ui_rich_text_underline_offset` / `ui_rich_text_thickness`, while
    /// strikethrough stays centred on the line's ink band with per-glyph
    /// thickness. A segment splits whenever colour, y or thickness changes.
    fn rich_text_decorations_sized(
        &self,
        label: &PreparedUiText,
        clip: [f32; 4],
    ) -> Vec<UiRichTextDecoration> {
        let Some(text) = self.descriptor.text.as_ref() else {
            return Vec::new();
        };
        let lines = label.run.lines();
        let mut bands: BTreeMap<u32, RichTextLineBand> = BTreeMap::new();
        for glyph in label.run.glyphs() {
            let [width, height] = glyph.region.size;
            if width == 0 || height == 0 {
                continue;
            }
            let Some(metric) = lines.get(glyph.line as usize) else {
                continue;
            };
            let size = self
                .main_text_glyph_size(glyph.cluster as usize)
                .unwrap_or(label.font_size);
            if !size.is_finite() || size <= 0.0 || !metric.baseline.is_finite() {
                continue;
            }
            let width = width as f32;
            let height = height as f32;
            let x0 = label.origin[0] + glyph.origin[0];
            let top = label.origin[1] + glyph.origin[1];
            let bottom = top + height;
            let style = self.main_text_glyph_style(glyph.cluster as usize);
            let color = self
                .main_text_glyph_color(glyph.cluster as usize)
                .unwrap_or(text.color);
            let band = bands.entry(glyph.line).or_insert(RichTextLineBand {
                top,
                bottom,
                glyphs: Vec::new(),
            });
            band.top = band.top.min(top);
            band.bottom = band.bottom.max(bottom);
            band.glyphs.push(RichTextGlyphBox {
                x0,
                x1: x0 + width,
                underline: style.underline,
                strikethrough: style.strikethrough,
                color,
                font_size: size,
            });
        }
        let mut decorations = Vec::new();
        for (line, band) in &bands {
            let baseline = label.origin[1] + lines[*line as usize].baseline;
            let band_mid = (band.top + band.bottom) * 0.5;
            push_sized_decoration_segments(
                &mut decorations,
                &band.glyphs,
                UiRichTextDecorationKind::Underline,
                baseline,
                band_mid,
                clip,
            );
            push_sized_decoration_segments(
                &mut decorations,
                &band.glyphs,
                UiRichTextDecorationKind::Strikethrough,
                baseline,
                band_mid,
                clip,
            );
        }
        decorations
    }
}

#[derive(Clone, Copy)]
struct RichTextGlyphBox {
    x0: f32,
    x1: f32,
    underline: bool,
    strikethrough: bool,
    color: [f32; 4],
    font_size: f32,
}

struct RichTextLineBand {
    top: f32,
    bottom: f32,
    glyphs: Vec<RichTextGlyphBox>,
}

fn glyph_has_decoration(glyph: &RichTextGlyphBox, kind: UiRichTextDecorationKind) -> bool {
    match kind {
        UiRichTextDecorationKind::Underline => glyph.underline,
        UiRichTextDecorationKind::Strikethrough => glyph.strikethrough,
    }
}

fn push_decoration_segments(
    out: &mut Vec<UiRichTextDecoration>,
    glyphs: &[RichTextGlyphBox],
    kind: UiRichTextDecorationKind,
    y: f32,
    thickness: f32,
    clip: [f32; 4],
) {
    let mut segment: Option<(f32, f32, [f32; 4])> = None;
    for glyph in glyphs {
        if glyph_has_decoration(glyph, kind) {
            if let Some((x0, x1, color)) = segment.as_mut()
                && *color == glyph.color
            {
                *x0 = x0.min(glyph.x0);
                *x1 = x1.max(glyph.x1);
                continue;
            }
            push_decoration_segment(out, &mut segment, kind, y, thickness, clip);
            segment = Some((glyph.x0, glyph.x1, glyph.color));
        } else {
            push_decoration_segment(out, &mut segment, kind, y, thickness, clip);
        }
    }
    push_decoration_segment(out, &mut segment, kind, y, thickness, clip);
}

fn push_decoration_segment(
    out: &mut Vec<UiRichTextDecoration>,
    segment: &mut Option<(f32, f32, [f32; 4])>,
    kind: UiRichTextDecorationKind,
    y: f32,
    thickness: f32,
    clip: [f32; 4],
) {
    if let Some((x0, x1, color)) = segment.take() {
        push_clipped_decoration(out, kind, [x0, y, x1 - x0, thickness], color, clip);
    }
}

/// Mixed-size decoration segments: each glyph carries its own font size, so
/// underline y/thickness (and strikethrough thickness) can change mid-run. A
/// segment only coalesces glyphs with equal colour, y and thickness.
fn push_sized_decoration_segments(
    out: &mut Vec<UiRichTextDecoration>,
    glyphs: &[RichTextGlyphBox],
    kind: UiRichTextDecorationKind,
    baseline: f32,
    band_mid: f32,
    clip: [f32; 4],
) {
    let mut segment: Option<(f32, f32, [f32; 4], f32, f32)> = None;
    for glyph in glyphs {
        if glyph_has_decoration(glyph, kind) {
            let thickness = ui_rich_text_thickness(glyph.font_size);
            let y = match kind {
                UiRichTextDecorationKind::Underline => {
                    baseline + ui_rich_text_underline_offset(glyph.font_size)
                }
                UiRichTextDecorationKind::Strikethrough => band_mid - thickness * 0.5,
            };
            if let Some((x0, x1, color, old_y, old_thickness)) = segment.as_mut()
                && *color == glyph.color
                && *old_y == y
                && *old_thickness == thickness
            {
                *x0 = x0.min(glyph.x0);
                *x1 = x1.max(glyph.x1);
                continue;
            }
            flush_sized_segment(out, &mut segment, kind, clip);
            segment = Some((glyph.x0, glyph.x1, glyph.color, y, thickness));
        } else {
            flush_sized_segment(out, &mut segment, kind, clip);
        }
    }
    flush_sized_segment(out, &mut segment, kind, clip);
}

fn flush_sized_segment(
    out: &mut Vec<UiRichTextDecoration>,
    segment: &mut Option<(f32, f32, [f32; 4], f32, f32)>,
    kind: UiRichTextDecorationKind,
    clip: [f32; 4],
) {
    if let Some((x0, x1, color, y, thickness)) = segment.take() {
        push_clipped_decoration(out, kind, [x0, y, x1 - x0, thickness], color, clip);
    }
}

fn push_clipped_decoration(
    out: &mut Vec<UiRichTextDecoration>,
    kind: UiRichTextDecorationKind,
    rect: [f32; 4],
    color: [f32; 4],
    clip: [f32; 4],
) {
    if rect.iter().any(|value| !value.is_finite()) || rect[2] <= 0.0 || rect[3] <= 0.0 {
        return;
    }
    let x0 = rect[0].max(clip[0]);
    let y0 = rect[1].max(clip[1]);
    let x1 = (rect[0] + rect[2]).min(clip[0] + clip[2]);
    let y1 = (rect[1] + rect[3]).min(clip[1] + clip[3]);
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    out.push(UiRichTextDecoration {
        kind,
        rect: [x0, y0, x1 - x0, y1 - y0],
        color,
    });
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
        LocalizationEntry, LocalizationLocale, LocalizationTable, SceneUiRuntime, UiAccessibility,
        UiLocalizedText, UiRole, UiText, UiTextBestFit, UiTextInput, UiTextSpacing,
        extract_scene_ui, prepare_ui_text,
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
        styled(start, end, Some(color), false, false, false)
    }

    fn styled(
        start: usize,
        end: usize,
        color: Option<[f32; 4]>,
        underline: bool,
        strikethrough: bool,
        bold: bool,
    ) -> UiRichTextSpan {
        styled_italic(start, end, color, underline, strikethrough, bold, false)
    }

    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "test helper mirrors every UiRichTextSpan flag"
    )]
    fn styled_italic(
        start: usize,
        end: usize,
        color: Option<[f32; 4]>,
        underline: bool,
        strikethrough: bool,
        bold: bool,
        italic: bool,
    ) -> UiRichTextSpan {
        UiRichTextSpan {
            start,
            end,
            color,
            underline,
            strikethrough,
            bold,
            italic,
            font_size: None,
        }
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
        let styled_text = parse_ui_rich_text("<u>Привет</u> <b>猫</b>");
        assert_eq!(styled_text.text, "Привет 猫");
        assert_eq!(
            styled_text.spans.as_ref(),
            &[
                styled(0, 12, None, true, false, false),
                styled(13, 16, None, false, false, true),
            ]
        );
        assert!(rich_text_spans_valid(&styled_text.spans, &styled_text.text));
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
        assert_eq!(element.main_text_glyph_style(0), UiRichTextStyle::default());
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
            .insert_component(
                owner,
                text_element("<color=red><i>Play</i></color>", [1.0; 4]),
            )
            .unwrap();
        scene.insert_component(owner, UiRichText {}).unwrap();
        let snapshot = extract_scene_ui(&scene, [200.0; 2], 4).unwrap();
        assert_eq!(snapshot.accessibility_tree()[0].label, "Play");

        scene
            .insert_component(
                owner,
                UiAccessibility {
                    role: UiRole::Button,
                    label: "<color=red><i>Play</i></color>".into(),
                    description: "<color=red><i>Play</i></color>".into(),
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
        assert_eq!(spans[0].color, Some(red()));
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

    #[test]
    fn underline_strikethrough_and_bold_tags_parse_strip_and_coalesce() {
        let parsed = parse_ui_rich_text("<u>a</u>b<s>c</s><b>d</b>");
        assert_eq!(parsed.text, "abcd");
        assert_eq!(
            parsed.spans.as_ref(),
            &[
                styled(0, 1, None, true, false, false),
                styled(2, 3, None, false, true, false),
                styled(3, 4, None, false, false, true),
            ]
        );
        // ASCII case-insensitive names and whitespace before `>` work for both
        // opening and closing style tags.
        let combined = parse_ui_rich_text("<U><S><B>x</b ></s ></u >y");
        assert_eq!(combined.text, "xy");
        assert_eq!(
            combined.spans.as_ref(),
            &[styled(0, 1, None, true, true, true)]
        );
        // Inner flags inherit outer ones; closing restores the enclosing set.
        let nested = parse_ui_rich_text("<u>a<s>b</s>c</u>d");
        assert_eq!(nested.text, "abcd");
        assert_eq!(
            nested.spans.as_ref(),
            &[
                styled(0, 1, None, true, false, false),
                styled(1, 2, None, true, true, false),
                styled(2, 3, None, true, false, false),
            ]
        );
        // Repeated same-kind tags keep the outer flag after the inner closes
        // and adjacent equal runs coalesce (including across tag boundaries).
        let repeated = parse_ui_rich_text("<u>a<u>b</u>c</u>");
        assert_eq!(repeated.text, "abc");
        assert_eq!(
            repeated.spans.as_ref(),
            &[styled(0, 3, None, true, false, false)]
        );
        let coalesced = parse_ui_rich_text("<u>a</u><u>b</u>");
        assert_eq!(coalesced.text, "ab");
        assert_eq!(
            coalesced.spans.as_ref(),
            &[styled(0, 2, None, true, false, false)]
        );
        // ASCII whitespace before `>` is accepted on opening tags too.
        let spaced = parse_ui_rich_text("<u >a</u > <b >c</b >");
        assert_eq!(spaced.text, "a c");
        assert_eq!(
            spaced.spans.as_ref(),
            &[
                styled(0, 1, None, true, false, false),
                styled(2, 3, None, false, false, true),
            ]
        );
    }

    #[test]
    fn italic_tags_parse_inherit_compose_and_coalesce_with_existing_styles() {
        let simple = parse_ui_rich_text("a<i>b</i>c");
        assert_eq!(simple.text, "abc");
        assert_eq!(
            simple.spans.as_ref(),
            &[styled_italic(1, 2, None, false, false, false, true)]
        );
        // ASCII case-insensitive names and whitespace before `>` work for
        // opening and closing italic tags, like the other style tags.
        let spaced = parse_ui_rich_text("<I >a</I > <i>b</i>");
        assert_eq!(spaced.text, "a b");
        assert_eq!(
            spaced.spans.as_ref(),
            &[
                styled_italic(0, 1, None, false, false, false, true),
                styled_italic(2, 3, None, false, false, false, true),
            ]
        );
        // Inner flags inherit outer ones: italic composes with colour, bold,
        // underline and strikethrough; closing restores the enclosing set.
        let nested = parse_ui_rich_text("<color=red><b><i>a</i>b</b></color>");
        assert_eq!(nested.text, "ab");
        assert_eq!(
            nested.spans.as_ref(),
            &[
                styled_italic(0, 1, Some(red()), false, false, true, true),
                styled(1, 2, Some(red()), false, false, true),
            ]
        );
        let all_flags = parse_ui_rich_text("<i><u><s><b>x</b></s></u></i>");
        assert_eq!(all_flags.text, "x");
        assert_eq!(
            all_flags.spans.as_ref(),
            &[styled_italic(0, 1, None, true, true, true, true)]
        );
        // A crossing close removes the innermost open tag of its own kind and
        // leaves every other kind open (`y` stays bold/italic respectively).
        let crossing = parse_ui_rich_text("<i><b>x</i>y</b>");
        assert_eq!(crossing.text, "xy");
        assert_eq!(
            crossing.spans.as_ref(),
            &[
                styled_italic(0, 1, None, false, false, true, true),
                styled(1, 2, None, false, false, true),
            ]
        );
        let reverse_crossing = parse_ui_rich_text("<b><i>x</b>y</i>");
        assert_eq!(reverse_crossing.text, "xy");
        assert_eq!(
            reverse_crossing.spans.as_ref(),
            &[
                styled_italic(0, 1, None, false, false, true, true),
                styled_italic(1, 2, None, false, false, false, true),
            ]
        );
        // Repeated same-kind tags keep the outer flag after the inner closes,
        // and adjacent equal runs coalesce across tag boundaries.
        let repeated = parse_ui_rich_text("<i>a<i>b</i>c</i>");
        assert_eq!(repeated.text, "abc");
        assert_eq!(
            repeated.spans.as_ref(),
            &[styled_italic(0, 3, None, false, false, false, true)]
        );
        let coalesced = parse_ui_rich_text("<i>a</i><i>b</i>");
        assert_eq!(coalesced.text, "ab");
        assert_eq!(
            coalesced.spans.as_ref(),
            &[styled_italic(0, 2, None, false, false, false, true)]
        );
        // Italic is its own kind: closing `</i>` does not close `</b>` and a
        // bare unmatched `</i>` stays literal.
        let unmatched = parse_ui_rich_text("a</i>b<i>c</i></i>d");
        assert_eq!(unmatched.text, "a</i>bc</i>d");
        assert_eq!(
            unmatched.spans.as_ref(),
            &[styled_italic(6, 7, None, false, false, false, true)]
        );
    }

    #[test]
    fn unclosed_and_malformed_italic_tags_follow_the_style_literal_rules() {
        for source in [
            "<i=1>x</i>",
            "<i x>y</i>",
            "<i = 1>z</i>",
            "< i>z",
            "<ii>x</ii>",
            "<i",
            "<i/>x",
            "</i x>y",
            "<i=>z</i>",
            "</i>plain",
        ] {
            let parsed = parse_ui_rich_text(source);
            assert_eq!(parsed.text, source, "malformed source must stay literal");
            assert!(parsed.spans.is_empty(), "{source:?}");
        }
        // A malformed close stays literal inside an otherwise valid open and
        // the unclosed `<i>` keeps extending over it.
        let malformed_close = parse_ui_rich_text("<i>a</ i>");
        assert_eq!(malformed_close.text, "a</ i>");
        assert_eq!(
            malformed_close.spans.as_ref(),
            &[styled_italic(0, 6, None, false, false, false, true)]
        );
        // A redundant second close is unmatched and literal.
        let spaced = parse_ui_rich_text("<i>a</i ></i>b");
        assert_eq!(spaced.text, "a</i>b");
        assert_eq!(
            spaced.spans.as_ref(),
            &[styled_italic(0, 1, None, false, false, false, true)]
        );
        // Unclosed italic spans extend to the end, inheriting through later
        // colours and other opens.
        let unclosed = parse_ui_rich_text("<i>a<color=red>b");
        assert_eq!(unclosed.text, "ab");
        assert_eq!(
            unclosed.spans.as_ref(),
            &[
                styled_italic(0, 1, None, false, false, false, true),
                styled_italic(1, 2, Some(red()), false, false, false, true),
            ]
        );
        let multiple = parse_ui_rich_text("<i>a<b>b");
        assert_eq!(multiple.text, "ab");
        assert_eq!(
            multiple.spans.as_ref(),
            &[
                styled_italic(0, 1, None, false, false, false, true),
                styled_italic(1, 2, None, false, false, true, true),
            ]
        );
        let escaped = parse_ui_rich_text("<<i>x</i>");
        assert_eq!(escaped.text, "<i>x</i>");
        assert!(escaped.spans.is_empty());
        let escaped_open = parse_ui_rich_text("<<<i>x</i>");
        assert_eq!(escaped_open.text, "<x");
        assert_eq!(
            escaped_open.spans.as_ref(),
            &[styled_italic(1, 2, None, false, false, false, true)]
        );
    }

    #[test]
    fn style_tags_nest_with_colours_and_crossing_closes_remove_their_own_kind() {
        let colour_wrap = parse_ui_rich_text("<color=#ff000080><u>a</u>b</color>");
        assert_eq!(colour_wrap.text, "ab");
        assert_eq!(
            colour_wrap.spans.as_ref(),
            &[
                styled(
                    0,
                    1,
                    Some([1.0, 0.0, 0.0, 128.0 / 255.0]),
                    true,
                    false,
                    false
                ),
                styled(
                    1,
                    2,
                    Some([1.0, 0.0, 0.0, 128.0 / 255.0]),
                    false,
                    false,
                    false
                ),
            ]
        );
        let style_wrap = parse_ui_rich_text("<u><color=red>a</color>b</u>");
        assert_eq!(style_wrap.text, "ab");
        assert_eq!(
            style_wrap.spans.as_ref(),
            &[
                styled(0, 1, Some(red()), true, false, false),
                styled(1, 2, None, true, false, false),
            ]
        );
        // A crossing close removes the innermost open tag of its own kind and
        // leaves the other kind open (`y` stays bold).
        let crossing = parse_ui_rich_text("<u><b>x</u>y</b>");
        assert_eq!(crossing.text, "xy");
        assert_eq!(
            crossing.spans.as_ref(),
            &[
                styled(0, 1, None, true, false, true),
                styled(1, 2, None, false, false, true),
            ]
        );
    }

    #[test]
    fn unclosed_and_malformed_style_tags_follow_the_colour_literal_rules() {
        for source in [
            "<u=1>x</u>",
            "<u x>y</u>",
            "<u = 1>z</u>",
            "< u>z",
            "<uu>x</uu>",
            "<u",
            "<s/>x",
            "</u x>y",
            "<b=>z</b>",
            "</s>plain</b>",
        ] {
            let parsed = parse_ui_rich_text(source);
            assert_eq!(parsed.text, source, "malformed source must stay literal");
            assert!(parsed.spans.is_empty(), "{source:?}");
        }
        // A malformed close stays literal inside an otherwise valid open.
        let malformed_close = parse_ui_rich_text("<s>a</ s>");
        assert_eq!(malformed_close.text, "a</ s>");
        // The unclosed `<s>` keeps extending over the literal malformed close.
        assert_eq!(
            malformed_close.spans.as_ref(),
            &[styled(0, 6, None, false, true, false)]
        );
        // Unclosed style opens extend to the end of the text, inheriting
        // through later colours and other opens.
        let unclosed = parse_ui_rich_text("<u>a<color=red>b");
        assert_eq!(unclosed.text, "ab");
        assert_eq!(
            unclosed.spans.as_ref(),
            &[
                styled(0, 1, None, true, false, false),
                styled(1, 2, Some(red()), true, false, false),
            ]
        );
        let multiple = parse_ui_rich_text("<u>a<b>b");
        assert_eq!(multiple.text, "ab");
        assert_eq!(
            multiple.spans.as_ref(),
            &[
                styled(0, 1, None, true, false, false),
                styled(1, 2, None, true, false, true),
            ]
        );
        // Whitespace before `>` is accepted on a closing style tag; the
        // extra second close is unmatched and literal.
        let spaced = parse_ui_rich_text("<u>a</u ></u>b");
        assert_eq!(spaced.text, "a</u>b");
        assert_eq!(
            spaced.spans.as_ref(),
            &[styled(0, 1, None, true, false, false)]
        );
        let escaped = parse_ui_rich_text("<<u>x</u>");
        assert_eq!(escaped.text, "<u>x</u>");
        assert!(escaped.spans.is_empty());
        let escaped_open = parse_ui_rich_text("<<<u>x</u>");
        assert_eq!(escaped_open.text, "<x");
        assert_eq!(
            escaped_open.spans.as_ref(),
            &[styled(1, 2, None, true, false, false)]
        );
    }

    #[test]
    fn style_span_serde_defaults_and_validation_keep_legacy_wire_compatible() {
        let legacy = serde_json::from_value::<UiRichTextSpan>(serde_json::json!({
            "start": 1, "end": 2, "color": [1.0, 0.0, 0.0, 1.0]
        }))
        .unwrap();
        assert_eq!(legacy, span(1, 2, red()));
        assert_eq!(
            serde_json::to_value(span(1, 2, red())).unwrap(),
            serde_json::json!({"start": 1, "end": 2, "color": [1.0, 0.0, 0.0, 1.0]})
        );
        let style_only = serde_json::from_value::<UiRichTextSpan>(serde_json::json!({
            "start": 0, "end": 2, "underline": true
        }))
        .unwrap();
        assert_eq!(style_only, styled(0, 2, None, true, false, false));
        assert_eq!(
            serde_json::to_value(style_only).unwrap(),
            serde_json::json!({"start": 0, "end": 2, "underline": true})
        );
        let all = serde_json::from_value::<UiRichTextSpan>(serde_json::json!({
            "start": 0, "end": 2, "color": [0.0, 0.0, 1.0, 1.0],
            "underline": true, "strikethrough": true, "bold": true, "italic": true
        }))
        .unwrap();
        assert_eq!(
            all,
            styled_italic(0, 2, Some(blue()), true, true, true, true)
        );
        assert_eq!(
            serde_json::to_value(all).unwrap(),
            serde_json::json!({
                "start": 0, "end": 2, "color": [0.0, 0.0, 1.0, 1.0],
                "underline": true, "strikethrough": true, "bold": true, "italic": true
            })
        );
        // `italic` alone is an effective style and serde-defaults to false.
        let italic_only = serde_json::from_value::<UiRichTextSpan>(serde_json::json!({
            "start": 0, "end": 2, "italic": true
        }))
        .unwrap();
        assert_eq!(
            italic_only,
            styled_italic(0, 2, None, false, false, false, true)
        );
        assert_eq!(
            serde_json::to_value(italic_only).unwrap(),
            serde_json::json!({"start": 0, "end": 2, "italic": true})
        );
        let no_italic = serde_json::from_value::<UiRichTextSpan>(serde_json::json!({
            "start": 0, "end": 2, "bold": true
        }))
        .unwrap();
        assert!(!no_italic.italic);
        assert!(
            serde_json::from_value::<UiRichTextSpan>(serde_json::json!({
                "start": 0, "end": 2, "italic": "yes"
            }))
            .is_err()
        );

        assert!(styled(0, 1, None, true, false, false).valid());
        assert!(styled(0, 1, None, false, false, true).valid());
        assert!(styled_italic(0, 1, None, false, false, false, true).valid());
        assert!(styled(0, 1, Some(red()), true, true, true).valid());
        assert!(!styled(0, 1, None, false, false, false).valid());
        assert!(!styled(1, 1, None, true, false, false).valid());
        assert!(!styled(0, 1, Some([f32::NAN, 0.0, 0.0, 1.0]), true, false, false).valid());
        assert!(rich_text_spans_valid(
            &[styled(0, 1, None, true, false, false)],
            "a"
        ));
        assert!(rich_text_spans_valid(
            &[styled(0, 1, None, false, false, true)],
            "a"
        ));
        assert!(rich_text_spans_valid(
            &[styled_italic(0, 1, None, false, false, false, true)],
            "a"
        ));
        assert!(!rich_text_spans_valid(
            &[styled(0, 1, None, false, false, false)],
            "a"
        ));
    }

    #[test]
    fn extraction_stores_style_flags_and_style_only_spans_keep_the_base_colour() {
        let (scene, _) =
            rich_scene("<u>Under</u> <color=#ff000080><s>strike</s></color> <b>bold</b>");
        let snapshot = extract_scene_ui(&scene, [400.0; 2], 4).unwrap();
        let element = &snapshot.elements[0];
        assert_eq!(
            element.descriptor.text.as_ref().unwrap().content,
            "Under strike bold"
        );
        assert_eq!(
            element.rich_text.as_deref(),
            Some(
                &[
                    styled(0, 5, None, true, false, false),
                    styled(
                        6,
                        12,
                        Some([1.0, 0.0, 0.0, 128.0 / 255.0]),
                        false,
                        true,
                        false
                    ),
                    styled(13, 17, None, false, false, true),
                ][..]
            )
        );
        assert_eq!(
            element.main_text_glyph_style(0),
            UiRichTextStyle {
                underline: true,
                strikethrough: false,
                bold: false,
                italic: false,
            }
        );
        assert_eq!(element.main_text_glyph_color(0), None);
        assert_eq!(element.main_text_glyph_style(5), UiRichTextStyle::default());
        assert!(element.main_text_glyph_style(6).strikethrough);
        let color = element.main_text_glyph_color(6).unwrap();
        assert_eq!([color[0], color[1], color[2]], [1.0, 0.0, 0.0]);
        assert!((color[3] - (128.0 / 255.0) * 0.5).abs() < f32::EPSILON);
        assert!(!element.main_text_glyph_style(6).bold);
        assert!(!element.main_text_glyph_style(6).italic);
        assert!(element.main_text_glyph_style(13).bold);
        assert!(!element.main_text_glyph_style(13).italic);
        assert_eq!(element.main_text_glyph_color(13), None);
    }

    #[test]
    fn italic_style_survives_extraction_checkpoints_and_old_wire_defaults() {
        let (scene, owner) = rich_scene("<i>It</i> <color=#ff000080><i><b>bi</b></i></color>");
        let snapshot = extract_scene_ui(&scene, [200.0; 2], 4).unwrap();
        let element = &snapshot.elements[0];
        assert_eq!(element.descriptor.text.as_ref().unwrap().content, "It bi");
        assert_eq!(
            element.rich_text.as_deref(),
            Some(
                &[
                    styled_italic(0, 2, None, false, false, false, true),
                    styled_italic(
                        3,
                        5,
                        Some([1.0, 0.0, 0.0, 128.0 / 255.0]),
                        false,
                        false,
                        true,
                        true
                    ),
                ][..]
            )
        );
        assert_eq!(
            element.main_text_glyph_style(0),
            UiRichTextStyle {
                underline: false,
                strikethrough: false,
                bold: false,
                italic: true,
            }
        );
        assert!(element.main_text_glyph_style(3).bold);
        assert!(element.main_text_glyph_style(3).italic);
        assert_eq!(element.main_text_glyph_style(2), UiRichTextStyle::default());
        assert_eq!(
            element.main_text_glyph_style(0).italic_shear(),
            UI_RICH_TEXT_ITALIC_SLANT
        );
        assert_eq!(element.main_text_glyph_style(2).italic_shear(), 0.0);
        assert_eq!(element.main_text_glyph_color(0), None);
        let color = element.main_text_glyph_color(3).unwrap();
        assert_eq!([color[0], color[1], color[2]], [1.0, 0.0, 0.0]);
        assert!((color[3] - (128.0 / 255.0) * 0.5).abs() < f32::EPSILON);

        let id = ObjectId("italic".into());
        let saved = snapshot.checkpoint(|_| Some(id.clone()), 100_000).unwrap();
        let json = saved.to_json(100_000).unwrap();
        assert!(json.contains("\"italic\":true"), "{json}");
        let restored = saved.prepare(&scene, |_| Some(owner), 4, 100_000).unwrap();
        assert_eq!(restored, snapshot);
        assert!(restored.elements[0].main_text_glyph_style(0).italic);
        assert!(restored.elements[0].main_text_glyph_style(3).bold);

        // Old-wire coloured spans without `italic` still restore and default
        // the new flag to false.
        let (colour_scene, colour_owner) = rich_scene("<color=#ff000080><i>A</i></color>");
        let colour_snapshot = extract_scene_ui(&colour_scene, [200.0; 2], 4).unwrap();
        let colour_saved = colour_snapshot
            .checkpoint(|_| Some(id.clone()), 100_000)
            .unwrap();
        let mut colour_wire: serde_json::Value =
            serde_json::from_str(&colour_saved.to_json(100_000).unwrap()).unwrap();
        colour_wire["layout"]["elements"][0]["rich_text"][0]
            .as_object_mut()
            .unwrap()
            .remove("italic");
        let colour_old =
            crate::SceneUiSnapshotCheckpoint::from_json(&colour_wire.to_string(), 100_000).unwrap();
        let colour_restored = colour_old
            .prepare(&colour_scene, |_| Some(colour_owner), 4, 100_000)
            .unwrap();
        let colour_span = &colour_restored.elements[0].rich_text.as_deref().unwrap()[0];
        assert_eq!(colour_span.color, Some([1.0, 0.0, 0.0, 128.0 / 255.0]));
        assert!(!colour_span.italic);
        assert!(!colour_restored.elements[0].main_text_glyph_style(0).italic);

        // A style-only italic span has no representation without the flag, so
        // an old-wire copy is rejected during snapshot preparation.
        let (italic_scene, italic_owner) = rich_scene("<i>A</i>");
        let italic_snapshot = extract_scene_ui(&italic_scene, [200.0; 2], 4).unwrap();
        let italic_saved = italic_snapshot
            .checkpoint(|_| Some(id.clone()), 100_000)
            .unwrap();
        let mut italic_wire: serde_json::Value =
            serde_json::from_str(&italic_saved.to_json(100_000).unwrap()).unwrap();
        italic_wire["layout"]["elements"][0]["rich_text"][0]
            .as_object_mut()
            .unwrap()
            .remove("italic");
        let stripped =
            crate::SceneUiSnapshotCheckpoint::from_json(&italic_wire.to_string(), 100_000).unwrap();
        assert!(
            stripped
                .prepare(&italic_scene, |_| Some(italic_owner), 4, 100_000)
                .is_err()
        );
    }

    #[test]
    fn checkpoint_roundtrips_style_spans_and_old_wire_spans_keep_default_flags() {
        let (scene, owner) =
            rich_scene("<color=#ff000080><u>A</u></color><color=#0000ff>B</color>");
        let snapshot = extract_scene_ui(&scene, [200.0; 2], 4).unwrap();
        let id = ObjectId("styled".into());
        let saved = snapshot.checkpoint(|_| Some(id.clone()), 100_000).unwrap();
        let json = saved.to_json(100_000).unwrap();
        assert!(json.contains("\"underline\":true"), "{json}");
        assert!(json.contains("\"color\":["), "{json}");
        let restored = saved.prepare(&scene, |_| Some(owner), 4, 100_000).unwrap();
        assert_eq!(restored, snapshot);

        // Strip the newly added optional flags: this is the old wire shape of
        // a coloured span and must restore with all style flags default false.
        let mut old_wire: serde_json::Value = serde_json::from_str(&json).unwrap();
        for span in old_wire["layout"]["elements"][0]["rich_text"]
            .as_array_mut()
            .unwrap()
        {
            let object = span.as_object_mut().unwrap();
            object.remove("underline");
            object.remove("strikethrough");
            object.remove("bold");
            object.remove("italic");
        }
        let old =
            crate::SceneUiSnapshotCheckpoint::from_json(&old_wire.to_string(), 100_000).unwrap();
        let old_restored = old.prepare(&scene, |_| Some(owner), 4, 100_000).unwrap();
        let old_spans = old_restored.elements[0].rich_text.as_deref().unwrap();
        assert_eq!(old_spans.len(), 2);
        assert_eq!(old_spans[0].color, Some([1.0, 0.0, 0.0, 128.0 / 255.0]));
        assert_eq!(old_spans[1].color, Some(blue()));
        assert!(
            old_spans
                .iter()
                .all(|span| !span.underline && !span.strikethrough && !span.bold && !span.italic)
        );
        assert!(!old_restored.elements[0].main_text_glyph_style(0).underline);
        assert!(!old_restored.elements[0].main_text_glyph_style(0).italic);
        assert_eq!(
            old_restored.elements[0].main_text_glyph_color(0),
            snapshot.elements[0].main_text_glyph_color(0)
        );

        // A style-only span has no representation without the new flags, so an
        // old-wire copy of it is rejected during snapshot preparation.
        let (style_scene, style_owner) = rich_scene("<u>A</u>");
        let style_snapshot = extract_scene_ui(&style_scene, [200.0; 2], 4).unwrap();
        let style_saved = style_snapshot
            .checkpoint(|_| Some(id.clone()), 100_000)
            .unwrap();
        let mut style_json: serde_json::Value =
            serde_json::from_str(&style_saved.to_json(100_000).unwrap()).unwrap();
        let style_span = style_json["layout"]["elements"][0]["rich_text"][0]
            .as_object_mut()
            .unwrap();
        style_span.remove("underline");
        let stripped =
            crate::SceneUiSnapshotCheckpoint::from_json(&style_json.to_string(), 100_000).unwrap();
        assert!(
            stripped
                .prepare(&style_scene, |_| Some(style_owner), 4, 100_000)
                .is_err()
        );
    }

    #[test]
    fn style_tag_lengths_are_structural_for_pseudo_localization() {
        assert_eq!(rich_text_tag_len("<u>", 0), Some(3));
        assert_eq!(rich_text_tag_len("</U >", 0), Some(5));
        assert_eq!(rich_text_tag_len("<s>", 0), Some(3));
        assert_eq!(rich_text_tag_len("</s>", 0), Some(4));
        assert_eq!(rich_text_tag_len("<b>", 0), Some(3));
        assert_eq!(rich_text_tag_len("</b>", 0), Some(4));
        assert_eq!(rich_text_tag_len("<i>", 0), Some(3));
        assert_eq!(rich_text_tag_len("</I >", 0), Some(5));
        assert_eq!(rich_text_tag_len("x<u>", 1), Some(3));
        assert_eq!(rich_text_tag_len("<u=1>", 0), None);
        assert_eq!(rich_text_tag_len("<i=1>", 0), None);
        let mapped = crate::pseudo_localize_text("<u><s>Play</s></u> <b>now</b> <i>it</i>");
        assert!(mapped.contains("<u><s>"));
        assert!(mapped.contains("</s></u>"));
        assert!(mapped.contains("<b>") && mapped.contains("</b>"));
        assert!(mapped.contains("<i>") && mapped.contains("</i>"));
        let parsed = parse_ui_rich_text(&mapped);
        assert!(!parsed.text.contains('<') && !parsed.text.contains('>'));
        assert_eq!(parsed.spans.len(), 3);
        assert!(parsed.spans[0].underline && parsed.spans[0].strikethrough);
        assert!(parsed.spans[1].bold);
        assert!(parsed.spans[2].italic);
    }

    fn geometry_font() -> Option<voxy_text::TextFont> {
        let bytes = [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "C:/Windows/Fonts/arial.ttf",
        ]
        .iter()
        .find_map(|path| std::fs::read(path).ok())?;
        voxy_text::TextFont::parse(
            &bytes,
            voxy_text::FontLimits {
                max_font_bytes: 4 * 1024 * 1024,
                max_glyph_pixels: 16384,
                max_size: 128.0,
            },
        )
        .ok()
    }

    fn assert_near(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 1e-4,
            "{actual} is not near {expected}"
        );
    }

    fn glyph_with_cluster(label: &PreparedUiText, cluster: usize) -> &voxy_text::PlacedGlyph {
        label
            .run
            .glyphs()
            .iter()
            .find(|glyph| glyph.cluster as usize == cluster)
            .expect("glyph for cluster")
    }

    #[test]
    fn decorations_follow_glyph_geometry_span_colour_alpha_and_baseline() {
        let Some(font) = geometry_font() else {
            eprintln!("skipping rich text geometry test: no system font fixture");
            return;
        };
        let (scene, _) = rich_scene("<color=#ff000080><u>ab</u></color> <s>cd</s> ef");
        let snapshot = extract_scene_ui(&scene, [200.0; 2], 4).unwrap();
        let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let label = &labels[0];
        let element = &snapshot.elements[0];
        assert_eq!(label.source.content, "ab cd ef");
        let decorations = element.rich_text_decorations(label);
        assert_eq!(decorations.len(), 2);
        // Deterministic order: underline, then strikethrough.
        assert_eq!(decorations[0].kind, UiRichTextDecorationKind::Underline);
        assert_eq!(decorations[1].kind, UiRichTextDecorationKind::Strikethrough);
        let size = label.source.size;
        let thickness = ui_rich_text_thickness(size);

        let underline = decorations
            .iter()
            .find(|decoration| decoration.kind == UiRichTextDecorationKind::Underline)
            .unwrap();
        let first = glyph_with_cluster(label, 0);
        let second = glyph_with_cluster(label, 1);
        assert_eq!(underline.color, [1.0, 0.0, 0.0, (128.0 / 255.0) * 0.5]);
        assert_near(underline.rect[0], label.origin[0] + first.origin[0]);
        assert_near(
            underline.rect[0] + underline.rect[2],
            label.origin[0] + second.origin[0] + second.region.size[0] as f32,
        );
        assert_near(
            underline.rect[1],
            label.origin[1] + size + ui_rich_text_underline_offset(size),
        );
        assert_near(underline.rect[3], thickness);

        let strike = decorations
            .iter()
            .find(|decoration| decoration.kind == UiRichTextDecorationKind::Strikethrough)
            .unwrap();
        let third = glyph_with_cluster(label, 3);
        let fourth = glyph_with_cluster(label, 4);
        let band_top = third.origin[1].min(fourth.origin[1]);
        let band_bottom = (third.origin[1] + third.region.size[1] as f32)
            .max(fourth.origin[1] + fourth.region.size[1] as f32);
        assert_near(
            strike.rect[1],
            label.origin[1] + (band_top + band_bottom) * 0.5 - thickness * 0.5,
        );
        assert_near(strike.rect[0], label.origin[0] + third.origin[0]);
        assert_near(
            strike.rect[0] + strike.rect[2],
            label.origin[0] + fourth.origin[0] + fourth.region.size[0] as f32,
        );
        assert_near(strike.rect[3], thickness);
        assert_eq!(strike.color, [0.9, 0.8, 0.7, 0.5]);
        assert!(strike.rect[0] > underline.rect[0] + underline.rect[2]);
        // Style-only spans keep the base colour for main glyphs too.
        assert_eq!(element.main_text_glyph_color(3), None);
        assert_eq!(element.main_text_glyph_color(4), None);
    }

    #[test]
    fn merged_underline_segments_bridge_spaces_and_split_on_style_or_colour() {
        let Some(font) = geometry_font() else {
            return;
        };
        let (scene, _) = rich_scene("<u>a b</u> c <u>d</u>");
        let snapshot = extract_scene_ui(&scene, [200.0; 2], 4).unwrap();
        let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let label = &labels[0];
        let decorations = snapshot.elements[0].rich_text_decorations(label);
        assert_eq!(decorations.len(), 2);
        let first = glyph_with_cluster(label, 0);
        let second = glyph_with_cluster(label, 2);
        let last = glyph_with_cluster(label, 6);
        assert_eq!(decorations[0].kind, UiRichTextDecorationKind::Underline);
        assert_near(decorations[0].rect[0], label.origin[0] + first.origin[0]);
        assert_near(
            decorations[0].rect[0] + decorations[0].rect[2],
            label.origin[0] + second.origin[0] + second.region.size[0] as f32,
        );
        assert_near(decorations[1].rect[0], label.origin[0] + last.origin[0]);
        assert_near(
            decorations[1].rect[0] + decorations[1].rect[2],
            label.origin[0] + last.origin[0] + last.region.size[0] as f32,
        );
        assert_near(decorations[0].rect[1], decorations[1].rect[1]);

        // Same style on adjacent glyphs of a different colour must not merge.
        let (scene, _) =
            rich_scene("<color=#ff0000><u>a</u></color><color=#0000ff><u>b</u></color>");
        let snapshot = extract_scene_ui(&scene, [200.0; 2], 4).unwrap();
        let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let label = &labels[0];
        let decorations = snapshot.elements[0].rich_text_decorations(label);
        assert_eq!(decorations.len(), 2);
        let red = decorations[0].color;
        let blue = decorations[1].color;
        assert_eq!(red, [1.0, 0.0, 0.0, 0.5]);
        assert_eq!(blue, [0.0, 0.0, 1.0, 0.5]);
        let a = glyph_with_cluster(label, 0);
        let b = glyph_with_cluster(label, 1);
        assert_near(
            decorations[0].rect[0] + decorations[0].rect[2],
            label.origin[0] + a.origin[0] + a.region.size[0] as f32,
        );
        assert_near(decorations[1].rect[0], label.origin[0] + b.origin[0]);
    }

    #[test]
    fn wrapped_lines_get_one_underline_band_per_line_and_clip_cuts_quads() {
        let Some(font) = geometry_font() else {
            return;
        };
        let mut value = text_element("<u>a b c d</u>", [0.9, 0.8, 0.7, 0.5]);
        value.size = [0.08, 1.0];
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, value).unwrap();
        scene.insert_component(owner, UiRichText {}).unwrap();
        let snapshot = extract_scene_ui(&scene, [200.0, 100.0], 4).unwrap();
        let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let label = &labels[0];
        let glyphs = label.run.glyphs();
        assert!(glyphs.len() >= 4);
        assert!(
            glyphs
                .windows(2)
                .any(|pair| (pair[0].origin[1] - pair[1].origin[1]).abs() > 1.0),
            "the narrow clip must wrap the label"
        );
        let decorations = snapshot.elements[0].rich_text_decorations(label);
        assert_eq!(decorations.len(), glyphs.len());
        assert!(
            decorations
                .iter()
                .all(|decoration| decoration.kind == UiRichTextDecorationKind::Underline)
        );
        let line_height = voxy_text::paragraph_line_height(label.source.size);
        let offset = ui_rich_text_underline_offset(label.source.size);
        for (line, (decoration, glyph)) in decorations.iter().zip(glyphs).enumerate() {
            assert_near(
                decoration.rect[1],
                label.origin[1] + label.source.size + line as f32 * line_height + offset,
            );
            assert_near(decoration.rect[0], label.origin[0] + glyph.origin[0]);
            assert_near(decoration.rect[2], glyph.region.size[0] as f32);
        }

        // A shorter text clip cuts the underline height without moving it.
        let (scene, _) = rich_scene("<u>ab</u>");
        let mut clipped = extract_scene_ui(&scene, [200.0; 2], 4).unwrap();
        clipped.elements[0].clip = Some([0.0, 0.0, 200.0, 23.0]);
        let labels = prepare_ui_text(&clipped, |_| Some(&font)).unwrap();
        let decorations = clipped.elements[0].rich_text_decorations(&labels[0]);
        assert_eq!(decorations.len(), 1);
        assert_near(decorations[0].rect[1], 22.0);
        assert_near(decorations[0].rect[3], 1.0);
        clipped.elements[0].clip = Some([0.0, 0.0, 200.0, 22.0]);
        let labels = prepare_ui_text(&clipped, |_| Some(&font)).unwrap();
        assert!(
            clipped.elements[0]
                .rich_text_decorations(&labels[0])
                .is_empty()
        );
    }

    #[test]
    fn line_spacing_scales_rich_text_underline_and_strikethrough_baselines() {
        let Some(font) = geometry_font() else {
            return;
        };
        let mut value = text_element("<u><s>a b c d</s></u>", [0.9, 0.8, 0.7, 0.5]);
        value.size = [0.08, 1.0];
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, value).unwrap();
        scene.insert_component(owner, UiRichText {}).unwrap();
        scene
            .insert_component(
                owner,
                UiTextSpacing {
                    word_spacing: 0.0,
                    line_spacing: 2.0,
                    character_spacing: 0.0,
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [200.0, 200.0], 4).unwrap();
        let element = &snapshot.elements[0];
        let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let label = &labels[0];
        let glyphs = label.run.glyphs();
        assert!(
            glyphs
                .windows(2)
                .any(|pair| (pair[0].origin[1] - pair[1].origin[1]).abs() > 1.0),
            "the narrow clip must wrap the label"
        );
        let line_height = voxy_text::paragraph_line_height(label.source.size) * 2.0;
        assert_eq!(element.text_line_height().to_bits(), line_height.to_bits());
        let decorations = element.rich_text_decorations(label);
        assert_eq!(decorations.len(), glyphs.len() * 2);
        let thickness = ui_rich_text_thickness(label.source.size);
        let offset = ui_rich_text_underline_offset(label.source.size);
        for (line, glyph) in glyphs.iter().enumerate() {
            let underline = &decorations[line * 2];
            let strike = &decorations[line * 2 + 1];
            assert_eq!(underline.kind, UiRichTextDecorationKind::Underline);
            assert_eq!(strike.kind, UiRichTextDecorationKind::Strikethrough);
            assert_near(
                underline.rect[1],
                label.origin[1] + label.source.size + line as f32 * line_height + offset,
            );
            assert_near(underline.rect[0], label.origin[0] + glyph.origin[0]);
            assert_near(underline.rect[2], glyph.region.size[0] as f32);
            let top = label.origin[1] + glyph.origin[1];
            let bottom = top + glyph.region.size[1] as f32;
            assert_near(strike.rect[1], (top + bottom) * 0.5 - thickness * 0.5);
            assert_near(strike.rect[0], label.origin[0] + glyph.origin[0]);
        }
    }

    #[test]
    fn bold_only_and_legacy_labels_emit_no_line_decorations() {
        let Some(font) = geometry_font() else {
            return;
        };
        let (scene, _) = rich_scene("<b>AB</b>");
        let snapshot = extract_scene_ui(&scene, [200.0; 2], 4).unwrap();
        let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let element = &snapshot.elements[0];
        assert!(element.main_text_glyph_style(0).bold);
        assert!(element.rich_text_decorations(&labels[0]).is_empty());
        // Italic likewise is a glyph-only style: it adds no decoration quads.
        let (italic_scene, _) = rich_scene("<i>AB</i>");
        let italic = extract_scene_ui(&italic_scene, [200.0; 2], 4).unwrap();
        let italic_labels = prepare_ui_text(&italic, |_| Some(&font)).unwrap();
        assert!(italic.elements[0].main_text_glyph_style(0).italic);
        assert!(
            italic.elements[0]
                .rich_text_decorations(&italic_labels[0])
                .is_empty()
        );
        assert_eq!(ui_rich_text_italic_shift(10.0), 2.0);
        assert_eq!(UI_RICH_TEXT_ITALIC_SLANT, 0.2);
        let (plain_scene, _) = rich_scene("plain");
        let plain = extract_scene_ui(&plain_scene, [200.0; 2], 4).unwrap();
        let plain_labels = prepare_ui_text(&plain, |_| Some(&font)).unwrap();
        assert!(
            plain.elements[0]
                .rich_text_decorations(&plain_labels[0])
                .is_empty()
        );
        let mut legacy = SceneGraph::new(1);
        let owner = legacy.spawn(None, Transform::default()).unwrap();
        legacy
            .insert_component(owner, text_element("plain", [1.0; 4]))
            .unwrap();
        let legacy_snapshot = extract_scene_ui(&legacy, [200.0; 2], 4).unwrap();
        let legacy_labels = prepare_ui_text(&legacy_snapshot, |_| Some(&font)).unwrap();
        assert!(legacy_snapshot.elements[0].rich_text.is_none());
        assert!(
            legacy_snapshot.elements[0]
                .rich_text_decorations(&legacy_labels[0])
                .is_empty()
        );
    }

    #[test]
    fn best_fit_chosen_size_drives_rich_text_decoration_baselines_and_thickness() {
        let Some(font) = geometry_font() else {
            return;
        };
        let best_fit = UiTextBestFit {
            min_size: 8.0,
            max_size: 32.0,
        };
        let mut value = text_element("<u><s>a b c d</s></u>", [0.9, 0.8, 0.7, 0.5]);
        value.size = [0.08, 1.0]; // 16 x 200 logical px at the 200 px viewport
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, value).unwrap();
        scene.insert_component(owner, UiRichText {}).unwrap();
        scene.insert_component(owner, best_fit).unwrap();
        let snapshot = extract_scene_ui(&scene, [200.0; 2], 4).unwrap();
        let element = &snapshot.elements[0];
        assert_eq!(element.text_best_fit, Some(best_fit));
        let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let label = &labels[0];
        let chosen = label.font_size;
        assert!(
            chosen < 32.0,
            "the narrow label must shrink below max_size, got {chosen}"
        );
        assert_eq!(label.source.size, 20.0, "source keeps the authored size");
        let line_height = element.text_line_height_at(chosen);
        assert_eq!(
            line_height.to_bits(),
            voxy_text::paragraph_line_height(chosen).to_bits()
        );
        assert_ne!(
            line_height.to_bits(),
            voxy_text::paragraph_line_height(20.0).to_bits(),
            "the chosen size must differ from the authored 20 px descriptor size"
        );

        let glyphs = label.run.glyphs();
        assert!(!glyphs.is_empty());
        let lines: std::collections::BTreeSet<i32> = glyphs
            .iter()
            .map(|glyph| {
                let bottom = glyph.origin[1] + glyph.region.size[1] as f32;
                ((bottom - chosen) / line_height).round() as i32
            })
            .collect();
        assert!(lines.len() >= 2, "the narrow label must wrap: {lines:?}");

        let decorations = element.rich_text_decorations(label);
        assert!(!decorations.is_empty());
        let thickness = ui_rich_text_thickness(chosen);
        let offset = ui_rich_text_underline_offset(chosen);
        assert_ne!(thickness.to_bits(), ui_rich_text_thickness(20.0).to_bits());
        assert_ne!(
            offset.to_bits(),
            ui_rich_text_underline_offset(20.0).to_bits()
        );
        let expected_underline: Vec<f32> = lines
            .iter()
            .map(|line| label.origin[1] + chosen + *line as f32 * line_height + offset)
            .collect();
        let mut underline_count = 0;
        let mut strike_count = 0;
        for decoration in &decorations {
            assert_near(decoration.rect[3], thickness);
            match decoration.kind {
                UiRichTextDecorationKind::Underline => {
                    underline_count += 1;
                    assert!(
                        expected_underline
                            .iter()
                            .any(|y| (*y - decoration.rect[1]).abs() < 1e-3),
                        "underline y {} not on chosen-size baselines {expected_underline:?}",
                        decoration.rect[1]
                    );
                }
                UiRichTextDecorationKind::Strikethrough => {
                    strike_count += 1;
                    assert!(decoration.rect[1] < element.rect[1] + element.rect[3]);
                }
            }
        }
        assert!(underline_count >= lines.len());
        assert_eq!(underline_count, strike_count);
    }

    fn sized_span(start: usize, end: usize, size: f32) -> UiRichTextSpan {
        let mut span = styled_italic(start, end, None, false, false, false, false);
        span.font_size = Some(size);
        span
    }

    #[test]
    fn size_tags_parse_trim_nest_override_unclosed_and_coalesce() {
        let parsed = parse_ui_rich_text("<size=24>big</size> plain");
        assert_eq!(parsed.text, "big plain");
        assert_eq!(parsed.spans.as_ref(), &[sized_span(0, 3, 24.0)]);
        assert!(rich_text_spans_valid(&parsed.spans, &parsed.text));

        // ASCII case-insensitive names, whitespace around `=` and before `>`.
        let parsed = parse_ui_rich_text("<SIZE = 24.5 >x</size >");
        assert_eq!(parsed.text, "x");
        assert_eq!(parsed.spans.as_ref(), &[sized_span(0, 1, 24.5)]);
        for (source, size) in [
            ("<size=1>x</size>", 1.0),
            ("<size=128>x</size>", 128.0),
            ("<size=24.0>x</size>", 24.0),
            ("<size= 30>x</size>", 30.0),
        ] {
            let parsed = parse_ui_rich_text(source);
            assert_eq!(
                parsed.spans.as_ref(),
                &[sized_span(0, 1, size)],
                "{source:?}"
            );
        }

        // Nested size: inner wins for its own bytes, outer resumes after close.
        let parsed = parse_ui_rich_text("<size=30>A<size=40>B</size>C</size>D");
        assert_eq!(parsed.text, "ABCD");
        assert_eq!(
            parsed.spans.as_ref(),
            &[
                sized_span(0, 1, 30.0),
                sized_span(1, 2, 40.0),
                sized_span(2, 3, 30.0),
            ]
        );
        // Unclosed sizes extend to the end; an inner size wins.
        let parsed = parse_ui_rich_text("<size=30>A<size=12>B");
        assert_eq!(parsed.text, "AB");
        assert_eq!(
            parsed.spans.as_ref(),
            &[sized_span(0, 1, 30.0), sized_span(1, 2, 12.0)]
        );

        // Adjacent equal-size spans coalesce (even across an equal nested tag).
        let parsed = parse_ui_rich_text("<size=24>a</size><size=24>b</size>");
        assert_eq!(parsed.spans.as_ref(), &[sized_span(0, 2, 24.0)]);
        let parsed = parse_ui_rich_text("<size=24>a<size=24>b</size>c</size>");
        assert_eq!(parsed.spans.as_ref(), &[sized_span(0, 3, 24.0)]);
        // Different sizes never coalesce.
        let parsed = parse_ui_rich_text("<size=24>a</size><size=30>b</size>");
        assert_eq!(
            parsed.spans.as_ref(),
            &[sized_span(0, 1, 24.0), sized_span(1, 2, 30.0)]
        );

        // Crossing closes only remove their own kind: `y` keeps the size.
        let parsed = parse_ui_rich_text("<u><size=30>x</u>y</size>z");
        assert_eq!(parsed.text, "xyz");
        let mut x = sized_span(0, 1, 30.0);
        x.underline = true;
        assert_eq!(parsed.spans.as_ref(), &[x, sized_span(1, 2, 30.0)]);

        // Size composes with colour and the other style flags.
        let parsed = parse_ui_rich_text("<color=red><size=30><b><i><u><s>x</u></size>y");
        assert_eq!(parsed.text, "xy");
        assert_eq!(parsed.spans.len(), 2);
        let first = parsed.spans[0];
        assert_eq!(first.color, Some(red()));
        assert_eq!(first.font_size, Some(30.0));
        assert!(first.bold && first.italic && first.strikethrough && first.underline);
        let second = parsed.spans[1];
        assert_eq!(second.color, Some(red()));
        assert_eq!(second.font_size, None);
        assert!(!second.underline);
        assert!(second.bold && second.italic && second.strikethrough);

        // `<<` escape keeps `<size=...>` literal.
        let parsed = parse_ui_rich_text("<<size=24>x");
        assert_eq!(parsed.text, "<size=24>x");
        assert!(parsed.spans.is_empty());
        // Spans are UTF-8 byte ranges over the stripped text.
        let parsed = parse_ui_rich_text("<size=24>猫a</size>");
        assert_eq!(parsed.text, "猫a");
        assert_eq!(parsed.spans.as_ref(), &[sized_span(0, 4, 24.0)]);
        assert!(rich_text_spans_valid(&parsed.spans, &parsed.text));
    }

    #[test]
    fn malformed_and_unmatched_size_tags_stay_literal() {
        for source in [
            "</size>",
            "a</size>b",
            "<size>x</size>",
            "<size=>x",
            "<size = >x",
            "<size=0>x</size>",
            "<size=129>x</size>",
            "<size=-1>x</size>",
            "<size=+24>x</size>",
            "<size=NaN>x</size>",
            "<size=inf>x</size>",
            "<size=1e2>x</size>",
            "<size=24px>x</size>",
            "<size=150%>x</size>",
            "<size=24.2.1>x</size>",
            "<size=24 x>",
            "<size=24",
            "<size>24</size>",
        ] {
            let parsed = parse_ui_rich_text(source);
            assert_eq!(
                parsed.text, source,
                "malformed source must stay literal: {source:?}"
            );
            assert!(parsed.spans.is_empty(), "{source:?}");
        }
        // An unmatched closing tag after a completed span stays literal.
        let parsed = parse_ui_rich_text("<size=24>a</size></size>");
        assert_eq!(parsed.text, "a</size>");
        assert_eq!(parsed.spans.as_ref(), &[sized_span(0, 1, 24.0)]);
        // An unclosed opener extends to the end; a malformed trailing close is literal.
        let parsed = parse_ui_rich_text("<size=24>a</size");
        assert_eq!(parsed.text, "a</size");
        assert_eq!(parsed.spans.as_ref(), &[sized_span(0, 7, 24.0)]);
    }

    #[test]
    fn size_span_serde_defaults_validation_and_legacy_wire_stay_compatible() {
        assert_eq!(
            serde_json::to_value(span(1, 2, red())).unwrap(),
            serde_json::json!({"start": 1, "end": 2, "color": [1.0, 0.0, 0.0, 1.0]})
        );
        let size_only: UiRichTextSpan =
            serde_json::from_value(serde_json::json!({"start": 0, "end": 1, "font_size": 24.0}))
                .unwrap();
        assert_eq!(size_only, sized_span(0, 1, 24.0));
        assert_eq!(
            serde_json::to_value(size_only).unwrap(),
            serde_json::json!({"start": 0, "end": 1, "font_size": 24.0})
        );
        let legacy = serde_json::from_value::<UiRichTextSpan>(serde_json::json!({
            "start": 0, "end": 1, "underline": true
        }))
        .unwrap();
        assert_eq!(legacy.font_size, None);
        assert_eq!(legacy, styled(0, 1, None, true, false, false));
        assert!(
            serde_json::from_value::<UiRichTextSpan>(serde_json::json!({
                "start": 0, "end": 1, "font_size": "24"
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<UiRichTextSpan>(serde_json::json!({
                "start": 0, "end": 1, "font_size": 24.0, "unknown": true
            }))
            .is_err()
        );

        assert!(sized_span(0, 1, 24.0).valid());
        for bad in [0.0, 0.99, 128.01, 129.0, -1.0, f32::NAN, f32::INFINITY] {
            let mut span = sized_span(0, 1, 24.0);
            span.font_size = Some(bad);
            assert!(!span.valid(), "font_size {bad} must reject");
            assert!(!rich_text_spans_valid(&[span], "a"));
        }
        assert!(sized_span(0, 1, 1.0).valid());
        assert!(sized_span(0, 1, 128.0).valid());
        assert!(rich_text_spans_valid(&[sized_span(0, 1, 24.0)], "a"));
        // A size override alone is an effective span style.
        assert!(sized_span(0, 1, 24.0).valid());
    }

    #[test]
    fn size_tags_survive_pseudo_localization_and_strip_for_accessibility() {
        assert_eq!(rich_text_tag_len("<size=24>", 0), Some(9));
        assert_eq!(rich_text_tag_len("</size>", 0), Some(7));
        assert_eq!(rich_text_tag_len("</SIZE >", 0), Some(8));
        assert_eq!(rich_text_tag_len("<size = 24 >", 0), Some(12));
        assert_eq!(rich_text_tag_len("x<size=24>", 1), Some(9));
        assert_eq!(rich_text_tag_len("<size=24 >", 0), Some(10));
        assert_eq!(rich_text_tag_len("<size=24", 0), None);
        assert_eq!(rich_text_tag_len("<size=24%>", 0), None);

        let mapped = crate::pseudo_localize_text("<size=24>Play</size> <u><size=16>now</size></u>");
        assert!(mapped.contains("<size=24>"), "{mapped}");
        assert!(mapped.contains("</size>"), "{mapped}");
        assert!(mapped.contains("<size=16>"), "{mapped}");
        let parsed = parse_ui_rich_text(&mapped);
        assert!(!parsed.text.contains('<') && !parsed.text.contains('>'));
        assert!(parsed.spans.iter().any(|span| span.font_size == Some(24.0)));
        assert!(
            parsed
                .spans
                .iter()
                .any(|span| span.font_size == Some(16.0) && span.underline)
        );

        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(owner, text_element("<size=24>Big</size> label", [1.0; 4]))
            .unwrap();
        scene.insert_component(owner, UiRichText {}).unwrap();
        scene
            .insert_component(
                owner,
                UiAccessibility {
                    role: UiRole::Button,
                    label: "<size=24>Big</size> label".into(),
                    description: "<size=24>Big</size> label".into(),
                    hidden: false,
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [200.0; 2], 4).unwrap();
        let element = &snapshot.elements[0];
        assert_eq!(
            element.descriptor.text.as_ref().unwrap().content,
            "Big label"
        );
        assert_eq!(
            element.rich_text.as_deref(),
            Some(&[sized_span(0, 3, 24.0)][..])
        );
        assert_eq!(element.main_text_glyph_size(0), Some(24.0));
        assert_eq!(element.main_text_glyph_size(4), None);
        assert_eq!(snapshot.accessibility_tree()[0].label, "Big label");
        let semantics = element.accessibility.as_ref().unwrap();
        assert_eq!(semantics.label, "Big label");
        assert_eq!(semantics.description, "Big label");
    }

    #[test]
    fn size_spans_shape_larger_glyphs_on_a_shared_baseline_and_expose_per_glyph_size() {
        let Some(font) = geometry_font() else {
            return;
        };
        let (scene, _) = rich_scene("<size=40>B</size>a");
        let snapshot = extract_scene_ui(&scene, [200.0; 2], 4).unwrap();
        let element = &snapshot.elements[0];
        let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let label = &labels[0];
        assert_eq!(element.descriptor.text.as_ref().unwrap().content, "Ba");
        assert_eq!(label.source.size, 20.0);
        assert_eq!(label.font_size, 20.0);
        assert_eq!(element.main_text_glyph_size(0), Some(40.0));
        assert_eq!(element.main_text_glyph_size(1), None);
        assert_eq!(label.run.lines().len(), 1);
        let line = label.run.lines()[0];
        assert_eq!(line.size.to_bits(), 40.0_f32.to_bits());
        assert_eq!(line.baseline.to_bits(), 40.0_f32.to_bits());
        assert_eq!(
            line.height.to_bits(),
            voxy_text::paragraph_line_height(40.0).to_bits()
        );
        let big = glyph_with_cluster(label, 0);
        let small = glyph_with_cluster(label, 1);
        assert_eq!(big.line, 0);
        assert_eq!(small.line, 0);
        assert!(big.region.size[1] > small.region.size[1]);
        assert!(big.region.size[0] > small.region.size[0]);
        let bottom = |glyph: &voxy_text::PlacedGlyph| glyph.origin[1] + glyph.region.size[1] as f32;
        assert!(
            (bottom(big) - 40.0).abs() <= 1.5,
            "big bottom {}",
            bottom(big)
        );
        assert!(
            (bottom(small) - 40.0).abs() <= 1.5,
            "small bottom {}",
            bottom(small)
        );
        assert!(
            big.origin[1] < small.origin[1],
            "the 40 px glyph rises above the 20 px one on the shared baseline"
        );

        // An all-equal size span uses the legacy uniform path bit-for-bit.
        let (tagged, _) = rich_scene("<size=20>B</size>a");
        let (plain, _) = rich_scene("Ba");
        let tagged = extract_scene_ui(&tagged, [200.0; 2], 4).unwrap();
        let plain = extract_scene_ui(&plain, [200.0; 2], 4).unwrap();
        let tl = prepare_ui_text(&tagged, |_| Some(&font)).unwrap();
        let pl = prepare_ui_text(&plain, |_| Some(&font)).unwrap();
        assert!(
            tl[0].run.lines().is_empty(),
            "all-equal size must keep the legacy path"
        );
        assert_eq!(tl[0].origin, pl[0].origin);
        assert_eq!(tl[0].run.advance(), pl[0].run.advance());
        let geometry = |label: &PreparedUiText| {
            label
                .run
                .glyphs()
                .iter()
                .map(|glyph| {
                    (
                        glyph.cluster,
                        glyph.origin.map(f32::to_bits),
                        glyph.region.size,
                    )
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(geometry(&tl[0]), geometry(&pl[0]));
    }

    #[test]
    fn mixed_size_lines_wrap_at_the_clip_width_with_per_line_max_size() {
        let Some(font) = geometry_font() else {
            return;
        };
        let mut value = text_element("<size=30>aa</size> bb cc dd", [0.9, 0.8, 0.7, 0.5]);
        value.size = [0.4, 1.0];
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, value).unwrap();
        scene.insert_component(owner, UiRichText {}).unwrap();
        let snapshot = extract_scene_ui(&scene, [200.0; 2], 4).unwrap();
        let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let label = &labels[0];
        assert!(label.run.lines().len() >= 2, "the 80 px clip must wrap");
        assert_eq!(label.line_count, label.run.lines().len());
        let mut top = 0.0_f32;
        for (index, line) in label.run.lines().iter().enumerate() {
            assert_eq!(line.baseline.to_bits(), (top + line.size).to_bits());
            assert_eq!(
                line.height.to_bits(),
                voxy_text::paragraph_line_height(line.size).to_bits()
            );
            assert!(
                label
                    .run
                    .glyphs()
                    .iter()
                    .any(|glyph| glyph.line as usize == index),
                "line {index} must own glyphs"
            );
            top += line.height;
        }
        assert_eq!(label.run.lines()[0].size.to_bits(), 30.0_f32.to_bits());
        assert!(label.run.lines().iter().any(|line| line.size == 20.0));
        // Glyphs from the `aa` span carry line-local size 30; the rest is base 20.
        for glyph in label.run.glyphs() {
            let size = if glyph.cluster < 2 { 30.0 } else { 20.0 };
            let line = &label.run.lines()[glyph.line as usize];
            assert!(line.size >= size, "glyph size {size} vs line {}", line.size);
        }
    }

    #[test]
    fn mixed_size_decorations_use_per_glyph_underline_offsets_and_line_bands() {
        let Some(font) = geometry_font() else {
            return;
        };
        let (scene, _) = rich_scene("<u><s><size=40>B</size></s></u><u><s>a</s></u>");
        let snapshot = extract_scene_ui(&scene, [200.0; 2], 4).unwrap();
        let element = &snapshot.elements[0];
        let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let label = &labels[0];
        assert_eq!(label.run.lines().len(), 1);
        let line = label.run.lines()[0];
        let big = glyph_with_cluster(label, 0);
        let small = glyph_with_cluster(label, 1);
        let decorations = element.rich_text_decorations(label);
        assert_eq!(decorations.len(), 4);
        let base_y = label.origin[1] + line.baseline;
        let big_underline = &decorations[0];
        assert_eq!(big_underline.kind, UiRichTextDecorationKind::Underline);
        assert_near(
            big_underline.rect[1],
            base_y + ui_rich_text_underline_offset(40.0),
        );
        assert_near(big_underline.rect[3], ui_rich_text_thickness(40.0));
        assert_near(big_underline.rect[0], label.origin[0] + big.origin[0]);
        assert_near(big_underline.rect[2], big.region.size[0] as f32);
        let small_underline = &decorations[1];
        assert_eq!(small_underline.kind, UiRichTextDecorationKind::Underline);
        assert_near(
            small_underline.rect[1],
            base_y + ui_rich_text_underline_offset(20.0),
        );
        assert_near(small_underline.rect[3], ui_rich_text_thickness(20.0));
        assert_near(small_underline.rect[0], label.origin[0] + small.origin[0]);
        assert_ne!(
            big_underline.rect[1].to_bits(),
            small_underline.rect[1].to_bits(),
            "the 40 px underline uses its own offset"
        );
        assert_ne!(
            big_underline.rect[3].to_bits(),
            small_underline.rect[3].to_bits()
        );
        let band_top = label.origin[1] + big.origin[1].min(small.origin[1]);
        let band_bottom = label.origin[1]
            + (big.origin[1] + big.region.size[1] as f32)
                .max(small.origin[1] + small.region.size[1] as f32);
        let band_mid = (band_top + band_bottom) * 0.5;
        let big_strike = &decorations[2];
        assert_eq!(big_strike.kind, UiRichTextDecorationKind::Strikethrough);
        assert_near(
            big_strike.rect[1],
            band_mid - ui_rich_text_thickness(40.0) * 0.5,
        );
        assert_near(big_strike.rect[3], ui_rich_text_thickness(40.0));
        let small_strike = &decorations[3];
        assert_eq!(small_strike.kind, UiRichTextDecorationKind::Strikethrough);
        assert_near(
            small_strike.rect[1],
            band_mid - ui_rich_text_thickness(20.0) * 0.5,
        );
        assert_near(small_strike.rect[3], ui_rich_text_thickness(20.0));
        // Same glyph size on adjacent glyphs of one underlined run coalesces.
        let (joined, _) = rich_scene("<u><size=30>ab</size></u>");
        let joined = extract_scene_ui(&joined, [200.0; 2], 4).unwrap();
        let joined_labels = prepare_ui_text(&joined, |_| Some(&font)).unwrap();
        let one = joined.elements[0].rich_text_decorations(&joined_labels[0]);
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].kind, UiRichTextDecorationKind::Underline);
        assert_near(one[0].rect[3], ui_rich_text_thickness(30.0));
    }

    #[test]
    fn mixed_size_styles_stay_per_glyph_without_changing_shaped_geometry() {
        let Some(font) = geometry_font() else {
            return;
        };
        let (styled_scene, _) =
            rich_scene("<b><i><size=40>B</size></i></b><size=20><b>a</b></size>");
        let (plain_scene, _) = rich_scene("<size=40>B</size>a");
        let styled = extract_scene_ui(&styled_scene, [200.0; 2], 4).unwrap();
        let plain = extract_scene_ui(&plain_scene, [200.0; 2], 4).unwrap();
        let styled_labels = prepare_ui_text(&styled, |_| Some(&font)).unwrap();
        let plain_labels = prepare_ui_text(&plain, |_| Some(&font)).unwrap();
        let element = &styled.elements[0];
        let big_style = element.main_text_glyph_style(0);
        let small_style = element.main_text_glyph_style(1);
        assert!(big_style.bold && big_style.italic);
        assert!(small_style.bold && !small_style.italic);
        assert_eq!(big_style.italic_shear(), UI_RICH_TEXT_ITALIC_SLANT);
        assert_eq!(small_style.italic_shear(), 0.0);
        // Faux styles never change the shaped glyph geometry: the host applies
        // the bold copy offset and italic shear per glyph at draw time.
        let geometry = |label: &PreparedUiText| {
            label
                .run
                .glyphs()
                .iter()
                .map(|glyph| {
                    (
                        glyph.cluster,
                        glyph.line,
                        glyph.origin.map(f32::to_bits),
                        glyph.region.size,
                    )
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(geometry(&styled_labels[0]), geometry(&plain_labels[0]));
        assert_eq!(styled_labels[0].run.lines(), plain_labels[0].run.lines());
    }

    #[test]
    fn best_fit_scales_only_the_base_size_and_keeps_size_spans_absolute() {
        let Some(font) = geometry_font() else {
            return;
        };
        let mut glyph_sizes = Vec::new();
        for base in [20.0_f32, 28.0] {
            let mut scene = SceneGraph::new(1);
            let owner = scene.spawn(None, Transform::default()).unwrap();
            let mut value = text_element("<size=40>B</size>a", [1.0; 4]);
            value.text.as_mut().unwrap().size = base;
            scene.insert_component(owner, value).unwrap();
            scene.insert_component(owner, UiRichText {}).unwrap();
            scene
                .insert_component(
                    owner,
                    UiTextBestFit {
                        min_size: base,
                        max_size: base,
                    },
                )
                .unwrap();
            let snapshot = extract_scene_ui(&scene, [200.0; 2], 4).unwrap();
            let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
            let label = &labels[0];
            assert_eq!(label.font_size, base);
            assert_eq!(label.run.lines().len(), 1);
            assert_eq!(label.run.lines()[0].size.to_bits(), 40.0_f32.to_bits());
            let big = glyph_with_cluster(label, 0);
            let small = glyph_with_cluster(label, 1);
            assert!(big.region.size[1] > small.region.size[1]);
            glyph_sizes.push((big.region.size, small.region.size));
        }
        assert_eq!(
            glyph_sizes[0].0, glyph_sizes[1].0,
            "the <size=40> span is absolute"
        );
        assert_ne!(
            glyph_sizes[0].1, glyph_sizes[1].1,
            "untagged text follows best fit"
        );
    }

    #[test]
    fn mixed_size_best_fit_block_height_sums_the_per_line_heights() {
        let Some(font) = geometry_font() else {
            return;
        };
        let (scene, _) = rich_scene("<size=40>Big</size>");
        let mut snapshot = extract_scene_ui(&scene, [200.0; 2], 4).unwrap();
        snapshot.elements[0].rect = [0.0, 0.0, 200.0, 45.0];
        snapshot.elements[0].clip = Some([0.0, 0.0, 200.0, 45.0]);
        let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let label = &labels[0];
        let element = &snapshot.elements[0];
        assert_eq!(label.run.lines().len(), 1);
        let block_height = label
            .run
            .lines()
            .iter()
            .map(|line| line.height)
            .sum::<f32>();
        assert_eq!(block_height.to_bits(), 48.0_f32.to_bits());
        // Legacy `line_count * base_line_height` would be 24 <= 45 and fit;
        // the mixed-size block is 48 px tall and does not.
        assert!(!crate::ui_scene::text_best_fit::fits(
            element, &label.run, 20.0
        ));
        snapshot.elements[0].rect = [0.0, 0.0, 200.0, 48.0];
        snapshot.elements[0].clip = Some([0.0, 0.0, 200.0, 48.0]);
        assert!(crate::ui_scene::text_best_fit::fits(
            &snapshot.elements[0],
            &label.run,
            20.0
        ));
    }

    #[test]
    fn snapshot_and_runtime_checkpoints_roundtrip_font_size_spans_and_reject_bad_sizes() {
        let (scene, owner) = rich_scene("A <size=24>B</size>");
        let snapshot = extract_scene_ui(&scene, [200.0; 2], 4).unwrap();
        let id = ObjectId("rich".into());
        let saved = snapshot.checkpoint(|_| Some(id.clone()), 100_000).unwrap();
        let json = saved.to_json(100_000).unwrap();
        assert!(json.contains("\"font_size\":24.0"), "{json}");
        let restored = saved.prepare(&scene, |_| Some(owner), 4, 100_000).unwrap();
        assert_eq!(restored, snapshot);
        assert_eq!(
            restored.elements[0].rich_text.as_deref(),
            Some(&[sized_span(2, 3, 24.0)][..])
        );
        // Out-of-range / non-finite font sizes are rejected on snapshot restore.
        for bad in [0.0_f32, 0.5, 129.0, f32::NAN, f32::INFINITY] {
            let mut wrong: serde_json::Value = serde_json::from_str(&json).unwrap();
            wrong["layout"]["elements"][0]["rich_text"][0]["font_size"] = serde_json::json!(bad);
            let checkpoint =
                crate::SceneUiSnapshotCheckpoint::from_json(&wrong.to_string(), 100_000).unwrap();
            assert!(
                checkpoint
                    .prepare(&scene, |_| Some(owner), 4, 100_000)
                    .is_err(),
                "font_size {bad} must reject"
            );
        }
        // A span whose `font_size` key is removed keeps its legacy meaning
        // (`None`) and, being size-only, is no longer an effective style.
        let mut dropped: serde_json::Value = serde_json::from_str(&json).unwrap();
        dropped["layout"]["elements"][0]["rich_text"][0]
            .as_object_mut()
            .unwrap()
            .remove("font_size");
        let checkpoint =
            crate::SceneUiSnapshotCheckpoint::from_json(&dropped.to_string(), 100_000).unwrap();
        assert!(
            checkpoint
                .prepare(&scene, |_| Some(owner), 4, 100_000)
                .is_err(),
            "a size-only span without its size is not an effective style"
        );

        // The runtime checkpoint captures and restores the same span.
        let mut runtime = SceneUiRuntime::new(4);
        runtime.refresh(&scene, [200.0; 2]).unwrap();
        let checkpoint = runtime.checkpoint(|_| Some(id.clone()), 100_000).unwrap();
        let runtime_json = checkpoint.to_json(100_000).unwrap();
        assert!(
            runtime_json.contains("\"font_size\":24.0"),
            "{runtime_json}"
        );
        let loaded = crate::SceneUiCheckpoint::from_json(&runtime_json, 100_000).unwrap();
        let restored_runtime = loaded.prepare(&scene, |_| Some(owner), 4, 100_000).unwrap();
        assert_eq!(restored_runtime.snapshot(), runtime.snapshot());
    }
}
