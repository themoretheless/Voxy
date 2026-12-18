//! Unity-style `AspectRatioFitter` rect policy for authored UI elements.
//!
//! [`UiAspectRatioFitter`] is an optional component on a same-owner
//! `game.ui-element.v1`. It never mutates the authored `UiElement` origin/size:
//! snapshot extraction resolves a fitted viewport-space `rect` after
//! layout-group placement and after the containing element rect chain is
//! known. That fitted rect then drives the element's image, text, clip and
//! pointer region. A UI child's rect is resolved relative to the fitted parent
//! rect because extraction threads the resolved parent chain downwards.
//!
//! Fitting is a post-layout rect adjustment: a fitted element inside a
//! `UiLayoutGroup` keeps the slot assigned to its authored size, and fitting
//! does not re-flow its siblings or auto-size the group. Clipping is unchanged:
//! the element `clip` is still the viewport/ancestor intersection, now using
//! the fitted rect, so `envelope_parent` rectangles remain clipped to their
//! parent and viewport while `fit_in_parent` clips to the fitted rectangle.
use super::UiElement;
use crate::GameplayError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use voxy_scene::{NodeId, SceneGraph};

pub const UI_ASPECT_RATIO_FITTER_SCHEMA: &str = "game.ui-aspect-ratio-fitter.v1";
/// Smallest accepted [`UiAspectRatioFitter::aspect_ratio`] (width / height).
pub const MIN_UI_ASPECT_RATIO: f32 = 0.01;
/// Largest accepted [`UiAspectRatioFitter::aspect_ratio`] (width / height).
pub const MAX_UI_ASPECT_RATIO: f32 = 10_000.0;
/// Default width / height ratio when `aspect_ratio` is omitted.
pub const DEFAULT_UI_ASPECT_RATIO: f32 = 1.0;
/// Largest fitted width or height in logical pixels. When a derived extent
/// would exceed it both axes are scaled by the same factor (so the aspect ratio
/// stays exact): centred modes keep the parent centre, width/height modes keep
/// the top-left corner. Results that still are non-finite or non-positive are
/// ignored (the authored rect is kept unchanged).
pub const MAX_UI_ASPECT_FIT_EXTENT: f32 = 1_000_000.0;

fn default_aspect_ratio() -> f32 {
    DEFAULT_UI_ASPECT_RATIO
}

/// How [`UiAspectRatioFitter`] resolves the fitted element rectangle.
///
/// `width_controls_height` is the default: the top-left corner stays fixed and
/// the height becomes `width / aspect_ratio`. `height_controls_width` keeps
/// the top-left corner and sets `width = height * aspect_ratio`.
/// `fit_in_parent` ignores the authored origin/size and centres the largest
/// aspect-correct rectangle inside the containing `UiElement` rect (or the
/// viewport for a root element); `envelope_parent` centres the smallest
/// aspect-correct rectangle covering that parent rect.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiAspectMode {
    #[default]
    WidthControlsHeight,
    HeightControlsWidth,
    FitInParent,
    EnvelopeParent,
}

/// Unity `AspectRatioFitter`-style rect policy for one `UiElement`.
///
/// `aspect_ratio` is width / height in `0.01..=10000` (default `1.0`) and
/// `mode` defaults to `width_controls_height`; both fields are optional, so
/// `{}` is the default descriptor. Presence enables the policy (there is no
/// extra flag); unknown fields and out-of-range ratios reject. The descriptor
/// is validated even on inactive nodes and requires a same-owner
/// `game.ui-element.v1`; no `UiImage` or text is needed (other content is a
/// no-op and geometry still applies). The derived rect lives only in the
/// extracted snapshot; the authored `UiElement` stays untouched.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct UiAspectRatioFitter {
    #[serde(default = "default_aspect_ratio")]
    pub aspect_ratio: f32,
    pub mode: UiAspectMode,
}

impl Default for UiAspectRatioFitter {
    fn default() -> Self {
        Self {
            aspect_ratio: default_aspect_ratio(),
            mode: UiAspectMode::default(),
        }
    }
}

