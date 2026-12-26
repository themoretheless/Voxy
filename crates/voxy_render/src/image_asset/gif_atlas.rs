//! Animated GIF decoding into one RGBA8 sprite-sheet atlas.
//!
//! Bytes starting with `GIF87a` or `GIF89a` are routed here by
//! [`super::ImageAsset::decode`] and [`super::decode_gif_atlas`]. Every GIF
//! frame is composited onto the logical screen and copied into a cell of a
//! deterministic row-major auto grid:
//!
//! - `columns = ceil(sqrt(frame_count))`,
//! - `rows = ceil(frame_count / columns)`,
//! - cells are packed left-to-right, top-to-bottom; unused trailing cells are
//!   fully transparent (`[0, 0, 0, 0]`).
//!
//! Examples: `1 -> 1x1`, `5 -> 3x2`, `7 -> 3x3`, `240 -> 16x15`. Every cell is
//! `frame_width x frame_height` (the GIF logical-screen size). Frame
//! sub-rectangles (`left`, `top`, `width`, `height`) are composited into that
//! screen using the GIF89a disposal rules: transparent pixels leave the
//! previous canvas untouched; `Keep`/`Any` retain the composited frame;
//! `Background` clears the frame rectangle to transparent; `Previous` restores
//! the canvas from before the frame. The logical-screen background colour
//! index is ignored (treated as transparent), matching the `image` crate and
//! browser rendering for web-compatible GIFs.
//!
//! Limits: [`ImageLimits::source_bytes`] bounds the input, `dimension` bounds
//! the logical screen and both atlas axes, and `pixel_bytes` bounds the peak
//! RGBA allocation: the atlas plus a screen-sized composition canvas, a
//! reusable indexed frame buffer and (when any frame uses `Previous` disposal)
//! a screen-sized restore snapshot. At most [`MAX_GIF_FRAMES`] frames are
//! accepted. This ceiling matches the authored `VideoSpriteSheet` limits
//! (`frame_count <= 240`, columns/rows `<= 16`), so every accepted auto grid is
//! directly representable as a `VideoPlayerElement.sheet`.
//!
//! Per-frame delays are preserved as centiseconds (GIF delay units of 10 ms) in
//! [`GifAtlasInfo::delays_cs`]. The video player has a single constant
//! `frames_per_second`; author its average rate
//! ([`GifAtlasInfo::average_frames_per_second`]) for constant timing.

use super::{ImageAssetError, ImageLimits};
use std::io::Cursor;
use std::num::NonZeroU64;

/// Maximum number of frames decoded from one GIF clip.
///
/// Matches the authored `VideoSpriteSheet` ceiling (`frame_count <= 240` over
/// a grid of at most 16x16 cells), so every accepted auto grid is directly
/// representable as a sheet.
pub const MAX_GIF_FRAMES: u32 = 240;

/// Decoded GIF atlas metadata: grid, cell size and per-frame delays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GifAtlasInfo {
    /// Number of composited frames packed into the atlas.
    pub frame_count: u32,
    /// Auto-grid columns: `ceil(sqrt(frame_count))`.
    pub columns: u32,
    /// Auto-grid rows: `ceil(frame_count / columns)`.
    pub rows: u32,
    /// Width of one frame cell: the GIF logical-screen width.
    pub frame_width: u32,
    /// Height of one frame cell: the GIF logical-screen height.
    pub frame_height: u32,
    /// Per-frame delay in centiseconds (GIF delay units of 10 ms), in frame
    /// order; `len() == frame_count as usize`.
    pub delays_cs: Vec<u16>,
}

impl GifAtlasInfo {
    /// Delay of `frame` in centiseconds, or `None` for an out-of-range index.
    #[must_use]
    pub fn frame_delay_cs(&self, frame: usize) -> Option<u16> {
        self.delays_cs.get(frame).copied()
    }

    /// Total clip duration in centiseconds: the sum of every frame delay.
    #[must_use]
    pub fn total_duration_cs(&self) -> u64 {
        self.delays_cs.iter().map(|&delay| u64::from(delay)).sum()
    }

    /// Constant frame rate matching the clip's total duration, or `None` when
    /// every frame delay is zero (authors must pick `frames_per_second`).
    #[must_use]
    pub fn average_frames_per_second(&self) -> Option<f32> {
        let duration = self.total_duration_cs();
        (duration > 0).then(|| self.frame_count as f32 * 100.0 / duration as f32)
    }
}

/// `true` for the two GIF signatures accepted by [`super::ImageAsset::decode`].
#[must_use]
pub(super) fn has_gif_magic(bytes: &[u8]) -> bool {
    bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")
}

/// Decoded atlas pixels plus the metadata that describes their grid.
pub(super) struct DecodedGifAtlas {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) rgba: Vec<u8>,
    pub(super) info: GifAtlasInfo,
}

