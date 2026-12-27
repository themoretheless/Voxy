use crate::{Entity, Reflect, Sprite, SpriteAnimation, Tilemap, TypeRegistry};
use v2_math::{Affine, Color, DVec3, Quat, Transform, Vec2, Vec3};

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

/// How the bones of a model stand at the moment: what its vertices are multiplied with. The
/// animation puts it there, the picture is drawn with it. It is not saved.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Palette(pub Vec<Affine>);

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
    doc = "Camera with or without perspective"
)]
pub struct Camera3D {
    #[reflect(range = 20.0..=120.0, speed = 0.5, doc = "Vertical field of view in degrees")]
    pub fov_deg: f32,
    #[reflect(
        range = 0.0..=1000.0,
        speed = 0.1,
        doc = "Metres from bottom to top of the picture without perspective, 0 is perspective"
    )]
    pub ortho_height: f32,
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
            ortho_height: 0.0,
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
        if !(0.0..=1000.0).contains(&self.ortho_height) {
            return Err("ortho_height must be in [0, 1000]".into());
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
    #[reflect(
        range = 2.0..=1000.0,
        speed = 1.0,
        doc = "Metres to each side of the box in which there are shadows. A smaller one has sharper shadows"
    )]
    pub shadow_size: f32,
    #[reflect(speed = 0.5, doc = "Middle of that box")]
    pub shadow_center: DVec3,
    #[reflect(doc = "Keeps the box around the camera instead")]
    pub shadow_follow: bool,
}

impl Default for DirectionalLight {
    fn default() -> Self {
        Self {
            direction: Vec3::new(0.55, 0.72, 0.42).normalize(),
            color: Color::rgb(1.0, 0.94, 0.84),
            intensity: 3.4,
            cast_shadows: true,
            shadow_size: 68.0,
            shadow_center: DVec3::new(0.0, 5.0, -2.0),
            shadow_follow: false,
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
        self.shadow_size = self.shadow_size.clamp(2.0, 1000.0);
        Ok(())
    }
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq)]
#[reflect(
    id = "core.point_light",
    category = "Render",
    persist,
    validate = Self::validate,
    doc = "Shines to all sides from the middle of the object. It casts no shadows, so it also shines through walls"
)]
pub struct PointLight {
    #[reflect(color)]
    pub color: Color,
    #[reflect(range = 0.0..=1000.0, speed = 0.1, doc = "Brightness at a distance of 1 m")]
    pub intensity: f32,
    #[reflect(range = 0.01..=1000.0, speed = 0.1, doc = "Metres after which it ends, whatever the scale")]
    pub range: f32,
}

impl Default for PointLight {
    fn default() -> Self {
        Self {
            color: Color::WHITE,
            intensity: 1.0,
            range: 5.0,
        }
    }
}

impl PointLight {
    fn validate(&mut self) -> Result<(), String> {
        self.intensity = self.intensity.clamp(0.0, 1000.0);
        self.range = self.range.clamp(0.01, 1000.0);
        Ok(())
    }
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq)]
#[reflect(
    id = "core.spot_light",
    category = "Render",
    persist,
    validate = Self::validate,
    doc = "Shines in a cone along -z of the object. It casts no shadows, so it also shines through walls"
)]
pub struct SpotLight {
    #[reflect(color)]
    pub color: Color,
    #[reflect(range = 0.0..=1000.0, speed = 0.1, doc = "Brightness at a distance of 1 m")]
    pub intensity: f32,
    #[reflect(range = 0.01..=1000.0, speed = 0.1, doc = "Metres after which it ends, whatever the scale")]
    pub range: f32,
    #[reflect(
        range = 0.1..=80.0,
        speed = 0.5,
        doc = "Degrees from the middle up to which it is at its brightest, at most outer_deg"
    )]
    pub inner_deg: f32,
    #[reflect(range = 0.1..=80.0, speed = 0.5, doc = "Degrees from the middle at which it ends")]
    pub outer_deg: f32,
}

impl Default for SpotLight {
    fn default() -> Self {
        Self {
            color: Color::WHITE,
            intensity: 1.0,
            range: 5.0,
            inner_deg: 20.0,
            outer_deg: 30.0,
        }
    }
}

