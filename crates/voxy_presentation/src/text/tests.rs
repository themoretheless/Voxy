use super::*;
use voxy_gameplay::{
    UiCanvasGroup, UiElement, UiRichText, UiText, UiTextBestFit, UiTextOutline, UiTextShadow,
    prepare_ui_text,
};

/// The font of the reference projects, so these cases run on every machine.
fn axis_font() -> voxy_text::TextFont {
    voxy_text::TextFont::parse(
        include_bytes!("../../../../examples/reference-3d-action/fonts/axis.ttf"),
        voxy_text::FontLimits {
            max_font_bytes: 128 * 1024,
            max_glyph_pixels: 16384,
            max_size: 128.0,
        },
    )
    .unwrap()
}

fn effect_scene(with_outline: bool) -> voxy_scene::SceneGraph {
    let mut scene = voxy_scene::SceneGraph::new(1);
    let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
    scene
        .insert_component(
            owner,
            UiElement {
                origin: [0.0; 2],
                size: [1.0; 2],
                color: [0.0; 4],
                layer: 0,
                enabled: true,
                action: None,
                text: Some(UiText {
                    font: "interface".into(),
                    content: "PLAY".into(),
                    size: 20.0,
                    color: [1.0, 0.9, 0.8, 1.0],
                }),
            },
        )
        .unwrap();
    scene
        .insert_component(
            owner,
            UiCanvasGroup {
                alpha: 0.5,
                interactable: true,
                blocks_raycasts: true,
                ignore_parent_groups: false,
            },
        )
        .unwrap();
    if with_outline {
        scene
            .insert_component(
                owner,
                UiTextShadow {
                    offset: [2.0, 3.0],
                    color: [0.25, 0.5, 0.75, 0.8],
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                UiTextOutline {
                    color: [0.0, 0.0, 0.0, 1.0],
                    distance: 1.5,
                },
            )
            .unwrap();
    }
    scene
}

#[test]
fn text_passes_follow_shadow_outline_main_order_offsets_alpha_and_clip() {
    let font = axis_font();
    let scene = effect_scene(true);
    let snapshot = voxy_gameplay::extract_scene_ui(&scene, [128.0; 2], 1).unwrap();
    let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
    let label = &labels[0];
    let element = &snapshot.elements[0];
    assert_eq!(label.clip, element.text_clip().unwrap());
    let layouts = pass_layouts(label, element);
    assert_eq!(layouts.len(), 6);
    let offsets = [
        [2.0, 3.0],
        [-1.5, 0.0],
        [1.5, 0.0],
        [0.0, -1.5],
        [0.0, 1.5],
        [0.0, 0.0],
    ];
    for (layout, offset) in layouts.iter().zip(offsets) {
        assert!((layout.0[0] - (label.origin[0] + offset[0])).abs() < 1e-6);
        assert!((layout.0[1] - (label.origin[1] + offset[1])).abs() < 1e-6);
    }
    // CanvasGroup alpha multiplies shadow (0.8 * 0.5), outline (1.0 * 0.5)
    // and main text (1.0 * 0.5), but not the element fill which is zero.
    assert!((layouts[0].1[3] - 0.4).abs() < 1e-6, "{:?}", layouts[0].1);
    for layout in &layouts[1..5] {
        assert!((layout.1[3] - 0.5).abs() < 1e-6, "{:?}", layout.1);
        assert_eq!(layout.1, [0.0, 0.0, 0.0, 0.5]);
    }
    assert_eq!(layouts[5].1, [1.0, 0.9, 0.8, 0.5]);
    assert_eq!(layouts[0].1, [0.25, 0.5, 0.75, 0.4]);
}

#[test]
fn legacy_label_keeps_one_main_pass_without_effect_fields() {
    let font = axis_font();
    let scene = effect_scene(false);
    let snapshot = voxy_gameplay::extract_scene_ui(&scene, [128.0; 2], 1).unwrap();
    let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
    let element = &snapshot.elements[0];
    assert!(element.text_shadow.is_none());
    assert!(element.text_outline.is_none());
    let layouts = pass_layouts(&labels[0], element);
    assert_eq!(layouts.len(), 1);
    assert_eq!(layouts[0].0, labels[0].origin);
    assert_eq!(
        layouts[0].1,
        element.descriptor.text.as_ref().unwrap().color
    );
}

fn unicode_test_font() -> Option<voxy_text::TextFont> {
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

fn rich_effect_scene() -> (voxy_scene::SceneGraph, voxy_scene::NodeId) {
    let mut scene = voxy_scene::SceneGraph::new(1);
    let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
    scene
        .insert_component(
            owner,
            UiElement {
                origin: [0.0; 2],
                size: [1.0; 2],
                color: [0.0; 4],
                layer: 0,
                enabled: true,
                action: None,
                text: Some(UiText {
                    font: "interface".into(),
                    content: "A <color=#ff0000>B</color>".into(),
                    size: 20.0,
                    color: [1.0, 0.9, 0.8, 0.6],
                }),
            },
        )
        .unwrap();
    scene.insert_component(owner, UiRichText {}).unwrap();
    scene
        .insert_component(
            owner,
            UiTextShadow {
                offset: [2.0, 3.0],
                color: [0.25, 0.5, 0.75, 0.8],
            },
        )
        .unwrap();
    scene
        .insert_component(
            owner,
            UiTextOutline {
                color: [0.1, 0.2, 0.3, 1.0],
                distance: 1.5,
            },
        )
        .unwrap();
    (scene, owner)
}

#[test]
fn rich_text_tints_only_main_glyphs_by_source_cluster_byte_offset() {
    let Some(font) = unicode_test_font() else {
        eprintln!("skipping rich text test: no Unicode system font");
        return;
    };
    let (mut scene, owner) = rich_effect_scene();
    let snapshot = voxy_gameplay::extract_scene_ui(&scene, [128.0; 2], 1).unwrap();
    let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
    let label = &labels[0];
    let element = &snapshot.elements[0];
    assert_eq!(element.descriptor.text.as_ref().unwrap().content, "A B");
    assert_eq!(element.rich_text.as_deref().unwrap().len(), 1);
    // `cluster` is a source byte offset, not a glyph index: the space at
    // byte 1 is omitted and "B" carries cluster byte 2.
    let clusters = label
        .run
        .glyphs()
        .iter()
        .map(|glyph| glyph.cluster as usize)
        .collect::<Vec<_>>();
    assert_eq!(clusters, [0, 2]);
    let layouts = pass_layouts(label, element);
    assert_eq!(layouts.len(), 6);
    // Shadow and four outline passes keep their uniform pass colours.
    for pass_index in 0..5 {
        let glyphs = pass_glyphs(label, element, pass_index, 6).collect::<Vec<_>>();
        assert_eq!(glyphs.len(), label.run.glyphs().len());
        assert!(glyphs.iter().all(|glyph| glyph.color.is_none()));
    }
    assert_eq!(layouts[0].1, [0.25, 0.5, 0.75, 0.8]);
    for layout in &layouts[1..5] {
        assert_eq!(layout.1, [0.1, 0.2, 0.3, 1.0]);
    }
    let main = pass_glyphs(label, element, 5, 6).collect::<Vec<_>>();
    for (glyph, shaped) in main.iter().zip(label.run.glyphs()) {
        if shaped.cluster == 2 {
            let color = glyph.color.expect("rich span glyph colour");
            assert_eq!([color[0], color[1], color[2]], [1.0, 0.0, 0.0]);
            assert!((color[3] - 0.6).abs() < f32::EPSILON);
        } else {
            assert!(glyph.color.is_none());
        }
    }
    // A legacy label leaves every glyph uncoloured so the main pass keeps
    // `UiText.color` exactly as before.
    scene.remove_component::<UiRichText>(owner).unwrap();
    let legacy = voxy_gameplay::extract_scene_ui(&scene, [128.0; 2], 1).unwrap();
    let legacy_labels = prepare_ui_text(&legacy, |_| Some(&font)).unwrap();
    let legacy_element = &legacy.elements[0];
    assert!(legacy_element.rich_text.is_none());
    assert!(
        pass_glyphs(&legacy_labels[0], legacy_element, 5, 6).all(|glyph| glyph.color.is_none())
    );
}

fn style_effect_scene(content: &str) -> (voxy_scene::SceneGraph, voxy_scene::NodeId) {
    let mut scene = voxy_scene::SceneGraph::new(1);
    let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
    scene
        .insert_component(
            owner,
            UiElement {
                origin: [0.0; 2],
                size: [1.0; 2],
                color: [0.0; 4],
                layer: 0,
                enabled: true,
                action: None,
                text: Some(UiText {
                    font: "interface".into(),
                    content: content.into(),
                    size: 20.0,
                    color: [1.0, 0.9, 0.8, 0.6],
                }),
            },
        )
        .unwrap();
    scene.insert_component(owner, UiRichText {}).unwrap();
    scene
        .insert_component(
            owner,
            UiTextShadow {
                offset: [2.0, 3.0],
                color: [0.25, 0.5, 0.75, 0.8],
            },
        )
        .unwrap();
    scene
        .insert_component(
            owner,
            UiTextOutline {
                color: [0.1, 0.2, 0.3, 1.0],
                distance: 1.5,
            },
        )
        .unwrap();
    (scene, owner)
}

#[test]
fn rich_text_bold_adds_a_main_pass_copy_only() {
    let Some(font) = unicode_test_font() else {
        return;
    };
    let (scene, _) = style_effect_scene("<b>A</b> B");
    let snapshot = voxy_gameplay::extract_scene_ui(&scene, [128.0; 2], 1).unwrap();
    let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
    let label = &labels[0];
    let element = &snapshot.elements[0];
    assert_eq!(element.descriptor.text.as_ref().unwrap().content, "A B");
    let shaped = label.run.glyphs();
    assert_eq!(shaped.len(), 2);
    assert_eq!((shaped[0].cluster, shaped[1].cluster), (0, 2));
    let layouts = pass_layouts(label, element);
    assert_eq!(layouts.len(), 6);
    // Shadow and outline passes keep exactly one copy of each glyph.
    for pass_index in 0..5 {
        let glyphs = pass_glyphs(label, element, pass_index, 6).collect::<Vec<_>>();
        assert_eq!(glyphs.len(), shaped.len());
        assert!(glyphs.iter().all(|glyph| glyph.color.is_none()));
    }
    let main = pass_glyphs(label, element, 5, 6).collect::<Vec<_>>();
    assert_eq!(main.len(), 3, "two base glyphs plus one bold copy");
    assert_eq!(main[0].origin, shaped[0].origin);
    assert_eq!(
        main[1].origin,
        [
            shaped[0].origin[0] + voxy_gameplay::UI_RICH_TEXT_BOLD_OFFSET[0],
            shaped[0].origin[1] + voxy_gameplay::UI_RICH_TEXT_BOLD_OFFSET[1],
        ]
    );
    assert_eq!(main[1].offset, shaped[0].region.origin);
    assert_eq!(main[1].size, shaped[0].region.size);
    assert_eq!(main[2].origin, shaped[1].origin);
    assert!(main.iter().all(|glyph| glyph.color.is_none()));

    // Legacy: no UiRichText, no bold copy and no colour.
    let (mut legacy, owner) = style_effect_scene("AB");
    legacy.remove_component::<UiRichText>(owner).unwrap();
    let legacy = voxy_gameplay::extract_scene_ui(&legacy, [128.0; 2], 1).unwrap();
    let legacy_labels = prepare_ui_text(&legacy, |_| Some(&font)).unwrap();
    let legacy_main = pass_glyphs(&legacy_labels[0], &legacy.elements[0], 5, 6).collect::<Vec<_>>();
    assert_eq!(legacy_main.len(), 2);
    assert!(legacy_main.iter().all(|glyph| glyph.color.is_none()));
    assert!(legacy.elements[0].rich_text.is_none());
}

#[test]
fn rich_text_italic_shears_main_pass_only_and_bold_copies_shear_too() {
    let Some(font) = unicode_test_font() else {
        return;
    };
    let (scene, _) = style_effect_scene("<i>A</i> B");
    let snapshot = voxy_gameplay::extract_scene_ui(&scene, [128.0; 2], 1).unwrap();
    let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
    let label = &labels[0];
    let element = &snapshot.elements[0];
    assert_eq!(element.descriptor.text.as_ref().unwrap().content, "A B");
    assert_eq!(label.run.glyphs().len(), 2);
    let slant = voxy_gameplay::UI_RICH_TEXT_ITALIC_SLANT;
    // Shadow and outline passes never shear, have no bold copy and keep
    // their un-styled glyph counts.
    for pass_index in 0..5 {
        let glyphs = pass_glyphs(label, element, pass_index, 6).collect::<Vec<_>>();
        assert_eq!(glyphs.len(), label.run.glyphs().len());
        assert!(glyphs.iter().all(|glyph| glyph.shear == 0.0));
    }
    let main = pass_glyphs(label, element, 5, 6).collect::<Vec<_>>();
    assert_eq!(main.len(), 2);
    assert_eq!(main[0].shear, slant);
    assert_eq!(main[1].shear, 0.0);
    assert_eq!(main[0].origin, label.run.glyphs()[0].origin);
    assert_eq!(main[1].origin, label.run.glyphs()[1].origin);

    // `<b><i>` composes: the bold copy is offset by the shared bold vector
    // and is sheared by the same slope as its base glyph.
    let (scene, _) = style_effect_scene("<b><i>A</i></b>");
    let snapshot = voxy_gameplay::extract_scene_ui(&scene, [128.0; 2], 1).unwrap();
    let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
    let label = &labels[0];
    let element = &snapshot.elements[0];
    let shaped = label.run.glyphs();
    assert_eq!(shaped.len(), 1);
    let main = pass_glyphs(label, element, 5, 6).collect::<Vec<_>>();
    assert_eq!(main.len(), 2, "italic base plus sheared bold copy");
    assert_eq!(main[0].shear, slant);
    assert_eq!(main[1].shear, slant);
    assert_eq!(main[1].origin[0], shaped[0].origin[0] + 0.5);
    assert_eq!(main[1].origin[1], shaped[0].origin[1]);
    assert_eq!(main[1].size, shaped[0].region.size);
    assert_eq!(main[1].offset, shaped[0].region.origin);
    for pass_index in 0..5 {
        assert!(pass_glyphs(label, element, pass_index, 6).all(|glyph| glyph.shear == 0.0));
    }

    // Legacy and style-free labels keep zero shear and no extra copies.
    let (mut legacy, owner) = style_effect_scene("AB");
    legacy.remove_component::<UiRichText>(owner).unwrap();
    let legacy = voxy_gameplay::extract_scene_ui(&legacy, [128.0; 2], 1).unwrap();
    let legacy_labels = prepare_ui_text(&legacy, |_| Some(&font)).unwrap();
    let legacy_main = pass_glyphs(&legacy_labels[0], &legacy.elements[0], 5, 6).collect::<Vec<_>>();
    assert_eq!(legacy_main.len(), 2);
    assert!(legacy_main.iter().all(|glyph| glyph.shear == 0.0));
}

#[test]
fn rich_text_decorations_map_to_rects_and_clip_like_the_shared_geometry() {
    let Some(font) = unicode_test_font() else {
        return;
    };
    let (scene, _) = style_effect_scene("<color=#ff0000><u>A</u></color> <s>B</s>");
    let snapshot = voxy_gameplay::extract_scene_ui(&scene, [128.0; 2], 1).unwrap();
    let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
    let label = &labels[0];
    let element = &snapshot.elements[0];
    let decorations = element.rich_text_decorations(label);
    assert_eq!(decorations.len(), 2);
    let rects = decoration_rects(label, element);
    assert_eq!(rects.len(), decorations.len());
    for ((rect, color), decoration) in rects.iter().zip(&decorations) {
        assert_eq!(*rect, decoration.rect);
        assert_eq!(*color, decoration.color);
    }
    assert_eq!(rects[0].1, element.main_text_glyph_color(0).unwrap());
    assert_eq!(rects[1].1, element.descriptor.text.as_ref().unwrap().color);

    // Style-free rich text and legacy labels add no quad layer.
    let (plain_scene, _) = style_effect_scene("AB");
    let plain = voxy_gameplay::extract_scene_ui(&plain_scene, [128.0; 2], 1).unwrap();
    let plain_labels = prepare_ui_text(&plain, |_| Some(&font)).unwrap();
    assert!(decoration_rects(&plain_labels[0], &plain.elements[0]).is_empty());
    let (legacy_scene, _) = style_effect_scene("AB");
    let mut legacy = legacy_scene;
    let legacy_owner = legacy
        .components::<UiRichText>()
        .next()
        .map(|(owner, _)| owner)
        .unwrap();
    legacy.remove_component::<UiRichText>(legacy_owner).unwrap();
    let legacy = voxy_gameplay::extract_scene_ui(&legacy, [128.0; 2], 1).unwrap();
    let legacy_labels = prepare_ui_text(&legacy, |_| Some(&font)).unwrap();
    assert!(decoration_rects(&legacy_labels[0], &legacy.elements[0]).is_empty());

    // The decoration quad is cut by the label's text clip.
    let (scene, _) = style_effect_scene("<u>A</u>");
    let mut clipped = voxy_gameplay::extract_scene_ui(&scene, [128.0; 2], 1).unwrap();
    clipped.elements[0].clip = Some([0.0, 0.0, 128.0, 23.0]);
    let labels = prepare_ui_text(&clipped, |_| Some(&font)).unwrap();
    let rects = decoration_rects(&labels[0], &clipped.elements[0]);
    assert_eq!(rects.len(), 1);
    assert!((rects[0].0[1] - 22.0).abs() < 1e-4, "{:?}", rects[0].0);
    assert!((rects[0].0[3] - 1.0).abs() < 1e-4, "{:?}", rects[0].0);
}

#[test]
fn best_fit_chosen_size_drives_pass_layouts_glyphs_and_decorations() {
    let Some(font) = unicode_test_font() else {
        return;
    };
    let best_fit = UiTextBestFit {
        min_size: 8.0,
        max_size: 32.0,
    };
    let (mut scene, owner) = style_effect_scene("<u>A B C D</u>");
    scene
        .component_mut::<UiElement>(owner)
        .unwrap()
        .unwrap()
        .size = [0.08, 1.0];
    scene.insert_component(owner, best_fit).unwrap();
    let snapshot = voxy_gameplay::extract_scene_ui(&scene, [128.0; 2], 1).unwrap();
    let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
    let label = &labels[0];
    let element = &snapshot.elements[0];
    let chosen = label.font_size;
    assert!(chosen < 32.0, "the narrow label must shrink: {chosen}");
    assert_eq!(label.source.size, 20.0);
    assert_eq!(element.text_best_fit, Some(best_fit));

    let layouts = pass_layouts(label, element);
    assert_eq!(layouts.len(), 6, "shadow + outline + main passes");
    assert_eq!(layouts[5].0, label.origin);
    let main = pass_glyphs(label, element, 5, 6).collect::<Vec<_>>();
    assert!(!main.is_empty());
    assert_eq!(main.len(), label.run.glyphs().len());

    // Native decoration rect mapping and baseline agree with the shared
    // chosen-size geometry rather than the 20 px authored descriptor.
    let decorations = element.rich_text_decorations(label);
    let underline = decorations
        .iter()
        .find(|decoration| decoration.kind == voxy_gameplay::UiRichTextDecorationKind::Underline)
        .expect("best-fit underline");
    let expected_y =
        label.origin[1] + chosen + voxy_gameplay::ui_rich_text_underline_offset(chosen);
    assert!((underline.rect[1] - expected_y).abs() < 1e-3);
    assert!(
        (underline.rect[1]
            - (label.origin[1] + 20.0 + voxy_gameplay::ui_rich_text_underline_offset(20.0)))
        .abs()
            > 1e-3
    );
    let rects = decoration_rects(label, element);
    assert_eq!(rects.len(), decorations.len());
    for ((rect, color), decoration) in rects.iter().zip(&decorations) {
        assert_eq!(*rect, decoration.rect);
        assert_eq!(*color, decoration.color);
    }

    // A legacy label authored at the chosen size shapes the same run and
    // produces the same pass layouts.
    let (mut legacy, legacy_owner) = style_effect_scene("<u>A B C D</u>");
    legacy
        .component_mut::<UiElement>(legacy_owner)
        .unwrap()
        .unwrap()
        .size = [0.08, 1.0];
    legacy
        .component_mut::<UiElement>(legacy_owner)
        .unwrap()
        .unwrap()
        .text
        .as_mut()
        .unwrap()
        .size = chosen;
    let legacy_snapshot = voxy_gameplay::extract_scene_ui(&legacy, [128.0; 2], 1).unwrap();
    let legacy_labels = prepare_ui_text(&legacy_snapshot, |_| Some(&font)).unwrap();
    assert_eq!(legacy_labels[0].font_size, chosen);
    assert_eq!(legacy_labels[0].run.checkpoint(), label.run.checkpoint());
    assert_eq!(
        pass_layouts(&legacy_labels[0], &legacy_snapshot.elements[0]),
        layouts
    );
}

#[test]
fn mixed_size_glyphs_keep_per_glyph_geometry_and_sized_decorations() {
    let font = axis_font();
    let (scene, _) = style_effect_scene("<u><size=40><b><i>B</i></b></size></u><u>a</u>");
    let snapshot = voxy_gameplay::extract_scene_ui(&scene, [128.0; 2], 1).unwrap();
    let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
    let label = &labels[0];
    let element = &snapshot.elements[0];
    assert_eq!(element.descriptor.text.as_ref().unwrap().content, "Ba");
    assert_eq!(label.run.lines().len(), 1);
    assert_eq!(label.run.lines()[0].size.to_bits(), 40.0_f32.to_bits());
    let big = &label.run.glyphs()[0];
    let small = &label.run.glyphs()[1];
    assert_eq!((big.cluster, small.cluster), (0, 1));
    assert!(big.region.size[1] > small.region.size[1]);
    assert!(big.region.size[0] > small.region.size[0]);
    let layouts = pass_layouts(label, element);
    assert_eq!(layouts.len(), 6);
    // Shadow and outline passes carry the same mixed-size geometry, one
    // copy per glyph, without shear or rich colours.
    for pass_index in 0..5 {
        let glyphs = pass_glyphs(label, element, pass_index, 6).collect::<Vec<_>>();
        assert_eq!(glyphs.len(), 2);
        assert_eq!(glyphs[0].size, big.region.size);
        assert_eq!(glyphs[1].size, small.region.size);
        assert!(glyphs[0].size[1] > glyphs[1].size[1]);
        assert!(
            glyphs
                .iter()
                .all(|glyph| glyph.shear == 0.0 && glyph.color.is_none())
        );
    }
    let slant = voxy_gameplay::UI_RICH_TEXT_ITALIC_SLANT;
    let offset = voxy_gameplay::UI_RICH_TEXT_BOLD_OFFSET;
    let main = pass_glyphs(label, element, 5, 6).collect::<Vec<_>>();
    assert_eq!(main.len(), 3, "the 40 px B, its bold copy, then a");
    assert_eq!(main[0].origin, big.origin);
    assert_eq!(main[0].size, big.region.size);
    assert_eq!(main[0].shear, slant);
    assert_eq!(
        main[1].origin,
        [big.origin[0] + offset[0], big.origin[1] + offset[1]]
    );
    assert_eq!(main[1].size, big.region.size);
    assert_eq!(main[1].shear, slant);
    assert_eq!(main[2].origin, small.origin);
    assert_eq!(main[2].size, small.region.size);
    assert_eq!(main[2].shear, 0.0);

    // Decoration quads follow the shared per-glyph metrics: one underline
    // segment per glyph size on the shared baseline.
    let rects = decoration_rects(label, element);
    let expected = element.rich_text_decorations(label);
    assert_eq!(rects.len(), 2);
    assert_eq!(rects.len(), expected.len());
    for (rect, decoration) in rects.iter().zip(&expected) {
        assert_eq!(*rect, (decoration.rect, decoration.color));
    }
    assert!((rects[0].0[3] - voxy_gameplay::ui_rich_text_thickness(40.0)).abs() < 1e-2);
    assert!((rects[1].0[3] - voxy_gameplay::ui_rich_text_thickness(20.0)).abs() < 1e-2);
    assert!(rects[0].0[1] > rects[1].0[1]);
}
