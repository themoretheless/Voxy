//! Rendered caret layout, bidi run mapping and logical click fallback.
use crate::UiElementSnapshot;

/// One visual row of a multiline editable field's caret/click layout, in
/// viewport pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct TextCaretLine {
    /// Source byte range `[start, end)` of the row's text (no hard `\n`).
    pub start: usize,
    pub end: usize,
    /// True when source byte `end` is a hard `\n` terminator.
    pub newline: bool,
    /// Viewport y of the row's caret top.
    pub top: f32,
    /// Row height used for click hit-testing (effective line height).
    pub height: f32,
    /// Viewport x of the row origin (`x = 0` on this row).
    pub origin_x: f32,
    /// Row pen advance in pixels.
    pub advance: f32,
    /// `(UTF-8 byte offset, viewport x)` candidates on this row, including
    /// both row ends. A wrapped boundary byte appears on both adjacent rows.
    pub boundaries: Vec<(usize, f32)>,
}

/// Viewport rectangles produced by [`TextCaretLayout::multiline_rects`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MultilineCaretRects {
    /// Caret rectangle (`[x, y, width, height]`), when the caret row is visible.
    pub caret: Option<[f32; 4]>,
    /// Selection rectangles in row order (at most one per visible row).
    pub selection: Vec<[f32; 4]>,
}

/// Rendered caret boundaries for one editable UI text field in viewport pixels.
///
/// A renderer that prepares the field's glyph run may publish this layout
/// before pointer input so clicks map to the same character boundaries as the
/// painted caret. Layouts are transient: `refresh` and `cancel` clear them.
/// Consumers without prepared metrics (direct `SceneUiRuntime` users or
/// fields whose font preparation fails) use the deterministic bidi-aware
/// logical fallback based on the field's geometry and text size.
///
/// For a horizontally scrolled editable field, boundaries cover the shaped
/// window around the current caret; clicks clamp to the nearest visible cluster
/// rather than a hidden prefix. RTL logical starts map to visual right edges
/// and RTL logical ends to visual left edges; mixed LTR/RTL runs contribute
/// per-run edges, so one logical offset can have two visual candidates at a
/// direction boundary.
///
/// A multiline editable field (`multi_line_submit`/`multi_line_newline`) puts
/// its rows in [`TextCaretLayout::lines`] and resolves clicks by both x and y
/// with [`TextCaretLayout::caret_byte_at`]; `boundaries` then holds the
/// flattened per-row candidates and [`TextCaretLayout::multiline_rects`]
/// gives hosts the caret/selection rectangles. Row geometry is a per-line
/// glyph-origin approximation for bidi/RTL rows (single-line layouts keep the
/// full bidi-aware mapping) and Home/End are per hard newline line, not per
/// wrapped row.
#[derive(Clone, Debug, PartialEq)]
pub struct TextCaretLayout {
    /// Viewport x of the text run origin (`element.rect[0] + alignment offset`).
    pub origin_x: f32,
    /// Rendered run advance in viewport pixels.
    pub advance: f32,
    /// Text clip rectangle `[x, y, width, height]` in viewport pixels.
    pub clip: [f32; 4],
    /// `(UTF-8 byte offset, viewport x)` logical caret candidates: shaped
    /// cluster starts, each visual bidi run's logical start/end edge, exact
    /// omitted-space edges, and the end of the current text. Non-boundary
    /// offsets are ignored.
    pub boundaries: Vec<(usize, f32)>,
    /// UTF-8 byte length of the text these metrics were prepared for.
    pub text_len: usize,
    /// Visual rows of a multiline editable field layout; empty for the legacy
    /// single-line layout (for which `boundaries` is used as before).
    pub lines: Vec<TextCaretLine>,
}

