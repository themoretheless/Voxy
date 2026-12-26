//! Per-frame uploads, draw list and compute encoding of the character scene.
use super::FemaleScene;
use super::gpu::FemaleGpu;
use crate::female_demo::FemaleDemo;
use crate::full_model_worker::{Controls, Frame};
use std::time::Instant;
use voxy_render::{RendererError, SceneDraw, SceneError, SceneMesh};
use voxy_scene_host::{DemoFrame, DemoResult, FrameParts, Presented, SharedDraw};

/// Upload current-pose frames, per-follower exposure/AO and the object pose to
/// every resident hair chunk (each buffer stays below the storage-binding
/// limit). Exposure is pose dependent (root/back/low AO + task-191 directional
/// self-shadow), so it must be refreshed every tick alongside the frames.
fn upload_resident_hair_streams(
    gpu: &mut super::gpu::ResidentHair,
    queue: &wgpu::Queue,
    frames: &[voxy_render::FiberSurfaceFrame],
    exposure: &[f32],
    pose: glam::Mat4,
) -> DemoResult<(usize, usize)> {
    let mut frame_uploaded = 0usize;
    let mut exposure_uploaded = 0usize;
    for chunk in &mut gpu.chunks {
        let frame_end = chunk.frame_start + chunk.input.frame_count();
        let chunk_frames = frames
            .get(chunk.frame_start..frame_end)
            .ok_or("missing solved GPU hair frames")?;
        let input_base = chunk.input.bytes().as_ptr() as usize;
        let bytes = chunk.input.replace_frames(chunk_frames)?;
        let frames_offset = (bytes.as_ptr() as usize - input_base) as u64;
        frame_uploaded += bytes.len();
        queue.write_buffer(chunk.job.buffer(), frames_offset, bytes);
        let exposure_end = chunk.follower_start + chunk.input.exposure_len();
        let chunk_exposure = exposure
            .get(chunk.follower_start..exposure_end)
            .ok_or("missing solved GPU hair exposure")?;
        let exposure_offset = chunk
            .input
            .exposure_byte_offset()
            .ok_or("missing resident GPU hair exposure stream")?;
        let exposure_bytes = chunk.input.replace_exposure(chunk_exposure)?;
        exposure_uploaded += exposure_bytes.len();
        queue.write_buffer(chunk.job.buffer(), exposure_offset, exposure_bytes);
        let pose_offset = chunk.input.transform_byte_offset();
        let pose_bytes = chunk.input.replace_transform(pose)?;
        queue.write_buffer(chunk.job.buffer(), pose_offset, pose_bytes);
    }
    Ok((frame_uploaded, exposure_uploaded))
}

impl FemaleGpu {
    /// Replaces the shared texture when the complexion atlas was rebuilt.
    fn poll_atlas(&mut self, female: &FemaleDemo, frame: &mut DemoFrame<'_>) -> DemoResult {
        if let Some((creases, pixels)) = self
            .atlas_update
            .poll(&self.material_creases, &female.face_parameters)?
        {
            *frame.texture = frame.scene.upload_texture_with_sampling(
                frame.device,
                frame.queue,
                crate::female_complexion::WIDTH,
                crate::female_complexion::SIZE,
                &pixels,
                voxy_render::TextureSampling {
                    min_filter: voxy_render::TextureFilter::Linear,
                    mag_filter: voxy_render::TextureFilter::Linear,
                    ..Default::default()
                },
            )?;
            self.material_creases = creases;
        }
        Ok(())
    }

