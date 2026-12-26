//! Play-session audio owner with optional native output.
use super::prefab_authoring::AuthoringProject;
use crate::EditorError;
use voxy_assets::{AssetCatalog, AssetId, ImportedAsset};
use voxy_audio::Clip;
use voxy_gameplay::{
    SceneAudioRuntime, extract_scene_audio, synchronize_audio_assets, synchronize_audio_assets_at,
};
use voxy_scene::SceneGraph;
/// Frame audio follows fixed simulation and reads its final scene state.
pub(super) fn schedule() -> Result<&'static voxy_scene::SchedulePlan, voxy_scene::ScheduleError> {
    static PLAN: std::sync::OnceLock<Result<voxy_scene::SchedulePlan, voxy_scene::ScheduleError>> =
        std::sync::OnceLock::new();
    PLAN.get_or_init(|| {
        use voxy_scene::{SystemAccess, SystemSpec};
        voxy_scene::SchedulePlan::build(
            &[SystemSpec {
                name: "audio.advance".into(),
                phase: 0,
                after: vec![],
                access: vec![
                    SystemAccess {
                        resource: "scene".into(),
                        write: false,
                    },
                    SystemAccess {
                        resource: "audio.playback".into(),
                        write: true,
                    },
                ],
            }],
            1,
        )
    })
    .as_ref()
    .map_err(Clone::clone)
}
#[derive(Debug, Default, PartialEq)]
pub(super) struct AudioBudget {
    input_bytes: usize,
    frames: usize,
}
impl AudioBudget {
    pub(super) fn admit(&mut self, input_bytes: usize, frames: usize) -> Result<(), EditorError> {
        let next_bytes = self
            .input_bytes
            .checked_add(input_bytes)
            .ok_or("audio input budget overflow")?;
        let next_frames = self
            .frames
            .checked_add(frames)
            .ok_or("audio frame budget overflow")?;
        if next_bytes > 16 * 1024 * 1024 {
            return Err("play audio retained input budget exceeded".into());
        }
        if next_frames > voxy_gameplay::SceneAudioSnapshot::MAX_CLIP_FRAMES {
            return Err("play audio PCM budget exceeded".into());
        }
        self.input_bytes = next_bytes;
        self.frames = next_frames;
        Ok(())
    }
}
type AudioRecipes = std::collections::BTreeMap<AssetId, Option<String>>;
fn recipes(scene: &SceneGraph) -> Result<AudioRecipes, EditorError> {
    Ok(extract_scene_audio(scene, 128)?.import_recipes()?)
}
/// One common import worker and catalog; no graph or native stream crosses threads.
#[derive(Debug)]
pub(super) struct AudioPreparation {
    worker: voxy_assets::AssetImportWorker<Clip>,
    recipes: AudioRecipes,
    queue: std::collections::VecDeque<AssetId>,
    catalog: AssetCatalog<ImportedAsset<Clip>>,
    budget: AudioBudget,
    observations: std::collections::BTreeMap<AssetId, voxy_assets::InputSnapshot>,
    pending: bool,
}
impl AudioPreparation {
    pub(super) fn new(
        scene: &SceneGraph,
        project: &AuthoringProject,
        rate: u32,
    ) -> Result<Self, EditorError> {
        let recipes = recipes(scene)?;
        Ok(Self {
            worker: project.audio_worker(rate, recipes.clone())?,
            queue: recipes.keys().cloned().collect(),
            recipes,
            catalog: AssetCatalog::new(128, 128)?,
            budget: AudioBudget::default(),
            observations: std::collections::BTreeMap::new(),
            pending: false,
        })
    }
    pub(super) fn matches(&self, scene: &SceneGraph) -> Result<bool, EditorError> {
        Ok(self.recipes == recipes(scene)?)
    }
    pub(super) fn poll(&mut self) -> Result<bool, EditorError> {
        if self.pending {
            let Some(completion) = self.worker.try_result()? else {
                return Ok(false);
            };
            self.pending = false;
            let imported = completion.result.map_err(|e| e.error)?;
            let bytes =
                imported
                    .inputs()
                    .observations()
                    .values()
                    .try_fold(0_usize, |total, input| {
                        let input = input.as_ref().map_err(|e| format!("audio input: {e:?}"))?;
                        total
                            .checked_add(input.bytes.len())
                            .ok_or_else(|| "audio input budget overflow".to_string())
                    })?;
            self.budget.admit(bytes, imported.value().frame_count())?;
            for (id, input) in imported.inputs().observations() {
                let input = input.as_ref().map_err(|e| format!("audio input: {e:?}"))?;
                if self
                    .observations
                    .get(id)
                    .is_some_and(|previous| previous != input)
                {
                    return Err("audio dependency changed between imports".into());
                }
                self.observations.insert(id.clone(), input.clone());
            }
            self.catalog.complete(&completion.ticket, Ok(imported))?;
        }
        if let Some(id) = self.queue.pop_front() {
            let ticket = self.catalog.request(id)?;
            self.worker.submit(&ticket)?;
            self.pending = true;
            Ok(false)
        } else {
            Ok(true)
        }
    }
    pub(super) fn close(self) -> std::thread::JoinHandle<()> {
        self.worker.close()
    }
    pub(super) fn finish(
        self,
        connection: Option<voxy_audio_device::OutputConnection>,
        project: &AuthoringProject,
    ) -> Result<AudioPlay, EditorError> {
        let rate = connection.as_ref().map_or(
            voxy_audio_device::DEFAULT_MIXER_RATE,
            voxy_audio_device::OutputConnection::sample_rate,
        );
        let output = connection
            .map(|connection| voxy_audio_device::PcmPump::new(256).map(|pump| (connection, pump)))
            .transpose()?;
        let runtime = SceneAudioRuntime::new(rate, 128, 16)?;
        let reload = super::audio_reload::AudioReload::new(
            project,
            self.worker,
            self.recipes,
            &self.catalog,
        )?;
        Ok(AudioPlay {
            catalog: self.catalog,
            runtime,
            output,
            offline_output: None,
            rate,
            reload: Some(reload),
            remainder: 0,
            frames: 0,
            peak: 0.,
        })
    }
}
#[derive(Debug)]
pub(super) struct AudioPlay {
    pub(super) catalog: AssetCatalog<ImportedAsset<Clip>>,
    pub(super) runtime: SceneAudioRuntime,
    reload: Option<super::audio_reload::AudioReload>,
    offline_output: Option<voxy_audio_device::OfflineOutput>,
    output: Option<(
        voxy_audio_device::OutputConnection,
        voxy_audio_device::PcmPump,
    )>,
    rate: u32,
    remainder: u64,
    pub(super) frames: u64,
    pub(super) peak: f32,
}
impl AudioPlay {
    pub(crate) fn attach_prepared_native_output(
        &mut self,
        connection: voxy_audio_device::OutputConnection,
    ) -> Result<(), EditorError> {
        if self.output.is_some() || self.rate != connection.sample_rate() {
            return Err("native playback output rate or owner mismatch".into());
        }
        self.output = Some((connection, voxy_audio_device::PcmPump::new(256)?));
        Ok(())
    }
    pub(crate) fn stage_output_publication(
        &mut self,
        prepared: &mut voxy_audio_device::PreparedOutputCheckpoint,
        frozen: &mut Option<voxy_audio_device::FrozenOutputQueue>,
    ) -> Result<Option<voxy_audio_device::ReadyOutputPublication>, EditorError> {
        let (connection, pump) = self.output.as_ref().ok_or("missing staged native output")?;
        Ok(prepared.stage_publication(connection, frozen, pump)?)
    }
    pub(crate) fn publish_ready_output(
        &mut self,
        publication: voxy_audio_device::ReadyOutputPublication,
    ) -> voxy_audio_device::FrozenOutputQueue {
        let (_, pump) = self.output.as_mut().expect("admitted native output owner");
        publication.publish(pump).0
    }
    #[cfg(test)]
    pub(crate) fn capture_native_output(
        &self,
        frozen: &mut voxy_audio_device::FrozenOutputQueue,
        max_bytes: usize,
    ) -> Result<voxy_audio_device::OutputCheckpoint, EditorError> {
        let (connection, pump) = self.output.as_ref().ok_or("missing native output")?;
        voxy_audio_device::OutputCheckpoint::capture(
            connection,
            frozen,
            pump,
            voxy_audio_device::OutputCheckpointLimits {
                max_bytes,
                max_queue_frames: 4096,
                max_pump_frames: 256,
                sample_rate: self.rate,
            },
        )?
        .ok_or_else(|| "native output queue not ready".into())
    }
    /// Transfers the application PCM prefix without advancing the mixer. The
    /// caller keeps the source queue frozen until retiring the native stream.
    pub(super) fn poll_offline_transition(
        &mut self,
        frozen: &mut voxy_audio_device::FrozenOutputQueue,
    ) -> Result<bool, EditorError> {
        let (connection, pump) = self.output.as_ref().ok_or("missing native output")?;
        let limits = self.transition_output_limits();
        let Some(saved) =
            voxy_audio_device::OutputCheckpoint::capture(connection, frozen, pump, limits)?
        else {
            return Ok(false);
        };
        let offline = saved.prepare_offline(limits)?;
        self.output = None;
        self.offline_output = Some(offline);
        Ok(true)
    }

