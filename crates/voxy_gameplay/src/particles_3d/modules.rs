//! Unity-style particle lifetime modules: velocity, force, speed limit,
//! inherited emitter velocity and speed-driven colour/size/rotation.
//!
//! # Step evaluation order
//!
//! [`ParticleSystem::step`] evaluates modules in a fixed, documented order.
//! Every stage walks the emitter's `modules` list in authored order:
//!
//! 1. `VelocityOverLifetime` (before position integration)
//! 2. `ForceOverLifetime`
//! 3. legacy `ForceField` and `Noise` (their relative order is preserved)
//! 4. `ExternalForces` (scene force volumes, in authored order)
//! 5. `LimitVelocityOverLifetime`
//! 6. position integration: `position += velocity * dt + displacement`
//! 7. `Collider` modules, in authored order (the existing post-move pass)
//! 8. `WorldCollision` modules, in authored order: bounded segment probes
//!    against the scene's `BoxCollider`/`CharacterBody` support geometry
//! 9. `Trigger` modules, in authored order: volume containment sampling and
//!    the bounded trigger event log
//! 10. `ColorBySpeed`, `SizeBySpeed`, `RotationBySpeed` (sample the speed after
//!     all velocity changes and collisions of this step)
//! 11. over-lifetime curves (`color_over_lifetime` multiplier gradient,
//!     `size_over_lifetime` and `rotation_over_lifetime` multipliers) from the
//!     emitter fields documented in `curves`; they compose after the BySpeed
//!     stage (`color * tint`, `size * scale`, `angular_velocity` then multiply
//!     the curve sample)
//! 12. billboard rotation integration and trail sampling
//!
//! Because the stages are fixed, a `LimitVelocityOverLifetime` always sees
//! the velocity produced by every velocity/force module of the same step, no
//! matter where it appears in the list. To limit only one stage, split the
//! effects into separate emitters or use `dampen`/`drag` values that match the
//! desired point in the chain. `InheritVelocity` is not per-step: it adds
//! velocity once, when a particle is spawned. A `Collider` response can change
//! the velocity after the limit stage; that new velocity is limited on the
//! next step, and the BySpeed modules of the current step see the
//! post-collision speed. After the limit stage a finite velocity is clamped to
//! [`ParticleModule3D::MAX_PARTICLE_SPEED`] (1,000,000 world units/second) and
//! a non-finite velocity is reset to zero, so compounded `speed_modifier`
//! growth stays bounded. This only runs when the emitter has at least one
//! module and a finite transform inverse; module-free emitters keep the legacy
//! integration bit-for-bit.
//!
//! # Legacy compatibility
//!
//! New modules never consume the legacy particle RNG stream (randomized
//! `ForceOverLifetime` uses a separate deterministic per-particle key). An
//! emitter with no modules, or with no new modules, behaves bit-for-bit as
//! before. Module defaults are neutral for an emitter at rest: zero
//! linear/orbital/radial velocity and force, `speed_modifier == 1`,
//! `limit == 0` (disabled), zero drag, `dampen == 1` with no limit to apply,
//! white `ColorBySpeed` tints, unit `SizeBySpeed` scale and zero
//! `RotationBySpeed` angular velocity. `InheritVelocity` defaults to
//! `multiplier == 1` and therefore only changes particles spawned while the
//! emitter is moving. `ExternalForces` is a no-op when the scene has no
//! matching volumes and is never sampled when no tracked emitter carries the
//! module; `LifetimeByEmitterSpeed` defaults to a neutral `[1, 1]` multiplier.
//!
//! # Late modules: `CustomData` and `Lights`
//!
//! The last two Unity particle modules are not per-step integration stages.
//! `CustomData` assigns four constant per-particle channels once at spawn (the
//! last authored `CustomData` module wins) into parallel storage; see
//! `custom_data` and [`ParticleSystem::particle_custom_data`]. `Lights` derives
//! a bounded, API-only runtime light list from the live particles after each
//! step and particle mutation (the last authored `Lights` module wins); see
//! `lights` and [`ParticleSystem::particle_lights`]. Neither consumes the
//! legacy particle RNG stream and neither changes [`Particle3D`]'s public
//! layout, so module-free emitters stay bit-for-bit unchanged.
//!
//! # Explicit non-goals
//!
//! Over-lifetime curves and gradients are emitter-level fields (see `curves`
//! and [`ParticleEmitter3D`]), not `ParticleModule3D` variants; they are
//! evaluated after the BySpeed stage and never consume random numbers.
//! Separate axis limits, separate axis rotation and Unity's per-volume
//! external-force falloff, turbulence and influence masks are not part of
//! these modules. `LifetimeByEmitterSpeed` is a two-point linear curve over
//! the speed range rather than an arbitrary Unity curve.
//! Billboard particles only rotate around the view axis (Z); X/Y rotation is
//! not modelled.
//! `InheritVelocity` samples the emitter's movement over the simulation step
//! that spawns the particle (`delta / dt`, bounded to
//! [`ParticleModule3D::MAX_INHERITED_SPEED`]) and does not support Unity's
//! "current velocity" mode.

use super::*;

fn default_one() -> f32 {
    1.0
}
fn default_noise_frequency() -> f32 {
    1.0
}
fn default_noise_octaves() -> u8 {
    1
}
fn default_speed_range() -> [f32; 2] {
    [0.0, 1.0]
}
fn default_tint() -> [f32; 4] {
    [1.0; 4]
}
fn default_unit_scale() -> [f32; 2] {
    [1.0, 1.0]
}
fn default_lifetime_multiplier() -> [f32; 2] {
    [1.0, 1.0]
}
fn default_custom_data_channel() -> [f32; 4] {
    [1.0; 4]
}
fn default_light_range() -> f32 {
    5.0
}
fn default_light_intensity() -> f32 {
    1.0
}
fn default_max_lights() -> u8 {
    8
}

