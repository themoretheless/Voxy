//! Hair-focused studio look-dev closeups (task-195, round 34).
//!
//! Renders 10 hair presets in 5 hair-focused studio views (back, side, crown,
//! detail/braid-ponytail, closeup) at 1920x1080 with 4x MSAA offscreen on
//! Metal, using the existing ribbon path and hair BSDF. A flat-grey baseline
//! render is compared A/B against the studio presentation: synthetic backdrop
//! gradient replaces the flat clear colour, then a gentle filmic tone/contrast,
//! soft vignette and deterministic low-amplitude grain are applied in image
//! space. No geometry, shading, hair physics or fake detail is added; the
//! result is stylised look-dev on a synthetic mannequin, NOT photorealistic
//! (see docs/hair-photorealism.md).
//!
//! Usage:
//!   cargo run --release -p voxy_app --example hair_lookdev -- \
//!       --out-dir docs/engine-status-2026-12-12/hair/lookdev
//!   cargo run --release -p voxy_app --example hair_lookdev -- --self-test
//!
//! The Python wrapper `tools/render_hair_lookdev.py` converts the licensed
//! reference JPEGs to a temporary PNG directory (sips, macOS), runs this
//! example, writes README/summary and validates provenance.

#![recursion_limit = "256"]

use args::Args;
use glam::{Mat4, Vec3};
use metrics::{rgb_to_rgba, rgba_to_rgb};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Instant;
use voxy_demos::female_complexion;
use voxy_demos::female_demo::FemaleDemo;
use voxy_demos::female_eye_surface::FemaleEyeSurface;
use voxy_demos::female_eyes;
use voxy_demos::full_model_worker::partition_hair;
use voxy_demos::hair_parameters::{HairParameters, HairSurfaceMaterial};
use voxy_render::{
    GraphicsOptions, SceneDraw, SceneGeometry, SceneRenderer, SceneTransform, TextureFilter,
    TextureSampling,
};

#[path = "hair_lookdev/args.rs"]
mod args;
#[path = "hair_lookdev/camera.rs"]
mod camera;
#[path = "hair_lookdev/metrics.rs"]
mod metrics;
#[path = "hair_lookdev/post.rs"]
mod post;
use refs::REFERENCES;
#[path = "hair_lookdev/provenance.rs"]
mod provenance;
#[path = "hair_lookdev/refs.rs"]
mod refs;
#[path = "hair_lookdev/sheet.rs"]
mod sheet;

const STUDIO_CLEAR: wgpu::Color = wgpu::Color {
    r: 0.11,
    g: 0.12,
    b: 0.14,
    a: 1.0,
};
const DEFAULT_WIDTH: u32 = 1920;
const DEFAULT_HEIGHT: u32 = 1080;
const DEFAULT_OUT: &str = "docs/engine-status-2026-12-12/hair/lookdev";
const DEFAULT_PRESETS: [&str; 10] = [
    "braid",
    "soft-waves",
    "high-ponytail",
    "bubble-ponytail",
    "wolf-cut",
    "chignon",
    "bob",
    "sleek-long",
    "curly",
    "ponytail-wrap",
];
const DEFAULT_FLAT_VIEWS: [&str; 2] = ["back", "closeup"];
const CONTACT_WIDTH: u32 = 1920;
const CONTACT_HEIGHT: u32 = 1080;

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
    /// Single-sample color attachment for the depth-only pass (never read back).
    depth_color: wgpu::Texture,
    /// Single-sample Depth32Float target (COPY_SRC) for the v3 DOF depth pass.
    depth_target: wgpu::Texture,
    depth_readback: wgpu::Buffer,
    depth_padded_row: u32,
    width: u32,
    height: u32,
    adapter: String,
    backend: String,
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

impl Gpu {
    #[expect(
        clippy::too_many_lines,
        reason = "GPU setup: device, MSAA and 1x depth targets, readback buffers, complexion atlas"
    )]
    fn new(
        width: u32,
        height: u32,
        samples: u32,
        complexion: &[u8],
    ) -> Result<Self, Box<dyn std::error::Error>> {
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
            complexion,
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
            "lookdev color",
        );
        let (depth, msaa_color, msaa_depth) = if samples == 4 {
            (
                None,
                Some(multisample_target(
                    &device,
                    wgpu::TextureFormat::Rgba8UnormSrgb,
                    width,
                    height,
                    "lookdev msaa color",
                )),
                Some(multisample_target(
                    &device,
                    wgpu::TextureFormat::Depth32Float,
                    width,
                    height,
                    "lookdev msaa depth",
                )),
            )
        } else {
            (
                Some(renderer_target(
                    &device,
                    wgpu::TextureFormat::Depth32Float,
                    width,
                    height,
                    wgpu::TextureUsages::RENDER_ATTACHMENT,
                    "lookdev depth",
                )),
                None,
                None,
            )
        };
        let padded_row = (width * 4).div_ceil(256) * 256;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lookdev readback"),
            size: u64::from(padded_row) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        // Round-36 v3: the MSAA depth attachment cannot be copied out, so a
        // separate single-sample depth pass (same renderer 1x pipelines, same
        // draws/camera/clear) renders into a COPY_SRC Depth32Float target that
        // is read back for the CoC DOF.
        let depth_color = renderer_target(
            &device,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            width,
            height,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
            "lookdev depth-pass color",
        );
        let depth_target = renderer_target(
            &device,
            wgpu::TextureFormat::Depth32Float,
            width,
            height,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            "lookdev depth target",
        );
        let depth_padded_row = (width * 4).div_ceil(256) * 256;
        let depth_readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lookdev depth readback"),
            size: u64::from(depth_padded_row) * u64::from(height),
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
            depth_color,
            depth_target,
            depth_readback,
            depth_padded_row,
            width,
            height,
            adapter: info.name,
            backend: format!("{:?}", info.backend),
        })
    }

    /// Renders one single-sample depth pass with the same renderer, geometry,
    /// camera, clear colour and draw set and reads back Depth32Float values.
    /// The offscreen SceneRenderer does not retain a depth buffer; this
    /// explicitly created 1x target is the only depth source for v3 DOF.
    fn render_depth(
        &self,
        body: Option<&SceneGeometry>,
        hair: &SceneGeometry,
        camera: &voxy_render::SceneCamera,
        eye: Option<&FemaleEyeSurface>,
    ) -> Result<Vec<f32>, Box<dyn std::error::Error>> {
        let transform = self
            .renderer
            .create_transform(&self.device, camera.view_projection()?)?;
        transform.update_view_position(&self.queue, camera.eye)?;
        transform.update_scene_material(
            &self.queue,
            Mat4::IDENTITY,
            [self.width as f32, self.height as f32, 1.0, 1.0],
            [0.0, 0.0, 1.0, 0.0],
        )?;
        let mut draws = Vec::with_capacity(6);
        if let Some(body) = body {
            draws.push(SceneDraw {
                geometry: body,
                texture: &self.texture,
                transform: &transform,
                overlay: false,
            });
        }
        draws.push(SceneDraw {
            geometry: hair,
            texture: &self.texture,
            transform: &transform,
            overlay: false,
        });
        if let Some(eye) = eye {
            eye.append_draws(&transform, &mut draws);
        }
        let color_view = self
            .depth_color
            .create_view(&wgpu::TextureViewDescriptor::default());
        let depth_view = self
            .depth_target
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        self.renderer
            .encode(&mut encoder, &color_view, &depth_view, STUDIO_CLEAR, &draws);
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.depth_target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::DepthOnly,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &self.depth_readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.depth_padded_row),
                    rows_per_image: Some(self.height),
                },
            },
            self.depth_target.size(),
        );
        self.queue.submit([encoder.finish()]);
        let slice = self.depth_readback.slice(..);
        let (sender, receiver) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        self.device.poll(wgpu::PollType::wait_indefinitely())?;
        receiver.recv()??;
        let mapped = slice.get_mapped_range()?;
        let row_bytes = (self.width * 4) as usize;
        let mut depth = Vec::with_capacity((self.width * self.height) as usize);
        for y in 0..self.height as usize {
            let start = y * self.depth_padded_row as usize;
            let row = &mapped[start..start + row_bytes];
            for c in row.chunks_exact(4) {
                depth.push(f32::from_le_bytes([c[0], c[1], c[2], c[3]]));
            }
        }
        drop(mapped);
        self.depth_readback.unmap();
        Ok(depth)
    }

    fn submit_draws(
        &self,
        transform: Option<&SceneTransform>,
        body: Option<&SceneGeometry>,
        hair: Option<&SceneGeometry>,
        eye: Option<&FemaleEyeSurface>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut draws = Vec::with_capacity(6);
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
        // Best available face path: generated eyes replace the legacy globes
        // (removed before upload); their draws use the generated sclera/iris
        // textures and the generated eye-surface shader.
        if let (Some(transform), Some(eye)) = (transform, eye) {
            eye.append_draws(transform, &mut draws);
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
        eye: Option<&FemaleEyeSurface>,
    ) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        self.submit_draws(Some(transform), body, Some(hair), eye)?;
        self.read_color()
    }

    fn probe_background(&self) -> Result<[u8; 3], Box<dyn std::error::Error>> {
        self.submit_draws(None, None, None, None)?;
        let pixels = self.read_color()?;
        Ok([pixels[0], pixels[1], pixels[2]])
    }

    fn render_view(
        &self,
        body: &SceneGeometry,
        hair: &SceneGeometry,
        camera: &voxy_render::SceneCamera,
        include_body: bool,
        eye: Option<&FemaleEyeSurface>,
    ) -> Result<(Vec<u8>, Vec<u8>), Box<dyn std::error::Error>> {
        let transform = self
            .renderer
            .create_transform(&self.device, camera.view_projection()?)?;
        transform.update_view_position(&self.queue, camera.eye)?;
        transform.update_scene_material(
            &self.queue,
            Mat4::IDENTITY,
            [self.width as f32, self.height as f32, 1.0, 1.0],
            [0.0, 0.0, 1.0, 0.0],
        )?;
        let body_draw = include_body.then_some(body);
        // Eyes are only drawn in the head-inclusive views; hair-only views keep
        // the generated eye draws out of the passes.
        let eye_draw = if include_body { eye } else { None };
        // The first combined draw after a pipeline upload can differ from later
        // draws on a handful of pixels (gallery observation); discard one
        // warm-up pass with the same draw set so frames are byte-reproducible.
        let _warm_up = self.render(&transform, body_draw, hair, eye_draw)?;
        let normal = self.render(&transform, body_draw, hair, eye_draw)?;
        let hair_only = self.render(&transform, None, hair, None)?;
        Ok((normal, hair_only))
    }
}

struct Preset {
    id: String,
    text: String,
    file_sha256: String,
    parameters_sha256: String,
}

fn load_presets(args: &Args) -> Result<Vec<Preset>, Box<dyn std::error::Error>> {
    let mut out = Vec::new();
    for id in DEFAULT_PRESETS {
        if let Some(only) = &args.only
            && !only.iter().any(|name| name == id)
        {
            continue;
        }
        let path = args.presets_dir.join(format!("{id}.json"));
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let parameters =
            HairParameters::from_json(&text).map_err(|e| format!("preset {id}: {e}"))?;
        let canonical = serde_json::to_string(&parameters.to_json())?;
        out.push(Preset {
            id: id.to_owned(),
            text,
            file_sha256: provenance::sha256_hex(std::fs::read(&path)?.as_slice()),
            parameters_sha256: provenance::sha256_hex(canonical.as_bytes()),
        });
    }
    if out.is_empty() {
        return Err("no presets selected".into());
    }
    Ok(out)
}

