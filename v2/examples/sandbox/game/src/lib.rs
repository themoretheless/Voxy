//! Sandbox game demonstrating 3D PBR + Voxel World + Reflect + Physics
//! with ZERO dependency on `v2_editor`.

mod arcade;
mod figure;
mod ui;

pub use arcade::ARCADE;
pub use figure::FIGURE;
use figure::{SOLE, STANCE, WALK_SPEED, figure};
use std::sync::OnceLock;
pub use ui::WORDS;
use v2_animation::{AnimationGraph, Animator, ContactKey, Foot, FootPlacement, Locomotion};
use v2_assets::{AudioClip, Generator, encode_wav_adpcm};
use v2_audio::{AudioBus, AudioBuses, AudioListener, AudioSource, ReverbZone, Rolloff, spawn_sfx};
use v2_ecs::{
    Active, Camera3D, Decal, DirectionalLight, Entity, FogVolume, Inactive, MeshRenderer, Name,
    Parent, PointLight, Reflect, SpotLight, TransformComponent, TriggerDecal, TypeRegistry, World,
};
use v2_math::{Color, DVec3, Quat, Ray, Vec2, Vec3};
use v2_physics::{
    BoxCollider, CapsuleCollider, CharacterController, Joint, JointKind, Layers, MeshCollider,
    Mover, RigidBody, SceneGroup, SceneSwitch, SphereCollider, Surface, Trigger,
};
use v2_runtime::{
    EmbeddedFiles, FrameStats, GamePlugin, InputAction, InputKey, InputState, MAIN_SCENE, MouseBtn,
    load_scene,
};
use v2_ui::UiDrawList;
use v2_ui::game::ui_clicked;
use v2_world::{BlockId, VoxelWorld, raycast_voxels};

#[derive(Reflect, Clone, Copy, Debug, Default)]
#[reflect(
    id = "sandbox.rotator",
    category = "Sandbox",
    persist,
    doc = "Continuous rotation in deg/sec"
)]
pub struct Rotator {
    #[reflect(speed = 5.0)]
    pub speed_deg: Vec3,
}

#[derive(Reflect, Clone, Copy, Debug)]
#[reflect(
    id = "sandbox.builder",
    category = "Sandbox",
    persist,
    doc = "Currently selected voxel block"
)]
pub struct BuilderState {
    #[reflect(range = 1.0..=10.0, speed = 1.0)]
    pub selected_block: u32,
    #[reflect(read_only, doc = "Blocks placed so far")]
    pub placed: u32,
}

impl Default for BuilderState {
    fn default() -> Self {
        Self {
            selected_block: BlockId::BRICK.0 as u32,
            placed: 0,
        }
    }
}

#[derive(Reflect, Clone, Copy, Debug)]
#[reflect(
    id = "sandbox.welcome",
    category = "Sandbox",
    persist,
    doc = "Next to a Trigger: the target spins faster while a character is in the zone"
)]
pub struct Welcome {
    #[reflect(entity, doc = "Object with a Rotator")]
    pub target: Entity,
    #[reflect(speed = 0.1)]
    pub times: f32,
}

impl Default for Welcome {
    fn default() -> Self {
        Self {
            target: Entity::INVALID,
            times: 5.0,
        }
    }
}

#[derive(Reflect, Clone, Copy, Debug)]
#[reflect(
    id = "sandbox.lift",
    category = "Sandbox",
    persist,
    validate = Self::validate,
    doc = "Takes a platform up and down between two heights"
)]
pub struct Lift {
    #[reflect(speed = 0.1)]
    pub low: f32,
    #[reflect(speed = 0.1)]
    pub high: f32,
    #[reflect(range = 1.0..=60.0, speed = 0.5, doc = "Seconds up and down again")]
    pub period: f32,
    #[reflect(read_only, doc = "Seconds since it was at the bottom")]
    pub time: f32,
}

impl Default for Lift {
    fn default() -> Self {
        Self {
            low: 0.0,
            high: 3.0,
            period: 8.0,
            time: 0.0,
        }
    }
}

impl Lift {
    fn validate(&mut self) -> Result<(), String> {
        if self.period > 0.0 {
            return Ok(());
        }
        Err("period must be > 0".into())
    }
}

#[derive(Reflect, Clone, Debug)]
#[reflect(
    id = "sandbox.door",
    category = "Sandbox",
    persist,
    doc = "Next to a Trigger: a character that comes in goes on in another scene"
)]
pub struct Door {
    #[reflect(doc = "Name of the scene, `main` for the first one")]
    pub scene: String,
}

impl Default for Door {
    fn default() -> Self {
        Self {
            scene: MAIN_SCENE.into(),
        }
    }
}

/// Goes from point to point and rests at each of them.
#[derive(Reflect, Clone, Debug, Default)]
#[reflect(
    id = "sandbox.stroller",
    category = "Sandbox",
    persist,
    doc = "Next to a CharacterController: walks through the points over and over"
)]
pub struct Stroller {
    pub points: Vec<Vec3>,
    #[reflect(range = 0.0..=10.0, speed = 0.1, doc = "Seconds at each point")]
    pub rest: f32,
    #[reflect(read_only)]
    pub next: u32,
    #[reflect(read_only)]
    pub waited: f32,
}

/// The character that somebody plays.
fn find_player(world: &World) -> Option<Entity> {
    let mut all = world.iter::<CharacterController>().map(|(e, _)| e);
    all.find(|&e| !world.has::<Stroller>(e))
}

