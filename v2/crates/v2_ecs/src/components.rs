use crate::{Entity, Reflect, TypeRegistry};
use v2_math::{Color, DVec3, Quat, Transform, Vec3};

#[derive(Reflect, Clone, Debug, Default, PartialEq)]
#[reflect(
    id = "core.name",
    category = "Core",
    persist,
    doc = "Human-readable entity label"
)]
pub struct Name {
    pub value: String,
}

impl Name {
    pub fn new(value: impl Into<String>) -> Self {
        Self {
            value: value.into(),
        }
    }
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq)]
#[reflect(
    id = "core.parent",
    category = "Core",
    persist,
    doc = "Object this one belongs to. Below a RigidBody it becomes a part of that body"
)]
pub struct Parent {
    #[reflect(entity)]
    pub entity: Entity,
}

impl Default for Parent {
    fn default() -> Self {
        Self {
            entity: Entity::INVALID,
        }
    }
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq)]
#[reflect(
    id = "core.active",
    category = "Core",
    persist,
    doc = "Switches an object off together with everything below it: it is not drawn, not solid, not simulated and not heard"
)]
pub struct Active {
    pub on: bool,
}

impl Default for Active {
    fn default() -> Self {
        Self { on: true }
    }
}

/// On every object that is off itself or below one that is. `World::sync_active` puts it there,
/// the runtime calls it. It is not saved.
#[derive(Clone, Copy, Debug)]
pub struct Inactive;

#[derive(Reflect, Clone, Debug, Default, PartialEq)]
#[reflect(
    id = "core.prefab",
    category = "Core",
    persist,
    doc = "Copy of a prefab file. A scene stores only how it differs from the file"
)]
pub struct PrefabInstance {
    #[reflect(read_only)]
    pub asset: String,
}

#[derive(Reflect, Clone, Debug, PartialEq)]
#[reflect(
    id = "core.prefab_part",
    category = "Core",
    persist,
    doc = "Tells which object of the prefab file this one is"
)]
pub struct PrefabPart {
    #[reflect(entity, read_only)]
    pub root: Entity,
    #[reflect(
        read_only,
        doc = "Id in the file, for prefabs inside of prefabs with the ids of the copies before it"
    )]
    pub path: String,
}

impl Default for PrefabPart {
    fn default() -> Self {
        Self {
            root: Entity::INVALID,
            path: String::new(),
        }
    }
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq)]
#[reflect(
    id = "core.transform",
    category = "Core",
    persist,
    validate = Self::validate,
    doc = "Double-precision world transform for camera-relative rendering"
)]
pub struct TransformComponent {
    #[reflect(speed = 0.1, doc = "World position (meters, f64)")]
    pub position: DVec3,
    #[reflect(doc = "Orientation quaternion")]
    pub rotation: Quat,
    #[reflect(speed = 0.05, doc = "Non-zero scale factors")]
    pub scale: Vec3,
}

impl Default for TransformComponent {
    fn default() -> Self {
        Self {
            position: DVec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }
}

impl TransformComponent {
    pub fn from_position(position: DVec3) -> Self {
        Self {
            position,
            ..Self::default()
        }
    }

    pub fn to_transform(&self) -> Transform {
        Transform {
            translation: self.position,
            rotation: self.rotation,
            scale: self.scale,
        }
    }

    fn validate(&mut self) -> Result<(), String> {
        if !self.position.is_finite() {
            return Err("position must be finite".into());
        }
        if self.scale.x <= 0.0 || self.scale.y <= 0.0 || self.scale.z <= 0.0 {
            return Err("scale components must be > 0".into());
        }
        self.rotation = self.rotation.normalize();
        Ok(())
    }
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq)]
#[reflect(
    id = "core.camera3d",
    category = "Render",
    persist,
    validate = Self::validate,
    doc = "Perspective 3D camera"
)]
pub struct Camera3D {
    #[reflect(range = 20.0..=120.0, speed = 0.5, doc = "Vertical field of view in degrees")]
    pub fov_deg: f32,
    #[reflect(range = 0.01..=10.0, speed = 0.01)]
    pub near: f32,
    #[reflect(range = 10.0..=2000.0, speed = 5.0)]
    pub far: f32,
    pub active: bool,
}

