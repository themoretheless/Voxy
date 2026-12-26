//! Pose-sampled 2D trigger overlaps over the 2D rigid-body scene.
//!
//! [`BoxTrigger2D`] is a non-blocking oriented rectangle on a root node. Its
//! local translation `(x, y)` is the rectangle centre, its X/Y scale multiplies
//! `half_extents`, and its Z rotation is the counter-clockwise angle in
//! radians. These are the same transform conventions as the 2D rigid bodies:
//! only root nodes, planar Z rotations, finite transforms and positive X/Y
//! scale are accepted. A trigger node may not also own a [`RigidBody2D`] or
//! [`StaticBody2D`]; that ambiguous ownership is rejected (including when the
//! node is inactive or the descriptor is disabled).
//!
//! [`Scene2dTriggerTracker`] samples active, enabled triggers against active
//! [`RigidBody2D`] dynamic body boxes only. [`StaticBody2D`] static boxes are
//! obstacles, not tracked colliders, and never produce trigger pairs. Overlap
//! is exact SAT on the four box axes (`physics::oriented_2d::sat_gap_2d`);
//! boxes that merely touch count as overlapping (gap `<= 0`). The sample uses
//! the poses published in the scene, so call [`Scene2dTriggerTracker::update`]
//! after `Scene2dPhysics::step` (or any authored trigger/body movement). The
//! check is pose-sampled, not swept: motion that crosses a trigger between two
//! samples does not emit Enter/Exit.
//!
//! Events follow the 3D trigger tracker convention: exits precede enters and
//! each phase is ordered by `(trigger, collider)` node identity. Persistent
//! overlaps do not emit again. A trigger that is disabled/inactive emits an
//! exit for its live pairs instead of entering; a removed body, trigger or
//! component is likewise reported as an exit on the next update using the old
//! handles. Hosts call [`Scene2dTriggerTracker::update`] once per accepted
//! fixed step after the 2D solver and dispatch the returned [`TriggerEvent`]s
//! through their existing trigger path. Delivery order is deterministic: the
//! unchanged 3D tracker sequence first, then the 2D sequence (exits before
//! enters, each phase ordered by `(trigger, collider)` node identity). Every
//! event is dispatched once.
//!
//! Active pairs are saved by durable [`ObjectId`] in
//! [`Scene2dTriggerCheckpoint`], including pairs whose participants were
//! removed while an exit is still pending. An absent (`None`) checkpoint is the
//! legacy state: the tracker starts with no pairs, so a currently overlapping
//! body enters on the next update instead of replaying an old enter.
use super::{RigidBody2D, StaticBody2D, body_geometry, rotation_2d};
use crate::GameplayError;
use physics::oriented_2d::{Obb2, sat_gap_2d};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use voxy_scene::{
    NodeId, ObjectId, SceneCheckpointView, SceneGraph, SceneId, TriggerEvent, TriggerPhase,
};

/// Largest number of simultaneously active trigger pairs a tracker accepts.
pub const MAX_TRIGGER_PAIRS_2D: usize = 65_536;
/// Largest number of `BoxTrigger2D` descriptors in one scene.
pub const MAX_TRIGGERS_2D: usize = 4_096;
/// Version written into [`Scene2dTriggerCheckpoint`].
const CHECKPOINT_VERSION: u32 = 1;

/// Oriented 2D trigger rectangle authored on a root node.
///
/// The node translation is the centre, its X/Y scale multiplies `half_extents`
/// and its Z rotation is the counter-clockwise angle in radians. Disabled
/// descriptors are still validated but never sampled; disabling a trigger
/// emits exits for its tracked pairs.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoxTrigger2D {
    /// Half extents before the node X/Y scale is applied.
    pub half_extents: [f32; 2],
    /// Whether the trigger is sampled. Defaults to true and omitted JSON means
    /// enabled; inactive/disabled triggers are still validated.
    #[serde(default = "enabled_by_default")]
    pub enabled: bool,
}

const fn enabled_by_default() -> bool {
    true
}

impl BoxTrigger2D {
    /// Finite, strictly positive half extents.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.half_extents
            .iter()
            .all(|value| value.is_finite() && *value > 0.0)
    }
}

