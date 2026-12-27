use crate::{UiDrawList, UiTexture};
use v2_math::{Color, Vec2};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(self, p: Vec2) -> bool {
        p.x >= self.x && p.x <= self.x + self.w && p.y >= self.y && p.y <= self.y + self.h
    }
}

#[derive(Clone, Debug, Default)]
pub struct UiTextState {
    pub focused_id: Option<u64>,
    pub buffer: String,
    /// The inspector shows the list of components that can be added.
    pub adding_component: bool,
    /// Values that get a mark in the inspector: component and field, or no field for all of it.
    pub changed: Vec<(String, Option<String>)>,
    /// The one of `changed` whose mark was clicked.
    pub revert: Option<(String, Option<String>)>,
}

#[derive(Clone, Debug, Default)]
pub struct UiInput {
    pub mouse_pos: Vec2,
    pub mouse_down: bool,
    pub mouse_pressed: bool,
    pub mouse_released: bool,
    pub screen_size: Vec2,
    pub typed_chars: Vec<char>,
    pub key_backspace: bool,
    pub key_enter: bool,
    pub key_escape: bool,
}

pub struct UiContext {
    pub input: UiInput,
    pub draw: UiDrawList,
    cursor_x: f32,
    cursor_y: f32,
    content_w: f32,
    panel_rect: Option<Rect>,
    pub viewport_rect: Option<Rect>,
    pub viewport_hovered: bool,
    pub any_widget_hovered: bool,
    pub clicked_text_field: bool,
}

impl UiContext {
    pub fn new(input: UiInput) -> Self {
        let w = input.screen_size.x.max(1.0) as u32;
        let h = input.screen_size.y.max(1.0) as u32;
        Self {
            input,
            draw: UiDrawList::new(w, h),
            cursor_x: 0.0,
            cursor_y: 0.0,
            content_w: 0.0,
            panel_rect: None,
            viewport_rect: None,
            viewport_hovered: false,
            any_widget_hovered: false,
            clicked_text_field: false,
        }
    }

    pub fn finish(self) -> UiDrawList {
        self.draw
    }

    pub fn begin_panel(&mut self, rect: Rect, title: &str) {
        self.draw
            .rect(rect.x, rect.y, rect.w, rect.h, Color::hex(0x161B22));
        self.draw
            .rect(rect.x, rect.y, rect.w, 28.0, Color::hex(0x1F2733));
        self.draw
            .rect_outline(rect.x, rect.y, rect.w, rect.h, 1.0, Color::hex(0x2E3846));
        self.draw.text(
            rect.x + 10.0,
            rect.y + 8.0,
            title,
            1.5,
            Color::hex(0xE6EDF3),
        );
        self.draw
            .push_clip(rect.x + 1.0, rect.y + 28.0, rect.w - 2.0, rect.h - 29.0);
        self.panel_rect = Some(rect);
        self.cursor_x = rect.x + 10.0;
        self.cursor_y = rect.y + 36.0;
        self.content_w = (rect.w - 20.0).max(20.0);
        if rect.contains(self.input.mouse_pos) {
            self.any_widget_hovered = true;
        }
    }

    pub fn end_panel(&mut self) {
        self.draw.pop_clip();
        self.panel_rect = None;
    }

    pub fn space(&mut self, px: f32) {
        self.cursor_y += px;
    }

    pub fn separator(&mut self) {
        self.draw.rect(
            self.cursor_x,
            self.cursor_y + 3.0,
            self.content_w,
            1.0,
            Color::hex(0x2A3442),
        );
        self.cursor_y += 9.0;
    }

    pub fn label(&mut self, text: &str, color: Color) {
        self.draw
            .text(self.cursor_x, self.cursor_y + 2.0, text, 1.25, color);
        self.cursor_y += 16.0;
    }

    pub fn section_header(&mut self, title: &str) {
        let r = Rect::new(
            self.cursor_x - 2.0,
            self.cursor_y,
            self.content_w + 4.0,
            22.0,
        );
        self.draw.rect(r.x, r.y, r.w, r.h, Color::hex(0x222C3A));
        self.draw.rect(r.x, r.y, 3.0, r.h, Color::hex(0x3FB950));
        self.draw
            .text(r.x + 8.0, r.y + 6.0, title, 1.25, Color::hex(0xE6EDF3));
        self.cursor_y += 26.0;
    }

