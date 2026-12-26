//! Editable UI text input descriptor with placeholder, content validation and read-only state.

use super::*;

/// Default tint for a placeholder shown by an empty, unfocused text field.
pub const DEFAULT_UI_TEXT_INPUT_PLACEHOLDER_COLOR: [f32; 4] = [0.6, 0.6, 0.6, 0.8];
/// ASCII scalar painted in place of every runtime character of a
/// `content_type = "password"` field. ASCII `*` is available in the host UI
/// fonts (unlike a bullet glyph), so masked values never depend on a fallback
/// face. One mask scalar is emitted per raw Unicode scalar: the scalar count
/// (and therefore caret character offsets) stays unchanged.
pub const UI_TEXT_INPUT_PASSWORD_MASK: char = '*';
/// Inclusive upper bound for [`UiTextInput::character_limit`]. The legacy
/// default is `None` (unlimited); `Some(0)` is rejected so Unity's zero
/// sentinel can never be confused with the omitted/no-limit representation.
pub const MAX_UI_TEXT_INPUT_CHARACTER_LIMIT: u32 = 4096;

/// Unity `InputField.lineType` parity for [`UiTextInput`].
///
/// `SingleLine` is the legacy default: authored/runtime text rejects every
/// control character (including `\n`) and Enter keeps the legacy submit/blur
/// path. Both multiline variants accept hard `\n` line breaks in authored text,
/// placeholders, paste and accessibility replacements (but no other control
/// characters), wrap at the field's clip width and lay out each newline as a
/// hard row. `MultiLineSubmit` keeps the same Enter behavior as `SingleLine`
/// (text focus is cleared, matching the existing submit/blur path), while
/// `MultiLineNewline` routes Enter through the normal text insertion path so
/// content filtering, `character_limit` and `max_bytes` apply to the newline
/// scalar. Content types other than `standard` still reject newline input for
/// multiline fields (`password` masks one `*` per raw scalar, including `\n`).
/// Enter never publishes a separate submit event: exactly like the legacy
/// single-line path, `MultiLineSubmit` clears `SceneUiRuntime::text_focus()`
/// (and leaves the value as authored/edited); `UiTextEvent` remains the
/// edit-only event. `MultiLineNewline` returns the same edit event as any
/// other accepted insertion.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiTextInputLineType {
    /// Legacy single-line field (default; skipped in JSON).
    #[default]
    SingleLine,
    /// Multiline layout; Enter keeps the legacy submit/blur path.
    MultiLineSubmit,
    /// Multiline layout; Enter inserts a `\n` through the text-edit path.
    MultiLineNewline,
}

impl UiTextInputLineType {
    /// Whether this is the legacy default `single_line` value (skipped in JSON).
    #[must_use]
    pub fn is_single_line(&self) -> bool {
        *self == Self::SingleLine
    }

    /// Whether this line type lays out as multiline (explicit newlines and
    /// wrapping at the field's clip width).
    #[must_use]
    pub fn is_multiline(self) -> bool {
        self != Self::SingleLine
    }

    /// Whether `character` is a legal authored/runtime text scalar for this
    /// line type: every non-control scalar plus `\n` for multiline fields.
    #[must_use]
    pub fn allows_text_char(self, character: char) -> bool {
        !character.is_control() || (character == '\n' && self.is_multiline())
    }

    /// Whether Enter inserts a newline through the text-insert path rather
    /// than clearing text focus (the legacy submit/blur behavior).
    #[must_use]
    pub fn enter_inserts_newline(self) -> bool {
        self == Self::MultiLineNewline
    }
}

fn default_ui_text_input_placeholder_color() -> [f32; 4] {
    DEFAULT_UI_TEXT_INPUT_PLACEHOLDER_COLOR
}
fn is_default_ui_text_input_placeholder_color(value: &[f32; 4]) -> bool {
    *value == DEFAULT_UI_TEXT_INPUT_PLACEHOLDER_COLOR
}
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(value: &bool) -> bool {
    !*value
}

/// Unity `InputField.contentType` parity, which also selects the equivalent
/// `characterValidation` filter for runtime edits.
///
/// A content type never rewrites authored text or values restored from a
/// checkpoint: it filters characters entering through typing, IME, paste and
/// accessibility replacement. Deletion, undo and redo are unaffected.
/// `password` accepts arbitrary non-control text like `standard`, but masks
/// its display and accessibility value; the raw value stays in runtime state,
/// events, clipboard and `text_value`/`text_input.text`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiTextInputContentType {
    /// No content filtering and no mask (legacy behavior).
    #[default]
    Standard,
    /// Arbitrary non-control text, painted/accessible as one `*` per scalar.
    Password,
    /// ASCII digits with an optional single leading `-`.
    IntegerNumber,
    /// ASCII digits with an optional leading `-` and at most one `.`; commas
    /// are normalized to `.` on input.
    DecimalNumber,
    /// Unicode letters and digits.
    Alphanumeric,
    /// Unicode letters/digits plus space, `-`, `_`, `.` and `'`.
    Name,
    /// Basic ASCII local/domain set: letters, digits, `.`, `_`, `%`, `+`,
    /// `-` and at most one `@`. Complete address validity is not required.
    EmailAddress,
}

impl UiTextInputContentType {
    /// Whether this is the legacy default `standard` value (skipped in JSON).
    #[must_use]
    pub fn is_standard(&self) -> bool {
        *self == Self::Standard
    }

    /// Text painted for a value of this content type and exposed to
    /// accessibility clients. Password content becomes one
    /// [`UI_TEXT_INPUT_PASSWORD_MASK`] scalar per raw Unicode scalar; every
    /// other content type displays the raw value unchanged.
    #[must_use]
    pub fn display_text(self, text: &str) -> String {
        if self == Self::Password {
            text.chars().map(|_| UI_TEXT_INPUT_PASSWORD_MASK).collect()
        } else {
            text.to_owned()
        }
    }

    /// Whether this content type accepts `\n` input when the field is
    /// multiline. Only the unfiltered `standard` type does; `password` strips
    /// newline input like every other filtered type (authored/restored text is
    /// never rewritten).
    #[must_use]
    pub fn allows_newline(self) -> bool {
        self == Self::Standard
    }

