//! Application publication of a prepared terrain window.
use super::*;
use voxy_world::VoxelView;

/// Initial terrain-window center for the startup scene anchor.
///
/// Streaming terrain and the far-LOD edit-refresh path both address the last published
/// window by `terrain_center`; without `--stream-terrain` the far layer still needs the
/// anchor at startup so refreshes target the same origin as the startup far build.
pub(super) fn initial_terrain_center(
    scene_anchor: ChunkPos,
    stream_terrain: bool,
    far_lod: bool,
) -> Option<ChunkPos> {
    (stream_terrain || far_lod).then_some(scene_anchor)
}

/// Loads archived edits covering the full layered near halo.
///
/// `TerrainArchive::load_window` loads the halo around one chunk layer; calling it for each
/// visible layer and merging yields `center.y - 1 ..= center.y + layers` without changing
/// the archive API. For `layers = 1` this is the historical single call.
fn load_archive_window(
    archive: &voxy_runtime::TerrainArchive,
    world: &World,
    center: ChunkPos,
    radius: i32,
    layers: i32,
) -> Result<BTreeMap<ChunkPos, voxy_world::ChunkSnapshot>, String> {
    let mut retained = BTreeMap::new();
    for layer in 0..layers {
        let y = center
            .y
            .checked_add(i64::from(layer))
            .ok_or("terrain layer center overflow")?;
        let loaded = archive
            .load_window(world, ChunkPos { y, ..center }, radius)
            .map_err(|error| error.to_string())?;
        retained.extend(loaded);
    }
    Ok(retained)
}

/// Whether `pos` is one of the near visible chunks for a layered window.
fn position_in_near_window(pos: ChunkPos, center: ChunkPos, radius: i32, layers: i32) -> bool {
    let radius: u64 = radius.unsigned_abs().into();
    let layers = layers.max(1);
    pos.y >= center.y
        && pos.y < center.y.saturating_add(i64::from(layers))
        && pos.x.abs_diff(center.x) <= radius
        && pos.z.abs_diff(center.z) <= radius
}

#[derive(Debug)]
struct TerrainPreparation {
    generated: voxy_runtime::GeneratedTerrainWindow,
    retained: BTreeMap<ChunkPos, voxy_world::ChunkSnapshot>,
    archived: BTreeMap<ChunkPos, voxy_world::ChunkRevision>,
    meshes: BTreeMap<ChunkPos, BootstrapChunk>,
    content: TerrainContent,
    far_lod: Option<PreparedFarLayer>,
    source_revisions: BTreeMap<ChunkPos, voxy_world::ChunkRevision>,
    world: voxy_world::World,
    evicted_count: usize,
    restored_count: usize,
    derivation: Duration,
}

struct TerrainRequest {
    requested: Instant,
    center: ChunkPos,
    radius: i32,
    layers: i32,
    camera_anchor: ChunkPos,
    far_lod: Option<FarLodBuild>,
    cancel: voxy_core::CancelToken,
    existing: BTreeMap<ChunkPos, BootstrapChunk>,
}

/// Far-LOD window plus its CPU-packed quad staging, both produced on a worker thread.
#[derive(Debug)]
struct PreparedFarLayer {
    window: voxy_runtime::FarLodWindow,
    prepared: voxy_render::PreparedFarLod,
    fingerprint: u64,
}

/// Packs scaled far macro quads relative to `camera_anchor` (worker-safe, no GPU state).
fn pack_far_layer(
    window: voxy_runtime::FarLodWindow,
    camera_anchor: ChunkPos,
) -> Result<PreparedFarLayer, String> {
    let encoded_light: Vec<Vec<u32>> = window
        .chunks
        .iter()
        .map(|chunk| {
            chunk
                .quad_light
                .iter()
                .map(|light| light.encode())
                .collect()
        })
        .collect();
    let chunks: Vec<_> = window
        .chunks
        .iter()
        .zip(&encoded_light)
        .map(|(chunk, light)| (chunk.pos, &chunk.mesh, light.as_slice()))
        .collect();
    let prepared = voxy_render::PreparedFarLod::try_pack_with_light(&chunks, camera_anchor)
        .map_err(|error| error.to_string())?;
    let fingerprint = window.fingerprint();
    Ok(PreparedFarLayer {
        window,
        prepared,
        fingerprint,
    })
}

/// Far-LOD configuration plus the cross-window mesh cache shared with the worker.
#[derive(Clone, Debug)]
struct FarLodBuild {
    config: voxy_runtime::FarLodConfig,
    cache: Arc<std::sync::Mutex<voxy_runtime::FarLodCache>>,
}

/// Background far-LOD edit refresh coalesced by `far_lod_dirty`.
///
/// The worker builds a cached layered far window from a snapshot of the world and the
/// shared macro cache; the main loop only polls, validates far-relevant revisions and
/// uploads the finished layer, so a far refresh never stalls a frame.
#[derive(Debug)]
pub(super) struct PendingFarRefresh {
    center: ChunkPos,
    radius: i32,
    layers: i32,
    camera_anchor: ChunkPos,
    cancel: voxy_core::CancelToken,
    source_revisions: BTreeMap<ChunkPos, voxy_world::ChunkRevision>,
    worker: std::thread::JoinHandle<Result<PreparedFarLayer, String>>,
}

