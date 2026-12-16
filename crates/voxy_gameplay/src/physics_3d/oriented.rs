//! Oriented box/sphere/capsule stepping for box-and-sphere-and-capsule scenes.
//!
//! A scene that contains only dynamic/static boxes, dynamic/static spheres,
//! dynamic/static capsules and static box composites (no dynamic composites,
//! triangle meshes or joints) is simulated by
//! [`physics::oriented_3d::step_oriented_scene_with_capsules_3d_ccd`] once
//! oriented mode is active: it already ran an oriented tick, a box or capsule
//! angular command succeeded (including `set_orientation` resetting the last
//! rotated body back to identity), a v4/v5 checkpoint was restored, or a box or
//! capsule carries orientation/angular velocity, or a static box/capsule is
//! rotated. Dynamic boxes rotate with solid-cuboid inertia, capsules with
//! solid-capsule inertia; box-box and box-static contacts use 15-axis SAT
//! manifolds, capsule-capsule/capsule-box/capsule-sphere contacts use the exact
//! capsule-core manifolds, sphere contacts share the same solver, and
//! orientation is published back to the scene root rotation. Oriented mode is
//! sticky so an identity reset still publishes the scene rotation and keeps the
//! v5/v4 checkpoint layout.
//!
//! Scenes with no oriented state keep the historical legacy path (and
//! checkpoint versions) bit for bit. Scenes mixing oriented bodies with dynamic
//! composites, triangles or joints also run the legacy path: boxes participate
//! as conservative world AABBs, tilted capsules as conservative vertical
//! bounding capsules, and their angular state is held without integration
//! (documented residual).
use super::*;
use physics::oriented_3d::{
    ObbBody3D, OrientedBodies3D, OrientedStatics3D, step_oriented_scene_with_capsules_3d_ccd,
};
use physics::oriented_capsule_3d::OrientedCapsuleBody3D;

impl Scene3dPhysics {
    /// Whether this tick is owned by the oriented box/sphere/capsule solver.
    ///
    /// A box/sphere/capsule scene switches to the oriented solver when it has
    /// entered oriented mode (it already ran an oriented tick, accepted a box or
    /// capsule angular command or restored a v4/v5 checkpoint), when any dynamic
    /// box or capsule carries non-identity orientation, a non-vertical capsule
    /// axis or nonzero angular velocity, when any static box is rotated, or when
    /// any static capsule is tilted off the vertical axis. The capsule axis is
    /// authoritative (matching `oriented_capsule_3d`): the oriented step
    /// resynchronises a stale orientation from a directly mutated axis. Oriented mode stays sticky: resetting the
    /// last rotated body back to identity with zero angular velocity still runs
    /// one oriented tick so the reset orientation is published to the scene, and
    /// the checkpoint stays on the v4/v5 layout. Otherwise the historical legacy
    /// path runs unchanged, so axis-aligned scenes keep their exact behaviour
    /// and checkpoint versions.
    pub(super) fn use_oriented_step(&self) -> bool {
        if !self.oriented_capable {
            return false;
        }
        self.oriented_ever
            || self.capsule_oriented_ever
            || self.bodies.iter().any(|entry| {
                entry.body.orientation != QUAT_IDENTITY || entry.body.angular_velocity != [0.0; 3]
            })
            || self
                .statics
                .iter()
                .any(|fixed| fixed.rotation != QUAT_IDENTITY)
            || self.capsules.iter().any(|entry| {
                entry.body.orientation != QUAT_IDENTITY
                    || entry.body.angular_velocity != [0.0; 3]
                    || entry.body.axis != [0.0, 1.0, 0.0]
            })
            || self
                .capsule_statics
                .iter()
                .any(|fixed| fixed.axis != [0.0, 1.0, 0.0])
    }

    /// Advances boxes, spheres and capsules with the oriented solver and
    /// publishes centres and orientations to the scene.
    pub(super) fn step_oriented(
        &mut self,
        scene: &mut SceneGraph,
        gravity: [f64; 3],
        dt: f64,
        iterations: usize,
    ) -> Result<(), GameplayError> {
        let mut boxes: Vec<ObbBody3D> = self.bodies.iter().map(|entry| entry.body).collect();
        let mut spheres: Vec<SphereBody3D> = self.spheres.iter().map(|entry| entry.body).collect();
        let mut capsules: Vec<OrientedCapsuleBody3D> =
            self.capsules.iter().map(|entry| entry.body).collect();
        let mut packed = OrientedBodies3D {
            boxes: &mut boxes,
            spheres: &mut spheres,
        };
        let statics = OrientedStatics3D {
            boxes: &self.statics,
            spheres: &self.sphere_statics,
        };
        step_oriented_scene_with_capsules_3d_ccd(
            &mut packed,
            &mut capsules,
            &statics,
            &self.capsule_statics,
            gravity,
            dt,
            iterations,
        )
        .map_err(|error| error.to_string())?;
        self.publish_oriented(scene, boxes, spheres, capsules)?;
        self.oriented_ever = true;
        Ok(())
    }

