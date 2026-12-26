//! Renderer inputs for shaped glyphs and simple rectangles in logical screen space.
use crate::{SceneGeometry, SceneRenderer, SceneTexture, Sprite, SpriteBatch, SpriteBatchError};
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
    /// Faux-italic horizontal shear slope: a non-zero value shifts the glyph
    /// quad's top edge right by `shear * glyph height` logical pixels around
    /// its bottom edge (the top corners shear, the bottom corners stay).
    /// `0.0` keeps the legacy axis-aligned geometry and cache key bit-for-bit.
    pub shear: f32,
}

/// One logical-pixel glyph quad for [`SpriteBatch`], clipped to a logical text
/// clip rectangle and optionally sheared as faux italic.
///
/// `origin` and `size` describe the un-sheared top-left glyph rectangle in
/// absolute logical pixels. With `shear != 0.0` the quad is pivoted around its
/// bottom edge: a point `distance` above that edge moves right by
/// `shear * distance`, so the top edge shifts by `shear * size.y` and the
/// bottom edge is unchanged.
#[derive(Clone, Copy, Debug)]
pub struct UiGlyphQuad {
    pub origin: Vec2,
    pub size: Vec2,
    pub uv_min: Vec2,
    pub uv_max: Vec2,
    pub color: [f32; 4],
    /// Logical text clip `[x, y, width, height]`.
    pub clip: [f32; 4],
    pub viewport: Vec2,
    pub shear: f32,
}

/// Maximum vertices after clipping a convex quad against four half-planes.
const MAX_UI_GLYPH_POLYGON_VERTICES: usize = 8;

/// Visible part of one sheared glyph quad clipped exactly to its logical text
/// clip rectangle, in logical pixels. The convex polygon has at most eight
/// vertices and matches the geometry [`push_ui_glyph_quad`] submits for a
/// non-zero shear.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct UiGlyphClip {
    points: [[f32; 2]; MAX_UI_GLYPH_POLYGON_VERTICES],
    len: usize,
    is_clipped: bool,
}

#[allow(dead_code)]
impl UiGlyphClip {
    /// Visible convex polygon vertices in logical pixels, in the same winding
    /// order as [`SpriteBatch::push`]'s glyph quad.
    #[must_use]
    pub fn points(&self) -> &[[f32; 2]] {
        &self.points[..self.len]
    }

    /// Axis-aligned extent `[min_x, min_y, max_x, max_y]` of the visible
    /// polygon in logical pixels.
    #[must_use]
    pub fn bounds(&self) -> [f32; 4] {
        let mut min = [f32::INFINITY; 2];
        let mut max = [f32::NEG_INFINITY; 2];
        for point in self.points() {
            min[0] = min[0].min(point[0]);
            min[1] = min[1].min(point[1]);
            max[0] = max[0].max(point[0]);
            max[1] = max[1].max(point[1]);
        }
        [min[0], min[1], max[0], max[1]]
    }

    /// Whether the text clip cut the sheared quad (part of it lay outside).
    #[must_use]
    pub fn is_clipped(&self) -> bool {
        self.is_clipped
    }
}

/// Appends one clipped glyph quad to `batch` and reports whether visible
/// geometry was emitted. `shear == 0.0` takes the legacy `Sprite` crop path
/// bit-for-bit; a non-zero shear clips the sheared parallelogram exactly
/// against the logical `clip` rectangle (Sutherland-Hodgman, at most eight
/// vertices) and fan-triangulates it with the matching interpolated atlas UVs.
///
/// # Errors
/// Rejects nonfinite geometry, colour, clip, shear or viewport values and a
/// full batch, mirroring [`Sprite::from_logical_rect`].
pub fn push_ui_glyph_quad(
    batch: &mut SpriteBatch,
    quad: UiGlyphQuad,
) -> Result<bool, SpriteBatchError> {
    if quad.shear == 0.0 {
        return push_axis_aligned_ui_glyph(batch, quad);
    }
    push_sheared_ui_glyph(batch, quad)
}

