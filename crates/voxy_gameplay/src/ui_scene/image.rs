//! Raster image attachment and pure sprite geometry for UI elements. Texture
//! keys are logical project asset IDs resolved by each host; geometry stays in
//! viewport-independent logical screen pixels.
//!
//! [`UiImage::mode`] selects the Unity-UGUI-like draw mode: `Simple` stretches
//! the UV rectangle, `Sliced` draws the legacy 9-slice, `Tiled` repeats the UV
//! rectangle without stretching, and `Filled` clips it to a horizontal,
//! vertical or radial progress amount. `Auto` (the serde default) preserves
//! the legacy rule: zero borders stretch, non-zero borders slice.
//!
//! [`UiImage::aspect_fit`] optionally fits the source aspect (Unity
//! `AspectRatioFitter`-like `fit_inside`, `fit_outside`, `fit_horizontally`,
//! `fit_vertically` or `stretch`) before that mode geometry. The legacy
//! [`UiImage::preserve_aspect`] flag maps to `fit_inside` when `aspect_fit` is
//! absent; an explicit `aspect_fit` always wins.
#![expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde skip_serializing_if predicates require a reference argument"
)]
use serde::{Deserialize, Serialize};

mod fill;
mod tile;

/// Codec/schema name for a raster image attached to an existing `UiElement`.
#[allow(dead_code)]
pub const UI_IMAGE_SCHEMA: &str = "game.ui-image.v1";
/// Maximum UTF-8 byte length of one authored UI image texture key.
pub const MAX_UI_IMAGE_TEXTURE_KEY_BYTES: usize = crate::MAX_DECAL_TEXTURE_KEY_BYTES;
/// Maximum authored 9-slice border width, in logical target pixels.
pub const MAX_UI_IMAGE_BORDER: f32 = 16384.0;
/// Hard upper bound on patches emitted for one image (including clipped
/// radial-fill bands and budget-limited tiled grids).
pub const MAX_UI_IMAGE_PATCHES: usize = 512;
/// Smallest accepted logical-pixel tile pitch for [`UiImage::tile_size`].
pub const MIN_UI_IMAGE_TILE: f32 = 1.0;
/// Largest accepted logical-pixel tile pitch for [`UiImage::tile_size`].
pub const MAX_UI_IMAGE_TILE: f32 = 16384.0;
/// Largest accepted sprite pixel dimension for [`UiImage::source_size`].
pub const MAX_UI_IMAGE_SOURCE_DIMENSION: f32 = 16384.0;
/// Smallest accepted direct [`UiImage::aspect_ratio`]: the narrowest aspect
/// expressible by a valid `source_size`.
pub const MIN_UI_IMAGE_ASPECT_RATIO: f32 = 1.0 / MAX_UI_IMAGE_SOURCE_DIMENSION;
/// Largest accepted direct [`UiImage::aspect_ratio`].
pub const MAX_UI_IMAGE_ASPECT_RATIO: f32 = MAX_UI_IMAGE_SOURCE_DIMENSION;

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
fn default_true() -> bool {
    true
}
fn default_one() -> f32 {
    1.0
}
fn mode_is_default(value: &UiImageMode) -> bool {
    *value == UiImageMode::Auto
}
fn fill_method_is_default(value: &UiImageFillMethod) -> bool {
    *value == UiImageFillMethod::Horizontal
}
fn is_false(value: &bool) -> bool {
    !*value
}
fn is_true(value: &bool) -> bool {
    *value
}
fn is_one(value: &f32) -> bool {
    *value == 1.0
}
fn is_zero_u8(value: &u8) -> bool {
    *value == 0
}

/// How a [`UiImage`] fills its target rectangle.
///
/// `Auto` is the backward-compatible default: a descriptor without an explicit
/// mode behaves exactly as before (zero `borders` stretch, non-zero borders
/// slice). `Simple` always stretches the whole UV rectangle and ignores
/// `borders` and `fill_center`. `Tiled` also ignores `borders` and repeats
/// the whole UV rectangle.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiImageMode {
    #[default]
    Auto,
    Simple,
    Sliced,
    Tiled,
    Filled,
}

/// Cut shape used when [`UiImageMode::Filled`] is selected; mirrors Unity's
/// `Image.FillMethod`.
///
/// `fill_origin` is interpreted per method (see field docs on
/// [`UiImage::fill_origin`]); `fill_clockwise` only affects the radial
/// methods. Radial fills are emitted as bounded horizontal quad bands whose
/// extents are exact at each band's center line, approximating the sweep with
/// axis-aligned [`UiImagePatch`] rectangles.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiImageFillMethod {
    #[default]
    Horizontal,
    Vertical,
    #[serde(alias = "radial_90", alias = "Radial90")]
    Radial90,
    #[serde(alias = "radial_180", alias = "Radial180")]
    Radial180,
    #[serde(alias = "radial_360", alias = "Radial360")]
    Radial360,
}

/// How the source aspect ratio is fitted into the target rectangle, mirroring
/// Unity's `AspectRatioFitter.AspectMode` (without a `None` variant: absence of
/// a fit mode is [`UiImage::aspect_fit`] = `None` and keeps the legacy stretch
/// geometry).
///
/// The source aspect is `source_size` when given, otherwise the direct
/// `aspect_ratio` when given, otherwise the UV-span aspect
/// (`(uv_max.x - uv_min.x) / (uv_max.y - uv_min.y)`), matching the legacy
/// `preserve_aspect` fallback. A fitted rectangle is computed before the
/// [`UiImageMode`] geometry, so fit modes compose with `Simple`, `Sliced`,
/// `Tiled` and `Filled` exactly like legacy `preserve_aspect` does.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiImageAspectFit {
    /// Scale uniformly to fit completely inside the target rectangle, centered
    /// on both axes. This is the legacy `preserve_aspect` geometry.
    #[default]
    FitInside,
    /// Scale uniformly to cover the whole target rectangle, centered on both
    /// axes, and crop the overflow to the target rectangle and caller clip.
    /// Visible patches never leave the target rectangle.
    FitOutside,
    /// Match the target width, scale the height to the source aspect and
    /// center vertically. The height may exceed the target; the caller clip
    /// bounds what is drawn (snapshot clips always include the element rect).
    FitHorizontally,
    /// Match the target height, scale the width to the source aspect and
    /// center horizontally. The width may exceed the target; the caller clip
    /// bounds what is drawn.
    FitVertically,
    /// Ignore the source aspect and stretch the image to the full target
    /// rectangle (the same geometry as no fit mode).
    Stretch,
}

/// Stride-style raster image drawn inside a [`super::UiElement`] rectangle.
///
/// `borders` is `[left, top, right, bottom]` in logical target pixels; all
/// zeros stretch the whole UV rectangle. In `Sliced` mode each border is
/// clamped to half of the target rectangle, and the same target fraction
/// selects the corresponding UV split so corners stay fixed while the center
/// stretches. `pixels_per_unit_multiplier` divides the effective border width
/// (higher values shrink the border, as in Unity). `fill_center = false`
/// omits the center cell of a sliced image with borders. The element's color
/// rectangle remains underneath the image and its text labels above it.
///
/// A same-owner `UiSpriteImage` materializes a snapshot copy of this
/// descriptor from a named [`super::UiSpriteElement`] during extraction: the
/// sprite supplies `texture`, `uv_min`, `uv_max`, `borders` and `source_size`
/// while the authored presentation fields (for example `tint`, `mode` and the
/// fill/tile options) are kept. An authored `UiImage` is therefore optional
/// when a sprite image is present.
///
/// All new fields have serde defaults and are omitted when serializing their
/// defaults, so legacy descriptors without them parse, serialize and render
/// bit-identically.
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
    /// Draw mode; `Auto` keeps the legacy border-driven stretch/slice rule.
    #[serde(default, skip_serializing_if = "mode_is_default")]
    pub mode: UiImageMode,
    /// Scale the drawn rectangle uniformly inside the target rectangle,
    /// centered on both axes, as [`UiImageAspectFit::FitInside`]. The source
    /// aspect is `source_size` when given, otherwise `aspect_ratio` when
    /// given, otherwise the UV-span aspect (`(uv_max.x - uv_min.x) /
    /// (uv_max.y - uv_min.y)`). Applies before the mode geometry (including
    /// `Filled`). Explicit [`UiImage::aspect_fit`] takes precedence; this
    /// legacy flag only selects `FitInside` when `aspect_fit` is `None`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub preserve_aspect: bool,
    /// Optional aspect-fit mode (Unity `AspectRatioFitter`-like) applied before
    /// the mode geometry. Takes precedence over `preserve_aspect`:
    /// `Some(Stretch)` explicitly disables legacy aspect preservation, while
    /// `preserve_aspect: true` with `aspect_fit: None` maps to
    /// [`UiImageAspectFit::FitInside`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aspect_fit: Option<UiImageAspectFit>,
    /// Optional direct width/height aspect ratio used by the aspect-fit modes
    /// when `source_size` is absent (a Unity `AspectRatioFitter.aspectRatio`).
    /// Must be finite and within `MIN_UI_IMAGE_ASPECT_RATIO..=
    /// MAX_UI_IMAGE_ASPECT_RATIO`. `source_size` takes precedence when both
    /// are present; otherwise the UV-span aspect is used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aspect_ratio: Option<f32>,
    /// Divides the 9-slice borders (`borders / multiplier`) and the tile pitch
    /// derived from `source_size`; must be finite and greater than zero.
    #[serde(default = "default_one", skip_serializing_if = "is_one")]
    pub pixels_per_unit_multiplier: f32,
    /// Whether `Sliced` renders its center cell (ignored without borders and
    /// by the other modes).
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub fill_center: bool,
    /// Fill shape for [`UiImageMode::Filled`].
    #[serde(default, skip_serializing_if = "fill_method_is_default")]
    pub fill_method: UiImageFillMethod,
    /// Fill origin, interpreted per `fill_method`: Horizontal 0 = Left,
    /// 1 = Right; Vertical 0 = Bottom, 1 = Top; Radial90 0 = bottom-left,
    /// 1 = top-left, 2 = top-right, 3 = bottom-right; Radial180 0 = Bottom,
    /// 1 = Left, 2 = Top, 3 = Right; Radial360 0 = Bottom, 1 = Right,
    /// 2 = Top, 3 = Left.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub fill_origin: u8,
    /// Filled fraction in `0.0..=1.0`; zero emits no patches and one emits the
    /// full rectangle.
    #[serde(default = "default_one", skip_serializing_if = "is_one")]
    pub fill_amount: f32,
    /// Radial sweep direction: `true` is clockwise on screen (decreasing
    /// angle); ignored by Horizontal/Vertical fills.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub fill_clockwise: bool,
    /// Optional logical-pixel size of one repeated Tiled tile (full UV
    /// rectangle per tile). When absent, `source_size / multiplier` is used;
    /// when that is also absent a single tile spans the drawing rectangle
    /// (stretch). The final partial row/column is clipped with proportional
    /// UVs, and a grid over [`MAX_UI_IMAGE_PATCHES`] enlarges its tile pitch
    /// to stay inside the budget.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tile_size: Option<[f32; 2]>,
    /// Optional source sprite pixel dimensions. Used for `preserve_aspect`
    /// (fallback: UV-span aspect) and for `Tiled` tile sizing when
    /// `tile_size` is absent (one source pixel maps to one logical pixel /
    /// multiplier).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_size: Option<[f32; 2]>,
}

