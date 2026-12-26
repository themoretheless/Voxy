//! Available only in explicitly selected diagnostic packages.
use super::MobileGame;
use std::path::PathBuf;
use voxy_player::replay::{Observation, Replay};

pub(super) struct Probe {
    pub directory: PathBuf,
    pub tape: Option<Replay>,
    watch: Option<Replay>,
    pub samples: Vec<Observation>,
    pub on_resume: Option<Observation>,
    pub frames: u64,
    pub taps: u64,
    pub input_pending: bool,
    touches: std::collections::VecDeque<serde_json::Value>,
    pub starts: u64,
}

impl Probe {
    pub fn new(
        directory: PathBuf,
        tape: Option<Replay>,
        watch: Option<Replay>,
    ) -> Result<Self, String> {
        let watch = if tape.is_none() && watch.is_none() {
            Some(Replay::parse(
                br#"{"version":1,"ticks":1,"viewport":[960,540],"samples":[0],"watch":["hero"]}"#,
            )?)
        } else {
            watch
        };
        Ok(Self {
            watch,
            directory,
            tape,
            samples: Vec::new(),
            on_resume: None,
            frames: 0,
            taps: 0,
            input_pending: false,
            touches: Default::default(),
            starts: 0,
        })
    }

    // Keep a bounded history on the diagnostic build. This distinguishes
    // Android cancellation, a missed hit and an action rejected by the game.
    pub(super) fn touch(
        &mut self,
        id: u64,
        phase: winit::event::TouchPhase,
        relative: [f32; 2],
        ui: Option<u64>,
        actions: u64,
    ) {
        if matches!(
            phase,
            winit::event::TouchPhase::Ended | winit::event::TouchPhase::Cancelled
        ) {
            self.input_pending = true;
        }
        if phase == winit::event::TouchPhase::Started {
            self.taps += 1;
        }
        if self.touches.len() == 16 {
            self.touches.pop_front();
        }
        self.touches.push_back(serde_json::json!({
            "id":id, "phase":format!("{phase:?}"), "relative":relative,
            "capture":ui, "actions":actions, "frame":self.frames
        }));
    }

    // Take a snapshot without dispatching any actions from the descriptor.
    pub(super) fn observe(
        &self,
        runtime: &crate::runtime::StandaloneRuntime,
    ) -> Result<Option<Observation>, String> {
        self.watch
            .as_ref()
            .map(|watch| watch.sample(0, runtime))
            .transpose()
    }
}

impl MobileGame {
    pub(super) fn record(&self, event: &str) -> Result<(), String> {
        let Some(probe) = &self.probe else {
            return Ok(());
        };
        let runtime = &self.session.runtime;
        let snapshot = serde_json::json!({
            "event":event, "pid":std::process::id(),
            "tick":runtime.ticks, "scene":runtime.project.active_scene_path,
            "transitions":runtime.scene_transitions,
            "samples":probe.samples,"audio_samples":runtime.audio_samples,
            "restored":self.session.restored,"save_failed":self.session.save_failed,
            "observation":if self.error.is_some() { None } else { probe.observe(runtime)? },
            "on_resume":probe.on_resume, "failure":self.error,
            "touches":probe.taps,"starts":probe.starts,"frames":probe.frames,
            "hud":self.hud.map(|h| h.rect),
            "size":self.size,"focused":self.focused,"touch_history":probe.touches
        });
        let buf = serde_json::to_vec(&snapshot).map_err(|e| e.to_string())?;
        voxy_assets::save_atomic_file(
            &probe.directory.join("qa-state.json"),
            &buf,
            4 * 1024 * 1024,
        )
        .map_err(|e| e.to_string())
    }
}