fn stroll(world: &mut World, dt: f32) {
    let strollers = world.iter::<Stroller>().map(|(e, s)| (e, s.clone()));
    let strollers = strollers.filter(|(e, _)| !world.has::<Inactive>(*e));
    for (e, mut stroller) in strollers.collect::<Vec<_>>() {
        let Some(&goal) = stroller.points.get(stroller.next as usize) else {
            continue;
        };
        let Some(place) = world.get::<TransformComponent>(e).copied() else {
            continue;
        };
        let mut way = goal - place.position.as_vec3();
        way.y = 0.0;
        let left = way.length();
        if left < 0.05 {
            way = Vec3::ZERO;
            stroller.waited += dt;
            if stroller.waited >= stroller.rest {
                stroller.waited = 0.0;
                stroller.next = (stroller.next + 1) % stroller.points.len() as u32;
            }
        }
        if let Some(cc) = world.get_mut::<CharacterController>(e) {
            let wish = way.normalize_or_zero() * WALK_SPEED;
            (cc.velocity.x, cc.velocity.z) = (wish.x, wish.z);
        }
        // Turns with the shoulder first, not at once.
        if left > 0.05
            && let Some(place) = world.get_mut::<TransformComponent>(e)
        {
            let look = Quat::from_rotation_y(way.x.atan2(way.z));
            place.rotation = place.rotation.slerp(look, (6.0 * dt).min(1.0)).normalize();
        }
        world.insert(e, stroller);
    }
}

/// State machine of the figure that waves.
pub const GREETER: &str = "animations/greeter.graph.json";

fn spawn_figure(world: &mut World, name: &str, at: DVec3, color: u32) -> Entity {
    let e = world.spawn();
    world.insert(e, Name::new(name));
    world.insert(e, TransformComponent::from_position(at));
    let look = MeshRenderer {
        mesh: FIGURE.into(),
        base_color: Color::hex(color),
        ..MeshRenderer::default()
    };
    world.insert(e, look);
    let animator = Animator {
        offset: Vec3::new(0.0, -0.85, 0.0),
        ..Animator::default()
    };
    world.insert(e, animator);
    e
}

fn foot(side: &str, stands_from: f32) -> Foot {
    let joint = |name: &str| format!("{name}_{side}");
    let x = if side == "l" { 0.1 } else { -0.1 };
    // It takes hold a little after it has come down and lets go a little before it lifts.
    let weight = |phase: f32| {
        let own = (phase - stands_from).rem_euclid(1.0) / STANCE;
        if (0.05..=0.9).contains(&own) {
            1.0
        } else {
            0.0
        }
    };
    let phases = (0..=20).map(|i| i as f32 / 20.0);
    let contacts = phases.map(|phase| ContactKey {
        clip: "walk".into(),
        phase,
        weight: weight(phase),
    });
    let airborne = ["rise", "fall"].into_iter().flat_map(|clip| {
        [0.0, 1.0].map(|phase| ContactKey {
            clip: clip.into(),
            phase,
            weight: 0.0,
        })
    });
    Foot {
        hip: joint("thigh"),
        knee: joint("shin"),
        ankle: joint("foot"),
        sole: Vec3::new(0.0, -SOLE, 0.0),
        pole: Vec3::new(x, 0.5, 5.0),
        plant_distance: 0.14,
        contacts: contacts.chain(airborne).collect(),
        ..Foot::default()
    }
}

/// One who walks up and down over some steps, and one who waves to whoever comes to the beacon.
fn spawn_figures(world: &mut World) {
    for (x, high) in [(-6.0, 0.2), (-5.4, 0.4), (-4.8, 0.2)] {
        let at = DVec3::new(x, 6.0 + 0.5 * f64::from(high), -3.2);
        spawn_box(world, "Step", at, Vec3::new(0.6, high, 1.4), 0x8C8375);
    }
    let at = DVec3::new(-7.2, 6.86, -3.2);
    let walker = spawn_figure(world, "Stroller", at, 0xFFFFFF);
    let body = CharacterController {
        half_extents: Vec3::new(0.25, 0.85, 0.25),
        jump_speed: 4.0,
        step_height: 0.3,
        ..CharacterController::default()
    };
    world.insert(walker, body);
    let ways = Locomotion {
        idle: "idle".into(),
        moving: "walk".into(),
        rising: "rise".into(),
        falling: "fall".into(),
        ..Locomotion::default()
    };
    world.insert(walker, ways);
    let feet = vec![foot("l", 0.0), foot("r", 0.5)];
    world.insert(walker, FootPlacement { feet });
    let points = [(-3.8, -3.2), (-7.2, -3.2)];
    let stroller = Stroller {
        points: points.map(|(x, z)| Vec3::new(x, 6.0, z)).to_vec(),
        rest: 1.2,
        ..Stroller::default()
    };
    world.insert(walker, stroller);

    let greeter = spawn_figure(world, "Greeter", DVec3::new(2.6, 6.85, 1.6), 0xE8C9A0);
    let collider = BoxCollider {
        half_extents: Vec3::new(0.25, 0.85, 0.2),
        is_static: true,
    };
    world.insert(greeter, collider);
    let graph = AnimationGraph {
        graph: GREETER.into(),
        ..AnimationGraph::default()
    };
    world.insert(greeter, graph);
}

/// Two arrows on a pole. A test of the sandbox editor makes this file.
pub const SIGNPOST: &str = "models/signpost.glb";

fn spawn_signpost(world: &mut World) {
    let e = world.spawn();
    world.insert(e, Name::new("Signpost"));
    let place = TransformComponent {
        rotation: Quat::from_rotation_y(0.35),
        ..TransformComponent::from_position(DVec3::new(-1.6, 6.0, 1.2))
    };
    world.insert(e, place);
    let look = MeshRenderer {
        mesh: SIGNPOST.into(),
        base_color: Color::WHITE,
        ..MeshRenderer::default()
    };
    world.insert(e, look);
    world.insert(e, MeshCollider::default());
}

