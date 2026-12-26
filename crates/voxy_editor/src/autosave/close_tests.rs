use super::*;
use crate::project_prefab_tests::Temp;

#[cfg(unix)]
#[test]
fn redirected_cache_lock_and_sidecar_cannot_touch_another_project() {
    use std::{fs, os::unix::fs::symlink};
    let project = Temp::new();
    let other = Temp::new();
    let scene = project.0.join("main.scene.json");
    let cache = project.0.join(".voxy-cache");
    symlink(&other.0, &cache).unwrap();
    assert!(lock_authoring_file(&scene).is_err());
    assert_eq!(fs::read_dir(&other.0).unwrap().count(), 0);
    fs::remove_file(&cache).unwrap();
    fs::create_dir(&cache).unwrap();
    let key = blake3::hash(b"main.scene.json").to_hex();
    let lock = cache.join(format!("authoring-{key}.lock"));
    let external = other.0.join("unexpected");
    symlink(&external, &lock).unwrap();
    assert!(lock_authoring_file(&scene).is_err());
    assert!(!external.exists());
    fs::remove_file(lock).unwrap();
    fs::write(&external, b"other work").unwrap();
    let journal = autosave_path_for(&scene);
    symlink(&external, &journal).unwrap();
    let mut revision = JournalRevision::default();
    assert!(revision.observe(&journal, 4096).is_err());
    assert!(revision.lock(&scene).is_err());
    assert_eq!(fs::read_link(&journal).unwrap(), external);
    assert_eq!(fs::read(&external).unwrap(), b"other work");
}

#[test]
fn closing_before_deadline_preserves_latest_edit_and_clean_undo_removes_it() {
    let temp = Temp::new();
    let proj = crate::project::create(&temp.0.join("proj"), "LastEdit").unwrap();
    let scene_path = temp.0.join("proj/main.scene.json");
    let journal = autosave_path_for(&scene_path);
    let original = std::fs::read(&scene_path).unwrap();
    let mut first = App::from_project(&proj).unwrap();
    first.authoring.autosave.interval = Duration::from_hours(1);
    first.edit_key(KeyCode::KeyD).unwrap();
    first.flush_autosave_now().unwrap();
    first.edit_key(KeyCode::KeyD).unwrap();
    let latest = first.authoring_document().unwrap();
    assert_eq!(latest.objects.len(), 2);
    first.preserve_changes_on_close().unwrap();
    first.stop_workers().unwrap();
    assert_eq!(std::fs::read(&scene_path).unwrap(), original);
    let mut next = App::from_project(&proj).unwrap();
    next.edit_key(KeyCode::F11).unwrap();
    assert_eq!(next.authoring_document().unwrap(), latest);
    next.edit_key(KeyCode::KeyZ).unwrap();
    next.preserve_changes_on_close().unwrap();
    assert!(!journal.exists());
    next.stop_workers().unwrap();
}

#[test]
fn closing_during_play_preserves_authoring() {
    let temp = Temp::new();
    let proj = crate::project::create(&temp.0.join("proj"), "StopDuringPlay").unwrap();
    let mut app = App::from_project(&proj).unwrap();
    app.edit_key(KeyCode::KeyD).unwrap();
    let before = app.authoring_document().unwrap();
    app.toggle_play().unwrap();
    assert!(app.play.playing.is_some());
    app.tick().unwrap();
    app.preserve_changes_on_close().unwrap();
    app.stop_workers().unwrap();
    let mut reopened = App::from_project(&proj).unwrap();
    reopened.recover_autosave().unwrap();
    assert_eq!(reopened.authoring_document().unwrap(), before);
    reopened.stop_workers().unwrap();
}

#[test]
fn another_window_cannot_replace_delete_or_recover_a_newer_autosave() {
    let temp = Temp::new();
    let proj = crate::project::create(&temp.0.join("proj"), "TwoWindows").unwrap();
    let path = temp.0.join("proj/main.scene.json");
    let journal = autosave_path_for(&path);
    let original = std::fs::read(&path).unwrap();
    let mut writer = App::from_project(&proj).unwrap();
    let mut other = App::from_project(&proj).unwrap();
    writer.edit_key(KeyCode::KeyD).unwrap();
    writer.flush_autosave_now().unwrap();
    let snapshot = std::fs::read(&journal).unwrap();
    other.preserve_changes_on_close().unwrap();
    assert_eq!(std::fs::read(&journal).unwrap(), snapshot);
    other.edit_key(KeyCode::KeyD).unwrap();
    assert!(other.preserve_changes_on_close().is_err());
    assert!(other.save_authoring().is_err());
    assert_eq!(std::fs::read(&journal).unwrap(), snapshot);
    other.stop_workers().unwrap();

    let mut stale = App::from_project(&proj).unwrap();
    assert!(stale.authoring.autosave.pending_recovery.is_some());
    writer.edit_key(KeyCode::KeyD).unwrap();
    writer.preserve_changes_on_close().unwrap();
    let latest = std::fs::read(&journal).unwrap();
    assert_ne!(latest, snapshot);
    assert!(stale.recover_autosave().is_err());
    assert!(stale.discard_autosave().is_err());
    assert!(stale.authoring.autosave.pending_recovery.is_some());
    stale.preserve_changes_on_close().unwrap();
    assert_eq!(std::fs::read(&journal).unwrap(), latest);
    assert_eq!(std::fs::read(&path).unwrap(), original);
    stale.stop_workers().unwrap();
    writer.stop_workers().unwrap();
}

#[test]
fn unreadable_recovery_is_never_silently_overwritten() {
    let temp = Temp::new();
    let proj = crate::project::create(&temp.0.join("proj"), "Corrupt").unwrap();
    let path = temp.0.join("proj/main.scene.json");
    let journal = autosave_path_for(&path);
    std::fs::write(&journal, b"partial").unwrap();
    let mut app = App::from_project(&proj).unwrap();
    app.authoring.autosave.interval = Duration::ZERO;
    app.preserve_changes_on_close().unwrap();
    app.edit_key(KeyCode::KeyD).unwrap();
    app.poll_autosave();
    assert!(app.flush_autosave_now().is_err());
    assert!(app.save_authoring().is_err());
    assert!(app.preserve_changes_on_close().is_err());
    assert_eq!(std::fs::read(&journal).unwrap(), b"partial");
    app.discard_autosave().unwrap();
    app.preserve_changes_on_close().unwrap();
    assert!(serde_json::from_slice::<AutosaveJournal>(&std::fs::read(journal).unwrap()).is_ok());
    app.stop_workers().unwrap();
}
