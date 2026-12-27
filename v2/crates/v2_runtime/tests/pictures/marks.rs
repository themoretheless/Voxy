use crate::{DT, Studio, assert_near, before_tonemap, v};
use std::collections::BTreeMap;
use v2_ecs::{Decal, Entity, TransformComponent, TriggerDecal};
use v2_math::{Color, DVec3, Quat, Vec2, Vec3};
use v2_physics::{BoxCollider, RigidBody, Trigger};
use v2_render::encode_png_rgba;

fn plain(shade: f32) -> Decal {
    Decal {
        size: Vec2::new(2.0, 2.0),
        color: Color::rgb(shade, shade, shade),
        ..Decal::default()
    }
}

fn studio() -> Studio {
    let mut studio = Studio::new();
    studio.sun(Vec3::Y, 3.0);
    studio.wall(-5.0, 0.0);
    studio
}

#[test]
fn a_decal_fades_and_disappears() {
    let mut studio = studio();
    let whole = before_tonemap(0.8);
    let mark = Decal {
        lifetime: 1.0,
        ..plain(0.8)
    };
    let e = studio.put(v(0.0, 0.0, -4.99), mark.clone());
    assert_near(studio.shoot().middle(), whole, 0.02);
    studio.steps(30);
    assert_near(studio.shoot().middle(), whole * 0.5, 0.02);
    // The game may take all of it away for a while, and time stands still for it.
    studio.hide(e, true);
    studio.steps(20);
    assert_eq!(studio.shoot().stats.decals, 0);
    studio.hide(e, false);
    assert_near(studio.shoot().middle(), whole * 0.5, 0.02);
    studio.steps(31);
    let gone = studio.shoot();
    assert_eq!((gone.middle(), gone.stats.decals), (0.0, 0));
    assert!(studio.game.world.is_alive(e), "the object stays");
    // Without fading it is there as it was up to the end.
    let steady = Decal {
        fade: false,
        ..mark
    };
    studio.game.world.insert(e, steady);
    studio.steps(50);
    assert_near(studio.shoot().middle(), whole, 0.02);
    studio.steps(12);
    assert_eq!(studio.shoot().middle(), 0.0);
}

#[test]
fn a_changed_decal_starts_again() {
    let mut studio = studio();
    let mark = Decal {
        lifetime: 0.5,
        ..plain(0.8)
    };
    let e = studio.put(v(0.0, 0.0, -4.9), mark);
    studio.steps(40);
    assert_eq!(studio.shoot().stats.decals, 0);
    let decal = |studio: &Studio| studio.game.world.get::<Decal>(e).unwrap().clone();
    assert!(decal(&studio).age >= 0.5);
    let changes: [&dyn Fn(&mut Decal); 5] = [
        &|d| d.color = Color::rgb(0.5, 0.0, 0.0),
        &|d| d.size.x = 3.0,
        &|d| d.texture = "none.png".into(),
        &|d| d.fade = false,
        &|d| d.lifetime = 0.4,
    ];
    for change in changes {
        change(studio.game.world.get_mut::<Decal>(e).unwrap());
        studio.steps(1);
        assert_eq!(decal(&studio).age, 0.0);
        assert_eq!(studio.shoot().stats.decals, 1);
        studio.steps(3);
        assert_near(decal(&studio).age, 3.0 * DT, 0.001);
        studio.steps(40);
        assert_eq!(studio.shoot().stats.decals, 0);
    }
    // One that is there forever has no age.
    studio.game.world.get_mut::<Decal>(e).unwrap().lifetime = 0.0;
    studio.steps(100);
    assert_eq!(decal(&studio).age, 0.0);
    assert_eq!(studio.shoot().stats.decals, 1);
}

#[test]
fn a_decal_lies_a_little_above_its_plane() {
    let mut studio = studio();
    // A millimetre in front, stretched to one metre: before the wall instead of in it.
    let e = studio.put(v(0.0, 0.0, -5.5), plain(0.8));
    assert_eq!(studio.shoot().middle(), 0.0);
    studio.scale(e, Vec3::new(1.0, 1.0, 1000.0));
    assert_near(studio.shoot().middle(), before_tonemap(0.8), 0.02);
}