impl Default for UiImage {
    fn default() -> Self {
        Self {
            texture: String::new(),
            uv_min: default_uv_min(),
            uv_max: default_uv_max(),
            borders: default_borders(),
            tint: default_tint(),
            mode: UiImageMode::Auto,
            preserve_aspect: false,
            aspect_fit: None,
            aspect_ratio: None,
            pixels_per_unit_multiplier: 1.0,
            fill_center: true,
            fill_method: UiImageFillMethod::Horizontal,
            fill_origin: 0,
            fill_amount: 1.0,
            fill_clockwise: true,
            tile_size: None,
            source_size: None,
        }
    }
}

/// One visible destination rectangle and its cropped normalized UVs.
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
    /// The concrete draw mode: `Auto` resolves to `Sliced` for non-zero
    /// borders and `Simple` otherwise; every other mode is returned unchanged.
    #[must_use]
    pub fn resolved_mode(&self) -> UiImageMode {
        match self.mode {
            UiImageMode::Auto => {
                if self.borders.iter().any(|border| *border > 0.0) {
                    UiImageMode::Sliced
                } else {
                    UiImageMode::Simple
                }
            }
            mode => mode,
        }
    }

    /// Concrete aspect-fit mode: explicit `aspect_fit` wins, legacy
    /// `preserve_aspect` maps to [`UiImageAspectFit::FitInside`], otherwise
    /// `None` (no aspect geometry; the legacy default).
    #[must_use]
    pub fn resolved_aspect_fit(&self) -> Option<UiImageAspectFit> {
        self.aspect_fit
            .or(self.preserve_aspect.then_some(UiImageAspectFit::FitInside))
    }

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
        let multiplier_valid =
            self.pixels_per_unit_multiplier.is_finite() && self.pixels_per_unit_multiplier > 0.0;
        let fill_amount_valid =
            self.fill_amount.is_finite() && (0.0..=1.0).contains(&self.fill_amount);
        let aspect_ratio_valid = self.aspect_ratio.is_none_or(|ratio| {
            ratio.is_finite()
                && (MIN_UI_IMAGE_ASPECT_RATIO..=MAX_UI_IMAGE_ASPECT_RATIO).contains(&ratio)
        });
        let fill_origin_valid = match self.fill_method {
            UiImageFillMethod::Horizontal | UiImageFillMethod::Vertical => self.fill_origin <= 1,
            UiImageFillMethod::Radial90
            | UiImageFillMethod::Radial180
            | UiImageFillMethod::Radial360 => self.fill_origin <= 3,
        };
        let pair_in_range = |pair: Option<[f32; 2]>, min: f32, max: f32| -> bool {
            match pair {
                None => true,
                Some([x, y]) => {
                    x.is_finite()
                        && y.is_finite()
                        && (min..=max).contains(&x)
                        && (min..=max).contains(&y)
                }
            }
        };
        texture_valid
            && uv_finite_and_normalized
            && uv_ordered
            && borders_valid
            && tint_valid
            && multiplier_valid
            && fill_amount_valid
            && aspect_ratio_valid
            && fill_origin_valid
            && pair_in_range(self.tile_size, MIN_UI_IMAGE_TILE, MAX_UI_IMAGE_TILE)
            && pair_in_range(self.source_size, 1.0, MAX_UI_IMAGE_SOURCE_DIMENSION)
    }

    /// Clip the mode-appropriate patches of this image to `clip` in logical
    /// pixels.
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
    center: bool,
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
    let mut push = |start: f32, end: f32, offset: f32, len: f32, center: bool| {
        if len > 0.0 {
            segments.push(AxisSegment {
                pos: origin + offset,
                len,
                uv0: uv0 + range * start,
                uv1: uv0 + range * end,
                center,
            });
        }
    };
    push(0.0, f0, 0.0, lead, false);
    push(f0, f1, lead, middle, true);
    push(f1, 1.0, lead + middle, trail, false);
    segments
}

/// Compose clipped patches for `image` in `rect` using its mode.
///
/// `rect` and `clip` are `[x, y, width, height]` logical screen rectangles.
/// Patches outside `clip` are omitted and partially visible patches have their
/// destination rectangle intersected and their UV rectangle cropped
/// proportionally to the visible portion. Invalid descriptors or degenerate
/// rectangles yield an empty list. No image emits more than
/// [`MAX_UI_IMAGE_PATCHES`] patches.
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
    let mut clip = clip;
    let draw = match image.resolved_aspect_fit() {
        None | Some(UiImageAspectFit::Stretch) => rect,
        Some(fit) => {
            let Some(fitted) = aspect_fitted_rect(image, rect, fit) else {
                return Vec::new();
            };
            if fit == UiImageAspectFit::FitOutside {
                // Cover geometry overflows the target. Keep every visible
                // patch inside the target rectangle even when the caller clip
                // is larger than the element.
                let x0 = clip[0].max(rx);
                let y0 = clip[1].max(ry);
                let x1 = (clip[0] + clip[2]).min(rx + rw);
                let y1 = (clip[1] + clip[3]).min(ry + rh);
                if x1 <= x0 || y1 <= y0 {
                    return Vec::new();
                }
                clip = [x0, y0, x1 - x0, y1 - y0];
            }
            fitted
        }
    };
    match image.resolved_mode() {
        UiImageMode::Simple => sliced_patches(image, draw, clip, [0.0; 4], true),
        UiImageMode::Sliced => {
            let multiplier = image.pixels_per_unit_multiplier;
            let borders = [
                image.borders[0] / multiplier,
                image.borders[1] / multiplier,
                image.borders[2] / multiplier,
                image.borders[3] / multiplier,
            ];
            // Unity's Sliced mode without borders behaves like Simple and
            // ignores fillCenter.
            let has_border = borders.iter().any(|border| *border > 0.0);
            sliced_patches(
                image,
                draw,
                clip,
                borders,
                if has_border { image.fill_center } else { true },
            )
        }
        UiImageMode::Tiled => tile::tiled_patches(image, draw, clip),
        UiImageMode::Filled => fill::filled_patches(image, draw, clip),
        UiImageMode::Auto => unreachable!("resolved_mode never returns Auto"),
    }
}