impl TextCaretLayout {
    /// Build exact caret boundaries from a prepared UI text run. Boundaries
    /// follow the shaped bidi runs: LTR cluster starts use visual left edges,
    /// RTL cluster starts use visual right edges, and each run contributes its
    /// logical start/end edge. Omitted whitespace (spaces have no placed
    /// glyph) contributes exact shaped pen edges, so clicks around RTL spaces
    /// agree with the drawn caret; direction boundaries may still expose two
    /// visual candidates, resolved by nearest-boundary/smaller-byte ties.
    /// LTR-only runs keep the legacy next-cluster mapping. Returns `None` when
    /// the glyph order does not match the text's bidi runs (for example LTR
    /// fallback-replacement shaping of RTL source). Checkpoint-restored runs
    /// without shaped pen spans fall back to the neighbour-edge approximation.
    #[must_use]
    pub fn from_prepared(label: &crate::PreparedUiText) -> Option<Self> {
        if let Some(lines) = Self::multiline_lines_from_prepared(label) {
            let advance = label.run.advance()[0];
            let boundaries = lines
                .iter()
                .flat_map(|line| line.boundaries.iter().copied())
                .collect::<Vec<_>>();
            if !advance.is_finite() || advance < 0.0 || boundaries.is_empty() {
                return None;
            }
            return Some(Self {
                origin_x: label.origin[0],
                advance,
                clip: label.clip,
                boundaries,
                text_len: label.visible_text.len(),
                lines,
            });
        }
        // Overflow-clipped labels expose only their visible prefix (and
        // optional ellipsis), so click/caret boundaries are constrained to the
        // rendered rows. For legacy and non-truncated labels this is exactly
        // `source.content`.
        let text = label.visible_text.as_str();
        let origin_x = label.origin[0];
        let advance = label.run.advance()[0];
        if !origin_x.is_finite() || !advance.is_finite() || advance < 0.0 {
            return None;
        }
        let boundaries = label
            .run
            .caret_click_boundaries(text)?
            .into_iter()
            .filter_map(|(byte, local_x)| {
                let boundary_x = origin_x + local_x;
                (byte <= text.len() && text.is_char_boundary(byte) && boundary_x.is_finite())
                    .then_some((byte, boundary_x))
            })
            .collect::<Vec<_>>();
        if boundaries.is_empty() {
            return None;
        }
        Some(Self {
            origin_x,
            advance,
            clip: label.clip,
            boundaries,
            text_len: text.len(),
            lines: Vec::new(),
        })
    }

    /// Builds viewport row geometry for a multiline editable run, or `None`
    /// for every legacy/static/single-line label.
    fn multiline_lines_from_prepared(label: &crate::PreparedUiText) -> Option<Vec<TextCaretLine>> {
        let editable = label.run.editable_layout()?;
        let text = label.visible_text.as_str();
        let origin_x = label.origin[0];
        let origin_y = label.origin[1];
        if !origin_x.is_finite()
            || !origin_y.is_finite()
            || !label.clip.iter().all(|value| value.is_finite())
            || editable.lines.is_empty()
            || editable
                .lines
                .last()
                .is_none_or(|line| line.end != text.len())
            || editable.lines.iter().any(|line| {
                line.start > line.end
                    || line.end > text.len()
                    || !text.is_char_boundary(line.start)
                    || !text.is_char_boundary(line.end)
                    || !line.top.is_finite()
                    || !line.height.is_finite()
                    || line.height <= 0.0
                    || !line.advance.is_finite()
                    || line.advance < 0.0
            })
        {
            return None;
        }
        let mut rows = Vec::with_capacity(editable.lines.len());
        for line in &editable.lines {
            let boundaries = line
                .boundaries
                .iter()
                .filter_map(|(byte, x)| {
                    (byte <= &text.len()
                        && text.is_char_boundary(*byte)
                        && x.is_finite()
                        && (origin_x + x).is_finite())
                    .then_some((*byte, origin_x + x))
                })
                .collect::<Vec<_>>();
            if boundaries.is_empty() {
                continue;
            }
            rows.push(TextCaretLine {
                start: line.start,
                end: line.end,
                newline: line.newline,
                top: origin_y + line.top,
                height: line.height,
                origin_x,
                advance: line.advance,
                boundaries,
            });
        }
        (!rows.is_empty()).then_some(rows)
    }