impl TerrainPreparation {
    fn prepare(
        source: &voxy_runtime::BootstrapTerrainSource,
        archive: &voxy_runtime::TerrainArchive,
        world: &voxy_world::World,
        request: TerrainRequest,
        water: WaterStates,
        plants: Option<&native_plants::NativePlants>,
    ) -> Result<Self, String> {
        let TerrainRequest {
            requested,
            center,
            radius,
            layers,
            camera_anchor,
            far_lod,
            cancel,
            existing,
        } = request;
        let started = Instant::now();
        let chunk_lights: BTreeMap<ChunkPos, voxy_runtime::LightVolume> = existing
            .iter()
            .map(|(pos, chunk)| (*pos, chunk.light.clone()))
            .collect();
        let retained = load_archive_window(archive, world, center, radius, layers)?;
        let loaded = Instant::now();
        let generated = source
            .generate_window_layered(world, &retained, center, radius, layers, &cancel)
            .map_err(|error| error.to_string())?;
        println!(
            "Voxy terrain window generated: center={center:?} layers={layers} queue_ms={:.3} read_ms={:.3} generate_ms={:.3}",
            started.duration_since(requested).as_secs_f64() * 1000.,
            loaded.duration_since(started).as_secs_f64() * 1000.,
            loaded.elapsed().as_secs_f64() * 1000.,
        );
        Self::derive(
            world,
            archive,
            source,
            far_lod.as_ref(),
            camera_anchor,
            (generated, retained),
            (center, radius, layers, cancel, existing),
            water,
            plants,
            &chunk_lights,
        )
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "terrain derivation carries request, cancellation, far-LOD and reuse inputs"
    )]
    fn derive(
        world: &World,
        archive: &voxy_runtime::TerrainArchive,
        source: &voxy_runtime::BootstrapTerrainSource,
        far_lod: Option<&FarLodBuild>,
        camera_anchor: ChunkPos,
        (generated, retained): (
            voxy_runtime::GeneratedTerrainWindow,
            BTreeMap<ChunkPos, voxy_world::ChunkSnapshot>,
        ),
        (center, near_radius, near_layers, cancel, existing): (
            ChunkPos,
            i32,
            i32,
            voxy_core::CancelToken,
            BTreeMap<ChunkPos, BootstrapChunk>,
        ),
        water: WaterStates,
        plants: Option<&native_plants::NativePlants>,
        chunk_lights: &BTreeMap<ChunkPos, voxy_runtime::LightVolume>,
    ) -> Result<Self, String> {
        let generated_at = Instant::now();
        let prepared = generated
            .derive_reusing_cancellable(world, &retained, 0, &existing, &cancel)
            .map_err(|error| error.to_string())?;
        if cancel.is_cancelled() {
            return Err("terrain preparation cancelled".into());
        }
        let derived = Instant::now();
        archive
            .save_evictions(&prepared.world, &prepared.evicted)
            .map_err(|error| error.to_string())?;
        let archived = prepared
            .evicted
            .iter()
            .map(|chunk| (chunk.pos, chunk.revision))
            .collect();
        let scene = BootstrapScene {
            anchor: center,
            world: prepared.world,
            chunks: prepared.chunks,
        };
        let archived_at = Instant::now();
        let content_started = Instant::now();
        let mut content = TerrainContent::prepare(&scene, water, plants)?;
        let content_time = content_started.elapsed();
        let far_started = Instant::now();
        let far_lod = match far_lod {
            Some(build) => {
                let mut cache = build.cache.lock().map_err(|_| "far LOD cache poisoned")?;
                let window = voxy_runtime::build_far_lod_window_with_cache_layered_lit(
                    source,
                    &scene.world,
                    center,
                    near_radius,
                    near_layers,
                    &build.config,
                    &mut cache,
                    chunk_lights,
                    &cancel,
                )
                .map_err(|error| error.to_string())?;
                if cancel.is_cancelled() {
                    return Err("terrain preparation cancelled".into());
                }
                Some(pack_far_layer(window, camera_anchor)?)
            }
            None => None,
        };
        let far_build_time = far_started.elapsed();
        if cancel.is_cancelled() {
            return Err("terrain preparation cancelled".into());
        }
        let far_metrics = far_lod.as_ref().map(|layer| layer.window.metrics);
        println!(
            "Voxy terrain window prepared: center={center:?} layers={near_layers} reused={} mesh_ms={:.3} archive_ms={:.3} content_ms={:.3} far_build_ms={:.3} far_macros={} far_quads={} cache_hits={} cache_misses={} cache_evictions={} cache_entries={} cache_bytes={} cache_volume_entries={} cache_volume_bytes={}",
            prepared.reused_chunks,
            derived.duration_since(generated_at).as_secs_f64() * 1000.,
            archived_at.duration_since(derived).as_secs_f64() * 1000.,
            content_time.as_secs_f64() * 1000.,
            far_build_time.as_secs_f64() * 1000.,
            far_metrics.map_or(0, |metrics| metrics.macro_chunks),
            far_metrics.map_or(0, |metrics| metrics.quads),
            far_metrics.map_or(0, |metrics| metrics.cache_hits),
            far_metrics.map_or(0, |metrics| metrics.cache_misses),
            far_metrics.map_or(0, |metrics| metrics.cache_evictions),
            far_metrics.map_or(0, |metrics| metrics.cache_entries),
            far_metrics.map_or(0, |metrics| metrics.cache_bytes),
            far_metrics.map_or(0, |metrics| metrics.cache_volume_entries),
            far_metrics.map_or(0, |metrics| metrics.cache_volume_bytes),
        );
        let meshes: BTreeMap<_, _> = scene
            .chunks
            .into_iter()
            .map(|chunk| (chunk.pos, chunk))
            .collect();
        let inputs = meshes
            .values()
            .map(|c| (c.pos, &c.mesh, &c.light))
            .collect::<Vec<_>>();
        content.packed = voxy_render::PreparedLitWindow::try_pack(&inputs, camera_anchor)
            .map_err(|e| e.to_string())?;
        Ok(Self {
            generated,
            retained,
            archived,
            meshes,
            content,
            far_lod,
            source_revisions: world
                .resident_chunk_positions()
                .filter_map(|pos| world.chunk(pos).map(|chunk| (pos, chunk.revision)))
                .collect(),
            world: scene.world,
            evicted_count: prepared.evicted.len(),
            restored_count: prepared.restored.len(),
            derivation: derived.duration_since(generated_at),
        })
    }
}

/// Maximum worker refresh rounds after the source changes while a terrain preparation
/// is in flight; only then does the app fall back to a main-loop derive (rare liveness
/// fallback; normal transitions never derive/pack on the main loop).
const MAX_TERRAIN_WORKER_REFRESHES: u8 = 2;

/// Whether a source change should re-run the terrain worker instead of a main-loop derive.
const fn source_change_uses_worker_refresh(refreshes: u8) -> bool {
    refreshes < MAX_TERRAIN_WORKER_REFRESHES
}

/// Publication/near-upload telemetry accumulated on the main loop (reported in
/// `voxel_workload.terrain` and publication logs).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct TerrainPublicationStats {
    pub publications: u64,
    pub near_prepacked: u64,
    pub near_raw_fallbacks: u64,
    pub last_near_upload_ms: f32,
    pub max_near_upload_ms: f32,
    pub last_near_upload_bytes: u64,
    pub max_near_upload_bytes: u64,
    pub last_content_ms: f32,
    pub max_content_ms: f32,
    pub last_far_upload_ms: f32,
    pub max_far_upload_ms: f32,
    pub last_publish_ms: f32,
    pub max_publish_ms: f32,
    pub worker_refresh_rounds: u64,
    pub main_derive_fallbacks: u64,
    pub max_main_derive_ms: f32,
    /// Successful worker-packed near updates (stale/error attempts are not counted).
    pub rebuild_prepacked: u64,
    pub rebuild_batches: u64,
    pub rebuild_upload_bytes: u64,
    pub rebuild_deferred_batches: u64,
    /// Atomic full-window fallback publications after a stale layout/worker failure.
    pub rebuild_full_fallbacks: u64,
}

impl TerrainPublicationStats {
    pub(super) fn workload(&self) -> voxy_shell::frame_profile::TerrainWorkload {
        voxy_shell::frame_profile::TerrainWorkload {
            publications: self.publications,
            near_prepacked: self.near_prepacked,
            near_raw_fallbacks: self.near_raw_fallbacks,
            last_near_upload_ms: self.last_near_upload_ms,
            max_near_upload_ms: self.max_near_upload_ms,
            last_near_upload_bytes: self.last_near_upload_bytes,
            max_near_upload_bytes: self.max_near_upload_bytes,
            last_content_ms: self.last_content_ms,
            max_content_ms: self.max_content_ms,
            last_far_upload_ms: self.last_far_upload_ms,
            max_far_upload_ms: self.max_far_upload_ms,
            last_publish_ms: self.last_publish_ms,
            max_publish_ms: self.max_publish_ms,
            worker_refresh_rounds: self.worker_refresh_rounds,
            main_derive_fallbacks: self.main_derive_fallbacks,
            max_main_derive_ms: self.max_main_derive_ms,
            rebuild_prepacked: self.rebuild_prepacked,
            rebuild_batches: self.rebuild_batches,
            rebuild_upload_bytes: self.rebuild_upload_bytes,
            rebuild_deferred_batches: self.rebuild_deferred_batches,
            rebuild_full_fallbacks: self.rebuild_full_fallbacks,
        }
    }
}

#[derive(Debug)]
pub(super) struct PendingTerrain {
    requested: Instant,
    center: ChunkPos,
    cancel: voxy_core::CancelToken,
    refreshes: u8,
    worker: std::thread::JoinHandle<Result<TerrainPreparation, String>>,
}

#[derive(Debug)]
struct TerrainContent {
    packed: Option<voxy_render::PreparedLitWindow>,
    water: Vec<voxy_core::VoxelPos>,
    plants: Option<native_plants::NativePlants>,
    vegetation: Option<voxy_render::NativeVegetationWindow>,
}

