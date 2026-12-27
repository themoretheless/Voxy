//! Lights, fog, decals and distant models, read back from the picture pixel by pixel.

mod detail;
mod fog;
mod lights;
mod marks;

use std::collections::BTreeMap;
use std::rc::Rc;
use v2_ecs::{
    Active, Atmosphere, Camera3D, DirectionalLight, Entity, MeshRenderer, TransformComponent, World,
};
use v2_math::{Color, DVec3, Quat, Vec3};
use v2_runtime::{EngineContext, EngineRuntime, FrameStats, GamePlugin, capture_frame};
use v2_world::VoxelWorld;

/// Odd, so that one pixel is exactly in the middle.
const SIZE: u32 = 201;
const DT: f32 = 1.0 / 60.0;

fn v(x: f64, y: f64, z: f64) -> DVec3 {
    DVec3::new(x, y, z)
}

struct Idle;

impl GamePlugin for Idle {
    fn name(&self) -> &'static str {
        "idle"
    }
    fn setup_world(&mut self, _: &mut World, _: &mut VoxelWorld) {}
}

/// A camera at the origin that looks along -z with 45 degrees to each side, in the dark.
struct Studio {
    ctx: EngineContext,
    game: EngineRuntime,
    camera: Entity,
    air: Entity,
}

struct Picture {
    rgba: Vec<u8>,
    stats: FrameStats,
}

impl Picture {
    /// Bytes `x` pixels right of and `y` above the middle.
    fn bytes(&self, x: i32, y: i32) -> [u8; 4] {
        let half = SIZE as i32 / 2;
        let at = ((half - y) as usize * SIZE as usize + (half + x) as usize) * 4;
        self.rgba[at..at + 4].try_into().unwrap()
    }

    /// Light there as it was before it was fitted to the screen.
    fn light(&self, x: i32, y: i32) -> Vec3 {
        let [r, g, b, _] = self.bytes(x, y).map(|byte| {
            let c = byte as f32 / 255.0;
            before_tonemap(match c <= 0.04045 {
                true => c / 12.92,
                false => ((c + 0.055) / 1.055).powf(2.4),
            })
        });
        Vec3::new(r, g, b)
    }

    fn middle(&self) -> f32 {
        self.light(0, 0).x
    }
}

/// Light that the tonemap pass shows as `y`.
fn before_tonemap(y: f32) -> f32 {
    let (a, b) = (2.51 - 2.43 * y, 0.03 - 0.59 * y);
    ((b * b + 4.0 * a * 0.14 * y).sqrt() - b) / (2.0 * a)
}

#[track_caller]
fn assert_near(got: f32, wanted: f32, share: f32) {
    let off = (got - wanted).abs();
    assert!(off <= wanted.abs() * share, "{got} instead of {wanted}");
}

impl Studio {
    fn new() -> Self {
        Self::with_files(BTreeMap::new())
    }

    fn with_files(files: BTreeMap<String, Vec<u8>>) -> Self {
        let mut ctx = EngineContext::new_headless().unwrap();
        ctx.set_asset_source(Box::new(Rc::new(files)));
        let mut game = EngineRuntime::new(&ctx).unwrap();
        let world = &mut game.world;
        let camera = world.spawn();
        world.insert(camera, TransformComponent::from_position(DVec3::ZERO));
        let look = Camera3D {
            fov_deg: 90.0,
            ..Camera3D::default()
        };
        world.insert(camera, look);
        let air = world.spawn();
        let black = Color::rgb(0.0, 0.0, 0.0);
        let dark = Atmosphere {
            fog_color: black,
            fog_density: 0.0,
            sky_zenith: black,
            sky_horizon: black,
            ground: black,
        };
        world.insert(air, dark);
        Self {
            ctx,
            game,
            camera,
            air,
        }
    }

    fn put<T: 'static + Send + Sync>(&mut self, at: DVec3, thing: T) -> Entity {
        let world = &mut self.game.world;
        let e = world.spawn();
        world.insert(e, TransformComponent::from_position(at));
        world.insert(e, thing);
        e
    }

    fn sun(&mut self, direction: Vec3, intensity: f32) -> Entity {
        let light = DirectionalLight {
            direction: direction.normalize(),
            color: Color::WHITE,
            intensity,
            ..DirectionalLight::default()
        };
        self.put(DVec3::ZERO, light)
    }

    /// Nothing but what a test puts there gives light.
    fn night(&mut self) {
        let sun = self.sun(Vec3::Y, 0.0);
        let light = self.game.world.get_mut::<DirectionalLight>(sun).unwrap();
        light.color = Color::rgb(0.0, 0.0, 0.0);
    }

    /// Upright wall whose front is at `z`, in one colour whatever the light.
    fn wall(&mut self, z: f64, shade: f32) -> Entity {
        let look = MeshRenderer {
            base_color: Color::rgb(shade, shade, shade),
            lit: false,
            cast_shadows: false,
            ..MeshRenderer::default()
        };
        let e = self.put(v(0.0, 0.0, z - 0.5), look);
        self.scale(e, Vec3::new(200.0, 200.0, 1.0));
        e
    }

    /// The same made of something rough that needs light.
    fn dull_wall(&mut self, z: f64) -> Entity {
        let e = self.wall(z, 0.5);
        let look = self.game.world.get_mut::<MeshRenderer>(e).unwrap();
        (look.lit, look.roughness) = (true, 1.0);
        e
    }

    /// The camera sees this many metres from bottom to top, without perspective.
    fn flat(&mut self, height: f32) {
        let camera = self.camera;
        let eye = self.game.world.get_mut::<Camera3D>(camera).unwrap();
        eye.ortho_height = height;
    }

    fn place(&mut self, e: Entity) -> &mut TransformComponent {
        self.game.world.get_mut(e).unwrap()
    }

    fn scale(&mut self, e: Entity, scale: Vec3) {
        self.place(e).scale = scale;
    }

    fn turn(&mut self, e: Entity, axis: Vec3, degrees: f32) {
        self.place(e).rotation = Quat::from_axis_angle(axis, degrees.to_radians());
    }

    fn hide(&mut self, e: Entity, hidden: bool) {
        self.game.world.insert(e, Active { on: !hidden });
    }

    fn steps(&mut self, count: usize) {
        for _ in 0..count {
            self.game.step(&mut self.ctx, &mut Idle, DT);
        }
    }

    fn shoot(&mut self) -> Picture {
        let taken = capture_frame(&mut self.ctx, &mut self.game, None, SIZE, SIZE);
        let (rgba, stats) = taken.unwrap();
        Picture { rgba, stats }
    }
}