fn push_axis_aligned_ui_glyph(
    batch: &mut SpriteBatch,
    quad: UiGlyphQuad,
) -> Result<bool, SpriteBatchError> {
    let UiGlyphQuad {
        origin,
        size,
        uv_min,
        uv_max,
        color,
        clip,
        viewport,
        ..
    } = quad;
    if size.min_element() <= 0.0 {
        return Ok(false);
    }
    let crop_min = ((Vec2::new(clip[0], clip[1]) - origin) / size).max(Vec2::ZERO);
    let crop_max =
        ((Vec2::new(clip[0] + clip[2], clip[1] + clip[3]) - origin) / size).min(Vec2::ONE);
    if (crop_max - crop_min).min_element() <= 0.0 {
        return Ok(false);
    }
    let mut sprite = Sprite::from_logical_rect(origin, size, viewport, color)?;
    sprite.uv_min = uv_min;
    sprite.uv_max = uv_max;
    batch.push(sprite.cropped(crop_min, crop_max)?)?;
    Ok(true)
}

fn ui_points_near(left: [f32; 2], right: [f32; 2]) -> bool {
    (left[0] - right[0]).abs() <= 1e-5 && (left[1] - right[1]).abs() <= 1e-5
}

fn push_ui_polygon_vertex(
    output: &mut [[f32; 2]; MAX_UI_GLYPH_POLYGON_VERTICES],
    len: &mut usize,
    point: [f32; 2],
) {
    if *len > 0 && ui_points_near(output[*len - 1], point) {
        return;
    }
    if *len < output.len() {
        output[*len] = point;
        *len += 1;
    }
}

/// One Sutherland-Hodgman clip against an axis-aligned half-plane.
fn clip_ui_glyph_polygon_edge(
    input: &[[f32; 2]],
    output: &mut [[f32; 2]; MAX_UI_GLYPH_POLYGON_VERTICES],
    axis: usize,
    boundary: f32,
    keep_greater: bool,
) -> usize {
    let inside = |point: [f32; 2]| {
        if keep_greater {
            point[axis] >= boundary
        } else {
            point[axis] <= boundary
        }
    };
    let intersect = |start: [f32; 2], end: [f32; 2]| {
        let denominator = end[axis] - start[axis];
        let t = if denominator == 0.0 {
            0.0
        } else {
            (boundary - start[axis]) / denominator
        };
        let mut point = [
            start[0] + (end[0] - start[0]) * t,
            start[1] + (end[1] - start[1]) * t,
        ];
        point[axis] = boundary;
        point
    };
    let mut len = 0;
    for index in 0..input.len() {
        let start = input[index];
        let end = input[(index + 1) % input.len()];
        let start_inside = inside(start);
        let end_inside = inside(end);
        if start_inside && end_inside {
            push_ui_polygon_vertex(output, &mut len, end);
        } else if start_inside {
            let point = intersect(start, end);
            push_ui_polygon_vertex(output, &mut len, point);
        } else if end_inside {
            let point = intersect(start, end);
            push_ui_polygon_vertex(output, &mut len, point);
            push_ui_polygon_vertex(output, &mut len, end);
        }
    }
    if len > 1 && ui_points_near(output[0], output[len - 1]) {
        len -= 1;
    }
    len
}

