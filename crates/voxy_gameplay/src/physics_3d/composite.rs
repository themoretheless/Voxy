//! Oriented rigid-composite scene integration.
//!
//! A dynamic [`RigidComposite3D`] is a rigid assembly of local boxes sharing
//! one root transform. In oriented-capable scenes (a mesh-free scene, a
//! representable triangle mesh with or without joints, or joint scenes in
//! oriented joint mode) it is integrated by
//! [`physics::oriented_composite_3d::step_oriented_composites_3d_ccd`] (no mesh,
//! no joints), by
//! [`physics::oriented_composite_3d::step_oriented_scene_with_mesh_3d_ccd`] (a
//! representable static triangle mesh, no joints), or by the joint-capable
//! solver in `physics::oriented_joints_3d` (joint scenes, with or without a
//! mesh). Composites, single boxes, capsules and spheres then share one scene
//! world with exact composite-vs-box/capsule/sphere/composite/static/mesh
//! contacts, mass properties about the centre of mass (parallel-axis inertia,
//! full 3x3 inverse inertia) and conservative CCD. The root rotation orients
//! the assembly; the root translation is the body-frame origin, while dynamics
//! track the centre of mass.
//!
//! Internally each composite's parts are stored as oriented part boxes (so the
//! existing query paths see exact part OBBs) that mirror the composite body
//! state: every part shares the body orientation, angular velocity, centre-of-
//! mass velocity and sleeping flag, and its centre is
//! `root + R * local_offset`. Oriented joint scenes (mesh-free or joint+mesh)
//! are integrated by the joint-capable solver in `physics::oriented_joints_3d`
//! instead. Legacy mixed scenes (identity/rest joint scenes with
//! legacy-compatible joints, or a triangle mesh that cannot form a valid
//! bounded mesh) keep identity composites on the historical compound path;
//! rotated dynamic composites are rejected there because that solver cannot
//! rotate a compound.
use super::*;
use physics::oriented_3d::quat_rotate;
use physics::oriented_composite_3d::{
    CompositeBodies3D, CompositePart, CompositeStatics3D, OrientedCompositeBody3D,
    step_oriented_composites_3d_ccd, step_oriented_scene_with_mesh_3d_ccd,
};

impl CompositeGroup {
    /// World offsets of the parts for a body orientation.
    fn rotated_offsets(&self, orientation: [f64; 4]) -> Vec<[f64; 3]> {
        self.offsets
            .iter()
            .map(|&offset| quat_rotate(orientation, offset))
            .collect()
    }

    /// First part's shared body state, or `None` for an empty group (groups are
    /// never empty; callers use this after build validation).
    fn first_part(&self, bodies: &[SceneBody3]) -> ObbBody3D {
        bodies[self.body_indices[0]].body
    }

    /// True when any part carries non-identity orientation or nonzero angular
    /// velocity (a rotated or spinning composite).
    pub(super) fn has_orientation(&self, bodies: &[SceneBody3]) -> bool {
        self.body_indices.iter().any(|&index| {
            let body = bodies[index].body;
            body.orientation != QUAT_IDENTITY || body.angular_velocity != [0.0; 3]
        })
    }

    /// Builds the composite body for the oriented solver from the part boxes
    /// and the current scene state. The root origin is reconstructed from the
    /// parts (`center - R * offset`) and the shape is rebuilt from the current
    /// part masses/materials so runtime mass/material edits are honoured.
    pub(super) fn oriented_body(
        &self,
        bodies: &[SceneBody3],
    ) -> Result<OrientedCompositeBody3D, GameplayError> {
        let mut parts = Vec::with_capacity(self.body_indices.len());
        for (&index, &offset) in self.body_indices.iter().zip(&self.offsets) {
            let part = bodies[index].body;
            parts.push(
                CompositePart::box_at(
                    offset,
                    part.half_extents,
                    part.mass,
                    part.restitution,
                    part.friction,
                )
                .map_err(|error| error.to_string())?,
            );
        }
        let first = self.first_part(bodies);
        // The stored root origin is authoritative and preserves precise f64
        // translations; part centres mirror `root + R * offset`.
        let mut body = OrientedCompositeBody3D::from_parts(parts, self.root, first.orientation)
            .map_err(|error| error.to_string())?;
        body.velocity = first.velocity;
        body.angular_velocity = first.angular_velocity;
        body.sleeping = first.sleeping;
        if !body.valid() {
            return Err("invalid 3D rigid composite state".into());
        }
        Ok(body)
    }

