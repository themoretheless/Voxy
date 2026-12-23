mod checkpoint;
mod editable;
mod sized;
use crate::{
    FontLimits, GlyphAtlas, GlyphRegion, RasterFont, RunDirection, ShapeFont, ShapedGlyph,
    TextError,
};
pub use checkpoint::{
    EditableTextLayoutCheckpoint, EditableTextLineCheckpoint, PlacedGlyphCheckpoint,
    TextFontCheckpoint, TextLineMetricCheckpoint, TextRunCheckpoint,
};
pub use editable::{EditableLine, EditableParagraph, EditableTextLayout, EditableTextLine};
pub use sized::TextLineMetric;
use sized::{FontRun, measure_fallback, shape_fallback_groups};
use std::collections::{BTreeMap, btree_map::Entry};
use unicode_bidi::BidiInfo;
/// Logical line height used by wrapped paragraph layouts for `size` pixels:
/// `max(size * 1.2, 1.0)`. Hosts that place underline/strikethrough decorations
/// from glyph geometry use the same value to recover a line baseline.
#[must_use]
pub fn paragraph_line_height(size: f32) -> f32 {
    (size * 1.2).max(1.0)
}
/// Optional shaping spacing. [`TextSpacing::NONE`] is the legacy layout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextSpacing {
    /// Extra logical pixels added to every shaped glyph advance. Negative
    /// values tighten the pen; an effective glyph advance is clamped at zero
    /// so the pen never runs backwards.
    pub character_spacing: f32,
    /// Extra logical pixels added after each inter-word Unicode whitespace
    /// cluster (a maximal run of Unicode whitespace that has a non-whitespace
    /// character before and after it in the shaped line). Leading or trailing
    /// whitespace gets no extra advance; an effective advance is clamped at
    /// zero together with `character_spacing`, so the pen never runs backwards.
    pub word_spacing: f32,
    /// Multiplier applied to [`paragraph_line_height`] for paragraph lines.
    pub line_spacing: f32,
}
impl TextSpacing {
    /// Legacy layout: no extra character advance and a `1.0` line multiplier.
    pub const NONE: Self = Self {
        character_spacing: 0.0,
        word_spacing: 0.0,
        line_spacing: 1.0,
    };
    /// Effective paragraph line height for a font `size`.
    #[must_use]
    pub fn line_height(self, size: f32) -> f32 {
        paragraph_line_height(size) * self.line_spacing
    }
    fn validated(self) -> Result<Self, TextError> {
        if !self.character_spacing.is_finite()
            || !self.word_spacing.is_finite()
            || !self.line_spacing.is_finite()
            || self.line_spacing <= 0.0
        {
            return Err(TextError::InvalidSize);
        }
        Ok(self)
    }
}
impl Default for TextSpacing {
    fn default() -> Self {
        Self::NONE
    }
}
/// Effective horizontal advance for one shaped glyph after optional character
/// and word spacing. Identity spacing (including `0.0` word spacing for every
/// glyph) returns the exact legacy `f64` value; non-zero spacing is added and
/// clamped at zero so the pen stays monotonic. `word_gap` is true for the
/// glyph that ends an inter-word whitespace cluster, where `word_spacing` is
/// added once on top of any `character_spacing`.
fn spaced_advance_x(
    advance: f32,
    character_spacing: f32,
    word_spacing: f32,
    word_gap: bool,
) -> f64 {
    let extra = if word_gap { word_spacing } else { 0.0 };
    if character_spacing == 0.0 && extra == 0.0 {
        f64::from(advance)
    } else {
        (f64::from(advance) + f64::from(character_spacing) + f64::from(extra)).max(0.0)
    }
}
/// Source byte offsets of the glyph clusters that end an inter-word Unicode
/// whitespace run in `text`: the last character of each maximal whitespace
/// run that is preceded and followed by a non-whitespace character in the same
/// shaped line. `word_spacing` is added once after each such cluster, so a
/// run like two spaces gets one extra gap (not two), while leading and trailing
/// whitespace get none. Newlines are paragraph separators and never form a gap.
fn word_gap_clusters(text: &str) -> Vec<usize> {
    let mut gaps = Vec::new();
    let mut characters = text.char_indices().peekable();
    let mut seen_non_whitespace = false;
    while let Some((index, character)) = characters.next() {
        if character == '\n' || character == '\r' {
            seen_non_whitespace = false;
            continue;
        }
        if !character.is_whitespace() {
            seen_non_whitespace = true;
            continue;
        }
        let mut last = index;
        while let Some(&(next_index, next)) = characters.peek() {
            if !next.is_whitespace() || next == '\n' || next == '\r' {
                break;
            }
            characters.next();
            last = next_index;
        }
        // The whitespace run is inter-word only when a word precedes it and a
        // non-whitespace character follows it on the same shaped line.
        let followed = characters
            .peek()
            .is_some_and(|&(_, next)| !next.is_whitespace());
        if seen_non_whitespace && followed {
            gaps.push(last);
        }
    }
    gaps
}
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
    /// UTF-8 byte offset into the source text passed to the layout that shaped
    /// this glyph. Paragraph layouts map wrapped lines and collapsed
    /// whitespace back to the full source text, so this is always a source
    /// byte offset rather than a glyph index or a line-local offset.
    pub cluster: u32,
    /// Zero-based rendered line index inside the shaped block. Uniform
    /// single-size runs report `0` (their lines are recovered from glyph
    /// geometry as before); mixed-size layouts set the exact line each glyph
    /// was placed on, so decoration bands and line counts never have to guess
    /// baselines from ink geometry.
    pub line: u32,
}

/// Visual-order bidi runs for one single-line paragraph: source byte ranges
/// with their resolved RTL direction, in display order. Uses the same Unicode
/// bidi resolution as [`TextFont::prepare_bidi`].
#[must_use]
pub fn bidi_visual_runs(text: &str) -> Vec<(std::ops::Range<usize>, bool)> {
    if text.is_empty() {
        return Vec::new();
    }
    let bidi = BidiInfo::new(text, None);
    let Some(paragraph) = bidi.paragraphs.first() else {
        return Vec::new();
    };
    let (levels, ranges) = bidi.visual_runs(paragraph, paragraph.range.clone());
    ranges
        .into_iter()
        .map(|range| {
            let rtl = levels
                .get(range.start)
                .is_some_and(unicode_bidi::Level::is_rtl);
            (range, rtl)
        })
        .collect()
}
#[derive(Clone, Copy, Debug)]
struct CaretGroup {
    byte: usize,
    left: f32,
    right: f32,
    run: usize,
    rtl: bool,
}
/// Pen interval of one shaped glyph in visual order. Kept alongside placed
/// glyphs so caret and click mapping can resolve omitted-space boundaries and
/// run edges from actual shaped advances instead of approximating them from
/// neighbouring glyph origins.
#[derive(Clone, Copy, Debug)]
struct ShapedSpan {
    cluster: u32,
    start: f32,
    end: f32,
    placed: bool,
}
/// End byte of the source characters belonging to a shaped cluster, stopping
/// before omitted trailing whitespace (spaces have no placed glyph).
fn cluster_trailing_byte(text: &str, byte: usize, limit: usize) -> Option<usize> {
    let first = text.get(byte..)?.chars().next()?;
    let mut end = byte.checked_add(first.len_utf8())?;
    while end < limit {
        let next = text.get(end..)?.chars().next()?;
        if next.is_whitespace() {
            break;
        }
        end = end.checked_add(next.len_utf8())?;
    }
    Some(end.min(limit))
}

/// Map line-local byte offsets back to the full source `text` for the greedy
/// whitespace-splitting line builder shared by paragraph layouts. That builder
/// keeps every non-whitespace character in source order and collapses each
/// separator run to one ASCII space; whitespace maps to the first source byte
/// of its run so a collapsed space still points at its source separator.
fn line_source_offsets(text: &str, lines: &[String]) -> Vec<Vec<usize>> {
    let mut source = text.char_indices().peekable();
    let mut maps = Vec::with_capacity(lines.len());
    for line in lines {
        let mut map = vec![0_usize; line.len()];
        for (line_byte, character) in line.char_indices() {
            let source_byte = if character.is_whitespace() {
                source.peek().map_or(text.len(), |&(byte, _)| byte)
            } else {
                loop {
                    match source.peek().copied() {
                        Some((_, source_character)) if source_character.is_whitespace() => {
                            source.next();
                        }
                        Some((byte, source_character)) if source_character == character => {
                            source.next();
                            break byte;
                        }
                        Some((byte, _)) => break byte,
                        None => break text.len(),
                    }
                }
            };
            map[line_byte..line_byte + character.len_utf8()].fill(source_byte);
        }
        maps.push(map);
    }
    maps
}

/// Replaces line-local cluster offsets with full-source byte offsets before
/// the glyphs enter the shared font-run/atlas builder.
fn remap_line_clusters(shaped: &mut [ShapedGlyph], map: &[usize]) -> Result<(), TextError> {
    for glyph in shaped {
        let source = map
            .get(glyph.cluster as usize)
            .copied()
            .unwrap_or(glyph.cluster as usize);
        glyph.cluster = u32::try_from(source).map_err(|_| TextError::Capacity)?;
    }
    Ok(())
}
/// Remaps line-local whitespace-gap byte offsets through the same source map
/// used by [`remap_line_clusters`], so paragraph word spacing still matches
/// the full-source glyph clusters after remapping.
fn remap_word_gaps(gaps: Vec<usize>, map: &[usize]) -> Vec<usize> {
    gaps.into_iter()
        .map(|byte| map.get(byte).copied().unwrap_or(byte))
        .collect()
}
/// Choose canonical visual x per UTF-8 boundary and interpolate any boundary
/// that has no direct glyph/run edge (for example inside multiple spaces).
fn resolve_carets(
    text: &str,
    boundaries: &[usize],
    candidates: &BTreeMap<usize, Vec<f32>>,
    overrides: &BTreeMap<usize, f32>,
    runs: &[(std::ops::Range<usize>, bool)],
) -> Option<Vec<(usize, f32)>> {
    let mut resolved: Vec<Option<f32>> = boundaries
        .iter()
        .map(|byte| {
            if let Some(x) = overrides.get(byte) {
                return Some(*x);
            }
            let xs = candidates.get(byte)?.iter().copied();
            if *byte >= text.len() {
                xs.reduce(f32::min)
            } else {
                let rtl = runs
                    .iter()
                    .find(|(range, _)| range.contains(byte))
                    .is_some_and(|(_, rtl)| *rtl);
                if rtl {
                    xs.reduce(f32::max)
                } else {
                    xs.reduce(f32::min)
                }
            }
        })
        .collect();
    let mut index = 0;
    while index < resolved.len() {
        if resolved[index].is_some() {
            index += 1;
            continue;
        }
        let previous = (0..index).rev().find(|&at| resolved[at].is_some());
        let next = (index..resolved.len()).find(|&at| resolved[at].is_some());
        let x = match (previous, next) {
            (Some(previous), Some(next)) => {
                let from = resolved[previous]?;
                let to = resolved[next]?;
                let t = (index - previous) as f32 / (next - previous) as f32;
                from + (to - from) * t
            }
            (Some(previous), None) => resolved[previous]?,
            (None, Some(next)) => resolved[next]?,
            (None, None) => return None,
        };
        resolved[index] = Some(x);
        index += 1;
    }
    Some(
        boundaries
            .iter()
            .copied()
            .zip(resolved)
            .map(|(byte, x)| (byte, x.expect("resolved caret x")))
            .collect(),
    )
}
/// Immutable prepared directional run. Independent from font/scene/device owners.
#[derive(Debug)]
pub struct TextRun {
    atlas: GlyphAtlas,
    glyphs: Vec<PlacedGlyph>,
    advance: [f32; 2],
    spans: Vec<ShapedSpan>,
    lines: Vec<TextLineMetric>,
    /// Row geometry of a multiline editable field layout; `None` for every
    /// other run (legacy runs keep the exact old representation).
    editable: Option<Box<EditableTextLayout>>,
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
    /// Per-line metrics for a mixed-size run; empty for every single-size run
    /// (the legacy geometry heuristics apply there unchanged).
    #[must_use]
    pub fn lines(&self) -> &[TextLineMetric] {
        &self.lines
    }

    /// Row geometry when this run was produced by
    /// [`TextFont::prepare_editable_multiline_with_spacing`]. Legacy labels,
    /// paragraphs and single-line editable runs return `None`.
    #[must_use]
    pub fn editable_layout(&self) -> Option<&EditableTextLayout> {
        self.editable.as_deref()
    }

    /// Logical caret boundaries in visual x (relative to the shaping baseline)
    /// for `text`. Boundaries include each shaped cluster's logical start and
    /// each visual run's logical start/end, so RTL logical start maps to the
    /// visual right edge and RTL logical end to the visual left edge; mixed
    /// LTR/RTL runs keep per-run edges. Returns `None` when glyph clusters do
    /// not match the text's bidi runs (for example LTR fallback-replacement
    /// shaping of RTL source) or when metrics are non-finite/out of bounds.
    /// This is the established placed-glyph/run-edge mapping; omitted spaces
    /// have no boundary here. `TextCaretLayout` clicks use
    /// [`Self::caret_click_boundaries`], which also includes exact omitted-space
    /// pen edges while preserving LTR semantics.
    #[must_use]
    pub fn caret_boundaries(&self, text: &str) -> Option<Vec<(usize, f32)>> {
        if text.is_empty() {
            return self.glyphs.is_empty().then_some(vec![(0, 0.0)]);
        }
        let (groups, runs) = self.caret_edges(text)?;
        let mut boundaries = Vec::with_capacity(groups.len() + runs.len() + 1);
        for group in &groups {
            boundaries.push((group.byte, if group.rtl { group.right } else { group.left }));
        }
        for (index, (range, rtl)) in runs.iter().enumerate() {
            let Some(first) = groups.iter().position(|group| group.run == index) else {
                continue;
            };
            let last = groups.iter().rposition(|group| group.run == index)?;
            if *rtl {
                boundaries.push((range.start, groups[last].right));
                boundaries.push((range.end, groups[first].left));
            } else {
                boundaries.push((range.start, groups[first].left));
                boundaries.push((range.end, groups[last].right));
            }
        }
        let last_logical = groups.iter().max_by_key(|group| group.byte)?;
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
        Some(boundaries)
    }

    /// Visual caret positions for every UTF-8 character boundary in `text`.
    ///
    /// LTR-only runs preserve the legacy next-cluster/advance mapping exactly.
    /// RTL/mixed runs use bidi run edges and cluster trailing edges so omitted
    /// spaces and other unshaped source characters still have caret positions.
    /// Omitted whitespace uses the exact shaped pen interval when it is
    /// available (so space ends before RTL clusters use the true edge);
    /// checkpoints or unshaped gaps fall back to the neighbouring-edge model,
    /// and remaining boundaries are interpolated between their nearest resolved
    /// logical neighbours. Returns `None` when the run cannot be mapped to the
    /// text (mismatched fallback shaping, newlines, or empty shaped input).
    #[must_use]
    pub fn caret_positions(&self, text: &str) -> Option<Vec<(usize, f32)>> {
        let boundaries: Vec<usize> = text
            .char_indices()
            .map(|(index, _)| index)
            .chain(std::iter::once(text.len()))
            .collect();
        if text.is_empty() {
            return self.glyphs.is_empty().then_some(vec![(0, 0.0)]);
        }
        let runs = bidi_visual_runs(text);
        if !runs.iter().any(|(_, rtl)| *rtl) {
            return Some(
                boundaries
                    .into_iter()
                    .map(|byte| (byte, self.legacy_caret_x(byte)))
                    .collect(),
            );
        }
        let (groups, runs) = self.caret_edges(text)?;
        let (candidates, overrides) = self.caret_candidates(text, &groups, &runs);
        resolve_carets(text, &boundaries, &candidates, &overrides, &runs)
    }

