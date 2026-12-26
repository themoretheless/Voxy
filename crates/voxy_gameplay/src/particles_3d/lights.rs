//! Unity-style particle lights: bounded runtime light list derived from live
//! particles.
//!
//! A [`ParticleModule3D::Lights`] module on an emitter turns its live particles
//! into [`ParticleLight3D`] entries. This is derived output, not a per-step
//! integration stage: it never writes to a [`Particle3D`], never consumes the
//! legacy particle RNG stream and never changes simulation results.
//! [`ParticleSystem::particle_lights`] returns the list, which is recomputed
//! after every simulation step/prewarm substep and after every particle
//! mutation (`build`, `sync`, `spawn`, `burst`, `emit`, `set_emitter`, `clear`,
//! `stop(..., clear = true)` / `clear_emitter`). Paused steps and calls that do
//! not move particles leave the list unchanged, so a query never mutates the
//! simulation and is cheap.
//!
//! # Host integration status
//!
//! Lights are **API-only**: no host (editor, native player, browser player)
//! consumes `particle_lights()` yet and there is no GPU light buffer, light
//! upload or shadow/attenuation pipeline for them. Hosts that adopt the list
//! should read it after `step`/`sync` (the entries' `particle` indices refer to
//! the current live list and change on compaction).
//!
//! # Which particles emit lights
//!
//! Each live particle of an emitter carrying a `Lights` module contributes at
//! most one entry, at its current world position. When an emitter authors
//! several `Lights` modules the **last** one wins (like `CustomData`; Unity has
//! one Lights module per system); its `max_lights` and settings apply.
//!
//! Selection is deterministic and **oldest-first**: live particles are visited
//! in ascending live-particle index (emission order). An emitter contributes at
//! most `max_lights` (1..=64, default `8`) entries; the whole system contributes
//! at most [`MAX_PARTICLE_LIGHTS`] (64) entries. The per-emitter budget is
//! checked before each accepted entry and the global cap stops the scan, so a
//! full system keeps the lowest-index (oldest) eligible particles in the list
//! order. Dead particles (`age >= lifetime`) and particles whose host-visible
//! alpha is zero or non-finite are skipped, which frees their slot for the next
//! eligible particle of the same emitter on the next recompute. A particle
//! whose emitter is inactive (but still tracked because its particles are
//! alive) continues to emit; removing the emitter from the tracked state drops
//! its particles and therefore its lights.
//!
//! # Colour / alpha / size derivation
//!
//! The module reads the same host-visible values the billboard renderers use
//! for a particle at its current age (`progress = (age / lifetime).clamp(0,
//! 1)`), including the legacy `color -> end_color` and `size -> end_size`
//! interpolation and the hosts' `(1 - progress)` alpha fade:
//!
//! * `visible_rgb[c] = color[c] + (end_color[c] - color[c]) * progress`
//!   (for `c` in `0..3`), and
//!   `visible_alpha = (color[3] + (end_color[3] - color[3]) * progress) *
//!   (1 - progress)`.
//! * `visible_size = size + (end_size - size) * progress`.
//! * `color` (default white `[1, 1, 1, 1]`, channels in `0..=1`) is the base
//!   RGBA light colour. With `use_particle_color` (default `true`) it is
//!   multiplied channel-by-channel by the particle's host-visible colour
//!   (including `visible_alpha` in the alpha channel).
//! * `intensity` (default `1`, `0..=1000`) is the base intensity. With
//!   `alpha_affects_intensity` (default `false`) it is multiplied by
//!   `visible_alpha`.
//! * `range` (default `5`, `0..=1000`) is the base range in world units. With
//!   `size_affects_range` (default `false`) it is multiplied by
//!   `visible_size`.
//!
//! Particles with a non-positive or non-finite `visible_alpha` are skipped
//! regardless of `use_particle_color` / `alpha_affects_intensity` (an invisible
//! particle emits no light). When `size_affects_range` is enabled the derived
//! `range` can exceed the authored `0..=1000` bound by the visible particle
//! size (up to `64 * 1000`); the derived value is finite and is not re-clamped.
//! Derived lights with a non-finite colour, intensity or range are skipped
//! defensively. Zero `range` or `intensity` is a valid authored value and is
//! reported as-is.
//!
//! # Legacy compatibility
//!
//! Without a `Lights` module nothing is computed: [`ParticleSystem::particle_lights`]
//! is empty, no RNG draw is added, and particle results stay bit-for-bit
//! identical. `Lights` never changes [`Particle3D`] or its public layout.

use super::*;

/// Maximum number of [`ParticleLight3D`] entries a single [`ParticleSystem`]
/// reports (the global bound across all emitters). Each emitter is additionally
/// bounded by its `Lights::max_lights` (1..=64).
pub const MAX_PARTICLE_LIGHTS: usize = 64;

