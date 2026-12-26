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
    id = "physics.sphere_collider",
    category = "Physics",
    persist,
    validate = Self::validate,
    doc = "Sphere collider centered on the entity transform, ignored next to a box collider"
)]
pub struct SphereCollider {
    #[reflect(speed = 0.05, doc = "Multiplied by the largest scale axis")]
    pub radius: f32,
    pub is_static: bool,
}

impl Default for SphereCollider {
    fn default() -> Self {
        Self {
            radius: 0.5,
            is_static: true,
        }
    }
}

impl SphereCollider {
    fn validate(&mut self) -> Result<(), String> {
        if self.radius <= 0.0 {
            return Err("radius must be > 0".into());
        }
        Ok(())
    }
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq)]
#[reflect(
    id = "physics.rigid_body",
    category = "Physics",
    persist,
    validate = Self::validate,
    doc = "Body moved by gravity and contacts. Needs a collider that is not static"
)]
pub struct RigidBody {
    #[reflect(speed = 0.1)]
    pub velocity: Vec3,
    #[reflect(speed = 0.1, doc = "World-space spin in rad/s")]
    pub angular_velocity: Vec3,
    #[reflect(speed = 0.1, doc = "Mass in kg")]
    pub mass: f32,
    #[reflect(range = 0.0..=5.0, speed = 0.05)]
    pub gravity_scale: f32,
    #[reflect(range = 0.0..=2.0, speed = 0.02)]
    pub friction: f32,
    #[reflect(range = 0.0..=1.0, speed = 0.02)]
    pub restitution: f32,
    #[reflect(range = 0.0..=10.0, speed = 0.05, doc = "Spin lost per second")]
    pub angular_damping: f32,
    #[reflect(read_only)]
    pub grounded: bool,
    #[reflect(read_only, doc = "At rest and skipped until something disturbs it")]
    pub sleeping: bool,
    #[reflect(read_only)]
    pub still_time: f32,
}

impl Default for RigidBody {
    fn default() -> Self {
        Self {
            velocity: Vec3::ZERO,
            angular_velocity: Vec3::ZERO,
            mass: 1.0,
            gravity_scale: 1.0,
            friction: 0.6,
            restitution: 0.2,
            angular_damping: 0.3,
            grounded: false,
            sleeping: false,
            still_time: 0.0,
        }
    }
}

impl RigidBody {
    fn validate(&mut self) -> Result<(), String> {
        if !self.mass.is_finite() || self.mass <= 0.0 {
            return Err("mass must be > 0".into());
        }
        if !self.velocity.is_finite() || !self.angular_velocity.is_finite() {
            return Err("velocity must be finite".into());
        }
        Ok(())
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
    registry.register::<SphereCollider>();
    registry.register::<RigidBody>();
    registry.register::<CharacterController>();
}