#[test]
fn a_far_decal_is_under_a_near_one() {
    for swap in [false, true] {
        let mut studio = studio();
        let near = Decal {
            color: Color::rgba(0.8, 0.0, 0.0, 0.5),
            ..plain(1.0)
        };
        let far = Decal {
            color: Color::rgb(0.0, 0.8, 0.0),
            ..plain(1.0)
        };
        let mut marks = [(v(0.0, 0.0, -4.0), near), (v(0.0, 0.0, -4.5), far)];
        if swap {
            marks.reverse();
        }
        for (at, mark) in marks {
            studio.put(at, mark);
        }
        let light = studio.shoot().light(0, 0);
        let half = before_tonemap(0.8) * 0.5;
        assert_near(light.x, half, 0.02);
        assert_near(light.y, half, 0.02);
        // What stands in front hides both, and they hide nothing behind it.
        studio.wall(-3.0, 0.3);
        let hidden = studio.shoot().light(0, 0);
        assert_near(hidden.y, before_tonemap(0.3), 0.02);
    }
}

#[test]
fn clear_parts_of_a_decal_texture_show_the_wall() {
    // Red, green, blue and nothing, from the upper left on.
    let colors = [
        [255, 0, 0, 255],
        [0, 255, 0, 255],
        [0, 0, 255, 255],
        [255, 255, 255, 0],
    ];
    let pixel = |i: usize| colors[i / 32 / 16 * 2 + i % 32 / 16];
    let pixels: Vec<u8> = (0..32 * 32).flat_map(pixel).collect();
    let png = encode_png_rgba(32, 32, &pixels).unwrap();
    let files = BTreeMap::from([("four.png".to_string(), png)]);
    let mut studio = Studio::with_files(files);
    studio.wall(-5.0, 0.4);
    let mark = Decal {
        texture: "four.png".into(),
        ..plain(1.0)
    };
    let e = studio.put(v(0.0, 0.0, -4.0), mark);
    let picture = studio.shoot();
    let parts = |p: &crate::Picture| {
        let at = [[-12, 12], [12, 12], [-12, -12], [12, -12]];
        at.map(|[x, y]| p.light(x, y).to_array().map(|c| c > 1.0))
    };
    let all = [
        [true, false, false],
        [false, true, false],
        [false, false, true],
        [false; 3],
    ];
    assert_eq!(parts(&picture), all);
    assert_near(picture.light(12, -12).x, before_tonemap(0.4), 0.02);
    // From behind it is mirrored, not gone.
    studio.turn(e, Vec3::Y, 180.0);
    let [a, b, c, d] = all;
    assert_eq!(parts(&studio.shoot()), [b, a, d, c]);
    // A missing file shows as white.
    studio.game.world.get_mut::<Decal>(e).unwrap().texture = "none.png".into();
    assert_eq!(parts(&studio.shoot()), [[true; 3]; 4]);
    assert!(studio.ctx.asset_error().unwrap().contains("none.png"));
}

/// A zone in front of the black wall that leaves a mark there.
fn zone(studio: &mut Studio, x: f64, mark: TriggerDecal) -> Entity {
    let e = studio.put(v(x, 0.0, -4.5), Trigger::default());
    let collider = BoxCollider {
        half_extents: Vec3::splat(0.4),
        is_static: true,
    };
    studio.game.world.insert(e, collider);
    studio.game.world.insert(e, mark);
    e
}

fn visitor(studio: &mut Studio) -> Entity {
    let e = studio.put(v(0.0, 50.0, 0.0), BoxCollider::default());
    let body = RigidBody {
        gravity_scale: 0.0,
        ..RigidBody::default()
    };
    studio
        .game
        .world
        .get_mut::<BoxCollider>(e)
        .unwrap()
        .is_static = false;
    studio.game.world.insert(e, body);
    studio.scale(e, Vec3::splat(0.2));
    e
}

fn go(studio: &mut Studio, who: Entity, to: DVec3) {
    studio.place(who).position = to;
    studio.steps(1);
}

fn marks(studio: &Studio) -> usize {
    studio.game.world.iter::<Decal>().count()
}

const AWAY: DVec3 = DVec3::new(0.0, 50.0, 0.0);

fn template(despawn_on_exit: bool, lifetime: f32) -> TriggerDecal {
    TriggerDecal {
        color: Color::rgb(0.8, 0.8, 0.8),
        lifetime,
        despawn_on_exit,
        ..TriggerDecal::default()
    }
}

