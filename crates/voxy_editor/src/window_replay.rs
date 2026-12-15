//! Deterministic input in a native editor game window. The regular GPU and UI
//! publishers run until a frame is visible before the next input edge is sent.
use super::HeadlessGame;
use std::{
    error::Error,
    path::Path,
    time::{Duration, Instant},
};
use voxy_player::replay::{Observation, Replay, ReplayHost};
use winit::{
    application::ApplicationHandler, event::WindowEvent, event_loop::ActiveEventLoop,
    window::WindowId,
};

struct Run {
    game: HeadlessGame,
    tape: Replay,
    samples: Vec<Observation>,
    step: u32,
    visible_steps: u32,
    last_progress: Instant,
    error: Option<String>,
    done: bool,
    capture: bool,
    requested: bool,
    png: Vec<u8>,
}

impl HeadlessGame {
    /// Drive a fresh session through a real game window with offline audio.
    /// Each input is delivered only after the current scene, models and UI
    /// have been published. Time waiting on assets does not advance the clock.
    /// # Errors
    /// Fails on a missing display, mismatched viewport, early close, timeout,
    /// failed restoration of the authoring scene, or output error.
    pub fn replay_window(
        self,
        tape: Replay,
        output: &Path,
        msaa4: bool,
    ) -> Result<(), Box<dyn Error>> {
        self.replay_window_with_capture(tape, output, msaa4, None)
    }

    /// Run a window replay, optionally reading back the final presented frame.
    /// # Errors
    /// As for [Self::replay_window], plus readback or PNG publication failures.
    pub fn replay_window_with_capture(
        self,
        tape: Replay,
        output: &Path,
        msaa4: bool,
        png: Option<&Path>,
    ) -> Result<(), Box<dyn Error>> {
        self.replay_window_with_checkpoint(tape, output, msaa4, png, None)
    }

    /// Present a fresh or resumed portable scene. Publish outputs only once
    /// every tick and the final frame have completed and Play has stopped.
    pub fn replay_window_with_checkpoint(
        mut self,
        tape: Replay,
        output: &Path,
        msaa4: bool,
        png: Option<&Path>,
        save: Option<&Path>,
    ) -> Result<(), Box<dyn Error>> {
        if let Some(path) = save
            && (path == output || Some(path) == png || self.app.portable.is_none())
        {
            return Err("a portable game and distinct save path are required".into());
        }
        if png == Some(output) {
            return Err("capture and report need distinct paths".into());
        }
        if (self.fixed_ticks() != 0 && self.app.portable.is_none()) || self.app.window.is_some() {
            return Err("a window replay requires a new session".into());
        }
        self.app.replay_viewport = Some(tape.viewport());
        self.app.msaa4 = msaa4;
        self.app.gamepad = None;
        let mut run = Run {
            game: self,
            tape,
            samples: Vec::new(),
            step: 0,
            visible_steps: 0,
            last_progress: Instant::now(),
            error: None,
            done: false,
            capture: png.is_some(),
            requested: false,
            png: Vec::new(),
        };
        let result = run.execute();
        let state = save
            .filter(|_| result.is_ok())
            .map(|_| run.game.portable_checkpoint())
            .transpose();
        run.game.stop()?;
        let report = result?;
        if let (Some(path), Some(bytes)) = (save, state?) {
            voxy_assets::save_atomic_new_file(path, &bytes, voxy_player::desktop::save::LIMIT)?;
        }
        if let Some(path) = png {
            voxy_assets::save_atomic_new_file(path, &run.png, 128 * 1024 * 1024)?;
        }
        let bytes = serde_json::to_vec_pretty(&report)?;
        voxy_assets::save_atomic_new_file(output, &bytes, 8 * 1024 * 1024)?;
        Ok(())
    }
}

impl Run {
    fn execute(&mut self) -> Result<serde_json::Value, Box<dyn Error>> {
        voxy_player::desktop::event_loop()?.run_app(self)?;
        if let Some(error) = self.error.take().or_else(|| self.game.app.error.take()) {
            return Err(error.into());
        }
        if !self.done || self.visible_steps != self.tape.ticks() + 1 {
            return Err(format!("incomplete editor replay after {} steps", self.step).into());
        }
        let app = &mut self.game.app;
        let surface = app
            .graphics
            .as_ref()
            .and_then(|g| g.host.as_ref())
            .ok_or("no surface")?;
        if let Some(error) = surface.device_failure() {
            return Err(error.to_owned().into());
        }
        let info = surface.adapter_info();
        let report = serde_json::json!({
            "version": 1, "adapter": info.name, "backend": format!("{:?}", info.backend),
            "device_type": format!("{:?}", info.device_type),
            "world_samples": surface.scene_sample_count(),
            "viewport": self.tape.viewport(), "ticks": self.step,
            "presented": app.frames, "visible_states": self.visible_steps,
            "audio": "offline", "replay": self.samples,
            "editor_play": !app.standalone,
            "authoring_restored": !app.standalone,
        });
        // replay_window publishes only after stop verifies the pre-Play document.
        Ok(report)
    }

