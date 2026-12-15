use super::*;
use physics_voxel::{RayOrigin, RaycastConfig, RaycastResult, raycast};
use std::collections::BTreeSet;
use voxy_world::{BlockStateId, ChunkSnapshot, EditSource, EditTxn, Sample, VoxelPos, VoxelWrite};

pub const CURSOR: RayOrigin = RayOrigin {
    voxel: VoxelPos {
        x: -1,
        y: 31,
        z: -1,
    },
    offset: [0.5; 3],
};

pub struct Resident {
    pub center: ChunkPos,
    pub world: World,
    pub chunks: Arc<Chunks>,
    pub charge: memory::Charge,
}
pub struct Route {
    pub stage: bool,
    pub resident: Resident,
    source: Arc<BootstrapTerrainSource>,
    archive: Arc<TerrainArchive>,
    radius: i32,
    pool: RebuildWorkerPool,
    dirty: BTreeSet<ChunkPos>,
    edited: BTreeMap<ChunkPos, ChunkSnapshot>,
    removed: Vec<VoxelPos>,
    epoch: u64,
    transition: usize,
    pending: Option<std::thread::JoinHandle<Result<Publication>>>,
    cancel: voxy_core::CancelToken,
    pub events: Vec<Value>,
    submitted: bool,
    until_edit: Duration,
    stale: usize,
    budget_rejected: bool,
    pub complete: bool,
}
struct Publication {
    packed: Option<voxy_render::PreparedLitWindow>,
    resident: Resident,
    event: Value,
}
pub enum Update {
    None,
    Edited(Vec<ChunkPos>),
    Window(Option<Box<voxy_render::PreparedLitWindow>>),
}
impl Route {
    pub fn new(radius: i32) -> Result<Self> {
        let (scene, source) = build_streamable_generated_scene(19, radius, false, |p, w| {
            Ok(Box::new(ProceduralTerrainGenerator::new(p, w)))
        })
        .map_err(error)?;
        let chunks: Chunks = scene.chunks.into_iter().map(|c| (c.pos, c)).collect();
        let charge = memory::window(&scene.world, &chunks, radius)?;
        let pool = RebuildWorkerPool::new(scene.world.epoch(), 1, 1);
        let archive = Arc::new(TerrainArchive::with_limits(memory::ARCHIVE).map_err(error)?);
        let events = vec![json!({"kind":"initial","radius":radius,"charge":charge})];
        Ok(Self {
            stage: true,
            resident: Resident {
                center: scene.anchor,
                world: scene.world,
                chunks: Arc::new(chunks),
                charge,
            },
            source: Arc::new(source),
            archive,
            radius,
            pool,
            dirty: BTreeSet::new(),
            edited: BTreeMap::new(),
            removed: Vec::new(),
            epoch: 0,
            transition: 0,
            pending: None,
            cancel: voxy_core::CancelToken::new(),
            events,
            submitted: false,
            until_edit: Duration::ZERO,
            stale: 0,
            budget_rejected: false,
            complete: false,
        })
    }

    // A downward cursor pick and a square excavation brush through four chunk boundaries.
    fn dig(&mut self) -> Result<()> {
        let world = &mut self.resident.world;
        let result = raycast(
            world,
            CURSOR,
            [0., -1., 0.],
            RaycastConfig {
                max_distance: 32.,
                max_steps: 40,
            },
        )
        .map_err(error)?;
        let RaycastResult::Hit(hit) = result else {
            return Err(format!("dig missed {result:?}"));
        };
        let mut writes = Vec::new();
        for x in -3..=2 {
            for z in -3..=2 {
                for y in (hit.pos.y - 2).max(0)..=hit.pos.y {
                    let pos = VoxelPos { x, y, z };
                    if matches!(world.sample(pos),Sample::Loaded(block) if block!=BlockStateId::AIR)
                    {
                        writes.push(VoxelWrite {
                            pos,
                            block: BlockStateId::AIR,
                        });
                    }
                }
            }
        }
        let receipt = world
            .commit(EditTxn {
                source: EditSource::Player(1),
                expected: vec![],
                writes,
            })
            .map_err(error)?;
        self.epoch += 1;
        self.removed
            .extend(receipt.inverse.writes.iter().map(|w| w.pos));
        for delta in &receipt.chunks {
            self.edited.insert(
                delta.pos,
                world.chunk(delta.pos).ok_or("edit not resident")?,
            );
        }
        self.dirty.extend(
            invalidated_derived_chunks(&receipt)
                .into_iter()
                .filter(|pos| self.resident.chunks.contains_key(pos)),
        );
        self.events.push(json!({
            "kind":"dig","epoch":self.epoch,"pick":[hit.pos.x,hit.pos.y,hit.pos.z],
            "blocks":receipt.inverse.writes.len(),"chunks":receipt.chunks.len(),
            "outstanding":self.pool.in_flight()
        }));
        Ok(())
    }