    /// Filter a replacement of the UTF-8 byte `range` in `current` by `value`.
    ///
    /// `range` is the selection being replaced, or `(cursor, cursor)` for a
    /// plain insertion. The return value is the subset of `value` accepted at
    /// that position: `','` is normalized to `'.'` in decimal fields. An empty
    /// result for a non-empty `value` means every character was rejected and
    /// the caller must leave the field (and its selection) untouched. Existing
    /// characters are never rewritten. When the surviving value already has an
    /// invalid numeric shape (authored or from before this content type was
    /// set), only the incoming character class is filtered so the field stays
    /// editable.
    #[must_use]
    pub fn filter_insert(self, current: &str, range: (usize, usize), value: &str) -> String {
        match self {
            Self::Standard | Self::Password => value.to_owned(),
            Self::Alphanumeric => value.chars().filter(|c| c.is_alphanumeric()).collect(),
            Self::Name => value
                .chars()
                .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '\''))
                .collect(),
            Self::EmailAddress => filter_email_insert(current, range, value),
            Self::IntegerNumber => filter_numeric_insert(current, range, value, false),
            Self::DecimalNumber => filter_numeric_insert(current, range, value, true),
        }
    }

    /// [`Self::filter_insert`] for a field with the given line type.
    ///
    /// Multiline `standard` fields keep `\n` input; single-line fields keep
    /// the exact legacy content-type filter (the runtime rejects control
    /// characters before filtering). Multiline non-`standard` types reject
    /// newline input before their own character-class filter runs, so a pasted
    /// line break never survives as an accepted scalar.
    #[must_use]
    pub fn filter_insert_for_line_type(
        self,
        line_type: UiTextInputLineType,
        current: &str,
        range: (usize, usize),
        value: &str,
    ) -> String {
        if line_type.is_multiline() && !self.allows_newline() && value.contains('\n') {
            let stripped: String = value
                .chars()
                .filter(|character| *character != '\n')
                .collect();
            return self.filter_insert(current, range, &stripped);
        }
        self.filter_insert(current, range, value)
    }

    /// Filter a replacement by this content type and then clamp the accepted
    /// text to `character_limit` raw Unicode scalars.
    ///
    /// Content-type filtering always runs first, so leading characters the
    /// type rejects never consume the character budget. The remaining budget
    /// is `character_limit` minus the scalars kept by the unreplaced
    /// prefix/suffix of `current`; at most that many accepted scalars are
    /// returned. `None` leaves the filtered text unchanged (legacy unlimited
    /// behavior). Returned text is always at a scalar boundary.
    #[must_use]
    pub fn accept_insert(
        self,
        character_limit: Option<u32>,
        current: &str,
        range: (usize, usize),
        value: &str,
    ) -> String {
        let filtered = self.filter_insert(current, range, value);
        self.clamp_accepted_insert(character_limit, current, range, filtered)
    }

    /// [`Self::accept_insert`] for a field with the given line type: the
    /// line-type-aware filter runs first (newline input only for multiline
    /// `standard`), then the optional character limit truncates the accepted
    /// scalars.
    #[must_use]
    pub fn accept_insert_for_line_type(
        self,
        line_type: UiTextInputLineType,
        character_limit: Option<u32>,
        current: &str,
        range: (usize, usize),
        value: &str,
    ) -> String {
        let filtered = self.filter_insert_for_line_type(line_type, current, range, value);
        self.clamp_accepted_insert(character_limit, current, range, filtered)
    }

    fn clamp_accepted_insert(
        self,
        character_limit: Option<u32>,
        current: &str,
        range: (usize, usize),
        filtered: String,
    ) -> String {
        let Some(limit) = character_limit else {
            return filtered;
        };
        let (prefix, suffix) = split_at_range(current, range);
        let retained = prefix.chars().count() + suffix.chars().count();
        let room = (limit as usize).saturating_sub(retained);
        filtered.chars().take(room).collect()
    }
}

/// Split `current` around `range`, clamping non-boundary positions to the
/// nearest valid boundaries so a malformed caller range can never panic.
fn split_at_range(current: &str, range: (usize, usize)) -> (&str, &str) {
    let mut start = range.0.min(current.len());
    while start > 0 && !current.is_char_boundary(start) {
        start -= 1;
    }
    let mut end = range.1.max(start).min(current.len());
    while end < current.len() && !current.is_char_boundary(end) {
        end += 1;
    }
    (&current[..start], &current[end..])
}

/// Whether `text` is a complete integer (`-?[0-9]+`, or the intermediate `-`)
/// or decimal (`-?[0-9]*(\.[0-9]*)?`) shape.
fn numeric_shape_valid(text: &str, decimal: bool) -> bool {
    let Some(body) = text.strip_prefix('-') else {
        let body = text;
        return numeric_body_valid(body, decimal);
    };
    if body.contains('-') {
        return false;
    }
    numeric_body_valid(body, decimal)
}

fn numeric_body_valid(body: &str, decimal: bool) -> bool {
    let mut separators = 0_u8;
    for ch in body.chars() {
        if ch.is_ascii_digit() {
            continue;
        }
        if decimal && matches!(ch, '.' | ',') && separators == 0 {
            separators = 1;
            continue;
        }
        return false;
    }
    true
}

fn filter_numeric_insert(
    current: &str,
    range: (usize, usize),
    value: &str,
    decimal: bool,
) -> String {
    let (prefix, suffix) = split_at_range(current, range);
    let base_is_valid = numeric_shape_valid(&format!("{prefix}{suffix}"), decimal);
    let mut accepted = String::new();
    for ch in value.chars() {
        let ch = if decimal && ch == ',' { '.' } else { ch };
        let allowed = ch.is_ascii_digit() || ch == '-' || (decimal && ch == '.');
        if !allowed {
            continue;
        }
        if base_is_valid {
            let candidate = format!("{prefix}{accepted}{ch}{suffix}");
            if !numeric_shape_valid(&candidate, decimal) {
                continue;
            }
        }
        accepted.push(ch);
    }
    accepted
}