fn spawn_box(world: &mut World, name: &str, position: DVec3, scale: Vec3, color: u32) -> Entity {
    let e = world.spawn();
    world.insert(e, Name::new(name));
    let transform = TransformComponent {
        scale,
        ..TransformComponent::from_position(position)
    };
    world.insert(e, transform);
    let look = MeshRenderer {
        base_color: Color::hex(color),
        roughness: 0.6,
        ..MeshRenderer::default()
    };
    world.insert(e, look);
    world.insert(e, BoxCollider::default());
    e
}

fn make_dynamic(world: &mut World, e: Entity, body: RigidBody) {
    let collider = BoxCollider {
        is_static: false,
        ..BoxCollider::default()
    };
    world.insert(e, collider);
    world.insert(e, body);
}

/// Motor-driven vane on top of the steel pillar. A crate or the player can hold it back.
fn spawn_vane(world: &mut World) {
    let pillar = world
        .iter::<Name>()
        .find(|(_, n)| n.value == "SteelPillar")
        .map(|(e, _)| e);
    let at = DVec3::new(4.2, 8.75, 1.8);
    let vane = spawn_box(world, "Vane", at, Vec3::new(2.4, 0.16, 0.3), 0x3FB9B0);
    make_dynamic(world, vane, RigidBody::default());
    let joint = Joint::connect(world, vane, pillar, JointKind::Hinge, at, Vec3::Y);
    if let Some(joint) = joint {
        let motor = Joint {
            motor_speed: 90.0,
            motor_torque: 10.0,
            ..joint
        };
        world.insert(vane, motor);
    }
}

/// Lantern on a chain that swings when touched.
fn spawn_lantern(world: &mut World) {
    let post = DVec3::new(-2.6, 7.6, 3.6);
    spawn_box(
        world,
        "LanternPost",
        post,
        Vec3::new(0.2, 3.2, 0.2),
        0x6B4A2E,
    );
    let arm = DVec3::new(-2.0, 9.1, 3.6);
    let mut above = spawn_box(
        world,
        "LanternArm",
        arm,
        Vec3::new(1.4, 0.16, 0.16),
        0x6B4A2E,
    );
    let (x, mut y, z) = (-1.45, 9.02, 3.6);
    let links = [("ChainLink", 0.35), ("ChainLink", 0.35), ("Lantern", 0.4)];
    for (i, (name, height)) in links.into_iter().enumerate() {
        let last = i + 1 == links.len();
        let width = if last { 0.34 } else { 0.08 };
        let position = DVec3::new(x, y - height as f64 * 0.5, z);
        let scale = Vec3::new(width, height, width);
        let link = spawn_box(world, name, position, scale, 0xF6C453);
        let body = RigidBody {
            mass: if last { 2.0 } else { 0.5 },
            linear_damping: 0.2,
            angular_damping: 0.8,
            ..RigidBody::default()
        };
        make_dynamic(world, link, body);
        if last && let Some(look) = world.get_mut::<MeshRenderer>(link) {
            look.emissive = Vec3::new(1.6, 1.0, 0.35);
            let light = PointLight {
                color: Color::rgb(1.0, 0.62, 0.22),
                intensity: 6.0,
                range: 6.0,
            };
            world.insert(link, light);
        }
        let pivot = DVec3::new(x, y, z);
        let joint = Joint::connect(world, link, Some(above), JointKind::Point, pivot, Vec3::Y);
        if let Some(joint) = joint {
            world.insert(link, joint);
        }
        above = link;
        y -= height as f64;
    }
}

/// Stool made of five boxes that falls, slides and tips over as one body.
fn spawn_stool(world: &mut World) {
    let at = DVec3::new(-0.9, 6.77, 4.4);
    let seat = spawn_box(world, "Stool", at, Vec3::new(0.9, 0.12, 0.9), 0xA9713F);
    let body = RigidBody {
        mass: 4.0,
        ..RigidBody::default()
    };
    make_dynamic(world, seat, body);
    for (x, z) in [(-0.36, -0.36), (0.36, -0.36), (-0.36, 0.36), (0.36, 0.36)] {
        let foot = at + DVec3::new(x, -0.41, z);
        let leg = spawn_box(
            world,
            "StoolLeg",
            foot,
            Vec3::new(0.12, 0.7, 0.12),
            0x6B4A2E,
        );
        world.insert(leg, Parent { entity: seat });
    }
}

/// Log that rolls away when it is kicked.
fn spawn_log(world: &mut World) {
    let scale = Vec3::new(0.5, 0.9, 0.5);
    let at = DVec3::new(0.7, 6.25, 5.4);
    let log = spawn_box(world, "Log", at, scale, 0x7A5230);
    world.remove::<BoxCollider>(log);
    let collider = CapsuleCollider {
        is_static: false,
        ..CapsuleCollider::default()
    };
    world.insert(log, collider);
    let body = RigidBody {
        mass: 6.0,
        ..RigidBody::default()
    };
    world.insert(log, body);
    if let Some(look) = world.get_mut::<MeshRenderer>(log) {
        look.mesh = "capsule".into();
    }
    if let Some(tr) = world.get_mut::<TransformComponent>(log) {
        tr.rotation = Quat::from_axis_angle(Vec3::Z, std::f32::consts::FRAC_PI_2);
    }
}

