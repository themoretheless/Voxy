//! Deterministic photoreal hairstyle gallery: rest pose + motion/settle dynamics.
//!
//! Renders every preset from `assets/characters/hair-presets/*.json` at 1920x1080
//! on the native Metal/wgpu renderer with the composed photoreal hair BSDF in four
//! views (front, side, back, close-up). Rest captures the canonical groom; motion
//! advances the real `FemaleDemo` (gravity + built-in air + relaxed rig idle) for
//! 1.0 s and captures four phases with stability/continuity metrics. Cameras fit
//! per style/view (`--framing auto`, union over rest and all phases). Evidence:
//! contact sheets, compact rest sheets, motion strips, 32x18 thumbnails,
//! metrics/provenance. Rendering is offscreen (no window/display); usage:
//!   cargo run --release -p voxy_app --example hair_gallery -- --out-dir DIR

use glam::Vec3;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;
use voxy_demos::female_complexion;
use voxy_demos::female_demo::FemaleDemo;
use voxy_demos::female_eyes;
use voxy_demos::full_model_worker::partition_hair;
use voxy_demos::hair_parameters::{HairParameters, HairSurfaceMaterial};
use voxy_render::{
    GraphicsOptions, SceneCamera, SceneDraw, SceneGeometry, SceneRenderer, SceneTransform,
    TextureFilter, TextureSampling,
};

#[path = "hair_gallery/dynamics.rs"]
mod dynamics;
#[path = "hair_gallery/framing.rs"]
mod framing;
#[path = "hair_gallery/metrics.rs"]
mod metrics;
#[path = "hair_gallery/motion.rs"]
mod motion;
#[path = "hair_gallery/sheet.rs"]
mod sheet;
#[path = "hair_gallery/util.rs"]
mod util;
use metrics::{
    MASK_THRESHOLD, MetricsFile, PresetMetrics, ViewMetrics, background_srgb, compute_view_metrics,
    downscale_box, hex, round_to, save_png, save_png_rgb, thumbnail_rgb,
};
use sheet::ContactRow;
use util::{contact_label, mesh_digest, relative_to_out};

const STUDIO_CLEAR: wgpu::Color = wgpu::Color {
    r: 0.11,
    g: 0.12,
    b: 0.14,
    a: 1.0,
};
const DEFAULT_WIDTH: u32 = 1920;
const DEFAULT_HEIGHT: u32 = 1080;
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
enum Mode {
    Rest,
    Both,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Self::Rest => "rest",
            Self::Both => "both",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DynamicsMode {
    Settle,
    Motion,
    Both,
}

impl DynamicsMode {
    fn name(self) -> &'static str {
        match self {
            Self::Settle => "settle",
            Self::Motion => "motion",
            Self::Both => "both",
        }
    }

    fn includes_settle(self) -> bool {
        matches!(self, Self::Settle | Self::Both)
    }

