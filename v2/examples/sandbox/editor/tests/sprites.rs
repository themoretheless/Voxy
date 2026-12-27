//! Sprites and maps of tiles on their way to the screen, read back pixel by pixel, and in the
//! editor.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use v2_assets::decode_image;
use v2_ecs::{
    Active, Camera3D, DirectionalLight, Entity, MeshRenderer, Name, Sprite, SpriteAnimation,
    Tilemap, TransformComponent, World,
};
use v2_editor::{EditorState, KeyCode, McpServer};
use v2_math::{Color, DVec3, Quat, Vec2, Vec3};
use v2_physics::{BoxCollider, RigidBody};
use v2_render::{GpuTexture, encode_png_rgba};
use v2_runtime::{
    EngineContext, EngineRuntime, GamePlugin, GameSource, MouseBtn, SceneDocument, capture_frame,
    load_game,
};
use v2_sandbox_game::SandboxGame;
use v2_world::VoxelWorld;

const SIZE: u32 = 200;

type Pixel = [i32; 3];

const RED: Pixel = [255, 0, 0];
const GREEN: Pixel = [0, 255, 0];
const BLUE: Pixel = [0, 0, 255];
const WHITE: Pixel = [255; 3];

fn rgb([r, g, b]: Pixel) -> Color {
    Color::hex((r << 16 | g << 8 | b) as u32)
}

fn png(width: u32, height: u32, pixels: &[Pixel]) -> Vec<u8> {
    let bytes = pixels.iter().flat_map(|[r, g, b]| [*r, *g, *b, 255]);
    let bytes: Vec<u8> = bytes.map(|v| v as u8).collect();
    encode_png_rgba(width, height, &bytes).unwrap()
}

/// Two pixels side by side above two others.
fn four() -> Vec<u8> {
    png(2, 2, &[RED, GREEN, BLUE, WHITE])
}

fn assert_near(got: Pixel, wanted: Pixel, by: i32) {
    let near = (0..3).all(|i| (got[i] - wanted[i]).abs() <= by);
    assert!(near, "{got:?} instead of {wanted:?}");
}

struct Picture(Vec<u8>);

impl Picture {
    /// `x` and `y` go from -1 to 1, to the right and up.
    fn at(&self, x: f32, y: f32) -> Pixel {
        let to = |v: f32| ((v * 0.5 + 0.5) * SIZE as f32) as usize;
        let at = 4 * (to(-y) * SIZE as usize + to(x));
        [0, 1, 2].map(|i| self.0[at + i] as i32)
    }

    fn corners(&self, half: f32) -> [Pixel; 4] {
        [(-1.0, 1.0), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
            .map(|(x, y)| self.at(x * half, y * half))
    }

    /// Pixels of about this colour.
    fn count(&self, wanted: Pixel) -> usize {
        let is_it = |p: &&[u8]| (0..3).all(|i| (i32::from(p[i]) - wanted[i]).abs() < 8);
        self.0.chunks_exact(4).filter(is_it).count()
    }

    /// For a look by eye: set `VOXY_V2_PICTURES` to a folder.
    fn keep(&self, name: &str) {
        if let Some(dir) = std::env::var_os("VOXY_V2_PICTURES") {
            let bytes = encode_png_rgba(SIZE, SIZE, &self.0).unwrap();
            fs::write(Path::new(&dir).join(format!("{name}.png")), bytes).unwrap();
        }
    }
}

/// An empty world and a camera that sees 3 m of it at the origin, along -z.
struct Studio {
    ctx: EngineContext,
    game: EngineRuntime,
    camera: Entity,
}

impl Studio {
    fn new(files: &[(&str, Vec<u8>)]) -> Self {
        let mut ctx = EngineContext::new_headless().unwrap();
        let files = files.iter().map(|(name, b)| (name.to_string(), b.clone()));
        let files: BTreeMap<String, Vec<u8>> = files.collect();
        ctx.set_asset_source(Box::new(Rc::new(files)));
        let mut game = EngineRuntime::new(&ctx).unwrap();
        let camera = game.world.spawn();
        let place = TransformComponent::from_position(DVec3::new(0.0, 0.0, 3.0));
        game.world.insert(camera, place);
        let eye = Camera3D {
            fov_deg: 53.130_1,
            ..Camera3D::default()
        };
        game.world.insert(camera, eye);
        Self { ctx, game, camera }
    }

    fn at<T: Send + Sync + 'static>(&mut self, place: TransformComponent, what: T) -> Entity {
        let e = self.game.world.spawn();
        self.game.world.insert(e, place);
        self.game.world.insert(e, what);
        e
    }

    fn show(&mut self, x: f64, y: f64, z: f64, sprite: Sprite) -> Entity {
        self.at(
            TransformComponent::from_position(DVec3::new(x, y, z)),
            sprite,
        )
    }

