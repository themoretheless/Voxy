//! A fixed, two-pixels-per-point atlas. The project browser and panels use
//! the same bundled typeface, including Cyrillic and real punctuation.
use super::{Panels, Vec2};
use std::collections::BTreeMap;
use voxy_render::{SceneRenderer, SceneTexture, Sprite, SpriteBatch};
use voxy_text::{FontLimits, GlyphAtlas, GlyphBitmap, GlyphRegion, RasterFont, TextError};

const WIDTH: usize = 1024;
const HEIGHT: usize = 512;
const SCALE: f32 = 2.0;
const POINTS: f32 = 15.;
const LABEL: [f32; 4] = [0.82, 0.88, 0.94, 1.];
type Glyph = (GlyphBitmap, Option<GlyphRegion>);
pub(super) type Glyphs = BTreeMap<char, Glyph>;

fn font() -> Result<RasterFont, Box<dyn std::error::Error>> {
    let limits = FontLimits {
        max_font_bytes: 8 * 1024 * 1024,
        max_glyph_pixels: 4096,
        max_size: 32.,
    };
    #[cfg(feature = "project-browser")]
    if let Some(data) = egui::FontDefinitions::default()
        .font_data
        .get("Ubuntu-Light")
    {
        return Ok(RasterFont::parse(data.font.as_ref(), limits)?);
    }
    // Custom Rust game hosts can disable the desktop browser and its fonts.
    for path in [
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "C:/Windows/Fonts/arial.ttf",
    ] {
        if let Ok(bytes) = std::fs::read(path)
            && let Ok(face) = RasterFont::parse(&bytes, limits)
        {
            return Ok(face);
        }
    }
    Err("editor panels require a system TrueType font or the project-browser feature".into())
}

pub(super) fn atlas() -> Result<(Glyphs, Vec<u8>), Box<dyn std::error::Error>> {
    let font = font()?;
    let mut atlas = GlyphAtlas::new(WIDTH, HEIGHT, WIDTH * HEIGHT, 512)?;
    let mut glyphs = Glyphs::new();
    let characters = (' '..='~')
        .chain('¡'..='ÿ')
        .chain('Ѐ'..='џ')
        .chain("…—–→←↑↓•−✓".chars());
    for character in characters {
        let glyph = match font.rasterize(character, POINTS * SCALE) {
            Ok(glyph) => glyph,
            Err(TextError::MissingGlyph) if !character.is_ascii() => continue,
            Err(error) => return Err(error.into()),
        };
        let region = atlas.insert(&glyph)?;
        glyphs.insert(character, (glyph, region));
    }
    super::icons::insert(&mut atlas, &mut glyphs)?;
    let mut rgba: Vec<u8> = atlas
        .alpha()
        .iter()
        .flat_map(|alpha| [255, 255, 255, *alpha])
        .collect();
    // All solid sprites sample the center of this reserved white texel.
    rgba[WIDTH * HEIGHT * 4 - 1] = 255;
    Ok((glyphs, rgba))
}

pub(super) fn white() -> Vec2 {
    Vec2::new(1. - 0.5 / WIDTH as f32, 1. - 0.5 / HEIGHT as f32)
}

