//! Play mode: advancing the game, standalone start and play toggling.
//!
//! Methods of [`App`] split out of lib.rs (plan step C4); they keep the same
//! bodies and private access through `crate::*`.

use crate::*;

impl App {
    pub(crate) fn animation_models(&self) -> BTreeMap<AssetId, Arc<voxy_model::ModelAsset>> {
        // Simulation also owns inactive/offscreen models whose GPU residency may
        // have been evicted. Prefer the displayed publication when it exists so
        // deferred uploads still animate the same accepted revision as rendering.
        let mut models: BTreeMap<_, _> = self
            .scene
            .components::<ModelInstance>()
            .filter_map(|(_, instance)| {
                let resource = self.catalog.snapshot(&instance.asset)?;
                Some((
                    instance.asset.clone(),
                    resource.value().animated.as_ref()?.clone(),
                ))
            })
            .collect();
        if let Some(graphics) = &self.graphics {
            models.extend(graphics.models.iter().filter_map(|(id, resource)| {
                resource
                    .animated_model
                    .as_ref()
                    .map(|model| (id.clone(), model.clone()))
            }));
        }
        for (_, profile) in self.scene.components::<ModelRetarget>() {
            let source = AssetId(profile.source.clone());
            if let Some(asset) = self.catalog.snapshot(&source)
                && let Some(model) = asset.value().animated.as_ref()
            {
                models.insert(source, model.clone());
            }
        }
        models
    }

