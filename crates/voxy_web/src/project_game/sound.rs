//! Mix exactly one stereo block per simulated tick. The browser owns playback.
//! Fixed 1/60 s steps feed elapsed-time Doppler (`synchronize_at`) and scene
//! audio extraction also applies authored voxel-cell occlusion when a voxel
//! world is present, matching editor/native/portable.
use super::error;
use voxy_assets::{AssetLocations, ResourcePackage};
use voxy_gameplay::{
    AudioListener, AudioSource, SceneAudioRuntime, SceneClips, extract_scene_audio,
    load_scene_clips,
};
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
    samples: u64,
    energy: f64,
    peak: f32,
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
            // Procedural provider sources have no imported clip but still need
            // the audio clock and mixer synchronization to run.
            clock_started: !clips.is_empty() || graph.components::<AudioSource>().next().is_some(),
            clips,
            runtime: SceneAudioRuntime::new(RATE, 128, 16).map_err(error)?,
            block: Vec::new(),
            samples: 0,
            energy: 0.0,
            peak: 0.0,
        };
        sound.mix(graph, 0)?;
        Ok(sound)
    }

    /// The outgoing scene mixed the transition tick. Move that pending
    /// buffer to the new owner before releasing the previous voices.
    pub(super) fn continue_from(&mut self, outgoing: &mut Self) {
        self.clock_started |= outgoing.clock_started;
        self.block = std::mem::take(&mut outgoing.block);
        self.samples = outgoing.samples;
        self.energy = outgoing.energy;
        self.peak = outgoing.peak;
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
            for frame in &self.block {
                let left = f64::from(frame[0]);
                let right = f64::from(frame[1]);
                self.energy += left * left + right * right;
                self.peak = self.peak.max(frame[0].abs()).max(frame[1].abs());
            }
            self.samples = self.samples.saturating_add((self.block.len() * 2) as u64);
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

    /// Serializes observable host audio state for browser E2E and diagnostics:
    /// accumulated RMS/peak/sample count, the selected reverb zone, listener
    /// position and per-source Doppler/effective pitch, occlusion, low-pass,
    /// pinna cutoff and ITD/head-shadow state.
    pub(super) fn status(&self, graph: &SceneGraph) -> Result<String, JsValue> {
        let listener_position = graph
            .components::<AudioListener>()
            .next()
            .and_then(|(owner, _)| graph.local(owner).ok())
            .map(|local| local.translation.to_array());
        let mut sources = Vec::new();
        for (owner, descriptor) in graph.components::<AudioSource>() {
            let position = graph
                .local(owner)
                .ok()
                .map(|local| local.translation.to_array());
            let cue = self.runtime.source_pinna_cue(owner);
            sources.push(serde_json::json!({
                "asset": descriptor.asset,
                "spatial": descriptor.spatial,
                "position": position,
                "time": self.runtime.source_time(owner),
                "basePitch": self.runtime.source_base_pitch(owner),
                "dopplerPitch": self.runtime.source_doppler_pitch(owner),
                "pitch": self.runtime.source_pitch(owner),
                "occlusionGain": self.runtime.source_occlusion(owner),
                "lowpassHz": self.runtime.source_lowpass(owner),
                "pinnaCutoffHz": cue.map(|cue| cue.cutoff_hz),
                "pinnaNotchDepth": cue.map_or(0.0, |cue| cue.notch_depth),
                "pinnaElevationItd": cue.map_or(0.0, |cue| cue.elevation_itd_seconds),
                "pinnaElevationIld": cue.map_or(0.0, |cue| cue.elevation_ild_db),
                "itd": self.runtime.source_itd(owner),
                "headShadow": self.runtime.source_head_shadow(owner),
                "reverbSend": self.runtime.source_reverb_send(owner),
            }));
        }
        let reverb = self.runtime.reverb().map(|settings| {
            serde_json::json!({
                "rt60Seconds": settings.rt60_seconds,
                "wet": settings.wet,
                "damping": settings.damping,
                "preDelay": settings.pre_delay,
            })
        });
        let rms = if self.samples == 0 {
            0.0
        } else {
            (self.energy / self.samples as f64).sqrt()
        };
        serde_json::to_string(&serde_json::json!({
            "clockStarted": self.clock_started,
            "samples": self.samples,
            "rms": rms,
            "peak": self.peak,
            "reverb": reverb,
            "reverbWet": self.runtime.reverb().map_or(0.0, |settings| settings.wet),
            "listenerPosition": listener_position,
            "sources": sources,
        }))
        .map_err(error)
    }
}
