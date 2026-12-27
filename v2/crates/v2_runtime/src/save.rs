//! A running game as bytes. Put back, it goes on as if it had never stopped.

use crate::carry::Carrier;
use crate::decals::{MarkOf, marks};
use crate::hearing::Hearing;
use crate::input::Held;
use crate::runtime::sync_colliders;
use crate::scenes::{LoadScene, pack_requests, request, unpack_requests};
use crate::{EngineContext, EngineRuntime, FixedClock, InputState};
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};
use v2_animation::AnimState;
use v2_assets::crc32;
use v2_audio::{Occlusion, Progress};
use v2_ecs::{Entity, Pack, Packer, Unpacker, World};
use v2_physics::Physics;
use v2_ui::game::UiPlayer;
use v2_world::{BlockRegistry, ChunkPos, Generator, SavedChunk, VoxelState, VoxelWorld, Window};

const MAGIC: &[u8; 8] = b"VX2SAVE\0";
const VERSION: u32 = 1;
const DAMAGED: &str = "the save is damaged";

/// What a save has to have in common with the game that reads it.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GameKey {
    pub name: String,
    /// Changes with any file of the game.
    pub version: String,
}

v2_ecs::pack!(GameKey { name, version });

impl GameKey {
    pub fn new(name: &str, version: &str) -> Self {
        let (name, version) = (name.into(), version.into());
        Self { name, version }
    }
}

/// What a save tells without being loaded.
#[derive(Clone, Debug, PartialEq)]
pub struct SaveInfo {
    /// Milliseconds since 1970.
    pub saved_at: u64,
    pub game: GameKey,
    pub scene: String,
    pub ticks: u64,
}

v2_ecs::pack!(SaveInfo {
    saved_at,
    game,
    scene,
    ticks
});

/// Asks for a save in this slot at the end of the step, see `save_game`.
#[derive(Clone, Debug)]
pub struct SaveGame {
    pub slot: String,
    /// The object exists only for this request.
    pub carrier: bool,
}

/// Asks the game to go on from this slot after the step, see `resume_game`.
#[derive(Clone, Debug)]
pub struct LoadGame {
    pub slot: String,
    pub carrier: bool,
}

request!(SaveGame, slot);
request!(LoadGame, slot);

/// Saves the game as it is after this step and after a change of the scene in it.
pub fn save_game(world: &mut World, slot: impl Into<String>) {
    let (e, slot, carrier) = (world.spawn(), slot.into(), true);
    world.insert(e, SaveGame { slot, carrier });
}

/// Lets the game go on from a save after this step.
pub fn resume_game(world: &mut World, slot: impl Into<String>) {
    let (e, slot, carrier) = (world.spawn(), slot.into(), true);
    world.insert(e, LoadGame { slot, carrier });
}

/// Checks a save as a whole and splits it into what it tells and the state of the game.
pub fn open_save(file: &[u8]) -> Result<(SaveInfo, &[u8]), String> {
    let rest = file.strip_prefix(MAGIC).ok_or("this is not a save")?;
    let (version, rest) = rest.split_first_chunk().ok_or(DAMAGED)?;
    let version = u32::from_le_bytes(*version);
    if version != VERSION {
        return Err(format!("the save has version {version} and not {VERSION}"));
    }
    let (size, rest) = rest.split_first_chunk().ok_or(DAMAGED)?;
    let (crc, rest) = rest.split_first_chunk().ok_or(DAMAGED)?;
    let is_whole = u64::from_le_bytes(*size) == rest.len() as u64;
    if !is_whole || u32::from_le_bytes(*crc) != crc32(rest) {
        return Err(DAMAGED.into());
    }
    let mut from = Unpacker::new(rest);
    let info = from.read().ok_or(DAMAGED)?;
    Ok((info, from.rest()))
}

fn pack_voxels(voxels: &VoxelWorld, to: &mut Packer) -> Result<(), String> {
    let VoxelState {
        window,
        clock,
        chunks,
    } = voxels.state();
    let window = window.map(|w| {
        let Window {
            generator: Generator { seed, vegetation },
            center,
            radius,
            height,
            far_radius,
        } = w;
        let sizes = [center[0], center[1], radius, height, far_radius];
        (seed, vegetation, sizes.map(i64::from))
    });
    (window, clock).pack(to);
    chunks.len().pack(to);
    for SavedChunk { pos, changed, runs } in chunks {
        // An empty chunk counts too: what sleeps next to it remembers when it was changed.
        ([pos.x, pos.y, pos.z].map(i64::from), changed).pack(to);
        runs.len().pack(to);
        for (id, count) in runs {
            if !voxels.blocks.contains(id) {
                return Err(format!("chunk {pos:?} contains unknown block id {}", id.0));
            }
            to.text(voxels.blocks.get(id).name);
            count.pack(to);
        }
    }
    Ok(())
}

