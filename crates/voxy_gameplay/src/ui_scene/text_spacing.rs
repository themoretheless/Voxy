//! Unity-style letter and line spacing for authored UI labels.
//!
//! [`UiTextSpacing`] is an optional component on the same `UiElement` node as
//! the text it adjusts. Extraction copies it into the accepted snapshot and
//! `prepare_ui_text*` turns it into `voxy_text::TextSpacing`; without the
//! component the legacy layout stays bit-identical. A textless element is a
//! validated no-op.
use super::{UiElement, UiElementSnapshot};
use crate::GameplayError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use voxy_scene::{NodeId, SceneGraph};

pub const UI_TEXT_SPACING_SCHEMA: &str = "game.ui-text-spacing.v1";

/// Minimum paragraph line-height multiplier.
pub const MIN_UI_TEXT_LINE_SPACING: f32 = 0.5;
/// Maximum paragraph line-height multiplier.
pub const MAX_UI_TEXT_LINE_SPACING: f32 = 3.0;
/// Minimum extra advance per shaped glyph in logical pixels.
pub const MIN_UI_TEXT_CHARACTER_SPACING: f32 = -10.0;
/// Maximum extra advance per shaped glyph in logical pixels.
pub const MAX_UI_TEXT_CHARACTER_SPACING: f32 = 50.0;
/// Minimum extra advance after each inter-word whitespace cluster in logical pixels.
pub const MIN_UI_TEXT_WORD_SPACING: f32 = -10.0;
/// Maximum extra advance after each inter-word whitespace cluster in logical pixels.
pub const MAX_UI_TEXT_WORD_SPACING: f32 = 50.0;

fn default_line_spacing() -> f32 {
    1.0
}

fn default_character_spacing() -> f32 {
    0.0
}

fn default_word_spacing() -> f32 {
    0.0
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero_f32(value: &f32) -> bool {
    *value == 0.0
}

/// Unity-style spacing applied to one element's text layout.
///
/// `line_spacing` multiplies the paragraph line height (`0.5..=3.0`, default
/// `1.0`); `character_spacing` is the extra logical-pixel advance after every
/// shaped glyph (`-10.0..=50.0`, default `0.0`). Negative character spacing
/// tightens the pen and clamps an effective glyph advance at zero, so the pen
/// never runs backwards. Wrapping, alignment and caret/click metrics use the
/// same effective advances. `word_spacing` (`-10.0..=50.0`, default `0.0`)
/// adds that many logical pixels once after each inter-word Unicode
/// whitespace cluster (a maximal whitespace run strictly between two
/// non-whitespace characters in the shaped line; leading/trailing whitespace
/// gets none), composing additively with `character_spacing` before the
/// zero clamp, and drives the same wrapping, alignment and caret/click
/// metrics. Zero word spacing is skipped on the wire, so snapshots and
/// checkpoints written before the field existed stay byte-identical. Attach
/// to a same-owner `game.ui-element.v1`; textless elements are valid no-ops.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct UiTextSpacing {
    pub line_spacing: f32,
    pub character_spacing: f32,
    #[serde(skip_serializing_if = "is_zero_f32")]
    pub word_spacing: f32,
}

impl Default for UiTextSpacing {
    fn default() -> Self {
        Self {
            line_spacing: default_line_spacing(),
            character_spacing: default_character_spacing(),
            word_spacing: default_word_spacing(),
        }
    }
}

impl UiTextSpacing {
    /// Rejects non-finite or out-of-range spacing.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.line_spacing.is_finite()
            && (MIN_UI_TEXT_LINE_SPACING..=MAX_UI_TEXT_LINE_SPACING).contains(&self.line_spacing)
            && self.character_spacing.is_finite()
            && (MIN_UI_TEXT_CHARACTER_SPACING..=MAX_UI_TEXT_CHARACTER_SPACING)
                .contains(&self.character_spacing)
            && self.word_spacing.is_finite()
            && (MIN_UI_TEXT_WORD_SPACING..=MAX_UI_TEXT_WORD_SPACING).contains(&self.word_spacing)
    }

    /// Converts to the shaping spacing consumed by `voxy_text`.
    #[must_use]
    pub fn shaping(self) -> voxy_text::TextSpacing {
        voxy_text::TextSpacing {
            character_spacing: self.character_spacing,
            word_spacing: self.word_spacing,
            line_spacing: self.line_spacing,
        }
    }
}

impl UiElementSnapshot {
    /// Effective paragraph line height for this label at the authored
    /// `UiText.size`: the base [`voxy_text::paragraph_line_height`] multiplied
    /// by the optional `UiTextSpacing::line_spacing` (one when absent).
    ///
    /// A `game.ui-text-best-fit.v1` label is shaped at a chosen size carried by
    /// `PreparedUiText::font_size`, so hosts and rich-text decorations must use
    /// [`Self::text_line_height_at`] with that effective size instead of this
    /// authored-size value. Without best fit the two are bit-identical.
    #[must_use]
    pub fn text_line_height(&self) -> f32 {
        let size = self.descriptor.text.as_ref().map_or(0.0, |text| text.size);
        self.text_line_height_at(size)
    }

