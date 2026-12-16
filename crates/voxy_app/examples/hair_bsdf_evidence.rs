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
//! Optional: `--width N --height N --views front,side,back --save-all --msaa0`
//! and `--preset <hair-preset.json>` (repeatable; requires the task-173
//! parameterized groom API).
//!
//! Every render is a real Metal draw of the full groom; no synthetic images.
//!
//! Alongside the renders the example writes `provenance.json`: git base and
//! dirty-tree hashes, the running binary's SHA-256, the command line, preset
//! parameter hashes, source-file hashes and a manifest of every emitted file,
//! so stale evidence can be detected against the current tree.
use glam::Vec3;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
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

struct Config {
    label: String,
    demo: FemaleDemo,
    /// Canonical JSON of the active `HairParameters` (defaults for canonical).
    parameters_json: String,
    /// Preset file the groom was built from, if any.
    preset_path: Option<PathBuf>,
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

fn parse_args()
-> Result<(PathBuf, u32, u32, Vec<String>, bool, bool, Vec<PathBuf>), Box<dyn std::error::Error>> {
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
    Ok((out_dir, width, height, views, save_all, msaa, presets))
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
    let (out_dir, width, height, views, save_all, msaa, presets) = parse_args()?;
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
    let mut canonical = FemaleDemo::new()?;
    canonical.animation_only = true;
    canonical.simulate_hair = false;
    let canonical_parameters =
        serde_json::to_string(&voxy_demos::hair_parameters::HairParameters::default().to_json())?;
    configs.push(Config {
        label: "canonical".to_owned(),
        demo: canonical,
        parameters_json: canonical_parameters,
        preset_path: None,
    });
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
        configs.push(Config {
            label,
            demo,
            parameters_json,
            preset_path: Some(path.clone()),
        });
    }

