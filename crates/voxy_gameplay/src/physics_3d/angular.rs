//! Angular commands and queries for dynamic boxes, capsules, composites and
//! spheres.
//!
//! Dynamic boxes, capsules, composites and spheres in oriented scenes carry
//! angular state. Boxes integrate orientation with solid-cuboid inertia,
//! capsules with solid-capsule inertia (their symmetry axis is the rotated
//! local `+Y`), dynamic composites with parallel-axis inertia about their
//! centre of mass (the root rotation orients the assembly and off-centre
//! impulses act through the full 3x3 inverse inertia), and spheres through the
//! shared angular pipeline. Static bodies and boxes/capsules/composites in
//! legacy-only scenes (a triangle mesh that cannot form a valid bounded mesh)
//! stay translation-only: angular commands return `Ok(false)` for them and
//! [`Scene3dPhysics::angular_state`] returns `None`. Any scene with no mesh or
//! a convertible mesh is oriented-capable (including identity/rest legacy joint
//! scenes): angular queries report the stored (identity/zero) angular state and
//! a successful angular command enters sticky oriented mode (oriented joint
//! mode for joint scenes), upgrading the next tick and checkpoint. Restored
//! legacy v1-v6 joint saves on a convertible mesh keep their stored
//! translation-only state and checkpoint layout until an angular command or
//! oriented tick upgrades them.
//! Commands validate their inputs before checking the owner and wake a sleeping
//! body. A successful box, capsule or composite angular command enters sticky
//! oriented mode for the solver lifetime: the next tick uses the oriented solver
//! (so an orientation reset back to identity is published to the scene) and
//! checkpoints keep the v4/v5/v6 layout (v7 when a representable triangle mesh
//! is present, v8 for mesh-free oriented joint scenes, v9 for oriented
//! joint+mesh scenes).
//!
//! Joint scenes differ by path: any joint scene with a convertible triangle
//! mesh (or no mesh) runs the oriented joint solver once oriented joint mode is
//! active, where box/capsule/composite angular commands are accepted (entering
//! oriented joint mode) and a weld (`Fixed`) locks the relative orientation of
//! its endpoints, including a merged sphere. In the legacy mixed path (old
//! identity/rest joint saves and identity/rest mesh+joint scenes with
//! legacy-compatible joints) boxes, capsules and composites stay
//! translation-only and a sphere merged into a spring-free rigid link stays
//! rotation-locked. Oriented joint features (non-axis-aligned weld frames,
//! hinge limits/motors/non-vertical axes) are simulated against mesh contacts
//! on a convertible mesh; only an unconvertible mesh scene rejects them, at
//! preflight/build, instead of silently ignoring them.

use super::Scene3dPhysics;
use crate::GameplayError;
use physics::oriented_3d::{ObbBody3D, quat_normalize};
use physics::oriented_capsule_3d::OrientedCapsuleBody3D;
use voxy_scene::NodeId;

impl Scene3dPhysics {
    /// Index of a dynamic single box that owns `owner`, when the scene is
    /// handled by the oriented box solver. Composites and legacy-only scenes
    /// keep boxes translation-only.
    fn angular_box_index(&self, owner: NodeId) -> Option<usize> {
        if !self.oriented_capable {
            return None;
        }
        self.bodies[..self.single_boxes()]
            .iter()
            .position(|entry| entry.owner == owner)
    }

    /// Index of a dynamic capsule that owns `owner`, when the scene is handled
    /// by the oriented solver. Legacy-only scenes keep capsules translation-only.
    fn angular_capsule_index(&self, owner: NodeId) -> Option<usize> {
        if !self.oriented_capable {
            return None;
        }
        self.capsules.iter().position(|entry| entry.owner == owner)
    }

    /// Current angular velocity and unit orientation for a dynamic box,
    /// capsule, composite or sphere. Returns `None` for unknown owners, static
    /// bodies and translation-only shapes (boxes/capsules/composites in
    /// legacy-only scenes that run the legacy solver). For a composite the orientation is
    /// the unit root rotation and angular velocity is about the centre of mass.
    #[must_use]
    pub fn angular_state(&self, owner: NodeId) -> Option<([f64; 3], [f64; 4])> {
        if let Some(index) = self.angular_box_index(owner) {
            let body = self.bodies[index].body;
            return Some((body.angular_velocity, body.orientation));
        }
        if let Some(state) = self.composite_angular_state(owner) {
            return Some(state);
        }
        if let Some(index) = self.angular_capsule_index(owner) {
            let body = self.capsules[index].body;
            return Some((body.angular_velocity, body.orientation));
        }
        self.spheres
            .iter()
            .find(|entry| entry.owner == owner)
            .map(|entry| entry.body.angular_state())
    }

