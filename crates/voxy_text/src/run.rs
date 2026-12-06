use crate::{
    FontLimits, GlyphAtlas, GlyphRegion, RasterFont, RunDirection, ShapeFont, ShapedGlyph,
    TextError,
};
use std::collections::{BTreeMap, btree_map::Entry};
use unicode_bidi::BidiInfo;
#[derive(Clone, Copy, Debug)]
pub struct RunOptions {
    pub size: f32,
    pub direction: RunDirection,
    pub max_text_bytes: usize,
    pub max_glyphs: usize,
    pub atlas_size: [usize; 2],
    pub max_atlas_pixels: usize,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedGlyph {
    pub region: GlyphRegion,
    pub origin: [f32; 2],
    pub cluster: u32,
}
/// Immutable prepared directional run. Independent from font/scene/device owners.
#[derive(Debug)]
pub struct TextRun {
    atlas: GlyphAtlas,
    glyphs: Vec<PlacedGlyph>,
    advance: [f32; 2],
}
impl TextRun {
    #[must_use]
    pub fn atlas(&self) -> &GlyphAtlas {
        &self.atlas
    }
    #[must_use]
    pub fn glyphs(&self) -> &[PlacedGlyph] {
        &self.glyphs
    }
    #[must_use]
    pub fn advance(&self) -> [f32; 2] {
        self.advance
    }
}
/// Shaper and rasterizer always refer to the same face-zero font source.
#[derive(Debug)]
pub struct TextFont {
    shaper: ShapeFont,
    raster: RasterFont,
}
impl TextFont {
    /// # Errors
    /// Returns font parsing/size budget validation errors.
    pub fn parse(bytes: &[u8], limits: FontLimits) -> Result<Self, TextError> {
        Ok(Self {
            raster: RasterFont::parse(bytes, limits)?,
            shaper: ShapeFont::parse(bytes, limits.max_font_bytes)?,
        })
    }
    /// Whether every non-control character in `text` has a glyph in this face.
    /// Used for block-level font fallback; it does not prove shaping or coverage
    /// for combining marks, ligatures or variation selectors.
    #[must_use]
    pub fn supports_text(&self, text: &str) -> bool {
        text.chars()
            .all(|character| !character.is_control() && self.raster.has_glyph(character))
    }

    /// Prepares a complete single-direction run into private staging storage.
    /// # Errors
    /// Returns shaping/raster/atlas caps or invalid/nonfinite placement geometry.
    pub fn prepare(
        &self,
        text: &str,
        baseline: [f32; 2],
        options: RunOptions,
    ) -> Result<TextRun, TextError> {
        let shaped = self.shaper.shape(
            text,
            options.size,
            options.direction,
            options.max_text_bytes,
            options.max_glyphs,
        )?;
        self.prepare_font_runs(vec![(0, shaped, baseline)], &[self], options)
    }

    /// Shapes a single-line paragraph with the Unicode bidi algorithm. Visual
    /// runs are emitted in display order; RTL glyphs are already in visual order
    /// from the shaper. Newlines are rejected because this type is one line.
    /// # Errors
    /// Rejects newlines, empty run budgets, too many visual runs, oversized
    /// input/glyphs and all single-run shaping/atlas errors.
    pub fn prepare_bidi(
        &self,
        text: &str,
        baseline: [f32; 2],
        options: RunOptions,
        max_runs: usize,
    ) -> Result<TextRun, TextError> {
        let shaped = self.shape_bidi(text, options, max_runs)?;
        self.prepare_font_runs(vec![(0, shaped, baseline)], &[self], options)
    }