/// Clip a sheared glyph quad (top edge shifted right by `shear * size.y`,
/// bottom edge fixed) exactly to `clip`, returning its visible convex polygon
/// in logical pixels.
///
/// This is the geometry [`push_ui_glyph_quad`] submits for a non-zero shear:
/// the same sheared bounding-box reject, Sutherland-Hodgman clip against the
/// four clip half-planes and positive-area threshold. `None` means no
/// positive-area geometry is visible (fully clipped). Callers must route
/// `shear == 0.0` through the legacy axis-aligned crop path, which differs in
/// its floating-point rounding. Inputs must be finite and `size` positive.
#[must_use]
pub fn clip_sheared_ui_glyph_quad(
    origin: Vec2,
    size: Vec2,
    clip: [f32; 4],
    shear: f32,
) -> Option<UiGlyphClip> {
    if size.min_element() <= 0.0
        || !origin.is_finite()
        || !size.is_finite()
        || !shear.is_finite()
        || clip.iter().any(|value| !value.is_finite())
        || clip[2] <= 0.0
        || clip[3] <= 0.0
    {
        return None;
    }
    let left = origin.x;
    let top = origin.y;
    let right = left + size.x;
    let bottom = top + size.y;
    let shift = shear * size.y;
    let clip_right = clip[0] + clip[2];
    let clip_bottom = clip[1] + clip[3];
    // Cheap reject when even the sheared bounding box misses the clip.
    if right.max(right + shift) <= clip[0]
        || left.min(left + shift) >= clip_right
        || bottom <= clip[1]
        || top >= clip_bottom
    {
        return None;
    }

    // Painter/winding order matches `SpriteBatch::push`: bottom-left,
    // bottom-right, top-right, top-left (counter-clockwise in clip space).
    let polygon = [
        [left, bottom],
        [right, bottom],
        [right + shift, top],
        [left + shift, top],
    ];
    let mut first = [[0.0_f32; 2]; MAX_UI_GLYPH_POLYGON_VERTICES];
    let mut second = [[0.0_f32; 2]; MAX_UI_GLYPH_POLYGON_VERTICES];
    first[..4].copy_from_slice(&polygon);
    let mut len = clip_ui_glyph_polygon_edge(&first[..4], &mut second, 0, clip[0], true);
    if len < 3 {
        return None;
    }
    len = clip_ui_glyph_polygon_edge(&second[..len], &mut first, 0, clip_right, false);
    if len < 3 {
        return None;
    }
    len = clip_ui_glyph_polygon_edge(&first[..len], &mut second, 1, clip[1], true);
    if len < 3 {
        return None;
    }
    len = clip_ui_glyph_polygon_edge(&second[..len], &mut first, 1, clip_bottom, false);
    if len < 3 {
        return None;
    }
    let points = &first[..len];
    let mut area = 0.0_f64;
    for index in 0..len {
        let start = points[index];
        let end = points[(index + 1) % len];
        area += f64::from(start[0]) * f64::from(end[1]) - f64::from(end[0]) * f64::from(start[1]);
    }
    if area.abs() <= 1e-6 {
        return None;
    }
    let is_clipped = polygon.iter().any(|point| {
        point[0] < clip[0] || point[0] > clip_right || point[1] < clip[1] || point[1] > clip_bottom
    });
    let mut clip_points = [[0.0_f32; 2]; MAX_UI_GLYPH_POLYGON_VERTICES];
    clip_points[..len].copy_from_slice(points);
    Some(UiGlyphClip {
        points: clip_points,
        len,
        is_clipped,
    })
}

