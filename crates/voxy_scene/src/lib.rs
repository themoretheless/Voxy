//! Renderer-independent scene hierarchy with generational object handles.
mod fog;
pub use fog::{FogBounds, FogError, FogVolume};

mod simulation;
pub use simulation::{
    RenderWorldCache, SceneCheckpointError, SceneSimulation, SceneSimulationCheckpoint,
    SimulationError, SimulationFrame, SimulationLimits, SimulationPresentationCheckpoint,
    SimulationStepError,
};
mod extraction;
pub use extraction::{
    ExtractedInstance, SceneExtraction, ScopedExtractionError, extraction_schedule,
    projected_screen_height_fraction,
};
mod picking;
pub use picking::{
    PickBounds, PickError, PickHit, PickRay, PickResult, PickViewport, sah_split_cost,
};

mod file;
pub use file::{SceneFileError, read_scene_file, read_scene_file_migrated, save_scene_file};

mod history;
pub use history::{
    HistoryChangeToken, HistoryCheckpointLimits, PreparedSceneHistory, SceneEdit, SceneHistory,
    SceneHistoryCheckpoint,
};

mod events;
pub use events::{DoubleBufferedEvents, EventChannel, EventCursor, EventError, EventRead};

mod schedule;
pub use schedule::{
    ParallelSceneSystemAccess, ResourceAccessDenied, SceneAccessDenied, SceneSystemAccess,
    ScheduleError, SchedulePlan, ScopedSystemAccess, SystemAccess, SystemFailure, SystemSpec,
};

mod transaction;
pub use transaction::{MutationError, SceneMutation};

mod collection_override;
mod commands;
pub use collection_override::{CollectionEdit, CollectionOverride};
pub use commands::{CommandCheckpointError, SceneCommand, SceneCommands, SceneCommandsCheckpoint};

mod table;
pub use table::{ComponentTable, TableBuildError};

mod associated;
pub use associated::AssociatedData;

mod clipboard;
pub use clipboard::{ClipboardPaste, SceneClipboard};

mod migration;
pub use migration::{DocumentMigrationChain, DocumentMigrationStep, SceneMigrationReport};

mod document;
pub use document::{
    ComponentRegistry, DocumentError, LoadedScene, ObjectId, SceneAllocationCheckpoint,
    SceneCheckpointView, SceneDocument, SceneObject,
};

mod behavior_checkpoint;
pub use behavior_checkpoint::{
    BehaviorCheckpoint, BehaviorCheckpointError, BehaviorCheckpointRegistry,
    BehaviorRestoreContext, BehaviorState,
};
mod behavior;
pub use behavior::{Behavior, BehaviorRunner, TriggerEvent, TriggerPhase};

mod prefab_document;
pub use prefab_document::{
    ExpandedScene, ObjectOverride, ParentOverride, PrefabInstance, PrefabLimits,
    PrefabSceneDocument, has_parent_override_cycle, instance_object_id, read_prefab_scene_file,
    read_prefab_scene_file_migrated, save_prefab_scene_file,
};

mod prefab;
pub use prefab::{Prefab, PrefabError, PrefabNode};

mod replication;
pub use replication::{
    PredictionClient, PredictionUpdate, SceneDeltaStreamError, SceneSnapshotDelta,
    SnapshotBaseline, SnapshotRollbackBuffer, SnapshotUpdate, TickSnapshot,
};

use glam::{DMat4, DVec3, Mat4, Quat, Vec3};
use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

/// Opaque runtime identity, deliberately distinct from durable document IDs.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct SceneId(u64);

/// Process-local observation token for scene writes, including transforms and names.
/// Compare for equality; it is not a persistent revision or content digest.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SceneChangeToken {
    scene: SceneId,
    revision: u64,
}

static NEXT_SCENE: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct NodeId {
    scene: u64,
    slot: usize,
    generation: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}
impl Default for Transform {
    fn default() -> Self {
        Self {
            translation: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }
}
impl Transform {
    /// # Errors
    /// Rejects non-finite values and non-unit rotations.
    pub fn matrix(self) -> Result<Mat4, SceneGraphError> {
        if !self.translation.is_finite()
            || !self.scale.is_finite()
            || !self.rotation.is_finite()
            || (self.rotation.length_squared() - 1.0).abs() > 1e-4
        {
            return Err(SceneGraphError::InvalidTransform);
        }
        let matrix =
            Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.translation);
        if matrix.is_finite() {
            Ok(matrix)
        } else {
            Err(SceneGraphError::InvalidTransform)
        }
    }

    /// Cheap sufficient condition for [`Self::matrix`] to succeed, so batch validation
    /// can skip building matrices it would only discard.
    fn matrix_is_guaranteed(self) -> bool {
        self.translation.is_finite()
            && self.scale.is_finite()
            && self.rotation.is_finite()
            && (self.rotation.length_squared() - 1.0).abs() <= 1e-4
            // Rotation entries are at most 2 in magnitude, so every scaled column
            // entry stays finite while the scale stays below half the float range.
            && self.scale.abs().max_element() <= f32::MAX / 4.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[error("scene graph error: {self:?}")]
pub enum SceneGraphError {
    InvalidNode,
    InvalidTransform,
    Cycle,
    Capacity,
    WorldOverflow,
}

/// Opaque change token. Compare for equality; it is not a durable document identity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ComponentRevision(u64);
static NEXT_COMPONENT_REVISION: AtomicU64 = AtomicU64::new(1);
fn next_component_revision() -> ComponentRevision {
    ComponentRevision(
        NEXT_COMPONENT_REVISION
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
                value.checked_add(1)
            })
            .expect("component revision space exhausted"),
    )
}
struct Component(Box<dyn Any + Send + Sync>, ComponentRevision);
impl std::fmt::Debug for Component {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Component").finish_non_exhaustive()
    }
}

#[derive(Debug)]
struct Node {
    local: Transform,
    /// Whether `SceneGraph::local_matrices` holds this node's current matrix.
    /// Single edits leave the cache stale and let the next subtree refresh rebuild it.
    local_matrix_cached: bool,
    precise_translation: Option<DVec3>,
    name: String,
    active: bool,
    world: Result<Mat4, SceneGraphError>,
    effective_active: bool,
    parent: Option<NodeId>,
    children: Vec<NodeId>,
    components: ComponentMap,
}

/// Per-node component storage keyed by `TypeId`.
///
/// `TypeId` values are already well-distributed hashes, so the deterministic
/// multiply/xor fold in [`FastHasher`] replaces the randomized `SipHash` default
/// that dominated every component lookup on the fixed-tick paths.
pub(crate) type ComponentMap = HashMap<TypeId, Component, FastHashBuilder>;
pub(crate) use voxy_core::FastHashBuilder;

#[derive(Debug)]
struct Slot {
    generation: u64,
    node: Option<Node>,
}