fn filter_email_insert(current: &str, range: (usize, usize), value: &str) -> String {
    let (prefix, suffix) = split_at_range(current, range);
    let mut at_count = prefix
        .chars()
        .chain(suffix.chars())
        .filter(|c| *c == '@')
        .count();
    let mut accepted = String::new();
    for ch in value.chars() {
        let allowed = ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '%' | '+' | '-' | '@');
        if !allowed {
            continue;
        }
        if ch == '@' {
            if at_count >= 1 {
                continue;
            }
            at_count += 1;
        }
        accepted.push(ch);
    }
    accepted
}

/// Editable text attached to a UI element. The component is the authored
/// initial value; `SceneUiRuntime` owns cursor/selection state.
///
/// `placeholder` is display-only: it is painted with `placeholder_color`
/// while the runtime value is empty and the field is not focused, and is
/// never part of the runtime value or a `UiTextEvent`. `read_only` blocks
/// every runtime edit path while keeping focus, caret movement, selection and
/// copy usable. `content_type` filters runtime edits and (for `password`)
/// masks display/accessibility while keeping the raw value in runtime state.
/// `character_limit` (1..=4096 Unicode scalars, omitted = unlimited) caps
/// the raw runtime value: incoming text is content-filtered first and then
/// truncated to the remaining scalar budget, while `max_bytes` remains a
/// separate UTF-8 byte budget. Deleting, undo/redo and authored text are
/// never rewritten by a content filter; the placeholder is display-only and
/// is not constrained by `character_limit`.
/// `line_type` (default `single_line`, skipped in JSON) selects Unity
/// `InputField.lineType` parity: single-line fields keep the legacy
/// control-character rejection and horizontally scrolling window;
/// `multi_line_submit`/`multi_line_newline` accept hard `\n` rows in text,
/// placeholder, paste and accessibility replacement (standard content type
/// only; other control characters stay invalid), wrap at the clip width and
/// use per-row caret/click/selection geometry. Enter on a `multi_line_newline`
/// field inserts a newline through the normal filtered/limited edit path,
/// while `multi_line_submit` keeps the legacy submit/blur path.
/// The legacy shape (`{"text": ..., "max_bytes": ...}`) serializes unchanged
/// because new default fields are skipped.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiTextInput {
    pub text: String,
    pub max_bytes: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub read_only: bool,
    #[serde(
        default = "default_ui_text_input_placeholder_color",
        skip_serializing_if = "is_default_ui_text_input_placeholder_color"
    )]
    pub placeholder_color: [f32; 4],
    #[serde(default, skip_serializing_if = "UiTextInputContentType::is_standard")]
    pub content_type: UiTextInputContentType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character_limit: Option<u32>,
    #[serde(default, skip_serializing_if = "UiTextInputLineType::is_single_line")]
    pub line_type: UiTextInputLineType,
}

impl Default for UiTextInput {
    fn default() -> Self {
        Self {
            text: String::new(),
            max_bytes: 256,
            placeholder: None,
            read_only: false,
            placeholder_color: DEFAULT_UI_TEXT_INPUT_PLACEHOLDER_COLOR,
            content_type: UiTextInputContentType::Standard,
            character_limit: None,
            line_type: UiTextInputLineType::SingleLine,
        }
    }
}