    fn get<T: Send + Sync + 'static>(&mut self, e: Entity) -> &mut T {
        self.game.world.get_mut::<T>(e).unwrap()
    }

    fn picture(&mut self) -> Picture {
        let pixels = capture_frame(&mut self.ctx, &mut self.game, None, SIZE, SIZE);
        assert_eq!(self.ctx.asset_error(), None);
        Picture(pixels.unwrap().0)
    }
}

fn plain(color: Pixel) -> Sprite {
    Sprite {
        color: rgb(color),
        ..Sprite::default()
    }
}

fn pictured(texture: &str) -> Sprite {
    Sprite {
        texture: texture.into(),
        size: Vec2::splat(2.0),
        ..Sprite::default()
    }
}

#[test]
fn a_higher_layer_is_in_front() {
    let mut s = Studio::new(&[]);
    // The green one stands behind the red one, but its layer is higher.
    let red = s.show(0.0, 0.0, 0.5, plain(RED));
    let green = s.show(0.0, 0.0, -0.5, plain(GREEN));
    s.get::<Sprite>(green).layer = 1;
    s.get::<Sprite>(red).order = 9;
    assert_eq!(s.picture().at(0.0, 0.0), GREEN);
    s.get::<Sprite>(green).layer = -1;
    assert_eq!(s.picture().at(0.0, 0.0), RED);
    // In one layer the order counts, and maps take part in it.
    s.get::<Sprite>(red).layer = -1;
    let map = Tilemap {
        origin: Vec2::splat(-0.5),
        color: rgb(BLUE),
        layer: -1,
        order: 8,
        ..Tilemap::default()
    };
    let map = s.at(TransformComponent::default(), map);
    assert_eq!(s.picture().at(0.0, 0.0), RED);
    s.get::<Tilemap>(map).order = 10;
    assert_eq!(s.picture().at(0.0, 0.0), BLUE);
    s.game.world.insert(map, Active { on: false });
    assert_eq!(s.picture().at(0.0, 0.0), RED);
    s.game.world.insert(red, Active { on: false });
    assert_eq!(s.picture().at(0.0, 0.0), GREEN);
}

#[test]
fn equal_order_keeps_the_order_of_entities() {
    let mut s = Studio::new(&[("four.png", four())]);
    let all: Vec<_> = (0..12)
        .map(|i| s.show(0.0, 0.0, -0.1 * f64::from(i), plain([20 * i, 0, 0])))
        .collect();
    assert_near(s.picture().at(0.0, 0.0), [220, 0, 0], 1);
    // Also when they have different pictures and so are different calls.
    for &e in all.iter().step_by(2) {
        s.get::<Sprite>(e).texture = "four.png".into();
    }
    assert_near(s.picture().at(0.0, 0.0), [220, 0, 0], 1);
    // Another component at the first one changes nothing.
    let first = *all.first().unwrap();
    s.game.world.insert(first, Name::new("First"));
    let again = s.get::<Sprite>(first).clone();
    s.game.world.remove::<Sprite>(first);
    s.game.world.insert(first, again);
    assert_near(s.picture().at(0.0, 0.0), [220, 0, 0], 1);
}

#[test]
fn flipped_and_cut_sprites_show_the_right_texels() {
    let mut s = Studio::new(&[("four.png", four())]);
    let e = s.show(0.0, 0.0, 0.0, pictured("four.png"));
    let picture = s.picture();
    picture.keep("sprite_four");
    assert_eq!(picture.corners(0.3), [RED, GREEN, BLUE, WHITE]);
    // Large pixels have sharp edges.
    assert_eq!(picture.at(-0.02, 0.02), RED);
    assert_eq!(picture.at(0.02, 0.02), GREEN);
    let sprite = s.get::<Sprite>(e);
    sprite.flip_x = true;
    assert_eq!(s.picture().corners(0.3), [GREEN, RED, WHITE, BLUE]);
    s.get::<Sprite>(e).flip_y = true;
    assert_eq!(s.picture().corners(0.3), [WHITE, BLUE, GREEN, RED]);
    // Cut to one texel, its neighbours do not show at the edges.
    let sprite = s.get::<Sprite>(e);
    (sprite.flip_x, sprite.flip_y) = (false, false);
    (sprite.uv_min, sprite.uv_max) = (Vec2::new(0.5, 0.0), Vec2::new(1.0, 0.5));
    let picture = s.picture();
    // It is 2 of 3 m wide.
    assert!((17_600..=18_000).contains(&picture.count(GREEN)));
    assert_eq!(
        picture.count(RED) + picture.count(BLUE) + picture.count(WHITE),
        0
    );
    // From behind it is mirrored.
    let sprite = s.get::<Sprite>(e);
    (sprite.uv_min, sprite.uv_max) = (Vec2::ZERO, Vec2::ONE);
    s.get::<TransformComponent>(e).rotation = Quat::from_rotation_y(std::f32::consts::PI);
    assert_eq!(s.picture().corners(0.3), [GREEN, RED, WHITE, BLUE]);
    // The animation shows the cells of the picture.
    s.get::<TransformComponent>(e).rotation = Quat::IDENTITY;
    let animation = SpriteAnimation {
        columns: 2,
        rows: 2,
        first: 1,
        count: 2,
        fps: 10.0,
        ..SpriteAnimation::default()
    };
    s.game.world.insert(e, animation);
    assert_eq!(s.picture().corners(0.3), [GREEN; 4]);
    s.get::<SpriteAnimation>(e).set_frame(1);
    assert_eq!(s.picture().corners(0.3), [BLUE; 4]);
}

