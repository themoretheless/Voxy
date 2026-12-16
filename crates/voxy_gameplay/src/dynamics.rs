//! One order for authored component updates in a fixed tick. A partial host
//! may omit a domain, but cannot reorder it relative to the other domains.

use crate::{
    GameplayError, ParticleSystem, PlatformMotion, Scene2dAnimation, Scene2dPhysics,
    Scene3dPhysics, SceneDecals,
};
use voxy_scene::{BehaviorRunner, NodeId, ObjectId, SceneGraph, SceneSystemAccess};

/// Rebind changed owners at the command barrier, including zero-step frames.
/// Both solvers stage their new colliders before either becomes visible.
/// # Errors
/// An invalid edit or capacity failure leaves both original solvers installed.
pub fn synchronize_rigid_bodies(
    scene: &SceneGraph,
    mut planar: Option<&mut Scene2dPhysics>,
    mut spatial: Option<&mut Scene3dPhysics>,
    resolve: impl FnMut(&ObjectId) -> Option<NodeId>,
) -> Result<(), GameplayError> {
    let next_planar = match planar.as_deref_mut() {
        Some(solver) => solver.prepare_rebind(scene)?,
        None => None,
    };
    let next_spatial = match spatial.as_deref_mut() {
        Some(solver) => solver.prepare_rebind(scene, resolve)?,
        None => None,
    };
    if let (Some(solver), Some(next)) = (planar, next_planar) {
        *solver = next;
    }
    if let (Some(solver), Some(next)) = (spatial, next_spatial) {
        *solver = next;
    }
    Ok(())
}

#[derive(Debug, Default)]
pub struct SceneDynamics<'a> {
    pub animation: Option<&'a mut Scene2dAnimation>,
    pub particles: Option<&'a mut ParticleSystem>,
    pub decals: Option<&'a mut SceneDecals>,
    pub physics_2d: Option<&'a mut Scene2dPhysics>,
    pub physics_3d: Option<&'a mut Scene3dPhysics>,
}

impl SceneDynamics<'_> {
    /// Advance after kinematic platforms and before kinematic joint followers.
    /// # Errors
    /// Rejects an invalid step or a failed component update.
    pub fn step(
        mut self,
        scene: &mut SceneGraph,
        behaviors: &mut BehaviorRunner,
        platform: &mut PlatformMotion,
        dt: f64,
        resolve: impl FnMut(&ObjectId) -> Option<NodeId>,
    ) -> Result<(), GameplayError> {
        let delta = dt as f32;
        if !delta.is_finite() || delta <= 0. {
            return Err("invalid scene dynamics timestep".into());
        }
        // Capture the platform receipt before streaming toggles activity: the
        // kinematic phase already recorded this token and streaming changes no
        // transforms, so adoption below must still see the same token.
        let before = scene.change_token();
        // Distance-driven group streaming runs before this tick's derived work;
        // newly admitted or released nodes are visible to animation, particles
        // and physics below.
        crate::scene_streaming::step(scene)?;
        // Sprite updates touch component revisions but do not move geometry.
        if let Some(animation) = self.animation {
            animation.step(scene, delta)?;
            for event in animation.take_events() {
                behaviors.animation_event(scene, event.owner, &event.name, event.phase);
            }
        }
        if let Some(particles) = self.particles {
            particles.sync(scene)?;
            particles.step(scene, delta)?;
        }
        if let Some(decals) = self.decals {
            decals.sync(scene)?;
            decals.step(delta);
        }
        synchronize_rigid_bodies(
            scene,
            self.physics_2d.as_deref_mut(),
            self.physics_3d.as_deref_mut(),
            resolve,
        )?;
        if let Some(physics) = self.physics_2d.as_deref_mut() {
            physics.step(scene, [0., -9.81], dt, 8)?;
        }
        if let Some(physics) = self.physics_3d.as_deref_mut() {
            physics.step_with_platform(scene, [0., -9.81, 0.], dt, 8, Some(platform))?;
        }
        if before != scene.change_token() && platform.scene_revision == Some(before) {
            let moved: Vec<_> = self
                .physics_2d
                .into_iter()
                .flat_map(|p| p.owners())
                .chain(self.physics_3d.into_iter().flat_map(|p| p.owners()))
                .collect();
            platform.adopt_unrelated_moves(scene, before, &moved)?;
        }
        Ok(())
    }

    /// Run within the editor's declared fixed schedule.
    /// # Errors
    /// Also rejects missing permissions before touching scene state.
    pub fn fixed_scoped(
        self,
        mut access: SceneSystemAccess<'_>,
        behaviors: &mut BehaviorRunner,
        platform: &mut PlatformMotion,
        dt: f64,
        resolve: impl FnMut(&ObjectId) -> Option<NodeId>,
    ) -> Result<(), GameplayError> {
        access.require_write("scene.dynamics")?;
        self.step(access.write()?, behaviors, platform, dt, resolve)
    }
}
