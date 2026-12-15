//! Bounded UI and scene-switch state. GPU resources are rebuilt after device loss.
use super::{Gpu, error};
use glam::{Mat4, Vec2};
use voxy_assets::{AssetLocations, ResourcePackage};
use voxy_gameplay::{
    SceneFonts, SceneUiRuntime, SceneUiSnapshot, TextCaretLayout, UiActionEvent, UiActionHandlers,
    append_focus_ring, load_scene_fonts, prepare_ui_text_at_cursor,
};
use voxy_player::{
    parse_scene_load_action, register_builtin_ui_handlers, replay::Key, scene_input,
};
use voxy_render::{
    LabelAtlas, LabelGlyph, SceneDraw, SceneGeometry, SceneTexture, SceneTransform, UiTextDraw,
    upload_ui_label, upload_ui_rects,
};
use voxy_scene::{NodeId, SceneGraph, SceneSimulation};
use wasm_bindgen::JsValue;

/// Publish exact glyph caret boundaries for a pointer press on an editable
/// web UI field, using the same `snapshot_with_text` and focused-cursor
/// prepared text/font path as the renderer, so clicks and the displayed
/// scrolled window agree. Returns `None` for non-text targets or fields whose
/// text cannot be prepared, in which case the runtime keeps its bidi-aware
/// logical fallback.
fn click_caret_layout(
    ui: &SceneUiRuntime,
    fonts: &SceneFonts,
    position: [f32; 2],
) -> Option<(voxy_scene::NodeId, TextCaretLayout)> {
    let (owner, enabled) = ui.pointer_target(position)?;
    if !enabled {
        return None;
    }
    let snapshot = ui.snapshot_with_text()?;
    let element = snapshot
        .elements
        .iter()
        .find(|element| element.owner == owner)?;
    element.text_input.as_ref()?;
    let runs =
        prepare_ui_text_at_cursor(&snapshot, |id| fonts.get(id), ui.focused_text_cursor()).ok()?;
    scene_input::caret_layout_from_prepared(ui, position, &runs)
}

#[derive(Debug)]
pub(super) struct Interface {
    ui: SceneUiRuntime,
    handlers: UiActionHandlers,
    activation: u8,
    pub(super) pending: Option<String>,
    fonts: SceneFonts,
    pub(super) viewport: [f32; 2],
    pub(super) touch_buttons: bool,
}

impl Interface {
    pub(super) fn new(
        package: &ResourcePackage,
        assets: &AssetLocations,
        graph: &SceneGraph,
    ) -> Result<Self, JsValue> {
        let fonts =
            load_scene_fonts(assets, graph, |id, limit| package.read(id, limit)).map_err(error)?;
        let mut handlers = UiActionHandlers::new(graph, 128, 128, 128);
        register_builtin_ui_handlers(&mut handlers).map_err(error)?;
        let viewport = [1280., 720.];
        let mut ui = SceneUiRuntime::new(128);
        ui.refresh(graph, viewport).map_err(error)?;
        Ok(Self {
            ui,
            handlers,
            activation: 0,
            pending: None,
            fonts,
            viewport,
            touch_buttons: false,
        })
    }

    fn action(&mut self, graph: &SceneGraph, event: Option<UiActionEvent>) -> Result<(), JsValue> {
        if let Some(event) = event {
            if let Some(target) = parse_scene_load_action(&event.action) {
                self.pending = Some(target.to_owned());
            } else {
                self.handlers.enqueue(graph, event).map_err(error)?;
            }
        }
        Ok(())
    }

    pub(super) fn click(
        &mut self,
        graph: &mut SceneGraph,
        position: [f32; 2],
    ) -> Result<bool, JsValue> {
        self.ui.refresh(graph, self.viewport).map_err(error)?;
        let caret = click_caret_layout(&self.ui, &self.fonts, position);
        let (consumed, action) =
            scene_input::click_with_caret(&mut self.ui, graph, position, self.viewport, caret)
                .map_err(error)?;
        self.action(graph, action)?;
        Ok(consumed)
    }

    pub(super) fn key(
        &mut self,
        graph: &SceneGraph,
        code: &str,
        pressed: bool,
        reverse: bool,
    ) -> Result<bool, JsValue> {
        let code = match code {
            "Enter" => Key::Enter,
            "Space" => Key::Space,
            "Tab" => Key::Tab,
            "ArrowLeft" => Key::ArrowLeft,
            "ArrowRight" => Key::ArrowRight,
            "ArrowUp" => Key::ArrowUp,
            "ArrowDown" => Key::ArrowDown,
            _ => return Ok(false),
        };
        let (consumed, action) = scene_input::key(
            &mut self.ui,
            &mut self.activation,
            graph,
            self.viewport,
            scene_input::KeyEdge {
                code,
                pressed,
                reverse,
                repeat: false,
            },
        )
        .map_err(error)?;
        self.action(graph, action)?;
        Ok(consumed)
    }