    fn publish_oriented(
        &mut self,
        scene: &mut SceneGraph,
        boxes: Vec<ObbBody3D>,
        spheres: Vec<SphereBody3D>,
        capsules: Vec<OrientedCapsuleBody3D>,
    ) -> Result<(), GameplayError> {
        // Resolve every orientation before mutating the scene so an
        // unrepresentable quaternion cannot leave a partially published tick.
        let box_rotations = self
            .bodies
            .iter()
            .zip(&boxes)
            .map(|(entry, body)| {
                if !vec3_f32(body.velocity).is_finite()
                    || !vec3_f32(body.angular_velocity).is_finite()
                    || !body
                        .orientation
                        .iter()
                        .all(|value| (*value as f32).is_finite())
                {
                    return Err("3D body motion overflow".into());
                }
                let target = body_rotation(body.orientation)?;
                let local = scene.local(entry.owner)?;
                Ok((!same_body_rotation(body.orientation, local.rotation)).then_some(target))
            })
            .collect::<Result<Vec<_>, GameplayError>>()?;
        let sphere_rotations = self
            .spheres
            .iter()
            .zip(&spheres)
            .map(|(entry, body)| {
                if !vec3_f32(body.velocity).is_finite()
                    || !vec3_f32(body.angular_velocity).is_finite()
                    || !body
                        .orientation
                        .iter()
                        .all(|value| (*value as f32).is_finite())
                {
                    return Err("3D body motion overflow".into());
                }
                let target = body_rotation(body.orientation)?;
                let local = scene.local(entry.owner)?;
                Ok((!same_body_rotation(body.orientation, local.rotation)).then_some(target))
            })
            .collect::<Result<Vec<_>, GameplayError>>()?;
        let capsule_rotations = self
            .capsules
            .iter()
            .zip(&capsules)
            .map(|(entry, body)| {
                if !vec3_f32(body.velocity).is_finite()
                    || !vec3_f32(body.angular_velocity).is_finite()
                    || !body
                        .orientation
                        .iter()
                        .all(|value| (*value as f32).is_finite())
                {
                    return Err("3D body motion overflow".into());
                }
                let target = body_rotation(body.orientation)?;
                let local = scene.local(entry.owner)?;
                Ok((!same_body_rotation(body.orientation, local.rotation)).then_some(target))
            })
            .collect::<Result<Vec<_>, GameplayError>>()?;
        let mut edits = crate::body_ownership::BodyEdits::default();
        for ((entry, body), rotation) in self.bodies.iter().zip(&boxes).zip(box_rotations) {
            let center = glam::DVec3::from_array(body.center);
            if let Some(target) = rotation {
                edits.stage_pose(scene, entry.owner, center, target)?;
            } else {
                edits.stage(scene, entry.owner, center)?;
            }
        }
        for ((entry, body), rotation) in self.spheres.iter().zip(&spheres).zip(sphere_rotations) {
            let center = glam::DVec3::from_array(body.center);
            if let Some(target) = rotation {
                edits.stage_pose(scene, entry.owner, center, target)?;
            } else {
                edits.stage(scene, entry.owner, center)?;
            }
        }
        for ((entry, body), rotation) in self.capsules.iter().zip(&capsules).zip(capsule_rotations)
        {
            let center = glam::DVec3::from_array(body.center);
            if let Some(target) = rotation {
                edits.stage_pose(scene, entry.owner, center, target)?;
            } else {
                edits.stage(scene, entry.owner, center)?;
            }
        }
        edits.apply(scene)?;
        self.bindings.published(scene)?;
        for (entry, body) in self.bodies.iter_mut().zip(boxes) {
            entry.body = body;
        }
        for (entry, body) in self.spheres.iter_mut().zip(spheres) {
            entry.body = body;
        }
        for (entry, body) in self.capsules.iter_mut().zip(capsules) {
            entry.body = body;
        }
        Ok(())
    }
}