    /// Lays out explicit paragraphs and greedy word wrapping into one atlas.
    /// Clusters are local to each visual line; this type is a drawable layout,
    /// not an editable caret model. A single word wider than `max_width` is
    /// allowed to overflow rather than being split mid-word.
    /// # Errors
    /// Rejects invalid width/line budgets, carriage returns, oversized text and
    /// all shaping/raster/atlas errors.
    pub fn prepare_paragraph(
        &self,
        text: &str,
        baseline: [f32; 2],
        options: RunOptions,
        max_width: f32,
        max_lines: usize,
    ) -> Result<TextRun, TextError> {
        if !max_width.is_finite() || max_width <= 0.0 || max_lines == 0 {
            return Err(TextError::InvalidSize);
        }
        if text.len() > options.max_text_bytes {
            return Err(TextError::Capacity);
        }
        if text.contains('\r') {
            return Err(TextError::InvalidSize);
        }
        let line_height = (options.size * 1.2).max(1.0);
        let mut lines = Vec::new();
        for paragraph in text.split('\n') {
            let mut line = String::new();
            for word in paragraph.split_whitespace() {
                let candidate = if line.is_empty() {
                    word.to_owned()
                } else {
                    format!("{line} {word}")
                };
                if self.measure_bidi(&candidate, options)? <= max_width || line.is_empty() {
                    line = candidate;
                } else {
                    lines.push(std::mem::take(&mut line));
                    line.push_str(word);
                    if lines.len() > max_lines {
                        return Err(TextError::Capacity);
                    }
                }
            }
            lines.push(line);
            if lines.len() > max_lines {
                return Err(TextError::Capacity);
            }
        }
        let mut runs = Vec::with_capacity(lines.len());
        for (index, line) in lines.into_iter().enumerate() {
            let shaped = self.shape_bidi(&line, options, 16)?;
            let y = baseline[1] + index as f32 * line_height;
            runs.push((0, shaped, [baseline[0], y]));
        }
        self.prepare_font_runs(runs, &[self], options)
    }

    fn shape_bidi(
        &self,
        text: &str,
        options: RunOptions,
        max_runs: usize,
    ) -> Result<Vec<ShapedGlyph>, TextError> {
        if text.is_empty() {
            return Ok(Vec::new());
        }
        if max_runs == 0 || text.len() > options.max_text_bytes {
            return Err(TextError::Capacity);
        }
        if text.contains('\n') || text.contains('\r') {
            return Err(TextError::InvalidSize);
        }
        let bidi = BidiInfo::new(text, None);
        let Some(paragraph) = bidi.paragraphs.first() else {
            return Err(TextError::InvalidSize);
        };
        let (levels, ranges) = bidi.visual_runs(paragraph, paragraph.range.clone());
        if ranges.len() > max_runs {
            return Err(TextError::Capacity);
        }
        let mut shaped = Vec::new();
        for (level, range) in levels.into_iter().zip(ranges) {
            let direction = if level.is_rtl() {
                RunDirection::RightToLeft
            } else {
                RunDirection::LeftToRight
            };
            let mut run = self.shaper.shape(
                &text[range.clone()],
                options.size,
                direction,
                options.max_text_bytes,
                options.max_glyphs,
            )?;
            let offset = u32::try_from(range.start).map_err(|_| TextError::Capacity)?;
            for glyph in &mut run {
                glyph.cluster = glyph
                    .cluster
                    .checked_add(offset)
                    .ok_or(TextError::Capacity)?;
            }
            shaped.extend(run);
            if shaped.len() > options.max_glyphs {
                return Err(TextError::Capacity);
            }
        }
        Ok(shaped)
    }

    fn measure_bidi(&self, text: &str, options: RunOptions) -> Result<f32, TextError> {
        let shaped = self.shape_bidi(text, options, 16)?;
        let width: f64 = shaped.iter().map(|glyph| f64::from(glyph.advance[0])).sum();
        if !width.is_finite() || width < 0.0 {
            return Err(TextError::InvalidSize);
        }
        Ok(width as f32)
    }

    /// Whether this face contains a glyph for `character`.
    #[must_use]
    pub fn has_glyph(&self, character: char) -> bool {
        self.raster.has_glyph(character)
    }

    /// Whether `text` contains right-to-left runs. Per-glyph fallback shapes
    /// LTR groups only, so callers must keep RTL text on one face.
    #[must_use]
    pub fn contains_rtl(text: &str) -> bool {
        let bidi = BidiInfo::new(text, None);
        bidi.levels.iter().any(unicode_bidi::Level::is_rtl)
    }

