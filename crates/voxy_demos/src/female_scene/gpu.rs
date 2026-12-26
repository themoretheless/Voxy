//! GPU resources of the character scene: body and hair geometry, the resident
//! compute paths and the complexion atlas. Recreated after a device loss.
use super::FemaleScene;
use crate::female_complexion::AtlasUpdate;
use crate::female_demo::{FemaleDemo, resident_body::ResidentBody};
use crate::full_model_worker::{Controls, FullModelWorker, partition_hair};
use crate::gpu_hair_solver::GpuHairLinearSolver;
use glam::{Mat4, Vec3};
use voxy_render::{SceneGeometry, SceneMesh, SceneTexture};
use voxy_scene_host::{DemoGpu, DemoResult, DemoView, SceneDemo};

/// One self-contained chunk of the resident GPU hair scatter stream. Large
/// grooms are split so each job/transfer buffer stays below Metal's 128 MiB
/// storage-binding limit; every chunk writes to `vertex_base + local_vertex`
/// in the shared draw geometry, so density and parity are preserved.
#[derive(Debug)]
pub(super) struct ResidentHairChunk {
    pub(super) input: voxy_render::FiberSurfaceInput,
    pub(super) job: voxy_render::ComputeJob,
    pub(super) transfer: voxy_render::FiberSurfaceTransfer,
    pub(super) frame_start: usize,
    pub(super) follower_start: usize,
    pub(super) vertex_base: u32,
}
#[derive(Debug)]
pub(super) struct ResidentHair {
    pub(super) chunks: Vec<ResidentHairChunk>,
    pub(super) view: Option<voxy_render::SceneTubeView>,
    pub(super) visible: bool,
    pub(super) dirty: bool,
}

/// Optional asynchronous tail audit; absent from the normal rendering path.
#[derive(Debug)]
pub(super) struct SurfaceLightAudit {
    pub(super) buffer: wgpu::Buffer,
    pub(super) pending: Option<std::sync::mpsc::Receiver<Result<(), wgpu::BufferAsyncError>>>,
}

