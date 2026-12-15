//! Portable games use the editor's normal Play session with a fresh scene
//! allocation and the standalone save participant codecs. The authoring
//! document, project worker leases and GPU resources never cross the wire.
use super::HeadlessGame;
use crate::{App, EditorCamera, GameHost, scene_limits};
use std::path::Path;
use voxy_assets::{AssetSourceProvider, SourcePath};
use voxy_gameplay::{SceneAudioRuntime, TriggerEvent, extract_scene_audio};
use voxy_player::desktop::save;
use voxy_scene::LoadedScene;

mod archive;
mod capture;
mod restore;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Slot = save::Slot<EditorCamera>;
const RATE: u32 = 48_000;
const FRAMES: usize = 800;

#[derive(Debug)]
pub(crate) struct Transfer {
    revision: [u8; 32],
    pub(crate) events: Vec<TriggerEvent>,
    pub(crate) clock: f32,
    transitions: u64,
    samples: u64,
    rms: f64,
    silent: SceneAudioRuntime,
}

fn revision(app: &App, scene: &str) -> Result<[u8; 32]> {
    let provider = app.authoring.authoring_project.source_provider();
    let (descriptor, assets) = match &provider {
        AssetSourceProvider::Package(package) => {
            let (_, descriptor, assets) = voxy_player::read_packaged_project_manifest(
                package,
                128,
                65_536,
                crate::import::SOURCE_BYTES,
            )?;
            (descriptor, assets)
        }
        AssetSourceProvider::Directory(_) => {
            let (path, _) = app.build.project.as_ref().ok_or("missing Play project")?;
            let opened = crate::project::open(path, &app.authoring.authoring_project.registry)?;
            (opened.descriptor, opened.assets)
        }
    };
    save::project_key(&descriptor, &assets, &provider, scene, |raw, read| {
        voxy_model::import_project_gltf::<Box<dyn std::error::Error>>(raw, read)?;
        Ok(())
    })
}

impl HeadlessGame {
    /// Open the saved project for editor Play, optionally resuming a validated
    /// player checkpoint. An error discards the candidate and its workers.
    pub fn portable_project(path: &Path, load: Option<&[u8]>) -> Result<Self> {
        let host = GameHost::new(crate::editor_component_registry()?);
        Self::play_project(path, host)?.with_transfer(load)
    }

    /// Open the same portable session from an immutable, source-free package.
    pub fn portable_package(path: &Path, load: Option<&[u8]>) -> Result<Self> {
        let host = GameHost::new(crate::editor_component_registry()?);
        Self::open_package(path, host)?.with_transfer(load)
    }

    fn with_transfer(mut self, load: Option<&[u8]>) -> Result<Self> {
        if let Err(error) = self.app.admit_transfer(load) {
            self.app.stop_workers()?;
            return Err(error);
        }
        Ok(self)
    }

    /// Return the same VOXYSAV1 envelope consumed by the desktop player.
    pub fn portable_checkpoint(&self) -> Result<Vec<u8>> {
        self.app.portable_slot()?.encode()
    }
}

impl App {
    fn admit_transfer(&mut self, load: Option<&[u8]>) -> Result<()> {
        let slot = load.map(Slot::decode).transpose()?;
        if let Some(saved) = &slot {
            let target = SourcePath::new(saved.scene_path.clone())?;
            if saved.project != revision(self, target.as_str())? {
                return Err("checkpoint project or resource revision mismatch".into());
            }
            if self.active_play_scene.as_ref() != Some(&target) {
                self.transition_play_scene(&target)?;
            }
        }
        let scene = self
            .active_play_scene
            .as_ref()
            .ok_or("no active Play scene")?;
        let mut transfer = Transfer {
            revision: revision(self, scene.as_str())?,
            events: Vec::new(),
            clock: 0.,
            transitions: 0,
            samples: 0,
            rms: 0.,
            silent: SceneAudioRuntime::new(RATE, 128, 16)?,
        };
        if let Some(saved) = slot {
            if saved.project != transfer.revision {
                return Err("checkpoint inputs changed during scene load".into());
            }
            self.install_portable(saved, &mut transfer)?;
        } else {
            self.portable_scene_setup(&mut transfer)?;
        }
        self.portable = Some(transfer);
        Ok(())
    }

    pub(crate) fn enter_portable_scene(&mut self, target: &SourcePath) -> Result<()> {
        if self.portable.is_none() {
            return Ok(());
        }
        let key = revision(self, target.as_str())?;
        let mut transfer = self.portable.take().ok_or("missing Play session")?;
        transfer.revision = key;
        transfer.events.clear();
        transfer.clock = 0.;
        transfer.transitions = transfer.transitions.saturating_add(1);
        transfer.silent = SceneAudioRuntime::new(RATE, 128, 16)?;
        let result = self.portable_scene_setup(&mut transfer);
        self.portable = Some(transfer);
        result
    }

    // The player and editor's .voxyedr snapshots have different historic
    // command capacities. Only initialize a portable scene at its first tick.
    fn portable_scene_setup(&mut self, transfer: &mut Transfer) -> Result<()> {
        self.play.simulation = Some(voxy_scene::SceneSimulation::new(
            &self.scene,
            save::SIMULATION,
        )?);
        self.play.angular_motion = Some(voxy_gameplay::AngularMotionBatch::new(
            &self.scene,
            scene_limits::OBJECTS,
        )?);
        self.play.triggers = Some(voxy_gameplay::TriggerTracker::new(
            &self.scene,
            voxy_gameplay::MAX_TRIGGER_PAIRS,
        )?);
        self.game_ui_input = crate::game_ui_input::GameUiInput::portable_start(&self.scene)?;
        transfer.mix(&self.scene, self.audio.play_mut(), 0)
    }
}

impl Transfer {
    /// Portable offline evaluation uses immutable resources. A process-local
    /// catalog revision must never restart a voice after a cross-host resume.
    pub(crate) fn mix(
        &mut self,
        scene: &voxy_scene::SceneGraph,
        audio: Option<&mut crate::audio_play::AudioPlay>,
        steps: usize,
    ) -> Result<()> {
        let snapshot = extract_scene_audio(scene, 128)?;
        let runtime = if let Some(play) = audio {
            if play.output_connection().is_some() || play.sample_rate() != RATE {
                return Err("portable Play requires offline 48 kHz audio".into());
            }
            play.runtime.synchronize(&snapshot, |id| {
                play.catalog
                    .snapshot(&voxy_assets::AssetId(id.to_owned()))
                    .map(|clip| clip.value().clone())
                    .ok_or_else(|| "missing portable audio source".into())
            })?;
            &mut play.runtime
        } else {
            self.silent
                .synchronize(&snapshot, |_| Err("missing Play mixer".into()))?;
            &mut self.silent
        };
        if steps != 0 {
            let mut block = [[0_f32; 2]; FRAMES];
            let mut energy = 0.;
            for _ in 0..steps {
                runtime.render(&mut block);
                for [left, right] in block {
                    let (l, r) = (f64::from(left), f64::from(right));
                    energy += l * l + r * r;
                }
            }
            let previous = self.rms * self.rms * self.samples as f64;
            self.samples = self.samples.saturating_add((steps * FRAMES * 2) as u64);
            self.rms = ((previous + energy) / self.samples as f64).sqrt();
        }
        Ok(())
    }
}
