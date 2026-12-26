//! Checkpoint capture, restore and scene-position validation for
//! `Scene3dPhysics`: exact f64 dynamic state, versioned layouts (v1-v10),
//! composite roots, joint/mesh/extended-composite layout gating and tamper
//! rejection.
use super::*;

/// Staged dynamic state of one extended composite restored from a v10 wire.
#[derive(Clone, Copy, Debug)]
struct ExtendedRestoreState {
    orientation: [f64; 4],
    velocity: [f64; 3],
    angular_velocity: [f64; 3],
    sleeping: bool,
    mass: f64,
    friction: f64,
    restitution: f64,
}

impl Scene3dPhysics {
    /// Preserve exact centres, velocities, angular state, sleep, mass and
    /// material by owner.
    ///
    /// Version 10 is written when the checkpoint carries extended composite
    /// dynamic state: any dynamic composite with a capsule part or non-identity
    /// local part rotation, or a legacy dynamic composite mixed with such
    /// extended state. It stores the same dynamic records as v6-v9: legacy box
    /// composite parts stay per-part records in `bodies`, and an extended
    /// dynamic composite is one `bodies` record whose parts are its world part
    /// centres and world part orientations (`root + R * local_offset`,
    /// `R * local_orientation`) with the shared centre-of-mass
    /// velocity/angular velocity/sleeping flag, plus exact `composite_roots`
    /// (including the exact root orientation). The parts' shapes, local offsets
    /// and local rotations remain scene data. Static composites, including
    /// capsule/rotated static colliders, are scene data with no checkpoint
    /// records: a scene whose only extended parts are static keeps its
    /// historical dynamic layout (v1 when it has no dynamic state, otherwise
    /// the box/sphere/capsule layout). Root scale is scene data: v10 stores the
    /// world part centres/orientations produced by the scaled local offsets, so
    /// restoring against a scene whose root scale changed rejects the mismatch
    /// as a changed compound shape. Version 9 is written for a mesh scene with
    /// joints that entered oriented
    /// joint+mesh mode (an oriented joint tick ran, an angular/orientation
    /// command succeeded, a weld/hinge frame or authored oriented state required
    /// it, or a v9 save was restored). It stores the same dynamic records as
    /// v6-v8 (angular velocity and exact orientation bits for boxes, spheres,
    /// capsules and composite parts plus exact `composite_roots`); the static
    /// triangle mesh and the joint descriptors are scene data, not checkpoint
    /// records. Legacy v1-v5 saves of mesh+joint scenes restore on the
    /// historical legacy-mixed layout; v8 requires a mesh-free joint scene and
    /// v7 requires a jointless mesh scene.
    /// Version 8 is written for a mesh-free scene with joints that entered
    /// oriented joint mode (an oriented-joint tick ran, an angular/orientation
    /// command succeeded, a weld/hinge frame or authored oriented state
    /// required it, or a v8 save was restored). It stores the same dynamic
    /// records as v6/v7 (angular velocity and exact orientation bits for boxes,
    /// spheres, capsules and composite parts plus exact `composite_roots`); the
    /// joint descriptors themselves are scene components and are rebuilt from
    /// the scene, not stored in the checkpoint. Legacy v1-v6 saves of joint
    /// scenes restore on the historical legacy-mixed path; v6 is accepted on a
    /// joint scene only with an identity/rest legacy layout. Version 7 is
    /// written for a scene with a representable static triangle mesh that
    /// entered oriented mesh mode (an oriented mesh tick ran, an
    /// angular/orientation command was accepted, the authored state is oriented
    /// or a v7 save was restored). It stores the same dynamic records as v6
    /// (angular velocity and exact orientation bits for boxes, spheres,
    /// capsules and composite parts plus exact `composite_roots`); the static
    /// triangle mesh has no checkpoint records because it is scene data. Legacy
    /// v1-v5 saves of mesh scenes restore on the historical legacy-mixed layout
    /// instead, and v6 requires a mesh-free scene.
    /// Version 6 is written for a mesh-free scene with dynamic composites that
    /// entered composite-oriented mode (accepted a composite angular command,
    /// restored a v6 save) or carries an oriented/spinning composite; it stores
    /// angular velocity and exact orientation bits for composite parts as well
    /// as boxes, spheres and capsules, plus the exact f64 root origin of every
    /// dynamic composite in `composite_roots`. Version 5 is written for a composite-free
    /// scene that entered capsule-oriented mode (accepted a capsule angular
    /// command, restored a v5 save) or carries an oriented/spinning capsule; it
    /// stores angular velocity and exact orientation bits for capsules as well
    /// as boxes and spheres. A scene that entered box-oriented mode (ran the
    /// oriented solver, accepted a box angular command or restored a v4 save) or
    /// carries an oriented/spinning box is written as version 4 (boxes and
    /// spheres; identity composites and vertical capsules have no composite/
    /// capsule angular records, though composite part records carry the legacy
    /// identity/zero angular fields required for box records). Otherwise
    /// checkpoints containing dynamic spheres are version 3; box-only,
    /// capsule-only or identity-composite-only checkpoints stay version 2; empty
    /// physics is version 1. Legacy versions 1-5 are still accepted by
    /// [`Scene3dPhysics::restore`].
    /// # Errors
    /// Rejects unidentifiable bodies and invalid solver state.
    #[allow(clippy::too_many_lines)]
    pub fn checkpoint(
        &self,
        identify: impl Fn(NodeId) -> Option<ObjectId>,
    ) -> Result<Scene3dPhysicsCheckpoint, GameplayError> {
        let box_angular = self.oriented_ever
            || self.bodies.iter().any(|entry| {
                entry.body.orientation != QUAT_IDENTITY || entry.body.angular_velocity != [0.0; 3]
            });
        let capsule_angular = self.capsule_oriented_ever
            || self.capsules.iter().any(|entry| {
                entry.body.orientation != QUAT_IDENTITY
                    || entry.body.angular_velocity != [0.0; 3]
                    || entry.body.axis != [0.0, 1.0, 0.0]
            });
        let composite_angular = !self.groups.is_empty()
            && (self.composite_oriented_ever
                || self
                    .groups
                    .iter()
                    .any(|group| group.has_orientation(&self.bodies)));
        let mesh_oriented =
            self.mesh_available() && self.mesh_oriented_ever && self.joints.is_empty();
        let joint_oriented =
            self.oriented_capable && !self.joints.is_empty() && self.joint_oriented_ever;
        let joint_mesh_oriented = joint_oriented && self.mesh_available();
        let joint_mesh_free = joint_oriented && self.triangles.is_empty();
        let extended = self.composite_parts_extended;
        let version = if self.bodies.is_empty()
            && self.spheres.is_empty()
            && self.capsules.is_empty()
            && self.groups.iter().all(|group| !group.is_extended())
        {
            1
        } else if extended {
            10
        } else if joint_mesh_oriented {
            9
        } else if joint_mesh_free {
            8
        } else if mesh_oriented {
            7
        } else if composite_angular {
            6
        } else if capsule_angular {
            5
        } else if box_angular {
            4
        } else if self.spheres.is_empty() {
            2
        } else {
            3
        };
        let mut bodies = body_checkpoint::capture(
            version,
            self.bodies.iter().map(|b| (b.owner, b.body)),
            &identify,
        )?;
        // Extended dynamic composites: one record per composite owner with one
        // motion per part (world part centre/orientation, shared COM velocity,
        // angular velocity and sleeping flag). Merged with the legacy body
        // records and sorted by owner identity for a deterministic wire order.
        let mut extended_motions = Vec::new();
        for group in &self.groups {
            if !group.is_extended() {
                continue;
            }
            // Capture from the authoritative group state (no reconstruction
            // roundoff): restore writes these same root/orientation bits back,
            // so v10 capture/restore is bit-idempotent.
            for state in &group.extended_parts {
                let local =
                    physics::oriented_3d::quat_rotate(group.orientation, state.local_offset);
                let center = std::array::from_fn(|axis| group.root[axis] + local[axis]);
                let orientation =
                    physics::oriented_3d::quat_mul(group.orientation, state.local_orientation);
                extended_motions.push((
                    group.owner,
                    body_checkpoint::PartMotion {
                        center,
                        velocity: group.velocity,
                        angular_velocity: group.angular_velocity,
                        orientation,
                        mass: state.mass,
                        friction: state.friction,
                        restitution: state.restitution,
                        sleeping: group.sleeping,
                    },
                ));
            }
        }
        if !extended_motions.is_empty() {
            bodies.extend(body_checkpoint::capture(
                version,
                extended_motions.into_iter(),
                &identify,
            )?);
            bodies.sort_by(|left, right| {
                body_checkpoint::record_owner(left)
                    .0
                    .cmp(&body_checkpoint::record_owner(right).0)
            });
        }
        let spheres = body_checkpoint::capture(
            version,
            self.spheres.iter().map(|b| (b.owner, b.body)),
            &identify,
        )?;
        let capsules = body_checkpoint::capture(
            version,
            self.capsules.iter().map(|b| (b.owner, b.body)),
            &identify,
        )?;
        let mut composite_roots = Vec::new();
        if matches!(version, 6..=10) {
            // Composite part centres are `root + R * offset`; storing the exact
            // root bits keeps precise f64 roots and deterministic continuation
            // free of reconstruction roundoff.
            let mut roots = BTreeMap::new();
            for group in &self.groups {
                let owner = identify(group.owner).ok_or("unidentified physics body")?;
                let orientation = group
                    .is_extended()
                    .then(|| group.orientation.map(f64::to_bits));
                if roots
                    .insert(owner.clone(), (group.root.map(f64::to_bits), orientation))
                    .is_some()
                {
                    return Err("duplicate rigid body identity".into());
                }
            }
            composite_roots = roots
                .into_iter()
                .map(
                    |(owner, (root, orientation))| Scene3dCompositeRootCheckpoint {
                        owner,
                        root,
                        orientation,
                    },
                )
                .collect();
        }
        Ok(Scene3dPhysicsCheckpoint {
            version,
            bodies,
            spheres,
            capsules,
            composite_roots,
        })
    }

