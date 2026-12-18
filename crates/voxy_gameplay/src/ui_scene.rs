//! Saved screen-space UI and owned layout. Scene transforms remain 3D-owned;
//! normalized UI rectangles compose through the nearest UI ancestor instead.
use crate::GameplayError;
use crate::{UiLayoutAlign, UiLayoutChild, UiLayoutDirection, UiLayoutGroup, UiLayoutJustify};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use voxy_scene::{NodeId, SceneGraph};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiText {
    pub font: String,
    pub content: String,
    pub size: f32,
    pub color: [f32; 4],
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiElement {
    pub origin: [f32; 2],
    pub size: [f32; 2],
    pub color: [f32; 4],
    pub layer: i16,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<UiText>,
}
fn color_valid(color: [f32; 4]) -> bool {
    color
        .iter()
        .all(|value| value.is_finite() && (0.0..=1.0).contains(value))
}
fn default_control_max() -> f32 {
    1.0
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiControlKind {
    Checkbox,
    RadioButton,
    Slider,
    ProgressBar,
    Dropdown,
    /// Always-visible option bar; authored with `UiDropdown { open: true }`
    /// and child `UiDropdownOption` elements.
    TabBar,
}

/// Interactive value state attached to a [`UiElement`] node.
///
/// A checkbox owns `checked`; a slider owns `value` inside `[min, max]` with an
/// optional quantization step. The element still supplies the visual rect,
/// layer, action and optional label.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiControl {
    pub kind: UiControlKind,
    #[serde(default)]
    pub value: f32,
    #[serde(default)]
    pub checked: bool,
    #[serde(default)]
    pub min: f32,
    #[serde(default = "default_control_max")]
    pub max: f32,
    #[serde(default)]
    pub step: f32,
    /// Radio group key; controls in one group are mutually exclusive.
    #[serde(default)]
    pub group: u32,
}

impl UiControl {
    #[must_use]
    pub fn checkbox(checked: bool) -> Self {
        Self {
            kind: UiControlKind::Checkbox,
            value: if checked { 1.0 } else { 0.0 },
            checked,
            min: 0.0,
            max: 1.0,
            step: 0.0,
            group: 0,
        }
    }

    /// Mutually exclusive radio button.
    /// # Errors
    /// Rejects group keys above 1024.
    pub fn radio(group: u32, checked: bool) -> Result<Self, GameplayError> {
        if group > 1024 {
            return Err("invalid game.ui-control.v1 descriptor".into());
        }
        Ok(Self {
            kind: UiControlKind::RadioButton,
            value: if checked { 1.0 } else { 0.0 },
            checked,
            min: 0.0,
            max: 1.0,
            step: 0.0,
            group,
        })
    }

    /// Read-only progress value in `[0, 1]`.
    /// # Errors
    /// Rejects nonfinite or out-of-range values.
    pub fn progress(value: f32) -> Result<Self, GameplayError> {
        let control = Self {
            kind: UiControlKind::ProgressBar,
            value,
            checked: false,
            min: 0.0,
            max: 1.0,
            step: 0.0,
            group: 0,
        };
        if control.valid() {
            Ok(control)
        } else {
            Err("invalid game.ui-control.v1 descriptor".into())
        }
    }

    /// Compact option selector. `selected` is a zero-based option index and
    /// `option_count` includes every selectable entry.
    /// # Errors
    /// Rejects an empty/oversized option set or an out-of-range selection.
    pub fn dropdown(selected: usize, option_count: usize) -> Result<Self, GameplayError> {
        if option_count == 0 || option_count > 64 || selected >= option_count {
            return Err("invalid game.ui-control.v1 descriptor".into());
        }
        let control = Self {
            kind: UiControlKind::Dropdown,
            value: selected as f32,
            checked: false,
            min: 0.0,
            max: (option_count - 1) as f32,
            step: 1.0,
            group: 0,
        };
        if control.valid() {
            Ok(control)
        } else {
            Err("invalid game.ui-control.v1 descriptor".into())
        }
    }

    /// Always-visible tab bar. `selected` is the zero-based option index.
    /// # Errors
    /// Rejects an empty/oversized tab set or an out-of-range selection.
    pub fn tab_bar(selected: usize, option_count: usize) -> Result<Self, GameplayError> {
        if option_count == 0 || option_count > 64 || selected >= option_count {
            return Err("invalid game.ui-control.v1 descriptor".into());
        }
        let control = Self {
            kind: UiControlKind::TabBar,
            value: selected as f32,
            checked: false,
            min: 0.0,
            max: (option_count - 1) as f32,
            step: 1.0,
            group: 0,
        };
        if control.valid() {
            Ok(control)
        } else {
            Err("invalid game.ui-control.v1 descriptor".into())
        }
    }

    /// # Errors
    /// Rejects nonfinite/inverted ranges, negative steps or an out-of-range value.
    pub fn slider(value: f32, min: f32, max: f32, step: f32) -> Result<Self, GameplayError> {
        let control = Self {
            kind: UiControlKind::Slider,
            value,
            checked: false,
            min,
            max,
            step,
            group: 0,
        };
        if control.valid() {
            Ok(control)
        } else {
            Err("invalid game.ui-control.v1 descriptor".into())
        }
    }

    #[must_use]
    pub fn valid(&self) -> bool {
        if !self.value.is_finite()
            || !self.min.is_finite()
            || !self.max.is_finite()
            || !self.step.is_finite()
            || self.step < 0.0
        {
            return false;
        }
        match self.kind {
            UiControlKind::Checkbox | UiControlKind::RadioButton => true,
            UiControlKind::Slider | UiControlKind::ProgressBar => {
                self.min < self.max
                    && (self.min..=self.max).contains(&self.value)
                    && self.step <= self.max - self.min
            }
            UiControlKind::Dropdown | UiControlKind::TabBar => {
                self.min == 0.0
                    && self.max >= 0.0
                    && self.step == 1.0
                    && self.value.fract() == 0.0
                    && (self.min..=self.max).contains(&self.value)
            }
        }
    }
}

impl UiElement {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.origin
            .iter()
            .all(|x| x.is_finite() && (-2.0..=2.0).contains(x))
            && self
                .size
                .iter()
                .all(|x| x.is_finite() && *x > 0.0 && *x <= 2.0)
            && color_valid(self.color)
            && self.action.as_ref().is_none_or(|action| {
                !action.is_empty() && action.len() <= 128 && !action.chars().any(char::is_control)
            })
            && self.text.as_ref().is_none_or(|text| {
                !text.font.is_empty()
                    && text.font.len() <= 1024
                    && !text.font.chars().any(char::is_control)
                    && text.content.len() <= 4096
                    && !text.content.chars().any(char::is_control)
                    && text.size.is_finite()
                    && (1.0..=128.0).contains(&text.size)
                    && color_valid(text.color)
            })
    }
}

mod overlay;
pub use overlay::{append_focus_ring, control_overlay_rects};
pub mod button_style;
pub use button_style::{UI_BUTTON_TRANSITION_SCHEMA, UiButtonTransition, UiButtonVisualState};
mod image;
#[allow(unused_imports)]
pub use image::{
    MAX_UI_IMAGE_ASPECT_RATIO, MAX_UI_IMAGE_BORDER, MAX_UI_IMAGE_PATCHES,
    MAX_UI_IMAGE_SOURCE_DIMENSION, MAX_UI_IMAGE_TEXTURE_KEY_BYTES, MAX_UI_IMAGE_TILE,
    MIN_UI_IMAGE_ASPECT_RATIO, MIN_UI_IMAGE_TILE, UI_IMAGE_SCHEMA, UiImage, UiImageAspectFit,
    UiImageFillMethod, UiImageMode, UiImagePatch, ui_image_patches,
};
pub(crate) mod sprite;
#[allow(unused_imports)]
pub use sprite::{
    MAX_UI_SPRITE_NAME_BYTES, MAX_UI_SPRITE_PIXELS_PER_UNIT, MAX_UI_SPRITES,
    UI_SPRITE_IMAGE_SCHEMA, UI_SPRITE_SCHEMA, UiSpriteElement, UiSpriteImage,
};
pub(crate) mod sprite_transition;
pub use sprite_transition::{UI_SPRITE_TRANSITION_SCHEMA, UiSpriteTransition};
mod rich_text;
mod text_effects;
pub use rich_text::{
    ParsedUiRichText, UI_RICH_TEXT_BOLD_OFFSET, UI_RICH_TEXT_MAX_THICKNESS,
    UI_RICH_TEXT_MIN_THICKNESS, UI_RICH_TEXT_MIN_UNDERLINE_OFFSET, UI_RICH_TEXT_SCHEMA,
    UI_RICH_TEXT_THICKNESS_RATIO, UI_RICH_TEXT_UNDERLINE_RATIO, UiRichText, UiRichTextDecoration,
    UiRichTextDecorationKind, UiRichTextSpan, UiRichTextStyle, parse_ui_rich_text,
    rich_text_spans_valid, rich_text_tag_len, rich_text_valid, ui_rich_text_thickness,
    ui_rich_text_underline_offset,
};
mod scroll;
mod text_input;
mod text_spacing;
pub use scroll::{UI_SCROLL_DEFAULT_DECELERATION_RATE, UI_SCROLL_MAX_OVERSCROLL, UiScroll};
pub use text_effects::{
    MAX_UI_TEXT_OUTLINE_DISTANCE, MAX_UI_TEXT_SHADOW_OFFSET, MIN_UI_TEXT_OUTLINE_DISTANCE,
    UI_TEXT_OUTLINE_DIRECTIONS, UI_TEXT_OUTLINE_SCHEMA, UI_TEXT_SHADOW_SCHEMA, UiTextEffectPass,
    UiTextOutline, UiTextShadow,
};
pub use text_input::{
    DEFAULT_UI_TEXT_INPUT_PLACEHOLDER_COLOR, UI_TEXT_INPUT_PASSWORD_MASK, UiTextInput,
    UiTextInputContentType,
};
pub use text_spacing::{
    MAX_UI_TEXT_CHARACTER_SPACING, MAX_UI_TEXT_LINE_SPACING, MIN_UI_TEXT_CHARACTER_SPACING,
    MIN_UI_TEXT_LINE_SPACING, UI_TEXT_SPACING_SCHEMA, UiTextSpacing,
};

/// Authored popup selector. Option labels live in this descriptor; option
/// nodes are regular child `UiElement` nodes carrying [`UiDropdownOption`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiDropdown {
    pub options: Vec<String>,
    #[serde(default)]
    pub open: bool,
}

impl UiDropdown {
    #[must_use]
    pub fn valid(&self) -> bool {
        !self.options.is_empty()
            && self.options.len() <= 64
            && self
                .options
                .iter()
                .all(|label| label.len() <= 128 && !label.chars().any(char::is_control))
    }
}

/// Child option of an open [`UiDropdown`]. The child must be a direct child of
/// the dropdown's element node; extraction hides it while the dropdown is closed.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiDropdownOption {
    pub index: usize,
}

/// Page content controlled by a parent [`UiControlKind::TabBar`]. The node and
/// its descendants are extracted only while `index` matches the bar value.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiTabPage {
    pub index: u32,
}

impl UiTabPage {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.index < 64
    }
}

impl UiDropdownOption {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.index < 64
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiRole {
    Panel,
    Button,
    Checkbox,
    RadioButton,
    Slider,
    ProgressBar,
    Dropdown,
    TabBar,
    Text,
    TextInput,
    Tab,
    Image,
}

/// Platform-neutral accessibility semantics attached to a UI element.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiAccessibility {
    pub role: UiRole,
    pub label: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub hidden: bool,
}

impl UiAccessibility {
    #[must_use]
    pub fn valid(&self) -> bool {
        !self.label.is_empty()
            && self.label.len() <= 256
            && self.description.len() <= 1024
            && !self.label.chars().any(char::is_control)
            && !self.description.chars().any(char::is_control)
    }
}

/// Horizontal alignment for one authored text block.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiTextAlign {
    #[default]
    Start,
    Center,
    End,
}

/// Vertical alignment for one authored text block.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiTextVAlign {
    #[default]
    Top,
    Center,
    Bottom,
}

/// Optional horizontal/vertical text alignment attached to a UI element.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiTextAlignment {
    #[serde(default)]
    pub align: UiTextAlign,
    #[serde(default)]
    pub vertical: UiTextVAlign,
}

/// Optional type scale for normalized game HUDs. The smaller viewport ratio
/// preserves legibility in both axes without stretching glyphs. Omitting the
/// component keeps the existing physical pixel-size contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiTextScale {
    pub reference: [u16; 2],
}

/// Hover tooltip text attached to an authored UI element.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiTooltip {
    pub text: String,
    #[serde(default = "default_tooltip_font")]
    pub font: String,
    #[serde(default = "default_tooltip_delay")]
    pub delay: f32,
}

fn default_tooltip_font() -> String {
    "interface".into()
}
fn default_tooltip_delay() -> f32 {
    0.5
}

impl UiTooltip {
    #[must_use]
    pub fn valid(&self) -> bool {
        !self.text.is_empty()
            && self.text.len() <= 256
            && !self.text.chars().any(char::is_control)
            && !self.font.is_empty()
            && self.font.len() <= 64
            && !self.font.chars().any(char::is_control)
            && self.delay.is_finite()
            && (0.0..=10.0).contains(&self.delay)
    }
}

/// Resolved hover tooltip from the runtime.
#[derive(Clone, Debug, PartialEq)]
pub struct UiTooltipView {
    pub owner: NodeId,
    pub text: String,
    pub font: String,
    pub anchor: [f32; 4],
}

