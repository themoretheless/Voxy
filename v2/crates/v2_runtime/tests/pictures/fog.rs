use crate::{Studio, assert_near, v};
use std::f32::consts::PI;
use v2_ecs::{Decal, Entity, FogVolume, MeshRenderer};
use v2_math::{Color, DVec3, Vec2, Vec3};

/// Takes light away and gives none.
fn smoke(size: Vec3, extinction: f32) -> FogVolume {
    FogVolume {
        size,
        extinction,
        albedo: 0.0,
        ..FogVolume::default()
    }
}

/// How much of a wall at `z` is left behind what `fill` puts there. The bytes of a picture are too
/// coarse for one shade to tell.
fn left_of_wall(z: f64, fill: impl FnOnce(&mut Studio)) -> f32 {
    left_at([0, 0], z, fill)
}

fn left_at([x, y]: [i32; 2], z: f64, fill: impl FnOnce(&mut Studio)) -> f32 {
    let mut studio = Studio::new();
    studio.sun(Vec3::Y, 3.0);
    let wall = studio.wall(z, 0.0);
    let shades = (0..12).map(|i| 0.3 + 0.03 * i as f32);
    let sum = |studio: &mut Studio| {
        let all = shades.clone().map(|c| {
            let look = studio.game.world.get_mut::<MeshRenderer>(wall).unwrap();
            look.base_color = Color::rgb(c, c + 0.01, c + 0.02);
            let light = studio.shoot().light(x, y);
            light.x + light.y + light.z
        });
        all.sum::<f32>()
    };
    let clear = sum(&mut studio);
    fill(&mut studio);
    sum(&mut studio) / clear
}

const BOX: Vec3 = Vec3::new(12.0, 6.0, 12.0);

#[test]
fn fog_dims_by_exp_of_the_path() {
    let left = left_of_wall(-20.0, |s| {
        s.put(v(0.0, 0.0, -10.0), smoke(BOX, 0.08));
    });
    assert_near(left, (-0.96f32).exp(), 0.01);
    // Beside the box nothing happens, nor along a side of it.
    for x in [6.5, 6.0, -6.0] {
        let left = left_of_wall(-20.0, |s| {
            s.put(v(x, 0.0, -10.0), smoke(BOX, 0.08));
        });
        assert_eq!(left, 1.0, "{x}");
    }
    let left = left_of_wall(-20.0, |s| {
        let fog = s.put(v(0.0, 0.0, -10.0), smoke(BOX, 0.08));
        s.hide(fog, true);
    });
    assert_eq!(left, 1.0);
}

#[test]
fn without_perspective_all_ways_through_fog_are_alike() {
    let fill = |s: &mut Studio, height: f32| {
        s.flat(height);
        s.put(v(0.0, 0.0, -10.0), smoke(BOX, 0.08));
    };
    for at in [[0, 0], [50, 50], [-90, -20]] {
        let left = left_at(at, -20.0, |s| fill(s, 10.0));
        assert_near(left, (-0.96f32).exp(), 0.01);
        // A wall in the middle of it.
        let left = left_at(at, -10.0, |s| fill(s, 10.0));
        assert_near(left, (-0.48f32).exp(), 0.015);
    }
    // The way to the edge of the picture bends with perspective.
    let bent = left_at([30, 15], -20.0, |s| fill(s, 0.0));
    assert!(bent < 0.96 * (-0.96f32).exp(), "{bent}");
}

#[test]
fn fog_ends_at_the_wall_in_front_of_it() {
    let left = left_of_wall(-10.0, |s| {
        s.put(v(0.0, 0.0, -10.0), smoke(BOX, 0.08));
    });
    assert_near(left, (-0.48f32).exp(), 0.01);
    let left = left_of_wall(-3.9, |s| {
        s.put(v(0.0, 0.0, -10.0), smoke(BOX, 0.08));
    });
    assert_eq!(left, 1.0);
}

