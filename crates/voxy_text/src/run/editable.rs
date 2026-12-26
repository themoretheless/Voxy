//! Bounded, horizontally scrolling text for editable game fields.
use super::{
    FontLimits, FontRun, RunOptions, TextError, TextFont, TextRun, TextSpacing, bidi_visual_runs,
    measure_fallback, shape_fallback_groups, word_gap_clusters,
};
use std::sync::OnceLock;

fn input_fallback() -> Result<&'static TextFont, TextError> {
    static HACK: OnceLock<Result<TextFont, TextError>> = OnceLock::new();
    HACK.get_or_init(|| {
        TextFont::parse(
            epaint_default_fonts::HACK_REGULAR,
            FontLimits {
                max_font_bytes: 512 * 1024,
                max_glyph_pixels: 256 * 256,
                max_size: 128.,
            },
        )
    })
    .as_ref()
    .map_err(|error| *error)
}

/// Layout parameters for a single line. The caret is a UTF-8 byte offset.
#[derive(Clone, Copy, Debug)]
pub struct EditableLine<'a> {
    pub text: &'a str,
    pub cursor: usize,
    pub width: f32,
}

/// Layout parameters for a multiline editable field. `text` may contain hard
/// `\n` line breaks; the field wraps at `width` instead of scrolling a
/// single-line window. `cursor` is validated as a UTF-8 boundary; multiline
/// fields lay out the whole value, so the caret does not affect the row breaks.
#[derive(Clone, Copy, Debug)]
pub struct EditableParagraph<'a> {
    pub text: &'a str,
    pub cursor: usize,
    pub width: f32,
}

/// One visual row of a multiline editable layout, in block-local pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct EditableTextLine {
    /// Source byte range `[start, end)` of the row's text (never includes the
    /// hard `\n` terminator).
    pub start: usize,
    pub end: usize,
    /// True when source byte `end` is a hard `\n` terminator.
    pub newline: bool,
    /// Block-local caret top: the sum of all previous row heights.
    pub top: f32,
    /// Row height (`TextSpacing::line_height(size)`).
    pub height: f32,
    /// Row pen advance in pixels.
    pub advance: f32,
    /// `(UTF-8 byte offset, row-local x)` for every source char boundary in
    /// `[start, end]`, including both row ends. Byte offsets are absolute
    /// source offsets; a wrapped boundary byte appears as the end of the
    /// previous row and the start of the next row.
    pub boundaries: Vec<(usize, f32)>,
}

/// Row geometry of a multiline editable field. Stored on the shaped
/// [`TextRun`] and consumed by caret/click/selection layouts.
#[derive(Clone, Debug, PartialEq)]
pub struct EditableTextLayout {
    pub lines: Vec<EditableTextLine>,
}

#[derive(Clone, Copy, Debug)]
struct VisualLine {
    start: usize,
    end: usize,
    newline: bool,
}

impl TextFont {
    /// Shapes a bounded window around the caret. Missing scalars use the bundled
    /// face and, when absent there as well, its replacement glyph. Cluster offsets
    /// always refer to the original input, including outside the visible prefix.
    /// # Errors
    /// Rejects bad offsets, multiline input, invalid metrics and exhausted budgets.
    pub fn prepare_editable(
        &self,
        line: EditableLine<'_>,
        baseline: [f32; 2],
        options: RunOptions,
        fallbacks: &[&Self],
    ) -> Result<TextRun, TextError> {
        self.prepare_editable_with_spacing(line, baseline, options, fallbacks, TextSpacing::NONE)
    }

