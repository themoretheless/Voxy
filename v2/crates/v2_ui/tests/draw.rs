//! The picture of texts and controls.
mod common;

use common::TestFont;
use v2_ecs::{Entity, World};
use v2_math::Color;
use v2_ui::game::*;
use v2_ui::locale::Translations;
use v2_ui::text::{Font, Fonts, GlyphAtlas};
use v2_ui::{UiDrawList, UiTexture};

const VIEW: [f32; 2] = [100.0, 100.0];

struct Stage {
    world: World,
    fonts: Fonts,
    painter: UiPainter,
}

impl Stage {
    /// Every letter is half as wide as its size, and seven tenths of it high.
    fn new() -> Self {
        let mut stage = Self {
            world: World::new(),
            fonts: Fonts::default(),
            painter: UiPainter::default(),
        };
        stage.set_font(500);
        stage
    }

    fn set_font(&mut self, advance: u16) {
        let font = TestFont::blocks("abcdefgh ", advance).build();
        self.fonts.set("a.ttf", Font::parse(font).unwrap());
    }

    fn text(&mut self, content: &str, [x, y, w, h]: [f32; 4]) -> Entity {
        let e = self.world.spawn();
        let area = UiElement::new(x, y, w, h).colored(Color::TRANSPARENT);
        self.world.insert(e, area);
        let text = UiText {
            font: "a.ttf".into(),
            reference_height: 0.0,
            ..UiText::new(content, 20.0)
        };
        self.world.insert(e, text);
        e
    }

    fn draw(&mut self) -> UiDrawList {
        let frame = lay_out(&self.world, VIEW);
        let words = Translations::default();
        (self.painter).draw(&self.world, &frame, &self.fonts, &words)
    }

    /// Left, top, right and bottom of all glyphs.
    fn bounds(&mut self) -> [f32; 4] {
        let list = self.draw();
        assert!(!list.vertices.is_empty());
        let all = list.vertices.iter().map(|v| v.pos);
        all.fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, [x, y]| {
            [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)]
        })
    }
}

#[test]
fn alignment_goes_by_the_letters() {
    let mut stage = Stage::new();
    let e = stage.text("ab", [0.0, 0.0, 1.0, 1.0]);
    let mut set = |align: Align, valign: Align| {
        let text = stage.world.get_mut::<UiText>(e).unwrap();
        (text.align, text.valign) = (align, valign);
        stage.bounds()
    };
    // Two letters are 20 wide with a pixel of air at both ends, and 14 high.
    assert_eq!(set(Align::Start, Align::Start), [1.0, 6.0, 19.0, 20.0]);
    assert_eq!(set(Align::Center, Align::Center), [41.0, 43.0, 59.0, 57.0]);
    assert_eq!(set(Align::End, Align::End), [81.0, 86.0, 99.0, 100.0]);
}

