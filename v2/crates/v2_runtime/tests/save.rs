//! Saves of a running game: that it goes on as if it had never stopped, and that nothing else is
//! taken for one.
use v2_audio::{AudioListener, AudioSource};
use v2_ecs::{
    Active, Entity, Inactive, MeshRenderer, Name, Parent, Reflect, TransformComponent, World,
};
use v2_math::{DVec3, IVec3, Quat, Vec2, Vec3};
use v2_physics::{
    BoxCollider, CharacterController, Joint, JointKind, MeshCollider, Mover, RigidBody,
    SphereCollider, Trigger,
};
use v2_runtime::{
    EngineContext, EngineRuntime, GamePlugin, GameSource, InputAction, InputKey, InputState,
    MouseBtn, PadControl, QuickSave, SceneDocument, SlotStore, capture_frame, load_game,
    load_scene, open_save, resume_game, save_game,
};
use v2_ui::game::{UiControl, UiElement};
use v2_world::{BlockId, VoxelWorld};

const DT: f32 = 1.0 / 60.0;

/// What the game remembers.
#[derive(Reflect, Clone, Debug, Default, PartialEq)]
#[reflect(id = "test.game", category = "Test", persist)]
struct Memory {
    step: u64,
    seed: u64,
    #[reflect(entity)]
    made: Vec<Entity>,
    jumps: u32,
    changes: u32,
}

fn place(x: f64, y: f64, z: f64) -> TransformComponent {
    TransformComponent::from_position(DVec3::new(x, y, z))
}

fn body(world: &mut World, tr: TransformComponent, half: Vec3) -> Entity {
    let e = world.spawn();
    world.insert(e, tr);
    let collider = BoxCollider {
        half_extents: half,
        is_static: false,
    };
    world.insert(e, collider);
    world.insert(e, RigidBody::default());
    e
}

/// A pile, a chain, a walker, a zone, a lift, a ground of triangles, a vehicle with parts, a door
/// with a handle, a sound behind a wall, a slider, and things that come and go.
struct Game;

