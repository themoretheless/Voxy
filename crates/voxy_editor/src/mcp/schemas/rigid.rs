//! Collider and motion samples are valid unit-scale shapes.
use super::{SchemaEntry, entry};
use voxy_gameplay::{
    CompositeCollider3D, CompositePart3D, CompositePartShape3D, KinematicRotation, RigidBody2D,
    RigidBody3D, RigidCapsule3D, RigidComposite3D, RigidDamping3D, RigidGravityScale3D,
    RigidSphere3D, StaticBody2D, StaticBody3D, StaticCapsule3D, StaticSphere3D, TriangleMesh3D,
};

pub(super) fn entries() -> Vec<SchemaEntry> {
    let restitution = 0.1;
    let friction = 0.5;
    let mass = 1.;
    let mut out = vec![
        entry(
            "game.kinematic-rotation.v1",
            "physics",
            "Yaw speed of a kinematic platform in radians per second.",
            &KinematicRotation {
                angular_velocity_y_rad_s: 0.5,
            },
        ),
        entry(
            "game.rigid-body-2d.v1",
            "physics",
            "Dynamic axis-aligned rectangle in the 2D physics scene.",
            &RigidBody2D {
                size: [1.; 2],
                mass,
                restitution,
                friction,
            },
        ),
        entry(
            "game.static-body-2d.v1",
            "physics",
            "Static axis-aligned rectangle in the 2D physics scene.",
            &StaticBody2D {
                size: [1.; 2],
                restitution,
                friction,
            },
        ),
        entry(
            "game.rigid-body-3d.v1",
            "physics",
            "Dynamic box; the root rotation is its initial orientation.",
            &RigidBody3D {
                size: [1.; 3],
                mass,
                restitution,
                friction,
            },
        ),
        entry(
            "game.static-body-3d.v1",
            "physics",
            "Static box; the root rotation orients the obstacle.",
            &StaticBody3D {
                size: [1.; 3],
                restitution,
                friction,
            },
        ),
        entry(
            "game.rigid-damping-3d.v1",
            "physics",
            "Unity Rigidbody drag parity on a same-owner dynamic 3D body (box, sphere, capsule, identity or extended composite; also mesh and oriented joint scenes): linear_damping/angular_damping default 0 (omitted JSON = exact legacy no-op) and must be finite 0..=100; each step scales velocity by exp(-linear_damping*dt) and angular velocity by exp(-angular_damping*dt) exactly once before solving across the legacy mixed, oriented, composite, mesh and joint paths; sleeping flags are never changed (no wake), the descriptor is scene-side (not checkpoint runtime state; removing it stops damping), and a static, kinematic or empty owner is rejected (validated even when inactive).",
            &RigidDamping3D {
                linear_damping: 0.5,
                angular_damping: 0.25,
            },
        ),
        entry(
            "game.rigid-gravity-scale-3d.v1",
            "physics",
            "Unity Rigidbody gravityScale parity on a same-owner dynamic 3D body (box, sphere, capsule, identity or extended composite; also mesh and oriented joint scenes): gravity_scale defaults 1.0 (omitted JSON = exact legacy no-op) and must be finite -10..=10; each step adds the pre-solver velocity impulse (gravity_scale-1)*gravity*dt after damping so the solver's own gravity*dt gives effective gravity*gravity_scale exactly once across the legacy mixed, oriented, composite, mesh and joint paths; 0 cancels gravity, negative values invert it and 2 doubles it; sleeping bodies are skipped (no wake), the descriptor is scene-side (not checkpoint runtime state; editing or removing it applies next step), and a static, kinematic or empty owner is rejected (validated even when inactive).",
            &RigidGravityScale3D { gravity_scale: 0.5 },
        ),
    ];
    out.extend(round_and_compound(restitution, friction, mass));
    out
}