    fn includes_motion(self) -> bool {
        matches!(self, Self::Motion | Self::Both)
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
    rest_sheet_width: u32,
    mode: Mode,
    framing: framing::FramingMode,
    dynamics_ticks: usize,
    dynamics_dt: f64,
    dynamics_contact_sheet: PathBuf,
    dynamics_mode: DynamicsMode,
    motion_start: f64,
    motion_duration: f64,
    motion_phases: Vec<f64>,
    motion_contact_sheet: PathBuf,
    motion_strips_dir: PathBuf,
    motion_strips: bool,
}

impl Options {
    #[expect(
        clippy::too_many_lines,
        reason = "flat CLI parser keeps every flag and validation in one auditable table"
    )]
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
            rest_sheet_width: 1280,
            mode: Mode::Both,
            framing: framing::FramingMode::Auto,
            dynamics_ticks: dynamics::DEFAULT_TICKS,
            dynamics_dt: dynamics::DEFAULT_DT,
            dynamics_contact_sheet: PathBuf::new(),
            dynamics_mode: DynamicsMode::Motion,
            motion_start: dynamics::DEFAULT_MOTION_START_SECONDS,
            motion_duration: dynamics::DEFAULT_MOTION_DURATION_SECONDS,
            motion_phases: dynamics::DEFAULT_MOTION_PHASES.to_vec(),
            motion_contact_sheet: PathBuf::new(),
            motion_strips_dir: PathBuf::new(),
            motion_strips: true,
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
                "--rest-sheet-width" => {
                    let width = parse_dimension(&value()?, "--rest-sheet-width")?;
                    if width % 2 != 0 || !(640..=4096).contains(&width) {
                        return Err("--rest-sheet-width must be even and in 640..=4096".to_owned());
                    }
                    options.rest_sheet_width = width;
                }
                "--mode" => {
                    options.mode = match value()?.as_str() {
                        "rest" => Mode::Rest,
                        "both" => Mode::Both,
                        other => return Err(format!("--mode expects rest|both, got {other:?}")),
                    };
                }
                "--framing" => {
                    options.framing = match value()?.as_str() {
                        "auto" => framing::FramingMode::Auto,
                        "fixed" => framing::FramingMode::Fixed,
                        other => {
                            return Err(format!("--framing expects auto|fixed, got {other:?}"));
                        }
                    };
                }
                "--dynamics-mode" => {
                    options.dynamics_mode = match value()?.as_str() {
                        "settle" => DynamicsMode::Settle,
                        "motion" => DynamicsMode::Motion,
                        "both" => DynamicsMode::Both,
                        other => {
                            return Err(format!(
                                "--dynamics-mode expects settle|motion|both, got {other:?}"
                            ));
                        }
                    };
                }
                "--motion-start" => {
                    let start = value()?
                        .parse::<f64>()
                        .map_err(|_| "--motion-start expects seconds".to_owned())?;
                    if !start.is_finite() || !(0.0..=6.0).contains(&start) {
                        return Err("--motion-start must be in 0..=6 seconds".to_owned());
                    }
                    options.motion_start = start;
                }
                "--motion-duration" => {
                    let duration = value()?
                        .parse::<f64>()
                        .map_err(|_| "--motion-duration expects seconds".to_owned())?;
                    if !duration.is_finite() || !(0.2..=3.0).contains(&duration) {
                        return Err("--motion-duration must be in 0.2..=3.0 seconds".to_owned());
                    }
                    options.motion_duration = duration;
                }
                "--motion-phases" => {
                    let phases = value()?
                        .split(',')
                        .filter(|item| !item.trim().is_empty())
                        .map(|item| {
                            item.trim().parse::<f64>().map_err(|_| {
                                "--motion-phases expects comma-separated seconds".to_owned()
                            })
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                    options.motion_phases = phases;
                }
                "--motion-contact-sheet" => {
                    options.motion_contact_sheet = PathBuf::from(value()?);
                }
                "--motion-strips-dir" => {
                    options.motion_strips_dir = PathBuf::from(value()?);
                }
                "--no-motion-strips" => options.motion_strips = false,
                "--dynamics-ticks" => {
                    let ticks = value()?
                        .parse::<usize>()
                        .map_err(|_| "--dynamics-ticks expects a positive integer".to_owned())?;
                    if !(1..=600).contains(&ticks) {
                        return Err("--dynamics-ticks must be in 1..=600".to_owned());
                    }
                    options.dynamics_ticks = ticks;
                }
                "--dynamics-dt" => {
                    let dt = value()?
                        .parse::<f64>()
                        .map_err(|_| "--dynamics-dt expects seconds".to_owned())?;
                    if !dt.is_finite() || !(1.0 / 1000.0..=1.0 / 30.0).contains(&dt) {
                        return Err("--dynamics-dt must be in 0.001..=0.0333 seconds".to_owned());
                    }
                    options.dynamics_dt = dt;
                }
                "--dynamics-contact-sheet" => {
                    options.dynamics_contact_sheet = PathBuf::from(value()?);
                }
                "--no-views" => options.save_views = false,
                "--help" | "-h" => return Err(help_text().to_owned()),
                other => return Err(format!("unknown argument: {other}\n\n{}", help_text())),
            }
        }
        if !(64..=4096).contains(&options.width) || !(64..=4096).contains(&options.height) {
            return Err("--width and --height must be in 64..=4096".to_owned());
        }
        options.rest_sheet_width = options.rest_sheet_width.min(options.width);
        if !options.rest_sheet_width.is_multiple_of(2) {
            options.rest_sheet_width -= 1;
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
        if options.dynamics_contact_sheet.as_os_str().is_empty() {
            options.dynamics_contact_sheet = options.out_dir.join("dynamics/contact-sheet.png");
        }
        if options.motion_contact_sheet.as_os_str().is_empty() {
            options.motion_contact_sheet = options.out_dir.join("motion/contact-sheet.png");
        }
        if options.motion_strips_dir.as_os_str().is_empty() {
            options.motion_strips_dir = options.out_dir.join("motion/strips");
        }
        if options.mode == Mode::Both && options.dynamics_mode.includes_motion() {
            dynamics::MotionSpec::new(
                options.motion_start,
                options.motion_duration,
                options.dynamics_dt,
                &options.motion_phases,
            )?;
        }
        Ok(options)
    }
}

