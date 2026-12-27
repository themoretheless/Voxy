use crate::{SIZE, Studio, assert_near, v};
use v2_ecs::{Atmosphere, DirectionalLight, Entity, MeshRenderer, PointLight, SpotLight};
use v2_math::{Color, DVec3, IVec3, Vec3};
use v2_world::BlockId;

fn point(intensity: f32, range: f32) -> PointLight {
    PointLight {
        intensity,
        range,
        ..PointLight::default()
    }
}

#[test]
fn a_point_light_falls_off_with_the_square_and_ends_at_its_range() {
    let mut studio = Studio::new();
    studio.night();
    studio.dull_wall(-5.0);
    assert_eq!(studio.shoot().bytes(0, 0), [0, 0, 0, 255]);
    let light = studio.put(DVec3::ZERO, point(4.0, 1000.0));
    // Straight on the rough wall: the diffuse part and a little shine.
    let share = 0.96 * 0.5 / std::f32::consts::PI + 0.04 / (4.0 * std::f32::consts::PI);
    for distance in [1.0, 2.0, 4.0f32] {
        studio.place(light).position = v(0.0, 0.0, distance as f64 - 5.0);
        let wanted = 4.0 * share / (distance * distance);
        assert_near(studio.shoot().middle(), wanted, 0.03);
    }
    // The range takes the rest away softly, down to nothing.
    let mut with_range = |range: f32| {
        studio.game.world.insert(light, point(40.0, range));
        studio.shoot().middle()
    };
    let wanted = 40.0 * share / 16.0;
    assert_near(with_range(1000.0), wanted, 0.02);
    assert_near(
        with_range(8.0),
        wanted * (1.0 - 1.0 / 16.0f32).powi(2),
        0.02,
    );
    assert!(with_range(4.1) > 0.0);
    assert_eq!(with_range(3.99), 0.0);
}

#[test]
fn a_spot_light_has_a_soft_edge_between_its_angles() {
    let mut studio = Studio::new();
    studio.night();
    studio.dull_wall(-5.0);
    let light = studio.put(DVec3::ZERO, point(60.0, 1000.0));
    let bare = studio.shoot();
    studio.game.world.remove::<PointLight>(light);
    let cone = SpotLight {
        intensity: 60.0,
        range: 1000.0,
        ..SpotLight::default()
    };
    studio.game.world.insert(light, cone);
    let spot = studio.shoot();
    let pixel = |deg: f32| (deg.to_radians().tan() * SIZE as f32 / 2.0).round() as i32;
    let cos = |deg: f32| deg.to_radians().cos();
    for (deg, tolerance) in [
        (0.0, 0.01),
        (10.0, 0.01),
        (19.0, 0.01),
        (24.0, 0.04),
        (27.0, 0.08),
    ] {
        let at = pixel(deg);
        // Exactly the angle of that pixel, not of the number above.
        let real = (at as f32 / (SIZE as f32 / 2.0)).atan().to_degrees();
        let t = ((cos(real) - cos(30.0)) / (cos(20.0) - cos(30.0))).clamp(0.0, 1.0);
        for [x, y] in [[at, 0], [-at, 0], [0, at], [0, -at]] {
            let wanted = bare.light(x, y).x * t * t * (3.0 - 2.0 * t);
            assert_near(spot.light(x, y).x, wanted, tolerance);
        }
    }
    assert_eq!(spot.light(pixel(31.0), 0).x, 0.0);
    // It turns with its object.
    studio.turn(light, Vec3::Y, 90.0);
    assert_eq!(studio.shoot().middle(), 0.0);
}

#[test]
fn a_very_narrow_spot_light_is_as_bright_as_a_wide_one() {
    let mut studio = Studio::new();
    studio.night();
    studio.dull_wall(-5.0);
    let light = studio.put(DVec3::ZERO, point(60.0, 1000.0));
    let bare = studio.shoot().middle();
    studio.game.world.remove::<PointLight>(light);
    for (inner_deg, outer_deg) in [(0.1, 0.1), (0.2, 0.4), (0.5, 0.5), (30.0, 30.0)] {
        let cone = SpotLight {
            intensity: 60.0,
            range: 1000.0,
            inner_deg,
            outer_deg,
            ..SpotLight::default()
        };
        studio.game.world.insert(light, cone);
        assert_near(studio.shoot().middle(), bare, 0.01);
    }
}

