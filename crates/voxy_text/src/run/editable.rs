//! Bounded, horizontally scrolling text for editable game fields.
use super::{FontLimits, RunOptions, TextError, TextFont, TextRun, TextSpacing, bidi_visual_runs};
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