/// Fit `rect` around the source aspect for `fit`, centered on both axes.
///
/// `FitInside` reproduces the legacy `preserve_aspect` computation
/// bit-for-bit (including the final clamp to `rect`). `FitOutside`,
/// `FitHorizontally` and `FitVertically` may exceed `rect`; the caller's clip
/// (and, for `FitOutside`, the target-rectangle intersection) bounds them.
fn aspect_fitted_rect(image: &UiImage, rect: [f32; 4], fit: UiImageAspectFit) -> Option<[f32; 4]> {
    let [rx, ry, rw, rh] = rect;
    if fit == UiImageAspectFit::Stretch {
        return Some(rect);
    }
    // `source_size` is the pixel geometry; `aspect_ratio` is the direct
    // AspectRatioFitter-style fallback when no source pixels are known.
    let aspect = match image.source_size {
        Some([width, height]) => f64::from(width) / f64::from(height),
        None => match image.aspect_ratio {
            Some(ratio) => f64::from(ratio),
            None => {
                f64::from(image.uv_max[0] - image.uv_min[0])
                    / f64::from(image.uv_max[1] - image.uv_min[1])
            }
        },
    };
    let rect_ratio = f64::from(rw) / f64::from(rh);
    let (width, height) = match fit {
        UiImageAspectFit::FitInside => {
            if aspect > rect_ratio {
                (f64::from(rw), f64::from(rw) / aspect)
            } else {
                (f64::from(rh) * aspect, f64::from(rh))
            }
        }
        UiImageAspectFit::FitOutside => {
            if aspect > rect_ratio {
                (f64::from(rh) * aspect, f64::from(rh))
            } else {
                (f64::from(rw), f64::from(rw) / aspect)
            }
        }
        UiImageAspectFit::FitHorizontally => (f64::from(rw), f64::from(rw) / aspect),
        UiImageAspectFit::FitVertically => (f64::from(rh) * aspect, f64::from(rh)),
        UiImageAspectFit::Stretch => (f64::from(rw), f64::from(rh)),
    };
    // Keep the legacy FitInside clamp (and rounding guard) exactly.
    let (width, height) = if fit == UiImageAspectFit::FitInside {
        ((width as f32).min(rw), (height as f32).min(rh))
    } else {
        (width as f32, height as f32)
    };
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return None;
    }
    let x = rx + (rw - width) * 0.5;
    let y = ry + (rh - height) * 0.5;
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    Some([x, y, width, height])
}

/// Clamp a candidate destination rectangle to `clip`, crop its UV rectangle
/// proportionally and append it while the per-image patch budget allows.
pub(super) fn push_clipped_patch(
    out: &mut Vec<UiImagePatch>,
    dest: [f32; 4],
    uv_min: [f32; 2],
    uv_max: [f32; 2],
    clip: [f32; 4],
) {
    if out.len() >= MAX_UI_IMAGE_PATCHES {
        return;
    }
    let [dx, dy, dw, dh] = dest;
    if !dx.is_finite()
        || !dy.is_finite()
        || !dw.is_finite()
        || !dh.is_finite()
        || dw <= 0.0
        || dh <= 0.0
        || !(dx + dw).is_finite()
        || !(dy + dh).is_finite()
        || uv_min
            .iter()
            .chain(uv_max.iter())
            .any(|value| !value.is_finite())
    {
        return;
    }
    let x0 = dx.max(clip[0]);
    let y0 = dy.max(clip[1]);
    let x1 = (dx + dw).min(clip[0] + clip[2]);
    let y1 = (dy + dh).min(clip[1] + clip[3]);
    if !(x1 > x0 && y1 > y0) {
        return;
    }
    let fx0 = ((x0 - dx) / dw).clamp(0.0, 1.0);
    let fx1 = ((x1 - dx) / dw).clamp(fx0, 1.0);
    let fy0 = ((y0 - dy) / dh).clamp(0.0, 1.0);
    let fy1 = ((y1 - dy) / dh).clamp(fy0, 1.0);
    let u0 = (uv_min[0] + (uv_max[0] - uv_min[0]) * fx0).clamp(0.0, 1.0);
    let u1 = (uv_min[0] + (uv_max[0] - uv_min[0]) * fx1).clamp(0.0, 1.0);
    let v0 = (uv_min[1] + (uv_max[1] - uv_min[1]) * fy0).clamp(0.0, 1.0);
    let v1 = (uv_min[1] + (uv_max[1] - uv_min[1]) * fy1).clamp(0.0, 1.0);
    if !(u1 > u0 && v1 > v0) {
        return;
    }
    out.push(UiImagePatch {
        rect: [x0, y0, x1 - x0, y1 - y0],
        uv_min: [u0, v0],
        uv_max: [u1, v1],
    });
}

