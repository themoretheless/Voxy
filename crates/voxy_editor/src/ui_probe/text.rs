//! Count clipping from the renderer's shaped runs and the very same glyph
//! intersections used to build the submitted sprites. No framebuffer readback.
use super::*;

pub(super) fn metrics(element: &UiElementSnapshot, run: &PreparedUiText) -> Value {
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