impl GamePlugin for Game {
    fn name(&self) -> &'static str {
        "saves"
    }

    fn register_types(&mut self, types: &mut v2_ecs::TypeRegistry) {
        types.register::<Memory>();
    }

    fn setup_world(&mut self, world: &mut World, voxels: &mut VoxelWorld) {
        for (x, z) in (-12..12).flat_map(|x| (-12..12).map(move |z| (x, z))) {
            voxels.set_block(IVec3::new(x, -1, z), BlockId::STONE);
        }
        voxels.set_block(IVec3::new(20, 4, 20), BlockId::BRICK);
        voxels.set_block(IVec3::new(20, 4, 20), BlockId::AIR);
        let memory = world.spawn();
        world.insert(memory, Memory::default());
        for i in 0..30 {
            let (x, y) = ((i % 5) as f64 * 0.95 - 6.0, (i / 5) as f64 * 1.05 + 0.6);
            let mut tr = place(x, y, 0.1 * (i % 3) as f64);
            tr.rotation = Quat::from_axis_angle(Vec3::Y, 0.1 * i as f32);
            body(world, tr, Vec3::splat(0.5));
        }
        let mut above = None;
        for i in 0..6 {
            let e = body(
                world,
                place(4.0 + 0.5 * i as f64, 6.0, 5.0),
                Vec3::splat(0.2),
            );
            let pivot = DVec3::new(3.75 + 0.5 * i as f64, 6.0, 5.0);
            let kind = if i % 2 == 0 {
                JointKind::Point
            } else {
                JointKind::Hinge
            };
            let mut joint = Joint::connect(world, e, above, kind, pivot, Vec3::Z).unwrap();
            joint.motor_speed = 40.0;
            joint.motor_torque = 0.5;
            world.insert(e, joint);
            above = Some(e);
        }
        let player = world.spawn();
        world.insert(player, Name::new("Player"));
        world.insert(player, place(0.0, 0.85, 6.0));
        let walker = CharacterController {
            step_height: 0.4,
            ..CharacterController::default()
        };
        world.insert(player, walker);
        world.insert(player, AudioListener::default());

        let zone = world.spawn();
        world.insert(zone, place(2.0, 1.0, 6.0));
        world.insert(zone, BoxCollider::default());
        world.insert(zone, Trigger::default());

        let lift = world.spawn();
        world.insert(lift, place(-3.0, 0.3, 7.0));
        world.insert(lift, BoxCollider::default());
        let velocity = Vec3::new(0.0, 0.4, 0.2);
        world.insert(
            lift,
            Mover {
                velocity,
                turn: 20.0,
            },
        );
        body(world, place(-3.0, 1.4, 7.0), Vec3::splat(0.3));

        let ground = world.spawn();
        let mut tr = place(8.0, 0.5, -6.0);
        tr.rotation = Quat::from_axis_angle(Vec3::X, 0.2);
        tr.scale = Vec3::new(3.0, 0.5, 3.0);
        world.insert(ground, tr);
        let renderer = MeshRenderer {
            mesh: "pyramid".into(),
            ..MeshRenderer::default()
        };
        world.insert(ground, renderer);
        world.insert(ground, MeshCollider::default());
        let ball = body(world, place(8.2, 3.0, -6.0), Vec3::ONE);
        world.remove::<BoxCollider>(ball);
        let round = SphereCollider {
            radius: 0.4,
            is_static: false,
        };
        world.insert(ball, round);

        let car = body(world, place(-6.0, 1.0, -7.0), Vec3::new(1.0, 0.2, 0.5));
        world.get_mut::<RigidBody>(car).unwrap().angular_velocity = Vec3::new(0.3, 1.0, 0.1);
        for x in [-0.9, 0.9] {
            let wheel = world.spawn();
            world.insert(wheel, place(-6.0 + x, 0.7, -7.0));
            let shape = SphereCollider {
                radius: 0.25,
                is_static: false,
            };
            world.insert(wheel, shape);
            world.insert(wheel, Parent { entity: car });
        }
        let door = world.spawn();
        world.insert(door, Name::new("Door"));
        world.insert(door, place(0.0, 0.0, -9.0));
        let handle = world.spawn();
        world.insert(handle, place(0.7, 0.4, -9.0));
        world.insert(handle, Parent { entity: door });

        let wall = world.spawn();
        world.insert(wall, place(3.0, 1.0, 9.0));
        world.insert(wall, BoxCollider::default());
        let sound = world.spawn();
        let source = AudioSource {
            clip: "chime".into(),
            looping: true,
            playing: true,
            ..AudioSource::default()
        };
        world.insert(sound, source);
        world.insert(sound, place(5.0, 1.0, 11.0));
        let slider = world.spawn();
        world.insert(slider, UiElement::new(0.1, 0.1, 0.5, 0.1).acting("volume"));
        world.insert(slider, UiControl::default());
    }

    fn fixed_update(
        &mut self,
        world: &mut World,
        voxels: &mut VoxelWorld,
        i: &InputState,
        dt: f32,
    ) {
        let Some((me, memory)) = world.iter::<Memory>().next() else {
            return;
        };
        let mut memory = memory.clone();
        memory.step += 1;
        // The game notices what has changed since the last step.
        memory.changes += world.changed_since::<Name>(world.tick() - 1).len() as u32;
        memory.jumps += i.action("jump").pressed as u32;
        let mut random = |below: u64| {
            memory.seed = memory
                .seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(99);
            (memory.seed >> 33) % below
        };
        let (roll, pick, x) = (random(8), random(16) as usize, random(8) as f64);
        if roll == 0 {
            let e = body(world, place(x - 4.0, 5.0, 3.0), Vec3::splat(0.25));
            memory.made.push(e);
        } else if roll == 1 && pick < memory.made.len() {
            world.despawn(memory.made[pick]);
            if pick % 2 == 0 {
                memory.made.remove(pick);
            }
        }
        if memory.step % 40 == 0 {
            let at = IVec3::new(x as i32 - 6, -1, 0);
            let block = if roll < 4 {
                BlockId::AIR
            } else {
                BlockId::WOOD
            };
            voxels.set_block(at, block);
        }
        let walkers: Vec<Entity> = world
            .iter::<CharacterController>()
            .map(|(e, _)| e)
            .collect();
        for e in walkers {
            let cc = world.get_mut::<CharacterController>(e).unwrap();
            cc.velocity.x = i.action("move_x").value * 4.0;
            cc.velocity.z = i.action("move_z").value * 4.0;
            cc.yaw += i.mouse_delta.x * 0.01;
        }
        let named = world.iter::<Name>().find(|(_, n)| n.value == "Door");
        if let Some(door) = named.map(|(e, _)| e) {
            let tr = world.get_mut::<TransformComponent>(door).unwrap();
            tr.rotation = Quat::from_axis_angle(Vec3::Y, 0.7 * dt) * tr.rotation;
        }
        world.insert(me, memory);
    }
}

