//! Figures that move: from their files to the picture, in the editor and in a packed game.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use v2_animation::{
    AnimState, AnimationGraph, Animator, ContactKey, CrossFade, Foot, FootPlacement, Preview,
    Retarget, Skin,
};
use v2_assets::FilesystemSource;
use v2_ecs::{
    Active, Camera3D, DirectionalLight, Entity, JsonValue, MeshRenderer, Name, Palette, PointLight,
    TransformComponent, World, parse_json,
};
use v2_editor::{EditorState, McpServer};
use v2_math::{Affine, Color, DVec3, Quat, Vec2, Vec3};
use v2_render::encode_png_rgba;
use v2_runtime::{
    EngineContext, EngineRuntime, GamePlugin, GameSource, MouseBtn, SceneDocument, capture_frame,
    load_game,
};
use v2_sandbox_game::{FIGURE, GREETER, SandboxGame};

const SIZE: u32 = 240;

/// For a look by eye: set `VOXY_V2_PICTURES` to a folder.
fn keep(name: &str, size: [u32; 2], rgba: &[u8]) {
    if let Some(dir) = std::env::var_os("VOXY_V2_PICTURES") {
        let bytes = encode_png_rgba(size[0], size[1], rgba).unwrap();
        std::fs::write(Path::new(&dir).join(format!("{name}.png")), bytes).unwrap();
    }
}

/// Several pictures of the same size next to each other.
fn strip(name: &str, pictures: &[Vec<u8>]) {
    let row = SIZE as usize * 4;
    let mut all = Vec::new();
    for y in 0..SIZE as usize {
        for picture in pictures {
            all.extend(&picture[y * row..(y + 1) * row]);
        }
    }
    keep(name, [SIZE * pictures.len() as u32, SIZE], &all);
}

fn difference(a: &[u8], b: &[u8]) -> f32 {
    let sum: u32 = a
        .iter()
        .zip(b)
        .map(|(a, b)| u32::from(a.abs_diff(*b)))
        .sum();
    sum as f32 / a.len() as f32
}

fn find(world: &World, name: &str) -> Entity {
    let mut names = world.iter::<Name>();
    names.find(|(_, n)| n.value == name).unwrap().0
}

/// The figure on a plane, seen from the side.
struct Studio {
    ctx: EngineContext,
    game: EngineRuntime,
    figure: Entity,
}

impl Studio {
    fn new() -> Self {
        let mut ctx = EngineContext::new_headless().unwrap();
        ctx.register_game(&mut SandboxGame);
        let mut game = EngineRuntime::new(&ctx).unwrap();
        let world = &mut game.world;
        let camera = world.spawn();
        let place = TransformComponent {
            position: DVec3::new(2.6, 1.5, 1.2),
            rotation: Quat::from_euler_yxz(1.14, -0.24, 0.0),
            ..TransformComponent::default()
        };
        world.insert(camera, place);
        let eye = Camera3D {
            fov_deg: 48.0,
            active: true,
            ..Camera3D::default()
        };
        world.insert(camera, eye);
        let sun = world.spawn();
        let light = DirectionalLight {
            direction: Vec3::new(0.4, 0.9, 0.8),
            ..DirectionalLight::default()
        };
        world.insert(sun, light);
        for (mesh, scale) in [("plane", Vec3::splat(8.0)), (FIGURE, Vec3::ONE)] {
            let e = world.spawn();
            let place = TransformComponent {
                scale,
                ..TransformComponent::default()
            };
            world.insert(e, place);
            let look = MeshRenderer {
                mesh: mesh.into(),
                base_color: Color::WHITE,
                ..MeshRenderer::default()
            };
            world.insert(e, look);
        }
        let figure = world.iter::<MeshRenderer>().last().unwrap().0;
        Self { ctx, game, figure }
    }

    fn play(&mut self, animator: Animator) {
        self.game.world.insert(self.figure, animator);
    }

    fn animator(&mut self) -> &mut Animator {
        self.game.world.get_mut(self.figure).unwrap()
    }

    fn picture(&mut self) -> Vec<u8> {
        let picture = capture_frame(&mut self.ctx, &mut self.game, None, SIZE, SIZE);
        assert_eq!(self.ctx.asset_error(), None);
        picture.unwrap().0
    }

    fn step(&mut self) {
        self.game.step(&mut self.ctx, &mut Still, 1.0 / 60.0);
        assert_eq!(self.game.problem(), None);
    }
}

/// A game in which nothing happens by itself.
struct Still;

impl GamePlugin for Still {
    fn name(&self) -> &'static str {
        "Still"
    }

    fn setup_world(&mut self, _: &mut World, _: &mut v2_world::VoxelWorld) {}
}

fn at(studio: &mut Studio, clip: &str, phase: f32) -> Vec<u8> {
    studio.play(Animator {
        phase,
        speed: 0.0,
        ..Animator::new(clip)
    });
    studio.picture()
}