#[test]
fn the_pivot_and_the_place_move_the_picture() {
    let mut s = Studio::new(&[]);
    let sprite = Sprite {
        size: Vec2::new(1.0, 0.5),
        pivot: Vec2::ZERO,
        ..plain(RED)
    };
    let e = s.show(0.0, 0.0, 0.0, sprite);
    let picture = s.picture();
    // To the right and above the middle, 1 of 1.5 m wide and half of that high.
    assert_eq!(picture.at(0.6, 0.3), RED);
    for (x, y) in [(0.7, 0.1), (0.1, 0.37), (-0.05, 0.1), (0.1, -0.05)] {
        assert_ne!(picture.at(x, y), RED);
    }
    let tr = s.get::<TransformComponent>(e);
    tr.rotation = Quat::from_axis_angle(Vec3::Z, std::f32::consts::FRAC_PI_2);
    tr.scale = Vec3::new(0.5, 1.0, 1.0);
    let picture = s.picture();
    assert_eq!(picture.at(-0.3, 0.3), RED);
    assert_ne!(picture.at(-0.3, 0.4), RED);
    // Far from the origin nothing trembles.
    let far = DVec3::new(3e7, 0.0, -2e7);
    s.get::<TransformComponent>(e).position += far;
    let camera = s.camera;
    s.get::<TransformComponent>(camera).position += far;
    assert_eq!(s.picture().count(RED), picture.count(RED));
}

#[test]
fn a_wall_hides_a_sprite_behind_it() {
    let mut s = Studio::new(&[]);
    s.show(0.0, 0.0, 0.0, plain(RED));
    let map = Tilemap {
        origin: Vec2::new(-1.2, -0.5),
        color: rgb(BLUE),
        ..Tilemap::default()
    };
    s.at(TransformComponent::default(), map);
    let look = MeshRenderer {
        base_color: rgb(GREEN),
        lit: false,
        ..MeshRenderer::default()
    };
    let place = TransformComponent {
        position: DVec3::new(0.0, 0.0, -0.1),
        scale: Vec3::new(4.0, 0.2, 0.1),
        ..TransformComponent::default()
    };
    let wall = s.at(place, look);
    let picture = s.picture();
    assert_eq!((picture.at(0.0, 0.0), picture.at(-0.6, 0.0)), (RED, BLUE));
    s.get::<TransformComponent>(wall).position.z = 0.5;
    let picture = s.picture();
    for x in [0.0, -0.6] {
        assert_ne!(picture.at(x, 0.0), [RED, BLUE][usize::from(x < 0.0)]);
        assert_eq!(picture.at(x, 0.25), [RED, BLUE][usize::from(x < 0.0)]);
    }
}

#[test]
fn alpha_blends_over_the_background() {
    let mut s = Studio::new(&[]);
    s.show(0.0, 0.0, 0.0, plain([200, 100, 50]));
    let below = s.picture().at(0.0, 0.0);
    assert_near(below, [200, 100, 50], 1);
    let mut over = plain([40, 180, 250]);
    over.color.a = 0.25;
    let e = s.show(0.0, 0.0, -1.0, over);
    // Light is mixed, not bytes.
    let light = |byte: i32| Color::hex(byte as u32).b;
    let mixed = [(200, 40), (100, 180), (50, 250)].map(|(a, b)| {
        let v = light(a) * 0.75 + light(b) * 0.25;
        ((1.055 * v.powf(1.0 / 2.4) - 0.055) * 255.0).round() as i32
    });
    assert_near(s.picture().at(0.0, 0.0), mixed, 2);
    s.get::<Sprite>(e).color.a = 0.0;
    assert_near(s.picture().at(0.0, 0.0), below, 0);
}

#[test]
fn sprites_do_not_care_for_the_light() {
    let mut s = Studio::new(&[]);
    s.show(0.0, 0.0, 0.0, plain([90, 160, 210]));
    for intensity in [0.0, 20.0] {
        let sun = DirectionalLight {
            intensity,
            ..DirectionalLight::default()
        };
        s.at(TransformComponent::default(), sun);
        assert_near(s.picture().at(0.0, 0.0), [90, 160, 210], 1);
    }
}

