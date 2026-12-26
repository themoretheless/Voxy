use v2_ecs::{Entity, Reflect, TypeRegistry};
use v2_math::{DVec3, Quat, Vec3};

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

/// What a joint leaves free.
#[derive(Reflect, Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum JointKind {
    /// Nothing: the bodies move as one.
    Weld,
    /// Rotation around the common point.
    #[default]
    Point,
    /// Rotation around `axis`, with optional limits and motor.
    Hinge,
    /// Everything except the distance between the attachment points.
    Distance,
    /// Everything, with a force that pulls towards `rest_length`.
    Spring,
}

/// Easiest to create with `Joint::connect`, which fills the anchors and the rest pose.
#[derive(Reflect, Clone, Copy, Debug, PartialEq)]
#[reflect(
    id = "physics.joint",
    category = "Physics",
    persist,
    validate = Self::validate,
    doc = "Ties this object to another one or to a point in the world. Joined objects do not collide with each other"
)]
pub struct Joint {
    pub kind: JointKind,
    #[reflect(entity, doc = "The joint does nothing while this object is missing")]
    pub target: Entity,
    #[reflect(doc = "Ignore the target and hold on to the world point target_anchor")]
    pub to_world: bool,
    #[reflect(speed = 0.05, doc = "Attachment point in local space of this object")]
    pub anchor: Vec3,
    #[reflect(speed = 0.05, doc = "Attachment point in local space of the target")]
    pub target_anchor: DVec3,
    #[reflect(speed = 0.05, doc = "Hinge axis in local space of the target")]
    pub axis: Vec3,
    #[reflect(doc = "Rotation of this object relative to the target at rest")]
    pub rest_rotation: Quat,
    #[reflect(
        speed = 1.0,
        doc = "Hinge limit in degrees. No limits when a full turn fits"
    )]
    pub min_angle: f32,
    #[reflect(
        speed = 1.0,
        doc = "Hinge limit in degrees. No limits when a full turn fits"
    )]
    pub max_angle: f32,
    #[reflect(speed = 1.0, doc = "Hinge speed in degrees per second, 0 brakes")]
    pub motor_speed: f32,
    #[reflect(range = 0.0..=1e6, speed = 0.5, doc = "Strongest motor torque in N m, 0 is off")]
    pub motor_torque: f32,
    #[reflect(range = 0.0..=1e4, speed = 0.05, doc = "For Distance and Spring, in metres")]
    pub rest_length: f32,
    #[reflect(range = 0.0..=1e6, speed = 1.0, doc = "Spring force per metre")]
    pub stiffness: f32,
    #[reflect(range = 0.0..=1e6, speed = 0.1, doc = "Spring resistance to speed")]
    pub damping: f32,
    #[reflect(range = 0.0..=1e6, speed = 1.0, doc = "Strongest Distance or Spring force in N, 0 is no limit")]
    pub max_force: f32,
}

impl Default for Joint {
    fn default() -> Self {
        Self {
            kind: JointKind::Point,
            target: Entity::INVALID,
            to_world: false,
            anchor: Vec3::ZERO,
            target_anchor: DVec3::ZERO,
            axis: Vec3::Y,
            rest_rotation: Quat::IDENTITY,
            min_angle: -180.0,
            max_angle: 180.0,
            motor_speed: 0.0,
            motor_torque: 0.0,
            rest_length: 0.0,
            stiffness: 100.0,
            damping: 4.0,
            max_force: 0.0,
        }
    }
}

impl Joint {
    fn validate(&mut self) -> Result<(), String> {
        let r = self.rest_rotation;
        let limits = Vec3::new(self.min_angle, self.max_angle, self.motor_speed);
        let anchors = self.anchor.is_finite() && self.target_anchor.as_vec3().is_finite();
        let turn = r.length();
        if !anchors || !self.axis.is_finite() || !limits.is_finite() || !turn.is_finite() {
            return Err("joint values must be finite".into());
        }
        if turn < 1e-6 {
            return Err("rest_rotation must not be zero".into());
        }
        let amounts = [
            self.motor_torque,
            self.rest_length,
            self.stiffness,
            self.damping,
            self.max_force,
        ];
        if amounts.iter().any(|x| !x.is_finite() || *x < 0.0) {
            return Err(
                "motor_torque, rest_length, stiffness, damping and max_force must be >= 0".into(),
            );
        }
        self.rest_rotation = r.normalize();
        Ok(())
    }
}

pub fn register_physics_types(registry: &mut TypeRegistry) {
    registry.register::<BoxCollider>();
    registry.register::<SphereCollider>();
    registry.register::<RigidBody>();
    registry.register::<CharacterController>();
    registry.register::<Joint>();
}