fn narrow<const N: usize>(wide: [i64; N]) -> Option<[i32; N]> {
    let all = wide.map(i32::try_from);
    all.iter()
        .all(Result::is_ok)
        .then(|| all.map(Result::unwrap_or_default))
}

fn unpack_voxels(from: &mut Unpacker) -> Result<VoxelWorld, String> {
    let blocks = BlockRegistry::with_defaults();
    type Land = (u64, bool, [i64; 5]);
    let (land, clock): (Option<Land>, u64) = from.read().ok_or(DAMAGED)?;
    let window = land.map(|(seed, vegetation, sizes)| {
        let [x, z, radius, height, far_radius] = narrow(sizes).ok_or(DAMAGED)?;
        Ok::<_, String>(Window {
            generator: Generator { seed, vegetation },
            center: [x, z],
            radius,
            height,
            far_radius,
        })
    });
    let mut chunks = Vec::new();
    for _ in 0..from.read::<usize>().ok_or(DAMAGED)? {
        type Runs = Vec<(String, u32)>;
        let chunk: ([i64; 3], u64, Runs) = from.read().ok_or(DAMAGED)?;
        let (pos, changed, runs) = chunk;
        let [x, y, z] = narrow(pos).ok_or(DAMAGED)?;
        let run = |(name, count): (String, u32)| {
            let id = blocks.find(&name);
            Ok((id.ok_or_else(|| format!("unknown block `{name}`"))?, count))
        };
        chunks.push(SavedChunk {
            pos: ChunkPos::new(x, y, z),
            changed,
            runs: runs.into_iter().map(run).collect::<Result<_, String>>()?,
        });
    }
    VoxelWorld::from_state(VoxelState {
        window: window.transpose()?,
        clock,
        chunks,
    })
}

impl EngineRuntime {
    /// The whole state of the game between two steps. It is the same for the same state.
    pub fn capture(&self, ctx: &EngineContext) -> Result<Vec<u8>, String> {
        self.capture_with(ctx, &self.input)
    }

    fn capture_with(&self, ctx: &EngineContext, input: &InputState) -> Result<Vec<u8>, String> {
        // Whatever is new in the runtime has to be thought of here.
        let Self {
            world,
            voxels,
            physics,
            renderer: _,
            audio,
            input: _,
            clock,
            last_stats: _,
            scene,
            transitions,
            carrier,
            problems: _,
            mixer_clips: _,
            hearing,
            // It makes what the window asks for, and that is saved with the blocks.
            terrain: _,
            viewer: _,
            player,
            painter: _,
            recorder: _,
        } = self;
        let mut to = Packer::default();
        to.text(scene);
        transitions.pack(&mut to);
        clock.pack(&mut to);
        world.pack(&ctx.types, &mut to);
        // Somebody may have asked between two steps.
        pack_requests::<LoadScene>(world, &mut to);
        pack_requests::<SaveGame>(world, &mut to);
        pack_requests::<LoadGame>(world, &mut to);
        pack_voxels(voxels, &mut to)?;
        physics.pack(&mut to);
        carrier.pack(&mut to);
        hearing.pack(&mut to);
        player.pack(&mut to);
        let heard: Vec<_> = world.iter::<Occlusion>().map(|(e, o)| (e, o.0)).collect();
        heard.pack(&mut to);
        marks(world).pack(&mut to);
        let mut poses: Vec<_> = world.iter::<AnimState>().collect();
        poses.sort_unstable_by_key(|(e, _)| *e);
        poses.len().pack(&mut to);
        for (entity, pose) in poses {
            entity.pack(&mut to);
            pose.pack(&mut to);
        }
        let mixer = audio.mixer.lock().map_err(|e| e.to_string())?;
        mixer.progress().pack(&mut to);
        drop(mixer);
        input.held().pack(&mut to);
        Ok(to.finish())
    }