    /// Sets the world-frame angular velocity (radians per second) of a dynamic
    /// box, capsule, composite or sphere and wakes it. For a composite this is
    /// the angular velocity about the centre of mass. Returns `Ok(false)`
    /// without changing anything for unknown owners and for translation-only
    /// shapes.
    /// # Errors
    /// Rejects non-finite angular velocity.
    pub fn set_angular_velocity(
        &mut self,
        owner: NodeId,
        angular_velocity: [f64; 3],
    ) -> Result<bool, GameplayError> {
        if !angular_velocity.iter().all(|value| value.is_finite()) {
            return Err("invalid 3D body angular velocity".into());
        }
        if let Some(index) = self.angular_box_index(owner) {
            self.bodies[index]
                .body
                .set_angular_velocity(angular_velocity)
                .map_err(|error| GameplayError::from(error.to_string()))?;
            self.oriented_ever = true;
            self.enter_oriented_mode();
            return Ok(true);
        }
        if self.composite_set_angular_velocity(owner, angular_velocity)? {
            self.oriented_ever = true;
            self.enter_oriented_mode();
            self.composite_oriented_ever = true;
            return Ok(true);
        }
        if let Some(index) = self.angular_capsule_index(owner) {
            self.capsules[index]
                .body
                .set_angular_velocity(angular_velocity)
                .map_err(|error| GameplayError::from(error.to_string()))?;
            self.oriented_ever = true;
            self.enter_oriented_mode();
            self.capsule_oriented_ever = true;
            return Ok(true);
        }
        let Some(entry) = self.spheres.iter_mut().find(|entry| entry.owner == owner) else {
            return Ok(false);
        };
        entry
            .body
            .set_angular_velocity(angular_velocity)
            .map_err(|error| error.to_string())?;
        Ok(true)
    }

    /// Adds a world-space angular impulse (kg m^2/s) about the centre of mass of
    /// a dynamic box, capsule, composite or sphere and wakes it. Returns
    /// `Ok(false)` without changing anything for unknown owners and for
    /// translation-only shapes.
    /// # Errors
    /// Rejects non-finite impulses.
    pub fn apply_angular_impulse(
        &mut self,
        owner: NodeId,
        impulse: [f64; 3],
    ) -> Result<bool, GameplayError> {
        if !impulse.iter().all(|value| value.is_finite()) {
            return Err("invalid 3D body angular impulse".into());
        }
        if let Some(index) = self.angular_box_index(owner) {
            self.bodies[index]
                .body
                .apply_angular_impulse(impulse)
                .map_err(|error| GameplayError::from(error.to_string()))?;
            self.oriented_ever = true;
            self.enter_oriented_mode();
            return Ok(true);
        }
        if self.composite_apply_angular_impulse(owner, impulse)? {
            self.oriented_ever = true;
            self.enter_oriented_mode();
            self.composite_oriented_ever = true;
            return Ok(true);
        }
        if let Some(index) = self.angular_capsule_index(owner) {
            self.capsules[index]
                .body
                .apply_angular_impulse(impulse)
                .map_err(|error| GameplayError::from(error.to_string()))?;
            self.oriented_ever = true;
            self.enter_oriented_mode();
            self.capsule_oriented_ever = true;
            return Ok(true);
        }
        let Some(entry) = self.spheres.iter_mut().find(|entry| entry.owner == owner) else {
            return Ok(false);
        };
        entry
            .body
            .apply_angular_impulse(impulse)
            .map_err(|error| error.to_string())?;
        Ok(true)
    }

    /// Applies a constant world-space torque (N m) to a dynamic box, capsule,
    /// composite or sphere for `dt` seconds as one angular impulse
    /// (`delta omega = I^-1 torque dt`), waking it. For a composite the torque
    /// acts about the centre of mass and uses the full world inverse inertia.
    /// The orientation advances on the next tick. Returns `Ok(false)` without
    /// changing anything for unknown owners and translation-only shapes.
    /// # Errors
    /// Rejects non-finite torque, non-positive or non-finite `dt` and
    /// unrepresentable impulse magnitudes.
    pub fn apply_torque(
        &mut self,
        owner: NodeId,
        torque: [f64; 3],
        dt: f64,
    ) -> Result<bool, GameplayError> {
        if !torque.iter().all(|value| value.is_finite())
            || !dt.is_finite()
            || dt <= 0.0
            || !torque.iter().all(|value| (value * dt).is_finite())
        {
            return Err("invalid 3D body torque or duration".into());
        }
        if let Some(index) = self.angular_box_index(owner) {
            self.bodies[index]
                .body
                .apply_torque(torque, dt)
                .map_err(|error| GameplayError::from(error.to_string()))?;
            self.oriented_ever = true;
            self.enter_oriented_mode();
            return Ok(true);
        }
        if self.composite_apply_torque(owner, torque, dt)? {
            self.oriented_ever = true;
            self.enter_oriented_mode();
            self.composite_oriented_ever = true;
            return Ok(true);
        }
        if let Some(index) = self.angular_capsule_index(owner) {
            self.capsules[index]
                .body
                .apply_torque(torque, dt)
                .map_err(|error| GameplayError::from(error.to_string()))?;
            self.oriented_ever = true;
            self.enter_oriented_mode();
            self.capsule_oriented_ever = true;
            return Ok(true);
        }
        let Some(entry) = self.spheres.iter_mut().find(|entry| entry.owner == owner) else {
            return Ok(false);
        };
        entry
            .body
            .apply_torque(torque, dt)
            .map_err(|error| error.to_string())?;
        Ok(true)
    }

