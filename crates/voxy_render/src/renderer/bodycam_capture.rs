//! Photoreal/bodycam capture passes.
//!
//! # Far LOD layer scope
//!
//! The far-LOD macro layer is drawn in both voxel paths. This capture path uses a dedicated
//! far photoreal pipeline (`far_photoreal.wgsl`, `far_photoreal_pipeline`) bound to the
//! HDR `Rgba16Float` target and the 320-byte `PhotorealCamera` uniform (view_proj 64 B +
//! 3 × vec4 48 B + subject_spheres 192 B + viewport 16 B), with the same material atlas,
//! layer ordering (opaque/cutout before near, translucent back-to-front before near
//! translucent) and reverse-Z depth policy as near chunks. The shader implements the
//! near-parity terrain shading documented at its top (overcast CIE sky, sun lobe,
//! multi-scale FBM palette/relief, specular AA, wet clearcoat, puddles + ripples, sky
//! reflection approximation, flashlight and volumetric dust, fog); it omits only
//! far-unavailable per-voxel light-field exposure, ray-marched voxel shadows/puddle wall
//! occlusion, warm block light and skin/hair/eye coat paths.

use glam::Vec3;

use super::camera_math::{perspective_camera_view_projection, photoreal_camera_uniform};
use super::{RenderOutcome, Renderer, RendererError, SurfaceState};
use crate::{BodycamRig, SkinnedUploadError};

