use super::*;
use winit::window::CursorIcon;

/// A hidden Metal surface can return immediately. Keep processing input and
/// timeouts, but don't spin the simulation and GPU queue while it is hidden.
pub(super) fn presentation_flow(outcome: RenderOutcome, now: Instant) -> ControlFlow {
    use std::time::Duration;
    match outcome {
        RenderOutcome::Presented | RenderOutcome::Reconfigured => ControlFlow::Poll,
        RenderOutcome::SkippedOccluded | RenderOutcome::Suspended => {
            ControlFlow::WaitUntil(now + Duration::from_millis(50))
        }
        RenderOutcome::SkippedTimeout | RenderOutcome::SkippedValidation => {
            ControlFlow::WaitUntil(now + Duration::from_millis(8))
        }
    }
}

pub(super) fn player_window_title(project: &str, paused: bool, fps: Option<u32>) -> String {
    let fps = fps.map_or_else(String::new, |fps| format!(" {fps} fps"));
    if paused {
        format!("Voxy Player - {project}{fps} [paused]")
    } else {
        format!("Voxy Player - {project}{fps}")
    }
}

pub(super) use voxy_native_player::render::Notice;

impl WindowedPlayer {
    fn notify_result(
        &mut self,
        action: &str,
        success: &'static str,
        failure: &'static str,
        result: Result<(), String>,
    ) {
        let failed = result.is_err();
        let message = if let Err(error) = result {
            eprintln!("voxy_player {action} failed: {error}");
            failure
        } else {
            success
        };
        let duration = std::time::Duration::from_secs(if failed { 4 } else { 2 });
        self.notice = Some((Notice { message, failed }, Instant::now() + duration));
        self.refresh_title(None);
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    pub(super) fn refresh_title(&self, fps: Option<u32>) {
        if let Some(window) = &self.window {
            let mut title =
                player_window_title(&self.runtime.project.descriptor.name, self.paused, fps);
            if let Some((notice, _)) = self.notice {
                title.push_str(" - ");
                title.push_str(notice.message);
            }
            window.set_title(&title);
        }
    }

    pub(super) fn expire_notice(&mut self, now: Instant) {
        if self.notice.is_some_and(|(_, until)| now >= until) {
            self.notice = None;
            self.refresh_title(Some(self.fps));
        }
    }

    pub(super) fn reload_from_launch(&mut self) {
        if self.load_path.is_none() && self.load_slot.is_none() {
            self.notify_result(
                "reload",
                "",
                "No startup save",
                Err("no --load or --load-slot".into()),
            );
            return;
        }
        let result = self.reload_runtime();
        self.notify_result("reload", "Game reloaded", "Reload failed", result);
    }

    pub(super) fn handle_quick_slot_key(&mut self, code: KeyCode, state: ElementState) -> bool {
        if state != ElementState::Pressed {
            return false;
        }
        match code {
            KeyCode::F5 => {
                let result = self.quick_save();
                self.notify_result("quicksave", "Game saved", "Save failed", result);
            }
            KeyCode::F6 => {
                let result = self.quick_load();
                self.notify_result("quickload", "Game loaded", "Load failed", result);
            }
            _ => return false,
        }
        true
    }

    pub(super) fn quick_save(&mut self) -> Result<(), String> {
        let store = self
            .quick_slots
            .as_ref()
            .ok_or("quicksave directory unavailable")?;
        let bytes = self.runtime.save_bytes().map_err(|e| e.to_string())?;
        store.write(&self.quick_slot_name, &bytes)?;
        eprintln!("voxy_player: quicksave written to {}", self.quick_slot_name);
        Ok(())
    }

    pub(super) fn quick_load(&mut self) -> Result<(), String> {
        let store = self
            .quick_slots
            .as_ref()
            .ok_or("quicksave directory unavailable")?
            .clone();
        let previous = self.load_slot.take();
        self.load_slot = Some((store, self.quick_slot_name.clone()));
        let result = self.reload_runtime();
        self.load_slot = previous;
        result
    }

    pub(super) fn handle_page_scroll(
        &mut self,
        code: KeyCode,
        state: ElementState,
        repeat: bool,
    ) -> bool {
        if !matches!(code, KeyCode::PageUp | KeyCode::PageDown)
            || state != ElementState::Pressed
            || repeat
            || self.runtime.ui.focused_owner().is_none()
        {
            return false;
        }
        let direction = if code == KeyCode::PageDown { 1 } else { -1 };
        match self.runtime.ui_page_scroll(direction) {
            Ok(true) => {
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            Ok(false) => {}
            Err(error) => eprintln!("voxy_player: page scroll rejected: {error}"),
        }
        true
    }

    pub(super) fn read_system_clipboard(&mut self) -> Option<String> {
        if self.system_clipboard.is_none() {
            self.system_clipboard = arboard::Clipboard::new().ok();
        }
        self.system_clipboard
            .as_mut()
            .and_then(|clipboard| clipboard.get_text().ok())
    }

    pub(super) fn write_system_clipboard(&mut self, text: &str) {
        if self.system_clipboard.is_none() {
            self.system_clipboard = arboard::Clipboard::new().ok();
        }
        if let Some(clipboard) = &mut self.system_clipboard {
            let _ = clipboard.set_text(text.to_owned());
        }
    }

    pub(super) fn update_ui_cursor(&mut self, cursor: [f32; 2]) {
        let pointer = self.runtime.ui.interactive_at(cursor);
        if pointer == self.ui_pointer_hover {
            return;
        }
        if let Some(window) = &self.window {
            window.set_cursor(if pointer {
                CursorIcon::Pointer
            } else {
                CursorIcon::Default
            });
            self.ui_pointer_hover = pointer;
        }
    }

    pub(super) fn log_cursor_pick(&self) {
        let (Some(cursor), Some(window)) = (self.cursor, &self.window) else {
            return;
        };
        let size = window.inner_size();
        match self.runtime.pick_at(
            cursor,
            [size.width.max(1) as f32, size.height.max(1) as f32],
        ) {
            Ok(Some(hit)) => eprintln!("voxy_player: picked {:?}", hit.owner),
            Ok(None) => {}
            Err(error) => eprintln!("voxy_player: pick failed: {error}"),
        }
    }

    pub(super) fn update_fps_title(&mut self) {
        if self.fps_window_start.elapsed().as_secs() < 1 {
            return;
        }
        self.fps = self.fps_frames;
        self.fps_frames = 0;
        self.fps_window_start = Instant::now();
        self.refresh_title(Some(self.fps));
    }

    pub(super) fn toggle_fullscreen(&mut self) {
        let Some(window) = &self.window else {
            return;
        };
        self.fullscreen = !self.fullscreen;
        window.set_fullscreen(
            self.fullscreen
                .then_some(winit::window::Fullscreen::Borderless(None)),
        );
    }
}

impl WindowedPlayer {
    pub(super) fn request_screenshot(&mut self) {
        if self.screenshot_pending {
            return;
        }
        let request = self
            .surface
            .as_mut()
            .ok_or_else(|| "no surface".to_owned())
            .and_then(|surface| {
                surface
                    .request_frame_capture()
                    .map_err(|error| error.to_string())
            });
        if let Err(error) = request {
            self.notify_screenshot(Err(error));
        } else {
            self.screenshot_pending = true;
        }
    }

    fn notify_screenshot(&mut self, result: Result<(), String>) {
        self.notify_result(
            "screenshot",
            "Screenshot saved",
            "Screenshot failed",
            result,
        );
    }

    pub(super) fn finish_screenshot(&mut self) {
        if !self.screenshot_pending {
            return;
        }
        let Some(surface) = &mut self.surface else {
            self.screenshot_pending = false;
            self.notify_screenshot(Err("surface lost".into()));
            return;
        };
        let Some((frame, capture)) = surface.take_frame_capture() else {
            return;
        };
        self.screenshot_pending = false;
        let result = capture.and_then(|(png, size)| {
            let slots = self.quick_slots.as_ref().ok_or("no screenshot directory")?;
            let path = slots.screenshot_path(frame);
            write_screenshot_png(&path, &png, size)?;
            eprintln!("voxy_player: screenshot saved to {}", path.display());
            Ok(())
        });
        self.notify_screenshot(result);
    }
}

pub(super) fn write_screenshot_png(
    path: &std::path::Path,
    pixels: &[u8],
    size: [u32; 2],
) -> Result<(), String> {
    let png = voxy_render::screenshot_png(pixels, size)?;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    voxy_assets::save_atomic_new_file(path, &png, 272 * 1024 * 1024).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_load_preserves_state_and_a_retry_replaces_the_notice() {
        let source =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-3d-action");
        let root = std::env::temp_dir().join(format!(
            "voxy-player-notice-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let registry = build_player_registry().unwrap();
        let project = LoadedPlayerProject::open(&source, &registry).unwrap();
        let mut runtime = StandaloneRuntime::start(registry, project, true).unwrap();
        runtime.target = source;
        let mut player = WindowedPlayer::new(
            runtime,
            None,
            None,
            root.clone(),
            "quick".into(),
            960,
            540,
            false,
            false,
        );
        let check = |player: &WindowedPlayer, message, failed| {
            assert_eq!(player.notice.unwrap().0, Notice { message, failed });
        };
        assert!(!player.handle_quick_slot_key(KeyCode::F5, ElementState::Released));
        assert!(player.notice.is_none());
        player.reload_from_launch();
        check(&player, "No startup save", true);
        assert!(player.handle_quick_slot_key(KeyCode::F5, ElementState::Pressed));
        check(&player, "Game saved", false);
        let path = root.join("quick.voxyslot");
        let saved = std::fs::read(&path).unwrap();
        player
            .runtime
            .advance(FIXED_DT, Vec2::new(960., 540.), None)
            .unwrap();
        let before = player.runtime.save_bytes().unwrap();
        let mut broken = saved.clone();
        *broken.last_mut().unwrap() ^= 1;
        std::fs::write(&path, broken).unwrap();
        assert!(player.handle_quick_slot_key(KeyCode::F6, ElementState::Pressed));
        check(&player, "Load failed", true);
        assert!(player.load_slot.is_none());
        assert_eq!(player.runtime.save_bytes().unwrap(), before);
        player.load_path = Some(path.clone());
        player.reload_from_launch();
        check(&player, "Reload failed", true);
        assert_eq!(player.runtime.save_bytes().unwrap(), before);
        std::fs::write(&path, saved).unwrap();
        assert!(player.handle_quick_slot_key(KeyCode::F6, ElementState::Pressed));
        check(&player, "Game loaded", false);
        assert!(player.load_slot.is_none());
        assert_eq!(player.load_path.as_ref(), Some(&path));
        assert_ne!(player.runtime.save_bytes().unwrap(), before);
        player.reload_from_launch();
        check(&player, "Game reloaded", false);
        let deadline = player.notice.unwrap().1;
        player.expire_notice(
            deadline
                .checked_sub(std::time::Duration::from_nanos(1))
                .unwrap(),
        );
        check(&player, "Game reloaded", false);
        player.expire_notice(deadline);
        assert!(player.notice.is_none());
        player.request_screenshot();
        check(&player, "Screenshot failed", true);
        player.quick_slots = None;
        assert!(player.handle_quick_slot_key(KeyCode::F5, ElementState::Pressed));
        check(&player, "Save failed", true);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn screenshot_png_encoder_rejects_bad_buffers() {
        let path = std::env::temp_dir().join(format!(
            "voxy-shot-{}-{}.png",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_nanos())
        ));
        write_screenshot_png(&path, &[255, 0, 0, 255], [1, 1]).unwrap();
        assert!(std::fs::metadata(&path).unwrap().len() > 8);
        let png = std::fs::read(&path).unwrap();
        assert!(write_screenshot_png(&path, &[0; 4], [1, 1]).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), png);
        std::fs::remove_file(&path).unwrap();
        assert!(write_screenshot_png(&path, &png, [1, 2]).is_err());
        write_screenshot_png(&path, &png, [1, 1]).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), png);
        let _ = std::fs::remove_file(&path);
        assert!(write_screenshot_png(&path, &[0; 3], [1, 1]).is_err());
        assert!(write_screenshot_png(&path, &[], [0, 0]).is_err());
    }
}
