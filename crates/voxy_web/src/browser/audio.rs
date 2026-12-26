//! Terrain-world audio host for the browser voxel demo.
//!
//! `WebEngine` owns a `voxy_world::World` (27 generated terrain chunks). This
//! module derives a synthetic listener + spatial-source scene, follows the
//! gameplay character, extracts audio through
//! [`extract_scene_audio_with_voxel_world_cached`] against that real terrain
//! world (with a bounded revision-keyed DDA cache), renders fixed 1/60 s blocks
//! and exposes PCM + JSON status to `web/index.html` and the headless E2E.
use super::{WebEngine, error};
use voxy_assets::{AssetId, AssetLocations, SourcePath};
use voxy_gameplay::{
    AudioListener, AudioSource, ExternalVoxelOcclusionCache, SceneAudioRuntime, SceneClips,
    extract_scene_audio, extract_scene_audio_with_voxel_world_cached, load_scene_clips,
    voxel_world_occlusion_gain,
};
use voxy_scene::{NodeId, SceneGraph, Transform};
use wasm_bindgen::JsValue;

const RATE: u32 = 48_000;
const FRAMES: usize = RATE as usize / 60;
const STEPS_PER_SECOND: f64 = 60.0;
const ASSET: &str = "terrain-tone";
const TONE_SECONDS: usize = 1;

/// Relative listener offsets for the three demo sources. The vertical pair is
/// guaranteed to cross (or clear) the terrain surface beneath the listener; the
/// rear-right-above source exercises the full front/back + elevation cue set.
const ROLES: [(&str, [f32; 3], f32); 3] = [
    ("clear-above", [0.0, 10.0, 0.0], 0.5),
    ("occluded-below", [0.0, -3.0, 0.0], 0.8),
    ("rear-right-above", [4.0, 4.0, 6.0], 0.3),
];

fn terrain_tone_wav() -> Vec<u8> {
    let rates = RATE as usize;
    let frames = rates * TONE_SECONDS;
    let mut wav = Vec::with_capacity(44 + frames * 2);
    let data_size = (frames * 2) as u32;
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_size).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes());
    wav.extend_from_slice(&RATE.to_le_bytes());
    wav.extend_from_slice(&(RATE * 2).to_le_bytes());
    wav.extend_from_slice(&2_u16.to_le_bytes());
    wav.extend_from_slice(&16_u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_size.to_le_bytes());
    for index in 0..frames {
        let sample = ((index as f64 * std::f64::consts::TAU * 440.0 / f64::from(RATE)).sin()
            * 0.35
            * 32767.0)
            .round() as i16;
        wav.extend_from_slice(&sample.to_le_bytes());
    }
    wav
}

/// Converts the demo's local render coordinates to world voxel coordinates.
/// `voxel_character_position()` maps the world anchor `[16,10,16]` to local
/// origin with a 16 m scale, so the inverse is exact for the audio listener.
fn local_to_world(local: [f32; 3]) -> [f32; 3] {
    [
        local[0] * 16.0 + 16.0,
        local[1] * 16.0 + 10.0,
        local[2] * 16.0 + 16.0,
    ]
}

