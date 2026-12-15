//! Resolve scene anchors for the common translation and contact solver.
use super::{CompositeGroup, GameplayError, NodeId, ObjectId, Scene3dPhysics, SceneGraph};
use crate::{PhysicsJoint, PhysicsJointKind, PlatformMotion, joints};
use glam::{DVec3, Vec3};
use physics::linear_3d::{Handle, Link, Spring, Target};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug)]
enum Slot {
    Box(usize),
    Compound(usize),
    Sphere(usize),
    Capsule(usize),
}

#[derive(Debug)]
pub(super) struct Joint {
    owner: NodeId,
    source: Slot,
    target: NodeId,
    other: Option<Slot>,
    descriptor: PhysicsJoint,
}

impl Scene3dPhysics {
    fn active_slots(&self) -> BTreeMap<NodeId, Slot> {
        let mut slots = BTreeMap::new();
        for (i, b) in self.bodies.iter().enumerate().take(self.single_boxes()) {
            slots.insert(b.owner, Slot::Box(i));
        }
        for (i, b) in self.groups.iter().enumerate() {
            slots.insert(b.owner, Slot::Compound(i));
        }
        for (i, b) in self.capsules.iter().enumerate() {
            slots.insert(b.owner, Slot::Capsule(i));
        }
        for (i, b) in self.spheres.iter().enumerate() {
            slots.insert(b.owner, Slot::Sphere(i));
        }
        slots
    }

    pub(super) fn bind(
        &mut self,
        scene: &SceneGraph,
        mut resolve: impl FnMut(&ObjectId) -> Option<NodeId>,
    ) -> Result<(), GameplayError> {
        let mut slots = None;
        for (owner, descriptor) in scene.active_components::<PhysicsJoint>() {
            if !descriptor.valid() {
                return Err("invalid game.physics-joint.v1 descriptor".into());
            }
            let slots = slots.get_or_insert_with(|| self.active_slots());
            let Some(&source) = slots.get(&owner) else {
                continue;
            };
            let target = resolve(&descriptor.target).ok_or_else(|| {
                format!(
                    "game.physics-joint.v1 target {} is not in the scene",
                    descriptor.target.0
                )
            })?;
            if target == owner {
                return Err("physics joint targets its own node".into());
            }
            if self.joints.len() >= 256 {
                return Err("3D physics joint capacity exceeded".into());
            }
            let joint = Joint {
                owner,
                source,
                target,
                other: slots.get(&target).copied(),
                descriptor: descriptor.clone(),
            };
            joint.validate_rotation(scene)?;
            self.joints.push(joint);
        }
        Ok(())
    }
}

impl Joint {
    fn validate_rotation(&self, scene: &SceneGraph) -> Result<(), GameplayError> {
        joints::validate_axis_joint(scene, self.owner, self.target, self.descriptor.kind)?;
        Ok(())
    }
}

impl Slot {
    fn handle(self, groups: &[CompositeGroup]) -> Handle {
        match self {
            Self::Box(i) => Handle::Box(i),
            Self::Sphere(i) => Handle::Sphere(i),
            Self::Capsule(i) => Handle::Capsule(i),
            Self::Compound(i) => Handle::Box(groups[i].body_indices[0]),
        }
    }
}

impl Scene3dPhysics {
    pub(super) fn links(
        &self,
        scene: &SceneGraph,
        platform: Option<&PlatformMotion>,
    ) -> Result<Vec<Link>, GameplayError> {
        let mut links = Vec::with_capacity(self.joints.len());
        for joint in &self.joints {
            if !scene.active_in_hierarchy(joint.owner)?
                || !scene.active_in_hierarchy(joint.target)?
            {
                continue;
            }
            joint.validate_rotation(scene)?;
            let descriptor = &joint.descriptor;
            let local = Vec3::from_array(descriptor.local_anchor).as_dvec3()
                * scene.local(joint.owner)?.scale.as_dvec3();
            let matrix = scene.precise_world_matrix(joint.target)?;
            let external =
                matrix.transform_vector3(Vec3::from_array(descriptor.target_anchor).as_dvec3());
            let target = if let Some(other) = joint.other {
                Target::Body(other.handle(&self.groups))
            } else {
                let center = matrix.w_axis.truncate();
                let velocity = match platform {
                    Some(motion) => {
                        motion.anchor_velocity(scene, joint.target, center + external)?
                    }
                    None => DVec3::ZERO,
                };
                Target::Support {
                    center: center.to_array(),
                    velocity: velocity.to_array(),
                }
            };
            let spring = match descriptor.kind {
                PhysicsJointKind::DistanceSpring {
                    rest_length,
                    stiffness,
                    damping,
                } => Some(Spring {
                    rest_length: f64::from(rest_length),
                    stiffness: f64::from(stiffness),
                    damping: f64::from(damping),
                }),
                PhysicsJointKind::Hinge { .. } | PhysicsJointKind::Fixed { .. } => None,
            };
            links.push(Link {
                source: joint.source.handle(&self.groups),
                target,
                offset: (external - local).to_array(),
                spring,
            });
        }
        Ok(links)
    }
}