fn upload_preset(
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
    let shader = voxy_demos::female_hair::ribbon_shader(
        &voxy_demos::HairMaterial::from_surface_material(material),
    );
    pollster::block_on(
        gpu.renderer
            .set_geometry_opaque_shader(&gpu.device, &mut hair, &shader),
    )?;
    Ok((body, hair))
}

fn look_config() -> post::PortraitLook {
    post::PortraitLook::default()
}

#[expect(
    clippy::too_many_lines,
    reason = "single evidence driver: GPU setup, capture loop, sheets, references, metrics, provenance"
)]
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse().map_err(|e| -> Box<dyn std::error::Error> { e.into() })?;
    if args.self_test {
        post::self_test().map_err(|e| format!("post self-test: {e}"))?;
        post::self_test_v2().map_err(|e| format!("post v2 self-test: {e}"))?;
        post::self_test_v3().map_err(|e| format!("post v3 depth-DOF self-test: {e}"))?;
        camera::self_test().map_err(|e| format!("camera self-test: {e}"))?;
        metrics::self_test().map_err(|e| format!("metrics self-test: {e}"))?;
        println!("HAIR LOOKDEV SELF-TEST PASS: post/camera/metrics pure checks");
        return Ok(());
    }
    let started = Instant::now();
    let presets = load_presets(&args)?;
    // Best available face path: parameter-aware complexion atlas; generated eyes
    // are created per preset below; brows/lashes are part of the ribbon mesh.
    let mut demo = FemaleDemo::new()?;
    demo.animation_only = true;
    demo.simulate_hair = false;
    demo.show_hair = true;
    demo.show_complexion = true;
    demo.show_skin = false;
    let complexion = female_complexion::atlas_for_parameters(&demo.face_parameters);
    let gpu = Gpu::new(args.width, args.height, args.samples, &complexion)?;
    let background = gpu.probe_background()?;
    if background != post::BG_SRGB {
        return Err(format!(
            "unexpected clear colour {background:?}, expected {:?}",
            post::BG_SRGB
        )
        .into());
    }
    let aspect = args.width as f32 / args.height as f32;
    println!(
        "HAIR LOOKDEV: adapter={} backend={} target={}x{} samples={} presets={} views={} flat_views={} macro_presets={} post=studio-v36-depth-dof (v34 round-52 before frames kept) quality={}",
        gpu.adapter,
        gpu.backend,
        args.width,
        args.height,
        args.samples,
        presets.len(),
        args.views.join(","),
        args.flat_views.join(","),
        args.macro_presets.join(","),
        args.jpeg_quality
    );
    std::fs::create_dir_all(args.out_dir.join("frames"))?;
    std::fs::create_dir_all(args.out_dir.join("ab-flat"))?;
    std::fs::create_dir_all(args.out_dir.join("v34"))?;
    std::fs::create_dir_all(args.out_dir.join("dof"))?;
    std::fs::create_dir_all(args.out_dir.join("reference-boards"))?;
    let look = look_config();
    let doflook = post::DofLook::default();
    let backdrop = post::backdrop_portrait(args.width, args.height, &look);
    let cell_w = (CONTACT_WIDTH / args.views.len() as u32) & !1;
    let cell_h = (cell_w * args.height / args.width).max(1) & !1;
    let ab_cols: Vec<String> =
        if args.flat_views.len() == 2 && args.flat_views.iter().all(|v| args.views.contains(v)) {
            vec![
                format!("flat {}", args.flat_views[0]),
                format!("studio v36 {}", args.flat_views[0]),
                format!("flat {}", args.flat_views[1]),
                format!("studio v36 {}", args.flat_views[1]),
            ]
        } else {
            Vec::new()
        };
    let ab_cell_w = if ab_cols.is_empty() {
        0
    } else {
        (CONTACT_WIDTH / ab_cols.len() as u32) & !1
    };
    let ab_cell_h = if ab_cols.is_empty() {
        0
    } else {
        (ab_cell_w * args.height / args.width).max(1) & !1
    };
    let v34v36_cols: Vec<String> =
        if args.flat_views.len() == 2 && args.flat_views.iter().all(|v| args.views.contains(v)) {
            vec![
                format!("v34 {}", args.flat_views[0]),
                format!("v36 {}", args.flat_views[0]),
                format!("v34 {}", args.flat_views[1]),
                format!("v36 {}", args.flat_views[1]),
            ]
        } else {
            Vec::new()
        };
    let v34v36_cell_w = if v34v36_cols.is_empty() {
        0
    } else {
        (CONTACT_WIDTH / v34v36_cols.len() as u32) & !1
    };
    let v34v36_cell_h = if v34v36_cols.is_empty() {
        0
    } else {
        (v34v36_cell_w * args.height / args.width).max(1) & !1
    };
    let macro_cell_w = (CONTACT_WIDTH / camera::MACRO_VIEWS.len() as u32) & !1;
    let macro_cell_h = (macro_cell_w * args.height / args.width).max(1) & !1;
    let crown_cell_w = (CONTACT_WIDTH / camera::CROWN_MACRO_PRESETS.len() as u32) & !1;
    let crown_cell_h = (crown_cell_w * args.height / args.width).max(1) & !1;
    let mut crown_thumbs: Vec<(String, Vec<u8>)> = Vec::new();
    let hairline_cell_w = (CONTACT_WIDTH / camera::HAIRLINE_MACRO_PRESETS.len() as u32) & !1;
    let hairline_cell_h = (hairline_cell_w * args.height / args.width).max(1) & !1;
    let mut hairline_thumbs: Vec<(String, Vec<u8>)> = Vec::new();
    let mut stroke_before: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut stroke_after: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut scalp_before: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut scalp_after: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    // Round-69 v34->v36 strand-density diagnostics: before hair-mask counts/stats from the
    // saved v34 snapshot (v34/frame_stats.json, from the committed round-52 v34 metrics).
    let strand_before: BTreeMap<String, serde_json::Value> = {
        let snap_path = args.out_dir.join("v34/frame_stats.json");
        if snap_path.is_file() {
            let snap: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(&snap_path)?)?;
            snap["frames"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|f| {
                            let k = f["key"].as_str()?.to_owned();
                            Some((
                                k,
                                serde_json::json!({"hair_pixels": f["hair_pixels"], "studio": f["studio"]}),
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default()
        } else {
            BTreeMap::new()
        }
    };
    let mut strand_after: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    // Round-45 lighting diagnostics (v34→v36): before v34 JPEG (shipped v34/ or side dir),
    // after frames/ JPEG; hair-mask + composite stats on decoded pixels.
    let side_before_dir: Option<std::path::PathBuf> = std::env::var("VOXY_HAIR_ESCAPE_BEFORE_DIR")
        .ok()
        .map(std::path::PathBuf::from);
    let mut light_before: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut light_after: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut light_side_keys: Vec<String> = Vec::new();
    // Round-69 fringe diagnostics: 6 ROIs on the 2 hairline macros (v34→v36 decoded JPEG)
    // + central-face box on the 10 closeup frames.
    let mut fringe_before: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut fringe_after: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut fringe_central: Vec<serde_json::Value> = Vec::new();
    // Round-69 flyaway/halo diagnostics: annulus + large-loop proxy (v34→v36 decoded JPEG,
    // fixed annulus mask from the v36 hair mask).
    let mut flyaway_proxy: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut flyaway_side_keys: Vec<String> = Vec::new();
    let mut flyaway_guard_rle: Option<serde_json::Value> = None;
    // Round-69 translucency/colour diagnostics (v34→v36 decoded JPEG; fixed v36 hair mask +
    // rim/tip band = mask within 24 px of boundary, core = mask interior, composite).
    let mut trans_proxy: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut trans_side_keys: Vec<String> = Vec::new();
    let mut trans_guard_mask: Option<serde_json::Value> = None;
    // Round-69 colour/material diagnostics (v34→v36 decoded JPEG; fixed v36 hair mask,
    // hair + composite bands: saturation distribution, grey-strand proxy, hue spread, patchiness).
    let mut colour_proxy: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut colour_side_keys: Vec<String> = Vec::new();
    // Round-69 contrast / dynamic-range diagnostics (v34→v36 decoded JPEG; fixed v36 hair mask,
    // hair + composite bands: luma percentiles/contrast, dark/bright shares, clipping, edge/HF, hist overlap).
    let mut contrast_proxy: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut contrast_side_keys: Vec<String> = Vec::new();
    // Round-69 hairline/halo tone diagnostics (v34 -> v36): white-wisp proxy per region.
    let mut tone_proxy: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut tone_guard_mask: Option<Vec<bool>> = None;
    // Round-69 (v36) tip / fray diagnostics (NEW GEOMETRY LAYER: split-end / tip-fray micro-fibres):
    // tip bands (bottom 20% of the hair-mask bbox) on the 15 hair-only tip frames (10 detail + 5 macro-end).
    let mut tip_proxy: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut tip_guard_mask: Option<serde_json::Value> = None;
    // Round-69 (v36) strand-fineness diagnostics (all 69 hair-only frames; fixed v36 mask both sides).
    let mut fineness_proxy: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut fineness_guard_mask: Option<serde_json::Value> = None;
    // Round-69 (v36) parting/crown root-emergence diagnostics (8 fixed ROIs on crown/parting frames).
    let mut parting_root_proxy: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut parting_root_guard: Option<serde_json::Value> = None;
    let mut contact_rows: Vec<sheet::ContactRow> = Vec::new();
    let mut macro_rows: Vec<sheet::ContactRow> = Vec::new();
    let mut ab_rows: Vec<sheet::ContactRow> = Vec::new();
    let mut v34v36_rows: Vec<sheet::ContactRow> = Vec::new();
    let mut frame_metrics: Vec<serde_json::Value> = Vec::new();
    let mut reference_metrics: Vec<serde_json::Value> = Vec::new();
    let mut full_frames: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut configs: Vec<serde_json::Value> = Vec::new();
    let mut first_render: Option<(String, Vec<u8>, Vec<u8>)> = None;
    for (preset_index, preset) in presets.iter().enumerate() {
        let parameters = HairParameters::from_json(&preset.text)
            .map_err(|e| format!("preset {}: {e}", preset.id))?;
        demo.set_hair_parameters(parameters)
            .map_err(|e| format!("preset {}: {e}", preset.id))?;
        let material = demo.hair_surface_material();
        let mesh = demo.mesh_with_hair_ribbons()?;
        let frames = demo.gpu_hair_surface_frames();
        let guides: Vec<Vec3> = frames
            .iter()
            .map(|f| Vec3::from_array([f.position_arc[0], f.position_arc[1], f.position_arc[2]]))
            .filter(|p| p.is_finite())
            .collect();
        if guides.is_empty() {
            return Err(format!("preset {}: no guides", preset.id).into());
        }
        let samples = camera::hair_samples(&frames);
        // Generated eyes: generated meshes + sclera/iris mip textures with
        // directional studio reflections; offline occlusion trace against the
        // groom/face mesh; legacy globe geometry removed before upload.
        let eye_frame = demo.eye_frame();
        let mut eye =
            FemaleEyeSurface::new(&gpu.renderer, &gpu.device, &gpu.queue, &eye_frame, true)?;
        eye.update(&gpu.queue, &eye_frame, &mesh)?;
        let mesh = female_eyes::partition_globes(&mesh)?.0;
        let (body, hair) = upload_preset(&gpu, &mesh, &material)?;
        let mut thumbs: Vec<Vec<u8>> = Vec::new();
        let mut macro_thumbs: Vec<Vec<u8>> = Vec::new();
        let mut ab_thumbs: Vec<Vec<u8>> = Vec::new();
        let mut v34v36_thumbs: Vec<Vec<u8>> = Vec::new();
        let mut cameras: serde_json::Map<String, serde_json::Value> = serde_json::Map::new();
        let preset_views = camera::views_for_preset(
            &args.views,
            &args.macro_presets,
            &preset.id,
            args.views_explicit,
        );
        for view in &preset_views {
            let cam = if camera::is_macro_view(view) {
                camera::macro_camera(view, aspect, &samples)?
            } else {
                camera::look_camera(view, aspect, &guides)?
            };
            let frame_started = Instant::now();
            let (normal, hair_only) = gpu.render_view(
                &body,
                &hair,
                &cam.camera,
                camera::includes_body(view),
                Some(&eye),
            )?;
            let hair_mask = post::hair_mask(&hair_only, args.width, args.height, post::BG_SRGB);
            let alpha = post::subject_alpha(&normal, args.width, args.height, post::BG_SRGB);
            let background_mask: Vec<bool> = alpha.iter().map(|a| *a < 0.05).collect();
            // v2 = round-35 portrait post (no depth DOF); v3 = v2 + depth-CoC DOF.
            let (studio_v2, pstats) = post::studio_v2(
                &normal,
                args.width,
                args.height,
                &look,
                &backdrop,
                &hair_mask,
            );
            // One extra 1x depth pass with the same renderer/geometry/camera/draws.
            let body_for_depth = camera::includes_body(view).then_some(&body);
            let eye_for_depth = camera::includes_body(view).then_some(&eye);
            let depth = gpu.render_depth(body_for_depth, &hair, &cam.camera, eye_for_depth)?;
            let focus_m = cam.distance_m;
            let (studio, dof_stats) = post::apply_depth_dof(
                &studio_v2,
                &depth,
                args.width,
                args.height,
                &doflook,
                &hair_mask,
                focus_m,
            );
            let studio_rgb = rgba_to_rgb(&studio);
            let flat_rgb = rgba_to_rgb(&normal);
            let key = format!("{}-{}", preset.id, view);
            // Round-69 v34 evidence JPEG, if present (flat views only): read for
            // the JPEG-domain v34 -> v36 source-change comparison and sheet.
            let mut v34_rgb_for_sheet: Option<Vec<u8>> = None;
            // Depth/CoC diagnostic images for a few representative frames.
            if post::DOF_KEYS.contains(&key.as_str()) {
                let depth_rgb = post::depth_image(&depth, args.width, args.height, &doflook);
                sheet::write_jpeg_rgb(
                    &args.out_dir.join(format!("dof/depth-{key}.jpg")),
                    &depth_rgb,
                    args.width,
                    args.height,
                    32,
                )?;
                let coc_rgb = post::coc_image(
                    &depth,
                    args.width,
                    args.height,
                    &doflook,
                    &hair_mask,
                    focus_m,
                );
                sheet::write_jpeg_rgb(
                    &args.out_dir.join(format!("dof/coc-{key}.jpg")),
                    &coc_rgb,
                    args.width,
                    args.height,
                    32,
                )?;
            }
            let frame_path = args.out_dir.join(format!("frames/{key}.jpg"));
            // Macro frames are denser (close hair detail + bokeh): q90 vs base q94
            // keeps the evidence inside the raised 34-40 MiB budget.
            let frame_quality = if camera::is_macro_view(view) {
                args.jpeg_quality.saturating_sub(8)
            } else {
                args.jpeg_quality
            };
            sheet::write_jpeg_rgb(
                &frame_path,
                &studio_rgb,
                args.width,
                args.height,
                frame_quality,
            )?;
            // Round-39 dark-stroke diagnostics: ROI stats on DECODED JPEGs in BOTH domains
            // (before = v34/ JPEG, after = the just-written frames/ JPEG); no mixed raw/JPEG.
            if let Some(roi) = metrics::stroke_roi(key.as_str()) {
                let after_path = args.out_dir.join(format!("frames/{key}.jpg"));
                let after_rgba = metrics::read_jpeg_rgba(&after_path)?;
                stroke_after.insert(
                    key.clone(),
                    metrics::dark_stroke_stats(&after_rgba, args.width, args.height, roi),
                );
                let before_path = args.out_dir.join(format!("v34/{key}.jpg"));
                if before_path.is_file() {
                    let before_rgba = metrics::read_jpeg_rgba(&before_path)?;
                    stroke_before.insert(
                        key.clone(),
                        metrics::dark_stroke_stats(&before_rgba, args.width, args.height, roi),
                    );
                }
            }
            // Round-41 hairline/crown/parting scalp-coverage diagnostics: ROI stats on DECODED JPEGs
            // in BOTH domains (before = v34/ JPEG, after = the just-written frames/ JPEG). A frame
            // can carry sub-ROIs (e.g. chignon-macro-part-lower = lower front band of that frame).
            let scalp_rois = metrics::scalp_rois_for_frame(key.as_str());
            if !scalp_rois.is_empty() {
                let after_path = args.out_dir.join(format!("frames/{key}.jpg"));
                let after_rgba = metrics::read_jpeg_rgba(&after_path)?;
                for roi in &scalp_rois {
                    scalp_after.insert(
                        roi.key.to_owned(),
                        metrics::scalp_stats(&after_rgba, args.width, args.height, roi),
                    );
                }
                let before_path = args.out_dir.join(format!("v34/{key}.jpg"));
                if before_path.is_file() {
                    let before_rgba = metrics::read_jpeg_rgba(&before_path)?;
                    for roi in &scalp_rois {
                        scalp_before.insert(
                            roi.key.to_owned(),
                            metrics::scalp_stats(&before_rgba, args.width, args.height, roi),
                        );
                    }
                }
            }
            let mut entry = serde_json::json!({
                "key": key,
                "preset": preset.id,
                "view": view,
                "hair_only_render": !camera::includes_body(view),
                "camera": {
                    "eye": cam.eye,
                    "target": cam.target,
                    "distance_m": cam.distance_m,
                    "fov_deg": cam.fov_deg,
                },
                "hair_pixels": hair_mask.iter().filter(|m| **m).count(),
                "background_pixels": pstats.background_pixels,
                "studio": metrics::region_stats(&studio, args.width, args.height, &hair_mask),
                "dof": dof_stats,
                "portrait_stats": {
                    "highlight_pixels": pstats.highlight_pixels,
                    "bloom_added_mean_8bit": metrics::round_to(f64::from(pstats.bloom_added_mean_8bit), 3),
                    "bloom_added_max_8bit": metrics::round_to(f64::from(pstats.bloom_added_max_8bit), 3),
                    "halation_added_mean_8bit": metrics::round_to(f64::from(pstats.halation_added_mean_8bit), 3),
                },
            });
            if args.flat_views.contains(view) {
                let flat_path = args.out_dir.join(format!("ab-flat/{key}.jpg"));
                sheet::write_jpeg_rgb(
                    &flat_path,
                    &flat_rgb,
                    args.width,
                    args.height,
                    args.jpeg_quality,
                )?;
                entry["ab_flat"] =
                    metrics::ab_compare(&normal, &studio, args.width, args.height, &hair_mask);
                let v34_path = args.out_dir.join(format!("v34/{key}.jpg"));
                if v34_path.is_file() {
                    let v34_rgba = metrics::read_jpeg_rgba(&v34_path)?;
                    let v34_rgb = rgba_to_rgb(&v34_rgba);
                    entry["v34"] =
                        metrics::region_stats(&v34_rgba, args.width, args.height, &hair_mask);
                    entry["v34_vs_v36"] = metrics::version_compare(
                        &v34_rgba,
                        &studio,
                        args.width,
                        args.height,
                        &hair_mask,
                        &background_mask,
                    );
                    v34_rgb_for_sheet = Some(v34_rgb);
                }
            }
            entry["whole_frame_studio"] = metrics::image_stats(&studio, args.width, args.height);
            entry["render_ms"] = serde_json::json!(frame_started.elapsed().as_millis());
            let strand_entry =
                serde_json::json!({"hair_pixels": entry["hair_pixels"], "studio": entry["studio"]});
            let strand_key = key.clone();
            frame_metrics.push(entry);
            // keep hair-mask counts/stats for every frame (strand_density uses the macro subset;
            // escape_diagnostics uses the 39 macro/back/detail frames).
            strand_after.insert(strand_key, strand_entry);
            // Round-45 lighting diagnostics: decoded-JPEG hair-mask + composite stats.
            if metrics::LIGHT_KEYS.contains(&key.as_str()) {
                let shipped_before = args.out_dir.join(format!("v34/{key}.jpg"));
                let alt_before = side_before_dir
                    .as_ref()
                    .map(|d| d.join(format!("frames/{key}.jpg")));
                let from_side = !shipped_before.is_file();
                let before_path = if shipped_before.is_file() {
                    Some(shipped_before)
                } else if alt_before.as_ref().is_some_and(|p| p.is_file()) {
                    alt_before
                } else {
                    None
                };
                if let Some(bp) = before_path {
                    let br = metrics::read_jpeg_rgba(&bp)?;
                    light_before.insert(
                        key.clone(),
                        serde_json::json!({
                            "hair": metrics::light_region_stats(&br, args.width, args.height, Some(&hair_mask)),
                            "composite": metrics::light_region_stats(&br, args.width, args.height, None),
                        }),
                    );
                    if from_side {
                        light_side_keys.push(key.clone());
                    }
                }
                let after_path = args.out_dir.join(format!("frames/{key}.jpg"));
                if after_path.is_file() {
                    let ar = metrics::read_jpeg_rgba(&after_path)?;
                    light_after.insert(
                        key.clone(),
                        serde_json::json!({
                            "hair": metrics::light_region_stats(&ar, args.width, args.height, Some(&hair_mask)),
                            "composite": metrics::light_region_stats(&ar, args.width, args.height, None),
                        }),
                    );
                }
            }
            // Round-46 fringe diagnostics: hairline-macro ROI stats + central-face guard.
            if metrics::FRINGE_HAIRLINE_KEYS.contains(&key.as_str()) {
                let bpath = args.out_dir.join(format!("v34/{key}.jpg"));
                let apath = args.out_dir.join(format!("frames/{key}.jpg"));
                if bpath.is_file() && apath.is_file() {
                    let br = metrics::read_jpeg_rgba(&bpath)?;
                    let ar = metrics::read_jpeg_rgba(&apath)?;
                    for (name, frame, grp, x0, y0, x1, y1) in metrics::FRINGE_ROIS {
                        if frame != key {
                            continue;
                        }
                        fringe_before.insert(
                            name.to_owned(),
                            metrics::fringe_roi_stats(
                                &br,
                                args.width,
                                args.height,
                                [x0, y0, x1, y1],
                            ),
                        );
                        fringe_after.insert(
                            name.to_owned(),
                            metrics::fringe_roi_stats(
                                &ar,
                                args.width,
                                args.height,
                                [x0, y0, x1, y1],
                            ),
                        );
                        if grp == "hairline" || grp == "fringe-band" {
                            let rm = metrics::mask_intersect_roi(
                                &hair_mask,
                                args.width,
                                args.height,
                                [x0, y0, x1, y1],
                            );
                            if grp == "hairline" && frame == "chignon-macro-hairline" {
                                tone_guard_mask = Some(rm.clone());
                            }
                            tone_proxy.insert(
                                format!("{grp}:{frame}"),
                                metrics::tone_pair(
                                    &br,
                                    &ar,
                                    args.width as usize,
                                    args.height as usize,
                                    &rm,
                                    if grp == "hairline" {
                                        "hairline_roi"
                                    } else {
                                        "fringe_band"
                                    },
                                    frame,
                                ),
                            );
                        }
                    }
                }
            }
            if metrics::FRINGE_CLOSEUP_KEYS.contains(&key.as_str()) {
                let bpath = args.out_dir.join(format!("v34/{key}.jpg"));
                let apath = args.out_dir.join(format!("frames/{key}.jpg"));
                if bpath.is_file() && apath.is_file() {
                    let br = metrics::read_jpeg_rgba(&bpath)?;
                    let ar = metrics::read_jpeg_rgba(&apath)?;
                    let mut v = metrics::central_face_stats(&br, &ar, args.width, args.height);
                    v["key"] = serde_json::json!(key);
                    fringe_central.push(v);
                }
            }
            // Round-47 flyaway/halo diagnostics: annulus + large-loop proxy.
            if metrics::FLY_KEYS.contains(&key.as_str()) {
                let shipped_before = args.out_dir.join(format!("v34/{key}.jpg"));
                let alt_before = side_before_dir
                    .as_ref()
                    .map(|d| d.join(format!("frames/{key}.jpg")));
                let from_side = !shipped_before.is_file();
                let before_path = if shipped_before.is_file() {
                    Some(shipped_before)
                } else if alt_before.as_ref().is_some_and(|p| p.is_file()) {
                    alt_before
                } else {
                    None
                };
                let after_path = args.out_dir.join(format!("frames/{key}.jpg"));
                if let (Some(bp), true) = (before_path, after_path.is_file()) {
                    let br = metrics::read_jpeg_rgba(&bp)?;
                    let ar = metrics::read_jpeg_rgba(&after_path)?;
                    let (annulus, body) = metrics::flyaway_annulus(
                        &hair_mask,
                        args.width as usize,
                        args.height as usize,
                    );
                    if key == metrics::FLY_RECOMPUTE_KEY {
                        flyaway_guard_rle = Some(metrics::annulus_rle(
                            &annulus,
                            args.width as usize,
                            args.height as usize,
                        ));
                    }
                    flyaway_proxy.insert(
                        key.clone(),
                        metrics::flyaway_pair(
                            &br,
                            &ar,
                            args.width as usize,
                            args.height as usize,
                            &annulus,
                            &body,
                        ),
                    );
                    tone_proxy.insert(
                        format!("annulus:{key}"),
                        metrics::tone_pair(
                            &br,
                            &ar,
                            args.width as usize,
                            args.height as usize,
                            &annulus,
                            "halo_annulus",
                            &key,
                        ),
                    );
                    if from_side {
                        flyaway_side_keys.push(key.clone());
                    }
                }
            }
            // Round-48 translucency/colour diagnostics: hair / rim-tip / core / composite bands.
            if metrics::TRANS_KEYS.contains(&key.as_str()) {
                let shipped_before = args.out_dir.join(format!("v34/{key}.jpg"));
                let alt_before = side_before_dir
                    .as_ref()
                    .map(|d| d.join(format!("frames/{key}.jpg")));
                let from_side = !shipped_before.is_file();
                let before_path = if shipped_before.is_file() {
                    Some(shipped_before)
                } else if alt_before.as_ref().is_some_and(|p| p.is_file()) {
                    alt_before
                } else {
                    None
                };
                let after_path = args.out_dir.join(format!("frames/{key}.jpg"));
                if let (Some(bp), true) = (before_path, after_path.is_file()) {
                    let br = metrics::read_jpeg_rgba(&bp)?;
                    let ar = metrics::read_jpeg_rgba(&after_path)?;
                    let (w_, h_) = (args.width as usize, args.height as usize);
                    let (rim, core) = metrics::trans_bands(&hair_mask, w_, h_);
                    let all = vec![true; w_ * h_];
                    if key == metrics::TRANS_RECOMPUTE_KEY {
                        trans_guard_mask = Some(metrics::annulus_rle(&hair_mask, w_, h_));
                    }
                    trans_proxy.insert(
                        key.clone(),
                        metrics::trans_pair(&br, &ar, w_, h_, &hair_mask, &rim, &core, &all),
                    );
                    tone_proxy.insert(
                        format!("rim:{key}"),
                        metrics::tone_pair(&br, &ar, w_, h_, &rim, "escape_rim", &key),
                    );
                    tone_proxy.insert(
                        format!("core:{key}"),
                        metrics::tone_pair(&br, &ar, w_, h_, &core, "main_core", &key),
                    );
                    if from_side {
                        trans_side_keys.push(key.clone());
                    }
                }
            }
            // Round-49 colour/material diagnostics: hair-mask + composite colour stats.
            if metrics::COLOUR_KEYS.contains(&key.as_str()) {
                let shipped_before = args.out_dir.join(format!("v34/{key}.jpg"));
                let alt_before = side_before_dir
                    .as_ref()
                    .map(|d| d.join(format!("frames/{key}.jpg")));
                let from_side = !shipped_before.is_file();
                let before_path = if shipped_before.is_file() {
                    Some(shipped_before)
                } else if alt_before.as_ref().is_some_and(|p| p.is_file()) {
                    alt_before
                } else {
                    None
                };
                let after_path = args.out_dir.join(format!("frames/{key}.jpg"));
                if let (Some(bp), true) = (before_path, after_path.is_file()) {
                    let br = metrics::read_jpeg_rgba(&bp)?;
                    let ar = metrics::read_jpeg_rgba(&after_path)?;
                    let (w_, h_) = (args.width as usize, args.height as usize);
                    let all = vec![true; w_ * h_];
                    colour_proxy.insert(
                        key.clone(),
                        metrics::col_pair(&br, &ar, w_, h_, &hair_mask, &all),
                    );
                    if from_side {
                        colour_side_keys.push(key.clone());
                    }
                    contrast_proxy.insert(
                        key.clone(),
                        metrics::contrast_pair(&br, &ar, w_, h_, &hair_mask, &all),
                    );
                    if from_side {
                        contrast_side_keys.push(key.clone());
                    }
                }
            }
            // Round-69 (v36) tip / fray diagnostics: tip band = bottom 20% of the hair-mask bbox on the
            // 15 hair-only tip frames (10 detail + 5 macro-end); before from shipped v34/ or /tmp/v34-extra.
            if metrics::TIP_KEYS.contains(&key.as_str()) {
                let shipped_before = args.out_dir.join(format!("v34/{key}.jpg"));
                let alt_before = side_before_dir
                    .as_ref()
                    .map(|d| d.join(format!("frames/{key}.jpg")));
                let before_path = if shipped_before.is_file() {
                    Some(shipped_before)
                } else if alt_before.as_ref().is_some_and(|p| p.is_file()) {
                    alt_before
                } else {
                    None
                };
                let after_path = args.out_dir.join(format!("frames/{key}.jpg"));
                if let (Some(bp), true) = (before_path, after_path.is_file()) {
                    let br = metrics::read_jpeg_rgba(&bp)?;
                    let ar = metrics::read_jpeg_rgba(&after_path)?;
                    let (w_, h_) = (args.width as usize, args.height as usize);
                    let band = metrics::tip_band(&hair_mask, w_, h_, 0.20);
                    if key == metrics::TIP_RECOMPUTE_KEY {
                        tip_guard_mask = Some(metrics::annulus_rle(&band.mask, w_, h_));
                    }
                    tip_proxy.insert(key.clone(), metrics::tip_pair(&br, &ar, w_, h_, &band));
                }
            }
            // Round-69 (v36) strand-fineness diagnostics: hair-region edge/HF/local contrast + image fine structure
            // + mask-shape (silhouette runs/row, thin extensions) on every frame; fixed v36 hair mask both sides.
            {
                let shipped_before = args.out_dir.join(format!("v34/{key}.jpg"));
                let alt_before = side_before_dir
                    .as_ref()
                    .map(|d| d.join(format!("frames/{key}.jpg")));
                let before_path = if shipped_before.is_file() {
                    Some(shipped_before)
                } else if alt_before.as_ref().is_some_and(|p| p.is_file()) {
                    alt_before
                } else {
                    None
                };
                let after_path = args.out_dir.join(format!("frames/{key}.jpg"));
                if let (Some(bp), true) = (before_path, after_path.is_file()) {
                    let br = metrics::read_jpeg_rgba(&bp)?;
                    let ar = metrics::read_jpeg_rgba(&after_path)?;
                    let (w_, h_) = (args.width as usize, args.height as usize);
                    if key == metrics::FINENESS_RECOMPUTE_KEY {
                        let bnd = metrics::tip_band(&hair_mask, w_, h_, 0.20);
                        let gp = metrics::fineness_pair(&br, &ar, w_, h_, &bnd.mask);
                        fineness_guard_mask = Some(serde_json::json!({
                            "key": key,
                            "band_frac": 0.20,
                            "mask": metrics::annulus_rle(&bnd.mask, w_, h_),
                            "expected_before": gp["before"],
                            "expected_after": gp["after"],
                            "mask_shape": gp["hair_mask_shape"],
                        }));
                    }
                    fineness_proxy.insert(
                        key.clone(),
                        metrics::fineness_pair(&br, &ar, w_, h_, &hair_mask),
                    );
                }
            }
            // Round-69 (v36) parting/crown root-emergence diagnostics: 8 fixed ROIs (crown views + crown/macro-part)
            // before v34/ or temporary v34-extra before JPEG; after frames/ v36 JPEG.
            if let Some(roi) = metrics::parting_root_roi_for(key.as_str()) {
                let shipped_before = args.out_dir.join(format!("v34/{key}.jpg"));
                let alt_before = side_before_dir
                    .as_ref()
                    .map(|d| d.join(format!("frames/{key}.jpg")));
                let before_path = if shipped_before.is_file() {
                    Some(shipped_before)
                } else if alt_before.as_ref().is_some_and(|p| p.is_file()) {
                    alt_before
                } else {
                    None
                };
                let after_path = args.out_dir.join(format!("frames/{key}.jpg"));
                if let (Some(bp), true) = (before_path, after_path.is_file()) {
                    let br = metrics::read_jpeg_rgba(&bp)?;
                    let ar = metrics::read_jpeg_rgba(&after_path)?;
                    let (w_, h_) = (args.width as usize, args.height as usize);
                    let pair = metrics::parting_root_pair(&br, &ar, w_, h_, roi);
                    if key == "chignon-macro-part" {
                        parting_root_guard = Some(serde_json::json!({
                            "key": key,
                            "roi": [roi.x0, roi.y0, roi.x1, roi.y1],
                            "expected_before": pair["before_v34"],
                            "expected_after": pair["after_v36"],
                        }));
                    }
                    parting_root_proxy.insert(key.clone(), pair);
                }
            }
            cameras.insert(view.clone(), serde_json::json!({"eye": cam.eye, "target": cam.target, "distance_m": cam.distance_m, "fov_deg": cam.fov_deg}));
            if first_render.is_none() {
                first_render = Some((key.clone(), studio.clone(), normal.clone()));
            }
            if REFERENCES.iter().any(|r| r.key == key) {
                full_frames.insert(key.clone(), studio_rgb.clone());
            }
            if !args.no_sheets {
                if view == camera::CROWN_MACRO_VIEW {
                    crown_thumbs.push((
                        preset.id.clone(),
                        sheet::scale_rgb(
                            &studio_rgb,
                            args.width,
                            args.height,
                            crown_cell_w,
                            crown_cell_h,
                        ),
                    ));
                } else if view == camera::HAIRLINE_MACRO_VIEW {
                    hairline_thumbs.push((
                        preset.id.clone(),
                        sheet::scale_rgb(
                            &studio_rgb,
                            args.width,
                            args.height,
                            hairline_cell_w,
                            hairline_cell_h,
                        ),
                    ));
                } else if camera::is_macro_view(view) {
                    macro_thumbs.push(sheet::scale_rgb(
                        &studio_rgb,
                        args.width,
                        args.height,
                        macro_cell_w,
                        macro_cell_h,
                    ));
                } else {
                    thumbs.push(sheet::scale_rgb(
                        &studio_rgb,
                        args.width,
                        args.height,
                        cell_w,
                        cell_h,
                    ));
                }
                if !ab_cols.is_empty() && ab_cols.iter().any(|c| c.ends_with(view.as_str())) {
                    ab_thumbs.push(sheet::scale_rgb(
                        &flat_rgb,
                        args.width,
                        args.height,
                        ab_cell_w,
                        ab_cell_h,
                    ));
                    ab_thumbs.push(sheet::scale_rgb(
                        &studio_rgb,
                        args.width,
                        args.height,
                        ab_cell_w,
                        ab_cell_h,
                    ));
                }
                if !v34v36_cols.is_empty()
                    && v34v36_cols.iter().any(|c| c.ends_with(view.as_str()))
                    && let Some(v34_rgb) = &v34_rgb_for_sheet
                {
                    v34v36_thumbs.push(sheet::scale_rgb(
                        v34_rgb,
                        args.width,
                        args.height,
                        v34v36_cell_w,
                        v34v36_cell_h,
                    ));
                    v34v36_thumbs.push(sheet::scale_rgb(
                        &studio_rgb,
                        args.width,
                        args.height,
                        v34v36_cell_w,
                        v34v36_cell_h,
                    ));
                }
            }
            eprintln!(
                "  [{}/{}] {} {} ({:.0} ms)",
                preset_index + 1,
                presets.len(),
                preset.id,
                view,
                frame_started.elapsed().as_millis()
            );
        }
        if !args.no_sheets {
            contact_rows.push(sheet::ContactRow {
                label: preset.id.clone(),
                thumbs,
            });
            if camera::MACRO_PRESETS.contains(&preset.id.as_str())
                && macro_thumbs.len() == camera::MACRO_VIEWS.len()
            {
                macro_rows.push(sheet::ContactRow {
                    label: preset.id.clone(),
                    thumbs: macro_thumbs,
                });
            }
            if !ab_cols.is_empty() && ab_thumbs.len() == ab_cols.len() {
                ab_rows.push(sheet::ContactRow {
                    label: preset.id.clone(),
                    thumbs: ab_thumbs,
                });
            }
            if !v34v36_cols.is_empty() && v34v36_thumbs.len() == v34v36_cols.len() {
                v34v36_rows.push(sheet::ContactRow {
                    label: preset.id.clone(),
                    thumbs: v34v36_thumbs,
                });
            }
        }
        let mut mesh_hasher = blake3::Hasher::new();
        mesh_hasher.update(bytemuck::cast_slice(mesh.vertices()));
        mesh_hasher.update(bytemuck::cast_slice(mesh.indices()));
        let mesh_blake3 = mesh_hasher.finalize().to_hex().to_string();
        configs.push(serde_json::json!({
            "preset": preset.id,
            "views": preset_views,
            "file_sha256": preset.file_sha256,
            "parameters_sha256": preset.parameters_sha256,
            "guides": guides.len(),
            "mesh_vertices": mesh.vertices().len(),
            "mesh_triangles": mesh.indices().len() / 3,
            "mesh_blake3": mesh_blake3,
            "cameras": cameras,
        }));
        eprintln!(
            "preset {} done ({:.1} s)",
            preset.id,
            started.elapsed().as_secs_f32()
        );
    }

    // Determinism: re-render the first frame at the end of the run and compare
    // against the first capture (both flat and studio post bytes).
    let mut determinism = serde_json::Value::Null;
    if let Some((key, studio_first, flat_first)) = &first_render {
        let (preset_id, view) = [
            "macro-braid",
            "macro-end",
            "macro-part",
            "macro-crown",
            "macro-hairline",
            "closeup",
            "detail",
            "crown",
            "side",
            "back",
        ]
        .iter()
        .find_map(|v| key.strip_suffix(&format!("-{v}")).map(|p| (p, *v)))
        .ok_or("bad key")?;
        let preset = presets
            .iter()
            .find(|p| p.id == preset_id)
            .ok_or("preset missing")?;
        let parameters = HairParameters::from_json(&preset.text)?;
        demo.set_hair_parameters(parameters)?;
        let material = demo.hair_surface_material();
        let mesh = demo.mesh_with_hair_ribbons()?;
        let frames = demo.gpu_hair_surface_frames();
        let guides: Vec<Vec3> = frames
            .iter()
            .map(|f| Vec3::from_array([f.position_arc[0], f.position_arc[1], f.position_arc[2]]))
            .filter(|p| p.is_finite())
            .collect();
        let eye_frame = demo.eye_frame();
        let mut eye =
            FemaleEyeSurface::new(&gpu.renderer, &gpu.device, &gpu.queue, &eye_frame, true)?;
        eye.update(&gpu.queue, &eye_frame, &mesh)?;
        let mesh = female_eyes::partition_globes(&mesh)?.0;
        let samples = camera::hair_samples(&frames);
        let (body, hair) = upload_preset(&gpu, &mesh, &material)?;
        let cam = if camera::is_macro_view(view) {
            camera::macro_camera(view, aspect, &samples)?
        } else {
            camera::look_camera(view, aspect, &guides)?
        };
        let (normal2, hair_only2) = gpu.render_view(
            &body,
            &hair,
            &cam.camera,
            camera::includes_body(view),
            Some(&eye),
        )?;
        let determinism_hair_mask =
            post::hair_mask(&hair_only2, args.width, args.height, post::BG_SRGB);
        let (studio_v2_2, _) = post::studio_v2(
            &normal2,
            args.width,
            args.height,
            &look,
            &backdrop,
            &determinism_hair_mask,
        );
        let depth2 = gpu.render_depth(
            camera::includes_body(view).then_some(&body),
            &hair,
            &cam.camera,
            camera::includes_body(view).then_some(&eye),
        )?;
        let (studio4_2, _) = post::apply_depth_dof(
            &studio_v2_2,
            &depth2,
            args.width,
            args.height,
            &doflook,
            &determinism_hair_mask,
            cam.distance_m,
        );
        let flat_same = normal2 == *flat_first;
        let studio_same = studio4_2 == *studio_first;
        determinism = serde_json::json!({
            "frame": key,
            "flat_bytes_identical": flat_same,
            "studio_bytes_identical": studio_same,
            "studio_post": "studio-v36-depth-dof-macros",
            "flat_sha256": provenance::sha256_hex(&normal2),
            "studio_sha256": provenance::sha256_hex(&studio4_2),
            "note": "re-render of the first frame at the end of the same process (generated eyes active + 1x depth pass); expected byte-identical for flat and round-69 v36 depth-DOF post after the warm-up pass; the macro views share the same camera fit / depth-CoC code paths and the two-process test covers a macro view",
        });
        eprintln!(
            "determinism: {key} flat_identical={flat_same} studio_v34_identical={studio_same}"
        );
    }

    if !args.no_sheets && !contact_rows.is_empty() {
        let views: Vec<String> = args.views.iter().map(|v| v.to_uppercase()).collect();
        let (rgb, w, h) =
            sheet::compose_contact_sheet(&contact_rows, &views, CONTACT_WIDTH, CONTACT_HEIGHT);
        sheet::write_jpeg_rgb(&args.out_dir.join("contact-sheet.jpg"), &rgb, w, h, 7)?;
        eprintln!("contact sheet {w}x{h}");
        if !ab_rows.is_empty() && ab_rows.len() == contact_rows.len() {
            let cols: Vec<String> = ab_cols.iter().map(|c| c.to_uppercase()).collect();
            let (rgb, w, h) =
                sheet::compose_ab_sheet(&ab_rows, &cols, CONTACT_WIDTH, CONTACT_HEIGHT);
            sheet::write_jpeg_rgb(&args.out_dir.join("ab-sheet.jpg"), &rgb, w, h, 7)?;
            eprintln!("A/B sheet {w}x{h}");
        }
        if !v34v36_rows.is_empty() && v34v36_rows.len() == contact_rows.len() {
            let cols: Vec<String> = v34v36_cols.iter().map(|c| c.to_uppercase()).collect();
            let (rgb, w, h) =
                sheet::compose_v34v36_sheet(&v34v36_rows, &cols, CONTACT_WIDTH, CONTACT_HEIGHT);
            sheet::write_jpeg_rgb(&args.out_dir.join("v34-v36-sheet.jpg"), &rgb, w, h, 7)?;
            eprintln!("v34->v36 sheet {w}x{h}");
        }
        if !macro_rows.is_empty() {
            let cols: Vec<String> = camera::MACRO_VIEWS
                .iter()
                .map(|v| v.to_uppercase())
                .collect();
            let (rgb, w, h) =
                sheet::compose_macro_sheet(&macro_rows, &cols, CONTACT_WIDTH, CONTACT_HEIGHT);
            sheet::write_jpeg_rgb(&args.out_dir.join("macro-contact-sheet.jpg"), &rgb, w, h, 7)?;
            eprintln!("macro sheet {w}x{h}");
        }
        if crown_thumbs.len() == camera::CROWN_MACRO_PRESETS.len() {
            crown_thumbs.sort_by_key(|(id, _)| {
                camera::CROWN_MACRO_PRESETS
                    .iter()
                    .position(|p| p == id)
                    .unwrap_or(usize::MAX)
            });
            let row = sheet::ContactRow {
                label: "CROWN MACRO".to_owned(),
                thumbs: crown_thumbs.iter().map(|(_, t)| t.clone()).collect(),
            };
            let cols: Vec<String> = camera::CROWN_MACRO_PRESETS
                .iter()
                .map(|p| format!("{} MACRO-CROWN", p.to_uppercase()))
                .collect();
            let (rgb, w, h) =
                sheet::compose_crown_sheet(&[row], &cols, CONTACT_WIDTH, CONTACT_HEIGHT);
            sheet::write_jpeg_rgb(
                &args.out_dir.join("crown-contact-sheet.jpg"),
                &rgb,
                w,
                h,
                32,
            )?;
            eprintln!("crown sheet {w}x{h}");
        }
        if hairline_thumbs.len() == camera::HAIRLINE_MACRO_PRESETS.len() {
            hairline_thumbs.sort_by_key(|(id, _)| {
                camera::HAIRLINE_MACRO_PRESETS
                    .iter()
                    .position(|p| p == id)
                    .unwrap_or(usize::MAX)
            });
            let row = sheet::ContactRow {
                label: "HAIRLINE MACRO".to_owned(),
                thumbs: hairline_thumbs.iter().map(|(_, t)| t.clone()).collect(),
            };
            let cols: Vec<String> = camera::HAIRLINE_MACRO_PRESETS
                .iter()
                .map(|p| format!("{} MACRO-HAIRLINE", p.to_uppercase()))
                .collect();
            let (rgb, w, h) =
                sheet::compose_hairline_sheet(&[row], &cols, CONTACT_WIDTH, CONTACT_HEIGHT);
            sheet::write_jpeg_rgb(
                &args.out_dir.join("hairline-contact-sheet.jpg"),
                &rgb,
                w,
                h,
                32,
            )?;
            eprintln!("hairline sheet {w}x{h}");
        }
    }

    // Reference boards (only for selected views/presets that are present).
    if !args.no_references {
        if let Some(png_dir) = &args.references_png_dir {
            for reference in &REFERENCES {
                let Some(render_rgb) = full_frames.get(reference.key) else {
                    continue;
                };
                let png_path = png_dir.join(format!("{}.png", reference.png_stem));
                if !png_path.exists() {
                    eprintln!(
                        "reference {} missing at {}",
                        reference.png_stem,
                        png_path.display()
                    );
                    continue;
                }
                let image = image::open(&png_path)
                    .map_err(|e| format!("{}: {e}", png_path.display()))?
                    .to_rgb8();
                let (rw, rh) = (image.width(), image.height());
                let reference_rgb = image.into_raw();
                let (board, bw, bh) = sheet::compose_reference_board(
                    render_rgb,
                    args.width,
                    args.height,
                    &reference_rgb,
                    rw,
                    rh,
                    &format!(
                        "HONEST {} REFERENCE BOARD - {}",
                        if reference.kind == "macro" {
                            "MACRO"
                        } else {
                            "STYLE"
                        },
                        reference.style.to_uppercase()
                    ),
                    reference.render_caption,
                    reference.ref_caption,
                    reference.note,
                );
                let path = args
                    .out_dir
                    .join(format!("reference-boards/board-{}.jpg", reference.style));
                sheet::write_jpeg_rgb(&path, &board, bw, bh, 7)?;
                let ref_rgba = rgb_to_rgba(&reference_rgb);
                reference_metrics.push(serde_json::json!({
                    "style": reference.style,
                    "kind": reference.kind,
                    "render_key": reference.key,
                    "reference_file": format!("references/{}", reference.jpeg_name),
                    "author": reference.author,
                    "title": reference.title,
                    "source_url": reference.url,
                    "license": reference.license,
                    "board": format!("reference-boards/board-{}.jpg", reference.style),
                    "note": reference.note,
                    "reference_whole_image_stats": metrics::image_stats(&ref_rgba, rw, rh),
                    "caveat": "whole-image descriptive image statistics (reference includes face/background/model; render includes synthetic mannequin/backdrop); different framing, lighting, pose, colour and processing. NOT a perceptual similarity score and NOT evidence of photorealism.",
                }));
                eprintln!("reference board {}", reference.style);
            }
        } else if !args.no_references {
            eprintln!(
                "note: no --references-png-dir; reference boards skipped (run tools/render_hair_lookdev.py for the full evidence set)"
            );
        }
    }

    let dof_diag = post::dof_diagnostics(args.width, args.height, &look);
    let dof_proof_v36 = serde_json::json!({
        "depth_source": "extra 1x Depth32Float pass per view via SceneRenderer::encode (same renderer/geometry/camera/clear/draws), COPY_SRC target + readback; renderer does not retain MSAA depth",
        "focus_plane": "camera target distance = fitted hair/head plane",
        "near_m": doflook.near_m,
        "far_m": doflook.far_m,
        "deadzone_rel": doflook.deadzone_rel,
        "max_coc_px": doflook.max_coc_px,
        "falloff": doflook.falloff,
        "blur_sigma_per_coc": doflook.blur_sigma_per_coc,
        "hair_pixels_pinned_coc_zero": true,
        "hair_detail_proof": "round-69 v36 (NEW #3 FLYAWAY/HALO EXTENSION — frizz fine escaping-strand layer + wgsl contrast/bright comp; v34 = r67 frames; round-68 negative result reverted): per-frame dof stats record hair_pixels_blurred = 0 on every frame (hair-mask pixels pinned to CoC 0 before JPEG encoding; depth-CoC never blurs hair). Round-36 raw-RGBA v2->v3 proof remains history: hair mean_abs_diff 0.0 edge/HF 1.000; shipped q94 JPEGs only block-edge bleed (5.11% hair-mask px, max 11/255, 0 after eroding 8 px). v34->v36 compares round-66 v34 JPEG evidence (q91 base/q83 macro) with round-69 v36 (NEW root-emergence micro-tuft layer; hair_ribbons.rs 34afa6c2, root_tufts.rs bba3ba5a, hair_scalp.rs 9909e0b6; wgsl 414f79b0, tip_fray da358f05; q91 base/q83 macro): same JPEG quality settings, JPEG-domain source-change comparison, not a post A/B. Dark-stroke ROI diagnostics are in dark_stroke (v34/ vs v36); tip_fray_diagnostics covers the tip/fray geometry layer (15 tip frames, bottom 20% band; geometry unchanged this round); wisp_diagnostics, escape_diagnostics and scalp_coverage (12 fixed ROIs) are in their blocks (v34/ before-frames = round-64 v34 evidence; frames/ = v36 decoded JPEGs).",
        "subject_face": "non-hair in-focus face/eyes stay sharp inside the focus deadzone; far/near non-hair pixels defocused by depth CoC",
        "limits": "image-space depth-driven CoC blend after the render, not ray-traced lens bokeh; no aperture shape/cat-eye; no fake foreground occlusion; Gaussian blur approximation",
    });
    let dark_stroke = metrics::dark_stroke_doc(&stroke_before, &stroke_after);
    let scalp_coverage = metrics::scalp_doc(&scalp_before, &scalp_after);
    let mut strand_comp_before: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut strand_comp_after: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    for skey in metrics::STRAND_MACRO_KEYS {
        let v34_path = args.out_dir.join(format!("v34/{skey}.jpg"));
        let v36_path = args.out_dir.join(format!("frames/{skey}.jpg"));
        if v34_path.is_file() && v36_path.is_file() {
            let bstat = metrics::image_stats(
                &metrics::read_jpeg_rgba(&v34_path)?,
                args.width,
                args.height,
            );
            let astat = metrics::image_stats(
                &metrics::read_jpeg_rgba(&v36_path)?,
                args.width,
                args.height,
            );
            strand_comp_before.insert(skey.to_owned(), bstat);
            strand_comp_after.insert(skey.to_owned(), astat);
        }
    }
    let strand_density = metrics::strand_doc(
        &strand_before,
        &strand_after,
        &strand_comp_before,
        &strand_comp_after,
        args.width,
        args.height,
    );
    // Round-43 wisp / hairline diagnostics (v34→v36): skin/hairline wisp-band proxy ROIs
    // on the 2 hairline macros (before = decoded v34/ JPEG, after = frames/ JPEG).
    let mut wisp_before: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut wisp_after: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    for (name, frame, _group, x0, y0, x1, y1) in metrics::WISP_ROIS {
        let v34_path = args.out_dir.join(format!("v34/{frame}.jpg"));
        let v36_path = args.out_dir.join(format!("frames/{frame}.jpg"));
        if v34_path.is_file() && v36_path.is_file() {
            let roi = [x0, y0, x1, y1];
            wisp_before.insert(
                name.to_owned(),
                metrics::wisp_roi_stats(
                    &metrics::read_jpeg_rgba(&v34_path)?,
                    args.width,
                    args.height,
                    &roi,
                ),
            );
            wisp_after.insert(
                name.to_owned(),
                metrics::wisp_roi_stats(
                    &metrics::read_jpeg_rgba(&v36_path)?,
                    args.width,
                    args.height,
                    &roi,
                ),
            );
        }
    }
    let wisp_diagnostics = metrics::wisp_doc(&wisp_before, &wisp_after, &scalp_coverage);
    // Round-44 escape/silhouette diagnostics (v34→v36): composite stats over the 39
    // macro/back/detail frames. before = shipped v34/ JPEG where kept; for the other keys
    // (macro-braid/macro-end/detail) from a capture-time round-51 v34 render dir
    // passed via VOXY_HAIR_ESCAPE_BEFORE_DIR (same q91/q83, decoded JPEG numbers only).
    let mut escape_comp_before: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut escape_comp_after: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut escape_side_keys: Vec<String> = Vec::new();
    for ekey in metrics::ESCAPE_KEYS {
        let v36_path = args.out_dir.join(format!("frames/{ekey}.jpg"));
        if v36_path.is_file() {
            escape_comp_after.insert(
                ekey.to_owned(),
                metrics::image_stats(
                    &metrics::read_jpeg_rgba(&v36_path)?,
                    args.width,
                    args.height,
                ),
            );
        }
        let v34_path = args.out_dir.join(format!("v34/{ekey}.jpg"));
        if v34_path.is_file() {
            escape_comp_before.insert(
                ekey.to_owned(),
                metrics::image_stats(
                    &metrics::read_jpeg_rgba(&v34_path)?,
                    args.width,
                    args.height,
                ),
            );
        } else if let Some(dir) = side_before_dir.as_ref() {
            let alt_path = dir.join(format!("frames/{ekey}.jpg"));
            if alt_path.is_file() {
                escape_comp_before.insert(
                    ekey.to_owned(),
                    metrics::image_stats(
                        &metrics::read_jpeg_rgba(&alt_path)?,
                        args.width,
                        args.height,
                    ),
                );
                escape_side_keys.push(ekey.to_owned());
            }
        }
    }
    let escape_diagnostics = metrics::escape_doc(
        &strand_before,
        &strand_after,
        &escape_comp_before,
        &escape_comp_after,
        &escape_side_keys,
        args.width,
        args.height,
    );
    let lighting_diagnostics = metrics::lighting_doc(&light_before, &light_after, &light_side_keys);
    let fringe_diagnostics = metrics::fringe_doc(
        &fringe_before,
        &fringe_after,
        &fringe_central,
        &strand_before,
        &strand_after,
        args.width,
        args.height,
    );
    let flyaway_diagnostics = metrics::flyaway_doc(
        &strand_before,
        &strand_after,
        &flyaway_proxy,
        &flyaway_side_keys,
        flyaway_guard_rle,
        args.width,
        args.height,
    );
    let translucency_diagnostics = metrics::trans_doc(
        &trans_proxy,
        &trans_side_keys,
        trans_guard_mask,
        args.width,
        args.height,
    );
    let colour_diagnostics =
        metrics::col_doc(&colour_proxy, &colour_side_keys, args.width, args.height);
    let contrast_diagnostics = metrics::contrast_doc(
        &contrast_proxy,
        &contrast_side_keys,
        args.width,
        args.height,
    );
    let mut tone_side_keys: Vec<String> = Vec::new();
    tone_side_keys.extend(flyaway_side_keys.iter().cloned());
    tone_side_keys.extend(trans_side_keys.iter().cloned());
    tone_side_keys.extend(contrast_side_keys.iter().cloned());
    tone_side_keys.sort();
    tone_side_keys.dedup();
    let hairline_tone_diagnostics = metrics::hairline_tone_doc(
        &tone_proxy,
        tone_guard_mask
            .map(|m| metrics::annulus_rle(&m, args.width as usize, args.height as usize)),
        &colour_diagnostics,
        &tone_side_keys,
        args.width,
        args.height,
    );
    let tip_fray_diagnostics = metrics::tip_fray_doc(
        &tip_proxy,
        tip_guard_mask,
        metrics::TIP_RECOMPUTE_KEY,
        args.width,
        args.height,
    );
    let strand_fineness_diagnostics = metrics::strand_fineness_doc(
        &fineness_proxy,
        fineness_guard_mask,
        metrics::FINENESS_RECOMPUTE_KEY,
        args.width,
        args.height,
    );

    let parting_root_diagnostics = metrics::parting_root_doc(
        &parting_root_proxy,
        parting_root_guard,
        args.width,
        args.height,
    );
    let mut metrics_doc = serde_json::json!({
        "schema": "voxy.hair.lookdev.metrics.v36",
        "status": "stylised studio look-dev on a synthetic mannequin - NOT photorealistic",
        "resolution": [args.width, args.height],
        "msaa": args.samples,
        "jpeg_quality": args.jpeg_quality,
        "views": args.views,
        "macro_views": camera::MACRO_VIEWS,
        "macro_presets": args.macro_presets,
        "crown_macro_views": [camera::CROWN_MACRO_VIEW],
        "crown_macro_presets": camera::CROWN_MACRO_PRESETS,
        "hairline_macro_views": [camera::HAIRLINE_MACRO_VIEW],
        "hairline_macro_presets": camera::HAIRLINE_MACRO_PRESETS,
        "views_explicit": args.views_explicit,
        "flat_views": args.flat_views,
        "presets": configs.iter().map(|c| c["preset"].clone()).collect::<Vec<_>>(),
        "post": {
            "name": "studio-v36-depth-dof",
            "version": 7,
            "round": 40,
            "image_space_only": true,
            "adds_geometry_or_shading": false,
            "adds_detail": false,
            "description": "round-69 v36 = NEW #3 FLYAWAY/HALO EXTENSION — frizz fine escaping-strand layer (800 dark back/outer strands: wisp class, attach_t .32-.98, length .020-.100 m, radius .025-.07 mm, 3-5 segs, 24-69 deg splay, tone x.62-.92, exposure .55-.82; +8,010 verts / +19,230 idx; stubble block 131,122->139,132 verts, 299,694->318,924 idx; 0.35% of guide verts; hair_scalp 80ec2ebc, hair_ribbons.rs bf18a83f) + wgsl contrast/bright comp (LIFT 1.172->1.176, END_GLINT 4.62, PIVOT .057->.054, GAIN 1.121->1.155, ROLL_WIDTH .130->.126; wgsl ee4669f8; binary f3479f86; root_tufts 954e6134 retained; tip_fray da358f05 unchanged; post/light rig/presets unchanged). flyaway annulus thin coverage 25.2199->26.7559% (+1.536 pp) in 26.5-28.5 band ✓; annulus edge x1.0908 / HF x1.0901 ✓; escape hair coverage 28.6606->29.4851% (+0.82 pp; target >=30 missed by 0.51 pp); hairline_tone held (hairline_roi 2.4353, fringe 1.3441, annulus .6697, rim 1.0929, main_core 2.4601, wisp 39,922); contrast .6034/.6701/.5481 ✓, bright .40675/.07195% ✓, clip 872 ✓; face max 14.0 ✓; dark 1,155/878/215/62/run 6 ✓; low-sat 24.99% ✓; wolf 18,835/.3806/skin 14.60; pink up (all 330,464 +0.83%, crown 1,719 +2.44%); strand coverage 42.728% (+1.14 pp); DOF non-hair AA-fringe heuristic 10000/5000; evidence 38.39 MiB. earlier layers retained: round-67 root-emergence micro-tufts, round-66 negative result (STRIPS 60->72 rejected -> reverted), round-65 wisp-class-only trim (wgsl 414f79b0), round-64 residual-guard trim, round-63 tip-fray visibility retune, round-62 nudge-reverted + all-46 up-do zero-proof, round-61 medium tier, round-60 tip-fray layer, round-59 r58 fine trim, round-58 r57 polish, round-57 strand-class-aware wisp mask, round-56 partial recovery, round-55 white-wisp follow-up, round-54 task-255 grey suppression, task-252 containment/saturation, task-249 highlight-rolloff hotfix, task-246 contrast/DR. Post chain UNCHANGED since round 36: flat-grey render -> hair-weighted linear highlight bloom + warm halation -> refined filmic tone/contrast/saturation -> composite over a procedural studio backdrop -> lens vignette -> deterministic uniform grain; subject-aware depth-of-field (1x Depth32Float pass, linear view depth, CoC per pixel, hair-mask pixels pinned to CoC 0; hair_pixels_blurred = 0 on all 69 frames). 69 frames = 50 base + 15 macro + 2 crown macros + 2 hairline macros; reference calibration gap closure v34->v36 (8 boards, fixed manual hair-region ROIs, ratio-of-means; not a calibrated match; no perceptual score).",
            "params": {
                "exposure": look.exposure,
                "contrast": look.contrast,
                "saturation": look.saturation,
                "shoulder": look.shoulder,
                "balance": look.balance,
                "vignette": look.vignette,
                "grain_amplitude_8bit": look.grain,
                "grain_seed": look.seed,
                "bloom_threshold": look.bloom_threshold,
                "bloom_knee": look.bloom_knee,
                "off_hair_bloom_threshold": look.off_hair_bloom_threshold,
                "off_hair_bloom_knee": look.off_hair_bloom_knee,
                "bloom_sigma": look.bloom_sigma,
                "bloom_strength": look.bloom_strength,
                "halation_threshold": look.halation_threshold,
                "off_hair_halation_threshold": look.off_hair_halation_threshold,
                "halation_sigma": look.halation_sigma,
                "halation_strength": look.halation_strength,
                "halation_tint": look.halation_tint,
                "max_added": look.max_added,
                "dof_sigma": look.dof_sigma,
            },
            "dof": {
                "v2_backdrop_layer": "round-35 background layer: procedural backdrop + floor + practical discs, Gaussian sigma 7 px at half-resolution then upsampled; applied to background pixels only",
                "v3_depth_pass": "one extra single-sample 1x depth pass per view through the same SceneRenderer (new_msaa4 keeps 1x pipelines), same geometry/camera/clear/draw set, into a caller-created Depth32Float RENDER_ATTACHMENT|COPY_SRC target; copied to a MAP_READ buffer (bytes_per_row padded to 256) and reconstructed to linear view depth (near 0.01 m, far 10 m). The renderer does not retain its MSAA depth attachment, so this explicit 1x pass is the depth source.",
                "v3_coc": "z_view = near*far/(far - d*(far-near)); focus = camera target distance (hair plane); rel = |z_view-focus|/z_view; CoC_px = max_coc * clamp((rel-deadzone)/(1-deadzone),0,1)^falloff; hair-mask pixels pinned to CoC 0; pixels blended v2 -> Gaussian-blurred v2 by coc/max_coc",
                "note": "v3 is subject-aware only in the sense of depth-driven CoC on an image-space post after the render: far background and out-of-focus near/far non-hair pixels are defocused; the hair/focal plane is pinned sharp and is byte-identical to v2 (proved in v3_vs_v2 hair mean_abs_diff / edge / HF); non-hair in-focus face/eyes stay sharp (CoC 0 inside the focus deadzone). It is NOT ray-traced lens bokeh, has no aperture shape/cat-eye, no fake foreground occlusion, no depth-buffer change to the render; the renderer still does not retain its MSAA depth.",
            },
            "bloom": {
                "space": "linear light (Rec.709 luminance threshold), hair-weighted: hair-partition highlights use the lower threshold; non-hair subject highlights (skin/eyes) use the higher off-hair threshold so the face does not wash out; backdrop never contributes",
                "threshold": look.bloom_threshold,
                "knee": look.bloom_knee,
                "off_hair_threshold": look.off_hair_bloom_threshold,
                "off_hair_knee": look.off_hair_bloom_knee,
                "sigma_px": look.bloom_sigma,
                "strength": look.bloom_strength,
                "bounded_by": "per-channel linear max_added, then filmic shoulder and clamp",
            },
            "halation": {
                "space": "linear light threshold on luminance (hair-weighted like bloom); warm tint applied to blurred highlight energy",
                "threshold": look.halation_threshold,
                "off_hair_threshold": look.off_hair_halation_threshold,
                "sigma_px": look.halation_sigma,
                "strength": look.halation_strength,
                "tint": look.halation_tint,
            },
            "dof_proof_v2_backdrop_layer": dof_diag,
            "dof_v36": dof_proof_v36,
            "round40_post_history": {
                "name": "studio-v15-depth-dof (round 40; same post parameters as round 36-39; historical name)",
                "params": {
                    "exposure": look.exposure,
                    "contrast": look.contrast,
                    "saturation": look.saturation,
                    "shoulder": look.shoulder,
                    "balance": look.balance,
                    "vignette": look.vignette,
                    "grain_amplitude_8bit": look.grain,
                    "grain_seed": look.seed,
                },
                "note": "round-36..58 post parameters are identical (no post change since round 36); v34/ holds the round-58 v34 before-frames and v34-v36-sheet.jpg compares them with the round-69 v36 r58 fine-trim frames (JPEG-domain source-change before/after, not a post A/B; v34 and v36 both q91 base/q83 macro - same quality settings). Round-36 raw-RGBA v2->v3 proof (hair mean_abs_diff 0.0, edge/HF 1.000) is recorded in the round-36 history/rubric.",
            },
            "flat_grey_baseline": "untouched render, clear (0.11,0.12,0.14) linear, no post",
        },
        "best_face_path": {
            "generated_eyes": "active: FemaleEyeSurface::new(..., directional=true) with generated meshes, generated sclera/iris mip textures and directional studio reflections; OFFLINE occlusion trace against the groom/face; legacy eye globes removed via partition_globes",
            "complexion": "active: female_complexion::atlas_for_parameters(&face_parameters) (parameter-aware atlas, same as interactive scene)",
            "brows_lashes": "active: FaceFeatures brow/lash geometry is part of mesh_with_hair_ribbons() (already present in round-34 gallery/lookdev; unchanged)",
            "skin": "female_material.wgsl with show_complexion=true, show_skin=false, surface_diffusion_enabled default; static rest-pose mesh path (same family as hair_gallery, plus generated eyes)",
            "skin_microdetail": "verified ACTIVE in round 37 (not tint-only): female_material.wgsl (loaded via female_eyes::MATERIAL_SHADER) samples the atlas parameter half at material_uv = uv + (0.5,0): parameters.r = roughness (clamped 0.15..0.9, fed to skin_area_highlight GGX), parameters.g = oil/sebum coverage, parameters.b = microheight (0.5 + height/0.002) sampled by filtered_microheight(±x/±y) and converted to a normal gradient; atlas_for_parameters packs roughness/sebum/microheight in that half from FaceParameters (defaults skin_pores=1.0, skin_makeup=1.0). So pore/microheight/roughness data already reaches the body shader; no new wiring was needed and no material edits or post-space pores were added. Limits: atlas resolution + analytic skin BSDF; skin still reads as a smooth mannequin (criterion 6)",
        },
        "frames": frame_metrics,
        "dark_stroke": dark_stroke,
        "scalp_coverage": scalp_coverage,
        "strand_density": strand_density,
        "wisp_diagnostics": wisp_diagnostics,
        "escape_diagnostics": escape_diagnostics,
        "lighting_diagnostics": lighting_diagnostics,
        "fringe_diagnostics": fringe_diagnostics,
        "flyaway_diagnostics": flyaway_diagnostics,
        "translucency_diagnostics": translucency_diagnostics,
        "colour_diagnostics": colour_diagnostics,
        "contrast_diagnostics": contrast_diagnostics,
        "hairline_tone_diagnostics": hairline_tone_diagnostics,
        "tip_fray_diagnostics": tip_fray_diagnostics,
        "strand_fineness_diagnostics": strand_fineness_diagnostics,
        "parting_root_diagnostics": parting_root_diagnostics,
        "references": reference_metrics,
        "determinism": determinism,
        "notes": [
            "Objective diagnostics are display-referred statistics (luma 0..1, Rec.709; edge/hf energy in luma units); they are NOT perceptual scores.",
            "Hair mask comes from a hair-only render vs the flat clear colour; flat->v36 A/B and v34->v36 comparisons are computed on that mask. Background stats use the complement (flat-grey coverage alpha < 0.05).",
            "Round-69 reference calibration gap closure (lookdev v36; v34->v36): `reference_calibration` compares the 8 existing reference boards with fixed manual hair-region ROIs (not segmentation; boxes documented as fractions + pixel boxes per side) on native Pexels reference photos vs shipped render frames, same-scale stats (mean luma, p05/p50/p95, contrast, R/B, saturation mean/std, warmth, edge/HF, dark/bright share, hue spread), full-frame + 12%-border peripheral-band context, 32-bin ROI luma histogram overlap, per-board gaps (render−reference) & ratios and base/macro/all group means. NOT a calibrated match (different person/hair type/lighting/lens/DOF/post/JPEG); gaps are descriptive only; no perceptual score; #8 still not met.",
            "Round-69 DOF integrity: on every one of the 69 v36 frames hair-mask pixels are pinned to CoC 0 before JPEG encoding and dof.hair_pixels_blurred = 0; depth-CoC only defocuses background / far non-hair subject / near foreground. Hair-only macros (macro-braid/macro-end) and the hair-only back/detail views blur only the empty clear-colour gradient (no real backdrop); macro-part, macro-crown, macro-hairline and base head/backdrop views have a real backdrop. macro-part non-hair subject blur is 21-1,642 px (<=0.08% of frame; head/scalp essentially sharp; escape/fringe/flyaway strands add some foreground-depth pixels); macro-crown is head-included top view (crown/whorl exposed, far head rim defocused); macro-hairline is head-included front hairline/temple close-up: real backdrop defocused (1.1-1.3 M px), face/forehead in focus (non-hair subject blur 357-693 px, <=0.04% of frame; fringe strands in front of the forehead add foreground-depth pixels). Round-36 raw-RGBA v2->v3 proof (hair mean_abs_diff 0.0, edge/HF ratio 1.000) remains history; shipped q94 JPEGs showed only block-edge bleed (5.11% hair-mask px, max 11/255, 0 after eroding 8 px). v34->v36 is NOT a post A/B: round-48 v34 evidence (task-234 sources, JPEG q91 base/q83 macro) vs round-49 v36 (task-237 sources, same q91 base/q83 macro) - differences include the task-240 per-filament colour variation (tone/saturation; geometry unchanged) and JPEG encoding; v34-v36-sheet.jpg is a JPEG-domain source-change before/after (same quality). Background edge/HF ratios describe the blurred backdrop, not an image-quality score.",            "Round-49 views + reference boards: 15 macro frames = 5 presets x 3 macro views + 2 crown macro frames (sleek-long-macro-crown, bubble-ponytail-macro-crown; head-included top view of the crown/whorl, 24 deg) + 2 hairline macro frames (chignon-macro-hairline, high-ponytail-macro-hairline; head-included front hairline/temple close-up, 24 deg, ~0.35 m) = 69 frames. macro cameras are refit from framed hair-subset bounds (bbox centre, full subset in frame, 0.27-0.72 m); macro-part/macro-crown/macro-hairline are head-included, macro-braid/macro-end are hair-only. 8 reference boards = 4 base style boards + 4 macro close-up boards (macro-braid vs braid-macro-braid; macro-curly vs curly-macro-braid; macro-part vs chignon-macro-part; macro-end vs soft-waves-macro-end) using licensed Pexels close-ups. All boards are NOT calibrated matches (different person/lighting/lens/post); no perceptual score. Round-46 changes are the task-231 feathered-fringe layer + fringe_diagnostics; retained: round-45 soft area-light key / studio ambient (task-228), round-44 escape strands (task-225), round-43 long wisps (task-222), round-42 60 strips (task-219); the hairline macros + extended scalp_coverage diagnostics arrived in round 41; the 2 crown macros + dark_stroke diagnostics arrived in round 39; post is unchanged.",            "Bloom/halation are additive, thresholded, blurred linear-light light-scatter approximations bounded by max_added; they cannot add hair strands or real detail.",            "Studio post (v3 chain re-used unchanged in v34/v36: portrait post + depth-CoC DOF) changes presentation only; it does not change hair geometry, BSDF, AO/self-shadow or physics. The render/lighting rig is unchanged from round 34/35; depth is read from an extra 1x pass, not from a retained renderer target. Round-49 changes visible in frames are the task-240 per-filament melanin/grey/ombre colour variation (sparse lighter/grey/darker strands, hue scatter, subtle root-to-tip ombre; shader-only); retained: round-48 task-237 coloured forward transmission + MS wrap, round-47 task-234 flyaway taming + fine halo, round-46 task-231 feathered fringe, round-45 task-228 soft area-light key + studio ambient, round-44 task-225 escape strands, round-43 task-222 long wisps, round-42 task-219 60 strips, round-41 task-216 stubble/baby-hair/root-shadow; round-39 added the body-skin UV/iris-branch fix; round-41 added the crown macro views + extended scalp_coverage + hairline macros; round-39 added dark_stroke re-baselining; round-35 added the macro cameras and bbox refit.",            "Reference diagnostics are whole-image statistics and are not directly comparable to hair-mask render stats (different framing, face, background, lighting, colour and post).",        ],
    });
    if first_render.is_some() {
        metrics_doc["first_frame"] =
            serde_json::json!(first_render.as_ref().map(|(k, _, _)| k.clone()));
    }
    // Round-69 reference calibration gap closure: v34 -> v36 vs the same 8 reference boards
    // (same fixed manual hair-region ROIs; ratio-of-means; NOT a calibrated match; no perceptual score).
    // Prior v34 frames for the 8 calibration render keys: shipped v34/ or committed round-51 frames.
    let mut prior_calib: BTreeMap<String, (Vec<u8>, usize, usize)> = BTreeMap::new();
    for r in &reference_metrics {
        let key = r["render_key"].as_str().unwrap_or("");
        let shipped = args.out_dir.join(format!("v34/{key}.jpg"));
        let alt = side_before_dir
            .as_ref()
            .map(|d| d.join(format!("frames/{key}.jpg")));
        let p = if shipped.is_file() {
            Some(shipped)
        } else if alt.as_ref().is_some_and(|p| p.is_file()) {
            alt
        } else {
            None
        };
        if let Some(p) = p {
            let rgba = metrics::read_jpeg_rgba(&p)?;
            prior_calib.insert(
                key.to_owned(),
                (rgba, args.width as usize, args.height as usize),
            );
        }
    }
    metrics_doc["reference_calibration"] = metrics::reference_calibration_doc(
        &reference_metrics,
        &prior_calib,
        &args.out_dir,
        args.width,
        args.height,
    )?;
    metrics_doc["lookdev_version"] = serde_json::json!(
        "v36 (round-69 NEW #3 FLYAWAY/HALO EXTENSION — frizz fine escaping-strand layer: 800 dark back/outer strands, +8,010 verts / +19,230 idx; hair_scalp.rs 80ec2ebc, hair_ribbons.rs bf18a83f; hair_ribbons.wgsl ee4669f8 (LIFT 1.176, PIVOT .054, GAIN 1.155, ROLL_WIDTH .126); root_tufts 954e6134 retained; tip_fray da358f05 unchanged; flyaway annulus thin coverage 25.2199->26.7559% in band, annulus edge/HF x1.09; escape hair coverage 29.4851% short of 30; strand coverage +1.14 pp & pink up honest misses; round-68 negative result retained (root-tuft extension rejected -> reverted to r67/v34); round-67/66/65/64/63/62/61/60/59/58/57/56/55/54/53/52/51 retained; v34 before-frames in v34/; reference-calibration gap closure)"
    );
    std::fs::write(
        args.out_dir.join("metrics.json"),
        serde_json::to_string(&metrics_doc)?,
    )?;

    let command: Vec<String> = std::env::args().collect();
    let mut preset_inputs: Vec<(PathBuf, String)> = Vec::new();
    let mut references: Vec<(PathBuf, serde_json::Value)> = Vec::new();
    for preset in &presets {
        let path = args.presets_dir.join(format!("{}.json", preset.id));
        preset_inputs.push((path, preset.text.clone()));
    }
    let references_dir = args.out_dir.join("references");
    for reference in &REFERENCES {
        let path = references_dir.join(reference.jpeg_name);
        if path.exists() {
            references.push((path, serde_json::json!({
                "author": reference.author,
                "title": reference.title,
                "source_url": reference.url,
                "license": reference.license,
                "usage": "third-party reference photograph stored for the honest reference board; not generated by this project",
            })));
        }
    }
    let credits = references_dir.join("CREDITS.md");
    if credits.exists() {
        references.push((
            credits,
            serde_json::json!({"role": "reference credits and license notes"}),
        ));
    }
    let provenance = provenance::build_provenance(
        &command,
        &args.out_dir,
        args.width,
        args.height,
        args.samples == 4,
        &format!("{} / {:?}", gpu.adapter, gpu.backend),
        &preset_inputs,
        &references,
        &configs,
    )?;
    std::fs::write(
        args.out_dir.join("provenance.json"),
        serde_json::to_string_pretty(&provenance)?,
    )?;
    println!(
        "HAIR LOOKDEV PASS: {} presets, {} views, {} frames, reference boards={}, elapsed={:.1}s, out={}",
        presets.len(),
        args.views.len(),
        frame_metrics.len(),
        reference_metrics.len(),
        started.elapsed().as_secs_f32(),
        args.out_dir.display()
    );
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("HAIR LOOKDEV ERROR: {error}");
        std::process::exit(1);
    }
}