impl TerrainContent {
    fn prepare(
        scene: &BootstrapScene,
        water: WaterStates,
        plants: Option<&native_plants::NativePlants>,
    ) -> Result<Self, String> {
        let water = terrain_water_cells(scene, water)?;
        let (plants, vegetation) = if let Some(plants) = plants {
            let (plants, window) = plants
                .prepare_window(&scene.world, &scene.chunks)
                .map_err(|error| error.to_string())?;
            (Some(plants), Some(window))
        } else {
            (None, None)
        };
        Ok(Self {
            water,
            plants,
            vegetation,
            packed: None,
        })
    }
}

impl VoxyApp {
    pub(super) fn follow_terrain_window(&mut self) -> Result<(), String> {
        let (Some(source), Some(world), Some(character), Some(water)) = (
            &self.terrain_source,
            &self.world,
            self.character,
            self.water_states,
        ) else {
            return Ok(());
        };
        let center = self.terrain_center_for(character);
        if let Some(pending) = &self.pending_terrain {
            if center != pending.center {
                pending.cancel.cancel();
            }
            if !pending.worker.is_finished() {
                return Ok(());
            }
        } else if center == self.terrain_center {
            return Ok(());
        } else {
            let requested = Instant::now();
            let source = Arc::clone(source);
            let world = world.clone();
            if self.terrain_archive.is_none() {
                self.terrain_archive = Some(Arc::new(
                    voxy_runtime::TerrainArchive::new().map_err(|error| error.to_string())?,
                ));
            }
            let archive = Arc::clone(self.terrain_archive.as_ref().expect("terrain archive"));
            let cancel = voxy_core::CancelToken::new();
            let far_lod = self.far_lod_build()?;
            self.cancel_pending_far_refresh();
            let request = TerrainRequest {
                requested,
                center,
                radius: self.terrain_radius,
                layers: self.terrain_layers,
                camera_anchor: self.camera_anchor,
                far_lod,
                cancel: cancel.clone(),
                existing: self.terrain_meshes_for(center),
            };
            let plants = self.native_plants.clone();
            let worker = std::thread::Builder::new()
                .name("voxy-terrain-window".into())
                .spawn(move || {
                    TerrainPreparation::prepare(
                        &source,
                        &archive,
                        &world,
                        request,
                        water,
                        plants.as_ref(),
                    )
                })
                .map_err(|error| error.to_string())?;
            self.pending_terrain = Some(PendingTerrain {
                requested,
                center,
                cancel,
                refreshes: 0,
                worker,
            });
            return Ok(());
        }

        let pending = self
            .pending_terrain
            .take()
            .expect("finished terrain preparation");
        self.complete_terrain_window(water, center, pending)
    }

    pub(super) fn terrain_center_for(&self, character: CharacterState) -> ChunkPos {
        let (anchor, _) = voxy_core::split_voxel(character.body.anchor);
        ChunkPos {
            y: self.terrain_center.y,
            ..anchor
        }
    }

