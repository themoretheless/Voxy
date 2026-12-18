//! Unicode run preparation reuses the existing shaper/rasterizer and input owner.
mod tooltip;
use crate::GameplayError;
use crate::{
    SceneUiSnapshot, UI_TEXT_ELLIPSIS, UiText, UiTextAlign, UiTextInputLineType, UiTextOverflow,
};
use std::{collections::BTreeMap, sync::Arc};
use voxy_assets::{AssetId, ImportInputs};
use voxy_scene::NodeId;
use voxy_text::{FontLimits, RunDirection, RunOptions, TextFont, TextRun, TextSpacing};

/// Parses the same observed font bytes used for dependency publication.
/// # Errors
/// Rejects scoped reads, font input limits or invalid face-zero font data.
pub fn decode_ui_font_observed(
    inputs: &mut ImportInputs,
    source: AssetId,
    mut provider: impl FnMut(&AssetId, usize) -> Result<Vec<u8>, String>,
) -> Result<TextFont, GameplayError> {
    let observed = inputs
        .read(source, |id, limit| provider(id, limit.min(4 * 1024 * 1024)))
        .map_err(|error| format!("UI font input: {error:?}"))?;
    TextFont::parse(
        &observed.bytes,
        FontLimits {
            max_font_bytes: 4 * 1024 * 1024,
            max_glyph_pixels: 16384,
            max_size: 128.0,
        },
    )
    .map_err(|error| format!("UI font: {error}"))
    .map_err(Into::into)
}
#[derive(Debug)]
pub struct PreparedUiText {
    pub owner: NodeId,
    pub origin: [f32; 2],
    /// Horizontal alignment offset applied at preparation time.
    pub align_offset: f32,
    /// Vertical alignment offset applied at preparation time.
    pub valign_offset: f32,
    pub clip: [f32; 4],
    /// Authored descriptor text; `source.size` stays the authored `UiText.size`
    /// even when best fit picked another size.
    pub source: UiText,
    /// Effective base font size used to shape `run`: the chosen
    /// `UiTextBestFit` candidate when the element carries
    /// `game.ui-text-best-fit.v1`, otherwise the authored `source.size`. Hosts
    /// that derive metrics from the font size (for example rich-text
    /// decoration baselines) must use this value. For a mixed-size rich-text
    /// label this is the base candidate size; bytes covered by a
    /// `UiRichTextSpan::font_size` override use that absolute size instead
    /// (`UiElementSnapshot::main_text_glyph_size`).
    pub font_size: f32,
    /// Number of rendered rows in `run`: `0` for empty text, otherwise the
    /// line count after optional `game.ui-text-overflow.v1` clipping. A
    /// non-editable label never reports more than `UiTextOverflow::max_lines`.
    pub line_count: usize,
    /// True when `game.ui-text-overflow.v1` clipped the authored text: trailing
    /// rows were omitted and/or the last visible row was shortened and given
    /// the `…` suffix. Derived at prepare time, never checkpointed.
    pub truncated: bool,
    /// Text actually shaped into `run`: equal to `source.content` for every
    /// legacy or non-truncated label. A truncated label exposes the visible
    /// prefix plus optional `UI_TEXT_ELLIPSIS`, so caret/click/selection
    /// mapping over this text is constrained to the visible rows. `source`
    /// keeps the authored full content.
    pub visible_text: String,
    /// Local baseline starts at (0,size). Equal font/content/size runs share it.
    pub run: Arc<TextRun>,
}
fn aligned_text_offset(element: &crate::UiElementSnapshot, run: &TextRun) -> f32 {
    let (start, width) = element.label_span();
    let free = (width - run.advance()[0]).max(0.);
    start
        + match element.text_align {
            UiTextAlign::Start => 0.0,
            UiTextAlign::Center => free * 0.5,
            UiTextAlign::End => free,
        }
}

fn valigned_text_offset(element: &crate::UiElementSnapshot, run: &TextRun) -> f32 {
    let (top, bottom) = run.glyphs().iter().fold(
        (f32::INFINITY, f32::NEG_INFINITY),
        |(top, bottom), glyph| {
            (
                top.min(glyph.origin[1]),
                bottom.max(glyph.origin[1] + glyph.region.size[1] as f32),
            )
        },
    );
    if !top.is_finite() || !bottom.is_finite() {
        return 0.0;
    }
    let height = (bottom - top).max(0.0);
    let free = (element.rect[3] - height).max(0.0);
    match element.text_valign {
        crate::UiTextVAlign::Top => 0.0,
        crate::UiTextVAlign::Center => free * 0.5 - top,
        crate::UiTextVAlign::Bottom => free - top,
    }
}

/// Stages all visible text with bounded runs and common Unicode shaping. Missing
/// fonts or invalid glyph/atlas admission return no partial publication. Run
/// preparation is CPU importer work, not a renderer/device callback operation.
/// # Errors
/// Rejects missing fonts, glyph/atlas/aggregate budgets and shaping errors.
pub fn prepare_ui_text<'a>(
    snapshot: &SceneUiSnapshot,
    mut font: impl FnMut(&str) -> Option<&'a TextFont>,
) -> Result<Vec<PreparedUiText>, GameplayError> {
    prepare_ui_text_with_fallbacks(snapshot, &mut font, &[])
}

/// Shapes labels while following the active field's UTF-8 cursor.
/// # Errors
/// Applies the same source, glyph and atlas budgets as ordinary UI text.
pub fn prepare_ui_text_at_cursor<'a>(
    snapshot: &SceneUiSnapshot,
    font: impl FnMut(&str) -> Option<&'a TextFont>,
    cursor: Option<(NodeId, usize)>,
) -> Result<Vec<PreparedUiText>, GameplayError> {
    prepare(snapshot, font, &[], cursor)
}

/// Prepares UI text with authored fallback faces. Only editable fields can
/// substitute a missing character. Static labels still require full coverage.
/// # Errors
/// Rejects missing fonts, glyph/atlas/aggregate budgets and shaping errors.
pub fn prepare_ui_text_with_fallbacks<'a>(
    snapshot: &SceneUiSnapshot,
    font: impl FnMut(&str) -> Option<&'a TextFont>,
    fallbacks: &[&'a TextFont],
) -> Result<Vec<PreparedUiText>, GameplayError> {
    prepare(snapshot, font, fallbacks, None)
}

fn validate_text_source(snapshot: &SceneUiSnapshot) -> Result<(), GameplayError> {
    if snapshot.elements.len() > 128 {
        return Err("UI text element budget".into());
    }
    let mut text_bytes = 0_usize;
    for element in &snapshot.elements {
        let line_type = element
            .text_input
            .as_ref()
            .map_or(UiTextInputLineType::SingleLine, |input| input.line_type);
        if !element.descriptor.valid_for_text_input(line_type)
            || !crate::rich_text_valid(element)
            || element.text_spacing.is_some_and(|spacing| !spacing.valid())
            || element
                .text_best_fit
                .is_some_and(|best_fit| !best_fit.valid())
            || element
                .text_overflow
                .is_some_and(|overflow| !overflow.valid())
            || element.rect.iter().any(|value| !value.is_finite())
            || element.clip.is_some_and(|clip| {
                clip.iter().any(|value| !value.is_finite()) || clip[2] <= 0.0 || clip[3] <= 0.0
            })
        {
            return Err("invalid UI text snapshot".into());
        }
        text_bytes += element
            .descriptor
            .text
            .as_ref()
            .map_or(0, |text| text.content.len());
    }
    if text_bytes > 65536 {
        return Err("UI text source budget".into());
    }
    Ok(())
}

fn ui_run_options(size: f32, max_glyphs: usize) -> RunOptions {
    RunOptions {
        size,
        direction: RunDirection::Guess,
        max_text_bytes: 4096,
        max_glyphs,
        atlas_size: [512, 256],
        max_atlas_pixels: 512 * 256,
    }
}

fn text_spacing(spacing: Option<crate::UiTextSpacing>) -> TextSpacing {
    spacing.map_or(TextSpacing::NONE, crate::UiTextSpacing::shaping)
}

#[expect(
    clippy::too_many_lines,
    reason = "one staging pass covers cache lookup, budgets and effective spacing"
)]
fn prepare<'a>(
    snapshot: &SceneUiSnapshot,
    mut font: impl FnMut(&str) -> Option<&'a TextFont>,
    fallbacks: &[&'a TextFont],
    cursor: Option<(NodeId, usize)>,
) -> Result<Vec<PreparedUiText>, GameplayError> {
    validate_text_source(snapshot)?;
    let mut cache: BTreeMap<_, Arc<ShapedUiRun>> = BTreeMap::new();
    let mut prepared = Vec::with_capacity(snapshot.elements.len());
    let mut total_glyphs = 0_usize;
    let mut atlas_pixels = 0_usize;
    // Reserve static labels first, then split the remaining glyph budget among
    // editable fields. Return the results in their original painter order.
    let mut fields = Vec::new();
    let mut labels = Vec::new();
    for (order, element) in snapshot.elements.iter().enumerate() {
        if let (Some(text), Some(clip)) = (&element.descriptor.text, element.text_clip()) {
            // A visible placeholder is display-only: shape it as a static
            // label so an unfocused field never scrolls the hint toward its end.
            let editable = element.text_input.is_some() && !element.text_input_placeholder_active;
            let target = if editable { &mut fields } else { &mut labels };
            target.push((order, element, text, clip));
        }
    }
    let mut remaining = fields.len();
    for (order, element, text, clip) in labels.into_iter().chain(fields) {
        let primary = font(&text.font).ok_or_else(|| format!("missing UI font {}", text.font))?;
        let editable = element.text_input.is_some() && !element.text_input_placeholder_active;
        let multiline = element
            .text_input
            .as_ref()
            .is_some_and(|input| input.line_type != UiTextInputLineType::SingleLine);
        let caret = editable.then(|| {
            cursor
                .filter(|(id, _)| *id == element.owner)
                .map_or(text.content.len(), |(_, index)| index)
        });
        let max_glyphs = if caret.is_some() {
            let limit = (8192 - total_glyphs) / remaining;
            remaining -= 1;
            limit.min(1024)
        } else {
            1024
        };
        let spacing = text_spacing(element.text_spacing);
        // Editable fields keep their legacy scrolling window (single line) or
        // wrapped rows (multiline); UiTextOverflow applies only to static
        // labels and display-only placeholders.
        let overflow = crate::ui_scene::label_max_lines(element).and(element.text_overflow);
        let max_width = clip[2].max(1.0);
        let cache_key = |size: f32, sizes: Option<&[f32]>| {
            (
                text.font.as_str(),
                text.content.as_str(),
                size.to_bits(),
                max_width.to_bits(),
                caret,
                multiline,
                max_glyphs,
                element.text_spacing.map(|spacing| {
                    (
                        spacing.line_spacing.to_bits(),
                        spacing.character_spacing.to_bits(),
                        spacing.word_spacing.to_bits(),
                    )
                }),
                overflow.map(|overflow| (overflow.max_lines, overflow.ellipsis)),
                // `<size>` overrides change glyph geometry without changing the
                // stripped text, so the per-byte size vector is part of the
                // cache key. Legacy labels pass `None` exactly as before.
                sizes.map(|sizes| sizes.iter().map(|size| size.to_bits()).collect::<Vec<_>>()),
            )
        };
        // Without best fit there is exactly one candidate: the authored size.
        // With best fit the list is `max_size`, descending integer steps, then
        // `min_size`; the first candidate that fits wins and a final miss at
        // `min_size` is still returned so overflowing text keeps its minimum.
        let candidates = element
            .text_best_fit
            .map_or_else(|| vec![text.size], |best_fit| best_fit.candidate_sizes());
        let mut chosen = None;
        for (index, size) in candidates.iter().copied().enumerate() {
            let sizes = mixed_size_overrides(element, size);
            let key = cache_key(size, sizes.as_deref());
            if let Some(shaped) = cache.get(&key) {
                if element.text_best_fit.is_none()
                    || index + 1 == candidates.len()
                    || crate::ui_scene::text_best_fit::fits(element, &shaped.run, size)
                {
                    chosen = Some((size, Arc::clone(shaped), key));
                    break;
                }
                continue;
            }
            let shaped = Arc::new(shape_prepared_run(
                text,
                size,
                caret,
                primary,
                max_glyphs,
                fallbacks,
                max_width,
                spacing,
                overflow,
                sizes.as_deref(),
                multiline,
            )?);
            if element.text_best_fit.is_none()
                || index + 1 == candidates.len()
                || crate::ui_scene::text_best_fit::fits(element, &shaped.run, size)
            {
                chosen = Some((size, shaped, key));
                break;
            }
        }
        let Some((font_size, shaped, key)) = chosen else {
            return Err("UI text best-fit candidates".into());
        };
        // Only the chosen run enters the shared cache and aggregate budget;
        // rejected candidates are dropped without touching either.
        if let std::collections::btree_map::Entry::Vacant(entry) = cache.entry(key) {
            atlas_pixels = atlas_pixels
                .checked_add(shaped.run.atlas().alpha().len())
                .ok_or("UI atlas budget overflow")?;
            if atlas_pixels > 16 * 1024 * 1024 {
                return Err("UI text aggregate budget".into());
            }
            entry.insert(Arc::clone(&shaped));
        }
        total_glyphs = total_glyphs
            .checked_add(shaped.run.glyphs().len())
            .ok_or("UI glyph budget overflow")?;
        if total_glyphs > 8192 {
            return Err("UI text aggregate budget".into());
        }
        let align_offset = aligned_text_offset(element, &shaped.run);
        let valign_offset = valigned_text_offset(element, &shaped.run);
        prepared.push((
            order,
            PreparedUiText {
                owner: element.owner,
                origin: [
                    element.rect[0] + align_offset,
                    element.rect[1] + valign_offset,
                ],
                align_offset,
                valign_offset,
                clip,
                source: text.clone(),
                font_size,
                line_count: shaped.line_count,
                truncated: shaped.truncated,
                visible_text: shaped.visible_text.clone(),
                run: Arc::clone(&shaped.run),
            },
        ));
    }
    prepared.sort_by_key(|(index, _)| *index);
    Ok(prepared.into_iter().map(|(_, label)| label).collect())
}

/// One candidate label/field layout plus the overflow metadata derived while
/// shaping it. Cached together with the run so cache hits keep identical line
/// counts and visible text.
struct ShapedUiRun {
    run: Arc<TextRun>,
    line_count: usize,
    truncated: bool,
    visible_text: String,
}

/// Wraps a shaped run with the line count of its visible text; the geometry
/// heuristic is the same one rich-text decorations and best fit use.
fn shaped_from_run(
    run: TextRun,
    visible_text: String,
    truncated: bool,
    size: f32,
    line_height: f32,
) -> ShapedUiRun {
    let line_count =
        crate::ui_scene::text_best_fit::rendered_line_count(&run, size, line_height, &visible_text);
    ShapedUiRun {
        run: Arc::new(run),
        line_count,
        truncated,
        visible_text,
    }
}

