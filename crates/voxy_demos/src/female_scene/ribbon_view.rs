//! Same-frame detail and visibility for the dedicated character groom.
//! Hidden hair keeps its simulation. Only the render surface is disposable.
use super::gpu::RibbonState;
use crate::female_demo::FemaleDemo;
use crate::female_hair::{RibbonBounds, ribbon_bounds};
use glam::{Mat4, Vec3};
use voxy_render::{SceneGeometry, SceneMesh, VisibilityMode};
use voxy_scene_host::{DemoFrame, DemoResult};

// A GPU-secondary preview already owns a deformed skin and independently
// posed globes. A rigid groom must never trigger a full CPU skin rebuild.
fn ribbon_body(
    female: &FemaleDemo,
    mesh: Option<SceneMesh>,
    density: &crate::female_hair::RibbonDensity,
) -> DemoResult<Option<SceneMesh>> {
    if female.gpu_secondary_fast {
        return Ok(None);
    }
    let mesh = mesh.map_or_else(|| female.mesh_without_hair(), Ok)?;
    Ok(Some(female.shade_ribbon_contacts(mesh, density)?))
}

impl RibbonState {
    pub(super) fn upload(
        renderer: &voxy_render::SceneRenderer,
        device: &wgpu::Device,
        mesh: &SceneMesh,
        posed: bool,
    ) -> Result<(SceneGeometry, Option<voxy_render::SceneRibbonTransfer>), voxy_render::SceneError>
    {
        if posed && std::env::var("VOXY_RIBBON_UPLOAD").as_deref() != Ok("cpu") {
            pollster::block_on(renderer.upload_paired_ribbons(device, mesh))
        } else {
            Ok((renderer.upload_mesh(device, mesh)?, None))
        }
    }

    // Keep a larger allocation through camera cuts. Publishing a larger
    // mesh and its transfer together avoids dispatching into stale buffers.
    fn replace_surface(
        &mut self,
        frame: &DemoFrame<'_>,
        geometry: &mut SceneGeometry,
        material: &crate::HairMaterial,
        mesh: &SceneMesh,
        posed: bool,
    ) -> DemoResult {
        let (v, i) = geometry.capacity();
        if mesh.vertices().len() > v || mesh.indices().len() > i {
            let (mut next, transfer) = Self::upload(frame.scene, frame.device, mesh, posed)?;
            let shader = crate::female_hair::ribbon_shader(material);
            pollster::block_on(frame.scene.set_geometry_opaque_shader(
                frame.device,
                &mut next,
                &shader,
            ))?;
            *geometry = next;
            self.transfer = transfer;
        } else {
            geometry.update_moving_surface(frame.queue, mesh)?;
        }

        Ok(())
    }

    /// A 60 Hz camera can outlive many copies of a slow worker tick.
    /// Select against the last *published* roots and pose on every redraw.
    /// The CPU fallback needs no compute capability and uploads a pending
    /// surface just once, even if first seen after an offscreen interval.
    pub(super) fn prepare_worker(
        &mut self,
        female: &FemaleDemo,
        frame: &DemoFrame<'_>,
        view_position: Vec3,
        geometry: &mut SceneGeometry,
    ) -> DemoResult {
        let worker = self.worker_pose.as_mut().ok_or("missing worker pose")?;
        let mut viewport = [frame.size[0] as f32, frame.size[1] as f32, 1., 1.];
        let lighting = [0., 0., 1., 0.];
        frame.world_transform.update_scene_material(
            frame.queue,
            Mat4::IDENTITY,
            viewport,
            lighting,
        )?;
        let pose = worker.transform;
        let mvp = frame.camera.view_projection()? * frame.object_world * pose;
        let detail = self
            .detail
            .in_view(worker.roots, mvp, frame.size)
            .unwrap_or_default();
        let width = detail.relative_width(self.resident);
        self.visible = female.show_hair
            && (VisibilityMode::configured() == VisibilityMode::Off
                || worker.bounds.visible(mvp, frame.size, width));
        if !self.visible {
            return Ok(());
        }
        viewport[2] = width;
        self.transform.update(frame.queue, mvp)?;
        self.transform
            .update_view_position(frame.queue, pose.inverse().transform_point3(view_position))?;
        self.transform
            .update_scene_material(frame.queue, pose, viewport, lighting)?;
        if let Some(mesh) = worker.mesh.take()
            && !geometry.update_moving_partition(frame.queue, &mesh)?
        {
            self.detail = self.resident;
        }
        if self.detail != detail {
            geometry.update_index_partition(
                frame.queue,
                &female.ribbon_partition(detail, self.resident),
            )?;
            self.detail = detail;
        }
        Ok(())
    }

