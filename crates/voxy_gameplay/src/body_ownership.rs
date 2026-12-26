//! Reject conflicting scene writers before any of them publishes a pose.
use crate::{
    AngularMotion, CharacterBody, CompositeCollider3D, GameplayError, KinematicBody, LiquidBody,
    PhysicsJoint, RigidBody2D, RigidBody3D, RigidCapsule3D, RigidComposite3D, RigidSphere3D,
    StaticBody2D, StaticBody3D, StaticCapsule3D, StaticSphere3D, TriangleMesh3D,
};
use voxy_scene::{NodeId, SceneGraph};

pub(crate) fn dynamic_3d(scene: &SceneGraph, owner: NodeId) -> Result<bool, GameplayError> {
    Ok(scene.component::<RigidBody3D>(owner)?.is_some()
        || scene.component::<RigidSphere3D>(owner)?.is_some()
        || scene.component::<RigidCapsule3D>(owner)?.is_some()
        || scene.component::<RigidComposite3D>(owner)?.is_some())
}

fn validate_owner(scene: &SceneGraph, owner: NodeId) -> Result<(), GameplayError> {
    let planar = scene.component::<RigidBody2D>(owner)?.is_some();
    let writers = [
        planar,
        scene.component::<RigidBody3D>(owner)?.is_some(),
        scene.component::<RigidSphere3D>(owner)?.is_some(),
        scene.component::<RigidCapsule3D>(owner)?.is_some(),
        scene.component::<RigidComposite3D>(owner)?.is_some(),
        scene.component::<KinematicBody>(owner)?.is_some(),
        scene.component::<CharacterBody>(owner)?.is_some(),
        scene.component::<LiquidBody>(owner)?.is_some(),
        scene.component::<AngularMotion>(owner)?.is_some(),
    ];
    if writers.iter().filter(|&&present| present).count() > 1 {
        return Err(format!("multiple motion owners on rigid node {owner:?}").into());
    }
    if scene.component::<StaticBody2D>(owner)?.is_some()
        || scene.component::<StaticBody3D>(owner)?.is_some()
        || scene.component::<StaticSphere3D>(owner)?.is_some()
        || scene.component::<StaticCapsule3D>(owner)?.is_some()
        || scene.component::<CompositeCollider3D>(owner)?.is_some()
        || scene.component::<TriangleMesh3D>(owner)?.is_some()
    {
        return Err(format!("static and dynamic shapes share rigid node {owner:?}").into());
    }
    if planar && scene.component::<PhysicsJoint>(owner)?.is_some() {
        return Err("a 3D joint cannot drive a planar rigid body".into());
    }
    Ok(())
}

pub(crate) fn validate(scene: &SceneGraph) -> Result<(), GameplayError> {
    let nodes = scene
        .components::<RigidBody2D>()
        .map(|(id, _)| id)
        .chain(scene.components::<RigidBody3D>().map(|(id, _)| id))
        .chain(scene.components::<RigidSphere3D>().map(|(id, _)| id))
        .chain(scene.components::<RigidCapsule3D>().map(|(id, _)| id))
        .chain(scene.components::<RigidComposite3D>().map(|(id, _)| id));
    for owner in nodes {
        validate_owner(scene, owner)?;
    }
    Ok(())
}

/// Preserve the authored precision class. Ordinary game scenes keep their f32
/// transforms. A precise root also publishes motion below one display ULP.
#[derive(Default)]
pub(super) struct BodyEdits {
    ordinary: Vec<(NodeId, voxy_scene::Transform)>,
    precise: Vec<(NodeId, voxy_scene::Transform, Option<glam::DVec3>)>,
}

impl BodyEdits {
    pub(super) fn stage(
        &mut self,
        scene: &SceneGraph,
        owner: NodeId,
        center: glam::DVec3,
    ) -> Result<(), GameplayError> {
        let mut local = scene.local(owner)?;
        let translation = center.as_vec3();
        if !translation.is_finite() {
            return Err("rigid body motion overflow".into());
        }
        if let Some(original) = scene.precise_translation_bits(owner)? {
            if original != center.to_array().map(f64::to_bits) {
                self.precise.push((owner, local, Some(center)));
            }
        } else if translation != local.translation {
            local.translation = translation;
            self.ordinary.push((owner, local));
        }
        Ok(())
    }

    /// Stages translation and rotation for an oriented 2D body, preserving the
    /// authored precision class. Used only when the orientation changed; an
    /// unchanged rotation is never rewritten.
    pub(super) fn stage_pose(
        &mut self,
        scene: &SceneGraph,
        owner: NodeId,
        center: glam::DVec3,
        rotation: glam::Quat,
    ) -> Result<(), GameplayError> {
        let mut local = scene.local(owner)?;
        let translation = center.as_vec3();
        if !translation.is_finite() || !rotation.is_finite() {
            return Err("rigid body motion overflow".into());
        }
        let rotation_changed = local.rotation != rotation;
        if let Some(original) = scene.precise_translation_bits(owner)? {
            if original != center.to_array().map(f64::to_bits) || rotation_changed {
                local.rotation = rotation;
                self.precise.push((owner, local, Some(center)));
            }
        } else {
            let translation_changed = translation != local.translation;
            if translation_changed || rotation_changed {
                local.translation = translation;
                local.rotation = rotation;
                self.ordinary.push((owner, local));
            }
        }
        Ok(())
    }

    pub(super) fn apply(mut self, scene: &mut SceneGraph) -> Result<(), GameplayError> {
        if self.precise.is_empty() {
            scene.set_locals(&self.ordinary)?;
        } else {
            self.precise.extend(
                self.ordinary
                    .into_iter()
                    .map(|(owner, local)| (owner, local, None)),
            );
            scene.set_locals_with_precise_translations(&self.precise)?;
        }
        Ok(())
    }
}