fn round_and_compound(restitution: f32, friction: f32, mass: f32) -> Vec<SchemaEntry> {
    let radius = 0.25;
    let half_height = 0.5;
    // One rotated box part plus one capsule part demonstrates per-part local
    // rotation and capsule geometry; omitted shape/rotation fields default to
    // the historical box/identity layout.
    let parts = vec![
        CompositePart3D {
            center: [-0.5, 0.0, 0.0],
            size: [1.0; 3],
            local_rotation: glam::Quat::from_rotation_z(0.2).to_array(),
            ..Default::default()
        },
        CompositePart3D {
            center: [0.5, 0.0, 0.0],
            shape: CompositePartShape3D::Capsule,
            radius,
            half_height,
            ..Default::default()
        },
    ];
    vec![
        entry(
            "game.rigid-sphere-3d.v1",
            "physics",
            "Dynamic sphere.",
            &RigidSphere3D {
                radius,
                mass,
                restitution,
                friction,
            },
        ),
        entry(
            "game.static-sphere-3d.v1",
            "physics",
            "Static sphere.",
            &StaticSphere3D {
                radius,
                restitution,
                friction,
            },
        ),
        entry(
            "game.rigid-capsule-3d.v1",
            "physics",
            "Dynamic capsule; the root rotation orients its symmetry axis.",
            &RigidCapsule3D {
                radius,
                half_height,
                mass,
                restitution,
                friction,
            },
        ),
        entry(
            "game.static-capsule-3d.v1",
            "physics",
            "Static capsule; the root rotation orients its symmetry axis.",
            &StaticCapsule3D {
                radius,
                half_height,
                restitution,
                friction,
            },
        ),
        entry(
            "game.composite-collider-3d.v1",
            "physics",
            "Union of local box and capsule parts on a static collider; parts may carry local rotations in the root frame (capsule axis is local +Y; root scale applies per axis to part centres/extents, capsule axis and equal x/z radius scale before local rotation); the root transform places and rotates the compound.",
            &CompositeCollider3D {
                parts: parts.clone(),
            },
        ),
        entry(
            "game.rigid-composite-3d.v1",
            "physics",
            "Compound rigid body of local box and capsule parts with a shared mass and optional per-part local rotations (capsule axis is local +Y; root scale applies per axis to part centres/extents, capsule axis and equal x/z radius scale before local rotation); the root rotation orients the assembly.",
            &RigidComposite3D {
                parts,
                mass,
                restitution,
                friction,
            },
        ),
        entry(
            "game.triangle-mesh-3d.v1",
            "physics",
            "Local triangles for static collisions; the root transform places and rotates the mesh.",
            &TriangleMesh3D {
                triangles: vec![[[0., 0., 0.], [0., 0., 1.], [1., 0., 0.]]],
            },
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn composite_schema_samples_cover_capsule_and_rotated_parts() {
        let entries = entries();
        let rigid = entries
            .iter()
            .find(|entry| entry.schema == "game.rigid-composite-3d.v1")
            .expect("rigid composite schema");
        let collider = entries
            .iter()
            .find(|entry| entry.schema == "game.composite-collider-3d.v1")
            .expect("composite collider schema");
        assert!(rigid.summary.contains("capsule"));
        assert!(rigid.summary.contains("local rotations"));
        assert!(collider.summary.contains("capsule"));
        assert!(collider.summary.contains("local rotations"));
        for entry in [rigid, collider] {
            let parts = entry.sample["parts"].as_array().expect("parts sample");
            assert_eq!(parts.len(), 2);
            assert_eq!(parts[1]["shape"], "capsule");
            assert!(parts[1]["radius"].as_f64().is_some());
            assert!(parts[1]["half_height"].as_f64().is_some());
            assert!(parts[0]["local_rotation"].is_array());
            assert!(parts[0].get("shape").is_none());
        }
        let rigid_sample: RigidComposite3D =
            serde_json::from_value(rigid.sample.clone()).expect("rigid sample deserializes");
        assert!(rigid_sample.valid());
        let collider_sample: CompositeCollider3D =
            serde_json::from_value(collider.sample.clone()).expect("collider sample deserializes");
        assert!(collider_sample.valid());
    }
}