fn finite_bounded(values: impl IntoIterator<Item = f32>, limit: f32) -> bool {
    values
        .into_iter()
        .all(|value| value.is_finite() && value.abs() <= limit)
}

fn valid_speed_range(range: [f32; 2]) -> bool {
    range
        .iter()
        .all(|value| value.is_finite() && (0.0..=ParticleModule3D::MAX_SPEED_RANGE).contains(value))
        && range[0] <= range[1]
}

fn valid_tint(tint: [f32; 4]) -> bool {
    tint.iter()
        .all(|channel| channel.is_finite() && (0.0..=1.0).contains(channel))
}

/// Coordinate space for `VelocityOverLifetime` and `ForceOverLifetime`.
///
/// Particle positions and stored velocities are always world-space. `World`
/// uses the authored vectors literally (with the orbit centre anchored at the
/// emitter origin plus the literal offset); `Local` transforms vectors and
/// orbital axes by the emitter's world matrix (rotation and scale) and the
/// orbital offset from the emitter origin. The default is `World`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParticleModuleSpace3D {
    /// Authored vectors and orbital axes use world axes.
    #[default]
    World,
    /// Authored vectors and orbital axes follow the emitter's world rotation/scale.
    Local,
}

/// One post-spawn behaviour owned by an emitter (Stride-style particle updater).
///
/// Shapes are expressed in the emitter's local space around `offset`; the
/// emitter transform position, rotation and scale therefore move the module.
/// `fixed` is a world-space vector that ignores emitter orientation and scale.
/// `Noise` is also sampled in emitter-local space and its acceleration is
/// rotated back into world space, so a moving or rotating emitter carries the
/// turbulence field with it.
///
/// The four lifecycle families added on top of the force-field/noise/collider
/// modules share the fixed stage order documented in the module header. The
/// sections below record their exact per-step formulas; `dt` is clamped to
/// `0..=1` by [`ParticleSystem::step`] and every authored field is validated
/// before an emitter is accepted.
///
/// ## `VelocityOverLifetime`
///
/// Voxy does not replace the whole velocity with curves every frame. Instead,
/// the module is an additive integration that is applied **before** position
/// integration (and before the force stages):
///
/// * `linear` — acceleration in world units/second²:
///   `velocity += space_vec(linear) * dt`.
/// * `radial` — acceleration in world units/second² along the direction from
///   the orbit centre to the particle (`position - centre`); positive pushes
///   away, negative pulls in, and a particle exactly at the centre is
///   unaffected.
/// * `orbital` — angular velocity in radians/second for each of the space's
///   X, then Y, then Z axes. Each step rotates the particle's offset from the
///   orbit centre by `axis * orbital[i] * dt` (Rodrigues' rotation) and adds
///   the resulting displacement to position integration. The rotation is not
///   stored in velocity, so it neither accumulates unbounded nor interferes
///   with `speed_modifier`.
/// * `orbital_offset` — offsets the orbit centre from the emitter origin.
/// * `speed_modifier` — neutral at `1.0`, bounded to `0.0..=10.0`. After the
///   linear/radial terms it scales the stored velocity by
///   `speed_modifier^dt` (so `2.0` doubles the speed after one second and
///   `0.0` freezes it), and scales the orbital displacement of this module by
///   the same factor. `0.0..=10.0`; values below `1` slow the particle.
/// * `space` — `World` (default) or `Local`; see the `ParticleModuleSpace3D`
///   enum.
///   `linear`, `orbital_offset` and the orbital axes are transformed by the
///   emitter's world matrix in `Local` space. The orbit centre is the emitter's
///   world origin plus the (possibly transformed) `orbital_offset` in both
///   spaces.
///
/// Defaults (`linear = orbital = orbital_offset = 0`, `radial = 0`,
/// `speed_modifier = 1`, `space = World`) are a no-op.
///
/// ## `ForceOverLifetime`
///
/// A constant additive acceleration (`velocity += acceleration * dt`), in
/// units/second², before `LimitVelocityOverLifetime`. `force` follows `space`
/// exactly like `linear` above. With `randomized = true` each particle uses a
/// deterministic, spawn-time unit direction (derived from a per-particle key
/// independent of the legacy RNG stream) and the acceleration magnitude equals
/// `|space_vec(force)|`; the direction stays fixed for that particle's life.
/// Defaults are zero force and `randomized = false`, a no-op.
///
/// ## `LimitVelocityOverLifetime`
///
/// Applied after the velocity/force stages and before position integration, in
/// authored order:
///
/// * `drag` (`0..=1000` per second) first applies exponential drag:
///   `velocity *= exp(-drag * dt)`.
/// * `limit` (`0` = disabled; up to `10_000` world units/second) is the speed
///   cap. When `|velocity| > limit`, the excess is removed in proportion to
///   `dampen` (`0..=1`): `target = limit + (speed - limit) * (1 - dampen)`;
///   `dampen = 1` hard-clamps, `dampen = 0` leaves the speed unchanged.
///   `dampen` defaults to `1`.
///
/// The limit is isotropic: separate per-axis limits and local/world limit
/// spaces are not modelled.
///
/// ## `InheritVelocity`
///
/// At spawn, adds `emitter_velocity * multiplier` to the particle's initial
/// velocity. The emitter velocity is the world-space origin delta over the
/// simulation step (`(origin_now - origin_previous) / dt`), clamped to
/// [`ParticleModule3D::MAX_INHERITED_SPEED`]; it is sampled from the last step,
/// so an initial burst before the first step inherits nothing. `multiplier`
/// can be negative (bounded to `±10`) and defaults to `1`. Multiple
/// `InheritVelocity` modules sum their multipliers. The emitter's own origin
/// tracking already used by `rate_over_distance` feeds this calculation.
///
/// ## `ColorBySpeed`, `SizeBySpeed`, `RotationBySpeed`
///
/// Speed is `|velocity|` after every velocity/force/limit stage, position
/// integration and collider response of the step (world units/second). Each
/// module maps speed through `speed_range = [min, max]`:
/// `t = clamp((speed - min) / (max - min), 0, 1)`; a degenerate range
/// (`min == max`) returns `1` when `speed >= max` and `0` otherwise. All three
/// iterate in authored order and read the same post-step speed.
///
/// The editor and native player keep their existing host contract: they
/// interpolate `size -> end_size` and `color -> end_color` using
/// `age / lifetime` and read `rotation`. The speed modules therefore mutate the
/// host-visible fields from spawn-time base values on every step, without
/// introducing new public fields on [`Particle3D`]:
///
/// * `ColorBySpeed` multiplies both `color` and `end_color` by the RGBA tint
///   interpolated between `tint_min` (at speed `min`) and `tint_max` (at speed
///   `max`). `[1, 1, 1, 1]` (the default) is neutral, so the host's linear
///   `color -> end_color` blend and `(1 - progress)` alpha fade are preserved.
/// * `SizeBySpeed` multiplies both `size` and `end_size` by the scale
///   interpolated between `scale[0]` and `scale[1]`. `[1, 1]` (the default) is
///   neutral; the host's `size -> end_size` interpolation and its `0.5` floor
///   still apply. Scale is bounded to `0..=16`.
/// * `RotationBySpeed` adds the angular speed interpolated between
///   `angular_velocity[0]` and `angular_velocity[1]` (radians/second around the
///   billboard view axis) to the particle's spawn angular velocity; the host
///   already consumes the integrated `rotation`. Defaults to zero, a no-op.
///
/// The base values are captured at spawn alongside the particle, so a speed
/// change never compounds the tint/scale. Removing a BySpeed module through
/// `set_emitter` restores the base colour/size/angular velocity on the next
/// step. Trail snapshots read the same host-visible `color -> end_color`
/// fields, so they reflect the current `ColorBySpeed` tint. The emitter-level
/// `color_over_lifetime` gradient, `size_over_lifetime` and
/// `rotation_over_lifetime` curves run after this stage and compose
/// multiplicatively with the BySpeed results; see `curves`.
///
/// ## `WorldCollision`
///
/// A bounded first step toward Unity's world-collision module: each particle
/// segment-probes the scene's `BoxCollider` and active `CharacterBody` geometry
/// (the same affine boxes as `SceneQueries`) after the legacy `Collider`
/// modules and position integration. One scene-query snapshot is built per
/// step when a tracked emitter carries `WorldCollision`; the whole system
/// shares one `WORLD_COLLISION_QUERY_BUDGET` per step and the snapshot admits
/// at most the crate's 4096-collider query ceiling. When the snapshot cannot be
/// built or the budget is exhausted, the remaining probes of that step are
/// skipped deterministically instead of failing the tick.
///
/// The probe is the segment from the pre-integration position (after any
/// legacy collider response) to the integrated position. An outside-to-inside
/// crossing of a face is a contact; a particle that starts inside a collider is
/// ignored. On contact the position is pushed out `1e-4` along the outward
/// normal and, when `n = velocity · normal < 0`,
/// `velocity = (velocity - normal * n) * (1 - dampen) + normal * (-n * bounce)`.
/// `lifetime_loss` seconds are subtracted from the particle's lifetime (the
/// particle dies when `age >= lifetime`); `kill` instead ends the particle on
/// the contact. At most one contact per particle and module is resolved per
/// step, and later `WorldCollision` modules of that step see no motion. The
/// probe is a straight centre ray (the particle is a point: no radius or
/// sweep), so curved motion and contacts that would only touch its visual
/// radius are not modelled; a contact consumes the rest of the step and a
/// resting particle is re-detected on the next step. `collides_with` optionally
/// filters colliders with the same symmetric `CollisionLayers` rule as other
/// gameplay queries; absent collides with every scene collider.
/// `WorldCollision` needs a `SceneGraph` step: it is skipped in a scene-less
/// `clear()` re-prewarm (all other steps and prewarm passes that have a scene
/// run it). Every resolved contact appends one `ParticleCollisionEvent3D` to
/// the owning system's bounded collision log (`MAX_COLLISION_EVENTS`, oldest
/// dropped first): emitter `owner` / `emitter` id, transient `particle` index,
/// `module` index, the contact `position` on the collider face (before the
/// `1e-4` skin push-out), outward `normal`, pre-response `speed`, `bounced`
/// (true for a non-kill contact) and `killed` (true when this contact removed
/// the particle, either via `kill` or via a `lifetime_loss` death). Read the
/// log with `collision_events`, `drain_collision_events` and
/// `clear_collision_events`; `ParticleSystem::clear` empties it. Events are
/// recorded in particle index then authored module order, including prewarm
/// passes; a contact that kills or exhausts lifetime is logged before removal.
/// Module-free and legacy emitters never record collision events.
///
/// ## `Trigger`
///
/// Samples the particle's post-integration position against the
/// `ParticleFieldShape3D` volume in emitter-local space around `offset` (the
/// same containment convention as `Collider`; the boundary counts as outside).
/// Each crossing of the volume boundary emits exactly one event: Enter on
/// outside -> inside, Exit on inside -> outside. A particle born inside starts
/// inside (no Enter for its birth) and emits Exit when it leaves; an expired,
/// killed or cleared particle emits no synthetic Exit. State is sampled once
/// per step at the endpoint, so a particle that crosses the whole volume in
/// one step is not reported. `kill_on_enter` / `kill_on_exit` end the particle
/// on the corresponding transition after its event is logged with
/// `killed = true`; later trigger modules do not run for it in that step.
/// Editing an emitter's module list through `set_emitter`/`sync` re-baselines
/// the containment state from current positions without logging.
///
/// Events are appended to the owning `ParticleSystem`'s bounded log
/// (`MAX_TRIGGER_EVENTS`, oldest dropped first) as `ParticleTriggerEvent3D`
/// values: emitter `owner`, runtime `emitter` id, transient `particle` index,
/// `module` index, `Enter`/`Exit` kind, world `position` and the `killed` flag.
/// Read them with `ParticleSystem::trigger_events`, `drain_trigger_events` or
/// `clear_trigger_events`; `clear` empties the log and the containment state.
///
/// `emit_on_enter` / `emit_on_exit` optionally name an active emitter (unique
/// `name`, like `ParticleSubEmitter3D::target`) whose descriptor spawns
/// `emit_count` children at the triggering particle's sampled world position
/// on the matching transition. Children inherit `parent_velocity *
/// emit_inherit_velocity`, get recursion depth `parent_depth + 1` and are
/// emitted only while `parent_depth < emit_max_depth` and below
/// `ParticleSubEmitter3D::MAX_DEPTH`; the system `capacity` caps all children.
/// Triggered emission ignores the target's `enabled` flag but requires the
/// target to be an active emitter. It uses the same spawn path as
/// `ParticleSubEmitter3D` rules: children use the target descriptor and
/// modules, are appended after the step's integration loop (first integrated
/// on the next step) and are resolved in particle-index then module-index
/// order before death sub-emitter rules of the same step. A transition that
/// kills logs `killed = true` and still queues its emit action before the
/// particle is removed. The emit fields default to no target (`None`), count
/// `1`, depth `1` and inherit `0.0`, so a legacy `Trigger` spawns nothing and
/// consumes no random numbers. `valid()` rejects malformed target names and
/// out-of-range count/depth/inherit values; build/sync/spawn/set_emitter reject
/// a target that does not name an active emitter.
///
/// ## `ExternalForces`
///
/// Unity-style scene force volumes. A `ParticleExternalForceElement` component
/// (`game.particle-external-force.v1`; see `external_forces`) describes a
/// constant, world-space, axis-aligned `ParticleFieldShape3D` volume at the
/// owning node's world translation plus `offset` (node rotation and scale are
/// ignored, like navigation obstacles) and a world-space `force` acceleration
/// vector. When any tracked emitter carries this module, each `step` resolves
/// the scene's enabled, effectively active volumes once into a bounded
/// snapshot (at most [`MAX_EXTERNAL_FORCE_VOLUMES`] = 32; invalid descriptors
/// and excess volumes are rejected). A particle whose pre-integration position
/// is strictly inside a volume receives that volume's `force`; all containing
/// volumes are summed in scene slot (`NodeId`) order, then scaled by
/// `multiplier` (`0..=100`, default `1`) and by `dt`:
/// `velocity += summed_force * multiplier * dt`. The accumulation runs after
/// the legacy `ForceField`/`Noise` stage and before
/// `LimitVelocityOverLifetime`. Several `ExternalForces` modules on one
/// emitter each add the same summed force in authored order. Inactive nodes
/// and `enabled == false` volumes are ignored; sampling is skipped entirely
/// when no tracked emitter carries the module. Volumes are read live from the
/// scene every step, so edits take effect on the next step without `sync`.
/// The scene-less `clear()` prewarm pass skips the stage, like
/// `WorldCollision`; all prewarm passes with a scene sample it normally.
///
/// ## `LifetimeByEmitterSpeed`
///
/// A two-point linear approximation of Unity's `LifetimeByEmitterSpeed` curve.
/// At spawn only (existing particles keep their lifetime), the emitter's
/// measured speed `s = |emitter_velocity|` is mapped through
/// `speed_range = [min, max]` exactly like the BySpeed modules:
/// `t = clamp((s - min) / (max - min), 0, 1)`; a degenerate range
/// (`min == max`) returns `1` when `s >= max` and `0` otherwise. The spawn
/// lifetime becomes `emitter.lifetime * lerp(lifetime_multiplier[0],
/// lifetime_multiplier[1], t)`. `emitter_velocity` is the same bounded
/// world-space origin-delta measurement used by `InheritVelocity`
/// (`(origin_now - origin_previous) / effective_dt`, clamped to
/// [`ParticleModule3D::MAX_INHERITED_SPEED`], zero before the first step), so
/// a `speed_range` endpoint above that limit is never reached. `speed_range`
/// is bounded to `0..=10000` and `lifetime_multiplier` to `0..=16`; their
/// defaults are `[0, 1]` and `[1, 1]` (a neutral no-op). Multiple modules
/// compose multiplicatively in authored order and the final lifetime is
/// clamped to the range from `ParticleEmitter3D::MIN_LIFETIME` up to
/// `ParticleEmitter3D::MAX_LIFETIME` times
/// `ParticleModule3D::MAX_LIFETIME_MULTIPLIER` (0.01..=960 seconds). Voxy has
/// no lifetime jitter, so the multiplier applies directly to the emitter's
/// `lifetime`. Prewarm holds the emitter at its current transform and measures
/// zero emitter speed, so prewarmed particles use the `speed = 0` end of the
/// mapping; sub-emitter and trigger-spawned children use the target emitter's
/// measured speed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ParticleModule3D {
    ForceField {
        shape: ParticleFieldShape3D,
        #[serde(default)]
        offset: [f32; 3],
        #[serde(default = "default_strength_inside")]
        strength_inside: f32,
        #[serde(default)]
        strength_outside: f32,
        #[serde(default)]
        falloff_start: f32,
        #[serde(default = "default_falloff_end")]
        falloff_end: f32,
        #[serde(default)]
        directed: f32,
        #[serde(default)]
        vortex: f32,
        #[serde(default)]
        repulsive: f32,
        #[serde(default)]
        fixed: [f32; 3],
        #[serde(default = "default_one")]
        energy_conservation: f32,
    },
    Collider {
        shape: ParticleFieldShape3D,
        #[serde(default)]
        offset: [f32; 3],
        #[serde(default)]
        hollow: bool,
        #[serde(default)]
        kill: bool,
        #[serde(default = "default_one")]
        restitution: f32,
        #[serde(default)]
        friction: f32,
    },
    /// Deterministic, time-independent 3D value noise sampled in the emitter's
    /// local space. The resulting vector has length at most one and is applied
    /// as an acceleration of at most `strength` world units per second squared.
    Noise {
        /// Maximum acceleration magnitude; `0.0` bypasses the module entirely.
        #[serde(default = "default_one")]
        strength: f32,
        /// Spatial frequency multiplier in emitter-local space per world unit.
        #[serde(default = "default_noise_frequency")]
        frequency: f32,
        /// Constant local-space translation of the noise lookup position.
        #[serde(default)]
        scroll: [f32; 3],
        /// Integer hash seed selecting the noise pattern.
        #[serde(default)]
        seed: u32,
        /// Fractal octave count in `1..=MAX_NOISE_OCTAVES`.
        #[serde(default = "default_noise_octaves")]
        octaves: u8,
    },
    /// Additive velocity integration applied before position integration.
    ///
    /// `linear` is a world-space acceleration (`velocity += linear * dt`),
    /// `radial` accelerates along the orbit-centre-to-particle direction,
    /// `orbital` rotates the particle around `orbital_offset` on the space's
    /// X/Y/Z axes (radians/second), and `speed_modifier` scales the velocity
    /// (neutral `1.0`, applied as `speed_modifier^dt`). See the enum-level
    /// documentation for the exact formulas. All-zero plus default
    /// `speed_modifier` is a no-op.
    VelocityOverLifetime {
        /// Linear acceleration in world units per second squared.
        #[serde(default)]
        linear: [f32; 3],
        /// Orbital angular velocity around the local/world X, Y and Z axes in
        /// radians per second.
        #[serde(default)]
        orbital: [f32; 3],
        /// Orbit-centre offset from the emitter origin.
        #[serde(default)]
        orbital_offset: [f32; 3],
        /// Outward radial acceleration from the orbit centre, world units per
        /// second squared (negative pulls towards the centre).
        #[serde(default)]
        radial: f32,
        /// Per-second velocity multiplier; `1.0` is neutral.
        #[serde(default = "default_one")]
        speed_modifier: f32,
        /// Coordinate space for `linear`, `orbital_offset` and orbital axes.
        #[serde(default)]
        space: ParticleModuleSpace3D,
    },
    /// Constant additive acceleration (`velocity += force * dt`).
    ForceOverLifetime {
        /// Acceleration in world units per second squared.
        #[serde(default)]
        force: [f32; 3],
        /// Use a deterministic per-particle random unit direction with the
        /// magnitude of `force` instead of its authored direction.
        #[serde(default)]
        randomized: bool,
        /// Coordinate space for `force`.
        #[serde(default)]
        space: ParticleModuleSpace3D,
    },
    /// Speed limit, exponential drag and partial dampening applied after the
    /// step's velocity/force stages and before position integration.
    LimitVelocityOverLifetime {
        /// Maximum speed in world units per second; `0.0` disables the cap.
        #[serde(default)]
        limit: f32,
        /// Fraction of the excess speed removed when above `limit`
        /// (`0` = none, `1` = hard clamp).
        #[serde(default = "default_one")]
        dampen: f32,
        /// Exponential drag coefficient per second (`velocity *= exp(-drag * dt)`).
        #[serde(default)]
        drag: f32,
    },
    /// Inherit the emitter's measured movement velocity at particle spawn.
    InheritVelocity {
        /// Multiplier on the emitter's world-space step velocity (`±10`).
        #[serde(default = "default_one")]
        multiplier: f32,
    },
    /// Tint the particle according to its current speed.
    ColorBySpeed {
        /// Speed range `[min, max]` in world units per second.
        #[serde(default = "default_speed_range")]
        speed_range: [f32; 2],
        /// RGBA multiplier at `speed_range[0]` (white is neutral).
        #[serde(default = "default_tint")]
        tint_min: [f32; 4],
        /// RGBA multiplier at `speed_range[1]`.
        #[serde(default = "default_tint")]
        tint_max: [f32; 4],
    },
    /// Scale the particle's start/end size according to its current speed.
    SizeBySpeed {
        /// Speed range `[min, max]` in world units per second.
        #[serde(default = "default_speed_range")]
        speed_range: [f32; 2],
        /// Size multiplier at `speed_range[0]` and `speed_range[1]`
        /// (`[1, 1]` is neutral).
        #[serde(default = "default_unit_scale")]
        scale: [f32; 2],
    },
    /// Add a speed-dependent billboard spin rate (radians/second around the
    /// view axis) to the particle's spawn angular velocity.
    RotationBySpeed {
        /// Speed range `[min, max]` in world units per second.
        #[serde(default = "default_speed_range")]
        speed_range: [f32; 2],
        /// Spin rate range in radians/second added at `speed_range[0]` and
        /// `speed_range[1]`.
        #[serde(default)]
        angular_velocity: [f32; 2],
    },
    /// Collide the particle with the scene's `BoxCollider` and active
    /// `CharacterBody` support geometry. See the enum-level docs for the
    /// probe, response and bounded-budget semantics.
    WorldCollision {
        /// Restitution along the contact normal in `0..=1`: `1` reflects the
        /// normal speed unchanged, `0` removes it.
        #[serde(default = "default_one")]
        bounce: f32,
        /// Fraction of the tangential velocity removed on contact in `0..=1`.
        #[serde(default)]
        dampen: f32,
        /// Seconds subtracted from the particle's lifetime on each contact.
        #[serde(default)]
        lifetime_loss: f32,
        /// Kill the particle on the first contact instead of bouncing.
        #[serde(default)]
        kill: bool,
        /// Optional symmetric collision-layer filter; absent collides with
        /// every scene collider.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        collides_with: Option<crate::CollisionLayers>,
    },
    /// Detect the particle entering or leaving a bounded volume and log the
    /// transition in the owning `ParticleSystem`'s bounded trigger event log;
    /// optionally emit children from a named active emitter.
    Trigger {
        shape: ParticleFieldShape3D,
        #[serde(default)]
        offset: [f32; 3],
        /// Kill the particle when it crosses into the volume.
        #[serde(default)]
        kill_on_enter: bool,
        /// Kill the particle when it crosses out of the volume.
        #[serde(default)]
        kill_on_exit: bool,
        /// Optional unique `name` of an active emitter spawned on `Enter`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        emit_on_enter: Option<String>,
        /// Optional unique `name` of an active emitter spawned on `Exit`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        emit_on_exit: Option<String>,
        /// Children spawned per triggering particle on a matching transition.
        #[serde(default = "default_sub_emitter_count")]
        emit_count: u32,
        /// Children may be emitted while the triggering particle depth is below this.
        #[serde(default = "default_sub_emitter_max_depth")]
        emit_max_depth: u32,
        /// Fraction of the triggering particle's velocity added to each child.
        #[serde(default)]
        emit_inherit_velocity: f32,
    },
    /// Add the summed force of the active scene external-force volumes that
    /// contain the particle, scaled by `multiplier` and `dt`, to its velocity
    /// before the limit stage. See the enum-level docs for the volume, order
    /// and budget semantics.
    ExternalForces {
        /// Multiplier on the summed volume force (`0..=100`, default `1.0`).
        #[serde(default = "default_one")]
        multiplier: f32,
    },
    /// Multiply the particle's spawn lifetime by a two-point linear function
    /// of the emitter's measured speed. Existing particles keep their lifetime;
    /// see the enum-level docs for the mapping, clamps and prewarm semantics.
    LifetimeByEmitterSpeed {
        /// Measured emitter-speed range `[min, max]` in world units/second
        /// (`0..=10000`).
        #[serde(default = "default_speed_range")]
        speed_range: [f32; 2],
        /// Lifetime multiplier at `speed_range[0]` and `speed_range[1]`
        /// (`0..=16`; `[1, 1]` is neutral).
        #[serde(default = "default_lifetime_multiplier")]
        lifetime_multiplier: [f32; 2],
    },
    /// Unity-style Custom Data: four constant `[f32; 4]` channels assigned to
    /// every particle spawned by the emitter. The serde default of each
    /// channel is `[1.0; 4]`. Multiple `CustomData` modules do not sum or
    /// compose: the last authored module wins (Unity has one Custom Data
    /// module per system). Values are constant for the particle's lifetime,
    /// finite and bounded to `±MAX_CUSTOM_DATA_COMPONENT` (1,000,000). See
    /// `custom_data` for the storage, emit-parameter override and query rules.
    CustomData {
        /// First channel (`[1, 1, 1, 1]` by default).
        #[serde(default = "default_custom_data_channel")]
        vector0: [f32; 4],
        /// Second channel (`[1, 1, 1, 1]` by default).
        #[serde(default = "default_custom_data_channel")]
        vector1: [f32; 4],
        /// Third channel (`[1, 1, 1, 1]` by default).
        #[serde(default = "default_custom_data_channel")]
        vector2: [f32; 4],
        /// Fourth channel (`[1, 1, 1, 1]` by default).
        #[serde(default = "default_custom_data_channel")]
        vector3: [f32; 4],
    },
    /// Unity-style particle lights: derive a bounded runtime light list from
    /// the emitter's live particles (see `lights`). This is derived state, not
    /// a per-step integration stage: the last authored `Lights` module wins,
    /// at most `max_lights` lights are reported per emitter and at most
    /// `MAX_PARTICLE_LIGHTS` per system. Lights are API-only: no host renderer
    /// consumes them yet.
    Lights {
        /// Base RGBA light colour, each channel in `0.0..=1.0`; default white.
        #[serde(default = "default_tint")]
        color: [f32; 4],
        /// Base light range in world units (`0.0..=1000.0`, default `5.0`).
        #[serde(default = "default_light_range")]
        range: f32,
        /// Base light intensity (`0.0..=1000.0`, default `1.0`).
        #[serde(default = "default_light_intensity")]
        intensity: f32,
        /// Maximum lights this emitter contributes (`1..=64`, default `8`).
        #[serde(default = "default_max_lights")]
        max_lights: u8,
        /// Multiply the light colour by the particle's host-visible colour.
        #[serde(default = "default_true")]
        use_particle_color: bool,
        /// Multiply the light range by the particle's host-visible size.
        #[serde(default)]
        size_affects_range: bool,
        /// Multiply the light intensity by the particle's host-visible alpha.
        #[serde(default)]
        alpha_affects_intensity: bool,
    },
}

