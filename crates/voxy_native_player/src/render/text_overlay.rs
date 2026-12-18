//! Player UI text caret and selection overlay geometry.

/// Only retain cluster geometry for the single focused field. The text atlas
/// and prepared glyphs can go away after their upload.
pub(super) struct CaretLayout {
    owner: voxy_scene::NodeId,
    origin: [f32; 2],
    clip: [f32; 4],
    height: f32,
    advance: f32,
    /// Bidi-aware visual x for every UTF-8 character boundary (LTR runs keep
    /// the legacy cluster/advance mapping).
    carets: Vec<(usize, f32)>,
    /// Legacy cluster geometry retained as a fallback for unmapped text.
    positions: Vec<(u32, f32)>,
    /// Multiline editable row layout when the field wraps; `None` keeps the
    /// legacy single-line caret/selection path below.
    multiline: Option<voxy_gameplay::TextCaretLayout>,
    font_size: f32,
}

impl CaretLayout {
    pub(super) fn new(label: &voxy_gameplay::PreparedUiText) -> Self {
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
        Self {
            owner: label.owner,
            origin: label.origin,
            clip,
            height,
            advance: label.run.advance()[0],
            carets,
            positions: label
                .run
                .glyphs()
                .iter()
                .map(|g| (g.cluster, g.origin[0]))
                .collect(),
            multiline: label
                .run
                .editable_layout()
                .and_then(|_| voxy_gameplay::TextCaretLayout::from_prepared(label)),
            font_size: label.font_size,
        }
    }
    pub(super) fn append(
        &self,
        rects: &mut Vec<([f32; 4], [f32; 4])>,
        ui: &voxy_gameplay::SceneUiRuntime,
    ) {
        let owner = self.owner;
        let Some((focus, cursor)) = ui.focused_text_display_cursor() else {
            return;
        };
        if focus != owner {
            return;
        }
        if let Some(layout) = &self.multiline {
            let selection = ui.text_input_display_selection(owner);
            if let Some(geometry) = layout.multiline_rects(cursor, selection, self.font_size) {
                if let Some(caret) = geometry.caret {
                    rects.push((caret, [0.95, 0.97, 1.0, 0.95]));
                }
                for rect in geometry.selection {
                    rects.push((rect, [0.2, 0.45, 0.85, 0.35]));
                }
                return;
            }
        }
        let glyph_x = |offset: usize| {
            self.carets
                .iter()
                .find(|(byte, _)| *byte == offset)
                .map_or_else(
                    || {
                        self.positions
                            .iter()
                            .find(|(cluster, _)| *cluster as usize >= offset)
                            .map_or(self.advance, |(_, x)| *x)
                    },
                    |(_, x)| *x,
                )
        };
        let [base_x, base_y] = self.origin;
        let clip = self.clip;
        let right = clip[0] + clip[2];
        let height = self.height;
        let caret_x = (base_x + glyph_x(cursor)).min(right - 2.0);
        if caret_x >= clip[0] {
            rects.push(([caret_x, base_y, 2.0, height], [0.95, 0.97, 1.0, 0.95]));
        }
        if let Some((start, end)) = ui.text_input_display_selection(owner) {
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_gameplay::{
        SceneUiRuntime, UiElement, UiScroll, UiText, UiTextAlignment, UiTextInput,
        extract_scene_ui, prepare_ui_text_at_cursor,
    };
    use voxy_scene::{SceneGraph, Transform};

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
                UiScroll {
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
                    align: voxy_gameplay::UiTextAlign::Start,
                    vertical: voxy_gameplay::UiTextVAlign::Center,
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
        CaretLayout,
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
        let layout = CaretLayout::new(&label);
        (scene, owner, field, layout, label.origin[0], label.clip)
    }

    #[test]
    fn rtl_caret_uses_visual_run_edges_and_selection_spans_the_run() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping native RTL caret overlay test: no Unicode system font");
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
        let layout = CaretLayout::new(&label);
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
            eprintln!("skipping native scrolled RTL caret test: no Unicode system font");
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

    #[test]
    fn multiline_caret_and_selection_rects_follow_rows() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping native multiline caret overlay test: no Unicode system font");
            return;
        };
        let text = "ab\ncd";
        let mut scene = SceneGraph::new(1);
        let field = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                field,
                UiElement {
                    origin: [0.0; 2],
                    size: [0.8, 0.6],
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
                field,
                UiTextInput {
                    text: text.into(),
                    max_bytes: 64,
                    line_type: voxy_gameplay::UiTextInputLineType::MultiLineNewline,
                    ..Default::default()
                },
            )
            .unwrap();
        let viewport = [200.0, 100.0];
        let snapshot = extract_scene_ui(&scene, viewport, 128).unwrap();
        let label = prepare_ui_text_at_cursor(&snapshot, |_| Some(&font), Some((field, 2)))
            .unwrap()
            .into_iter()
            .find(|label| label.owner == field)
            .unwrap();
        assert!(label.run.editable_layout().is_some());
        let layout = CaretLayout::new(&label);
        let mut ui = SceneUiRuntime::new(8);
        ui.refresh(&scene, viewport).unwrap();
        ui.focus_text(Some(field));

        // Caret at byte 2 sits before the newline on row 0.
        ui.set_text_selection(field, 2, 2);
        let mut caret_row0 = Vec::new();
        layout.append(&mut caret_row0, &ui);
        assert_eq!(caret_row0.len(), 1);
        let first_top = caret_row0[0].0[1];

        // Caret at byte 4 is on row 1 and is drawn lower.
        ui.set_text_selection(field, 4, 4);
        let mut caret_row1 = Vec::new();
        layout.append(&mut caret_row1, &ui);
        assert_eq!(caret_row1.len(), 1);
        assert!(
            caret_row1[0].0[1] > first_top + 1.0,
            "row1 caret {} vs row0 {first_top}",
            caret_row1[0].0[1]
        );
        assert!(caret_row1[0].0[0] < caret_row0[0].0[0] + 100.0);

        // Selection (1, 4) covers the rest of row 0 (including its newline)
        // and the first char of row 1: one selection rectangle per row.
        ui.set_text_selection(field, 1, 4);
        let mut rects = Vec::new();
        layout.append(&mut rects, &ui);
        let selections = rects
            .iter()
            .filter(|(rect, _)| rect[2] > 2.0)
            .collect::<Vec<_>>();
        assert_eq!(selections.len(), 2, "selection spans two rows: {rects:?}");
        assert!(
            selections[1].0[1] > selections[0].0[1],
            "selection rows stack: {selections:?}"
        );
        // Single-line fields keep exactly one caret/selection span.
        let (single_scene, _single_owner, single_field) = rtl_scene("Pilot", 200.0);
        let single_snapshot = extract_scene_ui(&single_scene, viewport, 128).unwrap();
        let single_label =
            prepare_ui_text_at_cursor(&single_snapshot, |_| Some(&font), Some((single_field, 5)))
                .unwrap()
                .into_iter()
                .find(|label| label.owner == single_field)
                .unwrap();
        assert!(single_label.run.editable_layout().is_none());
        let single_layout = CaretLayout::new(&single_label);
        let mut single_ui = SceneUiRuntime::new(8);
        single_ui.refresh(&single_scene, viewport).unwrap();
        single_ui.focus_text(Some(single_field));
        single_ui.set_text_selection(single_field, 0, 5);
        let mut single_rects = Vec::new();
        single_layout.append(&mut single_rects, &single_ui);
        assert_eq!(
            single_rects
                .iter()
                .filter(|(rect, _)| rect[2] > 2.0)
                .count(),
            1,
            "legacy single-line selection remains one span"
        );
    }
}
