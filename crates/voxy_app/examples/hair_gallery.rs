//! Deterministic photoreal hairstyle gallery.
//!
//! Renders every preset from `assets/characters/hair-presets/*.json` at
//! 1920x1080 on the native Metal/wgpu renderer using the photoreal hair BSDF
//! (`FEMALE_HAIR_MATERIAL_SHADER`) in four fixed views: front, side, back and
//! close-up. For each view it records coverage, luminance/highlight statistics,
//! silhouette/bbox/density metrics and a per-view hash, saves per-view PNGs,
//! writes compact 32x18 thumbnails for pairwise distinctness checks, and
//! composes a deterministic contact sheet with a built-in 5x7 bitmap font (no
//! external font or image dependency).
//!
//! Usage:
//!   cargo run --release -p voxy_app --example hair_gallery -- \
//!     --out-dir docs/engine-status-2026-12-12/hair/gallery
//!
//! Rendering is offscreen, so no window or display is required.

use glam::Vec3;
use image::ImageEncoder as _;
use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use voxy_demos::female_complexion;
use voxy_demos::female_demo::FemaleDemo;
use voxy_demos::female_eyes;
use voxy_demos::full_model_worker::partition_hair;
use voxy_demos::hair_parameters::HairParameters;
use voxy_render::{
    GraphicsOptions, SceneCamera, SceneDraw, SceneGeometry, SceneProjection, SceneRenderer,
    SceneTransform, TextureFilter, TextureSampling,
};

#[path = "hair_gallery/sheet.rs"]
mod sheet;
use sheet::ContactRow;

