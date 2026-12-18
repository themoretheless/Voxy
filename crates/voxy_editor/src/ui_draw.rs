//! CPU overlay geometry; device upload/publication stays with the graphics owner.
use crate::EditorError;
use glam::Vec2;
use std::{collections::HashMap, sync::Arc};
use voxy_gameplay::{PreparedUiText, SceneUiSnapshot, UiElementSnapshot, control_overlay_rects};
use voxy_render::{SceneMesh, Sprite, SpriteBatch, UiGlyphQuad, push_ui_glyph_quad};
use voxy_scene::NodeId;
use voxy_text::TextRun;

/// Aggregate UI text draw glyph budget; decoration passes may emit up to six
/// copies (one shadow, four outline neighbours, main) of a prepared run and
/// the main pass may add one faux-bold copy per glyph. Faux-italic shear only
/// changes a quad's vertices (up to eight after clipping), not this glyph
/// count; its batch uses a larger vertex budget.
const MAX_UI_TEXT_DRAW_GLYPHS: usize = 8192 * 7;

// The renderer's unsheared path and non-italic layout diagnostics share this
// crop bit-for-bit.
pub(super) fn glyph_geometry(
    rect: [f32; 4],
    label: &PreparedUiText,
    glyph: &voxy_text::PlacedGlyph,
    clip: [f32; 4],
) -> Option<[Vec2; 4]> {
    let [origin, size] = glyph_rect(rect, label, glyph);
    if size.min_element() <= 0.0 {
        return None;
    }
    // Intersect in the glyph's local [0,1] domain. A roundtrip via
    // (origin + size) - origin can exceed size at fractional origins,
    // rejecting a fully visible glyph or changing its atlas endpoints.
    let crop_min = ((Vec2::new(clip[0], clip[1]) - origin) / size).max(Vec2::ZERO);
    let crop_max =
        ((Vec2::new(clip[0] + clip[2], clip[1] + clip[3]) - origin) / size).min(Vec2::ONE);
    if (crop_max - crop_min).min_element() <= 0.0 {
        return None;
    }
    Some([origin, size, crop_min, crop_max])
}

/// Push one atlas-sampled glyph quad for an already clipped glyph geometry.
fn push_label_glyph(
    batch: &mut SpriteBatch,
    glyph: &voxy_text::PlacedGlyph,
    geometry: [Vec2; 4],
    viewport: Vec2,
    color: [f32; 4],
    atlas_size: Vec2,
) -> Result<(), EditorError> {
    let [origin, size, crop_min, crop_max] = geometry;
    let mut sprite = Sprite::from_logical_rect(origin, size, viewport, color)?;
    sprite.uv_min =
        Vec2::new(glyph.region.origin[0] as f32, glyph.region.origin[1] as f32) / atlas_size;
    sprite.uv_max = sprite.uv_min + size / atlas_size;
    batch.push(sprite.cropped(crop_min, crop_max)?)?;
    Ok(())
}

/// Un-sheared absolute logical glyph rectangle and size for one text pass.
fn glyph_rect(
    pass_rect: [f32; 4],
    label: &PreparedUiText,
    glyph: &voxy_text::PlacedGlyph,
) -> [Vec2; 2] {
    let origin = Vec2::new(
        pass_rect[0] + label.align_offset,
        pass_rect[1] + label.valign_offset,
    ) + Vec2::from_array(glyph.origin);
    let size = Vec2::new(glyph.region.size[0] as f32, glyph.region.size[1] as f32);
    [origin, size]
}

/// Renderer-identical main-pass visibility of one glyph within its text clip.
#[derive(Clone, Copy, Debug)]
pub(super) struct GlyphVisibility {
    /// `[min, max]` of the visible geometry in absolute logical pixels.
    pub(super) bounds: [Vec2; 2],
    /// Whether the text clip cut the glyph geometry.
    pub(super) clipped: bool,
}

/// The geometry the final main text pass submits for one glyph, from the
/// renderer's clipping path. `None` means the glyph is fully clipped.
///
/// An unsheared glyph keeps the legacy axis-aligned crop arithmetic, so
/// non-italic diagnostics stay bit-identical. A faux-italic glyph uses the
/// shared exact polygon clip [`voxy_render::clip_sheared_ui_glyph_quad`] that
/// [`push_glyph_quad`] submits.
pub(super) fn main_glyph_visibility(
    element: &UiElementSnapshot,
    label: &PreparedUiText,
    glyph: &voxy_text::PlacedGlyph,
    clip: [f32; 4],
) -> Option<GlyphVisibility> {
    let shear = element
        .main_text_glyph_style(glyph.cluster as usize)
        .italic_shear();
    if shear == 0.0 {
        let [origin, size, lo, hi] = glyph_geometry(element.rect, label, glyph, clip)?;
        return Some(GlyphVisibility {
            bounds: [origin + lo * size, origin + hi * size],
            clipped: lo != Vec2::ZERO || hi != Vec2::ONE,
        });
    }
    let [origin, size] = glyph_rect(element.rect, label, glyph);
    let clipped = voxy_render::clip_sheared_ui_glyph_quad(origin, size, clip, shear)?;
    let [min_x, min_y, max_x, max_y] = clipped.bounds();
    Some(GlyphVisibility {
        bounds: [Vec2::new(min_x, min_y), Vec2::new(max_x, max_y)],
        clipped: clipped.is_clipped(),
    })
}

/// Push one glyph quad (a main-pass glyph or the synthetic bold copy). A zero
/// `shear` keeps the legacy axis-aligned crop path bit-for-bit; non-zero shear
/// takes the shared faux-italic polygon path, which clips the sheared glyph
/// exactly to `clip`. Returns whether visible geometry was emitted.
#[expect(
    clippy::too_many_arguments,
    reason = "glyph atlas, clip and label context mirror push_label_glyph"
)]
fn push_glyph_quad(
    batch: &mut SpriteBatch,
    glyph: &voxy_text::PlacedGlyph,
    pass_rect: [f32; 4],
    label: &PreparedUiText,
    clip: [f32; 4],
    viewport: Vec2,
    color: [f32; 4],
    atlas_size: Vec2,
    shear: f32,
) -> Result<bool, EditorError> {
    if shear == 0.0 {
        let Some(geometry) = glyph_geometry(pass_rect, label, glyph, clip) else {
            return Ok(false);
        };
        push_label_glyph(batch, glyph, geometry, viewport, color, atlas_size)?;
        return Ok(true);
    }
    let [origin, size] = glyph_rect(pass_rect, label, glyph);
    let uv_min =
        Vec2::new(glyph.region.origin[0] as f32, glyph.region.origin[1] as f32) / atlas_size;
    let uv_max = uv_min + size / atlas_size;
    let emitted = push_ui_glyph_quad(
        batch,
        UiGlyphQuad {
            origin,
            size,
            uv_min,
            uv_max,
            color,
            clip,
            viewport,
            shear,
        },
    )?;
    Ok(emitted)
}

/// Push the synthetic second main-pass glyph copy for `<b>` at the shared
/// logical offset, inheriting the main glyph's italic shear. Returns whether a
/// visible copy was emitted.
#[expect(
    clippy::too_many_arguments,
    reason = "glyph atlas, clip and label context mirror push_label_glyph"
)]
fn push_bold_glyph_copy(
    batch: &mut SpriteBatch,
    glyph: &voxy_text::PlacedGlyph,
    pass_rect: [f32; 4],
    label: &PreparedUiText,
    clip: [f32; 4],
    viewport: Vec2,
    color: [f32; 4],
    atlas_size: Vec2,
    shear: f32,
) -> Result<bool, EditorError> {
    let bold_rect = [
        pass_rect[0] + voxy_gameplay::UI_RICH_TEXT_BOLD_OFFSET[0],
        pass_rect[1] + voxy_gameplay::UI_RICH_TEXT_BOLD_OFFSET[1],
        pass_rect[2],
        pass_rect[3],
    ];
    push_glyph_quad(
        batch, glyph, bold_rect, label, clip, viewport, color, atlas_size, shear,
    )
}

/// Push the untextured underline/strikethrough quad mesh for one label after
/// its main glyph pass. Style-free and legacy labels push nothing.
fn push_rich_text_decorations(
    draws: &mut Vec<UiDrawMesh>,
    element: &voxy_gameplay::UiElementSnapshot,
    label: &PreparedUiText,
    viewport: Vec2,
) -> Result<(), EditorError> {
    let decorations = element.rich_text_decorations(label);
    if decorations.is_empty() {
        return Ok(());
    }
    let mut batch = SpriteBatch::new(decorations.len());
    for decoration in decorations {
        batch.push(Sprite::from_logical_rect(
            Vec2::new(decoration.rect[0], decoration.rect[1]),
            Vec2::new(decoration.rect[2], decoration.rect[3]),
            viewport,
            decoration.color,
        )?)?;
    }
    draws.push(UiDrawMesh {
        owner: element.owner,
        mesh: batch.mesh()?,
        atlas: None,
        image: None,
    });
    Ok(())
}