#[test]
fn a_zone_leaves_a_mark_and_takes_it_back() {
    let mut studio = studio();
    let e = zone(&mut studio, 0.0, template(true, 0.0));
    let turn = Quat::from_axis_angle(Vec3::Z, 0.5);
    (studio.place(e).rotation, studio.place(e).scale) = (turn, Vec3::new(2.0, 1.0, 1.0));
    let who = visitor(&mut studio);
    studio.steps(2);
    assert_eq!((marks(&studio), studio.shoot().middle()), (0, 0.0));
    go(&mut studio, who, v(0.0, 0.0, -4.5));
    studio.steps(20);
    let world = &studio.game.world;
    let mark = world.iter::<Decal>().next().unwrap().0;
    assert_eq!(marks(&studio), 1, "one for coming in, not one per step");
    let place = |e| *world.get::<TransformComponent>(e).unwrap();
    assert_eq!(place(mark), place(e));
    assert_near(studio.shoot().middle(), before_tonemap(0.8), 0.02);
    // Another one may stay inside, the first who leaves takes all with him.
    let other = visitor(&mut studio);
    go(&mut studio, other, v(0.3, 0.0, -4.5));
    assert_eq!(marks(&studio), 2);
    go(&mut studio, who, AWAY);
    assert_eq!((marks(&studio), studio.shoot().middle()), (0, 0.0));
}

#[test]
fn leaving_removes_only_the_marks_of_that_zone() {
    let mut studio = studio();
    zone(&mut studio, -1.0, template(true, 0.0));
    zone(&mut studio, 1.0, template(true, 0.0));
    zone(&mut studio, 3.0, template(false, 0.0));
    let own = studio.put(v(-1.0, 0.0, -4.5), plain(0.2));
    let guests = [-1.0, 1.0, 3.0].map(|x| {
        let who = visitor(&mut studio);
        go(&mut studio, who, v(x, 0.0, -4.5));
        who
    });
    assert_eq!(marks(&studio), 4);
    let left = |studio: &Studio| {
        let world = &studio.game.world;
        let places = world.iter::<Decal>().map(|(e, _)| {
            let tr = world.get::<TransformComponent>(e).unwrap();
            tr.position.x as i32
        });
        let mut places: Vec<_> = places.collect();
        places.sort_unstable();
        places
    };
    go(&mut studio, guests[0], AWAY);
    assert_eq!(left(&studio), [-1, 1, 3]);
    assert!(studio.game.world.is_alive(own));
    go(&mut studio, guests[2], AWAY);
    go(&mut studio, guests[1], AWAY);
    assert_eq!(left(&studio), [-1, 3], "one does not take marks back");
}

#[test]
fn old_marks_of_zones_are_cleared_away() {
    let mut studio = studio();
    let short = zone(&mut studio, 0.0, template(false, 0.3));
    let who = visitor(&mut studio);
    for _ in 0..5 {
        go(&mut studio, who, v(0.0, 0.0, -4.5));
        go(&mut studio, who, AWAY);
    }
    assert_eq!(marks(&studio), 5);
    studio.steps(20);
    assert_eq!(marks(&studio), 0);
    // One that is switched off takes its marks back, as if all had left, and leaves none.
    studio.game.world.insert(short, template(true, 0.0));
    go(&mut studio, who, v(0.0, 0.0, -4.5));
    assert_eq!(marks(&studio), 1);
    studio.hide(short, true);
    studio.steps(1);
    assert_eq!(marks(&studio), 0);
    studio.game.world.insert(short, template(false, 0.3));
    go(&mut studio, who, AWAY);
    studio.hide(short, true);
    go(&mut studio, who, v(0.0, 0.0, -4.5));
    assert_eq!(marks(&studio), 0);
    studio.hide(short, false);
    // And never more than 1024 in all, the first ones go.
    studio.game.world.insert(short, template(false, 0.0));
    for i in 0..1030 {
        studio.place(short).scale.z = 1.0 + i as f32 * 1e-3;
        go(&mut studio, who, AWAY);
        go(&mut studio, who, v(0.0, 0.0, -4.5));
    }
    let world = &studio.game.world;
    let scale = |(e, _)| world.get::<TransformComponent>(e).unwrap().scale.z;
    let oldest = world.iter::<Decal>().map(scale).fold(f32::MAX, f32::min);
    assert_eq!(marks(&studio), 1024);
    assert!(oldest > 1.004, "{oldest}");
}