struct Run {
    ctx: EngineContext,
    game: EngineRuntime,
}

fn start() -> Run {
    let mut ctx = EngineContext::new_headless().unwrap();
    let mut game = load_game(&mut ctx, &mut Game, &GameSource::Code).unwrap();
    game.input.viewport_size = Vec2::new(800.0, 600.0);
    Run { ctx, game }
}

impl Run {
    /// Somebody plays: walks about, jumps, looks around and drags the slider.
    fn step(&mut self, n: u32) {
        let input = &mut self.game.input;
        let keys = [InputKey::W, InputKey::D, InputKey::S, InputKey::A];
        if n % 25 == 3 {
            input.on_key(keys[(n / 25 % 4) as usize], true);
        }
        if n % 25 == 20 {
            input.on_key(keys[(n / 25 % 4) as usize], false);
        }
        input.on_key(InputKey::Space, n % 50 < 12);
        input.on_pointer(Vec2::new(100.0 + (n % 90) as f32 * 3.0, 90.0));
        if n.is_multiple_of(30) || n % 30 == 17 {
            input.on_button(MouseBtn::Left, n.is_multiple_of(30));
        }
        input.on_pad(1, PadControl::LeftX, if n % 60 < 30 { 0.5 } else { 0.0 });
        // Frames of all lengths, some with two steps and some with none.
        let frame = DT * (0.3 + 0.2 * (n % 8) as f32);
        self.game.advance(&mut self.ctx, &mut Game, frame);
    }

    fn tick(&mut self) {
        self.game.step(&mut self.ctx, &mut Game, DT);
        self.game.input.end_step();
    }

    fn state(&self) -> Vec<u8> {
        self.game.capture(&self.ctx).unwrap()
    }
}

#[test]
fn play_goes_on_bit_for_bit() {
    let mut saves = Vec::new();
    let mut old = start();
    let steps = 500;
    let mut wanted = Vec::new();
    for n in 0..steps {
        if [0, 1, 37, 111, 200].contains(&n) {
            saves.push((n, old.state()));
        }
        old.step(n);
        wanted.push(old.state());
    }
    // Everything that this world is meant to try has happened.
    let world = &old.game.world;
    assert!(world.iter::<RigidBody>().any(|(_, b)| b.sleeping));
    let (_, memory) = world.iter::<Memory>().next().unwrap();
    assert!(memory.jumps > 5 && memory.made.iter().any(|e| !world.is_alive(*e)));
    for (at, save) in saves {
        // Into a game that is somewhere else.
        let mut new = start();
        for n in 0..23 {
            new.step(n + 7);
        }
        new.game.restore(&mut new.ctx, &save).unwrap();
        assert!(new.state() == save, "saved again at {at}");
        for n in at..steps {
            new.step(n);
            assert!(new.state() == wanted[n as usize], "saved at {at}, step {n}");
        }
    }
}

#[test]
fn sleeping_bodies_stay_asleep_and_wake_the_same() {
    let mut old = start();
    // Without the ground, the things that come and go keep nobody awake.
    let memory = old.game.world.iter::<Memory>().next().unwrap().0;
    old.game.world.despawn(memory);
    for _ in 0..400 {
        old.tick();
    }
    let asleep = |run: &Run| {
        let bodies = run.game.world.iter::<RigidBody>();
        bodies.filter(|(_, b)| b.sleeping).count()
    };
    let count = asleep(&old);
    assert!(count > 10, "{count}");
    let save = old.state();
    let mut new = start();
    new.game.restore(&mut new.ctx, &save).unwrap();
    for _ in 0..5 {
        new.tick();
        old.tick();
        assert_eq!(asleep(&new), count);
    }
    // The ground goes under the pile.
    for run in [&mut old, &mut new] {
        for (x, z) in (-8..0).flat_map(|x| (-2..2).map(move |z| (x, z))) {
            let at = IVec3::new(x, -1, z);
            run.game.voxels.set_block(at, BlockId::AIR);
        }
    }
    for n in 0..60 {
        old.tick();
        new.tick();
        assert!(old.state() == new.state(), "{n}");
    }
    let left = asleep(&new);
    assert!(left < count, "{left} of {count}");
}

