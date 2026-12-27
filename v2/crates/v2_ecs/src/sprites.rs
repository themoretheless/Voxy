//! Flat pictures in the world: sprites, what makes them move, and maps of tiles.

use crate::{Inactive, Reflect, TransformComponent, World};
use std::collections::HashSet;
use v2_math::{Color, DVec3, Vec2, Vec3};

/// Cells of one map.
pub const MAX_TILES: usize = 65_536;
const MAX_FRAMES: u32 = 256;
const MAX_EVENTS: usize = 64;
const MAX_SIZE: f32 = 16_384.0;

#[derive(Reflect, Clone, Debug, PartialEq)]
#[reflect(
    id = "core.sprite",
    category = "2D",
    persist,
    validate = Self::validate,
    doc = "Flat picture without light. It faces +Z, and what stands in front of it hides it"
)]
pub struct Sprite {
    #[reflect(doc = "Path of a .png or .jpg asset, or nothing for a white one")]
    pub texture: String,
    #[reflect(range = 0.001..=16384.0, speed = 0.05, doc = "Metres")]
    pub size: Vec2,
    #[reflect(
        range = 0.0..=1.0,
        speed = 0.01,
        doc = "Point of the picture that is at the position, from the lower left corner"
    )]
    pub pivot: Vec2,
    #[reflect(range = 0.0..=1.0, speed = 0.01, doc = "Upper left corner of what is shown")]
    pub uv_min: Vec2,
    #[reflect(range = 0.0..=1.0, speed = 0.01, doc = "Lower right corner of what is shown")]
    pub uv_max: Vec2,
    #[reflect(color, doc = "Multiplies the picture, also how much shines through")]
    pub color: Color,
    #[reflect(doc = "A higher one is in front of a lower one, wherever they stand")]
    pub layer: i32,
    #[reflect(doc = "The same inside of a layer")]
    pub order: i32,
    pub flip_x: bool,
    pub flip_y: bool,
}

impl Default for Sprite {
    fn default() -> Self {
        Self {
            texture: String::new(),
            size: Vec2::ONE,
            pivot: Vec2::splat(0.5),
            uv_min: Vec2::ZERO,
            uv_max: Vec2::ONE,
            color: Color::WHITE,
            layer: 0,
            order: 0,
            flip_x: false,
            flip_y: false,
        }
    }
}

fn check_size(name: &str, size: Vec2) -> Result<(), String> {
    let is_good = |v: f32| v > 0.0 && v <= MAX_SIZE;
    if is_good(size.x) && is_good(size.y) {
        return Ok(());
    }
    Err(format!("{name} must be > 0 and <= {MAX_SIZE}"))
}

fn check_color(color: Color) -> Result<(), String> {
    let parts = [color.r, color.g, color.b, color.a];
    if parts.into_iter().all(|v| (0.0..=1.0).contains(&v)) {
        return Ok(());
    }
    Err("color must be in [0, 1]".into())
}

/// Where a point of the plane of an object is in the world.
fn in_world(tr: &TransformComponent, p: Vec2) -> DVec3 {
    let p = Vec2::new(p.x * tr.scale.x, p.y * tr.scale.y);
    tr.position + tr.rotation.rotate_vec3(Vec3::new(p.x, p.y, 0.0)).as_dvec3()
}

fn corners(tr: &TransformComponent, min: Vec2, max: Vec2) -> [DVec3; 4] {
    let around = [min, Vec2::new(max.x, min.y), max, Vec2::new(min.x, max.y)];
    around.map(|p| in_world(tr, p))
}

impl Sprite {
    fn validate(&mut self) -> Result<(), String> {
        check_size("size", self.size)?;
        check_color(self.color)?;
        let is_inside = |v: Vec2| (0.0..=1.0).contains(&v.x) && (0.0..=1.0).contains(&v.y);
        if ![self.pivot, self.uv_min, self.uv_max]
            .into_iter()
            .all(is_inside)
        {
            return Err("pivot, uv_min and uv_max must be in [0, 1]".into());
        }
        if self.uv_min.x >= self.uv_max.x || self.uv_min.y >= self.uv_max.y {
            return Err("uv_min must be < uv_max".into());
        }
        Ok(())
    }