impl UiTextInput {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.max_bytes > 0
            && self.max_bytes <= 4096
            && self.text.len() <= self.max_bytes
            && !self
                .text
                .chars()
                .any(|character| !self.line_type.allows_text_char(character))
            && self.placeholder.as_ref().is_none_or(|placeholder| {
                placeholder.len() <= self.max_bytes
                    && !placeholder
                        .chars()
                        .any(|character| !self.line_type.allows_text_char(character))
            })
            && self.character_limit.is_none_or(|limit| {
                (1..=MAX_UI_TEXT_INPUT_CHARACTER_LIMIT).contains(&limit)
                    && self.text.chars().count() <= limit as usize
            })
            && color_valid(self.placeholder_color)
    }

    /// Filter a replacement of the UTF-8 byte `range` in `current` for this
    /// descriptor's content type only (no character-limit clamp). See
    /// [`UiTextInputContentType::filter_insert`].
    #[must_use]
    pub fn filter_insert(&self, current: &str, range: (usize, usize), value: &str) -> String {
        self.content_type
            .filter_insert_for_line_type(self.line_type, current, range, value)
    }

    /// Accepted subset of `value` when replacing the UTF-8 byte `range` in
    /// `current`: content-type filtering runs first, then the optional
    /// `character_limit` truncates the accepted scalars so the resulting raw
    /// value holds at most the limit. An empty result for a non-empty `value`
    /// means the whole edit is rejected (the runtime keeps the field and its
    /// selection untouched). See [`UiTextInputContentType::accept_insert`].
    #[must_use]
    pub fn accept_insert(&self, current: &str, range: (usize, usize), value: &str) -> String {
        self.content_type.accept_insert_for_line_type(
            self.line_type,
            self.character_limit,
            current,
            range,
            value,
        )
    }

    /// Whether `text` fits this descriptor's optional raw scalar limit.
    #[must_use]
    pub fn within_character_limit(&self, text: &str) -> bool {
        self.character_limit
            .is_none_or(|limit| text.chars().count() <= limit as usize)
    }

    /// Whether this descriptor masks its runtime value for display and
    /// accessibility (`content_type = "password"`).
    #[must_use]
    pub fn masks_text(&self) -> bool {
        self.content_type == UiTextInputContentType::Password
    }

    /// Whether this field lays out as multiline (see [`UiTextInputLineType`]).
    #[must_use]
    pub fn is_multiline(&self) -> bool {
        self.line_type.is_multiline()
    }

    /// Whether Enter inserts a newline through the text-edit path rather than
    /// taking the legacy submit/blur path.
    #[must_use]
    pub fn enter_inserts_newline(&self) -> bool {
        self.line_type.enter_inserts_newline()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filtered(
        kind: UiTextInputContentType,
        current: &str,
        range: (usize, usize),
        value: &str,
    ) -> String {
        kind.filter_insert(current, range, value)
    }

    /// Apply the accepted subset of `value` at `range`, mirroring what the
    /// runtime does with a filtered insertion.
    fn applied(
        kind: UiTextInputContentType,
        current: &str,
        range: (usize, usize),
        value: &str,
    ) -> String {
        let (prefix, suffix) = split_at_range(current, range);
        format!(
            "{prefix}{}{suffix}",
            kind.filter_insert(current, range, value)
        )
    }

    #[test]
    fn content_type_serde_is_snake_case_validated_and_skips_only_default() {
        for (name, expected) in [
            ("standard", UiTextInputContentType::Standard),
            ("password", UiTextInputContentType::Password),
            ("integer_number", UiTextInputContentType::IntegerNumber),
            ("decimal_number", UiTextInputContentType::DecimalNumber),
            ("alphanumeric", UiTextInputContentType::Alphanumeric),
            ("name", UiTextInputContentType::Name),
            ("email_address", UiTextInputContentType::EmailAddress),
        ] {
            let parsed: UiTextInputContentType =
                serde_json::from_str(&format!("\"{name}\"")).unwrap();
            assert_eq!(parsed, expected, "{name}");
            assert_eq!(
                serde_json::to_string(&expected).unwrap(),
                format!("\"{name}\"")
            );
        }
        for invalid in [
            "\"Standard\"",
            "\"integerNumber\"",
            "\"custom\"",
            "\"pin\"",
            "1",
        ] {
            assert!(
                serde_json::from_str::<UiTextInputContentType>(invalid).is_err(),
                "{invalid} must be rejected"
            );
        }
        assert_eq!(
            UiTextInputContentType::default(),
            UiTextInputContentType::Standard
        );

        let legacy: UiTextInput = serde_json::from_str(r#"{"text":"AB","max_bytes":64}"#).unwrap();
        assert_eq!(legacy.content_type, UiTextInputContentType::Standard);
        assert_eq!(
            serde_json::to_string(&legacy).unwrap(),
            r#"{"text":"AB","max_bytes":64}"#
        );
        let explicit: UiTextInput =
            serde_json::from_str(r#"{"text":"AB","max_bytes":64,"content_type":"standard"}"#)
                .unwrap();
        assert_eq!(explicit, legacy);
        assert_eq!(
            serde_json::to_string(&explicit).unwrap(),
            r#"{"text":"AB","max_bytes":64}"#,
            "explicit standard normalizes back to the legacy shape"
        );

        let password: UiTextInput =
            serde_json::from_str(r#"{"text":"secret","max_bytes":64,"content_type":"password"}"#)
                .unwrap();
        assert_eq!(password.content_type, UiTextInputContentType::Password);
        assert!(password.masks_text());
        assert_eq!(
            serde_json::to_value(&password).unwrap()["content_type"],
            serde_json::json!("password")
        );
        let back: UiTextInput =
            serde_json::from_value(serde_json::to_value(&password).unwrap()).unwrap();
        assert_eq!(back, password);
        assert!(
            serde_json::from_str::<UiTextInput>(
                r#"{"text":"x","max_bytes":8,"content_type":"integerNumber"}"#
            )
            .is_err(),
            "unknown content_type variants must fail deserialization"
        );
    }

    #[test]
    fn standard_and_password_filter_keep_all_characters() {
        for kind in [
            UiTextInputContentType::Standard,
            UiTextInputContentType::Password,
        ] {
            let value = "Ab 12-_.'@ 猫!";
            assert_eq!(filtered(kind, "", (0, 0), value), value);
            assert_eq!(filtered(kind, "old", (0, 3), value), value);
        }
    }

    #[test]
    fn integer_filter_keeps_optional_single_leading_minus_and_ascii_digits() {
        let kind = UiTextInputContentType::IntegerNumber;
        assert_eq!(filtered(kind, "", (0, 0), "12"), "12");
        assert_eq!(filtered(kind, "", (0, 0), "a1b2c3"), "123");
        assert_eq!(filtered(kind, "", (0, 0), " -12 "), "-12");
        assert_eq!(filtered(kind, "", (0, 0), "--5"), "-5");
        assert_eq!(filtered(kind, "", (0, 0), "+7"), "7");
        assert_eq!(filtered(kind, "", (0, 0), "1.5"), "15");
        assert_eq!(
            filtered(kind, "", (0, 0), "١٢٣"),
            "",
            "only ASCII digits are accepted"
        );
        // The minus is only accepted at the start of the resulting value.
        assert_eq!(
            filtered(kind, "12", (2, 2), "-"),
            "",
            "trailing minus rejected"
        );
        assert_eq!(
            filtered(kind, "12", (1, 1), "-"),
            "",
            "middle minus rejected"
        );
        assert_eq!(
            filtered(kind, "12", (0, 0), "-"),
            "-",
            "leading minus accepted"
        );
        assert_eq!(filtered(kind, "-12", (4, 4), "-"), "", "single minus only");
        assert_eq!(
            filtered(kind, "-12", (0, 0), "3"),
            "",
            "digit before leading minus rejected"
        );
        assert_eq!(applied(kind, "12", (0, 1), "-"), "-2");
        assert_eq!(
            filtered(kind, "12", (1, 2), "-"),
            "",
            "rejected-only leaves the field for the runtime to keep untouched"
        );
        assert_eq!(applied(kind, "12", (0, 2), "-"), "-");
        assert_eq!(applied(kind, "12", (2, 2), "-"), "12");
        assert_eq!(applied(kind, "12", (0, 0), "-"), "-12");
    }

    #[test]
    fn decimal_filter_accepts_one_separator_and_normalizes_comma() {
        let kind = UiTextInputContentType::DecimalNumber;
        assert_eq!(filtered(kind, "", (0, 0), "12.5"), "12.5");
        assert_eq!(filtered(kind, "", (0, 0), "12,5"), "12.5");
        assert_eq!(filtered(kind, "", (0, 0), "1.2.3"), "1.23");
        assert_eq!(filtered(kind, "", (0, 0), "1,2,3"), "1.23");
        assert_eq!(filtered(kind, "", (0, 0), "-.5"), "-.5");
        assert_eq!(filtered(kind, "", (0, 0), "5."), "5.");
        assert_eq!(filtered(kind, "", (0, 0), "abc-.5xyz"), "-.5");
        assert_eq!(filtered(kind, "", (0, 0), "--1"), "-1");
        assert_eq!(filtered(kind, "", (0, 0), "+1"), "1");
        assert_eq!(
            filtered(kind, "1.5", (3, 3), "."),
            "",
            "second separator rejected"
        );
        assert_eq!(
            filtered(kind, "1.5", (3, 3), ","),
            "",
            "comma also counts as a separator"
        );
        assert_eq!(
            applied(kind, "1.5", (1, 1), "9"),
            "19.5",
            "digits allowed around separator"
        );
        assert_eq!(applied(kind, "1.5", (2, 3), "2"), "1.2");
        assert_eq!(applied(kind, "1.5", (1, 2), "."), "1.5");
        assert_eq!(applied(kind, "1.5", (1, 2), "2"), "125");
        assert_eq!(
            filtered(kind, "1,5", (3, 3), "."),
            "",
            "authored comma counts as separator"
        );
    }

    #[test]
    fn alphanumeric_and_name_filter_character_classes() {
        assert_eq!(
            filtered(
                UiTextInputContentType::Alphanumeric,
                "",
                (0, 0),
                "a1-_ 猫!?"
            ),
            "a1猫"
        );
        assert_eq!(
            filtered(UiTextInputContentType::Alphanumeric, "", (0, 0), "Å9ß猫"),
            "Å9ß猫"
        );
        assert_eq!(
            filtered(
                UiTextInputContentType::Name,
                "",
                (0, 0),
                "O'Neil-Jones 3.0_猫!@"
            ),
            "O'Neil-Jones 3.0_猫"
        );
        assert_eq!(
            filtered(UiTextInputContentType::Name, "", (0, 0), "a\tb\nc"),
            "abc"
        );
    }

    #[test]
    fn email_filter_allows_basic_characters_and_at_most_one_at_sign() {
        let kind = UiTextInputContentType::EmailAddress;
        assert_eq!(filtered(kind, "", (0, 0), "a@b.com"), "a@b.com");
        assert_eq!(filtered(kind, "", (0, 0), "A_1%+@x-y.z"), "A_1%+@x-y.z");
        assert_eq!(filtered(kind, "", (0, 0), "a@@b.com"), "a@b.com");
        assert_eq!(filtered(kind, "", (0, 0), "a@b@c"), "a@bc");
        assert_eq!(filtered(kind, "", (0, 0), "a b@c"), "ab@c");
        assert_eq!(filtered(kind, "", (0, 0), "a@b.com!"), "a@b.com");
        assert_eq!(filtered(kind, "", (0, 0), "a,b"), "ab");
        assert_eq!(
            filtered(kind, "a@b", (0, 0), "@"),
            "",
            "existing @ blocks a new one"
        );
        assert_eq!(
            filtered(kind, "a@b", (1, 2), "@"),
            "@",
            "replacing the @ allows another"
        );
        assert_eq!(filtered(kind, "a@b", (0, 0), "x"), "x");
        assert_eq!(
            filtered(kind, "", (0, 0), "猫@例"),
            "@",
            "email set is ASCII"
        );
    }

    #[test]
    fn rejected_only_values_are_empty_and_never_rewrite_existing_text() {
        assert_eq!(
            filtered(UiTextInputContentType::IntegerNumber, "12", (2, 2), "abc"),
            ""
        );
        assert_eq!(
            filtered(UiTextInputContentType::DecimalNumber, "1.5", (3, 3), ".."),
            ""
        );
        assert_eq!(
            filtered(UiTextInputContentType::EmailAddress, "a@b", (0, 0), "@@"),
            ""
        );
        assert_eq!(
            filtered(UiTextInputContentType::Name, "Ada", (0, 0), "!"),
            ""
        );
        // A malformed pre-existing numeric shape only class-filters incoming
        // characters, so authored legacy text is preserved and stays editable.
        assert_eq!(
            filtered(UiTextInputContentType::IntegerNumber, "12a", (3, 3), "3x"),
            "3"
        );
        assert_eq!(
            filtered(UiTextInputContentType::DecimalNumber, "1.2.3", (5, 5), "4."),
            "4."
        );
    }

    #[test]
    fn filter_range_is_clamped_to_utf8_boundaries() {
        let kind = UiTextInputContentType::IntegerNumber;
        assert_eq!(
            applied(kind, "1猫2", (2, 2), "3"),
            "132",
            "mid-scalar start clamps left and end clamps right"
        );
        assert_eq!(applied(kind, "1猫2", (3, 3), "3"), "132");
        assert_eq!(applied(kind, "1猫2", (1, 2), "3"), "132");
        assert_eq!(applied(kind, "1猫2", (99, 99), "3"), "1猫23");
        assert_eq!(filtered(kind, "1猫2", (2, 2), "x"), "");
    }

    #[test]
    fn display_text_masks_each_scalar_for_password_only() {
        assert_eq!(
            UiTextInputContentType::Password.display_text("a猫😊"),
            "***"
        );
        assert_eq!(UiTextInputContentType::Password.display_text(""), "");
        for kind in [
            UiTextInputContentType::Standard,
            UiTextInputContentType::IntegerNumber,
            UiTextInputContentType::DecimalNumber,
            UiTextInputContentType::Alphanumeric,
            UiTextInputContentType::Name,
            UiTextInputContentType::EmailAddress,
        ] {
            assert_eq!(kind.display_text("a猫😊 1"), "a猫😊 1");
        }
    }

    #[test]
    fn character_limit_serde_is_optional_legacy_exact_and_typed() {
        let legacy: UiTextInput = serde_json::from_str(r#"{"text":"AB","max_bytes":64}"#).unwrap();
        assert_eq!(legacy.character_limit, None);
        assert_eq!(
            serde_json::to_string(&legacy).unwrap(),
            r#"{"text":"AB","max_bytes":64}"#,
            "omitted character_limit keeps the legacy JSON byte-identical"
        );
        let explicit_null: UiTextInput =
            serde_json::from_str(r#"{"text":"AB","max_bytes":64,"character_limit":null}"#).unwrap();
        assert_eq!(explicit_null, legacy);
        assert_eq!(
            serde_json::to_string(&explicit_null).unwrap(),
            r#"{"text":"AB","max_bytes":64}"#,
            "explicit null normalizes back to the legacy shape"
        );
        let limited: UiTextInput =
            serde_json::from_str(r#"{"text":"猫😊","max_bytes":16,"character_limit":2}"#).unwrap();
        assert_eq!(limited.character_limit, Some(2));
        assert!(
            limited.valid(),
            "the limit counts Unicode scalars, not bytes"
        );
        assert_eq!(
            serde_json::to_value(&limited).unwrap()["character_limit"],
            serde_json::json!(2)
        );
        let back: UiTextInput =
            serde_json::from_value(serde_json::to_value(&limited).unwrap()).unwrap();
        assert_eq!(back, limited);
        for bad in ["\"3\"", "-1", "3.5", "true", "\"unlimited\""] {
            assert!(
                serde_json::from_str::<UiTextInput>(&format!(
                    r#"{{"text":"","max_bytes":16,"character_limit":{bad}}}"#
                ))
                .is_err(),
                "{bad} must be rejected by the serde codec"
            );
        }
        assert!(
            serde_json::from_str::<UiTextInput>(
                r#"{"text":"","max_bytes":16,"character_limitt":2}"#
            )
            .is_err(),
            "unknown fields stay rejected"
        );
    }

    #[test]
    fn character_limit_validation_bounds_and_scalar_counts() {
        let mut input = UiTextInput {
            text: "猫😊".into(),
            max_bytes: 16,
            character_limit: Some(2),
            ..Default::default()
        };
        assert!(input.valid(), "two scalars fit a limit of two");
        assert!(input.within_character_limit("猫😊"));
        assert!(!input.within_character_limit("猫😊x"));
        for limit in [0, 4097, u32::MAX] {
            input.character_limit = Some(limit);
            assert!(!input.valid(), "character_limit={limit} must be rejected");
        }
        input.character_limit = Some(1);
        assert!(!input.valid(), "two scalars exceed a limit of one");
        input.text = "猫".into();
        assert!(input.valid());
        input.character_limit = Some(4096);
        input.max_bytes = 4096;
        input.text = "a".repeat(4096);
        assert!(input.valid(), "4096 is the inclusive upper bound");
        input.character_limit = Some(4095);
        assert!(!input.valid(), "4096 scalars exceed a limit of 4095");
        input.character_limit = None;
        input.text = "a".repeat(256);
        input.max_bytes = 256;
        assert!(input.valid(), "None keeps the legacy unlimited behavior");
        // Both limits are validated independently: a value can fit the byte
        // budget and still exceed the scalar limit (and vice versa).
        input.text = "猫猫".into();
        input.max_bytes = 6;
        input.character_limit = Some(1);
        assert!(!input.valid());
        input.character_limit = Some(2);
        assert!(input.valid());
        input.max_bytes = 5;
        assert!(!input.valid(), "four bytes per scalar overflow max_bytes");
        // character_limit bounds the raw value only; the placeholder is
        // display-only and keeps its existing max_bytes validation.
        input.text = String::new();
        input.max_bytes = 16;
        input.placeholder = Some("Enter amount".into());
        input.character_limit = Some(2);
        assert!(
            input.valid(),
            "a 12-scalar placeholder is not character-limited"
        );
        input.max_bytes = 4;
        assert!(!input.valid(), "placeholder still has to fit max_bytes");
    }

    #[test]
    fn character_limit_accept_insert_filters_content_first_then_clamps_scalars() {
        let limited =
            |kind: UiTextInputContentType,
             limit: u32,
             current: &str,
             range: (usize, usize),
             value: &str| kind.accept_insert(Some(limit), current, range, value);
        // Standard: accepted scalars fill the budget left at the insertion.
        assert_eq!(
            limited(UiTextInputContentType::Standard, 2, "", (0, 0), "abc"),
            "ab"
        );
        assert_eq!(
            limited(UiTextInputContentType::Standard, 2, "a", (1, 1), "bc"),
            "b"
        );
        assert_eq!(
            limited(UiTextInputContentType::Standard, 2, "ab", (2, 2), "c"),
            "",
            "a full field accepts nothing more"
        );
        // Unicode scalars, not bytes or graphemes: emoji and CJK count once.
        assert_eq!(
            limited(UiTextInputContentType::Standard, 2, "", (0, 0), "猫😊x"),
            "猫😊"
        );
        assert_eq!(
            limited(UiTextInputContentType::Standard, 1, "", (0, 0), "e\u{301}x"),
            "e",
            "combining mark is a separate scalar"
        );
        // Content type filtering runs first: leading rejected characters never
        // consume the scalar budget.
        assert_eq!(
            limited(
                UiTextInputContentType::IntegerNumber,
                2,
                "",
                (0, 0),
                "a1b2c3"
            ),
            "12"
        );
        assert_eq!(
            limited(UiTextInputContentType::IntegerNumber, 1, "", (0, 0), "a1b2"),
            "1"
        );
        assert_eq!(
            limited(
                UiTextInputContentType::DecimalNumber,
                2,
                "",
                (0, 0),
                "a1,2b3"
            ),
            "1."
        );
        assert_eq!(
            limited(UiTextInputContentType::EmailAddress, 2, "", (0, 0), "a@b@c"),
            "a@"
        );
        // Replacing a selection credits the removed scalars back to the budget.
        assert_eq!(
            limited(UiTextInputContentType::Standard, 4, "abcd", (1, 3), "WXYZ"),
            "WX"
        );
        assert_eq!(
            limited(UiTextInputContentType::Standard, 2, "abc", (0, 3), "xyz"),
            "xy"
        );
        // Existing text is never rewritten by a filter; it only consumes budget.
        assert_eq!(
            limited(UiTextInputContentType::Alphanumeric, 3, "a1!", (3, 3), "b"),
            ""
        );
        assert_eq!(
            limited(UiTextInputContentType::Alphanumeric, 4, "a1!", (3, 3), "b"),
            "b"
        );
        // None keeps the legacy unlimited content-filter-only behavior.
        assert_eq!(
            UiTextInputContentType::Standard.accept_insert(None, "", (0, 0), "abcdef"),
            "abcdef"
        );
        assert_eq!(
            UiTextInputContentType::IntegerNumber.accept_insert(None, "", (0, 0), "a1b2"),
            "12"
        );
        // The descriptor method applies its own content type and limit.
        let input = UiTextInput {
            text: String::new(),
            max_bytes: 64,
            content_type: UiTextInputContentType::IntegerNumber,
            character_limit: Some(2),
            ..Default::default()
        };
        assert_eq!(input.accept_insert("", (0, 0), "x-3y4z"), "-3");
        assert_eq!(input.filter_insert("", (0, 0), "x-3y4z"), "-34");
    }

    #[test]
    fn line_type_serde_is_snake_case_legacy_exact_and_skips_only_default() {
        for (name, expected) in [
            ("single_line", UiTextInputLineType::SingleLine),
            ("multi_line_submit", UiTextInputLineType::MultiLineSubmit),
            ("multi_line_newline", UiTextInputLineType::MultiLineNewline),
        ] {
            let parsed: UiTextInputLineType = serde_json::from_str(&format!("\"{name}\"")).unwrap();
            assert_eq!(parsed, expected, "{name}");
            assert_eq!(
                serde_json::to_string(&expected).unwrap(),
                format!("\"{name}\"")
            );
        }
        for invalid in [
            "\"SingleLine\"",
            "\"multiLineNewline\"",
            "\"multi-line-newline\"",
            "\"multiline_newline\"",
            "\"multi_line\"",
            "1",
        ] {
            assert!(
                serde_json::from_str::<UiTextInputLineType>(invalid).is_err(),
                "{invalid} must be rejected"
            );
        }
        assert_eq!(
            UiTextInputLineType::default(),
            UiTextInputLineType::SingleLine
        );
        assert!(UiTextInputLineType::default().is_single_line());
        assert!(!UiTextInputLineType::MultiLineSubmit.is_single_line());
        assert!(UiTextInputLineType::MultiLineSubmit.is_multiline());
        assert!(UiTextInputLineType::MultiLineNewline.is_multiline());
        assert!(!UiTextInputLineType::SingleLine.is_multiline());
        assert!(
            !UiTextInputLineType::SingleLine.enter_inserts_newline()
                && !UiTextInputLineType::MultiLineSubmit.enter_inserts_newline()
                && UiTextInputLineType::MultiLineNewline.enter_inserts_newline()
        );

        let legacy: UiTextInput = serde_json::from_str(r#"{"text":"AB","max_bytes":64}"#).unwrap();
        assert_eq!(legacy.line_type, UiTextInputLineType::SingleLine);
        assert_eq!(
            serde_json::to_string(&legacy).unwrap(),
            r#"{"text":"AB","max_bytes":64}"#,
            "omitted line_type keeps the legacy JSON byte-identical"
        );
        let explicit: UiTextInput =
            serde_json::from_str(r#"{"text":"AB","max_bytes":64,"line_type":"single_line"}"#)
                .unwrap();
        assert_eq!(explicit, legacy);
        assert_eq!(
            serde_json::to_string(&explicit).unwrap(),
            r#"{"text":"AB","max_bytes":64}"#,
            "explicit single_line normalizes back to the legacy shape"
        );
        let multiline: UiTextInput = serde_json::from_str(
            r#"{"text":"a\nb","max_bytes":64,"line_type":"multi_line_newline"}"#,
        )
        .unwrap();
        assert_eq!(multiline.line_type, UiTextInputLineType::MultiLineNewline);
        assert!(multiline.valid());
        assert!(multiline.is_multiline());
        assert!(multiline.enter_inserts_newline());
        assert_eq!(
            serde_json::to_value(&multiline).unwrap()["line_type"],
            serde_json::json!("multi_line_newline")
        );
        let back: UiTextInput =
            serde_json::from_value(serde_json::to_value(&multiline).unwrap()).unwrap();
        assert_eq!(back, multiline);
        let submit: UiTextInput = serde_json::from_str(
            r#"{"text":"a\nb","max_bytes":64,"line_type":"multi_line_submit"}"#,
        )
        .unwrap();
        assert!(submit.valid() && submit.is_multiline());
        assert!(!submit.enter_inserts_newline());
        assert!(
            serde_json::from_str::<UiTextInput>(
                r#"{"text":"","max_bytes":8,"line_type":"MultiLineNewline"}"#
            )
            .is_err(),
            "unknown line_type variants must fail deserialization"
        );
        assert!(
            serde_json::from_str::<UiTextInput>(
                r#"{"text":"","max_bytes":8,"lineType":"multi_line_newline"}"#
            )
            .is_err(),
            "unknown fields stay rejected"
        );
    }

    #[test]
    fn validation_allows_newline_only_for_multiline_text_and_placeholder() {
        let mut input = UiTextInput {
            text: "a\nb".into(),
            max_bytes: 16,
            ..Default::default()
        };
        assert!(!input.valid(), "single-line rejects newline as before");
        for line_type in [
            UiTextInputLineType::MultiLineSubmit,
            UiTextInputLineType::MultiLineNewline,
        ] {
            input.line_type = line_type;
            input.text = "a\nb".into();
            input.max_bytes = 16;
            assert!(input.valid(), "{line_type:?} accepts a newline in text");
            input.max_bytes = 3;
            assert!(input.valid(), "three bytes fit a three-byte max_bytes");
            input.max_bytes = 2;
            assert!(!input.valid(), "max_bytes still counts newline bytes");
            input.max_bytes = 16;
            for control in ['\r', '\t', '\0', '\u{1b}'] {
                input.text = format!("a{control}b");
                assert!(!input.valid(), "{control:?} stays rejected in text");
                input.text = "ab".into();
                input.placeholder = Some(format!("x{control}y"));
                assert!(
                    !input.valid(),
                    "{control:?} stays rejected in the placeholder"
                );
                input.placeholder = None;
            }
            input.text = "ab".into();
            input.placeholder = Some("one\ntwo".into());
            assert!(input.valid(), "multiline placeholder accepts newline");
            input.placeholder = Some("x".repeat(17));
            assert!(!input.valid(), "placeholder max_bytes unchanged");
            input.placeholder = None;
        }
        let single = UiTextInput {
            placeholder: Some("a\nb".into()),
            ..Default::default()
        };
        assert!(
            !single.valid(),
            "single-line placeholder still rejects newline"
        );
        let multiline = UiTextInput {
            text: "\n\n".into(),
            max_bytes: 16,
            line_type: UiTextInputLineType::MultiLineNewline,
            ..Default::default()
        };
        assert!(multiline.valid(), "empty rows are legal multiline text");
    }

    #[test]
    fn newline_counts_as_one_scalar_for_limit_masks_and_max_bytes() {
        let mut input = UiTextInput {
            text: "a\nb".into(),
            max_bytes: 16,
            character_limit: Some(3),
            line_type: UiTextInputLineType::MultiLineNewline,
            ..Default::default()
        };
        assert!(input.valid(), "newline is one Unicode scalar");
        assert!(input.within_character_limit("a\nb"));
        assert!(!input.within_character_limit("a\nbc"));
        for limit in [1, 2] {
            input.character_limit = Some(limit);
            assert!(!input.valid(), "limit {limit} is below the scalar count");
        }
        input.character_limit = Some(3);
        assert_eq!(input.accept_insert("a", (1, 1), "\nbc"), "\nb");
        assert_eq!(input.accept_insert("a", (1, 1), "\n"), "\n");
        assert_eq!(input.accept_insert("a\nb", (3, 3), "c"), "");
        assert_eq!(input.accept_insert("", (0, 0), "a\nb\nc"), "a\nb");
        assert_eq!(
            UiTextInputContentType::Password.display_text("a\nb"),
            "***",
            "password masks exactly one scalar per newline"
        );
        assert_eq!(
            UiTextInputContentType::Standard.display_text("a\nb"),
            "a\nb"
        );
        let password = UiTextInput {
            text: "a\nb".into(),
            max_bytes: 16,
            content_type: UiTextInputContentType::Password,
            line_type: UiTextInputLineType::MultiLineNewline,
            ..Default::default()
        };
        assert!(password.valid(), "authored password text keeps its newline");
        assert!(password.masks_text());
        assert_eq!(password.text.chars().count(), 3);
        // A newline occupies one UTF-8 byte and one character but every byte
        // still counts against max_bytes.
        let mut bytes = UiTextInput {
            text: "a\nb".into(),
            max_bytes: 3,
            line_type: UiTextInputLineType::MultiLineNewline,
            ..Default::default()
        };
        assert!(bytes.valid());
        bytes.max_bytes = 2;
        assert!(!bytes.valid());
    }

    #[test]
    fn newline_input_is_accepted_for_multiline_standard_only_and_limit_clamps_it() {
        for line_type in [
            UiTextInputLineType::MultiLineSubmit,
            UiTextInputLineType::MultiLineNewline,
        ] {
            let standard = UiTextInput {
                line_type,
                ..Default::default()
            };
            assert_eq!(standard.filter_insert("", (0, 0), "a\nb"), "a\nb");
            assert_eq!(standard.accept_insert("", (0, 0), "a\nb"), "a\nb");
        }
        // Legacy single-line content filters are unchanged; the runtime
        // rejects control characters before they run.
        let single = UiTextInput::default();
        assert_eq!(single.filter_insert("", (0, 0), "a\nb"), "a\nb");
        assert_eq!(single.accept_insert("", (0, 0), "a\nb"), "a\nb");

        let expected = [
            (UiTextInputContentType::Password, "ab"),
            (UiTextInputContentType::IntegerNumber, "12"),
            (UiTextInputContentType::DecimalNumber, "12"),
            (UiTextInputContentType::Alphanumeric, "ab"),
            (UiTextInputContentType::Name, "ab"),
            (UiTextInputContentType::EmailAddress, "a@b"),
        ];
        let values = [
            (UiTextInputContentType::Password, "a\nb"),
            (UiTextInputContentType::IntegerNumber, "1\n2"),
            (UiTextInputContentType::DecimalNumber, "1\n2"),
            (UiTextInputContentType::Alphanumeric, "a\nb"),
            (UiTextInputContentType::Name, "a\nb"),
            (UiTextInputContentType::EmailAddress, "a\n@b"),
        ];
        for ((kind, value), (_, expected)) in values.into_iter().zip(expected) {
            let input = UiTextInput {
                content_type: kind,
                line_type: UiTextInputLineType::MultiLineNewline,
                ..Default::default()
            };
            assert_eq!(input.filter_insert("", (0, 0), value), expected, "{kind:?}");
            assert!(!input.filter_insert("", (0, 0), value).contains('\n'));
        }

        let limited = UiTextInput {
            line_type: UiTextInputLineType::MultiLineNewline,
            character_limit: Some(2),
            ..Default::default()
        };
        assert_eq!(limited.accept_insert("", (0, 0), "a\nbc"), "a\n");
        assert_eq!(limited.accept_insert("", (0, 0), "\nabc"), "\na");
        assert_eq!(limited.accept_insert("a", (1, 1), "\nbc"), "\n");
        let limited_int = UiTextInput {
            content_type: UiTextInputContentType::IntegerNumber,
            line_type: UiTextInputLineType::MultiLineNewline,
            character_limit: Some(1),
            ..Default::default()
        };
        assert_eq!(limited_int.accept_insert("", (0, 0), "a\n1b2"), "1");
        assert_eq!(
            limited_int.accept_insert("", (0, 0), "\n\n"),
            "",
            "no accepted scalar means the edit is a silent no-op"
        );
    }
}
