//! Unity `Text.resizeTextForBestFit`-style auto-sizing for authored UI labels.
//!
//! [`UiTextBestFit`] is an optional component on the same `UiElement` node as
//! the text it sizes. Extraction copies it into the accepted snapshot and
//! `prepare_ui_text*` resolves the largest candidate font size whose shaped run
//! fits the element rectangle; the chosen size is returned on
//! [`crate::PreparedUiText::font_size`] and drives the prepared glyph run,
//! caret/click metrics and rich-text decoration baselines. Without the
//! component the legacy layout uses `UiText.size` bit-for-bit. A textless
//! element is a validated no-op.
use super::{UiElement, UiElementSnapshot};
use crate::GameplayError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use voxy_scene::{NodeId, SceneGraph};
use voxy_text::TextRun;

pub const UI_TEXT_BEST_FIT_SCHEMA: &str = "game.ui-text-best-fit.v1";

/// Minimum allowed best-fit font size in logical pixels.
pub const MIN_UI_TEXT_BEST_FIT_SIZE: f32 = 1.0;
/// Maximum allowed best-fit font size in logical pixels.
pub const MAX_UI_TEXT_BEST_FIT_SIZE: f32 = 128.0;
/// Default smallest best-fit candidate in logical pixels.
pub const DEFAULT_UI_TEXT_BEST_FIT_MIN_SIZE: f32 = 8.0;
/// Default largest best-fit candidate in logical pixels.
pub const DEFAULT_UI_TEXT_BEST_FIT_MAX_SIZE: f32 = 32.0;

fn default_min_size() -> f32 {
    DEFAULT_UI_TEXT_BEST_FIT_MIN_SIZE
}

fn default_max_size() -> f32 {
    DEFAULT_UI_TEXT_BEST_FIT_MAX_SIZE
}

/// Unity `resizeTextForBestFit`-style font-size bounds for one label.
///
/// `min_size` and `max_size` are logical-pixel font sizes in `1.0..=128.0`
/// (defaults `8.0` and `32.0`) and require `min_size <= max_size`. Both are
/// validated even for inactive nodes and textless elements (the component is
/// then a no-op). Attach to a same-owner `game.ui-element.v1`; omitting the
/// component keeps the legacy `UiText.size` contract.
///
/// The candidate list is deterministic and descending: `max_size`, then every
/// integer size strictly between the bounds, then `min_size` (duplicates are
/// never emitted). Integer steps mirror Unity's legacy `resizeTextForBestFit`,
/// while the exact float endpoints are always tried so authored bounds are
/// honored. The largest candidate whose prepared run fits wins; when none fits
/// `min_size` is used and may overflow the rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct UiTextBestFit {
    pub min_size: f32,
    pub max_size: f32,
}

impl Default for UiTextBestFit {
    fn default() -> Self {
        Self {
            min_size: default_min_size(),
            max_size: default_max_size(),
        }
    }
}

impl UiTextBestFit {
    /// Rejects non-finite or out-of-range bounds and `min_size > max_size`.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.min_size.is_finite()
            && (MIN_UI_TEXT_BEST_FIT_SIZE..=MAX_UI_TEXT_BEST_FIT_SIZE).contains(&self.min_size)
            && self.max_size.is_finite()
            && (MIN_UI_TEXT_BEST_FIT_SIZE..=MAX_UI_TEXT_BEST_FIT_SIZE).contains(&self.max_size)
            && self.min_size <= self.max_size
    }

    /// Candidate font sizes in deterministic descending order: `max_size`,
    /// every integer strictly between the bounds (largest first), then
    /// `min_size`. A valid descriptor always yields at least one candidate.
    #[must_use]
    pub fn candidate_sizes(&self) -> Vec<f32> {
        let mut sizes = Vec::new();
        sizes.push(self.max_size);
        if self.min_size < self.max_size {
            let mut integer = self.max_size.floor();
            while integer > self.min_size {
                if integer < self.max_size && integer > self.min_size {
                    sizes.push(integer);
                }
                integer -= 1.0;
            }
            sizes.push(self.min_size);
        }
        sizes
    }
}