    /// Solved positions are much smaller than the rotated directors,
    /// exposure stream and expanded mesh. Decide whether to upload those
    /// inputs only after projecting the current solved pose.
    fn select_hair(
        &mut self,
        female: &FemaleDemo,
        frame: &DemoFrame<'_>,
        new_pose: Option<(&[voxy_render::FiberSurfaceFrame], glam::Mat4)>,
    ) -> DemoResult {
        // Re-evaluate on every camera change, including frames with no
        // new worker result. A hidden pose remains dirty until revealed.
        if let Some(gpu) = &mut self.gpu_hair {
            if let Some((frames, pose)) = new_pose {
                if let Some(view) = &mut gpu.view {
                    view.refresh(frames, pose)?;
                }
                gpu.dirty = true;
            }
            // GPU publications always include the full simulation streams,
            // even if the worker processed an older hide command.
            gpu.visible = female.show_hair;
            if gpu.visible
                && let Some(view) = &mut gpu.view
            {
                let geometry = self.hair_geometry.as_mut().ok_or("missing resident hair")?;
                gpu.visible = view.select(
                    frame.queue,
                    geometry,
                    frame.camera,
                    frame.object_world,
                    frame.size,
                )?;
            }
        }
        Ok(())
    }
    fn prepare_worker_frame(
        &mut self,
        worker: &mut crate::full_model_worker::FullModelWorker,
        female: &FemaleDemo,
        frame: &DemoFrame<'_>,
        view_position: glam::Vec3,
    ) -> DemoResult {
        let mut upload_started = None;
        match worker.poll_scene(Controls::capture(female, frame.paused)) {
            Ok(Some((published, groom))) => {
                self.worker_view = Some(super::body_view::PublishedBody::new(&published));
                if let Some(state) = &mut self.ribbons {
                    state.worker_pose = Some(groom.ok_or("missing published groom")?);
                }
                let motion = published
                    .hair_frames
                    .as_deref()
                    .map(|f| (f, published.hair_transform));
                self.select_hair(female, frame, motion)?;
                self.worker_frame = Some(published);
            }
            outcome => {
                if let Err(error) = outcome {
                    eprintln!(
                        "Full-model preparation failed; retaining last uploaded pose: {error}"
                    );
                }
                self.select_hair(female, frame, None)?;
            }
        }
        let mvp = frame.camera.view_projection()? * frame.object_world;
        (self.body_visible, self.worker_hair_visible) = self
            .worker_view
            .as_ref()
            .map_or((true, true), |v| v.visible(mvp, frame.size));
        // Legacy partitions share one vertex owner. A visible tail must
        // refresh it even if the entire body lies outside the camera.
        if (self.body_visible
            || (self.worker_hair_visible && female.show_hair)
            || self.gpu_hair.as_ref().is_some_and(|g| g.visible))
            && let Some(pending) = self.worker_frame.take()
        {
            upload_started = Some(Instant::now());
            self.upload_worker_frame(pending, frame.queue)?;
        }
        if let Some(state) = &mut self.ribbons {
            if state.worker_pose.as_ref().is_some_and(|p| p.mesh.is_some()) && female.show_hair {
                upload_started.get_or_insert_with(Instant::now);
            }
            state.prepare_worker(
                female,
                frame,
                view_position,
                self.hair_geometry
                    .as_mut()
                    .ok_or("missing async ribbon geometry")?,
            )?;
        }
        if let Some(started) = upload_started
            && (std::env::var_os("VOXY_PRESENT_PROFILE").is_some()
                || std::env::var_os("VOXY_FRAME_PROFILE").is_some())
        {
            eprintln!(
                "FULL MODEL CPU UPLOAD stage_ms={:.3}",
                started.elapsed().as_secs_f64() * 1000.
            );
        }
        Ok(())
    }

