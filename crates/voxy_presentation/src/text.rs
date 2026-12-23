//! Draws of one prepared text label: shadow, outline, glyphs and rich-text
//! decorations.
use glam::Vec2;
use voxy_gameplay::{PreparedUiText, UiElementSnapshot};
use voxy_render::{
    LabelAtlas, LabelGlyph, SceneGeometry, SceneRenderer, UiTextDraw, upload_ui_label,
    upload_ui_rects,
};

/// One text draw in painter order.
#[derive(Debug)]
pub enum TextLayer {
    /// Glyphs that sample the shaped atlas.
    Glyphs(UiTextDraw),
    /// Solid quads for the host's white texture.
    Quads(SceneGeometry),
}

/// Uploads every draw of one label: its glyph passes, then the underline and
/// strikethrough quads.
///
/// # Errors
/// Fails when the renderer rejects the atlas or the geometry.
pub fn label_layers(
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &PreparedUiText,
    element: &UiElementSnapshot,
    viewport: Vec2,
) -> Result<Vec<TextLayer>, String> {
    let mut layers: Vec<_> = label_glyph_draws(renderer, device, queue, label, element, viewport)?
        .into_iter()
        .map(TextLayer::Glyphs)
        .collect();
    let rects = decoration_rects(label, element);
    if !rects.is_empty()
        && let Some(geometry) = upload_ui_rects(renderer, device, viewport, &rects)?
    {
        layers.push(TextLayer::Quads(geometry));
    }
    Ok(layers)
}

/// Uploads the glyph passes of one label in paint order; the main text is last.
///
/// # Errors
/// Fails when the renderer rejects the atlas or the geometry.
pub fn label_glyph_draws(
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &PreparedUiText,
    element: &UiElementSnapshot,
    viewport: Vec2,
) -> Result<Vec<UiTextDraw>, String> {
    let Some(clip) = element.text_clip() else {
        return Ok(Vec::new());
    };
    if element.descriptor.text.is_none() {
        return Ok(Vec::new());
    }
    let atlas = label.run.atlas();
    let mut draws = Vec::new();
    let layouts = pass_layouts(label, element);
    let pass_count = layouts.len();
    for (pass_index, (origin, color)) in layouts.into_iter().enumerate() {
        let glyphs = pass_glyphs(label, element, pass_index, pass_count);
        if let Some(draw) = upload_ui_label(
            renderer,
            device,
            queue,
            LabelAtlas {
                dimensions: atlas.dimensions(),
                alpha: atlas.alpha(),
                origin,
                color,
                clip,
                viewport,
            },
            glyphs,
        )? {
            draws.push(draw);
        }
    }
    Ok(draws)
}

/// Logical origin and colour of each text pass in paint order: shadow, the
/// four outline neighbours, then the main text at offset `[0, 0]`.
fn pass_layouts(label: &PreparedUiText, element: &UiElementSnapshot) -> Vec<([f32; 2], [f32; 4])> {
    element
        .text_effect_passes()
        .into_iter()
        .map(|pass| {
            (
                [
                    label.origin[0] + pass.offset[0],
                    label.origin[1] + pass.offset[1],
                ],
                pass.color,
            )
        })
        .collect()
}

/// Renderer glyphs for one `text_effect_passes()` pass. Only the main pass
/// reads rich-text colours and `<b>`/`<i>` flags (italic shears via `shear`).
fn pass_glyphs<'a>(
    label: &'a PreparedUiText,
    element: &'a UiElementSnapshot,
    pass_index: usize,
    pass_count: usize,
) -> impl Iterator<Item = LabelGlyph> + 'a {
    let main = pass_index + 1 == pass_count;
    label.run.glyphs().iter().flat_map(move |glyph| {
        let style = if main {
            element.main_text_glyph_style(glyph.cluster as usize)
        } else {
            voxy_gameplay::UiRichTextStyle::default()
        };
        let color = main
            .then(|| element.main_text_glyph_color(glyph.cluster as usize))
            .flatten();
        let shear = if main { style.italic_shear() } else { 0.0 };
        let base = LabelGlyph {
            origin: glyph.origin,
            offset: glyph.region.origin,
            size: glyph.region.size,
            color,
            shear,
        };
        let bold = (main && style.bold).then(|| LabelGlyph {
            origin: [
                glyph.origin[0] + voxy_gameplay::UI_RICH_TEXT_BOLD_OFFSET[0],
                glyph.origin[1] + voxy_gameplay::UI_RICH_TEXT_BOLD_OFFSET[1],
            ],
            offset: glyph.region.origin,
            size: glyph.region.size,
            color,
            shear,
        });
        [Some(base), bold].into_iter().flatten()
    })
}

/// Solid underline and strikethrough quads of one label in logical pixels.
fn decoration_rects(
    label: &PreparedUiText,
    element: &UiElementSnapshot,
) -> Vec<([f32; 4], [f32; 4])> {
    element
        .rich_text_decorations(label)
        .into_iter()
        .map(|decoration| (decoration.rect, decoration.color))
        .collect()
}

#[cfg(test)]
mod tests;
