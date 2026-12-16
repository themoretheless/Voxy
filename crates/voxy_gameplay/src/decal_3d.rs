//! Authored world-space surface decal quads.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use voxy_scene::{ComponentRevision, NodeId, ObjectId, SceneGraph, Transform};

const MAX_DECALS: usize = 1024;
const MAX_SUPPRESSED_DECALS: usize = 4096;
const MAX_DECAL_TRIGGERS: usize = 1024;
const MAX_TRIGGERED_DECALS: usize = 4096;
/// Maximum UTF-8 byte length of one authored decal texture asset key.
pub const MAX_DECAL_TEXTURE_KEY_BYTES: usize = 1024;
/// Maximum distinct decal textures resolved for one scene/view.
pub const MAX_DECAL_TEXTURES: usize = 64;
/// Maximum source bytes read for one decal texture image.
pub const MAX_DECAL_TEXTURE_SOURCE_BYTES: usize = 16 * 1024 * 1024;
/// Maximum width or height of one decal texture image.
pub const MAX_DECAL_TEXTURE_DIMENSION: u32 = 4096;
/// Maximum decoded RGBA8 bytes across all decal textures in one scene/view.
pub const MAX_DECAL_TEXTURE_PIXEL_BYTES: u64 = 64 * 1024 * 1024;

/// A camera-facing-free quad lying in the owning node's local XY plane.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decal3D {
    pub size: [f32; 2],
    #[serde(default = "default_decal_color")]
    pub color: [f32; 4],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lifetime: Option<f32>,
    #[serde(default = "default_decal_fade")]
    pub fade: bool,
    /// Optional project texture asset key. Missing or undecodable textures
    /// render with the untextured white fallback.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture: Option<String>,
}

fn default_decal_fade() -> bool {
    true
}

fn default_decal_color() -> [f32; 4] {
    [1.0; 4]
}

impl Decal3D {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.size
            .iter()
            .all(|value| value.is_finite() && *value > 0.0 && *value <= 1000.0)
            && self
                .color
                .iter()
                .all(|value| value.is_finite() && (0.0..=1.0).contains(value))
            && self
                .lifetime
                .is_none_or(|lifetime| lifetime.is_finite() && (0.01..=600.0).contains(&lifetime))
            && self.texture.as_deref().is_none_or(valid_decal_texture_key)
    }
}

fn valid_decal_texture_key(texture: &str) -> bool {
    !texture.is_empty()
        && texture.len() <= MAX_DECAL_TEXTURE_KEY_BYTES
        && !texture.chars().any(char::is_control)
}

#[derive(Clone, Debug)]
struct DecalEntry {
    owner: NodeId,
    remaining: f32,
    lifetime: Option<f32>,
    fade: bool,
    revision: ComponentRevision,
}

/// Runtime decal ages sampled from authored `Decal3D` components.
#[derive(Debug)]
pub struct SceneDecals {
    entries: Vec<DecalEntry>,
    triggered: BTreeMap<NodeId, Vec<NodeId>>,
    // Expired or cleared owners are suppressed while their scene component
    // keeps the same revision. Removing, re-adding or replacing the component
    // changes the revision and makes the descriptor eligible for sync again.
    suppressed: BTreeMap<NodeId, ComponentRevision>,
    paused: bool,
}

impl SceneDecals {
    /// Samples active decals.
    /// # Errors
    /// Rejects malformed descriptors or more than 1024 decals.
    pub fn build(scene: &SceneGraph) -> Result<Self, crate::GameplayError> {
        let mut entries = Vec::new();
        for (owner, decal) in scene.active_components::<Decal3D>() {
            if !decal.valid() {
                return Err("invalid game.decal-3d.v1 descriptor".into());
            }
            if entries.len() >= MAX_DECALS {
                return Err("decal capacity".into());
            }
            let Some(revision) = scene.component_revision::<Decal3D>(owner)? else {
                continue;
            };
            entries.push(DecalEntry {
                owner,
                remaining: decal.lifetime.unwrap_or(f32::INFINITY),
                lifetime: decal.lifetime,
                fade: decal.fade,
                revision,
            });
        }
        Ok(Self {
            entries,
            triggered: BTreeMap::new(),
            suppressed: BTreeMap::new(),
            paused: false,
        })
    }

    /// Spawns a decal owned by a trigger so it can be removed on exit.
    /// # Errors
    /// Rejects invalid descriptors, missing parents and capacity overflow.
    pub fn spawn_triggered(
        &mut self,
        scene: &mut SceneGraph,
        trigger: NodeId,
        transform: Transform,
        decal: Decal3D,
    ) -> Result<NodeId, crate::GameplayError> {
        let owner = self.spawn(scene, None, transform, decal)?;
        self.triggered.entry(trigger).or_default().push(owner);
        Ok(owner)
    }

    /// Removes all decals spawned by one trigger.
    /// # Errors
    /// Rejects scene removal failures.
    pub fn remove_triggered(
        &mut self,
        scene: &mut SceneGraph,
        trigger: NodeId,
    ) -> Result<usize, crate::GameplayError> {
        let Some(owners) = self.triggered.remove(&trigger) else {
            return Ok(0);
        };
        let mut removed = 0;
        for &owner in &owners {
            if scene.remove_subtree(owner).is_ok() {
                removed += 1;
            }
            self.suppressed.remove(&owner);
        }
        self.entries.retain(|entry| !owners.contains(&entry.owner));
        Ok(removed)
    }