fn help_text() -> &'static str {
    "hair_gallery [--presets-dir DIR] [--labels FILE|none] [--out-dir DIR] \
     [--width N] [--height N] [--samples 1|4] [--views front,side,back,close-up] \
     [--only a,b] [--layout split|sheet] [--rest-sheet-width N] [--mode rest|both] [--framing auto|fixed] \
     [--dynamics-mode settle|motion|both] [--dynamics-ticks N] [--dynamics-dt SECONDS] \
     [--motion-start SECONDS] [--motion-duration SECONDS] [--motion-phases 0.2,0.5,0.8,1.0] \
     [--dynamics-contact-sheet FILE] [--motion-contact-sheet FILE] [--motion-strips-dir DIR] \
     [--no-motion-strips] [--contact-sheet FILE] [--metrics FILE] [--thumbnails FILE] [--no-views]"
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
        camera: SceneCamera,
    ) -> Result<(Vec<u8>, Vec<u8>), Box<dyn std::error::Error>> {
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

fn upload_preset_geometry(
    gpu: &Gpu,
    mesh: &voxy_render::SceneMesh,
    material: &HairSurfaceMaterial,
) -> Result<(SceneGeometry, SceneGeometry), Box<dyn std::error::Error>> {
    let (body_indices, hair_indices) = partition_hair(mesh)?;
    let mut partitions = gpu
        .renderer
        .upload_shared_mesh_partitions(&gpu.device, mesh)?;
    let mut hair = partitions.pop().ok_or("missing hair geometry partition")?;
    let mut body = partitions.pop().ok_or("missing body geometry partition")?;
    body.update_index_partition(&gpu.queue, &body_indices)?;
    hair.update_index_partition(&gpu.queue, &hair_indices)?;
    // Compose the BSDF constants from the preset's live material (roughness,
    // cuticle, AO/exposure, colour variation); recompute on every preset change.
    let shader = voxy_demos::hair_material_shader(material);
    pollster::block_on(
        gpu.renderer
            .set_geometry_opaque_shader(&gpu.device, &mut hair, &shader),
    )?;
    Ok((body, hair))
}

fn preset_metrics(
    entry: &PresetEntry,
    parameters_blake3: String,
    mesh_blake3: String,
    cameras: BTreeMap<String, framing::CameraInfo>,
    views: BTreeMap<String, ViewMetrics>,
    dynamics: Option<dynamics::DynamicsPresetMetrics>,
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
        cameras,
        views,
        dynamics,
        motion: None,
    }
}

#[derive(Clone, Copy)]
enum CaptureKind {
    Rest,
    Dynamics,
    Motion,
}

struct CaptureContext<'a> {
    gpu: &'a Gpu,
    options: &'a Options,
    background: [u8; 3],
    entry: &'a PresetEntry,
    material: &'a HairSurfaceMaterial,
}

struct Captured {
    views: BTreeMap<String, ViewMetrics>,
    cameras: BTreeMap<String, framing::CameraInfo>,
    contact_thumbs: Vec<Vec<u8>>,
    thumbnails: BTreeMap<String, String>,
}

type CameraPlan = BTreeMap<String, (SceneCamera, framing::CameraInfo)>;