#[test]
fn lights_shine_on_blocks_and_models_alike() {
    let mut studio = Studio::new();
    studio.night();
    // A wall of blocks on the left, one of the same colour on the right.
    let gray = Color::rgb(0.5, 0.5, 0.5);
    for y in -4..4 {
        for x in -4..0 {
            studio
                .game
                .voxels
                .set_block(IVec3::new(x, y, -6), BlockId::STONE);
        }
    }
    let look = MeshRenderer {
        base_color: gray,
        roughness: 1.0,
        ..MeshRenderer::default()
    };
    let model = studio.put(v(2.0, 0.0, -5.5), look);
    studio.scale(model, Vec3::new(4.0, 8.0, 1.0));
    let dark = studio.shoot();
    assert_eq!([dark.light(-20, 5).x, dark.light(20, 5).x], [0.0; 2]);
    let light = studio.put(v(0.0, 0.0, -3.0), point(20.0, 5.0));
    let lit = studio.shoot();
    let (block, other) = (lit.light(-20, 5), lit.light(20, 5));
    assert!(block.x > 0.05 && other.x > 0.05, "{block:?} {other:?}");
    // A light in the next chunk reaches over the border as far as its range says.
    let far = |studio: &mut Studio, x: f64| {
        studio.place(light).position = v(x, 0.0, -3.0);
        studio.shoot().light(-10, 5).x
    };
    assert!(far(&mut studio, 3.0) > 0.0);
    assert_eq!(far(&mut studio, 5.0), 0.0);
    studio.place(light).position = v(0.0, 0.0, -3.0);
    studio.hide(light, true);
    let off = studio.shoot();
    assert_eq!((off.rgba == dark.rgba, off.stats.lights), (true, 0));
}

#[test]
fn the_sixty_fifth_light_is_dropped_not_the_nearest() {
    let mut studio = Studio::new();
    studio.night();
    studio.dull_wall(-5.0);
    let mut add = |x: f64, z: f64, color, range| {
        let light = PointLight {
            color,
            intensity: 3.0,
            range,
        };
        studio.put(v(x, 0.0, z), light)
    };
    let blue = Color::rgb(0.0, 0.0, 1.0);
    // The weakest is somewhere in the middle of the list, the nearest at its end.
    for i in 0..40 {
        add(4.0 + i as f64 * 0.01, -4.8, blue, 0.5);
    }
    let weakest = add(-30.0, -40.0, blue, 60.0);
    for i in 0..23 {
        add(-4.0 - i as f64 * 0.01, -4.8, blue, 0.5);
    }
    add(0.0, -4.0, Color::rgb(1.0, 0.0, 0.0), 3.0);
    let full = studio.shoot();
    assert_eq!((full.stats.lights, full.stats.lights_dropped), (64, 1));
    assert!(full.light(0, 0).x > 0.3);
    assert_eq!(full.light(0, 0).z, 0.0, "the far light is one of them");
    studio.hide(weakest, true);
    let rest = studio.shoot();
    assert_eq!((rest.stats.lights, rest.stats.lights_dropped), (64, 0));
    assert!(rest.rgba == full.rgba);
}

/// Floor under the camera with a thing above it that keeps the sun away.
fn shadow_scene(at: DVec3) -> (Studio, Entity) {
    let mut studio = Studio::new();
    let sun = studio.sun(Vec3::Y, 3.0);
    let camera = studio.camera;
    studio.place(camera).position = at + v(0.0, 10.0, 0.0);
    studio.turn(camera, Vec3::X, -90.0);
    let floor = MeshRenderer {
        roughness: 1.0,
        ..MeshRenderer::default()
    };
    let e = studio.put(at - v(0.0, 0.5, 0.0), floor.clone());
    studio.scale(e, Vec3::new(400.0, 1.0, 400.0));
    // Behind the camera, so only its shadow is in the picture.
    let roof = studio.put(at + v(0.0, 14.0, 0.0), floor);
    studio.scale(roof, Vec3::splat(3.0));
    (studio, sun)
}

fn has_shadow(studio: &mut Studio) -> bool {
    let picture = studio.shoot();
    let (middle, aside) = (picture.middle(), picture.light(60, 60).x);
    assert!(aside > 0.5, "{aside}");
    middle < 0.2 * aside
}

