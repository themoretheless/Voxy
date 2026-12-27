//! Sandbox game demonstrating 3D PBR + Voxel World + Reflect + Physics
//! with ZERO dependency on `v2_editor`.

use v2_audio::{AudioListener, AudioSource, spawn_sfx};
use v2_ecs::{
    Camera3D, DirectionalLight, Entity, MeshRenderer, Name, Parent, Reflect, TransformComponent,
    TypeRegistry, World,
};
use v2_math::{Color, DVec3, Quat, Ray, Vec3};
use v2_physics::{
    BoxCollider, CapsuleCollider, CharacterController, Joint, JointKind, MeshCollider, RigidBody,
    SphereCollider, Trigger,
};
use v2_runtime::{FrameStats, GamePlugin, InputKey, InputState, MouseBtn};
use v2_ui::UiDrawList;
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
    #[reflect(range = 1.0..=9.0, speed = 1.0)]
    pub selected_block: u32,
}

impl Default for BuilderState {
    fn default() -> Self {
        Self {
            selected_block: BlockId::BRICK.0 as u32,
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
            angular_damping: 0.8,
            ..RigidBody::default()
        };
        make_dynamic(world, link, body);
        if last && let Some(look) = world.get_mut::<MeshRenderer>(link) {
            look.emissive = Vec3::new(1.6, 1.0, 0.35);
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

/// Zone around the beacon in which it notices the player.
fn spawn_welcome_zone(world: &mut World, beacon: Entity) {
    let zone = world.spawn();
    world.insert(zone, Name::new("BeaconZone"));
    let at = DVec3::new(0.5, 8.0, 0.5);
    world.insert(zone, TransformComponent::from_position(at));
    let collider = BoxCollider {
        half_extents: Vec3::new(3.6, 2.0, 3.6),
        is_static: true,
    };
    world.insert(zone, collider);
    world.insert(zone, Trigger::default());
    let welcome = Welcome {
        target: beacon,
        ..Welcome::default()
    };
    world.insert(zone, welcome);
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
                cast_shadows: true,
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
                near: 0.1,
                far: 400.0,
                active: true,
            },
        );
        world.insert(
            player,
            CharacterController {
                yaw: 0.0,
                pitch: 0.08,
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

        spawn_vane(world);
        spawn_lantern(world);
        spawn_stool(world);
        spawn_log(world);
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
    }

    fn fixed_update(
        &mut self,
        world: &mut World,
        voxels: &mut VoxelWorld,
        input: &InputState,
        dt: f32,
    ) {
        // Zones that notice the player.
        let (mut hurried, mut greeted) = (Vec::new(), Vec::new());
        for (zone, welcome) in world.iter::<Welcome>() {
            let player = |list: &[Entity]| {
                let mut list = list.iter();
                list.any(|&e| world.has::<CharacterController>(e))
            };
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
        }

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

        // Update player movement & voxel editing.
        let Some(player) = world.iter::<CharacterController>().next().map(|(e, _)| e) else {
            return;
        };
        let mut cc = *world.get::<CharacterController>(player).unwrap();
        let mut builder = world
            .get::<BuilderState>(player)
            .copied()
            .unwrap_or_default();

        if input.key_down(InputKey::Left) {
            cc.yaw += 1.8 * dt;
        }
        if input.key_down(InputKey::Right) {
            cc.yaw -= 1.8 * dt;
        }
        if input.key_down(InputKey::Up) {
            cc.pitch = (cc.pitch + 1.3 * dt).clamp(-1.45, 1.45);
        }
        if input.key_down(InputKey::Down) {
            cc.pitch = (cc.pitch - 1.3 * dt).clamp(-1.45, 1.45);
        }
        if input.mouse_down(MouseBtn::Right) {
            cc.yaw -= input.mouse_delta.x * 0.005;
            cc.pitch = (cc.pitch - input.mouse_delta.y * 0.005).clamp(-1.45, 1.45);
        }

        let yaw_q = Quat::from_rotation_y(cc.yaw);
        let fwd = yaw_q.rotate_vec3(Vec3::NEG_Z);
        let right = yaw_q.rotate_vec3(Vec3::X);
        let mut wish = Vec3::ZERO;
        if input.key_down(InputKey::W) {
            wish += fwd;
        }
        if input.key_down(InputKey::S) {
            wish -= fwd;
        }
        if input.key_down(InputKey::D) {
            wish += right;
        }
        if input.key_down(InputKey::A) {
            wish -= right;
        }
        let wish = wish.normalize_or_zero();
        cc.velocity.x = wish.x * cc.move_speed;
        cc.velocity.z = wish.z * cc.move_speed;
        if input.key_pressed(InputKey::Space) && cc.grounded {
            cc.velocity.y = cc.jump_speed;
            spawn_sfx(world, "jump", 0.55, 1.0, None);
        }

        if input.key_pressed(InputKey::Digit1) {
            builder.selected_block = BlockId::GRASS.0 as u32;
        } else if input.key_pressed(InputKey::Digit2) {
            builder.selected_block = BlockId::STONE.0 as u32;
        } else if input.key_pressed(InputKey::Digit3) {
            builder.selected_block = BlockId::BRICK.0 as u32;
        } else if input.key_pressed(InputKey::Digit4) {
            builder.selected_block = BlockId::GLOW_AMBER.0 as u32;
        }

        let rot = Quat::from_euler_yxz(cc.yaw, cc.pitch, 0.0);
        let eye = world
            .get::<TransformComponent>(player)
            .map(|t| t.position + DVec3::new(0.0, 0.45, 0.0))
            .unwrap_or(DVec3::ZERO);

        if input.mouse_pressed(MouseBtn::Left) {
            let ray = Ray::new(eye, rot.rotate_vec3(Vec3::NEG_Z));
            if let Some(hit) = raycast_voxels(voxels, ray.origin, ray.dir, 14.0) {
                voxels.set_block(hit.block, BlockId::AIR);
                spawn_sfx(world, "dig", 0.65, 1.0, Some(hit.block.as_dvec3()));
            }
        }
        if input.mouse_pressed(MouseBtn::Right) && input.mouse_delta.length_sq() < 4.0 {
            let ray = Ray::new(eye, rot.rotate_vec3(Vec3::NEG_Z));
            if let Some(hit) = raycast_voxels(voxels, ray.origin, ray.dir, 14.0) {
                let place = hit.block + hit.normal;
                voxels.set_block(place, BlockId(builder.selected_block as u16));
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
        }
    }

    fn draw_hud(
        &mut self,
        world: &World,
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
            "VOXY V2  {:.2}ms  chunks:{}  quads:{}  draws:{}",
            stats.cpu_render_ms, stats.voxel_chunks, stats.voxel_quads, stats.mesh_draws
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

        // Bottom block selector bar
        let selected = world
            .iter::<BuilderState>()
            .next()
            .map(|(_, b)| b.selected_block)
            .unwrap_or(BlockId::BRICK.0 as u32);
        let slots = [
            (BlockId::GRASS.0 as u32, "1 GRASS", Color::hex(0x4D8B46)),
            (BlockId::STONE.0 as u32, "2 STONE", Color::hex(0x7F868F)),
            (BlockId::BRICK.0 as u32, "3 BRICK", Color::hex(0xA44D3D)),
            (BlockId::GLOW_AMBER.0 as u32, "4 GLOW", Color::hex(0xF6C453)),
        ];
        let bw = 104.0;
        let gap = 8.0;
        let total_w = bw * 4.0 + gap * 3.0;
        let start_x = (fw - total_w) * 0.5;
        let y = fh - 52.0;
        for (i, (id, label, swatch)) in slots.iter().enumerate() {
            let x = start_x + i as f32 * (bw + gap);
            let active = *id == selected;
            ui.rect(
                x,
                y,
                bw,
                36.0,
                if active {
                    Color::rgba(0.14, 0.24, 0.26, 0.92)
                } else {
                    Color::rgba(0.06, 0.08, 0.11, 0.78)
                },
            );
            ui.rect(x + 6.0, y + 6.0, 12.0, 24.0, *swatch);
            ui.rect_outline(
                x,
                y,
                bw,
                36.0,
                if active { 2.0 } else { 1.0 },
                if active {
                    Color::hex(0x3FB9B0)
                } else {
                    Color::rgba(0.30, 0.38, 0.48, 0.7)
                },
            );
            ui.text(x + 24.0, y + 13.0, label, 1.15, Color::hex(0xF0F6FC));
        }
    }
}