impl ParticleModule3D {
    /// Maximum modules accepted on one emitter.
    pub const MAX_PER_EMITTER: usize = 16;
    /// Largest accepted noise octave count.
    pub const MAX_NOISE_OCTAVES: u8 = 8;
    /// Largest accepted noise frequency multiplier.
    pub const MAX_NOISE_FREQUENCY: f32 = 1_000.0;
    /// Largest accepted linear/radial/force acceleration component.
    pub const MAX_ACCELERATION: f32 = 10_000.0;
    /// Largest accepted orbital angular speed in radians per second.
    pub const MAX_ORBITAL_SPEED: f32 = 1_000.0;
    /// Largest accepted orbit-centre offset in world units.
    pub const MAX_ORBITAL_OFFSET: f32 = 1_000.0;
    /// Largest accepted `speed_modifier` per-second velocity multiplier.
    pub const MAX_SPEED_MODIFIER: f32 = 10.0;
    /// Largest accepted `LimitVelocityOverLifetime::limit` in world units/second.
    pub const MAX_SPEED_LIMIT: f32 = 10_000.0;
    /// Largest accepted `LimitVelocityOverLifetime::drag` coefficient per second.
    pub const MAX_DRAG: f32 = 1_000.0;
    /// Largest accepted `InheritVelocity::multiplier` magnitude.
    pub const MAX_INHERIT_MULTIPLIER: f32 = 10.0;
    /// Largest emitter speed (world units/second) that `InheritVelocity` takes.
    pub const MAX_INHERITED_SPEED: f32 = 1_000.0;
    /// Largest accepted `speed_range` endpoint for the BySpeed modules.
    pub const MAX_SPEED_RANGE: f32 = 10_000.0;
    /// Largest accepted `SizeBySpeed::scale` multiplier.
    pub const MAX_SIZE_SCALE: f32 = 16.0;
    /// Largest accepted `RotationBySpeed::angular_velocity` in radians/second.
    pub const MAX_ROTATION_SPEED: f32 = 1_000.0;
    /// Largest accepted `ExternalForces::multiplier`.
    pub const MAX_EXTERNAL_FORCE_MULTIPLIER: f32 = 100.0;
    /// Largest accepted `LifetimeByEmitterSpeed::lifetime_multiplier` endpoint.
    pub const MAX_LIFETIME_MULTIPLIER: f32 = 16.0;
    /// Largest accepted `WorldCollision::lifetime_loss` in seconds. It matches
    /// the emitter's maximum `lifetime` (60 s).
    pub const MAX_WORLD_LIFETIME_LOSS: f32 = 60.0;
    /// Upper bound on the speed leaving the velocity/force/limit stages before
    /// position integration. It keeps compounded `speed_modifier` growth and
    /// extreme legacy field forces finite over a long particle lifetime.
    pub const MAX_PARTICLE_SPEED: f32 = 1_000_000.0;
    /// Largest accepted magnitude of any `CustomData` channel component.
    pub const MAX_CUSTOM_DATA_COMPONENT: f32 = 1_000_000.0;
    /// Largest accepted `Lights::range` in world units.
    pub const MAX_LIGHT_RANGE: f32 = 1_000.0;
    /// Largest accepted `Lights::intensity`.
    pub const MAX_LIGHT_INTENSITY: f32 = 1_000.0;
    /// Largest accepted `Lights::max_lights` (lights per emitter).
    pub const MAX_LIGHTS_PER_EMITTER: u8 = 64;