    /// Sets a dynamic box, capsule, composite or sphere orientation from a
    /// finite non-zero quaternion `[x, y, z, w]`, normalizes it to unit length
    /// and wakes the body. A composite's root origin stays fixed and its part
    /// offsets rotate with the new assembly orientation. Returns `Ok(false)`
    /// without changing anything for unknown owners and translation-only
    /// shapes. The scene rotation is published on the next step.
    /// # Errors
    /// Rejects non-finite or zero quaternions.
    pub fn set_orientation(
        &mut self,
        owner: NodeId,
        orientation: [f64; 4],
    ) -> Result<bool, GameplayError> {
        if quat_normalize(orientation).is_none() {
            return Err("invalid 3D body orientation".into());
        }
        if let Some(index) = self.angular_box_index(owner) {
            self.bodies[index]
                .body
                .set_orientation(orientation)
                .map_err(|error| GameplayError::from(error.to_string()))?;
            // An orientation command (including a reset back to identity) is an
            // explicit oriented-box state: keep the oriented solver and v4
            // checkpoint layout sticky so the reset orientation is published,
            // validated and round-tripped instead of leaving a stale scene
            // rotation behind on the legacy path.
            self.oriented_ever = true;
            self.enter_oriented_mode();
            return Ok(true);
        }
        if self.composite_set_orientation(owner, orientation)? {
            // A composite orientation command (including a reset back to
            // identity) is explicit oriented-composite state: keep the oriented
            // solver and v6 checkpoint layout sticky so the reset orientation is
            // published, validated and round-tripped.
            self.oriented_ever = true;
            self.enter_oriented_mode();
            self.composite_oriented_ever = true;
            return Ok(true);
        }
        if let Some(index) = self.angular_capsule_index(owner) {
            self.capsules[index]
                .body
                .set_orientation(orientation)
                .map_err(|error| GameplayError::from(error.to_string()))?;
            // A capsule orientation command (including a reset back to
            // identity) is explicit oriented-capsule state: keep the oriented
            // solver and v5 checkpoint layout sticky so the reset axis is
            // published, validated and round-tripped.
            self.oriented_ever = true;
            self.enter_oriented_mode();
            self.capsule_oriented_ever = true;
            return Ok(true);
        }
        let Some(entry) = self.spheres.iter_mut().find(|entry| entry.owner == owner) else {
            return Ok(false);
        };
        entry
            .body
            .set_orientation(orientation)
            .map_err(|error| error.to_string())?;
        Ok(true)
    }