/// Two pads that feel different under the same crate: ice and a trampoline.
fn spawn_pads(world: &mut World) {
    let pads = [
        ("Ice", -5.8, 0xBFE3EE, 0.02, 0.0),
        ("Trampoline", 5.8, 0x4B5A8A, 0.6, 0.9),
    ];
    for (name, x, color, friction, restitution) in pads {
        let (at, size) = (DVec3::new(x, 6.1, 4.4), Vec3::new(2.6, 0.2, 2.6));
        let pad = spawn_box(world, name, at, size, color);
        let surface = Surface {
            friction,
            restitution,
        };
        world.insert(pad, surface);
        let above = at + DVec3::new(0.0, 2.4, 0.0);
        let label = format!("{name}Crate");
        let load = spawn_box(world, &label, above, Vec3::splat(0.6), 0xB98A55);
        make_dynamic(world, load, RigidBody::default());
    }
}

/// Things to climb and to ride on: stairs, a lift and a carousel.
fn spawn_rides(world: &mut World) {
    for i in 1..=4 {
        let high = 0.25 * i as f32;
        let at = DVec3::new(-1.0 + 0.5 * i as f64, 6.0 + 0.5 * high as f64, -3.6);
        spawn_box(world, "Stair", at, Vec3::new(0.5, high, 1.6), 0x8C8375);
    }
    let (low, size) = (6.1, Vec3::new(2.0, 0.2, 2.0));
    let lift = spawn_box(world, "Lift", DVec3::new(6.4, low, -0.6), size, 0xC98A2B);
    let swing = Lift {
        low: low as f32,
        high: 9.0,
        ..Lift::default()
    };
    world.insert(lift, swing);
    let (at, size) = (DVec3::new(-5.2, 6.1, -0.4), Vec3::new(2.8, 0.2, 2.8));
    let carousel = spawn_box(world, "Carousel", at, size, 0x7C5AA6);
    let mover = Mover {
        turn: 30.0,
        ..Mover::default()
    };
    world.insert(carousel, mover);
}

fn spawn_zone(world: &mut World, name: &str, at: DVec3, half_extents: Vec3) -> Entity {
    let zone = world.spawn();
    world.insert(zone, Name::new(name));
    world.insert(zone, TransformComponent::from_position(at));
    let collider = BoxCollider {
        half_extents,
        is_static: true,
    };
    world.insert(zone, collider);
    world.insert(zone, Trigger::default());
    zone
}

/// Sign that goes round with the post it hangs on.
fn spawn_sign(world: &mut World) {
    let at = DVec3::new(-5.0, 7.2, 4.6);
    let post = spawn_box(world, "SignPost", at, Vec3::new(0.16, 2.4, 0.16), 0x6B4A2E);
    let speed_deg = Vec3::new(0.0, 24.0, 0.0);
    world.insert(post, Rotator { speed_deg });
    let at = at + DVec3::new(0.52, 0.85, 0.0);
    let sign = spawn_box(world, "Sign", at, Vec3::new(0.9, 0.5, 0.06), 0xE8B954);
    world.insert(sign, Parent { entity: post });
}

/// Night falls for a player who walks to the east end of the island, and day breaks on the way
/// back.
fn spawn_night(world: &mut World, sun: Entity) {
    let group = |name: &str| SceneGroup { name: name.into() };
    let moon = world.spawn();
    world.insert(moon, Name::new("MoonLight"));
    let light = DirectionalLight {
        direction: Vec3::new(-0.45, 0.8, 0.3).normalize(),
        color: Color::rgb(0.45, 0.6, 1.0),
        intensity: 0.7,
        ..DirectionalLight::default()
    };
    world.insert(moon, light);
    world.insert(moon, Active { on: false });
    world.insert(moon, group("night"));
    world.insert(sun, group("day"));
    for (name, x, enable, disable) in [
        ("DayZone", 12.0, "day", "night"),
        ("NightZone", 17.0, "night", "day"),
    ] {
        let half = Vec3::new(1.5, 8.0, 20.0);
        let zone = spawn_zone(world, name, DVec3::new(x, 8.0, 0.0), half);
        let switch = SceneSwitch {
            actor: "player".into(),
            enable: vec![enable.into()],
            disable: vec![disable.into()],
        };
        world.insert(zone, switch);
    }
}

/// Way down to the other scene of the project.
fn spawn_cellar_door(world: &mut World) {
    let at = DVec3::new(-7.9, 7.1, 0.5);
    spawn_box(world, "CellarDoor", at, Vec3::new(0.2, 2.2, 1.6), 0x3A2A1C);
    let half = Vec3::new(0.35, 1.1, 0.8);
    let zone = spawn_zone(
        world,
        "CellarEntrance",
        at + DVec3::new(0.5, 0.0, 0.0),
        half,
    );
    let scene = "cellar".to_string();
    world.insert(zone, Door { scene });
}

/// Door to a land without an end, in which a bridge grows where somebody comes to the shore.
fn spawn_wilds_door(world: &mut World) {
    let at = DVec3::new(-3.0, 7.1, 9.9);
    spawn_box(world, "WildsDoor", at, Vec3::new(1.6, 2.2, 0.2), 0x2F5D3A);
    let half = Vec3::new(0.8, 1.1, 0.35);
    let zone = spawn_zone(world, "WildsEntrance", at - DVec3::new(0.0, 0.0, 0.5), half);
    let scene = "wilds".to_string();
    world.insert(zone, Door { scene });
}

/// The player is in it besides the layer of everything else.
const PLAYER_LAYER: u32 = 2;

