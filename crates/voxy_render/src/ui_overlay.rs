//! Renderer inputs for shaped glyphs and simple rectangles in logical screen space.
use crate::{SceneGeometry, SceneRenderer, SceneTexture, Sprite, SpriteBatch};
use glam::Vec2;

#[derive(Clone, Debug)]
pub struct UiTextDraw {
    pub geometry: SceneGeometry,
    pub texture: SceneTexture,
}

/// One shaped and positioned glyph, in pixels relative to a label origin.
#[derive(Debug, Clone, Copy)]
pub struct LabelGlyph {
    pub origin: [f32; 2],
    pub offset: [usize; 2],
    pub size: [usize; 2],
    /// Optional per-glyph colour replacing the label's `LabelAtlas::color`.
    /// `None` keeps the legacy single-colour pass bit-for-bit.
    pub color: Option<[f32; 4]>,
}

/// Single-channel glyph coverage with a layout and a clip rectangle.
#[derive(Debug, Clone, Copy)]
pub struct LabelAtlas<'a> {
    pub dimensions: [usize; 2],
    pub alpha: &'a [u8],
    pub origin: [f32; 2],
    pub color: [f32; 4],
    pub clip: [f32; 4],
    pub viewport: Vec2,
}

/// Emit one overlay draw for the visible part of a glyph run.
/// # Errors
/// Rejects invalid atlas dimensions, sprite geometry, capacity or failed uploads.
pub fn upload_ui_label(
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    atlas: LabelAtlas<'_>,
    glyphs: impl IntoIterator<Item = LabelGlyph>,
) -> Result<Option<UiTextDraw>, String> {
    let LabelAtlas {
        dimensions,
        alpha,
        clip,
        color,
        origin,
        viewport,
    } = atlas;
    if dimensions.iter().any(|value| *value == 0 || *value > 16384) {
        return Err("invalid UI text atlas".into());
    }
    if dimensions[0] * dimensions[1] != alpha.len() {
        return Err("mismatched UI text atlas".into());
    }
    let glyphs: Vec<LabelGlyph> = glyphs.into_iter().collect();
    let draw_key = label_draw_key(dimensions, alpha, origin, clip, color, viewport, &glyphs);
    if let Some(draw) = renderer.cached_ui_label_draw(draw_key) {
        return Ok(Some(draw));
    }
    let mut batch = SpriteBatch::new(8192);
    for glyph in glyphs {
        let origin = Vec2::from_array(origin) + Vec2::from_array(glyph.origin);
        let size = Vec2::new(glyph.size[0] as f32, glyph.size[1] as f32);
        if size.min_element() <= 0.0 {
            continue;
        }
        let crop_min = ((Vec2::new(clip[0], clip[1]) - origin) / size).max(Vec2::ZERO);
        let crop_max =
            ((Vec2::new(clip[0] + clip[2], clip[1] + clip[3]) - origin) / size).min(Vec2::ONE);
        if (crop_max - crop_min).min_element() <= 0.0 {
            continue;
        }
        let mut sprite =
            Sprite::from_logical_rect(origin, size, viewport, glyph.color.unwrap_or(color))
                .map_err(|error| error.to_string())?;
        let atlas_size = Vec2::new(dimensions[0] as f32, dimensions[1] as f32);
        sprite.uv_min = Vec2::new(glyph.offset[0] as f32, glyph.offset[1] as f32) / atlas_size;
        sprite.uv_max = sprite.uv_min + size / atlas_size;
        batch
            .push(
                sprite
                    .cropped(crop_min, crop_max)
                    .map_err(|error| error.to_string())?,
            )
            .map_err(|error| error.to_string())?;
    }
    if batch.is_empty() {
        return Ok(None);
    }
    let key = label_rgba_key(dimensions, alpha);
    let rgba = match renderer.cached_ui_label_rgba(key) {
        Some(bytes) => bytes,
        None => {
            let mut converted = Vec::with_capacity(alpha.len() * 4);
            converted.resize(alpha.len() * 4, 255);
            for (index, &value) in alpha.iter().enumerate() {
                converted[index * 4 + 3] = value;
            }
            let bytes: std::sync::Arc<[u8]> = converted.into();
            renderer.store_ui_label_rgba(key, std::sync::Arc::clone(&bytes));
            bytes
        }
    };
    let texture = renderer
        .upload_texture(
            device,
            queue,
            u32::try_from(dimensions[0]).map_err(|_| "UI atlas width")?,
            u32::try_from(dimensions[1]).map_err(|_| "UI atlas height")?,
            rgba.as_ref(),
        )
        .map_err(|error| error.to_string())?;
    let mesh = batch.mesh().map_err(|error| error.to_string())?;
    let geometry = renderer
        .upload_mesh(device, &mesh)
        .map_err(|error| error.to_string())?;
    let draw = UiTextDraw { geometry, texture };
    renderer.store_ui_label_draw(draw_key, draw.clone());
    Ok(Some(draw))
}

