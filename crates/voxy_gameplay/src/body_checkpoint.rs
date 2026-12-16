//! Ordinary scene transforms store f32 translations and rotations. Resuming
//! integration from those rounded centres and velocities changes contact times.
//! Keep the f64 bits of every dynamic part, including runtime material/mass
//! edits and dynamic-sphere angular state. Version one contained one velocity
//! per owner and is still accepted on an explicitly v1 read. Version two stored
//! exact linear state only; version three adds angular velocity and orientation
//! for spherical bodies; version four adds angular velocity and orientation for
//! oriented boxes; version five adds angular velocity and orientation for
//! oriented capsules; version six adds angular velocity and orientation for
//! oriented composite parts (composites are stored as records in the `bodies`
//! family, one motion per part); version seven is the oriented triangle-mesh
//! scene layout; version eight is the mesh-free oriented joint scene layout;
//! version nine is the oriented joint+mesh scene layout; version ten is the
//! extended composite layout, written when the checkpoint carries extended
//! composite dynamic state (a capsule part or per-part local rotation in a
//! dynamic composite). Static composites, including capsule/rotated static
//! colliders, are scene data and add no records: a static-only extended scene
//! keeps the historical empty/dynamic layout (v1 when it has no dynamic state).
//! Versions seven through ten carry the same dynamic records as version six
//! (angular state for boxes, spheres, capsules and composite parts plus exact
//! composite root origins); the static triangle mesh itself lives in the scene
//! save, so it has no checkpoint records. Angular records are version-gated per
//! body family: a v3 checkpoint must not carry box angular state, a v4 record
//! carries it for boxes and spheres but not capsules, and a v5 record carries
//! it for boxes, spheres and capsules. Composite parts are box records, so v4
//! and v5 require their identity/zero angular fields (legacy composites are
//! translation-only) while a non-identity/rotating composite requires v6-v10,
//! and a v6-v10 record carries angular state for every family. Extended dynamic
//! composites (v10) store their part motions in the `bodies` family exactly
//! like box composites; static-only extended colliders write nothing. The
//! static triangle mesh (v7/v9) and the joint descriptors (v8/v9) live in the scene
//! save, so neither has checkpoint records. Legacy v1-v4
//! saves restore capsules with zero angular velocity and the orientation read
//! from the rebuilt scene transform; legacy v1-v5 saves restore composites on
//! the translation-only layout with the orientation read from the rebuilt
//! scene.

use crate::GameplayError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use voxy_scene::{NodeId, ObjectId, SceneGraph};

