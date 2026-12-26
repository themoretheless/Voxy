//! World, voxels and simulation in one place for scenario tests.
#![allow(dead_code)]
use v2_ecs::{Entity, TransformComponent, World};
use v2_math::{DVec3, IVec3, Vec3};
use v2_physics::{BoxCollider, Physics, RigidBody, SphereCollider};
use v2_world::{BlockId, VoxelWorld};

pub const DT: f32 = 1.0 / 60.0;

#[derive(Default)]
pub struct Sim {
    pub world: World,
    pub voxels: VoxelWorld,
    pub physics: Physics,
}

impl Sim {
    /// Voxel floor with its surface at `y = 1`.
    pub fn with_floor(radius: i32) -> Self {
        let mut sim = Self::default();
        for x in -radius..radius {
            for z in -radius..radius {
                sim.voxels.set_block(IVec3::new(x, 0, z), BlockId::STONE);
            }
        }
        sim
    }

    pub fn run(&mut self, steps: usize) {
        for _ in 0..steps {
            self.physics.step(&mut self.world, &self.voxels, DT);
        }
    }

    pub fn cube(&mut self, pos: DVec3, half: Vec3, rb: RigidBody) -> Entity {
        self.collider(pos, half, false, Some(rb))
    }

    pub fn wall(&mut self, pos: DVec3, half: Vec3) -> Entity {
        self.collider(pos, half, true, None)
    }

    pub fn collider(
        &mut self,
        pos: DVec3,
        half_extents: Vec3,
        is_static: bool,
        rb: Option<RigidBody>,
    ) -> Entity {
        let e = self.world.spawn();
        self.world.insert(e, TransformComponent::from_position(pos));
        let collider = BoxCollider {
            half_extents,
            is_static,
        };
        self.world.insert(e, collider);
        if let Some(rb) = rb {
            self.world.insert(e, rb);
        }
        e
    }

    pub fn ball(&mut self, pos: DVec3, radius: f32, rb: RigidBody) -> Entity {
        let e = self.world.spawn();
        self.world.insert(e, TransformComponent::from_position(pos));
        let collider = SphereCollider {
            radius,
            is_static: false,
        };
        self.world.insert(e, collider);
        self.world.insert(e, rb);
        e
    }

    pub fn at(&self, e: Entity) -> TransformComponent {
        *self.world.get::<TransformComponent>(e).unwrap()
    }

    pub fn rb(&self, e: Entity) -> RigidBody {
        *self.world.get::<RigidBody>(e).unwrap()
    }
}

pub fn v(x: f64, y: f64, z: f64) -> DVec3 {
    DVec3::new(x, y, z)
}

pub const HALF: Vec3 = Vec3::new(0.5, 0.5, 0.5);
