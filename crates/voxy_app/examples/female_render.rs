use voxy_demos::body_parameters;
use voxy_demos::diagnostic_legend;
use voxy_demos::face_parameters;
use voxy_demos::female_complexion;
use voxy_demos::female_eyes;
use voxy_demos::film_settings;
// Renders the imported adult mannequin through the native renderer for visual inspection.
use glam::Vec3;
use voxy_demos::female_demo;
use voxy_demos::full_model_worker;
use voxy_demos::surface_film_preview;
use voxy_render::{GraphicsOptions, SceneCamera, SceneDraw, SceneProjection, SceneRenderer};

/// One self-contained chunk of the resident GPU hair scatter stream (see
/// `FiberSurfaceInput::split_chunks`). Large grooms are split so every job and
/// transfer buffer stays below Metal's 128 MiB storage-binding limit; the chunk
/// writes to `vertex_base + local_vertex` in the shared draw geometry.
struct ResidentHairChunk {
    input: voxy_render::FiberSurfaceInput,
    job: voxy_render::ComputeJob,
    transfer: voxy_render::FiberSurfaceTransfer,
    frame_start: usize,
    follower_start: usize,
}

fn debug_exposure_shader() -> &'static str {
    r"
struct Transform { mvp: mat4x4<f32>, previous_mvp: mat4x4<f32>, camera: vec4<f32> }
@group(0) @binding(0) var<uniform> transform: Transform;
struct Output { @builtin(position) position: vec4<f32>, @location(0) value: f32 }
@vertex fn vs_main(@location(0) position: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) color: vec4<f32>, @location(3) normal: vec3<f32>) -> Output {
 var out: Output;
 out.position = transform.mvp * vec4<f32>(position, 1.0);
 out.value = color.a;
 return out;
}
@fragment fn fs_main(in: Output) -> @location(0) vec4<f32> {
 let v = clamp(in.value, 0.0, 1.0);
 return vec4<f32>(v, v, v, 1.0);
}
"
}