impl SurfaceLightAudit {
    pub(super) fn poll(&mut self, device: &wgpu::Device) -> DemoResult {
        device.poll(wgpu::PollType::Poll)?;
        if let Some(receiver) = &self.pending {
            match receiver.try_recv() {
                Ok(result) => {
                    result?;
                    let data = self.buffer.slice(..).get_mapped_range()?;
                    let h: [u32; 8] = std::array::from_fn(|i| {
                        u32::from_le_bytes(
                            data[i * 4..i * 4 + 4]
                                .try_into()
                                .expect("four header bytes"),
                        )
                    });
                    eprintln!(
                        "GPU SURFACE LIGHT AUDIT geometry={} admitted={} has_accepted={} generation={} error_estimate={:.8} relative_squared={:.8e}",
                        h[0],
                        h[1],
                        h[2],
                        h[3],
                        f32::from_bits(h[4]),
                        f32::from_bits(h[5])
                    );
                    drop(data);
                    self.buffer.unmap();
                    self.pending = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    }
    pub(super) fn begin(&mut self) {
        let (tx, rx) = std::sync::mpsc::channel();
        self.buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = tx.send(result);
            });
        self.pending = Some(rx);
    }
}

#[derive(Debug)]
pub(super) struct FemaleGpu {
    pub(super) eye: crate::female_eye_surface::FemaleEyeSurface,
    pub(super) cube: SceneGeometry,
    pub(super) body_visible: bool,
    pub(super) worker_view: Option<super::body_view::PublishedBody>,
    /// At most one unpublished-to-GPU snapshot while outside the viewport.
    pub(super) worker_frame: Option<crate::full_model_worker::Frame>,
    pub(super) eye_bounds: Option<voxy_render::SceneBounds>,
    pub(super) eye_visible: bool,
    pub(super) worker_hair_visible: bool,
    pub(super) hair_geometry: Option<SceneGeometry>,
    pub(super) gpu_hair: Option<ResidentHair>,
    pub(super) gpu_secondary: Option<SecondarySurface>,
    pub(super) gpu_body: Option<ResidentBody>,
    pub(super) gpu_surface_light: Option<voxy_render::SurfaceLightFrame>,
    pub(super) gpu_surface_colors: Option<voxy_render::SurfaceColorTransfer>,
    pub(super) gpu_surface_light_audit: Option<SurfaceLightAudit>,
    /// The tail audit copy was encoded into the frame being rendered.
    pub(super) surface_light_audit_encoded: bool,
    pub(super) gpu_secondary_reference: Vec<[f32; 4]>,
    pub(super) gpu_secondary_last_controls: Vec<[f32; 4]>,
    pub(super) gpu_jump_last_palette: Vec<Mat4>,
    /// Controls and palette of the frame being rendered; kept once it is presented.
    pub(super) gpu_controls: Option<Vec<[f32; 4]>>,
    pub(super) gpu_jump_palette: Option<Vec<Mat4>>,
    pub(super) film_layer: Option<SceneGeometry>,
    pub(super) optical_frames: u64,
    pub(super) film_mass_checks: u64,
    pub(super) film_mass_max_relative_error: f64,
    pub(super) overlay: SceneGeometry,
    pub(super) legend_labels: Vec<[&'static str; 3]>,
    pub(super) material_creases: Vec<f32>,
    pub(super) atlas_update: AtlasUpdate,
    pub(super) last_view_position: Option<Vec3>,
    /// Shader-consuming hair material constants the opaque hair pipeline was
    /// last compiled for (`HairSurfaceMaterial` with only roughness/cuticle
    /// mapped; geometry/colour fields such as `strand_radius_m` and
    /// `fibre_color_linear` do not trigger a recompile).
    pub(super) hair_material: crate::HairMaterial,
    /// Whether the hair geometry uses the explicit-director (tangent) material.
    pub(super) hair_material_tangent: bool,
    /// Whether the combined prelit mesh (`cube`) carries the hair material
    /// response (`female_material.wgsl` composed for this material). False for
    /// dedicated/composed hair paths (`hair_geometry`) and GPU-secondary/film
    /// previews whose combined geometry is not owned here.
    pub(super) hair_material_prelit: bool,
    pub(super) ribbons: Option<RibbonState>,
}

#[derive(Debug)]
pub(super) struct RibbonState {
    pub worker_pose: Option<crate::full_model_worker::PublishedGroom>,
    pub transfer: Option<voxy_render::SceneRibbonTransfer>,
    pub pending: bool,
    pub samples: Vec<voxy_render::SceneRibbonSample>,
    /// Single-use body from this pose's physical walk step, if available.
    pub gait_body: Option<voxy_render::SceneMesh>,
    pub density: crate::female_hair::RibbonDensity,
    pub detail: crate::female_hair::RibbonDetail,
    pub resident: crate::female_hair::RibbonDetail,
    pub bounds: crate::female_hair::RibbonBounds,
    pub visible: bool,
    pub dirty: bool,
    pub posed: bool,
    pub transform: voxy_render::SceneTransform,
    pub preset: crate::hair_parameters::HairParameters,
    pub body: crate::body_parameters::BodyParameters,
}

impl FemaleGpu {
    /// Recompiles the opaque hair material when the active preset changed a
    /// shader-consuming constant (`roughness`/`cuticle`, or AO strength if it
    /// were overridden). Compares the derived [`crate::HairMaterial`], not the
    /// raw `HairSurfaceMaterial`, so geometry/colour-only changes
    /// (`strand_radius_m`, `fibre_color_linear`) and preset name/JSON churn do
    /// not recompile. Called before each frame so live preset reloads take
    /// effect without rebuilding geometry; no-op when equal.
    pub(super) fn sync_hair_material(
        &mut self,
        female: &FemaleDemo,
        scene: &voxy_render::SceneRenderer,
        device: &wgpu::Device,
    ) -> DemoResult {
        let surface = female.hair_surface_material();
        let material = crate::HairMaterial::from_surface_material(&surface);
        if material == self.hair_material {
            return Ok(());
        }
        let variant = if self.ribbons.is_some() {
            "ribbons"
        } else if self.hair_material_tangent {
            "tangent"
        } else if self.hair_material_prelit {
            "prelit"
        } else {
            "base"
        };
        let shader = if self.ribbons.is_some() {
            crate::female_hair::ribbon_shader(&material)
        } else if self.hair_material_tangent {
            crate::hair_material_tangent_shader_with_params(&material)
        } else if self.hair_material_prelit {
            crate::female_prelit_shader_with_params(&material)
        } else {
            crate::hair_material_shader_with_params(&material)
        };
        if self.hair_material_prelit {
            // Combined prelit mesh (`hair_constructor`/default female_render):
            // recompile the opaque material so roughness/cuticle/AO changes in
            // the active preset update the analytic prelit hair response.
            pollster::block_on(scene.set_geometry_opaque_shader(device, &mut self.cube, &shader))?;
            eprintln!(
                "HAIR MATERIAL recompiled roughness={:.3} cuticle={:.3} variant={variant}",
                surface.roughness, surface.cuticle
            );
        } else if let Some(hair) = &mut self.hair_geometry {
            pollster::block_on(scene.set_geometry_opaque_shader(device, hair, &shader))?;
            eprintln!(
                "HAIR MATERIAL recompiled roughness={:.3} cuticle={:.3} variant={variant}",
                surface.roughness, surface.cuticle
            );
        }
        self.hair_material = material;
        Ok(())
    }
}

/// Which resident GPU paths this run uses, from the environment and the model.
#[derive(Clone, Copy, Debug)]
struct Plan {
    secondary: bool,
    async_full: bool,
    body: bool,
    surface_light: bool,
    hair: bool,
}

impl Plan {
    fn ribbons(self, female: &FemaleDemo) -> bool {
        // The synchronous secondary preview admits only rigid hair. Its head
        // transform is the same jump joint and support bob as the skin pass.
        // A separate draw avoids skinning millions of rigid hair vertices.
        std::env::var_os("VOXY_DISABLE_HAIR_RIBBONS").is_none()
            && !self.hair
            && (!self.async_full || female.hair_parameter_file.is_none())
            && (!self.secondary || !female.simulate_hair)
            && female.film.is_none()
    }

