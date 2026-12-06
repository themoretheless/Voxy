//! Platform-neutral widget state machines.
//!
//! Rendering, layout and native event adapters stay separate: these types own
//! only enabled/hover/press/drag state and validated values. A caller drives
//! them from [`crate::PointerRouter`] events or keyboard actions and draws the
//! resulting state. Slider geometry is a logical `[x, y, width, height]` rect;
//! text editing uses UTF-8 byte offsets on character boundaries.
use crate::UiError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidgetState {
    Normal,
    Hovered,
    Pressed,
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Button {
    enabled: bool,
    hovered: bool,
    pressed: bool,
}

impl Button {
    #[must_use]
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            hovered: false,
            pressed: false,
        }
    }

    #[must_use]
    pub fn state(&self) -> WidgetState {
        if !self.enabled {
            WidgetState::Disabled
        } else if self.pressed {
            WidgetState::Pressed
        } else if self.hovered {
            WidgetState::Hovered
        } else {
            WidgetState::Normal
        }
    }

    pub fn set_hovered(&mut self, hovered: bool) {
        self.hovered = hovered && self.enabled;
        if !self.hovered {
            self.pressed = false;
        }
    }

    /// Returns whether the press is consumed by the button.
    pub fn pointer_press(&mut self) -> bool {
        if !self.enabled {
            return false;
        }
        self.pressed = true;
        true
    }

    /// Returns `true` only for a press released while still hovered.
    pub fn pointer_release(&mut self) -> bool {
        let clicked = self.enabled && self.pressed && self.hovered;
        self.pressed = false;
        clicked
    }

    pub fn cancel(&mut self) {
        self.pressed = false;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Checkbox {
    enabled: bool,
    hovered: bool,
    pressed: bool,
    checked: bool,
}

impl Checkbox {
    #[must_use]
    pub fn new(checked: bool, enabled: bool) -> Self {
        Self {
            enabled,
            hovered: false,
            pressed: false,
            checked,
        }
    }

    #[must_use]
    pub fn checked(&self) -> bool {
        self.checked
    }

    pub fn set_checked(&mut self, checked: bool) {
        self.checked = checked;
    }

    #[must_use]
    pub fn state(&self) -> WidgetState {
        if !self.enabled {
            WidgetState::Disabled
        } else if self.pressed {
            WidgetState::Pressed
        } else if self.hovered {
            WidgetState::Hovered
        } else {
            WidgetState::Normal
        }
    }

    pub fn set_hovered(&mut self, hovered: bool) {
        self.hovered = hovered && self.enabled;
        if !self.hovered {
            self.pressed = false;
        }
    }

    pub fn pointer_press(&mut self) -> bool {
        if !self.enabled {
            return false;
        }
        self.pressed = true;
        true
    }

    /// Returns whether the click toggled the checkbox.
    pub fn pointer_release(&mut self) -> bool {
        let toggled = self.enabled && self.pressed && self.hovered;
        self.pressed = false;
        if toggled {
            self.checked = !self.checked;
        }
        toggled
    }

    pub fn cancel(&mut self) {
        self.pressed = false;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slider {
    enabled: bool,
    dragging: bool,
    min: f32,
    max: f32,
    step: f32,
    value: f32,
}

impl Slider {
    /// # Errors
    /// Rejects nonfinite/inverted ranges, negative steps and values outside the range.
    pub fn new(value: f32, min: f32, max: f32, step: f32, enabled: bool) -> Result<Self, UiError> {
        if !value.is_finite()
            || !min.is_finite()
            || !max.is_finite()
            || !step.is_finite()
            || min >= max
            || step < 0.0
            || value < min
            || value > max
        {
            return Err(UiError::InvalidValue);
        }
        Ok(Self {
            enabled,
            dragging: false,
            min,
            max,
            step,
            value,
        })
    }

    #[must_use]
    pub fn value(&self) -> f32 {
        self.value
    }

    #[must_use]
    pub fn min(&self) -> f32 {
        self.min
    }

    #[must_use]
    pub fn max(&self) -> f32 {
        self.max
    }

    #[must_use]
    pub fn step(&self) -> f32 {
        self.step
    }

    #[must_use]
    pub fn normalized(&self) -> f32 {
        (self.value - self.min) / (self.max - self.min)
    }

    #[must_use]
    pub fn dragging(&self) -> bool {
        self.dragging
    }

    /// Sets and quantizes a value; returns whether the stored value changed.
    pub fn set_value(&mut self, value: f32) -> bool {
        if !value.is_finite() {
            return false;
        }
        let mut value = value.clamp(self.min, self.max);
        if self.step > 0.0 {
            value = self.min + ((value - self.min) / self.step).round() * self.step;
            value = value.clamp(self.min, self.max);
        }
        let changed = value != self.value;
        self.value = value;
        changed
    }

    /// Applies a pointer x against `[x, y, width, height]`; returns consumed.
    /// # Errors
    /// Rejects nonfinite or empty geometry.
    pub fn pointer_press(&mut self, x: f32, rect: [f32; 4]) -> Result<bool, UiError> {
        if !self.enabled {
            return Ok(false);
        }
        self.dragging = true;
        self.pointer_move(x, rect)?;
        Ok(true)
    }

    /// Updates the value while dragging; returns whether it changed.
    /// # Errors
    /// Rejects nonfinite or empty geometry.
    pub fn pointer_move(&mut self, x: f32, rect: [f32; 4]) -> Result<bool, UiError> {
        if !rect.iter().all(|value| value.is_finite())
            || rect[2] <= 0.0
            || rect[3] <= 0.0
            || !x.is_finite()
        {
            return Err(UiError::InvalidGeometry);
        }
        if !self.dragging || !self.enabled {
            return Ok(false);
        }
        let fraction = ((x - rect[0]) / rect[2]).clamp(0.0, 1.0);
        Ok(self.set_value(self.min + fraction * (self.max - self.min)))
    }

    /// Ends dragging; returns whether a drag was active.
    pub fn pointer_release(&mut self) -> bool {
        let was_dragging = self.dragging;
        self.dragging = false;
        was_dragging
    }

    /// Moves by one step, or one percent of the range when step is zero.
    pub fn key_step(&mut self, direction: i8) -> bool {
        if !self.enabled || direction == 0 {
            return false;
        }
        let delta = if self.step > 0.0 {
            self.step
        } else {
            (self.max - self.min) * 0.01
        };
        self.set_value(self.value + f32::from(direction.signum()) * delta)
    }

    pub fn cancel(&mut self) {
        self.dragging = false;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextInput {
    text: String,
    cursor: usize,
    anchor: usize,
    max_bytes: usize,
    enabled: bool,
}

impl TextInput {
    #[must_use]
    pub fn new(max_bytes: usize) -> Self {
        Self {
            text: String::new(),
            cursor: 0,
            anchor: 0,
            max_bytes: max_bytes.max(1),
            enabled: true,
        }
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    #[must_use]
    pub fn selection(&self) -> Option<(usize, usize)> {
        (self.cursor != self.anchor).then_some({
            if self.cursor < self.anchor {
                (self.cursor, self.anchor)
            } else {
                (self.anchor, self.cursor)
            }
        })
    }

    #[must_use]
    pub fn selected_text(&self) -> Option<&str> {
        self.selection().map(|(start, end)| &self.text[start..end])
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    #[must_use]
    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Replaces all text, placing the cursor at the end.
    /// # Errors
    /// Rejects text above the byte budget.
    pub fn set_text(&mut self, text: impl Into<String>) -> Result<(), UiError> {
        let text = text.into();
        if text.len() > self.max_bytes {
            return Err(UiError::Capacity);
        }
        self.text = text;
        self.cursor = self.text.len();
        self.anchor = self.cursor;
        Ok(())
    }

    /// Inserts text at the cursor, replacing a selection.
    /// # Errors
    /// Rejects enabled input above the byte budget.
    pub fn insert(&mut self, value: &str) -> Result<bool, UiError> {
        if !self.enabled || value.is_empty() {
            return Ok(false);
        }
        let start = self.selection().map_or(self.cursor, |(start, _)| start);
        let end = self.selection().map_or(self.cursor, |(_, end)| end);
        let new_len = self
            .text
            .len()
            .saturating_sub(end - start)
            .checked_add(value.len())
            .ok_or(UiError::Capacity)?;
        if new_len > self.max_bytes {
            return Err(UiError::Capacity);
        }
        self.text.replace_range(start..end, value);
        self.cursor = start + value.len();
        self.anchor = self.cursor;
        Ok(true)
    }

    /// Deletes the selection or the previous character; returns whether text changed.
    pub fn backspace(&mut self) -> bool {
        if !self.enabled {
            return false;
        }
        if let Some((start, end)) = self.selection() {
            self.text.replace_range(start..end, "");
            self.cursor = start;
            self.anchor = start;
            return true;
        }
        let Some(previous) = self.text[..self.cursor].char_indices().next_back() else {
            return false;
        };
        self.text.replace_range(previous.0..self.cursor, "");
        self.cursor = previous.0;
        self.anchor = self.cursor;
        true
    }

    /// Deletes the selection or the next character; returns whether text changed.
    pub fn delete(&mut self) -> bool {
        if !self.enabled {
            return false;
        }
        if let Some((start, end)) = self.selection() {
            self.text.replace_range(start..end, "");
            self.cursor = start;
            self.anchor = start;
            return true;
        }
        let Some(next) = self.text[self.cursor..].chars().next() else {
            return false;
        };
        self.text
            .replace_range(self.cursor..self.cursor + next.len_utf8(), "");
        true
    }

    /// Moves the cursor by one character; `select` extends the selection.
    pub fn move_left(&mut self, select: bool) {
        if !self.enabled {
            return;
        }
        if !select && let Some((start, _)) = self.selection() {
            self.cursor = start;
            self.anchor = start;
            return;
        }
        if let Some((index, _)) = self.text[..self.cursor].char_indices().next_back() {
            self.cursor = index;
            if !select {
                self.anchor = index;
            }
        }
    }

    /// Moves the cursor by one character; `select` extends the selection.
    pub fn move_right(&mut self, select: bool) {
        if !self.enabled {
            return;
        }
        if !select && let Some((_, end)) = self.selection() {
            self.cursor = end;
            self.anchor = end;
            return;
        }
        if let Some(character) = self.text[self.cursor..].chars().next() {
            self.cursor += character.len_utf8();
            if !select {
                self.anchor = self.cursor;
            }
        }
    }

    pub fn home(&mut self, select: bool) {
        if self.enabled {
            self.cursor = 0;
            if !select {
                self.anchor = 0;
            }
        }
    }

    pub fn end(&mut self, select: bool) {
        if self.enabled {
            self.cursor = self.text.len();
            if !select {
                self.anchor = self.cursor;
            }
        }
    }

    pub fn select_all(&mut self) {
        if self.enabled {
            self.anchor = 0;
            self.cursor = self.text.len();
        }
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.cursor = 0;
        self.anchor = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_requires_press_and_hover_for_click() {
        let mut button = Button::new(true);
        assert_eq!(button.state(), WidgetState::Normal);
        button.set_hovered(true);
        assert_eq!(button.state(), WidgetState::Hovered);
        assert!(button.pointer_press());
        assert_eq!(button.state(), WidgetState::Pressed);
        assert!(button.pointer_release());
        button.set_hovered(true);
        button.pointer_press();
        button.set_hovered(false);
        assert!(!button.pointer_release());
        let mut disabled = Button::new(false);
        assert!(!disabled.pointer_press());
        assert_eq!(disabled.state(), WidgetState::Disabled);
    }

    #[test]
    fn checkbox_toggles_only_on_completed_click() {
        let mut checkbox = Checkbox::new(false, true);
        checkbox.set_hovered(true);
        assert!(checkbox.pointer_press());
        assert!(checkbox.pointer_release());
        assert!(checkbox.checked());
        checkbox.set_hovered(true);
        checkbox.pointer_press();
        checkbox.set_hovered(false);
        assert!(!checkbox.pointer_release());
        assert!(checkbox.checked());
    }

    #[test]
    fn slider_quantizes_clamps_and_tracks_dragging() {
        let rect = [10.0, 0.0, 100.0, 20.0];
        let mut slider = Slider::new(0.0, 0.0, 10.0, 1.0, true).unwrap();
        assert!(slider.pointer_press(60.0, rect).unwrap());
        assert_eq!(slider.value(), 5.0);
        assert!(slider.pointer_move(135.0, rect).unwrap());
        assert_eq!(slider.value(), 10.0);
        assert!(slider.pointer_move(0.0, rect).unwrap());
        assert_eq!(slider.value(), 0.0);
        assert!(slider.key_step(1));
        assert_eq!(slider.value(), 1.0);
        assert!(slider.pointer_release());
        assert!(!slider.dragging());
        assert!(!slider.pointer_move(50.0, rect).unwrap());
        assert!(Slider::new(0.0, 1.0, 1.0, 0.0, true).is_err());
        assert!(Slider::new(f32::NAN, 0.0, 1.0, 0.0, true).is_err());
        assert!(slider.pointer_move(0.0, [0.0; 4]).is_err());
    }

    #[test]
    fn checkbox_and_slider_respect_disabled_state() {
        let mut checkbox = Checkbox::new(false, false);
        assert!(!checkbox.pointer_press());
        assert!(!checkbox.pointer_release());
        let mut slider = Slider::new(5.0, 0.0, 10.0, 0.0, false).unwrap();
        assert!(!slider.pointer_press(50.0, [0.0, 0.0, 10.0, 10.0]).unwrap());
        assert!(!slider.key_step(1));
    }

    #[test]
    fn text_input_edits_on_character_boundaries_and_respects_budget() {
        let mut input = TextInput::new(8);
        input.insert("abc").unwrap();
        input.insert("д").unwrap();
        assert_eq!(input.text(), "abcд");
        assert!(input.backspace());
        assert_eq!(input.text(), "abc");
        input.move_left(false);
        input.move_left(true);
        assert_eq!(input.selected_text(), Some("b"));
        input.insert("B").unwrap();
        assert_eq!(input.text(), "aBc");
        input.select_all();
        input.delete();
        assert!(input.text().is_empty());
        input.set_text("12345678").unwrap();
        assert_eq!(input.insert("9"), Err(UiError::Capacity));
        input.clear();
        assert_eq!(input.cursor(), 0);
    }
}