    fn refresh_revision(
        &mut self,
        scene: &SceneGraph,
        owner: NodeId,
    ) -> Result<(), crate::GameplayError> {
        let Some(revision) = scene.component_revision::<Decal3D>(owner)? else {
            return Ok(());
        };
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.owner == owner) {
            entry.revision = revision;
        }
        Ok(())
    }

    /// Replaces the authored color of one live decal.
    /// # Errors
    /// Rejects invalid colors or malformed scene components.
    pub fn set_color(
        &mut self,
        scene: &mut SceneGraph,
        owner: NodeId,
        color: [f32; 4],
    ) -> Result<bool, crate::GameplayError> {
        if !color
            .iter()
            .all(|value| value.is_finite() && (0.0..=1.0).contains(value))
            || !self.entries.iter().any(|entry| entry.owner == owner)
        {
            return Ok(false);
        }
        let Some(mut decal) = scene.component::<Decal3D>(owner)?.cloned() else {
            return Ok(false);
        };
        decal.color = color;
        scene.insert_component(owner, decal)?;
        self.refresh_revision(scene, owner)?;
        Ok(true)
    }

    /// Replaces the world-space size of one live decal.
    /// # Errors
    /// Rejects invalid sizes or malformed scene components.
    pub fn set_size(
        &mut self,
        scene: &mut SceneGraph,
        owner: NodeId,
        size: [f32; 2],
    ) -> Result<bool, crate::GameplayError> {
        if !size
            .iter()
            .all(|value| value.is_finite() && *value > 0.0 && *value <= 1000.0)
            || !self.entries.iter().any(|entry| entry.owner == owner)
        {
            return Ok(false);
        }
        let Some(mut decal) = scene.component::<Decal3D>(owner)?.cloned() else {
            return Ok(false);
        };
        decal.size = size;
        scene.insert_component(owner, decal)?;
        self.refresh_revision(scene, owner)?;
        Ok(true)
    }

    /// Authored color of one live decal.
    /// # Errors
    /// Rejects malformed scene components.
    pub fn color(
        &self,
        scene: &SceneGraph,
        owner: NodeId,
    ) -> Result<Option<[f32; 4]>, crate::GameplayError> {
        if !self.entries.iter().any(|entry| entry.owner == owner) {
            return Ok(None);
        }
        Ok(scene.component::<Decal3D>(owner)?.map(|decal| decal.color))
    }

    /// Enables or disables fade for one live decal.
    /// # Errors
    /// Rejects malformed scene components.
    pub fn set_fade(
        &mut self,
        scene: &mut SceneGraph,
        owner: NodeId,
        fade: bool,
    ) -> Result<bool, crate::GameplayError> {
        if !self.entries.iter().any(|entry| entry.owner == owner) {
            return Ok(false);
        }
        let Some(mut decal) = scene.component::<Decal3D>(owner)?.cloned() else {
            return Ok(false);
        };
        decal.fade = fade;
        scene.insert_component(owner, decal)?;
        let Some(entry) = self.entries.iter_mut().find(|entry| entry.owner == owner) else {
            return Ok(false);
        };
        entry.fade = fade;
        self.refresh_revision(scene, owner)?;
        Ok(true)
    }

    /// Removes one decal node and its runtime state.
    /// # Errors
    /// Rejects scene removal failures.
    pub fn remove(
        &mut self,
        scene: &mut SceneGraph,
        owner: NodeId,
    ) -> Result<bool, crate::GameplayError> {
        let Some(index) = self.entries.iter().position(|entry| entry.owner == owner) else {
            return Ok(false);
        };
        scene.remove_subtree(owner)?;
        self.entries.remove(index);
        self.suppressed.remove(&owner);
        for owners in self.triggered.values_mut() {
            owners.retain(|value| *value != owner);
        }
        self.triggered.retain(|_, owners| !owners.is_empty());
        Ok(true)
    }

    /// Reconciles with authored components so decals spawned by behaviors are tracked.
    ///
    /// Expired or cleared owners stay suppressed while their scene component has
    /// the same revision. Replacing, removing/re-adding, or editing the descriptor
    /// changes that revision and makes the decal eligible again.
    /// # Errors
    /// Rejects malformed descriptors or capacity overflow.
    pub fn sync(&mut self, scene: &SceneGraph) -> Result<(), crate::GameplayError> {
        let mut active = Vec::new();
        for (owner, decal) in scene.active_components::<Decal3D>() {
            if !decal.valid() {
                return Err("invalid game.decal-3d.v1 descriptor".into());
            }
            let Some(revision) = scene.component_revision::<Decal3D>(owner)? else {
                continue;
            };
            active.push((owner, decal.clone(), revision));
        }
        let owners: BTreeSet<_> = active.iter().map(|(owner, _, _)| *owner).collect();
        let kept_entries = self
            .entries
            .iter()
            .filter(|entry| owners.contains(&entry.owner))
            .count();
        let addition_count = active
            .iter()
            .filter(|(owner, _, revision)| {
                !self.entries.iter().any(|entry| entry.owner == *owner)
                    && self.suppressed.get(owner) != Some(revision)
            })
            .count();
        if kept_entries + addition_count > MAX_DECALS {
            return Err("decal capacity".into());
        }
        // Suppression ends only when the component disappears or is replaced.
        self.suppressed.retain(|owner, revision| {
            matches!(
                scene.component_revision::<Decal3D>(*owner),
                Ok(Some(current)) if current == *revision
            )
        });
        self.entries.retain(|entry| owners.contains(&entry.owner));
        for (owner, decal, revision) in &active {
            if let Some(entry) = self.entries.iter_mut().find(|entry| entry.owner == *owner)
                && entry.revision != *revision
            {
                // A replaced descriptor restarts the live decal with its new values.
                entry.remaining = decal.lifetime.unwrap_or(f32::INFINITY);
                entry.lifetime = decal.lifetime;
                entry.fade = decal.fade;
                entry.revision = *revision;
            }
        }
        let mut additions = Vec::with_capacity(addition_count);
        for (owner, decal, revision) in active {
            if self.entries.iter().any(|entry| entry.owner == owner)
                || self.suppressed.get(&owner) == Some(&revision)
            {
                continue;
            }
            self.suppressed.remove(&owner);
            additions.push(DecalEntry {
                owner,
                remaining: decal.lifetime.unwrap_or(f32::INFINITY),
                lifetime: decal.lifetime,
                fade: decal.fade,
                revision,
            });
        }
        self.entries.extend(additions);
        Ok(())
    }

    /// Pauses or resumes decal lifetime decay.
    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    #[must_use]
    pub fn paused(&self) -> bool {
        self.paused
    }

    /// Advances finite lifetimes and drops expired entries.
    pub fn step(&mut self, dt: f32) {
        if !dt.is_finite() || dt < 0.0 || self.paused {
            return;
        }
        for entry in &mut self.entries {
            entry.remaining -= dt;
        }
        let mut expired = Vec::new();
        self.entries.retain(|entry| {
            if entry.remaining > 0.0 {
                return true;
            }
            expired.push((entry.owner, entry.revision));
            false
        });
        for (owner, revision) in expired {
            self.suppressed.insert(owner, revision);
        }
    }

    /// Replaces one live decal lifetime and resets its remaining time.
    pub fn set_lifetime(&mut self, owner: NodeId, lifetime: Option<f32>) -> bool {
        if let Some(value) = lifetime
            && (!value.is_finite() || !(0.01..=600.0).contains(&value))
        {
            return false;
        }
        let Some(entry) = self.entries.iter_mut().find(|entry| entry.owner == owner) else {
            return false;
        };
        entry.lifetime = lifetime;
        entry.remaining = lifetime.unwrap_or(f32::INFINITY);
        true
    }

    /// Remaining lifetime of one decal; infinite decals report `None`.
    #[must_use]
    pub fn remaining(&self, owner: NodeId) -> Option<f32> {
        let entry = self.entries.iter().find(|entry| entry.owner == owner)?;
        entry.remaining.is_finite().then_some(entry.remaining)
    }

    /// Remaining opacity multiplier for one decal.
    #[must_use]
    pub fn alpha(&self, owner: NodeId) -> f32 {
        let Some(entry) = self.entries.iter().find(|entry| entry.owner == owner) else {
            return 0.0;
        };
        if !entry.fade || entry.lifetime.is_none() {
            return 1.0;
        }
        let lifetime = entry.lifetime.unwrap_or(1.0);
        (entry.remaining / lifetime).clamp(0.0, 1.0)
    }

    /// Spawns a node carrying a validated decal and starts its lifetime.
    /// # Errors
    /// Rejects invalid descriptors, missing parents and capacity overflow.
    pub fn spawn(
        &mut self,
        scene: &mut SceneGraph,
        parent: Option<NodeId>,
        transform: Transform,
        decal: Decal3D,
    ) -> Result<NodeId, crate::GameplayError> {
        if !decal.valid() {
            return Err("invalid game.decal-3d.v1 descriptor".into());
        }
        if self.entries.len() >= MAX_DECALS {
            return Err("decal capacity".into());
        }
        let lifetime = decal.lifetime;
        let fade = decal.fade;
        let owner = scene.spawn(parent, transform)?;
        scene.insert_component(owner, decal)?;
        let Some(revision) = scene.component_revision::<Decal3D>(owner)? else {
            return Err("missing game.decal-3d.v1 descriptor".into());
        };
        self.suppressed.remove(&owner);
        self.entries.push(DecalEntry {
            owner,
            remaining: lifetime.unwrap_or(f32::INFINITY),
            lifetime,
            fade,
            revision,
        });
        Ok(owner)
    }

    /// Owners in stable scene order.
    pub fn owners(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.entries.iter().map(|entry| entry.owner)
    }

    /// Removes every live decal and trigger binding. Tracked owners stay
    /// suppressed until their scene component changes or is re-created.
    pub fn clear(&mut self) {
        for entry in self.entries.drain(..) {
            self.suppressed.insert(entry.owner, entry.revision);
        }
        self.triggered.clear();
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Spawns a decal when the owning trigger reports an enter event.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TriggerDecal3D {
    pub decal: Decal3D,
    #[serde(default)]
    pub despawn_on_exit: bool,
}

impl TriggerDecal3D {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.decal.valid()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DecalEntryCheckpoint {
    owner: ObjectId,
    remaining_bits: u32,
    lifetime_bits: Option<u32>,
    fade: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DecalTriggerCheckpoint {
    trigger: ObjectId,
    decals: Vec<ObjectId>,
}

/// Runtime state of [`SceneDecals`] bound to durable [`ObjectId`] identities.
///
/// Expired or cleared owners are stored as `suppressed`; restore attaches each
/// to the restored scene component revision so it stays suppressed until that
/// component changes or is re-created. Trigger-spawned transient decals use
/// checkpoint identities from [`checkpoint_identity_bindings`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneDecalsCheckpoint {
    version: u32,
    paused: bool,
    entries: Vec<DecalEntryCheckpoint>,
    suppressed: Vec<ObjectId>,
    triggered: Vec<DecalTriggerCheckpoint>,
}

fn valid_entry_checkpoint(entry: &DecalEntryCheckpoint) -> bool {
    if entry.owner.0.is_empty() {
        return false;
    }
    let lifetime = entry.lifetime_bits.map(f32::from_bits);
    if let Some(lifetime) = lifetime
        && !(lifetime.is_finite() && (0.01..=600.0).contains(&lifetime))
    {
        return false;
    }
    let remaining = f32::from_bits(entry.remaining_bits);
    match lifetime {
        Some(lifetime) => remaining.is_finite() && remaining > 0.0 && remaining <= lifetime,
        None => remaining == f32::INFINITY,
    }
}

impl SceneDecalsCheckpoint {
    pub const CURRENT_VERSION: u32 = 1;

    /// Whether a durable owner is referenced as a live, suppressed or
    /// trigger-spawned decal by this checkpoint.
    #[must_use]
    pub fn references_owner(&self, owner: &ObjectId) -> bool {
        self.entries.iter().any(|entry| &entry.owner == owner)
            || self.suppressed.iter().any(|candidate| candidate == owner)
            || self
                .triggered
                .iter()
                .any(|binding| binding.decals.iter().any(|candidate| candidate == owner))
    }

    /// Validates version, count bounds, scalar ranges and duplicate identities.
    /// # Errors
    /// Rejects malformed checkpoint contents before any runtime state changes.
    pub fn validate(&self) -> Result<(), crate::GameplayError> {
        if self.version != Self::CURRENT_VERSION {
            return Err("unsupported decal checkpoint version".into());
        }
        if self.entries.len() > MAX_DECALS {
            return Err("decal checkpoint capacity".into());
        }
        if self.suppressed.len() > MAX_SUPPRESSED_DECALS {
            return Err("decal checkpoint suppression capacity".into());
        }
        if self.triggered.len() > MAX_DECAL_TRIGGERS {
            return Err("decal checkpoint trigger capacity".into());
        }
        let mut owners = BTreeSet::new();
        for entry in &self.entries {
            if !valid_entry_checkpoint(entry) {
                return Err("invalid decal checkpoint entry".into());
            }
            if !owners.insert(entry.owner.clone()) {
                return Err("duplicate decal checkpoint owner".into());
            }
        }
        let mut suppressed_owners = BTreeSet::new();
        for owner in &self.suppressed {
            if owner.0.is_empty() {
                return Err("invalid suppressed decal checkpoint owner".into());
            }
            if owners.contains(owner) {
                return Err("conflicting decal checkpoint live and suppressed owner".into());
            }
            if !suppressed_owners.insert(owner.clone()) {
                return Err("duplicate suppressed decal checkpoint owner".into());
            }
        }
        let mut triggers = BTreeSet::new();
        let mut triggered_decals = BTreeSet::new();
        let mut triggered_count = 0usize;
        for binding in &self.triggered {
            if binding.trigger.0.is_empty() {
                return Err("invalid decal checkpoint trigger owner".into());
            }
            if !triggers.insert(binding.trigger.clone()) {
                return Err("duplicate decal checkpoint trigger owner".into());
            }
            if binding.decals.is_empty() {
                return Err("empty decal checkpoint trigger binding".into());
            }
            triggered_count = triggered_count
                .checked_add(binding.decals.len())
                .ok_or("decal checkpoint trigger capacity")?;
            if triggered_count > MAX_TRIGGERED_DECALS {
                return Err("decal checkpoint trigger capacity".into());
            }
            for decal in &binding.decals {
                if decal.0.is_empty() {
                    return Err("invalid triggered decal checkpoint owner".into());
                }
                if !triggered_decals.insert(decal.clone()) {
                    return Err("duplicate triggered decal checkpoint owner".into());
                }
            }
        }
        Ok(())
    }

    /// Serializes the checkpoint with an explicit byte budget.
    /// # Errors
    /// Rejects invalid contents, serialization failures or oversized output.
    pub fn to_json(&self, max_bytes: usize) -> Result<String, crate::GameplayError> {
        self.validate()?;
        let text = serde_json::to_string(self)?;
        if text.len() > max_bytes {
            return Err("decal checkpoint byte budget".into());
        }
        Ok(text)
    }

    /// Parses a checkpoint with an explicit byte budget.
    /// # Errors
    /// Rejects oversized input, malformed JSON or invalid checkpoint contents.
    pub fn from_json(text: &str, max_bytes: usize) -> Result<Self, crate::GameplayError> {
        if text.len() > max_bytes {
            return Err("decal checkpoint byte budget".into());
        }
        let saved: Self = serde_json::from_str(text)?;
        saved.validate()?;
        Ok(saved)
    }

    /// Restores runtime decal state onto a freshly loaded scene.
    ///
    /// All validation completes before a [`SceneDecals`] value is returned, so a
    /// rejected checkpoint cannot partially mutate host state.
    /// # Errors
    /// Rejects invalid bounds, duplicate/unknown/missing owners, foreign or
    /// incomplete scenes and invalid trigger bindings.
    pub fn restore(
        &self,
        scene: &SceneGraph,
        resolve: impl Fn(&ObjectId) -> Option<NodeId>,
    ) -> Result<SceneDecals, crate::GameplayError> {
        self.validate()?;
        let active: BTreeMap<NodeId, &Decal3D> = scene.active_components::<Decal3D>().collect();
        for decal in active.values() {
            if !decal.valid() {
                return Err("invalid game.decal-3d.v1 descriptor".into());
            }
        }
        let mut entries = Vec::with_capacity(self.entries.len());
        let mut live_owners = BTreeSet::new();
        for entry in &self.entries {
            let owner = resolve(&entry.owner).ok_or("missing decal checkpoint owner")?;
            if !live_owners.insert(owner) {
                return Err("duplicate resolved decal checkpoint owner".into());
            }
            let revision = scene
                .component_revision::<Decal3D>(owner)?
                .ok_or("missing decal checkpoint component")?;
            if !active.contains_key(&owner) {
                return Err("inactive decal checkpoint owner".into());
            }
            entries.push(DecalEntry {
                owner,
                remaining: f32::from_bits(entry.remaining_bits),
                lifetime: entry.lifetime_bits.map(f32::from_bits),
                fade: entry.fade,
                revision,
            });
        }
        let mut suppressed = BTreeMap::new();
        let mut suppressed_owners = BTreeSet::new();
        for id in &self.suppressed {
            let owner = resolve(id).ok_or("missing suppressed decal owner")?;
            if live_owners.contains(&owner) || !suppressed_owners.insert(owner) {
                return Err("conflicting suppressed decal checkpoint owner".into());
            }
            let revision = scene
                .component_revision::<Decal3D>(owner)?
                .ok_or("missing suppressed decal component")?;
            suppressed.insert(owner, revision);
        }
        for owner in active.keys() {
            if !live_owners.contains(owner) && !suppressed.contains_key(owner) {
                return Err("missing decal checkpoint entry".into());
            }
        }
        let mut triggered = BTreeMap::new();
        let mut trigger_owners = BTreeSet::new();
        let mut triggered_owners = BTreeSet::new();
        for binding in &self.triggered {
            let trigger = resolve(&binding.trigger).ok_or("missing decal trigger owner")?;
            if !trigger_owners.insert(trigger) {
                return Err("duplicate resolved decal trigger owner".into());
            }
            let Some(trigger_decal) = scene.component::<TriggerDecal3D>(trigger)? else {
                return Err("invalid decal trigger owner".into());
            };
            if !trigger_decal.valid() {
                return Err("invalid decal trigger descriptor".into());
            }
            let mut owners = Vec::with_capacity(binding.decals.len());
            for id in &binding.decals {
                let owner = resolve(id).ok_or("missing triggered decal owner")?;
                if !triggered_owners.insert(owner) {
                    return Err("duplicate triggered decal owner".into());
                }
                if scene.component::<Decal3D>(owner)?.is_none() {
                    return Err("missing triggered decal component".into());
                }
                owners.push(owner);
            }
            triggered.insert(trigger, owners);
        }
        Ok(SceneDecals {
            entries,
            triggered,
            suppressed,
            paused: self.paused,
        })
    }
}

/// Builds complete checkpoint identity bindings for `graph`.
///
/// Existing authored identities are preserved. Live runtime decal nodes that
/// have no durable identity receive deterministic, collision-free
/// lexicographically orderable `runtime-decal-NNNNNN` IDs so trigger-spawned
/// decals survive checkpoint restore without reordering across captures.
/// Any other unidentified live node is rejected rather than silently dropped.
/// # Errors
/// Rejects duplicate or empty existing identities and unidentified non-decal nodes.
pub fn checkpoint_identity_bindings(
    graph: &SceneGraph,
    identify: impl FnMut(NodeId) -> Option<ObjectId>,
) -> Result<Vec<(ObjectId, NodeId)>, crate::GameplayError> {
    checkpoint_identity_bindings_with_reserved(graph, identify, std::iter::empty())
}

/// Extends caller-supplied checkpoint bindings (including retired history
/// tokens) with deterministic identities for live runtime decal nodes.
/// # Errors
/// Rejects conflicting/duplicate bindings and unidentified non-decal live nodes.
pub fn extend_checkpoint_bindings(
    graph: &SceneGraph,
    bindings: impl IntoIterator<Item = (ObjectId, NodeId)>,
) -> Result<Vec<(ObjectId, NodeId)>, crate::GameplayError> {
    checkpoint_identity_bindings_with_reserved(graph, |_| None, bindings)
}

/// Like [`checkpoint_identity_bindings`], also preserving reserved identities
/// (including retired history handles) that participants still reference.
/// # Errors
/// Rejects conflicting, duplicate or empty identities and unidentified
/// non-decal live nodes.
fn checkpoint_identity_bindings_with_reserved(
    graph: &SceneGraph,
    mut identify: impl FnMut(NodeId) -> Option<ObjectId>,
    reserved: impl IntoIterator<Item = (ObjectId, NodeId)>,
) -> Result<Vec<(ObjectId, NodeId)>, crate::GameplayError> {
    let mut id_to_node = BTreeMap::new();
    let mut node_to_id = BTreeMap::new();
    for (id, node) in reserved {
        if id.0.is_empty() {
            return Err("duplicate or empty checkpoint identity".into());
        }
        if let Some(existing) = id_to_node.get(&id) {
            if *existing != node {
                return Err("duplicate or empty checkpoint identity".into());
            }
            continue;
        }
        if let Some(existing) = node_to_id.get(&node) {
            if *existing != id {
                return Err("duplicate or empty checkpoint identity".into());
            }
            continue;
        }
        id_to_node.insert(id.clone(), node);
        node_to_id.insert(node, id);
    }
    for (node, _, _) in graph.nodes() {
        if let Some(existing) = node_to_id.get(&node) {
            if let Some(id) = identify(node)
                && &id != existing
            {
                return Err("duplicate or empty checkpoint identity".into());
            }
            continue;
        }
        if let Some(id) = identify(node) {
            if id.0.is_empty() || id_to_node.contains_key(&id) {
                return Err("duplicate or empty checkpoint identity".into());
            }
            id_to_node.insert(id.clone(), node);
            node_to_id.insert(node, id);
            continue;
        }
        if graph.component::<Decal3D>(node)?.is_none() {
            return Err("unidentified non-decal scene object in checkpoint".into());
        }
        let mut index = 0usize;
        let id = loop {
            let candidate = ObjectId(format!("runtime-decal-{index:06}"));
            if !id_to_node.contains_key(&candidate) {
                break candidate;
            }
            index = index
                .checked_add(1)
                .ok_or("runtime decal identity exhausted")?;
        };
        id_to_node.insert(id.clone(), node);
        node_to_id.insert(node, id);
    }
    Ok(id_to_node.into_iter().collect())
}

/// Extends an existing checkpoint view with deterministic, collision-free
/// identities for live runtime decal nodes while preserving every existing
/// binding, including retired history tokens.
/// # Errors
/// Rejects unidentified non-decal live nodes or identity exhaustion.
pub fn extend_checkpoint_identity_bindings(
    view: &voxy_scene::SceneCheckpointView<'_>,
) -> Result<Vec<(ObjectId, NodeId)>, crate::GameplayError> {
    let mut id_to_node = view
        .bindings()
        .map(|(id, node)| (id.clone(), *node))
        .collect::<BTreeMap<_, _>>();
    let mut node_to_id = id_to_node
        .iter()
        .map(|(id, node)| (*node, id.clone()))
        .collect::<BTreeMap<_, _>>();
    for (node, _, _) in view.graph.nodes() {
        if node_to_id.contains_key(&node) {
            continue;
        }
        if view.graph.component::<Decal3D>(node)?.is_none() {
            return Err("unidentified non-decal scene object in checkpoint".into());
        }
        let mut index = 0usize;
        let id = loop {
            let candidate = ObjectId(format!("runtime-decal-{index:06}"));
            if !id_to_node.contains_key(&candidate) {
                break candidate;
            }
            index = index
                .checked_add(1)
                .ok_or("runtime decal identity exhausted")?;
        };
        id_to_node.insert(id.clone(), node);
        node_to_id.insert(node, id);
    }
    Ok(id_to_node.into_iter().collect())
}

impl SceneDecals {
    /// Captures runtime decal state using durable identities from `identify`.
    ///
    /// The scene is reconciled without mutating live runtime state: inactive
    /// entries are dropped, replaced descriptors restart, and only currently
    /// effective suppression records are stored.
    /// # Errors
    /// Rejects malformed scene descriptors, unidentified owners, invalid
    /// suppression/trigger state, capacity overflow and oversized output.
    #[expect(
        clippy::too_many_lines,
        reason = "capture reconciles active entries, suppression and trigger bindings in one pass"
    )]
    pub fn checkpoint(
        &self,
        scene: &SceneGraph,
        identify: impl Fn(NodeId) -> Option<ObjectId>,
        max_bytes: usize,
    ) -> Result<SceneDecalsCheckpoint, crate::GameplayError> {
        let mut active: Vec<(NodeId, Decal3D, ComponentRevision)> = Vec::new();
        for (owner, decal) in scene.active_components::<Decal3D>() {
            if !decal.valid() {
                return Err("invalid game.decal-3d.v1 descriptor".into());
            }
            let Some(revision) = scene.component_revision::<Decal3D>(owner)? else {
                continue;
            };
            active.push((owner, decal.clone(), revision));
        }
        // Only suppression whose scene component revision is still current survives.
        let mut suppressed: BTreeMap<NodeId, ComponentRevision> = self
            .suppressed
            .iter()
            .filter_map(|(owner, revision)| {
                matches!(
                    scene.component_revision::<Decal3D>(*owner),
                    Ok(Some(current)) if current == *revision
                )
                .then_some((*owner, *revision))
            })
            .collect();
        let mut entries = Vec::new();
        let mut seen = BTreeSet::new();
        for saved in &self.entries {
            let Some((_, decal, revision)) =
                active.iter().find(|(owner, _, _)| *owner == saved.owner)
            else {
                continue;
            };
            let mut entry = (*saved).clone();
            if entry.revision != *revision {
                entry.remaining = decal.lifetime.unwrap_or(f32::INFINITY);
                entry.lifetime = decal.lifetime;
                entry.fade = decal.fade;
                entry.revision = *revision;
            }
            suppressed.remove(&entry.owner);
            seen.insert(entry.owner);
            entries.push(entry);
        }
        for (owner, decal, revision) in &active {
            if seen.contains(owner) {
                continue;
            }
            if suppressed.get(owner) == Some(revision) {
                continue;
            }
            suppressed.remove(owner);
            entries.push(DecalEntry {
                owner: *owner,
                remaining: decal.lifetime.unwrap_or(f32::INFINITY),
                lifetime: decal.lifetime,
                fade: decal.fade,
                revision: *revision,
            });
            seen.insert(*owner);
        }
        if entries.len() > MAX_DECALS {
            return Err("decal capacity".into());
        }
        let mut entry_checkpoints = Vec::with_capacity(entries.len());
        for entry in &entries {
            entry_checkpoints.push(DecalEntryCheckpoint {
                owner: identify(entry.owner).ok_or("unidentified decal owner")?,
                remaining_bits: entry.remaining.to_bits(),
                lifetime_bits: entry.lifetime.map(f32::to_bits),
                fade: entry.fade,
            });
        }
        let mut suppressed_checkpoints = Vec::with_capacity(suppressed.len());
        for owner in suppressed.keys() {
            if seen.contains(owner) {
                continue;
            }
            suppressed_checkpoints
                .push(identify(*owner).ok_or("unidentified suppressed decal owner")?);
        }
        suppressed_checkpoints.sort_by(|left, right| left.0.cmp(&right.0));
        let mut triggered_checkpoints: BTreeMap<ObjectId, Vec<ObjectId>> = BTreeMap::new();
        let mut triggered_owners = BTreeSet::new();
        for (trigger, owners) in &self.triggered {
            let Ok(Some(trigger_decal)) = scene.component::<TriggerDecal3D>(*trigger) else {
                continue;
            };
            if !trigger_decal.valid() {
                return Err("invalid game.trigger-decal-3d.v1 descriptor".into());
            }
            let trigger_id = identify(*trigger).ok_or("unidentified decal trigger owner")?;
            let mut decal_ids = Vec::new();
            for owner in owners {
                if !matches!(scene.component::<Decal3D>(*owner), Ok(Some(_))) {
                    continue;
                }
                let owner_id = identify(*owner).ok_or("unidentified triggered decal owner")?;
                if !triggered_owners.insert(owner_id.clone()) {
                    return Err("duplicate triggered decal owner".into());
                }
                decal_ids.push(owner_id);
            }
            if decal_ids.is_empty() {
                continue;
            }
            if triggered_checkpoints
                .insert(trigger_id, decal_ids)
                .is_some()
            {
                return Err("duplicate decal trigger identity".into());
            }
        }
        let saved = SceneDecalsCheckpoint {
            version: SceneDecalsCheckpoint::CURRENT_VERSION,
            paused: self.paused,
            entries: entry_checkpoints,
            suppressed: suppressed_checkpoints,
            triggered: triggered_checkpoints
                .into_iter()
                .map(|(trigger, decals)| DecalTriggerCheckpoint { trigger, decals })
                .collect(),
        };
        saved.validate()?;
        saved.to_json(max_bytes)?;
        Ok(saved)
    }

    /// Restores runtime decal state from a checkpoint onto a freshly loaded scene.
    /// # Errors
    /// Rejects invalid checkpoints and owner/trigger mismatches atomically.
    pub fn restore(
        scene: &SceneGraph,
        saved: &SceneDecalsCheckpoint,
        resolve: impl Fn(&ObjectId) -> Option<NodeId>,
    ) -> Result<Self, crate::GameplayError> {
        saved.restore(scene, resolve)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decal_runtime_fades_and_expires() {
        use voxy_scene::Transform;
        let mut scene = SceneGraph::new(1);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                Decal3D {
                    texture: None,
                    size: [1.0; 2],
                    color: [1.0; 4],
                    lifetime: Some(1.0),
                    fade: true,
                },
            )
            .unwrap();
        let mut decals = SceneDecals::build(&scene).unwrap();
        assert!((decals.alpha(owner) - 1.0).abs() < 1e-6);
        decals.step(0.5);
        assert!((decals.alpha(owner) - 0.5).abs() < 1e-6);
        decals.step(0.6);
        assert!(decals.is_empty());
        assert_eq!(decals.alpha(owner), 0.0);
    }

    #[test]
    fn runtime_spawn_adds_and_fades_decal() {
        let mut scene = SceneGraph::new(2);
        let mut decals = SceneDecals::build(&scene).unwrap();
        let owner = decals
            .spawn(
                &mut scene,
                None,
                Transform::default(),
                Decal3D {
                    texture: None,
                    size: [1.0; 2],
                    color: [1.0; 4],
                    lifetime: Some(2.0),
                    fade: true,
                },
            )
            .unwrap();
        assert_eq!(decals.len(), 1);
        assert!(scene.component::<Decal3D>(owner).unwrap().is_some());
        decals.step(1.0);
        assert!((decals.alpha(owner) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn sync_tracks_scene_spawned_decals() {
        use voxy_scene::Transform;
        let mut scene = SceneGraph::new(2);
        let mut decals = SceneDecals::build(&scene).unwrap();
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                Decal3D {
                    texture: None,
                    size: [1.0; 2],
                    color: [1.0; 4],
                    lifetime: Some(1.0),
                    fade: true,
                },
            )
            .unwrap();
        decals.sync(&scene).unwrap();
        assert_eq!(decals.len(), 1);
        assert!(decals.alpha(owner) > 0.0);
        scene.remove_subtree(owner).unwrap();
        decals.sync(&scene).unwrap();
        assert!(decals.is_empty());
    }

    #[test]
    fn trigger_decal_descriptor_validation() {
        let trigger = TriggerDecal3D {
            despawn_on_exit: false,
            decal: Decal3D {
                texture: None,
                size: [1.0; 2],
                color: [1.0; 4],
                lifetime: Some(1.0),
                fade: true,
            },
        };
        assert!(trigger.valid());
    }

    #[test]
    fn triggered_decal_despawns_with_trigger_lifetime() {
        use voxy_scene::Transform;
        let mut scene = SceneGraph::new(2);
        let trigger = scene.spawn(None, Transform::default()).unwrap();
        let mut decals = SceneDecals::build(&scene).unwrap();
        let owner = decals
            .spawn_triggered(
                &mut scene,
                trigger,
                Transform::default(),
                Decal3D {
                    texture: None,
                    size: [1.0; 2],
                    color: [1.0; 4],
                    lifetime: None,
                    fade: false,
                },
            )
            .unwrap();
        assert_eq!(decals.len(), 1);
        assert_eq!(decals.remove_triggered(&mut scene, trigger).unwrap(), 1);
        assert!(scene.component::<Decal3D>(owner).is_err());
    }

    #[test]
    fn decal_descriptor_validation() {
        assert!(
            Decal3D {
                texture: None,
                size: [1.0, 2.0],
                color: [1.0; 4],
                lifetime: None,
                fade: true,
            }
            .valid()
        );
        assert!(
            !Decal3D {
                texture: None,
                size: [0.0, 2.0],
                color: [1.0; 4],
                lifetime: None,
                fade: true,
            }
            .valid()
        );
        assert!(
            !Decal3D {
                texture: None,
                size: [1.0, 2.0],
                color: [f32::NAN; 4],
                lifetime: None,
                fade: true,
            }
            .valid()
        );
    }
    #[test]
    fn decal_pause_freezes_lifetime() {
        let mut scene = SceneGraph::new(2);
        let mut decals = SceneDecals::build(&scene).unwrap();
        let owner = decals
            .spawn(
                &mut scene,
                None,
                Transform::default(),
                Decal3D {
                    texture: None,
                    size: [1.0; 2],
                    color: [1.0; 4],
                    lifetime: Some(2.0),
                    fade: true,
                },
            )
            .unwrap();
        decals.set_paused(true);
        assert!(decals.paused());
        decals.step(1.0);
        assert!((decals.alpha(owner) - 1.0).abs() < 1e-6);
        decals.set_paused(false);
        decals.step(1.0);
        assert!((decals.alpha(owner) - 0.5).abs() < 1e-6);
    }
    #[test]
    fn clear_removes_all_decals() {
        let mut scene = SceneGraph::new(2);
        let mut decals = SceneDecals::build(&scene).unwrap();
        decals
            .spawn(
                &mut scene,
                None,
                Transform::default(),
                Decal3D {
                    texture: None,
                    size: [1.0; 2],
                    color: [1.0; 4],
                    lifetime: Some(2.0),
                    fade: true,
                },
            )
            .unwrap();
        assert!(!decals.is_empty());
        decals.clear();
        assert!(decals.is_empty());
    }
    #[test]
    fn remove_deletes_one_decal_and_trigger_binding() {
        let mut scene = SceneGraph::new(2);
        let mut decals = SceneDecals::build(&scene).unwrap();
        let owner = decals
            .spawn(
                &mut scene,
                None,
                Transform::default(),
                Decal3D {
                    texture: None,
                    size: [1.0; 2],
                    color: [1.0; 4],
                    lifetime: None,
                    fade: false,
                },
            )
            .unwrap();
        assert!(decals.remove(&mut scene, owner).unwrap());
        assert!(decals.is_empty());
        assert!(!decals.remove(&mut scene, owner).unwrap());
    }
    #[test]
    fn lifetime_reset_updates_live_decal() {
        let mut scene = SceneGraph::new(2);
        let mut decals = SceneDecals::build(&scene).unwrap();
        let owner = decals
            .spawn(
                &mut scene,
                None,
                Transform::default(),
                Decal3D {
                    texture: None,
                    size: [1.0; 2],
                    color: [1.0; 4],
                    lifetime: Some(1.0),
                    fade: true,
                },
            )
            .unwrap();
        decals.step(0.5);
        assert!(decals.set_lifetime(owner, Some(2.0)));
        assert_eq!(decals.remaining(owner), Some(2.0));
        for invalid in [Some(0.0), Some(0.001), Some(601.0), Some(1000.0)] {
            assert!(!decals.set_lifetime(owner, invalid));
            assert_eq!(decals.remaining(owner), Some(2.0));
        }
        assert!(decals.set_lifetime(owner, Some(0.01)));
        assert_eq!(decals.remaining(owner), Some(0.01));
        assert!(decals.set_lifetime(owner, Some(600.0)));
        assert_eq!(decals.remaining(owner), Some(600.0));
    }
    #[test]
    fn color_update_reaches_the_scene_component() {
        let mut scene = SceneGraph::new(2);
        let mut decals = SceneDecals::build(&scene).unwrap();
        let owner = decals
            .spawn(
                &mut scene,
                None,
                Transform::default(),
                Decal3D {
                    texture: None,
                    size: [1.0; 2],
                    color: [0.5; 4],
                    lifetime: None,
                    fade: false,
                },
            )
            .unwrap();
        assert!(
            decals
                .set_color(&mut scene, owner, [0.1, 0.2, 0.3, 1.0])
                .unwrap()
        );
        let decal = scene.component::<Decal3D>(owner).unwrap().unwrap();
        assert_eq!(decal.color, [0.1, 0.2, 0.3, 1.0]);
        assert_eq!(
            decals.color(&scene, owner).unwrap(),
            Some([0.1, 0.2, 0.3, 1.0])
        );
        assert!(!decals.set_color(&mut scene, owner, [2.0; 4]).unwrap());
    }
    #[test]
    fn size_update_reaches_the_scene_component() {
        let mut scene = SceneGraph::new(2);
        let mut decals = SceneDecals::build(&scene).unwrap();
        let owner = decals
            .spawn(
                &mut scene,
                None,
                Transform::default(),
                Decal3D {
                    texture: None,
                    size: [1.0; 2],
                    color: [1.0; 4],
                    lifetime: None,
                    fade: false,
                },
            )
            .unwrap();
        assert!(decals.set_size(&mut scene, owner, [2.0, 3.0]).unwrap());
        let decal = scene.component::<Decal3D>(owner).unwrap().unwrap();
        assert_eq!(decal.size, [2.0, 3.0]);
        assert!(!decals.set_size(&mut scene, owner, [0.0, 1.0]).unwrap());
        assert!(!decals.set_size(&mut scene, owner, [1001.0, 1.0]).unwrap());
        assert!(
            !decals
                .set_size(&mut scene, owner, [1.0, f32::INFINITY])
                .unwrap()
        );
        assert_eq!(
            scene.component::<Decal3D>(owner).unwrap().unwrap().size,
            [2.0, 3.0]
        );
        assert!(decals.set_size(&mut scene, owner, [0.01, 1000.0]).unwrap());
        assert_eq!(
            scene.component::<Decal3D>(owner).unwrap().unwrap().size,
            [0.01, 1000.0]
        );
    }
    #[test]
    fn fade_toggle_updates_component_and_alpha() {
        let mut scene = SceneGraph::new(2);
        let mut decals = SceneDecals::build(&scene).unwrap();
        let owner = decals
            .spawn(
                &mut scene,
                None,
                Transform::default(),
                Decal3D {
                    texture: None,
                    size: [1.0; 2],
                    color: [1.0; 4],
                    lifetime: Some(2.0),
                    fade: true,
                },
            )
            .unwrap();
        decals.step(1.0);
        assert!((decals.alpha(owner) - 0.5).abs() < 1e-6);
        assert!(decals.set_fade(&mut scene, owner, false).unwrap());
        assert!((decals.alpha(owner) - 1.0).abs() < 1e-6);
    }

    fn authored_decal(lifetime: Option<f32>) -> Decal3D {
        Decal3D {
            texture: None,
            size: [1.0, 2.0],
            color: [1.0; 4],
            lifetime,
            fade: true,
        }
    }

    #[test]
    fn authored_finite_decal_expires_once_and_sync_does_not_resurrect() {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(owner, authored_decal(Some(1.0)))
            .unwrap();
        let mut decals = SceneDecals::build(&scene).unwrap();
        assert_eq!(decals.len(), 1);
        decals.step(0.5);
        assert!((decals.remaining(owner).unwrap() - 0.5).abs() < 1e-6);
        decals.sync(&scene).unwrap();
        assert_eq!(decals.len(), 1);
        assert!((decals.remaining(owner).unwrap() - 0.5).abs() < 1e-6);
        decals.step(0.6);
        assert!(decals.is_empty());
        for _ in 0..3 {
            decals.sync(&scene).unwrap();
            assert!(
                decals.is_empty(),
                "expired authored decal must stay expired through sync"
            );
        }
        assert_eq!(decals.alpha(owner), 0.0);
        // Runtime-spawned finite decals follow the same suppression rule.
        let spawned = decals
            .spawn(
                &mut scene,
                None,
                Transform::default(),
                authored_decal(Some(0.5)),
            )
            .unwrap();
        decals.sync(&scene).unwrap();
        assert_eq!(decals.len(), 1);
        decals.step(0.6);
        assert!(decals.is_empty());
        decals.sync(&scene).unwrap();
        assert!(decals.is_empty());
        assert_eq!(decals.alpha(spawned), 0.0);
    }

    #[test]
    fn suppressed_decal_revives_after_descriptor_or_component_change() {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(owner, authored_decal(Some(1.0)))
            .unwrap();
        let mut decals = SceneDecals::build(&scene).unwrap();
        decals.step(1.5);
        assert!(decals.is_empty());
        decals.sync(&scene).unwrap();
        assert!(decals.is_empty());
        // Replacing the descriptor revives the decal with its new lifetime.
        scene
            .insert_component(
                owner,
                Decal3D {
                    texture: None,
                    size: [2.0, 2.0],
                    color: [0.5; 4],
                    lifetime: Some(2.0),
                    fade: true,
                },
            )
            .unwrap();
        decals.sync(&scene).unwrap();
        assert_eq!(decals.len(), 1);
        assert_eq!(decals.remaining(owner), Some(2.0));
        // Changing the live descriptor restarts it with the new values.
        decals.step(0.5);
        assert!((decals.remaining(owner).unwrap() - 1.5).abs() < 1e-6);
        scene
            .component_mut::<Decal3D>(owner)
            .unwrap()
            .unwrap()
            .lifetime = Some(3.0);
        decals.sync(&scene).unwrap();
        assert_eq!(decals.remaining(owner), Some(3.0));
        decals.step(3.5);
        assert!(decals.is_empty());
        decals.sync(&scene).unwrap();
        assert!(decals.is_empty());
        // Removing and re-adding the component revives it.
        scene.remove_component::<Decal3D>(owner).unwrap();
        decals.sync(&scene).unwrap();
        assert!(decals.is_empty());
        scene
            .insert_component(owner, authored_decal(Some(1.0)))
            .unwrap();
        decals.sync(&scene).unwrap();
        assert_eq!(decals.len(), 1);
        assert_eq!(decals.remaining(owner), Some(1.0));
    }

    #[test]
    fn clear_suppresses_readd_until_component_changes() {
        let mut scene = SceneGraph::new(4);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, authored_decal(None)).unwrap();
        let mut decals = SceneDecals::build(&scene).unwrap();
        assert_eq!(decals.len(), 1);
        decals.clear();
        assert!(decals.is_empty());
        for _ in 0..2 {
            decals.sync(&scene).unwrap();
            assert!(
                decals.is_empty(),
                "clear must suppress an unchanged component"
            );
        }
        // Replacing the descriptor revives it.
        scene
            .insert_component(
                owner,
                Decal3D {
                    texture: None,
                    size: [1.0, 2.0],
                    color: [0.25; 4],
                    lifetime: Some(1.0),
                    fade: true,
                },
            )
            .unwrap();
        decals.sync(&scene).unwrap();
        assert_eq!(decals.len(), 1);
        // Clear again, then remove and re-add the component.
        decals.clear();
        decals.sync(&scene).unwrap();
        assert!(decals.is_empty());
        scene.remove_component::<Decal3D>(owner).unwrap();
        decals.sync(&scene).unwrap();
        assert!(decals.is_empty());
        scene.insert_component(owner, authored_decal(None)).unwrap();
        decals.sync(&scene).unwrap();
        assert_eq!(decals.len(), 1);
        // Runtime-spawned decals cleared by the same call also stay suppressed.
        let spawned = decals
            .spawn(
                &mut scene,
                None,
                Transform::default(),
                authored_decal(Some(1.0)),
            )
            .unwrap();
        decals.clear();
        decals.sync(&scene).unwrap();
        assert!(decals.is_empty());
        scene.remove_component::<Decal3D>(spawned).unwrap();
        scene
            .insert_component(spawned, authored_decal(Some(1.0)))
            .unwrap();
        decals.sync(&scene).unwrap();
        assert_eq!(decals.len(), 1);
    }

    #[test]
    fn infinite_decals_stay_live_across_steps_and_sync() {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, authored_decal(None)).unwrap();
        let mut decals = SceneDecals::build(&scene).unwrap();
        decals.sync(&scene).unwrap();
        assert_eq!(decals.len(), 1);
        assert_eq!(decals.remaining(owner), None);
        decals.step(10_000.0);
        assert_eq!(decals.alpha(owner), 1.0);
        decals.sync(&scene).unwrap();
        assert_eq!(decals.len(), 1);
        assert_eq!(decals.alpha(owner), 1.0);
        decals.set_paused(true);
        decals.step(10.0);
        assert_eq!(decals.len(), 1);
        decals.set_paused(false);
        decals.sync(&scene).unwrap();
        assert_eq!(decals.len(), 1);
    }

    #[test]
    fn decal_mutations_keep_suppression_revision_current() {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                Decal3D {
                    texture: None,
                    size: [1.0, 2.0],
                    color: [0.5; 4],
                    lifetime: Some(1.0),
                    fade: true,
                },
            )
            .unwrap();
        let mut decals = SceneDecals::build(&scene).unwrap();
        assert!(
            decals
                .set_color(&mut scene, owner, [0.25, 0.5, 0.75, 1.0])
                .unwrap()
        );
        assert!(decals.set_fade(&mut scene, owner, false).unwrap());
        decals.sync(&scene).unwrap();
        assert_eq!(decals.len(), 1);
        decals.step(0.6);
        decals.sync(&scene).unwrap();
        assert_eq!(decals.len(), 1);
        decals.step(0.6);
        assert!(decals.is_empty());
        decals.sync(&scene).unwrap();
        assert!(
            decals.is_empty(),
            "scene component mutations must not revive an expired decal"
        );
        let revived = decals
            .spawn(
                &mut scene,
                None,
                Transform::default(),
                authored_decal(Some(1.0)),
            )
            .unwrap();
        assert!(decals.set_lifetime(revived, Some(0.25)));
        decals.step(0.3);
        assert!(decals.is_empty());
        decals.sync(&scene).unwrap();
        assert!(decals.is_empty());
    }

    #[test]
    fn triggered_finite_decal_expires_once_without_resurrecting() {
        let mut scene = SceneGraph::new(3);
        let trigger = scene.spawn(None, Transform::default()).unwrap();
        let mut decals = SceneDecals::build(&scene).unwrap();
        let owner = decals
            .spawn_triggered(
                &mut scene,
                trigger,
                Transform::default(),
                authored_decal(Some(1.0)),
            )
            .unwrap();
        decals.sync(&scene).unwrap();
        assert_eq!(decals.len(), 1);
        decals.step(1.5);
        assert!(decals.is_empty());
        decals.sync(&scene).unwrap();
        assert!(decals.is_empty());
        assert_eq!(decals.remove_triggered(&mut scene, trigger).unwrap(), 1);
        assert!(scene.component::<Decal3D>(owner).is_err());
    }

    #[test]
    fn gameplay_validation_rejects_invalid_decal_descriptors() {
        let valid_decal = Decal3D {
            texture: None,
            size: [1.0, 2.0],
            color: [0.5, 0.25, 0.75, 1.0],
            lifetime: Some(2.0),
            fade: true,
        };
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(owner, valid_decal.clone()).unwrap();
        crate::validate_game_descriptors(&scene, 128).unwrap();
        for (size, color, lifetime) in [
            ([0.0, 1.0], [1.0; 4], None),
            ([1.0, 1001.0], [1.0; 4], None),
            ([1.0, 1.0], [1.5, 1.0, 1.0, 1.0], None),
            ([1.0, 1.0], [f32::NAN; 4], None),
            ([1.0, 1.0], [1.0; 4], Some(0.0)),
            ([1.0, 1.0], [1.0; 4], Some(601.0)),
        ] {
            scene
                .insert_component(
                    owner,
                    Decal3D {
                        texture: None,
                        size,
                        color,
                        lifetime,
                        fade: true,
                    },
                )
                .unwrap();
            assert_eq!(
                crate::validate_game_descriptors(&scene, 128)
                    .unwrap_err()
                    .to_string(),
                "invalid game.decal-3d.v1 descriptor"
            );
        }
        scene.insert_component(owner, valid_decal.clone()).unwrap();
        for (size, color, lifetime) in [
            ([0.0, 1.0], [1.0; 4], None),
            ([1.0, 1.0], [-0.1, 1.0, 1.0, 1.0], None),
            ([1.0, 1.0], [1.0; 4], Some(0.001)),
        ] {
            scene
                .insert_component(
                    owner,
                    TriggerDecal3D {
                        decal: Decal3D {
                            texture: None,
                            size,
                            color,
                            lifetime,
                            fade: true,
                        },
                        despawn_on_exit: true,
                    },
                )
                .unwrap();
            assert_eq!(
                crate::validate_game_descriptors(&scene, 128)
                    .unwrap_err()
                    .to_string(),
                "invalid game.trigger-decal-3d.v1 descriptor"
            );
        }
        scene
            .insert_component(
                owner,
                TriggerDecal3D {
                    decal: valid_decal.clone(),
                    despawn_on_exit: true,
                },
            )
            .unwrap();
        crate::validate_game_descriptors(&scene, 128).unwrap();
    }

    fn checkpoint_registry() -> voxy_scene::ComponentRegistry {
        let mut registry = voxy_scene::ComponentRegistry::default();
        crate::register_components(&mut registry).unwrap();
        registry
    }

    fn checkpoint_scene_json() -> &'static str {
        r#"{"version":1,"objects":[
          {"id":"trigger-a","parent":null,"name":"Trigger A","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.trigger-decal-3d.v1":{"decal":{"size":[1,1],"color":[1,1,1,1],"lifetime":2.0,"fade":true},"despawn_on_exit":true}}},
          {"id":"trigger-b","parent":null,"name":"Trigger B","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.trigger-decal-3d.v1":{"decal":{"size":[1,1],"color":[1,1,1,1],"lifetime":2.0,"fade":true},"despawn_on_exit":true}}},
          {"id":"decal-a","parent":null,"name":"Decal A","active":true,"translation":[1,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.decal-3d.v1":{"size":[1,1],"color":[1,1,1,1],"lifetime":2.0,"fade":true}}},
          {"id":"decal-b","parent":null,"name":"Decal B","active":true,"translation":[2,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.decal-3d.v1":{"size":[1,1],"color":[1,1,1,1],"fade":true}}}
        ]}"#
    }

    fn load_checkpoint_scene(
        registry: &voxy_scene::ComponentRegistry,
        json: &str,
    ) -> voxy_scene::LoadedScene {
        voxy_scene::SceneDocument::from_json(json)
            .unwrap()
            .load(registry, 16)
            .unwrap()
    }

    fn simple_decal_scene(registry: &voxy_scene::ComponentRegistry) -> voxy_scene::LoadedScene {
        load_checkpoint_scene(
            registry,
            r#"{"version":1,"objects":[
              {"id":"decal","parent":null,"name":"Decal","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.decal-3d.v1":{"size":[1,1],"color":[1,1,1,1],"lifetime":2.0,"fade":true}}}
            ]}"#,
        )
    }

    fn decal_and_extra_scene(registry: &voxy_scene::ComponentRegistry) -> voxy_scene::LoadedScene {
        load_checkpoint_scene(
            registry,
            r#"{"version":1,"objects":[
              {"id":"decal","parent":null,"name":"Decal","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.decal-3d.v1":{"size":[1,1],"color":[1,1,1,1],"lifetime":2.0,"fade":true}}},
              {"id":"extra","parent":null,"name":"Extra","active":true,"translation":[1,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.decal-3d.v1":{"size":[1,1],"color":[1,1,1,1],"lifetime":2.0,"fade":true}}}
            ]}"#,
        )
    }

    #[test]
    fn checkpoint_roundtrip_preserves_midfade_lifetime_and_pause() {
        let registry = checkpoint_registry();
        let source = load_checkpoint_scene(&registry, checkpoint_scene_json());
        let mut decals = SceneDecals::build(&source.graph).unwrap();
        let decal_a = source.resolve(&ObjectId("decal-a".into())).unwrap();
        let decal_b = source.resolve(&ObjectId("decal-b".into())).unwrap();
        decals.step(0.5);
        assert_eq!(decals.remaining(decal_a), Some(1.5));
        assert_eq!(decals.remaining(decal_b), None);
        decals.set_paused(true);
        let saved = decals
            .checkpoint(
                &source.graph,
                |node| source.identity(node).cloned(),
                64 * 1024,
            )
            .unwrap();
        let encoded = saved.to_json(64 * 1024).unwrap();
        let decoded = SceneDecalsCheckpoint::from_json(&encoded, 64 * 1024).unwrap();
        assert_eq!(decoded, saved);
        let target = load_checkpoint_scene(&registry, checkpoint_scene_json());
        let mut restored =
            SceneDecals::restore(&target.graph, &decoded, |id| target.resolve(id)).unwrap();
        let target_a = target.resolve(&ObjectId("decal-a".into())).unwrap();
        let target_b = target.resolve(&ObjectId("decal-b".into())).unwrap();
        assert_eq!(restored.len(), 2);
        assert!(restored.paused());
        assert_eq!(restored.remaining(target_a), Some(1.5));
        assert_eq!(restored.remaining(target_b), None);
        assert!((restored.alpha(target_a) - 0.75).abs() < 1e-6);
        restored.step(10.0);
        assert_eq!(restored.remaining(target_a), Some(1.5));
        restored.set_paused(false);
        decals.set_paused(false);
        decals.step(0.5);
        restored.step(0.5);
        assert_eq!(decals.remaining(decal_a), Some(1.0));
        assert_eq!(restored.remaining(target_a), Some(1.0));
        assert!((restored.alpha(target_a) - 0.5).abs() < 1e-6);
        decals.step(1.1);
        restored.step(1.1);
        assert_eq!(decals.len(), 1);
        assert_eq!(restored.len(), 1);
        assert!(decals.remaining(decal_a).is_none());
        assert!(restored.remaining(target_a).is_none());
        restored.sync(&target.graph).unwrap();
        assert_eq!(
            restored.len(),
            1,
            "restored finite decal must stay expired through sync"
        );
    }

    #[test]
    fn checkpoint_preserves_suppression_and_revives_after_restore() {
        let registry = checkpoint_registry();
        let source = load_checkpoint_scene(&registry, checkpoint_scene_json());
        let mut decals = SceneDecals::build(&source.graph).unwrap();
        decals.step(2.5);
        assert_eq!(decals.len(), 1);
        let saved = decals
            .checkpoint(
                &source.graph,
                |node| source.identity(node).cloned(),
                64 * 1024,
            )
            .unwrap();
        let mut target = load_checkpoint_scene(&registry, checkpoint_scene_json());
        let target_a = target.resolve(&ObjectId("decal-a".into())).unwrap();
        let target_b = target.resolve(&ObjectId("decal-b".into())).unwrap();
        let mut restored =
            SceneDecals::restore(&target.graph, &saved, |id| target.resolve(id)).unwrap();
        assert_eq!(restored.len(), 1);
        assert!(restored.remaining(target_a).is_none());
        assert_eq!(restored.remaining(target_b), None);
        restored.sync(&target.graph).unwrap();
        assert_eq!(restored.len(), 1);
        // Descriptor replacement revives the suppressed decal after restore.
        target
            .graph
            .insert_component(
                target_a,
                Decal3D {
                    texture: None,
                    size: [2.0, 2.0],
                    color: [0.5; 4],
                    lifetime: Some(1.5),
                    fade: true,
                },
            )
            .unwrap();
        restored.sync(&target.graph).unwrap();
        assert_eq!(restored.len(), 2);
        assert_eq!(restored.remaining(target_a), Some(1.5));
        // Expire again, then remove and re-add the component to revive.
        restored.step(2.0);
        assert_eq!(restored.len(), 1);
        restored.sync(&target.graph).unwrap();
        assert_eq!(restored.len(), 1);
        target.graph.remove_component::<Decal3D>(target_a).unwrap();
        restored.sync(&target.graph).unwrap();
        target
            .graph
            .insert_component(
                target_a,
                Decal3D {
                    texture: None,
                    size: [1.0, 1.0],
                    color: [1.0; 4],
                    lifetime: Some(2.0),
                    fade: true,
                },
            )
            .unwrap();
        restored.sync(&target.graph).unwrap();
        assert_eq!(restored.len(), 2);
        assert_eq!(restored.remaining(target_a), Some(2.0));

        // clear() suppression survives restore until the component changes.
        let cleared_source = load_checkpoint_scene(&registry, checkpoint_scene_json());
        let mut cleared = SceneDecals::build(&cleared_source.graph).unwrap();
        cleared.clear();
        let saved_clear = cleared
            .checkpoint(
                &cleared_source.graph,
                |node| cleared_source.identity(node).cloned(),
                64 * 1024,
            )
            .unwrap();
        let mut clear_target = load_checkpoint_scene(&registry, checkpoint_scene_json());
        let clear_a = clear_target.resolve(&ObjectId("decal-a".into())).unwrap();
        let mut restored_clear = SceneDecals::restore(&clear_target.graph, &saved_clear, |id| {
            clear_target.resolve(id)
        })
        .unwrap();
        assert!(restored_clear.is_empty());
        restored_clear.sync(&clear_target.graph).unwrap();
        assert!(restored_clear.is_empty());
        clear_target
            .graph
            .insert_component(
                clear_a,
                Decal3D {
                    texture: None,
                    size: [1.0, 1.0],
                    color: [0.25; 4],
                    lifetime: Some(1.25),
                    fade: true,
                },
            )
            .unwrap();
        restored_clear.sync(&clear_target.graph).unwrap();
        assert_eq!(restored_clear.len(), 1);
        assert_eq!(restored_clear.remaining(clear_a), Some(1.25));
    }

    #[test]
    fn checkpoint_preserves_trigger_bindings_with_runtime_identity() {
        let registry = checkpoint_registry();
        let mut source = load_checkpoint_scene(&registry, checkpoint_scene_json());
        let mut decals = SceneDecals::build(&source.graph).unwrap();
        let trigger_a = source.resolve(&ObjectId("trigger-a".into())).unwrap();
        let trigger_b = source.resolve(&ObjectId("trigger-b".into())).unwrap();
        let live = decals
            .spawn_triggered(
                &mut source.graph,
                trigger_a,
                Transform::default(),
                Decal3D {
                    texture: Some("decals/trigger".into()),
                    size: [1.0, 1.0],
                    color: [1.0; 4],
                    lifetime: Some(2.0),
                    fade: true,
                },
            )
            .unwrap();
        let expired = decals
            .spawn_triggered(
                &mut source.graph,
                trigger_b,
                Transform::default(),
                Decal3D {
                    texture: None,
                    size: [1.0, 1.0],
                    color: [1.0; 4],
                    lifetime: Some(0.5),
                    fade: true,
                },
            )
            .unwrap();
        decals.step(0.6);
        assert!(decals.suppressed.contains_key(&expired));
        assert!(decals.remaining(live).is_some());
        let bindings =
            checkpoint_identity_bindings(&source.graph, |node| source.identity(node).cloned())
                .unwrap();
        assert!(
            bindings
                .iter()
                .any(|(id, _)| id.0 == "runtime-decal-000000")
        );
        let view = voxy_scene::SceneCheckpointView::new(&source.graph, bindings).unwrap();
        let document = view.capture(&registry).unwrap();
        let target = document.load(&registry, 16).unwrap();
        let saved = decals
            .checkpoint(
                &source.graph,
                |node| view.identity(node).cloned(),
                64 * 1024,
            )
            .unwrap();
        let target_trigger_a = target.resolve(&ObjectId("trigger-a".into())).unwrap();
        let target_trigger_b = target.resolve(&ObjectId("trigger-b".into())).unwrap();
        let target_live = target
            .resolve(&ObjectId("runtime-decal-000000".into()))
            .unwrap();
        let target_expired = target
            .resolve(&ObjectId("runtime-decal-000001".into()))
            .unwrap();
        let mut restored =
            SceneDecals::restore(&target.graph, &saved, |id| target.resolve(id)).unwrap();
        assert_eq!(restored.len(), 3);
        assert!((restored.remaining(target_live).unwrap() - 1.4).abs() < 1e-6);
        assert_eq!(
            target
                .graph
                .component::<Decal3D>(target_live)
                .unwrap()
                .unwrap()
                .texture
                .as_deref(),
            Some("decals/trigger")
        );
        restored.sync(&target.graph).unwrap();
        assert_eq!(restored.len(), 3);
        let mut target = target;
        assert_eq!(
            restored
                .remove_triggered(&mut target.graph, target_trigger_b)
                .unwrap(),
            1
        );
        assert!(target.graph.component::<Decal3D>(target_expired).is_err());
        assert_eq!(
            restored
                .remove_triggered(&mut target.graph, target_trigger_a)
                .unwrap(),
            1
        );
        assert!(target.graph.component::<Decal3D>(target_live).is_err());
        assert_eq!(restored.len(), 2);
    }

    #[test]
    fn checkpoint_identity_bindings_assign_runtime_decal_ids_and_reject_other_nodes() {
        let mut scene = SceneGraph::new(4);
        let authored = scene.spawn(None, Transform::default()).unwrap();
        let runtime = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(runtime, authored_decal(Some(1.0)))
            .unwrap();
        let bindings = checkpoint_identity_bindings(&scene, |node| {
            (node == authored).then(|| ObjectId("authored".into()))
        })
        .unwrap();
        assert_eq!(
            bindings,
            vec![
                (ObjectId("authored".into()), authored),
                (ObjectId("runtime-decal-000000".into()), runtime),
            ]
        );
        let bindings = checkpoint_identity_bindings(&scene, |node| {
            (node == authored).then(|| ObjectId("runtime-decal-000000".into()))
        })
        .unwrap();
        assert!(bindings.contains(&(ObjectId("runtime-decal-000001".into()), runtime)));
        let unnamed = scene.spawn(None, Transform::default()).unwrap();
        assert_eq!(
            checkpoint_identity_bindings(&scene, |node| {
                (node == authored).then(|| ObjectId("authored".into()))
            })
            .unwrap_err()
            .to_string(),
            "unidentified non-decal scene object in checkpoint"
        );
        scene.remove_subtree(unnamed).unwrap();
        scene.spawn(None, Transform::default()).unwrap();
        assert_eq!(
            checkpoint_identity_bindings(&scene, |_| Some(ObjectId("dup".into())))
                .unwrap_err()
                .to_string(),
            "duplicate or empty checkpoint identity"
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers every bounded field and duplicate rule of the decal checkpoint shape"
    )]
    fn checkpoint_validation_rejects_bounds_duplicates_and_bad_bits() {
        let registry = checkpoint_registry();
        let source = simple_decal_scene(&registry);
        let mut decals = SceneDecals::build(&source.graph).unwrap();
        decals.step(0.5);
        let valid = decals
            .checkpoint(
                &source.graph,
                |node| source.identity(node).cloned(),
                64 * 1024,
            )
            .unwrap();
        assert_eq!(valid.entries.len(), 1);
        let mut bad = valid.clone();
        bad.version = 2;
        assert_eq!(
            bad.validate().unwrap_err().to_string(),
            "unsupported decal checkpoint version"
        );
        assert_eq!(
            SceneDecals::restore(&source.graph, &bad, |id| source.resolve(id))
                .unwrap_err()
                .to_string(),
            "unsupported decal checkpoint version"
        );
        assert!(SceneDecalsCheckpoint::from_json("{}", 64 * 1024).is_err());
        assert_eq!(
            valid.to_json(4).unwrap_err().to_string(),
            "decal checkpoint byte budget"
        );
        for (remaining, lifetime) in [
            (f32::NAN, Some(2.0)),
            (0.0, Some(2.0)),
            (-0.5, Some(2.0)),
            (2.5, Some(2.0)),
            (f32::INFINITY, Some(2.0)),
            (1.0, None),
        ] {
            let mut bad = valid.clone();
            bad.entries[0].remaining_bits = remaining.to_bits();
            bad.entries[0].lifetime_bits = lifetime.map(f32::to_bits);
            assert_eq!(
                bad.validate().unwrap_err().to_string(),
                "invalid decal checkpoint entry"
            );
        }
        for lifetime in [Some(0.0), Some(0.001), Some(601.0), Some(f32::NAN)] {
            let mut bad = valid.clone();
            bad.entries[0].lifetime_bits = lifetime.map(f32::to_bits);
            assert_eq!(
                bad.validate().unwrap_err().to_string(),
                "invalid decal checkpoint entry"
            );
        }
        let mut bad = valid.clone();
        bad.entries.push(bad.entries[0].clone());
        assert_eq!(
            bad.validate().unwrap_err().to_string(),
            "duplicate decal checkpoint owner"
        );
        let mut bad = valid.clone();
        bad.suppressed.push(bad.entries[0].owner.clone());
        assert_eq!(
            bad.validate().unwrap_err().to_string(),
            "conflicting decal checkpoint live and suppressed owner"
        );
        let mut bad = valid.clone();
        bad.entries.clear();
        bad.suppressed = vec![ObjectId("same".into()), ObjectId("same".into())];
        assert_eq!(
            bad.validate().unwrap_err().to_string(),
            "duplicate suppressed decal checkpoint owner"
        );
        let mut bad = valid.clone();
        bad.entries = (0..=MAX_DECALS)
            .map(|index| DecalEntryCheckpoint {
                owner: ObjectId(format!("owner-{index}")),
                remaining_bits: 1.0f32.to_bits(),
                lifetime_bits: Some(1.0f32.to_bits()),
                fade: true,
            })
            .collect();
        assert_eq!(
            bad.validate().unwrap_err().to_string(),
            "decal checkpoint capacity"
        );
        let mut bad = valid.clone();
        bad.entries.clear();
        bad.suppressed = (0..=MAX_SUPPRESSED_DECALS)
            .map(|index| ObjectId(format!("owner-{index}")))
            .collect();
        assert_eq!(
            bad.validate().unwrap_err().to_string(),
            "decal checkpoint suppression capacity"
        );
        let mut bad = valid.clone();
        bad.triggered = vec![
            DecalTriggerCheckpoint {
                trigger: ObjectId("t".into()),
                decals: vec![ObjectId("d".into())],
            },
            DecalTriggerCheckpoint {
                trigger: ObjectId("t".into()),
                decals: vec![ObjectId("e".into())],
            },
        ];
        assert_eq!(
            bad.validate().unwrap_err().to_string(),
            "duplicate decal checkpoint trigger owner"
        );
        let mut bad = valid.clone();
        bad.triggered = vec![DecalTriggerCheckpoint {
            trigger: ObjectId("t".into()),
            decals: Vec::new(),
        }];
        assert_eq!(
            bad.validate().unwrap_err().to_string(),
            "empty decal checkpoint trigger binding"
        );
        let mut bad = valid.clone();
        bad.triggered = vec![
            DecalTriggerCheckpoint {
                trigger: ObjectId("t".into()),
                decals: vec![ObjectId("d".into())],
            },
            DecalTriggerCheckpoint {
                trigger: ObjectId("u".into()),
                decals: vec![ObjectId("d".into())],
            },
        ];
        assert_eq!(
            bad.validate().unwrap_err().to_string(),
            "duplicate triggered decal checkpoint owner"
        );
    }

    #[test]
    fn checkpoint_restore_rejects_unknown_missing_foreign_and_inactive_owners() {
        let registry = checkpoint_registry();
        let source = simple_decal_scene(&registry);
        let mut decals = SceneDecals::build(&source.graph).unwrap();
        decals.step(0.5);
        let saved = decals
            .checkpoint(
                &source.graph,
                |node| source.identity(node).cloned(),
                64 * 1024,
            )
            .unwrap();
        let target = simple_decal_scene(&registry);
        let mut bad = saved.clone();
        bad.entries[0].owner = ObjectId("ghost".into());
        assert_eq!(
            bad.restore(&target.graph, |id| target.resolve(id))
                .unwrap_err()
                .to_string(),
            "missing decal checkpoint owner"
        );
        let mut missing = simple_decal_scene(&registry);
        let missing_node = missing.resolve(&ObjectId("decal".into())).unwrap();
        missing
            .graph
            .remove_component::<Decal3D>(missing_node)
            .unwrap();
        assert_eq!(
            saved
                .restore(&missing.graph, |id| missing.resolve(id))
                .unwrap_err()
                .to_string(),
            "missing decal checkpoint component"
        );
        let mut inactive = simple_decal_scene(&registry);
        let inactive_node = inactive.resolve(&ObjectId("decal".into())).unwrap();
        inactive.graph.set_active(inactive_node, false).unwrap();
        assert_eq!(
            saved
                .restore(&inactive.graph, |id| inactive.resolve(id))
                .unwrap_err()
                .to_string(),
            "inactive decal checkpoint owner"
        );
        let foreign = decal_and_extra_scene(&registry);
        let before = foreign.graph.change_token();
        assert_eq!(
            saved
                .restore(&foreign.graph, |id| foreign.resolve(id))
                .unwrap_err()
                .to_string(),
            "missing decal checkpoint entry"
        );
        assert_eq!(foreign.graph.change_token(), before);
        let mut expired = SceneDecals::build(&source.graph).unwrap();
        expired.step(2.5);
        let saved_suppressed = expired
            .checkpoint(
                &source.graph,
                |node| source.identity(node).cloned(),
                64 * 1024,
            )
            .unwrap();
        assert_eq!(saved_suppressed.suppressed.len(), 1);
        let mut ghost = saved_suppressed.clone();
        ghost.suppressed[0] = ObjectId("ghost".into());
        assert_eq!(
            ghost
                .restore(&target.graph, |id| target.resolve(id))
                .unwrap_err()
                .to_string(),
            "missing suppressed decal owner"
        );
        assert_eq!(
            saved_suppressed
                .restore(&missing.graph, |id| missing.resolve(id))
                .unwrap_err()
                .to_string(),
            "missing suppressed decal component"
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers valid trigger restore plus malformed owner, component and descriptor cases"
    )]
    fn checkpoint_restore_validates_trigger_bindings() {
        let registry = checkpoint_registry();
        let mut source = load_checkpoint_scene(&registry, checkpoint_scene_json());
        let mut decals = SceneDecals::build(&source.graph).unwrap();
        let trigger_a = source.resolve(&ObjectId("trigger-a".into())).unwrap();
        decals
            .spawn_triggered(
                &mut source.graph,
                trigger_a,
                Transform::default(),
                Decal3D {
                    texture: None,
                    size: [1.0, 1.0],
                    color: [1.0; 4],
                    lifetime: Some(2.0),
                    fade: true,
                },
            )
            .unwrap();
        let bindings =
            checkpoint_identity_bindings(&source.graph, |node| source.identity(node).cloned())
                .unwrap();
        let view = voxy_scene::SceneCheckpointView::new(&source.graph, bindings).unwrap();
        let document = view.capture(&registry).unwrap();
        let target = document.load(&registry, 16).unwrap();
        let saved = decals
            .checkpoint(
                &source.graph,
                |node| view.identity(node).cloned(),
                64 * 1024,
            )
            .unwrap();
        assert_eq!(saved.triggered.len(), 1);
        let mut invalid_trigger = document.clone();
        let trigger_object = invalid_trigger
            .objects
            .iter_mut()
            .find(|object| object.id.0 == "trigger-a")
            .unwrap();
        trigger_object.components.insert(
            "game.trigger-decal-3d.v1".into(),
            serde_json::json!({
                "decal": {"size": [0.0, 0.0], "color": [1.0, 1.0, 1.0, 1.0]},
                "despawn_on_exit": true
            }),
        );
        let invalid_target = invalid_trigger.load(&registry, 16).unwrap();
        assert_eq!(
            saved
                .restore(&invalid_target.graph, |id| invalid_target.resolve(id))
                .unwrap_err()
                .to_string(),
            "invalid decal trigger descriptor"
        );
        SceneDecals::restore(&target.graph, &saved, |id| target.resolve(id)).unwrap();
        let mut invalid_source = load_checkpoint_scene(&registry, checkpoint_scene_json());
        let invalid_trigger_node = invalid_source
            .resolve(&ObjectId("trigger-a".into()))
            .unwrap();
        invalid_source
            .graph
            .insert_component(
                invalid_trigger_node,
                TriggerDecal3D {
                    decal: Decal3D {
                        texture: None,
                        size: [0.0, 0.0],
                        color: [1.0; 4],
                        lifetime: Some(2.0),
                        fade: true,
                    },
                    despawn_on_exit: true,
                },
            )
            .unwrap();
        let mut invalid_decals = SceneDecals::build(&invalid_source.graph).unwrap();
        invalid_decals
            .spawn_triggered(
                &mut invalid_source.graph,
                invalid_trigger_node,
                Transform::default(),
                Decal3D {
                    texture: None,
                    size: [1.0, 1.0],
                    color: [1.0; 4],
                    lifetime: Some(2.0),
                    fade: true,
                },
            )
            .unwrap();
        let invalid_bindings = checkpoint_identity_bindings(&invalid_source.graph, |node| {
            invalid_source.identity(node).cloned()
        })
        .unwrap();
        let invalid_view =
            voxy_scene::SceneCheckpointView::new(&invalid_source.graph, invalid_bindings).unwrap();
        assert_eq!(
            invalid_decals
                .checkpoint(
                    &invalid_source.graph,
                    |node| invalid_view.identity(node).cloned(),
                    64 * 1024
                )
                .unwrap_err()
                .to_string(),
            "invalid game.trigger-decal-3d.v1 descriptor"
        );
        let mut bad = saved.clone();
        bad.triggered[0].decals[0] = ObjectId("ghost".into());
        assert_eq!(
            bad.restore(&target.graph, |id| target.resolve(id))
                .unwrap_err()
                .to_string(),
            "missing triggered decal owner"
        );
        let mut bad = saved.clone();
        bad.triggered[0].decals[0] = ObjectId("trigger-a".into());
        assert_eq!(
            bad.restore(&target.graph, |id| target.resolve(id))
                .unwrap_err()
                .to_string(),
            "missing triggered decal component"
        );
        let mut bad = saved.clone();
        bad.triggered[0].trigger = ObjectId("decal-a".into());
        assert_eq!(
            bad.restore(&target.graph, |id| target.resolve(id))
                .unwrap_err()
                .to_string(),
            "invalid decal trigger owner"
        );
        let mut bad = saved.clone();
        bad.triggered[0].trigger = ObjectId("ghost".into());
        assert_eq!(
            bad.restore(&target.graph, |id| target.resolve(id))
                .unwrap_err()
                .to_string(),
            "missing decal trigger owner"
        );
    }

    #[test]
    fn extend_checkpoint_identity_bindings_preserves_retired_ids_and_avoids_collisions() {
        let registry = checkpoint_registry();
        let mut loaded = load_checkpoint_scene(
            &registry,
            r#"{"version":1,"objects":[
              {"id":"runtime-decal-000000","parent":null,"name":"Retired","active":true,
               "translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{}}
            ]}"#,
        );
        let retired = loaded
            .resolve(&ObjectId("runtime-decal-000000".into()))
            .unwrap();
        loaded.graph.remove_subtree(retired).unwrap();
        let runtime = loaded.graph.spawn(None, Transform::default()).unwrap();
        loaded
            .graph
            .insert_component(runtime, authored_decal(Some(1.0)))
            .unwrap();
        let view = loaded.checkpoint_view();
        let bindings = extend_checkpoint_identity_bindings(&view).unwrap();
        assert!(bindings.contains(&(ObjectId("runtime-decal-000000".into()), retired)));
        assert!(bindings.contains(&(ObjectId("runtime-decal-000001".into()), runtime)));
        let mut plain_loaded = load_checkpoint_scene(
            &registry,
            r#"{"version":1,"objects":[
              {"id":"keep","parent":null,"name":"Keep","active":true,
               "translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{}}
            ]}"#,
        );
        plain_loaded
            .graph
            .spawn(None, Transform::default())
            .unwrap();
        let plain_view = plain_loaded.checkpoint_view();
        assert_eq!(
            extend_checkpoint_identity_bindings(&plain_view)
                .unwrap_err()
                .to_string(),
            "unidentified non-decal scene object in checkpoint"
        );
    }

    #[test]
    fn decal_texture_keys_validate_and_legacy_json_defaults_to_none() {
        let base = Decal3D {
            texture: None,
            size: [1.0, 2.0],
            color: [0.5, 0.25, 0.75, 1.0],
            lifetime: Some(2.0),
            fade: true,
        };
        assert!(base.valid());
        let legacy = serde_json::to_value(&base).unwrap();
        assert!(legacy.get("texture").is_none());
        let parsed: Decal3D = serde_json::from_str(r#"{"size":[1,2]}"#).unwrap();
        assert_eq!(parsed.texture, None);
        let textured = Decal3D {
            texture: Some("decals/burn".into()),
            ..base.clone()
        };
        assert!(textured.valid());
        let encoded = serde_json::to_value(&textured).unwrap();
        assert_eq!(encoded["texture"], "decals/burn");
        assert_eq!(
            serde_json::from_value::<Decal3D>(encoded)
                .unwrap()
                .texture
                .as_deref(),
            Some("decals/burn")
        );
        let trigger = TriggerDecal3D {
            decal: textured.clone(),
            despawn_on_exit: true,
        };
        assert!(trigger.valid());
        for bad in [
            String::new(),
            "x".repeat(MAX_DECAL_TEXTURE_KEY_BYTES + 1),
            "bad\nkey".into(),
            "bad\0key".into(),
        ] {
            let mut candidate = base.clone();
            candidate.texture = Some(bad.clone());
            assert!(!candidate.valid(), "invalid texture key accepted: {bad:?}");
            let mut trigger = trigger.clone();
            trigger.decal.texture = Some(bad);
            assert!(!trigger.valid());
        }
        assert!(
            Decal3D {
                texture: Some("x".repeat(MAX_DECAL_TEXTURE_KEY_BYTES)),
                ..base
            }
            .valid()
        );
    }
}