    fn new(female: &FemaleDemo, secondary: bool) -> DemoResult<Self> {
        let async_full = std::env::var_os("VOXY_ASYNC_FULL").is_some();
        let body = std::env::var_os("VOXY_GPU_BODY").is_some();
        let surface_light = std::env::var_os("VOXY_GPU_SURFACE_LIGHT").is_some();
        if body && (async_full || secondary || surface_light) {
            return Err(
                "GPU body currently requires synchronous physical stance with CPU surface lighting"
                    .into(),
            );
        }
        if surface_light && (async_full || secondary) {
            return Err("authored light-normal frame ownership for async/GPU-secondary combinations is not qualified yet".into());
        }
        if surface_light
            && std::env::var("VOXY_FACE_EXPERIMENTAL_TRANSMISSION").as_deref() == Ok("1")
        {
            return Err(
                "GPU surface lighting additive experimental transmission is not qualified yet"
                    .into(),
            );
        }
        let hair = (body || async_full || std::env::var_os("VOXY_RESIDENT_HAIR").is_some())
            && std::env::var_os("VOXY_DISABLE_GPU_HAIR").is_none()
            && female.face_parameters == crate::face_parameters::FaceParameters::default()
            && female.film.is_none()
            && female.simulate_hair;
        Ok(Self {
            secondary,
            async_full,
            body,
            surface_light,
            hair,
        })
    }
}

#[derive(Debug)]
struct BodyGeometry {
    cube: SceneGeometry,
    hair_geometry: Option<SceneGeometry>,
    gpu_hair: Option<ResidentHair>,
}

fn resident_hair_geometry(
    female: &FemaleDemo,
    plan: Plan,
    gpu: &DemoGpu<'_>,
    mesh: &SceneMesh,
    body: &SceneMesh,
) -> DemoResult<BodyGeometry> {
    let (_, indices) = partition_hair(mesh).map_err(std::io::Error::other)?;
    let mut hair = gpu.scene.upload_compute_tangent_mesh(
        gpu.device,
        mesh,
        &female.gpu_hair_vertex_tangents(mesh)?,
    )?;
    hair.update_index_partition(gpu.queue, &indices)?;
    drop(indices);
    let hair_shader = crate::hair_material_tangent_shader(&female.hair_surface_material());
    pollster::block_on(
        gpu.scene
            .set_geometry_opaque_shader(gpu.device, &mut hair, &hair_shader),
    )?;
    let input = female.gpu_hair_surface_input()?;
    let base = mesh
        .vertices()
        .iter()
        .position(|v| v.uv[0] == -7.)
        .ok_or("missing full hair surface")?;
    let total_vertices = input.vertex_count();
    let chunk_inputs = input.split_chunks(voxy_render::FIBER_SURFACE_CHUNK_BYTES)?;
    let program = pollster::block_on(voxy_render::ComputeProgram::new(
        gpu.device,
        voxy_render::FIBER_SURFACE_SHADER,
    ))?;
    let pose = female.gpu_hair_surface_transform();
    let view = pollster::block_on(voxy_render::SceneTubeView::new(
        gpu.device,
        &mut hair,
        &input,
        base as u32,
        pose,
    ));
    let mut chunks = Vec::with_capacity(chunk_inputs.len());
    let mut frame_start = 0usize;
    let mut follower_start = 0usize;
    let mut vertex_start = 0u32;
    for mut chunk in chunk_inputs {
        chunk.replace_transform(pose)?;
        let frame_count = chunk.frame_count();
        let follower_count = chunk.exposure_len();
        let vertex_count = chunk.vertex_count();
        let vertex_base = base as u32 + vertex_start;
        let job = program.create_job(gpu.device, chunk.bytes())?;
        let transfer = pollster::block_on(voxy_render::FiberSurfaceTransfer::new_with_tangents(
            gpu.device,
            &hair,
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
            vertex_base,
        });
        frame_start += frame_count;
        follower_start += follower_count;
        vertex_start += vertex_count;
    }
    if vertex_start != total_vertices {
        return Err("resident GPU hair chunk vertices mismatch".into());
    }
    eprintln!(
        "FULL MODEL GPU HAIR initialized vertices={} resident=true chunks={} first_vertex_base={}",
        total_vertices,
        chunks.len(),
        chunks.first().map_or(0, |chunk| chunk.vertex_base)
    );
    // The worker may take several presents to publish its first frame.
    // Do not draw the globes twice in the meantime.
    let cube = if plan.surface_light || plan.body {
        gpu.scene.upload_compute_mesh(gpu.device, body)?
    } else {
        gpu.scene.upload_mesh(gpu.device, body)?
    };
    Ok(BodyGeometry {
        cube,
        hair_geometry: Some(hair),
        gpu_hair: Some(ResidentHair {
            chunks,
            view,
            visible: female.show_hair,
            dirty: true,
        }),
    })
}

fn async_partitions(
    plan: Plan,
    female: &FemaleDemo,
    gpu: &DemoGpu<'_>,
    mesh: &SceneMesh,
) -> DemoResult<BodyGeometry> {
    let (body, hair) = partition_hair(mesh).map_err(std::io::Error::other)?;
    let mut partitions = if plan.surface_light {
        gpu.scene
            .upload_compute_shared_mesh_partitions(gpu.device, mesh)?
    } else {
        gpu.scene.upload_shared_mesh_partitions(gpu.device, mesh)?
    };
    let mut hair_owner = partitions.pop().unwrap();
    let mut body_owner = partitions.pop().unwrap();
    body_owner.update_index_partition(gpu.queue, &body)?;
    hair_owner.update_index_partition(gpu.queue, &hair)?;
    let hair_shader = crate::hair_material_shader(&female.hair_surface_material());
    pollster::block_on(gpu.scene.set_geometry_opaque_shader(
        gpu.device,
        &mut hair_owner,
        &hair_shader,
    ))?;
    Ok(BodyGeometry {
        cube: body_owner,
        hair_geometry: Some(hair_owner),
        gpu_hair: None,
    })
}

fn body_geometry(
    female: &FemaleDemo,
    plan: Plan,
    gpu: &DemoGpu<'_>,
    mesh: &SceneMesh,
) -> DemoResult<BodyGeometry> {
    if plan.async_full && !plan.ribbons(female) {
        return async_partitions(plan, female, gpu, mesh);
    }
    let cube = if plan.secondary {
        gpu.scene
            .upload_mesh(gpu.device, &SceneMesh::quad([1.; 4]))?
    } else if plan.surface_light || plan.body {
        gpu.scene.upload_compute_mesh(gpu.device, mesh)?
    } else {
        gpu.scene.upload_mesh(gpu.device, mesh)?
    };
    Ok(BodyGeometry {
        cube,
        hair_geometry: None,
        gpu_hair: None,
    })
}

fn resident_body(
    female: &FemaleDemo,
    plan: Plan,
    gpu: &DemoGpu<'_>,
    mesh: &SceneMesh,
    cube: &SceneGeometry,
) -> DemoResult<Option<ResidentBody>> {
    if !plan.body {
        return Ok(None);
    }
    let body = ResidentBody::new(gpu.device, gpu.queue, gpu.scene, female, mesh, cube)?;
    eprintln!(
        "FULL MODEL GPU BODY initialized: resident rig + shell; CPU face details and physics retained"
    );
    Ok(Some(body))
}

#[derive(Debug)]
pub(super) struct SecondarySurface {
    pub(super) surface: voxy_render::SurfaceDeformation,
    pub(super) view: super::skin_view::SecondaryView,
}

fn secondary_deformation(
    female: &FemaleDemo,
    plan: Plan,
    gpu: &DemoGpu<'_>,
    mesh: &SceneMesh,
) -> DemoResult<(Option<SecondarySurface>, Vec<[f32; 4]>)> {
    if !plan.secondary {
        return Ok((None, Vec::new()));
    }
    let (offsets, weights, count) = female.gpu_secondary_binding(mesh.vertices().len())?;
    eprintln!(
        "GPU SECONDARY preview: {} vertices; neutral initial facial pose and baked initial irradiance; same nonlinear tissue simulation",
        mesh.vertices().len()
    );
    let mut deformation = gpu
        .scene
        .prepare_surface_deformation(gpu.device, mesh, &offsets, &weights, count)?;
    deformation.set_deforming_normal_prefix(female.gpu_secondary_body_vertices())?;
    let palette = female.gpu_jump_palette();
    let skin = female.gpu_secondary_jump_weights(mesh.vertices().len());
    let trailing = 3;
    deformation.enable_rigid_skinning(
        gpu.device,
        mesh.authored_normals()
            .ok_or("jump GPU source lacks normals")?,
        &skin,
        palette.len() as u32,
        Some(trailing),
    )?;
    deformation.upload_rigid_pose(gpu.queue, &palette)?;
    let reference = female.gpu_secondary_controls();
    deformation.update_controls(gpu.queue, &vec![[0.; 4]; reference.len()])?;
    let motion = super::skin_view::Motion::new(&offsets, &weights);
    let view = super::skin_view::SecondaryView::new(mesh, skin.len(), trailing as usize, motion);
    Ok((
        Some(SecondarySurface {
            surface: deformation,
            view,
        }),
        reference,
    ))
}

fn surface_light(
    female: &FemaleDemo,
    plan: Plan,
    gpu: &DemoGpu<'_>,
    mesh: &SceneMesh,
    target: &SceneGeometry,
) -> DemoResult<Option<voxy_render::SurfaceLightFrame>> {
    if !plan.surface_light {
        return Ok(None);
    }
    let count = female.gpu_secondary_body_vertices() as usize;
    let triangles: Vec<_> = mesh
        .indices()
        .chunks_exact(3)
        .filter(|t| t.iter().all(|i| (*i as usize) < count))
        .map(|t| [t[0], t[1], t[2]])
        .collect();
    let settings = voxy_render::SurfaceLightFrameSettings {
        key_direction: crate::female_transmission::key_direction().to_array(),
        key_weight: 0.6,
        fill_direction: [0.8, 0.2, 0.5],
        fill_weight: 0.2,
        ambient: 0.2,
        albedo: [0.72, 0.46, 0.34, 1.],
        surface_fraction: female
            .face_parameters
            .value("skin_surface_light")
            .unwrap_or(0.35),
        radii: [0.002, 0.001, 0.0005],
    };
    let light = pollster::block_on(voxy_render::SurfaceLightFrame::new_with_reference_normals(
        gpu.device,
        target,
        &triangles,
        settings,
        &female.surface_light_normals(),
    ))?;
    eprintln!(
        "GPU SURFACE LIGHT initialized vertices={count} triangles={} CPU_authored_normals=true CPU_reference_retained={}",
        triangles.len(),
        std::env::var_os("VOXY_GPU_SURFACE_LIGHT_CPU_REFERENCE").is_some()
    );
    Ok(Some(light))
}

fn surface_colors(
    female: &FemaleDemo,
    plan: Plan,
    gpu: &DemoGpu<'_>,
    cube: &SceneGeometry,
    inherited_colors: &[voxy_render::SurfaceColorBinding],
) -> DemoResult<Option<voxy_render::SurfaceColorTransfer>> {
    if !plan.surface_light || inherited_colors.is_empty() {
        return Ok(None);
    }
    let transfer = pollster::block_on(voxy_render::SurfaceColorTransfer::new(
        gpu.device,
        cube,
        female.gpu_secondary_body_vertices(),
        inherited_colors,
    ))?;
    eprintln!(
        "GPU SURFACE COLORS inherited_bindings={}",
        inherited_colors.len()
    );
    Ok(Some(transfer))
}

fn surface_light_audit(device: &wgpu::Device, enabled: bool) -> Option<SurfaceLightAudit> {
    (enabled && std::env::var_os("VOXY_GPU_SURFACE_LIGHT_AUDIT").is_some()).then(|| {
        SurfaceLightAudit {
            buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("surface light tail audit"),
                size: 32,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            }),
            pending: None,
        }
    })
}