/// Durable active-pair state for [`Scene2dTriggerTracker`].
///
/// `pairs` holds `[trigger, collider]` durable identities in canonical sorted
/// order. Version 1 is the only supported wire version. `pairs` defaults to
/// empty so a `{"version":1}` legacy/minimal object restores as no active
/// pairs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene2dTriggerCheckpoint {
    pub version: u32,
    #[serde(default)]
    pub pairs: Vec<[ObjectId; 2]>,
}

/// Active trigger overlaps sampled from one 2D scene generation.
///
/// The tracker compares the current pose sample against its previous active
/// pair set and returns only transitions. `pairs` is exposed in ascending
/// `(trigger, collider)` node identity order; [`Self::update`] emits exits
/// first, then enters, each in that order. `max_pairs` bounds the number of
/// simultaneous active pairs; exceeding it is an error and leaves the previous
/// pair set untouched.
#[derive(Debug)]
pub struct Scene2dTriggerTracker {
    scene: SceneId,
    pairs: BTreeSet<(NodeId, NodeId)>,
    max_pairs: usize,
}

impl Scene2dTriggerTracker {
    /// Creates an empty tracker bound to `scene.identity()`.
    ///
    /// Validates every `BoxTrigger2D` descriptor and transform (including
    /// inactive and disabled triggers) and the active [`RigidBody2D`] geometry
    /// before returning. `max_pairs` may be zero; it is then an error for any
    /// overlap to be active.
    /// # Errors
    /// Rejects an invalid trigger/body descriptor or transform, a trigger
    /// sharing a node with a 2D body, more than [`MAX_TRIGGERS_2D`] triggers
    /// and a `max_pairs` above [`MAX_TRIGGER_PAIRS_2D`].
    pub fn new(scene: &SceneGraph, max_pairs: usize) -> Result<Self, GameplayError> {
        if max_pairs > MAX_TRIGGER_PAIRS_2D {
            return Err("2D trigger pair limit exceeds the supported maximum".into());
        }
        sample_state(scene)?;
        Ok(Self {
            scene: scene.identity(),
            pairs: BTreeSet::new(),
            max_pairs,
        })
    }

    /// Rebuilds a tracker and restores an optional checkpoint. `None` is the
    /// legacy absent state and starts with no active pairs.
    /// # Errors
    /// Rejects everything [`Self::new`] rejects and every tampered checkpoint
    /// [`Self::restore`] rejects.
    pub fn from_checkpoint(
        scene: &SceneCheckpointView<'_>,
        checkpoint: Option<&Scene2dTriggerCheckpoint>,
        max_pairs: usize,
    ) -> Result<Self, GameplayError> {
        let mut tracker = Self::new(scene.graph, max_pairs)?;
        tracker.restore(scene, checkpoint)?;
        Ok(tracker)
    }

    /// Maximum number of simultaneous active trigger pairs.
    #[must_use]
    pub fn max_pairs(&self) -> usize {
        self.max_pairs
    }

    /// Number of currently tracked active pairs.
    #[must_use]
    pub fn len(&self) -> usize {
        self.pairs.len()
    }

    /// Whether no trigger pair is currently active.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }

    /// Whether `(trigger, collider)` is currently tracked as overlapping.
    #[must_use]
    pub fn contains(&self, trigger: NodeId, collider: NodeId) -> bool {
        self.pairs.contains(&(trigger, collider))
    }