    let mut document = serde_json::json!({
        "generated_by": "crates/voxy_app/examples/hair_bsdf_evidence.rs",
        "adapter": format!("{:?}", adapter.get_info()),
        "resolution": [width, height],
        "msaa": if msaa { 4 } else { 1 },
        "shaders": {
            "legacy_base": "hair_bsdf_evidence/legacy_base.wgsl",
            "legacy_tangent": "hair_bsdf_evidence/legacy_tangent.wgsl",
            "new_base": "voxy_demos::FEMALE_HAIR_MATERIAL_SHADER (hair_bsdf.wgsl + female_hair_material.wgsl)",
            "new_tangent": "voxy_demos::FEMALE_HAIR_MATERIAL_TANGENT_SHADER (hair_bsdf.wgsl + female_hair_material_tangent.wgsl)",
        },
        "configs": [],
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
    report.push_str("Each row compares the legacy pre-BSDF material against the shared physically based hair BSDF (`hair_bsdf.wgsl`) on the same mesh, camera, body shader and key light. `base` uses the geometric arc tangent; `tangent` uses the explicit solved material director.\n\n");
    report.push_str("Luminance is Rec.709 on sRGB-encoded pixels (0..1), measured on visible hair pixels: pixels where the full render differs from a body-only pass with the same body shader, camera and clear colour, so hair hidden behind the head is excluded. `PSNR` is computed over all RGB pixels of the frame. `changed` is the fraction of visible-hair pixels whose max channel differs by more than 8/255.\n\n");
    report.push_str("Saved images: `old_base`/`new_base` for every view and config, plus both tangent variants for the canonical front view. Tangent metrics are computed for every view and config regardless of which images are saved; `--save-all` writes every pass.\n\n");
    report.push_str("Provenance (git base + dirty hash, binary/source/input SHA-256, command, output manifest) is written to `provenance.json` next to this report.\n\n");

    let mut provenance_configs = Vec::new();
    for config in &configs {
        let label = &config.label;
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
        provenance_configs.push(serde_json::json!({
            "label": label,
            "preset_path": config.preset_path.as_ref().map(|p| p.to_string_lossy().replace('\\', "/")),
            "parameters_sha256": sha256_hex(config.parameters_json.as_bytes()),
            "hair_vertices": hair_vertices.len(),
            "mesh_vertices": mesh.vertices().len(),
            "hair_bounds_min": [min.x, min.y, min.z],
            "hair_bounds_max": [max.x, max.y, max.z],
            "camera_distance_m": distance,
        }));
        eprintln!(
            "HAIR BSDF EVIDENCE config={label} vertices={} hair_vertices={} bounds={min:?}..{max:?} camera_distance={distance:.3}",
            mesh.vertices().len(),
            hair_vertices.len()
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
        let _ = writeln!(report, "## {label}\n");
        let _ = writeln!(
            report,
            "Framing: camera distance {:.3} m, hair bounds `y {:.3}..{:.3} m` (`x {:.3}..{:.3}`, `z {:.3}..{:.3}`), {} hair vertices / {} mesh vertices; parameters `{}`.\n",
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
        );
        report.push_str("| view | variant | old mean luma | new mean luma | new/old | old p99 | new p99 | old peak | new peak | clipped old/new | PSNR dB | mean abs diff | changed |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|\n");
        let mut views_json = Vec::new();
        for view in &views {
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

            // The opaque shader override is attached to the geometry handle.
            pollster::block_on(renderer.set_geometry_opaque_shader(
                &device,
                &mut hair_base,
                LEGACY_BASE,
            ))?;
            let old_base = render_variant(&hair_base)?;
            pollster::block_on(renderer.set_geometry_opaque_shader(
                &device,
                &mut hair_base,
                voxy_demos::FEMALE_HAIR_MATERIAL_SHADER,
            ))?;
            let new_base = render_variant(&hair_base)?;
            pollster::block_on(renderer.set_geometry_opaque_shader(
                &device,
                &mut hair_tangent,
                LEGACY_TANGENT,
            ))?;
            let old_tangent = render_variant(&hair_tangent)?;
            pollster::block_on(renderer.set_geometry_opaque_shader(
                &device,
                &mut hair_tangent,
                voxy_demos::FEMALE_HAIR_MATERIAL_TANGENT_SHADER,
            ))?;
            let new_tangent = render_variant(&hair_tangent)?;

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
            save("old_base", &old_base)?;
            save("new_base", &new_base)?;
            if save_all || (label == "canonical" && view == "front") {
                save("old_tangent", &old_tangent)?;
                save("new_tangent", &new_tangent)?;
            }

            let mask = visible_hair_mask(&old_base, &new_base, &body_only);
            let mask_pixels = mask.iter().filter(|m| **m).count();
            eprintln!(
                "HAIR BSDF EVIDENCE view={view} visible_hair_pixels={mask_pixels} of {}",
                mask.len()
            );
            if std::env::var_os("VOXY_HAIR_SAVE_MASK").is_some() {
                let mut debug_mask = Vec::with_capacity(mask.len() * 4);
                for m in &mask {
                    let v = if *m { 255u8 } else { 0u8 };
                    debug_mask.extend_from_slice(&[v, v, v, 255]);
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
            let tangent_metrics = compare(&old_tangent, &new_tangent, &mask);
            for (variant, metrics) in [("base", &base_metrics), ("tangent", &tangent_metrics)] {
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
        report.push('\n');
        if let Some(configs) = document["configs"].as_array_mut() {
            configs.push(serde_json::json!({
                "label": label,
                "parameters_sha256": sha256_hex(config.parameters_json.as_bytes()),
                "hair_vertices": hair_vertices.len(),
                "camera_distance_m": distance,
                "views": views_json,
            }));
        }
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
    report.push_str("- The BSDF is a Marschner/d'Eon/Zinke-inspired single-scattering plus dual-scattering approximation. Cuticle tilt, roughness, eccentricity and per-fibre pigment variation are stylised parameters, not measured BCSDF calibration.\n");
    report.push_str("- Self-shadowing is approximated by the vertex exposure/AO channel and the dual-scattering optical depth; there is no per-strand ray-traced shadow or deep multiple-scattering transport.\n");
    report.push_str("- Legacy baseline = the pre-BSDF two-lobe Karis-style shader kept in `hair_bsdf_evidence/legacy_*.wgsl`; the same mesh, camera, body shader, clear colour and key light are used for both.\n");
    report.push_str("- Metrics are display-referred (sRGB RGBA8) on the fixed evidence scene; they establish the change and boundedness, not perceptual parity with a photograph.\n");
    std::fs::write(out_dir.join("report.md"), report)?;
    let provenance = build_provenance(
        &commands_line(),
        &out_dir,
        width,
        height,
        msaa,
        &format!("{:?}", adapter.get_info()),
        &configs,
        &provenance_configs,
    )?;
    std::fs::write(
        out_dir.join("provenance.json"),
        serde_json::to_vec_pretty(&provenance)?,
    )?;
    println!(
        "HAIR BSDF EVIDENCE: wrote {} configs x {} views to {}",
        configs.len(),
        views.len(),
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

/// Source files whose bytes determine the rendered evidence. Hashed into
/// `provenance.json` so a stale render is detectable against the tree.
const PROVENANCE_SOURCES: [&str; 16] = [
    "crates/voxy_demos/src/hair_bsdf.wgsl",
    "crates/voxy_demos/src/hair_bsdf.rs",
    "crates/voxy_demos/src/female_hair_material.wgsl",
    "crates/voxy_demos/src/female_hair_material_tangent.wgsl",
    "crates/voxy_demos/src/female_hair.rs",
    "crates/voxy_demos/src/hair_generator.rs",
    "crates/voxy_demos/src/hair_parameters.rs",
    "crates/voxy_demos/src/female_demo.rs",
    "crates/voxy_demos/src/female_scene/gpu.rs",
    "crates/voxy_demos/src/lib.rs",
    "crates/voxy_app/examples/hair_bsdf_evidence.rs",
    "crates/voxy_app/examples/hair_bsdf_evidence/legacy_base.wgsl",
    "crates/voxy_app/examples/hair_bsdf_evidence/legacy_tangent.wgsl",
    "crates/voxy_render/src/fiber_surface.rs",
    "assets/characters/hair-controls.json",
    "Cargo.lock",
];

fn workspace_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest
        .join("../..")
        .canonicalize()
        .unwrap_or_else(|_| manifest.to_path_buf())
}

fn commands_line() -> Vec<String> {
    std::env::args().collect()
}

fn file_entry(path: &Path, role_and_parameters: Option<(&str, String)>) -> serde_json::Value {
    let bytes = std::fs::read(path).unwrap_or_default();
    let mut entry = serde_json::json!({
        "path": path.to_string_lossy().replace('\\', "/"),
        "sha256": sha256_hex(&bytes),
        "bytes": bytes.len(),
    });
    if let Some((role, parameters_sha256)) = role_and_parameters {
        entry["role"] = serde_json::json!(role);
        entry["parameters_sha256"] = serde_json::json!(parameters_sha256);
    }
    entry
}

fn source_entry(root: &Path, relative: &str) -> serde_json::Value {
    let path = root.join(relative);
    match std::fs::read(&path) {
        Ok(bytes) => serde_json::json!({
            "path": relative,
            "sha256": sha256_hex(&bytes),
            "bytes": bytes.len(),
        }),
        Err(_) => serde_json::json!({
            "path": relative,
            "sha256": serde_json::Value::Null,
            "bytes": 0,
            "missing": true,
        }),
    }
}

fn collect_outputs(root: &Path) -> Result<Vec<serde_json::Value>, Box<dyn std::error::Error>> {
    fn walk(dir: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
        for entry in std::fs::read_dir(dir)? {
            let path = entry?.path();
            if path.is_dir() {
                walk(&path, files)?;
            } else {
                files.push(path);
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(root, &mut files)?;
    files.sort();
    Ok(files
        .into_iter()
        .filter(|path| {
            path.file_name().and_then(std::ffi::OsStr::to_str) != Some("provenance.json")
        })
        .map(|path| {
            let relative = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let bytes = std::fs::read(&path).unwrap_or_default();
            serde_json::json!({
                "path": relative,
                "sha256": sha256_hex(&bytes),
                "bytes": bytes.len(),
            })
        })
        .collect())
}

/// `YYYY-MM-DDTHH:MM:SSZ` from the system clock (UTC, no external crates).
fn utc_timestamp() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let days = (seconds / 86_400) as i64;
    let rem = seconds % 86_400;
    let (hour, minute, second) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // Howard Hinnant's civil-from-days.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// Builds the provenance document. Git state is read from the workspace root;
/// hashes are SHA-256 of raw file bytes (or diff/status text for the tree).
#[expect(clippy::too_many_arguments, reason = "explicit provenance record")]
fn build_provenance(
    command: &[String],
    out_dir: &Path,
    width: u32,
    height: u32,
    msaa: bool,
    adapter: &str,
    configs: &[Config],
    provenance_configs: &[serde_json::Value],
) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let root = workspace_root();
    let git = |args: &[&str]| -> Option<String> {
        Command::new("git")
            .args(args)
            .current_dir(&root)
            .output()
            .ok()
            .filter(|output| output.status.success())
            .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
    };
    let head = git(&["rev-parse", "HEAD"]).map(|s| s.trim().to_owned());
    let branch = git(&["rev-parse", "--abbrev-ref", "HEAD"]).map(|s| s.trim().to_owned());
    let status = git(&["status", "--porcelain"]).unwrap_or_default();
    let diff = git(&["diff"]).unwrap_or_default();
    let staged = git(&["diff", "--cached"]).unwrap_or_default();
    let dirty = !status.trim().is_empty() || !diff.is_empty() || !staged.is_empty();
    let binary = std::env::current_exe()
        .ok()
        .map(|path| file_entry(&path, None));
    let inputs: Vec<_> = configs
        .iter()
        .filter_map(|config| {
            config.preset_path.as_ref().map(|path| {
                file_entry(
                    path,
                    Some(("preset", sha256_hex(config.parameters_json.as_bytes()))),
                )
            })
        })
        .collect();
    let sources: Vec<_> = PROVENANCE_SOURCES
        .iter()
        .map(|relative| source_entry(&root, relative))
        .collect();
    let outputs = collect_outputs(out_dir)?;
    Ok(serde_json::json!({
        "schema": "voxy.hair.rendering.provenance.v1",
        "generated_utc": utc_timestamp(),
        "command": command,
        "adapter": adapter,
        "resolution": [width, height],
        "msaa": if msaa { 4 } else { 1 },
        "git": {
            "head": head,
            "branch": branch,
            "dirty": dirty,
            "status_sha256": sha256_hex(status.as_bytes()),
            "status_entries": status.lines().count(),
            "status": status.lines().collect::<Vec<_>>(),
            "tracked_diff_sha256": sha256_hex(diff.as_bytes()),
            "tracked_diff_bytes": diff.len(),
            "staged_diff_sha256": sha256_hex(staged.as_bytes()),
            "staged_diff_bytes": staged.len(),
        },
        "binary": binary,
        "inputs": inputs,
        "sources": sources,
        "configs": provenance_configs,
        "outputs": outputs,
    }))
}

/// Minimal SHA-256 (FIPS 180-4) so provenance needs no extra crate or tool.
#[expect(
    clippy::too_many_lines,
    reason = "self-contained FIPS 180-4 round constants and compression function"
)]
fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a_2f98,
        0x7137_4491,
        0xb5c0_fbcf,
        0xe9b5_dba5,
        0x3956_c25b,
        0x59f1_11f1,
        0x923f_82a4,
        0xab1c_5ed5,
        0xd807_aa98,
        0x1283_5b01,
        0x2431_85be,
        0x550c_7dc3,
        0x72be_5d74,
        0x80de_b1fe,
        0x9bdc_06a7,
        0xc19b_f174,
        0xe49b_69c1,
        0xefbe_4786,
        0x0fc1_9dc6,
        0x240c_a1cc,
        0x2de9_2c6f,
        0x4a74_84aa,
        0x5cb0_a9dc,
        0x76f9_88da,
        0x983e_5152,
        0xa831_c66d,
        0xb003_27c8,
        0xbf59_7fc7,
        0xc6e0_0bf3,
        0xd5a7_9147,
        0x06ca_6351,
        0x1429_2967,
        0x27b7_0a85,
        0x2e1b_2138,
        0x4d2c_6dfc,
        0x5338_0d13,
        0x650a_7354,
        0x766a_0abb,
        0x81c2_c92e,
        0x9272_2c85,
        0xa2bf_e8a1,
        0xa81a_664b,
        0xc24b_8b70,
        0xc76c_51a3,
        0xd192_e819,
        0xd699_0624,
        0xf40e_3585,
        0x106a_a070,
        0x19a4_c116,
        0x1e37_6c08,
        0x2748_774c,
        0x34b0_bcb5,
        0x391c_0cb3,
        0x4ed8_aa4a,
        0x5b9c_ca4f,
        0x682e_6ff3,
        0x748f_82ee,
        0x78a5_636f,
        0x84c8_7814,
        0x8cc7_0208,
        0x90be_fffa,
        0xa450_6ceb,
        0xbef9_a3f7,
        0xc671_78f2,
    ];
    let mut state: [u32; 8] = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];
    let bit_length = (data.len() as u64).wrapping_mul(8);
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_length.to_be_bytes());
    for chunk in message.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, word) in w.iter_mut().take(16).enumerate() {
            *word = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }
    let mut out = String::with_capacity(64);
    for word in state {
        let _ = write!(out, "{word:08x}");
    }
    out
}