#[derive(Debug)]
pub(super) struct UiDrawMesh {
    pub(super) owner: NodeId,
    pub(super) mesh: SceneMesh,
    /// None selects the graphics owner's existing white texture.
    pub(super) atlas: Option<Arc<TextRun>>,
    /// Logical UI image texture key resolved during publication; None keeps
    /// the existing white fallback for rectangles, controls and labels.
    pub(super) image: Option<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct FocusRing {
    pub(super) owner: NodeId,
    pub(super) viewport: [f32; 2],
    pub(super) clip: [f32; 4],
}
impl FocusRing {
    pub(super) fn mesh(&self) -> Result<UiDrawMesh, EditorError> {
        let [x, y, width, height] = self.clip;
        if self.clip.iter().any(|value| !value.is_finite()) || width <= 0.0 || height <= 0.0 {
            return Err("invalid UI focus clip".into());
        }
        let thickness = 2.0_f32.min(width * 0.5).min(height * 0.5);
        let mut batch = SpriteBatch::new(4);
        for (origin, size) in [
            ([x, y], [width, thickness]),
            ([x, y + height - thickness], [width, thickness]),
            ([x, y + thickness], [thickness, height - 2.0 * thickness]),
            (
                [x + width - thickness, y + thickness],
                [thickness, height - 2.0 * thickness],
            ),
        ] {
            if size[0] <= 0.0 || size[1] <= 0.0 {
                continue;
            }
            batch.push(Sprite::from_logical_rect(
                Vec2::from_array(origin),
                Vec2::from_array(size),
                Vec2::from_array(self.viewport),
                [1.0, 0.85, 0.15, 1.0],
            )?)?;
        }
        Ok(UiDrawMesh {
            owner: self.owner,
            mesh: batch.mesh()?,
            atlas: None,
            image: None,
        })
    }
}
fn element_mesh(
    element: &voxy_gameplay::UiElementSnapshot,
    clip: [f32; 4],
    viewport: Vec2,
) -> Result<Option<SceneMesh>, EditorError> {
    let overlays =
        element
            .control
            .zip(element.control_state)
            .map_or_else(Vec::new, |(control, state)| {
                control_overlay_rects(
                    control,
                    state,
                    element.indicator_clip(clip),
                    element.enabled,
                )
            });
    let mut batch = SpriteBatch::new(1 + overlays.len());
    let mut has_geometry = false;
    if element.descriptor.color[3] > 0.0 {
        batch.push(Sprite::from_logical_rect(
            Vec2::new(clip[0], clip[1]),
            Vec2::new(clip[2], clip[3]),
            viewport,
            element.descriptor.color,
        )?)?;
        has_geometry = true;
    }
    for (rect, color) in overlays {
        if color[3] <= 0.0 {
            continue;
        }
        batch.push(Sprite::from_logical_rect(
            Vec2::new(rect[0], rect[1]),
            Vec2::new(rect[2], rect[3]),
            viewport,
            color,
        )?)?;
        has_geometry = true;
    }
    if has_geometry {
        Ok(Some(batch.mesh()?))
    } else {
        Ok(None)
    }
}
fn image_mesh(
    element: &voxy_gameplay::UiElementSnapshot,
    clip: [f32; 4],
    viewport: Vec2,
) -> Result<Option<UiDrawMesh>, EditorError> {
    let Some(image) = element.image.as_ref() else {
        return Ok(None);
    };
    if !image.valid() {
        return Err("invalid UI image descriptor".into());
    }
    let patches = image.patches(element.rect, clip);
    if patches.is_empty() {
        return Ok(None);
    }
    let mut batch = SpriteBatch::new(patches.len());
    for patch in patches {
        let mut sprite = Sprite::from_logical_rect(
            Vec2::new(patch.rect[0], patch.rect[1]),
            Vec2::new(patch.rect[2], patch.rect[3]),
            viewport,
            image.tint,
        )?;
        sprite.uv_min = Vec2::from_array(patch.uv_min);
        sprite.uv_max = Vec2::from_array(patch.uv_max);
        batch.push(sprite)?;
    }
    Ok(Some(UiDrawMesh {
        owner: element.owner,
        mesh: batch.mesh()?,
        atlas: None,
        image: Some(image.texture.clone()),
    }))
}

#[expect(
    clippy::too_many_lines,
    reason = "single pass over snapshot elements keeps painter order explicit"
)]
pub(super) fn build(
    snapshot: &SceneUiSnapshot,
    text: &[PreparedUiText],
) -> Result<Vec<UiDrawMesh>, EditorError> {
    if snapshot.elements.len() > 128 || text.len() > 128 {
        return Err("UI mesh element capacity".into());
    }
    let labels = validate_labels(snapshot, text)?;
    let viewport = Vec2::from_array(snapshot.viewport);
    let mut draws = Vec::new();
    let mut glyphs = 0_usize;
    for element in &snapshot.elements {
        let line_type = element
            .text_input
            .as_ref()
            .map_or(voxy_gameplay::UiTextInputLineType::SingleLine, |input| {
                input.line_type
            });
        if !element.descriptor.valid_for_text_input(line_type) {
            return Err("invalid UI draw descriptor".into());
        }
        let Some(clip) = element.clip else {
            continue;
        };
        if let Some(mesh) = element_mesh(element, clip, viewport)? {
            draws.push(UiDrawMesh {
                owner: element.owner,
                mesh,
                atlas: None,
                image: None,
            });
        }
        if let Some(mesh) = image_mesh(element, clip, viewport)? {
            draws.push(mesh);
        }
        if element
            .descriptor
            .text
            .as_ref()
            .is_some_and(|text| !text.content.is_empty())
            && !labels.contains_key(&element.owner)
        {
            return Err("missing prepared UI text owner".into());
        }
        // A synthetic caret or scrollbar shares its owner's ID, not its label.
        if element.descriptor.text.is_some()
            && let Some(label) = labels.get(&element.owner)
        {
            let clip = element.text_clip().ok_or("missing UI label clip")?;
            let dimensions = label.run.atlas().dimensions();
            if dimensions.iter().any(|value| *value == 0 || *value > 16384) {
                return Err("invalid UI atlas dimensions".into());
            }
            // Shadow, then the four outline copies, then the main text. A
            // legacy element yields exactly the single main pass, preserving
            // its draw output bit-for-bit.
            let passes = element.text_effect_passes();
            let pass_count = passes.len();
            for (pass_index, pass) in passes.into_iter().enumerate() {
                let main = pass_index + 1 == pass_count;
                let pass_rect = [
                    element.rect[0] + pass.offset[0],
                    element.rect[1] + pass.offset[1],
                    element.rect[2],
                    element.rect[3],
                ];
                // Sheared glyphs clip to convex polygons that can need up to
                // eight vertices; double the quad budget only for an italic
                // main pass so legacy capacity behaviour is unchanged.
                let sheared = main
                    && element
                        .rich_text
                        .as_deref()
                        .is_some_and(|spans| spans.iter().any(|span| span.italic));
                let mut batch = SpriteBatch::new(if sheared { 8192 * 2 } else { 8192 });
                let mut visible = 0_usize;
                let atlas_size = Vec2::new(dimensions[0] as f32, dimensions[1] as f32);
                for glyph in label.run.glyphs() {
                    let style = if main {
                        element.main_text_glyph_style(glyph.cluster as usize)
                    } else {
                        voxy_gameplay::UiRichTextStyle::default()
                    };
                    // Only the final main pass adopts rich-text span colours;
                    // shadow/outline passes always keep their own pass colour.
                    let color = if main {
                        element
                            .main_text_glyph_color(glyph.cluster as usize)
                            .unwrap_or(pass.color)
                    } else {
                        pass.color
                    };
                    // Faux italic shears only the main pass (bold copies
                    // inherit it); shadow/outline passes never shear.
                    let shear = if main { style.italic_shear() } else { 0.0 };
                    if !push_glyph_quad(
                        &mut batch, glyph, pass_rect, label, clip, viewport, color, atlas_size,
                        shear,
                    )? {
                        continue;
                    }
                    visible += 1;
                    glyphs += 1;
                    if glyphs > MAX_UI_TEXT_DRAW_GLYPHS {
                        return Err("UI mesh glyph capacity".into());
                    }
                    // Faux bold: one extra main-pass glyph copy at the shared
                    // synthetic offset, sheared when the main glyph is italic.
                    // Shadow/outline passes never get it.
                    if main
                        && style.bold
                        && push_bold_glyph_copy(
                            &mut batch, glyph, pass_rect, label, clip, viewport, color, atlas_size,
                            shear,
                        )?
                    {
                        visible += 1;
                        glyphs += 1;
                        if glyphs > MAX_UI_TEXT_DRAW_GLYPHS {
                            return Err("UI mesh glyph capacity".into());
                        }
                    }
                }
                if visible > 0 {
                    draws.push(UiDrawMesh {
                        owner: element.owner,
                        mesh: batch.mesh()?,
                        atlas: Some(Arc::clone(&label.run)),
                        image: None,
                    });
                }
                // Underline/strikethrough quads paint after the main glyphs
                // (and after any bold copy), using the untextured white
                // fallback and the same text clip. Style-free and legacy
                // labels emit no extra draw at all.
                if main {
                    push_rich_text_decorations(&mut draws, element, label, viewport)?;
                }
            }
        }
    }
    Ok(draws)
}