#[test]
fn a_map_shows_its_tiles_where_they_belong() {
    let mut s = Studio::new(&[("four.png", four())]);
    let map = Tilemap {
        texture: "four.png".into(),
        columns: 2,
        rows: 2,
        width: 3,
        height: 2,
        tile_size: Vec2::splat(0.5),
        origin: Vec2::new(-0.75, -0.5),
        tiles: "0 . 1 / 2 3 0".into(),
        ..Tilemap::default()
    };
    let e = s.at(TransformComponent::default(), map);
    let picture = s.picture();
    picture.keep("tilemap");
    let row = |p: &Picture, y: f32| [-0.33, 0.0, 0.33].map(|x| p.at(x, y));
    let sky = picture.at(0.0, 0.8);
    assert_eq!(row(&picture, -0.17), [BLUE, WHITE, RED]);
    let above = row(&picture, 0.17);
    assert_eq!((above[0], above[2]), (RED, GREEN));
    assert!(![RED, GREEN, BLUE, WHITE].contains(&above[1]) && sky[2] > sky[0]);
    // Each is a sixth of the picture wide, with nothing of its neighbours at the edges.
    let tile = (SIZE as usize).pow(2) / 36;
    for (color, tiles) in [(RED, 2), (GREEN, 1), (BLUE, 1), (WHITE, 1)] {
        let count = picture.count(color);
        assert!(count.abs_diff(tile * tiles) < 80, "{color:?} {count}");
    }
    // What was made for it before is not shown any longer.
    s.get::<Tilemap>(e).tiles = "3 3 3 / 3 3 3".into();
    assert_eq!(row(&s.picture(), 0.17), [WHITE; 3]);
    s.get::<Tilemap>(e).tiles.clear();
    assert_eq!(s.picture().count(WHITE), 0);
    // One draw call for each map and one for all sprites with the same picture.
    s.get::<Tilemap>(e).tiles = "1".into();
    for i in 0..50 {
        s.show(0.01 * f64::from(i), 0.0, 0.0, plain(RED));
    }
    s.picture();
    assert_eq!(s.game.last_stats.sprite_draws, 2);
    s.get::<TransformComponent>(e).position.x = 90.0;
    s.picture();
    assert_eq!(s.game.last_stats.sprite_draws, 1);
}

#[test]
fn small_tiles_do_not_mix_with_their_neighbours() {
    // Tiles of 8 x 8, red and green in turn, seen from so far that several are on one pixel.
    let texel = |i: u32| {
        if (i / 8).is_multiple_of(2) {
            RED
        } else {
            GREEN
        }
    };
    let sheet: Vec<_> = (0..64 * 8).map(|i| texel(i % 64)).collect();
    let mut s = Studio::new(&[("sheet.png", png(64, 8, &sheet))]);
    let map = Tilemap {
        texture: "sheet.png".into(),
        columns: 8,
        width: 64,
        height: 64,
        origin: Vec2::splat(-32.0),
        tiles: ["2 "; 64].concat().trim().to_string() + " /",
        ..Tilemap::default()
    };
    let row = map.tiles.clone();
    let tiles = row.repeat(64).trim_end_matches('/').to_string();
    let e = s.at(TransformComponent::default(), Tilemap { tiles, ..map });
    for z in [-20.0, -80.0, -250.0] {
        s.get::<TransformComponent>(e).position.z = z;
        let picture = s.picture();
        assert!(picture.count(RED) > 300, "{z}");
        assert_eq!(picture.at(0.0, 0.0), RED);
        let green = picture.0.chunks_exact(4).filter(|p| p[1] / 2 > p[2]);
        assert_eq!(green.count(), 0, "{z}");
    }
}

#[test]
fn neighbours_in_the_order_keep_their_pictures() {
    let files = [("red.png", RED), ("green.png", GREEN), ("blue.png", BLUE)];
    let mut s = Studio::new(&files.map(|(name, color)| (name, png(1, 1, &[color]))));
    for (i, (name, _)) in (-1..).zip(files) {
        let sprite = Sprite {
            size: Vec2::splat(0.8),
            ..pictured(name)
        };
        s.show(f64::from(i), 0.0, 0.0, sprite);
    }
    let picture = s.picture();
    let row = [-0.67, 0.0, 0.67].map(|x| picture.at(x, 0.0));
    assert_eq!(row, [RED, GREEN, BLUE]);
    // A picture that nobody has any more is let go of.
    let old = Arc::downgrade(s.ctx.meshes.texture("red.png").unwrap());
    let new = decode_image(&png(1, 1, &[WHITE])).unwrap();
    let new = Arc::new(GpuTexture::new(&s.ctx.gpu, &new));
    s.ctx.meshes.insert_texture("red.png", new);
    assert_eq!(s.picture().at(-0.67, 0.0), WHITE);
    assert!(old.upgrade().is_none());
}

#[test]
fn a_small_picture_is_the_mean_of_its_pixels() {
    let pixels: Vec<_> = (0..64 * 64)
        .map(|i| [WHITE, [0; 3]][(i + i / 64) % 2])
        .collect();
    let mut s = Studio::new(&[("grid.png", png(64, 64, &pixels))]);
    s.show(0.0, 0.0, -10.0, pictured("grid.png"));
    // Half the light.
    assert_near(s.picture().at(0.0, 0.0), [188; 3], 2);
}

