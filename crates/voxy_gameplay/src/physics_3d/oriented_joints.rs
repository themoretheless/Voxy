//! Oriented joint scene stepping: `game.physics-joint.v1` descriptors on the
//! combined oriented body world.
//!
//! A joint scene runs `physics::oriented_joints_3d` when oriented joint mode is
//! active: dynamic boxes, capsules, spheres and composites share one bounded
//! step with pair contacts, static boxes/capsules/spheres, rigid joints
//! (distance/spring, weld, hinge with limits and motor), friction, restitution,
//! sleeping and adaptive CCD. Static composites are already expanded into
//! static OBB parts, so they collide and can host joint anchors through their
//! world transform. In a mesh scene whose triangles form a valid bounded mesh,
//! the same step runs through `step_oriented_scene_with_mesh_and_joints_3d_ccd`
//! so every dynamic part also resolves exact static triangle-mesh contacts and
//! movement-limited CCD in the same solver pass. Identity/rest mesh+joint scenes
//! keep the historical legacy mixed path and never reach this module.
use super::*;
use physics::oriented_capsule_3d::OrientedCapsuleBody3D;
use physics::oriented_composite_3d::OrientedCompositeBody3D;
use physics::oriented_joints_3d::{
    JointBodies3D, JointStatics3D, step_oriented_bodies_with_joints_3d_ccd,
    step_oriented_scene_with_mesh_and_joints_3d_ccd,
};

impl Scene3dPhysics {
    /// Advances an oriented joint scene (mesh-free, or joint+mesh against a
    /// representable static triangle mesh) with full 3D angular dynamics, pair
    /// and mesh contacts, rigid/spring joints (limits, motors), sleeping and
    /// adaptive CCD, then publishes root poses and part states.
    pub(super) fn step_oriented_joints(
        &mut self,
        scene: &mut SceneGraph,
        gravity: [f64; 3],
        dt: f64,
        iterations: usize,
    ) -> Result<(), GameplayError> {
        let oriented_joints = self.oriented_joints(scene)?;
        let mut composites: Vec<OrientedCompositeBody3D> = Vec::with_capacity(self.groups.len());
        for group in &self.groups {
            composites.push(group.oriented_body(&self.bodies)?);
        }
        let singles = self.single_boxes();
        let mut boxes: Vec<ObbBody3D> = self.bodies[..singles]
            .iter()
            .map(|entry| entry.body)
            .collect();
        let mut spheres: Vec<SphereBody3D> = self.spheres.iter().map(|entry| entry.body).collect();
        let mut capsules: Vec<OrientedCapsuleBody3D> =
            self.capsules.iter().map(|entry| entry.body).collect();
        // Capsules keep the axis-authoritative contract: resynchronise a stale
        // orientation from the mutated axis before the joint world (which
        // derives a capsule's geometry and anchor frames from orientation).
        for capsule in &mut capsules {
            if !capsule.sync_orientation_from_axis() {
                return Err("invalid 3D capsule state".into());
            }
        }
        // Static composites are expanded into static OBB parts by the builder,
        // so the joint world receives no static composite compounds; the same
        // parts collide with dynamic bodies and host world anchors through
        // their target node transforms.
        let statics = JointStatics3D {
            composites: &[],
            obbs: &self.statics,
            capsules: &self.capsule_statics,
            spheres: &self.sphere_statics,
        };
        {
            let mut bodies = JointBodies3D {
                composites: &mut composites,
                obbs: &mut boxes,
                capsules: &mut capsules,
                spheres: &mut spheres,
            };
            let result = match self.oriented_mesh.as_ref() {
                Some(mesh) if self.mesh_available() => {
                    step_oriented_scene_with_mesh_and_joints_3d_ccd(
                        &mut bodies,
                        &statics,
                        mesh,
                        &oriented_joints,
                        gravity,
                        dt,
                        iterations,
                    )
                }
                _ => step_oriented_bodies_with_joints_3d_ccd(
                    &mut bodies,
                    &statics,
                    &oriented_joints,
                    gravity,
                    dt,
                    iterations,
                ),
            };
            result.map_err(|error| error.to_string())?;
        }
        self.publish_oriented(scene, boxes, spheres, capsules, composites)?;
        self.oriented_ever = true;
        self.joint_oriented_ever = true;
        Ok(())
    }
}