    /// Effective paragraph line height for an arbitrary font `size`: the base
    /// [`voxy_text::paragraph_line_height`] for `size` multiplied by the
    /// optional `UiTextSpacing::line_spacing` (one when absent). Rich-text
    /// underline/strikethrough quads and `UiTextBestFit` height measurement use
    /// this with the effective prepared font size (`PreparedUiText::font_size`).
    #[must_use]
    pub fn text_line_height_at(&self, size: f32) -> f32 {
        self.text_spacing.map_or_else(
            || voxy_text::paragraph_line_height(size),
            |spacing| spacing.shaping().line_height(size),
        )
    }
}

/// Validates every spacing descriptor, active or inactive, requires a
/// same-owner `UiElement`, and returns the accepted map. Textless elements are
/// accepted as no-ops.
pub(super) fn collect(scene: &SceneGraph) -> Result<HashMap<NodeId, UiTextSpacing>, GameplayError> {
    let mut spacings = HashMap::new();
    for (owner, spacing) in scene.components::<UiTextSpacing>() {
        if !spacing.valid() {
            return Err("invalid game.ui-text-spacing.v1 descriptor".into());
        }
        if scene.component::<UiElement>(owner)?.is_none() {
            return Err("game.ui-text-spacing.v1 requires a same-owner game.ui-element.v1".into());
        }
        spacings.insert(owner, *spacing);
    }
    Ok(spacings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_scene::tests::element;
    use crate::{UiText, UiTextAlign, UiTextVAlign, extract_scene_ui};
    use voxy_scene::Transform;

    fn label_scene(spacing: Option<UiTextSpacing>) -> (SceneGraph, NodeId) {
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
        if let Some(spacing) = spacing {
            scene.insert_component(owner, spacing).unwrap();
        }
        (scene, owner)
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "strict serde, bounds, unknown-field and word-spacing checks stay together"
    )]
    fn serde_defaults_bounds_and_roundtrip_are_strict() {
        let parsed: UiTextSpacing = serde_json::from_str("{}").unwrap();
        assert_eq!(parsed, UiTextSpacing::default());
        assert_eq!(parsed.line_spacing, 1.0);
        assert_eq!(parsed.character_spacing, 0.0);
        assert_eq!(parsed.word_spacing, 0.0);
        assert!(parsed.valid());
        assert_eq!(
            serde_json::to_value(parsed).unwrap(),
            serde_json::json!({"line_spacing": 1.0, "character_spacing": 0.0})
        );
        let mut unknown = serde_json::to_value(parsed).unwrap();
        unknown["enabled"] = true.into();
        assert!(serde_json::from_value::<UiTextSpacing>(unknown).is_err());
        let partial: UiTextSpacing = serde_json::from_str(r#"{"line_spacing":2.0}"#).unwrap();
        assert_eq!(partial.line_spacing, 2.0);
        assert_eq!(partial.character_spacing, 0.0);
        let partial: UiTextSpacing = serde_json::from_str(r#"{"character_spacing":-2.5}"#).unwrap();
        assert_eq!(partial.line_spacing, 1.0);
        assert_eq!(partial.character_spacing, -2.5);
        let partial: UiTextSpacing = serde_json::from_str(r#"{"word_spacing":3.5}"#).unwrap();
        assert_eq!(partial.line_spacing, 1.0);
        assert_eq!(partial.character_spacing, 0.0);
        assert_eq!(partial.word_spacing, 3.5);
        // A non-zero word spacing is serialized; the zero default is omitted
        // so existing snapshot/checkpoint JSON stays byte-identical.
        assert_eq!(
            serde_json::to_value(partial).unwrap(),
            serde_json::json!({
                "line_spacing": 1.0,
                "character_spacing": 0.0,
                "word_spacing": 3.5
            })
        );
        for (line, character, word) in [
            (
                MIN_UI_TEXT_LINE_SPACING,
                MIN_UI_TEXT_CHARACTER_SPACING,
                MIN_UI_TEXT_WORD_SPACING,
            ),
            (
                MAX_UI_TEXT_LINE_SPACING,
                MAX_UI_TEXT_CHARACTER_SPACING,
                MAX_UI_TEXT_WORD_SPACING,
            ),
        ] {
            let spacing = UiTextSpacing {
                word_spacing: 0.0,
                line_spacing: line,
                character_spacing: character,
            };
            assert!(spacing.valid(), "{spacing:?}");
            let spacing = UiTextSpacing {
                word_spacing: word,
                ..spacing
            };
            assert!(spacing.valid(), "{spacing:?}");
            let roundtrip: UiTextSpacing =
                serde_json::from_value(serde_json::to_value(spacing).unwrap()).unwrap();
            assert_eq!(roundtrip, spacing);
        }
        for bad in [
            UiTextSpacing {
                line_spacing: 0.49,
                ..Default::default()
            },
            UiTextSpacing {
                line_spacing: 3.01,
                ..Default::default()
            },
            UiTextSpacing {
                line_spacing: f32::NAN,
                ..Default::default()
            },
            UiTextSpacing {
                character_spacing: -10.01,
                ..Default::default()
            },
            UiTextSpacing {
                character_spacing: 50.01,
                ..Default::default()
            },
            UiTextSpacing {
                character_spacing: f32::INFINITY,
                ..Default::default()
            },
            UiTextSpacing {
                word_spacing: -10.01,
                ..Default::default()
            },
            UiTextSpacing {
                word_spacing: 50.01,
                ..Default::default()
            },
            UiTextSpacing {
                word_spacing: f32::NAN,
                ..Default::default()
            },
            UiTextSpacing {
                word_spacing: f32::NEG_INFINITY,
                ..Default::default()
            },
        ] {
            assert!(!bad.valid(), "{bad:?}");
        }
    }

    #[test]
    fn extraction_copies_spacing_and_keeps_legacy_none_exact() {
        let spacing = UiTextSpacing {
            word_spacing: 0.0,
            line_spacing: 1.5,
            character_spacing: 2.0,
        };
        let snapshot = extract_scene_ui(&label_scene(Some(spacing)).0, [200.0, 100.0], 4).unwrap();
        let element = &snapshot.elements[0];
        assert_eq!(element.text_spacing, Some(spacing));
        assert_eq!(element.text_spacing.unwrap().word_spacing, 0.0);
        let worded = UiTextSpacing {
            word_spacing: 4.0,
            ..spacing
        };
        let worded_snapshot =
            extract_scene_ui(&label_scene(Some(worded)).0, [200.0, 100.0], 4).unwrap();
        assert_eq!(worded_snapshot.elements[0].text_spacing, Some(worded));
        assert_eq!(
            worded_snapshot.elements[0].text_line_height().to_bits(),
            element.text_line_height().to_bits(),
            "word spacing does not change paragraph line height"
        );
        assert_eq!(worded.shaping().word_spacing, 4.0);
        assert_eq!(worded.shaping().character_spacing, 2.0);
        assert_eq!(worded.shaping().line_spacing, 1.5);
        assert_eq!(element.text_line_height(), 20.0 * 1.2 * 1.5);
        assert_eq!(
            element.text_line_height_at(10.0).to_bits(),
            (10.0 * 1.2 * 1.5_f32).to_bits()
        );
        assert_eq!(
            element.text_line_height_at(20.0).to_bits(),
            element.text_line_height().to_bits()
        );
        assert_eq!(element.text_align, UiTextAlign::Start);
        assert_eq!(element.text_valign, UiTextVAlign::Top);

        let legacy = extract_scene_ui(&label_scene(None).0, [200.0, 100.0], 4).unwrap();
        assert_eq!(legacy.elements[0].text_spacing, None);
        assert_eq!(legacy.elements[0].text_line_height(), 24.0);

        let defaulted = extract_scene_ui(
            &label_scene(Some(UiTextSpacing::default())).0,
            [200.0, 100.0],
            4,
        )
        .unwrap();
        assert_eq!(
            defaulted.elements[0].text_spacing,
            Some(UiTextSpacing::default())
        );
        assert_eq!(
            defaulted.elements[0].text_line_height().to_bits(),
            legacy.elements[0].text_line_height().to_bits()
        );
    }

    #[test]
    fn spacing_requires_same_owner_element_and_validates_inactive_nodes() {
        let mut missing = SceneGraph::new(1);
        let orphan = missing.spawn(None, Transform::default()).unwrap();
        missing
            .insert_component(orphan, UiTextSpacing::default())
            .unwrap();
        assert!(extract_scene_ui(&missing, [100.0; 2], 4).is_err());
        missing.set_active(orphan, false).unwrap();
        assert!(extract_scene_ui(&missing, [100.0; 2], 4).is_err());

        let (mut invalid, owner) = label_scene(Some(UiTextSpacing {
            word_spacing: 0.0,
            line_spacing: 9.0,
            character_spacing: 0.0,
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
                UiTextSpacing {
                    word_spacing: 0.0,
                    line_spacing: 2.0,
                    character_spacing: 1.0,
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&textless, [100.0; 2], 4).unwrap();
        assert_eq!(snapshot.elements.len(), 1);
        assert!(snapshot.elements[0].descriptor.text.is_none());
        assert!(snapshot.elements[0].text_spacing.is_some());
    }
}
