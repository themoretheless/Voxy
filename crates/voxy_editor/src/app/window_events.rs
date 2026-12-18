//! Native window event loop dispatch, title updates, worker shutdown, and smoke acceptance.

use crate::*;

impl App {
    pub(crate) fn smoke_acceptance(&mut self) -> Result<bool, Box<dyn std::error::Error>> {
        if self.smoke_deadline.is_none() {
            return Ok(false);
        }
        if let Some(play) = &self.smoke_play {
            if let Some(frame) = play.stop_frame {
                if self.frames > frame {
                    println!(
                        "MODEL PLAY PASS: fixed_ticks={} native_frames={} stop_presented=true",
                        self.play.simulation_ticks,
                        self.frames - play.first_frame
                    );
                    return Ok(true);
                }
            } else if play.started.elapsed() >= Duration::from_millis(250)
                && self.frames > play.first_frame + 3
                && self.play.simulation_ticks >= 12
            {
                self.toggle_play()?;
                self.smoke_play
                    .as_mut()
                    .ok_or("missing smoke Play")?
                    .stop_frame = Some(self.frames);
            }
        } else if self.recovered
            && self
                .last_publication
                .is_some_and(|time| time.elapsed() >= Duration::from_secs(1))
            && self.failed_at.is_some_and(|frame| self.frames > frame + 20)
        {
            self.toggle_play()?;
            self.smoke_play = Some(SmokePlay {
                started: Instant::now(),
                first_frame: self.frames,
                stop_frame: None,
            });
        }
        Ok(false)
    }

    // Rejected commands are recoverable. The action itself owns validation
    // and rollback. Frame and worker failures still use the fatal exit path.
    pub(super) fn report_edit_error(&mut self, error: impl std::fmt::Display) {
        let error: String = error.to_string().chars().take(256).collect();
        eprintln!("SCENE OPERATION FAILED: {error}");
        self.edit_error = Some(error);
        self.panel_cache = None;
        self.update_edit_title();
    }

    fn dismiss_edit_error(&mut self) -> bool {
        let dismissed = self.edit_error.take().is_some();
        if dismissed {
            self.panel_cache = None;
            self.update_edit_title();
        }
        dismissed
    }

    pub(crate) fn update_edit_title(&self) {
        if let Some(window) = &self.window {
            if let Some(error) = &self.snapshot_error {
                window.set_title(&format!("Voxy — snapshot: {error}"));
                return;
            }
            if let Some(notice) = self.snapshot_path_notice() {
                window.set_title(&format!(
                    "Voxy — {} | {} | Enter confirms, Esc cancels",
                    notice.lines[0], notice.lines[1]
                ));
                return;
            }
            if let Some(error) = &self.edit_error {
                window.set_title(&format!("Voxy — scene operation failed: {error}"));
                return;
            }
            if self.audio.is_pending() && self.play.playing.is_none() {
                window.set_title("Voxy — preparing audio; F6 cancels play");
                return;
            }
            if self.standalone {
                window.set_title(if self.standalone_snapshot_identity.is_some() {
                    "Voxy Game — Ctrl/Cmd+Shift+S save, +O open"
                } else {
                    "Voxy Game"
                });
                return;
            }
            if self.play.playing.is_some() {
                if self.play_paused {
                    window.set_title(&format!(
                        "Voxy Paused   •   Tick {}   •   Ctrl/Cmd+.  Step   •   Ctrl/Cmd+P  Resume   •   F6  Stop   •   F3  Profiler",
                        self.play.simulation_ticks
                    ));
                } else {
                    window.set_title(
                        "Voxy Play   •   Ctrl/Cmd+P  Pause   •   F6  Stop   •   F3  Profiler",
                    );
                }
                return;
            }
            #[cfg(feature = "project-browser")]
            if let Some(e) = &self.build.graph_error {
                window.set_title(&format!("Voxy — Animation graph failed: {e}"));
                return;
            }
            match &self.build.launch {
                Some(Err(error)) => {
                    window.set_title(&format!("Voxy — Game launch failed: {error}"));
                    return;
                }
                Some(Ok(status)) if !status.success() => {
                    window.set_title(&format!("Voxy — Game stopped with {status}"));
                    return;
                }
                _ => {}
            }
            if let Some(result) = &self.build.result {
                let message = match result {
                    Ok(path) => format!("Game built: {}", path.display()),
                    Err(error) => format!("Game build failed: {error}"),
                };
                window.set_title(&format!("Voxy — {message}"));
                return;
            }
            let scene = self
                .authoring
                .scene_path
                .as_ref()
                .and_then(|path| path.file_name())
                .and_then(|file| file.to_str())
                .unwrap_or("Scene");
            let selected = if self.instances.is_empty() {
                0
            } else {
                1 + self.extra_selected.len()
            };
            let pane = if self.split_views() {
                format!("   •   View {} of 2", self.active_view + 1)
            } else {
                String::new()
            };
            window.set_title(&format!(
                "Voxy   /   {scene}   •   {selected} selected of {}{pane}",
                self.instances.len()
            ));
        }
    }

