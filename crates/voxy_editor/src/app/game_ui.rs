//! In-game UI activation and input routing while playing.
//!
//! Methods of [`App`] split out of lib.rs (plan step C4); they keep the same
//! bodies and private access through `crate::*`.

use crate::*;

impl App {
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
        let viewport = self.window.as_ref().map_or([1280.0, 720.0], |window| {
            let size = window.inner_size();
            [size.width as f32, size.height as f32]
        });
        if !self.game_ui_display_ready(viewport) {
            return Ok(false);
        }
        match self.game_ui_input.key(
            &self.scene,
            viewport,
            key,
            state,
            repeat,
            self.modifiers.shift_key(),
        ) {
            Ok((consumed, event)) => {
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

    pub(crate) fn game_ui_text_key(
        &mut self,
        key: KeyCode,
        state: ElementState,
        text: Option<&str>,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        if self.play.playing.is_none() && !self.standalone {
            return Ok(false);
        }
        let viewport = self.window.as_ref().map_or([1280.0, 720.0], |window| {
            let size = window.inner_size();
            [size.width as f32, size.height as f32]
        });
        if !self.game_ui_display_ready(viewport) {
            return Ok(false);
        }
        match self
            .game_ui_input
            .text_key(&self.scene, viewport, key, state, text)
        {
            Ok(consumed) => Ok(consumed),
            Err(error) => {
                eprintln!("GAME UI TEXT INPUT CANCELLED: {error}");
                Ok(false)
            }
        }
    }

    pub(crate) fn game_ui_ime(&mut self, text: &str) -> Result<bool, Box<dyn std::error::Error>> {
        if self.play.playing.is_none() && !self.standalone {
            return Ok(false);
        }
        let viewport = self.window.as_ref().map_or([1280.0, 720.0], |window| {
            let size = window.inner_size();
            [size.width as f32, size.height as f32]
        });
        if !self.game_ui_display_ready(viewport) {
            return Ok(false);
        }
        match self.game_ui_input.ime(&self.scene, viewport, text) {
            Ok(consumed) => Ok(consumed),
            Err(error) => {
                eprintln!("GAME UI IME INPUT CANCELLED: {error}");
                Ok(false)
            }
        }
    }

    fn clear_ui_runtime_text(&mut self) {
        if let Some(graphics) = &mut self.graphics {
            graphics.ui_runtime_text.clear();
            graphics.ui_runtime_text_key = None;
        }
    }

    /// Re-renders only editable text fields with their live runtime text. The
    /// authored publication stays the base layer; this overlay repaints the
    /// field's background and label on top with the same decoded fonts.
    pub(crate) fn update_ui_runtime_text(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.play.playing.is_none() && !self.standalone {
            self.clear_ui_runtime_text();
            return Ok(());
        }
        let Some(snapshot) = self.game_ui_input.text_overlay_snapshot() else {
            self.clear_ui_runtime_text();
            return Ok(());
        };
        let mut hasher = blake3::Hasher::new();
        for element in &snapshot.elements {
            if let Some(text) = &element.descriptor.text {
                hasher.update(text.font.as_bytes());
                hasher.update(&text.size.to_bits().to_le_bytes());
                hasher.update(text.content.as_bytes());
            }
            for value in element.rect {
                hasher.update(&value.to_bits().to_le_bytes());
            }
            if let Some(clip) = element.clip {
                for value in clip {
                    hasher.update(&value.to_bits().to_le_bytes());
                }
            }
            for value in element.descriptor.color {
                hasher.update(&value.to_bits().to_le_bytes());
            }
        }
        let key = *hasher.finalize().as_bytes();
        let Some(graphics) = &self.graphics else {
            return Ok(());
        };
        if graphics.ui_runtime_text_key == Some(key) {
            return Ok(());
        }
        let Some(prepared) = self.ui_live.presented_text() else {
            self.clear_ui_runtime_text();
            return Ok(());
        };
        let runs = match prepared.prepare_snapshot(&snapshot) {
            Ok(runs) => runs,
            Err(error) => {
                eprintln!("GAME UI TEXT OVERLAY PREPARE FAILED: {error}");
                self.clear_ui_runtime_text();
                return Ok(());
            }
        };
        let meshes = match ui_draw::build(&snapshot, &runs) {
            Ok(meshes) => meshes,
            Err(error) => {
                eprintln!("GAME UI TEXT OVERLAY BUILD FAILED: {error}");
                self.clear_ui_runtime_text();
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
                graphics.ui_runtime_text = draws;
                graphics.ui_runtime_text_key = Some(key);
            }
            Err(error) => {
                graphics.ui_runtime_text.clear();
                graphics.ui_runtime_text_key = None;
                eprintln!("GAME UI TEXT OVERLAY DEFERRED: {error}");
            }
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
        if !self.game_ui_display_ready(viewport.to_array()) {
            return Ok(());
        }
        match self.game_ui_input.pointer(
            &self.scene,
            viewport.to_array(),
            cursor.to_array(),
            pressed,
        ) {
            Ok(Some(event)) => {
                self.activate_game_ui(event)?;
            }
            Ok(None) => {}
            Err(error) => eprintln!("GAME UI INPUT CANCELLED: {error}"),
        }
        Ok(())
    }
}
