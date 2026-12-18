//! Rendered caret layout, bidi run mapping and logical click fallback.
use crate::UiElementSnapshot;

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
        })
    }

    /// Map a viewport x to the nearest valid visible UTF-8 boundary, clamped
    /// to the text span and its clip rectangle. Candidate boundaries outside
    /// the clamped visible interval (with a small 0.5 px edge tolerance) are
    /// ignored so hidden off-clip prefixes never win a click. Returns `None`
    /// for stale/invalid metrics (for example after the field text changed
    /// length) or when no valid boundary is visible.
    #[must_use]
    pub fn caret_byte(&self, x: f32, text: &str) -> Option<usize> {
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
pub(super) fn fallback_caret_byte(
    element: &UiElementSnapshot,
    text: &str,
    click_x: f32,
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
    };
    layout.caret_byte(click_x, text)
}