/// One visible accessibility node in painter order.
#[derive(Clone, Debug, PartialEq)]
pub struct UiAccessibilityNode {
    pub owner: NodeId,
    pub role: UiRole,
    pub label: String,
    pub description: String,
    pub rect: [f32; 4],
    pub clip: Option<[f32; 4]>,
    pub enabled: bool,
    /// Checkbox/radio state, when the node has a toggle control.
    pub checked: Option<bool>,
    /// Numeric value/range for slider, progress, dropdown and tab-bar controls.
    pub value: Option<f32>,
    pub min_value: Option<f32>,
    pub max_value: Option<f32>,
    pub step: Option<f32>,
    /// Current text value for editable text roles.
    pub text_content: Option<String>,
    /// Whether this node owns a `UiScroll` container.
    pub scrollable: bool,
    /// Authored scroll offset for scrollable nodes.
    pub scroll_offset: Option<[f32; 2]>,
    /// Selected state for tab nodes.
    pub selected: Option<bool>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct UiElementSnapshot {
    pub owner: NodeId,
    pub descriptor: UiElement,
    /// Optional raster image drawn inside the element rectangle, above the
    /// element color and below its text. A `UiSpriteImage` is resolved into a
    /// snapshot `UiImage` here without mutating the authored scene.
    pub image: Option<UiImage>,
    /// Optional checkbox/slider descriptor attached to the same node.
    pub control: Option<UiControl>,
    /// Current runtime value `(value, checked)`, when the owner is a control.
    pub control_state: Option<(f32, bool)>,
    /// Optional accessibility semantics attached to the same node.
    pub accessibility: Option<UiAccessibility>,
    /// Optional editable-text descriptor attached to the same node.
    pub text_input: Option<UiTextInput>,
    /// True when the host must paint the placeholder instead of the empty
    /// runtime value: the field is unfocused, its text is empty and its
    /// descriptor has a non-empty placeholder. Extraction always yields
    /// `false`; `SceneUiRuntime::snapshot_with_text` derives it.
    pub text_input_placeholder_active: bool,
    /// Optional Unity-style text shadow; its alpha already includes the effective
    /// `UiCanvasGroup` multiplier. `None` when no `game.ui-text-shadow.v1` exists.
    pub text_shadow: Option<UiTextShadow>,
    /// Optional Unity-style text outline; its alpha already includes the effective
    /// `UiCanvasGroup` multiplier. `None` when no `game.ui-text-outline.v1` exists.
    pub text_outline: Option<UiTextOutline>,
    /// Optional Unity-style line and character spacing attached to this
    /// element's text; `None` when no `game.ui-text-spacing.v1` exists.
    pub text_spacing: Option<UiTextSpacing>,
    /// Optional sorted non-overlapping rich-text spans over
    /// `descriptor.text.content` (optional colour override + underline/
    /// strikethrough/bold flags) parsed from `game.ui-rich-text.v1`; `None`
    /// when the component is absent.
    pub rich_text: Option<Box<[UiRichTextSpan]>>,
    /// Horizontal alignment for this element's text.
    pub text_align: UiTextAlign,
    /// Vertical alignment for this element's text.
    pub text_valign: UiTextVAlign,
    /// Logical viewport pixels, before clipping, used for text placement.
    pub rect: [f32; 4],
    /// Visible intersection with every UI ancestor and the viewport.
    pub clip: Option<[f32; 4]>,
    /// Authored scroll offset of this element's content (zero for normal nodes).
    pub scroll: [f32; 2],
    /// Authored content zoom of this scroll container (one for normal nodes).
    pub zoom: f32,
    /// Whether this element owns a `UiScroll` container.
    pub scrollable: bool,
    pub enabled: bool,
    /// Effective `UiCanvasGroup` alpha multiplier applied to this snapshot's
    /// `descriptor.color`, text color, text shadow/outline colors and image
    /// tint (one when unaffected).
    pub group_alpha: f32,
    /// Effective `UiCanvasGroup` interactability: `false` removes this element
    /// from UI input dispatch while its visuals and state remain.
    pub interactable: bool,
    /// Effective `UiCanvasGroup` raycast blocking: `false` omits this element
    /// from pointer hit regions so pointer events pass through to elements
    /// painted beneath.
    pub blocks_raycasts: bool,
    /// Selected state for dropdown/tab-bar option elements.
    pub selected: Option<bool>,
}
impl UiElementSnapshot {
    /// Whether this element accepts UI input: authored/inherited `enabled` and
    /// every affecting `UiCanvasGroup` is interactable.
    #[must_use]
    pub fn interactive(&self) -> bool {
        self.enabled && self.interactable
    }

    /// Whether pointer hit testing may target this element. A raycast-blocked
    /// CanvasGroup subtree is skipped by the pointer router so the element
    /// beneath receives the press.
    #[must_use]
    pub fn raycast_target(&self) -> bool {
        self.interactive() && self.blocks_raycasts
    }

    fn labelled_toggle(&self) -> bool {
        self.control
            .is_some_and(|c| matches!(c.kind, UiControlKind::Checkbox | UiControlKind::RadioButton))
            && self
                .descriptor
                .text
                .as_ref()
                .is_some_and(|text| !text.content.is_empty())
    }

    /// Keep the authored hit area while separating a toggle from its caption.
    /// Both hosts also use this split when clipping the glyphs.
    #[must_use]
    pub fn text_clip(&self) -> Option<[f32; 4]> {
        let mut clip = self.clip?;
        if self.labelled_toggle() {
            clip[2] *= Self::CAPTION_FRACTION;
        }
        Some(clip)
    }

    const CAPTION_FRACTION: f32 = 0.64;

    /// A labelled checkbox or radio button lives in a square at the trailing
    /// edge. Unlabelled controls retain the entire authored indicator region.
    #[must_use]
    pub fn indicator_clip(&self, clip: [f32; 4]) -> [f32; 4] {
        if !self.labelled_toggle() {
            return clip;
        }
        let lane = clip[2] * (1. - Self::CAPTION_FRACTION);
        let side = lane.min(clip[3]);
        [
            clip[0] + clip[2] - (lane + side) * 0.5,
            clip[1] + (clip[3] - side) * 0.5,
            side,
            side,
        ]
    }