    /// Lower left, lower right, upper right and upper left corner.
    pub fn corners(&self, tr: &TransformComponent) -> [DVec3; 4] {
        let least = Vec2::new(-self.pivot.x * self.size.x, -self.pivot.y * self.size.y);
        corners(tr, least, least + self.size)
    }

    /// Texture coordinates of the upper left and the lower right corner. An animation shows one
    /// frame of what the sprite cuts out.
    pub fn uv(&self, animation: Option<&SpriteAnimation>) -> [Vec2; 2] {
        let (from, size) = (self.uv_min, self.uv_max - self.uv_min);
        let [min, max] = animation.map_or([Vec2::ZERO, Vec2::ONE], SpriteAnimation::uv);
        let [mut min, mut max] = [min, max].map(|p| from + Vec2::new(p.x * size.x, p.y * size.y));
        if self.flip_x {
            (min.x, max.x) = (max.x, min.x);
        }
        if self.flip_y {
            (min.y, max.y) = (max.y, min.y);
        }
        [min, max]
    }
}

/// Corners of a cell of a sheet, counted from the upper left one to the right.
fn cell(columns: u32, rows: u32, number: u32) -> [Vec2; 2] {
    let (columns, rows) = (columns.max(1), rows.max(1));
    let (x, y) = (number % columns, number / columns);
    let at = |x: u32, y: u32| Vec2::new(x as f32 / columns as f32, y as f32 / rows as f32);
    [at(x, y), at(x + 1, y + 1)]
}

#[derive(Reflect, Clone, Debug, PartialEq)]
#[reflect(
    id = "core.sprite_animation",
    category = "2D",
    persist,
    validate = Self::validate,
    doc = "Next to a Sprite: shows the cells of its picture one after another"
)]
pub struct SpriteAnimation {
    #[reflect(range = 1.0..=256.0, doc = "Cells of the picture side by side")]
    pub columns: u32,
    #[reflect(range = 1.0..=256.0)]
    pub rows: u32,
    #[reflect(doc = "Cell of the first frame, counted from 0 at the upper left to the right")]
    pub first: u32,
    #[reflect(range = 1.0..=256.0, doc = "Frames")]
    pub count: u32,
    #[reflect(range = 0.01..=240.0, speed = 0.5, doc = "Frames in a second")]
    pub fps: f32,
    #[reflect(range = 0.0..=100.0, speed = 0.05)]
    pub speed: f32,
    #[reflect(doc = "Without it the last frame stays")]
    pub looping: bool,
    pub playing: bool,
    #[reflect(doc = "Frames that tell the game something, like `3 step, 7 step`")]
    pub events: String,
    #[reflect(read_only, doc = "Seconds since the first frame")]
    pub elapsed: f32,
    #[reflect(read_only)]
    pub frame: u32,
    #[reflect(read_only, doc = "Events of the last step")]
    pub fired: Vec<String>,
}

impl Default for SpriteAnimation {
    fn default() -> Self {
        Self {
            columns: 1,
            rows: 1,
            first: 0,
            count: 1,
            fps: 12.0,
            speed: 1.0,
            looping: true,
            playing: true,
            events: String::new(),
            elapsed: 0.0,
            frame: 0,
            fired: Vec::new(),
        }
    }
}

impl SpriteAnimation {
    fn validate(&mut self) -> Result<(), String> {
        let cells = u64::from(self.columns) * u64::from(self.rows);
        if self.count == 0 || self.count > MAX_FRAMES {
            return Err(format!("count must be in [1, {MAX_FRAMES}]"));
        }
        if u64::from(self.first) + u64::from(self.count) > cells {
            return Err(format!("the picture has only {cells} cells"));
        }
        if !(self.fps > 0.0 && self.fps <= 240.0) {
            return Err("fps must be > 0 and <= 240".into());
        }
        if !(0.0..=100.0).contains(&self.speed) {
            return Err("speed must be in [0, 100]".into());
        }
        if !(self.elapsed.is_finite() && self.elapsed >= 0.0) {
            return Err("elapsed must be >= 0".into());
        }
        self.frame = self.frame.min(self.count - 1);
        self.parse_events().map(|_| ())
    }