    /// Stage all owners before committing. Legacy v1 saves use the rebuilt
    /// scene positions and their stored f32 velocity and sleeping state.
    /// Version 2 exact saves omit angular state and restore spheres with zero
    /// angular velocity and identity orientation. Version 3 restores the exact
    /// angular velocity and orientation bits of every dynamic sphere.
    /// Version 4 additionally restores exact angular velocity and orientation
    /// bits for every dynamic box; v1-v3 records restore boxes with zero
    /// angular velocity and the orientation read from the rebuilt scene.
    /// Version 5 additionally restores exact angular velocity and orientation
    /// bits for every dynamic capsule; v1-v4 records restore capsules with zero
    /// angular velocity and the orientation/axis read from the rebuilt scene.
    /// Version 6 additionally restores exact angular velocity and orientation
    /// bits for every dynamic composite part and the exact root origin from
    /// `composite_roots`; those roots must be finite, unique, cover every
    /// composite owner and be consistent with the restored part centres, and a
    /// v6 restore into a scene without composites is rejected. v1-v5 records
    /// keep composites on the legacy translation-only layout (identity
    /// orientation, zero angular velocity, unrotated part offsets) and reject
    /// stray `composite_roots`; their root origin is reconstructed from the
    /// part centres. Version 7 is the oriented triangle-mesh layout: it requires
    /// a scene with a convertible triangle mesh, no joints and oriented mesh
    /// capability, carries the same dynamic records and `composite_roots` rules
    /// as v6 (empty composite roots are allowed when the scene has no dynamic
    /// composites), and enters sticky oriented-mesh mode. v1-v5 saves of mesh
    /// scenes restore on the historical legacy-mixed layout (v6 is rejected for
    /// mesh scenes because round-20 mesh scenes were legacy-mixed and could
    /// never produce v6). Version 8 is the mesh-free oriented joint layout: it
    /// requires a mesh-free oriented-capable scene with at least one joint,
    /// carries the same dynamic records and `composite_roots` rules as v7
    /// (empty composite roots allowed), and enters sticky oriented-joint mode;
    /// v8 is rejected on mesh-free jointless scenes and on mesh scenes. Version
    /// 9 is the oriented joint+mesh layout: it requires an oriented-capable
    /// scene with a convertible triangle mesh and at least one joint, carries
    /// the same dynamic records/`composite_roots` rules as v8, and enters
    /// sticky oriented-joint mode; v9 is rejected on mesh-free scenes and on
    /// jointless mesh scenes. Version 10 is the extended composite layout: it
    /// requires a scene with dynamic extended composite state (a capsule or
    /// locally rotated part in a dynamic composite, or a dynamic composite
    /// mixed with extended state), stores the same dynamic records and
    /// `composite_roots` rules as v6-v9 (each extended dynamic composite is one
    /// `bodies` record with one motion per part: world part centre, world part
    /// orientation, shared centre-of-mass velocity, angular velocity and
    /// sleeping flag), and enters the scene's oriented mode (oriented joint
    /// when joints are present, oriented mesh for a jointless mesh scene,
    /// composite-oriented otherwise). Static-only extended colliders are scene
    /// data: they add no records, keep the historical empty/dynamic layout (v1
    /// when the scene has no dynamic state), and are rejected on a v10 wire by
    /// the dynamic-record count. A v10 wire on a scene without extended dynamic
    /// state is a layout mismatch; v1-v9 wires restore on a scene with extended
    /// dynamic state only when its dynamic state is empty (empty v1 on a
    /// static-only extended scene). v1-v6 saves of joint scenes restore on the
    /// historical legacy-mixed layout (the documented upgrade route from
    /// legacy saves; oriented joint features are not simulated until an
    /// angular command or oriented tick upgrades the layout); a v6 wire on a
    /// joint scene is accepted only when all dynamic records are identity/rest
    /// (the only v6 layout a legacy joint scene can produce) so the restore
    /// stays legacy and idempotent. Rotated dynamic composites are rejected when the rebuilt
    /// scene is legacy-only (a mesh scene with an unconvertible triangle mesh,
    /// or an unconvertible mesh scene).
    /// # Errors
    /// Rejects invalid versions, values, identities and shape counts.
    /// Version/layout mismatches (v10 without extended composite dynamic state
    /// or v1-v9 on a non-empty extended composite scene, v9 without an oriented
    /// joint+mesh scene, v8 without a mesh-free oriented joint scene, v7
    /// without a jointless oriented mesh scene, v6 with a triangle-mesh scene,
    /// oriented v6 on a joint scene) are rejected before owner resolution. Historical v1-v5 joint saves
    /// restore on the legacy layout even when the current scene's joints carry
    /// oriented features (weld frames, hinge limits/motors); that migration
    /// path is the documented upgrade route from legacy saves and continues on
    /// the legacy v3-v5 layout until an angular command or oriented tick
    /// upgrades it.
    #[allow(clippy::too_many_lines)]
    pub fn restore(
        &mut self,
        checkpoint: &Scene3dPhysicsCheckpoint,
        resolve: impl Fn(&ObjectId) -> Option<NodeId>,
    ) -> Result<(), GameplayError> {
        // Reject version/layout mismatches before resolving owners: a v7 wire
        // restored into a mesh-free (or joint/unconvertible-mesh) scene must
        // fail for the layout reason even when the resolve mapping is stale or
        // the records do not match the rebuilt scene.
        let version = checkpoint.version;
        let has_mesh = !self.triangles.is_empty();
        let has_joints = !self.joints.is_empty();
        let extended = self.composite_parts_extended;
        let has_dynamic_state = !self.bodies.is_empty()
            || !self.spheres.is_empty()
            || !self.capsules.is_empty()
            || self.groups.iter().any(CompositeGroup::is_extended);
        // Extended composite layout gates: v10 is the only layout that can
        // describe dynamic capsule/locally-rotated composite parts, and v10 is
        // only accepted on a scene that still has extended dynamic parts.
        // Static-only extended colliders are scene data and write no records.
        // A historical v1-v9 wire restored into an extended composite scene
        // (with dynamic state) is a layout mismatch; an empty v1 wire still
        // restores into a static-only extended scene.
        if version == 10 && !extended {
            return Err("rigid body checkpoint layout mismatch".into());
        }
        if version < 10 && extended && has_dynamic_state {
            return Err("rigid body checkpoint layout mismatch".into());
        }
        if version == 9 && (!self.oriented_capable || !self.mesh_available() || !has_joints) {
            return Err(
                "oriented joint mesh checkpoint requires an oriented joint+mesh scene".into(),
            );
        }
        if version == 8 && (!self.oriented_capable || has_mesh || !has_joints) {
            return Err("oriented joint checkpoint requires an oriented joint scene".into());
        }
        if version == 7 && (!self.oriented_capable || !self.mesh_available() || has_joints) {
            return Err("oriented triangle-mesh checkpoint requires an oriented mesh scene".into());
        }
        if version == 6 && has_mesh {
            return Err("rigid body checkpoint layout mismatch".into());
        }
        // Partition `bodies` records: extended composite owners are staged
        // here for v10; everything else goes through the legacy/box body
        // preparation. Owner resolution errors keep the historical message and
        // happen before any state is committed.
        let mut body_records: Vec<body_checkpoint::Record<3>> = Vec::new();
        let mut extended_records: Vec<(usize, body_checkpoint::Record<3>)> = Vec::new();
        for record in &checkpoint.bodies {
            let owner = body_checkpoint::record_owner(record);
            // Unresolved owners stay in `body_records` so `prepare` reports its
            // historical unresolved/count errors in the original order.
            if let Some(node) = resolve(owner)
                && let Some(index) = self
                    .groups
                    .iter()
                    .position(|group| group.owner == node && group.is_extended())
            {
                extended_records.push((index, record.clone()));
            } else {
                body_records.push(record.clone());
            }
        }
        let bodies = body_checkpoint::prepare(
            checkpoint.version,
            &body_records,
            self.bodies.iter().map(|b| (b.owner, b.body)),
            &resolve,
        )?;
        let spheres = body_checkpoint::prepare(
            checkpoint.version,
            &checkpoint.spheres,
            self.spheres.iter().map(|b| (b.owner, b.body)),
            &resolve,
        )?;
        let capsules = body_checkpoint::prepare(
            checkpoint.version,
            &checkpoint.capsules,
            self.capsules.iter().map(|b| (b.owner, b.body)),
            &resolve,
        )?;
        // On a joint scene a v6 wire can only describe the legacy identity/rest
        // layout that legacy joint scenes could write; an oriented v6 record
        // belongs to a non-joint or oriented-mesh scene and is rejected here so
        // the legacy path never simulates rotated state. This layout gate runs
        // before compound part validation and owner-side checks.
        if version == 6 && has_joints {
            let oriented =
                bodies.iter().any(|body| {
                    body.orientation != QUAT_IDENTITY || body.angular_velocity != [0.0; 3]
                }) || spheres.iter().any(|body| {
                    body.orientation != QUAT_IDENTITY || body.angular_velocity != [0.0; 3]
                }) || capsules.iter().any(|body| {
                    body.orientation != QUAT_IDENTITY || body.angular_velocity != [0.0; 3]
                });
            if oriented {
                return Err("rigid body checkpoint layout mismatch".into());
            }
        }
        for group in &self.groups {
            group.validate_parts(&bodies, version)?;
        }
        if !self.oriented_capable
            && self.groups.iter().any(|group| {
                group.body_indices.iter().any(|&index| {
                    bodies[index].orientation != QUAT_IDENTITY
                        || bodies[index].angular_velocity != [0.0; 3]
                })
            })
        {
            return Err(
                "rotated 3D rigid composites require an oriented scene (a mesh-free scene or a representable triangle mesh)"
                    .into(),
            );
        }
        // Versions 6-10 store the exact composite root origin; versions 1-5
        // keep the historical reconstruction from part centres.
        let mut restored_roots: Vec<[f64; 3]> = Vec::with_capacity(self.groups.len());
        let mut restored_root_orientations: Vec<Option<[f64; 4]>> =
            Vec::with_capacity(self.groups.len());
        if matches!(version, 6..=10) {
            if version == 6 && self.groups.is_empty() {
                return Err("rigid body checkpoint layout mismatch".into());
            }
            let mut roots = BTreeMap::new();
            for record in &checkpoint.composite_roots {
                let node = resolve(&record.owner).ok_or("unresolved physics owner")?;
                let root = record.root.map(f64::from_bits);
                if !root
                    .iter()
                    .all(|value| value.is_finite() && (*value as f32).is_finite())
                {
                    return Err("invalid rigid body checkpoint state".into());
                }
                let orientation = match record.orientation {
                    Some(bits) => {
                        let values = bits.map(f64::from_bits);
                        if !values
                            .iter()
                            .all(|value| value.is_finite() && (*value as f32).is_finite())
                        {
                            return Err("invalid rigid body checkpoint state".into());
                        }
                        let normalized = physics::oriented_3d::quat_normalize(values)
                            .ok_or("invalid rigid body checkpoint state")?;
                        if quat_angle_between(values, normalized) > 1e-6 {
                            return Err("invalid rigid body checkpoint state".into());
                        }
                        Some(values)
                    }
                    None => None,
                };
                if roots.insert(node, (root, orientation)).is_some() {
                    return Err("missing or duplicate physics owner".into());
                }
            }
            if roots.len() != self.groups.len() {
                return Err("rigid body checkpoint count mismatch".into());
            }
            for group in &self.groups {
                let (root, root_orientation) = *roots
                    .get(&group.owner)
                    .ok_or("missing or duplicate physics owner")?;
                if group.is_extended() {
                    // Extended roots carry their exact body orientation; part
                    // frames are validated against root + orientation below.
                    let orientation =
                        root_orientation.ok_or("rigid body checkpoint layout mismatch")?;
                    restored_roots.push(root);
                    restored_root_orientations.push(Some(orientation));
                    continue;
                }
                if root_orientation.is_some() {
                    return Err("rigid body checkpoint layout mismatch".into());
                }
                let scale = root
                    .iter()
                    .chain(group.offsets.iter().flatten())
                    .fold(1.0_f64, |best, value| best.max(value.abs()));
                let tolerance = f64::EPSILON * scale * (group.body_indices.len() + 8) as f64 * 64.0;
                for (&index, &offset) in group.body_indices.iter().zip(&group.offsets) {
                    let part = bodies[index];
                    let rotated = physics::oriented_3d::quat_rotate(part.orientation, offset);
                    for axis in 0..3 {
                        let expected = root[axis] + rotated[axis];
                        if (part.center[axis] - expected).abs() > tolerance {
                            return Err(
                        "rigid compound shape changed in checkpoint: saved body position differs from the composite root and part offsets"
                            .into(),
                    );
                        }
                    }
                }
                restored_roots.push(root);
                restored_root_orientations.push(None);
            }
        } else if !checkpoint.composite_roots.is_empty() {
            return Err("rigid body checkpoint layout mismatch".into());
        }
        // Extended composite part records: every extended group needs exactly
        // one v10 record with one motion per part. The composite root
        // orientation is authoritative; each part's world frame must match
        // `center = root + R * local_offset` and `orientation = R *
        // local_orientation`; parts share the composite's centre-of-mass
        // velocity, angular velocity, sleeping flag and (like legacy compound
        // parts) mass/material.
        let mut restored_extended: Vec<Option<ExtendedRestoreState>> =
            vec![None; self.groups.len()];
        for (group_index, record) in &extended_records {
            if restored_extended[*group_index].is_some() {
                return Err("missing or duplicate physics owner".into());
            }
            let group = &self.groups[*group_index];
            let body_checkpoint::SavedBody::Exact { parts, .. } = record else {
                return Err("rigid body checkpoint layout mismatch".into());
            };
            if version != 10 || parts.len() != group.extended_parts.len() || parts.is_empty() {
                return Err("rigid body checkpoint layout mismatch".into());
            }
            let root = restored_roots[*group_index];
            let body_orientation = restored_root_orientations[*group_index]
                .ok_or("rigid body checkpoint layout mismatch")?;
            let mut state: Option<ExtendedRestoreState> = None;
            let mut scale = root
                .iter()
                .chain(
                    group
                        .extended_parts
                        .iter()
                        .flat_map(|part| part.local_offset.iter()),
                )
                .fold(1.0_f64, |best, value| best.max(value.abs()));
            for (motion, part) in parts.iter().zip(&group.extended_parts) {
                motion.validate()?;
                let (Some(angular), Some(part_orientation)) =
                    (motion.angular_velocity, motion.orientation)
                else {
                    return Err("rigid body checkpoint layout mismatch".into());
                };
                let center = motion.center.map(f64::from_bits);
                let velocity = motion.velocity.map(f64::from_bits);
                let angular_velocity = angular.map(f64::from_bits);
                let world_orientation = part_orientation.map(f64::from_bits);
                let mass = f64::from_bits(motion.mass);
                let friction = f64::from_bits(motion.friction);
                let restitution = f64::from_bits(motion.restitution);
                scale = scale.max(
                    center
                        .iter()
                        .fold(0.0_f64, |best, value| best.max(value.abs())),
                );
                let expected_orientation =
                    physics::oriented_3d::quat_mul(body_orientation, part.local_orientation);
                if quat_angle_between(world_orientation, expected_orientation) > 1e-4 {
                    return Err("inconsistent rigid compound angular state".into());
                }
                match state {
                    None => {
                        state = Some(ExtendedRestoreState {
                            orientation: body_orientation,
                            velocity,
                            angular_velocity,
                            sleeping: motion.sleeping,
                            mass,
                            friction,
                            restitution,
                        });
                    }
                    Some(first) => {
                        if first.velocity != velocity
                            || first.sleeping != motion.sleeping
                            || first.mass != mass
                            || first.friction != friction
                            || first.restitution != restitution
                        {
                            return Err("inconsistent rigid compound state".into());
                        }
                        if first.angular_velocity != angular_velocity {
                            return Err("inconsistent rigid compound angular state".into());
                        }
                    }
                }
                let rotated =
                    physics::oriented_3d::quat_rotate(body_orientation, part.local_offset);
                let tolerance = f64::EPSILON * scale * (parts.len() + 8) as f64 * 64.0;
                for axis in 0..3 {
                    let expected = root[axis] + rotated[axis];
                    if (center[axis] - expected).abs() > tolerance {
                        return Err(
                            "rigid compound shape changed in checkpoint: saved body position differs from the composite root and part offsets"
                                .into(),
                        );
                    }
                }
            }
            restored_extended[*group_index] = state;
        }
        for (index, group) in self.groups.iter().enumerate() {
            if group.is_extended() && restored_extended[index].is_none() {
                return Err("rigid body checkpoint count mismatch".into());
            }
        }
        for (target, body) in self.bodies.iter_mut().zip(bodies) {
            target.body = body;
        }
        for (target, body) in self.spheres.iter_mut().zip(spheres) {
            target.body = body;
        }
        for (target, body) in self.capsules.iter_mut().zip(capsules) {
            target.body = body;
        }
        // Keep v4/v5 decoding idempotent: restoring a v4/v5 save means that
        // angular layout is part of this solver's checkpoint contract even when
        // the encoded state is axis-aligned and at rest.
        if matches!(version, 6..=10) {
            for (index, (group, root)) in self.groups.iter_mut().zip(restored_roots).enumerate() {
                group.root = root;
                if let Some(state) = restored_extended[index].take() {
                    group.orientation = state.orientation;
                    group.velocity = state.velocity;
                    group.angular_velocity = state.angular_velocity;
                    group.sleeping = state.sleeping;
                    for part in &mut group.extended_parts {
                        part.mass = state.mass;
                        part.friction = state.friction;
                        part.restitution = state.restitution;
                    }
                }
            }
        } else {
            let roots = self
                .groups
                .iter()
                .map(|group| group.state(|index| self.bodies[index].body).0)
                .collect::<Vec<_>>();
            for (group, root) in self.groups.iter_mut().zip(roots) {
                group.root = root;
            }
        }
        self.oriented_ever = checkpoint.version >= 4;
        if version == 10 {
            // Extended composites are always oriented; keep the sticky layout
            // flags for families present and the scene's joint/mesh routing.
            self.capsule_oriented_ever = !self.capsules.is_empty();
            self.composite_oriented_ever = !self.groups.is_empty();
            self.mesh_oriented_ever = self.mesh_available() && self.joints.is_empty();
            self.joint_oriented_ever = !self.joints.is_empty();
        } else if version == 8 || version == 9 {
            // v8/v9 enter sticky oriented-joint mode (mesh-free / joint+mesh).
            // Only families present in the save keep their sticky layout flags,
            // so removing the joints on a later rebind does not invent an empty
            // capsule/composite layout.
            self.capsule_oriented_ever = !self.capsules.is_empty();
            self.composite_oriented_ever = !self.groups.is_empty();
            self.mesh_oriented_ever = false;
            self.joint_oriented_ever = true;
        } else if version == 7 {
            // v7 enters sticky oriented-mesh mode. Only families present in the
            // mesh save keep their sticky layout flags, so removing the mesh on
            // a later rebind does not invent an empty capsule/composite layout.
            self.capsule_oriented_ever = !self.capsules.is_empty();
            self.composite_oriented_ever = !self.groups.is_empty();
            self.mesh_oriented_ever = true;
            self.joint_oriented_ever = false;
        } else {
            self.capsule_oriented_ever = checkpoint.version >= 5;
            self.composite_oriented_ever = checkpoint.version >= 6;
            // Legacy v1-v6 saves of joint scenes, legacy v1-v5 mesh saves and
            // plain saves stay off the oriented mesh/joint paths.
            self.mesh_oriented_ever = false;
            self.joint_oriented_ever = false;
        }
        // Historical/legacy layout restores keep the migration route: a moving
        // support tick must not silently opt the scene into oriented joint mode
        // until a command, oriented tick or rebind upgrades it.
        self.legacy_migration = !self.use_oriented_step();
        Ok(())
    }

