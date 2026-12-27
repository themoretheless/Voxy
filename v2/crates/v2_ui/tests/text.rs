//! Fonts, coverage, the atlas and lines of text.
mod common;

use common::{Dice, Shape, TestFont, TestGlyph, block, entry, square, table};
use v2_ui::text::*;

fn style(font: &str, size: f32, width: f32) -> TextStyle<'_> {
    TextStyle {
        font,
        size,
        width,
        line_spacing: 1.0,
        max_lines: 0,
    }
}

fn fonts(font: &TestFont) -> Fonts {
    let mut fonts = Fonts::default();
    fonts.set("a.ttf", Font::parse(font.build()).unwrap());
    fonts
}

/// The letters of a layout line by line, for a font in which the glyphs follow `chars`.
fn read(layout: &TextLayout, chars: &str) -> Vec<String> {
    let mut first = 0;
    let lines = layout.lines.iter().map(|(end, _)| {
        let glyphs = &layout.glyphs[first..*end];
        first = *end;
        let letter = |g: &PlacedGlyph| match g.font {
            0 if g.glyph == Font::builtin().glyph('…').unwrap() => '…',
            0 => '?',
            _ => chars.chars().nth(g.glyph as usize - 1).unwrap(),
        };
        glyphs.iter().map(letter).collect()
    });
    lines.collect()
}

fn ink(coverage: &Coverage) -> f32 {
    coverage.pixels.iter().map(|p| f32::from(*p) / 255.0).sum()
}

#[test]
fn reads_a_generated_font() {
    for (long_cmap, long_loca) in [(false, false), (true, true)] {
        let mut font = TestFont::blocks("", 0);
        (font.long_cmap, font.long_loca) = (long_cmap, long_loca);
        font.glyphs = vec![
            block('A', 600, square(0, 0, 500, 1000)),
            block('Ж', 900, square(100, -200, 300, 200)),
            TestGlyph {
                ch: Some('Й'),
                advance: 700,
                // The first one as it is, and at half its size 100 to the right.
                shape: Shape::Parts(vec![(1, 0, 0, None), (1, 100, -100, Some(8192))]),
            },
        ];
        font.kern = vec![('A', 'Ж', -120), ('Ж', 'A', 30)];
        if long_cmap {
            font.glyphs
                .push(block('😀', 1000, square(0, 0, 1000, 1000)));
        }
        let font = Font::parse(font.build()).unwrap();
        assert_eq!(font.glyph('Z'), None);
        let [a, zh, y] = ['A', 'Ж', 'Й'].map(|ch| font.glyph(ch).unwrap());
        assert_eq!([a, zh, y].map(|g| font.advance(g)), [600.0, 900.0, 700.0]);
        assert_eq!([font.kerning(a, zh), font.kerning(zh, a)], [-120.0, 30.0]);
        assert_eq!(font.kerning(a, a), 0.0);
        assert_eq!(font.vertical(zh), Some((-200.0, 200.0)));
        assert_eq!(font.glyph('😀').is_some(), long_cmap);
        let parts = font.outline(y).unwrap();
        assert_eq!(parts.ends, [4, 8]);
        assert_eq!((parts.points[6].x, parts.points[6].y), (350.0, 400.0));
        // Half a pixel per hundred units: 5 x 10 pixels that are full.
        let coverage = rasterize(&font.outline(a).unwrap(), 0.01, 0.0);
        assert_eq!((coverage.left, coverage.top), (0, -10));
        assert_eq!((coverage.width, coverage.height), (5, 10));
        assert!(coverage.pixels.iter().all(|p| *p == 255));
    }
}