/// Per-byte font sizes for one rich-text candidate, or `None` when no
/// `<size>` span differs from the candidate base size (the legacy single-size
/// path then runs bit-for-bit unchanged).
///
/// Bytes outside every `<size>` span use `base` (the candidate `UiText.size`,
/// including a `UiTextBestFit` candidate); `<size>` spans are absolute and are
/// copied unchanged into every candidate. The returned vector always has
/// `descriptor.text.content.len()` entries.
fn mixed_size_overrides(element: &crate::UiElementSnapshot, base: f32) -> Option<Vec<f32>> {
    let text = element.descriptor.text.as_ref()?;
    let spans = element.rich_text.as_deref()?;
    if !spans.iter().any(|span| span.font_size.is_some()) {
        return None;
    }
    let mut sizes = vec![base; text.content.len()];
    for span in spans {
        if let Some(size) = span.font_size {
            for slot in &mut sizes[span.start..span.end] {
                *slot = size;
            }
        }
    }
    sizes
        .iter()
        .any(|size| size.to_bits() != base.to_bits())
        .then_some(sizes)
}

/// Shapes one candidate label or editable field at `size` with the same
/// spacing, fallback and width limits as the chosen run.
#[expect(
    clippy::too_many_arguments,
    reason = "candidate shaping shares the per-element font, width and budget context"
)]
fn shape_prepared_run(
    text: &UiText,
    size: f32,
    caret: Option<usize>,
    primary: &TextFont,
    max_glyphs: usize,
    fallbacks: &[&TextFont],
    max_width: f32,
    spacing: TextSpacing,
    overflow: Option<UiTextOverflow>,
    sizes: Option<&[f32]>,
    multiline: bool,
) -> Result<ShapedUiRun, GameplayError> {
    let options = ui_run_options(size, max_glyphs);
    let line_height = spacing.line_height(size);
    if let Some(sizes) = sizes {
        if caret.is_some() {
            return Err("UI field: rich text size layout is label-only".into());
        }
        return prepare_label_sized_with_overflow(
            text, size, primary, options, fallbacks, max_width, spacing, overflow, sizes,
        );
    }
    if let Some(cursor) = caret {
        if multiline {
            let run = primary
                .prepare_editable_multiline_with_spacing(
                    voxy_text::EditableParagraph {
                        text: &text.content,
                        cursor,
                        width: max_width,
                    },
                    [0., size],
                    options,
                    fallbacks,
                    spacing,
                )
                .map_err(|error| format!("UI field: {error}"))?;
            let line_count = run.editable_layout().map_or(1, |layout| layout.lines.len());
            return Ok(ShapedUiRun {
                run: Arc::new(run),
                line_count,
                truncated: false,
                visible_text: text.content.clone(),
            });
        }
        let run = primary
            .prepare_editable_with_spacing(
                voxy_text::EditableLine {
                    text: &text.content,
                    cursor,
                    width: max_width,
                },
                [0., size],
                options,
                fallbacks,
                spacing,
            )
            .map_err(|error| format!("UI field: {error}"))?;
        // Editable single-line fields keep the legacy scrolling window and
        // never apply UiTextOverflow.
        return Ok(shaped_from_run(
            run,
            text.content.clone(),
            false,
            size,
            line_height,
        ));
    }
    prepare_label_with_overflow(
        text, size, primary, options, fallbacks, max_width, spacing, overflow,
    )
}

/// Legacy label entry point (tooltip plate and callers without overflow).
fn prepare_label(
    text: &UiText,
    size: f32,
    primary: &TextFont,
    options: RunOptions,
    fallbacks: &[&TextFont],
    max_width: f32,
    spacing: TextSpacing,
) -> Result<ShapedUiRun, GameplayError> {
    prepare_label_with_overflow(
        text, size, primary, options, fallbacks, max_width, spacing, None,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "label shaping shares the per-element font, width, spacing and overflow context"
)]
fn prepare_label_with_overflow(
    text: &UiText,
    size: f32,
    primary: &TextFont,
    options: RunOptions,
    fallbacks: &[&TextFont],
    max_width: f32,
    spacing: TextSpacing,
    overflow: Option<UiTextOverflow>,
) -> Result<ShapedUiRun, GameplayError> {
    let baseline = [0.0, size];
    let line_height = spacing.line_height(size);
    let block_font = if primary.supports_text(&text.content) {
        primary
    } else {
        fallbacks
            .iter()
            .find(|fallback| fallback.supports_text(&text.content))
            .copied()
            .unwrap_or(primary)
    };
    // Legacy single-line fast path: a label without newlines whose shaped
    // advance fits the clip width is never wrapped and never overflowed.
    if !text.content.contains('\n') {
        let run = primary
            .prepare_fallback_with_spacing(&text.content, baseline, options, fallbacks, 64, spacing)
            .map_err(|error| format!("UI text: {error}"))?;
        if run.advance()[0] <= max_width {
            return Ok(shaped_from_run(
                run,
                text.content.clone(),
                false,
                size,
                line_height,
            ));
        }
    }
    let Some(overflow) = overflow else {
        let run = block_font
            .prepare_paragraph_with_spacing(
                &text.content,
                baseline,
                options,
                max_width,
                16,
                spacing,
            )
            .map_err(|error| format!("UI text: {error}"))?;
        return Ok(shaped_from_run(
            run,
            text.content.clone(),
            false,
            size,
            line_height,
        ));
    };
    let cap = overflow.max_lines as usize;
    // Does the whole label already fit the capped layout? A `Capacity` error
    // here means the wrapped text needs more rows than `max_lines` (or an
    // unbreakable word whose advance exceeds the clip width when ellipsis is
    // enabled).
    match block_font.prepare_paragraph_with_spacing(
        &text.content,
        baseline,
        options,
        max_width,
        cap,
        spacing,
    ) {
        Ok(run) if run.advance()[0] <= max_width || !overflow.ellipsis => {
            return Ok(shaped_from_run(
                run,
                text.content.clone(),
                false,
                size,
                line_height,
            ));
        }
        Ok(_) => {}
        Err(voxy_text::TextError::Capacity) => {}
        Err(error) => return Err(format!("UI text: {error}").into()),
    }
    if overflow.ellipsis {
        let mut fonts: Vec<&TextFont> = vec![block_font, primary];
        fonts.extend(fallbacks.iter().copied());
        if let Some(ellipsis_font) = fonts
            .into_iter()
            .find(|font| font.supports_text(&text.content) && font.has_glyph(UI_TEXT_ELLIPSIS))
        {
            return clip_label_with_ellipsis(
                text,
                size,
                ellipsis_font,
                options,
                max_width,
                spacing,
                cap,
                line_height,
            );
        }
        // No available face covers U+2026: fall back to plain line clipping.
    }
    clip_label_lines(
        text,
        size,
        block_font,
        options,
        max_width,
        spacing,
        cap,
        line_height,
    )
}

/// Mixed-size (`<size=...>`) label shaping: the legacy overflow rules with
/// per-byte font sizes. `sizes.len() == text.content.len()`, absolute span
/// sizes stay fixed while untagged bytes follow the candidate `size`.
///
/// Definition of the layout choices:
/// - a same-size range is shaped as one face run; per-glyph fallback applies
///   on the un-wrapped single-line path exactly like the legacy fast path;
/// - wrapped paragraphs use the block face's bidi layout (so RTL mixed-size
///   text is never shaped as LTR); a mixed-size single line that contains RTL
///   also goes through this paragraph path instead of the LTR fast path;
/// - baselines/line heights come from `voxy_text`'s mixed-size metrics: block
///   top = label top, line height = max(1.0, line_max_size * 1.2) * line_spacing,
///   baseline = line top + line_max_size;
/// - overflow/ellipsis clipping and best fit measure the same sized runs; the
///   appended `…` uses the candidate base `size`.
#[expect(
    clippy::too_many_arguments,
    reason = "sized label shaping shares the per-element font, width, spacing and overflow context"
)]
#[expect(
    clippy::too_many_lines,
    reason = "mirrors prepare_label_with_overflow's single-line, wrapped and overflow branches"
)]
fn prepare_label_sized_with_overflow(
    text: &UiText,
    size: f32,
    primary: &TextFont,
    options: RunOptions,
    fallbacks: &[&TextFont],
    max_width: f32,
    spacing: TextSpacing,
    overflow: Option<UiTextOverflow>,
    sizes: &[f32],
) -> Result<ShapedUiRun, GameplayError> {
    let baseline = [0.0, size];
    let line_height = spacing.line_height(size);
    let block_font = if primary.supports_text(&text.content) {
        primary
    } else {
        fallbacks
            .iter()
            .find(|fallback| fallback.supports_text(&text.content))
            .copied()
            .unwrap_or(primary)
    };
    // Mixed-size single-line fast path: only when the text has no newline and
    // no RTL (a same-size LTR fallback run would reorder bidi text). It
    // preserves literal whitespace like the legacy fast path.
    if !text.content.contains('\n') && !TextFont::contains_rtl(&text.content) {
        let run = primary
            .prepare_sized_fallback_with_spacing(
                &text.content,
                baseline,
                options,
                sizes,
                fallbacks,
                64,
                spacing,
            )
            .map_err(|error| format!("UI text: {error}"))?;
        if run.advance()[0] <= max_width {
            return Ok(shaped_from_run(
                run,
                text.content.clone(),
                false,
                size,
                line_height,
            ));
        }
    }
    let Some(overflow) = overflow else {
        let run = block_font
            .prepare_sized_paragraph_with_spacing(
                &text.content,
                baseline,
                options,
                sizes,
                max_width,
                16,
                spacing,
            )
            .map_err(|error| format!("UI text: {error}"))?;
        return Ok(shaped_from_run(
            run,
            text.content.clone(),
            false,
            size,
            line_height,
        ));
    };
    let cap = overflow.max_lines as usize;
    match block_font.prepare_sized_paragraph_with_spacing(
        &text.content,
        baseline,
        options,
        sizes,
        max_width,
        cap,
        spacing,
    ) {
        Ok(run) if run.advance()[0] <= max_width || !overflow.ellipsis => {
            return Ok(shaped_from_run(
                run,
                text.content.clone(),
                false,
                size,
                line_height,
            ));
        }
        Ok(_) => {}
        Err(voxy_text::TextError::Capacity) => {}
        Err(error) => return Err(format!("UI text: {error}").into()),
    }
    if overflow.ellipsis {
        let mut fonts: Vec<&TextFont> = vec![block_font, primary];
        fonts.extend(fallbacks.iter().copied());
        if let Some(ellipsis_font) = fonts
            .into_iter()
            .find(|font| font.supports_text(&text.content) && font.has_glyph(UI_TEXT_ELLIPSIS))
        {
            return clip_label_with_ellipsis_sized(
                text,
                size,
                ellipsis_font,
                options,
                max_width,
                spacing,
                cap,
                line_height,
                sizes,
            );
        }
        // No available face covers U+2026: fall back to plain line clipping.
    }
    clip_label_lines_sized(
        text,
        size,
        block_font,
        options,
        max_width,
        spacing,
        cap,
        line_height,
        sizes,
    )
}

/// All char boundaries of `text`, including `0` and `text.len()`.
fn char_boundaries(text: &str) -> Vec<usize> {
    text.char_indices()
        .map(|(index, _)| index)
        .chain(std::iter::once(text.len()))
        .collect()
}

/// Clips to the longest UTF-8 prefix whose wrapped layout fits `cap` rows
/// (without adding an ellipsis).
#[expect(
    clippy::too_many_arguments,
    reason = "line clipping reuses the label font, width, spacing and line height context"
)]
fn clip_label_lines(
    text: &UiText,
    size: f32,
    block_font: &TextFont,
    options: RunOptions,
    max_width: f32,
    spacing: TextSpacing,
    cap: usize,
    line_height: f32,
) -> Result<ShapedUiRun, GameplayError> {
    let baseline = [0.0, size];
    let boundaries = char_boundaries(&text.content);
    let mut low = 0_usize;
    let mut high = boundaries.len();
    let mut best: Option<(usize, TextRun)> = None;
    while low < high {
        let middle = usize::midpoint(low, high);
        let boundary = boundaries[middle];
        let prefix = text.content[..boundary].trim_end();
        match block_font
            .prepare_paragraph_with_spacing(prefix, baseline, options, max_width, cap, spacing)
        {
            Ok(run) => {
                best = Some((boundary, run));
                low = middle + 1;
            }
            Err(voxy_text::TextError::Capacity) => high = middle,
            Err(error) => return Err(format!("UI text: {error}").into()),
        }
    }
    let (boundary, run) = best.ok_or("UI text overflow prefix")?;
    let visible_text = text.content[..boundary].trim_end().to_string();
    Ok(shaped_from_run(run, visible_text, true, size, line_height))
}

/// Clips to the longest UTF-8 prefix such that `prefix + '…'` wraps within
/// `cap` rows and its widest line fits `max_width` (binary search over char
/// boundaries). At least the ellipsis alone is emitted.
#[expect(
    clippy::too_many_arguments,
    reason = "ellipsis clipping reuses the label font, width, spacing and line height context"
)]
fn clip_label_with_ellipsis(
    text: &UiText,
    size: f32,
    ellipsis_font: &TextFont,
    options: RunOptions,
    max_width: f32,
    spacing: TextSpacing,
    cap: usize,
    line_height: f32,
) -> Result<ShapedUiRun, GameplayError> {
    let baseline = [0.0, size];
    let boundaries = char_boundaries(&text.content);
    let mut low = 0_usize;
    let mut high = boundaries.len();
    let mut best: Option<(usize, TextRun)> = None;
    while low < high {
        let middle = usize::midpoint(low, high);
        let boundary = boundaries[middle];
        let prefix = text.content[..boundary].trim_end();
        let mut candidate = String::with_capacity(prefix.len() + UI_TEXT_ELLIPSIS.len_utf8());
        candidate.push_str(prefix);
        candidate.push(UI_TEXT_ELLIPSIS);
        match ellipsis_font
            .prepare_paragraph_with_spacing(&candidate, baseline, options, max_width, cap, spacing)
        {
            Ok(run) if run.advance()[0] <= max_width => {
                best = Some((boundary, run));
                low = middle + 1;
            }
            Ok(_) | Err(voxy_text::TextError::Capacity) => high = middle,
            Err(error) => return Err(format!("UI text: {error}").into()),
        }
    }
    let Some((boundary, run)) = best else {
        // Even `…` alone is wider than the clip: emit it as a best effort.
        let mut ellipsis = String::new();
        ellipsis.push(UI_TEXT_ELLIPSIS);
        let run = ellipsis_font
            .prepare_paragraph_with_spacing(&ellipsis, baseline, options, max_width, cap, spacing)
            .map_err(|error| format!("UI text: {error}"))?;
        return Ok(shaped_from_run(run, ellipsis, true, size, line_height));
    };
    let mut visible_text = text.content[..boundary].trim_end().to_string();
    visible_text.push(UI_TEXT_ELLIPSIS);
    Ok(shaped_from_run(run, visible_text, true, size, line_height))
}