    pub(crate) fn stop_workers(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.live_bridge.cleanup();
        self.finish_project_build();
        self.finish_package_launch();
        let mut save_errors = self.finish_editor_file_save();
        save_errors.extend(self.finish_editor_file_load());
        self.restore_barrier = None;
        self.model_relink_draft = None;
        self.close_play_audio();
        self.retired_ui_workers.extend(self.ui_live.close());
        self.close_audio_device();
        let mut errors = save_errors;
        let relink = self
            .model_relink
            .take()
            .map(app::model_relink::Pending::close);
        if let Err(error) = self.cancel_pending_model() {
            errors.push(format!("model publication stop: {error}"));
        }
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.play.stop_simulation(&mut self.scene)
        })) {
            Ok(Ok(())) => {}
            Ok(Err(error)) => errors.push(format!("simulation stop: {error}")),
            Err(payload) => errors.push(format!(
                "simulation stop panicked: {}",
                panic_message(payload.as_ref())
            )),
        }
        // Close both producers before waiting for either thread to finish.
        let imports = self
            .imports
            .take()
            .map(voxy_assets::AssetImportWorker::close);
        let watcher = self
            .watcher
            .take()
            .map(voxy_assets::SourcePollWorker::close);
        if let Some(worker) = imports
            && let Err(payload) = worker.join()
        {
            errors.push(format!(
                "import worker panicked: {}",
                panic_message(payload.as_ref())
            ));
        }
        if let Some(worker) = watcher
            && let Err(payload) = worker.join()
        {
            errors.push(format!(
                "poll worker panicked: {}",
                panic_message(payload.as_ref())
            ));
        }
        for worker in relink.into_iter().chain(self.retired_model_relink.take()) {
            if let Err(payload) = worker.join() {
                errors.push(format!(
                    "model relink worker panicked: {}",
                    panic_message(payload.as_ref())
                ));
            }
        }
        errors.extend(self.audio.join_workers());
        for worker in self.retired_ui_workers.drain(..) {
            if let Err(payload) = worker.join() {
                errors.push(format!(
                    "audio worker panicked: {}",
                    panic_message(payload.as_ref())
                ));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(format!("shutdown failed: {}", errors.join("; ")).into())
        }
    }

    pub(crate) fn npc_window_acceptance(&self) -> Result<bool, Box<dyn std::error::Error>> {
        let Some(id) = std::env::var_os("VOXY_GAME_SMOKE_NPC_GOAL") else {
            return Ok(true);
        };
        let id = id
            .into_string()
            .map_err(|_| "NPC smoke object ID must be UTF-8")?;
        let owner = self
            .resolve_object(&voxy_scene::ObjectId(id.clone()))
            .ok_or("NPC smoke object is missing")?;
        let route = self
            .scene
            .component::<voxy_gameplay::NpcRoute>(owner)?
            .ok_or("NPC smoke object has no runtime route")?;
        let physics = self
            .play
            .physics
            .as_ref()
            .ok_or("NPC smoke physics is missing")?;
        // Staged NavAgent followers commit their signature-checked cursor into
        // the accepted controller state, so both legacy and agent owners report.
        if !physics.npc_route_completed(&self.scene, owner)? {
            return Ok(false);
        }
        if let Some(progress) = self.play.navigation.follower_progress(owner)
            && !progress.route_completed
        {
            return Ok(false);
        }
        let pose = physics
            .accepted_pose(&self.scene, owner)?
            .ok_or("NPC smoke pose is missing")?;
        let goal = route.goal();
        let position = pose.physical_center;
        // A NavAgent follower finishes inside its configured stopping radius;
        // legacy owners keep the exact final-waypoint check.
        let stopping_distance = self
            .scene
            .component::<voxy_gameplay::NavAgentElement>(owner)?
            .map_or(0.0, |agent| f64::from(agent.stopping_distance));
        let tolerance = 1e-4 + stopping_distance;
        if (position.x - goal.x).abs() > tolerance || (position.z - goal.z).abs() > tolerance {
            return Err("NPC completed route outside its destination".into());
        }
        println!(
            "NPC NATIVE PASS owner={id} frames={} ticks={} x={:.8} z={:.8}",
            self.frames, self.play.simulation_ticks, position.x, position.z
        );
        Ok(true)
    }

    fn standalone_snapshot_acceptance(&mut self) -> Result<bool, Box<dyn std::error::Error>> {
        let Some(operation) = std::env::var_os("VOXY_GAME_SMOKE_SNAPSHOT") else {
            return Ok(true);
        };
        let save = match operation.to_str() {
            Some("save") => true,
            Some("load") => false,
            _ => return Err("invalid standalone snapshot smoke operation".into()),
        };
        if let Some(error) = &self.snapshot_error {
            return Err(format!("standalone snapshot failed: {error}").into());
        }
        let hud = self
            .resolve_object(&voxy_scene::ObjectId("hud".into()))
            .ok_or("missing standalone snapshot HUD")?;
        if let Some((original, confirmed)) = self.standalone_snapshot_smoke {
            if confirmed {
                return Ok(true);
            }
            if self.editor_save.is_some() || self.editor_load.is_some() {
                return Ok(false);
            }
            if save {
                let path =
                    std::env::var_os("VOXY_GAME_SAVE_FILE").ok_or("missing smoke save path")?;
                if !std::path::Path::new(&path).is_file() {
                    return Err("standalone snapshot was not written".into());
                }
                println!("STANDALONE SNAPSHOT SAVE PASS");
            } else {
                let audio = self
                    .audio
                    .play()
                    .ok_or("missing restored standalone audio")?;
                if self.scene.identity() == original
                    || self.scene.active_self(hud)?
                    || !(1..50).contains(&self.play.simulation_ticks)
                    || audio.frames == 0
                    || audio.peak <= 0.
                {
                    return Err(
                        "standalone checkpoint did not restore mid-route HUD and audio".into(),
                    );
                }
                println!(
                    "STANDALONE SNAPSHOT LOAD PASS ticks={} audio_frames={} peak={:.8}",
                    self.play.simulation_ticks, audio.frames, audio.peak
                );
            }
            self.standalone_snapshot_smoke = Some((original, true));
            return Ok(true);
        }
        if save && self.scene.active_self(hud)? {
            let size = self
                .window
                .as_ref()
                .ok_or("missing standalone window")?
                .inner_size();
            let viewport = glam::Vec2::new(size.width as f32, size.height as f32);
            self.game_ui_pointer(viewport * 0.15, viewport, true)?;
            self.game_ui_pointer(viewport * 0.15, viewport, false)?;
            return Ok(false);
        }
        if save && !(1..50).contains(&self.play.simulation_ticks) {
            return Err("standalone NPC reached its goal before save request".into());
        }
        let original = self.scene.identity();
        let modifiers = self.modifiers;
        self.modifiers =
            winit::keyboard::ModifiersState::CONTROL | winit::keyboard::ModifiersState::SHIFT;
        let request = self.snapshot_shortcut(if save { KeyCode::KeyS } else { KeyCode::KeyO });
        self.modifiers = modifiers;
        if !request? {
            return Err("standalone snapshot shortcut was not handled".into());
        }
        self.standalone_snapshot_smoke = Some((original, false));
        Ok(false)
    }

    fn evaluate_window_acceptance(&mut self) -> Result<bool, Box<dyn std::error::Error>> {
        if self.standalone && self.smoke_deadline.is_some() {
            if self.frames >= 3
                && self.play.simulation_ticks > 0
                && self.pending_model.is_none()
                && self.graphics.as_ref().is_some_and(|graphics| {
                    self.required_gpu_assets()
                        .iter()
                        .all(|id| graphics.models.contains_key(id))
                        && self.ui_live.ready()
                        && graphics.ui_presented
                })
                && self.standalone_snapshot_acceptance()?
                && self.npc_window_acceptance()?
            {
                println!(
                    "GAME NATIVE PASS frames={} ticks={}",
                    self.frames, self.play.simulation_ticks
                );
                Ok(true)
            } else {
                Ok(false)
            }
        } else if self.animation_smoke.is_some() {
            self.animation_acceptance()
        } else if self.prefab_smoke.is_some() {
            self.prefab_acceptance()
        } else if self.lod_smoke.is_some() {
            self.lod_acceptance()
        } else if self.scene3d_smoke.is_some() {
            self.scene3d_acceptance()
        } else if self.gameplay_smoke.is_some() {
            self.gameplay_acceptance()
        } else {
            self.smoke_acceptance()
        }
    }
}