/// One runtime particle light derived from a live particle carrying a
/// `Lights` module.
///
/// This is derived, API-only state: hosts do not render it yet (see the
/// `lights` module documentation). `particle` is a transient live-particle
/// index valid for the current list snapshot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParticleLight3D {
    /// Scene node owning the emitting particle's emitter.
    pub owner: NodeId,
    /// Runtime emitter id within the [`ParticleSystem`].
    pub emitter: u32,
    /// Live particle index in the current particle list (compaction shifts it).
    pub particle: u32,
    /// World-space light position: the particle's current position.
    pub position: [f32; 3],
    /// Derived RGBA light colour (module colour times the particle's
    /// host-visible colour when `use_particle_color` is set).
    pub color: [f32; 4],
    /// Derived light intensity (module intensity, times the host-visible alpha
    /// when `alpha_affects_intensity` is set).
    pub intensity: f32,
    /// Derived light range in world units (module range, times the
    /// host-visible size when `size_affects_range` is set).
    pub range: f32,
}

/// The last authored `Lights` module of an emitter, if any (multiple modules:
/// last authored wins, like `CustomData`).
fn last_lights_module(modules: &[ParticleModule3D]) -> Option<&ParticleModule3D> {
    modules
        .iter()
        .rev()
        .find(|module| matches!(module, ParticleModule3D::Lights { .. }))
}

impl ParticleSystem {
    /// Rebuilds [`Self::particle_lights`] from the current live particles.
    ///
    /// Called at the end of every step/prewarm substep and after every particle
    /// mutation. Cheap and allocation-bounded: at most
    /// [`MAX_PARTICLE_LIGHTS`] entries and one linear pass over the live
    /// particles (the pass is skipped entirely when no tracked emitter has a
    /// `Lights` module).
    #[expect(
        clippy::too_many_lines,
        reason = "one deterministic derivation pass keeps selection and colour/alpha/size formulas together"
    )]
    pub(super) fn refresh_particle_lights(&mut self) {
        self.particle_lights.clear();
        if self.particles.is_empty()
            || !self.emitters.iter().any(|state| {
                state
                    .emitter
                    .modules
                    .iter()
                    .any(|module| matches!(module, ParticleModule3D::Lights { .. }))
            })
        {
            return;
        }
        let Self {
            emitters,
            particles,
            particle_emitters,
            particle_lights,
            ..
        } = self;
        let mut lookup = std::collections::BTreeMap::new();
        let mut modules = Vec::with_capacity(emitters.len());
        for (emitter_index, state) in emitters.iter().enumerate() {
            lookup.insert(state.id, emitter_index);
            modules.push(last_lights_module(&state.emitter.modules));
        }
        let mut counts = vec![0_u8; emitters.len()];
        for (particle_index, particle) in particles.iter().enumerate() {
            if particle_lights.len() >= MAX_PARTICLE_LIGHTS {
                break;
            }
            let Some(emitter_index) = particle_emitters
                .get(particle_index)
                .and_then(|emitter_id| lookup.get(emitter_id).copied())
            else {
                continue;
            };
            let Some(module) = modules[emitter_index] else {
                continue;
            };
            let ParticleModule3D::Lights {
                color,
                range,
                intensity,
                max_lights,
                use_particle_color,
                size_affects_range,
                alpha_affects_intensity,
            } = module
            else {
                continue;
            };
            if counts[emitter_index] >= *max_lights || particle.age >= particle.lifetime {
                continue;
            }
            let progress = if particle.lifetime > 0.0 {
                (particle.age / particle.lifetime).clamp(0.0, 1.0)
            } else {
                0.0
            };
            // The same host-visible colour/alpha/size formulas as
            // `render_geometry::particle_size_color`, without its sprite-size
            // floor/clamp (a light uses the authored particle size directly).
            let mut visible = particle.color;
            for channel in 0..3 {
                visible[channel] +=
                    (particle.end_color[channel] - particle.color[channel]) * progress;
            }
            visible[3] = (particle.color[3]
                + (particle.end_color[3] - particle.color[3]) * progress)
                * (1.0 - progress);
            if !visible[3].is_finite() || visible[3] <= 0.0 {
                continue;
            }
            let visible_size = particle.size + (particle.end_size - particle.size) * progress;
            let mut light_color = *color;
            if *use_particle_color {
                for channel in 0..4 {
                    light_color[channel] *= visible[channel];
                }
            }
            let mut light_intensity = *intensity;
            if *alpha_affects_intensity {
                light_intensity *= visible[3];
            }
            let mut light_range = *range;
            if *size_affects_range {
                light_range *= visible_size;
            }
            if !light_color.iter().all(|channel| channel.is_finite())
                || !light_intensity.is_finite()
                || !light_range.is_finite()
            {
                continue;
            }
            particle_lights.push(ParticleLight3D {
                owner: emitters[emitter_index].owner,
                emitter: emitters[emitter_index].id,
                particle: particle_index as u32,
                position: particle.position,
                color: light_color,
                intensity: light_intensity,
                range: light_range,
            });
            counts[emitter_index] += 1;
        }
    }

    /// Bounded runtime lights derived from live particles carrying a `Lights`
    /// module, in ascending live-particle index (emission / oldest-first)
    /// order.
    ///
    /// Recomputed after each step and particle mutation; at most
    /// [`MAX_PARTICLE_LIGHTS`] entries. See the `lights` module documentation
    /// for selection, derivation and host-integration (API-only) details.
    #[must_use]
    pub fn particle_lights(&self) -> &[ParticleLight3D] {
        &self.particle_lights
    }
}