impl UiAspectRatioFitter {
    /// Rejects non-finite and out-of-range `aspect_ratio` values.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.aspect_ratio.is_finite()
            && (MIN_UI_ASPECT_RATIO..=MAX_UI_ASPECT_RATIO).contains(&self.aspect_ratio)
    }

    /// Resolve the fitted viewport-space rectangle for a pre-fit `rect` whose
    /// containing UI rect is `parent_rect` (the viewport for a root element).
    ///
    /// Returns `None` when the descriptor is invalid, the input rectangle is
    /// not finite/positive, the parent is invalid or zero-sized for the two
    /// parent-relative modes, or the derived rectangle cannot be represented as
    /// finite positive `f32` extents. Callers keep the unmodified rect on
    /// `None` (a no-op). See the module documentation for the exact mode
    /// geometry and [`MAX_UI_ASPECT_FIT_EXTENT`] clamping.
    #[must_use]
    pub fn fitted_rect(&self, rect: [f32; 4], parent_rect: [f32; 4]) -> Option<[f32; 4]> {
        if !self.valid()
            || rect.iter().any(|value| !value.is_finite())
            || rect[2] <= 0.0
            || rect[3] <= 0.0
        {
            return None;
        }
        let aspect = f64::from(self.aspect_ratio);
        let [x, y, width, height] = rect.map(f64::from);
        let (mut left, mut top, mut fitted_width, mut fitted_height) = match self.mode {
            UiAspectMode::WidthControlsHeight => (x, y, width, width / aspect),
            UiAspectMode::HeightControlsWidth => (x, y, height * aspect, height),
            UiAspectMode::FitInParent | UiAspectMode::EnvelopeParent => {
                if parent_rect.iter().any(|value| !value.is_finite()) {
                    return None;
                }
                let [parent_x, parent_y, parent_width, parent_height] = parent_rect.map(f64::from);
                if parent_width <= 0.0 || parent_height <= 0.0 {
                    return None;
                }
                let (width, height) = parent_relative_size(
                    parent_width,
                    parent_height,
                    aspect,
                    self.mode == UiAspectMode::EnvelopeParent,
                );
                (
                    parent_x + (parent_width - width) * 0.5,
                    parent_y + (parent_height - height) * 0.5,
                    width,
                    height,
                )
            }
        };
        // Clamp oversized extents by scaling both axes together so the aspect
        // ratio stays exact. Centred modes keep the parent centre; width/height
        // modes keep the top-left corner by construction.
        let centre_x = left + fitted_width * 0.5;
        let centre_y = top + fitted_height * 0.5;
        let max_extent = f64::from(MAX_UI_ASPECT_FIT_EXTENT);
        let largest = fitted_width.max(fitted_height);
        if !largest.is_finite() {
            return None;
        }
        if largest > max_extent {
            let scale = max_extent / largest;
            fitted_width *= scale;
            fitted_height *= scale;
            if !matches!(
                self.mode,
                UiAspectMode::WidthControlsHeight | UiAspectMode::HeightControlsWidth
            ) {
                left = centre_x - fitted_width * 0.5;
                top = centre_y - fitted_height * 0.5;
            }
        }
        let rect = [
            left as f32,
            top as f32,
            fitted_width as f32,
            fitted_height as f32,
        ];
        if rect.iter().any(|value| !value.is_finite())
            || rect[2] <= 0.0
            || rect[3] <= 0.0
            || !(rect[0] + rect[2]).is_finite()
            || !(rect[1] + rect[3]).is_finite()
        {
            return None;
        }
        Some(rect)
    }
}

/// Largest aspect-correct rect inside (`envelope == false`) or smallest one
/// covering (`envelope == true`) a parent of `parent_width` x `parent_height`.
fn parent_relative_size(
    parent_width: f64,
    parent_height: f64,
    aspect: f64,
    envelope: bool,
) -> (f64, f64) {
    let wider_than_parent = aspect > parent_width / parent_height;
    match (wider_than_parent, envelope) {
        (true, false) => (parent_width, parent_width / aspect),
        (false, false) => (parent_height * aspect, parent_height),
        (true, true) => (parent_height * aspect, parent_height),
        (false, true) => (parent_width, parent_width / aspect),
    }
}