/// What the metadata-only first pass learns before any pixel buffer is sized.
struct Scan {
    frame_width: u32,
    frame_height: u32,
    frame_count: u32,
    max_frame_pixels: u64,
    has_previous: bool,
}

/// Deterministic auto grid: `columns = ceil(sqrt(frame_count))`.
fn auto_grid_columns(frame_count: u32) -> u32 {
    let mut columns = 1_u32;
    while columns.saturating_mul(columns) < frame_count {
        columns += 1;
    }
    columns
}

struct AtlasLayout {
    columns: u32,
    width: u32,
}

#[derive(Clone, Copy)]
struct FrameRect {
    left: usize,
    top: usize,
    width: usize,
    height: usize,
}

fn gif_failure(message: &str) -> ImageAssetError {
    ImageAssetError::Gif(message.to_owned())
}

fn gif_error(error: gif::DecodingError) -> ImageAssetError {
    match error {
        gif::DecodingError::MemoryLimit | gif::DecodingError::OutOfMemory => {
            ImageAssetError::LimitExceeded
        }
        other => ImageAssetError::Gif(other.to_string()),
    }
}

fn decode_options(limits: ImageLimits) -> gif::DecodeOptions {
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::Indexed);
    // Reject frame sub-rectangles that leave the logical screen before they
    // can index the composition canvas.
    options.check_frame_consistency(true);
    // Decoder-owned metadata and scratch stay inside the larger of the two
    // caller-provided budgets; pixel buffers are accounted separately below.
    let budget = limits
        .pixel_bytes
        .max(u64::try_from(limits.source_bytes).unwrap_or(u64::MAX))
        .max(1);
    options.set_memory_limit(gif::MemoryLimit::Bytes(
        NonZeroU64::new(budget).expect("clamped byte budget is nonzero"),
    ));
    options
}

/// First pass: validate the header and every frame descriptor and count frames
/// without allocating pixel buffers.
fn scan_frames(bytes: &[u8], limits: ImageLimits) -> Result<Scan, ImageAssetError> {
    let mut decoder = decode_options(limits)
        .read_info(Cursor::new(bytes))
        .map_err(gif_error)?;
    let frame_width = u32::from(decoder.width());
    let frame_height = u32::from(decoder.height());
    if frame_width == 0
        || frame_height == 0
        || frame_width > limits.dimension
        || frame_height > limits.dimension
    {
        return Err(ImageAssetError::LimitExceeded);
    }
    let mut scan = Scan {
        frame_width,
        frame_height,
        frame_count: 0,
        max_frame_pixels: 0,
        has_previous: false,
    };
    while let Some(frame) = decoder.next_frame_info().map_err(gif_error)? {
        let width = u64::from(frame.width);
        let height = u64::from(frame.height);
        let left = u64::from(frame.left);
        let top = u64::from(frame.top);
        if width == 0
            || height == 0
            || left + width > u64::from(frame_width)
            || top + height > u64::from(frame_height)
        {
            return Err(gif_failure(
                "GIF frame rectangle is empty or outside the logical screen",
            ));
        }
        scan.frame_count = scan
            .frame_count
            .checked_add(1)
            .ok_or(ImageAssetError::LimitExceeded)?;
        if scan.frame_count > MAX_GIF_FRAMES {
            return Err(ImageAssetError::LimitExceeded);
        }
        scan.max_frame_pixels = scan.max_frame_pixels.max(width * height);
        scan.has_previous |= frame.dispose == gif::DisposalMethod::Previous;
    }
    if scan.frame_count == 0 {
        return Err(gif_failure("GIF contains no image frames"));
    }
    Ok(scan)
}