#[derive(Debug)]
pub struct SceneGraph {
    id: u64,
    slots: Vec<Slot>,
    /// Validated local matrices indexed by slot. Kept out of `Node` so node-walking
    /// paths keep their cache footprint while subtree refreshes read matrices densely.
    local_matrices: Vec<Mat4>,
    /// DFS preorder of live slots, each slot's position in it and its subtree size,
    /// so every subtree is one contiguous range a refresh can walk in a linear pass.
    order: Vec<u32>,
    order_pos: Vec<u32>,
    subtree_size: Vec<u32>,
    order_valid: bool,
    /// Reused traversal stack for subtree refreshes, so a refresh allocates nothing.
    refresh_stack: Vec<NodeId>,
    /// Reused dense-batch dedup scratch, kept all-clear between batches.
    batch_values: Vec<Option<Transform>>,
    /// Reused dense-batch dirty flags, kept all-clear between batches.
    batch_dirty: Vec<bool>,
    component_slots: HashMap<TypeId, Vec<usize>, FastHashBuilder>,
    free: Vec<usize>,
    capacity: usize,
    count: usize,
    /// Bumped by every mutation that can change descriptors or hierarchy (spawn,
    /// reparent, removal, activity, component insert/mutate/remove); transform
    /// and name edits do not bump it.
    structure_revision: u64,
    change_revision: u64,
}
impl SceneGraph {
    /// Checks only the opaque scene domain, including invalid retired/history handles.
    /// This is not a liveness or access check: use local/component lookups for gameplay.
    #[must_use]
    pub fn owns_handle(&self, handle: NodeId) -> bool {
        handle.scene == self.id || self.is_history_handle(handle)
    }
    pub(crate) fn is_history_handle(&self, handle: NodeId) -> bool {
        handle.scene == 0 && handle.generation == self.id
    }
    pub(crate) fn history_handle(&self, index: usize) -> NodeId {
        // Scene zero is never issued by the live allocator. Generation carries
        // the owning scene domain; slot is only a unique history ordinal.
        NodeId {
            scene: 0,
            slot: index,
            generation: self.id,
        }
    }

    /// Counter that changes whenever hierarchy, activity or components change, so
    /// per-tick validators can skip structural re-scans while it is unchanged.
    #[must_use]
    pub const fn structure_revision(&self) -> u64 {
        self.structure_revision
    }

    /// Conservatively tracks scene mutation APIs and mutable component access.
    /// Interior mutation through shared component references is not tracked;
    /// publish such changes through `component_mut`.
    #[must_use]
    pub const fn change_token(&self) -> SceneChangeToken {
        SceneChangeToken {
            scene: SceneId(self.id),
            revision: self.change_revision,
        }
    }

    fn bump_change(&mut self) {
        self.change_revision = self
            .change_revision
            .checked_add(1)
            .expect("scene change revision space exhausted");
    }

    fn bump_structure(&mut self) {
        self.bump_change();
        self.structure_revision = self.structure_revision.wrapping_add(1);
        self.order_valid = false;
    }