fn validate_labels<'a>(
    snapshot: &SceneUiSnapshot,
    text: &'a [PreparedUiText],
) -> Result<HashMap<NodeId, &'a PreparedUiText>, EditorError> {
    let mut labels = HashMap::new();
    for label in text {
        if labels.insert(label.owner, label).is_some() {
            return Err("duplicate UI text owner".into());
        }
        let element = snapshot
            .elements
            .iter()
            .find(|element| element.owner == label.owner)
            .ok_or("stale UI text owner")?;
        let source = element
            .descriptor
            .text
            .as_ref()
            .ok_or("UI text component removed")?;
        if source.font != label.source.font
            || source.content != label.source.content
            || source.size.to_bits() != label.source.size.to_bits()
        {
            return Err("UI text recipe changed before mesh publication".into());
        }
    }
    Ok(labels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_gameplay::{UiControl, UiElement, UiText};
    use voxy_scene::{SceneGraph, Transform};

    fn fixture_font() -> voxy_text::TextFont {
        let bytes = [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "C:/Windows/Fonts/arial.ttf",
        ]
        .iter()
        .find_map(|path| std::fs::read(path).ok())
        .expect("Unicode font fixture");
        voxy_text::TextFont::parse(
            &bytes,
            voxy_text::FontLimits {
                max_font_bytes: 4 * 1024 * 1024,
                max_glyph_pixels: 16384,
                max_size: 128.0,
            },
        )
        .unwrap()
    }

    fn logical_vertex(vertex: &voxy_render::SceneVertex, viewport: [f32; 2]) -> [f32; 2] {
        [
            (vertex.position[0] + 1.0) * viewport[0] * 0.5,
            (1.0 - vertex.position[1]) * viewport[1] * 0.5,
        ]
    }

    fn text_draws(draws: &[UiDrawMesh]) -> Vec<&UiDrawMesh> {
        draws.iter().filter(|draw| draw.atlas.is_some()).collect()
    }

    fn assert_vertex_offset(
        effect: &UiDrawMesh,
        main: &UiDrawMesh,
        viewport: [f32; 2],
        offset: [f32; 2],
    ) {
        assert_eq!(effect.mesh.vertices().len(), main.mesh.vertices().len());
        for (vertex, main_vertex) in effect.mesh.vertices().iter().zip(main.mesh.vertices()) {
            let actual = logical_vertex(vertex, viewport);
            let origin = logical_vertex(main_vertex, viewport);
            assert!(
                (actual[0] - origin[0] - offset[0]).abs() < 0.01
                    && (actual[1] - origin[1] - offset[1]).abs() < 0.01,
                "{actual:?} != {origin:?} + {offset:?}"
            );
        }
    }

    #[test]
    fn full_tab_bar_and_dropdown_draw_on_the_authored_background() {
        for (control, layers) in [
            (UiControl::tab_bar(3, 64).unwrap(), 65),
            (UiControl::dropdown(1, 3).unwrap(), 4),
        ] {
            let mut scene = SceneGraph::new(1);
            let owner = scene.spawn(None, Transform::default()).unwrap();
            scene
                .insert_component(
                    owner,
                    UiElement {
                        origin: [0.; 2],
                        size: [1.; 2],
                        color: [0.1, 0.2, 0.3, 1.],
                        layer: 0,
                        enabled: true,
                        action: None,
                        text: None,
                    },
                )
                .unwrap();
            scene.insert_component(owner, control).unwrap();
            let snapshot = voxy_gameplay::extract_scene_ui(&scene, [1024., 80.], 1).unwrap();
            let draws = build(&snapshot, &[]).unwrap();
            assert_eq!(draws.len(), 1);
            assert_eq!(draws[0].mesh.vertices().len(), layers * 4);
        }
    }

    #[test]
    fn control_state_adds_checkbox_and_slider_geometry() {
        let ui = |color: [f32; 4]| UiElement {
            origin: [0.0; 2],
            size: [1.0; 2],
            color,
            layer: 0,
            enabled: true,
            action: None,
            text: None,
        };
        let mut checkbox_scene = SceneGraph::new(1);
        let checkbox = checkbox_scene.spawn(None, Transform::default()).unwrap();
        checkbox_scene
            .insert_component(checkbox, ui([0.2, 0.3, 0.4, 1.0]))
            .unwrap();
        checkbox_scene
            .insert_component(checkbox, UiControl::checkbox(true))
            .unwrap();
        let snapshot = voxy_gameplay::extract_scene_ui(&checkbox_scene, [100.0; 2], 1).unwrap();
        let meshes = build(&snapshot, &[]).unwrap();
        assert_eq!(meshes.len(), 1);
        assert_eq!(meshes[0].mesh.vertices().len(), 8);

        let mut slider_scene = SceneGraph::new(1);
        let slider = slider_scene.spawn(None, Transform::default()).unwrap();
        slider_scene
            .insert_component(slider, ui([0.2, 0.3, 0.4, 1.0]))
            .unwrap();
        slider_scene
            .insert_component(slider, UiControl::slider(5.0, 0.0, 10.0, 0.0).unwrap())
            .unwrap();
        let snapshot = voxy_gameplay::extract_scene_ui(&slider_scene, [100.0; 2], 1).unwrap();
        let meshes = build(&snapshot, &[]).unwrap();
        assert_eq!(meshes.len(), 1);
        assert_eq!(meshes[0].mesh.vertices().len(), 12);
    }

    #[test]
    fn aspect_fitted_element_mesh_uses_the_fitted_rect() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [0.25, 0.5],
                    color: [0.2, 0.3, 0.4, 1.0],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                voxy_gameplay::UiAspectRatioFitter {
                    aspect_ratio: 2.0,
                    mode: voxy_gameplay::UiAspectMode::FitInParent,
                },
            )
            .unwrap();
        let viewport = [1000.0, 800.0];
        let snapshot = voxy_gameplay::extract_scene_ui(&scene, viewport, 4).unwrap();
        assert_eq!(snapshot.elements[0].rect, [0.0, 150.0, 1000.0, 500.0]);
        let draws = build(&snapshot, &[]).unwrap();
        assert_eq!(draws.len(), 1);
        let (mut min, mut max) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
        for vertex in draws[0].mesh.vertices() {
            let point = logical_vertex(vertex, viewport);
            for axis in 0..2 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }
        for (actual, expected) in [
            (min[0], 0.0),
            (min[1], 150.0),
            (max[0], 1000.0),
            (max[1], 650.0),
        ] {
            assert!((actual - expected).abs() < 0.01, "{actual} != {expected}");
        }
    }

    #[test]
    fn fractional_layout_does_not_round_unclipped_glyph_crop_beyond_one() {
        let bytes = [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "C:/Windows/Fonts/arial.ttf",
        ]
        .iter()
        .find_map(|path| std::fs::read(path).ok())
        .expect("Unicode font fixture");
        let font = voxy_text::TextFont::parse(
            &bytes,
            voxy_text::FontLimits {
                max_font_bytes: 4 * 1024 * 1024,
                max_glyph_pixels: 16384,
                max_size: 128.,
            },
        )
        .unwrap();
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.1; 2],
                    size: [0.8; 2],
                    color: [0.2, 0.3, 0.4, 1.],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: Some(UiText {
                        font: "font".into(),
                        content: "Old office".into(),
                        size: 18.,
                        color: [1.; 4],
                    }),
                },
            )
            .unwrap();
        let snapshot = voxy_gameplay::extract_scene_ui(&scene, [128.; 2], 128).unwrap();
        let labels = voxy_gameplay::prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let meshes = build(&snapshot, &labels).unwrap();
        let glyphs = labels[0]
            .run
            .glyphs()
            .iter()
            .filter(|glyph| glyph.region.size.iter().all(|size| *size > 0))
            .collect::<Vec<_>>();
        assert_eq!(meshes[1].mesh.vertices().len(), glyphs.len() * 4);
        let dimensions = labels[0].run.atlas().dimensions();
        for (quad, glyph) in meshes[1].mesh.vertices().chunks_exact(4).zip(glyphs) {
            let min = [
                glyph.region.origin[0] as f32 / dimensions[0] as f32,
                glyph.region.origin[1] as f32 / dimensions[1] as f32,
            ];
            let max = [
                (glyph.region.origin[0] + glyph.region.size[0]) as f32 / dimensions[0] as f32,
                (glyph.region.origin[1] + glyph.region.size[1]) as f32 / dimensions[1] as f32,
            ];
            assert_eq!(quad[0].uv, [min[0], max[1]]);
            assert_eq!(quad[2].uv, [max[0], min[1]]);
        }
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn glyph_geometry_clips_uvs_and_rejects_stale_owner_publications() {
        let bytes = [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "C:/Windows/Fonts/arial.ttf",
        ]
        .iter()
        .find_map(|path| std::fs::read(path).ok())
        .expect("UI mesh integration requires a local TrueType font");
        let font = voxy_text::TextFont::parse(
            &bytes,
            voxy_text::FontLimits {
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
                    origin: [0.25, 0.2],
                    size: [0.05, 0.6],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: Some(UiText {
                        font: "font".into(),
                        content: "W".into(),
                        size: 40.0,
                        color: [1.0; 4],
                    }),
                },
            )
            .unwrap();
        let snapshot = voxy_gameplay::extract_scene_ui(&scene, [100.0; 2], 1).unwrap();
        let labels = voxy_gameplay::prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        assert!(labels[0].run.glyphs()[0].region.size[0] > 5);
        let draws = build(&snapshot, &labels).unwrap();
        assert_eq!(draws.len(), 1);
        assert_eq!(draws[0].owner, owner);
        assert_eq!(draws[0].mesh.indices().len(), 6);
        let mut with_caret = snapshot.clone();
        let mut caret = with_caret.elements[0].clone();
        caret.descriptor.text = None;
        caret.descriptor.color = [0.8; 4];
        with_caret.elements.push(caret);
        let painted = build(&with_caret, &labels).unwrap();
        assert_eq!(painted.len(), 2);
        assert!(painted[0].atlas.is_some());
        assert!(painted[1].atlas.is_none());
        for vertex in draws[0].mesh.vertices() {
            assert!(vertex.position[0] >= -0.50001 && vertex.position[0] <= -0.39999);
            assert!((0.0..=1.0).contains(&vertex.uv[0]) && (0.0..=1.0).contains(&vertex.uv[1]));
        }
        let min = draws[0]
            .mesh
            .vertices()
            .iter()
            .map(|vertex| vertex.uv[0])
            .fold(f32::INFINITY, f32::min);
        let max = draws[0]
            .mesh
            .vertices()
            .iter()
            .map(|vertex| vertex.uv[0])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(max - min <= 5.0 / 512.0 + 1e-6);
        let descriptor = scene.component_mut::<UiElement>(owner).unwrap().unwrap();
        descriptor.origin[0] = 0.5;
        descriptor.text.as_mut().unwrap().color = [0.0, 1.0, 0.0, 1.0];
        let resized = voxy_gameplay::extract_scene_ui(&scene, [200.0, 100.0], 1).unwrap();
        let relayout = build(&resized, &labels).unwrap();
        assert!(Arc::ptr_eq(
            relayout[0].atlas.as_ref().unwrap(),
            &labels[0].run
        ));
        assert!(
            relayout[0]
                .mesh
                .vertices()
                .iter()
                .all(|vertex| vertex.color[1] > 0.99 && vertex.color[0].abs() < 1e-6)
        );
        scene
            .component_mut::<UiElement>(owner)
            .unwrap()
            .unwrap()
            .text
            .as_mut()
            .unwrap()
            .content = "H".into();
        let changed = voxy_gameplay::extract_scene_ui(&scene, [200.0, 100.0], 1).unwrap();
        assert!(
            build(&changed, &labels)
                .unwrap_err()
                .to_string()
                .contains("recipe changed")
        );
        scene.remove_subtree(owner).unwrap();
        let next = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                next,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        let replacement = voxy_gameplay::extract_scene_ui(&scene, [100.0; 2], 1).unwrap();
        assert!(
            build(&replacement, &labels)
                .unwrap_err()
                .to_string()
                .contains("stale UI text owner")
        );
        assert_eq!(draws[0].owner, owner);
    }
    #[test]
    fn backgrounds_follow_scene_painter_order() {
        let mut scene = SceneGraph::new(2);
        let front = scene.spawn(None, Transform::default()).unwrap();
        let back = scene.spawn(None, Transform::default()).unwrap();
        for (owner, layer) in [(front, 2), (back, 1)] {
            scene
                .insert_component(
                    owner,
                    UiElement {
                        origin: [0.0; 2],
                        size: [1.0; 2],
                        color: [1.0; 4],
                        layer,
                        enabled: false,
                        action: None,
                        text: None,
                    },
                )
                .unwrap();
        }
        let snapshot = voxy_gameplay::extract_scene_ui(&scene, [100.0; 2], 2).unwrap();
        let draws = build(&snapshot, &[]).unwrap();
        assert_eq!(
            draws.iter().map(|draw| draw.owner).collect::<Vec<_>>(),
            vec![back, front]
        );
        assert!(draws.iter().all(|draw| draw.atlas.is_none()));
    }

    #[test]
    fn ui_image_draws_above_background_with_nine_slice_and_clip() {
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
                    text: None,
                },
            )
            .unwrap();
        let mut snapshot = voxy_gameplay::extract_scene_ui(&scene, [100.0; 2], 1).unwrap();
        let image = snapshot.elements[0].image.insert(Default::default());
        image.texture = "ui/frame".into();
        image.borders = [10.0; 4];
        image.tint = [1.0, 0.5, 0.25, 0.75];

        let draws = build(&snapshot, &[]).unwrap();
        assert_eq!(draws.len(), 2);
        assert_eq!(draws[0].owner, owner);
        assert!(draws[0].image.is_none() && draws[0].atlas.is_none());
        assert_eq!(draws[0].mesh.vertices().len(), 4);
        assert_eq!(draws[1].owner, owner);
        assert_eq!(draws[1].image.as_deref(), Some("ui/frame"));
        assert!(draws[1].atlas.is_none());
        assert_eq!(draws[1].mesh.vertices().len(), 9 * 4);
        assert_eq!(draws[1].mesh.indices().len(), 9 * 6);
        for vertex in draws[1].mesh.vertices() {
            assert_eq!(vertex.color, [1.0, 0.5, 0.25, 0.75]);
            assert!(vertex.uv.iter().all(|uv| (0.0..=1.0).contains(uv)));
        }

        let mut clipped = snapshot.clone();
        clipped.elements[0].clip = Some([5.0, 5.0, 80.0, 80.0]);
        let draws = build(&clipped, &[]).unwrap();
        assert_eq!(draws.len(), 2);
        let mut min_uv = f32::INFINITY;
        let mut max_uv = f32::NEG_INFINITY;
        for vertex in draws[1].mesh.vertices() {
            let x = (vertex.position[0] + 1.0) * 50.0;
            let y = (1.0 - vertex.position[1]) * 50.0;
            assert!((5.0 - 0.01..=85.0 + 0.01).contains(&x), "{x}");
            assert!((5.0 - 0.01..=85.0 + 0.01).contains(&y), "{y}");
            for uv in vertex.uv {
                min_uv = min_uv.min(uv);
                max_uv = max_uv.max(uv);
            }
        }
        assert!(min_uv > 0.0 && max_uv < 1.0, "{min_uv}..{max_uv}");

        let mut invalid = snapshot.clone();
        let image = invalid.elements[0].image.as_mut().unwrap();
        image.uv_min = [0.9, 0.0];
        image.uv_max = [0.1, 1.0];
        assert!(
            build(&invalid, &[])
                .unwrap_err()
                .to_string()
                .contains("invalid UI image descriptor")
        );

        let plain = voxy_gameplay::extract_scene_ui(&scene, [100.0; 2], 1).unwrap();
        let draws = build(&plain, &[]).unwrap();
        assert_eq!(draws.len(), 1);
        assert!(draws[0].image.is_none());
    }

    #[test]
    fn ui_image_aspect_fit_geometry_reaches_editor_mesh() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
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
                    text: None,
                },
            )
            .unwrap();
        let mut snapshot = voxy_gameplay::extract_scene_ui(&scene, [100.0; 2], 1).unwrap();
        let image = snapshot.elements[0].image.insert(Default::default());
        image.texture = "ui/video".into();
        image.mode = voxy_gameplay::UiImageMode::Simple;
        image.aspect_fit = Some(voxy_gameplay::UiImageAspectFit::FitInside);
        image.source_size = Some([200.0, 100.0]);

        // FitInside letterboxes the 2:1 source in the 100x100 target: the editor
        // mesh consumes the shared patches and spans y 25..75.
        let draws = build(&snapshot, &[]).unwrap();
        assert_eq!(draws.len(), 1);
        assert_eq!(draws[0].image.as_deref(), Some("ui/video"));
        assert_eq!(draws[0].mesh.vertices().len(), 4);
        for vertex in draws[0].mesh.vertices() {
            let x = (vertex.position[0] + 1.0) * 50.0;
            let y = (1.0 - vertex.position[1]) * 50.0;
            assert!((0.0..=100.0).contains(&x), "{x}");
            assert!((25.0 - 0.01..=75.0 + 0.01).contains(&y), "{y}");
        }

        // FitOutside crops the UVs to the target through the same patch path.
        let mut outside = snapshot.clone();
        outside.elements[0].image.as_mut().unwrap().aspect_fit =
            Some(voxy_gameplay::UiImageAspectFit::FitOutside);
        let draws = build(&outside, &[]).unwrap();
        let mesh = &draws[0].mesh;
        let min_u = mesh
            .vertices()
            .iter()
            .map(|vertex| vertex.uv[0])
            .fold(f32::INFINITY, f32::min);
        let max_u = mesh
            .vertices()
            .iter()
            .map(|vertex| vertex.uv[0])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!((min_u - 0.25).abs() < 1e-4, "{min_u}");
        assert!((max_u - 0.75).abs() < 1e-4, "{max_u}");
    }

    #[test]
    fn ui_image_draws_after_background_and_before_text_label() {
        let bytes = [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "C:/Windows/Fonts/arial.ttf",
        ]
        .iter()
        .find_map(|path| std::fs::read(path).ok())
        .expect("Unicode font fixture");
        let font = voxy_text::TextFont::parse(
            &bytes,
            voxy_text::FontLimits {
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
                    origin: [0.1, 0.1],
                    size: [0.8, 0.8],
                    color: [0.2, 0.3, 0.4, 1.0],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: Some(UiText {
                        font: "font".into(),
                        content: "Hi".into(),
                        size: 24.0,
                        color: [1.0; 4],
                    }),
                },
            )
            .unwrap();
        let mut snapshot = voxy_gameplay::extract_scene_ui(&scene, [128.0; 2], 1).unwrap();
        let image = snapshot.elements[0].image.insert(Default::default());
        image.texture = "ui/frame".into();
        image.borders = [5.0; 4];
        let labels = voxy_gameplay::prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let draws = build(&snapshot, &labels).unwrap();
        assert_eq!(draws.len(), 3);
        assert_eq!(draws[0].owner, owner);
        assert!(draws[0].image.is_none() && draws[0].atlas.is_none());
        assert_eq!(draws[1].owner, owner);
        assert_eq!(draws[1].image.as_deref(), Some("ui/frame"));
        assert!(draws[1].atlas.is_none());
        assert_eq!(draws[2].owner, owner);
        assert!(draws[2].image.is_none());
        assert!(draws[2].atlas.is_some());
    }

    #[test]
    fn text_shadow_and_outline_draw_in_order_with_offsets_colors_and_clip() {
        let font = fixture_font();
        let viewport = [128.0; 2];
        let text_color = [1.0, 1.0, 1.0, 1.0];
        let shadow_color = [0.25, 0.5, 0.75, 0.5];
        let outline_color = [0.0, 0.25, 0.5, 0.75];
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.1, 0.1],
                    size: [0.8, 0.8],
                    color: [0.1, 0.2, 0.3, 1.0],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: Some(UiText {
                        font: "font".into(),
                        content: "Hi".into(),
                        size: 24.0,
                        color: text_color,
                    }),
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                voxy_gameplay::UiTextAlignment {
                    align: voxy_gameplay::UiTextAlign::Center,
                    vertical: voxy_gameplay::UiTextVAlign::Center,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                voxy_gameplay::UiTextShadow {
                    offset: [2.0, 3.0],
                    color: shadow_color,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                voxy_gameplay::UiTextOutline {
                    color: outline_color,
                    distance: 1.5,
                },
            )
            .unwrap();
        let snapshot = voxy_gameplay::extract_scene_ui(&scene, viewport, 1).unwrap();
        let labels = voxy_gameplay::prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let draws = build(&snapshot, &labels).unwrap();
        assert!(draws[0].atlas.is_none());
        let text = text_draws(&draws);
        assert_eq!(text.len(), 6);
        assert_eq!(text[0].mesh.vertices()[0].color, shadow_color);
        for draw in &text[1..5] {
            assert_eq!(draw.mesh.vertices()[0].color, outline_color);
        }
        assert_eq!(text[5].mesh.vertices()[0].color, text_color);
        for draw in &text {
            assert!(Arc::ptr_eq(draw.atlas.as_ref().unwrap(), &labels[0].run));
            assert_eq!(draw.owner, owner);
        }
        let offsets = [[2.0, 3.0], [-1.5, 0.0], [1.5, 0.0], [0.0, -1.5], [0.0, 1.5]];
        for (draw, offset) in text[..5].iter().zip(offsets) {
            assert_vertex_offset(draw, text[5], viewport, offset);
        }

        // The same text clip crops every decoration copy as well as the main
        // glyphs: a large shadow offset is clipped to the label clip.
        let mut clipped = snapshot.clone();
        clipped.elements[0].clip = Some([50.0, 50.0, 40.0, 40.0]);
        clipped.elements[0].text_shadow = Some(voxy_gameplay::UiTextShadow {
            offset: [25.0, 0.0],
            color: shadow_color,
        });
        let labels = voxy_gameplay::prepare_ui_text(&clipped, |_| Some(&font)).unwrap();
        let draws = build(&clipped, &labels).unwrap();
        let text = text_draws(&draws);
        assert!(text.len() >= 2, "main text and at least one decoration");
        for draw in text {
            for vertex in draw.mesh.vertices() {
                let [x, y] = logical_vertex(vertex, viewport);
                assert!(
                    x >= 50.0 - 0.01 && x <= 90.0 + 0.01 && y >= 50.0 - 0.01 && y <= 90.0 + 0.01,
                    "decoration vertex outside text clip: {x}, {y}"
                );
            }
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one fixture covers localization, alignment and every effect pass"
    )]
    fn localized_text_and_alignment_drive_every_effect_copy() {
        use std::collections::BTreeMap;
        let font = fixture_font();
        let viewport = [128.0; 2];
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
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
                        font: "font".into(),
                        content: "untranslated".into(),
                        size: 20.0,
                        color: [1.0; 4],
                    }),
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                voxy_gameplay::UiTextAlignment {
                    align: voxy_gameplay::UiTextAlign::Center,
                    vertical: voxy_gameplay::UiTextVAlign::Center,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                voxy_gameplay::LocalizationTable {
                    default_locale: "en-US".into(),
                    fallback_locale: None,
                    locales: vec!["en-US".into()],
                    entries: vec![voxy_gameplay::LocalizationEntry {
                        key: "menu.play".into(),
                        translations: BTreeMap::from([("en-US".into(), "PLAY".into())]),
                    }],
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                voxy_gameplay::UiLocalizedText {
                    key: "menu.play".into(),
                    arguments: BTreeMap::new(),
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                voxy_gameplay::UiTextShadow {
                    offset: [2.0, 3.0],
                    color: [0.0, 0.0, 0.0, 0.5],
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                voxy_gameplay::UiTextOutline {
                    color: [0.0, 0.0, 0.0, 1.0],
                    distance: 1.0,
                },
            )
            .unwrap();
        let snapshot = voxy_gameplay::extract_scene_ui(&scene, viewport, 1).unwrap();
        assert_eq!(
            snapshot.elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "PLAY"
        );
        let labels = voxy_gameplay::prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        assert_eq!(labels[0].source.content, "PLAY");
        let rect = snapshot.elements[0].rect;
        assert!(
            labels[0].origin[0] > rect[0] + 1.0,
            "center alignment must move the label origin"
        );
        let draws = build(&snapshot, &labels).unwrap();
        let text = text_draws(&draws);
        assert_eq!(text.len(), 6);
        let offsets = [[2.0, 3.0], [-1.0, 0.0], [1.0, 0.0], [0.0, -1.0], [0.0, 1.0]];
        for (draw, offset) in text[..5].iter().zip(offsets) {
            assert_vertex_offset(draw, text[5], viewport, offset);
        }

        // End alignment moves the same prepared run to the trailing edge; the
        // decoration passes are computed from that aligned origin.
        scene
            .component_mut::<voxy_gameplay::UiTextAlignment>(owner)
            .unwrap()
            .unwrap()
            .align = voxy_gameplay::UiTextAlign::End;
        let end_snapshot = voxy_gameplay::extract_scene_ui(&scene, viewport, 1).unwrap();
        let end_labels = voxy_gameplay::prepare_ui_text(&end_snapshot, |_| Some(&font)).unwrap();
        assert!(end_labels[0].origin[0] > labels[0].origin[0]);
        let end_draws = build(&end_snapshot, &end_labels).unwrap();
        assert!(
            text_draws(&end_draws).len() >= 2,
            "aligned localized effects still draw"
        );
    }
}

#[cfg(test)]
mod gpu_tests;

#[cfg(test)]
mod focus_tests {
    use super::*;
    use voxy_scene::{SceneGraph, Transform};
    #[test]
    fn ring_is_clipped_inward_and_handles_tiny_controls() {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        for clip in [[10.0, 20.0, 50.0, 40.0], [10.0, 20.0, 1.0, 1.0]] {
            let ring = FocusRing {
                owner,
                viewport: [100.0; 2],
                clip,
            };
            let draw = ring.mesh().unwrap();
            assert!(draw.atlas.is_none());
            assert_eq!(draw.owner, owner);
            for vertex in draw.mesh.vertices() {
                let x = (vertex.position[0] + 1.0) * 50.0;
                let y = (1.0 - vertex.position[1]) * 50.0;
                assert!(x >= clip[0] - 0.001 && x <= clip[0] + clip[2] + 0.001);
                assert!(y >= clip[1] - 0.001 && y <= clip[1] + clip[3] + 0.001);
            }
        }
    }
}

#[cfg(test)]
mod rich_text_tests {
    use super::*;
    use voxy_gameplay::{
        UiElement, UiRichText, UiText, UiTextBestFit, UiTextOutline, UiTextShadow,
    };
    use voxy_scene::{SceneGraph, Transform};

    fn fixture_font() -> voxy_text::TextFont {
        let bytes = [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "C:/Windows/Fonts/arial.ttf",
        ]
        .iter()
        .find_map(|path| std::fs::read(path).ok())
        .expect("Unicode font fixture");
        voxy_text::TextFont::parse(
            &bytes,
            voxy_text::FontLimits {
                max_font_bytes: 4 * 1024 * 1024,
                max_glyph_pixels: 16384,
                max_size: 128.0,
            },
        )
        .unwrap()
    }

    fn element(content: &str) -> UiElement {
        UiElement {
            origin: [0.0; 2],
            size: [1.0; 2],
            color: [0.0; 4],
            layer: 0,
            enabled: true,
            action: None,
            text: Some(UiText {
                font: "font".into(),
                content: content.into(),
                size: 20.0,
                color: [0.8, 0.7, 0.6, 0.5],
            }),
        }
    }

    fn scene(content: &str, rich: bool) -> SceneGraph {
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, element(content)).unwrap();
        if rich {
            scene.insert_component(owner, UiRichText {}).unwrap();
        }
        scene
            .insert_component(
                owner,
                UiTextShadow {
                    offset: [2.0, 3.0],
                    color: [0.1, 0.2, 0.3, 0.4],
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                UiTextOutline {
                    color: [0.5, 0.6, 0.7, 0.8],
                    distance: 1.0,
                },
            )
            .unwrap();
        scene
    }

    fn scene_at(content: &str, rich: bool, origin: [f32; 2], size: [f32; 2]) -> SceneGraph {
        let mut scene = scene(content, rich);
        let owner = if rich {
            scene.components::<UiRichText>().next().unwrap().0
        } else {
            scene.components::<UiElement>().next().unwrap().0
        };
        let element = scene.component_mut::<UiElement>(owner).unwrap().unwrap();
        element.origin = origin;
        element.size = size;
        scene
    }

    fn quad_colors(draw: &UiDrawMesh) -> Vec<[f32; 4]> {
        draw.mesh
            .vertices()
            .chunks_exact(4)
            .map(|quad| quad[0].color)
            .collect()
    }

    fn geometry_bits(draw: &UiDrawMesh) -> Vec<u32> {
        draw.mesh
            .vertices()
            .iter()
            .flat_map(|vertex| {
                vertex
                    .position
                    .into_iter()
                    .chain(vertex.uv)
                    .chain(vertex.color)
                    .map(f32::to_bits)
            })
            .chain(draw.mesh.indices().iter().copied())
            .collect()
    }

    fn text_draws(draws: &[UiDrawMesh]) -> Vec<&UiDrawMesh> {
        draws.iter().filter(|draw| draw.atlas.is_some()).collect()
    }

    #[test]
    fn editor_rich_text_tints_main_glyphs_by_cluster_byte_offset_only() {
        let font = fixture_font();
        let snapshot = voxy_gameplay::extract_scene_ui(
            &scene("A <color=#ff0000>B</color>", true),
            [200.0; 2],
            4,
        )
        .unwrap();
        let labels = voxy_gameplay::prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        assert_eq!(labels[0].source.content, "A B");
        assert_eq!(
            labels[0]
                .run
                .glyphs()
                .iter()
                .map(|glyph| glyph.cluster as usize)
                .collect::<Vec<_>>(),
            [0, 2],
            "cluster is a source byte offset; the omitted space is byte 1"
        );
        let draws = build(&snapshot, &labels).unwrap();
        let text = text_draws(&draws);
        assert_eq!(text.len(), 6, "shadow + 4 outline passes + main");
        // Shadow and outline keep their own uniform decoration colours.
        for decoration in &text[..5] {
            let colors = quad_colors(decoration);
            assert!(!colors.is_empty());
            assert!(
                colors.iter().all(|color| {
                    *color == [0.1, 0.2, 0.3, 0.4] || *color == [0.5, 0.6, 0.7, 0.8]
                })
            );
        }
        let main = quad_colors(text[5]);
        assert_eq!(main.len(), 2);
        assert_eq!(main[0], [0.8, 0.7, 0.6, 0.5]);
        assert_eq!(main[1], [1.0, 0.0, 0.0, 0.5]);
        // The authored scene is untouched; the snapshot only holds the plain text.
        assert_eq!(
            snapshot.elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "A B"
        );
    }

    #[test]
    fn editor_markup_without_color_tags_is_bit_identical_to_the_legacy_draw() {
        let font = fixture_font();
        let legacy = voxy_gameplay::extract_scene_ui(&scene("A B", false), [200.0; 2], 4).unwrap();
        let tagged = voxy_gameplay::extract_scene_ui(&scene("A B", true), [200.0; 2], 4).unwrap();
        assert!(legacy.elements[0].rich_text.is_none());
        assert_eq!(tagged.elements[0].rich_text.as_deref(), Some(&[][..]));
        let legacy_labels = voxy_gameplay::prepare_ui_text(&legacy, |_| Some(&font)).unwrap();
        let tagged_labels = voxy_gameplay::prepare_ui_text(&tagged, |_| Some(&font)).unwrap();
        let legacy_draws = build(&legacy, &legacy_labels).unwrap();
        let tagged_draws = build(&tagged, &tagged_labels).unwrap();
        assert_eq!(legacy_draws.len(), tagged_draws.len());
        for (left, right) in legacy_draws.iter().zip(&tagged_draws) {
            assert_eq!(left.atlas.is_some(), right.atlas.is_some());
            assert_eq!(geometry_bits(left), geometry_bits(right));
        }
        let main = quad_colors(text_draws(&legacy_draws).last().unwrap());
        assert!(main.iter().all(|color| *color == [0.8, 0.7, 0.6, 0.5]));
    }

    #[test]
    fn editor_rich_text_colors_wrapped_second_line_glyphs() {
        let font = fixture_font();
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut value = element("a <color=#ff0000>b</color> c");
        value.size = [0.08, 1.0];
        scene.insert_component(owner, value).unwrap();
        scene.insert_component(owner, UiRichText {}).unwrap();
        let snapshot = voxy_gameplay::extract_scene_ui(&scene, [200.0, 100.0], 4).unwrap();
        assert_eq!(
            snapshot.elements[0]
                .descriptor
                .text
                .as_ref()
                .unwrap()
                .content,
            "a b c"
        );
        let labels = voxy_gameplay::prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let clusters = labels[0]
            .run
            .glyphs()
            .iter()
            .map(|glyph| glyph.cluster as usize)
            .collect::<Vec<_>>();
        // Wrapped lines keep global source byte offsets: 0, 2 and 4 (not 0, 0, 0).
        assert_eq!(clusters, [0, 2, 4]);
        let first_y = labels[0].run.glyphs()[0].origin[1];
        assert!(
            labels[0]
                .run
                .glyphs()
                .iter()
                .any(|glyph| (glyph.origin[1] - first_y).abs() > 1.0),
            "the narrow clip must wrap the label"
        );
        let draws = build(&snapshot, &labels).unwrap();
        let text = text_draws(&draws);
        assert_eq!(text.len(), 1);
        let colors = quad_colors(text[0]);
        assert_eq!(colors.len(), 3);
        assert_eq!(colors[0], [0.8, 0.7, 0.6, 0.5]);
        assert_eq!(colors[1], [1.0, 0.0, 0.0, 0.5]);
        assert_eq!(colors[2], [0.8, 0.7, 0.6, 0.5]);
    }

    fn logical_vertex(vertex: &voxy_render::SceneVertex, viewport: [f32; 2]) -> [f32; 2] {
        [
            (vertex.position[0] + 1.0) * viewport[0] * 0.5,
            (1.0 - vertex.position[1]) * viewport[1] * 0.5,
        ]
    }

    fn quad_bounds(quad: &[voxy_render::SceneVertex], viewport: [f32; 2]) -> [f32; 4] {
        let mut min = [f32::INFINITY; 2];
        let mut max = [f32::NEG_INFINITY; 2];
        for vertex in quad {
            let point = logical_vertex(vertex, viewport);
            min = [min[0].min(point[0]), min[1].min(point[1])];
            max = [max[0].max(point[0]), max[1].max(point[1])];
        }
        [min[0], min[1], max[0] - min[0], max[1] - min[1]]
    }

    fn assert_rect_near(actual: [f32; 4], expected: [f32; 4]) {
        for (left, right) in actual.into_iter().zip(expected) {
            assert!(
                (left - right).abs() < 1e-4,
                "rect {actual:?} is not near {expected:?}"
            );
        }
    }

    #[test]
    fn editor_rich_text_styles_emit_decoration_quads_after_the_main_pass() {
        let font = fixture_font();
        let snapshot = voxy_gameplay::extract_scene_ui(
            &scene("<color=#ff0000><u>AB</u></color> <s>CD</s>", true),
            [200.0; 2],
            4,
        )
        .unwrap();
        let labels = voxy_gameplay::prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let draws = build(&snapshot, &labels).unwrap();
        assert_eq!(draws.len(), 7, "six text passes plus one decoration mesh");
        let text = text_draws(&draws);
        assert_eq!(text.len(), 6);
        // Underline and strikethrough ignore shadow/outline passes: those keep
        // their own uniform colours and their original glyph count.
        for decoration in &text[..5] {
            let colors = quad_colors(decoration);
            assert_eq!(colors.len(), 4);
            assert!(
                colors
                    .iter()
                    .all(|color| *color == [0.1, 0.2, 0.3, 0.4] || *color == [0.5, 0.6, 0.7, 0.8])
            );
        }
        let decoration_draw = draws.last().unwrap();
        assert!(decoration_draw.atlas.is_none() && decoration_draw.image.is_none());
        assert_eq!(decoration_draw.owner, snapshot.elements[0].owner);
        let expected = snapshot.elements[0].rich_text_decorations(&labels[0]);
        assert_eq!(expected.len(), 2);
        assert_eq!(
            quad_colors(decoration_draw),
            [[1.0, 0.0, 0.0, 0.5], [0.8, 0.7, 0.6, 0.5]]
        );
        for (quad, decoration) in decoration_draw
            .mesh
            .vertices()
            .chunks_exact(4)
            .zip(&expected)
        {
            assert_rect_near(quad_bounds(quad, [200.0; 2]), decoration.rect);
        }
        // The decoration mesh is the last draw: it paints after the main
        // glyphs, and legacy/no-tag rich text never adds it (covered by the
        // bit-parity test above).
    }

    #[test]
    fn editor_rich_text_bold_adds_a_main_pass_copy_at_the_synthetic_offset() {
        let font = fixture_font();
        let legacy_snapshot =
            voxy_gameplay::extract_scene_ui(&scene("AB", false), [200.0; 2], 4).unwrap();
        let bold_snapshot =
            voxy_gameplay::extract_scene_ui(&scene("<b>AB</b>", true), [200.0; 2], 4).unwrap();
        let legacy_labels =
            voxy_gameplay::prepare_ui_text(&legacy_snapshot, |_| Some(&font)).unwrap();
        let bold_labels = voxy_gameplay::prepare_ui_text(&bold_snapshot, |_| Some(&font)).unwrap();
        let legacy_draws = build(&legacy_snapshot, &legacy_labels).unwrap();
        let bold_draws = build(&bold_snapshot, &bold_labels).unwrap();
        assert_eq!(legacy_draws.len(), 6);
        assert_eq!(bold_draws.len(), 6, "bold adds quads, not a draw layer");
        let legacy_text = text_draws(&legacy_draws);
        let bold_text = text_draws(&bold_draws);
        // Shadow and the four outline passes stay exactly like the legacy run.
        for (legacy, bold) in legacy_text[..5].iter().zip(&bold_text[..5]) {
            assert_eq!(geometry_bits(legacy), geometry_bits(bold));
        }
        assert_eq!(legacy_text[5].mesh.vertices().len(), 2 * 4);
        assert_eq!(bold_text[5].mesh.vertices().len(), 4 * 4);
        let legacy_quads = legacy_text[5]
            .mesh
            .vertices()
            .chunks_exact(4)
            .collect::<Vec<_>>();
        let bold_quads = bold_text[5]
            .mesh
            .vertices()
            .chunks_exact(4)
            .collect::<Vec<_>>();
        let offset = voxy_gameplay::UI_RICH_TEXT_BOLD_OFFSET;
        let clip = bold_snapshot.elements[0].text_clip().unwrap();
        let label = &bold_labels[0];
        assert_eq!(label.run.glyphs().len(), 2);
        for (index, glyph) in label.run.glyphs().iter().enumerate() {
            let left = label.origin[0] + glyph.origin[0];
            let top = label.origin[1] + glyph.origin[1];
            let right = left + glyph.region.size[0] as f32;
            let bottom = top + glyph.region.size[1] as f32;
            // The glyph's ink can start left of the text clip (negative left
            // bearing); clipping then narrows the visible quad. The bold copy
            // is clipped at the same clip after its +0.5 px shift.
            let clipped = |left: f32, right: f32| {
                let x0 = left.max(clip[0]);
                let y0 = top.max(clip[1]);
                let x1 = right.min(clip[0] + clip[2]);
                let y1 = bottom.min(clip[1] + clip[3]);
                [x0, y0, x1 - x0, y1 - y0]
            };
            let base = bold_quads[index * 2];
            let copy = bold_quads[index * 2 + 1];
            let legacy_bounds = quad_bounds(legacy_quads[index], [200.0; 2]);
            let base_bounds = quad_bounds(base, [200.0; 2]);
            let copy_bounds = quad_bounds(copy, [200.0; 2]);
            assert_rect_near(base_bounds, legacy_bounds);
            assert_rect_near(base_bounds, clipped(left, right));
            assert_rect_near(copy_bounds, clipped(left + offset[0], right + offset[0]));
            assert!(
                copy_bounds[0] + copy_bounds[2] > base_bounds[0] + base_bounds[2],
                "the synthetic copy shifts right by 0.5 logical px"
            );
            // The copy samples the same glyph atlas: its UV span equals its
            // visible geometry (as does the base quad's), and every vertex
            // keeps the glyph colour.
            let uv_span = |quad: &[voxy_render::SceneVertex]| {
                let mut min = [f32::INFINITY; 2];
                let mut max = [f32::NEG_INFINITY; 2];
                for vertex in quad {
                    min = [min[0].min(vertex.uv[0]), min[1].min(vertex.uv[1])];
                    max = [max[0].max(vertex.uv[0]), max[1].max(vertex.uv[1])];
                }
                [max[0] - min[0], max[1] - min[1]]
            };
            let [atlas_width, atlas_height] = label.run.atlas().dimensions();
            let base_span = uv_span(base);
            let copy_span = uv_span(copy);
            assert!((base_span[0] * atlas_width as f32 - base_bounds[2]).abs() < 1e-2);
            assert!((copy_span[0] * atlas_width as f32 - copy_bounds[2]).abs() < 1e-2);
            assert!((base_span[1] * atlas_height as f32 - base_bounds[3]).abs() < 1e-2);
            assert!((copy_span[1] * atlas_height as f32 - copy_bounds[3]).abs() < 1e-2);
            for (copy_vertex, base_vertex) in copy.iter().zip(base) {
                assert_eq!(copy_vertex.color, base_vertex.color);
            }
        }
    }

    #[test]
    fn editor_rich_text_italic_shears_main_pass_quads_about_their_bottom_edge() {
        let font = fixture_font();
        let viewport = [200.0; 2];
        let origin = [0.4, 0.15];
        let size = [0.5, 0.3];
        let mut legacy =
            voxy_gameplay::extract_scene_ui(&scene_at("AB", false, origin, size), viewport, 4)
                .unwrap();
        legacy.elements[0].clip = Some([0.0, 0.0, 200.0, 200.0]);
        let mut italic = voxy_gameplay::extract_scene_ui(
            &scene_at("<i>AB</i>", true, origin, size),
            viewport,
            4,
        )
        .unwrap();
        italic.elements[0].clip = Some([0.0, 0.0, 200.0, 200.0]);
        let legacy_labels = voxy_gameplay::prepare_ui_text(&legacy, |_| Some(&font)).unwrap();
        let italic_labels = voxy_gameplay::prepare_ui_text(&italic, |_| Some(&font)).unwrap();
        let legacy_draws = build(&legacy, &legacy_labels).unwrap();
        let italic_draws = build(&italic, &italic_labels).unwrap();
        assert_eq!(legacy_draws.len(), 6);
        assert_eq!(
            italic_draws.len(),
            6,
            "italic adds vertices, not draw layers"
        );
        let legacy_text = text_draws(&legacy_draws);
        let italic_text = text_draws(&italic_draws);
        // Shadow and the four outline passes stay exactly like the legacy run.
        for (legacy_pass, italic_pass) in legacy_text[..5].iter().zip(&italic_text[..5]) {
            assert_eq!(geometry_bits(legacy_pass), geometry_bits(italic_pass));
        }
        let legacy_main = legacy_text[5];
        let italic_main = italic_text[5];
        assert_eq!(legacy_main.mesh.vertices().len(), 2 * 4);
        assert_eq!(italic_main.mesh.vertices().len(), 2 * 4);
        let legacy_quads = legacy_main
            .mesh
            .vertices()
            .chunks_exact(4)
            .collect::<Vec<_>>();
        let italic_quads = italic_main
            .mesh
            .vertices()
            .chunks_exact(4)
            .collect::<Vec<_>>();
        let slant = voxy_gameplay::UI_RICH_TEXT_ITALIC_SLANT;
        assert_eq!(slant, 0.2);
        for (index, glyph) in italic_labels[0].run.glyphs().iter().enumerate() {
            let shift = slant * glyph.region.size[1] as f32;
            assert!(shift > 0.0);
            let legacy_points: Vec<[f32; 2]> = legacy_quads[index]
                .iter()
                .map(|vertex| logical_vertex(vertex, viewport))
                .collect();
            let italic_points: Vec<[f32; 2]> = italic_quads[index]
                .iter()
                .map(|vertex| logical_vertex(vertex, viewport))
                .collect();
            // SpriteBatch order: bottom-left, bottom-right, top-right, top-left.
            for corner in 0..2 {
                assert!((italic_points[corner][0] - legacy_points[corner][0]).abs() < 1e-4);
                assert!((italic_points[corner][1] - legacy_points[corner][1]).abs() < 1e-4);
            }
            for corner in 2..4 {
                assert!(
                    (italic_points[corner][0] - legacy_points[corner][0] - shift).abs() < 1e-4,
                    "top corner {corner} must shift right by {shift}"
                );
                assert!((italic_points[corner][1] - legacy_points[corner][1]).abs() < 1e-4);
            }
            // Shearing only moves vertices: atlas UVs and colours are unchanged.
            for (italic_vertex, legacy_vertex) in
                italic_quads[index].iter().zip(legacy_quads[index])
            {
                assert_eq!(italic_vertex.uv, legacy_vertex.uv);
                assert_eq!(italic_vertex.color, legacy_vertex.color);
            }
        }
    }

    #[test]
    fn editor_rich_text_italic_clips_sheared_polygons_to_the_text_clip() {
        let font = fixture_font();
        let viewport = [200.0; 2];
        let origin = [0.4, 0.15];
        let size = [0.5, 0.3];
        let mut snapshot = voxy_gameplay::extract_scene_ui(
            &scene_at("<i>AB</i>", true, origin, size),
            viewport,
            4,
        )
        .unwrap();
        let labels = voxy_gameplay::prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let label = &labels[0];
        let first = &label.run.glyphs()[0];
        let glyph_left = label.origin[0] + first.origin[0];
        let glyph_top = label.origin[1] + first.origin[1];
        let glyph_height = first.region.size[1] as f32;
        // Cut the top quarter and a sliver of the sheared left edge so the
        // first glyph quad becomes a five-vertex convex polygon.
        let clip_top = glyph_top + glyph_height * 0.25;
        let clip_left = glyph_left + voxy_gameplay::UI_RICH_TEXT_ITALIC_SLANT * glyph_height * 0.35;
        snapshot.elements[0].clip = Some([clip_left, clip_top, 200.0 - clip_left, 120.0]);
        let labels = voxy_gameplay::prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let draws = build(&snapshot, &labels).unwrap();
        let text = text_draws(&draws);
        assert_eq!(text.len(), 6);
        let main = text[5];
        let vertices = main.mesh.vertices();
        assert!(
            vertices.len() > 2 * 4,
            "clipped sheared glyphs keep extra convex-polygon vertices: {}",
            vertices.len()
        );
        assert_ne!(vertices.len() % 4, 0);
        for vertex in vertices {
            let point = logical_vertex(vertex, viewport);
            assert!(
                point[0] >= clip_left - 1e-3,
                "x={} below clip left {clip_left}",
                point[0]
            );
            assert!(
                point[1] >= clip_top - 1e-3,
                "y={} above clip top {clip_top}",
                point[1]
            );
            assert!(point[0] <= 200.0 + 1e-3 && point[1] <= 140.0 + 1e-3);
            assert!(vertex.uv[0].is_finite() && vertex.uv[1].is_finite());
        }
    }

    #[test]
    fn editor_rich_text_bold_italic_composes_with_a_sheared_bold_copy() {
        let font = fixture_font();
        let viewport = [200.0; 2];
        let origin = [0.4, 0.15];
        let size = [0.5, 0.3];
        let mut legacy =
            voxy_gameplay::extract_scene_ui(&scene_at("AB", false, origin, size), viewport, 4)
                .unwrap();
        legacy.elements[0].clip = Some([0.0, 0.0, 200.0, 200.0]);
        let mut bold_italic = voxy_gameplay::extract_scene_ui(
            &scene_at("<b><i>AB</i></b>", true, origin, size),
            viewport,
            4,
        )
        .unwrap();
        bold_italic.elements[0].clip = Some([0.0, 0.0, 200.0, 200.0]);
        let legacy_labels = voxy_gameplay::prepare_ui_text(&legacy, |_| Some(&font)).unwrap();
        let bold_labels = voxy_gameplay::prepare_ui_text(&bold_italic, |_| Some(&font)).unwrap();
        let legacy_draws = build(&legacy, &legacy_labels).unwrap();
        let bold_draws = build(&bold_italic, &bold_labels).unwrap();
        assert_eq!(bold_draws.len(), 6);
        let legacy_text = text_draws(&legacy_draws);
        let bold_text = text_draws(&bold_draws);
        for (legacy_pass, bold_pass) in legacy_text[..5].iter().zip(&bold_text[..5]) {
            assert_eq!(geometry_bits(legacy_pass), geometry_bits(bold_pass));
        }
        let legacy_quads = legacy_text[5]
            .mesh
            .vertices()
            .chunks_exact(4)
            .collect::<Vec<_>>();
        let main = bold_text[5];
        assert_eq!(main.mesh.vertices().len(), 2 * 2 * 4);
        let quads = main.mesh.vertices().chunks_exact(4).collect::<Vec<_>>();
        let slant = voxy_gameplay::UI_RICH_TEXT_ITALIC_SLANT;
        let bold = voxy_gameplay::UI_RICH_TEXT_BOLD_OFFSET;
        for (index, glyph) in bold_labels[0].run.glyphs().iter().enumerate() {
            let shift = slant * glyph.region.size[1] as f32;
            let base: Vec<[f32; 2]> = legacy_quads[index]
                .iter()
                .map(|vertex| logical_vertex(vertex, viewport))
                .collect();
            let expected_base = [
                [base[0][0], base[0][1]],
                [base[1][0], base[1][1]],
                [base[2][0] + shift, base[2][1]],
                [base[3][0] + shift, base[3][1]],
            ];
            let expected_copy = [
                [base[0][0] + bold[0], base[0][1] + bold[1]],
                [base[1][0] + bold[0], base[1][1] + bold[1]],
                [base[2][0] + bold[0] + shift, base[2][1] + bold[1]],
                [base[3][0] + bold[0] + shift, base[3][1] + bold[1]],
            ];
            for (quad, expected) in [
                (&quads[index * 2], expected_base),
                (&quads[index * 2 + 1], expected_copy),
            ] {
                for (vertex, expected) in quad.iter().zip(expected) {
                    let point = logical_vertex(vertex, viewport);
                    assert!((point[0] - expected[0]).abs() < 1e-4);
                    assert!((point[1] - expected[1]).abs() < 1e-4);
                }
            }
            // The bold copy samples the same glyph atlas and colour as its
            // sheared base copy; only geometry differs.
            for (copy_vertex, base_vertex) in
                quads[index * 2 + 1].iter().zip(quads[index * 2].iter())
            {
                assert_eq!(copy_vertex.uv, base_vertex.uv);
                assert_eq!(copy_vertex.color, base_vertex.color);
            }
        }
    }

    #[test]
    fn editor_rich_text_decoration_quads_are_clipped_to_the_text_clip() {
        let font = fixture_font();
        let mut snapshot =
            voxy_gameplay::extract_scene_ui(&scene("<u>AB</u>", true), [200.0; 2], 4).unwrap();
        snapshot.elements[0].clip = Some([0.0, 0.0, 200.0, 23.0]);
        let labels = voxy_gameplay::prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let draws = build(&snapshot, &labels).unwrap();
        let decorations = snapshot.elements[0].rich_text_decorations(&labels[0]);
        assert_eq!(decorations.len(), 1);
        assert!((decorations[0].rect[1] - 22.0).abs() < 1e-4);
        assert!((decorations[0].rect[3] - 1.0).abs() < 1e-4);
        let draw = draws.last().unwrap();
        assert!(draw.atlas.is_none());
        let bounds = quad_bounds(
            draw.mesh.vertices().chunks_exact(4).next().unwrap(),
            [200.0; 2],
        );
        assert_rect_near(bounds, decorations[0].rect);
        assert!((bounds[1] + bounds[3] - 23.0).abs() < 1e-4);
    }

    #[test]
    fn editor_best_fit_draws_the_chosen_run_and_decorations() {
        let font = fixture_font();
        let best_fit = UiTextBestFit {
            min_size: 8.0,
            max_size: 32.0,
        };
        let mut narrow = scene_at("<u>a b c d</u>", true, [0.0; 2], [0.08, 1.0]);
        let owner = narrow.components::<UiElement>().next().unwrap().0;
        narrow.insert_component(owner, best_fit).unwrap();
        let snapshot = voxy_gameplay::extract_scene_ui(&narrow, [200.0; 2], 4).unwrap();
        let labels = voxy_gameplay::prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let chosen = labels[0].font_size;
        assert!(chosen < 32.0, "the narrow label must shrink: {chosen}");
        assert_eq!(labels[0].source.size, 20.0);
        let draws = build(&snapshot, &labels).unwrap();
        assert!(
            text_draws(&draws).len() >= 6,
            "shadow + outline + main passes"
        );

        // The host output is exactly the output of a legacy label authored at
        // the chosen size, including shadow/outline passes and decorations.
        let mut reference = scene_at("<u>a b c d</u>", true, [0.0; 2], [0.08, 1.0]);
        let reference_owner = reference.components::<UiElement>().next().unwrap().0;
        reference
            .component_mut::<UiElement>(reference_owner)
            .unwrap()
            .unwrap()
            .text
            .as_mut()
            .unwrap()
            .size = chosen;
        let reference_snapshot =
            voxy_gameplay::extract_scene_ui(&reference, [200.0; 2], 4).unwrap();
        let reference_labels =
            voxy_gameplay::prepare_ui_text(&reference_snapshot, |_| Some(&font)).unwrap();
        assert_eq!(reference_labels[0].font_size, chosen);
        assert_eq!(
            reference_labels[0].run.checkpoint(),
            labels[0].run.checkpoint()
        );
        let reference_draws = build(&reference_snapshot, &reference_labels).unwrap();
        assert_eq!(draws.len(), reference_draws.len());
        for (drawn, expected) in draws.iter().zip(&reference_draws) {
            assert_eq!(geometry_bits(drawn), geometry_bits(expected));
            match (&drawn.atlas, &expected.atlas) {
                (Some(a), Some(b)) => assert_eq!(a.checkpoint(), b.checkpoint()),
                (None, None) => {}
                _ => panic!("atlas mismatch between best-fit and reference draws"),
            }
        }

        // Decorations use the chosen size, not the authored 20 px descriptor.
        let decorations = snapshot.elements[0].rich_text_decorations(&labels[0]);
        let underline = decorations
            .iter()
            .find(|decoration| {
                decoration.kind == voxy_gameplay::UiRichTextDecorationKind::Underline
            })
            .expect("best-fit underline decoration");
        let expected_y =
            labels[0].origin[1] + chosen + voxy_gameplay::ui_rich_text_underline_offset(chosen);
        assert!((underline.rect[1] - expected_y).abs() < 1e-3);
        let authored_y =
            labels[0].origin[1] + 20.0 + voxy_gameplay::ui_rich_text_underline_offset(20.0);
        assert!(
            (underline.rect[1] - authored_y).abs() > 1e-3,
            "decoration baseline must not use the authored descriptor size"
        );

        // The legacy 20 px draw differs: the chosen run really drove geometry.
        let legacy_snapshot = voxy_gameplay::extract_scene_ui(
            &scene_at("<u>a b c d</u>", true, [0.0; 2], [0.08, 1.0]),
            [200.0; 2],
            4,
        )
        .unwrap();
        let legacy_labels =
            voxy_gameplay::prepare_ui_text(&legacy_snapshot, |_| Some(&font)).unwrap();
        assert_eq!(legacy_labels[0].font_size, 20.0);
        let legacy_draws = build(&legacy_snapshot, &legacy_labels).unwrap();
        let identical = legacy_draws.len() == draws.len()
            && draws
                .iter()
                .zip(&legacy_draws)
                .all(|(a, b)| geometry_bits(a) == geometry_bits(b));
        assert!(
            !identical,
            "best-fit draws must differ from authored-size draws"
        );
    }

    #[test]
    fn editor_mixed_size_draws_per_glyph_quads_effects_bold_and_decorations() {
        let font = fixture_font();
        let viewport = [200.0; 2];
        let snapshot = voxy_gameplay::extract_scene_ui(
            &scene("<u>a</u><u><size=40><b>B</b></size></u>", true),
            viewport,
            4,
        )
        .unwrap();
        let labels = voxy_gameplay::prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let label = &labels[0];
        assert_eq!(label.source.content, "aB");
        assert_eq!(label.run.lines().len(), 1);
        let draws = build(&snapshot, &labels).unwrap();
        let text = text_draws(&draws);
        assert_eq!(text.len(), 6, "shadow + 4 outline passes + main");
        // Every non-main effect pass carries both glyphs at their own mixed sizes.
        for draw in &text[..5] {
            assert_eq!(draw.mesh.vertices().len(), 2 * 4, "one quad per glyph");
            let quads = draw.mesh.vertices().chunks_exact(4).collect::<Vec<_>>();
            let small = quad_bounds(quads[0], viewport);
            let big = quad_bounds(quads[1], viewport);
            assert!(
                big[2] > small[2] && big[3] > small[3],
                "the 40 px glyph quad is larger in every pass: {small:?} vs {big:?}"
            );
        }
        let main = text[5];
        let main_quads = main.mesh.vertices().chunks_exact(4).collect::<Vec<_>>();
        assert_eq!(main_quads.len(), 3, "a, B and the faux-bold B copy");
        let small_main = quad_bounds(main_quads[0], viewport);
        let big_main = quad_bounds(main_quads[1], viewport);
        let bold_main = quad_bounds(main_quads[2], viewport);
        assert!(big_main[2] > small_main[2] && big_main[3] > small_main[3]);
        // The faux-bold copy keeps the 40 px geometry and the shared logical offset.
        let offset = voxy_gameplay::UI_RICH_TEXT_BOLD_OFFSET;
        assert!((bold_main[0] - big_main[0] - offset[0]).abs() < 1e-3);
        assert!((bold_main[1] - big_main[1] - offset[1]).abs() < 1e-3);
        assert!((bold_main[2] - big_main[2]).abs() < 1e-3);
        assert!((bold_main[3] - big_main[3]).abs() < 1e-3);
        // The shadow pass translates the same per-glyph sized geometry.
        let shadow_quads = text[0].mesh.vertices().chunks_exact(4).collect::<Vec<_>>();
        let small_shadow = quad_bounds(shadow_quads[0], viewport);
        let big_shadow = quad_bounds(shadow_quads[1], viewport);
        assert!((small_shadow[0] - small_main[0] - 2.0).abs() < 1e-3);
        assert!((small_shadow[1] - small_main[1] - 3.0).abs() < 1e-3);
        assert!((big_shadow[2] - big_main[2]).abs() < 1e-3);
        assert!((big_shadow[3] - big_main[3]).abs() < 1e-3);
        // Underline quads follow the visible glyph geometry, one per size.
        let decoration_draw = draws.last().unwrap();
        assert!(decoration_draw.atlas.is_none() && decoration_draw.image.is_none());
        assert_eq!(decoration_draw.mesh.vertices().len(), 2 * 4);
        let underline_quads = decoration_draw
            .mesh
            .vertices()
            .chunks_exact(4)
            .collect::<Vec<_>>();
        let small_underline = quad_bounds(underline_quads[0], viewport);
        let big_underline = quad_bounds(underline_quads[1], viewport);
        assert!((small_underline[2] - small_main[2]).abs() < 1e-2);
        assert!((big_underline[2] - big_main[2]).abs() < 1e-2);
        assert!((small_underline[3] - voxy_gameplay::ui_rich_text_thickness(20.0)).abs() < 1e-2);
        assert!((big_underline[3] - voxy_gameplay::ui_rich_text_thickness(40.0)).abs() < 1e-2);
        assert!(
            big_underline[1] > small_underline[1],
            "the 40 px underline sits lower on its shared baseline"
        );
    }
}