    pub(super) fn blur(&mut self) {
        self.activation = 0;
        self.ui.cancel_key_press();
    }

    pub(super) fn dispatch(
        &mut self,
        graph: &SceneGraph,
        simulation: &mut SceneSimulation,
    ) -> Result<(), JsValue> {
        for result in self
            .handlers
            .dispatch(graph, simulation.commands())
            .map_err(error)?
        {
            result.map_err(error)?;
        }
        Ok(())
    }
}

#[derive(Debug)]
pub(super) struct Display {
    transform: SceneTransform,
    panels: Option<SceneGeometry>,
    labels: Vec<UiTextDraw>,
    last: Option<(
        SceneUiSnapshot,
        Option<NodeId>,
        Option<(NodeId, usize)>,
        bool,
    )>,
}

impl Display {
    pub(super) fn new(gpu: Gpu<'_>) -> Result<Self, JsValue> {
        Ok(Self {
            transform: gpu
                .renderer
                .create_transform(gpu.device, Mat4::IDENTITY)
                .map_err(error)?,
            panels: None,
            labels: Vec::new(),
            last: None,
        })
    }

    pub(super) fn update(
        &mut self,
        gpu: Gpu<'_>,
        interface: &mut Interface,
        graph: &SceneGraph,
        viewport: Vec2,
    ) -> Result<(), JsValue> {
        interface.viewport = viewport.to_array();
        interface
            .ui
            .refresh(graph, interface.viewport)
            .map_err(error)?;
        let Some(snapshot) = interface.ui.snapshot_with_text() else {
            self.last = None;
            self.panels = None;
            self.labels.clear();
            return Ok(());
        };
        let focus = interface.ui.focused_owner();
        // The focused caret selects the shaped window for an overflowing
        // editable field, so it is part of the display cache key: moving the
        // caret inside an already-focused field must re-prepare and re-upload
        // the label just like click layout preparation does.
        let cursor = interface.ui.focused_text_cursor();
        if let Some((previous, owner, previous_cursor, touch)) = &self.last
            && *touch == interface.touch_buttons
            && previous == &snapshot
            && *owner == focus
            && *previous_cursor == cursor
        {
            return Ok(());
        }
        let mut rects = Vec::new();
        for element in &snapshot.elements {
            if let Some(clip) = element.clip
                && element.descriptor.color[3] > 0.
            {
                rects.push((clip, element.descriptor.color));
            }
        }
        if let Some(owner) = focus
            && let Some(item) = snapshot.elements.iter().find(|item| item.owner == owner)
            && let Some(clip) = item.clip
        {
            append_focus_ring(&mut rects, clip);
        }
        let panels = upload_ui_rects(gpu.renderer, gpu.device, viewport, &rects).map_err(error)?;
        let mut labels = Vec::new();
        let mut bytes = 32 * 1024 * 1024_usize;
        let mut display = std::borrow::Cow::Borrowed(&snapshot);
        if interface.touch_buttons {
            display
                .to_mut()
                .apply_input_hints(graph, voxy_gameplay::UiHintSource::TouchButtons);
        }
        for label in prepare_ui_text_at_cursor(&display, |id| interface.fonts.get(id), cursor)
            .map_err(error)?
        {
            let atlas = label.run.atlas();
            bytes = bytes
                .checked_sub(atlas.alpha().len() * 4)
                .ok_or_else(|| error("browser UI texture budget exceeded"))?;
            let layout = LabelAtlas {
                dimensions: atlas.dimensions(),
                alpha: atlas.alpha(),
                origin: label.origin,
                color: label.source.color,
                clip: label.clip,
                viewport,
            };
            let glyphs = label.run.glyphs().iter().map(|glyph| LabelGlyph {
                origin: glyph.origin,
                offset: glyph.region.origin,
                size: glyph.region.size,
            });
            if let Some(draw) = upload_ui_label(gpu.renderer, gpu.device, gpu.queue, layout, glyphs)
                .map_err(error)?
            {
                labels.push(draw);
            }
        }
        self.last = Some((snapshot, focus, cursor, interface.touch_buttons));
        self.panels = panels;
        self.labels = labels;
        Ok(())
    }

    pub(super) fn append<'a>(&'a self, white: &'a SceneTexture, draws: &mut Vec<SceneDraw<'a>>) {
        if let Some(panels) = &self.panels {
            draws.push(SceneDraw {
                geometry: panels,
                texture: white,
                transform: &self.transform,
                overlay: true,
            });
        }
        for label in &self.labels {
            draws.push(SceneDraw {
                geometry: &label.geometry,
                texture: &label.texture,
                transform: &self.transform,
                overlay: true,
            });
        }
    }
}
