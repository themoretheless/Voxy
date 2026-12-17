//! Portable, versioned game checkpoints shared by desktop Play and standalone.
//! View data is generic so the runtime does not need a graphics backend.
use serde::{Deserialize, Serialize};
use std::{error::Error, path::Path};
use voxy_assets::{
    AssetId, AssetLocations, AssetSourceProvider, PROJECT_PACKAGE_LIMITS, ProjectDescriptor,
};
use voxy_gameplay::*;
use voxy_scene::{LoadedScene, ObjectId, SceneSimulationCheckpoint};

/// Stable desktop clock and command capacities are part of the saved data.
pub const SIMULATION: voxy_scene::SimulationLimits = voxy_scene::SimulationLimits {
    fixed_step: 1.0 / 60.0,
    max_steps: 8,
    max_behaviors: 128,
    max_commands: 256,
};

pub const LIMIT: usize = 256 * 1024 * 1024;
pub(super) const MAGIC: &[u8; 8] = b"VOXYSAV1";
const HEADER_BYTES: usize = MAGIC.len() + blake3::OUT_LEN;
type Result<T> = std::result::Result<T, Box<dyn Error>>;

use super::SavedKeyMapping;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slot<View> {
    pub project: [u8; 32],
    pub scene_path: String,
    pub scene: SceneSimulationCheckpoint,
    pub physics: Option<CharacterPhysicsCheckpoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub physics_2d: Option<Scene2dPhysicsCheckpoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation_2d: Option<Scene2dAnimationCheckpoint>,
    /// Per-owner image-sequence video playback clock state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video: Option<SceneVideoRuntimeCheckpoint>,
    /// Exact fixed-step clip, transition, pose, event and root-motion state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation_3d: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub physics_3d: Option<Scene3dPhysicsCheckpoint>,
    /// Per-owner decal timers, suppression, pause and trigger bindings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decals: Option<SceneDecalsCheckpoint>,
    pub liquid: Option<Vec<u8>>,
    pub angular: AngularMotionCheckpoint,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub key_map: Vec<SavedKeyMapping>,
    pub input: String,
    pub triggers: Vec<[ObjectId; 2]>,
    pub events: Vec<(ObjectId, ObjectId, bool)>,
    pub ui: SceneUiCheckpoint,
    #[serde(default)]
    pub activation_keys: u8,
    pub actions: UiActionCheckpoint,
    pub pending_scene: Option<String>,
    pub audio: SceneAudioCheckpoint,
    pub rms: u64,
    pub samples: u64,
    #[serde(default)]
    pub animation_time: u32,
    pub ticks: u64,
    pub transitions: u64,
    pub camera: Option<SavedFollow<View>>,
    pub authored_view: Option<View>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedFollow<View> {
    pub descriptor: FollowCamera,
    pub smoother: FollowSmootherCheckpoint,
    pub view: View,
}

pub fn ui_limits() -> UiActionCheckpointLimits {
    UiActionCheckpointLimits {
        max_events: 128,
        max_handlers: 128,
        max_commands_per_event: 128,
        max_bytes: LIMIT,
    }
}

/// Fingerprint the same project inputs in the editor and standalone. The host
/// supplies its glTF importer to keep this format independent of the renderer.
pub fn project_key(
    descriptor: &ProjectDescriptor,
    assets: &AssetLocations,
    provider: &AssetSourceProvider,
    scene_path: &str,
    mut visit_gltf: impl FnMut(&[u8], &mut dyn FnMut(&str) -> Result<Vec<u8>>) -> Result<()>,
) -> Result<[u8; 32]> {
    let mut hash = blake3::Hasher::new();
    let mut add = |part: &[u8]| {
        hash.update(&(part.len() as u64).to_le_bytes());
        hash.update(part);
    };
    add(&serde_json::to_vec(descriptor)?);
    add(assets.to_json(LIMIT)?.as_bytes());
    let inputs = assets.bindings().map(|(_, path)| path.as_str()).chain([
        descriptor
            .startup_scene
            .to_str()
            .ok_or("invalid startup scene")?,
        scene_path,
    ]);
    for path in inputs {
        add(path.as_bytes());
        add(&provider.fingerprint(
            &AssetId(path.into()),
            PROJECT_PACKAGE_LIMITS.max_payload_bytes,
        )?);
        if Path::new(path)
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("gltf") || ext.eq_ignore_ascii_case("glb"))
        {
            let source = voxy_assets::SourcePath::new(path.to_owned())?;
            let raw = provider.read(&source.observation_id(), 16 * 1024 * 1024)?;
            visit_gltf(&raw, &mut |uri| {
                let external = source.sibling(uri)?;
                let data = provider.read(&external.observation_id(), 16 * 1024 * 1024)?;
                add(external.as_str().as_bytes());
                add(blake3::hash(&data).as_bytes());
                Ok(data)
            })?;
        }
        let sidecar = AssetId(format!("{path}.import.json"));
        if let Ok(revision) = provider.fingerprint(&sidecar, 4096) {
            add(&revision);
        } else {
            add(&[]);
        }
    }
    Ok(*hash.finalize().as_bytes())
}

