//! Terrain that is loaded around a viewer while the game goes on, and edits by zones.

use crate::{EngineContext, EngineRuntime};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use v2_ecs::{Entity, Inactive, Reflect, TransformComponent, World};
use v2_math::{DVec3, IVec3, Vec3};
use v2_physics::{CharacterController, Trigger};
use v2_render::find_active_camera;
use v2_world::{
    BlockId, CHUNK_SIZE, ChunkMesh, ChunkPos, Generator, VoxelWorld, Window, mesh_chunk,
};

/// Most blocks that one edit fills.
pub const MAX_FILL: usize = 4096;
/// Chunks that go to the GPU in one step.
const UPLOADS: usize = 32;

#[derive(Reflect, Clone, Debug)]
#[reflect(
    id = "world.terrain",
    category = "World",
    persist,
    validate = Self::validate,
    doc = "Endless land around the viewer, made of a seed. A scene stores only the chunks of it that were edited. One is enough, others do nothing"
)]
pub struct Terrain {
    #[reflect(doc = "The same seed always gives the same land")]
    pub seed: u64,
    #[reflect(range = 1..=16, doc = "Chunks of 16 blocks that are loaded in every direction")]
    pub radius: u32,
    #[reflect(
        range = 1..=8,
        doc = "Layers of chunks from y = 0. The ground needs 2, the crowns of trees reach into a third"
    )]
    pub height: u32,
    #[reflect(
        range = 0..=4,
        doc = "Areas of 64 and of 128 blocks that are drawn coarsely in every direction, 0 for none"
    )]
    pub far_radius: u32,
    #[reflect(doc = "Trees and shrubs on the plains")]
    pub vegetation: bool,
    #[reflect(entity, doc = "Who it is loaded around. Empty for the active camera")]
    pub viewer: Entity,
    #[reflect(read_only, skip_serialize, doc = "Middle of what is loaded")]
    pub center: Vec3,
    #[reflect(
        read_only,
        skip_serialize,
        doc = "Whether everything around the viewer is loaded. What stands on unknown ground waits"
    )]
    pub ready: bool,
}

impl Default for Terrain {
    fn default() -> Self {
        Self {
            seed: 0x564f_5859,
            radius: 4,
            height: 2,
            far_radius: 0,
            vegetation: true,
            viewer: Entity::INVALID,
            center: Vec3::ZERO,
            ready: false,
        }
    }
}

impl Terrain {
    fn validate(&mut self) -> Result<(), String> {
        for (name, value, range) in [
            ("radius", self.radius, 1..=16),
            ("height", self.height, 1..=8),
            ("far_radius", self.far_radius, 0..=4),
        ] {
            if !range.contains(&value) {
                let (from, to) = (range.start(), range.end());
                return Err(format!("{name} must be between {from} and {to}"));
            }
        }
        Ok(())
    }

    fn window(&self, eye: DVec3) -> Window {
        let chunk = ChunkPos::from_block(eye.floor()).0;
        // Further away there are no block coordinates.
        let far = i32::MAX / CHUNK_SIZE as i32 - 1024;
        Window {
            generator: Generator {
                seed: self.seed,
                vegetation: self.vegetation,
            },
            center: [chunk.x, chunk.z].map(|c| c.clamp(-far, far)),
            radius: self.radius.clamp(1, 16) as i32,
            height: self.height.clamp(1, 8) as i32,
            far_radius: self.far_radius.min(4) as i32,
        }
    }
}

#[derive(Reflect, Clone, Debug, Default)]
#[reflect(
    id = "world.voxel_edit",
    category = "World",
    persist,
    doc = "Next to a Trigger: whoever comes in fills a box of blocks, up to 4096. It does nothing as long as that would bury a character"
)]
pub struct VoxelEdit {
    #[reflect(doc = "Block at one corner")]
    pub min: DVec3,
    #[reflect(doc = "Block at the opposite corner, which is filled as well")]
    pub max: DVec3,
    #[reflect(doc = "Number of the block, 0 for air")]
    pub block: u32,
}

/// Another window that is on its way.
#[derive(Debug)]
struct Running {
    number: u64,
    window: Window,
    /// Time of the world that it was asked for.
    since: u64,
    made: Option<Made>,
}

#[derive(Debug)]
struct Job {
    number: u64,
    voxels: VoxelWorld,
    since: u64,
    window: Window,
}

#[derive(Debug)]
struct Made {
    number: u64,
    voxels: VoxelWorld,
    /// What the renderer does not have yet.
    meshes: Vec<(u8, Arc<ChunkMesh>)>,
}