    /// Explicit bound prevents unrestricted object growth.
    ///
    /// # Panics
    /// Panics if the process exhausts the u64 scene identifier space.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        let id = NEXT_SCENE
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .expect("scene identifier space exhausted");
        Self {
            id,
            slots: Vec::new(),
            local_matrices: Vec::new(),
            order: Vec::new(),
            order_pos: Vec::new(),
            subtree_size: Vec::new(),
            order_valid: false,
            refresh_stack: Vec::new(),
            batch_values: Vec::new(),
            batch_dirty: Vec::new(),
            component_slots: HashMap::default(),
            free: Vec::new(),
            capacity,
            count: 0,
            structure_revision: 0,
            change_revision: 0,
        }
    }

    #[inline]
    pub(crate) fn index_component_slot(&mut self, type_id: TypeId, slot: usize) {
        let slots = self.component_slots.entry(type_id).or_default();
        if let Err(pos) = slots.binary_search(&slot) {
            slots.insert(pos, slot);
        }
    }

    #[inline]
    pub(crate) fn unindex_component_slot(&mut self, type_id: TypeId, slot: usize) {
        if let Some(slots) = self.component_slots.get_mut(&type_id)
            && let Ok(pos) = slots.binary_search(&slot)
        {
            slots.remove(pos);
        }
    }

    pub(crate) fn rebuild_component_slots(&mut self) {
        for vec in self.component_slots.values_mut() {
            vec.clear();
        }
        for (slot_idx, entry) in self.slots.iter().enumerate() {
            if let Some(node) = &entry.node {
                for &type_id in node.components.keys() {
                    self.component_slots
                        .entry(type_id)
                        .or_default()
                        .push(slot_idx);
                }
            }
        }
    }

    fn node(&self, id: NodeId) -> Result<&Node, SceneGraphError> {
        if id.scene != self.id {
            return Err(SceneGraphError::InvalidNode);
        }
        self.slots
            .get(id.slot)
            .filter(|slot| slot.generation == id.generation)
            .and_then(|slot| slot.node.as_ref())
            .ok_or(SceneGraphError::InvalidNode)
    }
    fn node_mut(&mut self, id: NodeId) -> Result<&mut Node, SceneGraphError> {
        if id.scene != self.id {
            return Err(SceneGraphError::InvalidNode);
        }
        self.slots
            .get_mut(id.slot)
            .filter(|slot| slot.generation == id.generation)
            .and_then(|slot| slot.node.as_mut())
            .ok_or(SceneGraphError::InvalidNode)
    }

    #[must_use]
    pub const fn len(&self) -> usize {
        self.count
    }
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }

    #[must_use]
    pub const fn identity(&self) -> SceneId {
        SceneId(self.id)
    }

    /// # Errors
    /// Rejects invalid parents/transforms and exceeding the configured capacity.
    pub fn spawn(
        &mut self,
        parent: Option<NodeId>,
        local: Transform,
    ) -> Result<NodeId, SceneGraphError> {
        let local_matrix = local.matrix()?;
        if let Some(parent) = parent {
            self.node(parent)?;
        }
        if self.count >= self.capacity {
            return Err(SceneGraphError::Capacity);
        }
        let slot = if let Some(slot) = self.free.pop() {
            slot
        } else {
            self.slots.push(Slot {
                generation: 0,
                node: None,
            });
            self.local_matrices.push(Mat4::IDENTITY);
            self.slots.len() - 1
        };
        self.local_matrices[slot] = local_matrix;
        let id = NodeId {
            scene: self.id,
            slot,
            generation: self.slots[slot].generation,
        };
        let (world, effective_active) = if let Some(parent) = parent {
            let parent = self.node(parent)?;
            (
                parent
                    .world
                    .and_then(|matrix| checked_world(matrix * local_matrix)),
                parent.effective_active,
            )
        } else {
            (Ok(local_matrix), true)
        };
        self.slots[slot].node = Some(Node {
            local,
            local_matrix_cached: true,
            precise_translation: None,
            name: String::new(),
            active: true,
            world,
            effective_active,
            parent,
            children: Vec::new(),
            components: ComponentMap::default(),
        });
        if let Some(parent) = parent {
            self.node_mut(parent)?.children.push(id);
        }
        self.count += 1;
        self.bump_structure();
        Ok(id)
    }

    /// # Errors
    /// Rejects stale or foreign handles.
    pub fn name(&self, id: NodeId) -> Result<&str, SceneGraphError> {
        Ok(&self.node(id)?.name)
    }

    /// Names are labels and need not be unique.
    /// # Errors
    /// Rejects stale or foreign handles.
    pub fn set_name(&mut self, id: NodeId, name: impl Into<String>) -> Result<(), SceneGraphError> {
        self.node_mut(id)?.name = name.into();
        self.bump_change();
        Ok(())
    }

    /// Returns matching live nodes in slot order, including inactive nodes.
    pub fn find_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = NodeId> + 'a {
        self.nodes()
            .filter_map(move |(id, _, _)| (self.name(id).ok() == Some(name)).then_some(id))
    }

    /// # Errors
    /// Rejects stale or foreign handles.
    pub fn active_self(&self, id: NodeId) -> Result<bool, SceneGraphError> {
        Ok(self.node(id)?.active)
    }

    /// Changes local activity without overwriting descendants' local flags.
    /// # Errors
    /// Rejects stale or foreign handles.
    pub fn set_active(&mut self, id: NodeId, active: bool) -> Result<(), SceneGraphError> {
        if self.node(id)?.active != active {
            self.node_mut(id)?.active = active;
            self.refresh_subtree(id)?;
            self.bump_structure();
        }
        Ok(())
    }

    /// Effective activity requires the node and every ancestor to be active.
    /// # Errors
    /// Rejects stale or foreign handles.
    pub fn active_in_hierarchy(&self, id: NodeId) -> Result<bool, SceneGraphError> {
        Ok(self.node(id)?.effective_active)
    }

    /// Visits effectively active component owners in slot order.
    /// Inactive nodes retain their components and transforms.
    pub fn active_components<T: Any + Send + Sync>(
        &self,
    ) -> impl Iterator<Item = (NodeId, &T)> + '_ {
        self.slot_components::<T>()
            .filter(|(_, node, _)| node.effective_active)
            .map(|(id, _, value)| (id, value))
    }

    /// Live nodes holding `T`, in slot order, without re-validating each handle.
    fn slot_components<T: Any + Send + Sync>(
        &self,
    ) -> impl Iterator<Item = (NodeId, &Node, &T)> + '_ {
        let key = TypeId::of::<T>();
        let indexed = self
            .component_slots
            .get(&key)
            .map_or(&[][..], Vec::as_slice);
        indexed.iter().filter_map(move |&slot| {
            let entry = self.slots.get(slot)?;
            let node = entry.node.as_ref()?;
            let value = node.components.get(&key)?.0.downcast_ref::<T>()?;
            Some((
                NodeId {
                    scene: self.id,
                    slot,
                    generation: entry.generation,
                },
                node,
                value,
            ))
        })
    }

    /// Visits effectively active owners containing both required component types.
    /// References are borrowed from the current graph, so replacement/removal cannot
    /// invalidate an outstanding iterator. Slot order is stable; no membership cache
    /// or associated-data allocation is introduced.
    pub fn active_components_with<A: Any + Send + Sync, B: Any + Send + Sync>(
        &self,
    ) -> impl Iterator<Item = (NodeId, &A, &B)> + '_ {
        self.active_components_with_revisions::<A, B>()
            .map(|(owner, first, _, second, _)| (owner, first, second))
    }

    /// Active nodes holding both `A` and `B`, with each component's revision, in slot
    /// order. Iterates the smaller per-`TypeId` dense slot index in ascending slot order,
    /// resolving both components from the same node in $O(\min(|A|, |B|))$.
    pub fn active_components_with_revisions<A: Any + Send + Sync, B: Any + Send + Sync>(
        &self,
    ) -> impl Iterator<Item = (NodeId, &A, ComponentRevision, &B, ComponentRevision)> + '_ {
        let first_key = TypeId::of::<A>();
        let second_key = TypeId::of::<B>();
        let first_slots = self
            .component_slots
            .get(&first_key)
            .map_or(&[][..], Vec::as_slice);
        let second_slots = self
            .component_slots
            .get(&second_key)
            .map_or(&[][..], Vec::as_slice);
        let candidate_slots = if first_slots.len() <= second_slots.len() {
            first_slots
        } else {
            second_slots
        };
        candidate_slots.iter().filter_map(move |&slot| {
            let entry = self.slots.get(slot)?;
            let node = entry.node.as_ref()?;
            if !node.effective_active {
                return None;
            }
            let first = node.components.get(&first_key)?;
            let first_value = first.0.downcast_ref::<A>()?;
            let second = node.components.get(&second_key)?;
            let second_value = second.0.downcast_ref::<B>()?;
            Some((
                NodeId {
                    scene: self.id,
                    slot,
                    generation: entry.generation,
                },
                first_value,
                first.1,
                second_value,
                second.1,
            ))
        })
    }

    /// Revisions of `A` and `B` on one node, validating the handle once.
    /// # Errors
    /// Rejects stale or foreign handles; a missing component yields `None`.
    pub fn component_revisions<A: Any + Send + Sync, B: Any + Send + Sync>(
        &self,
        id: NodeId,
    ) -> Result<(Option<ComponentRevision>, Option<ComponentRevision>), SceneGraphError> {
        let components = &self.node(id)?.components;
        Ok((
            components.get(&TypeId::of::<A>()).map(|value| value.1),
            components.get(&TypeId::of::<B>()).map(|value| value.1),
        ))
    }

    /// Attaches one value per Rust type; replacing a component returns its old value.
    /// Components are owned by the node and dropped when its subtree is removed.
    /// # Panics
    /// Panics if the process exhausts the u64 component revision space.
    /// # Errors
    /// Rejects stale or foreign handles before attaching the value.
    pub fn insert_component<T: Any + Send + Sync>(
        &mut self,
        id: NodeId,
        value: T,
    ) -> Result<Option<T>, SceneGraphError> {
        let type_id = TypeId::of::<T>();
        let old = self.node_mut(id)?.components.insert(
            type_id,
            Component(Box::new(value), next_component_revision()),
        );
        if old.is_none() {
            self.index_component_slot(type_id, id.slot);
        }
        self.bump_structure();
        Ok(old
            .and_then(|value| value.0.downcast::<T>().ok())
            .map(|value| *value))
    }

    /// # Errors
    /// Rejects stale or foreign handles; a missing component returns `None`.
    pub fn component<T: Any + Send + Sync>(
        &self,
        id: NodeId,
    ) -> Result<Option<&T>, SceneGraphError> {
        Ok(self
            .node(id)?
            .components
            .get(&TypeId::of::<T>())
            .and_then(|value| value.0.downcast_ref()))
    }

    /// Reads a component's current change token without changing it.
    /// Interior mutation through shared references is not tracked; callers must
    /// request mutable access when publishing changes to such components.
    /// # Errors
    /// Rejects stale or foreign owners; absent components return None.
    pub fn component_revision<T: Any + Send + Sync>(
        &self,
        id: NodeId,
    ) -> Result<Option<ComponentRevision>, SceneGraphError> {
        Ok(self
            .node(id)?
            .components
            .get(&TypeId::of::<T>())
            .map(|value| value.1))
    }

    /// Obtaining mutable access conservatively changes the component and change
    /// revisions without invalidating hierarchy/archetype `structure_revision`.
    /// Missing components do not consume a revision.
    /// # Panics
    /// Panics if the process exhausts the u64 component revision space.
    /// # Errors
    /// Rejects stale or foreign handles; a missing component returns `None`.
    pub fn component_mut<T: Any + Send + Sync>(
        &mut self,
        id: NodeId,
    ) -> Result<Option<&mut T>, SceneGraphError> {
        if !self.node(id)?.components.contains_key(&TypeId::of::<T>()) {
            return Ok(None);
        }
        self.bump_change();
        let value = self
            .node_mut(id)?
            .components
            .get_mut(&TypeId::of::<T>())
            .expect("component verified present");
        value.1 = next_component_revision();
        Ok(value.0.downcast_mut())
    }

    /// Detaches and returns a component without deleting the node.
    /// # Errors
    /// Rejects stale or foreign handles; a missing component returns `None`.
    pub fn remove_component<T: Any + Send + Sync>(
        &mut self,
        id: NodeId,
    ) -> Result<Option<T>, SceneGraphError> {
        let type_id = TypeId::of::<T>();
        let removed = self.node_mut(id)?.components.remove(&type_id);
        if removed.is_some() {
            self.unindex_component_slot(type_id, id.slot);
            self.bump_structure();
        }
        Ok(removed
            .and_then(|value| value.0.downcast::<T>().ok())
            .map(|value| *value))
    }

    /// Visits nodes with a component in stable slot order.
    pub fn components<T: Any + Send + Sync>(&self) -> impl Iterator<Item = (NodeId, &T)> + '_ {
        self.slot_components::<T>()
            .map(|(id, _, value)| (id, value))
    }

    /// Enumerates live nodes in slot order, with local transforms and parents.
    pub fn nodes(&self) -> impl Iterator<Item = (NodeId, Transform, Option<NodeId>)> + '_ {
        self.slots.iter().enumerate().filter_map(|(slot, entry)| {
            entry.node.as_ref().map(|node| {
                (
                    NodeId {
                        scene: self.id,
                        slot,
                        generation: entry.generation,
                    },
                    node.local,
                    node.parent,
                )
            })
        })
    }

    /// # Errors
    /// Rejects stale or foreign handles.
    pub fn local(&self, id: NodeId) -> Result<Transform, SceneGraphError> {
        Ok(self.node(id)?.local)
    }

    /// # Errors
    /// Rejects invalid handles and invalid transforms before mutation.
    pub fn set_local(&mut self, id: NodeId, local: Transform) -> Result<(), SceneGraphError> {
        let matrix = local.matrix()?;
        let node = self.node_mut(id)?;
        if node.local == local && node.precise_translation.is_none() {
            return Ok(());
        }
        let leaf = node.children.is_empty();
        node.local = local;
        node.precise_translation = None;
        node.local_matrix_cached = false;
        self.bump_change();
        if leaf {
            return self.refresh_node(id, Some(matrix));
        }
        self.refresh_subtree_with(id, Some(matrix))
    }

    /// Applies a transform batch with last-write-wins duplicates. Refreshes each
    /// affected subtree once, collapsing overlapping ancestor/descendant edits.
    /// # Errors
    /// Validates every handle/value before mutation; invalid input leaves the graph unchanged.
    pub fn set_locals(&mut self, edits: &[(NodeId, Transform)]) -> Result<(), SceneGraphError> {
        if edits.is_empty() {
            return Ok(());
        }
        // A single edit cannot overlap another dirty subtree. Avoid scene-sized
        // scratch allocation and ancestor scanning for this common editor path.
        if let [(id, local)] = edits {
            return self.set_local(*id, *local);
        }
        for &(id, local) in edits {
            self.node(id)?;
            if !local.matrix_is_guaranteed() {
                local.matrix()?;
            }
        }
        // Sparse batches (the editor's per-tick case) avoid scene-sized scratch
        // vectors: edits are ordered by slot (stable, so the last write to a slot still
        // wins) and dirty ancestry is tested by binary search. Dense batches keep the
        // linear scratch path, which is cheaper once most slots are edited anyway.
        self.bump_change();
        let roots = if edits.len().saturating_mul(8) < self.slots.len() {
            self.dirty_roots_sparse(edits)?
        } else {
            self.dirty_roots_dense(edits)?
        };
        for root in roots {
            self.refresh_subtree(root)?;
        }
        Ok(())
    }

    /// Applies a sparse batch and returns the dirty subtree roots in edit order.
    fn dirty_roots_sparse(
        &mut self,
        edits: &[(NodeId, Transform)],
    ) -> Result<Vec<NodeId>, SceneGraphError> {
        let mut ordered: Vec<(usize, usize)> = edits
            .iter()
            .enumerate()
            .map(|(index, (id, _))| (id.slot, index))
            .collect();
        ordered.sort_by_key(|&(slot, _)| slot);
        let mut dirty_slots = Vec::with_capacity(ordered.len());
        let mut unique = Vec::with_capacity(ordered.len());
        let mut position = 0;
        while position < ordered.len() {
            let slot = ordered[position].0;
            let mut last = position;
            while last + 1 < ordered.len() && ordered[last + 1].0 == slot {
                last += 1;
            }
            let (id, local) = edits[ordered[last].1];
            position = last + 1;
            if self.node(id)?.local != local || self.node(id)?.precise_translation.is_some() {
                let node = self.node_mut(id)?;
                node.local = local;
                node.precise_translation = None;
                node.local_matrix_cached = true;
                self.local_matrices[slot] = local.matrix()?;
                dirty_slots.push(slot);
                unique.push(id);
            }
        }
        let mut roots = Vec::new();
        for id in unique {
            let mut ancestor = self.node(id)?.parent;
            let mut covered = false;
            while let Some(parent) = ancestor {
                if dirty_slots.binary_search(&parent.slot).is_ok() {
                    covered = true;
                    break;
                }
                ancestor = self.node(parent)?.parent;
            }
            if !covered {
                roots.push(id);
            }
        }
        Ok(roots)
    }

    /// Applies a dense batch with slot-indexed scratch and returns the dirty roots.
    fn dirty_roots_dense(
        &mut self,
        edits: &[(NodeId, Transform)],
    ) -> Result<Vec<NodeId>, SceneGraphError> {
        // Both scratch arrays stay all-clear between calls, so a batch only pays for
        // the slots it touches instead of allocating and resetting scene-sized buffers.
        let mut values = std::mem::take(&mut self.batch_values);
        if values.len() < self.slots.len() {
            values.resize(self.slots.len(), None);
        }
        let mut unique = Vec::with_capacity(edits.len());
        for &(id, local) in edits {
            if values[id.slot].is_none() {
                unique.push(id);
            }
            values[id.slot] = Some(local);
        }
        let mut dirty = std::mem::take(&mut self.batch_dirty);
        if dirty.len() < self.slots.len() {
            dirty.resize(self.slots.len(), false);
        }
        for &id in &unique {
            if let Some(local) = values[id.slot]
                && (self.node(id)?.local != local || self.node(id)?.precise_translation.is_some())
            {
                let node = self.node_mut(id)?;
                node.local = local;
                node.precise_translation = None;
                node.local_matrix_cached = true;
                self.local_matrices[id.slot] = local.matrix()?;
                dirty[id.slot] = true;
            }
        }
        let mut roots = Vec::new();
        for &id in &unique {
            if !dirty[id.slot] {
                continue;
            }
            let mut ancestor = self.node(id)?.parent;
            let mut covered = false;
            while let Some(parent) = ancestor {
                if dirty[parent.slot] {
                    covered = true;
                    break;
                }
                ancestor = self.node(parent)?.parent;
            }
            if !covered {
                roots.push(id);
            }
        }
        for &id in &unique {
            values[id.slot] = None;
            dirty[id.slot] = false;
        }
        self.batch_values = values;
        self.batch_dirty = dirty;
        Ok(roots)
    }

    /// Returns the immediate parent of a live scene node.
    /// # Errors
    /// Rejects stale or foreign handles.
    pub fn parent(&self, id: NodeId) -> Result<Option<NodeId>, SceneGraphError> {
        Ok(self.node(id)?.parent)
    }

    /// Changes parent while preserving the local transform.
    /// # Errors
    /// Rejects stale/foreign handles and cycles without changing the hierarchy.
    pub fn reparent(&mut self, id: NodeId, parent: Option<NodeId>) -> Result<(), SceneGraphError> {
        let old_parent = self.node(id)?.parent;
        let mut ancestor = parent;
        while let Some(current) = ancestor {
            if current == id {
                return Err(SceneGraphError::Cycle);
            }
            ancestor = self.node(current)?.parent;
        }
        if old_parent == parent {
            return Ok(());
        }
        if let Some(old) = old_parent {
            self.node_mut(old)?.children.retain(|&child| child != id);
        }
        if let Some(new) = parent {
            self.node_mut(new)?.children.push(id);
        }
        self.node_mut(id)?.parent = parent;
        self.refresh_subtree(id)?;
        self.bump_structure();
        Ok(())
    }

    /// # Errors
    /// Rejects stale/foreign handles and floating-point overflow in composed transforms.
    pub fn world_matrix(&self, id: NodeId) -> Result<Mat4, SceneGraphError> {
        self.node(id)?.world
    }

    /// Stores a double-precision local translation alongside the existing scene transform.
    /// Subsequent ordinary local transform edits replace that translation.
    pub fn set_precise_translation(
        &mut self,
        id: NodeId,
        translation: DVec3,
    ) -> Result<(), SceneGraphError> {
        self.set_locals_with_precise_translations(&[(id, self.local(id)?, Some(translation))])
    }

    /// Publishes transforms and their optional precise local translations as a batch.
    /// Repeated handles use the final edit.
    pub fn set_locals_with_precise_translations(
        &mut self,
        edits: &[(NodeId, Transform, Option<DVec3>)],
    ) -> Result<(), SceneGraphError> {
        let locals = edits
            .iter()
            .map(|&(id, mut local, translation)| {
                if let Some(translation) = translation {
                    local.translation = translation.as_vec3();
                }
                (id, local)
            })
            .collect::<Vec<_>>();
        self.set_locals(&locals)?;
        for &(id, _, translation) in edits {
            self.node_mut(id)?.precise_translation = translation;
        }
        Ok(())
    }

    pub fn precise_translation_bits(
        &self,
        id: NodeId,
    ) -> Result<Option<[u64; 3]>, SceneGraphError> {
        Ok(self
            .node(id)?
            .precise_translation
            .map(|value| value.to_array().map(f64::to_bits)))
    }

    /// Returns the stored local translation, retaining any double-precision position.
    pub fn local_translation_f64(&self, id: NodeId) -> Result<DVec3, SceneGraphError> {
        let node = self.node(id)?;
        Ok(node
            .precise_translation
            .unwrap_or_else(|| node.local.translation.as_dvec3()))
    }

    /// Composes the hierarchy using the precise translations where present.
    pub fn precise_world_matrix(&self, id: NodeId) -> Result<DMat4, SceneGraphError> {
        let mut world = DMat4::IDENTITY;
        let mut current = Some(id);
        while let Some(id) = current {
            let node = self.node(id)?;
            let mut local = node.local.matrix()?.as_dmat4();
            local.w_axis = node
                .precise_translation
                .unwrap_or_else(|| node.local.translation.as_dvec3())
                .extend(1.);
            world = local * world;
            current = node.parent;
        }
        if world.is_finite() {
            Ok(world)
        } else {
            Err(SceneGraphError::WorldOverflow)
        }
    }

    // Eager propagation preserves constant-time queries for every consumer.
    // Iterative traversal supports deep hierarchies without stack recursion.
    fn refresh_subtree(&mut self, root: NodeId) -> Result<(), SceneGraphError> {
        self.refresh_subtree_with(root, None)
    }

    /// Recomputes world matrices and effective activity below `root`; `root_matrix`
    /// is the root's already validated local matrix when the caller has it.
    fn refresh_subtree_with(
        &mut self,
        root: NodeId,
        root_matrix: Option<Mat4>,
    ) -> Result<(), SceneGraphError> {
        // Leaves, the common case for per-behavior edits, need no traversal stack.
        if self.node(root)?.children.is_empty() {
            return self.refresh_node(root, root_matrix);
        }
        if !self.order_valid && self.wants_dense_order(root.slot) {
            self.rebuild_order();
        }
        if self.order_valid {
            return self.refresh_range(root, root_matrix);
        }
        // Traversal handles come from this graph's own child lists, so the loop
        // indexes slots directly instead of re-validating every handle.
        let mut pending = std::mem::take(&mut self.refresh_stack);
        pending.clear();
        pending.push(root);
        let mut root_matrix = root_matrix;
        while let Some(id) = pending.pop() {
            let (cached, active, parent) = {
                let node = self.slots[id.slot]
                    .node
                    .as_ref()
                    .expect("hierarchy contains live children");
                (node.local_matrix_cached, node.active, node.parent)
            };
            let local = match root_matrix.take() {
                Some(matrix) if id == root => matrix,
                _ if cached => self.local_matrices[id.slot],
                _ => self.rebuild_local_matrix(id.slot),
            };
            let (world, effective_active) = if let Some(parent) = parent {
                let parent = self.slots[parent.slot]
                    .node
                    .as_ref()
                    .expect("hierarchy contains live parents");
                (
                    parent
                        .world
                        .and_then(|matrix| checked_world(matrix * local)),
                    active && parent.effective_active,
                )
            } else {
                (Ok(local), active)
            };
            let node = self.slots[id.slot]
                .node
                .as_mut()
                .expect("hierarchy contains live children");
            node.world = world;
            node.effective_active = effective_active;
            pending.extend_from_slice(&node.children);
        }
        self.refresh_stack = pending;
        Ok(())
    }

    /// The preorder range only pays for its rebuild when the refreshed subtree is large.
    fn wants_dense_order(&self, slot: usize) -> bool {
        const DENSE_ORDER_THRESHOLD: u32 = 1024;
        self.slots[slot]
            .node
            .as_ref()
            .is_some_and(|node| node.parent.is_none())
            || self.subtree_size.get(slot).copied().unwrap_or(0) >= DENSE_ORDER_THRESHOLD
    }

    /// Rebuilds the DFS preorder of live slots so every subtree is one contiguous range.
    fn rebuild_order(&mut self) {
        let mut order = std::mem::take(&mut self.order);
        order.clear();
        let mut stack: Vec<u32> = Vec::new();
        for slot in 0..self.slots.len() {
            let Some(node) = self.slots[slot].node.as_ref() else {
                continue;
            };
            if node.parent.is_some() {
                continue;
            }
            stack.push(slot as u32);
            while let Some(current) = stack.pop() {
                let current = current as usize;
                order.push(current as u32);
                let node = self.slots[current]
                    .node
                    .as_ref()
                    .expect("hierarchy contains live children");
                stack.extend(node.children.iter().map(|child| child.slot as u32));
            }
        }
        self.order_pos.clear();
        self.order_pos.resize(self.slots.len(), 0);
        self.subtree_size.clear();
        self.subtree_size.resize(self.slots.len(), 0);
        for (position, &slot) in order.iter().enumerate() {
            self.order_pos[slot as usize] = position as u32;
        }
        // Children always follow their parent, so a reverse pass finalizes sizes first.
        for &slot in order.iter().rev() {
            let slot = slot as usize;
            self.subtree_size[slot] += 1;
            let parent = self.slots[slot]
                .node
                .as_ref()
                .and_then(|node| node.parent);
            if let Some(parent) = parent {
                self.subtree_size[parent.slot] += self.subtree_size[slot];
            }
        }
        self.order = order;
        self.order_valid = true;
    }

    /// Recomputes one contiguous preorder range, so a subtree costs a single linear
    /// pass with no traversal stack and no child-list copies.
    fn refresh_range(
        &mut self,
        root: NodeId,
        root_matrix: Option<Mat4>,
    ) -> Result<(), SceneGraphError> {
        let start = self.order_pos[root.slot] as usize;
        let end = start + self.subtree_size[root.slot] as usize;
        let mut root_matrix = root_matrix;
        for position in start..end {
            let slot = self.order[position] as usize;
            let (cached, active, parent) = {
                let node = self.slots[slot]
                    .node
                    .as_ref()
                    .expect("hierarchy contains live children");
                (node.local_matrix_cached, node.active, node.parent)
            };
            let local = match root_matrix.take() {
                Some(matrix) => matrix,
                None if cached => self.local_matrices[slot],
                None => self.rebuild_local_matrix(slot),
            };
            let (world, effective_active) = if let Some(parent) = parent {
                let parent = self.slots[parent.slot]
                    .node
                    .as_ref()
                    .expect("hierarchy contains live parents");
                (
                    parent
                        .world
                        .and_then(|matrix| checked_world(matrix * local)),
                    active && parent.effective_active,
                )
            } else {
                (Ok(local), active)
            };
            let node = self.slots[slot]
                .node
                .as_mut()
                .expect("hierarchy contains live children");
            node.world = world;
            node.effective_active = effective_active;
        }
        Ok(())
    }

    /// Recomputes one childless node's world matrix and effective activity.
    /// `id` must already be validated by the caller.
    fn refresh_node(&mut self, id: NodeId, matrix: Option<Mat4>) -> Result<(), SceneGraphError> {
        let local = match matrix {
            Some(matrix) => matrix,
            None => self.cached_local_matrix(id),
        };
        let node = self.slots[id.slot]
            .node
            .as_ref()
            .expect("caller validated the refreshed node");
        let active = node.active;
        let (world, effective_active) = if let Some(parent) = node.parent {
            let parent = self.slots[parent.slot]
                .node
                .as_ref()
                .expect("hierarchy contains live parents");
            (
                parent
                    .world
                    .and_then(|matrix| checked_world(matrix * local)),
                active && parent.effective_active,
            )
        } else {
            (Ok(local), active)
        };
        let node = self.slots[id.slot]
            .node
            .as_mut()
            .expect("caller validated the refreshed node");
        node.world = world;
        node.effective_active = effective_active;
        Ok(())
    }

    /// Returns a node's validated local matrix, refilling the slot-indexed cache when
    /// a single edit left it stale. `id` must already be validated by the caller.
    fn cached_local_matrix(&mut self, id: NodeId) -> Mat4 {
        let node = self.slots[id.slot]
            .node
            .as_ref()
            .expect("caller validated the refreshed node");
        if node.local_matrix_cached {
            return self.local_matrices[id.slot];
        }
        self.rebuild_local_matrix(id.slot)
    }

    /// Rebuilds a slot-indexed local matrix that a single edit left stale.
    /// The slot must already be validated by the caller.
    #[cold]
    #[inline(never)]
    fn rebuild_local_matrix(&mut self, slot: usize) -> Mat4 {
        let node = self.slots[slot]
            .node
            .as_ref()
            .expect("caller validated the refreshed node");
        let matrix = node
            .local
            .matrix()
            .expect("local transforms are validated on write");
        self.local_matrices[slot] = matrix;
        self.slots[slot]
            .node
            .as_mut()
            .expect("caller validated the refreshed node")
            .local_matrix_cached = true;
        matrix
    }

    /// Deletes the complete subtree and invalidates all its handles.
    ///
    /// # Panics
    /// Panics if internal hierarchy invariants are broken; the public mutation
    /// methods preserve these invariants.
    /// # Errors
    /// Rejects invalid handles before mutation.
    pub fn remove_subtree(&mut self, root: NodeId) -> Result<usize, SceneGraphError> {
        let parent = self.node(root)?.parent;
        if let Some(parent) = parent {
            self.node_mut(parent)?.children.retain(|&id| id != root);
        }
        let mut pending = vec![root];
        let mut removed = 0;
        let mut removed_by_type: HashMap<TypeId, Vec<usize>, FastHashBuilder> = HashMap::default();
        while let Some(id) = pending.pop() {
            let slot = &mut self.slots[id.slot];
            let node = slot
                .node
                .take()
                .expect("validated hierarchy contains live children");
            // Exhausted generations retire the slot permanently.
            if let Some(generation) = slot.generation.checked_add(1) {
                slot.generation = generation;
                self.free.push(id.slot);
            }
            for &type_id in node.components.keys() {
                removed_by_type.entry(type_id).or_default().push(id.slot);
            }
            pending.extend(node.children);
            removed += 1;
        }
        for (type_id, mut dead_slots) in removed_by_type {
            if dead_slots.len() == 1 {
                self.unindex_component_slot(type_id, dead_slots[0]);
            } else if let Some(indexed) = self.component_slots.get_mut(&type_id) {
                dead_slots.sort_unstable();
                indexed.retain(|slot| dead_slots.binary_search(slot).is_err());
            }
        }
        self.count -= removed;
        self.bump_structure();
        Ok(removed)
    }
}