fn complexion_atlas(female: &FemaleDemo, gpu: &DemoGpu<'_>) -> DemoResult<SceneTexture> {
    Ok(gpu.scene.upload_texture_with_sampling(
        gpu.device,
        gpu.queue,
        crate::female_complexion::WIDTH,
        crate::female_complexion::SIZE,
        &crate::female_complexion::atlas_for_parameters(&female.face_parameters),
        voxy_render::TextureSampling {
            min_filter: voxy_render::TextureFilter::Linear,
            mag_filter: voxy_render::TextureFilter::Linear,
            ..Default::default()
        },
    )?)
}

struct InitialSurfaces {
    eye: crate::female_eye_surface::FemaleEyeSurface,
    eye_bounds: Option<voxy_render::SceneBounds>,
    worker_view: Option<super::body_view::PublishedBody>,
    source: SceneMesh,
    combined: Option<SceneMesh>,
}
impl InitialSurfaces {
    fn new(
        gpu: &DemoGpu<'_>,
        female: &FemaleDemo,
        mesh: SceneMesh,
        plan: Plan,
        use_ribbons: bool,
    ) -> DemoResult<Self> {
        // partition_globes retains every vertex of its input. Avoid
        // duplicating millions of unrelated hair vertices into the eye
        // allocation. A separate resident shell also uses this same pose.
        let (source, mut combined) = if use_ribbons {
            (mesh, None)
        } else {
            (female.mesh_without_hair()?, Some(mesh))
        };
        let eye_frame = female.eye_frame();
        let mut eye = crate::female_eye_surface::FemaleEyeSurface::new(
            gpu.scene,
            gpu.device,
            gpu.queue,
            &eye_frame,
            std::env::var_os("VOXY_EYE_DIRECTIONAL").is_some(),
        )?;
        eye.shade(
            &eye_frame,
            &source,
            crate::female_eye_occlusion::Quality::REALTIME,
        );
        eye.pose(gpu.queue, &eye_frame)?;

        let worker_view = plan.async_full.then(|| {
            super::body_view::PublishedBody::initial(
                &source,
                combined.as_ref().filter(|_| !plan.hair),
            )
        });
        let mut source = source;
        // The generated eyes replace the legacy globes, which still ride in the mesh.
        source.take_layer(|v| crate::female_eyes::is_eye_uv(v.uv))?;
        let eye_bounds = Some(crate::female_eye_surface::FemaleEyeSurface::bounds(
            &eye_frame,
        ));
        if !plan.hair
            && let Some(surface) = &mut combined
        {
            surface.take_layer(|v| crate::female_eyes::is_eye_uv(v.uv))?;
        }
        Ok(Self {
            eye,
            eye_bounds,
            worker_view,
            source,
            combined,
        })
    }
}