/// Number of line rows rendered by `run`, recovered from the same glyph
/// baseline geometry `rich_text_decorations` uses: a glyph bottom sits on its
/// line baseline (plus at most a descent) so the rounded quotient by the
/// effective line height yields its line index. Empty text renders no line;
/// glyphless non-empty text (for example spaces) still occupies one paragraph
/// line per source paragraph.
pub(crate) fn rendered_line_count(
    run: &TextRun,
    size: f32,
    line_height: f32,
    content: &str,
) -> usize {
    // Multiline editable runs carry exact row geometry (including blank
    // rows), which no glyph-geometry heuristic can recover.
    if let Some(layout) = run.editable_layout() {
        return layout.lines.len();
    }
    // Mixed-size runs carry exact per-glyph line indexes: a glyph's recorded
    // line is its wrapped row, so no ink-geometry rounding is needed.
    if !run.lines().is_empty() {
        if let Some(line) = run.glyphs().iter().map(|glyph| glyph.line).max() {
            return line as usize + 1;
        }
        return if content.is_empty() {
            0
        } else {
            content.split('\n').count()
        };
    }
    let mut max_line: Option<f32> = None;
    for glyph in run.glyphs() {
        let height = glyph.region.size[1] as f32;
        if height <= 0.0 {
            continue;
        }
        let line = ((glyph.origin[1] + height - size) / line_height)
            .round()
            .max(0.0);
        if line.is_finite() {
            max_line = Some(max_line.map_or(line, |old| old.max(line)));
        }
    }
    match max_line {
        Some(line) => line as usize + 1,
        None if content.is_empty() => 0,
        None => content.split('\n').count(),
    }
}

/// Whether the run shaped at `size` fits the element's authored rectangle.
///
/// The measured line advance width (`TextRun::advance()[0]`, i.e. the widest
/// shaped line after wrapping and character spacing) must not exceed the
/// element rect width, and the rendered block height (`line_count` times the
/// effective [`UiElementSnapshot::text_line_height_at`], including optional
/// `UiTextSpacing::line_spacing`) must not exceed the element rect height.
/// When `game.ui-text-overflow.v1` is present the rendered line count is
/// capped at `max_lines` (the prepared run is already clipped to that many
/// rows), so the height criterion is `min(rendered, max_lines) * line_height
/// <= rect height` and never charges rows that overflow hides.
/// Both comparisons are exact `<=` on `f32` values.
///
/// Mixed-size (`<size=...>`) runs take their line count from the exact
/// per-glyph line indexes and measure block height as the sum of the run's
/// per-line heights (each line is as tall as its largest glyph size). Best-fit
/// candidates still scale only the base `UiText.size`; `<size>` overrides are
/// absolute and stay unchanged in every candidate. Uniform runs keep the
/// legacy `line_count * line_height` arithmetic bit-for-bit.
pub(crate) fn fits(element: &UiElementSnapshot, run: &TextRun, size: f32) -> bool {
    let [_, _, width, height] = element.rect;
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return false;
    }
    let advance = run.advance()[0];
    if advance > width || advance.is_nan() {
        return false;
    }
    let line_height = element.text_line_height_at(size);
    if !line_height.is_finite() || line_height <= 0.0 {
        return false;
    }
    let content = element
        .descriptor
        .text
        .as_ref()
        .map_or("", |text| text.content.as_str());
    let mut line_count = rendered_line_count(run, size, line_height, content);
    if let Some(overflow) = element.text_overflow {
        line_count = line_count.min(overflow.max_lines as usize);
    }
    if run.lines().is_empty() {
        return (line_count as f32) * line_height <= height;
    }
    // Mixed-size lines have their own height (largest size on each line), so
    // the block is the sum of the rendered line heights. The legacy branch
    // above keeps `line_count * line_height` bit-for-bit.
    let block_height: f32 = run
        .lines()
        .iter()
        .take(line_count)
        .map(|line| line.height)
        .sum();
    block_height.is_finite() && block_height <= height
}

