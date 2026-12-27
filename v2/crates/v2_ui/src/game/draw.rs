//! The picture of the user interface.
use super::components::*;
use super::layout::{Area, PlacedElement, UiFrame, overlap};
use crate::locale::Translations;
use crate::text::layout_text;
use crate::text::{Fonts, GlyphAtlas, GlyphKey, GlyphSlot, SUBPIXELS, TextLayout, TextStyle};
use crate::{UiDrawList, UiTexture};
use std::collections::HashMap;
use v2_ecs::{Entity, World};
use v2_math::Color;

/// Opacity of a control that is disabled.
const DISABLED: f32 = 0.35;
/// Share of a checkbox or a radio button that its text gets.
const CAPTION: f32 = 0.64;
const RING: f32 = 2.0;

fn light(alpha: f32) -> Color {
    Color::rgba(0.95, 0.95, 0.95, alpha)
}

fn dark(alpha: f32) -> Color {
    Color::rgba(0.0, 0.0, 0.0, alpha)
}

/// A text that has been set, for as long as nothing about it changes.
struct SetText {
    content: String,
    font: String,
    /// Bits of the size, the width and the line spacing.
    measures: [u32; 3],
    max_lines: u32,
    fonts: u64,
    layout: TextLayout,
    glyphs: Vec<(GlyphSlot, [f32; 2])>,
    /// Bits of the place and the alignment that `glyphs` are for, and the atlas.
    place: ([u32; 4], Align, Align, u64),
    bounds: Area,
    used: u64,
}

/// Keeps what is worth keeping between two frames.
#[derive(Default)]
pub struct UiPainter {
    pub atlas: GlyphAtlas,
    texts: HashMap<Entity, SetText>,
    frames: u64,
}

impl std::fmt::Debug for UiPainter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut out = f.debug_struct("UiPainter");
        out.field("texts", &self.texts.len()).finish()
    }
}

/// The atlas has no room for a glyph.
struct Full;

impl UiPainter {
    /// Draws a frame of `lay_out` into a list of its own.
    pub fn draw(
        &mut self,
        world: &World,
        frame: &UiFrame,
        fonts: &Fonts,
        words: &Translations,
    ) -> UiDrawList {
        self.frames += 1;
        let words = words.speak(world);
        let (mut grow, mut skip) = (false, false);
        loop {
            let mut list = UiDrawList::new(frame.view[0] as u32, frame.view[1] as u32);
            let drawn = frame.elements.iter().try_for_each(|e| {
                let text = world.get::<UiText>(e.entity).map(|text| {
                    let content = words
                        .text(world, e.entity)
                        .unwrap_or(text.content.as_str().into());
                    (text, content)
                });
                match self.element(world, frame, e, text, fonts, &mut list) {
                    Err(Full) if !skip => Err(Full),
                    _ => Ok(()),
                }
            });
            // Glyphs of texts that are gone fill the atlas, so the first remedy is a new start. If
            // there is still no room, it has to be larger. In the largest one some texts are left
            // out.
            if drawn.is_err() {
                skip = !self.atlas.restart(grow);
                grow = true;
                continue;
            }
            for e in &frame.elements {
                if world.get::<UiState>(e.entity).is_some_and(|s| s.focused) {
                    ring(&mut list, e.clip);
                }
            }
            let now = self.frames;
            self.texts.retain(|_, text| text.used == now);
            return list;
        }
    }

    fn element(
        &mut self,
        world: &World,
        frame: &UiFrame,
        e: &PlacedElement,
        text: Option<(&UiText, std::borrow::Cow<str>)>,
        fonts: &Fonts,
        list: &mut UiDrawList,
    ) -> Result<(), Full> {
        let color = world
            .get::<UiElement>(e.entity)
            .map_or(Color::TRANSPARENT, |u| u.color);
        fill(list, e.clip, color);
        let [x, y, w, h] = e.rect;
        let mut room = e.rect;
        if let Some(control) = world.get::<UiControl>(e.entity) {
            let is_toggle = matches!(control.kind, ControlKind::Checkbox | ControlKind::Radio);
            let mut area = e.clip;
            if is_toggle
                && text
                    .as_ref()
                    .is_some_and(|(_, content)| !content.is_empty())
            {
                room[2] = w * CAPTION;
                let lane = w - room[2];
                let side = lane.min(h);
                let mark = [
                    x + w - (lane + side) * 0.5,
                    y + (h - side) * 0.5,
                    side,
                    side,
                ];
                area = overlap(mark, e.clip);
            }
            let alpha = if e.enabled { 1.0 } else { DISABLED };
            draw_control(list, control, area, alpha);
        }
        let Some((text, content)) = text.filter(|(_, content)| !content.is_empty()) else {
            return Ok(());
        };
        self.text(frame, e, room, text, &content, fonts, list)
    }

