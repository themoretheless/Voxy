//! Terrain that is loaded around a viewer, its edits, its pictures and what a scene keeps of it.
use std::collections::BTreeSet;
use v2_ecs::{
    Active, Camera3D, Entity, JsonValue, Name, TransformComponent, TypeRegistry, World, parse_json,
    to_json_string,
};
use v2_math::{DVec3, IVec3, Quat, Vec3};
use v2_physics::{BoxCollider, CharacterController, RigidBody, Trigger};
use v2_render::RenderCamera;
use v2_runtime::{
    EngineContext, EngineRuntime, GamePlugin, InputState, SceneDocument, Terrain, VoxelEdit,
    capture_frame,
};
use v2_world::{BlockId, ChunkPos, SEA_LEVEL, VoxelWorld, Window};

const DT: f32 = 1.0 / 60.0;

/// Keeps every character going.
#[derive(Default)]
struct Walk {
    speed: Vec3,
}

impl GamePlugin for Walk {
    fn name(&self) -> &'static str {
        "walk"
    }
    fn setup_world(&mut self, _: &mut World, _: &mut VoxelWorld) {}
    fn fixed_update(&mut self, world: &mut World, _: &mut VoxelWorld, _: &InputState, _: f32) {
        let walkers: Vec<Entity> = world.iter::<CharacterController>().map(|w| w.0).collect();
        for e in walkers {
            let cc = world.get_mut::<CharacterController>(e).unwrap();
            (cc.velocity.x, cc.velocity.z) = (self.speed.x, self.speed.z);
        }
    }
}

struct Land {
    ctx: EngineContext,
    runtime: EngineRuntime,
    walk: Walk,
}

impl Land {
    fn new(fill: impl Fn(&mut World)) -> Self {
        let mut ctx = EngineContext::new_headless().unwrap();
        let mut runtime = EngineRuntime::new(&ctx).unwrap();
        fill(&mut runtime.world);
        runtime.start(&mut ctx);
        let walk = Walk::default();
        Self { ctx, runtime, walk }
    }

    fn step(&mut self) {
        self.runtime.step(&mut self.ctx, &mut self.walk, DT);
    }

    /// A step that waits for its terrain first.
    fn calm_step(&mut self) {
        self.runtime.finish_streaming(&self.ctx);
        self.step();
    }

    fn picture(&mut self) -> (Vec<u8>, v2_render::FrameStats) {
        capture_frame(&mut self.ctx, &mut self.runtime, None, 320, 180).unwrap()
    }

    fn text(&self) -> String {
        let EngineRuntime { world, voxels, .. } = &self.runtime;
        let scene = SceneDocument::capture(world, voxels, &self.ctx.types);
        scene.to_json().unwrap()
    }

    fn open(text: &str) -> Self {
        let mut ctx = EngineContext::new_headless().unwrap();
        let scene = SceneDocument::from_json(text).unwrap();
        let voxels = scene.voxels.unwrap();
        let runtime = EngineRuntime::from_scene(&mut ctx, &scene.entities, voxels).unwrap();
        let walk = Walk::default();
        Self { ctx, runtime, walk }
    }

    fn terrain(&self) -> &Terrain {
        self.runtime.world.iter::<Terrain>().next().unwrap().1
    }

    fn loaded(&self) -> BTreeSet<ChunkPos> {
        self.runtime.voxels.chunk_positions().collect()
    }
}

fn terrain(world: &mut World, radius: u32) -> Entity {
    let e = world.spawn();
    let height = 3;
    world.insert(
        e,
        Terrain {
            radius,
            height,
            ..Terrain::default()
        },
    );
    e
}