    /// Adds a linear impulse `[kg m/s]` at world-space `point` to a dynamic box,
    /// capsule, composite or sphere in an oriented scene, producing both the
    /// linear velocity change and the angular impulse
    /// `(point - centre of mass) x impulse` about the centre of mass, and wakes
    /// it. Box inertia is the solid-cuboid tensor, capsule inertia the
    /// solid-capsule tensor and composite inertia the parallel-axis tensor about
    /// the composite centre of mass, so an off-centre hit spins the body. For a
    /// composite `point` is compared with the world centre of mass, not the root
    /// origin. Returns `Ok(false)` without changing anything for unknown owners,
    /// static bodies and translation-only shapes (boxes/capsules/composites in
    /// legacy-only scenes).
    /// # Errors
    /// Rejects non-finite impulses or points and unrepresentable resulting
    /// linear or angular velocity.
    pub fn apply_impulse_at_point(
        &mut self,
        owner: NodeId,
        impulse: [f64; 3],
        point: [f64; 3],
    ) -> Result<bool, GameplayError> {
        if !impulse.iter().all(|value| value.is_finite())
            || !point.iter().all(|value| value.is_finite())
        {
            return Err("invalid 3D body impulse or point".into());
        }
        if let Some(index) = self.angular_box_index(owner) {
            let body: &mut ObbBody3D = &mut self.bodies[index].body;
            body.apply_impulse_at_point(impulse, point)
                .map_err(|error| GameplayError::from(error.to_string()))?;
            self.oriented_ever = true;
            self.enter_oriented_mode();
            return Ok(true);
        }
        if self.composite_apply_impulse_at_point(owner, impulse, point)? {
            self.oriented_ever = true;
            self.enter_oriented_mode();
            self.composite_oriented_ever = true;
            return Ok(true);
        }
        if let Some(index) = self.angular_capsule_index(owner) {
            let body: &mut OrientedCapsuleBody3D = &mut self.capsules[index].body;
            body.apply_impulse_at_point(impulse, point)
                .map_err(|error| GameplayError::from(error.to_string()))?;
            self.oriented_ever = true;
            self.enter_oriented_mode();
            self.capsule_oriented_ever = true;
            return Ok(true);
        }
        let Some(entry) = self.spheres.iter_mut().find(|entry| entry.owner == owner) else {
            return Ok(false);
        };
        let body = &mut entry.body;
        let arm = std::array::from_fn(|axis| point[axis] - body.center[axis]);
        let angular_impulse = physics::math::cross(arm, impulse);
        let inverse_inertia = body.inverse_inertia();
        let velocity: [f64; 3] =
            std::array::from_fn(|axis| body.velocity[axis] + impulse[axis] / body.mass);
        let angular_velocity: [f64; 3] = std::array::from_fn(|axis| {
            body.angular_velocity[axis] + angular_impulse[axis] * inverse_inertia
        });
        if !velocity.iter().all(|value| value.is_finite())
            || !angular_velocity.iter().all(|value| value.is_finite())
        {
            return Err("3D body impulse overflow".into());
        }
        body.velocity = velocity;
        body.angular_velocity = angular_velocity;
        body.sleeping = false;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics_3d::Scene3dPhysicsCheckpoint;
    use crate::{
        CompositePart3D, PhysicsJoint, PhysicsJointKind, RigidBody3D, RigidCapsule3D,
        RigidComposite3D, RigidSphere3D, StaticBody3D, StaticCapsule3D, StaticSphere3D,
        body_transform_3d,
    };
    use glam::{DVec3, Quat, Vec3};
    use voxy_scene::{ObjectId, SceneGraph};

    fn floor(scene: &mut SceneGraph) -> NodeId {
        let node = scene
            .spawn(None, body_transform_3d([0.0, -0.5, 0.0]))
            .unwrap();
        scene
            .insert_component(
                node,
                StaticBody3D {
                    size: [40.0, 1.0, 40.0],
                    restitution: 0.0,
                    friction: 0.8,
                },
            )
            .unwrap();
        node
    }

    fn sphere(
        scene: &mut SceneGraph,
        center: [f32; 3],
        radius: f32,
        mass: f32,
        friction: f32,
    ) -> NodeId {
        let node = scene.spawn(None, body_transform_3d(center)).unwrap();
        scene
            .insert_component(
                node,
                RigidSphere3D {
                    radius,
                    mass,
                    restitution: 0.0,
                    friction,
                },
            )
            .unwrap();
        node
    }

    fn box_body(scene: &mut SceneGraph, center: [f32; 3]) -> NodeId {
        let node = scene.spawn(None, body_transform_3d(center)).unwrap();
        scene
            .insert_component(
                node,
                RigidBody3D {
                    size: [1.0; 3],
                    mass: 1.0,
                    restitution: 0.0,
                    friction: 0.6,
                },
            )
            .unwrap();
        node
    }

    fn capsule(scene: &mut SceneGraph, center: [f32; 3]) -> NodeId {
        let node = scene.spawn(None, body_transform_3d(center)).unwrap();
        scene
            .insert_component(
                node,
                RigidCapsule3D {
                    radius: 0.25,
                    half_height: 0.5,
                    mass: 1.0,
                    restitution: 0.0,
                    friction: 0.6,
                },
            )
            .unwrap();
        node
    }

    fn composite(scene: &mut SceneGraph, center: [f32; 3]) -> NodeId {
        let node = scene.spawn(None, body_transform_3d(center)).unwrap();
        scene
            .insert_component(
                node,
                RigidComposite3D {
                    parts: vec![CompositePart3D {
                        center: [0.0; 3],
                        size: [1.0; 3],
                        ..Default::default()
                    }],
                    mass: 1.0,
                    restitution: 0.0,
                    friction: 0.6,
                },
            )
            .unwrap();
        node
    }

    #[test]
    fn scene_angular_commands_update_sphere_state_and_reject_invalid_input() {
        let mut scene = SceneGraph::new(2);
        let ball = sphere(&mut scene, [0.0, 3.0, 0.0], 0.5, 2.0, 0.5);
        let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
        let inertia = physics::sphere_3d::solid_sphere_inertia(2.0, 0.5);
        assert!((inertia - 0.2).abs() < 1e-15);
        assert_eq!(physics.angular_state(ball).unwrap().0, [0.0; 3]);
        assert_eq!(physics.angular_state(ball).unwrap().1, [0.0, 0.0, 0.0, 1.0]);
        // torque * dt / inertia = [0, 0, 2 * 0.25 / 0.2]
        assert!(physics.apply_torque(ball, [0.0, 0.0, 2.0], 0.25).unwrap());
        let (omega, orientation) = physics.angular_state(ball).unwrap();
        assert!((omega[2] - 2.5).abs() < 1e-12, "{omega:?}");
        assert_eq!(orientation, [0.0, 0.0, 0.0, 1.0]);
        // angular impulse 0.4 / 0.2 = 2 rad/s about Y
        assert!(
            physics
                .apply_angular_impulse(ball, [0.0, 0.4, 0.0])
                .unwrap()
        );
        let (omega, _) = physics.angular_state(ball).unwrap();
        assert!((omega[1] - 2.0).abs() < 1e-12, "{omega:?}");
        assert!(physics.set_angular_velocity(ball, [1.0, 0.0, 0.0]).unwrap());
        assert_eq!(physics.angular_state(ball).unwrap().0, [1.0, 0.0, 0.0]);
        assert!(physics.set_orientation(ball, [0.0, 0.0, 2.0, 0.0]).unwrap());
        assert_eq!(physics.angular_state(ball).unwrap().1, [0.0, 0.0, 1.0, 0.0]);
        let before = (physics.sphere_state(ball), physics.angular_state(ball));
        for result in [
            physics.apply_torque(ball, [f64::NAN, 0.0, 0.0], 0.1),
            physics.apply_torque(ball, [1.0, 0.0, 0.0], 0.0),
            physics.apply_torque(ball, [1.0, 0.0, 0.0], -0.1),
            physics.apply_torque(ball, [1.0, 0.0, 0.0], f64::INFINITY),
            physics.apply_angular_impulse(ball, [0.0, f64::INFINITY, 0.0]),
            physics.set_angular_velocity(ball, [f64::NAN, 0.0, 0.0]),
            physics.set_orientation(ball, [0.0, 0.0, 0.0, 0.0]),
            physics.set_orientation(ball, [f64::NAN, 0.0, 0.0, 1.0]),
        ] {
            assert!(result.is_err());
        }
        assert_eq!(
            (physics.sphere_state(ball), physics.angular_state(ball)),
            before
        );
        // Commands wake a sleeping sphere.
        assert!(physics.set_sleeping(ball, true));
        assert!(physics.is_sleeping(ball).unwrap());
        assert!(
            physics
                .apply_angular_impulse(ball, [0.0, 0.0, 0.2])
                .unwrap()
        );
        assert!(!physics.is_sleeping(ball).unwrap());
        assert!(!physics.sphere_state(ball).unwrap().2);
        // Input validation happens before owner lookup.
        assert!(
            physics
                .apply_torque(ball, [f64::INFINITY, 0.0, 0.0], 0.1)
                .is_err()
        );
    }

    #[test]
    fn torque_spins_a_scene_sphere_and_publishes_its_rotation() {
        let mut scene = SceneGraph::new(1);
        let ball = sphere(&mut scene, [0.0, 3.0, 0.0], 0.5, 2.0, 0.5);
        let mut physics = Scene3dPhysics::build(&scene, 2).unwrap();
        // Solid sphere inertia 2/5 * 2 * 0.5^2 = 0.2. Torque 2 N m for 0.5 s
        // gives angular speed 5 rad/s; one 0.2 s tick turns it by 1 rad.
        assert!(physics.apply_torque(ball, [0.0, 0.0, 2.0], 0.5).unwrap());
        physics.step(&mut scene, [0.0; 3], 0.2, 8).unwrap();
        let (omega, orientation) = physics.angular_state(ball).unwrap();
        assert!((omega[2] - 5.0).abs() < 1e-12, "{omega:?}");
        assert!(
            (orientation[2] - 0.5_f64.sin()).abs() < 1e-9,
            "{orientation:?}"
        );
        assert!(
            (orientation[3] - 0.5_f64.cos()).abs() < 1e-9,
            "{orientation:?}"
        );
        let local = scene.local(ball).unwrap();
        assert_eq!(local.translation, Vec3::new(0.0, 3.0, 0.0));
        assert!(
            local
                .rotation
                .angle_between(Quat::from_rotation_z(1.0))
                .abs()
                < 1e-5,
            "{local:?}"
        );
        assert_eq!(physics.sphere_state(ball).unwrap().0, [0.0, 3.0, 0.0]);
        physics.validate_scene_positions(&scene).unwrap();
    }

    #[test]
    fn angular_commands_reject_translation_only_shapes_and_unknown_owners() {
        let mut scene = SceneGraph::new(6);
        let box_owner = box_body(&mut scene, [0.0, 2.0, 0.0]);
        let capsule_owner = capsule(&mut scene, [2.0, 2.0, 0.0]);
        let composite_owner = composite(&mut scene, [4.0, 2.0, 0.0]);
        // An unconvertible (degenerate) triangle mesh keeps the scene on the
        // legacy-only path: boxes, capsules and composites stay translation-only
        // there.
        let mesh = scene
            .spawn(None, body_transform_3d([0.0, 0.0, -50.0]))
            .unwrap();
        scene
            .insert_component(
                mesh,
                crate::TriangleMesh3D {
                    triangles: vec![[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]]],
                },
            )
            .unwrap();
        let static_owner = scene
            .spawn(None, body_transform_3d([6.0, 2.0, 0.0]))
            .unwrap();
        scene
            .insert_component(
                static_owner,
                StaticSphere3D {
                    radius: 0.5,
                    restitution: 0.0,
                    friction: 0.5,
                },
            )
            .unwrap();
        let mut physics = Scene3dPhysics::build(&scene, 8).unwrap();
        let ghost = {
            let mut other = SceneGraph::new(1);
            other.spawn(None, body_transform_3d([0.0; 3])).unwrap()
        };
        for owner in [
            box_owner,
            capsule_owner,
            composite_owner,
            static_owner,
            ghost,
        ] {
            assert!(physics.angular_state(owner).is_none());
            assert!(
                !physics
                    .set_angular_velocity(owner, [1.0, 0.0, 0.0])
                    .unwrap(),
                "owner {owner:?}"
            );
            assert!(
                !physics
                    .apply_angular_impulse(owner, [1.0, 0.0, 0.0])
                    .unwrap()
            );
            assert!(!physics.apply_torque(owner, [1.0, 0.0, 0.0], 0.1).unwrap());
            assert!(
                !physics
                    .set_orientation(owner, [0.0, 0.0, 0.5, 0.5])
                    .unwrap()
            );
        }
        physics
            .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .unwrap();
        for owner in [box_owner, capsule_owner, composite_owner] {
            assert_eq!(scene.local(owner).unwrap().rotation, Quat::IDENTITY);
        }
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn rotated_bodies_capsules_and_composites_are_read_at_build() {
        let rotation = Quat::from_rotation_z(0.5);
        for (kind, expect_ok) in [
            ("sphere", true),
            ("static_sphere", true),
            ("box", true),
            ("static_box", true),
            ("capsule", true),
            ("static_capsule", true),
            ("composite", true),
            ("static_composite", true),
        ] {
            let mut scene = SceneGraph::new(2);
            let node = match kind {
                "sphere" => sphere(&mut scene, [0.0, 2.0, 0.0], 0.5, 1.0, 0.5),
                "static_sphere" => {
                    let node = scene
                        .spawn(None, body_transform_3d([0.0, 2.0, 0.0]))
                        .unwrap();
                    scene
                        .insert_component(
                            node,
                            StaticSphere3D {
                                radius: 0.5,
                                restitution: 0.0,
                                friction: 0.5,
                            },
                        )
                        .unwrap();
                    node
                }
                "box" => box_body(&mut scene, [0.0, 2.0, 0.0]),
                "static_box" => {
                    let node = scene
                        .spawn(None, body_transform_3d([0.0, 2.0, 0.0]))
                        .unwrap();
                    scene
                        .insert_component(
                            node,
                            StaticBody3D {
                                size: [1.0; 3],
                                restitution: 0.0,
                                friction: 0.5,
                            },
                        )
                        .unwrap();
                    node
                }
                "capsule" => capsule(&mut scene, [0.0, 2.0, 0.0]),
                "static_capsule" => {
                    let node = scene
                        .spawn(None, body_transform_3d([0.0, 2.0, 0.0]))
                        .unwrap();
                    scene
                        .insert_component(
                            node,
                            StaticCapsule3D {
                                radius: 0.25,
                                half_height: 0.5,
                                restitution: 0.0,
                                friction: 0.5,
                            },
                        )
                        .unwrap();
                    node
                }
                "static_composite" => {
                    let node = scene
                        .spawn(None, body_transform_3d([0.0, 2.0, 0.0]))
                        .unwrap();
                    scene
                        .insert_component(
                            node,
                            crate::CompositeCollider3D {
                                parts: vec![crate::CompositePart3D {
                                    center: [0.0; 3],
                                    size: [1.0; 3],
                                    ..Default::default()
                                }],
                            },
                        )
                        .unwrap();
                    node
                }
                _ => composite(&mut scene, [0.0, 2.0, 0.0]),
            };
            let mut local = scene.local(node).unwrap();
            local.rotation = rotation;
            scene.set_local(node, local).unwrap();
            let built = Scene3dPhysics::build(&scene, 4);
            assert_eq!(built.is_ok(), expect_ok, "{kind}");
            if matches!(kind, "sphere" | "box" | "capsule" | "composite") {
                let mut physics = built.unwrap();
                let (omega, orientation) = physics.angular_state(node).unwrap();
                assert_eq!(omega, [0.0; 3]);
                let expected = rotation.normalize().to_array().map(f64::from);
                assert!(
                    orientation
                        .iter()
                        .zip(expected)
                        .all(|(a, b)| (a - b).abs() < 1e-6),
                    "{orientation:?}"
                );
                // A resting sphere, box, capsule or composite keeps its
                // authored rotation untouched.
                let before = scene.local(node).unwrap();
                physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 8).unwrap();
                assert_eq!(scene.local(node).unwrap(), before);
            }
        }
    }

