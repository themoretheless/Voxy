//! Changing from one scene of a project to another.
use std::collections::BTreeMap;
use v2_assets::AssetSource;
use v2_audio::{AudioSource, PlaySoundEvent};
use v2_ecs::{Active, Entity, Inactive, MeshRenderer, Name, Parent, TransformComponent, World};
use v2_math::{DVec3, IVec3, Quat, Vec3};
use v2_physics::{BoxCollider, RigidBody};
use v2_runtime::{
    EngineContext, EngineRuntime, GamePlugin, GameSource, InputAction, InputKey, InputState,
    LoadScene, SceneDocument, capture_frame, load_game, load_scene,
};
use v2_world::{BlockId, VoxelWorld};

/// Builds a red cube over stone and asks for a scene when it is told to.
#[derive(Default)]
struct Game {
    wants: Vec<&'static str>,
    held: Vec<bool>,
    steps_in: BTreeMap<String, u32>,
}

impl GamePlugin for Game {
    fn name(&self) -> &'static str {
        "scenes"
    }
    fn setup_world(&mut self, world: &mut World, voxels: &mut VoxelWorld) {
        let e = world.spawn();
        world.insert(e, Name::new("Home"));
        voxels.set_block(IVec3::ZERO, BlockId::STONE);
    }
    fn fixed_update(&mut self, world: &mut World, _: &mut VoxelWorld, i: &InputState, _: f32) {
        self.held.push(i.key_down(InputKey::W));
        let name = world.iter::<Name>().next().map(|(_, n)| n.value.clone());
        *self.steps_in.entry(name.unwrap_or_default()).or_default() += 1;
        for name in self.wants.drain(..) {
            load_scene(world, name);
        }
    }
}

#[derive(Debug)]
struct Files(BTreeMap<String, String>);

impl AssetSource for Files {
    fn read_bytes(&self, key: &str) -> Result<Vec<u8>, String> {
        let text = self.0.get(key).ok_or_else(|| format!("no file `{key}`"))?;
        Ok(text.clone().into_bytes())
    }
}

fn scene(ctx: &EngineContext, name: &str, block: BlockId, fill: impl Fn(&mut World)) -> String {
    let (mut world, mut voxels) = (World::new(), VoxelWorld::new());
    let e = world.spawn();
    world.insert(e, Name::new(name));
    fill(&mut world);
    voxels.set_block(IVec3::ZERO, block);
    let scene = SceneDocument::capture(&world, &voxels, &ctx.types);
    scene.to_json().unwrap()
}

fn start(files: &[(&str, String)]) -> (EngineContext, EngineRuntime, Game) {
    let (mut ctx, mut game) = (EngineContext::new_headless().unwrap(), Game::default());
    let files = files.iter().map(|(name, text)| {
        let key = v2_runtime::scene_key(name).unwrap();
        (key, text.clone())
    });
    ctx.set_asset_source(Box::new(Files(files.collect())));
    let runtime = load_game(&mut ctx, &mut game, &GameSource::Code).unwrap();
    (ctx, runtime, game)
}

fn names(runtime: &EngineRuntime) -> Vec<String> {
    let names = runtime.world.iter::<Name>();
    names.map(|(_, n)| n.value.clone()).collect()
}

const DT: f32 = 1.0 / 60.0;