    /// Currently tracked pairs in ascending `(trigger, collider)` node identity
    /// order.
    pub fn pairs(&self) -> impl Iterator<Item = (NodeId, NodeId)> + '_ {
        self.pairs.iter().copied()
    }

    /// Forgets all active pairs without emitting events. A later update reports
    /// currently overlapping pairs as enters again.
    pub fn clear(&mut self) {
        self.pairs.clear();
    }

    /// Samples the current scene pose and returns Enter/Exit transitions.
    ///
    /// Exits precede enters; each phase is ordered by `(trigger, collider)` node
    /// identity. Persistent overlaps emit nothing. A trigger that is inactive,
    /// disabled or removed, and a body that is inactive or removed, emits an
    /// exit for any live pair on this tick. The previous pair set is replaced
    /// only after all validation and capacity checks succeed, so an error
    /// leaves it unchanged.
    /// # Errors
    /// Rejects a foreign scene, malformed trigger/body descriptors or
    /// transforms (including inactive triggers) and a sample whose active pairs
    /// would exceed `max_pairs`.
    pub fn update(&mut self, scene: &SceneGraph) -> Result<Vec<TriggerEvent>, GameplayError> {
        self.ensure_scene(scene)?;
        let (triggers, bodies) = sample_state(scene)?;
        let mut next = BTreeSet::new();
        for &(trigger, trigger_box) in &triggers {
            for &(collider, body_box) in &bodies {
                if sat_gap_2d(trigger_box, body_box) <= 0.0 {
                    next.insert((trigger, collider));
                    if next.len() > self.max_pairs {
                        return Err("2D trigger pair capacity exceeded".into());
                    }
                }
            }
        }
        let mut events = Vec::with_capacity(self.pairs.len() + next.len());
        events.extend(
            self.pairs
                .difference(&next)
                .map(|&(trigger, collider)| TriggerEvent {
                    trigger,
                    collider,
                    phase: TriggerPhase::Exit,
                }),
        );
        events.extend(
            next.difference(&self.pairs)
                .map(|&(trigger, collider)| TriggerEvent {
                    trigger,
                    collider,
                    phase: TriggerPhase::Enter,
                }),
        );
        self.pairs = next;
        Ok(events)
    }

    /// Captures active pairs using durable scene identities.
    ///
    /// Pairs whose participants were removed remain representable when the
    /// checkpoint view still reserves their identity, so a restore can deliver
    /// the pending exit with the old node handle. Pairs are sorted by durable
    /// identity independent of node slot order.
    /// # Errors
    /// Rejects a foreign scene view and a pair participant without a durable
    /// identity in the view.
    pub fn checkpoint(
        &self,
        scene: &SceneCheckpointView<'_>,
    ) -> Result<Scene2dTriggerCheckpoint, GameplayError> {
        self.ensure_scene(scene.graph)?;
        let mut pairs = Vec::with_capacity(self.pairs.len());
        for &(trigger, collider) in &self.pairs {
            let trigger = scene
                .reserved_identity(trigger)
                .ok_or("unidentified 2D trigger owner")?;
            let collider = scene
                .reserved_identity(collider)
                .ok_or("unidentified 2D trigger collider")?;
            pairs.push([trigger.clone(), collider.clone()]);
        }
        pairs.sort_unstable();
        Ok(Scene2dTriggerCheckpoint {
            version: CHECKPOINT_VERSION,
            pairs,
        })
    }

    /// Rebinds saved active pairs, including retired identities awaiting exit.
    ///
    /// `None` is the legacy/absent checkpoint and clears the pair set (the
    /// tracker keeps its scene binding); an empty version 1 checkpoint does the
    /// same. All pairs are staged before committing, so a rejected checkpoint
    /// leaves the previous pairs unchanged.
    /// # Errors
    /// Rejects a foreign scene view, an unsupported version, more pairs than
    /// `max_pairs`, an unknown identity, a self pair and duplicate pairs.
    pub fn restore(
        &mut self,
        scene: &SceneCheckpointView<'_>,
        checkpoint: Option<&Scene2dTriggerCheckpoint>,
    ) -> Result<(), GameplayError> {
        self.ensure_scene(scene.graph)?;
        let Some(checkpoint) = checkpoint else {
            self.pairs.clear();
            return Ok(());
        };
        if checkpoint.version != CHECKPOINT_VERSION {
            return Err("unsupported 2D trigger checkpoint version".into());
        }
        if checkpoint.pairs.len() > self.max_pairs {
            return Err("2D trigger checkpoint exceeds the pair capacity".into());
        }
        let mut pairs = BTreeSet::new();
        for [trigger, collider] in &checkpoint.pairs {
            let trigger = scene
                .reserved_node(trigger)
                .ok_or("unresolved 2D trigger owner")?;
            let collider = scene
                .reserved_node(collider)
                .ok_or("unresolved 2D trigger collider")?;
            if trigger == collider || !pairs.insert((trigger, collider)) {
                return Err("invalid 2D trigger checkpoint pairs".into());
            }
        }
        self.pairs = pairs;
        Ok(())
    }

    fn ensure_scene(&self, scene: &SceneGraph) -> Result<(), GameplayError> {
        if scene.identity() != self.scene {
            return Err("2D trigger tracker belongs to a different scene".into());
        }
        Ok(())
    }
}

