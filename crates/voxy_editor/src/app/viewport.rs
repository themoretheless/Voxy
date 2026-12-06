//! Viewport drawing, view splitting and pointer-to-view mapping.
//!
//! Methods of [`App`] split out of lib.rs (plan step C4); they keep the same
//! bodies and private access through `crate::*`.

use crate::*;

impl App {
    pub(crate) fn draw(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.draw_frame(None)
    }
    /// Uses the original frame extraction and draw preparation for either a
    /// surface or caller-owned targets. Offscreen submission does not ACK native
    /// presentation, UI input ownership, or advance the presented-frame counter.
    /// Offscreen callers advance simulation explicitly; snapshot rendering never
    /// consumes wall-clock time or runs an extra gameplay update.
    pub(crate) fn draw_frame(
        &mut self,
        offscreen: Option<voxy_render::SceneViewTargets<'_>>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let is_window = offscreen.is_none();
        let frame_start = Instant::now();
        let mut frame_timing = frame_attribution::DomainTimingUs::default();
        self.draw_frame_inner(offscreen, &mut frame_timing)?;
        frame_timing.accumulate(std::mem::take(&mut self.pending_step_timing));
        frame_timing.total_cpu_us =
            u64::try_from(frame_start.elapsed().as_micros()).unwrap_or(u64::MAX);
        self.frame_attribution.record(frame_timing);
        // Every successful path, including offscreen and skipped presentation,
        // completes source adoption before advancing the detached load command.
        self.poll_snapshot_load_command();
        if is_window {
            self.poll_live_bridge()?;
        }
        Ok(())
    }
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn draw_frame_inner(
        &mut self,
        offscreen: Option<voxy_render::SceneViewTargets<'_>>,
        frame_timing: &mut frame_attribution::DomainTimingUs,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(targets) = &offscreen
            && targets.resolve.is_some() != self.msaa4
        {
            return Err("offscreen target sample policy differs from viewport".into());
        }
        let profile_start = self
            .animation_smoke
            .as_ref()
            .is_some_and(|s| s.profile)
            .then(Instant::now);
        let reload_trace_start =
            (offscreen.is_none() && self.reload_frame_sample.is_some()).then(Instant::now);
        let tick_start = Instant::now();
        self.tick()?;
        frame_timing.asset_io_poll_us =
            u64::try_from(tick_start.elapsed().as_micros()).unwrap_or(u64::MAX);
        let reload_trace_after_tick = reload_trace_start.map(|_| Instant::now());
        self.poll_project_build();
        self.poll_built_game();
        let build_label = self.build_label();
        let package_run_label = self.package_run_label();
        let load_status = self.editor_file_status();
        if let Some(panels) = &mut self.panels
            && (panels.load_status != load_status
                || panels.build_label != build_label
                || panels.package_run_label != package_run_label)
        {
            panels.load_status = load_status;
            panels.build_label = build_label;
            panels.package_run_label = package_run_label;
            panels.invalidate_presentation();
            self.panel_cache = None;
        }
        if offscreen.is_none() && !self.restore_play_frozen() {
            let elapsed = self.play.simulation_time.elapsed().as_secs_f64();
            self.play.simulation_time = Instant::now();
            self.advance_game(elapsed)?;
        }
        // Interpolated ancestor matrices are shared across the instances of one frame.
        let extraction_start = Instant::now();
        let render_world_cache = std::cell::RefCell::new(voxy_scene::RenderWorldCache::default());
        voxy_scene::extraction_schedule()?.run_scene(&mut self.scene, |_, access| {
            let render_world = |scene: &voxy_scene::SceneGraph, owner| {
                if let Some(simulation) = &self.play.simulation {
                    simulation
                        .render_world_cached(scene, &mut render_world_cache.borrow_mut(), owner)
                        .map_err(|error| match error {
                            voxy_scene::SimulationError::Scene(error) => error,
                            _ => voxy_scene::SceneGraphError::InvalidNode,
                        })
                } else {
                    scene.world_matrix(owner)
                }
            };
            let styles = frame_styles::FrameStyles::prepare_with_world(
                &access,
                &self.camera,
                scene_limits::OBJECTS,
                render_world,
            )?;
            self.extraction.refresh_scoped_with(access, render_world)?;
            self.frame_styles = Some(styles);
            Ok::<(), EditorError>(())
        })?;
        frame_timing.scene_extraction_us =
            u64::try_from(extraction_start.elapsed().as_micros()).unwrap_or(u64::MAX);
        // The staged restore accounts for retained geometry, including the
        // editor panel. Keep its last mesh alive while GPU/audio admission runs.
        let ui_start = Instant::now();
        if !self.editor_load_holds_gpu_inventory() {
            self.update_editor_panels_for_frame()?;
        }
        let viewport = offscreen.as_ref().map_or_else(
            || {
                self.window.as_ref().map_or([1, 1], |window| {
                    let size = window.inner_size();
                    [size.width.max(1), size.height.max(1)]
                })
            },
            |targets| {
                let size = targets.color.texture().size();
                [size.width, size.height]
            },
        );
        if let Some(graphics) = &mut self.graphics {
            if self.play.playing.is_some() || self.standalone || self.restore_barrier.is_some() {
                if let Err(error) = self.ui_live.poll(
                    &self.scene,
                    &self.authoring.authoring_project,
                    [viewport[0] as f32, viewport[1] as f32],
                    graphics,
                ) {
                    eprintln!("GAME UI publication retained previous resources: {error}");
                }
            } else {
                self.retired_ui_workers.extend(self.ui_live.close());
                graphics.ui_draws.clear();
                graphics.ui_presented = false;
            }
        }
        if self.restore_barrier.is_some() {
            let identities: BTreeMap<_, _> = self
                .instances
                .iter()
                .copied()
                .zip(self.object_ids.iter().cloned())
                .collect();
            self.poll_restore_barrier(|node| identities.get(&node).cloned())?;
        }
        self.update_ui_focus_ring()?;
        self.update_ui_runtime_text()?;
        frame_timing.ui_layout_us =
            u64::try_from(ui_start.elapsed().as_micros()).unwrap_or(u64::MAX);
        self.poll_snapshot_save_command();
        let styles = self
            .frame_styles
            .as_ref()
            .ok_or("missing presentation styles")?;
        let split = self.split_views() && viewport[0] >= 2;
        let mut views = Vec::with_capacity(2);
        for (index, region) in view_layout::regions(viewport, split)
            .into_iter()
            .enumerate()
        {
            let id = index as u8;
            let camera = if !split || id == self.active_view {
                &styles.camera
            } else {
                self.secondary_camera
                    .as_ref()
                    .ok_or("missing second camera")?
            };
            let size = Vec2::new(region[2] as f32, region[3] as f32);
            views.push((id, region, camera.matrix(size)?, camera.scene_camera(size)?));
        }
        if views.is_empty() {
            return Ok(());
        }
        let animation_requests = self.collect_animation_requests(styles);
        let optical_particles = if !self.msaa4 && views.iter().any(|v| v.3.is_some()) {
            self.play
                .liquid
                .as_ref()
                .map(|runtime| {
                    liquid_draw::optical_particles(runtime.liquid(), &self.play.liquid_optics)
                })
                .transpose()?
                .flatten()
        } else {
            None
        };
        let selected_trigger = if self.inspector == InspectorMode::Physics
            && !self.standalone
            && self.play.playing.is_none()
            && let Some(&owner) = self.instances.get(self.selected)
            && self.scene.active_in_hierarchy(owner)?
            && let Some(trigger) = self.scene.component::<voxy_gameplay::BoxTrigger>(owner)?
        {
            Some(
                self.scene.world_matrix(owner)?
                    * Mat4::from_scale(Vec3::from_array(trigger.half_extents)),
            )
        } else {
            None
        };
        let selected_owners: BTreeSet<NodeId> = self
            .selected_indices()
            .into_iter()
            .filter_map(|idx| self.instances.get(idx).copied())
            .collect();
        if let Some(graphics) = &mut self.graphics {
            if selected_trigger.is_none()
                || (graphics.trigger_outline.is_some()
                    && graphics.geometry_bytes() > graphics.residency_cache.geometry_budget)
            {
                graphics.trigger_outline = None;
                graphics.trigger_transforms.clear();
            } else {
                graphics
                    .trigger_transforms
                    .retain(|view, _| views.iter().any(|entry| entry.0 == *view));
                if graphics.trigger_outline.is_none() {
                    let mesh = gizmo::trigger_outline()?;
                    let bytes = SceneRenderer::mesh_allocation_bytes(&mesh);
                    if graphics.geometry_bytes().saturating_add(bytes)
                        <= graphics.residency_cache.geometry_budget
                    {
                        graphics.trigger_outline =
                            Some(graphics.renderer.upload_mesh(&graphics.device, &mesh)?);
                    }
                }
            }
            let liquid_revision = self
                .play
                .liquid
                .as_ref()
                .map(|_| (self.scene.identity(), self.play.simulation_ticks));
            if graphics.liquid_revision != liquid_revision {
                let mesh = self
                    .play
                    .liquid
                    .as_ref()
                    .map(|r| liquid_draw::mesh(r.liquid()))
                    .transpose()?
                    .flatten();
                if let Some(mesh) = &mesh {
                    let bytes =
                        (std::mem::size_of_val(mesh.vertices()) + mesh.indices().len() * 4) as u64;
                    if graphics.geometry_bytes().saturating_add(bytes)
                        > graphics.residency_cache.geometry_budget
                    {
                        return Err("liquid GPU geometry budget exceeded".into());
                    }
                }
                graphics.liquid_geometry = mesh
                    .as_ref()
                    .map(|mesh| graphics.renderer.upload_mesh(&graphics.device, mesh))
                    .transpose()?;
                graphics.liquid_revision = liquid_revision;
            }
            if let Some(particles) = &optical_particles {
                graphics
                    .optical_liquids
                    .retain(|id, _| views.iter().any(|v| v.0 == *id && v.3.is_some()));
                for &(id, region, _, camera) in &views {
                    let Some(camera) = camera else {
                        continue;
                    };
                    if graphics
                        .optical_liquids
                        .get(&id)
                        .is_none_or(|r| r.size() != region[2..])
                    {
                        let candidate =
                            voxy_render::ScreenSpaceFluidRenderer::new_with_adapter_budget(
                                &graphics.device,
                                &graphics.adapter,
                                graphics.renderer.color_format(),
                                region[2],
                                region[3],
                                16384,
                                graphics.geometry_bytes(),
                                graphics.residency_cache.geometry_budget,
                            )?;
                        graphics.optical_liquids.insert(id, candidate);
                    }
                    graphics.optical_liquids.get_mut(&id).unwrap().update(
                        &graphics.queue,
                        camera,
                        particles,
                        1.,
                        voxy_render::FluidDepthFilter::default(),
                    )?;
                }
            } else {
                graphics.optical_liquids.clear();
            }
            let animation_start = Instant::now();
            let other_live = graphics
                .geometry_bytes()
                .saturating_sub(graphics.animated_models.allocation_bytes());
            {
                for (owner, error) in graphics.animated_models.synchronize(
                    &graphics.renderer,
                    &graphics.device,
                    &graphics.queue,
                    animation_requests,
                    self.play.animations.serial(),
                    other_live,
                    graphics.residency_cache.geometry_budget,
                ) {
                    eprintln!("MODEL ANIMATION retained previous frame for {owner:?}: {error}");
                }
            }
            let anim_sync_elapsed = animation_start.elapsed();
            frame_timing.animation_us = frame_timing
                .animation_us
                .saturating_add(u64::try_from(anim_sync_elapsed.as_micros()).unwrap_or(u64::MAX));
            let animation_us = anim_sync_elapsed.as_secs_f64() * 1e6;
            let render_prep_start = Instant::now();
            graphics.transforms.retain(|(view, owner), _| {
                views.iter().any(|v| v.0 == *view) && styles.materials.contains_key(owner)
            });
            graphics.lod_history.retain(|(view, owner), _| {
                views.iter().any(|v| v.0 == *view) && styles.materials.contains_key(owner)
            });
            graphics
                .gizmo_transforms
                .retain(|view, _| views.iter().any(|v| v.0 == *view));
            graphics
                .liquid_transforms
                .retain(|view, _| views.iter().any(|v| v.0 == *view));
            let selected = self.instances.get(self.selected).and_then(|node| {
                self.extraction
                    .instances()
                    .iter()
                    .find(|instance| instance.owner == *node)
            });
            let gizmo_origin = if self.play.playing.is_none()
                && !self.standalone
                && let Some(&owner) = self.instances.get(self.selected)
                && self.scene.active_in_hierarchy(owner)?
                && (selected
                    .is_some_and(|inst| graphics.models.contains_key(&inst.component.asset))
                    || self.panels.is_some())
            {
                Some(selected.map_or_else(
                    || self.scene.world_matrix(owner).map(|m| m.w_axis.truncate()),
                    |inst| Ok(inst.world.w_axis.truncate()),
                )?)
            } else {
                None
            };
            if gizmo_origin.is_some() {
                match self.gizmo_mode {
                    gizmo::GizmoMode::Translate => {}
                    gizmo::GizmoMode::Rotate if graphics.rotate_gizmo_geometry.is_none() => {
                        let mesh = gizmo::rotation_gizmo()?;
                        let bytes = SceneRenderer::mesh_allocation_bytes(&mesh);
                        if graphics.geometry_bytes().saturating_add(bytes)
                            <= graphics.residency_cache.geometry_budget
                        {
                            graphics.rotate_gizmo_geometry =
                                Some(graphics.renderer.upload_mesh(&graphics.device, &mesh)?);
                        }
                    }
                    gizmo::GizmoMode::Scale if graphics.scale_gizmo_geometry.is_none() => {
                        let mesh = gizmo::scale_gizmo()?;
                        let bytes = SceneRenderer::mesh_allocation_bytes(&mesh);
                        if graphics.geometry_bytes().saturating_add(bytes)
                            <= graphics.residency_cache.geometry_budget
                        {
                            graphics.scale_gizmo_geometry =
                                Some(graphics.renderer.upload_mesh(&graphics.device, &mesh)?);
                        }
                    }
                    _ => {}
                }
            }
            let mut lod_views = [0u8; 2];
            let mut lod_view_count = 0;
            for view in &views {
                if view.3.is_some() && lod_view_count < lod_views.len() {
                    lod_views[lod_view_count] = view.0;
                    lod_view_count += 1;
                }
            }
            graphics
                .animated_models
                .retain_lod_views(&lod_views[..lod_view_count]);
            let animation_other_live = graphics
                .geometry_bytes()
                .saturating_sub(graphics.animated_models.allocation_bytes());
            let lod_start = profile_start.map(|_| Instant::now());
            for &(view, region, _, camera) in &views {
                for instance in self.extraction.instances() {
                    if let Err(error) = graphics.animated_models.select_lod(
                        &graphics.renderer,
                        &graphics.device,
                        instance.owner,
                        view,
                        camera,
                        instance.world,
                        [region[2], region[3]],
                        animation_other_live,
                        graphics.residency_cache.geometry_budget,
                    ) {
                        eprintln!("ANIMATED LOD retained previous selection: {error}");
                    }
                }
            }
            graphics.animated_models.evict_unused_lod();
            let lod_us = lod_start.map_or(0., |start| start.elapsed().as_secs_f64() * 1e6);
            let mut requirements =
                Vec::with_capacity(views.len() * self.extraction.instances().len());
            for &(view, region, view_projection, lod_camera) in &views {
                if graphics.liquid_geometry.is_some() {
                    let transform = match graphics.liquid_transforms.entry(view) {
                        std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
                        std::collections::btree_map::Entry::Vacant(e) => e.insert(
                            graphics
                                .renderer
                                .create_transform(&graphics.device, Mat4::IDENTITY)?,
                        ),
                    };
                    transform.update(&graphics.queue, view_projection)?;
                }
                for instance in self.extraction.instances() {
                    let key = (view, instance.owner);
                    let transform = match graphics.transforms.entry(key) {
                        std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
                        std::collections::hash_map::Entry::Vacant(entry) => entry.insert(
                            graphics
                                .renderer
                                .create_transform(&graphics.device, instance.world)?,
                        ),
                    };
                    transform.update(&graphics.queue, view_projection * instance.world)?;
                    let material = styles
                        .materials
                        .get(&instance.owner)
                        .copied()
                        .unwrap_or_default();
                    let light =
                        styles
                            .light
                            .filter(|_| material.lit)
                            .map_or([0., 0., 1., 0.], |light| {
                                [
                                    light.direction[0],
                                    light.direction[1],
                                    light.direction[2],
                                    light.intensity,
                                ]
                            });
                    transform.update_scene_material(
                        &graphics.queue,
                        instance.world,
                        material.tint,
                        light,
                    )?;
                    if !styles.parts.contains_key(&instance.owner) {
                        requirements.push(gpu_model::LodViewRequest {
                            asset: &instance.component.asset,
                            camera: lod_camera,
                            world: instance.world,
                            viewport: [region[2], region[3]],
                            previous: graphics
                                .lod_history
                                .get(&key)
                                .and_then(voxy_render::SceneLodHistory::previous),
                        });
                    }
                }
                if let Some(world) = selected_trigger
                    && graphics.trigger_outline.is_some()
                {
                    let transform = match graphics.trigger_transforms.entry(view) {
                        std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
                        std::collections::btree_map::Entry::Vacant(entry) => entry.insert(
                            graphics
                                .renderer
                                .create_transform(&graphics.device, Mat4::IDENTITY)?,
                        ),
                    };
                    transform.update(&graphics.queue, view_projection * world)?;
                }
                if let Some(origin) = gizmo_origin {
                    let transform = match graphics.gizmo_transforms.entry(view) {
                        std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
                        std::collections::btree_map::Entry::Vacant(entry) => entry.insert(
                            graphics
                                .renderer
                                .create_transform(&graphics.device, Mat4::IDENTITY)?,
                        ),
                    };
                    transform.update(
                        &graphics.queue,
                        view_projection * Mat4::from_translation(origin),
                    )?;
                }
            }
            let requested = gpu_model::collect_lod_requests(&graphics.models, requirements);
            let other_bytes = graphics.geometry_bytes()
                - graphics
                    .models
                    .values()
                    .map(ModelGraphics::geometry_bytes)
                    .sum::<u64>();
            let (live, pending) = gpu_model::reconcile_lod_residency(
                &graphics.renderer,
                &graphics.device,
                &mut graphics.models,
                &requested,
                other_bytes,
                graphics.residency_cache.geometry_budget,
            );
            if pending != graphics.lod_pending && std::env::var_os("VOXY_LOD_TRACE").is_some() {
                eprintln!(
                    "LOD RESIDENCY live={live} budget={} pending={pending:?}",
                    graphics.residency_cache.geometry_budget
                );
            }
            graphics.lod_pending = pending;
            graphics.residency_cache.geometry_live = live;
            let mut view_draws = Vec::with_capacity(views.len());
            let mut view_casters = Vec::with_capacity(views.len());
            let mut gpu_caster_draws = 0;
            let mut gpu_caster_owners = Vec::new();
            for &(view, region, _, lod_camera) in &views {
                let mut draws = Vec::with_capacity(self.extraction.instances().len() + 2);
                let mut casters = Vec::new();
                for instance in self.extraction.instances() {
                    if let Some(geometries) = graphics
                        .animated_models
                        .geometry_inputs_for_view(instance.owner, view)
                    {
                        for (primitive, posed) in geometries.enumerate() {
                            let geometry = posed.geometry;
                            let texture = graphics
                                .animated_models
                                .texture(instance.owner, primitive)
                                .unwrap_or(&graphics.texture);
                            if styles.casters.contains(&instance.owner) {
                                gpu_caster_draws += usize::from(posed.gpu_deformed);
                                if self.trace.enabled
                                    && posed.gpu_deformed
                                    && !gpu_caster_owners.contains(&instance.owner)
                                {
                                    gpu_caster_owners.push(instance.owner);
                                }
                                casters.push(fog_draw::OpaqueCaster {
                                    geometry,
                                    world: instance.world,
                                });
                            }
                            draws.push(SceneDraw {
                                geometry,
                                texture,
                                transform: &graphics.transforms[&(view, instance.owner)],
                                overlay: false,
                            });
                        }
                        continue;
                    }
                    if let Some(model) = graphics.models.get(&instance.component.asset)
                        && !styles.parts.contains_key(&instance.owner)
                        && !model.animated_preview.is_empty()
                    {
                        for (primitive, geometry) in model.animated_preview.iter().enumerate() {
                            if styles.casters.contains(&instance.owner) {
                                casters.push(fog_draw::OpaqueCaster {
                                    geometry,
                                    world: instance.world,
                                });
                            }
                            draws.push(SceneDraw {
                                geometry,
                                texture: model.animated_textures[primitive]
                                    .as_deref()
                                    .unwrap_or(&graphics.texture),
                                transform: &graphics.transforms[&(view, instance.owner)],
                                overlay: false,
                            });
                        }
                        continue;
                    }
                    if let Some(model) = graphics.models.get(&instance.component.asset)
                        && let Some((geometry, _, texture)) =
                            model.part(styles.parts.get(&instance.owner).copied())
                    {
                        let geometry = if styles.parts.contains_key(&instance.owner) {
                            geometry
                        } else {
                            let history = graphics
                                .lod_history
                                .entry((view, instance.owner))
                                .or_default();
                            let previous = history.previous();
                            let geometry = model.geometry.for_view(
                                lod_camera,
                                instance.world,
                                [region[2], region[3]],
                                history,
                            );
                            if previous != history.previous()
                                && std::env::var_os("VOXY_LOD_TRACE").is_some()
                            {
                                eprintln!(
                                    "LOD DRAW view={view} asset={} level={:?} triangles={} viewport={:?}",
                                    instance.component.asset.0,
                                    history.previous(),
                                    geometry.index_count() / 3,
                                    [region[2], region[3]]
                                );
                            }
                            geometry
                        };
                        if styles.casters.contains(&instance.owner) {
                            casters.push(fog_draw::OpaqueCaster {
                                geometry,
                                world: instance.world,
                            });
                        }
                        draws.push(SceneDraw {
                            geometry,
                            texture: texture.unwrap_or(&graphics.texture),
                            transform: &graphics.transforms[&(view, instance.owner)],
                            overlay: false,
                        });
                    }
                }
                if !self.standalone {
                    for instance in self.extraction.instances() {
                        if !selected_owners.contains(&instance.owner) {
                            continue;
                        }
                        if graphics
                            .animated_models
                            .geometries(instance.owner)
                            .is_none()
                            && let Some(model) = graphics.models.get(&instance.component.asset)
                            && let Some((_, Some(outline), _)) =
                                model.part(styles.parts.get(&instance.owner).copied())
                            && let Some(transform) =
                                graphics.transforms.get(&(view, instance.owner))
                        {
                            draws.push(SceneDraw {
                                geometry: outline,
                                texture: &graphics.texture,
                                transform,
                                overlay: true,
                            });
                        }
                    }
                }
                if gizmo_origin.is_some()
                    && let Some(transform) = graphics.gizmo_transforms.get(&view)
                {
                    let geometry = match self.gizmo_mode {
                        gizmo::GizmoMode::Translate => &graphics.gizmo_geometry,
                        gizmo::GizmoMode::Rotate => graphics
                            .rotate_gizmo_geometry
                            .as_ref()
                            .unwrap_or(&graphics.gizmo_geometry),
                        gizmo::GizmoMode::Scale => graphics
                            .scale_gizmo_geometry
                            .as_ref()
                            .unwrap_or(&graphics.gizmo_geometry),
                    };
                    draws.push(SceneDraw {
                        geometry,
                        texture: &graphics.texture,
                        transform,
                        overlay: true,
                    });
                }
                if let Some(geometry) = &graphics.trigger_outline
                    && let Some(transform) = graphics.trigger_transforms.get(&view)
                {
                    draws.push(SceneDraw {
                        geometry,
                        texture: &graphics.texture,
                        transform,
                        overlay: true,
                    });
                }
                if !graphics.optical_liquids.contains_key(&view)
                    && let Some(geometry) = &graphics.liquid_geometry
                {
                    draws.push(SceneDraw {
                        geometry,
                        texture: &graphics.texture,
                        transform: &graphics.liquid_transforms[&view],
                        overlay: false,
                    });
                }
                view_draws.push(draws);
                view_casters.push(casters);
            }
            let mut overlays = Vec::new();
            for ui in graphics
                .ui_draws
                .iter()
                .chain(graphics.ui_runtime_text.iter())
                .chain(graphics.ui_focus.iter())
            {
                if styles.ui_owners.contains(&ui.owner) {
                    overlays.push(SceneDraw {
                        geometry: &ui.geometry,
                        texture: ui.texture.as_deref().unwrap_or(&graphics.texture),
                        transform: &graphics.panel_transform,
                        overlay: true,
                    });
                }
            }
            if let (Some(geometry), Some(texture)) =
                (&graphics.panel_geometry, &graphics.panel_texture)
            {
                overlays.push(SceneDraw {
                    geometry,
                    texture,
                    transform: &graphics.panel_transform,
                    overlay: true,
                });
            }
            if let Some(targets) = offscreen.as_ref().filter(|_| styles.fog.is_empty()) {
                let scene_views: Vec<_> = views
                    .iter()
                    .zip(&view_draws)
                    .map(|(view, draws)| voxy_render::SceneView {
                        viewport: view.1,
                        draws,
                    })
                    .collect();
                let mut encoder =
                    graphics
                        .device
                        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                            label: Some("native offscreen viewport frame"),
                        });
                let targets = voxy_render::SceneViewTargets {
                    color: targets.color,
                    depth: targets.depth,
                    xray_depth: targets.xray_depth,
                    resolve: targets.resolve,
                    overlay_depth: targets.overlay_depth,
                };
                if graphics.optical_liquids.is_empty() {
                    graphics.renderer.encode_view_frame_targets(
                        &mut encoder,
                        targets,
                        wgpu::Color::BLACK,
                        &scene_views,
                        &overlays,
                    )?;
                } else {
                    let fluids: Vec<_> = views
                        .iter()
                        .enumerate()
                        .filter_map(|(index, view)| {
                            graphics
                                .optical_liquids
                                .get(&view.0)
                                .map(|fluid| (index, fluid))
                        })
                        .collect();
                    graphics.renderer.encode_view_frame_with_fluids(
                        &mut encoder,
                        targets,
                        wgpu::Color::BLACK,
                        &scene_views,
                        &fluids,
                        &overlays,
                    )?;
                }
                graphics.queue.submit([encoder.finish()]);
                frame_timing.render_submit_us =
                    u64::try_from(render_prep_start.elapsed().as_micros()).unwrap_or(u64::MAX);
                return Ok(());
            }
            let draw_count = view_draws.iter().map(Vec::len).sum::<usize>() + overlays.len();
            let present_start = profile_start.map(|_| Instant::now());
            if styles.fog.is_empty()
                && let Some(fog) = &mut graphics.fog
                && fog.deactivate(&graphics.device)?
            {
                graphics.fog = None;
            }
            if offscreen.is_none() && std::env::var_os("VOXY_WINDOW_PIXEL_PROBE").is_some() {
                if let Some((frame, pixel)) = graphics
                    .host
                    .as_mut()
                    .ok_or("missing presentation surface")?
                    .take_pixel_probe()
                {
                    println!("WINDOW PIXEL frame={frame} rgba_storage={pixel:?}");
                }
                if ((self.trace.pending && self.trace.last_outcome.is_none())
                    || (self.frames > 0 && self.frames.is_multiple_of(60)))
                    && !graphics
                        .host
                        .as_ref()
                        .ok_or("missing presentation surface")?
                        .pixel_probe_pending()
                {
                    let size = self.window.as_ref().ok_or("missing window")?.inner_size();
                    // Stable floor point in the standalone gameplay diagnostic fixture.
                    let point = [size.width / 2, (f64::from(size.height) * 0.775) as u32];
                    if let Err(error) = graphics
                        .host
                        .as_mut()
                        .ok_or("missing presentation surface")?
                        .request_pixel_probe(point)
                    {
                        eprintln!("WINDOW PIXEL unavailable: {error}");
                    }
                }
            }
            if reload_trace_start.is_some()
                && let Some(host) = &mut graphics.host
            {
                host.measure_surface_acquire();
            }
            let outcome = if let Some((_, volume, bounds)) = styles.fog.first() {
                if styles.fog.len() != 1 {
                    return Err("multiple overlapping fog volumes are not yet composed".into());
                }
                if self.msaa4 {
                    return Err("editor fog requires single-sample scene inputs".into());
                }
                if !graphics.optical_liquids.is_empty() {
                    return Err("fog/liquid merged optical depth is not yet available".into());
                }
                if graphics.fog.is_none() {
                    let format = if let Some(targets) = &offscreen {
                        targets.color.texture().format()
                    } else {
                        graphics
                            .host
                            .as_ref()
                            .ok_or("missing presentation surface")?
                            .color_format()
                    };
                    graphics.fog = Some(pollster::block_on(fog_draw::FogDraw::new(
                        &graphics.device,
                        format,
                    ))?);
                }
                let device = graphics.device.clone();
                let other = graphics
                    .geometry_bytes()
                    .saturating_sub(graphics.fog.as_ref().unwrap().allocation_bytes());
                let budget = graphics
                    .residency_cache
                    .geometry_budget
                    .checked_sub(other)
                    .ok_or("fog scene memory budget exceeded")?;
                let fog = graphics.fog.as_mut().unwrap();
                fog.prepare_targets_with_shadow(
                    &device,
                    viewport,
                    &views,
                    styles.shadow,
                    view_casters.iter().map(Vec::len).sum(),
                    budget,
                )?;
                if let Some(targets) = &offscreen {
                    let mut encoder =
                        device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                            label: Some("native offscreen fog frame"),
                        });
                    if let Err(error) = fog.encode(
                        &device,
                        &mut encoder,
                        targets.color,
                        &graphics.renderer,
                        &views,
                        &view_draws,
                        &overlays,
                        *volume,
                        *bounds,
                        styles.light,
                        &view_casters,
                        styles.shadow.map(|(_, settings)| settings),
                    ) {
                        fog.discard_unsubmitted();
                        return Err(error.into());
                    }
                    graphics.queue.submit([encoder.finish()]);
                    fog.submitted(&graphics.queue);
                    frame_timing.render_submit_us =
                        u64::try_from(render_prep_start.elapsed().as_micros()).unwrap_or(u64::MAX);
                    return Ok(());
                }
                let result = graphics
                    .host
                    .as_mut()
                    .ok_or("missing presentation surface")?
                    .render_custom(|encoder, output| {
                        fog.encode(
                            &device,
                            encoder,
                            output,
                            &graphics.renderer,
                            &views,
                            &view_draws,
                            &overlays,
                            *volume,
                            *bounds,
                            styles.light,
                            &view_casters,
                            styles.shadow.map(|(_, settings)| settings),
                        )
                    });
                if matches!(&result, Ok(voxy_render::RenderOutcome::Presented)) {
                    fog.submitted(&graphics.queue);
                } else {
                    // render_custom has already discarded any failed encoder.
                    fog.discard_unsubmitted();
                }
                result?
            } else if !split || views.len() == 1 {
                let mut draws = view_draws.pop().ok_or("missing view draws")?;
                draws.extend(overlays);
                if let Some(fluid) = graphics.optical_liquids.get(&views[0].0) {
                    graphics
                        .host
                        .as_mut()
                        .ok_or("missing presentation surface")?
                        .render_custom(|encoder, output| {
                            fluid.encode(
                                &graphics.renderer,
                                encoder,
                                output,
                                wgpu::Color::BLACK,
                                &draws,
                            );
                            Ok::<_, voxy_render::RendererError>(())
                        })?
                } else {
                    graphics
                        .host
                        .as_mut()
                        .ok_or("missing presentation surface")?
                        .render_scene(&graphics.renderer, &draws)?
                }
            } else {
                let scene_views: Vec<_> = views
                    .iter()
                    .zip(&view_draws)
                    .map(|(view, draws)| voxy_render::SceneView {
                        viewport: view.1,
                        draws,
                    })
                    .collect();
                if graphics.optical_liquids.is_empty() {
                    graphics
                        .host
                        .as_mut()
                        .ok_or("missing presentation surface")?
                        .render_scene_views(&graphics.renderer, &scene_views, &overlays)?
                } else {
                    let fluids: Vec<_> = views
                        .iter()
                        .enumerate()
                        .filter_map(|(index, view)| {
                            graphics.optical_liquids.get(&view.0).map(|f| (index, f))
                        })
                        .collect();
                    graphics
                        .host
                        .as_mut()
                        .ok_or("missing presentation surface")?
                        .render_scene_views_with_fluids(
                            &graphics.renderer,
                            &scene_views,
                            &fluids,
                            &overlays,
                        )?
                }
            };
            let acquire_us_recorded = graphics
                .host
                .as_ref()
                .and_then(SceneSurface::surface_acquire_duration)
                .map_or(0, |elapsed| {
                    u64::try_from(elapsed.as_micros()).unwrap_or(u64::MAX)
                });
            frame_timing.surface_acquire_us = acquire_us_recorded;
            frame_timing.render_submit_us = u64::try_from(render_prep_start.elapsed().as_micros())
                .unwrap_or(u64::MAX)
                .saturating_sub(acquire_us_recorded);
            if let Some(start) = profile_start {
                println!(
                    "ANIMATION FRAME PROFILE frame={} playing={} views={} draws={} animation_us={animation_us:.3} lod_us={lod_us:.3} submit_present_us={:.3} total_cpu_us={:.3} outcome={outcome:?}",
                    self.frames,
                    self.play.playing.is_some(),
                    views.len(),
                    draw_count,
                    present_start.unwrap().elapsed().as_secs_f64() * 1e6,
                    start.elapsed().as_secs_f64() * 1e6
                );
            }
            if self.trace.enabled && self.trace.pending && self.trace.last_outcome != Some(outcome)
            {
                println!(
                    "EDITOR PRESENT frames={} draws={} outcome={outcome:?} positions={:?}",
                    self.frames,
                    draw_count,
                    self.extraction
                        .instances()
                        .iter()
                        .map(|instance| (instance.owner, instance.world.w_axis))
                        .collect::<Vec<_>>()
                );
            }
            self.trace.last_outcome = Some(outcome);
            if let Some(panels) = &mut self.panels {
                panels.frame_outcome(outcome);
            }
            if outcome == RenderOutcome::Presented {
                if !styles.fog.is_empty() && self.trace.enabled {
                    println!(
                        "EDITOR FOG PRESENT frame={} views={} owner={:?} shadow={} casters={} gpu_casters={}",
                        self.frames + 1,
                        views.len(),
                        styles.fog[0].0,
                        styles.shadow.is_some(),
                        view_casters.iter().map(Vec::len).sum::<usize>(),
                        gpu_caster_draws
                    );
                    for owner in &gpu_caster_owners {
                        if let Some((ticks, palette)) =
                            graphics.animated_models.pose_evidence(*owner)
                        {
                            println!(
                                "EDITOR FOG GPU POSE frame={} owner={owner:?} ticks={ticks} palette={palette}",
                                self.frames + 1
                            );
                        }
                    }
                }
                self.ui_live.frame_presented();
                graphics.ui_presented |= self.ui_live.ready();
                self.trace.pending = false;
                self.frames += 1;
                if let Some(previous) = &mut self.reload_frame_sample {
                    let now = Instant::now();
                    if self.frames > 1 {
                        let (tick_us, draw_us) = reload_trace_start
                            .zip(reload_trace_after_tick)
                            .map_or((0, 0), |(start, tick)| {
                                (
                                    tick.duration_since(start).as_micros(),
                                    now.duration_since(tick).as_micros(),
                                )
                            });
                        let acquire_us = graphics
                            .host
                            .as_ref()
                            .and_then(SceneSurface::surface_acquire_duration)
                            .map_or(0, |elapsed| elapsed.as_micros());
                        println!(
                            "MODEL FRAME frame={} interval_us={} tick_us={tick_us} draw_us={draw_us} acquire_us={acquire_us} playing={}",
                            self.frames,
                            now.duration_since(*previous).as_micros(),
                            self.play.playing.is_some()
                        );
                    }
                    *previous = now;
                }
            }
        }
        Ok(())
    }

    pub(crate) fn split_views(&self) -> bool {
        self.secondary_camera.is_some() && self.play.playing.is_none() && !self.standalone
    }

    pub(crate) fn activate_view(&mut self, view: u8) -> Result<(), Box<dyn std::error::Error>> {
        if view != self.active_view && self.split_views() {
            self.finish_drag(false)?;
            self.camera_drag = None;
            if let Some(other) = &mut self.secondary_camera {
                std::mem::swap(&mut self.camera, other);
            }
            self.active_view = view;
            self.update_edit_title();
        }
        Ok(())
    }

    pub(crate) fn view_pointer(
        &mut self,
        cursor: Vec2,
        size: Vec2,
    ) -> Result<Option<(Vec2, Vec2, Vec2)>, Box<dyn std::error::Error>> {
        if !self.split_views() || size.x < 2. {
            return Ok(Some((cursor, size, Vec2::ZERO)));
        }
        let regions = view_layout::regions([size.x as u32, size.y as u32], true);
        let Some((view, local, view_size)) = view_layout::hit(&regions, cursor) else {
            return Ok(None);
        };
        self.activate_view(view)?;
        Ok(Some((local, view_size, cursor - local)))
    }

    pub(crate) fn active_camera_size(&self, size: Vec2) -> Vec2 {
        if self.split_views() && size.x >= 2. {
            let left = (size.x * 0.5).floor();
            Vec2::new(
                if self.active_view == 0 {
                    left
                } else {
                    size.x - left
                },
                size.y,
            )
        } else {
            size
        }
    }

    pub(crate) fn cursor_in_viewport(&self, cursor: Vec2) -> bool {
        let Some(window) = &self.window else {
            return false;
        };
        let scale = window.scale_factor() as f32;
        let size = window.inner_size();
        let size = Vec2::new(size.width as f32, size.height as f32) / scale;
        let cursor = cursor / scale;
        let (left, right) = panels::side_widths(size);
        cursor.x >= left && cursor.x < size.x - right && cursor.y >= 0. && cursor.y < size.y
    }

    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn update_editor_panels_for_frame(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let Some(window) = &self.window else {
            return Ok(());
        };
        if self.panels.is_none() {
            return Ok(());
        }
        let size = window.inner_size().to_logical::<f32>(window.scale_factor());
        if size.width <= 0.0 || size.height <= 0.0 {
            return Ok(());
        }
        if self.component_edit.is_some()
            && (self.field.is_none() || !matches!(self.inspector, InspectorMode::Components(_)))
        {
            self.component_edit = None;
        }
        let preview_phase = self
            .authoring
            .animation_preview
            .as_ref()
            .filter(|preview| self.instances.get(self.selected) == Some(&preview.owner))
            .map(|preview| preview.phase);
        let retarget_draft = self.retarget_draft.is_some();
        let bone_picker_page = self
            .retarget_picker
            .as_ref()
            .map(|picker| (picker.choices.len(), picker.page));
        let texture_has_image = self
            .instances
            .get(self.selected)
            .and_then(|node| {
                let model = self
                    .scene
                    .component::<ModelInstance>(*node)
                    .ok()
                    .flatten()?;
                let asset = self.catalog.snapshot(&model.asset)?;
                let part = self.scene.component::<ModelPart>(*node).ok().flatten()?;
                asset.value().nodes.get(part.node as usize)?.image
            })
            .is_some();
        let (focused, deleted_page) = self.panels.as_ref().map_or((None, 0), |panels| {
            (panels.focus.focused(), panels.deleted_page)
        });
        let profiler =
            (self.inspector == InspectorMode::Profiler).then(|| self.capture_profiler_snapshot());
        let mut key = PanelRevisionKey {
            scene_id: self.scene.identity(),
            scene_token: self.scene.change_token(),
            history_doc_ptr: self
                .authoring
                .history
                .as_ref()
                .map_or(0, |history| std::ptr::from_ref(history.current()) as usize),
            retarget_draft,
            bone_picker_page,
            preview_phase_bits: preview_phase.map(f64::to_bits),
            deleted_page,
            focused,
            selected: self.selected,
            extra_selected: self.extra_selected.clone(),
            size_bits: [size.width.to_bits(), size.height.to_bits()],
            playing: self.play.playing.is_some(),
            inspector: self.inspector,
            profiler,
            texture_has_image,
            resource_notice: self.selected_model_notice(),
            prefab_choice: self
                .authoring
                .prefab_assets
                .get(self.authoring.prefab_choice)
                .cloned(),
            import_config: self.active_import_config(),
            field: self.field.clone(),
            scroll: self.tree_scroll,
            parenting: self.parenting.is_some(),
            follow_pick: self.follow_pick.as_ref().map(|pick| pick.key),
        };
        if self.panel_cache.as_ref() != Some(&key) {
            let document = self.panel_document()?;
            self.reconcile_component_edit(&document)?;
            key.field.clone_from(&self.field);
            key.inspector = self.inspector;
            let bone_picker = self
                .retarget_picker
                .as_ref()
                .map(|p| (p.choices.clone(), p.page));
            let overrides = self.prefab_overridden_fields(&document)?;
            let collection_resets = self.prefab_collection_resets(&document)?;
            let order_resets = self.prefab_collection_order_resets(&document)?;
            let deleted_items = self.prefab_collection_deleted_items(&document)?;
            let deleted_resets = deleted_items.keys().copied().collect();
            let texture_label = if texture_has_image {
                "Texture: PNG/JPEG"
            } else {
                "Texture: none"
            };
            let prefab_label = key
                .prefab_choice
                .as_ref()
                .map_or_else(|| "Prefab: none".into(), |id| format!("Prefab: {}", id.0));
            let panels = self.panels.as_mut().ok_or("missing panels")?;
            panels.preview_phase = preview_phase;
            panels.retarget_draft = retarget_draft;
            panels.bone_picker = bone_picker;
            panels.collection_deleted_resets = deleted_resets;
            panels.collection_deleted_items = deleted_items;
            panels.collection_order_resets = order_resets;
            panels.collection_resets = collection_resets;
            panels.overridden_fields = overrides;
            panels.extra_selected.clone_from(&key.extra_selected);
            panels.follow_pick = key.follow_pick;
            if let Some(pick) = &self.follow_pick {
                panels.pick_title = pick.purpose.title();
            }
            panels.resource_notice.clone_from(&key.resource_notice);
            panels.profiler.clone_from(&key.profiler);
            panels.model_import_config = match key.import_config {
                Some(crate::audio_settings::ActiveImportConfig::Model(cfg)) => Some(cfg),
                _ => None,
            };
            let audio_import_cfg = match key.import_config {
                Some(crate::audio_settings::ActiveImportConfig::Audio(cfg)) => Some(cfg),
                _ => None,
            };
            let mesh = panels.build(
                &document,
                key.selected,
                Vec2::new(size.width, size.height),
                key.playing,
                key.field.as_ref().map(|(id, text)| (*id, text.as_str())),
                key.scroll,
                key.parenting,
                key.inspector,
                texture_label,
                &prefab_label,
                audio_import_cfg,
            )?;
            if let Some(graphics) = &mut self.graphics {
                graphics.panel_geometry =
                    Some(graphics.renderer.upload_mesh(&graphics.device, &mesh)?);
            }
            self.panel_cache = Some(key);
        }
        Ok(())
    }

    fn update_ui_focus_ring(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let ring = self
            .ui_live
            .focus_snapshot()
            .and_then(|snapshot| self.game_ui_input.focus_ring(snapshot));
        let Some(graphics) = &mut self.graphics else {
            return Ok(());
        };
        graphics.residency_cache.geometry_live = graphics.geometry_bytes();
        let deferred = ring.as_ref().is_some_and(|ring| {
            graphics
                .ui_focus_deferred
                .as_ref()
                .is_some_and(|(prior, state)| {
                    prior == ring && *state == graphics.residency_cache.state()
                })
        });
        if graphics.ui_focus_key != ring && !deferred {
            if let Some(ring) = &ring {
                let mesh = ring.mesh()?;
                graphics.residency_cache.geometry_live = graphics.geometry_bytes();
                match ui_live::upload_on(
                    &graphics.renderer,
                    &graphics.device,
                    &graphics.queue,
                    &mut graphics.residency_cache,
                    &[mesh],
                ) {
                    Ok(draws) => {
                        graphics.ui_focus = draws;
                        graphics.ui_focus_key = Some(ring.clone());
                        graphics.ui_focus_deferred = None;
                    }
                    Err(error) => {
                        graphics.ui_focus.clear();
                        graphics.ui_focus_key = None;
                        graphics.residency_cache.geometry_live = graphics.geometry_bytes();
                        graphics.ui_focus_deferred =
                            Some((ring.clone(), graphics.residency_cache.state()));
                        eprintln!("GAME UI FOCUS DEFERRED: {error}");
                    }
                }
            } else {
                graphics.ui_focus.clear();
                graphics.ui_focus_key = None;
                graphics.ui_focus_deferred = None;
            }
        }
        Ok(())
    }

    fn collect_animation_requests(
        &self,
        styles: &frame_styles::FrameStyles,
    ) -> Vec<animated_models::Request> {
        self.extraction
            .instances()
            .iter()
            .filter_map(|instance| {
                if styles.parts.contains_key(&instance.owner) {
                    return None;
                }
                let published = self
                    .graphics
                    .as_ref()?
                    .models
                    .get(&instance.component.asset)?;
                let model = published.animated_model.as_ref()?.clone();
                let settings = self
                    .scene
                    .component::<ModelAnimation>(instance.owner)
                    .ok()
                    .flatten()
                    .cloned()
                    .unwrap_or(ModelAnimation {
                        clip: (!model.animations.is_empty()).then_some(0),
                        speed: 1.0,
                        ..ModelAnimation::default()
                    });
                let frame = if self.play.playing.is_some() || self.standalone {
                    self.play.animations.frame(instance.owner, &model)
                } else if let Some(preview) =
                    self.preview_animation_frame(instance.owner, &model, &settings)
                {
                    Some(preview)
                } else if !settings.morph_weights.is_empty() {
                    match self.graphics.as_ref()?.animated_models.authoring_frame(
                        instance.owner,
                        &model,
                        &settings,
                    ) {
                        Ok(frame) => Some(frame),
                        Err(error) => {
                            eprintln!(
                                "MODEL AUTHORING retained previous frame for {:?}: {error}",
                                instance.owner
                            );
                            None
                        }
                    }
                } else {
                    return None;
                };
                Some(animated_models::Request {
                    publication: published.publication.clone(),
                    owner: instance.owner,
                    frame,
                    model,
                    settings,
                    lod: published.animated_lod.clone(),
                    textures: published.animated_textures.clone(),
                    texture_storage: published._images.clone(),
                })
            })
            .collect()
    }
}