impl Job {
    fn run(mut self) -> Made {
        let old = self.voxels.window().copied();
        self.voxels.enter(Some(self.window));
        let is_new = |pos, epoch| epoch > self.since || !old.is_some_and(|w| w.sees(pos));
        let near = self.voxels.seen_chunks();
        let near = near.filter(|(pos, chunk)| is_new(*pos, chunk.epoch));
        let near = near.filter_map(|(pos, _)| Some((0, Arc::new(mesh_chunk(&self.voxels, pos)?))));
        let far = self.voxels.far_chunks().map(|(_, far)| far);
        let far = far.filter(|far| far.mesh.epoch > self.since);
        let far = far.map(|far| (far.level, far.mesh.clone()));
        Made {
            number: self.number,
            meshes: near.chain(far).collect(),
            voxels: self.voxels,
        }
    }
}

#[derive(Debug)]
struct Worker {
    jobs: Sender<Job>,
    results: Receiver<Made>,
    /// Jobs before this one are not needed any more.
    latest: Arc<AtomicU64>,
}

impl Worker {
    /// It ends when its owner is gone.
    fn start() -> std::io::Result<Self> {
        let (jobs, todo) = channel::<Job>();
        let (done, results) = channel();
        let latest = Arc::new(AtomicU64::new(0));
        let newest = latest.clone();
        std::thread::Builder::new()
            .name("terrain".into())
            .spawn(move || {
                for job in todo {
                    if job.number >= newest.load(Ordering::Relaxed) && done.send(job.run()).is_err()
                    {
                        return;
                    }
                }
            })?;
        Ok(Self {
            jobs,
            results,
            latest,
        })
    }
}

#[derive(Debug, Default)]
pub(crate) struct Streamer {
    worker: Option<Worker>,
    running: Option<Running>,
    number: u64,
}

impl Streamer {
    fn begin(&mut self, voxels: &VoxelWorld, window: Window) {
        self.number += 1;
        let number = self.number;
        let (copy, since) = voxels.fork();
        let job = Job {
            number,
            voxels: copy,
            since,
            window,
        };
        if self.worker.is_none() {
            self.worker = Worker::start().ok();
        }
        let made = match &self.worker {
            Some(worker) => {
                worker.latest.store(number, Ordering::Relaxed);
                worker.jobs.send(job).err().map(|back| back.0.run())
            }
            None => Some(job.run()),
        };
        self.running = Some(Running {
            number,
            window,
            since,
            made,
        });
    }

    /// Looks whether the worker is done, or waits for it.
    fn poll(&mut self, wait: bool) {
        let (Some(running), Some(worker)) = (&mut self.running, &self.worker) else {
            return;
        };
        while running.made.is_none() {
            let next = match wait {
                true => worker.results.recv().ok(),
                false => worker.results.try_recv().ok(),
            };
            match next {
                Some(made) if made.number == running.number => running.made = Some(made),
                Some(_) => {}
                None if wait => {
                    // The worker is gone, so it has to be asked for again.
                    (self.running, self.worker) = (None, None);
                    return;
                }
                None => return,
            }
        }
    }
}

/// The terrain that counts and all others.
fn terrains(world: &World) -> (Option<(Entity, &Terrain)>, usize) {
    let all = world.iter::<Terrain>();
    let mut all: Vec<_> = all.filter(|(e, _)| !world.has::<Inactive>(*e)).collect();
    all.sort_unstable_by_key(|(e, _)| *e);
    (all.first().copied(), all.len().saturating_sub(1))
}

impl EngineRuntime {
    /// Forgets the window that is being made for a world that is gone.
    pub(crate) fn stop_streaming(&mut self) {
        self.terrain.running = None;
        self.renderer.forget_ahead();
    }

    /// Waits until all terrain around the viewer is there, so that what follows does not depend on
    /// how fast that goes.
    pub fn finish_streaming(&mut self, ctx: &EngineContext) {
        while !self.stream(ctx, true) {}
        self.voxels.relight();
    }