    fn parse_events(&self) -> Result<Vec<(u32, &str)>, String> {
        let parts = self.events.split(',').map(str::trim);
        let events = parts.filter(|part| !part.is_empty()).map(|part| {
            let bad = |why: &str| format!("event `{part}` {why}");
            let (frame, name) = part
                .split_once(char::is_whitespace)
                .ok_or_else(|| bad("needs a frame and a name"))?;
            let frame: u32 = frame.parse().map_err(|_| bad("needs a frame first"))?;
            if frame >= self.count {
                return Err(bad("is after the last frame"));
            }
            let name = name.trim();
            if name.len() > 128 {
                return Err(bad("has a name of more than 128 bytes"));
            }
            Ok((frame, name))
        });
        let events: Vec<_> = events.collect::<Result<_, String>>()?;
        if events.len() > MAX_EVENTS {
            return Err(format!("more than {MAX_EVENTS} events"));
        }
        Ok(events)
    }

    /// Shows this frame now, without its events.
    pub fn set_frame(&mut self, frame: u32) {
        self.frame = frame.min(self.count.max(1) - 1);
        self.elapsed = self.frame as f32 / self.fps;
        while self.frames_at(self.elapsed.into()) < f64::from(self.frame) {
            self.elapsed = self.elapsed.next_up();
        }
    }

    pub fn restart(&mut self) {
        self.set_frame(0);
        self.playing = true;
    }

    fn frames_at(&self, elapsed: f64) -> f64 {
        (elapsed * f64::from(self.fps)).floor()
    }

    fn step(&mut self, dt: f32) {
        self.fired.clear();
        let count = self.count.max(1);
        if !self.playing {
            return;
        }
        let mut elapsed = f64::from(self.elapsed) + f64::from(dt) * f64::from(self.speed);
        let whole = f64::from(count) / f64::from(self.fps);
        if self.looping {
            // The time stays short, because later it would have no digits left for a step.
            if self.frames_at(elapsed) >= f64::from(count) {
                elapsed = (elapsed % whole).max(0.0);
            }
        } else {
            elapsed = elapsed.min(whole);
        }
        self.elapsed = elapsed as f32;
        let frame = self.frames_at(self.elapsed.into()) as u32;
        let frame = match self.looping {
            true => frame % count,
            false => frame.min(count - 1),
        };
        let before = self.frame.min(count - 1);
        // Of a step over more than a whole loop only the rest counts.
        let entered = match self.looping {
            true => (frame + count - before) % count,
            false => frame.saturating_sub(before),
        };
        self.frame = frame;
        if entered == 0 || self.events.is_empty() {
            return;
        }
        let Ok(events) = self.parse_events() else {
            return;
        };
        let frames = (1..=entered).map(|i| (before + i) % count);
        let of = |frame| events.iter().filter(move |(at, _)| *at == frame);
        let names = frames.flat_map(of).map(|(_, name)| name.to_string());
        self.fired = names.collect();
    }

    fn uv(&self) -> [Vec2; 2] {
        cell(self.columns, self.rows, self.first + self.frame)
    }
}

/// Lets the time of all animations go on.
pub fn step_sprites(world: &mut World, dt: f32) {
    let off: HashSet<_> = world.iter::<Inactive>().map(|(e, _)| e).collect();
    for (entity, animation) in world.iter_mut::<SpriteAnimation>() {
        if off.contains(&entity) {
            animation.fired.clear();
        } else {
            animation.step(dt);
        }
    }
}