    /// [`Self::prepare_editable`] with optional character spacing. The same
    /// effective advances drive the caret window scroll, `TextRun::advance`
    /// and the caret/click mapping of the prepared run.
    /// # Errors
    /// Rejects invalid spacing and the same inputs as `prepare_editable`.
    pub fn prepare_editable_with_spacing(
        &self,
        line: EditableLine<'_>,
        baseline: [f32; 2],
        options: RunOptions,
        fallbacks: &[&Self],
        spacing: TextSpacing,
    ) -> Result<TextRun, TextError> {
        spacing.validated()?;
        if line.text.len() > options.max_text_bytes || options.max_glyphs == 0 {
            return Err(TextError::Capacity);
        }
        if !line.width.is_finite()
            || line.width <= 0.
            || !line.text.is_char_boundary(line.cursor)
            || line.text.chars().any(char::is_control)
        {
            return Err(TextError::InvalidSize);
        }
        let offsets: Vec<_> = line
            .text
            .char_indices()
            .map(|(offset, _)| offset)
            .chain([line.text.len()])
            .collect();
        let count = offsets.len() - 1;
        let caret = offsets
            .binary_search(&line.cursor)
            .map_err(|_| TextError::InvalidSize)?;
        let mut limit = count.min(options.max_glyphs);
        loop {
            // Keep context on both sides of a mid-string caret.
            let start = caret.saturating_sub(limit - limit / 4).min(count - limit);
            let bytes = offsets[start]..offsets[start + limit];
            let result = self.editable_window(
                &line.text[bytes.clone()],
                baseline,
                options,
                fallbacks,
                spacing,
            );
            match result {
                Ok(mut run) => {
                    run.position_window(bytes.start, bytes.end, line)?;
                    return Ok(run);
                }
                // A large face can exhaust atlas space before the glyph limit.
                Err(TextError::Capacity) if limit > 1 => limit /= 2,
                Err(error) => return Err(error),
            }
        }
    }

    fn editable_window(
        &self,
        text: &str,
        baseline: [f32; 2],
        options: RunOptions,
        fallbacks: &[&Self],
        spacing: TextSpacing,
    ) -> Result<TextRun, TextError> {
        let mut faces = Vec::with_capacity(fallbacks.len() + 2);
        faces.push(self);
        faces.extend_from_slice(fallbacks);
        if !text
            .chars()
            .all(|c| faces.iter().any(|font| font.has_glyph(c)))
        {
            faces.push(input_fallback()?);
        }
        for face in &faces {
            if face.supports_text(text) {
                match face.prepare_bidi_with_spacing(text, baseline, options, 64, spacing) {
                    Err(TextError::MissingGlyph) => {}
                    result => return result,
                }
            }
        }
        let last = input_fallback()?;
        let replacement = if last.has_glyph('\u{fffd}') {
            '\u{fffd}'
        } else {
            '?'
        };
        // A replacement may occupy a different number of UTF-8 bytes.
        let mut display = String::new();
        let mut source = Vec::new();
        for (offset, c) in text.char_indices() {
            source.push((display.len(), offset));
            display.push(if faces.iter().any(|font| font.has_glyph(c)) {
                c
            } else {
                replacement
            });
        }
        if display.len() > options.max_text_bytes {
            return Err(TextError::Capacity);
        }
        faces.push(last);
        let mut run = self.prepare_fallback_with_spacing(
            &display,
            baseline,
            options,
            &faces[1..],
            64,
            spacing,
        )?;
        for glyph in &mut run.glyphs {
            let i = source
                .binary_search_by_key(&(glyph.cluster as usize), |(index, _)| *index)
                .map_err(|_| TextError::InvalidBitmap)?;
            glyph.cluster = u32::try_from(source[i].1).map_err(|_| TextError::Capacity)?;
        }
        Ok(run)
    }

    /// Shapes a multiline editable field: hard `\n` line breaks become rows,
    /// each hard line word-wraps at `width`, and the returned run carries
    /// [`EditableTextLayout`] row geometry for caret/click/selection mapping.
    /// Unlike [`Self::prepare_editable`] spaces are never collapsed and no
    /// horizontal scroll window is applied; the full value is laid out.
    /// # Errors
    /// Rejects bad offsets, non-`\n` control characters, invalid metrics,
    /// exhausted glyph/atlas budgets and shaping errors.
    pub fn prepare_editable_multiline(
        &self,
        paragraph: EditableParagraph<'_>,
        baseline: [f32; 2],
        options: RunOptions,
        fallbacks: &[&Self],
    ) -> Result<TextRun, TextError> {
        self.prepare_editable_multiline_with_spacing(
            paragraph,
            baseline,
            options,
            fallbacks,
            TextSpacing::NONE,
        )
    }