/// Fits one camera per view to the union of all supplied guide sets.
///
/// Rest and dynamics captures in `--mode both` receive the same plan built from
/// the rest **and** settled guide positions, so both sheets, both contact
/// sheets and the motion-delta tables share identical cameras. In `--mode rest`
/// the union contains only the rest guides.
fn fit_cameras(
    views: &[View],
    width: u32,
    height: u32,
    mode: framing::FramingMode,
    guide_sets: &[&[Vec3]],
) -> CameraPlan {
    let aspect = width as f32 / height as f32;
    let mut plan = CameraPlan::new();
    for &view in views {
        let mut points = framing::framing_points(view, guide_sets.first().copied().unwrap_or(&[]));
        for other in guide_sets.iter().skip(1) {
            points.extend(framing::framing_points(view, other));
        }
        plan.insert(
            view.name().to_owned(),
            framing::camera(view, aspect, mode, &points),
        );
    }
    plan
}

#[expect(
    clippy::too_many_lines,
    reason = "single capture loop keeps rendering, file/metric handling and sheet composition in order"
)]
fn capture_views(
    ctx: &CaptureContext<'_>,
    mesh: &voxy_render::SceneMesh,
    cameras: &CameraPlan,
    kind: CaptureKind,
) -> Result<Captured, Box<dyn std::error::Error>> {
    let options = ctx.options;
    let (body, hair) = upload_preset_geometry(ctx.gpu, mesh, ctx.material)?;
    let view_names: Vec<String> = options
        .views
        .iter()
        .map(|view| view.name().to_owned())
        .collect();
    let cell_divisor = if matches!(kind, CaptureKind::Motion) {
        2 * options.views.len().max(1)
    } else {
        options.views.len().max(1)
    };
    let cell_width = options.width / cell_divisor as u32;
    let cell_height = (cell_width * options.height / options.width).max(1);
    let mut views = BTreeMap::new();
    let mut camera_infos = BTreeMap::new();
    let mut contact_thumbs = Vec::with_capacity(options.views.len());
    let mut thumbnails = BTreeMap::new();
    let mut cells = Vec::new();
    for &view in &options.views {
        let Some((camera, info)) = cameras.get(view.name()).copied() else {
            return Err(format!("missing camera for view {}", view.name()).into());
        };
        let (normal, hair_only) = ctx.gpu.render_view(&body, &hair, camera)?;
        let relative = match kind {
            CaptureKind::Rest => Some(match options.layout {
                Layout::Split => format!("views/{}-{}.png", ctx.entry.id, view.name()),
                Layout::Sheet => format!("sheets/{}.png", ctx.entry.id),
            }),
            CaptureKind::Dynamics | CaptureKind::Motion => None,
        };
        let digest = if let Some(relative) = &relative
            && matches!(kind, CaptureKind::Rest)
            && options.layout == Layout::Split
            && options.save_views
        {
            save_png(
                &options.out_dir.join(relative),
                &normal,
                options.width,
                options.height,
            )?;
            let bytes = std::fs::read(options.out_dir.join(relative))?;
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
                ctx.background,
                relative,
                digest,
            ),
        );
        camera_infos.insert(view.name().to_owned(), info);
        if options.save_views {
            if matches!(kind, CaptureKind::Rest) {
                thumbnails.insert(
                    view.name().to_owned(),
                    hex(&thumbnail_rgb(&normal, options.width, options.height)),
                );
                if options.layout == Layout::Sheet {
                    let sheet_cell_width = options.rest_sheet_width / 2;
                    let sheet_cell_height =
                        (sheet_cell_width * options.height / options.width).max(1);
                    cells.push(downscale_box(
                        &normal,
                        options.width,
                        options.height,
                        sheet_cell_width,
                        sheet_cell_height,
                    ));
                }
            }
            contact_thumbs.push(downscale_box(
                &normal,
                options.width,
                options.height,
                cell_width,
                cell_height,
            ));
        }
    }
    if matches!(kind, CaptureKind::Rest) && options.layout == Layout::Sheet && options.save_views {
        let columns = if options.views.len() <= 2 {
            options.views.len()
        } else {
            2
        };
        let sheet_cell_width = options.rest_sheet_width / 2;
        let sheet_cell_height = (sheet_cell_width * options.height / options.width).max(1);
        let (sheet, sheet_width, sheet_height) = sheet::compose_preset_sheet(
            &cells,
            &view_names,
            sheet_cell_width,
            sheet_cell_height,
            columns,
        );
        let path = options.out_dir.join(format!("sheets/{}.png", ctx.entry.id));
        save_png_rgb(&path, &sheet, sheet_width, sheet_height)?;
        let sheet_digest = blake3::hash(&std::fs::read(&path)?).to_hex().to_string();
        for metrics in views.values_mut() {
            metrics.blake3.clone_from(&sheet_digest);
        }
    }
    Ok(Captured {
        views,
        cameras: camera_infos,
        contact_thumbs,
        thumbnails,
    })
}