/// Somebody with a camera, on the ground of the default terrain.
fn walker(world: &mut World, x: i32, z: i32) -> Entity {
    let ground = Terrain::default();
    let generator = v2_world::Generator {
        seed: ground.seed,
        vegetation: ground.vegetation,
    };
    let mut voxels = VoxelWorld::new();
    let window = Window {
        generator,
        center: [x.div_euclid(16), z.div_euclid(16)],
        radius: 1,
        height: 3,
        far_radius: 0,
    };
    voxels.enter(Some(window));
    let top = (0..48)
        .rev()
        .find(|&y| voxels.is_solid(IVec3::new(x, y, z)));
    let e = world.spawn();
    let at = DVec3::new(x as f64 + 0.5, top.unwrap() as f64 + 2.0, z as f64 + 0.5);
    world.insert(e, TransformComponent::from_position(at));
    world.insert(e, CharacterController::default());
    world.insert(e, Camera3D::default());
    e
}

fn camera(world: &mut World, at: DVec3, yaw: f32, pitch: f32) -> Entity {
    let e = world.spawn();
    world.insert(
        e,
        TransformComponent {
            rotation: Quat::from_euler_yxz(yaw, pitch, 0.0),
            ..TransformComponent::from_position(at)
        },
    );
    world.insert(e, Camera3D::default());
    e
}

fn place(world: &World, e: Entity) -> DVec3 {
    world.get::<TransformComponent>(e).unwrap().position
}

/// The chunks of a window, one wider than what is drawn.
fn chunks_of(window: &Window) -> BTreeSet<ChunkPos> {
    let [x, z] = window.center;
    let r = window.radius + 1;
    let columns = (x - r..=x + r).flat_map(|x| (z - r..=z + r).map(move |z| (x, z)));
    let chunks = columns.flat_map(|(x, z)| (0..window.height).map(move |y| ChunkPos::new(x, y, z)));
    chunks.collect()
}

#[test]
fn window_follows_the_player() {
    let mut land = Land::new(|world| {
        terrain(world, 3);
        walker(world, 100, 40);
    });
    let (player, _) = (land.runtime.world.iter::<CharacterController>())
        .next()
        .unwrap();
    land.walk.speed = Vec3::new(9.0, 0.0, 0.0);
    let mut windows = BTreeSet::new();
    let start = place(&land.runtime.world, player);
    let (mut steps, mut before) = (0, start.x);
    while place(&land.runtime.world, player).x < start.x + 200.0 {
        // The machine of a test may be slower than a game, and faster than the worker.
        if steps % 8 == 0 {
            land.runtime.finish_streaming(&land.ctx);
        }
        land.step();
        steps += 1;
        assert!(
            steps < 6000,
            "stuck at {:?}",
            place(&land.runtime.world, player)
        );
        let at = place(&land.runtime.world, player);
        let window = *land.runtime.voxels.window().unwrap();
        assert_eq!(land.loaded(), chunks_of(&window));
        // Never in the ground and never below it.
        let feet = (at - DVec3::new(0.0, 0.8, 0.0)).floor();
        assert!(at.y > 1.0 && !land.runtime.voxels.is_solid(feet), "{at:?}");
        // Whoever cannot go on along a wall jumps.
        let cc = land.runtime.world.get_mut::<CharacterController>(player);
        if let Some(cc) = cc
            && cc.grounded
            && steps % 30 == 0
        {
            cc.velocity.y = 11.0;
        }
        // Around trees.
        let is_stuck = at.x - before < 0.05;
        land.walk.speed.z = if is_stuck { 4.0 } else { 0.0 };
        before = at.x;
        windows.insert(window.center);
    }
    assert!(windows.len() >= 10, "{windows:?}");
    land.runtime.finish_streaming(&land.ctx);
    let chunk = ChunkPos::from_block(place(&land.runtime.world, player).floor()).0;
    let window = land.runtime.voxels.window().unwrap();
    assert_eq!(window.center, [chunk.x, chunk.z]);
    let middle = land.terrain().center;
    assert_eq!(
        middle,
        Vec3::new(
            window.center[0] as f32 * 16.0 + 8.0,
            0.0,
            window.center[1] as f32 * 16.0 + 8.0
        )
    );
    assert!(land.terrain().ready);
}

