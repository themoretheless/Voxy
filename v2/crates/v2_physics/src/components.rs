use v2_ecs::{Reflect, TypeRegistry};
use v2_math::Vec3;

#[derive(Reflect, Clone, Copy, Debug, PartialEq)]
#[reflect(
    id = "physics.box_collider",
    category = "Physics",
    persist,
    validate = Self::validate,
    doc = "Axis-aligned box collider centered on the entity transform"
)]
pub struct BoxCollider {
    #[reflect(speed = 0.05, doc = "Half-size extents along X/Y/Z")]
    pub half_extents: Vec3,
    pub is_static: bool,
}

impl Default for BoxCollider {
    fn default() -> Self {
        Self {
            half_extents: Vec3::splat(0.5),
            is_static: true,
        }
    }
}

impl BoxCollider {
    fn validate(&mut self) -> Result<(), String> {
        if self.half_extents.x <= 0.0 || self.half_extents.y <= 0.0 || self.half_extents.z <= 0.0 {
            return Err("half_extents must be > 0".into());
        }
        Ok(())
    }
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq)]
#[reflect(
    id = "physics.rigid_body",
    category = "Physics",
    persist,
    doc = "Dynamic AABB body affected by gravity and collisions"
)]
pub struct RigidBody {
    #[reflect(speed = 0.1)]
    pub velocity: Vec3,
    #[reflect(range = 0.0..=5.0, speed = 0.05)]
    pub gravity_scale: f32,
    #[reflect(range = 0.0..=1.0, speed = 0.02)]
    pub restitution: f32,
    #[reflect(read_only)]
    pub grounded: bool,
}

impl Default for RigidBody {
    fn default() -> Self {
        Self {
            velocity: Vec3::ZERO,
            gravity_scale: 1.0,
            restitution: 0.2,
            grounded: false,
        }
    }
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq)]
#[reflect(
    id = "physics.character",
    category = "Physics",
    persist,
    doc = "Swept AABB character controller for voxel + static scenes"
)]
pub struct CharacterController {
    #[reflect(speed = 0.05)]
    pub half_extents: Vec3,
    #[reflect(range = 0.5..=30.0, speed = 0.2)]
    pub move_speed: f32,
    #[reflect(range = 1.0..=20.0, speed = 0.2)]
    pub jump_speed: f32,
    #[reflect(read_only)]
    pub velocity: Vec3,
    #[reflect(speed = 0.02)]
    pub yaw: f32,
    #[reflect(range = -1.5..=1.5, speed = 0.02)]
    pub pitch: f32,
    #[reflect(read_only)]
    pub grounded: bool,
}

impl Default for CharacterController {
    fn default() -> Self {
        Self {
            half_extents: Vec3::new(0.32, 0.85, 0.32),
            move_speed: 6.5,
            jump_speed: 8.2,
            velocity: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            grounded: false,
        }
    }
}

pub fn register_physics_types(registry: &mut TypeRegistry) {
    registry.register::<BoxCollider>();
    registry.register::<RigidBody>();
    registry.register::<CharacterController>();
}
