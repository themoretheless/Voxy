//! Unity `Rigidbody.drag` / `angularDrag` parity: per-step velocity damping.
//!
//! [`RigidDamping3D`] (`game.rigid-damping-3d.v1`) is a scene-side descriptor
//! attached to the same owner as a dynamic 3D body: a box, sphere, capsule,
//! identity composite or extended (capsule / locally rotated part) composite.
//! Mesh scenes and oriented joint scenes use the same owner set. Static,
//! kinematic and empty owners are rejected, and every descriptor is validated
//! even on inactive nodes (like the other physics descriptors) so an inactive
//! damping component cannot hide invalid values or an invalid owner.
//!
//! Each `Scene3dPhysics::step` (and therefore `step_with_platform`) applies the
//! Unity drag convention exactly once before the selected solver snapshots its
//! state:
//!
//! - `velocity *= exp(-linear_damping * dt)`
//! - `angular_velocity *= exp(-angular_damping * dt)`
//!
//! The multiplication runs for every dynamic body kind and every solver branch
//! (legacy mixed, oriented box/sphere/capsule, oriented composite, oriented
//! mesh and oriented joint). Zero damping is skipped bit for bit, so legacy
//! scenes without a component (or with `0` values) keep their exact behaviour.
//! Sleeping flags are never touched: damping does not wake a sleeping body.
//! The timestep is not validated here; an invalid timestep leaves the damping
//! plan empty so the selected solver reports exactly the error it reported
//! before. If a damped step fails before publishing, the pre-damping velocities
//! are restored (a rejected tick leaves solver state untouched).
//!
//! Damping is not checkpoint runtime state: it is read from the scene graph on
//! every step, so a restored graph re-derives it from its component and
//! removing the component stops damping on the next tick.

use super::*;

/// Inclusive upper bound for `linear_damping` and `angular_damping`.
pub const MAX_RIGID_DAMPING_3D: f32 = 100.0;

/// Unity-style drag for one dynamic 3D body, authored on the body's owner.
///
/// Both fields default to `0`, which is an exact no-op. Values must be finite
/// and in `0..=100`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RigidDamping3D {
    /// Exponential linear velocity decay rate per second (`velocity *= exp(-k dt)`).
    #[serde(default)]
    pub linear_damping: f32,
    /// Exponential angular velocity decay rate per second
    /// (`angular_velocity *= exp(-k dt)`).
    #[serde(default)]
    pub angular_damping: f32,
}

impl RigidDamping3D {
    /// Whether both damping rates are finite and within `0..=100`.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.linear_damping.is_finite()
            && (0.0..=MAX_RIGID_DAMPING_3D).contains(&self.linear_damping)
            && self.angular_damping.is_finite()
            && (0.0..=MAX_RIGID_DAMPING_3D).contains(&self.angular_damping)
    }
}

/// Validates every `game.rigid-damping-3d.v1` descriptor in the scene, active
/// or inactive. The owner must carry a dynamic 3D rigid body (`RigidBody3D`,
/// `RigidSphere3D`, `RigidCapsule3D` or `RigidComposite3D`).
///
/// # Errors
/// Reports invalid bounds on `{owner:?}` and orphan owners (static, kinematic
/// or empty).
pub(super) fn validate(scene: &SceneGraph) -> Result<(), GameplayError> {
    for (owner, damping) in scene.components::<RigidDamping3D>() {
        if !damping.valid() {
            return Err(format!(
                "invalid game.rigid-damping-3d.v1 descriptor on {owner:?}: linear_damping and angular_damping must be finite and in 0..={MAX_RIGID_DAMPING_3D}"
            )
            .into());
        }
        if !crate::body_ownership::dynamic_3d(scene, owner)? {
            return Err(format!(
                "game.rigid-damping-3d.v1 requires a same-owner dynamic 3D rigid body (box, sphere, capsule or composite) ({owner:?})"
            )
            .into());
        }
    }
    Ok(())
}

/// Damping multipliers for one step, keyed by owning dynamic body.
pub(super) struct DampingStep {
    factors: Vec<(NodeId, f64, f64)>,
}

impl DampingStep {
    /// Reads the scene-side damping for one step. The descriptor and owner are
    /// validated on every call; a timestep the solvers reject leaves the plan
    /// empty so the solver reports exactly the same error and nothing changes.
    pub(super) fn from_scene(scene: &SceneGraph, dt: f64) -> Result<Self, GameplayError> {
        validate(scene)?;
        let mut factors = Vec::new();
        if !(dt.is_finite() && dt > 0.0 && dt <= 1.0) {
            return Ok(Self { factors });
        }
        for (owner, damping) in scene.components::<RigidDamping3D>() {
            let linear = f64::from(damping.linear_damping);
            let angular = f64::from(damping.angular_damping);
            if linear == 0.0 && angular == 0.0 {
                continue;
            }
            factors.push((
                owner,
                if linear == 0.0 {
                    1.0
                } else {
                    libm::exp(-linear * dt)
                },
                if angular == 0.0 {
                    1.0
                } else {
                    libm::exp(-angular * dt)
                },
            ));
        }
        Ok(Self { factors })
    }