/// Mixed-size line clipping: the longest UTF-8 prefix whose sized wrapped
/// layout fits `cap` rows. Prefix sizes are the leading slice of `sizes`;
/// trailing whitespace trimmed from the prefix is dropped from that slice too.
#[expect(
    clippy::too_many_arguments,
    reason = "sized clipping reuses the label font, width, spacing and line height context"
)]
fn clip_label_lines_sized(
    text: &UiText,
    size: f32,
    block_font: &TextFont,
    options: RunOptions,
    max_width: f32,
    spacing: TextSpacing,
    cap: usize,
    line_height: f32,
    sizes: &[f32],
) -> Result<ShapedUiRun, GameplayError> {
    let baseline = [0.0, size];
    let boundaries = char_boundaries(&text.content);
    let mut low = 0_usize;
    let mut high = boundaries.len();
    let mut best: Option<(usize, TextRun)> = None;
    while low < high {
        let middle = usize::midpoint(low, high);
        let boundary = boundaries[middle];
        let prefix = text.content[..boundary].trim_end();
        match block_font.prepare_sized_paragraph_with_spacing(
            prefix,
            baseline,
            options,
            &sizes[..prefix.len()],
            max_width,
            cap,
            spacing,
        ) {
            Ok(run) => {
                best = Some((boundary, run));
                low = middle + 1;
            }
            Err(voxy_text::TextError::Capacity) => high = middle,
            Err(error) => return Err(format!("UI text: {error}").into()),
        }
    }
    let (boundary, run) = best.ok_or("UI text overflow prefix")?;
    let visible_text = text.content[..boundary].trim_end().to_string();
    Ok(shaped_from_run(run, visible_text, true, size, line_height))
}

