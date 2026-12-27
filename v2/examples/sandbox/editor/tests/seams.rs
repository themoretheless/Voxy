//! Parts of the engine that know nothing of each other, all at once in the sandbox.

use std::path::Path;
use v2_animation::{AnimState, Animator, CrossFade};
use v2_assets::FilesystemSource;
use v2_ecs::{Entity, Name, Palette, TransformComponent, World};
use v2_math::{IVec3, Vec2};
use v2_runtime::{EngineContext, EngineRuntime, GameSource, InputKey, load_game, load_scene};
use v2_sandbox_game::SandboxGame;
use v2_world::BlockId;

const DT: f32 = 1.0 / 60.0;

struct Island {
    ctx: EngineContext,
    game: EngineRuntime,
}

fn find(world: &World, name: &str) -> Option<Entity> {
    let mut names = world.iter::<Name>();
    names.find(|(_, n)| n.value == name).map(|n| n.0)
}

impl Island {
    fn new() -> Self {
        let mut ctx = EngineContext::new_headless().unwrap();
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../project/assets");
        ctx.set_asset_source(Box::new(FilesystemSource::new(assets)));
        let mut game = load_game(&mut ctx, &mut SandboxGame, &GameSource::Code).unwrap();
        game.input.viewport_size = Vec2::new(800.0, 600.0);
        Self { ctx, game }
    }

    /// Somebody walks about, builds and digs, and a figure cannot make up its mind.
    fn step(&mut self, n: usize) {
        let keys = [InputKey::W, InputKey::D, InputKey::S, InputKey::A];
        for (i, key) in keys.into_iter().enumerate() {
            self.game.input.on_key(key, n / 45 % 4 == i);
        }
        self.game.input.on_key(InputKey::Space, n % 70 < 5);
        self.game.finish_streaming(&self.ctx);
        let world = &mut self.game.world;
        if let Some(fickle) = find(world, "Fickle") {
            let animator = world.get_mut::<Animator>(fickle).unwrap();
            animator.clip = ["walk", "idle", "rise"][n / 11 % 3].into();
        }
        if n.is_multiple_of(13)
            && let Some(player) = find(world, "Player")
        {
            let place = world.get::<TransformComponent>(player).unwrap();
            let at = place.position.as_vec3();
            let at = IVec3::new(at.x as i32 + 2, at.y as i32 - 2, at.z as i32);
            let block = [BlockId::BRICK, BlockId::AIR][n / 13 % 2];
            self.game.voxels.set_block(at, block);
        }
        self.game.step(&mut self.ctx, &mut SandboxGame, DT);
        self.game.input.end_step();
        assert_eq!((self.game.problem(), self.ctx.asset_error()), (None, None));
    }

    fn state(&mut self) -> (Vec<u8>, Vec<(Entity, Palette)>) {
        self.game.finish_streaming(&self.ctx);
        let poses = self.game.world.iter::<Palette>();
        let mut poses: Vec<_> = poses.map(|(e, p)| (e, p.clone())).collect();
        poses.sort_by_key(|p| p.0);
        (self.game.capture(&self.ctx).unwrap(), poses)
    }
}

/// Plays on from saves of every 37th step and compares it with the play that never stopped.
fn goes_on(mut island: Island, steps: usize, mut look: impl FnMut(&EngineRuntime)) {
    let mut states = vec![island.state()];
    for n in 0..steps {
        if n.is_multiple_of(37) {
            look(&island.game);
        }
        island.step(n);
        states.push(island.state());
    }
    let mut copy = Island::new();
    for from in (0..steps).step_by(37) {
        // The game before has just begun to load another part of its land.
        if let Some(player) = find(&copy.game.world, "Player") {
            let place = copy.game.world.get_mut::<TransformComponent>(player);
            place.unwrap().position.x += 40.0;
            copy.game.step(&mut copy.ctx, &mut SandboxGame, DT);
        }
        copy.game.restore(&mut copy.ctx, &states[from].0).unwrap();
        assert!(copy.state().0 == states[from].0, "{from}");
        for n in from..(from + 30).min(steps) {
            copy.step(n);
            let (now, wanted) = (copy.state(), &states[n + 1]);
            assert_eq!(now.1, wanted.1, "poses of step {n} from {from}");
            assert!(now.0 == wanted.0, "step {n} from {from}");
        }
    }
}

#[test]
fn figures_go_on_from_any_moment() {
    let mut island = Island::new();
    let world = &mut island.game.world;
    let greeter = find(world, "Greeter").unwrap();
    world.insert(greeter, Name::new("Fickle"));
    world.remove::<v2_animation::AnimationGraph>(greeter);
    let mut animator = Animator::new("idle");
    animator.fade = 0.4;
    world.insert(greeter, animator);
    let (mut fades, mut cuts, mut held) = (0, 0, 0);
    goes_on(island, 500, |game| {
        for (_, fade) in game.world.iter::<CrossFade>() {
            fades += 1;
            cuts += usize::from(fade.from.is_empty());
        }
        let feet = game.world.iter::<AnimState>().flat_map(|(_, s)| s.feet());
        held += feet.filter(|f| f.is_planted()).count();
    });
    assert!(fades > 5 && cuts > 3 && held > 5, "{fades} {cuts} {held}");
}

#[test]
fn a_walk_through_the_wilds_goes_on_from_any_moment() {
    let mut island = Island::new();
    load_scene(&mut island.game.world, "wilds");
    island.game.step(&mut island.ctx, &mut SandboxGame, DT);
    assert!(island.game.voxels.window().is_some());
    let mut centers = std::collections::BTreeSet::new();
    goes_on(island, 400, |game| {
        centers.insert(game.voxels.window().unwrap().center);
    });
    assert!(centers.len() > 1, "{centers:?}");
}