#[expect(
    clippy::too_many_lines,
    reason = "resident render example keeps all capture modes in one entry point"
)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<_> = std::env::args().collect();
    let option_path = |name: &str| -> Result<Option<&str>, Box<dyn std::error::Error>> {
        arguments
            .iter()
            .position(|a| a == name)
            .map(|i| {
                arguments
                    .get(i + 1)
                    .map(String::as_str)
                    .ok_or_else(|| format!("{name} requires a path").into())
            })
            .transpose()
    };
    let male = arguments.iter().any(|a| a == "--male");
    if option_path("--body-obj")?.is_some() && arguments.iter().any(|a| a == "--switch-body-model")
    {
        return Err("candidate source switching requires rebuilt film correspondence".into());
    }
    let mut model = match (option_path("--body-obj")?, option_path("--skin-bindings")?) {
        (Some(body), Some(skin)) if male => female_demo::FemaleDemo::male_from_assets(
            &std::fs::read_to_string(body)?,
            &std::fs::read_to_string(skin)?,
        )?,
        (Some(body), Some(skin)) => female_demo::FemaleDemo::female_from_assets(
            &std::fs::read_to_string(body)?,
            &std::fs::read_to_string(skin)?,
        )?,
        (None, None) if male => female_demo::FemaleDemo::new_male()?,
        (None, None) => female_demo::FemaleDemo::new()?,
        _ => {
            return Err(
                "candidate preview requires --body-obj and --skin-bindings together".into(),
            );
        }
    };
    model.show_complexion = !std::env::args().any(|a| a == "--bare");
    let secondary_motion = arguments.iter().any(|a| a == "--secondary-motion");
    let jump_sequence = arguments.iter().any(|a| a == "--jump-sequence");
    if jump_sequence && secondary_motion {
        return Err(
            "--jump-sequence inspects the rig; use --secondary-motion for physical simulation"
                .into(),
        );
    }
    model.secondary_only = secondary_motion;
    model.animation_only = !secondary_motion;
    if jump_sequence {
        model.secondary_only = true;
        model.rig_pose_only = true;
        model.animation_only = false;
        model.simulate_hair = false;
        println!("JUMP RIG SEQUENCE: actual model skinning; secondary state is not advanced");
    }
    let simulation_seconds = option_path("--simulation-seconds")?
        .map(str::parse::<f64>)
        .transpose()?
        .unwrap_or(0.25);
    if !simulation_seconds.is_finite() || !(0.0..=60.0).contains(&simulation_seconds) {
        return Err("--simulation-seconds must be finite and in 0..60".into());
    }
    if option_path("--simulation-seconds")?.is_some() && !secondary_motion {
        return Err("--simulation-seconds requires --secondary-motion".into());
    }
    model.surface_diffusion_enabled = !arguments.iter().any(|a| a == "--no-surface-diffusion");
    model.show_strain = arguments.iter().any(|a| a == "--strain");
    model.show_skin = arguments.iter().any(|a| a == "--displacement");
    if let Some(index) = arguments.iter().position(|a| a == "--body-preset") {
        let path = arguments
            .get(index + 1)
            .ok_or("--body-preset requires a JSON path")?;
        let parameters = model
            .body_parameters
            .patched(&serde_json::from_str(&std::fs::read_to_string(path)?)?)?;
        if option_path("--body-obj")?.is_some()
            && parameters.body_model != model.body_parameters.body_model
        {
            return Err(
                "candidate preset cannot change body source without rebuilt correspondence".into(),
            );
        }
        model.set_body_parameters(parameters)?;
    }
    // Explicit transition sampling: initial response, elapsed time, and both
    // time constants are required rather than assuming physiological values.
    if let Some(seconds) = option_path("--cold-transition-seconds")? {
        let number = |name: &str| -> Result<f64, Box<dyn std::error::Error>> {
            Ok(option_path(name)?
                .ok_or_else(|| format!("cold transition requires {name}"))?
                .parse()?)
        };
        let mut response = body_parameters::ColdResponse::new(
            number("--cold-initial-response")?,
            f64::from(model.body_parameters.nipple_cold_response),
            number("--cold-onset-seconds")?,
            number("--cold-recovery-seconds")?,
        )?;
        let elapsed: f64 = seconds.parse()?;
        response.advance(elapsed)?;
        model.set_body_parameters(response.apply(model.body_parameters))?;
        println!(
            "COLD RESPONSE: elapsed {elapsed} s, response {}; illustrative normalized stimulus, no temperature calibration",
            response.response()
        );
    }
    if let Some(index) = arguments.iter().position(|a| a == "--export-json") {
        let path = arguments
            .get(index + 1)
            .ok_or("--export-json requires an output path")?;
        model.preview_pose(0.);
        let mesh = model.mesh_without_hair()?;
        let vertices = mesh.vertices();
        let document = serde_json::json!({
            "source": "crates/voxy_app/examples/female_render.rs",
            "units": "metres",
            "body_parameters": model.body_parameters.to_json(),
            "positions": vertices.iter().map(|v| v.position).collect::<Vec<_>>(),
            "uv": vertices.iter().map(|v| v.uv).collect::<Vec<_>>(),
            "colors": vertices.iter().map(|v| v.color).collect::<Vec<_>>(),
            "material_coordinates": mesh.explicit_material_coordinates().unwrap_or_default().to_vec(),
            "normals": mesh.authored_normals().unwrap_or_default().to_vec(),
            "indices": mesh.indices().to_vec(),
        });
        if let Some(parent) = std::path::Path::new(path).parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, serde_json::to_vec(&document)?)?;
        println!(
            "FEMALE MESH EXPORT: {} vertices, {} indices -> {path}",
            vertices.len(),
            mesh.indices().len()
        );
        return Ok(());
    }
    let snapshot = arguments
        .iter()
        .position(|a| a == "--snapshot")
        .map(|index| {
            arguments
                .get(index + 1)
                .ok_or("--snapshot requires a PNG path")
        })
        .transpose()?;
    if let Some(index) = arguments.iter().position(|a| a == "--face-preset") {
        let path = arguments
            .get(index + 1)
            .ok_or("--face-preset requires a JSON path")?;
        model.face_parameters =
            face_parameters::FaceParameters::from_json(&std::fs::read_to_string(path)?)?;
    }
    if let Some(index) = arguments.iter().position(|a| a == "--hair-preset") {
        let path = arguments
            .get(index + 1)
            .ok_or("--hair-preset requires a JSON path")?;
        let parameters = voxy_demos::hair_parameters::HairParameters::from_json(
            &std::fs::read_to_string(path)?,
        )?;
        model.set_hair_parameters(parameters)?;
    }
    if let Some(index) = arguments.iter().position(|a| a == "--strain-fixture") {
        let stretch = arguments
            .get(index + 1)
            .ok_or("--strain-fixture requires x stretch")?
            .parse::<f64>()?;
        model.set_strain_fixture(stretch)?;
        model.show_strain = true;
    }
    model.set_grasp_cycle(std::env::args().any(|a| a == "--grasp"));
    if arguments.iter().any(|a| a == "--grasp-free") {
        model.adjust_grasp(1.)?;
    }
    if std::env::args().any(|a| a == "--grasp") {
        let target = arguments
            .windows(2)
            .find(|p| p[0] == "--grasp-object")
            .map_or("cylinder", |p| p[1].as_str());
        let offset = if let Some(value) = option_path("--grasp-offset")? {
            let coordinates = value
                .split(',')
                .map(str::parse::<f32>)
                .collect::<Result<Vec<_>, _>>()?;
            if coordinates.len() != 3 {
                return Err("--grasp-offset requires x,y,z in metres".into());
            }
            Vec3::new(coordinates[0], coordinates[1], coordinates[2])
        } else {
            Vec3::ZERO
        };
        model.set_grasp_target_with_offset(target, offset)?;
    }
    if let Some(index) = arguments.iter().position(|a| a == "--grasp-amount") {
        let amount = arguments
            .get(index + 1)
            .ok_or("--grasp-amount requires a number in 0..1")?
            .parse::<f32>()?;
        if !amount.is_finite() || !(0. ..=1.).contains(&amount) {
            return Err("--grasp-amount must be in 0..1".into());
        }
        if arguments.iter().any(|a| a == "--grasp-free") {
            return Err("use either --grasp-free or --grasp-amount".into());
        }
        model.adjust_grasp(amount)?;
    }

    if arguments.iter().any(|a| a == "--film") {
        model.enable_film([0., 0.20, 0.13], 0.04, 5e-8)?;
        if let Some(index) = arguments.iter().position(|a| a == "--film-preset") {
            let path = arguments
                .get(index + 1)
                .ok_or("--film-preset requires a JSON path")?;
            model
                .film
                .as_mut()
                .unwrap()
                .configure(film_settings::FilmSettings::read(std::path::Path::new(
                    path,
                ))?)?;
        }
    }
    if let Some(path) = option_path("--film-state")? {
        let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(path)?)?;
        let state = if saved.get("state").is_some() {
            &saved["state"]
        } else {
            &saved
        };
        model
            .film
            .as_mut()
            .ok_or("--film-state requires --film")?
            .restore_snapshot(state)?;
    }
    let film_state_output = option_path("--film-state-output")?;
    if film_state_output.is_some() && model.film.is_none() {
        return Err("--film-state-output requires --film".into());
    }
    if let Some(index) = arguments.iter().position(|a| a == "--switch-body-model") {
        let target = arguments
            .get(index + 1)
            .ok_or("--switch-body-model requires female or male")?;
        let before = model
            .film
            .as_ref()
            .map(surface_film_preview::FilmPreview::measurements);
        let source = model.body_parameters.body_model.as_str();
        let parameters = model
            .body_parameters
            .patched(&serde_json::json!({"body_model":target}))?;
        model.set_body_parameters(parameters)?;
        let proof = serde_json::json!({"source":source,"target":target,"before":before,"after":model.film.as_ref().map(surface_film_preview::FilmPreview::measurements),"parameters":model.body_parameters.to_json()});
        if let Some(index) = arguments.iter().position(|a| a == "--switch-proof") {
            std::fs::write(
                arguments
                    .get(index + 1)
                    .ok_or("--switch-proof requires a JSON path")?,
                serde_json::to_string_pretty(&proof)?,
            )?;
        }
        println!("BODY SOURCE SWITCH: {proof}");
    }
    let hands = std::env::args().any(|a| a == "--hands");
    let foot_detail = arguments.iter().any(|a| a == "--foot-detail");
    let foot_view = option_path("--foot-view")?;
    if foot_view.is_some() && !foot_detail {
        return Err("--foot-view requires --foot-detail".into());
    }
    let foot_eye_offset = match foot_view.unwrap_or("top") {
        "top" => Vec3::new(0.025, 0.025, 0.07),
        "sole" => Vec3::new(0.025, -0.045, 0.07),
        "outer" => Vec3::new(0.08, 0.01, 0.025),
        "inner" => Vec3::new(-0.08, 0.01, 0.025),
        _ => return Err("--foot-view must be top, sole, outer or inner".into()),
    };
    let pelvic_detail = arguments.iter().any(|a| a == "--pelvic-detail");
    let pelvic_view = option_path("--pelvic-view")?;
    if pelvic_view.is_some() && !pelvic_detail {
        return Err("--pelvic-view requires --pelvic-detail".into());
    }
    let feet = foot_detail || arguments.iter().any(|a| a == "--feet");
    if hands && feet {
        return Err("choose either --hands or --feet".into());
    }
    if hands {
        model.set_hand_focus(true);
    }
    let eye_close = arguments.iter().any(|a| a == "--eye-close");
    let face_angle = arguments.iter().any(|a| a == "--face-angle");
    let face = std::env::args().any(|a| a == "--face") || eye_close || face_angle;
    let torso = arguments.iter().any(|a| a == "--torso");
    let chest = arguments.iter().any(|a| a == "--chest");
    let side = std::env::args().any(|a| a == "--side");
    let framing_scale = model.body_parameters.height_cm / 164.;
    let framing_center = Vec3::new(
        0.,
        0.82 * (framing_scale - 1.)
            + if jump_sequence {
                0.12 * framing_scale
            } else {
                0.
            },
        0.,
    );
    let whole_body_eye = framing_center
        + if jump_sequence {
            Vec3::new(1.8, 0.1, 2.7) * framing_scale
        } else {
            Vec3::new(0.4, 0.1, 2.4) * framing_scale
        };
    model.preview_camera_eye = Some(if chest {
        Vec3::new(0.10, 0.36, 0.65)
    } else if torso {
        Vec3::new(0.08, 0.20, 0.55)
    } else if eye_close {
        Vec3::new(0.052, 0.716, 0.215)
    } else if face_angle {
        Vec3::new(0.255, 0.730, 0.205)
    } else if face {
        Vec3::new(0., 0.715, 0.57)
    } else if side {
        Vec3::new(2.4, 0.1, 0.4)
    } else {
        whole_body_eye
    });
    let directory = option_path("--sequence-dir")?.unwrap_or(if hands {
        "/tmp/voxy-finger-frames"
    } else if face {
        "/tmp/voxy-face-frames"
    } else if side {
        "/tmp/voxy-rig-side-frames"
    } else {
        "/tmp/voxy-rig-frames"
    });
    let sequence = jump_sequence || std::env::args().any(|a| a == "--sequence");
    if sequence {
        std::fs::create_dir_all(directory)?;
    }
    let instance = GraphicsOptions::default().create_instance();
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))?;
    println!("Model smoke on {:?}", adapter.get_info());
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))?;
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let msaa4 = arguments.iter().any(|a| a == "--msaa4");
    let mut renderer = if msaa4 {
        SceneRenderer::new_msaa4(&device, wgpu::TextureFormat::Rgba8UnormSrgb)
    } else {
        SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8UnormSrgb)
    };
    let hand_indices: Vec<_> = if hands || feet {
        let source = model.mesh()?;
        source
            .explicit_material_coordinates()
            .ok_or("hand camera requires the loaded model's rest coordinates")?
            .iter()
            .enumerate()
            .filter_map(|(index, p)| {
                (if feet {
                    p[1] < -0.68
                } else {
                    p[0] > 0.32 && p[1] < -0.015 && p[1] > -0.14
                })
                .then_some(index)
            })
            .collect()
    } else {
        Vec::new()
    };
    // Match the interactive full-model renderer: hair shares the same vertex
    // streams but uses a separate opaque anisotropic material and index partition.
    let dedicated_hair = secondary_motion && !arguments.iter().any(|a| a == "--film");
    let gpu_hair_render = arguments.iter().any(|a| a == "--gpu-hair-render");
    if gpu_hair_render
        && (!dedicated_hair || model.face_parameters != face_parameters::FaceParameters::default())
    {
        return Err(
            "--gpu-hair-render requires physical secondary motion without film or face morphs"
                .into(),
        );
    }
    // Prelit hosts (default and `--film`) draw the combined mesh through
    // `female_material.wgsl`; compose the prelit hair material response so
    // roughness/cuticle/AO affect the preview. Dedicated/composed paths use
    // the full hair BSDF for the hair partition and the default body shader.
    let base_shader = if dedicated_hair || gpu_hair_render {
        female_eyes::MATERIAL_SHADER.to_owned()
    } else {
        voxy_demos::female_prelit_shader(&model.hair_surface_material())
    };
    let shader = if arguments.iter().any(|a| a == "--normals") {
        base_shader.replace(
            "normal=select(-normal,normal,dot(normal,view)>=0.0);",
            "normal=select(-normal,normal,dot(normal,view)>=0.0); if all(in.uv==vec2<f32>(0.0)) { return vec4<f32>(normal*0.5+vec3<f32>(0.5),1.0); }",
        )
    } else {
        base_shader
    };
    pollster::block_on(renderer.reload_shader(&device, &shader))?;
    let mesh = model.mesh()?;
    let mut eye = voxy_demos::female_eye_surface::FemaleEyeSurface::new(
        &renderer,
        &device,
        &queue,
        &model.eye_frame(),
        arguments.iter().any(|a| a == "--eye-directional"),
    )?;
    let mesh = female_eyes::partition_globes(&mesh)?.0;
    // Hair material constants (roughness/cuticle) are composed into the shared
    // BSDF; the active preset was applied above before geometry upload.
    let hair_material_shader = if arguments.iter().any(|a| a == "--debug-exposure") {
        // Diagnostic only: draw resolved vertex exposure/AO (color.a) as sRGB
        // grey so the CPU-append and GPU-resident vertex streams can be compared.
        debug_exposure_shader().to_owned()
    } else {
        voxy_demos::hair_material_shader(&model.hair_surface_material())
    };
    let (mut geometry, mut hair_geometry) = if gpu_hair_render {
        let (_, hair) = full_model_worker::partition_hair(&mesh)?;
        let mut initial = mesh.clone();
        if arguments.iter().any(|a| a == "--poison-cpu-hair") {
            let mut vertices = initial.vertices().to_vec();
            for v in &mut vertices {
                if v.uv[0] == -7. {
                    v.position = [100.; 3];
                }
            }
            initial = voxy_render::SceneMesh::new(vertices, initial.indices().to_vec())?
                .with_normals(
                    mesh.authored_normals()
                        .ok_or("missing initial hair normals")?
                        .to_vec(),
                )?;
        }
        let mut hair_geometry = renderer.upload_compute_mesh(&device, &initial)?;
        hair_geometry.update_index_partition(&queue, &hair)?;
        pollster::block_on(renderer.set_geometry_opaque_shader(
            &device,
            &mut hair_geometry,
            &hair_material_shader,
        ))?;
        let body = female_eyes::partition_globes(&model.mesh_without_hair()?)?.0;
        (renderer.upload_mesh(&device, &body)?, Some(hair_geometry))
    } else if dedicated_hair {
        let (body, hair) = full_model_worker::partition_hair(&mesh)?;
        let mut partitions = if gpu_hair_render {
            renderer.upload_compute_shared_mesh_partitions(&device, &mesh)?
        } else {
            renderer.upload_shared_mesh_partitions(&device, &mesh)?
        };
        let mut hair_geometry = partitions.pop().ok_or("missing hair partition")?;
        let mut body_geometry = partitions.pop().ok_or("missing body partition")?;
        body_geometry.update_index_partition(&queue, &body)?;
        hair_geometry.update_index_partition(&queue, &hair)?;
        pollster::block_on(renderer.set_geometry_opaque_shader(
            &device,
            &mut hair_geometry,
            &hair_material_shader,
        ))?;
        (body_geometry, Some(hair_geometry))
    } else {
        (renderer.upload_mesh(&device, &mesh)?, None)
    };
    let mut resident_hair = if gpu_hair_render {
        let input = model.gpu_hair_surface_input()?;
        let total_vertices = input.vertex_count();
        let base = mesh
            .vertices()
            .iter()
            .position(|v| v.uv[0] == -7.)
            .ok_or("no hair surface")?;
        let chunk_inputs = input.split_chunks(voxy_render::FIBER_SURFACE_CHUNK_BYTES)?;
        let program = pollster::block_on(voxy_render::ComputeProgram::new(
            &device,
            voxy_render::FIBER_SURFACE_SHADER,
        ))?;
        let pose = model.gpu_hair_surface_transform();
        let mut staged = Vec::with_capacity(chunk_inputs.len());
        let mut frame_start = 0usize;
        let mut follower_start = 0usize;
        let mut vertex_start = 0u32;
        for mut chunk in chunk_inputs {
            chunk.replace_transform(pose)?;
            let frame_count = chunk.frame_count();
            let follower_count = chunk.exposure_len();
            let vertex_count = chunk.vertex_count();
            let vertex_base = base as u32 + vertex_start;
            let job = program.create_job(&device, chunk.bytes())?;
            staged.push((chunk, job, frame_start, follower_start, vertex_base));
            frame_start += frame_count;
            follower_start += follower_count;
            vertex_start += vertex_count;
        }
        if vertex_start != total_vertices {
            return Err("resident GPU hair chunk vertices mismatch".into());
        }
        let hair = hair_geometry
            .as_ref()
            .ok_or("missing resident hair geometry")?;
        if pollster::block_on(voxy_render::FiberSurfaceTransfer::new(
            &device,
            hair,
            staged[0].1.buffer(),
            &staged[0].0,
            u32::MAX,
        ))
        .is_ok()
        {
            return Err("out-of-capacity fibre transfer admitted".into());
        }
        let mut chunks = Vec::with_capacity(staged.len());
        for (chunk, job, frame_start, follower_start, vertex_base) in staged {
            let transfer = pollster::block_on(voxy_render::FiberSurfaceTransfer::new(
                &device,
                hair,
                job.buffer(),
                &chunk,
                vertex_base,
            ))?;
            chunks.push(ResidentHairChunk {
                input: chunk,
                job,
                transfer,
                frame_start,
                follower_start,
            });
        }
        eprintln!(
            "GPU HAIR CHUNKS: vertices={total_vertices} chunks={} chunk_bytes={:?}",
            chunks.len(),
            chunks
                .iter()
                .map(|c| c.input.bytes().len())
                .collect::<Vec<_>>()
        );
        Some(chunks)
    } else {
        None
    };
    if arguments.iter().any(|a| a == "--geometry-bench") {
        let mut shifted = mesh.vertices().to_vec();
        for vertex in &mut shifted {
            vertex.position[1] += 0.0001;
        }
        let mut shifted = voxy_render::SceneMesh::new(shifted, mesh.indices().to_vec())?;
        if let Some(coordinates) = mesh.explicit_material_coordinates() {
            shifted = shifted.with_material_coordinates(coordinates.to_vec())?;
        }
        for (label, changed) in [("unchanged", false), ("deformed", true)] {
            let mut samples = Vec::new();
            for i in 0..24 {
                let started = std::time::Instant::now();
                geometry.update(
                    &queue,
                    if changed && i % 2 == 0 {
                        &shifted
                    } else {
                        &mesh
                    },
                )?;
                samples.push(started.elapsed().as_secs_f64() * 1000.);
                queue.submit([]);
                device.poll(wgpu::PollType::wait_indefinitely())?;
            }
            samples.sort_by(f64::total_cmp);
            println!(
                "GEOMETRY_BENCH,{label},{},{},{:.4},{:.4}",
                mesh.vertices().len(),
                mesh.indices().len() / 3,
                samples[12],
                samples[23]
            );
        }
    }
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
    if let Some(path) = option_path("--dump-atlas")? {
        image::save_buffer(
            path,
            female_complexion::atlas(),
            female_complexion::WIDTH,
            female_complexion::SIZE,
            image::ColorType::Rgba8,
        )?;
    }
    if let Some(path) = option_path("--dump-eye-atlas")? {
        let atlas = female_eyes::material_atlas();
        image::save_buffer(
            path,
            atlas.as_raw(),
            atlas.width(),
            atlas.height(),
            image::ColorType::Rgba8,
        )?;
    }
    let camera = SceneCamera {
        eye: if chest {
            Vec3::new(0.10, 0.36, 0.65)
        } else if torso {
            Vec3::new(0.08, 0.20, 0.55)
        } else if eye_close {
            Vec3::new(0.052, 0.716, 0.215)
        } else if face_angle {
            Vec3::new(0.255, 0.730, 0.205)
        } else if face {
            Vec3::new(0., 0.715, 0.57)
        } else if side {
            Vec3::new(2.4, 0.1, 0.4)
        } else {
            whole_body_eye
        },
        target: if chest {
            Vec3::new(0., 0.36, 0.13)
        } else if torso {
            Vec3::new(0., 0.20, 0.13)
        } else if eye_close {
            Vec3::new(0.033, 0.712, 0.130)
        } else if face_angle {
            Vec3::new(0.025, 0.708, 0.125)
        } else if face {
            Vec3::new(0., 0.70, 0.12)
        } else {
            framing_center
        },
        up: Vec3::Y,
        projection: SceneProjection::Perspective {
            vertical_fov: 45f32.to_radians(),
            aspect: 0.75,
            near: 0.01,
            far: 10.,
        },
    };
    let transform = renderer.create_transform(&device, camera.view_projection()?)?;
    transform.update_view_position(&queue, camera.eye)?;
    // The character material widens brow and lash fibres thinner than a pixel and
    // fades them by coverage once it knows the target size.
    transform.update_scene_material(
        &queue,
        glam::Mat4::IDENTITY,
        [576., 768., 1., 1.],
        [0., 0., 1., 0.],
    )?;
    let color = target(
        &device,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST,
    );
    let opaque_scene = if arguments.iter().any(|a| a == "--film-scene-optics") {
        if model.film.is_none() {
            return Err("--film-scene-optics requires --film".into());
        }
        Some(renderer.create_sampled_color(&device, 576, 768)?)
    } else {
        None
    };
    let no_film_refraction = arguments.iter().any(|a| a == "--film-no-refraction");
    if no_film_refraction && opaque_scene.is_none() {
        return Err("--film-no-refraction requires --film-scene-optics".into());
    }
    let mut scene_film_geometry: Option<voxy_render::SceneGeometry> = None;
    let depth = target(
        &device,
        wgpu::TextureFormat::Depth32Float,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
    );
    let msaa = msaa4.then(|| {
        let attachment = |format| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("film optical MSAA attachment"),
                size: wgpu::Extent3d {
                    width: 576,
                    height: 768,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 4,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
        };
        (
            attachment(wgpu::TextureFormat::Rgba8UnormSrgb),
            attachment(wgpu::TextureFormat::Depth32Float),
        )
    });
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("model readback"),
        size: 768 * 2304,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let legend_geometry = renderer.upload_mesh(
        &device,
        &diagnostic_legend::mesh(&model.diagnostic_legend_labels())?,
    )?;
    let legend_transform = renderer.create_transform(
        &device,
        glam::Mat4::from_scale_rotation_translation(
            Vec3::new(0.55, 0.14, 1.0),
            glam::Quat::IDENTITY,
            Vec3::new(-0.55, 0.86, 0.0),
        ),
    )?;
    let mut frames = Vec::new();
    let mut mesh_ms = Vec::new();
    let sequence_center = if sequence && hands {
        model.preview_pose(3.);
        let reference = model.mesh()?;
        Some(
            hand_indices
                .iter()
                .map(|&index| Vec3::from_array(reference.vertices()[index].position))
                .sum::<Vec3>()
                / hand_indices.len() as f32,
        )
    } else {
        None
    };
    for frame in 0..if snapshot.is_some() {
        1
    } else if sequence {
        120
    } else if face {
        3
    } else {
        2
    } {
        if secondary_motion {
            let target_time = if snapshot.is_some() {
                simulation_seconds
            } else if sequence {
                frame as f64 * 0.05
            } else {
                frame as f64 * simulation_seconds
            };
            // Advance the authoritative skin, volume and strand solvers. Setting only
            // the pose time would show an uncomputed state and freeze secondary motion.
            let started = std::time::Instant::now();
            while model.simulation_time() + 1.0 / 120.0 <= target_time + 1e-9 {
                model.advance(1.0 / 120.0)?;
            }
            println!(
                "SECONDARY SAMPLE: frame={frame} simulated_s={:.6} advance_ms={:.3}",
                model.simulation_time(),
                started.elapsed().as_secs_f64() * 1000.
            );
        } else {
            model.preview_pose(if sequence {
                frame as f64 * 0.05
            } else if face {
                [0., 0.9, 3.][frame as usize]
            } else {
                frame as f64 * 3.
            });
        }
        let started = std::time::Instant::now();
        let mesh = if gpu_hair_render {
            model.mesh_without_hair()?
        } else {
            model.mesh()?
        };
        if gpu_hair_render {
            if mesh.vertices().iter().any(|v| v.uv[0] == -7.) {
                return Err("CPU hair emitted in resident GPU path".into());
            }
            println!(
                "GPU BODY STREAM: vertices={} cpu_hair_vertices=0",
                mesh.vertices().len()
            );
        }
        if arguments.iter().any(|a| a == "--gpu-hair-check") {
            if !secondary_motion || model.animation_only {
                return Err("--gpu-hair-check requires physical --secondary-motion".into());
            }
            let input = model.gpu_hair_surface_input()?;
            // Full-density qualification reads one large result. This explicit
            // diagnostic budget does not change interactive readback defaults.
            let _readback_pool = voxy_render::ComputeReadbackPool::configure(
                &device,
                voxy_render::ComputeReadbackLimits {
                    max_bytes: input.bytes().len() as u64,
                    max_buffers: 1,
                },
            )?;
            let program = pollster::block_on(voxy_render::ComputeProgram::new(
                &device,
                voxy_render::FIBER_SURFACE_SHADER,
            ))?;
            let job = program.create_job(&device, input.bytes())?;
            let mut encoder = device.create_command_encoder(&Default::default());
            let dispatch = job.encode(&mut encoder, [input.vertex_count().div_ceil(64), 1, 1])?;
            queue.submit([encoder.finish()]);
            let mut pending = dispatch.begin_read();
            device.poll(wgpu::PollType::wait_indefinitely())?;
            let bytes = pending.try_read()?.ok_or("hair GPU readback pending")?;
            let result = input.output(&bytes)?;
            let cpu: Vec<_> = mesh.vertices().iter().filter(|v| v.uv[0] == -7.).collect();
            if cpu.len() != input.vertex_count() as usize {
                return Err("GPU hair density mismatch".into());
            }
            let mut maximum_error = 0.0_f32;
            for (row, reference) in result.chunks_exact(48).zip(cpu) {
                let words: Vec<f32> = row
                    .chunks_exact(4)
                    .map(|b| f32::from_ne_bytes(b.try_into().unwrap()))
                    .collect();
                let p = Vec3::new(words[0], words[1], words[2]);
                maximum_error = maximum_error.max(p.distance(Vec3::from_array(reference.position)));
                if words[3..5] != reference.uv
                    || words[5..9] != reference.color
                    || words.iter().any(|v| !v.is_finite())
                    || (Vec3::new(words[9], words[10], words[11]).length() - 1.).abs() > 1e-4
                {
                    return Err("GPU hair surface stream differs from CPU reference".into());
                }
            }
            if maximum_error > 4e-7 {
                return Err(format!("GPU hair position error {maximum_error} m").into());
            }
            println!(
                "GPU HAIR PASS: vertices={} maximum_position_error_m={maximum_error:.9} full_density=true",
                input.vertex_count()
            );
        }
        let mesh = if let Some(path) = option_path("--hand-pose-csv")? {
            if snapshot.is_none() || !hands {
                return Err("--hand-pose-csv requires --hands and --snapshot".into());
            }
            let key = |p: [f32; 3]| p.map(|v| (v * 1e6).round() as i32);
            let mut poses = std::collections::BTreeMap::new();
            for line in std::fs::read_to_string(path)?.lines() {
                let values = line
                    .split(',')
                    .map(str::parse::<f32>)
                    .collect::<Result<Vec<_>, _>>()?;
                if values.len() != 6 || values.iter().any(|v| !v.is_finite()) {
                    return Err("invalid hand pose row".into());
                }
                poses.insert(
                    key([values[0], values[1], values[2]]),
                    [values[3], values[4], values[5]],
                );
            }
            let coordinates = mesh
                .explicit_material_coordinates()
                .ok_or("hand pose needs rest coordinates")?;
            let mut vertices = mesh.vertices().to_vec();
            let mut matched = 0;
            for (vertex, rest) in vertices.iter_mut().zip(coordinates) {
                if let Some(position) = poses.get(&key(*rest)) {
                    vertex.position = *position;
                    matched += 1;
                }
            }
            if matched == 0 {
                return Err("hand pose did not match the loaded model".into());
            }
            println!("HAND POSE: applied {matched} vertices from {path}");
            voxy_render::SceneMesh::new(vertices, mesh.indices().to_vec())?
                .with_material_coordinates(coordinates.to_vec())?
        } else {
            mesh
        };
        let mesh = if hands && arguments.iter().any(|a| a == "--hand-only") {
            let coordinates = mesh
                .explicit_material_coordinates()
                .ok_or("hand view needs rest coordinates")?;
            let indices: Vec<u32> = mesh
                .indices()
                .chunks_exact(3)
                .filter(|face| {
                    face.iter().all(|&index| {
                        let rest = coordinates[index as usize];
                        let p = if rest == [0.; 3] {
                            mesh.vertices()[index as usize].position
                        } else {
                            rest
                        };
                        p[0] > 0.30 && (-0.18..0.12).contains(&p[1])
                    })
                })
                .flatten()
                .copied()
                .collect();
            if indices.is_empty() {
                return Err("hand view has no triangles".into());
            }
            voxy_render::SceneMesh::new(mesh.vertices().to_vec(), indices)?
                .with_material_coordinates(coordinates.to_vec())?
        } else {
            mesh
        };
        if hands || feet {
            if hand_indices.is_empty() {
                return Err("no vertices in close-up region".into());
            }
            let center = sequence_center.unwrap_or_else(|| {
                hand_indices
                    .iter()
                    .map(|&index| Vec3::from_array(mesh.vertices()[index].position))
                    .sum::<Vec3>()
                    / hand_indices.len() as f32
            });
            let center = if foot_detail {
                Vec3::new(0.175, -0.800, 0.100)
            } else {
                center
            };
            let hand_camera = SceneCamera {
                eye: center
                    + if foot_detail {
                        foot_eye_offset
                    } else if feet {
                        Vec3::new(0.12, 0.22, 0.85)
                    } else {
                        Vec3::new(
                            if arguments.iter().any(|a| a == "--palm") {
                                -0.24
                            } else {
                                0.24
                            },
                            0.025,
                            0.20,
                        )
                    },
                target: center,
                up: Vec3::Y,
                projection: SceneProjection::Perspective {
                    vertical_fov: (if foot_detail {
                        35_f32
                    } else if feet {
                        60_f32
                    } else {
                        40_f32
                    })
                    .to_radians(),
                    aspect: 0.75,
                    near: 0.005,
                    far: 10.,
                },
            };
            if feet {
                println!(
                    "FEET CAMERA: {} vertices, center {center:?}",
                    hand_indices.len()
                );
            }
            transform.update(&queue, hand_camera.view_projection()?)?;
            transform.update_view_position(&queue, hand_camera.eye)?;
        } else if pelvic_detail {
            let pelvic_verts: Vec<Vec3> = mesh
                .vertices()
                .iter()
                .filter(|v| (-1.145..=-1.035).contains(&v.uv[0]))
                .map(|v| Vec3::from_array(v.position))
                .collect();
            if pelvic_verts.is_empty() {
                return Err("no pelvic anatomy vertices found on model".into());
            }
            let row_stride = 129usize;
            let region_center = |iv_range: std::ops::RangeInclusive<usize>| -> Vec3 {
                let mut sum = Vec3::ZERO;
                let mut count = 0usize;
                for iv in iv_range {
                    for iu in 40..=88 {
                        if let Some(&p) = pelvic_verts.get(iv * row_stride + iu) {
                            sum += p;
                            count += 1;
                        }
                    }
                }
                if count > 0 {
                    sum / count as f32
                } else {
                    pelvic_verts.iter().copied().sum::<Vec3>() / pelvic_verts.len() as f32
                }
            };
            let perineum_center = region_center(20..=176);
            let vulva_center = region_center(94..=168);
            let anal_center = region_center(14..=56);
            let (eye, target, up, fov_deg) = match pelvic_view.unwrap_or("perineum") {
                "perineum" => (
                    perineum_center + Vec3::new(0.002, -0.096, 0.002),
                    perineum_center,
                    Vec3::Z,
                    48_f32,
                ),
                "vulva" => (
                    vulva_center + Vec3::new(0.002, -0.064, 0.002),
                    vulva_center,
                    Vec3::Z,
                    42_f32,
                ),
                "anal" => (
                    anal_center + Vec3::new(0.002, -0.052, -0.004),
                    anal_center,
                    Vec3::Z,
                    38_f32,
                ),
                "jump-low" => (
                    perineum_center + Vec3::new(0.16, -0.28, 0.30),
                    perineum_center + Vec3::new(0.0, -0.02, 0.0),
                    Vec3::Y,
                    46_f32,
                ),
                _ => {
                    return Err("--pelvic-view must be perineum, vulva, anal, or jump-low".into());
                }
            };
            let pelvic_camera = SceneCamera {
                eye,
                target,
                up,
                projection: SceneProjection::Perspective {
                    vertical_fov: fov_deg.to_radians(),
                    aspect: 0.75,
                    near: 0.003,
                    far: 10.,
                },
            };
            println!(
                "PELVIC CAMERA ({}): {} vertices, target {target:?}, eye {eye:?}",
                pelvic_view.unwrap_or("perineum"),
                pelvic_verts.len(),
            );
            transform.update(&queue, pelvic_camera.view_projection()?)?;
            transform.update_view_position(&queue, pelvic_camera.eye)?;
        }
        let mesh = if opaque_scene.is_some() {
            if let Some((opaque, wet)) =
                mesh.split_material_layer(-2., if no_film_refraction { -7. } else { -6. })?
            {
                if let Some(geometry) = &mut scene_film_geometry {
                    geometry.update(&queue, &wet)?;
                } else {
                    scene_film_geometry = Some(renderer.upload_mesh(&device, &wet)?);
                }
                opaque
            } else {
                scene_film_geometry = None;
                mesh
            }
        } else {
            mesh
        };
        eye.update(&queue, &model.eye_frame(), &mesh)?;
        let mesh = female_eyes::partition_globes(&mesh)?.0;
        geometry.update(&queue, &mesh)?;
        if !gpu_hair_render && let Some(hair_geometry) = &mut hair_geometry {
            let (body, hair) = full_model_worker::partition_hair(&mesh)?;
            geometry.update_index_partition(&queue, &body)?;
            hair_geometry.update_index_partition(&queue, &hair)?;
        }
        mesh_ms.push(started.elapsed().as_secs_f64() * 1000.);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        if let Some(chunks) = &mut resident_hair {
            let frames = model.gpu_hair_surface_frames();
            // Exposure/AO is pose dependent (root/back/low AO + task-191
            // directional self-shadow); refresh it every tick with the frames.
            let exposure = model.gpu_hair_surface_exposure();
            let pose = model.gpu_hair_surface_transform();
            let mut uploaded = 0usize;
            let mut exposure_uploaded = 0usize;
            let mut total_vertices = 0u32;
            for chunk in chunks.iter_mut() {
                let frame_end = chunk.frame_start + chunk.input.frame_count();
                let chunk_frames = &frames[chunk.frame_start..frame_end];
                let input_base = chunk.input.bytes().as_ptr() as usize;
                let bytes = chunk.input.replace_frames(chunk_frames)?;
                let frames_offset = (bytes.as_ptr() as usize - input_base) as u64;
                uploaded += bytes.len();
                queue.write_buffer(chunk.job.buffer(), frames_offset, bytes);
                let exposure_end = chunk.follower_start + chunk.input.exposure_len();
                let chunk_exposure = &exposure[chunk.follower_start..exposure_end];
                let exposure_offset = chunk
                    .input
                    .exposure_byte_offset()
                    .ok_or("missing resident hair exposure stream")?;
                let exposure_bytes = chunk.input.replace_exposure(chunk_exposure)?;
                exposure_uploaded += exposure_bytes.len();
                queue.write_buffer(chunk.job.buffer(), exposure_offset, exposure_bytes);
                let pose_offset = chunk.input.transform_byte_offset();
                let pose_bytes = chunk.input.replace_transform(pose)?;
                queue.write_buffer(chunk.job.buffer(), pose_offset, pose_bytes);
                chunk.job.encode_step(
                    &mut encoder,
                    [chunk.input.vertex_count().div_ceil(64), 1, 1],
                )?;
                chunk.transfer.encode(&mut encoder);
                total_vertices += chunk.input.vertex_count();
            }
            println!(
                "GPU HAIR DRAW: vertices={total_vertices} chunks={} frame_upload_bytes={uploaded} exposure_upload_bytes={exposure_uploaded} no_geometry_readback=true cpu_hair_poisoned={}",
                chunks.len(),
                arguments.iter().any(|a| a == "--poison-cpu-hair")
            );
        }
        let colour_view = opaque_scene
            .as_ref()
            .map_or(&color, |image| image.texture())
            .create_view(&Default::default());
        let depth_view = depth.create_view(&Default::default());
        let clear = wgpu::Color {
            r: 0.08,
            g: 0.10,
            b: 0.14,
            a: 1.,
        };
        let isolate_eye = arguments.iter().any(|a| a == "--eye-isolate");
        let mut draws = if isolate_eye {
            Vec::new()
        } else {
            vec![SceneDraw {
                geometry: &geometry,
                texture: &texture,
                transform: &transform,
                overlay: false,
            }]
        };
        eye.append_draws(&transform, &mut draws);
        if !isolate_eye && let Some(hair_geometry) = &hair_geometry {
            draws.push(SceneDraw {
                geometry: hair_geometry,
                texture: &texture,
                transform: &transform,
                overlay: false,
            });
        }
        if model.diagnostic_legend_visible() {
            draws.push(SceneDraw {
                geometry: &legend_geometry,
                texture: &texture,
                transform: &legend_transform,
                overlay: true,
            });
        }
        if let Some(scene) = &opaque_scene {
            let wet: Vec<_> = scene_film_geometry
                .iter()
                .map(|geometry| SceneDraw {
                    geometry,
                    texture: scene,
                    transform: &transform,
                    overlay: false,
                })
                .collect();
            let output = color.create_view(&Default::default());
            let multisampled = msaa.as_ref().map(|(color, depth)| {
                (
                    color.create_view(&Default::default()),
                    depth.create_view(&Default::default()),
                )
            });
            renderer.encode_refractive_layers(
                &mut encoder,
                &output,
                &depth_view,
                multisampled.as_ref().map(|(color, depth)| (color, depth)),
                scene,
                clear,
                &draws,
                &wet,
            )?;
        } else if let Some((multisampled_colour, multisampled_depth)) = &msaa {
            renderer.encode_msaa4(
                &mut encoder,
                &multisampled_colour.create_view(&Default::default()),
                &multisampled_depth.create_view(&Default::default()),
                &colour_view,
                clear,
                &draws,
            )?;
        } else {
            renderer.encode(&mut encoder, &colour_view, &depth_view, clear, &draws);
        }
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &color,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(2304),
                    rows_per_image: Some(768),
                },
            },
            color.size(),
        );
        queue.submit([encoder.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        readback.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        device.poll(wgpu::PollType::wait_indefinitely())?;
        rx.recv()??;
        let pixels = readback.slice(..).get_mapped_range()?;
        assert!(
            pixels.chunks_exact(4).filter(|p| p[0] > 70).count() > 1000,
            "body missing from render"
        );
        if sequence {
            image::save_buffer(
                format!("{directory}/{frame:04}.png"),
                &pixels,
                576,
                768,
                image::ColorType::Rgba8,
            )?;
        } else {
            frames.push(pixels.to_vec());
        }
        drop(pixels);
        readback.unmap();
    }
    if let Some(error) = pollster::block_on(scope.pop()) {
        return Err(error.into());
    }
    if let Some(path) = film_state_output {
        let state = model.film.as_ref().unwrap().state_snapshot();
        std::fs::write(path, serde_json::to_vec_pretty(&state)?)?;
        println!("PASS: numerical film checkpoint saved to {path}; body pose/solver not captured");
    }
    mesh_ms.sort_by(f64::total_cmp);
    println!(
        "Mesh update CPU: median {:.2} ms, max {:.2} ms",
        mesh_ms[mesh_ms.len() / 2],
        mesh_ms.last().unwrap()
    );
    if sequence {
        println!("PASS: rendered 120 samples at 0.05 s intervals (0..5.95 s)");
        return Ok(());
    }
    if let Some(path) = snapshot {
        image::save_buffer(path, &frames[0], 576, 768, image::ColorType::Rgba8)?;
        println!("PASS: snapshot saved to {path}");
        return Ok(());
    }
    let mut pixels = Vec::new();
    for y in 0..768 {
        for frame in &frames {
            pixels.extend_from_slice(&frame[y * 2304..(y + 1) * 2304]);
        }
    }
    image::save_buffer(
        if hands {
            "/tmp/voxy-finger-preview.png"
        } else if face {
            "/tmp/voxy-face-preview.png"
        } else if side {
            "/tmp/voxy-female-side-preview.png"
        } else if secondary_motion {
            "/tmp/voxy-jump-physics-preview.png"
        } else {
            "/tmp/voxy-female-preview.png"
        },
        &pixels,
        if face { 1728 } else { 1152 },
        768,
        image::ColorType::Rgba8,
    )?;
    println!(
        "PASS: imported female model rendered in {} poses",
        frames.len()
    );
    Ok(())
}
fn target(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("model target"),
        size: wgpu::Extent3d {
            width: 576,
            height: 768,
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