    pub(crate) fn label_span(&self) -> (f32, f32) {
        if self.labelled_toggle()
            && let Some(clip) = self.text_clip()
        {
            return (clip[0] - self.rect[0], clip[2]);
        }
        (0., self.rect[2])
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SceneUiSnapshot {
    pub viewport: [f32; 2],
    /// Painter order: layer first, then stable scene slot order.
    pub elements: Vec<UiElementSnapshot>,
}

pub(crate) mod localization;
pub use localization::{
    SceneUiLocalizedExtras, resolve_all_scene_ui_localized_font_keys,
    resolve_all_scene_ui_localized_image_keys, resolve_scene_ui_localized_extras,
};
pub mod canvas_group;
pub use canvas_group::UiCanvasGroup;
mod semantics;

fn intersection(a: [f32; 4], b: [f32; 4]) -> Option<[f32; 4]> {
    let x = a[0].max(b[0]);
    let y = a[1].max(b[1]);
    let width = (a[0] + a[2]).min(b[0] + b[2]) - x;
    let height = (a[1] + a[3]).min(b[1] + b[3]) - y;
    (width > 0.0 && height > 0.0).then_some([x, y, width, height])
}
/// Produces bounded owned data, validating inactive descriptors as well as active
/// ones. Disabled UI ancestry propagates to controls; inactive scene ancestry
/// excludes drawing and input. UI geometry is independent of 3D transform poses.
/// # Errors
/// Rejects malformed descriptors, viewport/count/text budgets, invalid handles
/// and overflow during nested layout before returning a publication.
#[derive(Default)]
struct UiDescriptors {
    elements: HashMap<NodeId, UiElement>,
    images: HashMap<NodeId, UiImage>,
    controls: HashMap<NodeId, UiControl>,
    accessibility: HashMap<NodeId, UiAccessibility>,
    text_inputs: HashMap<NodeId, UiTextInput>,
    scrolls: HashMap<NodeId, UiScroll>,
    dropdowns: HashMap<NodeId, UiDropdown>,
    dropdown_options: HashMap<NodeId, UiDropdownOption>,
    tab_pages: HashMap<NodeId, UiTabPage>,
    layouts: HashMap<NodeId, UiLayoutGroup>,
    layout_children: HashMap<NodeId, UiLayoutChild>,
    text_alignments: HashMap<NodeId, UiTextAlignment>,
    text_spacings: HashMap<NodeId, UiTextSpacing>,
    rich_text: HashMap<NodeId, Box<[UiRichTextSpan]>>,
    canvas_groups: HashMap<NodeId, UiCanvasGroup>,
}

#[expect(
    clippy::too_many_lines,
    reason = "localization, text budgets and descriptor validation stay in one collection pass"
)]
fn collect_ui_descriptors(
    scene: &SceneGraph,
    capacity: usize,
    viewport: [f32; 2],
) -> Result<UiDescriptors, GameplayError> {
    let mut descriptors = UiDescriptors {
        canvas_groups: canvas_group::collect_canvas_groups(scene)?,
        text_spacings: text_spacing::collect(scene)?,
        ..UiDescriptors::default()
    };
    text_effects::validate(scene)?;
    rich_text::validate(scene)?;
    let mut text_bytes = 0_usize;
    let resolved_localization = localization::resolve_scene_ui_localization(scene)?;
    let sprites = sprite::collect_sprites(scene)?;
    for (owner, authored) in scene.components::<UiElement>() {
        if descriptors.elements.len() >= capacity {
            return Err("scene UI element capacity".into());
        }
        if !authored.valid() {
            return Err("invalid scene UI descriptor".into());
        }
        let mut descriptor = authored.clone();
        if let Some(localized) = resolved_localization.text.get(&owner)
            && let Some(text) = descriptor.text.as_mut()
        {
            text.content.clone_from(&localized.content);
        }
        if let Some(font) = resolved_localization.fonts.get(&owner)
            && let Some(text) = descriptor.text.as_mut()
        {
            text.font.clone_from(font);
        }
        let source_bytes = descriptor
            .text
            .as_ref()
            .map_or(0, |text| text.content.len());
        text_bytes = text_bytes
            .checked_add(source_bytes)
            .ok_or("scene UI text capacity")?;
        if text_bytes > 65536 {
            return Err("scene UI text capacity".into());
        }
        // Rich markup is parsed after localization/format; the budget above
        // counts post-localization source bytes before stripping.
        if let Some(spans) = rich_text::prepare_element(scene, owner, &mut descriptor)? {
            descriptors.rich_text.insert(owner, spans);
        }
        descriptors.elements.insert(owner, descriptor);
    }
    for (owner, tooltip) in scene.components::<UiTooltip>() {
        if !tooltip.valid() || !descriptors.elements.contains_key(&owner) {
            return Err("invalid game.ui-tooltip.v1 descriptor".into());
        }
    }
    for (owner, transition) in scene.components::<UiButtonTransition>() {
        if !transition.valid() || !descriptors.elements.contains_key(&owner) {
            return Err(format!("invalid {UI_BUTTON_TRANSITION_SCHEMA} descriptor").into());
        }
    }
    for (owner, control) in scene.components::<UiControl>() {
        if !control.valid() {
            return Err("invalid game.ui-control.v1 descriptor".into());
        }
        descriptors.controls.insert(owner, *control);
    }
    for (owner, image) in scene.components::<UiImage>() {
        if !image.valid() {
            return Err("invalid game.ui-image.v1 descriptor".into());
        }
        descriptors.images.insert(owner, image.clone());
    }
    for (owner, sprite_image) in scene.components::<UiSpriteImage>() {
        if !sprite_image.valid() {
            return Err("invalid game.ui-sprite-image.v1 descriptor".into());
        }
        if !descriptors.elements.contains_key(&owner) {
            return Err("game.ui-sprite-image.v1 requires a same-owner game.ui-element.v1".into());
        }
        let Some(sprite) = sprites.active(&sprite_image.sprite) else {
            return Err(
                "game.ui-sprite-image.v1 references an unknown or inactive game.ui-sprite.v1 sprite"
                    .into(),
            );
        };
        let authored = descriptors.images.get(&owner).cloned();
        descriptors
            .images
            .insert(owner, sprite.resolve_image(authored.as_ref()));
    }
    sprite_transition::validate_scene(scene, &sprites)?;
    // Localized textures apply after sprite resolution, so the localized key
    // wins for `texture` while the sprite UV rectangle/borders stay in effect.
    for (owner, texture) in &resolved_localization.image_textures {
        if let Some(image) = descriptors.images.get_mut(owner) {
            image.texture.clone_from(texture);
        }
    }
    for (owner, semantics) in scene.components::<UiAccessibility>() {
        if !semantics.valid() {
            return Err("invalid game.ui-accessibility.v1 descriptor".into());
        }
        let mut localized = semantics.clone();
        rich_text::localize_accessibility(
            scene,
            owner,
            &mut localized,
            &resolved_localization.text,
            &descriptors,
        )?;
        descriptors.accessibility.insert(owner, localized);
    }
    for (owner, input) in scene.components::<UiTextInput>() {
        if !input.valid() {
            return Err("invalid game.ui-text-input.v1 descriptor".into());
        }
        if let Some(placeholder) = &input.placeholder {
            text_bytes = text_bytes
                .checked_add(placeholder.len())
                .ok_or("scene UI text capacity")?;
            if text_bytes > 65536 {
                return Err("scene UI text capacity".into());
            }
        }
        descriptors.text_inputs.insert(owner, input.clone());
    }
    crate::ui_input_hints::validate(
        scene,
        &descriptors.elements,
        &descriptors.text_inputs,
        text_bytes,
    )?;
    for (owner, scroll) in scene.components::<UiScroll>() {
        if !scroll.valid() {
            return Err("invalid game.ui-scroll.v1 descriptor".into());
        }
        descriptors.scrolls.insert(owner, *scroll);
    }
    for (owner, dropdown) in scene.components::<UiDropdown>() {
        if !dropdown.valid() {
            return Err("invalid game.ui-dropdown.v1 descriptor".into());
        }
        descriptors.dropdowns.insert(owner, dropdown.clone());
    }
    for (owner, option) in scene.components::<UiDropdownOption>() {
        if !option.valid() {
            return Err("invalid game.ui-dropdown-option.v1 descriptor".into());
        }
        descriptors.dropdown_options.insert(owner, *option);
    }
    for (owner, page) in scene.components::<UiTabPage>() {
        if !page.valid() {
            return Err("invalid game.ui-tab-page.v1 descriptor".into());
        }
        descriptors.tab_pages.insert(owner, *page);
    }
    for (owner, group) in scene.components::<UiLayoutGroup>() {
        if !group.valid() {
            return Err("invalid game.ui-layout-group.v1 descriptor".into());
        }
        descriptors.layouts.insert(owner, *group);
    }
    for (owner, child) in scene.components::<UiLayoutChild>() {
        if !child.valid() {
            return Err("invalid game.ui-layout-child.v1 descriptor".into());
        }
        descriptors.layout_children.insert(owner, *child);
    }
    apply_text_layout(scene, viewport, &mut descriptors)?;
    Ok(descriptors)
}

fn apply_text_layout(
    scene: &SceneGraph,
    viewport: [f32; 2],
    descriptors: &mut UiDescriptors,
) -> Result<(), GameplayError> {
    for (owner, alignment) in scene.components::<UiTextAlignment>() {
        descriptors.text_alignments.insert(owner, *alignment);
    }
    for (owner, scale) in scene.components::<UiTextScale>() {
        let [w, h] = scale.reference;
        if !(1..=16384).contains(&w) || !(1..=16384).contains(&h) {
            return Err("invalid UI text reference viewport".into());
        }
        let text = descriptors
            .elements
            .get_mut(&owner)
            .and_then(|e| e.text.as_mut())
            .ok_or("UI text scale requires a text element")?;
        let factor = (viewport[0] / f32::from(w)).min(viewport[1] / f32::from(h));
        text.size = (text.size * factor).clamp(1.0, 128.0);
    }
    Ok(())
}

fn selected_option(
    scene: &SceneGraph,
    descriptors: &UiDescriptors,
    owner: NodeId,
) -> Result<Option<bool>, GameplayError> {
    let Some(option) = descriptors.dropdown_options.get(&owner) else {
        return Ok(None);
    };
    let parent = scene
        .parent(owner)?
        .ok_or("dropdown option must be a child of a dropdown")?;
    Ok(descriptors
        .controls
        .get(&parent)
        .filter(|control| {
            matches!(
                control.kind,
                UiControlKind::Dropdown | UiControlKind::TabBar
            )
        })
        .map(|control| usize::try_from(control.value.round() as i64).ok() == Some(option.index)))
}

fn tab_page_hidden(
    scene: &SceneGraph,
    descriptors: &UiDescriptors,
    owner: NodeId,
) -> Result<bool, GameplayError> {
    let mut current = Some(owner);
    while let Some(node) = current {
        if let Some(page) = descriptors.tab_pages.get(&node) {
            let parent = scene
                .parent(node)?
                .ok_or("UI tab page must be a child of a tab bar")?;
            let Some(control) = descriptors.controls.get(&parent) else {
                return Err("UI tab page parent has no control".into());
            };
            if control.kind != UiControlKind::TabBar
                || i64::from(page.index) != control.value.round() as i64
            {
                return Ok(true);
            }
        }
        current = scene.parent(node)?;
    }
    Ok(false)
}

fn flex_wrap_row(
    descriptors: &mut UiDescriptors,
    items: &[(voxy_scene::NodeId, f32)],
    axis: usize,
    available: f32,
    spacing: f32,
) {
    if items.is_empty() {
        return;
    }
    let grow: Vec<f32> = items
        .iter()
        .map(|(child, _)| {
            descriptors
                .layout_children
                .get(child)
                .map_or(0.0, |child| child.grow)
        })
        .collect();
    let grow_sum: f32 = grow.iter().sum();
    let sizes: Vec<f32> = items
        .iter()
        .map(|(child, _)| {
            descriptors
                .elements
                .get(child)
                .map_or(0.0, |element| element.size[axis])
        })
        .collect();
    let fixed: f32 = sizes.iter().sum::<f32>() + spacing * items.len().saturating_sub(1) as f32;
    if grow_sum > 0.0 && fixed < available {
        let extra = (available - fixed) / grow_sum;
        for ((child, _), grow) in items.iter().zip(&grow) {
            if let (Some(element), true) = (descriptors.elements.get_mut(child), *grow > 0.0) {
                element.size[axis] = (element.size[axis] + grow * extra).min(2.0);
            }
        }
        return;
    }
    if fixed <= available {
        return;
    }
    let weights: Vec<f32> = items
        .iter()
        .zip(&sizes)
        .map(|((child, _), size)| {
            descriptors
                .layout_children
                .get(child)
                .map_or(1.0, |child| child.shrink)
                * size
        })
        .collect();
    let weight_sum: f32 = weights.iter().sum();
    if weight_sum <= 0.0 {
        return;
    }
    let excess = fixed - available;
    for (((child, _), weight), size) in items.iter().zip(&weights).zip(&sizes) {
        if let Some(element) = descriptors.elements.get_mut(child) {
            element.size[axis] = (size - excess * weight / weight_sum).max(0.01);
        }
    }
}

fn auto_size_layout(
    descriptors: &UiDescriptors,
    children: &[voxy_scene::NodeId],
    group: UiLayoutGroup,
    axis: usize,
    cross: usize,
) -> (f32, f32) {
    let padding = group.padding * 2.0;
    if !group.wrap && group.columns == 0 {
        let mut main = padding;
        let mut cross_size = 0.0_f32;
        for child in children {
            if let Some(element) = descriptors.elements.get(child) {
                main += element.size[axis];
                cross_size = cross_size.max(element.size[cross]);
            }
        }
        main += group.spacing * children.len().saturating_sub(1) as f32;
        return (
            main.clamp(0.01, 2.0),
            (cross_size + padding).clamp(0.01, 2.0),
        );
    }
    let limit = (2.0 - padding).max(0.01);
    let mut row_main = 0.0_f32;
    let mut row_cross = 0.0_f32;
    let mut max_main = 0.0_f32;
    let mut rows_cross = 0.0_f32;
    let mut count = 0_usize;
    for child in children {
        let Some(element) = descriptors.elements.get(child) else {
            continue;
        };
        let main = element.size[axis];
        let cross_size = element.size[cross];
        let grid_break = group.columns > 0 && count >= group.columns as usize;
        let width_break = group.columns == 0
            && count > 0
            && row_main + group.spacing + main > limit + f32::EPSILON;
        if grid_break || width_break {
            max_main = max_main.max(row_main);
            rows_cross += row_cross + group.spacing;
            row_main = 0.0;
            row_cross = 0.0;
            count = 0;
        }
        if count > 0 {
            row_main += group.spacing;
        }
        row_main += main;
        row_cross = row_cross.max(cross_size);
        count += 1;
    }
    max_main = max_main.max(row_main);
    rows_cross += row_cross;
    (
        (max_main + padding).clamp(0.01, 2.0),
        (rows_cross + padding).clamp(0.01, 2.0),
    )
}

#[expect(
    clippy::too_many_lines,
    reason = "normalized group layout keeps one ordered sizing pass"
)]
fn apply_layout_groups(
    scene: &SceneGraph,
    descriptors: &mut UiDescriptors,
) -> Result<(), GameplayError> {
    if descriptors.layouts.is_empty() {
        return Ok(());
    }
    let parents: Vec<(voxy_scene::NodeId, Option<voxy_scene::NodeId>)> = scene
        .nodes()
        .map(|(owner, _, parent)| (owner, parent))
        .collect();
    let mut groups: Vec<(usize, voxy_scene::NodeId)> = descriptors
        .layouts
        .keys()
        .map(|owner| {
            let mut depth = 0;
            let mut current = Some(*owner);
            while let Some(parent) = current.and_then(|node| {
                parents
                    .iter()
                    .find_map(|(candidate, parent)| (*candidate == node).then_some(*parent))
                    .flatten()
            }) {
                depth += 1;
                current = Some(parent);
                if depth > 64 {
                    break;
                }
            }
            (depth, *owner)
        })
        .collect();
    // Deepest groups size themselves first so a parent auto-size sees its
    // child group's final content size in the same extraction pass.
    groups.sort_by_key(|(depth, _)| std::cmp::Reverse(*depth));
    for (_, owner) in groups {
        let group = descriptors.layouts[&owner];
        if !descriptors.elements.contains_key(&owner) {
            return Err("UI layout group requires a UiElement".into());
        }
        let children: Vec<voxy_scene::NodeId> = parents
            .iter()
            .filter_map(|(child, parent)| (*parent == Some(owner)).then_some(*child))
            .filter(|child| descriptors.elements.contains_key(child))
            .collect();
        let axis = match group.direction {
            UiLayoutDirection::Horizontal => 0,
            UiLayoutDirection::Vertical => 1,
        };
        let cross = 1 - axis;
        if group.auto_size && !children.is_empty() {
            let (main, cross_size) = auto_size_layout(descriptors, &children, group, axis, cross);
            if let Some(element) = descriptors.elements.get_mut(&owner) {
                element.size[axis] = main;
                element.size[cross] = cross_size;
            }
        }
        let group_element = descriptors.elements[&owner].clone();
        let group_main = group_element.size[axis];
        let group_cross = group_element.size[cross];
        if group.wrap || group.columns > 0 {
            let available = (group_main - group.padding * 2.0).max(0.0);
            let mut line = 0_usize;
            let mut cursor = group.padding;
            let mut line_start = 0_usize;
            let mut line_count = 0_usize;
            let mut placed: Vec<(voxy_scene::NodeId, usize, f32)> = Vec::new();
            for (index, child) in children.iter().enumerate() {
                let Some(element) = descriptors.elements.get(child) else {
                    continue;
                };
                let size = element.size[axis];
                let grid_break = group.columns > 0 && line_count >= group.columns as usize;
                let width_break = group.columns == 0
                    && index > line_start
                    && cursor + size > available + f32::EPSILON;
                if grid_break || width_break {
                    line += 1;
                    cursor = group.padding;
                    line_start = index;
                    line_count = 0;
                }
                placed.push((*child, line, cursor));
                cursor += size + group.spacing;
                line_count += 1;
            }
            let mut row_offsets = vec![group.padding; line + 1];
            let mut row_cross = vec![0.0_f32; line + 1];
            for (child, row, _) in &placed {
                if let Some(element) = descriptors.elements.get(child) {
                    row_cross[*row] = row_cross[*row].max(element.size[cross]);
                }
            }
            for row in 1..=line {
                row_offsets[row] = row_offsets[row - 1] + row_cross[row - 1] + group.spacing;
            }
            let mut rows: std::collections::BTreeMap<usize, Vec<(voxy_scene::NodeId, f32)>> =
                std::collections::BTreeMap::new();
            for (child, row, x) in placed {
                rows.entry(row).or_default().push((child, x));
            }
            for (row, items) in &rows {
                flex_wrap_row(descriptors, items, axis, available, group.spacing);
                let count = items.len();
                let total = items.iter().fold(0.0, |total, (child, _)| {
                    descriptors
                        .elements
                        .get(child)
                        .map_or(total, |element| total + element.size[axis])
                }) + group.spacing * count.saturating_sub(1) as f32;
                let free = (available - total).max(0.0);
                let (offset, gap) = match (group.justify, count) {
                    (UiLayoutJustify::Start, _) => (0.0, group.spacing),
                    (UiLayoutJustify::Center, _) => (free * 0.5, group.spacing),
                    (UiLayoutJustify::End, _) => (free, group.spacing),
                    (UiLayoutJustify::SpaceBetween, count) if count > 1 => {
                        (0.0, group.spacing + free / (count - 1) as f32)
                    }
                    (UiLayoutJustify::SpaceAround, count) if count > 0 => (
                        free / count as f32 * 0.5,
                        group.spacing + free / count as f32,
                    ),
                    _ => (0.0, group.spacing),
                };
                let mut cursor = group.padding + offset;
                for (child, _) in items {
                    let Some(size) = descriptors
                        .elements
                        .get(child)
                        .map(|element| element.size[axis])
                    else {
                        continue;
                    };
                    if let Some(element) = descriptors.elements.get_mut(child) {
                        element.origin[axis] = cursor;
                        element.origin[cross] = match group.align {
                            UiLayoutAlign::Start => row_offsets[*row],
                            UiLayoutAlign::Center => {
                                row_offsets[*row]
                                    + (row_cross[*row] - element.size[cross]).max(0.0) * 0.5
                            }
                            UiLayoutAlign::End => {
                                (row_offsets[*row] + row_cross[*row] - element.size[cross]).max(0.0)
                            }
                            UiLayoutAlign::Stretch => {
                                element.size[cross] = row_cross[*row].max(0.01);
                                row_offsets[*row]
                            }
                        };
                    }
                    cursor += size + gap;
                }
            }
            continue;
        }
        let grow: Vec<f32> = children
            .iter()
            .map(|child| {
                descriptors
                    .layout_children
                    .get(child)
                    .map_or(0.0, |child| child.grow)
            })
            .collect();
        let grow_sum: f32 = grow.iter().sum();
        if grow_sum > 0.0 {
            let fixed: f32 = children
                .iter()
                .filter_map(|child| {
                    descriptors
                        .elements
                        .get(child)
                        .map(|element| element.size[axis])
                })
                .sum::<f32>()
                + group.spacing * (children.len().saturating_sub(1)) as f32;
            let extra = (group_main - group.padding * 2.0 - fixed).max(0.0) / grow_sum;
            for (child, grow) in children.iter().zip(&grow) {
                if let (Some(element), true) = (descriptors.elements.get_mut(child), *grow > 0.0) {
                    element.size[axis] = (element.size[axis] + grow * extra).min(2.0);
                }
            }
        }
        let available = (group_main
            - group.padding * 2.0
            - group.spacing * (children.len().saturating_sub(1)) as f32)
            .max(0.0);
        let current: Vec<f32> = children
            .iter()
            .filter_map(|child| {
                descriptors
                    .elements
                    .get(child)
                    .map(|element| element.size[axis])
            })
            .collect();
        let current_total: f32 = current.iter().sum();
        if grow_sum == 0.0 && current_total > available {
            let weights: Vec<f32> = children
                .iter()
                .zip(&current)
                .map(|(child, size)| {
                    descriptors
                        .layout_children
                        .get(child)
                        .map_or(1.0, |child| child.shrink)
                        * size
                })
                .collect();
            let weight_sum: f32 = weights.iter().sum();
            if weight_sum > 0.0 {
                let excess = current_total - available;
                for ((child, weight), size) in children.iter().zip(&weights).zip(&current) {
                    if let Some(element) = descriptors.elements.get_mut(child) {
                        let reduction = excess * weight / weight_sum;
                        element.size[axis] = (size - reduction).max(0.01);
                    }
                }
            }
        }
        let sizes: Vec<f32> = children
            .iter()
            .filter_map(|child| {
                descriptors
                    .elements
                    .get(child)
                    .map(|element| element.size[axis])
            })
            .collect();
        let total =
            sizes.iter().sum::<f32>() + group.spacing * (sizes.len().saturating_sub(1)) as f32;
        let free = (group_main - group.padding * 2.0 - total).max(0.0);
        let (mut cursor, spacing) = match (group.justify, sizes.len()) {
            (UiLayoutJustify::Start, _) => (group.padding, group.spacing),
            (UiLayoutJustify::Center, _) => (group.padding + free * 0.5, group.spacing),
            (UiLayoutJustify::End, _) => (group.padding + free, group.spacing),
            (UiLayoutJustify::SpaceBetween, count) if count > 1 => {
                (group.padding, group.spacing + free / (count - 1) as f32)
            }
            (UiLayoutJustify::SpaceAround, count) if count > 0 => (
                group.padding + free / count as f32 * 0.5,
                group.spacing + free / count as f32,
            ),
            _ => (group.padding, group.spacing),
        };
        for child in children {
            let Some(element) = descriptors.elements.get_mut(&child) else {
                continue;
            };
            element.origin[axis] = cursor;
            match group.align {
                UiLayoutAlign::Start => element.origin[cross] = group.padding,
                UiLayoutAlign::Center => {
                    element.origin[cross] = (group_cross - element.size[cross]).max(0.0) * 0.5;
                }
                UiLayoutAlign::End => {
                    element.origin[cross] =
                        (group_cross - element.size[cross] - group.padding).max(0.0);
                }
                UiLayoutAlign::Stretch => {
                    element.size[cross] = (group_cross - group.padding * 2.0).max(0.01);
                    element.origin[cross] = group.padding;
                }
            }
            cursor += element.size[axis] + spacing;
        }
    }
    Ok(())
}