    /// [`Self::prepare_editable_multiline`] with optional character/word/line
    /// spacing. The same effective spacing drives wrapping, row baselines,
    /// `TextRun::advance` and the caret geometry.
    /// # Errors
    /// Rejects invalid spacing and the same inputs as
    /// [`Self::prepare_editable_multiline`].
    pub fn prepare_editable_multiline_with_spacing(
        &self,
        paragraph: EditableParagraph<'_>,
        baseline: [f32; 2],
        options: RunOptions,
        fallbacks: &[&Self],
        spacing: TextSpacing,
    ) -> Result<TextRun, TextError> {
        spacing.validated()?;
        let text = paragraph.text;
        if text.len() > options.max_text_bytes || options.max_glyphs == 0 {
            return Err(TextError::Capacity);
        }
        if !paragraph.width.is_finite()
            || paragraph.width <= 0.0
            || !text.is_char_boundary(paragraph.cursor)
            || text
                .chars()
                .any(|character| character.is_control() && character != '\n')
        {
            return Err(TextError::InvalidSize);
        }
        let line_height = spacing.line_height(options.size);
        if !line_height.is_finite() || line_height <= 0.0 {
            return Err(TextError::InvalidSize);
        }
        let visual =
            self.editable_visual_lines(text, paragraph.width, options, fallbacks, spacing)?;
        // One font pool for every row: `self`, authored fallbacks and (when
        // parseable) the bundled input fallback at the end. Rows decide whether
        // the input fallback takes part in whole-face selection exactly like
        // `editable_window` does.
        let mut fonts: Vec<&TextFont> = Vec::with_capacity(fallbacks.len() + 2);
        fonts.push(self);
        fonts.extend_from_slice(fallbacks);
        let base_font_count = fonts.len();
        if let Ok(input) = input_fallback() {
            fonts.push(input);
        }
        let mut runs = Vec::new();
        let mut used_glyphs = 0_usize;
        for (index, line) in visual.iter().enumerate() {
            let line_text = &text[line.start..line.end];
            let line_baseline = [baseline[0], baseline[1] + index as f32 * line_height];
            let mut line_runs = self.shape_editable_line_runs(
                line_text,
                line.start,
                line_baseline,
                options,
                &fonts,
                base_font_count,
                index as u32,
            )?;
            let line_glyphs: usize = line_runs.iter().map(|run| run.glyphs.len()).sum();
            used_glyphs = used_glyphs.saturating_add(line_glyphs);
            if used_glyphs > options.max_glyphs {
                return Err(TextError::Capacity);
            }
            if line_glyphs == 0 {
                // Empty rows (and whitespace-only rows whose shaper emits no
                // placed glyph) need no FontRun.
                line_runs.clear();
            }
            runs.extend(line_runs);
        }
        let mut run = self.prepare_font_runs(runs, &fonts, options, spacing, Vec::new())?;
        let mut rows = Vec::with_capacity(visual.len());
        let mut top = 0.0_f32;
        for line in &visual {
            let mut advance = 0.0_f32;
            for span in &run.spans {
                let cluster = span.cluster as usize;
                if cluster >= line.start && cluster < line.end {
                    advance = advance.max(span.end);
                }
            }
            let mut boundaries = Vec::with_capacity(line.end - line.start + 1);
            for (offset, _) in text[line.start..line.end].char_indices() {
                let byte = line.start + offset;
                let x = run
                    .glyphs
                    .iter()
                    .find(|glyph| {
                        let cluster = glyph.cluster as usize;
                        cluster >= byte && cluster < line.end
                    })
                    .map_or(advance, |glyph| glyph.origin[0] - baseline[0]);
                boundaries.push((byte, x));
            }
            boundaries.push((line.end, advance));
            rows.push(EditableTextLine {
                start: line.start,
                end: line.end,
                newline: line.newline,
                top,
                height: line_height,
                advance,
                boundaries,
            });
            top += line_height;
        }
        run.editable = Some(Box::new(EditableTextLayout { lines: rows }));
        Ok(run)
    }

    /// Splits `text` into visual rows: hard `\n` rows first, then greedy
    /// width wrapping within each hard line (preferring a break after the last
    /// whitespace that fits, otherwise breaking at the last fitting char
    /// boundary; a single glyph wider than `width` gets its own row).
    fn editable_visual_lines(
        &self,
        text: &str,
        width: f32,
        options: RunOptions,
        fallbacks: &[&Self],
        spacing: TextSpacing,
    ) -> Result<Vec<VisualLine>, TextError> {
        let mut lines = Vec::new();
        let mut hard_start = 0_usize;
        loop {
            let newline_offset = text[hard_start..].find('\n').map(|at| hard_start + at);
            let hard_end = newline_offset.unwrap_or(text.len());
            let has_newline = newline_offset.is_some();
            let mut line_start = hard_start;
            if hard_start == hard_end {
                lines.push(VisualLine {
                    start: hard_start,
                    end: hard_end,
                    newline: has_newline,
                });
            } else {
                loop {
                    if self.measure_editable_segment(
                        &text[line_start..hard_end],
                        options,
                        fallbacks,
                        spacing,
                    )? <= width
                    {
                        lines.push(VisualLine {
                            start: line_start,
                            end: hard_end,
                            newline: has_newline,
                        });
                        break;
                    }
                    let fit_end = self.editable_fitting_prefix(
                        text, line_start, hard_end, width, options, fallbacks, spacing,
                    )?;
                    let mut break_at = editable_break_after_whitespace(text, line_start, fit_end);
                    // A word that fits exactly but whose following separator
                    // does not: keep the separator on this row (it is
                    // invisible trailing whitespace) so the next row does not
                    // start with a leading space.
                    if break_at == fit_end
                        && let Some(next) = text[fit_end..hard_end].chars().next()
                        && next.is_whitespace()
                    {
                        break_at = fit_end + next.len_utf8();
                    }
                    lines.push(VisualLine {
                        start: line_start,
                        end: break_at,
                        newline: false,
                    });
                    line_start = break_at;
                }
            }
            match newline_offset {
                Some(_) => hard_start = hard_end + 1,
                None => break,
            }
        }
        Ok(lines)
    }