#[derive(Reflect, Clone, Debug, PartialEq)]
#[reflect(
    id = "core.tilemap",
    category = "2D",
    persist,
    validate = Self::validate,
    doc = "Wall of tiles from one picture, drawn like a Sprite. It is not solid"
)]
pub struct Tilemap {
    #[reflect(doc = "Path of a .png or .jpg asset, or nothing for white tiles")]
    pub texture: String,
    #[reflect(range = 1.0..=4096.0, doc = "Tiles of the picture side by side")]
    pub columns: u32,
    #[reflect(range = 1.0..=4096.0)]
    pub rows: u32,
    #[reflect(range = 1.0..=65536.0, doc = "Tiles of the map side by side")]
    pub width: u32,
    #[reflect(range = 1.0..=65536.0)]
    pub height: u32,
    #[reflect(range = 0.001..=16384.0, speed = 0.05, doc = "Metres")]
    pub tile_size: Vec2,
    #[reflect(speed = 0.1, doc = "Lower left corner of the map from the position")]
    pub origin: Vec2,
    #[reflect(color)]
    pub color: Color,
    #[reflect(doc = "As for a Sprite")]
    pub layer: i32,
    pub order: i32,
    #[reflect(
        doc = "Rows from the top, each on a line of its own or behind a /. Numbers of tiles in the picture from 0 with blanks between them, a dot is empty, and so is what is missing"
    )]
    pub tiles: String,
}

impl Default for Tilemap {
    fn default() -> Self {
        Self {
            texture: String::new(),
            columns: 1,
            rows: 1,
            width: 1,
            height: 1,
            tile_size: Vec2::ONE,
            origin: Vec2::ZERO,
            color: Color::WHITE,
            layer: 0,
            order: 0,
            tiles: "0".into(),
        }
    }
}

impl Tilemap {
    fn validate(&mut self) -> Result<(), String> {
        check_size("tile_size", self.tile_size)?;
        check_color(self.color)?;
        if !(self.origin.x.is_finite() && self.origin.y.is_finite()) {
            return Err("origin must be finite".into());
        }
        if self.columns == 0 || self.rows == 0 || self.width == 0 || self.height == 0 {
            return Err("columns, rows, width and height must be > 0".into());
        }
        self.cells().map(|_| ())
    }

    /// Tile of every cell, row by row from the lowest one.
    pub fn cells(&self) -> Result<Vec<Option<u32>>, String> {
        let (width, height) = (self.width as usize, self.height as usize);
        let count = width.checked_mul(height).filter(|&n| n <= MAX_TILES);
        let count = count.ok_or_else(|| format!("more than {MAX_TILES} tiles"))?;
        let sheet = u64::from(self.columns) * u64::from(self.rows);
        let mut cells = vec![None; count];
        let text = self.tiles.trim_end();
        for (i, row) in text
            .split(['\n', '/'])
            .enumerate()
            .filter(|_| !text.is_empty())
        {
            let bad = |why: String| format!("row {} of the tiles: {why}", i + 1);
            for (x, tile) in row.split_whitespace().enumerate() {
                if i >= height {
                    return Err(bad(format!("the map is {height} high")));
                }
                if x >= width {
                    return Err(bad(format!("the map is {width} wide")));
                }
                if tile == "." {
                    continue;
                }
                let number: u32 = tile
                    .parse()
                    .map_err(|_| bad(format!("`{tile}` is neither a number nor a dot")))?;
                if u64::from(number) >= sheet {
                    return Err(bad(format!("the picture has no tile {number}")));
                }
                cells[(height - 1 - i) * width + x] = Some(number);
            }
        }
        Ok(cells)
    }

    /// Corners of the whole map, in the order of `Sprite::corners`.
    pub fn corners(&self, tr: &TransformComponent) -> [DVec3; 4] {
        let size = Vec2::new(
            self.width as f32 * self.tile_size.x,
            self.height as f32 * self.tile_size.y,
        );
        corners(tr, self.origin, self.origin + size)
    }

    /// Texture coordinates of the upper left and the lower right corner of a tile.
    pub fn uv(&self, tile: u32) -> [Vec2; 2] {
        cell(self.columns, self.rows, tile)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DynamicValue, World};
    use v2_math::Quat;

    fn strip(count: u32, fps: f32) -> SpriteAnimation {
        SpriteAnimation {
            columns: count,
            count,
            fps,
            ..SpriteAnimation::default()
        }
    }