#[test]
fn waiting_makes_it_reproducible() {
    let run = || {
        let mut land = Land::new(|world| {
            terrain(world, 1);
            walker(world, 100, 40);
        });
        land.walk.speed = Vec3::new(40.0, 0.0, 25.0);
        let (player, _) = (land.runtime.world.iter::<CharacterController>())
            .next()
            .unwrap();
        let places = (0..120).map(|_| {
            land.calm_step();
            let at = place(&land.runtime.world, player);
            [at.x, at.y, at.z].map(f64::to_bits)
        });
        places.collect::<Vec<_>>()
    };
    assert!(run() == run());
}

#[test]
fn the_viewer_can_be_another_object() {
    let mut land = Land::new(|world| {
        let e = terrain(world, 1);
        camera(world, DVec3::new(0.0, 60.0, 0.0), 0.0, 0.0);
        let far = world.spawn();
        world.insert(
            far,
            TransformComponent::from_position(DVec3::new(-500.0, 0.0, 900.0)),
        );
        world.get_mut::<Terrain>(e).unwrap().viewer = far;
    });
    assert_eq!(land.runtime.voxels.window().unwrap().center, [-32, 56]);
    // A tool looks at a place of its own.
    land.runtime.viewer = Some(DVec3::new(5000.0, 0.0, 0.0));
    land.calm_step();
    assert_eq!(land.runtime.voxels.window().unwrap().center, [312, 0]);
}

#[test]
fn nobody_is_so_far_away_that_it_breaks() {
    let mut land = Land::new(|world| {
        terrain(world, 1);
        camera(world, DVec3::new(1e13, 0.0, -1e13), 0.0, 0.0);
    });
    land.calm_step();
    let window = land.runtime.voxels.window().unwrap();
    assert!(window.center[0] > 100_000_000 && window.center[1] < -100_000_000);
    land.picture();
}

#[test]
fn a_crate_waits_for_its_ground() {
    let mut land = Land::new(|world| {
        terrain(world, 1);
        camera(world, DVec3::new(100.0, 60.0, 40.0), 0.0, 0.0);
        let e = world.spawn();
        world.insert(
            e,
            TransformComponent::from_position(DVec3::new(300.5, 45.0, 40.5)),
        );
        world.insert(e, RigidBody::default());
        world.insert(
            e,
            BoxCollider {
                is_static: false,
                ..BoxCollider::default()
            },
        );
    });
    let world = &land.runtime.world;
    let (body, _) = world.iter::<RigidBody>().next().unwrap();
    let (eye, _) = world.iter::<Camera3D>().next().unwrap();
    let start = place(world, body);
    for _ in 0..60 {
        land.calm_step();
    }
    assert_eq!(place(&land.runtime.world, body), start);
    let tr = land.runtime.world.get_mut::<TransformComponent>(eye);
    tr.unwrap().position.x = 300.0;
    for _ in 0..400 {
        land.calm_step();
    }
    let at = place(&land.runtime.world, body);
    assert!(at.y < 44.0 && at.y > 1.0, "{at:?}");
    let below = (at - DVec3::new(0.0, 0.6, 0.0)).floor();
    assert!(land.runtime.voxels.is_solid(below), "it lies on the ground");
}

#[test]
fn inactive_terrain_does_nothing_and_a_second_one_is_reported() {
    let mut land = Land::new(|world| {
        let e = terrain(world, 1);
        world.insert(e, Active { on: false });
    });
    assert!(land.runtime.voxels.window().is_none() && land.loaded().is_empty());
    assert!(land.runtime.problem().is_none());

    let (first, _) = land.runtime.world.iter::<Terrain>().next().unwrap();
    let second = terrain(&mut land.runtime.world, 2);
    land.calm_step();
    assert_eq!(land.runtime.voxels.window().unwrap().radius, 2);
    assert!(land.runtime.problem().is_none());

    land.runtime.world.insert(first, Active::default());
    land.calm_step();
    land.calm_step();
    assert_eq!(land.runtime.voxels.window().unwrap().radius, 1);
    assert!(land.runtime.problem().unwrap().contains("Terrain"));
    assert!(!land.runtime.world.get::<Terrain>(second).unwrap().ready);

    // Without any the generated land is gone, but not what somebody has built.
    let brick = IVec3::new(3, 40, 3);
    land.runtime.voxels.set_block(brick, BlockId::BRICK);
    land.runtime.world.despawn(first);
    land.runtime.world.despawn(second);
    land.calm_step();
    assert!(land.runtime.voxels.window().is_none());
    assert_eq!(land.loaded(), BTreeSet::from([ChunkPos::new(0, 2, 0)]));
    assert_eq!(land.runtime.voxels.get_block(brick), BlockId::BRICK);
}