    /// Section title with a cross at the right; true when the cross was clicked.
    pub fn removable_header(&mut self, title: &str) -> bool {
        let cross = Rect::new(
            self.cursor_x + self.content_w - 20.0,
            self.cursor_y + 2.0,
            18.0,
            18.0,
        );
        self.section_header(title);
        self.button_at(cross, "x", Color::hex(0x222C3A))
    }

    /// Row that steps through `options`.
    pub fn choice_row<'a>(
        &mut self,
        label: &str,
        value: &str,
        options: &[&'a str],
    ) -> Option<&'a str> {
        let y = self.cursor_y;
        let label_w = (self.content_w * 0.46).clamp(80.0, 148.0);
        self.kv_row(label, "");
        let (x, w) = (self.cursor_x + label_w, self.content_w - label_w);
        let color = Color::hex(0x212832);
        let back = self.button_at(Rect::new(x, y, 20.0, 18.0), "<", color);
        let next = self.button_at(Rect::new(x + w - 20.0, y, 20.0, 18.0), ">", color);
        let middle = self.button_at(Rect::new(x + 22.0, y, w - 44.0, 18.0), value, color);
        self.cursor_y += 2.0;
        let n = options.len();
        let at = options.iter().position(|o| *o == value)?;
        match (back, next || middle) {
            (true, _) => Some(options[(at + n - 1) % n]),
            (_, true) => Some(options[(at + 1) % n]),
            _ => None,
        }
    }

    /// Where the next row goes, to measure how much a panel holds.
    pub fn cursor_y(&self) -> f32 {
        self.cursor_y
    }

    pub fn button_at(&mut self, rect: Rect, label: &str, bg: Color) -> bool {
        let hovered = rect.contains(self.input.mouse_pos);
        if hovered {
            self.any_widget_hovered = true;
        }
        let fill = if hovered {
            Color::rgba(
                (bg.r + 0.08).min(1.0),
                (bg.g + 0.08).min(1.0),
                (bg.b + 0.08).min(1.0),
                bg.a,
            )
        } else {
            bg
        };
        self.draw.rect(rect.x, rect.y, rect.w, rect.h, fill);
        self.draw
            .rect_outline(rect.x, rect.y, rect.w, rect.h, 1.0, Color::hex(0x38465A));
        let tw = UiDrawList::text_width(label, 1.25);
        let tx = rect.x + ((rect.w - tw) * 0.5).max(4.0);
        let ty = rect.y + (rect.h - 10.0) * 0.5;
        self.draw.text(tx, ty, label, 1.25, Color::hex(0xF0F6FC));
        hovered && self.input.mouse_pressed
    }

    pub fn button(&mut self, label: &str, bg: Color) -> bool {
        let r = Rect::new(self.cursor_x, self.cursor_y, self.content_w, 24.0);
        self.cursor_y += 28.0;
        self.button_at(r, label, bg)
    }

    pub fn selectable_row(&mut self, label: &str, selected: bool) -> bool {
        self.tinted_row(label, selected, Color::hex(0xC9D1D9))
    }

    /// A row whose text has a colour of its own until it is selected.
    pub fn tinted_row(&mut self, label: &str, selected: bool, color: Color) -> bool {
        let r = Rect::new(
            self.cursor_x - 2.0,
            self.cursor_y,
            self.content_w + 4.0,
            21.0,
        );
        let hovered = r.contains(self.input.mouse_pos);
        if hovered {
            self.any_widget_hovered = true;
        }
        if selected {
            self.draw.rect(r.x, r.y, r.w, r.h, Color::hex(0x1F4B43));
            self.draw.rect(r.x, r.y, 3.0, r.h, Color::hex(0x3FB9B0));
        } else if hovered {
            self.draw.rect(r.x, r.y, r.w, r.h, Color::hex(0x222A36));
        }
        let fg = if selected {
            Color::hex(0xFFFFFF)
        } else {
            color
        };
        self.draw.text(r.x + 8.0, r.y + 6.0, label, 1.25, fg);
        self.cursor_y += 23.0;
        hovered && self.input.mouse_pressed
    }

    /// Bar to the left of everything drawn since `top`. Returns whether it was clicked.
    pub fn change_mark(&mut self, top: f32) -> bool {
        let r = Rect::new(self.cursor_x - 9.0, top, 6.0, self.cursor_y - top - 2.0);
        let hovered = r.contains(self.input.mouse_pos);
        self.any_widget_hovered |= hovered;
        let color = if hovered { 0xF6C453 } else { 0x58A6FF };
        self.draw.rect(r.x, r.y, r.w, r.h, Color::hex(color));
        hovered && self.input.mouse_pressed
    }

    pub fn checkbox(&mut self, label: &str, value: bool) -> Option<bool> {
        let r = Rect::new(self.cursor_x, self.cursor_y, self.content_w, 20.0);
        let hovered = r.contains(self.input.mouse_pos);
        if hovered {
            self.any_widget_hovered = true;
        }
        let bx = Rect::new(r.x, r.y + 2.0, 14.0, 14.0);
        self.draw.rect(
            bx.x,
            bx.y,
            bx.w,
            bx.h,
            if value {
                Color::hex(0x2EA043)
            } else {
                Color::hex(0x212832)
            },
        );
        self.draw
            .rect_outline(bx.x, bx.y, bx.w, bx.h, 1.0, Color::hex(0x48566A));
        self.draw
            .text(r.x + 22.0, r.y + 5.0, label, 1.25, Color::hex(0xC9D1D9));
        self.cursor_y += 22.0;
        if hovered && self.input.mouse_pressed {
            Some(!value)
        } else {
            None
        }
    }

    /// Displays a compact read/step numeric row (`-`, value, `+`) suitable for reliable Inspector edits.
    pub fn number_row(
        &mut self,
        label: &str,
        value: f32,
        step: f32,
        min: Option<f32>,
        max: Option<f32>,
        read_only: bool,
    ) -> Option<f32> {
        let y = self.cursor_y;
        let label_w = (self.content_w * 0.46).clamp(80.0, 148.0);
        let short = &short_label(label);
        self.draw
            .text(self.cursor_x, y + 5.0, short, 1.15, Color::hex(0xA6B2C2));

        let rx = self.cursor_x + label_w;
        let rw = (self.content_w - label_w).max(60.0);
        let btn_w = 18.0;
        let val_rect = Rect::new(
            rx + btn_w + 2.0,
            y,
            (rw - btn_w * 2.0 - 4.0).max(24.0),
            19.0,
        );
        self.draw.rect(
            val_rect.x,
            val_rect.y,
            val_rect.w,
            val_rect.h,
            Color::hex(0x0D1117),
        );
        self.draw.rect_outline(
            val_rect.x,
            val_rect.y,
            val_rect.w,
            val_rect.h,
            1.0,
            Color::hex(0x303A48),
        );
        let text = format!("{value:.2}");
        self.draw.text(
            val_rect.x + 5.0,
            val_rect.y + 5.0,
            &text,
            1.15,
            if read_only {
                Color::hex(0x6E7681)
            } else {
                Color::hex(0xE6EDF3)
            },
        );

        let mut next = None;
        if !read_only {
            if self.button_at(Rect::new(rx, y, btn_w, 19.0), "-", Color::hex(0x212832)) {
                let mut v = value - step;
                if let Some(lo) = min {
                    v = v.max(lo);
                }
                next = Some(v);
            }
            if self.button_at(
                Rect::new(rx + rw - btn_w, y, btn_w, 19.0),
                "+",
                Color::hex(0x212832),
            ) {
                let mut v = value + step;
                if let Some(hi) = max {
                    v = v.min(hi);
                }
                next = Some(v);
            }
        }
        self.cursor_y += 22.0;
        next
    }

    fn update_text_buffer(&self, id: u64, text_state: &mut UiTextState) -> Option<String> {
        if text_state.focused_id != Some(id) {
            return None;
        }
        if self.input.key_escape {
            text_state.focused_id = None;
            text_state.buffer.clear();
            return None;
        }
        if self.input.key_backspace {
            text_state.buffer.pop();
        }
        for &ch in &self.input.typed_chars {
            if !ch.is_control() {
                text_state.buffer.push(ch);
            }
        }
        if self.input.key_enter {
            let committed = std::mem::take(&mut text_state.buffer);
            text_state.focused_id = None;
            return Some(committed);
        }
        None
    }

    /// Editable string row; commits on Enter, cancels on Escape.
    pub fn text_edit_row(
        &mut self,
        id: u64,
        label: &str,
        current: &str,
        read_only: bool,
        text_state: &mut UiTextState,
    ) -> Option<String> {
        let y = self.cursor_y;
        let label_w = (self.content_w * 0.46).clamp(80.0, 148.0);
        let short = &short_label(label);
        self.draw
            .text(self.cursor_x, y + 5.0, short, 1.15, Color::hex(0xA6B2C2));

        let val_rect = Rect::new(
            self.cursor_x + label_w,
            y,
            (self.content_w - label_w).max(40.0),
            19.0,
        );
        let hovered = val_rect.contains(self.input.mouse_pos);
        if hovered {
            self.any_widget_hovered = true;
        }
        if !read_only && hovered && self.input.mouse_pressed {
            text_state.focused_id = Some(id);
            text_state.buffer = current.to_string();
            self.clicked_text_field = true;
        }

        let focused = !read_only && text_state.focused_id == Some(id);
        let committed = if focused && !self.clicked_text_field {
            self.update_text_buffer(id, text_state)
        } else {
            None
        };

        self.draw.rect(
            val_rect.x,
            val_rect.y,
            val_rect.w,
            val_rect.h,
            Color::hex(0x0D1117),
        );
        self.draw.rect_outline(
            val_rect.x,
            val_rect.y,
            val_rect.w,
            val_rect.h,
            1.0,
            if focused {
                Color::hex(0x3FB9B0)
            } else {
                Color::hex(0x303A48)
            },
        );
        let shown = if focused {
            format!("{}|", text_state.buffer)
        } else {
            current.to_string()
        };
        let max_chars = ((val_rect.w - 8.0) / 9.2).max(3.0) as usize;
        let hidden = shown.chars().count().saturating_sub(max_chars);
        let disp: String = shown.chars().skip(hidden).collect();
        self.draw.text(
            val_rect.x + 5.0,
            val_rect.y + 5.0,
            &disp,
            1.15,
            if read_only {
                Color::hex(0x6E7681)
            } else {
                Color::hex(0xE6EDF3)
            },
        );
        self.cursor_y += 22.0;
        committed
    }

    /// Editable numeric row with `-`/`+` steppers AND direct keyboard entry on click.
    #[allow(clippy::too_many_arguments)]
    pub fn number_edit_row(
        &mut self,
        id: u64,
        label: &str,
        value: f32,
        step: f32,
        min: Option<f32>,
        max: Option<f32>,
        read_only: bool,
        text_state: &mut UiTextState,
    ) -> Option<f32> {
        let y = self.cursor_y;
        let label_w = (self.content_w * 0.46).clamp(80.0, 148.0);
        let short = &short_label(label);
        self.draw
            .text(self.cursor_x, y + 5.0, short, 1.15, Color::hex(0xA6B2C2));

        let rx = self.cursor_x + label_w;
        let rw = (self.content_w - label_w).max(60.0);
        let btn_w = 18.0;
        let val_rect = Rect::new(
            rx + btn_w + 2.0,
            y,
            (rw - btn_w * 2.0 - 4.0).max(24.0),
            19.0,
        );
        let hovered = val_rect.contains(self.input.mouse_pos);
        if hovered {
            self.any_widget_hovered = true;
        }
        if !read_only && hovered && self.input.mouse_pressed {
            text_state.focused_id = Some(id);
            text_state.buffer = format!("{value:.2}");
            self.clicked_text_field = true;
        }

        let focused = !read_only && text_state.focused_id == Some(id);
        let mut next = None;
        if focused
            && !self.clicked_text_field
            && let Some(raw) = self.update_text_buffer(id, text_state)
            && let Ok(mut parsed) = raw.trim().parse::<f32>()
            && parsed.is_finite()
        {
            if let Some(lo) = min {
                parsed = parsed.max(lo);
            }
            if let Some(hi) = max {
                parsed = parsed.min(hi);
            }
            next = Some(parsed);
        }

        self.draw.rect(
            val_rect.x,
            val_rect.y,
            val_rect.w,
            val_rect.h,
            Color::hex(0x0D1117),
        );
        self.draw.rect_outline(
            val_rect.x,
            val_rect.y,
            val_rect.w,
            val_rect.h,
            1.0,
            if focused {
                Color::hex(0x3FB9B0)
            } else {
                Color::hex(0x303A48)
            },
        );
        let text = if focused {
            format!("{}|", text_state.buffer)
        } else {
            format!("{value:.2}")
        };
        self.draw.text(
            val_rect.x + 5.0,
            val_rect.y + 5.0,
            &text,
            1.15,
            if read_only {
                Color::hex(0x6E7681)
            } else {
                Color::hex(0xE6EDF3)
            },
        );

        if !read_only {
            if self.button_at(Rect::new(rx, y, btn_w, 19.0), "-", Color::hex(0x212832)) {
                let mut v = value - step;
                if let Some(lo) = min {
                    v = v.max(lo);
                }
                next = Some(v);
            }
            if self.button_at(
                Rect::new(rx + rw - btn_w, y, btn_w, 19.0),
                "+",
                Color::hex(0x212832),
            ) {
                let mut v = value + step;
                if let Some(hi) = max {
                    v = v.min(hi);
                }
                next = Some(v);
            }
        }
        self.cursor_y += 22.0;
        next
    }

    /// Bar for a share from 0 to 1 that is pulled with the mouse.
    pub fn slider_row(&mut self, label: &str, value: f32) -> Option<f32> {
        let y = self.cursor_y;
        let label_w = (self.content_w * 0.46).clamp(80.0, 148.0);
        let text = format!("{} {value:.2}", short_label(label));
        self.draw
            .text(self.cursor_x, y + 5.0, &text, 1.15, Color::hex(0xA6B2C2));
        let bar = Rect::new(
            self.cursor_x + label_w,
            y + 2.0,
            (self.content_w - label_w).max(40.0),
            15.0,
        );
        let filled = bar.w * value.clamp(0.0, 1.0);
        self.draw
            .rect(bar.x, bar.y, bar.w, bar.h, Color::hex(0x0D1117));
        self.draw
            .rect(bar.x, bar.y, filled, bar.h, Color::hex(0x3FB9B0));
        self.cursor_y += 22.0;
        let at = self.input.mouse_pos;
        let is_pulled = self.input.mouse_down && bar.contains(at);
        is_pulled.then(|| ((at.x - bar.x) / bar.w).clamp(0.0, 1.0))
    }

    pub fn kv_row(&mut self, label: &str, value: &str) {
        let y = self.cursor_y;
        let label_w = (self.content_w * 0.46).clamp(80.0, 148.0);
        let short = &short_label(label);
        self.draw
            .text(self.cursor_x, y + 4.0, short, 1.15, Color::hex(0xA6B2C2));
        let max_chars = ((self.content_w - label_w) / 9.2).max(4.0) as usize;
        let disp: String = value.chars().take(max_chars).collect();
        self.draw.text(
            self.cursor_x + label_w,
            y + 4.0,
            &disp,
            1.15,
            Color::hex(0xE6EDF3),
        );
        self.cursor_y += 18.0;
    }

    pub fn color_swatch_row(&mut self, label: &str, c: Color) {
        let y = self.cursor_y;
        let label_w = (self.content_w * 0.44).clamp(70.0, 130.0);
        self.draw
            .text(self.cursor_x, y + 4.0, label, 1.2, Color::hex(0xA6B2C2));
        let sx = self.cursor_x + label_w;
        let sw = (self.content_w - label_w).max(40.0);
        self.draw.rect(sx, y + 1.0, sw, 16.0, c);
        self.draw
            .rect_outline(sx, y + 1.0, sw, 16.0, 1.0, Color::hex(0x48566A));
        self.cursor_y += 20.0;
    }

    pub fn viewport_slot(&mut self, rect: Rect) {
        self.viewport_rect = Some(rect);
        self.viewport_hovered = rect.contains(self.input.mouse_pos);
        self.draw.textured_rect(
            UiTexture::Viewport,
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            Color::WHITE,
        );
        self.draw
            .rect_outline(rect.x, rect.y, rect.w, rect.h, 1.0, Color::hex(0x303A48));
    }
}

/// Fits a field name into its column but keeps the ending, which tells x, y and z apart.
fn short_label(label: &str) -> String {
    let chars: Vec<char> = label.chars().collect();
    if chars.len() <= 14 {
        return label.to_string();
    }
    let (head, tail) = (&chars[..12], &chars[chars.len() - 2..]);
    head.iter().chain(tail).collect()
}