/// A folder for saves that is gone in the end.
struct Folder(SlotStore);

impl Folder {
    fn new(name: &str) -> Self {
        let name = format!("voxy2-save-{name}-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&dir);
        Self(SlotStore::new(dir))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0.dir());
    }
}

/// A world with one object of each kind that a save has a part for.
fn small() -> Run {
    let mut run = start();
    let world = &mut run.game.world;
    let all = world.entities();
    for e in all.into_iter().skip(1) {
        world.despawn(e);
    }
    let a = body(world, place(0.0, 0.5, 0.0), Vec3::splat(0.5));
    let b = body(world, place(0.3, 1.6, 0.0), Vec3::splat(0.5));
    world.insert(a, Name::new("Box"));
    let pivot = DVec3::new(0.0, 1.0, 0.0);
    let joint = Joint::connect(world, b, Some(a), JointKind::Hinge, pivot, Vec3::Y).unwrap();
    world.insert(b, joint);
    run.game.voxels = VoxelWorld::new();
    for x in -2..2 {
        run.game
            .voxels
            .set_block(IVec3::new(x, -1, 0), BlockId::STONE);
    }
    let memory = run.game.world.iter::<Memory>().next().unwrap().0;
    run.game.world.despawn(memory);
    run.game.input.on_key(InputKey::W, true);
    (0..10).for_each(|_| run.tick());
    run
}

#[test]
fn every_damaged_byte_is_refused() {
    let mut run = small();
    let file = run.game.save(&run.ctx).unwrap();
    let now = run.state();
    let mut refuse = |bytes: &[u8], what: &str| {
        assert!(open_save(bytes).is_err(), "{what}");
        assert!(run.game.load(&mut run.ctx, bytes).is_err(), "{what}");
    };
    for i in 0..file.len() {
        let mut bad = file.clone();
        bad[i] ^= 1 << (i % 8);
        refuse(&bad, &format!("byte {i}"));
        refuse(&file[..i], &format!("cut at {i}"));
    }
    refuse(&[&file[..], &[0]].concat(), "longer");
    assert!(run.state() == now);
    run.game.load(&mut run.ctx, &file).unwrap();
    assert!(run.state() == now);

    // Even with a checksum that fits, nonsense is an error or a game that runs, and no panic.
    let state = now;
    for i in 0..state.len() {
        let mut bad = state.clone();
        for value in [bad[i] ^ 0x81, 0, 0xFF] {
            bad[i] = value;
            if run.game.restore(&mut run.ctx, &bad).is_ok() && i % 7 == 0 {
                run.tick();
            }
        }
        assert!(
            run.game.restore(&mut run.ctx, &state[..i]).is_err(),
            "cut at {i}"
        );
    }
    run.game.restore(&mut run.ctx, &state).unwrap();
    assert!(run.state() == state);
}

#[test]
fn a_save_of_another_game_is_refused() {
    let mut run = small();
    let file = run.game.save(&run.ctx).unwrap();
    let (info, _) = open_save(&file).unwrap();
    assert_eq!((info.game, info.ticks), (run.ctx.game.clone(), 10));
    assert_eq!(info.scene, "main");
    run.tick();
    let now = run.state();
    let own = run.ctx.game.clone();
    run.ctx.game.version = "0badcafe".into();
    let e = run.game.load(&mut run.ctx, &file).unwrap_err();
    assert!(e.contains("another version"), "{e}");
    run.ctx.game.name = "other".into();
    let e = run.game.load(&mut run.ctx, &file).unwrap_err();
    assert!(e.contains("`saves`"), "{e}");
    assert!(run.state() == now);
    run.ctx.game = own;
    run.game.load(&mut run.ctx, &file).unwrap();
    assert!(run.state() != now);
}

