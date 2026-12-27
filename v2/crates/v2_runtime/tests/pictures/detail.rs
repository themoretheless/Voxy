use crate::{SIZE, Studio, v};
use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};
use std::fmt::Write;
use v2_ecs::{Entity, FogVolume, MeshRenderer, PointLight};
use v2_math::{Color, DVec3, Quat, Vec3};
use v2_physics::{CollisionMesh, MeshCollider};

/// Ball of radius 1 out of `rings` times twice as many squares, with a seam like any wrapped
/// picture.
fn ball_file(rings: usize) -> String {
    let mut obj = String::new();
    let around = 2 * rings;
    for r in 0..=rings {
        for s in 0..=around {
            let (u, w) = (s as f32 / around as f32, r as f32 / rings as f32);
            let ((sin, cos), (y, x)) = ((u * TAU).sin_cos(), (w * PI).sin_cos());
            let y = if r == 0 || r == rings { 0.0 } else { y };
            let p = [y * cos, x, y * sin];
            writeln!(obj, "v {} {} {}\nvt {u} {w}", p[0], p[1], p[2]).unwrap();
            writeln!(obj, "vn {} {} {}", p[0], p[1], p[2]).unwrap();
        }
    }
    for r in 0..rings {
        for s in 0..around {
            let a = r * (around + 1) + s + 1;
            let b = a + around + 1;
            let mut face = |list: [usize; 3]| {
                let [a, b, c] = list.map(|i| format!("{i}/{i}/{i}"));
                writeln!(obj, "f {a} {b} {c}").unwrap();
            };
            if r > 0 {
                face([a, a + 1, b + 1]);
            }
            if r + 1 < rings {
                face([a, b + 1, b]);
            }
        }
    }
    obj
}

const RINGS: usize = 48;
const TRIANGLES: u32 = (RINGS * RINGS * 4 - RINGS * 4) as u32;

fn studio() -> Studio {
    let file = ball_file(RINGS).into_bytes();
    let mut studio = Studio::with_files(BTreeMap::from([("ball.obj".to_string(), file)]));
    studio.sun(Vec3::new(0.3, 0.8, 0.5), 3.0);
    studio
}

fn ball() -> MeshRenderer {
    MeshRenderer {
        mesh: "ball.obj".into(),
        ..MeshRenderer::default()
    }
}

fn triangles(studio: &mut Studio, ball: Entity, distance: f64) -> u32 {
    studio.place(ball).position = v(0.0, 0.0, -distance);
    studio.shoot().stats.triangles
}

#[test]
fn lod_keeps_its_level_inside_the_dead_band() {
    let mut studio = studio();
    let ball = studio.put(DVec3::ZERO, ball());
    assert_eq!(triangles(&mut studio, ball, 1.3), TRIANGLES);
    // On the way out and back again: fewer and fewer, then more and more.
    let way: Vec<f64> = (0..400).map(|i| 1.3 * 1.012f64.powi(i)).collect();
    let mut along = |way: &mut dyn Iterator<Item = &f64>| {
        let counts = way.map(|&d| triangles(&mut studio, ball, d));
        counts.collect::<Vec<_>>()
    };
    let (out, mut back) = (along(&mut way.iter()), along(&mut way.iter().rev()));
    back.reverse();
    assert!(out.is_sorted_by(|a, b| a >= b), "{out:?}");
    assert!(back.is_sorted_by(|a, b| a >= b), "{back:?}");
    let mut levels = out.clone();
    levels.dedup();
    assert!(levels.len() >= 4, "{levels:?}");
    assert!(levels[levels.len() - 1] * 4 < TRIANGLES);
    // Each change comes later on the way out than on the way back, by 1.15 / 0.85 in the
    // distance of its front.
    let mut changes = 0;
    for pair in levels.windows(2) {
        let at = |list: &[u32]| list.iter().position(|&n| n < pair[0]);
        // Very near, the steps of the way are too long to tell.
        if let (Some(out), Some(back)) = (at(&out), at(&back))
            && way[back] > 4.0
        {
            let ratio = (way[out] - 1.0) / (way[back] - 1.0);
            assert!((1.30..1.41).contains(&ratio), "{ratio} at {pair:?}");
            changes += 1;
        }
    }
    assert!(changes >= 2);
    // Trembling at one place changes nothing.
    let at = out.iter().position(|&n| n < TRIANGLES).unwrap();
    let mut seen = Vec::new();
    for i in 0..20 {
        let distance = way[at] * if i % 2 == 0 { 0.97 } else { 1.03 };
        seen.push(triangles(&mut studio, ball, distance));
    }
    seen.dedup();
    assert!(seen.len() <= 2, "{seen:?}");
}