    /// Largest char-boundary prefix of `text[start..end]` whose measured
    /// advance fits `width`. Returns at least one char even when that char
    /// alone is wider than `width`.
    #[expect(
        clippy::too_many_arguments,
        reason = "wrapping shares the per-field width, options, fallbacks and spacing context"
    )]
    fn editable_fitting_prefix(
        &self,
        text: &str,
        start: usize,
        end: usize,
        width: f32,
        options: RunOptions,
        fallbacks: &[&Self],
        spacing: TextSpacing,
    ) -> Result<usize, TextError> {
        let boundaries = text[start..end]
            .char_indices()
            .map(|(offset, _)| start + offset)
            .chain(std::iter::once(end))
            .collect::<Vec<_>>();
        let mut low = 0_usize;
        let mut high = boundaries.len() - 1;
        while low + 1 < high {
            let mid = usize::midpoint(low, high);
            let candidate = &text[start..boundaries[mid]];
            if self.measure_editable_segment(candidate, options, fallbacks, spacing)? <= width {
                low = mid;
            } else {
                high = mid;
            }
        }
        Ok(boundaries[low.max(1).min(boundaries.len() - 1)])
    }

    /// Measures a single visual row exactly like the shaper will lay it out:
    /// first face whose font covers the row, otherwise the same bounded
    /// per-glyph fallback/replacement path as `editable_window`.
    fn measure_editable_segment(
        &self,
        text: &str,
        options: RunOptions,
        fallbacks: &[&Self],
        spacing: TextSpacing,
    ) -> Result<f32, TextError> {
        if text.is_empty() {
            return Ok(0.0);
        }
        for face in std::iter::once(self).chain(fallbacks.iter().copied()) {
            if face.supports_text(text) {
                return face.measure_bidi(text, options, spacing);
            }
        }
        let mut fonts: Vec<&TextFont> = Vec::with_capacity(fallbacks.len() + 2);
        fonts.push(self);
        fonts.extend_from_slice(fallbacks);
        let last = input_fallback()?;
        let replacement = if last.has_glyph('\u{fffd}') {
            '\u{fffd}'
        } else {
            '?'
        };
        let mut display = String::new();
        for character in text.chars() {
            display.push(if fonts.iter().any(|font| font.has_glyph(character)) {
                character
            } else {
                replacement
            });
        }
        fonts.push(last);
        if display.len() > options.max_text_bytes {
            return Err(TextError::Capacity);
        }
        measure_fallback(&display, &fonts, options, spacing)
    }

    /// Shapes one visual row into `FontRun`s at absolute source clusters. The
    /// face/replacement choice mirrors `editable_window`. `fonts` holds the
    /// shared pool (`self`, authored fallbacks, optional bundled fallback);
    /// `base_font_count` is the pool size without that bundled fallback.
    #[expect(
        clippy::too_many_arguments,
        reason = "row shaping shares the source offset, font pool, baseline and line index"
    )]
    fn shape_editable_line_runs(
        &self,
        text: &str,
        source_start: usize,
        baseline: [f32; 2],
        options: RunOptions,
        fonts: &[&Self],
        base_font_count: usize,
        line: u32,
    ) -> Result<Vec<FontRun>, TextError> {
        if text.is_empty() {
            return Ok(Vec::new());
        }
        let line_missing = text.chars().any(|character| {
            !fonts[..base_font_count]
                .iter()
                .any(|f| f.has_glyph(character))
        });
        let face_limit = if line_missing {
            fonts.len()
        } else {
            base_font_count
        };
        let source_offset = u32::try_from(source_start).map_err(|_| TextError::Capacity)?;
        for (index, face) in fonts[..face_limit].iter().enumerate() {
            if face.supports_text(text) {
                let shaped = match face.shape_bidi(text, options, 64) {
                    Ok(shaped) => shaped,
                    Err(TextError::MissingGlyph) => continue,
                    Err(error) => return Err(error),
                };
                let mut glyphs = shaped;
                for glyph in &mut glyphs {
                    glyph.cluster = glyph
                        .cluster
                        .checked_add(source_offset)
                        .ok_or(TextError::Capacity)?;
                }
                let word_gaps = word_gap_clusters(text)
                    .into_iter()
                    .map(|gap| gap.saturating_add(source_start))
                    .collect();
                return Ok(vec![FontRun {
                    font_index: index,
                    glyphs,
                    baseline,
                    word_gaps,
                    size: options.size,
                    line,
                }]);
            }
        }
        // Missing glyphs or mixed faces: one display string with replacement
        // scalars, then per-glyph fallback groups mapped back to source bytes.
        let last = input_fallback()?;
        let replacement = if last.has_glyph('\u{fffd}') {
            '\u{fffd}'
        } else {
            '?'
        };
        let mut display = String::new();
        let mut display_to_source = Vec::new();
        for (offset, character) in text.char_indices() {
            let shown = if fonts.iter().any(|font| font.has_glyph(character)) {
                character
            } else {
                replacement
            };
            display.push(shown);
            display_to_source.resize(display.len(), source_start + offset);
        }
        if display.len() > options.max_text_bytes {
            return Err(TextError::Capacity);
        }
        let mut runs = Vec::new();
        let mapped_gaps = word_gap_clusters(&display)
            .into_iter()
            .filter_map(|gap| display_to_source.get(gap).copied())
            .collect::<Vec<_>>();
        for (font_index, mut glyphs) in shape_fallback_groups(&display, fonts, options, 64)? {
            for glyph in &mut glyphs {
                let cluster = glyph.cluster as usize;
                let source = display_to_source
                    .get(cluster)
                    .copied()
                    .ok_or(TextError::InvalidBitmap)?;
                glyph.cluster = u32::try_from(source).map_err(|_| TextError::Capacity)?;
            }
            runs.push(FontRun {
                font_index,
                glyphs,
                baseline,
                word_gaps: mapped_gaps.clone(),
                size: options.size,
                line,
            });
        }
        Ok(runs)
    }
}