#[test]
fn a_game_goes_to_another_scene_and_back() {
    let ctx = EngineContext::new_headless().unwrap();
    let cave = scene(&ctx, "Cave", BlockId::BRICK, |world| {
        // What is off in the file is off at once.
        let lamp = world.spawn();
        world.insert(lamp, Active { on: false });
        let e = world.spawn();
        world.insert(e, Parent { entity: lamp });
    });
    let (mut ctx, mut runtime, mut game) = start(&[("cave", cave)]);
    game.wants = vec!["cave"];
    let step = |ctx: &mut _, runtime: &mut EngineRuntime, game: &mut Game| {
        runtime.step(ctx, game, DT);
        (names(runtime), runtime.scene.clone(), runtime.transitions)
    };
    let cave = (vec!["Cave".to_string()], "cave".to_string(), 1);
    assert_eq!(step(&mut ctx, &mut runtime, &mut game), cave);
    assert_eq!(
        game.steps_in,
        BTreeMap::from([("Home".into(), 1)]),
        "after the step"
    );
    assert_eq!(runtime.world.iter::<Inactive>().count(), 2);
    assert_eq!(runtime.voxels.get_block(IVec3::ZERO), BlockId::BRICK);
    assert_eq!(step(&mut ctx, &mut runtime, &mut game), cave);

    // Blank names are nobody's wish, and the last one wins.
    game.wants = vec!["main", "", "  "];
    let home = (vec!["Home".to_string()], "main".to_string(), 2);
    assert_eq!(step(&mut ctx, &mut runtime, &mut game), home);
    assert_eq!(runtime.voxels.get_block(IVec3::ZERO), BlockId::STONE);
    game.wants = vec!["main", "cave"];
    assert_eq!(step(&mut ctx, &mut runtime, &mut game).2, 3);
    assert_eq!(runtime.scene, "cave");
    game.wants = vec![" "];
    assert_eq!(step(&mut ctx, &mut runtime, &mut game).2, 3);

    // An object of the game may carry the request, and lives on when nothing comes of it.
    let e = runtime.world.entities()[0];
    let (scene, carrier) = ("nowhere".to_string(), false);
    runtime.world.insert(e, LoadScene { scene, carrier });
    step(&mut ctx, &mut runtime, &mut game);
    assert!(runtime.world.is_alive(e) && !runtime.world.has::<LoadScene>(e));
}