fn checked_world(matrix: Mat4) -> Result<Mat4, SceneGraphError> {
    // One mask reduction instead of four short-circuited column checks.
    let finite = (matrix.x_axis.is_finite_mask()
        & matrix.y_axis.is_finite_mask()
        & matrix.z_axis.is_finite_mask()
        & matrix.w_axis.is_finite_mask())
    .all();
    if finite {
        Ok(matrix)
    } else {
        Err(SceneGraphError::WorldOverflow)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn position(x: f32) -> Transform {
        Transform {
            translation: Vec3::new(x, 0.0, 0.0),
            ..Default::default()
        }
    }

    #[test]
    fn precise_translation_batch_preserves_subtree_and_rejects_invalid_edits() {
        let mut graph = SceneGraph::new(2);
        let root = graph.spawn(None, Transform::default()).unwrap();
        let child = graph.spawn(Some(root), Transform::default()).unwrap();
        let translation = DVec3::new(0., -260.1952625000003, 0.);
        graph.set_precise_translation(root, translation).unwrap();
        assert_eq!(
            graph.precise_world_matrix(child).unwrap().w_axis.truncate(),
            translation
        );

        let edits = [
            (root, Transform::default(), Some(DVec3::ZERO)),
            (child, Transform::default(), Some(DVec3::splat(f64::NAN))),
        ];
        assert!(graph.set_locals_with_precise_translations(&edits).is_err());
        assert_eq!(
            graph.precise_world_matrix(root).unwrap().w_axis.truncate(),
            translation
        );

        let rounded = graph.local(root).unwrap();
        graph
            .set_locals(&[(root, rounded), (child, Transform::default())])
            .unwrap();
        assert_eq!(
            graph.precise_world_matrix(child).unwrap().w_axis.truncate(),
            rounded.translation.as_dvec3()
        );
    }

    #[test]
    fn parent_motion_propagates_and_reparent_is_local() {
        let mut graph = SceneGraph::new(4);
        let a = graph
            .spawn(
                None,
                Transform {
                    scale: Vec3::splat(2.0),
                    ..position(3.0)
                },
            )
            .unwrap();
        let b = graph.spawn(Some(a), position(4.0)).unwrap();
        assert!(
            (graph
                .world_matrix(b)
                .unwrap()
                .transform_point3(Vec3::ZERO)
                .x
                - 11.0)
                .abs()
                < 1e-5
        );
        graph.set_local(a, position(9.0)).unwrap();
        assert!(
            (graph
                .world_matrix(b)
                .unwrap()
                .transform_point3(Vec3::ZERO)
                .x
                - 13.0)
                .abs()
                < 1e-5
        );
        graph.reparent(b, None).unwrap();
        assert!(
            (graph
                .world_matrix(b)
                .unwrap()
                .transform_point3(Vec3::ZERO)
                .x
                - 4.0)
                .abs()
                < 1e-5
        );
    }

    #[test]
    fn cycles_foreign_and_stale_handles_cannot_mutate() {
        let mut graph = SceneGraph::new(3);
        let root = graph.spawn(None, position(1.0)).unwrap();
        let child = graph.spawn(Some(root), position(2.0)).unwrap();
        let before = graph.world_matrix(child).unwrap();
        assert_eq!(
            graph.reparent(root, Some(child)),
            Err(SceneGraphError::Cycle)
        );
        assert_eq!(graph.world_matrix(child).unwrap(), before);
        let foreign = SceneGraph::new(1).spawn(None, position(0.0)).unwrap();
        assert_eq!(
            graph.reparent(child, Some(foreign)),
            Err(SceneGraphError::InvalidNode)
        );
        assert_eq!(graph.remove_subtree(root).unwrap(), 2);
        let replacement = graph.spawn(None, position(0.0)).unwrap();
        assert_ne!(replacement, child);
        assert_eq!(
            graph.set_local(child, position(99.0)),
            Err(SceneGraphError::InvalidNode)
        );
        assert_eq!(graph.world_matrix(root), Err(SceneGraphError::InvalidNode));
    }

    #[test]
    fn invalid_transform_and_capacity_leave_scene_intact() {
        let mut graph = SceneGraph::new(1);
        let id = graph.spawn(None, position(1.0)).unwrap();
        assert_eq!(
            graph.spawn(None, position(2.0)),
            Err(SceneGraphError::Capacity)
        );
        assert_eq!(
            graph.set_local(id, position(f32::NAN)),
            Err(SceneGraphError::InvalidTransform)
        );
        assert_eq!(graph.len(), 1);
        assert!(graph.world_matrix(id).unwrap().is_finite());
    }
    #[test]
    fn deep_subtree_removal_is_iterative_and_reusable() {
        let mut graph = SceneGraph::new(8192);
        let root = graph.spawn(None, Transform::default()).unwrap();
        let mut tip = root;
        for _ in 1..8192 {
            tip = graph.spawn(Some(tip), Transform::default()).unwrap();
        }
        assert_eq!(graph.world_matrix(tip).unwrap(), Mat4::IDENTITY);
        assert_eq!(graph.nodes().count(), 8192);
        assert_eq!(graph.remove_subtree(root).unwrap(), 8192);
        assert!(graph.is_empty());
        assert_eq!(graph.nodes().count(), 0);
        let reused = graph.spawn(None, Transform::default()).unwrap();
        assert_ne!(tip, reused);
        assert_eq!(graph.world_matrix(tip), Err(SceneGraphError::InvalidNode));
    }

    #[test]
    fn composed_overflow_is_reported_without_changing_nodes() {
        let mut graph = SceneGraph::new(2);
        let root = graph
            .spawn(
                None,
                Transform {
                    scale: Vec3::splat(f32::MAX),
                    ..Default::default()
                },
            )
            .unwrap();
        let child = graph
            .spawn(
                Some(root),
                Transform {
                    scale: Vec3::splat(2.0),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(
            graph.world_matrix(child),
            Err(SceneGraphError::WorldOverflow)
        );
        assert_eq!(graph.len(), 2);
        graph.set_local(root, Transform::default()).unwrap();
        assert!(graph.world_matrix(child).unwrap().is_finite());
    }
}

#[cfg(test)]
mod component_tests {
    use super::*;
    #[test]
    fn gameplay_components_replace_query_mutate_and_detach() {
        let mut scene = SceneGraph::new(3);
        let player = scene.spawn(None, Transform::default()).unwrap();
        let other = scene.spawn(None, Transform::default()).unwrap();
        assert_eq!(scene.insert_component(player, 100_u32), Ok(None));
        assert_eq!(scene.insert_component(player, 80_u32), Ok(Some(100)));
        scene
            .insert_component(player, String::from("player"))
            .unwrap();
        scene.insert_component(other, 20_u32).unwrap();
        *scene.component_mut::<u32>(player).unwrap().unwrap() -= 10;
        assert_eq!(
            scene
                .components::<u32>()
                .map(|(_, hp)| *hp)
                .collect::<Vec<_>>(),
            vec![70, 20]
        );
        assert_eq!(scene.remove_component::<u32>(player), Ok(Some(70)));
        assert_eq!(scene.component::<u32>(player), Ok(None));
        assert_eq!(
            scene.component::<String>(player).unwrap().unwrap(),
            "player"
        );
    }
    #[test]
    fn subtree_drops_components_and_reused_handles_cannot_access_them() {
        struct Lifetime(std::sync::Arc<std::sync::atomic::AtomicUsize>);
        impl Drop for Lifetime {
            fn drop(&mut self) {
                self.0.fetch_add(1, Ordering::Relaxed);
            }
        }
        let dropped = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let mut scene = SceneGraph::new(2);
        let root = scene.spawn(None, Transform::default()).unwrap();
        let child = scene.spawn(Some(root), Transform::default()).unwrap();
        for id in [root, child] {
            scene
                .insert_component(id, Lifetime(dropped.clone()))
                .unwrap();
        }
        let foreign = SceneGraph::new(1)
            .spawn(None, Transform::default())
            .unwrap();
        assert_eq!(
            scene.insert_component(foreign, 5_u32),
            Err(SceneGraphError::InvalidNode)
        );
        scene.remove_subtree(root).unwrap();
        assert_eq!(dropped.load(Ordering::Relaxed), 2);
        let replacement = scene.spawn(None, Transform::default()).unwrap();
        assert_eq!(
            scene.component::<u32>(child),
            Err(SceneGraphError::InvalidNode)
        );
        assert_eq!(scene.component::<u32>(replacement), Ok(None));
    }
}

#[cfg(test)]
mod activity_tests {
    use super::*;
    #[test]
    fn hierarchy_activity_preserves_child_state_and_changes_with_parenting() {
        let mut scene = SceneGraph::new(3);
        let root = scene.spawn(None, Transform::default()).unwrap();
        let child = scene.spawn(Some(root), Transform::default()).unwrap();
        let leaf = scene.spawn(Some(child), Transform::default()).unwrap();
        for id in [root, child, leaf] {
            scene.insert_component(id, 1_u32).unwrap();
        }
        scene.set_active(root, false).unwrap();
        assert_eq!(scene.active_components::<u32>().count(), 0);
        assert_eq!(scene.active_self(child), Ok(true));
        scene.set_active(child, false).unwrap();
        scene.set_active(root, true).unwrap();
        assert_eq!(scene.active_components::<u32>().count(), 1);
        scene.reparent(leaf, None).unwrap();
        assert_eq!(scene.active_in_hierarchy(leaf), Ok(true));
        assert_eq!(scene.components::<u32>().count(), 3);
        scene.remove_subtree(child).unwrap();
        assert_eq!(
            scene.set_active(child, true),
            Err(SceneGraphError::InvalidNode)
        );
    }
    #[test]
    fn names_are_nonunique_labels_and_reused_slots_have_clean_metadata() {
        let mut scene = SceneGraph::new(2);
        let a = scene.spawn(None, Transform::default()).unwrap();
        let b = scene.spawn(None, Transform::default()).unwrap();
        scene.set_name(a, "enemy").unwrap();
        scene.set_name(b, "enemy").unwrap();
        assert_eq!(scene.find_named("enemy").collect::<Vec<_>>(), vec![a, b]);
        scene.set_active(a, false).unwrap();
        scene.remove_subtree(a).unwrap();
        let replacement = scene.spawn(None, Transform::default()).unwrap();
        assert_eq!(scene.name(replacement), Ok(""));
        assert_eq!(scene.active_self(replacement), Ok(true));
        assert_eq!(scene.name(a), Err(SceneGraphError::InvalidNode));
        assert_eq!(scene.find_named("enemy").collect::<Vec<_>>(), vec![b]);
    }
}

#[cfg(test)]
mod cache_tests {
    use super::*;
    fn oracle(scene: &SceneGraph, id: NodeId) -> Mat4 {
        let mut ancestors = Vec::new();
        let mut current = Some(id);
        while let Some(id) = current {
            let node = scene.node(id).unwrap();
            ancestors.push(node.local.matrix().unwrap());
            current = node.parent;
        }
        ancestors
            .into_iter()
            .rev()
            .fold(Mat4::IDENTITY, |world, local| world * local)
    }
    #[test]
    fn cache_matches_full_recompute_after_edits_reparenting_and_reuse() {
        let mut scene = SceneGraph::new(128);
        let mut ids = Vec::new();
        for i in 0..128 {
            let parent = if i == 0 { None } else { Some(ids[(i - 1) / 2]) };
            ids.push(scene.spawn(parent, Transform::default()).unwrap());
        }
        for round in 0..80 {
            let id = ids[(round * 17) % ids.len()];
            scene
                .set_local(
                    id,
                    Transform {
                        translation: Vec3::new(0.125, 1.0, -0.5),
                        rotation: Quat::from_rotation_y(0.3),
                        scale: Vec3::splat(1.01),
                    },
                )
                .unwrap();
            scene.set_active(id, round % 3 != 0).unwrap();
            for (id, _, _) in scene.nodes() {
                assert!(
                    scene
                        .world_matrix(id)
                        .unwrap()
                        .abs_diff_eq(oracle(&scene, id), 1e-4)
                );
                let mut expected = true;
                let mut current = Some(id);
                while let Some(id) = current {
                    let node = scene.node(id).unwrap();
                    expected &= node.active;
                    current = node.parent;
                }
                assert_eq!(scene.active_in_hierarchy(id), Ok(expected));
            }
        }
        scene.reparent(ids[1], None).unwrap();
        assert!(
            scene
                .world_matrix(ids[127])
                .unwrap()
                .abs_diff_eq(oracle(&scene, ids[127]), 1e-4)
        );
        let leaf = ids[127];
        scene.remove_subtree(leaf).unwrap();
        let new = scene.spawn(None, Transform::default()).unwrap();
        assert_eq!(scene.world_matrix(leaf), Err(SceneGraphError::InvalidNode));
        assert_eq!(scene.world_matrix(new), Ok(Mat4::IDENTITY));
        assert_eq!(scene.active_in_hierarchy(new), Ok(true));
    }
    #[test]
    fn single_batch_edit_preserves_descendants_and_rejects_stale_handles() {
        let mut scene = SceneGraph::new(3);
        let root = scene.spawn(None, Transform::default()).unwrap();
        let child = scene.spawn(Some(root), Transform::default()).unwrap();
        let leaf = scene.spawn(Some(child), Transform::default()).unwrap();
        let moved = Transform {
            translation: Vec3::Y,
            ..Transform::default()
        };
        scene.set_locals(&[(child, moved)]).unwrap();
        assert_eq!(
            scene
                .world_matrix(leaf)
                .unwrap()
                .transform_point3(Vec3::ZERO),
            Vec3::Y
        );
        let before = scene.world_matrix(leaf).unwrap();
        let invalid = Transform {
            translation: Vec3::splat(f32::NAN),
            ..moved
        };
        assert!(scene.set_locals(&[(child, invalid)]).is_err());
        assert_eq!(scene.world_matrix(leaf).unwrap(), before);
        scene.remove_subtree(child).unwrap();
        assert_eq!(
            scene.set_locals(&[(child, moved)]),
            Err(SceneGraphError::InvalidNode)
        );
    }

    #[test]
    fn batch_edits_match_oracle_and_invalid_batch_is_atomic() {
        let mut scene = SceneGraph::new(3);
        let root = scene.spawn(None, Transform::default()).unwrap();
        let child = scene.spawn(Some(root), Transform::default()).unwrap();
        let leaf = scene.spawn(Some(child), Transform::default()).unwrap();
        let x = Transform {
            translation: Vec3::X,
            ..Transform::default()
        };
        let y = Transform {
            translation: Vec3::Y,
            ..Transform::default()
        };
        scene
            .set_locals(&[(child, x), (root, x), (child, y), (leaf, x)])
            .unwrap();
        assert!(
            scene
                .world_matrix(leaf)
                .unwrap()
                .abs_diff_eq(oracle(&scene, leaf), 1e-6)
        );
        assert!(
            scene
                .world_matrix(leaf)
                .unwrap()
                .transform_point3(Vec3::ZERO)
                .abs_diff_eq(Vec3::new(2.0, 1.0, 0.0), 1e-6)
        );
        let before = scene.world_matrix(leaf).unwrap();
        let bad = Transform {
            translation: Vec3::splat(f32::NAN),
            ..Transform::default()
        };
        assert!(scene.set_locals(&[(root, y), (child, bad)]).is_err());
        assert_eq!(scene.world_matrix(leaf).unwrap(), before);
    }
}

#[cfg(test)]
mod change_token_tests;
