//! In-game UI activation and input routing while playing.
//!
//! Methods of [`App`] split out of lib.rs (plan step C4); they keep the same
//! bodies and private access through `crate::*`.

use super::ui_text_caret;
use crate::*;

impl App {
    fn clear_ui_tooltip(&mut self) {
        if let Some(graphics) = &mut self.graphics
            && graphics.ui_tooltip_key.is_some()
        {
            graphics.ui_tooltip.clear();
            graphics.ui_tooltip_key = None;
        }
    }

    fn refresh_live_hover(&mut self, viewport: [f32; 2]) {
        if self.replay_viewport.is_none()
            && let Err(error) = self.game_ui_input.update_hover(&mut self.scene, viewport)
        {
            eprintln!("GAME UI HOVER CANCELLED: {error}");
        }
    }

    pub(crate) fn update_ui_tooltip(
        &mut self,
        viewport: [f32; 2],
    ) -> Result<(), Box<dyn std::error::Error>> {
        // Hover refresh extracts the whole UI layout; skip it outside Play (and
        // when no presented UI exists) so editing frames do not pay that cost.
        if (self.play.playing.is_none() && !self.standalone) || self.ui_live.presented().is_none() {
            self.clear_ui_tooltip();
            return Ok(());
        }
        self.refresh_live_hover(viewport);
        let key = self
            .game_ui_input
            .tooltip()
            .and_then(|tip| self.ui_live.tooltip_frame(tip, viewport));
        if self
            .graphics
            .as_ref()
            .is_some_and(|g| g.ui_tooltip_key == key)
        {
            return Ok(());
        }
        let (Some(frame), Some(prepared)) = (&key, self.ui_live.presented_text()) else {
            self.clear_ui_tooltip();
            return Ok(());
        };
        // A failed optional overlay cannot remove the HUD or stop Play. Do not
        // retry the same malformed label until its input or font changes.
        let meshes = prepared
            .tooltip_meshes(&frame.view, viewport)
            .unwrap_or_else(|error| {
                eprintln!("GAME UI TOOLTIP UNAVAILABLE: {error}");
                Vec::new()
            });
        let Some(graphics) = &mut self.graphics else {
            return Ok(());
        };
        graphics.residency_cache.geometry_live = graphics.geometry_bytes();
        match ui_live::upload_on(
            &graphics.renderer,
            &graphics.device,
            &graphics.queue,
            &mut graphics.residency_cache,
            &meshes,
        ) {
            Ok(draws) => {
                graphics.ui_tooltip = draws;
                graphics.ui_tooltip_key = key;
            }
            Err(error) => {
                graphics.ui_tooltip.clear();
                graphics.ui_tooltip_key = None;
                eprintln!("GAME UI TOOLTIP DEFERRED: {error}");
            }
        }
        Ok(())
    }