    /// Clickable caret boundaries consistent with the exact omitted-space
    /// positions from [`Self::caret_positions`], while preserving the
    /// established LTR click semantics.
    ///
    /// LTR-only runs keep [`Self::caret_boundaries`] unchanged. For RTL/mixed
    /// runs, glyph/run edges and omitted-whitespace boundaries are derived
    /// from the shaped pen spans: dropped spaces contribute their exact pen
    /// starts/ends, RTL leading edges and run starts stop at the first
    /// following space instead of the next placed glyph, and LTR run ends use
    /// the trailing space edge. Direction boundaries retain both visual
    /// candidates (sorted by byte then x) so nearest-boundary and
    /// smaller-byte tie rules keep prior mixed behavior where it was correct.
    /// Boundaries still absent (for example inside a ligature) use the
    /// canonical interpolation from [`Self::caret_positions`]. Returns `None`
    /// under the same mismatched-shaping/newline guards as
    /// [`Self::caret_boundaries`]. Checkpoint-restored runs without pen spans
    /// fall back to the documented neighbour-edge approximation.
    #[must_use]
    pub fn caret_click_boundaries(&self, text: &str) -> Option<Vec<(usize, f32)>> {
        let base = self.caret_boundaries(text)?;
        let runs = bidi_visual_runs(text);
        if !runs.iter().any(|(_, rtl)| *rtl) {
            return Some(base);
        }
        let (groups, runs) = self.caret_edges(text)?;
        let exact_right = self.exact_group_rights(&groups);
        let overrides = self.space_overrides(text, &runs);
        let mut candidates: BTreeMap<usize, Vec<f32>> = BTreeMap::new();
        {
            let mut add = |byte: usize, x: f32| {
                if x.is_finite() {
                    candidates.entry(byte).or_default().push(x);
                }
            };
            for (index, group) in groups.iter().enumerate() {
                add(
                    group.byte,
                    if group.rtl {
                        exact_right[index]
                    } else {
                        group.left
                    },
                );
            }
            let mut logical: Vec<(usize, &CaretGroup)> = groups.iter().enumerate().collect();
            logical.sort_by_key(|(_, group)| group.byte);
            for (position, (index, group)) in logical.iter().enumerate() {
                let limit = logical
                    .get(position + 1)
                    .map_or(text.len(), |(_, next)| next.byte);
                let Some(trailing) = cluster_trailing_byte(text, group.byte, limit) else {
                    continue;
                };
                add(
                    trailing,
                    if group.rtl {
                        group.left
                    } else {
                        exact_right[*index]
                    },
                );
            }
            for (byte, x) in self.exact_run_edges(&groups, &runs, &exact_right) {
                add(byte, x);
            }
            for (&byte, &x) in &overrides {
                add(byte, x);
            }
        }
        let all_boundaries: Vec<usize> = text
            .char_indices()
            .map(|(byte, _)| byte)
            .chain(std::iter::once(text.len()))
            .collect();
        let canonical = resolve_carets(text, &all_boundaries, &candidates, &overrides, &runs)?;
        for (byte, x) in canonical {
            if !candidates.contains_key(&byte) && x.is_finite() {
                candidates.entry(byte).or_default().push(x);
            }
        }
        let mut boundaries: Vec<(usize, f32)> = candidates
            .into_iter()
            .flat_map(|(byte, xs)| xs.into_iter().map(move |x| (byte, x)))
            .collect();
        boundaries.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
        boundaries.dedup();
        Some(boundaries)
    }

    /// Exact right edge of each placed cluster in visual order, stopping at an
    /// omitted space after the cluster when present. Falls back to the
    /// neighbour-origin edge for checkpoint-restored runs without pen spans.
    fn exact_group_rights(&self, groups: &[CaretGroup]) -> Vec<f32> {
        let advance = self.advance[0];
        groups
            .iter()
            .enumerate()
            .map(|(index, group)| {
                let fallback = group.right;
                let Some(last) = self
                    .spans
                    .iter()
                    .rposition(|span| span.placed && span.cluster as usize == group.byte)
                else {
                    return fallback;
                };
                let right = match self.spans.get(last + 1) {
                    Some(next) if !next.placed => next.start,
                    Some(_) => groups.get(index + 1).map_or(advance, |next| next.left),
                    None => advance,
                };
                if right.is_finite() {
                    right.max(group.left)
                } else {
                    fallback
                }
            })
            .collect()
    }

    fn exact_run_edges(
        &self,
        groups: &[CaretGroup],
        runs: &[(std::ops::Range<usize>, bool)],
        exact_right: &[f32],
    ) -> Vec<(usize, f32)> {
        let advance = self.advance[0];
        let mut edges = Vec::new();
        for (run, (range, rtl)) in runs.iter().enumerate() {
            let items: Vec<&ShapedSpan> = self
                .spans
                .iter()
                .filter(|span| range.contains(&(span.cluster as usize)))
                .collect();
            let (left, right) = if let (Some(first), Some(last)) = (items.first(), items.last()) {
                let left = if first.placed {
                    groups
                        .iter()
                        .find(|group| group.byte == first.cluster as usize && group.run == run)
                        .map_or(first.start, |group| group.left)
                } else {
                    first.start
                };
                let right = if last.placed {
                    groups
                        .iter()
                        .position(|group| group.byte == last.cluster as usize)
                        .map_or(advance, |index| exact_right[index])
                } else {
                    last.end
                };
                (left, right)
            } else {
                let first = groups.iter().find(|group| group.run == run);
                let last = groups
                    .iter()
                    .enumerate()
                    .rfind(|(_, group)| group.run == run);
                match (first, last) {
                    (Some(first), Some((index, _))) => (first.left, exact_right[index]),
                    _ => continue,
                }
            };
            if !left.is_finite() || !right.is_finite() {
                continue;
            }
            if *rtl {
                edges.push((range.start, right));
                edges.push((range.end, left));
            } else {
                edges.push((range.start, left));
                edges.push((range.end, right));
            }
        }
        edges
    }

    fn space_overrides(
        &self,
        text: &str,
        runs: &[(std::ops::Range<usize>, bool)],
    ) -> BTreeMap<usize, f32> {
        let mut overrides = BTreeMap::new();
        for span in &self.spans {
            if span.placed {
                continue;
            }
            let byte = span.cluster as usize;
            if byte >= text.len()
                || !text.is_char_boundary(byte)
                || !span.start.is_finite()
                || !span.end.is_finite()
            {
                continue;
            }
            let Some(character) = text.get(byte..).and_then(|tail| tail.chars().next()) else {
                continue;
            };
            if !character.is_whitespace() {
                continue;
            }
            let end = byte + character.len_utf8();
            let rtl = runs
                .iter()
                .find(|(range, _)| range.contains(&byte))
                .is_some_and(|(_, rtl)| *rtl);
            let (before, after) = if rtl {
                (span.end, span.start)
            } else {
                (span.start, span.end)
            };
            overrides.entry(byte).or_insert(before);
            overrides.entry(end).or_insert(after);
        }
        overrides
    }

    fn caret_candidates(
        &self,
        text: &str,
        groups: &[CaretGroup],
        runs: &[(std::ops::Range<usize>, bool)],
    ) -> (BTreeMap<usize, Vec<f32>>, BTreeMap<usize, f32>) {
        let mut candidates: BTreeMap<usize, Vec<f32>> = BTreeMap::new();
        let mut add = |byte: usize, x: f32| {
            if x.is_finite() {
                candidates.entry(byte).or_default().push(x);
            }
        };
        for group in groups {
            add(group.byte, if group.rtl { group.right } else { group.left });
        }
        for (index, (range, rtl)) in runs.iter().enumerate() {
            let Some(first) = groups.iter().position(|group| group.run == index) else {
                continue;
            };
            let Some(last) = groups.iter().rposition(|group| group.run == index) else {
                continue;
            };
            if *rtl {
                add(range.start, groups[last].right);
                add(range.end, groups[first].left);
            } else {
                add(range.start, groups[first].left);
                add(range.end, groups[last].right);
            }
        }
        if let Some(last_logical) = groups.iter().max_by_key(|group| group.byte) {
            add(
                text.len(),
                if last_logical.rtl {
                    last_logical.left
                } else {
                    last_logical.right
                },
            );
        }
        // Trailing cluster edges cover omitted spaces and other unshaped
        // source characters immediately after a shaped cluster.
        let mut logical: Vec<&CaretGroup> = groups.iter().collect();
        logical.sort_by_key(|group| group.byte);
        for (index, group) in logical.iter().enumerate() {
            let limit = logical.get(index + 1).map_or(text.len(), |next| next.byte);
            let Some(trailing) = cluster_trailing_byte(text, group.byte, limit) else {
                continue;
            };
            add(trailing, if group.rtl { group.left } else { group.right });
        }
        (candidates, self.space_overrides(text, runs))
    }

    /// Visual caret x for one UTF-8 character boundary. Returns `None` for a
    /// non-boundary cursor or when the run cannot be mapped to the text.
    #[must_use]
    pub fn caret_x(&self, text: &str, cursor: usize) -> Option<f32> {
        if cursor > text.len() || !text.is_char_boundary(cursor) {
            return None;
        }
        if !bidi_visual_runs(text).iter().any(|(_, rtl)| *rtl) {
            return Some(self.legacy_caret_x(cursor));
        }
        self.caret_positions(text)?
            .into_iter()
            .find(|(byte, _)| *byte == cursor)
            .map(|(_, x)| x)
    }

    fn legacy_caret_x(&self, cursor: usize) -> f32 {
        self.glyphs
            .iter()
            .find(|glyph| glyph.cluster as usize >= cursor)
            .map_or(self.advance[0], |glyph| glyph.origin[0])
    }

    fn caret_edges(
        &self,
        text: &str,
    ) -> Option<(Vec<CaretGroup>, Vec<(std::ops::Range<usize>, bool)>)> {
        if text.contains(['\n', '\r']) {
            return None;
        }
        let advance = self.advance[0];
        if !advance.is_finite() || advance < 0.0 {
            return None;
        }
        let runs = bidi_visual_runs(text);
        if runs.is_empty() {
            return None;
        }
        let mut groups = self.caret_groups(text, &runs)?;
        for index in 0..groups.len() {
            let right = groups.get(index + 1).map_or(advance, |next| next.left);
            let group = &mut groups[index];
            group.right = right.max(group.left);
        }
        Some((groups, runs))
    }

    fn caret_groups(
        &self,
        text: &str,
        runs: &[(std::ops::Range<usize>, bool)],
    ) -> Option<Vec<CaretGroup>> {
        let mut groups: Vec<CaretGroup> = Vec::new();
        for glyph in &self.glyphs {
            let byte = glyph.cluster as usize;
            let origin = glyph.origin[0];
            if byte > text.len() || !text.is_char_boundary(byte) || !origin.is_finite() {
                return None;
            }
            if let Some(last) = groups.last_mut()
                && last.byte == byte
            {
                last.left = last.left.min(origin);
                continue;
            }
            if let Some(last) = groups.last()
                && origin < last.left
            {
                return None;
            }
            let run = runs.iter().position(|(range, _)| range.contains(&byte))?;
            let rtl = runs[run].1;
            if let Some(last) = groups.last() {
                if run < last.run {
                    return None;
                }
                if run == last.run
                    && (if rtl {
                        byte >= last.byte
                    } else {
                        byte <= last.byte
                    })
                {
                    return None;
                }
            }
            groups.push(CaretGroup {
                byte,
                left: origin,
                right: 0.0,
                run,
                rtl,
            });
        }
        (!groups.is_empty()).then_some(groups)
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
        self.prepare_with_spacing(text, baseline, options, TextSpacing::NONE)
    }

    /// Prepares a single-direction run with optional character spacing.
    /// # Errors
    /// Rejects invalid spacing in addition to shaping/raster bounds.
    pub fn prepare_with_spacing(
        &self,
        text: &str,
        baseline: [f32; 2],
        options: RunOptions,
        spacing: TextSpacing,
    ) -> Result<TextRun, TextError> {
        spacing.validated()?;
        let shaped = self.shaper.shape(
            text,
            options.size,
            options.direction,
            options.max_text_bytes,
            options.max_glyphs,
        )?;
        let word_gaps = word_gap_clusters(text);
        self.prepare_font_runs(
            vec![FontRun::uniform(
                0,
                shaped,
                baseline,
                word_gaps,
                options.size,
            )],
            &[self],
            options,
            spacing,
            Vec::new(),
        )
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
        self.prepare_bidi_with_spacing(text, baseline, options, max_runs, TextSpacing::NONE)
    }

    /// [`Self::prepare_bidi`] with optional character spacing.
    /// # Errors
    /// Rejects invalid spacing and the same budgets as `prepare_bidi`.
    pub fn prepare_bidi_with_spacing(
        &self,
        text: &str,
        baseline: [f32; 2],
        options: RunOptions,
        max_runs: usize,
        spacing: TextSpacing,
    ) -> Result<TextRun, TextError> {
        spacing.validated()?;
        let shaped = self.shape_bidi(text, options, max_runs)?;
        let word_gaps = word_gap_clusters(text);
        self.prepare_font_runs(
            vec![FontRun::uniform(
                0,
                shaped,
                baseline,
                word_gaps,
                options.size,
            )],
            &[self],
            options,
            spacing,
            Vec::new(),
        )
    }

