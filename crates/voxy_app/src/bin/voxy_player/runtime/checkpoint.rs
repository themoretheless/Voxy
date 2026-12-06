//! Bounded standalone save slots. All runtime participants are captured at a completed frame.
use super::*;
use serde::{Deserialize, Serialize};
use std::{error::Error, path::Path};
use voxy_assets::{AssetId, PROJECT_PACKAGE_LIMITS};
use voxy_gameplay::*;
use voxy_scene::{ObjectId, SceneSimulationCheckpoint};

const LIMIT: usize = 256 * 1024 * 1024;
const MAGIC: &[u8; 8] = b"VOXYSAV1";
const HEADER_BYTES: usize = MAGIC.len() + blake3::OUT_LEN;
type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Slot {
    project: [u8; 32],
    scene_path: String,
    scene: SceneSimulationCheckpoint,
    physics: Option<CharacterPhysicsCheckpoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    physics_2d: Option<Scene2dPhysicsCheckpoint>,
    liquid: Option<Vec<u8>>,
    angular: AngularMotionCheckpoint,
    input: String,
    triggers: Vec<[ObjectId; 2]>,
    events: Vec<(ObjectId, ObjectId, bool)>,
    ui: SceneUiCheckpoint,
    actions: UiActionCheckpoint,
    pending_scene: Option<String>,
    audio: SceneAudioCheckpoint,
    rms: u64,
    samples: u64,
    ticks: u64,
    transitions: u64,
    camera: Option<SavedFollow>,
    authored_view: Option<OrbitView>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedFollow {
    descriptor: FollowCamera,
    smoother: FollowSmootherCheckpoint,
    view: OrbitView,
}

fn ui_limits() -> UiActionCheckpointLimits {
    UiActionCheckpointLimits {
        max_events: 128,
        max_handlers: 128,
        max_commands_per_event: 128,
        max_bytes: LIMIT,
    }
}

pub(super) fn project_key(project: &LoadedPlayerProject, scene_path: &str) -> Result<[u8; 32]> {
    let mut hash = blake3::Hasher::new();
    let mut add = |part: &[u8]| {
        hash.update(&(part.len() as u64).to_le_bytes());
        hash.update(part);
    };
    add(&serde_json::to_vec(&project.descriptor)?);
    add(project.assets.to_json(LIMIT)?.as_bytes());
    let inputs = project
        .assets
        .bindings()
        .map(|(_, path)| path.as_str())
        .chain([
            project
                .descriptor
                .startup_scene
                .to_str()
                .ok_or("invalid startup scene")?,
            scene_path,
        ]);
    for path in inputs {
        add(path.as_bytes());
        add(&project.provider.fingerprint(
            &AssetId(path.into()),
            PROJECT_PACKAGE_LIMITS.max_payload_bytes,
        )?);
        if Path::new(path)
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("gltf") || ext.eq_ignore_ascii_case("glb"))
        {
            let source = voxy_assets::SourcePath::new(path.to_owned())?;
            let raw = project
                .provider
                .read(&source.observation_id(), 16 * 1024 * 1024)?;
            voxy_model::import_project_gltf::<Box<dyn Error>>(&raw, |uri| {
                let external = source.sibling(uri)?;
                let data = project
                    .provider
                    .read(&external.observation_id(), 16 * 1024 * 1024)?;
                add(external.as_str().as_bytes());
                add(blake3::hash(&data).as_bytes());
                Ok(data)
            })?;
        }
        let sidecar = AssetId(format!("{path}.import.json"));
        if let Ok(revision) = project.provider.fingerprint(&sidecar, 4096) {
            add(&revision);
        } else {
            add(&[]);
        }
    }
    Ok(*hash.finalize().as_bytes())
}

fn prepare_physics_2d(
    loaded: &voxy_scene::LoadedScene,
    saved: Option<&Scene2dPhysicsCheckpoint>,
) -> Result<Scene2dPhysics> {
    let mut physics = Scene2dPhysics::build(&loaded.graph, 256)?;
    if let Some(saved) = saved {
        physics.restore(saved, |id| loaded.reserved_node(id))?;
    }
    Ok(physics)
}