/// Validates every `BoxTrigger2D` descriptor and transform, including inactive
/// and disabled triggers, and rejects a trigger sharing a node with a 2D body.
///
/// Called by [`crate::validate_game_descriptors`] and by the tracker before
/// sampling. A trigger must be a root node with a finite translation, positive
/// finite X/Y scale, a planar Z rotation and finite positive scaled extents.
/// # Errors
/// Rejects malformed descriptors, invalid transforms, same-owner 2D bodies and
/// more than [`MAX_TRIGGERS_2D`] triggers.
pub fn validate_box_triggers_2d(scene: &SceneGraph) -> Result<(), GameplayError> {
    prepare_triggers_2d(scene).map(|_| ())
}

/// Validates triggers and returns the active, enabled ones with their OBB.
fn prepare_triggers_2d(scene: &SceneGraph) -> Result<Vec<(NodeId, Obb2)>, GameplayError> {
    if scene.components::<BoxTrigger2D>().count() > MAX_TRIGGERS_2D {
        return Err("2D trigger capacity exceeded".into());
    }
    let mut active = Vec::new();
    for (owner, descriptor) in scene.components::<BoxTrigger2D>() {
        if !descriptor.valid() {
            return Err("invalid game.box-trigger-2d.v1 descriptor".into());
        }
        if scene.component::<RigidBody2D>(owner)?.is_some()
            || scene.component::<StaticBody2D>(owner)?.is_some()
        {
            return Err("a 2D trigger cannot share a node with a 2D body".into());
        }
        let local = scene.local(owner)?;
        let trigger_box = trigger_geometry(scene, owner, local, descriptor.half_extents)?;
        if descriptor.enabled && scene.active_in_hierarchy(owner)? {
            active.push((owner, trigger_box));
        }
    }
    Ok(active)
}

/// Validates the body descriptors and collects the active dynamic body OBBs.
fn sample_state(
    scene: &SceneGraph,
) -> Result<(Vec<(NodeId, Obb2)>, Vec<(NodeId, Obb2)>), GameplayError> {
    let triggers = prepare_triggers_2d(scene)?;
    let mut bodies = Vec::new();
    for (owner, descriptor) in scene.components::<RigidBody2D>() {
        if !descriptor.valid() {
            return Err("invalid game.rigid-body-2d.v1 descriptor".into());
        }
        if !scene.active_in_hierarchy(owner)? {
            continue;
        }
        let local = scene.local(owner)?;
        let (center, half_extents, angle) = body_geometry(scene, owner, local, descriptor.size)?;
        bodies.push((owner, Obb2::new(center, half_extents, angle)));
    }
    Ok((triggers, bodies))
}

/// Builds the oriented trigger rectangle from the root node transform.
///
/// Mirrors [`body_geometry`]: root only, finite translation/scale, positive
/// X/Y scale, planar Z rotation and positive finite extents after scale.
fn trigger_geometry(
    scene: &SceneGraph,
    owner: NodeId,
    local: voxy_scene::Transform,
    half_extents: [f32; 2],
) -> Result<Obb2, GameplayError> {
    if scene.parent(owner)?.is_some() {
        return Err("2D triggers must be root nodes".into());
    }
    if !local.translation.is_finite()
        || !local.scale.is_finite()
        || local.scale.x <= 0.0
        || local.scale.y <= 0.0
    {
        return Err("invalid 2D trigger transform".into());
    }
    let angle = rotation_2d(local.rotation)?;
    let center = scene.local_translation_f64(owner)?.truncate().to_array();
    let half_extents = [
        f64::from(half_extents[0]) * f64::from(local.scale.x),
        f64::from(half_extents[1]) * f64::from(local.scale.y),
    ];
    if !half_extents
        .iter()
        .all(|value| value.is_finite() && *value > 0.0)
    {
        return Err("invalid 2D trigger extents".into());
    }
    Ok(Obb2::new(center, half_extents, angle))
}
