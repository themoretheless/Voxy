//! Joints with their bind pose, and poses of them.

use std::collections::HashSet;
use v2_math::{Affine, Quat, Vec3};

pub const MAX_JOINTS: usize = 256;

/// Place of a joint in the space of its parent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trs {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

v2_ecs::pack!(Trs {
    translation,
    rotation,
    scale
});

impl Default for Trs {
    fn default() -> Self {
        Self {
            translation: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }
}

impl Trs {
    pub fn matrix(&self) -> Affine {
        Affine::from_trs(self.translation, self.rotation, self.scale)
    }

    pub fn blend(&self, to: &Self, weight: f32) -> Self {
        Self {
            translation: self.translation.lerp(to.translation, weight),
            rotation: self.rotation.slerp(to.rotation, weight),
            scale: self.scale.lerp(to.scale, weight),
        }
    }

    fn check(&self) -> Result<(), String> {
        let turn = self.rotation.length();
        if !self.translation.is_finite() || !self.scale.is_finite() || !turn.is_finite() {
            return Err("a value is not finite".into());
        }
        if (turn - 1.0).abs() > 1e-3 {
            return Err("the rotation is not one".into());
        }
        if self.scale.to_array().contains(&0.0) {
            return Err("the scale is 0".into());
        }
        Ok(())
    }
}

/// Places of all joints, in the order of the skeleton.
pub type Pose = Vec<Trs>;

/// Brings `pose` towards `to`, which it is with a weight of 1.
pub fn blend(pose: &mut [Trs], to: &[Trs], weight: f32) {
    let weight = weight.clamp(0.0, 1.0);
    for (from, to) in pose.iter_mut().zip(to) {
        *from = from.blend(to, weight);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Joint {
    pub name: String,
    /// Comes before its children.
    pub parent: Option<usize>,
    pub bind: Trs,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Skeleton {
    pub joints: Vec<Joint>,
    bind: Pose,
}

impl Skeleton {
    pub fn new(joints: Vec<Joint>) -> Result<Self, String> {
        if joints.is_empty() || joints.len() > MAX_JOINTS {
            return Err(format!(
                "a skeleton has 1 to {MAX_JOINTS} joints, not {}",
                joints.len()
            ));
        }
        let mut names = HashSet::new();
        for (i, joint) in joints.iter().enumerate() {
            let name = &joint.name;
            if name.is_empty() {
                return Err(format!("joint {i} has no name"));
            }
            if !names.insert(name) {
                return Err(format!("two joints are called `{name}`"));
            }
            if joint.parent.is_some_and(|p| p >= i) {
                return Err(format!("joint `{name}` comes before its parent"));
            }
            joint
                .bind
                .check()
                .map_err(|e| format!("joint `{name}`: {e}"))?;
        }
        let bind = joints.iter().map(|j| j.bind).collect();
        Ok(Self { joints, bind })
    }

    pub fn bind(&self) -> &[Trs] {
        &self.bind
    }

    pub fn find(&self, name: &str) -> Result<usize, String> {
        let found = self.joints.iter().position(|j| j.name == name);
        found.ok_or_else(|| format!("no joint `{name}`"))
    }

    /// Joints above one, the nearest first.
    pub fn above(&self, joint: usize) -> impl Iterator<Item = usize> {
        std::iter::successors(self.joints[joint].parent, |&i| self.joints[i].parent)
    }

    /// Places in the space of the model.
    pub fn globals(&self, pose: &[Trs], out: &mut Vec<Affine>) {
        out.clear();
        for (joint, local) in self.joints.iter().zip(pose) {
            let local = local.matrix();
            out.push(match joint.parent {
                Some(parent) => out[parent] * local,
                None => local,
            });
        }
    }
}
