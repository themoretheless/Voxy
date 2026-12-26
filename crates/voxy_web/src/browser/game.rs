//! Package lifecycle, game input and fixed-tick observations exported to JS.
use super::{WebEngine, error};
use std::{future::Future, rc::Rc};
use voxy_render::SceneRenderer;
use wasm_bindgen::prelude::*;

/// A package with resources tied to one device. Dropping it aborts the upload.
#[wasm_bindgen]
#[derive(Debug)]
pub struct PreparedProject {
    device: wgpu::Device,
    renderer: Rc<SceneRenderer>,
    game: crate::project_game::ProjectGame,
}

struct UploadScopes {
    validation: wgpu::ErrorScopeGuard,
    internal: wgpu::ErrorScopeGuard,
    memory: wgpu::ErrorScopeGuard,
}

impl UploadScopes {
    fn new(device: &wgpu::Device) -> Self {
        let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        Self {
            validation,
            internal,
            memory,
        }
    }

    fn finish(self) -> impl Future<Output = Result<(), JsValue>> {
        // Pop synchronously in reverse order. A live game can submit more
        // work while the browser processes this upload's validation results.
        let validation = self.validation.pop();
        let internal = self.internal.pop();
        let memory = self.memory.pop();
        async move {
            let failures = [validation.await, internal.await, memory.await];
            match failures.into_iter().flatten().next() {
                Some(failure) => Err(error(failure)),
                None => Ok(()),
            }
        }
    }
}

impl WebEngine {
    fn project_renderer(&self) -> Rc<SceneRenderer> {
        self.project_scene.clone().unwrap_or_else(|| {
            Rc::new(SceneRenderer::new_lambert(
                &self.device,
                self.scene.color_format(),
            ))
        })
    }

    fn stage_project(&self, bytes: &[u8]) -> Result<PreparedProject, JsValue> {
        if let Some(failure) = self.device_failure() {
            return Err(error(failure));
        }
        let renderer = self.project_renderer();
        let game =
            crate::project_game::ProjectGame::load(bytes, &renderer, &self.device, &self.queue)?;
        Ok(PreparedProject {
            device: self.device.clone(),
            renderer,
            game,
        })
    }

    /// Current canvas CSS rectangle and backing-store size used by every DOM
    /// pointer/wheel mapping.
    fn project_canvas_mapping(&self) -> crate::pointer_input::CanvasMapping {
        let rect = self.canvas.get_bounding_client_rect();
        crate::pointer_input::CanvasMapping {
            left: rect.left(),
            top: rect.top(),
            css_width: rect.width(),
            css_height: rect.height(),
            canvas_width: f64::from(self.canvas.width()),
            canvas_height: f64::from(self.canvas.height()),
        }
    }

    /// Viewport-local backing-store point for a DOM client position over the
    /// canvas. Mirrors the click path's CSS-to-canvas scaling and returns
    /// `None` when the point is outside the visible box or the canvas has no
    /// measurable size.
    fn project_pointer_point(
        &self,
        client_x: f64,
        client_y: f64,
    ) -> Result<Option<[f32; 2]>, JsValue> {
        if !client_x.is_finite() || !client_y.is_finite() {
            return Err(error("invalid pointer position"));
        }
        Ok(crate::pointer_input::canvas_client_point(
            client_x,
            client_y,
            self.project_canvas_mapping(),
        ))
    }
}

#[wasm_bindgen]
impl WebEngine {
    /// Synchronous compatibility API. Use prepare_project_package and
    /// install_project_package to wait for asynchronous WebGPU errors.
    /// # Errors
    /// Rejects invalid packages or unsupported project resources and components.
    pub fn load_project_package(&mut self, bytes: &[u8]) -> Result<(), JsValue> {
        let candidate = self.stage_project(bytes)?;
        self.install_project_package(candidate)
    }

    /// Resolve with a staged game after device validation. Do not keep a
    /// borrow of the live engine across the asynchronous browser callback.
    pub fn prepare_project_package(&self, bytes: &[u8]) -> js_sys::Promise {
        let scopes = UploadScopes::new(&self.device);
        let candidate = self.stage_project(bytes);
        let checked = scopes.finish();
        wasm_bindgen_futures::future_to_promise(async move {
            checked.await?;
            Ok(JsValue::from(candidate?))
        })
    }

