//! World, voxels and simulation in one place for scenario tests.
#![allow(dead_code)]
use std::sync::Arc;
use v2_ecs::{Entity, TransformComponent, World};
use v2_math::{DVec3, IVec3, Quat, Ray, Vec3};
use v2_physics::{
    BoxCollider, CapsuleCollider, CharacterController, CollisionMesh, MeshCollider, Physics,
    PickHit, RigidBody, SphereCollider, TriMesh, pick_entity_or_voxel,
};
use v2_world::{BlockId, VoxelWorld};

pub const DT: f32 = 1.0 / 60.0;
pub const HALF: Vec3 = Vec3::new(0.5, 0.5, 0.5);
/// A quarter turn that lays a capsule along X.
pub const LYING: Quat = Quat::new(0.0, 0.0, DIAGONAL, DIAGONAL);
const DIAGONAL: f32 = std::f32::consts::FRAC_1_SQRT_2;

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

    /// Floor of static cubes with its surface at `y = 1`.
    pub fn with_tiles(radius: i32) -> Self {
        let mut sim = Self::default();
        for (x, z) in (-radius..=radius).flat_map(|x| (-radius..=radius).map(move |z| (x, z))) {
            sim.wall(v(x as f64, 0.5, z as f64), HALF);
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

    /// Radius and height of a capsule, the height with both round ends.
    pub fn capsule(
        &mut self,
        pos: DVec3,
        turn: Quat,
        (radius, height): (f32, f32),
        rb: RigidBody,
    ) -> Entity {
        let e = self.world.spawn();
        self.world.insert(e, TransformComponent::from_position(pos));
        let collider = CapsuleCollider {
            radius,
            height,
            is_static: false,
        };
        self.world.insert(e, collider);
        self.world.insert(e, rb);
        self.turned(e, turn)
    }

    pub fn turned(&mut self, e: Entity, turn: Quat) -> Entity {
        self.world
            .get_mut::<TransformComponent>(e)
            .unwrap()
            .rotation = turn;
        e
    }

    pub fn player(&mut self, pos: DVec3) -> Entity {
        let e = self.world.spawn();
        self.world.insert(e, TransformComponent::from_position(pos));
        self.world.insert(e, CharacterController::default());
        e
    }

    /// One step with a character that keeps walking.
    pub fn walk(&mut self, player: Entity, (x, z): (f32, f32)) {
        let cc = self.world.get_mut::<CharacterController>(player).unwrap();
        (cc.velocity.x, cc.velocity.z) = (x, z);
        self.run(1);
    }

    pub fn at(&self, e: Entity) -> TransformComponent {
        *self.world.get::<TransformComponent>(e).unwrap()
    }

    pub fn rb(&self, e: Entity) -> RigidBody {
        *self.world.get::<RigidBody>(e).unwrap()
    }

    /// The object that a ray meets first and how far away.
    pub fn pick(&self, from: DVec3, dir: Vec3) -> Option<(Entity, f32)> {
        match pick_entity_or_voxel(&self.world, &self.voxels, Ray::new(from, dir), 50.0)? {
            PickHit::Entity {
                entity, distance, ..
            } => Some((entity, distance)),
            PickHit::Voxel(_) => None,
        }
    }
}

pub fn v(x: f64, y: f64, z: f64) -> DVec3 {
    DVec3::new(x, y, z)
}

/// Square of `n` by `n` cells around the origin, facing up, with a height for every corner.
pub fn ground(n: i32, size: f32, height: impl Fn(f32, f32) -> f32) -> TriMesh {
    let row = n + 1;
    let at = |i: i32| (i as f32 - n as f32 * 0.5) * size;
    let points: Vec<_> = (0..row * row)
        .map(|i| (at(i % row), at(i / row)))
        .map(|(x, z)| [x, height(x, z), z])
        .collect();
    let mut indices = Vec::new();
    for i in (0..row * n).filter(|i| (i + 1) % row != 0) {
        let [a, b, c, d] = [i, i + row, i + row + 1, i + 1].map(|k| k as u32);
        indices.extend(match (i / row + i % row) % 2 {
            0 => [a, b, c, a, c, d],
            _ => [a, b, d, b, c, d],
        });
    }
    TriMesh::new(&points, &indices).unwrap()
}

/// Hollow cube from -r to r with `n` by `n` cells on every side, facing inwards.
pub fn room(r: f32, n: i32) -> TriMesh {
    let (mut points, mut indices) = (Vec::new(), Vec::new());
    for side in 0..6 {
        let start = points.len() as i32;
        let h = if side < 3 { r } else { -r };
        for i in 0..(n + 1) * (n + 1) {
            let [u, w] = [i % (n + 1), i / (n + 1)].map(|i| (i as f32 * 2.0 / n as f32 - 1.0) * r);
            points.push([[h, u, w], [w, h, u], [u, w, h]][side % 3]);
        }
        for i in (0..(n + 1) * n).filter(|i| (i + 1) % (n + 1) != 0) {
            let [a, b, c, d] = [i, i + 1, i + n + 2, i + n + 1].map(|k| (start + k) as u32);
            indices.extend(match side < 3 {
                true => [a, c, b, a, d, c],
                false => [a, b, c, a, c, d],
            });
        }
    }
    TriMesh::new(&points, &indices).unwrap()
}

/// A box whose surface is closed.
pub fn closed(half: Vec3) -> TriMesh {
    let side = |i: u32, bit: u32| (i >> bit & 1) as f32 * 2.0 - 1.0;
    let points: Vec<_> = (0..8)
        .map(|i| (half * Vec3::new(side(i, 0), side(i, 1), side(i, 2))).to_array())
        .collect();
    let indices = [
        1, 3, 7, 1, 7, 5, 0, 4, 6, 0, 6, 2, 2, 6, 7, 2, 7, 3, 0, 1, 5, 0, 5, 4, 4, 5, 7, 4, 7, 6,
        0, 2, 3, 0, 3, 1,
    ];
    TriMesh::new(&points, &indices).unwrap()
}

pub fn mesh(sim: &mut Sim, pos: DVec3, mesh: TriMesh) -> Entity {
    let e = sim.world.spawn();
    sim.world.insert(e, TransformComponent::from_position(pos));
    sim.world.insert(e, MeshCollider::default());
    sim.world.insert(e, CollisionMesh(Arc::new(mesh)));
    e
}

/// Even numbers between -1 and 1.
pub fn random() -> impl FnMut() -> f32 {
    let mut seed = 11u32;
    move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1 << 24) as f32 * 2.0 - 1.0
    }
}