impl Renderer {
    pub(super) fn encode_bodycam_passes(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        output_view: &wgpu::TextureView,
        frame_id: u64,
    ) {
        self.encode_bodycam_passes_with_scene(encoder, output_view, frame_id, None, None);
    }

    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    pub(super) fn encode_bodycam_passes_with_scene(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        output_view: &wgpu::TextureView,
        frame_id: u64,
        scene_overlay: Option<(&crate::SceneRenderer, &[crate::SceneDraw<'_>])>,
        timestamps: Option<crate::FrameTimestamps<'_>>,
    ) {
        self.bodycam_post
            .update_from_rig(&self.queue, &self.bodycam_rig, frame_id);
        let (render_width, render_height) = self.bodycam_post.render_size();
        let mut uniform = photoreal_camera_uniform(
            render_width,
            render_height,
            self.camera,
            &self.bodycam_rig,
            self.bodycam_flashlight_pos,
            self.bodycam_flashlight_dir,
            self.bodycam_wetness,
        );
        let tolerance = crate::LodPolicy::automatic().map_or(0., |p| p.target_pixels as f32);
        let detail = |fast: bool| if fast { 1. + tolerance } else { -tolerance };
        uniform.viewport[2] = detail(self.far_photoreal_fast);
        uniform.viewport[3] = detail(self.near_photoreal_fast);
        uniform.subject_spheres = self.bodycam_subject_spheres;
        let camera_group = if let Some(shared) = &self.shared_photoreal_camera {
            shared.select(
                encoder,
                &self.photoreal_camera_buffer,
                &self.photoreal_camera_bind_group,
                bytemuck::bytes_of(&uniform),
            )
        } else {
            self.queue.write_buffer(
                &self.photoreal_camera_buffer,
                0,
                bytemuck::bytes_of(&uniform),
            );
            self.photoreal_camera_bind_group.clone()
        };
        let view_projection =
            perspective_camera_view_projection(render_width, render_height, self.camera);
        let ([visible, far], actors, plant_walls) =
            self.visible_chunks(view_projection, [render_width, render_height]);
        {
            // CIE Overcast Sky linear HDR zenith/horizon skybox clear color
            let hdr_sky_clear = wgpu::Color {
                r: 1.32,
                g: 1.44,
                b: 1.62,
                a: 1.0,
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Voxy photoreal HDR voxel pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: self.bodycam_post.hdr_view(),
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(hdr_sky_clear),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: self.bodycam_post.depth_view(),
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: timestamps
                    .and_then(|t| t.writes(true, true))
                    .or_else(|| self.frame_timing.as_ref().and_then(|t| t.writes(0))),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if !self.far_draws.is_empty() {
                super::pipelines::encode_voxel_layers(
                    &mut pass,
                    &self.far_photoreal_pipeline,
                    &camera_group,
                    &self.material_bind_group,
                    &self.far_quad_buffer,
                    &far,
                    false,
                );
            }
            if self.quad_count != 0 {
                super::pipelines::encode_voxel_layers(
                    &mut pass,
                    &self.photoreal_pipeline,
                    &camera_group,
                    &self.material_bind_group,
                    &self.quad_buffer,
                    &visible,
                    false,
                );
            }
            if actors.visible()
                && let Some(skinned) = &self.skinned
            {
                pass.set_pipeline(&self.photoreal_skinned_pipeline);
                pass.set_bind_group(0, &camera_group, &[]);
                pass.set_bind_group(1, &self.material_bind_group, &[]);
                pass.set_bind_group(2, &skinned.bind_group, &[]);
                pass.set_vertex_buffer(0, skinned.vertex.slice(..));
                pass.set_index_buffer(skinned.index.slice(..), wgpu::IndexFormat::Uint32);
                actors.hdr(&mut pass, skinned, false);
            }
            if let Some(indirect) = &self.indirect_mesh {
                pass.set_pipeline(&self.photoreal_indirect_pipeline);
                pass.set_bind_group(0, &camera_group, &[]);
                pass.set_bind_group(1, &self.material_bind_group, &[]);
                pass.set_vertex_buffer(0, indirect.vertex_buffer.slice(..));
                pass.draw_indirect(&indirect.indirect_buffer, 0);
            }
            if !self.far_draws.is_empty() {
                super::pipelines::encode_voxel_layers(
                    &mut pass,
                    &self.far_photoreal_pipeline,
                    &camera_group,
                    &self.material_bind_group,
                    &self.far_quad_buffer,
                    &far,
                    true,
                );
            }
            if self.quad_count != 0 {
                super::pipelines::encode_voxel_layers(
                    &mut pass,
                    &self.photoreal_pipeline,
                    &camera_group,
                    &self.material_bind_group,
                    &self.quad_buffer,
                    &visible,
                    true,
                );
            }
            if actors.visible()
                && let Some(skinned) = &self.skinned
                && !skinned.fibre_ranges.is_empty()
            {
                pass.set_pipeline(&self.photoreal_fibre_pipeline);
                pass.set_bind_group(0, &camera_group, &[]);
                pass.set_bind_group(1, &self.material_bind_group, &[]);
                pass.set_bind_group(2, &skinned.bind_group, &[]);
                pass.set_vertex_buffer(0, skinned.vertex.slice(..));
                pass.set_index_buffer(skinned.index.slice(..), wgpu::IndexFormat::Uint32);
                actors.hdr(&mut pass, skinned, true);
            }
        }
        if let Some(plants) = &self.native_vegetation {
            plants.encode(
                &self.device,
                &self.queue,
                encoder,
                self.bodycam_post.hdr_view(),
                self.bodycam_post.depth_view(),
                view_projection,
                self.camera.eye,
                true,
                None,
                plant_walls.as_ref(),
                self.vegetation_timestamps(),
            );
        }
        if let Some((scene, draws)) = scene_overlay {
            scene.encode_over(
                encoder,
                self.bodycam_post.hdr_view(),
                self.bodycam_post.depth_view(),
                draws,
            );
        }
        self.bodycam_post.encode(encoder, output_view);
    }

    /// Queue one perspective frame without readback. GPU timestamps measure the
    /// HDR scene pass. The submission includes the optical post-processing pass.
    /// Wait with [`Self::wait_resident_offscreen`] before resolving the batch.
    /// # Errors
    /// Rejects a lost device, suspended renderer or a window target.
    pub fn submit_bodycam_offscreen(
        &mut self,
        frame_id: u64,
        timestamps: Option<crate::FrameTimestamps<'_>>,
    ) -> Result<wgpu::SubmissionIndex, RendererError> {
        self.check_device()?;
        let super::target::Target::Memory(view) = &self.surface else {
            return Err(RendererError::UnsupportedSurface);
        };
        if self.state == SurfaceState::Suspended {
            return Err(RendererError::UnsupportedSurface);
        }
        let view = view.clone();
        self.refresh_skinned_lod(true)?;
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Voxy perspective offscreen encoder"),
            });
        self.encode_bodycam_passes_with_scene(&mut encoder, &view, frame_id, None, timestamps);
        Ok(self.queue.submit([encoder.finish()]))
    }

    /// Enable or disable the photorealistic *Bodycam* / *Unrecord* rendering mode
    /// (Perspective HDR PBR + CIE Overcast GI + GTAO Multi-Bounce + Physical Lens/CMOS/ISP).
    pub fn set_bodycam_enabled(&mut self, enabled: bool) {
        if self.bodycam_enabled != enabled {
            self.bodycam_enabled = enabled;
            self.reset_skinned_motion();
        }
    }

    /// Sets the HDR scene render scale for the photoreal/bodycam path (0.25..=1.0; 1.0 is
    /// the default full-quality target). The output resolution and LCD path are unchanged;
    /// `BodycamPostProcess` upscales the scaled HDR scene target with its linear sampler.
    pub fn set_bodycam_render_scale(&mut self, scale: f32) {
        self.bodycam_post.set_render_scale(&self.device, scale);
    }

    /// Current HDR scene render scale (1.0 = full quality).
    #[must_use]
    pub const fn bodycam_render_scale(&self) -> f32 {
        self.bodycam_post.render_scale()
    }

    /// Current scaled HDR scene-target resolution.
    #[must_use]
    pub const fn bodycam_render_size(&self) -> (u32, u32) {
        self.bodycam_post.render_size()
    }

    /// Selects the opt-in near-PBR detail LOD (`--near-photoreal-fast`): single-octave
    /// macro/fine noise + one-octave normal gradient, no mineral stain/micro noise/specular
    /// AA/puddle ripples and 2-step dust in the near shader; world palette, puddle mask,
    /// porous wetness, wet clearcoat, sky reflection, flashlight and fog stay shared.
    pub fn set_near_photoreal_fast(&mut self, fast: bool) {
        self.near_photoreal_fast = fast;
    }

    /// Whether the near-PBR detail LOD is enabled.
    #[must_use]
    pub const fn near_photoreal_fast(&self) -> bool {
        self.near_photoreal_fast
    }

    /// Selects the opt-in far photoreal detail LOD: single-octave macro/fine FBM and
    /// one-octave normal gradient, no mineral stain/micro noise/specular AA, no puddle or
    /// water ripples, and a 2-step dust cone; palette, puddle mask/porous wetness, wet
    /// clearcoat, sky reflection, flashlight and fog stay shared.
    pub fn set_far_photoreal_fast(&mut self, fast: bool) {
        self.far_photoreal_fast = fast;
    }

    #[must_use]
    pub const fn bodycam_enabled(&self) -> bool {
        self.bodycam_enabled
    }

    #[must_use]
    pub const fn bodycam_rig(&self) -> &BodycamRig {
        &self.bodycam_rig
    }

    pub fn bodycam_rig_mut(&mut self) -> &mut BodycamRig {
        &mut self.bodycam_rig
    }

    /// Updates the tactical flashlight world pose and surface wetness (`0.0..=1.0`).
    /// Analytic sphere proxies used for soft contact occlusion on voxel surfaces.
    /// # Errors
    /// Rejects invalid centers/radii before changing the active proxy set.
    pub fn set_subject_shadow_spheres(
        &mut self,
        spheres: &[[f32; 4]],
    ) -> Result<(), RendererError> {
        if spheres.len() > 12
            || spheres
                .iter()
                .any(|s| s.iter().any(|x| !x.is_finite()) || s[3] < 0.0)
        {
            return Err(RendererError::Skinned(SkinnedUploadError::NonFiniteMatrix));
        }
        let mut next = [[0.0; 4]; 12];
        next[..spheres.len()].copy_from_slice(spheres);
        self.bodycam_subject_spheres = next;
        Ok(())
    }

    pub fn set_bodycam_flashlight_and_wetness(
        &mut self,
        origin: Vec3,
        direction: Vec3,
        wetness: f32,
    ) {
        if origin.is_finite() {
            self.bodycam_flashlight_pos = origin;
        }
        if direction.is_finite() && direction.length_squared() > f32::EPSILON {
            self.bodycam_flashlight_dir = direction.normalize();
        }
        if wetness.is_finite() {
            self.bodycam_wetness = wetness.clamp(0.0, 1.0);
        }
    }

    /// Encodes the full linear HDR PBR + Bodycam Optical/CMOS/ISP post-process frame
    /// into an arbitrary target texture view (matching `surface_format()`), enabling
    /// deterministic headless or offscreen PNG snapshot capture.
    pub fn encode_bodycam_frame_to_view(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        output_view: &wgpu::TextureView,
        frame_id: u64,
    ) {
        // This low-level encoder has no error return. Keep the last
        // validated level if the caller supplies a degenerate camera.
        let _ = self.refresh_skinned_lod(true);
        self.encode_bodycam_passes(encoder, output_view, frame_id);
    }

    #[must_use]
    pub const fn surface_format(&self) -> wgpu::TextureFormat {
        self.config.format
    }

    /// Renders a photorealistic Bodycam HDR PBR + Optical/CMOS/ISP frame into an
    /// offscreen texture and reads back the RGBA8 sRGB bytes `(width, height, rgba8)`.
    ///
    /// # Errors
    ///
    /// Returns [`RendererError::DeviceLost`] if the GPU buffer mapping fails.
    pub fn capture_bodycam_rgba8(
        &mut self,
        frame_id: u64,
    ) -> Result<(u32, u32, Vec<u8>), RendererError> {
        self.capture_bodycam_with_scene_rgba8(frame_id, None)
    }

    /// Renders a photorealistic Bodycam HDR PBR voxel pass plus optional 3D `SceneRenderer`
    /// draws (such as the anatomical female character) into the linear HDR target, applies
    /// the physical Lens/CMOS/ISP post-process pass, and reads back RGBA8 sRGB bytes.
    ///
    /// # Errors
    ///
    /// Returns [`RendererError::DeviceLost`] if the GPU buffer mapping fails.
    pub fn capture_bodycam_with_scene_rgba8(
        &mut self,
        frame_id: u64,
        scene_overlay: Option<(&crate::SceneRenderer, &[crate::SceneDraw<'_>])>,
    ) -> Result<(u32, u32, Vec<u8>), RendererError> {
        self.capture_world_snapshot(frame_id, scene_overlay, true)
    }

    /// Read back the current world, including vegetation, through its active projection/render mode.
    /// # Errors
    /// Returns GPU or readback failures.
    pub fn capture_world_rgba8(
        &mut self,
        frame_id: u64,
    ) -> Result<(u32, u32, Vec<u8>), RendererError> {
        self.capture_world_snapshot(frame_id, None, self.bodycam_enabled)
    }

    /// Capture the same scene and wind phase with and without receiver culling.
    #[doc(hidden)]
    pub fn capture_shadow_receiver_comparison(
        &mut self,
        frame_id: u64,
        wind_time: f32,
    ) -> Result<([(u32, u32, Vec<u8>); 2], [u32; 2]), RendererError> {
        let vp = if self.bodycam_enabled {
            let (w, h) = self.bodycam_post.render_size();
            perspective_camera_view_projection(w, h, self.camera)
        } else {
            super::camera_math::camera_view_projection(
                self.config.width,
                self.config.height,
                self.camera,
            )
        };
        let counts = self
            .native_vegetation
            .as_ref()
            .and_then(|plants| {
                plants.shadow_capture_caster_counts(vp, self.vegetation_receiver_heights())
            })
            .ok_or(RendererError::InvalidCamera)?;
        let mut capture = |culling| {
            if let Some(plants) = &mut self.native_vegetation {
                plants.set_shadow_capture_override(Some((culling, wind_time)));
            }
            let result = self.capture_world_rgba8(frame_id);
            if let Some(plants) = &mut self.native_vegetation {
                plants.set_shadow_capture_override(None);
            }
            result
        };
        Ok(([capture(false)?, capture(true)?], counts))
    }

    /// Validation capture with the same world/camera and the native vegetation layer temporarily omitted.
    /// # Errors
    /// Returns GPU/readback failures, restoring the vegetation owner on either result.
    pub fn capture_world_without_vegetation_rgba8(
        &mut self,
        frame_id: u64,
    ) -> Result<(u32, u32, Vec<u8>), RendererError> {
        let plants = self.native_vegetation.take();
        let result = self.capture_world_rgba8(frame_id);
        self.native_vegetation = plants;
        result
    }

    fn capture_world_snapshot(
        &mut self,
        frame_id: u64,
        scene_overlay: Option<(&crate::SceneRenderer, &[crate::SceneDraw<'_>])>,
        bodycam: bool,
    ) -> Result<(u32, u32, Vec<u8>), RendererError> {
        self.check_device()?;
        self.refresh_skinned_lod(bodycam)?;
        let width = self.config.width.max(1);
        let height = self.config.height.max(1);
        let format = self.config.format;
        let offscreen = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Voxy bodycam snapshot target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = offscreen.create_view(&wgpu::TextureViewDescriptor::default());
        let unpadded_bytes_per_row = width * 4;
        let padded_bytes_per_row = unpadded_bytes_per_row
            .div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Voxy bodycam snapshot readback"),
            size: u64::from(padded_bytes_per_row) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Voxy bodycam snapshot encoder"),
            });
        if bodycam {
            self.encode_bodycam_passes_with_scene(
                &mut encoder,
                &view,
                frame_id,
                scene_overlay,
                None,
            );
        } else {
            self.encode_resident_voxels(&mut encoder, &view);
        }
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &offscreen,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bytes_per_row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);
        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        let mapped = slice
            .get_mapped_range()
            .map_err(|err| RendererError::DeviceLost(err.to_string()))?;
        let is_bgra = matches!(
            format,
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
        );
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for row in 0..height as usize {
            let start = row * padded_bytes_per_row as usize;
            let row_bytes = &mapped[start..start + unpadded_bytes_per_row as usize];
            if is_bgra {
                for px in row_bytes.chunks_exact(4) {
                    rgba.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
                }
            } else {
                rgba.extend_from_slice(row_bytes);
            }
        }
        drop(mapped);
        readback.unmap();
        Ok((width, height, rgba))
    }

    /// Presents a photorealistic Bodycam HDR PBR voxel pass plus optional 3D `SceneRenderer`
    /// draws into the active window surface.
    ///
    /// # Errors
    ///
    /// Returns surface or device-loss errors if presentation fails.
    pub fn render_bodycam_with_scene(
        &mut self,
        scene: &crate::SceneRenderer,
        draws: &[crate::SceneDraw<'_>],
    ) -> Result<RenderOutcome, RendererError> {
        self.check_device()?;
        self.refresh_skinned_lod(true)?;
        if self.state == SurfaceState::Suspended {
            return Ok(RenderOutcome::Suspended);
        }
        let frame_id = self
            .resident_presented_frames
            .checked_add(1)
            .ok_or(RendererError::FrameIdExhausted)?;
        let (frame, suboptimal) = match self.surface.get_current_texture()? {
            wgpu::CurrentSurfaceTexture::Success(frame) => (frame, false),
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => (frame, true),
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.config);
                return Ok(RenderOutcome::Reconfigured);
            }
            wgpu::CurrentSurfaceTexture::Lost => return Err(RendererError::SurfaceLost),
            wgpu::CurrentSurfaceTexture::Timeout => return Ok(RenderOutcome::SkippedTimeout),
            wgpu::CurrentSurfaceTexture::Occluded => return Ok(RenderOutcome::SkippedOccluded),
            wgpu::CurrentSurfaceTexture::Validation => {
                return Ok(RenderOutcome::SkippedValidation);
            }
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Voxy bodycam + scene frame encoder"),
            });
        self.encode_bodycam_passes_with_scene(
            &mut encoder,
            &view,
            frame_id,
            Some((scene, draws)),
            None,
        );
        self.queue.submit([encoder.finish()]);
        self.queue.present(frame);
        self.resident_presented_frames = frame_id;
        if suboptimal {
            self.surface.configure(&self.device, &self.config);
            Ok(RenderOutcome::Reconfigured)
        } else {
            Ok(RenderOutcome::Presented)
        }
    }