    fn submit(
        &mut self,
        positions: Vec<ChunkPos>,
    ) -> std::result::Result<CompletionKey, RebuildSubmitError> {
        let world = &self.resident.world;
        self.pool.try_submit(
            JobClass::Visible,
            self.epoch,
            false,
            world.registry_handle(),
            extract_chunk_neighborhood(world, &positions),
            positions,
        )
    }

    fn start_edits(&mut self) -> Result<()> {
        self.dig()?;
        let positions: Vec<_> = self.dirty.iter().copied().collect();
        if positions.len() < 3 {
            return Err("insufficient dirty chunks for a queue-pressure test".into());
        }
        let begin = Instant::now();
        self.submitted = true;
        // The main job and up to one queued neighbor consume the entire pool.
        // A rejected tail stays in the dirty set, so no update can be lost.
        let mut full = false;
        for batch in [
            positions[2..].to_vec(),
            vec![positions[1]],
            vec![positions[0]],
        ] {
            match self.submit(batch) {
                Ok(_) => (),
                Err(RebuildSubmitError::QueueFull) => {
                    full = true;
                    break;
                }
                Err(e) => return Err(error(e)),
            }
        }
        let n = self.pool.in_flight();
        if !full || !(1..=2).contains(&n) {
            return Err("queue bound not exercised".into());
        }
        self.events
            .push(json!({"kind":"queue_full","outstanding":n,"workers":1,"queued_limit":1}));
        self.dig()?;
        self.until_edit = begin.elapsed();
        self.pool.cancel_pending();
        self.events
            .push(json!({"kind":"cancel_requested","outstanding":n,"epoch":self.epoch-1}));
        // Exercise a real propagation refusal. A failed batch retains every dirty position.
        self.pool.set_lighting_step_budget(1);
        if self.edited.len() != 4 {
            return Err("dig did not cross all four neighboring chunks".into());
        }
        Ok(())
    }