#[test]
fn damaged_fonts_never_panic() {
    let mut font = TestFont::blocks("ABCабв ", 600);
    font.kern = vec![('A', 'B', -10)];
    font.glyphs.push(TestGlyph {
        ch: Some('Щ'),
        advance: 500,
        shape: Shape::Parts(vec![(1, 0, 0, None), (2, 10, 10, Some(8192))]),
    });
    let use_it = |bytes: Vec<u8>| {
        let Ok(font) = Font::parse(bytes) else { return };
        for ch in "ABCабвЩ ?я".chars() {
            let Some(glyph) = font.glyph(ch) else {
                continue;
            };
            let outline = font.outline(glyph).unwrap_or_default();
            let scale = 16.0 / font.units_per_em();
            assert!(rasterize(&outline, scale, 0.25).width <= 512);
            let _ = (
                font.advance(glyph),
                font.kerning(glyph, 1),
                font.vertical(glyph),
            );
        }
    };
    let mut dice = Dice(7);
    for long in [false, true] {
        (font.long_cmap, font.long_loca) = (long, long);
        let good = font.build();
        for len in 0..good.len() {
            use_it(good[..len].to_vec());
        }
        for _ in 0..10_000 {
            let mut bad = good.clone();
            for _ in 0..=dice.roll(4) {
                let at = dice.roll(bad.len());
                bad[at] = [0, 0xff, 0x7f, 0x80, dice.roll(256) as u8][dice.roll(5)];
            }
            use_it(bad);
        }
    }
}

#[test]
fn a_glyph_made_of_itself_is_an_error() {
    let mut font = TestFont::blocks("A", 600);
    // Doubles at every level, which would never end within a lifetime.
    font.glyphs.push(TestGlyph {
        ch: Some('B'),
        advance: 500,
        shape: Shape::Parts(vec![(2, 0, 0, None), (2, 0, 0, None)]),
    });
    let font = Font::parse(font.build()).unwrap();
    assert!(font.outline(2).unwrap_err().contains("glyph 2"));
}

#[test]
fn a_font_cannot_ask_for_too_much() {
    let part = |of: u16| (of, 0, 0, None);
    let shape = |ch: char, shape: Shape| TestGlyph {
        ch: Some(ch),
        advance: 500,
        shape,
    };
    // 63 parts are fine and 64 with the glyph itself are one too many, and so are nine levels.
    let mut font = TestFont::blocks("A", 600);
    for (ch, n) in [('B', 63), ('C', 64)] {
        font.glyphs.push(shape(ch, Shape::Parts(vec![part(1); n])));
    }
    let chain = 'D'..='L';
    for (i, ch) in chain.enumerate() {
        let below = if i == 0 { 1 } else { i as u16 + 3 };
        font.glyphs.push(shape(ch, Shape::Parts(vec![part(below)])));
    }
    // A contour of 20000 points in a few bytes: the flags say that nothing moves.
    let mut bytes = vec![0, 1, 0, 0, 0, 0, 0, 9, 0, 9];
    bytes.extend((20_000_u16 - 1).to_be_bytes());
    bytes.extend([0, 0]);
    bytes.extend([0x39, 0xff].repeat(80));
    font.glyphs.push(shape('Z', Shape::Raw(bytes)));
    let parsed = Font::parse(font.build()).unwrap();
    let fits = |ch: char| parsed.outline(parsed.glyph(ch).unwrap()).is_ok();
    let all = ['B', 'C', 'K', 'L', 'Z'].map(fits);
    assert_eq!(all, [true, false, true, false, false]);

    // Places outside of the file, and numbers that add up to more than there is.
    let mut bytes = font.build();
    let at = entry(&bytes, b"maxp") + 12;
    bytes[at] = 0x7f;
    let error = Font::parse(bytes).unwrap_err();
    assert!(error.contains("maxp is cut off"), "{error}");
    font.long_cmap = true;
    font.glyphs.truncate(1);
    let mut bytes = font.build();
    let group = table(&bytes, b"cmap") + 12 + 16;
    let wide = [0_u32, 0x10_ffff, u32::MAX].map(u32::to_be_bytes);
    bytes[group..group + 12].copy_from_slice(&wide.concat());
    assert_eq!(Font::parse(bytes).unwrap().glyph('A'), None);
}

#[test]
fn the_last_width_is_for_all_glyphs_after_it() {
    let mut font = TestFont::blocks("abc", 600);
    font.glyphs[0].advance = 300;
    let mut bytes = font.build();
    let at = table(&bytes, b"hhea") + 34;
    bytes[at..at + 2].copy_from_slice(&2_u16.to_be_bytes());
    let font = Font::parse(bytes).unwrap();
    assert_eq!([1, 2, 3].map(|g| font.advance(g)), [300.0; 3]);
}

