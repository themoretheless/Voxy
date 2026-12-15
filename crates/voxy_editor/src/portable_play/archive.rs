//! Transfer a game between an editor session and a source-free player.
//! The ordinary editor archive remains authoritative for in-editor restore.
//! Only an explicitly portable session also captures a game under that fence.
use super::{App, HeadlessGame, Result};
use crate::app::restore_barrier::{editor::EditorCheckpoint, save::EditorSavePolicy};
use std::{
    collections::HashMap,
    path::Path,
    time::{Duration, Instant},
};

impl HeadlessGame {
    /// Capture editable history and game participants at one boundary.
    /// # Errors
    /// Rejects immutable packages, nonportable sessions, expired deadlines,
    /// changes to imported resources and incomplete participant checkpoints.
    pub fn portable_editor_archive(&mut self, timeout: Duration) -> Result<Vec<u8>> {
        let policy = EditorSavePolicy::desktop();
        let archive = self.portable_editor_checkpoint(&policy, timeout)?;
        archive.to_bytes(policy.file).map_err(Into::into)
    }

    pub(crate) fn portable_editor_checkpoint(
        &mut self,
        policy: &EditorSavePolicy,
        timeout: Duration,
    ) -> Result<EditorCheckpoint> {
        if self.app.standalone || self.app.portable.is_none() || self.app.window.is_some() {
            return Err("an offline portable project session is required".into());
        }
        let deadline = Instant::now()
            .checked_add(timeout)
            .ok_or("invalid snapshot timeout")?;
        self.app
            .begin_restore_barrier(policy.file.game.max_audio_bytes)?;
        let result = self.app.capture_portable_archive(policy, deadline);
        while !self.app.resume_restore_barrier()? {
            wait_until(deadline)?;
        }
        result
    }

    /// Extract the game participant of a portable editor archive. The project
    /// fingerprint and participant identities must still pass normal slot load.
    /// # Errors
    /// Rejects damaged archives and ordinary editor-only snapshots.
    pub fn game_from_editor_archive(path: &Path) -> Result<Vec<u8>> {
        let policy = EditorSavePolicy::desktop();
        if !path.metadata()?.is_file() {
            return Err("expected a regular editor archive".into());
        }
        let archive = EditorCheckpoint::read_file(path, policy.file)?;
        archive
            .game
            .game
            .portable
            .ok_or("no portable game in this editor archive")?
            .encode()
    }
}

impl App {
    fn capture_portable_archive(
        &mut self,
        policy: &EditorSavePolicy,
        deadline: Instant,
    ) -> Result<EditorCheckpoint> {
        let ids: HashMap<_, _> = self
            .instances
            .iter()
            .copied()
            .zip(self.object_ids.iter().cloned())
            .collect();
        while !self.poll_restore_barrier(|node| ids.get(&node).cloned())? {
            wait_until(deadline)?;
        }
        self.capture_editor_archive(policy).map_err(Into::into)
    }
}

fn wait_until(deadline: Instant) -> Result<()> {
    if Instant::now() >= deadline {
        return Err("editor archive timed out while waiting for participants".into());
    }
    std::thread::park_timeout(Duration::from_millis(1));
    Ok(())
}
