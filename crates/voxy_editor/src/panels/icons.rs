//! Small monochrome symbols rasterised once into the regular label atlas.
//! Each 16 pt symbol occupies one sprite at any window scale.
use glam::Vec2;
use voxy_text::{GlyphAtlas, GlyphBitmap, TextError};

pub(super) const PLAY: &str = "\u{e000}";
pub(super) const SAVE: &str = "\u{e001}";
pub(super) const CUBE: &str = "\u{e002}";
pub(super) const SCENE: &str = "\u{e003}";
pub(super) const SEARCH: &str = "\u{e004}";
pub(super) const LAUNCH: &str = "\u{e005}";
pub(super) const SLIDERS: &str = "\u{e006}";
pub(super) const CAMERA: &str = "\u{e007}";
pub(super) const OBJECT: &str = "\u{e008}";
pub(super) const UNDO: &str = "\u{e009}";
pub(super) const REDO: &str = "\u{e00a}";
pub(super) const CHECK: &str = "\u{e00b}";
pub(super) const LIGHT: &str = "\u{e00c}";

type Line = [f32; 4];

fn coverage(point: Vec2, symbol: &str, paths: &[Line]) -> u8 {
    let distance = paths
        .iter()
        .map(|&[x, y, u, v]| {
            let d = Vec2::new(u - x, v - y);
            let p = point - Vec2::new(x, y);
            let t = (p.dot(d) / d.length_squared()).clamp(0., 1.);
            (p - d * t).length()
        })
        .fold(f32::INFINITY, f32::min);
    let point_in_circle = |x, y, radius: f32| (point.distance(Vec2::new(x, y)) - radius).abs();
    let distance = match symbol {
        PLAY => (3.5 - point.x).max(((point.y - 8.).abs() - (14. - point.x) * 0.6) * 0.86) + 0.75,
        SEARCH => distance.min(point_in_circle(6.5, 6.5, 4.6)),
        LIGHT => distance.min(point_in_circle(8., 8., 3.2)),
        _ => distance,
    };
    ((1. - distance) * 2.).clamp(0., 1.).mul_add(255., 0.5) as u8
}

const SYMBOLS: &[(&str, &[Line])] = &[
    (PLAY, &[]),
    (
        SAVE,
        &[
            [2., 2., 11., 2.],
            [11., 2., 14., 5.],
            [14., 5., 14., 14.],
            [14., 14., 2., 14.],
            [2., 14., 2., 2.],
            [5., 14., 5., 9.],
            [5., 9., 11., 9.],
            [11., 9., 11., 14.],
            [5., 2., 5., 5.5],
            [5., 5.5, 10., 5.5],
            [10., 5.5, 10., 2.],
        ],
    ),
    (
        CUBE,
        &[
            [8., 1., 14., 4.5],
            [14., 4.5, 14., 11.5],
            [14., 11.5, 8., 15.],
            [8., 15., 2., 11.5],
            [2., 11.5, 2., 4.5],
            [2., 4.5, 8., 1.],
            [2., 4.5, 8., 8.],
            [8., 8., 14., 4.5],
            [8., 8., 8., 15.],
        ],
    ),
    (
        SCENE,
        &[
            [1., 5., 8., 1.5],
            [8., 1.5, 15., 5.],
            [15., 5., 8., 8.5],
            [8., 8.5, 1., 5.],
            [1., 8., 8., 11.5],
            [8., 11.5, 15., 8.],
            [1., 11., 8., 14.5],
            [8., 14.5, 15., 11.],
        ],
    ),
    (SEARCH, &[[10., 10., 14.5, 14.5]]),
    (
        LAUNCH,
        &[
            [7., 2., 14., 2.],
            [14., 2., 14., 9.],
            [14., 2., 6., 10.],
            [3.5, 4., 2., 4.],
            [2., 4., 2., 14.],
            [2., 14., 12., 14.],
            [12., 14., 12., 12.5],
        ],
    ),
    (
        SLIDERS,
        &[
            [1.5, 3., 14.5, 3.],
            [1.5, 8., 14.5, 8.],
            [1.5, 13., 14.5, 13.],
            [6., 1., 6., 5.],
            [11., 6., 11., 10.],
            [5., 11., 5., 15.],
        ],
    ),
    (
        CAMERA,
        &[
            [1., 4., 10., 4.],
            [10., 4., 10., 12.],
            [10., 12., 1., 12.],
            [1., 12., 1., 4.],
            [10., 7., 15., 4.],
            [15., 4., 15., 12.],
            [15., 12., 10., 9.],
        ],
    ),
    (
        OBJECT,
        &[
            [3., 3., 13., 3.],
            [13., 3., 13., 13.],
            [13., 13., 3., 13.],
            [3., 13., 3., 3.],
        ],
    ),
    (
        UNDO,
        &[
            [5.5, 2., 2., 5.5],
            [2., 5.5, 5.5, 9.],
            [2., 5.5, 11., 5.5],
            [11., 5.5, 14., 8.],
            [14., 8., 14., 11.5],
            [14., 11.5, 11., 14.],
            [11., 14., 7., 14.],
        ],
    ),
    (
        REDO,
        &[
            [10.5, 2., 14., 5.5],
            [14., 5.5, 10.5, 9.],
            [14., 5.5, 5., 5.5],
            [5., 5.5, 2., 8.],
            [2., 8., 2., 11.5],
            [2., 11.5, 5., 14.],
            [5., 14., 9., 14.],
        ],
    ),
    (CHECK, &[[2., 8., 6.5, 12.5], [6.5, 12.5, 14., 3.5]]),
    (
        LIGHT,
        &[
            [8., 1., 8., 2.5],
            [8., 13.5, 8., 15.],
            [1., 8., 2.5, 8.],
            [13.5, 8., 15., 8.],
            [3., 3., 4., 4.],
            [12., 12., 13., 13.],
            [3., 13., 4., 12.],
            [12., 4., 13., 3.],
        ],
    ),
];

pub(super) fn insert(
    atlas: &mut GlyphAtlas,
    glyphs: &mut super::typography::Glyphs,
) -> Result<(), TextError> {
    for &(symbol, paths) in SYMBOLS {
        let alpha = (0..1024)
            .map(|i| {
                let point = (Vec2::new((i % 32) as f32, (i / 32) as f32) + Vec2::splat(0.5)) * 0.5;
                coverage(point, symbol, paths)
            })
            .collect();
        let bitmap = GlyphBitmap {
            width: 32,
            height: 32,
            bearing: [0, -6],
            advance: 32.,
            alpha,
        };
        let region = atlas.insert(&bitmap)?;
        glyphs.insert(symbol.chars().next().unwrap(), (bitmap, region));
    }
    Ok(())
}