/// Validates every best-fit descriptor, active or inactive, requires a
/// same-owner `UiElement`, and returns the accepted map. Textless elements are
/// accepted as no-ops.
pub(super) fn collect(scene: &SceneGraph) -> Result<HashMap<NodeId, UiTextBestFit>, GameplayError> {
    let mut best_fits = HashMap::new();
    for (owner, best_fit) in scene.components::<UiTextBestFit>() {
        if !best_fit.valid() {
            return Err("invalid game.ui-text-best-fit.v1 descriptor".into());
        }
        if scene.component::<UiElement>(owner)?.is_none() {
            return Err("game.ui-text-best-fit.v1 requires a same-owner game.ui-element.v1".into());
        }
        best_fits.insert(owner, *best_fit);
    }
    Ok(best_fits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_scene::tests::element;
    use crate::{UiText, extract_scene_ui};
    use voxy_scene::Transform;

    fn label_scene(best_fit: Option<UiTextBestFit>) -> (SceneGraph, NodeId) {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut value = element(None);
        value.text = Some(UiText {
            font: "interface".into(),
            content: "one two".into(),
            size: 20.0,
            color: [1.0; 4],
        });
        scene.insert_component(owner, value).unwrap();
        if let Some(best_fit) = best_fit {
            scene.insert_component(owner, best_fit).unwrap();
        }
        (scene, owner)
    }

    #[test]
    fn serde_defaults_bounds_and_unknown_fields_are_strict() {
        let parsed: UiTextBestFit = serde_json::from_str("{}").unwrap();
        assert_eq!(parsed, UiTextBestFit::default());
        assert_eq!(parsed.min_size, 8.0);
        assert_eq!(parsed.max_size, 32.0);
        assert!(parsed.valid());
        assert_eq!(
            serde_json::to_value(parsed).unwrap(),
            serde_json::json!({"min_size": 8.0, "max_size": 32.0})
        );
        let partial: UiTextBestFit = serde_json::from_str(r#"{"min_size":10.0}"#).unwrap();
        assert_eq!(partial.min_size, 10.0);
        assert_eq!(partial.max_size, 32.0);
        let partial: UiTextBestFit = serde_json::from_str(r#"{"max_size":20.0}"#).unwrap();
        assert_eq!(partial.min_size, 8.0);
        assert_eq!(partial.max_size, 20.0);
        let mut unknown = serde_json::to_value(parsed).unwrap();
        unknown["enabled"] = true.into();
        assert!(serde_json::from_value::<UiTextBestFit>(unknown).is_err());

        for (min, max) in [
            (MIN_UI_TEXT_BEST_FIT_SIZE, MIN_UI_TEXT_BEST_FIT_SIZE),
            (MIN_UI_TEXT_BEST_FIT_SIZE, MAX_UI_TEXT_BEST_FIT_SIZE),
            (MAX_UI_TEXT_BEST_FIT_SIZE, MAX_UI_TEXT_BEST_FIT_SIZE),
            (8.0, 32.0),
            (8.5, 9.0),
        ] {
            let best_fit = UiTextBestFit {
                min_size: min,
                max_size: max,
            };
            assert!(best_fit.valid(), "{best_fit:?}");
            let roundtrip: UiTextBestFit =
                serde_json::from_value(serde_json::to_value(best_fit).unwrap()).unwrap();
            assert_eq!(roundtrip, best_fit);
        }
        for bad in [
            UiTextBestFit {
                min_size: 0.99,
                ..Default::default()
            },
            UiTextBestFit {
                max_size: 128.01,
                ..Default::default()
            },
            UiTextBestFit {
                min_size: f32::NAN,
                ..Default::default()
            },
            UiTextBestFit {
                max_size: f32::INFINITY,
                ..Default::default()
            },
            UiTextBestFit {
                min_size: 24.0,
                max_size: 16.0,
            },
        ] {
            assert!(!bad.valid(), "{bad:?}");
        }
    }

    #[test]
    fn candidate_sizes_are_descending_deterministic_and_include_endpoints() {
        let default = UiTextBestFit::default().candidate_sizes();
        assert_eq!(default.len(), 25);
        assert_eq!(default.first(), Some(&32.0));
        assert_eq!(default.last(), Some(&8.0));
        assert!(default.windows(2).all(|pair| pair[0] > pair[1]));
        for (index, size) in default.iter().enumerate() {
            assert_eq!(*size, 32.0 - index as f32);
        }

        assert_eq!(
            UiTextBestFit {
                min_size: 8.5,
                max_size: 12.0,
            }
            .candidate_sizes(),
            vec![12.0, 11.0, 10.0, 9.0, 8.5]
        );
        assert_eq!(
            UiTextBestFit {
                min_size: 8.2,
                max_size: 8.8,
            }
            .candidate_sizes(),
            vec![8.8, 8.2]
        );
        assert_eq!(
            UiTextBestFit {
                min_size: 12.0,
                max_size: 12.0,
            }
            .candidate_sizes(),
            vec![12.0]
        );
        assert_eq!(
            UiTextBestFit {
                min_size: 8.0,
                max_size: 10.5,
            }
            .candidate_sizes(),
            vec![10.5, 10.0, 9.0, 8.0]
        );
        let full = UiTextBestFit {
            min_size: MIN_UI_TEXT_BEST_FIT_SIZE,
            max_size: MAX_UI_TEXT_BEST_FIT_SIZE,
        }
        .candidate_sizes();
        assert_eq!(full.len(), 128);
        assert_eq!(full.first(), Some(&128.0));
        assert_eq!(full.last(), Some(&1.0));
    }

    #[test]
    fn extraction_copies_best_fit_and_keeps_legacy_none_exact() {
        let best_fit = UiTextBestFit {
            min_size: 10.0,
            max_size: 24.0,
        };
        let snapshot = extract_scene_ui(&label_scene(Some(best_fit)).0, [200.0, 100.0], 4).unwrap();
        assert_eq!(snapshot.elements[0].text_best_fit, Some(best_fit));
        let legacy = extract_scene_ui(&label_scene(None).0, [200.0, 100.0], 4).unwrap();
        assert_eq!(legacy.elements[0].text_best_fit, None);

        let defaulted = extract_scene_ui(
            &label_scene(Some(UiTextBestFit::default())).0,
            [200.0, 100.0],
            4,
        )
        .unwrap();
        assert_eq!(
            defaulted.elements[0].text_best_fit,
            Some(UiTextBestFit::default())
        );
        // Extraction stores the descriptor only; the resolved size is derived
        // by `prepare_ui_text*` and never persisted in the snapshot.
        assert_eq!(
            defaulted.elements[0].descriptor.text.as_ref().unwrap().size,
            20.0
        );
    }

    #[test]
    fn best_fit_requires_same_owner_element_and_validates_inactive_nodes() {
        let mut missing = SceneGraph::new(1);
        let orphan = missing.spawn(None, Transform::default()).unwrap();
        missing
            .insert_component(orphan, UiTextBestFit::default())
            .unwrap();
        assert!(extract_scene_ui(&missing, [100.0; 2], 4).is_err());
        missing.set_active(orphan, false).unwrap();
        assert!(extract_scene_ui(&missing, [100.0; 2], 4).is_err());

        let (mut invalid, owner) = label_scene(Some(UiTextBestFit {
            min_size: 24.0,
            max_size: 16.0,
        }));
        assert!(extract_scene_ui(&invalid, [100.0; 2], 4).is_err());
        invalid.set_active(owner, false).unwrap();
        assert!(extract_scene_ui(&invalid, [100.0; 2], 4).is_err());

        let mut textless = SceneGraph::new(1);
        let node = textless.spawn(None, Transform::default()).unwrap();
        textless.insert_component(node, element(None)).unwrap();
        textless
            .insert_component(
                node,
                UiTextBestFit {
                    min_size: 4.0,
                    max_size: 12.0,
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&textless, [100.0; 2], 4).unwrap();
        assert_eq!(snapshot.elements.len(), 1);
        assert!(snapshot.elements[0].descriptor.text.is_none());
        assert_eq!(
            snapshot.elements[0].text_best_fit,
            Some(UiTextBestFit {
                min_size: 4.0,
                max_size: 12.0,
            })
        );
    }
}
