//! Caret and selection rectangles of the focused text field.
//!
//! The geometry comes from the shaped run of the prepared label, so scrolled,
//! masked and right-to-left fields agree with their glyphs.
//! [`SceneUiRuntime::focused_text_display_cursor`] and
//! [`SceneUiRuntime::text_input_display_selection`] are offsets into the shown
//! text, so a password mask or a placeholder maps the same way.

use crate::{PreparedUiText, SceneUiRuntime, TextCaretLayout};
use voxy_scene::NodeId;

/// Geometry of one focused field's shaped run, in viewport pixels.
#[derive(Clone, Debug)]
struct CaretGeometry {
    /// Text run origin (`element.rect` origin + alignment offset).
    origin: [f32; 2],
    /// Visible text clip `[x, y, width, height]`.
    clip: [f32; 4],
    /// Caret height in pixels (clamped to the clip and the effective prepared
    /// font size, including a chosen best-fit size).
    height: f32,
    /// Full run advance, used when no shaped boundary/glyph matches an offset.
    advance: f32,
    /// Bidi-aware visual `(UTF-8 byte offset, local x)` boundaries from the run.
    carets: Vec<(usize, f32)>,
    /// Legacy shaped glyph `(source cluster byte offset, local x)` fallback.
    positions: Vec<(u32, f32)>,
}

/// One focused text field's caret layout, retained from a prepared label.
#[derive(Clone, Debug)]
pub struct UiCaretOverlay {
    owner: NodeId,
    geometry: CaretGeometry,
    /// Multiline editable row layout when the field wraps; `None` keeps the
    /// legacy single-line caret/selection path.
    multiline: Option<TextCaretLayout>,
    font_size: f32,
}

impl UiCaretOverlay {
    /// Captures the shaped geometry of one prepared label.
    #[must_use]
    pub fn new(label: &PreparedUiText) -> Self {
        let [_, base_y] = label.origin;
        let clip = label.clip;
        let bottom = clip[1] + clip[3];
        let height = label
            .font_size
            .min(bottom - base_y)
            .clamp(1.0, clip[3].max(1.0));
        let carets = label
            .run
            .caret_positions(&label.visible_text)
            .unwrap_or_default();
        let positions = label
            .run
            .glyphs()
            .iter()
            .map(|glyph| (glyph.cluster, glyph.origin[0]))
            .collect();
        Self {
            owner: label.owner,
            geometry: CaretGeometry {
                origin: label.origin,
                clip,
                height,
                advance: label.run.advance()[0],
                carets,
                positions,
            },
            multiline: label
                .run
                .editable_layout()
                .and_then(|_| TextCaretLayout::from_prepared(label)),
            font_size: label.font_size,
        }
    }

    /// Appends this field's caret and selection rectangles when it still owns
    /// text focus in the runtime, the caret before the selection.
    pub fn append(&self, rects: &mut Vec<([f32; 4], [f32; 4])>, ui: &SceneUiRuntime) {
        let Some((focus, cursor)) = ui.focused_text_display_cursor() else {
            return;
        };
        if focus != self.owner {
            return;
        }
        let selection = ui.text_input_display_selection(self.owner);
        if let Some(layout) = &self.multiline
            && let Some(geometry) = layout.multiline_rects(cursor, selection, self.font_size)
        {
            if let Some(caret) = geometry.caret {
                rects.push((caret, [0.95, 0.97, 1.0, 0.95]));
            }
            for rect in geometry.selection {
                rects.push((rect, [0.2, 0.45, 0.85, 0.35]));
            }
            return;
        }
        append_caret_rects(&self.geometry, cursor, selection, rects);
    }
}