fn world_to_local(world: [f32; 3]) -> [f32; 3] {
    [
        (world[0] - 16.0) / 16.0,
        (world[1] - 10.0) / 16.0,
        (world[2] - 16.0) / 16.0,
    ]
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// Terrain audio runtime owned by the voxel demo.
#[derive(Debug)]
pub(crate) struct VoxelAudio {
    scene: SceneGraph,
    listener: NodeId,
    roles: Vec<(&'static str, NodeId, [f32; 3])>,
    source_positions: Vec<[f32; 3]>,
    clips: SceneClips,
    runtime: SceneAudioRuntime,
    cache: ExternalVoxelOcclusionCache,
    block: Vec<[f32; 2]>,
    listener_local: [f32; 3],
    listener_world: [f32; 3],
    revision: u64,
    steps: u64,
    samples: u64,
    energy: f64,
    peak: f32,
    baselined: bool,
}

impl VoxelAudio {
    fn new() -> Result<Self, JsValue> {
        let mut scene = SceneGraph::new(4);
        let listener = scene.spawn(None, Transform::default()).map_err(error)?;
        scene
            .insert_component(listener, AudioListener::default())
            .map_err(error)?;
        let mut roles = Vec::with_capacity(ROLES.len());
        for &(role, offset, gain) in &ROLES {
            let owner = scene
                .spawn(
                    None,
                    Transform {
                        translation: glam::Vec3::from_array(offset),
                        ..Transform::default()
                    },
                )
                .map_err(error)?;
            scene
                .insert_component(
                    owner,
                    AudioSource {
                        asset: ASSET.into(),
                        import_settings: None,
                        bus: 0,
                        gain,
                        looping: true,
                        spatial: true,
                        near: 1.0,
                        far: 80.0,
                        reverb_send: 1.0,
                        ..Default::default()
                    },
                )
                .map_err(error)?;
            roles.push((role, owner, offset));
        }
        let mut assets = AssetLocations::new(1, 128);
        assets
            .bind(
                AssetId(ASSET.into()),
                SourcePath::new(format!("{ASSET}.wav")).map_err(error)?,
            )
            .map_err(error)?;
        let wav = terrain_tone_wav();
        let clips = load_scene_clips(&assets, &scene, RATE, |_, limit| {
            if wav.len() > limit {
                Err("terrain tone exceeds audio input budget".into())
            } else {
                Ok(wav.clone())
            }
        })
        .map_err(error)?;
        let runtime = SceneAudioRuntime::new(RATE, 128, 16).map_err(error)?;
        let source_positions = roles.iter().map(|(_, _, offset)| *offset).collect();
        Ok(Self {
            scene,
            listener,
            roles,
            source_positions,
            clips,
            runtime,
            cache: ExternalVoxelOcclusionCache::new(),
            block: Vec::new(),
            listener_local: [0.0; 3],
            listener_world: local_to_world([0.0; 3]),
            revision: 0,
            steps: 0,
            samples: 0,
            energy: 0.0,
            peak: 0.0,
            baselined: false,
        })
    }

    fn baselined(&self) -> bool {
        self.baselined
    }

    fn steps(&self) -> u64 {
        self.steps
    }

    fn step(
        &mut self,
        world: &voxy_world::World,
        listener_local: [f32; 3],
        revision: u64,
        steps: u32,
    ) -> Result<(), JsValue> {
        if steps > 8 {
            return Err(error("voxel audio step exceeds 8 fixed ticks"));
        }
        if listener_local.iter().any(|value| !value.is_finite()) {
            return Err(error("invalid terrain audio listener position"));
        }
        self.listener_local = listener_local;
        self.listener_world = local_to_world(listener_local);
        self.revision = revision;
        self.scene
            .set_local(
                self.listener,
                Transform {
                    translation: glam::Vec3::from_array(self.listener_world),
                    ..Transform::default()
                },
            )
            .map_err(error)?;
        for (index, (_, owner, offset)) in self.roles.iter().enumerate() {
            let position = add(self.listener_world, *offset);
            self.source_positions[index] = position;
            self.scene
                .set_local(
                    *owner,
                    Transform {
                        translation: glam::Vec3::from_array(position),
                        ..Transform::default()
                    },
                )
                .map_err(error)?;
        }
        let snapshot = extract_scene_audio_with_voxel_world_cached(
            &self.scene,
            self.roles.len(),
            world,
            revision,
            &mut self.cache,
        )
        .map_err(error)?;
        let resolve = |id: &str| {
            self.clips
                .get(id)
                .cloned()
                .ok_or_else(|| format!("missing terrain audio clip {id}").into())
        };
        if steps == 0 {
            self.runtime
                .synchronize(&snapshot, resolve)
                .map_err(error)?;
        } else {
            self.runtime
                .synchronize_at(&snapshot, f64::from(steps) / STEPS_PER_SECOND, resolve)
                .map_err(error)?;
            self.block.resize(steps as usize * FRAMES, [0.0; 2]);
            self.runtime.render(&mut self.block);
            for frame in &self.block {
                let left = f64::from(frame[0]);
                let right = f64::from(frame[1]);
                self.energy += left * left + right * right;
                self.peak = self.peak.max(frame[0].abs()).max(frame[1].abs());
            }
            self.samples = self.samples.saturating_add((self.block.len() * 2) as u64);
            self.steps = self.steps.saturating_add(u64::from(steps));
        }
        self.baselined = true;
        Ok(())
    }

    fn take(&mut self) -> Option<js_sys::Float32Array> {
        if self.block.is_empty() {
            return None;
        }
        let out = js_sys::Float32Array::from(self.block.as_flattened());
        self.block.clear();
        Some(out)
    }

    fn status(
        &self,
        world: &voxy_world::World,
        listener_local: [f32; 3],
    ) -> Result<String, JsValue> {
        let static_snapshot = extract_scene_audio(&self.scene, self.roles.len()).map_err(error)?;
        let mut sources = Vec::with_capacity(self.roles.len());
        for (index, (role, owner, _offset)) in self.roles.iter().enumerate() {
            let position = self.source_positions[index];
            let static_gain = static_snapshot
                .sources
                .iter()
                .find(|source| source.owner == *owner)
                .map_or(1.0, |source| source.occlusion_gain);
            let voxel_gain = voxel_world_occlusion_gain(world, self.listener_world, position);
            let cue = self.runtime.source_pinna_cue(*owner);
            sources.push(serde_json::json!({
                "role": role,
                "position": position,
                "occlusionGain": self.runtime.source_occlusion(*owner),
                "staticGain": static_gain,
                "voxelGain": voxel_gain,
                "lowpassHz": self.runtime.source_lowpass(*owner),
                "pinnaCutoffHz": cue.map(|cue| cue.cutoff_hz),
                "pinnaNotchDepth": cue.map_or(0.0, |cue| cue.notch_depth),
                "pinnaElevationItd": cue.map_or(0.0, |cue| cue.elevation_itd_seconds),
                "pinnaElevationIld": cue.map_or(0.0, |cue| cue.elevation_ild_db),
                "itd": self.runtime.source_itd(*owner),
                "headShadow": self.runtime.source_head_shadow(*owner),
                "pitch": self.runtime.source_pitch(*owner),
                "time": self.runtime.source_time(*owner),
            }));
        }
        let rms = if self.samples == 0 {
            0.0
        } else {
            (self.energy / self.samples as f64).sqrt()
        };
        let cache = self.cache.stats();
        serde_json::to_string(&serde_json::json!({
            "steps": self.steps,
            "frames": self.samples / 2,
            "samples": self.samples,
            "rms": rms,
            "peak": self.peak,
            "worldRevision": self.revision,
            "listenerLocal": listener_local,
            "listenerWorld": self.listener_world,
            "listenerRenderLocal": world_to_local(self.listener_world),
            "cache": {
                "builds": cache.builds,
                "reuses": cache.reuses,
                "evictions": cache.evictions,
                "invalidations": cache.invalidations,
                "entries": cache.entries,
                "revision": cache.revision,
            },
            "sources": sources,
        }))
        .map_err(error)
    }
}

fn character_local(engine: &WebEngine) -> Result<[f32; 3], JsValue> {
    let position = engine.voxel_character_position()?;
    if position.len() != 3 || position.iter().any(|value| !value.is_finite()) {
        return Err(error("invalid voxel character position"));
    }
    Ok([position[0], position[1], position[2]])
}

fn ensure_audio(engine: &mut WebEngine) -> Result<(), JsValue> {
    if engine.voxel_audio.is_none() {
        engine.voxel_audio = Some(VoxelAudio::new()?);
    }
    Ok(())
}

#[wasm_bindgen::prelude::wasm_bindgen]
impl WebEngine {
    /// Advances terrain audio by one fixed 1/60 s tick and returns the total
    /// rendered audio steps. The listener follows the gameplay character; the
    /// three spatial demos sources are placed above, below (terrain-occluded)
    /// and rear-right-above the listener.
    ///
    /// # Errors
    /// Rejects absent voxel worlds/characters, invalid positions, audio budget
    /// or extraction/runtime failures.
    pub fn voxel_audio_step(&mut self) -> Result<u32, JsValue> {
        ensure_audio(self)?;
        let local = character_local(self)?;
        let Some(world) = self.voxel_world.as_ref() else {
            return Err(error("load voxel world first"));
        };
        let revision = self.voxel_audio_revision;
        let audio = self
            .voxel_audio
            .as_mut()
            .ok_or_else(|| error("voxel audio unavailable"))?;
        audio.step(&world.world, local, revision, 1)?;
        Ok(u32::try_from(audio.steps()).unwrap_or(u32::MAX))
    }

    /// Takes the latest interleaved stereo PCM block exactly once.
    pub fn take_voxel_audio(&mut self) -> Option<js_sys::Float32Array> {
        self.voxel_audio.as_mut()?.take()
    }

    /// Observable terrain-audio status JSON: rendered steps/frames/RMS/peak,
    /// listener world/local position, external-world cache counters and per
    /// role occlusion (combined/static/voxel), low-pass, pinna cue and ITD.
    ///
    /// # Errors
    /// Rejects absent voxel worlds/characters, audio initialization or
    /// extraction/serialization failures.
    pub fn voxel_audio_status(&mut self) -> Result<String, JsValue> {
        ensure_audio(self)?;
        let local = character_local(self)?;
        if !self.voxel_audio.as_ref().is_some_and(VoxelAudio::baselined) {
            let Some(world) = self.voxel_world.as_ref() else {
                return Err(error("load voxel world first"));
            };
            let revision = self.voxel_audio_revision;
            let audio = self
                .voxel_audio
                .as_mut()
                .ok_or_else(|| error("voxel audio unavailable"))?;
            audio.step(&world.world, local, revision, 0)?;
        }
        let Some(world) = self.voxel_world.as_ref() else {
            return Err(error("load voxel world first"));
        };
        let Some(audio) = self.voxel_audio.as_ref() else {
            return Err(error("voxel audio unavailable"));
        };
        audio.status(&world.world, local)
    }
}