/// Decode one GIF into an RGBA8 atlas; callers wrap the result in an
/// [`super::ImageAsset`].
pub(super) fn decode(
    bytes: &[u8],
    limits: ImageLimits,
) -> Result<DecodedGifAtlas, ImageAssetError> {
    if bytes.len() > limits.source_bytes {
        return Err(ImageAssetError::LimitExceeded);
    }
    if !has_gif_magic(bytes) {
        return Err(gif_failure("missing GIF87a/GIF89a signature"));
    }
    let scan = scan_frames(bytes, limits)?;
    let columns = auto_grid_columns(scan.frame_count);
    let rows = scan.frame_count.div_ceil(columns);
    let width = scan
        .frame_width
        .checked_mul(columns)
        .ok_or(ImageAssetError::LimitExceeded)?;
    let height = scan
        .frame_height
        .checked_mul(rows)
        .ok_or(ImageAssetError::LimitExceeded)?;
    if width > limits.dimension || height > limits.dimension {
        return Err(ImageAssetError::LimitExceeded);
    }
    let frame_bytes = u64::from(scan.frame_width)
        .checked_mul(u64::from(scan.frame_height))
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or(ImageAssetError::LimitExceeded)?;
    let atlas_bytes = u64::from(width)
        .checked_mul(u64::from(height))
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or(ImageAssetError::LimitExceeded)?;
    // Peak: atlas + composition canvas + indexed frame buffer (+ the restore
    // snapshot only when some frame actually uses Previous disposal).
    let mut peak = atlas_bytes
        .checked_add(frame_bytes)
        .and_then(|peak| peak.checked_add(scan.max_frame_pixels))
        .ok_or(ImageAssetError::LimitExceeded)?;
    if scan.has_previous {
        peak = peak
            .checked_add(frame_bytes)
            .ok_or(ImageAssetError::LimitExceeded)?;
    }
    if peak > limits.pixel_bytes {
        return Err(ImageAssetError::LimitExceeded);
    }
    let atlas_bytes = usize::try_from(atlas_bytes).map_err(|_| ImageAssetError::LimitExceeded)?;
    let layout = AtlasLayout { columns, width };
    let (rgba, delays_cs) = compose(bytes, limits, &scan, &layout, atlas_bytes)?;
    Ok(DecodedGifAtlas {
        width,
        height,
        rgba,
        info: GifAtlasInfo {
            frame_count: scan.frame_count,
            columns,
            rows,
            frame_width: scan.frame_width,
            frame_height: scan.frame_height,
            delays_cs,
        },
    })
}

/// Second pass: decode each frame, composite it over the logical-screen
/// canvas, copy the canvas into its auto-grid cell and apply disposal.
fn compose(
    bytes: &[u8],
    limits: ImageLimits,
    scan: &Scan,
    layout: &AtlasLayout,
    atlas_bytes: usize,
) -> Result<(Vec<u8>, Vec<u16>), ImageAssetError> {
    let canvas_width = scan.frame_width as usize;
    let canvas_height = scan.frame_height as usize;
    let columns = layout.columns as usize;
    let atlas_width = layout.width as usize;
    let frame_count = scan.frame_count as usize;
    let max_frame_pixels =
        usize::try_from(scan.max_frame_pixels).map_err(|_| ImageAssetError::LimitExceeded)?;
    let mut decoder = decode_options(limits)
        .read_info(Cursor::new(bytes))
        .map_err(gif_error)?;
    let mut canvas = vec![0_u8; canvas_width * canvas_height * 4];
    let mut atlas = vec![0_u8; atlas_bytes];
    let mut indices = Vec::with_capacity(max_frame_pixels);
    let mut delays_cs = Vec::with_capacity(frame_count);
    let mut previous: Option<Vec<u8>> = None;
    for frame in 0..frame_count {
        let Some(meta) = decoder.next_frame_info().map_err(gif_error)? else {
            return Err(gif_failure("GIF frame count changed while decoding"));
        };
        let rect = FrameRect {
            left: usize::from(meta.left),
            top: usize::from(meta.top),
            width: usize::from(meta.width),
            height: usize::from(meta.height),
        };
        let dispose = meta.dispose;
        let delay = meta.delay;
        let transparent = meta.transparent;
        let palette = decoder.palette().map_err(gif_error)?.to_vec();
        indices.resize(rect.width * rect.height, 0);
        decoder.read_into_buffer(&mut indices).map_err(gif_error)?;
        if dispose == gif::DisposalMethod::Previous {
            previous = Some(canvas.clone());
        }
        composite_frame(
            &mut canvas,
            canvas_width,
            &indices,
            &palette,
            transparent,
            rect,
        );
        copy_cell(
            &mut atlas,
            atlas_width,
            &canvas,
            canvas_width,
            canvas_height,
            frame,
            columns,
        );
        delays_cs.push(delay);
        match dispose {
            gif::DisposalMethod::Background => {
                clear_rect(&mut canvas, canvas_width, rect);
            }
            gif::DisposalMethod::Previous => {
                if let Some(saved) = previous.take() {
                    canvas = saved;
                }
            }
            gif::DisposalMethod::Any | gif::DisposalMethod::Keep => {}
        }
    }
    if decoder.next_frame_info().map_err(gif_error)?.is_some() {
        return Err(gif_failure("GIF frame count changed while decoding"));
    }
    Ok((atlas, delays_cs))
}

/// Overwrite the canvas inside `rect` with the non-transparent frame pixels.
/// Transparent pixels keep whatever the previous frame left on the canvas.
fn composite_frame(
    canvas: &mut [u8],
    canvas_width: usize,
    indices: &[u8],
    palette: &[u8],
    transparent: Option<u8>,
    rect: FrameRect,
) {
    for row in 0..rect.height {
        let source = &indices[row * rect.width..(row + 1) * rect.width];
        let start = ((rect.top + row) * canvas_width + rect.left) * 4;
        let destination = &mut canvas[start..start + rect.width * 4];
        for (column, &index) in source.iter().enumerate() {
            if transparent == Some(index) {
                continue;
            }
            let offset = usize::from(index) * 3;
            let Some(rgb) = palette.get(offset..offset + 3) else {
                // An out-of-palette index has no colour; leave the canvas
                // untouched, matching the decoder's transparent expansion.
                continue;
            };
            let pixel = &mut destination[column * 4..column * 4 + 4];
            pixel[..3].copy_from_slice(rgb);
            pixel[3] = 255;
        }
    }
}

