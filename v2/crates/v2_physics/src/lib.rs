//! Self-written game physics: rotating rigid bodies with stacking, friction, joints and sleep, swept
//! AABB characters, both against ECS colliders and `VoxelWorld`, plus unified raycast picking.

mod character;
mod components;
mod contact;
mod dynamics;
mod joint;
mod mesh;
mod narrow;
mod parts;
mod ride;
mod shape;
mod switch;
mod trigger;

pub use character::{
    PickHit, objects_between, pick_among, pick_entity_or_voxel, pick_from_outside, pick_on_layers,
    pick_zone,
};
pub use components::{
    BoxCollider, CapsuleCollider, CharacterController, CollisionMesh, Joint, JointKind, Layers,
    MeshCollider, Mover, RigidBody, SphereCollider, Surface, Trigger, register_physics_types,
};
pub use dynamics::Physics;
pub use mesh::TriMesh;
pub use parts::{body_of, moving_body};
pub use shape::{collider_bounds, collider_box, overlaps};
pub use switch::{SceneGroup, SceneSwitch, apply_switch, check_switches, step_switches};

/// Acceleration upwards in m/s2.
pub const GRAVITY: f32 = -20.0;

#[cfg(test)]
mod tests {
    use super::*;
    use v2_ecs::{TransformComponent, World};
    use v2_math::{DVec3, IVec3, Ray, Vec3};
    use v2_world::{BlockId, VoxelWorld};

    #[test]
    fn character_lands_on_voxel_floor_and_stops_at_wall() {
        let mut voxels = VoxelWorld::new();
        for x in -4..=4 {
            for z in -4..=4 {
                voxels.set_block(IVec3::new(x, 0, z), BlockId::STONE);
            }
        }
        // Vertical wall at x = 2
        for y in 1..=4 {
            voxels.set_block(IVec3::new(2, y, 0), BlockId::BRICK);
        }

        let mut world = World::new();
        let player = world.spawn();
        world.insert(
            player,
            TransformComponent::from_position(DVec3::new(0.5, 4.0, 0.5)),
        );
        world.insert(
            player,
            CharacterController {
                velocity: Vec3::new(8.0, 0.0, 0.0),
                ..CharacterController::default()
            },
        );

        let mut physics = Physics::default();
        for _ in 0..90 {
            physics.step(&mut world, &voxels, 1.0 / 60.0);
        }

        let tr = world.get::<TransformComponent>(player).unwrap();
        let cc = world.get::<CharacterController>(player).unwrap();
        assert!(cc.grounded, "character should be grounded");
        assert!(
            (tr.position.y - (1.0 + cc.half_extents.y as f64)).abs() < 0.02,
            "unexpected y = {}",
            tr.position.y
        );
        assert!(
            tr.position.x < 2.0,
            "character tunneled through wall: x = {}",
            tr.position.x
        );
    }

    #[test]
    fn unified_pick_distinguishes_entity_and_voxel() {
        let mut voxels = VoxelWorld::new();
        voxels.set_block(IVec3::new(0, 0, -10), BlockId::STONE);
        let mut world = World::new();
        let cube = world.spawn();
        world.insert(
            cube,
            TransformComponent::from_position(DVec3::new(0.5, 0.5, -4.0)),
        );
        world.insert(
            cube,
            BoxCollider {
                half_extents: Vec3::splat(0.5),
                is_static: true,
            },
        );

        let ray = Ray::new(DVec3::new(0.5, 0.5, 0.0), Vec3::NEG_Z);
        match pick_entity_or_voxel(&world, &voxels, ray, 30.0) {
            Some(PickHit::Entity { entity, .. }) => assert_eq!(entity, cube),
            other => panic!("expected entity hit, got {other:?}"),
        }

        world.despawn(cube);
        match pick_entity_or_voxel(&world, &voxels, ray, 30.0) {
            Some(PickHit::Voxel(hit)) => assert_eq!(hit.block, IVec3::new(0, 0, -10)),
            other => panic!("expected voxel hit, got {other:?}"),
        }
    }
}