    pub(super) fn prepare(
        &mut self,
        female: &FemaleDemo,
        frame: &DemoFrame<'_>,
        view_position: Vec3,
        geometry: &mut SceneGeometry,
        material: &crate::HairMaterial,
    ) -> DemoResult<Option<SceneMesh>> {
        self.pending = false;
        let viewport = [frame.size[0] as f32, frame.size[1] as f32, 1., 1.];
        let lighting = [0., 0., 1., 0.];
        frame.world_transform.update_scene_material(
            frame.queue,
            Mat4::IDENTITY,
            viewport,
            lighting,
        )?;
        let prepared = self.gait_body.take();
        let staged = prepared.is_some();
        if !female.show_hair {
            self.visible = false;
            self.samples = Vec::new();
            // A hidden rigid style remains valid across head motion. A
            // hidden solver has advanced and needs fresh stations on reveal.
            self.dirty |= self.posed;
            return ribbon_body(female, prepared, &self.density);
        }
        let pose = female.gpu_hair_surface_transform();
        let mvp = frame.camera.view_projection()? * frame.object_world * pose;
        let posed = female.hair_in_posed_space();
        let refit = &self.preset != female.hair_parameters()
            || self.body != female.body_parameters
            || self.posed != posed
            || self.dirty;
        let cull = VisibilityMode::configured() != VisibilityMode::Off;
        // A rigid transform can reuse an exact local envelope. A moving
        // solver must never be culled using last frame's box.
        let selected = female.ribbon_detail(mvp, frame.size, self.detail);
        let detail = selected.unwrap_or_default();
        let reuse = !posed && !refit && detail >= self.resident;
        let width = if reuse {
            detail.relative_width(self.resident)
        } else {
            1.
        };
        // A coarse subset may omit a strand crossing the screen edge. Its
        // envelope cannot be used to reject a finer, newly requested level.
        if reuse && cull && !self.bounds.visible(mvp, frame.size, width) {
            self.visible = false;
            return ribbon_body(female, prepared, &self.density);
        }
        self.visible = true;
        self.transform.update(frame.queue, mvp)?;
        self.transform
            .update_view_position(frame.queue, pose.inverse().transform_point3(view_position))?;
        let mut hair_viewport = viewport;
        hair_viewport[2] = width;
        self.transform
            .update_scene_material(frame.queue, pose, hair_viewport, lighting)?;
        if reuse && self.detail != detail {
            // Switching between nested subsets needs no reskinning and no
            // vertex, normal or material upload. Retain the finest resident
            // root density so the forehead shadow does not pop on a switch.
            let subset = female.ribbon_partition(detail, self.resident);
            geometry.update_index_partition(frame.queue, &subset)?;
            self.detail = detail;
        }
        if posed && !refit && detail >= self.resident && self.transfer.is_some() {
            self.prepare_posed(
                female,
                frame,
                geometry,
                prepared,
                detail,
                (cull && selected.is_none()).then_some(mvp),
            )
            .map(Some)
        } else if refit || detail != self.detail || (posed && selected.is_none()) {
            // A clipped scalp can have a visible tail. Check the complete
            // current mesh, including shader expansion, before skipping it.
            // Walk has already assembled this exact pose concurrently with
            // the solver. Crossing an LOD threshold must not build it twice.
            let (body, mesh, density) = if staged || female.gpu_secondary_fast {
                let (mesh, density) = female.local_ribbon_frame(detail)?;
                (ribbon_body(female, prepared, &density)?, mesh, density)
            } else {
                let (body, mesh, density) = female.prepare_ribbons(Mat4::IDENTITY, detail, Ok)?;
                (Some(body), mesh, density)
            };
            self.samples = Vec::new();
            self.bounds = ribbon_bounds(&mesh);
            self.visible = !cull || self.bounds.visible(mvp, frame.size, 1.);
            self.dirty = !self.visible;
            if self.visible {
                self.replace_surface(frame, geometry, material, &mesh, posed)?;
            }
            self.preset = female.hair_parameters().clone();
            self.body = female.body_parameters;
            self.posed = posed;
            self.detail = detail;
            self.resident = detail;
            self.density = density;
            Ok(body)
        } else if staged {
            let (mesh, density) = female.local_ribbon_frame(detail)?;
            geometry.update_moving_surface(frame.queue, &mesh)?;
            self.density = density;
            ribbon_body(female, prepared, &self.density)
        } else if posed {
            let (body, (), density) = female.prepare_ribbons(Mat4::IDENTITY, detail, |mesh| {
                geometry.update_moving_surface(frame.queue, &mesh)
            })?;
            self.density = density;
            Ok(Some(body))
        } else {
            ribbon_body(female, prepared, &self.density)
        }
    }
    fn prepare_posed(
        &mut self,
        female: &FemaleDemo,
        frame: &DemoFrame<'_>,
        geometry: &mut SceneGeometry,
        prepared: Option<SceneMesh>,
        detail: crate::female_hair::RibbonDetail,
        check: Option<Mat4>,
    ) -> DemoResult<SceneMesh> {
        let transfer = self.transfer.as_mut().expect("paired upload");
        // The active level is packed into the beginning of the allocation.
        // A view change needs one index list, not a CPU mesh with two
        // copies of each vertex. The previous GPU level stays intact if
        // the entire current groom is outside the view.
        let changed = detail != self.detail;
        let (mesh, density) = female.prepare_ribbon_centres(
            detail,
            prepared,
            &mut self.samples,
            |hair, samples| {
                if let Some(mvp) = check {
                    let bounds = RibbonBounds::from_stations(samples);
                    self.bounds = bounds;
                    if !bounds.visible(mvp, frame.size, 1.) {
                        self.visible = false;
                        return Ok(());
                    }
                }
                if changed {
                    let indices = hair.ribbon_partition(detail, detail);
                    transfer.update_level(frame.queue, geometry, samples, indices)
                } else {
                    transfer.update(frame.queue, geometry, samples)
                }
            },
        )?;
        self.density = density;
        self.pending = self.visible;
        if self.visible {
            self.detail = detail;
        }
        Ok(mesh)
    }
}