pub fn prepare_physics_2d(
    loaded: &voxy_scene::LoadedScene,
    saved: Option<&Scene2dPhysicsCheckpoint>,
) -> Result<Scene2dPhysics> {
    let mut physics = Scene2dPhysics::build(&loaded.graph, 256)?;
    if let Some(saved) = saved {
        physics.restore(saved, |id| loaded.reserved_node(id))?;
        physics.validate_scene_positions(&loaded.graph)?;
    }
    Ok(physics)
}

pub fn prepare_physics_3d(
    loaded: &voxy_scene::LoadedScene,
    saved: Option<&Scene3dPhysicsCheckpoint>,
) -> Result<Scene3dPhysics> {
    let mut physics =
        Scene3dPhysics::build_with_joints(&loaded.graph, 512, |id| loaded.reserved_node(id))?;
    if let Some(saved) = saved {
        physics.restore(saved, |id| loaded.reserved_node(id))?;
        physics.validate_scene_positions(&loaded.graph)?;
    }
    Ok(physics)
}

pub fn restore_events(
    loaded: &LoadedScene,
    events: Vec<(ObjectId, ObjectId, bool)>,
) -> Result<Vec<TriggerEvent>> {
    let resolve = |id: &ObjectId| loaded.reserved_node(id);
    if events.len() > 1024 {
        return Err("too many saved trigger events".into());
    }
    let mut trigger_events = Vec::with_capacity(events.len());
    for (a, b, enter) in events {
        trigger_events.push(TriggerEvent {
            trigger: resolve(&a).ok_or("missing saved trigger")?,
            collider: resolve(&b).ok_or("missing saved collider")?,
            phase: if enter {
                TriggerPhase::Enter
            } else {
                TriggerPhase::Exit
            },
        });
    }
    Ok(trigger_events)
}

impl<View> Slot<View> {
    fn validate_counters(&self) -> Result<()> {
        voxy_assets::SourcePath::new(self.scene_path.clone())?;
        if let Some(scene) = &self.pending_scene {
            voxy_assets::SourcePath::new(scene.clone())?;
        }
        let time = f32::from_bits(self.animation_time);
        let rms = f64::from_bits(self.rms);
        if !time.is_finite() || !(0. ..=86_400.).contains(&time) {
            return Err("invalid saved animation clock".into());
        }
        if !rms.is_finite() || rms < 0. {
            return Err("invalid saved audio energy".into());
        }
        if self.activation_keys & !3 != 0 || self.events.len() > 1024 {
            return Err("invalid saved input or trigger state".into());
        }
        if let Some(decals) = &self.decals {
            decals
                .validate()
                .map_err(|error| format!("invalid saved decals: {error}"))?;
        }
        if let Some(video) = &self.video {
            video
                .validate()
                .map_err(|error| format!("invalid saved video: {error}"))?;
        }
        Ok(())
    }

    /// Serialize only the game participants. Scene ownership and package
    /// revision are revalidated by the receiving host before publication.
    pub fn encode(&self) -> Result<Vec<u8>>
    where
        View: Serialize,
    {
        self.validate_counters()?;
        let payload = voxy_assets::serialize_json_bounded(self, LIMIT - HEADER_BYTES)?;
        let mut bytes = Vec::with_capacity(HEADER_BYTES + payload.len());
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(blake3::hash(payload.as_bytes()).as_bytes());
        bytes.extend_from_slice(payload.as_bytes());
        Ok(bytes)
    }

    /// Verify the entire envelope before decoding any checkpoint participants.
    pub fn decode(bytes: &[u8]) -> Result<Self>
    where
        View: serde::de::DeserializeOwned,
    {
        if bytes.len() > LIMIT {
            return Err("player checkpoint exceeds size limit".into());
        }
        let payload = bytes
            .get(HEADER_BYTES..)
            .ok_or("truncated player checkpoint")?;
        if !bytes.starts_with(MAGIC)
            || bytes[MAGIC.len()..HEADER_BYTES] != *blake3::hash(payload).as_bytes()
        {
            return Err("invalid player checkpoint header or checksum".into());
        }
        let slot: Self = serde_json::from_slice(payload)?;
        slot.validate_counters()?;
        Ok(slot)
    }
}