const STUDIO_CLEAR: wgpu::Color = wgpu::Color {
    r: 0.11,
    g: 0.12,
    b: 0.14,
    a: 1.0,
};
const DEFAULT_WIDTH: u32 = 1920;
const DEFAULT_HEIGHT: u32 = 1080;
const THUMB_WIDTH: u32 = 32;
const THUMB_HEIGHT: u32 = 18;
const MASK_THRESHOLD: u8 = 8;
const VIEW_NAMES: [&str; 4] = ["front", "side", "back", "close-up"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Layout {
    Split,
    Sheet,
}

impl Layout {
    fn name(self) -> &'static str {
        match self {
            Self::Split => "split",
            Self::Sheet => "sheet",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    Front,
    Side,
    Back,
    CloseUp,
}

impl View {
    fn parse(name: &str) -> Option<Self> {
        match name {
            "front" => Some(Self::Front),
            "side" => Some(Self::Side),
            "back" => Some(Self::Back),
            "close-up" | "closeup" => Some(Self::CloseUp),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Front => "front",
            Self::Side => "side",
            Self::Back => "back",
            Self::CloseUp => "close-up",
        }
    }
}

#[derive(Debug)]
struct Options {
    presets_dir: PathBuf,
    labels: Option<PathBuf>,
    out_dir: PathBuf,
    width: u32,
    height: u32,
    samples: u32,
    views: Vec<View>,
    only: Option<Vec<String>>,
    contact_sheet: PathBuf,
    metrics: PathBuf,
    thumbnails: PathBuf,
    save_views: bool,
    layout: Layout,
}

impl Options {
    fn parse() -> Result<Self, String> {
        let mut options = Self {
            presets_dir: PathBuf::from("assets/characters/hair-presets"),
            labels: Some(PathBuf::from("tools/hair-constructor/preset-labels.json")),
            out_dir: PathBuf::from("/tmp/voxy-hair-gallery"),
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            samples: 4,
            views: vec![View::Front, View::Side, View::Back, View::CloseUp],
            only: None,
            contact_sheet: PathBuf::new(),
            metrics: PathBuf::new(),
            thumbnails: PathBuf::new(),
            save_views: true,
            layout: Layout::Split,
        };
        let mut arguments = std::env::args().skip(1);
        while let Some(argument) = arguments.next() {
            let mut value = || {
                arguments
                    .next()
                    .ok_or_else(|| format!("{argument} requires a value"))
            };
            match argument.as_str() {
                "--presets-dir" => options.presets_dir = PathBuf::from(value()?),
                "--labels" => {
                    let path = value()?;
                    options.labels = (path != "none").then(|| PathBuf::from(path));
                }
                "--out-dir" => options.out_dir = PathBuf::from(value()?),
                "--width" => options.width = parse_dimension(&value()?, "--width")?,
                "--height" => options.height = parse_dimension(&value()?, "--height")?,
                "--samples" => {
                    let samples = parse_dimension(&value()?, "--samples")?;
                    if samples != 1 && samples != 4 {
                        return Err("--samples must be 1 or 4".to_owned());
                    }
                    options.samples = samples;
                }
                "--views" => options.views = parse_views(&value()?)?,
                "--only" => {
                    options.only = Some(
                        value()?
                            .split(',')
                            .filter(|item| !item.trim().is_empty())
                            .map(|item| item.trim().to_owned())
                            .collect(),
                    );
                }
                "--contact-sheet" => options.contact_sheet = PathBuf::from(value()?),
                "--metrics" => options.metrics = PathBuf::from(value()?),
                "--thumbnails" => options.thumbnails = PathBuf::from(value()?),
                "--layout" => {
                    options.layout = match value()?.as_str() {
                        "split" => Layout::Split,
                        "sheet" => Layout::Sheet,
                        other => {
                            return Err(format!("--layout expects split|sheet, got {other:?}"));
                        }
                    };
                }
                "--no-views" => options.save_views = false,
                "--help" | "-h" => return Err(help_text().to_owned()),
                other => return Err(format!("unknown argument: {other}\n\n{}", help_text())),
            }
        }
        if !(64..=4096).contains(&options.width) || !(64..=4096).contains(&options.height) {
            return Err("--width and --height must be in 64..=4096".to_owned());
        }
        if options.width.saturating_mul(options.height) > 8_294_400 {
            return Err("render target must not exceed 4096x2025 pixels".to_owned());
        }
        if options.contact_sheet.as_os_str().is_empty() {
            options.contact_sheet = options.out_dir.join("contact-sheet.png");
        }
        if options.metrics.as_os_str().is_empty() {
            options.metrics = options.out_dir.join("metrics.json");
        }
        if options.thumbnails.as_os_str().is_empty() {
            options.thumbnails = options.out_dir.join("thumbnails.json");
        }
        Ok(options)
    }
}

fn help_text() -> &'static str {
    "hair_gallery [--presets-dir DIR] [--labels FILE|none] [--out-dir DIR] \
     [--width N] [--height N] [--samples 1|4] [--views front,side,back,close-up] \
     [--only a,b] [--layout split|sheet] [--contact-sheet FILE] [--metrics FILE] \
     [--thumbnails FILE] [--no-views]"
}

fn parse_dimension(text: &str, name: &str) -> Result<u32, String> {
    text.parse::<u32>()
        .map_err(|_| format!("{name} expects a positive integer, got {text:?}"))
}

fn parse_views(text: &str) -> Result<Vec<View>, String> {
    let mut views = Vec::new();
    for name in text.split(',') {
        let view = View::parse(name.trim()).ok_or_else(|| {
            format!(
                "unknown view {name:?}; expected one of {}",
                VIEW_NAMES.join(", ")
            )
        })?;
        if !views.contains(&view) {
            views.push(view);
        }
    }
    if views.is_empty() {
        return Err("--views must name at least one view".to_owned());
    }
    Ok(views)
}

#[derive(Clone, Debug, Default)]
struct LabelMeta {
    title: String,
    description: String,
}

#[derive(Debug)]
struct PresetEntry {
    id: String,
    text: String,
    file_blake3: String,
    raw: serde_json::Value,
    meta: LabelMeta,
}

fn load_labels(
    path: Option<&Path>,
) -> Result<BTreeMap<String, LabelMeta>, Box<dyn std::error::Error>> {
    let Some(path) = path else {
        return Ok(BTreeMap::new());
    };
    if !path.exists() {
        return Err(format!("labels file does not exist: {}", path.display()).into());
    }
    let value: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path)?)?;
    let object = value
        .as_object()
        .ok_or("labels file must contain a JSON object")?;
    let mut labels = BTreeMap::new();
    for (id, meta) in object {
        let title = meta
            .get("title")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let description = meta
            .get("description")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned();
        labels.insert(id.clone(), LabelMeta { title, description });
    }
    Ok(labels)
}