/// Zone around the beacon in which it notices the player.
fn spawn_welcome_zone(world: &mut World, beacon: Entity) {
    // Its xy plane lies on the ground, for the mark that it leaves there.
    let half = Vec3::new(3.6, 3.6, 4.0);
    let zone = spawn_zone(world, "BeaconZone", DVec3::new(0.5, 6.02, 0.5), half);
    if let Some(tr) = world.get_mut::<TransformComponent>(zone) {
        tr.rotation = Quat::from_axis_angle(Vec3::X, -std::f32::consts::FRAC_PI_2);
    }
    let welcome = Welcome {
        target: beacon,
        ..Welcome::default()
    };
    world.insert(zone, welcome);
    // The square on the ground is there as long as somebody is.
    let square = TriggerDecal {
        size: Vec2::new(7.2, 7.2),
        color: Color::rgba(0.25, 0.85, 0.8, 0.35),
        despawn_on_exit: true,
        ..TriggerDecal::default()
    };
    world.insert(zone, square);
    // Crates do not count.
    let layers = Layers {
        mask: PLAYER_LAYER,
        ..Layers::default()
    };
    world.insert(zone, layers);
}

/// Everything the player can do. The keys can be changed in the inspector, in the game with F2.
fn spawn_actions(world: &mut World) {
    let stick = |name, positive, negative| InputAction {
        dead_zone: 0.05,
        ..InputAction::new(name, positive, negative)
    };
    let actions = [
        stick("move_x", "D, Pad LX", "A"),
        stick("move_z", "S, Pad LY", "W"),
        stick("look_x", "Right, Pad RX", "Left"),
        stick("look_y", "Down, Pad RY", "Up"),
        InputAction::new("jump", "Space, Pad South", ""),
        InputAction::new("dig", "Mouse Left, Pad RT", ""),
        InputAction::new("place", "Mouse Right, Pad LT", ""),
        InputAction::new("slot_1", "1, Pad Left", ""),
        InputAction::new("slot_2", "2, Pad Up", ""),
        InputAction::new("slot_3", "3, Pad Right", ""),
        InputAction::new("slot_4", "4, Pad Down", ""),
    ];
    for action in actions {
        let e = world.spawn();
        world.insert(e, Name::new(format!("Input {}", action.name)));
        world.insert(e, action);
    }
}

/// Burnt spot with clear edges.
pub const SCORCH: &str = "textures/scorch.png";

/// Light under the arch, fog over the shore and a burnt spot on the plaza.
fn spawn_air(world: &mut World) {
    let down = Quat::from_axis_angle(Vec3::X, -std::f32::consts::FRAC_PI_2);
    let mut place = |name: &str, x, y, z, rotation| {
        let e = world.spawn();
        world.insert(e, Name::new(name));
        let position = DVec3::new(x, y, z);
        let tr = TransformComponent {
            rotation,
            ..TransformComponent::from_position(position)
        };
        world.insert(e, tr);
        e
    };
    let spot = place("ArchSpot", 0.5, 11.4, -11.5, down);
    let shore = place("ShoreFog", 15.0, 7.0, 8.0, Quat::IDENTITY);
    let burnt = place("Scorch", 3.4, 6.01, 5.6, down);
    let light = SpotLight {
        color: Color::rgb(1.0, 0.82, 0.55),
        intensity: 40.0,
        range: 9.0,
        ..SpotLight::default()
    };
    world.insert(spot, light);
    let fog = FogVolume {
        size: Vec3::new(12.0, 6.0, 12.0),
        extinction: 0.08,
        albedo: 0.75,
        asymmetry: 0.15,
        samples: 24,
    };
    world.insert(shore, fog);
    let mark = Decal {
        size: Vec2::new(1.8, 1.8),
        texture: SCORCH.into(),
        ..Decal::default()
    };
    world.insert(burnt, mark);
}

/// Long enough to be read from its file while it plays.
pub const WIND: &str = "sounds/wind.wav";

/// Wind and a low hum, 20 s that end as they begin.
fn wind() -> Vec<u8> {
    static FILE: OnceLock<Vec<u8>> = OnceLock::new();
    let file = FILE.get_or_init(|| {
        const RATE: usize = 22_050;
        const LENGTH: usize = 20 * RATE;
        const FADE: usize = 2 * RATE;
        let mut seed = 7u32;
        let (mut low, mut lower) = (0.0f32, 0.0f32);
        let noise: Vec<f32> = (0..LENGTH + FADE)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let x = seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
                low += (x - low) * 0.08;
                lower += (low - lower) * 0.08;
                lower
            })
            .collect();
        // What waves in it has to fit in a whole number of times.
        let wave = |i: usize, times: f32| {
            let turn = i as f32 * times / LENGTH as f32;
            (turn.fract() * std::f32::consts::TAU).sin()
        };
        let sample = |i: usize| {
            // The end of the noise fades into what comes before its beginning.
            let back = (FADE.saturating_sub(i)) as f32 / FADE as f32;
            let noise = noise[i] * (1.0 - back).sqrt()
                + noise.get(LENGTH + i).unwrap_or(&0.0) * back.sqrt();
            let gust = 0.55 + 0.25 * wave(i, 3.0) + 0.2 * wave(i, 7.0);
            2.2 * noise * gust + 0.02 * wave(i, 1_100.0)
        };
        encode_wav_adpcm(&AudioClip {
            sample_rate: RATE as u32,
            channels: 1,
            samples: (0..LENGTH).map(|i| sample(i).clamp(-1.0, 1.0)).collect(),
        })
    });
    file.clone()
}