    pub(super) fn is_empty(&self) -> bool {
        self.factors.is_empty()
    }

    fn factor(&self, owner: NodeId) -> Option<(f64, f64)> {
        self.factors
            .iter()
            .find(|(candidate, _, _)| *candidate == owner)
            .map(|&(_, linear, angular)| (linear, angular))
    }
}

/// Pre-damping dynamic velocities, restored when a damped step is rejected so
/// a failed tick leaves the solver state untouched.
pub(super) struct DampingUndo {
    bodies: Vec<([f64; 3], [f64; 3])>,
    spheres: Vec<([f64; 3], [f64; 3])>,
    capsules: Vec<([f64; 3], [f64; 3])>,
    groups: Vec<([f64; 3], [f64; 3])>,
}

impl DampingUndo {
    pub(super) fn restore(self, physics: &mut Scene3dPhysics) {
        for (entry, (velocity, angular_velocity)) in physics.bodies.iter_mut().zip(self.bodies) {
            entry.body.velocity = velocity;
            entry.body.angular_velocity = angular_velocity;
        }
        for (entry, (velocity, angular_velocity)) in physics.spheres.iter_mut().zip(self.spheres) {
            entry.body.velocity = velocity;
            entry.body.angular_velocity = angular_velocity;
        }
        for (entry, (velocity, angular_velocity)) in physics.capsules.iter_mut().zip(self.capsules)
        {
            entry.body.velocity = velocity;
            entry.body.angular_velocity = angular_velocity;
        }
        for (group, (velocity, angular_velocity)) in physics.groups.iter_mut().zip(self.groups) {
            group.velocity = velocity;
            group.angular_velocity = angular_velocity;
        }
    }
}

fn scaled(value: [f64; 3], factor: f64) -> [f64; 3] {
    [value[0] * factor, value[1] * factor, value[2] * factor]
}

impl Scene3dPhysics {
    /// Applies one step's exponential linear/angular damping to every dynamic
    /// body kind before the selected solver snapshots its state: single boxes,
    /// legacy composite part boxes (whose owner is the composite root), extended
    /// composites (whose authoritative velocity lives on the group), spheres
    /// and capsules. Sleeping flags are untouched. Returns `None` when no
    /// nonzero damping is authored (the bit-exact legacy path) or an undo
    /// snapshot to restore if the step is rejected.
    pub(super) fn apply_rigid_damping(&mut self, step: &DampingStep) -> Option<DampingUndo> {
        if step.is_empty() {
            return None;
        }
        let mut undo = DampingUndo {
            bodies: Vec::with_capacity(self.bodies.len()),
            spheres: Vec::with_capacity(self.spheres.len()),
            capsules: Vec::with_capacity(self.capsules.len()),
            groups: Vec::with_capacity(self.groups.len()),
        };
        for entry in &mut self.bodies {
            let snapshot = (entry.body.velocity, entry.body.angular_velocity);
            undo.bodies.push(snapshot);
            if let Some((linear, angular)) = step.factor(entry.owner) {
                if linear != 1.0 {
                    entry.body.velocity = scaled(snapshot.0, linear);
                }
                if angular != 1.0 {
                    entry.body.angular_velocity = scaled(snapshot.1, angular);
                }
            }
        }
        for entry in &mut self.spheres {
            let snapshot = (entry.body.velocity, entry.body.angular_velocity);
            undo.spheres.push(snapshot);
            if let Some((linear, angular)) = step.factor(entry.owner) {
                if linear != 1.0 {
                    entry.body.velocity = scaled(snapshot.0, linear);
                }
                if angular != 1.0 {
                    entry.body.angular_velocity = scaled(snapshot.1, angular);
                }
            }
        }
        for entry in &mut self.capsules {
            let snapshot = (entry.body.velocity, entry.body.angular_velocity);
            undo.capsules.push(snapshot);
            if let Some((linear, angular)) = step.factor(entry.owner) {
                if linear != 1.0 {
                    entry.body.velocity = scaled(snapshot.0, linear);
                }
                if angular != 1.0 {
                    entry.body.angular_velocity = scaled(snapshot.1, angular);
                }
            }
        }
        for group in &mut self.groups {
            let snapshot = (group.velocity, group.angular_velocity);
            undo.groups.push(snapshot);
            // Legacy composites mirror their state on part boxes (handled
            // above); only extended groups keep authoritative velocity here.
            if group.is_extended()
                && let Some((linear, angular)) = step.factor(group.owner)
            {
                if linear != 1.0 {
                    group.velocity = scaled(snapshot.0, linear);
                }
                if angular != 1.0 {
                    group.angular_velocity = scaled(snapshot.1, angular);
                }
            }
        }
        Some(undo)
    }
}