impl SpotLight {
    fn validate(&mut self) -> Result<(), String> {
        self.intensity = self.intensity.clamp(0.0, 1000.0);
        self.range = self.range.clamp(0.01, 1000.0);
        self.outer_deg = self.outer_deg.clamp(0.1, 80.0);
        self.inner_deg = self.inner_deg.clamp(0.1, self.outer_deg);
        Ok(())
    }
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq)]
#[reflect(
    id = "core.fog_volume",
    category = "Render",
    persist,
    validate = Self::validate,
    doc = "Box of even fog around the object, in which the sun shows its rays. The 8 nearest ones are drawn"
)]
pub struct FogVolume {
    #[reflect(speed = 0.1, doc = "Metres, multiplied by the scale of the object")]
    pub size: Vec3,
    #[reflect(range = 0.0..=10.0, speed = 0.005, doc = "How much light a metre takes away, whatever the scale")]
    pub extinction: f32,
    #[reflect(range = 0.0..=1.0, speed = 0.02, doc = "Part of it that is scattered and not swallowed")]
    pub albedo: f32,
    #[reflect(
        range = -0.99..=0.99,
        speed = 0.02,
        doc = "Above zero it is brighter towards the sun, below with the sun behind"
    )]
    pub asymmetry: f32,
    #[reflect(range = 1.0..=128.0, doc = "Pieces of the way through it. More show finer shadows in it")]
    pub samples: u32,
}

impl Default for FogVolume {
    fn default() -> Self {
        Self {
            size: Vec3::ONE,
            extinction: 0.5,
            albedo: 0.8,
            asymmetry: 0.0,
            samples: 32,
        }
    }
}

impl FogVolume {
    fn validate(&mut self) -> Result<(), String> {
        if self.size.x <= 0.0 || self.size.y <= 0.0 || self.size.z <= 0.0 {
            return Err("size must be > 0".into());
        }
        if self.extinction < 0.0 {
            return Err("extinction must be >= 0".into());
        }
        self.albedo = self.albedo.clamp(0.0, 1.0);
        self.asymmetry = self.asymmetry.clamp(-0.99, 0.99);
        self.samples = self.samples.clamp(1, 128);
        Ok(())
    }
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq)]
#[reflect(
    id = "core.atmosphere",
    category = "Render",
    persist,
    validate = Self::validate,
    doc = "Sky and haze of the whole scene. The first one counts"
)]
pub struct Atmosphere {
    #[reflect(color, doc = "What far things fade into")]
    pub fog_color: Color,
    #[reflect(range = 0.0..=1.0, speed = 0.0005, doc = "1 / metres after which most is faded, 0 for none")]
    pub fog_density: f32,
    #[reflect(color)]
    pub sky_zenith: Color,
    #[reflect(color)]
    pub sky_horizon: Color,
    #[reflect(color, doc = "Below the horizon, also the light from there")]
    pub ground: Color,
}

impl Default for Atmosphere {
    fn default() -> Self {
        Self {
            fog_color: Color::rgb(0.28, 0.46, 0.72),
            fog_density: 0.0042,
            sky_zenith: Color::rgb(0.05, 0.16, 0.52),
            sky_horizon: Color::rgb(0.28, 0.48, 0.78),
            ground: Color::rgb(0.09, 0.12, 0.08),
        }
    }
}

impl Atmosphere {
    fn validate(&mut self) -> Result<(), String> {
        self.fog_density = self.fog_density.clamp(0.0, 1.0);
        Ok(())
    }
}