#[expect(
    clippy::too_many_lines,
    reason = "snapshot extraction keeps clipping, layout and accessibility in one pass"
)]
pub fn extract_scene_ui(
    scene: &SceneGraph,
    viewport: [f32; 2],
    capacity: usize,
) -> Result<SceneUiSnapshot, GameplayError> {
    if viewport
        .iter()
        .any(|x| !x.is_finite() || *x <= 0.0 || *x > 16384.0)
    {
        return Err("invalid UI viewport".into());
    }
    let mut descriptors = collect_ui_descriptors(scene, capacity, viewport)?;
    apply_layout_groups(scene, &mut descriptors)?;
    let viewport_rect = [0.0, 0.0, viewport[0], viewport[1]];
    let mut elements = Vec::with_capacity(descriptors.elements.len());
    for (owner, _, _) in scene.nodes() {
        let Some(descriptor) = descriptors.elements.get(&owner) else {
            continue;
        };
        if !scene.active_in_hierarchy(owner)? {
            continue;
        }
        if tab_page_hidden(scene, &descriptors, owner)? {
            continue;
        }
        if descriptors.dropdown_options.contains_key(&owner) {
            let parent = scene
                .parent(owner)?
                .ok_or("dropdown option must be a child of a dropdown")?;
            if !descriptors
                .dropdowns
                .get(&parent)
                .is_some_and(|dropdown| dropdown.open)
            {
                continue;
            }
        }
        let mut chain = Vec::new();
        let mut current = Some(owner);
        while let Some(node) = current {
            if let Some(element) = descriptors.elements.get(&node) {
                chain.push((node, element));
            }
            current = scene.parent(node)?;
        }
        let mut parent_rect = viewport_rect;
        let mut parent_scroll = [0.0_f32; 2];
        let mut parent_zoom = 1.0_f32;
        let mut rect = viewport_rect;
        let mut clip = Some(viewport_rect);
        let mut enabled = true;
        for (node, element) in chain.into_iter().rev() {
            rect = [
                parent_rect[0] + element.origin[0] * parent_rect[2] * parent_zoom
                    - parent_scroll[0],
                parent_rect[1] + element.origin[1] * parent_rect[3] * parent_zoom
                    - parent_scroll[1],
                element.size[0] * parent_rect[2] * parent_zoom,
                element.size[1] * parent_rect[3] * parent_zoom,
            ];
            if rect.iter().any(|x| !x.is_finite())
                || rect[2] <= 0.0
                || rect[3] <= 0.0
                || !(rect[0] + rect[2]).is_finite()
                || !(rect[1] + rect[3]).is_finite()
            {
                return Err("scene UI layout overflow".into());
            }
            clip = clip.and_then(|parent| intersection(parent, rect));
            enabled &= element.enabled;
            parent_rect = rect;
            let scroll = descriptors.scrolls.get(&node).copied();
            parent_scroll = scroll.map_or([0.0; 2], |scroll| scroll.offset);
            parent_zoom = scroll.map_or(1.0, |scroll| scroll.zoom);
        }
        let control = descriptors.controls.get(&owner).copied();
        let selected = selected_option(scene, &descriptors, owner)?;
        let canvas =
            canvas_group::resolve_canvas_group_effect(scene, &descriptors.canvas_groups, owner)?;
        // Alpha is applied to the extracted copies only; authored descriptors
        // and the descriptors map stay untouched.
        let mut descriptor = (*descriptor).clone();
        let mut image = descriptors.images.get(&owner).cloned();
        let mut text_shadow = scene.component::<UiTextShadow>(owner)?.copied();
        let mut text_outline = scene.component::<UiTextOutline>(owner)?.copied();
        canvas_group::apply_canvas_alpha(
            &mut descriptor,
            image.as_mut(),
            text_shadow.as_mut(),
            text_outline.as_mut(),
            canvas.alpha,
        );
        elements.push(UiElementSnapshot {
            owner,
            descriptor,
            image,
            control,
            control_state: control.map(|control| (control.value, control.checked)),
            accessibility: descriptors.accessibility.get(&owner).cloned(),
            text_input: descriptors.text_inputs.get(&owner).cloned(),
            text_input_placeholder_active: false,
            text_shadow,
            text_outline,
            rich_text: descriptors.rich_text.get(&owner).cloned(),
            text_spacing: descriptors.text_spacings.get(&owner).copied(),
            text_align: descriptors
                .text_alignments
                .get(&owner)
                .map_or(UiTextAlign::Start, |alignment| alignment.align),
            text_valign: descriptors
                .text_alignments
                .get(&owner)
                .map_or(UiTextVAlign::Top, |alignment| alignment.vertical),
            rect,
            clip,
            scroll: descriptors
                .scrolls
                .get(&owner)
                .map_or([0.0; 2], |scroll| scroll.offset),
            zoom: descriptors
                .scrolls
                .get(&owner)
                .map_or(1.0, |scroll| scroll.zoom),
            scrollable: descriptors.scrolls.contains_key(&owner),
            enabled,
            group_alpha: canvas.alpha,
            interactable: canvas.interactable,
            blocks_raycasts: canvas.blocks_raycasts,
            selected,
        });
    }
    elements.sort_by_key(|element| element.descriptor.layer);
    Ok(SceneUiSnapshot { viewport, elements })
}

