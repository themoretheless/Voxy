//! Read-only particle queries shared by the simulation, hosts and tests.
//!
//! These accessors expose the live particle list, texture/sheet lookup, trail
//! snapshots and live counts. They never mutate the simulation or consume a
//! random number. [`ParticleSystem::particles`] returns the public
//! [`Particle3D`] view; per-particle custom data and runtime lights have
//! dedicated accessors in `custom_data` and `lights`.

use super::*;

impl ParticleSystem {
    #[must_use]
    pub fn particles(&self) -> &[Particle3D] {
        &self.particles
    }

    /// Per-particle UV selector for host renderers.
    ///
    /// Returns the `[u_min, v_min, u_max, v_max]` atlas rectangle that the
    /// live particle at `index` should sample, or `None` when its emitter is
    /// untextured (or the index is out of range), in which case hosts must
    /// keep their legacy untextured/white billboard path. An emitter with
    /// `texture: Some` and no `texture_sheet` returns the full `[0, 0, 1, 1]`
    /// rectangle. The frame is derived from the particle's `age`/`lifetime`
    /// and the emitter's current sheet on every call; selection never mutates
    /// the simulation and never consumes a random number. A missing or
    /// undecodable texture is resolved by the host, which samples its white
    /// fallback with these UVs, giving the legacy white quad.
    #[must_use]
    pub fn sprite_frame(&self, index: usize) -> Option<[f32; 4]> {
        let particle = self.particles.get(index)?;
        let emitter = self.emitter_for_particle(index)?;
        emitter.texture.as_deref()?;
        match emitter.texture_sheet.as_ref() {
            Some(sheet) => sheet.uv_at(
                particle.age,
                particle.lifetime,
                self.particle_sprite_keys.get(index).copied().unwrap_or(0),
            ),
            None => Some([0.0, 0.0, 1.0, 1.0]),
        }
    }

    /// Logical texture key for the live particle at `index`, or `None` when
    /// the particle is untextured (or `index` is out of range). Hosts resolve
    /// the key through their asset texture cache and keep the white fallback
    /// when the key is missing or undecodable.
    #[must_use]
    pub fn particle_texture(&self, index: usize) -> Option<&str> {
        self.emitter_for_particle(index)?.texture.as_deref()
    }

    /// Whether any live particle's emitter carries a billboard texture. Hosts
    /// use this as the cheap switch between the new textured billboard path
    /// and the legacy untextured path (whose geometry is left bit-for-bit
    /// unchanged). Mesh-renderer emitters are excluded: their particles never
    /// produce billboards, so a texture authored on a mesh emitter must not
    /// switch the host to the textured billboard path. Textured mesh batching
    /// is independent: see [`Self::particle_mesh_texture`] and
    /// [`Self::particle_mesh_uvs`], which require both a template `uvs` list
    /// and an emitter `texture` key.
    #[must_use]
    pub fn has_textured_particles(&self) -> bool {
        let textured: std::collections::BTreeSet<u32> = self
            .emitters
            .iter()
            .filter(|state| state.mesh.is_none() && state.emitter.texture.is_some())
            .map(|state| state.id)
            .collect();
        !textured.is_empty()
            && self
                .particle_emitters
                .iter()
                .any(|emitter| textured.contains(emitter))
    }

    pub(super) fn emitter_for_particle(&self, index: usize) -> Option<&ParticleEmitter3D> {
        let emitter_id = *self.particle_emitters.get(index)?;
        self.emitters
            .iter()
            .find(|state| state.id == emitter_id)
            .map(|state| &state.emitter)
    }

    /// World-space snapshots of the live particle trails, oldest/tail vertex
    /// first. Strips are ordered by particle index and each is bounded by its
    /// emitter's `max_points`. A freshly born particle has a single-vertex strip
    /// (renderers skip strips with fewer than two vertices). Empty when no
    /// particle has an enabled trail; pausing leaves the snapshots unchanged.
    #[must_use]
    pub fn trail_strips(&self) -> Vec<ParticleTrailStrip3D> {
        self.particle_trails
            .iter()
            .enumerate()
            .filter_map(|(index, trail)| {
                let trail = trail.as_deref()?;
                let particle = self.particles.get(index)?;
                Some(trail.snapshot(index, particle))
            })
            .collect()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.particles.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.particles.is_empty()
    }

    #[must_use]
    pub fn emitter_count(&self) -> usize {
        self.emitters.iter().filter(|state| state.active).count()
    }
}