    /// Uploads a frame published by the background full-model worker.
    fn upload_worker_frame(&mut self, mut frame: Frame, queue: &wgpu::Queue) -> DemoResult {
        eprintln!(
            "FULL MODEL WORKER work_ms={:.3} physics_ms={:.3} mesh_ms={:.3} partition_ms={:.3} streams_ms={:.3} skin_solver_ms={:.3} hair_solver_ms={:.3} simulated_s={:.6}",
            frame.work_ms,
            frame.phase_ms[0],
            frame.phase_ms[1],
            frame.phase_ms[2],
            frame.phase_ms[3],
            frame.solver_ms[0],
            frame.solver_ms[1],
            frame.simulation_time
        );
        self.upload_globes(queue, &frame.eye_frame, &mut frame.mesh)?;
        let body_mesh = &frame.mesh;
        if let Some(gpu) = &mut self.gpu_hair {
            let frames = frame
                .hair_frames
                .as_ref()
                .ok_or("missing solved GPU hair frames")?;
            let exposure = frame
                .hair_exposure
                .as_ref()
                .ok_or("missing solved GPU hair exposure")?;
            let (uploaded, exposure_uploaded) =
                upload_resident_hair_streams(gpu, queue, frames, exposure, frame.hair_transform)?;
            self.cube.update(queue, body_mesh)?;
            eprintln!(
                "FULL MODEL GPU HAIR frame body_vertices={} hair_vertices={} chunks={} upload_bytes={uploaded} exposure_bytes={exposure_uploaded} cpu_hair_vertices=0",
                frame.mesh.vertices().len(),
                gpu.chunks
                    .iter()
                    .map(|c| c.input.vertex_count() as usize)
                    .sum::<usize>(),
                gpu.chunks.len()
            );
        } else if self.ribbons.is_some() {
            self.cube.update(queue, body_mesh)?;
        } else {
            self.cube.update_shared_vertex_streams(queue, body_mesh)?;
            // The shared CPU surface still includes the hair partition.
            // Keep only body faces here and emit hair in its own pass.
            let opaque = frame
                .body_indices
                .chunks_exact(3)
                .filter(|tri| {
                    !tri.iter().all(|&i| {
                        crate::female_eyes::is_eye_uv(body_mesh.vertices()[i as usize].uv)
                    })
                })
                .flatten()
                .copied()
                .collect::<Vec<_>>();
            self.cube.update_index_partition(queue, &opaque)?;
            if let Some(hair) = &mut self.hair_geometry {
                hair.update_index_partition(queue, &frame.hair_indices)?;
            }
        }
        Ok(())
    }

    fn select_surfaces(
        &mut self,
        female: &FemaleDemo,
        frame: &DemoFrame<'_>,
        prepared_mesh: Option<SceneMesh>,
    ) -> DemoResult {
        let mvp = frame.camera.view_projection()? * frame.object_world;
        if self.worker_view.is_none() {
            self.body_visible = true;
        }
        if self.gpu_secondary.is_some() {
            // The body deforms on the GPU here, so no posed face reaches the CPU:
            // the eyes follow the head under the occlusion traced at the last upload.
            let eye_frame = female.eye_frame();
            let bounds = crate::female_eye_surface::FemaleEyeSurface::bounds(&eye_frame);
            self.eye_bounds = Some(bounds);
            if voxy_render::VisibilityMode::configured() == voxy_render::VisibilityMode::Off
                || bounds.project(mvp, frame.size).is_some()
            {
                self.eye.pose(frame.queue, &eye_frame)?;
            }
        }
        if let Some(mut mesh) = prepared_mesh {
            // The renderer may deform a resident shell beyond the CPU
            // preview. Cull only a complete current body, including globes.
            if self.gpu_body.is_none() && female.film.is_none() {
                self.body_visible = super::body_view::body_visible(&mesh, mvp, frame.size);
            }
            if self.body_visible {
                self.upload_globes(frame.queue, &female.eye_frame(), &mut mesh)?;
                self.upload_body_mesh(female, &mesh, frame)?;
                if let Some(body) = &self.gpu_body {
                    self.body_visible = super::body_view::shell_visible(
                        &mesh,
                        body.base_vertices(),
                        body.bounds,
                        mvp,
                        frame.size,
                    );
                }
            }
        }
        self.eye_visible = voxy_render::VisibilityMode::configured()
            == voxy_render::VisibilityMode::Off
            || self
                .eye_bounds
                .is_none_or(|b| b.project(mvp, frame.size).is_some());
        self.select_secondary(female, mvp, frame.size);
        if self.gpu_body.is_some() {
            self.body_visible |= self.eye_visible;
        }
        if self.body_visible
            && let Some(light) = &self.gpu_surface_light
        {
            light.upload_reference_normals(frame.queue, &female.surface_light_normals())?;
        }
        Ok(())
    }
    fn select_secondary(&mut self, female: &FemaleDemo, mvp: glam::Mat4, size: [u32; 2]) {
        let Some(secondary) = &self.gpu_secondary else {
            return;
        };
        let controls = female
            .gpu_secondary_controls()
            .iter()
            .zip(&self.gpu_secondary_reference)
            .map(|(p, r)| std::array::from_fn(|k| p[k] - r[k]))
            .collect::<Vec<[f32; 4]>>();
        let palette = female.gpu_jump_palette();
        self.body_visible =
            self.eye_visible || secondary.view.visible(&palette, &controls, mvp, size);
        // A skipped deformation must never be acknowledged as a presented
        // pose. On re-entry compare against the last actual GPU contents.
        self.gpu_controls = self.body_visible.then_some(controls);
        self.gpu_jump_palette = self.body_visible.then_some(palette);
    }