#[test]
fn another_seed_makes_another_land_around_the_edits() {
    let mut land = Land::new(|world| {
        terrain(world, 1);
    });
    let brick = IVec3::new(3, 40, 3);
    land.runtime.voxels.set_block(brick, BlockId::BRICK);
    let ground = |land: &Land| -> Vec<BlockId> {
        let cells = (0..16 * 16).map(|i| IVec3::new(16 + i % 16, SEA_LEVEL as i32, i / 16));
        cells.map(|p| land.runtime.voxels.get_block(p)).collect()
    };
    let before = ground(&land);
    let (e, _) = land.runtime.world.iter::<Terrain>().next().unwrap();
    land.runtime.world.get_mut::<Terrain>(e).unwrap().seed = 99;
    land.calm_step();
    assert!(ground(&land) != before);
    assert_eq!(land.runtime.voxels.get_block(brick), BlockId::BRICK);
    land.runtime.world.get_mut::<Terrain>(e).unwrap().seed = Terrain::default().seed;
    land.calm_step();
    assert!(ground(&land) == before);
}

#[test]
fn gone_chunks_are_not_drawn() {
    [0, 1].into_iter().for_each(gone_chunks);
}

fn gone_chunks(far_radius: u32) {
    let look = |x: f64| {
        Land::new(|world| {
            let e = terrain(world, 2);
            world.get_mut::<Terrain>(e).unwrap().far_radius = far_radius;
            camera(world, DVec3::new(x, 50.0, 40.0), 0.6, -0.6);
        })
    };
    let (mut land, mut fresh) = (look(100.0), look(400.0));
    let first = land.picture();
    let (e, _) = land.runtime.world.iter::<Camera3D>().next().unwrap();
    let eye = |land: &mut Land, x: f64| {
        let tr = land.runtime.world.get_mut::<TransformComponent>(e);
        tr.unwrap().position.x = x;
        land.calm_step();
    };
    eye(&mut land, 400.0);
    let (seen, wanted) = (land.picture(), fresh.picture());
    assert_eq!(seen.1.voxel_chunks, wanted.1.voxel_chunks);
    assert!(
        seen.0 == wanted.0,
        "the same as if one had always been there"
    );
    assert!(
        seen.1.voxel_draws < seen.1.voxel_chunks,
        "what is behind is left out"
    );
    eye(&mut land, 100.0);
    assert!(land.picture().0 == first.0);

    // The worker has done the work, so that a picture does not have to.
    eye(&mut land, 132.0);
    assert_eq!(land.picture().1.voxel_meshed, 0);
}

#[test]
fn empty_chunks_are_meshed_once() {
    let mut land = Land::new(|_| {});
    let voxels = &mut land.runtime.voxels;
    // All air, and wholly buried.
    voxels.set_block(IVec3::new(100, 0, 0), BlockId::STONE);
    voxels.set_block(IVec3::new(100, 0, 0), BlockId::AIR);
    for i in 0..48 * 48 * 48 {
        voxels.set_block(IVec3::new(i % 48, i / 48 % 48, i / 48 / 48), BlockId::STONE);
    }
    let (_, stats) = land.picture();
    assert_eq!((stats.voxel_meshed, stats.voxel_chunks), (28, 26));
    assert_eq!(land.picture().1.voxel_meshed, 0);
    land.runtime
        .voxels
        .set_block(IVec3::new(24, 47, 24), BlockId::AIR);
    let (_, stats) = land.picture();
    assert!(
        (1..=2).contains(&stats.voxel_meshed),
        "{}",
        stats.voxel_meshed
    );
}