#[test]
fn a_failed_scene_change_keeps_the_game_running() {
    let ctx = EngineContext::new_headless().unwrap();
    let good = scene(&ctx, "Cave", BlockId::BRICK, |_| {});
    let files = [
        ("torn", good[..good.len() / 2].to_string()),
        ("alien", good.replace("core.name", "core.nam")),
        ("bare", r#"{"version":1,"entities":[]}"#.to_string()),
        ("cave", good),
    ];
    let (mut ctx, mut runtime, mut game) = start(&files);
    let e = runtime.world.spawn();
    runtime.world.insert(e, TransformComponent::default());
    runtime.world.insert(e, BoxCollider::default());
    runtime.world.get_mut::<BoxCollider>(e).unwrap().is_static = false;
    runtime.world.insert(e, RigidBody::default());
    let height = |r: &EngineRuntime| r.world.get::<TransformComponent>(e).unwrap().position.y;
    for (name, why) in [
        ("torn", "torn"),
        ("alien", "core.nam"),
        ("bare", "voxels"),
        ("gone", "no file"),
        ("../cave", "letters"),
        ("a/cave", "letters"),
    ] {
        let before = height(&runtime);
        game.wants = vec![name];
        runtime.step(&mut ctx, &mut game, DT);
        assert_eq!((runtime.scene.as_str(), runtime.transitions), ("main", 0));
        assert!(runtime.problem().is_some_and(|p| p.contains(why)), "{name}");
        runtime.step(&mut ctx, &mut game, DT);
        assert!(height(&runtime) < before, "it falls on");
        let requests = runtime.world.iter::<LoadScene>().count();
        assert_eq!((requests, runtime.world.entities().len()), (0, 2));
    }
    game.wants = vec!["cave"];
    runtime.step(&mut ctx, &mut game, DT);
    assert_eq!((runtime.scene.as_str(), runtime.problem()), ("cave", None));
}

#[test]
fn held_keys_and_ticks_survive_a_change() {
    let ctx = EngineContext::new_headless().unwrap();
    let hum = |playing| AudioSource {
        clip: "chime".into(),
        playing,
        looping: true,
        ..AudioSource::default()
    };
    let cave = scene(&ctx, "Cave", BlockId::BRICK, |world| {
        let e = world.spawn();
        world.insert(e, hum(false));
    });
    let (mut ctx, mut runtime, mut game) = start(&[("cave", cave)]);
    // The same handle has a sound in both.
    let e = runtime.world.spawn();
    runtime.world.insert(e, hum(true));
    let event = runtime.world.spawn();
    let sound = PlaySoundEvent::sfx("jump", 1.0, 1.0);
    runtime.world.insert(event, sound);
    runtime.input.on_key(InputKey::W, true);
    runtime.step(&mut ctx, &mut game, DT);
    let voices = |r: &EngineRuntime| r.audio.mixer.lock().unwrap().active_voice_count();
    assert_eq!((voices(&runtime), runtime.clock.ticks), (2, 1));
    game.wants = vec!["cave"];
    runtime.step(&mut ctx, &mut game, DT);
    assert_eq!((voices(&runtime), runtime.clock.ticks), (0, 2));
    runtime.step(&mut ctx, &mut game, DT);
    assert_eq!((voices(&runtime), runtime.clock.ticks), (0, 3));
    assert_eq!(game.held, [true; 3]);

    // The change does not depend on the frame rate either.
    for rate in [24.0f32, 60.0, 144.0] {
        let before = runtime.clock.ticks;
        game.wants = vec!["main"];
        runtime.advance(&mut ctx, &mut game, 1.0 / rate);
        while runtime.clock.ticks == before {
            runtime.advance(&mut ctx, &mut game, 1.0 / rate);
        }
        assert_eq!(runtime.scene, "main", "{rate}");
    }
}

#[test]
fn equal_epochs_are_drawn_anew() {
    let ctx = EngineContext::new_headless().unwrap();
    let cave = scene(&ctx, "Cave", BlockId::GLOW_AMBER, |_| {});
    let (mut ctx, mut runtime, mut game) = start(&[("cave", cave.clone())]);
    // One more chunk, which the other scene does not have.
    runtime
        .voxels
        .set_block(IVec3::new(40, 0, 0), BlockId::STONE);
    let (_, stats) = capture_frame(&mut ctx, &mut runtime, None, 64, 64).unwrap();
    assert_eq!(stats.voxel_chunks, 2);
    game.wants = vec!["cave"];
    runtime.step(&mut ctx, &mut game, DT);
    let (seen, stats) = capture_frame(&mut ctx, &mut runtime, None, 64, 64).unwrap();
    assert_eq!(stats.voxel_chunks, 1);

    let scene = SceneDocument::from_json(&cave).unwrap();
    let mut fresh =
        EngineRuntime::from_scene(&mut ctx, &scene.entities, scene.voxels.unwrap()).unwrap();
    let (wanted, _) = capture_frame(&mut ctx, &mut fresh, None, 64, 64).unwrap();
    assert!(seen == wanted, "the picture is that of the new scene");
}

#[test]
fn children_are_carried_in_the_new_scene() {
    let ctx = EngineContext::new_headless().unwrap();
    let pair = |world: &mut World, far: f64| {
        let all: Vec<Entity> = (0..2).map(|_| world.spawn()).collect();
        for (i, &e) in all.iter().enumerate() {
            let at = DVec3::new(far * i as f64, 0.0, 0.0);
            world.insert(e, TransformComponent::from_position(at));
            world.insert(e, MeshRenderer::default());
        }
        world.insert(all[1], Parent { entity: all[0] });
    };
    // The same handles in both scenes, at different places.
    let cave = scene(&ctx, "Cave", BlockId::BRICK, |world| pair(world, 3.0));
    let (mut ctx, mut runtime, mut game) = start(&[("cave", cave)]);
    pair(&mut runtime.world, 1.0);
    runtime.step(&mut ctx, &mut game, DT);
    game.wants = vec!["cave"];
    runtime.step(&mut ctx, &mut game, DT);
    let (child, parent) = runtime
        .world
        .iter::<Parent>()
        .map(|(e, p)| (e, p.entity))
        .next()
        .unwrap();
    runtime
        .world
        .get_mut::<TransformComponent>(parent)
        .unwrap()
        .position
        .y = 5.0;
    runtime.step(&mut ctx, &mut game, DT);
    let at = runtime
        .world
        .get::<TransformComponent>(child)
        .unwrap()
        .position;
    assert_eq!(at, DVec3::new(3.0, 5.0, 0.0));
}

/// Contacts and sleep of the last scene must not reach bodies under the same handles.
#[test]
fn physics_begins_anew_in_the_new_scene() {
    let ctx = EngineContext::new_headless().unwrap();
    let cave = scene(&ctx, "Cave", BlockId::BRICK, |world| {
        for i in 0..4 {
            let e = world.spawn();
            let at = DVec3::new(0.5 + 0.1 * i as f64, 1.5 + i as f64, 0.5);
            let mut tr = TransformComponent::from_position(at);
            tr.rotation = Quat::from_axis_angle(Vec3::Y, 0.1 * i as f32);
            world.insert(e, tr);
            let collider = BoxCollider {
                half_extents: Vec3::splat(0.5),
                is_static: false,
            };
            world.insert(e, collider);
            world.insert(e, RigidBody::default());
        }
    });
    let (mut ctx, mut runtime, mut game) = start(&[("cave", cave.clone())]);
    // The second time the handles are the same as before.
    for _ in 0..2 {
        game.wants = vec!["cave"];
        (0..60).for_each(|_| runtime.step(&mut ctx, &mut game, DT));
    }
    game.wants = vec!["cave"];
    runtime.step(&mut ctx, &mut game, DT);
    let scene = SceneDocument::from_json(&cave).unwrap();
    let mut fresh =
        EngineRuntime::from_scene(&mut ctx, &scene.entities, scene.voxels.unwrap()).unwrap();
    for i in 0..60 {
        runtime.step(&mut ctx, &mut game, DT);
        fresh.step(&mut ctx, &mut game, DT);
        let places = |r: &EngineRuntime| -> Vec<(DVec3, Quat)> {
            let all = r.world.iter::<TransformComponent>();
            all.map(|(_, t)| (t.position, t.rotation)).collect()
        };
        assert_eq!(places(&runtime), places(&fresh), "{i}");
    }
}

/// As many actions in both scenes, in worlds of a different age.
#[test]
fn a_scene_brings_its_own_actions() {
    let ctx = EngineContext::new_headless().unwrap();
    let action = |keys: &'static str| {
        move |world: &mut World| {
            let e = world.spawn();
            world.insert(e, InputAction::new("go", keys, ""));
        }
    };
    let first = scene(&ctx, "First", BlockId::BRICK, action("G"));
    let second = scene(&ctx, "Second", BlockId::BRICK, action("H"));
    let (mut ctx, mut runtime, mut game) = start(&[("first", first), ("second", second)]);
    for _ in 0..20 {
        runtime.step(&mut ctx, &mut game, DT);
    }
    for (name, key) in [
        ("first", InputKey::G),
        ("second", InputKey::H),
        ("first", InputKey::G),
    ] {
        game.wants = vec![name];
        for _ in 0..3 {
            runtime.step(&mut ctx, &mut game, DT);
        }
        for pressed in [InputKey::G, InputKey::H] {
            runtime.input.on_key(pressed, true);
            assert_eq!(runtime.input.action("go").held, pressed == key, "{name}");
            runtime.input.on_key(pressed, false);
        }
    }
}