    fn complete_terrain_window(
        &mut self,
        water: WaterStates,
        center: ChunkPos,
        pending: PendingTerrain,
    ) -> Result<(), String> {
        let background = pending
            .worker
            .join()
            .map_err(|_| "terrain worker panicked")?;
        if pending.cancel.is_cancelled() {
            return Ok(());
        }
        let world = self.world.as_ref().ok_or("terrain world unavailable")?;
        let epoch = self
            .derivation_epoch
            .checked_add(1)
            .ok_or("terrain epoch exhausted")?;
        let derivation_started = Instant::now();
        let mut background = background?;
        let source_changed = background.source_revisions.iter().any(|(&pos, &revision)| {
            world
                .chunk(pos)
                .is_none_or(|chunk| chunk.revision != revision)
        }) || world
            .resident_chunk_positions()
            .any(|pos| !background.source_revisions.contains_key(&pos));
        if source_changed {
            // Never submit staged bytes from a superseded snapshot, even on a full stamp hit.
            background.content.packed = None;
            if source_change_uses_worker_refresh(pending.refreshes) {
                self.terrain_stats.worker_refresh_rounds += 1;
                self.pending_terrain = Some(self.refresh_terrain_window(
                    world,
                    water,
                    pending.requested,
                    pending.cancel,
                    center,
                    background,
                    pending.refreshes + 1,
                )?);
                return Ok(());
            }
            // Liveness fallback after repeated source changes: derive on the main loop.
            // Counters expose this rare path; normal transitions publish worker-prepared
            // near content/far layers without main-loop packing.
            self.terrain_stats.main_derive_fallbacks += 1;
            let derive_started = Instant::now();
            let prepared = background
                .generated
                .derive_reusing(world, &background.retained, epoch, &background.meshes)
                .map_err(|error| error.to_string())?;
            let main_derive_ms = derive_started.elapsed().as_secs_f64() * 1000.;
            self.terrain_stats.max_main_derive_ms = self
                .terrain_stats
                .max_main_derive_ms
                .max(main_derive_ms as f32);
            self.publish_terrain_window(
                center,
                epoch,
                prepared,
                derivation_started.elapsed(),
                background.content,
                background.far_lod,
                &background.archived,
            )?;
        } else {
            let mut chunks = background.meshes.into_values().collect::<Vec<_>>();
            for chunk in &mut chunks {
                chunk.assign_derivation_epoch(epoch);
            }
            let reusable_count = chunks.len();
            let prepared = voxy_runtime::PreparedTerrainWindow {
                world: background.world,
                chunks,
                reused_chunks: reusable_count,
                evicted: Vec::new(),
                restored: Vec::new(),
            };
            self.archived_terrain += background.evicted_count;
            self.archived_terrain -= background.restored_count;
            self.publish_terrain_window(
                center,
                epoch,
                prepared,
                background.derivation,
                background.content,
                background.far_lod,
                &background.archived,
            )?;
        }
        println!(
            "Voxy terrain window latency: center={center:?} elapsed_ms={:.3}",
            pending.requested.elapsed().as_secs_f64() * 1000.
        );
        Ok(())
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "terrain refresh carries request, background preparation and retry round"
    )]
    fn refresh_terrain_window(
        &self,
        world: &World,
        water: WaterStates,
        requested: Instant,
        cancel: voxy_core::CancelToken,
        center: ChunkPos,
        background: TerrainPreparation,
        refreshes: u8,
    ) -> Result<PendingTerrain, String> {
        let world = world.clone();
        let chunk_lights: BTreeMap<ChunkPos, voxy_runtime::LightVolume> = background
            .meshes
            .iter()
            .map(|(pos, chunk)| (*pos, chunk.light.clone()))
            .collect();
        let archive = Arc::clone(self.terrain_archive.as_ref().expect("terrain archive"));
        let plants = self.native_plants.clone();
        let source = Arc::clone(
            self.terrain_source
                .as_ref()
                .ok_or("terrain source unavailable")?,
        );
        let far_lod = self.far_lod_build()?;
        let near_radius = self.terrain_radius;
        let near_layers = self.terrain_layers;
        let camera_anchor = self.camera_anchor;
        let worker_cancel = cancel.clone();
        println!("Voxy terrain window refreshing: center={center:?}");
        let worker = std::thread::Builder::new()
            .name("voxy-terrain-window".into())
            .spawn(move || {
                TerrainPreparation::derive(
                    &world,
                    &archive,
                    &source,
                    far_lod.as_ref(),
                    camera_anchor,
                    (background.generated, background.retained),
                    (
                        center,
                        near_radius,
                        near_layers,
                        worker_cancel,
                        background.meshes,
                    ),
                    water,
                    plants.as_ref(),
                    &chunk_lights,
                )
            })
            .map_err(|error| error.to_string())?;
        Ok(PendingTerrain {
            requested,
            center,
            cancel,
            refreshes,
            worker,
        })
    }

    fn terrain_meshes_for(&self, center: ChunkPos) -> BTreeMap<ChunkPos, BootstrapChunk> {
        self.derived_chunks
            .iter()
            .filter(|(pos, _)| {
                position_in_near_window(**pos, center, self.terrain_radius, self.terrain_layers)
            })
            .map(|(&pos, chunk)| (pos, chunk.clone()))
            .collect()
    }

    fn far_lod_build(&self) -> Result<Option<FarLodBuild>, String> {
        match (&self.far_lod, &self.far_lod_cache) {
            (Some(config), Some(cache)) => Ok(Some(FarLodBuild {
                config: config.clone(),
                cache: Arc::clone(cache),
            })),
            (Some(_), None) => Err("far LOD cache unavailable".into()),
            (None, _) => Ok(None),
        }
    }

    /// Coalesced background refresh of the resident far layer after edits.
    ///
    /// Far macro content only changes for edited chunks outside the near cutout columns
    /// (`far_lod_chunk_edits_affect_far`). Those refreshes run on a worker thread using a
    /// world snapshot + the shared cache; the main loop only polls the worker, checks that
    /// far-relevant revisions are unchanged, and uploads the finished layer (a few
    /// hundred microseconds). Edits arriving while a refresh is running keep
    /// `far_lod_dirty` set and coalesce into one follow-up refresh; near-cutout-only edits
    /// never start a refresh.
    pub(super) fn refresh_far_lod_after_edits(&mut self) -> Result<(), String> {
        if self.far_refresh_sync {
            if let Some(pending) = self.pending_far_refresh.take() {
                pending.cancel.cancel();
                let _ = pending
                    .worker
                    .join()
                    .map_err(|_| "far LOD refresh worker panicked".to_string())?;
            }
            return self.sync_far_lod_refresh();
        }
        if let Some(pending) = self.pending_far_refresh.take() {
            let stale = pending.center != self.terrain_center
                || pending.radius != self.terrain_radius
                || pending.layers != self.terrain_layers
                || pending.camera_anchor != self.camera_anchor;
            if !pending.worker.is_finished() {
                if stale {
                    pending.cancel.cancel();
                }
                self.pending_far_refresh = Some(pending);
                return Ok(());
            }
            let joined = pending
                .worker
                .join()
                .map_err(|_| "far LOD refresh worker panicked".to_string())?;
            if stale || pending.cancel.is_cancelled() {
                self.far_refresh_cancelled += 1;
            } else {
                let changed = self.far_lod_inputs_changed(
                    &pending.source_revisions,
                    pending.center,
                    pending.radius,
                );
                if changed {
                    // Edits outside the near cutout landed while the worker ran; rebuild
                    // from the newer world instead of uploading a stale far layer.
                    self.far_refresh_stale += 1;
                    self.far_lod_dirty = true;
                } else {
                    self.apply_far_lod_refresh(joined?, pending.center, true)?;
                }
            }
        }
        if self.far_lod_dirty && self.pending_terrain.is_none() {
            self.start_far_lod_refresh()?;
        }
        Ok(())
    }

    /// A/B baseline: build the far refresh synchronously on the main loop (pre-round-21
    /// behavior), used by `--far-refresh-sync` and the `far-sync` stress arm.
    fn sync_far_lod_refresh(&mut self) -> Result<(), String> {
        if !self.far_lod_dirty || self.pending_terrain.is_some() {
            return Ok(());
        }
        let center = self.terrain_center;
        let radius = self.terrain_radius;
        let layers = self.terrain_layers;
        let source = self
            .far_lod_source
            .as_ref()
            .or(self.terrain_source.as_ref());
        let (Some(config), Some(cache), Some(source), Some(world)) =
            (&self.far_lod, &self.far_lod_cache, source, &self.world)
        else {
            self.far_lod_dirty = false;
            return Ok(());
        };
        let cancel = voxy_core::CancelToken::new();
        let chunk_lights: BTreeMap<_, _> = self
            .derived_chunks
            .iter()
            .map(|(pos, chunk)| (*pos, chunk.light.clone()))
            .collect();
        let window = {
            let mut cache = cache.lock().map_err(|_| "far LOD cache poisoned")?;
            voxy_runtime::refresh_far_lod_after_edits_layered_lit(
                source,
                world,
                center,
                radius,
                layers,
                config,
                &mut cache,
                &chunk_lights,
                &cancel,
            )
            .map_err(|error| error.to_string())?
        };
        let layer = pack_far_layer(window, self.camera_anchor)?;
        self.far_lod_dirty = false;
        self.far_refresh_started += 1;
        self.apply_far_lod_refresh(layer, center, false)
    }

    fn cancel_pending_far_refresh(&mut self) {
        if let Some(pending) = &self.pending_far_refresh {
            pending.cancel.cancel();
        }
    }

    /// Resident revisions of chunks outside the near column cutout (the only chunks whose
    /// content can change far macro cells).
    fn far_outside_revisions(
        &self,
        center: ChunkPos,
        radius: i32,
    ) -> BTreeMap<ChunkPos, voxy_world::ChunkRevision> {
        let Some(world) = &self.world else {
            return BTreeMap::new();
        };
        world
            .resident_chunk_positions()
            .filter(|&pos| voxy_runtime::far_lod_chunk_edits_affect_far(center, radius, &[pos]))
            .filter_map(|pos| world.chunk(pos).map(|chunk| (pos, chunk.revision)))
            .collect()
    }

    /// True when any far-relevant input changed since `revisions` was captured.
    fn far_lod_inputs_changed(
        &self,
        revisions: &BTreeMap<ChunkPos, voxy_world::ChunkRevision>,
        center: ChunkPos,
        radius: i32,
    ) -> bool {
        let Some(world) = &self.world else {
            return true;
        };
        let outside =
            |pos: ChunkPos| voxy_runtime::far_lod_chunk_edits_affect_far(center, radius, &[pos]);
        world
            .resident_chunk_positions()
            .filter(|&pos| outside(pos))
            .any(|pos| {
                revisions
                    .get(&pos)
                    .is_none_or(|&rev| world.chunk(pos).is_none_or(|c| c.revision != rev))
            })
            || revisions
                .iter()
                .any(|(&pos, &rev)| world.chunk(pos).is_none_or(|c| c.revision != rev))
    }

    fn start_far_lod_refresh(&mut self) -> Result<(), String> {
        let center = self.terrain_center;
        let radius = self.terrain_radius;
        let layers = self.terrain_layers;
        let camera_anchor = self.camera_anchor;
        let source = self
            .far_lod_source
            .clone()
            .or_else(|| self.terrain_source.clone());
        let (Some(config), Some(cache), Some(source), Some(world)) = (
            self.far_lod.clone(),
            self.far_lod_cache.clone(),
            source,
            self.world.clone(),
        ) else {
            self.far_lod_dirty = false;
            return Ok(());
        };
        let source_revisions = self.far_outside_revisions(center, radius);
        let cancel = voxy_core::CancelToken::new();
        let worker_cancel = cancel.clone();
        let worker_cache = Arc::clone(&cache);
        let chunk_lights: BTreeMap<_, _> = self
            .derived_chunks
            .iter()
            .map(|(pos, chunk)| (*pos, chunk.light.clone()))
            .collect();
        let worker = std::thread::Builder::new()
            .name("voxy-far-refresh".into())
            .spawn(move || {
                let mut cache = worker_cache
                    .lock()
                    .map_err(|_| "far LOD cache poisoned".to_string())?;
                let window = voxy_runtime::refresh_far_lod_after_edits_layered_lit(
                    &source,
                    &world,
                    center,
                    radius,
                    layers,
                    &config,
                    &mut cache,
                    &chunk_lights,
                    &worker_cancel,
                )
                .map_err(|error| error.to_string())?;
                if worker_cancel.is_cancelled() {
                    return Err("far refresh cancelled".into());
                }
                pack_far_layer(window, camera_anchor)
            })
            .map_err(|error| error.to_string())?;
        self.far_lod_dirty = false;
        self.far_refresh_started += 1;
        self.pending_far_refresh = Some(PendingFarRefresh {
            center,
            radius,
            layers,
            camera_anchor,
            cancel,
            source_revisions,
            worker,
        });
        Ok(())
    }

    fn apply_far_lod_refresh(
        &mut self,
        layer: PreparedFarLayer,
        center: ChunkPos,
        prepacked: bool,
    ) -> Result<(), String> {
        let PreparedFarLayer {
            window,
            prepared,
            fingerprint,
        } = layer;
        self.far_refresh_completed += 1;
        if prepacked {
            self.far_refresh_prepacked += 1;
        }
        if self.far_lod_fingerprint == Some(fingerprint) {
            return Ok(());
        }
        let upload_started = Instant::now();
        let renderer = self
            .renderer
            .as_mut()
            .ok_or("terrain renderer unavailable")?;
        renderer
            .upload_prepared_far_lod(prepared)
            .map_err(|error| error.to_string())?;
        let upload_ms = upload_started.elapsed().as_secs_f64() * 1000.;
        self.far_refresh_uploads += 1;
        println!(
            "Voxy far LOD edit refresh: center={center:?} macro_chunks={} quads={} cache_hits={} cache_misses={} cache_volume_entries={} prepacked={prepacked} upload_ms={upload_ms:.3}",
            window.metrics.macro_chunks,
            window.metrics.quads,
            window.metrics.cache_hits,
            window.metrics.cache_misses,
            window.metrics.cache_volume_entries,
        );
        self.far_lod_chunks = window.metrics.macro_chunks;
        self.far_lod_quads = window.metrics.quads;
        self.far_lod_metrics = Some(window.metrics);
        self.far_lod_fingerprint = Some(fingerprint);
        Ok(())
    }

    #[expect(
        clippy::too_many_arguments,
        clippy::too_many_lines,
        reason = "publication keeps staging, upload, far-LOD metrics and state transitions atomic"
    )]
    fn publish_terrain_window(
        &mut self,
        center: ChunkPos,
        epoch: u64,
        prepared: voxy_runtime::PreparedTerrainWindow,
        derivation: Duration,
        background_content: TerrainContent,
        far_lod: Option<PreparedFarLayer>,
        archived: &BTreeMap<ChunkPos, voxy_world::ChunkRevision>,
    ) -> Result<(), String> {
        let publish_started = Instant::now();
        let renderer = self
            .renderer
            .as_mut()
            .ok_or("terrain renderer unavailable")?;
        let water = self
            .water_states
            .ok_or("terrain water states unavailable")?;
        let scene = BootstrapScene {
            anchor: center,
            world: prepared.world,
            chunks: prepared.chunks,
        };
        let near_chunks = scene.chunks.len();
        let near_quads: usize = scene
            .chunks
            .iter()
            .map(|chunk| chunk.mesh.quad_count())
            .sum();
        let content_started = Instant::now();
        // Reused mesh stamps cover the center, support and vertical trunk inputs.
        let content_reused = prepared.reused_chunks == scene.chunks.len();
        let content = if content_reused {
            background_content
        } else {
            TerrainContent::prepare(&scene, water, self.native_plants.as_ref())?
        };
        let content_time = content_started.elapsed();
        // Edits made during preparation may supersede the staged snapshot.
        let newer_evictions = prepared
            .evicted
            .iter()
            .filter(|chunk| archived.get(&chunk.pos) != Some(&chunk.revision))
            .cloned()
            .collect::<Vec<_>>();
        if !newer_evictions.is_empty() {
            self.terrain_archive
                .as_ref()
                .ok_or("terrain archive unavailable")?
                .save_evictions(&scene.world, &newer_evictions)
                .map_err(|error| error.to_string())?;
        }
        let upload_started = Instant::now();
        let near_prepacked = content.packed.is_some();
        let near_bytes = content
            .packed
            .as_ref()
            .map_or(0, |packed| packed.bytes() as u64);
        if let Some(packed) = content.packed {
            renderer.upload_prepared_lit_window(packed, self.camera_anchor, content.vegetation)
        } else {
            let uploads = scene
                .chunks
                .iter()
                .map(|chunk| (chunk.pos, &chunk.mesh, &chunk.light))
                .collect::<Vec<_>>();
            renderer.upload_lit_window(&uploads, self.camera_anchor, content.vegetation)
        }
        .map_err(|error| error.to_string())?;
        let upload_time = upload_started.elapsed();
        let near_upload_ms = upload_time.as_secs_f64() * 1000.;
        let mut far_upload_ms = 0.0_f32;
        match far_lod {
            Some(layer) => {
                let PreparedFarLayer {
                    window,
                    prepared,
                    fingerprint,
                } = layer;
                let upload_started = Instant::now();
                renderer
                    .upload_prepared_far_lod(prepared)
                    .map_err(|error| error.to_string())?;
                let upload_ms = upload_started.elapsed().as_secs_f64() * 1000.;
                far_upload_ms = upload_ms as f32;
                self.far_refresh_prepacked += 1;
                println!(
                    "Voxy far LOD: layers={} macro_candidates={} macro_chunks={} quads={} opaque={} cutout={} translucent={} elided={} generated_source_chunks={} resident_source_chunks={} masked_source_chunks={} cache_hits={} cache_misses={} cache_evictions={} cache_entries={} cache_bytes={} cache_volume_entries={} cache_volume_bytes={} prepacked=true upload_ms={upload_ms:.3}",
                    window.config.layers.len(),
                    window.metrics.macro_candidates,
                    window.metrics.macro_chunks,
                    window.metrics.quads,
                    window.metrics.opaque_quads,
                    window.metrics.cutout_quads,
                    window.metrics.translucent_quads,
                    window.metrics.elided_macro_chunks,
                    window.metrics.source_chunks_generated,
                    window.metrics.source_chunks_resident,
                    window.metrics.source_chunks_masked,
                    window.metrics.cache_hits,
                    window.metrics.cache_misses,
                    window.metrics.cache_evictions,
                    window.metrics.cache_entries,
                    window.metrics.cache_bytes,
                    window.metrics.cache_volume_entries,
                    window.metrics.cache_volume_bytes,
                );
                self.far_lod_chunks = window.metrics.macro_chunks;
                self.far_lod_quads = window.metrics.quads;
                self.far_lod_metrics = Some(window.metrics);
                self.far_lod_fingerprint = Some(fingerprint);
                self.far_lod_dirty = false;
            }
            None => {
                renderer.clear_far_lod();
                self.far_lod_chunks = 0;
                self.far_lod_quads = 0;
                self.far_lod_metrics = None;
                self.far_lod_fingerprint = None;
                self.far_lod_dirty = false;
            }
        }

        self.native_plants = content.plants;
        self.archived_terrain += prepared.evicted.len();
        self.archived_terrain -= prepared.restored.len();
        self.resident_positions = scene.chunks.iter().map(|chunk| chunk.pos).collect();
        self.derived_chunks = scene
            .chunks
            .into_iter()
            .map(|chunk| (chunk.pos, chunk))
            .collect();
        self.world = Some(scene.world);
        self.water_active = content.water;
        self.derivation_epoch = epoch;
        if let Some(pool) = &mut self.rebuild_pool {
            pool.cancel_pending();
        }
        self.rebuild_pending = None;
        self.dirty_chunks.clear();
        self.terrain_center = center;
        self.cancel_pending_far_refresh();
        if self.profile.is_some() {
            self.profile_full_publications += 1;
            self.profile_terrain_transitions += 1;
        }
        let content_ms = content_time.as_secs_f64() * 1000.;
        let publish_ms = publish_started.elapsed().as_secs_f64() * 1000.;
        let stats = &mut self.terrain_stats;
        stats.publications += 1;
        if near_prepacked {
            stats.near_prepacked += 1;
        } else {
            stats.near_raw_fallbacks += 1;
        }
        stats.last_near_upload_ms = near_upload_ms as f32;
        stats.max_near_upload_ms = stats.max_near_upload_ms.max(near_upload_ms as f32);
        stats.last_near_upload_bytes = near_bytes;
        stats.max_near_upload_bytes = stats.max_near_upload_bytes.max(near_bytes);
        stats.last_content_ms = content_ms as f32;
        stats.max_content_ms = stats.max_content_ms.max(content_ms as f32);
        stats.last_far_upload_ms = far_upload_ms;
        stats.max_far_upload_ms = stats.max_far_upload_ms.max(far_upload_ms);
        stats.last_publish_ms = publish_ms as f32;
        stats.max_publish_ms = stats.max_publish_ms.max(publish_ms as f32);
        println!(
            "Voxy terrain window published: center={center:?} visible={} near_quads={} far_chunks={} far_quads={} retained={} reused={} derive_ms={:.3} content_reused={content_reused} content_ms={content_ms:.3} upload_ms={near_upload_ms:.3} near_prepacked={near_prepacked} near_bytes={near_bytes} far_upload_ms={far_upload_ms:.3} publish_ms={publish_ms:.3}",
            near_chunks,
            near_quads,
            self.far_lod_chunks,
            self.far_lod_quads,
            self.archived_terrain,
            prepared.reused_chunks,
            derivation.as_secs_f64() * 1000.,
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_terrain_center_tracks_anchor_for_streaming_and_far_lod() {
        let anchor = ChunkPos { x: 7, y: 0, z: -4 };
        assert_eq!(initial_terrain_center(anchor, false, false), None);
        assert_eq!(initial_terrain_center(anchor, true, false), Some(anchor));
        assert_eq!(initial_terrain_center(anchor, false, true), Some(anchor));
        assert_eq!(initial_terrain_center(anchor, true, true), Some(anchor));
    }

    #[test]
    fn near_window_selection_spans_configured_layers_only() {
        let center = ChunkPos { x: 2, y: 5, z: -3 };
        let at = |x, y, z| ChunkPos { x, y, z };
        // Default one-layer window keeps the historical single Y layer.
        assert!(position_in_near_window(at(2, 5, -3), center, 1, 1));
        assert!(position_in_near_window(at(3, 5, -2), center, 1, 1));
        assert!(!position_in_near_window(at(2, 6, -3), center, 1, 1));
        assert!(!position_in_near_window(at(4, 5, -3), center, 1, 1));
        // Multi-layer windows include the full vertical column range and reject Y
        // outside `center.y .. center.y + layers`.
        for y in 5..8 {
            assert!(position_in_near_window(at(2, y, -3), center, 1, 3));
        }
        assert!(!position_in_near_window(at(2, 4, -3), center, 1, 3));
        assert!(!position_in_near_window(at(2, 8, -3), center, 1, 3));
        assert!(!position_in_near_window(at(4, 6, -3), center, 1, 3));
        // Zero/negative fallback behaves like one layer (tests use `Default`).
        assert!(position_in_near_window(at(2, 5, -3), center, 1, 0));
        assert!(!position_in_near_window(at(2, 6, -3), center, 1, 0));
    }

    #[test]
    fn app_startup_scene_supports_layered_near_and_far_cutout() {
        let (scene, source) =
            crate::bootstrap::build_startup_scene(voxy_render::GraphicsOptions::default(), 0, 2)
                .unwrap();
        assert_eq!(scene.chunks.len(), 2);
        assert!(scene.chunks.iter().any(|chunk| chunk.pos.y == 1));
        assert!(scene.world.chunk(ChunkPos { x: 0, y: 2, z: 0 }).is_some());
        // The startup scene already owns its full layered halo, so a layered window
        // reproduces the same visible layered chunks; the layered far build masks the
        // near columns.
        let prepared = source
            .prepare_window_layered(
                &scene.world,
                &BTreeMap::new(),
                scene.anchor,
                0,
                2,
                1,
                &voxy_core::CancelToken::new(),
            )
            .unwrap();
        assert_eq!(prepared.chunks.len(), 2);
        assert_eq!(prepared.reused_chunks, 0);
        let mut prepared_positions: Vec<_> =
            prepared.chunks.iter().map(|chunk| chunk.pos).collect();
        let mut scene_positions: Vec<_> = scene.chunks.iter().map(|chunk| chunk.pos).collect();
        prepared_positions.sort();
        scene_positions.sort();
        assert_eq!(prepared_positions, scene_positions);
        let config = voxy_runtime::FarLodConfig::single(1, 1).unwrap();
        let budget = voxy_runtime::far_lod_budget_usage_layered(&config, 2).unwrap();
        let far = voxy_runtime::build_far_lod_window_layered(
            &source,
            &scene.world,
            scene.anchor,
            0,
            2,
            &config,
            &voxy_core::CancelToken::new(),
        )
        .unwrap();
        assert!(far.metrics.masked_cells > 0);
        assert!(far.metrics.macro_candidates <= budget.macro_candidates);
        assert!(
            far.metrics.source_chunks_generated + far.metrics.source_chunks_resident
                <= budget.source_chunks
        );
    }

    #[test]
    fn terrain_prepare_packs_near_and_far_off_main_with_camera_anchor() {
        let (scene, source) =
            crate::bootstrap::build_startup_scene(voxy_render::GraphicsOptions::default(), 0, 2)
                .unwrap();
        let archive = voxy_runtime::TerrainArchive::new().unwrap();
        let water = crate::bootstrap::bootstrap_water_states(&scene.world).unwrap();
        let center = scene.anchor;
        let camera_anchor = ChunkPos {
            x: center.x + 1,
            y: center.y,
            z: center.z - 1,
        };
        let config = voxy_runtime::FarLodConfig::single(1, 1).unwrap();
        let request = TerrainRequest {
            requested: Instant::now(),
            center,
            radius: 0,
            layers: 2,
            camera_anchor,
            far_lod: Some(FarLodBuild {
                config,
                cache: Arc::new(std::sync::Mutex::new(voxy_runtime::FarLodCache::default())),
            }),
            cancel: voxy_core::CancelToken::new(),
            existing: BTreeMap::new(),
        };
        let prepared =
            TerrainPreparation::prepare(&source, &archive, &scene.world, request, water, None)
                .unwrap();
        let packed = prepared
            .content
            .packed
            .as_ref()
            .expect("near window must be packed in the worker");
        assert_eq!(packed.camera_anchor(), camera_anchor);
        assert!(packed.bytes() > 0);
        assert!(prepared.far_lod.is_some());
        // Worker-side pack is relative to the camera anchor; main-loop reanchor is a no-op.
        let staged = prepared.content.packed.expect("packed near window");
        assert!(staged.bytes() > 0);
        assert_eq!(staged.camera_anchor(), camera_anchor);
        // Quantify the CPU work moved off the main loop (packing ~all near quads/light).
        let inputs: Vec<_> = prepared
            .meshes
            .values()
            .map(|chunk| (chunk.pos, &chunk.mesh, &chunk.light))
            .collect();
        let quads: usize = inputs.iter().map(|(_, mesh, _)| mesh.quad_count()).sum();
        let reserve: usize = inputs
            .iter()
            .map(|(_, mesh, _)| (mesh.quad_count() / 4).clamp(16, 64))
            .sum();
        assert!(
            quads + reserve > quads.max(1).next_power_of_two(),
            "test scene must exercise the reserve-overflow prepack path (quads={quads} reserve={reserve})"
        );
        let started = Instant::now();
        let mut packed_bytes = 0usize;
        for _ in 0..20 {
            let packed = voxy_render::PreparedLitWindow::try_pack(&inputs, camera_anchor)
                .unwrap()
                .expect("prepack");
            packed_bytes = packed.bytes();
            assert_eq!(packed.camera_anchor(), camera_anchor);
        }
        let pack_cpu_ms = started.elapsed().as_secs_f64() * 1000.0 / 20.0;
        println!(
            "Voxy terrain near prepack (worker-side): chunks={} quads={} bytes={packed_bytes} pack_cpu_ms={pack_cpu_ms:.3}",
            inputs.len(),
            quads
        );
        let stats = TerrainPublicationStats::default();
        assert_eq!(stats.publications, 0);
    }

    #[test]
    fn source_change_retries_worker_before_main_derive_fallback() {
        assert!(source_change_uses_worker_refresh(0));
        assert!(source_change_uses_worker_refresh(1));
        assert!(!source_change_uses_worker_refresh(
            MAX_TERRAIN_WORKER_REFRESHES
        ));
        assert_eq!(MAX_TERRAIN_WORKER_REFRESHES, 2);
    }

    #[test]
    fn far_prepack_stages_worker_quads_and_fingerprint() {
        let (scene, source) =
            crate::bootstrap::build_startup_scene(voxy_render::GraphicsOptions::default(), 0, 2)
                .unwrap();
        let config = voxy_runtime::FarLodConfig::single(1, 1).unwrap();
        let window = voxy_runtime::build_far_lod_window_layered(
            &source,
            &scene.world,
            scene.anchor,
            0,
            2,
            &config,
            &voxy_core::CancelToken::new(),
        )
        .unwrap();
        let expected_fingerprint = window.fingerprint();
        let expected_quads = window.metrics.quads;
        let layer = pack_far_layer(window, scene.anchor).unwrap();
        assert_eq!(layer.fingerprint, expected_fingerprint);
        assert_eq!(layer.prepared.quad_count() as usize, expected_quads);
        assert!(layer.prepared.chunk_count() > 0);
        assert_eq!(layer.prepared.camera_anchor(), scene.anchor);
        assert_eq!(layer.window.metrics.quads, expected_quads);
        // Round-27 coarse macro light: build with transported scene chunk lights and measure
        // build/pack cost + upload bytes (offscreen/CPU only; no windowed run).
        let lights: BTreeMap<_, _> = scene
            .chunks
            .iter()
            .map(|chunk| (chunk.pos, chunk.light.clone()))
            .collect();
        let mut lit_cache = voxy_runtime::FarLodCache::default();
        let build_started = Instant::now();
        let lit_window = voxy_runtime::build_far_lod_window_with_cache_layered_lit(
            &source,
            &scene.world,
            scene.anchor,
            0,
            2,
            &config,
            &mut lit_cache,
            &lights,
            &voxy_core::CancelToken::new(),
        )
        .unwrap();
        let lit_build_ms = build_started.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(lit_window.metrics.light_quads, lit_window.metrics.quads);
        for chunk in &lit_window.chunks {
            assert_eq!(chunk.quad_light.len(), chunk.mesh.quad_count());
        }
        let encoded_light: Vec<Vec<u32>> = lit_window
            .chunks
            .iter()
            .map(|chunk| {
                chunk
                    .quad_light
                    .iter()
                    .map(|light| light.encode())
                    .collect()
            })
            .collect();
        let lit_chunks: Vec<_> = lit_window
            .chunks
            .iter()
            .zip(&encoded_light)
            .map(|(chunk, light)| (chunk.pos, &chunk.mesh, light.as_slice()))
            .collect();
        let legacy_chunks: Vec<_> = lit_window
            .chunks
            .iter()
            .map(|chunk| (chunk.pos, &chunk.mesh))
            .collect();
        let pack_started = Instant::now();
        let mut packed_bytes = 0usize;
        for _ in 0..10 {
            let prepared =
                voxy_render::PreparedFarLod::try_pack_with_light(&lit_chunks, scene.anchor)
                    .unwrap();
            packed_bytes = prepared.bytes();
            assert_eq!(prepared.quad_count() as usize, lit_window.metrics.quads);
        }
        let lit_pack_ms = pack_started.elapsed().as_secs_f64() * 1000.0 / 10.0;
        let legacy_prepared =
            voxy_render::PreparedFarLod::try_pack(&legacy_chunks, scene.anchor).unwrap();
        assert_eq!(legacy_prepared.bytes(), packed_bytes);
        println!(
            "far macro light metrics: macros={} quads={} light_quads={} sun_occluded={} block_lit={} sky_open={} lit_build_ms={lit_build_ms:.3} lit_pack_ms={lit_pack_ms:.3} upload_bytes={packed_bytes} far_gpu_quad_bytes={} transport_changed={}",
            lit_window.metrics.macro_chunks,
            lit_window.metrics.quads,
            lit_window.metrics.light_quads,
            lit_window.metrics.sun_occluded_quads,
            lit_window.metrics.block_lit_quads,
            lit_window.metrics.sky_open_quads,
            std::mem::size_of::<voxy_render::FarGpuQuad>(),
            lit_window.fingerprint() != layer.fingerprint,
        );
    }

    #[test]
    fn far_refresh_inputs_ignore_near_cutout_edits() {
        let (scene, source) =
            crate::bootstrap::build_startup_scene(voxy_render::GraphicsOptions::default(), 0, 2)
                .unwrap();
        let anchor = scene.anchor;
        let mut app = VoxyApp {
            world: Some(scene.world),
            far_lod_source: Some(Arc::new(source)),
            terrain_center: anchor,
            terrain_radius: 0,
            terrain_layers: 2,
            ..Default::default()
        };
        let revisions = app.far_outside_revisions(anchor, 0);
        assert!(
            !revisions.is_empty(),
            "halo chunks lie outside the near cutout"
        );
        assert!(!app.far_lod_inputs_changed(&revisions, anchor, 0));
        let registry = app.world.as_ref().unwrap().registry_handle();
        let air = registry
            .find(&voxy_world::ResourceKey::parse("voxy:air").unwrap())
            .unwrap();
        let stone = registry
            .find(&voxy_world::ResourceKey::parse("voxy:stone").unwrap())
            .unwrap();
        let edit = |app: &mut VoxyApp, x: i64, y: i64, z: i64| {
            let world = app.world.as_mut().unwrap();
            let pos = voxy_core::VoxelPos { x, y, z };
            let current = match world.sample(pos) {
                voxy_world::Sample::Loaded(block) => block,
                _ => stone,
            };
            let block = if current == stone { air } else { stone };
            world
                .commit(voxy_world::EditTxn {
                    source: voxy_world::EditSource::Simulation,
                    expected: Vec::new(),
                    writes: vec![voxy_world::VoxelWrite { pos, block }],
                })
                .unwrap();
        };
        // Edit in the near column chunk (0,0,0): outside-near revisions stay identical, so
        // no far rebuild is scheduled (the cutout masks those columns).
        edit(&mut app, 16, 20, 16);
        assert!(!app.far_lod_inputs_changed(&revisions, anchor, 0));
        // Edit in a halo chunk (-1,0,0) outside the near cutout: far inputs changed.
        edit(&mut app, -16, 20, 16);
        assert!(app.far_lod_inputs_changed(&revisions, anchor, 0));
    }

    #[test]
    fn far_refresh_runs_off_main_thread_and_coalesces_edits() {
        let (scene, source) =
            crate::bootstrap::build_startup_scene(voxy_render::GraphicsOptions::default(), 0, 2)
                .unwrap();
        let anchor = scene.anchor;
        let config = voxy_runtime::FarLodConfig::single(1, 1).unwrap();
        let expected = voxy_runtime::build_far_lod_window_layered(
            &source,
            &scene.world,
            anchor,
            0,
            2,
            &config,
            &voxy_core::CancelToken::new(),
        )
        .unwrap();
        let expected_fingerprint = expected.fingerprint();
        let mut app = VoxyApp {
            world: Some(scene.world),
            far_lod: Some(config),
            far_lod_cache: Some(Arc::new(std::sync::Mutex::new(
                voxy_runtime::FarLodCache::default(),
            ))),
            far_lod_source: Some(Arc::new(source)),
            terrain_center: anchor,
            terrain_radius: 0,
            terrain_layers: 2,
            far_lod_fingerprint: Some(expected_fingerprint),
            far_lod_dirty: true,
            ..Default::default()
        };
        let started = Instant::now();
        app.refresh_far_lod_after_edits().unwrap();
        assert!(
            started.elapsed() < Duration::from_millis(20),
            "starting far refresh must not block on the build"
        );
        assert!(app.pending_far_refresh.is_some());
        // Simulate an edit arriving while the worker runs: it coalesces into a follow-up.
        app.far_lod_dirty = true;
        let wait_finished = |app: &mut VoxyApp| {
            let deadline = Instant::now() + Duration::from_secs(10);
            while app
                .pending_far_refresh
                .as_ref()
                .is_some_and(|pending| !pending.worker.is_finished())
            {
                assert!(
                    Instant::now() < deadline,
                    "far refresh worker did not finish"
                );
                std::thread::sleep(Duration::from_millis(2));
            }
        };
        wait_finished(&mut app);
        // First completion applies (fingerprint unchanged -> no renderer needed) and
        // immediately starts the coalesced follow-up because dirty was set again.
        app.refresh_far_lod_after_edits().unwrap();
        assert!(app.pending_far_refresh.is_some());
        assert_eq!(app.far_lod_fingerprint, Some(expected_fingerprint));
        wait_finished(&mut app);
        app.refresh_far_lod_after_edits().unwrap();
        assert!(app.pending_far_refresh.is_none());
        assert!(!app.far_lod_dirty);
        assert_eq!(app.far_lod_fingerprint, Some(expected_fingerprint));
    }

    fn far_refresh_test_app() -> (VoxyApp, ChunkPos, Arc<voxy_runtime::BootstrapTerrainSource>) {
        let (scene, source) =
            crate::bootstrap::build_startup_scene(voxy_render::GraphicsOptions::default(), 0, 2)
                .unwrap();
        let anchor = scene.anchor;
        let config = voxy_runtime::FarLodConfig::single(1, 1).unwrap();
        let source = Arc::new(source);
        let app = VoxyApp {
            world: Some(scene.world),
            far_lod: Some(config),
            far_lod_cache: Some(Arc::new(std::sync::Mutex::new(
                voxy_runtime::FarLodCache::default(),
            ))),
            far_lod_source: Some(Arc::clone(&source)),
            terrain_center: anchor,
            terrain_radius: 0,
            terrain_layers: 2,
            ..Default::default()
        };
        (app, anchor, source)
    }

    fn wait_far_refresh_finished(app: &mut VoxyApp) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while app
            .pending_far_refresh
            .as_ref()
            .is_some_and(|pending| !pending.worker.is_finished())
        {
            assert!(
                Instant::now() < deadline,
                "far refresh worker did not finish"
            );
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn far_refresh_cancellation_discards_pending_build_on_terrain_publish() {
        let (mut app, _, _) = far_refresh_test_app();
        app.far_lod_dirty = true;
        app.refresh_far_lod_after_edits().unwrap();
        assert_eq!(app.far_refresh_started, 1);
        assert!(app.pending_far_refresh.is_some());
        // The terrain request/publish paths call `cancel_pending_far_refresh` before the
        // worker result is polled; even if the worker already finished, the cancel token
        // must make the result get discarded and counted as cancelled (no apply/upload).
        app.cancel_pending_far_refresh();
        wait_far_refresh_finished(&mut app);
        app.refresh_far_lod_after_edits().unwrap();
        assert!(app.pending_far_refresh.is_none());
        assert_eq!(app.far_refresh_cancelled, 1);
        assert_eq!(app.far_refresh_completed, 0);
        assert_eq!(app.far_refresh_uploads, 0);
        assert_eq!(app.far_refresh_stale, 0);
        assert_eq!(app.far_refresh_started, 1);
        assert_eq!(
            app.far_refresh_prepacked, 0,
            "a cancelled pending build must not be counted as prepacked/applied"
        );
        assert_eq!(app.far_lod_fingerprint, None);
        assert!(!app.far_lod_dirty);
    }

    #[test]
    fn far_refresh_stale_center_discards_old_build_and_rebuilds_at_new_center() {
        let (mut app, anchor, source) = far_refresh_test_app();
        let next_center = ChunkPos {
            x: anchor.x + 1,
            ..anchor
        };
        let world = app.world.as_ref().unwrap();
        let config = app.far_lod.as_ref().unwrap();
        let expected_next = voxy_runtime::build_far_lod_window_layered(
            &source,
            world,
            next_center,
            0,
            2,
            config,
            &voxy_core::CancelToken::new(),
        )
        .unwrap()
        .fingerprint();
        app.far_lod_dirty = true;
        app.refresh_far_lod_after_edits().unwrap();
        assert_eq!(app.far_refresh_started, 1);
        assert_eq!(
            app.pending_far_refresh
                .as_ref()
                .map(|pending| pending.center),
            Some(anchor)
        );
        // A terrain window replacement moved the center while the old build was running.
        // The finished-but-stale build must be discarded, counted as cancelled, and the
        // still-dirty flag must schedule one follow-up build for the new center.
        app.terrain_center = next_center;
        app.far_lod_dirty = true;
        wait_far_refresh_finished(&mut app);
        app.refresh_far_lod_after_edits().unwrap();
        assert_eq!(app.far_refresh_cancelled, 1);
        assert_eq!(app.far_refresh_completed, 0);
        assert_eq!(app.far_refresh_uploads, 0);
        assert_eq!(app.far_refresh_started, 2);
        assert_eq!(
            app.pending_far_refresh
                .as_ref()
                .map(|pending| pending.center),
            Some(next_center)
        );
        // Pretend the renderer already holds the next-center far layer so the follow-up
        // takes the fingerprint-skip path without needing a GPU renderer in this unit test.
        app.far_lod_fingerprint = Some(expected_next);
        wait_far_refresh_finished(&mut app);
        app.refresh_far_lod_after_edits().unwrap();
        assert!(app.pending_far_refresh.is_none());
        assert_eq!(app.far_refresh_cancelled, 1);
        assert_eq!(app.far_refresh_completed, 1);
        assert_eq!(app.far_refresh_prepacked, 1);
        assert_eq!(app.far_refresh_uploads, 0);
        assert_eq!(app.far_lod_fingerprint, Some(expected_next));
        assert!(!app.far_lod_dirty);
    }
}
