//! Live editor window status receipt and on-demand framebuffer PNG capture bridge.

use crate::App;
use image::ImageEncoder as _;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub(crate) const MAX_STATUS_BYTES: usize = 512 * 1024;
// Captures are clamped to 2048² RGBA. Include overhead for incompressible PNG.
pub(crate) const MAX_CAPTURE_BYTES: usize = 17 * 1024 * 1024;
const STATUS_INTERVAL: Duration = Duration::from_millis(250);
const STALE_AFTER_SECS: f64 = 3.0;

#[derive(Debug, Default)]
pub(crate) struct LiveBridge {
    last_status_at: Option<Instant>,
    status_path: Option<PathBuf>,
    pub(crate) ui_serial: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveEditorStatus {
    pub version: u32,
    pub pid: u32,
    pub updated_at_unix_seconds: f64,
    pub frames: u64,
    pub playing: bool,
    #[serde(default)]
    pub play_paused: bool,
    #[serde(default)]
    pub selected_translation: Option<[f32; 3]>,
    pub simulation_ticks: u64,
    pub viewport_size: [u32; 2],
    pub color_format: String,
    pub project_path: Option<String>,
    pub scene_path: Option<String>,
    pub selected_object_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inspected_object_id: Option<String>,
    #[serde(default)]
    pub game_ui_ready: bool,
    #[serde(default)]
    pub editing_ui: bool,
    #[serde(default)]
    pub ui_dragging: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_selection_rect: Option<[f32; 4]>,
    #[serde(default)]
    pub game_tooltip_visible: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation_graph: Option<serde_json::Value>,
    #[serde(default)]
    pub selected_object_ids: Vec<String>,
    #[serde(default)]
    pub gizmo_mode: crate::gizmo::GizmoMode,
    #[serde(default)]
    pub gizmo_snap: crate::gizmo::GizmoSnapConfig,
    #[serde(default)]
    pub split_view: bool,
    #[serde(default)]
    pub panels_visible: bool,
    #[serde(default)]
    pub panels_ready: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fog_preview_issue: Option<String>,
    #[serde(default)]
    pub grid_visible: bool,
    #[serde(default)]
    pub object_count: usize,
    pub camera: crate::EditorCamera,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame_attribution: Option<crate::FrameDomainAttribution>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profiler: Option<crate::ProfilerSnapshot>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum LiveCommandPayload {
    UiInspect {
        surface: crate::ui_probe::Surface,
        query: crate::ui_probe::Query,
    },
    UiAction {
        expected_revision: String,
        operation: crate::ui_probe::Operation,
    },
    Select {
        object_ids: Vec<String>,
    },
    FocusBounds,
    SetCamera {
        camera: crate::EditorCamera,
    },
    SetGizmo {
        #[serde(default)]
        mode: Option<crate::gizmo::GizmoMode>,
        #[serde(default)]
        snap_enabled: Option<bool>,
        #[serde(default)]
        translation_step: Option<f32>,
        #[serde(default)]
        angle_step_degrees: Option<f32>,
        #[serde(default)]
        scale_step: Option<f32>,
    },
    SetSplitView {
        enabled: bool,
    },
    ReloadScene {
        #[serde(default)]
        scene_path: Option<String>,
    },
    SaveScene,
    ApplyPrefab,
    ToggleProfiler,
    Undo,
    Redo,
    SetPlay {
        playing: bool,
    },
    SetPlayPaused {
        paused: bool,
    },
    StepPlay {
        #[serde(default)]
        expected_tick: Option<u64>,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveCommandRequest {
    pub request_id: String,
    pub command: LiveCommandPayload,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveCommandReply {
    pub request_id: String,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
    pub frames: u64,
    pub playing: bool,
    pub simulation_ticks: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureRequest {
    pub request_id: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

impl CaptureRequest {
    /// Explicit pairs may change the composition. Otherwise fit the viewport
    /// into the capture bounds with one scale for both axes, including Retina.
    fn dimensions(&self, viewport: [u32; 2]) -> [u32; 2] {
        let [w, h] = viewport.map(|n| f64::from(n.max(1)));
        let requested = match (self.width, self.height) {
            (Some(x), Some(y)) => return [x, y].map(|n| n.clamp(64, 2048)),
            (Some(x), None) => f64::from(x) / w,
            (None, Some(y)) => f64::from(y) / h,
            (None, None) => 1.,
        };
        // Extreme aspect ratios cannot satisfy both limits at once.
        let scale = requested.max(64. / w.min(h)).min(2048. / w.max(h));
        [w, h].map(|n| (n * scale).round().clamp(64., 2048.) as u32)
    }
}

#[test]
fn capture_keeps_the_viewport_aspect_unless_explicitly_overridden() {
    let mut request = CaptureRequest {
        request_id: "test".into(),
        width: None,
        height: None,
    };
    for (viewport, expected) in [
        ([2560, 1600], [2048, 1280]),
        ([1600, 2560], [1280, 2048]),
        ([1920, 1080], [1920, 1080]),
        ([17, 34], [64, 128]),
        ([0, 0], [64, 64]),
        ([u32::MAX, 1], [2048, 64]),
    ] {
        assert_eq!(request.dimensions(viewport), expected);
    }
    request.width = Some(512);
    assert_eq!(request.dimensions([2560, 1600]), [512, 320]);
    request.height = Some(512);
    assert_eq!(request.dimensions([2560, 1600]), [512, 512]);
    request.width = None;
    assert_eq!(request.dimensions([2560, 1600]), [819, 512]);
    assert_eq!(request.dimensions([16, 1]), [2048, 128]);
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureReceipt {
    pub request_id: String,
    pub capture: String,
    pub width: u32,
    pub height: u32,
    pub blake3: String,
    pub frames: u64,
    pub simulation_ticks: u64,
    pub png_path: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub(crate) enum CaptureReply {
    Frame(CaptureReceipt),
    Failure {
        #[serde(rename = "requestId")]
        request_id: String,
        error: String,
    },
}

impl CaptureReply {
    pub(crate) fn into_frame(self, id: &str) -> Result<CaptureReceipt, String> {
        match self {
            Self::Frame(r) if r.request_id == id => Ok(r),
            Self::Failure { request_id, error } if request_id == id => Err(error),
            _ => Err("live editor returned the wrong request ID".into()),
        }
    }
}

#[must_use]
pub fn live_dir_for_project(project_root: Option<&Path>) -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("VOXY_EDITOR_LIVE_DIR") {
        let path = PathBuf::from(dir);
        if !path.as_os_str().is_empty() {
            return Some(path);
        }
    }
    project_root.map(|root| root.join(".voxy-editor-live"))
}

pub fn valid_request_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub fn read_status(dir: &Path) -> Option<(LiveEditorStatus, bool)> {
    let bytes = crate::mcp::state::read_bounded(&dir.join("status.json"), MAX_STATUS_BYTES).ok()?;
    let status: LiveEditorStatus = serde_json::from_slice(&bytes).ok()?;
    let now = unix_seconds();
    let fresh = now >= status.updated_at_unix_seconds
        && (now - status.updated_at_unix_seconds) <= STALE_AFTER_SECS;
    Some((status, fresh))
}

impl LiveBridge {
    pub(crate) fn cleanup(&mut self) {
        if let Some(path) = self.status_path.take() {
            let _ = fs::remove_file(path);
        }
    }
}

impl App {
    pub(crate) fn poll_live_bridge(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.window.is_none() {
            return Ok(());
        }
        let project_root = self
            .build
            .project
            .is_some()
            .then(|| self.authoring.authoring_project.root().to_path_buf());
        let Some(dir) = live_dir_for_project(project_root.as_deref()) else {
            return Ok(());
        };
        let due = self
            .live_bridge
            .last_status_at
            .is_none_or(|t| t.elapsed() >= STATUS_INTERVAL);
        if due {
            self.write_live_status(&dir)?;
            self.live_bridge.last_status_at = Some(Instant::now());
        }
        let handled_cmd = self.service_live_command_requests(&dir)?;
        if handled_cmd {
            self.write_live_status(&dir)?;
            self.live_bridge.last_status_at = Some(Instant::now());
        }
        self.service_live_capture_requests(&dir)?;
        Ok(())
    }

    fn write_live_status(&mut self, dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
        let Some(graphics) = &self.graphics else {
            return Ok(());
        };
        let (viewport_size, color_format) = match (&self.window, &graphics.host) {
            (Some(win), Some(host)) => {
                let s = win.inner_size();
                (
                    [s.width.max(1), s.height.max(1)],
                    format!("{:?}", host.color_format()),
                )
            }
            _ => return Ok(()),
        };
        fs::create_dir_all(dir)?;
        let selected_object_id = self.instances.get(self.selected).and_then(|node| {
            self.instances
                .iter()
                .position(|n| n == node)
                .and_then(|idx| self.object_ids.get(idx))
                .map(|id| id.0.clone())
        });
        let selected_object_ids: Vec<String> = self
            .selected_indices()
            .into_iter()
            .filter_map(|idx| self.object_ids.get(idx).map(|id| id.0.clone()))
            .collect();
        let status = LiveEditorStatus {
            version: 1,
            pid: std::process::id(),
            updated_at_unix_seconds: unix_seconds(),
            frames: self.frames,
            playing: self.play.playing.is_some(),
            play_paused: self.play_paused,
            selected_translation: self.selected_translation(),
            inspected_object_id: self
                .object_ids
                .get(self.inspected_index())
                .map(|id| id.0.clone()),
            editing_ui: self.designing_ui(),
            ui_dragging: self.ui_drag.is_some(),
            ui_selection_rect: self
                .panels
                .as_ref()
                .and_then(|panels| panels.ui_canvas.map(|canvas| canvas.rect)),
            game_ui_ready: self.ui_live.ready()
                && self
                    .ui_live
                    .focus_snapshot()
                    .is_some_and(|view| view.viewport == self.window_hud_area().size.to_array()),
            game_tooltip_visible: !graphics.ui_tooltip.is_empty(),
            simulation_ticks: self.play.simulation_ticks,
            viewport_size,
            color_format,
            project_path: self
                .build
                .project
                .as_ref()
                .map(|(p, _)| p.display().to_string()),
            scene_path: self
                .authoring
                .scene_path
                .as_ref()
                .map(|p| p.display().to_string()),
            selected_object_id,
            animation_graph: self.animation_graph_status(),
            selected_object_ids,
            gizmo_mode: self.gizmo_mode,
            gizmo_snap: self.gizmo_snap,
            split_view: self.split_views(),
            panels_visible: self.editor_panels_visible(),
            panels_ready: self
                .panels
                .as_ref()
                .is_some_and(crate::panels::Panels::input_ready),
            fog_preview_issue: self.fog_issue().map(str::to_owned),
            grid_visible: self.graphics.as_ref().is_some_and(|g| !g.grids.is_empty()),
            object_count: self.instances.len(),
            camera: self.camera.clone(),
            frame_attribution: Some(self.frame_attribution.snapshot()),
            profiler: Some(self.capture_profiler_snapshot()),
        };
        let status_path = dir.join("status.json");
        let encoded = serde_json::to_vec(&status)?;
        voxy_assets::save_atomic_file(&status_path, &encoded, MAX_STATUS_BYTES)
            .map_err(|e| format!("save live status: {e}"))?;
        self.live_bridge.status_path = Some(status_path);
        Ok(())
    }

    fn service_live_command_requests(
        &mut self,
        dir: &Path,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        let cmd_dir = dir.join("commands");
        let Ok(entries) = fs::read_dir(&cmd_dir) else {
            return Ok(false);
        };
        let mut paths: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
            .collect();
        paths.sort();
        let rep_dir = dir.join("replies");
        let mut any = false;
        for path in paths.into_iter().take(8) {
            let Ok(raw) = crate::mcp::state::read_bounded(&path, MAX_STATUS_BYTES) else {
                let _ = fs::remove_file(&path);
                continue;
            };
            // Another project window may already have claimed this request.
            if fs::remove_file(&path).is_err() {
                continue;
            }
            let Ok(req) = serde_json::from_slice::<LiveCommandRequest>(&raw) else {
                continue;
            };
            if !valid_request_id(&req.request_id) {
                continue;
            }
            any = true;
            fs::create_dir_all(&rep_dir)?;
            let outcome = self.execute_live_command(req.command);
            let reply = match outcome {
                Ok(data) => LiveCommandReply {
                    request_id: req.request_id.clone(),
                    ok: true,
                    error: None,
                    data: Some(data),
                    frames: self.frames,
                    playing: self.play.playing.is_some(),
                    simulation_ticks: self.play.simulation_ticks,
                },
                Err(err) => LiveCommandReply {
                    request_id: req.request_id.clone(),
                    ok: false,
                    error: Some(err.to_string()),
                    data: None,
                    frames: self.frames,
                    playing: self.play.playing.is_some(),
                    simulation_ticks: self.play.simulation_ticks,
                },
            };
            let rep_path = rep_dir.join(format!("{}.reply.json", req.request_id));
            if let Ok(bytes) = serde_json::to_vec(&reply) {
                let _ = voxy_assets::save_atomic_file(&rep_path, &bytes, MAX_STATUS_BYTES);
            }
        }
        Ok(any)
    }

    fn execute_live_command(
        &mut self,
        cmd: LiveCommandPayload,
    ) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
        if matches!(
            &cmd,
            LiveCommandPayload::Select { .. }
                | LiveCommandPayload::ReloadScene { .. }
                | LiveCommandPayload::Undo
                | LiveCommandPayload::Redo
                | LiveCommandPayload::ApplyPrefab
                | LiveCommandPayload::ToggleProfiler
        ) && (self.field.is_some()
            || self.ui_drag.is_some()
            || self.model_relink_draft.is_some())
        {
            return Err("Finish or cancel the inspector edit before changing context".into());
        }
        match cmd {
            LiveCommandPayload::UiInspect { surface, query } => {
                self.inspect_editor_ui(surface, &query)
            }
            LiveCommandPayload::UiAction {
                expected_revision,
                operation,
            } => self.act_editor_ui(&expected_revision, operation),
            LiveCommandPayload::Select { object_ids } => self.live_cmd_select(object_ids),
            LiveCommandPayload::FocusBounds => {
                self.focus_selected_bounds()?;
                self.panel_cache = None;
                Ok(serde_json::json!({ "camera": self.camera }))
            }
            LiveCommandPayload::SetCamera { camera } => {
                if !camera.valid() {
                    return Err("invalid editor camera parameters".into());
                }
                self.camera = camera;
                self.panel_cache = None;
                Ok(serde_json::json!({ "camera": self.camera }))
            }
            LiveCommandPayload::SetGizmo {
                mode,
                snap_enabled,
                translation_step,
                angle_step_degrees,
                scale_step,
            } => Ok(self.live_cmd_set_gizmo(
                mode,
                snap_enabled,
                translation_step,
                angle_step_degrees,
                scale_step,
            )),
            LiveCommandPayload::SetSplitView { enabled } => self.live_cmd_set_split_view(enabled),
            LiveCommandPayload::ReloadScene { scene_path } => self.live_cmd_reload(scene_path),
            LiveCommandPayload::SaveScene => {
                if self.play.playing.is_some() {
                    return Err("stop Play before saving authoring scene".into());
                }
                self.finish_live_draft()?;
                self.save_authoring()?;
                Ok(serde_json::json!({
                    "saved": true,
                    "scenePath": self.authoring.scene_path.as_ref().map(|p| p.display().to_string()),
                }))
            }
            LiveCommandPayload::ApplyPrefab => {
                if self.play.playing.is_some() {
                    return Err("stop Play before applying prefab overrides".into());
                }
                self.apply_prefab()?;
                Ok(serde_json::json!({
                    "applied": true,
                    "objectCount": self.instances.len(),
                }))
            }
            LiveCommandPayload::ToggleProfiler => {
                self.toggle_profiler();
                Ok(serde_json::json!({
                    "profilerActive": self.inspector == crate::InspectorMode::Profiler,
                    "profiler": self.capture_profiler_snapshot(),
                }))
            }
            LiveCommandPayload::Undo => self.live_cmd_history(true),
            LiveCommandPayload::Redo => self.live_cmd_history(false),
            LiveCommandPayload::SetPlay { playing } => {
                if (self.play.playing.is_some()) != playing {
                    self.finish_live_draft()?;
                    self.toggle_play()?;
                }
                Ok(self.debug_status())
            }
            LiveCommandPayload::SetPlayPaused { paused } => {
                self.set_play_paused(paused)?;
                Ok(self.debug_status())
            }
            LiveCommandPayload::StepPlay { expected_tick } => {
                if expected_tick.is_some_and(|tick| tick != self.play.simulation_ticks) {
                    return Err("Play tick changed. Read the current state before stepping.".into());
                }
                self.step_paused_play()?;
                Ok(self.debug_status())
            }
        }
    }

    fn animation_graph_status(&self) -> Option<serde_json::Value> {
        let node = *self.instances.get(self.selected)?;
        let graph = self
            .scene
            .component::<crate::ModelAnimationGraph>(node)
            .ok()??;
        let status = graph.status();
        Some(serde_json::json!({
            "states": graph.document().states.len(),
            "transitions": graph.document().transitions.len(),
            "state": graph.state_name(),
            "weight": status.map(|s|s.weight),
            "target":graph.target(),
        }))
    }

    fn debug_status(&self) -> serde_json::Value {
        serde_json::json!({
            "playing": self.play.playing.is_some(),
            "playPaused": self.play_paused,
            "simulationTicks": self.play.simulation_ticks,
            "selectedObjectId": self.object_ids.get(self.selected).map(|id| &id.0),
            "selectedTranslation": self.selected_translation(),
            "animationGraph": self.animation_graph_status(),
        })
    }

    fn finish_live_draft(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.model_relink_draft.is_some() || self.ui_drag.is_some() {
            return Err("Finish or cancel the current edit first".into());
        }
        if self.field.is_some() {
            if !self.designing_ui() {
                return Err("Finish or cancel the inspector field first".into());
            }
            self.commit_ui_field()?;
            self.panel_cache = None;
        }
        Ok(())
    }

    fn live_cmd_select(
        &mut self,
        object_ids: Vec<String>,
    ) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
        if object_ids.is_empty() {
            self.extra_selected.clear();
        } else {
            let ids: Vec<voxy_scene::ObjectId> =
                object_ids.into_iter().map(voxy_scene::ObjectId).collect();
            self.select_object_ids(&ids);
        }
        self.panel_cache = None;
        self.update_edit_title();
        let selected: Vec<String> = self
            .selected_indices()
            .into_iter()
            .filter_map(|idx| self.object_ids.get(idx).map(|id| id.0.clone()))
            .collect();
        Ok(serde_json::json!({ "selectedObjectIds": selected }))
    }

    fn live_cmd_set_gizmo(
        &mut self,
        mode: Option<crate::gizmo::GizmoMode>,
        snap_enabled: Option<bool>,
        translation_step: Option<f32>,
        angle_step_degrees: Option<f32>,
        scale_step: Option<f32>,
    ) -> serde_json::Value {
        if let Some(m) = mode {
            self.gizmo_mode = m;
        }
        if let Some(en) = snap_enabled {
            self.gizmo_snap.enabled = en;
        }
        if let Some(step) = translation_step
            && step.is_finite()
            && (0.001..=100.0).contains(&step)
        {
            self.gizmo_snap.translation_step = step;
        }
        if let Some(deg) = angle_step_degrees
            && deg.is_finite()
            && (0.5..=180.0).contains(&deg)
        {
            self.gizmo_snap.angle_step_rad = deg.to_radians();
        }
        if let Some(step) = scale_step
            && step.is_finite()
            && (0.001..=100.0).contains(&step)
        {
            self.gizmo_snap.scale_step = step;
        }
        self.panel_cache = None;
        self.update_edit_title();
        serde_json::json!({
            "gizmoMode": self.gizmo_mode,
            "gizmoSnap": self.gizmo_snap,
        })
    }

    fn live_cmd_set_split_view(
        &mut self,
        enabled: bool,
    ) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
        if self.play.playing.is_some() {
            return Err("cannot toggle split view while Play is active".into());
        }
        if enabled && self.secondary_camera.is_none() {
            let mut other = self.camera.clone();
            other.legacy = false;
            other.perspective = !self.camera.perspective;
            self.secondary_camera = Some(other);
        } else if !enabled {
            self.secondary_camera = None;
            self.active_view = 0;
        }
        if let Some(graphics) = &mut self.graphics {
            graphics.lod_history.clear();
            graphics.whole_part_transforms.clear();
        }
        if let Some(panels) = &mut self.panels {
            panels.invalidate_presentation();
        }
        self.update_edit_title();
        Ok(serde_json::json!({ "splitView": self.split_views() }))
    }

    fn live_cmd_reload(
        &mut self,
        scene_path: Option<String>,
    ) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
        if self.play.playing.is_some() {
            return Err("stop Play before reloading authoring scene".into());
        }
        let previous = self.authoring.scene_path.clone();
        if let Some(rel) = scene_path {
            let root = self.authoring.authoring_project.root().to_path_buf();
            let resolved = crate::mcp::state::resolve_project_rel(&root, &rel, true)?;
            self.authoring.scene_path = Some(resolved);
        }
        if let Err(error) = self.load_authoring() {
            self.authoring.scene_path = previous;
            return Err(error);
        }
        Ok(serde_json::json!({
            "reloaded": true,
            "scenePath": self.authoring.scene_path.as_ref().map(|p| p.display().to_string()),
            "objectCount": self.instances.len(),
        }))
    }

    fn live_cmd_history(
        &mut self,
        undo: bool,
    ) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
        if self.play.playing.is_some() {
            let verb = if undo { "undo" } else { "redo" };
            return Err(format!("cannot {verb} authoring while Play is active").into());
        }
        let changed = self.authoring.step_history(undo)?;
        if changed {
            self.restore_authoring()?;
        }
        Ok(serde_json::json!({ "changed": changed, "objectCount": self.instances.len() }))
    }

    fn service_live_capture_requests(
        &mut self,
        dir: &Path,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let req_dir = dir.join("requests");
        let Ok(entries) = fs::read_dir(&req_dir) else {
            return Ok(());
        };
        let mut paths: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
            .collect();
        paths.sort();
        let cap_dir = dir.join("captures");
        for path in paths.into_iter().take(1) {
            let Ok(raw) = crate::mcp::state::read_bounded(&path, MAX_STATUS_BYTES) else {
                let _ = fs::remove_file(&path);
                continue;
            };
            // Another project window may already have claimed this request.
            if fs::remove_file(&path).is_err() {
                continue;
            }
            let Ok(req) = serde_json::from_slice::<CaptureRequest>(&raw) else {
                continue;
            };
            if !valid_request_id(&req.request_id) {
                continue;
            }
            fs::create_dir_all(&cap_dir)?;
            let png_path = cap_dir.join(format!("{}.png", req.request_id));
            let meta_path = cap_dir.join(format!("{}.meta.json", req.request_id));
            let capture = self
                .capture_live_png(&req, &cap_dir)
                .and_then(|(png, receipt)| {
                    voxy_assets::save_atomic_file(&png_path, &png, MAX_CAPTURE_BYTES)?;
                    Ok(receipt)
                });
            let reply = match capture {
                Ok(receipt) => CaptureReply::Frame(receipt),
                Err(error) => CaptureReply::Failure {
                    request_id: req.request_id,
                    error: error.to_string(),
                },
            };
            if let Ok(meta) = serde_json::to_vec(&reply) {
                let _ = voxy_assets::save_atomic_file(&meta_path, &meta, MAX_STATUS_BYTES);
            }
        }
        Ok(())
    }

    fn capture_live_png(
        &mut self,
        req: &CaptureRequest,
        cap_dir: &Path,
    ) -> Result<(Vec<u8>, CaptureReceipt), Box<dyn std::error::Error>> {
        let (device, queue, format, default_w, default_h, msaa4) = {
            let graphics = self.graphics.as_ref().ok_or("missing graphics")?;
            let host = graphics.host.as_ref().ok_or("missing host surface")?;
            let size = self.window.as_ref().ok_or("missing window")?.inner_size();
            (
                graphics.device.clone(),
                graphics.queue.clone(),
                host.color_format(),
                size.width.max(1),
                size.height.max(1),
                self.msaa4,
            )
        };
        let [width, height] = req.dimensions([default_w, default_h]);
        let samples = if msaa4 { 4 } else { 1 };
        let color = create_target_tex(
            &device,
            width,
            height,
            samples,
            format,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        let depth = create_target_tex(
            &device,
            width,
            height,
            samples,
            wgpu::TextureFormat::Depth32Float,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let resolve = msaa4.then(|| {
            create_target_tex(
                &device,
                width,
                height,
                1,
                format,
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            )
        });
        let overlay_depth = msaa4.then(|| {
            create_target_tex(
                &device,
                width,
                height,
                1,
                wgpu::TextureFormat::Depth32Float,
                wgpu::TextureUsages::RENDER_ATTACHMENT,
            )
        });
        let color_view = color.create_view(&Default::default());
        let depth_view = depth.create_view(&Default::default());
        let resolve_view = resolve.as_ref().map(|t| t.create_view(&Default::default()));
        let overlay_depth_view = overlay_depth
            .as_ref()
            .map(|t| t.create_view(&Default::default()));
        self.draw_frame(Some(voxy_render::SceneViewTargets {
            color: &color_view,
            depth: &depth_view,
            xray_depth: None,
            resolve: resolve_view.as_ref(),
            overlay_depth: overlay_depth_view.as_ref().unwrap_or(&depth_view),
        }))?;
        let read_tex = resolve.as_ref().unwrap_or(&color);
        let png = encode_texture_to_png(&device, &queue, read_tex, format, [width, height])?;
        let receipt = CaptureReceipt {
            request_id: req.request_id.clone(),
            capture: "live_window".to_owned(),
            width,
            height,
            blake3: blake3::hash(&png).to_hex().to_string(),
            frames: self.frames,
            simulation_ticks: self.play.simulation_ticks,
            png_path: cap_dir
                .join(format!("{}.png", req.request_id))
                .display()
                .to_string(),
        };
        Ok((png, receipt))
    }
}

pub(crate) fn create_target_tex(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    sample_count: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("voxy_editor live/offscreen capture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

pub(crate) fn encode_texture_to_png(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    format: wgpu::TextureFormat,
    size: [u32; 2],
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let [width, height] = size;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let unpadded = width * 4;
    let padded = unpadded.div_ceil(align) * align;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("voxy_editor png readback"),
        size: u64::from(padded) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(height),
            },
        },
        texture.size(),
    );
    queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    buffer.slice(..).map_async(wgpu::MapMode::Read, move |res| {
        let _ = tx.send(res);
    });
    device.poll(wgpu::PollType::wait_indefinitely())?;
    rx.recv()??;
    let view = buffer.slice(..).get_mapped_range()?;
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    let swap_rb = matches!(
        format,
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
    );
    for row in 0..height as usize {
        let start = row * padded as usize;
        let slice = &view[start..start + unpadded as usize];
        if swap_rb {
            for px in slice.chunks_exact(4) {
                rgba.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
            }
        } else {
            rgba.extend_from_slice(slice);
        }
    }
    drop(view);
    buffer.unmap();
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png).write_image(
        &rgba,
        width,
        height,
        image::ExtendedColorType::Rgba8,
    )?;
    Ok(png)
}

fn unix_seconds() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}
