//! The live view is tied to the last acknowledged layout. Polling it does not
//! dispatch hover or focus. Writes require the exact interaction revision.
use super::{
    controls::{self, Control},
    *,
};
use crate::panels::Panels;
use std::hash::{Hash, Hasher};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Surface {
    #[default]
    Panels,
    Labels,
    Game,
    Performance,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Operation {
    Press {
        id: String,
    },
    ReplaceDraft {
        text: String,
    },
    CommitDraft,
    CancelDraft,
    Drag {
        node_id: String,
        from: [f32; 2],
        to: [f32; 2],
    },
    GameClick {
        node_id: String,
        expected_layout_id: String,
        point: Option<[f32; 2]>,
    },
}

fn hit_id(targets: &[Control], id: Option<voxy_ui::WidgetId>) -> Option<&str> {
    targets
        .iter()
        .find(|c| Some(c.region.id) == id)
        .map(|c| c.id.as_str())
}

impl App {
    fn ui_view(&self) -> ResultOf<([u32; 2], f32)> {
        let window = self.window.as_ref().ok_or("No editor window")?;
        let size = window.inner_size();
        Ok(([size.width, size.height], window.scale_factor() as f32))
    }

    fn ui_draft(&self) -> Option<Value> {
        let (index, text) = self.field.as_ref()?;
        let caret = self.ui_caret();
        Some(json!({
            "index":index,"field":self.designing_ui().then(||controls::field_name(*index)).flatten(),
            "text":text,"caretByte":caret.map(|c|c.position),
            "selectionBytes":caret.and_then(|c|c.selection),"editable":caret.is_some()
        }))
    }

    fn panels_ready_for_controls(&self, panels: &Panels) -> ResultOf<bool> {
        if !self.editor_panels_visible() || !panels.input_ready() || self.panel_cache.is_none() {
            return Ok(false);
        }
        let matches =
            if self.play.playing.is_some() && self.inspector == crate::InspectorMode::Profiler {
                panels
                    .focus
                    .matches_play_tree(&self.object_ids, self.inspected_index())
            } else {
                panels
                    .focus
                    .matches_context(&self.panel_document()?, self.selected, self.inspector)
            };
        Ok(matches)
    }

    fn interaction_revision(&self) -> ResultOf<String> {
        let mut hash = std::hash::DefaultHasher::new();
        self.scene.identity().hash(&mut hash);
        let playing = self.play.playing.is_some();
        if !playing {
            self.scene.change_token().hash(&mut hash);
        }
        let mut bindings = Vec::new();
        let mut focused = None;
        if let Some(panels) = &self.panels
            && self.editor_panels_visible()
        {
            focused = panels.focus.focused().map(|id| id.0);
            for item in panels.targets() {
                bindings.push((item.id.0, rect(item), item.enabled));
            }
        }
        let context = json!([
            std::process::id(),
            hash.finish(),
            self.live_bridge.ui_serial,
            self.ui_view()?,
            playing,
            self.play_paused,
            controls::mode(self.inspector),
            self.object_ids.get(self.inspected_index()),
            self.extra_selected,
            self.ui_draft(),
            self.tree_scroll,
            self.play_tree_scroll,
            focused,
            bindings
        ]);
        digest(&context)
    }

    fn controls(&self) -> ResultOf<Vec<Control>> {
        let panels = self.panels.as_ref().ok_or("missing panels")?;
        (0..panels.targets().len())
            .map(|i| Control::new(self, panels, i))
            .collect()
    }

    fn describe_panel(&self, surface: Surface, query: &Query, scale: f32) -> ResultOf<Value> {
        let panels = self.panels.as_ref().ok_or("missing panels")?;
        if !self.panels_ready_for_controls(panels)? {
            return Ok(
                json!({"ready":false,"visible":self.editor_panels_visible(),"nodes":[],"total":0}),
            );
        }
        let targets = self.controls()?;
        let mut data = if surface == Surface::Labels {
            panels.labels.borrow().report(panels, query)?
        } else {
            page(
                targets
                    .iter()
                    .filter(|c| query.accepts(&c.id))
                    .map(|c| c.json(self, panels, scale)),
                query,
            )?
        };
        let hit = query.point.and_then(|point| panels.target_at(point));
        data["hitId"] = json!(hit_id(&targets, hit.map(|h| h.id)));
        data["focusedId"] = json!(hit_id(&targets, panels.focus.focused()));
        data["hoveredId"] = json!(hit_id(&targets, panels.hovered()));
        data["canvas"] = json!(panels.ui_canvas.map(|c| json!({
            "rect":c.rect,"canMove":c.free,"canResize":c.handle,"moving":c.moving,
        })));
        data["ready"] = json!(true);
        data["visible"] = json!(true);
        data["coordinates"] = json!("window_points_xywh");
        Ok(data)
    }

    pub(crate) fn inspect_editor_ui(&self, surface: Surface, query: &Query) -> ResultOf<Value> {
        query.validate()?;
        let (size, scale) = self.ui_view()?;
        let hud = self.window_hud_area();
        let mut data = match surface {
            Surface::Panels | Surface::Labels => self.describe_panel(surface, query, scale)?,
            Surface::Game => {
                let visible = self.designing_ui() || self.play.playing.is_some();
                if !visible || !self.ui_live.ready() || self.ui_live.focus_snapshot().is_none() {
                    json!({"visible":visible,"ready":false,"nodes":[],"total":0})
                } else {
                    let layout = Layout::presented(self)?;
                    let mut value = layout.inspect(
                        query,
                        &self.authoring.authoring_project,
                        self.ui_live.presented_text(),
                    )?;
                    value["visible"] = json!(true);
                    value["ready"] = json!(true);
                    value
                }
            }
            Surface::Performance => {
                json!({"ready":true, "profiler": self.capture_profiler_snapshot(),
                "frameAttribution":self.frame_attribution.snapshot()})
            }
        };
        let meta = json!({
            "source":"editor", "surface":surface, "revision":self.interaction_revision()?,
            "frames":self.frames,"playing":self.play.playing.is_some(),"paused":self.play_paused,
            "simulationTicks":self.play.simulation_ticks,"editorMode":controls::mode(self.inspector),
            "selectedId":self.object_ids.get(self.inspected_index()),"draft":self.ui_draft(),
            "scenePath":self.authoring.scene_path,"activeScenePath":self.active_play_scene.as_ref().map(voxy_assets::SourcePath::as_str),
            "windowPx":size,"scale":scale,"hudPx":[hud.origin,hud.top,hud.size.x,hud.size.y],
        });
        data.as_object_mut()
            .ok_or("invalid editor metadata")?
            .extend(meta.as_object().unwrap().clone());
        Ok(data)
    }
}

impl App {
    fn press_control(&mut self, id: &str) -> ResultOf<()> {
        let panels = self.panels.as_ref().ok_or("missing panels")?;
        if !self.panels_ready_for_controls(panels)? {
            return Err("Panel layout is not current".into());
        }
        let targets = self.controls()?;
        let control = targets
            .iter()
            .find(|c| c.id == id)
            .ok_or("Control not in presented panel")?;
        if !control.scripted || !control.region.enabled {
            return Err("Control not available for automation".into());
        }
        let point = control.free.point.ok_or("Control is covered")?;
        if panels.target_at(point) != Some(control.region) {
            return Err("Control is no longer reachable".into());
        }
        let hit = self.panel_target(point.into())?;
        let mapped_slider = matches!(
            (control.action, hit),
            (
                crate::panels::Action::LightingColorSlider(channel),
                Some(crate::panels::Action::LightingColorDrag(target, _))
            ) if channel == target
        );
        if hit != Some(control.action) && !mapped_slider {
            return Err("Control has changed".into());
        }
        self.panel_action(control.action)
    }

    fn drag_control(&mut self, id: &str, from: [f32; 2], to: [f32; 2]) -> ResultOf<()> {
        if !self.designing_ui() || self.ui_drag.is_some() || self.field.is_some() {
            return Err("Open the UI editor and finish the active edit first".into());
        }
        let _layout = Layout::presented(self)?;
        let (size, scale) = self.ui_view()?;
        let viewport = glam::Vec2::from_array(size.map(|n| n as f32));
        let from = glam::Vec2::from_array(from) * scale;
        let to = glam::Vec2::from_array(to) * scale;
        if !to.is_finite() {
            return Err("Invalid drag destination".into());
        }
        let (i, _) = self
            .ui_canvas_hit(from, viewport)
            .ok_or("No UI element at the drag origin")?;
        if self.object_ids[i].0 != id || self.scene.parent(self.instances[i])?.is_some() {
            return Err(
                "Drag must start on the specified top-level element or its resize handle".into(),
            );
        }
        self.press_ui_canvas(from, viewport)?;
        self.preview_ui_drag(to);
        self.finish_ui_drag(true)
    }

    fn click_game_control(
        &mut self,
        id: &str,
        expected_layout: &str,
        point: Option<[f32; 2]>,
    ) -> ResultOf<()> {
        if self.play.playing.is_none()
            || self.play_paused
            || self.game_ui_drag
            || self.rebind.is_some()
        {
            return Err("Game UI input requires running Play without a modal or drag".into());
        }
        let p = Layout::presented(self)?.click_point(id, expected_layout, point)?;
        let hud = self.window_hud_area();
        let cursor = glam::Vec2::new(p[0] + hud.origin, p[1] + hud.top);
        let (size, scale) = self.ui_view()?;
        let viewport = glam::Vec2::from_array(size.map(|n| n as f32));
        if self.editor_panels_visible()
            && self
                .panels
                .as_ref()
                .is_some_and(|panels| panels.target_at((cursor / scale).to_array()).is_some())
        {
            return Err("Pointer intercepted by editor panels".into());
        }
        self.game_ui_pointer(cursor, viewport, true)?;
        self.game_ui_pointer(cursor, viewport, false)
    }

    pub(crate) fn act_editor_ui(
        &mut self,
        expected: &str,
        operation: Operation,
    ) -> ResultOf<Value> {
        if self.interaction_revision()? != expected {
            return Err("Stale editor revision. Inspect again before modifying UI.".into());
        }
        if self.editor_file_status().is_some()
            || self.ui_drag.is_some()
            || self.drag.is_some()
            || self.camera_drag.is_some()
            || !self.modifiers.is_empty()
        {
            return Err("Finish the current gesture, modifier or file operation first".into());
        }
        match operation {
            Operation::Press { id } => self.press_control(&id)?,
            Operation::ReplaceDraft { text } => self.replace_ui_draft(&text)?,
            Operation::CommitDraft | Operation::CancelDraft => {
                if self.ui_caret().is_none() {
                    return Err("No active UI draft".into());
                }
                let key = if matches!(operation, Operation::CommitDraft) {
                    winit::keyboard::KeyCode::Enter
                } else {
                    winit::keyboard::KeyCode::Escape
                };
                self.ui_field_key(key, None)?;
            }
            Operation::Drag { node_id, from, to } => self.drag_control(&node_id, from, to)?,
            Operation::GameClick {
                node_id,
                expected_layout_id,
                point,
            } => self.click_game_control(&node_id, &expected_layout_id, point)?,
        }
        self.live_bridge.ui_serial = self.live_bridge.ui_serial.wrapping_add(1);
        self.panel_cache = None;
        if let Some(window) = &self.window {
            window.request_redraw();
        }
        Ok(
            json!({"applied":true,"frames":self.frames,"playing":self.play.playing.is_some(),
            "selectedId":self.object_ids.get(self.inspected_index()),"draft":self.ui_draft()}),
        )
    }
}