#[derive(Reflect, Clone, Debug, PartialEq)]
#[reflect(
    id = "core.decal",
    category = "Render",
    persist,
    validate = Self::validate,
    doc = "Flat picture on the xy plane of the object, seen from both sides and lit by nothing"
)]
pub struct Decal {
    #[reflect(speed = 0.05, doc = "Metres, multiplied by the scale of the object")]
    pub size: Vec2,
    #[reflect(color, doc = "Multiplies the picture")]
    pub color: Color,
    #[reflect(doc = "Path of a .png or .jpg asset, or nothing for the colour alone")]
    pub texture: String,
    #[reflect(range = 0.0..=600.0, speed = 0.1, doc = "Seconds until it is gone, 0 for never")]
    pub lifetime: f32,
    #[reflect(doc = "Grows fainter all the time instead of vanishing at once")]
    pub fade: bool,
    #[reflect(
        read_only,
        skip_serialize,
        doc = "Seconds since it is there. Changing anything else starts it again"
    )]
    pub age: f32,
}

impl Default for Decal {
    fn default() -> Self {
        Self {
            size: Vec2::new(1.0, 1.0),
            color: Color::WHITE,
            texture: String::new(),
            lifetime: 0.0,
            fade: true,
            age: 0.0,
        }
    }
}

impl Decal {
    /// What is left of its colour, from 1 to 0.
    pub fn strength(&self) -> f32 {
        let is_over = self.lifetime > 0.0 && self.age >= self.lifetime;
        match (is_over, self.fade && self.lifetime > 0.0) {
            (true, _) => 0.0,
            (false, true) => 1.0 - self.age / self.lifetime,
            (false, false) => 1.0,
        }
    }

    fn validate(&mut self) -> Result<(), String> {
        check_decal(self.size, &mut self.color, &mut self.lifetime)
    }
}

fn check_decal(size: Vec2, color: &mut Color, lifetime: &mut f32) -> Result<(), String> {
    let is_size = |v: f32| v > 0.0 && v <= 1000.0;
    if !is_size(size.x) || !is_size(size.y) {
        return Err("size must be > 0 and at most 1000".into());
    }
    let [r, g, b, a] = color.to_rgba_array().map(|c| c.clamp(0.0, 1.0));
    *color = Color::rgba(r, g, b, a);
    if *lifetime != 0.0 {
        *lifetime = lifetime.clamp(0.01, 600.0);
    }
    Ok(())
}

#[derive(Reflect, Clone, Debug, PartialEq)]
#[reflect(
    id = "core.trigger_decal",
    category = "Render",
    persist,
    validate = Self::validate,
    doc = "Next to a Trigger: whatever comes in leaves a Decal at the place of the zone"
)]
pub struct TriggerDecal {
    #[reflect(speed = 0.05, doc = "Metres, multiplied by the scale of the object")]
    pub size: Vec2,
    #[reflect(color, doc = "Multiplies the picture")]
    pub color: Color,
    #[reflect(doc = "Path of a .png or .jpg asset, or nothing for the colour alone")]
    pub texture: String,
    #[reflect(range = 0.0..=600.0, speed = 0.1, doc = "Seconds until it is gone, 0 for never")]
    pub lifetime: f32,
    #[reflect(doc = "Grows fainter all the time instead of vanishing at once")]
    pub fade: bool,
    #[reflect(doc = "Whoever goes out takes all marks of this zone away")]
    pub despawn_on_exit: bool,
}

impl Default for TriggerDecal {
    fn default() -> Self {
        let Decal {
            size,
            color,
            texture,
            lifetime,
            fade,
            ..
        } = Decal::default();
        Self {
            size,
            color,
            texture,
            lifetime,
            fade,
            despawn_on_exit: false,
        }
    }
}

impl TriggerDecal {
    /// The mark that it makes.
    pub fn decal(&self) -> Decal {
        Decal {
            size: self.size,
            color: self.color,
            texture: self.texture.clone(),
            lifetime: self.lifetime,
            fade: self.fade,
            age: 0.0,
        }
    }

    fn validate(&mut self) -> Result<(), String> {
        check_decal(self.size, &mut self.color, &mut self.lifetime)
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
    registry.register::<PointLight>();
    registry.register::<SpotLight>();
    registry.register::<FogVolume>();
    registry.register::<Atmosphere>();
    registry.register::<Decal>();
    registry.register::<TriggerDecal>();
    registry.register::<MeshRenderer>();
    registry.register::<Sprite>();
    registry.register::<SpriteAnimation>();
    registry.register::<Tilemap>();
}
