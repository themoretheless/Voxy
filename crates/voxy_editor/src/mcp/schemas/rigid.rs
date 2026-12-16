//! Collider and motion samples are valid unit-scale shapes.
use super::{SchemaEntry, entry};
use voxy_gameplay::{
    CompositeCollider3D, CompositePart3D, KinematicRotation, RigidBody2D, RigidBody3D,
    RigidCapsule3D, RigidComposite3D, RigidSphere3D, StaticBody2D, StaticBody3D, StaticCapsule3D,
    StaticSphere3D, TriangleMesh3D,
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
    ];
    out.extend(round_and_compound(restitution, friction, mass));
    out
}

fn round_and_compound(restitution: f32, friction: f32, mass: f32) -> Vec<SchemaEntry> {
    let radius = 0.25;
    let half_height = 0.5;
    let parts = vec![CompositePart3D {
        center: [0.; 3],
        size: [1.; 3],
    }];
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
            "Union of local boxes on a static collider; the root transform places and rotates the compound.",
            &CompositeCollider3D {
                parts: parts.clone(),
            },
        ),
        entry(
            "game.rigid-composite-3d.v1",
            "physics",
            "Compound rigid body of local boxes with a shared mass; the root rotation orients the assembly.",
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
