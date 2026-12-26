//! Image-space metrics, PNG helpers and thumbnails for the hair gallery.
//!
//! Kept in a submodule so `hair_gallery.rs` stays within the 1500-line file budget.

use super::STUDIO_CLEAR;
use super::dynamics::{DynamicsConfig, DynamicsPresetMetrics, MotionConfig, MotionPresetMetrics};
use super::framing::CameraInfo;
use image::ImageEncoder as _;
use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

pub(super) const THUMB_WIDTH: u32 = 32;
pub(super) const THUMB_HEIGHT: u32 = 18;
pub(super) const MASK_THRESHOLD: u8 = 8;

#[derive(Debug, Serialize)]
pub(super) struct LuminanceMetrics {
    pub(super) mean: f64,
    pub(super) p10: f64,
    pub(super) p50: f64,
    pub(super) p90: f64,
    pub(super) p99: f64,
    pub(super) max: f64,
}

#[derive(Debug, Serialize)]
pub(super) struct HighlightMetrics {
    pub(super) fraction_over_0_5: f64,
    pub(super) fraction_over_0_8: f64,
    pub(super) clipped_fraction: f64,
}

#[derive(Debug, Serialize)]
pub(super) struct SilhouetteMetrics {
    pub(super) bbox_px: [u32; 4],
    pub(super) bbox_normalized: [f64; 4],
    pub(super) width_px: u32,
    pub(super) height_px: u32,
    pub(super) centroid_normalized: [f64; 2],
    pub(super) density: f64,
    pub(super) frame_margin_px: u32,
    pub(super) touches_frame: bool,
}

#[derive(Debug, Serialize)]
pub(super) struct ViewMetrics {
    /// Rest-mode image file (relative to out_dir); `None` for dynamics views,
    /// which are stored together in the dynamics contact sheet.
    pub(super) file: Option<String>,
    pub(super) blake3: String,
    pub(super) coverage: f64,
    pub(super) hair_pixels: u64,
    pub(super) luminance: LuminanceMetrics,
    pub(super) highlights: HighlightMetrics,
    pub(super) silhouette: SilhouetteMetrics,
}

#[derive(Debug, Serialize)]
pub(super) struct PresetMetrics {
    pub(super) id: String,
    pub(super) title: String,
    pub(super) description: String,
    pub(super) style: String,
    pub(super) length_m: f64,
    pub(super) eumelanin: f64,
    pub(super) pheomelanin: f64,
    pub(super) gray: f64,
    pub(super) preset_file_blake3: String,
    pub(super) parameters_blake3: String,
    pub(super) mesh_blake3: String,
    /// Rest-pose per-view cameras (auto-framed when `--framing auto`).
    pub(super) cameras: BTreeMap<String, CameraInfo>,
    pub(super) views: BTreeMap<String, ViewMetrics>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) dynamics: Option<DynamicsPresetMetrics>,
    /// Per-motion-profile metrics (relaxed / walk / jog); image profiles carry
    /// per-phase view metrics, simulation-only profiles carry stability and
    /// continuity with empty `views`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) motions: BTreeMap<String, MotionPresetMetrics>,
}

#[derive(Debug, Serialize)]
pub(super) struct MetricsFile {
    pub(super) schema: u32,
    pub(super) tool: &'static str,
    pub(super) mode: &'static str,
    pub(super) framing: &'static str,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) layout: &'static str,
    pub(super) background_srgb: [u8; 3],
    pub(super) mask_threshold: u8,
    pub(super) adapter: String,
    pub(super) backend: String,
    pub(super) views: Vec<&'static str>,
    pub(super) dynamics_mode: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) dynamics_config: Option<DynamicsConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) dynamics_contact_sheet: Option<String>,
    /// Enabled motion profiles in CLI order (relaxed and/or walk and/or jog).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) motion_profiles: Vec<MotionConfig>,
    /// Subset of profiles whose frames are rendered and stored (image profiles);
    /// the remaining profiles are simulation-only (stability/continuity metrics).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) motion_image_profiles: Vec<&'static str>,
    /// Profile -> relative contact-sheet path for image profiles.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) motion_contact_sheets: BTreeMap<String, String>,
    /// Profile -> relative motion-strips directory for image profiles with strips.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) motion_strips_dirs: BTreeMap<String, String>,
    pub(super) presets: Vec<PresetMetrics>,
}