/// Greedy wrap break inside `text[start..fit_end]`: the end of the last
/// Unicode whitespace scalar when one exists after `start`, otherwise
/// `fit_end` (a mid-word break at a char boundary).
fn editable_break_after_whitespace(text: &str, start: usize, fit_end: usize) -> usize {
    let mut last = None;
    for (offset, character) in text[start..fit_end].char_indices() {
        if character.is_whitespace() {
            last = Some(start + offset + character.len_utf8());
        }
    }
    last.filter(|boundary| *boundary > start).unwrap_or(fit_end)
}

impl TextRun {
    fn position_window(
        &mut self,
        start: usize,
        end: usize,
        line: EditableLine<'_>,
    ) -> Result<(), TextError> {
        let window = line.text.get(start..end).ok_or(TextError::InvalidSize)?;
        let rtl_caret_x = if bidi_visual_runs(window).iter().any(|(_, rtl)| *rtl) {
            line.cursor
                .checked_sub(start)
                .filter(|cursor| *cursor <= window.len())
                .and_then(|cursor| self.caret_x(window, cursor))
        } else {
            None
        };
        let start = u32::try_from(start).map_err(|_| TextError::Capacity)?;
        for glyph in &mut self.glyphs {
            glyph.cluster = glyph
                .cluster
                .checked_add(start)
                .ok_or(TextError::Capacity)?;
        }
        for span in &mut self.spans {
            span.cluster = span.cluster.checked_add(start).ok_or(TextError::Capacity)?;
        }
        let cursor_x = rtl_caret_x.unwrap_or_else(|| {
            self.glyphs
                .iter()
                .find(|g| g.cluster as usize >= line.cursor)
                .map_or(self.advance[0], |g| g.origin[0])
        });
        let shift = (cursor_x - line.width + 2.).max(0.);
        if shift > 0. {
            for glyph in &mut self.glyphs {
                glyph.origin[0] -= shift;
            }
            for span in &mut self.spans {
                span.start -= shift;
                span.end -= shift;
            }
            self.advance[0] = (self.advance[0] - shift).max(0.);
        }
        Ok(())
    }
}