    /// Map a viewport point to the nearest valid visible UTF-8 boundary of a
    /// multiline layout. Single-line layouts ignore `y` and behave exactly
    /// like [`Self::caret_byte`].
    #[must_use]
    pub fn caret_byte_at(&self, x: f32, y: f32, text: &str) -> Option<usize> {
        if self.lines.is_empty() {
            return self.caret_byte(x, text);
        }
        self.caret_byte_multiline(x, y, text)
    }

    /// Map a viewport x to the nearest valid visible UTF-8 boundary, clamped
    /// to the text span and its clip rectangle. Candidate boundaries outside
    /// the clamped visible interval (with a small 0.5 px edge tolerance) are
    /// ignored so hidden off-clip prefixes never win a click. Returns `None`
    /// for stale/invalid metrics (for example after the field text changed
    /// length) or when no valid boundary is visible.
    #[must_use]
    pub fn caret_byte(&self, x: f32, text: &str) -> Option<usize> {
        if !self.lines.is_empty() {
            // No vertical coordinate was supplied: resolve against the first
            // row so existing x-only callers stay deterministic. Multiline
            // pointer code must use `caret_byte_at`.
            let first = &self.lines[0];
            return self.caret_byte_multiline(x, first.top + first.height * 0.5, text);
        }
        self.caret_byte_single(x, text)
    }

    fn caret_byte_single(&self, x: f32, text: &str) -> Option<usize> {
        if !x.is_finite()
            || self.text_len != text.len()
            || !self.origin_x.is_finite()
            || !self.advance.is_finite()
            || self.advance < 0.0
            || self.clip.iter().any(|value| !value.is_finite())
            || self.clip[2] < 0.0
            || self.clip[3] < 0.0
        {
            return None;
        }
        if text.is_empty() {
            return Some(0);
        }
        let clip_left = self.clip[0];
        let clip_right = clip_left + self.clip[2];
        let text_right = self.origin_x + self.advance;
        let visible_left = clip_left.max(self.origin_x);
        let visible_right = clip_right.min(text_right);
        let (visible_left, visible_right) = if visible_left <= visible_right {
            (visible_left, visible_right)
        } else {
            // A scroll/zoom transform can move the run outside the clip; still
            // clamp to the field's clip interval before choosing a boundary.
            (clip_left.min(clip_right), clip_left.max(clip_right))
        };
        let click = x.clamp(visible_left, visible_right);
        let mut best: Option<(f32, usize)> = None;
        for &(byte, boundary_x) in &self.boundaries {
            if byte > text.len() || !text.is_char_boundary(byte) || !boundary_x.is_finite() {
                continue;
            }
            if boundary_x < visible_left - CARET_VISIBLE_TOLERANCE
                || boundary_x > visible_right + CARET_VISIBLE_TOLERANCE
            {
                continue;
            }
            let distance = (boundary_x - click).abs();
            let replace = match best {
                None => true,
                Some((best_distance, best_byte)) => {
                    distance < best_distance || (distance == best_distance && byte < best_byte)
                }
            };
            if replace {
                best = Some((distance, byte));
            }
        }
        best.map(|(_, byte)| byte)
    }