    pub(crate) fn check_game_ui(&self) -> Result<(), Box<dyn std::error::Error>> {
        let mut ui = voxy_gameplay::SceneUiRuntime::new(128);
        ui.refresh(&self.scene, [1280.0, 720.0])?;
        let snapshot = ui.snapshot().ok_or("missing game UI snapshot")?;
        let count = snapshot.elements.len();
        let expected: Vec<_> = snapshot
            .elements
            .iter()
            .filter(|element| element.enabled && element.clip.is_some())
            .filter_map(|element| {
                element
                    .descriptor
                    .action
                    .as_ref()
                    .map(|action| voxy_gameplay::UiActionEvent {
                        owner: element.owner,
                        action: action.clone(),
                    })
            })
            .collect();
        for event in &expected {
            ui.traverse(false);
            ui.key_press();
            if ui.key_release().as_ref() != Some(event) {
                return Err("game UI keyboard target mismatch".into());
            }
        }
        let text = ui_text::UiTextPreparation::prepare_import(
            &self.scene,
            &self.authoring.authoring_project,
            [1280.0, 720.0],
        )?;
        let text = text.value();
        let meshes = ui_draw::build(ui.snapshot().ok_or("missing UI layout")?, &text.runs)?;
        let glyph_quads: usize = meshes
            .iter()
            .filter(|draw| draw.atlas.is_some())
            .map(|draw| draw.mesh.indices().len() / 6)
            .sum();
        if meshes.iter().any(|draw| {
            !ui.snapshot().is_some_and(|snapshot| {
                snapshot
                    .elements
                    .iter()
                    .any(|element| element.owner == draw.owner)
            })
        }) {
            return Err("UI mesh owner missing".into());
        }
        println!(
            "GAME UI MESH draws={} glyph_quads={glyph_quads}",
            meshes.len()
        );
        println!(
            "GAME UI TEXT fonts={} runs={} glyphs={}",
            text.font_count(),
            text.runs.len(),
            text.runs
                .iter()
                .map(|run| run.run.glyphs().len())
                .sum::<usize>()
        );
        println!("GAME UI LAYOUT elements={count} buttons={}", expected.len());
        Ok(())
    }

    pub(crate) fn queue_ui_action(&mut self, event: voxy_gameplay::UiActionEvent) {
        if let Some(actions) = &mut self.play.ui_actions
            && let Err(error) = actions.enqueue(&self.scene, event)
        {
            eprintln!("GAME UI ACTION REJECTED: {error}");
        }
    }

    pub(crate) fn game_ui_display_ready(&mut self, viewport: [f32; 2]) -> bool {
        if self.play_paused {
            return false;
        }
        // Headless callers have no asynchronous display; native input must use
        // the snapshot acknowledged by an actual presented frame.
        if self.window.is_none() {
            return true;
        }
        match self
            .game_ui_input
            .admit_presented(&self.scene, viewport, self.ui_live.presented())
        {
            Ok(ready) => ready,
            Err(error) => {
                eprintln!("GAME UI INPUT CANCELLED: {error}");
                false
            }
        }
    }

    pub(crate) fn activate_game_ui(
        &mut self,
        event: voxy_gameplay::UiActionEvent,
    ) -> Result<(), voxy_input::InputError> {
        if let Some(raw_target) = voxy_player::parse_scene_load_action(&event.action) {
            match SourcePath::new(raw_target) {
                Ok(target) => {
                    self.pending_play_scene_transition = Some(target);
                }
                Err(error) => {
                    eprintln!("GAME UI SCENE TRANSITION REJECTED ({raw_target}): {error}");
                }
            }
            return Ok(());
        }
        if self
            .play
            .ui_actions
            .as_ref()
            .is_some_and(|actions| actions.handles(&event.action))
        {
            self.queue_ui_action(event);
            return Ok(());
        }
        if self.play.player_input.state(&event.action).is_none() {
            // UI-only actions share the same bounded named map as physical input.
            self.play.player_input.bind(&event.action, Vec::new())?;
        }
        self.play.player_input.activate(&event.action)?;
        eprintln!(
            "GAME UI ACTION owner={:?} action={}",
            event.owner, event.action
        );
        Ok(())
    }

    // Native viewport coordinates use the same bounded f32 layout as rendering.
    pub(crate) fn game_ui_key(
        &mut self,
        key: KeyCode,
        state: ElementState,
        repeat: bool,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        if self.play.playing.is_none() && !self.standalone {
            return Ok(false);
        }
        let viewport = self.window_hud_area().size.to_array();
        self.game_ui_key_at(key, state, repeat, viewport)
    }