#[cfg(test)]
mod multiline_tests {
    use super::*;
    use crate::RunDirection;

    fn test_fonts() -> (TextFont, TextFont, RunOptions) {
        let limits = FontLimits {
            max_font_bytes: 4 * 1024 * 1024,
            max_glyph_pixels: 256 * 256,
            max_size: 128.,
        };
        (
            TextFont::parse(
                include_bytes!("../../../../examples/reference-3d-action/fonts/axis.ttf"),
                limits,
            )
            .unwrap(),
            TextFont::parse(epaint_default_fonts::HACK_REGULAR, limits).unwrap(),
            RunOptions {
                size: 22.,
                direction: RunDirection::Guess,
                max_text_bytes: 4096,
                max_glyphs: 1024,
                atlas_size: [512, 256],
                max_atlas_pixels: 512 * 256,
            },
        )
    }

    fn multiline(
        font: &TextFont,
        text: &str,
        cursor: usize,
        width: f32,
        options: RunOptions,
    ) -> TextRun {
        font.prepare_editable_multiline(
            EditableParagraph {
                text,
                cursor,
                width,
            },
            [0., 22.],
            options,
            &[],
        )
        .unwrap()
    }

    /// Rebuilds the source text from the visual rows; wrapped rows have no
    /// separator and hard-newline rows add the consumed `\n`.
    fn rebuild(text: &str, layout: &EditableTextLayout) -> String {
        let mut out = String::new();
        for line in &layout.lines {
            out.push_str(&text[line.start..line.end]);
            if line.newline {
                assert_eq!(text.as_bytes()[line.end], b'\n');
                out.push('\n');
            }
        }
        out
    }

    #[test]
    fn hard_newlines_make_rows_and_keep_empty_lines() {
        let (axis, _, options) = test_fonts();
        let text = "a\n\nbc";
        let run = multiline(&axis, text, text.len(), 400.0, options);
        let layout = run.editable_layout().expect("multiline layout");
        assert_eq!(layout.lines.len(), 3);
        assert_eq!(
            layout
                .lines
                .iter()
                .map(|line| (line.start, line.end, line.newline))
                .collect::<Vec<_>>(),
            vec![(0, 1, true), (2, 2, true), (3, 5, false)]
        );
        let height = TextSpacing::NONE.line_height(22.0);
        assert_eq!(layout.lines[0].top, 0.0);
        assert_eq!(layout.lines[1].top, height);
        assert_eq!(layout.lines[2].top, 2.0 * height);
        assert!(layout.lines.iter().all(|line| line.height == height));
        // Empty row keeps one start/end boundary at its local origin.
        assert_eq!(layout.lines[1].boundaries, vec![(2, 0.0)]);
        // The hard-newline row's end boundary is the row advance.
        let first_advance = layout.lines[0].advance;
        assert_eq!(layout.lines[0].boundaries.last(), Some(&(1, first_advance)));
        // Source clusters remain absolute and glyphs on later rows sit lower.
        assert_eq!(
            run.glyphs().iter().map(|g| g.cluster).collect::<Vec<_>>(),
            vec![0, 3, 4]
        );
        let first_y = run.glyphs().iter().find(|g| g.cluster == 0).unwrap().origin[1];
        let third_y = run.glyphs().iter().find(|g| g.cluster == 3).unwrap().origin[1];
        assert!(
            third_y > first_y + height - 1.0,
            "rows overlap: {first_y} {third_y}"
        );
        assert_eq!(rebuild(text, layout), text);
        assert_eq!(
            run.advance()[0],
            layout
                .lines
                .iter()
                .map(|line| line.advance)
                .fold(0.0_f32, f32::max)
        );
    }