    fn caret_byte_multiline(&self, x: f32, y: f32, text: &str) -> Option<usize> {
        if !x.is_finite()
            || !y.is_finite()
            || self.text_len != text.len()
            || !self.origin_x.is_finite()
            || !self.advance.is_finite()
            || self.advance < 0.0
            || self.clip.iter().any(|value| !value.is_finite())
            || self.clip[2] < 0.0
            || self.clip[3] < 0.0
        {
            return None;
        }
        if text.is_empty() {
            return Some(0);
        }
        let clip_top = self.clip[1];
        let clip_bottom = clip_top + self.clip[3];
        let click_y = y.clamp(clip_top, clip_bottom);
        // Pick the nearest row band (ties stay on the earlier row).
        let mut row = &self.lines[0];
        let mut best_distance = f32::INFINITY;
        for candidate in &self.lines {
            if !candidate.top.is_finite()
                || !candidate.height.is_finite()
                || candidate.height <= 0.0
                || !candidate.origin_x.is_finite()
                || !candidate.advance.is_finite()
            {
                continue;
            }
            let bottom = candidate.top + candidate.height;
            let distance = if click_y < candidate.top {
                candidate.top - click_y
            } else if click_y > bottom {
                click_y - bottom
            } else {
                0.0
            };
            if distance < best_distance {
                best_distance = distance;
                row = candidate;
            }
        }
        let clip_left = self.clip[0];
        let clip_right = clip_left + self.clip[2];
        let text_right = row.origin_x + row.advance;
        let visible_left = clip_left.max(row.origin_x);
        let visible_right = clip_right.min(text_right);
        let (visible_left, visible_right) = if visible_left <= visible_right {
            (visible_left, visible_right)
        } else {
            (clip_left.min(clip_right), clip_left.max(clip_right))
        };
        let click = x.clamp(visible_left, visible_right);
        let mut best: Option<(f32, usize)> = None;
        for &(byte, boundary_x) in &row.boundaries {
            if byte > text.len() || !text.is_char_boundary(byte) || !boundary_x.is_finite() {
                continue;
            }
            if boundary_x < visible_left - CARET_VISIBLE_TOLERANCE
                || boundary_x > visible_right + CARET_VISIBLE_TOLERANCE
            {
                continue;
            }
            let distance = (boundary_x - click).abs();
            let replace = match best {
                None => true,
                Some((best_distance, best_byte)) => {
                    distance < best_distance || (distance == best_distance && byte < best_byte)
                }
            };
            if replace {
                best = Some((distance, byte));
            }
        }
        best.map(|(_, byte)| byte)
    }

    /// Caret and selection rectangles for a multiline layout, in viewport
    /// pixels. `cursor` and `selection` are display-text byte offsets (as
    /// published by `SceneUiRuntime::focused_text_display_*`), and `font_size`
    /// is the effective prepared font size whose height hosts use for the
    /// single-line caret. Returns `None` for legacy single-line layouts.
    ///
    /// Wrapped rows clamp to the clip width; a selection that covers a hard
    /// newline extends to the clip right edge so blank lines stay visible.
    #[must_use]
    pub fn multiline_rects(
        &self,
        cursor: usize,
        selection: Option<(usize, usize)>,
        font_size: f32,
    ) -> Option<MultilineCaretRects> {
        if self.lines.is_empty() {
            return None;
        }
        let clip = self.clip;
        if !clip.iter().all(|value| value.is_finite())
            || clip[2] <= 0.0
            || clip[3] <= 0.0
            || !font_size.is_finite()
            || font_size <= 0.0
        {
            return None;
        }
        let clip_left = clip[0];
        let clip_right = clip[0] + clip[2];
        let clip_top = clip[1];
        let clip_bottom = clip[1] + clip[3];
        let boundary_x = |row: &TextCaretLine, byte: usize| -> Option<f32> {
            row.boundaries
                .iter()
                .find(|(at, _)| *at == byte)
                .or_else(|| {
                    row.boundaries
                        .iter()
                        .find(|(at, _)| *at >= byte && *at <= row.end)
                })
                .map(|(_, x)| *x)
                .or(Some(row.origin_x + row.advance))
        };
        let row_height = |row: &TextCaretLine| -> f32 {
            font_size
                .min(clip_bottom - row.top)
                .clamp(1.0, clip[3].max(1.0))
        };
        let row_visible = |row: &TextCaretLine| -> bool {
            row.top.is_finite()
                && row.height.is_finite()
                && row.height > 0.0
                && row.top < clip_bottom
                && row.top + row.height > clip_top
        };
        let mut rects = MultilineCaretRects::default();
        // The canonical caret row is the first row carrying a boundary for the
        // cursor byte: a wrapped boundary sits at the end of the previous row
        // and a hard-newline end before its `\n`; the byte after a newline
        // resolves to the next row's start.
        if let Some(row) = self
            .lines
            .iter()
            .find(|row| row_visible(row) && row.boundaries.iter().any(|(byte, _)| *byte == cursor))
            && let Some(x) = boundary_x(row, cursor)
        {
            let caret_x = x.min(clip_right - 2.0);
            if caret_x >= clip_left {
                rects.caret = Some([caret_x, row.top, 2.0, row_height(row)]);
            }
        }
        if let Some((start, end)) = selection {
            let (start, end) = if start <= end {
                (start, end)
            } else {
                (end, start)
            };
            for row in &self.lines {
                if !row_visible(row) {
                    continue;
                }
                let height = row_height(row);
                if row.newline && start <= row.end && end > row.end {
                    // The selection covers this row's hard newline: highlight
                    // from the first selected byte (clamped to the row) to the
                    // clip right edge so empty rows remain visible.
                    let from = start.max(row.start);
                    let Some(mut x0) = boundary_x(row, from) else {
                        continue;
                    };
                    x0 = x0.clamp(clip_left, clip_right);
                    let width = clip_right - x0;
                    if width > 0.0 {
                        rects.selection.push([x0, row.top, width, height]);
                    }
                    continue;
                }
                let from = start.max(row.start);
                let to = end.min(row.end);
                if from >= to {
                    continue;
                }
                let (Some(mut x0), Some(mut x1)) = (boundary_x(row, from), boundary_x(row, to))
                else {
                    continue;
                };
                x0 = x0.clamp(clip_left, clip_right);
                x1 = x1.clamp(clip_left, clip_right);
                if (x1 - x0).abs() > 0.0 {
                    rects
                        .selection
                        .push([x0.min(x1), row.top, (x1 - x0).abs(), height]);
                }
            }
        }
        Some(rects)
    }
}