    #[allow(clippy::too_many_arguments)]
    fn text(
        &mut self,
        frame: &UiFrame,
        e: &PlacedElement,
        room: Area,
        text: &UiText,
        content: &str,
        fonts: &Fonts,
        list: &mut UiDrawList,
    ) -> Result<(), Full> {
        let size = text.pixels(frame.view);
        let measures = [size, room[2], text.line_spacing].map(f32::to_bits);
        let is_set = |t: &SetText| {
            t.measures == measures
                && t.max_lines == text.max_lines
                && t.fonts == fonts.revision()
                && t.content == content
                && t.font == text.font
        };
        if !self.texts.get(&e.entity).is_some_and(is_set) {
            let style = TextStyle {
                font: &text.font,
                size,
                width: room[2],
                line_spacing: text.line_spacing,
                max_lines: text.max_lines,
            };
            let set = SetText {
                content: content.into(),
                font: text.font.clone(),
                measures,
                max_lines: text.max_lines,
                fonts: fonts.revision(),
                layout: layout_text(fonts, content, &style),
                glyphs: Vec::new(),
                place: ([u32::MAX; 4], Align::Start, Align::Start, 0),
                bounds: [0.0; 4],
                used: 0,
            };
            self.texts.insert(e.entity, set);
        }
        let Some(set) = self.texts.get_mut(&e.entity) else {
            return Ok(());
        };
        set.used = self.frames;
        let bits = room.map(f32::to_bits);
        let place = (bits, text.align, text.valign, self.atlas.revision());
        if set.place != place {
            set.place_glyphs(&mut self.atlas, fonts, room, text, size)?;
            set.place = place;
        }
        let [x, y, w, h] = e.clip;
        let clip = [x.round(), y.round(), (x + w).round(), (y + h).round()];
        let clip = [clip[0], clip[1], clip[2] - clip[0], clip[3] - clip[1]];
        let is_cut = overlap(set.bounds, clip) != set.bounds;
        if is_cut {
            list.push_clip(clip[0], clip[1], clip[2], clip[3]);
        }
        let scale = 1.0 / self.atlas.size() as f32;
        for (slot, [x, y]) in &set.glyphs {
            let [u, v, w, h] = [slot.x, slot.y, slot.width, slot.height].map(|v| v as f32);
            let uv = [u, v, u + w, v + h].map(|v| v * scale);
            list.push_quad(UiTexture::Glyphs, [*x, *y, w, h], uv, text.color);
        }
        if is_cut {
            list.pop_clip();
        }
        Ok(())
    }
}

impl SetText {
    /// Finds the pixels of all glyphs. Lines are aligned one by one, the height by what there is
    /// to see and not by the lines.
    fn place_glyphs(
        &mut self,
        atlas: &mut GlyphAtlas,
        fonts: &Fonts,
        [x, y, w, h]: Area,
        text: &UiText,
        size: f32,
    ) -> Result<(), Full> {
        let shift = |align: Align, free: f32| match align {
            Align::Start => 0.0,
            Align::Center => free * 0.5,
            Align::End => free,
        };
        let layout = &self.layout;
        let down = match text.valign {
            Align::Start => 0.0,
            align => shift(align, (h - layout.bottom + layout.top).max(0.0)) - layout.top,
        };
        self.glyphs.clear();
        let (mut low, mut high) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
        let mut first = 0;
        for &(end, width) in &layout.lines {
            let right = x + shift(text.align, (w - width).max(0.0));
            for g in &layout.glyphs[first..end] {
                let parts = ((right + g.x) * SUBPIXELS as f32).round();
                let sub = parts.rem_euclid(SUBPIXELS as f32);
                let key = GlyphKey {
                    font: g.font,
                    glyph: g.glyph,
                    size: size.to_bits(),
                    sub: sub as u8,
                };
                let slot = atlas.slot(key, fonts.get(g.font)).ok_or(Full)?;
                if slot.width == 0 {
                    continue;
                }
                let left = (parts - sub) / SUBPIXELS as f32 + slot.left as f32;
                let top = (y + down + g.y).round() + slot.top as f32;
                low = [low[0].min(left), low[1].min(top)];
                let (right, bottom) = (left + slot.width as f32, top + slot.height as f32);
                high = [high[0].max(right), high[1].max(bottom)];
                self.glyphs.push((slot, [left, top]));
            }
            first = end;
        }
        self.bounds = match self.glyphs.is_empty() {
            true => [0.0; 4],
            false => [low[0], low[1], high[0] - low[0], high[1] - low[1]],
        };
        Ok(())
    }
}