    /// Loads terrain where the viewer is now. The old one stays until the new one is ready. Returns
    /// whether nothing is left to be done.
    pub fn stream(&mut self, ctx: &EngineContext, wait: bool) -> bool {
        let (first, others) = terrains(&self.world);
        let Some((entity, terrain)) = first else {
            if self.voxels.window().is_some() {
                self.stop_streaming();
                self.voxels.enter(None);
            }
            return true;
        };
        let place = |e: Entity| {
            let tr = self.world.get::<TransformComponent>(e)?;
            (!self.world.has::<Inactive>(e)).then_some(tr.position)
        };
        let viewer = self.viewer.or_else(|| place(terrain.viewer));
        let eye = viewer.unwrap_or_else(|| find_active_camera(&self.world).position);
        let wanted = terrain.window(eye);
        if others > 0 {
            self.report("only one Terrain is loaded, the others do nothing".into());
        }

        let now = self.voxels.window().copied();
        let is_nowhere = now.is_none_or(|w| w == Window::NOWHERE);
        let is_done =
            |voxels: &VoxelWorld| voxels.window() == Some(&wanted) && !voxels.is_far_stale();
        let center = ChunkPos::new(wanted.center[0], 0, wanted.center[1]);
        if let Some(running) = &self.terrain.running {
            let has_come = Window {
                center: wanted.center,
                ..running.window
            } == wanted;
            // Whoever is faster than the worker still gets to see something.
            if !has_come || !running.window.sees(center) {
                self.stop_streaming();
            }
        }
        if self.terrain.running.is_none() && !is_done(&self.voxels) {
            self.renderer.forget_ahead();
            self.terrain.begin(&self.voxels, wanted);
        }
        // Without any ground there is nothing that could go on in the meantime.
        let wait = wait || is_nowhere;
        self.terrain.poll(wait);
        if let Some(running) = &mut self.terrain.running
            && let Some(made) = &mut running.made
        {
            let count = made.meshes.len();
            let some = count - if wait { count } else { count.min(UPLOADS) };
            for (level, mesh) in made.meshes.drain(some..) {
                self.renderer.upload_ahead(&ctx.gpu, level, &mesh);
            }
            if made.meshes.is_empty()
                && let Some(running) = self.terrain.running.take()
                && let Some(made) = running.made
            {
                self.voxels.adopt(made.voxels, running.since);
            }
        }

        let ready = self.terrain.running.is_none() && is_done(&self.voxels);
        let middle = self.voxels.window().map_or(Vec3::ZERO, |w| {
            let [x, z] = w.center.map(|c| (c as f32 + 0.5) * CHUNK_SIZE as f32);
            Vec3::new(x, 0.0, z)
        });
        let all = self.world.iter::<Terrain>();
        let shown = all.map(|(e, t)| (e, (t.ready, t.center), (e == entity && ready, middle)));
        let changed: Vec<_> = shown.filter(|(_, old, new)| old != new).collect();
        for (e, _, new) in changed {
            if let Some(terrain) = self.world.get_mut::<Terrain>(e) {
                (terrain.ready, terrain.center) = new;
            }
        }
        ready
    }

    /// Fills the boxes of zones that somebody has come into.
    pub(crate) fn edit_by_zones(&mut self) {
        let world = &self.world;
        let mut edits: Vec<_> = (world.iter::<VoxelEdit>())
            .filter(|(e, _)| (world.get::<Trigger>(*e)).is_some_and(|t| !t.entered.is_empty()))
            .map(|(e, edit)| (e, edit.clone()))
            .collect();
        edits.sort_unstable_by_key(|(e, _)| *e);
        for (entity, edit) in edits {
            let block = BlockId(edit.block.min(u16::MAX as u32) as u16);
            let (lo, hi) = (edit.min.floor(), edit.max.floor());
            match self.voxels.fill_cells(lo, hi, block, MAX_FILL) {
                Ok(cells) if !self.buries_somebody(&cells, block) => {
                    for cell in cells {
                        self.voxels.set_block(cell, block);
                    }
                }
                Ok(_) => {}
                Err(e) => self.report(format!("the VoxelEdit of object {}: {e}", entity.index)),
            }
        }
    }

    fn buries_somebody(&self, cells: &[IVec3], block: BlockId) -> bool {
        if !self.voxels.blocks.is_solid(block) {
            return false;
        }
        let walkers = self.world.iter::<CharacterController>();
        let mut walkers = walkers.filter(|(e, _)| !self.world.has::<Inactive>(*e));
        walkers.any(|(e, cc)| {
            let Some(tr) = self.world.get::<TransformComponent>(e) else {
                return false;
            };
            // Whoever just touches a block is not in it.
            let half = (cc.half_extents - Vec3::splat(1e-3)).as_dvec3();
            let (lo, hi) = ((tr.position - half).floor(), (tr.position + half).floor());
            let within = |at: i32, lo: i32, hi: i32| (lo..=hi).contains(&at);
            let is_in = |c: &IVec3| {
                within(c.x, lo.x, hi.x) && within(c.y, lo.y, hi.y) && within(c.z, lo.z, hi.z)
            };
            cells.iter().any(is_in)
        })
    }
}