impl Slot {
    fn capture(runtime: &StandaloneRuntime) -> Result<Self> {
        let resource_revision = runtime
            .resource_revision
            .ok_or("save slot was not enabled")?;
        if project_key(&runtime.project, &runtime.project.active_scene_path)? != resource_revision {
            return Err("project resources changed since the scene was loaded".into());
        }
        let loaded = &runtime.project.loaded;
        let graph = &loaded.graph;
        let id = |node| loaded.reserved_identity(node).cloned();
        let mut events = Vec::with_capacity(runtime.trigger_events.len());
        for event in &runtime.trigger_events {
            events.push((
                id(event.trigger).ok_or("missing trigger identity")?,
                id(event.collider).ok_or("missing collider identity")?,
                event.phase == TriggerPhase::Enter,
            ));
        }
        let audio = runtime.audio_runtime.checkpoint(
            id,
            |clip| {
                runtime
                    .audio_clips
                    .iter()
                    .find(|(_, other)| clip.shares_pcm(other))
                    .map(|(name, _)| name.clone())
            },
            LIMIT,
        )?;
        let liquid = runtime
            .liquid
            .as_ref()
            .map(|liquid| liquid.checkpoint(graph, id)?.to_bytes(LIMIT))
            .transpose()?;
        Ok(Self {
            project: resource_revision,
            scene_path: runtime.project.active_scene_path.clone(),
            scene: runtime
                .simulation
                .checkpoint(loaded, &runtime.registry, LIMIT)?,
            physics: runtime
                .physics
                .as_ref()
                .map(|p| p.checkpoint(graph, id))
                .transpose()?,
            physics_2d: Some(runtime.physics_2d.checkpoint(id)?),
            angular: runtime.angular.checkpoint(),
            liquid,
            input: encode_input_checkpoint(&runtime.input.checkpoint(), LIMIT, 128, 128)?,
            triggers: runtime.triggers.checkpoint(&loaded.checkpoint_view())?,
            events,
            ui: runtime.ui.checkpoint(id, LIMIT)?,
            actions: runtime.ui_actions.checkpoint(graph, id, ui_limits())?,
            pending_scene: runtime.pending_scene_load.clone(),
            audio,
            rms: runtime.audio_rms.to_bits(),
            samples: runtime.audio_samples,
            ticks: runtime.ticks,
            transitions: runtime.scene_transitions,
            camera: runtime.follow.as_ref().map(|c| SavedFollow {
                descriptor: c.descriptor.clone(),
                smoother: c.smoother.checkpoint(),
                view: c.view.clone(),
            }),
            authored_view: runtime.authored_view.clone(),
        })
    }

    fn prepare(
        self,
        mut project: LoadedPlayerProject,
        registry: ComponentRegistry,
    ) -> Result<StandaloneRuntime> {
        if self.project != project_key(&project, &self.scene_path)? {
            return Err("checkpoint project or resource revision mismatch".into());
        }
        let authored = project.load_scene(&self.scene_path, &registry)?;
        let clips = load_scene_audio_clips(
            &project.provider,
            &project.assets,
            &authored.graph,
            AUDIO_RATE,
        )?;
        let (loaded, simulation) = self.scene.prepare(
            &registry,
            &Default::default(),
            simulation_limits(),
            SCENE_CAPACITY,
            LIMIT,
        )?;
        let graph = &loaded.graph;
        let resolve = |id: &ObjectId| loaded.reserved_node(id);
        let mut physics = init_character_physics(graph)?;
        match (&mut physics, self.physics) {
            (Some(p), Some(saved)) => p.restore_checkpoint(graph, &saved, resolve)?,
            (None, None) => {}
            _ => return Err("checkpoint physics owner mismatch".into()),
        }
        let angular = self.angular.prepare(graph, SCENE_CAPACITY)?;
        let liquid = self
            .liquid
            .map(|bytes| restore_liquid(&bytes, &loaded))
            .transpose()?;
        if let Some(liquid) = &liquid {
            validate_game_descriptors_with_liquid_runtime(graph, 128, liquid)?;
        } else {
            validate_game_descriptors(graph, 128)?;
        }
        let triggers = TriggerTracker::from_checkpoint(&loaded, &self.triggers)?;
        let trigger_events = restore_events(&loaded, self.events)?;
        let ui = self
            .ui
            .prepare_historical(&loaded.checkpoint_view(), 128, LIMIT)?;
        let ui_actions = voxy_player::builtin_ui_action_checkpoint_registry().prepare(
            graph,
            &self.actions,
            resolve,
            ui_limits(),
        )?;
        let mut input = voxy_gameplay::player_input_with_gamepad()?;
        input.restore_checkpoint(&decode_input_checkpoint(&self.input, LIMIT, 128, 128)?)?;
        let audio_runtime = self.audio.prepare(
            graph,
            resolve,
            |k| clips.get(k).cloned(),
            SceneAudioCheckpointLimits {
                sample_rate: AUDIO_RATE,
                max_sources: 128,
                max_buses: 16,
                max_bytes: LIMIT,
            },
        )?;
        let audio_rms = f64::from_bits(self.rms);
        if !audio_rms.is_finite() || audio_rms < 0. {
            return Err("invalid saved audio energy".into());
        }
        let follow = restore_follow(&loaded, self.camera)?;
        if self.authored_view.as_ref().is_some_and(|v| !v.valid()) {
            return Err("invalid saved camera".into());
        }
        let joint_targets = collect_joint_targets(&loaded);
        project.active_scene_path = self.scene_path;
        project.loaded = loaded;
        let physics_2d = prepare_physics_2d(&project.loaded, self.physics_2d.as_ref())?;
        Ok(StandaloneRuntime {
            registry,
            project,
            target: std::path::PathBuf::new(),
            resource_revision: Some(self.project),
            simulation,
            physics,
            physics_2d,
            angular,
            liquid,
            triggers,
            trigger_events,
            ui,
            ui_actions,
            pending_scene_load: self.pending_scene,
            input,
            audio_clips: clips,
            audio_runtime,
            audio_rms,
            audio_samples: self.samples,
            // Device output is owned by the running window, not by a slot: a restored
            // session starts a fresh queue timeline.
            pending_pcm: Vec::new(),
            backlog_warned: false,
            ticks: self.ticks,
            scene_transitions: self.transitions,
            render_worlds: Default::default(),
            follow,
            authored_view: self.authored_view,
            joint_targets,
        })
    }
}