#[test]
fn an_orthographic_camera_keeps_sizes() {
    let mut s = Studio::new(&[]);
    let camera = s.camera;
    s.get::<Camera3D>(camera).ortho_height = 4.0;
    let near = s.show(-1.0, 0.0, 1.0, plain(RED));
    s.show(1.0, 0.0, -200.0, plain(GREEN));
    let look = MeshRenderer {
        base_color: rgb(BLUE),
        lit: false,
        ..MeshRenderer::default()
    };
    let place = TransformComponent::from_position(DVec3::new(0.0, 1.0, -1.0));
    s.at(place, look);
    let picture = s.picture();
    picture.keep("ortho");
    let quarter = (SIZE / 4) as usize;
    assert_eq!(picture.count(RED), quarter * quarter);
    assert_eq!(picture.count(GREEN), quarter * quarter);
    assert_eq!(picture.at(0.24, 0.26), picture.at(-0.24, 0.74));
    assert_ne!(picture.at(0.26, 0.5), picture.at(0.24, 0.5));
    // The sky has one colour, as every ray goes the same way.
    let sky = [(-0.9, 0.9), (0.9, 0.9), (-0.9, -0.9), (0.9, -0.9)];
    let sky = sky.map(|(x, y)| picture.at(x, y));
    assert_eq!(sky, [sky[0]; 4]);
    // A wide picture shows more to the sides and nothing larger.
    let wide = capture_frame(&mut s.ctx, &mut s.game, None, SIZE * 2, SIZE);
    assert_eq!(Picture(wide.unwrap().0).count(RED), quarter * quarter);
    // What is out of the picture is not drawn.
    s.get::<TransformComponent>(near).position.x = -2.6;
    assert_eq!(s.picture().count(RED), 0);
    assert_eq!(s.game.last_stats.sprite_draws, 1);
}

#[test]
fn without_perspective_a_wall_shines_evenly() {
    let mut s = Studio::new(&[]);
    let sun = DirectionalLight {
        direction: Vec3::new(0.3, 0.3, 1.0),
        cast_shadows: false,
        ..DirectionalLight::default()
    };
    s.at(TransformComponent::default(), sun);
    let look = MeshRenderer {
        roughness: 0.3,
        metallic: 1.0,
        ..MeshRenderer::default()
    };
    let place = TransformComponent {
        scale: Vec3::new(4.0, 4.0, 0.1),
        ..TransformComponent::default()
    };
    s.at(place, look);
    let spread = |p: &Picture| {
        let all = p.corners(0.9).map(|p| p[0]);
        all.iter().max().unwrap() - all.iter().min().unwrap()
    };
    assert!(spread(&s.picture()) > 20);
    let camera = s.camera;
    s.get::<Camera3D>(camera).ortho_height = 3.0;
    // Only the distance and with it the haze is not the same everywhere.
    assert!(spread(&s.picture()) <= 1);
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("voxy_v2_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("assets")).unwrap();
        fs::write(dir.join("assets/four.png"), four()).unwrap();
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A camera that looks at an empty world, and a crate far behind.
struct Empty;

impl GamePlugin for Empty {
    fn name(&self) -> &'static str {
        "Empty"
    }

    fn setup_world(&mut self, world: &mut World, _: &mut VoxelWorld) {
        let camera = world.spawn();
        let place = TransformComponent::from_position(DVec3::new(0.0, 0.0, 3.0));
        world.insert(camera, place);
        let eye = Camera3D {
            fov_deg: 53.130_1,
            ..Camera3D::default()
        };
        world.insert(camera, eye);
        let back = world.spawn();
        world.insert(back, Name::new("Crate"));
        let place = TransformComponent::from_position(DVec3::new(0.0, 0.0, -5.0));
        world.insert(back, place);
        world.insert(back, BoxCollider::default());
    }
}

fn open(dir: &TempDir) -> EditorState {
    let ctx = EngineContext::new_headless().unwrap();
    EditorState::open(ctx, &mut Empty, &dir.0).unwrap()
}

/// Calls a tool like a real client. Errors come back as text.
fn call(editor: &mut EditorState, tool: &str, args: &str) -> Result<String, String> {
    let line = format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"{tool}","arguments":{args}}}}}"#
    );
    let reply = McpServer.handle_line(editor, &mut Empty, &line).unwrap();
    match reply.contains(r#""error":"#) {
        true => Err(reply),
        false => Ok(reply),
    }
}

