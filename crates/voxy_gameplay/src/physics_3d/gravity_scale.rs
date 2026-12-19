//! Unity `Rigidbody.gravityScale` parity: per-body effective gravity.
//!
//! [`RigidGravityScale3D`] (`game.rigid-gravity-scale-3d.v1`) is a scene-side
//! descriptor attached to the same owner as a dynamic 3D body: a box, sphere,
//! capsule, identity composite or extended (capsule / locally rotated part)
//! composite. Mesh scenes and oriented joint scenes use the same owner set.
//! Static, kinematic and empty owners are rejected, and every descriptor is
//! validated even on inactive nodes (like the other physics descriptors) so an
//! inactive component cannot hide invalid values or an invalid owner.
//!
//! Each `Scene3dPhysics::step` (and therefore `step_with_platform`) applies a
//! per-body velocity impulse after the damping hook and before the selected
//! solver snapshots its state:
//!
//! - `velocity += (gravity_scale - 1) * gravity * dt`
//!
//! The selected solver then adds its usual `gravity * dt` exactly once, so the
//! tick's effective acceleration is `gravity_scale * gravity`. The impulse is
//! applied before the solver so every branch (legacy mixed, oriented
//! box/sphere/capsule, oriented composite, oriented mesh and oriented joint)
//! sees the effective gravity in its initial velocity: CCD sweeps, contacts,
//! joints and moving-platform anchors start from the scaled velocity. The
//! impulse runs once per step, never per solver iteration.
//!
//! Scale `0` cancels gravity, negative values invert it, `2` doubles it and
//! `1.0` (or an absent component) skips the plan entirely so legacy scenes stay
//! bit-exact. A zero world gravity also skips the plan (the impulse would be
//! zero). The timestep and gravity are not validated here: an invalid value
//! leaves the plan empty so the selected solver reports exactly the error it
//! reported before and nothing changes. If a step with a valid plan is rejected
//! (for example an invalid iteration count), the pre-impulse velocities are
//! restored; the damping undo runs after it, so both hooks restore together.
//!
//! Bodies that start the tick asleep are skipped: solvers skip gravity for
//! sleeping bodies as well, so a gravity-scale edit does not wake a sleeping
//! body and a resting zero-scale body does not fall. The scale takes effect
//! once the body wakes through the existing wake conditions. Solver-side sleep
//! and support heuristics (`settle` slope tests, gravity-fraction sleep
//! thresholds, spring balance probes) still read the world gravity vector
//! rather than a per-body effective gravity, so non-default scales do not
//! rewrite those eligibility rules: a sleeping body woken mid-tick by a joint
//! gets the unscaled gravity for that tick, and slope/ceiling support
//! classification still assumes the world gravity direction.
//!
//! Gravity scale is not checkpoint runtime state: it is read from the scene
//! graph on every step, so a restored graph re-derives it from its component
//! and removing or editing the component applies on the next tick.

use super::*;

/// Inclusive lower bound for `gravity_scale`.
pub const MIN_RIGID_GRAVITY_SCALE_3D: f32 = -10.0;
/// Inclusive upper bound for `gravity_scale`.
pub const MAX_RIGID_GRAVITY_SCALE_3D: f32 = 10.0;

/// Unity-style per-body gravity multiplier for one dynamic 3D body, authored
/// on the body's owner.
///
/// `gravity_scale` defaults to `1.0`, which is an exact legacy no-op. Values
/// must be finite and in `-10..=10`: `0` cancels gravity, negative values
/// invert it and `2` doubles it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RigidGravityScale3D {
    /// Per-body gravity multiplier (default `1.0`).
    #[serde(default = "default_gravity_scale")]
    pub gravity_scale: f32,
}

fn default_gravity_scale() -> f32 {
    1.0
}

impl Default for RigidGravityScale3D {
    fn default() -> Self {
        Self {
            gravity_scale: default_gravity_scale(),
        }
    }
}

impl RigidGravityScale3D {
    /// Whether `gravity_scale` is finite and within `-10..=10`.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.gravity_scale.is_finite()
            && (MIN_RIGID_GRAVITY_SCALE_3D..=MAX_RIGID_GRAVITY_SCALE_3D)
                .contains(&self.gravity_scale)
    }

    /// The per-body effective gravity `gravity * gravity_scale`.
    #[must_use]
    pub fn effective_gravity(&self, gravity: [f64; 3]) -> [f64; 3] {
        let scale = f64::from(self.gravity_scale);
        [gravity[0] * scale, gravity[1] * scale, gravity[2] * scale]
    }
}

/// Validates every `game.rigid-gravity-scale-3d.v1` descriptor in the scene,
/// active or inactive. The owner must carry a dynamic 3D rigid body
/// (`RigidBody3D`, `RigidSphere3D`, `RigidCapsule3D` or `RigidComposite3D`).
///
/// # Errors
/// Reports invalid bounds on `{owner:?}` and orphan owners (static, kinematic
/// or empty).
pub(super) fn validate(scene: &SceneGraph) -> Result<(), GameplayError> {
    for (owner, component) in scene.components::<RigidGravityScale3D>() {
        if !component.valid() {
            return Err(format!(
                "invalid game.rigid-gravity-scale-3d.v1 descriptor on {owner:?}: gravity_scale must be finite and in {MIN_RIGID_GRAVITY_SCALE_3D}..={MAX_RIGID_GRAVITY_SCALE_3D}"
            )
            .into());
        }
        if !crate::body_ownership::dynamic_3d(scene, owner)? {
            return Err(format!(
                "game.rigid-gravity-scale-3d.v1 requires a same-owner dynamic 3D rigid body (box, sphere, capsule or composite) ({owner:?})"
            )
            .into());
        }
    }
    Ok(())
}