#[test]
fn without_perspective_distance_does_not_matter() {
    let mut studio = studio();
    let ball = studio.put(DVec3::ZERO, ball());
    let mut last = TRIANGLES + 1;
    for height in [2.5, 25.0, 250.0] {
        studio.flat(height);
        let counts = [1.5, 20.0, 90.0].map(|d| triangles(&mut studio, ball, d));
        assert!(counts.iter().all(|c| *c == counts[0]), "{counts:?}");
        assert!(counts[0] < last && counts[0] > 0, "{height}: {counts:?}");
        last = counts[0];
    }
}

#[test]
fn a_mesh_through_the_near_plane_is_full() {
    let mut studio = studio();
    let ball = studio.put(DVec3::ZERO, ball());
    // So small that a pixel is larger than most of it.
    studio.scale(ball, Vec3::splat(0.2));
    assert!(triangles(&mut studio, ball, 20.0) < TRIANGLES / 4);
    assert_eq!(triangles(&mut studio, ball, 0.2), TRIANGLES);
    studio.scale(ball, Vec3::new(1.0, 1.0, 60.0));
    assert_eq!(triangles(&mut studio, ball, 59.0), TRIANGLES);
}

#[test]
fn another_mesh_starts_with_its_own_levels() {
    let mut studio = studio();
    let rough = ball_file(16).into_bytes();
    let files = BTreeMap::from([
        ("ball.obj".to_string(), ball_file(RINGS).into_bytes()),
        ("rough.obj".to_string(), rough),
    ]);
    studio
        .ctx
        .set_asset_source(Box::new(std::rc::Rc::new(files)));
    let ball = studio.put(DVec3::ZERO, ball());
    let far = triangles(&mut studio, ball, 300.0);
    assert!(far * 5 < TRIANGLES, "{far}");
    // It has fewer levels than the ball that was the same object a picture ago.
    let look = studio.game.world.get_mut::<MeshRenderer>(ball).unwrap();
    look.mesh = "rough.obj".into();
    let rough = triangles(&mut studio, ball, 300.0);
    assert!(rough > 0 && rough < 960, "{rough}");
    assert_eq!(triangles(&mut studio, ball, 1.3), 960);
}

#[test]
fn a_picture_with_holes_keeps_the_mesh_whole() {
    let file = ball_file(RINGS).into_bytes();
    let pixels = [[255, 0, 0, 255], [0, 0, 0, 0]].concat().repeat(8);
    let png = v2_render::encode_png_rgba(4, 4, &pixels).unwrap();
    let files = [("ball.obj".to_string(), file), ("holes.png".into(), png)];
    let mut studio = Studio::with_files(BTreeMap::from(files));
    let ball = studio.put(DVec3::ZERO, ball());
    assert!(triangles(&mut studio, ball, 100.0) < TRIANGLES);
    let look = studio.game.world.get_mut::<MeshRenderer>(ball).unwrap();
    look.texture = "holes.png".into();
    assert_eq!(triangles(&mut studio, ball, 100.0), TRIANGLES);
}