    /// Verify both participants of a scene save after staging solver state.
    /// Standalone solver rollback may legitimately precede a scene rewind.
    /// Box, capsule and composite-part orientations must match the published
    /// scene rotation within f32 publishing precision; a composite root origin
    /// is reconstructed from its part centres and checked like a body centre.
    /// # Errors
    /// Rejects a missing owner, foreign scene, different published centre or an
    /// orientation that does not match the published scene rotation.
    pub fn validate_scene_positions(&self, scene: &SceneGraph) -> Result<(), GameplayError> {
        self.ensure_scene(scene)?;
        let singles = &self.bodies[..self.single_boxes()];
        for entry in singles {
            body_checkpoint::check_position(scene, entry.owner, entry.body.center)?;
            let expected = build::orientation_3d(scene.local(entry.owner)?.rotation)?;
            if quat_angle_between(entry.body.orientation, expected) > SCENE_ROTATION_TOLERANCE {
                return Err("saved body orientation differs from the scene transform".into());
            }
        }
        for entry in &self.capsules {
            body_checkpoint::check_position(scene, entry.owner, entry.body.center)?;
            let expected = build::orientation_3d(scene.local(entry.owner)?.rotation)?;
            if quat_angle_between(entry.body.orientation, expected) > SCENE_ROTATION_TOLERANCE {
                return Err("saved body orientation differs from the scene transform".into());
            }
        }
        let spheres = self.spheres.iter().map(|s| (s.owner, s.body.center));
        for (owner, center) in spheres {
            body_checkpoint::check_position(scene, owner, center)?;
        }
        for group in &self.groups {
            if group.is_extended() {
                body_checkpoint::check_position(scene, group.owner, group.root)?;
                let expected_orientation =
                    build::orientation_3d(scene.local(group.owner)?.rotation)?;
                if quat_angle_between(group.orientation, expected_orientation)
                    > SCENE_ROTATION_TOLERANCE
                {
                    return Err(
                        "saved composite orientation differs from the scene transform".into(),
                    );
                }
                continue;
            }
            let expected_orientation = build::orientation_3d(scene.local(group.owner)?.rotation)?;
            for &index in &group.body_indices {
                if quat_angle_between(self.bodies[index].body.orientation, expected_orientation)
                    > SCENE_ROTATION_TOLERANCE
                {
                    return Err(
                        "saved composite orientation differs from the scene transform".into(),
                    );
                }
            }
            // The root origin is authoritative. Ordinary scene roots are f32;
            // precise roots keep f64 bits (a restore reconstructs the root from
            // part centres, so a small roundoff band is accepted for them).
            let expected_origin = scene.local_translation_f64(group.owner)?.to_array();
            let scale = expected_origin
                .iter()
                .chain(group.root.iter())
                .fold(1.0_f64, |best, value| best.max(value.abs()));
            let tolerance = if scene.precise_translation_bits(group.owner)?.is_some() {
                f64::EPSILON * scale * (group.body_indices.len() + 8) as f64 * 64.0
            } else {
                f64::from(f32::EPSILON) * scale * 2.0
            };
            if (0..3).any(|axis| (group.root[axis] - expected_origin[axis]).abs() > tolerance) {
                return Err("saved body position differs from the scene transform".into());
            }
            let center_tolerance =
                f64::EPSILON * scale * (group.body_indices.len() + 8) as f64 * 64.0;
            for (&index, &offset) in group.body_indices.iter().zip(&group.offsets) {
                let part = self.bodies[index].body;
                let rotated = physics::oriented_3d::quat_rotate(part.orientation, offset);
                for axis in 0..3 {
                    let expected = group.root[axis] + rotated[axis];
                    if (part.center[axis] - expected).abs() > center_tolerance {
                        return Err(
                            "saved rigid compound shape differs from the scene transform".into(),
                        );
                    }
                }
            }
        }
        Ok(())
    }

