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

use glam::{Mat4, Vec3};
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

#[path = "hair_lookdev/camera.rs"]
mod camera;
#[path = "hair_lookdev/metrics.rs"]
mod metrics;
#[path = "hair_lookdev/post.rs"]
mod post;
#[path = "hair_lookdev/provenance.rs"]
mod provenance;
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

/// Licensed Pexels reference photographs (see references/CREDITS.md). The
/// boards are NOT calibrated comparisons: pose, lighting, hair type, lens and
/// depth of field differ; they exist to make the gaps concrete and honest.
struct Reference {
    style: &'static str,
    key: &'static str,
    png_stem: &'static str,
    jpeg_name: &'static str,
    author: &'static str,
    title: &'static str,
    url: &'static str,
    license: &'static str,
    render_caption: &'static str,
    ref_caption: &'static str,
    note: &'static str,
}

const REFERENCES: [Reference; 4] = [
    Reference {
        style: "braid",
        key: "braid-detail",
        png_stem: "braid-kelvin-garba-31473242",
        jpeg_name: "braid-kelvin-garba-31473242.jpg",
        author: "Kelvin Garba",
        title: "Elegant Braided Hairstyle with Bead Adornments",
        url: "https://www.pexels.com/photo/elegant-braided-hairstyle-with-bead-adornments-31473242/",
        license: "Pexels License (free to use; attribution not required, credited here)",
        render_caption: "RENDER: BRAID / DETAIL - STUDIO POST V2",
        ref_caption: "REFERENCE: KELVIN GARBA / PEXELS 31473242",
        note: "MISMATCH: BOX BRAIDS WITH BEADS IN AN UPDO VS SINGLE LOW ROPE BRAID IN A HAIR-ONLY DETAIL CROP; DIFFERENT POSE, LIGHT, LENS AND BLUR. NOT A CALIBRATED MATCH.",
    },
    Reference {
        style: "soft-waves",
        key: "soft-waves-detail",
        png_stem: "waves-alexander-mass-31052908",
        jpeg_name: "waves-alexander-mass-31052908.jpg",
        author: "Alexander Mass",
        title: "Elegant Blonde Hair in Modern Indoor Setting",
        url: "https://www.pexels.com/photo/elegant-blonde-hair-in-modern-indoor-setting-31052908/",
        license: "Pexels License (free to use; attribution not required, credited here)",
        render_caption: "RENDER: SOFT-WAVES / DETAIL - STUDIO POST V2",
        ref_caption: "REFERENCE: ALEXANDER MASS / PEXELS 31052908",
        note: "MISMATCH: LONG BLONDE WAVES IN A BRIGHT INTERIOR VS SHORT BRUNET WAVES IN A HAIR-ONLY DETAIL CROP; POSE, LIGHT, COLOUR AND BACKGROUND DIFFER. NOT A CALIBRATED MATCH.",
    },
    Reference {
        style: "curly",
        key: "curly-closeup",
        png_stem: "curly-pietro-henricky-34244334",
        jpeg_name: "curly-pietro-henricky-34244334.jpg",
        author: "Pietro Henricky",
        title: "Stylish Portrait of a Woman with Curly Hair",
        url: "https://www.pexels.com/photo/stylish-portrait-of-a-woman-with-curly-hair-34244334/",
        license: "Pexels License (free to use; attribution not required, credited here)",
        render_caption: "RENDER: CURLY / CLOSEUP - STUDIO POST V2",
        ref_caption: "REFERENCE: PIETRO HENRICKY / PEXELS 34244334",
        note: "MISMATCH: PHOTOGRAPHED MODEL WITH FACE, MAKEUP, STUDIO LIGHT AND DENSE HIGHLIGHTED CURLS VS SYNTHETIC MANNEQUIN; POSE, LIGHT AND HAIR COLOUR DIFFER. NOT A CALIBRATED MATCH.",
    },
    Reference {
        style: "chignon",
        key: "chignon-crown",
        png_stem: "updo-abubakar-mamman-38552575",
        jpeg_name: "updo-abubakar-mamman-38552575.jpg",
        author: "abubakar mamman",
        title: "Top View of a Woman with a Natural Chignon",
        url: "https://www.pexels.com/fr-fr/photo/vue-de-dessus-d-une-femme-avec-un-chignon-naturel-38552575/",
        license: "Pexels License (free to use; attribution not required, credited here)",
        render_caption: "RENDER: CHIGNON / CROWN - STUDIO POST V2",
        ref_caption: "REFERENCE: ABUBAKAR MAMMAN / PEXELS 38552575",
        note: "MISMATCH: TOP-DOWN NATURAL TEXTURED AFRO CHIGNON IN DAYLIGHT VS SMOOTH LOW CHIGNON IN STUDIO LIGHT; TEXTURE, POSE, LIGHT AND COLOUR DIFFER. NOT A CALIBRATED MATCH.",
    },
];

