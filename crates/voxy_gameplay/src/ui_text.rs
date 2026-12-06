//! Unicode run preparation reuses the existing shaper/rasterizer and input owner.
use crate::GameplayError;
use crate::{SceneUiSnapshot, UiText};
use std::{collections::BTreeMap, sync::Arc};
use voxy_assets::{AssetId, ImportInputs};
use voxy_scene::NodeId;
use voxy_text::{FontLimits, RunDirection, RunOptions, TextFont, TextRun};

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
    pub clip: [f32; 4],
    pub source: UiText,
    /// Local baseline starts at (0,size). Equal font/content/size runs share it.
    pub run: Arc<TextRun>,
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

/// Prepares UI text with block-level fallback faces. The first face that covers
/// every character of a block wins; per-glyph fallback is not attempted.
/// # Errors
/// Rejects missing fonts, glyph/atlas/aggregate budgets and shaping errors.
pub fn prepare_ui_text_with_fallbacks<'a>(
    snapshot: &SceneUiSnapshot,
    mut font: impl FnMut(&str) -> Option<&'a TextFont>,
    fallbacks: &[&'a TextFont],
) -> Result<Vec<PreparedUiText>, GameplayError> {
    if snapshot.elements.len() > 128 {
        return Err("UI text element budget".into());
    }
    let mut text_bytes = 0_usize;
    for element in &snapshot.elements {
        if !element.descriptor.valid()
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
    let mut cache: BTreeMap<(&str, &str, u32, u32), Arc<TextRun>> = BTreeMap::new();
    let mut prepared = Vec::with_capacity(snapshot.elements.len());
    let mut total_glyphs = 0_usize;
    let mut atlas_pixels = 0_usize;
    for element in &snapshot.elements {
        let (Some(text), Some(clip)) = (&element.descriptor.text, element.clip) else {
            continue;
        };
        let primary = font(&text.font).ok_or_else(|| format!("missing UI font {}", text.font))?;
        let block_font = if primary.supports_text(&text.content) {
            primary
        } else {
            fallbacks
                .iter()
                .find(|fallback| fallback.supports_text(&text.content))
                .copied()
                .unwrap_or(primary)
        };
        let options = RunOptions {
            size: text.size,
            direction: RunDirection::Guess,
            max_text_bytes: 4096,
            max_glyphs: 1024,
            atlas_size: [512, 256],
            max_atlas_pixels: 512 * 256,
        };
        let max_width = clip[2].max(1.0);
        let key = (
            text.font.as_str(),
            text.content.as_str(),
            text.size.to_bits(),
            max_width.to_bits(),
        );
        let run = if let Some(run) = cache.get(&key) {
            Arc::clone(run)
        } else {
            let single_line = if text.content.contains('\n') {
                None
            } else {
                Some(
                    primary
                        .prepare_fallback(&text.content, [0.0, text.size], options, fallbacks, 64)
                        .map_err(|error| format!("UI text: {error}"))?,
                )
            };
            let run = match single_line {
                Some(run) if run.advance()[0] <= max_width => run,
                _ => block_font
                    .prepare_paragraph(&text.content, [0.0, text.size], options, max_width, 16)
                    .map_err(|error| format!("UI text: {error}"))?,
            };
            atlas_pixels = atlas_pixels
                .checked_add(run.atlas().alpha().len())
                .ok_or("UI atlas budget overflow")?;
            if atlas_pixels > 16 * 1024 * 1024 {
                return Err("UI text aggregate budget".into());
            }
            let run = Arc::new(run);
            cache.insert(key, Arc::clone(&run));
            run
        };
        total_glyphs = total_glyphs
            .checked_add(run.glyphs().len())
            .ok_or("UI glyph budget overflow")?;
        if total_glyphs > 8192 {
            return Err("UI text aggregate budget".into());
        }
        prepared.push(PreparedUiText {
            owner: element.owner,
            origin: [element.rect[0], element.rect[1]],
            clip,
            source: text.clone(),
            run,
        });
    }
    Ok(prepared)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{UiElement, UiText};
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
}
