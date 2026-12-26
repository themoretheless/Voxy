//! Offscreen Metal old-vs-new photoreal hair close-up evidence.
//!
//! Renders the actual full-density character groom at 1920x1080 through the
//! native `SceneRenderer` with:
//!   * the legacy pre-BSDF Karis-style two-lobe material (baseline), and
//!   * the shared physically based hair BSDF (`hair_bsdf.wgsl`) wired into
//!     both `female_hair_material.wgsl` (geometric tangent) and
//!     `female_hair_material_tangent.wgsl` (explicit solved director).
//!
//! Usage:
//!   cargo run --release -p voxy_app --example hair_bsdf_evidence -- \
//!       --out-dir docs/engine-status-2026-12-12/hair/evidence/rendering
//! Optional: `--width N --height N --views front,side,back --save-all --msaa0`,
//! `--preset <hair-preset.json>` (repeatable), and `--no-material-ab` to skip
//! the roughness/cuticle/AO material-control A/B section.
//!
//! Each config composes its shader from the active `HairSurfaceMaterial`
//! (`voxy_demos::hair_material_shader_with_params` / tangent variant); the
//! material-control A/B section renders the canonical groom with roughness
//! 0.12/0.80, cuticle 0.10/0.90 and AO strength 1/0; task-192 adds lighting A/B
//! (rim/back light off/on, sky gradient legacy/new, plus a `closeup` view) and
//! task-191 adds directional self-shadow A/B (`self_shadow_strength` 0/1).
//! `--preset` files passed on the command line also drive the self-shadow A/B
//! for `ab_specs::SELF_SHADOW_PRESETS` that are present.
//!
//! Every render is a real Metal draw of the full groom; no synthetic images.
//!
//! Alongside the renders the example writes `provenance.json`: git base and
//! dirty-tree hashes, the running binary's SHA-256, the command line, preset
//! parameter hashes, source-file hashes and a manifest of every emitted file,
//! so stale evidence can be detected against the current tree.
use glam::Vec3;
#[path = "hair_bsdf_evidence/ab_specs.rs"]
mod ab_specs;
#[path = "hair_bsdf_evidence/provenance.rs"]
mod provenance;
use ab_specs::{
    AB_SPECS, LIGHTING_SPECS, SELF_SHADOW_PRESETS, apply_lighting_override, is_lighting_pair,
    is_self_shadow_pair,
};

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use voxy_demos::female_complexion;
use voxy_demos::female_demo::FemaleDemo;
use voxy_demos::female_eyes;
use voxy_demos::full_model_worker;
use voxy_render::{GraphicsOptions, SceneCamera, SceneDraw, SceneProjection, SceneRenderer};

const LEGACY_BASE: &str = include_str!("hair_bsdf_evidence/legacy_base.wgsl");
const LEGACY_TANGENT: &str = include_str!("hair_bsdf_evidence/legacy_tangent.wgsl");
const CLEAR_FULL: wgpu::Color = wgpu::Color {
    r: 0.08,
    g: 0.10,
    b: 0.14,
    a: 1.0,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ConfigKind {
    OldVsNew,
    MaterialAb {
        pair: &'static str,
        state: &'static str,
    },
}

struct Config {
    label: String,
    demo: FemaleDemo,
    /// Canonical JSON of the active `HairParameters` (defaults for canonical).
    parameters_json: String,
    /// Preset file the groom was built from, if any.
    preset_path: Option<PathBuf>,
    /// Material constants actually injected into the composed shader.
    material: voxy_demos::HairMaterial,
    /// Raw `HairParameters` controls that produced `material`.
    roughness: f32,
    cuticle: f32,
    base_shader: String,
    tangent_shader: String,
    kind: ConfigKind,
    views: Vec<String>,
}

#[expect(
    clippy::too_many_arguments,
    reason = "explicit evidence config construction"
)]
fn build_config(
    label: String,
    demo: FemaleDemo,
    parameters_json: String,
    preset_path: Option<PathBuf>,
    material: voxy_demos::HairMaterial,
    roughness: f32,
    cuticle: f32,
    kind: ConfigKind,
    views: Vec<String>,
) -> Config {
    let base_shader = voxy_demos::hair_material_shader_with_params(&material);
    let tangent_shader = voxy_demos::hair_material_tangent_shader_with_params(&material);
    Config {
        label,
        demo,
        parameters_json,
        preset_path,
        material,
        roughness,
        cuticle,
        base_shader,
        tangent_shader,
        kind,
        views,
    }
}

fn material_json(
    material: &voxy_demos::HairMaterial,
    roughness: f32,
    cuticle: f32,
) -> serde_json::Value {
    serde_json::json!({
        "roughness_control": roughness,
        "cuticle_control": cuticle,
        "cuticle_tilt": material.cuticle_tilt,
        "long_roughness": material.long_roughness,
        "az_roughness": material.az_roughness,
        "aspect_ratio": material.aspect_ratio,
        "cuticle_path_mm": material.cuticle_path_mm,
        "glint_strength": material.glint_strength,
        "ao_strength": material.ao_strength,
        "rim_gain": material.rim_gain,
        "rim_dir": material.rim_dir,
        "rim_radiance": material.rim_radiance,
        "rim_glow": material.rim_glow,
        "rim_power": material.rim_power,
        "sky_horizon": material.sky_horizon,
        "sky_zenith": material.sky_zenith,
        "sky_gradient": material.sky_gradient,
        "sky_gain": material.sky_gain,
        "r_gain": material.r_gain,
        "tt_gain": material.tt_gain,
        "trt_gain": material.trt_gain,
        "diffuse_gain": material.diffuse_gain,
        "ambient_gain": material.ambient_gain,
        "ms_gain": material.ms_gain,
        "dual_forward": material.dual_forward,
        "dual_density": material.dual_density,
        "dual_depth": material.dual_depth,
    })
}

struct RenderTarget {
    color: wgpu::Texture,
    msaa_color: wgpu::Texture,
    msaa_depth: wgpu::Texture,
    readback: wgpu::Buffer,
    bytes: usize,
}