    /// Current centre, velocity and sleeping state for a dynamic body.
    #[must_use]
    pub fn body_state(&self, owner: NodeId) -> Option<([f64; 3], [f64; 3], bool)> {
        self.bodies
            .iter()
            .find(|body| body.owner == owner)
            .map(|body| (body.body.center, body.body.velocity, body.body.sleeping))
            .or_else(|| {
                // Extended composites keep no part boxes; report their root
                // origin/motion as the body state (legacy composites report
                // their first part box).
                self.groups
                    .iter()
                    .find(|group| group.owner == owner && group.is_extended())
                    .map(|group| (group.root, group.velocity, group.sleeping))
            })
    }

    /// Root origin, centre-of-mass velocity and sleeping state for a dynamic
    /// composite. The root origin is the authoritative body-frame origin: the
    /// scene root translation for built/synchronised composites, the published
    /// root after a step or restore, and the current root after `set_translation`
    /// or an orientation command (part offsets rotate around it).
    #[must_use]
    pub fn composite_state(&self, owner: NodeId) -> Option<([f64; 3], [f64; 3], bool)> {
        let group = self.groups.iter().find(|group| group.owner == owner)?;
        if group.is_extended() {
            return Some((group.root, group.velocity, group.sleeping));
        }
        let (_, velocity, sleeping) = group.state(|i| self.bodies[i].body);
        Some((group.root, velocity, sleeping))
    }