impl Default for Camera3D {
    fn default() -> Self {
        Self {
            fov_deg: 65.0,
            near: 0.1,
            far: 400.0,
            active: true,
        }
    }
}

impl Camera3D {
    fn validate(&mut self) -> Result<(), String> {
        if self.fov_deg < 10.0 || self.fov_deg > 140.0 {
            return Err("fov_deg must be in [10, 140]".into());
        }
        if self.near <= 0.0 || self.far <= self.near {
            return Err("near must be > 0 and < far".into());
        }
        Ok(())
    }
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq)]
#[reflect(
    id = "core.directional_light",
    category = "Render",
    persist,
    validate = Self::validate,
    doc = "Global directional sun light casting shadows"
)]
pub struct DirectionalLight {
    #[reflect(speed = 0.02, doc = "Direction vector toward the sun")]
    pub direction: Vec3,
    #[reflect(color)]
    pub color: Color,
    #[reflect(range = 0.0..=20.0, speed = 0.1)]
    pub intensity: f32,
    pub cast_shadows: bool,
}

impl Default for DirectionalLight {
    fn default() -> Self {
        Self {
            direction: Vec3::new(0.55, 0.72, 0.42).normalize(),
            color: Color::rgb(1.0, 0.94, 0.84),
            intensity: 3.4,
            cast_shadows: true,
        }
    }
}

impl DirectionalLight {
    fn validate(&mut self) -> Result<(), String> {
        if self.direction.length_sq() < 1e-6 {
            return Err("light direction cannot be zero".into());
        }
        self.direction = self.direction.normalize();
        self.intensity = self.intensity.clamp(0.0, 20.0);
        Ok(())
    }
}

/// Who tells how metallic and rough a model is and what glows on it.
#[derive(Reflect, Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum MaterialSource {
    /// Its file, if that has a material.
    #[default]
    Model,
    /// The object.
    Own,
}

#[derive(Reflect, Clone, Debug, PartialEq)]
#[reflect(
    id = "core.mesh_renderer",
    category = "Render",
    persist,
    validate = Self::validate,
    doc = "PBR 3D mesh rendered in the unified Forward+ pass"
)]
pub struct MeshRenderer {
    #[reflect(
        doc = "Built-in shape (cube, sphere, capsule, cylinder, plane, pyramid) or path of an .obj, .glb or .gltf asset, with #3 behind it for its node 3 alone"
    )]
    pub mesh: String,
    #[reflect(doc = "Path of a .png or .jpg asset, or nothing for what the model has")]
    pub texture: String,
    #[reflect(
        doc = "Whether roughness, metallic and glow come from the file of the model or from here"
    )]
    pub material: MaterialSource,
    #[reflect(color, doc = "Multiplies texture and colours of the model")]
    pub base_color: Color,
    #[reflect(range = 0.04..=1.0, speed = 0.02)]
    pub roughness: f32,
    #[reflect(range = 0.0..=1.0, speed = 0.02)]
    pub metallic: f32,
    #[reflect(speed = 0.1)]
    pub emissive: Vec3,
    #[reflect(doc = "Without it the colour is shown as it is, whatever the light")]
    pub lit: bool,
    pub cast_shadows: bool,
}

impl Default for MeshRenderer {
    fn default() -> Self {
        Self {
            mesh: "cube".into(),
            texture: String::new(),
            material: MaterialSource::Model,
            base_color: Color::hex(0xD8DEE9),
            roughness: 0.45,
            metallic: 0.0,
            emissive: Vec3::ZERO,
            lit: true,
            cast_shadows: true,
        }
    }
}

impl MeshRenderer {
    fn validate(&mut self) -> Result<(), String> {
        self.roughness = self.roughness.clamp(0.04, 1.0);
        self.metallic = self.metallic.clamp(0.0, 1.0);
        Ok(())
    }
}

pub fn register_core_types(registry: &mut TypeRegistry) {
    registry.register::<Name>();
    registry.register::<Parent>();
    registry.register::<Active>();
    registry.register::<PrefabInstance>();
    registry.register::<PrefabPart>();
    registry.register::<TransformComponent>();
    registry.register::<Camera3D>();
    registry.register::<DirectionalLight>();
    registry.register::<MeshRenderer>();
}
