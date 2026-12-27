//! What stands between the listener and a sound, and how sounds get into the game.

use std::fs;
use v2_assets::{AudioClip, FilesystemSource, Generator, encode_wav_adpcm, encode_wav_pcm16};
use v2_audio::{AudioListener, AudioSource, Occlusion, Sound};
use v2_ecs::{Entity, Parent, TransformComponent, World};
use v2_math::{DVec3, IVec3, Vec3};
use v2_physics::{BoxCollider, MeshCollider, RigidBody, SphereCollider, Trigger};
use v2_runtime::{EngineContext, EngineRuntime, GamePlugin, GameSource, load_game};
use v2_world::{BlockId, VoxelWorld};

const EAR: DVec3 = DVec3::new(0.5, 5.5, 0.5);
const DT: f32 = 1.0 / 60.0;

struct Quiet;

impl GamePlugin for Quiet {
    fn name(&self) -> &'static str {
        "Quiet"
    }

    fn setup_world(&mut self, world: &mut World, _: &mut VoxelWorld) {
        let e = put(world, EAR);
        world.insert(e, AudioListener::default());
    }

    fn generated_assets(&self) -> Vec<(&'static str, Generator)> {
        vec![("made.wav", || encode_wav_pcm16(&tone(0.5)))]
    }
}

fn put(world: &mut World, at: DVec3) -> Entity {
    let e = world.spawn();
    world.insert(e, TransformComponent::from_position(at));
    e
}

fn tone(seconds: f32) -> AudioClip {
    let frames = (seconds * 8_000.0) as usize;
    AudioClip {
        sample_rate: 8_000,
        channels: 1,
        samples: (0..frames).map(|i| (i as f32 * 0.3).sin() * 0.4).collect(),
    }
}

struct Stage {
    ctx: EngineContext,
    runtime: EngineRuntime,
    listener: Entity,
}

impl Stage {
    fn new() -> Self {
        let mut ctx = EngineContext::new_headless().unwrap();
        let runtime = load_game(&mut ctx, &mut Quiet, &GameSource::Code).unwrap();
        let listener = runtime.world.iter::<AudioListener>().next().unwrap().0;
        Self {
            ctx,
            runtime,
            listener,
        }
    }

    fn world(&mut self) -> &mut World {
        &mut self.runtime.world
    }

    fn source(&mut self, at: DVec3) -> Entity {
        let e = put(self.world(), at);
        let source = AudioSource {
            looping: true,
            playing: true,
            max_distance: 100.0,
            ..AudioSource::default()
        };
        self.world().insert(e, source);
        e
    }

    /// Thin and wide, across the X axis.
    fn wall(&mut self, x: f64) -> Entity {
        let e = put(self.world(), DVec3::new(x, 5.5, 0.5));
        let half_extents = Vec3::new(0.1, 2.0, 2.0);
        let is_static = true;
        let collider = BoxCollider {
            half_extents,
            is_static,
        };
        self.world().insert(e, collider);
        e
    }

    fn step(&mut self) {
        self.runtime.step(&mut self.ctx, &mut Quiet, DT);
    }

    fn occlusion(&mut self, e: Entity) -> f32 {
        self.step();
        self.runtime.world.get::<Occlusion>(e).unwrap().0
    }
}

#[test]
fn each_wall_halves_a_sound() {
    let mut stage = Stage::new();
    let e = stage.source(DVec3::new(20.5, 5.5, 0.5));
    assert_eq!(stage.occlusion(e), 1.0);
    for (i, gain) in [0.5, 0.25, 0.125, 0.0625, 0.0625].into_iter().enumerate() {
        let wall = stage.wall(4.0 + i as f64 * 2.0);
        // It need not be hit in the middle.
        let tr = stage.world().get_mut::<TransformComponent>(wall);
        tr.unwrap().position.y += 1.9;
        assert_eq!(stage.occlusion(e), gain);
    }
    // Next to the way, behind the source and behind the listener.
    let e = stage.source(DVec3::new(3.0, 5.5, 0.5));
    let beside = stage.wall(2.0);
    stage.wall(3.5);
    stage.wall(-1.0);
    assert_eq!(stage.occlusion(e), 0.5);
    let tr = stage.world().get_mut::<TransformComponent>(beside);
    tr.unwrap().position.y = 9.0;
    assert_eq!(stage.occlusion(e), 1.0);
}