/// Appends the caret and (when non-empty) selection rectangles for `cursor`
/// and `selection` display byte offsets into the shared UI rectangle batch.
///
/// The caret is clamped to
/// `clip.right - 2` and skipped when that puts it left of the clip; selection
/// endpoints are clamped into the clip and painted left-to-right. A boundary
/// missing from the bidi-aware table falls back to the next glyph cluster at
/// or after the offset, then to the full run advance.
fn append_caret_rects(
    geometry: &CaretGeometry,
    cursor: usize,
    selection: Option<(usize, usize)>,
    rects: &mut Vec<([f32; 4], [f32; 4])>,
) {
    let clip = geometry.clip;
    if clip.iter().any(|value| !value.is_finite()) || clip[2] <= 0.0 || clip[3] <= 0.0 {
        return;
    }
    let glyph_x = |offset: usize| {
        geometry
            .carets
            .iter()
            .find(|(byte, _)| *byte == offset)
            .map_or_else(
                || {
                    geometry
                        .positions
                        .iter()
                        .find(|(cluster, _)| *cluster as usize >= offset)
                        .map_or(geometry.advance, |(_, x)| *x)
                },
                |(_, x)| *x,
            )
    };
    let [base_x, base_y] = geometry.origin;
    let right = clip[0] + clip[2];
    let height = geometry.height;
    let caret_x = (base_x + glyph_x(cursor)).min(right - 2.0);
    if caret_x >= clip[0] {
        rects.push(([caret_x, base_y, 2.0, height], [0.95, 0.97, 1.0, 0.95]));
    }
    if let Some((start, end)) = selection {
        let x0 = (base_x + glyph_x(start)).clamp(clip[0], right);
        let x1 = (base_x + glyph_x(end)).clamp(clip[0], right);
        if (x1 - x0).abs() > 0.0 {
            rects.push((
                [x0.min(x1), base_y, (x1 - x0).abs(), height],
                [0.2, 0.45, 0.85, 0.35],
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        SceneUiRuntime, UiElement, UiText, UiTextAlign, UiTextAlignment, UiTextBestFit,
        UiTextInput, UiTextVAlign, extract_scene_ui, prepare_ui_text_at_cursor,
    };
    use voxy_scene::{SceneGraph, Transform};

    const VIEWPORT: [f32; 2] = [200.0, 100.0];
    const CARET_COLOR: [f32; 4] = [0.95, 0.97, 1.0, 0.95];
    const SELECTION_COLOR: [f32; 4] = [0.2, 0.45, 0.85, 0.35];

    fn geometry(carets: Vec<(usize, f32)>, positions: Vec<(u32, f32)>) -> CaretGeometry {
        CaretGeometry {
            origin: [20.0, 10.0],
            clip: [10.0, 0.0, 100.0, 30.0],
            height: 24.0,
            advance: 42.0,
            carets,
            positions,
        }
    }

    #[test]
    fn caret_uses_shaped_positions_and_clamps_to_the_right_clip_edge() {
        let mut rects = Vec::new();
        // The boundary at byte 2 maps to local x=50; origin 20 => 70, inside.
        append_caret_rects(
            &geometry(vec![(0, 0.0), (2, 50.0), (4, 130.0)], vec![]),
            2,
            None,
            &mut rects,
        );
        assert_eq!(rects.len(), 1);
        assert_eq!(rects[0].0, [70.0, 10.0, 2.0, 24.0]);
        assert_eq!(rects[0].1, CARET_COLOR);

        // Byte 4 would paint at 20+130=150: clamped to clip.right-2 = 108.
        rects.clear();
        append_caret_rects(
            &geometry(vec![(0, 0.0), (2, 50.0), (4, 130.0)], vec![]),
            4,
            None,
            &mut rects,
        );
        assert_eq!(rects[0].0[0], 108.0);

        // A caret left of the clip is not painted at all.
        rects.clear();
        let hidden = CaretGeometry {
            origin: [-40.0, 10.0],
            ..geometry(vec![(0, 0.0)], vec![])
        };
        append_caret_rects(&hidden, 0, None, &mut rects);
        assert!(rects.is_empty());
    }

    #[test]
    fn selection_is_clamped_painted_left_to_right_after_the_caret() {
        let layout = geometry(vec![(0, 0.0), (1, 25.0), (2, 50.0), (3, 75.0)], vec![]);
        let mut rects = Vec::new();
        append_caret_rects(&layout, 3, Some((1, 3)), &mut rects);
        assert_eq!(rects.len(), 2);
        // Caret first, selection second (painter order).
        assert_eq!(rects[0].1, CARET_COLOR);
        assert_eq!(rects[1].1, SELECTION_COLOR);
        assert_eq!(rects[1].0, [45.0, 10.0, 50.0, 24.0]);

        // A reversed logical selection still paints left-to-right.
        rects.clear();
        append_caret_rects(&layout, 1, Some((3, 1)), &mut rects);
        assert_eq!(rects[1].0, [45.0, 10.0, 50.0, 24.0]);

        // Selection endpoints clamp into the clip.
        rects.clear();
        let clipped = CaretGeometry {
            origin: [20.0, 10.0],
            clip: [10.0, 0.0, 30.0, 30.0],
            ..layout.clone()
        };
        append_caret_rects(&clipped, 0, Some((0, 3)), &mut rects);
        assert_eq!(rects.len(), 2);
        assert_eq!(rects[1].0, [20.0, 10.0, 20.0, 24.0]);

        // Empty selection adds no highlight; zero-width clip adds nothing.
        rects.clear();
        append_caret_rects(&layout, 1, Some((1, 1)), &mut rects);
        assert_eq!(rects.len(), 1);
        rects.clear();
        let zero = CaretGeometry {
            clip: [10.0, 0.0, 0.0, 30.0],
            ..layout
        };
        append_caret_rects(&zero, 1, Some((0, 2)), &mut rects);
        assert!(rects.is_empty());
    }

    #[test]
    fn rtl_caret_boundaries_use_visual_run_edges() {
        // RTL "אבג" logical boundaries: 0 -> right edge (60), 2 -> mid (30),
        // 4 -> left edge (0), 6 -> 0 (visual end).
        let rtl = geometry(vec![(0, 60.0), (2, 30.0), (4, 0.0), (6, 0.0)], vec![]);
        let mut rects = Vec::new();
        append_caret_rects(&rtl, 0, None, &mut rects);
        assert_eq!(
            rects[0].0[0], 80.0,
            "logical start paints at the visual right edge"
        );
        rects.clear();
        append_caret_rects(&rtl, 4, None, &mut rects);
        assert_eq!(
            rects[0].0[0], 20.0,
            "logical end paints at the visual left edge"
        );
        rects.clear();
        append_caret_rects(&rtl, 0, Some((6, 0)), &mut rects);
        assert_eq!(rects[1].0, [20.0, 10.0, 60.0, 24.0]);
    }

    #[test]
    fn missing_boundary_falls_back_to_next_cluster_then_advance() {
        let layout = geometry(vec![(0, 0.0), (4, 40.0)], vec![(0, 0.0), (2, 20.0)]);
        let mut rects = Vec::new();
        // Byte 1 has no bidi boundary: next glyph cluster at/after 1 is 2 -> x=20.
        append_caret_rects(&layout, 1, None, &mut rects);
        assert_eq!(rects[0].0[0], 40.0);
        // Byte 3 falls back to the run advance 42.
        rects.clear();
        append_caret_rects(&layout, 3, None, &mut rects);
        assert_eq!(rects[0].0[0], 62.0);
        // Non-finite clip is rejected instead of producing NaN rectangles.
        rects.clear();
        let invalid = CaretGeometry {
            clip: [f32::NAN, 0.0, 10.0, 10.0],
            ..layout
        };
        append_caret_rects(&invalid, 0, None, &mut rects);
        assert!(rects.is_empty());
    }

    fn test_font() -> Option<voxy_text::TextFont> {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/reference-3d-action/fonts/axis.ttf"
        );
        let bytes = std::fs::read(path).ok()?;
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

    fn text_scene(text: &str) -> (SceneGraph, NodeId) {
        let mut scene = SceneGraph::new(4);
        let field = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                field,
                UiElement {
                    origin: [0.1, 0.2],
                    size: [0.8, 0.4],
                    color: [0.05, 0.08, 0.12, 1.0],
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
                field,
                UiTextInput {
                    text: text.into(),
                    max_bytes: 64,
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                field,
                UiTextAlignment {
                    align: UiTextAlign::Start,
                    vertical: UiTextVAlign::Center,
                },
            )
            .unwrap();
        (scene, field)
    }

    #[test]
    fn caret_layout_reads_the_focused_prepared_field_and_display_selection() {
        let Some(font) = test_font() else {
            eprintln!("skipping caret layout test: no axis.ttf fixture");
            return;
        };
        let (scene, field) = text_scene("Hello");
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert!(ui.focus_owner(field));
        let (owner, cursor) = ui
            .focused_text_display_cursor()
            .expect("focused text cursor");
        assert_eq!(owner, field);
        let snapshot = ui.snapshot_with_text().expect("UI snapshot");
        let label = prepare_ui_text_at_cursor(&snapshot, |_| Some(&font), Some((owner, cursor)))
            .unwrap()
            .into_iter()
            .find(|label| label.owner == field)
            .expect("prepared field label");
        let advance = label.run.advance()[0];
        let origin_x = label.origin[0];
        // LTR legacy mapping: caret 0 sits at the first glyph origin, which an
        // inset-bearing face places slightly inside the run origin.
        let start_x = label
            .run
            .glyphs()
            .first()
            .map_or(0.0, |glyph| glyph.origin[0]);
        let layout = UiCaretOverlay::new(&label);

        // Focus alone: cursor is at the end of "Hello" -> caret at run end.
        let mut rects = Vec::new();
        layout.append(&mut rects, &ui);
        assert_eq!(rects.len(), 1, "only the caret while nothing is selected");
        assert!(
            (rects[0].0[0] - (origin_x + advance)).abs() < 0.01,
            "{rects:?}"
        );
        assert_eq!(rects[0].1, CARET_COLOR);
        assert!(rects[0].0[2] == 2.0 && rects[0].0[3] > 0.0);

        // Select all: caret stays at the end and the highlight spans the run.
        assert!(ui.set_text_selection(field, 0, 5));
        rects.clear();
        layout.append(&mut rects, &ui);
        assert_eq!(rects.len(), 2);
        let selection = rects
            .iter()
            .find(|(rect, color)| *color == SELECTION_COLOR && rect[2] > 2.0)
            .expect("selection highlight");
        assert!(
            (selection.0[0] - (origin_x + start_x)).abs() < 0.01,
            "{selection:?} origin={origin_x} start={start_x}"
        );
        assert!(
            (selection.0[2] - (advance - start_x)).abs() < 0.01,
            "{selection:?} advance={advance} start={start_x}"
        );

        // Caret at the logical start after collapsing the selection.
        assert!(ui.set_text_selection(field, 0, 0));
        rects.clear();
        layout.append(&mut rects, &ui);
        assert_eq!(rects.len(), 1);
        assert!(
            (rects[0].0[0] - (origin_x + start_x)).abs() < 0.01,
            "{rects:?} origin={origin_x} start={start_x}"
        );

        // A layout from another field is not drawn for this focused owner.
        let (other_scene, other_field) = text_scene("Other");
        assert_ne!(other_field, field);
        let _ = other_scene;
        let mut other = layout.clone();
        other.owner = other_field;
        rects.clear();
        other.append(&mut rects, &ui);
        assert!(rects.is_empty());
    }

    #[test]
    fn the_caret_is_painted_between_the_focus_ring_and_the_scrollbars() {
        let Some(font) = test_font() else {
            eprintln!("skipping caret order test: no axis.ttf fixture");
            return;
        };
        let (mut scene, field) = text_scene("Hello");
        crate::ui_scene::overlay::tests::scrolling_list(&mut scene);
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert!(ui.focus_owner(field));
        assert!(ui.set_text_selection(field, 0, 5));
        let snapshot = ui.snapshot_with_text().unwrap();
        let cursor = ui.focused_text_display_cursor();
        let labels = prepare_ui_text_at_cursor(&snapshot, |_| Some(&font), cursor).unwrap();
        let caret = UiCaretOverlay::new(labels.iter().find(|label| label.owner == field).unwrap());

        let element = snapshot.elements.iter().find(|e| e.owner == field).unwrap();
        let mut expected = Vec::new();
        crate::append_focus_ring(&mut expected, element.clip.unwrap());
        let ring = expected.len();
        caret.append(&mut expected, &ui);
        let with_caret = expected.len();
        for (_, rect, color) in crate::scrollbar_rects(&snapshot, &scene) {
            expected.push((rect, color));
        }
        assert!(ring > 0 && with_caret == ring + 2 && expected.len() > with_caret);
        assert_eq!(
            crate::hud_focus_rects(&snapshot, &ui, Some(&caret), &scene),
            expected
        );
    }

    #[test]
    fn caret_layout_is_only_drawn_while_its_field_owns_text_focus() {
        let Some(font) = test_font() else {
            eprintln!("skipping caret focus gating test: no axis.ttf fixture");
            return;
        };
        let (scene, field) = text_scene("Hello");
        let snapshot = extract_scene_ui(&scene, VIEWPORT, 8).unwrap();
        assert_eq!(snapshot.elements.len(), 1);
        assert_eq!(snapshot.elements[0].owner, field);
        let label = prepare_ui_text_at_cursor(&snapshot, |_| Some(&font), None)
            .unwrap()
            .into_iter()
            .find(|label| label.owner == field)
            .expect("prepared field label");
        let layout = UiCaretOverlay::new(&label);
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, VIEWPORT).unwrap();
        let mut rects = Vec::new();
        layout.append(&mut rects, &ui);
        assert!(rects.is_empty(), "no text focus paints no caret");

        assert!(ui.focus_owner(field));
        layout.append(&mut rects, &ui);
        assert_eq!(rects.len(), 1, "text focus paints exactly the caret");

        // After Enter/Escape blur the focus owner is still the field, but the
        // text focus is gone and the caret must disappear.
        ui.focus_text(None);
        assert_eq!(ui.focused_owner(), Some(field));
        rects.clear();
        layout.append(&mut rects, &ui);
        assert!(rects.is_empty(), "text blur hides the caret");
    }

    #[test]
    fn best_fit_field_caret_layout_uses_the_chosen_font_size() {
        let Some(font) = test_font() else {
            eprintln!("skipping best-fit caret test: no axis.ttf fixture");
            return;
        };
        let (mut scene, field) = text_scene("Hello");
        scene
            .insert_component(
                field,
                UiTextBestFit {
                    min_size: 8.0,
                    max_size: 32.0,
                },
            )
            .unwrap();
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert!(ui.focus_owner(field));
        let (owner, cursor) = ui
            .focused_text_display_cursor()
            .expect("focused text cursor");
        assert_eq!(owner, field);
        let snapshot = ui.snapshot_with_text().expect("UI snapshot");
        let label = prepare_ui_text_at_cursor(&snapshot, |_| Some(&font), Some((owner, cursor)))
            .unwrap()
            .into_iter()
            .find(|label| label.owner == field)
            .expect("prepared field label");
        assert_eq!(label.font_size, 32.0, "the field picks max_size");
        assert_eq!(label.source.size, 20.0);

        let layout = UiCaretOverlay::new(&label);
        assert_eq!(
            layout.geometry.advance,
            label.run.advance()[0],
            "caret geometry follows the chosen run"
        );
        assert_eq!(
            layout.geometry.carets,
            label.run.caret_positions("Hello").unwrap()
        );
        let mut rects = Vec::new();
        layout.append(&mut rects, &ui);
        assert_eq!(rects.len(), 1);
        let clip_bottom = label.clip[1] + label.clip[3];
        let expected_height = label
            .font_size
            .min(clip_bottom - label.origin[1])
            .clamp(1.0, label.clip[3].max(1.0));
        assert!((rects[0].0[3] - expected_height).abs() < 1e-6);
        assert!(
            rects[0].0[3] > 20.0,
            "the authored 20 px descriptor size must not cap the chosen-size caret"
        );
    }

    #[test]
    fn multiline_caret_layout_draws_caret_and_selection_per_row() {
        let Some(font) = test_font() else {
            eprintln!("skipping multiline caret layout test: no axis.ttf fixture");
            return;
        };
        let text = "ab\ncd";
        let (mut scene, field) = text_scene(text);
        scene
            .component_mut::<UiTextInput>(field)
            .unwrap()
            .unwrap()
            .line_type = crate::UiTextInputLineType::MultiLineNewline;
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, VIEWPORT).unwrap();
        assert!(ui.focus_owner(field));
        let snapshot = ui.snapshot_with_text().expect("UI snapshot");
        let label = prepare_ui_text_at_cursor(&snapshot, |_| Some(&font), Some((field, 5)))
            .unwrap()
            .into_iter()
            .find(|label| label.owner == field)
            .expect("prepared multiline field label");
        assert!(label.run.editable_layout().is_some());
        let layout = UiCaretOverlay::new(&label);
        assert!(layout.multiline.is_some());

        // Caret at byte 2 before the newline is on row 0.
        ui.set_text_selection(field, 2, 2);
        let mut row0 = Vec::new();
        layout.append(&mut row0, &ui);
        assert_eq!(row0.len(), 1);
        let row0_top = row0[0].0[1];

        // Caret at byte 4 is on row 1 and is drawn lower.
        ui.set_text_selection(field, 4, 4);
        let mut row1 = Vec::new();
        layout.append(&mut row1, &ui);
        assert_eq!(row1.len(), 1);
        assert!(
            row1[0].0[1] > row0_top + 1.0,
            "row 1 caret {} vs row 0 {row0_top}",
            row1[0].0[1]
        );

        // Selecting across the newline draws one rectangle per row.
        ui.set_text_selection(field, 1, 4);
        let mut rects = Vec::new();
        layout.append(&mut rects, &ui);
        let selections = rects
            .iter()
            .filter(|(rect, _)| rect[2] > 2.0)
            .collect::<Vec<_>>();
        assert_eq!(selections.len(), 2, "selection spans two rows: {rects:?}");
        assert!(selections[1].0[1] > selections[0].0[1]);

        // The legacy single-line constructor still takes the old path.
        let (single_scene, single_field) = text_scene("Pilot");
        let mut single_ui = SceneUiRuntime::new(8);
        single_ui.refresh(&single_scene, VIEWPORT).unwrap();
        assert!(single_ui.focus_owner(single_field));
        let single_snapshot = single_ui.snapshot_with_text().unwrap();
        let single_label =
            prepare_ui_text_at_cursor(&single_snapshot, |_| Some(&font), Some((single_field, 5)))
                .unwrap()
                .into_iter()
                .find(|label| label.owner == single_field)
                .unwrap();
        let single_layout = UiCaretOverlay::new(&single_label);
        assert!(single_layout.multiline.is_none());
        single_ui.set_text_selection(single_field, 0, 5);
        let mut single_rects = Vec::new();
        single_layout.append(&mut single_rects, &single_ui);
        assert_eq!(
            single_rects
                .iter()
                .filter(|(rect, _)| rect[2] > 2.0)
                .count(),
            1
        );
    }

    fn unicode_font() -> Option<voxy_text::TextFont> {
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
                max_size: 128.,
            },
        )
        .ok()
    }

    fn rtl_scene(text: &str, width: f32) -> (SceneGraph, voxy_scene::NodeId, voxy_scene::NodeId) {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let field = scene.spawn(Some(owner), Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.; 2],
                    size: [1.; 2],
                    color: [0.; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                field,
                UiElement {
                    origin: [0.; 2],
                    size: [width / 200., 0.5],
                    color: [0.; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: Some(UiText {
                        font: "rtl".into(),
                        content: text.into(),
                        size: 20.,
                        color: [1.; 4],
                    }),
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                crate::UiScroll {
                    offset: [0.; 2],
                    zoom: 1.,
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                field,
                UiTextInput {
                    text: text.into(),
                    max_bytes: 256,
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                field,
                UiTextAlignment {
                    align: crate::UiTextAlign::Start,
                    vertical: crate::UiTextVAlign::Center,
                },
            )
            .unwrap();
        (scene, owner, field)
    }

    fn layout_for(
        font: &voxy_text::TextFont,
        text: &str,
        width: f32,
        cursor: usize,
    ) -> (
        SceneGraph,
        voxy_scene::NodeId,
        voxy_scene::NodeId,
        UiCaretOverlay,
        f32,
        [f32; 4],
    ) {
        let (scene, owner, field) = rtl_scene(text, width);
        let snapshot = extract_scene_ui(&scene, [200.0, 100.0], 128).unwrap();
        let label = prepare_ui_text_at_cursor(&snapshot, |_| Some(font), Some((field, cursor)))
            .unwrap()
            .into_iter()
            .find(|label| label.owner == field)
            .unwrap();
        let layout = UiCaretOverlay::new(&label);
        (scene, owner, field, layout, label.origin[0], label.clip)
    }

    #[test]
    fn rtl_caret_uses_visual_run_edges_and_selection_spans_the_run() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping RTL caret overlay test: no Unicode system font");
            return;
        };
        let text = "אבג";
        let (scene, _owner, field) = rtl_scene(text, 200.0);
        let viewport = [200.0, 100.0];
        let snapshot = extract_scene_ui(&scene, viewport, 128).unwrap();
        let label = prepare_ui_text_at_cursor(&snapshot, |_| Some(&font), Some((field, 0)))
            .unwrap()
            .into_iter()
            .find(|label| label.owner == field)
            .unwrap();
        let advance = label.run.advance()[0];
        let layout = UiCaretOverlay::new(&label);
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, viewport).unwrap();
        ui.focus_text(Some(field));
        ui.set_text_selection(field, 0, 0);
        let mut rects = Vec::new();
        layout.append(&mut rects, &ui);
        assert_eq!(rects.len(), 1);
        assert!(
            (rects[0].0[0] - (label.origin[0] + advance)).abs() < 0.01,
            "start caret {:?} origin={} advance={advance}",
            rects[0].0,
            label.origin[0]
        );
        // Logical end maps to the visual left edge.
        let (end_scene, _end_owner, end_field, end_layout, origin_x, _) =
            layout_for(&font, text, 200.0, 6);
        let mut end_ui = SceneUiRuntime::new(8);
        end_ui.refresh(&end_scene, viewport).unwrap();
        end_ui.focus_text(Some(end_field));
        end_ui.set_text_selection(end_field, 6, 6);
        let mut end_rects = Vec::new();
        end_layout.append(&mut end_rects, &end_ui);
        assert_eq!(end_rects.len(), 1);
        assert!(
            (end_rects[0].0[0] - origin_x).abs() < 0.01,
            "end caret {:?} origin={origin_x}",
            end_rects[0].0
        );
        // A reverse full-run selection paints left-to-right and keeps the
        // caret at the RTL logical start (visual right edge).
        ui.set_text_selection(field, 6, 0);
        rects.clear();
        layout.append(&mut rects, &ui);
        assert_eq!(rects.len(), 2);
        let caret = rects
            .iter()
            .find(|(rect, _)| rect[2] <= 2.0)
            .expect("caret");
        let selection = rects
            .iter()
            .find(|(rect, _)| rect[2] > 2.0)
            .expect("selection");
        assert!((caret.0[0] - (label.origin[0] + advance)).abs() < 0.01);
        assert!((selection.0[0] - label.origin[0]).abs() < 0.01);
        assert!((selection.0[2] - advance).abs() < 0.01);
    }

    #[test]
    fn scrolled_rtl_caret_stays_visible_at_logical_start() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping scrolled RTL caret test: no Unicode system font");
            return;
        };
        let text = "אבג".repeat(12);
        let (scene, _owner, field, layout, origin_x, clip) = layout_for(&font, &text, 80.0, 0);
        let expected = (origin_x + 78.0).min(clip[0] + clip[2] - 2.0);
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, [200., 100.]).unwrap();
        ui.focus_text(Some(field));
        ui.set_text_selection(field, 0, 0);
        let mut rects = Vec::new();
        layout.append(&mut rects, &ui);
        assert_eq!(rects.len(), 1, "scrolled RTL caret must be drawn");
        let caret = rects[0].0;
        assert!(
            caret[0] >= clip[0] && (caret[0] - expected).abs() < 0.01,
            "caret={caret:?} expected={expected} clip={clip:?}"
        );
    }
}