    /// Consume a staged project and replace the current session.
    /// # Errors
    /// Rejects stale devices and resources from another engine.
    pub fn install_project_package(&mut self, candidate: PreparedProject) -> Result<(), JsValue> {
        if self.device != candidate.device {
            return Err(error("package belongs to a different device"));
        }
        if let Some(failure) = self.device_failure() {
            return Err(error(failure));
        }
        self.project_scene = Some(candidate.renderer);
        self.project_game = Some(candidate.game);
        Ok(())
    }

    /// Moves the running project onto this engine's device after its resources are ready.
    ///
    /// # Errors
    /// Rejects a destination that already has a project, a missing source game or a failed upload.
    pub async fn recover_project_game_from(
        &mut self,
        previous: &mut WebEngine,
    ) -> Result<(), JsValue> {
        if self.project_game.is_some() {
            return Err(error("recovery destination already has a game"));
        }
        if let Some(failure) = self.device_failure() {
            return Err(error(failure));
        }
        let game = previous
            .project_game
            .as_ref()
            .ok_or_else(|| error("no project game"))?;
        let scopes = UploadScopes::new(&self.device);
        let renderer = self.project_renderer();
        let graphics = game.rebuild_graphics(&renderer, &self.device, &self.queue);
        scopes.finish().await?;
        let graphics = graphics?;
        if let Some(failure) = self.device_failure() {
            return Err(error(failure));
        }
        let mut game = previous
            .project_game
            .take()
            .ok_or_else(|| error("no project game"))?;
        game.install_graphics(graphics);
        self.project_scene = Some(renderer);
        self.project_game = Some(game);
        Ok(())
    }

    /// Dispatches a physical key edge to the shared project action map.
    /// Returns whether the key is bound.
    ///
    /// # Errors
    /// Rejects missing games or invalid input events.
    pub fn project_game_key(&mut self, code: &str, pressed: bool) -> Result<bool, JsValue> {
        self.project_game
            .as_mut()
            .ok_or_else(|| error("no project game"))?
            .key(code, pressed, false)
    }

    /// Forward a physical key with its direction of focus traversal.
    /// # Errors
    /// Returns an error on invalid input or when a game isn't running.
    pub fn project_key_with_shift(
        &mut self,
        code: &str,
        pressed: bool,
        shift: bool,
    ) -> Result<bool, JsValue> {
        self.project_game
            .as_mut()
            .ok_or_else(|| error("no project game"))?
            .key(code, pressed, shift)
    }

    /// Routes one DOM `KeyboardEvent` edge through scene-UI keyboard handling:
    /// focused text editing, Tab traversal, spatial focus navigation, slider
    /// adjustment, Enter/Space activation and Escape cancellation. Returns
    /// whether scene UI consumed the edge; the page calls `preventDefault()`
    /// and skips gameplay key dispatch only then. `modifiers` is the page's
    /// bit set (Ctrl=1, Shift=2, Alt=4, Meta=8); `repeat` is
    /// `KeyboardEvent.repeat`. Missing games return `false` so a key event
    /// racing a load or graphics recovery cannot throw.
    ///
    /// # Errors
    /// Rejects invalid UI state or action dispatch failures.
    pub fn project_game_ui_key(
        &mut self,
        code: &str,
        key: &str,
        modifiers: u8,
        repeat: bool,
        pressed: bool,
    ) -> Result<bool, JsValue> {
        let Some(game) = self.project_game.as_mut() else {
            return Ok(false);
        };
        game.ui_key(code, key, modifiers, repeat, pressed)
    }

    /// Focused text field's selected text for the page's `copy` event.
    pub fn project_game_ui_copy(&self) -> Option<String> {
        self.project_game.as_ref()?.ui_copy()
    }

    /// Cuts and returns the focused text field's selection for the page's
    /// `cut` event. Read-only fields and empty selections return no value.
    ///
    /// # Errors
    /// Rejects a malformed scene while keeping the field unchanged.
    pub fn project_game_ui_cut(&mut self) -> Result<Option<String>, JsValue> {
        let Some(game) = self.project_game.as_mut() else {
            return Ok(None);
        };
        game.ui_cut()
    }