/// The arch in the north echoes, and a chime behind one of its pillars is hard to hear from the
/// front.
fn spawn_sounds(world: &mut World) {
    let place = |world: &mut World, name: &str, at: DVec3| {
        let e = world.spawn();
        world.insert(e, Name::new(name));
        world.insert(e, TransformComponent::from_position(at));
        e
    };
    let echo = place(world, "ArchEcho", DVec3::new(0.5, 9.5, -11.5));
    let zone = ReverbZone {
        size: Vec3::new(10.0, 7.0, 8.0),
        absorption: 0.12,
        wet: 0.4,
        ..ReverbZone::default()
    };
    world.insert(echo, zone);
    let chime = place(world, "ArchChime", DVec3::new(-3.5, 9.7, -13.5));
    let source = AudioSource {
        gain: 0.4,
        pitch: 0.75,
        looping: true,
        playing: true,
        max_distance: 18.0,
        rolloff: Rolloff::Linear,
        min_distance: 2.0,
        ..AudioSource::default()
    };
    world.insert(chime, source);
    let wind = place(world, "Wind", DVec3::new(0.0, 14.0, 0.0));
    let source = AudioSource {
        clip: WIND.into(),
        gain: 0.35,
        looping: true,
        playing: true,
        spatial: false,
        reverb: 0.0,
        bus: AudioBus::Ambience,
        ..AudioSource::default()
    };
    world.insert(wind, source);
    let volume = world.spawn();
    world.insert(volume, Name::new("Volume"));
    world.insert(volume, AudioBuses::default());
}

#[derive(Default)]
pub struct SandboxGame;