    #[test]
    fn rolling_sphere_publishes_orientation_and_rebuilds_from_the_scene() {
        let mut scene = SceneGraph::new(2);
        let ground = floor(&mut scene);
        let ball = sphere(&mut scene, [0.0, 0.5, 0.0], 0.5, 1.0, 0.8);
        let mut physics = Scene3dPhysics::build(&scene, 4).unwrap();
        assert!(physics.set_linear_velocity(ball, [3.0, 0.0, 0.0]).unwrap());
        for _ in 0..40 {
            physics
                .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
                .unwrap();
        }
        let (center, velocity, sleeping) = physics.sphere_state(ball).unwrap();
        let (omega, orientation) = physics.angular_state(ball).unwrap();
        assert!(velocity[0] > 0.5 && velocity[0] < 3.0, "{velocity:?}");
        assert!(omega[2] < -0.5, "{omega:?}");
        assert!(center[0] > 0.3, "{center:?}");
        assert!(!sleeping);
        let slip = velocity[0] + omega[2] * 0.5;
        assert!(slip.abs() < 0.05, "slip={slip}");
        let local = scene.local(ball).unwrap();
        assert!(
            local.rotation.angle_between(Quat::IDENTITY).abs() > 0.1,
            "{local:?}"
        );
        let published = Quat::from_xyzw(
            orientation[0] as f32,
            orientation[1] as f32,
            orientation[2] as f32,
            orientation[3] as f32,
        )
        .normalize();
        assert!(
            local.rotation.angle_between(published).abs() < 1e-5,
            "{local:?} {orientation:?}"
        );
        assert_eq!(
            local.translation,
            Vec3::from_array(center.map(|v| v as f32))
        );
        assert_eq!(scene.local(ground).unwrap().rotation, Quat::IDENTITY);
        physics.validate_scene_positions(&scene).unwrap();
        // A rebuilt solver reads the published rotation as its orientation.
        let rebuilt = Scene3dPhysics::build(&scene, 4).unwrap();
        let (_, rebuilt_orientation) = rebuilt.angular_state(ball).unwrap();
        let raw = local.rotation.to_array().map(f64::from);
        let length = raw.iter().map(|value| value * value).sum::<f64>().sqrt();
        let expected = raw.map(|value| value / length);
        let dot = rebuilt_orientation
            .iter()
            .zip(expected)
            .map(|(a, b)| a * b)
            .sum::<f64>()
            .abs();
        assert!(
            (dot - 1.0).abs() < 1e-9,
            "{rebuilt_orientation:?} {expected:?}"
        );
        // Checkpoint continuation stays exact even though the scene rotation
        // is rounded to f32.
        let identity = |node: NodeId| (node == ball).then(|| ObjectId("ball".into()));
        let saved = physics.checkpoint(identity).unwrap();
        let wire = serde_json::to_value(&saved).unwrap();
        assert_eq!(wire["version"], 3);
        let part = &wire["spheres"][0]["parts"][0];
        assert!(part.get("angular_velocity").is_some());
        assert!(part.get("orientation").is_some());
        let saved: Scene3dPhysicsCheckpoint = serde_json::from_value(wire).unwrap();
        let mut restored = Scene3dPhysics::build(&scene, 4).unwrap();
        restored
            .restore(&saved, |id| {
                (id == &ObjectId("ball".into())).then_some(ball)
            })
            .unwrap();
        assert_eq!(restored.angular_state(ball), physics.angular_state(ball));
        assert_eq!(restored.sphere_state(ball), physics.sphere_state(ball));
        for _ in 0..20 {
            for solver in [&mut physics, &mut restored] {
                solver
                    .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
                    .unwrap();
            }
            assert_eq!(
                physics.checkpoint(identity).unwrap(),
                restored.checkpoint(identity).unwrap()
            );
        }
    }