pub(super) fn round_to(value: f64, digits: i32) -> f64 {
    let factor = 10f64.powi(digits);
    let rounded = (value * factor).round() / factor;
    if rounded == 0.0 { 0.0 } else { rounded }
}

pub(super) fn background_srgb() -> [u8; 3] {
    let encode = |linear: f64| -> u8 {
        let srgb = if linear <= 0.003_130_8 {
            12.92 * linear
        } else {
            1.055 * linear.powf(1.0 / 2.4) - 0.055
        };
        (srgb * 255.0).round().clamp(0.0, 255.0) as u8
    };
    [
        encode(STUDIO_CLEAR.r),
        encode(STUDIO_CLEAR.g),
        encode(STUDIO_CLEAR.b),
    ]
}

pub(super) fn hair_mask(rgba: &[u8], background: [u8; 3]) -> Vec<bool> {
    rgba.chunks_exact(4)
        .map(|pixel| {
            let difference = pixel[0]
                .abs_diff(background[0])
                .max(pixel[1].abs_diff(background[1]))
                .max(pixel[2].abs_diff(background[2]));
            difference > MASK_THRESHOLD
        })
        .collect()
}

pub(super) fn srgb_to_linear(channel: u8) -> f64 {
    let value = f64::from(channel) / 255.0;
    if value <= 0.040_45 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

pub(super) fn luminance_metrics(
    normal: &[u8],
    mask: &[bool],
) -> (LuminanceMetrics, HighlightMetrics) {
    let mut values = Vec::with_capacity(mask.len() / 4);
    let mut over_05 = 0u64;
    let mut over_08 = 0u64;
    let mut clipped = 0u64;
    for (pixel, &selected) in normal.chunks_exact(4).zip(mask) {
        if !selected {
            continue;
        }
        let luma = 0.2126 * srgb_to_linear(pixel[0])
            + 0.7152 * srgb_to_linear(pixel[1])
            + 0.0722 * srgb_to_linear(pixel[2]);
        values.push(luma);
        if luma >= 0.5 {
            over_05 += 1;
        }
        if luma >= 0.8 {
            over_08 += 1;
        }
        if pixel[0] >= 254 || pixel[1] >= 254 || pixel[2] >= 254 {
            clipped += 1;
        }
    }
    let count = values.len();
    if count == 0 {
        return (
            LuminanceMetrics {
                mean: 0.0,
                p10: 0.0,
                p50: 0.0,
                p90: 0.0,
                p99: 0.0,
                max: 0.0,
            },
            HighlightMetrics {
                fraction_over_0_5: 0.0,
                fraction_over_0_8: 0.0,
                clipped_fraction: 0.0,
            },
        );
    }
    let mean = values.iter().sum::<f64>() / count as f64;
    values.sort_by(f64::total_cmp);
    let percentile = |q: f64| values[((count - 1) as f64 * q).round() as usize];
    let fraction = |part: u64| round_to(part as f64 / count as f64, 6);
    (
        LuminanceMetrics {
            mean: round_to(mean, 5),
            p10: round_to(percentile(0.10), 5),
            p50: round_to(percentile(0.50), 5),
            p90: round_to(percentile(0.90), 5),
            p99: round_to(percentile(0.99), 5),
            max: round_to(values[count - 1], 5),
        },
        HighlightMetrics {
            fraction_over_0_5: fraction(over_05),
            fraction_over_0_8: fraction(over_08),
            clipped_fraction: fraction(clipped),
        },
    )
}

pub(super) fn silhouette_metrics(
    mask: &[bool],
    width: u32,
    height: u32,
) -> (u64, SilhouetteMetrics) {
    let mut min_x = width;
    let mut min_y = height;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut count = 0u64;
    let mut sum_x = 0u64;
    let mut sum_y = 0u64;
    for (index, &selected) in mask.iter().enumerate() {
        if !selected {
            continue;
        }
        let index = index as u32;
        let x = index % width;
        let y = index / width;
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
        count += 1;
        sum_x += u64::from(x);
        sum_y += u64::from(y);
    }
    if count == 0 {
        return (
            0,
            SilhouetteMetrics {
                bbox_px: [0, 0, 0, 0],
                bbox_normalized: [0.0; 4],
                width_px: 0,
                height_px: 0,
                centroid_normalized: [0.0; 2],
                density: 0.0,
                frame_margin_px: 0,
                touches_frame: true,
            },
        );
    }
    let bbox_width = max_x - min_x + 1;
    let bbox_height = max_y - min_y + 1;
    let margin = min_x
        .min(min_y)
        .min(width - 1 - max_x)
        .min(height - 1 - max_y);
    let normalized = |value: u32, size: u32| round_to(f64::from(value) / f64::from(size - 1), 4);
    (
        count,
        SilhouetteMetrics {
            bbox_px: [min_x, min_y, max_x, max_y],
            bbox_normalized: [
                normalized(min_x, width),
                normalized(min_y, height),
                normalized(max_x, width),
                normalized(max_y, height),
            ],
            width_px: bbox_width,
            height_px: bbox_height,
            centroid_normalized: [
                round_to(sum_x as f64 / count as f64 / f64::from(width - 1), 4),
                round_to(sum_y as f64 / count as f64 / f64::from(height - 1), 4),
            ],
            density: round_to(
                count as f64 / (f64::from(bbox_width) * f64::from(bbox_height)),
                4,
            ),
            frame_margin_px: margin,
            touches_frame: margin <= 1,
        },
    )
}

pub(super) fn compute_view_metrics(
    normal: &[u8],
    hair_only: &[u8],
    width: u32,
    height: u32,
    background: [u8; 3],
    file: Option<String>,
    blake3: String,
) -> ViewMetrics {
    let mask = hair_mask(hair_only, background);
    let (hair_pixels, silhouette) = silhouette_metrics(&mask, width, height);
    let (luminance, highlights) = luminance_metrics(normal, &mask);
    ViewMetrics {
        file,
        blake3,
        coverage: round_to(hair_pixels as f64 / f64::from(width * height), 6),
        hair_pixels,
        luminance,
        highlights,
        silhouette,
    }
}

pub(super) fn downscale_box(
    source: &[u8],
    source_width: u32,
    source_height: u32,
    target_width: u32,
    target_height: u32,
) -> Vec<u8> {
    let mut output = vec![0u8; (target_width * target_height * 3) as usize];
    for y in 0..target_height {
        let y0 = (u64::from(y) * u64::from(source_height) / u64::from(target_height)) as u32;
        let y1 = ((u64::from(y + 1) * u64::from(source_height) / u64::from(target_height)) as u32)
            .max(y0 + 1)
            .min(source_height);
        for x in 0..target_width {
            let x0 = (u64::from(x) * u64::from(source_width) / u64::from(target_width)) as u32;
            let x1 = ((u64::from(x + 1) * u64::from(source_width) / u64::from(target_width))
                as u32)
                .max(x0 + 1)
                .min(source_width);
            let (mut red, mut green, mut blue, mut samples) = (0u64, 0u64, 0u64, 0u64);
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let index = ((sy * source_width + sx) * 4) as usize;
                    red += u64::from(source[index]);
                    green += u64::from(source[index + 1]);
                    blue += u64::from(source[index + 2]);
                    samples += 1;
                }
            }
            let index = ((y * target_width + x) * 3) as usize;
            output[index] = ((red + samples / 2) / samples) as u8;
            output[index + 1] = ((green + samples / 2) / samples) as u8;
            output[index + 2] = ((blue + samples / 2) / samples) as u8;
        }
    }
    output
}

pub(super) fn thumbnail_rgb(normal: &[u8], width: u32, height: u32) -> Vec<u8> {
    downscale_box(normal, width, height, THUMB_WIDTH, THUMB_HEIGHT)
}

pub(super) fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

pub(super) fn save_png(
    path: &Path,
    pixels: &[u8],
    width: u32,
    height: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    save_png_with(path, pixels, width, height, image::ExtendedColorType::Rgba8)
}

pub(super) fn save_png_rgb(
    path: &Path,
    pixels: &[u8],
    width: u32,
    height: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    save_png_with(path, pixels, width, height, image::ExtendedColorType::Rgb8)
}

pub(super) fn save_png_with(
    path: &Path,
    pixels: &[u8],
    width: u32,
    height: u32,
    color_type: image::ExtendedColorType,
) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let writer = std::io::BufWriter::new(std::fs::File::create(path)?);
    image::codecs::png::PngEncoder::new_with_quality(
        writer,
        image::codecs::png::CompressionType::Best,
        image::codecs::png::FilterType::Adaptive,
    )
    .write_image(pixels, width, height, color_type)?;
    Ok(())
}
