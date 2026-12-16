//! Raster image attachment and pure 9-slice (sprite border) geometry for UI
//! elements. Texture keys are logical project asset IDs resolved by each host;
//! geometry stays in viewport-independent logical screen pixels.
use serde::{Deserialize, Serialize};

/// Codec/schema name for a raster image attached to an existing `UiElement`.
#[allow(dead_code)]
pub const UI_IMAGE_SCHEMA: &str = "game.ui-image.v1";
/// Maximum UTF-8 byte length of one authored UI image texture key.
pub const MAX_UI_IMAGE_TEXTURE_KEY_BYTES: usize = crate::MAX_DECAL_TEXTURE_KEY_BYTES;
/// Maximum authored 9-slice border width, in logical target pixels.
pub const MAX_UI_IMAGE_BORDER: f32 = 16384.0;

fn default_uv_min() -> [f32; 2] {
    [0.0, 0.0]
}
fn default_uv_max() -> [f32; 2] {
    [1.0, 1.0]
}
fn default_borders() -> [f32; 4] {
    [0.0; 4]
}
fn default_tint() -> [f32; 4] {
    [1.0; 4]
}

/// Stride-style raster image drawn inside a [`super::UiElement`] rectangle.
///
/// `borders` is `[left, top, right, bottom]` in logical target pixels; all
/// zeros stretch the whole UV rectangle. Each border is clamped to half of the
/// target rectangle, and the same target fraction selects the corresponding
/// UV split so corners stay fixed while the center stretches. The element's
/// color rectangle remains underneath the image and its text labels above it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiImage {
    /// Logical asset key or direct project path; hosts resolve it through the
    /// project package/manifest and fall back to white when unavailable.
    pub texture: String,
    #[serde(default = "default_uv_min")]
    pub uv_min: [f32; 2],
    #[serde(default = "default_uv_max")]
    pub uv_max: [f32; 2],
    /// `[left, top, right, bottom]` 9-slice borders in logical target pixels.
    #[serde(default = "default_borders")]
    pub borders: [f32; 4],
    #[serde(default = "default_tint")]
    pub tint: [f32; 4],
}

impl Default for UiImage {
    fn default() -> Self {
        Self {
            texture: String::new(),
            uv_min: default_uv_min(),
            uv_max: default_uv_max(),
            borders: default_borders(),
            tint: default_tint(),
        }
    }
}

/// One visible 9-slice destination rectangle and its cropped normalized UVs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UiImagePatch {
    /// Visible destination rectangle `[x, y, width, height]` in logical pixels.
    pub rect: [f32; 4],
    /// Top-left normalized texture coordinate of the visible portion.
    pub uv_min: [f32; 2],
    /// Bottom-right normalized texture coordinate of the visible portion.
    pub uv_max: [f32; 2],
}

impl UiImage {
    /// Rejects malformed image descriptors outside the runtime codec bounds.
    #[must_use]
    pub fn valid(&self) -> bool {
        let texture_valid = !self.texture.is_empty()
            && self.texture.len() <= MAX_UI_IMAGE_TEXTURE_KEY_BYTES
            && !self.texture.chars().any(char::is_control);
        let uv_finite_and_normalized = self
            .uv_min
            .iter()
            .chain(self.uv_max.iter())
            .all(|value| value.is_finite() && (0.0..=1.0).contains(value));
        let uv_ordered = self.uv_min[0] < self.uv_max[0] && self.uv_min[1] < self.uv_max[1];
        let borders_valid = self
            .borders
            .iter()
            .all(|value| value.is_finite() && (0.0..=MAX_UI_IMAGE_BORDER).contains(value));
        let tint_valid = self
            .tint
            .iter()
            .all(|value| value.is_finite() && (0.0..=1.0).contains(value));
        texture_valid && uv_finite_and_normalized && uv_ordered && borders_valid && tint_valid
    }

    /// Clip the 9-slice patches of this image to `clip` in logical pixels.
    #[must_use]
    pub fn patches(&self, rect: [f32; 4], clip: [f32; 4]) -> Vec<UiImagePatch> {
        ui_image_patches(self, rect, clip)
    }
}

#[derive(Clone, Copy, Debug)]
struct AxisSegment {
    pos: f32,
    len: f32,
    uv0: f32,
    uv1: f32,
}