    /// Pastes clipboard text into the focused text field for the page's
    /// `paste` event. Returns whether a text field owned the paste.
    pub fn project_game_ui_paste(&mut self, text: &str) -> bool {
        self.project_game
            .as_mut()
            .is_some_and(|game| game.ui_paste(text))
    }

    /// Inserts committed IME text into the focused text field; returns whether
    /// a text field owned the composition commit.
    pub fn project_game_ui_ime(&mut self, text: &str) -> bool {
        self.project_game
            .as_mut()
            .is_some_and(|game| game.ui_ime(text))
    }

    /// Scene-UI state diagnostics (focus, text editing, controls, dropdowns,
    /// scroll offsets) as JSON for E2E and host qualification.
    ///
    /// # Errors
    /// Rejects a missing project game or a serialization failure.
    pub fn project_game_ui_status(&self) -> Result<String, JsValue> {
        self.project_game
            .as_ref()
            .ok_or_else(|| error("no project game"))?
            .ui_status()
    }

    /// Dispatch a complete primary click in the most recently rendered viewport.
    /// # Errors
    /// Rejects invalid coordinates and missing games.
    pub fn project_game_click(&mut self, x: f32, y: f32) -> Result<bool, JsValue> {
        if !x.is_finite() || !y.is_finite() {
            return Err(error("invalid click position"));
        }
        self.project_game
            .as_mut()
            .ok_or_else(|| error("no project game"))?
            .click([x, y])
    }

    /// Moves scene-UI hover (and an active scroll/slider drag) to a DOM client
    /// point. The CSS-to-canvas scaling matches [`Self::project_game_click`]'s
    /// backing-store viewport space; points outside the canvas are ignored.
    /// While a primary press is held this also advances `UiScroll` drag
    /// scrolling and scrollbar dragging, mirroring the native player's
    /// `ui_drag_at` path. Returns whether the runtime pointer/scroll state
    /// changed.
    ///
    /// # Errors
    /// Rejects non-finite client coordinates.
    pub fn project_game_pointer_move(
        &mut self,
        client_x: f64,
        client_y: f64,
    ) -> Result<bool, JsValue> {
        let Some(point) = self.project_pointer_point(client_x, client_y)? else {
            return Ok(false);
        };
        let Some(game) = self.project_game.as_mut() else {
            return Ok(false);
        };
        game.pointer_move(point)
    }

    /// Clears scene-UI hover after the pointer leaves the canvas.
    pub fn project_game_pointer_leave(&mut self) {
        if let Some(game) = self.project_game.as_mut() {
            game.pointer_leave();
        }
    }

    /// Maps a DOM `wheel` event to scene-UI scrolling. The client point is
    /// mapped with the same CSS-to-backing-store scaling as the pointer exports;
    /// `delta_mode` is `WheelEvent.deltaMode` (`0` pixel, `1` line, `2` page)
    /// and the delta is normalized to backing-store pixels before
    /// `SceneUiRuntime::scroll_at` (positive reveals content right/down, so the
    /// DOM sign is kept). Returns whether a scroll container consumed the wheel
    /// event; callers only `preventDefault` when this is true.
    ///
    /// # Errors
    /// Rejects non-finite client coordinates and missing games.
    pub fn project_game_pointer_wheel(
        &mut self,
        client_x: f64,
        client_y: f64,
        delta_x: f64,
        delta_y: f64,
        delta_mode: u32,
    ) -> Result<bool, JsValue> {
        if !client_x.is_finite() || !client_y.is_finite() {
            return Err(error("invalid pointer position"));
        }
        let mapping = self.project_canvas_mapping();
        let Some(point) = crate::pointer_input::canvas_client_point(client_x, client_y, mapping)
        else {
            return Ok(false);
        };
        let Some(delta) = crate::pointer_input::wheel_scroll_delta(
            delta_x,
            delta_y,
            delta_mode,
            mapping.css_width,
            mapping.css_height,
            mapping.canvas_width / mapping.css_width,
            mapping.canvas_height / mapping.css_height,
        ) else {
            return Ok(false);
        };
        let Some(game) = self.project_game.as_mut() else {
            return Ok(false);
        };
        game.pointer_wheel(point, delta)
    }