    pub(crate) fn game_ui_key_at(
        &mut self,
        key: KeyCode,
        state: ElementState,
        repeat: bool,
        viewport: [f32; 2],
    ) -> Result<bool, Box<dyn std::error::Error>> {
        if !self.game_ui_display_ready(viewport) {
            return Ok(false);
        }
        let before = self.game_ui_input.focused_owner();
        match self.game_ui_input.key(
            &self.scene,
            viewport,
            key,
            state,
            repeat,
            self.modifiers.shift_key(),
        ) {
            Ok((consumed, event)) => {
                if self.game_ui_input.focused_owner() != before {
                    let _ = self.game_ui_input.ensure_focus_visible(&mut self.scene);
                }
                if let Some(event) = event {
                    self.activate_game_ui(event)?;
                }
                Ok(consumed)
            }
            Err(error) => {
                eprintln!("GAME UI INPUT CANCELLED: {error}");
                Ok(false)
            }
        }
    }

    pub(crate) fn game_ui_focus_owner(
        &mut self,
        owner: voxy_scene::NodeId,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        if self.play.playing.is_none() && !self.standalone {
            return Ok(false);
        }
        let viewport = self.window_hud_area().size.to_array();
        if !self.game_ui_display_ready(viewport) {
            return Ok(false);
        }
        match self.game_ui_input.focus_owner(&self.scene, viewport, owner) {
            Ok(focused) => {
                if focused {
                    let _ = self.game_ui_input.ensure_focus_visible(&mut self.scene);
                }
                Ok(focused)
            }
            Err(error) => {
                eprintln!("GAME UI ACCESSIBILITY FOCUS REJECTED: {error}");
                Ok(false)
            }
        }
    }

    pub(crate) fn read_system_clipboard(&mut self) -> Option<String> {
        if self.system_clipboard.is_none() {
            self.system_clipboard = crate::system_clipboard::open();
        }
        self.system_clipboard
            .as_mut()
            .and_then(crate::system_clipboard::SystemClipboard::read)
    }

    pub(crate) fn write_system_clipboard(&mut self, text: &str) {
        if self.system_clipboard.is_none() {
            self.system_clipboard = crate::system_clipboard::open();
        }
        if let Some(clipboard) = &mut self.system_clipboard {
            clipboard.write(text);
        }
    }

    pub(crate) fn game_ui_text_key(
        &mut self,
        key: KeyCode,
        state: ElementState,
        text: Option<&str>,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        if self.play.playing.is_none() && !self.standalone {
            return Ok(false);
        }
        let viewport = self.window_hud_area().size.to_array();
        if !self.game_ui_display_ready(viewport) {
            return Ok(false);
        }
        let ctrl = self.modifiers.control_key() || self.modifiers.super_key();
        let clipboard_key =
            ctrl && state == ElementState::Pressed && self.game_ui_input.editing_text();
        if clipboard_key && key == KeyCode::KeyV {
            // Headless Play has no window or system clipboard: Ctrl+V uses the
            // internal clipboard updated by Ctrl+C/X. Native Play prefers the
            // system clipboard and falls back to the internal copy.
            let system = self
                .window
                .is_some()
                .then(|| self.read_system_clipboard())
                .flatten();
            if let Some(text) = system {
                self.text_clipboard = text;
            }
        }
        // Copy with an empty selection must not publish a previous selection.
        let copy = clipboard_key && matches!(key, KeyCode::KeyC | KeyCode::KeyX);
        let mut selection = String::new();
        let result = self.game_ui_input.text_key_with_clipboard(
            &self.scene,
            viewport,
            key,
            state,
            text,
            ctrl,
            self.modifiers.shift_key(),
            if copy {
                &mut selection
            } else {
                &mut self.text_clipboard
            },
        );
        match result {
            Ok(consumed) => {
                if consumed && !selection.is_empty() {
                    if self.window.is_some() {
                        self.write_system_clipboard(&selection);
                    }
                    self.text_clipboard = selection;
                }
                Ok(consumed)
            }
            Err(error) => Err(error.into()),
        }
    }