#[test]
fn the_camera_may_stand_inside() {
    let left = left_of_wall(-20.0, |s| {
        s.put(v(1.0, 1.0, 2.0), smoke(BOX, 0.08));
    });
    assert_near(left, (-0.32f32).exp(), 0.01);
}

#[test]
fn a_turned_box_is_exact() {
    let size = Vec3::new(10.0, 6.0, 10.0);
    let left = left_of_wall(-30.0, |s| {
        let fog = s.put(v(0.0, 0.0, -12.0), smoke(size, 0.05));
        s.turn(fog, Vec3::Y, 45.0);
    });
    assert_near(left, (-0.5 * 2.0f32.sqrt()).exp(), 0.01);
    // Also when the turn swaps two sides that differ.
    let left = left_of_wall(-30.0, |s| {
        let fog = s.put(v(0.0, 0.0, -12.0), smoke(Vec3::new(2.0, 6.0, 16.0), 0.05));
        s.turn(fog, Vec3::Y, 90.0);
    });
    assert_near(left, (-0.1f32).exp(), 0.01);
    // Off the middle and only half of it, where a turn the other way is another path.
    let (center, half, turn) = (
        Vec3::new(3.0, 0.0, -14.0),
        Vec3::new(3.0, 3.0, 9.0),
        -25.0f32,
    );
    let is_inside = |z: f32| {
        let (sin, cos) = turn.to_radians().sin_cos();
        let (x, z) = (-center.x, z - center.z);
        (x * cos - z * sin).abs() < half.x && (x * sin + z * cos).abs() < half.z
    };
    let path = (0..14_000)
        .filter(|&i| is_inside(-0.001 * i as f32))
        .count() as f32
        * 0.001;
    assert!(path > 4.0, "{path}");
    let left = left_of_wall(-14.0, |s| {
        let fog = s.put(center.as_dvec3(), smoke(half * 2.0, 0.1));
        s.turn(fog, Vec3::Y, turn);
    });
    assert_near(left, (-0.1 * path).exp(), 0.01);
}

#[test]
fn few_samples_are_enough_where_nothing_throws_a_shadow() {
    let shot = |samples: u32| {
        let mut studio = Studio::new();
        // Lower than some of the rays: they come nearer to the side that the light comes in by.
        studio.sun(Vec3::new(0.25, 0.0, 1.0), 40.0);
        studio.wall(-60.0, 0.0);
        let fog = FogVolume {
            size: Vec3::new(20.0, 40.0, 60.0),
            extinction: 0.1,
            samples,
            ..FogVolume::default()
        };
        studio.put(v(0.0, 0.0, -10.0), fog);
        studio.shoot()
    };
    let (few, many) = (shot(6), shot(128));
    for x in [50, 60, 70, 80] {
        assert_near(few.light(x, 0).x, many.light(x, 0).x, 0.08);
    }
}

#[test]
fn fog_covers_all_of_the_picture_that_it_should() {
    // Around the camera, and with one corner behind it.
    let turned = [(v(0.0, 0.0, 0.0), 0.0), (v(4.0, 0.0, -6.0), 40.0)];
    for (at, degrees) in turned {
        let mut studio = Studio::new();
        studio.sun(Vec3::Y, 3.0);
        studio.wall(-20.0, 0.6);
        let clear = studio.shoot().middle();
        let fog = studio.put(at, smoke(Vec3::splat(16.0), 0.3));
        studio.turn(fog, Vec3::Y, degrees);
        let picture = studio.shoot();
        for [x, y] in [[0, 0], [99, 0], [60, 90], [60, -90], [99, 30]] {
            let light = picture.light(x, y).x;
            assert!(light < 0.5 * clear, "{light} of {clear} at {x} {y}");
        }
    }
}