#[test]
fn a_failed_load_changes_nothing() {
    let mut run = small();
    let state = run.state();
    // A game that does not know one of the components.
    let mut other = EngineContext::new_headless().unwrap();
    struct Bare;
    impl GamePlugin for Bare {
        fn name(&self) -> &'static str {
            "saves"
        }
        fn setup_world(&mut self, world: &mut World, _: &mut VoxelWorld) {
            world.spawn();
        }
    }
    let mut game = load_game(&mut other, &mut Bare, &GameSource::Code).unwrap();
    game.restore(&mut other, &state).unwrap();
    let memory = run.game.world.spawn();
    run.game.world.insert(memory, Memory::default());
    let now = game.capture(&other).unwrap();
    let e = game.restore(&mut other, &run.state()).unwrap_err();
    assert!(e.contains("test.game"), "{e}");
    assert!(game.capture(&other).unwrap() == now);
    // The last part of a save is as important as the first one.
    let whole = run.state();
    let cut = &whole[..whole.len() - 1];
    assert!(run.game.restore(&mut run.ctx, cut).is_err());
    let longer = [&whole[..], &[0]].concat();
    assert!(run.game.restore(&mut run.ctx, &longer).is_err());
    assert!(run.state() == whole);
}

#[test]
fn voxels_come_back() {
    let mut run = small();
    let far = IVec3::new(-40, 90, 3);
    run.game.voxels.set_block(far, BlockId::GLOW_AMBER);
    run.game
        .voxels
        .set_block(IVec3::new(50, 0, 0), BlockId::WOOD);
    run.game
        .voxels
        .set_block(IVec3::new(50, 0, 0), BlockId::AIR);
    let chunks = |run: &Run| {
        let voxels = &run.game.voxels;
        let all = voxels.chunk_positions().map(|p| {
            let chunk = voxels.chunk(p).unwrap();
            (p, chunk.runs(), chunk.changed, chunk.is_empty())
        });
        all.collect::<Vec<_>>()
    };
    let (wanted, state) = (chunks(&run), run.state());
    assert!(wanted.iter().any(|c| c.3));
    run.game.voxels.set_block(far, BlockId::AIR);
    run.game
        .voxels
        .set_block(IVec3::new(0, 0, 90), BlockId::STONE);
    run.game.restore(&mut run.ctx, &state).unwrap();
    assert_eq!(chunks(&run), wanted);
}

#[test]
fn a_game_saves_and_loads_by_itself() {
    let folder = Folder::new("requests");
    let mut run = small();
    save_game(&mut run.game.world, "door");
    run.tick();
    assert!(run.game.problem().unwrap().contains("no place"));

    run.ctx.slots = Some(folder.0.clone());
    run.game.input.on_key(InputKey::Space, true);
    let count = run.game.world.entities().len();
    save_game(&mut run.game.world, "door");
    run.tick();
    // The request is gone, and what the step has seen is not in the save.
    assert_eq!(run.game.world.entities().len(), count);
    let saved = run.state();
    let file = folder.0.read("door").unwrap();
    assert!(open_save(&file).unwrap().1 == saved);

    (0..5).for_each(|_| run.tick());
    resume_game(&mut run.game.world, "nowhere");
    run.tick();
    assert!(run.game.problem().unwrap().contains("nowhere"));
    assert_eq!(run.game.clock.ticks, 18);
    resume_game(&mut run.game.world, "door");
    run.tick();
    assert_eq!(run.game.clock.ticks, 12);
    assert_eq!(run.game.problem(), None);
    // The keys of that time are nobody's now.
    assert!(!run.game.input.key_down(InputKey::W));
    assert!(!run.game.input.action("move_z").held);
}

#[test]
fn a_slot_returns_to_its_scene() {
    let folder = Folder::new("scene");
    let mut run = small();
    run.ctx.slots = Some(folder.0.clone());
    let cave = SceneDocument::capture(&World::new(), &VoxelWorld::new(), &run.ctx.types);
    run.ctx.scenes.insert("cave".into(), cave);
    run.game.save_slot(&run.ctx, "outside").unwrap();
    let outside = run.state();
    // Asked for in one step, the save has the new scene.
    save_game(&mut run.game.world, "inside");
    load_scene(&mut run.game.world, "cave");
    run.tick();
    assert_eq!((&*run.game.scene, run.game.transitions), ("cave", 1));
    run.game.load_slot(&mut run.ctx, "outside").unwrap();
    assert_eq!((&*run.game.scene, run.game.transitions), ("main", 0));
    assert!(run.state() == outside);
    run.game.load_slot(&mut run.ctx, "inside").unwrap();
    assert_eq!((&*run.game.scene, run.game.transitions), ("cave", 1));
    assert!(run.game.world.entities().is_empty());

    let infos = folder.0.list().unwrap();
    let scenes: Vec<_> = infos
        .iter()
        .map(|(n, i)| (&**n, &*i.as_ref().unwrap().scene))
        .collect();
    assert_eq!(scenes, [("inside", "cave"), ("outside", "main")]);
}

