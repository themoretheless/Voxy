//! Mixed-size (`<size=...>`) paragraph layout for [`super::TextFont`].
//!
//! A `<size=` override gives each UTF-8 byte its own absolute logical font
//! size. These entry points mirror the uniform-size `TextFont` shaping paths
//! while keeping every line's baseline shared by all of its glyphs and its
//! height derived from the largest size on that line. Uniform-size callers
//! keep using the legacy paths in `run.rs` unchanged; only mixed-size labels
//! route here.
use super::*;

/// One rendered line of a mixed-size layout, in block-local logical pixels.
///
/// A mixed-size run (`TextRun::lines` non-empty) records every logical line it
/// laid out, including blank paragraphs, so hosts do not need to reproduce the
/// wrap decision to place per-line decoration bands or to measure block
/// height. Uniform-size runs keep an empty list and derive line geometry from
/// glyph positions exactly as they did before `<size>` existed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextLineMetric {
    /// Baseline y relative to the block origin (`baseline[1] - options.size`).
    pub baseline: f32,
    /// Largest font size used by a glyph on this line (`options.size` for an
    /// empty line).
    pub size: f32,
    /// Effective line height `max(1.0, size * 1.2) * line_spacing`.
    pub height: f32,
}

/// One already-shaped piece of a `TextRun`: glyphs sharing a face, font size,
/// baseline and line. Uniform-size layouts use [`FontRun::uniform`]; the
/// mixed-size paragraph paths attach one piece per size/face group.
pub(super) struct FontRun {
    pub(super) font_index: usize,
    pub(super) glyphs: Vec<ShapedGlyph>,
    pub(super) baseline: [f32; 2],
    pub(super) word_gaps: Vec<usize>,
    pub(super) size: f32,
    pub(super) line: u32,
}
impl FontRun {
    pub(super) fn uniform(
        font_index: usize,
        glyphs: Vec<ShapedGlyph>,
        baseline: [f32; 2],
        word_gaps: Vec<usize>,
        size: f32,
    ) -> Self {
        Self {
            font_index,
            glyphs,
            baseline,
            word_gaps,
            size,
            line: 0,
        }
    }
}

/// One shaped same-face same-size group of a mixed-size layout.
struct SizedShapedRun {
    font_index: usize,
    size: f32,
    glyphs: Vec<ShapedGlyph>,
}

/// One wrapped line of a mixed-size paragraph layout.
#[derive(Clone, Default)]
struct SizedLine {
    text: String,
    /// Source byte for every byte of `text`.
    source: Vec<usize>,
    /// Font size for every byte of `text`.
    sizes: Vec<f32>,
}

impl SizedLine {
    fn word(text: &str, start: usize, end: usize, sizes: &[f32]) -> Self {
        Self {
            text: text[start..end].to_owned(),
            source: (start..end).collect(),
            sizes: sizes[start..end].to_vec(),
        }
    }
}

/// True when `sizes` assigns one finite positive logical size to every UTF-8
/// byte of `text` (all bytes of a character must share its size).
fn sized_text_valid(text: &str, sizes: &[f32]) -> Result<(), TextError> {
    if sizes.len() != text.len() || sizes.iter().any(|size| !size.is_finite() || *size <= 0.0) {
        return Err(TextError::InvalidSize);
    }
    Ok(())
}

/// Largest size on a line (`fallback` for an empty line).
fn sized_line_size(sizes: &[f32], fallback: f32) -> f32 {
    let mut largest = f32::NEG_INFINITY;
    for size in sizes {
        if *size > largest {
            largest = *size;
        }
    }
    if largest.is_finite() {
        largest
    } else {
        fallback
    }
}

/// Source byte ranges of the `split_whitespace` words in `text[start..end]`.
fn sized_word_ranges(text: &str, start: usize, end: usize) -> Vec<(usize, usize)> {
    let mut words = Vec::new();
    let mut word_start = None;
    for (offset, character) in text[start..end].char_indices() {
        let at = start + offset;
        if character.is_whitespace() {
            if let Some(begin) = word_start.take() {
                words.push((begin, at));
            }
        } else if word_start.is_none() {
            word_start = Some(at);
        }
    }
    if let Some(begin) = word_start {
        words.push((begin, end));
    }
    words
}