    /// Writes a composite body state back to its part boxes. When
    /// `rewrite_centers` is set (orientation commands) the part centres are
    /// recomputed from the root origin and the new orientation; solver results
    /// are written by [`Scene3dPhysics::publish_oriented`], which recomputes
    /// and publishes the root origin consistently with the part centres.
    fn write_body(
        &self,
        bodies: &mut [SceneBody3],
        body: &OrientedCompositeBody3D,
        rewrite_centers: bool,
    ) {
        let rotated = rewrite_centers.then(|| self.rotated_offsets(body.orientation));
        for (slot, (&index, offset)) in self.body_indices.iter().zip(&self.offsets).enumerate() {
            let part = &mut bodies[index].body;
            part.orientation = body.orientation;
            part.angular_velocity = body.angular_velocity;
            part.velocity = body.velocity;
            part.sleeping = body.sleeping;
            if let Some(rotated) = &rotated {
                let _ = offset;
                part.center = std::array::from_fn(|axis| body.center[axis] + rotated[slot][axis]);
            }
        }
    }

    /// Root origin, shared velocity and sleeping state. The root origin is the
    /// mean of `part.center - R * local_offset`, which reduces exactly to the
    /// historical unrotated projection `part.center - offset` for identity
    /// composites.
    pub(super) fn state(&self, at: impl Fn(usize) -> ObbBody3D) -> ([f64; 3], [f64; 3], bool) {
        let mut center = [0.0; 3];
        let mut velocity = [0.0; 3];
        let mut sleeping = true;
        for (&index, &offset) in self.body_indices.iter().zip(&self.offsets) {
            let body = at(index);
            let rotated = quat_rotate(body.orientation, offset);
            for axis in 0..3 {
                center[axis] += body.center[axis] - rotated[axis];
                velocity[axis] += body.velocity[axis];
            }
            sleeping &= body.sleeping;
        }
        let count = self.body_indices.len() as f64;
        (
            center.map(|value| value / count),
            velocity.map(|value| value / count),
            sleeping,
        )
    }

    /// Oriented-agnostic aggregate used by the legacy solver's box view.
    pub(super) fn legacy_state(&self, at: impl Fn(usize) -> Body3D) -> ([f64; 3], [f64; 3], bool) {
        let mut center = [0.0; 3];
        let mut velocity = [0.0; 3];
        let mut sleeping = true;
        for (&index, &offset) in self.body_indices.iter().zip(&self.offsets) {
            let body = at(index);
            for axis in 0..3 {
                center[axis] += body.center[axis] - offset[axis];
                velocity[axis] += body.velocity[axis];
            }
            sleeping &= body.sleeping;
        }
        let count = self.body_indices.len() as f64;
        (
            center.map(|value| value / count),
            velocity.map(|value| value / count),
            sleeping,
        )
    }

    /// Validates the parts restored from a checkpoint (or held before a restore)
    /// against the group shape. Versions below 6 keep the legacy invariant that
    /// compounds are translation-only (identity orientation, zero angular
    /// velocity, unrotated offsets); version 6 and above accept oriented parts
    /// that share one body orientation/angular velocity and whose centres match
    /// `origin + R * local_offset`.
    pub(super) fn validate_parts(
        &self,
        bodies: &[ObbBody3D],
        version: u32,
    ) -> Result<(), GameplayError> {
        let first = bodies[self.body_indices[0]];
        let (origin, _, _) = self.state(|index| bodies[index]);
        let oriented = version >= 6;
        for (&index, &offset) in self.body_indices.iter().zip(&self.offsets) {
            let body = bodies[index];
            if body.velocity != first.velocity
                || body.sleeping != first.sleeping
                || body.mass != first.mass
                || body.friction != first.friction
                || body.restitution != first.restitution
            {
                return Err("inconsistent rigid compound state".into());
            }
            let rotated = if oriented {
                if body.orientation != first.orientation
                    || body.angular_velocity != first.angular_velocity
                {
                    return Err("inconsistent rigid compound angular state".into());
                }
                quat_rotate(body.orientation, offset)
            } else {
                if body.orientation != QUAT_IDENTITY || body.angular_velocity != [0.0; 3] {
                    return Err("unsupported rigid compound rotation".into());
                }
                offset
            };
            for axis in 0..3 {
                let scale = origin[axis]
                    .abs()
                    .max(rotated[axis].abs())
                    .max(body.center[axis].abs())
                    .max(1.);
                let roundoff = f64::EPSILON * scale * (self.body_indices.len() + 6) as f64;
                if (origin[axis] + rotated[axis] - body.center[axis]).abs() > roundoff {
                    return Err(
                        "rigid compound shape changed in checkpoint: saved body position differs from the composite root and part offsets"
                            .into(),
                    );
                }
            }
        }
        Ok(())
    }
}