    /// Current centre, velocity and sleeping state for a dynamic capsule.
    #[must_use]
    pub fn capsule_state(&self, owner: NodeId) -> Option<([f64; 3], [f64; 3], bool)> {
        self.capsules
            .iter()
            .find(|capsule| capsule.owner == owner)
            .map(|capsule| {
                (
                    capsule.body.center,
                    capsule.body.velocity,
                    capsule.body.sleeping,
                )
            })
    }

    /// Current centre, velocity and sleeping state for a dynamic sphere.
    #[must_use]
    pub fn sphere_state(&self, owner: NodeId) -> Option<([f64; 3], [f64; 3], bool)> {
        self.spheres
            .iter()
            .find(|sphere| sphere.owner == owner)
            .map(|sphere| {
                (
                    sphere.body.center,
                    sphere.body.velocity,
                    sphere.body.sleeping,
                )
            })
    }

    /// Copies authored/edited root translations into the solver before a step
    /// and re-reads each box's, capsule's and dynamic composite's authored
    /// rotation as its orientation (and a capsule's symmetry axis from that
    /// rotation) while keeping angular velocity. Composite part centres follow
    /// the new root rotation and offsets; rotating a composite in a legacy-only
    /// scene (an unconvertible triangle mesh) is rejected because that solver
    /// cannot rotate a compound. In a mesh or joint scene a non-identity
    /// authored orientation enters sticky oriented (joint+)mesh mode. Sphere
    /// angular state is
    /// owned by the solver and is not read from the scene here; use the angular
    /// commands to change it.
    /// # Errors
    /// Rejects a scene-generation mismatch, missing owners, non-finite
    /// transforms or a rotated dynamic composite in a legacy-only scene.
    pub fn sync_from_scene(&mut self, scene: &SceneGraph) -> Result<(), GameplayError> {
        self.ensure_scene(scene)?;
        let mut centers =
            Vec::with_capacity(self.bodies.len() + self.spheres.len() + self.capsules.len());
        let mut box_orientations = Vec::with_capacity(self.single_boxes());
        for entry in &self.bodies[..self.single_boxes()] {
            centers.push(scene.local_translation_f64(entry.owner)?);
            box_orientations.push(build::orientation_3d(scene.local(entry.owner)?.rotation)?);
        }
        let mut group_origins = Vec::with_capacity(self.groups.len());
        let mut group_orientations = Vec::with_capacity(self.groups.len());
        for group in &self.groups {
            let origin = scene.local_translation_f64(group.owner)?;
            centers.push(origin);
            group_origins.push(origin.to_array());
            let orientation = build::orientation_3d(scene.local(group.owner)?.rotation)?;
            if !self.oriented_capable && orientation != QUAT_IDENTITY {
                return Err(
                    "rotated 3D rigid composites require an oriented scene (a mesh-free scene or a representable triangle mesh)"
                        .into(),
                );
            }
            group_orientations.push(orientation);
        }
        for entry in &self.spheres {
            centers.push(scene.local_translation_f64(entry.owner)?);
        }
        let mut capsule_orientations = Vec::with_capacity(self.capsules.len());
        for entry in &self.capsules {
            centers.push(scene.local_translation_f64(entry.owner)?);
            capsule_orientations.push(build::orientation_3d(scene.local(entry.owner)?.rotation)?);
        }
        let oriented_edit = box_orientations
            .iter()
            .chain(&group_orientations)
            .chain(&capsule_orientations)
            .any(|orientation| *orientation != QUAT_IDENTITY);
        let singles = self.single_boxes();
        let mut positions = centers.into_iter();
        for ((entry, pos), orientation) in self.bodies[..singles]
            .iter_mut()
            .zip(positions.by_ref())
            .zip(box_orientations)
        {
            entry.body.center = pos.to_array();
            entry.body.orientation = orientation;
        }
        for ((group, origin), orientation) in self
            .groups
            .iter_mut()
            .zip(group_origins)
            .zip(group_orientations)
        {
            let _ = positions.next();
            group.root = origin;
            if group.is_extended() {
                // Extended groups keep no part boxes: the root origin and root
                // orientation are the whole authored pose (part local offsets
                // and local rotations are scene data).
                group.orientation = orientation;
                continue;
            }
            let rotated_offsets: Vec<[f64; 3]> = group
                .offsets
                .iter()
                .map(|&offset| physics::oriented_3d::quat_rotate(orientation, offset))
                .collect();
            for (&i, &offset) in group.body_indices.iter().zip(&rotated_offsets) {
                let part = &mut self.bodies[i].body;
                part.center = std::array::from_fn(|axis| origin[axis] + offset[axis]);
                part.orientation = orientation;
            }
        }
        for (entry, pos) in self.spheres.iter_mut().zip(positions.by_ref()) {
            entry.body.center = pos.to_array();
        }
        for ((entry, pos), orientation) in self
            .capsules
            .iter_mut()
            .zip(positions)
            .zip(capsule_orientations)
        {
            entry.body.center = pos.to_array();
            entry.body.orientation = orientation;
            entry.body.axis = build::capsule_axis(orientation);
        }
        if oriented_edit {
            self.enter_oriented_mode();
        }
        Ok(())
    }

    pub(super) fn single_boxes(&self) -> usize {
        // Single boxes always occupy the front of `bodies`; legacy composite
        // parts are appended after them in group order. Extended groups keep no
        // part boxes, so the boundary is the smallest legacy part index (or all
        // bodies when every group is extended).
        self.groups
            .iter()
            .filter_map(|group| group.body_indices.first().copied())
            .min()
            .unwrap_or(self.bodies.len())
    }
}