/// Greedy word wrapping with per-character font sizes. Mirrors the legacy
/// paragraph line builder (paragraphs split on `\n`, whitespace runs collapsed
/// to one space mapped to the first source byte of the run) while measuring
/// every candidate at the sizes its characters carry.
fn wrap_sized_lines(
    text: &str,
    sizes: &[f32],
    max_width: f32,
    max_lines: usize,
    mut measure: impl FnMut(&str, &[f32]) -> Result<f32, TextError>,
) -> Result<Vec<SizedLine>, TextError> {
    let mut lines: Vec<SizedLine> = Vec::new();
    let mut paragraph_start = 0_usize;
    loop {
        let remainder = &text[paragraph_start..];
        let newline = remainder.find('\n');
        let paragraph_end = paragraph_start + newline.unwrap_or(remainder.len());
        let mut current: Option<SizedLine> = None;
        let mut previous_end = paragraph_start;
        for (word_start, word_end) in sized_word_ranges(text, paragraph_start, paragraph_end) {
            let next = if let Some(line) = current.take() {
                let mut candidate = line.clone();
                let gap = previous_end;
                candidate.text.push(' ');
                candidate.source.push(gap);
                candidate.sizes.push(sizes[gap]);
                candidate.text.push_str(&text[word_start..word_end]);
                candidate.source.extend(word_start..word_end);
                candidate
                    .sizes
                    .extend_from_slice(&sizes[word_start..word_end]);
                if measure(&candidate.text, &candidate.sizes)? <= max_width {
                    candidate
                } else {
                    lines.push(line);
                    if lines.len() > max_lines {
                        return Err(TextError::Capacity);
                    }
                    SizedLine::word(text, word_start, word_end, sizes)
                }
            } else {
                SizedLine::word(text, word_start, word_end, sizes)
            };
            current = Some(next);
            previous_end = word_end;
        }
        lines.push(current.unwrap_or_default());
        if lines.len() > max_lines {
            return Err(TextError::Capacity);
        }
        match newline {
            Some(offset) => paragraph_start += offset + 1,
            None => break,
        }
    }
    Ok(lines)
}

/// Per-line baseline/size/height metrics for a mixed-size layout. The block
/// starts at `baseline_y - base`; each line is `spacing.line_height(line_size)`
/// tall and its baseline sits `line_size` below the line top.
fn sized_line_metrics(
    lines: &[SizedLine],
    base: f32,
    baseline_y: f32,
    spacing: TextSpacing,
) -> Vec<TextLineMetric> {
    let mut top = baseline_y - base;
    lines
        .iter()
        .map(|line| {
            let size = if line.text.is_empty() {
                base
            } else {
                line.sizes.iter().copied().fold(f32::NEG_INFINITY, f32::max)
            };
            let height = spacing.line_height(size);
            let baseline = top + size;
            top += height;
            TextLineMetric {
                baseline,
                size,
                height,
            }
        })
        .collect()
}

/// Shapes one LTR line at per-character font sizes, choosing the first face
/// that has each character (same grouping as [`shape_fallback_groups`], split
/// further whenever the size changes).
fn shape_sized_fallback_groups(
    text: &str,
    sizes: &[f32],
    fonts: &[&TextFont],
    options: RunOptions,
    max_runs: usize,
) -> Result<Vec<SizedShapedRun>, TextError> {
    if max_runs == 0 || text.len() > options.max_text_bytes {
        return Err(TextError::Capacity);
    }
    // (font_index, size bits, start, end)
    let mut groups: Vec<(usize, u32, usize, usize)> = Vec::new();
    for (offset, character) in text.char_indices() {
        let end = offset + character.len_utf8();
        let font_index = fonts
            .iter()
            .position(|font| font.raster.has_glyph(character))
            .unwrap_or(0);
        let size_bits = sizes[offset].to_bits();
        if let Some(last) = groups.last_mut()
            && last.0 == font_index
            && last.1 == size_bits
            && last.3 == offset
        {
            last.3 = end;
        } else {
            groups.push((font_index, size_bits, offset, end));
        }
        if groups.len() > max_runs {
            return Err(TextError::Capacity);
        }
    }
    let mut runs = Vec::with_capacity(groups.len());
    for (font_index, size_bits, start, end) in groups {
        let font = fonts.get(font_index).ok_or(TextError::InvalidFont)?;
        let size = f32::from_bits(size_bits);
        let mut glyphs = font.shaper.shape(
            &text[start..end],
            size,
            RunDirection::LeftToRight,
            options.max_text_bytes,
            options.max_glyphs,
        )?;
        let offset = u32::try_from(start).map_err(|_| TextError::Capacity)?;
        for glyph in &mut glyphs {
            glyph.cluster = glyph
                .cluster
                .checked_add(offset)
                .ok_or(TextError::Capacity)?;
        }
        runs.push(SizedShapedRun {
            font_index,
            size,
            glyphs,
        });
    }
    Ok(runs)
}