    pub(crate) fn game_ui_page_scroll(
        &mut self,
        key: KeyCode,
        state: ElementState,
        repeat: bool,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        if !matches!(key, KeyCode::PageUp | KeyCode::PageDown)
            || state != ElementState::Pressed
            || repeat
            || self.game_ui_input.focused_owner().is_none()
        {
            return Ok(false);
        }
        if self.play.playing.is_none() && !self.standalone {
            return Ok(false);
        }
        let direction = if key == KeyCode::PageDown { 1 } else { -1 };
        self.game_ui_input
            .page_scroll(&mut self.scene, direction)
            .map_err(Into::into)
    }

    pub(crate) fn game_ui_ime(&mut self, text: &str) -> Result<bool, Box<dyn std::error::Error>> {
        if self.play.playing.is_none() && !self.standalone {
            return Ok(false);
        }
        let viewport = self.window_hud_area().size.to_array();
        if !self.game_ui_display_ready(viewport) {
            return Ok(false);
        }
        self.game_ui_input
            .ime(&self.scene, viewport, text)
            .map_err(Into::into)
    }

    fn clear_ui_runtime_frame(&mut self) {
        if let Some(graphics) = &mut self.graphics {
            graphics.ui_runtime_frame.clear();
            graphics.ui_runtime_frame_key = None;
        }
    }

    /// Replace the authored draws as one unit while field or control state differs.
    pub(crate) fn update_ui_runtime_frame(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.play.playing.is_none() && !self.standalone {
            self.clear_ui_runtime_frame();
            return Ok(());
        }
        let Some(key) = self.ui_live.runtime_frame(&self.game_ui_input) else {
            self.clear_ui_runtime_frame();
            return Ok(());
        };
        if self
            .graphics
            .as_ref()
            .is_none_or(|graphics| graphics.ui_runtime_frame_key.as_ref() == Some(&key))
        {
            return Ok(());
        }
        let mut snapshot = key.snapshot.clone();
        let Some(prepared) = self.ui_live.presented_text() else {
            self.clear_ui_runtime_frame();
            return Ok(());
        };
        let runs = match prepared.prepare_snapshot(
            &snapshot,
            self.game_ui_input
                .accessibility_runtime()
                .focused_text_display_cursor(),
        ) {
            Ok(runs) => runs,
            Err(error) => {
                eprintln!("GAME UI RUNTIME FRAME PREPARE FAILED: {error}");
                self.clear_ui_runtime_frame();
                return Ok(());
            }
        };
        ui_text_caret::append(&mut snapshot, &runs, |owner| {
            self.game_ui_input.text_caret_state(owner)
        });
        super::ui_scrollbar::append_elements(&mut snapshot, &self.scene);
        let meshes = match ui_draw::build(&snapshot, &runs) {
            Ok(meshes) => meshes,
            Err(error) => {
                eprintln!("GAME UI RUNTIME FRAME BUILD FAILED: {error}");
                self.clear_ui_runtime_frame();
                return Ok(());
            }
        };
        let Some(graphics) = &mut self.graphics else {
            return Ok(());
        };
        graphics.residency_cache.geometry_live = graphics.geometry_bytes();
        match ui_live::upload_on(
            &graphics.renderer,
            &graphics.device,
            &graphics.queue,
            &mut graphics.residency_cache,
            &meshes,
        ) {
            Ok(draws) => {
                graphics.ui_runtime_frame = draws;
                graphics.ui_runtime_frame_key = Some(key);
            }
            Err(error) => {
                graphics.ui_runtime_frame.clear();
                graphics.ui_runtime_frame_key = None;
                eprintln!("GAME UI RUNTIME FRAME DEFERRED: {error}");
            }
        }
        Ok(())
    }