#[test]
fn skinned_capture_differs_between_phases_and_casts_shadow() {
    let mut studio = Studio::new();
    for clip in ["idle", "walk", "rise", "fall", "greet"] {
        let phases = (0..8).map(|i| i as f32 / 8.0);
        let pictures: Vec<_> = phases.map(|p| at(&mut studio, clip, p)).collect();
        strip(clip, &pictures);
    }
    let first = at(&mut studio, "walk", 0.0);
    assert!(difference(&first, &at(&mut studio, "walk", 0.25)) > 1.0);
    assert_eq!(first, at(&mut studio, "walk", 0.0));
    // The shadow alone: with the figure out of the picture its arm still moves on the plane.
    let camera = find_camera(&studio.game.world);
    let place = studio
        .game
        .world
        .get_mut::<TransformComponent>(camera)
        .unwrap();
    (place.position, place.rotation) = (
        DVec3::new(-0.6, 3.0, -1.0),
        Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
    );
    let look = |studio: &mut Studio, casts: bool| {
        let look = studio.game.world.get_mut::<MeshRenderer>(studio.figure);
        look.unwrap().cast_shadows = casts;
    };
    let down = at(&mut studio, "greet", 0.0);
    let up = at(&mut studio, "greet", 0.5);
    look(&mut studio, false);
    let none = studio.picture();
    strip("shadow", &[down.clone(), up.clone(), none.clone()]);
    // Places that are darker in one picture than in another, above the feet.
    let darker = |a: &[u8], b: &[u8]| {
        let pixels = a.chunks_exact(4).zip(b.chunks_exact(4));
        let above = pixels.take((SIZE * SIZE * 3 / 4) as usize);
        above
            .filter(|(a, b)| u32::from(a[0]) + 40 < u32::from(b[0]))
            .count()
    };
    assert!(darker(&up, &none) > 1500, "{}", darker(&up, &none));
    assert!(darker(&up, &down) > 200, "{}", darker(&up, &down));
    assert!(darker(&down, &up) > 200, "{}", darker(&down, &up));
}

fn find_camera(world: &World) -> Entity {
    world.iter::<Camera3D>().next().unwrap().0
}

/// The bind pose has to look as the same vertices do without any skeleton, from all sides.
#[test]
fn a_pose_is_lit_like_a_still_model() {
    let mut studio = Studio::new();
    for turn in 0..4 {
        let place = TransformComponent {
            rotation: Quat::from_euler_yxz(turn as f32 * 1.6, 0.2, 0.1),
            // A squeezed and a mirrored object as well.
            scale: [
                Vec3::ONE,
                Vec3::new(1.4, 0.8, 0.7),
                Vec3::new(-1.0, 1.0, 1.0),
            ][turn % 3],
            ..TransformComponent::default()
        };
        studio.game.world.insert(studio.figure, place);
        let posed = at(&mut studio, "none", 0.0);
        studio.game.world.remove::<Animator>(studio.figure);
        let mesh = |studio: &mut Studio, name: &str| {
            let look = studio.game.world.get_mut::<MeshRenderer>(studio.figure);
            look.unwrap().mesh = name.into();
        };
        mesh(&mut studio, &format!("{FIGURE}#14"));
        let still = studio.picture();
        mesh(&mut studio, FIGURE);
        strip(&format!("bind{turn}"), &[posed.clone(), still.clone()]);
        let off = posed
            .iter()
            .zip(&still)
            .filter(|(a, b)| a.abs_diff(**b) > 3)
            .count();
        assert!(off < 40, "{turn}: {off}");
        // Lamps shine on both alike.
        let lamp = studio.game.world.spawn();
        let place = TransformComponent::from_position(DVec3::new(0.8, 1.4, 0.7));
        studio.game.world.insert(lamp, place);
        let light = PointLight {
            intensity: 12.0,
            ..PointLight::default()
        };
        studio.game.world.insert(lamp, light);
        let shone = at(&mut studio, "none", 0.0);
        studio.game.world.remove::<Animator>(studio.figure);
        mesh(&mut studio, &format!("{FIGURE}#14"));
        let still = studio.picture();
        mesh(&mut studio, FIGURE);
        studio.game.world.despawn(lamp);
        assert!(difference(&shone, &posed) > 0.5);
        let pairs = shone.iter().zip(&still);
        let off = pairs.filter(|(a, b)| a.abs_diff(**b) > 3).count();
        assert!(off < 40, "{turn}: {off} with a lamp");
        // The same turned by a joint instead of by the object. Without an animator the first
        // clip plays.
        assert!(difference(&posed, &studio.picture()) > 0.05);
    }
}

/// What counts is where the pose is, not where the model has been made.
#[test]
fn a_figure_is_seen_where_its_joints_are() {
    let mut studio = Studio::new();
    let lamp = studio.game.world.spawn();
    let place = TransformComponent::from_position(DVec3::new(0.8, 1.4, 0.7));
    studio.game.world.insert(lamp, place);
    let light = PointLight {
        intensity: 12.0,
        range: 3.0,
        ..PointLight::default()
    };
    studio.game.world.insert(lamp, light);
    let here = at(&mut studio, "idle", 0.2);
    let away = DVec3::new(0.0, 0.0, 60.0);
    let place = TransformComponent::from_position(away);
    studio.game.world.insert(studio.figure, place);
    let nobody = at(&mut studio, "idle", 0.2);
    assert!(difference(&here, &nobody) > 0.5);
    studio.animator().offset = Vec3::new(0.0, 0.0, -60.0);
    let back = studio.picture();
    let off = here.iter().zip(&back);
    let off = off.filter(|(a, b)| a.abs_diff(**b) > 3).count();
    assert!(off < 40, "{off}");
}

#[test]
fn turned_joints_are_lit_like_a_turned_object() {
    let mut studio = Studio::new();
    let figure = studio.figure;
    let still = at(&mut studio, "greet", 0.4);
    for turn in [Quat::from_rotation_y(1.2), Quat::from_rotation_x(-0.9)] {
        let place = TransformComponent {
            rotation: turn,
            ..TransformComponent::default()
        };
        studio.game.world.insert(figure, place);
        let whole = studio.picture();
        assert!(difference(&whole, &still) > 0.5);
        studio
            .game
            .world
            .insert(figure, TransformComponent::default());
        let palette = studio.game.world.get_mut::<Palette>(figure).unwrap();
        let before = palette.clone();
        let by = Affine::from_trs(Vec3::ZERO, turn, Vec3::ONE);
        palette.0.iter_mut().for_each(|bone| *bone = by * *bone);
        let joints = studio.picture();
        strip("turned", &[whole.clone(), joints.clone()]);
        let pairs = whole.iter().zip(&joints);
        let off = pairs.filter(|(a, b)| a.abs_diff(**b) > 3).count();
        assert!(off < 40, "{off}");
        *studio.game.world.get_mut(figure).unwrap() = before;
    }
}