    #[test]
    fn precise_translation_is_preserved_when_rotation_is_published() {
        let mut scene = SceneGraph::new(1);
        let ball = sphere(&mut scene, [0.0, 2.0, 0.0], 0.5, 1.0, 0.5);
        let center = DVec3::new(100_000_000.125, 3.0, 8_000_000.75);
        scene.set_precise_translation(ball, center).unwrap();
        let mut physics = Scene3dPhysics::build(&scene, 2).unwrap();
        assert!(physics.set_angular_velocity(ball, [0.0, 0.0, 2.0]).unwrap());
        for _ in 0..5 {
            physics.step(&mut scene, [0.0; 3], 1.0 / 60.0, 4).unwrap();
        }
        assert_eq!(scene.local_translation_f64(ball).unwrap(), center);
        assert_eq!(
            scene.local_translation_f64(ball).unwrap().to_array(),
            physics.sphere_state(ball).unwrap().0
        );
        assert!(scene.precise_translation_bits(ball).unwrap().is_some());
        assert!(
            scene
                .local(ball)
                .unwrap()
                .rotation
                .angle_between(Quat::IDENTITY)
                .abs()
                > 1e-3
        );
        physics.validate_scene_positions(&scene).unwrap();
    }

    fn two_body_fixture() -> (NodeId, NodeId, Scene3dPhysics) {
        let mut scene = SceneGraph::new(2);
        let box_owner = box_body(&mut scene, [0.0, 2.0, 0.0]);
        let ball = sphere(&mut scene, [0.0, 2.0, 0.0], 0.5, 1.0, 0.8);
        let physics = Scene3dPhysics::build(&scene, 4).unwrap();
        (box_owner, ball, physics)
    }