/// Clear a frame rectangle to transparent (GIF `Background` disposal).
fn clear_rect(canvas: &mut [u8], canvas_width: usize, rect: FrameRect) {
    for row in 0..rect.height {
        let start = ((rect.top + row) * canvas_width + rect.left) * 4;
        canvas[start..start + rect.width * 4].fill(0);
    }
}

/// Copy the whole composited canvas into its row-major auto-grid cell.
fn copy_cell(
    atlas: &mut [u8],
    atlas_width: usize,
    canvas: &[u8],
    cell_width: usize,
    cell_height: usize,
    frame: usize,
    columns: usize,
) {
    let cell_left = (frame % columns) * cell_width;
    let cell_top = (frame / columns) * cell_height;
    let row_bytes = cell_width * 4;
    for row in 0..cell_height {
        let source = &canvas[row * row_bytes..(row + 1) * row_bytes];
        let start = ((cell_top + row) * atlas_width + cell_left) * 4;
        atlas[start..start + row_bytes].copy_from_slice(source);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::ImageEncoder;

    /// One authored GIF frame: an RGBA pixel rectangle placed at `(left, top)`.
    fn frame(
        pixels: &mut [u8],
        width: u16,
        height: u16,
        left: u16,
        top: u16,
        delay: u16,
        dispose: gif::DisposalMethod,
    ) -> gif::Frame<'static> {
        let mut frame = gif::Frame::from_rgba(width, height, pixels);
        frame.left = left;
        frame.top = top;
        frame.delay = delay;
        frame.dispose = dispose;
        frame
    }

    fn solid(width: u16, height: u16, color: [u8; 4]) -> Vec<u8> {
        color
            .to_vec()
            .repeat(usize::from(width) * usize::from(height))
    }

    fn encode(width: u16, height: u16, frames: &[gif::Frame<'_>]) -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut encoder = gif::Encoder::new(&mut bytes, width, height, &[]).unwrap();
            encoder.set_repeat(gif::Repeat::Infinite).unwrap();
            for frame in frames {
                encoder.write_frame(frame).unwrap();
            }
        }
        bytes
    }

    /// Color of the pixel at `(x, y)` in the atlas as RGBA.
    fn pixel(asset: &super::super::ImageAsset, x: u32, y: u32) -> [u8; 4] {
        let offset = ((y * asset.width() + x) * 4) as usize;
        asset.rgba()[offset..offset + 4].try_into().unwrap()
    }

    /// Color at the center of cell `frame` in the auto grid.
    fn cell_center(asset: &super::super::ImageAsset, frame: u32) -> [u8; 4] {
        let info = asset.gif().expect("gif metadata");
        let x = (frame % info.columns) * info.frame_width + info.frame_width / 2;
        let y = (frame / info.columns) * info.frame_height + info.frame_height / 2;
        pixel(asset, x, y)
    }

    #[test]
    fn gif_single_frame_uses_one_by_one_grid_and_preserves_pixels() {
        let mut pixels = solid(2, 2, [255, 0, 0, 255]);
        let frames = [frame(&mut pixels, 2, 2, 0, 0, 7, gif::DisposalMethod::Keep)];
        let bytes = encode(2, 2, &frames);
        let (asset, info) = super::super::decode_gif_atlas(&bytes, ImageLimits::default()).unwrap();
        assert_eq!((asset.width(), asset.height()), (2, 2));
        assert_eq!(
            info,
            GifAtlasInfo {
                frame_count: 1,
                columns: 1,
                rows: 1,
                frame_width: 2,
                frame_height: 2,
                delays_cs: vec![7],
            }
        );
        assert_eq!(asset.gif(), Some(&info));
        let expected = solid(2, 2, [255, 0, 0, 255]);
        assert_eq!(asset.rgba(), &expected[..]);
        assert_eq!(info.frame_delay_cs(0), Some(7));
        assert_eq!(info.frame_delay_cs(1), None);
        assert_eq!(info.total_duration_cs(), 7);
        assert_eq!(info.average_frames_per_second(), Some(100.0 / 7.0));
    }

    #[test]
    fn gif_auto_grid_packs_five_frames_three_by_two() {
        let colors = [
            [255, 0, 0, 255],
            [0, 255, 0, 255],
            [0, 0, 255, 255],
            [255, 255, 0, 255],
            [0, 255, 255, 255],
        ];
        let mut pixels: Vec<Vec<u8>> = colors.iter().map(|c| solid(2, 2, *c)).collect();
        let mut frames = Vec::new();
        for (index, buffer) in pixels.iter_mut().enumerate() {
            frames.push(frame(
                buffer,
                2,
                2,
                0,
                0,
                index as u16 + 1,
                gif::DisposalMethod::Keep,
            ));
        }
        let bytes = encode(2, 2, &frames);
        let asset = super::super::ImageAsset::decode(&bytes, ImageLimits::default()).unwrap();
        let info = asset.gif().unwrap();
        assert_eq!((info.frame_count, info.columns, info.rows), (5, 3, 2));
        assert_eq!((asset.width(), asset.height()), (6, 4));
        for (index, color) in colors.iter().enumerate() {
            assert_eq!(cell_center(&asset, index as u32), *color, "frame {index}");
        }
        // Only 5 of the 6 cells are used: the trailing 2x2 cell is transparent.
        assert_eq!(pixel(&asset, 5, 3), [0, 0, 0, 0]);
        assert_eq!(pixel(&asset, 4, 2), [0, 0, 0, 0]);
        assert_eq!(info.delays_cs, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn gif_auto_grid_packs_seven_frames_three_by_three() {
        let colors = [
            [255, 0, 0, 255],
            [0, 255, 0, 255],
            [0, 0, 255, 255],
            [255, 255, 0, 255],
            [0, 255, 255, 255],
            [255, 0, 255, 255],
            [128, 64, 32, 255],
        ];
        let mut pixels: Vec<Vec<u8>> = colors.iter().map(|c| solid(2, 2, *c)).collect();
        let mut frames = Vec::new();
        for buffer in &mut pixels {
            frames.push(frame(buffer, 2, 2, 0, 0, 5, gif::DisposalMethod::Keep));
        }
        let bytes = encode(2, 2, &frames);
        let asset = super::super::ImageAsset::decode(&bytes, ImageLimits::default()).unwrap();
        let info = asset.gif().unwrap();
        assert_eq!((info.frame_count, info.columns, info.rows), (7, 3, 3));
        assert_eq!((asset.width(), asset.height()), (6, 6));
        for (index, color) in colors.iter().enumerate() {
            assert_eq!(cell_center(&asset, index as u32), *color, "frame {index}");
        }
        // Cells 7 and 8 are unused (row 2, columns 1 and 2) and stay
        // fully transparent.
        for (x, y) in [(2, 4), (3, 5), (4, 4), (5, 5)] {
            assert_eq!(pixel(&asset, x, y), [0, 0, 0, 0], "pixel ({x}, {y})");
        }
    }

    #[test]
    fn gif_transparency_leaves_the_previous_canvas_untouched() {
        // Frame 0: only the top-left pixel is red; the other three are
        // transparent, so the canvas starts transparent there.
        let mut first_pixels = vec![255, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        // Frame 1: top-left is transparent (keeps frame 0's red), top-right
        // and bottom-left are opaque, bottom-right is transparent.
        let mut second_pixels = vec![0, 0, 0, 0, 0, 255, 0, 255, 0, 0, 255, 255, 0, 0, 0, 0];
        let frames = [
            frame(&mut first_pixels, 2, 2, 0, 0, 4, gif::DisposalMethod::Keep),
            frame(&mut second_pixels, 2, 2, 0, 0, 6, gif::DisposalMethod::Keep),
        ];
        let bytes = encode(2, 2, &frames);
        let asset = super::super::ImageAsset::decode(&bytes, ImageLimits::default()).unwrap();
        let info = asset.gif().unwrap();
        assert_eq!((info.columns, info.rows), (2, 1));
        // Frame 0 cell: red at (0,0), transparent elsewhere.
        assert_eq!(pixel(&asset, 0, 0), [255, 0, 0, 255]);
        assert_eq!(pixel(&asset, 1, 0), [0, 0, 0, 0]);
        assert_eq!(pixel(&asset, 0, 1), [0, 0, 0, 0]);
        assert_eq!(pixel(&asset, 1, 1), [0, 0, 0, 0]);
        // Frame 1 cell: red survives under transparent (0,0); green and blue
        // are drawn; (1,1) stays transparent.
        assert_eq!(pixel(&asset, 2, 0), [255, 0, 0, 255]);
        assert_eq!(pixel(&asset, 3, 0), [0, 255, 0, 255]);
        assert_eq!(pixel(&asset, 2, 1), [0, 0, 255, 255]);
        assert_eq!(pixel(&asset, 3, 1), [0, 0, 0, 0]);
        assert_eq!(info.delays_cs, vec![4, 6]);
    }

    #[test]
    fn gif_background_disposal_clears_only_the_frame_rectangle() {
        // 3x1 canvas. Frame 0 fills it red and disposes to background.
        let mut first_pixels = solid(3, 1, [255, 0, 0, 255]);
        // Frame 1 is a 1x1 green sub-rectangle at x=1.
        let mut second_pixels = solid(1, 1, [0, 255, 0, 255]);
        let frames = [
            frame(
                &mut first_pixels,
                3,
                1,
                0,
                0,
                3,
                gif::DisposalMethod::Background,
            ),
            frame(&mut second_pixels, 1, 1, 1, 0, 3, gif::DisposalMethod::Keep),
        ];
        let bytes = encode(3, 1, &frames);
        let asset = super::super::ImageAsset::decode(&bytes, ImageLimits::default()).unwrap();
        let info = asset.gif().unwrap();
        assert_eq!((info.columns, info.rows), (2, 1));
        // Frame 0: all red.
        assert_eq!(pixel(&asset, 0, 0), [255, 0, 0, 255]);
        assert_eq!(pixel(&asset, 1, 0), [255, 0, 0, 255]);
        assert_eq!(pixel(&asset, 2, 0), [255, 0, 0, 255]);
        // After Background disposal the whole canvas is transparent, so
        // frame 1 only has green at x=1.
        assert_eq!(pixel(&asset, 3, 0), [0, 0, 0, 0]);
        assert_eq!(pixel(&asset, 4, 0), [0, 255, 0, 255]);
        assert_eq!(pixel(&asset, 5, 0), [0, 0, 0, 0]);
    }

    #[test]
    fn gif_previous_disposal_restores_the_canvas_before_the_next_frame() {
        // 2x1 canvas. Frame 0 is red and kept. Frame 1 is blue and disposes
        // to previous, restoring red. Frame 2 is a 1x1 green sub-rectangle.
        let mut first_pixels = solid(2, 1, [255, 0, 0, 255]);
        let mut second_pixels = solid(2, 1, [0, 0, 255, 255]);
        let mut third_pixels = solid(1, 1, [0, 255, 0, 255]);
        let frames = [
            frame(&mut first_pixels, 2, 1, 0, 0, 2, gif::DisposalMethod::Keep),
            frame(
                &mut second_pixels,
                2,
                1,
                0,
                0,
                2,
                gif::DisposalMethod::Previous,
            ),
            frame(&mut third_pixels, 1, 1, 0, 0, 2, gif::DisposalMethod::Keep),
        ];
        let bytes = encode(2, 1, &frames);
        let asset = super::super::ImageAsset::decode(&bytes, ImageLimits::default()).unwrap();
        let info = asset.gif().unwrap();
        // 3 frames: columns = 2, rows = 2 (last cell unused).
        assert_eq!((info.columns, info.rows), (2, 2));
        assert_eq!((asset.width(), asset.height()), (4, 2));
        assert_eq!(cell_center(&asset, 0), [255, 0, 0, 255]);
        assert_eq!(cell_center(&asset, 1), [0, 0, 255, 255]);
        // Frame 2 is green over the restored red canvas: [green, red].
        assert_eq!(pixel(&asset, 0, 1), [0, 255, 0, 255]);
        assert_eq!(pixel(&asset, 1, 1), [255, 0, 0, 255]);
        // The unused trailing cell is transparent.
        assert_eq!(pixel(&asset, 3, 1), [0, 0, 0, 0]);
    }

    #[test]
    fn every_auto_grid_fits_the_sheet_grid_limits() {
        for frame_count in 1..=MAX_GIF_FRAMES {
            let columns = auto_grid_columns(frame_count);
            let rows = frame_count.div_ceil(columns);
            assert!((columns - 1) * (columns - 1) < frame_count);
            assert!(columns * columns >= frame_count);
            assert!((1..=16).contains(&columns), "columns {columns}");
            assert!((1..=16).contains(&rows), "rows {rows}");
            assert!(columns * rows >= frame_count);
            assert!(frame_count <= 240);
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one table-driven test covers every numeric GIF limit boundary"
    )]
    fn gif_limits_cover_source_dimensions_pixels_and_frame_cap() {
        let bytes = {
            let mut pixels: Vec<Vec<u8>> = (0..3)
                .map(|i| solid(2, 2, [i as u8 * 40, 0, 0, 255]))
                .collect();
            let mut frames = Vec::new();
            for buffer in &mut pixels {
                frames.push(frame(buffer, 2, 2, 0, 0, 1, gif::DisposalMethod::Keep));
            }
            encode(2, 2, &frames)
        };
        let limits = ImageLimits::default();
        assert!(super::super::ImageAsset::decode(&bytes, limits).is_ok());
        // source_bytes: exact size passes, one byte less rejects.
        assert!(
            super::super::ImageAsset::decode(
                &bytes,
                ImageLimits {
                    source_bytes: bytes.len(),
                    ..limits
                }
            )
            .is_ok()
        );
        assert!(matches!(
            super::super::ImageAsset::decode(
                &bytes,
                ImageLimits {
                    source_bytes: bytes.len() - 1,
                    ..limits
                }
            ),
            Err(ImageAssetError::LimitExceeded)
        ));
        // Frame dimension bound.
        assert!(matches!(
            super::super::ImageAsset::decode(
                &bytes,
                ImageLimits {
                    dimension: 1,
                    ..limits
                }
            ),
            Err(ImageAssetError::LimitExceeded)
        ));
        // The 3 frames form a 4x4 atlas (columns=2, rows=2), so a dimension of
        // 3 fits the 2x2 frame but not the atlas.
        assert!(matches!(
            super::super::ImageAsset::decode(
                &bytes,
                ImageLimits {
                    dimension: 3,
                    ..limits
                }
            ),
            Err(ImageAssetError::LimitExceeded)
        ));
        assert!(
            super::super::ImageAsset::decode(
                &bytes,
                ImageLimits {
                    dimension: 4,
                    ..limits
                }
            )
            .is_ok()
        );
        // Peak pixel budget: atlas 4x4 RGBA = 64, canvas 2x2 RGBA = 16,
        // indexed frame buffer 2x2 = 4; no Previous frame -> 84 bytes.
        assert!(
            super::super::ImageAsset::decode(
                &bytes,
                ImageLimits {
                    pixel_bytes: 84,
                    ..limits
                }
            )
            .is_ok()
        );
        assert!(matches!(
            super::super::ImageAsset::decode(
                &bytes,
                ImageLimits {
                    pixel_bytes: 83,
                    ..limits
                }
            ),
            Err(ImageAssetError::LimitExceeded)
        ));
        // A Previous-disposal frame also reserves the restore snapshot.
        let mut first = solid(1, 1, [255, 0, 0, 255]);
        let mut second = solid(1, 1, [0, 255, 0, 255]);
        let previous = encode(
            1,
            1,
            &[
                frame(&mut first, 1, 1, 0, 0, 1, gif::DisposalMethod::Keep),
                frame(&mut second, 1, 1, 0, 0, 1, gif::DisposalMethod::Previous),
            ],
        );
        // 1x1, 2 frames: 2x1 atlas = 8, canvas = 4, indices = 1, previous
        // snapshot = 4 -> 17 bytes.
        assert!(
            super::super::ImageAsset::decode(
                &previous,
                ImageLimits {
                    pixel_bytes: 17,
                    ..limits
                }
            )
            .is_ok()
        );
        assert!(matches!(
            super::super::ImageAsset::decode(
                &previous,
                ImageLimits {
                    pixel_bytes: 16,
                    ..limits
                }
            ),
            Err(ImageAssetError::LimitExceeded)
        ));
    }

    #[test]
    fn gif_frame_cap_is_240_and_matches_the_sheet_grid() {
        let mut at_cap = Vec::new();
        {
            let mut encoder = gif::Encoder::new(&mut at_cap, 1, 1, &[]).unwrap();
            for _ in 0..MAX_GIF_FRAMES {
                let mut pixels = [255_u8, 0, 0, 255];
                encoder
                    .write_frame(&frame(
                        &mut pixels,
                        1,
                        1,
                        0,
                        0,
                        1,
                        gif::DisposalMethod::Keep,
                    ))
                    .unwrap();
            }
        }
        let asset = super::super::ImageAsset::decode(&at_cap, ImageLimits::default()).unwrap();
        let info = asset.gif().unwrap();
        assert_eq!(
            (info.frame_count, info.columns, info.rows),
            (MAX_GIF_FRAMES, 16, 15)
        );
        assert_eq!((asset.width(), asset.height()), (16, 15));
        assert_eq!(info.delays_cs.len(), MAX_GIF_FRAMES as usize);

        // Re-encode one more frame so the stream stays structurally valid.
        let mut over_cap = Vec::new();
        {
            let mut encoder = gif::Encoder::new(&mut over_cap, 1, 1, &[]).unwrap();
            for _ in 0..=MAX_GIF_FRAMES {
                let mut pixels = [255_u8, 0, 0, 255];
                encoder
                    .write_frame(&frame(
                        &mut pixels,
                        1,
                        1,
                        0,
                        0,
                        1,
                        gif::DisposalMethod::Keep,
                    ))
                    .unwrap();
            }
        }
        assert!(matches!(
            super::super::ImageAsset::decode(&over_cap, ImageLimits::default()),
            Err(ImageAssetError::LimitExceeded)
        ));
    }

    #[test]
    fn gif_magic_corruption_and_truncation_are_rejected() {
        let mut pixels = solid(2, 2, [255, 0, 0, 255]);
        let bytes = encode(
            2,
            2,
            &[frame(&mut pixels, 2, 2, 0, 0, 1, gif::DisposalMethod::Keep)],
        );
        assert!(bytes.starts_with(b"GIF89a"));
        // The GIF87a signature is accepted too.
        let mut gif87 = bytes.clone();
        gif87[4] = b'7';
        assert!(
            super::super::ImageAsset::decode(&gif87, ImageLimits::default()).is_ok(),
            "GIF87a signature must route to the GIF decoder"
        );
        // Corrupt magic does not route to the GIF decoder.
        let mut bad_magic = bytes.clone();
        bad_magic[3] = b'9';
        assert!(matches!(
            super::super::ImageAsset::decode(&bad_magic, ImageLimits::default()),
            Err(ImageAssetError::Decode(_))
        ));
        assert!(matches!(
            super::super::decode_gif_atlas(&bytes[..4], ImageLimits::default()),
            Err(ImageAssetError::Gif(_))
        ));
        // Truncated streams fail instead of returning partial atlases.
        for cut in [6, 10, 20, bytes.len() - 1] {
            assert!(
                super::super::ImageAsset::decode(&bytes[..cut], ImageLimits::default()).is_err(),
                "truncated at {cut} bytes must fail"
            );
        }
        // A valid PNG passed to the GIF-only helper is rejected.
        let png = {
            let mut out = Vec::new();
            image::codecs::png::PngEncoder::new(&mut out)
                .write_image(&[0, 0, 0, 255], 1, 1, image::ExtendedColorType::Rgba8)
                .unwrap();
            out
        };
        assert!(matches!(
            super::super::decode_gif_atlas(&png, ImageLimits::default()),
            Err(ImageAssetError::Gif(_))
        ));
    }

    #[test]
    fn gif_without_frames_is_rejected() {
        // Header + logical screen descriptor (2x2, no global table) + trailer.
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"GIF89a");
        bytes.extend_from_slice(&[2, 0, 2, 0, 0, 0, 0]);
        bytes.push(0x3B);
        assert!(matches!(
            super::super::ImageAsset::decode(&bytes, ImageLimits::default()),
            Err(ImageAssetError::Gif(_))
        ));
    }

    #[test]
    fn gif_frame_outside_the_logical_screen_is_rejected() {
        let mut pixels = solid(2, 2, [255, 0, 0, 255]);
        let bad = frame(&mut pixels, 2, 2, 1, 0, 1, gif::DisposalMethod::Keep);
        let bytes = encode(2, 2, &[bad]);
        assert!(matches!(
            super::super::ImageAsset::decode(&bytes, ImageLimits::default()),
            Err(ImageAssetError::Gif(_))
        ));
    }

    #[test]
    fn gif_delays_and_average_fps_metadata() {
        let mut pixels: Vec<Vec<u8>> = (0..3)
            .map(|i| solid(1, 1, [i as u8 * 80, 0, 0, 255]))
            .collect();
        let mut frames = Vec::new();
        for (index, buffer) in pixels.iter_mut().enumerate() {
            frames.push(frame(
                buffer,
                1,
                1,
                0,
                0,
                [0, 5, 15][index],
                gif::DisposalMethod::Keep,
            ));
        }
        let bytes = encode(1, 1, &frames);
        let (asset, info) = super::super::decode_gif_atlas(&bytes, ImageLimits::default()).unwrap();
        assert_eq!(info.delays_cs, vec![0, 5, 15]);
        assert_eq!(info.frame_delay_cs(2), Some(15));
        assert_eq!(info.total_duration_cs(), 20);
        // 3 frames over 20 cs = 0.2 s -> 15 fps.
        assert_eq!(info.average_frames_per_second(), Some(15.0));
        // Zero-delay clips have no average rate; the author chooses the fps.
        let zero = {
            let mut px = solid(1, 1, [1, 2, 3, 255]);
            let frames = [
                frame(&mut px, 1, 1, 0, 0, 0, gif::DisposalMethod::Keep),
                frame(&mut px, 1, 1, 0, 0, 0, gif::DisposalMethod::Keep),
            ];
            encode(1, 1, &frames)
        };
        let (_, zero_info) = super::super::decode_gif_atlas(&zero, ImageLimits::default()).unwrap();
        assert_eq!(zero_info.total_duration_cs(), 0);
        assert_eq!(zero_info.average_frames_per_second(), None);
        assert_eq!(asset.gif(), Some(&info));
    }

    #[test]
    fn auto_grid_formula_matches_documented_boundaries() {
        assert_eq!(auto_grid_columns(1), 1);
        assert_eq!(auto_grid_columns(2), 2);
        assert_eq!(auto_grid_columns(4), 2);
        assert_eq!(auto_grid_columns(5), 3);
        assert_eq!(auto_grid_columns(7), 3);
        assert_eq!(auto_grid_columns(9), 3);
        assert_eq!(auto_grid_columns(10), 4);
        assert_eq!(auto_grid_columns(240), 16);
        assert_eq!(240_u32.div_ceil(auto_grid_columns(240)), 15);
    }
}
