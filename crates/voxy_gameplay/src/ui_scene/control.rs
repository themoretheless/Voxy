//! Value-control descriptors shared by scene extraction, runtime input and
//! host overlay geometry.

use crate::FocusDirection;
use crate::GameplayError;
use serde::{Deserialize, Serialize};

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

/// Value-axis direction of a slider fill/knob or progress indicator.
///
/// `LeftToRight` is the legacy default and reproduces the original geometry
/// bit-for-bit. `RightToLeft` fills from the right, `BottomToTop` from the
/// bottom and `TopToBottom` from the top; pointer mapping and slider arrow
/// keys follow the same axis. Other control kinds ignore the field.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiControlDirection {
    #[default]
    LeftToRight,
    RightToLeft,
    BottomToTop,
    TopToBottom,
}

impl UiControlDirection {
    /// Legacy default predicate used by serde to omit `direction`.
    #[must_use]
    pub fn is_left_to_right(&self) -> bool {
        *self == Self::LeftToRight
    }

    /// Whether the value axis runs vertically.
    #[must_use]
    pub fn is_vertical(self) -> bool {
        matches!(self, Self::BottomToTop | Self::TopToBottom)
    }

    /// Clamped fraction of the value axis at a logical-pixel point.
    /// `rect` is `[x, y, width, height]` in the same space as the element clip.
    #[must_use]
    pub fn value_fraction_at(self, point: [f32; 2], rect: [f32; 4]) -> f32 {
        match self {
            Self::LeftToRight => ((point[0] - rect[0]) / rect[2]).clamp(0.0, 1.0),
            Self::RightToLeft => 1.0 - ((point[0] - rect[0]) / rect[2]).clamp(0.0, 1.0),
            Self::BottomToTop => 1.0 - ((point[1] - rect[1]) / rect[3]).clamp(0.0, 1.0),
            Self::TopToBottom => ((point[1] - rect[1]) / rect[3]).clamp(0.0, 1.0),
        }
    }

    /// Signed slider increment for a spatial focus key, or `None` on the
    /// cross axis. Left/Right drive horizontal sliders and Up/Down vertical
    /// ones; `RightToLeft` and `TopToBottom` invert the sign so the knob
    /// follows the arrow: Left increments RTL and Down increments TTB (Right
    /// increments LTR and Up increments BTT).
    #[must_use]
    pub fn slider_key_delta(self, key: FocusDirection) -> Option<f32> {
        match (self, key) {
            (Self::LeftToRight, FocusDirection::Left) => Some(-1.0),
            (Self::LeftToRight, FocusDirection::Right) => Some(1.0),
            (Self::RightToLeft, FocusDirection::Left) => Some(1.0),
            (Self::RightToLeft, FocusDirection::Right) => Some(-1.0),
            (Self::BottomToTop, FocusDirection::Up) => Some(1.0),
            (Self::BottomToTop, FocusDirection::Down) => Some(-1.0),
            (Self::TopToBottom, FocusDirection::Up) => Some(-1.0),
            (Self::TopToBottom, FocusDirection::Down) => Some(1.0),
            _ => None,
        }
    }
}

/// Interactive value state attached to a [`UiElement`] node.
///
/// A checkbox owns `checked`; a slider owns `value` inside `[min, max]` with an
/// optional quantization step. `direction` selects the value axis for sliders
/// and progress indicators (default `left_to_right`); other kinds ignore it.
/// The element still supplies the visual rect, layer, action and optional label.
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
    /// Value-axis direction for the slider fill/knob and progress indicator.
    /// Other kinds ignore it; the default keeps the legacy left-to-right
    /// layout and is omitted from serialized JSON.
    #[serde(default, skip_serializing_if = "UiControlDirection::is_left_to_right")]
    pub direction: UiControlDirection,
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
            direction: UiControlDirection::LeftToRight,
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
            direction: UiControlDirection::LeftToRight,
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
            direction: UiControlDirection::LeftToRight,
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
            direction: UiControlDirection::LeftToRight,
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
            direction: UiControlDirection::LeftToRight,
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
            direction: UiControlDirection::LeftToRight,
        };
        if control.valid() {
            Ok(control)
        } else {
            Err("invalid game.ui-control.v1 descriptor".into())
        }
    }

    /// Sets [`Self::direction`] and returns the descriptor.
    #[must_use]
    pub fn with_direction(mut self, direction: UiControlDirection) -> Self {
        self.direction = direction;
        self
    }

    /// Value-axis direction for sliders and progress indicators; other kinds
    /// ignore `direction` and report [`UiControlDirection::LeftToRight`].
    #[must_use]
    pub fn value_direction(&self) -> UiControlDirection {
        match self.kind {
            UiControlKind::Slider | UiControlKind::ProgressBar => self.direction,
            _ => UiControlDirection::LeftToRight,
        }
    }

    /// Value-axis direction of a slider; non-slider controls report
    /// [`UiControlDirection::LeftToRight`].
    #[must_use]
    pub fn slider_direction(&self) -> UiControlDirection {
        if self.kind == UiControlKind::Slider {
            self.direction
        } else {
            UiControlDirection::LeftToRight
        }
    }

    /// Maps a logical-pixel point to this slider's clamped, step-quantized
    /// value using the authored [`Self::direction`]. `rect` is the element
    /// clip `[x, y, width, height]` in the same coordinate space as the overlay
    /// geometry. Non-slider controls and non-positive extents return `value`.
    #[must_use]
    pub fn slider_value_at(&self, point: [f32; 2], rect: [f32; 4]) -> f32 {
        if self.kind != UiControlKind::Slider || rect[2] <= 0.0 || rect[3] <= 0.0 {
            return self.value;
        }
        let fraction = self.direction.value_fraction_at(point, rect);
        let mut value = self.min + fraction * (self.max - self.min);
        if self.step > 0.0 {
            value = self.min + ((value - self.min) / self.step).round() * self.step;
        }
        value.clamp(self.min, self.max)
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

#[cfg(test)]
#[path = "control_tests.rs"]
mod tests;