fn restore_events(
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

fn restore_follow(
    loaded: &LoadedScene,
    camera: Option<SavedFollow>,
) -> Result<Option<FollowState>> {
    let Some(camera) = camera else {
        return Ok(None);
    };
    if !camera.descriptor.valid() || !camera.view.valid() {
        return Err("invalid saved follow camera".into());
    }
    let target = loaded
        .resolve(&camera.descriptor.target)
        .ok_or("missing saved follow target")?;
    Ok(Some(FollowState {
        target,
        descriptor: camera.descriptor,
        smoother: camera.smoother.prepare()?,
        view: camera.view,
    }))
}

fn restore_liquid(bytes: &[u8], scene: &LoadedScene) -> Result<SceneLiquidRuntime> {
    use physics::liquid::*;
    let wire = LiquidWireLimits {
        max_bytes: LIMIT,
        max_allocation_bytes: LIMIT * 2,
        max_values: LIMIT / 8,
    };
    let saved = SceneLiquidCheckpoint::from_bytes(
        bytes,
        SceneLiquidWireLimits {
            max_bytes: wire.max_bytes,
            max_allocation_bytes: wire.max_allocation_bytes,
            max_values: wire.max_values,
            liquid: wire,
        },
    )?;
    let cfg = Config::default();
    Ok(saved.prepare(
        &scene.graph,
        |id| scene.resolve(id),
        SceneLiquidCheckpointLimits {
            liquid: LiquidStateCheckpointLimits {
                core: LiquidCheckpointLimits {
                    max_particles: cfg.max_particles,
                    max_materials: 128,
                    max_pairs: cfg.max_pairs,
                    max_neighbor_checks: cfg.max_neighbor_checks,
                    max_substeps: cfg.max_substeps,
                },
                max_boundary_samples: 65536,
                max_interfaces: 16384,
                max_species: 128,
                max_name_bytes: 65536,
                max_reaction_attempts: 1_000_000,
            },
            max_sources: SCENE_CAPACITY,
            max_bodies: 128,
            max_pulses_per_source: 4096,
            max_binding_entries: 65536,
        },
    )?)
}

impl StandaloneRuntime {
    /// Serializes the complete accepted frame into the versioned checkpoint
    /// envelope used by files and named slots.
    pub fn save_bytes(&self) -> Result<Vec<u8>> {
        let slot = Slot::capture(self)?;
        let payload = voxy_assets::serialize_json_bounded(&slot, LIMIT - HEADER_BYTES)?;
        let mut bytes = Vec::with_capacity(HEADER_BYTES + payload.len());
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(blake3::hash(payload.as_bytes()).as_bytes());
        bytes.extend_from_slice(payload.as_bytes());
        Ok(bytes)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let bytes = self.save_bytes()?;
        voxy_assets::save_atomic_file(path, &bytes, LIMIT)?;
        Ok(())
    }

    /// Opens one checkpoint envelope without consulting the filesystem.
    pub fn load_bytes(
        bytes: &[u8],
        project: LoadedPlayerProject,
        registry: ComponentRegistry,
    ) -> Result<Self> {
        let payload = bytes
            .get(HEADER_BYTES..)
            .ok_or("truncated player checkpoint")?;
        if !bytes.starts_with(MAGIC)
            || bytes[MAGIC.len()..HEADER_BYTES] != *blake3::hash(payload).as_bytes()
        {
            return Err("invalid player checkpoint header or checksum".into());
        }
        let slot: Slot = serde_json::from_slice(payload)?;
        slot.prepare(project, registry)
    }

    pub fn load(
        path: &Path,
        project: LoadedPlayerProject,
        registry: ComponentRegistry,
    ) -> Result<Self> {
        let bytes = super::super::loader::read_bounded_file(path, LIMIT)?;
        Self::load_bytes(&bytes, project, registry)
    }
}
