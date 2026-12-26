//! Portable games use the editor's normal Play session with a fresh scene
//! allocation and the standalone save participant codecs. The authoring
//! document, project worker leases and GPU resources never cross the wire.
//! Offline audio mixes in fixed 1/60 s steps and uses the same elapsed-time
//! synchronization/pitch path as editor Play, the native player and the web
//! host, so position-derived Doppler and audio RMS match the other hosts.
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
const STEPS_PER_SECOND: f64 = 60.0;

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
        self.play.triggers_2d = Some(voxy_gameplay::Scene2dTriggerTracker::new(
            &self.scene,
            voxy_gameplay::MAX_TRIGGER_PAIRS_2D,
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
        let elapsed_seconds = steps as f64 / STEPS_PER_SECOND;
        let runtime = if let Some(play) = audio {
            if play.output_connection().is_some() || play.sample_rate() != RATE {
                return Err("portable Play requires offline 48 kHz audio".into());
            }
            let resolve = |id: &str| {
                play.catalog
                    .snapshot(&voxy_assets::AssetId(id.to_owned()))
                    .map(|clip| clip.value().clone())
                    .ok_or_else(|| "missing portable audio source".into())
            };
            if steps == 0 {
                play.runtime.synchronize(&snapshot, resolve)?;
            } else {
                play.runtime
                    .synchronize_at(&snapshot, elapsed_seconds, resolve)?;
            }
            &mut play.runtime
        } else {
            if steps == 0 {
                self.silent
                    .synchronize(&snapshot, |_| Err("missing Play mixer".into()))?;
            } else {
                self.silent
                    .synchronize_at(&snapshot, elapsed_seconds, |_| {
                        Err("missing Play mixer".into())
                    })?;
            }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_prefab_tests::Temp;
    use glam::Vec3;
    use std::path::PathBuf;
    use voxy_gameplay::{AudioSource, VOXEL_OCCLUSION_DB_PER_SOLID_VOXEL};
    use voxy_scene::Transform;

    fn audio_project(
        listener: [f32; 3],
        source: [f32; 3],
        voxel: Option<[f32; 3]>,
    ) -> std::result::Result<(Temp, PathBuf), Box<dyn std::error::Error>> {
        let temp = Temp::new();
        let project = crate::project::create(&temp.0.join("game"), "portable audio")?;
        let root = project.parent().ok_or("missing project root")?;
        std::fs::write(
            root.join("tone.wav"),
            crate::audio_session::checkpoint::tests::wav(),
        )?;
        std::fs::write(
            root.join("assets.json"),
            br#"{"version":1,"assets":[{"asset":"interface","source":"fonts/axis.ttf"},{"asset":"tone.wav","source":"tone.wav"}]}"#,
        )?;
        let mut objects = vec![
            serde_json::json!({
                "id": "listener", "parent": null, "name": "Listener", "active": true,
                "translation": listener, "rotation": [0.0, 0.0, 0.0, 1.0], "scale": [1.0, 1.0, 1.0],
                "components": {"game.audio-listener.v1": {}}
            }),
            serde_json::json!({
                "id": "source", "parent": null, "name": "Source", "active": true,
                "translation": source, "rotation": [0.0, 0.0, 0.0, 1.0], "scale": [1.0, 1.0, 1.0],
                "components": {"game.audio-source.v1": {
                    "asset": "tone.wav", "bus": 0, "gain": 0.8, "looping": true,
                    "spatial": true, "near": 1.0, "far": 100.0
                }}
            }),
        ];
        if let Some(center) = voxel {
            objects.push(serde_json::json!({
                "id": "voxel-wall", "parent": null, "name": "Voxel Wall", "active": true,
                "translation": center, "rotation": [0.0, 0.0, 0.0, 1.0], "scale": [1.0, 1.0, 1.0],
                "components": {"game.voxel-cell.v1": {}, "game.box.v1": {"half_extents": [0.5, 0.5, 0.5]}}
            }));
        }
        std::fs::write(
            root.join("main.scene.json"),
            serde_json::to_vec(&serde_json::json!({"version": 1, "objects": objects}))?,
        )?;
        Ok((temp, project))
    }

    fn node<T: std::any::Any + Send + Sync>(game: &HeadlessGame) -> Result<voxy_scene::NodeId> {
        game.app
            .scene
            .components::<T>()
            .next()
            .map(|(node, _)| node)
            .ok_or_else(|| "missing component node".into())
    }

    fn move_source(game: &mut HeadlessGame, position: [f32; 3]) -> Result<()> {
        let source = node::<AudioSource>(game)?;
        game.app.scene.set_local(
            source,
            Transform {
                translation: Vec3::from_array(position),
                ..Transform::default()
            },
        )?;
        Ok(())
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers the moving-source pitch curve, slot RMS/motion state and bit-exact continuation in one project fixture"
    )]
    fn portable_play_derives_doppler_curve_and_restores_checkpoint_exactly()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        let (_temp, project) = audio_project([0.0, 0.0, 0.0], [10.0, 0.0, 0.0], None)?;
        let mut original = HeadlessGame::portable_project(&project, None)?;
        assert!(original.app.audio.play().is_some());
        let source = node::<AudioSource>(&original)?;
        // Baseline frame: no motion, unit Doppler.
        original.advance(1.0 / 60.0)?;
        assert_eq!(
            original
                .app
                .audio
                .play()
                .unwrap()
                .runtime
                .source_doppler_pitch(source),
            Some(1.0)
        );
        assert_eq!(
            original
                .app
                .audio
                .play()
                .unwrap()
                .runtime
                .source_velocity(source),
            Some([0.0; 3])
        );
        // Move the source 0.1 m toward the listener every fixed 1/60 s step:
        // -6 m/s approaching, matching editor/native/web elapsed-time Doppler.
        for step in 0..6 {
            let x = 10.0 - 0.1 * (step + 1) as f32;
            move_source(&mut original, [x, 0.0, 0.0])?;
            original.advance(1.0 / 60.0)?;
            let runtime = &original.app.audio.play().unwrap().runtime;
            let pitch = runtime.source_doppler_pitch(source).unwrap();
            let target = voxy_gameplay::compute_doppler_pitch_shift(
                [x, 0.0, 0.0],
                [-6.0, 0.0, 0.0],
                [0.0; 3],
                [0.0; 3],
                343.0,
            );
            assert!(
                (pitch - target).abs() < 1e-5,
                "portable pitch {pitch} vs editor/native/web target {target}"
            );
            assert!(pitch > 1.0);
            let velocity = runtime.source_velocity(source).unwrap();
            assert!((velocity[0] + 6.0).abs() < 0.05, "{velocity:?}");
        }
        // Mid-run portable checkpoint carries RMS, audio motion baseline and
        // Doppler state; the decoded slot matches the live transfer RMS.
        let checkpoint = original.portable_checkpoint()?;
        let slot = Slot::decode(&checkpoint)?;
        let value = serde_json::to_value(&slot)?;
        let saved_rms = f64::from_bits(value["rms"].as_u64().ok_or("missing rms")?);
        assert!(saved_rms > 0.0, "portable audio RMS {saved_rms}");
        assert!(value.get("audio").is_some_and(|audio| !audio.is_null()));
        assert_eq!(
            saved_rms.to_bits(),
            original.app.portable.as_ref().unwrap().rms.to_bits()
        );
        let checkpoint_pitch = original
            .app
            .audio
            .play()
            .unwrap()
            .runtime
            .source_doppler_pitch(source)
            .unwrap();
        let mut restored = HeadlessGame::portable_project(&project, Some(&checkpoint))?;
        let restored_source = node::<AudioSource>(&restored)?;
        let restored_runtime = &restored.app.audio.play().unwrap().runtime;
        assert_eq!(
            restored_runtime.source_doppler_pitch(restored_source),
            Some(checkpoint_pitch)
        );
        assert_eq!(
            restored.app.portable.as_ref().unwrap().rms.to_bits(),
            saved_rms.to_bits()
        );
        // Continue both sessions through the same approaching motion: Doppler
        // pitch, audio RMS and the final checkpoint stay bit-exact.
        for step in 0..5 {
            let x = 9.4 - 0.1 * (step + 1) as f32;
            move_source(&mut original, [x, 0.0, 0.0])?;
            original.advance(1.0 / 60.0)?;
            move_source(&mut restored, [x, 0.0, 0.0])?;
            restored.advance(1.0 / 60.0)?;
            let a = original
                .app
                .audio
                .play()
                .unwrap()
                .runtime
                .source_doppler_pitch(source)
                .unwrap();
            let b = restored
                .app
                .audio
                .play()
                .unwrap()
                .runtime
                .source_doppler_pitch(restored_source)
                .unwrap();
            assert_eq!(a.to_bits(), b.to_bits(), "continuation pitch {step}");
            let target = voxy_gameplay::compute_doppler_pitch_shift(
                [x, 0.0, 0.0],
                [-6.0, 0.0, 0.0],
                [0.0; 3],
                [0.0; 3],
                343.0,
            );
            assert!(
                (a - target).abs() < 1e-5,
                "continuation target {a} vs {target}"
            );
            assert_eq!(
                original.app.portable.as_ref().unwrap().rms.to_bits(),
                restored.app.portable.as_ref().unwrap().rms.to_bits(),
                "continuation RMS {step}"
            );
        }
        assert_eq!(
            original.portable_checkpoint()?,
            restored.portable_checkpoint()?
        );
        original.stop()?;
        restored.stop()?;
        Ok(())
    }

    #[test]
    fn portable_play_applies_scene_voxel_occlusion_and_restores_cutoff()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        let (_temp, project) =
            audio_project([0.5, 0.5, 0.5], [4.5, 0.5, 4.5], Some([2.5, 0.5, 2.5]))?;
        let mut game = HeadlessGame::portable_project(&project, None)?;
        let source = node::<AudioSource>(&game)?;
        let expected = 10.0_f32.powf(-VOXEL_OCCLUSION_DB_PER_SOLID_VOXEL / 20.0);
        let runtime = &game.app.audio.play().unwrap().runtime;
        assert!(
            (runtime.source_occlusion(source).unwrap() - expected).abs() < 1e-5,
            "portable voxel occlusion {:?} vs {expected}",
            runtime.source_occlusion(source)
        );
        let cutoff = runtime.source_lowpass(source).unwrap();
        let cache_before = voxy_gameplay::voxel_snapshot_cache_stats();
        game.advance(1.0 / 60.0)?;
        let cache_after = voxy_gameplay::voxel_snapshot_cache_stats();
        assert_eq!(
            cache_after.builds, cache_before.builds,
            "unchanged voxel cells must reuse the cross-tick snapshot"
        );
        assert!(cache_after.reuses > cache_before.reuses);
        let checkpoint = game.portable_checkpoint()?;
        game.advance(1.0 / 60.0)?;
        let mut restored = HeadlessGame::portable_project(&project, Some(&checkpoint))?;
        let restored_source = node::<AudioSource>(&restored)?;
        // Derived occlusion is scene-owned; saved cutoff continues until sync
        // and the next fixed step re-derives the voxel+static combined gain.
        assert_eq!(
            restored
                .app
                .audio
                .play()
                .unwrap()
                .runtime
                .source_occlusion(restored_source),
            Some(1.0)
        );
        assert!(
            (restored
                .app
                .audio
                .play()
                .unwrap()
                .runtime
                .source_lowpass(restored_source)
                .unwrap()
                - cutoff)
                .abs()
                < 1e-3
        );
        restored.advance(1.0 / 60.0)?;
        assert!(
            (restored
                .app
                .audio
                .play()
                .unwrap()
                .runtime
                .source_occlusion(restored_source)
                .unwrap()
                - expected)
                .abs()
                < 1e-5
        );
        assert_eq!(game.portable_checkpoint()?, restored.portable_checkpoint()?);
        game.stop()?;
        restored.stop()?;
        Ok(())
    }

    fn navigation_project() -> std::result::Result<(Temp, PathBuf), Box<dyn std::error::Error>> {
        let temp = Temp::new();
        let project = crate::project::create(&temp.0.join("nav-game"), "portable navigation")?;
        let root = project.parent().ok_or("missing project root")?;
        std::fs::write(
            root.join("main.scene.json"),
            serde_json::to_vec(&serde_json::json!({
                "version": 1,
                "objects": [
                    {
                        "id": "floor", "parent": null, "name": "Floor", "active": true,
                        "translation": [2.5, -0.25, 0.5], "rotation": [0.0, 0.0, 0.0, 1.0],
                        "scale": [1.0, 1.0, 1.0],
                        "components": {"game.box.v1": {"half_extents": [2.5, 0.25, 0.5]}}
                    },
                    {
                        "id": "body", "parent": null, "name": "Body", "active": true,
                        "translation": [0.5, 0.1, 0.5], "rotation": [0.0, 0.0, 0.0, 1.0],
                        "scale": [1.0, 1.0, 1.0],
                        "components": {
                            "game.character.v1": {
                                "half_extents": [0.1, 0.1, 0.1], "speed": 2.0,
                                "gravity": -9.8, "jump_speed": 3.0
                            },
                            "game.npc-destination.v1": {
                                "origin": [0.0, 0.0], "cells": [5, 1], "cell_size": 1.0,
                                "floor_y": [-0.1, 0.2], "max_step_height": 0.02,
                                "max_slope_tan": 0.6, "min_clearance": 0.4,
                                "goal": [4.5, 0.5]
                            },
                            "game.nav-agent.v1": {
                                "speed": 3.0, "acceleration": 6.0, "angular_speed": 0.0
                            }
                        }
                    }
                ]
            }))?,
        )?;
        Ok((temp, project))
    }

    #[test]
    fn portable_play_restores_nav_agent_follower_acceleration_tick_for_tick()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        let (_temp, project) = navigation_project()?;
        let mut original = HeadlessGame::portable_project(&project, None)?;
        assert!(original.app.play.navigation.has_agent_followers());
        let body = node::<voxy_gameplay::CharacterBody>(&original)?;
        for _ in 0..12 {
            original.advance(1.0 / 60.0)?;
        }
        let before = original
            .app
            .play
            .navigation
            .follower_progress(body)
            .ok_or("missing original staged follower")?;
        assert!(
            before.current_speed > 0.5 && before.current_speed < 3.0,
            "acceleration must be in flight at capture: {before:?}"
        );
        assert!(!before.route_completed);
        let checkpoint = original.portable_checkpoint()?;
        let slot = Slot::decode(&checkpoint)?;
        let value = serde_json::to_value(&slot)?;
        assert_eq!(
            value["navigation_followers"].as_array().map(Vec::len),
            Some(1),
            "portable slot must persist per-follower state"
        );

        let mut restored = HeadlessGame::portable_project(&project, Some(&checkpoint))?;
        let restored_body = node::<voxy_gameplay::CharacterBody>(&restored)?;
        let restored_before = restored
            .app
            .play
            .navigation
            .follower_progress(restored_body)
            .ok_or("missing restored staged follower")?;
        assert_eq!(
            restored_before, before,
            "portable restore must keep cursor, speed and velocity bit-exactly"
        );
        assert_eq!(
            restored.app.scene.local(restored_body)?.translation,
            original.app.scene.local(body)?.translation
        );

        for tick in 0..200 {
            original.advance(1.0 / 60.0)?;
            restored.advance(1.0 / 60.0)?;
            let a = original.app.scene.local(body)?.translation;
            let b = restored.app.scene.local(restored_body)?.translation;
            assert_eq!(a, b, "portable tick {tick} diverged: {a:?} vs {b:?}");
            assert_eq!(
                original.app.play.navigation.follower_progress(body),
                restored
                    .app
                    .play
                    .navigation
                    .follower_progress(restored_body),
                "portable follower state diverged at tick {tick}"
            );
        }
        let end = restored.app.scene.local(restored_body)?.translation;
        assert!(
            (end.x - 4.5).abs() < 0.05 && (end.z - 0.5).abs() < 0.05,
            "restored portable follower did not finish: {end:?}"
        );
        assert_eq!(
            original.portable_checkpoint()?,
            restored.portable_checkpoint()?,
            "continued portable slots must stay bit-identical"
        );
        original.stop()?;
        restored.stop()?;
        Ok(())
    }

    fn trigger_2d_project() -> Result<(Temp, PathBuf)> {
        let temp = Temp::new();
        let project = crate::project::create(&temp.0.join("trigger-2d"), "portable 2D trigger")?;
        let root = project.parent().ok_or("missing project root")?;
        std::fs::write(
            root.join("main.scene.json"),
            serde_json::to_vec(&serde_json::json!({
                "version": 1,
                "objects": [
                    {
                        "id": "trigger-2d", "parent": null, "name": "Trigger2D", "active": true,
                        "translation": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0, 1.0],
                        "scale": [1.0, 1.0, 1.0],
                        "components": {"game.box-trigger-2d.v1": {"half_extents": [0.5, 0.5]}}
                    },
                    {
                        "id": "body-2d", "parent": null, "name": "Body2D", "active": true,
                        "translation": [0.0, 1.0, 0.0], "rotation": [0.0, 0.0, 0.0, 1.0],
                        "scale": [1.0, 1.0, 1.0],
                        "components": {"game.rigid-body-2d.v1": {
                            "size": [0.5, 0.5], "mass": 1.0, "restitution": 0.0, "friction": 0.5
                        }}
                    }
                ]
            }))?,
        )?;
        Ok((temp, project))
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "portable 2D trigger slot roundtrip, continuation, legacy absence and tamper rejection share one fixture"
    )]
    fn portable_play_persists_2d_trigger_pairs_and_continuation()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        use voxy_gameplay::TriggerPhase;

        let (_temp, project) = trigger_2d_project()?;
        let mut original = HeadlessGame::portable_project(&project, None)?;
        let trigger = node::<voxy_gameplay::BoxTrigger2D>(&original)?;
        let body = node::<voxy_gameplay::RigidBody2D>(&original)?;
        let mut entered = false;
        for _ in 0..120 {
            original.advance(1.0 / 60.0)?;
            let events = &original.app.portable.as_ref().unwrap().events;
            if events
                .iter()
                .any(|event| event.phase == TriggerPhase::Enter)
            {
                entered = true;
                break;
            }
        }
        assert!(entered, "portable 2D body never entered its trigger");
        let events = &original.app.portable.as_ref().unwrap().events;
        assert_eq!(
            events.iter().map(|event| event.phase).collect::<Vec<_>>(),
            [TriggerPhase::Enter]
        );
        assert_eq!((events[0].trigger, events[0].collider), (trigger, body));
        assert!(
            original
                .app
                .play
                .triggers_2d
                .as_ref()
                .unwrap()
                .contains(trigger, body)
        );
        let checkpoint = original.portable_checkpoint()?;
        let slot = Slot::decode(&checkpoint)?;
        let value = serde_json::to_value(&slot)?;
        assert_eq!(
            value["triggers_2d"]["pairs"].as_array().map(Vec::len),
            Some(1),
            "portable slot must carry the active 2D trigger pair"
        );

        let mut restored = HeadlessGame::portable_project(&project, Some(&checkpoint))?;
        let restored_trigger = node::<voxy_gameplay::BoxTrigger2D>(&restored)?;
        let restored_body = node::<voxy_gameplay::RigidBody2D>(&restored)?;
        assert!(
            restored
                .app
                .play
                .triggers_2d
                .as_ref()
                .unwrap()
                .contains(restored_trigger, restored_body)
        );
        assert_eq!(restored.app.portable.as_ref().unwrap().events.len(), 1);
        original.advance(1.0 / 60.0)?;
        restored.advance(1.0 / 60.0)?;
        assert_eq!(
            original.app.portable.as_ref().unwrap().events.len(),
            1,
            "duplicate Enter after portable tick"
        );
        assert_eq!(
            restored.app.portable.as_ref().unwrap().events.len(),
            1,
            "duplicate Enter after portable restore"
        );
        let mut exited = false;
        for _ in 0..120 {
            original.advance(1.0 / 60.0)?;
            restored.advance(1.0 / 60.0)?;
            let a = original.app.portable.as_ref().unwrap().events.len();
            let b = restored.app.portable.as_ref().unwrap().events.len();
            if a == 2 && b == 2 {
                exited = true;
                break;
            }
        }
        assert!(exited, "portable 2D body never exited its trigger");
        let phases = |game: &HeadlessGame| {
            game.app
                .portable
                .as_ref()
                .unwrap()
                .events
                .iter()
                .map(|event| event.phase)
                .collect::<Vec<_>>()
        };
        assert_eq!(phases(&original), [TriggerPhase::Enter, TriggerPhase::Exit]);
        assert_eq!(phases(&restored), phases(&original));
        assert_eq!(
            original.portable_checkpoint()?,
            restored.portable_checkpoint()?,
            "continued portable 2D trigger slots must stay bit-identical"
        );

        // Legacy slot without `triggers_2d`: empty pair state, so the current
        // overlap enters again on the next update.
        let mut legacy_value = serde_json::to_value(Slot::decode(&checkpoint)?)?;
        legacy_value.as_object_mut().unwrap().remove("triggers_2d");
        let legacy_bytes = serde_json::from_value::<Slot>(legacy_value)?.encode()?;
        let mut legacy = HeadlessGame::portable_project(&project, Some(&legacy_bytes))?;
        assert!(legacy.app.play.triggers_2d.as_ref().unwrap().is_empty());
        legacy.advance(1.0 / 60.0)?;
        assert_eq!(
            legacy
                .app
                .portable
                .as_ref()
                .unwrap()
                .events
                .last()
                .map(|event| event.phase),
            Some(TriggerPhase::Enter)
        );

        // Tampered pair identities are rejected before a portable session is admitted.
        let mut tampered = serde_json::to_value(Slot::decode(&checkpoint)?)?;
        tampered["triggers_2d"]["pairs"] = serde_json::json!([["ghost", "body-2d"]]);
        let tampered_bytes = serde_json::from_value::<Slot>(tampered)?.encode()?;
        assert!(HeadlessGame::portable_project(&project, Some(&tampered_bytes)).is_err());

        original.stop()?;
        restored.stop()?;
        legacy.stop()?;
        Ok(())
    }
}
