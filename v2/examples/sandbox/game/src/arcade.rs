//! Everything flat on the island: an arcade cabinet in which bodies move in one plane, and signs
//! above things.

use crate::spawn_box;
use std::sync::OnceLock;
use v2_audio::spawn_sfx;
use v2_ecs::{Entity, Name, Sprite, SpriteAnimation, Tilemap, TransformComponent, World};
use v2_math::{DVec3, Quat, Vec2, Vec3};
use v2_physics::{BoxCollider, RigidBody, SphereCollider};
use v2_runtime::encode_png_rgba;

/// Sheet of 4 x 3 pictures.
pub const ARCADE: &str = "pictures/arcade.png";

const SHEET: [u32; 2] = [4, 3];
const TILE: usize = 8;
const BRICKS: u32 = 0;
const STARS: u32 = 1;
const CRATE: u32 = 2;
const BALL: u32 = 3;
const RUNNER: u32 = 4;
const SNOW: u32 = 8;
const SPRING: u32 = 9;

/// One letter for a pixel, those of a tile below each other.
#[rustfmt::skip]
const PICTURES: [[&str; TILE]; 3] = [
    ["bbbbbbbn nnnnnnnn wwwwwwww ..yyyy..",
     "bbbbbbbn nnnnnnyn wdwwwwdw .yyyyyy.",
     "bbbbbbbn nnnnnnnn wwdwwdww ywkyykwy",
     "nnnnnnnn nnynnnnn wwwddwww yykyykyy",
     "bbbnbbbb nnnnnnnn wwwddwww yyyyyyyy",
     "bbbnbbbb nnnnnnnn wwdwwdww ykyyyyky",
     "bbbnbbbb nnnnnyn. wdwwwwdw .ykkkky.",
     "nnnnnnnn nynnnnnn wwwwwwww ..yyyy.."],
    ["..rrr... ..rrr... ..rrr... ..rrr...",
     "..sks... ..sks... ..sks... ..sks...",
     "..sss... ..sss... ..sss... ..sss...",
     ".rrrrr.. ..rrr... .rrrrr.. ..rrr...",
     "s.rrr.s. .srrs... s.rrr.s. .srrs...",
     "..ccc... ..ccc... ..ccc... ..ccc...",
     ".c..cc.. ..cc.... .cc..c.. ..cc....",
     "k.....k. ..kk.... k.....k. ..kk...."],
    ["...i.... ...g.... ........ ........",
     ".i.i.i.. ..ggg... ........ ........",
     "..iii... .ggggg.. ........ ........",
     "iiiiiii. ggggggg. ........ ........",
     "..iii... ..ggg... ........ ........",
     ".i.i.i.. ..ggg... ........ ........",
     "...i.... ..ggg... ........ ........",
     "........ ........ ........ ........"],
];

/// The file of `ARCADE`.
pub(crate) fn sheet() -> Vec<u8> {
    static FILE: OnceLock<Vec<u8>> = OnceLock::new();
    let file = FILE.get_or_init(|| {
        let rows = PICTURES.iter().flatten().flat_map(|row| row.split(' '));
        let pixels = rows.flat_map(str::chars).flat_map(|letter| match letter {
            'b' => [0x6E, 0x3B, 0x4E, 255],
            'n' => [0x24, 0x1F, 0x3D, 255],
            'y' => [0xF6, 0xC4, 0x53, 255],
            'w' => [0xB9, 0x8A, 0x55, 255],
            'd' => [0x7A, 0x52, 0x30, 255],
            'k' => [0x1B, 0x15, 0x20, 255],
            'r' => [0xD9, 0x5D, 0x48, 255],
            's' => [0xF0, 0xC4, 0x9A, 255],
            'c' => [0x3F, 0x7F, 0xC8, 255],
            'i' => [0xBF, 0xE3, 0xFF, 255],
            'g' => [0x5C, 0xD0, 0x6A, 255],
            _ => [0; 4],
        });
        let size = SHEET.map(|n| n * TILE as u32);
        // Nothing but a wrong table above could make it fail, and that would be seen at once.
        encode_png_rgba(size[0], size[1], &pixels.collect::<Vec<_>>()).unwrap_or_default()
    });
    file.clone()
}

fn picture(tile: u32, size: f32) -> Sprite {
    let [columns, rows] = SHEET.map(|n| n as f32);
    let [x, y] = [tile % SHEET[0], tile / SHEET[0]].map(|v| v as f32);
    Sprite {
        texture: ARCADE.into(),
        size: Vec2::splat(size),
        uv_min: Vec2::new(x / columns, y / rows),
        uv_max: Vec2::new((x + 1.0) / columns, (y + 1.0) / rows),
        layer: 1,
        ..Sprite::default()
    }
}