    #[test]
    fn wraps_at_clip_width_without_losing_or_reordering_source_bytes() {
        let (axis, _, options) = test_fonts();
        let text = "one two three four five six seven";
        let width = 70.0;
        let run = multiline(&axis, text, 0, width, options);
        let layout = run.editable_layout().expect("multiline layout");
        let space = axis
            .measure_editable_segment(" ", options, &[], TextSpacing::NONE)
            .unwrap();
        assert!(layout.lines.len() > 1, "sample must wrap");
        assert_eq!(rebuild(text, layout), text);
        for (index, line) in layout.lines.iter().enumerate() {
            assert!(line.start < line.end, "no empty row here");
            assert!(!line.newline);
            assert!(
                line.advance <= width + space + 0.01,
                "row {index} advance {} exceeds {width}",
                line.advance
            );
            assert_eq!(line.boundaries.first().unwrap().0, line.start);
            assert_eq!(line.boundaries.last().unwrap().0, line.end);
            let mut last_byte = 0;
            for &(byte, x) in &line.boundaries {
                assert!(byte >= last_byte && text.is_char_boundary(byte));
                assert!(x.is_finite() && x >= 0.0);
                last_byte = byte;
            }
            if index + 1 < layout.lines.len() {
                assert_eq!(layout.lines[index + 1].start, line.end);
                assert_eq!(layout.lines[index + 1].top, line.top + line.height);
                // Greedy word wrapping prefers a whitespace break.
                assert!(
                    text[line.start..line.end]
                        .chars()
                        .last()
                        .is_some_and(char::is_whitespace),
                    "expected word-boundary wrap, got {:?}",
                    &text[line.start..line.end]
                );
            }
        }
    }

    #[test]
    fn a_word_wider_than_the_clip_breaks_at_char_boundaries() {
        let (axis, _, options) = test_fonts();
        let text = "M".repeat(40);
        let run = multiline(&axis, text.as_str(), text.len(), 60.0, options);
        let layout = run.editable_layout().expect("multiline layout");
        assert!(layout.lines.len() > 1);
        assert_eq!(rebuild(text.as_str(), layout), text);
        assert!(layout.lines.iter().all(|line| line.start < line.end));
        // Every break falls between two identical ASCII scalars, never inside
        // a multi-byte scalar and never dropping text.
        for pair in layout.lines.windows(2) {
            assert_eq!(pair[0].end, pair[1].start);
        }
    }

    #[test]
    fn boundaries_use_row_local_glyph_origins_and_row_advances() {
        let (axis, _, options) = test_fonts();
        let text = "Pilot\nMedic";
        let run = multiline(&axis, text, text.len(), 400.0, options);
        let layout = run.editable_layout().expect("multiline layout");
        assert_eq!(layout.lines.len(), 2);
        let glyph_x = |cluster: u32| {
            run.glyphs()
                .iter()
                .find(|glyph| glyph.cluster == cluster)
                .unwrap()
                .origin[0]
        };
        let first = &layout.lines[0];
        assert_eq!(first.boundaries[0], (0, glyph_x(0)));
        assert_eq!(first.boundaries[1], (1, glyph_x(1)));
        assert_eq!(first.boundaries[2], (2, glyph_x(2)));
        assert_eq!(first.boundaries.last().unwrap(), &(5, first.advance));
        let second = &layout.lines[1];
        assert_eq!(second.boundaries[0], (6, glyph_x(6)));
        assert_eq!(second.boundaries[1], (7, glyph_x(7)));
        assert_eq!(second.boundaries.last().unwrap(), &(11, second.advance));
        // The second row starts on a new baseline but in the same block x=0.
        assert_eq!(glyph_x(6), glyph_x(0));
        assert!(run.glyphs().iter().find(|g| g.cluster == 6).unwrap().origin[1] > 0.0);
    }

    #[test]
    fn trailing_newline_keeps_a_final_empty_row_for_the_caret() {
        let (axis, _, options) = test_fonts();
        let text = "Pilot\n";
        let run = multiline(&axis, text, text.len(), 400.0, options);
        let layout = run.editable_layout().expect("multiline layout");
        assert_eq!(layout.lines.len(), 2);
        assert_eq!(
            (
                layout.lines[1].start,
                layout.lines[1].end,
                layout.lines[1].newline
            ),
            (6, 6, false)
        );
        assert_eq!(layout.lines[1].boundaries, vec![(6, 0.0)]);
        let empty = multiline(&axis, "", 0, 400.0, options);
        let empty_layout = empty.editable_layout().expect("empty multiline layout");
        assert_eq!(empty_layout.lines.len(), 1);
        assert_eq!(empty_layout.lines[0].boundaries, vec![(0, 0.0)]);
        assert!(empty.glyphs().is_empty());
    }