    #[test]
    fn frames_follow_the_clock() {
        for (count, fps, speed, dt) in [
            (4, 12.0, 1.0, 1.0 / 60.0),
            (7, 30.0, 0.5, 1.0 / 60.0),
            (3, 7.0, 1.0, 1.0 / 60.0),
            (256, 240.0, 2.0, 1.0 / 60.0),
            (5, 24.0, 100.0, 1.0 / 144.0),
            (1, 0.5, 1.0, 1.0),
        ] {
            let mut a = strip(count, fps);
            a.speed = speed;
            for step in 1..=5000 {
                a.step(dt);
                let time = f64::from(step) * f64::from(dt) * f64::from(speed);
                let at = time * f64::from(fps);
                // Right at the border both are good.
                let around = [at - 1e-2, at + 1e-2].map(|t| t.max(0.0) as u32 % count);
                assert!(around.contains(&a.frame), "{count} {fps}: {step} {a:?}");
                assert!(a.elapsed < (count + 1) as f32 / fps);
            }
        }
        // It neither goes on nor back while it stands.
        let mut a = strip(8, 7.0);
        a.step(0.3);
        let there = a.clone();
        a.speed = 0.0;
        for _ in 0..100 {
            a.step(1.0 / 60.0);
        }
        assert_eq!((a.frame, a.elapsed), (there.frame, there.elapsed));
        (a.speed, a.playing) = (1.0, false);
        a.step(1.0);
        assert_eq!((a.frame, a.elapsed), (there.frame, there.elapsed));
        a.restart();
        assert!(a.playing && a.frame == 0 && a.elapsed == 0.0);
    }

    #[test]
    fn a_frame_can_be_chosen() {
        for fps in [3.0, 7.0, 11.0, 12.0, 59.94, 240.0] {
            let mut a = strip(256, fps);
            a.events = "9 there".into();
            for frame in 0..256 {
                a.set_frame(frame);
                a.step(0.0);
                assert_eq!(a.frame, frame, "{fps}");
                assert!(a.fired.is_empty());
            }
            a.set_frame(999);
            assert_eq!(a.frame, 255);
        }
    }

    #[test]
    fn events_fire_once_for_each_frame_also_over_the_wrap() {
        let mut a = strip(4, 10.0);
        a.events = "0 start, 2 left foot,2 dust, 3 end".into();
        let mut all = Vec::new();
        a.step(0.01);
        assert!(a.fired.is_empty());
        for _ in 0..80 {
            a.step(0.01);
            all.extend(a.fired.clone());
        }
        let round = ["left foot", "dust", "end", "start"];
        assert_eq!(all, [round, round].concat());
        // Several frames in one step come in their order, and only the last step counts.
        a.set_frame(1);
        a.step(0.3);
        assert_eq!(a.fired, round);
        a.step(0.0);
        assert!(a.fired.is_empty());
        a.set_frame(1);
        a.step(0.11);
        a.playing = false;
        a.step(0.11);
        assert!(a.fired.is_empty());
        // No more than that of one step.
        a = strip(9, 10.0);
        a.events = (0..64).map(|i| format!("{} e{i},", i % 9)).collect();
        a.step(0.85);
        assert_eq!(a.fired.len(), 56);
    }

    #[test]
    fn the_last_frame_stays_without_looping() {
        let mut a = strip(4, 10.0);
        (a.looping, a.events) = (false, "0 start, 3 end".into());
        let mut all = Vec::new();
        for _ in 0..200 {
            a.step(0.02);
            all.extend(a.fired.clone());
        }
        assert_eq!((a.frame, all), (3, vec!["end".to_string()]));
        // Nothing goes on in what a save would hold.
        assert_eq!(a.elapsed, 0.4);
        (a.count, a.events) = (2, String::new());
        assert!(a.validate().is_ok() && a.frame == 1);
    }