    /// Presses scene UI at a DOM client point without activating it yet. A
    /// scrollbar thumb starts a scrollbar drag and a scrollbar track click pages
    /// toward the cursor (both consume the press like the native player).
    /// A following [`Self::project_game_pointer_up`] releases and activates
    /// once; pointer leave, cancel, blur or a release outside the canvas use
    /// [`Self::project_game_pointer_cancel`] instead.
    ///
    /// # Errors
    /// Rejects non-finite client coordinates and missing games.
    pub fn project_game_pointer_down(
        &mut self,
        client_x: f64,
        client_y: f64,
        shift: bool,
    ) -> Result<bool, JsValue> {
        let point = self.project_pointer_point(client_x, client_y)?;
        let Some(game) = self.project_game.as_mut() else {
            return Err(error("no project game"));
        };
        let Some(point) = point else {
            return Ok(false);
        };
        game.pointer_down(point, shift)
    }

    /// Releases an outstanding scene-UI press at a DOM client point, firing
    /// at most one activation. A release outside the canvas cancels instead.
    ///
    /// # Errors
    /// Rejects non-finite client coordinates and missing games.
    pub fn project_game_pointer_up(
        &mut self,
        client_x: f64,
        client_y: f64,
    ) -> Result<bool, JsValue> {
        let point = self.project_pointer_point(client_x, client_y)?;
        let Some(game) = self.project_game.as_mut() else {
            return Err(error("no project game"));
        };
        let Some(point) = point else {
            game.pointer_cancel();
            return Ok(false);
        };
        game.pointer_up(point)
    }

    /// Cancels an outstanding scene-UI pointer press without activating.
    pub fn project_game_pointer_cancel(&mut self) {
        if let Some(game) = self.project_game.as_mut() {
            game.pointer_cancel();
        }
    }

    /// Take a bounded interleaved stereo block at 48 kHz exactly once.
    pub fn take_project_audio(&mut self) -> Option<js_sys::Float32Array> {
        self.project_game.as_mut()?.take_audio()
    }

    /// Observable host audio state for moving-audio E2E and diagnostics:
    /// accumulated RMS/peak/sample count, reverb selection, listener position
    /// and per-source Doppler/occlusion/pinna/low-pass/ITD values as JSON.
    ///
    /// # Errors
    /// Rejects a missing project game or serialization failure.
    pub fn project_game_audio_status(&self) -> Result<String, JsValue> {
        self.project_game
            .as_ref()
            .ok_or_else(|| error("no project game"))?
            .audio_status()
    }

    /// Count completed loads, including restarts of the current scene.
    #[must_use]
    pub fn project_scene_transitions(&self) -> u32 {
        self.project_game
            .as_ref()
            .map_or(0, |game| game.transitions)
    }

    /// Canonical observation for comparing a real browser session with a replay.
    /// # Errors
    /// Rejects invalid input tapes, missing projects or invalid scene data.
    pub fn project_game_observation(&self, tape: &[u8], step: u32) -> Result<String, JsValue> {
        self.project_game
            .as_ref()
            .ok_or_else(|| error("no project game"))?
            .observe(tape, step)
    }

    /// Samples independent gamepad axes and jump for the running project.
    /// # Errors
    /// Rejects missing games and axes outside the finite range [-1, 1].
    pub fn sample_project_gamepad(&mut self, x: f32, z: f32, jump: bool) -> Result<(), JsValue> {
        self.project_game
            .as_mut()
            .ok_or_else(|| error("no project game"))?
            .gamepad(x, z, jump)
    }

    /// Select host-specific input legends without mutating the scene or the tape.
    pub fn set_project_touch_buttons(&mut self, visible: bool) {
        if let Some(game) = &mut self.project_game {
            game.touch_buttons(visible);
        }
    }

    /// Clears held controls and pending presses on loss of game focus.
    pub fn set_project_game_focus(&mut self, focused: bool) {
        if let Some(game) = &mut self.project_game {
            game.focus(focused);
        }
    }

    /// # Errors
    /// Rejects missing games, excessive tick counts and invalid scene updates.
    pub fn step_project_game(&mut self, ticks: u32) -> Result<(), JsValue> {
        self.project_game
            .as_mut()
            .ok_or_else(|| error("no project game"))?
            .step(
                ticks,
                crate::project_game::Gpu {
                    renderer: self
                        .project_scene
                        .as_ref()
                        .ok_or_else(|| error("missing project renderer"))?,
                    device: &self.device,
                    queue: &self.queue,
                },
            )
    }

