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
#[path = "hair_gallery/options.rs"]
mod options;
#[path = "hair_gallery/outputs.rs"]
mod outputs;
#[path = "hair_gallery/sheet.rs"]
mod sheet;
#[path = "hair_gallery/util.rs"]
mod util;
use metrics::{
    MASK_THRESHOLD, MetricsFile, PresetMetrics, ViewMetrics, background_srgb, compute_view_metrics,
    downscale_box, hex, round_to, save_png, save_png_rgb, thumbnail_rgb,
};
use options::{Layout, Mode, Options, View};
use outputs::{write_contact_outputs, write_dynamics_contact, write_motion_contact};
use sheet::ContactRow;
use util::{
    contact_label, mesh_digest, motion_contact_sheet_path, motion_strips_dir_path, relative_to_out,
};

const STUDIO_CLEAR: wgpu::Color = wgpu::Color {
    r: 0.11,
    g: 0.12,
    b: 0.14,
    a: 1.0,
};
const DEFAULT_WIDTH: u32 = 1920;
const DEFAULT_HEIGHT: u32 = 1080;
const VIEW_NAMES: [&str; 4] = ["front", "side", "back", "close-up"];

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
        transform.update_scene_material(
            &self.queue,
            glam::Mat4::IDENTITY,
            [self.width as f32, self.height as f32, 1., 1.],
            [0., 0., 1., 0.],
        )?;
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
    let shader = voxy_demos::female_hair::ribbon_shader(
        &voxy_demos::HairMaterial::from_surface_material(material),
    );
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
        motions: BTreeMap::new(),
    }
}