#[test]
fn shadows_follow_the_camera() {
    let (mut studio, _) = shadow_scene(DVec3::ZERO);
    assert!(has_shadow(&mut studio), "also of a sun straight above");
    let (mut studio, sun) = shadow_scene(v(500.0, 0.0, 300.0));
    assert!(!has_shadow(&mut studio));
    let mut set = |change: &dyn Fn(&mut DirectionalLight)| {
        let light = studio.game.world.get_mut::<DirectionalLight>(sun).unwrap();
        *light = DirectionalLight {
            shadow_follow: false,
            shadow_size: 68.0,
            shadow_center: DVec3::ZERO,
            ..*light
        };
        change(light);
        has_shadow(&mut studio)
    };
    assert!(set(&|l| l.shadow_follow = true));
    assert!(set(&|l| (l.shadow_follow, l.shadow_size) = (true, 40.0)));
    assert!(set(&|l| l.shadow_center = v(500.0, 5.0, 300.0)));
    assert!(!set(&|l| l.shadow_center = v(500.0, 5.0, 340.0)));
    let wide = |l: &mut DirectionalLight| {
        (l.shadow_center, l.shadow_size) = (v(500.0, 5.0, 340.0), 100.0);
    };
    assert!(set(&wide));
    assert!(!set(&|l| {
        wide(l);
        l.cast_shadows = false;
    }));
}

#[test]
fn a_small_shadow_map_shows_small_things() {
    let (mut studio, sun) = shadow_scene(DVec3::ZERO);
    let light = studio.game.world.get_mut::<DirectionalLight>(sun).unwrap();
    light.direction = Vec3::new(1.0, 1.0, 0.0).normalize();
    (light.shadow_size, light.shadow_center) = (4.0, DVec3::ZERO);
    studio.place(studio.camera).position = v(0.0, 0.5, 0.0);
    // 3 cm high, so the shadow is as wide.
    let plate = studio.put(v(0.0, 0.0, 0.0), MeshRenderer::default());
    studio.scale(plate, Vec3::new(0.2, 0.06, 0.2));
    let picture = studio.shoot();
    let shades = [-23, -40, 23].map(|x| picture.light(x, 0).x);
    assert!(
        shades[0] < 0.4 * shades[1] && shades[0] < 0.4 * shades[2],
        "{shades:?}"
    );
}

#[test]
fn a_wide_shadow_map_leaves_no_stripes() {
    let (mut studio, sun) = shadow_scene(DVec3::ZERO);
    for size in [68.0, 600.0] {
        let light = studio.game.world.get_mut::<DirectionalLight>(sun).unwrap();
        light.direction = Vec3::new(1.0, 0.25, 0.4).normalize();
        light.shadow_size = size;
        let picture = studio.shoot();
        let shades = (-90..=90).map(|i| picture.light(i, i / 3).x);
        let darkest = shades.clone().fold(f32::MAX, f32::min);
        let brightest = shades.fold(0.0, f32::max);
        assert!(
            darkest > 0.8 * brightest,
            "{darkest} and {brightest} at {size} m"
        );
    }
}

#[test]
fn atmosphere_absent_looks_as_before() {
    let mut studio = Studio::new();
    studio.sun(Vec3::new(0.4, 0.8, 0.3), 3.0);
    for (x, z) in [(-3.0, -8.0), (4.0, -60.0), (60.0, -150.0)] {
        let e = studio.put(v(x, 0.0, z), MeshRenderer::default());
        studio.scale(e, Vec3::splat(z.abs() as f32 * 0.3));
    }
    let air = studio.air;
    studio.game.world.insert(air, Atmosphere::default());
    let standard = studio.shoot();
    studio.hide(air, true);
    assert!(studio.shoot().rgba == standard.rgba, "switched off");
    studio.game.world.remove::<Atmosphere>(air);
    assert!(studio.shoot().rgba == standard.rgba, "gone");
    // As it was when all this was part of the program: sky, a near cube and one in the haze.
    let colors = [(0, 95), (-38, 0), (40, 10)].map(|(x, y)| standard.bytes(x, y));
    let wanted = [
        [95, 155, 212, 255],
        [169, 182, 199, 255],
        [170, 190, 209, 255],
    ];
    for (color, wanted) in colors.into_iter().zip(wanted) {
        let is_near = (0..4).all(|i| color[i].abs_diff(wanted[i]) <= 2);
        assert!(is_near, "{color:?} instead of {wanted:?}");
    }
    let haze = Atmosphere {
        fog_color: Color::rgb(1.0, 0.0, 0.0),
        fog_density: 0.5,
        ..Atmosphere::default()
    };
    studio.game.world.insert(air, haze);
    assert!(studio.shoot().rgba == standard.rgba, "still switched off");
    studio.hide(air, false);
    let red = studio.shoot().light(40, 10);
    assert!(red.x > 0.8 && red.y < 0.2, "{red:?}");
}
