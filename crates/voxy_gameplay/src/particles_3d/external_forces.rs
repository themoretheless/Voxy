//! Unity-style scene external-force volumes for `ParticleModule3D::ExternalForces`.
//!
//! A [`ParticleExternalForceElement`] is a scene component (schema
//! `game.particle-external-force.v1`) attached to an effectively active scene
//! node. It describes a constant, world-space, axis-aligned volume in the
//! shared [`ParticleFieldShape3D`] family and a world-space acceleration vector
//! applied to every particle that lies strictly inside that volume.
//!
//! # Semantics
//!
//! * The volume centre is the owning node's composed world translation plus
//!   `offset`, which is expressed in world axes. Node rotation and scale are
//!   ignored (the same convention as navigation obstacles), so the volume is
//!   always axis-aligned and its shape is never rotated or scaled. `force` is
//!   a world-space acceleration vector and is never rotated or scaled either.
//! * Up to [`MAX_EXTERNAL_FORCE_VOLUMES`] enabled, effectively active volumes
//!   participate. Components on inactive nodes and components with
//!   `enabled == false` are ignored and do not count toward the budget.
//!   [`ParticleSystem::build`], [`ParticleSystem::sync`] and
//!   [`validate_particle_external_forces`] reject malformed descriptors
//!   and scenes with more than 32 enabled active volumes.
//! * Volumes are read from the scene on every `step`, and only when at least
//!   one tracked emitter carries an `ExternalForces` module. The bounded scan
//!   (`SceneGraph::active_components`, scene slot / `NodeId` order) is the
//!   only per-step scene iteration this feature adds; edits to a volume take
//!   effect on the next step without `sync`.
//! * Containment uses the same strict `shape_contains` convention as
//!   `Collider`/`Trigger`: the boundary counts as outside. The sampled position
//!   is the particle's pre-integration position for that step, matching
//!   `ForceField` and `Noise`.
//! * Every containing volume contributes its `force` once. The containing
//!   forces are summed in scene slot (`NodeId`) order — the deterministic order
//!   of `SceneGraph::active_components` — then scaled by the module's
//!   `multiplier` and by `dt` and added to velocity before the
//!   `LimitVelocityOverLifetime` stage. Floating-point addition is not
//!   associative, so the slot order is part of the contract: moving a volume to
//!   a node with a different slot can change the low bits of the sum.
//! * `ExternalForces` is skipped in the scene-less `clear()` prewarm pass (the
//!   same limitation as `WorldCollision`); every prewarm pass that has a scene
//!   (`build`, `sync` admission, `spawn`) samples the volumes exactly like a
//!   normal step.
//!
//! # Explicit non-goals
//!
//! Per-volume multipliers, turbulence, falloff, influence masks/layer filters,
//! rotated or scaled volumes, and Unity's per-volume force curves are not
//! modelled; every volume is a constant world-space acceleration.

use super::*;

fn default_enabled() -> bool {
    true
}

/// One world-space constant force volume attached to an active scene node.
///
/// A Unity-style external-force volume for
/// [`ParticleModule3D::ExternalForces`]. The volume is axis-aligned: the
/// owning node's composed world translation is its origin, `offset` is added
/// in world axes, and node rotation/scale are ignored (like navigation
/// obstacles). `force` is a world-space acceleration vector. The volume is
/// sampled from the live scene on every `ParticleSystem::step`; see the
/// `external_forces` module documentation for containment, ordering and budget
/// semantics. Attach it on an effectively active node; components on inactive
/// nodes and components with `enabled == false` are ignored.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParticleExternalForceElement {
    /// World-space volume shape around the node's world translation + `offset`.
    pub shape: ParticleFieldShape3D,
    /// World-axis offset added to the node's world translation (`±1000`).
    #[serde(default)]
    pub offset: [f32; 3],
    /// Constant world-space acceleration inside the volume (`±10000`).
    pub force: [f32; 3],
    /// Disabled volumes are ignored and do not count toward the volume budget.
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

impl ParticleExternalForceElement {
    /// Largest accepted world-space force component (world units/second²).
    pub const MAX_FORCE_ACCELERATION: f32 = 10_000.0;
    /// Largest accepted `offset` component in world units.
    pub const MAX_OFFSET: f32 = 1_000.0;

    #[must_use]
    pub fn valid(&self) -> bool {
        self.shape.valid()
            && self
                .offset
                .iter()
                .all(|value| value.is_finite() && value.abs() <= Self::MAX_OFFSET)
            && self
                .force
                .iter()
                .all(|value| value.is_finite() && value.abs() <= Self::MAX_FORCE_ACCELERATION)
    }
}

/// One validated, active volume resolved for the current step.
#[derive(Clone, Copy, Debug)]
pub(super) struct ExternalForceVolume {
    pub shape: ParticleFieldShape3D,
    pub center: Vec3,
    pub force: Vec3,
}

/// Validates every external-force descriptor in `scene` (including inactive
/// nodes) and the enabled/active volume budget. This is the metadata hook for
/// `validate_common_game_descriptors` (see `validate_particle_external_forces`).
pub(super) fn validate(scene: &SceneGraph) -> Result<(), GameplayError> {
    if scene
        .components::<ParticleExternalForceElement>()
        .any(|(_, element)| !element.valid())
    {
        return Err("invalid game.particle-external-force.v1 descriptor".into());
    }
    let active_enabled = scene
        .active_components::<ParticleExternalForceElement>()
        .filter(|(_, element)| element.enabled)
        .take(MAX_EXTERNAL_FORCE_VOLUMES + 1)
        .count();
    if active_enabled > MAX_EXTERNAL_FORCE_VOLUMES {
        return Err("particle external force volume capacity".into());
    }
    Ok(())
}

/// Resolves the active, enabled volumes of `scene` in scene slot
/// (`NodeId`) order for one step. The caller only invokes this when a tracked
/// emitter has an `ExternalForces` module, so a module-free emitter never pays
/// the scene scan.
pub(super) fn collect(scene: &SceneGraph) -> Result<Vec<ExternalForceVolume>, GameplayError> {
    let mut volumes = Vec::new();
    for (owner, element) in scene.active_components::<ParticleExternalForceElement>() {
        if !element.valid() {
            return Err("invalid game.particle-external-force.v1 descriptor".into());
        }
        if !element.enabled {
            continue;
        }
        if volumes.len() >= MAX_EXTERNAL_FORCE_VOLUMES {
            return Err("particle external force volume capacity".into());
        }
        let world = scene.world_matrix(owner)?;
        if !world.is_finite() {
            return Err("invalid particle external force transform".into());
        }
        let center = world.w_axis.truncate() + Vec3::from_array(element.offset);
        if !center.is_finite() {
            return Err("invalid particle external force transform".into());
        }
        volumes.push(ExternalForceVolume {
            shape: element.shape,
            center,
            force: Vec3::from_array(element.force),
        });
    }
    Ok(volumes)
}

/// Sums the world-space force of every volume containing `position`, in the
/// deterministic slice (`NodeId`) order. The boundary counts as outside.
pub(super) fn sample_force(volumes: &[ExternalForceVolume], position: Vec3) -> Vec3 {
    let mut force = Vec3::ZERO;
    for volume in volumes {
        if shape_contains(&volume.shape, position - volume.center) {
            force += volume.force;
        }
    }
    force
}