fn initial_surface(
    female: &FemaleDemo,
    plan: Plan,
    use_ribbons: bool,
) -> DemoResult<(SceneMesh, Vec<voxy_render::SurfaceColorBinding>)> {
    let mut inherited_colors = Vec::new();
    let mesh = if plan.surface_light {
        // Only body geometry and its inherited colours need this pass.
        let (mesh, bindings) =
            female.mesh_with_gpu_light_bindings(!use_ribbons && (female.show_hair || plan.hair))?;
        inherited_colors = bindings;
        mesh
    } else if use_ribbons {
        female.mesh_without_hair()?
    } else if plan.hair {
        female.mesh_with_full_hair()?
    } else {
        female.mesh()?
    };
    Ok((mesh, inherited_colors))
}

impl FemaleScene {
    fn create_ribbons(
        &self,
        gpu: &DemoGpu<'_>,
        hair_material: &crate::HairMaterial,
        worker: bool,
    ) -> DemoResult<(SceneGeometry, RibbonState)> {
        let female = &self.female;
        let camera = self.camera(DemoView {
            aspect: gpu.size[0] as f32 / gpu.size[1].max(1) as f32,
            object_world: Mat4::IDENTITY,
        });
        let mvp = camera.view_projection()? * female.gpu_hair_surface_transform();
        let detail = if worker {
            Default::default()
        } else {
            female
                .ribbon_detail(mvp, gpu.size, Default::default())
                .unwrap_or_default()
        };
        let (mesh, density) = female.local_ribbon_frame(detail)?;
        let (mut hair, transfer) = RibbonState::upload(
            gpu.scene,
            gpu.device,
            &mesh,
            !worker && female.hair_in_posed_space(),
        )?;
        let shader = crate::female_hair::ribbon_shader(hair_material);
        pollster::block_on(
            gpu.scene
                .set_geometry_opaque_shader(gpu.device, &mut hair, &shader),
        )?;

        Ok((
            hair,
            RibbonState {
                worker_pose: worker.then(|| crate::full_model_worker::PublishedGroom {
                    mesh: None,
                    roots: female.scalp_bounds(),
                    bounds: crate::female_hair::ribbon_bounds(&mesh),
                    transform: female.gpu_hair_surface_transform(),
                }),
                transfer,
                pending: false,
                samples: Vec::new(),
                gait_body: None,
                detail,
                resident: detail,
                bounds: crate::female_hair::ribbon_bounds(&mesh),
                visible: female.show_hair,
                dirty: false,
                posed: female.hair_in_posed_space(),
                density,
                transform: gpu.scene.create_transform(gpu.device, Mat4::IDENTITY)?,
                preset: female.hair_parameters().clone(),
                body: female.body_parameters,
            },
        ))
    }
}