#[test]
fn every_kind_of_collider_is_in_the_way_but_zones() {
    let mut stage = Stage::new();
    let e = stage.source(DVec3::new(8.5, 5.5, 0.5));
    let ball = put(stage.world(), DVec3::new(3.0, 5.5, 0.5));
    stage.world().insert(ball, SphereCollider::default());
    assert_eq!(stage.occlusion(e), 0.5);
    let mesh = put(stage.world(), DVec3::new(6.0, 5.5, 0.5));
    let collider = MeshCollider {
        mesh: "cube".into(),
        two_sided: false,
    };
    stage.world().insert(mesh, collider);
    assert_eq!(stage.occlusion(e), 0.25);
    let zone = stage.wall(4.5);
    assert_eq!(stage.occlusion(e), 0.125);
    stage.world().insert(zone, Trigger::default());
    assert_eq!(stage.occlusion(e), 0.25);
}

#[test]
fn blocks_cost_18_db_each() {
    let mut stage = Stage::new();
    let e = stage.source(DVec3::new(9.5, 5.5, 0.5));
    let set = |stage: &mut Stage, x: i32, block| {
        stage.runtime.voxels.set_block(IVec3::new(x, 5, 0), block);
    };
    // Those that hold the ends do not count.
    set(&mut stage, 0, BlockId::STONE);
    set(&mut stage, 9, BlockId::STONE);
    assert_eq!(stage.occlusion(e), 1.0);
    for (x, blocks) in [(3, 1), (4, 2), (7, 3)] {
        set(&mut stage, x, BlockId::STONE);
        let decibels = 20.0 * stage.occlusion(e).log10();
        assert!((decibels + 18.0 * blocks as f32).abs() < 1e-2, "{decibels}");
    }
    set(&mut stage, 3, BlockId::AIR);
    set(&mut stage, 4, BlockId::AIR);
    // The more effective of a wall and a block counts.
    stage.wall(2.0);
    let gain = stage.occlusion(e);
    assert!((gain - 0.125_9).abs() < 1e-3, "{gain}");
}

#[test]
fn own_collider_does_not_block() {
    let mut stage = Stage::new();
    let e = stage.source(DVec3::new(6.5, 5.5, 0.5));
    let (small, is_static) = (Vec3::splat(0.3), true);
    let own = BoxCollider {
        half_extents: small,
        is_static,
    };
    stage.world().insert(e, own);
    assert_eq!(stage.occlusion(e), 1.0);
    // A box around the source and one around the listener.
    for at in [6.0, 0.0] {
        let e = put(stage.world(), DVec3::new(at, 5.5, 0.5));
        stage.world().insert(
            e,
            SphereCollider {
                radius: 1.5,
                is_static,
            },
        );
    }
    assert_eq!(stage.occlusion(e), 1.0);

    // A mesh has no inside, so there the owner counts.
    let mut stage = Stage::new();
    let e = stage.source(DVec3::new(6.5, 5.5, 0.5));
    let collider = MeshCollider {
        mesh: "cube".into(),
        two_sided: true,
    };
    stage.world().insert(e, collider);
    assert_eq!(stage.occlusion(e), 1.0);

    // The parts of the body that the source belongs to.
    let mut stage = Stage::new();
    let body = stage.wall(5.0);
    stage
        .world()
        .get_mut::<BoxCollider>(body)
        .unwrap()
        .is_static = false;
    stage.world().insert(body, RigidBody::default());
    let e = stage.source(DVec3::new(6.5, 5.5, 0.5));
    assert!(stage.occlusion(e) < 1.0);
    stage.world().insert(e, Parent { entity: body });
    stage.world().insert(e, own);
    assert_eq!(stage.occlusion(e), 1.0);
}

#[test]
fn a_few_sources_are_looked_for_in_each_step() {
    let mut stage = Stage::new();
    let sources: Vec<_> = (0..40)
        .map(|i| stage.source(DVec3::new(50.0 - i as f64, 5.5, 0.5)))
        .collect();
    let known = |stage: &Stage| {
        let is_known = |&&e: &&Entity| stage.runtime.world.has::<Occlusion>(e);
        sources.iter().filter(is_known).count()
    };
    stage.step();
    assert_eq!(known(&stage), 16);
    let world = &stage.runtime.world;
    let nearest = sources.iter().rev().take(16);
    assert!(nearest.into_iter().all(|&e| world.has::<Occlusion>(e)));
    stage.step();
    assert_eq!(known(&stage), 32);
    stage.step();
    assert_eq!(known(&stage), 40);
    // Whoever has waited longest is next, so a new wall is noticed by all in three steps.
    stage.wall(3.0);
    (0..3).for_each(|_| stage.step());
    for &e in &sources {
        assert_eq!(
            stage.runtime.world.get::<Occlusion>(e),
            Some(&Occlusion(0.5))
        );
    }
}