#[test]
fn a_scene_keeps_only_the_edits() {
    let mut land = Land::new(|world| {
        terrain(world, 2);
        camera(world, DVec3::new(100.0, 50.0, 40.0), 0.0, -0.5);
    });
    let empty = land.text();
    assert!(
        empty.contains(r#""generated": true"#) && empty.len() < 4000,
        "{empty}"
    );
    let (brick, hole) = (IVec3::new(104, 40, 44), IVec3::new(90, 0, 30));
    // The highest layer has nothing but this block, so clearing it leaves an empty chunk.
    let cleared = IVec3::new(70, 47, 40);
    land.runtime.voxels.set_block(brick, BlockId::BRICK);
    land.runtime.voxels.set_block(hole, BlockId::AIR);
    land.runtime.voxels.set_block(cleared, BlockId::STONE);
    land.runtime.voxels.set_block(cleared, BlockId::AIR);
    let text = land.text();
    let value = parse_json(&text).unwrap();
    let chunks = value.get("voxels").and_then(|v| v.get("chunks")).unwrap();
    assert_eq!(chunks.as_array().unwrap().len(), 3);

    let mut again = Land::open(&text);
    assert_eq!(again.text(), text);
    assert_eq!(again.runtime.voxels.get_block(brick), BlockId::BRICK);
    assert_eq!(again.runtime.voxels.get_block(hole), BlockId::AIR);
    let blocks = |land: &Land| -> Vec<_> {
        let voxels = &land.runtime.voxels;
        let chunks = voxels.chunk_positions();
        chunks
            .map(|p| (p, voxels.chunk(p).unwrap().runs()))
            .collect()
    };
    assert!(blocks(&land) == blocks(&again));
    assert!(land.picture().0 == again.picture().0);

    // An edit that is out of sight is saved too.
    let (e, _) = land.runtime.world.iter::<Camera3D>().next().unwrap();
    let tr = land.runtime.world.get_mut::<TransformComponent>(e);
    tr.unwrap().position.x = 900.0;
    land.calm_step();
    let far = Land::open(&land.text());
    assert_eq!(far.runtime.voxels.edited_chunks().len(), 3);

    // Whoever writes nonsense there gets to know.
    let broken = text.replace(r#""generated": true"#, r#""generated": 1"#);
    assert!(SceneDocument::from_json(&broken).is_err());
}

#[test]
fn scenes_without_terrain_are_what_they_were() {
    // Written before there was any terrain.
    let old = r#"{"version":2,"entities":[],"voxels":{"palette":["Stone","Air"],
        "chunks":[{"pos":"0 0 0","blocks":"0*1 1*4095"}]}}"#;
    let mut land = Land::open(old);
    assert!(land.runtime.voxels.window().is_none());
    assert_eq!(land.loaded().len(), 1);
    let at = |x| IVec3::new(x, 0, 0);
    assert_eq!(land.runtime.voxels.get_block(at(0)), BlockId::STONE);
    land.runtime.voxels.set_block(at(40), BlockId::STONE);
    land.runtime.voxels.set_block(at(40), BlockId::AIR);
    land.calm_step();
    let (text, old) = (parse_json(&land.text()).unwrap(), parse_json(old).unwrap());
    let voxels = |v: &JsonValue| to_json_string(v.get("voxels").unwrap());
    assert_eq!(voxels(&text), voxels(&old), "nothing is added to it");
}

/// A walker in front of a zone that fills a wall behind it.
fn with_zone(edit: VoxelEdit, more: impl Fn(&mut World, Entity)) -> (Land, Entity) {
    let mut land = Land::new(|world| {
        let e = world.spawn();
        world.insert(
            e,
            TransformComponent::from_position(DVec3::new(0.5, 1.86, 0.5)),
        );
        world.insert(e, CharacterController::default());
        let zone = world.spawn();
        let at = DVec3::new(4.0, 2.0, 0.5);
        world.insert(zone, TransformComponent::from_position(at));
        world.insert(zone, Trigger::default());
        world.insert(
            zone,
            BoxCollider {
                half_extents: Vec3::ONE,
                is_static: true,
            },
        );
        world.insert(zone, edit.clone());
        more(world, zone);
    });
    for i in 0..24 * 8 {
        let at = IVec3::new(i % 24 - 4, 0, i / 24 - 4);
        land.runtime.voxels.set_block(at, BlockId::STONE);
    }
    land.walk.speed = Vec3::new(3.0, 0.0, 0.0);
    let (player, _) = (land.runtime.world.iter::<CharacterController>())
        .next()
        .unwrap();
    (land, player)
}