    /// Uploads the resident hair inputs and returns the body mesh without hair.
    fn upload_resident_hair(
        &mut self,
        female: &FemaleDemo,
        frame: &DemoFrame<'_>,
    ) -> DemoResult<Option<SceneMesh>> {
        let frames = female.gpu_hair_surface_frames();
        let pose = female.gpu_hair_surface_transform();
        self.select_hair(female, frame, Some((&frames, pose)))?;
        if let Some(gpu) = &mut self.gpu_hair
            && gpu.visible
        {
            let exposure = female.gpu_hair_surface_exposure();
            upload_resident_hair_streams(gpu, frame.queue, &frames, &exposure, pose)?;
        }
        Ok(Some(female.mesh_without_hair()?))
    }

    /// Drops the legacy globes from the posed body, keeping its vertex IDs, and
    /// poses the generated eyes in their place under the lids of this pose.
    fn upload_globes(
        &mut self,
        queue: &wgpu::Queue,
        eye_frame: &crate::female_generated_eyes::EyeFrame,
        mesh: &mut SceneMesh,
    ) -> DemoResult {
        mesh.take_layer(|v| crate::female_eyes::is_eye_uv(v.uv))?;
        self.eye_bounds = Some(crate::female_eye_surface::FemaleEyeSurface::bounds(
            eye_frame,
        ));
        self.eye.shade(
            eye_frame,
            mesh,
            crate::female_eye_occlusion::Quality::REALTIME,
        );
        self.eye.pose(queue, eye_frame)?;
        Ok(())
    }

    /// Uploads the CPU-prepared body mesh, split into body and film layer when a film exists.
    fn upload_body_mesh(
        &mut self,
        female: &FemaleDemo,
        mesh: &SceneMesh,
        frame: &DemoFrame<'_>,
    ) -> DemoResult {
        if let Some((body, film)) = if female.film.is_some() {
            mesh.split_material_layer(-2., -6.)?
        } else {
            None
        } {
            self.cube.update(frame.queue, &body)?;
            if let Some(layer) = &mut self.film_layer {
                layer.update(frame.queue, &film)?;
            } else {
                self.film_layer = Some(frame.scene.upload_mesh(frame.device, &film)?);
            }
        } else {
            self.film_layer = None;
            if let Some(body) = &mut self.gpu_body {
                self.cube
                    .update_after_deforming_prefix(frame.queue, mesh, body.base_vertices())?;
                body.refresh(frame.queue, female, mesh)?;
            } else {
                self.cube.update(frame.queue, mesh)?;
            }
        }
        Ok(())
    }
}