#[test]
fn lod_changes_the_picture_by_little() {
    let mut studio = studio();
    let ball = studio.put(DVec3::ZERO, ball());
    let mut fewest = TRIANGLES;
    for distance in [6.0, 9.0, 14.0, 22.0, 40.0] {
        studio.game.renderer.options.lod = true;
        fewest = fewest.min(triangles(&mut studio, ball, distance));
        let coarse = studio.shoot();
        studio.game.renderer.options.lod = false;
        let fine = studio.shoot();
        assert_eq!(fine.stats.triangles, TRIANGLES);
        let half = SIZE as i32 / 2;
        let edge = |p: &crate::Picture, y: i32| {
            let is_ball = |&x: &i32| p.bytes(x, y) != [0, 0, 0, 255];
            (
                (-half..=half).find(is_ball),
                (-half..=half).rev().find(is_ball),
            )
        };
        for y in -half..=half {
            match (edge(&coarse, y), edge(&fine, y)) {
                ((Some(a), Some(b)), (Some(c), Some(d))) => {
                    assert!((a - c).abs() <= 2 && (b - d).abs() <= 2, "row {y}");
                }
                ((None, _), (None, _)) => {}
                ((Some(a), Some(b)), _) | (_, (Some(a), Some(b))) => {
                    assert!(b - a <= 8, "row {y} at {distance} m");
                }
                _ => unreachable!(),
            }
        }
        // It is lit the same.
        let off = (coarse.light(0, 0).x - fine.light(0, 0).x).abs();
        assert!(off < 0.03 * fine.light(0, 0).x, "{off} at {distance} m");
    }
    assert!(fewest * 3 < TRIANGLES);
}

#[test]
fn the_collider_keeps_all_triangles() {
    let mut studio = studio();
    let ball = studio.put(v(0.0, 0.0, -300.0), ball());
    studio.game.world.insert(ball, MeshCollider::default());
    assert!(studio.shoot().stats.triangles < TRIANGLES / 4);
    studio.steps(1);
    let solid = studio.game.world.get::<CollisionMesh>(ball).unwrap();
    assert_eq!(solid.0.triangle_count(), TRIANGLES as usize);
}

#[test]
fn nothing_visible_is_culled() {
    let mut studio = studio();
    let mut seed = 7u32;
    let mut random = |min: f64, max: f64| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        min + (max - min) * (seed >> 8) as f64 / (1 << 24) as f64
    };
    let place = |random: &mut dyn FnMut(f64, f64) -> f64, reach: f64| {
        v(
            random(-reach, reach),
            random(-4.0, 8.0),
            random(-reach, reach),
        )
    };
    let turn = |random: &mut dyn FnMut(f64, f64) -> f64| {
        let mut angle = || random(-3.1, 3.1) as f32;
        Quat::from_euler_yxz(angle(), angle() * 0.5, angle())
    };
    for i in 0..120 {
        let mesh = ["cube", "sphere", "pyramid", "ball.obj"][i % 4];
        let color = [0.2, 0.5, 0.9].map(|_| random(0.1, 0.9) as f32);
        let look = MeshRenderer {
            mesh: mesh.into(),
            base_color: Color::rgb(color[0], color[1], color[2]),
            cast_shadows: i % 5 != 0,
            ..MeshRenderer::default()
        };
        let e = studio.put(place(&mut random, 30.0), look);
        let mut size = || random(0.2, 5.0) as f32;
        let scale = Vec3::new(size(), size(), size() * if i % 7 == 0 { -1.0 } else { 1.0 });
        studio.scale(e, scale);
        studio.place(e).rotation = turn(&mut random);
    }
    for _ in 0..12 {
        let light = PointLight {
            intensity: 8.0,
            range: random(2.0, 12.0) as f32,
            ..PointLight::default()
        };
        studio.put(place(&mut random, 30.0), light);
    }
    let fog = FogVolume {
        size: Vec3::splat(9.0),
        extinction: 0.1,
        ..FogVolume::default()
    };
    studio.put(v(5.0, 2.0, 5.0), fog);
    let mut culled = 0;
    for shot in 0..40 {
        let camera = studio.camera;
        studio.place(camera).position = place(&mut random, 25.0);
        studio.place(camera).rotation = turn(&mut random);
        studio.game.renderer.options.cull = true;
        let picture = studio.shoot();
        studio.game.renderer.options.cull = false;
        let whole = studio.shoot();
        assert!(picture.rgba == whole.rgba, "picture {shot} differs");
        assert_eq!(whole.stats.culled, 0);
        culled += picture.stats.culled;
    }
    assert!(culled > 40 * 40, "{culled}");
}