/// A save contains both the scene and the solver. Accept exactly the position
/// the scene writer would have published, including subpixel precise roots.
pub(super) fn check_position<const N: usize>(
    scene: &SceneGraph,
    owner: NodeId,
    center: [f64; N],
) -> Result<(), GameplayError> {
    let expected = scene.local_translation_f64(owner)?.to_array();
    let precise = scene.precise_translation_bits(owner)?.is_some();
    for (actual, expected) in center.into_iter().zip(expected) {
        let published = if precise {
            actual
        } else {
            f64::from(actual as f32)
        };
        if published != expected {
            return Err("saved body position differs from the scene transform".into());
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub(super) enum SavedBody<Bits, Velocity> {
    Exact {
        owner: ObjectId,
        parts: Vec<Motion<Bits>>,
    },
    Legacy {
        owner: ObjectId,
        velocity: Velocity,
        #[serde(default)]
        sleeping: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Motion<T> {
    pub(super) center: T,
    pub(super) velocity: T,
    pub(super) mass: u64,
    pub(super) friction: u64,
    pub(super) restitution: u64,
    pub(super) sleeping: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) angular_velocity: Option<[u64; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) orientation: Option<[u64; 4]>,
}

type Exact<const N: usize> = Motion<[u64; N]>;
pub(super) type Record<const N: usize> = SavedBody<[u64; N], [f32; N]>;

/// Owner identity of a checkpoint record (exact or legacy layout).
pub(super) fn record_owner(record: &Record<3>) -> &ObjectId {
    match record {
        SavedBody::Exact { owner, .. } | SavedBody::Legacy { owner, .. } => owner,
    }
}

pub(super) trait Dynamic<const N: usize>: Copy {
    /// First checkpoint version that stores angular velocity and orientation
    /// bits for this body family. `u32::MAX` means the family never carries
    /// angular records (its angular state, if any, lives in a separate field).
    const ANGULAR_VERSION: u32 = u32::MAX;
    fn snapshot(self) -> Exact<N>;
    /// Snapshot encoded for a specific checkpoint version. Angular-capable
    /// families omit angular fields below their [`Dynamic::ANGULAR_VERSION`]
    /// so an older checkpoint never carries unsupported fields.
    fn snapshot_for(self, version: u32) -> Exact<N> {
        let _ = version;
        self.snapshot()
    }
    fn restore(&mut self, state: &Exact<N>);
}

macro_rules! dynamic_body {
    ($body:ty, $dimension:literal) => {
        impl Dynamic<$dimension> for $body {
            fn snapshot(self) -> Exact<$dimension> {
                Motion {
                    center: self.center.map(f64::to_bits),
                    velocity: self.velocity.map(f64::to_bits),
                    mass: self.mass.to_bits(),
                    friction: self.friction.to_bits(),
                    restitution: self.restitution.to_bits(),
                    sleeping: self.sleeping,
                    angular_velocity: None,
                    orientation: None,
                }
            }

            fn restore(&mut self, state: &Exact<$dimension>) {
                self.center = state.center.map(f64::from_bits);
                self.velocity = state.velocity.map(f64::from_bits);
                self.mass = f64::from_bits(state.mass);
                self.friction = f64::from_bits(state.friction);
                self.restitution = f64::from_bits(state.restitution);
                self.sleeping = state.sleeping;
            }
        }
    };
}

dynamic_body!(physics::rigid_2d::Body2D, 2);
dynamic_body!(physics::rigid_3d::Body3D, 3);
dynamic_body!(physics::capsule_3d::CapsuleBody3D, 3);

impl Dynamic<3> for physics::sphere_3d::SphereBody3D {
    const ANGULAR_VERSION: u32 = 3;

    fn snapshot(self) -> Exact<3> {
        Motion {
            center: self.center.map(f64::to_bits),
            velocity: self.velocity.map(f64::to_bits),
            mass: self.mass.to_bits(),
            friction: self.friction.to_bits(),
            restitution: self.restitution.to_bits(),
            sleeping: self.sleeping,
            angular_velocity: Some(self.angular_velocity.map(f64::to_bits)),
            orientation: Some(self.orientation.map(f64::to_bits)),
        }
    }

    fn restore(&mut self, state: &Exact<3>) {
        self.center = state.center.map(f64::from_bits);
        self.velocity = state.velocity.map(f64::from_bits);
        self.mass = f64::from_bits(state.mass);
        self.friction = f64::from_bits(state.friction);
        self.restitution = f64::from_bits(state.restitution);
        self.sleeping = state.sleeping;
        match (state.angular_velocity, state.orientation) {
            (Some(velocity), Some(orientation)) => {
                self.angular_velocity = velocity.map(f64::from_bits);
                self.orientation = orientation.map(f64::from_bits);
            }
            // Legacy v1/v2 records predate sphere rotation: restore the
            // stable non-rotating state.
            _ => {
                self.angular_velocity = [0.0; 3];
                self.orientation = [0.0, 0.0, 0.0, 1.0];
            }
        }
    }
}

impl Dynamic<3> for physics::oriented_3d::ObbBody3D {
    const ANGULAR_VERSION: u32 = 4;

    fn snapshot(self) -> Exact<3> {
        Motion {
            center: self.center.map(f64::to_bits),
            velocity: self.velocity.map(f64::to_bits),
            mass: self.mass.to_bits(),
            friction: self.friction.to_bits(),
            restitution: self.restitution.to_bits(),
            sleeping: self.sleeping,
            angular_velocity: Some(self.angular_velocity.map(f64::to_bits)),
            orientation: Some(self.orientation.map(f64::to_bits)),
        }
    }

    fn snapshot_for(self, version: u32) -> Exact<3> {
        let mut state = self.snapshot();
        if version < Self::ANGULAR_VERSION {
            state.angular_velocity = None;
            state.orientation = None;
        }
        state
    }

    fn restore(&mut self, state: &Exact<3>) {
        self.center = state.center.map(f64::from_bits);
        self.velocity = state.velocity.map(f64::from_bits);
        self.mass = f64::from_bits(state.mass);
        self.friction = f64::from_bits(state.friction);
        self.restitution = f64::from_bits(state.restitution);
        self.sleeping = state.sleeping;
        match (state.angular_velocity, state.orientation) {
            (Some(velocity), Some(orientation)) => {
                self.angular_velocity = velocity.map(f64::from_bits);
                self.orientation = orientation.map(f64::from_bits);
            }
            // Legacy v1-v3 records predate box rotation: zero angular velocity
            // and keep the orientation read from the rebuilt scene transform.
            _ => {
                self.angular_velocity = [0.0; 3];
            }
        }
    }
}

impl Dynamic<3> for physics::oriented_capsule_3d::OrientedCapsuleBody3D {
    const ANGULAR_VERSION: u32 = 5;

    fn snapshot(self) -> Exact<3> {
        // The capsule axis is authoritative, matching the capsule solver: a
        // stale orientation is resynchronised from `axis` before encoding so
        // the saved orientation reflects the geometry that will be simulated.
        let mut body = self;
        let _ = body.sync_orientation_from_axis();
        Motion {
            center: body.center.map(f64::to_bits),
            velocity: body.velocity.map(f64::to_bits),
            mass: body.mass.to_bits(),
            friction: body.friction.to_bits(),
            restitution: body.restitution.to_bits(),
            sleeping: body.sleeping,
            angular_velocity: Some(body.angular_velocity.map(f64::to_bits)),
            orientation: Some(body.orientation.map(f64::to_bits)),
        }
    }

    fn snapshot_for(self, version: u32) -> Exact<3> {
        let mut state = self.snapshot();
        if version < Self::ANGULAR_VERSION {
            state.angular_velocity = None;
            state.orientation = None;
        }
        state
    }

    fn restore(&mut self, state: &Exact<3>) {
        self.center = state.center.map(f64::from_bits);
        self.velocity = state.velocity.map(f64::from_bits);
        self.mass = f64::from_bits(state.mass);
        self.friction = f64::from_bits(state.friction);
        self.restitution = f64::from_bits(state.restitution);
        self.sleeping = state.sleeping;
        match (state.angular_velocity, state.orientation) {
            (Some(velocity), Some(orientation)) => {
                let orientation = orientation.map(f64::from_bits);
                self.angular_velocity = velocity.map(f64::from_bits);
                self.orientation = orientation;
                // The capsule symmetry axis is the rotated local +Y of the unit
                // orientation; keep both fields in sync.
                self.axis = physics::oriented_3d::quat_rotate(orientation, [0.0, 1.0, 0.0]);
            }
            // Legacy v1-v4 records predate capsule rotation: zero angular
            // velocity and keep the orientation/axis read from the rebuilt
            // scene transform.
            _ => {
                self.angular_velocity = [0.0; 3];
            }
        }
    }
}

/// Snapshot of one extended composite part motion for checkpoint capture and
/// restore. Parts share the composite's centre-of-mass velocity, angular
/// velocity and sleeping flag (like legacy composite parts); their centres and
/// orientations are the world part frame (`root + R * local_offset`,
/// `R * local_orientation`). Angular state is required from v6 (extended
/// composites only exist from v10).
#[derive(Clone, Copy, Debug)]
pub(super) struct PartMotion {
    pub(super) center: [f64; 3],
    pub(super) velocity: [f64; 3],
    pub(super) angular_velocity: [f64; 3],
    pub(super) orientation: [f64; 4],
    pub(super) mass: f64,
    pub(super) friction: f64,
    pub(super) restitution: f64,
    pub(super) sleeping: bool,
}

impl Dynamic<3> for PartMotion {
    const ANGULAR_VERSION: u32 = 6;

    fn snapshot(self) -> Exact<3> {
        Motion {
            center: self.center.map(f64::to_bits),
            velocity: self.velocity.map(f64::to_bits),
            mass: self.mass.to_bits(),
            friction: self.friction.to_bits(),
            restitution: self.restitution.to_bits(),
            sleeping: self.sleeping,
            angular_velocity: Some(self.angular_velocity.map(f64::to_bits)),
            orientation: Some(self.orientation.map(f64::to_bits)),
        }
    }

    fn snapshot_for(self, version: u32) -> Exact<3> {
        let mut state = self.snapshot();
        if version < Self::ANGULAR_VERSION {
            state.angular_velocity = None;
            state.orientation = None;
        }
        state
    }

    fn restore(&mut self, state: &Exact<3>) {
        self.center = state.center.map(f64::from_bits);
        self.velocity = state.velocity.map(f64::from_bits);
        self.mass = f64::from_bits(state.mass);
        self.friction = f64::from_bits(state.friction);
        self.restitution = f64::from_bits(state.restitution);
        self.sleeping = state.sleeping;
        if let (Some(velocity), Some(orientation)) = (state.angular_velocity, state.orientation) {
            self.angular_velocity = velocity.map(f64::from_bits);
            self.orientation = orientation.map(f64::from_bits);
        }
    }
}

impl<const N: usize> Exact<N> {
    /// True when angular velocity/orientation fields are present in this
    /// record.
    pub(super) fn angular_present(&self) -> bool {
        self.angular_velocity.is_some() || self.orientation.is_some()
    }

    fn valid_angular(&self) -> bool {
        match (self.angular_velocity, self.orientation) {
            (None, None) => true,
            (Some(velocity), Some(orientation)) if N == 3 => {
                velocity.iter().all(|&bits| {
                    let value = f64::from_bits(bits);
                    value.is_finite() && (value as f32).is_finite()
                }) && physics::sphere_3d::is_unit_orientation(orientation.map(f64::from_bits))
            }
            _ => false,
        }
    }

    pub(super) fn validate(&self) -> Result<(), GameplayError> {
        let mass = f64::from_bits(self.mass);
        let friction = f64::from_bits(self.friction);
        if self
            .center
            .iter()
            .chain(&self.velocity)
            .any(|&v| !(f64::from_bits(v) as f32).is_finite())
            || !mass.is_finite()
            || mass <= 0.
            || !mass.recip().is_finite()
            || !friction.is_finite()
            || friction < 0.
            || !(0. ..=1.).contains(&f64::from_bits(self.restitution))
            || !self.valid_angular()
        {
            return Err("invalid rigid body checkpoint state".into());
        }
        Ok(())
    }
}

pub(super) fn capture<const N: usize, B: Dynamic<N>>(
    version: u32,
    bodies: impl Iterator<Item = (NodeId, B)>,
    identify: &impl Fn(NodeId) -> Option<ObjectId>,
) -> Result<Vec<Record<N>>, GameplayError> {
    let mut groups = BTreeMap::<ObjectId, (NodeId, Vec<Exact<N>>)>::new();
    for (node, body) in bodies {
        let owner = identify(node).ok_or("unidentified physics body")?;
        let (first, parts) = groups.entry(owner).or_insert_with(|| (node, Vec::new()));
        if *first != node {
            return Err("duplicate rigid body identity".into());
        }
        let state = body.snapshot_for(version);
        state.validate()?;
        parts.push(state);
    }
    Ok(groups
        .into_iter()
        .map(|(owner, (_, parts))| SavedBody::Exact { owner, parts })
        .collect())
}

/// Resolve and stage every owner. Callers swap in the returned bodies only
/// after all shape families pass, so a bad capsule cannot update a box.
pub(super) fn prepare<const N: usize, B: Dynamic<N>>(
    version: u32,
    records: &[Record<N>],
    bodies: impl Iterator<Item = (NodeId, B)>,
    resolve: &impl Fn(&ObjectId) -> Option<NodeId>,
) -> Result<Vec<B>, GameplayError> {
    if !matches!(version, 1..=10) || (N != 3 && version > 2) {
        return Err("unsupported rigid body checkpoint version".into());
    }
    let mut grouped = BTreeMap::<NodeId, Vec<usize>>::new();
    let mut staged = Vec::new();
    for (node, body) in bodies {
        grouped.entry(node).or_default().push(staged.len());
        staged.push(body);
    }
    if grouped.len() != records.len() {
        return Err("rigid body checkpoint count mismatch".into());
    }
    for record in records {
        let (SavedBody::Exact { owner, .. } | SavedBody::Legacy { owner, .. }) = record;
        let node = resolve(owner).ok_or("unresolved physics owner")?;
        let indices = grouped
            .remove(&node)
            .ok_or("missing or duplicate physics owner")?;
        match record {
            SavedBody::Exact { parts, .. } if version >= 2 && indices.len() == parts.len() => {
                for (&index, part) in indices.iter().zip(parts) {
                    let angular = part.angular_present();
                    let required = version >= B::ANGULAR_VERSION;
                    if angular != required {
                        return Err("rigid body checkpoint layout mismatch".into());
                    }
                    part.validate()?;
                    staged[index].restore(part);
                }
            }
            SavedBody::Legacy {
                velocity, sleeping, ..
            } if version == 1 => {
                for index in indices {
                    let mut state = staged[index].snapshot();
                    state.velocity = velocity.map(|v| f64::from(v).to_bits());
                    state.sleeping = *sleeping;
                    state.angular_velocity = None;
                    state.orientation = None;
                    state.validate()?;
                    staged[index].restore(&state);
                }
            }
            _ => return Err("rigid body checkpoint layout mismatch".into()),
        }
    }
    Ok(staged)
}