#[test]
fn every_figure_has_a_pose_of_its_own() {
    let picture = |order: [(f64, &str); 2]| {
        let mut studio = Studio::new();
        let look = studio
            .game
            .world
            .get::<MeshRenderer>(studio.figure)
            .unwrap()
            .clone();
        studio.game.world.despawn(studio.figure);
        for (z, clip) in order {
            let e = studio.game.world.spawn();
            let place = TransformComponent::from_position(DVec3::new(0.0, 0.0, z));
            studio.game.world.insert(e, place);
            studio.game.world.insert(e, look.clone());
            let animator = Animator {
                phase: 0.4,
                ..Animator::new(clip)
            };
            studio.game.world.insert(e, animator);
        }
        studio.picture()
    };
    let one = picture([(-0.6, "walk"), (0.6, "greet")]);
    let other = picture([(0.6, "greet"), (-0.6, "walk")]);
    let swapped = picture([(-0.6, "greet"), (0.6, "walk")]);
    strip("two", &[one.clone(), other.clone(), swapped.clone()]);
    assert!(difference(&one, &other) < 0.01);
    assert!(difference(&one, &swapped) > 0.5);
}

#[test]
fn a_fade_in_pictures() {
    let mut studio = Studio::new();
    studio.play(Animator {
        fade: 0.4,
        phase: 0.05,
        ..Animator::new("walk")
    });
    studio.step();
    let start = studio.picture();
    studio.animator().clip = "greet".into();
    let mut pictures = Vec::new();
    for i in 0..32 {
        studio.step();
        if i % 4 == 0 {
            pictures.push(studio.picture());
        }
    }
    strip("fade", &pictures);
    let ways: Vec<_> = pictures.iter().map(|p| difference(&start, p)).collect();
    // It leaves the walk step by step and not at once.
    assert!(
        ways[0] < 0.2 * ways[7] && ways[0] < ways[2] && ways[2] < ways[4],
        "{ways:?}"
    );
}

struct Island {
    ctx: EngineContext,
    game: EngineRuntime,
    plugin: SandboxGame,
}

impl Island {
    fn new() -> Self {
        let mut ctx = EngineContext::new_headless().unwrap();
        let mut plugin = SandboxGame;
        ctx.register_game(&mut plugin);
        let mut game = EngineRuntime::new(&ctx).unwrap();
        plugin.setup_world(&mut game.world, &mut game.voxels);
        game.start(&mut ctx);
        Self { ctx, game, plugin }
    }

    fn step(&mut self) {
        self.game.step(&mut self.ctx, &mut self.plugin, 1.0 / 60.0);
        assert_eq!(self.game.problem(), None);
        assert_eq!(self.ctx.asset_error(), None);
    }
}

/// Where the soles of a figure are.
fn soles(world: &World, figure: Entity) -> [Vec3; 2] {
    let state = world.get::<AnimState>(figure).unwrap();
    let skin = world.get::<Skin>(figure).unwrap();
    let place = world.get::<TransformComponent>(figure).unwrap();
    let offset = world.get::<Animator>(figure).unwrap().offset;
    ["foot_l", "foot_r"].map(|name| {
        let joint = skin.rig.skeleton.find(name).unwrap();
        let sole = state.globals()[joint].point(Vec3::new(0.0, -0.08, 0.0)) + offset;
        place.position.as_vec3() + place.rotation.rotate_vec3(sole)
    })
}

/// The walker of the sandbox on its way over the steps and back.
#[test]
fn the_stroller_climbs_the_steps() {
    let mut island = Island::new();
    let walker = find(&island.game.world, "Stroller");
    let player = find(&island.game.world, "Player");
    let eye = Camera3D {
        fov_deg: 50.0,
        ..*island.game.world.get::<Camera3D>(player).unwrap()
    };
    island.game.world.remove::<Camera3D>(player);
    let camera = island.game.world.spawn();
    island.game.world.insert(camera, eye);
    let is_filmed = std::env::var_os("VOXY_V2_PICTURES").is_some();
    let (mut pictures, mut clips) = (Vec::new(), BTreeSet::new());
    let (mut last, mut held, mut heights) = ([None; 2], [0; 2], BTreeSet::new());
    for i in 0..960 {
        island.step();
        let world = &mut island.game.world;
        let state = world.get::<AnimState>(walker).unwrap();
        clips.insert(state.clip().unwrap().to_string());
        let locks: Vec<_> = state.feet().iter().map(|f| f.is_planted()).collect();
        let animator = world.get::<Animator>(walker).unwrap();
        let is_mixed = world.get::<CrossFade>(walker).is_some();
        let feet = &world.get::<FootPlacement>(walker).unwrap().feet;
        let is_firm = |foot: &Foot| {
            let (clip, phase) = (&animator.clip, animator.phase);
            let around = |k: &&ContactKey| k.clip == *clip && (k.phase - phase).abs() < 0.051;
            !is_mixed && foot.contacts.iter().filter(around).all(|k| k.weight == 1.0)
        };
        let firm: Vec<_> = feet.iter().map(is_firm).collect();
        for (foot, sole) in soles(world, walker).into_iter().enumerate() {
            // Taking hold and letting go are not sudden.
            if !(locks[foot] && firm[foot]) {
                last[foot] = None;
                continue;
            }
            // Stands still while the body goes on, on the ground or on one of the steps.
            if let Some(before) = last[foot].replace(sole) {
                let off: Vec3 = sole - before;
                assert!(off.length() < 2e-3, "{i}: {off:?}");
                held[foot] += 1;
            }
            let high = (sole.y - 6.0) / 0.2;
            assert!((high - high.round()).abs() < 0.02, "{i}: {sole:?}");
            heights.insert(high.round() as i32);
        }
        if is_filmed && i % 9 == 0 {
            let at = world.get::<TransformComponent>(walker).unwrap().position;
            let place = TransformComponent {
                position: DVec3::new(at.x + 0.3, 7.2, -0.7),
                rotation: Quat::from_euler_yxz(0.12, -0.3, 0.0),
                ..TransformComponent::default()
            };
            world.insert(camera, place);
            let picture = capture_frame(&mut island.ctx, &mut island.game, None, SIZE, SIZE);
            pictures.push(picture.unwrap().0);
        }
    }
    for (i, pictures) in pictures.chunks(8).enumerate() {
        strip(&format!("steps{i}"), pictures);
    }
    assert_eq!(heights.into_iter().collect::<Vec<_>>(), [0, 1, 2]);
    assert!(
        clips.iter().map(|c| &c[..]).eq(["fall", "idle", "walk"]),
        "{clips:?}"
    );
    assert!(held.iter().all(|&steps| steps > 200), "{held:?}");
}