#[derive(Clone, Debug)]
struct Args {
    out_dir: PathBuf,
    presets_dir: PathBuf,
    references_png_dir: Option<PathBuf>,
    width: u32,
    height: u32,
    samples: u32,
    jpeg_quality: u8,
    only: Option<Vec<String>>,
    views: Vec<String>,
    flat_views: Vec<String>,
    self_test: bool,
    no_references: bool,
    no_sheets: bool,
}

impl Args {
    fn parse() -> Result<Self, String> {
        let mut args = Self {
            out_dir: PathBuf::from(DEFAULT_OUT),
            presets_dir: PathBuf::from("assets/characters/hair-presets"),
            references_png_dir: None,
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            samples: 4,
            jpeg_quality: 93,
            only: None,
            views: camera::VIEWS.iter().map(|s| (*s).to_owned()).collect(),
            flat_views: DEFAULT_FLAT_VIEWS.iter().map(|s| (*s).to_owned()).collect(),
            self_test: false,
            no_references: false,
            no_sheets: false,
        };
        let split = |text: String| -> Vec<String> {
            text.split(',')
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        };
        let mut it = std::env::args().skip(1);
        while let Some(arg) = it.next() {
            let value = |it: &mut std::iter::Skip<std::env::Args>| -> Result<String, String> {
                it.next().ok_or_else(|| format!("{arg} requires a value"))
            };
            match arg.as_str() {
                "--out-dir" => args.out_dir = PathBuf::from(value(&mut it)?),
                "--presets-dir" => args.presets_dir = PathBuf::from(value(&mut it)?),
                "--references-png-dir" => {
                    args.references_png_dir = Some(PathBuf::from(value(&mut it)?));
                }
                "--width" => {
                    args.width = value(&mut it)?
                        .parse()
                        .map_err(|e| format!("--width: {e}"))?;
                }
                "--height" => {
                    args.height = value(&mut it)?
                        .parse()
                        .map_err(|e| format!("--height: {e}"))?;
                }
                "--samples" => {
                    args.samples = value(&mut it)?
                        .parse()
                        .map_err(|e| format!("--samples: {e}"))?;
                }
                "--jpeg-quality" => {
                    args.jpeg_quality = value(&mut it)?
                        .parse()
                        .map_err(|e| format!("--jpeg-quality: {e}"))?;
                }
                "--only" => args.only = Some(split(value(&mut it)?)),
                "--views" => args.views = split(value(&mut it)?),
                "--flat-views" => args.flat_views = split(value(&mut it)?),
                "--self-test" => args.self_test = true,
                "--no-references" => args.no_references = true,
                "--no-sheets" => args.no_sheets = true,
                "--help" | "-h" => {
                    println!(
                        "hair_lookdev [--out-dir DIR] [--presets-dir DIR] [--only a,b] [--views back,side,crown,detail,closeup] [--flat-views back,closeup] [--width W --height H --samples 4] [--jpeg-quality Q] [--references-png-dir DIR] [--no-references] [--no-sheets] [--self-test]"
                    );
                    std::process::exit(0);
                }
                other => return Err(format!("unknown argument {other}")),
            }
        }
        if args.width < 64 || args.height < 64 || args.samples == 0 || args.samples > 4 {
            return Err("invalid resolution or samples".into());
        }
        for view in args.views.iter().chain(args.flat_views.iter()) {
            if !camera::VIEWS.contains(&view.as_str()) {
                return Err(format!(
                    "unknown view {view}; valid: {}",
                    camera::VIEWS.join(",")
                ));
            }
        }
        if args.views.is_empty() {
            return Err("no views selected".into());
        }
        Ok(args)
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

fn rgba_to_rgb(rgba: &[u8]) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(rgba.len() / 4 * 3);
    for p in rgba.chunks_exact(4) {
        rgb.extend_from_slice(&p[..3]);
    }
    rgb
}

fn rgb_to_rgba(rgb: &[u8]) -> Vec<u8> {
    let mut rgba = Vec::with_capacity(rgb.len() / 3 * 4);
    for p in rgb.chunks_exact(3) {
        rgba.extend_from_slice(p);
        rgba.push(255);
    }
    rgba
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
        "HAIR LOOKDEV: adapter={} backend={} target={}x{} samples={} presets={} views={} flat_views={} post=studio-v2-portrait (v1 round-34 kept for before/after) quality={}",
        gpu.adapter,
        gpu.backend,
        args.width,
        args.height,
        args.samples,
        presets.len(),
        args.views.join(","),
        args.flat_views.join(","),
        args.jpeg_quality
    );
    std::fs::create_dir_all(args.out_dir.join("frames"))?;
    std::fs::create_dir_all(args.out_dir.join("ab-flat"))?;
    std::fs::create_dir_all(args.out_dir.join("v1"))?;
    std::fs::create_dir_all(args.out_dir.join("reference-boards"))?;
    let look = look_config();
    let v1look = post::StudioLook::default();
    let backdrop = post::backdrop_portrait(args.width, args.height, &look);
    let cell_w = (CONTACT_WIDTH / args.views.len() as u32) & !1;
    let cell_h = (cell_w * args.height / args.width).max(1) & !1;
    let ab_cols: Vec<String> =
        if args.flat_views.len() == 2 && args.flat_views.iter().all(|v| args.views.contains(v)) {
            vec![
                format!("flat {}", args.flat_views[0]),
                format!("studio v2 {}", args.flat_views[0]),
                format!("flat {}", args.flat_views[1]),
                format!("studio v2 {}", args.flat_views[1]),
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
    let v1v2_cols: Vec<String> =
        if args.flat_views.len() == 2 && args.flat_views.iter().all(|v| args.views.contains(v)) {
            vec![
                format!("v1 {}", args.flat_views[0]),
                format!("v2 {}", args.flat_views[0]),
                format!("v1 {}", args.flat_views[1]),
                format!("v2 {}", args.flat_views[1]),
            ]
        } else {
            Vec::new()
        };
    let v1v2_cell_w = if v1v2_cols.is_empty() {
        0
    } else {
        (CONTACT_WIDTH / v1v2_cols.len() as u32) & !1
    };
    let v1v2_cell_h = if v1v2_cols.is_empty() {
        0
    } else {
        (v1v2_cell_w * args.height / args.width).max(1) & !1
    };
    let mut contact_rows: Vec<sheet::ContactRow> = Vec::new();
    let mut ab_rows: Vec<sheet::ContactRow> = Vec::new();
    let mut v1v2_rows: Vec<sheet::ContactRow> = Vec::new();
    let mut frame_metrics: Vec<serde_json::Value> = Vec::new();
    let mut reference_metrics: Vec<serde_json::Value> = Vec::new();
    let mut full_frames: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut configs: Vec<serde_json::Value> = Vec::new();
    let mut first_render: Option<(String, Vec<u8>, Vec<u8>, Vec<u8>)> = None;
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
        let mut ab_thumbs: Vec<Vec<u8>> = Vec::new();
        let mut v1v2_thumbs: Vec<Vec<u8>> = Vec::new();
        let mut cameras: serde_json::Map<String, serde_json::Value> = serde_json::Map::new();
        for view in &args.views {
            let cam = camera::look_camera(view, aspect, &guides)?;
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
            let (studio, pstats) = post::studio_v2(
                &normal,
                args.width,
                args.height,
                &look,
                &backdrop,
                &hair_mask,
            );
            let studio_rgb = rgba_to_rgb(&studio);
            let flat_rgb = rgba_to_rgb(&normal);
            // Round-34 studio post (v1) is reproduced for the 20 flat-view
            // before/after pairs only; the main frames are v2.
            let v1 = post::studio(&normal, args.width, args.height, &v1look);
            let v1_rgb = rgba_to_rgb(&v1);
            let key = format!("{}-{}", preset.id, view);
            let frame_path = args.out_dir.join(format!("frames/{key}.jpg"));
            sheet::write_jpeg_rgb(
                &frame_path,
                &studio_rgb,
                args.width,
                args.height,
                args.jpeg_quality,
            )?;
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
                let v1_path = args.out_dir.join(format!("v1/{key}.jpg"));
                sheet::write_jpeg_rgb(
                    &v1_path,
                    &v1_rgb,
                    args.width,
                    args.height,
                    args.jpeg_quality,
                )?;
                entry["ab_flat"] =
                    metrics::ab_compare(&normal, &studio, args.width, args.height, &hair_mask);
                entry["v1"] = metrics::region_stats(&v1, args.width, args.height, &hair_mask);
                entry["v2_vs_v1"] = metrics::version_compare(
                    &v1,
                    &studio,
                    args.width,
                    args.height,
                    &hair_mask,
                    &background_mask,
                );
            }
            entry["whole_frame_studio"] = metrics::image_stats(&studio, args.width, args.height);
            entry["render_ms"] = serde_json::json!(frame_started.elapsed().as_millis());
            frame_metrics.push(entry);
            cameras.insert(view.clone(), serde_json::json!({"eye": cam.eye, "target": cam.target, "distance_m": cam.distance_m, "fov_deg": cam.fov_deg}));
            if first_render.is_none() {
                first_render = Some((key.clone(), studio.clone(), normal.clone(), v1.clone()));
            }
            if REFERENCES.iter().any(|r| r.key == key) {
                full_frames.insert(key.clone(), studio_rgb.clone());
            }
            if !args.no_sheets {
                thumbs.push(sheet::scale_rgb(
                    &studio_rgb,
                    args.width,
                    args.height,
                    cell_w,
                    cell_h,
                ));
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
                if !v1v2_cols.is_empty() && v1v2_cols.iter().any(|c| c.ends_with(view.as_str())) {
                    v1v2_thumbs.push(sheet::scale_rgb(
                        &v1_rgb,
                        args.width,
                        args.height,
                        v1v2_cell_w,
                        v1v2_cell_h,
                    ));
                    v1v2_thumbs.push(sheet::scale_rgb(
                        &studio_rgb,
                        args.width,
                        args.height,
                        v1v2_cell_w,
                        v1v2_cell_h,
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
            if !ab_cols.is_empty() && ab_thumbs.len() == ab_cols.len() {
                ab_rows.push(sheet::ContactRow {
                    label: preset.id.clone(),
                    thumbs: ab_thumbs,
                });
            }
            if !v1v2_cols.is_empty() && v1v2_thumbs.len() == v1v2_cols.len() {
                v1v2_rows.push(sheet::ContactRow {
                    label: preset.id.clone(),
                    thumbs: v1v2_thumbs,
                });
            }
        }
        let mut mesh_hasher = blake3::Hasher::new();
        mesh_hasher.update(bytemuck::cast_slice(mesh.vertices()));
        mesh_hasher.update(bytemuck::cast_slice(mesh.indices()));
        let mesh_blake3 = mesh_hasher.finalize().to_hex().to_string();
        configs.push(serde_json::json!({
            "preset": preset.id,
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
    if let Some((key, studio_first, flat_first, v1_first)) = &first_render {
        let (preset_id, view) = key.split_once('-').ok_or("bad key")?;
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
        let (body, hair) = upload_preset(&gpu, &mesh, &material)?;
        let cam = camera::look_camera(view, aspect, &guides)?;
        let (normal2, hair_only2) = gpu.render_view(
            &body,
            &hair,
            &cam.camera,
            camera::includes_body(view),
            Some(&eye),
        )?;
        let determinism_hair_mask =
            post::hair_mask(&hair_only2, args.width, args.height, post::BG_SRGB);
        let (studio2, _) = post::studio_v2(
            &normal2,
            args.width,
            args.height,
            &look,
            &backdrop,
            &determinism_hair_mask,
        );
        let v1_2 = post::studio(&normal2, args.width, args.height, &v1look);
        let flat_same = normal2 == *flat_first;
        let studio_same = studio2 == *studio_first;
        let v1_same = v1_2 == *v1_first;
        determinism = serde_json::json!({
            "frame": key,
            "flat_bytes_identical": flat_same,
            "v1_bytes_identical": v1_same,
            "studio_bytes_identical": studio_same,
            "studio_post": "studio-v2-portrait",
            "flat_sha256": provenance::sha256_hex(&normal2),
            "v1_sha256": provenance::sha256_hex(&v1_2),
            "studio_sha256": provenance::sha256_hex(&studio2),
            "note": "re-render of the first frame at the end of the same process (generated eyes active); expected byte-identical for flat, round-34 v1 and round-35 v2 post after the warm-up pass",
        });
        eprintln!(
            "determinism: {key} flat_identical={flat_same} v1_identical={v1_same} studio_v2_identical={studio_same}"
        );
    }

    if !args.no_sheets && !contact_rows.is_empty() {
        let views: Vec<String> = args.views.iter().map(|v| v.to_uppercase()).collect();
        let (rgb, w, h) =
            sheet::compose_contact_sheet(&contact_rows, &views, CONTACT_WIDTH, CONTACT_HEIGHT);
        sheet::write_jpeg_rgb(&args.out_dir.join("contact-sheet.jpg"), &rgb, w, h, 92)?;
        eprintln!("contact sheet {w}x{h}");
        if !ab_rows.is_empty() && ab_rows.len() == contact_rows.len() {
            let cols: Vec<String> = ab_cols.iter().map(|c| c.to_uppercase()).collect();
            let (rgb, w, h) =
                sheet::compose_ab_sheet(&ab_rows, &cols, CONTACT_WIDTH, CONTACT_HEIGHT);
            sheet::write_jpeg_rgb(&args.out_dir.join("ab-sheet.jpg"), &rgb, w, h, 92)?;
            eprintln!("A/B sheet {w}x{h}");
        }
        if !v1v2_rows.is_empty() && v1v2_rows.len() == contact_rows.len() {
            let cols: Vec<String> = v1v2_cols.iter().map(|c| c.to_uppercase()).collect();
            let (rgb, w, h) =
                sheet::compose_v1v2_sheet(&v1v2_rows, &cols, CONTACT_WIDTH, CONTACT_HEIGHT);
            sheet::write_jpeg_rgb(&args.out_dir.join("v1-v2-sheet.jpg"), &rgb, w, h, 92)?;
            eprintln!("v1->v2 sheet {w}x{h}");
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
                        "HONEST REFERENCE BOARD - {}",
                        reference.style.to_uppercase()
                    ),
                    reference.render_caption,
                    reference.ref_caption,
                    reference.note,
                );
                let path = args
                    .out_dir
                    .join(format!("reference-boards/board-{}.jpg", reference.style));
                sheet::write_jpeg_rgb(&path, &board, bw, bh, 91)?;
                let ref_rgba = rgb_to_rgba(&reference_rgb);
                reference_metrics.push(serde_json::json!({
                    "style": reference.style,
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
    let mut metrics_doc = serde_json::json!({
        "schema": "voxy.hair.lookdev.metrics.v2",
        "status": "stylised studio look-dev on a synthetic mannequin - NOT photorealistic",
        "resolution": [args.width, args.height],
        "msaa": args.samples,
        "jpeg_quality": args.jpeg_quality,
        "views": args.views,
        "flat_views": args.flat_views,
        "presets": configs.iter().map(|c| c["preset"].clone()).collect::<Vec<_>>(),
        "post": {
            "name": "studio-v2-portrait",
            "version": 2,
            "round": 35,
            "image_space_only": true,
            "adds_geometry_or_shading": false,
            "adds_detail": false,
            "description": "flat-grey render -> linear-light highlight bloom + warm halation (thresholded, blurred, bounded) -> refined filmic tone/contrast/saturation -> composite over a new procedural studio backdrop (warm key pool, cool rim falloff, soft floor/horizon, out-of-focus practical orbs) that is Gaussian-blurred as a BACKGROUND LAYER ONLY -> soft lens vignette -> deterministic uniform grain. No sharpening, cloning, texture synthesis, AI detail, subject-side DOF blur or depth-buffer readback.",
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
                "target": "background layer only: procedural backdrop + floor + out-of-focus orbs",
                "blur": "Gaussian sigma 7 px at 1920x1080 (full-res equivalent), performed on the half-res background layer then bilinearly upsampled",
                "subject_blur_sigma": 0.0,
                "subject_pixels_spatially_filtered": false,
                "note": "the renderer depth buffer is not read back; there is no depth-based subject DOF/bokeh. Hair and face pixels are never convolved by the DOF pass; they only receive the global tone, additive bloom/halation, vignette and grain. Before/after edge+high-frequency ratios on the hair mask are recorded in v2_vs_v1.",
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
            "dof_proof": dof_diag,
            "v1_round34": {
                "name": "studio-v1",
                "params": {
                    "exposure": v1look.exposure,
                    "contrast": v1look.contrast,
                    "saturation": v1look.saturation,
                    "shoulder": v1look.shoulder,
                    "balance": v1look.balance,
                    "vignette": v1look.vignette,
                    "grain_amplitude_8bit": v1look.grain,
                    "grain_seed": v1look.seed,
                },
                "note": "round-34 studio post kept unchanged for the 20 flat-view before/after pairs (v1/) and v1-v2-sheet.jpg; not the main frames",
            },
            "flat_grey_baseline": "untouched render, clear (0.11,0.12,0.14) linear, no post",
        },
        "best_face_path": {
            "generated_eyes": "active: FemaleEyeSurface::new(..., directional=true) with generated meshes, generated sclera/iris mip textures and directional studio reflections; OFFLINE occlusion trace against the groom/face; legacy eye globes removed via partition_globes",
            "complexion": "active: female_complexion::atlas_for_parameters(&face_parameters) (parameter-aware atlas, same as interactive scene)",
            "brows_lashes": "active: FaceFeatures brow/lash geometry is part of mesh_with_hair_ribbons() (already present in round-34 gallery/lookdev; unchanged)",
            "skin": "female_material.wgsl with show_complexion=true, show_skin=false, surface_diffusion_enabled default; static rest-pose mesh path (same family as hair_gallery, plus generated eyes)",
            "note": "round-34 lookdev used legacy globe material + the static complexion atlas; round-35 wires generated eyes (FemaleEyeSurface) + the parameter-aware atlas into hair_lookdev. Hair-only views (back/detail) do not draw eyes by design; side/crown/closeup do. The v1/ frames are the round-34 studio post applied to the current flat render (generated eyes + task-198 ribbons), so v1-v2 isolates the post change only; the actual round-34 evidence used legacy eyes and task-196 ribbons.",
        },
        "frames": frame_metrics,
        "references": reference_metrics,
        "determinism": determinism,
        "notes": [
            "Objective diagnostics are display-referred statistics (luma 0..1, Rec.709; edge/hf energy in luma units); they are NOT perceptual scores.",
            "Hair mask comes from a hair-only render vs the flat clear colour; flat->v2 A/B and v1->v2 comparisons are computed on that mask. Background stats use the complement (flat-grey coverage alpha < 0.05).",
            "v2_vs_v1 hair-mask edge/high-frequency ratios stay near 1: the DOF blur is background-only and hair pixels are not spatially filtered (bloom adds low-frequency glow, not sharpness). Background edge/high-frequency ratios describe the new blurred backdrop, not an image-quality score.",
            "Bloom/halation are additive, thresholded, blurred linear-light light-scatter approximations bounded by max_added; they cannot add hair strands or real detail.",
            "Studio post changes presentation only; it does not change hair geometry, BSDF, AO/self-shadow or physics. The render/lighting rig is unchanged from round 34.",
            "Reference diagnostics are whole-image statistics and are not directly comparable to hair-mask render stats (different framing, face, background, lighting, colour and post).",
        ],
    });
    if first_render.is_some() {
        metrics_doc["first_frame"] =
            serde_json::json!(first_render.as_ref().map(|(k, _, _, _)| k.clone()));
    }
    std::fs::write(
        args.out_dir.join("metrics.json"),
        serde_json::to_string_pretty(&metrics_doc)?,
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