impl GamePlugin for SandboxGame {
    fn name(&self) -> &'static str {
        "Voxel Island Sandbox"
    }

    fn register_types(&mut self, types: &mut TypeRegistry) {
        types.register::<Rotator>();
        types.register::<BuilderState>();
        types.register::<Welcome>();
        types.register::<Lift>();
        types.register::<Door>();
        types.register::<Stroller>();
    }

    fn assets(&self) -> EmbeddedFiles {
        &[
            (SIGNPOST, include_bytes!("../assets/models/signpost.glb")),
            (WORDS, include_bytes!("../assets/text/sandbox.json")),
            (SCORCH, include_bytes!("../assets/textures/scorch.png")),
            (
                GREETER,
                include_bytes!("../assets/animations/greeter.graph.json"),
            ),
        ]
    }

    fn generated_assets(&self) -> Vec<(&'static str, Generator)> {
        vec![(WIND, wind), (ARCADE, arcade::sheet), (FIGURE, figure)]
    }

    fn setup_world(&mut self, world: &mut World, voxels: &mut VoxelWorld) {
        *voxels = VoxelWorld::generate_sandbox_island();

        // Warm golden afternoon sun casting crisp diagonal shadows across island & props.
        let sun = world.spawn();
        world.insert(sun, Name::new("SunLight"));
        world.insert(
            sun,
            DirectionalLight {
                direction: Vec3::new(0.62, 0.68, 0.39).normalize(),
                color: Color::rgb(1.0, 0.93, 0.80),
                intensity: 3.8,
                ..DirectionalLight::default()
            },
        );

        // Player standing clearly on the south stone plaza overlooking beacon, props, bridge & arch.
        let player = world.spawn();
        world.insert(player, Name::new("Player"));
        world.insert(
            player,
            TransformComponent {
                position: DVec3::new(0.5, 7.6, 7.2),
                rotation: Quat::from_euler_yxz(0.0, 0.08, 0.0),
                scale: Vec3::ONE,
            },
        );
        world.insert(
            player,
            Camera3D {
                fov_deg: 62.0,
                ..Camera3D::default()
            },
        );
        world.insert(
            player,
            CharacterController {
                yaw: 0.0,
                pitch: 0.08,
                step_height: 1.01,
                ..CharacterController::default()
            },
        );
        world.insert(player, BuilderState::default());
        world.insert(player, AudioListener::default());

        // Rotating emissive crystal beacon above the central stone pedestal.
        let beacon = world.spawn();
        world.insert(beacon, Name::new("CrystalBeacon"));
        world.insert(
            beacon,
            TransformComponent {
                position: DVec3::new(0.5, 9.6, 0.5),
                rotation: Quat::IDENTITY,
                scale: Vec3::splat(1.35),
            },
        );
        world.insert(
            beacon,
            MeshRenderer {
                mesh: "pyramid".into(),
                base_color: Color::hex(0x3FB9B0),
                roughness: 0.15,
                metallic: 0.35,
                emissive: Vec3::new(0.18, 0.95, 0.88),
                cast_shadows: true,
                ..MeshRenderer::default()
            },
        );
        world.insert(
            beacon,
            Rotator {
                speed_deg: Vec3::new(0.0, 52.0, 12.0),
            },
        );
        world.insert(
            beacon,
            BoxCollider {
                half_extents: Vec3::splat(0.55),
                is_static: true,
            },
        );
        world.insert(
            beacon,
            AudioSource {
                clip: "chime".into(),
                gain: 0.25,
                pitch: 1.0,
                looping: true,
                spatial: true,
                max_distance: 24.0,
                playing: true,
                ..AudioSource::default()
            },
        );

        struct PropSpec {
            label: &'static str,
            mesh: &'static str,
            pos: DVec3,
            scale: Vec3,
            color: Color,
            rough: f32,
            metal: f32,
            is_static: bool,
        }
        let props = [
            PropSpec {
                label: "GoldSphere",
                mesh: "sphere",
                pos: DVec3::new(-3.6, 7.1, 2.2),
                scale: Vec3::splat(1.35),
                color: Color::hex(0xE8B954),
                rough: 0.18,
                metal: 0.95,
                is_static: false,
            },
            PropSpec {
                label: "SteelPillar",
                mesh: "cylinder",
                pos: DVec3::new(4.2, 7.3, 1.8),
                scale: Vec3::new(0.9, 2.6, 0.9),
                color: Color::hex(0xB8C2CE),
                rough: 0.26,
                metal: 0.90,
                is_static: true,
            },
            PropSpec {
                label: "CeramicCube",
                mesh: "cube",
                pos: DVec3::new(-2.8, 6.8, -2.5),
                scale: Vec3::splat(1.1),
                color: Color::hex(0xD95D48),
                rough: 0.35,
                metal: 0.05,
                is_static: true,
            },
            PropSpec {
                label: "CopperCrate",
                mesh: "cube",
                pos: DVec3::new(3.4, 8.8, -2.2),
                scale: Vec3::splat(1.0),
                color: Color::hex(0xC87A50),
                rough: 0.30,
                metal: 0.85,
                is_static: false,
            },
        ];

        for p in props {
            let e = world.spawn();
            world.insert(e, Name::new(p.label));
            world.insert(
                e,
                TransformComponent {
                    position: p.pos,
                    rotation: Quat::IDENTITY,
                    scale: p.scale,
                },
            );
            world.insert(
                e,
                MeshRenderer {
                    mesh: p.mesh.into(),
                    base_color: p.color,
                    roughness: p.rough,
                    metallic: p.metal,
                    emissive: Vec3::ZERO,
                    cast_shadows: true,
                    ..MeshRenderer::default()
                },
            );
            let is_static = p.is_static;
            if p.mesh == "sphere" {
                world.insert(
                    e,
                    SphereCollider {
                        radius: 0.5,
                        is_static,
                    },
                );
            } else if p.mesh == "cylinder" {
                // Round, like it looks.
                world.insert(e, MeshCollider::default());
            } else {
                world.insert(
                    e,
                    BoxCollider {
                        half_extents: Vec3::splat(0.5),
                        is_static,
                    },
                );
            }
            if !p.is_static {
                world.insert(e, RigidBody::default());
            }
        }

        spawn_signpost(world);
        spawn_vane(world);
        spawn_lantern(world);
        spawn_stool(world);
        spawn_log(world);
        spawn_pads(world);
        spawn_rides(world);
        spawn_welcome_zone(world, beacon);

        // A pile of crates to walk into.
        for (row, count) in [(0, 3), (1, 2), (2, 1)] {
            for i in 0..count {
                let e = world.spawn();
                world.insert(e, Name::new(format!("Crate{row}{i}")));
                let x = 1.9 + (i as f64 + row as f64 * 0.5) * 0.65;
                let position = DVec3::new(x, 6.3 + row as f64 * 0.6, 3.6);
                world.insert(
                    e,
                    TransformComponent {
                        scale: Vec3::splat(0.6),
                        ..TransformComponent::from_position(position)
                    },
                );
                world.insert(
                    e,
                    MeshRenderer {
                        base_color: Color::hex(0xB98A55),
                        roughness: 0.75,
                        ..MeshRenderer::default()
                    },
                );
                world.insert(
                    e,
                    BoxCollider {
                        is_static: false,
                        ..BoxCollider::default()
                    },
                );
                world.insert(e, RigidBody::default());
            }
        }

        let layers = Layers {
            membership: 1 | PLAYER_LAYER,
            ..Layers::default()
        };
        world.insert(player, layers);
        world.insert(
            player,
            SceneGroup {
                name: "player".into(),
            },
        );
        spawn_sign(world);
        spawn_night(world, sun);
        spawn_cellar_door(world);
        spawn_wilds_door(world);
        spawn_air(world);
        spawn_sounds(world);
        spawn_figures(world);
        spawn_actions(world);
        arcade::spawn_arcade(world);
        arcade::spawn_signs(world);
        ui::spawn(world);
    }

    fn fixed_update(
        &mut self,
        world: &mut World,
        voxels: &mut VoxelWorld,
        input: &InputState,
        dt: f32,
    ) {
        // Zones that notice the player.
        let player = find_player(world);
        let (mut hurried, mut greeted) = (Vec::new(), Vec::new());
        for (zone, welcome) in world.iter::<Welcome>() {
            let player = |list: &[Entity]| list.iter().any(|&e| Some(e) == player);
            if let Some(trigger) = world.get::<Trigger>(zone) {
                if player(&trigger.inside) {
                    hurried.push(*welcome);
                }
                if player(&trigger.entered) {
                    let place = world.get::<TransformComponent>(welcome.target);
                    greeted.extend(place.map(|tr| tr.position));
                }
            }
        }
        for at in greeted {
            spawn_sfx(world, "chime", 0.6, 1.5, Some(at));
            let graphs = world.iter::<AnimationGraph>();
            let graphs = graphs.filter(|(_, g)| g.graph == GREETER).map(|(e, _)| e);
            for e in graphs.collect::<Vec<_>>() {
                if let Some(graph) = world.get_mut::<AnimationGraph>(e) {
                    graph.trigger("greet");
                }
            }
        }
        stroll(world, dt);

        arcade::play_steps(world);
        let doors: Vec<String> = (world.iter::<Door>())
            .filter(|(zone, _)| {
                let entered = world.get::<Trigger>(*zone).map(|t| t.entered.iter());
                let mut entered = entered.into_iter().flatten();
                entered.any(|&e| Some(e) == player)
            })
            .map(|(_, door)| door.scene.clone())
            .collect();
        for scene in doors {
            load_scene(world, scene);
        }
        // Where nothing can be built the key for the fourth block leads back to the island.
        let can_build = world.iter::<BuilderState>().next().is_some();
        if !can_build && input.key_pressed(InputKey::Digit4) {
            load_scene(world, MAIN_SCENE);
        }

        ui::update_menu(world);

        // Rotate animated entities.
        let rotators: Vec<_> = world.iter::<Rotator>().map(|(e, &r)| (e, r)).collect();
        for (e, rot) in rotators {
            let times = hurried.iter().find(|w| w.target == e);
            let times = times.map_or(1.0, |w| w.times);
            if let Some(tr) = world.get_mut::<TransformComponent>(e) {
                let d = rot.speed_deg * dt * times;
                let dq = Quat::from_euler_yxz(d.y.to_radians(), d.x.to_radians(), d.z.to_radians());
                tr.rotation = (tr.rotation * dq).normalize();
            }
        }

        let lifts: Vec<_> = world.iter::<Lift>().map(|(e, &l)| (e, l)).collect();
        for (e, mut lift) in lifts {
            lift.time = (lift.time + dt) % lift.period;
            let up = 0.5 - 0.5 * (std::f32::consts::TAU * lift.time / lift.period).cos();
            if let Some(tr) = world.get_mut::<TransformComponent>(e) {
                tr.position.y = (lift.low + (lift.high - lift.low) * up) as f64;
            }
            world.insert(e, lift);
        }

        // Update player movement & voxel editing.
        let Some(player) = player else {
            return;
        };
        let mut cc = *world.get::<CharacterController>(player).unwrap();
        let mut builder = world
            .get::<BuilderState>(player)
            .copied()
            .unwrap_or_default();

        cc.yaw -= input.action("look_x").value * 1.8 * dt;
        cc.pitch = (cc.pitch - input.action("look_y").value * 1.3 * dt).clamp(-1.45, 1.45);
        if input.mouse_down(MouseBtn::Right) {
            cc.yaw -= input.mouse_delta.x * 0.005;
            cc.pitch = (cc.pitch - input.mouse_delta.y * 0.005).clamp(-1.45, 1.45);
        }

        let yaw_q = Quat::from_rotation_y(cc.yaw);
        let (x, z) = (input.action("move_x").value, input.action("move_z").value);
        let wish = yaw_q.rotate_vec3(Vec3::new(x, 0.0, z));
        // Half a stick is half the speed, and a diagonal is not faster.
        let wish = wish / wish.length().max(1.0);
        cc.velocity.x = wish.x * cc.move_speed;
        cc.velocity.z = wish.z * cc.move_speed;
        if input.action("jump").pressed && cc.grounded {
            cc.velocity.y = cc.jump_speed;
            spawn_sfx(world, "jump", 0.55, 1.0, None);
        }

        let wanted = |action| input.action(action).pressed || ui_clicked(world, action).is_some();
        if let Some((_, block, ..)) = ui::SLOTS.iter().find(|s| wanted(s.0)) {
            builder.selected_block = block.0 as u32;
        }

        let rot = Quat::from_euler_yxz(cc.yaw, cc.pitch, 0.0);
        let eye = world
            .get::<TransformComponent>(player)
            .map(|t| t.position + DVec3::new(0.0, 0.45, 0.0))
            .unwrap_or(DVec3::ZERO);

        if input.action("dig").pressed && can_build {
            let ray = Ray::new(eye, rot.rotate_vec3(Vec3::NEG_Z));
            if let Some(hit) = raycast_voxels(voxels, ray.origin, ray.dir, 14.0) {
                voxels.set_block(hit.block, BlockId::AIR);
                spawn_sfx(world, "dig", 0.65, 1.0, Some(hit.block.as_dvec3()));
            }
        }
        if input.action("place").pressed && can_build && input.mouse_delta.length_sq() < 4.0 {
            let ray = Ray::new(eye, rot.rotate_vec3(Vec3::NEG_Z));
            if let Some(hit) = raycast_voxels(voxels, ray.origin, ray.dir, 14.0) {
                let place = hit.block + hit.normal;
                voxels.set_block(place, BlockId(builder.selected_block as u16));
                builder.placed += 1;
                spawn_sfx(world, "place", 0.6, 1.0, Some(place.as_dvec3()));
            }
        }

        if let Some(tr) = world.get_mut::<TransformComponent>(player) {
            tr.rotation = rot;
        }
        if let Some(dst) = world.get_mut::<CharacterController>(player) {
            *dst = cc;
        }
        if let Some(dst) = world.get_mut::<BuilderState>(player) {
            *dst = builder;
            ui::show_builder(world, &builder);
        }
    }

    fn draw_hud(
        &mut self,
        _world: &World,
        _voxels: &VoxelWorld,
        stats: FrameStats,
        width: u32,
        height: u32,
        ui: &mut UiDrawList,
    ) {
        let fw = width as f32;
        let fh = height as f32;

        // Crosshair
        let cx = fw * 0.5;
        let cy = fh * 0.5;
        ui.rect(
            cx - 8.0,
            cy - 1.0,
            16.0,
            2.0,
            Color::rgba(1.0, 1.0, 1.0, 0.85),
        );
        ui.rect(
            cx - 1.0,
            cy - 8.0,
            2.0,
            16.0,
            Color::rgba(1.0, 1.0, 1.0, 0.85),
        );

        // Top-left compact performance pill
        let hud_text = format!(
            "VOXY V2  {:.2}ms  chunks:{}  quads:{}  draws:{}  triangles:{}  culled:{}  lights:{}  decals:{}",
            stats.cpu_render_ms,
            stats.voxel_chunks,
            stats.voxel_quads,
            stats.mesh_draws,
            stats.triangles,
            stats.culled,
            stats.lights,
            stats.decals
        );
        let pill_w = UiDrawList::text_width(&hud_text, 1.25) + 24.0;
        ui.rect(
            14.0,
            14.0,
            pill_w,
            34.0,
            Color::rgba(0.04, 0.06, 0.09, 0.85),
        );
        ui.rect_outline(
            14.0,
            14.0,
            pill_w,
            34.0,
            1.0,
            Color::rgba(0.30, 0.38, 0.48, 0.85),
        );
        ui.text(26.0, 25.0, &hud_text, 1.25, Color::hex(0xE6EDF3));
    }
}