fn axis_segments(
    origin: f32,
    length: f32,
    lead: f32,
    trail: f32,
    uv0: f32,
    uv1: f32,
) -> Vec<AxisSegment> {
    let lead = lead.clamp(0.0, length * 0.5);
    let trail = trail.clamp(0.0, length * 0.5);
    let middle = (length - lead - trail).max(0.0);
    let f0 = (lead / length).clamp(0.0, 1.0);
    let f1 = ((length - trail) / length).clamp(f0, 1.0);
    let range = uv1 - uv0;
    let mut segments = Vec::with_capacity(3);
    let mut push = |start: f32, end: f32, offset: f32, len: f32| {
        if len > 0.0 {
            segments.push(AxisSegment {
                pos: origin + offset,
                len,
                uv0: uv0 + range * start,
                uv1: uv0 + range * end,
            });
        }
    };
    push(0.0, f0, 0.0, lead);
    push(f0, f1, lead, middle);
    push(f1, 1.0, lead + middle, trail);
    segments
}

/// Compose up to nine clipped 9-slice patches for `image` in `rect`.
///
/// `rect` and `clip` are `[x, y, width, height]` logical screen rectangles.
/// Patches outside `clip` are omitted and partially visible patches have their
/// destination rectangle intersected and their UV rectangle cropped
/// proportionally to the visible portion. Invalid descriptors or degenerate
/// rectangles yield an empty list.
#[must_use]
pub fn ui_image_patches(image: &UiImage, rect: [f32; 4], clip: [f32; 4]) -> Vec<UiImagePatch> {
    if !image.valid()
        || rect.iter().any(|value| !value.is_finite())
        || clip.iter().any(|value| !value.is_finite())
        || !(rect[0] + rect[2]).is_finite()
        || !(rect[1] + rect[3]).is_finite()
        || !(clip[0] + clip[2]).is_finite()
        || !(clip[1] + clip[3]).is_finite()
    {
        return Vec::new();
    }
    let [rx, ry, rw, rh] = rect;
    let [cx, cy, cw, ch] = clip;
    if rw <= 0.0 || rh <= 0.0 || cw <= 0.0 || ch <= 0.0 {
        return Vec::new();
    }
    if rx.max(cx) >= (rx + rw).min(cx + cw) || ry.max(cy) >= (ry + rh).min(cy + ch) {
        return Vec::new();
    }
    let columns = axis_segments(
        rx,
        rw,
        image.borders[0],
        image.borders[2],
        image.uv_min[0],
        image.uv_max[0],
    );
    let rows = axis_segments(
        ry,
        rh,
        image.borders[1],
        image.borders[3],
        image.uv_min[1],
        image.uv_max[1],
    );
    let mut patches = Vec::with_capacity(columns.len() * rows.len());
    for row in &rows {
        for column in &columns {
            let dx0 = column.pos;
            let dy0 = row.pos;
            let dx1 = column.pos + column.len;
            let dy1 = row.pos + row.len;
            let x0 = dx0.max(cx);
            let y0 = dy0.max(cy);
            let x1 = dx1.min(cx + cw);
            let y1 = dy1.min(cy + ch);
            if x1 <= x0 || y1 <= y0 {
                continue;
            }
            let fx0 = ((x0 - dx0) / column.len).clamp(0.0, 1.0);
            let fx1 = ((x1 - dx0) / column.len).clamp(fx0, 1.0);
            let fy0 = ((y0 - dy0) / row.len).clamp(0.0, 1.0);
            let fy1 = ((y1 - dy0) / row.len).clamp(fy0, 1.0);
            patches.push(UiImagePatch {
                rect: [x0, y0, x1 - x0, y1 - y0],
                uv_min: [
                    column.uv0 + (column.uv1 - column.uv0) * fx0,
                    row.uv0 + (row.uv1 - row.uv0) * fy0,
                ],
                uv_max: [
                    column.uv0 + (column.uv1 - column.uv0) * fx1,
                    row.uv0 + (row.uv1 - row.uv0) * fy1,
                ],
            });
        }
    }
    patches
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(borders: [f32; 4]) -> UiImage {
        UiImage {
            texture: "ui/frame".into(),
            uv_min: [0.0, 0.0],
            uv_max: [1.0, 1.0],
            borders,
            tint: [1.0; 4],
        }
    }

    fn close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 1e-4,
            "expected {expected}, got {actual}"
        );
    }

    fn assert_rect(actual: [f32; 4], expected: [f32; 4]) {
        for (a, e) in actual.into_iter().zip(expected) {
            close(a, e);
        }
    }

    fn assert_uv(actual: [f32; 2], expected: [f32; 2]) {
        for (a, e) in actual.into_iter().zip(expected) {
            close(a, e);
        }
    }

    #[test]
    fn zero_borders_stretch_whole_uv_rect_and_honor_uv_subrectangle() {
        let mut img = image([0.0; 4]);
        img.uv_min = [0.25, 0.1];
        img.uv_max = [0.75, 0.9];
        let patches = img.patches([10.0, 20.0, 100.0, 50.0], [0.0, 0.0, 200.0, 200.0]);
        assert_eq!(patches.len(), 1);
        assert_rect(patches[0].rect, [10.0, 20.0, 100.0, 50.0]);
        assert_uv(patches[0].uv_min, [0.25, 0.1]);
        assert_uv(patches[0].uv_max, [0.75, 0.9]);
    }

    #[test]
    fn nine_slice_emits_corner_edge_and_center_patches_with_expected_uvs() {
        let img = image([9.0, 5.0, 18.0, 10.0]);
        let patches = img.patches([10.0, 20.0, 90.0, 50.0], [0.0, 0.0, 200.0, 200.0]);
        assert_eq!(patches.len(), 9);
        let rects = [
            [10.0, 20.0, 9.0, 5.0],
            [19.0, 20.0, 63.0, 5.0],
            [82.0, 20.0, 18.0, 5.0],
            [10.0, 25.0, 9.0, 35.0],
            [19.0, 25.0, 63.0, 35.0],
            [82.0, 25.0, 18.0, 35.0],
            [10.0, 60.0, 9.0, 10.0],
            [19.0, 60.0, 63.0, 10.0],
            [82.0, 60.0, 18.0, 10.0],
        ];
        let uvs = [
            ([0.0, 0.0], [0.1, 0.1]),
            ([0.1, 0.0], [0.8, 0.1]),
            ([0.8, 0.0], [1.0, 0.1]),
            ([0.0, 0.1], [0.1, 0.8]),
            ([0.1, 0.1], [0.8, 0.8]),
            ([0.8, 0.1], [1.0, 0.8]),
            ([0.0, 0.8], [0.1, 1.0]),
            ([0.1, 0.8], [0.8, 1.0]),
            ([0.8, 0.8], [1.0, 1.0]),
        ];
        for ((patch, rect), (uv_min, uv_max)) in patches.iter().zip(rects).zip(uvs) {
            assert_rect(patch.rect, rect);
            assert_uv(patch.uv_min, uv_min);
            assert_uv(patch.uv_max, uv_max);
        }
    }

    #[test]
    fn nine_slice_maps_uv_subrect_and_partial_borders() {
        let mut img = image([20.0, 0.0, 40.0, 0.0]);
        img.uv_min = [0.2, 0.1];
        img.uv_max = [0.8, 0.9];
        // Horizontal borders only: two UV columns split at 0.2 and 0.6.
        let patches = img.patches([0.0, 0.0, 100.0, 50.0], [0.0, 0.0, 100.0, 50.0]);
        assert_eq!(patches.len(), 3);
        assert_rect(patches[0].rect, [0.0, 0.0, 20.0, 50.0]);
        assert_rect(patches[1].rect, [20.0, 0.0, 40.0, 50.0]);
        assert_rect(patches[2].rect, [60.0, 0.0, 40.0, 50.0]);
        assert_uv(patches[0].uv_min, [0.2, 0.1]);
        assert_uv(patches[0].uv_max, [0.32, 0.9]);
        assert_uv(patches[1].uv_min, [0.32, 0.1]);
        assert_uv(patches[1].uv_max, [0.56, 0.9]);
        assert_uv(patches[2].uv_min, [0.56, 0.1]);
        assert_uv(patches[2].uv_max, [0.8, 0.9]);
    }

    #[test]
    fn clipping_each_side_intersects_destination_and_crops_uvs_proportionally() {
        let img = image([10.0, 10.0, 10.0, 10.0]);
        let rect = [0.0, 0.0, 100.0, 100.0];
        // Left clip: keep x 4..100, so the 10px left column shows its right 6px.
        let left = img.patches(rect, [4.0, 0.0, 96.0, 100.0]);
        assert_eq!(left.len(), 9);
        assert_rect(left[0].rect, [4.0, 0.0, 6.0, 10.0]);
        assert_uv(left[0].uv_min, [0.04, 0.0]);
        assert_uv(left[0].uv_max, [0.1, 0.1]);
        assert_rect(left[3].rect, [4.0, 10.0, 6.0, 80.0]);
        assert_uv(left[3].uv_min, [0.04, 0.1]);
        assert_uv(left[3].uv_max, [0.1, 0.9]);
        assert_uv(left[4].uv_min, [0.1, 0.1]);
        assert_uv(left[4].uv_max, [0.9, 0.9]);

        // Right clip: keep x 0..96, cropping 4px from the right column.
        let right = img.patches(rect, [0.0, 0.0, 96.0, 100.0]);
        assert_eq!(right.len(), 9);
        assert_rect(right[2].rect, [90.0, 0.0, 6.0, 10.0]);
        assert_uv(right[2].uv_min, [0.9, 0.0]);
        assert_uv(right[2].uv_max, [0.96, 0.1]);
        assert_rect(right[5].rect, [90.0, 10.0, 6.0, 80.0]);
        assert_uv(right[5].uv_max, [0.96, 0.9]);

        // Top clip: keep y 3..100.
        let top = img.patches(rect, [0.0, 3.0, 100.0, 97.0]);
        assert_eq!(top.len(), 9);
        assert_rect(top[0].rect, [0.0, 3.0, 10.0, 7.0]);
        assert_uv(top[0].uv_min, [0.0, 0.03]);
        assert_uv(top[0].uv_max, [0.1, 0.1]);
        assert_rect(top[1].rect, [10.0, 3.0, 80.0, 7.0]);
        assert_uv(top[1].uv_min, [0.1, 0.03]);
        assert_uv(top[1].uv_max, [0.9, 0.1]);

        // Bottom clip: keep y 0..93.
        let bottom = img.patches(rect, [0.0, 0.0, 100.0, 93.0]);
        assert_eq!(bottom.len(), 9);
        assert_rect(bottom[6].rect, [0.0, 90.0, 10.0, 3.0]);
        assert_uv(bottom[6].uv_min, [0.0, 0.9]);
        assert_uv(bottom[6].uv_max, [0.1, 0.93]);
        assert_rect(bottom[7].rect, [10.0, 90.0, 80.0, 3.0]);
        assert_uv(bottom[7].uv_min, [0.1, 0.9]);
        assert_uv(bottom[7].uv_max, [0.9, 0.93]);
    }

    #[test]
    fn clipping_interior_or_disjoint_omits_hidden_patches() {
        let img = image([10.0, 10.0, 10.0, 10.0]);
        let rect = [0.0, 0.0, 100.0, 100.0];
        let center = img.patches(rect, [20.0, 20.0, 60.0, 60.0]);
        assert_eq!(center.len(), 1);
        assert_rect(center[0].rect, [20.0, 20.0, 60.0, 60.0]);
        assert_uv(center[0].uv_min, [0.2, 0.2]);
        assert_uv(center[0].uv_max, [0.8, 0.8]);

        assert!(img.patches(rect, [100.0, 0.0, 10.0, 10.0]).is_empty());
        assert!(img.patches(rect, [-20.0, -20.0, 10.0, 10.0]).is_empty());
        assert!(img.patches([0.0, 0.0, 0.0, 10.0], rect).is_empty());
        assert!(img.patches(rect, [0.0, 0.0, 0.0, 10.0]).is_empty());
    }

    #[test]
    fn borders_larger_than_the_rect_clamp_to_half_and_drop_zero_center() {
        let img = image([50.0, 40.0, 30.0, 100.0]);
        let patches = img.patches([0.0, 0.0, 20.0, 20.0], [0.0, 0.0, 20.0, 20.0]);
        assert_eq!(patches.len(), 4);
        let expected = [
            ([0.0, 0.0, 10.0, 10.0], [0.0, 0.0], [0.5, 0.5]),
            ([10.0, 0.0, 10.0, 10.0], [0.5, 0.0], [1.0, 0.5]),
            ([0.0, 10.0, 10.0, 10.0], [0.0, 0.5], [0.5, 1.0]),
            ([10.0, 10.0, 10.0, 10.0], [0.5, 0.5], [1.0, 1.0]),
        ];
        for (patch, (rect, uv_min, uv_max)) in patches.iter().zip(expected) {
            assert_rect(patch.rect, rect);
            assert_uv(patch.uv_min, uv_min);
            assert_uv(patch.uv_max, uv_max);
        }

        // A single oversized left border clamps to half, leaving half for the
        // stretched remainder.
        let horizontal =
            image([50.0, 0.0, 0.0, 0.0]).patches([0.0, 0.0, 20.0, 10.0], [0.0, 0.0, 20.0, 10.0]);
        assert_eq!(horizontal.len(), 2);
        assert_rect(horizontal[0].rect, [0.0, 0.0, 10.0, 10.0]);
        assert_uv(horizontal[0].uv_max, [0.5, 1.0]);
        assert_rect(horizontal[1].rect, [10.0, 0.0, 10.0, 10.0]);
        assert_uv(horizontal[1].uv_min, [0.5, 0.0]);
    }

    #[test]
    fn invalid_descriptors_and_degenerate_geometry_are_rejected() {
        let base = image([4.0; 4]);
        assert!(base.valid());
        assert_eq!(
            base.patches([0.0, 0.0, 10.0, 10.0], [0.0, 0.0, 10.0, 10.0])
                .len(),
            9
        );

        let mut bad = base.clone();
        bad.texture.clear();
        assert!(!bad.valid());
        let mut bad = base.clone();
        bad.texture = "x".repeat(MAX_UI_IMAGE_TEXTURE_KEY_BYTES + 1);
        assert!(!bad.valid());
        let mut bad = base.clone();
        bad.texture = "bad\nkey".into();
        assert!(!bad.valid());

        for mutate in [
            (|img: &mut UiImage| img.uv_min[0] = -0.1) as fn(&mut UiImage),
            |img: &mut UiImage| img.uv_max[1] = 1.1,
            |img: &mut UiImage| img.uv_min[0] = f32::NAN,
            |img: &mut UiImage| img.uv_min[0] = 1.0,
            |img: &mut UiImage| img.uv_min[1] = 1.0,
            |img: &mut UiImage| img.borders[0] = -1.0,
            |img: &mut UiImage| img.borders[1] = f32::INFINITY,
            |img: &mut UiImage| img.borders[2] = MAX_UI_IMAGE_BORDER + 1.0,
            |img: &mut UiImage| img.tint[3] = 1.1,
            |img: &mut UiImage| img.tint[0] = f32::NAN,
        ] {
            let mut candidate = base.clone();
            mutate(&mut candidate);
            assert!(!candidate.valid());
            assert!(
                candidate
                    .patches([0.0, 0.0, 10.0, 10.0], [0.0; 4])
                    .is_empty()
            );
        }

        let nan_rect = base.patches([f32::NAN, 0.0, 10.0, 10.0], [0.0; 4]);
        assert!(nan_rect.is_empty());
        let infinite_clip = base.patches([0.0, 0.0, 10.0, 10.0], [0.0, 0.0, f32::INFINITY, 10.0]);
        assert!(infinite_clip.is_empty());
    }

    #[test]
    fn serde_defaults_and_unknown_fields() {
        let minimal: UiImage = serde_json::from_value(serde_json::json!({
            "texture": "ui/frame"
        }))
        .unwrap();
        assert_eq!(
            minimal,
            UiImage {
                texture: "ui/frame".into(),
                uv_min: [0.0, 0.0],
                uv_max: [1.0, 1.0],
                borders: [0.0; 4],
                tint: [1.0; 4],
            }
        );
        let unknown = serde_json::from_value::<UiImage>(serde_json::json!({
            "texture": "ui/frame",
            "extra": true
        }));
        assert!(unknown.is_err());
        let full = UiImage {
            texture: "ui/frame".into(),
            uv_min: [0.1, 0.2],
            uv_max: [0.9, 0.8],
            borders: [1.0, 2.0, 3.0, 4.0],
            tint: [0.5, 0.25, 0.75, 1.0],
        };
        let encoded = serde_json::to_value(&full).unwrap();
        assert_eq!(encoded["texture"], "ui/frame");
        assert_eq!(encoded["borders"], serde_json::json!([1.0, 2.0, 3.0, 4.0]));
        assert_eq!(serde_json::from_value::<UiImage>(encoded).unwrap(), full);
    }
}
