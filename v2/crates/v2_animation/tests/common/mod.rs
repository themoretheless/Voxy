#![allow(dead_code)]

use std::sync::Arc;
use v2_animation::{AnimState, Rig, Skin, animate, plant_feet};
use v2_assets::{
    Animation, Channel, Interpolation, ModelData, ModelNode, Property, Skin as Joints,
};
use v2_ecs::{Entity, TransformComponent, World};
use v2_math::{DVec3, IVec3, Mat4, Quat, Vec3};
use v2_physics::{CharacterController, Physics};
use v2_world::{BlockId, VoxelWorld};

pub const DT: f32 = 1.0 / 60.0;

/// Numbers that look random and are the same in every run.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn within(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.next()
    }

    pub fn vec(&mut self, size: f32) -> Vec3 {
        Vec3::new(
            self.within(-size, size),
            self.within(-size, size),
            self.within(-size, size),
        )
    }

    pub fn turn(&mut self) -> Quat {
        let axis = self.vec(1.0) + Vec3::new(0.0, 1e-3, 0.0);
        Quat::from_axis_angle(axis, self.within(-3.0, 3.0))
    }
}

pub fn node(name: &str, parent: Option<usize>, at: [f32; 3]) -> ModelNode {
    ModelNode {
        name: name.into(),
        parent,
        translation: at.into(),
        rotation: Quat::IDENTITY,
        scale: Vec3::ONE,
        parts: 0..0,
        skin: None,
    }
}

/// A model whose nodes are all joints, bound where they are.
pub fn skeleton(nodes: Vec<ModelNode>, animations: Vec<Animation>) -> ModelData {
    let mut model = ModelData {
        nodes,
        animations,
        ..ModelData::default()
    };
    let inverse_binds = model.world().into_iter().map(Mat4::inverse).collect();
    model.skins.push(Joints {
        joints: (0..model.nodes.len()).collect(),
        inverse_binds,
    });
    model
}

pub fn channel(node: usize, property: Property, times: &[f32], values: &[[f32; 4]]) -> Channel {
    Channel {
        node,
        property,
        interpolation: Interpolation::Linear,
        times: times.to_vec(),
        values: values.to_vec(),
    }
}

pub fn clip(name: &str, duration: f32, channels: Vec<Channel>) -> Animation {
    Animation {
        name: name.into(),
        duration,
        channels,
    }
}

/// The root joint goes from one place to another in a straight line.
pub fn walk(name: &str, duration: f32, to: [f32; 3]) -> Animation {
    let [x, y, z] = to;
    let ends = [[0.0; 4], [x, y, z, 0.0]];
    let times = [0.0, duration];
    clip(
        name,
        duration,
        vec![channel(0, Property::Translation, &times, &ends)],
    )
}

pub fn rig(model: &ModelData) -> Arc<Rig> {
    Arc::new(Rig::new(model).expect("a good rig"))
}

pub fn floor(voxels: &mut VoxelWorld, far: i32) {
    for x in -far..=far {
        for z in -far..=far {
            voxels.set_block(IVec3::new(x, 0, z), BlockId::STONE);
        }
    }
}

/// A character that stands on a floor with a model of its own.
pub struct Stage {
    pub world: World,
    pub voxels: VoxelWorld,
    pub physics: Physics,
    pub hero: Entity,
}

impl Stage {
    pub fn new(rig: &Arc<Rig>) -> Self {
        let (mut world, mut voxels) = (World::new(), VoxelWorld::new());
        floor(&mut voxels, 12);
        let hero = world.spawn();
        let cc = CharacterController {
            grounded: true,
            ..CharacterController::default()
        };
        let place = DVec3::new(0.5, 1.0 + f64::from(cc.half_extents.y), 0.5);
        world.insert(hero, TransformComponent::from_position(place));
        world.insert(hero, cc);
        world.insert(hero, Skin::new(rig.clone()));
        Self {
            world,
            voxels,
            physics: Physics::default(),
            hero,
        }
    }

    pub fn step(&mut self) {
        let problems = self.try_step();
        assert!(problems.is_empty(), "{problems:?}");
    }

    pub fn try_step(&mut self) -> Vec<String> {
        self.world.advance_tick();
        let mut problems = animate(&mut self.world, DT);
        self.physics.step(&mut self.world, &self.voxels, DT);
        problems.extend(plant_feet(&mut self.world, &self.voxels));
        problems
    }

    pub fn state(&self) -> &AnimState {
        self.world.get(self.hero).expect("it is animated")
    }

    pub fn place(&self) -> DVec3 {
        self.world
            .get::<TransformComponent>(self.hero)
            .unwrap()
            .position
    }

    pub fn body(&mut self) -> &mut CharacterController {
        self.world.get_mut(self.hero).unwrap()
    }
}