impl FemaleScene {
    /// Creates every GPU resource of the scene and returns the complexion atlas.
    fn prepare_backend(&mut self, gpu: &mut DemoGpu<'_>) -> DemoResult {
        if self.use_gpu_secondary {
            eprintln!(
                "GPU SECONDARY resolution={}x{} MSAA4={}",
                gpu.size[0],
                gpu.size[1],
                std::env::var_os("VOXY_GPU_SECONDARY_MSAA").is_some()
            );
        }
        // The render host owns the device; physics receives its existing backend.
        // Keep qualification explicit until coupled dynamic GPU admission passes.
        if std::env::var_os("VOXY_GPU_HAIR_PHYSICS").is_some() {
            self.hair_solver = Some(pollster::block_on(GpuHairLinearSolver::new_coupled(
                gpu.device, gpu.queue,
            ))?);
        }
        pollster::block_on(
            gpu.scene
                .reload_shader(gpu.device, crate::female_eyes::MATERIAL_SHADER),
        )?;
        Ok(())
    }

    pub(super) fn create_gpu(&mut self, mut gpu: DemoGpu<'_>) -> DemoResult<SceneTexture> {
        self.prepare_backend(&mut gpu)?;
        let female = &self.female;
        let plan = Plan::new(female, self.use_gpu_secondary)?;
        let use_ribbons = plan.ribbons(female);
        let (mesh, inherited_colors) = initial_surface(female, plan, use_ribbons)?;
        let surfaces = InitialSurfaces::new(&gpu, female, mesh, plan, use_ribbons)?;
        let InitialSurfaces {
            eye,
            eye_bounds,
            worker_view,
            source,
            combined,
        } = surfaces;
        let mesh = combined.as_ref().unwrap_or(&source);
        let BodyGeometry {
            mut cube,
            mut hair_geometry,
            gpu_hair,
        } = if plan.hair {
            resident_hair_geometry(female, plan, &gpu, mesh, &source)?
        } else {
            body_geometry(female, plan, &gpu, mesh)?
        };
        let mesh = if plan.hair { &source } else { mesh };
        let gpu_body = resident_body(female, plan, &gpu, mesh, &cube)?;
        let (gpu_secondary, gpu_secondary_reference) =
            secondary_deformation(female, plan, &gpu, mesh)?;
        let light_target = gpu_secondary
            .as_ref()
            .map_or(&cube, |deformation| deformation.surface.geometry());
        let gpu_surface_light = surface_light(female, plan, &gpu, mesh, light_target)?;
        let gpu_surface_colors = surface_colors(female, plan, &gpu, &cube, &inherited_colors)?;
        let gpu_surface_light_audit = surface_light_audit(gpu.device, gpu_surface_light.is_some());
        let legend_labels = female.diagnostic_legend_labels();
        let overlay = gpu
            .scene
            .upload_mesh(gpu.device, &crate::diagnostic_legend::mesh(&legend_labels)?)?;
        let texture = complexion_atlas(female, &gpu)?;
        let hair_material =
            crate::HairMaterial::from_surface_material(&female.hair_surface_material());
        let ribbons = if use_ribbons {
            let (hair, state) = self.create_ribbons(&gpu, &hair_material, plan.async_full)?;
            hair_geometry = Some(hair);
            Some(state)
        } else {
            None
        };
        let hair_material_tangent = gpu_hair.is_some();
        // Plain combined-mesh path (hair_constructor/FemaleScene::animation,
        // default female_render): compose the prelit hair material response.
        // Dedicated hair paths set the composed BSDF on `hair_geometry`; GPU
        // secondary/film previews own their deformed/film geometry and are not
        // composed here.
        let hair_material_prelit = !use_ribbons
            && !plan.hair
            && !plan.async_full
            && !plan.secondary
            && !plan.surface_light
            && !plan.body;
        if hair_material_prelit {
            let prelit = crate::female_prelit_shader_with_params(&hair_material);
            pollster::block_on(
                gpu.scene
                    .set_geometry_opaque_shader(gpu.device, &mut cube, &prelit),
            )?;
        }
        self.gpu = Some(FemaleGpu {
            eye,
            body_visible: true,
            worker_view,
            worker_frame: None,
            eye_bounds,
            eye_visible: true,
            worker_hair_visible: true,
            cube,
            hair_geometry,
            gpu_hair,
            gpu_secondary,
            gpu_body,
            gpu_surface_light,
            gpu_surface_colors,
            gpu_surface_light_audit,
            surface_light_audit_encoded: false,
            gpu_secondary_last_controls: vec![[0.; 4]; gpu_secondary_reference.len()],
            gpu_jump_last_palette: Vec::new(),
            gpu_secondary_reference,
            gpu_controls: None,
            gpu_jump_palette: None,
            film_layer: None,
            optical_frames: 0,
            film_mass_checks: 0,
            film_mass_max_relative_error: 0.,
            overlay,
            legend_labels,
            material_creases: female.face_parameters.material_signature(),
            atlas_update: AtlasUpdate::default(),
            last_view_position: None,
            hair_material,
            hair_material_tangent,
            hair_material_prelit,
            ribbons,
        });
        self.start_full_model_worker(gpu.paused)?;
        Ok(texture)
    }

    /// Moves the simulation to the background worker and keeps a view replica here.
    fn start_full_model_worker(&mut self, paused: bool) -> DemoResult {
        if self.full_model_worker.is_some() || std::env::var_os("VOXY_ASYNC_FULL").is_none() {
            return Ok(());
        }
        use crate::full_model_worker::HairOutput;
        let mut view = self.female.background_view_replica()?;
        let output = if self.gpu.as_ref().is_some_and(|gpu| gpu.gpu_hair.is_some()) {
            HairOutput::Scatter
        } else if self.gpu.as_ref().is_some_and(|gpu| gpu.ribbons.is_some()) {
            HairOutput::Ribbons
        } else {
            HairOutput::Combined
        };
        // The facade provides topology and material only, never a pose.
        if output != HairOutput::Combined && view.hair_parameters() != self.female.hair_parameters()
        {
            view.set_hair_parameters(self.female.hair_parameters().clone())?;
        }
        let controls = Controls::capture(&view, paused);
        let simulation = std::mem::replace(&mut self.female, view);
        self.full_model_worker = Some(FullModelWorker::for_scene(
            simulation,
            controls,
            output,
            self.hair_solver.take(),
        )?);
        Ok(())
    }
}
