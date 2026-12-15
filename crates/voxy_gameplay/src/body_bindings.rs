//! Keep fixed-tick bindings in sync with commands and behavior hooks. A scene
//! edit can switch just one collider while the other bodies are mid-flight.
use crate::{
    CompositeCollider3D, GameplayError, PhysicsJoint, RigidBody2D, RigidBody3D, RigidCapsule3D,
    RigidComposite3D, RigidSphere3D, StaticBody2D, StaticBody3D, StaticCapsule3D, StaticSphere3D,
    TriangleMesh3D,
};
use std::collections::{BTreeMap, VecDeque};
use voxy_scene::{
    ComponentRevision, NodeId, SceneChangeToken, SceneGraph, SceneGraphError, Transform,
};

type ReadRevision = fn(&SceneGraph, NodeId) -> Result<Option<ComponentRevision>, SceneGraphError>;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Pose {
    /// Dynamic bodies are roots, including roots with precise translations.
    Root(Transform, Option<[u64; 3]>),
    /// A static mesh or compound can move via an ancestor.
    Fixed(glam::DMat4),
    /// Joint anchors are already evaluated by the solver every tick.
    Joint,
}

impl Pose {
    fn root(scene: &SceneGraph, owner: NodeId) -> Result<Self, GameplayError> {
        Ok(Self::Root(
            scene.local(owner)?,
            scene.precise_translation_bits(owner)?,
        ))
    }

    fn current(self, scene: &SceneGraph, owner: NodeId) -> Result<Self, GameplayError> {
        match self {
            Self::Root(..) => Self::root(scene, owner),
            Self::Fixed(_) => Ok(Self::Fixed(scene.precise_world_matrix(owner)?)),
            Self::Joint => Ok(Self::Joint),
        }
    }
}

#[derive(Debug)]
struct Entry {
    revision: ComponentRevision,
    read: ReadRevision,
    pose: Pose,
}

impl Entry {
    fn matches(&self, scene: &SceneGraph, owner: NodeId) -> Result<bool, GameplayError> {
        Ok((self.read)(scene, owner)? == Some(self.revision)
            && self.pose.current(scene, owner)? == self.pose)
    }
}

#[derive(Debug)]
pub(super) struct Bindings {
    pub limit: usize,
    structure: u64,
    seen: SceneChangeToken,
    moving: BTreeMap<NodeId, Entry>,
    other: Vec<(NodeId, Entry)>,
}

impl Bindings {
    fn new(scene: &SceneGraph, limit: usize) -> Self {
        Self {
            limit,
            structure: scene.structure_revision(),
            seen: scene.change_token(),
            moving: BTreeMap::new(),
            other: Vec::new(),
        }
    }

    fn track<T: Send + Sync + 'static>(
        &mut self,
        scene: &SceneGraph,
        pose: Pose,
    ) -> Result<(), GameplayError> {
        for (owner, _) in scene.active_components::<T>() {
            let entry = Entry {
                revision: scene
                    .component_revision::<T>(owner)?
                    .ok_or("missing rigid component")?,
                read: SceneGraph::component_revision::<T>,
                pose: pose.current(scene, owner)?,
            };
            if matches!(pose, Pose::Root(..)) {
                self.moving.insert(owner, entry);
            } else {
                self.other.push((owner, entry));
            }
        }
        Ok(())
    }

    pub fn planar(scene: &SceneGraph, limit: usize) -> Result<Self, GameplayError> {
        let mut result = Self::new(scene, limit);
        result.track::<RigidBody2D>(scene, Pose::Root(Transform::default(), None))?;
        result.track::<StaticBody2D>(scene, Pose::Fixed(glam::DMat4::IDENTITY))?;
        Ok(result)
    }

    pub fn spatial(scene: &SceneGraph, limit: usize) -> Result<Self, GameplayError> {
        let mut result = Self::new(scene, limit);
        let root = Pose::Root(Transform::default(), None);
        let fixed = Pose::Fixed(glam::DMat4::IDENTITY);
        result.track::<RigidBody3D>(scene, root)?;
        result.track::<RigidSphere3D>(scene, root)?;
        result.track::<RigidCapsule3D>(scene, root)?;
        result.track::<RigidComposite3D>(scene, root)?;
        result.track::<StaticBody3D>(scene, fixed)?;
        result.track::<StaticSphere3D>(scene, fixed)?;
        result.track::<StaticCapsule3D>(scene, fixed)?;
        result.track::<TriangleMesh3D>(scene, fixed)?;
        result.track::<CompositeCollider3D>(scene, fixed)?;
        result.track::<PhysicsJoint>(scene, Pose::Joint)?;
        Ok(result)
    }

    /// Structural edits affect membership. Mutable component access and local
    /// transforms only change the general token and need an owner-level check.
    pub fn stale(&mut self, scene: &SceneGraph) -> Result<bool, GameplayError> {
        if self.seen == scene.change_token() {
            return Ok(false);
        }
        if self.structure != scene.structure_revision() {
            return Ok(true);
        }
        for (&owner, entry) in &self.moving {
            if !entry.matches(scene, owner)? {
                return Ok(true);
            }
        }
        for (owner, entry) in &self.other {
            if !entry.matches(scene, *owner)? {
                return Ok(true);
            }
        }
        self.seen = scene.change_token();
        Ok(false)
    }

    /// Record accepted motion without adopting any other scene writes.
    pub fn published(&mut self, scene: &SceneGraph) -> Result<(), GameplayError> {
        for (&owner, entry) in &mut self.moving {
            entry.pose = Pose::root(scene, owner)?;
        }
        Ok(())
    }

    /// Only unchanged owners retain exact integration state. A new or
    /// reactivated body starts at its authored pose with zero velocity.
    pub fn carry<'a, B: Copy + 'a>(
        &self,
        previous: &Self,
        before: impl Iterator<Item = (NodeId, B)>,
        after: impl Iterator<Item = (NodeId, &'a mut B)>,
    ) {
        let mut by_owner = BTreeMap::<NodeId, VecDeque<B>>::new();
        for (owner, body) in before {
            by_owner.entry(owner).or_default().push_back(body);
        }
        for (owner, body) in after {
            if let Some(new) = self.moving.get(&owner)
                && let Some(old) = previous.moving.get(&owner)
                && new.revision == old.revision
                && new.pose == old.pose
                && let Some(saved) = by_owner.get_mut(&owner).and_then(VecDeque::pop_front)
            {
                *body = saved;
            }
        }
    }
}

#[cfg(test)]
mod tests;
