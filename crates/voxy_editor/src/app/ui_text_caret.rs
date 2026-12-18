//! Synthetic UI elements that paint the text-input caret and selection.
use voxy_gameplay::{PreparedUiText, SceneUiSnapshot, UiElement, UiElementSnapshot};

fn glyph_offset(run: &voxy_text::TextRun, cursor: usize) -> f32 {
    run.glyphs()
        .iter()
        .find(|glyph| glyph.cluster as usize >= cursor)
        .map_or(run.advance()[0], |glyph| glyph.origin[0])
}

fn caret_offset(label: &PreparedUiText, cursor: usize) -> f32 {
    label
        .run
        .caret_x(&label.visible_text, cursor)
        .unwrap_or_else(|| glyph_offset(&label.run, cursor))
}

/// Appends caret and selection background elements for each prepared text field.
pub(super) fn append(
    snapshot: &mut SceneUiSnapshot,
    runs: &[PreparedUiText],
    caret_state: impl Fn(voxy_scene::NodeId) -> Option<(usize, Option<(usize, usize)>)>,
) {
    if snapshot.elements.len() >= 128 {
        return;
    }
    let mut additions = Vec::new();
    for label in runs {
        let Some((cursor, selection)) = caret_state(label.owner) else {
            continue;
        };
        let Some(element) = snapshot
            .elements
            .iter()
            .find(|element| element.owner == label.owner)
        else {
            continue;
        };
        let Some(clip) = element.clip else {
            continue;
        };
        let base_x = element.rect[0] + label.align_offset;
        let base_y = element.rect[1] + label.valign_offset;
        let right = clip[0] + clip[2];
        let bottom = clip[1] + clip[3];
        let height = label
            .font_size
            .min(bottom - base_y)
            .clamp(1.0, clip[3].max(1.0));
        let mut push = |rect: [f32; 4], color: [f32; 4]| {
            if additions.len() + snapshot.elements.len() >= 128 || rect[2] <= 0.0 || rect[3] <= 0.0
            {
                return;
            }
            additions.push(UiElementSnapshot {
                owner: label.owner,
                descriptor: UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color,
                    layer: i16::MAX,
                    enabled: true,
                    action: None,
                    text: None,
                },
                image: None,
                control: None,
                control_state: None,
                accessibility: None,
                text_input: None,
                text_input_placeholder_active: false,
                text_shadow: None,
                text_outline: None,
                text_spacing: None,
                text_best_fit: None,
                text_overflow: None,
                aspect_ratio_fitter: None,
                rich_text: None,
                text_align: voxy_gameplay::UiTextAlign::Start,
                text_valign: voxy_gameplay::UiTextVAlign::Top,
                rect,
                clip: Some(rect),
                scroll: [0.0; 2],
                zoom: 1.0,
                scrollable: false,
                enabled: true,
                group_alpha: 1.0,
                interactable: true,
                blocks_raycasts: true,
                selected: None,
            });
        };
        if label.run.editable_layout().is_some() {
            let Some(layout) = voxy_gameplay::TextCaretLayout::from_prepared(label) else {
                continue;
            };
            let Some(rects) = layout.multiline_rects(cursor, selection, label.font_size) else {
                continue;
            };
            for rect in rects.selection {
                push(rect, [0.2, 0.45, 0.85, 0.35]);
            }
            if let Some(rect) = rects.caret {
                push(rect, [0.95, 0.97, 1.0, 0.95]);
            }
            continue;
        }
        if let Some((start, end)) = selection {
            let x0 = (base_x + caret_offset(label, start)).clamp(clip[0], right);
            let x1 = (base_x + caret_offset(label, end)).clamp(clip[0], right);
            push(
                [x0.min(x1), base_y, (x1 - x0).abs(), height],
                [0.2, 0.45, 0.85, 0.35],
            );
        }
        let caret_x = (base_x + caret_offset(label, cursor)).min(right - 2.0);
        if caret_x >= clip[0] {
            push([caret_x, base_y, 2.0, height], [0.95, 0.97, 1.0, 0.95]);
        }
    }
    snapshot.elements.extend(additions);
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_gameplay::{
        UiScroll, UiText, UiTextInput, extract_scene_ui, prepare_ui_text, prepare_ui_text_at_cursor,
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

    /// Builds a field of `width` logical pixels inside a 200x100 viewport.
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
        (scene, owner, field)
    }

    #[test]
    fn actual_caret_selection_and_both_scrollbars_have_valid_draws_and_one_label() {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let field = scene.spawn(Some(owner), Transform::default()).unwrap();
        for (node, size) in [(owner, [1.; 2]), (field, [2.; 2])] {
            scene
                .insert_component(
                    node,
                    UiElement {
                        origin: [0.; 2],
                        size,
                        color: [0.; 4],
                        layer: 0,
                        enabled: true,
                        action: None,
                        text: (node == field).then_some(UiText {
                            font: "axis".into(),
                            content: "Pilot".into(),
                            size: 20.,
                            color: [1.; 4],
                        }),
                    },
                )
                .unwrap();
        }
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
                    text: "Pilot".into(),
                    max_bytes: 64,
                    ..Default::default()
                },
            )
            .unwrap();
        let font = voxy_text::TextFont::parse(
            include_bytes!("../../../../examples/reference-3d-action/fonts/axis.ttf"),
            voxy_text::FontLimits {
                max_font_bytes: 4096,
                max_glyph_pixels: 65536,
                max_size: 128.,
            },
        )
        .unwrap();
        let mut snapshot = extract_scene_ui(&scene, [960., 540.], 128).unwrap();
        let runs = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        append(&mut snapshot, &runs, |id| {
            (id == field).then_some((4, Some((1, 4))))
        });
        assert_eq!(snapshot.elements.len(), 4);
        crate::app::ui_scrollbar::append_elements(&mut snapshot, &scene);
        assert_eq!(snapshot.elements.len(), 6);
        let draws = crate::ui_draw::build(&snapshot, &runs).unwrap();
        assert_eq!(draws.iter().filter(|draw| draw.atlas.is_some()).count(), 1);
        assert_eq!(draws.iter().filter(|draw| draw.atlas.is_none()).count(), 4);
    }

    #[test]
    fn rtl_caret_uses_visual_run_edges_and_selection_spans_the_run() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping RTL caret overlay test: no Unicode system font");
            return;
        };
        let text = "אבג";
        let append_for = |cursor: usize, selection: Option<(usize, usize)>| {
            let (scene, _owner, field) = rtl_scene(text, 200.0);
            let mut snapshot = extract_scene_ui(&scene, [200., 100.], 128).unwrap();
            let runs = prepare_ui_text_at_cursor(&snapshot, |_| Some(&font), Some((field, cursor)))
                .unwrap();
            let label = runs.iter().find(|label| label.owner == field).unwrap();
            let element = snapshot
                .elements
                .iter()
                .find(|element| element.owner == field)
                .unwrap();
            let base_x = element.rect[0] + label.align_offset;
            let clip = element.clip.unwrap();
            let advance = label.run.advance()[0];
            append(&mut snapshot, &runs, |id| {
                (id == field).then_some((cursor, selection))
            });
            let additions = snapshot
                .elements
                .iter()
                .filter(|element| element.descriptor.layer == i16::MAX)
                .map(|element| element.rect)
                .collect::<Vec<_>>();
            (additions, base_x, clip, advance)
        };
        // RTL logical start sits at the visual right edge.
        let (additions, base_x, _clip, advance) = append_for(0, None);
        assert_eq!(additions.len(), 1);
        assert!(
            (additions[0][0] - (base_x + advance)).abs() < 0.01,
            "start caret {:?} base={base_x} advance={advance}",
            additions[0]
        );
        // RTL logical end sits at the visual left edge.
        let (additions, base_x, _clip, _advance) = append_for(6, None);
        assert_eq!(additions.len(), 1);
        assert!(
            (additions[0][0] - base_x).abs() < 0.01,
            "end caret {:?} base={base_x}",
            additions[0]
        );
        // A selection spanning the whole RTL run paints from left to right edge.
        let (additions, base_x, _clip, advance) = append_for(0, Some((0, 6)));
        assert_eq!(additions.len(), 2);
        let selection = additions
            .iter()
            .find(|rect| rect[2] > 2.0)
            .expect("selection rect");
        let caret = additions
            .iter()
            .find(|rect| rect[2] <= 2.0)
            .expect("caret rect");
        assert!((selection[0] - base_x).abs() < 0.01);
        assert!((selection[2] - advance).abs() < 0.01);
        assert!((caret[0] - (base_x + advance)).abs() < 0.01);
    }

    #[test]
    fn scrolled_rtl_caret_stays_visible_at_logical_start() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping scrolled RTL caret overlay test: no Unicode system font");
            return;
        };
        let text = "אבג".repeat(12);
        // Logical start of a narrow RTL field scrolls to width - 2; the old
        // LTR cluster scan picked a negative visual cluster and hid the caret.
        let (scene, _owner, field) = rtl_scene(&text, 80.0);
        let mut snapshot = extract_scene_ui(&scene, [200., 100.], 128).unwrap();
        let runs = prepare_ui_text_at_cursor(&snapshot, |_| Some(&font), Some((field, 0))).unwrap();
        let label = runs.iter().find(|label| label.owner == field).unwrap();
        let element = snapshot
            .elements
            .iter()
            .find(|element| element.owner == field)
            .unwrap();
        let base_x = element.rect[0] + label.align_offset;
        let clip = element.clip.unwrap();
        let expected = (base_x + 78.0).min(clip[0] + clip[2] - 2.0);
        append(&mut snapshot, &runs, |id| {
            (id == field).then_some((0, None))
        });
        let caret = snapshot
            .elements
            .iter()
            .find(|element| element.descriptor.layer == i16::MAX)
            .expect("scrolled RTL caret must be drawn")
            .rect;
        assert!(
            caret[0] >= clip[0] && (caret[0] - expected).abs() < 0.01,
            "caret={caret:?} expected={expected} clip={clip:?} advance={}",
            label.run.advance()[0]
        );
    }

    #[test]
    fn multiline_caret_and_selection_rects_are_appended_per_row_and_drawable() {
        let Some(font) = unicode_font() else {
            eprintln!("skipping multiline caret overlay test: no Unicode system font");
            return;
        };
        let text = "ab\ncd";
        let make_scene = || {
            let mut scene = SceneGraph::new(1);
            let owner = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(
                    owner,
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
                    owner,
                    UiTextInput {
                        text: text.into(),
                        max_bytes: 64,
                        line_type: voxy_gameplay::UiTextInputLineType::MultiLineNewline,
                        ..Default::default()
                    },
                )
                .unwrap();
            (scene, owner)
        };
        let (scene, owner) = make_scene();
        let mut snapshot = extract_scene_ui(&scene, [200.0, 100.0], 128).unwrap();
        let runs = prepare_ui_text_at_cursor(&snapshot, |_| Some(&font), Some((owner, 2))).unwrap();
        let label = runs.iter().find(|label| label.owner == owner).unwrap();
        assert!(label.run.editable_layout().is_some());
        let base_len = snapshot.elements.len();
        append(&mut snapshot, &runs, |id| {
            (id == owner).then_some((2, Some((1, 4))))
        });
        let additions = &snapshot.elements[base_len..];
        let caret_color = [0.95, 0.97, 1.0, 0.95];
        let selection_color = [0.2, 0.45, 0.85, 0.35];
        let carets = additions
            .iter()
            .filter(|element| element.descriptor.color == caret_color)
            .collect::<Vec<_>>();
        let selections = additions
            .iter()
            .filter(|element| element.descriptor.color == selection_color)
            .collect::<Vec<_>>();
        assert_eq!(carets.len(), 1, "one caret rectangle");
        assert_eq!(selections.len(), 2, "selection spans two rows");
        assert!(
            selections[1].rect[1] > selections[0].rect[1],
            "selection rows stack downwards: {:?}",
            selections.iter().map(|s| s.rect).collect::<Vec<_>>()
        );
        assert!(
            carets[0].rect[1] < selections[1].rect[1],
            "the caret is on the first row"
        );
        assert!(carets[0].rect[0] >= label.origin[0] - 0.01);
        // Synthetic caret/selection elements stay valid and drawable; the
        // multiline field uses line-type-aware descriptor validation.
        for element in &snapshot.elements {
            let line_type = element
                .text_input
                .as_ref()
                .map_or(voxy_gameplay::UiTextInputLineType::SingleLine, |input| {
                    input.line_type
                });
            assert!(element.descriptor.valid_for_text_input(line_type));
        }
        crate::ui_draw::build(&snapshot, &runs).expect("multiline overlay mesh build");

        // A caret on the second row is pushed below the first row.
        let mut second = extract_scene_ui(&scene, [200.0, 100.0], 128).unwrap();
        append(&mut second, &runs, |id| (id == owner).then_some((4, None)));
        let caret = second
            .elements
            .iter()
            .find(|element| element.descriptor.color == caret_color)
            .expect("second-row caret");
        assert!(
            caret.rect[1] > carets[0].rect[1],
            "second-row caret top {} vs first {}",
            caret.rect[1],
            carets[0].rect[1]
        );
    }
}