impl Scene3dPhysics {
    /// Index of a dynamic composite owner when the scene is handled by the
    /// oriented solver. Legacy mixed scenes keep composites translation-only.
    fn composite_index(&self, owner: NodeId) -> Option<usize> {
        if !self.oriented_capable {
            return None;
        }
        self.groups.iter().position(|group| group.owner == owner)
    }

    fn composite_body(&self, index: usize) -> Result<OrientedCompositeBody3D, GameplayError> {
        self.groups[index].oriented_body(&self.bodies)
    }

    fn write_composite_body(
        &mut self,
        index: usize,
        body: &OrientedCompositeBody3D,
        rewrite_centers: bool,
    ) {
        let groups = &self.groups;
        let bodies = &mut self.bodies;
        groups[index].write_body(bodies, body, rewrite_centers);
    }

    /// Current angular velocity and unit root orientation for a dynamic
    /// composite in an oriented-capable scene.
    pub(super) fn composite_angular_state(&self, owner: NodeId) -> Option<([f64; 3], [f64; 4])> {
        let index = self.composite_index(owner)?;
        let first = self.groups[index].first_part(&self.bodies);
        Some((first.angular_velocity, first.orientation))
    }

    /// Sets the centre-of-mass angular velocity of a dynamic composite.
    pub(super) fn composite_set_angular_velocity(
        &mut self,
        owner: NodeId,
        angular_velocity: [f64; 3],
    ) -> Result<bool, GameplayError> {
        let Some(index) = self.composite_index(owner) else {
            return Ok(false);
        };
        let mut body = self.composite_body(index)?;
        body.set_angular_velocity(angular_velocity)
            .map_err(|error| error.to_string())?;
        self.write_composite_body(index, &body, false);
        Ok(true)
    }

    /// Adds a world-space angular impulse about the centre of mass.
    pub(super) fn composite_apply_angular_impulse(
        &mut self,
        owner: NodeId,
        impulse: [f64; 3],
    ) -> Result<bool, GameplayError> {
        let Some(index) = self.composite_index(owner) else {
            return Ok(false);
        };
        let mut body = self.composite_body(index)?;
        body.apply_angular_impulse(impulse)
            .map_err(|error| error.to_string())?;
        self.write_composite_body(index, &body, false);
        Ok(true)
    }

    /// Applies a constant world-space torque for `dt` seconds about the centre
    /// of mass.
    pub(super) fn composite_apply_torque(
        &mut self,
        owner: NodeId,
        torque: [f64; 3],
        dt: f64,
    ) -> Result<bool, GameplayError> {
        let Some(index) = self.composite_index(owner) else {
            return Ok(false);
        };
        let mut body = self.composite_body(index)?;
        body.apply_torque(torque, dt)
            .map_err(|error| error.to_string())?;
        self.write_composite_body(index, &body, false);
        Ok(true)
    }

    /// Sets a composite root orientation; the root origin stays fixed and part
    /// centres are rotated with it.
    pub(super) fn composite_set_orientation(
        &mut self,
        owner: NodeId,
        orientation: [f64; 4],
    ) -> Result<bool, GameplayError> {
        let Some(index) = self.composite_index(owner) else {
            return Ok(false);
        };
        let mut body = self.composite_body(index)?;
        body.set_orientation(orientation)
            .map_err(|error| error.to_string())?;
        self.write_composite_body(index, &body, true);
        Ok(true)
    }