    /// Lays out explicit paragraphs and greedy word wrapping into one atlas.
    /// Every placed glyph's `cluster` is a UTF-8 byte offset into the full
    /// source `text`; wrapped lines are mapped back to their source positions
    /// and whitespace collapsed by word splitting maps to its source run start.
    /// This is a drawable layout, not an editable caret model. A single word
    /// wider than `max_width` is allowed to overflow rather than being split
    /// mid-word.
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
        self.prepare_paragraph_with_spacing(
            text,
            baseline,
            options,
            max_width,
            max_lines,
            TextSpacing::NONE,
        )
    }

    /// [`Self::prepare_paragraph`] with optional character and line spacing.
    /// `line_spacing` multiplies [`paragraph_line_height`] between wrapped or
    /// explicit lines; `character_spacing` extends every glyph advance and the
    /// width measured for wrapping.
    /// # Errors
    /// Rejects invalid spacing and the same budgets as `prepare_paragraph`.
    pub fn prepare_paragraph_with_spacing(
        &self,
        text: &str,
        baseline: [f32; 2],
        options: RunOptions,
        max_width: f32,
        max_lines: usize,
        spacing: TextSpacing,
    ) -> Result<TextRun, TextError> {
        spacing.validated()?;
        if !max_width.is_finite() || max_width <= 0.0 || max_lines == 0 {
            return Err(TextError::InvalidSize);
        }
        if text.len() > options.max_text_bytes {
            return Err(TextError::Capacity);
        }
        if text.contains('\r') {
            return Err(TextError::InvalidSize);
        }
        let line_height = spacing.line_height(options.size);
        let mut lines = Vec::new();
        for paragraph in text.split('\n') {
            let mut line = String::new();
            for word in paragraph.split_whitespace() {
                let candidate = if line.is_empty() {
                    word.to_owned()
                } else {
                    format!("{line} {word}")
                };
                if self.measure_bidi(&candidate, options, spacing)? <= max_width || line.is_empty()
                {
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
        let source_maps = line_source_offsets(text, &lines);
        let mut runs = Vec::with_capacity(lines.len());
        for (index, line) in lines.into_iter().enumerate() {
            let word_gaps = remap_word_gaps(word_gap_clusters(&line), &source_maps[index]);
            let mut shaped = self.shape_bidi(&line, options, 16)?;
            remap_line_clusters(&mut shaped, &source_maps[index])?;
            let y = baseline[1] + index as f32 * line_height;
            runs.push(FontRun::uniform(
                0,
                shaped,
                [baseline[0], y],
                word_gaps,
                options.size,
            ));
        }
        self.prepare_font_runs(runs, &[self], options, spacing, Vec::new())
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
        for range in ranges {
            // `levels` is indexed by source byte, not by visual run; read the
            // resolved level at the run's start so mixed LTR/RTL runs shape in
            // their own direction.
            let level = levels[range.start];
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

    fn measure_bidi(
        &self,
        text: &str,
        options: RunOptions,
        spacing: TextSpacing,
    ) -> Result<f32, TextError> {
        let shaped = self.shape_bidi(text, options, 16)?;
        let word_gaps = word_gap_clusters(text);
        let width: f64 = shaped
            .iter()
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
        self.prepare_fallback_with_spacing(
            text,
            baseline,
            options,
            fallbacks,
            max_runs,
            TextSpacing::NONE,
        )
    }

    /// [`Self::prepare_fallback`] with optional character spacing.
    /// # Errors
    /// Rejects invalid spacing and the same budgets as `prepare_fallback`.
    pub fn prepare_fallback_with_spacing(
        &self,
        text: &str,
        baseline: [f32; 2],
        options: RunOptions,
        fallbacks: &[&TextFont],
        max_runs: usize,
        spacing: TextSpacing,
    ) -> Result<TextRun, TextError> {
        spacing.validated()?;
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
        let groups = shape_fallback_groups(text, &fonts, options, max_runs)?;
        let word_gaps = word_gap_clusters(text);
        let runs = groups
            .into_iter()
            .map(|(font_index, shaped)| {
                FontRun::uniform(
                    font_index,
                    shaped,
                    baseline,
                    word_gaps.clone(),
                    options.size,
                )
            })
            .collect();
        self.prepare_font_runs(runs, &fonts, options, spacing, Vec::new())
    }

    /// Lays out LTR paragraphs while choosing a fallback face per character.
    /// RTL text must use [`Self::prepare_paragraph`] on a single covering face.
    /// Like [`Self::prepare_paragraph`], every placed glyph's `cluster` is a
    /// UTF-8 byte offset into the full source `text`.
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
        self.prepare_paragraph_fallback_with_spacing(
            text,
            baseline,
            options,
            fallbacks,
            max_width,
            max_lines,
            TextSpacing::NONE,
        )
    }

    /// [`Self::prepare_paragraph_fallback`] with optional character and line spacing.
    /// # Errors
    /// Rejects invalid spacing and the same budgets as `prepare_paragraph_fallback`.
    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors prepare_paragraph_fallback plus the optional shaping spacing"
    )]
    pub fn prepare_paragraph_fallback_with_spacing(
        &self,
        text: &str,
        baseline: [f32; 2],
        options: RunOptions,
        fallbacks: &[&TextFont],
        max_width: f32,
        max_lines: usize,
        spacing: TextSpacing,
    ) -> Result<TextRun, TextError> {
        spacing.validated()?;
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
        let line_height = spacing.line_height(options.size);
        let mut lines = Vec::new();
        for paragraph in text.split('\n') {
            let mut line = String::new();
            for word in paragraph.split_whitespace() {
                let candidate = if line.is_empty() {
                    word.to_owned()
                } else {
                    format!("{line} {word}")
                };
                if measure_fallback(&candidate, &fonts, options, spacing)? <= max_width
                    || line.is_empty()
                {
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
        let source_maps = line_source_offsets(text, &lines);
        let mut runs = Vec::new();
        for (index, line) in lines.into_iter().enumerate() {
            let word_gaps = remap_word_gaps(word_gap_clusters(&line), &source_maps[index]);
            let y = baseline[1] + index as f32 * line_height;
            for (font_index, mut shaped) in shape_fallback_groups(&line, &fonts, options, 64)? {
                remap_line_clusters(&mut shaped, &source_maps[index])?;
                runs.push(FontRun::uniform(
                    font_index,
                    shaped,
                    [baseline[0], y],
                    word_gaps.clone(),
                    options.size,
                ));
            }
        }
        self.prepare_font_runs(runs, &fonts, options, spacing, Vec::new())
    }

    fn prepare_font_runs(
        &self,
        runs: Vec<FontRun>,
        fonts: &[&TextFont],
        options: RunOptions,
        spacing: TextSpacing,
        lines: Vec<TextLineMetric>,
    ) -> Result<TextRun, TextError> {
        let mut atlas = GlyphAtlas::new(
            options.atlas_size[0],
            options.atlas_size[1],
            options.max_atlas_pixels,
            options.max_glyphs,
        )?;
        let mut glyphs = Vec::new();
        let mut spans = Vec::new();
        let mut cache = BTreeMap::new();
        let mut total = 0_usize;
        let mut max_advance = [0.0_f64; 2];
        let mut previous_baseline = None;
        let mut pen = [0.0_f64; 2];
        for FontRun {
            font_index,
            glyphs: shaped,
            baseline,
            word_gaps,
            size,
            line,
        } in runs
        {
            if baseline.iter().any(|value| !value.is_finite()) {
                return Err(TextError::InvalidSize);
            }
            let font = fonts.get(font_index).ok_or(TextError::InvalidFont)?;
            // Font changes preserve the pen. A new line gets a fresh origin.
            if previous_baseline != Some(baseline.map(f32::to_bits)) {
                pen = [0.0; 2];
                previous_baseline = Some(baseline.map(f32::to_bits));
            }
            for item in shaped {
                if total >= options.max_glyphs {
                    return Err(TextError::Capacity);
                }
                total += 1;
                // A glyph's bitmap depends on both the face and the size, so
                // the same glyph ID at two `<size>` values is two atlas entries.
                let cached = match cache.entry((font_index, item.id, size.to_bits())) {
                    Entry::Occupied(entry) => *entry.get(),
                    Entry::Vacant(entry) => {
                        let bitmap = font.raster.rasterize_indexed(item.id, size)?;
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
                let pen_start = pen[0];
                let origin = placement(baseline, pen, item.offset, cached.bearing, cached.height)?;
                let span_start = pen_start as f32;
                let word_gap = word_gaps.binary_search(&(item.cluster as usize)).is_ok();
                let x_advance = spaced_advance_x(
                    item.advance[0],
                    spacing.character_spacing,
                    spacing.word_spacing,
                    word_gap,
                );
                let span_end = (pen_start + x_advance) as f32;
                if span_start.is_finite() && span_end.is_finite() {
                    spans.push(ShapedSpan {
                        cluster: item.cluster,
                        start: span_start,
                        end: span_end,
                        placed: cached.region.is_some(),
                    });
                }
                if let Some(region) = cached.region {
                    glyphs.push(PlacedGlyph {
                        region,
                        origin,
                        cluster: item.cluster,
                        line,
                    });
                }
                pen[0] += x_advance;
                pen[1] += f64::from(item.advance[1]);
            }
            max_advance[0] = max_advance[0].max(pen[0]);
            max_advance[1] = max_advance[1].max(pen[1]);
        }
        Ok(TextRun {
            atlas,
            glyphs,
            advance: finite_pixels(max_advance)?,
            spans,
            lines,
            editable: None,
        })
    }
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
    fn editable_fonts() -> (TextFont, TextFont, RunOptions) {
        let limits = FontLimits {
            max_font_bytes: 4 * 1024 * 1024,
            max_glyph_pixels: 256 * 256,
            max_size: 128.,
        };
        (
            TextFont::parse(
                include_bytes!("../../../examples/reference-3d-action/fonts/axis.ttf"),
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

    #[test]
    fn fallback_faces_continue_the_line_instead_of_restarting_the_pen() {
        let (axis, hack, options) = editable_fonts();
        let baseline = [0., 22.];
        let value = "AЖB";
        assert!(!axis.has_glyph('Ж') && hack.has_glyph('Ж'));
        let expected: f32 = [(&axis, "A"), (&hack, "Ж"), (&axis, "B")]
            .into_iter()
            .map(|(font, text)| font.prepare(text, baseline, options).unwrap().advance()[0])
            .sum();
        for run in [
            axis.prepare_fallback(value, baseline, options, &[&hack], 4)
                .unwrap(),
            axis.prepare_paragraph_fallback(value, baseline, options, &[&hack], 256., 3)
                .unwrap(),
        ] {
            assert!(
                (run.advance()[0] - expected).abs() < 0.001,
                "{} against {expected}",
                run.advance()[0]
            );
            assert_eq!(
                run.glyphs().iter().map(|g| g.cluster).collect::<Vec<_>>(),
                [0, 1, 3]
            );
            assert!(
                run.glyphs()
                    .windows(2)
                    .all(|pair| pair[0].origin[0] < pair[1].origin[0])
            );
        }
    }

    #[test]
    fn editable_text_keeps_source_clusters_with_missing_glyphs_and_a_scrolling_caret() {
        let (axis, _, options) = editable_fonts();
        let prepare = |text: &str, cursor, width| {
            axis.prepare_editable(
                EditableLine {
                    text,
                    cursor,
                    width,
                },
                [0., 22.],
                options,
                &[],
            )
        };
        let text = "Иван 猫!";
        assert!(matches!(
            axis.prepare(text, [0., 22.], options),
            Err(TextError::MissingGlyph)
        ));
        let run = prepare(text, text.len(), 260.).unwrap();
        assert_eq!(
            run.glyphs().iter().map(|g| g.cluster).collect::<Vec<_>>(),
            [0, 2, 4, 6, 9, 12]
        );
        assert!(
            run.glyphs()
                .windows(2)
                .all(|pair| pair[0].origin[0] < pair[1].origin[0])
        );
        assert!(prepare(text, 1, 120.).is_err());
        let long = "Ж".repeat(2048);
        for cursor in [0, 512, 2048, 4096] {
            let run = prepare(&long, cursor, 160.).unwrap();
            assert!(run.glyphs().len() <= 1024);
            assert!(
                run.glyphs()
                    .iter()
                    .all(|g| long.is_char_boundary(g.cluster as usize))
            );
            if cursor == long.len() {
                assert_eq!(run.glyphs().last().unwrap().cluster, 4094);
                assert!(run.advance()[0] <= 160.);
            } else {
                let glyph = run
                    .glyphs()
                    .iter()
                    .find(|g| g.cluster as usize == cursor)
                    .unwrap();
                assert!((0.0..=160.0).contains(&glyph.origin[0]));
            }
        }
        assert!(prepare(&"A".repeat(4097), 0, 100.).is_err());
        assert!(prepare("", 0, 100.).unwrap().glyphs().is_empty());
    }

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
    fn paragraph_clusters_are_global_source_byte_offsets_across_lines_and_collapsed_whitespace() {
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
        let text = "one two three four";
        let paragraph = font
            .prepare_paragraph(text, [0.0, 20.0], options, 55.0, 8)
            .unwrap();
        let clusters = paragraph
            .glyphs()
            .iter()
            .map(|glyph| glyph.cluster as usize)
            .collect::<Vec<_>>();
        let first_y = paragraph.glyphs()[0].origin[1];
        assert!(
            paragraph
                .glyphs()
                .iter()
                .any(|glyph| (glyph.origin[1] - first_y).abs() > 1.0)
        );
        // A wrapped line keeps its source offset: clusters strictly increase
        // instead of restarting at zero for each visual line.
        assert!(
            clusters.windows(2).all(|pair| pair[0] < pair[1]),
            "{clusters:?}"
        );
        assert!(clusters.iter().all(|byte| text.is_char_boundary(*byte)));

        let spaced = "a   b";
        let collapsed = font
            .prepare_paragraph(spaced, [0.0, 20.0], options, 500.0, 4)
            .unwrap();
        assert_eq!(
            collapsed
                .glyphs()
                .iter()
                .map(|glyph| glyph.cluster as usize)
                .collect::<Vec<_>>(),
            [0, 4]
        );
        let newline = font
            .prepare_paragraph("a\nb", [0.0, 20.0], options, 500.0, 4)
            .unwrap();
        assert_eq!(
            newline
                .glyphs()
                .iter()
                .map(|glyph| glyph.cluster as usize)
                .collect::<Vec<_>>(),
            [0, 2]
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

    fn rtl_options() -> RunOptions {
        RunOptions {
            size: 20.0,
            direction: RunDirection::Guess,
            max_text_bytes: 256,
            max_glyphs: 128,
            atlas_size: [256, 256],
            max_atlas_pixels: 65536,
        }
    }

    #[test]
    fn bidi_mixed_runs_shape_visual_order_in_their_own_direction() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping mixed bidi shaping test: no Unicode system font");
            return;
        };
        let options = rtl_options();
        for (text, expected_clusters) in [
            ("abc אבג", vec![0, 1, 2, 8, 6, 4]),
            ("אבג abc", vec![7, 8, 9, 4, 2, 0]),
            ("ab אב cd", vec![0, 1, 5, 3, 8, 9]),
        ] {
            let run = font.prepare_bidi(text, [0.0, 20.0], options, 8).unwrap();
            let clusters = run
                .glyphs()
                .iter()
                .map(|glyph| glyph.cluster)
                .collect::<Vec<_>>();
            assert_eq!(clusters, expected_clusters, "text={text:?}");
            assert!(
                run.glyphs()
                    .windows(2)
                    .all(|pair| pair[0].origin[0] < pair[1].origin[0]),
                "glyphs must be in visual left-to-right order for {text:?}"
            );
        }
    }

    #[test]
    fn caret_boundaries_map_pure_and_mixed_bidi_runs() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping bidi caret boundary test: no Unicode system font");
            return;
        };
        let options = rtl_options();
        let at = |boundaries: &[(usize, f32)], byte: usize| -> Vec<f32> {
            boundaries
                .iter()
                .filter(|(offset, _)| *offset == byte)
                .map(|(_, x)| *x)
                .collect()
        };
        let close = |left: f32, right: f32| (left - right).abs() < 0.01;

        let ltr = font.prepare_bidi("abc", [0.0, 20.0], options, 8).unwrap();
        let bounds = ltr.caret_boundaries("abc").unwrap();
        let origin = |run: &TextRun, cluster: usize| {
            run.glyphs()
                .iter()
                .find(|glyph| glyph.cluster as usize == cluster)
                .unwrap()
                .origin[0]
        };
        assert!(close(at(&bounds, 0)[0], origin(&ltr, 0)));
        assert!(close(at(&bounds, 1)[0], origin(&ltr, 1)));
        assert!(close(at(&bounds, 2)[0], origin(&ltr, 2)));
        assert!(close(at(&bounds, 3)[0], ltr.advance()[0]));

        let rtl = font.prepare_bidi("אבג", [0.0, 20.0], options, 8).unwrap();
        let bounds = rtl.caret_boundaries("אבג").unwrap();
        assert_eq!(bounds.len(), 4);
        assert!(close(at(&bounds, 0)[0], rtl.advance()[0]));
        assert!(close(at(&bounds, 2)[0], origin(&rtl, 0)));
        assert!(close(at(&bounds, 4)[0], origin(&rtl, 2)));
        assert!(close(at(&bounds, 6)[0], origin(&rtl, 4)));
        assert!(at(&bounds, 0)[0] > at(&bounds, 2)[0]);
        assert!(at(&bounds, 2)[0] > at(&bounds, 4)[0]);
        assert!(at(&bounds, 4)[0] > at(&bounds, 6)[0]);

        let ltr_first = font
            .prepare_bidi("abc אבג", [0.0, 20.0], options, 8)
            .unwrap();
        let bounds = ltr_first.caret_boundaries("abc אבג").unwrap();
        assert!(close(at(&bounds, 0)[0], origin(&ltr_first, 0)));
        assert!(close(at(&bounds, 2)[0], origin(&ltr_first, 2)));
        let byte4 = at(&bounds, 4);
        assert_eq!(byte4.len(), 2);
        assert!(close(byte4[0], origin(&ltr_first, 8)));
        assert!(close(byte4[1], ltr_first.advance()[0]));
        assert!(close(at(&bounds, 6)[0], origin(&ltr_first, 4)));
        assert!(close(at(&bounds, 8)[0], origin(&ltr_first, 6)));
        assert!(close(at(&bounds, 10)[0], origin(&ltr_first, 8)));

        let rtl_first = font
            .prepare_bidi("אבג abc", [0.0, 20.0], options, 8)
            .unwrap();
        let bounds = rtl_first.caret_boundaries("אבג abc").unwrap();
        assert!(close(at(&bounds, 0)[0], rtl_first.advance()[0]));
        assert!(close(at(&bounds, 2)[0], origin(&rtl_first, 0)));
        assert!(close(at(&bounds, 4)[0], origin(&rtl_first, 2)));
        let byte7 = at(&bounds, 7);
        assert_eq!(byte7.len(), 2);
        assert!(close(byte7[0], origin(&rtl_first, 7)));
        assert!(close(byte7[1], origin(&rtl_first, 4)));
        assert!(close(at(&bounds, 8)[0], origin(&rtl_first, 8)));
        assert!(close(at(&bounds, 9)[0], origin(&rtl_first, 9)));
        assert!(close(at(&bounds, 10)[0], origin(&rtl_first, 4)));

        let internal = font
            .prepare_bidi("ab אב cd", [0.0, 20.0], options, 8)
            .unwrap();
        let bounds = internal.caret_boundaries("ab אב cd").unwrap();
        let byte3 = at(&bounds, 3);
        assert_eq!(byte3.len(), 2);
        assert!(close(byte3[0], origin(&internal, 5)));
        assert!(close(byte3[1], origin(&internal, 8)));
        assert!(close(at(&bounds, 5)[0], origin(&internal, 3)));
        let byte7 = at(&bounds, 7);
        assert_eq!(byte7.len(), 2);
        assert!(close(byte7[0], origin(&internal, 5)));
        assert!(close(byte7[1], origin(&internal, 8)));
        assert!(close(at(&bounds, 8)[0], origin(&internal, 8)));
        assert!(close(at(&bounds, 10)[0], internal.advance()[0]));
    }

    #[test]
    fn caret_boundaries_guard_mismatched_runs_and_scrolled_windows() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping scrolled/guard bidi caret test: no Unicode system font");
            return;
        };
        let options = rtl_options();
        // LTR fallback shaping of RTL text does not match bidi run order and
        // must be rejected so callers use the bidi-aware fallback instead.
        let fallback = font
            .prepare_fallback("אבג", [0.0, 20.0], options, &[], 4)
            .unwrap();
        assert!(fallback.caret_boundaries("אבג").is_none());
        let ltr = font.prepare_bidi("abc", [0.0, 20.0], options, 8).unwrap();
        assert!(ltr.caret_boundaries("abc").is_some());
        assert!(ltr.caret_boundaries("ab").is_none());
        assert!(ltr.caret_boundaries("a\nb").is_none());
        assert_eq!(
            font.prepare_bidi("", [0.0, 20.0], options, 8)
                .unwrap()
                .caret_boundaries(""),
            Some(vec![(0, 0.0)])
        );

        let text = "M".repeat(50);
        let scrolled = font
            .prepare_editable(
                EditableLine {
                    text: &text,
                    cursor: text.len(),
                    width: 76.8,
                },
                [0.0, 20.0],
                options,
                &[],
            )
            .unwrap();
        let bounds = scrolled.caret_boundaries(&text).unwrap();
        let first = bounds.first().copied().unwrap();
        let last = bounds.last().copied().unwrap();
        assert_eq!(first.0, 0);
        assert!(first.1 < 0.0, "scrolled prefix must be clipped: {first:?}");
        assert_eq!(last.0, 50);
        assert!((last.1 - scrolled.advance()[0]).abs() < 0.01);
        let first_visible = bounds
            .iter()
            .find(|(_, x)| *x >= -0.5 && *x <= 76.8 + 0.5)
            .copied()
            .unwrap();
        assert!(
            first_visible.0 > first.0,
            "first visible boundary must not be the hidden prefix: {first_visible:?}"
        );
    }

    fn caret_x_for(run: &TextRun, text: &str, cursor: usize) -> Option<f32> {
        run.caret_x(text, cursor)
    }

    #[test]
    fn editable_rtl_windows_keep_the_logical_caret_visible() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping RTL scroll-window test: no Unicode system font");
            return;
        };
        let options = rtl_options();
        let baseline = [0.0, 20.0];
        let text = "אבג".repeat(12);
        let width = 80.0;
        let prepare = |cursor, width| {
            font.prepare_editable(
                EditableLine {
                    text: &text,
                    cursor,
                    width,
                },
                baseline,
                options,
                &[],
            )
            .unwrap()
        };

        // Logical start of an RTL run sits at the visual right edge; the old
        // LTR scan left it off-screen. It must be shifted to width - 2.
        let start = prepare(0, width);
        let x = caret_x_for(&start, &text, 0).expect("start caret boundary");
        assert!(x <= width && x >= width - 2.0 - 0.01, "start x={x}");
        assert!(start.advance()[0] <= width - 2.0 + 0.01);
        assert!(start.glyphs().iter().all(|glyph| glyph.origin[0] <= width));

        // Logical end sits at the visual left edge; it must remain visible and
        // must not be scrolled away by a right-edge assumption.
        let end = prepare(text.len(), width);
        let x = caret_x_for(&end, &text, text.len()).expect("end caret boundary");
        assert!((0.0..=width).contains(&x), "end x={x}");
        assert!(
            end.advance()[0] > width,
            "end RTL window should keep the full advance: {}",
            end.advance()[0]
        );
        let wide = prepare(text.len(), 10_000.0);
        assert!((end.advance()[0] - wide.advance()[0]).abs() < 0.01);

        // Every logical caret boundary stays inside the field while scrolling.
        for cursor in text
            .char_indices()
            .map(|(index, _)| index)
            .chain([text.len()])
        {
            let run = prepare(cursor, width);
            let x = caret_x_for(&run, &text, cursor).expect("caret boundary");
            assert!((-0.01..=width + 0.01).contains(&x), "cursor={cursor} x={x}");
        }
    }

    #[test]
    fn editable_ltr_windows_preserve_legacy_shift_exactly() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping LTR scroll-window test: no Unicode system font");
            return;
        };
        let options = rtl_options();
        let baseline = [0.0, 20.0];
        let text = "M".repeat(40);
        let width = 80.0;
        for cursor in [0, 1, 17, text.len()] {
            let prepare = |width| {
                font.prepare_editable(
                    EditableLine {
                        text: &text,
                        cursor,
                        width,
                    },
                    baseline,
                    options,
                    &[],
                )
                .unwrap()
            };
            let wide = prepare(10_000.0);
            let narrow = prepare(width);
            let cursor_x = wide
                .glyphs()
                .iter()
                .find(|glyph| glyph.cluster as usize >= cursor)
                .map_or(wide.advance()[0], |glyph| glyph.origin[0]);
            let shift = (cursor_x - width + 2.0).max(0.0);
            let expected_advance = (wide.advance()[0] - shift).max(0.0);
            assert!(
                (narrow.advance()[0] - expected_advance).abs() < 0.001,
                "cursor={cursor} advance={} expected={expected_advance}",
                narrow.advance()[0]
            );
            assert_eq!(narrow.glyphs().len(), wide.glyphs().len());
            for (narrow, wide) in narrow.glyphs().iter().zip(wide.glyphs()) {
                assert!((narrow.origin[0] - (wide.origin[0] - shift)).abs() < 0.001);
            }
        }
    }

    #[test]
    fn editable_mixed_bidi_windows_keep_the_caret_visible() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping mixed bidi scroll-window test: no Unicode system font");
            return;
        };
        let options = rtl_options();
        let baseline = [0.0, 20.0];
        let text = "abc אבג def אבג";
        let width = 70.0;
        for cursor in text
            .char_indices()
            .map(|(index, _)| index)
            .chain([text.len()])
        {
            let run = font
                .prepare_editable(
                    EditableLine {
                        text,
                        cursor,
                        width,
                    },
                    baseline,
                    options,
                    &[],
                )
                .unwrap();
            let x = caret_x_for(&run, text, cursor).expect("mixed caret boundary");
            assert!((-0.01..=width + 0.01).contains(&x), "cursor={cursor} x={x}");
        }
    }

    #[test]
    fn editable_spaced_rtl_spaces_scroll_the_caret_into_view() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping spaced RTL scroll test: no Unicode system font");
            return;
        };
        let options = rtl_options();
        let baseline = [0.0, 20.0];
        let text = "אבג אבג אבג אבג אבג אבג";
        let width = 80.0;
        let wide = font
            .prepare_editable(
                EditableLine {
                    text,
                    cursor: 0,
                    width: 10_000.0,
                },
                baseline,
                options,
                &[],
            )
            .unwrap();
        let space_starts = [6, 13, 20];
        for cursor in space_starts {
            let wide_x = wide.caret_x(text, cursor).expect("wide space boundary");
            assert!(
                wide_x > width,
                "cursor={cursor} wide x={wide_x} must need scrolling"
            );
        }
        assert!(
            wide.caret_x(text, 6).unwrap() > wide.caret_x(text, 13).unwrap()
                && wide.caret_x(text, 13).unwrap() > wide.caret_x(text, 20).unwrap(),
            "RTL logical cursors move left as text advances"
        );
        // Every UTF-8 boundary, including omitted-space cursors, stays visible
        // inside a narrow field.
        for cursor in text
            .char_indices()
            .map(|(index, _)| index)
            .chain([text.len()])
        {
            let run = font
                .prepare_editable(
                    EditableLine {
                        text,
                        cursor,
                        width,
                    },
                    baseline,
                    options,
                    &[],
                )
                .unwrap();
            let x = run.caret_x(text, cursor).expect("spaced RTL boundary");
            assert!((-0.01..=width + 0.01).contains(&x), "cursor={cursor} x={x}");
            if space_starts.contains(&cursor) {
                let shifted = run
                    .glyphs()
                    .iter()
                    .map(|glyph| glyph.origin[0])
                    .fold(f32::INFINITY, f32::min);
                assert!(
                    shifted < 0.0,
                    "cursor={cursor} space cursor must scroll the window"
                );
            }
        }
    }

    #[test]
    fn caret_positions_cover_omitted_spaces_and_keep_ltr_legacy() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping caret positions test: no Unicode system font");
            return;
        };
        let options = rtl_options();
        let baseline = [0.0, 20.0];
        let ltr = "ab cd  e";
        let ltr_run = font
            .prepare_editable(
                EditableLine {
                    text: ltr,
                    cursor: ltr.len(),
                    width: 10_000.0,
                },
                baseline,
                options,
                &[],
            )
            .unwrap();
        let ltr_positions = ltr_run.caret_positions(ltr).unwrap();
        assert_eq!(ltr_positions.len(), ltr.chars().count() + 1);
        for byte in ltr
            .char_indices()
            .map(|(index, _)| index)
            .chain([ltr.len()])
        {
            let legacy = ltr_run
                .glyphs()
                .iter()
                .find(|glyph| glyph.cluster as usize >= byte)
                .map_or(ltr_run.advance()[0], |glyph| glyph.origin[0]);
            assert_eq!(
                ltr_run.caret_x(ltr, byte),
                Some(legacy),
                "LTR byte {byte} must preserve legacy mapping"
            );
            assert!(
                ltr_positions
                    .iter()
                    .any(|(at, x)| *at == byte && (*x - legacy).abs() < 0.001)
            );
        }
        // Spaced RTL exposes both space starts and space ends; multiple spaces
        // interpolate their interior boundary instead of falling back to LTR.
        for text in ["אבג אבג", "אבג  אבג", "abc אבג def"] {
            let run = font
                .prepare_editable(
                    EditableLine {
                        text,
                        cursor: text.len(),
                        width: 10_000.0,
                    },
                    baseline,
                    options,
                    &[],
                )
                .unwrap();
            let positions = run.caret_positions(text).unwrap();
            assert_eq!(positions.len(), text.chars().count() + 1, "text={text:?}");
            for byte in text
                .char_indices()
                .map(|(index, _)| index)
                .chain([text.len()])
            {
                let x = run
                    .caret_x(text, byte)
                    .unwrap_or_else(|| panic!("missing bidi caret x for {text:?} byte {byte}"));
                assert!(x.is_finite() && (-0.01..=run.advance()[0] + 0.01).contains(&x));
            }
        }
        let spaced = "אבג אבג אבג";
        let run = font
            .prepare_editable(
                EditableLine {
                    text: spaced,
                    cursor: 0,
                    width: 10_000.0,
                },
                baseline,
                options,
                &[],
            )
            .unwrap();
        // Space start at byte 6 is the trailing edge of the preceding RTL
        // cluster; it must sit well inside the line rather than at the end.
        let space_start = run.caret_x(spaced, 6).unwrap();
        let space_end = run.caret_x(spaced, 7).unwrap();
        assert!(space_start > 0.0 && space_start < run.advance()[0]);
        assert!(space_end > 0.0 && space_end <= run.advance()[0]);
    }

    #[test]
    fn caret_positions_resolve_omitted_space_ends_from_shaped_pen_positions() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping omitted-space precision test: no Unicode system font");
            return;
        };
        let options = rtl_options();
        let baseline = [0.0, 20.0];
        let prepare = |text: &str| {
            font.prepare_editable(
                EditableLine {
                    text,
                    cursor: 0,
                    width: 10_000.0,
                },
                baseline,
                options,
                &[],
            )
            .unwrap()
        };
        let word = prepare("אבג").advance()[0];
        let two = prepare("אבג אבג");
        let space = two.advance()[0] - 2.0 * word;
        assert!(space > 0.5, "shaped space advance {space}");
        // Logical cursor 6 is the space start (visual right edge of the space);
        // cursor 7 is the space end (visual left edge) and must no longer share
        // the right edge of the following RTL cluster.
        let start = two.caret_x("אבג אבג", 6).unwrap();
        let end = two.caret_x("אבג אבג", 7).unwrap();
        assert!((start - (word + space)).abs() < 0.02, "start={start}");
        assert!((end - word).abs() < 0.02, "end={end}");
        assert!((start - end - space).abs() < 0.02, "space={space}");

        // Two adjacent spaces use their own shaped intervals and agree on the
        // shared middle boundary.
        let double = prepare("אבג  אבג");
        let each = (double.advance()[0] - 2.0 * word) * 0.5;
        let before = double.caret_x("אבג  אבג", 6).unwrap();
        let middle = double.caret_x("אבג  אבג", 7).unwrap();
        let after = double.caret_x("אבג  אבג", 8).unwrap();
        assert!(
            (before - (word + 2.0 * each)).abs() < 0.05,
            "before={before}"
        );
        assert!((middle - (word + each)).abs() < 0.05, "middle={middle}");
        assert!((after - word).abs() < 0.05, "after={after}");

        // The exact pen edge is preserved inside a scrolled window.
        let long = "אבג אבג אבג אבג אבג אבג";
        let scrolled = font
            .prepare_editable(
                EditableLine {
                    text: long,
                    cursor: 6,
                    width: 80.0,
                },
                baseline,
                options,
                &[],
            )
            .unwrap();
        let x = scrolled.caret_x(long, 6).unwrap();
        assert!((-0.01..=80.01).contains(&x), "scrolled x={x}");
        assert!((x - 78.0).abs() < 0.05, "scrolled x={x}");
        // Scrolled click boundaries keep the exact space edges too: byte 6 is
        // the caret's space start, byte 7 its space end.
        let scrolled_exact = scrolled
            .caret_positions(long)
            .unwrap()
            .into_iter()
            .collect::<BTreeMap<_, _>>();
        let scrolled_clicks = scrolled.caret_click_boundaries(long).unwrap();
        for byte in [6, 7] {
            assert!(
                scrolled_clicks
                    .iter()
                    .any(|(at, value)| *at == byte && (*value - scrolled_exact[&byte]).abs() < 0.02),
                "scrolled byte={byte} clicks={scrolled_clicks:?}"
            );
        }
        assert!(
            scrolled_clicks
                .iter()
                .all(|(at, value)| *at != 7 || (*value - scrolled_exact[&6]).abs() > 0.02),
            "scrolled byte 7 kept a stale edge: {scrolled_clicks:?}"
        );
        let wide = prepare(long);
        assert!(wide.caret_x(long, 7).unwrap() < wide.caret_x(long, 6).unwrap());
    }

    #[test]
    fn click_boundaries_follow_exact_omitted_spaces() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping click-boundary test: no Unicode system font");
            return;
        };
        let options = rtl_options();
        let baseline = [0.0, 20.0];
        let prepare = |text: &str| {
            font.prepare_editable(
                EditableLine {
                    text,
                    cursor: 0,
                    width: 10_000.0,
                },
                baseline,
                options,
                &[],
            )
            .unwrap()
        };
        let x_at = |boundaries: &[(usize, f32)], byte: usize| -> Vec<f32> {
            boundaries
                .iter()
                .filter(|(at, _)| *at == byte)
                .map(|(_, x)| *x)
                .collect()
        };
        let close = |a: f32, b: f32| (a - b).abs() < 0.02;

        // Arial spaced RTL: byte 6 (space start) and byte 7 (space end/before
        // the next RTL word) use the exact shaped pen edges.
        let text = "אבג אבג";
        let run = prepare(text);
        let exact = run
            .caret_positions(text)
            .unwrap()
            .into_iter()
            .collect::<BTreeMap<_, _>>();
        let clicks = run.caret_click_boundaries(text).unwrap();
        let (x6, x7) = (exact[&6], exact[&7]);
        assert!(x6 > x7);
        let word = prepare("אבג").advance()[0];
        assert!(close(x6, run.advance()[0] - word), "x6={x6}");
        assert!(x_at(&clicks, 6).iter().any(|x| close(*x, x6)));
        assert!(x_at(&clicks, 7).iter().any(|x| close(*x, x7)));
        assert!(
            x_at(&clicks, 7).iter().all(|x| !close(*x, x6)),
            "stale neighbour edge must not remain on byte 7: {:?}",
            x_at(&clicks, 7)
        );

        // Adjacent omitted spaces each expose their own exact pen edge.
        let double = "אבג  אבג";
        let run = prepare(double);
        let exact = run
            .caret_positions(double)
            .unwrap()
            .into_iter()
            .collect::<BTreeMap<_, _>>();
        let clicks = run.caret_click_boundaries(double).unwrap();
        for byte in [6, 7, 8] {
            assert!(
                x_at(&clicks, byte).iter().any(|x| close(*x, exact[&byte])),
                "byte={byte} clicks={:?} exact={}",
                x_at(&clicks, byte),
                exact[&byte]
            );
        }
        assert!(
            x_at(&clicks, 8).iter().all(|x| !close(*x, exact[&6])),
            "byte 8 must not keep the stale edge of the two-space gap"
        );

        // Leading and trailing omitted spaces keep exact run edges too.
        let check_spaces = |text: &str, bytes: &[usize]| {
            let run = prepare(text);
            let exact = run
                .caret_positions(text)
                .unwrap()
                .into_iter()
                .collect::<BTreeMap<_, _>>();
            let clicks = run.caret_click_boundaries(text).unwrap();
            for byte in bytes {
                assert!(
                    x_at(&clicks, *byte).iter().any(|x| close(*x, exact[byte])),
                    "text={text:?} byte={byte} clicks={:?} exact={}",
                    x_at(&clicks, *byte),
                    exact[byte]
                );
            }
            let last = *bytes.last().unwrap();
            assert!(
                x_at(&clicks, last)
                    .iter()
                    .all(|x| !close(*x, exact[&bytes[0]])),
                "text={text:?} last byte kept the stale leading edge"
            );
        };
        check_spaces(" אבג", &[0, 1]);
        check_spaces("  אבג", &[0, 1, 2]);
        check_spaces("אבג ", &[6, 7]);
        check_spaces("אבג  ", &[6, 7, 8]);
    }

    #[test]
    fn click_boundaries_preserve_mixed_run_edges() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping mixed click-boundary test: no Unicode system font");
            return;
        };
        let options = rtl_options();
        let baseline = [0.0, 20.0];
        let prepare = |text: &str| {
            font.prepare_editable(
                EditableLine {
                    text,
                    cursor: 0,
                    width: 10_000.0,
                },
                baseline,
                options,
                &[],
            )
            .unwrap()
        };
        let x_at = |boundaries: &[(usize, f32)], byte: usize| -> Vec<f32> {
            boundaries
                .iter()
                .filter(|(at, _)| *at == byte)
                .map(|(_, x)| *x)
                .collect()
        };
        let close = |a: f32, b: f32| (a - b).abs() < 0.02;

        // Mixed LTR-first: exact space start byte 3 is added while the
        // direction-boundary byte 4 keeps both prior visual sides.
        let mixed = "abc אבג";
        let run = prepare(mixed);
        let base = run.caret_boundaries(mixed).unwrap();
        let exact = run
            .caret_positions(mixed)
            .unwrap()
            .into_iter()
            .collect::<BTreeMap<_, _>>();
        let clicks = run.caret_click_boundaries(mixed).unwrap();
        assert!(x_at(&clicks, 3).iter().any(|x| close(*x, exact[&3])));
        let prior_four = x_at(&base, 4);
        assert_eq!(prior_four.len(), 2);
        for x in &prior_four {
            assert!(x_at(&clicks, 4).iter().any(|v| close(*v, *x)));
        }
        assert!(x_at(&clicks, 4).iter().any(|x| close(*x, exact[&4])));

        // Mixed RTL-first: the omitted space contributes exact byte 6/7 edges
        // while byte 7 retains its prior run candidates.
        let rtl_first = "אבג abc";
        let run = prepare(rtl_first);
        let base = run.caret_boundaries(rtl_first).unwrap();
        let exact = run
            .caret_positions(rtl_first)
            .unwrap()
            .into_iter()
            .collect::<BTreeMap<_, _>>();
        let clicks = run.caret_click_boundaries(rtl_first).unwrap();
        assert!(x_at(&clicks, 6).iter().any(|x| close(*x, exact[&6])));
        assert!(x_at(&clicks, 7).iter().any(|x| close(*x, exact[&7])));
        // The prior LTR-start candidate survives; the stale RTL-neighbour edge
        // is now byte 6's exact space edge instead of byte 7. Derive the LTR
        // run's visual left edge from `base` (smallest x here) instead of 0.0:
        // the first glyph's left edge can carry a small positive font bearing.
        let ltr_start = x_at(&base, 7)
            .into_iter()
            .min_by(f32::total_cmp)
            .expect("prior byte 7 run candidates");
        assert!(x_at(&clicks, 7).iter().any(|x| close(*x, ltr_start)));
        assert!(
            x_at(&clicks, 7).iter().all(|x| !close(*x, exact[&6])),
            "byte 7 must not keep the stale neighbour edge {:?}",
            x_at(&clicks, 7)
        );

        // Mixed LTR/RTL/LTR with spaces on both sides: both direction
        // boundaries expose exactly their LTR-space and RTL-run edges; the
        // stale next-glyph edge must not steal the space-end click.
        let internal = "ab אב cd";
        let run = prepare(internal);
        let exact = run
            .caret_positions(internal)
            .unwrap()
            .into_iter()
            .collect::<BTreeMap<_, _>>();
        let clicks = run.caret_click_boundaries(internal).unwrap();
        assert!(x_at(&clicks, 2).iter().any(|x| close(*x, exact[&2])));
        assert_eq!(x_at(&clicks, 3).len(), 2);
        assert_eq!(x_at(&clicks, 7).len(), 2);
        assert!(x_at(&clicks, 3).iter().any(|x| close(*x, exact[&3])));
        assert!(x_at(&clicks, 7).iter().any(|x| close(*x, exact[&7])));
        assert!(x_at(&clicks, 8).iter().any(|x| close(*x, exact[&8])));
        assert!(
            x_at(&clicks, 3).iter().all(|x| !close(*x, exact[&8])),
            "byte 3 stale edge: {:?}",
            x_at(&clicks, 3)
        );
        assert!(
            x_at(&clicks, 7).iter().all(|x| !close(*x, exact[&8])),
            "byte 7 stale edge: {:?}",
            x_at(&clicks, 7)
        );
    }

    #[test]
    fn click_boundaries_keep_ltr_and_reject_fallback() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping LTR click-boundary test: no Unicode system font");
            return;
        };
        let options = rtl_options();
        let baseline = [0.0, 20.0];
        let prepare = |text: &str| {
            font.prepare_editable(
                EditableLine {
                    text,
                    cursor: 0,
                    width: 10_000.0,
                },
                baseline,
                options,
                &[],
            )
            .unwrap()
        };

        // LTR keeps the legacy boundary set and click semantics: no new space
        // boundary is inserted at byte 2 for "ab cd".
        let ltr = "ab cd";
        let run = prepare(ltr);
        assert_eq!(
            run.caret_click_boundaries(ltr).unwrap(),
            run.caret_boundaries(ltr).unwrap()
        );
        assert!(
            run.caret_click_boundaries(ltr)
                .unwrap()
                .iter()
                .all(|(byte, _)| *byte != 2)
        );

        // LTR fallback-replacement shaping of RTL source is rejected so
        // callers keep the bidi-aware logical fallback.
        let fallback = font
            .prepare_fallback("אבג אבג", [0.0, 20.0], options, &[], 4)
            .unwrap();
        assert_eq!(fallback.caret_click_boundaries("אבג אבג"), None);
    }

    #[test]
    fn checkpoint_restored_click_boundaries_keep_documented_approximation() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping checkpoint click-boundary test: no Unicode system font");
            return;
        };
        let options = rtl_options();
        let text = "אבג אבג";
        let run = font
            .prepare_editable(
                EditableLine {
                    text,
                    cursor: 0,
                    width: 10_000.0,
                },
                [0.0, 20.0],
                options,
                &[],
            )
            .unwrap();
        let restored = run
            .checkpoint()
            .prepare(
                options.atlas_size[0] * options.atlas_size[1],
                options.max_glyphs,
            )
            .unwrap();
        // Accepted-run checkpoints omit the pen intervals for spaces; byte 6
        // is recovered from trailing cluster edges, while byte 7 keeps the
        // documented neighbour-edge approximation until re-shaped.
        let clicks = restored.caret_click_boundaries(text).unwrap();
        let x_at = |byte: usize| {
            clicks
                .iter()
                .find(|(at, _)| *at == byte)
                .map(|(_, x)| *x)
                .unwrap()
        };
        assert!((x_at(6) - x_at(7)).abs() < 0.02);
        assert!(x_at(6) > 0.0);
    }

    #[test]
    fn baseline_offsets_and_descender_follow_y_down_coordinates() {
        let origin = placement([10.0, 40.0], [20.0, 3.0], [2.0, 4.0], [-1, -5], 12).unwrap();
        assert!((origin[0] - 31.0).abs() < f32::EPSILON);
        assert!((origin[1] - 26.0).abs() < f32::EPSILON);
        assert_eq!(finite_pixels([f64::MAX, 0.0]), Err(TextError::InvalidSize));
    }

    #[test]
    fn text_spacing_none_keeps_every_prepare_path_bit_identical() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping spacing bit-identity test: no Unicode system font");
            return;
        };
        let (axis, hack, options) = editable_fonts();
        let baseline = [0.0, 20.0];
        let text = "abc אבג one two three four";
        let legacy = font
            .prepare_paragraph(text, baseline, options, 80.0, 16)
            .unwrap();
        let spaced = font
            .prepare_paragraph_with_spacing(
                text,
                baseline,
                options,
                80.0,
                16,
                TextSpacing::default(),
            )
            .unwrap();
        assert_eq!(legacy.checkpoint(), spaced.checkpoint());
        assert_eq!(
            legacy.caret_click_boundaries(text),
            spaced.caret_click_boundaries(text)
        );
        let bidi = font.prepare_bidi(text, baseline, options, 16).unwrap();
        let bidi_spaced = font
            .prepare_bidi_with_spacing(text, baseline, options, 16, TextSpacing::NONE)
            .unwrap();
        assert_eq!(bidi.checkpoint(), bidi_spaced.checkpoint());

        let fallback_text = "AЖB";
        let fallback = axis
            .prepare_fallback(fallback_text, [0., 22.], options, &[&hack], 4)
            .unwrap();
        let fallback_spaced = axis
            .prepare_fallback_with_spacing(
                fallback_text,
                [0., 22.],
                options,
                &[&hack],
                4,
                TextSpacing::NONE,
            )
            .unwrap();
        assert_eq!(fallback.checkpoint(), fallback_spaced.checkpoint());
        let paragraph_fallback = axis
            .prepare_paragraph_fallback("AЖB AЖB", [0., 22.], options, &[&hack], 40.0, 8)
            .unwrap();
        let paragraph_fallback_spaced = axis
            .prepare_paragraph_fallback_with_spacing(
                "AЖB AЖB",
                [0., 22.],
                options,
                &[&hack],
                40.0,
                8,
                TextSpacing::NONE,
            )
            .unwrap();
        assert_eq!(
            paragraph_fallback.checkpoint(),
            paragraph_fallback_spaced.checkpoint()
        );
        let edible = EditableLine {
            text: "Pilot",
            cursor: 5,
            width: 500.0,
        };
        let editable = axis
            .prepare_editable(edible, [0., 22.], options, &[])
            .unwrap();
        let editable_spaced = axis
            .prepare_editable_with_spacing(edible, [0., 22.], options, &[], TextSpacing::NONE)
            .unwrap();
        assert_eq!(editable.checkpoint(), editable_spaced.checkpoint());
        assert_eq!(TextSpacing::default(), TextSpacing::NONE);
        assert_eq!(
            TextSpacing::NONE.line_height(20.0).to_bits(),
            paragraph_line_height(20.0).to_bits()
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers wrapped, newline, fallback and bit-identity line-spacing paths"
    )]
    fn line_spacing_scales_paragraph_baselines_without_changing_glyphs() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping line-spacing test: no Unicode system font");
            return;
        };
        let options = rtl_options();
        let text = "one two three four";
        let legacy = font
            .prepare_paragraph(text, [0.0, 20.0], options, 55.0, 8)
            .unwrap();
        let spaced = font
            .prepare_paragraph_with_spacing(
                text,
                [0.0, 20.0],
                options,
                55.0,
                8,
                TextSpacing {
                    character_spacing: 0.0,
                    word_spacing: 0.0,
                    line_spacing: 2.0,
                },
            )
            .unwrap();
        let clusters = |run: &TextRun| {
            run.glyphs()
                .iter()
                .map(|glyph| glyph.cluster)
                .collect::<Vec<_>>()
        };
        assert_eq!(clusters(&legacy), clusters(&spaced));
        assert_eq!(legacy.glyphs().len(), spaced.glyphs().len());
        let base = paragraph_line_height(20.0);
        let mut second_line = false;
        for (old, new) in legacy.glyphs().iter().zip(spaced.glyphs()) {
            assert_eq!(old.origin[0].to_bits(), new.origin[0].to_bits());
            let delta = new.origin[1] - old.origin[1];
            let line = (delta / base).round();
            assert!((delta - line * base).abs() < 0.01, "delta={delta}");
            assert!(line >= 0.0);
            second_line |= line == 1.0;
        }
        assert!(second_line, "the sample paragraph must wrap");
        assert_eq!(legacy.advance()[0].to_bits(), spaced.advance()[0].to_bits());

        let old_newline = font
            .prepare_paragraph("a\nb", [0.0, 20.0], options, 200.0, 4)
            .unwrap();
        let new_newline = font
            .prepare_paragraph_with_spacing(
                "a\nb",
                [0.0, 20.0],
                options,
                200.0,
                4,
                TextSpacing {
                    character_spacing: 0.0,
                    word_spacing: 0.0,
                    line_spacing: 2.5,
                },
            )
            .unwrap();
        let gap = |run: &TextRun| {
            let at = |cluster| {
                run.glyphs()
                    .iter()
                    .find(|glyph| glyph.cluster == cluster)
                    .unwrap()
                    .origin[1]
            };
            at(2) - at(0)
        };
        let moved = gap(&new_newline) - gap(&old_newline);
        assert!((moved - base * 1.5).abs() < 0.01, "moved={moved}");

        let (axis, hack, options) = editable_fonts();
        let fallback = axis
            .prepare_paragraph_fallback("AЖB AЖB AЖB", [0., 22.], options, &[&hack], 1.0, 8)
            .unwrap();
        let fallback_spaced = axis
            .prepare_paragraph_fallback_with_spacing(
                "AЖB AЖB AЖB",
                [0., 22.],
                options,
                &[&hack],
                1.0,
                8,
                TextSpacing {
                    character_spacing: 0.0,
                    word_spacing: 0.0,
                    line_spacing: 2.0,
                },
            )
            .unwrap();
        assert_eq!(
            fallback
                .glyphs()
                .iter()
                .map(|glyph| glyph.cluster)
                .collect::<Vec<_>>(),
            fallback_spaced
                .glyphs()
                .iter()
                .map(|glyph| glyph.cluster)
                .collect::<Vec<_>>()
        );
        let base = paragraph_line_height(22.0);
        let mut wrapped = false;
        for (old, new) in fallback.glyphs().iter().zip(fallback_spaced.glyphs()) {
            let delta = new.origin[1] - old.origin[1];
            let line = (delta / base).round();
            assert!((delta - line * base).abs() < 0.01, "delta={delta}");
            wrapped |= line >= 1.0;
        }
        assert!(wrapped, "fallback paragraph must wrap and move later lines");
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers advances, caret/click mapping, fallback, editable and wrap measurement"
    )]
    fn character_spacing_extends_advances_carets_and_wrap_measurement() {
        let (axis, hack, options) = editable_fonts();
        let baseline = [0.0, 22.0];
        let spacing = TextSpacing {
            character_spacing: 3.0,
            word_spacing: 0.0,
            line_spacing: 1.0,
        };
        let text = "Pilot";
        let legacy = axis.prepare_bidi(text, baseline, options, 8).unwrap();
        let spaced = axis
            .prepare_bidi_with_spacing(text, baseline, options, 8, spacing)
            .unwrap();
        let count = legacy.glyphs().len();
        assert!(count >= 4);
        assert_eq!(
            legacy
                .glyphs()
                .iter()
                .map(|glyph| glyph.cluster)
                .collect::<Vec<_>>(),
            spaced
                .glyphs()
                .iter()
                .map(|glyph| glyph.cluster)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            legacy.glyphs()[0].origin[0].to_bits(),
            spaced.glyphs()[0].origin[0].to_bits()
        );
        for (index, (old, new)) in legacy.glyphs().iter().zip(spaced.glyphs()).enumerate() {
            let expected = index as f32 * 3.0;
            assert!(
                (new.origin[0] - old.origin[0] - expected).abs() < 0.01,
                "glyph {index}"
            );
        }
        let advance_gap = spaced.advance()[0] - legacy.advance()[0];
        assert!(
            (advance_gap - 3.0 * count as f32).abs() < 0.01,
            "advance gap {advance_gap} over {count} glyphs"
        );
        let old_boundaries = legacy.caret_boundaries(text).unwrap();
        let new_boundaries = spaced.caret_boundaries(text).unwrap();
        assert_eq!(old_boundaries.len(), new_boundaries.len());
        for ((old_byte, old_x), (new_byte, new_x)) in old_boundaries.iter().zip(&new_boundaries) {
            assert_eq!(old_byte, new_byte);
            assert!(
                (new_x - old_x - *old_byte as f32 * 3.0).abs() < 0.01,
                "boundary {old_byte}"
            );
        }
        assert_eq!(
            spaced.caret_click_boundaries(text),
            Some(new_boundaries.clone())
        );
        let positions = spaced.caret_positions(text).unwrap();
        for (byte, x) in positions {
            let old_x = legacy.caret_x(text, byte).unwrap();
            assert!((x - old_x - byte as f32 * 3.0).abs() < 0.01, "byte {byte}");
        }
        assert_eq!(spaced.caret_x(text, 0), legacy.caret_x(text, 0));
        assert!(spaced.caret_x(text, 5).unwrap() > legacy.caret_x(text, 5).unwrap());

        let old_fallback = axis
            .prepare_fallback("AЖB", baseline, options, &[&hack], 4)
            .unwrap();
        let new_fallback = axis
            .prepare_fallback_with_spacing("AЖB", baseline, options, &[&hack], 4, spacing)
            .unwrap();
        assert!(
            (new_fallback.advance()[0]
                - old_fallback.advance()[0]
                - 3.0 * old_fallback.glyphs().len() as f32)
                .abs()
                < 0.01
        );
        let editable = axis
            .prepare_editable_with_spacing(
                EditableLine {
                    text,
                    cursor: 5,
                    width: 500.0,
                },
                baseline,
                options,
                &[],
                spacing,
            )
            .unwrap();
        assert!((editable.advance()[0] - spaced.advance()[0]).abs() < 0.01);
        assert_eq!(editable.caret_x(text, 3), spaced.caret_x(text, 3));

        let tight = axis
            .prepare_bidi_with_spacing(
                text,
                baseline,
                options,
                8,
                TextSpacing {
                    character_spacing: -10.0,
                    word_spacing: 0.0,
                    line_spacing: 1.0,
                },
            )
            .unwrap();
        assert!(tight.advance()[0].is_finite() && tight.advance()[0] >= 0.0);
        assert!(tight.advance()[0] < legacy.advance()[0]);
        assert_eq!(tight.glyphs().len(), count);
        assert!(tight.caret_positions(text).is_some());
        let zero = axis
            .prepare_bidi_with_spacing(
                text,
                baseline,
                options,
                8,
                TextSpacing {
                    character_spacing: -10_000.0,
                    word_spacing: 0.0,
                    line_spacing: 1.0,
                },
            )
            .unwrap();
        assert_eq!(zero.advance()[0], 0.0);
        assert_eq!(zero.glyphs().len(), count);

        let Some(font) = unicode_font() else {
            eprintln!("skipping wrap-measurement test: no Unicode system font");
            return;
        };
        let options = rtl_options();
        let text = "one two three four";
        let legacy_width = font.measure_bidi(text, options, TextSpacing::NONE).unwrap();
        let max_width = legacy_width + 0.25;
        let single = font
            .prepare_paragraph(text, [0.0, 20.0], options, max_width, 8)
            .unwrap();
        let wrapped = font
            .prepare_paragraph_with_spacing(
                text,
                [0.0, 20.0],
                options,
                max_width,
                8,
                TextSpacing {
                    character_spacing: 4.0,
                    word_spacing: 0.0,
                    line_spacing: 1.0,
                },
            )
            .unwrap();
        assert_eq!(single.glyphs().len(), wrapped.glyphs().len());
        assert_eq!(
            single
                .glyphs()
                .iter()
                .map(|glyph| glyph.cluster)
                .collect::<Vec<_>>(),
            wrapped
                .glyphs()
                .iter()
                .map(|glyph| glyph.cluster)
                .collect::<Vec<_>>()
        );
        let bottom = |run: &TextRun| {
            run.glyphs()
                .iter()
                .map(|glyph| glyph.origin[1])
                .fold(f32::NEG_INFINITY, f32::max)
        };
        assert!(
            bottom(&wrapped) > bottom(&single) + 1.0,
            "character spacing must participate in wrap measurement"
        );
        let shaped = font.shape_bidi(text, options, 16).unwrap().len();
        let spaced_width = font
            .measure_bidi(
                text,
                options,
                TextSpacing {
                    character_spacing: 4.0,
                    word_spacing: 0.0,
                    line_spacing: 1.0,
                },
            )
            .unwrap();
        assert!((spaced_width - legacy_width - 4.0 * shaped as f32).abs() < 0.01);
    }

    #[test]
    fn spacing_rejects_non_finite_and_non_positive_values() {
        let (axis, _, options) = editable_fonts();
        let baseline = [0.0, 22.0];
        for spacing in [
            TextSpacing {
                character_spacing: f32::NAN,
                word_spacing: 0.0,
                line_spacing: 1.0,
            },
            TextSpacing {
                character_spacing: f32::INFINITY,
                word_spacing: 0.0,
                line_spacing: 1.0,
            },
            TextSpacing {
                character_spacing: 0.0,
                word_spacing: 0.0,
                line_spacing: f32::NAN,
            },
            TextSpacing {
                character_spacing: 0.0,
                word_spacing: f32::NAN,
                line_spacing: 1.0,
            },
            TextSpacing {
                character_spacing: 0.0,
                word_spacing: f32::INFINITY,
                line_spacing: 1.0,
            },
            TextSpacing {
                character_spacing: 0.0,
                word_spacing: 0.0,
                line_spacing: 0.0,
            },
            TextSpacing {
                character_spacing: 0.0,
                word_spacing: 0.0,
                line_spacing: -1.0,
            },
        ] {
            assert!(matches!(
                axis.prepare_bidi_with_spacing("A", baseline, options, 4, spacing),
                Err(TextError::InvalidSize)
            ));
            assert!(matches!(
                axis.prepare_paragraph_with_spacing("A", baseline, options, 100.0, 4, spacing),
                Err(TextError::InvalidSize)
            ));
            assert!(matches!(
                axis.prepare_editable_with_spacing(
                    EditableLine {
                        text: "A",
                        cursor: 1,
                        width: 100.0,
                    },
                    baseline,
                    options,
                    &[],
                    spacing,
                ),
                Err(TextError::InvalidSize)
            ));
        }
        let huge = TextSpacing {
            character_spacing: f32::MAX,
            word_spacing: 0.0,
            line_spacing: 1.0,
        };
        assert!(
            axis.prepare_bidi_with_spacing("AB", baseline, options, 4, huge)
                .is_err()
        );
        let tall = TextSpacing {
            character_spacing: 0.0,
            word_spacing: 0.0,
            line_spacing: f32::MAX,
        };
        assert!(
            axis.prepare_paragraph_with_spacing("A\nA", baseline, options, 100.0, 4, tall)
                .is_err()
        );
    }

    #[test]
    fn character_spacing_keeps_mixed_bidi_caret_and_click_mapping_consistent() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping bidi spacing test: no Unicode system font");
            return;
        };
        let options = rtl_options();
        let text = "abc אבג";
        let legacy = font.prepare_bidi(text, [0.0, 20.0], options, 8).unwrap();
        let spaced = font
            .prepare_bidi_with_spacing(
                text,
                [0.0, 20.0],
                options,
                8,
                TextSpacing {
                    character_spacing: 2.5,
                    word_spacing: 0.0,
                    line_spacing: 1.0,
                },
            )
            .unwrap();
        assert_eq!(
            legacy
                .glyphs()
                .iter()
                .map(|glyph| glyph.cluster)
                .collect::<Vec<_>>(),
            spaced
                .glyphs()
                .iter()
                .map(|glyph| glyph.cluster)
                .collect::<Vec<_>>()
        );
        assert!(spaced.advance()[0] > legacy.advance()[0]);
        let legacy_positions = legacy.caret_positions(text).unwrap();
        let spaced_positions = spaced.caret_positions(text).unwrap();
        assert_eq!(legacy_positions.len(), spaced_positions.len());
        assert_eq!(
            legacy_positions
                .iter()
                .map(|(byte, _)| *byte)
                .collect::<Vec<_>>(),
            spaced_positions
                .iter()
                .map(|(byte, _)| *byte)
                .collect::<Vec<_>>()
        );
        assert!(
            spaced_positions
                .iter()
                .all(|(_, x)| x.is_finite() && *x >= 0.0)
        );
        let legacy_click = legacy.caret_click_boundaries(text).unwrap();
        let spaced_click = spaced.caret_click_boundaries(text).unwrap();
        assert_eq!(legacy_click.len(), spaced_click.len());
        assert!(spaced_click.iter().all(|(_, x)| x.is_finite() && *x >= 0.0));
        let last = |boundaries: &[(usize, f32)]| {
            boundaries
                .iter()
                .filter(|(byte, _)| *byte == text.len())
                .map(|(_, x)| *x)
                .fold(f32::NEG_INFINITY, f32::max)
        };
        assert!(last(&spaced_click) > last(&legacy_click));
    }

    #[test]
    fn word_spacing_zero_is_bit_identical_across_prepare_paths() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping word-spacing bit-identity test: no Unicode system font");
            return;
        };
        let (axis, hack, options) = editable_fonts();
        let baseline = [0.0, 20.0];
        let zero = TextSpacing {
            character_spacing: 0.0,
            word_spacing: 0.0,
            line_spacing: 1.0,
        };
        assert_eq!(zero, TextSpacing::NONE);
        let text = "abc אבג one two three four";
        let paired = [
            (
                font.prepare_paragraph(text, baseline, options, 80.0, 16)
                    .unwrap(),
                font.prepare_paragraph_with_spacing(text, baseline, options, 80.0, 16, zero)
                    .unwrap(),
            ),
            (
                font.prepare_bidi(text, baseline, options, 16).unwrap(),
                font.prepare_bidi_with_spacing(text, baseline, options, 16, zero)
                    .unwrap(),
            ),
            (
                font.prepare("one two three", baseline, options).unwrap(),
                font.prepare_with_spacing("one two three", baseline, options, zero)
                    .unwrap(),
            ),
        ];
        for (legacy, defaulted) in paired {
            assert_eq!(legacy.checkpoint(), defaulted.checkpoint());
            assert_eq!(
                legacy.advance()[0].to_bits(),
                defaulted.advance()[0].to_bits()
            );
        }
        let fallback = axis
            .prepare_fallback("AЖB CЖD", [0., 22.], options, &[&hack], 8)
            .unwrap();
        let fallback_zero = axis
            .prepare_fallback_with_spacing("AЖB CЖD", [0., 22.], options, &[&hack], 8, zero)
            .unwrap();
        assert_eq!(fallback.checkpoint(), fallback_zero.checkpoint());
        let paragraph_fallback = axis
            .prepare_paragraph_fallback("AЖB CЖD", [0., 22.], options, &[&hack], 40.0, 8)
            .unwrap();
        let paragraph_fallback_zero = axis
            .prepare_paragraph_fallback_with_spacing(
                "AЖB CЖD",
                [0., 22.],
                options,
                &[&hack],
                40.0,
                8,
                zero,
            )
            .unwrap();
        assert_eq!(
            paragraph_fallback.checkpoint(),
            paragraph_fallback_zero.checkpoint()
        );
        let edible = EditableLine {
            text: "one two",
            cursor: 7,
            width: 500.0,
        };
        let editable = axis
            .prepare_editable(edible, [0., 22.], options, &[])
            .unwrap();
        let editable_zero = axis
            .prepare_editable_with_spacing(edible, [0., 22.], options, &[], zero)
            .unwrap();
        assert_eq!(editable.checkpoint(), editable_zero.checkpoint());
    }

    #[test]
    fn word_gap_clusters_cover_unicode_whitespace_but_not_edges_or_newlines() {
        assert_eq!(word_gap_clusters("one two three"), vec![3, 7]);
        // A multi-space run is one inter-word cluster: the gap goes after the
        // last whitespace character only.
        assert_eq!(word_gap_clusters("one  two"), vec![4]);
        assert_eq!(word_gap_clusters("one\t\t two"), vec![5]);
        // Leading and trailing whitespace are not inter-word.
        assert_eq!(word_gap_clusters("  one two "), vec![5]);
        assert_eq!(word_gap_clusters("one two "), vec![3]);
        assert_eq!(word_gap_clusters("  one"), Vec::<usize>::new());
        assert_eq!(word_gap_clusters("one  "), Vec::<usize>::new());
        assert_eq!(word_gap_clusters(""), Vec::<usize>::new());
        // Non-breaking and typographic spaces are Unicode whitespace.
        assert_eq!(word_gap_clusters("one\u{00a0}two"), vec![3]);
        assert_eq!(word_gap_clusters("one\u{2003}two"), vec![3]);
        // A newline is a paragraph boundary, not an inter-word gap.
        assert_eq!(word_gap_clusters("one two\nthree four"), vec![3, 13]);
    }

    #[test]
    fn word_spacing_extends_advances_only_after_interword_whitespace() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping word-spacing advance test: no Unicode system font");
            return;
        };
        let options = rtl_options();
        let baseline = [0.0, 20.0];
        let word = TextSpacing {
            character_spacing: 0.0,
            word_spacing: 5.0,
            line_spacing: 1.0,
        };
        let text = "one two three";
        let legacy = font.prepare_bidi(text, baseline, options, 8).unwrap();
        let spaced = font
            .prepare_bidi_with_spacing(text, baseline, options, 8, word)
            .unwrap();
        assert_eq!(legacy.glyphs().len(), spaced.glyphs().len());
        assert!(
            (spaced.advance()[0] - legacy.advance()[0] - 10.0).abs() < 0.01,
            "two inter-word gaps must add two word spaces"
        );
        for (old, new) in legacy.glyphs().iter().zip(spaced.glyphs()) {
            assert_eq!(old.cluster, new.cluster);
            let gaps = [3_usize, 7]
                .iter()
                .filter(|gap| **gap < old.cluster as usize)
                .count();
            assert!(
                (new.origin[0] - old.origin[0] - 5.0 * gaps as f32).abs() < 0.01,
                "cluster {} moved to {} from {}",
                old.cluster,
                new.origin[0],
                old.origin[0]
            );
        }

        // One extra gap per whitespace cluster, never for edges.
        for (sample, gaps) in [("one  two", 1.0), ("  one two ", 1.0), ("one two ", 1.0)] {
            let old = font.prepare_bidi(sample, baseline, options, 8).unwrap();
            let new = font
                .prepare_bidi_with_spacing(sample, baseline, options, 8, word)
                .unwrap();
            assert!(
                (new.advance()[0] - old.advance()[0] - 5.0 * gaps).abs() < 0.01,
                "{sample:?}"
            );
        }
        // The single-direction `prepare_with_spacing` entry point uses the
        // same word-gap advance.
        let plain_once = font.prepare("one two", baseline, options).unwrap();
        let word_once = font
            .prepare_with_spacing("one two", baseline, options, word)
            .unwrap();
        assert!((word_once.advance()[0] - plain_once.advance()[0] - 5.0).abs() < 0.01);
        // Non-breaking space is Unicode whitespace and receives the gap.
        let old = font
            .prepare_bidi("one\u{00a0}two", baseline, options, 8)
            .unwrap();
        let new = font
            .prepare_bidi_with_spacing("one\u{00a0}two", baseline, options, 8, word)
            .unwrap();
        assert!((new.advance()[0] - old.advance()[0] - 5.0).abs() < 0.01);
    }

    #[test]
    fn word_spacing_drives_wrap_measurement_and_caret_click_boundaries() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping word-spacing wrap test: no Unicode system font");
            return;
        };
        let options = rtl_options();
        let baseline = [0.0, 20.0];
        let spacing = TextSpacing {
            character_spacing: 0.0,
            word_spacing: 5.0,
            line_spacing: 1.0,
        };
        let text = "one two three";
        let legacy = font.prepare_bidi(text, baseline, options, 8).unwrap();
        let spaced = font
            .prepare_bidi_with_spacing(text, baseline, options, 8, spacing)
            .unwrap();
        let old_boundaries = legacy.caret_boundaries(text).unwrap();
        let new_boundaries = spaced.caret_boundaries(text).unwrap();
        assert_eq!(old_boundaries.len(), new_boundaries.len());
        for ((old_byte, old_x), (new_byte, new_x)) in old_boundaries.iter().zip(&new_boundaries) {
            assert_eq!(old_byte, new_byte);
            let gaps = [3_usize, 7].iter().filter(|gap| **gap < *old_byte).count();
            assert!(
                (new_x - old_x - 5.0 * gaps as f32).abs() < 0.01,
                "boundary {old_byte}"
            );
        }
        assert_eq!(
            spaced.caret_click_boundaries(text),
            Some(new_boundaries.clone())
        );
        for byte in 0..=text.len() {
            let old_x = legacy.caret_x(text, byte).unwrap();
            let new_x = spaced.caret_x(text, byte).unwrap();
            let gaps = [3_usize, 7].iter().filter(|gap| **gap <= byte).count();
            assert!(
                (new_x - old_x - 5.0 * gaps as f32).abs() < 0.01,
                "caret byte {byte}: {old_x} -> {new_x}"
            );
        }
        let positions = spaced.caret_positions(text).unwrap();
        assert_eq!(positions.len(), text.chars().count() + 1);
        assert!(positions.iter().all(|(_, x)| x.is_finite()));

        // The single unspaced line exactly fits max_width; two extra word
        // spaces push the same text into the wrapped paragraph path.
        let max_width = legacy.advance()[0] + 0.25;
        let single = font
            .prepare_paragraph(text, baseline, options, max_width, 8)
            .unwrap();
        let wrapped = font
            .prepare_paragraph_with_spacing(text, baseline, options, max_width, 8, spacing)
            .unwrap();
        let bottom = |run: &TextRun| {
            run.glyphs()
                .iter()
                .map(|glyph| glyph.origin[1])
                .fold(f32::NEG_INFINITY, f32::max)
        };
        assert_eq!(single.glyphs().len(), wrapped.glyphs().len());
        assert!(
            bottom(&wrapped) > bottom(&single) + 1.0,
            "word spacing must participate in wrap measurement"
        );
    }

    #[test]
    fn word_spacing_composes_with_character_and_line_spacing_and_clamps_negative() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping word-spacing composition test: no Unicode system font");
            return;
        };
        let options = rtl_options();
        let baseline = [0.0, 20.0];
        let text = "one two three four";
        let space_only = TextSpacing {
            character_spacing: 0.0,
            word_spacing: 4.0,
            line_spacing: 1.0,
        };
        let char_only = TextSpacing {
            character_spacing: 2.0,
            word_spacing: 0.0,
            line_spacing: 1.0,
        };
        let both = TextSpacing {
            character_spacing: 2.0,
            word_spacing: 4.0,
            line_spacing: 1.0,
        };
        let legacy = font
            .prepare_paragraph(text, baseline, options, 1000.0, 16)
            .unwrap();
        let words = font
            .prepare_paragraph_with_spacing(text, baseline, options, 1000.0, 16, space_only)
            .unwrap();
        let chars = font
            .prepare_paragraph_with_spacing(text, baseline, options, 1000.0, 16, char_only)
            .unwrap();
        let composed = font
            .prepare_paragraph_with_spacing(text, baseline, options, 1000.0, 16, both)
            .unwrap();
        let word_delta = words.advance()[0] - legacy.advance()[0];
        let char_delta = chars.advance()[0] - legacy.advance()[0];
        assert!((word_delta - 12.0).abs() < 0.01, "three gaps: {word_delta}");
        assert!(
            (composed.advance()[0] - legacy.advance()[0] - (word_delta + char_delta)).abs() < 0.01,
            "character and word spacing must add independently"
        );

        // line_spacing still scales paragraph rows after both extra advances.
        let tall = TextSpacing {
            character_spacing: 2.0,
            word_spacing: 4.0,
            line_spacing: 1.5,
        };
        let wrapped = font
            .prepare_paragraph_with_spacing(text, baseline, options, 60.0, 16, both)
            .unwrap();
        let wrapped_tall = font
            .prepare_paragraph_with_spacing(text, baseline, options, 60.0, 16, tall)
            .unwrap();
        let base = paragraph_line_height(20.0);
        let mut rows = false;
        for (plain, scaled) in wrapped.glyphs().iter().zip(wrapped_tall.glyphs()) {
            assert_eq!(plain.cluster, scaled.cluster);
            let delta = scaled.origin[1] - plain.origin[1];
            let row = (delta / (base * 0.5)).round();
            assert!((delta - row * base * 0.5).abs() < 0.01, "row delta {delta}");
            rows |= row >= 1.0;
        }
        assert!(rows, "line_spacing must still move later rows");

        // Negative word spacing tightens; a space advance clamps at zero.
        let line = "one two";
        let legacy = font.prepare_bidi(line, baseline, options, 8).unwrap();
        let space = legacy
            .spans
            .iter()
            .find(|span| span.cluster == 3)
            .expect("space span");
        let space_width = space.end - space.start;
        assert!(space_width > 0.0);
        for word_spacing in [-10.0, -10_000.0] {
            let tight = font
                .prepare_bidi_with_spacing(
                    line,
                    baseline,
                    options,
                    8,
                    TextSpacing {
                        character_spacing: 0.0,
                        word_spacing,
                        line_spacing: 1.0,
                    },
                )
                .unwrap();
            let expected = legacy.advance()[0] - space_width.min(-word_spacing);
            assert!(
                (tight.advance()[0] - expected).abs() < 0.01,
                "word_spacing {word_spacing}: {} against {expected}",
                tight.advance()[0]
            );
            assert!(tight.advance()[0] >= 0.0);
            assert_eq!(tight.glyphs().len(), legacy.glyphs().len());
            assert!(tight.caret_positions(line).is_some());
        }
    }

    #[test]
    fn word_spacing_applies_to_fallback_and_editable_windows() {
        let (axis, hack, options) = editable_fonts();
        let baseline = [0.0, 22.0];
        let spacing = TextSpacing {
            character_spacing: 0.0,
            word_spacing: 4.0,
            line_spacing: 1.0,
        };
        let text = "AЖB CЖD";
        let legacy = axis
            .prepare_fallback(text, baseline, options, &[&hack], 8)
            .unwrap();
        let spaced = axis
            .prepare_fallback_with_spacing(text, baseline, options, &[&hack], 8, spacing)
            .unwrap();
        assert_eq!(word_gap_clusters(text), vec![4]);
        assert!(
            (spaced.advance()[0] - legacy.advance()[0] - 4.0).abs() < 0.01,
            "fallback word gap"
        );
        for (old, new) in legacy.glyphs().iter().zip(spaced.glyphs()) {
            assert_eq!(old.cluster, new.cluster);
            let shift = if old.cluster > 4 { 4.0 } else { 0.0 };
            assert!((new.origin[0] - old.origin[0] - shift).abs() < 0.01);
        }

        // Fallback paragraph wrapping observes word spacing too.
        let max_width = legacy.advance()[0] + 0.25;
        let single = axis
            .prepare_paragraph_fallback(text, baseline, options, &[&hack], max_width, 8)
            .unwrap();
        let wrapped = axis
            .prepare_paragraph_fallback_with_spacing(
                text,
                baseline,
                options,
                &[&hack],
                max_width,
                8,
                spacing,
            )
            .unwrap();
        let bottom = |run: &TextRun| {
            run.glyphs()
                .iter()
                .map(|glyph| glyph.origin[1])
                .fold(f32::NEG_INFINITY, f32::max)
        };
        assert!(
            bottom(&wrapped) > bottom(&single) + 1.0,
            "fallback paragraph word spacing must affect wrapping"
        );

        // Editable window: advances, caret mapping and scroll shift.
        let line = EditableLine {
            text: "one two",
            cursor: 7,
            width: 500.0,
        };
        let editable_legacy = axis.prepare_editable(line, baseline, options, &[]).unwrap();
        let editable = axis
            .prepare_editable_with_spacing(line, baseline, options, &[], spacing)
            .unwrap();
        assert!(
            (editable.advance()[0] - editable_legacy.advance()[0] - 4.0).abs() < 0.01,
            "editable advance"
        );
        let old_x = editable_legacy.caret_x("one two", 4).unwrap();
        let new_x = editable.caret_x("one two", 4).unwrap();
        assert!((new_x - old_x - 4.0).abs() < 0.01, "editable caret mapping");

        let text = "one two three";
        let narrow = EditableLine {
            text,
            cursor: text.len(),
            width: 40.0,
        };
        let narrow_legacy = axis
            .prepare_editable(narrow, baseline, options, &[])
            .unwrap();
        let narrow_spaced = axis
            .prepare_editable_with_spacing(narrow, baseline, options, &[], spacing)
            .unwrap();
        let leftmost = |run: &TextRun| {
            run.glyphs()
                .iter()
                .map(|glyph| glyph.origin[0])
                .fold(f32::INFINITY, f32::min)
        };
        assert!(
            leftmost(&narrow_spaced) < leftmost(&narrow_legacy) - 1.0,
            "word spacing must participate in editable window scrolling"
        );
        assert!(narrow_spaced.advance()[0].is_finite());
        assert!(narrow_spaced.caret_x(text, text.len()).is_some());
    }

    fn sized_bytes(text: &str, overrides: &[(usize, usize, f32)], base: f32) -> Vec<f32> {
        let mut sizes = vec![base; text.len()];
        for &(start, end, size) in overrides {
            for slot in &mut sizes[start..end] {
                *slot = size;
            }
        }
        sizes
    }

    fn glyph_geometry(run: &TextRun) -> Vec<([usize; 2], [usize; 2], [u32; 2], u32)> {
        run.glyphs()
            .iter()
            .map(|glyph| {
                (
                    glyph.region.origin,
                    glyph.region.size,
                    glyph.origin.map(f32::to_bits),
                    glyph.cluster,
                )
            })
            .collect()
    }

    #[test]
    fn sized_paragraph_uniform_sizes_match_legacy_geometry_bit_for_bit() {
        let Some(font) = unicode_font() else {
            return;
        };
        let options = rtl_options();
        let spacing = TextSpacing {
            character_spacing: 1.25,
            word_spacing: 2.5,
            line_spacing: 1.5,
        };
        for (text, width, lines) in [
            ("one two three four", 55.0, 8),
            ("one two\nthree", 200.0, 4),
            ("one\u{00a0}two three", 90.0, 5),
            ("", 100.0, 2),
        ] {
            let sizes = vec![options.size; text.len()];
            let baseline = [0.0, options.size];
            let legacy = font
                .prepare_paragraph_with_spacing(text, baseline, options, width, lines, spacing)
                .unwrap();
            let sized = font
                .prepare_sized_paragraph_with_spacing(
                    text, baseline, options, &sizes, width, lines, spacing,
                )
                .unwrap();
            assert_eq!(sized.advance(), legacy.advance(), "text={text:?}");
            assert_eq!(
                sized.atlas().alpha(),
                legacy.atlas().alpha(),
                "text={text:?}"
            );
            assert_eq!(
                glyph_geometry(&sized),
                glyph_geometry(&legacy),
                "text={text:?}"
            );
            assert!(legacy.lines().is_empty());
            assert!(!sized.lines().is_empty());
            for glyph in sized.glyphs() {
                assert!((glyph.line as usize) < sized.lines().len());
            }
        }
        // Multi-line uniform sized runs still report exact line indexes.
        let text = "one two three four";
        let sizes = vec![options.size; text.len()];
        let legacy = font
            .prepare_paragraph_with_spacing(text, [0.0, options.size], options, 55.0, 8, spacing)
            .unwrap();
        let sized = font
            .prepare_sized_paragraph_with_spacing(
                text,
                [0.0, options.size],
                options,
                &sizes,
                55.0,
                8,
                spacing,
            )
            .unwrap();
        assert_eq!(glyph_geometry(&sized), glyph_geometry(&legacy));
        for glyph in sized.glyphs() {
            assert!(
                glyph.line as usize <= sized.lines().len(),
                "glyph line must index the line metrics"
            );
        }
        let mut top = 0.0_f32;
        for line in sized.lines() {
            assert_eq!(line.size.to_bits(), options.size.to_bits());
            assert_eq!(line.baseline.to_bits(), (top + options.size).to_bits());
            assert_eq!(
                line.height.to_bits(),
                spacing.line_height(options.size).to_bits()
            );
            top += line.height;
        }
    }

    #[test]
    fn sized_single_line_uniform_sizes_match_legacy_fallback_bit_for_bit() {
        let Some(font) = unicode_font() else {
            return;
        };
        let options = rtl_options();
        let spacing = TextSpacing {
            character_spacing: -0.25,
            word_spacing: 1.0,
            line_spacing: 1.0,
        };
        for text in ["one two", "abc אבג"] {
            let sizes = vec![options.size; text.len()];
            let baseline = [0.0, options.size];
            let legacy = font
                .prepare_fallback_with_spacing(text, baseline, options, &[], 8, spacing)
                .unwrap();
            let sized = font
                .prepare_sized_fallback_with_spacing(
                    text,
                    baseline,
                    options,
                    &sizes,
                    &[],
                    8,
                    spacing,
                )
                .unwrap();
            assert_eq!(sized.advance(), legacy.advance(), "text={text:?}");
            assert_eq!(glyph_geometry(&sized), glyph_geometry(&legacy));
            assert!(legacy.lines().is_empty());
            assert_eq!(sized.lines().len(), 1);
            assert_eq!(sized.lines()[0].baseline.to_bits(), options.size.to_bits());
            assert_eq!(sized.lines()[0].size.to_bits(), options.size.to_bits());
        }
    }

    #[test]
    fn sized_paragraph_mixed_sizes_share_a_line_baseline_and_use_max_line_size() {
        let Some(font) = unicode_font() else {
            return;
        };
        let options = rtl_options();
        let text = "aa BB cc";
        let sizes = sized_bytes(text, &[(3, 5, 40.0)], options.size);
        let baseline = [0.0, options.size];
        let run = font
            .prepare_sized_paragraph_with_spacing(
                text,
                baseline,
                options,
                &sizes,
                500.0,
                4,
                TextSpacing::NONE,
            )
            .unwrap();
        assert_eq!(run.lines().len(), 1);
        let line = run.lines()[0];
        assert_eq!(line.size.to_bits(), 40.0_f32.to_bits());
        assert_eq!(line.height.to_bits(), paragraph_line_height(40.0).to_bits());
        assert_eq!(line.baseline.to_bits(), 40.0_f32.to_bits());
        assert!(run.glyphs().iter().all(|glyph| glyph.line == 0));
        let big = run
            .glyphs()
            .iter()
            .find(|glyph| glyph.cluster == 3)
            .unwrap();
        let small = run
            .glyphs()
            .iter()
            .find(|glyph| glyph.cluster == 0)
            .unwrap();
        assert!(big.region.size[1] > small.region.size[1]);
        assert!(big.region.size[0] > small.region.size[0]);
        // Flat-bottom letters sit on the shared baseline at their own size:
        // the 40 px glyph's ink top is above the 20 px glyph's, while both
        // bottoms land on the same 40 px baseline.
        assert!(big.origin[1] < small.origin[1]);
        let bottom = |glyph: &PlacedGlyph| glyph.origin[1] + glyph.region.size[1] as f32;
        assert!(
            (bottom(big) - 40.0).abs() <= 2.0,
            "big bottom {}",
            bottom(big)
        );
        assert!(
            (bottom(small) - 40.0).abs() <= 2.0,
            "small bottom {}",
            bottom(small)
        );
        let all_base = font
            .prepare_sized_paragraph_with_spacing(
                text,
                baseline,
                options,
                &vec![options.size; text.len()],
                500.0,
                4,
                TextSpacing::NONE,
            )
            .unwrap();
        assert!(run.advance()[0] > all_base.advance()[0]);
    }

    #[test]
    fn sized_paragraph_wraps_lines_at_max_line_size_and_advances_baselines() {
        let Some(font) = unicode_font() else {
            return;
        };
        let options = rtl_options();
        let text = "aa BB cc DD ee";
        let sizes = sized_bytes(text, &[(3, 5, 40.0), (9, 11, 40.0)], options.size);
        let run = font
            .prepare_sized_paragraph_with_spacing(
                text,
                [0.0, options.size],
                options,
                &sizes,
                90.0,
                8,
                TextSpacing::NONE,
            )
            .unwrap();
        assert!(run.lines().len() >= 2, "the wide spans must force wrapping");
        let mut top = 0.0_f32;
        for (index, line) in run.lines().iter().enumerate() {
            assert_eq!(line.baseline.to_bits(), (top + line.size).to_bits());
            assert_eq!(
                line.height.to_bits(),
                paragraph_line_height(line.size).to_bits()
            );
            let sizes_on_line: Vec<f32> = run
                .glyphs()
                .iter()
                .filter(|glyph| glyph.line as usize == index)
                .map(|glyph| sizes[glyph.cluster as usize])
                .collect();
            let expected = sizes_on_line
                .iter()
                .copied()
                .fold(f32::NEG_INFINITY, f32::max);
            assert_eq!(line.size.to_bits(), expected.to_bits(), "line {index}");
            top += line.height;
        }
        assert!(run.lines().iter().any(|line| line.size == 40.0));
        assert!(run.lines().iter().any(|line| line.size == 20.0));
        // Every glyph's line index points into the metrics and its size is the
        // source size of its cluster.
        for glyph in run.glyphs() {
            assert!((glyph.line as usize) < run.lines().len());
            assert!(sizes[glyph.cluster as usize] > 0.0);
        }
    }

    #[test]
    fn sized_paragraph_spacing_drives_advance_and_line_height() {
        let Some(font) = unicode_font() else {
            return;
        };
        let options = rtl_options();
        let text = "aa BB cc";
        let sizes = sized_bytes(text, &[(3, 5, 40.0)], options.size);
        let baseline = [0.0, options.size];
        let plain = font
            .prepare_sized_paragraph_with_spacing(
                text,
                baseline,
                options,
                &sizes,
                500.0,
                4,
                TextSpacing::NONE,
            )
            .unwrap();
        let spacing = TextSpacing {
            character_spacing: 5.0,
            word_spacing: 7.0,
            line_spacing: 1.5,
        };
        let spaced = font
            .prepare_sized_paragraph_with_spacing(
                text, baseline, options, &sizes, 500.0, 4, spacing,
            )
            .unwrap();
        assert!(spaced.advance()[0] > plain.advance()[0]);
        for line in spaced.lines() {
            assert_eq!(
                line.height.to_bits(),
                (paragraph_line_height(line.size) * 1.5).to_bits()
            );
        }
    }

    #[test]
    fn sized_single_line_fallback_shares_baseline_and_uses_fallback_faces() {
        let (axis, hack, options) = editable_fonts();
        let text = "AЖB";
        let mut sizes = vec![options.size; text.len()];
        for slot in &mut sizes[1..3] {
            *slot = 33.0;
        }
        let baseline = [0.0, options.size];
        let run = axis
            .prepare_sized_fallback_with_spacing(
                text,
                baseline,
                options,
                &sizes,
                &[&hack],
                4,
                TextSpacing::NONE,
            )
            .unwrap();
        assert_eq!(
            run.glyphs()
                .iter()
                .map(|glyph| glyph.cluster)
                .collect::<Vec<_>>(),
            [0, 1, 3]
        );
        assert_eq!(run.lines().len(), 1);
        assert_eq!(run.lines()[0].size.to_bits(), 33.0_f32.to_bits());
        assert_eq!(run.lines()[0].baseline.to_bits(), 33.0_f32.to_bits());
        assert!(run.glyphs().iter().all(|glyph| glyph.line == 0));
        let wide = run
            .glyphs()
            .iter()
            .find(|glyph| glyph.cluster == 1)
            .unwrap();
        let narrow = run
            .glyphs()
            .iter()
            .find(|glyph| glyph.cluster == 0)
            .unwrap();
        assert!(wide.region.size[1] > narrow.region.size[1]);
        // The fallback face still resumes the shared pen baseline.
        assert!(
            run.glyphs()
                .windows(2)
                .all(|pair| pair[0].origin[0] < pair[1].origin[0])
        );
    }

    #[test]
    fn sized_bidi_splits_rtl_visual_runs_by_size_in_visual_order() {
        let Some(font) = unicode_font() else {
            return;
        };
        let options = rtl_options();
        let text = "אבג";
        let sizes = sized_bytes(text, &[(4, 6, 40.0)], options.size);
        let run = font
            .prepare_sized_paragraph_with_spacing(
                text,
                [0.0, options.size],
                options,
                &sizes,
                500.0,
                4,
                TextSpacing::NONE,
            )
            .unwrap();
        assert_eq!(
            run.glyphs()
                .iter()
                .map(|glyph| glyph.cluster)
                .collect::<Vec<_>>(),
            [4, 2, 0],
            "the enlarged last logical character stays leftmost in RTL visual order"
        );
        assert_eq!(run.lines().len(), 1);
        assert_eq!(run.lines()[0].size.to_bits(), 40.0_f32.to_bits());
        assert!(
            run.glyphs()
                .windows(2)
                .all(|pair| pair[0].origin[0] < pair[1].origin[0])
        );
        // Mixed LTR/RTL line: size changes inside the RTL run still keep the
        // surrounding LTR run in place.
        let text = "abc אבג";
        let sizes = sized_bytes(text, &[(0, 3, 30.0), (8, 10, 40.0)], options.size);
        let run = font
            .prepare_sized_paragraph_with_spacing(
                text,
                [0.0, options.size],
                options,
                &sizes,
                500.0,
                4,
                TextSpacing::NONE,
            )
            .unwrap();
        assert_eq!(
            run.glyphs()
                .iter()
                .map(|glyph| glyph.cluster)
                .collect::<Vec<_>>(),
            [0, 1, 2, 8, 6, 4]
        );
    }

    #[test]
    fn sized_layout_validates_sizes_and_budgets() {
        let Some(font) = unicode_font() else {
            return;
        };
        let options = rtl_options();
        let baseline = [0.0, options.size];
        assert!(matches!(
            font.prepare_sized_paragraph_with_spacing(
                "ab",
                baseline,
                options,
                &[20.0],
                100.0,
                2,
                TextSpacing::NONE
            ),
            Err(TextError::InvalidSize)
        ));
        assert!(matches!(
            font.prepare_sized_paragraph_with_spacing(
                "ab",
                baseline,
                options,
                &[20.0, 0.0],
                100.0,
                2,
                TextSpacing::NONE
            ),
            Err(TextError::InvalidSize)
        ));
        assert!(matches!(
            font.prepare_sized_paragraph_with_spacing(
                "ab",
                baseline,
                options,
                &[20.0, f32::NAN],
                100.0,
                2,
                TextSpacing::NONE
            ),
            Err(TextError::InvalidSize)
        ));
        assert!(matches!(
            font.prepare_sized_paragraph_with_spacing(
                "ab",
                baseline,
                options,
                &[20.0, 20.0],
                100.0,
                0,
                TextSpacing::NONE
            ),
            Err(TextError::InvalidSize)
        ));
        let text = "one two three";
        let sizes = vec![20.0; text.len()];
        assert!(matches!(
            font.prepare_sized_paragraph_with_spacing(
                text,
                baseline,
                options,
                &sizes,
                30.0,
                1,
                TextSpacing::NONE
            ),
            Err(TextError::Capacity)
        ));
        assert!(matches!(
            font.prepare_sized_fallback_with_spacing(
                "a\nb",
                baseline,
                options,
                &[20.0; 3],
                &[],
                4,
                TextSpacing::NONE
            ),
            Err(TextError::InvalidSize)
        ));
        let rtl = "אבג";
        let rtl_sizes = vec![20.0; rtl.len()];
        assert!(matches!(
            font.prepare_sized_paragraph_fallback_with_spacing(
                rtl,
                baseline,
                options,
                &rtl_sizes,
                &[],
                100.0,
                4,
                TextSpacing::NONE
            ),
            Err(TextError::InvalidSize)
        ));
    }

    #[test]
    fn sized_paragraph_fallback_chooses_faces_and_sizes_per_character() {
        let (axis, hack, options) = editable_fonts();
        let text = "AЖB AЖB";
        let mut sizes = vec![options.size; text.len()];
        for slot in &mut sizes[6..8] {
            *slot = 33.0;
        }
        let run = axis
            .prepare_sized_paragraph_fallback_with_spacing(
                text,
                [0.0, options.size],
                options,
                &sizes,
                &[&hack],
                500.0,
                4,
                TextSpacing::NONE,
            )
            .unwrap();
        assert_eq!(run.lines().len(), 1);
        assert_eq!(run.lines()[0].size.to_bits(), 33.0_f32.to_bits());
        assert_eq!(run.lines()[0].baseline.to_bits(), 33.0_f32.to_bits());
        assert_eq!(
            run.glyphs()
                .iter()
                .map(|glyph| glyph.cluster)
                .collect::<Vec<_>>(),
            [0, 1, 3, 5, 6, 8]
        );
        let big = run
            .glyphs()
            .iter()
            .find(|glyph| glyph.cluster == 6)
            .unwrap();
        let small = run
            .glyphs()
            .iter()
            .find(|glyph| glyph.cluster == 1)
            .unwrap();
        assert!(big.region.size[1] > small.region.size[1]);
        assert!(
            run.glyphs()
                .windows(2)
                .all(|pair| pair[0].origin[0] < pair[1].origin[0])
        );
    }

    #[test]
    fn sized_run_checkpoint_roundtrips_lines_and_legacy_runs_omit_them() {
        let Some(font) = unicode_font() else {
            return;
        };
        let options = rtl_options();
        let text = "aa BB cc";
        let sizes = sized_bytes(text, &[(3, 5, 40.0)], options.size);
        let run = font
            .prepare_sized_paragraph_with_spacing(
                text,
                [0.0, options.size],
                options,
                &sizes,
                500.0,
                4,
                TextSpacing::NONE,
            )
            .unwrap();
        let checkpoint = run.checkpoint();
        assert_eq!(checkpoint.lines.len(), 1);
        assert!(checkpoint.glyphs.iter().all(|glyph| glyph.line.is_some()));
        let restored = checkpoint.prepare(512 * 256, 1024).unwrap();
        assert_eq!(restored.lines(), run.lines());
        assert_eq!(restored.glyphs(), run.glyphs());
        assert_eq!(restored.checkpoint(), checkpoint);
        // A glyph without its line index is rejected on a mixed-size run.
        let mut tampered = checkpoint.clone();
        tampered.glyphs[0].line = None;
        assert!(matches!(
            tampered.prepare(512 * 256, 1024),
            Err(TextError::InvalidSize)
        ));
        let legacy = font
            .prepare_paragraph_with_spacing(
                text,
                [0.0, options.size],
                options,
                500.0,
                4,
                TextSpacing::NONE,
            )
            .unwrap();
        let legacy_checkpoint = legacy.checkpoint();
        assert!(legacy_checkpoint.lines.is_empty());
        assert!(
            legacy_checkpoint
                .glyphs
                .iter()
                .all(|glyph| glyph.line.is_none())
        );
        let restored_legacy = legacy_checkpoint.prepare(512 * 256, 1024).unwrap();
        assert!(restored_legacy.lines().is_empty());
        assert_eq!(restored_legacy.glyphs(), legacy.glyphs());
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