#[test]
fn a_box_beside_the_camera_is_seen_up_to_the_edge() {
    let mut studio = Studio::new();
    studio.sun(Vec3::Y, 3.0);
    studio.wall(-40.0, 0.6);
    let clear = studio.shoot().middle();
    studio.put(v(6.0, 0.0, 0.0), smoke(Vec3::new(2.0, 4.0, 40.0), 0.3));
    let picture = studio.shoot();
    assert_eq!(picture.middle(), clear);
    // From 5 to 7 m to the side.
    let path = 2.0 * 1.0f32.hypot(100.5 / 80.0);
    assert_near(picture.light(80, 0).x, clear * (-0.3 * path).exp(), 0.03);
}

#[test]
fn fog_at_the_end_of_numbers_does_no_harm() {
    let mut studio = Studio::new();
    studio.sun(Vec3::Y, 3.0);
    studio.wall(-20.0, 0.6);
    let clear = studio.shoot();
    // Farther than the numbers of the graphics card go.
    for at in [
        v(1e39, 0.0, 0.0),
        v(0.0, 0.0, -1e39),
        v(1e300, -1e300, 1e300),
    ] {
        let fog = studio.put(at, smoke(BOX, 0.3));
        assert!(studio.shoot().rgba == clear.rgba, "{at:?}");
        studio.game.world.despawn(fog);
    }
    studio.put(DVec3::ZERO, smoke(Vec3::splat(1e30), 0.02));
    let left = studio.shoot().middle() / clear.middle();
    assert_near(left, (-0.4f32).exp(), 0.05);
}

#[test]
fn fog_does_not_end_at_a_decal() {
    let left = left_of_wall(-20.0, |s| {
        let clear = Decal {
            size: Vec2::new(4.0, 4.0),
            color: Color::rgba(1.0, 1.0, 1.0, 0.001),
            ..Decal::default()
        };
        s.put(v(0.0, 0.0, -3.0), clear);
        s.put(v(0.0, 0.0, -10.0), smoke(BOX, 0.08));
    });
    assert_near(left, (-0.96f32).exp(), 0.02);
}

#[test]
fn fog_does_not_depend_on_the_scale_of_the_object() {
    let scaled = |size: Vec3, scale: Vec3| {
        let mut studio = Studio::new();
        studio.sun(Vec3::new(0.5, 1.0, 0.2), 6.0);
        studio.wall(-20.0, 0.6);
        let fog = FogVolume {
            size,
            extinction: 0.1,
            ..FogVolume::default()
        };
        let e = studio.put(v(1.0, 0.0, -10.0), fog);
        studio.scale(e, scale);
        studio.shoot()
    };
    let plain = scaled(BOX, Vec3::ONE);
    assert!(plain.rgba == scaled(BOX * 0.5, Vec3::splat(2.0)).rgba);
    assert!(plain.rgba == scaled(BOX, Vec3::new(-1.0, 1.0, 1.0)).rgba);
    assert!(plain.rgba != scaled(BOX, Vec3::splat(0.9)).rgba);
}

/// Light of the sun that comes out of a box of fog before a black wall.
fn glow(toward_sun: Vec3, asymmetry: f32, samples: u32) -> f32 {
    let mut studio = Studio::new();
    studio.sun(toward_sun, 10.0);
    studio.wall(-30.0, 0.0);
    let fog = FogVolume {
        size: BOX,
        extinction: 0.08,
        albedo: 0.75,
        asymmetry,
        samples,
    };
    studio.put(v(0.0, 0.0, -10.0), fog);
    studio.shoot().middle()
}

fn phase(g: f32, cosine: f32) -> f32 {
    (1.0 - g * g) / (4.0 * PI * (1.0 + g * g - 2.0 * g * cosine).powf(1.5))
}