    pub(crate) fn advance_game(&mut self, elapsed: f64) -> Result<(), Box<dyn std::error::Error>> {
        if self.play_paused {
            return Ok(());
        }
        self.advance_game_frame(voxy_scene::SimulationAdvance::Elapsed(elapsed))
    }

    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    pub(super) fn advance_game_frame(
        &mut self,
        advance: voxy_scene::SimulationAdvance,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let elapsed = match advance {
            voxy_scene::SimulationAdvance::Elapsed(dt) => dt,
            voxy_scene::SimulationAdvance::SingleStep => scene_limits::SIMULATION.fixed_step,
        };
        if !elapsed.is_finite() || elapsed < 0. {
            return Err("invalid game elapsed time".into());
        }
        if self.restore_play_frozen() {
            return Ok(());
        }
        if let Some(gamepad) = &mut self.gamepad {
            let jump = self
                .play
                .player_input
                .state("jump")
                .is_some_and(|state| state.pressed);
            if jump && !self.jump_was_pressed {
                let _ = gamepad.rumble(0.2, 60);
            }
            self.jump_was_pressed = jump;
        }
        let step_wall_start = Instant::now();
        let mut timing = frame_attribution::DomainTimingUs::default();
        let anim_start = Instant::now();
        let models = self.animation_models();
        self.play.animations.synchronize(&self.scene)?;
        let mut sim_animation_ns =
            u64::try_from(anim_start.elapsed().as_nanos()).unwrap_or(u64::MAX);
        let mut sim_physics_ns = 0_u64;
        let mut sim_triggers_ns = 0_u64;
        let mut audio_ns = 0_u64;
        if let Some(simulation) = &mut self.play.simulation {
            if let Some(actions) = &mut self.play.ui_actions {
                for result in actions.dispatch(&self.scene, simulation.commands())? {
                    if let Err(error) = result {
                        eprintln!("GAME UI ACTION FAILED: {error}");
                    }
                }
            }
            if let Some(physics) = &mut self.play.physics {
                let sync_start = Instant::now();
                physics.synchronize(&self.scene)?;
                sim_physics_ns = sim_physics_ns.saturating_add(
                    u64::try_from(sync_start.elapsed().as_nanos()).unwrap_or(u64::MAX),
                );
            }
            let schedule = animation_runtime::schedule()?;
            let sim_wall_start = Instant::now();
            let resolve_joint = |id: &voxy_scene::ObjectId| {
                self.object_ids
                    .iter()
                    .zip(&self.instances)
                    .find_map(|(candidate, node)| (candidate == id).then_some(*node))
            };
            let frame_result = simulation.advance_frame_with_delivery(
                &mut self.scene,
                advance,
                |scene, behaviors, dt| {
                    let mut animation_events = Vec::new();
                    let mut platform_motion = voxy_gameplay::PlatformMotion::default();
                    let result = schedule.run_scene(scene, |system, mut access| {
                        let sys_start = Instant::now();
                        if system == "angular.step" {
                            if let Some(motion) = &mut self.play.angular_motion {
                                motion.fixed_scoped(access, dt).map_err(|e| {
                                    voxy_gameplay::GameplayFixedError::Motion(e.to_string())
                                })?;
                            }
                        } else if system == "kinematic.step" {
                            let motion_error = |e: voxy_gameplay::GameplayError| {
                                voxy_gameplay::GameplayFixedError::Motion(e.to_string())
                            };
                            access
                                .require_read("character.physics")
                                .map_err(|e| motion_error(e.into()))?;
                            let couple_dynamic = self.play.liquid.as_ref().is_some_and(
                                voxy_gameplay::SceneLiquidRuntime::couples_kinematic_boundaries,
                            );
                            platform_motion = voxy_gameplay::step_kinematic_bodies_with_dynamics(
                                access.write().map_err(|e| motion_error(e.into()))?,
                                self.play.physics.as_ref(),
                                dt,
                                couple_dynamic,
                            )
                            .map_err(motion_error)?;
                        } else if system == "dynamics.step" {
                            voxy_gameplay::SceneDynamics {
                                animation: self.play.animation_2d.as_mut(),
                                particles: self.play.particles.as_mut(),
                                decals: self.play.decals.as_mut(),
                                physics_2d: self.play.physics_2d.as_mut(),
                                physics_3d: self.play.physics_3d.as_mut(),
                            }
                            .fixed_scoped(
                                access,
                                behaviors,
                                &mut platform_motion,
                                dt,
                                resolve_joint,
                            )
                            .map_err(|e| {
                                voxy_gameplay::GameplayFixedError::Motion(e.to_string())
                            })?;
                        } else if system == "joint.step" {
                            let motion_error =
                                |error: String| voxy_gameplay::GameplayFixedError::Motion(error);
                            let scene = access.write().map_err(|e| motion_error(e.to_string()))?;
                            voxy_gameplay::step_scene_physics_joints(
                                scene,
                                resolve_joint,
                                dt as f32,
                                &mut platform_motion,
                            )
                            .map_err(motion_error)?;
                        } else if system == "character.step" {
                            access.require_write("liquid.world").map_err(|e| {
                                voxy_gameplay::GameplayFixedError::Motion(e.to_string())
                            })?;
                            let mut liquid = self.play.liquid.clone();
                            if let Some(runtime) = &mut liquid {
                                let motion_error = |error: voxy_gameplay::GameplayError| {
                                    voxy_gameplay::GameplayFixedError::Motion(error.to_string())
                                };
                                let scene = access.write().map_err(|e| motion_error(e.into()))?;
                                runtime
                                    .resolve_platform_tick(
                                        scene,
                                        self.play.physics.as_ref(),
                                        dt,
                                        &mut platform_motion,
                                    )
                                    .map_err(motion_error)?;
                            }
                            access
                                .require_write("animation.playback")
                                .map_err(|error| {
                                    voxy_gameplay::GameplayFixedError::Motion(error.to_string())
                                })?;
                            let graphs = graph_binding::prepare(
                                access.read().map_err(|e| {
                                    voxy_gameplay::GameplayFixedError::Motion(e.to_string())
                                })?,
                                &models,
                                dt,
                            )
                            .map_err(voxy_gameplay::GameplayFixedError::Motion)?;
                            let candidate = if let Some(physics) = &mut self.play.physics {
                                access.require_write("character.physics").map_err(|error| {
                                    voxy_gameplay::GameplayFixedError::Motion(error.to_string())
                                })?;
                                access.require_write("player.input").map_err(|error| {
                                    voxy_gameplay::GameplayFixedError::Motion(error.to_string())
                                })?;
                                let scene = access.write().map_err(|error| {
                                    voxy_gameplay::GameplayFixedError::Motion(error.to_string())
                                })?;
                                let result =
                                    physics.with_platform_motion(&mut platform_motion, |physics| {
                                        locomotion::fixed_step(
                                            &self.play.animations,
                                            scene,
                                            &models,
                                            physics,
                                            &mut self.play.player_input,
                                            dt,
                                        )
                                    });
                                if result.is_err() {
                                    platform_motion.rollback(scene).map_err(|error| {
                                        voxy_gameplay::GameplayFixedError::Motion(error.to_string())
                                    })?;
                                }
                                result.map_err(|error| match error {
                                    voxy_gameplay::CharacterTickError::Physics(error) => {
                                        voxy_gameplay::GameplayFixedError::Physics(error)
                                    }
                                    voxy_gameplay::CharacterTickError::Preparation(error) => {
                                        voxy_gameplay::GameplayFixedError::Motion(error.to_string())
                                    }
                                })?
                            } else {
                                let candidate = self
                                    .play
                                    .animations
                                    .prepare_wall(
                                        access.read().map_err(|error| {
                                            voxy_gameplay::GameplayFixedError::Motion(
                                                error.to_string(),
                                            )
                                        })?,
                                        &models,
                                        dt,
                                    )
                                    .map_err(|e| {
                                        voxy_gameplay::GameplayFixedError::Motion(e.to_string())
                                    })?;
                                if candidate.requires_pose_preparation()
                                    || !candidate.motions().is_empty()
                                    || !candidate.trajectories().is_empty()
                                {
                                    return Err(voxy_gameplay::GameplayFixedError::Motion(
                                        "root motion requires a physics runtime".into(),
                                    ));
                                }
                                access.require_write("player.input").map_err(|error| {
                                    voxy_gameplay::GameplayFixedError::Motion(error.to_string())
                                })?;
                                self.play.player_input.finish_frame();
                                candidate
                            };
                            if let Some(runtime) = &mut liquid {
                                runtime
                                    .publish_body_pose(access.write().map_err(|e| {
                                        voxy_gameplay::GameplayFixedError::Motion(e.to_string())
                                    })?)
                                    .map_err(|e| {
                                        voxy_gameplay::GameplayFixedError::Motion(e.to_string())
                                    })?;
                            }
                            graphs
                                .publish(access.write().map_err(|e| {
                                    voxy_gameplay::GameplayFixedError::Motion(e.to_string())
                                })?)
                                .map_err(voxy_gameplay::GameplayFixedError::Motion)?;
                            self.play.animations = candidate;
                            self.play.liquid = liquid;
                        } else if let Some(physics) = &mut self.play.physics {
                            physics
                                .run_scoped_system(system, access, &mut self.play.player_input, dt)
                                .map_err(voxy_gameplay::GameplayFixedError::Physics)?;
                        }
                        animation_events.extend(self.play.animations.take_events());
                        let sys_ns =
                            u64::try_from(sys_start.elapsed().as_nanos()).unwrap_or(u64::MAX);
                        if matches!(
                            system,
                            "angular.step"
                                | "dynamics.step"
                                | "kinematic.step"
                                | "joint.step"
                                | "character.step"
                        ) || self.play.physics.is_some()
                        {
                            sim_physics_ns = sim_physics_ns.saturating_add(sys_ns);
                        } else {
                            sim_animation_ns = sim_animation_ns.saturating_add(sys_ns);
                        }
                        Ok::<_, voxy_gameplay::GameplayFixedError>(())
                    });
                    let trig_start = Instant::now();
                    let triggers = result.and_then(|()| {
                        let mut sample = || {
                            if self.play.triggers.is_none() {
                                self.play.triggers = Some(voxy_gameplay::TriggerTracker::new(
                                    scene,
                                    voxy_gameplay::MAX_TRIGGER_PAIRS,
                                )?);
                            }
                            let tracker = self.play.triggers.as_mut().expect("initialized tracker");
                            if let Some(physics) = &mut self.play.physics {
                                tracker.sample_character_tick(scene, physics)
                            } else {
                                tracker.sample_tick(scene, None)
                            }
                        };
                        sample().map_err(|error| voxy_scene::SystemFailure {
                            system: "trigger.sample".into(),
                            error: voxy_gameplay::GameplayFixedError::Physics(error),
                        })
                    });
                    sim_triggers_ns = sim_triggers_ns.saturating_add(
                        u64::try_from(trig_start.elapsed().as_nanos()).unwrap_or(u64::MAX),
                    );
                    for (owner, event) in animation_events {
                        behaviors.animation_event(scene, owner, &event.name, event.phase);
                    }
                    for event in triggers? {
                        if let Some(transfer) = &mut self.portable
                            && transfer.events.len() < 1024
                        {
                            transfer.events.push(event);
                        }
                        voxy_gameplay::SceneSwitch::trigger(scene, event).map_err(|error| {
                            voxy_scene::SystemFailure {
                                system: "trigger.switch".into(),
                                error: voxy_gameplay::GameplayFixedError::Motion(error.to_string()),
                            }
                        })?;
                        behaviors.trigger_event(scene, event);
                        if event.phase == voxy_scene::TriggerPhase::Enter
                            && let Some(trigger_decal) = scene
                                .component::<voxy_gameplay::TriggerDecal3D>(event.trigger)
                                .map_err(|error| voxy_scene::SystemFailure {
                                    system: "trigger.decal".into(),
                                    error: voxy_gameplay::GameplayFixedError::Motion(
                                        error.to_string(),
                                    ),
                                })?
                            && let Ok(world) = scene.world_matrix(event.trigger)
                            && let Some(decals) = &mut self.play.decals
                        {
                            let (scale, rotation, translation) =
                                world.to_scale_rotation_translation();
                            decals
                                .spawn_triggered(
                                    scene,
                                    event.trigger,
                                    voxy_scene::Transform {
                                        translation,
                                        rotation,
                                        scale,
                                    },
                                    trigger_decal.decal,
                                )
                                .map_err(|error| voxy_scene::SystemFailure {
                                    system: "trigger.decal".into(),
                                    error: voxy_gameplay::GameplayFixedError::Motion(
                                        error.to_string(),
                                    ),
                                })?;
                        }
                        if event.phase == voxy_scene::TriggerPhase::Exit
                            && let Some(trigger_decal) = scene
                                .component::<voxy_gameplay::TriggerDecal3D>(event.trigger)
                                .map_err(|error| voxy_scene::SystemFailure {
                                    system: "trigger.decal".into(),
                                    error: voxy_gameplay::GameplayFixedError::Motion(
                                        error.to_string(),
                                    ),
                                })?
                            && trigger_decal.despawn_on_exit
                            && let Some(decals) = &mut self.play.decals
                        {
                            decals
                                .remove_triggered(scene, event.trigger)
                                .map_err(|error| voxy_scene::SystemFailure {
                                    system: "trigger.decal".into(),
                                    error: voxy_gameplay::GameplayFixedError::Motion(
                                        error.to_string(),
                                    ),
                                })?;
                        }
                    }
                    Ok::<_, voxy_scene::SystemFailure<voxy_gameplay::GameplayFixedError>>(())
                },
            );
            if let Err(voxy_scene::SimulationStepError::System {
                completed_steps, ..
            }) = &frame_result
            {
                self.play.simulation_ticks = self
                    .play
                    .simulation_ticks
                    .saturating_add(u64::try_from(*completed_steps)?);
            }
            let frame = frame_result?;
            voxy_gameplay::synchronize_rigid_bodies(
                &self.scene,
                self.play.physics_2d.as_mut(),
                self.play.physics_3d.as_mut(),
                resolve_joint,
            )?;
            let sim_wall_ns =
                u64::try_from(sim_wall_start.elapsed().as_nanos()).unwrap_or(u64::MAX);
            if self.portable.is_none()
                && let Some(audio) = self.audio.play_mut()
            {
                let audio_start = Instant::now();
                audio_play::schedule()?.run_scene(&mut self.scene, |_, access| {
                    audio.advance_scoped(access, frame.time.steps)
                })?;
                audio_ns = u64::try_from(audio_start.elapsed().as_nanos()).unwrap_or(u64::MAX);
            }
            self.play.simulation_ticks = self
                .play
                .simulation_ticks
                .saturating_add(u64::try_from(frame.time.steps)?);
            let cmd_start = Instant::now();
            for result in frame.commands {
                result?;
            }
            let cmd_ns = u64::try_from(cmd_start.elapsed().as_nanos()).unwrap_or(u64::MAX);
            if let Some(physics) = &mut self.play.physics {
                let sync_start = Instant::now();
                physics.synchronize(&self.scene)?;
                sim_physics_ns = sim_physics_ns.saturating_add(
                    u64::try_from(sync_start.elapsed().as_nanos()).unwrap_or(u64::MAX),
                );
            }
            if let Some(transfer) = &mut self.portable {
                let start = Instant::now();
                transfer.mix(&self.scene, self.audio.play_mut(), frame.time.steps)?;
                transfer.clock = (transfer.clock + elapsed as f32).min(86_400.);
                audio_ns = u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX);
            }
            let consumed_ns = sim_physics_ns
                .saturating_add(sim_triggers_ns)
                .saturating_add(cmd_ns);
            let behaviors_ns = sim_wall_ns
                .saturating_sub(consumed_ns)
                .saturating_add(sim_triggers_ns)
                .saturating_add(cmd_ns);
            timing.triggers_behaviors_us = behaviors_ns / 1_000;
        }
        let follow_start = Instant::now();
        self.update_follow_camera(elapsed)?;
        sim_physics_ns = sim_physics_ns
            .saturating_add(u64::try_from(follow_start.elapsed().as_nanos()).unwrap_or(u64::MAX));
        if self.portable.is_some() || self.replay_viewport.is_some() {
            let start = Instant::now();
            self.game_ui_input
                .advance_replay(&self.scene, self.replay_viewport, elapsed as f32)?;
            timing.ui_layout_us = u64::try_from(start.elapsed().as_micros()).unwrap_or(u64::MAX);
        }
        timing.physics_motion_us = sim_physics_ns / 1_000;
        timing.animation_us = sim_animation_ns / 1_000;
        timing.audio_us = audio_ns / 1_000;
        timing.total_cpu_us =
            u64::try_from(step_wall_start.elapsed().as_micros()).unwrap_or(u64::MAX);
        self.pending_step_timing.accumulate(timing);
        if let Some(target) = self.pending_play_scene_transition.take() {
            self.transition_play_scene(&target)?;
        }
        Ok(())
    }

    pub(crate) fn start_standalone(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.start_with_assets(true)
    }

    pub(crate) fn start_with_assets(
        &mut self,
        standalone: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if self.play.playing.is_some() || self.audio.is_pending() {
            return Err("game session is already running or starting".into());
        }
        let required = self.required_cpu_model_assets();
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            self.tick()?;
            for id in &required {
                if let Some(voxy_assets::AssetStatus::Failed(error)) = self.catalog.status(id) {
                    return Err(format!("game asset {} failed: {error}", id.0).into());
                }
            }
            if required
                .iter()
                .all(|id| self.catalog.snapshot(id).is_some())
            {
                break;
            }
            if Instant::now() >= deadline {
                return Err("game resource imports timed out".into());
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        self.validate_authoring_document(&self.authoring_document()?)?;
        let previous = self.standalone;
        self.standalone = standalone;
        if let Err(error) = self.toggle_play() {
            self.standalone = previous;
            return Err(error);
        }
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    pub(crate) fn toggle_play(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.play.playing.is_none()
            && !self.audio.is_pending()
            && let Some(issue) = self.fog_issue()
        {
            return Err(format!("Cannot start Play with the current fog preview. {issue}").into());
        }
        if self.model_relink.is_some() || self.model_relink_draft.is_some() {
            return Err("finish model relink before changing Play mode".into());
        }
        if self.restore_barrier.is_some() {
            return Err("finish or cancel restoration before changing Play mode".into());
        }
        if self.retarget_draft.is_some() {
            return Err("apply or cancel the retarget profile edit before Play".into());
        }
        self.finish_drag(false)?;
        self.clear_panel_interactions();
        if self.audio.is_pending() && self.play.playing.is_none() {
            self.close_audio_device();
            self.update_edit_title();
            return Ok(());
        }
        // Play/Stop replaces the graph and its generational handles. Runtime UI
        // publications and input belong to that graph, including retained layout
        // snapshots that cancel() intentionally preserves for focus handling.
        self.game_ui_input = game_ui_input::GameUiInput::new();
        self.rebind = None;
        self.retired_ui_workers.extend(self.ui_live.close());
        if let Some(graphics) = &mut self.graphics {
            graphics.ui_draws.clear();
            graphics.ui_presented = false;
            graphics.ui_focus.clear();
            graphics.ui_focus_key = None;
            graphics.ui_focus_deferred = None;
        }
        if let Some(expected) = self.play.playing.take() {
            self.active_play_scene = None;
            self.pending_play_scene_transition = None;
            self.close_play_audio();
            self.close_audio_device();
            self.clear_play_pause();
            let stopped = self.play.stop(&mut self.scene);
            if let Some(graphics) = &mut self.graphics {
                graphics.animated_models.clear();
            }
            self.restore_authoring()?;
            self.restore_edit_view();
            if self.authoring_document()? != expected {
                return Err("Stop failed to restore authoring scene".into());
            }
            stopped?;
        } else {
            for id in self.required_cpu_model_assets() {
                if !self.available.contains(&id) && self.catalog.snapshot(&id).is_none() {
                    return Err(
                        format!("game model {} is unresolved in the asset manifest", id.0).into(),
                    );
                }
            }
            locomotion::validate_scene(&self.scene, &self.animation_models())?;
            CharacterPhysics::new(&self.scene, 128, 128)
                .with_depenetration(true)
                .validate_start(&self.scene)?;
            if let Some(runtime) = self
                .authoring
                .authoring_project
                .liquid_runtime(&self.scene)?
            {
                voxy_gameplay::validate_game_descriptors_with_liquid_runtime(
                    &self.scene,
                    128,
                    &runtime.0,
                )?;
            } else {
                voxy_gameplay::validate_game_descriptors(&self.scene, 128)?;
            }
            self.validate_live_joints()?;
            let audio = match self.audio.prepare_start(
                &self.scene,
                &self.authoring.authoring_project,
                self.live_audio_window(),
            )? {
                audio_session::AudioStart::Pending => {
                    self.update_edit_title();
                    return Ok(());
                }
                audio_session::AudioStart::Ready(audio) => audio,
            };
            self.edit_view = self.capture_edit_view();
            let started = (|| -> Result<(), Box<dyn std::error::Error>> {
                self.play.player_input = voxy_gameplay::player_input_with_gamepad()?;
                let authoring_before_play = self.authoring_document()?;
                self.restore_authoring()?; // Detached runtime graph, fresh generational handles.
                let liquid = self
                    .authoring
                    .authoring_project
                    .liquid_runtime(&self.scene)?;
                let mut actions = voxy_gameplay::UiActionHandlers::new(&self.scene, 128, 128, 128);
                crate::ui_action_codecs::register_handlers(&mut actions)?;
                if let Some(setup) = &mut self.ui_action_setup {
                    setup.configure(&mut actions)?;
                }
                let (liquid, optics) = liquid.map_or((None, Vec::new()), |(runtime, optics)| {
                    (Some(runtime), optics)
                });
                self.play.liquid_optics = optics;
                self.play.liquid = liquid;
                self.play.playing = Some(authoring_before_play);
                self.authoring.animation_preview = None;
                self.play.ui_actions = Some(actions);
                self.play.simulation =
                    Some(SceneSimulation::new(&self.scene, scene_limits::SIMULATION)?);
                if let Some(setup) = &mut self.behavior_setup {
                    let simulation = self.play.simulation.as_mut().expect("new simulation");
                    setup.configure(&mut self.scene, simulation)?;
                    simulation.reset_interpolation(&self.scene)?;
                }
                if self
                    .scene
                    .components::<ModelAnimationGraph>()
                    .next()
                    .is_some()
                {
                    let models = self.animation_models();
                    graph_binding::bind(&mut self.scene, &models)?;
                }
                let routes = voxy_gameplay::prepare_npc_routes_with_resolver(
                    &self.scene,
                    128,
                    &mut voxy_gameplay::SupportQueryBudget::new(65_536)?,
                    |id| {
                        self.object_ids
                            .iter()
                            .zip(&self.instances)
                            .find_map(|(candidate, node)| (candidate == id).then_some(*node))
                    },
                )?;
                for (owner, route) in routes {
                    self.scene.insert_component(owner, route)?;
                }
                let has_characters = self.scene.components::<CharacterBody>().next().is_some()
                    || self.scene.components::<BoxCollider>().next().is_some();
                if has_characters {
                    self.play.physics =
                        Some(CharacterPhysics::new(&self.scene, 128, 128).with_depenetration(true));
                }
                self.play.angular_motion =
                    Some(voxy_gameplay::AngularMotionBatch::new(&self.scene, 128)?);
                self.play.physics_2d =
                    Some(voxy_gameplay::Scene2dPhysics::build(&self.scene, 256)?);
                self.play.animation_2d = Some(voxy_gameplay::Scene2dAnimation::build(&self.scene)?);
                self.play.particles =
                    Some(voxy_gameplay::ParticleSystem::build(&self.scene, 4096)?);
                self.play.decals = Some(voxy_gameplay::SceneDecals::build(&self.scene)?);
                self.play.physics_3d = Some(voxy_gameplay::Scene3dPhysics::build_with_joints(
                    &self.scene,
                    512,
                    |id| {
                        self.object_ids
                            .iter()
                            .zip(&self.instances)
                            .find_map(|(candidate, node)| (candidate == id).then_some(*node))
                    },
                )?);
                self.audio.set_play(audio);
                self.update_follow_camera(0.)?;
                self.play.simulation_ticks = 0;
                self.play.animations.clear();
                self.play.simulation_time = Instant::now();
                self.active_play_scene.clone_from(&self.startup_scene_rel);
                self.pending_play_scene_transition = None;
                Ok(())
            })();
            if let Err(error) = started {
                self.close_play_audio();
                self.close_audio_device();
                let stopped = self.play.stop(&mut self.scene);
                let restored = self.restore_authoring();
                self.restore_edit_view();
                self.update_edit_title();
                if let Err(cleanup) = stopped.and(restored) {
                    return Err(format!(
                        "Play startup failed: {error}; rollback failed: {cleanup}"
                    )
                    .into());
                }
                return Err(error);
            }
        }
        self.update_edit_title();
        Ok(())
    }

    pub(crate) fn game_key(
        &mut self,
        key: KeyCode,
        state: ElementState,
    ) -> Result<(), voxy_input::InputError> {
        if !self.play_paused
            && self.play.playing.is_some()
            && self.play.key_map.event(
                &mut self.play.player_input,
                key,
                state == ElementState::Pressed,
            )?
            && self.trace.enabled
        {
            println!(
                "GAME KEY frames={} ticks={} key={key:?} state={state:?}",
                self.frames, self.play.simulation_ticks
            );
            self.trace.pending = true;
            self.trace.last_outcome = None;
        }
        Ok(())
    }
}