#[test]
fn the_greeter_waves_to_the_player() {
    let mut island = Island::new();
    let state = |island: &Island| {
        let world = &island.game.world;
        let greeter = find(world, "Greeter");
        world.get::<AnimationGraph>(greeter).unwrap().state.clone()
    };
    for _ in 0..30 {
        island.step();
    }
    assert_eq!(state(&island), "Wait");
    let player = find(&island.game.world, "Player");
    let place = island.game.world.get_mut::<TransformComponent>(player);
    place.unwrap().position = DVec3::new(0.5, 7.0, 2.8);
    let mut seen = Vec::new();
    for _ in 0..240 {
        island.step();
        let now = state(&island);
        if seen.last() != Some(&now) {
            seen.push(now);
        }
    }
    assert_eq!(seen, ["Wait", "Greet", "Wait"]);
}

/// The world with everything that moves goes on after a save as if there had been none.
#[test]
fn a_saved_island_goes_on() {
    let mut island = Island::new();
    for _ in 0..100 {
        island.step();
    }
    let types = &island.ctx.types;
    let scene = SceneDocument::capture(&island.game.world, &island.game.voxels, types);
    let scene = SceneDocument::from_json(&scene.to_json().unwrap()).unwrap();
    let mut copy = Island::new();
    copy.game =
        EngineRuntime::from_scene(&mut copy.ctx, &scene.entities, scene.voxels.unwrap()).unwrap();
    let pose = |island: &Island, name: &str| {
        let world = &island.game.world;
        world
            .get::<AnimState>(find(world, name))
            .unwrap()
            .globals()
            .to_vec()
    };
    for _ in 0..60 {
        island.step();
        copy.step();
        assert_eq!(pose(&island, "Greeter"), pose(&copy, "Greeter"));
    }
    let world = |island: &Island| {
        let world = &island.game.world;
        world
            .get::<Animator>(find(world, "Stroller"))
            .unwrap()
            .clone()
    };
    assert_eq!(world(&island), world(&copy));
}

fn figure() -> Vec<u8> {
    let files = SandboxGame.generated_assets();
    let file = files.into_iter().find(|(name, _)| *name == FIGURE).unwrap();
    file.1()
}

/// A longer neck, by a change of the text that does not move anything in the file.
fn long_neck() -> Vec<u8> {
    let mut bytes = figure();
    let (old, new) = (b"[0.0, 0.25, 0.0]", b"[0.0, 0.55, 0.0]");
    let at = bytes.windows(old.len()).position(|w| w == old).unwrap();
    bytes[at..at + old.len()].copy_from_slice(new);
    bytes
}

struct Project(PathBuf);

impl Project {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("voxy_v2_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    /// Writes an asset that is `age` seconds newer than the first one.
    fn write(&self, key: &str, bytes: &[u8], age: u64) {
        let path = self.0.join("assets").join(key);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000 + age);
        let file = fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(time).unwrap();
    }

    fn open(&self) -> EditorState {
        let ctx = EngineContext::new_headless().unwrap();
        EditorState::open(ctx, &mut SandboxGame, &self.0).unwrap()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn call(state: &mut EditorState, tool: &str, args: &str) -> Result<JsonValue, String> {
    let line = format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"{tool}","arguments":{args}}}}}"#
    );
    let mut server = McpServer;
    let reply = server.handle_line(state, &mut SandboxGame, &line).unwrap();
    let reply = parse_json(&reply).unwrap();
    if let Some(e) = reply.get("error") {
        return Err(e.get("message").unwrap().as_str().unwrap().into());
    }
    let content = reply.get("result").unwrap().get("content").unwrap();
    let text = content.as_array().unwrap()[0].get("text").unwrap();
    Ok(parse_json(text.as_str().unwrap()).unwrap())
}

fn text<'a>(from: &'a JsonValue, key: &str) -> &'a str {
    from.get(key).and_then(JsonValue::as_str).unwrap_or("")
}