    #[test]
    fn a_step_over_a_whole_loop_fires_the_difference() {
        let mut a = strip(4, 10.0);
        a.events = "0 a, 1 b, 2 c, 3 d".into();
        a.step(0.05);
        a.step(0.6);
        assert_eq!(
            (a.frame, a.fired.clone()),
            (2, vec!["b".into(), "c".into()])
        );
        a.step(0.8);
        assert_eq!((a.frame, a.fired.len()), (2, 0));
    }

    #[test]
    fn animations_step_unless_they_are_off() {
        let mut world = World::new();
        let [on, off] = [0, 1].map(|_| {
            let e = world.spawn();
            let mut a = strip(4, 10.0);
            a.events = "1 step".into();
            world.insert(e, a);
            e
        });
        step_sprites(&mut world, 0.15);
        world.insert(off, Inactive);
        assert_eq!(world.get::<SpriteAnimation>(off).unwrap().fired, ["step"]);
        step_sprites(&mut world, 0.1);
        let a = |e| world.get::<SpriteAnimation>(e).unwrap();
        assert_eq!((a(on).frame, a(off).frame), (2, 1));
        assert!(a(off).fired.is_empty());
    }

    #[test]
    fn wrong_values_are_refused() {
        let animation = |field: &str, value: DynamicValue| {
            let mut a = strip(4, 10.0);
            a.set_field(field, &value).is_ok() && a.validate().is_ok()
        };
        for (field, value) in [
            ("count", DynamicValue::U64(0)),
            ("count", DynamicValue::U64(5)),
            ("first", DynamicValue::U64(1)),
            ("columns", DynamicValue::U64(3)),
            ("fps", DynamicValue::F32(0.0)),
            ("fps", DynamicValue::F32(241.0)),
            ("speed", DynamicValue::F32(-0.1)),
            ("speed", DynamicValue::F32(101.0)),
            ("elapsed", DynamicValue::F32(-1.0)),
            ("elapsed", DynamicValue::F32(f32::NAN)),
            ("events", DynamicValue::String("4 late".into())),
            ("events", DynamicValue::String("step".into())),
            ("events", DynamicValue::String("x step".into())),
            (
                "events",
                DynamicValue::String(format!("1 {}", "x".repeat(129))),
            ),
            ("events", DynamicValue::String("1 x,".repeat(65))),
        ] {
            assert!(!animation(field, value.clone()), "{field} {value:?}");
        }
        assert!(animation(
            "events",
            DynamicValue::String("3 a b, 0 c,".into())
        ));
        let sprite = |field: &str, value: DynamicValue| {
            let mut s = Sprite::default();
            s.set_field(field, &value).is_ok() && s.validate().is_ok()
        };
        let v = |x, y| DynamicValue::Vec2(Vec2::new(x, y));
        for (field, value) in [
            ("size", v(0.0, 1.0)),
            ("size", v(1.0, 16385.0)),
            ("size", v(f32::NAN, 1.0)),
            ("pivot", v(1.1, 0.0)),
            ("uv_min", v(1.0, 0.0)),
            ("uv_min", v(-0.1, 0.0)),
            ("uv_max", v(1.0, 0.0)),
            ("uv_max", v(1.0, 1.1)),
            (
                "color",
                DynamicValue::Color(Color::rgba(1.0, 1.0, 1.0, 1.5)),
            ),
        ] {
            assert!(!sprite(field, value.clone()), "{field} {value:?}");
        }
        assert!(sprite("size", v(16384.0, 0.01)));
    }