#[test]
fn coverage_equals_area() {
    let mut dice = Dice(3);
    let area = |points: &[(i16, i16, bool)]| {
        let next = points.iter().cycle().skip(1);
        let doubled = points.iter().zip(next);
        let doubled = doubled.map(|(a, b)| a.0 as f32 * b.1 as f32 - b.0 as f32 * a.1 as f32);
        doubled.sum::<f32>().abs() * 0.5
    };
    for _ in 0..500 {
        let mut place = || dice.roll(1000) as i16;
        let triangle = vec![(place(), place(), true), (place(), place(), true)];
        let triangle = [triangle, vec![(place(), place(), true)]].concat();
        let font = TestFont {
            glyphs: vec![block('A', 600, triangle.clone())],
            ..TestFont::blocks("", 0)
        };
        let font = Font::parse(font.build()).unwrap();
        for (scale, shift) in [(0.05, 0.0), (0.12, 0.75)] {
            let found = ink(&rasterize(&font.outline(1).unwrap(), scale, shift));
            let wanted = area(&triangle) * scale * scale;
            // Every pixel is rounded to one of 256 steps.
            let error = (found - wanted).abs();
            assert!(
                error <= wanted * 0.005 + 0.4,
                "{triangle:?}: {found} {wanted}"
            );
        }
    }
    // Two thirds of the box around a control point is below a quadratic curve.
    let hill = vec![(0, 0, true), (500, 1000, false), (1000, 0, true)];
    let font = TestFont {
        glyphs: vec![block('A', 600, hill)],
        ..TestFont::blocks("", 0)
    };
    let font = Font::parse(font.build()).unwrap();
    let found = ink(&rasterize(&font.outline(1).unwrap(), 0.1, 0.0));
    assert!((found / (10_000.0 / 3.0) - 1.0).abs() < 0.005, "{found}");
    // Corners that only steer cut a sixth off a square.
    let round = square(0, 0, 1000, 1000)
        .into_iter()
        .map(|p| (p.0, p.1, false));
    let font = TestFont {
        glyphs: vec![
            block('A', 600, round.collect()),
            block('B', 600, square(0, 0, 500, 1000)),
        ],
        ..TestFont::blocks("", 0)
    };
    let font = Font::parse(font.build()).unwrap();
    let found = ink(&rasterize(&font.outline(1).unwrap(), 0.1, 0.0));
    assert!(
        (found / (10_000.0 * 5.0 / 6.0) - 1.0).abs() < 0.005,
        "{found}"
    );
    // Half a pixel to the right, the first and the last column are half full.
    let moved = rasterize(&font.outline(2).unwrap(), 0.01, 0.5);
    assert_eq!((moved.left, moved.width), (0, 6));
    assert_eq!(moved.pixels[..6], [128, 255, 255, 255, 255, 128]);
}

#[test]
fn wraps_like_v1() {
    // Every letter is 10 pixels wide.
    let chars = "abcdefgh ";
    let fonts = fonts(&TestFont::blocks(chars, 500));
    let set = |text: &str, width: f32| layout_text(&fonts, text, &style("a.ttf", 20.0, width));
    let layout = set("ab cd  ef\ngh", 50.0);
    assert_eq!(read(&layout, chars), ["abcd", "ef", "gh"]);
    assert_eq!(
        layout.lines.iter().map(|l| l.1).collect::<Vec<_>>(),
        [50.0, 20.0, 20.0]
    );
    // The first baseline is one size down, the others 1.2 sizes apart.
    let baselines: Vec<f32> = layout.glyphs.iter().map(|g| g.y).collect();
    assert_eq!(
        [baselines[0], baselines[4], baselines[6]],
        [20.0, 44.0, 68.0]
    );
    // What fits keeps its spaces.
    let layout = set("a  b", 40.0);
    assert_eq!(layout.lines, [(2, 40.0)]);
    assert_eq!(layout.glyphs[1].x, 30.0);
    // The top and bottom of the letters count, not the line.
    assert_eq!((layout.top, layout.bottom), (6.0, 20.0));
    let layout = set(&"a\n".repeat(40), 40.0);
    assert_eq!((layout.lines.len(), layout.cut), (MAX_LINES, true));
    assert_eq!(set("", 40.0).lines, [(0, 0.0)]);
    let tall = TextStyle {
        line_spacing: 1.5,
        max_lines: 40,
        ..style("a.ttf", 20.0, 40.0)
    };
    let layout = layout_text(&fonts, &"a\n".repeat(40), &tall);
    assert_eq!((layout.lines.len(), layout.glyphs[1].y), (MAX_LINES, 56.0));
    // The space counts too.
    assert_eq!(read(&set("ab cd", 45.0), chars), ["ab", "cd"]);
    let mut font = TestFont::blocks("ab", 500);
    font.kern = vec![('a', 'b', -100)];
    let mut fonts = Fonts::default();
    fonts.set("a.ttf", Font::parse(font.build()).unwrap());
    let layout = layout_text(&fonts, "aba", &style("a.ttf", 20.0, 90.0));
    let places: Vec<f32> = layout.glyphs.iter().map(|g| g.x).collect();
    assert_eq!(places, [0.0, 8.0, 18.0]);
}

