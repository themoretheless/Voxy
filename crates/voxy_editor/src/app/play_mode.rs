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
                            if let Some(video) = self.play.video.as_mut() {
                                let scene = access.write().map_err(|e| {
                                    voxy_gameplay::GameplayFixedError::Motion(e.to_string())
                                })?;
                                video.step(scene, dt as f32).map_err(|e| {
                                    voxy_gameplay::GameplayFixedError::Motion(e.to_string())
                                })?;
                            }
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
                                // NavAgent followers are planned from tick-start state
                                // and staged for this same animation-aware character
                                // step; legacy `NpcRoute` owners and the player keep
                                // their existing branch inside that transaction.
                                let follower_tick = self.play.navigation.has_agent_followers();
                                if follower_tick {
                                    self.play
                                        .navigation
                                        .begin_follower_tick(physics, scene, dt)
                                        .map_err(voxy_gameplay::GameplayFixedError::Physics)?;
                                }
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
                                if follower_tick {
                                    if result.is_ok() {
                                        self.play
                                            .navigation
                                            .commit_follower_tick(physics, dt)
                                            .map_err(voxy_gameplay::GameplayFixedError::Physics)?;
                                    } else {
                                        self.play.navigation.abort_follower_tick(physics);
                                    }
                                }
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
                        if self.play.triggers.is_none() {
                            self.play.triggers = Some(
                                voxy_gameplay::TriggerTracker::new(
                                    scene,
                                    voxy_gameplay::MAX_TRIGGER_PAIRS,
                                )
                                .map_err(|error| {
                                    voxy_scene::SystemFailure {
                                        system: "trigger.sample".into(),
                                        error: voxy_gameplay::GameplayFixedError::Physics(error),
                                    }
                                })?,
                            );
                        }
                        let tracker = self.play.triggers.as_mut().expect("initialized tracker");
                        let events_3d = if let Some(physics) = &mut self.play.physics {
                            tracker.sample_character_tick(scene, physics)
                        } else {
                            tracker.sample_tick(scene, None)
                        }
                        .map_err(|error| voxy_scene::SystemFailure {
                            system: "trigger.sample".into(),
                            error: voxy_gameplay::GameplayFixedError::Physics(error),
                        })?;
                        // The 2D tracker samples the poses published by this
                        // fixed step's `Scene2dPhysics::step`; both trackers
                        // are updated once per accepted fixed step.
                        if self.play.triggers_2d.is_none() {
                            self.play.triggers_2d = Some(
                                voxy_gameplay::Scene2dTriggerTracker::new(
                                    scene,
                                    voxy_gameplay::MAX_TRIGGER_PAIRS_2D,
                                )
                                .map_err(|error| {
                                    voxy_scene::SystemFailure {
                                        system: "trigger.sample".into(),
                                        error: voxy_gameplay::GameplayFixedError::Motion(
                                            error.to_string(),
                                        ),
                                    }
                                })?,
                            );
                        }
                        let events_2d = self
                            .play
                            .triggers_2d
                            .as_mut()
                            .expect("initialized 2D trigger tracker")
                            .update(scene)
                            .map_err(|error| voxy_scene::SystemFailure {
                                system: "trigger.sample".into(),
                                error: voxy_gameplay::GameplayFixedError::Motion(error.to_string()),
                            })?;
                        Ok::<_, voxy_scene::SystemFailure<voxy_gameplay::GameplayFixedError>>((
                            events_3d, events_2d,
                        ))
                    });
                    sim_triggers_ns = sim_triggers_ns.saturating_add(
                        u64::try_from(trig_start.elapsed().as_nanos()).unwrap_or(u64::MAX),
                    );
                    for (owner, event) in animation_events {
                        behaviors.animation_event(scene, owner, &event.name, event.phase);
                    }
                    // Deterministic delivery order: the unchanged 3D tracker
                    // sequence first, then the 2D tracker's exits-before-enters
                    // `(trigger, collider)` order. Every event is dispatched once.
                    let (events_3d, events_2d) = triggers?;
                    for event in events_3d.into_iter().chain(events_2d) {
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
                                    trigger_decal.decal.clone(),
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
            // Refresh dynamic navigation after the frame's fixed steps and
            // command barrier, before character physics/portable snapshots are
            // synchronized for the next tick. Rejections keep prior routes and
            // stay observable through `App::play_navigation_diagnostics`.
            let nav_start = Instant::now();
            {
                let object_ids = &self.object_ids;
                let instances = &self.instances;
                let resolve = |id: &voxy_scene::ObjectId| {
                    object_ids
                        .iter()
                        .zip(instances)
                        .find_map(|(candidate, node)| (candidate == id).then_some(*node))
                };
                let navigation = &mut self.play.navigation;
                let physics = self.play.physics.as_mut();
                navigation.refresh(&mut self.scene, resolve, physics)?;
            }
            sim_physics_ns = sim_physics_ns
                .saturating_add(u64::try_from(nav_start.elapsed().as_nanos()).unwrap_or(u64::MAX));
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
            self.game_ui_input.advance_replay(
                &mut self.scene,
                self.replay_viewport,
                elapsed as f32,
            )?;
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

    /// Rebuilds the dynamic navigation snapshot from the prepared Play scene.
    pub(crate) fn adopt_play_navigation(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let object_ids = &self.object_ids;
        let instances = &self.instances;
        let resolve = |id: &voxy_scene::ObjectId| {
            object_ids
                .iter()
                .zip(instances)
                .find_map(|(candidate, node)| (candidate == id).then_some(*node))
        };
        let navigation = &mut self.play.navigation;
        navigation.adopt(&self.scene, resolve)
    }

    /// Dynamic navigation diagnostics for the active Play session.
    #[must_use]
    pub(crate) fn play_navigation_diagnostics(
        &self,
    ) -> Option<crate::play_session::PlayNavigationDiagnostics> {
        self.play.navigation.diagnostics()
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
                self.adopt_play_navigation()?;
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
                self.play.video = Some(voxy_gameplay::SceneVideoRuntime::build(
                    &mut self.scene,
                    64,
                )?);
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

#[cfg(test)]
mod navigation_tests {
    use super::*;
    use serde_json::{Value, json};
    use std::path::{Path, PathBuf};
    use voxy_gameplay::{
        BoxCollider, CharacterBody, NavigationRefreshState, NpcDestination, NpcRoute,
    };
    use voxy_scene::{NodeId, ObjectId, Transform};

    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let nonce = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let index = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "voxy-play-nav-{}-{nonce}-{index}",
                std::process::id()
            ));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn nav_scene(
        cells: [u32; 2],
        goal: [f64; 2],
        body: [f32; 3],
        floor_position: [f32; 3],
        floor_half: [f32; 3],
    ) -> Value {
        json!({
            "version": 1,
            "objects": [
                {
                    "id": "floor",
                    "parent": null,
                    "name": "Floor",
                    "active": true,
                    "translation": floor_position,
                    "rotation": [0.0, 0.0, 0.0, 1.0],
                    "scale": [1.0, 1.0, 1.0],
                    "components": { "game.box.v1": { "half_extents": floor_half } }
                },
                {
                    "id": "npc",
                    "parent": null,
                    "name": "NPC",
                    "active": true,
                    "translation": body,
                    "rotation": [0.0, 0.0, 0.0, 1.0],
                    "scale": [1.0, 1.0, 1.0],
                    "components": {
                        "game.character.v1": {
                            "half_extents": [0.1, 0.1, 0.1],
                            "speed": 3.0,
                            "gravity": -9.8,
                            "jump_speed": 3.0
                        },
                        "game.npc-destination.v1": {
                            "origin": [0.0, 0.0],
                            "cells": cells,
                            "cell_size": 1.0,
                            "floor_y": [-0.1, 0.2],
                            "max_step_height": 0.02,
                            "max_slope_tan": 0.6,
                            "min_clearance": 0.4,
                            "goal": goal
                        }
                    }
                }
            ]
        })
    }

    fn project_with_scene(
        temp: &Temp,
        name: &str,
        scene: &Value,
    ) -> Result<PathBuf, Box<dyn std::error::Error>> {
        let directory = temp.0.join(name);
        let project = crate::project::create(&directory, "Dynamic navigation")
            .map_err(|error| format!("create project in {directory:?}: {error}"))?;
        std::fs::write(
            directory.join("main.scene.json"),
            serde_json::to_string_pretty(scene)?,
        )?;
        Ok(project)
    }

    fn start(project: &Path) -> Result<(App, NodeId), Box<dyn std::error::Error>> {
        let mut app =
            App::from_project(project).map_err(|error| format!("open {project:?}: {error}"))?;
        app.toggle_play()
            .map_err(|error| format!("start Play for {project:?}: {error}"))?;
        let npc = app
            .resolve_object(&ObjectId("npc".into()))
            .ok_or("missing NPC node")?;
        Ok((app, npc))
    }

    fn start_scene(project: &Path) -> Result<App, Box<dyn std::error::Error>> {
        let mut app =
            App::from_project(project).map_err(|error| format!("open {project:?}: {error}"))?;
        app.toggle_play()
            .map_err(|error| format!("start Play for {project:?}: {error}"))?;
        Ok(app)
    }

    fn node(app: &App, id: &str) -> Result<NodeId, Box<dyn std::error::Error>> {
        app.resolve_object(&ObjectId(id.into()))
            .ok_or_else(|| format!("missing {id} node").into())
    }

    /// Builds an authored scene with a floor and one `NpcDestination` owner per
    /// entry. A `Value::Null` agent descriptor leaves the owner legacy.
    fn agent_scene(
        cells: [u32; 2],
        origin: [f64; 2],
        floor_position: [f32; 3],
        floor_half: [f32; 3],
        owners: &[(&str, [f32; 3], [f64; 2], Value)],
    ) -> Value {
        let mut objects = vec![json!({
            "id": "floor",
            "parent": null,
            "name": "Floor",
            "active": true,
            "translation": floor_position,
            "rotation": [0.0, 0.0, 0.0, 1.0],
            "scale": [1.0, 1.0, 1.0],
            "components": { "game.box.v1": { "half_extents": floor_half } }
        })];
        for (id, translation, goal, agent) in owners {
            let mut components = json!({
                "game.character.v1": {
                    "half_extents": [0.1, 0.1, 0.1],
                    "speed": 3.0,
                    "gravity": -9.8,
                    "jump_speed": 3.0
                },
                "game.npc-destination.v1": {
                    "origin": origin,
                    "cells": cells,
                    "cell_size": 1.0,
                    "floor_y": [-0.1, 0.2],
                    "max_step_height": 0.02,
                    "max_slope_tan": 0.6,
                    "min_clearance": 0.4,
                    "goal": goal
                }
            });
            if !agent.is_null() {
                components["game.nav-agent.v1"] = agent.clone();
            }
            objects.push(json!({
                "id": id,
                "parent": null,
                "name": id,
                "active": true,
                "translation": translation,
                "rotation": [0.0, 0.0, 0.0, 1.0],
                "scale": [1.0, 1.0, 1.0],
                "components": components
            }));
        }
        json!({ "version": 1, "objects": objects })
    }

    fn route(app: &App, npc: NodeId) -> Result<Vec<[f64; 3]>, Box<dyn std::error::Error>> {
        Ok(app
            .scene
            .component::<NpcRoute>(npc)?
            .ok_or("missing NpcRoute")?
            .waypoints()
            .to_vec())
    }

    fn position(app: &App, npc: NodeId) -> Result<glam::Vec3, Box<dyn std::error::Error>> {
        Ok(app.scene.local(npc)?.translation)
    }

    fn spawn_obstacle(app: &mut App, x: f32, z: f32) -> Result<NodeId, Box<dyn std::error::Error>> {
        let node = app.scene.spawn(
            None,
            Transform {
                translation: glam::Vec3::new(x, 1.0, z),
                ..Default::default()
            },
        )?;
        app.scene.insert_component(
            node,
            BoxCollider {
                half_extents: [0.4, 1.0, 0.4],
            },
        )?;
        Ok(node)
    }

    fn advance(app: &mut App, ticks: u32) -> Result<(), Box<dyn std::error::Error>> {
        for _ in 0..ticks {
            app.advance_game(1.0 / 60.0)?;
        }
        Ok(())
    }

    fn advance_until(
        app: &mut App,
        npc: NodeId,
        predicate: impl Fn(glam::Vec3) -> bool,
        max_ticks: u32,
    ) -> Result<glam::Vec3, Box<dyn std::error::Error>> {
        for _ in 0..max_ticks {
            let current = position(app, npc)?;
            if predicate(current) {
                return Ok(current);
            }
            app.advance_game(1.0 / 60.0)?;
        }
        Err(format!(
            "NPC did not reach the condition within {max_ticks} ticks: {:?}",
            position(app, npc)?
        )
        .into())
    }

    #[test]
    fn play_navigation_unchanged_and_obstacle_behind_preserve_progress()
    -> Result<(), Box<dyn std::error::Error>> {
        let temp = Temp::new();
        let project = project_with_scene(
            &temp,
            "progress",
            &nav_scene(
                [5, 1],
                [4.5, 0.5],
                [0.5, 0.1, 0.5],
                [2.5, -0.25, 0.5],
                [2.5, 0.25, 0.5],
            ),
        )?;
        let (mut app, npc) = start(&project)?;
        let initial = app
            .play_navigation_diagnostics()
            .ok_or("missing Play navigation diagnostics")?;
        assert_eq!(initial.revision, 0);
        assert_eq!(initial.last_state, None);
        assert_eq!(initial.route_count, 1);
        assert_eq!(initial.grid_count, 1);
        assert!(!initial.has_navmesh);
        assert!(!initial.navmesh_is_baked);
        assert!(initial.bake_metadata.is_none());
        assert_eq!(initial.rejected_refreshes, 0);
        let initial_snapshot = app
            .capture_profiler_snapshot()
            .navigation
            .ok_or("missing profiler navigation diagnostics")?;
        assert_eq!(initial_snapshot.revision, 0);
        assert_eq!(initial_snapshot.last_state, None);
        assert_eq!(initial_snapshot.route_count, 1);
        let initial_route = route(&app, npc)?;
        assert_eq!(initial_route.len(), 5);
        assert!((initial_route[0][0] - 0.5).abs() < 1e-6);
        assert!((initial_route[4][0] - 4.5).abs() < 1e-6);

        advance(&mut app, 2)?;
        let steady = app
            .play_navigation_diagnostics()
            .ok_or("missing diagnostics")?;
        assert_eq!(steady.revision, 0);
        assert_eq!(steady.last_state, Some(NavigationRefreshState::Unchanged));
        assert_eq!(steady.refresh_attempts, 2);
        assert_eq!(route(&app, npc)?, initial_route);

        let ahead = advance_until(&mut app, npc, |point| point.x > 1.1, 60)?;
        assert!(ahead.x < 1.6, "advance overshot: {ahead:?}");
        let _obstacle = spawn_obstacle(&mut app, 0.5, 0.5)?;
        advance(&mut app, 1)?;
        let blocked_behind = app
            .play_navigation_diagnostics()
            .ok_or("missing diagnostics")?;
        assert_eq!(blocked_behind.revision, 1);
        assert_eq!(
            blocked_behind.last_state,
            Some(NavigationRefreshState::Rebuilt)
        );
        assert_eq!(blocked_behind.preserved_routes, 1);
        assert_eq!(blocked_behind.recomputed_routes, 0);
        assert_eq!(blocked_behind.removed_routes, 0);
        assert_eq!(blocked_behind.unreachable_routes, 0);
        assert_eq!(blocked_behind.rejected_refreshes, 0);
        let live_snapshot = app
            .capture_profiler_snapshot()
            .navigation
            .ok_or("missing live profiler navigation diagnostics")?;
        assert_eq!(live_snapshot.revision, 1);
        assert_eq!(live_snapshot.preserved_routes, 1);
        assert_eq!(live_snapshot.route_count, 1);
        assert_eq!(
            live_snapshot.last_state,
            Some(NavigationRefreshState::Rebuilt)
        );
        assert!(live_snapshot.last_error.is_none());
        assert_eq!(
            route(&app, npc)?,
            initial_route,
            "an obstacle behind must not replace the active route"
        );
        let end = advance_until(&mut app, npc, |point| point.x > 4.35, 120)?;
        assert!(
            (end.x - 4.5).abs() < 0.15 && (end.z - 0.5).abs() < 0.1,
            "{end:?}"
        );
        assert_eq!(app.play_navigation_diagnostics().unwrap().revision, 1);
        app.toggle_play()?;
        assert!(app.play_navigation_diagnostics().is_none());
        assert!(app.capture_profiler_snapshot().navigation.is_none());
        app.toggle_play()?;
        let restarted = app
            .play_navigation_diagnostics()
            .ok_or("missing diagnostics after restart")?;
        assert_eq!(restarted.revision, 0);
        assert_eq!(restarted.refresh_attempts, 0);
        assert_eq!(restarted.route_count, 1);
        app.toggle_play()?;
        assert!(app.play_navigation_diagnostics().is_none());
        app.stop_workers()?;
        Ok(())
    }

    #[test]
    fn play_navigation_replans_for_added_moved_and_removed_obstacles()
    -> Result<(), Box<dyn std::error::Error>> {
        let temp = Temp::new();
        let project = project_with_scene(
            &temp,
            "obstacles",
            &nav_scene(
                [3, 2],
                [2.5, 0.5],
                [0.5, 0.1, 0.5],
                [1.5, -0.25, 1.0],
                [1.5, 0.25, 1.0],
            ),
        )?;
        let (mut app, npc) = start(&project)?;
        let initial = route(&app, npc)?;
        assert_eq!(initial.len(), 3);
        advance(&mut app, 8)?;

        let obstacle = spawn_obstacle(&mut app, 1.5, 0.5)?;
        advance(&mut app, 1)?;
        let added = app
            .play_navigation_diagnostics()
            .ok_or("missing diagnostics")?;
        assert_eq!(added.revision, 1);
        assert_eq!(added.last_state, Some(NavigationRefreshState::Rebuilt));
        assert_eq!(added.recomputed_routes, 1);
        assert_eq!(added.rejected_refreshes, 0);
        let detour = route(&app, npc)?;
        assert_ne!(detour, initial);
        assert!(
            detour.iter().any(|point| point[2] > 1.0),
            "expected detour around blocked cell: {detour:?}"
        );
        advance(&mut app, 4)?;

        app.scene.remove_component::<BoxCollider>(obstacle)?;
        advance(&mut app, 1)?;
        let removed = app
            .play_navigation_diagnostics()
            .ok_or("missing diagnostics")?;
        assert_eq!(removed.revision, 2);
        assert_eq!(removed.last_state, Some(NavigationRefreshState::Rebuilt));
        assert_eq!(removed.recomputed_routes, 1);
        let direct = route(&app, npc)?;
        assert_eq!(direct, initial);
        advance(&mut app, 1)?;

        let obstacle = spawn_obstacle(&mut app, 1.5, 0.5)?;
        advance(&mut app, 1)?;
        let added_again = app
            .play_navigation_diagnostics()
            .ok_or("missing diagnostics")?;
        assert_eq!(added_again.revision, 3);
        assert_eq!(added_again.recomputed_routes, 1);
        assert_ne!(route(&app, npc)?, direct);
        advance(&mut app, 2)?;

        app.scene.set_local(
            obstacle,
            Transform {
                translation: glam::Vec3::new(1.5, 1.0, 1.5),
                ..Default::default()
            },
        )?;
        advance(&mut app, 1)?;
        let moved = app
            .play_navigation_diagnostics()
            .ok_or("missing diagnostics")?;
        assert_eq!(moved.revision, 4);
        assert_eq!(moved.last_state, Some(NavigationRefreshState::Rebuilt));
        assert_eq!(moved.recomputed_routes, 1);
        assert_eq!(route(&app, npc)?, initial);
        let end = advance_until(&mut app, npc, |point| point.x > 2.35, 120)?;
        assert!(
            (end.x - 2.5).abs() < 0.15 && (end.z - 0.5).abs() < 0.1,
            "{end:?}"
        );
        app.toggle_play()?;
        app.stop_workers()?;
        Ok(())
    }

    #[test]
    fn play_navigation_blocked_goal_drops_route_and_recovers_after_clear()
    -> Result<(), Box<dyn std::error::Error>> {
        let temp = Temp::new();
        let project = project_with_scene(
            &temp,
            "blocked",
            &nav_scene(
                [5, 1],
                [4.5, 0.5],
                [0.5, 0.1, 0.5],
                [2.5, -0.25, 0.5],
                [2.5, 0.25, 0.5],
            ),
        )?;
        let (mut app, npc) = start(&project)?;
        let _ = advance_until(&mut app, npc, |point| point.x > 1.1, 60)?;
        let goal_obstacle = spawn_obstacle(&mut app, 4.5, 0.5)?;
        advance(&mut app, 1)?;
        let dropped = app
            .play_navigation_diagnostics()
            .ok_or("missing diagnostics")?;
        assert_eq!(dropped.revision, 1);
        assert_eq!(dropped.last_state, Some(NavigationRefreshState::Rebuilt));
        assert_eq!(dropped.unreachable_routes, 1);
        assert_eq!(dropped.removed_routes, 1);
        assert_eq!(dropped.route_count, 0);
        assert_eq!(dropped.rejected_refreshes, 0);
        assert!(app.scene.component::<NpcRoute>(npc)?.is_none());
        let stopped = position(&app, npc)?;
        advance(&mut app, 10)?;
        let still = position(&app, npc)?;
        assert!(
            (still.x - stopped.x).abs() < 0.2 && still.x < 2.5,
            "dropped route must not steer the NPC: {stopped:?} -> {still:?}"
        );
        app.scene.remove_component::<BoxCollider>(goal_obstacle)?;
        advance(&mut app, 1)?;
        let recovered = app
            .play_navigation_diagnostics()
            .ok_or("missing diagnostics")?;
        assert_eq!(recovered.revision, 2);
        assert_eq!(recovered.last_state, Some(NavigationRefreshState::Rebuilt));
        assert_eq!(recovered.recomputed_routes, 1);
        assert_eq!(recovered.route_count, 1);
        assert_eq!(recovered.rejected_refreshes, 0);
        let resumed = route(&app, npc)?;
        assert!((resumed.last().expect("goal")[0] - 4.5).abs() < 1e-6);
        let end = advance_until(&mut app, npc, |point| point.x > 4.35, 120)?;
        assert!(
            (end.x - 4.5).abs() < 0.15 && (end.z - 0.5).abs() < 0.1,
            "{end:?}"
        );
        app.toggle_play()?;
        app.stop_workers()?;
        Ok(())
    }

    #[test]
    fn play_navigation_rejected_refresh_is_observable_and_recovers()
    -> Result<(), Box<dyn std::error::Error>> {
        let temp = Temp::new();
        let project = project_with_scene(
            &temp,
            "rejected",
            &nav_scene(
                [3, 2],
                [2.5, 0.5],
                [0.5, 0.1, 0.5],
                [1.5, -0.25, 1.0],
                [1.5, 0.25, 1.0],
            ),
        )?;
        let (mut app, npc) = start(&project)?;
        let initial = route(&app, npc)?;
        let invalid = app.scene.spawn(
            None,
            Transform {
                translation: glam::Vec3::new(0.5, 0.1, 1.5),
                ..Default::default()
            },
        )?;
        app.scene.insert_component(
            invalid,
            CharacterBody {
                half_extents: [0.1; 3],
                speed: 3.0,
                gravity: -9.8,
                jump_speed: 3.0,
            },
        )?;
        app.scene.insert_component(
            invalid,
            NpcDestination {
                origin: [0.0; 2],
                cells: [3, 2],
                cell_size: 1.0,
                floor_y: [-0.1, 0.2],
                max_step_height: 0.02,
                max_slope_tan: 0.6,
                min_clearance: 0.4,
                group: None,
                goal: [50.0, 50.0],
                area_filter: None,
                cost_overrides: Default::default(),
            },
        )?;
        advance(&mut app, 1)?;
        let rejected = app
            .play_navigation_diagnostics()
            .ok_or("missing diagnostics")?;
        assert_eq!(rejected.revision, 0);
        assert_eq!(rejected.rejected_refreshes, 1);
        assert!(rejected.last_error.is_some());
        assert_eq!(rejected.route_count, 1);
        assert_eq!(route(&app, npc)?, initial);
        app.scene
            .component_mut::<NpcDestination>(invalid)?
            .expect("destination")
            .goal = [1.5, 0.5];
        advance(&mut app, 1)?;
        let recovered = app
            .play_navigation_diagnostics()
            .ok_or("missing diagnostics")?;
        assert_eq!(recovered.revision, 1);
        assert_eq!(recovered.rejected_refreshes, 1);
        assert!(recovered.last_error.is_none());
        assert_eq!(recovered.route_count, 2);
        app.toggle_play()?;
        app.stop_workers()?;
        Ok(())
    }

    #[test]
    fn play_nav_agent_acceleration_speed_and_stopping_apply()
    -> Result<(), Box<dyn std::error::Error>> {
        let temp = Temp::new();
        let project = project_with_scene(
            &temp,
            "agent-stopping",
            &agent_scene(
                [5, 1],
                [0.0, 0.0],
                [2.5, -0.25, 0.5],
                [2.5, 0.25, 0.5],
                &[(
                    "npc",
                    [0.5, 0.1, 0.5],
                    [4.5, 0.5],
                    json!({
                        "speed": 6.0,
                        "acceleration": 12.0,
                        "angular_speed": 0.0,
                        "stopping_distance": 1.0
                    }),
                )],
            ),
        )?;
        let (mut app, npc) = start(&project)?;
        assert!(app.play.navigation.has_agent_followers());
        let initial = position(&app, npc)?;
        assert_eq!(initial, glam::Vec3::new(0.5, 0.1, 0.5));

        advance(&mut app, 1)?;
        let first_step = position(&app, npc)? - initial;
        assert!(
            first_step.x > 0.002 && first_step.x < 0.01,
            "acceleration must ramp speed: {first_step:?}"
        );
        let mut previous = position(&app, npc)?;
        let mut max_step = first_step.x;
        let mut stopped = false;
        for _ in 0..900 {
            advance(&mut app, 1)?;
            let current = position(&app, npc)?;
            max_step = max_step.max((current - previous).length());
            previous = current;
            if (current.x - 3.5).abs() < 1e-3 && (current.z - 0.5).abs() < 1e-3 {
                stopped = true;
                break;
            }
        }
        assert!(
            stopped,
            "agent did not stop at stopping_distance: {previous:?}"
        );
        assert!(
            max_step > 0.07,
            "NavAgent speed must exceed CharacterBody.speed: {max_step}"
        );
        assert!(
            max_step <= 6.0 / 60.0 + 1e-4,
            "agent step exceeded speed*dt: {max_step}"
        );
        advance(&mut app, 30)?;
        let stopped_at = position(&app, npc)?;
        assert!(
            (stopped_at.x - 3.5).abs() < 1e-3 && (stopped_at.z - 0.5).abs() < 1e-3,
            "finished agent must not creep or overshoot: {stopped_at:?}"
        );
        assert!(
            (4.5 - stopped_at.x - 1.0).abs() < 0.01,
            "stopping_distance must hold the final goal radius: {stopped_at:?}"
        );
        app.toggle_play()?;
        assert!(app.play_navigation_diagnostics().is_none());
        app.stop_workers()?;
        Ok(())
    }

    #[test]
    fn play_nav_agent_auto_braking_caps_the_final_approach()
    -> Result<(), Box<dyn std::error::Error>> {
        let temp = Temp::new();
        let project = project_with_scene(
            &temp,
            "agent-auto-braking",
            &agent_scene(
                [2, 1],
                [0.0, 0.0],
                [1.0, -0.25, 0.5],
                [1.0, 0.25, 0.5],
                &[(
                    "npc",
                    [0.5, 0.1, 0.5],
                    [1.5, 0.5],
                    json!({
                        "speed": 6.0,
                        "acceleration": 12.0,
                        "angular_speed": 0.0,
                        "stopping_distance": 0.2
                    }),
                )],
            ),
        )?;
        let (mut app, npc) = start(&project)?;
        let mut previous = position(&app, npc)?;
        let mut max_step = 0.0_f32;
        let mut stopped = false;
        for _ in 0..300 {
            advance(&mut app, 1)?;
            let current = position(&app, npc)?;
            max_step = max_step.max((current - previous).length());
            previous = current;
            if (current.x - 1.3).abs() < 1e-3 && (current.z - 0.5).abs() < 1e-3 {
                stopped = true;
                break;
            }
        }
        assert!(
            stopped,
            "agent did not stop at stopping_distance: {previous:?}"
        );
        let braked = (2.0 * 12.0 * 0.8_f64).sqrt() as f32 / 60.0;
        assert!(
            max_step <= braked + 1e-3,
            "auto_braking must cap the final approach: {max_step} > {braked}"
        );
        assert!(
            max_step > 0.05,
            "agent must still approach the goal: {max_step}"
        );
        app.toggle_play()?;
        app.stop_workers()?;
        Ok(())
    }

    #[test]
    fn play_nav_agent_facing_turns_toward_movement() -> Result<(), Box<dyn std::error::Error>> {
        let temp = Temp::new();
        let project = project_with_scene(
            &temp,
            "agent-facing",
            &agent_scene(
                [4, 1],
                [0.0, 0.0],
                [2.0, -0.25, 0.5],
                [2.0, 0.25, 0.5],
                &[(
                    "npc",
                    [0.5, 0.1, 0.5],
                    [3.5, 0.5],
                    json!({
                        "speed": 3.0,
                        "acceleration": 0.0,
                        "angular_speed": 180.0
                    }),
                )],
            ),
        )?;
        let (mut app, npc) = start(&project)?;
        advance(&mut app, 10)?;
        let rotated = app.scene.local(npc)?.rotation;
        let forward = rotated * glam::Vec3::NEG_Z;
        assert!(
            forward.x > 0.3,
            "angular_speed must turn local -Z toward movement: {forward:?}"
        );
        advance(&mut app, 25)?;
        let forward = app.scene.local(npc)?.rotation * glam::Vec3::NEG_Z;
        assert!(
            forward.x > 0.9,
            "facing must finish turning toward +X: {forward:?}"
        );
        app.toggle_play()?;
        app.stop_workers()?;
        Ok(())
    }

    #[test]
    fn play_nav_agent_leaves_legacy_npc_steering_unchanged()
    -> Result<(), Box<dyn std::error::Error>> {
        let temp = Temp::new();
        let project = project_with_scene(
            &temp,
            "agent-legacy-coexist",
            &agent_scene(
                [5, 2],
                [0.0, 0.0],
                [2.5, -0.25, 1.0],
                [2.5, 0.25, 1.0],
                &[
                    ("npc", [0.5, 0.1, 0.5], [4.5, 0.5], Value::Null),
                    (
                        "agent",
                        [0.5, 0.1, 1.5],
                        [4.5, 1.5],
                        json!({
                            "speed": 6.0,
                            "acceleration": 12.0,
                            "angular_speed": 0.0
                        }),
                    ),
                ],
            ),
        )?;
        let mut app = start_scene(&project)?;
        let legacy = node(&app, "npc")?;
        let agent = node(&app, "agent")?;
        assert!(app.play.navigation.has_agent_followers());
        advance(&mut app, 10)?;
        let legacy_after = position(&app, legacy)?;
        let agent_after = position(&app, agent)?;
        assert!(
            (legacy_after.x - 1.0).abs() < 1e-4 && (legacy_after.z - 0.5).abs() < 1e-4,
            "legacy NpcRoute owner must keep CharacterBody.speed steering: {legacy_after:?}"
        );
        assert!(
            agent_after.x > 0.55 && agent_after.x < 0.8,
            "NavAgent owner must use acceleration-limited follower motion: {agent_after:?}"
        );
        let legacy_end = advance_until(&mut app, legacy, |point| point.x > 4.45, 200)?;
        assert!(
            (legacy_end.x - 4.5).abs() < 1e-3 && (legacy_end.z - 0.5).abs() < 1e-3,
            "{legacy_end:?}"
        );
        let agent_end = advance_until(&mut app, agent, |point| point.x > 4.45, 200)?;
        assert!(
            (agent_end.x - 4.5).abs() < 0.05 && (agent_end.z - 1.5).abs() < 0.05,
            "{agent_end:?}"
        );
        app.toggle_play()?;
        app.stop_workers()?;
        Ok(())
    }

    #[test]
    fn play_nav_agent_velocity_obstacle_avoidance_applies() -> Result<(), Box<dyn std::error::Error>>
    {
        let temp = Temp::new();
        let agent = json!({
            "speed": 3.0,
            "acceleration": 0.0,
            "angular_speed": 0.0,
            "avoidance_mode": "velocity_obstacle",
            "avoidance_radius": 0.5,
            "avoidance_priority": 50,
            "neighbor_distance": 8.0,
            "avoidance_time_horizon": 2.0,
            "avoidance_strength": 1.0
        });
        let project = project_with_scene(
            &temp,
            "agent-avoidance",
            &agent_scene(
                [8, 1],
                [0.0, 0.0],
                [4.0, -0.25, 0.5],
                [4.0, 0.25, 2.0],
                &[
                    ("first", [0.5, 0.1, 0.5], [7.5, 0.5], agent.clone()),
                    ("second", [7.5, 0.1, 0.5], [0.5, 0.5], agent),
                ],
            ),
        )?;
        let mut app = start_scene(&project)?;
        let first = node(&app, "first")?;
        let second = node(&app, "second")?;
        let mut min_distance = f64::INFINITY;
        let mut deviations = [0.0_f64; 2];
        let mut reached = false;
        for _ in 0..4000 {
            advance(&mut app, 1)?;
            let a = position(&app, first)?;
            let b = position(&app, second)?;
            deviations[0] = deviations[0].max(f64::from((a.z - 0.5).abs()));
            deviations[1] = deviations[1].max(f64::from((b.z - 0.5).abs()));
            min_distance =
                min_distance.min(((a.x - b.x).powi(2) + (a.z - b.z).powi(2)).sqrt() as f64);
            if (a.x - 7.5).abs() < 0.05
                && (a.z - 0.5).abs() < 0.05
                && (b.x - 0.5).abs() < 0.05
                && (b.z - 0.5).abs() < 0.05
            {
                reached = true;
                break;
            }
        }
        assert!(reached, "both velocity-obstacle agents must finish");
        assert!(
            min_distance > 1.0,
            "velocity-obstacle avoidance must keep the radii apart: {min_distance}"
        );
        assert!(
            deviations[0] < 1e-6,
            "earlier equal-priority follower must hold its course: {deviations:?}"
        );
        assert!(
            deviations[1] > 0.05,
            "later equal-priority follower must yield: {deviations:?}"
        );
        app.toggle_play()?;
        app.stop_workers()?;
        Ok(())
    }

    #[test]
    fn play_nav_agent_replans_around_added_obstacle() -> Result<(), Box<dyn std::error::Error>> {
        let temp = Temp::new();
        let project = project_with_scene(
            &temp,
            "agent-replan",
            &agent_scene(
                [5, 2],
                [0.0, 0.0],
                [2.5, -0.25, 1.0],
                [2.5, 0.25, 1.0],
                &[(
                    "npc",
                    [0.5, 0.1, 0.5],
                    [4.5, 0.5],
                    json!({
                        "speed": 3.5,
                        "acceleration": 8.0,
                        "angular_speed": 0.0
                    }),
                )],
            ),
        )?;
        let (mut app, npc) = start(&project)?;
        assert!(app.play.navigation.has_agent_followers());
        let before = advance_until(&mut app, npc, |point| point.x > 1.1, 60)?;
        let _obstacle = spawn_obstacle(&mut app, 2.5, 0.5)?;
        advance(&mut app, 1)?;
        let refreshed = app
            .play_navigation_diagnostics()
            .ok_or("missing diagnostics")?;
        assert_eq!(refreshed.last_state, Some(NavigationRefreshState::Rebuilt));
        assert_eq!(refreshed.recomputed_routes, 1);
        let detour = route(&app, npc)?;
        assert!(
            detour.iter().any(|point| point[2] > 1.0),
            "expected a detour around the blocked cell: {detour:?}"
        );
        let end = advance_until(
            &mut app,
            npc,
            |point| (point.x - 4.5).abs() < 0.05 && (point.z - 0.5).abs() < 0.05,
            400,
        )?;
        assert!(
            end.x > before.x && (end.x - 4.5).abs() < 0.05 && (end.z - 0.5).abs() < 0.05,
            "replanned agent did not reach the goal: {end:?}"
        );
        app.toggle_play()?;
        app.stop_workers()?;
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "covers initial route, frozen add/move, cursor progress and auto_repath re-enable in one Play fixture"
    )]
    #[test]
    fn play_nav_agent_auto_repath_false_keeps_route_until_enabled()
    -> Result<(), Box<dyn std::error::Error>> {
        let temp = Temp::new();
        let project = project_with_scene(
            &temp,
            "agent-auto-repath",
            &agent_scene(
                [5, 2],
                [0.0, 0.0],
                [2.5, -0.25, 1.0],
                [2.5, 0.25, 1.0],
                &[(
                    "npc",
                    [0.5, 0.1, 0.5],
                    [4.5, 0.5],
                    json!({
                        "speed": 3.5,
                        "acceleration": 8.0,
                        "angular_speed": 0.0,
                        "auto_repath": false
                    }),
                )],
            ),
        )?;
        let (mut app, npc) = start(&project)?;
        assert!(app.play.navigation.has_agent_followers());
        let initial_route = route(&app, npc)?;
        assert_eq!(initial_route.len(), 5, "initial route is still created");
        let before = advance_until(&mut app, npc, |point| point.x > 1.1, 60)?;
        let route_before = route(&app, npc)?;
        assert_eq!(route_before, initial_route);
        let progress_before = app
            .play
            .navigation
            .follower_progress(npc)
            .ok_or("missing agent follower progress")?;
        assert!(progress_before.cursor >= 1);

        let obstacle = spawn_obstacle(&mut app, 2.5, 0.5)?;
        advance(&mut app, 1)?;
        let frozen = app
            .play_navigation_diagnostics()
            .ok_or("missing diagnostics")?;
        assert_eq!(frozen.last_state, Some(NavigationRefreshState::Rebuilt));
        assert_eq!(frozen.frozen_routes, 1);
        assert_eq!(frozen.preserved_routes, 1);
        assert_eq!(frozen.recomputed_routes, 0);
        assert_eq!(
            route(&app, npc)?,
            route_before,
            "adding an obstacle must not rewrite an auto_repath=false route"
        );
        let progress_after = app
            .play
            .navigation
            .follower_progress(npc)
            .ok_or("missing follower progress after refresh")?;
        assert!(
            progress_after.cursor >= progress_before.cursor,
            "cursor must not reset after an obstacle refresh: {progress_before:?} -> {progress_after:?}"
        );
        assert!(
            position(&app, npc)?.x >= before.x,
            "frozen follower must keep its progress"
        );

        app.scene.set_local(
            obstacle,
            Transform {
                translation: glam::Vec3::new(2.5, 1.0, 1.5),
                ..Default::default()
            },
        )?;
        advance(&mut app, 1)?;
        let moved = app
            .play_navigation_diagnostics()
            .ok_or("missing diagnostics after move")?;
        assert_eq!(moved.last_state, Some(NavigationRefreshState::Rebuilt));
        assert_eq!(moved.frozen_routes, 1);
        assert_eq!(moved.recomputed_routes, 0);
        assert_eq!(
            route(&app, npc)?,
            route_before,
            "moving an obstacle must not rewrite an auto_repath=false route"
        );

        app.scene.set_local(
            obstacle,
            Transform {
                translation: glam::Vec3::new(2.5, 1.0, 0.5),
                ..Default::default()
            },
        )?;
        advance(&mut app, 1)?;
        assert_eq!(route(&app, npc)?, route_before);

        app.scene
            .component_mut::<voxy_gameplay::NavAgentElement>(npc)?
            .expect("agent element")
            .auto_repath = true;
        advance(&mut app, 1)?;
        let enabled = app
            .play_navigation_diagnostics()
            .ok_or("missing diagnostics after enabling auto_repath")?;
        assert_eq!(enabled.last_state, Some(NavigationRefreshState::Rebuilt));
        assert_eq!(enabled.frozen_routes, 0);
        assert_eq!(enabled.recomputed_routes, 1);
        assert_eq!(enabled.preserved_routes, 0);
        let detour = route(&app, npc)?;
        assert_ne!(
            detour, route_before,
            "enabling auto_repath must allow replanning"
        );
        assert!(
            detour.iter().any(|point| point[2] > 1.0),
            "expected a detour around the blocked cell: {detour:?}"
        );
        let end = advance_until(
            &mut app,
            npc,
            |point| (point.x - 4.5).abs() < 0.05 && (point.z - 0.5).abs() < 0.05,
            400,
        )?;
        assert!(end.x > before.x, "replanned agent did not finish: {end:?}");
        app.toggle_play()?;
        app.stop_workers()?;
        Ok(())
    }

    #[test]
    fn play_nav_agent_follower_completion_reports_while_legacy_completion_stays()
    -> Result<(), Box<dyn std::error::Error>> {
        let temp = Temp::new();
        let project = project_with_scene(
            &temp,
            "agent-completion",
            &agent_scene(
                [5, 2],
                [0.0, 0.0],
                [2.5, -0.25, 1.0],
                [2.5, 0.25, 1.0],
                &[
                    ("npc", [0.5, 0.1, 0.5], [4.5, 0.5], Value::Null),
                    (
                        "agent",
                        [0.5, 0.1, 1.5],
                        [4.5, 1.5],
                        json!({
                            "speed": 6.0,
                            "acceleration": 12.0,
                            "angular_speed": 0.0
                        }),
                    ),
                ],
            ),
        )?;
        let mut app = start_scene(&project)?;
        let legacy = node(&app, "npc")?;
        let agent = node(&app, "agent")?;
        assert!(app.play.navigation.has_agent_followers());
        assert!(
            app.play.navigation.follower_progress(legacy).is_none(),
            "legacy owners must stay out of staged followers"
        );
        {
            let physics = app.play.physics.as_ref().ok_or("missing physics")?;
            assert!(!physics.npc_route_completed(&app.scene, legacy)?);
            assert!(!physics.npc_route_completed(&app.scene, agent)?);
        }
        advance(&mut app, 5)?;
        {
            let physics = app.play.physics.as_ref().ok_or("missing physics")?;
            assert!(!physics.npc_route_completed(&app.scene, legacy)?);
            assert!(!physics.npc_route_completed(&app.scene, agent)?);
        }
        let legacy_end = advance_until(&mut app, legacy, |point| point.x > 4.45, 200)?;
        assert!(
            (legacy_end.x - 4.5).abs() < 1e-3 && (legacy_end.z - 0.5).abs() < 1e-3,
            "legacy route reached: {legacy_end:?}"
        );
        assert!(
            app.play
                .physics
                .as_ref()
                .ok_or("missing physics")?
                .npc_route_completed(&app.scene, legacy)?
        );
        let agent_end = advance_until(&mut app, agent, |point| point.x > 4.45, 200)?;
        assert!(
            (agent_end.x - 4.5).abs() < 0.05 && (agent_end.z - 1.5).abs() < 0.05,
            "agent route reached: {agent_end:?}"
        );
        let progress = app
            .play
            .navigation
            .follower_progress(agent)
            .ok_or("missing staged follower progress")?;
        assert!(progress.route_completed);
        assert_eq!(progress.remaining_distance, 0.0);
        assert_eq!(progress.current_speed, 0.0);
        assert!(
            app.play
                .physics
                .as_ref()
                .ok_or("missing physics")?
                .npc_route_completed(&app.scene, agent)?,
            "staged NavAgent follower completion must reach CharacterPhysics"
        );
        app.toggle_play()?;
        app.stop_workers()?;
        Ok(())
    }

    fn bake_component() -> Value {
        json!({
            "navigation": {
                "origin": [0.0, 0.0],
                "width": 10,
                "depth": 4,
                "cell_size": 1.0,
                "floor_y": [-0.1, 0.2],
                "max_step_height": 0.05,
                "max_slope_tan": 0.6,
                "min_clearance": 0.4
            },
            "agent_radius": 0.5,
            "agent_height": 2.0,
            "max_polygons": 256
        })
    }

    fn bake_scene() -> Value {
        json!({
            "version": 1,
            "objects": [
                {
                    "id": "floor",
                    "parent": null,
                    "name": "Floor",
                    "active": true,
                    "translation": [5.0, -0.15, 2.0],
                    "rotation": [0.0, 0.0, 0.0, 1.0],
                    "scale": [1.0, 1.0, 1.0],
                    "components": { "game.box.v1": { "half_extents": [5.0, 0.25, 2.0] } }
                },
                {
                    "id": "npc",
                    "parent": null,
                    "name": "NPC",
                    "active": true,
                    "translation": [1.5, 0.2, 1.5],
                    "rotation": [0.0, 0.0, 0.0, 1.0],
                    "scale": [1.0, 1.0, 1.0],
                    "components": {
                        "game.character.v1": {
                            "half_extents": [0.1, 0.1, 0.1],
                            "speed": 3.0,
                            "gravity": -9.8,
                            "jump_speed": 3.0
                        },
                        "game.npc-nav-mesh-destination.v1": { "goal": [8.5, 0.2, 1.5] }
                    }
                },
                {
                    "id": "bake",
                    "parent": null,
                    "name": "Bake",
                    "active": true,
                    "translation": [0.0, 0.0, 0.0],
                    "rotation": [0.0, 0.0, 0.0, 1.0],
                    "scale": [1.0, 1.0, 1.0],
                    "components": { "game.nav-mesh-bake.v1": bake_component() }
                }
            ]
        })
    }

    #[test]
    fn play_navigation_auto_bakes_and_routes_navmesh_destination()
    -> Result<(), Box<dyn std::error::Error>> {
        let temp = Temp::new();
        let project = project_with_scene(&temp, "baked", &bake_scene())?;
        let (mut app, npc) = start(&project)?;
        let initial = app
            .play_navigation_diagnostics()
            .ok_or("missing Play navigation diagnostics")?;
        assert!(initial.has_navmesh);
        assert!(initial.navmesh_is_baked);
        assert_eq!(initial.grid_count, 0);
        assert_eq!(initial.route_count, 1);
        let metadata = initial
            .bake_metadata
            .as_ref()
            .ok_or("missing bake metadata")?;
        assert_eq!(metadata.agent_radius, 0.5);
        assert_eq!(metadata.agent_height, 2.0);
        assert_eq!(metadata.max_polygons, 256);
        assert_eq!(metadata.agent_group, None);
        assert!(metadata.polygon_count >= 1);
        assert!(
            initial
                .summary_rows()
                .iter()
                .any(|(label, _)| *label == "Baked")
        );
        let json = serde_json::to_value(&initial)?;
        assert_eq!(json["navmeshIsBaked"], true);
        assert_eq!(json["bakeMetadata"]["polygonCount"], metadata.polygon_count);
        let initial_route = route(&app, npc)?;
        assert!(initial_route.len() >= 2, "{initial_route:?}");
        assert!((initial_route[0][0] - 1.5).abs() < 0.05);
        assert!((initial_route.last().unwrap()[0] - 8.5).abs() < 1e-3);
        let snapshot = app
            .capture_profiler_snapshot()
            .navigation
            .ok_or("missing profiler navigation diagnostics")?;
        assert!(snapshot.navmesh_is_baked);
        assert_eq!(
            snapshot.bake_metadata.as_ref().map(|m| m.polygon_count),
            Some(metadata.polygon_count)
        );

        advance(&mut app, 2)?;
        let steady = app
            .play_navigation_diagnostics()
            .ok_or("missing diagnostics")?;
        assert_eq!(steady.last_state, Some(NavigationRefreshState::Unchanged));
        assert_eq!(steady.revision, 0);
        assert!(steady.navmesh_is_baked);
        assert_eq!(route(&app, npc)?, initial_route);

        let reached = advance_until(&mut app, npc, |point| point.x > 8.35, 240)?;
        assert!((reached.x - 8.5).abs() < 0.2, "{reached:?}");
        let finished = app
            .play_navigation_diagnostics()
            .ok_or("missing diagnostics after route completion")?;
        assert!(finished.navmesh_is_baked);
        assert_eq!(finished.route_count, 1);

        app.toggle_play()?;
        assert!(app.play_navigation_diagnostics().is_none());
        app.stop_workers()?;
        Ok(())
    }

    #[test]
    fn play_navigation_ignores_inactive_bake_and_keeps_legacy_grid_runtime()
    -> Result<(), Box<dyn std::error::Error>> {
        let temp = Temp::new();
        let mut scene = nav_scene(
            [5, 1],
            [4.5, 0.5],
            [0.5, 0.1, 0.5],
            [2.5, -0.25, 0.5],
            [2.5, 0.25, 0.5],
        );
        scene["objects"]
            .as_array_mut()
            .ok_or("objects array")?
            .push(json!({
                "id": "bake",
                "parent": null,
                "name": "Bake",
                "active": false,
                "translation": [0.0, 0.0, 0.0],
                "rotation": [0.0, 0.0, 0.0, 1.0],
                "scale": [1.0, 1.0, 1.0],
                "components": { "game.nav-mesh-bake.v1": bake_component() }
            }));
        let project = project_with_scene(&temp, "inactive-bake", &scene)?;
        let (mut app, npc) = start(&project)?;
        let diagnostics = app
            .play_navigation_diagnostics()
            .ok_or("missing Play navigation diagnostics")?;
        assert!(!diagnostics.has_navmesh);
        assert!(!diagnostics.navmesh_is_baked);
        assert!(diagnostics.bake_metadata.is_none());
        assert_eq!(diagnostics.grid_count, 1);
        assert_eq!(diagnostics.route_count, 1);
        assert!(!route(&app, npc)?.is_empty());
        advance(&mut app, 1)?;
        assert!(
            app.play_navigation_diagnostics()
                .is_some_and(|d| !d.navmesh_is_baked)
        );
        app.toggle_play()?;
        app.stop_workers()?;
        Ok(())
    }

    #[test]
    fn play_navigation_rejects_invalid_and_conflicting_bake_elements()
    -> Result<(), Box<dyn std::error::Error>> {
        let cases: [(&str, Value, &str); 4] = [
            (
                "invalid-field",
                json!({ "agent_radius": 0.0 }),
                "invalid game.nav-mesh-bake.v1 descriptor",
            ),
            (
                "missing-group",
                json!({ "agent_group": "missing" }),
                "unknown navigation group",
            ),
            (
                "conflicting",
                json!({ "duplicate": true }),
                "conflicting game.nav-mesh-bake.v1 descriptors",
            ),
            (
                "inactive-invalid-field",
                json!({ "active": false, "agent_height": 99.0 }),
                "invalid game.nav-mesh-bake.v1 descriptor",
            ),
        ];
        for (name, change, expected) in cases {
            let temp = Temp::new();
            let mut scene = bake_scene();
            let objects = scene["objects"].as_array_mut().ok_or("objects array")?;
            let index = objects
                .iter()
                .position(|object| object["id"] == "bake")
                .ok_or("bake object")?;
            if change.get("duplicate").is_some() {
                let mut duplicate = objects[index].clone();
                duplicate["id"] = json!("bake-2");
                objects.push(duplicate);
            } else {
                let bake = &mut objects[index];
                if let Some(active) = change.get("active") {
                    bake["active"] = active.clone();
                }
                let component = bake["components"]["game.nav-mesh-bake.v1"]
                    .as_object_mut()
                    .ok_or("bake component object")?;
                for (key, value) in change
                    .as_object()
                    .ok_or("change object")?
                    .iter()
                    .filter(|(key, _)| !matches!(key.as_str(), "active" | "duplicate"))
                {
                    component.insert(key.clone(), value.clone());
                }
            }
            let project = project_with_scene(&temp, name, &scene)?;
            match App::from_project(&project) {
                Ok(mut app) => {
                    let error = app
                        .toggle_play()
                        .expect_err("invalid bake configuration must reject Play start");
                    let message = error.to_string();
                    assert!(
                        message.contains(expected),
                        "{name}: expected {expected:?}, got {message:?}"
                    );
                    assert!(app.play_navigation_diagnostics().is_none());
                    assert!(app.play.playing.is_none());
                    app.stop_workers()?;
                }
                Err(error) => {
                    let message = error.to_string();
                    assert!(
                        message.contains(expected),
                        "{name}: expected {expected:?}, got {message:?}"
                    );
                }
            }
        }
        Ok(())
    }
}
