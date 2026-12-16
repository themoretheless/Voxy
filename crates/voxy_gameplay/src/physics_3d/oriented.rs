//! Oriented 3D stepping: boxes, spheres, capsules and rigid composites.
//!
//! A scene containing boxes, spheres, capsules and composites (dynamic or
//! static, no triangle meshes or joints) is simulated by the oriented solver
//! once oriented mode is active: it already ran an oriented tick, a box,
//! capsule or composite angular command succeeded (including `set_orientation`
//! resetting the last rotated body back to identity), a v4/v5/v6 checkpoint was
//! restored, or a box, capsule or composite carries orientation/angular
//! velocity, or a static box, capsule or static composite is rotated.
//!
//! Composite-free scenes use
//! [`physics::oriented_3d::step_oriented_scene_with_capsules_3d_ccd`] with the
//! round-19 semantics (solid-cuboid/solid-capsule inertia, exact box/capsule/
//! sphere contacts and conservative capsule sweeps). Scenes with a dynamic
//! composite use the composite-inclusive oriented solver
//! [`physics::oriented_composite_3d::step_oriented_composites_3d_ccd`]:
//! composite boxes/capsules share one world with single boxes, capsules and
//! spheres, with parallel-axis composite inertia, exact composite-vs-composite
//! and composite-vs-box/capsule/sphere/static contacts and conservative CCD.
//! Static composites are expanded into oriented static box parts in both paths.
//! Root rotations are published back to the scene with precise translation
//! preservation and unchanged-bit no-ops. Oriented mode is sticky so an identity
//! reset still publishes the scene rotation and keeps the v4/v5/v6 checkpoint
//! layout.
//!
//! Scenes with no oriented state keep the historical legacy path (and
//! checkpoint versions) bit for bit. Scenes mixing oriented bodies with static
//! triangle meshes or joints also run the legacy path: boxes participate as
//! conservative world AABBs, tilted capsules as conservative vertical bounding
//! capsules, identity composites as compounds, and angular state is held
//! without integration (documented residual). Rotated dynamic composites are
//! rejected in legacy-only scenes.
use super::*;
use physics::oriented_3d::quat_rotate as composite_rotate;
use physics::oriented_3d::{
    ObbBody3D, OrientedBodies3D, OrientedStatics3D, step_oriented_scene_with_capsules_3d_ccd,
};
use physics::oriented_capsule_3d::OrientedCapsuleBody3D;
use physics::oriented_composite_3d::OrientedCompositeBody3D;

