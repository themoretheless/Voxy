//! Worker-side near-chunk update packing and bounded per-frame upload batches.
//!
//! Rebuild workers return `BootstrapChunk`s; packing them into GPU quads/light words and
//! uploading previously ran on the main loop inside `poll_rebuild`. This module snapshots
//! the resident slot layout, packs the changed chunks on a short-lived worker thread, and
//! applies the prepared updates on the main loop in bounded batches (max chunks/bytes per
//! frame). Layout epoch/anchor validation is all-or-nothing; a stale layout falls back to
//! the existing atomic full-window upload, so mixed old/new state is never drawn.

use super::*;
use voxy_render::PreparedChunkUpdate;

/// Maximum rebuilt chunks applied per frame (bounds main-loop upload bytes).
pub(super) const REBUILD_UPLOAD_MAX_CHUNKS: usize = 4;
/// Maximum packed quad+light bytes applied per frame.
pub(super) const REBUILD_UPLOAD_MAX_BYTES: usize = 256 * 1024;

/// Worker result plus the bounded batch state for near-chunk updates.
#[derive(Debug)]
pub(crate) struct PendingNearUpload {
    anchor: ChunkPos,
    epoch: u64,
    worker: Option<std::thread::JoinHandle<Result<Vec<PreparedChunkUpdate>, String>>>,
    remaining: Vec<PreparedChunkUpdate>,
    batches: u64,
    total_bytes: u64,
    deferred_batches: u64,
}

/// Returns how many leading updates fit in one bounded batch (always at least one when
/// non-empty so an oversized chunk cannot starve publication).
pub(super) fn plan_upload_batch(sizes: &[usize], max_chunks: usize, max_bytes: usize) -> usize {
    let mut count = 0usize;
    let mut bytes = 0usize;
    for &size in sizes {
        if count >= max_chunks || (count > 0 && bytes.saturating_add(size) > max_bytes) {
            break;
        }
        bytes = bytes.saturating_add(size);
        count += 1;
    }
    count
}

impl VoxyApp {
    /// Starts worker-side packing of rebuilt near chunks; returns false when no renderer
    /// or worker could be started (caller keeps the synchronous fallback path).
    pub(super) fn start_near_upload(&mut self, positions: Vec<ChunkPos>) -> bool {
        let Some(renderer) = self.renderer.as_ref() else {
            return false;
        };
        let layout = renderer.chunk_update_layout();
        let anchor = layout.anchor();
        let epoch = layout.epoch();
        let chunks: Vec<_> = positions
            .iter()
            .filter_map(|pos| self.derived_chunks.get(pos).cloned())
            .collect();
        if chunks.is_empty() {
            return false;
        }
        let worker = std::thread::Builder::new()
            .name("voxy-near-upload".into())
            .spawn(move || {
                let mut updates = Vec::with_capacity(chunks.len());
                for chunk in chunks {
                    let Some(update) = PreparedChunkUpdate::prepare(
                        &layout,
                        chunk.pos,
                        &chunk.mesh,
                        chunk.light.bytes(),
                    )
                    .map_err(|error| error.to_string())?
                    else {
                        return Err("near upload layout changed".into());
                    };
                    updates.push(update);
                }
                Ok(updates)
            });
        let Ok(worker) = worker else {
            return false;
        };
        self.pending_near_upload = Some(PendingNearUpload {
            anchor,
            epoch,
            worker: Some(worker),
            remaining: Vec::new(),
            batches: 0,
            total_bytes: 0,
            deferred_batches: 0,
        });
        true
    }

