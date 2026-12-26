//! Periodic scene autosave sidecar journal and crash-recovery detection/restoration.

mod revision;
pub(crate) use revision::{JournalRevision, lock_authoring_file};

use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use voxy_scene::{
    ComponentRegistry, DocumentError, HistoryChangeToken, PrefabLimits, PrefabSceneDocument,
    SceneDocument, SceneHistory,
};

const JOURNAL_VERSION: u32 = 1;
const AUTOSAVE_SUFFIX: &str = ".voxy-autosave.json";

/// Returns the deterministic sidecar journal path for an authored `.scene.json` file.
#[must_use]
pub fn autosave_path_for(scene_path: &Path) -> PathBuf {
    let file_name = scene_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("scene.json");
    scene_path.with_file_name(format!("{file_name}{AUTOSAVE_SUFFIX}"))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum AutosavePayload {
    Plain {
        document: SceneDocument,
    },
    Composed {
        source: PrefabSceneDocument,
        expanded: SceneDocument,
        dependencies: BTreeMap<String, PrefabSceneDocument>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AutosaveJournal {
    pub version: u32,
    pub scene_file_name: String,
    pub base_scene_blake3: Option<String>,
    pub saved_at_unix_ms: u64,
    pub payload: AutosavePayload,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PendingCrashRecovery {
    pub journal_path: PathBuf,
    pub journal: AutosaveJournal,
    pub base_matches_disk: bool,
}

impl PendingCrashRecovery {
    #[must_use]
    pub fn document(&self) -> &SceneDocument {
        match &self.journal.payload {
            AutosavePayload::Plain { document } => document,
            AutosavePayload::Composed { expanded, .. } => expanded,
        }
    }

    #[must_use]
    pub fn object_count(&self) -> usize {
        self.document().objects.len()
    }

    #[must_use]
    pub fn is_prefab_composed(&self) -> bool {
        matches!(self.journal.payload, AutosavePayload::Composed { .. })
    }
}

#[derive(Debug)]
pub(super) struct AutosaveState {
    pub revision: JournalRevision,
    checked_history_token: Option<HistoryChangeToken>,
    checked_content_digest: Option<[u8; 32]>,
    pub saved_content_digest: Option<[u8; 32]>,
    pub autosaved_history_token: Option<HistoryChangeToken>,
    pub last_autosave: Instant,
    pub interval: Duration,
    pub pending_recovery: Option<PendingCrashRecovery>,
    pub recovery_error: Option<String>,
}

impl Default for AutosaveState {
    fn default() -> Self {
        Self::from_env()
    }
}

impl AutosaveState {
    #[must_use]
    pub fn from_env() -> Self {
        let interval = std::env::var("VOXY_AUTOSAVE_INTERVAL_MS")
            .ok()
            .and_then(|raw| raw.parse::<u64>().ok())
            .map_or_else(
                || Duration::from_secs(5),
                |ms| Duration::from_millis(ms.clamp(10, 3_600_000)),
            );
        Self {
            revision: JournalRevision::default(),
            checked_history_token: None,
            checked_content_digest: None,
            saved_content_digest: None,
            autosaved_history_token: None,
            last_autosave: Instant::now(),
            interval,
            pending_recovery: None,
            recovery_error: None,
        }
    }
}

pub(crate) fn current_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
        })
}

pub(crate) fn file_blake3_hex(path: &Path, max_bytes: usize) -> Result<Option<String>, String> {
    use std::io::Read as _;
    if !path.is_file() {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| format!("open {}: {e}", path.display()))?
        .take((max_bytes + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("read {}: {e}", path.display()))?;
    if bytes.len() > max_bytes {
        return Err(format!("scene file exceeds {max_bytes} bytes"));
    }
    Ok(Some(blake3::hash(&bytes).to_hex().to_string()))
}

#[cfg(test)]
thread_local! {
    static DIGEST_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(crate) fn state_digest(history: Option<&SceneHistory>) -> Option<[u8; 32]> {
    let history = history?;
    #[cfg(test)]
    DIGEST_CALLS.with(|calls| calls.set(calls.get() + 1));
    let bytes = serde_json::to_vec(&(history.current(), history.metadata())).ok()?;
    Some(*blake3::hash(&bytes).as_bytes())
}

pub(crate) fn capture_payload(
    document: SceneDocument,
    metadata: &serde_json::Value,
    registry: &ComponentRegistry,
) -> Result<AutosavePayload, Box<dyn std::error::Error>> {
    if metadata.is_null() {
        return Ok(AutosavePayload::Plain { document });
    }
    let snapshot: prefab_authoring::AuthoredScene = serde_json::from_value(metadata.clone())?;
    let baseline =
        snapshot
            .source
            .instance_baseline(registry, scene_limits::PREFABS, |asset| {
                snapshot.dependencies.get(asset).cloned().ok_or_else(|| {
                    DocumentError::Invalid(format!("missing historical prefab {asset}"))
                })
            })?;
    let source =
        snapshot
            .source
            .capture_edits(&baseline, &document, registry, scene_limits::OBJECTS)?;
    let expanded =
        source
            .expand(registry, scene_limits::PREFABS, |asset| {
                snapshot.dependencies.get(asset).cloned().ok_or_else(|| {
                    DocumentError::Invalid(format!("missing historical prefab {asset}"))
                })
            })?
            .document;
    Ok(AutosavePayload::Composed {
        source,
        expanded,
        dependencies: snapshot.dependencies,
    })
}

fn scenes_equivalent_modulo_order(lhs: &SceneDocument, rhs: &SceneDocument) -> bool {
    if lhs == rhs {
        return true;
    }
    if lhs.version != rhs.version || lhs.objects.len() != rhs.objects.len() {
        return false;
    }
    let lhs_map: std::collections::BTreeMap<&ObjectId, &voxy_scene::SceneObject> =
        lhs.objects.iter().map(|obj| (&obj.id, obj)).collect();
    let rhs_map: std::collections::BTreeMap<&ObjectId, &voxy_scene::SceneObject> =
        rhs.objects.iter().map(|obj| (&obj.id, obj)).collect();
    lhs_map.len() == lhs.objects.len() && lhs_map == rhs_map
}

pub(crate) fn inspect_journal(
    revision: &mut JournalRevision,
    scene_path: &Path,
    registry: &ComponentRegistry,
    max_objects: usize,
    prefab_limits: PrefabLimits,
    max_bytes: usize,
) -> Result<Option<PendingCrashRecovery>, String> {
    let journal_path = autosave_path_for(scene_path);
    let Some(bytes) = revision.observe(&journal_path, max_bytes)? else {
        return Ok(None);
    };
    let text = std::str::from_utf8(&bytes).map_err(|e| format!("autosave UTF-8: {e}"))?;
    let journal: AutosaveJournal =
        serde_json::from_str(text).map_err(|e| format!("parse autosave: {e}"))?;
    if journal.version != JOURNAL_VERSION {
        return Err(format!("unsupported autosave version {}", journal.version));
    }
    match &journal.payload {
        AutosavePayload::Plain { document } => {
            document
                .load(registry, max_objects)
                .map_err(|e| format!("validate autosave scene: {e}"))?;
            if let Ok(disk_doc) =
                voxy_scene::read_scene_file_migrated(scene_path, max_bytes, registry)
                    .map(|(doc, _)| doc)
                && &disk_doc == document
            {
                revision.remove_observed(scene_path)?;
                return Ok(None);
            }
        }
        AutosavePayload::Composed {
            source,
            expanded,
            dependencies,
        } => {
            let reexpanded = source
                .expand(registry, prefab_limits, |asset| {
                    dependencies.get(asset).cloned().ok_or_else(|| {
                        DocumentError::Invalid(format!("missing autosave prefab {asset}"))
                    })
                })
                .map_err(|e| format!("expand autosave prefab scene: {e}"))?;
            if !scenes_equivalent_modulo_order(&reexpanded.document, expanded) {
                return Err("autosave composed scene does not match expanded snapshot".into());
            }
            expanded
                .load(registry, max_objects)
                .map_err(|e| format!("validate autosave composed scene: {e}"))?;
            if let Ok((disk_prefab, _)) =
                voxy_scene::read_prefab_scene_file_migrated(scene_path, max_bytes, registry)
                && &disk_prefab == source
            {
                revision.remove_observed(scene_path)?;
                return Ok(None);
            }
        }
    }
    let disk_digest = file_blake3_hex(scene_path, max_bytes)?;
    let base_matches_disk = journal.base_scene_blake3 == disk_digest;
    Ok(Some(PendingCrashRecovery {
        journal_path,
        journal,
        base_matches_disk,
    }))
}

impl App {
    /// The recovery journal and Save have different lifetimes. Writing the
    /// journal must never tell the user the scene on disk has been updated.
    pub(crate) fn scene_matches_save(&self) -> bool {
        let state = &self.authoring.autosave;
        state.saved_content_digest.is_some()
            && state.checked_content_digest == state.saved_content_digest
            && self.authoring.history.as_ref().is_some_and(|history| {
                state.checked_history_token.as_ref() == Some(&history.change_token())
            })
            && self.drag.is_none()
            && self.field.as_ref().is_none_or(|(_, text)| text.is_empty())
    }

    pub(crate) fn sync_saved_autosave_baseline(&mut self) {
        let token = self
            .authoring
            .history
            .as_ref()
            .map(SceneHistory::change_token);
        let digest = state_digest(self.authoring.history.as_ref());
        self.authoring
            .autosave
            .checked_history_token
            .clone_from(&token);
        self.authoring.autosave.checked_content_digest = digest;
        self.authoring.autosave.saved_content_digest = digest;
        self.authoring.autosave.autosaved_history_token = token;
        self.authoring.autosave.last_autosave = Instant::now();
    }

    pub(crate) fn detect_crash_recovery_on_open(&mut self) {
        self.authoring.autosave.revision = JournalRevision::default();
        self.authoring.autosave.pending_recovery = None;
        self.authoring.autosave.recovery_error = None;
        if self.standalone || self.model_package.is_some() {
            return;
        }
        let Some(scene_path) = &self.authoring.scene_path else {
            return;
        };
        match inspect_journal(
            &mut self.authoring.autosave.revision,
            scene_path,
            &self.authoring.authoring_project.registry,
            scene_limits::OBJECTS,
            scene_limits::PREFABS,
            scene_limits::DOCUMENT_BYTES,
        ) {
            Ok(recovery) => {
                self.authoring.autosave.pending_recovery = recovery;
                self.panel_cache = None;
            }
            Err(error) => {
                eprintln!("VOXY AUTOSAVE CORRUPT: {error}");
                self.authoring.autosave.recovery_error = Some(error);
                self.panel_cache = None;
            }
        }
    }

    pub(crate) fn poll_autosave(&mut self) {
        if self.standalone
            || self.model_package.is_some()
            || self.play.playing.is_some()
            || self.drag.is_some()
            || self.restore_barrier.is_some()
            || self.resource_checkpoint.is_some()
            || self.authoring.autosave.pending_recovery.is_some()
            || self.authoring.autosave.recovery_error.is_some()
            || self.smoke_deadline.is_some()
        {
            return;
        }
        let Some(scene_path) = self.authoring.scene_path.clone() else {
            return;
        };
        let Some(history) = &self.authoring.history else {
            return;
        };
        let current_token = history.change_token();
        let autosave = &mut self.authoring.autosave;
        if autosave.autosaved_history_token.as_ref() == Some(&current_token) {
            return;
        }
        // Undo can return to the saved document with a fresh history token.
        // Compare once per epoch, while still polling the write deadline below.
        if autosave.checked_history_token.as_ref() != Some(&current_token) {
            let current_digest = state_digest(Some(history));
            autosave.checked_history_token = Some(current_token.clone());
            autosave.checked_content_digest = current_digest;
            if current_digest.is_some() && current_digest == autosave.saved_content_digest {
                if let Err(error) = autosave.revision.remove_observed(&scene_path) {
                    eprintln!("VOXY AUTOSAVE CLEANUP FAILED: {error}");
                }
                autosave.autosaved_history_token = Some(current_token);
                autosave.last_autosave = Instant::now();
                return;
            }
        }
        if autosave.last_autosave.elapsed() < autosave.interval {
            return;
        }
        if let Err(error) = self.flush_autosave_now() {
            eprintln!("VOXY AUTOSAVE FAILED: {error}");
            self.authoring.autosave.last_autosave = Instant::now();
        }
    }

    // The journal belongs to the revision we edited. Reading the file again here
    // would silently adopt external changes made since that revision was loaded.
    fn autosave_base(&self, path: &Path) -> Result<Option<String>, Box<dyn std::error::Error>> {
        let digest = if let Some(revision) = &self.authoring.scene_revision {
            revision
                .digest_for(path)
                .ok_or("scene revision path changed")?
        } else if let Some(imported) = &self.authoring.authoring_source {
            let project = &self.authoring.authoring_project;
            let observed = imported.inputs().observations();
            // A deleted file can no longer be canonicalized. Prefer the captured
            // project-relative key and resolve aliases only when necessary.
            let direct = path
                .strip_prefix(project.root())
                .ok()
                .and_then(Path::to_str)
                .and_then(|p| SourcePath::new(p).ok())
                .and_then(|p| observed.get(&p.observation_id()));
            let snapshot = direct
                .or_else(|| {
                    let source = project.source_path(path).ok()?;
                    observed.get(&source.observation_id())
                })
                .and_then(|input| input.as_ref().ok())
                .ok_or("missing scene observation for autosave")?;
            blake3::Hash::from_bytes(snapshot.digest)
        } else {
            return Ok(None);
        };
        Ok(Some(digest.to_hex().to_string()))
    }

    /// Closing the editor must preserve the final authoring revision, even
    /// before the first timer tick or while a Play scene is installed.
    /// When the user closes the window, unlike after a failure, there is time to
    /// wait for sizes that are not in the files yet.
    pub(crate) fn prepare_close(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.play.playing.is_none() && self.parts_are_building() {
            self.report_edit_error(crate::app::part_sizes::STILL_BUILDING);
            return Err(crate::app::part_sizes::STILL_BUILDING.into());
        }
        self.preserve_changes_on_close()
    }

    pub(crate) fn preserve_changes_on_close(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.standalone || self.model_package.is_some() || self.authoring.scene_path.is_none() {
            return Ok(());
        }
        if self.inserting_model() {
            return Err("model is still importing, close again after it finishes".into());
        }
        self.finish_drag(true)?;
        let Some(history) = &self.authoring.history else {
            return Ok(());
        };
        let digest = state_digest(Some(history)).ok_or("failed to fingerprint scene")?;
        let autosave = &mut self.authoring.autosave;
        if Some(digest) == autosave.saved_content_digest {
            if autosave.pending_recovery.is_none()
                && autosave.recovery_error.is_none()
                && let Some(path) = &self.authoring.scene_path
            {
                autosave
                    .revision
                    .remove_observed(path)
                    .map_err(EditorError::from)?;
            }
            return Ok(());
        }
        self.flush_autosave_now()?;
        Ok(())
    }

    pub(crate) fn flush_autosave_now(
        &mut self,
    ) -> Result<Option<PathBuf>, Box<dyn std::error::Error>> {
        if self.standalone || self.model_package.is_some() {
            return Ok(None);
        }
        let Some(scene_path) = self.authoring.scene_path.clone() else {
            return Ok(None);
        };
        if self.authoring.autosave.pending_recovery.is_some()
            || self.authoring.autosave.recovery_error.is_some()
        {
            return Err("recover or discard the pending autosave first".into());
        }
        let history = self.authoring.history.as_ref().ok_or("missing history")?;
        let token = history.change_token();
        let edited = if self.play.playing.is_some() || self.drag.is_some() {
            history.current().clone()
        } else {
            self.authoring_document()?
        };
        let registry = &self.authoring.authoring_project.registry;
        let payload = capture_payload(edited, history.metadata(), registry)?;
        let base_scene_blake3 = self.autosave_base(&scene_path)?;
        let scene_file_name = scene_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("scene.json")
            .to_owned();
        let journal = AutosaveJournal {
            version: JOURNAL_VERSION,
            scene_file_name,
            base_scene_blake3,
            saved_at_unix_ms: current_unix_ms(),
            payload,
        };
        let written = self
            .authoring
            .autosave
            .revision
            .write(&scene_path, &journal, scene_limits::DOCUMENT_BYTES)
            .map_err(EditorError::from)?;
        self.authoring.autosave.autosaved_history_token = Some(token);
        self.authoring.autosave.last_autosave = Instant::now();
        Ok(Some(written))
    }

    pub(crate) fn recover_autosave(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.play.playing.is_some() {
            return Err("stop Play mode before recovering autosave".into());
        }
        self.finish_drag(false)?;
        let Some(recovery) = self.authoring.autosave.pending_recovery.as_ref() else {
            return Err("no pending crash recovery journal".into());
        };
        // Leave recovery pending even when a transient read error interrupts
        // the recheck. Otherwise a subsequent Save could erase the journal.
        let path = self
            .authoring
            .scene_path
            .as_deref()
            .ok_or("missing scene path")?;
        let _guard = self
            .authoring
            .autosave
            .revision
            .lock(path)
            .map_err(EditorError::from)?;
        if !recovery.base_matches_disk
            || autosave_path_for(path) != recovery.journal_path
            || file_blake3_hex(path, scene_limits::DOCUMENT_BYTES).map_err(EditorError::from)?
                != recovery.journal.base_scene_blake3
        {
            return Err(
                "scene file changed on disk since crash autosave; back up disk changes or click Discard"
                    .into(),
            );
        }
        let registry = self.authoring.authoring_project.registry.clone();
        let document = recovery.document().clone();
        let next_id = self.validate_authoring_document_policy(&document, true)?;
        match &recovery.journal.payload {
            AutosavePayload::Plain { document } => {
                self.authoring
                    .history
                    .as_mut()
                    .ok_or("missing history")?
                    .commit(document.clone(), &registry)?;
            }
            AutosavePayload::Composed {
                source,
                expanded,
                dependencies,
            } => {
                let metadata = serde_json::to_value(prefab_authoring::AuthoredScene {
                    source: source.clone(),
                    expanded: expanded.clone(),
                    dependencies: dependencies.clone(),
                })?;
                self.authoring
                    .history
                    .as_mut()
                    .ok_or("missing history")?
                    .commit_with_metadata(expanded.clone(), metadata, &registry)?;
            }
        }
        self.restore_authoring()?;
        self.authoring.next_object_id = self.authoring.next_object_id.max(next_id);
        let token = self
            .authoring
            .history
            .as_ref()
            .map(SceneHistory::change_token);
        self.authoring.autosave.autosaved_history_token = token;
        self.authoring.autosave.pending_recovery = None;
        self.authoring.autosave.recovery_error = None;
        self.panel_cache = None;
        if let Some(window) = &self.window {
            window.set_title("Voxy — crash autosave recovered");
        }
        Ok(())
    }

    pub(crate) fn discard_autosave(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(path) = &self.authoring.scene_path {
            let revision = &mut self.authoring.autosave.revision;
            revision
                .lock(path)
                .map_err(EditorError::from)?
                .remove(revision)
                .map_err(EditorError::from)?;
        }
        self.authoring.autosave.pending_recovery = None;
        self.authoring.autosave.recovery_error = None;
        self.panel_cache = None;
        self.update_edit_title();
        Ok(())
    }

    pub(crate) fn autosave_notice(&self) -> Option<panels::ResourceNotice> {
        if let Some(recovery) = &self.authoring.autosave.pending_recovery {
            let (detail, action_hint, allow_recover) = if recovery.base_matches_disk {
                (
                    format!(
                        "Unsaved session found ({} objects{})",
                        recovery.object_count(),
                        if recovery.is_prefab_composed() {
                            ", prefab"
                        } else {
                            ""
                        }
                    ),
                    "Click Recover (or F11) to restore, or Discard",
                    true,
                )
            } else {
                (
                    format!(
                        "Disk file changed since autosave ({} objects)",
                        recovery.object_count()
                    ),
                    "Back up disk changes or click Discard to clear stale journal",
                    false,
                )
            };
            return Some(panels::ResourceNotice {
                lines: [
                    format!("Crash recovery: {}", recovery.journal.scene_file_name),
                    detail,
                    action_hint.into(),
                ],
                retry: false,
                relink: false,
                editing: false,
                recovery: allow_recover,
                discard_recovery: true,
            });
        }
        if let Some(error) = &self.authoring.autosave.recovery_error {
            return Some(panels::ResourceNotice {
                lines: [
                    "Corrupt autosave journal detected".into(),
                    error.chars().take(120).collect(),
                    "Click Discard to remove the corrupt journal".into(),
                ],
                retry: false,
                relink: false,
                editing: false,
                recovery: false,
                discard_recovery: true,
            });
        }
        None
    }
}

#[cfg(test)]
mod close_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dirty_history_is_hashed_once_across_repeated_polls() {
        let temp = crate::project_prefab_tests::Temp::new();
        let proj = crate::project::create(&temp.0.join("proj"), "AutosaveDigest").unwrap();
        let mut app = App::from_project(&proj).unwrap();
        assert!(app.scene_matches_save());
        app.authoring.autosave.interval = Duration::from_hours(1);
        app.edit_key(KeyCode::KeyD).unwrap();
        DIGEST_CALLS.with(|calls| calls.set(0));
        for _ in 0..50 {
            app.poll_autosave();
        }
        app.authoring.autosave.interval = Duration::ZERO;
        for _ in 0..50 {
            app.poll_autosave();
        }
        let sidecar = autosave_path_for(&temp.0.join("proj/main.scene.json"));
        assert!(sidecar.is_file());
        assert!(!app.scene_matches_save());
        assert_eq!(DIGEST_CALLS.with(std::cell::Cell::get), 1);
        app.edit_key(KeyCode::KeyZ).unwrap();
        app.poll_autosave();
        assert!(!sidecar.exists());
        assert!(app.scene_matches_save());
        app.stop_workers().unwrap();
    }

    #[test]
    fn legacy_autosave_keeps_the_loaded_revision_after_external_edit() {
        let temp = crate::project_prefab_tests::Temp::new();
        let root = temp.0.join("models");
        std::fs::create_dir_all(&root).unwrap();
        let model = root.join("mesh.obj");
        std::fs::write(&model, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
        let mut app = App::new(&model, false).unwrap();
        let scene = temp.0.join("outside.scene.json");
        let mut original = app.authoring_document().unwrap();
        let bytes = original.to_json().unwrap();
        std::fs::write(&scene, &bytes).unwrap();
        app.configure_scene(&scene).unwrap();
        assert!(app.authoring.scene_revision.is_some());
        app.edit_key(KeyCode::KeyD).unwrap();
        original.objects[0].name = "External".into();
        std::fs::write(&scene, original.to_json().unwrap()).unwrap();
        let journal = app.flush_autosave_now().unwrap().unwrap();
        let written: AutosaveJournal =
            serde_json::from_slice(&std::fs::read(journal).unwrap()).unwrap();
        assert_eq!(
            written.base_scene_blake3,
            Some(blake3::hash(bytes.as_bytes()).to_hex().to_string())
        );
        app.stop_workers().unwrap();
    }

    #[test]
    fn external_change_before_autosave_does_not_rebase_edits() {
        let temp = crate::project_prefab_tests::Temp::new();
        let proj = crate::project::create(&temp.0.join("proj"), "AutosaveConflict").unwrap();
        let scene_path = temp.0.join("proj/main.scene.json");
        let mut app = App::from_project(&proj).unwrap();
        app.edit_key(KeyCode::KeyD).unwrap();
        let mut external = std::fs::read(&scene_path).unwrap();
        external.push(b'\n');
        std::fs::write(&scene_path, &external).unwrap();
        app.flush_autosave_now().unwrap();
        app.stop_workers().unwrap();
        let mut reopened = App::from_project(&proj).unwrap();
        assert!(reopened.recover_autosave().is_err());
        assert_eq!(std::fs::read(&scene_path).unwrap(), external);
        assert!(autosave_path_for(&scene_path).is_file());
        reopened.stop_workers().unwrap();
    }

    #[test]
    fn plain_scene_autosave_survives_simulated_crash_recovers_undoes_and_cleans_on_save() {
        let temp = crate::project_prefab_tests::Temp::new();
        let proj = crate::project::create(&temp.0.join("proj"), "AutosavePlain").unwrap();
        let scene_path = temp.0.join("proj/main.scene.json");

        {
            let mut app = App::from_project(&proj).unwrap();
            app.authoring.autosave.interval = Duration::ZERO;
            app.edit_key(KeyCode::KeyD).unwrap();
            let count_after_edit = app.instances.len();
            assert_eq!(count_after_edit, 1);
            // Poll tick triggers atomic sidecar autosave without saving main.scene.json.
            app.tick().unwrap();
            let sidecar = autosave_path_for(&scene_path);
            assert!(sidecar.is_file());
            // Drop without CloseRequested or save_authoring -> simulates crash!
            app.stop_workers().unwrap();
        }

        // Reopen project: crash recovery must be detected automatically.
        let mut reopened = App::from_project(&proj).unwrap();
        assert_eq!(reopened.instances.len(), 0);
        assert!(reopened.authoring.autosave.pending_recovery.is_some());
        let notice = reopened.selected_model_notice().unwrap();
        assert!(notice.recovery && notice.discard_recovery);

        let scene = std::fs::read(&scene_path).unwrap();
        let journal = std::fs::read(autosave_path_for(&scene_path)).unwrap();
        assert!(reopened.edit_key(KeyCode::F5).is_err());
        assert_eq!(std::fs::read(&scene_path).unwrap(), scene);
        std::fs::write(&scene_path, vec![0; scene_limits::DOCUMENT_BYTES + 1]).unwrap();
        assert!(reopened.edit_key(KeyCode::F11).is_err());
        std::fs::write(&scene_path, &scene).unwrap();
        assert!(reopened.save_authoring().is_err());
        assert_eq!(
            std::fs::read(autosave_path_for(&scene_path)).unwrap(),
            journal
        );

        // Recover (equivalent to F11 / Recover button), then verify Undo -> Redo -> Save.
        reopened.edit_key(KeyCode::F11).unwrap();
        assert!(reopened.authoring.autosave.pending_recovery.is_none());
        assert_eq!(reopened.instances.len(), 1);

        // Undo brings back the on-disk clean state, redo brings back recovered state.
        reopened.edit_key(KeyCode::KeyZ).unwrap();
        assert_eq!(reopened.instances.len(), 0);
        reopened.edit_key(KeyCode::KeyY).unwrap();
        assert_eq!(reopened.instances.len(), 1);

        // Saving commits recovered scene to main.scene.json and clears the sidecar.
        reopened.save_authoring().unwrap();
        assert!(!autosave_path_for(&scene_path).exists());
        reopened.stop_workers().unwrap();

        let mut clean = App::from_project(&proj).unwrap();
        assert_eq!(clean.instances.len(), 1);
        assert!(clean.authoring.autosave.pending_recovery.is_none());
        clean.stop_workers().unwrap();
    }

    #[test]
    fn composed_prefab_autosave_recovers_without_flattening_and_corrupt_sidecar_discards() {
        let temp = crate::project_prefab_tests::Temp::new();
        let proj = crate::project::create(&temp.0.join("proj"), "AutosavePrefab").unwrap();
        let root = temp.0.join("proj");
        std::fs::write(
            root.join("assets.json"),
            r#"{"version":1,"assets":[{"asset":"prop","source":"prop.prefab"}]}"#,
        )
        .unwrap();
        std::fs::write(
            root.join("prop.prefab"),
            serde_json::to_string_pretty(&serde_json::json!({
                "version": 1,
                "objects": [{
                    "id": "root",
                    "parent": null,
                    "name": "Prop Root",
                    "active": true,
                    "translation": [0.0, 0.0, 0.0],
                    "rotation": [0.0, 0.0, 0.0, 1.0],
                    "scale": [1.0, 1.0, 1.0],
                    "components": {}
                }],
                "instances": []
            }))
            .unwrap(),
        )
        .unwrap();
        let main_scene = root.join("main.scene.json");
        {
            let mut app = App::from_project(&proj).unwrap();
            // A previous flat save must not supply the base for the new prefab journal.
            app.save_authoring().unwrap();
            app.authoring.prefab_assets = app.authoring.authoring_project.prefabs().unwrap();
            app.place_prefab().unwrap();
            app.save_authoring().unwrap();
            app.authoring.autosave.interval = Duration::ZERO;
            assert!(!app.authoring.history.as_ref().unwrap().metadata().is_null());
            app.edit_key(KeyCode::ArrowRight).unwrap();
            app.tick().unwrap();
            assert!(autosave_path_for(&main_scene).is_file());
            app.stop_workers().unwrap();
        }

        let mut reopened = App::from_project(&proj).unwrap();
        assert!(
            reopened
                .authoring
                .autosave
                .pending_recovery
                .as_ref()
                .is_some_and(PendingCrashRecovery::is_prefab_composed)
        );
        reopened.recover_autosave().unwrap();
        reopened.save_authoring().unwrap();
        assert!(!autosave_path_for(&main_scene).exists());
        let saved_prefab: PrefabSceneDocument =
            serde_json::from_str(&std::fs::read_to_string(&main_scene).unwrap()).unwrap();
        assert_eq!(saved_prefab.instances.len(), 1);
        assert!(!saved_prefab.instances[0].overrides.is_empty());
        reopened.stop_workers().unwrap();

        // Corrupt sidecar must not block opening and must be discardable.
        std::fs::write(autosave_path_for(&main_scene), b"{corrupt-json").unwrap();
        let mut with_corrupt = App::from_project(&proj).unwrap();
        assert!(with_corrupt.authoring.autosave.pending_recovery.is_none());
        assert!(with_corrupt.authoring.autosave.recovery_error.is_some());
        let notice = with_corrupt.selected_model_notice().unwrap();
        assert!(!notice.recovery && notice.discard_recovery);
        with_corrupt.discard_autosave().unwrap();
        assert!(!autosave_path_for(&main_scene).exists());
        assert!(with_corrupt.authoring.autosave.recovery_error.is_none());
        with_corrupt.stop_workers().unwrap();
    }

    #[test]
    fn composed_prefab_with_local_duplicate_recovers_and_rejects_stale_disk_overwrite() {
        let temp = crate::project_prefab_tests::Temp::new();
        let proj = crate::project::create(&temp.0.join("proj"), "AutosaveOrder").unwrap();
        let root = temp.0.join("proj");
        std::fs::write(
            root.join("assets.json"),
            r#"{"version":1,"assets":[{"asset":"prop","source":"prop.prefab"}]}"#,
        )
        .unwrap();
        std::fs::write(
            root.join("prop.prefab"),
            serde_json::to_string_pretty(&serde_json::json!({
                "version": 1,
                "objects": [{
                    "id": "root",
                    "parent": null,
                    "name": "Prop Root",
                    "active": true,
                    "translation": [0.0, 0.0, 0.0],
                    "rotation": [0.0, 0.0, 0.0, 1.0],
                    "scale": [1.0, 1.0, 1.0],
                    "components": {}
                }],
                "instances": []
            }))
            .unwrap(),
        )
        .unwrap();
        let main_scene = root.join("main.scene.json");
        std::fs::write(
            &main_scene,
            serde_json::to_string_pretty(&serde_json::json!({
                "version": 1,
                "objects": [],
                "instances": [{
                    "id": "inst-1",
                    "asset": "prop",
                    "parent": null,
                    "overrides": {}
                }]
            }))
            .unwrap(),
        )
        .unwrap();

        {
            let mut app = App::from_project(&proj).unwrap();
            app.authoring.autosave.interval = Duration::ZERO;
            // Duplicate creates a local scene object appended AFTER the prefab instance node.
            app.edit_key(KeyCode::KeyD).unwrap();
            assert_eq!(app.instances.len(), 2);
            app.tick().unwrap();
            assert!(autosave_path_for(&main_scene).is_file());
            app.stop_workers().unwrap();
        }

        // Reopen with clean disk file: journal must NOT be flagged corrupt!
        let mut reopened = App::from_project(&proj).unwrap();
        assert!(reopened.authoring.autosave.recovery_error.is_none());
        assert!(reopened.authoring.autosave.pending_recovery.is_some());
        reopened.recover_autosave().unwrap();
        assert_eq!(reopened.instances.len(), 2);
        reopened.stop_workers().unwrap();

        // Now modify main.scene.json externally so base_matches_disk becomes false.
        let disk_before = std::fs::read_to_string(&main_scene).unwrap();
        std::fs::write(&main_scene, format!("{disk_before}\n")).unwrap();
        let mut stale = App::from_project(&proj).unwrap();
        assert!(
            stale
                .authoring
                .autosave
                .pending_recovery
                .as_ref()
                .is_some_and(|r| !r.base_matches_disk)
        );
        let notice = stale.selected_model_notice().unwrap();
        assert!(!notice.recovery && notice.discard_recovery);
        assert!(stale.recover_autosave().is_err());
        assert!(stale.authoring.autosave.pending_recovery.is_some());
        stale.discard_autosave().unwrap();
        assert!(!autosave_path_for(&main_scene).exists());
        stale.stop_workers().unwrap();
    }
}