impl Panels {
    pub(crate) fn upload(
        &self,
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<SceneTexture, voxy_render::SceneError> {
        renderer.upload_texture_with_sampling(
            device,
            queue,
            WIDTH as u32,
            HEIGHT as u32,
            &self.rgba,
            voxy_render::TextureSampling {
                min_filter: voxy_render::TextureFilter::Linear,
                mag_filter: voxy_render::TextureFilter::Linear,
                ..Default::default()
            },
        )
    }

    fn glyph(&self, character: char) -> &Glyph {
        self.glyphs.get(&character).unwrap_or(&self.glyphs[&'?'])
    }

    pub(super) fn measure(&self, text: &str) -> f32 {
        text.chars()
            .take(128)
            .map(|c| self.glyph(c).0.advance / SCALE)
            .sum()
    }

    pub(super) fn abbreviate<'a>(&self, text: &'a str, width: f32) -> std::borrow::Cow<'a, str> {
        if text.chars().nth(128).is_none() && self.measure(text) <= width {
            return text.into();
        }
        let mut result = String::new();
        let mut remaining = width - self.measure("…");
        for c in text.chars().take(127) {
            remaining -= self.glyph(c).0.advance / SCALE;
            if remaining < 0. {
                break;
            }
            result.push(c);
        }
        result.push('…');
        result.into()
    }

    // Fit the caret first, then as much following text as the field allows.
    // Work is bounded by the visible glyphs even at the end of a long string.
    pub(super) fn caret_window(
        &self,
        text: &str,
        cursor: usize,
        width: f32,
    ) -> std::ops::Range<usize> {
        let mut remaining = width;
        let mut start = cursor;
        let mut end = cursor;
        let mut glyphs = 0;
        for (i, c) in text[..cursor].char_indices().rev().take(128) {
            let advance = self.glyph(c).0.advance / SCALE;
            if remaining < advance {
                break;
            }
            remaining -= advance;
            start = i;
            glyphs += 1;
        }
        for c in text[cursor..].chars().take(128 - glyphs) {
            remaining -= self.glyph(c).0.advance / SCALE;
            if remaining < 0. {
                break;
            }
            end += c.len_utf8();
        }
        start..end
    }

    pub(crate) fn text(
        &self,
        batch: &mut SpriteBatch,
        text: &str,
        pen: Vec2,
        max_width: f32,
        size: Vec2,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.label(batch, text, pen, max_width, size, LABEL)
    }

    pub(super) fn label(
        &self,
        batch: &mut SpriteBatch,
        text: &str,
        mut pen: Vec2,
        max_width: f32,
        size: Vec2,
        color: [f32; 4],
    ) -> Result<(), Box<dyn std::error::Error>> {
        let start = pen;
        let mut visible = 0;
        let end = pen.x + max_width;
        let extent = Vec2::new(WIDTH as f32, HEIGHT as f32);
        for character in text.chars().take(128) {
            let (glyph, region) = self.glyph(character);
            if pen.x + glyph.advance / SCALE > end {
                break;
            }
            if let Some(region) = region {
                let mut sprite = Sprite::from_logical_rect(
                    (pen * SCALE).round() / SCALE
                        + Vec2::new(
                            glyph.bearing[0] as f32,
                            -glyph.bearing[1] as f32 - glyph.height as f32,
                        ) / SCALE,
                    Vec2::new(glyph.width as f32, glyph.height as f32) / SCALE,
                    size,
                    color,
                )?;
                sprite.uv_min =
                    Vec2::new(region.origin[0] as f32, region.origin[1] as f32) / extent;
                sprite.uv_max =
                    sprite.uv_min + Vec2::new(glyph.width as f32, glyph.height as f32) / extent;
                batch.push(sprite)?;
            }
            pen.x += glyph.advance / SCALE;
            visible += character.len_utf8();
        }
        self.labels
            .borrow_mut()
            .record(text, visible, start, pen.x, max_width);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ui_design_text_window_keeps_caret_visible_at_utf8_boundaries() {
        let panels = Panels::new().unwrap();
        let full = "меню.игра.настройки.".repeat(32);
        for cursor in [0, "меню.игра".len(), full.len()] {
            let visible = panels.caret_window(&full, cursor, 88.);
            assert!(visible.start <= cursor && visible.end >= cursor);
            assert!(!visible.is_empty());
            assert!(panels.measure(&full[visible]) <= 88.01);
        }
        let short = panels.abbreviate(&full, 128.);
        assert!(short.ends_with('…'));
        assert!(panels.measure(&short) <= 128.01);
        assert_eq!(panels.abbreviate("игра", 96.), "игра");
    }

    #[test]
    fn atlas_keeps_cyrillic_names_distinct_from_fallback() {
        let (glyphs, bytes) = atlas().unwrap();
        assert_eq!(bytes.len(), WIDTH * HEIGHT * 4);
        for c in "МаякЁж…".chars() {
            assert!(glyphs[&c].1.is_some());
            assert_ne!(glyphs[&c].1, glyphs[&'?'].1);
        }
    }
}