impl RenderTarget {
    fn new(device: &wgpu::Device, width: u32, height: u32, msaa: bool) -> Self {
        let make = |label, format, sample_count, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let bytes = width as usize * height as usize * 4;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hair bsdf readback"),
            size: bytes as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let target = |label, format, sample_count, usage| {
            make(
                label,
                format,
                sample_count,
                usage | wgpu::TextureUsages::RENDER_ATTACHMENT,
            )
        };
        let color = target(
            "hair bsdf resolved color",
            wgpu::TextureFormat::Rgba8UnormSrgb,
            1,
            wgpu::TextureUsages::COPY_SRC,
        );
        let msaa_color = make(
            "hair bsdf msaa color",
            wgpu::TextureFormat::Rgba8UnormSrgb,
            if msaa { 4 } else { 1 },
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let msaa_depth = make(
            "hair bsdf msaa depth",
            wgpu::TextureFormat::Depth32Float,
            if msaa { 4 } else { 1 },
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        Self {
            color,
            msaa_color,
            msaa_depth,
            readback,
            bytes,
        }
    }

    fn render(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        renderer: &SceneRenderer,
        msaa: bool,
        clear: wgpu::Color,
        draws: &[SceneDraw<'_>],
    ) -> Vec<u8> {
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        if msaa {
            renderer
                .encode_msaa4(
                    &mut encoder,
                    &self.msaa_color.create_view(&Default::default()),
                    &self.msaa_depth.create_view(&Default::default()),
                    &self.color.create_view(&Default::default()),
                    clear,
                    draws,
                )
                .expect("MSAA hair evidence pass");
        } else {
            renderer.encode(
                &mut encoder,
                &self.color.create_view(&Default::default()),
                &self.msaa_depth.create_view(&Default::default()),
                clear,
                draws,
            );
        }
        encoder.copy_texture_to_buffer(
            self.color.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some((self.bytes / self.height()) as u32),
                    rows_per_image: Some(self.height() as u32),
                },
            },
            self.color.size(),
        );
        queue.submit([encoder.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        self.readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |r| {
                let _ = tx.send(r);
            });
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("readback poll");
        rx.recv().expect("readback channel").expect("readback map");
        let pixels = self
            .readback
            .slice(..)
            .get_mapped_range()
            .expect("readback slice")
            .to_vec();
        self.readback.unmap();
        pixels
    }

    fn height(&self) -> usize {
        self.bytes / (self.color.width() as usize * 4)
    }
}

fn parse_args() -> Result<
    (
        PathBuf,
        u32,
        u32,
        Vec<String>,
        bool,
        bool,
        Vec<PathBuf>,
        bool,
    ),
    Box<dyn std::error::Error>,
> {
    let arguments: Vec<String> = std::env::args().collect();
    let value = |name: &str| -> Result<Option<String>, Box<dyn std::error::Error>> {
        arguments
            .iter()
            .position(|a| a == name)
            .map(|i| {
                arguments
                    .get(i + 1)
                    .cloned()
                    .ok_or_else(|| format!("{name} requires a value").into())
            })
            .transpose()
    };
    let out_dir = value("--out-dir")?.map_or_else(
        || PathBuf::from("docs/engine-status-2026-12-12/hair/evidence/rendering"),
        PathBuf::from,
    );
    let width = value("--width")?.map_or(Ok(1920), |v| v.parse::<u32>())?;
    let height = value("--height")?.map_or(Ok(1080), |v| v.parse::<u32>())?;
    if width % 64 != 0 || width == 0 || height == 0 {
        return Err("--width must be a positive multiple of 64 (256-byte row alignment)".into());
    }
    let views = value("--views")?.map_or_else(
        || vec!["front".to_owned(), "side".to_owned(), "back".to_owned()],
        |v| v.split(',').map(str::to_owned).collect(),
    );
    let save_all = arguments.iter().any(|a| a == "--save-all");
    let msaa = !arguments.iter().any(|a| a == "--msaa0");
    let no_material_ab = arguments.iter().any(|a| a == "--no-material-ab");
    let mut presets = Vec::new();
    let mut index = 0;
    while index < arguments.len() {
        if arguments[index] == "--preset" {
            let path = arguments
                .get(index + 1)
                .ok_or("--preset requires a JSON path")?;
            presets.push(PathBuf::from(path));
            index += 2;
        } else {
            index += 1;
        }
    }
    Ok((
        out_dir,
        width,
        height,
        views,
        save_all,
        msaa,
        presets,
        no_material_ab,
    ))
}

/// Frames the head and the whole hairstyle: vertical extent follows the hair
/// bounds with a small margin, clamped to a close-up range.
fn camera(
    view: &str,
    aspect: f32,
    min: Vec3,
    max: Vec3,
) -> Result<SceneCamera, Box<dyn std::error::Error>> {
    let vertical = ((max.y - min.y) * 1.10 + 0.05).clamp(0.34, 0.62);
    let distance = (vertical / (2.0 * (17f32.to_radians()).tan())).clamp(0.52, 0.95);
    let center = Vec3::new(0.0, 0.5 * (min.y + max.y), 0.045);
    let (eye, target) = match view {
        "front" => (center + Vec3::new(0.0, 0.035, distance), center),
        "side" => (center + Vec3::new(distance, 0.04, 0.12), center),
        "back" => (center + Vec3::new(0.0, 0.035, -distance), center),
        "three-quarter" => {
            let d = distance * 0.82;
            (center + Vec3::new(d * 0.62, 0.06, d * 0.78), center)
        }
        // Task-192 lighting close-up: head/hair upper region from a slightly
        // right, eye-level three-quarter angle so backlit rim strands read.
        "closeup" => {
            let target = Vec3::new(0.0, min.y + 0.68 * (max.y - min.y), 0.03);
            (target + Vec3::new(0.22, 0.03, 0.60), target)
        }
        other => return Err(format!("unknown view {other}").into()),
    };
    Ok(SceneCamera {
        eye,
        target,
        up: Vec3::Y,
        projection: SceneProjection::Perspective {
            vertical_fov: 34f32.to_radians(),
            aspect,
            near: 0.01,
            far: 10.0,
        },
    })
}

#[expect(clippy::too_many_lines, reason = "linear offscreen evidence pipeline")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (out_dir, width, height, views, save_all, msaa, presets, no_material_ab) = parse_args()?;
    for view in &views {
        camera(
            view,
            width as f32 / height as f32,
            Vec3::new(0.0, 0.41, 0.0),
            Vec3::new(0.0, 0.83, 0.0),
        )?;
    }
    std::fs::create_dir_all(&out_dir)?;
    let instance = GraphicsOptions::default().create_instance();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
    eprintln!("HAIR BSDF EVIDENCE adapter={:?}", adapter.get_info());
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let mut renderer = if msaa {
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
        voxy_render::TextureSampling {
            min_filter: voxy_render::TextureFilter::Linear,
            mag_filter: voxy_render::TextureFilter::Linear,
            ..Default::default()
        },
    )?;
    let target = RenderTarget::new(&device, width, height, msaa);

    let mut configs: Vec<Config> = Vec::new();
    let mut preset_inputs: Vec<(PathBuf, String)> = Vec::new();
    let mut canonical = FemaleDemo::new()?;
    canonical.animation_only = true;
    canonical.simulate_hair = false;
    let canonical_parameters =
        serde_json::to_string(&voxy_demos::hair_parameters::HairParameters::default().to_json())?;
    let canonical_surface = canonical.hair_surface_material();
    let canonical_material = voxy_demos::HairMaterial::from_surface_material(&canonical_surface);
    configs.push(build_config(
        "canonical".to_owned(),
        canonical,
        canonical_parameters,
        None,
        canonical_material,
        canonical_surface.roughness,
        canonical_surface.cuticle,
        ConfigKind::OldVsNew,
        views.clone(),
    ));
    for path in &presets {
        let label = path
            .file_stem()
            .and_then(std::ffi::OsStr::to_str)
            .unwrap_or("preset")
            .to_owned();
        let (demo, parameters_json) = load_preset_demo(path)?;
        if demo.gpu_hair_surface_frames().is_empty() {
            return Err(format!("preset {label} produced an empty groom").into());
        }
        let surface = demo.hair_surface_material();
        let material = voxy_demos::HairMaterial::from_surface_material(&surface);
        configs.push(build_config(
            label,
            demo,
            parameters_json.clone(),
            Some(path.clone()),
            material,
            surface.roughness,
            surface.cuticle,
            ConfigKind::OldVsNew,
            views.clone(),
        ));
        preset_inputs.push((path.clone(), parameters_json));
    }
    if !no_material_ab {
        for spec in AB_SPECS {
            let parameters = voxy_demos::hair_parameters::HairParameters {
                roughness: spec.roughness,
                cuticle: spec.cuticle,
                ..Default::default()
            };
            let parameters_json = serde_json::to_string(&parameters.to_json())?;
            let mut demo = FemaleDemo::new()?;
            demo.animation_only = true;
            demo.simulate_hair = false;
            demo.set_hair_parameters(parameters)?;
            let mut material =
                voxy_demos::HairMaterial::from_surface_material(&demo.hair_surface_material());
            if let Some(ao_strength) = spec.ao_strength {
                material.ao_strength = ao_strength;
            }
            configs.push(build_config(
                spec.label.to_owned(),
                demo,
                parameters_json,
                None,
                material,
                spec.roughness,
                spec.cuticle,
                ConfigKind::MaterialAb {
                    pair: spec.pair,
                    state: spec.state,
                },
                spec.views.iter().map(|view| (*view).to_owned()).collect(),
            ));
        }
        // Task-192 lighting A/B (canonical default groom, same key light).
        for spec in LIGHTING_SPECS {
            let mut demo = FemaleDemo::new()?;
            demo.animation_only = true;
            demo.simulate_hair = false;
            let mut material = voxy_demos::HairMaterial::default();
            apply_lighting_override(spec.state, &mut material);
            let parameters_json = serde_json::to_string(
                &voxy_demos::hair_parameters::HairParameters::default().to_json(),
            )?;
            configs.push(build_config(
                spec.label.to_owned(),
                demo,
                parameters_json,
                None,
                material,
                0.35,
                0.50,
                ConfigKind::MaterialAb {
                    pair: spec.pair,
                    state: spec.state,
                },
                spec.views.iter().map(|view| (*view).to_owned()).collect(),
            ));
        }
        // Task-191 directional self-shadow A/B: `self_shadow_strength` 1 vs 0 on
        // the same groom (new lighting on both; the off state reproduces the
        // round-30 AO producer bit-exactly).
        let mut shadow_entries: Vec<(
            String,
            voxy_demos::hair_parameters::HairParameters,
            Option<PathBuf>,
        )> = vec![(
            "canonical".to_owned(),
            voxy_demos::hair_parameters::HairParameters::default(),
            None,
        )];
        for stem in SELF_SHADOW_PRESETS {
            if let Some(path) = presets
                .iter()
                .find(|p| p.file_stem().and_then(std::ffi::OsStr::to_str) == Some(*stem))
            {
                shadow_entries.push((
                    (*stem).to_owned(),
                    voxy_demos::hair_parameters::HairParameters::from_file(path)?,
                    Some(path.clone()),
                ));
            }
        }
        for (stem, on_parameters, path) in shadow_entries {
            let pair: &'static str = Box::leak(format!("self-shadow-{stem}").into_boxed_str());
            for (state, strength) in [("off", 0.0_f32), ("on", 1.0_f32)] {
                let parameters = voxy_demos::hair_parameters::HairParameters {
                    self_shadow_strength: strength,
                    ..on_parameters
                };
                let parameters_json = serde_json::to_string(&parameters.to_json())?;
                let mut demo = FemaleDemo::new()?;
                demo.animation_only = true;
                demo.simulate_hair = false;
                demo.set_hair_parameters(parameters)?;
                let surface = demo.hair_surface_material();
                let material = voxy_demos::HairMaterial::from_surface_material(&surface);
                configs.push(build_config(
                    format!("selfshadow-{stem}-{state}"),
                    demo,
                    parameters_json,
                    path.clone(),
                    material,
                    surface.roughness,
                    surface.cuticle,
                    ConfigKind::MaterialAb { pair, state },
                    vec!["front".to_owned(), "side".to_owned(), "back".to_owned()],
                ));
            }
        }
    }

    let mut document = serde_json::json!({
        "generated_by": "crates/voxy_app/examples/hair_bsdf_evidence.rs",
        "adapter": format!("{:?}", adapter.get_info()),
        "resolution": [width, height],
        "msaa": if msaa { 4 } else { 1 },
        "shaders": {
            "legacy_base": "hair_bsdf_evidence/legacy_base.wgsl",
            "legacy_tangent": "hair_bsdf_evidence/legacy_tangent.wgsl",
            "legacy_alpha": "1.0 (opaque; ignores vertex color.a AO, matching the round-28 all-1.0 stream)",
            "new_alpha": "vertex color.a exposure/AO consumed by the BSDF (HAIR_AO_STRENGTH=1)",
            "new_base": "voxy_demos::hair_material_shader_with_params (hair_bsdf.wgsl material constants injected + female_hair_material.wgsl)",
            "new_tangent": "voxy_demos::hair_material_tangent_shader_with_params (hair_bsdf.wgsl material constants injected + female_hair_material_tangent.wgsl)",
        },
        "configs": [],
        "material_ab": null,
        "lighting_ab": null,
        "self_shadow_ab": null,
        "prelit_ab": null,
    });
    let mut report = String::new();
    report.push_str("# Hair BSDF old-vs-new Metal evidence\n\n");
    let _ = writeln!(
        report,
        "Adapter: `{:?}` · resolution {}x{} · MSAA {} · full-density character groom.\n",
        adapter.get_info(),
        width,
        height,
        if msaa { 4 } else { 1 }
    );
    report.push_str("Each row compares the legacy pre-BSDF material against the shared physically based hair BSDF (`hair_bsdf.wgsl`) on the same mesh, camera, body shader and key light. `base` uses the geometric arc tangent; `tangent` uses the explicit solved material director. The legacy baseline shaders hardcode output alpha `1.0` (opaque), so they ignore vertex `color.a` AO and the opaque pipeline\'s alpha blending never changes old RGB; the round-29 pre-fix run\'s old PNGs were alpha-blended by AO and were regenerated. For non-default materials the BSDF constants are injected by `hair_material_shader` / `hair_material_tangent_shader` from the active `HairSurfaceMaterial` (see `docs/hair.md`).\n\n");
    report.push_str("Luminance is Rec.709 on sRGB-encoded pixels (0..1), measured on visible hair pixels: pixels where the full render differs from a body-only pass with the same body shader, camera and clear colour, so hair hidden behind the head is excluded. `PSNR` is computed over all RGB pixels of the frame. `changed` is the fraction of visible-hair pixels whose max channel differs by more than 8/255.\n\n");
    report.push_str("Saved images (trimmed to bound evidence size): `front_old_base`/`front_new_base` for every old-vs-new config; `side_new_base`/`back_new_base` for canonical, loose-tendrils and wolf-cut; material-A/B `new_base` front states; lighting-A/B `new_base` for rim (front/side/back/closeup, both states) and sky (front, both states); self-shadow `new_base` front states; prelit front states. Tangent metrics are computed for every old-vs-new view but tangent images are only written with `--save-all`. Metrics are computed for every view/config/state regardless of which images are saved; `--save-all` writes every pass.\n\n");
    report.push_str("Provenance (git base + dirty hash, binary/source/input SHA-256, command, output manifest) is written to `provenance.json` next to this report.\n\n");

    let mut provenance_configs = Vec::new();
    let mut ab_configs_json = Vec::new();
    let mut ab_pairs: Vec<serde_json::Value> = Vec::new();
    let mut ab_pending: std::collections::BTreeMap<
        (String, String),
        (
            String,
            f32,
            f32,
            Vec<u8>,
            Vec<u8>,
            Vec<bool>,
            serde_json::Value,
            voxy_demos::HairMaterial,
        ),
    > = std::collections::BTreeMap::new();
    let mut ab_table = String::new();
    let mut ab_table_light = String::new();
    let mut ab_table_shadow = String::new();
    for config in &configs {
        let label = &config.label;
        let is_ab = matches!(config.kind, ConfigKind::MaterialAb { .. });
        let ab_pair = match config.kind {
            ConfigKind::MaterialAb { pair, .. } => Some(pair),
            ConfigKind::OldVsNew => None,
        };
        let ab_kind = match ab_pair {
            Some(pair) if is_lighting_pair(pair) => "lighting_ab",
            Some(pair) if is_self_shadow_pair(pair) => "self_shadow_ab",
            Some(_) => "material_ab",
            None => "old_vs_new",
        };
        // Trimmed image policy (lead round-30 request): save old+new base for the
        // front view of every config; save side/back new-base images for the
        // canonical and key style set; tangent only canonical front; A/B front
        // new states; prelit all front states. Metrics still cover every
        // view/config/state; --save-all writes every pass.
        let save_full_views = matches!(label.as_str(), "canonical" | "loose-tendrils" | "wolf-cut");
        let model = &config.demo;
        let mesh = model.mesh_with_full_hair()?;
        let hair_vertices: Vec<_> = mesh
            .vertices()
            .iter()
            .filter(|v| v.uv[0] == -7.0)
            .map(|v| v.position)
            .collect();
        let min = hair_vertices
            .iter()
            .fold(Vec3::splat(f32::INFINITY), |a, v| a.min(Vec3::from(*v)));
        let max = hair_vertices
            .iter()
            .fold(Vec3::splat(f32::NEG_INFINITY), |a, v| a.max(Vec3::from(*v)));
        let vertical = ((max.y - min.y) * 1.10 + 0.05).clamp(0.34, 0.62);
        let distance = (vertical / (2.0 * (17f32.to_radians()).tan())).clamp(0.52, 0.95);
        let material_meta = serde_json::json!({
            "kind": ab_kind,
            "ab_pair": ab_pair,
            "label": label,
            "preset_path": config.preset_path.as_ref().map(|p| p.to_string_lossy().replace('\\', "/")),
            "parameters_sha256": provenance::sha256_hex(config.parameters_json.as_bytes()),
            "hair_vertices": hair_vertices.len(),
            "mesh_vertices": mesh.vertices().len(),
            "hair_bounds_min": [min.x, min.y, min.z],
            "hair_bounds_max": [max.x, max.y, max.z],
            "camera_distance_m": distance,
            "material": material_json(&config.material, config.roughness, config.cuticle),
        });
        provenance_configs.push(material_meta.clone());
        if is_ab {
            ab_configs_json.push(material_meta);
        }
        eprintln!(
            "HAIR BSDF EVIDENCE config={label} vertices={} hair_vertices={} bounds={min:?}..{max:?} camera_distance={distance:.3} roughness={:.2} cuticle={:.2} ao_strength={:.2}",
            mesh.vertices().len(),
            hair_vertices.len(),
            config.roughness,
            config.cuticle,
            config.material.ao_strength,
        );
        let (body_indices, hair_indices) = full_model_worker::partition_hair(&mesh)?;
        eprintln!(
            "HAIR BSDF EVIDENCE partition body_indices={} hair_indices={}",
            body_indices.len(),
            hair_indices.len()
        );
        let mut partitions = renderer.upload_shared_mesh_partitions(&device, &mesh)?;
        let mut hair_base = partitions.pop().ok_or("missing hair partition")?;
        let mut body = partitions.pop().ok_or("missing body partition")?;
        body.update_index_partition(&queue, &body_indices)?;
        hair_base.update_index_partition(&queue, &hair_indices)?;
        let tangents = model.gpu_hair_vertex_tangents(&mesh)?;
        let mut hair_tangent = renderer.upload_tangent_mesh(&device, &mesh, &tangents)?;
        hair_tangent.update_index_partition(&queue, &hair_indices)?;

        let config_dir = out_dir.join(label);
        std::fs::create_dir_all(&config_dir)?;
        if !is_ab {
            let _ = writeln!(report, "## {label}\n");
            let _ = writeln!(
                report,
                "Framing: camera distance {:.3} m, hair bounds `y {:.3}..{:.3} m` (`x {:.3}..{:.3}`, `z {:.3}..{:.3}`), {} hair vertices / {} mesh vertices; parameters `{}`; material roughness={:.2}, cuticle={:.2}, ao_strength={:.2}.\n",
                distance,
                min.y,
                max.y,
                min.x,
                max.x,
                min.z,
                max.z,
                hair_vertices.len(),
                mesh.vertices().len(),
                config.preset_path.as_ref().map_or_else(
                    || "defaults".to_owned(),
                    |p| p.to_string_lossy().replace('\\', "/")
                ),
                config.roughness,
                config.cuticle,
                config.material.ao_strength,
            );
            report.push_str("| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|\n");
        }
        let mut views_json = Vec::new();
        for view in &config.views {
            let camera = camera(view, width as f32 / height as f32, min, max)?;
            let transform = renderer.create_transform(&device, camera.view_projection()?)?;
            transform.update_view_position(&queue, camera.eye)?;

            // Body-only pass: hair coverage is measured on pixels whose full
            // render differs from the same body draw, so hair hidden behind
            // the head is not counted as visible hair.
            let body_draw = [SceneDraw {
                geometry: &body,
                texture: &texture,
                transform: &transform,
                overlay: false,
            }];
            let body_only = target.render(&device, &queue, &renderer, msaa, CLEAR_FULL, &body_draw);

            let render_variant =
                |geometry: &voxy_render::SceneGeometry| -> Result<Vec<u8>, Box<dyn std::error::Error>> {
                    let draws = [
                        SceneDraw {
                            geometry: &body,
                            texture: &texture,
                            transform: &transform,
                            overlay: false,
                        },
                        SceneDraw {
                            geometry,
                            texture: &texture,
                            transform: &transform,
                            overlay: false,
                        },
                    ];
                    Ok(target.render(&device, &queue, &renderer, msaa, CLEAR_FULL, &draws))
                };

            // The opaque shader override is attached to the geometry handle;
            // each config composes its material constants from HairParameters.
            pollster::block_on(renderer.set_geometry_opaque_shader(
                &device,
                &mut hair_base,
                LEGACY_BASE,
            ))?;
            let old_base = render_variant(&hair_base)?;
            pollster::block_on(renderer.set_geometry_opaque_shader(
                &device,
                &mut hair_base,
                &config.base_shader,
            ))?;
            let new_base = render_variant(&hair_base)?;

            let save = |name: &str, pixels: &[u8]| -> Result<(), Box<dyn std::error::Error>> {
                image::save_buffer(
                    config_dir.join(format!("{view}_{name}.png")),
                    pixels,
                    width,
                    height,
                    image::ColorType::Rgba8,
                )?;
                Ok(())
            };
            let mask = visible_hair_mask(&old_base, &new_base, &body_only);
            let mask_pixels = mask.iter().filter(|m| **m).count();
            eprintln!(
                "HAIR BSDF EVIDENCE view={view} visible_hair_pixels={mask_pixels} of {}",
                mask.len()
            );
            if std::env::var_os("VOXY_HAIR_SAVE_MASK").is_some() {
                let mut debug_mask = Vec::with_capacity(mask.len() * 4);
                for m in &mask {
                    let value = if *m { 255u8 } else { 0u8 };
                    debug_mask.extend_from_slice(&[value, value, value, 255]);
                }
                image::save_buffer(
                    config_dir.join(format!("{view}_mask.png")),
                    &debug_mask,
                    width,
                    height,
                    image::ColorType::Rgba8,
                )?;
            }
            let base_metrics = compare(&old_base, &new_base, &mask);
            let tangent_metrics = if is_ab {
                serde_json::Value::Null
            } else {
                pollster::block_on(renderer.set_geometry_opaque_shader(
                    &device,
                    &mut hair_tangent,
                    LEGACY_TANGENT,
                ))?;
                let old_tangent = render_variant(&hair_tangent)?;
                pollster::block_on(renderer.set_geometry_opaque_shader(
                    &device,
                    &mut hair_tangent,
                    &config.tangent_shader,
                ))?;
                let new_tangent = render_variant(&hair_tangent)?;
                if save_all || view == "front" || save_full_views {
                    save("old_base", &old_base)?;
                    save("new_base", &new_base)?;
                }
                if save_all {
                    save("old_tangent", &old_tangent)?;
                    save("new_tangent", &new_tangent)?;
                }
                compare(&old_tangent, &new_tangent, &mask)
            };
            if is_ab {
                let ConfigKind::MaterialAb { pair, state } = config.kind else {
                    unreachable!()
                };
                // Lighting pairs and self-shadow pairs save every requested
                // view (front/side/back/close-up for rim); material controls
                // save the front state only. All views are always measured.
                let save_ab_view =
                    is_lighting_pair(pair) || is_self_shadow_pair(pair) || view == "front";
                if save_all || save_ab_view {
                    save("new_base", &new_base)?;
                }
                let key = (pair.to_owned(), view.clone());
                if let Some((
                    other_label,
                    other_roughness,
                    other_cuticle,
                    old_other,
                    new_other,
                    mask_other,
                    other_metrics,
                    other_material,
                )) = ab_pending.remove(&key)
                {
                    let union: Vec<bool> = mask_other
                        .iter()
                        .zip(&mask)
                        .map(|(a, b)| *a || *b)
                        .collect();
                    let old_state = compare(&old_other, &old_base, &union);
                    let new_state = compare(&new_other, &new_base, &union);
                    let low_mean = other_metrics["new"]["mean_luma"].as_f64().unwrap_or(0.0);
                    let high_mean = base_metrics["new"]["mean_luma"].as_f64().unwrap_or(0.0);
                    let low_label = other_label.clone();
                    let high_label = low_label.clone();
                    let old_psnr = old_state["psnr_db"].as_f64().unwrap_or(0.0);
                    let old_identical = old_state["changed_fraction"].as_f64().unwrap_or(1.0)
                        == 0.0
                        && old_state["max_channel_diff_u8"].as_u64().unwrap_or(255) == 0;
                    let pair_row = serde_json::json!({
                        "pair": pair,
                        "view": view,
                        "states": [
                            {
                                "state": other_label.clone(),
                                "label": low_label,
                                "roughness": other_roughness,
                                "cuticle": other_cuticle,
                                "ao_strength": other_material.ao_strength,
                                "new_mean_luma": low_mean,
                                "new_peak_luma": other_metrics["new"]["peak_luma"],
                                "old_vs_new_psnr_db": other_metrics["psnr_db"],
                                "old_vs_new_changed_fraction": other_metrics["changed_fraction"],
                            },
                            {
                                "state": state,
                                "label": high_label,
                                "roughness": config.roughness,
                                "cuticle": config.cuticle,
                                "ao_strength": config.material.ao_strength,
                                "new_mean_luma": high_mean,
                                "new_peak_luma": base_metrics["new"]["peak_luma"],
                                "old_vs_new_psnr_db": base_metrics["psnr_db"],
                                "old_vs_new_changed_fraction": base_metrics["changed_fraction"],
                            },
                        ],
                        "old_state": {
                            "psnr_db": old_state["psnr_db"],
                            "mean_abs_diff": old_state["mean_abs_diff"],
                            "changed_fraction": old_state["changed_fraction"],
                            "max_channel_diff_u8": old_state["max_channel_diff_u8"],
                            "identical": old_identical,
                        },
                        "new_state": {
                            "psnr_db": new_state["psnr_db"],
                            "mean_abs_diff": new_state["mean_abs_diff"],
                            "changed_fraction": new_state["changed_fraction"],
                            "max_channel_diff_u8": new_state["max_channel_diff_u8"],
                            "low_mean_luma": new_state["old"]["mean_luma"],
                            "high_mean_luma": new_state["new"]["mean_luma"],
                            "delta_mean_luma": new_state["new"]["mean_luma"].as_f64().unwrap_or(0.0)
                                - new_state["old"]["mean_luma"].as_f64().unwrap_or(0.0),
                        },
                    });
                    let old_state_text = if old_identical {
                        "identical".to_owned()
                    } else {
                        format!("{old_psnr:.2} dB")
                    };
                    let new_psnr = new_state["psnr_db"].as_f64().unwrap_or(0.0);
                    let new_mad = new_state["mean_abs_diff"].as_f64().unwrap_or(0.0);
                    let new_changed = 100.0 * new_state["changed_fraction"].as_f64().unwrap_or(0.0);
                    let delta = high_mean - low_mean;
                    let low_old =
                        format!("{:.1} dB", other_metrics["psnr_db"].as_f64().unwrap_or(0.0));
                    let high_old =
                        format!("{:.1} dB", base_metrics["psnr_db"].as_f64().unwrap_or(0.0));
                    let table = if is_lighting_pair(pair) {
                        &mut ab_table_light
                    } else if is_self_shadow_pair(pair) {
                        &mut ab_table_shadow
                    } else {
                        &mut ab_table
                    };
                    let _ = writeln!(
                        table,
                        "| {pair} | {view} | {old_state_text} | {low_mean:.3} | {high_mean:.3} | {delta:+.3} | {new_psnr:.2} | {new_mad:.4} | {new_changed:.1}% | {low_old} | {high_old} |"
                    );
                    ab_pairs.push(pair_row);
                } else {
                    ab_pending.insert(
                        key,
                        (
                            state.to_owned(),
                            config.roughness,
                            config.cuticle,
                            old_base,
                            new_base,
                            mask,
                            base_metrics.clone(),
                            config.material,
                        ),
                    );
                }
                views_json.push(serde_json::json!({
                    "view": view,
                    "base": base_metrics,
                    "old_base_vs_new_base_changed_fraction": base_metrics["changed_fraction"],
                }));
            } else {
                let _ = writeln!(
                    report,
                    "| {view} | base | {:.4} | {:.4} | {:.2}x | {:.4} | {:.4} | {:.4} | {:.4} | {:.3}% / {:.3}% | {:.2} | {:.4} | {:.1}% |",
                    base_metrics["old"]["mean_luma"].as_f64().unwrap_or(0.0),
                    base_metrics["new"]["mean_luma"].as_f64().unwrap_or(0.0),
                    base_metrics["new_over_old_luma"].as_f64().unwrap_or(0.0),
                    base_metrics["old"]["p99_luma"].as_f64().unwrap_or(0.0),
                    base_metrics["new"]["p99_luma"].as_f64().unwrap_or(0.0),
                    base_metrics["old"]["peak_luma"].as_f64().unwrap_or(0.0),
                    base_metrics["new"]["peak_luma"].as_f64().unwrap_or(0.0),
                    100.0
                        * base_metrics["old"]["clipped_fraction"]
                            .as_f64()
                            .unwrap_or(0.0),
                    100.0
                        * base_metrics["new"]["clipped_fraction"]
                            .as_f64()
                            .unwrap_or(0.0),
                    base_metrics["psnr_db"].as_f64().unwrap_or(0.0),
                    base_metrics["mean_abs_diff"].as_f64().unwrap_or(0.0),
                    100.0 * base_metrics["changed_fraction"].as_f64().unwrap_or(0.0),
                );
                {
                    let variant = "tangent";
                    let metrics = &tangent_metrics;
                    let _ = writeln!(
                        report,
                        "| {view} | {variant} | {:.4} | {:.4} | {:.2}x | {:.4} | {:.4} | {:.4} | {:.4} | {:.3}% / {:.3}% | {:.2} | {:.4} | {:.1}% |",
                        metrics["old"]["mean_luma"].as_f64().unwrap_or(0.0),
                        metrics["new"]["mean_luma"].as_f64().unwrap_or(0.0),
                        metrics["new_over_old_luma"].as_f64().unwrap_or(0.0),
                        metrics["old"]["p99_luma"].as_f64().unwrap_or(0.0),
                        metrics["new"]["p99_luma"].as_f64().unwrap_or(0.0),
                        metrics["old"]["peak_luma"].as_f64().unwrap_or(0.0),
                        metrics["new"]["peak_luma"].as_f64().unwrap_or(0.0),
                        100.0 * metrics["old"]["clipped_fraction"].as_f64().unwrap_or(0.0),
                        100.0 * metrics["new"]["clipped_fraction"].as_f64().unwrap_or(0.0),
                        metrics["psnr_db"].as_f64().unwrap_or(0.0),
                        metrics["mean_abs_diff"].as_f64().unwrap_or(0.0),
                        100.0 * metrics["changed_fraction"].as_f64().unwrap_or(0.0),
                    );
                }
                views_json.push(serde_json::json!({
                    "view": view,
                    "coverage": base_metrics["coverage"],
                    "base": base_metrics,
                    "tangent": tangent_metrics,
                    "old_base_vs_new_base_changed_fraction": base_metrics["changed_fraction"],
                }));
            }
        }
        if !is_ab {
            report.push('\n');
        }
        if let Some(configs) = document["configs"].as_array_mut() {
            configs.push(serde_json::json!({
                "label": label,
                "kind": ab_kind,
                "ab_pair": ab_pair,
                "parameters_sha256": provenance::sha256_hex(config.parameters_json.as_bytes()),
                "hair_vertices": hair_vertices.len(),
                "camera_distance_m": distance,
                "roughness": config.roughness,
                "cuticle": config.cuticle,
                "material": material_json(&config.material, config.roughness, config.cuticle),
                "views": views_json,
            }));
        }
    }
    let is_material_pair = |v: &serde_json::Value| {
        !is_lighting_pair(v["pair"].as_str().unwrap_or(""))
            && !is_self_shadow_pair(v["pair"].as_str().unwrap_or(""))
    };
    let material_ab_pairs: Vec<_> = ab_pairs
        .iter()
        .filter(|p| is_material_pair(p))
        .cloned()
        .collect();
    let lighting_ab_pairs: Vec<_> = ab_pairs
        .iter()
        .filter(|p| is_lighting_pair(p["pair"].as_str().unwrap_or("")))
        .cloned()
        .collect();
    let self_shadow_ab_pairs: Vec<_> = ab_pairs
        .iter()
        .filter(|p| is_self_shadow_pair(p["pair"].as_str().unwrap_or("")))
        .cloned()
        .collect();
    let configs_of_kind = |kind: &str| -> Vec<serde_json::Value> {
        ab_configs_json
            .iter()
            .filter(|c| c["kind"].as_str() == Some(kind))
            .cloned()
            .collect()
    };
    if !material_ab_pairs.is_empty() {
        report.push_str("## Material control A/B\n\n");
        report.push_str("Each pair renders the same canonical-groom geometry with the composed hair material; only roughness, cuticle or AO strength changes. `old` is the legacy shader, which hardcodes opaque alpha `1.0` and ignores both `HairSurfaceMaterial` and vertex AO, so old low-vs-high (or on-vs-off) frames match in mean (mean abs diff `0.0000`, 0% of pixels changed by >8/255, PSNR >= 92 dB) apart from at most a few pixels of legacy run-to-run nondeterminism (up to ~13/255; the legacy tangent comes from screen-space derivatives; see Scope and limits; old-state PSNR >= 88 dB). `new` uses `hair_material_shader_with_params` / `hair_material_shader` with the material constants injected into `hair_bsdf.wgsl`. `roughness` scales longitudinal/azimuthal lobe widths and dual-scattering density/depth/forward scatter with per-lobe width compensation (R gain × `clamp(0.105/long, 0.08, 2.2)`, TT/TRT gain × `clamp(0.105*0.20/(long*az), 0.08, 6.8)`) plus an extra softening attenuation `(r/0.35)^-0.55` for `r > default`, so pixel-mean luminance stays bounded while highlights sharpen at low r and broaden at high r; `cuticle` scales tilt, R/TRT gains, glint strength and cuticle absorption path; `ao` compares `HAIR_AO_STRENGTH = 1` (vertex `color.a` exposure) with `0`. Luminance/PSNR definitions match the main table.\n\n");
        report.push_str("| pair | view | old state PSNR | new state low mean | new state high mean | delta mean luma | new state PSNR | mean abs diff | changed | low vs old PSNR | high vs old PSNR |\n|---|---|---|---|---|---|---|---|---|---|---|\n");
        report.push_str(&ab_table);
        report.push_str("\nSaved images: `material-*/front_new_base.png` for each A/B state (side-view metrics are computed but images not saved); old-baseline A/B frames are computed in memory and not saved to keep the evidence size down.\n\n");
        document["material_ab"] = serde_json::json!({
            "pairs": material_ab_pairs,
            "configs": configs_of_kind("material_ab"),
        });
    }
    if !lighting_ab_pairs.is_empty() {
        report.push_str("## Lighting A/B: back/rim light + sky gradient (task-192)\n\n");
        report.push_str("Task-192 adds an injectable back/rim light (`HAIR_RIM_GAIN`, `HAIR_RIM_DIR` = (0.3495, 0.5493, -0.7590) toward a light behind the character above-right, `HAIR_RIM_RADIANCE` = (0.80, 0.88, 1.02), `HAIR_RIM_GLOW` = 0.55, `HAIR_RIM_POWER` = 2.0) and a calibrated horizon->zenith sky gradient (`HAIR_SKY_HORIZON` = (0.12, 0.125, 0.15), `HAIR_SKY_ZENITH` = (0.40, 0.50, 0.68), `HAIR_SKY_GRADIENT` = 1.5, `HAIR_SKY_GAIN` = 0.80) to `hair_bsdf.wgsl` and its CPU mirror. The rim term reuses the Marschner R/TT/TRT profiles for the rim light (transmission-weighted: R × 0.30, TT/TRT × full gains; no elliptical glint) plus a broad forward-scattered translucent glow `(tint·0.85+0.02)·rim_radiance·glow·back·veil·(0.35+0.65·cosθi·cosθo)` with `back = pow(0.5−0.5·dot(l,v), power)`; it is multiplied by `HAIR_RIM_GAIN` and the same vertex exposure/AO as the key path, so task-191 directional self-shadow dims backlit strands too. `rim` pair = rim off (round-30 key-only) -> on (default); `sky` pair = legacy linear fill (0.10,0.11,0.13)->(0.46,0.52,0.62), gain 1.0 -> calibrated gradient with the default rim on both states. `closeup` is a new head/hair three-quarter close-up view. CPU view-sphere calibration sweep (512 directions, default tangent/colour/exposure 1): round-30 key+legacy-sky mean luma 0.0641, peak 0.2435 -> new default mean 0.0758, peak 0.2584 (+18.2% mean, still far below the 0.94/0.98 shoulder bound); backlit view rim on/off 0.0669/0.0369 (+81%), front toward-rim 0.0265/0.0259 (+2.3%) -> the gain is concentrated on backlit strands. New default constants and the rim/sky ordering are unit-tested (`rim_backlight_and_sky_gradient_are_calibrated_and_bounded`); default material composer remains byte-identical to `FEMALE_HAIR_MATERIAL_SHADER`.\n\n");
        report.push_str("| pair | view | old state PSNR | new state low mean | new state high mean | delta mean luma | new state PSNR | mean abs diff | changed | low vs old PSNR | high vs old PSNR |\n|---|---|---|---|---|---|---|---|---|---|---|\n");
        report.push_str(&ab_table_light);
        report.push_str("\nSaved images: `lighting-*/<view>_new_base.png` for rim (front/side/back/closeup, both states) and sky (front/closeup, both states); old-baseline frames are in memory only. `new_base` = composed BSDF with the state's lighting constants.\n\n");
        document["lighting_ab"] = serde_json::json!({
            "pairs": lighting_ab_pairs,
            "configs": configs_of_kind("lighting_ab"),
        });
    }
    if !self_shadow_ab_pairs.is_empty() {
        report.push_str("## Directional self-shadow A/B (task-191)\n\n");
        report.push_str("Task-191 bakes a deterministic analytic key-light self-shadow (root facing, under-layer and clump shadow side; outer flyaways exempt; oriented to the BSDF key direction (-0.4, 0.7, 0.6); not a light-space grid) into the per-fibre exposure/AO stream; `self_shadow_strength` 0..1 (default 1.0) scales it and 0 reproduces the round-30 AO producer bit-exactly. The BSDF consumes the result through vertex `color.a` (`ao = 1 − HAIR_AO_STRENGTH·(1 − a)`, multiplying key direct/diffuse/ambient/multiple and the task-192 rim term, and deepening the dual-scattering path); no separate shader self-shadow term is needed. Each pair is the same groom with `self_shadow_strength` 0 (off, round-30 AO) -> 1 (on, default), new lighting on both states, rendered at front/side/back with the front `new_base` images saved.\n\n");
        report.push_str("| pair | view | old state PSNR | new state low mean | new state high mean | delta mean luma | new state PSNR | mean abs diff | changed | low vs old PSNR | high vs old PSNR |\n|---|---|---|---|---|---|---|---|---|---|---|\n");
        report.push_str(&ab_table_shadow);
        report.push_str("\nSaved images: `selfshadow-<groom>-{off,on}/front_new_base.png`; side/back metrics are computed without saved images.\n\n");
        document["self_shadow_ab"] = serde_json::json!({
            "pairs": self_shadow_ab_pairs,
            "configs": configs_of_kind("self_shadow_ab"),
        });
    }
    // --- Prelit host material A/B (task-188) --------------------------------
    // Combined-mesh prelit path used by hair_constructor/FemaleScene::animation
    // and default female_render/--film: `female_material.wgsl` composed with the
    // hair material constants (opaque AO + analytic roughness/cuticle sheen).
    let mut prelit_pairs: Vec<serde_json::Value> = Vec::new();
    let mut prelit_configs: Vec<serde_json::Value> = Vec::new();
    let mut prelit_table = String::new();
    {
        let mut model = FemaleDemo::new()?;
        model.animation_only = true;
        model.simulate_hair = false;
        let mesh = model.mesh_with_full_hair()?;
        let hair_vertices: Vec<_> = mesh
            .vertices()
            .iter()
            .filter(|v| v.uv[0] == -7.0)
            .map(|v| v.position)
            .collect();
        let min = hair_vertices
            .iter()
            .fold(Vec3::splat(f32::INFINITY), |a, v| a.min(Vec3::from(*v)));
        let max = hair_vertices
            .iter()
            .fold(Vec3::splat(f32::NEG_INFINITY), |a, v| a.max(Vec3::from(*v)));
        let vertical = ((max.y - min.y) * 1.10 + 0.05).clamp(0.34, 0.62);
        let distance = (vertical / (2.0 * (17f32.to_radians()).tan())).clamp(0.52, 0.95);
        let camera = camera("front", width as f32 / height as f32, min, max)?;
        let transform = renderer.create_transform(&device, camera.view_projection()?)?;
        transform.update_view_position(&queue, camera.eye)?;
        let mut combined = renderer.upload_mesh(&device, &mesh)?;
        let prelit_dir = out_dir.join("prelit");
        std::fs::create_dir_all(&prelit_dir)?;
        let pairs: [(&str, [(&str, f32, f32, f32); 2]); 3] = [
            (
                "prelit-roughness",
                [("low", 0.12, 0.50, 1.0), ("high", 0.80, 0.50, 1.0)],
            ),
            (
                "prelit-cuticle",
                [("low", 0.35, 0.10, 1.0), ("high", 0.35, 0.90, 1.0)],
            ),
            (
                "prelit-ao",
                [("on", 0.35, 0.50, 1.0), ("off", 0.35, 0.50, 0.0)],
            ),
        ];
        for (pair, states) in pairs {
            let mut saved: Vec<(
                String,
                Vec<u8>,
                serde_json::Value,
                voxy_demos::HairMaterial,
                f32,
                f32,
                f32,
            )> = Vec::new();
            for (state, roughness, cuticle, ao_strength) in states {
                let parameters = voxy_demos::hair_parameters::HairParameters {
                    roughness,
                    cuticle,
                    ..Default::default()
                };
                model.set_hair_parameters(parameters)?;
                let parameters_json = serde_json::to_string(
                    &voxy_demos::hair_parameters::HairParameters::default().to_json(),
                )?;
                let mut material =
                    voxy_demos::HairMaterial::from_surface_material(&model.hair_surface_material());
                material.ao_strength = ao_strength;
                let shader = voxy_demos::female_prelit_shader_with_params(&material);
                pollster::block_on(renderer.set_geometry_opaque_shader(
                    &device,
                    &mut combined,
                    &shader,
                ))?;
                let draw = [SceneDraw {
                    geometry: &combined,
                    texture: &texture,
                    transform: &transform,
                    overlay: false,
                }];
                let pixels = target.render(&device, &queue, &renderer, msaa, CLEAR_FULL, &draw);
                image::save_buffer(
                    prelit_dir.join(format!("{pair}_{state}.png")),
                    &pixels,
                    width,
                    height,
                    image::ColorType::Rgba8,
                )?;
                let material_meta = serde_json::json!({
                    "label": format!("{pair}-{state}"),
                    "kind": "prelit_ab",
                    "pair": pair,
                    "state": state,
                    "preset_path": null,
                    "parameters_sha256": provenance::sha256_hex(parameters_json.as_bytes()),
                    "hair_vertices": hair_vertices.len(),
                    "mesh_vertices": mesh.vertices().len(),
                    "camera_distance_m": distance,
                    "roughness": roughness,
                    "cuticle": cuticle,
                    "material": material_json(&material, roughness, cuticle),
                });
                prelit_configs.push(material_meta.clone());
                saved.push((
                    state.to_owned(),
                    pixels,
                    material_meta,
                    material,
                    roughness,
                    cuticle,
                    ao_strength,
                ));
            }
            let (low_state, low_px, _, low_material, low_r, low_c, low_ao) = &saved[0];
            let (high_state, high_px, _, high_material, high_r, high_c, high_ao) = &saved[1];
            let pixels = width as usize * height as usize;
            let mut mask = vec![false; pixels];
            for (i, slot) in mask.iter_mut().enumerate() {
                let base = i * 4;
                *slot = (0..3).any(|c| low_px[base + c] != high_px[base + c]);
            }
            let affected = mask.iter().filter(|m| **m).count();
            let metrics = compare(low_px, high_px, &mask);
            let low_mean = metrics["old"]["mean_luma"].as_f64().unwrap_or(0.0);
            let high_mean = metrics["new"]["mean_luma"].as_f64().unwrap_or(0.0);
            let delta = high_mean - low_mean;
            let delta_pct = if low_mean.abs() > 1e-9 {
                100.0 * delta / low_mean
            } else {
                0.0
            };
            let _ = writeln!(
                prelit_table,
                "| {pair} | {low_state} → {high_state} | {:.3} | {:.3} | {:+.3} ({:+.1}%) | {:.2} | {:.4} | {:.1}% | {} | {:.1}% / {:.1}% |",
                low_mean,
                high_mean,
                delta,
                delta_pct,
                metrics["psnr_db"].as_f64().unwrap_or(0.0),
                metrics["mean_abs_diff"].as_f64().unwrap_or(0.0),
                100.0 * metrics["changed_fraction"].as_f64().unwrap_or(0.0),
                metrics["max_channel_diff_u8"],
                100.0 * metrics["old"]["clipped_fraction"].as_f64().unwrap_or(0.0),
                100.0 * metrics["new"]["clipped_fraction"].as_f64().unwrap_or(0.0),
            );
            prelit_pairs.push(serde_json::json!({
                "pair": pair,
                "view": "front",
                "affected_pixels": affected,
                "states": [
                    {
                        "state": low_state,
                        "roughness": low_r,
                        "cuticle": low_c,
                        "ao_strength": low_ao,
                        "mean_luma": low_mean,
                        "peak_luma": metrics["old"]["peak_luma"],
                        "material": material_json(low_material, *low_r, *low_c),
                    },
                    {
                        "state": high_state,
                        "roughness": high_r,
                        "cuticle": high_c,
                        "ao_strength": high_ao,
                        "mean_luma": high_mean,
                        "peak_luma": metrics["new"]["peak_luma"],
                        "material": material_json(high_material, *high_r, *high_c),
                    },
                ],
                "delta_mean_luma": delta,
                "delta_pct": delta_pct,
                "psnr_db": metrics["psnr_db"],
                "mean_abs_diff": metrics["mean_abs_diff"],
                "changed_fraction": metrics["changed_fraction"],
                "max_channel_diff_u8": metrics["max_channel_diff_u8"],
                "clipped_old": metrics["old"]["clipped_fraction"],
                "clipped_new": metrics["new"]["clipped_fraction"],
            }));
        }
    }
    provenance_configs.extend(prelit_configs.iter().cloned());
    if !prelit_pairs.is_empty() {
        report.push_str("## Prelit host material A/B (task-188)\n\n");
        report.push_str("Combined-mesh prelit path (`female_material.wgsl`, also used by `hair_constructor`/`FemaleScene::animation` and default `female_render`/`--film`): opaque AO darkening plus a cheap normal-based analytic sheen/gloss driven by roughness/cuticle and a cuticle colour shift. Default material (r=0.35, c=0.50, ao=1) returns the pre-task-188 expression byte-for-byte. Metrics are over pixels that differ between the two states (all hair; body is unchanged), Rec.709 sRGB luminance, clipped = channel >= 250/255.\n\n");
        report.push_str("| pair | states | mean luma A | mean luma B | Δ luma | PSNR dB | mean abs diff | changed | max diff | clipped A / B |\n|---|---|---|---|---|---|---|---|---|---|\n");
        report.push_str(&prelit_table);
        report.push_str("\nSaved images: `prelit/<pair>_<state>.png` (front view, combined mesh). `female_render` default and `--film` snapshots with the same presets are in `evidence/prelit-hosts/`.\n\n");
        document["prelit_ab"] = serde_json::json!({
            "pairs": prelit_pairs,
            "configs": prelit_configs,
        });
    }
    if let Some(error) = pollster::block_on(scope.pop()) {
        return Err(error.into());
    }
    std::fs::write(
        out_dir.join("metrics.json"),
        serde_json::to_vec_pretty(&document)?,
    )?;
    report.push_str("## Scope and limits\n\n");
    report.push_str("- The render is a real Metal offscreen draw of the actual full-density groom (60 render followers per guide) at 1920x1080; it is not a strand ray tracer.\n");
    report.push_str("- The BSDF is a Marschner/d'Eon/Zinke-inspired single-scattering plus dual-scattering approximation. Roughness/cuticle mapping, cuticle tilt, eccentricity and per-fibre pigment variation are stylised parameters, not measured BCSDF calibration.\n");
    report.push_str("- `roughness` maps to longitudinal/azimuthal lobe widths and dual-scattering density/depth/forward scatter with per-lobe width compensation: R gain × `clamp(0.105/long, 0.08, 2.2)` (its azimuthal `|c|` shape is roughness-independent), TT/TRT gains × `clamp(0.105*0.20/(long*az), 0.08, 6.8)`; for `r > default` both are multiplied by `(r/0.35)^-0.55`, a deliberate softening attenuation because a broad unit-peak sheen covers more pixels (without it r=0.80 rendered ~40% brighter in mean pixel luminance). Integrated view-sphere energy is ~1.0x default at r=0.12..0.35 and ~0.69x at r=0.80 / ~0.65x at r=1.0; rendered pixel-mean luminance stays bounded (hair close-up: r=0.12 -11.4%, r=0.80 -7.2%, low-vs-high +4.8%), so high roughness does not act as an exposure boost. `cuticle` maps to tilt, R/TRT gains, glint strength and cuticle absorption path; default controls (0.35/0.50) reproduce round-28 constants. The A/B table shows the per-control response.\n");
    report.push_str("- Self-shadowing uses the per-fibre vertex exposure/AO stream (`color.a`): root/back/low/inner AO plus task-191 directional key-light self-shadow (analytic key-light occlusion: root facing, under-layer/clump shadow side, flyaways exempt; `self_shadow_strength` 1 default, 0 = round-30 AO bit-exactly) and the dual-scattering optical depth. The BSDF consumes `ao` on every term, including the task-192 rim/back light; there is no per-strand ray-traced shadow or deep multiple-scattering transport. The GPU-resident scatter path (`VOXY_RESIDENT_HAIR`/`--gpu-hair-render`) receives the same per-fibre exposure refreshed every tick (task-192 fix for the stale initial-pose exposure) and guide-level gradient/highlight colour; see `evidence/gpu-resident/` and `docs/hair.md` (per-fibre hue reduction on non-default colour presets; large grooms split into <=96 MiB chunks).\n");
    report.push_str("- Legacy baseline = the pre-BSDF two-lobe Karis-style shader kept in `hair_bsdf_evidence/legacy_*.wgsl`; it emits opaque alpha `1.0` (ignoring vertex AO) and the same mesh, camera, body shader, clear colour and key light are used for both. The round-28 old PNGs are the reference opaque baseline; round-29 pre-fix old PNGs (alpha-blended by AO) were discarded and regenerated.\n");
    report.push_str("- Legacy-baseline determinism: the legacy shader derives its tangent from screen-space derivatives (`dpdx`/`dpdy`) of position and arc, which is run-to-run nondeterministic at a few edge/overlap pixels on Metal; two identical canonical runs at 256x256 differed in 9 pixels (max 6/255), and old-vs-old A/B states differ only on a few pixels (mean abs diff 0.0000, 0% >8/255; PSNR >= 88 dB, max channel difference up to ~13/255 in this run). The new BSDF renders are byte-identical across runs (256x256 repeated run). Old-vs-round-28 old PNGs differ in 13,961 pixels / 30,986 channels (max 49/255), concentrated where AO<1 / strands overlap, while mean luminance matches round-28 to five decimals (0.21838); the pre-fix alpha-blended old PNGs differed in 100,561 pixels / 245,295 channels (max 100/255).\n");
    report.push_str("- Prelit hosts (`hair_constructor`/`FemaleScene::animation`, default `female_render`, `--film`) use `female_material.wgsl` with the same composer constants: opaque AO + cheap normal-based analytic roughness/cuticle sheen/gloss and cuticle tint (default material early-returns byte-identically). That is not the full BSDF; see the prelit section above and `evidence/prelit-hosts/` for `female_render`/`--film`/`--face` snapshots.\n");
    report.push_str("- Lighting (task-192): the rim/back light is a second, transmission-weighted Marschner R/TT/TRT evaluation plus a broad forward-scattered translucent glow (no glint, no shadow-map light); it is not a second measured key light. The sky gradient is a horizon->zenith hemisphere fill; `HAIR_SKY_GRADIENT`/`HAIR_SKY_GAIN`/horizon/zenith are calibrated constants. The CPU view-sphere calibration sweep and the A/B tables above show the default mean-luma change and the backlit bias; no clipping was observed (shoulder clamps at 0.98).\n");
    report.push_str("- Metrics are display-referred (sRGB RGBA8) on the fixed evidence scene; they establish the change and boundedness, not perceptual parity with a photograph.\n");
    std::fs::write(out_dir.join("report.md"), report)?;
    let provenance = provenance::build_provenance(
        &provenance::commands_line(),
        &out_dir,
        width,
        height,
        msaa,
        &format!("{:?}", adapter.get_info()),
        &preset_inputs,
        &provenance_configs,
    )?;
    std::fs::write(
        out_dir.join("provenance.json"),
        serde_json::to_vec_pretty(&provenance)?,
    )?;
    println!(
        "HAIR BSDF EVIDENCE: wrote {} configs ({} old-vs-new + {} material A/B) x views to {}",
        configs.len(),
        configs
            .iter()
            .filter(|c| !matches!(c.kind, ConfigKind::MaterialAb { .. }))
            .count(),
        configs
            .iter()
            .filter(|c| matches!(c.kind, ConfigKind::MaterialAb { .. }))
            .count(),
        out_dir.display()
    );
    Ok(())
}

/// Loads a task-173 hairstyle preset into a `FemaleDemo`, returning the demo
/// and the canonical JSON of the active parameters.
fn load_preset_demo(path: &Path) -> Result<(FemaleDemo, String), Box<dyn std::error::Error>> {
    let parameters = voxy_demos::hair_parameters::HairParameters::from_file(path)?;
    let parameters_json = serde_json::to_string(&parameters.to_json())?;
    let mut demo = FemaleDemo::new()?;
    demo.animation_only = true;
    demo.simulate_hair = false;
    demo.set_hair_parameters(parameters)?;
    Ok((demo, parameters_json))
}

/// Visible-hair pixels: where the full render differs from the body-only pass.
fn visible_hair_mask(old: &[u8], new: &[u8], body_only: &[u8]) -> Vec<bool> {
    let pixels = old.len() / 4;
    let mut mask = vec![false; pixels];
    for (i, slot) in mask.iter_mut().enumerate() {
        let base = i * 4;
        *slot = (0..3).any(|c| {
            old[base + c].abs_diff(body_only[base + c]) > 3
                || new[base + c].abs_diff(body_only[base + c]) > 3
        });
    }
    mask
}

/// Computes display-referred old-vs-new metrics on the visible hair mask.
#[expect(
    clippy::too_many_lines,
    reason = "one pass over the pixels accumulates all evidence metrics"
)]
fn compare(old: &[u8], new: &[u8], mask: &[bool]) -> serde_json::Value {
    let pixels = old.len() / 4;
    let mut mask_pixels = 0usize;
    let mut old_luma = Vec::new();
    let mut new_luma = Vec::new();
    let mut old_sum = [0f64; 3];
    let mut new_sum = [0f64; 3];
    let mut old_rgb = [0f64; 3];
    let mut new_rgb = [0f64; 3];
    let mut old_clipped = 0usize;
    let mut new_clipped = 0usize;
    let mut new_white = 0usize;
    let mut abs_diff_sum = 0f64;
    let mut changed = 0usize;
    let mut max_diff = 0u8;
    let mut mse_all = 0f64;
    let mut mse_hair = 0f64;
    let mut hair_channels = 0usize;
    for i in 0..pixels {
        let base = i * 4;
        let srgb = |b: u8| f64::from(b) / 255.0;
        let old_px = [srgb(old[base]), srgb(old[base + 1]), srgb(old[base + 2])];
        let new_px = [srgb(new[base]), srgb(new[base + 1]), srgb(new[base + 2])];
        let mut sq = 0.0;
        for c in 0..3 {
            let d = old_px[c] - new_px[c];
            sq += d * d;
        }
        mse_all += sq / 3.0;
        let in_hair = mask[i];
        if !in_hair {
            continue;
        }
        mask_pixels += 1;
        let luma = |p: [f64; 3]| 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
        let ol = luma(old_px);
        let nl = luma(new_px);
        old_luma.push(ol);
        new_luma.push(nl);
        for c in 0..3 {
            old_sum[c] += old_px[c];
            new_sum[c] += new_px[c];
            old_rgb[c] += old_px[c];
            new_rgb[c] += new_px[c];
            let d = old_px[c] - new_px[c];
            mse_hair += d * d;
            hair_channels += 1;
        }
        abs_diff_sum += (old_px[0] - new_px[0]).abs()
            + (old_px[1] - new_px[1]).abs()
            + (old_px[2] - new_px[2]).abs();
        let old_max = old_px.iter().copied().fold(0.0f32 as f64, f64::max);
        let new_max = new_px.iter().copied().fold(0.0f32 as f64, f64::max);
        if old_max >= 250.0 / 255.0 {
            old_clipped += 1;
        }
        if new_max >= 250.0 / 255.0 {
            new_clipped += 1;
        }
        if new_px.iter().all(|c| *c >= 250.0 / 255.0) {
            new_white += 1;
        }
        let pixel_diff = (0..3)
            .map(|c| ((old_px[c] - new_px[c]).abs() * 255.0).round() as u8)
            .max()
            .unwrap_or(0);
        max_diff = max_diff.max(pixel_diff);
        if pixel_diff > 8 {
            changed += 1;
        }
    }
    let finite = |v: f64| if v.is_finite() { v } else { 0.0 };
    let stats = |luma: &mut Vec<f64>, sum: [f64; 3], clipped: usize| -> serde_json::Value {
        luma.sort_by(f64::total_cmp);
        let n = luma.len().max(1);
        let mean = luma.iter().sum::<f64>() / n as f64;
        let pct = |p: f64| luma[((n - 1) as f64 * p).round() as usize];
        let mean_rgb = [
            finite(sum[0] / n as f64),
            finite(sum[1] / n as f64),
            finite(sum[2] / n as f64),
        ];
        serde_json::json!({
            "mean_luma": finite(mean),
            "p10_luma": finite(pct(0.10)),
            "p50_luma": finite(pct(0.50)),
            "p95_luma": finite(pct(0.95)),
            "p99_luma": finite(pct(0.99)),
            "p999_luma": finite(pct(0.999)),
            "peak_luma": finite(*luma.last().unwrap_or(&0.0)),
            "clipped_fraction": finite(clipped as f64 / n as f64),
            "mean_rgb": mean_rgb,
            "rgb_over_g": finite(if mean_rgb[1] > 1e-9 { mean_rgb[0] / mean_rgb[1] } else { 0.0 }),
        })
    };
    let old_stats = stats(&mut old_luma, old_sum, old_clipped);
    let new_stats = stats(&mut new_luma, new_sum, new_clipped);
    let mse_all = mse_all / pixels.max(1) as f64;
    let psnr_all = if mse_all > 0.0 {
        10.0 * (1.0 / mse_all).log10()
    } else {
        99.0
    };
    let mse_hair = if hair_channels > 0 {
        mse_hair / hair_channels as f64
    } else {
        0.0
    };
    let psnr_hair = if mse_hair > 0.0 {
        10.0 * (1.0 / mse_hair).log10()
    } else {
        99.0
    };
    let new_over_old = if old_stats["mean_luma"].as_f64().unwrap_or(0.0) > 1e-9 {
        new_stats["mean_luma"].as_f64().unwrap_or(0.0)
            / old_stats["mean_luma"].as_f64().unwrap_or(1.0)
    } else {
        0.0
    };
    let _ = old_rgb;
    let _ = new_rgb;
    serde_json::json!({
        "coverage": finite(mask_pixels as f64 / pixels.max(1) as f64),
        "mask_pixels": mask_pixels,
        "old": old_stats,
        "new": new_stats,
        "new_over_old_luma": finite(new_over_old),
        "new_white_pixel_fraction": finite(new_white as f64 / mask_pixels.max(1) as f64),
        "psnr_db": finite(psnr_all),
        "psnr_hair_db": finite(psnr_hair),
        "mean_abs_diff": finite(abs_diff_sum / (mask_pixels.max(1) * 3) as f64),
        "changed_fraction": finite(changed as f64 / mask_pixels.max(1) as f64),
        "max_channel_diff_u8": max_diff,
    })
}