#[derive(Clone, Copy)]
enum CaptureKind {
    Rest,
    Dynamics,
    Motion(dynamics::MotionProfile, usize),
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
    let cell_divisor = if matches!(kind, CaptureKind::Motion(..)) {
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
            // Rounded phase labels can coincide. Use the ordinal from the
            // profile's phase array for a lossless, reproducible comparison.
            CaptureKind::Motion(profile, phase) if options.save_views && options.motion_frames => {
                Some(format!(
                    "motion/{}/frames/{}-{phase:03}-{}.png",
                    profile.name(),
                    ctx.entry.id,
                    view.name()
                ))
            }
            CaptureKind::Dynamics | CaptureKind::Motion(..) => None,
        };
        let digest = if let Some(relative) = &relative
            && (matches!(kind, CaptureKind::Motion(..)) || options.layout == Layout::Split)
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
    let mesh = demo.mesh_with_hair_ribbons()?;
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
    let mesh = demo.mesh_with_hair_ribbons()?;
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
    let settle_enabled = options.mode == Mode::Both && options.dynamics_mode.includes_settle();
    let motion_enabled = options.mode == Mode::Both && options.dynamics_mode.includes_motion();
    let motion_specs: Vec<dynamics::MotionSpec> = if motion_enabled {
        options
            .motion_profiles
            .iter()
            .map(|profile| {
                let start = if *profile == dynamics::MotionProfile::Relaxed {
                    options.motion_start
                } else {
                    profile.start_time_seconds()
                };
                dynamics::MotionSpec::new(
                    *profile,
                    start,
                    options.motion_duration,
                    options.dynamics_dt,
                    &options.motion_phases,
                )
            })
            .collect::<Result<Vec<_>, _>>()?
    } else {
        Vec::new()
    };
    let profile_names = |profiles: &[dynamics::MotionProfile]| -> String {
        if profiles.is_empty() {
            "none".to_owned()
        } else {
            profiles
                .iter()
                .map(|profile| profile.name())
                .collect::<Vec<_>>()
                .join(",")
        }
    };
    println!(
        "HAIR GALLERY: adapter={} backend={} target={}x{} samples={} layout={} mode={} dynamics_mode={} motion_profiles={} motion_image_profiles={} framing={} presets={} views={}",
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
        if motion_enabled {
            profile_names(&options.motion_profiles)
        } else {
            "none".to_owned()
        },
        if motion_enabled {
            profile_names(&options.motion_image_profiles)
        } else {
            "none".to_owned()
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
    // Relaxed motion reuses one physical demo across presets (as in round 30);
    // walk/jog gait profiles construct a fresh animation_only+gait demo per
    // preset inside `simulate_motion` (enable_authored_gait requires t=0).
    let mut relaxed_motion_demo = if motion_enabled
        && options
            .motion_profiles
            .contains(&dynamics::MotionProfile::Relaxed)
    {
        Some(new_dynamics_demo()?)
    } else {
        None
    };
    std::fs::create_dir_all(&options.out_dir)?;
    if options.save_views && motion_enabled {
        for profile in &options.motion_image_profiles {
            if options.motion_strips {
                std::fs::create_dir_all(motion_strips_dir_path(&options.out_dir, *profile))?;
            }
            if options.motion_frames {
                let dir = util::motion_profile_dir(&options.out_dir, *profile);
                std::fs::create_dir_all(dir.join("frames"))?;
            }
        }
    }
    let mut metrics = Vec::new();
    let mut rows = Vec::new();
    let mut dynamics_rows = Vec::new();
    let mut motion_rows: BTreeMap<dynamics::MotionProfile, Vec<ContactRow>> = BTreeMap::new();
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
        let mut simulations = Vec::with_capacity(motion_specs.len());
        for spec in &motion_specs {
            let simulation = if spec.profile == dynamics::MotionProfile::Relaxed {
                dynamics::simulate_motion(
                    relaxed_motion_demo.as_mut(),
                    spec,
                    &entry.id,
                    &entry.text,
                )?
            } else {
                dynamics::simulate_motion(None, spec, &entry.id, &entry.text)?
            };
            simulations.push((spec.clone(), simulation));
        }
        let prepared = prepare_rest(&mut demo, entry)?;
        let mut guide_sets: Vec<&[Vec3]> = vec![&prepared.rest_guides];
        if let Some(settled) = &settled {
            guide_sets.push(&settled.settled_guides);
        }
        for (_, simulation) in &simulations {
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
        for (spec, simulation) in simulations {
            let profile = spec.profile;
            let image_profile = options.motion_image_profiles.contains(&profile);
            let rendered = motion::render_motion(
                &gpu,
                options,
                background,
                entry,
                simulation,
                &spec,
                &cameras,
                image_profile,
            )?;
            if image_profile && options.save_views && options.motion_strips {
                let path = motion_strips_dir_path(&options.out_dir, profile)
                    .join(format!("{}.png", entry.id));
                save_png_rgb(
                    &path,
                    &rendered.strip,
                    rendered.strip_width,
                    rendered.strip_height,
                )?;
                motion_strips_written += 1;
            }
            if image_profile && options.save_views {
                motion_rows
                    .entry(profile)
                    .or_default()
                    .push(rendered.contact_row);
            }
            preset_metric
                .motions
                .insert(profile.name().to_owned(), rendered.metrics);
        }
        metrics.push(preset_metric);
    }
    let mut motion_contact_sheets = BTreeMap::new();
    let mut motion_strips_dirs = BTreeMap::new();
    if options.save_views {
        write_contact_outputs(options, &rows, thumbnails)?;
        if settle_enabled {
            write_dynamics_contact(options, &dynamics_rows)?;
        }
        for spec in &motion_specs {
            let profile = spec.profile;
            if !options.motion_image_profiles.contains(&profile) {
                continue;
            }
            let sheet_path = motion_contact_sheet_path(&options.out_dir, profile);
            let rows_for = motion_rows.remove(&profile).unwrap_or_default();
            write_motion_contact(options, &rows_for, spec, &sheet_path, profile)?;
            motion_contact_sheets.insert(
                profile.name().to_owned(),
                relative_to_out(&options.out_dir, &sheet_path),
            );
            if options.motion_strips {
                motion_strips_dirs.insert(
                    profile.name().to_owned(),
                    relative_to_out(
                        &options.out_dir,
                        &motion_strips_dir_path(&options.out_dir, profile),
                    ),
                );
            }
        }
    }
    let dynamics_config = settle_enabled
        .then(|| dynamics::DynamicsConfig::new(options.dynamics_ticks, options.dynamics_dt));
    let dynamics_contact_sheet =
        settle_enabled.then(|| relative_to_out(&options.out_dir, &options.dynamics_contact_sheet));
    let motion_profiles: Vec<dynamics::MotionConfig> = motion_specs
        .iter()
        .map(dynamics::MotionConfig::new)
        .collect();
    let file = MetricsFile {
        schema: 4,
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
        motion_profiles,
        motion_image_profiles: options
            .motion_image_profiles
            .iter()
            .map(|profile| profile.name())
            .collect(),
        motion_contact_sheets,
        motion_strips_dirs,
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