impl Scene3dPhysics {
    /// Whether this tick is owned by the oriented solver.
    ///
    /// A scene without triangle meshes or joints switches to the oriented
    /// solver when it has entered oriented mode (it already ran an oriented
    /// tick, accepted a box/capsule/composite angular command or restored a
    /// v4/v5/v6 checkpoint), when any dynamic box, capsule or composite carries
    /// non-identity orientation/axis or nonzero angular velocity, when any
    /// static box is rotated, when any static capsule is tilted off the vertical
    /// axis, or when any static composite part is rotated. Oriented mode stays
    /// sticky: resetting the last rotated body back to identity with zero
    /// angular velocity still runs one oriented tick so the reset orientation is
    /// published to the scene, and the checkpoint stays on its layout. Otherwise
    /// the historical legacy path runs unchanged, so axis-aligned scenes keep
    /// their exact behaviour and checkpoint versions.
    pub(super) fn use_oriented_step(&self) -> bool {
        if !self.oriented_capable {
            return false;
        }
        self.oriented_ever
            || self.capsule_oriented_ever
            || self.composite_oriented_ever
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

    /// Advances the scene with the oriented solver and publishes centres and
    /// orientations to the scene. Dynamic composites route to the
    /// composite-inclusive solver; composite-free scenes keep the
    /// box/sphere/capsule solver path unchanged.
    pub(super) fn step_oriented(
        &mut self,
        scene: &mut SceneGraph,
        gravity: [f64; 3],
        dt: f64,
        iterations: usize,
    ) -> Result<(), GameplayError> {
        if !self.groups.is_empty() {
            return self.step_oriented_composites(scene, gravity, dt, iterations);
        }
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
        self.publish_oriented(scene, boxes, spheres, capsules, Vec::new())?;
        self.oriented_ever = true;
        Ok(())
    }

    /// Publishes one oriented tick. `boxes` contains the single boxes only (one
    /// per entry of `self.bodies[..single_boxes()]`); composite parts are
    /// written from `composites`. Every target pose is resolved before any scene
    /// mutation so an unrepresentable quaternion cannot leave a partial tick.
    #[allow(clippy::too_many_lines)]
    pub(super) fn publish_oriented(
        &mut self,
        scene: &mut SceneGraph,
        boxes: Vec<ObbBody3D>,
        spheres: Vec<SphereBody3D>,
        capsules: Vec<OrientedCapsuleBody3D>,
        composites: Vec<OrientedCompositeBody3D>,
    ) -> Result<(), GameplayError> {
        let singles = self.single_boxes();
        let box_rotations = self.bodies[..singles]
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
        // The composite root origin is the authoritative body-frame origin the
        // solver tracked, so precise f64 root translations are preserved; part
        // centres are written as `root + R * offset`.
        let mut composite_targets = Vec::with_capacity(self.groups.len());
        for (group, body) in self.groups.iter().zip(&composites) {
            if !vec3_f32(body.velocity).is_finite()
                || !vec3_f32(body.angular_velocity).is_finite()
                || !body.center.iter().all(|value| value.is_finite())
                || !body
                    .orientation
                    .iter()
                    .all(|value| (*value as f32).is_finite())
            {
                return Err("3D body motion overflow".into());
            }
            let rotated: Vec<[f64; 3]> = group
                .offsets
                .iter()
                .map(|&offset| composite_rotate(body.orientation, offset))
                .collect();
            let centers: Vec<[f64; 3]> = rotated
                .iter()
                .map(|offset| std::array::from_fn(|axis| body.center[axis] + offset[axis]))
                .collect();
            if centers.iter().any(|center| !vec3_f32(*center).is_finite()) {
                return Err("3D body motion overflow".into());
            }
            let target = body_rotation(body.orientation)?;
            let local = scene.local(group.owner)?;
            let stage_rotation = if same_body_rotation(body.orientation, local.rotation) {
                local.rotation
            } else {
                target
            };
            composite_targets.push((body.center, stage_rotation, centers));
        }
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
        for ((entry, body), rotation) in
            self.bodies[..singles].iter().zip(&boxes).zip(box_rotations)
        {
            let center = glam::DVec3::from_array(body.center);
            if let Some(target) = rotation {
                edits.stage_pose(scene, entry.owner, center, target)?;
            } else {
                edits.stage(scene, entry.owner, center)?;
            }
        }
        for ((group, (origin, rotation, _)), _) in
            self.groups.iter().zip(&composite_targets).zip(&composites)
        {
            edits.stage_pose(
                scene,
                group.owner,
                glam::DVec3::from_array(*origin),
                *rotation,
            )?;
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
        for (entry, body) in self.bodies[..singles].iter_mut().zip(boxes) {
            entry.body = body;
        }
        for ((group, body), target) in self.groups.iter().zip(&composites).zip(&composite_targets) {
            for (&index, &center) in group.body_indices.iter().zip(&target.2) {
                let part = &mut self.bodies[index].body;
                part.center = center;
                part.orientation = body.orientation;
                part.angular_velocity = body.angular_velocity;
                part.velocity = body.velocity;
                part.sleeping = body.sleeping;
            }
        }
        for (group, body) in self.groups.iter_mut().zip(&composites) {
            group.root = body.center;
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