    fn restore_wire(
        physics: &mut Scene3dPhysics,
        wire: serde_json::Value,
        box_owner: NodeId,
        ball: NodeId,
    ) -> Result<(), GameplayError> {
        let resolve = |id: &ObjectId| match id.0.as_str() {
            "box" => Some(box_owner),
            "ball" => Some(ball),
            _ => None,
        };
        physics.restore(&serde_json::from_value(wire).unwrap(), resolve)
    }

    fn checkpoint_wire(
        physics: &Scene3dPhysics,
        box_owner: NodeId,
        ball: NodeId,
    ) -> serde_json::Value {
        serde_json::to_value(
            physics
                .checkpoint(|node| {
                    if node == box_owner {
                        Some(ObjectId("box".into()))
                    } else if node == ball {
                        Some(ObjectId("ball".into()))
                    } else {
                        None
                    }
                })
                .unwrap(),
        )
        .unwrap()
    }

    fn state_of(
        physics: &Scene3dPhysics,
        box_owner: NodeId,
        ball: NodeId,
    ) -> (
        Option<([f64; 3], [f64; 3], bool)>,
        Option<([f64; 3], [f64; 3], bool)>,
        Option<([f64; 3], [f64; 4])>,
    ) {
        (
            physics.body_state(box_owner),
            physics.sphere_state(ball),
            physics.angular_state(ball),
        )
    }

    #[test]
    fn legacy_v1_and_v2_restore_zero_sphere_angular_state() {
        let (box_owner, ball, mut physics) = two_body_fixture();
        let v1 = serde_json::json!({
            "version": 1,
            "bodies": [{"owner": "box", "velocity": [1.0, 2.0, 3.0], "sleeping": true}],
            "spheres": [{"owner": "ball", "velocity": [4.0, 5.0, 6.0]}]
        });
        restore_wire(&mut physics, v1.clone(), box_owner, ball).unwrap();
        assert_eq!(physics.body_state(box_owner).unwrap().1, [1.0, 2.0, 3.0]);
        assert!(physics.is_sleeping(box_owner).unwrap());
        assert_eq!(physics.sphere_state(ball).unwrap().1, [4.0, 5.0, 6.0]);
        assert_eq!(
            physics.angular_state(ball).unwrap(),
            ([0.0; 3], [0.0, 0.0, 0.0, 1.0])
        );
        // Version 2 exact records without angular fields: a spinning state
        // captured first must be cleared.
        assert!(physics.set_angular_velocity(ball, [1.0, 2.0, 3.0]).unwrap());
        assert!(physics.set_orientation(ball, [0.0, 0.0, 2.0, 0.0]).unwrap());
        let mut wire = checkpoint_wire(&physics, box_owner, ball);
        assert_eq!(wire["version"], 3);
        wire["version"] = 2.into();
        for family in ["bodies", "spheres"] {
            for record in wire[family].as_array_mut().unwrap() {
                for part in record["parts"].as_array_mut().unwrap() {
                    let object = part.as_object_mut().unwrap();
                    object.remove("angular_velocity");
                    object.remove("orientation");
                }
            }
        }
        let v2: Scene3dPhysicsCheckpoint = serde_json::from_value(wire).unwrap();
        let resolve = |id: &ObjectId| match id.0.as_str() {
            "box" => Some(box_owner),
            "ball" => Some(ball),
            _ => None,
        };
        physics.restore(&v2, resolve).unwrap();
        assert_eq!(
            physics.angular_state(ball).unwrap(),
            ([0.0; 3], [0.0, 0.0, 0.0, 1.0])
        );
        assert_eq!(physics.sphere_state(ball).unwrap().0, [0.0, 2.0, 0.0]);
        // A legacy record for an unknown owner still fails atomically.
        let before = state_of(&physics, box_owner, ball);
        let mut bad = v1;
        bad["spheres"][0]["owner"] = "missing".into();
        assert!(restore_wire(&mut physics, bad, box_owner, ball).is_err());
        assert_eq!(state_of(&physics, box_owner, ball), before);
    }