fn load_presets(
    options: &Options,
    labels: &BTreeMap<String, LabelMeta>,
) -> Result<Vec<PresetEntry>, Box<dyn std::error::Error>> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&options.presets_dir)?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect();
    paths.sort();
    let mut presets = Vec::new();
    for path in paths {
        let id = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .ok_or_else(|| format!("invalid preset file name: {}", path.display()))?
            .to_owned();
        if let Some(only) = &options.only
            && !only.contains(&id)
        {
            continue;
        }
        let bytes = std::fs::read(&path)?;
        let text = std::str::from_utf8(&bytes)
            .map_err(|error| format!("preset {id}: not UTF-8: {error}"))?
            .to_owned();
        let raw: serde_json::Value = serde_json::from_str(&text)
            .map_err(|error| format!("preset {id}: invalid JSON: {error}"))?;
        if !raw.is_object() {
            return Err(format!("preset {id}: expected a JSON object").into());
        }
        HairParameters::from_json(&text)
            .map_err(|error| format!("preset {id}: invalid hair parameters: {error}"))?;
        let meta = labels.get(&id).cloned().unwrap_or_default();
        presets.push(PresetEntry {
            id,
            text,
            file_blake3: blake3::hash(&bytes).to_hex().to_string(),
            raw,
            meta,
        });
    }
    if presets.is_empty() {
        return Err(format!("no presets found in {}", options.presets_dir.display()).into());
    }
    Ok(presets)
}

fn camera_for(view: View, aspect: f32) -> SceneCamera {
    let (eye, target, fov_degrees) = match view {
        View::Front => (
            Vec3::new(0.0, 0.60, 1.32),
            Vec3::new(0.0, 0.57, 0.03),
            34.0_f32,
        ),
        View::Side => (
            Vec3::new(1.32, 0.60, 0.03),
            Vec3::new(0.0, 0.57, 0.03),
            34.0_f32,
        ),
        View::Back => (
            Vec3::new(0.0, 0.60, -1.32),
            Vec3::new(0.0, 0.57, 0.0),
            34.0_f32,
        ),
        View::CloseUp => (
            Vec3::new(0.14, 0.75, 0.66),
            Vec3::new(0.0, 0.71, 0.03),
            32.0_f32,
        ),
    };
    SceneCamera {
        eye,
        target,
        up: Vec3::Y,
        projection: SceneProjection::Perspective {
            vertical_fov: fov_degrees.to_radians(),
            aspect,
            near: 0.01,
            far: 10.0,
        },
    }
}

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: SceneRenderer,
    color: wgpu::Texture,
    depth: Option<wgpu::Texture>,
    msaa_color: Option<wgpu::Texture>,
    msaa_depth: Option<wgpu::Texture>,
    texture: voxy_render::SceneTexture,
    readback: wgpu::Buffer,
    padded_row: u32,
    width: u32,
    height: u32,
    adapter: String,
    backend: String,
}