    fn rebuild(&mut self) -> Result<Update> {
        for (_, outcome) in self.pool.drain_ready(2) {
            if outcome.derivation_epoch != self.epoch {
                let (cancelled, bytes) = match outcome.result {
                    Err(e) if e.is_cancelled() => (true, 0),
                    Err(e) => return Err(error(e)),
                    Ok(chunks) => (false, checked_rebuild_bytes(&chunks)?),
                };
                self.stale += 1;
                self.dirty.extend(outcome.positions);
                self.events.push(json!({"kind":"discarded","epoch":outcome.derivation_epoch,"payload":bytes,
                    "cancelled":cancelled,"worker_ns":outcome.duration.as_nanos(),"edit_ns":self.until_edit.as_nanos(),
                    "not_finished_at_second_edit":cancelled||outcome.duration>self.until_edit}));
                continue;
            }
            if !self.budget_rejected {
                if !outcome
                    .result
                    .is_err_and(|e| e.is_lighting_budget_exceeded())
                    || outcome.positions.iter().copied().collect::<BTreeSet<_>>() != self.dirty
                {
                    return Err("missing light-budget rejection or lost dirty inputs".into());
                }
                self.budget_rejected = true;
                self.events.push(json!({"kind":"light_budget_refusal","epoch":self.epoch,"dirty":self.dirty.len(),"worker_ns":outcome.duration.as_nanos(),"budget":1}));
                self.pool.set_lighting_step_budget(2_000_000);
                continue;
            }
            let actual = outcome.result.map_err(error)?;
            let bytes = checked_rebuild_bytes(&actual)?;
            if !actual
                .iter()
                .all(|chunk| chunk.matches_world(&self.resident.world, self.epoch))
            {
                return Err("stale derived batch".into());
            }
            if actual.len() != self.dirty.len() || self.stale == 0 {
                return Err("incomplete replacement after edits".into());
            }
            let mut positions = Vec::new();
            let chunks = Arc::get_mut(&mut self.resident.chunks)
                .ok_or("window worker overlaps publication")?;
            for c in actual {
                if !self.dirty.remove(&c.pos) {
                    return Err("unexpected rebuilt position".into());
                }
                positions.push(c.pos);
                chunks.insert(c.pos, c);
            }
            self.resident.charge = memory::window(&self.resident.world, chunks, self.radius)?;
            self.events.push(json!({"kind":"edited","epoch":self.epoch,"chunks":positions.len(),"payload":bytes,"charge":self.resident.charge}));
            return Ok(Update::Edited(positions));
        }
        if self.pool.in_flight() == 0 {
            self.submit(self.dirty.iter().copied().collect())
                .map_err(error)?;
        }
        Ok(Update::None)
    }

    pub fn advance(&mut self) -> Result<Update> {
        if self.complete {
            return Ok(Update::None);
        }
        if !self.submitted {
            self.start_edits()?;
            return Ok(Update::None);
        }
        if !self.dirty.is_empty() {
            return self.rebuild();
        }
        if let Some(task) = &self.pending {
            if !task.is_finished() {
                return Ok(Update::None);
            }
            let ready = self
                .pending
                .take()
                .ok_or("missing window work")?
                .join()
                .map_err(|_| "window worker failed")??;
            self.resident = ready.resident;
            self.events.push(ready.event);
            self.transition += 1;
            self.complete = self.transition == 4;
            return Ok(Update::Window(ready.packed.map(Box::new)));
        }
        self.start_window()?;
        Ok(Update::None)
    }

