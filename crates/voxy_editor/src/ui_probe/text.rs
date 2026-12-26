//! Count clipping from the renderer's shaped runs and the very same glyph
//! intersections used to build the submitted sprites, including the shared
//! faux-italic polygon clip. No framebuffer readback.
use super::*;

pub(super) fn metrics(element: &UiElementSnapshot, run: &PreparedUiText) -> Value {
    let mut hidden = 0;
    let mut cropped = 0;
    let mut min = glam::Vec2::splat(f32::INFINITY);
    let mut max = glam::Vec2::splat(f32::NEG_INFINITY);
    let clip = element.text_clip();
    for glyph in run.run.glyphs() {
        let Some(visibility) =
            clip.and_then(|clip| crate::ui_draw::main_glyph_visibility(element, run, glyph, clip))
        else {
            hidden += 1;
            continue;
        };
        if visibility.clipped {
            cropped += 1;
        }
        min = min.min(visibility.bounds[0]);
        max = max.max(visibility.bounds[1]);
    }
    let count = run.run.glyphs().len();
    let bounds = (count > hidden).then_some([min.x, min.y, max.x - min.x, max.y - min.y]);
    json!({"clip":element.text_clip(),"glyphs":count,"fullyClipped":hidden,
           "partlyClipped":cropped,"visibleBounds":bounds,"advance":run.run.advance(),
           "editable":element.text_input.is_some()})
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;
    use voxy_gameplay::{UiElement, UiRichText, UiText};
    use voxy_scene::{SceneGraph, Transform};
    use voxy_text::TextFont;

    const VIEWPORT: [f32; 2] = [200.0; 2];

    fn fixture_font() -> TextFont {
        voxy_text::TextFont::parse(
            include_bytes!("../../../../examples/reference-3d-action/fonts/axis.ttf"),
            voxy_text::FontLimits {
                max_font_bytes: 4 * 1024 * 1024,
                max_glyph_pixels: 16384,
                max_size: 128.0,
            },
        )
        .unwrap()
    }

    fn scene(content: &str, rich: bool) -> SceneGraph {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.4, 0.15],
                    size: [0.5, 0.3],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: Some(UiText {
                        font: "font".into(),
                        content: content.into(),
                        size: 20.0,
                        color: [0.8, 0.7, 0.6, 1.0],
                    }),
                },
            )
            .unwrap();
        if rich {
            scene.insert_component(owner, UiRichText {}).unwrap();
        }
        scene
    }

    fn prepared(
        content: &str,
        rich: bool,
        clip: [f32; 4],
    ) -> (SceneUiSnapshot, Vec<PreparedUiText>) {
        let font = fixture_font();
        let mut snapshot =
            voxy_gameplay::extract_scene_ui(&scene(content, rich), VIEWPORT, 128).unwrap();
        snapshot.elements[0].clip = Some(clip);
        let labels = voxy_gameplay::prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        (snapshot, labels)
    }

    fn full_clip() -> [f32; 4] {
        [0.0, 0.0, VIEWPORT[0], VIEWPORT[1]]
    }

    fn absolute_glyph(
        element: &UiElementSnapshot,
        label: &PreparedUiText,
        glyph: &voxy_text::PlacedGlyph,
    ) -> (Vec2, Vec2) {
        (
            Vec2::new(
                element.rect[0] + label.align_offset + glyph.origin[0],
                element.rect[1] + label.valign_offset + glyph.origin[1],
            ),
            Vec2::new(glyph.region.size[0] as f32, glyph.region.size[1] as f32),
        )
    }

    fn bounds_of(metrics: &Value) -> Option<[f32; 4]> {
        let values = metrics["visibleBounds"].as_array()?;
        assert_eq!(values.len(), 4);
        let values: Vec<f32> = values
            .iter()
            .map(|value| value.as_f64().expect("bound number") as f32)
            .collect();
        Some([values[0], values[1], values[2], values[3]])
    }

    fn assert_rect_near(actual: [f32; 4], expected: [f32; 4]) {
        for (axis, (actual_axis, expected_axis)) in actual.iter().zip(expected).enumerate() {
            assert!(
                (actual_axis - expected_axis).abs() < 1e-3,
                "rect axis {axis}: {actual_axis} is not near {expected_axis} \
                 (actual {actual:?}, expected {expected:?})"
            );
        }
    }

    /// Bounds of the text meshes `ui_draw::build` actually submits.
    fn rendered_bounds(snapshot: &SceneUiSnapshot, labels: &[PreparedUiText]) -> Option<[f32; 4]> {
        let draws = crate::ui_draw::build(snapshot, labels).expect("build UI draws");
        let mut min = [f32::INFINITY; 2];
        let mut max = [f32::NEG_INFINITY; 2];
        let mut visible = false;
        for draw in draws.iter().filter(|draw| draw.atlas.is_some()) {
            for vertex in draw.mesh.vertices() {
                let point = [
                    (vertex.position[0] + 1.0) * VIEWPORT[0] * 0.5,
                    (1.0 - vertex.position[1]) * VIEWPORT[1] * 0.5,
                ];
                min[0] = min[0].min(point[0]);
                min[1] = min[1].min(point[1]);
                max[0] = max[0].max(point[0]);
                max[1] = max[1].max(point[1]);
                visible = true;
            }
        }
        visible.then_some([min[0], min[1], max[0] - min[0], max[1] - min[1]])
    }

    fn assert_matches_renderer(
        snapshot: &SceneUiSnapshot,
        labels: &[PreparedUiText],
        metrics: &Value,
    ) {
        let rendered = rendered_bounds(snapshot, labels);
        match bounds_of(metrics) {
            Some(bounds) => {
                assert_rect_near(bounds, rendered.expect("renderer submitted visible text"));
            }
            None => assert!(
                rendered.is_none(),
                "probe reported no visible bounds but the renderer submitted {rendered:?}"
            ),
        }
    }

    /// The pre-italic probe computation, kept verbatim as the non-italic oracle.
    fn legacy_metrics(element: &UiElementSnapshot, run: &PreparedUiText) -> Value {
        let mut hidden = 0;
        let mut cropped = 0;
        let mut min = glam::Vec2::splat(f32::INFINITY);
        let mut max = glam::Vec2::splat(f32::NEG_INFINITY);
        for glyph in run.run.glyphs() {
            let Some([origin, size, lo, hi]) = element
                .text_clip()
                .and_then(|clip| crate::ui_draw::glyph_geometry(element.rect, run, glyph, clip))
            else {
                hidden += 1;
                continue;
            };
            if lo != glam::Vec2::ZERO || hi != glam::Vec2::ONE {
                cropped += 1;
            }
            min = min.min(origin + lo * size);
            max = max.max(origin + hi * size);
        }
        let count = run.run.glyphs().len();
        let bounds = (count > hidden).then_some([min.x, min.y, max.x - min.x, max.y - min.y]);
        json!({"clip":element.text_clip(),"glyphs":count,"fullyClipped":hidden,
               "partlyClipped":cropped,"visibleBounds":bounds,"advance":run.run.advance(),
               "editable":element.text_input.is_some()})
    }

    #[test]
    fn italic_visible_bounds_include_top_shear() {
        let (legacy_snapshot, legacy_labels) = prepared("AB", false, full_clip());
        let (italic_snapshot, italic_labels) = prepared("<i>AB</i>", true, full_clip());
        let legacy = metrics(&legacy_snapshot.elements[0], &legacy_labels[0]);
        let italic = metrics(&italic_snapshot.elements[0], &italic_labels[0]);

        assert_eq!(italic["glyphs"], 2);
        assert_eq!(italic["glyphs"], legacy["glyphs"]);
        assert_eq!(italic["fullyClipped"], 0);
        assert_eq!(italic["partlyClipped"], 0);
        assert_eq!(legacy["fullyClipped"], 0);
        assert_eq!(legacy["partlyClipped"], 0);

        let element = &italic_snapshot.elements[0];
        let label = &italic_labels[0];
        let mut min = Vec2::splat(f32::INFINITY);
        let mut max = Vec2::splat(f32::NEG_INFINITY);
        for glyph in label.run.glyphs() {
            let (origin, size) = absolute_glyph(element, label, glyph);
            let shift = voxy_gameplay::ui_rich_text_italic_shift(size.y);
            assert!(shift > 0.0, "italic glyphs are sheared");
            min = min.min(origin);
            max = max.max(Vec2::new(origin.x + size.x + shift, origin.y + size.y));
        }
        let expected = [min.x, min.y, max.x - min.x, max.y - min.y];
        let actual = bounds_of(&italic).expect("italic visible bounds");
        assert_rect_near(actual, expected);
        assert_matches_renderer(&italic_snapshot, &italic_labels, &italic);

        let legacy_bounds = bounds_of(&legacy).expect("legacy visible bounds");
        assert!((actual[0] - legacy_bounds[0]).abs() < 1e-3);
        assert!((actual[1] - legacy_bounds[1]).abs() < 1e-3);
        assert!((actual[3] - legacy_bounds[3]).abs() < 1e-3);
        assert!(
            actual[2] > legacy_bounds[2],
            "italic top shear must extend the right edge: {actual:?} vs {legacy_bounds:?}"
        );
    }

    #[test]
    fn italic_clipped_bounds_follow_the_sheared_polygon() {
        let (base_snapshot, base_labels) = prepared("<i>AB</i>", true, full_clip());
        let (glyph_origin, glyph_size) = absolute_glyph(
            &base_snapshot.elements[0],
            &base_labels[0],
            &base_labels[0].run.glyphs()[0],
        );
        // Cut the top quarter and a sliver of the first glyph's sheared left
        // edge, exactly like the renderer's clipped-italic fixture.
        let clip_top = glyph_origin.y + glyph_size.y * 0.25;
        let clip_left =
            glyph_origin.x + voxy_gameplay::UI_RICH_TEXT_ITALIC_SLANT * glyph_size.y * 0.35;
        let clip = [
            clip_left,
            clip_top,
            VIEWPORT[0] - clip_left,
            VIEWPORT[1] - clip_top,
        ];

        let (snapshot, labels) = prepared("<i>AB</i>", true, clip);
        let italic = metrics(&snapshot.elements[0], &labels[0]);
        let (legacy_snapshot, legacy_labels) = prepared("AB", false, clip);
        let legacy = metrics(&legacy_snapshot.elements[0], &legacy_labels[0]);

        assert_eq!(italic["glyphs"], 2);
        assert_eq!(italic["fullyClipped"], 0);
        assert_eq!(
            italic["partlyClipped"], 2,
            "top clip cuts both italic glyphs"
        );
        let legacy_bounds = bounds_of(&legacy).expect("legacy bounds");
        let italic_bounds = bounds_of(&italic).expect("italic bounds");
        assert!((italic_bounds[0] - clip_left).abs() < 1e-3);
        assert!((italic_bounds[1] - clip_top).abs() < 1e-3);
        assert!(
            italic_bounds[2] > legacy_bounds[2],
            "clipped sheared geometry reaches further right: \
             {italic_bounds:?} vs {legacy_bounds:?}"
        );
        assert_matches_renderer(&snapshot, &labels, &italic);
    }

    #[test]
    fn italic_shear_adds_a_cropped_glyph_where_legacy_geometry_is_fully_visible() {
        let (base_snapshot, base_labels) = prepared("<i>AB</i>", true, full_clip());
        let last = base_labels[0].run.glyphs().last().expect("prepared glyph");
        let (origin, size) = absolute_glyph(&base_snapshot.elements[0], &base_labels[0], last);
        let clip_right = origin.x + size.x + voxy_gameplay::ui_rich_text_italic_shift(size.y) * 0.5;
        let clip = [0.0, 0.0, clip_right, VIEWPORT[1]];

        let (legacy_snapshot, legacy_labels) = prepared("AB", false, clip);
        let legacy = metrics(&legacy_snapshot.elements[0], &legacy_labels[0]);
        assert_eq!(legacy["fullyClipped"], 0);
        assert_eq!(legacy["partlyClipped"], 0);

        let (snapshot, labels) = prepared("<i>AB</i>", true, clip);
        let italic = metrics(&snapshot.elements[0], &labels[0]);
        assert_eq!(italic["glyphs"], 2);
        assert_eq!(italic["fullyClipped"], 0);
        assert_eq!(
            italic["partlyClipped"], 1,
            "the last glyph's sheared top-right corner is cut"
        );
        let legacy_bounds = bounds_of(&legacy).expect("legacy bounds");
        let actual = bounds_of(&italic).expect("italic bounds");
        assert_rect_near(
            actual,
            [
                legacy_bounds[0],
                legacy_bounds[1],
                clip_right - legacy_bounds[0],
                legacy_bounds[3],
            ],
        );
        assert!(actual[2] > legacy_bounds[2]);
        assert_matches_renderer(&snapshot, &labels, &italic);
    }

    #[test]
    fn italic_top_shear_can_leave_a_sliver_where_legacy_geometry_is_clipped() {
        let (base_snapshot, base_labels) = prepared("<i>AB</i>", true, full_clip());
        let (origin, size) = absolute_glyph(
            &base_snapshot.elements[0],
            &base_labels[0],
            &base_labels[0].run.glyphs()[1],
        );
        let shift = voxy_gameplay::ui_rich_text_italic_shift(size.y);
        let right = origin.x + size.x;
        // Clip left cuts only the top-right sheared triangle of the last glyph.
        let clip_left = right + shift * 0.25;
        let clip = [clip_left, 0.0, VIEWPORT[0] - clip_left, VIEWPORT[1]];

        let (legacy_snapshot, legacy_labels) = prepared("AB", false, clip);
        let legacy = metrics(&legacy_snapshot.elements[0], &legacy_labels[0]);
        assert_eq!(legacy["fullyClipped"], 2);
        assert_eq!(legacy["partlyClipped"], 0);
        assert!(legacy["visibleBounds"].is_null());
        assert!(rendered_bounds(&legacy_snapshot, &legacy_labels).is_none());

        let (snapshot, labels) = prepared("<i>AB</i>", true, clip);
        let italic = metrics(&snapshot.elements[0], &labels[0]);
        assert_eq!(italic["glyphs"], 2);
        assert_eq!(italic["fullyClipped"], 1);
        assert_eq!(italic["partlyClipped"], 1);
        let actual = bounds_of(&italic).expect("sheared sliver bounds");
        assert_rect_near(actual, [clip_left, origin.y, shift * 0.75, size.y * 0.75]);
        assert_matches_renderer(&snapshot, &labels, &italic);

        // Just past the sheared top-right corner the glyph is fully clipped.
        let beyond = right + shift + 0.5;
        let (snapshot, labels) = prepared(
            "<i>AB</i>",
            true,
            [beyond, 0.0, VIEWPORT[0] - beyond, VIEWPORT[1]],
        );
        let clipped = metrics(&snapshot.elements[0], &labels[0]);
        assert_eq!(clipped["fullyClipped"], 2);
        assert_eq!(clipped["partlyClipped"], 0);
        assert!(clipped["visibleBounds"].is_null());
        assert!(rendered_bounds(&snapshot, &labels).is_none());
    }

    #[test]
    fn non_italic_metrics_stay_bit_identical_to_the_legacy_geometry() {
        let (base_snapshot, base_labels) = prepared("AB", false, full_clip());
        let (origin, size) = absolute_glyph(
            &base_snapshot.elements[0],
            &base_labels[0],
            &base_labels[0].run.glyphs()[0],
        );
        let clipped = [
            origin.x + size.x * 0.25,
            origin.y + size.y * 0.25,
            VIEWPORT[0] - origin.x,
            VIEWPORT[1] - origin.y,
        ];
        for clip in [full_clip(), clipped] {
            let (snapshot, labels) = prepared("AB", false, clip);
            let actual = metrics(&snapshot.elements[0], &labels[0]);
            assert_eq!(
                actual,
                legacy_metrics(&snapshot.elements[0], &labels[0]),
                "non-italic metrics changed for clip {clip:?}"
            );
            assert_matches_renderer(&snapshot, &labels, &actual);
        }

        // A rich text span without italic must remain the unsheared path.
        let (plain_snapshot, plain_labels) = prepared("AB", false, full_clip());
        let (bold_snapshot, bold_labels) = prepared("<b>AB</b>", true, full_clip());
        assert_eq!(
            metrics(&plain_snapshot.elements[0], &plain_labels[0]),
            metrics(&bold_snapshot.elements[0], &bold_labels[0])
        );
    }
}