/// Extracts the normal UI snapshot plus resolved localization companion values.
///
/// [`SceneUiSnapshot`] holds element descriptors only; tooltip text, dropdown
/// option labels and input-hint variants live on their own components. This
/// entry point resolves those companions for the selected text table and
/// locale in the same call. A [`LocalizationLocale`](crate::LocalizationLocale)
/// with `pseudo` set pseudo-localizes display strings (text content, tooltips,
/// options and hints, including accessibility copies) but never asset keys.
/// The returned snapshot is identical to [`extract_scene_ui`], so layout,
/// clipping and hit testing are unchanged.
///
/// # Errors
/// Returns the same errors as [`extract_scene_ui`] plus malformed localization
/// companion metadata.
pub fn extract_scene_ui_with_localization(
    scene: &SceneGraph,
    viewport: [f32; 2],
    capacity: usize,
) -> Result<(SceneUiSnapshot, SceneUiLocalizedExtras), GameplayError> {
    let snapshot = extract_scene_ui(scene, viewport, capacity)?;
    let extras = resolve_scene_ui_localized_extras(scene)?;
    Ok((snapshot, extras))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use voxy_scene::{ComponentRegistry, ObjectId, SceneDocument, SceneObject, Transform};
    pub(crate) fn element(action: Option<&str>) -> UiElement {
        UiElement {
            origin: [0.0; 2],
            size: [1.0; 2],
            color: [0.2, 0.3, 0.4, 1.0],
            layer: 0,
            enabled: true,
            action: action.map(str::to_owned),
            text: None,
        }
    }
    #[test]
    fn viewport_type_scale_is_opt_in_bounded_and_never_modifies_authored_text() {
        let mut graph = SceneGraph::new(2);
        let mut label = element(None);
        label.text = Some(UiText {
            font: "axis".into(),
            content: "PLAY".into(),
            size: 18.0,
            color: [1.0; 4],
        });
        let scaled = graph.spawn(None, Transform::default()).unwrap();
        let fixed = graph.spawn(None, Transform::default()).unwrap();
        graph.insert_component(scaled, label.clone()).unwrap();
        graph.insert_component(fixed, label.clone()).unwrap();
        graph
            .insert_component(
                scaled,
                UiTextScale {
                    reference: [960, 540],
                },
            )
            .unwrap();
        for (viewport, expected) in [
            ([1920., 1080.], 36.),
            ([480., 540.], 9.),
            ([1., 1.], 1.),
            ([16384., 16384.], 128.),
        ] {
            let ui = extract_scene_ui(&graph, viewport, 2).unwrap();
            let size = |id| {
                ui.elements
                    .iter()
                    .find(|e| e.owner == id)
                    .unwrap()
                    .descriptor
                    .text
                    .as_ref()
                    .unwrap()
                    .size
            };
            assert_eq!(size(scaled).to_bits(), f32::to_bits(expected));
            assert_eq!(size(fixed).to_bits(), 18_f32.to_bits());
        }
        assert_eq!(graph.component::<UiElement>(scaled).unwrap(), Some(&label));
        graph
            .insert_component(
                scaled,
                UiTextScale {
                    reference: [0, 540],
                },
            )
            .unwrap();
        graph.set_active(scaled, false).unwrap();
        assert!(extract_scene_ui(&graph, [1.; 2], 2).is_err());
    }
    #[test]
    fn nested_layout_uses_ui_ancestry_clips_and_inherited_activity() {
        let mut scene = SceneGraph::new(3);
        let root = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        let bridge = scene
            .spawn(
                Some(root),
                Transform {
                    translation: glam::Vec3::splat(100.0),
                    ..Transform::default()
                },
            )
            .unwrap();
        let child = scene.spawn(Some(bridge), Transform::default()).unwrap();
        let mut parent = element(None);
        parent.origin = [0.1, 0.2];
        parent.size = [0.5, 0.5];
        parent.enabled = false;
        scene.insert_component(root, parent).unwrap();
        let mut button = element(Some("jump"));
        button.origin = [0.75, 0.0];
        button.size = [0.5, 1.0];
        button.layer = 1;
        scene.insert_component(child, button).unwrap();
        let snapshot = extract_scene_ui(&scene, [1000.0, 800.0], 2).unwrap();
        assert_eq!(snapshot.elements[1].owner, child);
        assert_eq!(snapshot.elements[1].rect, [475.0, 160.0, 250.0, 400.0]);
        assert_eq!(
            snapshot.elements[1].clip,
            Some([475.0, 160.0, 125.0, 400.0])
        );
        assert!(!snapshot.elements[1].enabled);
        scene.set_active(bridge, false).unwrap();
        assert_eq!(
            extract_scene_ui(&scene, [1000.0, 800.0], 2)
                .unwrap()
                .elements
                .len(),
            1
        );
        assert!(extract_scene_ui(&scene, [1000.0, 800.0], 1).is_err());
    }
    #[test]
    fn strict_registered_unicode_descriptors_round_trip_and_validate_bounds() {
        let mut registry = ComponentRegistry::default();
        crate::register_components(&mut registry).unwrap();
        let mut ui = element(Some("jump"));
        ui.text = Some(UiText {
            font: "fonts/interface.ttf".into(),
            content: "Играть — مرحبا".into(),
            size: 20.0,
            color: [1.0; 4],
        });
        let doc = SceneDocument {
            version: 1,
            objects: vec![SceneObject {
                id: ObjectId("menu".into()),
                parent: None,
                name: "Menu".into(),
                active: true,
                translation: [0.0; 3],
                precise_translation_bits: None,
                rotation: [0.0, 0.0, 0.0, 1.0],
                scale: [1.0; 3],
                components: std::collections::BTreeMap::from([(
                    "game.ui-element.v1".into(),
                    serde_json::to_value(&ui).unwrap(),
                )]),
            }],
        };
        let loaded = SceneDocument::from_json(&doc.to_json().unwrap())
            .unwrap()
            .load(&registry, 1)
            .unwrap();
        assert_eq!(loaded.capture(&registry).unwrap(), doc);
        crate::validate_game_descriptors(&loaded.graph, 1).unwrap();
        let mut invalid = ui.clone();
        invalid.size[0] = 0.0;
        assert!(!invalid.valid());
        invalid = ui.clone();
        invalid.action = Some("a".repeat(129));
        assert!(!invalid.valid());
        invalid = ui.clone();
        invalid.text.as_mut().unwrap().content = "a".repeat(4097);
        assert!(!invalid.valid());
        invalid = ui;
        invalid.color[0] = f32::NAN;
        assert!(!invalid.valid());
        assert!(extract_scene_ui(&loaded.graph, [0.0, 800.0], 1).is_err());
        let mut value = serde_json::to_value(element(None)).unwrap();
        value["unknown"] = true.into();
        assert!(serde_json::from_value::<UiElement>(value).is_err());
    }
    #[test]
    fn accessibility_tree_skips_hidden_nodes_and_keeps_disabled_state() {
        let mut scene = SceneGraph::new(4);
        let play = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene.insert_component(play, element(Some("play"))).unwrap();
        scene
            .insert_component(
                play,
                UiAccessibility {
                    role: UiRole::Button,
                    label: "Play".into(),
                    description: String::new(),
                    hidden: false,
                },
            )
            .unwrap();
        let hidden = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        let mut hidden_element = element(None);
        hidden_element.enabled = false;
        scene.insert_component(hidden, hidden_element).unwrap();
        scene
            .insert_component(
                hidden,
                UiAccessibility {
                    role: UiRole::Panel,
                    label: "Decorative".into(),
                    description: String::new(),
                    hidden: true,
                },
            )
            .unwrap();
        let slider = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        let mut slider_element = element(Some("volume"));
        slider_element.enabled = false;
        scene.insert_component(slider, slider_element).unwrap();
        scene
            .insert_component(
                slider,
                UiAccessibility {
                    role: UiRole::Slider,
                    label: "Volume".into(),
                    description: "Master output".into(),
                    hidden: false,
                },
            )
            .unwrap();
        let clipped = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        let mut clipped_element = element(None);
        clipped_element.origin = [2.0, 2.0];
        scene.insert_component(clipped, clipped_element).unwrap();
        scene
            .insert_component(
                clipped,
                UiAccessibility {
                    role: UiRole::Text,
                    label: "Offscreen".into(),
                    description: String::new(),
                    hidden: false,
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 4).unwrap();
        let tree = snapshot.accessibility_tree();
        assert_eq!(tree.len(), 2);
        assert_eq!(tree[0].role, UiRole::Button);
        assert!(tree[0].enabled);
        assert_eq!(tree[1].role, UiRole::Slider);
        assert!(!tree[1].enabled);
        assert_eq!(tree[1].description, "Master output");

        scene
            .component_mut::<UiAccessibility>(play)
            .unwrap()
            .unwrap()
            .label = String::new();
        assert!(extract_scene_ui(&scene, [100.0; 2], 4).is_err());
    }

    #[test]
    fn accessibility_tree_carries_text_input_value() {
        let mut scene = voxy_scene::SceneGraph::new(1);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        let mut element = UiElement {
            origin: [0.0; 2],
            size: [0.5; 2],
            color: [1.0; 4],
            layer: 0,
            enabled: true,
            action: None,
            text: Some(UiText {
                font: "interface".into(),
                content: "hello".into(),
                size: 16.0,
                color: [1.0; 4],
            }),
        };
        scene.insert_component(owner, element.clone()).unwrap();
        scene
            .insert_component(
                owner,
                UiTextInput {
                    text: "hello".into(),
                    max_bytes: 32,
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                UiAccessibility {
                    role: UiRole::TextInput,
                    label: "Name".into(),
                    description: String::new(),
                    hidden: false,
                },
            )
            .unwrap();
        element.text.as_mut().unwrap().content = "hello".into();
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 1).unwrap();
        let tree = snapshot.accessibility_tree();
        assert_eq!(tree[0].role, UiRole::TextInput);
        assert_eq!(tree[0].text_content.as_deref(), Some("hello"));
    }

    #[test]
    fn accessibility_tree_carries_numeric_slider_state() {
        let mut scene = voxy_scene::SceneGraph::new(1);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        let element = UiElement {
            origin: [0.0; 2],
            size: [0.5; 2],
            color: [1.0; 4],
            layer: 0,
            enabled: true,
            action: None,
            text: None,
        };
        scene.insert_component(owner, element).unwrap();
        scene
            .insert_component(owner, UiControl::slider(3.0, 0.0, 10.0, 1.0).unwrap())
            .unwrap();
        scene
            .insert_component(
                owner,
                UiAccessibility {
                    role: UiRole::Slider,
                    label: "Volume".into(),
                    description: String::new(),
                    hidden: false,
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 1).unwrap();
        let tree = snapshot.accessibility_tree();
        assert_eq!(tree[0].value, Some(3.0));
        assert_eq!(tree[0].min_value, Some(0.0));
        assert_eq!(tree[0].max_value, Some(10.0));
        assert_eq!(tree[0].step, Some(1.0));
    }

    #[test]
    fn accessibility_tree_carries_checkbox_state() {
        let mut scene = voxy_scene::SceneGraph::new(1);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        let element = UiElement {
            origin: [0.0; 2],
            size: [0.5; 2],
            color: [1.0; 4],
            layer: 0,
            enabled: true,
            action: None,
            text: None,
        };
        scene.insert_component(owner, element).unwrap();
        scene
            .insert_component(owner, UiControl::checkbox(true))
            .unwrap();
        scene
            .insert_component(
                owner,
                UiAccessibility {
                    role: UiRole::Checkbox,
                    label: "Muted".into(),
                    description: String::new(),
                    hidden: false,
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 1).unwrap();
        let tree = snapshot.accessibility_tree();
        assert_eq!(tree.len(), 1);
        assert_eq!(tree[0].checked, Some(true));
    }

    #[test]
    fn aggregate_text_budget_counts_inactive_elements_before_publication() {
        let mut scene = SceneGraph::new(17);
        for _ in 0..17 {
            let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
            let mut ui = element(None);
            ui.text = Some(UiText {
                font: "font.ttf".into(),
                content: "a".repeat(4096),
                size: 20.0,
                color: [1.0; 4],
            });
            scene.insert_component(owner, ui).unwrap();
            scene.set_active(owner, false).unwrap();
        }
        assert!(
            extract_scene_ui(&scene, [1000.0, 800.0], 17)
                .unwrap_err()
                .to_string()
                .contains("text capacity")
        );
    }

    #[test]
    fn ui_image_extraction_preserves_legacy_elements_and_attaches_image() {
        let mut scene = SceneGraph::new(2);
        let plain = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene.insert_component(plain, element(None)).unwrap();
        let with_image = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        let mut descriptor = element(None);
        descriptor.origin = [0.25, 0.25];
        descriptor.size = [0.5, 0.5];
        descriptor.color = [0.1, 0.2, 0.3, 0.4];
        descriptor.layer = 1;
        scene
            .insert_component(with_image, descriptor.clone())
            .unwrap();
        let image = UiImage {
            texture: "ui/frame".into(),
            uv_min: [0.0, 0.0],
            uv_max: [0.5, 0.75],
            borders: [8.0, 4.0, 8.0, 4.0],
            tint: [0.9, 0.8, 0.7, 0.6],
            ..Default::default()
        };
        scene.insert_component(with_image, image.clone()).unwrap();
        let snapshot = extract_scene_ui(&scene, [200.0, 100.0], 4).unwrap();
        let plain_snapshot = snapshot
            .elements
            .iter()
            .find(|element| element.owner == plain)
            .unwrap();
        assert_eq!(plain_snapshot.image, None);
        assert_eq!(plain_snapshot.descriptor, element(None));
        let image_snapshot = snapshot
            .elements
            .iter()
            .find(|element| element.owner == with_image)
            .unwrap();
        assert_eq!(image_snapshot.image.as_ref(), Some(&image));
        // The element background descriptor stays untouched underneath the image.
        assert_eq!(image_snapshot.descriptor, descriptor);
        assert_eq!(image_snapshot.rect, [50.0, 25.0, 100.0, 50.0]);

        // Missing image validation rejects the whole UI publication.
        scene
            .component_mut::<UiImage>(with_image)
            .unwrap()
            .unwrap()
            .texture = String::new();
        assert_eq!(
            extract_scene_ui(&scene, [200.0, 100.0], 4)
                .unwrap_err()
                .to_string(),
            "invalid game.ui-image.v1 descriptor"
        );
    }

    #[test]
    fn ui_image_serde_codec_roundtrips_and_legacy_documents_unchanged() {
        assert_eq!(UI_IMAGE_SCHEMA, "game.ui-image.v1");
        let mut registry = ComponentRegistry::default();
        registry
            .register::<UiElement>("game.ui-element.v1")
            .unwrap();
        registry.register::<UiImage>(UI_IMAGE_SCHEMA).unwrap();
        let legacy = r#"{"version":1,"objects":[{"id":"ui","parent":null,"name":"UI","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.ui-element.v1":{"origin":[0.25,0.5],"size":[0.5,0.5],"color":[0.25,0.5,0.75,1.0],"layer":0,"enabled":true}}}]}"#;
        let doc = SceneDocument::from_json(legacy).unwrap();
        let loaded = doc.load(&registry, 4).unwrap();
        let snapshot = extract_scene_ui(&loaded.graph, [100.0; 2], 4).unwrap();
        assert_eq!(snapshot.elements.len(), 1);
        assert_eq!(snapshot.elements[0].image, None);
        assert_eq!(loaded.capture(&registry).unwrap(), doc);

        let with_image = r#"{"version":1,"objects":[{"id":"ui","parent":null,"name":"UI","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.ui-element.v1":{"origin":[0.25,0.5],"size":[0.5,0.5],"color":[0.25,0.5,0.75,1.0],"layer":0,"enabled":true},"game.ui-image.v1":{"texture":"ui/panel","borders":[8,8,8,8]}}}]}"#;
        let doc = SceneDocument::from_json(with_image).unwrap();
        let loaded = doc.load(&registry, 4).unwrap();
        let snapshot = extract_scene_ui(&loaded.graph, [100.0; 2], 4).unwrap();
        let image = snapshot.elements[0].image.as_ref().unwrap();
        assert_eq!(image.texture, "ui/panel");
        assert_eq!(image.uv_min, [0.0, 0.0]);
        assert_eq!(image.uv_max, [1.0, 1.0]);
        assert_eq!(image.borders, [8.0; 4]);
        assert_eq!(image.tint, [1.0; 4]);
        let saved = loaded.capture(&registry).unwrap();
        assert_eq!(
            saved.objects[0].components["game.ui-image.v1"],
            serde_json::to_value(image).unwrap()
        );

        let invalid = r#"{"version":1,"objects":[{"id":"ui","parent":null,"name":"UI","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.ui-element.v1":{"origin":[0.25,0.5],"size":[0.5,0.5],"color":[0.25,0.5,0.75,1.0],"layer":0,"enabled":true},"game.ui-image.v1":{"texture":"ui/panel","uv_min":[0.5,0.0],"uv_max":[0.5,1.0]}}}]}"#;
        let doc = SceneDocument::from_json(invalid).unwrap();
        let loaded = doc.load(&registry, 4).unwrap();
        assert!(extract_scene_ui(&loaded.graph, [100.0; 2], 4).is_err());
    }
}

#[cfg(test)]
mod progress_tests {
    use super::*;

    #[test]
    fn progress_bar_validates_and_draws_track_and_fill() {
        let progress = UiControl::progress(0.5).unwrap();
        assert!(progress.valid());
        assert!(UiControl::progress(f32::NAN).is_err());
        assert!(UiControl::progress(1.5).is_err());
        let rects = control_overlay_rects(progress, (0.5, false), [0.0, 0.0, 200.0, 40.0], true);
        assert_eq!(rects.len(), 2);
        assert!((rects[0].0[2] - 200.0).abs() < f32::EPSILON);
        assert!((rects[1].0[2] - 100.0).abs() < f32::EPSILON);
        let disabled = control_overlay_rects(progress, (0.5, false), [0.0; 4], true);
        assert!(disabled.is_empty());
    }
}

#[cfg(test)]
mod scroll_tests {
    use super::*;
    use voxy_scene::SceneGraph;

    fn element(origin: [f32; 2], size: [f32; 2]) -> UiElement {
        UiElement {
            origin,
            size,
            color: [1.0; 4],
            layer: 0,
            enabled: true,
            action: None,
            text: None,
        }
    }

    #[test]
    fn scroll_offset_translates_children_and_keeps_the_container_clip() {
        let mut scene = SceneGraph::new(2);
        let parent = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        let child = scene
            .spawn(Some(parent), voxy_scene::Transform::default())
            .unwrap();
        scene
            .insert_component(parent, element([0.0; 2], [1.0; 2]))
            .unwrap();
        scene
            .insert_component(
                parent,
                UiScroll {
                    offset: [10.0, 0.0],
                    zoom: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(child, element([0.25, 0.25], [0.5; 2]))
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [200.0, 200.0], 8).unwrap();
        let child = snapshot
            .elements
            .iter()
            .find(|snapshot| snapshot.owner == child)
            .unwrap();
        assert!((child.rect[0] - 40.0).abs() < 1e-4);
        assert!((child.rect[2] - 100.0).abs() < 1e-4);
        assert_eq!(child.clip, Some([40.0, 50.0, 100.0, 100.0]));
    }
}

#[cfg(test)]
mod dropdown_tests {
    use super::*;

    #[test]
    fn dropdown_validates_options_and_draws_fill_and_arrow() {
        let dropdown = UiControl::dropdown(1, 3).unwrap();
        assert!(dropdown.valid());
        assert!(UiControl::dropdown(3, 3).is_err());
        assert!(UiControl::dropdown(0, 0).is_err());
        let rects = control_overlay_rects(dropdown, (1.0, false), [0.0, 0.0, 120.0, 40.0], true);
        assert_eq!(rects.len(), 3);
        assert!(rects[1].0[2] > 0.0);
        assert!(rects[2].0[2] > 0.0);
    }

    #[test]
    fn dropdown_options_are_hidden_until_the_dropdown_opens() {
        let mut scene = voxy_scene::SceneGraph::new(2);
        let parent = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        let option = scene
            .spawn(Some(parent), voxy_scene::Transform::default())
            .unwrap();
        let element = |origin: [f32; 2], size: [f32; 2]| UiElement {
            origin,
            size,
            color: [1.0; 4],
            layer: 0,
            enabled: true,
            action: None,
            text: None,
        };
        scene
            .insert_component(parent, element([0.0; 2], [1.0; 2]))
            .unwrap();
        scene
            .insert_component(
                parent,
                UiDropdown {
                    options: vec!["a".into(), "b".into()],
                    open: false,
                },
            )
            .unwrap();
        scene
            .insert_component(option, element([0.0, 0.5], [0.5; 2]))
            .unwrap();
        scene
            .insert_component(option, UiDropdownOption { index: 1 })
            .unwrap();
        let closed = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        assert_eq!(closed.elements.len(), 1);
        scene
            .component_mut::<UiDropdown>(parent)
            .unwrap()
            .unwrap()
            .open = true;
        let opened = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        assert_eq!(opened.elements.len(), 2);
    }
    #[test]
    fn tab_pages_follow_the_selected_tab() {
        use voxy_scene::Transform;

        let mut scene = voxy_scene::SceneGraph::new(4);
        let bar = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        let page0 = scene.spawn(Some(bar), Transform::default()).unwrap();
        let page1 = scene.spawn(Some(bar), Transform::default()).unwrap();
        let content = scene.spawn(Some(page1), Transform::default()).unwrap();
        let element = |origin: [f32; 2], size: [f32; 2]| UiElement {
            origin,
            size,
            color: [1.0; 4],
            layer: 0,
            enabled: true,
            action: None,
            text: None,
        };
        scene
            .insert_component(bar, element([0.0; 2], [1.0; 2]))
            .unwrap();
        scene
            .insert_component(
                bar,
                UiDropdown {
                    options: vec!["a".into(), "b".into()],
                    open: true,
                },
            )
            .unwrap();
        scene
            .insert_component(bar, UiControl::tab_bar(0, 2).unwrap())
            .unwrap();
        scene
            .insert_component(page0, element([0.0; 2], [1.0_f32; 2]))
            .unwrap();
        scene
            .insert_component(page1, element([0.0; 2], [1.0_f32; 2]))
            .unwrap();
        scene
            .insert_component(content, element([0.0; 2], [1.0_f32; 2]))
            .unwrap();
        scene
            .insert_component(page0, UiTabPage { index: 0 })
            .unwrap();
        scene
            .insert_component(page1, UiTabPage { index: 1 })
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        assert!(snapshot.elements.iter().any(|e| e.owner == page0));
        assert!(!snapshot.elements.iter().any(|e| e.owner == page1));
        assert!(!snapshot.elements.iter().any(|e| e.owner == content));
        scene
            .component_mut::<UiControl>(bar)
            .unwrap()
            .unwrap()
            .value = 1.0;
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        assert!(!snapshot.elements.iter().any(|e| e.owner == page0));
        assert!(snapshot.elements.iter().any(|e| e.owner == page1));
        assert!(snapshot.elements.iter().any(|e| e.owner == content));
    }

    #[test]
    fn tab_option_accessibility_reports_selected_state() {
        use voxy_scene::Transform;

        let mut scene = voxy_scene::SceneGraph::new(3);
        let bar = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        let option = scene.spawn(Some(bar), Transform::default()).unwrap();
        let element = |origin: [f32; 2], size: [f32; 2]| UiElement {
            origin,
            size,
            color: [1.0; 4],
            layer: 0,
            enabled: true,
            action: None,
            text: None,
        };
        scene
            .insert_component(bar, element([0.0; 2], [1.0; 2]))
            .unwrap();
        scene
            .insert_component(
                bar,
                UiDropdown {
                    options: vec!["a".into(), "b".into()],
                    open: true,
                },
            )
            .unwrap();
        scene
            .insert_component(bar, UiControl::tab_bar(1, 2).unwrap())
            .unwrap();
        scene
            .insert_component(option, element([0.5, 0.0], [0.5, 0.5]))
            .unwrap();
        scene
            .insert_component(option, UiDropdownOption { index: 1 })
            .unwrap();
        scene
            .insert_component(
                option,
                UiAccessibility {
                    role: UiRole::Tab,
                    label: "Second".into(),
                    description: String::new(),
                    hidden: false,
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 3).unwrap();
        let tree = snapshot.accessibility_tree();
        let tab = tree.iter().find(|node| node.owner == option).unwrap();
        assert_eq!(tab.role, UiRole::Tab);
        assert_eq!(tab.selected, Some(true));
    }

    #[test]
    fn tab_bar_overlay_highlights_selected_option() {
        let control = UiControl::tab_bar(1, 3).unwrap();
        let rects = control_overlay_rects(control, (1.0, false), [0.0, 0.0, 300.0, 40.0], true);
        assert_eq!(rects.len(), 3);
        assert!((rects[0].0[2] - 100.0).abs() < 1e-6);
        assert_ne!(rects[0].1, rects[1].1);
        assert_eq!(rects[1].1, [0.95, 0.95, 0.95, 1.0]);
        assert!(UiControl::tab_bar(3, 3).is_err());
    }
    #[test]
    fn layout_group_stacks_direct_children() {
        let mut scene = SceneGraph::new(3);
        let group = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                group,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                group,
                UiLayoutGroup {
                    direction: UiLayoutDirection::Horizontal,
                    align: UiLayoutAlign::Start,
                    justify: UiLayoutJustify::Start,
                    spacing: 0.1,
                    padding: 0.05,
                    wrap: false,
                    columns: 0,
                    auto_size: false,
                },
            )
            .unwrap();
        for _ in 0..2 {
            let child = scene
                .spawn(Some(group), voxy_scene::Transform::default())
                .unwrap();
            scene
                .insert_component(
                    child,
                    UiElement {
                        origin: [0.0; 2],
                        size: [0.2; 2],
                        color: [1.0; 4],
                        layer: 0,
                        enabled: true,
                        action: Some("click".into()),
                        text: None,
                    },
                )
                .unwrap();
        }
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        let children: Vec<_> = snapshot
            .elements
            .iter()
            .filter(|element| element.owner != group)
            .collect();
        assert_eq!(children.len(), 2);
        assert!((children[0].rect[0] - 5.0).abs() < 1e-4);
        assert!((children[1].rect[0] - 35.0).abs() < 1e-4);
        assert!((children[0].rect[1] - 5.0).abs() < 1e-4);
    }
    #[test]
    fn layout_group_aligns_cross_axis() {
        let mut scene = SceneGraph::new(4);
        let group = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                group,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                group,
                UiLayoutGroup {
                    direction: UiLayoutDirection::Vertical,
                    align: UiLayoutAlign::Stretch,
                    justify: UiLayoutJustify::Start,
                    spacing: 0.0,
                    padding: 0.1,
                    wrap: false,
                    columns: 0,
                    auto_size: false,
                },
            )
            .unwrap();
        let child = scene
            .spawn(Some(group), voxy_scene::Transform::default())
            .unwrap();
        scene
            .insert_component(
                child,
                UiElement {
                    origin: [0.0; 2],
                    size: [0.2; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        let child = snapshot
            .elements
            .iter()
            .find(|element| element.owner == child)
            .unwrap();
        assert!((child.rect[0] - 10.0).abs() < 1e-4);
        assert!((child.rect[2] - 80.0).abs() < 1e-4);
        assert!((child.rect[1] - 10.0).abs() < 1e-4);
    }
    #[test]
    fn layout_group_justifies_main_axis() {
        let mut scene = SceneGraph::new(3);
        let group = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                group,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                group,
                UiLayoutGroup {
                    direction: UiLayoutDirection::Horizontal,
                    align: UiLayoutAlign::Start,
                    justify: UiLayoutJustify::SpaceBetween,
                    spacing: 0.0,
                    padding: 0.0,
                    wrap: false,
                    columns: 0,
                    auto_size: false,
                },
            )
            .unwrap();
        for _ in 0..2 {
            let child = scene
                .spawn(Some(group), voxy_scene::Transform::default())
                .unwrap();
            scene
                .insert_component(
                    child,
                    UiElement {
                        origin: [0.0; 2],
                        size: [0.2; 2],
                        color: [1.0; 4],
                        layer: 0,
                        enabled: true,
                        action: None,
                        text: None,
                    },
                )
                .unwrap();
        }
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        let mut xs: Vec<f32> = snapshot
            .elements
            .iter()
            .filter(|element| element.owner != group)
            .map(|element| element.rect[0])
            .collect();
        xs.sort_by(f32::total_cmp);
        assert!((xs[0] - 0.0).abs() < 1e-4);
        assert!((xs[1] - 80.0).abs() < 1e-4);
    }
    #[test]
    fn layout_child_grows_into_free_space() {
        let mut scene = SceneGraph::new(3);
        let group = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                group,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                group,
                UiLayoutGroup {
                    direction: UiLayoutDirection::Horizontal,
                    align: UiLayoutAlign::Start,
                    justify: UiLayoutJustify::Start,
                    spacing: 0.0,
                    padding: 0.0,
                    wrap: false,
                    columns: 0,
                    auto_size: false,
                },
            )
            .unwrap();
        for _ in 0..2 {
            let child = scene
                .spawn(Some(group), voxy_scene::Transform::default())
                .unwrap();
            scene
                .insert_component(
                    child,
                    UiElement {
                        origin: [0.0; 2],
                        size: [0.1; 2],
                        color: [1.0; 4],
                        layer: 0,
                        enabled: true,
                        action: None,
                        text: None,
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    child,
                    UiLayoutChild {
                        grow: 1.0,
                        shrink: 1.0,
                    },
                )
                .unwrap();
        }
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        let mut children: Vec<_> = snapshot
            .elements
            .iter()
            .filter(|element| element.owner != group)
            .collect();
        children.sort_by(|left, right| left.rect[0].total_cmp(&right.rect[0]));
        assert!((children[0].rect[2] - 50.0).abs() < 1e-4);
        assert!((children[1].rect[0] - 50.0).abs() < 1e-4);
    }
    #[test]
    fn layout_child_shrinks_overflow() {
        let mut scene = SceneGraph::new(3);
        let group = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                group,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                group,
                UiLayoutGroup {
                    direction: UiLayoutDirection::Horizontal,
                    align: UiLayoutAlign::Start,
                    justify: UiLayoutJustify::Start,
                    spacing: 0.0,
                    padding: 0.0,
                    wrap: false,
                    columns: 0,
                    auto_size: false,
                },
            )
            .unwrap();
        for _ in 0..2 {
            let child = scene
                .spawn(Some(group), voxy_scene::Transform::default())
                .unwrap();
            scene
                .insert_component(
                    child,
                    UiElement {
                        origin: [0.0; 2],
                        size: [0.6; 2],
                        color: [1.0; 4],
                        layer: 0,
                        enabled: true,
                        action: None,
                        text: None,
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    child,
                    UiLayoutChild {
                        grow: 0.0,
                        shrink: 1.0,
                    },
                )
                .unwrap();
        }
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        let mut children: Vec<_> = snapshot
            .elements
            .iter()
            .filter(|element| element.owner != group)
            .collect();
        children.sort_by(|left, right| left.rect[0].total_cmp(&right.rect[0]));
        assert!((children[0].rect[2] - 50.0).abs() < 1e-4);
        assert!((children[1].rect[0] - 50.0).abs() < 1e-4);
    }
    #[test]
    fn layout_group_wraps_overflowing_children() {
        let mut scene = SceneGraph::new(3);
        let group = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                group,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                group,
                UiLayoutGroup {
                    direction: UiLayoutDirection::Horizontal,
                    align: UiLayoutAlign::Start,
                    justify: UiLayoutJustify::Start,
                    spacing: 0.0,
                    padding: 0.0,
                    wrap: true,
                    columns: 0,
                    auto_size: false,
                },
            )
            .unwrap();
        for _ in 0..2 {
            let child = scene
                .spawn(Some(group), voxy_scene::Transform::default())
                .unwrap();
            scene
                .insert_component(
                    child,
                    UiElement {
                        origin: [0.0; 2],
                        size: [0.6; 2],
                        color: [1.0; 4],
                        layer: 0,
                        enabled: true,
                        action: None,
                        text: None,
                    },
                )
                .unwrap();
        }
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        let mut children: Vec<_> = snapshot
            .elements
            .iter()
            .filter(|element| element.owner != group)
            .collect();
        children.sort_by(|left, right| left.rect[1].total_cmp(&right.rect[1]));
        assert!((children[0].rect[0] - 0.0).abs() < 1e-4);
        assert!((children[1].rect[0] - 0.0).abs() < 1e-4);
        assert!((children[1].rect[1] - 60.0).abs() < 1e-4);
    }
    #[test]
    fn wrapped_rows_honor_justify() {
        let mut scene = SceneGraph::new(2);
        let group = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                group,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                group,
                UiLayoutGroup {
                    direction: UiLayoutDirection::Horizontal,
                    align: UiLayoutAlign::Start,
                    justify: UiLayoutJustify::Center,
                    spacing: 0.0,
                    padding: 0.0,
                    wrap: true,
                    columns: 0,
                    auto_size: false,
                },
            )
            .unwrap();
        let child = scene
            .spawn(Some(group), voxy_scene::Transform::default())
            .unwrap();
        scene
            .insert_component(
                child,
                UiElement {
                    origin: [0.0; 2],
                    size: [0.6; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        let child = snapshot
            .elements
            .iter()
            .find(|element| element.owner == child)
            .unwrap();
        assert!((child.rect[0] - 20.0).abs() < 1e-4);
    }
    #[test]
    fn layout_group_uses_its_own_size() {
        let mut scene = SceneGraph::new(3);
        let group = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                group,
                UiElement {
                    origin: [0.0; 2],
                    size: [0.5, 1.0],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                group,
                UiLayoutGroup {
                    direction: UiLayoutDirection::Horizontal,
                    align: UiLayoutAlign::Start,
                    justify: UiLayoutJustify::Start,
                    spacing: 0.0,
                    padding: 0.0,
                    wrap: false,
                    columns: 0,
                    auto_size: false,
                },
            )
            .unwrap();
        for _ in 0..2 {
            let child = scene
                .spawn(Some(group), voxy_scene::Transform::default())
                .unwrap();
            scene
                .insert_component(
                    child,
                    UiElement {
                        origin: [0.0; 2],
                        size: [0.4; 2],
                        color: [1.0; 4],
                        layer: 0,
                        enabled: true,
                        action: None,
                        text: None,
                    },
                )
                .unwrap();
        }
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        let mut children: Vec<_> = snapshot
            .elements
            .iter()
            .filter(|element| element.owner != group)
            .collect();
        children.sort_by(|left, right| left.rect[0].total_cmp(&right.rect[0]));
        assert!((children[0].rect[2] - 12.5).abs() < 1e-4);
        assert!((children[1].rect[0] - 12.5).abs() < 1e-4);
    }
    #[test]
    fn auto_size_group_fits_children() {
        let mut scene = SceneGraph::new(3);
        let group = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                group,
                UiElement {
                    origin: [0.0; 2],
                    size: [0.2; 2],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                group,
                UiLayoutGroup {
                    direction: UiLayoutDirection::Vertical,
                    align: UiLayoutAlign::Start,
                    justify: UiLayoutJustify::Start,
                    spacing: 0.1,
                    padding: 0.05,
                    wrap: false,
                    columns: 0,
                    auto_size: true,
                },
            )
            .unwrap();
        for _ in 0..2 {
            let child = scene
                .spawn(Some(group), voxy_scene::Transform::default())
                .unwrap();
            scene
                .insert_component(
                    child,
                    UiElement {
                        origin: [0.0; 2],
                        size: [0.3; 2],
                        color: [1.0; 4],
                        layer: 0,
                        enabled: true,
                        action: None,
                        text: None,
                    },
                )
                .unwrap();
        }
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        let group = snapshot
            .elements
            .iter()
            .find(|element| element.owner == group)
            .unwrap();
        assert!((group.rect[2] - 40.0).abs() < 1e-4);
        assert!((group.rect[3] - 80.0).abs() < 1e-4);
    }
    #[test]
    fn grid_columns_break_rows() {
        let mut scene = SceneGraph::new(5);
        let group = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                group,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                group,
                UiLayoutGroup {
                    direction: UiLayoutDirection::Horizontal,
                    align: UiLayoutAlign::Start,
                    justify: UiLayoutJustify::Start,
                    spacing: 0.1,
                    padding: 0.0,
                    wrap: false,
                    columns: 2,
                    auto_size: false,
                },
            )
            .unwrap();
        for _ in 0..4 {
            let child = scene
                .spawn(Some(group), voxy_scene::Transform::default())
                .unwrap();
            scene
                .insert_component(
                    child,
                    UiElement {
                        origin: [0.0; 2],
                        size: [0.2; 2],
                        color: [1.0; 4],
                        layer: 0,
                        enabled: true,
                        action: None,
                        text: None,
                    },
                )
                .unwrap();
        }
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        let mut children: Vec<_> = snapshot
            .elements
            .iter()
            .filter(|element| element.owner != group)
            .collect();
        children.sort_by(|left, right| {
            (left.rect[1], left.rect[0])
                .partial_cmp(&(right.rect[1], right.rect[0]))
                .unwrap()
        });
        assert!((children[0].rect[0] - 0.0).abs() < 1e-4);
        assert!((children[1].rect[0] - 30.0).abs() < 1e-4);
        assert!((children[2].rect[0] - 0.0).abs() < 1e-4);
        assert!((children[2].rect[1] - 30.0).abs() < 1e-4);
    }
    #[test]
    fn nested_auto_size_children_are_sized_before_parents() {
        let mut scene = SceneGraph::new(4);
        let parent = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                parent,
                UiElement {
                    origin: [0.0; 2],
                    size: [0.2; 2],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                parent,
                UiLayoutGroup {
                    direction: UiLayoutDirection::Vertical,
                    align: UiLayoutAlign::Start,
                    justify: UiLayoutJustify::Start,
                    spacing: 0.0,
                    padding: 0.0,
                    wrap: false,
                    columns: 0,
                    auto_size: true,
                },
            )
            .unwrap();
        let child = scene
            .spawn(Some(parent), voxy_scene::Transform::default())
            .unwrap();
        scene
            .insert_component(
                child,
                UiElement {
                    origin: [0.0; 2],
                    size: [0.05; 2],
                    color: [0.4; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                child,
                UiLayoutGroup {
                    direction: UiLayoutDirection::Vertical,
                    align: UiLayoutAlign::Start,
                    justify: UiLayoutJustify::Start,
                    spacing: 0.0,
                    padding: 0.0,
                    wrap: false,
                    columns: 0,
                    auto_size: true,
                },
            )
            .unwrap();
        for _ in 0..2 {
            let grandchild = scene
                .spawn(Some(child), voxy_scene::Transform::default())
                .unwrap();
            scene
                .insert_component(
                    grandchild,
                    UiElement {
                        origin: [0.0; 2],
                        size: [0.1; 2],
                        color: [1.0; 4],
                        layer: 0,
                        enabled: true,
                        action: None,
                        text: None,
                    },
                )
                .unwrap();
        }
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 16).unwrap();
        let child = snapshot
            .elements
            .iter()
            .find(|element| element.owner == child)
            .unwrap();
        let parent = snapshot
            .elements
            .iter()
            .find(|element| element.owner == parent)
            .unwrap();
        assert!((child.rect[3] - 4.0).abs() < 1e-4);
        assert!((parent.rect[3] - 20.0).abs() < 1e-4);
    }

    #[test]
    fn empty_auto_size_group_keeps_authored_size() {
        let mut scene = SceneGraph::new(1);
        let group = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                group,
                UiElement {
                    origin: [0.0; 2],
                    size: [0.25; 2],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                group,
                UiLayoutGroup {
                    direction: UiLayoutDirection::Vertical,
                    align: UiLayoutAlign::Start,
                    justify: UiLayoutJustify::Start,
                    spacing: 0.0,
                    padding: 0.0,
                    wrap: false,
                    columns: 0,
                    auto_size: true,
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        let group = snapshot
            .elements
            .iter()
            .find(|element| element.owner == group)
            .unwrap();
        assert!((group.rect[2] - 25.0).abs() < 1e-4);
        assert!((group.rect[3] - 25.0).abs() < 1e-4);
    }
    #[test]
    fn stretch_never_emits_zero_sized_children() {
        let mut scene = SceneGraph::new(2);
        let group = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                group,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0, 0.1],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                group,
                UiLayoutGroup {
                    direction: UiLayoutDirection::Horizontal,
                    align: UiLayoutAlign::Stretch,
                    justify: UiLayoutJustify::Start,
                    spacing: 0.0,
                    padding: 0.5,
                    wrap: false,
                    columns: 0,
                    auto_size: false,
                },
            )
            .unwrap();
        let child = scene
            .spawn(Some(group), voxy_scene::Transform::default())
            .unwrap();
        scene
            .insert_component(
                child,
                UiElement {
                    origin: [0.0; 2],
                    size: [0.2; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        let child = snapshot
            .elements
            .iter()
            .find(|element| element.owner == child)
            .unwrap();
        assert!(child.rect[2] > 0.0 && child.rect[3] > 0.0);
    }
    #[test]
    fn auto_size_group_accounts_for_wrap_rows() {
        let mut scene = SceneGraph::new(3);
        let group = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                group,
                UiElement {
                    origin: [0.0; 2],
                    size: [0.2; 2],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                group,
                UiLayoutGroup {
                    direction: UiLayoutDirection::Horizontal,
                    align: UiLayoutAlign::Start,
                    justify: UiLayoutJustify::Start,
                    spacing: 0.1,
                    padding: 0.05,
                    wrap: true,
                    columns: 0,
                    auto_size: true,
                },
            )
            .unwrap();
        for _ in 0..2 {
            let child = scene
                .spawn(Some(group), voxy_scene::Transform::default())
                .unwrap();
            scene
                .insert_component(
                    child,
                    UiElement {
                        origin: [0.0; 2],
                        size: [0.95, 0.2],
                        color: [1.0; 4],
                        layer: 0,
                        enabled: true,
                        action: None,
                        text: None,
                    },
                )
                .unwrap();
        }
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        let group_element = snapshot
            .elements
            .iter()
            .find(|element| element.owner == group)
            .unwrap();
        assert!((group_element.rect[2] - 105.0).abs() < 1e-4);
        assert!((group_element.rect[3] - 60.0).abs() < 1e-4);
        let mut children: Vec<_> = snapshot
            .elements
            .iter()
            .filter(|element| element.owner != group)
            .collect();
        children.sort_by(|left, right| left.rect[1].total_cmp(&right.rect[1]));
        assert!((children[0].rect[0] - 5.25).abs() < 1e-4);
        assert!((children[1].rect[1] - 21.0).abs() < 1e-4);
    }

    #[test]
    fn auto_size_group_accounts_for_grid_rows() {
        let mut scene = SceneGraph::new(5);
        let group = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                group,
                UiElement {
                    origin: [0.0; 2],
                    size: [0.2; 2],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                group,
                UiLayoutGroup {
                    direction: UiLayoutDirection::Horizontal,
                    align: UiLayoutAlign::Start,
                    justify: UiLayoutJustify::Start,
                    spacing: 0.1,
                    padding: 0.05,
                    wrap: false,
                    columns: 2,
                    auto_size: true,
                },
            )
            .unwrap();
        for _ in 0..4 {
            let child = scene
                .spawn(Some(group), voxy_scene::Transform::default())
                .unwrap();
            scene
                .insert_component(
                    child,
                    UiElement {
                        origin: [0.0; 2],
                        size: [0.4, 0.3],
                        color: [1.0; 4],
                        layer: 0,
                        enabled: true,
                        action: None,
                        text: None,
                    },
                )
                .unwrap();
        }
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        let group_element = snapshot
            .elements
            .iter()
            .find(|element| element.owner == group)
            .unwrap();
        assert!((group_element.rect[2] - 100.0).abs() < 1e-4);
        assert!((group_element.rect[3] - 80.0).abs() < 1e-4);
    }
    #[test]
    fn wrap_rows_apply_grow_and_shrink() {
        let mut scene = SceneGraph::new(4);
        let group = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                group,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                group,
                UiLayoutGroup {
                    direction: UiLayoutDirection::Horizontal,
                    align: UiLayoutAlign::Start,
                    justify: UiLayoutJustify::Start,
                    spacing: 0.0,
                    padding: 0.0,
                    wrap: true,
                    columns: 0,
                    auto_size: false,
                },
            )
            .unwrap();
        for _ in 0..2 {
            let child = scene
                .spawn(Some(group), voxy_scene::Transform::default())
                .unwrap();
            scene
                .insert_component(
                    child,
                    UiElement {
                        origin: [0.0; 2],
                        size: [0.8; 2],
                        color: [1.0; 4],
                        layer: 0,
                        enabled: true,
                        action: None,
                        text: None,
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    child,
                    UiLayoutChild {
                        grow: 1.0,
                        shrink: 1.0,
                    },
                )
                .unwrap();
        }
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        let children: Vec<_> = snapshot
            .elements
            .iter()
            .filter(|element| element.owner != group)
            .collect();
        assert_eq!(children.len(), 2);
        assert!((children[0].rect[2] - 100.0).abs() < 1e-4);
        assert!((children[1].rect[2] - 100.0).abs() < 1e-4);
    }
    #[test]
    fn wrap_rows_shrink_overflowing_children() {
        let mut scene = SceneGraph::new(3);
        let group = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                group,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                group,
                UiLayoutGroup {
                    direction: UiLayoutDirection::Horizontal,
                    align: UiLayoutAlign::Start,
                    justify: UiLayoutJustify::Start,
                    spacing: 0.0,
                    padding: 0.0,
                    wrap: true,
                    columns: 0,
                    auto_size: false,
                },
            )
            .unwrap();
        for _ in 0..2 {
            let child = scene
                .spawn(Some(group), voxy_scene::Transform::default())
                .unwrap();
            scene
                .insert_component(
                    child,
                    UiElement {
                        origin: [0.0; 2],
                        size: [1.2; 2],
                        color: [1.0; 4],
                        layer: 0,
                        enabled: true,
                        action: None,
                        text: None,
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    child,
                    UiLayoutChild {
                        grow: 0.0,
                        shrink: 1.0,
                    },
                )
                .unwrap();
        }
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        let children: Vec<_> = snapshot
            .elements
            .iter()
            .filter(|element| element.owner != group)
            .collect();
        assert_eq!(children.len(), 2);
        assert!((children[0].rect[2] - 100.0).abs() < 1e-4);
        assert!((children[1].rect[2] - 100.0).abs() < 1e-4);
    }

    #[test]
    fn grid_rows_apply_grow() {
        let mut scene = SceneGraph::new(5);
        let group = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                group,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                group,
                UiLayoutGroup {
                    direction: UiLayoutDirection::Horizontal,
                    align: UiLayoutAlign::Start,
                    justify: UiLayoutJustify::Start,
                    spacing: 0.0,
                    padding: 0.0,
                    wrap: false,
                    columns: 2,
                    auto_size: false,
                },
            )
            .unwrap();
        for _ in 0..4 {
            let child = scene
                .spawn(Some(group), voxy_scene::Transform::default())
                .unwrap();
            scene
                .insert_component(
                    child,
                    UiElement {
                        origin: [0.0; 2],
                        size: [0.4; 2],
                        color: [1.0; 4],
                        layer: 0,
                        enabled: true,
                        action: None,
                        text: None,
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    child,
                    UiLayoutChild {
                        grow: 1.0,
                        shrink: 1.0,
                    },
                )
                .unwrap();
        }
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        let children: Vec<_> = snapshot
            .elements
            .iter()
            .filter(|element| element.owner != group)
            .collect();
        assert_eq!(children.len(), 4);
        assert!(
            children
                .iter()
                .all(|child| (child.rect[2] - 50.0).abs() < 1e-4)
        );
    }
    #[test]
    fn wrap_rows_shrink_even_with_grow_requested() {
        let mut scene = SceneGraph::new(3);
        let group = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                group,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                group,
                UiLayoutGroup {
                    direction: UiLayoutDirection::Horizontal,
                    align: UiLayoutAlign::Start,
                    justify: UiLayoutJustify::Start,
                    spacing: 0.0,
                    padding: 0.0,
                    wrap: true,
                    columns: 0,
                    auto_size: false,
                },
            )
            .unwrap();
        for _ in 0..2 {
            let child = scene
                .spawn(Some(group), voxy_scene::Transform::default())
                .unwrap();
            scene
                .insert_component(
                    child,
                    UiElement {
                        origin: [0.0; 2],
                        size: [1.2; 2],
                        color: [1.0; 4],
                        layer: 0,
                        enabled: true,
                        action: None,
                        text: None,
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    child,
                    UiLayoutChild {
                        grow: 1.0,
                        shrink: 1.0,
                    },
                )
                .unwrap();
        }
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        let children: Vec<_> = snapshot
            .elements
            .iter()
            .filter(|element| element.owner != group)
            .collect();
        assert_eq!(children.len(), 2);
        assert!((children[0].rect[2] - 100.0).abs() < 1e-4);
        assert!((children[1].rect[2] - 100.0).abs() < 1e-4);
    }
}

#[cfg(test)]
mod text_input_schema_tests {
    use super::*;
    use voxy_scene::{SceneGraph, Transform};

    fn input_scene(input: UiTextInput) -> (SceneGraph, NodeId) {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut element = tests::element(None);
        element.text = Some(UiText {
            font: "interface".into(),
            content: input.text.clone(),
            size: 20.0,
            color: [1.0; 4],
        });
        scene.insert_component(owner, element).unwrap();
        scene.insert_component(owner, input).unwrap();
        (scene, owner)
    }

    #[test]
    fn text_input_legacy_json_is_byte_identical_and_new_fields_use_serde_defaults() {
        let legacy: UiTextInput = serde_json::from_str(r#"{"text":"AB","max_bytes":64}"#).unwrap();
        assert_eq!(legacy.text, "AB");
        assert_eq!(legacy.max_bytes, 64);
        assert_eq!(legacy.placeholder, None);
        assert!(!legacy.read_only);
        assert_eq!(
            legacy.placeholder_color,
            DEFAULT_UI_TEXT_INPUT_PLACEHOLDER_COLOR
        );
        assert_eq!(
            serde_json::to_string(&legacy).unwrap(),
            r#"{"text":"AB","max_bytes":64}"#
        );

        let full: UiTextInput = serde_json::from_str(
            r#"{"text":"","max_bytes":64,"placeholder":"Enter name","read_only":true,"placeholder_color":[0.25,0.5,0.75,0.5]}"#,
        )
        .unwrap();
        assert!(full.valid());
        assert_eq!(
            serde_json::to_value(&full).unwrap(),
            serde_json::json!({
                "text": "",
                "max_bytes": 64,
                "placeholder": "Enter name",
                "read_only": true,
                "placeholder_color": [0.25, 0.5, 0.75, 0.5]
            })
        );
        let back: UiTextInput =
            serde_json::from_value(serde_json::to_value(&full).unwrap()).unwrap();
        assert_eq!(back, full);

        // Explicit defaults are accepted and normalize back to the legacy shape.
        let defaults: UiTextInput = serde_json::from_str(
            r#"{"text":"AB","max_bytes":64,"placeholder":null,"read_only":false,"placeholder_color":[0.6,0.6,0.6,0.8]}"#,
        )
        .unwrap();
        assert_eq!(
            serde_json::to_string(&defaults).unwrap(),
            r#"{"text":"AB","max_bytes":64}"#
        );
        assert_eq!(
            UiTextInput::default().placeholder_color,
            DEFAULT_UI_TEXT_INPUT_PLACEHOLDER_COLOR
        );
        assert_eq!(UiTextInput::default().max_bytes, 256);
    }

    #[test]
    fn text_input_placeholder_and_placeholder_color_are_bounded() {
        let mut input = UiTextInput {
            placeholder: Some("hint".into()),
            max_bytes: 3,
            ..Default::default()
        };
        assert!(!input.valid(), "placeholder must fit max_bytes");
        input.placeholder = Some("hit".into());
        assert!(input.valid());
        input.placeholder = Some("a\nb".into());
        assert!(!input.valid());
        input.placeholder = Some("hit".into());
        input.placeholder_color = [0.0, f32::NAN, 0.0, 1.0];
        assert!(!input.valid());
        input.placeholder_color = [0.0, 0.0, 1.5, 1.0];
        assert!(!input.valid());
        input.placeholder_color = DEFAULT_UI_TEXT_INPUT_PLACEHOLDER_COLOR;
        input.read_only = true;
        assert!(input.valid());

        let (invalid, _) = input_scene(UiTextInput {
            placeholder: Some("long".into()),
            max_bytes: 3,
            ..Default::default()
        });
        assert!(extract_scene_ui(&invalid, [100.0; 2], 1).is_err());
        let (invalid_color, _) = input_scene(UiTextInput {
            placeholder: Some("ok".into()),
            max_bytes: 8,
            placeholder_color: [1.2, 0.0, 0.0, 1.0],
            ..Default::default()
        });
        assert!(extract_scene_ui(&invalid_color, [100.0; 2], 1).is_err());
    }

    #[test]
    fn extraction_keeps_placeholder_and_read_only_as_authored_descriptors() {
        let (scene, owner) = input_scene(UiTextInput {
            text: "Pilot".into(),
            max_bytes: 32,
            placeholder: Some("Callsign".into()),
            read_only: true,
            placeholder_color: [0.25, 0.5, 0.75, 1.0],
            content_type: UiTextInputContentType::Standard,
        });
        let snapshot = extract_scene_ui(&scene, [100.0; 2], 1).unwrap();
        let element = snapshot
            .elements
            .iter()
            .find(|element| element.owner == owner)
            .unwrap();
        let input = element.text_input.as_ref().unwrap();
        assert_eq!(input.placeholder.as_deref(), Some("Callsign"));
        assert!(input.read_only);
        assert_eq!(input.placeholder_color, [0.25, 0.5, 0.75, 1.0]);
        assert!(!element.text_input_placeholder_active);
        assert_eq!(element.descriptor.text.as_ref().unwrap().content, "Pilot");
        assert_eq!(snapshot, extract_scene_ui(&scene, [100.0; 2], 1).unwrap());
    }

    #[test]
    fn placeholder_text_counts_toward_the_scene_ui_text_budget() {
        let mut scene = SceneGraph::new(17);
        for _ in 0..17 {
            let owner = scene.spawn(None, Transform::default()).unwrap();
            let mut element = tests::element(None);
            element.text = Some(UiText {
                font: "interface".into(),
                content: String::new(),
                size: 16.0,
                color: [1.0; 4],
            });
            scene.insert_component(owner, element).unwrap();
            scene
                .insert_component(
                    owner,
                    UiTextInput {
                        max_bytes: 4096,
                        placeholder: Some("x".repeat(4096)),
                        ..Default::default()
                    },
                )
                .unwrap();
        }
        assert!(extract_scene_ui(&scene, [100.0; 2], 32).is_err());
    }

    #[test]
    fn ui_scroll_inertia_and_elasticity_fields_default_and_validate_with_legacy_json_unchanged() {
        let legacy: UiScroll = serde_json::from_str(r#"{"offset":[1.0,2.0],"zoom":1.5}"#).unwrap();
        assert!(!legacy.inertia);
        assert_eq!(legacy.elasticity, 0.0);
        assert_eq!(
            legacy.deceleration_rate,
            UI_SCROLL_DEFAULT_DECELERATION_RATE
        );
        assert_eq!(
            legacy,
            UiScroll {
                offset: [1.0, 2.0],
                zoom: 1.5,
                ..Default::default()
            }
        );
        assert_eq!(
            serde_json::to_value(legacy).unwrap(),
            serde_json::json!({"offset": [1.0, 2.0], "zoom": 1.5}),
            "default inertia fields must not change the legacy serialized shape"
        );
        let enabled: UiScroll =
            serde_json::from_str(r#"{"inertia":true,"deceleration_rate":0.5}"#).unwrap();
        assert!(enabled.inertia);
        assert_eq!(enabled.deceleration_rate, 0.5);
        assert_eq!(enabled.elasticity, 0.0);
        assert_eq!(enabled.offset, [0.0; 2]);
        assert_eq!(enabled.zoom, 1.0);
        assert!(enabled.valid());
        let elastic: UiScroll = serde_json::from_str(r#"{"elasticity":0.25}"#).unwrap();
        assert_eq!(elastic.elasticity, 0.25);
        assert_eq!(
            serde_json::to_value(elastic).unwrap(),
            serde_json::json!({
                "offset": [0.0, 0.0],
                "zoom": 1.0,
                "elasticity": 0.25
            }),
            "non-default elasticity serializes; offset/zoom keep their legacy shape"
        );
        for rate in [0.0, 0.135, 1.0] {
            let scroll = UiScroll {
                deceleration_rate: rate,
                ..enabled
            };
            assert!(scroll.valid(), "deceleration_rate={rate} must be valid");
        }
        for rate in [-0.01, 1.01, f32::NAN, f32::INFINITY] {
            let scroll = UiScroll {
                deceleration_rate: rate,
                ..enabled
            };
            assert!(!scroll.valid(), "deceleration_rate={rate} must be rejected");
        }
        for elasticity in [0.0, 0.25, 1.0] {
            let scroll = UiScroll {
                elasticity,
                ..enabled
            };
            assert!(scroll.valid(), "elasticity={elasticity} must be valid");
        }
        for elasticity in [-0.01, 1.01, f32::NAN, f32::INFINITY] {
            let scroll = UiScroll {
                elasticity,
                ..enabled
            };
            assert!(!scroll.valid(), "elasticity={elasticity} must be rejected");
        }
    }
}