#[test]
fn long_word_sticks_out() {
    let chars = "abcdefgh ";
    let fonts = fonts(&TestFont::blocks(chars, 500));
    let layout = layout_text(&fonts, "a bcdefgh a", &style("a.ttf", 20.0, 30.0));
    assert_eq!(read(&layout, chars), ["a", "bcdefgh", "a"]);
    assert_eq!((layout.width, layout.cut), (70.0, false));
}

#[test]
fn ellipsis_fits() {
    let chars = "abcdefgh… ";
    let fonts = fonts(&TestFont::blocks(chars, 500));
    let set = |text: &str, width: f32, max_lines: u32| {
        let style = TextStyle {
            max_lines,
            ..style("a.ttf", 20.0, width)
        };
        layout_text(&fonts, text, &style)
    };
    for (text, width, lines, wanted) in [
        ("ab cd ef", 50.0, 1, vec!["abc…"]),
        ("ab cd ef", 60.0, 1, vec!["abcd…"]),
        ("ab cd ef", 50.0, 2, vec!["abcd", "ef"]),
        ("ab cd ef gh a", 50.0, 2, vec!["abcd", "efg…"]),
        ("abcdefgh", 50.0, 1, vec!["abcd…"]),
        ("abcdefgh ab", 50.0, 2, vec!["abcd…", "ab"]),
        ("ab", 5.0, 1, vec!["…"]),
    ] {
        let layout = set(text, width, lines);
        assert_eq!(read(&layout, chars), wanted, "{text} in {width}");
        assert_eq!(layout.cut, wanted.concat().contains('…'));
        assert!(layout.width <= width.max(10.0));
    }
    // A font without the sign takes it from the next one.
    let mut fonts = fonts;
    fonts.set(
        "b.ttf",
        Font::parse(TestFont::blocks("ab ", 500).build()).unwrap(),
    );
    let style = TextStyle {
        max_lines: 1,
        ..style("b.ttf", 20.0, 40.0)
    };
    assert_eq!(
        read(&layout_text(&fonts, "ab ab ab", &style), "ab "),
        ["ab…"]
    );
}

#[test]
fn missing_letter_uses_the_fallback() {
    let mut fonts = fonts(&TestFont::blocks("ab", 500));
    fonts.set(
        "b.ttf",
        Font::parse(TestFont::blocks("bж", 250).build()).unwrap(),
    );
    let set = |font: &str, text: &str| {
        let layout = layout_text(&fonts, text, &style(font, 20.0, 900.0));
        let glyphs = layout.glyphs.iter().map(|g| (g.font, g.x));
        glyphs.collect::<Vec<_>>()
    };
    let list = set("a.ttf, b.ttf", "abжЯ");
    assert_eq!(list, [(1, 0.0), (1, 10.0), (2, 20.0), (0, 25.0)]);
    // The built-in font is asked even if nothing else is there.
    assert_eq!(set("gone.ttf", "Ё")[0].0, 0);
    assert_eq!(
        missing_letters(&fonts, "a.ttf", "aжЁ漢字 漢\n"),
        ['字', '漢']
    );
    let all: String = ('А'..='я')
        .chain("Ёё…«»№".chars())
        .chain(' '..='~')
        .collect();
    assert_eq!(missing_letters(&fonts, "", &all), []);
}