#[test]
fn a_changed_model_goes_on_and_a_broken_one_changes_nothing() {
    let project = Project::new("reload");
    project.write(FIGURE, &figure(), 0);
    let mut studio = Studio::new();
    let source = FilesystemSource::new(project.0.join("assets"));
    studio.ctx.set_asset_source(Box::new(source));
    studio.play(Animator::new("walk"));
    let head = |studio: &Studio| {
        let state = studio.game.world.get::<AnimState>(studio.figure).unwrap();
        state.globals()[3].origin() - state.globals()[2].origin()
    };
    for _ in 0..20 {
        studio.step();
    }
    assert!((head(&studio).length() - 0.25).abs() < 1e-5);
    let phase = studio.animator().phase;

    project.write(FIGURE, b"glTF of no use", 5);
    studio.ctx.poll_assets();
    studio.game.step(&mut studio.ctx, &mut Still, 1.0 / 60.0);
    assert!(studio.ctx.asset_error().unwrap().contains(FIGURE));
    assert_eq!(studio.game.problem(), None);
    assert!((head(&studio).length() - 0.25).abs() < 1e-5);
    assert!(studio.animator().phase > phase);

    project.write(FIGURE, &long_neck(), 10);
    studio.ctx.poll_assets();
    studio.ctx.poll_assets();
    let phase = studio.animator().phase;
    studio.step();
    assert_eq!(studio.ctx.asset_error(), None);
    assert!((head(&studio).length() - 0.55).abs() < 1e-5);
    let now = studio.animator().phase;
    assert!(now > phase && now - phase < 0.02, "{phase} {now}");
    // The picture has the new version as well.
    let picture = studio.picture();
    strip("neck", &[picture]);
}

/// The mesh is fine, but two joints share a name.
#[test]
fn a_model_with_a_useless_skeleton_is_told_as_long_as_it_is_used() {
    let project = Project::new("skeleton");
    let mut bad = figure();
    let (old, new) = (b"\"shin_l\"", b"\"shin_r\"");
    let at = bad.windows(old.len()).position(|w| w == old).unwrap();
    bad[at..at + old.len()].copy_from_slice(new);
    project.write(FIGURE, &figure(), 0);
    let mut studio = Studio::new();
    let source = FilesystemSource::new(project.0.join("assets"));
    studio.ctx.set_asset_source(Box::new(source));
    studio.play(Animator::new("walk"));
    for _ in 0..5 {
        studio.step();
    }
    let phase = studio.animator().phase;
    project.write(FIGURE, &bad, 5);
    for _ in 0..5 {
        studio.ctx.poll_assets();
        studio.game.step(&mut studio.ctx, &mut Still, 1.0 / 60.0);
        let e = studio.ctx.asset_error().unwrap();
        assert!(e.contains("two joints are called `shin_r`"), "{e}");
        assert_eq!(studio.game.problem(), None);
    }
    // The last good skeleton goes on.
    assert!(studio.animator().phase > phase);
    project.write(FIGURE, &figure(), 10);
    studio.ctx.poll_assets();
    studio.step();
    assert_eq!(studio.ctx.asset_error(), None);
    // Without a good one before, the object stands still and says why.
    project.write(FIGURE, &bad, 15);
    let mut studio = Studio::new();
    let source = FilesystemSource::new(project.0.join("assets"));
    studio.ctx.set_asset_source(Box::new(source));
    studio.play(Animator::new("walk"));
    for _ in 0..5 {
        studio.game.step(&mut studio.ctx, &mut Still, 1.0 / 60.0);
        assert!(studio.ctx.asset_error().unwrap().contains("shin_r"));
        assert_eq!(studio.game.problem(), None);
        studio.ctx.poll_assets();
    }
}

#[test]
fn what_has_no_skeleton_is_reported() {
    for mesh in ["cube", "models/signpost.glb", "models/figure.glb#14"] {
        let mut studio = Studio::new();
        let look = studio.game.world.get_mut::<MeshRenderer>(studio.figure);
        look.unwrap().mesh = mesh.into();
        studio.play(Animator::default());
        studio.game.step(&mut studio.ctx, &mut Still, 1.0 / 60.0);
        let problem = studio.game.problem().unwrap();
        assert!(
            problem.contains(&format!("model `{mesh}` has no skeleton")),
            "{problem}"
        );
    }
}

#[test]
fn what_is_switched_off_has_no_problems() {
    let mut studio = Studio::new();
    let look = studio.game.world.get_mut::<MeshRenderer>(studio.figure);
    look.unwrap().mesh = "cube".into();
    studio.play(Animator::default());
    studio
        .game
        .world
        .insert(studio.figure, Active { on: false });
    studio.step();
    studio.game.world.remove::<Active>(studio.figure);
    studio.game.step(&mut studio.ctx, &mut Still, 1.0 / 60.0);
    assert!(studio.game.problem().is_some());
}