fn fill(list: &mut UiDrawList, [x, y, w, h]: Area, color: Color) {
    if color.a > 0.0 && w > 0.0 && h > 0.0 {
        list.rect(x, y, w, h, color);
    }
}

fn ring(list: &mut UiDrawList, [x, y, w, h]: Area) {
    let thick = RING.min(w * 0.5).min(h * 0.5);
    list.rect_outline(x, y, w, h, thick, Color::rgb(1.0, 0.85, 0.15));
}

/// The part of an area that a value fills.
fn filled([x, y, w, h]: Area, direction: Direction, share: f32) -> Area {
    match direction {
        Direction::Right => [x, y, w * share, h],
        Direction::Left => [x + w * (1.0 - share), y, w * share, h],
        Direction::Down => [x, y, w, h * share],
        Direction::Up => [x, y + h * (1.0 - share), w, h * share],
    }
}

fn draw_control(list: &mut UiDrawList, control: &UiControl, area: Area, alpha: f32) {
    let [x, y, w, h] = area;
    let is_upright = matches!(control.direction, Direction::Up | Direction::Down);
    let share = control.share();
    let inset = |part: f32| {
        let by = w.min(h) * part;
        [x + by, y + by, w - 2.0 * by, h - 2.0 * by]
    };
    let mark = |on: bool| if on { light(alpha) } else { dark(0.3 * alpha) };
    match control.kind {
        ControlKind::Checkbox => fill(list, inset(0.2), mark(control.checked)),
        ControlKind::Radio => fill(list, inset(0.25), mark(control.checked)),
        ControlKind::Slider => {
            let track = match is_upright {
                true => [x + w * 0.4, y, w * 0.2, h],
                false => [x, y + h * 0.7, w, h * 0.2],
            };
            fill(list, filled(track, control.direction, share), light(alpha));
            let knob = if is_upright { w } else { h } * 0.45;
            if knob > w.min(h) {
                return;
            }
            let along = match control.direction {
                Direction::Right | Direction::Down => share,
                Direction::Left | Direction::Up => 1.0 - share,
            };
            let place = |start: f32, long: f32| {
                let middle = start + long * along;
                (middle - knob * 0.5).min(start + long - knob).max(start)
            };
            let (left, top) = match is_upright {
                true => (x + (w - knob) * 0.5, place(y, h)),
                false => (place(x, w), y + (h - knob) * 0.5),
            };
            let white = Color::rgba(1.0, 1.0, 1.0, alpha);
            fill(list, [left, top, knob, knob], white);
        }
        ControlKind::Progress => {
            let band = match is_upright {
                true => [x + w * 0.375, y, w * 0.25, h],
                false => [x, y + h * 0.375, w, h * 0.25],
            };
            fill(list, band, dark(0.45 * alpha));
            fill(list, filled(band, control.direction, share), light(alpha));
        }
        ControlKind::Dropdown => {
            let by = (w.min(h) * 0.12).min(w * 0.2);
            let (w, h) = (w - 2.0 * by, h - 2.0 * by);
            fill(list, [x + by, y + by, w, h], dark(0.45 * alpha));
            let arrow = (h * 0.2).min(w * 0.1);
            let white = Color::rgba(1.0, 1.0, 1.0, alpha);
            fill(list, [x + by + w - arrow, y + by, arrow, arrow], white);
        }
        ControlKind::TabBar => {
            let wide = w / control.options() as f32;
            for tab in 0..control.options() {
                let area = [x + wide * tab as f32, y, wide, h];
                fill(list, area, mark(tab == control.option()));
            }
        }
    }
}