impl FemaleScene {
    pub(super) fn prepare_frame(&mut self, frame: &mut DemoFrame<'_>) -> DemoResult {
        let Self {
            female,
            full_model_worker,
            gpu,
            ..
        } = self;
        let r = gpu.as_mut().ok_or("character resources are not created")?;
        let staged_lighting = female.resident_surface_light;
        female.resident_surface_light =
            r.gpu_surface_light.as_ref().is_some_and(|light| {
                female.can_use_resident_surface_light(light.surface_fraction())
            }) && std::env::var_os("VOXY_GPU_SURFACE_LIGHT_CPU_REFERENCE").is_none();
        // A watched face preset can change while advancing the solver.
        // Never mix a CPU-lit pose and a resident light update, or vice versa.
        if staged_lighting != female.resident_surface_light
            && let Some(state) = &mut r.ribbons
        {
            state.gait_body = None;
        }
        if let Some(audit) = &mut r.gpu_surface_light_audit {
            audit.poll(frame.device)?;
        }
        r.poll_atlas(female, frame)?;
        r.sync_hair_material(female, frame.scene, frame.device)?;
        let view_position = if r.ribbons.is_some() {
            frame
                .object_world
                .inverse()
                .transform_point3(frame.camera.eye)
        } else {
            female.eye()
        };
        if r.last_view_position != Some(view_position) {
            frame
                .world_transform
                .update_view_position(frame.queue, view_position)?;
            r.last_view_position = Some(view_position);
        }
        let prepared_mesh = if let Some(worker) = full_model_worker {
            r.prepare_worker_frame(worker, female, frame, view_position)?;
            None
        } else if r.gpu_hair.is_some() {
            r.upload_resident_hair(female, frame)?
        } else if let Some(state) = &mut r.ribbons {
            let geometry = r.hair_geometry.as_mut().ok_or("missing ribbon geometry")?;
            state.prepare(female, frame, view_position, geometry, &r.hair_material)?
        } else if r.gpu_secondary.is_none() {
            Some(female.mesh()?)
        } else {
            None
        };
        r.select_surfaces(female, frame, prepared_mesh)?;
        if let Some(started) = frame.trace_started {
            eprintln!(
                "FACE FRAME {} mesh_ready_ms={:.3}",
                frame.frame,
                started.elapsed().as_secs_f64() * 1000.
            );
        }
        let labels = female.diagnostic_legend_labels();
        if labels != r.legend_labels {
            r.overlay
                .update(frame.queue, &crate::diagnostic_legend::mesh(&labels)?)?;
            r.legend_labels = labels;
        }
        Ok(())
    }

    pub(super) fn frame_parts<'a>(
        &'a mut self,
        shared: SharedDraw<'a>,
    ) -> DemoResult<FrameParts<'a>> {
        let female = &self.female;
        let r = self
            .gpu
            .as_mut()
            .ok_or("character resources are not created")?;
        r.surface_light_audit_encoded = false;
        let update_gpu = r
            .gpu_controls
            .as_ref()
            .is_some_and(|controls| controls != &r.gpu_secondary_last_controls)
            || r.gpu_jump_palette
                .as_ref()
                .is_some_and(|palette| palette != &r.gpu_jump_last_palette);
        let body_visible = r.body_visible;
        let light_enabled = body_visible
            && r.gpu_surface_light.as_ref().is_some_and(|light| {
                female.can_use_resident_surface_light(light.surface_fraction())
            });
        let world = |geometry| SceneDraw {
            geometry,
            texture: shared.texture,
            transform: shared.world_transform,
            overlay: false,
        };
        let mut draws = Vec::with_capacity(3);
        if body_visible {
            draws.push(world(
                r.gpu_secondary
                    .as_ref()
                    .map_or(&r.cube, |gpu| gpu.surface.geometry()),
            ));
        }
        if body_visible && r.eye_visible {
            r.eye.append_draws(shared.world_transform, &mut draws);
        }
        if let Some(hair) = &r.hair_geometry {
            if let Some(state) = &r.ribbons {
                if female.show_hair && state.visible {
                    draws.push(SceneDraw {
                        transform: &state.transform,
                        ..world(hair)
                    });
                }
            } else if r
                .gpu_hair
                .as_ref()
                .map_or(r.worker_hair_visible && female.show_hair, |gpu| gpu.visible)
            {
                draws.push(world(hair));
            }
        }
        if female.diagnostic_legend_visible() {
            draws.push(SceneDraw {
                geometry: &r.overlay,
                texture: shared.texture,
                transform: shared.overlay_transform,
                overlay: true,
            });
        }
        let refractive = r.film_layer.iter().map(world).collect();
        let encode = ComputeEncode {
            transfer: r
                .ribbons
                .as_ref()
                .filter(|r| r.pending && r.visible)
                .and_then(|r| r.transfer.as_ref()),
            gpu_body: r.gpu_body.as_mut().filter(|_| body_visible),
            gpu_hair: &mut r.gpu_hair,
            gpu_secondary: r.gpu_secondary.as_ref().map(|gpu| &gpu.surface),
            gpu_controls: &r.gpu_controls,
            gpu_jump_palette: &r.gpu_jump_palette,
            gpu_surface_light: &mut r.gpu_surface_light,
            gpu_surface_colors: &r.gpu_surface_colors,
            gpu_surface_light_audit: &r.gpu_surface_light_audit,
            surface_light_audit_encoded: &mut r.surface_light_audit_encoded,
            update_gpu,
            light_enabled,
        };
        Ok(FrameParts {
            draws,
            refractive,
            prepare: Some(Box::new(move |queue, encoder| encode.run(queue, encoder))),
            custom_pass: None,
        })
    }

    pub(super) fn frame_presented(&mut self, info: Presented) -> DemoResult {
        let r = self
            .gpu
            .as_mut()
            .ok_or("character resources are not created")?;
        if let Some(controls) = r.gpu_controls.take() {
            r.gpu_secondary_last_controls = controls;
            if let Some(palette) = r.gpu_jump_palette.take() {
                r.gpu_jump_last_palette = palette;
            }
        }
        if r.surface_light_audit_encoded
            && let Some(audit) = &mut r.gpu_surface_light_audit
        {
            audit.begin();
        }
        if r.film_layer.is_some() && info.object_active {
            r.optical_frames += 1;
        }
        if info.smoke
            && let Some(film) = self.female.film.as_ref()
        {
            r.film_mass_max_relative_error = r
                .film_mass_max_relative_error
                .max(film.verify_mass_balance(1e-9)?);
            r.film_mass_checks += 1;
        }
        if info.object_active {
            self.female
                .record_presentation(u64::from(info.frame), info.size);
        }
        Ok(())
    }
}