    #[expect(
        clippy::too_many_lines,
        reason = "one validation table keeps every module variant's bounds visible together"
    )]
    #[must_use]
    pub fn valid(&self) -> bool {
        match self {
            Self::ForceField {
                shape,
                offset,
                strength_inside,
                strength_outside,
                falloff_start,
                falloff_end,
                directed,
                vortex,
                repulsive,
                fixed,
                energy_conservation,
            } => {
                shape.valid()
                    && finite_bounded(offset.iter().copied(), 1000.0)
                    && finite_bounded([*strength_inside, *strength_outside], 10_000.0)
                    && falloff_start.is_finite()
                    && falloff_end.is_finite()
                    && *falloff_start >= 0.0
                    && *falloff_end > *falloff_start
                    && *falloff_end <= 10.0
                    && finite_bounded([*directed, *vortex, *repulsive], 10_000.0)
                    && finite_bounded(fixed.iter().copied(), 10_000.0)
                    && energy_conservation.is_finite()
                    && (0.0..=1.0).contains(energy_conservation)
            }
            Self::Collider {
                shape,
                offset,
                hollow: _,
                kill: _,
                restitution,
                friction,
            } => {
                shape.valid()
                    && finite_bounded(offset.iter().copied(), 1000.0)
                    && restitution.is_finite()
                    && (0.0..=1.0).contains(restitution)
                    && friction.is_finite()
                    && (0.0..=1.0).contains(friction)
            }
            Self::Noise {
                strength,
                frequency,
                scroll,
                seed: _,
                octaves,
            } => {
                strength.is_finite()
                    && strength.abs() <= 10_000.0
                    && frequency.is_finite()
                    && (0.0..=Self::MAX_NOISE_FREQUENCY).contains(frequency)
                    && finite_bounded(scroll.iter().copied(), 10_000.0)
                    && (1..=Self::MAX_NOISE_OCTAVES).contains(octaves)
            }
            Self::VelocityOverLifetime {
                linear,
                orbital,
                orbital_offset,
                radial,
                speed_modifier,
                space: _,
            } => {
                finite_bounded(linear.iter().copied(), Self::MAX_ACCELERATION)
                    && finite_bounded(orbital.iter().copied(), Self::MAX_ORBITAL_SPEED)
                    && finite_bounded(orbital_offset.iter().copied(), Self::MAX_ORBITAL_OFFSET)
                    && radial.is_finite()
                    && radial.abs() <= Self::MAX_ACCELERATION
                    && speed_modifier.is_finite()
                    && (0.0..=Self::MAX_SPEED_MODIFIER).contains(speed_modifier)
            }
            Self::ForceOverLifetime {
                force,
                randomized: _,
                space: _,
            } => finite_bounded(force.iter().copied(), Self::MAX_ACCELERATION),
            Self::LimitVelocityOverLifetime {
                limit,
                dampen,
                drag,
            } => {
                limit.is_finite()
                    && (0.0..=Self::MAX_SPEED_LIMIT).contains(limit)
                    && dampen.is_finite()
                    && (0.0..=1.0).contains(dampen)
                    && drag.is_finite()
                    && (0.0..=Self::MAX_DRAG).contains(drag)
            }
            Self::InheritVelocity { multiplier } => {
                multiplier.is_finite() && multiplier.abs() <= Self::MAX_INHERIT_MULTIPLIER
            }
            Self::ColorBySpeed {
                speed_range,
                tint_min,
                tint_max,
            } => valid_speed_range(*speed_range) && valid_tint(*tint_min) && valid_tint(*tint_max),
            Self::SizeBySpeed { speed_range, scale } => {
                valid_speed_range(*speed_range)
                    && scale.iter().all(|value| {
                        value.is_finite() && (0.0..=Self::MAX_SIZE_SCALE).contains(value)
                    })
            }
            Self::RotationBySpeed {
                speed_range,
                angular_velocity,
            } => {
                valid_speed_range(*speed_range)
                    && finite_bounded(angular_velocity.iter().copied(), Self::MAX_ROTATION_SPEED)
            }
            Self::WorldCollision {
                bounce,
                dampen,
                lifetime_loss,
                kill: _,
                collides_with: _,
            } => {
                bounce.is_finite()
                    && (0.0..=1.0).contains(bounce)
                    && dampen.is_finite()
                    && (0.0..=1.0).contains(dampen)
                    && lifetime_loss.is_finite()
                    && (0.0..=Self::MAX_WORLD_LIFETIME_LOSS).contains(lifetime_loss)
            }
            Self::Trigger {
                shape,
                offset,
                kill_on_enter: _,
                kill_on_exit: _,
                emit_on_enter,
                emit_on_exit,
                emit_count,
                emit_max_depth,
                emit_inherit_velocity,
            } => {
                shape.valid()
                    && finite_bounded(offset.iter().copied(), 1000.0)
                    && emit_on_enter.as_deref().is_none_or(valid_emitter_name)
                    && emit_on_exit.as_deref().is_none_or(valid_emitter_name)
                    && (1..=ParticleSubEmitter3D::MAX_COUNT).contains(emit_count)
                    && (1..=ParticleSubEmitter3D::MAX_DEPTH).contains(emit_max_depth)
                    && emit_inherit_velocity.is_finite()
                    && (0.0..=1.0).contains(emit_inherit_velocity)
            }
            Self::ExternalForces { multiplier } => {
                multiplier.is_finite()
                    && (0.0..=Self::MAX_EXTERNAL_FORCE_MULTIPLIER).contains(multiplier)
            }
            Self::LifetimeByEmitterSpeed {
                speed_range,
                lifetime_multiplier,
            } => {
                valid_speed_range(*speed_range)
                    && lifetime_multiplier.iter().all(|value| {
                        value.is_finite() && (0.0..=Self::MAX_LIFETIME_MULTIPLIER).contains(value)
                    })
            }
            Self::CustomData {
                vector0,
                vector1,
                vector2,
                vector3,
            } => [vector0, vector1, vector2, vector3].iter().all(|channel| {
                finite_bounded(channel.iter().copied(), Self::MAX_CUSTOM_DATA_COMPONENT)
            }),
            Self::Lights {
                color,
                range,
                intensity,
                max_lights,
                use_particle_color: _,
                size_affects_range: _,
                alpha_affects_intensity: _,
            } => {
                valid_tint(*color)
                    && range.is_finite()
                    && (0.0..=Self::MAX_LIGHT_RANGE).contains(range)
                    && intensity.is_finite()
                    && (0.0..=Self::MAX_LIGHT_INTENSITY).contains(intensity)
                    && (1..=Self::MAX_LIGHTS_PER_EMITTER).contains(max_lights)
            }
        }
    }
}