#[test]
fn full_atlas_recovers() {
    let font = Font::builtin();
    let mut atlas = GlyphAtlas::with_size(64, 128);
    let key = |size: usize| GlyphKey {
        font: 0,
        glyph: font.glyph('Ж').unwrap(),
        size: (8.0 + size as f32 * 0.25).to_bits(),
        sub: 0,
    };
    let fill = |atlas: &mut GlyphAtlas| {
        let fits = |i: &usize| atlas.slot(key(*i), &font).is_some();
        (0..).take_while(fits).count()
    };
    let small = fill(&mut atlas);
    assert!(small > 4);
    let before = atlas.revision();
    assert!(atlas.restart(false) && atlas.is_empty());
    assert_ne!(atlas.revision(), before);
    assert_eq!(fill(&mut atlas), small);
    assert!(atlas.restart(true));
    assert_eq!(atlas.size(), 128);
    assert!(fill(&mut atlas) > small);
    assert!(!atlas.restart(true));
    assert_eq!(atlas.take_dirty(), Some([0, 0, 128, 128]));
    assert_eq!(atlas.take_dirty(), None);

    // No two glyphs touch, or the picture of one would bleed into another.
    atlas.restart(false);
    let slots: Vec<GlyphSlot> = (0..).map_while(|i| atlas.slot(key(i), &font)).collect();
    for (i, a) in slots.iter().enumerate() {
        assert!(a.x + a.width < 128 && a.y + a.height < 128);
        for b in &slots[i + 1..] {
            let apart = a.x + a.width < b.x || b.x + b.width < a.x;
            assert!(apart || a.y + a.height < b.y || b.y + b.height < a.y);
        }
    }
}

/// Every line takes as many words as fit, measured as it is drawn: with the kerning around its
/// spaces, and to the last bit.
#[test]
fn a_line_that_just_fits_is_not_broken() {
    let mut font = TestFont::blocks("abcd ", 510);
    for (i, glyph) in font.glyphs.iter_mut().enumerate() {
        glyph.advance = 333 + 117 * i as u16;
    }
    font.kern = vec![
        ('a', ' ', -90),
        (' ', 'b', -170),
        ('b', ' ', 110),
        (' ', 'c', 60),
    ];
    let fonts = fonts(&font);
    let mut dice = Dice(3);
    let wide = |text: &str, size: f32| layout_text(&fonts, text, &style("a.ttf", size, 1e9)).width;
    for _ in 0..3000 {
        let size = 7.0 + dice.roll(400) as f32 * 0.137;
        let word = |dice: &mut Dice| -> String {
            (0..=dice.roll(4))
                .map(|_| ['a', 'b', 'c', 'd'][dice.roll(4)])
                .collect()
        };
        let words: Vec<String> = (0..=dice.roll(9)).map(|_| word(&mut dice)).collect();
        // The width of some of the words, so that they fit exactly.
        let from = dice.roll(words.len());
        let to = from + 1 + dice.roll(words.len() - from);
        let width = wide(&words[from..to].join(" "), size);
        let mut wanted: Vec<String> = Vec::new();
        for word in &words {
            match wanted.last_mut() {
                Some(line) if wide(&format!("{line} {word}"), size) <= width => {
                    *line = format!("{line} {word}");
                }
                _ => wanted.push(word.clone()),
            }
        }
        let fits = wanted.iter().all(|line| wide(line, size) <= width);
        for max_lines in [0, 16] {
            let style = TextStyle {
                max_lines,
                ..style("a.ttf", size, width)
            };
            let out = layout_text(&fonts, &words.join(" "), &style);
            assert_eq!(out.cut, max_lines > 0 && !fits, "{words:?} {width}");
            if !out.cut {
                let bare: Vec<String> = wanted.iter().map(|l| l.replace(' ', "")).collect();
                assert_eq!(read(&out, "abcd "), bare, "{words:?} {width}");
            }
        }
    }
}