struct PresetRender {
    metrics: PresetMetrics,
    thumbnails: BTreeMap<String, String>,
    contact_row: ContactRow,
}

struct RestPrepared {
    parameters_blake3: String,
    material: HairSurfaceMaterial,
    mesh: voxy_render::SceneMesh,
    mesh_blake3: String,
    rest_guides: Vec<Vec3>,
}

fn prepare_rest(
    demo: &mut FemaleDemo,
    entry: &PresetEntry,
) -> Result<RestPrepared, Box<dyn std::error::Error>> {
    let parameters = HairParameters::from_json(&entry.text)
        .map_err(|error| format!("preset {}: {error}", entry.id))?;
    let canonical = serde_json::to_string(&parameters.to_json())
        .map_err(|error| format!("preset {}: {error}", entry.id))?;
    let parameters_blake3 = blake3::hash(canonical.as_bytes()).to_hex().to_string();
    demo.set_hair_parameters(parameters)
        .map_err(|error| format!("preset {}: {error}", entry.id))?;
    let material = demo.hair_surface_material();
    let mesh = demo.mesh()?;
    let mesh_blake3 = mesh_digest(&mesh);
    let frames = demo.gpu_hair_surface_frames();
    let rest_guides = dynamics::guide_positions(&frames);
    Ok(RestPrepared {
        parameters_blake3,
        material,
        mesh,
        mesh_blake3,
        rest_guides,
    })
}

fn render_rest(
    gpu: &Gpu,
    entry: &PresetEntry,
    options: &Options,
    background: [u8; 3],
    prepared: &RestPrepared,
    cameras: &CameraPlan,
) -> Result<PresetRender, Box<dyn std::error::Error>> {
    let ctx = CaptureContext {
        gpu,
        options,
        background,
        entry,
        material: &prepared.material,
    };
    let captured = capture_views(&ctx, &prepared.mesh, cameras, CaptureKind::Rest)?;
    Ok(PresetRender {
        metrics: preset_metrics(
            entry,
            prepared.parameters_blake3.clone(),
            prepared.mesh_blake3.clone(),
            captured.cameras,
            captured.views,
            None,
        ),
        thumbnails: captured.thumbnails,
        contact_row: ContactRow {
            label: contact_label(entry),
            thumbs: captured.contact_thumbs,
        },
    })
}

struct DynamicsRender {
    metrics: dynamics::DynamicsPresetMetrics,
    contact_row: ContactRow,
}