    #[test]
    fn box_only_checkpoint_stays_version_two_without_angular_fields() {
        let mut scene = SceneGraph::new(1);
        let box_owner = box_body(&mut scene, [0.0, 2.0, 0.0]);
        let physics = Scene3dPhysics::build(&scene, 2).unwrap();
        let wire = serde_json::to_value(
            physics
                .checkpoint(|node| (node == box_owner).then(|| ObjectId("box".into())))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(wire["version"], 2);
        let part = &wire["bodies"][0]["parts"][0];
        assert!(part.get("angular_velocity").is_none());
        assert!(part.get("orientation").is_none());
    }

    #[test]
    fn checkpoint_rejects_bad_versions_and_invalid_angular_bits() {
        let (box_owner, ball, mut physics) = two_body_fixture();
        assert!(physics.set_angular_velocity(ball, [1.0, 2.0, 3.0]).unwrap());
        let before = state_of(&physics, box_owner, ball);
        // A version 2 record must not smuggle angular fields.
        let mut wire = checkpoint_wire(&physics, box_owner, ball);
        wire["version"] = 2.into();
        assert!(restore_wire(&mut physics, wire, box_owner, ball).is_err());
        // Version 3 requires angular state for spheres.
        let mut missing = checkpoint_wire(&physics, box_owner, ball);
        for part in missing["spheres"][0]["parts"].as_array_mut().unwrap() {
            let object = part.as_object_mut().unwrap();
            object.remove("angular_velocity");
            object.remove("orientation");
        }
        assert!(restore_wire(&mut physics, missing.clone(), box_owner, ball).is_err());
        // Version 4 is unsupported.
        missing["version"] = 4.into();
        assert!(restore_wire(&mut physics, missing, box_owner, ball).is_err());
        // Invalid angular bits: NaN angular velocity and non-unit orientation.
        for key in ["angular_velocity", "orientation"] {
            let mut wire = checkpoint_wire(&physics, box_owner, ball);
            let part = &mut wire["spheres"][0]["parts"][0];
            if key == "angular_velocity" {
                part[key][0] = f64::NAN.to_bits().into();
            } else {
                part[key][3] = 2.0_f64.to_bits().into();
            }
            assert!(restore_wire(&mut physics, wire, box_owner, ball).is_err());
        }
        assert_eq!(state_of(&physics, box_owner, ball), before);
    }

    #[test]
    fn fixed_joint_locks_sphere_rotation_on_friction_floor() {
        let mut scene = SceneGraph::new(3);
        let ground = floor(&mut scene);
        let ball = sphere(&mut scene, [0.0, 0.5, 0.0], 0.5, 1.0, 0.8);
        let box_owner = box_body(&mut scene, [2.0, 0.5, 0.0]);
        scene
            .insert_component(
                box_owner,
                PhysicsJoint {
                    target: ObjectId("ball".into()),
                    target_anchor: [1.0, 0.0, 0.0],
                    local_anchor: [-1.0, 0.0, 0.0],
                    kind: PhysicsJointKind::Fixed {
                        relative_rotation: [0.0, 0.0, 0.0, 1.0],
                    },
                },
            )
            .unwrap();
        let mut physics = Scene3dPhysics::build_with_joints(&scene, 4, |id| {
            (id == &ObjectId("ball".into())).then_some(ball)
        })
        .unwrap();
        assert_eq!(physics.joint_count(), 1);
        assert!(
            physics
                .set_linear_velocity(box_owner, [2.0, 0.0, 0.0])
                .unwrap()
        );
        assert!(physics.set_linear_velocity(ball, [2.0, 0.0, 0.0]).unwrap());
        for _ in 0..20 {
            physics
                .step(&mut scene, [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
                .unwrap();
        }
        assert_eq!(
            physics.angular_state(ball).unwrap(),
            ([0.0; 3], [0.0, 0.0, 0.0, 1.0])
        );
        assert_eq!(scene.local(ball).unwrap().rotation, Quat::IDENTITY);
        assert_eq!(scene.local(box_owner).unwrap().rotation, Quat::IDENTITY);
        let ball_center = physics.sphere_state(ball).unwrap().0;
        let box_center = physics.body_state(box_owner).unwrap().0;
        assert!((box_center[0] - ball_center[0] - 2.0).abs() < 1e-6);
        assert!(ball_center[0] > 0.1, "{ball_center:?}");
        assert_eq!(scene.local(ground).unwrap().rotation, Quat::IDENTITY);
    }
}
