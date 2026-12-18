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

/// Read-only progress state in a validated `[min, max]` range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProgressBar {
    value: f32,
    min: f32,
    max: f32,
    enabled: bool,
}

impl ProgressBar {
    /// # Errors
    /// Rejects nonfinite/inverted ranges and an out-of-range value.
    pub fn new(value: f32, min: f32, max: f32, enabled: bool) -> Result<Self, UiError> {
        let bar = Self {
            value,
            min,
            max,
            enabled,
        };
        if bar.value.is_finite()
            && bar.min.is_finite()
            && bar.max.is_finite()
            && bar.min < bar.max
            && (bar.min..=bar.max).contains(&bar.value)
        {
            Ok(bar)
        } else {
            Err(UiError::InvalidValue)
        }
    }

    #[must_use]
    pub fn value(&self) -> f32 {
        self.value
    }

    #[must_use]
    pub fn fraction(&self) -> f32 {
        ((self.value - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
    }

    /// # Errors
    /// Rejects nonfinite or out-of-range values without changing the old value.
    pub fn set_value(&mut self, value: f32) -> Result<(), UiError> {
        if !value.is_finite() || !(self.min..=self.max).contains(&value) {
            return Err(UiError::InvalidValue);
        }
        self.value = value;
        Ok(())
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    #[must_use]
    pub fn state(&self) -> WidgetState {
        if self.enabled {
            WidgetState::Normal
        } else {
            WidgetState::Disabled
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextInput {
    text: String,
    cursor: usize,
    anchor: usize,
    max_bytes: usize,
    character_limit: Option<usize>,
    enabled: bool,
    history: Vec<(String, usize, usize)>,
    redo: Vec<(String, usize, usize)>,
}

impl TextInput {
    #[must_use]
    pub fn new(max_bytes: usize) -> Self {
        Self {
            text: String::new(),
            cursor: 0,
            anchor: 0,
            max_bytes: max_bytes.max(1),
            character_limit: None,
            enabled: true,
            history: Vec::new(),
            redo: Vec::new(),
        }
    }

    /// Update the byte budget without discarding the current selection.
    /// # Errors
    /// Leaves the field untouched if the current value would no longer fit.
    pub fn set_max_bytes(&mut self, max_bytes: usize) -> Result<(), UiError> {
        if max_bytes == 0 || self.text.len() > max_bytes {
            return Err(UiError::Capacity);
        }
        if max_bytes < self.max_bytes {
            // Undo/redo must never reintroduce text that exceeds the new limit.
            self.history.retain(|old| old.0.len() <= max_bytes);
            self.redo.retain(|old| old.0.len() <= max_bytes);
        }
        self.max_bytes = max_bytes;
        Ok(())
    }

    /// Update the optional raw Unicode scalar limit (`None` = unlimited).
    /// Undo/redo snapshots over the new limit are dropped just like
    /// [`Self::set_max_bytes`], and the current value must already fit.
    /// # Errors
    /// Leaves the field untouched if the current scalar count exceeds `limit`.
    pub fn set_character_limit(&mut self, limit: Option<usize>) -> Result<(), UiError> {
        if let Some(limit) = limit {
            if self.text.chars().count() > limit {
                return Err(UiError::Capacity);
            }
            // Undo/redo must never reintroduce text over the scalar limit.
            self.history.retain(|old| old.0.chars().count() <= limit);
            self.redo.retain(|old| old.0.chars().count() <= limit);
        }
        self.character_limit = limit;
        Ok(())
    }

    fn within_character_limit(&self, text: &str) -> bool {
        self.character_limit
            .is_none_or(|limit| text.chars().count() <= limit)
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

    /// Sets both UTF-8 byte positions together, preserving the selection direction.
    pub fn set_selection(&mut self, anchor: usize, cursor: usize) -> bool {
        if !self.enabled
            || !self.text.is_char_boundary(anchor)
            || !self.text.is_char_boundary(cursor)
        {
            return false;
        }
        self.anchor = anchor;
        self.cursor = cursor;
        true
    }

    #[must_use]
    pub fn selected_text(&self) -> Option<&str> {
        self.selection().map(|(start, end)| &self.text[start..end])
    }

    fn snapshot(&self) -> (String, usize, usize) {
        (self.text.clone(), self.cursor, self.anchor)
    }

    fn push_history(&mut self) {
        if self.history.len() >= 64 {
            self.history.remove(0);
        }
        self.history.push(self.snapshot());
        self.redo.clear();
    }

    fn restore(&mut self, snapshot: (String, usize, usize)) -> bool {
        self.text = snapshot.0;
        self.cursor = snapshot.1;
        self.anchor = snapshot.2;
        true
    }

    /// Reverts the last text edit, returning whether anything changed.
    pub fn undo(&mut self) -> bool {
        if !self.enabled {
            return false;
        }
        let Some(previous) = self.history.pop() else {
            return false;
        };
        let current = self.snapshot();
        self.redo.push(current);
        self.restore(previous)
    }

    /// Reapplies the last undone text edit, returning whether anything changed.
    pub fn redo(&mut self) -> bool {
        if !self.enabled {
            return false;
        }
        let Some(next) = self.redo.pop() else {
            return false;
        };
        let current = self.snapshot();
        self.history.push(current);
        self.restore(next)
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
    /// Rejects text above the byte or character budget.
    pub fn set_text(&mut self, text: impl Into<String>) -> Result<(), UiError> {
        let text = text.into();
        if text.len() > self.max_bytes || !self.within_character_limit(&text) {
            return Err(UiError::Capacity);
        }
        self.text = text;
        self.cursor = self.text.len();
        self.anchor = self.cursor;
        Ok(())
    }

    /// Inserts text at the cursor, replacing a selection.
    /// # Errors
    /// Rejects enabled input above the byte or character budget.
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
        let new_chars = self.text[..start].chars().count()
            + self.text[end..].chars().count()
            + value.chars().count();
        if self.character_limit.is_some_and(|limit| new_chars > limit) {
            return Err(UiError::Capacity);
        }
        self.push_history();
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
            self.push_history();
            self.text.replace_range(start..end, "");
            self.cursor = start;
            self.anchor = start;
            return true;
        }
        let Some(previous) = self.text[..self.cursor].char_indices().next_back() else {
            return false;
        };
        self.push_history();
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
            self.push_history();
            self.text.replace_range(start..end, "");
            self.cursor = start;
            self.anchor = start;
            return true;
        }
        let Some(next) = self.text[self.cursor..].chars().next() else {
            return false;
        };
        self.push_history();
        self.text
            .replace_range(self.cursor..self.cursor + next.len_utf8(), "");
        true
    }

    /// Deletes the selection or the previous word.
    pub fn delete_word_left(&mut self) -> bool {
        if !self.enabled {
            return false;
        }
        if let Some((start, end)) = self.selection() {
            self.push_history();
            self.text.replace_range(start..end, "");
            self.cursor = start;
            self.anchor = start;
            return true;
        }
        let mut start = self.cursor;
        while let Some((index, character)) = self.text[..start].char_indices().next_back() {
            if !character.is_whitespace() {
                break;
            }
            start = index;
        }
        while let Some((index, character)) = self.text[..start].char_indices().next_back() {
            if character.is_whitespace() {
                break;
            }
            start = index;
        }
        if start == self.cursor {
            return false;
        }
        self.push_history();
        self.text.replace_range(start..self.cursor, "");
        self.cursor = start;
        self.anchor = start;
        true
    }

    /// Deletes the selection or the next word.
    pub fn delete_word_right(&mut self) -> bool {
        if !self.enabled {
            return false;
        }
        if let Some((start, end)) = self.selection() {
            self.push_history();
            self.text.replace_range(start..end, "");
            self.cursor = start;
            self.anchor = start;
            return true;
        }
        let mut end = self.cursor;
        while let Some(character) = self.text[end..].chars().next() {
            if !character.is_whitespace() {
                break;
            }
            end += character.len_utf8();
        }
        while let Some(character) = self.text[end..].chars().next() {
            if character.is_whitespace() {
                break;
            }
            end += character.len_utf8();
        }
        if end == self.cursor {
            return false;
        }
        self.push_history();
        self.text.replace_range(self.cursor..end, "");
        true
    }

    /// Cuts the current selection, returning the removed text.
    pub fn cut(&mut self) -> Option<String> {
        if !self.enabled {
            return None;
        }
        let (start, end) = self.selection()?;
        let text = self.text[start..end].to_owned();
        self.push_history();
        self.text.replace_range(start..end, "");
        self.cursor = start;
        self.anchor = start;
        Some(text)
    }

    /// Moves the cursor by one word to the left; `select` extends the selection.
    pub fn move_word_left(&mut self, select: bool) {
        if !self.enabled {
            return;
        }
        let mut start = self.cursor;
        while let Some((index, character)) = self.text[..start].char_indices().next_back() {
            if !character.is_whitespace() {
                break;
            }
            start = index;
        }
        while let Some((index, character)) = self.text[..start].char_indices().next_back() {
            if character.is_whitespace() {
                break;
            }
            start = index;
        }
        self.cursor = start;
        if !select {
            self.anchor = start;
        }
    }

    /// Moves the cursor by one word to the right; `select` extends the selection.
    pub fn move_word_right(&mut self, select: bool) {
        if !self.enabled {
            return;
        }
        let mut end = self.cursor;
        while let Some(character) = self.text[end..].chars().next() {
            if !character.is_whitespace() {
                break;
            }
            end += character.len_utf8();
        }
        while let Some(character) = self.text[end..].chars().next() {
            if character.is_whitespace() {
                break;
            }
            end += character.len_utf8();
        }
        self.cursor = end;
        if !select {
            self.anchor = end;
        }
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

    /// Moves the caret to the start of the current hard line: byte 0 for a
    /// single-line value, or the byte after the previous `\n` for multiline
    /// text. `select` extends the selection from the existing anchor.
    pub fn home(&mut self, select: bool) {
        if self.enabled {
            let start = self.text[..self.cursor]
                .rfind('\n')
                .map_or(0, |newline| newline + 1);
            self.cursor = start;
            if !select {
                self.anchor = start;
            }
        }
    }

    /// Moves the caret to the end of the current hard line: the next `\n`
    /// (exclusive) or the end of the value. `select` extends the selection
    /// from the existing anchor.
    pub fn end(&mut self, select: bool) {
        if self.enabled {
            let end = self.text[self.cursor..]
                .find('\n')
                .map_or(self.text.len(), |newline| self.cursor + newline);
            self.cursor = end;
            if !select {
                self.anchor = end;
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
        if !self.text.is_empty() {
            self.push_history();
        }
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

    #[test]
    fn progress_bar_validates_and_clamps_fraction() {
        let mut bar = ProgressBar::new(5.0, 0.0, 10.0, true).unwrap();
        assert!((bar.fraction() - 0.5).abs() < f32::EPSILON);
        assert_eq!(bar.set_value(11.0), Err(UiError::InvalidValue));
        assert_eq!(bar.value(), 5.0);
        bar.set_value(10.0).unwrap();
        assert!((bar.fraction() - 1.0).abs() < f32::EPSILON);
        bar.set_enabled(false);
        assert_eq!(bar.state(), WidgetState::Disabled);
        assert!(ProgressBar::new(1.0, 0.0, 0.0, true).is_err());
    }
    #[test]
    fn text_input_cut_removes_selection() {
        let mut input = TextInput::new(32);
        input.set_text("abcd").unwrap();
        input.select_all();
        assert_eq!(input.cut().as_deref(), Some("abcd"));
        assert_eq!(input.text(), "");
        assert_eq!(input.cut(), None);
    }
    #[test]
    fn text_input_deletes_words_on_both_sides() {
        let mut input = TextInput::new(64);
        input.set_text("alpha beta  gamma").unwrap();
        assert!(input.delete_word_left());
        assert_eq!(input.text(), "alpha beta  ");
        input.home(false);
        assert!(input.delete_word_right());
        assert_eq!(input.text(), " beta  ");
    }
    #[test]
    fn text_input_undo_redo_restores_edits_and_cursor() {
        let mut input = TextInput::new(32);
        input.set_text("ab").unwrap();
        input.insert("c").unwrap();
        assert_eq!(input.text(), "abc");
        assert!(input.undo());
        assert_eq!(input.text(), "ab");
        assert!(input.redo());
        assert_eq!(input.text(), "abc");
        input.select_all();
        input.cut();
        assert!(input.undo());
        assert_eq!(input.text(), "abc");
        assert!(input.redo());
        assert_eq!(input.text(), "");
    }
    #[test]
    fn text_input_moves_by_words() {
        let mut input = TextInput::new(64);
        input.set_text("alpha beta gamma").unwrap();
        input.move_word_left(false);
        assert_eq!(input.cursor(), 11);
        input.move_word_left(false);
        assert_eq!(input.cursor(), 6);
        input.move_word_right(true);
        assert_eq!(input.cursor(), 10);
        assert_eq!(input.selected_text(), Some("beta"));
    }

    #[test]
    fn text_input_character_limit_counts_scalars_prunes_history_and_keeps_byte_budget() {
        let mut input = TextInput::new(32);
        input.set_text("a猫").unwrap();
        assert_eq!(input.set_character_limit(Some(1)), Err(UiError::Capacity));
        assert_eq!(
            input.text(),
            "a猫",
            "a too-small limit leaves the value untouched"
        );
        input.set_character_limit(Some(2)).unwrap();
        assert_eq!(input.insert("x"), Err(UiError::Capacity));
        input.select_all();
        assert_eq!(input.insert("猫😊"), Ok(true));
        assert_eq!(input.text(), "猫😊");
        assert!(input.undo());
        assert_eq!(input.text(), "a猫");
        assert!(input.redo());
        assert_eq!(input.text(), "猫😊");
        input.set_character_limit(None).unwrap();
        assert_eq!(input.insert("x"), Ok(true));
        assert_eq!(input.text(), "猫😊x");

        // The scalar limit and max_bytes stay independent.
        let mut bytes = TextInput::new(4);
        bytes.set_character_limit(Some(3)).unwrap();
        assert_eq!(bytes.insert("猫😊"), Err(UiError::Capacity));
        assert_eq!(bytes.insert("猫"), Ok(true));
        assert_eq!(bytes.insert("a"), Ok(true));
        assert_eq!(bytes.text(), "猫a");
        assert_eq!(bytes.insert("b"), Err(UiError::Capacity));
        assert_eq!(bytes.text(), "猫a");

        // Shrinking the scalar limit drops over-limit undo/redo snapshots and
        // never lets undo reintroduce them.
        let mut history = TextInput::new(64);
        history.insert("abc").unwrap();
        history.insert("d").unwrap();
        assert!(history.backspace());
        assert_eq!(history.set_character_limit(Some(3)), Ok(()));
        assert!(history.undo());
        assert_eq!(history.text(), "abc");
        assert!(history.undo());
        assert_eq!(history.text(), "");
        assert!(
            !history.undo(),
            "the four-scalar snapshot was dropped by the new limit"
        );
        assert!(history.redo());
        assert_eq!(history.text(), "abc");

        let mut text = TextInput::new(32);
        text.set_character_limit(Some(2)).unwrap();
        assert_eq!(text.set_text("abc"), Err(UiError::Capacity));
        assert_eq!(text.text(), "");
        assert!(text.set_text("猫😊").is_ok());
        text.set_character_limit(Some(1)).unwrap_err();
        assert_eq!(text.text(), "猫😊");
    }

    #[test]
    fn text_input_home_end_move_within_the_current_hard_line() {
        let mut input = TextInput::new(64);
        input.set_text("ab\ncd\nef").unwrap();
        assert_eq!(input.cursor(), 8);
        input.home(false);
        assert_eq!(input.cursor(), 6, "Home goes after the previous newline");
        input.end(false);
        assert_eq!(input.cursor(), 8, "End stops before the next newline");
        input.home(false);
        input.move_left(false); // before the newline at byte 5
        assert_eq!(input.cursor(), 5);
        input.home(false);
        assert_eq!(input.cursor(), 3);
        input.end(false);
        assert_eq!(input.cursor(), 5, "End stays before the newline");
        input.set_selection(3, 3);
        input.end(true);
        assert_eq!(input.selected_text(), Some("cd"));
        input.home(true);
        assert_eq!(input.cursor(), 3);
        assert_eq!(input.selected_text(), None);
        // Empty lines are addressed byte-exactly.
        input.set_text("a\n\nb").unwrap();
        input.set_selection(2, 2);
        input.home(false);
        assert_eq!(input.cursor(), 2);
        input.end(false);
        assert_eq!(input.cursor(), 2);
        input.set_selection(3, 3);
        input.home(false);
        assert_eq!(input.cursor(), 3);
        input.end(false);
        assert_eq!(input.cursor(), 4);
        // Trailing newline has an empty final line whose Home/End is its start.
        input.set_text("ab\n").unwrap();
        input.home(false);
        assert_eq!(input.cursor(), 3);
        input.end(false);
        assert_eq!(input.cursor(), 3);
        input.set_selection(1, 1);
        input.end(false);
        assert_eq!(input.cursor(), 2);
        // Legacy single-line values are unchanged.
        input.set_text("alpha beta gamma").unwrap();
        input.home(false);
        assert_eq!(input.cursor(), 0);
        input.end(false);
        assert_eq!(input.cursor(), input.text().len());
        // Left/Right cross a newline as one character and keep selecting.
        input.set_text("a\nb").unwrap();
        input.set_selection(1, 1);
        input.move_right(false);
        assert_eq!(input.cursor(), 2);
        input.move_right(false);
        assert_eq!(input.cursor(), 3);
        input.move_left(false);
        assert_eq!(input.cursor(), 2);
        input.move_left(false);
        assert_eq!(input.cursor(), 1);
        input.move_left(false);
        assert_eq!(input.cursor(), 0);
        input.set_selection(0, 0);
        input.move_right(true);
        input.move_right(true);
        assert_eq!(input.selected_text(), Some("a\n"));
    }
}
