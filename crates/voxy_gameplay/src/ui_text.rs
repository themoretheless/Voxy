//! Unicode run preparation reuses the existing shaper/rasterizer and input owner.
mod tooltip;
use crate::GameplayError;
use crate::{SceneUiSnapshot, UiText, UiTextAlign};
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
    /// Effective font size used to shape `run`: the chosen `UiTextBestFit`
    /// candidate when the element carries `game.ui-text-best-fit.v1`, otherwise
    /// the authored `source.size`. Hosts that derive metrics from the font size
    /// (for example rich-text decoration baselines) must use this value.
    pub font_size: f32,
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
        if !element.descriptor.valid()
            || !crate::rich_text_valid(element)
            || element.text_spacing.is_some_and(|spacing| !spacing.valid())
            || element
                .text_best_fit
                .is_some_and(|best_fit| !best_fit.valid())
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
    let mut cache: BTreeMap<_, Arc<TextRun>> = BTreeMap::new();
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
        let max_width = clip[2].max(1.0);
        let cache_key = |size: f32| {
            (
                text.font.as_str(),
                text.content.as_str(),
                size.to_bits(),
                max_width.to_bits(),
                caret,
                max_glyphs,
                element.text_spacing.map(|spacing| {
                    (
                        spacing.line_spacing.to_bits(),
                        spacing.character_spacing.to_bits(),
                    )
                }),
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
            let key = cache_key(size);
            if let Some(run) = cache.get(&key) {
                if element.text_best_fit.is_none()
                    || index + 1 == candidates.len()
                    || crate::ui_scene::text_best_fit::fits(element, run, size)
                {
                    chosen = Some((size, Arc::clone(run), key));
                    break;
                }
                continue;
            }
            let run = Arc::new(shape_prepared_run(
                text, size, caret, primary, max_glyphs, fallbacks, max_width, spacing,
            )?);
            if element.text_best_fit.is_none()
                || index + 1 == candidates.len()
                || crate::ui_scene::text_best_fit::fits(element, &run, size)
            {
                chosen = Some((size, run, key));
                break;
            }
        }
        let Some((font_size, run, key)) = chosen else {
            return Err("UI text best-fit candidates".into());
        };
        // Only the chosen run enters the shared cache and aggregate budget;
        // rejected candidates are dropped without touching either.
        if let std::collections::btree_map::Entry::Vacant(entry) = cache.entry(key) {
            atlas_pixels = atlas_pixels
                .checked_add(run.atlas().alpha().len())
                .ok_or("UI atlas budget overflow")?;
            if atlas_pixels > 16 * 1024 * 1024 {
                return Err("UI text aggregate budget".into());
            }
            entry.insert(Arc::clone(&run));
        }
        total_glyphs = total_glyphs
            .checked_add(run.glyphs().len())
            .ok_or("UI glyph budget overflow")?;
        if total_glyphs > 8192 {
            return Err("UI text aggregate budget".into());
        }
        let align_offset = aligned_text_offset(element, &run);
        let valign_offset = valigned_text_offset(element, &run);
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
                run,
            },
        ));
    }
    prepared.sort_by_key(|(index, _)| *index);
    Ok(prepared.into_iter().map(|(_, label)| label).collect())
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
) -> Result<TextRun, GameplayError> {
    let options = ui_run_options(size, max_glyphs);
    if let Some(cursor) = caret {
        primary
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
            .map_err(|error| format!("UI field: {error}").into())
    } else {
        prepare_label(text, size, primary, options, fallbacks, max_width, spacing)
    }
}

fn prepare_label(
    text: &UiText,
    size: f32,
    primary: &TextFont,
    options: RunOptions,
    fallbacks: &[&TextFont],
    max_width: f32,
    spacing: TextSpacing,
) -> Result<TextRun, GameplayError> {
    let block_font = if primary.supports_text(&text.content) {
        primary
    } else {
        fallbacks
            .iter()
            .find(|fallback| fallback.supports_text(&text.content))
            .copied()
            .unwrap_or(primary)
    };
    let single_line = if text.content.contains('\n') {
        None
    } else {
        Some(
            primary
                .prepare_fallback_with_spacing(
                    &text.content,
                    [0.0, size],
                    options,
                    fallbacks,
                    64,
                    spacing,
                )
                .map_err(|error| format!("UI text: {error}"))?,
        )
    };
    let run = match single_line {
        Some(run) if run.advance()[0] <= max_width => run,
        _ => block_font
            .prepare_paragraph_with_spacing(
                &text.content,
                [0.0, size],
                options,
                max_width,
                16,
                spacing,
            )
            .map_err(|error| format!("UI text: {error}"))?,
    };
    Ok(run)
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
                line_spacing: 0.25,
                character_spacing: 0.0,
            },
            UiTextSpacing {
                line_spacing: 1.0,
                character_spacing: 60.0,
            },
            UiTextSpacing {
                line_spacing: f32::NAN,
                character_spacing: 0.0,
            },
        ] {
            snapshot.elements[0].text_spacing = Some(bad);
            assert!(prepare_ui_text(&snapshot, |_| Some(&font)).is_err());
        }
        snapshot.elements[0].text_spacing = Some(UiTextSpacing {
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
}