    /// Executes a unified frame combining `Renderer` (resident voxels, skinned meshes, indirect
    /// draws, native vegetation), `SceneRenderer` (3D meshes + overlays), and optional
    /// `SceneInstancer` batches into the active window surface in a single command submission.
    ///
    /// When `bodycam_enabled()` is active, all passes render into the shared `Rgba16Float` HDR
    /// target and Reversed-Z depth attachment before resolving through `BodycamPostProcess`.
    ///
    /// # Errors
    /// Returns surface or device-loss errors if presentation fails.
    pub fn render_unified_frame(
        &mut self,
        scene: Option<(&crate::SceneRenderer, &[crate::SceneDraw<'_>])>,
        instanced: Option<(&crate::SceneInstancer, &[crate::SceneInstancedDraw<'_>])>,
    ) -> Result<RenderOutcome, RendererError> {
        self.check_device()?;
        self.refresh_skinned_lod(self.bodycam_enabled)?;
        if self.state == SurfaceState::Suspended {
            return Ok(RenderOutcome::Suspended);
        }
        let frame_id = self
            .resident_presented_frames
            .checked_add(1)
            .ok_or(RendererError::FrameIdExhausted)?;
        let (frame, suboptimal) = match self.surface.get_current_texture()? {
            wgpu::CurrentSurfaceTexture::Success(frame) => (frame, false),
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => (frame, true),
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.config);
                return Ok(RenderOutcome::Reconfigured);
            }
            wgpu::CurrentSurfaceTexture::Lost => return Err(RendererError::SurfaceLost),
            wgpu::CurrentSurfaceTexture::Timeout => return Ok(RenderOutcome::SkippedTimeout),
            wgpu::CurrentSurfaceTexture::Occluded => return Ok(RenderOutcome::SkippedOccluded),
            wgpu::CurrentSurfaceTexture::Validation => {
                return Ok(RenderOutcome::SkippedValidation);
            }
        };
        let output_view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Voxy unified render graph encoder"),
            });
        if self.bodycam_enabled {
            self.encode_bodycam_passes_with_scene(
                &mut encoder,
                &output_view,
                frame_id,
                scene,
                None,
            );
            if let Some((instancer, draws)) = instanced {
                instancer.encode_over(
                    &mut encoder,
                    self.bodycam_post.hdr_view(),
                    self.bodycam_post.depth_view(),
                    draws,
                );
                self.bodycam_post.encode(&mut encoder, &output_view);
            }
        } else {
            let mut graph = crate::RenderGraph::new();
            graph.add_voxel_world(self, true);
            if let Some((scene_renderer, draws)) = scene {
                graph.add_scene(scene_renderer, draws, None);
            }
            if let Some((instancer, draws)) = instanced {
                graph.add_instanced_scene(instancer, draws, None);
            }
            let _ = graph.encode(&mut encoder, &output_view, &self.depth_view);
        }
        self.queue.submit([encoder.finish()]);
        self.queue.present(frame);
        self.resident_presented_frames = frame_id;
        if suboptimal {
            self.surface.configure(&self.device, &self.config);
            Ok(RenderOutcome::Reconfigured)
        } else {
            Ok(RenderOutcome::Presented)
        }
    }