/// Tolerance around the clamped visible text interval for boundaries that sit
/// exactly on a clip edge (float rounding or glyph overhang).
const CARET_VISIBLE_TOLERANCE: f32 = 0.5;

/// Estimated advance per Unicode scalar used by the logical click fallback
/// when no prepared glyph layout is published for the field (for example a
/// field whose font could not be prepared, or a direct runtime consumer).
const FALLBACK_TEXT_ADVANCE_EM: f32 = 0.55;
#[derive(Clone, Copy, Debug)]
struct FallbackCaretChar {
    byte: usize,
    left: f32,
    right: f32,
    run: usize,
    rtl: bool,
}

/// Deterministic bidi-aware fallback when no renderer published glyph
/// metrics (for example a field whose font preparation failed, or a direct
/// runtime consumer). It lays out the same visual bidi runs used for
/// shaping at a fixed 0.55 em advance per Unicode scalar, then applies the
/// run-edge mapping: LTR logical starts use visual left edges, RTL logical
/// starts use visual right edges, and each run contributes both logical
/// edges. Field rect, label span, alignment and clip are honored.
/// Multi-byte characters keep their real UTF-8 byte offsets. Kerning,
/// ligatures, real glyph advances and fallback fonts require prepared
/// metrics published through the runtime caret layout.
#[expect(
    clippy::too_many_lines,
    reason = "single-line and multiline logical fallback share one clip/geometry setup"
)]
pub(super) fn fallback_caret_byte(
    element: &UiElementSnapshot,
    text: &str,
    click: [f32; 2],
) -> Option<usize> {
    let clip = element.text_clip()?;
    let size = element
        .descriptor
        .text
        .as_ref()
        .map_or(16.0, |descriptor| descriptor.size);
    let character_spacing = element
        .text_spacing
        .map_or(0.0, |spacing| spacing.character_spacing);
    let advance_per_scalar =
        (size.clamp(1.0, 128.0) * FALLBACK_TEXT_ADVANCE_EM + character_spacing).max(0.0);
    let (span_start, span_width) = element.label_span();
    if text.is_empty() {
        return Some(0);
    }
    let multiline = element
        .text_input
        .as_ref()
        .is_some_and(|input| input.line_type.is_multiline());
    if multiline {
        return fallback_multiline_caret_byte(
            element,
            text,
            click,
            clip,
            size,
            advance_per_scalar,
            span_start,
            span_width,
        );
    }
    let click_x = click[0];
    let runs = voxy_text::bidi_visual_runs(text);
    if runs.is_empty() || runs.iter().map(|(range, _)| range.len()).sum::<usize>() != text.len() {
        return None;
    }
    let mut chars = Vec::with_capacity(text.chars().count());
    let mut x = 0.0;
    for (run_index, (range, rtl)) in runs.iter().enumerate() {
        let mut range_chars = text[range.clone()]
            .char_indices()
            .map(|(offset, _)| range.start + offset)
            .collect::<Vec<_>>();
        if *rtl {
            range_chars.reverse();
        }
        for byte in range_chars {
            let left = x;
            x += advance_per_scalar;
            chars.push(FallbackCaretChar {
                byte,
                left,
                right: x,
                run: run_index,
                rtl: *rtl,
            });
        }
    }
    let advance = x;
    let mut boundaries = Vec::with_capacity(chars.len() + runs.len() + 1);
    for ch in &chars {
        boundaries.push((ch.byte, if ch.rtl { ch.right } else { ch.left }));
    }
    for (run_index, (range, rtl)) in runs.iter().enumerate() {
        let Some(first) = chars.iter().position(|ch| ch.run == run_index) else {
            continue;
        };
        let last = chars.iter().rposition(|ch| ch.run == run_index)?;
        if *rtl {
            boundaries.push((range.start, chars[last].right));
            boundaries.push((range.end, chars[first].left));
        } else {
            boundaries.push((range.start, chars[first].left));
            boundaries.push((range.end, chars[last].right));
        }
    }
    let last_logical = chars.iter().max_by_key(|ch| ch.byte)?;
    boundaries.push((
        text.len(),
        if last_logical.rtl {
            last_logical.left
        } else {
            last_logical.right
        },
    ));
    boundaries.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    boundaries.dedup();
    let free = (span_width - advance).max(0.0);
    let align = match element.text_align {
        crate::UiTextAlign::Start => 0.0,
        crate::UiTextAlign::Center => free * 0.5,
        crate::UiTextAlign::End => free,
    };
    let origin_x = element.rect[0] + span_start + align;
    let layout = TextCaretLayout {
        origin_x,
        advance,
        clip,
        boundaries: boundaries
            .into_iter()
            .map(|(byte, local_x)| (byte, origin_x + local_x))
            .collect(),
        text_len: text.len(),
        lines: Vec::new(),
    };
    layout.caret_byte(click_x, text)
}

