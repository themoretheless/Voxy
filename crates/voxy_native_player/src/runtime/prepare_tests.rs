use super::*;
use crate::loader::{LoadedPlayerProject, build_player_registry};
use glam::Vec2;
use std::path::{Path, PathBuf};
use voxy_assets::{PROJECT_LAUNCH_SOURCE, PROJECT_PACKAGE_LIMITS, ResourcePackage, SourcePath};

const VIEWPORT: Vec2 = Vec2::new(960., 540.);

fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}

fn files(root: &Path, folder: &Path, out: &mut Vec<SourcePath>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(root, &path, out);
        } else if path.extension().is_none_or(|extension| extension != "md") {
            let relative = path.strip_prefix(root).unwrap().to_str().unwrap();
            out.push(SourcePath::new(relative.replace('\\', "/")).unwrap());
        }
    }
}

fn package(root: &Path) -> Vec<u8> {
    let mut sources = vec![SourcePath::new(PROJECT_LAUNCH_SOURCE).unwrap()];
    files(root, root, &mut sources);
    let package = ResourcePackage::capture(&sources, PROJECT_PACKAGE_LIMITS, |id, _| {
        if id.0 == PROJECT_LAUNCH_SOURCE {
            return Ok(br#"{"version":2,"project":"project.voxy"}"#.to_vec());
        }
        std::fs::read(root.join(&id.0)).map_err(|e| e.to_string())
    })
    .unwrap();
    package.value().to_bytes(PROJECT_PACKAGE_LIMITS).unwrap()
}

fn start_package(bytes: &[u8]) -> StandaloneRuntime {
    let registry = build_player_registry().unwrap();
    let project = LoadedPlayerProject::from_vpak_bytes(bytes, &registry).unwrap();
    StandaloneRuntime::start(registry, project, true).unwrap()
}

fn start_directory(root: &Path) -> StandaloneRuntime {
    let registry = build_player_registry().unwrap();
    let project = LoadedPlayerProject::open(root, &registry).unwrap();
    StandaloneRuntime::start(registry, project, true).unwrap()
}

fn step(runtime: &mut StandaloneRuntime, count: usize) {
    for _ in 0..count {
        runtime
            .advance(super::super::FIXED_DT, VIEWPORT, None)
            .unwrap();
    }
}

struct Dir(PathBuf);
impl Dir {
    fn copy(name: &str) -> Self {
        fn copy(from: &Path, to: &Path) {
            std::fs::create_dir_all(to).unwrap();
            for entry in std::fs::read_dir(from).unwrap() {
                let from = entry.unwrap().path();
                let to = to.join(from.file_name().unwrap());
                if from.is_dir() {
                    copy(&from, &to);
                } else {
                    std::fs::copy(&from, &to).unwrap();
                }
            }
        }
        let root = std::env::temp_dir().join(format!("voxy-prepare-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        copy(&example("reference-3d-action"), &root);
        Self(root)
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_prepared_scene_cannot_be_told_from_one_built_on_demand() {
    let mut whole = 0;
    for name in ["reference-3d-action", "reference-voxel-destruction"] {
        let bytes = package(&example(name));
        let mut prepared = start_package(&bytes);
        let mut plain = start_package(&bytes);
        let home = prepared.project.active_scene_path.clone();
        let away = targets(&prepared.project)
            .into_iter()
            .find(|scene| *scene != home)
            .unwrap();
        for scene in [&away, &home, &away, &home] {
            step(&mut prepared, 20);
            step(&mut plain, 20);
            Preparation::finish(&mut prepared);
            whole += usize::from(
                prepared
                    .preparation
                    .ready
                    .get(scene)
                    .is_some_and(|ready| ready.runtime.is_some()),
            );
            prepared.transition_to_scene(scene).unwrap();
            plain.transition_to_scene(scene).unwrap();
            assert_eq!(prepared.save_bytes().unwrap(), plain.save_bytes().unwrap());
            step(&mut prepared, 40);
            step(&mut plain, 40);
            assert_eq!(prepared.save_bytes().unwrap(), plain.save_bytes().unwrap());
        }
    }
    assert_eq!(whole, 8, "every change must have used a prepared scene");
}

#[test]
fn an_unfinished_scene_is_waited_for_and_a_cancelled_one_is_harmless() {
    let bytes = package(&example("reference-3d-action"));
    let mut runtime = start_package(&bytes);
    let home = runtime.project.active_scene_path.clone();
    let away = targets(&runtime.project)
        .into_iter()
        .find(|scene| *scene != home)
        .unwrap();
    runtime.prepare_ahead();
    for turn in 0..12 {
        // Leave at once: nothing, part or all of the work may be done.
        step(&mut runtime, turn % 3);
        let scene = if turn % 2 == 0 { &away } else { &home };
        runtime.transition_to_scene(scene).unwrap();
        assert_eq!(&runtime.project.active_scene_path, scene);
        assert_eq!(runtime.scene_transitions, turn as u64 + 1);
        assert!(runtime.project.packaged.is_some());
    }
}

#[test]
fn a_directory_scene_edited_after_preparation_is_read_again() {
    let dir = Dir::copy("edited");
    let mut runtime = start_directory(&dir.0);
    Preparation::finish(&mut runtime);
    let prepared = &runtime.preparation.ready["victory.scene.json"];
    assert!(prepared.runtime.is_none());
    let main = std::fs::read(dir.0.join("main.scene.json")).unwrap();
    std::fs::write(dir.0.join("victory.scene.json"), main).unwrap();
    let objects = runtime.project.loaded.graph.nodes().count();
    runtime.transition_to_scene("victory.scene.json").unwrap();
    assert_eq!(runtime.project.loaded.graph.nodes().count(), objects);
}

#[test]
fn a_broken_target_is_reported_only_when_the_player_goes_there() {
    let dir = Dir::copy("broken");
    std::fs::write(dir.0.join("victory.scene.json"), b"{").unwrap();
    let mut runtime = start_directory(&dir.0);
    Preparation::finish(&mut runtime);
    step(&mut runtime, 1);
    assert!(!runtime.preparation.ready.contains_key("victory.scene.json"));
    assert!(runtime.transition_to_scene("victory.scene.json").is_err());
    // The running scene survives, as without preparation.
    step(&mut runtime, 2);
}

#[test]
fn hosts_opt_in_and_a_reload_keeps_the_choice() {
    let dir = Dir::copy("choice");
    let mut runtime = start_directory(&dir.0);
    runtime.target.clone_from(&dir.0);
    step(&mut runtime, 2);
    assert!(runtime.preparation.thread.is_none());
    let bytes = runtime.save_bytes().unwrap();
    assert!(
        !runtime
            .reloaded_slot_bytes(&bytes)
            .unwrap()
            .preparation
            .enabled
    );
    runtime.prepare_ahead();
    assert!(
        runtime
            .reloaded_slot_bytes(&bytes)
            .unwrap()
            .preparation
            .enabled
    );
}

#[test]
fn a_ready_scene_keeps_its_resources_when_the_store_drops_them() {
    let root = example("reference-3d-action");
    for packaged in [false, true] {
        let mut runtime = if packaged {
            start_package(&package(&root))
        } else {
            start_directory(&root)
        };
        // Only the first scene has sound: prepare the way back to it.
        runtime.transition_to_scene("victory.scene.json").unwrap();
        runtime.resources = ResourceStore::default();
        Preparation::finish(&mut runtime);
        let ready = &runtime.preparation.ready["main.scene.json"];
        let wanted = ready.used.decoded_clips();
        assert!(!wanted.is_empty());
        // As if other scenes had filled the store.
        runtime.resources = ResourceStore::default();
        runtime.transition_to_scene("main.scene.json").unwrap();
        assert_eq!(runtime.audio_clips.len(), wanted.len());
        for clip in runtime.audio_clips.values() {
            assert!(wanted.iter().any(|ready| ready.shares_pcm(clip)));
        }
    }
}