#[test]
fn forward_scattering_is_brighter_towards_the_sun() {
    let (behind, ahead) = (Vec3::Z, Vec3::NEG_Z);
    for g in [0.0, 0.15, 0.5] {
        // From behind the light takes the way of the eye twice, from ahead the whole box once.
        let from_behind = 7.5 * phase(g, -1.0) * (1.0 - (-1.92f32).exp()) / 2.0;
        let from_ahead = 7.5 * phase(g, 1.0) * 0.96 * (-0.96f32).exp();
        for samples in [1, 24] {
            assert_near(glow(behind, g, samples), from_behind, 0.03);
            assert_near(glow(ahead, g, samples), from_ahead, 0.02);
        }
    }
    assert!(glow(ahead, 0.5, 24) > 5.0 * glow(behind, 0.5, 24));
    assert!(glow(ahead, -0.5, 24) < glow(behind, -0.5, 24));
}

#[test]
fn fog_shows_shadows_and_needs_an_authored_light() {
    let mut studio = Studio::new();
    studio.wall(-20.0, 0.0);
    let fog = FogVolume {
        size: BOX,
        extinction: 0.08,
        ..FogVolume::default()
    };
    studio.put(v(0.0, 0.0, -10.0), fog);
    assert_eq!(studio.shoot().middle(), 0.0, "nobody put a sun there");
    let sun = studio.sun(Vec3::X, 40.0);
    let open = studio.shoot().middle();
    assert!(open > 0.3, "{open}");
    // A screen beside the fog that keeps the sun away from the rear half.
    let screen = studio.put(v(8.0, 0.0, -14.0), MeshRenderer::default());
    studio.scale(screen, Vec3::new(1.0, 8.0, 8.0));
    let half = studio.shoot().middle();
    // What is left is the front half.
    let share = (1.0 - (-0.48f32).exp()) / (1.0 - (-0.96f32).exp());
    assert_near(half, open * share, 0.04);
    studio.hide(sun, true);
    assert_eq!(studio.shoot().middle(), 0.0);
}

#[test]
fn boxes_lie_behind_each_other() {
    let through = |swap: bool| {
        let mut studio = Studio::new();
        studio.sun(Vec3::Y, 40.0);
        studio.wall(-30.0, 0.0);
        let bright = FogVolume {
            size: BOX,
            extinction: 0.08,
            ..FogVolume::default()
        };
        let add_bright = |s: &mut Studio| s.put(v(0.0, 0.0, -20.0), bright);
        let add_smoke = |s: &mut Studio| s.put(v(0.0, 0.0, -8.0), smoke(BOX, 0.08));
        let smoke: Entity = if swap {
            let smoke = add_smoke(&mut studio);
            add_bright(&mut studio);
            smoke
        } else {
            add_bright(&mut studio);
            add_smoke(&mut studio)
        };
        let both = studio.shoot().middle();
        studio.hide(smoke, true);
        both / studio.shoot().middle()
    };
    for swap in [false, true] {
        assert_near(through(swap), (-0.96f32).exp(), 0.03);
    }
    // The nearest 8 are drawn.
    let left = left_of_wall(-30.0, |s| {
        for i in 0..9 {
            let thin = Vec3::new(6.0, 6.0, 1.0);
            s.put(v(0.0, 0.0, -4.0 - 2.0 * i as f64), smoke(thin, 0.1));
        }
    });
    assert_near(left, (-0.8f32).exp(), 0.01);
}

#[test]
fn fog_lies_over_the_light_of_lamps_and_the_sky() {
    let mut studio = Studio::new();
    studio.sun(Vec3::Y, 3.0);
    let look = MeshRenderer {
        base_color: Color::rgb(0.0, 0.0, 0.0),
        emissive: Vec3::splat(2.0),
        ..MeshRenderer::default()
    };
    studio.put(v(0.0, 0.0, -20.0), look);
    let clear = studio.shoot().middle();
    studio.put(v(0.0, 0.0, -10.0), smoke(BOX, 0.08));
    let fogged = studio.shoot();
    assert_near(fogged.middle() / clear, (-0.96f32).exp(), 0.02);
    studio.game.world.despawn(studio.air);
    let sky = studio.shoot().light(20, 30).z;
    studio.put(DVec3::ZERO, smoke(Vec3::splat(10.0), 0.2));
    assert!(studio.shoot().light(20, 30).z < 0.4 * sky);
}
