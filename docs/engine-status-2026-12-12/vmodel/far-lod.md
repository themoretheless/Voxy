# Far-LOD macro chunks: stitching, layered near windows, photoreal draws and cache

Round-20 evidence for the ENG-09 far-LOD layer (`voxy_world::macro_chunk`,
`voxy_mesher::macro_lod`, `voxy_runtime::far_lod`, `voxy_runtime::bootstrap`,
`voxy_render::renderer::far_lod`, `voxy_app`). Default (no `--far-lod`, no
`--terrain-layers`) rendering is unchanged; the far layer remains opt-in via `--far-lod`,
`--far-lod-lod 1|2`, `--far-lod-radius 1..4`.

## Reproducible release timing

Run on this Mac (aarch64, Metal) against the default hierarchy
(`lod=1` radius 2 + `lod=2` radius 2), near radius 1, near layers 1, real
`ProceduralTerrainGenerator`:

```sh
cargo test --locked --release -p voxy_runtime --lib real_generator_hierarchy -- --nocapture
```

Measured output (2026-12-16, round 20):

- cold build: **256.8 ms** — 49 macro candidates, 45 macro chunks, 4 elided,
  92,464 quads (92,282 opaque / 182 translucent), 37,465 cutout-masked cells,
  1,550 generated + 50 resident source chunks.
- warm rebuild (same center, shared `FarLodCache`): **3.66 ms** — 45/45 mesh hits,
  49/49 raw-volume hits, 0 source chunks generated.
- moved center (+1 chunk): **24.0 ms** — 26 mesh hits / 19 misses (edited cutout row),
  49/49 raw-volume hits, 0 source chunks generated.
- cache residency after the run: 45 meshes / 1.31 MB + 49 raw macro volumes / 6.42 MB
  (bounded by 192 entries and 16 MiB per cache, LRU eviction).
- layered tall-terrain test (`layered_near_window_owns_tall_terrain_columns_and_masks_far_cutout_above_64`,
  3 near layers, terrain height 70, far config `single(1,1)`): **0.02 s** release.

## Multi-layer near windows (`--terrain-layers 1..=4`)

`--terrain-layers N` (default 1) spans `N` vertical near chunk layers starting at the
terrain base (`center.y`), i.e. `N` layers cover blocks `0 .. 32*N`. Runtime support:

- `terrain_window_positions_layered`: visible `(2r+1)^2 * N`; halo `(2r+3)^2 * (N+2)` with
  one chunk below and one above. Caps: visible `<= 1024`, halo `<= 4096`
  (`MAX_TERRAIN_LAYERS = 4`, `MAX_TERRAIN_WINDOW_CHUNKS = 1024`,
  `MAX_TERRAIN_HALO_CHUNKS = 4096`). `validate_terrain_window(radius, layers)` and app
  `terrain_options::validate_options` reject invalid or oversized combinations before
  window creation (e.g. radius 8 + 4 layers: 1156 visible > 1024).
- `BootstrapTerrainSource::generate_window_layered` / `prepare_window_layered` and
  `build_streamable_generated_scene_layered` generate the full layered halo and derive
  visible chunks. `layers = 1` keeps the old paths byte-identical (tested).
- Vertical lighting: multi-layer windows derive through
  `rebuild_vertical_controlled` (`build_light_with_neighbor_volumes`, top-down sky
  propagation); buried layers receive no sky, the top layer above the surface is lit
  (tested with a 70-block custom generator: middle layer light bytes all zero, top layer
  nonzero). App background rebuilds already select the vertical worker path when dirty
  positions span Y layers.
- App terrain window: `TerrainRequest.layers` drives layered generation/archive loading
  (merged per-layer `load_window` calls cover the full halo without changing the archive
  API), layered far builds/refreshes (`build_far_lod_window_with_cache_layered`,
  `refresh_far_lod_after_edits_layered`), `terrain_meshes_for` near-layer selection, and
  packed/fallback near uploads (up to 1024 chunks; `PreparedLitWindow` already carries
  per-chunk relative Y origins). Startup far builds and edit refreshes pass
  `terrain_layers`.
