//! Deterministic far-affecting edit scenario (`--profile-scenario far-edit`).
//!
//! Kept in a submodule so `app_tick.rs` stays under the 1500-line production budget.

use super::*;

impl VoxyApp {
    /// Moves the character one chunk in +X for `--profile-scenario far-edit-race` so the
    /// normal terrain-window follower starts a real replacement while far edits continue.
    pub(super) fn profile_far_edit_teleport(&mut self) {
        let Some(character) = self.character.as_mut() else {
            return;
        };
        character.body.anchor.x += 32;
        character.velocity = [0.0; 3];
        self.pending_character = None;
        self.pending_character_intent = None;
    }

    /// Deterministic far-affecting edit batch for `--profile-scenario far-edit`.
    ///
    /// Four corner halo chunks at distance `terrain_radius + 1` from the window center are
    /// one chunk outside the near cutout in both X and Z, so edits toggle far macro content
    /// without invalidating any near resident chunk. Each call commits four writes (one per
    /// corner chunk); `refresh_world_geometry` marks far dirty and schedules/coalesces a
    /// refresh. The scenario issues an 11-tick (odd) burst every 120 ticks (2 s), so each
    /// burst ends in the toggled state and the async layer uploads the converged result.
    pub(super) fn profile_far_edit(&mut self, event_loop: &ActiveEventLoop) {
        let center = self.terrain_center;
        let Some(world) = self.world.as_mut() else {
            return;
        };
        let registry = world.registry_handle();
        let (Ok(stone_key), Ok(air_key)) = (
            voxy_world::ResourceKey::parse("voxy:stone"),
            voxy_world::ResourceKey::parse("voxy:air"),
        ) else {
            return;
        };
        let (Some(stone), Some(air)) = (registry.find(&stone_key), registry.find(&air_key)) else {
            return;
        };
        let mut writes = Vec::with_capacity(4);
        for chunk in far_edit_chunks(center, self.terrain_radius) {
            let pos = voxy_core::VoxelPos {
                x: chunk.x * 32 + 16,
                y: chunk.y * 32 + 12,
                z: chunk.z * 32 + 16,
            };
            let current = match world.sample(pos) {
                voxy_world::Sample::Loaded(block) => block,
                _ => stone,
            };
            writes.push(voxy_world::VoxelWrite {
                pos,
                block: if current == stone { air } else { stone },
            });
        }
        let Ok(receipt) = world.commit(voxy_world::EditTxn {
            source: voxy_world::EditSource::Simulation,
            expected: Vec::new(),
            writes,
        }) else {
            return;
        };
        self.far_edit_commits += 1;
        self.dirty_chunks
            .extend(invalidated_derived_chunks(&receipt));
        self.refresh_world_geometry(event_loop);
    }
}

/// Four corner halo chunks used by `--profile-scenario far-edit` for a window at `center`
/// with horizontal `radius`: one chunk outside the near cutout in both X and Z, so neither
/// the edited chunks nor any of their face neighbors are near resident chunks.
fn far_edit_chunks(center: ChunkPos, radius: i32) -> [ChunkPos; 4] {
    let offset = i64::from(radius) + 1;
    [(-1_i64, -1_i64), (-1, 1), (1, -1), (1, 1)].map(|(sx, sz)| ChunkPos {
        x: center.x + sx * offset,
        y: center.y,
        z: center.z + sz * offset,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn far_edit_chunks_are_one_chunk_outside_near_cutout_with_no_near_neighbors() {
        let center = ChunkPos { x: 2, y: 0, z: -1 };
        for radius in 0..=2 {
            let chunks = far_edit_chunks(center, radius);
            assert_eq!(chunks.len(), 4);
            for chunk in chunks {
                assert_eq!(chunk.y, center.y);
                assert_eq!(chunk.x.abs_diff(center.x), (radius + 1) as u64);
                assert_eq!(chunk.z.abs_diff(center.z), (radius + 1) as u64);
                assert!(voxy_runtime::far_lod_chunk_edits_affect_far(
                    center,
                    radius,
                    &[chunk]
                ));
                for (dx, dz) in [(1_i64, 0_i64), (-1, 0), (0, 1), (0, -1)] {
                    let neighbor = ChunkPos {
                        x: chunk.x + dx,
                        z: chunk.z + dz,
                        ..chunk
                    };
                    assert!(
                        voxy_runtime::far_lod_chunk_edits_affect_far(center, radius, &[neighbor]),
                        "face neighbor {neighbor:?} must stay outside near cutout"
                    );
                }
            }
        }
    }
}