    pub(crate) fn publish_accessibility(&mut self) {
        let hud = self.window_hud_area();
        if let Some(accessibility) = &mut self.accessibility {
            let tooltip = self
                .game_ui_input
                .tooltip()
                .map(|tip| (tip.owner, tip.text.clone()));
            accessibility.publish_at(
                hud.origin,
                Some(self.game_ui_input.accessibility_runtime()),
                self.ui_live
                    .presented()
                    .filter(|view| view.viewport == hud.size.to_array()),
                self.game_ui_input.focused_owner(),
                tooltip
                    .as_ref()
                    .map(|(owner, text)| (*owner, text.as_str())),
            );
        }
    }

    pub(crate) fn poll_accessibility_actions(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let Some(accessibility) = &mut self.accessibility else {
            return Ok(());
        };
        let actions = accessibility.take_actions();
        if actions.is_empty() {
            return Ok(());
        }
        let viewport = self.window_hud_area().size.to_array();
        if !self.game_ui_display_ready(viewport) {
            return Ok(());
        }
        for resolved in actions {
            let request = resolved.request;
            let (owner, action) = (&resolved.owner, &resolved.binding);
            if self.scene.local(*owner).is_err() {
                continue;
            }
            match request.action {
                accesskit::Action::Focus => {
                    self.game_ui_focus_owner(*owner)?;
                }
                accesskit::Action::Click => {
                    if let Some(control) = self.game_ui_input.activate_control(*owner) {
                        if let Some(action) = control.action {
                            self.activate_game_ui(voxy_gameplay::UiActionEvent {
                                owner: control.owner,
                                action,
                            })?;
                        }
                        continue;
                    }
                    let Some(action) = action else {
                        continue;
                    };
                    self.activate_game_ui(voxy_gameplay::UiActionEvent {
                        owner: *owner,
                        action: action.clone(),
                    })?;
                }
                accesskit::Action::SetTextSelection => {
                    if let Some(selection) = resolved.selection {
                        self.game_ui_input
                            .set_accessible_selection(*owner, &selection);
                    }
                }
                accesskit::Action::ReplaceSelectedText | accesskit::Action::SetValue => {
                    match request.data {
                        Some(accesskit::ActionData::Value(text)) => {
                            let _ = self.game_ui_input.replace_text(
                                *owner,
                                &text,
                                request.action == accesskit::Action::ReplaceSelectedText,
                            );
                        }
                        Some(accesskit::ActionData::NumericValue(value)) => {
                            if let Some(event) =
                                self.game_ui_input.set_control_value(*owner, value as f32)
                                && let Some(action) = event.action
                            {
                                self.activate_game_ui(voxy_gameplay::UiActionEvent {
                                    owner: event.owner,
                                    action,
                                })?;
                            }
                        }
                        _ => {}
                    }
                }
                accesskit::Action::ScrollUp
                | accesskit::Action::ScrollDown
                | accesskit::Action::ScrollLeft
                | accesskit::Action::ScrollRight
                | accesskit::Action::ScrollIntoView
                | accesskit::Action::SetScrollOffset
                | accesskit::Action::Increment
                | accesskit::Action::Decrement => {
                    self.handle_accessibility_control(*owner, request.action, request.data)?;
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn handle_accessibility_control(
        &mut self,
        owner: voxy_scene::NodeId,
        action: accesskit::Action,
        data: Option<accesskit::ActionData>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(delta) = voxy_player::desktop::accessibility::scroll_step(action) {
            let _ = self
                .game_ui_input
                .scroll_owner(&mut self.scene, owner, delta);
            return Ok(());
        }
        match action {
            accesskit::Action::ScrollIntoView => {
                let _ = self.game_ui_input.scroll_into_view(&mut self.scene, owner);
            }
            accesskit::Action::SetScrollOffset => {
                if let Some(accesskit::ActionData::SetScrollOffset(point)) = data {
                    let _ = self.game_ui_input.set_scroll_owner(
                        &mut self.scene,
                        owner,
                        [point.x as f32, point.y as f32],
                    );
                }
            }
            accesskit::Action::Increment | accesskit::Action::Decrement => {
                let direction = if action == accesskit::Action::Increment {
                    1.0
                } else {
                    -1.0
                };
                if let Some(event) = self.game_ui_input.adjust_control(owner, direction)
                    && let Some(action) = event.action
                {
                    self.activate_game_ui(voxy_gameplay::UiActionEvent {
                        owner: event.owner,
                        action,
                    })?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub(crate) fn game_ui_pointer(
        &mut self,
        cursor: Vec2,
        viewport: Vec2,
        pressed: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if self.play.playing.is_none() && !self.standalone {
            return Ok(());
        }
        let hud = self.hud_area(viewport);
        let cursor = hud.local(cursor);
        let viewport = hud.size;
        if !self.game_ui_display_ready(viewport.to_array()) {
            return Ok(());
        }
        if pressed
            && self
                .game_ui_input
                .scrollbar_track_click(&mut self.scene, cursor.to_array())?
        {
            return Ok(());
        }
        let caret = if pressed {
            self.pointer_text_caret(viewport.to_array(), cursor.to_array())
        } else {
            None
        };
        match self.game_ui_input.pointer_with_caret(
            &self.scene,
            viewport.to_array(),
            cursor.to_array(),
            pressed,
            caret,
            self.modifiers.shift_key(),
        ) {
            Ok(Some(event)) => {
                self.activate_game_ui(event)?;
            }
            Ok(None) => {}
            Err(error) => eprintln!("GAME UI INPUT CANCELLED: {error}"),
        }
        if !pressed {
            match self.game_ui_input.click_dropdown(
                &mut self.scene,
                viewport.to_array(),
                cursor.to_array(),
            ) {
                Ok(Some(control)) => {
                    if let Some(action) = control.action {
                        self.activate_game_ui(voxy_gameplay::UiActionEvent {
                            owner: control.owner,
                            action,
                        })?;
                    }
                }
                Ok(None) => {}
                Err(error) => eprintln!("GAME UI DROPDOWN FAILED: {error}"),
            }
        }
        Ok(())
    }

    /// Rendered caret boundaries for a press on an editable UI text field.
    /// Returns `None` for non-text targets or when layout/font data is
    /// unavailable; `SceneUiRuntime` then uses its deterministic logical
    /// fallback. Prepared runs use the same font decoding as the painted caret.
    fn pointer_text_caret(
        &mut self,
        viewport: [f32; 2],
        cursor: [f32; 2],
    ) -> Option<(voxy_scene::NodeId, voxy_gameplay::TextCaretLayout)> {
        self.game_ui_input.refresh(&self.scene, viewport).ok()?;
        let (owner, enabled, snapshot, focused_cursor) = {
            let runtime = self.game_ui_input.accessibility_runtime();
            let (owner, enabled) = runtime.pointer_target(cursor)?;
            let snapshot = runtime.snapshot_with_text()?;
            (
                owner,
                enabled,
                snapshot,
                runtime.focused_text_display_cursor(),
            )
        };
        if !enabled {
            return None;
        }
        let element = snapshot
            .elements
            .iter()
            .find(|element| element.owner == owner)?;
        element.text_input.as_ref()?;
        let label = if let Some(prepared) = self.ui_live.presented_text() {
            let runs = prepared.prepare_snapshot(&snapshot, focused_cursor).ok()?;
            runs.into_iter().find(|label| label.owner == owner)?
        } else {
            // Headless Play has no presented frame: decode the authored fonts
            // on demand, bounded by the same UI text budgets as rendering.
            let prepared = ui_text::UiTextPreparation::prepare(
                &self.scene,
                &self.authoring.authoring_project,
                viewport,
            )
            .ok()?;
            let runs = prepared.prepare_snapshot(&snapshot, focused_cursor).ok()?;
            runs.into_iter().find(|label| label.owner == owner)?
        };
        Some((
            owner,
            voxy_gameplay::TextCaretLayout::from_prepared(&label)?,
        ))
    }
}