#[test]
fn only_what_can_be_heard_is_looked_for() {
    let mut stage = Stage::new();
    let quiet = |stage: &mut Stage, change: fn(&mut AudioSource)| {
        let e = stage.source(DVec3::new(6.5, 5.5, 0.5));
        change(stage.world().get_mut::<AudioSource>(e).unwrap());
        e
    };
    let all = [
        quiet(&mut stage, |s| s.playing = false),
        quiet(&mut stage, |s| s.spatial = false),
        quiet(&mut stage, |s| s.max_distance = 5.0),
        quiet(&mut stage, |s| s.gain = 0.0),
    ];
    stage.step();
    assert!(
        all.iter()
            .all(|&e| !stage.runtime.world.has::<Occlusion>(e))
    );
    let e = stage.source(DVec3::new(6.5, 5.5, 0.5));
    let listener = stage.listener;
    let ears = stage.world().get_mut::<AudioListener>(listener);
    ears.unwrap().occlusion = false;
    stage.step();
    assert!(!stage.runtime.world.has::<Occlusion>(e));
}

#[test]
fn a_wall_is_heard_in_the_game() {
    let mut stage = Stage::new();
    let e = stage.source(DVec3::new(0.5, 5.5, -3.5));
    stage.world().get_mut::<AudioSource>(e).unwrap().clip = "made.wav".into();
    let level = |stage: &mut Stage| {
        let mut out = vec![0.0; 2 * 735];
        (0..20).for_each(|_| {
            stage.step();
            let mut mixer = stage.runtime.audio.mixer.lock().unwrap();
            mixer.render_stereo(&mut out);
        });
        out.iter().map(|x| x * x).sum::<f32>().sqrt()
    };
    let open = level(&mut stage);
    assert!(open > 0.1, "a file that the game makes itself");
    let wall = put(stage.world(), DVec3::new(0.5, 5.5, -1.5));
    stage.world().insert(wall, SphereCollider::default());
    let muffled = level(&mut stage) / open;
    // Speeds are measured in the time that the game counts in.
    stage.runtime.step(&mut stage.ctx, &mut Quiet, 0.05);
    assert_eq!(stage.runtime.audio.mixer.lock().unwrap().step_seconds, 0.05);
    assert!((0.4..0.55).contains(&muffled), "{muffled}");
}

#[test]
fn long_sounds_are_read_while_they_play() {
    let dir = std::env::temp_dir().join(format!("voxy_v2_long_{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let write = |name: &str, seconds| {
        // A new file, as an editor for sounds would write it.
        fs::write(dir.join("new"), encode_wav_adpcm(&tone(seconds))).unwrap();
        fs::rename(dir.join("new"), dir.join(name)).unwrap();
    };
    write("short.wav", 0.5);
    write("jingle.wav", 3.0);
    write("music.wav", 11.0);
    let mut stage = Stage::new();
    let files = FilesystemSource::new(&dir);
    stage.ctx.set_asset_source(Box::new(files));
    let e = stage.source(EAR);
    let is_loaded = |stage: &mut Stage, clip: &str, stream: bool| {
        let source = stage.world().get_mut::<AudioSource>(e).unwrap();
        (source.clip, source.stream) = (clip.into(), stream);
        stage.step();
        assert_eq!(stage.ctx.asset_error(), None);
        let mixer = stage.runtime.audio.mixer.lock().unwrap();
        mixer.clip(clip).unwrap().is_loaded()
    };
    assert!(is_loaded(&mut stage, "short.wav", true), "not worth it");
    assert!(is_loaded(&mut stage, "jingle.wav", false));
    assert!(!is_loaded(&mut stage, "jingle.wav", true));
    // Whoever does not care gets what there is, also when the file changes.
    assert!(!is_loaded(&mut stage, "jingle.wav", false));
    write("jingle.wav", 4.0);
    stage.ctx.poll_assets();
    assert!(!is_loaded(&mut stage, "jingle.wav", false));
    assert!(!is_loaded(&mut stage, "music.wav", false));

    let same = |stage: &Stage, old: &Sound| {
        let mixer = stage.runtime.audio.mixer.lock().unwrap();
        mixer.clip("music.wav").unwrap().is_same(old)
    };
    let sound = |stage: &Stage| {
        let mixer = stage.runtime.audio.mixer.lock().unwrap();
        mixer.clip("music.wav").unwrap().clone()
    };
    let old = sound(&stage);
    stage.ctx.poll_assets();
    stage.step();
    assert!(same(&stage, &old));
    write("music.wav", 12.0);
    stage.ctx.poll_assets();
    stage.step();
    assert!(!same(&stage, &old));
    assert_eq!(sound(&stage).seconds().round(), 12.0);
    // A broken one is reported and the last good one stays.
    let old = sound(&stage);
    fs::write(dir.join("new"), "noise").unwrap();
    fs::rename(dir.join("new"), dir.join("music.wav")).unwrap();
    stage.ctx.poll_assets();
    stage.step();
    assert!(stage.ctx.asset_error().unwrap().contains("music.wav"));
    assert!(same(&stage, &old));
    fs::remove_dir_all(&dir).unwrap();
}