impl Gpu {
    fn new(width: u32, height: u32, samples: u32) -> Result<Self, Box<dyn std::error::Error>> {
        let instance = GraphicsOptions::default().create_instance();
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))?;
        let info = adapter.get_info();
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))?;
        let mut renderer = if samples == 4 {
            SceneRenderer::new_msaa4(&device, wgpu::TextureFormat::Rgba8UnormSrgb)
        } else {
            SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8UnormSrgb)
        };
        pollster::block_on(renderer.reload_shader(&device, female_eyes::MATERIAL_SHADER))?;
        let texture = renderer.upload_texture_with_sampling(
            &device,
            &queue,
            female_complexion::WIDTH,
            female_complexion::SIZE,
            female_complexion::atlas(),
            TextureSampling {
                min_filter: TextureFilter::Linear,
                mag_filter: TextureFilter::Linear,
                ..Default::default()
            },
        )?;
        let color = renderer_target(
            &device,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            width,
            height,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            "gallery color",
        );
        let (depth, msaa_color, msaa_depth) = if samples == 4 {
            let msaa_color = multisample_target(
                &device,
                wgpu::TextureFormat::Rgba8UnormSrgb,
                width,
                height,
                "gallery msaa color",
            );
            let msaa_depth = multisample_target(
                &device,
                wgpu::TextureFormat::Depth32Float,
                width,
                height,
                "gallery msaa depth",
            );
            (None, Some(msaa_color), Some(msaa_depth))
        } else {
            let depth = renderer_target(
                &device,
                wgpu::TextureFormat::Depth32Float,
                width,
                height,
                wgpu::TextureUsages::RENDER_ATTACHMENT,
                "gallery depth",
            );
            (Some(depth), None, None)
        };
        let padded_row = (width * 4).div_ceil(256) * 256;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gallery readback"),
            size: u64::from(padded_row) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Ok(Self {
            device,
            queue,
            renderer,
            color,
            depth,
            msaa_color,
            msaa_depth,
            texture,
            readback,
            padded_row,
            width,
            height,
            adapter: info.name,
            backend: format!("{:?}", info.backend),
        })
    }

    fn submit_draws(
        &self,
        transform: Option<&SceneTransform>,
        body: Option<&SceneGeometry>,
        hair: Option<&SceneGeometry>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut draws = Vec::with_capacity(2);
        if let (Some(transform), Some(body)) = (transform, body) {
            draws.push(SceneDraw {
                geometry: body,
                texture: &self.texture,
                transform,
                overlay: false,
            });
        }
        if let (Some(transform), Some(hair)) = (transform, hair) {
            draws.push(SceneDraw {
                geometry: hair,
                texture: &self.texture,
                transform,
                overlay: false,
            });
        }
        let color_view = self
            .color
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        if let (Some(msaa_color), Some(msaa_depth)) = (&self.msaa_color, &self.msaa_depth) {
            self.renderer.encode_msaa4(
                &mut encoder,
                &msaa_color.create_view(&wgpu::TextureViewDescriptor::default()),
                &msaa_depth.create_view(&wgpu::TextureViewDescriptor::default()),
                &color_view,
                STUDIO_CLEAR,
                &draws,
            )?;
        } else {
            let depth = self.depth.as_ref().ok_or("missing depth target")?;
            self.renderer.encode(
                &mut encoder,
                &color_view,
                &depth.create_view(&wgpu::TextureViewDescriptor::default()),
                STUDIO_CLEAR,
                &draws,
            );
        }
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.color,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &self.readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.padded_row),
                    rows_per_image: Some(self.height),
                },
            },
            self.color.size(),
        );
        self.queue.submit([encoder.finish()]);
        Ok(())
    }

    fn read_color(&self) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let slice = self.readback.slice(..);
        let (sender, receiver) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        self.device.poll(wgpu::PollType::wait_indefinitely())?;
        receiver.recv()??;
        let mapped = slice.get_mapped_range()?;
        let row_bytes = (self.width * 4) as usize;
        let mut rgba = Vec::with_capacity(row_bytes * self.height as usize);
        for y in 0..self.height as usize {
            let start = y * self.padded_row as usize;
            rgba.extend_from_slice(&mapped[start..start + row_bytes]);
        }
        drop(mapped);
        self.readback.unmap();
        Ok(rgba)
    }

    fn render(
        &self,
        transform: &SceneTransform,
        body: Option<&SceneGeometry>,
        hair: &SceneGeometry,
    ) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        self.submit_draws(Some(transform), body, Some(hair))?;
        self.read_color()
    }

    fn probe_background(&self) -> Result<[u8; 3], Box<dyn std::error::Error>> {
        self.submit_draws(None, None, None)?;
        let pixels = self.read_color()?;
        Ok([pixels[0], pixels[1], pixels[2]])
    }

    fn render_view(
        &self,
        body: &SceneGeometry,
        hair: &SceneGeometry,
        view: View,
    ) -> Result<(Vec<u8>, Vec<u8>), Box<dyn std::error::Error>> {
        let camera = camera_for(view, self.width as f32 / self.height as f32);
        let transform = self
            .renderer
            .create_transform(&self.device, camera.view_projection()?)?;
        transform.update_view_position(&self.queue, camera.eye)?;
        // The first combined body+hair draw after a geometry/pipeline upload can
        // differ from later draws in a handful of pixels on Metal (observed
        // 1-10 pixels, max channel delta <= 17, body+hair only; geometry hash and
        // hair-only pass are bit-identical). Discard one warm-up combined pass so
        // captured frames and evidence are byte-reproducible.
        let _warm_up = self.render(&transform, Some(body), hair)?;
        let normal = self.render(&transform, Some(body), hair)?;
        let hair_only = self.render(&transform, None, hair)?;
        Ok((normal, hair_only))
    }
}