fn patch(editor: &mut EditorState, e: Entity, what: &str) -> Result<String, String> {
    call(
        editor,
        "entity.patch",
        &format!(r#"{{"entity":{},{what}}}"#, e.index),
    )
}

fn scene(editor: &EditorState) -> String {
    let runtime = &editor.edit_runtime;
    let scene = SceneDocument::capture(&runtime.world, &runtime.voxels, &editor.ctx.types);
    scene.to_json().unwrap()
}

#[test]
fn a_sprite_survives_undo_save_and_pak() {
    let dir = TempDir::new("sprite");
    let mut editor = open(&dir);
    let empty = scene(&editor);
    let e = editor.add_object("sprite").unwrap();
    let steps = [
        r#""component":"core.sprite","field":"texture","value":"four.png""#,
        r#""component":"core.sprite","field":"size","value":[2.0,2.0]"#,
        r#""component":"core.sprite","field":"color","value":[1.0,1.0,1.0,0.5]"#,
        r#""component":"core.transform","field":"position","value":[0.0,0.0,0.0]"#,
    ];
    for step in steps {
        patch(&mut editor, e, step).unwrap();
    }
    let animation = r#"{"columns":2,"rows":2,"count":4,"fps":15.0,"events":"2 step"}"#;
    let args = format!(
        r#"{{"entity":{},"component":"core.sprite_animation","value":{animation}}}"#,
        e.index
    );
    call(&mut editor, "component.add", &args).unwrap();
    // What cannot be is refused and changes nothing.
    let before = scene(&editor);
    let wrong = r#""component":"core.sprite_animation","field":"count","value":5"#;
    let error = patch(&mut editor, e, wrong).unwrap_err();
    assert!(error.contains("the picture has only 4 cells"), "{error}");
    let map = editor.add_object("tilemap").unwrap();
    let wrong = r#""component":"core.tilemap","field":"tiles","value":"0 / 0 x""#;
    let error = patch(&mut editor, map, wrong).unwrap_err();
    assert!(error.contains("row 2 of the tiles: `x`"), "{error}");
    assert!(editor.undo().unwrap());
    assert_eq!(scene(&editor), before);
    while editor.undo().unwrap() {}
    assert_eq!(scene(&editor), empty);
    while editor.redo().unwrap() {}
    let map = r#""component":"core.tilemap","field":"tiles","value":"0 . 0 0 / . 0 . .""#;
    let index = editor
        .edit_runtime
        .world
        .iter::<Tilemap>()
        .next()
        .unwrap()
        .0;
    patch(&mut editor, index, map).unwrap();

    let path = editor.scene_path();
    editor.save_scene(&path).unwrap();
    let saved = scene(&editor);
    let mut again = open(&dir);
    assert_eq!(scene(&again), saved);
    let pak = dir.0.join("game.pak");
    again.export_pak(&pak).unwrap();
    let mut ctx = EngineContext::new_headless().unwrap();
    let mut game = load_game(&mut ctx, &mut Empty, &GameSource::Pak(pak)).unwrap();
    // The game shows the frames and hears of them.
    let mut fired = 0;
    for _ in 0..16 {
        game.step(&mut ctx, &mut Empty, 1.0 / 60.0);
        let animation = game.world.iter::<SpriteAnimation>().next().unwrap().1;
        fired += animation
            .fired
            .iter()
            .filter(|name| *name == "step")
            .count();
    }
    assert_eq!(fired, 1);
    let index = game.world.iter::<Tilemap>().next().unwrap().0;
    game.world.insert(index, Active { on: false });
    game.world.sync_active();
    let animation = game.world.iter_mut::<SpriteAnimation>().next().unwrap().1;
    animation.set_frame(2);
    let half_blue = capture_frame(&mut ctx, &mut game, None, SIZE, SIZE);
    let [r, _, b] = Picture(half_blue.unwrap().0).at(0.0, 0.0);
    assert!(b > 200 && r < 150, "{r} {b}");
}

#[test]
fn a_missing_sprite_texture_stops_the_export() {
    let dir = TempDir::new("sprite_missing");
    fs::write(dir.0.join("assets/bad.png"), b"no picture").unwrap();
    let mut editor = open(&dir);
    let pak = dir.0.join("game.pak");
    for (kind, component) in [("sprite", "core.sprite"), ("tilemap", "core.tilemap")] {
        let e = editor.add_object(kind).unwrap();
        for texture in ["gone.png", "bad.png"] {
            let what =
                format!(r#""component":"{component}","field":"texture","value":"{texture}""#);
            // It is told at once, and the scene can be saved all the same.
            let reply = patch(&mut editor, e, &what).unwrap();
            assert!(
                reply.contains("asset_error") && reply.contains(texture),
                "{reply}"
            );
            let error = editor.export_pak(&pak).unwrap_err();
            assert!(error.contains(texture), "{error}");
        }
        let good = format!(r#""component":"{component}","field":"texture","value":"four.png""#);
        patch(&mut editor, e, &good).unwrap();
        editor.export_pak(&pak).unwrap();
    }
}

/// Part of a window of 1280 x 720.
struct Rect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

const VIEWPORT: Rect = Rect {
    x: 220.0,
    y: 40.0,
    w: 720.0,
    h: 656.0,
};

/// Clicks a point of the viewport, `x` and `y` from -1 to 1, to the right and up.
fn click(editor: &mut EditorState, x: f32, y: f32) {
    editor.capture(&mut Empty, 1280, 720).unwrap();
    let r = VIEWPORT;
    let at = Vec2::new(r.x + r.w * (0.5 + 0.5 * x), r.y + r.h * (0.5 - 0.5 * y));
    editor.pointer_moved(at);
    for pressed in [true, false] {
        editor.pointer_button(MouseBtn::Left, pressed);
        editor.capture(&mut Empty, 1280, 720).unwrap();
    }
}

#[test]
fn sprites_are_picked_as_they_are_seen() {
    let dir = TempDir::new("sprite_pick");
    for flat in [false, true] {
        let mut editor = open(&dir);
        editor.camera.target = DVec3::ZERO;
        (editor.camera.yaw, editor.camera.pitch) = (0.0, 0.0);
        editor.camera.distance = 8.0;
        if flat {
            editor.key(KeyCode::Digit2, true, None, &mut Empty);
        }
        assert_eq!(editor.camera.flat, flat);
        let world = &mut editor.edit_runtime.world;
        let mut add = |x: f64, z: f64, sprite: Sprite| {
            let e = world.spawn();
            let place = TransformComponent::from_position(DVec3::new(x, 0.0, z));
            world.insert(e, place);
            world.insert(e, sprite);
            e
        };
        let big = |layer| Sprite {
            size: Vec2::splat(3.0),
            layer,
            ..Sprite::default()
        };
        let front = add(0.0, 1.0, big(0));
        let back = add(0.0, -1.0, big(1));
        // Behind the crate, behind the camera, and right on the crate.
        add(0.0, -7.0, big(5));
        add(0.0, if flat { 70.0 } else { 16.0 }, big(8));
        let on_crate = add(0.0, -4.5, big(-1));
        let map = world.spawn();
        world.insert(map, TransformComponent::default());
        let tiles = Tilemap {
            width: 3,
            height: 1,
            origin: Vec2::new(-1.5, -0.5),
            layer: 9,
            tiles: "0 . 0".into(),
            ..Tilemap::default()
        };
        world.insert(map, tiles);

        // Between the tiles the higher layer is in front, though it stands behind.
        click(&mut editor, 0.0, 0.0);
        assert_eq!(editor.selected, Some(back));
        click(&mut editor, -0.17, 0.0);
        assert_eq!(editor.selected, Some(map));
        editor.edit_runtime.world.despawn(back);
        click(&mut editor, 0.0, 0.0);
        assert_eq!(editor.selected, Some(front));
        editor.select(None);
        click(&mut editor, -0.8, 0.8);
        assert_eq!(editor.selected, None);
        editor
            .edit_runtime
            .world
            .insert(front, Active { on: false });
        editor.edit_runtime.world.sync_active();
        click(&mut editor, 0.0, 0.0);
        assert_eq!(editor.selected, Some(on_crate));
        // The copy stands beside it.
        let copy = editor.duplicate_selected().unwrap().unwrap();
        let world = &mut editor.edit_runtime.world;
        let place = |e| world.get::<TransformComponent>(e).unwrap().position;
        let step = place(copy) - place(on_crate);
        assert_eq!(step, DVec3::new(3.0, 0.0, 0.0));
        world.despawn(copy);
        world.despawn(on_crate);
        click(&mut editor, 0.0, 0.0);
        let world = &editor.edit_runtime.world;
        let picked = editor.selected.and_then(|e| world.get::<Name>(e));
        assert_eq!(picked.map(|n| n.value.as_str()), Some("Crate"));
    }
}

#[test]
fn the_flat_view_can_be_moved_and_zoomed() {
    let dir = TempDir::new("flat_view");
    let mut editor = open(&dir);
    editor.camera.target = DVec3::new(1.0, 2.0, 3.0);
    editor.capture(&mut Empty, 1280, 720).unwrap();
    editor.key(KeyCode::Digit2, true, None, &mut Empty);
    let r = VIEWPORT;
    let size = Vec2::new(r.w, r.h);
    let middle = Vec2::new(r.x + r.w * 0.5, r.y + r.h * 0.5);
    let seen = |editor: &EditorState, at: Vec2| editor.camera.screen_ray(at, size).origin;
    let at = Vec2::new(100.0, 50.0);
    let before = seen(&editor, at);
    editor.pointer_moved(middle);
    editor.pointer_button(MouseBtn::Right, true);
    let by = Vec2::new(30.0, -20.0);
    editor.pointer_moved(middle + by);
    editor.pointer_button(MouseBtn::Right, false);
    // What was under the pointer stays under it.
    assert!((seen(&editor, at + by) - before).length() < 1e-4);
    assert_eq!(editor.camera.target.z, 3.0);
    // A point and its ray belong together, and nothing gets smaller far away.
    for z in [-90.0, 0.0, 30.0] {
        let p = DVec3::new(before.x, before.y, z);
        let there = editor.camera.project(p, size).unwrap();
        assert!((there - (at + by)).length() < 1e-2, "{there:?}");
    }
    let height = |e: &EditorState| e.camera.to_render_camera().ortho_height;
    let old = height(&editor);
    editor.scroll(2.0);
    assert!(height(&editor) < old * 0.9);
    editor.key(KeyCode::Digit2, true, None, &mut Empty);
    assert_eq!(height(&editor), 0.0);
    let look = r#"{"x":1,"y":2,"z":3,"flat":true}"#;
    call(&mut editor, "editor.look", look).unwrap();
    assert!(height(&editor) > 0.0);
}

#[test]
fn both_parts_of_a_size_have_a_field() {
    let dir = TempDir::new("sprite_fields");
    let mut editor = open(&dir);
    let e = editor.add_object("sprite").unwrap();
    // The buttons that make `size.x` and `size.y` larger and `pivot.y` smaller.
    for at in [(1261.0, 212.0), (1261.0, 234.0), (1106.0, 278.0)] {
        editor.pointer_moved(Vec2::new(at.0, at.1));
        for pressed in [true, false] {
            editor.pointer_button(MouseBtn::Left, pressed);
            editor.capture(&mut Empty, 1280, 720).unwrap();
        }
    }
    let sprite = editor.edit_runtime.world.get::<Sprite>(e).unwrap();
    assert_eq!(sprite.size, Vec2::splat(1.05));
    assert_eq!(sprite.pivot, Vec2::new(0.5, 0.49));
}

#[test]
fn the_arcade_on_the_island_plays_by_itself() {
    let mut ctx = EngineContext::new_headless().unwrap();
    let mut plugin = SandboxGame;
    let mut game = load_game(&mut ctx, &mut plugin, &GameSource::Code).unwrap();
    let bodies = |game: &EngineRuntime| {
        let flat = game.world.iter::<RigidBody>().filter(|(_, rb)| rb.flat);
        let place = |e| *game.world.get::<TransformComponent>(e).unwrap();
        let all = flat.map(|(e, rb)| (place(e), *rb));
        all.collect::<Vec<_>>()
    };
    let start = bodies(&game);
    assert_eq!(start.len(), 7);
    let mut steps = 0;
    for _ in 0..600 {
        game.step(&mut ctx, &mut plugin, 1.0 / 60.0);
        let mut animations = game.world.iter::<SpriteAnimation>();
        steps += animations.next().map_or(0, |(_, a)| a.fired.len());
    }
    // Two in each of the 20 rounds that take half a second.
    assert!((39..=40).contains(&steps), "{steps}");
    let world = &mut game.world;
    world
        .iter_mut::<Camera3D>()
        .for_each(|(_, c)| c.active = false);
    let eye = world.spawn();
    let place = TransformComponent::from_position(DVec3::new(5.2, 7.9, -1.2));
    world.insert(eye, place);
    world.insert(eye, Camera3D::default());
    let shot = capture_frame(&mut ctx, &mut game, None, SIZE, SIZE);
    assert_eq!(ctx.asset_error(), None);
    let shot = Picture(shot.unwrap().0);
    shot.keep("arcade");
    // Stars on the wall and light spots on the balls.
    assert!(shot.count([0xF6, 0xC4, 0x53]) > 20);
    let end = bodies(&game);
    for ((before, _), (after, rb)) in start.iter().zip(&end) {
        assert_eq!(before.position.z, after.position.z);
        assert!((3.6..6.8).contains(&after.position.x) && after.position.y > 6.4);
        assert!(after.position.y < before.position.y - 0.3);
        assert!(rb.sleeping, "{after:?} {rb:?}");
    }
}

/// Terrain is only loaded around what the editor looks at, and its eye may be outside.
#[test]
fn objects_are_picked_from_outside_the_loaded_terrain() {
    for (distance, flat) in [(20.0, false), (60.0, false), (20.0, true)] {
        let dir = TempDir::new(&format!("outside{distance}{flat}"));
        let mut editor = open(&dir);
        let e = editor.add_object("terrain").unwrap();
        let radius = r#""component":"world.terrain","field":"radius","value":1"#;
        patch(&mut editor, e, radius).unwrap();
        call(&mut editor, "editor.look", r#"{"x":100,"y":40,"z":40}"#).unwrap();
        // This waits until the ground is there.
        call(&mut editor, "voxel.get", r#"{"x":100,"y":40,"z":40}"#).unwrap();
        let at = DVec3::new(100.0, 40.0, 40.0);
        let world = &mut editor.edit_runtime.world;
        let e = world.spawn();
        world.insert(e, TransformComponent::from_position(at));
        let shape = BoxCollider {
            half_extents: Vec3::splat(3.0),
            is_static: true,
        };
        world.insert(e, shape);
        editor.camera.target = at;
        editor.camera.distance = distance;
        editor.camera.pitch = -0.3;
        if flat {
            editor.key(KeyCode::Digit2, true, None, &mut Empty);
        }
        editor.select(None);
        click(&mut editor, 0.0, 0.0);
        assert_eq!(editor.selected, Some(e), "{distance} {flat}");
    }
}