/// The actions and what is switched off belong to the world of the save, not to the one before.
#[test]
fn nothing_is_left_of_the_game_before() {
    let mut run = small();
    let world = &mut run.game.world;
    let action = world.spawn();
    world.insert(action, InputAction::new("go", "E", ""));
    let off = world.spawn();
    world.insert(off, Active { on: false });
    let below = world.spawn();
    world.insert(below, Parent { entity: off });
    run.game.input.on_key(InputKey::E, true);
    run.tick();
    let state = run.state();
    assert!(run.game.input.action("go").held);
    let mut new = start();
    new.game.restore(&mut new.ctx, &state).unwrap();
    assert!(new.state() == state);
    assert!(new.game.input.action("go").held);
    assert_eq!(new.game.world.iter::<Inactive>().count(), 2);
}

/// The blocks of both may have the same epochs.
#[test]
fn the_picture_is_that_of_the_save() {
    let mut run = small();
    let blocks = |block: BlockId| {
        let mut voxels = VoxelWorld::new();
        voxels.set_block(IVec3::ZERO, block);
        voxels
    };
    let draw = |run: &mut Run| {
        let Run { ctx, game } = run;
        capture_frame(ctx, game, None, 64, 64).unwrap().0
    };
    run.game.voxels = blocks(BlockId::GLOW_AMBER);
    let (state, wanted) = (run.state(), draw(&mut run));
    let mut other = small();
    other.game.voxels = blocks(BlockId::STONE);
    assert!(draw(&mut other) != wanted);
    other.game.restore(&mut other.ctx, &state).unwrap();
    assert!(draw(&mut other) == wanted);
}

#[test]
fn a_damaged_slot_is_not_missing() {
    let folder = Folder::new("damaged");
    let mut run = small();
    run.ctx.slots = Some(folder.0.clone());
    for name in ["b", "a"] {
        run.game.save_slot(&run.ctx, name).unwrap();
    }
    std::fs::write(folder.0.dir().join("b.v2save"), b"VX2SAVE").unwrap();
    let list = folder.0.list().unwrap();
    assert!(list[0].0 == "a" && list[0].1.is_ok());
    assert!(list[1].0 == "b" && list[1].1.is_err());
    assert!(run.game.load_slot(&mut run.ctx, "b").is_err());
    assert_eq!(folder.0.delete("b"), Ok(true));
    assert_eq!(folder.0.names().unwrap(), ["a"]);
}

#[test]
fn sounds_go_on_where_they_were() {
    let mut run = start();
    let mut out = [0.0; 960];
    for n in 0..20 {
        run.step(n);
        run.game.audio.mixer.lock().unwrap().render_stereo(&mut out);
    }
    let progress = |run: &Run| run.game.audio.mixer.lock().unwrap().progress();
    let (wanted, state) = (progress(&run), run.state());
    assert!(wanted.values().flatten().any(|p| p.0 > 1000));
    let mut new = start();
    new.game.restore(&mut new.ctx, &state).unwrap();
    assert_eq!(progress(&new), wanted);
    new.step(20);
    assert_eq!(progress(&new), wanted);
}