fn multisample_target(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
    label: &str,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 4,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    })
}

fn renderer_target(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
    usage: wgpu::TextureUsages,
    label: &str,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

#[derive(Debug, Serialize)]
struct LuminanceMetrics {
    mean: f64,
    p10: f64,
    p50: f64,
    p90: f64,
    p99: f64,
    max: f64,
}

#[derive(Debug, Serialize)]
struct HighlightMetrics {
    fraction_over_0_5: f64,
    fraction_over_0_8: f64,
    clipped_fraction: f64,
}

#[derive(Debug, Serialize)]
struct SilhouetteMetrics {
    bbox_px: [u32; 4],
    bbox_normalized: [f64; 4],
    width_px: u32,
    height_px: u32,
    centroid_normalized: [f64; 2],
    density: f64,
    frame_margin_px: u32,
    touches_frame: bool,
}

#[derive(Debug, Serialize)]
struct ViewMetrics {
    file: String,
    blake3: String,
    coverage: f64,
    hair_pixels: u64,
    luminance: LuminanceMetrics,
    highlights: HighlightMetrics,
    silhouette: SilhouetteMetrics,
}

#[derive(Debug, Serialize)]
struct PresetMetrics {
    id: String,
    title: String,
    description: String,
    style: String,
    length_m: f64,
    eumelanin: f64,
    pheomelanin: f64,
    gray: f64,
    preset_file_blake3: String,
    parameters_blake3: String,
    mesh_blake3: String,
    views: BTreeMap<String, ViewMetrics>,
}

#[derive(Debug, Serialize)]
struct MetricsFile {
    schema: u32,
    tool: &'static str,
    width: u32,
    height: u32,
    layout: &'static str,
    background_srgb: [u8; 3],
    mask_threshold: u8,
    adapter: String,
    backend: String,
    views: Vec<&'static str>,
    presets: Vec<PresetMetrics>,
}

fn round_to(value: f64, digits: i32) -> f64 {
    let factor = 10f64.powi(digits);
    let rounded = (value * factor).round() / factor;
    if rounded == 0.0 { 0.0 } else { rounded }
}

fn background_srgb() -> [u8; 3] {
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

fn hair_mask(rgba: &[u8], background: [u8; 3]) -> Vec<bool> {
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

fn srgb_to_linear(channel: u8) -> f64 {
    let value = f64::from(channel) / 255.0;
    if value <= 0.040_45 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance_metrics(normal: &[u8], mask: &[bool]) -> (LuminanceMetrics, HighlightMetrics) {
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

fn silhouette_metrics(mask: &[bool], width: u32, height: u32) -> (u64, SilhouetteMetrics) {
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

fn compute_view_metrics(
    normal: &[u8],
    hair_only: &[u8],
    width: u32,
    height: u32,
    background: [u8; 3],
    file: &str,
    blake3: String,
) -> ViewMetrics {
    let mask = hair_mask(hair_only, background);
    let (hair_pixels, silhouette) = silhouette_metrics(&mask, width, height);
    let (luminance, highlights) = luminance_metrics(normal, &mask);
    ViewMetrics {
        file: file.to_owned(),
        blake3,
        coverage: round_to(hair_pixels as f64 / f64::from(width * height), 6),
        hair_pixels,
        luminance,
        highlights,
        silhouette,
    }
}

fn downscale_box(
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

fn thumbnail_rgb(normal: &[u8], width: u32, height: u32) -> Vec<u8> {
    downscale_box(normal, width, height, THUMB_WIDTH, THUMB_HEIGHT)
}

fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

fn save_png(
    path: &Path,
    pixels: &[u8],
    width: u32,
    height: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    save_png_with(path, pixels, width, height, image::ExtendedColorType::Rgba8)
}

fn save_png_rgb(
    path: &Path,
    pixels: &[u8],
    width: u32,
    height: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    save_png_with(path, pixels, width, height, image::ExtendedColorType::Rgb8)
}

fn save_png_with(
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

fn upload_preset_geometry(
    gpu: &Gpu,
    mesh: &voxy_render::SceneMesh,
) -> Result<(SceneGeometry, SceneGeometry), Box<dyn std::error::Error>> {
    let (body_indices, hair_indices) = partition_hair(mesh)?;
    let mut partitions = gpu
        .renderer
        .upload_shared_mesh_partitions(&gpu.device, mesh)?;
    let mut hair = partitions.pop().ok_or("missing hair geometry partition")?;
    let mut body = partitions.pop().ok_or("missing body geometry partition")?;
    body.update_index_partition(&gpu.queue, &body_indices)?;
    hair.update_index_partition(&gpu.queue, &hair_indices)?;
    pollster::block_on(gpu.renderer.set_geometry_opaque_shader(
        &gpu.device,
        &mut hair,
        voxy_demos::FEMALE_HAIR_MATERIAL_SHADER,
    ))?;
    Ok((body, hair))
}

fn contact_label(entry: &PresetEntry) -> String {
    let style = entry
        .raw
        .get("style")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("?");
    let length = entry
        .raw
        .get("length_m")
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(0.0);
    format!(
        "{}  STYLE={}  LENGTH={:.2}M",
        entry.id.to_uppercase(),
        style.to_uppercase(),
        length
    )
}

fn preset_metrics(
    entry: &PresetEntry,
    parameters_blake3: String,
    mesh_blake3: String,
    views: BTreeMap<String, ViewMetrics>,
) -> PresetMetrics {
    let style = entry
        .raw
        .get("style")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_owned();
    let value = |key: &str| {
        entry
            .raw
            .get(key)
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.0)
    };
    PresetMetrics {
        id: entry.id.clone(),
        title: if entry.meta.title.is_empty() {
            entry.id.clone()
        } else {
            entry.meta.title.clone()
        },
        description: entry.meta.description.clone(),
        style,
        length_m: round_to(value("length_m"), 4),
        eumelanin: round_to(value("eumelanin"), 4),
        pheomelanin: round_to(value("pheomelanin"), 4),
        gray: round_to(value("gray"), 4),
        preset_file_blake3: entry.file_blake3.clone(),
        parameters_blake3,
        mesh_blake3,
        views,
    }
}

struct PresetRender {
    metrics: PresetMetrics,
    thumbnails: BTreeMap<String, String>,
    contact_row: ContactRow,
}

fn save_preset_sheet(
    options: &Options,
    entry: &PresetEntry,
    views: &mut BTreeMap<String, ViewMetrics>,
    cells: &[Vec<u8>],
) -> Result<(), Box<dyn std::error::Error>> {
    let columns = if options.views.len() <= 2 {
        options.views.len()
    } else {
        2
    };
    let view_names: Vec<String> = options
        .views
        .iter()
        .map(|view| view.name().to_owned())
        .collect();
    let (sheet, sheet_width, sheet_height) = sheet::compose_preset_sheet(
        cells,
        &view_names,
        options.width / 2,
        options.height / 2,
        columns,
    );
    let path = options.out_dir.join(format!("sheets/{}.png", entry.id));
    save_png_rgb(&path, &sheet, sheet_width, sheet_height)?;
    let sheet_digest = blake3::hash(&std::fs::read(&path)?).to_hex().to_string();
    for metrics in views.values_mut() {
        metrics.blake3.clone_from(&sheet_digest);
    }
    Ok(())
}

fn render_preset(
    gpu: &Gpu,
    demo: &mut FemaleDemo,
    entry: &PresetEntry,
    options: &Options,
    background: [u8; 3],
) -> Result<PresetRender, Box<dyn std::error::Error>> {
    let parameters = HairParameters::from_json(&entry.text)
        .map_err(|error| format!("preset {}: {error}", entry.id))?;
    let canonical = serde_json::to_string(&parameters.to_json())
        .map_err(|error| format!("preset {}: {error}", entry.id))?;
    let parameters_blake3 = blake3::hash(canonical.as_bytes()).to_hex().to_string();
    demo.set_hair_parameters(parameters)
        .map_err(|error| format!("preset {}: {error}", entry.id))?;
    let mesh = demo.mesh()?;
    let mut mesh_hasher = blake3::Hasher::new();
    mesh_hasher.update(bytemuck::cast_slice(mesh.vertices()));
    mesh_hasher.update(bytemuck::cast_slice(mesh.indices()));
    let mesh_blake3 = mesh_hasher.finalize().to_hex().to_string();
    let (body, hair) = upload_preset_geometry(gpu, &mesh)?;
    let mut views = BTreeMap::new();
    let mut thumbnails = BTreeMap::new();
    let mut contact_thumbs = Vec::new();
    let mut cells = Vec::new();
    let cell_width = options.width / options.views.len() as u32;
    let cell_height = (cell_width * options.height / options.width).max(1);
    for &view in &options.views {
        let (normal, hair_only) = gpu.render_view(&body, &hair, view)?;
        let relative = match options.layout {
            Layout::Split => format!("views/{}-{}.png", entry.id, view.name()),
            Layout::Sheet => format!("sheets/{}.png", entry.id),
        };
        let digest = if options.layout == Layout::Split && options.save_views {
            save_png(
                &options.out_dir.join(&relative),
                &normal,
                options.width,
                options.height,
            )?;
            let bytes = std::fs::read(options.out_dir.join(&relative))?;
            blake3::hash(&bytes).to_hex().to_string()
        } else {
            blake3::hash(&normal).to_hex().to_string()
        };
        views.insert(
            view.name().to_owned(),
            compute_view_metrics(
                &normal,
                &hair_only,
                options.width,
                options.height,
                background,
                &relative,
                digest,
            ),
        );
        if options.save_views {
            thumbnails.insert(
                view.name().to_owned(),
                hex(&thumbnail_rgb(&normal, options.width, options.height)),
            );
            contact_thumbs.push(downscale_box(
                &normal,
                options.width,
                options.height,
                cell_width,
                cell_height,
            ));
            if options.layout == Layout::Sheet {
                cells.push(downscale_box(
                    &normal,
                    options.width,
                    options.height,
                    options.width / 2,
                    options.height / 2,
                ));
            }
        }
    }
    if options.layout == Layout::Sheet && options.save_views {
        save_preset_sheet(options, entry, &mut views, &cells)?;
    }
    Ok(PresetRender {
        metrics: preset_metrics(entry, parameters_blake3, mesh_blake3, views),
        thumbnails,
        contact_row: ContactRow {
            label: contact_label(entry),
            thumbs: contact_thumbs,
        },
    })
}

fn write_contact_outputs(
    options: &Options,
    rows: &[ContactRow],
    thumbnails: serde_json::Map<String, serde_json::Value>,
) -> Result<(), Box<dyn std::error::Error>> {
    let view_names: Vec<String> = options
        .views
        .iter()
        .map(|view| view.name().to_owned())
        .collect();
    let (sheet, sheet_width, sheet_height) =
        sheet::compose_contact_sheet(rows, &view_names, options.width, options.height);
    save_png_rgb(&options.contact_sheet, &sheet, sheet_width, sheet_height)?;
    let sheet_hash = blake3::hash(&std::fs::read(&options.contact_sheet)?)
        .to_hex()
        .to_string();
    println!(
        "CONTACT_SHEET file={} size={}x{} blake3={}",
        options.contact_sheet.display(),
        sheet_width,
        sheet_height,
        sheet_hash
    );
    let thumbnails_text = serde_json::to_string(&serde_json::Value::Object(thumbnails))?;
    std::fs::write(&options.thumbnails, format!("{thumbnails_text}\n"))?;
    Ok(())
}

fn run(options: &Options) -> Result<(), Box<dyn std::error::Error>> {
    let labels = load_labels(options.labels.as_deref())?;
    let presets = load_presets(options, &labels)?;
    let gpu = Gpu::new(options.width, options.height, options.samples)?;
    let background = gpu.probe_background()?;
    let expected_background = background_srgb();
    if background != expected_background {
        return Err(format!(
            "unexpected renderer clear colour: got {background:?}, expected {expected_background:?}"
        )
        .into());
    }
    println!(
        "HAIR GALLERY: adapter={} backend={} target={}x{} samples={} layout={} presets={} views={}",
        gpu.adapter,
        gpu.backend,
        options.width,
        options.height,
        options.samples,
        options.layout.name(),
        presets.len(),
        options
            .views
            .iter()
            .map(|view| view.name())
            .collect::<Vec<_>>()
            .join(",")
    );
    let mut demo = FemaleDemo::new()?;
    demo.animation_only = true;
    demo.simulate_hair = false;
    demo.show_hair = true;
    std::fs::create_dir_all(&options.out_dir)?;
    let mut metrics = Vec::new();
    let mut rows = Vec::new();
    let mut thumbnails = serde_json::Map::new();
    for entry in &presets {
        let started = std::time::Instant::now();
        let rendered = render_preset(&gpu, &mut demo, entry, options, background)?;
        let front = rendered.metrics.views.get("front");
        println!(
            "STYLE_PRESET id={} style={} length_m={:.2} coverage_front={} luminance_front={} elapsed_ms={}",
            rendered.metrics.id,
            rendered.metrics.style,
            rendered.metrics.length_m,
            front.map_or(0.0, |view| view.coverage),
            front.map_or(0.0, |view| view.luminance.mean),
            started.elapsed().as_millis()
        );
        metrics.push(rendered.metrics);
        if options.save_views {
            rows.push(rendered.contact_row);
            let mut per_view = serde_json::Map::new();
            for (view, value) in rendered.thumbnails {
                per_view.insert(view, serde_json::Value::String(value));
            }
            thumbnails.insert(entry.id.clone(), serde_json::Value::Object(per_view));
        }
    }
    if options.save_views {
        write_contact_outputs(options, &rows, thumbnails)?;
    }
    let file = MetricsFile {
        schema: 1,
        tool: "hair_gallery",
        width: options.width,
        height: options.height,
        layout: options.layout.name(),
        background_srgb: background,
        mask_threshold: MASK_THRESHOLD,
        adapter: gpu.adapter.clone(),
        backend: gpu.backend.clone(),
        views: options.views.iter().map(|view| view.name()).collect(),
        presets: metrics,
    };
    std::fs::write(
        &options.metrics,
        format!("{}\n", serde_json::to_string_pretty(&file)?),
    )?;
    println!(
        "HAIR GALLERY PASS: {} presets, metrics={}, out={}",
        file.presets.len(),
        options.metrics.display(),
        options.out_dir.display()
    );
    Ok(())
}

fn main() {
    let options = match Options::parse() {
        Ok(options) => options,
        Err(message) => {
            if message.starts_with("hair_gallery") {
                println!("{message}");
                return;
            }
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    if let Err(error) = run(&options) {
        eprintln!("HAIR GALLERY FAILED: {error}");
        std::process::exit(1);
    }
}