#[test]
fn graphs_and_maps_are_read_again_when_they_change() {
    let project = Project::new("graph_reload");
    let graph = |clip: &str| {
        let text = r#"{"entry": 0, "states": [{"name": "A", "clip": "CLIP"}], "transitions": []}"#;
        text.replace("CLIP", clip).into_bytes()
    };
    let map = |scale: f32| {
        let text =
            r#"{"joints": [{"source": "hips", "target": "hips", "translation_scale": SCALE}]}"#;
        text.replace("SCALE", &scale.to_string()).into_bytes()
    };
    project.write("a.graph.json", &graph("walk"), 0);
    project.write("a.map.json", &map(1.0), 0);
    let mut studio = Studio::new();
    let source = FilesystemSource::new(project.0.join("assets"));
    studio.ctx.set_asset_source(Box::new(source));
    let own = AnimationGraph {
        graph: "a.graph.json".into(),
        ..AnimationGraph::default()
    };
    studio.game.world.insert(studio.figure, own);
    let retarget = Retarget {
        source: FIGURE.into(),
        map: "a.map.json".into(),
    };
    studio.game.world.insert(studio.figure, retarget);
    let clip = |studio: &Studio| {
        let state = studio.game.world.get::<AnimState>(studio.figure).unwrap();
        state.clip().unwrap().to_string()
    };
    let hips = |studio: &Studio| {
        let state = studio.game.world.get::<AnimState>(studio.figure).unwrap();
        state.globals()[0].origin().y
    };
    studio.step();
    assert_eq!(clip(&studio), "walk");
    let low = hips(&studio);
    assert!(low < 0.94);
    // Broken ones leave everything as it is.
    project.write("a.graph.json", b"{", 5);
    project.write("a.map.json", b"{", 5);
    studio.ctx.poll_assets();
    studio.game.step(&mut studio.ctx, &mut Still, 1.0 / 60.0);
    assert!(studio.ctx.asset_error().is_some());
    assert!(clip(&studio) == "walk" && (hips(&studio) - low).abs() < 0.01);
    project.write("a.graph.json", &graph("fall"), 10);
    // Lengths count from the bind place, so that twice as much goes twice as far down.
    project.write("a.map.json", &map(2.0), 10);
    studio.ctx.poll_assets();
    studio.ctx.poll_assets();
    studio.step();
    assert_eq!(clip(&studio), "fall");
    assert!(
        (hips(&studio) - (0.95 - 2.0 * 0.02)).abs() < 1e-4,
        "{}",
        hips(&studio)
    );
}