    #[test]
    fn line_spacing_scales_row_tops_and_geometry_uses_effective_advances() {
        let (axis, _, options) = test_fonts();
        let text = "ab\ncd";
        let spaced = axis
            .prepare_editable_multiline_with_spacing(
                EditableParagraph {
                    text,
                    cursor: text.len(),
                    width: 400.0,
                },
                [0., 22.],
                options,
                &[],
                TextSpacing {
                    character_spacing: 3.0,
                    word_spacing: 0.0,
                    line_spacing: 2.0,
                },
            )
            .unwrap();
        let layout = spaced.editable_layout().unwrap();
        let height = TextSpacing {
            character_spacing: 3.0,
            word_spacing: 0.0,
            line_spacing: 2.0,
        }
        .line_height(22.0);
        assert_eq!(layout.lines[1].top, height);
        // Character spacing is part of the row advance and boundary positions.
        let plain = multiline(&axis, text, text.len(), 400.0, options);
        let plain_layout = plain.editable_layout().unwrap();
        assert!(layout.lines[0].advance > plain_layout.lines[0].advance + 3.0);
        assert_eq!(layout.lines[0].boundaries[0].0, 0);
    }

    #[test]
    fn missing_glyphs_fall_back_per_row_and_keep_source_clusters() {
        let (axis, hack, options) = test_fonts();
        assert!(!axis.has_glyph('Ж') && hack.has_glyph('Ж'));
        let text = "AЖB\nCЖD";
        let run = axis
            .prepare_editable_multiline(
                EditableParagraph {
                    text,
                    cursor: text.len(),
                    width: 400.0,
                },
                [0., 22.],
                options,
                &[&hack],
            )
            .unwrap();
        let layout = run.editable_layout().unwrap();
        assert_eq!(layout.lines.len(), 2);
        assert_eq!(
            run.glyphs().iter().map(|g| g.cluster).collect::<Vec<_>>(),
            vec![0, 1, 3, 5, 6, 8]
        );
        assert_eq!(rebuild(text, layout), text);
        // Fallback glyphs and primary glyphs share the same row baseline.
        let a = run.glyphs().iter().find(|g| g.cluster == 0).unwrap();
        let zh = run.glyphs().iter().find(|g| g.cluster == 1).unwrap();
        assert_eq!(a.line, 0);
        assert_eq!(zh.line, 0);
    }

    #[test]
    fn invalid_inputs_and_glyph_budget_are_rejected() {
        let (axis, _, options) = test_fonts();
        let prepare = |text: &str, cursor, width, options| {
            axis.prepare_editable_multiline(
                EditableParagraph {
                    text,
                    cursor,
                    width,
                },
                [0., 22.],
                options,
                &[],
            )
        };
        assert!(matches!(
            prepare("a\rb", 0, 100.0, options),
            Err(TextError::InvalidSize)
        ));
        assert!(matches!(
            prepare("a\tb", 0, 100.0, options),
            Err(TextError::InvalidSize)
        ));
        assert!(matches!(
            prepare("aé", 2, 100.0, options),
            Err(TextError::InvalidSize)
        ));
        assert!(matches!(
            prepare("a", 0, 0.0, options),
            Err(TextError::InvalidSize)
        ));
        assert!(matches!(
            prepare("a", 0, f32::NAN, options),
            Err(TextError::InvalidSize)
        ));
        let mut tiny = options;
        tiny.max_glyphs = 3;
        assert!(matches!(
            prepare("Pilot\nMedic", 0, 400.0, tiny),
            Err(TextError::Capacity)
        ));
        // The legacy single-line entry point still rejects hard newlines.
        assert!(
            axis.prepare_editable(
                EditableLine {
                    text: "a\nb",
                    cursor: 3,
                    width: 200.0,
                },
                [0., 22.],
                options,
                &[],
            )
            .is_err()
        );
    }

    #[test]
    fn editable_layout_survives_run_checkpoint_roundtrip() {
        let (axis, _, mut options) = test_fonts();
        options.atlas_size = [512, 256];
        let text = "one two three four\nfive";
        let run = multiline(&axis, text, text.len(), 70.0, options);
        let layout = run.editable_layout().expect("multiline layout").clone();
        assert!(layout.lines.len() > 2);
        let checkpoint = run.checkpoint();
        let restored = checkpoint.prepare(512 * 256, 1024).unwrap();
        assert_eq!(restored.editable_layout(), Some(&layout));
        assert_eq!(restored.glyphs().len(), run.glyphs().len());
        // Legacy runs keep an empty `editable` checkpoint sidecar.
        let legacy = axis
            .prepare_editable(
                EditableLine {
                    text: "Pilot",
                    cursor: 5,
                    width: 400.0,
                },
                [0., 22.],
                options,
                &[],
            )
            .unwrap();
        assert!(legacy.editable_layout().is_none());
        assert!(legacy.checkpoint().editable.is_none());
    }
}