    pub(super) fn sample_rate(&self) -> u32 {
        self.rate
    }

    fn transition_output_limits(&self) -> voxy_audio_device::OutputCheckpointLimits {
        voxy_audio_device::OutputCheckpointLimits {
            max_bytes: 64 * 1024,
            max_queue_frames: 4096,
            max_pump_frames: 256,
            sample_rate: self.rate,
        }
    }

    /// Publishes the remaining offline prefix and pump into a fresh same-rate
    /// stream. The scene mixer and its sample clock remain owned by this play session.
    pub(super) fn poll_native_transition(
        &mut self,
        connection: &voxy_audio_device::OutputConnection,
    ) -> Result<bool, EditorError> {
        if self.output.is_some() || self.rate != connection.sample_rate() {
            return Err("audio reconnect output rate or owner mismatch".into());
        }
        let offline = self
            .offline_output
            .as_ref()
            .ok_or("missing offline PCM prefix")?;
        let mut prepared = offline
            .checkpoint()
            .prepare(self.transition_output_limits())?;
        prepared.validate_connection(connection)?;
        let mut frozen = Some(
            connection
                .sender()
                .freeze_queue()
                .map_err(|error| error.to_string())?,
        );
        let mut pump = voxy_audio_device::PcmPump::new(256)?;
        let Some(publication) = prepared.stage_publication(connection, &mut frozen, &pump)? else {
            return Ok(false);
        };
        let (frozen, _) = publication.publish(&mut pump);
        self.output = Some((connection.clone(), pump));
        self.offline_output = None;
        drop(frozen);
        Ok(true)
    }