#[test]
fn f5_and_f6_work_in_the_window_loop() {
    let folder = Folder::new("quick");
    let mut run = small();
    let mut quick = QuickSave::new("quick");
    // Without a place for saves the player hears of it.
    assert!(quick.on_key(InputKey::F5, true, false));
    quick.run(&mut run.ctx, &mut run.game, DT);
    assert!(quick.message().unwrap().contains("no place"));
    run.ctx.slots = Some(folder.0.clone());

    let file = folder.0.dir().join("quick.v2save");
    assert!(quick.on_key(InputKey::F5, true, false));
    quick.run(&mut run.ctx, &mut run.game, DT);
    assert_eq!(quick.message(), Some("Saved"));
    let saved = run.state();
    std::fs::remove_file(&file).unwrap();
    // Held, it is not pressed again, and letting go of it is nothing.
    assert!(quick.on_key(InputKey::F5, true, true));
    assert!(quick.on_key(InputKey::F5, false, false));
    quick.run(&mut run.ctx, &mut run.game, 1.9);
    assert!(!file.exists() && quick.message().is_some());
    quick.run(&mut run.ctx, &mut run.game, 0.2);
    assert_eq!(quick.message(), None);
    assert!(!quick.on_key(InputKey::F7, true, false));

    run.game.save_slot(&run.ctx, "quick").unwrap();
    run.tick();
    quick.on_key(InputKey::F6, true, false);
    quick.run(&mut run.ctx, &mut run.game, DT);
    assert_eq!(quick.message(), Some("Restored"));
    assert!(!run.game.input.key_down(InputKey::W));
    run.game.restore(&mut run.ctx, &saved).unwrap();
    assert!(run.game.input.key_down(InputKey::W));

    std::fs::write(&file, b"torn").unwrap();
    quick.on_key(InputKey::F6, true, false);
    quick.run(&mut run.ctx, &mut run.game, DT);
    assert!(quick.message().unwrap().contains("not a save"));
    assert!(run.state() == saved);
}

/// The hand is where it is now, and not where it was when the game was saved.
#[test]
fn the_pointer_stays_where_it_is() {
    let folder = Folder::new("pointer");
    let mut run = start();
    run.ctx.slots = Some(folder.0.clone());
    let slider = run.game.world.iter::<UiControl>().next().unwrap().0;
    let place = Vec2::new(120.0, 90.0);
    let checked = |run: &Run| run.game.world.get::<UiControl>(slider).unwrap().checked;
    run.game.input.on_pointer(place);
    run.tick();
    run.game.save_slot(&run.ctx, "quick").unwrap();
    let ways: [fn(&mut Run); 2] = [
        |run| {
            let mut quick = QuickSave::new("quick");
            quick.on_key(InputKey::F6, true, false);
            quick.run(&mut run.ctx, &mut run.game, DT);
        },
        |run| {
            resume_game(&mut run.game.world, "quick");
            run.tick();
        },
    ];
    for (i, load) in ways.iter().enumerate() {
        let far = Vec2::new(700.0, 500.0);
        run.game.input.on_pointer(far);
        run.tick();
        load(&mut run);
        assert_eq!(run.game.input.mouse_pos, far, "{i}");
        for down in [true, false] {
            run.game.input.on_button(MouseBtn::Left, down);
            run.tick();
        }
        assert!(!checked(&run), "{i}");
    }
}

/// A slider that was held when the game was saved does not hang on the pointer for ever.
#[test]
fn what_was_held_in_a_save_is_let_go() {
    let folder = Folder::new("held");
    let mut run = start();
    run.ctx.slots = Some(folder.0.clone());
    let slider = run.game.world.iter::<UiControl>().next().unwrap().0;
    let control = UiControl::slider(0.5, 0.0, 1.0, 0.0);
    run.game.world.insert(slider, control);
    run.game.input.on_pointer(Vec2::new(120.0, 90.0));
    run.game.input.on_button(MouseBtn::Left, true);
    run.tick();
    save_game(&mut run.game.world, "held");
    run.tick();
    run.game.input.on_button(MouseBtn::Left, false);
    resume_game(&mut run.game.world, "held");
    run.tick();
    let value = |run: &Run| run.game.world.get::<UiControl>(slider).unwrap().value;
    let before = value(&run);
    run.game.input.on_pointer(Vec2::new(400.0, 90.0));
    run.tick();
    assert_eq!(value(&run), before);
}

/// Somebody asks for a scene or a save before the first step.
#[test]
fn what_is_asked_for_between_two_steps_is_saved_too() {
    let mut run = small();
    let cave = SceneDocument::capture(&World::new(), &VoxelWorld::new(), &run.ctx.types);
    run.ctx.scenes.insert("cave".into(), cave);
    load_scene(&mut run.game.world, "cave");
    let state = run.state();
    run.tick();
    assert_eq!(run.game.scene, "cave");
    run.game.restore(&mut run.ctx, &state).unwrap();
    run.tick();
    assert_eq!(run.game.scene, "cave");
}