    #[test]
    fn tiles_are_parsed_and_bad_rows_are_named() {
        let mut map = Tilemap {
            columns: 2,
            rows: 3,
            width: 3,
            height: 2,
            tiles: "0 . 5\n1 2\n".into(),
            ..Tilemap::default()
        };
        let cells = [Some(1), Some(2), None, Some(0), None, Some(5)];
        assert_eq!(map.cells().unwrap(), cells);
        map.tiles = "0 . 5 / 1 2".into();
        assert_eq!(map.cells().unwrap(), cells);
        // A row more is no mistake as long as it has no tiles.
        map.tiles = "0 . 5 / 1 2 /\n".into();
        assert_eq!(map.cells().unwrap(), cells);
        assert_eq!(map.uv(5), [Vec2::new(0.5, 2.0 / 3.0), Vec2::ONE]);
        // What is missing at the end is empty.
        map.tiles = "3".into();
        assert_eq!(map.cells().unwrap()[3], Some(3));
        map.tiles = String::new();
        assert_eq!(map.cells().unwrap(), [None; 6]);
        for (tiles, error) in [
            ("0 0\n0 6", "row 2 of the tiles: the picture has no tile 6"),
            (
                "0 -1",
                "row 1 of the tiles: `-1` is neither a number nor a dot",
            ),
            ("0\n0 0 0 0", "row 2 of the tiles: the map is 3 wide"),
            ("0\n0\n0", "row 3 of the tiles: the map is 2 high"),
        ] {
            map.tiles = tiles.into();
            assert_eq!(map.validate().unwrap_err(), error);
        }
        map.tiles.clear();
        for field in ["columns", "rows", "width", "height"] {
            let mut map = map.clone();
            map.set_field(field, &DynamicValue::U64(0)).unwrap();
            assert!(map.validate().is_err(), "{field}");
        }
        map.origin.y = f32::INFINITY;
        assert!(map.validate().is_err());
        map.origin.y = 0.0;
        (map.width, map.height) = (256, 256);
        assert!(map.validate().is_ok());
        map.width = 257;
        assert!(map.validate().is_err());
        (map.width, map.height) = (u32::MAX, u32::MAX);
        assert!(map.validate().is_err());
    }

    #[test]
    fn sprite_placement_follows_pivot_scale_and_turn() {
        let tr = TransformComponent {
            position: DVec3::new(10.0, 20.0, 1e6),
            rotation: Quat::from_axis_angle(Vec3::Z, std::f32::consts::FRAC_PI_2),
            scale: Vec3::new(2.0, 3.0, 9.0),
        };
        let sprite = Sprite {
            size: Vec2::new(4.0, 1.0),
            pivot: Vec2::new(0.25, 0.0),
            ..Sprite::default()
        };
        let near = |a: DVec3, x: f64, y: f64| (a - DVec3::new(x, y, 1e6)).length() < 1e-5;
        // From -1 to 3 along, twice as long, and from 0 to 1 up, three times as high. A quarter
        // turn makes (-y, x) of it.
        let [a, b, c, d] = sprite.corners(&tr);
        assert!(near(a, 10.0, 18.0) && near(b, 10.0, 26.0));
        assert!(near(c, 7.0, 26.0) && near(d, 7.0, 18.0));
        let map = Tilemap {
            width: 2,
            height: 3,
            tile_size: Vec2::new(0.5, 2.0),
            origin: Vec2::new(1.0, -1.0),
            ..Tilemap::default()
        };
        let [a, _, c, _] = map.corners(&tr);
        assert!(near(a, 13.0, 22.0) && near(c, -5.0, 24.0));
    }

    #[test]
    fn a_frame_is_cut_out_of_what_the_sprite_shows() {
        let mut sprite = Sprite {
            uv_min: Vec2::new(0.5, 0.0),
            uv_max: Vec2::new(1.0, 0.5),
            ..Sprite::default()
        };
        let mut a = SpriteAnimation {
            columns: 2,
            rows: 2,
            first: 1,
            count: 3,
            ..SpriteAnimation::default()
        };
        assert_eq!(sprite.uv(None), [sprite.uv_min, sprite.uv_max]);
        let v = Vec2::new;
        assert_eq!(sprite.uv(Some(&a)), [v(0.75, 0.0), v(1.0, 0.25)]);
        a.set_frame(1);
        assert_eq!(sprite.uv(Some(&a)), [v(0.5, 0.25), v(0.75, 0.5)]);
        sprite.flip_x = true;
        assert_eq!(sprite.uv(Some(&a)), [v(0.75, 0.25), v(0.5, 0.5)]);
        (sprite.flip_x, sprite.flip_y) = (false, true);
        assert_eq!(sprite.uv(Some(&a)), [v(0.5, 0.5), v(0.75, 0.25)]);
    }
}