fn bricks(voxels: &VoxelWorld) -> usize {
    let cells = (0..24 * 24 * 8).map(|i| IVec3::new(i % 24 - 4, 1 + i / 24 / 24, i / 24 % 24 - 12));
    let all = cells.filter(|&p| voxels.get_block(p) == BlockId::BRICK);
    all.count()
}

#[test]
fn a_zone_fills_a_box() {
    let wall = VoxelEdit {
        min: DVec3::new(8.0, 4.0, 2.0),
        max: DVec3::new(7.0, 1.0, -2.0),
        block: BlockId::BRICK.0 as u32,
    };
    let (mut land, _) = with_zone(wall.clone(), |_, _| {});
    let mut filled = Vec::new();
    for _ in 0..120 {
        land.step();
        filled.push(bricks(&land.runtime.voxels));
    }
    assert_eq!((filled[0], filled[119]), (0, 2 * 4 * 5));
    assert!(filled.iter().all(|n| [0, 40].contains(n)), "all at once");

    // Neither an inactive zone nor one that is only a component does anything.
    let (mut land, _) = with_zone(wall.clone(), |world, zone| {
        world.insert(zone, Active { on: false });
    });
    let (mut bare, _) = with_zone(wall, |world, zone| drop(world.remove::<Trigger>(zone)));
    for _ in 0..120 {
        land.step();
        bare.step();
    }
    assert_eq!(
        bricks(&land.runtime.voxels) + bricks(&bare.runtime.voxels),
        0
    );
}

#[test]
fn a_fill_over_a_player_is_refused() {
    let around = |block: BlockId| VoxelEdit {
        min: DVec3::new(-2.0, 1.0, -2.0),
        max: DVec3::new(6.0, 3.0, 2.0),
        block: block.0 as u32,
    };
    let (mut land, player) = with_zone(around(BlockId::BRICK), |_, _| {});
    // Water does not bury anybody.
    let (mut wet, _) = with_zone(around(BlockId::WATER), |_, _| {});
    // Nor does somebody who is switched off get buried.
    let (mut off, _) = with_zone(around(BlockId::BRICK), |world, zone| {
        let mut box_ = *world.get::<BoxCollider>(zone).unwrap();
        (box_.half_extents, box_.is_static) = (Vec3::splat(0.5), false);
        let (player, _) = world.iter::<CharacterController>().next().unwrap();
        world.insert(player, Active { on: false });
        let e = world.spawn();
        world.insert(
            e,
            TransformComponent::from_position(DVec3::new(4.0, 6.0, 0.5)),
        );
        world.insert(e, RigidBody::default());
        world.insert(e, box_);
    });
    let start = place(&land.runtime.world, player).x;
    for _ in 0..100 {
        land.step();
        wet.step();
        off.step();
        assert_eq!(bricks(&land.runtime.voxels), 0);
    }
    assert!(place(&land.runtime.world, player).x > start + 4.0);
    assert!(land.runtime.problem().is_none());
    assert_eq!(
        wet.runtime.voxels.get_block(IVec3::new(5, 2, 1)),
        BlockId::WATER
    );
    assert_eq!(bricks(&off.runtime.voxels), 9 * 3 * 5);
}

#[test]
fn an_impossible_fill_is_reported() {
    for (max, block, word) in [
        (DVec3::new(100.0, 100.0, 100.0), 2, "4096"),
        (DVec3::new(1.0, 1.0, 1.0), 700, "unknown block"),
        (DVec3::new(1.0, 1.0, 1.0), 70_000, "unknown block"),
    ] {
        let min = DVec3::ZERO;
        let (mut land, _) = with_zone(VoxelEdit { min, max, block }, |_, _| {});
        for _ in 0..120 {
            land.step();
        }
        let problem = land.runtime.problem().unwrap_or_default();
        assert!(problem.contains(word), "{problem}");
    }
}