/// The physics remembers bodies, contacts and joints by their handles, and in a new scene these are
/// other objects.
#[test]
fn the_physics_starts_over_with_a_new_scene() {
    let ctx = EngineContext::new_headless().unwrap();
    let cave = scene(&ctx, "Cave", BlockId::BRICK, |world| {
        for i in 0..3 {
            let e = world.spawn();
            world.insert(
                e,
                TransformComponent::from_position(DVec3::new(i as f64, 5.0, 0.0)),
            );
            let half_extents = Vec3::splat(0.4);
            let is_static = false;
            world.insert(
                e,
                BoxCollider {
                    half_extents,
                    is_static,
                },
            );
            // Saved asleep, it stays where it is until something wakes it.
            let sleeping = i < 2;
            world.insert(
                e,
                RigidBody {
                    sleeping,
                    ..RigidBody::default()
                },
            );
        }
    });
    let (mut ctx, mut runtime, mut game) = start(&[("cave", cave)]);
    for _ in 0..3 {
        let e = runtime.world.spawn();
        runtime.world.insert(
            e,
            TransformComponent::from_position(DVec3::new(0.0, 1.5, 0.0)),
        );
        let half_extents = Vec3::splat(0.5);
        runtime.world.insert(
            e,
            BoxCollider {
                half_extents,
                is_static: false,
            },
        );
        runtime.world.insert(e, RigidBody::default());
    }
    let poses = |runtime: &EngineRuntime| {
        let all = runtime.world.iter::<RigidBody>();
        let pose = |e| *runtime.world.get::<TransformComponent>(e).unwrap();
        all.map(|(e, b)| (e, pose(e), *b)).collect::<Vec<_>>()
    };
    let mut go = |runtime: &mut EngineRuntime, wants: Vec<&'static str>| {
        game.wants = wants;
        for _ in 0..20 {
            runtime.step(&mut ctx, &mut game, DT);
        }
    };
    go(&mut runtime, vec![]);
    go(&mut runtime, vec!["cave"]);
    let (_, mut fresh, _) = start(&[]);
    // Nothing has ever moved in this one.
    fresh.physics = v2_physics::Physics::default();
    go(&mut fresh, vec!["cave"]);
    let seen = poses(&runtime);
    assert_eq!(seen, poses(&fresh));
    assert!(seen[0].2.sleeping && seen[0].1.position.y == 5.0);
    assert!(seen[2].1.position.y < 5.0);
}