fn push_sheared_ui_glyph(
    batch: &mut SpriteBatch,
    quad: UiGlyphQuad,
) -> Result<bool, SpriteBatchError> {
    let UiGlyphQuad {
        origin,
        size,
        uv_min,
        uv_max,
        color,
        clip,
        viewport,
        shear,
    } = quad;
    if size.min_element() <= 0.0 {
        return Ok(false);
    }
    if !origin.is_finite()
        || !size.is_finite()
        || !uv_min.is_finite()
        || !uv_max.is_finite()
        || !shear.is_finite()
        || color.iter().any(|value| !value.is_finite())
        || clip.iter().any(|value| !value.is_finite())
        || !viewport.is_finite()
    {
        return Err(SpriteBatchError::InvalidSprite);
    }
    if viewport.min_element() <= 0.0 {
        return Err(SpriteBatchError::InvalidSprite);
    }
    if clip[2] <= 0.0 || clip[3] <= 0.0 {
        return Ok(false);
    }
    let Some(clipped) = clip_sheared_ui_glyph_quad(origin, size, clip, shear) else {
        return Ok(false);
    };
    let points = clipped.points();
    let len = points.len();
    let left = origin.x;
    let top = origin.y;
    let bottom = top + size.y;

    let mut positions = [[0.0_f32; 2]; MAX_UI_GLYPH_POLYGON_VERTICES];
    let mut uvs = [[0.0_f32; 2]; MAX_UI_GLYPH_POLYGON_VERTICES];
    for (index, point) in points.iter().enumerate() {
        // Invert the bottom-pivoted shear to recover the un-sheared glyph-local
        // x; y is unchanged by the shear. UVs are affine in those coordinates.
        let local_x = point[0] - shear * (bottom - point[1]);
        let u = uv_min.x + (local_x - left) / size.x * (uv_max.x - uv_min.x);
        let v = uv_min.y + (point[1] - top) / size.y * (uv_max.y - uv_min.y);
        let x = point[0] / viewport.x * 2.0 - 1.0;
        let y = 1.0 - point[1] / viewport.y * 2.0;
        if !u.is_finite() || !v.is_finite() || !x.is_finite() || !y.is_finite() {
            return Err(SpriteBatchError::InvalidSprite);
        }
        positions[index] = [x, y];
        uvs[index] = [u, v];
    }
    batch.push_polygon(&positions[..len], &uvs[..len], color)?;
    Ok(true)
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
    // Sheared glyphs clip to convex polygons that can need up to eight
    // vertices instead of a sprite's four; double the quad budget only for
    // such batches so the glyph capacity stays the same and legacy geometry /
    // capacity behaviour is unchanged.
    let capacity = if glyphs.iter().any(|glyph| glyph.shear != 0.0) {
        8192 * 2
    } else {
        8192
    };
    let mut batch = SpriteBatch::new(capacity);
    let atlas_size = Vec2::new(dimensions[0] as f32, dimensions[1] as f32);
    for glyph in glyphs {
        let origin = Vec2::from_array(origin) + Vec2::from_array(glyph.origin);
        let size = Vec2::new(glyph.size[0] as f32, glyph.size[1] as f32);
        let uv_min = Vec2::new(glyph.offset[0] as f32, glyph.offset[1] as f32) / atlas_size;
        let uv_max = uv_min + size / atlas_size;
        push_ui_glyph_quad(
            &mut batch,
            UiGlyphQuad {
                origin,
                size,
                uv_min,
                uv_max,
                color: glyph.color.unwrap_or(color),
                clip,
                viewport,
                shear: glyph.shear,
            },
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
        if glyph.shear != 0.0 {
            // Only sheared (faux-italic) glyphs add shear to the key; `0.0`
            // keeps the legacy key sequence byte-for-byte.
            hash ^= u64::from(0xA5A5_5A5A_u32);
            hash = hash.wrapping_mul(FNV_PRIME);
            hash ^= u64::from(glyph.shear.to_bits());
            hash = hash.wrapping_mul(FNV_PRIME);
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
            shear: 0.0,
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

    fn logical(vertex: &crate::SceneVertex, viewport: [f32; 2]) -> [f32; 2] {
        [
            (vertex.position[0] + 1.0) * viewport[0] * 0.5,
            (1.0 - vertex.position[1]) * viewport[1] * 0.5,
        ]
    }

    fn assert_near(left: f32, right: f32) {
        assert!((left - right).abs() < 1e-4, "{left} is not near {right}");
    }

    fn sheared_quad(clip: [f32; 4]) -> UiGlyphQuad {
        UiGlyphQuad {
            origin: Vec2::new(10.0, 20.0),
            size: Vec2::new(20.0, 10.0),
            uv_min: Vec2::new(0.1, 0.2),
            uv_max: Vec2::new(0.3, 0.4),
            color: [0.25, 0.5, 0.75, 1.0],
            clip,
            viewport: Vec2::new(100.0, 100.0),
            shear: 0.2,
        }
    }

    #[test]
    fn sheared_glyph_quad_pivots_on_its_bottom_edge_and_maps_atlas_uvs() {
        let mut batch = SpriteBatch::new(4);
        assert!(push_ui_glyph_quad(&mut batch, sheared_quad([0.0, 0.0, 100.0, 100.0])).unwrap());
        let mesh = batch.mesh().unwrap();
        assert_eq!(mesh.vertices().len(), 4);
        assert_eq!(mesh.indices(), &[0, 1, 2, 0, 2, 3]);
        let points: Vec<[f32; 2]> = mesh
            .vertices()
            .iter()
            .map(|vertex| logical(vertex, [100.0; 2]))
            .collect();
        // Bottom edge unchanged (10..30 at y=30); top edge moved right by
        // 0.2 * 10 = 2 px (12..32 at y=20).
        for (actual, expected) in
            points
                .iter()
                .zip([[10.0, 30.0], [30.0, 30.0], [32.0, 20.0], [12.0, 20.0]])
        {
            assert_near(actual[0], expected[0]);
            assert_near(actual[1], expected[1]);
        }
        for (vertex, expected) in
            mesh.vertices()
                .iter()
                .zip([[0.1, 0.4], [0.3, 0.4], [0.3, 0.2], [0.1, 0.2]])
        {
            assert_near(vertex.uv[0], expected[0]);
            assert_near(vertex.uv[1], expected[1]);
            assert_eq!(vertex.color, [0.25, 0.5, 0.75, 1.0]);
        }
    }

    #[test]
    fn sheared_glyph_clip_is_exact_and_rejects_only_empty_intersections() {
        // top y>=22 and left x>=11 cut the parallelogram into five vertices:
        // (11.6,22), (31.6,22), (30,30), (11,30), (11,25).
        let mut batch = SpriteBatch::new(4);
        assert!(push_ui_glyph_quad(&mut batch, sheared_quad([11.0, 22.0, 89.0, 78.0])).unwrap());
        let mesh = batch.mesh().unwrap();
        assert_eq!(mesh.vertices().len(), 5);
        let points: Vec<[f32; 2]> = mesh
            .vertices()
            .iter()
            .map(|vertex| logical(vertex, [100.0; 2]))
            .collect();
        for point in &points {
            assert!(point[0] >= 11.0 - 1e-4 && point[0] <= 100.0 + 1e-4);
            assert!(point[1] >= 22.0 - 1e-4 && point[1] <= 100.0 + 1e-4);
        }
        let expected = [
            [11.6, 22.0],
            [31.6, 22.0],
            [30.0, 30.0],
            [11.0, 30.0],
            [11.0, 25.0],
        ];
        for corner in expected {
            assert!(
                points.iter().any(|point| {
                    (point[0] - corner[0]).abs() < 1e-3 && (point[1] - corner[1]).abs() < 1e-3
                }),
                "missing clipped corner {corner:?} in {points:?}"
            );
        }
        // Every clipped vertex still points at the same affine atlas location
        // the un-sheared quad would sample: invert the bottom-pivoted shear.
        for (vertex, point) in mesh.vertices().iter().zip(&points) {
            let local_x = point[0] - 0.2 * (30.0 - point[1]);
            let u = 0.1 + (local_x - 10.0) / 20.0 * 0.2;
            let v = 0.2 + (point[1] - 20.0) / 10.0 * 0.2;
            assert_near(vertex.uv[0], u);
            assert_near(vertex.uv[1], v);
        }

        // The unsheared rectangle is fully left of this clip (x <= 10), but
        // its sheared top corner reaches x=12 and must still be emitted.
        let mut top_visible = SpriteBatch::new(4);
        let mut quad = sheared_quad([10.5, 0.0, 20.0, 10.0]);
        quad.origin = Vec2::new(0.0, 0.0);
        quad.size = Vec2::new(10.0, 10.0);
        assert!(push_ui_glyph_quad(&mut top_visible, quad).unwrap());
        let mesh = top_visible.mesh().unwrap();
        assert_eq!(mesh.vertices().len(), 3);
        for vertex in mesh.vertices() {
            let point = logical(vertex, [100.0; 2]);
            assert!(point[0] >= 10.5 - 1e-4 && point[0] <= 12.0 + 1e-4);
        }

        // Completely outside (including a sheared bounding box) or empty clip.
        for clip in [
            [50.0, 50.0, 10.0, 10.0],
            [0.0, 0.0, 0.0, 10.0],
            [0.0, 0.0, 10.0, 0.0],
            [-100.0, -100.0, 5.0, 5.0],
        ] {
            let mut batch = SpriteBatch::new(4);
            assert!(!push_ui_glyph_quad(&mut batch, sheared_quad(clip)).unwrap());
            assert!(batch.is_empty());
        }
    }

    #[test]
    fn shared_sheared_clip_reports_the_emitted_polygon_bounds_and_clipped_flag() {
        let whole = clip_sheared_ui_glyph_quad(
            Vec2::new(10.0, 20.0),
            Vec2::new(20.0, 10.0),
            [0.0, 0.0, 100.0, 100.0],
            0.2,
        )
        .unwrap();
        assert!(!whole.is_clipped());
        assert_eq!(whole.points().len(), 4);
        let [min_x, min_y, max_x, max_y] = whole.bounds();
        assert_near(min_x, 10.0);
        assert_near(min_y, 20.0);
        assert_near(max_x, 32.0);
        assert_near(max_y, 30.0);

        let quad = sheared_quad([11.0, 22.0, 89.0, 78.0]);
        let clipped =
            clip_sheared_ui_glyph_quad(quad.origin, quad.size, quad.clip, quad.shear).unwrap();
        assert!(clipped.is_clipped());
        assert_eq!(clipped.points().len(), 5);
        let [min_x, min_y, max_x, max_y] = clipped.bounds();
        assert_near(min_x, 11.0);
        assert_near(min_y, 22.0);
        assert_near(max_x, 31.6);
        assert_near(max_y, 30.0);

        // The helper reports exactly the polygon the renderer emits.
        let mut batch = SpriteBatch::new(4);
        assert!(push_ui_glyph_quad(&mut batch, quad).unwrap());
        let mesh = batch.mesh().unwrap();
        let emitted: Vec<[f32; 2]> = mesh
            .vertices()
            .iter()
            .map(|vertex| logical(vertex, [100.0; 2]))
            .collect();
        assert_eq!(emitted.len(), clipped.points().len());
        for (emitted, reported) in emitted.iter().zip(clipped.points()) {
            assert_near(emitted[0], reported[0]);
            assert_near(emitted[1], reported[1]);
        }

        assert!(
            clip_sheared_ui_glyph_quad(
                quad.origin,
                quad.size,
                [50.0, 50.0, 10.0, 10.0],
                quad.shear,
            )
            .is_none()
        );
    }

    #[test]
    fn zero_shear_is_bit_identical_to_the_legacy_sprite_crop() {
        let clip = [13.0, 19.0, 12.0, 9.0];
        let quad = UiGlyphQuad {
            origin: Vec2::new(10.0, 20.0),
            size: Vec2::new(20.0, 10.0),
            uv_min: Vec2::new(0.1, 0.2),
            uv_max: Vec2::new(0.3, 0.4),
            color: [0.25, 0.5, 0.75, 1.0],
            clip,
            viewport: Vec2::new(100.0, 100.0),
            shear: 0.0,
        };
        let crop_min = ((Vec2::new(clip[0], clip[1]) - quad.origin) / quad.size).max(Vec2::ZERO);
        let crop_max = ((Vec2::new(clip[0] + clip[2], clip[1] + clip[3]) - quad.origin)
            / quad.size)
            .min(Vec2::ONE);
        let mut sprite =
            Sprite::from_logical_rect(quad.origin, quad.size, quad.viewport, quad.color).unwrap();
        sprite.uv_min = quad.uv_min;
        sprite.uv_max = quad.uv_max;
        let mut legacy = SpriteBatch::new(4);
        legacy
            .push(sprite.cropped(crop_min, crop_max).unwrap())
            .unwrap();
        let mut current = SpriteBatch::new(4);
        assert!(push_ui_glyph_quad(&mut current, quad).unwrap());
        assert_eq!(
            current.mesh().unwrap().vertices(),
            legacy.mesh().unwrap().vertices()
        );
        assert_eq!(
            current.mesh().unwrap().indices(),
            legacy.mesh().unwrap().indices()
        );
    }

    #[test]
    fn label_draw_key_tracks_nonzero_shear_without_changing_legacy_zero() {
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
        let zero = key(&[glyph(None)]);
        let sheared = LabelGlyph {
            shear: 0.2,
            ..glyph(None)
        };
        assert_ne!(zero, key(&[sheared]));
        assert_eq!(key(&[sheared]), key(&[sheared]));
        assert_ne!(
            key(&[LabelGlyph {
                shear: 0.2,
                ..glyph(None)
            }]),
            key(&[LabelGlyph {
                shear: 0.3,
                ..glyph(None)
            }])
        );
    }
}