    pub(crate) fn output_connection(&self) -> Option<&voxy_audio_device::OutputConnection> {
        self.output.as_ref().map(|(connection, _)| connection)
    }

    pub(super) fn prepare(
        scene: &SceneGraph,
        project: &AuthoringProject,
        connection: Option<voxy_audio_device::OutputConnection>,
    ) -> Result<Option<Self>, EditorError> {
        let snapshot = extract_scene_audio(scene, 128)?;
        if snapshot.sources.is_empty() {
            return Ok(None);
        }
        let recipes = snapshot.import_recipes()?;
        let output = connection
            .map(|connection| voxy_audio_device::PcmPump::new(256).map(|pump| (connection, pump)))
            .transpose()?;
        let rate = output
            .as_ref()
            .map_or(voxy_audio_device::DEFAULT_MIXER_RATE, |(connection, _)| {
                connection.sample_rate()
            });
        let mut catalog = AssetCatalog::new(128, 128)?;
        let mut budget = AudioBudget::default();
        for (id, settings) in &recipes {
            let ticket = catalog.request(id.clone())?;
            let imported = project.import_audio(&id.0, rate, settings.as_deref())?;
            let input_bytes =
                imported
                    .inputs()
                    .observations()
                    .values()
                    .try_fold(0_usize, |total, input| {
                        let input = input.as_ref().map_err(|e| format!("audio input: {e:?}"))?;
                        total
                            .checked_add(input.bytes.len())
                            .ok_or_else(|| String::from("audio input budget overflow"))
                    })?;
            budget.admit(input_bytes, imported.value().frame_count())?;
            catalog.complete(&ticket, Ok(imported))?;
        }
        let reload = super::audio_reload::AudioReload::new(
            project,
            project.audio_worker(rate, recipes.clone())?,
            recipes,
            &catalog,
        )?;
        Ok(Some(Self {
            reload: Some(reload),
            catalog,
            runtime: SceneAudioRuntime::new(rate, 128, 16)?,
            output,
            offline_output: None,
            rate,
            remainder: 0,
            frames: 0,
            peak: 0.,
        }))
    }
    pub(super) fn poll_reload(&mut self, scene: &SceneGraph) -> Result<(), EditorError> {
        if let Some(reload) = &mut self.reload {
            reload.poll(&mut self.catalog)?;
        }
        // Polling is a non-Doppler baseline reconciliation; `advance` supplies
        // the frame's elapsed time below so Doppler derives motion from it.
        synchronize_audio_assets(
            &mut self.runtime,
            &extract_scene_audio(scene, 128)?,
            &self.catalog,
        )
        .map_err(Into::into)
    }
    pub(super) fn close(mut self) -> Vec<std::thread::JoinHandle<()>> {
        self.reload
            .take()
            .map_or_else(Vec::new, super::audio_reload::AudioReload::close)
    }
    pub(super) fn input_observations(
        &self,
        scene: &SceneGraph,
    ) -> Result<
        std::collections::BTreeMap<
            AssetId,
            Result<voxy_assets::InputSnapshot, voxy_assets::InputError>,
        >,
        EditorError,
    > {
        // Snapshot descriptors carry resolved `AudioLocalizedClip` assets;
        // authored `AudioSource.asset` may still hold the default-locale key.
        let snapshot = extract_scene_audio(scene, 128)?;
        let mut observations = std::collections::BTreeMap::new();
        for source in &snapshot.sources {
            for asset in &source.playback_assets {
                let publication = self
                    .catalog
                    .snapshot(&AssetId(asset.clone()))
                    .ok_or("missing packaged audio publication")?;
                for (id, input) in publication.inputs().observations() {
                    if observations
                        .get(id)
                        .is_some_and(|previous| previous != input)
                    {
                        return Err("inconsistent audio input revisions".into());
                    }
                    observations.insert(id.clone(), input.clone());
                }
            }
        }
        Ok(observations)
    }
    #[cfg(test)]
    pub(super) fn native_stats(&self) -> Option<voxy_audio_device::OutputStats> {
        self.output
            .as_ref()
            .map(|(connection, _)| connection.stats())
    }
    /// Preflights scene and playback grants before reconciliation or output.
    pub(super) fn advance_scoped(
        &mut self,
        access: voxy_scene::SceneSystemAccess<'_>,
        steps: usize,
    ) -> Result<(), EditorError> {
        access.require_write("audio.playback")?;
        self.advance(access.read()?, steps)
    }
    pub(super) fn advance(&mut self, scene: &SceneGraph, steps: usize) -> Result<(), EditorError> {
        let elapsed_seconds = steps as f64 * crate::scene_limits::SIMULATION.fixed_step;
        synchronize_audio_assets_at(
            &mut self.runtime,
            &extract_scene_audio(scene, 128)?,
            &self.catalog,
            elapsed_seconds,
        )?;
        // A callback may report failure after the host's last poll. Do not
        // advance the mixer into the failed stream while its prefix is captured.
        if self.output_connection().is_some_and(|connection| {
            connection.stats().errors != 0
                || !connection.sender().is_connected()
                || connection.sender().is_frozen()
        }) {
            return Ok(());
        }
        let (budget, remainder) = self.checkpoint_clock().sample_budget(steps)?;
        self.remainder = remainder;
        if let Some((connection, pump)) = &mut self.output {
            let report = pump.pump_realtime(connection.sender(), budget, |block| {
                self.runtime.render(block);
                self.frames = self.frames.saturating_add(block.len() as u64);
                self.peak = block
                    .iter()
                    .flatten()
                    .fold(self.peak, |peak, sample| peak.max(sample.abs()));
            });
            // A receiver can disappear between preflight and submission.
            // Session polling will recover its queue and the unsent pump suffix.
            if report.stop == Some(voxy_audio_device::SubmitError::InvalidFrame) {
                return Err("native audio output failed".into());
            }
            return Ok(());
        }
        let mut output = [[0.; 2]; 800];
        let consumed = self
            .offline_output
            .as_mut()
            .map_or(0, |output| output.discard_frames(budget));
        let mut remaining = budget - consumed;
        while remaining != 0 {
            let count = remaining.min(output.len());
            let block = &mut output[..count];
            self.runtime.render(block);
            self.frames = self.frames.saturating_add(count as u64);
            remaining -= count;
            self.peak = block
                .iter()
                .flatten()
                .fold(self.peak, |peak, sample| peak.max(sample.abs()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn conflicting_imports_fail_before_opening_audio_files() {
        let temp = crate::project_prefab_tests::Temp::new();
        let project = AuthoringProject::new(&temp.0, &crate::InputRecipe::Direct).unwrap();
        let mut scene = SceneGraph::new(2);
        for import_settings in [None, Some("strict.json".to_owned())] {
            let owner = scene.spawn(None, Default::default()).unwrap();
            scene.set_active(owner, import_settings.is_none()).unwrap();
            scene
                .insert_component(
                    owner,
                    voxy_gameplay::AudioSource {
                        asset: "missing.wav".into(),
                        import_settings,
                        bus: 0,
                        gain: 1.,
                        looping: false,
                        spatial: false,
                        near: 0.,
                        far: 5.,
                        reverb_send: 1.0,
                        ..Default::default()
                    },
                )
                .unwrap();
        }
        assert!(
            recipes(&scene)
                .unwrap_err()
                .to_string()
                .contains("conflicting audio settings")
        );
        assert!(
            AudioPlay::prepare(&scene, &project, None)
                .is_err_and(|e| e.to_string().contains("conflicting audio settings"))
        );
    }
    #[test]
    fn scoped_audio_denial_preserves_counters_and_scene() {
        use voxy_scene::{SchedulePlan, SystemAccess, SystemSpec, Transform};
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let mut audio = AudioPlay {
            catalog: AssetCatalog::new(128, 128).unwrap(),
            runtime: SceneAudioRuntime::new(48000, 128, 16).unwrap(),
            reload: None,
            output: None,
            offline_output: None,
            rate: 48000,
            remainder: 0,
            frames: 0,
            peak: 0.,
        };
        for grants in [
            vec![("scene", false)],
            vec![("scene", false), ("audio.playback", false)],
            vec![("audio.playback", true)],
        ] {
            let plan = SchedulePlan::build(
                &[SystemSpec {
                    name: "audio.advance".into(),
                    phase: 0,
                    after: vec![],
                    access: grants
                        .into_iter()
                        .map(|(resource, write)| SystemAccess {
                            resource: resource.into(),
                            write,
                        })
                        .collect(),
                }],
                1,
            )
            .unwrap();
            assert!(
                plan.run_scene(&mut scene, |_, access| audio.advance_scoped(access, 1))
                    .is_err()
            );
            assert_eq!(audio.frames, 0);
            assert_eq!(audio.peak, 0.);
            assert_eq!(audio.remainder, 0);
            assert!(scene.active_in_hierarchy(owner).unwrap());
        }
        schedule()
            .unwrap()
            .run_scene(&mut scene, |_, access| {
                assert!(access.read().is_ok());
                audio.advance_scoped(access, 1)
            })
            .unwrap();
        assert_eq!(audio.frames, 800);
        assert!(scene.active_in_hierarchy(owner).unwrap());
    }
    #[test]
    fn play_advance_wires_elapsed_frame_dt_into_doppler() {
        let temp = crate::project_prefab_tests::Temp::new();
        std::fs::write(
            temp.0.join("tone.wav"),
            crate::audio_session::checkpoint::tests::wav(),
        )
        .unwrap();
        let project = AuthoringProject::new(&temp.0, &crate::InputRecipe::Direct).unwrap();
        let mut scene = SceneGraph::new(2);
        let listener = scene.spawn(None, Default::default()).unwrap();
        scene
            .insert_component(listener, voxy_gameplay::AudioListener::default())
            .unwrap();
        let owner = scene
            .spawn(
                None,
                voxy_scene::Transform {
                    translation: glam::Vec3::new(10.0, 0.0, 0.0),
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                voxy_gameplay::AudioSource {
                    asset: "tone.wav".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 0.8,
                    looping: true,
                    spatial: true,
                    near: 1.0,
                    far: 100.0,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let mut play = AudioPlay::prepare(&scene, &project, None).unwrap().unwrap();
        // First 1/60 s frame establishes the position baseline with no shift.
        play.advance(&scene, 1).unwrap();
        assert_eq!(play.runtime.source_doppler_pitch(owner), Some(1.0));
        assert_eq!(play.runtime.source_velocity(owner), Some([0.0; 3]));
        // Move 0.1 m closer over the next 1/60 s frame: approaching (-6 m/s).
        scene
            .set_local(
                owner,
                voxy_scene::Transform {
                    translation: glam::Vec3::new(9.9, 0.0, 0.0),
                    ..Default::default()
                },
            )
            .unwrap();
        play.advance(&scene, 1).unwrap();
        let velocity = play.runtime.source_velocity(owner).unwrap();
        assert!((velocity[0] + 6.0).abs() < 0.05, "{velocity:?}");
        assert_eq!(velocity[1..], [0.0, 0.0]);
        assert!(play.runtime.source_doppler_pitch(owner).unwrap() > 1.0);
        assert!(play.runtime.source_pitch(owner).unwrap() > 1.0);
        // Stationary next frame resets Doppler to unit.
        play.advance(&scene, 1).unwrap();
        assert_eq!(play.runtime.source_doppler_pitch(owner), Some(1.0));
        assert_eq!(play.runtime.source_pitch(owner), Some(1.0));
        for worker in play.close() {
            worker.join().unwrap();
        }
    }
    fn paused_native_output() -> (
        voxy_audio_device::OutputDeviceWorker,
        voxy_audio_device::OutputConnection,
    ) {
        use std::time::{Duration, Instant};
        let mut worker = voxy_audio_device::OutputDeviceWorker::spawn(4096).unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        let connection = loop {
            if let Some(connection) = worker.poll().unwrap() {
                break connection;
            }
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        };
        worker.request_pause().unwrap();
        while worker.poll_paused().unwrap() != Some(true) {
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        (worker, connection)
    }

    #[test]
    #[ignore = "requires physical native stereo output"]
    fn failed_native_output_retains_pcm_prefix_and_reconnects_at_same_rate() {
        let (mut worker, connection) = paused_native_output();
        let temp = crate::project_prefab_tests::Temp::new();
        std::fs::write(
            temp.0.join("tone.wav"),
            crate::audio_session::checkpoint::tests::wav(),
        )
        .unwrap();
        let project = AuthoringProject::new(&temp.0, &crate::InputRecipe::Direct).unwrap();
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Default::default()).unwrap();
        scene
            .insert_component(
                owner,
                voxy_gameplay::AudioSource {
                    asset: "tone.wav".into(),
                    import_settings: None,
                    bus: 0,
                    gain: 0.8,
                    looping: true,
                    spatial: false,
                    near: 0.1,
                    far: 5.,
                    reverb_send: 1.0,
                    ..Default::default()
                },
            )
            .unwrap();
        let mut play = AudioPlay::prepare(&scene, &project, Some(connection.clone()))
            .unwrap()
            .unwrap();
        play.advance(&scene, 1).unwrap();
        let mut frozen = connection.sender().freeze_queue().unwrap();
        let before = play.capture_native_output(&mut frozen, 64 * 1024).unwrap();
        assert!(!before.queue.frames.is_empty());
        assert!(before.pump.cursor < before.pump.block.len());
        let frames = play.frames;
        let remainder = play.remainder;
        assert!(play.poll_offline_transition(&mut frozen).unwrap());
        assert!(play.output_connection().is_none());
        assert_eq!(play.offline_output.as_ref().unwrap().checkpoint(), before);
        assert_eq!((play.frames, play.remainder), (frames, remainder));
        worker.join().unwrap();
        drop(frozen);
        let (mut replacement, connection) = paused_native_output();
        assert!(play.poll_native_transition(&connection).unwrap());
        let mut frozen = connection.sender().freeze_queue().unwrap();
        assert_eq!(
            play.capture_native_output(&mut frozen, 64 * 1024).unwrap(),
            before
        );
        assert_eq!((play.frames, play.remainder), (frames, remainder));
        drop(frozen);
        play.advance(&scene, 3).unwrap();
        replacement.join().unwrap();
        assert!(play.frames > frames);
        for worker in play.close() {
            worker.join().unwrap();
        }
    }

    #[test]
    fn aggregate_input_and_pcm_admission_preserve_counters_on_rejection() {
        let mut budget = AudioBudget::default();
        budget.admit(8 * 1024 * 1024, 240_000).unwrap();
        budget.admit(8 * 1024 * 1024, 240_000).unwrap();
        let before = AudioBudget {
            input_bytes: budget.input_bytes,
            frames: budget.frames,
        };
        assert!(budget.admit(1, 0).is_err());
        assert_eq!(budget, before);
        assert!(budget.admit(0, 1).is_err());
        assert_eq!(budget, before);
        assert!(budget.admit(usize::MAX, 0).is_err());
        assert_eq!(budget, before);
    }

    #[test]
    fn provider_only_scene_plays_and_roundtrips_without_imported_clips() {
        use voxy_gameplay::{AudioSampleProviderElement, AudioSampleWaveform};
        use voxy_scene::ObjectId;
        let temp = crate::project_prefab_tests::Temp::new();
        let project = AuthoringProject::new(&temp.0, &crate::InputRecipe::Direct).unwrap();
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Default::default()).unwrap();
        scene
            .insert_component(
                owner,
                voxy_gameplay::AudioSource {
                    asset: String::new(),
                    spatial: false,
                    gain: 0.5,
                    looping: true,
                    reverb_send: 0.0,
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                AudioSampleProviderElement {
                    waveform: AudioSampleWaveform::Sine,
                    frequency_hz: 440.0,
                    duration_seconds: 0.02,
                    sample_rate_hz: 48_000,
                    amplitude: 0.5,
                },
            )
            .unwrap();
        let mut play = AudioPlay::prepare(&scene, &project, None).unwrap().unwrap();
        play.advance(&scene, 1).unwrap();
        assert!(play.runtime.source_has_voice(owner));
        assert_eq!(play.frames, 800);
        assert!(play.peak > 0.0);
        let saved = play
            .checkpoint_playback(
                |node| (node == owner).then(|| ObjectId("source".into())),
                1_000_000,
            )
            .unwrap();
        let json = saved.to_json(1_000_000).unwrap();
        assert!(json.contains("sample_provider"), "{json}");
        let restored =
            super::playback_checkpoint::AudioPlaybackCheckpoint::from_json(&json, 1_000_000)
                .unwrap();
        let prepared = restored
            .prepare(&scene, |id| (id.0 == "source").then_some(owner), 1_000_000)
            .unwrap();
        assert!(prepared.runtime.source_has_voice(owner));
        assert_eq!(
            prepared.runtime.source_time_samples(owner),
            play.runtime.source_time_samples(owner)
        );
        assert_eq!(prepared.runtime.source_clip_frames(owner), Some(960));
    }

    #[test]
    fn microphone_only_scene_plays_after_host_pcm_push_and_roundtrips() {
        use voxy_gameplay::AudioMicrophoneElement;
        use voxy_scene::ObjectId;
        let temp = crate::project_prefab_tests::Temp::new();
        let project = AuthoringProject::new(&temp.0, &crate::InputRecipe::Direct).unwrap();
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Default::default()).unwrap();
        scene
            .insert_component(
                owner,
                voxy_gameplay::AudioSource {
                    asset: String::new(),
                    spatial: false,
                    gain: 0.5,
                    looping: false,
                    reverb_send: 0.0,
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                AudioMicrophoneElement {
                    device: Some("host-mic-0".into()),
                    sample_rate_hz: 48_000,
                    buffer_seconds: 0.25,
                    looping: true,
                },
            )
            .unwrap();

        let mut play = AudioPlay::prepare(&scene, &project, None).unwrap().unwrap();
        play.advance(&scene, 1).unwrap();
        // No PCM yet: the microphone source is silent and has no voice.
        assert!(!play.runtime.source_has_voice(owner));
        assert_eq!(play.peak, 0.0);
        let silent_frames = play.frames;

        // The host pushes captured PCM; the next held tick builds the clip and
        // plays it through the normal voice path.
        play.runtime
            .push_microphone_pcm(owner, &[0.5, -0.5, 0.25])
            .unwrap();
        play.advance(&scene, 1).unwrap();
        assert!(play.runtime.source_has_voice(owner));
        assert_eq!(play.runtime.source_clip_frames(owner), Some(3));
        assert_eq!(play.frames, silent_frames + 800);
        assert!(play.peak > 0.0);

        let saved = play
            .checkpoint_playback(
                |node| (node == owner).then(|| ObjectId("mic-source".into())),
                1_000_000,
            )
            .unwrap();
        let json = saved.to_json(1_000_000).unwrap();
        assert!(json.contains("\"microphone\":{"), "{json}");
        assert!(!json.contains("voxy-microphone"), "{json}");
        let restored =
            super::playback_checkpoint::AudioPlaybackCheckpoint::from_json(&json, 1_000_000)
                .unwrap();
        let prepared = restored
            .prepare(
                &scene,
                |id| (id.0 == "mic-source").then_some(owner),
                1_000_000,
            )
            .unwrap();
        let mut restored = AudioPlay {
            catalog: prepared.catalog,
            runtime: prepared.runtime,
            reload: None,
            output: None,
            offline_output: prepared.offline_output,
            rate: 48_000,
            remainder: 0,
            frames: 0,
            peak: 0.0,
        };
        restored.restore_clock(&prepared.clock).unwrap();
        // The PCM buffer is transient: restore yields a silent source that
        // accepts fresh host PCM and plays again.
        assert!(!restored.runtime.source_has_voice(owner));
        assert_eq!(
            restored.runtime.source_microphone_buffer_frames(owner),
            Some(0)
        );
        restored
            .runtime
            .push_microphone_pcm(owner, &[0.25, 0.25])
            .unwrap();
        restored.advance(&scene, 1).unwrap();
        assert!(restored.runtime.source_has_voice(owner));
        assert_eq!(restored.runtime.source_clip_frames(owner), Some(2));
        assert!(restored.peak > 0.0);
    }
}

#[path = "audio_clock_checkpoint.rs"]
mod clock_checkpoint;
#[allow(unused_imports)]
pub(super) use clock_checkpoint::AudioClockCheckpoint;

#[path = "audio_playback_checkpoint.rs"]
pub(super) mod playback_checkpoint;

#[path = "audio_owner_checkpoint.rs"]
pub(crate) mod owner_checkpoint;