#[test]
fn a_new_font_sets_the_text_again() {
    let mut stage = Stage::new();
    stage.text("ab", [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(stage.bounds()[2], 19.0);
    stage.set_font(1000);
    assert_eq!(stage.bounds()[2], 39.0);
}

#[test]
fn nothing_is_kept_of_texts_that_are_gone() {
    let mut stage = Stage::new();
    let all = [0.0, 0.5].map(|y| stage.text("ab", [0.0, y, 1.0, 0.5]));
    stage.draw();
    assert!(format!("{:?}", stage.painter).contains("texts: 2"));
    stage.world.despawn(all[0]);
    stage.draw();
    assert!(format!("{:?}", stage.painter).contains("texts: 1"));
}

#[test]
fn what_sticks_out_is_cut_off() {
    let mut stage = Stage::new();
    let e = stage.text("abcdefgh", [0.1, 0.0, 0.3, 1.0]);
    let clips = |list: UiDrawList| -> Vec<[u32; 4]> {
        let glyphs = list.batches.iter();
        let glyphs = glyphs.filter(|b| b.texture == UiTexture::Glyphs);
        glyphs.map(|b| b.clip_rect).collect()
    };
    assert_eq!(clips(stage.draw()), [[10, 0, 30, 100]]);
    stage.world.get_mut::<UiText>(e).unwrap().content = "abc".into();
    assert_eq!(clips(stage.draw()), [[0, 0, 100, 100]]);
}

#[test]
fn a_disabled_control_is_paler() {
    let mut stage = Stage::new();
    let e = stage.world.spawn();
    let area = UiElement::new(0.0, 0.0, 1.0, 1.0).colored(Color::TRANSPARENT);
    stage.world.insert(e, area);
    stage.world.insert(e, UiControl::slider(0.5, 0.0, 1.0, 0.0));
    let alpha = |stage: &mut Stage| stage.draw().vertices[0].color[3];
    assert_eq!(alpha(&mut stage), 1.0);
    stage.world.get_mut::<UiElement>(e).unwrap().enabled = false;
    assert!(alpha(&mut stage) < 0.5);
}

#[test]
fn the_atlas_only_grows_for_what_is_on_the_screen() {
    let mut stage = Stage::new();
    stage.painter.atlas = GlyphAtlas::with_size(64, 128);
    let e = stage.text("ab", [0.0, 0.0, 1.0, 1.0]);
    // Old sizes fill it again and again, and each time it is emptied.
    for step in 0..60 {
        stage.world.get_mut::<UiText>(e).unwrap().size = 20.0 + step as f32 * 0.25;
        assert_eq!(stage.draw().vertices.len(), 8, "{step}");
    }
    assert_eq!(stage.painter.atlas.size(), 64);
    // Eight letters do not fit at once.
    let text = stage.world.get_mut::<UiText>(e).unwrap();
    (text.content, text.size) = ("abcdefgh".into(), 36.0);
    assert_eq!(stage.draw().vertices.len(), 32);
    assert_eq!(stage.painter.atlas.size(), 128);
    // What never fits is left out, and the rest is still there.
    stage.world.get_mut::<UiText>(e).unwrap().size = 128.0;
    let small = stage.text("a", [0.0, 0.9, 1.0, 0.1]);
    stage.world.get_mut::<UiText>(small).unwrap().size = 8.0;
    assert!(stage.draw().vertices.len() >= 4);
}

/// The code of a game can write anything into the components, and nobody checks it.
#[test]
fn any_numbers_can_be_drawn() {
    let odd = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::MAX,
        f32::MIN_POSITIVE,
        -1.0,
        0.0,
        0.3,
        0.5,
        1.0,
        20.0,
    ];
    let mut seed = 7u64;
    let mut below = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 33) as usize % n
    };
    for _ in 0..4000 {
        let mut stage = Stage::new();
        let mut made: Vec<Entity> = Vec::new();
        for i in 0..6 {
            let mut any = || match below(3) {
                0 => odd[below(odd.len())],
                _ => below(100) as f32 * 0.01,
            };
            let e = stage.text("abc defg hab\ncd", [any(), any(), any(), any()]);
            let world = &mut stage.world;
            let text = world.get_mut::<UiText>(e).unwrap();
            (text.size, text.line_spacing, text.reference_height) = (any() * 20.0, any(), any());
            let control = UiControl {
                value: any(),
                min: any(),
                max: any(),
                step: any(),
                ..UiControl::default()
            };
            let layout = UiLayout {
                spacing: any(),
                padding: any(),
                ..UiLayout::default()
            };
            let item = UiLayoutItem {
                grow: any(),
                shrink: any(),
            };
            text.max_lines = below(4) as u32;
            let kinds = [
                ControlKind::Slider,
                ControlKind::Progress,
                ControlKind::Checkbox,
            ];
            let kind = kinds[below(3)];
            world.insert(e, UiControl { kind, ..control });
            if below(2) == 0 {
                let (wrap, auto_size) = (below(2) == 0, below(2) == 0);
                let columns = below(3) as u32;
                let layout = UiLayout {
                    wrap,
                    auto_size,
                    columns,
                    ..layout
                };
                world.insert(e, layout);
            }
            world.insert(e, item);
            if i > 0 {
                let entity = made[below(i)];
                world.insert(e, v2_ecs::Parent { entity });
            }
            made.push(e);
        }
        stage.draw();
        let mut player = UiPlayer::default();
        for (press, walk, step) in [(true, 1, 1), (false, 1, -1)] {
            let keys = UiKeys {
                pointer: Some([below(100) as f32, below(100) as f32]),
                press,
                release: !press,
                down: press,
                walk,
                arrows: [step, -step],
                activate: press,
                ..UiKeys::default()
            };
            player.step(&mut stage.world, VIEW, &keys);
        }
        stage.draw();
    }
}