fn render_dynamics(
    gpu: &Gpu,
    demo: &mut FemaleDemo,
    entry: &PresetEntry,
    options: &Options,
    background: [u8; 3],
    settled: dynamics::SettledDynamics,
    cameras: &CameraPlan,
) -> Result<DynamicsRender, Box<dyn std::error::Error>> {
    let mesh = demo.mesh()?;
    let mesh_blake3 = mesh_digest(&mesh);
    let ctx = CaptureContext {
        gpu,
        options,
        background,
        entry,
        material: &settled.material,
    };
    let captured = capture_views(&ctx, &mesh, cameras, CaptureKind::Dynamics)?;
    Ok(DynamicsRender {
        metrics: dynamics::DynamicsPresetMetrics {
            admitted: settled.admitted,
            error: settled.error,
            mesh_blake3,
            cameras: captured.cameras,
            stability: settled.stability,
            views: captured.views,
        },
        contact_row: ContactRow {
            label: contact_label(entry),
            thumbs: captured.contact_thumbs,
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

fn write_dynamics_contact(
    options: &Options,
    rows: &[ContactRow],
) -> Result<(), Box<dyn std::error::Error>> {
    let view_names: Vec<String> = options
        .views
        .iter()
        .map(|view| view.name().to_owned())
        .collect();
    let (sheet, sheet_width, sheet_height) =
        sheet::compose_contact_sheet(rows, &view_names, options.width, options.height);
    save_png_rgb(
        &options.dynamics_contact_sheet,
        &sheet,
        sheet_width,
        sheet_height,
    )?;
    let sheet_hash = blake3::hash(&std::fs::read(&options.dynamics_contact_sheet)?)
        .to_hex()
        .to_string();
    println!(
        "DYNAMICS_CONTACT_SHEET file={} size={}x{} blake3={}",
        options.dynamics_contact_sheet.display(),
        sheet_width,
        sheet_height,
        sheet_hash
    );
    Ok(())
}

fn write_motion_contact(
    options: &Options,
    rows: &[ContactRow],
    spec: &dynamics::MotionSpec,
) -> Result<(), Box<dyn std::error::Error>> {
    let labels = spec.labels();
    let (sheet, sheet_width, sheet_height) =
        sheet::compose_motion_contact_sheet(rows, &labels, options.width, options.height);
    save_png_rgb(
        &options.motion_contact_sheet,
        &sheet,
        sheet_width,
        sheet_height,
    )?;
    let sheet_hash = blake3::hash(&std::fs::read(&options.motion_contact_sheet)?)
        .to_hex()
        .to_string();
    println!(
        "MOTION_CONTACT_SHEET file={} size={}x{} blake3={}",
        options.motion_contact_sheet.display(),
        sheet_width,
        sheet_height,
        sheet_hash
    );
    Ok(())
}

#[expect(
    clippy::too_many_lines,
    reason = "single preset orchestration loop; framing/capture/render helpers are separate"
)]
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
    let spec = dynamics::MotionSpec::new(
        options.motion_start,
        options.motion_duration,
        options.dynamics_dt,
        &options.motion_phases,
    )?;
    let settle_enabled = options.mode == Mode::Both && options.dynamics_mode.includes_settle();
    let motion_enabled = options.mode == Mode::Both && options.dynamics_mode.includes_motion();
    println!(
        "HAIR GALLERY: adapter={} backend={} target={}x{} samples={} layout={} mode={} dynamics_mode={} framing={} presets={} views={}",
        gpu.adapter,
        gpu.backend,
        options.width,
        options.height,
        options.samples,
        options.layout.name(),
        options.mode.name(),
        if options.mode == Mode::Rest {
            "none"
        } else {
            options.dynamics_mode.name()
        },
        options.framing.name(),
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
    let new_dynamics_demo = || -> Result<FemaleDemo, Box<dyn std::error::Error>> {
        let mut demo = FemaleDemo::new()?;
        demo.animation_only = false;
        demo.simulate_hair = true;
        demo.show_hair = true;
        demo.secondary_only = false;
        Ok(demo)
    };
    let mut dynamics_demo = if settle_enabled {
        Some(new_dynamics_demo()?)
    } else {
        None
    };
    let mut motion_demo = if motion_enabled {
        Some(new_dynamics_demo()?)
    } else {
        None
    };
    std::fs::create_dir_all(&options.out_dir)?;
    if options.save_views && motion_enabled && options.motion_strips {
        std::fs::create_dir_all(&options.motion_strips_dir)?;
    }
    let mut metrics = Vec::new();
    let mut rows = Vec::new();
    let mut dynamics_rows = Vec::new();
    let mut motion_rows = Vec::new();
    let mut motion_strips_written = 0usize;
    let mut thumbnails = serde_json::Map::new();
    for entry in &presets {
        let started = Instant::now();
        // Simulate first so the rest render, legacy settle capture and every
        // motion phase share one union camera plan (rest + all captured guides).
        let settled = if let Some(demo) = dynamics_demo.as_mut() {
            Some(dynamics::settle_dynamics(
                demo,
                &entry.id,
                &entry.text,
                options.dynamics_ticks,
                options.dynamics_dt,
            )?)
        } else {
            None
        };
        let motion_sim = if let Some(demo) = motion_demo.as_mut() {
            Some(dynamics::simulate_motion(
                demo,
                &entry.id,
                &entry.text,
                &spec,
            )?)
        } else {
            None
        };
        let motion_material = motion_demo.as_ref().map(FemaleDemo::hair_surface_material);
        let prepared = prepare_rest(&mut demo, entry)?;
        let mut guide_sets: Vec<&[Vec3]> = vec![&prepared.rest_guides];
        if let Some(settled) = &settled {
            guide_sets.push(&settled.settled_guides);
        }
        if let Some(simulation) = &motion_sim {
            for phase in &simulation.phases {
                guide_sets.push(&phase.guides);
            }
        }
        let cameras = fit_cameras(
            &options.views,
            options.width,
            options.height,
            options.framing,
            &guide_sets,
        );
        let rest_guides = prepared.rest_guides.clone();
        let rendered = render_rest(&gpu, entry, options, background, &prepared, &cameras)?;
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
        if options.save_views {
            rows.push(rendered.contact_row);
            let mut per_view = serde_json::Map::new();
            for (view, value) in rendered.thumbnails {
                per_view.insert(view, serde_json::Value::String(value));
            }
            thumbnails.insert(entry.id.clone(), serde_json::Value::Object(per_view));
        }
        let mut preset_metric = rendered.metrics;
        if let (Some(demo), Some(settled)) = (dynamics_demo.as_mut(), settled) {
            let dynamics =
                render_dynamics(&gpu, demo, entry, options, background, settled, &cameras)?;
            dynamics_rows.push(dynamics.contact_row);
            preset_metric.dynamics = Some(dynamics.metrics);
        }
        if let (Some(simulation), Some(material)) = (motion_sim, motion_material) {
            let rendered = motion::render_motion(
                &gpu,
                options,
                background,
                entry,
                &material,
                &rest_guides,
                simulation,
                &spec,
                &cameras,
            )?;
            if options.save_views && options.motion_strips {
                let path = options.motion_strips_dir.join(format!("{}.png", entry.id));
                save_png_rgb(
                    &path,
                    &rendered.strip,
                    rendered.strip_width,
                    rendered.strip_height,
                )?;
                motion_strips_written += 1;
            }
            if options.save_views {
                motion_rows.push(rendered.contact_row);
            }
            preset_metric.motion = Some(rendered.metrics);
        }
        metrics.push(preset_metric);
    }
    if options.save_views {
        write_contact_outputs(options, &rows, thumbnails)?;
        if settle_enabled {
            write_dynamics_contact(options, &dynamics_rows)?;
        }
        if motion_enabled {
            write_motion_contact(options, &motion_rows, &spec)?;
        }
    }
    let dynamics_config = settle_enabled
        .then(|| dynamics::DynamicsConfig::new(options.dynamics_ticks, options.dynamics_dt));
    let dynamics_contact_sheet =
        settle_enabled.then(|| relative_to_out(&options.out_dir, &options.dynamics_contact_sheet));
    let motion_config = motion_enabled.then(|| dynamics::MotionConfig::new(&spec));
    let motion_contact_sheet =
        motion_enabled.then(|| relative_to_out(&options.out_dir, &options.motion_contact_sheet));
    let motion_strips_dir = (motion_enabled && options.save_views && options.motion_strips)
        .then(|| relative_to_out(&options.out_dir, &options.motion_strips_dir));
    let file = MetricsFile {
        schema: 3,
        tool: "hair_gallery",
        mode: options.mode.name(),
        dynamics_mode: if options.mode == Mode::Rest {
            "none"
        } else {
            options.dynamics_mode.name()
        },
        framing: options.framing.name(),
        width: options.width,
        height: options.height,
        layout: options.layout.name(),
        background_srgb: background,
        mask_threshold: MASK_THRESHOLD,
        adapter: gpu.adapter.clone(),
        backend: gpu.backend.clone(),
        views: options.views.iter().map(|view| view.name()).collect(),
        dynamics_config,
        dynamics_contact_sheet,
        motion_config,
        motion_contact_sheet,
        motion_strips_dir,
        presets: metrics,
    };
    std::fs::write(
        &options.metrics,
        format!("{}\n", serde_json::to_string_pretty(&file)?),
    )?;
    println!(
        "HAIR GALLERY PASS: {} presets, motion_strips={}, metrics={}, out={}",
        file.presets.len(),
        motion_strips_written,
        options.metrics.display(),
        options.out_dir.display()
    );
    Ok(())
}

#[cfg(test)]
#[path = "hair_gallery/tests.rs"]
mod tests;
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