#[test]
fn terrain_is_checked() {
    let types: TypeRegistry = EngineContext::new_headless().unwrap().types;
    let schema = types.json_schema("world.terrain").unwrap();
    let schema = to_json_string(&schema);
    for name in [
        "seed",
        "radius",
        "height",
        "far_radius",
        "vegetation",
        "viewer",
    ] {
        assert!(schema.contains(name), "{name}");
    }
    let mut land = Land::new(|world| {
        let e = terrain(world, 1);
        world.insert(e, Name::new("Land"));
        let (e, found) = world.iter::<Terrain>().next().unwrap();
        let found = found.clone();
        // Code can put anything there.
        world.insert(
            e,
            Terrain {
                radius: 0,
                height: 900,
                far_radius: 77,
                ..found
            },
        );
    });
    land.calm_step();
    let window = land.runtime.voxels.window().unwrap();
    assert_eq!((window.radius, window.height, window.far_radius), (1, 8, 4));
}

/// The same sea goes on in the rings: no line where one of them ends.
#[test]
fn the_sea_has_no_seams() {
    // There is nothing but water in this picture, and a window around x = 80 ends in it.
    let eye = DVec3::new(110.0, 25.0, 3.0);
    let picture = |radius: u32, far_radius: u32| {
        let mut land = Land::new(|world| {
            let e = terrain(world, radius);
            world.get_mut::<Terrain>(e).unwrap().far_radius = far_radius;
            camera(world, eye, 0.0, -1.5);
        });
        land.runtime.viewer = Some(DVec3::new(80.0, 0.0, 3.0));
        land.calm_step();
        land.picture().0
    };
    let (whole, rings) = (picture(6, 0), picture(1, 1));
    let differ = |(a, b): (&[u8], &[u8])| a.iter().zip(b).any(|(a, b)| a.abs_diff(*b) > 3);
    let pixels = whole.chunks(4).zip(rings.chunks(4));
    assert_eq!(pixels.filter(|&pair| differ(pair)).count(), 0);
}

#[test]
fn the_far_rings_have_no_hole() {
    let mut land = Land::new(|world| {
        let e = terrain(world, 2);
        world.get_mut::<Terrain>(e).unwrap().far_radius = 4;
    });
    // Across every seam, from low above the ground and from high up.
    let looks = (0..8).map(|i| (i as f32 * std::f32::consts::FRAC_PI_4, [70.0, 140.0][i % 2]));
    for (yaw, height) in looks {
        let eye = RenderCamera {
            position: DVec3::new(100.0, height, 40.0),
            rotation: Quat::from_euler_yxz(yaw, -1.1, 0.0),
            ..RenderCamera::default()
        };
        land.runtime.viewer = Some(eye.position);
        land.runtime.finish_streaming(&land.ctx);
        let world = &mut land.runtime.world;
        let old = world.iter::<Camera3D>().next().map(|c| c.0);
        old.map(|e| world.despawn(e));
        camera(world, eye.position, yaw, -1.1);
        let (picture, stats) = land.picture();
        assert!(stats.voxel_draws > 20);
        // Where there is nothing the picture is the same as that of an empty world.
        let mut nothing = Land::new(|world| {
            camera(world, eye.position, yaw, -1.1);
        });
        let (nothing, _) = nothing.picture();
        let pairs = picture.chunks(4).zip(nothing.chunks(4));
        let holes = pairs.filter(|(a, b)| a == b).count();
        assert_eq!(holes, 0, "yaw {yaw}, height {height}");
    }
}