    /// Shapes one LTR line while choosing the first face that has each character.
    /// This is per-glyph fallback, not script itemization: RTL/combining runs
    /// should use a single face that supports the whole run.
    /// # Errors
    /// Rejects newlines, empty/oversized inputs, too many font runs and shaping
    /// or rasterization failures.
    pub fn prepare_fallback(
        &self,
        text: &str,
        baseline: [f32; 2],
        options: RunOptions,
        fallbacks: &[&TextFont],
        max_runs: usize,
    ) -> Result<TextRun, TextError> {
        if text.is_empty() {
            return self.prepare(text, baseline, options);
        }
        if max_runs == 0 || text.len() > options.max_text_bytes {
            return Err(TextError::Capacity);
        }
        if text
            .chars()
            .any(|character| matches!(character, '\n' | '\r'))
        {
            return Err(TextError::InvalidSize);
        }
        let mut fonts = Vec::with_capacity(1 + fallbacks.len());
        fonts.push(self);
        fonts.extend_from_slice(fallbacks);
        let groups = shape_fallback_groups(text, &fonts, options, max_runs)?;
        let runs = groups
            .into_iter()
            .map(|(font_index, shaped)| (font_index, shaped, baseline))
            .collect();
        self.prepare_font_runs(runs, &fonts, options)
    }

    /// Lays out LTR paragraphs while choosing a fallback face per character.
    /// RTL text must use [`Self::prepare_paragraph`] on a single covering face.
    /// # Errors
    /// Rejects invalid width/line budgets, RTL input, carriage returns, oversized
    /// text and shaping/raster/atlas failures.
    pub fn prepare_paragraph_fallback(
        &self,
        text: &str,
        baseline: [f32; 2],
        options: RunOptions,
        fallbacks: &[&TextFont],
        max_width: f32,
        max_lines: usize,
    ) -> Result<TextRun, TextError> {
        if !max_width.is_finite() || max_width <= 0.0 || max_lines == 0 {
            return Err(TextError::InvalidSize);
        }
        if text.len() > options.max_text_bytes {
            return Err(TextError::Capacity);
        }
        if text.contains('\r') {
            return Err(TextError::InvalidSize);
        }
        if Self::contains_rtl(text) {
            return Err(TextError::InvalidSize);
        }
        let mut fonts = Vec::with_capacity(1 + fallbacks.len());
        fonts.push(self);
        fonts.extend_from_slice(fallbacks);
        let line_height = (options.size * 1.2).max(1.0);
        let mut lines = Vec::new();
        for paragraph in text.split('\n') {
            let mut line = String::new();
            for word in paragraph.split_whitespace() {
                let candidate = if line.is_empty() {
                    word.to_owned()
                } else {
                    format!("{line} {word}")
                };
                if measure_fallback(&candidate, &fonts, options)? <= max_width || line.is_empty() {
                    line = candidate;
                } else {
                    lines.push(std::mem::take(&mut line));
                    line.push_str(word);
                    if lines.len() > max_lines {
                        return Err(TextError::Capacity);
                    }
                }
            }
            lines.push(line);
            if lines.len() > max_lines {
                return Err(TextError::Capacity);
            }
        }
        let mut runs = Vec::new();
        for (index, line) in lines.into_iter().enumerate() {
            let y = baseline[1] + index as f32 * line_height;
            for (font_index, shaped) in shape_fallback_groups(&line, &fonts, options, 64)? {
                runs.push((font_index, shaped, [baseline[0], y]));
            }
        }
        self.prepare_font_runs(runs, &fonts, options)
    }