pub(crate) fn panic_message(payload: &(dyn std::any::Any + Send)) -> &str {
    payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("non-string panic")
}

impl Drop for App {
    fn drop(&mut self) {
        if let Err(error) = self.stop_workers() {
            eprintln!("VOXY SHUTDOWN FAILED: {error}");
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if let Err(error) = self.initialize(events) {
            self.error = Some(error.to_string());
            events.exit();
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if let Some(window) = &self.window
            && let Err(error) = voxy_player::desktop::placement::on_event(window, &event)
        {
            self.error = Some(error);
            events.exit();
            return;
        }
        if self.unattended_capture
            && !matches!(
                event,
                WindowEvent::CloseRequested
                    | WindowEvent::Resized(_)
                    | WindowEvent::RedrawRequested
                    | WindowEvent::Occluded(_)
                    | WindowEvent::Focused(_)
                    | WindowEvent::ScaleFactorChanged { .. }
            )
        {
            return;
        }
        if let Some(window) = &self.window
            && let Some(accessibility) = &mut self.accessibility
        {
            accessibility.process_event(window, &event);
        }
        if self.trace.enabled
            && matches!(
                event,
                WindowEvent::Focused(_) | WindowEvent::Occluded(_) | WindowEvent::Resized(_)
            )
        {
            println!(
                "EDITOR WINDOW event={event:?} visible={:?} focused={:?}",
                self.window.as_ref().and_then(|window| window.is_visible()),
                self.window.as_ref().map(|window| window.has_focus())
            );
        }
        if matches!(
            event,
            WindowEvent::Occluded(false) | WindowEvent::Resized(_) | WindowEvent::Focused(true)
        ) && matches!(events.control_flow(), ControlFlow::WaitUntil(_))
        {
            events.set_control_flow(ControlFlow::Poll);
            if let Some(window) = &self.window {
                window.request_redraw();
            }
        }
        let result = match event {
            WindowEvent::CloseRequested => {
                match self.preserve_changes_on_close() {
                    Ok(()) => events.exit(),
                    Err(error) => {
                        eprintln!("VOXY CLOSE BLOCKED: {error}");
                        if let Some(window) = &self.window {
                            window.set_title(&format!("Voxy — cannot preserve edits: {error}"));
                        }
                    }
                }
                Ok(())
            }
            WindowEvent::Resized(size) => self.finish_drag(false).and_then(|()| {
                self.authoring.preview_seek = None;
                self.camera_drag = None;
                if let Some(panels) = &mut self.panels {
                    panels.invalidate_presentation();
                }
                self.graphics.as_mut().map_or(Ok(()), |graphics| {
                    graphics.host.as_mut().map_or(Ok(()), |host| {
                        host.resize(size.width, size.height)
                            .map_err(|e| -> Box<dyn std::error::Error> { e.into() })
                    })
                })
            }),
            WindowEvent::Ime(winit::event::Ime::Commit(text)) => {
                if let Err(error) = self.game_ui_ime(&text) {
                    eprintln!("GAME UI IME INPUT FAILED: {error}");
                }
                Ok(())
            }
            WindowEvent::DroppedFile(path) if !self.standalone && self.build.project.is_some() => {
                #[cfg(feature = "project-browser")]
                if path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| s.to_ascii_lowercase().ends_with(".vxsm.json"))
                {
                    self.change_graph_binding(Some(&path));
                    return;
                }
                if app::snapshot_commands::player_save(&path)
                    || app::snapshot_commands::editor_archive(&path)
                {
                    if let Err(error) = self.drop_snapshot(&path) {
                        self.report_snapshot_error(error);
                    }
                } else if let Err(error) =
                    self.add_model(prefab_authoring::model_insertion::ModelInput::File(path))
                {
                    self.model_import_error = Some(error.to_string());
                    self.panel_cache = None;
                }
                Ok(())
            }
            WindowEvent::RedrawRequested => {
                if !frame_pacing::redraw_due(events.control_flow(), Instant::now()) {
                    return;
                }
                let result = self.draw();
                let drawable = !self.window_occluded
                    && self.window.as_ref().is_some_and(|window| {
                        let size = window.inner_size();
                        size.width > 0 && size.height > 0
                    });
                events.set_control_flow(frame_pacing::control_flow(
                    drawable,
                    self.trace.last_outcome,
                    Instant::now(),
                ));
                result
            }
            WindowEvent::CursorMoved { position, .. } => {
                let position = position.to_logical::<f32>(1.0);
                let cursor = Vec2::new(position.x, position.y);
                self.cursor = Some(cursor);
                if let Some(window) = &self.window {
                    let over_panel = self.editor_panels_visible()
                        && self.panels.as_mut().is_some_and(|panels| {
                            panels
                                .hover(Some(cursor / window.scale_factor() as f32))
                                .is_some()
                        });
                    let local = self.window_hud_area().hit(cursor);
                    if !self.game_ui_drag
                        && !self.play_paused
                        && (self.play.playing.is_some() || self.standalone)
                    {
                        self.game_ui_input.move_pointer(local);
                    }
                    let pointer =
                        over_panel || local.is_some_and(|p| self.game_ui_input.interactive_at(p));
                    if pointer != self.ui_pointer_hover {
                        window.set_cursor(if pointer {
                            winit::window::CursorIcon::Pointer
                        } else {
                            winit::window::CursorIcon::Default
                        });
                        self.ui_pointer_hover = pointer;
                    }
                }
                if self.game_ui_drag
                    && let Some(window) = &self.window
                {
                    let hud = self.window_hud_area();
                    match self.game_ui_input.drag(
                        &mut self.scene,
                        hud.size.to_array(),
                        hud.local(cursor).to_array(),
                    ) {
                        Ok(true) => {
                            window.request_redraw();
                            return;
                        }
                        Ok(false) => {}
                        Err(error) => {
                            self.error = Some(error.to_string());
                            return;
                        }
                    }
                }
                if self.authoring.preview_seek.is_some() {
                    let scale = self
                        .window
                        .as_ref()
                        .map_or(1., |window| window.scale_factor() as f32);
                    self.continue_preview_seek(cursor, scale)
                } else if let Some((button, previous)) = self.camera_drag {
                    let delta = cursor - previous;
                    self.camera_drag = Some((button, cursor));
                    if button == MouseButton::Right {
                        self.camera.orbit(delta);
                        Ok(())
                    } else {
                        let size = self.window.as_ref().map_or(Vec2::ONE, |w| {
                            let s = w.inner_size();
                            Vec2::new(s.width as f32, s.height as f32)
                        });
                        self.camera
                            .pan(delta, self.active_camera_size(size))
                            .map_err(Into::into)
                    }
                } else {
                    self.preview_drag(cursor)
                }
            }
            WindowEvent::Touch(_) if self.play_paused => Ok(()),
            WindowEvent::MouseWheel { .. }
                if self.play_paused
                    && self
                        .cursor
                        .is_none_or(|cursor| self.cursor_in_viewport(cursor)) =>
            {
                Ok(())
            }
            WindowEvent::Touch(touch) => {
                if let Some(window) = &self.window {
                    let cursor = Vec2::new(touch.location.x as f32, touch.location.y as f32);
                    let size = window.inner_size();
                    let viewport = Vec2::new(size.width as f32, size.height as f32);
                    let hud = self.hud_area(viewport);
                    if touch.phase == winit::event::TouchPhase::Started {
                        if hud.hit(cursor).is_none() {
                            return;
                        }
                    } else if !self.touch_points.contains_key(&touch.id) {
                        return;
                    }
                    match touch.phase {
                        winit::event::TouchPhase::Started => {
                            self.touch_points.insert(touch.id, cursor);
                            if self.touch_points.len() == 1 {
                                self.cursor = Some(cursor);
                                self.game_ui_pointer(cursor, viewport, true).unwrap_or_else(
                                    |error| {
                                        eprintln!("GAME UI TOUCH FAILED: {error}");
                                    },
                                );
                                self.game_ui_drag = self.game_ui_input.scroll_drag_active();
                                if self.game_ui_drag {
                                    self.touch_scroll = Some(cursor);
                                }
                            } else {
                                self.touch_scroll = None;
                                self.game_ui_drag = false;
                                self.touch_pan_last = Some(touch_average(&self.touch_points));
                                self.touch_pinch_last = Some(touch_distance(&self.touch_points));
                            }
                        }
                        winit::event::TouchPhase::Moved => {
                            self.touch_points.insert(touch.id, cursor);
                            if self.touch_points.len() >= 2 {
                                let average = touch_average(&self.touch_points);
                                if let Some(last) = self.touch_pan_last {
                                    let delta = average - last;
                                    self.touch_pan_last = Some(average);
                                    match self.game_ui_input.scroll(
                                        &mut self.scene,
                                        hud.size.to_array(),
                                        hud.local(average).to_array(),
                                        [-delta.x, -delta.y],
                                    ) {
                                        Ok(true) => window.request_redraw(),
                                        Ok(false) => {}
                                        Err(error) => {
                                            eprintln!("GAME UI TOUCH PAN FAILED: {error}");
                                        }
                                    }
                                    let distance = touch_distance(&self.touch_points);
                                    if let Some(last) = self.touch_pinch_last
                                        && last > 1.0
                                        && distance > 1.0
                                        && (distance / last - 1.0).abs() > 0.01
                                    {
                                        match self.game_ui_input.pinch(
                                            &mut self.scene,
                                            hud.size.to_array(),
                                            hud.local(average).to_array(),
                                            distance / last,
                                        ) {
                                            Ok(true) => window.request_redraw(),
                                            Ok(false) => {}
                                            Err(error) => {
                                                eprintln!("GAME UI TOUCH PINCH FAILED: {error}");
                                            }
                                        }
                                    }
                                    self.touch_pinch_last = Some(distance);
                                }
                            } else if self.touch_scroll.is_some() && self.game_ui_drag {
                                match self.game_ui_input.drag(
                                    &mut self.scene,
                                    hud.size.to_array(),
                                    hud.local(cursor).to_array(),
                                ) {
                                    Ok(true) => window.request_redraw(),
                                    Ok(false) => {}
                                    Err(error) => eprintln!("GAME UI TOUCH DRAG FAILED: {error}"),
                                }
                            }
                        }
                        winit::event::TouchPhase::Ended | winit::event::TouchPhase::Cancelled => {
                            self.touch_points.remove(&touch.id);
                            if self.touch_points.is_empty() {
                                self.game_ui_pointer(cursor, viewport, false)
                                    .unwrap_or_else(|error| {
                                        eprintln!("GAME UI TOUCH FAILED: {error}");
                                    });
                                self.touch_scroll = None;
                                self.game_ui_drag = false;
                                self.touch_pan_last = None;
                                self.touch_pinch_last = None;
                            } else if self.touch_points.len() >= 2 {
                                self.touch_pan_last = Some(touch_average(&self.touch_points));
                            }
                        }
                    }
                }
                Ok(())
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if self.play.playing.is_some()
                    && let (Some(cursor), Some(window)) = (self.cursor, &self.window)
                    && self.cursor_in_viewport(cursor)
                {
                    let scale = window.scale_factor() as f32;
                    let hud = self.window_hud_area();
                    let viewport = hud.size.to_array();
                    let point = hud.local(cursor).to_array();
                    let [delta_x, delta_y] = match delta {
                        winit::event::MouseScrollDelta::LineDelta(x, y) => {
                            [x * 40.0 * scale, y * 40.0 * scale]
                        }
                        winit::event::MouseScrollDelta::PixelDelta(position) => {
                            [position.x as f32, position.y as f32]
                        }
                    };
                    match self.game_ui_input.scroll(
                        &mut self.scene,
                        viewport,
                        point,
                        [-delta_x, -delta_y],
                    ) {
                        Ok(true) => {
                            if let Some(window) = &self.window {
                                window.request_redraw();
                            }
                            return;
                        }
                        Ok(false) => {}
                        Err(error) => {
                            self.error = Some(error.to_string());
                            return;
                        }
                    }
                }
                let y = camera::wheel_steps(
                    delta,
                    self.window
                        .as_ref()
                        .map_or(1., |window| window.scale_factor()),
                );
                if let (Some(cursor), Some(window)) = (self.cursor, &self.window)
                    && self.editor_panels_visible()
                    && cursor.x / (window.scale_factor() as f32) < {
                        let size = window.inner_size().to_logical::<f32>(window.scale_factor());
                        panels::side_widths(Vec2::new(size.width, size.height)).0
                    }
                {
                    let limit = if self.designing_ui() {
                        self.scene.components::<voxy_gameplay::UiElement>().count()
                    } else {
                        self.instances.len()
                    };
                    let scroll = if self.play.playing.is_some() {
                        &mut self.play_tree_scroll
                    } else {
                        &mut self.tree_scroll
                    };
                    *scroll = if y < 0.0 {
                        scroll.saturating_add(1).min(limit.saturating_sub(1))
                    } else {
                        scroll.saturating_sub(1)
                    };
                    Ok(())
                } else if self
                    .cursor
                    .is_some_and(|cursor| !self.standalone && self.cursor_in_viewport(cursor))
                    && (!self.editor_panels_visible()
                        || self.panels.as_ref().is_none_or(panels::Panels::input_ready))
                {
                    let cursor = self.cursor.unwrap();
                    let size = self.window.as_ref().map(|w| w.inner_size()).unwrap();
                    self.view_pointer(cursor, Vec2::new(size.width as f32, size.height as f32))
                        .map(|hit| {
                            if hit.is_some() {
                                self.camera.zoom(y);
                            }
                        })
                } else {
                    Ok(())
                }
            }
            WindowEvent::MouseInput {
                state,
                button: button @ (MouseButton::Right | MouseButton::Middle),
                ..
            } => self.finish_drag(false).and_then(|()| {
                self.camera_drag = None;
                if state == ElementState::Pressed
                    && (!self.editor_panels_visible()
                        || self.panels.as_ref().is_none_or(panels::Panels::input_ready))
                    && let Some(cursor) = self
                        .cursor
                        .filter(|cursor| !self.standalone && self.cursor_in_viewport(*cursor))
                    && let Some(size) = self.window.as_ref().map(|w| w.inner_size())
                    && self
                        .view_pointer(cursor, Vec2::new(size.width as f32, size.height as f32))?
                        .is_some()
                {
                    self.camera_drag = Some((button, cursor));
                }
                Ok(())
            }),
            WindowEvent::CursorLeft { .. } => {
                if let Some(panels) = &mut self.panels {
                    panels.hover(None);
                }
                if self.ui_pointer_hover {
                    if let Some(window) = &self.window {
                        window.set_cursor(winit::window::CursorIcon::Default);
                    }
                    self.ui_pointer_hover = false;
                }
                self.authoring.preview_seek = None;
                self.camera_drag = None;
                self.cursor = None;
                self.game_ui_input.cancel();
                self.finish_drag(false)
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                if let (Some(cursor), Some(window)) = (self.cursor, &self.window) {
                    let size = window.inner_size().to_logical::<f32>(1.0);
                    let viewport = Vec2::new(size.width, size.height);
                    self.dismiss_edit_error();
                    let result = self.pointer_press(cursor, viewport).or_else(|error| {
                        self.report_edit_error(error);
                        Ok(())
                    });
                    self.game_ui_drag = self.game_ui_input.scroll_drag_active();
                    result
                } else {
                    Ok(())
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => {
                self.authoring.preview_seek = None;
                self.game_ui_drag = false;
                if let (Some(cursor), Some(window)) = (self.cursor, &self.window) {
                    let size = window.inner_size();
                    self.game_ui_pointer(
                        cursor,
                        Vec2::new(size.width as f32, size.height as f32),
                        false,
                    )
                    .and_then(|()| self.finish_drag(true))
                    .or_else(|error| {
                        eprintln!("GAME UI ACTION FAILED: {error}");
                        Ok(())
                    })
                } else {
                    self.game_ui_input.cancel();
                    self.finish_drag(true)
                }
            }
            WindowEvent::Occluded(occluded) => {
                self.window_occluded = occluded;
                if occluded {
                    self.authoring.preview_seek = None;
                    if let Some(panels) = &mut self.panels {
                        panels.invalidate_presentation();
                    }
                    self.game_ui_input.cancel();
                    self.camera_drag = None;
                    self.finish_drag(false)
                } else {
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                    Ok(())
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                let was_snapping = self.modifiers.shift_key();
                self.modifiers = modifiers.state();
                if was_snapping != self.modifiers.shift_key()
                    && self.drag.is_some()
                    && let Some(cursor) = self.cursor
                {
                    self.preview_drag(cursor)
                } else {
                    Ok(())
                }
            }
            WindowEvent::Focused(focused) => {
                self.set_game_focus(focused);
                if !focused {
                    self.authoring.preview_seek = None;
                    self.modifiers = winit::keyboard::ModifiersState::empty();
                    if let Some(panels) = &mut self.panels {
                        panels.invalidate_presentation();
                    }
                    self.camera_drag = None;
                }
                if focused {
                    Ok(())
                } else {
                    self.finish_drag(false)
                }
            }
            WindowEvent::KeyboardInput {
                device_id, event, ..
            } => {
                self.keyboard_device = Some(device_id);
                if let PhysicalKey::Code(key) = event.physical_key {
                    if self.modal_key(key, event.state, event.repeat) {
                        return;
                    }
                    if event.state == ElementState::Pressed {
                        if self.dismiss_edit_error()
                            && key == KeyCode::Escape
                            && !(self.designing_ui() && self.field.is_some())
                        {
                            return;
                        }
                        let command = if self.snapshot_draft.is_some() {
                            self.snapshot_path_key(key, event.text.as_deref())
                                .map(|()| true)
                        } else if !event.repeat {
                            self.snapshot_shortcut(key)
                        } else {
                            Ok(false)
                        };
                        match command {
                            Ok(true) => return,
                            Ok(false) => {}
                            Err(error) => {
                                self.report_snapshot_error(error);
                                return;
                            }
                        }
                    }
                    if event.state == ElementState::Pressed && self.snapshot_escape(key) {
                        return;
                    }
                    if event.state == ElementState::Pressed {
                        match self.play_debug_key(key, event.repeat) {
                            Ok(true) => return,
                            Ok(false) => {}
                            Err(error) => {
                                self.report_edit_error(error);
                                return;
                            }
                        }
                    }
                    match self.game_ui_text_key(key, event.state, event.text.as_deref()) {
                        Ok(true) => return,
                        Ok(false) => {}
                        Err(error) => {
                            eprintln!("GAME UI TEXT INPUT FAILED: {error}");
                            return;
                        }
                    }
                    match self.game_ui_page_scroll(key, event.state, event.repeat) {
                        Ok(true) => return,
                        Ok(false) => {}
                        Err(error) => {
                            eprintln!("GAME UI PAGE SCROLL FAILED: {error}");
                            return;
                        }
                    }
                    if self
                        .game_ui_key(key, event.state, event.repeat)
                        .unwrap_or_else(|error| {
                            eprintln!("GAME UI ACTION FAILED: {error}");
                            true
                        })
                    {
                        return;
                    }
                    match self.panel_key(key, event.state, event.repeat) {
                        Ok(true) => return,
                        Err(error) => {
                            self.report_edit_error(error);
                            return;
                        }
                        Ok(false) => {}
                    }
                    if event.state == ElementState::Released {
                        return;
                    }
                    if !event.repeat
                        && let Err(error) = self.game_key(key, event.state)
                    {
                        self.report_edit_error(error);
                        return;
                    }
                    if let Err(error) = self.authoring_input_key(key, event.text.as_deref()) {
                        self.report_edit_error(error);
                    }
                    Ok(())
                } else {
                    Ok(())
                }
            }
            _ => Ok(()),
        };
        if let Err(error) = result {
            if let Err(save_error) = self.preserve_changes_on_close() {
                eprintln!("VOXY AUTOSAVE FAILED: {save_error}");
            }
            self.error = Some(error.to_string());
            events.exit();
        }
        if self.error.is_none() {
            match self.evaluate_window_acceptance() {
                Ok(true) => events.exit(),
                Ok(false) => {}
                Err(error) => {
                    self.error = Some(error.to_string());
                    events.exit();
                }
            }
        }
        if self
            .smoke_deadline
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            self.error = Some(format!(
                "native acceptance timed out: presented={}, last_surface={:?}",
                self.frames, self.trace.last_outcome
            ));
            events.exit();
        }
    }

    fn device_event(
        &mut self,
        _: &ActiveEventLoop,
        device: winit::event::DeviceId,
        event: winit::event::DeviceEvent,
    ) {
        if matches!(event, winit::event::DeviceEvent::Removed)
            && self.keyboard_device == Some(device)
        {
            self.play.player_input.disconnect(0);
            self.keyboard_device = None;
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            if frame_pacing::redraw_due(events.control_flow(), Instant::now()) {
                events.set_control_flow(ControlFlow::Poll);
                window.request_redraw();
            }
        } else {
            events.set_control_flow(ControlFlow::Wait);
        }
    }
}

fn touch_average(points: &BTreeMap<u64, Vec2>) -> Vec2 {
    if points.is_empty() {
        return Vec2::ZERO;
    }
    let mut sum = Vec2::ZERO;
    for point in points.values() {
        sum += *point;
    }
    sum / points.len() as f32
}

#[cfg(test)]
mod touch_tests {
    use super::*;

    #[test]
    fn two_touch_average_tracks_the_editor_gesture_center() {
        let mut points = BTreeMap::new();
        points.insert(1, Vec2::new(10.0, 20.0));
        points.insert(2, Vec2::new(30.0, 60.0));
        assert_eq!(touch_average(&points), Vec2::new(20.0, 40.0));
        assert!((touch_distance(&points) - 44.721_36).abs() < 1e-3);
        points.clear();
        assert_eq!(touch_average(&points), Vec2::ZERO);
        assert_eq!(touch_distance(&points), 0.0);
    }
}

fn touch_distance(points: &BTreeMap<u64, Vec2>) -> f32 {
    let mut values = points.values();
    let Some(first) = values.next() else {
        return 0.0;
    };
    let Some(second) = values.next() else {
        return 0.0;
    };
    (*second - *first).length()
}