/// Validates every aspect-ratio-fitter descriptor, active or inactive,
/// requires a same-owner `UiElement`, and returns the accepted map.
pub(super) fn collect(
    scene: &SceneGraph,
) -> Result<HashMap<NodeId, UiAspectRatioFitter>, GameplayError> {
    let mut fitters = HashMap::new();
    for (owner, fitter) in scene.components::<UiAspectRatioFitter>() {
        if !fitter.valid() {
            return Err("invalid game.ui-aspect-ratio-fitter.v1 descriptor".into());
        }
        if scene.component::<UiElement>(owner)?.is_none() {
            return Err(
                "game.ui-aspect-ratio-fitter.v1 requires a same-owner game.ui-element.v1".into(),
            );
        }
        fitters.insert(owner, *fitter);
    }
    Ok(fitters)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_scene::tests::element;
    use crate::{UI_ASPECT_RATIO_FITTER_SCHEMA, UiAspectMode as ExportedMode, extract_scene_ui};
    use voxy_scene::Transform;

    fn fitter(aspect_ratio: f32, mode: UiAspectMode) -> UiAspectRatioFitter {
        UiAspectRatioFitter { aspect_ratio, mode }
    }

    fn fitted_scene(
        origin: [f32; 2],
        size: [f32; 2],
        fitter: UiAspectRatioFitter,
    ) -> (SceneGraph, NodeId) {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut value = element(Some("click"));
        value.origin = origin;
        value.size = size;
        scene.insert_component(owner, value).unwrap();
        scene.insert_component(owner, fitter).unwrap();
        (scene, owner)
    }

    fn rect_for(
        viewport: [f32; 2],
        origin: [f32; 2],
        size: [f32; 2],
        fitter: UiAspectRatioFitter,
    ) -> [f32; 4] {
        let (scene, _) = fitted_scene(origin, size, fitter);
        let snapshot = extract_scene_ui(&scene, viewport, 4).unwrap();
        snapshot.elements[0].rect
    }

    fn close(actual: [f32; 4], expected: [f32; 4]) {
        for axis in 0..4 {
            assert!(
                (actual[axis] - expected[axis]).abs() <= 0.001,
                "rect {actual:?} != {expected:?}"
            );
        }
    }

    fn test_font() -> Option<voxy_text::TextFont> {
        let bytes = [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "C:/Windows/Fonts/arial.ttf",
        ]
        .iter()
        .find_map(|path| std::fs::read(path).ok())?;
        voxy_text::TextFont::parse(
            &bytes,
            voxy_text::FontLimits {
                max_font_bytes: 4 * 1024 * 1024,
                max_glyph_pixels: 16384,
                max_size: 128.0,
            },
        )
        .ok()
    }

    #[test]
    fn serde_defaults_bounds_unknown_fields_and_mode_names_are_strict() {
        let default: UiAspectRatioFitter = serde_json::from_str("{}").unwrap();
        assert_eq!(default, UiAspectRatioFitter::default());
        assert_eq!(default.aspect_ratio, 1.0);
        assert_eq!(default.mode, UiAspectMode::WidthControlsHeight);
        assert!(default.valid());
        assert_eq!(
            serde_json::to_value(default).unwrap(),
            serde_json::json!({"aspect_ratio": 1.0, "mode": "width_controls_height"})
        );

        let sample: UiAspectRatioFitter =
            serde_json::from_str(r#"{"aspect_ratio":1.777,"mode":"fit_in_parent"}"#).unwrap();
        assert_eq!(sample.aspect_ratio, 1.777);
        assert_eq!(sample.mode, UiAspectMode::FitInParent);
        assert!(sample.valid());
        let roundtrip: UiAspectRatioFitter =
            serde_json::from_value(serde_json::to_value(sample).unwrap()).unwrap();
        assert_eq!(roundtrip, sample);

        let partial: UiAspectRatioFitter = serde_json::from_str(r#"{"aspect_ratio":2.0}"#).unwrap();
        assert_eq!(partial.mode, UiAspectMode::WidthControlsHeight);
        let partial: UiAspectRatioFitter =
            serde_json::from_str(r#"{"mode":"envelope_parent"}"#).unwrap();
        assert_eq!(partial.aspect_ratio, 1.0);

        for mode in [
            UiAspectMode::WidthControlsHeight,
            UiAspectMode::HeightControlsWidth,
            UiAspectMode::FitInParent,
            UiAspectMode::EnvelopeParent,
        ] {
            let encoded = serde_json::to_value(mode).unwrap();
            assert_eq!(
                serde_json::from_value::<UiAspectMode>(encoded.clone()).unwrap(),
                mode
            );
        }
        assert_eq!(
            serde_json::to_value(UiAspectMode::HeightControlsWidth).unwrap(),
            "height_controls_width"
        );
        assert_eq!(
            serde_json::to_value(UiAspectMode::FitInParent).unwrap(),
            "fit_in_parent"
        );
        assert_eq!(
            serde_json::to_value(UiAspectMode::EnvelopeParent).unwrap(),
            "envelope_parent"
        );

        let mut unknown = serde_json::to_value(sample).unwrap();
        unknown["enabled"] = true.into();
        assert!(serde_json::from_value::<UiAspectRatioFitter>(unknown).is_err());
        assert!(serde_json::from_str::<UiAspectRatioFitter>(r#"{"mode":"stretch"}"#).is_err());
        assert!(serde_json::from_str::<UiAspectRatioFitter>(r#"{"aspect_ratio":"wide"}"#).is_err());

        for aspect_ratio in [
            MIN_UI_ASPECT_RATIO,
            0.5,
            DEFAULT_UI_ASPECT_RATIO,
            1.777,
            MAX_UI_ASPECT_RATIO,
        ] {
            let value = fitter(aspect_ratio, UiAspectMode::FitInParent);
            assert!(value.valid(), "{value:?}");
            let roundtrip: UiAspectRatioFitter =
                serde_json::from_value(serde_json::to_value(value).unwrap()).unwrap();
            assert_eq!(roundtrip, value);
        }
        for aspect_ratio in [
            0.0,
            -1.0,
            0.009,
            10_000.1,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ] {
            assert!(
                !fitter(aspect_ratio, UiAspectMode::WidthControlsHeight).valid(),
                "{aspect_ratio} must be rejected"
            );
        }
        assert_eq!(
            UI_ASPECT_RATIO_FITTER_SCHEMA,
            "game.ui-aspect-ratio-fitter.v1"
        );
        assert_eq!(ExportedMode::default(), UiAspectMode::WidthControlsHeight);
    }

    #[test]
    fn all_four_modes_resolve_rect_geometry_and_keep_authored_descriptor() {
        let viewport = [1000.0, 800.0];
        let origin = [0.1, 0.2];
        let size = [0.5, 0.5];
        // Authored pre-fit rect: [100, 160, 500, 400].
        close(
            rect_for(
                viewport,
                origin,
                size,
                fitter(2.0, UiAspectMode::WidthControlsHeight),
            ),
            [100.0, 160.0, 500.0, 250.0],
        );
        close(
            rect_for(
                viewport,
                origin,
                size,
                fitter(2.0, UiAspectMode::HeightControlsWidth),
            ),
            [100.0, 160.0, 800.0, 400.0],
        );
        // fit_in_parent centres a 1000 x 500 letterbox inside 1000 x 800.
        close(
            rect_for(
                viewport,
                origin,
                size,
                fitter(2.0, UiAspectMode::FitInParent),
            ),
            [0.0, 150.0, 1000.0, 500.0],
        );
        // envelope_parent centres a 1600 x 800 cover rect (clipped later).
        close(
            rect_for(
                viewport,
                origin,
                size,
                fitter(2.0, UiAspectMode::EnvelopeParent),
            ),
            [-300.0, 0.0, 1600.0, 800.0],
        );

        let (scene, owner) = fitted_scene(origin, size, fitter(1.777, UiAspectMode::FitInParent));
        let snapshot = extract_scene_ui(&scene, viewport, 4).unwrap();
        let value = &snapshot.elements[0];
        assert_eq!(value.owner, owner);
        assert_eq!(
            value.aspect_ratio_fitter,
            Some(fitter(1.777, UiAspectMode::FitInParent))
        );
        // Authored geometry is untouched; only the snapshot rect is derived.
        assert_eq!(value.descriptor.origin, origin);
        assert_eq!(value.descriptor.size, size);
        assert_eq!(value.aspect_ratio_fitter.unwrap().aspect_ratio, 1.777);
        let ratio = value.rect[2] / value.rect[3];
        assert!((ratio - 1.777).abs() < 0.001, "ratio {ratio}");
    }

    #[test]
    fn fit_and_envelope_are_centered_and_nested_parents_use_their_rect() {
        let mut scene = SceneGraph::new(4);
        let viewport = [1000.0, 800.0];
        let parent = scene.spawn(None, Transform::default()).unwrap();
        let mut parent_element = element(None);
        parent_element.origin = [0.2, 0.2];
        parent_element.size = [0.5, 0.5];
        scene.insert_component(parent, parent_element).unwrap();
        let child = scene.spawn(Some(parent), Transform::default()).unwrap();
        let mut child_element = element(Some("child"));
        child_element.origin = [0.0, 0.0];
        child_element.size = [0.5, 0.5];
        scene.insert_component(child, child_element).unwrap();
        scene
            .insert_component(child, fitter(1.0, UiAspectMode::FitInParent))
            .unwrap();
        let snapshot = extract_scene_ui(&scene, viewport, 8).unwrap();
        let parent_rect = snapshot
            .elements
            .iter()
            .find(|value| value.owner == parent)
            .unwrap()
            .rect;
        assert_eq!(parent_rect, [200.0, 160.0, 500.0, 400.0]);
        let child_value = snapshot
            .elements
            .iter()
            .find(|value| value.owner == child)
            .unwrap();
        // Parent centre (450, 360), 400 x 400 fitted square.
        close(child_value.rect, [250.0, 160.0, 400.0, 400.0]);
        assert_eq!(child_value.clip, Some([250.0, 160.0, 400.0, 400.0]));

        scene
            .insert_component(child, fitter(1.0, UiAspectMode::EnvelopeParent))
            .unwrap();
        let snapshot = extract_scene_ui(&scene, viewport, 8).unwrap();
        let child_value = snapshot
            .elements
            .iter()
            .find(|value| value.owner == child)
            .unwrap();
        // 500 x 500 cover square centred on the parent, clipped to the parent.
        close(child_value.rect, [200.0, 110.0, 500.0, 500.0]);
        assert_eq!(child_value.clip, Some([200.0, 160.0, 500.0, 400.0]));
    }

    #[test]
    fn root_parent_is_the_viewport_for_both_parent_relative_modes() {
        let viewport = [640.0, 480.0];
        let origin = [0.9, 0.9];
        let size = [0.1, 0.1];
        // Root rect would be [576, 432, 64, 48]; parent-relative modes ignore it.
        close(
            rect_for(
                viewport,
                origin,
                size,
                fitter(3.0, UiAspectMode::FitInParent),
            ),
            [0.0, 133.333_33, 640.0, 213.333_33],
        );
        close(
            rect_for(
                viewport,
                origin,
                size,
                fitter(3.0, UiAspectMode::EnvelopeParent),
            ),
            [-400.0, 0.0, 1440.0, 480.0],
        );
        close(
            rect_for(
                viewport,
                origin,
                size,
                fitter(0.5, UiAspectMode::FitInParent),
            ),
            [200.0, 0.0, 240.0, 480.0],
        );
        close(
            rect_for(
                viewport,
                origin,
                size,
                fitter(0.5, UiAspectMode::EnvelopeParent),
            ),
            [0.0, -400.0, 640.0, 1280.0],
        );
    }

    #[test]
    fn fitted_parent_rect_drives_child_positions_and_clips() {
        let mut scene = SceneGraph::new(2);
        let viewport = [1000.0, 800.0];
        let parent = scene.spawn(None, Transform::default()).unwrap();
        let mut parent_element = element(None);
        parent_element.origin = [0.0, 0.0];
        parent_element.size = [0.5, 0.5];
        scene.insert_component(parent, parent_element).unwrap();
        scene
            .insert_component(parent, fitter(2.0, UiAspectMode::WidthControlsHeight))
            .unwrap();
        let child = scene.spawn(Some(parent), Transform::default()).unwrap();
        let mut child_element = element(None);
        child_element.origin = [0.5, 0.5];
        child_element.size = [0.5, 0.5];
        scene.insert_component(child, child_element).unwrap();
        let snapshot = extract_scene_ui(&scene, viewport, 8).unwrap();
        let parent_value = snapshot
            .elements
            .iter()
            .find(|value| value.owner == parent)
            .unwrap();
        assert_eq!(parent_value.rect, [0.0, 0.0, 500.0, 250.0]);
        let child_value = snapshot
            .elements
            .iter()
            .find(|value| value.owner == child)
            .unwrap();
        // Child origin/size are normalized to the fitted 500 x 250 parent rect.
        assert_eq!(child_value.rect, [250.0, 125.0, 250.0, 125.0]);
        assert_eq!(child_value.clip, Some([250.0, 125.0, 250.0, 125.0]));

        // fit_in_parent on the same parent: [0, 150, 1000, 500]; its child is
        // then normalized to that adjusted parent rect.
        scene
            .insert_component(parent, fitter(2.0, UiAspectMode::FitInParent))
            .unwrap();
        let snapshot = extract_scene_ui(&scene, viewport, 8).unwrap();
        let parent_value = snapshot
            .elements
            .iter()
            .find(|value| value.owner == parent)
            .unwrap();
        assert_eq!(parent_value.rect, [0.0, 150.0, 1000.0, 500.0]);
        let child_value = snapshot
            .elements
            .iter()
            .find(|value| value.owner == child)
            .unwrap();
        assert_eq!(child_value.rect, [500.0, 400.0, 500.0, 250.0]);
    }

    #[test]
    fn clip_is_the_unchanged_viewport_and_ancestor_intersection() {
        let viewport = [1000.0, 800.0];
        // width_controls_height extends past the authored 500 x 400 slot and
        // stays clipped to the viewport / parent.
        let (scene, owner) = fitted_scene(
            [0.0, 0.0],
            [0.5, 0.5],
            fitter(0.5, UiAspectMode::WidthControlsHeight),
        );
        let snapshot = extract_scene_ui(&scene, viewport, 4).unwrap();
        assert_eq!(snapshot.elements[0].rect, [0.0, 0.0, 500.0, 1000.0]);
        assert_eq!(snapshot.elements[0].clip, Some([0.0, 0.0, 500.0, 800.0]));

        let (scene, _) = fitted_scene(
            [0.0, 0.0],
            [0.5, 0.5],
            fitter(2.0, UiAspectMode::EnvelopeParent),
        );
        let snapshot = extract_scene_ui(&scene, viewport, 4).unwrap();
        assert_eq!(snapshot.elements[0].clip, Some([0.0, 0.0, 1000.0, 800.0]));

        let (scene, _) = fitted_scene(
            [0.1, 0.2],
            [0.5, 0.5],
            fitter(2.0, UiAspectMode::FitInParent),
        );
        let snapshot = extract_scene_ui(&scene, viewport, 4).unwrap();
        assert_eq!(snapshot.elements[0].clip, Some([0.0, 150.0, 1000.0, 500.0]));

        // A nested element's clip combines its fitted rect with every ancestor.
        let mut scene = SceneGraph::new(3);
        let parent = scene.spawn(None, Transform::default()).unwrap();
        let mut parent_element = element(None);
        parent_element.origin = [0.1, 0.1];
        parent_element.size = [0.4, 0.4];
        scene.insert_component(parent, parent_element).unwrap();
        let child = scene.spawn(Some(parent), Transform::default()).unwrap();
        let mut child_element = element(None);
        child_element.origin = [0.0, 0.0];
        child_element.size = [1.0, 1.0];
        scene.insert_component(child, child_element).unwrap();
        scene
            .insert_component(child, fitter(0.5, UiAspectMode::HeightControlsWidth))
            .unwrap();
        let snapshot = extract_scene_ui(&scene, viewport, 8).unwrap();
        let child_value = snapshot
            .elements
            .iter()
            .find(|value| value.owner == child)
            .unwrap();
        // Parent rect [100, 80, 400, 320]; child's authored square becomes a
        // 160 x 320 rect anchored at the parent top-left.
        assert_eq!(child_value.rect, [100.0, 80.0, 160.0, 320.0]);
        assert_eq!(child_value.clip, Some([100.0, 80.0, 160.0, 320.0]));
        let _ = owner;
    }

    #[test]
    fn fitted_rect_drives_image_patches_and_prepared_text_geometry() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut value = element(None);
        value.origin = [0.1, 0.1];
        value.size = [0.5, 0.5];
        value.text = Some(crate::UiText {
            font: "interface".into(),
            content: "fit".into(),
            size: 20.0,
            color: [1.0; 4],
        });
        scene.insert_component(owner, value).unwrap();
        scene
            .insert_component(owner, fitter(2.0, UiAspectMode::FitInParent))
            .unwrap();
        scene
            .insert_component(
                owner,
                crate::UiImage {
                    texture: "ui/panel".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [1000.0, 800.0], 4).unwrap();
        let value = &snapshot.elements[0];
        assert_eq!(value.rect, [0.0, 150.0, 1000.0, 500.0]);
        let image = value.image.as_ref().unwrap();
        let patches = image.patches(value.rect, value.clip.unwrap());
        assert_eq!(patches.len(), 1);
        assert_eq!(patches[0].rect, value.rect);

        // Text preparation consumes the fitted rect (origin/clip), not the
        // authored [100, 80, 500, 400] pre-fit slot.
        let Some(font) = test_font() else {
            return;
        };
        let prepared = crate::prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        assert_eq!(prepared.len(), 1);
        assert_eq!(prepared[0].clip, [0.0, 150.0, 1000.0, 500.0]);
        assert_eq!(prepared[0].origin[0], value.rect[0]);
        assert!(
            prepared[0].origin[1] >= value.rect[1]
                && prepared[0].origin[1] < value.rect[1] + value.rect[3]
        );
    }

    #[test]
    fn oversized_fitted_extents_are_clamped_uniformly_and_invalid_inputs_noop() {
        // aspect 10000 envelope of a 1000 x 1000 parent wants 1e7 x 1000; both
        // axes scale down to 1e6 x 100 and keep the parent centre.
        let viewport = [1000.0, 1000.0];
        let rect = rect_for(
            viewport,
            [0.0, 0.0],
            [1.0, 1.0],
            fitter(10_000.0, UiAspectMode::EnvelopeParent),
        );
        close(rect, [-499_500.0, 450.0, 1_000_000.0, 100.0]);
        assert!((rect[2] / rect[3] - 10_000.0).abs() < 1.0);
        // width_controls_height: 16384 wide at aspect 0.01 wants height
        // 1,638,400; both axes scale to 10,000 x 1,000,000 and top-left stays.
        let rect = rect_for(
            [16384.0, 100.0],
            [0.0, 0.0],
            [1.0, 1.0],
            fitter(0.01, UiAspectMode::WidthControlsHeight),
        );
        close(rect, [0.0, 0.0, 10_000.0, 1_000_000.0]);
        // fit_in_parent with a vertical viewport keeps the aspect and centre.
        let rect = rect_for(
            [1000.0, 1000.0],
            [0.0, 0.0],
            [1.0, 1.0],
            fitter(0.01, UiAspectMode::FitInParent),
        );
        close(rect, [495.0, 0.0, 10.0, 1000.0]);
        assert!(rect.iter().all(|value| value.is_finite()));

        let value = fitter(2.0, UiAspectMode::FitInParent);
        assert_eq!(value.fitted_rect([10.0, 20.0, 100.0, 50.0], [0.0; 4]), None);
        assert_eq!(
            value.fitted_rect([10.0, 20.0, 100.0, 50.0], [0.0, 0.0, f32::NAN, 100.0]),
            None
        );
        let no_parent = fitter(2.0, UiAspectMode::WidthControlsHeight);
        assert!(
            no_parent
                .fitted_rect([10.0, 20.0, 100.0, 50.0], [0.0; 4])
                .is_some()
        );
        let invalid = fitter(0.0, UiAspectMode::FitInParent);
        assert_eq!(
            invalid.fitted_rect([0.0, 0.0, 100.0, 100.0], [0.0; 4]),
            None
        );
    }

    #[test]
    fn fitted_rect_drives_caret_layout_origin_and_clip() {
        let Some(font) = test_font() else {
            return;
        };
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut value = element(Some("field"));
        value.origin = [0.25, 0.0];
        value.size = [0.5, 0.5];
        value.text = Some(crate::UiText {
            font: "interface".into(),
            content: "abcd".into(),
            size: 20.0,
            color: [1.0; 4],
        });
        scene.insert_component(owner, value).unwrap();
        scene
            .insert_component(
                owner,
                crate::UiTextInput {
                    text: "abcd".into(),
                    max_bytes: 16,
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(owner, fitter(2.0, UiAspectMode::FitInParent))
            .unwrap();
        let snapshot = extract_scene_ui(&scene, [200.0, 100.0], 4).unwrap();
        // Authored pre-fit rect is [50, 0, 100, 50]; the fitted 2:1 rect
        // covers the 200 x 100 viewport and moves the text origin to x = 0.
        assert_eq!(snapshot.elements[0].rect, [0.0, 0.0, 200.0, 100.0]);
        let prepared =
            crate::prepare_ui_text_at_cursor(&snapshot, |_| Some(&font), Some((owner, 2))).unwrap();
        let layout = crate::TextCaretLayout::from_prepared(&prepared[0]).unwrap();
        assert_eq!(layout.origin_x, 0.0);
        assert_eq!(layout.clip, [0.0, 0.0, 200.0, 100.0]);
        assert!(
            layout
                .boundaries
                .iter()
                .any(|(byte, x)| *byte == 2 && *x > 0.0 && *x < 200.0)
        );
    }

    #[test]
    fn requires_same_owner_element_validates_inactive_and_accepts_no_image_or_text() {
        let mut orphan = SceneGraph::new(1);
        let owner = orphan.spawn(None, Transform::default()).unwrap();
        orphan
            .insert_component(owner, fitter(2.0, UiAspectMode::FitInParent))
            .unwrap();
        assert!(extract_scene_ui(&orphan, [100.0; 2], 4).is_err());
        orphan.set_active(owner, false).unwrap();
        assert!(extract_scene_ui(&orphan, [100.0; 2], 4).is_err());

        let (mut scene, owner) = fitted_scene(
            [0.0, 0.0],
            [0.5, 0.5],
            fitter(2.0, UiAspectMode::FitInParent),
        );
        // Inactive owners are validated too: an invalid ratio still rejects.
        scene
            .insert_component(owner, fitter(0.0, UiAspectMode::FitInParent))
            .unwrap();
        assert!(extract_scene_ui(&scene, [1000.0, 800.0], 4).is_err());
        scene.set_active(owner, false).unwrap();
        assert!(extract_scene_ui(&scene, [1000.0, 800.0], 4).is_err());

        // A plain element without image/text is a valid fitter target; the
        // fitted rect is still derived.
        let (scene, _) = fitted_scene(
            [0.0, 0.0],
            [0.5, 0.5],
            fitter(2.0, UiAspectMode::FitInParent),
        );
        let snapshot = extract_scene_ui(&scene, [1000.0, 800.0], 4).unwrap();
        let value = &snapshot.elements[0];
        assert!(value.image.is_none());
        assert!(value.descriptor.text.is_none());
        assert_eq!(value.rect, [0.0, 150.0, 1000.0, 500.0]);
    }

    #[test]
    fn absent_component_keeps_legacy_rect_clip_and_snapshot_exact() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut value = element(None);
        value.origin = [0.1, 0.2];
        value.size = [0.5, 0.5];
        scene.insert_component(owner, value).unwrap();
        let legacy = extract_scene_ui(&scene, [1000.0, 800.0], 4).unwrap();
        assert_eq!(legacy.elements[0].rect, [100.0, 160.0, 500.0, 400.0]);
        assert_eq!(legacy.elements[0].clip, Some([100.0, 160.0, 500.0, 400.0]));
        assert_eq!(legacy.elements[0].aspect_ratio_fitter, None);

        // Same scene plus a default fitter (aspect 1, width_controls_height)
        // changes height only; the legacy path is the absent case above.
        scene
            .insert_component(owner, UiAspectRatioFitter::default())
            .unwrap();
        let fitted = extract_scene_ui(&scene, [1000.0, 800.0], 4).unwrap();
        assert_eq!(fitted.elements[0].rect, [100.0, 160.0, 500.0, 500.0]);
        assert_eq!(
            fitted.elements[0].aspect_ratio_fitter,
            Some(UiAspectRatioFitter::default())
        );
    }

    #[test]
    fn localized_extraction_keeps_the_same_fitted_rect() {
        let (scene, _) = fitted_scene(
            [0.0, 0.0],
            [0.25, 0.5],
            fitter(2.0, UiAspectMode::FitInParent),
        );
        let viewport = [1000.0, 800.0];
        let plain = extract_scene_ui(&scene, viewport, 4).unwrap();
        let (localized, extras) =
            crate::extract_scene_ui_with_localization(&scene, viewport, 4).unwrap();
        assert_eq!(localized, plain);
        assert_eq!(localized.elements[0].rect, [0.0, 150.0, 1000.0, 500.0]);
        assert!(extras.tooltips.is_empty());
    }
}
