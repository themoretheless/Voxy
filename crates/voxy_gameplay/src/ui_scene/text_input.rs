//! Editable UI text input descriptor with placeholder and read-only state.

use super::*;

/// Default tint for a placeholder shown by an empty, unfocused text field.
pub const DEFAULT_UI_TEXT_INPUT_PLACEHOLDER_COLOR: [f32; 4] = [0.6, 0.6, 0.6, 0.8];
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

/// Editable text attached to a UI element. The component is the authored
/// initial value; `SceneUiRuntime` owns cursor/selection state.
///
/// `placeholder` is display-only: it is painted with `placeholder_color`
/// while the runtime value is empty and the field is not focused, and is
/// never part of the runtime value or a `UiTextEvent`. `read_only` blocks
/// every runtime edit path while keeping focus, caret movement, selection and
/// copy usable. The legacy shape (`{"text": ..., "max_bytes": ...}`)
/// serializes unchanged because new default fields are skipped.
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
}

impl Default for UiTextInput {
    fn default() -> Self {
        Self {
            text: String::new(),
            max_bytes: 256,
            placeholder: None,
            read_only: false,
            placeholder_color: DEFAULT_UI_TEXT_INPUT_PLACEHOLDER_COLOR,
        }
    }
}

impl UiTextInput {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.max_bytes > 0
            && self.max_bytes <= 4096
            && self.text.len() <= self.max_bytes
            && !self.text.chars().any(char::is_control)
            && self.placeholder.as_ref().is_none_or(|placeholder| {
                placeholder.len() <= self.max_bytes && !placeholder.chars().any(char::is_control)
            })
            && color_valid(self.placeholder_color)
    }
}