    fn prepare_font_runs(
        &self,
        runs: Vec<(usize, Vec<ShapedGlyph>, [f32; 2])>,
        fonts: &[&TextFont],
        options: RunOptions,
    ) -> Result<TextRun, TextError> {
        let mut atlas = GlyphAtlas::new(
            options.atlas_size[0],
            options.atlas_size[1],
            options.max_atlas_pixels,
            options.max_glyphs,
        )?;
        let mut glyphs = Vec::new();
        let mut cache = BTreeMap::new();
        let mut total = 0_usize;
        let mut max_advance = [0.0_f64; 2];
        for (font_index, shaped, baseline) in runs {
            if baseline.iter().any(|value| !value.is_finite()) {
                return Err(TextError::InvalidSize);
            }
            let font = fonts.get(font_index).ok_or(TextError::InvalidFont)?;
            let mut pen = [0.0_f64; 2];
            for item in shaped {
                if total >= options.max_glyphs {
                    return Err(TextError::Capacity);
                }
                total += 1;
                let cached = match cache.entry((font_index, item.id)) {
                    Entry::Occupied(entry) => *entry.get(),
                    Entry::Vacant(entry) => {
                        let bitmap = font.raster.rasterize_indexed(item.id, options.size)?;
                        let height =
                            u32::try_from(bitmap.height).map_err(|_| TextError::Capacity)?;
                        let region = atlas.insert(&bitmap)?;
                        *entry.insert(CachedGlyph {
                            bearing: bitmap.bearing,
                            height,
                            region,
                        })
                    }
                };
                let origin = placement(baseline, pen, item.offset, cached.bearing, cached.height)?;
                if let Some(region) = cached.region {
                    glyphs.push(PlacedGlyph {
                        region,
                        origin,
                        cluster: item.cluster,
                    });
                }
                for (value, advance) in pen.iter_mut().zip(item.advance) {
                    *value += f64::from(advance);
                }
            }
            max_advance[0] = max_advance[0].max(pen[0]);
            max_advance[1] = max_advance[1].max(pen[1]);
        }
        Ok(TextRun {
            atlas,
            glyphs,
            advance: finite_pixels(max_advance)?,
        })
    }
}
fn shape_fallback_groups(
    text: &str,
    fonts: &[&TextFont],
    options: RunOptions,
    max_runs: usize,
) -> Result<Vec<(usize, Vec<ShapedGlyph>)>, TextError> {
    if max_runs == 0 || text.len() > options.max_text_bytes {
        return Err(TextError::Capacity);
    }
    let mut groups: Vec<(usize, usize, usize)> = Vec::new();
    for (offset, character) in text.char_indices() {
        let end = offset + character.len_utf8();
        let font_index = fonts
            .iter()
            .position(|font| font.raster.has_glyph(character))
            .unwrap_or(0);
        if let Some(last) = groups.last_mut()
            && last.0 == font_index
            && last.2 == offset
        {
            last.2 = end;
        } else {
            groups.push((font_index, offset, end));
        }
        if groups.len() > max_runs {
            return Err(TextError::Capacity);
        }
    }
    let mut runs = Vec::with_capacity(groups.len());
    for (font_index, start, end) in groups {
        let font = fonts.get(font_index).ok_or(TextError::InvalidFont)?;
        let mut shaped = font.shaper.shape(
            &text[start..end],
            options.size,
            RunDirection::LeftToRight,
            options.max_text_bytes,
            options.max_glyphs,
        )?;
        let offset = u32::try_from(start).map_err(|_| TextError::Capacity)?;
        for glyph in &mut shaped {
            glyph.cluster = glyph
                .cluster
                .checked_add(offset)
                .ok_or(TextError::Capacity)?;
        }
        runs.push((font_index, shaped));
    }
    Ok(runs)
}

fn measure_fallback(
    text: &str,
    fonts: &[&TextFont],
    options: RunOptions,
) -> Result<f32, TextError> {
    let runs = shape_fallback_groups(text, fonts, options, 64)?;
    let width: f64 = runs
        .iter()
        .flat_map(|(_, glyphs)| glyphs)
        .map(|glyph| f64::from(glyph.advance[0]))
        .sum();
    if !width.is_finite() || width < 0.0 {
        return Err(TextError::InvalidSize);
    }
    Ok(width as f32)
}

#[derive(Clone, Copy, Debug)]
struct CachedGlyph {
    bearing: [i32; 2],
    height: u32,
    region: Option<GlyphRegion>,
}
fn placement(
    baseline: [f32; 2],
    pen: [f64; 2],
    offset: [f32; 2],
    bearing: [i32; 2],
    height: u32,
) -> Result<[f32; 2], TextError> {
    finite_pixels([
        f64::from(baseline[0]) + pen[0] + f64::from(offset[0]) + f64::from(bearing[0]),
        f64::from(baseline[1])
            - pen[1]
            - f64::from(offset[1])
            - f64::from(bearing[1])
            - f64::from(height),
    ])
}
// Result validated after conversion.
fn finite_pixels(values: [f64; 2]) -> Result<[f32; 2], TextError> {
    let pixels = values.map(|x| x as f32);
    if pixels.iter().all(|x| x.is_finite()) {
        Ok(pixels)
    } else {
        Err(TextError::InvalidSize)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paragraph_wraps_words_and_rejects_line_budget() {
        let bytes = [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "C:/Windows/Fonts/arial.ttf",
        ]
        .iter()
        .find_map(|path| std::fs::read(path).ok())
        .expect("Unicode font fixture");
        let font = TextFont::parse(
            &bytes,
            FontLimits {
                max_font_bytes: 4 * 1024 * 1024,
                max_glyph_pixels: 16384,
                max_size: 128.0,
            },
        )
        .unwrap();
        let options = RunOptions {
            size: 20.0,
            direction: RunDirection::Guess,
            max_text_bytes: 256,
            max_glyphs: 128,
            atlas_size: [256, 256],
            max_atlas_pixels: 65536,
        };
        let paragraph = font
            .prepare_paragraph("one two three four", [0.0, 20.0], options, 55.0, 8)
            .unwrap();
        assert!(paragraph.glyphs().len() > 4);
        let first_y = paragraph.glyphs()[0].origin[1];
        assert!(
            paragraph
                .glyphs()
                .iter()
                .any(|glyph| (glyph.origin[1] - first_y).abs() > 1.0)
        );
        assert!(
            font.prepare_paragraph("one two three four", [0.0, 20.0], options, 55.0, 1)
                .is_err()
        );
        assert!(
            font.prepare_paragraph("a\rb", [0.0, 20.0], options, 55.0, 4)
                .is_err()
        );
    }

    #[test]
    fn bidi_paragraph_places_visual_runs_and_rejects_newlines() {
        let bytes = [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "C:/Windows/Fonts/arial.ttf",
        ]
        .iter()
        .find_map(|path| std::fs::read(path).ok())
        .expect("Unicode font fixture");
        let font = TextFont::parse(
            &bytes,
            FontLimits {
                max_font_bytes: 4 * 1024 * 1024,
                max_glyph_pixels: 16384,
                max_size: 128.0,
            },
        )
        .unwrap();
        let options = RunOptions {
            size: 20.0,
            direction: RunDirection::Guess,
            max_text_bytes: 256,
            max_glyphs: 128,
            atlas_size: [256, 256],
            max_atlas_pixels: 65536,
        };
        let run = font
            .prepare_bidi("abc אבג", [0.0, 20.0], options, 8)
            .unwrap();
        assert!(!run.glyphs().is_empty());
        assert!(run.advance()[0] > 0.0);
        assert_eq!(run.glyphs()[0].cluster, 0);
        assert!(font.prepare_bidi("a\nb", [0.0, 20.0], options, 8).is_err());
        assert!(font.prepare_bidi("abc", [0.0, 20.0], options, 0).is_err());
    }

    #[test]
    fn baseline_offsets_and_descender_follow_y_down_coordinates() {
        let origin = placement([10.0, 40.0], [20.0, 3.0], [2.0, 4.0], [-1, -5], 12).unwrap();
        assert!((origin[0] - 31.0).abs() < f32::EPSILON);
        assert!((origin[1] - 26.0).abs() < f32::EPSILON);
        assert_eq!(finite_pixels([f64::MAX, 0.0]), Err(TextError::InvalidSize));
    }
}

/// Immutable run data, including exact stored pixel positions and atlas bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextRunCheckpoint {
    pub version: u32,
    pub atlas: crate::GlyphAtlasCheckpoint,
    pub glyphs: Vec<PlacedGlyphCheckpoint>,
    pub advance: [u32; 2],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacedGlyphCheckpoint {
    pub origin: [u32; 2],
    pub region_origin: [usize; 2],
    pub region_size: [usize; 2],
    pub cluster: u32,
}
impl TextRun {
    pub fn checkpoint(&self) -> TextRunCheckpoint {
        let Self {
            atlas,
            glyphs,
            advance,
        } = self;
        TextRunCheckpoint {
            version: 1,
            atlas: atlas.checkpoint(),
            advance: advance.map(f32::to_bits),
            glyphs: glyphs
                .iter()
                .map(|glyph| {
                    let PlacedGlyph {
                        region: GlyphRegion { origin, size },
                        origin: position,
                        cluster,
                    } = glyph;
                    PlacedGlyphCheckpoint {
                        origin: position.map(f32::to_bits),
                        region_origin: *origin,
                        region_size: *size,
                        cluster: *cluster,
                    }
                })
                .collect(),
        }
    }
}
impl TextRunCheckpoint {
    pub fn prepare(&self, max_pixels: usize, max_glyphs: usize) -> Result<TextRun, TextError> {
        if self.glyphs.len() > max_glyphs {
            return Err(TextError::Capacity);
        }
        if self.version != 1
            || self
                .advance
                .map(f32::from_bits)
                .iter()
                .any(|v| !v.is_finite())
        {
            return Err(TextError::InvalidSize);
        }
        let atlas = self.atlas.prepare(max_pixels, max_glyphs)?;
        let dimensions = atlas.dimensions();
        let mut regions = std::collections::BTreeSet::new();
        let glyphs = self
            .glyphs
            .iter()
            .map(|glyph| {
                let origin = glyph.origin.map(f32::from_bits);
                if origin.iter().any(|v| !v.is_finite())
                    || (0..2).any(|k| {
                        glyph.region_origin[k] == 0
                            || glyph.region_size[k] == 0
                            || glyph.region_origin[k]
                                .checked_add(glyph.region_size[k])
                                .is_none_or(|end| end >= dimensions[k])
                    })
                {
                    return Err(TextError::InvalidBitmap);
                }
                regions.insert((glyph.region_origin, glyph.region_size));
                Ok(PlacedGlyph {
                    origin,
                    region: GlyphRegion {
                        origin: glyph.region_origin,
                        size: glyph.region_size,
                    },
                    cluster: glyph.cluster,
                })
            })
            .collect::<Result<Vec<_>, TextError>>()?;
        if regions.len() != self.atlas.entries {
            return Err(TextError::InvalidBitmap);
        }
        Ok(TextRun {
            atlas,
            glyphs,
            advance: self.advance.map(f32::from_bits),
        })
    }
}
/// Original face-zero source plus its raster admission policy. Accepted TextRuns
/// have independent records and are restored without re-shaping this font.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextFontCheckpoint {
    pub version: u32,
    pub bytes: Vec<u8>,
    pub max_font_bytes: usize,
    pub max_glyph_pixels: usize,
    pub max_size: u32,
}
impl TextFont {
    pub fn checkpoint(&self) -> TextFontCheckpoint {
        let Self { shaper, raster } = self;
        // Parsed font tables are derived from the same immutable source bytes.
        // Every other raster owner field must receive an explicit save decision.
        let crate::RasterFont { font: _, limits } = raster;
        let FontLimits {
            max_font_bytes,
            max_glyph_pixels,
            max_size,
        } = *limits;
        TextFontCheckpoint {
            version: 1,
            bytes: shaper.checkpoint_bytes(),
            max_font_bytes,
            max_glyph_pixels,
            max_size: max_size.to_bits(),
        }
    }
}
impl TextFontCheckpoint {
    pub fn prepare(&self, limits: FontLimits) -> Result<TextFont, TextError> {
        let max_size = f32::from_bits(self.max_size);
        if !limits.max_size.is_finite() || limits.max_size <= 0. {
            return Err(TextError::InvalidSize);
        }
        if self.bytes.len() > limits.max_font_bytes
            || self.max_font_bytes > limits.max_font_bytes
            || self.max_glyph_pixels > limits.max_glyph_pixels
            || max_size > limits.max_size
        {
            return Err(TextError::Capacity);
        }
        if self.version != 1 {
            return Err(TextError::InvalidFont);
        }
        TextFont::parse(
            &self.bytes,
            FontLimits {
                max_font_bytes: self.max_font_bytes,
                max_glyph_pixels: self.max_glyph_pixels,
                max_size,
            },
        )
    }
}

/// Evaluates the Knuth-Plass line-breaking badness $100 \cdot |r|^3$ from the glue
/// adjustment ratio $r = \frac{L_{\text{target}} - L_{\text{natural}}}{\text{stretch/shrink}}$,
/// clamping over-shrunk lines ($r < -1$) to the infinite badness sentinel `10_000.0`.
#[must_use]
pub fn knuth_plass_line_badness(adjustment_ratio: f32) -> f32 {
    if !adjustment_ratio.is_finite() || adjustment_ratio < -1.0 {
        return 10_000.0;
    }
    (100.0 * adjustment_ratio.abs().powi(3)).min(10_000.0)
}

#[cfg(test)]
mod checkpoint_tests {
    use super::*;
    fn font_bytes() -> Vec<u8> {
        [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "C:/Windows/Fonts/arial.ttf",
        ]
        .iter()
        .find_map(|path| std::fs::read(path).ok())
        .expect("Unicode TrueType font fixture required")
    }
    fn limits() -> FontLimits {
        FontLimits {
            max_font_bytes: 4 * 1024 * 1024,
            max_glyph_pixels: 16384,
            max_size: 128.,
        }
    }
    fn options() -> RunOptions {
        RunOptions {
            size: 18.5,
            direction: RunDirection::Guess,
            max_text_bytes: 4096,
            max_glyphs: 1024,
            atlas_size: [512, 256],
            max_atlas_pixels: 512 * 256,
        }
    }
    #[test]
    fn original_font_and_accepted_runs_rebuild_exact_pixels_and_continue_120_unicode_edits() {
        let bytes = font_bytes();
        let font = TextFont::parse(&bytes, limits()).unwrap();
        let saved = font.checkpoint();
        assert_eq!(saved.bytes, bytes);
        let restored_font = saved.prepare(limits()).unwrap();
        assert_eq!(saved, restored_font.checkpoint());
        for i in 0..120 {
            let text = ["office ffi", "A\u{301} café", "אבג", "سلام", "    "][i % 5];
            let mut opts = options();
            opts.size = 12.25 + (i % 7) as f32;
            let run = font.prepare(text, [-0., opts.size], opts).unwrap();
            let state = run.checkpoint();
            let accepted = state.prepare(512 * 256, 1024).unwrap();
            assert_eq!(accepted.checkpoint(), state);
            assert_eq!(
                restored_font
                    .prepare(text, [-0., opts.size], opts)
                    .unwrap()
                    .checkpoint(),
                state
            );
        }
        let run = font
            .prepare("counter", [0., 18.5], options())
            .unwrap()
            .checkpoint();
        assert!(run.prepare(512 * 256 - 1, 1024).is_err());
        assert!(run.prepare(512 * 256, 1023).is_err());
        let mut bad = run.clone();
        bad.glyphs[0].origin[0] = f32::NAN.to_bits();
        assert!(bad.prepare(512 * 256, 1024).is_err());
        bad = run.clone();
        bad.glyphs[0].region_origin[0] = usize::MAX;
        assert!(bad.prepare(512 * 256, 1024).is_err());
        bad = run;
        bad.atlas.entries += 1;
        assert!(bad.prepare(512 * 256, 1024).is_err());
        assert!(
            saved
                .prepare(FontLimits {
                    max_font_bytes: saved.bytes.len() - 1,
                    ..limits()
                })
                .is_err()
        );
        assert!(
            saved
                .prepare(FontLimits {
                    max_size: 64.,
                    ..limits()
                })
                .is_err()
        );
        assert_eq!(knuth_plass_line_badness(0.0), 0.0);
        assert!((knuth_plass_line_badness(1.0) - 100.0).abs() < 1e-5);
        assert_eq!(knuth_plass_line_badness(-1.5), 10_000.0);
    }
}
