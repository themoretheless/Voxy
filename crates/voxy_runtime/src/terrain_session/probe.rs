use super::*;
use physics_voxel::{
    AnchoredAabb, CharacterConfig, CharacterInput, CharacterState, RayOrigin, RaycastConfig,
    RaycastResult, SweepObstacle, raycast, step_character,
};

#[derive(Debug, PartialEq)]
pub struct Cell<'a> {
    pub key: &'a str,
    pub sky: u8,
    pub light: u8,
    pub revision: u64,
}

#[derive(Debug, PartialEq)]
pub struct Ground {
    pub ray: [i64; 3],
    pub contact: [i64; 3],
    pub feet_y: f64,
    pub ticks: u32,
}

impl TerrainSession {
    /// Inspect a published cell and both light channels in the same revision.
    ///
    /// # Errors
    /// Unpublished positions and inconsistent chunks are rejected.
    pub fn cell(&self, [x, y, z]: [i64; 3]) -> Result<Cell<'_>> {
        let p = VoxelPos { x, y, z };
        let chunk = self.published(p)?;
        let index = split_voxel(p).1.index();
        let Sample::Loaded(id) = self.world.sample(p) else {
            return Err(TerrainError::Outside);
        };
        let def = self
            .world
            .registry()
            .get(id)
            .ok_or(TerrainError::Mismatch(chunk.pos))?;
        let revision = self
            .world
            .chunk(chunk.pos)
            .ok_or(TerrainError::Mismatch(chunk.pos))?
            .revision
            .get();
        Ok(Cell {
            key: def.key.as_str(),
            sky: chunk.light.sky(index),
            light: chunk.light.block(index),
            revision,
        })
    }

    /// Cast down the center of a cell and independently drop the stock character
    /// at 60 Hz. Keep both contacts so callers can detect a disagreement.
    ///
    /// # Errors
    /// Rejects hidden columns, misses, unsupported ground and controller errors.
    pub fn ground(&self, [x, z]: [i64; 2]) -> Result<Ground> {
        let anchor = VoxelPos { x, y: 31, z };
        self.published(anchor)?;
        let result = raycast(
            &self.world,
            RayOrigin {
                voxel: anchor,
                offset: [0.5; 3],
            },
            [0., -1., 0.],
            RaycastConfig {
                max_distance: 32.,
                max_steps: 40,
            },
        )
        .map_err(|e| TerrainError::Probe(e.to_string()))?;
        let RaycastResult::Hit(hit) = result else {
            return Err(TerrainError::Probe("no surface in column".into()));
        };
        self.published(hit.pos)?;
        let mut state = CharacterState {
            body: AnchoredAabb {
                anchor,
                min: [0.1, 1.05, 0.1],
                max: [0.9, 2.85, 0.9],
            },
            grounded: false,
            velocity: [0.; 3],
        };
        for ticks in 1..=300 {
            let report = step_character(
                &self.world,
                self.world.registry(),
                &mut state,
                CharacterInput {
                    planar_velocity: [0.; 2],
                    jump_pressed: false,
                },
                1.0 / 60.0,
                CharacterConfig::default(),
            )
            .map_err(|e| TerrainError::Probe(e.to_string()))?;
            if state.grounded {
                for c in report.contacts {
                    if c.normal == [0, 1, 0]
                        && let SweepObstacle::Block { pos, .. } = c.obstacle
                    {
                        self.published(pos)?;
                        return Ok(Ground {
                            ray: [hit.pos.x, hit.pos.y, hit.pos.z],
                            contact: [pos.x, pos.y, pos.z],
                            feet_y: state.body.anchor.y as f64 + state.body.min[1],
                            ticks,
                        });
                    }
                }
                return Err(TerrainError::Probe("no supporting block".into()));
            }
        }
        Err(TerrainError::Probe("no contact after 300 ticks".into()))
    }

    /// Digest of visible GPU-ready geometry and local light, independent of
    /// worker order and revision numbers. This does not claim display timing.
    #[must_use]
    pub fn fingerprint(&self) -> String {
        let mut h = blake3::Hasher::new();
        for (&p, chunk) in &self.chunks {
            for n in [p.x, p.y, p.z] {
                h.update(&n.to_le_bytes());
            }
            for layer in [
                &chunk.mesh.opaque,
                &chunk.mesh.cutout,
                &chunk.mesh.translucent,
            ] {
                h.update(&(layer.len() as u64).to_le_bytes());
                for q in layer {
                    h.update(&q.pack_64().raw().to_le_bytes());
                }
            }
            h.update(chunk.light.bytes());
        }
        h.finalize().to_hex().to_string()
    }

    /// Check every visible chunk by rebuilding from the authoritative world
    /// without reusing the session's derived data or its worker publications.
    ///
    /// # Errors
    /// Fails on an incomplete window or the first divergent mesh or light field.
    pub fn verify(&self) -> Result<usize> {
        let keys: Vec<_> = self.chunks.keys().copied().collect();
        let side = (2 * self.radius + 1) as usize;
        if keys.len() != side * side {
            return Err(TerrainError::Mismatch(self.center));
        }
        let mut n = 0;
        for batch in keys.chunks(16) {
            let check = rebuild_bootstrap_chunks(&self.world, batch, self.epoch)?;
            if batch.len() != check.len() {
                return Err(TerrainError::Mismatch(self.center));
            }
            for c in check {
                let live = self
                    .chunks
                    .get(&c.pos)
                    .ok_or(TerrainError::Mismatch(c.pos))?;
                if live.mesh != c.mesh
                    || live.light.bytes() != c.light.bytes()
                    || !live.matches_world(&self.world, self.epoch)
                {
                    return Err(TerrainError::Mismatch(c.pos));
                }
                n += 1;
            }
        }
        Ok(n)
    }
}