#[test]
fn scrub_does_not_change_the_scene() {
    let project = Project::new("scrub");
    let mut state = project.open();
    let walker = find(&state.edit_runtime.world, "Stroller").index;
    let scene = |state: &EditorState| {
        let EngineRuntime { world, voxels, .. } = &state.edit_runtime;
        SceneDocument::capture(world, voxels, &state.ctx.types)
            .to_json()
            .unwrap()
    };
    let before = scene(&state);
    let hand = |reply: &JsonValue| {
        let at = reply.get("joints").unwrap().get("fore_arm_l").unwrap();
        at.as_array().unwrap()[1].as_f64().unwrap()
    };
    let pose = |state: &mut EditorState, rest: &str| {
        call(
            state,
            "animation.pose",
            &format!(r#"{{"entity":{walker}{rest}}}"#),
        )
    };
    let up = hand(&pose(&mut state, r#","clip":"greet","phase":0.5"#).unwrap());
    let picture = |state: &mut EditorState| state.capture(&mut SandboxGame, 900, 500).unwrap();
    let posed = picture(&mut state);
    let down = hand(&pose(&mut state, r#","clip":"greet","phase":0"#).unwrap());
    assert!(up > down + 0.3, "{up} {down}");
    let still = picture(&mut state);
    assert_ne!(posed, still);
    assert_eq!(scene(&state), before);
    assert_eq!(
        call(&mut state, "scene.list", "{}").unwrap().get("unsaved"),
        Some(&JsonValue::Bool(false))
    );
    assert_eq!(state.undo(), Ok(false));
    for (rest, wanted) in [
        (r#","clip":"swim""#, "no clip `swim`"),
        (r#","clip":"walk","phase":1.5"#, "from 0 to 1"),
    ] {
        let e = pose(&mut state, rest).unwrap_err();
        assert!(e.contains(wanted), "{e}");
    }
    let sun = find(&state.edit_runtime.world, "SunLight").index;
    let args = format!(r#"{{"entity":{sun},"clip":"walk"}}"#);
    assert!(
        call(&mut state, "animation.pose", &args)
            .unwrap_err()
            .contains("no model")
    );
    // Without a clip it is as the components say again.
    pose(&mut state, r#","clip":"greet","phase":0.5"#).unwrap();
    pose(&mut state, "").unwrap();
    assert!(state.edit_runtime.world.iter::<Preview>().next().is_none());
    // Play starts from the scene, not from the pose.
    pose(&mut state, r#","clip":"greet","phase":0.5"#).unwrap();
    call(&mut state, "editor.play", "{}").unwrap();
    call(&mut state, "editor.step", r#"{"ticks":3}"#).unwrap();
    let play = state.play_runtime.as_ref().unwrap();
    assert!(play.world.iter::<Preview>().next().is_none());
    assert!(
        pose(&mut state, r#","clip":"walk""#)
            .unwrap_err()
            .contains("editor.stop")
    );
    assert!(pose(&mut state, "").unwrap_err().contains("editor.stop"));
    let walker = find(&state.edit_runtime.world, "Stroller");
    assert!(state.pose(walker, "walk", 0.0).is_err());
}

/// Clicks through the panel below the components, as somebody with a mouse does.
#[test]
fn the_panel_shows_clips_and_poses_the_object() {
    let project = Project::new("panel");
    let mut state = project.open();
    let size = [1280, 1800];
    for name in ["Greeter", "Stroller"] {
        let e = find(&state.edit_runtime.world, name);
        state.select(Some(e));
        let picture = state.capture(&mut SandboxGame, size[0], size[1]).unwrap();
        keep(&format!("panel_{name}"), size, &picture);
        // Another selection ends the pose.
        state.pose(e, "greet", 0.5).unwrap();
        state.select(None);
        assert!(!state.edit_runtime.world.has::<Preview>(e));
    }
    // The row of `walk`, the middle of the slider and the button below it.
    let greeter = find(&state.edit_runtime.world, "Greeter");
    state.select(Some(greeter));
    let mut click = |at: Vec2| {
        state.pointer_moved(at);
        state.pointer_button(MouseBtn::Left, true);
        state.capture(&mut SandboxGame, size[0], size[1]).unwrap();
        state.pointer_button(MouseBtn::Left, false);
        state.capture(&mut SandboxGame, size[0], size[1]).unwrap();
        let shown = state.edit_runtime.world.get::<Preview>(greeter);
        shown.map(|p| (p.clip.clone(), (p.phase * 10.0).round()))
    };
    let slider = Vec2::new(1183.0, 1355.0);
    assert_eq!(click(Vec2::new(1000.0, 1264.0)), Some(("walk".into(), 0.0)));
    assert_eq!(click(slider), Some(("walk".into(), 5.0)));
    assert_eq!(click(Vec2::new(1100.0, 1380.0)), None);
    assert_eq!(state.undo(), Ok(false));
    state.pointer_moved(Vec2::ZERO);
    call(&mut state, "editor.play", "{}").unwrap();
    call(&mut state, "editor.step", r#"{"ticks":30}"#).unwrap();
    let greeter = find(&state.active_runtime().world, "Greeter");
    state.select(Some(greeter));
    let picture = state.capture(&mut SandboxGame, size[0], size[1]).unwrap();
    keep("panel_play", size, &picture);
}

#[test]
fn tools_describe_check_and_save_graphs() {
    let project = Project::new("graph_tools");
    let mut state = project.open();
    let model = call(
        &mut state,
        "animation.describe",
        &format!(r#"{{"model":"{FIGURE}"}}"#),
    );
    let model = model.unwrap();
    let clips = model.get("clips").unwrap().as_array().unwrap();
    let clips: Vec<_> = clips.iter().map(|c| text(c, "name")).collect();
    assert_eq!(clips, ["idle", "walk", "rise", "fall", "greet"]);
    let joints = model.get("joints").unwrap().as_array().unwrap();
    assert_eq!(
        (
            joints.len(),
            text(&joints[1], "name"),
            text(&joints[1], "parent")
        ),
        (14, "spine", "hips")
    );
    for (args, wanted) in [
        (r#"{"model":"cube"}"#, "no skeleton"),
        (r#"{"model":"models/signpost.glb"}"#, "no skeleton"),
        (r#"{"model":"gone.glb"}"#, "gone.glb"),
        ("{}", "missing"),
    ] {
        let e = call(&mut state, "animation.describe", args).unwrap_err();
        assert!(e.contains(wanted), "{args}: {e}");
    }
    let greeter = find(&state.edit_runtime.world, "Greeter").index;
    let args = format!(r#"{{"entity":{greeter}}}"#);
    let object = call(&mut state, "animation.describe", &args).unwrap();
    assert_eq!(
        (text(&object, "state"), text(&object, "clip")),
        ("Wait", "idle")
    );
    assert_eq!(object.get("animation_error"), None);

    let checked = call(
        &mut state,
        "animation.graph_check",
        &format!(r#"{{"path":"{GREETER}"}}"#),
    );
    let checked = checked.unwrap();
    assert_eq!(text(checked.get("values").unwrap(), "greet"), "Bool");
    let graph = r#"{"entry":0,"states":[{"name":"Wait","clip":"CLIP"}],"transitions":[]}"#;
    let args = |path: &str, clip: &str| {
        let graph = graph.replace("CLIP", clip);
        format!(r#"{{"path":"{path}","graph":{graph},"model":"{FIGURE}"}}"#)
    };
    let mut save =
        |path: &str, clip: &str| call(&mut state, "animation.graph_save", &args(path, clip));
    assert!(
        save(GREETER, "swim")
            .unwrap_err()
            .contains("no clip `swim`")
    );
    for path in [
        "../a.graph.json",
        "/a.graph.json",
        "a.json",
        "a//b.graph.json",
        ".graph.json",
    ] {
        assert!(
            save(path, "walk")
                .unwrap_err()
                .contains("no path of a graph"),
            "{path}"
        );
    }
    assert!(!project.0.join("assets").exists());
    // The file of the project takes the place of the one that the game brings along.
    let previous = save(GREETER, "walk").unwrap();
    let states = previous.get("previous").unwrap().get("states").unwrap();
    assert_eq!(states.as_array().unwrap().len(), 2);
    assert!(project.0.join("assets").join(GREETER).is_file());
    let args = format!(r#"{{"entity":{greeter}}}"#);
    let object = call(&mut state, "animation.describe", &args).unwrap();
    assert_eq!(text(&object, "clip"), "walk");
}

/// Edit, Undo, save, open again, pack and play from the archive alone.
#[test]
fn animated_objects_go_all_the_way_to_the_archive() {
    let project = Project::new("anim_pak");
    let mut state = project.open();
    let mesh = format!(r#""core.mesh_renderer":{{"mesh":"{FIGURE}"}}"#);
    let args = format!(
        r#"{{"components":{{{mesh},"core.name":{{"value":"Dancer"}},"core.transform":{{"position":[2,6,-2]}}}}}}"#
    );
    let reply = call(&mut state, "entity.spawn", &args).unwrap();
    let dancer = reply.get("entity").unwrap().as_f64().unwrap() as u32;
    let add = |state: &mut EditorState, component: &str, value: &str| {
        let args = format!(r#"{{"entity":{dancer},"component":"{component}","value":{value}}}"#);
        call(state, "component.add", &args)
    };
    add(&mut state, "anim.animator", r#"{"clip":"walk"}"#).unwrap();
    let patch = |state: &mut EditorState, field: &str, value: &str| {
        let args = format!(
            r#"{{"entity":{dancer},"component":"anim.animator","field":"{field}","value":{value}}}"#
        );
        call(state, "entity.patch", &args)
    };
    patch(&mut state, "clip", r#""greet""#).unwrap();
    patch(
        &mut state,
        "events",
        r#"[{"name":"hi","clip":"greet","phase":0.1}]"#,
    )
    .unwrap();
    assert!(
        patch(&mut state, "speed", "9")
            .unwrap_err()
            .contains("speed")
    );
    let animator = |state: &EditorState| {
        let world = &state.edit_runtime.world;
        world
            .get::<Animator>(find(world, "Dancer"))
            .unwrap()
            .clone()
    };
    assert_eq!(animator(&state).events.len(), 1);
    call(&mut state, "editor.undo", "{}").unwrap();
    call(&mut state, "editor.undo", "{}").unwrap();
    assert_eq!(
        (animator(&state).clip, animator(&state).events.len()),
        ("walk".into(), 0)
    );
    call(&mut state, "editor.redo", "{}").unwrap();
    call(&mut state, "editor.redo", "{}").unwrap();
    call(&mut state, "scene.save", "{}").unwrap();
    let mut again = project.open();
    assert_eq!(animator(&again), animator(&state));
    call(&mut again, "project.pack", "{}").unwrap();

    let run = |ctx: &mut EngineContext, game: &mut EngineRuntime| {
        let mut heard = Vec::new();
        for _ in 0..30 {
            game.step(ctx, &mut SandboxGame, 1.0 / 60.0);
            let dancer = find(&game.world, "Dancer");
            heard.extend(game.world.get::<Animator>(dancer).unwrap().fired.clone());
        }
        assert_eq!((game.problem(), ctx.asset_error()), (None, None));
        assert_eq!(heard, ["hi"]);
        let poses = ["Dancer", "Greeter", "Stroller"].map(|name| {
            let state = game
                .world
                .get::<AnimState>(find(&game.world, name))
                .unwrap();
            state.globals().to_vec()
        });
        (poses, capture_frame(ctx, game, None, SIZE, SIZE).unwrap().0)
    };
    again.enter_play(&mut SandboxGame).unwrap();
    let mut play = again.play_runtime.take().unwrap();
    let in_editor = run(&mut again.ctx, &mut play);
    let mut ctx = EngineContext::new_headless().unwrap();
    let source = GameSource::Pak(again.pak_path());
    let mut game = load_game(&mut ctx, &mut SandboxGame, &source).unwrap();
    let packed = run(&mut ctx, &mut game);
    assert!(in_editor.0 == packed.0, "poses differ");
    assert!(in_editor.1 == packed.1, "pictures differ");
}

#[test]
fn pack_refuses_an_unknown_clip() {
    let project = Project::new("anim_refused");
    let map = r#"{"joints":[{"source":"hips","target":"JOINT"}]}"#;
    project.write("good.map.json", map.replace("JOINT", "hips").as_bytes(), 0);
    project.write("bad.map.json", map.replace("JOINT", "tail").as_bytes(), 0);
    let graph = r#"{"entry":0,"states":[{"name":"A","clip":"swim"}],"transitions":[]}"#;
    project.write("swim.graph.json", graph.as_bytes(), 0);
    project.write("bad.graph.json", b"{}", 0);
    let mut state = project.open();
    call(&mut state, "project.pack", "{}").unwrap();
    for (name, component, value, wanted) in [
        ("Greeter", "anim.animator", r#"{"clip":"swim"}"#, None),
        (
            "Stroller",
            "anim.animator",
            r#"{"events":[{"name":"a","clip":"swim"}]}"#,
            Some("no clip `swim`"),
        ),
        (
            "Stroller",
            "anim.animator",
            r#"{"root_joint":"tail","root_x":true}"#,
            Some("no joint `tail`"),
        ),
        (
            "Stroller",
            "anim.locomotion",
            r#"{"falling":"swim"}"#,
            Some("no clip `swim`"),
        ),
        (
            "Stroller",
            "anim.feet",
            r#"{"feet":[{"hip":"thigh_l","knee":"shin_l","ankle":"tail"}]}"#,
            Some("no joint `tail`"),
        ),
        (
            "Greeter",
            "anim.graph",
            r#"{"graph":"swim.graph.json"}"#,
            Some("no clip `swim`"),
        ),
        (
            "Greeter",
            "anim.graph",
            r#"{"graph":"bad.graph.json"}"#,
            Some("bad.graph.json"),
        ),
        (
            "Greeter",
            "anim.graph",
            r#"{"graph":"gone.graph.json"}"#,
            Some("gone.graph.json"),
        ),
        (
            "Greeter",
            "anim.retarget",
            r#"{"source":"gone.glb","map":"good.map.json"}"#,
            Some("gone.glb"),
        ),
        (
            "Greeter",
            "anim.retarget",
            r#"{"source":"models/figure.glb","map":"bad.map.json"}"#,
            Some("tail"),
        ),
        (
            "Greeter",
            "anim.retarget",
            r#"{"source":"models/figure.glb","map":"good.map.json"}"#,
            None,
        ),
        ("CrystalBeacon", "anim.animator", "{}", Some("no skeleton")),
        (
            "Greeter",
            "anim.feet",
            r#"{"feet":[{"hip":"thigh_l","knee":"shin_l","ankle":"foot_l"}]}"#,
            Some("feet need a character"),
        ),
    ] {
        let e = find(&state.edit_runtime.world, name).index;
        let args = format!(r#"{{"entity":{e},"component":"{component}","value":{value}}}"#);
        call(&mut state, "component.add", &args).unwrap();
        let packed = call(&mut state, "project.pack", "{}");
        match (wanted, packed) {
            (None, packed) => drop(packed.unwrap_or_else(|e| panic!("{value}: {e}"))),
            (Some(wanted), packed) => {
                let e = packed.expect_err(value);
                assert!(e.contains(wanted) && e.contains(name), "{value}: {e}");
            }
        }
        call(&mut state, "editor.undo", "{}").unwrap();
    }
    call(&mut state, "project.pack", "{}").unwrap();
}