/// Mixed-size ellipsis clipping: the longest UTF-8 prefix such that
/// `prefix + '…'` (the `…` at the candidate base size) wraps within `cap` rows
/// and its widest line fits `max_width`.
#[expect(
    clippy::too_many_arguments,
    reason = "sized ellipsis clipping reuses the label font, width, spacing and line height context"
)]
fn clip_label_with_ellipsis_sized(
    text: &UiText,
    size: f32,
    ellipsis_font: &TextFont,
    options: RunOptions,
    max_width: f32,
    spacing: TextSpacing,
    cap: usize,
    line_height: f32,
    sizes: &[f32],
) -> Result<ShapedUiRun, GameplayError> {
    let baseline = [0.0, size];
    let boundaries = char_boundaries(&text.content);
    let mut low = 0_usize;
    let mut high = boundaries.len();
    let mut best: Option<(usize, TextRun)> = None;
    while low < high {
        let middle = usize::midpoint(low, high);
        let boundary = boundaries[middle];
        let prefix = text.content[..boundary].trim_end();
        let mut candidate = String::with_capacity(prefix.len() + UI_TEXT_ELLIPSIS.len_utf8());
        candidate.push_str(prefix);
        candidate.push(UI_TEXT_ELLIPSIS);
        // The appended `…` takes the same size the glyph-to-span lookup will
        // report for its cluster (`main_text_glyph_size`): a `<size>` span
        // covering the ellipsis byte wins, otherwise the candidate base size.
        // Decorations therefore stay consistent with the rasterized glyph.
        let ellipsis_size = sizes.get(prefix.len()).copied().unwrap_or(size);
        let mut candidate_sizes = Vec::with_capacity(candidate.len());
        candidate_sizes.extend_from_slice(&sizes[..prefix.len()]);
        candidate_sizes.extend(std::iter::repeat_n(
            ellipsis_size,
            UI_TEXT_ELLIPSIS.len_utf8(),
        ));
        match ellipsis_font.prepare_sized_paragraph_with_spacing(
            &candidate,
            baseline,
            options,
            &candidate_sizes,
            max_width,
            cap,
            spacing,
        ) {
            Ok(run) if run.advance()[0] <= max_width => {
                best = Some((boundary, run));
                low = middle + 1;
            }
            Ok(_) | Err(voxy_text::TextError::Capacity) => high = middle,
            Err(error) => return Err(format!("UI text: {error}").into()),
        }
    }
    let Some((boundary, run)) = best else {
        // Even `…` alone is wider than the clip: emit it as a best effort.
        let mut ellipsis = String::new();
        ellipsis.push(UI_TEXT_ELLIPSIS);
        let ellipsis_size = sizes.first().copied().unwrap_or(size);
        let ellipsis_sizes = vec![ellipsis_size; UI_TEXT_ELLIPSIS.len_utf8()];
        let run = ellipsis_font
            .prepare_sized_paragraph_with_spacing(
                &ellipsis,
                baseline,
                options,
                &ellipsis_sizes,
                max_width,
                cap,
                spacing,
            )
            .map_err(|error| format!("UI text: {error}"))?;
        return Ok(shaped_from_run(run, ellipsis, true, size, line_height));
    };
    let mut visible_text = text.content[..boundary].trim_end().to_string();
    visible_text.push(UI_TEXT_ELLIPSIS);
    Ok(shaped_from_run(run, visible_text, true, size, line_height))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{UiElement, UiText, UiTextBestFit, UiTextSpacing, extract_scene_ui};
    use voxy_scene::{SceneGraph, Transform};

    #[test]
    fn fallback_mixes_primary_latin_and_cjk_face() {
        let primary_bytes = [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "C:/Windows/Fonts/arial.ttf",
        ]
        .iter()
        .find_map(|path| std::fs::read(path).ok())
        .expect("primary font fixture");
        let Some(fallback_bytes) = [
            "/System/Library/Fonts/Hiragino Sans GB.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        ]
        .iter()
        .find_map(|path| std::fs::read(path).ok()) else {
            return;
        };
        let limits = FontLimits {
            max_font_bytes: 32 * 1024 * 1024,
            max_glyph_pixels: 16384,
            max_size: 128.0,
        };
        let primary = TextFont::parse(&primary_bytes, limits).unwrap();
        let fallback = TextFont::parse(&fallback_bytes, limits).unwrap();
        assert!(!primary.supports_text("Hello 世界"));
        assert!(!primary.supports_text("世界"));

        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [0.2, 0.3, 0.4, 1.0],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: Some(UiText {
                        font: "interface".into(),
                        content: "Hello 世界".into(),
                        size: 20.0,
                        color: [1.0; 4],
                    }),
                },
            )
            .unwrap();
        let snapshot = crate::extract_scene_ui(&scene, [100.0, 50.0], 1).unwrap();
        assert!(prepare_ui_text(&snapshot, |_| Some(&primary)).is_err());
        let prepared =
            prepare_ui_text_with_fallbacks(&snapshot, |_| Some(&primary), &[&fallback]).unwrap();
        assert!(prepared[0].run.glyphs().len() >= 6);
    }

    #[test]
    fn mixed_script_paragraph_wraps_with_per_glyph_fallback() {
        let primary_bytes = [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "C:/Windows/Fonts/arial.ttf",
        ]
        .iter()
        .find_map(|path| std::fs::read(path).ok())
        .expect("primary font fixture");
        let Some(fallback_bytes) = [
            "/System/Library/Fonts/Hiragino Sans GB.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        ]
        .iter()
        .find_map(|path| std::fs::read(path).ok()) else {
            return;
        };
        let limits = FontLimits {
            max_font_bytes: 32 * 1024 * 1024,
            max_glyph_pixels: 16384,
            max_size: 128.0,
        };
        let primary = TextFont::parse(&primary_bytes, limits).unwrap();
        let fallback = TextFont::parse(&fallback_bytes, limits).unwrap();
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [0.2, 0.3, 0.4, 1.0],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: Some(UiText {
                        font: "interface".into(),
                        content: "Hello 世界 hello world".into(),
                        size: 20.0,
                        color: [1.0; 4],
                    }),
                },
            )
            .unwrap();
        let snapshot = crate::extract_scene_ui(&scene, [40.0, 100.0], 1).unwrap();
        let prepared =
            prepare_ui_text_with_fallbacks(&snapshot, |_| Some(&primary), &[&fallback]).unwrap();
        assert!(prepared[0].run.glyphs().len() > 10);
        let first_y = prepared[0].run.glyphs()[0].origin[1];
        assert!(
            prepared[0]
                .run
                .glyphs()
                .iter()
                .any(|glyph| glyph.origin[1] != first_y)
        );
    }

    #[test]
    fn long_ui_text_wraps_inside_the_visible_clip() {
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
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [0.5, 1.0],
                    color: [0.2, 0.3, 0.4, 1.0],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: Some(UiText {
                        font: "interface".into(),
                        content: "one two three four five six".into(),
                        size: 20.0,
                        color: [1.0; 4],
                    }),
                },
            )
            .unwrap();
        let snapshot = crate::extract_scene_ui(&scene, [100.0, 50.0], 1).unwrap();
        let prepared = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let first_y = prepared[0].run.glyphs()[0].origin[1];
        assert!(
            prepared[0]
                .run
                .glyphs()
                .iter()
                .any(|glyph| (glyph.origin[1] - first_y).abs() > 1.0)
        );
    }

    #[test]
    fn mixed_direction_ui_text_is_prepared_as_one_visual_run() {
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
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [0.2, 0.3, 0.4, 1.0],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: Some(UiText {
                        font: "interface".into(),
                        content: "abc אבג".into(),
                        size: 20.0,
                        color: [1.0; 4],
                    }),
                },
            )
            .unwrap();
        let snapshot = crate::extract_scene_ui(&scene, [200.0, 50.0], 1).unwrap();
        let prepared = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        assert_eq!(prepared.len(), 1);
        assert!(!prepared[0].run.glyphs().is_empty());
        assert!(prepared[0].run.advance()[0] > 0.0);
    }
    #[test]
    fn prepared_text_honors_horizontal_alignment() {
        let primary_bytes = [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "C:/Windows/Fonts/arial.ttf",
        ]
        .iter()
        .find_map(|path| std::fs::read(path).ok())
        .expect("primary font fixture");
        let primary = TextFont::parse(
            &primary_bytes,
            FontLimits {
                max_font_bytes: 32 * 1024 * 1024,
                max_glyph_pixels: 16384,
                max_size: 128.0,
            },
        )
        .unwrap();
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [0.2, 0.3, 0.4, 1.0],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: Some(UiText {
                        font: "interface".into(),
                        content: "AB".into(),
                        size: 20.0,
                        color: [1.0; 4],
                    }),
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                crate::UiTextAlignment {
                    align: crate::UiTextAlign::End,
                    vertical: crate::UiTextVAlign::Top,
                },
            )
            .unwrap();
        let snapshot = crate::extract_scene_ui(&scene, [100.0, 50.0], 1).unwrap();
        let prepared = prepare_ui_text(&snapshot, |_| Some(&primary)).unwrap();
        assert!(prepared[0].origin[0] > 0.0);
        assert!(prepared[0].origin[0] < snapshot.elements[0].rect[2]);
    }
    #[test]
    fn prepared_text_honors_vertical_alignment() {
        let primary_bytes = [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "C:/Windows/Fonts/arial.ttf",
        ]
        .iter()
        .find_map(|path| std::fs::read(path).ok())
        .expect("primary font fixture");
        let primary = TextFont::parse(
            &primary_bytes,
            FontLimits {
                max_font_bytes: 32 * 1024 * 1024,
                max_glyph_pixels: 16384,
                max_size: 128.0,
            },
        )
        .unwrap();
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [0.2, 0.3, 0.4, 1.0],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: Some(UiText {
                        font: "interface".into(),
                        content: "AB".into(),
                        size: 20.0,
                        color: [1.0; 4],
                    }),
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                crate::UiTextAlignment {
                    align: crate::UiTextAlign::Start,
                    vertical: crate::UiTextVAlign::Bottom,
                },
            )
            .unwrap();
        let snapshot = crate::extract_scene_ui(&scene, [100.0, 100.0], 1).unwrap();
        let prepared = prepare_ui_text(&snapshot, |_| Some(&primary)).unwrap();
        assert!(
            prepared[0].origin[1] > snapshot.elements[0].rect[1],
            "origin={} rect={:?} advance={:?}",
            prepared[0].origin[1],
            snapshot.elements[0].rect,
            prepared[0].run.advance()
        );
        assert!(
            prepared[0].origin[1] <= snapshot.elements[0].rect[1] + snapshot.elements[0].rect[3]
        );
    }

    fn spacing_font() -> Option<TextFont> {
        let bytes = [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "C:/Windows/Fonts/arial.ttf",
        ]
        .iter()
        .find_map(|path| std::fs::read(path).ok())?;
        TextFont::parse(
            &bytes,
            FontLimits {
                max_font_bytes: 4 * 1024 * 1024,
                max_glyph_pixels: 16384,
                max_size: 128.0,
            },
        )
        .ok()
    }

    fn spacing_scene(
        content: &str,
        extent: [f32; 2],
        spacing: Option<UiTextSpacing>,
    ) -> (SceneGraph, voxy_scene::NodeId) {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: extent,
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: Some(UiText {
                        font: "interface".into(),
                        content: content.into(),
                        size: 20.0,
                        color: [1.0; 4],
                    }),
                },
            )
            .unwrap();
        if let Some(spacing) = spacing {
            scene.insert_component(owner, spacing).unwrap();
        }
        (scene, owner)
    }

    #[test]
    fn ui_text_spacing_scales_paragraph_lines_without_changing_glyphs() {
        let Some(font) = spacing_font() else {
            eprintln!("skipping UI text spacing test: no Unicode system font");
            return;
        };
        let spacing = UiTextSpacing {
            word_spacing: 0.0,
            line_spacing: 2.0,
            character_spacing: 0.0,
        };
        let (legacy_scene, _) = spacing_scene("one two three four", [0.275, 1.0], None);
        let (spaced_scene, _) = spacing_scene("one two three four", [0.275, 1.0], Some(spacing));
        let legacy_snapshot = extract_scene_ui(&legacy_scene, [200.0, 100.0], 4).unwrap();
        let spaced_snapshot = extract_scene_ui(&spaced_scene, [200.0, 100.0], 4).unwrap();
        assert_eq!(spaced_snapshot.elements[0].text_spacing, Some(spacing));
        let legacy = prepare_ui_text(&legacy_snapshot, |_| Some(&font)).unwrap();
        let spaced = prepare_ui_text(&spaced_snapshot, |_| Some(&font)).unwrap();
        let clusters = |label: &PreparedUiText| {
            label
                .run
                .glyphs()
                .iter()
                .map(|glyph| glyph.cluster)
                .collect::<Vec<_>>()
        };
        assert_eq!(clusters(&legacy[0]), clusters(&spaced[0]));
        assert_eq!(legacy[0].run.glyphs().len(), spaced[0].run.glyphs().len());
        let base = voxy_text::paragraph_line_height(20.0);
        let mut wrapped = false;
        for (old, new) in legacy[0].run.glyphs().iter().zip(spaced[0].run.glyphs()) {
            assert_eq!(old.origin[0].to_bits(), new.origin[0].to_bits());
            let delta = new.origin[1] - old.origin[1];
            let line = (delta / base).round();
            assert!((delta - line * base).abs() < 0.01, "delta {delta}");
            assert!(line >= 0.0);
            wrapped |= line == 1.0;
        }
        assert!(wrapped, "the label must wrap to a second line");
        assert_eq!(
            legacy[0].run.advance()[0].to_bits(),
            spaced[0].run.advance()[0].to_bits()
        );
        assert_eq!(legacy[0].origin, spaced[0].origin);
    }

    #[test]
    fn ui_text_spacing_default_matches_legacy_bit_for_bit() {
        let Some(font) = spacing_font() else {
            eprintln!("skipping UI text default-spacing test: no Unicode system font");
            return;
        };
        let (legacy_scene, _) = spacing_scene("one two three four", [0.275, 1.0], None);
        let (default_scene, _) = spacing_scene(
            "one two three four",
            [0.275, 1.0],
            Some(UiTextSpacing::default()),
        );
        let legacy_snapshot = extract_scene_ui(&legacy_scene, [200.0, 100.0], 4).unwrap();
        let default_snapshot = extract_scene_ui(&default_scene, [200.0, 100.0], 4).unwrap();
        assert_eq!(legacy_snapshot.elements[0].text_spacing, None);
        assert_eq!(
            default_snapshot.elements[0].text_spacing,
            Some(UiTextSpacing::default())
        );
        let legacy = prepare_ui_text(&legacy_snapshot, |_| Some(&font)).unwrap();
        let defaulted = prepare_ui_text(&default_snapshot, |_| Some(&font)).unwrap();
        assert_eq!(legacy[0].run.checkpoint(), defaulted[0].run.checkpoint());
        assert_eq!(
            legacy[0].origin.map(f32::to_bits),
            defaulted[0].origin.map(f32::to_bits)
        );
        assert_eq!(
            legacy[0].align_offset.to_bits(),
            defaulted[0].align_offset.to_bits()
        );
        assert_eq!(
            legacy[0].valign_offset.to_bits(),
            defaulted[0].valign_offset.to_bits()
        );
        assert_eq!(legacy[0].clip, defaulted[0].clip);
    }

    #[test]
    fn ui_text_character_spacing_drives_caret_click_and_selection_boundaries() {
        let Some(font) = spacing_font() else {
            eprintln!("skipping UI caret-spacing test: no Unicode system font");
            return;
        };
        let make = |spacing: Option<UiTextSpacing>| {
            let (mut scene, owner) = spacing_scene("Pilot", [0.9, 0.5], spacing);
            scene
                .insert_component(
                    owner,
                    crate::UiTextInput {
                        text: "Pilot".into(),
                        max_bytes: 256,
                        ..Default::default()
                    },
                )
                .unwrap();
            let snapshot = extract_scene_ui(&scene, [200.0, 100.0], 4).unwrap();
            let runs =
                prepare_ui_text_at_cursor(&snapshot, |_| Some(&font), Some((owner, 5))).unwrap();
            let label = runs.into_iter().find(|label| label.owner == owner).unwrap();
            let layout = crate::TextCaretLayout::from_prepared(&label).unwrap();
            (label, layout)
        };
        let (legacy, legacy_layout) = make(None);
        let spacing = UiTextSpacing {
            word_spacing: 0.0,
            line_spacing: 1.0,
            character_spacing: 3.0,
        };
        let (spaced, spaced_layout) = make(Some(spacing));
        let count = legacy.run.glyphs().len();
        assert!(count >= 4);
        assert_eq!(
            legacy
                .run
                .glyphs()
                .iter()
                .map(|glyph| glyph.cluster)
                .collect::<Vec<_>>(),
            spaced
                .run
                .glyphs()
                .iter()
                .map(|glyph| glyph.cluster)
                .collect::<Vec<_>>()
        );
        let advance_gap = spaced.run.advance()[0] - legacy.run.advance()[0];
        assert!(
            (advance_gap - 3.0 * count as f32).abs() < 0.01,
            "advance gap {advance_gap} over {count} glyphs"
        );
        let at = |layout: &crate::TextCaretLayout, byte: usize| -> f32 {
            layout
                .boundaries
                .iter()
                .filter(|(at, _)| *at == byte)
                .map(|(_, x)| *x)
                .fold(f32::INFINITY, f32::min)
        };
        for byte in 0..=5 {
            let old_x = at(&legacy_layout, byte);
            let new_x = at(&spaced_layout, byte);
            assert!(old_x.is_finite() && new_x.is_finite(), "byte {byte}");
            assert!(
                (new_x - old_x - 3.0 * byte as f32).abs() < 0.01,
                "byte {byte}: {old_x} -> {new_x}"
            );
        }
        let click_x = at(&legacy_layout, 2);
        assert_eq!(legacy_layout.caret_byte(click_x, "Pilot"), Some(2));
        assert_eq!(spaced_layout.caret_byte(click_x + 6.0, "Pilot"), Some(2));
        assert_ne!(legacy_layout.caret_byte(click_x + 6.0, "Pilot"), Some(2));
        let old_caret = legacy.run.caret_x("Pilot", 4).unwrap();
        let new_caret = spaced.run.caret_x("Pilot", 4).unwrap();
        assert!((new_caret - old_caret - 12.0).abs() < 0.01);
    }

    #[test]
    fn ui_text_character_spacing_is_part_of_wrap_measurement() {
        let Some(font) = spacing_font() else {
            eprintln!("skipping UI wrap-spacing test: no Unicode system font");
            return;
        };
        // Take the unspaced single-line width and leave just enough room for
        // it: the spaced run must stop fitting and fall into the wrapped path.
        let (wide_scene, _) = spacing_scene("one two three four", [1.0, 1.0], None);
        let wide_snapshot = extract_scene_ui(&wide_scene, [200.0, 100.0], 4).unwrap();
        let wide = prepare_ui_text(&wide_snapshot, |_| Some(&font)).unwrap();
        let extent = [(wide[0].run.advance()[0] + 0.5) / 200.0, 1.0];
        let (legacy_scene, _) = spacing_scene("one two three four", extent, None);
        let (spaced_scene, _) = spacing_scene(
            "one two three four",
            extent,
            Some(UiTextSpacing {
                word_spacing: 0.0,
                line_spacing: 1.0,
                character_spacing: 4.0,
            }),
        );
        let legacy_snapshot = extract_scene_ui(&legacy_scene, [200.0, 100.0], 4).unwrap();
        let spaced_snapshot = extract_scene_ui(&spaced_scene, [200.0, 100.0], 4).unwrap();
        let legacy = prepare_ui_text(&legacy_snapshot, |_| Some(&font)).unwrap();
        let spaced = prepare_ui_text(&spaced_snapshot, |_| Some(&font)).unwrap();
        assert_eq!(
            legacy[0]
                .run
                .glyphs()
                .iter()
                .map(|glyph| glyph.cluster)
                .collect::<Vec<_>>(),
            spaced[0]
                .run
                .glyphs()
                .iter()
                .map(|glyph| glyph.cluster)
                .collect::<Vec<_>>()
        );
        assert_eq!(legacy[0].run.glyphs().len(), spaced[0].run.glyphs().len());
        assert_eq!(
            legacy[0].run.advance()[0].to_bits(),
            wide[0].run.advance()[0].to_bits(),
            "the unspaced label must stay on its single-line path"
        );
        let bottom = |label: &PreparedUiText| {
            label
                .run
                .glyphs()
                .iter()
                .map(|glyph| glyph.origin[1])
                .fold(f32::NEG_INFINITY, f32::max)
        };
        assert!(
            bottom(&spaced[0]) > bottom(&legacy[0]) + 10.0,
            "character spacing must push later wrapped lines down"
        );
    }

    #[test]
    fn invalid_snapshot_text_spacing_is_rejected() {
        let Some(font) = spacing_font() else {
            eprintln!("skipping UI spacing validation test: no Unicode system font");
            return;
        };
        let (scene, _) = spacing_scene("AB", [0.5, 1.0], None);
        let mut snapshot = extract_scene_ui(&scene, [200.0, 100.0], 4).unwrap();
        for bad in [
            UiTextSpacing {
                word_spacing: 0.0,
                line_spacing: 0.25,
                character_spacing: 0.0,
            },
            UiTextSpacing {
                word_spacing: 0.0,
                line_spacing: 1.0,
                character_spacing: 60.0,
            },
            UiTextSpacing {
                word_spacing: 0.0,
                line_spacing: f32::NAN,
                character_spacing: 0.0,
            },
            UiTextSpacing {
                word_spacing: 60.0,
                ..Default::default()
            },
            UiTextSpacing {
                word_spacing: -10.01,
                ..Default::default()
            },
            UiTextSpacing {
                word_spacing: f32::NAN,
                ..Default::default()
            },
        ] {
            snapshot.elements[0].text_spacing = Some(bad);
            assert!(prepare_ui_text(&snapshot, |_| Some(&font)).is_err());
        }
        snapshot.elements[0].text_spacing = Some(UiTextSpacing {
            word_spacing: 50.0,
            line_spacing: 0.5,
            character_spacing: -10.0,
        });
        assert!(prepare_ui_text(&snapshot, |_| Some(&font)).is_ok());
    }

    fn best_fit_scene_px(
        content: &str,
        width: f32,
        height: f32,
        text_size: f32,
        best_fit: Option<UiTextBestFit>,
        spacing: Option<UiTextSpacing>,
    ) -> SceneGraph {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [width / 1000.0, height / 1000.0],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: Some(UiText {
                        font: "interface".into(),
                        content: content.into(),
                        size: text_size,
                        color: [1.0; 4],
                    }),
                },
            )
            .unwrap();
        if let Some(best_fit) = best_fit {
            scene.insert_component(owner, best_fit).unwrap();
        }
        if let Some(spacing) = spacing {
            scene.insert_component(owner, spacing).unwrap();
        }
        scene
    }

    fn prepare_best_fit_scene(
        font: &TextFont,
        content: &str,
        width: f32,
        height: f32,
        text_size: f32,
        best_fit: Option<UiTextBestFit>,
        spacing: Option<UiTextSpacing>,
    ) -> (SceneUiSnapshot, PreparedUiText) {
        let scene = best_fit_scene_px(content, width, height, text_size, best_fit, spacing);
        let snapshot = extract_scene_ui(&scene, [1000.0, 1000.0], 8).unwrap();
        let mut labels = prepare_ui_text(&snapshot, |_| Some(font)).unwrap();
        assert_eq!(labels.len(), 1);
        (snapshot, labels.pop().unwrap())
    }

    /// Test-local line count: distinct baseline rows recovered from glyph
    /// bottoms exactly like the decoration/height measurement does.
    fn rendered_lines(label: &PreparedUiText, line_height: f32) -> usize {
        let mut lines = std::collections::BTreeSet::new();
        for glyph in label.run.glyphs() {
            let bottom = glyph.origin[1] + glyph.region.size[1] as f32;
            lines.insert(((bottom - label.font_size) / line_height).round() as i32);
        }
        lines.len().max(1)
    }

    #[test]
    fn best_fit_uses_max_size_and_matches_an_authored_run_at_that_size() {
        let Some(font) = spacing_font() else {
            eprintln!("skipping UI best-fit max-size test: no Unicode system font");
            return;
        };
        let best_fit = UiTextBestFit {
            min_size: 8.0,
            max_size: 32.0,
        };
        let (snapshot, label) =
            prepare_best_fit_scene(&font, "Hello", 1000.0, 1000.0, 20.0, Some(best_fit), None);
        assert_eq!(label.font_size, 32.0);
        assert_eq!(label.font_size.to_bits(), 32.0_f32.to_bits());
        assert_eq!(label.source.size, 20.0);
        assert_eq!(
            snapshot.elements[0].descriptor.text.as_ref().unwrap().size,
            20.0
        );
        assert_eq!(snapshot.elements[0].text_best_fit, Some(best_fit));
        assert_eq!(
            snapshot.elements[0]
                .text_line_height_at(label.font_size)
                .to_bits(),
            voxy_text::paragraph_line_height(32.0).to_bits()
        );

        // The chosen run is bit-identical to a legacy label authored at 32.
        let (_, authored) =
            prepare_best_fit_scene(&font, "Hello", 1000.0, 1000.0, 32.0, None, None);
        assert_eq!(label.run.checkpoint(), authored.run.checkpoint());
        assert_eq!(
            label.origin.map(f32::to_bits),
            authored.origin.map(f32::to_bits)
        );
        assert_eq!(
            label.align_offset.to_bits(),
            authored.align_offset.to_bits()
        );
        assert_eq!(
            label.valign_offset.to_bits(),
            authored.valign_offset.to_bits()
        );
        assert_eq!(label.clip, authored.clip);

        // Legacy (no best fit) keeps the authored 20 px size exactly.
        let (_, legacy) = prepare_best_fit_scene(&font, "Hello", 1000.0, 1000.0, 20.0, None, None);
        assert_eq!(legacy.font_size.to_bits(), 20.0_f32.to_bits());
        assert_eq!(legacy.source.size.to_bits(), 20.0_f32.to_bits());
        assert_ne!(legacy.run.advance()[0], label.run.advance()[0]);
    }

    #[test]
    fn best_fit_honors_exact_width_and_height_boundaries() {
        let Some(font) = spacing_font() else {
            eprintln!("skipping UI best-fit boundary test: no Unicode system font");
            return;
        };
        let bounds = UiTextBestFit {
            min_size: 8.0,
            max_size: 20.0,
        };
        // Width: an unbreakable word at 20 px sets the exact width boundary.
        let (_, at20) = prepare_best_fit_scene(&font, "WWWWWWWW", 1000.0, 1000.0, 20.0, None, None);
        let width = at20.run.advance()[0];
        let (_, exact) =
            prepare_best_fit_scene(&font, "WWWWWWWW", width, 1000.0, 20.0, Some(bounds), None);
        assert_eq!(exact.font_size, 20.0, "advance == width must fit");
        let (_, narrow) = prepare_best_fit_scene(
            &font,
            "WWWWWWWW",
            width - 0.01,
            1000.0,
            20.0,
            Some(bounds),
            None,
        );
        assert!(narrow.font_size < 20.0);
        assert!(narrow.run.advance()[0] <= width - 0.01);
        assert!(at20.run.advance()[0] > width - 0.01);
        let expected = bounds
            .candidate_sizes()
            .into_iter()
            .find(|size| {
                let (_, probe) =
                    prepare_best_fit_scene(&font, "WWWWWWWW", 1000.0, 1000.0, *size, None, None);
                probe.run.advance()[0] <= width - 0.01
            })
            .unwrap();
        assert_eq!(narrow.font_size, expected);

        // Height: "AB" is a single non-wrapping line without descenders.
        let height = voxy_text::paragraph_line_height(20.0);
        let (_, tall_exact) =
            prepare_best_fit_scene(&font, "AB", 1000.0, height, 20.0, Some(bounds), None);
        assert_eq!(
            tall_exact.font_size, 20.0,
            "line height == rect height must fit"
        );
        let (_, short) =
            prepare_best_fit_scene(&font, "AB", 1000.0, height - 0.01, 20.0, Some(bounds), None);
        assert!(short.font_size < 20.0);
        assert!(voxy_text::paragraph_line_height(short.font_size) <= height - 0.01);
        assert!(voxy_text::paragraph_line_height(20.0) > height - 0.01);
        let expected = *bounds
            .candidate_sizes()
            .iter()
            .find(|size| voxy_text::paragraph_line_height(**size) <= height - 0.01)
            .unwrap();
        assert_eq!(short.font_size, expected);
        assert_eq!(
            short.origin[1].to_bits(),
            0.0_f32.to_bits(),
            "top-aligned label origin keeps the default top valign"
        );
    }

    #[test]
    fn best_fit_shrinks_wrapped_text_until_its_block_height_fits() {
        let Some(font) = spacing_font() else {
            eprintln!("skipping UI best-fit wrap test: no Unicode system font");
            return;
        };
        let bounds = UiTextBestFit {
            min_size: 8.0,
            max_size: 32.0,
        };
        let content = "one two three four five six seven";
        let (snapshot, label) =
            prepare_best_fit_scene(&font, content, 100.0, 100.0, 20.0, Some(bounds), None);
        let chosen = label.font_size;
        assert!(chosen < 32.0 && chosen > 8.0, "chosen {chosen}");
        let element = &snapshot.elements[0];
        let line_height = element.text_line_height_at(chosen);
        let lines = rendered_lines(&label, line_height);
        assert!(
            lines >= 2,
            "narrow width must wrap the text, got {lines} line(s)"
        );
        assert!((lines as f32) * line_height <= 100.0);
        assert!(label.run.advance()[0] <= 100.0);

        // The next larger candidate must overflow: either it wraps into too
        // many rows or an unbreakable word becomes too wide.
        let next = bounds
            .candidate_sizes()
            .into_iter()
            .find(|size| *size > chosen)
            .unwrap();
        let (next_snapshot, next_label) =
            prepare_best_fit_scene(&font, content, 100.0, 100.0, next, None, None);
        let next_height = next_snapshot.elements[0].text_line_height_at(next);
        let next_lines = rendered_lines(&next_label, next_height);
        assert!(
            next_label.run.advance()[0] > 100.0 || (next_lines as f32) * next_height > 100.0,
            "candidate {next} should overflow"
        );
        assert_eq!(next_label.font_size, next);
    }

    #[test]
    fn best_fit_falls_back_to_min_size_and_handles_equal_and_fractional_bounds() {
        let Some(font) = spacing_font() else {
            eprintln!("skipping UI best-fit fallback test: no Unicode system font");
            return;
        };
        let bounds = UiTextBestFit {
            min_size: 8.0,
            max_size: 32.0,
        };
        let (snapshot, label) =
            prepare_best_fit_scene(&font, "Hello", 5.0, 5.0, 20.0, Some(bounds), None);
        assert_eq!(
            label.font_size, 8.0,
            "no candidate fits: min_size is returned"
        );
        let line_height = snapshot.elements[0].text_line_height_at(8.0);
        assert_eq!(line_height.to_bits(), (8.0_f32 * 1.2).to_bits());
        assert!(label.run.advance()[0] > 5.0 || line_height > 5.0);
        assert!(!crate::ui_scene::text_best_fit::fits(
            &snapshot.elements[0],
            &label.run,
            8.0
        ));

        // min == max pins the size in both directions, ignoring UiText.size.
        let equal = UiTextBestFit {
            min_size: 12.0,
            max_size: 12.0,
        };
        let (_, big) =
            prepare_best_fit_scene(&font, "Hello", 1000.0, 1000.0, 20.0, Some(equal), None);
        assert_eq!(big.font_size, 12.0);
        let (_, tiny) = prepare_best_fit_scene(&font, "Hello", 5.0, 5.0, 20.0, Some(equal), None);
        assert_eq!(tiny.font_size, 12.0);

        // A fractional min_size is tried exactly: 9 px does not fit but
        // 8.5 px (its line height) does.
        let fractional_min = UiTextBestFit {
            min_size: 8.5,
            max_size: 12.0,
        };
        let boundary = voxy_text::paragraph_line_height(8.5);
        assert!(voxy_text::paragraph_line_height(9.0) > boundary);
        let (_, fractional) = prepare_best_fit_scene(
            &font,
            "AB",
            1000.0,
            boundary,
            20.0,
            Some(fractional_min),
            None,
        );
        assert_eq!(fractional.font_size, 8.5);

        // A fractional max_size is tried exactly as the first candidate.
        let (_, at88) = prepare_best_fit_scene(&font, "Hello", 1000.0, 1000.0, 8.8, None, None);
        let width = at88.run.advance()[0];
        let fractional_max = UiTextBestFit {
            min_size: 8.0,
            max_size: 8.8,
        };
        let (_, maxed) = prepare_best_fit_scene(
            &font,
            "Hello",
            width,
            1000.0,
            20.0,
            Some(fractional_max),
            None,
        );
        assert_eq!(maxed.font_size, 8.8);
        assert_eq!(
            maxed.run.checkpoint(),
            at88.run.checkpoint(),
            "the fractional max candidate shapes the identical run"
        );
    }

    #[test]
    fn best_fit_uses_spacing_in_width_and_height_measurements() {
        let Some(font) = spacing_font() else {
            eprintln!("skipping UI best-fit spacing test: no Unicode system font");
            return;
        };
        let bounds = UiTextBestFit {
            min_size: 8.0,
            max_size: 20.0,
        };
        // Height: line_spacing 2.0 doubles the line height, so the same 24 px
        // rect admits only 10 px instead of 20 px ("AB" stays on one line).
        let height = voxy_text::paragraph_line_height(20.0);
        let (_, plain) =
            prepare_best_fit_scene(&font, "AB", 1000.0, height, 20.0, Some(bounds), None);
        assert_eq!(plain.font_size, 20.0);
        let doubled = UiTextSpacing {
            word_spacing: 0.0,
            line_spacing: 2.0,
            character_spacing: 0.0,
        };
        let (spaced_snapshot, spaced) = prepare_best_fit_scene(
            &font,
            "AB",
            1000.0,
            height,
            20.0,
            Some(bounds),
            Some(doubled),
        );
        assert_eq!(spaced.font_size, 10.0);
        assert_eq!(
            spaced_snapshot.elements[0]
                .text_line_height_at(spaced.font_size)
                .to_bits(),
            height.to_bits()
        );

        // Width: character_spacing joins the measured advance. The unspaced
        // 20 px advance is exactly the rect width; with +2 px per glyph the
        // 20 px candidate overflows and the largest fitting one is chosen.
        let (_, unspaced) = prepare_best_fit_scene(&font, "AB", 1000.0, 1000.0, 20.0, None, None);
        let width = unspaced.run.advance()[0];
        let tracked = UiTextSpacing {
            word_spacing: 0.0,
            line_spacing: 1.0,
            character_spacing: 2.0,
        };
        let (_, narrowed) = prepare_best_fit_scene(
            &font,
            "AB",
            width,
            1000.0,
            20.0,
            Some(bounds),
            Some(tracked),
        );
        assert!(narrowed.font_size < 20.0);
        assert!(narrowed.run.advance()[0] <= width);
        let expected = bounds
            .candidate_sizes()
            .into_iter()
            .find(|size| {
                let (_, probe) =
                    prepare_best_fit_scene(&font, "AB", 1000.0, 1000.0, *size, None, Some(tracked));
                probe.run.advance()[0] <= width
            })
            .unwrap();
        assert_eq!(narrowed.font_size, expected);
        assert_eq!(
            narrowed.source.size, 20.0,
            "source keeps the authored size, not the chosen one"
        );
    }

    #[test]
    fn best_fit_chosen_size_drives_caret_click_and_selection_metrics() {
        let Some(font) = spacing_font() else {
            eprintln!("skipping UI best-fit caret test: no Unicode system font");
            return;
        };
        let (mut scene, owner) = spacing_scene("Pilot", [0.9, 0.5], None);
        scene
            .insert_component(
                owner,
                UiTextBestFit {
                    min_size: 8.0,
                    max_size: 32.0,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                crate::UiTextInput {
                    text: "Pilot".into(),
                    max_bytes: 256,
                    ..Default::default()
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [200.0, 100.0], 4).unwrap();
        let labels =
            prepare_ui_text_at_cursor(&snapshot, |_| Some(&font), Some((owner, 5))).unwrap();
        let label = labels.iter().find(|label| label.owner == owner).unwrap();
        assert_eq!(label.font_size, 32.0, "the wide field picks max size");
        assert_eq!(label.source.size, 20.0);
        let layout = crate::TextCaretLayout::from_prepared(label).unwrap();

        // The prepared chosen-size run gives the exact same caret boundaries
        // as a legacy field authored at that chosen size.
        let mut plain = best_fit_scene_px("Pilot", 180.0, 50.0, 32.0, None, None);
        let plain_owner = plain.nodes().next().unwrap().0;
        plain
            .insert_component(
                plain_owner,
                crate::UiTextInput {
                    text: "Pilot".into(),
                    max_bytes: 256,
                    ..Default::default()
                },
            )
            .unwrap();
        let plain_snapshot = extract_scene_ui(&plain, [1000.0, 1000.0], 4).unwrap();
        let plain_labels =
            prepare_ui_text_at_cursor(&plain_snapshot, |_| Some(&font), Some((plain_owner, 5)))
                .unwrap();
        let plain_layout = crate::TextCaretLayout::from_prepared(&plain_labels[0]).unwrap();
        assert_eq!(layout.boundaries.len(), plain_layout.boundaries.len());
        for ((byte, x), (plain_byte, plain_x)) in
            layout.boundaries.iter().zip(&plain_layout.boundaries)
        {
            assert_eq!(byte, plain_byte);
            assert_eq!(x.to_bits(), plain_x.to_bits());
        }

        // Clicks on chosen-size boundaries map to the expected UTF-8 bytes.
        let at = |byte: usize| {
            layout
                .boundaries
                .iter()
                .filter(|(at, _)| *at == byte)
                .map(|(_, x)| *x)
                .fold(f32::INFINITY, f32::min)
        };
        for byte in 0..=5 {
            assert_eq!(
                layout.caret_byte(at(byte), "Pilot"),
                Some(byte),
                "click at boundary {byte}"
            );
        }
        let midpoint = (at(2) + at(3)) * 0.5;
        assert_eq!(layout.caret_byte(midpoint, "Pilot"), Some(2));
        // The chosen-size boundaries differ from the authored-size fallback
        // estimate; publishing the prepared layout is what keeps them aligned.
        let mut fallback_ui = crate::SceneUiRuntime::new(1);
        fallback_ui.refresh(&scene, [200.0, 100.0]).unwrap();
        fallback_ui.pointer_move(Some([at(2), 10.0]));
        assert!(fallback_ui.pointer_press().unwrap());
        let _ = fallback_ui.pointer_release();
        assert_ne!(
            fallback_ui.text_cursor(owner),
            Some(2),
            "the logical fallback still estimates from UiText.size"
        );
        let mut published_ui = crate::SceneUiRuntime::new(1);
        published_ui.refresh(&scene, [200.0, 100.0]).unwrap();
        published_ui.set_text_caret_layout(owner, layout.clone());
        published_ui.pointer_move(Some([at(2), 10.0]));
        assert!(published_ui.pointer_press().unwrap());
        let _ = published_ui.pointer_release();
        assert_eq!(published_ui.text_cursor(owner), Some(2));
    }

    #[test]
    fn best_fit_full_range_is_bounded_and_falls_back_to_minimum() {
        let Some(font) = spacing_font() else {
            eprintln!("skipping UI best-fit range test: no Unicode system font");
            return;
        };
        let bounds = UiTextBestFit {
            min_size: 1.0,
            max_size: 128.0,
        };
        assert_eq!(bounds.candidate_sizes().len(), 128);
        let (snapshot, label) =
            prepare_best_fit_scene(&font, "AB", 1.0, 1.0, 20.0, Some(bounds), None);
        assert_eq!(label.font_size, 1.0, "no candidate fits a 1x1 rect");
        assert!(label.run.advance()[0] > 0.0);
        assert!(!crate::ui_scene::text_best_fit::fits(
            &snapshot.elements[0],
            &label.run,
            1.0
        ));
        assert_eq!(snapshot.elements[0].text_best_fit, Some(bounds));
    }

    #[test]
    fn identical_best_fit_labels_share_the_chosen_run_through_the_cache() {
        let Some(font) = spacing_font() else {
            eprintln!("skipping UI best-fit cache test: no Unicode system font");
            return;
        };
        let mut scene = SceneGraph::new(2);
        for _ in 0..2 {
            let owner = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(
                    owner,
                    UiElement {
                        origin: [0.0; 2],
                        size: [0.5, 1.0],
                        color: [0.0; 4],
                        layer: 0,
                        enabled: true,
                        action: None,
                        text: Some(UiText {
                            font: "interface".into(),
                            content: "Hello".into(),
                            size: 20.0,
                            color: [1.0; 4],
                        }),
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    owner,
                    UiTextBestFit {
                        min_size: 8.0,
                        max_size: 32.0,
                    },
                )
                .unwrap();
        }
        let snapshot = extract_scene_ui(&scene, [200.0, 100.0], 4).unwrap();
        let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        assert_eq!(labels.len(), 2);
        assert_eq!(labels[0].font_size, 32.0);
        assert_eq!(labels[0].font_size, labels[1].font_size);
        assert!(
            Arc::ptr_eq(&labels[0].run, &labels[1].run),
            "the second label must hit the cached chosen-size run"
        );
    }

    #[test]
    fn invalid_snapshot_text_best_fit_is_rejected() {
        let Some(font) = spacing_font() else {
            eprintln!("skipping UI best-fit validation test: no Unicode system font");
            return;
        };
        let (scene, _) = spacing_scene("AB", [0.5, 1.0], None);
        let mut snapshot = extract_scene_ui(&scene, [200.0, 100.0], 4).unwrap();
        for bad in [
            UiTextBestFit {
                min_size: 0.5,
                max_size: 12.0,
            },
            UiTextBestFit {
                min_size: 8.0,
                max_size: 129.0,
            },
            UiTextBestFit {
                min_size: 16.0,
                max_size: 8.0,
            },
            UiTextBestFit {
                min_size: f32::NAN,
                max_size: 12.0,
            },
        ] {
            snapshot.elements[0].text_best_fit = Some(bad);
            assert!(prepare_ui_text(&snapshot, |_| Some(&font)).is_err());
        }
        snapshot.elements[0].text_best_fit = Some(UiTextBestFit {
            min_size: 8.0,
            max_size: 32.0,
        });
        assert!(prepare_ui_text(&snapshot, |_| Some(&font)).is_ok());
    }

    fn overflow_scene_px(
        content: &str,
        width: f32,
        height: f32,
        text_size: f32,
        spacing: Option<UiTextSpacing>,
        overflow: Option<UiTextOverflow>,
    ) -> SceneGraph {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [width / 1000.0, height / 1000.0],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: Some(UiText {
                        font: "interface".into(),
                        content: content.into(),
                        size: text_size,
                        color: [1.0; 4],
                    }),
                },
            )
            .unwrap();
        if let Some(spacing) = spacing {
            scene.insert_component(owner, spacing).unwrap();
        }
        if let Some(overflow) = overflow {
            scene.insert_component(owner, overflow).unwrap();
        }
        scene
    }

    fn prepare_overflow_label(
        font: &TextFont,
        content: &str,
        width: f32,
        height: f32,
        spacing: Option<UiTextSpacing>,
        overflow: Option<UiTextOverflow>,
    ) -> (SceneUiSnapshot, PreparedUiText) {
        let scene = overflow_scene_px(content, width, height, 20.0, spacing, overflow);
        let snapshot = extract_scene_ui(&scene, [1000.0, 1000.0], 8).unwrap();
        let mut labels = prepare_ui_text(&snapshot, |_| Some(font)).unwrap();
        assert_eq!(labels.len(), 1);
        (snapshot, labels.pop().unwrap())
    }

    fn glyph_rows(label: &PreparedUiText, line_height: f32) -> std::collections::BTreeSet<i32> {
        label
            .run
            .glyphs()
            .iter()
            .map(|glyph| {
                let bottom = glyph.origin[1] + glyph.region.size[1] as f32;
                ((bottom - label.font_size) / line_height).round() as i32
            })
            .collect()
    }

    #[test]
    fn ui_text_overflow_clips_rows_and_ellipsizes_the_longest_prefix() {
        let Some(font) = spacing_font() else {
            eprintln!("skipping UI overflow clip test: no Unicode system font");
            return;
        };
        let content = "one two three four five six seven eight";
        let (full_snapshot, full) =
            prepare_overflow_label(&font, content, 90.0, 1000.0, None, None);
        let line_height = full_snapshot.elements[0].text_line_height_at(full.font_size);
        let full_rows = glyph_rows(&full, line_height);
        assert!(
            full_rows.len() >= 4,
            "fixture must wrap to at least four rows, got {full_rows:?}"
        );
        assert_eq!(full.line_count, full_rows.len());
        assert!(!full.truncated);
        assert_eq!(full.visible_text, content);

        let two = UiTextOverflow {
            max_lines: 2,
            ellipsis: false,
        };
        let (snapshot, clipped) =
            prepare_overflow_label(&font, content, 90.0, 1000.0, None, Some(two));
        assert!(clipped.truncated);
        assert_eq!(clipped.line_count, 2);
        let rows = glyph_rows(&clipped, line_height);
        assert_eq!(rows.len(), 2, "only two rows may be rendered: {rows:?}");
        assert!(rows.iter().all(|row| *row < 2));
        assert_eq!(snapshot.elements[0].text_overflow, Some(two));
        assert_eq!(clipped.source.content, content);
        assert!(clipped.visible_text.len() < content.len());
        assert!(!clipped.visible_text.ends_with('\u{2026}'));
        assert!(content.starts_with(&clipped.visible_text));
        assert!(clipped.run.advance()[0] <= 90.0);
        // Glyphs after the second row are omitted, and every kept cluster
        // points into the visible prefix.
        assert!(!clipped.run.glyphs().is_empty());
        assert!(clipped.run.glyphs().iter().all(|glyph| {
            (glyph.cluster as usize) < clipped.visible_text.len()
                && clipped
                    .visible_text
                    .is_char_boundary(glyph.cluster as usize)
        }));
        assert!(clipped.run.glyphs().len() < full.run.glyphs().len());

        // ellipsis=true: longest prefix + U+2026 on the last visible row.
        let ellipsized = UiTextOverflow {
            max_lines: 2,
            ellipsis: true,
        };
        let (_, ellipsis) =
            prepare_overflow_label(&font, content, 90.0, 1000.0, None, Some(ellipsized));
        assert!(ellipsis.truncated);
        assert_eq!(ellipsis.line_count, 2);
        assert!(ellipsis.visible_text.ends_with('\u{2026}'));
        let body = ellipsis.visible_text.strip_suffix('\u{2026}').unwrap();
        assert!(content.starts_with(body), "ellipsis body {body:?}");
        assert_eq!(body.trim_end(), body, "no trailing whitespace before …");
        assert!(ellipsis.run.advance()[0] <= 90.0);
        assert!(
            ellipsis
                .run
                .glyphs()
                .iter()
                .any(|glyph| { glyph.cluster == body.len() as u32 })
        );
        assert_eq!(glyph_rows(&ellipsis, line_height).len(), 2);
        // The next character cannot be added: prefix + next char + … no
        // longer fits two rows at the clip width.
        if let Some(next) = content[body.len()..].chars().next() {
            let mut longer = body.to_string();
            longer.push(next);
            longer.push('\u{2026}');
            let options = ui_run_options(ellipsis.font_size, 1024);
            let fits = match font.prepare_paragraph_with_spacing(
                &longer,
                [0.0, ellipsis.font_size],
                options,
                90.0,
                2,
                TextSpacing::NONE,
            ) {
                Ok(run) => run.advance()[0] <= 90.0,
                Err(_) => false,
            };
            assert!(!fits, "longer prefix {longer:?} must not fit");
        }
    }

    #[test]
    fn ui_text_overflow_exact_fit_keeps_the_legacy_run_bit_for_bit() {
        let Some(font) = spacing_font() else {
            eprintln!("skipping UI overflow exact-fit test: no Unicode system font");
            return;
        };
        let content = "one two three four five six seven eight";
        let mut exact_width = None;
        for step in 10..=300 {
            let width = step as f32 * 2.0;
            let (snapshot, label) =
                prepare_overflow_label(&font, content, width, 1000.0, None, None);
            let line_height = snapshot.elements[0].text_line_height_at(label.font_size);
            if glyph_rows(&label, line_height).len() == 2 {
                exact_width = Some(width);
                break;
            }
        }
        let width = exact_width.expect("fixture must wrap to exactly two rows at some width");
        let (snapshot, legacy) = prepare_overflow_label(&font, content, width, 1000.0, None, None);
        assert_eq!(legacy.line_count, 2);
        assert!(snapshot.elements[0].text_overflow.is_none());
        let overflow = UiTextOverflow {
            max_lines: 2,
            ellipsis: true,
        };
        let (overflow_snapshot, fitted) =
            prepare_overflow_label(&font, content, width, 1000.0, None, Some(overflow));
        assert_eq!(overflow_snapshot.elements[0].text_overflow, Some(overflow));
        assert!(!fitted.truncated, "an exact two-row fit is not truncated");
        assert_eq!(fitted.visible_text, content);
        assert_eq!(fitted.line_count, legacy.line_count);
        assert_eq!(fitted.run.checkpoint(), legacy.run.checkpoint());
        assert_eq!(
            fitted.origin.map(f32::to_bits),
            legacy.origin.map(f32::to_bits)
        );
        assert_eq!(
            fitted.run.advance()[0].to_bits(),
            legacy.run.advance()[0].to_bits()
        );

        // A single line that already fits keeps the legacy fast-path run.
        let (single_snapshot, single) =
            prepare_overflow_label(&font, "one two", 1000.0, 1000.0, None, None);
        let (ov_snapshot, ov_single) = prepare_overflow_label(
            &font,
            "one two",
            1000.0,
            1000.0,
            None,
            Some(UiTextOverflow {
                max_lines: 1,
                ellipsis: true,
            }),
        );
        assert_eq!(ov_snapshot.elements[0].text_overflow.unwrap().max_lines, 1);
        assert!(!ov_single.truncated);
        assert_eq!(ov_single.visible_text, "one two");
        assert_eq!(ov_single.line_count, single.line_count);
        assert_eq!(ov_single.run.checkpoint(), single.run.checkpoint());
        assert!(single_snapshot.elements[0].text_overflow.is_none());
        assert_eq!(
            ov_snapshot.elements[0].text_overflow,
            Some(UiTextOverflow {
                max_lines: 1,
                ellipsis: true
            })
        );
    }

    #[test]
    fn ui_text_overflow_ellipsis_handles_utf8_trailing_whitespace_and_line_caps() {
        let Some(font) = spacing_font() else {
            eprintln!("skipping UI overflow unicode test: no Unicode system font");
            return;
        };
        let one_line = UiTextOverflow {
            max_lines: 1,
            ellipsis: true,
        };
        // Multi-byte Cyrillic text: the cut stays on a UTF-8 char boundary.
        let cyrillic = "привет мир это тест";
        let (_, label) =
            prepare_overflow_label(&font, cyrillic, 80.0, 1000.0, None, Some(one_line));
        assert!(label.truncated);
        assert_eq!(label.line_count, 1);
        assert!(label.visible_text.ends_with('\u{2026}'));
        let body = label
            .visible_text
            .strip_suffix('\u{2026}')
            .expect("ellipsis suffix");
        assert!(cyrillic.starts_with(body));
        assert!(cyrillic.is_char_boundary(body.len()));
        assert!(!body.is_empty(), "the fixture must keep a visible prefix");
        assert!(label.run.advance()[0] <= 80.0);
        assert!(
            label
                .run
                .glyphs()
                .iter()
                .any(|glyph| { glyph.cluster as usize == body.len() })
        );

        // Trailing whitespace never leaves a space before the ellipsis.
        let trailing = "one two three four   ";
        let (_, label) =
            prepare_overflow_label(&font, trailing, 100.0, 1000.0, None, Some(one_line));
        assert!(label.truncated);
        let body = label
            .visible_text
            .strip_suffix('\u{2026}')
            .expect("ellipsis suffix");
        assert_eq!(body.trim_end(), body, "no whitespace before the ellipsis");
        assert!(trailing.starts_with(body));
        assert_eq!(label.line_count, 1);
        assert!(label.run.advance()[0] <= 100.0);
        // The extra trailing whitespace is dropped, not rendered as a row.
        assert!(glyph_rows(&label, 20.0 * 1.2).len() <= 1);

        // max_lines = 16 is the largest cap and still clips + ellipsizes.
        let long = "aa ".repeat(120);
        let sixteen = UiTextOverflow {
            max_lines: 16,
            ellipsis: true,
        };
        let (snapshot, label) =
            prepare_overflow_label(&font, &long, 60.0, 1000.0, None, Some(sixteen));
        let line_height = snapshot.elements[0].text_line_height_at(label.font_size);
        assert!(label.truncated);
        assert_eq!(label.line_count, 16);
        assert_eq!(glyph_rows(&label, line_height).len(), 16);
        assert!(label.visible_text.ends_with('\u{2026}'));
        assert!(label.run.advance()[0] <= 60.0);
        let (_, clipped) = prepare_overflow_label(
            &font,
            &long,
            60.0,
            1000.0,
            None,
            Some(UiTextOverflow {
                max_lines: 16,
                ellipsis: false,
            }),
        );
        assert!(clipped.truncated);
        assert_eq!(clipped.line_count, 16);
        assert!(!clipped.visible_text.ends_with('\u{2026}'));
        assert!(long.starts_with(&clipped.visible_text));
        assert!(clipped.run.advance()[0] <= 60.0);
    }

    #[test]
    fn ui_text_overflow_constrains_caret_click_and_selection_to_visible_text() {
        let Some(font) = spacing_font() else {
            eprintln!("skipping UI overflow caret test: no Unicode system font");
            return;
        };
        let content = "one two three four five six seven eight";
        // One visible row: the legacy single-line caret/click layout applies,
        // and it is built from the visible (ellipsized) text only.
        let (_, label) = prepare_overflow_label(
            &font,
            content,
            110.0,
            1000.0,
            None,
            Some(UiTextOverflow {
                max_lines: 1,
                ellipsis: true,
            }),
        );
        assert!(label.truncated);
        assert_eq!(label.line_count, 1);
        assert!(label.visible_text.ends_with('\u{2026}'));
        assert!(label.visible_text.len() < content.len());
        let layout = crate::TextCaretLayout::from_prepared(&label).unwrap();
        assert_eq!(layout.text_len, label.visible_text.len());
        assert!(layout.text_len < content.len());
        assert!(layout.boundaries.iter().all(|(byte, x)| {
            *byte <= label.visible_text.len()
                && label.visible_text.is_char_boundary(*byte)
                && x.is_finite()
        }));
        let boundaries = label
            .run
            .caret_click_boundaries(&label.visible_text)
            .unwrap();
        let at = |byte: usize| {
            layout
                .boundaries
                .iter()
                .filter(|(at, _)| *at == byte)
                .map(|(_, x)| *x)
                .fold(f32::INFINITY, f32::min)
        };
        for (byte, _) in &boundaries {
            assert!(
                at(*byte).is_finite(),
                "visible boundary {byte} must be clickable"
            );
            let x = at(*byte);
            assert_eq!(
                layout.caret_byte(x, &label.visible_text),
                Some(*byte),
                "click at visible boundary {byte}"
            );
        }
        // The authored (untruncated) text is not the metric text any more:
        // stale full-length clicks reject instead of selecting hidden text.
        assert_eq!(layout.caret_byte(at(0), content), None);
        let positions = label.run.caret_positions(&label.visible_text).unwrap();
        assert_eq!(positions.len(), label.visible_text.chars().count() + 1);
        assert!(positions.iter().all(|(_, x)| x.is_finite()));
        // Selection spans are derived from visible boundaries and stay inside
        // the visible text length.
        let word_start = label.visible_text.find("two").unwrap();
        let start = at(word_start);
        let end = layout
            .boundaries
            .iter()
            .filter(|(byte, _)| *byte > word_start)
            .map(|(_, x)| *x)
            .fold(f32::INFINITY, f32::min);
        assert!(start.is_finite() && end.is_finite());
        assert!(end > start, "a visible word has a positive selection span");
        // Clicking past the end clamps to the visible end, never to a hidden
        // glyph cluster.
        let end_x = layout.origin_x + layout.advance;
        assert_eq!(
            layout.caret_byte(end_x + 500.0, &label.visible_text),
            Some(label.visible_text.len())
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one word-spacing test covers advance, composition, wrap and caret metrics"
    )]
    fn ui_text_word_spacing_drives_advance_wrap_and_caret_metrics() {
        let Some(font) = spacing_font() else {
            eprintln!("skipping UI word-spacing test: no Unicode system font");
            return;
        };
        let content = "one two three";
        let word = UiTextSpacing {
            word_spacing: 6.0,
            ..Default::default()
        };
        let (legacy_scene, _) = spacing_scene(content, [1.0, 1.0], None);
        let (spaced_scene, _) = spacing_scene(content, [1.0, 1.0], Some(word));
        let legacy_snapshot = extract_scene_ui(&legacy_scene, [200.0, 100.0], 4).unwrap();
        let spaced_snapshot = extract_scene_ui(&spaced_scene, [200.0, 100.0], 4).unwrap();
        assert_eq!(spaced_snapshot.elements[0].text_spacing, Some(word));
        let legacy = prepare_ui_text(&legacy_snapshot, |_| Some(&font)).unwrap();
        let spaced = prepare_ui_text(&spaced_snapshot, |_| Some(&font)).unwrap();
        assert!(!legacy[0].truncated && !spaced[0].truncated);
        assert!(
            (spaced[0].run.advance()[0] - legacy[0].run.advance()[0] - 12.0).abs() < 0.01,
            "two inter-word gaps must each add word_spacing"
        );
        assert_eq!(legacy[0].line_count, spaced[0].line_count);
        assert_eq!(legacy[0].visible_text, spaced[0].visible_text);
        assert_eq!(
            spaced[0].run.checkpoint().glyphs.len(),
            legacy[0].run.checkpoint().glyphs.len()
        );

        // Composition with character and line spacing is additive.
        let char_only = UiTextSpacing {
            character_spacing: 2.0,
            ..Default::default()
        };
        let both = UiTextSpacing {
            character_spacing: 2.0,
            word_spacing: 6.0,
            ..Default::default()
        };
        let (chars_scene, _) = spacing_scene(content, [1.0, 1.0], Some(char_only));
        let (both_scene, _) = spacing_scene(content, [1.0, 1.0], Some(both));
        let chars = prepare_ui_text(
            &extract_scene_ui(&chars_scene, [200.0, 100.0], 4).unwrap(),
            |_| Some(&font),
        )
        .unwrap();
        let composed = prepare_ui_text(
            &extract_scene_ui(&both_scene, [200.0, 100.0], 4).unwrap(),
            |_| Some(&font),
        )
        .unwrap();
        let word_delta = spaced[0].run.advance()[0] - legacy[0].run.advance()[0];
        let char_delta = chars[0].run.advance()[0] - legacy[0].run.advance()[0];
        assert!(
            (composed[0].run.advance()[0] - legacy[0].run.advance()[0] - word_delta - char_delta)
                .abs()
                < 0.02
        );

        // Wrap measurement: width that fits the unspaced line makes the word
        // spaced line wrap into two rows.
        let edge = legacy[0].run.advance()[0] + 0.25;
        let extent = [edge / 200.0, 1.0];
        let (single_scene, _) = spacing_scene(content, extent, None);
        let (wrapped_scene, _) = spacing_scene(content, extent, Some(word));
        let single = prepare_ui_text(
            &extract_scene_ui(&single_scene, [200.0, 100.0], 4).unwrap(),
            |_| Some(&font),
        )
        .unwrap();
        let wrapped = prepare_ui_text(
            &extract_scene_ui(&wrapped_scene, [200.0, 100.0], 4).unwrap(),
            |_| Some(&font),
        )
        .unwrap();
        let bottom = |label: &PreparedUiText| {
            label
                .run
                .glyphs()
                .iter()
                .map(|glyph| glyph.origin[1])
                .fold(f32::NEG_INFINITY, f32::max)
        };
        assert!(bottom(&wrapped[0]) > bottom(&single[0]) + 1.0);
        assert!(wrapped[0].line_count > single[0].line_count);

        // Editable field caret/click boundaries shift by word spacing only
        // after the inter-word gap.
        let make = |spacing: Option<UiTextSpacing>| {
            let (mut scene, owner) = spacing_scene(content, [1.0, 1.0], spacing);
            scene
                .insert_component(
                    owner,
                    crate::UiTextInput {
                        text: content.into(),
                        max_bytes: 256,
                        ..Default::default()
                    },
                )
                .unwrap();
            let snapshot = extract_scene_ui(&scene, [200.0, 100.0], 4).unwrap();
            let runs =
                prepare_ui_text_at_cursor(&snapshot, |_| Some(&font), Some((owner, content.len())))
                    .unwrap();
            let label = runs.into_iter().find(|label| label.owner == owner).unwrap();
            let layout = crate::TextCaretLayout::from_prepared(&label).unwrap();
            (label, layout)
        };
        let (base, base_layout) = make(None);
        let (spaced_field, spaced_layout) = make(Some(word));
        assert!(spaced_field.run.advance()[0] > base.run.advance()[0]);
        let at = |layout: &crate::TextCaretLayout, byte: usize| {
            layout
                .boundaries
                .iter()
                .filter(|(at, _)| *at == byte)
                .map(|(_, x)| *x)
                .fold(f32::INFINITY, f32::min)
        };
        // Byte 4 is the start of "two", right after the first space.
        assert!(at(&base_layout, 4).is_finite());
        assert!((at(&spaced_layout, 4) - at(&base_layout, 4) - 6.0).abs() < 0.01);
        assert!((at(&spaced_layout, 8) - at(&base_layout, 8) - 12.0).abs() < 0.01);
        assert_eq!(
            spaced_layout.caret_byte(at(&spaced_layout, 4), content),
            Some(4)
        );
        assert_ne!(
            base_layout.caret_byte(at(&spaced_layout, 4), content),
            Some(4)
        );
        let legacy_caret = base.run.caret_x(content, 4).unwrap();
        let word_caret = spaced_field.run.caret_x(content, 4).unwrap();
        assert!((word_caret - legacy_caret - 6.0).abs() < 0.01);
    }

    #[test]
    fn best_fit_with_overflow_uses_the_capped_line_count_and_line_height() {
        let Some(font) = spacing_font() else {
            eprintln!("skipping best-fit overflow test: no Unicode system font");
            return;
        };
        let content = "one two three four five six seven eight nine ten";
        let overflow = UiTextOverflow {
            max_lines: 2,
            ellipsis: true,
        };
        let bounds = UiTextBestFit {
            min_size: 8.0,
            max_size: 32.0,
        };
        let height = 60.0_f32;
        let width = 100.0_f32;
        let mut scene = overflow_scene_px(content, width, height, 20.0, None, Some(overflow));
        let owner = scene.nodes().next().unwrap().0;
        scene.insert_component(owner, bounds).unwrap();
        let snapshot = extract_scene_ui(&scene, [1000.0; 2], 8).unwrap();
        let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let label = &labels[0];
        assert!(label.truncated);
        assert_eq!(label.line_count, 2);
        assert!(label.run.advance()[0] <= width);
        // Largest candidate whose capped block height (2 rows) fits.
        let expected = bounds
            .candidate_sizes()
            .into_iter()
            .find(|size| 2.0 * snapshot.elements[0].text_line_height_at(*size) <= height)
            .unwrap();
        assert_eq!(label.font_size, expected);
        assert!(2.0 * snapshot.elements[0].text_line_height_at(expected) <= height);
        if let Some(next) = bounds
            .candidate_sizes()
            .into_iter()
            .find(|size| *size > expected)
        {
            assert!(
                2.0 * snapshot.elements[0].text_line_height_at(next) > height,
                "the next larger candidate must overflow the capped block"
            );
        }
        // `fits` charges only the capped line count: the prepared capped run
        // fits at the chosen size and the next candidate fails on height.
        assert!(crate::ui_scene::text_best_fit::fits(
            &snapshot.elements[0],
            &label.run,
            expected
        ));
        if let Some(next) = bounds
            .candidate_sizes()
            .into_iter()
            .find(|size| *size > expected)
        {
            let probe_scene = overflow_scene_px(content, width, height, next, None, Some(overflow));
            let probe_snapshot = extract_scene_ui(&probe_scene, [1000.0; 2], 8).unwrap();
            let probe = prepare_ui_text(&probe_snapshot, |_| Some(&font)).unwrap();
            assert_eq!(probe[0].line_count, 2);
            assert!(!crate::ui_scene::text_best_fit::fits(
                &snapshot.elements[0],
                &probe[0].run,
                next
            ));
        }
        // Without overflow the same rect needs a smaller best-fit size.
        let mut plain_scene = overflow_scene_px(content, width, height, 20.0, None, None);
        let plain_owner = plain_scene.nodes().next().unwrap().0;
        plain_scene.insert_component(plain_owner, bounds).unwrap();
        let plain_snapshot = extract_scene_ui(&plain_scene, [1000.0; 2], 8).unwrap();
        let plain_labels = prepare_ui_text(&plain_snapshot, |_| Some(&font)).unwrap();
        assert!(
            plain_labels[0].font_size < expected,
            "capping the line count must let best fit choose a larger size"
        );
        assert!(!plain_labels[0].truncated);
    }

    #[test]
    fn ui_text_overflow_rich_text_decorations_follow_visible_glyphs() {
        let Some(font) = spacing_font() else {
            eprintln!("skipping rich-text overflow test: no Unicode system font");
            return;
        };
        let markup = "<u>one two three four five six seven eight</u>";
        let plain = "one two three four five six seven eight";
        let mut scene = overflow_scene_px(
            markup,
            90.0,
            1000.0,
            20.0,
            None,
            Some(UiTextOverflow {
                max_lines: 2,
                ellipsis: true,
            }),
        );
        let owner = scene.nodes().next().unwrap().0;
        scene.insert_component(owner, crate::UiRichText {}).unwrap();
        let snapshot = extract_scene_ui(&scene, [1000.0; 2], 8).unwrap();
        assert_eq!(
            snapshot.elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            plain
        );
        let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let label = &labels[0];
        assert!(label.truncated);
        assert_eq!(label.line_count, 2);
        let decorations = snapshot.elements[0].rich_text_decorations(label);
        assert!(!decorations.is_empty());
        let underline_rows = decorations
            .iter()
            .filter(|decoration| decoration.kind == crate::UiRichTextDecorationKind::Underline)
            .map(|decoration| decoration.rect[1].to_bits())
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(
            underline_rows.len(),
            2,
            "only the two visible rows are decorated"
        );
        assert!(decorations.iter().all(|decoration| {
            decoration.rect[1] + decoration.rect[3] <= label.clip[1] + label.clip[3] + 0.01
        }));
        // The untruncated legacy label decorates all its rows; overflow only
        // emits the visible subset.
        let mut legacy_scene = overflow_scene_px(markup, 90.0, 1000.0, 20.0, None, None);
        let legacy_owner = legacy_scene.nodes().next().unwrap().0;
        legacy_scene
            .insert_component(legacy_owner, crate::UiRichText {})
            .unwrap();
        let legacy_snapshot = extract_scene_ui(&legacy_scene, [1000.0; 2], 8).unwrap();
        let legacy_labels = prepare_ui_text(&legacy_snapshot, |_| Some(&font)).unwrap();
        assert!(legacy_labels[0].line_count > 2);
        let legacy_decorations =
            legacy_snapshot.elements[0].rich_text_decorations(&legacy_labels[0]);
        let legacy_rows = legacy_decorations
            .iter()
            .filter(|decoration| decoration.kind == crate::UiRichTextDecorationKind::Underline)
            .map(|decoration| decoration.rect[1].to_bits())
            .collect::<std::collections::BTreeSet<_>>();
        assert!(legacy_rows.len() > underline_rows.len());
    }

    #[test]
    fn ui_text_overflow_size_spans_clip_and_ellipsize_the_visible_rows() {
        let Some(font) = spacing_font() else {
            eprintln!("skipping sized rich-text overflow test: no Unicode system font");
            return;
        };
        let markup = "<u><size=30>one two three</size> four five six seven eight</u>";
        let plain = "one two three four five six seven eight";
        let mut scene = overflow_scene_px(
            markup,
            120.0,
            1000.0,
            20.0,
            None,
            Some(UiTextOverflow {
                max_lines: 2,
                ellipsis: true,
            }),
        );
        let owner = scene.nodes().next().unwrap().0;
        scene.insert_component(owner, crate::UiRichText {}).unwrap();
        let snapshot = extract_scene_ui(&scene, [1000.0; 2], 8).unwrap();
        assert_eq!(
            snapshot.elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            plain
        );
        let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let label = &labels[0];
        assert!(label.truncated);
        assert_eq!(label.line_count, 2);
        assert!(label.visible_text.ends_with(UI_TEXT_ELLIPSIS));
        assert!(label.visible_text.len() < plain.len());
        assert_eq!(label.run.lines().len(), 2);
        assert_eq!(label.run.lines()[0].size.to_bits(), 30.0_f32.to_bits());
        for glyph in label.run.glyphs() {
            assert!((glyph.line as usize) < label.run.lines().len());
            assert!((glyph.cluster as usize) < label.visible_text.len());
        }
        // Decorations follow only the visible sized rows.
        let decorations = snapshot.elements[0].rich_text_decorations(label);
        let underline_rows: std::collections::BTreeSet<u32> = decorations
            .iter()
            .filter(|decoration| decoration.kind == crate::UiRichTextDecorationKind::Underline)
            .map(|decoration| decoration.rect[1].to_bits())
            .collect();
        // A mixed-size last row can split its underline into one quad per
        // size (different y/thickness), so at least one quad per visible row.
        assert!(underline_rows.len() >= 2);
        assert!(decorations.iter().all(|decoration| {
            decoration.rect[1] + decoration.rect[3] <= label.clip[1] + label.clip[3] + 0.01
        }));
        // A 30 px span on the first row drives its larger underline thickness.
        let big = decorations
            .iter()
            .find(|decoration| decoration.kind == crate::UiRichTextDecorationKind::Underline)
            .unwrap();
        assert!(
            (big.rect[3] - crate::ui_rich_text_thickness(30.0)).abs() < 1e-4,
            "first underline thickness {} must use the 30 px size",
            big.rect[3]
        );
    }

    #[test]
    fn invalid_snapshot_text_overflow_is_rejected_and_textless_is_a_noop() {
        let Some(font) = spacing_font() else {
            eprintln!("skipping UI overflow validation test: no Unicode system font");
            return;
        };
        let (scene, _) = spacing_scene("one two", [1.0, 1.0], None);
        let mut snapshot = extract_scene_ui(&scene, [200.0, 100.0], 4).unwrap();
        for bad in [
            UiTextOverflow {
                max_lines: 0,
                ellipsis: true,
            },
            UiTextOverflow {
                max_lines: 17,
                ellipsis: false,
            },
            UiTextOverflow {
                max_lines: u8::MAX,
                ellipsis: true,
            },
        ] {
            snapshot.elements[0].text_overflow = Some(bad);
            assert!(prepare_ui_text(&snapshot, |_| Some(&font)).is_err());
        }
        snapshot.elements[0].text_overflow = Some(UiTextOverflow {
            max_lines: 16,
            ellipsis: false,
        });
        assert!(prepare_ui_text(&snapshot, |_| Some(&font)).is_ok());
        snapshot.elements[0].text_overflow = None;
        assert!(prepare_ui_text(&snapshot, |_| Some(&font)).is_ok());

        let mut textless = SceneGraph::new(1);
        let node = textless.spawn(None, Transform::default()).unwrap();
        textless
            .insert_component(node, crate::ui_scene::tests::element(None))
            .unwrap();
        textless
            .insert_component(
                node,
                UiTextOverflow {
                    max_lines: 3,
                    ellipsis: true,
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&textless, [200.0, 100.0], 4).unwrap();
        assert!(
            prepare_ui_text(&snapshot, |_| Some(&font))
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn ui_text_overflow_ellipsis_size_follows_the_covering_size_span() {
        let Some(font) = spacing_font() else {
            eprintln!("skipping sized ellipsis test: no Unicode system font");
            return;
        };
        let markup = "<u><size=30>one two three four five six seven eight</size></u>";
        let mut scene = overflow_scene_px(
            markup,
            120.0,
            1000.0,
            20.0,
            None,
            Some(UiTextOverflow {
                max_lines: 2,
                ellipsis: true,
            }),
        );
        let owner = scene.nodes().next().unwrap().0;
        scene.insert_component(owner, crate::UiRichText {}).unwrap();
        let snapshot = extract_scene_ui(&scene, [1000.0; 2], 8).unwrap();
        let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let label = &labels[0];
        assert!(label.truncated);
        assert!(label.visible_text.ends_with(UI_TEXT_ELLIPSIS));
        let ellipsis_cluster = label.visible_text.len() - UI_TEXT_ELLIPSIS.len_utf8();
        let ellipsis = label
            .run
            .glyphs()
            .iter()
            .find(|glyph| glyph.cluster as usize == ellipsis_cluster)
            .expect("ellipsis glyph");
        assert_eq!(
            snapshot.elements[0].main_text_glyph_size(ellipsis_cluster),
            Some(30.0)
        );
        // The rasterized ellipsis follows the span that covers its cluster,
        // not the base candidate 20, so glyph geometry and span lookups agree.
        let options = RunOptions {
            size: 20.0,
            direction: voxy_text::RunDirection::Guess,
            max_text_bytes: 4096,
            max_glyphs: 1024,
            atlas_size: [512, 256],
            max_atlas_pixels: 512 * 256,
        };
        let mut ellipsis_text = String::new();
        ellipsis_text.push(UI_TEXT_ELLIPSIS);
        let ellipsis_size_at = |size: f32| {
            let mut options = options;
            options.size = size;
            font.prepare(&ellipsis_text, [0.0, size], options)
                .unwrap()
                .glyphs()[0]
                .region
                .size
        };
        assert_eq!(ellipsis.region.size, ellipsis_size_at(30.0));
        assert_ne!(ellipsis.region.size, ellipsis_size_at(20.0));
        assert_eq!(label.run.lines()[0].size.to_bits(), 30.0_f32.to_bits());
        // Its underline stays on the same 30 px baseline band/thickness.
        let decorations = snapshot.elements[0].rich_text_decorations(label);
        let ellipsis_left = label.origin[0] + ellipsis.origin[0];
        let underline = decorations
            .iter()
            .find(|decoration| {
                decoration.kind == crate::UiRichTextDecorationKind::Underline
                    && decoration.rect[0] <= ellipsis_left
                    && ellipsis_left <= decoration.rect[0] + decoration.rect[2]
            })
            .expect("ellipsis underline segment");
        assert!(
            (underline.rect[3] - crate::ui_rich_text_thickness(30.0)).abs() < 1e-2,
            "ellipsis underline thickness {} must match the 30 px span",
            underline.rect[3]
        );
    }
}

#[cfg(test)]
mod multiline_ui_text_tests {
    use super::*;
    use crate::{
        SceneUiRuntime, TextCaretLayout, UiElement, UiTextInput, UiTextInputLineType,
        UiTextOverflow, extract_scene_ui,
    };
    use voxy_scene::{SceneGraph, Transform};

    fn unicode_font() -> Option<TextFont> {
        let bytes = [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "C:/Windows/Fonts/arial.ttf",
        ]
        .iter()
        .find_map(|path| std::fs::read(path).ok())?;
        TextFont::parse(
            &bytes,
            FontLimits {
                max_font_bytes: 4 * 1024 * 1024,
                max_glyph_pixels: 16384,
                max_size: 128.0,
            },
        )
        .ok()
    }

    fn multiline_scene(
        content: &str,
        width: f32,
        line_type: UiTextInputLineType,
        overflow: Option<UiTextOverflow>,
    ) -> (SceneGraph, voxy_scene::NodeId) {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [width / 200.0, 1.0],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: Some(UiText {
                        font: "interface".into(),
                        content: content.into(),
                        size: 20.0,
                        color: [1.0; 4],
                    }),
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                UiTextInput {
                    text: content.into(),
                    max_bytes: 256,
                    line_type,
                    ..Default::default()
                },
            )
            .unwrap();
        if let Some(overflow) = overflow {
            scene.insert_component(owner, overflow).unwrap();
        }
        (scene, owner)
    }

    #[test]
    fn multiline_field_prepares_wrapped_rows_and_per_row_caret_layout() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping multiline field prepare test: no Unicode system font");
            return;
        };
        let text = "one two three\nfour five six seven";
        let (scene, owner) =
            multiline_scene(text, 90.0, UiTextInputLineType::MultiLineNewline, None);
        let snapshot = extract_scene_ui(&scene, [200.0, 100.0], 4).unwrap();
        let runs = prepare_ui_text_at_cursor(&snapshot, |_| Some(&font), Some((owner, 5))).unwrap();
        let label = runs.iter().find(|label| label.owner == owner).unwrap();
        let layout = label
            .run
            .editable_layout()
            .expect("multiline editable layout");
        assert!(
            layout.lines.len() > 2,
            "both wrap and hard newline rows: {layout:?}"
        );
        assert_eq!(label.line_count, layout.lines.len());
        assert!(!label.truncated);
        assert_eq!(label.visible_text, text);
        assert!(
            label.run.lines().is_empty(),
            "uniform multiline keeps lines() empty"
        );
        assert_eq!(
            layout.lines.last().unwrap().end,
            text.len(),
            "layout covers the whole value"
        );
        let heights: Vec<f32> = layout.lines.iter().map(|line| line.height).collect();
        assert!(
            heights
                .iter()
                .all(|h| (*h - voxy_text::paragraph_line_height(20.0)).abs() < 0.01)
        );

        let caret = TextCaretLayout::from_prepared(label).expect("multiline caret layout");
        assert_eq!(caret.lines.len(), layout.lines.len());
        assert_eq!(
            caret.boundaries.len(),
            caret
                .lines
                .iter()
                .map(|line| line.boundaries.len())
                .sum::<usize>()
        );
        assert_eq!(caret.text_len, text.len());
        // Rows stack downwards and every row starts at the same block x.
        for pair in caret.lines.windows(2) {
            assert!(pair[1].top > pair[0].top);
            assert_eq!(pair[1].origin_x, pair[0].origin_x);
        }
        // Clicking a boundary on each row selects that row's byte, not the
        // same x on the first row.
        for (index, row) in caret.lines.iter().enumerate() {
            // Omitted spaces reuse the next glyph's x, so pick an x that only
            // one boundary on this row claims (the row ends always qualify).
            let (byte, x) = row
                .boundaries
                .iter()
                .find(|(_, x)| {
                    row.boundaries
                        .iter()
                        .filter(|(_, other)| other == x)
                        .count()
                        == 1
                })
                .copied()
                .expect("a unique boundary x");
            let y = row.top + row.height * 0.5;
            assert_eq!(
                caret.caret_byte_at(x + 0.01, y, &label.visible_text),
                Some(byte),
                "row {index} click maps to its own boundary"
            );
        }
        // A wrapped boundary byte is reachable by clicking the end of the
        // previous row and the start of the next row.
        let wrapped = caret
            .lines
            .windows(2)
            .find(|pair| !pair[0].newline && pair[0].end == pair[1].start)
            .expect("the sample wraps");
        let boundary = wrapped[0].end;
        assert_eq!(wrapped[0].boundaries.last().unwrap().0, boundary);
        assert_eq!(wrapped[1].boundaries.first().unwrap().0, boundary);

        // The same text on a legacy single-line field keeps the old scrolling
        // window path: no multiline layout sidecar or rows.
        let (single_scene, single_owner) = multiline_scene(
            "one two three four five six seven",
            90.0,
            UiTextInputLineType::SingleLine,
            None,
        );
        let single_snapshot = extract_scene_ui(&single_scene, [200.0, 100.0], 4).unwrap();
        let single_runs =
            prepare_ui_text_at_cursor(&single_snapshot, |_| Some(&font), Some((single_owner, 5)))
                .unwrap();
        let single_label = single_runs
            .iter()
            .find(|label| label.owner == single_owner)
            .unwrap();
        assert!(single_label.run.editable_layout().is_none());
        let single_caret = TextCaretLayout::from_prepared(single_label).unwrap();
        assert!(single_caret.lines.is_empty());
        assert!(!single_caret.boundaries.is_empty());
    }

    #[test]
    fn multiline_editable_fields_ignore_overflow_and_placeholders_stay_labels() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping multiline overflow test: no Unicode system font");
            return;
        };
        let overflow = UiTextOverflow {
            max_lines: 1,
            ellipsis: true,
        };
        let (scene, owner) = multiline_scene(
            "a\nb\nc\nd",
            90.0,
            UiTextInputLineType::MultiLineSubmit,
            Some(overflow),
        );
        let snapshot = extract_scene_ui(&scene, [200.0, 100.0], 4).unwrap();
        let runs = prepare_ui_text_at_cursor(&snapshot, |_| Some(&font), Some((owner, 0))).unwrap();
        let label = runs.iter().find(|label| label.owner == owner).unwrap();
        let layout = label
            .run
            .editable_layout()
            .expect("multiline editable layout");
        assert_eq!(layout.lines.len(), 4, "overflow never clips editable rows");
        assert_eq!(label.line_count, 4);
        assert!(!label.truncated);

        // An unfocused multiline placeholder is a display-only static label
        // and therefore uses the normal paragraph/overflow pipeline.
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [0.45, 1.0],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: Some(UiText {
                        font: "interface".into(),
                        content: String::new(),
                        size: 20.0,
                        color: [1.0; 4],
                    }),
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                UiTextInput {
                    text: String::new(),
                    max_bytes: 256,
                    placeholder: Some("one two three\nfour".into()),
                    line_type: UiTextInputLineType::MultiLineNewline,
                    ..Default::default()
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, [200.0, 100.0]).unwrap();
        let snapshot = ui.snapshot_with_text().unwrap();
        assert!(snapshot.elements[0].text_input_placeholder_active);
        let runs = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let label = runs.iter().find(|label| label.owner == owner).unwrap();
        assert!(label.run.editable_layout().is_none());
        assert!(label.visible_text.contains('\n'));
        assert!(label.line_count >= 2);
        assert_eq!(label.source.content, "one two three\nfour");
        assert_eq!(
            label.source.color,
            crate::DEFAULT_UI_TEXT_INPUT_PLACEHOLDER_COLOR
        );
    }

    #[test]
    fn multiline_published_caret_layout_maps_pointer_clicks_per_row() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping multiline pointer click test: no Unicode system font");
            return;
        };
        let text = "Ping\nPong";
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0, 0.8],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: Some(UiText {
                        font: "interface".into(),
                        content: text.into(),
                        size: 20.0,
                        color: [1.0; 4],
                    }),
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                UiTextInput {
                    text: text.into(),
                    max_bytes: 64,
                    line_type: UiTextInputLineType::MultiLineNewline,
                    ..Default::default()
                },
            )
            .unwrap();
        let viewport = [200.0, 100.0];
        let mut ui = SceneUiRuntime::new(1);
        ui.refresh(&scene, viewport).unwrap();
        let snapshot = ui.snapshot_with_text().unwrap();
        let runs = prepare_ui_text_at_cursor(&snapshot, |_| Some(&font), Some((owner, 0))).unwrap();
        let label = runs.iter().find(|label| label.owner == owner).unwrap();
        let caret = TextCaretLayout::from_prepared(label).unwrap();
        assert_eq!(caret.lines.len(), 2);
        ui.set_text_caret_layout(owner, caret.clone());

        // Click the middle boundary of row 2 (after 'Po'): byte 7.
        let row = &caret.lines[1];
        let (byte, x) = row.boundaries[2];
        assert_eq!(byte, 7);
        ui.pointer_move(Some([x + 0.01, row.top + row.height * 0.5]));
        ui.pointer_press_with_shift(false).unwrap();
        let _ = ui.pointer_release();
        assert_eq!(ui.text_focus(), Some(owner));
        assert_eq!(ui.text_cursor(owner), Some(7));

        // Shift-click at the start of row 2 extends from the caret to byte 5.
        let start_x = row.boundaries[0].1;
        ui.pointer_move(Some([start_x, row.top + row.height * 0.5]));
        ui.pointer_press_with_shift(true).unwrap();
        let _ = ui.pointer_release();
        assert_eq!(ui.text_selection(owner), Some((5, 7)));

        // A click on row 1 resolves against row 1 even at the same x.
        let (byte0, x0) = caret.lines[0].boundaries[2];
        ui.pointer_move(Some([x0 + 0.01, caret.lines[0].top + 5.0]));
        ui.pointer_press_with_shift(false).unwrap();
        let _ = ui.pointer_release();
        assert_eq!(ui.text_cursor(owner), Some(byte0));
        assert_eq!(ui.text_selection(owner), None);
    }

    #[test]
    fn single_line_default_and_explicit_descriptors_prepare_bit_identically() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping single-line default parity test: no Unicode system font");
            return;
        };
        let text = "Pilot";
        let (scene_default, owner_default) = {
            let mut scene = SceneGraph::new(1);
            let owner = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(
                    owner,
                    UiElement {
                        origin: [0.0; 2],
                        size: [0.8, 0.5],
                        color: [0.0; 4],
                        layer: 0,
                        enabled: true,
                        action: None,
                        text: Some(UiText {
                            font: "interface".into(),
                            content: text.into(),
                            size: 20.0,
                            color: [1.0; 4],
                        }),
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    owner,
                    UiTextInput {
                        text: text.into(),
                        max_bytes: 64,
                        ..Default::default()
                    },
                )
                .unwrap();
            (scene, owner)
        };
        let (scene_explicit, owner_explicit) =
            multiline_scene(text, 160.0, UiTextInputLineType::SingleLine, None);
        let snapshot_default = extract_scene_ui(&scene_default, [200.0, 100.0], 4).unwrap();
        let snapshot_explicit = extract_scene_ui(&scene_explicit, [200.0, 100.0], 4).unwrap();
        assert_eq!(
            snapshot_default.elements[0]
                .text_input
                .as_ref()
                .unwrap()
                .line_type,
            UiTextInputLineType::SingleLine
        );
        assert_eq!(
            snapshot_default.elements[0]
                .text_input
                .as_ref()
                .unwrap()
                .line_type,
            snapshot_explicit.elements[0]
                .text_input
                .as_ref()
                .unwrap()
                .line_type
        );
        let runs_default =
            prepare_ui_text_at_cursor(&snapshot_default, |_| Some(&font), Some((owner_default, 3)))
                .unwrap();
        let runs_explicit = prepare_ui_text_at_cursor(
            &snapshot_explicit,
            |_| Some(&font),
            Some((owner_explicit, 3)),
        )
        .unwrap();
        let a = runs_default
            .iter()
            .find(|label| label.owner == owner_default)
            .unwrap();
        let b = runs_explicit
            .iter()
            .find(|label| label.owner == owner_explicit)
            .unwrap();
        assert!(a.run.editable_layout().is_none());
        assert_eq!(a.run.checkpoint(), b.run.checkpoint());
        assert_eq!(a.origin.map(f32::to_bits), b.origin.map(f32::to_bits));
        assert_eq!(a.line_count, b.line_count);
    }
}