    /// Puts back what `capture` gave. When it fails, the running game is as it was.
    pub fn restore(&mut self, ctx: &mut EngineContext, state: &[u8]) -> Result<(), String> {
        let mut from = Unpacker::new(state);
        let scene: String = from.read().ok_or(DAMAGED)?;
        let (transitions, clock): (u64, FixedClock) = from.read().ok_or(DAMAGED)?;
        let mut world = World::unpack(&ctx.types, &mut from)?;
        unpack_requests::<LoadScene>(&mut world, &mut from).ok_or(DAMAGED)?;
        unpack_requests::<SaveGame>(&mut world, &mut from).ok_or(DAMAGED)?;
        unpack_requests::<LoadGame>(&mut world, &mut from).ok_or(DAMAGED)?;
        let voxels = unpack_voxels(&mut from)?;
        world.sync_active();
        sync_colliders(&mut world, ctx);
        let physics = Physics::unpack(&mut from, &world).ok_or(DAMAGED)?;
        type Rest = (
            (Carrier, Hearing, UiPlayer),
            Vec<(Entity, f32)>,
            Vec<(Entity, MarkOf)>,
            Vec<(Entity, AnimState)>,
        );
        let rest: Rest = from.read().ok_or(DAMAGED)?;
        let ((carrier, hearing, player), heard, marks, poses) = rest;
        let sounds: (BTreeMap<Entity, Progress>, Held) = from.read().ok_or(DAMAGED)?;
        let (sounds, held) = sounds;
        if !from.is_done() || !clock.is_sound() || !carrier.is_sound(&world) {
            return Err(DAMAGED.into());
        }
        for (entity, gain) in heard {
            world.insert(entity, Occlusion(gain));
        }
        for (entity, mark) in marks {
            world.insert(entity, mark);
        }
        for (entity, pose) in poses {
            world.insert(entity, pose);
        }

        // Nothing can fail any more.
        (self.world, self.voxels, self.physics) = (world, voxels, physics);
        (self.scene, self.transitions, self.clock) = (scene, transitions, clock);
        (self.carrier, self.hearing, self.player) = (carrier, hearing, player);
        self.input.start_over(&self.world);
        self.input.hold(held);
        self.stop_streaming();
        self.renderer.forget_voxels();
        if let Ok(mut mixer) = self.audio.mixer.lock() {
            mixer.start_over();
            mixer.resume(sounds);
        }
        self.problems.clear();
        if let Some(recorder) = &mut self.recorder {
            recorder.stop("a save was loaded");
        }
        Ok(())
    }

    /// The state as a file that knows its game.
    pub fn save(&self, ctx: &EngineContext) -> Result<Vec<u8>, String> {
        self.save_with(ctx, &self.input)
    }

    fn save_with(&self, ctx: &EngineContext, input: &InputState) -> Result<Vec<u8>, String> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let info = SaveInfo {
            saved_at: now.map_or(0, |now| now.as_millis() as u64),
            game: ctx.game.clone(),
            scene: self.scene.clone(),
            ticks: self.clock.ticks,
        };
        let mut rest = Packer::default();
        info.pack(&mut rest);
        let mut rest = rest.finish();
        rest.extend(self.capture_with(ctx, input)?);
        let mut file = MAGIC.to_vec();
        file.extend(VERSION.to_le_bytes());
        file.extend((rest.len() as u64).to_le_bytes());
        file.extend(crc32(&rest).to_le_bytes());
        file.extend(rest);
        Ok(file)
    }

    /// Goes on from a file. When it fails, the running game is as it was.
    pub fn load(&mut self, ctx: &mut EngineContext, file: &[u8]) -> Result<(), String> {
        let (info, state) = open_save(file)?;
        if info.game.name != ctx.game.name {
            return Err(format!("the save belongs to `{}`", info.game.name));
        }
        if info.game != ctx.game {
            return Err("the save was made by another version of the game".into());
        }
        self.restore(ctx, state)
    }

    pub fn save_slot(&self, ctx: &EngineContext, slot: &str) -> Result<(), String> {
        store(ctx)?.write(slot, &self.save(ctx)?)
    }

    pub fn load_slot(&mut self, ctx: &mut EngineContext, slot: &str) -> Result<(), String> {
        let file = store(ctx)?.read(slot)?;
        self.load(ctx, &file)
    }

    /// The same for a player who sits there now: nobody holds the keys of that time any more, and
    /// the pointer stays where it is.
    pub fn resume_slot(&mut self, ctx: &mut EngineContext, slot: &str) -> Result<(), String> {
        let pointer = self.input.pointer();
        self.load_slot(ctx, slot)?;
        self.input.release_all();
        self.player.let_go();
        if let Some(at) = pointer {
            self.input.on_pointer(at);
        }
        Ok(())
    }

    /// Does what the requests of a step want. Of several saves to load the last one counts.
    pub(crate) fn serve(
        &mut self,
        ctx: &mut EngineContext,
        saves: Vec<SaveGame>,
        loads: Vec<LoadGame>,
    ) {
        for SaveGame { slot, .. } in saves {
            // The step is not quite over: what it has seen is not news for the next one.
            let mut input = self.input.clone();
            input.end_step();
            let file = self.save_with(ctx, &input);
            let done = file.and_then(|file| store(ctx)?.write(&slot, &file));
            if let Err(e) = done {
                self.report(format!("save `{slot}`: {e}"));
            }
        }
        if let Some(LoadGame { slot, .. }) = loads.last()
            && let Err(e) = self.resume_slot(ctx, slot)
        {
            self.report(format!("save `{slot}`: {e}"));
        }
    }
}

fn store(ctx: &EngineContext) -> Result<&crate::SlotStore, String> {
    ctx.slots
        .as_ref()
        .ok_or("there is no place for saves".into())
}