    fn start_window(&mut self) -> Result<()> {
        let radius = self.radius;
        let x = [-1, -i64::from(radius) - 3, -1, 0][self.transition];
        let center = ChunkPos { x, y: 0, z: 0 };
        let source = Arc::clone(&self.source);
        let archive = Arc::clone(&self.archive);
        let cancel = self.cancel.clone();
        let world = self.resident.world.clone();
        let existing = Arc::clone(&self.resident.chunks);
        let old = self.resident.charge;
        let stage = self.stage;
        let step = self.transition;
        let edited = self.edited.clone();
        self.events.push(json!({"kind":"request","x":x}));
        let prepare = move || {
            let start = Instant::now();
            let checked = if step == 0 {
                memory::compare(
                    &world,
                    &existing,
                    &existing.keys().copied().collect::<Vec<_>>(),
                )?
            } else {
                0
            };
            let retained = archive.load_window(&world, center, radius).map_err(error)?;
            let generated = source
                .generate_window(&world, &retained, center, radius, &cancel)
                .map_err(error)?;
            let prepared = generated
                .derive_reusing_cancellable(&world, &retained, step as u64 + 3, &existing, &cancel)
                .map_err(error)?;
            let chunks: Chunks = prepared.chunks.into_iter().map(|c| (c.pos, c)).collect();
            let charge = memory::window(&prepared.world, &chunks, radius)?;
            if !chunks
                .values()
                .all(|chunk| chunk.matches_world(&prepared.world, step as u64 + 3))
            {
                return Err("stale window stamp".into());
            }
            let dual = charge
                .total
                .checked_add(old.total)
                .ok_or("dual payload overflow")?;
            if dual > 2 * memory::WINDOW_CHARGE {
                return Err("dual-window budget exceeded".into());
            }
            if cancel.is_cancelled() {
                return Err("window cancelled".into());
            }
            archive
                .save_evictions(&prepared.world, &prepared.evicted)
                .map_err(error)?;
            let (count, bytes) = archive.committed_usage().map_err(error)?;
            if count > memory::ARCHIVE.max_chunks || bytes > memory::ARCHIVE.max_bytes {
                return Err("archive over budget".into());
            }
            if step == 1 && (prepared.evicted.len() != edited.len() || count != edited.len()) {
                return Err("edited chunk eviction incomplete".into());
            }
            if step == 2 {
                if prepared.restored.len() != edited.len() {
                    return Err("missing archive entries".into());
                }
                for (pos, before) in edited {
                    let restored = prepared.world.chunk(pos).ok_or("restored chunk missing")?;
                    if restored.data != before.data || restored.revision <= before.revision {
                        return Err("stale restored payload".into());
                    }
                }
            }
            let pack_started = Instant::now();
            let (packed, staging_bytes) = prepare_upload(stage, &chunks, center)?;
            let event = json!({
                "staged":staging_bytes,"pack_ns":pack_started.elapsed().as_nanos(),
                "kind":"window","x":x,"charge":charge,"old_plus_new":dual,
                "reused":prepared.reused_chunks,"evicted":prepared.evicted.len(),
                "restored":prepared.restored.len(),"archived":count,"archive_bytes":bytes,
                "oracle_checked":checked,"worker_ns":start.elapsed().as_nanos()
            });
            Ok(Publication {
                packed,
                resident: Resident {
                    center,
                    world: prepared.world,
                    chunks: Arc::new(chunks),
                    charge,
                },
                event,
            })
        };
        self.pending = Some(
            std::thread::Builder::new()
                .name("terrain-stress-window".into())
                .spawn(prepare)
                .map_err(error)?,
        );
        Ok(())
    }

    pub fn oracle(&self) -> Result<usize> {
        if !self.complete
            || self.pending.is_some()
            || self.pool.in_flight() != 0
            || self.edited.len() != 4
            || self.removed.is_empty()
        {
            return Err("incomplete terrain path".into());
        }
        let r = &self.resident;
        if self
            .removed
            .iter()
            .any(|&p| r.world.sample(p) != Sample::Loaded(BlockStateId::AIR))
        {
            return Err("excavation lost after return".into());
        }
        memory::compare(
            &r.world,
            &r.chunks,
            &r.chunks.keys().copied().collect::<Vec<_>>(),
        )
    }
}
impl Drop for Route {
    fn drop(&mut self) {
        self.cancel.cancel();
        if let Some(t) = self.pending.take() {
            let _ = t.join();
        }
    }
}

fn prepare_upload(
    stage: bool,
    chunks: &Chunks,
    center: ChunkPos,
) -> Result<(Option<voxy_render::PreparedLitWindow>, usize)> {
    if !stage {
        return Ok((None, 0));
    }
    let inputs = chunks
        .values()
        .map(|c| (c.pos, &c.mesh, &c.light))
        .collect::<Vec<_>>();
    let packed = voxy_render::PreparedLitWindow::try_pack(&inputs, center).map_err(error)?;
    let bytes = packed
        .as_ref()
        .map_or(0, voxy_render::PreparedLitWindow::bytes);
    if bytes > voxy_render::PreparedLitWindow::MAX_BYTES {
        return Err("oversized staged upload".into());
    }
    Ok((packed, bytes))
}

fn checked_rebuild_bytes(chunks: &[BootstrapChunk]) -> Result<usize> {
    let bytes = chunks.iter().map(memory::derived).sum::<usize>();
    if bytes > memory::REBUILD_LIMIT {
        return Err("rebuild payload over limit".into());
    }
    Ok(bytes)
}