    fn redraw(&mut self) -> Result<(), Box<dyn Error>> {
        let app = &mut self.game.app;
        let window = app.window.clone().ok_or("missing replay window")?;
        let size = window.inner_size();
        let viewport = self.tape.viewport();
        if [size.width, size.height] != viewport {
            return Err(format!("expected editor viewport {viewport:?}, got {size:?}").into());
        }
        let before = app.frames;
        let capture = self.capture && self.step == self.tape.ticks();
        if capture && !self.requested {
            app.graphics
                .as_mut()
                .and_then(|g| g.host.as_mut())
                .ok_or("missing replay surface")?
                .request_frame_capture()?;
            self.requested = true;
        }
        app.draw()?;
        // A skipped acquire leaves the request pending. Drain every presented
        // candidate so a loading frame can never stand in for the final image.
        let candidate = if capture && app.frames != before {
            let graphics = app.graphics.as_mut().ok_or("missing replay graphics")?;
            graphics.device.poll(wgpu::PollType::wait_indefinitely())?;
            let (_, result) = graphics
                .host
                .as_mut()
                .and_then(voxy_render::SceneSurface::take_frame_capture)
                .ok_or("missing final replay frame")?;
            self.requested = false;
            let (png, dimensions) = result?;
            if dimensions != viewport {
                return Err("unexpected replay capture size".into());
            }
            Some(png)
        } else {
            None
        };
        if app.frames == before
            || app.pending_model.is_some()
            || !app.graphics.as_ref().is_some_and(|graphics| {
                app.required_gpu_assets()
                    .iter()
                    .all(|id| graphics.models.contains_key(id))
                    && app.ui_live.ready()
                    && graphics.ui_presented
            })
            || !app.game_ui_display_ready(viewport.map(|v| v as f32))
        {
            return Ok(());
        }
        self.last_progress = Instant::now();
        self.visible_steps += 1;
        if self.tape.samples_at(self.step) {
            self.samples.push(self.tape.sample(self.step, &self.game)?);
        }
        if self.step == self.tape.ticks() {
            if let Some(png) = candidate {
                if !matches!(
                    voxy_render::screenshot_png(&png, viewport)?,
                    std::borrow::Cow::Borrowed(_)
                ) {
                    return Err("expected encoded surface capture".into());
                }
                self.png = png;
            }
            self.done = true;
            return Ok(());
        }
        self.tape.deliver(self.step, &mut self.game)?;
        self.game.step(viewport)?;
        self.step += 1;
        Ok(())
    }

    fn fail(&mut self, events: &ActiveEventLoop, message: String) {
        self.error.get_or_insert(message);
        events.exit();
    }
}

impl ApplicationHandler for Run {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if let Err(error) = self.game.app.initialize(events) {
            self.fail(events, error.to_string());
        } else {
            self.last_progress = Instant::now();
            events.set_control_flow(winit::event_loop::ControlFlow::Poll);
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if let Some(window) = &self.game.app.window
            && let Err(error) = voxy_player::desktop::placement::on_event(window, &event)
        {
            self.fail(events, error);
            return;
        }
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::RedrawRequested if !self.done => {
                if let Err(error) = self.redraw() {
                    self.fail(events, format!("editor replay step {}: {error}", self.step));
                } else if self.done {
                    events.exit();
                }
            }
            // Live input must not be mixed into a deterministic tape.
            _ => {}
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        if events.exiting() || self.done || self.error.is_some() {
            return;
        }
        if self.last_progress.elapsed() >= Duration::from_mins(1) {
            let app = &self.game.app;
            self.fail(events, format!(
                "editor replay stalled at step {}, presented={}, last={:?}, models_pending={}, ui_ready={}, ui_presented={}",
                self.step, app.frames, app.trace.last_outcome, app.pending_model.is_some(), app.ui_live.ready(),
                app.graphics.as_ref().is_some_and(|g| g.ui_presented)
            ));
        } else if let Some(window) = &self.game.app.window {
            window.request_redraw();
        }
    }
}