/// Total shaped advance of a mixed-size line with optional character/word
/// spacing, using the same per-glyph spacing rule as the legacy paths.
fn measure_sized_groups(
    groups: &[SizedShapedRun],
    text: &str,
    spacing: TextSpacing,
) -> Result<f32, TextError> {
    let word_gaps = word_gap_clusters(text);
    let width: f64 = groups
        .iter()
        .flat_map(|group| &group.glyphs)
        .map(|glyph| {
            let word_gap = word_gaps.binary_search(&(glyph.cluster as usize)).is_ok();
            spaced_advance_x(
                glyph.advance[0],
                spacing.character_spacing,
                spacing.word_spacing,
                word_gap,
            )
        })
        .sum();
    if !width.is_finite() || width < 0.0 {
        return Err(TextError::InvalidSize);
    }
    Ok(width as f32)
}

impl TextFont {
    /// Shapes one LTR line at per-character font sizes, choosing a fallback
    /// face per character. Mirrors [`Self::prepare_fallback_with_spacing`] but
    /// every character is shaped and rasterized at the size `sizes` gives its
    /// first byte.
    ///
    /// `sizes` must contain one finite positive logical size per UTF-8 byte of
    /// `text` (all bytes of a character share its size). The single line's
    /// baseline is `baseline[1] - options.size + line_size`, where `line_size`
    /// is the largest size on the line, so all glyphs share one baseline and
    /// the block occupies `line_size * 1.2 * line_spacing`. With `sizes` all
    /// equal to `options.size` the geometry matches the legacy single-line
    /// path bit-for-bit.
    /// # Errors
    /// Rejects invalid sizes/spacing, newlines and the same shape/raster/atlas
    /// budgets as `prepare_fallback_with_spacing`.
    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors prepare_fallback_with_spacing plus the per-byte sizes"
    )]
    pub fn prepare_sized_fallback_with_spacing(
        &self,
        text: &str,
        baseline: [f32; 2],
        options: RunOptions,
        sizes: &[f32],
        fallbacks: &[&TextFont],
        max_runs: usize,
        spacing: TextSpacing,
    ) -> Result<TextRun, TextError> {
        spacing.validated()?;
        sized_text_valid(text, sizes)?;
        if text.is_empty() {
            return self.prepare_with_spacing(text, baseline, options, spacing);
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
        let groups = shape_sized_fallback_groups(text, sizes, &fonts, options, max_runs)?;
        let word_gaps = word_gap_clusters(text);
        let line_size = sized_line_size(sizes, options.size);
        let height = spacing.line_height(line_size);
        let line_baseline = baseline[1] - options.size + line_size;
        let metrics = vec![TextLineMetric {
            baseline: line_baseline,
            size: line_size,
            height,
        }];
        let runs = groups
            .into_iter()
            .map(|group| FontRun {
                font_index: group.font_index,
                glyphs: group.glyphs,
                baseline: [baseline[0], line_baseline],
                word_gaps: word_gaps.clone(),
                size: group.size,
                line: 0,
            })
            .collect();
        self.prepare_font_runs(runs, &fonts, options, spacing, metrics)
    }

    /// Lays out paragraphs at per-character font sizes with greedy word
    /// wrapping and the Unicode bidi algorithm (one face covers the text).
    ///
    /// Wrapping, collapsed whitespace and source-cluster mapping match
    /// [`Self::prepare_paragraph_with_spacing`]; only the size of each glyph
    /// varies. Lines share one baseline per line: the block starts at
    /// `baseline[1] - options.size`, each line is
    /// `max(1.0, line_size * 1.2) * line_spacing` tall (where `line_size` is the
    /// largest size used on the line, `options.size` for an empty line) and its
    /// baseline sits `line_size` below the line top. See [`TextRun::lines`].
    /// A same-size range is emitted as one visual run internally; RTL visual
    /// runs are split by size and placed in visual order.
    /// # Errors
    /// Rejects invalid sizes/spacing, invalid width/line budgets, carriage
    /// returns, oversized text and shaping/raster/atlas errors.
    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors prepare_paragraph_with_spacing plus the per-byte sizes"
    )]
    pub fn prepare_sized_paragraph_with_spacing(
        &self,
        text: &str,
        baseline: [f32; 2],
        options: RunOptions,
        sizes: &[f32],
        max_width: f32,
        max_lines: usize,
        spacing: TextSpacing,
    ) -> Result<TextRun, TextError> {
        spacing.validated()?;
        sized_text_valid(text, sizes)?;
        if !max_width.is_finite() || max_width <= 0.0 || max_lines == 0 {
            return Err(TextError::InvalidSize);
        }
        if text.len() > options.max_text_bytes {
            return Err(TextError::Capacity);
        }
        if text.contains('\r') {
            return Err(TextError::InvalidSize);
        }
        let lines = wrap_sized_lines(
            text,
            sizes,
            max_width,
            max_lines,
            |candidate, candidate_sizes| {
                let groups = self.shape_sized_bidi(candidate, candidate_sizes, options, 16)?;
                measure_sized_groups(&groups, candidate, spacing)
            },
        )?;
        let metrics = sized_line_metrics(&lines, options.size, baseline[1], spacing);
        let mut runs = Vec::new();
        for (index, line) in lines.iter().enumerate() {
            let word_gaps = remap_word_gaps(word_gap_clusters(&line.text), &line.source);
            for mut group in self.shape_sized_bidi(&line.text, &line.sizes, options, 16)? {
                remap_line_clusters(&mut group.glyphs, &line.source)?;
                runs.push(FontRun {
                    font_index: group.font_index,
                    glyphs: group.glyphs,
                    baseline: [baseline[0], metrics[index].baseline],
                    word_gaps: word_gaps.clone(),
                    size: group.size,
                    line: index as u32,
                });
            }
        }
        self.prepare_font_runs(runs, &[self], options, spacing, metrics)
    }

    /// Lays out LTR paragraphs at per-character font sizes with a fallback
    /// face chosen per character. Mirrors
    /// [`Self::prepare_paragraph_fallback_with_spacing`] with the mixed-size
    /// line/baseline rules of [`Self::prepare_sized_paragraph_with_spacing`].
    /// RTL input is rejected exactly like the uniform fallback paragraph path.
    /// # Errors
    /// Rejects invalid sizes/spacing, RTL input, invalid width/line budgets,
    /// carriage returns, oversized text and shaping/raster/atlas errors.
    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors prepare_sized_paragraph_with_spacing plus fallback faces"
    )]
    pub fn prepare_sized_paragraph_fallback_with_spacing(
        &self,
        text: &str,
        baseline: [f32; 2],
        options: RunOptions,
        sizes: &[f32],
        fallbacks: &[&TextFont],
        max_width: f32,
        max_lines: usize,
        spacing: TextSpacing,
    ) -> Result<TextRun, TextError> {
        spacing.validated()?;
        sized_text_valid(text, sizes)?;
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
        let lines = wrap_sized_lines(
            text,
            sizes,
            max_width,
            max_lines,
            |candidate, candidate_sizes| {
                let groups =
                    shape_sized_fallback_groups(candidate, candidate_sizes, &fonts, options, 64)?;
                measure_sized_groups(&groups, candidate, spacing)
            },
        )?;
        let metrics = sized_line_metrics(&lines, options.size, baseline[1], spacing);
        let mut runs = Vec::new();
        for (index, line) in lines.iter().enumerate() {
            let word_gaps = remap_word_gaps(word_gap_clusters(&line.text), &line.source);
            for mut group in
                shape_sized_fallback_groups(&line.text, &line.sizes, &fonts, options, 64)?
            {
                remap_line_clusters(&mut group.glyphs, &line.source)?;
                runs.push(FontRun {
                    font_index: group.font_index,
                    glyphs: group.glyphs,
                    baseline: [baseline[0], metrics[index].baseline],
                    word_gaps: word_gaps.clone(),
                    size: group.size,
                    line: index as u32,
                });
            }
        }
        self.prepare_font_runs(runs, &fonts, options, spacing, metrics)
    }

    /// Shapes one line with bidi and per-character font sizes: visual runs are
    /// split into same-size subranges, RTL subranges emitted in visual order
    /// (reverse logical order).
    fn shape_sized_bidi(
        &self,
        text: &str,
        sizes: &[f32],
        options: RunOptions,
        max_runs: usize,
    ) -> Result<Vec<SizedShapedRun>, TextError> {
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
        let mut runs = Vec::new();
        for range in ranges {
            let rtl = levels[range.start].is_rtl();
            let direction = if rtl {
                RunDirection::RightToLeft
            } else {
                RunDirection::LeftToRight
            };
            let mut boundaries = Vec::new();
            let mut at = range.start;
            while at < range.end {
                boundaries.push(at);
                let size = sizes[at];
                let Some(character) = text[at..].chars().next() else {
                    return Err(TextError::InvalidSize);
                };
                at += character.len_utf8();
                while at < range.end && sizes[at].to_bits() == size.to_bits() {
                    let Some(character) = text[at..].chars().next() else {
                        return Err(TextError::InvalidSize);
                    };
                    at += character.len_utf8();
                }
            }
            boundaries.push(range.end);
            let count = boundaries.len() - 1;
            for index in 0..count {
                let sub = if rtl { count - 1 - index } else { index };
                let (start, end) = (boundaries[sub], boundaries[sub + 1]);
                let size = sizes[start];
                let mut glyphs = self.shaper.shape(
                    &text[start..end],
                    size,
                    direction,
                    options.max_text_bytes,
                    options.max_glyphs,
                )?;
                let offset = u32::try_from(start).map_err(|_| TextError::Capacity)?;
                for glyph in &mut glyphs {
                    glyph.cluster = glyph
                        .cluster
                        .checked_add(offset)
                        .ok_or(TextError::Capacity)?;
                }
                runs.push(SizedShapedRun {
                    font_index: 0,
                    size,
                    glyphs,
                });
                if runs.len() > max_runs.saturating_mul(32) {
                    return Err(TextError::Capacity);
                }
            }
        }
        let glyph_count: usize = runs.iter().map(|run| run.glyphs.len()).sum();
        if glyph_count > options.max_glyphs {
            return Err(TextError::Capacity);
        }
        Ok(runs)
    }
}

pub(super) fn shape_fallback_groups(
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

pub(super) fn measure_fallback(
    text: &str,
    fonts: &[&TextFont],
    options: RunOptions,
    spacing: TextSpacing,
) -> Result<f32, TextError> {
    let runs = shape_fallback_groups(text, fonts, options, 64)?;
    let word_gaps = word_gap_clusters(text);
    let width: f64 = runs
        .iter()
        .flat_map(|(_, glyphs)| glyphs)
        .map(|glyph| {
            let word_gap = word_gaps.binary_search(&(glyph.cluster as usize)).is_ok();
            spaced_advance_x(
                glyph.advance[0],
                spacing.character_spacing,
                spacing.word_spacing,
                word_gap,
            )
        })
        .sum();
    if !width.is_finite() || width < 0.0 {
        return Err(TextError::InvalidSize);
    }
    Ok(width as f32)
}