    /// Advances a project presentation frame using the shared fixed-step clock.
    /// Returns the number of completed simulation ticks.
    /// # Errors
    /// Rejects missing games, invalid elapsed time or invalid scene updates.
    pub fn advance_project_frame(&mut self, elapsed: f64) -> Result<u32, JsValue> {
        self.project_game
            .as_mut()
            .ok_or_else(|| error("no project game"))?
            .advance(
                elapsed,
                crate::project_game::Gpu {
                    renderer: self
                        .project_scene
                        .as_ref()
                        .ok_or_else(|| error("missing project renderer"))?,
                    device: &self.device,
                    queue: &self.queue,
                },
            )
    }

    /// Transitions an animated project object using an authored playback descriptor.
    /// # Errors
    /// Rejects unknown owners, clips and invalid or unsupported settings.
    pub fn transition_project_animation(
        &mut self,
        owner: &str,
        settings_json: &str,
    ) -> Result<(), JsValue> {
        self.project_game
            .as_mut()
            .ok_or_else(|| error("no project game"))?
            .transition_animation(owner, settings_json)
    }

    /// Drains committed animation events as JSON, or returns no value if empty.
    /// # Errors
    /// Rejects missing projects and serialization failures.
    pub fn take_project_animation_events(&mut self) -> Result<Option<String>, JsValue> {
        self.project_game
            .as_mut()
            .ok_or_else(|| error("no project game"))?
            .take_animation_events()
    }

    /// Returns the current project camera target in world coordinates.
    /// # Errors
    /// Rejects calls without a loaded project.
    pub fn project_camera_target(&self) -> Result<Vec<f32>, JsValue> {
        Ok(self
            .project_game
            .as_ref()
            .ok_or_else(|| error("no project game"))?
            .camera_target())
    }

    /// # Errors
    /// Rejects missing games and scene capture errors.
    pub fn project_game_state(&self) -> Result<String, JsValue> {
        self.project_game
            .as_ref()
            .ok_or_else(|| error("no project game"))?
            .state()
    }

    /// Dynamic navigation refresh diagnostics for the running project.
    /// # Errors
    /// Rejects missing projects and JSON serialization failures.
    pub fn project_navigation_status(&self) -> Result<String, JsValue> {
        let game = self
            .project_game
            .as_ref()
            .ok_or_else(|| error("no project game"))?;
        serde_json::to_string(&game.navigation_status()).map_err(error)
    }

    /// Adds a runtime static obstacle for dynamic-navigation E2E; returns a handle.
    /// # Errors
    /// Rejects missing games, non-finite/invalid sizes, over-limit obstacles and scene errors.
    pub fn project_navigation_add_obstacle(
        &mut self,
        x: f32,
        y: f32,
        z: f32,
        half_x: f32,
        half_y: f32,
        half_z: f32,
    ) -> Result<u32, JsValue> {
        self.project_game
            .as_mut()
            .ok_or_else(|| error("no project game"))?
            .add_navigation_obstacle([x, y, z], [half_x, half_y, half_z])
    }

    /// Moves a runtime navigation obstacle by handle.
    /// # Errors
    /// Rejects missing games, non-finite positions and scene errors.
    pub fn project_navigation_move_obstacle(
        &mut self,
        handle: u32,
        x: f32,
        y: f32,
        z: f32,
    ) -> Result<bool, JsValue> {
        self.project_game
            .as_mut()
            .ok_or_else(|| error("no project game"))?
            .move_navigation_obstacle(handle, [x, y, z])
    }

    /// Removes a runtime navigation obstacle by handle.
    /// # Errors
    /// Rejects missing games and scene errors.
    pub fn project_navigation_remove_obstacle(&mut self, handle: u32) -> Result<bool, JsValue> {
        self.project_game
            .as_mut()
            .ok_or_else(|| error("no project game"))?
            .remove_navigation_obstacle(handle)
    }

    /// Returns dynamic navigation status, active owner routes/positions and obstacles.
    /// # Errors
    /// Rejects missing games and JSON serialization failures.
    pub fn project_navigation_snapshot(&self) -> Result<String, JsValue> {
        let game = self
            .project_game
            .as_ref()
            .ok_or_else(|| error("no project game"))?;
        serde_json::to_string(&game.navigation_snapshot()).map_err(error)
    }
}