- App tests: `app_startup_scene_supports_layered_near_and_far_cutout` builds a 2-layer
  startup scene through `voxy_app::bootstrap::build_startup_scene`, verifies the layered
  halo/visible chunks, `prepare_window_layered` derivation and layered far cutout;
  `near_window_selection_spans_configured_layers_only` covers near upload selection;
  `terrain_layers_defaults_validates_parse_and_combined_window_budget` covers CLI parsing
  and combined radius/layers/far budget validation.

### Height assumption (near columns)

Terrain in the near window's columns must fit within **`32 * terrain-layers`** blocks
starting at `center.y * 32` (2 layers = blocks 0..64, 3 layers = 0..96, 4 layers =
0..128). The near window only contains the visible chunk layers, and the far cutout masks
the **full near columns** across the selected macro Y range (full-height xz columns, see
`far_lod::plan_layers`/`candidate_cutout`). Terrain rising above the near window inside
those columns is therefore absent from the near chunks and also masked out of the far
layer — it becomes a sky gap. Pick `--terrain-layers` for the tallest near-column terrain;
far-only terrain outside the near columns is unaffected. Custom/high generators with
overhangs or caves above `32 * layers` in near columns hit the same assumption.

### Layered incremental lighting guarantee

Incremental rebuilds for layered windows derive the **complete visible layered window**
instead of only the dirty chunks. `voxy_runtime::incremental_rebuild_positions` (used by
the app's `start_rebuild` via `next_rebuild_positions`) returns:

- resident chunks spanning one Y layer: the dirty visible chunks only — the historical
  single-layer local rebuild, bit-compatible and unchanged;
- resident chunks spanning multiple Y layers: the full visible layered window. The
  vertical rebuild (`rebuild_vertical_chunks_from_snapshots`) then sees every resident
  layer above and below an edit in its `resident_set`/`neighbor_lights`, so overhangs and
  caves in layers above the dirty set keep exactly the full-build lighting (a dirty-only
  subset would treat the missing layer above as open sky and sky-light the cavity).

Regression `layered_incremental_overhang_rebuild_with_full_context_matches_full_derivation`
(3 layers, solid 0..=59, enclosed air cavity 60..=67 under a y2 ceiling 68..=70):

- full layered build light summaries: y0=(0,0), y1=(0,0), y2=(25600,6144000);
- old dirty-only `{y0,y1}` vertical rebuild: y1=(4096,983040) — mismatches full (the
  verifier round-20 repro);
- fixed full-visible layered rebuild: all chunks match full lights **and** meshes;
- simulated app edit at y0 (`invalidated_derived_chunks` covers y0,y1, not y2): the
  full-visible rebuild matches a full `prepare_window_layered` derivation after the edit.

Direct callers of `rebuild_vertical_chunks_from_snapshots` must pass the complete visible
layered position set for exact lighting; dirty-subset calls are only exact when there are
no resident layers above the dirty set. App tests: `next_rebuild_positions_uses_full_layered_window_and_dirty_single_layer`,
`incremental_rebuild_positions_expands_only_layered_windows`.

Layered rebuild work is bounded by the visible window cap (≤1024 chunks; typical radius 1
with 3 layers = 27 chunks); it runs on the background rebuild worker. Single-layer
windows keep the dirty-only local path.
- Far cutout: the near horizontal columns are masked across every selected macro Y layer;
  far candidates/cache keys include near layers via cutout masks and content hashes.

Budget agreement for layered far windows (worst case at `near_radius = 0`, monotone in
`near_layers`; default hierarchy `[lod1 r2, lod2 r2]`):

| near_layers | candidates | source chunks | result |
|---:|---:|---:|---|
| 8 | 150 | 3200 | fits (`max_near_layers_within_budget() == 8`) |
| 9 | 200 | 4800 | `SourceBudget` (4096 limit) |
| 12 | 225 | 4800 | `SourceBudget` (4096 limit) |
| 16 | 300 | 6400 | `MacroBudget` (256 limit) |

The app parser has no far-layer flag of its own: it validates the default layer count via
`FarLodConfig::validate_for_near_layers(terrain_layers)` for every accepted combination
(CLI layers are capped at 4, so accepted far configs fit); runtime builds still enforce
actual masked usage.

## Far photoreal / bodycam draws

`far_photoreal.wgsl` + `pipelines::create_far_photoreal_pipelines` +
`Renderer::far_photoreal_pipeline` draw far macro chunks in the photoreal/bodycam capture
pass (`encode_bodycam_passes_with_scene`) using the 320-byte `PhotorealCamera` uniform and
the linear HDR `Rgba16Float` target, with the same material atlas, reverse-Z depth,
opaque/cutout-before-near and back-to-front translucent ordering and macro frustum culling
as the primary far path.

Lighting is a documented **consistent subset** of `voxel_photoreal.wgsl`: the same CIE
overcast sky radiance (`zenith (1.52,1.70,1.96)`, ground `(0.25,0.21,0.17)`), cloud-break
sun direction `(0.42,0.82,0.38)` at 0.55× radiance, rock/moss/soil/water palette, porous
wet darkening, coarse macro AO, tactical flashlight hotspot/spill + GGX specular, and
atmospheric fog. Omitted because far macros carry no per-voxel light or fine detail:
3D light-field sampling, ray-marched sun shadows, FBM micro-relief/anti-aliased normals,
puddles/ripples, sky/environment reflections, and the volumetric dust beam. Material
roughness/specular use simplified constants. The near photoreal path is unchanged.

GPU evidence (Metal offscreen, HDR Rgba16Float target, far-only / near-only / both):

```sh
cargo test --locked -p voxy_render --lib metal_offscreen_bodycam_photoreal -- --nocapture
cargo test --locked -p voxy_render --lib metal_offscreen_draws_far_and_near_to_far_handoff -- --nocapture
cargo test --locked -p voxy_render --lib far_photoreal
```

Measured output (2026-12-16):

- Primary LCD far path (`far_lod.wgsl`, `Rgba8UnormSrgb` handoff), 64x64 and 1920x1080:
  - 64x64: far_bright=704 (far_mid=0), near_mid=240 (near_bright=0),
    both_bright=704, both_mid=240.
  - 1920x1080: far_bright=220524 (far_mid=0), near_mid=72800 (near_bright=0),
    both_bright=220524, both_mid=72800; centre pixel equals near-only (near
    overwrites far at the handoff).
- 64x64: far_lit=1404, near_lit=264, both_far=1224, both_near=264; centre pixel equals
  near-only (near occludes far) and far/near shading differ.
- 1920x1080: far_lit=438482, near_lit=78320, both_far=382554, both_near=78320; same
  occlusion/handoff assertions at full HD.
- `noop_backend_validates_far_photoreal_pipeline_in_bodycam_pass` validates the pipeline
  and encoded layers on the noop backend.

## Other round-19/20 behavior (retained)

- Stitching: `seam_sides`/`cutout` curtains on macro seams and cutout walls replace covered
  regular wall faces (no gaps/duplicates); coarse AO; cache schema 2.
- Edit refresh: `refresh_far_lod_after_edits(_layered)` rebuilds only affected macros +
  same-LOD neighbors (9 misses / 16 hits, 1 volume miss / 24 hits, 0 source generation) and
  app uploads the refreshed far layer without re-deriving the near window.
- `far_lod_budget_usage_layered`, `FarLodConfig::{budget_usage_layered,
  validate_for_near_layers, max_near_layers_within_budget}`, `FAR_LOD_PHOTOREAL_POLICY`.
- Cache implementation lives in `crates/voxy_runtime/src/far_lod/cache.rs`; production
  files stay under the 1500-line budget.

## Verification

- `cargo test --locked -p voxy_world -p voxy_mesher -p voxy_runtime -p voxy_render --lib`
  → world 39, mesher 19, runtime 60, render 417 passed / 76 ignored.
- `cargo test --locked -p voxy_app --bin voxy_app` → 56 passed / 3 ignored;
  `-p voxy_shell --lib` → 32 passed.
- `cargo test --locked -p voxy_render --lib metal_offscreen_draws_far_and_near_to_far_handoff`
  and `metal_offscreen_bodycam_photoreal_pass_draws_far_and_near_occludes_handoff` → ok
  (both run 64x64 and 1920x1080).
- `cargo clippy --locked --no-deps -p voxy_world -p voxy_mesher -p voxy_runtime -p
  voxy_render -p voxy_app --all-targets -- -D warnings` → clean for all changed crates.
  Full workspace clippy at task-133 hand-off had one remaining external lint in
  concurrent physics-joints work (`crates/physics/src/oriented_joints_3d/solver.rs`),
  outside this task's scope; re-run once the physics agents settle. The app/runtime/
  render/shell/tools changes in this task are clippy-clean.
- `cargo test --locked -p voxy_depgraph --offline` → all module-tree and production
  line-budget checks pass (no oversized files in this task; `far_lod.rs` + `far_lod/cache.rs`
  both under 1500 production lines).
- rustfmt check on changed files → clean; `git diff --check` → 0;
  `python3 -m unittest tools/test_qualify_window_stress.py` → 13 tests OK. Full
  `cargo fmt --all -- --check` at task-133 hand-off had only an external physics-joints
  test file (`crates/physics/tests/oriented_joints_3d.rs`).

## Windowed 1920x1080 stress qualification (round 21)

Windowed runs on this Mac's built-in 120 Hz display with `--far-lod --terrain-layers 2`
are documented in [`window-stress.md`](../window-stress.md) with raw artifacts under
`window-stress/feature/` and `window-stress/optimization/`:

- 3-pair baseline/layered/far-lod feature run: baseline p99 8.82 ms / median max 10.30 ms;
  layered p99 8.91 ms; far-lod p99 9.72 ms / median max 11.92 ms; mean presented FPS
  120.0; GPU primary pass p99 5.0–5.3 ms. Strict 8.33 ms target fails on 120 Hz pacing
  (refresh quantum 8.3333 ms; ~50% of intervals exceed 8.33 ms by quantization/jitter).
- 5-pair before/after optimization A/B (far-lod): far-dirty revision filtering + coalesced
  background far refresh cut median max from **32.17 ms → 10.82 ms** (−66.4%), p99 from
  **9.37 → 8.70 ms** (−7.2%), >12 ms intervals from **48 total (median 8/run) → 1 total
  (median 0/run; one 16.65 ms render spike)**, `far_refresh` stage max from **median
  31.530 ms → 0.092 ms** (max across runs 31.583 → 0.094 ms). Remaining tail is
  render/acquire/compositor, not far/terrain preparation (`terrain_window` max 0.82 ms,
  `rebuild_poll` 0.42 ms).

## Gaps / residuals

- Live windowed `--far-lod --terrain-layers` runs are now available and archived
  (`window-stress/feature`, `window-stress/optimization`, 9 + 10 runs at physical
  1920×1080 on the built-in 120 Hz display). Remaining display/post gap: the terrain
  profile measures the primary voxel pass, not a bodycam frame through CMOS/ISP post;
  photoreal/bodycam far draws are covered by the Metal offscreen HDR tests above.
- Far photoreal shading is the subset above, not full `voxel_photoreal.wgsl`: distant far
  terrain omits per-voxel light, ray shadows, puddles/reflections and dust, so near/far
  photoreal brightness can differ slightly at the horizon.
- App far edit refresh runs on a coalesced background worker (`PendingFarRefresh`) and
  only uploads the finished layer on the main loop (a full far-buffer replacement; CPU/cache
  rebuild is incremental). Edits while a refresh runs coalesce into one follow-up; only
  edited chunks outside the near-cutout columns trigger a refresh (neighbor-only
  invalidations and near-cutout edits no longer cause false far rebuilds). See
  `docs/engine-status-2026-12-12/window-stress.md` for windowed measurements.
- Layered incremental rebuilds recompute the complete visible layered window (correct
  overhang/cave lighting) rather than only dirty columns; this is bounded by the visible
  window cap and runs on the background rebuild worker, but is more work than a
  dirty-subset rebuild when many chunks are resident.
- Near layers start at the terrain base (`center.y` = 0); windows taller than 4 layers are
  not supported. Layered far windows with a large near radius can fit even if worst-case
  budget at radius 0 exceeds limits (runtime checks actual masked usage).
- Cache remains session-scoped and assumes a deterministic, immutable generator/registry
  per session context.