/// Per-body gravity impulses for one step, keyed by owning dynamic body.
pub(super) struct GravityScaleStep {
    impulses: Vec<(NodeId, [f64; 3])>,
}

impl GravityScaleStep {
    /// Reads the scene-side gravity scale for one step. The descriptor and
    /// owner are validated on every call. An invalid timestep or gravity
    /// leaves the plan empty so the solver reports exactly the same error and
    /// nothing changes; a zero world gravity also leaves it empty because the
    /// impulse is zero.
    pub(super) fn from_scene(
        scene: &SceneGraph,
        gravity: [f64; 3],
        dt: f64,
    ) -> Result<Self, GameplayError> {
        validate(scene)?;
        let mut impulses = Vec::new();
        let valid_step = dt.is_finite() && dt > 0.0 && dt <= 1.0;
        if valid_step && gravity.iter().all(|value| value.is_finite()) && gravity != [0.0; 3] {
            for (owner, component) in scene.components::<RigidGravityScale3D>() {
                let scale = f64::from(component.gravity_scale);
                if scale == 1.0 {
                    continue;
                }
                let factor = scale - 1.0;
                impulses.push((
                    owner,
                    [
                        factor * gravity[0] * dt,
                        factor * gravity[1] * dt,
                        factor * gravity[2] * dt,
                    ],
                ));
            }
        }
        Ok(Self { impulses })
    }

    pub(super) fn is_empty(&self) -> bool {
        self.impulses.is_empty()
    }

    fn impulse(&self, owner: NodeId) -> Option<[f64; 3]> {
        self.impulses
            .iter()
            .find(|(candidate, _)| *candidate == owner)
            .map(|&(_, impulse)| impulse)
    }
}

/// Pre-impulse dynamic velocities, restored when a scaled step is rejected so
/// a failed tick leaves the solver state untouched.
pub(super) struct GravityScaleUndo {
    bodies: Vec<[f64; 3]>,
    spheres: Vec<[f64; 3]>,
    capsules: Vec<[f64; 3]>,
    groups: Vec<[f64; 3]>,
}

impl GravityScaleUndo {
    pub(super) fn restore(self, physics: &mut Scene3dPhysics) {
        for (entry, velocity) in physics.bodies.iter_mut().zip(self.bodies) {
            entry.body.velocity = velocity;
        }
        for (entry, velocity) in physics.spheres.iter_mut().zip(self.spheres) {
            entry.body.velocity = velocity;
        }
        for (entry, velocity) in physics.capsules.iter_mut().zip(self.capsules) {
            entry.body.velocity = velocity;
        }
        for (group, velocity) in physics.groups.iter_mut().zip(self.groups) {
            group.velocity = velocity;
        }
    }
}

fn add_impulse(velocity: &mut [f64; 3], impulse: [f64; 3]) {
    velocity[0] += impulse[0];
    velocity[1] += impulse[1];
    velocity[2] += impulse[2];
}

impl Scene3dPhysics {
    /// Applies one step's per-body gravity-scale impulse to every awake
    /// dynamic body kind before the selected solver snapshots its state:
    /// single boxes, legacy composite part boxes (whose owner is the composite
    /// root), extended composites (whose authoritative velocity lives on the
    /// group), spheres and capsules. Sleeping bodies are skipped so the
    /// descriptor never wakes them. Returns `None` when no non-unit scale is
    /// authored (the bit-exact legacy path) or an undo snapshot to restore if
    /// the step is rejected.
    pub(super) fn apply_rigid_gravity_scale(
        &mut self,
        step: &GravityScaleStep,
    ) -> Option<GravityScaleUndo> {
        if step.is_empty() {
            return None;
        }
        let mut undo = GravityScaleUndo {
            bodies: Vec::with_capacity(self.bodies.len()),
            spheres: Vec::with_capacity(self.spheres.len()),
            capsules: Vec::with_capacity(self.capsules.len()),
            groups: Vec::with_capacity(self.groups.len()),
        };
        for entry in &mut self.bodies {
            undo.bodies.push(entry.body.velocity);
            if !entry.body.sleeping
                && let Some(impulse) = step.impulse(entry.owner)
            {
                add_impulse(&mut entry.body.velocity, impulse);
            }
        }
        for entry in &mut self.spheres {
            undo.spheres.push(entry.body.velocity);
            if !entry.body.sleeping
                && let Some(impulse) = step.impulse(entry.owner)
            {
                add_impulse(&mut entry.body.velocity, impulse);
            }
        }
        for entry in &mut self.capsules {
            undo.capsules.push(entry.body.velocity);
            if !entry.body.sleeping
                && let Some(impulse) = step.impulse(entry.owner)
            {
                add_impulse(&mut entry.body.velocity, impulse);
            }
        }
        for group in &mut self.groups {
            undo.groups.push(group.velocity);
            // Legacy composites mirror their state on part boxes (handled
            // above); only extended groups keep authoritative velocity here.
            if group.is_extended()
                && !group.sleeping
                && let Some(impulse) = step.impulse(group.owner)
            {
                add_impulse(&mut group.velocity, impulse);
            }
        }
        Some(undo)
    }
}