/// Fixed-advance fallback for multiline editable fields without prepared
/// glyph metrics: hard `\n` rows wrap at the clip width by whole scalars using
/// the same 0.55 em estimate, then the clicked row is resolved from `y` and
/// the boundary from `x`. This is an LTR approximation (real bidi/kerning and
/// fallback advances require prepared metrics published by a renderer).
#[expect(
    clippy::too_many_arguments,
    reason = "multiline fallback shares the measured clip, size, advance and alignment span"
)]
#[expect(
    clippy::too_many_lines,
    reason = "one fallback lays out hard rows, wraps, aligns and hit-tests them"
)]
fn fallback_multiline_caret_byte(
    element: &UiElementSnapshot,
    text: &str,
    click: [f32; 2],
    clip: [f32; 4],
    size: f32,
    advance_per_scalar: f32,
    span_start: f32,
    span_width: f32,
) -> Option<usize> {
    if !click[0].is_finite() || !click[1].is_finite() {
        return None;
    }
    let line_height = element.text_line_height_at(size);
    if !line_height.is_finite() || line_height <= 0.0 {
        return None;
    }
    let wrap_width = clip[2].max(1.0);
    let max_chars = if advance_per_scalar > 0.0 {
        (wrap_width / advance_per_scalar).floor().max(1.0) as usize
    } else {
        1
    };
    let mut rows: Vec<(usize, usize, bool, f32, Vec<(usize, f32)>)> = Vec::new();
    let mut hard_start = 0_usize;
    loop {
        let newline_at = text[hard_start..].find('\n').map(|at| hard_start + at);
        let hard_end = newline_at.unwrap_or(text.len());
        let has_newline = newline_at.is_some();
        let chars = text[hard_start..hard_end]
            .char_indices()
            .map(|(offset, _)| hard_start + offset)
            .chain(std::iter::once(hard_end))
            .collect::<Vec<_>>();
        let scalar_count = chars.len() - 1;
        if scalar_count == 0 {
            rows.push((
                hard_start,
                hard_end,
                has_newline,
                0.0,
                vec![(hard_start, 0.0)],
            ));
        } else {
            let mut start_index = 0_usize;
            while start_index < scalar_count {
                let end_index = (start_index + max_chars).min(scalar_count);
                let start = chars[start_index];
                let end = chars[end_index];
                let last_chunk = end_index == scalar_count;
                let boundaries = (start_index..=end_index)
                    .map(|index| {
                        (
                            chars[index],
                            (index - start_index) as f32 * advance_per_scalar,
                        )
                    })
                    .collect::<Vec<_>>();
                let advance = (end_index - start_index) as f32 * advance_per_scalar;
                rows.push((start, end, last_chunk && has_newline, advance, boundaries));
                start_index = end_index;
            }
        }
        match newline_at {
            Some(_) => hard_start = hard_end + 1,
            None => break,
        }
    }
    let advance = rows.iter().map(|row| row.3).fold(0.0_f32, f32::max);
    let free = (span_width - advance).max(0.0);
    let align = match element.text_align {
        crate::UiTextAlign::Start => 0.0,
        crate::UiTextAlign::Center => free * 0.5,
        crate::UiTextAlign::End => free,
    };
    let origin_x = element.rect[0] + span_start + align;
    let clip_top = clip[1];
    let clip_bottom = clip_top + clip[3];
    let click_y = click[1].clamp(clip_top, clip_bottom);
    let mut chosen = 0_usize;
    let mut best_distance = f32::INFINITY;
    for index in 0..rows.len() {
        let top = clip_top + index as f32 * line_height;
        let bottom = top + line_height;
        let distance = if click_y < top {
            top - click_y
        } else if click_y > bottom {
            click_y - bottom
        } else {
            0.0
        };
        if distance < best_distance {
            best_distance = distance;
            chosen = index;
        }
    }
    let (_, _, _, row_advance, boundaries) = &rows[chosen];
    let clip_left = clip[0];
    let clip_right = clip_left + clip[2];
    let visible_left = clip_left.max(origin_x);
    let visible_right = clip_right.min(origin_x + row_advance);
    let (visible_left, visible_right) = if visible_left <= visible_right {
        (visible_left, visible_right)
    } else {
        (clip_left.min(clip_right), clip_left.max(clip_right))
    };
    let target = click[0].clamp(visible_left, visible_right);
    let mut best: Option<(f32, usize)> = None;
    for &(byte, local_x) in boundaries {
        let boundary_x = origin_x + local_x;
        if boundary_x < visible_left - CARET_VISIBLE_TOLERANCE
            || boundary_x > visible_right + CARET_VISIBLE_TOLERANCE
        {
            continue;
        }
        let distance = (boundary_x - target).abs();
        let replace = match best {
            None => true,
            Some((best_distance, best_byte)) => {
                distance < best_distance || (distance == best_distance && byte < best_byte)
            }
        };
        if replace {
            best = Some((distance, byte));
        }
    }
    best.map(|(_, byte)| byte)
}