fn spawn(world: &mut World, name: &str, at: DVec3, sprite: Sprite) -> Entity {
    let e = world.spawn();
    world.insert(e, Name::new(name));
    world.insert(e, TransformComponent::from_position(at));
    world.insert(e, sprite);
    e
}

/// A cabinet with crates and balls that fall from shelf to shelf, and somebody who runs on the
/// spot.
pub(crate) fn spawn_arcade(world: &mut World) {
    let at = |x: f64, y: f64, z: f64| DVec3::new(5.2 + x, 6.0 + y, -4.3 + z);
    let part = |world: &mut World, place: DVec3, size: [f32; 3], color| {
        spawn_box(world, "Cabinet", place, Vec3::from(size), color)
    };
    part(world, at(0.0, 1.9, -0.4), [3.2, 3.4, 0.1], 0x241F3D);
    for x in [-1.7, 1.7] {
        part(world, at(x, 1.8, 0.0), [0.2, 3.6, 0.9], 0xD95D48);
    }
    part(world, at(0.0, 0.2, 0.0), [3.2, 0.4, 0.9], 0xD95D48);
    part(world, at(0.0, 3.5, 0.0), [3.2, 0.2, 0.9], 0xF6C453);
    for (x, y, lean) in [(-0.95, 2.25, -0.35), (0.9, 1.35, 0.3), (-0.95, 0.8, -0.25)] {
        let shelf = part(world, at(x, y, -0.05), [1.3, 0.08, 0.5], 0x3FB9B0);
        if let Some(tr) = world.get_mut::<TransformComponent>(shelf) {
            tr.rotation = Quat::from_axis_angle(Vec3::Z, lean);
        }
    }

    let wall = world.spawn();
    world.insert(wall, Name::new("ArcadeWall"));
    let place = TransformComponent::from_position(at(-1.6, 0.4, -0.34));
    world.insert(wall, place);
    let [columns, rows] = SHEET;
    let row = |tile: u32| vec![tile.to_string(); 8].join(" ");
    let tiles: Vec<_> = [STARS, STARS, STARS, STARS, STARS, STARS, BRICKS]
        .map(row)
        .into();
    let map = Tilemap {
        texture: ARCADE.into(),
        columns,
        rows,
        width: 8,
        height: 7,
        tile_size: Vec2::new(0.4, 3.0 / 7.0),
        tiles: tiles.join("\n"),
        ..Tilemap::default()
    };
    world.insert(wall, map);

    let body = RigidBody {
        friction: 0.1,
        flat: true,
        ..RigidBody::default()
    };
    for i in 0..7 {
        let is_ball = i % 3 == 1;
        let (name, tile) = match is_ball {
            true => ("ArcadeBall", BALL),
            false => ("ArcadeCrate", CRATE),
        };
        let place = at(
            -1.2 + 0.36 * f64::from(i),
            2.75 + 0.2 * f64::from(i % 2),
            0.0,
        );
        let e = spawn(world, name, place, picture(tile, 0.32));
        if is_ball {
            let ball = SphereCollider {
                radius: 0.16,
                is_static: false,
            };
            world.insert(e, ball);
        } else {
            let cube = BoxCollider {
                half_extents: Vec3::splat(0.16),
                is_static: false,
            };
            world.insert(e, cube);
        }
        world.insert(e, body);
    }

    let whole = Sprite {
        uv_min: Vec2::ZERO,
        uv_max: Vec2::ONE,
        layer: 2,
        ..picture(RUNNER, 0.6)
    };
    let runner = spawn(world, "ArcadeRunner", at(1.1, 0.7, 0.3), whole);
    let run = SpriteAnimation {
        columns,
        rows,
        first: RUNNER,
        count: 4,
        fps: 8.0,
        events: "0 step, 2 step".into(),
        ..SpriteAnimation::default()
    };
    world.insert(runner, run);
}

/// What the two pads do.
pub(crate) fn spawn_signs(world: &mut World) {
    for (name, x, tile) in [("IceSign", -5.8, SNOW), ("SpringSign", 5.8, SPRING)] {
        let at = DVec3::new(x, 7.6, 3.0);
        spawn(world, name, at, picture(tile, 0.8));
    }
}

/// Steps of whoever runs can be heard.
pub(crate) fn play_steps(world: &mut World) {
    let animations = world.iter::<SpriteAnimation>();
    let steps = animations.filter(|(_, a)| a.fired.iter().any(|name| name == "step"));
    let places = steps.filter_map(|(e, _)| world.get::<TransformComponent>(e));
    let places: Vec<_> = places.map(|tr| tr.position).collect();
    for at in places {
        spawn_sfx(world, "dig", 0.1, 1.6, Some(at));
    }
}