/// Upload a single painter-ordered batch of untextured screen rectangles.
/// # Errors
/// Rejects invalid dimensions or a failed geometry upload.
pub fn upload_ui_rects(
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    viewport: Vec2,
    rects: &[([f32; 4], [f32; 4])],
) -> Result<Option<SceneGeometry>, String> {
    if rects.is_empty() {
        return Ok(None);
    }
    let quads: Vec<UiQuad> = rects
        .iter()
        .map(|&(rect, color)| UiQuad {
            rect,
            color,
            rotation: 0.0,
        })
        .collect();
    upload_ui_quads(renderer, device, viewport, &quads)
}

/// One untextured logical-pixel quad in painter order.
///
/// `rect` is `[x, y, width, height]` in the same top-left logical pixels as
/// [`Sprite::from_logical_rect`]. `rotation` is in radians around the quad
/// centre; zero keeps the legacy axis-aligned geometry bit-for-bit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UiQuad {
    pub rect: [f32; 4],
    pub color: [f32; 4],
    pub rotation: f32,
}

/// Upload a painter-ordered batch of logical-pixel quads with optional
/// per-quad rotation (used by rotated particle billboards).
/// # Errors
/// Rejects invalid rectangles, colors, rotations, dimensions or uploads.
pub fn upload_ui_quads(
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    viewport: Vec2,
    quads: &[UiQuad],
) -> Result<Option<SceneGeometry>, String> {
    if quads.is_empty() {
        return Ok(None);
    }
    let mut batch = SpriteBatch::new(quads.len());
    for quad in quads {
        let mut sprite = Sprite::from_logical_rect(
            Vec2::new(quad.rect[0], quad.rect[1]),
            Vec2::new(quad.rect[2], quad.rect[3]),
            viewport,
            quad.color,
        )
        .map_err(|e| e.to_string())?;
        sprite.rotation = quad.rotation;
        batch.push(sprite).map_err(|e| e.to_string())?;
    }
    let mesh = batch.mesh().map_err(|e| e.to_string())?;
    renderer
        .upload_mesh(device, &mesh)
        .map(Some)
        .map_err(|e| e.to_string())
}

/// Stable content key for the converted label mask.
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

fn label_rgba_key(dimensions: [usize; 2], alpha: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET;
    for value in dimensions {
        hash ^= value as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash ^= alpha.len() as u64;
    hash = hash.wrapping_mul(FNV_PRIME);
    for chunk in alpha.chunks_exact(8) {
        let Ok(bytes) = <[u8; 8]>::try_from(chunk) else {
            continue;
        };
        hash ^= u64::from_le_bytes(bytes);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    for &byte in alpha.chunks_exact(8).remainder() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn label_draw_key(
    dimensions: [usize; 2],
    alpha: &[u8],
    origin: [f32; 2],
    clip: [f32; 4],
    color: [f32; 4],
    viewport: Vec2,
    glyphs: &[LabelGlyph],
) -> u64 {
    let mut hash = label_rgba_key(dimensions, alpha);
    for value in origin.into_iter().chain(clip).chain(color) {
        hash ^= u64::from(value.to_bits());
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    for value in [viewport.x, viewport.y] {
        hash ^= u64::from(value.to_bits());
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash ^= glyphs.len() as u64;
    hash = hash.wrapping_mul(FNV_PRIME);
    for glyph in glyphs {
        for value in glyph.origin {
            hash ^= u64::from(value.to_bits());
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        for value in glyph.offset.into_iter().chain(glyph.size) {
            hash ^= value as u64;
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        if let Some(color) = glyph.color {
            // Only rich-text glyphs add colour to the key; `None` keeps the
            // legacy key sequence byte-for-byte.
            hash ^= u64::from(0x9E37_79B9_u32);
            hash = hash.wrapping_mul(FNV_PRIME);
            for value in color {
                hash ^= u64::from(value.to_bits());
                hash = hash.wrapping_mul(FNV_PRIME);
            }
        }
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glyph(color: Option<[f32; 4]>) -> LabelGlyph {
        LabelGlyph {
            origin: [1.0, 2.0],
            offset: [3, 4],
            size: [5, 6],
            color,
        }
    }

    #[test]
    fn label_draw_key_tracks_per_glyph_colors_without_changing_legacy_none() {
        let key = |glyphs: &[LabelGlyph]| {
            label_draw_key(
                [8, 8],
                &[0; 64],
                [1.0, 2.0],
                [0.0, 0.0, 10.0, 10.0],
                [0.5, 0.5, 0.5, 1.0],
                Vec2::new(100.0, 100.0),
                glyphs,
            )
        };
        let legacy = key(&[glyph(None)]);
        assert_eq!(legacy, key(&[glyph(None)]));
        let red = key(&[glyph(Some([1.0, 0.0, 0.0, 1.0]))]);
        let blue = key(&[glyph(Some([0.0, 0.0, 1.0, 1.0]))]);
        assert_ne!(legacy, red);
        assert_ne!(red, blue);
        let mut alpha = [0.0, 0.0, 1.0, 1.0];
        alpha[3] = 0.5;
        assert_ne!(blue, key(&[glyph(Some(alpha))]));
    }
}