    /// Drives a pending near upload. Returns true while work is still in flight or
    /// deferred to the next frame; false once finished (or fallen back synchronously).
    pub(super) fn poll_near_upload(&mut self, event_loop: &ActiveEventLoop) -> bool {
        let Some(mut pending) = self.pending_near_upload.take() else {
            return false;
        };
        if let Some(worker) = pending.worker.take() {
            if !worker.is_finished() {
                pending.worker = Some(worker);
                self.pending_near_upload = Some(pending);
                return true;
            }
            let joined = worker
                .join()
                .map_err(|_| "near-upload worker panicked".to_string())
                .and_then(|result| result);
            match joined {
                Ok(updates) if !updates.is_empty() => {
                    self.terrain_stats.rebuild_prepacked += 1;
                    pending.remaining = updates;
                }
                Ok(_) => return false,
                Err(error) => {
                    self.near_upload_fallback(event_loop, &error);
                    return false;
                }
            }
        }
        let sizes: Vec<usize> = pending
            .remaining
            .iter()
            .map(PreparedChunkUpdate::bytes)
            .collect();
        let take = plan_upload_batch(&sizes, REBUILD_UPLOAD_MAX_CHUNKS, REBUILD_UPLOAD_MAX_BYTES);
        let batch: Vec<_> = pending.remaining.drain(..take).collect();
        let applied = match self.renderer.as_mut() {
            Some(renderer) => {
                renderer.apply_prepared_chunk_updates(pending.anchor, pending.epoch, &batch)
            }
            None => Ok(false),
        };
        match applied {
            Ok(true) => {
                pending.batches += 1;
                pending.total_bytes += batch
                    .iter()
                    .map(|update| update.bytes() as u64)
                    .sum::<u64>();
                if self.profile.is_some() {
                    self.profile_partial_publications += 1;
                }
                if !pending.remaining.is_empty() {
                    pending.deferred_batches += 1;
                    self.pending_near_upload = Some(pending);
                    return true;
                }
                let (upload_bytes, buffer_bytes) =
                    self.renderer.as_ref().map_or((0, 0), |renderer| {
                        (renderer.chunk_upload_bytes(), renderer.chunk_buffer_bytes())
                    });
                self.terrain_stats.rebuild_batches += pending.batches;
                self.terrain_stats.rebuild_upload_bytes += pending.total_bytes;
                self.terrain_stats.rebuild_deferred_batches += pending.deferred_batches;
                println!(
                    "Voxy background rebuild near upload: partial publication, batches={} upload_bytes={upload_bytes} total_bytes={} deferred_batches={} chunk_buffer_bytes={buffer_bytes}",
                    pending.batches, pending.total_bytes, pending.deferred_batches
                );
                false
            }
            Ok(false) => {
                self.near_upload_fallback(event_loop, "resident layout changed");
                false
            }
            Err(error) => {
                self.near_upload_fallback(event_loop, &format!("prepared update failed: {error}"));
                false
            }
        }
    }

    /// Existing atomic full-window upload used only when a prepared near update cannot be
    /// applied (stale resident layout/epoch or worker error).
    fn near_upload_fallback(&mut self, event_loop: &ActiveEventLoop, reason: &str) {
        let Some(renderer) = self.renderer.as_mut() else {
            return;
        };
        let resident: Vec<_> = self
            .derived_chunks
            .values()
            .map(|chunk| (chunk.pos, chunk.mesh.clone(), chunk.light.clone()))
            .collect();
        let uploads: Vec<_> = resident
            .iter()
            .map(|(pos, mesh, light)| (*pos, mesh, light))
            .collect();
        match renderer.upload_lit_chunks(&uploads, self.camera_anchor) {
            Ok(()) => {
                if self.profile.is_some() {
                    self.profile_full_publications += 1;
                }
                self.terrain_stats.rebuild_full_fallbacks += 1;
                println!(
                    "Voxy background rebuild near upload: full fallback publication ({reason}), upload_bytes={} chunk_buffer_bytes={}",
                    renderer.chunk_upload_bytes(),
                    renderer.chunk_buffer_bytes()
                );
            }
            Err(error) => {
                let error = format!("Voxy post-destruction upload failed: {error}");
                eprintln!("{error}");
                self.startup_failure = Some(error);
                event_loop.exit();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upload_batch_plan_bounds_chunks_and_bytes() {
        // Chunk cap first.
        assert_eq!(plan_upload_batch(&[10, 10, 10, 10, 10], 4, 1024), 4);
        // Byte cap stops before exceeding, always taking at least one item.
        assert_eq!(plan_upload_batch(&[100, 100, 100, 100], 8, 250), 2);
        assert_eq!(plan_upload_batch(&[500], 4, 256), 1);
        // Remaining updates fit exactly.
        assert_eq!(plan_upload_batch(&[64, 64, 64], 4, 192), 3);
        assert_eq!(plan_upload_batch(&[], 4, 192), 0);
    }
}