    /// Creates the general scene pipelines for this surface's color format.
    #[must_use]
    pub fn create_scene_renderer(&self) -> crate::SceneRenderer {
        crate::SceneRenderer::new(&self.device, self.config.format)
    }

    /// Creates a `SceneRenderer` targeting the linear `Rgba16Float` HDR buffer used by
    /// the photorealistic Bodycam / CleanCam / Camcorder pipeline.
    #[must_use]
    pub fn create_hdr_scene_renderer(&self) -> crate::SceneRenderer {
        crate::SceneRenderer::new_reverse_z(&self.device, wgpu::TextureFormat::Rgba16Float)
    }

    /// Presents a general scene using this renderer's surface lifecycle.
    /// Scene resources must have been created on this device.
    ///
    /// # Errors
    /// Returns surface/device-loss errors requiring the platform shell to recreate graphics.
    pub fn render_scene(
        &mut self,
        scene: &crate::SceneRenderer,
        draws: &[crate::SceneDraw<'_>],
    ) -> Result<RenderOutcome, RendererError> {
        self.check_device()?;
        self.reset_skinned_motion();
        if self.state == SurfaceState::Suspended {
            return Ok(RenderOutcome::Suspended);
        }
        let (frame, suboptimal) = match self.surface.get_current_texture()? {
            wgpu::CurrentSurfaceTexture::Success(frame) => (frame, false),
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => (frame, true),
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.config);
                return Ok(RenderOutcome::Reconfigured);
            }
            wgpu::CurrentSurfaceTexture::Lost => return Err(RendererError::SurfaceLost),
            wgpu::CurrentSurfaceTexture::Timeout => return Ok(RenderOutcome::SkippedTimeout),
            wgpu::CurrentSurfaceTexture::Occluded => return Ok(RenderOutcome::SkippedOccluded),
            wgpu::CurrentSurfaceTexture::Validation => {
                return Ok(RenderOutcome::SkippedValidation);
            }
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Voxy frame encoder"),
            });
        scene.encode(
            &mut encoder,
            &view,
            &self.depth_view,
            self.clear_color,
            draws,
        );
        self.queue.submit([encoder.finish()]);
        self.queue.present(frame);
        if suboptimal {
            self.surface.configure(&self.device, &self.config);
            Ok(RenderOutcome::Reconfigured)
        } else {
            Ok(RenderOutcome::Presented)
        }
    }

    #[must_use]
    pub const fn surface_state(&self) -> SurfaceState {
        self.state
    }

    /// Effective surface present mode after driver capability fallback.
    #[must_use]
    pub const fn configured_present_mode(&self) -> wgpu::PresentMode {
        self.config.present_mode
    }

    pub fn set_native_vegetation(&mut self, plants: Option<crate::NativeVegetation>) {
        self.native_vegetation = plants;
    }

    /// # Errors
    /// Rejects changed instance counts beyond the initially reserved world capacity.
    pub fn update_native_vegetation_instances(
        &mut self,
        instances: &[Vec<crate::archive_scene::ArchiveInstance>],
    ) -> Result<(), crate::ComputeError> {
        if let Some(plants) = &mut self.native_vegetation {
            plants.update_instances(&self.queue, instances)?;
        }
        Ok(())
    }

    /// Generated instance upload with a portable fallback.
    pub fn update_native_vegetation_instances_generated<I, J>(
        &mut self,
        groups: I,
    ) -> Result<(), crate::ComputeError>
    where
        I: ExactSizeIterator<Item = (usize, J)>,
        J: Iterator<Item = crate::archive_scene::ArchiveInstance>,
    {
        if let Some(plants) = &mut self.native_vegetation {
            plants.update_instances_generated(&self.queue, groups)?;
        }
        Ok(())
    }

    #[must_use]
    pub fn profile_acquire_time(&self) -> std::time::Duration {
        self.profile_acquire
    }

    /// Counts scheduled, valid, rejected, failed and pending timestamp readbacks.
    #[must_use]
    pub fn profile_gpu_timestamp_status(&self) -> Option<[u64; 5]> {
        self.frame_timing
            .as_ref()
            .map(super::resident_frame_timing::Timing::status)
    }

    /// Most recently collected primary voxel pass; asynchronous, not the current CPU frame.
    #[must_use]
    pub fn profile_gpu_ms(&self) -> Option<f64> {
        self.profile_gpu[0]
    }

    /// GPU intervals for vegetation shadow, receiver and surface passes.
    #[must_use]
    pub fn profile_vegetation_gpu_ms(&self) -> [Option<f64>; 3] {
        [
            self.profile_gpu[1],
            self.profile_gpu[2],
            self.profile_gpu[3],
        ]
    }

    /// Count successful submissions followed by presentation, including suboptimal surfaces.
    #[must_use]
    pub fn profile_presented_frames(&self) -> u64 {
        self.resident_presented_frames
    }

    #[must_use]
    pub fn adapter_info(&self) -> wgpu::AdapterInfo {
        self.adapter.get_info()
    }

    /// Shared managed compute-storage budget retained by this device owner.
    #[must_use]
    pub fn compute_memory_budget(&self) -> &crate::ComputeMemoryBudget {
        &self.compute_memory_budget
    }

    /// Shared staging pool retained for the lifetime of this renderer.
    #[must_use]
    pub fn readback_pool(&self) -> &crate::ComputeReadbackPool {
        &self.readback_pool
    }

    #[must_use]
    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    #[must_use]
    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    #[must_use]
    pub fn depth_view(&self) -> &wgpu::TextureView {
        &self.depth_view
    }

    #[must_use]
    pub const fn clear_color(&self) -> wgpu::Color {
        self.clear_color
    }

    #[must_use]
    pub fn has_ray_query(&self) -> bool {
        self.device
            .features()
            .contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY)
    }

    #[must_use]
    pub fn has_mappable_primary_buffers(&self) -> bool {
        self.device
            .features()
            .contains(wgpu::Features::MAPPABLE_PRIMARY_BUFFERS)
    }

    pub fn set_indirect_mesh(&mut self, mesh: Option<super::GpuIndirectMesh>) {
        self.indirect_mesh = mesh;
    }

    #[must_use]
    pub fn indirect_mesh(&self) -> Option<&super::GpuIndirectMesh> {
        self.indirect_mesh.as_ref()
    }
}