    /// Applies a world-space linear impulse at `point`, producing linear motion
    /// of the centre of mass and an angular impulse `(point - com) x impulse`.
    pub(super) fn composite_apply_impulse_at_point(
        &mut self,
        owner: NodeId,
        impulse: [f64; 3],
        point: [f64; 3],
    ) -> Result<bool, GameplayError> {
        let Some(index) = self.composite_index(owner) else {
            return Ok(false);
        };
        let mut body = self.composite_body(index)?;
        body.apply_impulse_at_point(impulse, point)
            .map_err(|error| error.to_string())?;
        self.write_composite_body(index, &body, false);
        Ok(true)
    }

    /// Rejects rotated dynamic composites in legacy-only scenes (an
    /// unconvertible triangle mesh), whose compound solver cannot rotate a
    /// rigid assembly. Scenes with no mesh or a representable mesh (including
    /// mesh+joint scenes) are oriented-capable and accept rotated composites.
    pub(super) fn check_rotated_composites_supported(&self) -> Result<(), GameplayError> {
        if self.oriented_capable {
            return Ok(());
        }
        if self
            .groups
            .iter()
            .any(|group| group.has_orientation(&self.bodies))
        {
            return Err(
                "rotated 3D rigid composites require an oriented scene (a mesh-free scene or a representable triangle mesh)"
                    .into(),
            );
        }
        Ok(())
    }

    /// Advances the scene along a static oriented triangle mesh: composites,
    /// single boxes, capsules and spheres resolve exact triangle contacts and
    /// conservative mesh CCD together with their oriented pair contacts against
    /// the scene's static composites/boxes/capsules/spheres, then publishes
    /// root poses and part states.
    pub(super) fn step_oriented_mesh(
        &mut self,
        scene: &mut SceneGraph,
        gravity: [f64; 3],
        dt: f64,
        iterations: usize,
    ) -> Result<(), GameplayError> {
        let mut composites = Vec::with_capacity(self.groups.len());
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
        for capsule in &mut capsules {
            if !capsule.sync_orientation_from_axis() {
                return Err("invalid 3D capsule state".into());
            }
        }
        let statics = CompositeStatics3D {
            composites: &[],
            obbs: &self.statics,
            capsules: &self.capsule_statics,
            spheres: &self.sphere_statics,
        };
        {
            let mesh = self
                .oriented_mesh
                .as_ref()
                .ok_or("missing oriented triangle mesh")?;
            let mut packed = CompositeBodies3D {
                composites: &mut composites,
                obbs: &mut boxes,
                capsules: &mut capsules,
                spheres: &mut spheres,
            };
            step_oriented_scene_with_mesh_3d_ccd(
                &mut packed,
                &statics,
                mesh,
                gravity,
                dt,
                iterations,
            )
            .map_err(|error| error.to_string())?;
        }
        self.publish_oriented(scene, boxes, spheres, capsules, composites)?;
        self.oriented_ever = true;
        self.mesh_oriented_ever = true;
        Ok(())
    }

    /// Advances composites together with dynamic/static boxes, capsules and
    /// spheres using the composite-inclusive oriented solver, then publishes
    /// root poses and part states.
    pub(super) fn step_oriented_composites(
        &mut self,
        scene: &mut SceneGraph,
        gravity: [f64; 3],
        dt: f64,
        iterations: usize,
    ) -> Result<(), GameplayError> {
        let mut composites = Vec::with_capacity(self.groups.len());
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
        // orientation from the mutated axis before the composite world (which
        // derives a capsule's geometry from its orientation) sees them.
        for capsule in &mut capsules {
            if !capsule.sync_orientation_from_axis() {
                return Err("invalid 3D capsule state".into());
            }
        }
        let mut packed = CompositeBodies3D {
            composites: &mut composites,
            obbs: &mut boxes,
            capsules: &mut capsules,
            spheres: &mut spheres,
        };
        let statics = CompositeStatics3D {
            composites: &[],
            obbs: &self.statics,
            capsules: &self.capsule_statics,
            spheres: &self.sphere_statics,
        };
        step_oriented_composites_3d_ccd(&mut packed, &statics, gravity, dt, iterations)
            .map_err(|error| error.to_string())?;
        self.publish_oriented(scene, boxes, spheres, capsules, composites)?;
        self.oriented_ever = true;
        Ok(())
    }
}