/// Split borrows of the compute state encoded before the scene pass.
struct ComputeEncode<'a> {
    transfer: Option<&'a voxy_render::SceneRibbonTransfer>,
    gpu_body: Option<&'a mut crate::female_demo::resident_body::ResidentBody>,
    gpu_hair: &'a mut Option<super::gpu::ResidentHair>,
    gpu_secondary: Option<&'a voxy_render::SurfaceDeformation>,
    gpu_controls: &'a Option<Vec<[f32; 4]>>,
    gpu_jump_palette: &'a Option<Vec<glam::Mat4>>,
    gpu_surface_light: &'a mut Option<voxy_render::SurfaceLightFrame>,
    gpu_surface_colors: &'a Option<voxy_render::SurfaceColorTransfer>,
    gpu_surface_light_audit: &'a Option<super::gpu::SurfaceLightAudit>,
    surface_light_audit_encoded: &'a mut bool,
    update_gpu: bool,
    light_enabled: bool,
}

impl ComputeEncode<'_> {
    fn run(
        self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
    ) -> Result<(), RendererError> {
        if let Some(transfer) = self.transfer {
            transfer.encode(encoder);
        }
        if let Some(body) = self.gpu_body {
            body.encode(encoder).map_err(RendererError::Scene)?;
        }
        if let Some(hair) = self.gpu_hair
            && hair.visible
        {
            if let Some(view) = &mut hair.view {
                view.encode(encoder);
            }
            if hair.dirty {
                for chunk in &hair.chunks {
                    chunk
                        .job
                        .encode_step(encoder, [chunk.input.vertex_count().div_ceil(64), 1, 1])
                        .map_err(|_| RendererError::Scene(SceneError::InvalidGeometry))?;
                    chunk.transfer.encode(encoder);
                }
                hair.dirty = false;
            }
        }
        if self.update_gpu
            && let (Some(gpu), Some(controls)) = (self.gpu_secondary, self.gpu_controls)
        {
            if let Some(palette) = self.gpu_jump_palette {
                gpu.upload_rigid_pose(queue, palette)
                    .map_err(RendererError::Scene)?;
            }
            gpu.upload_controls(queue, controls)
                .map_err(RendererError::Scene)?;
            gpu.encode(encoder).map_err(RendererError::Scene)?;
        }
        if let Some(light) = self.gpu_surface_light
            && self.light_enabled
        {
            light.encode(encoder, 64).map_err(RendererError::Scene)?;
            if let Some(colors) = self.gpu_surface_colors {
                colors.encode(encoder);
            }
            if let Some(audit) = self.gpu_surface_light_audit
                && audit.pending.is_none()
            {
                encoder.copy_buffer_to_buffer(
                    light.admission().header_buffer(),
                    0,
                    &audit.buffer,
                    0,
                    32,
                );
                *self.surface_light_audit_encoded = true;
            }
        }
        Ok(())
    }
}