/// Neither do single pixels of the walls below the sea come through where a ring ends.
#[test]
fn the_sea_does_not_sparkle_at_the_seams() {
    const WIDTH: usize = 1280;
    for turn in [7.0, 9.0] {
        let picture = |radius: u32, far_radius: u32| {
            let mut land = Land::new(|world| {
                let e = terrain(world, radius);
                world.get_mut::<Terrain>(e).unwrap().far_radius = far_radius;
                let eye = DVec3::new(100.0, 45.0, 40.0);
                camera(world, eye, 0.6 + turn * 0.6, -0.4);
            });
            capture_frame(&mut land.ctx, &mut land.runtime, None, WIDTH as u32, 720)
                .unwrap()
                .0
        };
        let (whole, rings) = (picture(16, 0), picture(2, 2));
        let off = |x: usize, y: usize| {
            let i = (x + WIDTH * y) * 4;
            let parts = whole[i..i + 3].iter().zip(&rings[i..i + 3]);
            parts.map(|(a, b)| a.abs_diff(*b)).max().unwrap()
        };
        let is_sea = |x: usize, y: usize| {
            let i = (x + WIDTH * y) * 4;
            let [r, g, b] = [0, 1, 2].map(|c| whole[i + c] as i32);
            b > r + 80 && b > g + 25
        };
        let inner = (1..719).flat_map(|y| (1..WIDTH - 1).map(move |x| (x, y)));
        let specks = inner.filter(|&(x, y)| {
            let mut around = (0..9)
                .filter(|i| *i != 4)
                .map(|i| (x + i % 3 - 1, y + i / 3 - 1));
            off(x, y) > 8 && around.all(|(x, y)| is_sea(x, y) && off(x, y) <= 3)
        });
        assert_eq!(specks.collect::<Vec<_>>(), [], "turn {turn}");
    }
}

#[test]
fn a_viewer_that_is_switched_off_is_not_followed() {
    let mut land = Land::new(|world| {
        let e = terrain(world, 1);
        camera(world, DVec3::new(0.0, 60.0, 0.0), 0.0, 0.0);
        let far = world.spawn();
        let at = DVec3::new(-500.0, 0.0, 900.0);
        world.insert(far, TransformComponent::from_position(at));
        world.insert(far, Active { on: false });
        world.get_mut::<Terrain>(e).unwrap().viewer = far;
    });
    let viewer = land.terrain().viewer;
    assert_eq!(land.runtime.voxels.window().unwrap().center, [0, 0]);
    land.runtime.world.insert(viewer, Active { on: true });
    land.calm_step();
    land.calm_step();
    assert_eq!(land.runtime.voxels.window().unwrap().center, [-32, 56]);
}

/// While terrain is switched off a scene still remembers what was cleared in it.
#[test]
fn switched_off_terrain_keeps_what_was_cleared() {
    let mut land = Land::new(|world| {
        let e = terrain(world, 1);
        world.get_mut::<Terrain>(e).unwrap().height = 6;
    });
    // There is nothing but this block so high up.
    let cleared = IVec3::new(5, 90, 5);
    land.runtime.voxels.set_block(cleared, BlockId::STONE);
    land.runtime.voxels.set_block(cleared, BlockId::AIR);
    let (e, _) = land.runtime.world.iter::<Terrain>().next().unwrap();
    land.runtime.world.insert(e, Active { on: false });
    land.calm_step();
    land.calm_step();
    assert!(land.runtime.voxels.window().is_none());
    assert_eq!(land.runtime.voxels.edited_chunks().len(), 1);
    let again = Land::open(&land.text());
    assert_eq!(again.runtime.voxels.edited_chunks().len(), 1);
}

#[test]
fn chunks_beyond_all_coordinates_are_refused() {
    let scene = |pos: &str| {
        let text = r#"{"version":2,"entities":[],"voxels":{"palette":["Stone"],
            "chunks":[{"pos":"POS","blocks":"0*4096"}]}}"#;
        SceneDocument::from_json(&text.replace("POS", pos)).map(|scene| scene.to_json())
    };
    for pos in ["134217726 0 0", "0 -134217726 0"] {
        let text = scene(pos).unwrap().unwrap();
        Land::open(&text).picture();
    }
    for pos in ["134217727 0 0", "0 2147483647 0", "0 0 -2147483648"] {
        assert!(scene(pos).unwrap_err().contains(pos), "{pos}");
    }
}