/// Legacy 9-slice / stretch geometry shared by `Simple`, `Sliced` and `Auto`.
fn sliced_patches(
    image: &UiImage,
    rect: [f32; 4],
    clip: [f32; 4],
    borders: [f32; 4],
    fill_center: bool,
) -> Vec<UiImagePatch> {
    let [rx, ry, rw, rh] = rect;
    let [cx, cy, cw, ch] = clip;
    let columns = axis_segments(
        rx,
        rw,
        borders[0],
        borders[2],
        image.uv_min[0],
        image.uv_max[0],
    );
    let rows = axis_segments(
        ry,
        rh,
        borders[1],
        borders[3],
        image.uv_min[1],
        image.uv_max[1],
    );
    let mut patches = Vec::with_capacity(columns.len() * rows.len());
    for row in &rows {
        for column in &columns {
            if !fill_center && column.center && row.center {
                continue;
            }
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
            ..Default::default()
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
                ..Default::default()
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
            ..Default::default()
        };
        let encoded = serde_json::to_value(&full).unwrap();
        assert_eq!(encoded["texture"], "ui/frame");
        assert_eq!(encoded["borders"], serde_json::json!([1.0, 2.0, 3.0, 4.0]));
        assert_eq!(serde_json::from_value::<UiImage>(encoded).unwrap(), full);
    }

    fn filled(method: UiImageFillMethod, amount: f32) -> UiImage {
        let mut img = image([0.0; 4]);
        img.mode = UiImageMode::Filled;
        img.fill_method = method;
        img.fill_amount = amount;
        img
    }

    fn total_area(patches: &[UiImagePatch]) -> f32 {
        patches
            .iter()
            .map(|patch| patch.rect[2] * patch.rect[3])
            .sum()
    }

    fn assert_patches_valid(patches: &[UiImagePatch]) {
        assert!(patches.len() <= MAX_UI_IMAGE_PATCHES);
        for patch in patches {
            assert!(
                patch.rect.iter().all(|value| value.is_finite()),
                "{patch:?}"
            );
            assert!(patch.rect[2] > 0.0 && patch.rect[3] > 0.0, "{patch:?}");
            for uv in [patch.uv_min, patch.uv_max] {
                assert!(
                    uv.iter()
                        .all(|value| value.is_finite() && (0.0..=1.0).contains(value)),
                    "{patch:?}"
                );
            }
            assert!(
                patch.uv_min[0] < patch.uv_max[0] && patch.uv_min[1] < patch.uv_max[1],
                "{patch:?}"
            );
        }
    }

    #[test]
    fn auto_mode_matches_explicit_legacy_modes_bit_for_bit() {
        let mut stretch = image([0.0; 4]);
        stretch.uv_min = [0.2, 0.1];
        stretch.uv_max = [0.8, 0.9];
        let rect = [10.0, 20.0, 90.0, 50.0];
        let clip = [13.0, 22.0, 50.0, 30.0];
        let mut simple = stretch.clone();
        simple.mode = UiImageMode::Simple;
        assert_eq!(stretch.resolved_mode(), UiImageMode::Simple);
        assert_eq!(simple.resolved_mode(), UiImageMode::Simple);
        assert_eq!(stretch.patches(rect, clip), simple.patches(rect, clip));

        let sliced = image([9.0, 5.0, 18.0, 10.0]);
        let mut explicit = sliced.clone();
        explicit.mode = UiImageMode::Sliced;
        assert_eq!(sliced.resolved_mode(), UiImageMode::Sliced);
        assert_eq!(sliced.patches(rect, clip), explicit.patches(rect, clip));

        let mut tiled = stretch.clone();
        tiled.mode = UiImageMode::Tiled;
        assert_eq!(tiled.resolved_mode(), UiImageMode::Tiled);
        let mut filled = stretch.clone();
        filled.mode = UiImageMode::Filled;
        assert_eq!(filled.resolved_mode(), UiImageMode::Filled);
    }

    #[test]
    fn simple_mode_ignores_borders_and_crops_uv_when_clipped() {
        let mut img = image([10.0; 4]);
        img.mode = UiImageMode::Simple;
        img.uv_min = [0.2, 0.1];
        img.uv_max = [0.8, 0.9];
        let rect = [0.0, 0.0, 100.0, 50.0];
        let patches = img.patches(rect, rect);
        assert_eq!(patches.len(), 1);
        assert_rect(patches[0].rect, rect);
        assert_uv(patches[0].uv_min, [0.2, 0.1]);
        assert_uv(patches[0].uv_max, [0.8, 0.9]);

        let clipped = img.patches(rect, [20.0, 0.0, 50.0, 50.0]);
        assert_eq!(clipped.len(), 1);
        assert_rect(clipped[0].rect, [20.0, 0.0, 50.0, 50.0]);
        assert_uv(clipped[0].uv_min, [0.32, 0.1]);
        assert_uv(clipped[0].uv_max, [0.62, 0.9]);
    }

    #[test]
    fn sliced_multiplier_scales_borders_and_fill_center_drops_the_middle() {
        let mut img = image([10.0, 20.0, 30.0, 40.0]);
        img.mode = UiImageMode::Sliced;
        img.pixels_per_unit_multiplier = 2.0;
        let rect = [0.0, 0.0, 200.0, 100.0];
        let patches = img.patches(rect, rect);
        assert_eq!(patches.len(), 9);
        assert_rect(patches[0].rect, [0.0, 0.0, 5.0, 10.0]);
        assert_uv(patches[0].uv_max, [0.025, 0.1]);
        assert_rect(patches[1].rect, [5.0, 0.0, 180.0, 10.0]);
        assert_uv(patches[1].uv_min, [0.025, 0.0]);
        assert_uv(patches[1].uv_max, [0.925, 0.1]);
        assert_rect(patches[2].rect, [185.0, 0.0, 15.0, 10.0]);
        assert_uv(patches[2].uv_min, [0.925, 0.0]);
        assert_rect(patches[4].rect, [5.0, 10.0, 180.0, 70.0]);
        assert_rect(patches[8].rect, [185.0, 80.0, 15.0, 20.0]);

        let mut unscaled = img.clone();
        unscaled.pixels_per_unit_multiplier = 1.0;
        let legacy = unscaled.patches(rect, rect);
        assert_eq!(legacy.len(), 9);
        assert_rect(legacy[0].rect, [0.0, 0.0, 10.0, 20.0]);
        assert_rect(legacy[4].rect, [10.0, 20.0, 160.0, 40.0]);

        let mut cut = image([10.0; 4]);
        cut.fill_center = false;
        let patches = cut.patches([0.0, 0.0, 100.0, 100.0], [0.0, 0.0, 100.0, 100.0]);
        assert_eq!(patches.len(), 8);
        assert_patches_valid(&patches);
        close(total_area(&patches), 3600.0);
        for patch in &patches {
            let [x, y, w, h] = patch.rect;
            assert!(!(x <= 50.0 && 50.0 <= x + w && y <= 50.0 && 50.0 <= y + h));
        }
        // Unity's Sliced mode without borders behaves like Simple and ignores
        // fillCenter.
        let mut borderless = image([0.0; 4]);
        borderless.mode = UiImageMode::Sliced;
        borderless.fill_center = false;
        assert_eq!(
            borderless
                .patches([0.0, 0.0, 100.0, 100.0], [0.0, 0.0, 100.0, 100.0])
                .len(),
            1
        );
    }

    #[test]
    fn tiled_repeats_uv_with_partial_edges_and_area_preserving_pitch() {
        let mut img = image([0.0; 4]);
        img.mode = UiImageMode::Tiled;
        img.tile_size = Some([30.0, 20.0]);
        let rect = [10.0, 20.0, 100.0, 50.0];
        let patches = img.patches(rect, [0.0, 0.0, 200.0, 200.0]);
        assert_eq!(patches.len(), 12);
        assert_patches_valid(&patches);
        assert_rect(patches[0].rect, [10.0, 20.0, 30.0, 20.0]);
        assert_uv(patches[0].uv_min, [0.0, 0.0]);
        assert_uv(patches[0].uv_max, [1.0, 1.0]);
        assert_rect(patches[3].rect, [100.0, 20.0, 10.0, 20.0]);
        assert_uv(patches[3].uv_max, [1.0 / 3.0, 1.0]);
        assert_rect(patches[11].rect, [100.0, 60.0, 10.0, 10.0]);
        assert_uv(patches[11].uv_max, [1.0 / 3.0, 0.5]);
        close(total_area(&patches), 5000.0);
        for patch in &patches {
            close(patch.rect[2] / (patch.uv_max[0] - patch.uv_min[0]), 30.0);
            close(patch.rect[3] / (patch.uv_max[1] - patch.uv_min[1]), 20.0);
        }
    }

    #[test]
    fn tiled_respects_clip_and_uses_the_authored_uv_subrectangle() {
        let mut img = image([0.0; 4]);
        img.mode = UiImageMode::Tiled;
        img.tile_size = Some([30.0, 30.0]);
        img.uv_min = [0.2, 0.4];
        img.uv_max = [0.8, 0.9];
        let patches = img.patches([0.0, 0.0, 100.0, 100.0], [15.0, 0.0, 50.0, 100.0]);
        assert_eq!(patches.len(), 12);
        assert_patches_valid(&patches);
        assert_rect(patches[0].rect, [15.0, 0.0, 15.0, 30.0]);
        assert_uv(patches[0].uv_min, [0.5, 0.4]);
        assert_uv(patches[0].uv_max, [0.8, 0.9]);
        let right_edge = patches
            .iter()
            .find(|patch| (patch.rect[0] - 60.0).abs() < 1e-3 && (patch.rect[1] - 0.0).abs() < 1e-3)
            .expect("right clipped tile");
        assert_rect(right_edge.rect, [60.0, 0.0, 5.0, 30.0]);
        assert_uv(right_edge.uv_min, [0.2, 0.4]);
        assert_uv(right_edge.uv_max, [0.3, 0.9]);
        for patch in &patches {
            assert!(patch.rect[0] >= 15.0 - 1e-4);
            assert!(patch.rect[0] + patch.rect[2] <= 65.0 + 1e-4);
        }
        close(total_area(&patches), 5000.0);
    }

    #[test]
    fn tiled_fallback_and_oversized_tiles_do_not_stretch_and_borders_are_ignored() {
        let mut plain = image([0.0; 4]);
        plain.mode = UiImageMode::Tiled;
        plain.uv_min = [0.1, 0.2];
        plain.uv_max = [0.9, 0.8];
        let rect = [10.0, 20.0, 100.0, 50.0];
        let clip = [0.0, 0.0, 200.0, 200.0];
        let patches = plain.patches(rect, clip);
        assert_eq!(patches.len(), 1);
        assert_rect(patches[0].rect, rect);
        assert_uv(patches[0].uv_min, [0.1, 0.2]);
        assert_uv(patches[0].uv_max, [0.9, 0.8]);

        let mut bordered = image([10.0; 4]);
        bordered.mode = UiImageMode::Tiled;
        bordered.uv_min = [0.1, 0.2];
        bordered.uv_max = [0.9, 0.8];
        let fallback = bordered.patches(rect, clip);
        assert_eq!(fallback.len(), 1);
        assert_rect(fallback[0].rect, rect);
        let mut no_center = bordered.clone();
        no_center.fill_center = false;
        assert_eq!(no_center.patches(rect, clip), fallback);

        let mut large = image([0.0; 4]);
        large.mode = UiImageMode::Tiled;
        large.tile_size = Some([200.0, 200.0]);
        let patches = large.patches(rect, clip);
        assert_eq!(patches.len(), 1);
        assert_rect(patches[0].rect, rect);
        assert_uv(patches[0].uv_min, [0.0, 0.0]);
        assert_uv(patches[0].uv_max, [0.5, 0.25]);
    }

    #[test]
    fn tiled_source_size_multiplier_and_patch_budget_are_bounded() {
        let mut img = image([0.0; 4]);
        img.mode = UiImageMode::Tiled;
        img.source_size = Some([25.0, 20.0]);
        let rect = [0.0, 0.0, 100.0, 50.0];
        let patches = img.patches(rect, rect);
        assert_eq!(patches.len(), 12);
        assert_rect(patches[0].rect, [0.0, 0.0, 25.0, 20.0]);
        assert_rect(patches[8].rect, [0.0, 40.0, 25.0, 10.0]);
        assert_uv(patches[8].uv_max, [1.0, 0.5]);
        img.pixels_per_unit_multiplier = 2.0;
        let patches = img.patches(rect, rect);
        assert_eq!(patches.len(), 40);
        assert_rect(patches[0].rect, [0.0, 0.0, 12.5, 10.0]);
        close(total_area(&patches), 5000.0);

        let mut dense = image([0.0; 4]);
        dense.mode = UiImageMode::Tiled;
        dense.tile_size = Some([1.0, 1.0]);
        let big = [0.0, 0.0, 1000.0, 1000.0];
        let patches = dense.patches(big, big);
        assert!(patches.len() > 400);
        assert!(patches.len() <= MAX_UI_IMAGE_PATCHES);
        assert_patches_valid(&patches);
        // f32 area summation over ~500 cells has a few units of rounding.
        assert!((total_area(&patches) - 1_000_000.0).abs() < 100.0);
        for patch in &patches {
            close(patch.uv_min[0], 0.0);
            close(patch.uv_min[1], 0.0);
            close(patch.uv_max[0], 1.0);
            close(patch.uv_max[1], 1.0);
        }
        assert_eq!(patches, dense.patches(big, big));

        let huge = [0.0, 0.0, 1.0e30, 1.0e30];
        let patches = dense.patches(huge, huge);
        assert!(!patches.is_empty());
        assert!(patches.len() <= MAX_UI_IMAGE_PATCHES);
        assert_patches_valid(&patches);
        assert_eq!(patches, dense.patches(huge, huge));
    }

    #[test]
    fn preserve_aspect_uses_source_size_or_uv_span_and_stays_clipped() {
        let rect = [0.0, 0.0, 100.0, 100.0];
        let mut img = image([0.0; 4]);
        img.mode = UiImageMode::Simple;
        img.preserve_aspect = true;
        img.source_size = Some([100.0, 50.0]);
        let patches = img.patches(rect, rect);
        assert_eq!(patches.len(), 1);
        assert_rect(patches[0].rect, [0.0, 25.0, 100.0, 50.0]);
        assert_uv(patches[0].uv_min, [0.0, 0.0]);
        assert_uv(patches[0].uv_max, [1.0, 1.0]);
        let clipped = img.patches(rect, [50.0, 0.0, 50.0, 100.0]);
        assert_eq!(clipped.len(), 1);
        assert_rect(clipped[0].rect, [50.0, 25.0, 50.0, 50.0]);
        assert_uv(clipped[0].uv_min, [0.5, 0.0]);
        assert_uv(clipped[0].uv_max, [1.0, 1.0]);

        img.source_size = Some([50.0, 100.0]);
        let patches = img.patches(rect, rect);
        assert_eq!(patches.len(), 1);
        assert_rect(patches[0].rect, [25.0, 0.0, 50.0, 100.0]);

        let mut span = image([0.0; 4]);
        span.mode = UiImageMode::Simple;
        span.preserve_aspect = true;
        span.uv_max = [0.5, 1.0];
        let patches = span.patches(rect, rect);
        assert_eq!(patches.len(), 1);
        assert_rect(patches[0].rect, [25.0, 0.0, 50.0, 100.0]);
        assert_uv(patches[0].uv_max, [0.5, 1.0]);

        let mut off = image([0.0; 4]);
        off.source_size = Some([100.0, 50.0]);
        let patches = off.patches(rect, rect);
        assert_rect(patches[0].rect, rect);

        let mut tiled = image([0.0; 4]);
        tiled.mode = UiImageMode::Tiled;
        tiled.preserve_aspect = true;
        tiled.source_size = Some([100.0, 50.0]);
        tiled.tile_size = Some([20.0, 20.0]);
        let patches = tiled.patches(rect, rect);
        assert_eq!(patches.len(), 15);
        assert_patches_valid(&patches);
        for patch in &patches {
            assert!(patch.rect[1] >= 25.0 - 1e-4);
            assert!(patch.rect[1] + patch.rect[3] <= 75.0 + 1e-4);
        }
        close(total_area(&patches), 5000.0);

        let mut aspect_filled = image([0.0; 4]);
        aspect_filled.mode = UiImageMode::Filled;
        aspect_filled.preserve_aspect = true;
        aspect_filled.source_size = Some([100.0, 50.0]);
        aspect_filled.fill_amount = 0.5;
        let patches = aspect_filled.patches(rect, rect);
        assert_eq!(patches.len(), 1);
        assert_rect(patches[0].rect, [0.0, 25.0, 50.0, 50.0]);
        assert_uv(patches[0].uv_max, [0.5, 1.0]);
    }

    #[test]
    fn horizontal_and_vertical_fill_crop_rect_and_uv_with_origins() {
        let mut img = filled(UiImageFillMethod::Horizontal, 0.25);
        let rect = [10.0, 20.0, 100.0, 50.0];
        let full_clip = [0.0, 0.0, 200.0, 200.0];
        let patches = img.patches(rect, full_clip);
        assert_eq!(patches.len(), 1);
        assert_rect(patches[0].rect, [10.0, 20.0, 25.0, 50.0]);
        assert_uv(patches[0].uv_min, [0.0, 0.0]);
        assert_uv(patches[0].uv_max, [0.25, 1.0]);

        let clipped = img.patches(rect, [0.0, 0.0, 22.0, 100.0]);
        assert_eq!(clipped.len(), 1);
        assert_rect(clipped[0].rect, [10.0, 20.0, 12.0, 50.0]);
        assert_uv(clipped[0].uv_min, [0.0, 0.0]);
        assert_uv(clipped[0].uv_max, [0.12, 1.0]);

        img.fill_origin = 1;
        let patches = img.patches(rect, full_clip);
        assert_eq!(patches.len(), 1);
        assert_rect(patches[0].rect, [85.0, 20.0, 25.0, 50.0]);
        assert_uv(patches[0].uv_min, [0.75, 0.0]);
        assert_uv(patches[0].uv_max, [1.0, 1.0]);

        img.fill_amount = 0.0;
        assert!(img.patches(rect, full_clip).is_empty());
        img.fill_amount = 1.0;
        let patches = img.patches(rect, full_clip);
        assert_eq!(patches.len(), 1);
        assert_rect(patches[0].rect, rect);
        assert_uv(patches[0].uv_min, [0.0, 0.0]);
        assert_uv(patches[0].uv_max, [1.0, 1.0]);

        let mut vertical = filled(UiImageFillMethod::Vertical, 0.25);
        let patches = vertical.patches(rect, full_clip);
        assert_eq!(patches.len(), 1);
        assert_rect(patches[0].rect, [10.0, 57.5, 100.0, 12.5]);
        assert_uv(patches[0].uv_min, [0.0, 0.75]);
        assert_uv(patches[0].uv_max, [1.0, 1.0]);
        vertical.fill_origin = 1;
        let patches = vertical.patches(rect, full_clip);
        assert_rect(patches[0].rect, [10.0, 20.0, 100.0, 12.5]);
        assert_uv(patches[0].uv_min, [0.0, 0.0]);
        assert_uv(patches[0].uv_max, [1.0, 0.25]);

        vertical.fill_amount = 0.5;
        vertical.uv_min = [0.2, 0.1];
        vertical.uv_max = [0.8, 0.9];
        let patches = vertical.patches(rect, full_clip);
        assert_rect(patches[0].rect, [10.0, 20.0, 100.0, 25.0]);
        assert_uv(patches[0].uv_min, [0.2, 0.1]);
        assert_uv(patches[0].uv_max, [0.8, 0.5]);
        let clipped = vertical.patches(rect, [10.0, 30.0, 100.0, 100.0]);
        assert_eq!(clipped.len(), 1);
        assert_rect(clipped[0].rect, [10.0, 30.0, 100.0, 15.0]);
        assert_uv(clipped[0].uv_min, [0.2, 0.26]);
        assert_uv(clipped[0].uv_max, [0.8, 0.5]);
    }

    #[test]
    fn radial_fills_are_valid_bounded_deterministic_and_fully_cover_at_one() {
        let rect = [10.0, 20.0, 100.0, 100.0];
        let clip = [0.0, 0.0, 200.0, 200.0];
        let methods = [
            UiImageFillMethod::Radial90,
            UiImageFillMethod::Radial180,
            UiImageFillMethod::Radial360,
        ];
        for method in methods {
            for origin in 0..4 {
                for clockwise in [true, false] {
                    for amount in [0.1, 0.25, 0.5, 0.75, 0.9] {
                        let mut img = filled(method, amount);
                        img.fill_origin = origin;
                        img.fill_clockwise = clockwise;
                        assert!(img.valid());
                        let patches = img.patches(rect, clip);
                        assert!(!patches.is_empty(), "{method:?} {origin} {clockwise}");
                        assert_patches_valid(&patches);
                        assert!(patches.len() <= MAX_UI_IMAGE_PATCHES);
                        for patch in &patches {
                            assert!(patch.rect[0] >= rect[0] - 1e-4);
                            assert!(patch.rect[1] >= rect[1] - 1e-4);
                            assert!(patch.rect[0] + patch.rect[2] <= rect[0] + rect[2] + 1e-4);
                            assert!(patch.rect[1] + patch.rect[3] <= rect[1] + rect[3] + 1e-4);
                        }
                        let area = total_area(&patches);
                        assert!(area > 10.0 && area < 10_000.0, "{amount} {area}");
                        assert_eq!(patches, img.patches(rect, clip));
                    }
                }
            }
        }
        for method in [
            UiImageFillMethod::Horizontal,
            UiImageFillMethod::Vertical,
            UiImageFillMethod::Radial90,
            UiImageFillMethod::Radial180,
            UiImageFillMethod::Radial360,
        ] {
            let mut img = filled(method, 0.0);
            assert!(img.patches(rect, clip).is_empty());
            img.fill_amount = 1.0;
            let patches = img.patches(rect, clip);
            assert_eq!(patches.len(), 1);
            assert_rect(patches[0].rect, rect);
            assert_uv(patches[0].uv_min, [0.0, 0.0]);
            assert_uv(patches[0].uv_max, [1.0, 1.0]);
        }
    }

    #[test]
    fn radial_origins_and_direction_match_unity_fill_origins() {
        let rect = [0.0, 0.0, 100.0, 100.0];
        let clip = [0.0, 0.0, 100.0, 100.0];
        let mut top = filled(UiImageFillMethod::Radial360, 0.5);
        top.fill_origin = 2;
        top.fill_clockwise = true;
        let patches = top.patches(rect, clip);
        assert_patches_valid(&patches);
        for patch in &patches {
            assert!(patch.rect[0] >= 50.0 - 1e-4, "{patch:?}");
        }
        close(total_area(&patches), 5000.0);

        let mut bottom = filled(UiImageFillMethod::Radial360, 0.5);
        bottom.fill_origin = 0;
        bottom.fill_clockwise = true;
        let patches = bottom.patches(rect, clip);
        for patch in &patches {
            assert!(patch.rect[0] + patch.rect[2] <= 50.0 + 1e-4, "{patch:?}");
        }
        close(total_area(&patches), 5000.0);

        let mut counter = top.clone();
        counter.fill_clockwise = false;
        let patches = counter.patches(rect, clip);
        for patch in &patches {
            assert!(patch.rect[0] + patch.rect[2] <= 50.0 + 1e-4, "{patch:?}");
        }
        close(total_area(&patches), 5000.0);

        let mut left_edge = filled(UiImageFillMethod::Radial180, 0.5);
        left_edge.fill_origin = 1;
        left_edge.fill_clockwise = true;
        let patches = left_edge.patches(rect, clip);
        for patch in &patches {
            assert!(patch.rect[1] + patch.rect[3] <= 50.0 + 1e-4, "{patch:?}");
        }
        close(total_area(&patches), 5000.0);

        let mut corner = filled(UiImageFillMethod::Radial90, 0.5);
        corner.fill_origin = 0;
        corner.fill_clockwise = true;
        let patches = corner.patches(rect, clip);
        close(total_area(&patches), 5000.0);

        let clipped = top.patches(rect, [50.0, 0.0, 50.0, 100.0]);
        assert!(!clipped.is_empty());
        assert_patches_valid(&clipped);
        for patch in &clipped {
            assert!(patch.rect[0] >= 50.0 - 1e-4);
        }
        close(total_area(&clipped), 5000.0);
    }

    #[test]
    fn new_mode_descriptor_fields_are_validated() {
        let base = image([4.0; 4]);
        let mut ok = base.clone();
        ok.mode = UiImageMode::Tiled;
        ok.tile_size = Some([MIN_UI_IMAGE_TILE, MAX_UI_IMAGE_TILE]);
        ok.source_size = Some([1.0, MAX_UI_IMAGE_SOURCE_DIMENSION]);
        ok.preserve_aspect = true;
        ok.pixels_per_unit_multiplier = 0.25;
        ok.fill_amount = 0.0;
        ok.fill_center = false;
        ok.fill_method = UiImageFillMethod::Radial360;
        ok.fill_origin = 3;
        ok.fill_clockwise = false;
        assert!(ok.valid());

        let mut horizontal = base.clone();
        horizontal.fill_origin = 1;
        assert!(horizontal.valid());
        horizontal.fill_origin = 2;
        assert!(!horizontal.valid());
        let mut radial = base.clone();
        radial.fill_method = UiImageFillMethod::Radial90;
        radial.fill_origin = 3;
        assert!(radial.valid());
        radial.fill_origin = 4;
        assert!(!radial.valid());

        for mode in [
            UiImageMode::Auto,
            UiImageMode::Simple,
            UiImageMode::Sliced,
            UiImageMode::Tiled,
            UiImageMode::Filled,
        ] {
            let mut img = base.clone();
            img.mode = mode;
            assert!(img.valid());
        }
        for mutate in [
            (|img: &mut UiImage| img.pixels_per_unit_multiplier = 0.0) as fn(&mut UiImage),
            |img: &mut UiImage| img.pixels_per_unit_multiplier = -1.0,
            |img: &mut UiImage| img.pixels_per_unit_multiplier = f32::NAN,
            |img: &mut UiImage| img.pixels_per_unit_multiplier = f32::INFINITY,
            |img: &mut UiImage| img.fill_amount = -0.01,
            |img: &mut UiImage| img.fill_amount = 1.01,
            |img: &mut UiImage| img.fill_amount = f32::NAN,
            |img: &mut UiImage| img.fill_amount = f32::INFINITY,
            |img: &mut UiImage| img.tile_size = Some([0.0, 10.0]),
            |img: &mut UiImage| img.tile_size = Some([MIN_UI_IMAGE_TILE - 0.5, 10.0]),
            |img: &mut UiImage| img.tile_size = Some([10.0, MAX_UI_IMAGE_TILE + 1.0]),
            |img: &mut UiImage| img.tile_size = Some([f32::NAN, 10.0]),
            |img: &mut UiImage| img.source_size = Some([0.0, 10.0]),
            |img: &mut UiImage| img.source_size = Some([0.5, 10.0]),
            |img: &mut UiImage| img.source_size = Some([10.0, MAX_UI_IMAGE_SOURCE_DIMENSION + 1.0]),
            |img: &mut UiImage| img.source_size = Some([f32::INFINITY, 10.0]),
            |img: &mut UiImage| {
                img.fill_method = UiImageFillMethod::Radial90;
                img.fill_origin = 4;
            },
            |img: &mut UiImage| {
                img.fill_method = UiImageFillMethod::Vertical;
                img.fill_origin = 2;
            },
        ] {
            let mut candidate = base.clone();
            mutate(&mut candidate);
            assert!(!candidate.valid(), "{candidate:?}");
            assert!(
                candidate
                    .patches([0.0, 0.0, 10.0, 10.0], [0.0, 0.0, 10.0, 10.0])
                    .is_empty()
            );
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one legacy serde compatibility matrix covers every UI image field"
    )]
    fn serde_new_modes_default_omit_roundtrip_and_reject_unknown_values() {
        let legacy = serde_json::json!({
            "texture": "ui/frame",
            "borders": [8.0, 8.0, 8.0, 8.0]
        });
        let legacy_image: UiImage = serde_json::from_value(legacy).unwrap();
        assert_eq!(legacy_image.mode, UiImageMode::Auto);
        assert!(!legacy_image.preserve_aspect);
        assert_eq!(legacy_image.pixels_per_unit_multiplier, 1.0);
        assert!(legacy_image.fill_center);
        assert_eq!(legacy_image.fill_method, UiImageFillMethod::Horizontal);
        assert_eq!(legacy_image.fill_origin, 0);
        assert_eq!(legacy_image.fill_amount, 1.0);
        assert!(legacy_image.fill_clockwise);
        assert_eq!(legacy_image.tile_size, None);
        assert_eq!(legacy_image.source_size, None);
        assert_eq!(legacy_image.aspect_fit, None);
        assert_eq!(legacy_image.aspect_ratio, None);

        let encoded = serde_json::to_value(&legacy_image).unwrap();
        for key in [
            "mode",
            "preserve_aspect",
            "aspect_fit",
            "aspect_ratio",
            "pixels_per_unit_multiplier",
            "fill_center",
            "fill_method",
            "fill_origin",
            "fill_amount",
            "fill_clockwise",
            "tile_size",
            "source_size",
        ] {
            assert!(encoded.get(key).is_none(), "{key} should be omitted");
        }

        for (text, mode) in [
            ("auto", UiImageMode::Auto),
            ("simple", UiImageMode::Simple),
            ("sliced", UiImageMode::Sliced),
            ("tiled", UiImageMode::Tiled),
            ("filled", UiImageMode::Filled),
        ] {
            let img: UiImage =
                serde_json::from_value(serde_json::json!({"texture": "t", "mode": text})).unwrap();
            assert_eq!(img.mode, mode);
        }
        for (text, method) in [
            ("horizontal", UiImageFillMethod::Horizontal),
            ("vertical", UiImageFillMethod::Vertical),
            ("radial90", UiImageFillMethod::Radial90),
            ("radial_90", UiImageFillMethod::Radial90),
            ("radial180", UiImageFillMethod::Radial180),
            ("radial360", UiImageFillMethod::Radial360),
        ] {
            let img: UiImage =
                serde_json::from_value(serde_json::json!({"texture": "t", "fill_method": text}))
                    .unwrap();
            assert_eq!(img.fill_method, method);
        }
        assert!(
            serde_json::from_value::<UiImage>(
                serde_json::json!({"texture": "t", "mode": "stretch"})
            )
            .is_err()
        );
        assert!(
            serde_json::from_value::<UiImage>(
                serde_json::json!({"texture": "t", "fill_method": "radial270"})
            )
            .is_err()
        );

        let full = UiImage {
            texture: "ui/frame".into(),
            uv_min: [0.1, 0.2],
            uv_max: [0.9, 0.8],
            borders: [1.0, 2.0, 3.0, 4.0],
            tint: [0.5, 0.25, 0.75, 1.0],
            mode: UiImageMode::Filled,
            preserve_aspect: true,
            aspect_fit: Some(UiImageAspectFit::FitVertically),
            aspect_ratio: Some(1.75),
            pixels_per_unit_multiplier: 2.0,
            fill_center: false,
            fill_method: UiImageFillMethod::Radial180,
            fill_origin: 2,
            fill_amount: 0.25,
            fill_clockwise: false,
            tile_size: Some([32.0, 16.0]),
            source_size: Some([64.0, 32.0]),
        };
        let value = serde_json::to_value(&full).unwrap();
        assert_eq!(value["mode"], "filled");
        assert_eq!(value["preserve_aspect"], true);
        assert_eq!(value["aspect_fit"], "fit_vertically");
        assert_eq!(value["aspect_ratio"], 1.75);
        assert_eq!(value["pixels_per_unit_multiplier"], 2.0);
        assert_eq!(value["fill_center"], false);
        assert_eq!(value["fill_method"], "radial180");
        assert_eq!(value["fill_origin"], 2);
        assert_eq!(value["fill_amount"], 0.25);
        assert_eq!(value["fill_clockwise"], false);
        assert_eq!(value["tile_size"], serde_json::json!([32.0, 16.0]));
        assert_eq!(value["source_size"], serde_json::json!([64.0, 32.0]));
        assert_eq!(serde_json::from_value::<UiImage>(value).unwrap(), full);
    }

    fn aspect_fit_image(fit: UiImageAspectFit, source_size: Option<[f32; 2]>) -> UiImage {
        let mut img = image([0.0; 4]);
        img.mode = UiImageMode::Simple;
        img.aspect_fit = Some(fit);
        img.source_size = source_size;
        img
    }

    #[test]
    fn aspect_fit_modes_use_source_size_and_stay_within_clip() {
        let rect = [0.0, 0.0, 100.0, 100.0];
        let wide = Some([200.0, 100.0]);
        let tall = Some([100.0, 200.0]);
        let cases: &[(
            UiImageAspectFit,
            Option<[f32; 2]>,
            [f32; 4],
            [f32; 2],
            [f32; 2],
        )] = &[
            (
                UiImageAspectFit::FitInside,
                wide,
                [0.0, 25.0, 100.0, 50.0],
                [0.0, 0.0],
                [1.0, 1.0],
            ),
            (
                UiImageAspectFit::FitOutside,
                wide,
                [0.0, 0.0, 100.0, 100.0],
                [0.25, 0.0],
                [0.75, 1.0],
            ),
            (
                UiImageAspectFit::FitHorizontally,
                wide,
                [0.0, 25.0, 100.0, 50.0],
                [0.0, 0.0],
                [1.0, 1.0],
            ),
            (
                UiImageAspectFit::FitVertically,
                wide,
                [0.0, 0.0, 100.0, 100.0],
                [0.25, 0.0],
                [0.75, 1.0],
            ),
            (
                UiImageAspectFit::Stretch,
                wide,
                rect,
                [0.0, 0.0],
                [1.0, 1.0],
            ),
            (
                UiImageAspectFit::FitInside,
                tall,
                [25.0, 0.0, 50.0, 100.0],
                [0.0, 0.0],
                [1.0, 1.0],
            ),
            (
                UiImageAspectFit::FitOutside,
                tall,
                [0.0, 0.0, 100.0, 100.0],
                [0.0, 0.25],
                [1.0, 0.75],
            ),
            (
                UiImageAspectFit::FitHorizontally,
                tall,
                [0.0, 0.0, 100.0, 100.0],
                [0.0, 0.25],
                [1.0, 0.75],
            ),
            (
                UiImageAspectFit::FitVertically,
                tall,
                [25.0, 0.0, 50.0, 100.0],
                [0.0, 0.0],
                [1.0, 1.0],
            ),
            (
                UiImageAspectFit::Stretch,
                tall,
                rect,
                [0.0, 0.0],
                [1.0, 1.0],
            ),
        ];
        for (fit, source_size, expected_rect, uv_min, uv_max) in cases {
            let img = aspect_fit_image(*fit, *source_size);
            assert!(img.valid(), "{fit:?}");
            let patches = img.patches(rect, rect);
            assert_eq!(patches.len(), 1, "{fit:?} {source_size:?}");
            assert_rect(patches[0].rect, *expected_rect);
            assert_uv(patches[0].uv_min, *uv_min);
            assert_uv(patches[0].uv_max, *uv_max);
            assert_patches_valid(&patches);
            for patch in &patches {
                assert!(patch.rect[0] >= rect[0] - 1e-4);
                assert!(patch.rect[1] >= rect[1] - 1e-4);
                assert!(patch.rect[0] + patch.rect[2] <= rect[0] + rect[2] + 1e-4);
                assert!(patch.rect[1] + patch.rect[3] <= rect[1] + rect[3] + 1e-4);
            }
        }
    }

    #[test]
    fn aspect_fit_axis_modes_center_overflow_and_outside_never_leaves_target() {
        let rect = [10.0, 20.0, 100.0, 100.0];
        let clip = [-100.0, -100.0, 400.0, 400.0];
        let tall = [100.0, 200.0];
        let wide = [200.0, 100.0];

        // FitHorizontally matches the target width and centers the scaled
        // height, which may overflow the target when the caller clip allows it.
        let horizontal =
            aspect_fit_image(UiImageAspectFit::FitHorizontally, Some(tall)).patches(rect, clip);
        assert_eq!(horizontal.len(), 1);
        assert_rect(horizontal[0].rect, [10.0, -30.0, 100.0, 200.0]);
        assert_uv(horizontal[0].uv_min, [0.0, 0.0]);
        assert_uv(horizontal[0].uv_max, [1.0, 1.0]);
        let horizontal_wide =
            aspect_fit_image(UiImageAspectFit::FitHorizontally, Some(wide)).patches(rect, clip);
        assert_eq!(horizontal_wide.len(), 1);
        assert_rect(horizontal_wide[0].rect, [10.0, 45.0, 100.0, 50.0]);

        // FitVertically matches the target height and centers the scaled width.
        let vertical =
            aspect_fit_image(UiImageAspectFit::FitVertically, Some(tall)).patches(rect, clip);
        assert_eq!(vertical.len(), 1);
        assert_rect(vertical[0].rect, [35.0, 20.0, 50.0, 100.0]);
        let vertical_wide =
            aspect_fit_image(UiImageAspectFit::FitVertically, Some(wide)).patches(rect, clip);
        assert_eq!(vertical_wide.len(), 1);
        assert_rect(vertical_wide[0].rect, [-40.0, 20.0, 200.0, 100.0]);

        // FitOutside covers the target but is always cropped back to the
        // target rectangle, even when the caller clip is larger.
        let outside =
            aspect_fit_image(UiImageAspectFit::FitOutside, Some(wide)).patches(rect, clip);
        assert_eq!(outside.len(), 1);
        assert_rect(outside[0].rect, rect);
        assert_uv(outside[0].uv_min, [0.25, 0.0]);
        assert_uv(outside[0].uv_max, [0.75, 1.0]);
        let outside_tall =
            aspect_fit_image(UiImageAspectFit::FitOutside, Some(tall)).patches(rect, clip);
        assert_eq!(outside_tall.len(), 1);
        assert_rect(outside_tall[0].rect, rect);
        assert_uv(outside_tall[0].uv_min, [0.0, 0.25]);
        assert_uv(outside_tall[0].uv_max, [1.0, 0.75]);

        // A clip smaller than the target crops the cover geometry proportionally.
        let clipped = aspect_fit_image(UiImageAspectFit::FitOutside, Some(wide))
            .patches(rect, [35.0, 20.0, 50.0, 100.0]);
        assert_eq!(clipped.len(), 1);
        assert_rect(clipped[0].rect, [35.0, 20.0, 50.0, 100.0]);
        assert_uv(clipped[0].uv_min, [0.375, 0.0]);
        assert_uv(clipped[0].uv_max, [0.625, 1.0]);
    }

    #[test]
    fn explicit_aspect_fit_overrides_preserve_aspect_and_matches_legacy_fit_inside() {
        let rect = [10.0, 20.0, 90.0, 50.0];
        let clip = [13.0, 22.0, 50.0, 30.0];
        for source_size in [Some([100.0, 50.0]), Some([50.0, 100.0]), None] {
            let mut legacy = image([0.0; 4]);
            legacy.mode = UiImageMode::Simple;
            legacy.preserve_aspect = true;
            legacy.source_size = source_size;
            assert_eq!(
                legacy.resolved_aspect_fit(),
                Some(UiImageAspectFit::FitInside)
            );
            let mut explicit = legacy.clone();
            explicit.preserve_aspect = false;
            explicit.aspect_fit = Some(UiImageAspectFit::FitInside);
            assert_eq!(
                explicit.resolved_aspect_fit(),
                Some(UiImageAspectFit::FitInside)
            );
            // Legacy `preserve_aspect` and explicit FitInside are bit-identical.
            assert_eq!(legacy.patches(rect, clip), explicit.patches(rect, clip));
            assert_eq!(legacy.patches(rect, rect), explicit.patches(rect, rect));
            assert!(legacy.resolved_aspect_fit().is_some());
        }

        // Explicit Stretch wins over legacy preserve_aspect.
        let mut legacy = image([0.0; 4]);
        legacy.preserve_aspect = true;
        legacy.source_size = Some([100.0, 50.0]);
        let mut stretched = legacy.clone();
        stretched.aspect_fit = Some(UiImageAspectFit::Stretch);
        assert_eq!(
            stretched.resolved_aspect_fit(),
            Some(UiImageAspectFit::Stretch)
        );
        assert_eq!(
            stretched.patches(rect, rect),
            image([0.0; 4]).patches(rect, rect)
        );

        // Any explicit fit mode wins over legacy preserve_aspect.
        let mut covered = legacy;
        covered.aspect_fit = Some(UiImageAspectFit::FitOutside);
        let patches = covered.patches([0.0, 0.0, 100.0, 100.0], [0.0, 0.0, 100.0, 100.0]);
        assert_eq!(patches.len(), 1);
        assert_rect(patches[0].rect, [0.0, 0.0, 100.0, 100.0]);
        assert_uv(patches[0].uv_min, [0.25, 0.0]);
        assert_uv(patches[0].uv_max, [0.75, 1.0]);
        assert_eq!(image([0.0; 4]).resolved_aspect_fit(), None);
    }

    #[test]
    fn aspect_ratio_is_a_direct_fallback_when_source_size_is_absent() {
        let rect = [0.0, 0.0, 100.0, 100.0];
        let mut img = aspect_fit_image(UiImageAspectFit::FitInside, None);
        img.aspect_ratio = Some(2.0);
        let patches = img.patches(rect, rect);
        assert_eq!(patches.len(), 1);
        assert_rect(patches[0].rect, [0.0, 25.0, 100.0, 50.0]);

        // source_size takes precedence over the direct aspect ratio.
        img.source_size = Some([100.0, 100.0]);
        let patches = img.patches(rect, rect);
        assert_rect(patches[0].rect, rect);

        img.source_size = None;
        img.aspect_ratio = Some(0.5);
        let patches = img.patches(rect, rect);
        assert_rect(patches[0].rect, [25.0, 0.0, 50.0, 100.0]);

        // Without a direct ratio the UV span remains the fallback.
        img.aspect_ratio = None;
        img.uv_max = [0.5, 1.0];
        let patches = img.patches(rect, rect);
        assert_rect(patches[0].rect, [25.0, 0.0, 50.0, 100.0]);

        // Legacy preserve_aspect honors the direct ratio as well.
        let mut legacy = image([0.0; 4]);
        legacy.preserve_aspect = true;
        legacy.aspect_ratio = Some(2.0);
        assert_rect(legacy.patches(rect, rect)[0].rect, [0.0, 25.0, 100.0, 50.0]);

        // A direct ratio without a fit mode is ignored (legacy stretch).
        let mut stretch = image([0.0; 4]);
        stretch.aspect_ratio = Some(2.0);
        assert_rect(stretch.patches(rect, rect)[0].rect, rect);
    }

    #[test]
    fn aspect_fit_composes_before_sliced_tiled_and_filled_geometry() {
        let rect = [0.0, 0.0, 100.0, 100.0];

        // Sliced: cover-crop a 2:1 image, then slice the oversized draw rect
        // and clip the visible middle column.
        let mut sliced = image([10.0; 4]);
        sliced.mode = UiImageMode::Sliced;
        sliced.aspect_fit = Some(UiImageAspectFit::FitOutside);
        sliced.source_size = Some([200.0, 100.0]);
        let patches = sliced.patches(rect, rect);
        assert_eq!(patches.len(), 3);
        assert_patches_valid(&patches);
        assert_rect(patches[0].rect, [0.0, 0.0, 100.0, 10.0]);
        assert_uv(patches[0].uv_min, [0.25, 0.0]);
        assert_uv(patches[0].uv_max, [0.75, 0.1]);
        assert_rect(patches[1].rect, [0.0, 10.0, 100.0, 80.0]);
        assert_uv(patches[1].uv_min, [0.25, 0.1]);
        assert_uv(patches[1].uv_max, [0.75, 0.9]);
        assert_rect(patches[2].rect, [0.0, 90.0, 100.0, 10.0]);
        assert_uv(patches[2].uv_min, [0.25, 0.9]);
        assert_uv(patches[2].uv_max, [0.75, 1.0]);

        // Tiled: cover-crop aligns tiles to the oversized draw rect and the
        // target crop keeps approximately the visible tiles.
        let mut tiled = image([0.0; 4]);
        tiled.mode = UiImageMode::Tiled;
        tiled.aspect_fit = Some(UiImageAspectFit::FitOutside);
        tiled.source_size = Some([200.0, 100.0]);
        tiled.tile_size = Some([50.0, 50.0]);
        let patches = tiled.patches(rect, rect);
        assert_eq!(patches.len(), 4);
        assert_patches_valid(&patches);
        for (patch, expected) in patches.iter().zip([
            [0.0, 0.0, 50.0, 50.0],
            [50.0, 0.0, 50.0, 50.0],
            [0.0, 50.0, 50.0, 50.0],
            [50.0, 50.0, 50.0, 50.0],
        ]) {
            assert_rect(patch.rect, expected);
            assert_uv(patch.uv_min, [0.0, 0.0]);
            assert_uv(patch.uv_max, [1.0, 1.0]);
        }

        // Filled: the fit happens before the fill clip.
        let mut applied = image([0.0; 4]);
        applied.mode = UiImageMode::Filled;
        applied.aspect_fit = Some(UiImageAspectFit::FitInside);
        applied.source_size = Some([200.0, 100.0]);
        applied.fill_amount = 0.5;
        let patches = applied.patches(rect, rect);
        assert_eq!(patches.len(), 1);
        assert_rect(patches[0].rect, [0.0, 25.0, 50.0, 50.0]);
        assert_uv(patches[0].uv_min, [0.0, 0.0]);
        assert_uv(patches[0].uv_max, [0.5, 1.0]);

        // Explicit FitInside through a clipped 9-slice equals legacy preserve_aspect.
        let mut legacy = image([10.0; 4]);
        legacy.mode = UiImageMode::Sliced;
        legacy.preserve_aspect = true;
        legacy.source_size = Some([200.0, 100.0]);
        let mut explicit = legacy.clone();
        explicit.preserve_aspect = false;
        explicit.aspect_fit = Some(UiImageAspectFit::FitInside);
        let clip = [20.0, 20.0, 60.0, 60.0];
        assert_eq!(legacy.patches(rect, clip), explicit.patches(rect, clip));
    }

    #[test]
    fn aspect_fit_ratio_validation_serde_and_patch_budget_are_bounded() {
        let rect = [0.0, 0.0, 100.0, 100.0];
        let base = aspect_fit_image(UiImageAspectFit::FitInside, None);
        assert!(base.valid());
        for ratio in [
            MIN_UI_IMAGE_ASPECT_RATIO,
            MAX_UI_IMAGE_ASPECT_RATIO,
            1.0,
            16.0 / 9.0,
        ] {
            let mut img = base.clone();
            img.aspect_ratio = Some(ratio);
            assert!(img.valid(), "{ratio}");
        }
        for ratio in [
            0.0,
            -1.0,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            MIN_UI_IMAGE_ASPECT_RATIO * 0.5,
            MAX_UI_IMAGE_ASPECT_RATIO * 2.0,
        ] {
            let mut img = base.clone();
            img.aspect_ratio = Some(ratio);
            assert!(!img.valid(), "{ratio}");
            assert!(
                img.patches([0.0, 0.0, 100.0, 100.0], [0.0, 0.0, 100.0, 100.0])
                    .is_empty()
            );
        }

        for (text, mode) in [
            ("fit_inside", UiImageAspectFit::FitInside),
            ("fit_outside", UiImageAspectFit::FitOutside),
            ("fit_horizontally", UiImageAspectFit::FitHorizontally),
            ("fit_vertically", UiImageAspectFit::FitVertically),
            ("stretch", UiImageAspectFit::Stretch),
        ] {
            let img: UiImage =
                serde_json::from_value(serde_json::json!({"texture": "t", "aspect_fit": text}))
                    .unwrap();
            assert_eq!(img.aspect_fit, Some(mode));
            assert_eq!(serde_json::to_value(mode).unwrap(), serde_json::json!(text));
        }
        assert!(
            serde_json::from_value::<UiImage>(
                serde_json::json!({"texture": "t", "aspect_fit": "cover"})
            )
            .is_err()
        );
        let mut encoded = base.clone();
        encoded.aspect_ratio = Some(2.0);
        let value = serde_json::to_value(&encoded).unwrap();
        assert_eq!(value["aspect_fit"], "fit_inside");
        assert_eq!(value["aspect_ratio"], 2.0);
        assert_eq!(serde_json::from_value::<UiImage>(value).unwrap(), encoded);
        let value = serde_json::to_value(&base).unwrap();
        assert_eq!(value["aspect_fit"], "fit_inside");
        assert!(value.get("aspect_ratio").is_none());

        // An extreme direct ratio with a tiled FitVertically stays within the
        // patch budget and emits only finite, clipped geometry.
        let mut extreme = image([0.0; 4]);
        extreme.mode = UiImageMode::Tiled;
        extreme.aspect_fit = Some(UiImageAspectFit::FitVertically);
        extreme.aspect_ratio = Some(MAX_UI_IMAGE_ASPECT_RATIO);
        extreme.tile_size = Some([1.0, 1.0]);
        let patches = extreme.patches(rect, rect);
        assert!(!patches.is_empty());
        assert!(patches.len() <= MAX_UI_IMAGE_PATCHES);
        assert_patches_valid(&patches);
        for patch in &patches {
            assert!(patch.rect[0] >= rect[0] - 1e-4);
            assert!(patch.rect[1] >= rect[1] - 1e-4);
            assert!(patch.rect[0] + patch.rect[2] <= rect[0] + rect[2] + 1e-4);
            assert!(patch.rect[1] + patch.rect[3] <= rect[1] + rect[3] + 1e-4);
        }

        // Geometry that would overflow f32 is rejected rather than emitted.
        let mut huge = aspect_fit_image(UiImageAspectFit::FitHorizontally, None);
        huge.aspect_ratio = Some(MIN_UI_IMAGE_ASPECT_RATIO);
        assert!(huge.valid());
        let wide = [0.0, 0.0, 1.0e38, 10.0];
        let patches = huge.patches(wide, wide);
        assert_patches_valid(&patches);
        assert!(patches.is_empty());
    }
}
