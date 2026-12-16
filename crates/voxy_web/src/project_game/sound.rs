//! Mix exactly one stereo block per simulated tick. The browser owns playback.
//! Fixed 1/60 s steps feed elapsed-time Doppler (`synchronize_at`) and scene
//! audio extraction also applies authored voxel-cell occlusion when a voxel
//! world is present, matching editor/native/portable.
use super::error;
use voxy_assets::{AssetLocations, ResourcePackage};
use voxy_gameplay::{SceneAudioRuntime, SceneClips, extract_scene_audio, load_scene_clips};
use voxy_scene::SceneGraph;
use wasm_bindgen::JsValue;

const RATE: u32 = 48_000;
const FRAMES: usize = RATE as usize / 60;
/// Browser host advances simulation in fixed 1/60 s steps; `mix(steps)` therefore
/// carries `steps / 60` elapsed seconds into Doppler velocity derivation.
const STEPS_PER_SECOND: f64 = 60.0;

#[derive(Debug)]
pub(super) struct Sound {
    clock_started: bool,
    clips: SceneClips,
    runtime: SceneAudioRuntime,
    block: Vec<[f32; 2]>,
}
impl Sound {
    pub(super) fn new(
        package: &ResourcePackage,
        assets: &AssetLocations,
        graph: &SceneGraph,
    ) -> Result<Self, JsValue> {
        let clips = load_scene_clips(assets, graph, RATE, |id, limit| package.read(id, limit))
            .map_err(error)?;
        let mut sound = Self {
            clock_started: !clips.is_empty(),
            clips,
            runtime: SceneAudioRuntime::new(RATE, 128, 16).map_err(error)?,
            block: Vec::new(),
        };
        sound.mix(graph, 0)?;
        Ok(sound)
    }

    /// The outgoing scene mixed the transition tick. Move that pending
    /// buffer to the new owner before releasing the previous voices.
    pub(super) fn continue_from(&mut self, outgoing: &mut Self) {
        self.clock_started |= outgoing.clock_started;
        self.block = std::mem::take(&mut outgoing.block);
    }

    pub(super) fn mix(&mut self, graph: &SceneGraph, steps: u32) -> Result<(), JsValue> {
        if !self.clock_started {
            return Ok(());
        }
        let snapshot = extract_scene_audio(graph, 128).map_err(error)?;
        let resolve = |id: &str| {
            self.clips
                .get(id)
                .cloned()
                .ok_or_else(|| format!("missing audio clip {id}").into())
        };
        let synchronized = if steps == 0 {
            self.runtime.synchronize(&snapshot, resolve)
        } else {
            self.runtime
                .synchronize_at(&snapshot, f64::from(steps) / STEPS_PER_SECOND, resolve)
        };
        synchronized.map_err(error)?;
        if steps > 0 {
            self.block.resize(steps as usize * FRAMES, [0.; 2]);
            self.runtime.render(&mut self.block);
        }
        Ok(())
    }

    pub(super) fn take(&mut self) -> Option<js_sys::Float32Array> {
        if self.block.is_empty() {
            return None;
        }
        let out = js_sys::Float32Array::from(self.block.as_flattened());
        self.block.clear();
        Some(out)
    }
}
