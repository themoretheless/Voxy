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

Round 22 brought the shader to **near parity for terrain** with `voxel_photoreal.wgsl`:
shared CIE overcast sky (`zenith (1.52,1.70,1.96)`, ground `(0.25,0.21,0.17)`), cloud-break
sun direction `(0.42,0.82,0.38)`, rock/moss/soil/water palette with multi-scale FBM
detail/mineral stains, FBM gradient relief projected to the tangent plane with
Tokuyoshi/Kaplanyan screen-space specular AA, porous wet darkening, **puddles + concentric
rain ripples** (puddle mask from macro FBM, ripple gradient, roughness → 0.03), **dual-lobe
wet clearcoat** (sun/flashlight GGX + clearcoat lobe + Fresnel), **sky/environment
reflection approximation** with Lagarde specular occlusion, IES tactical flashlight
(hotspot/spill/ring + GGX/clearcoat) and the 8-step Henyey-Greenstein **volumetric dust
cone**, plus overcast aerial-perspective fog (`1.18,1.28,1.44`).

**Round-27 coarse lighting:** each far macro quad carries a coarse `(sky, block, sun)`
light sample (`FarQuadLight`, packed into a `macro_light` vertex word). Sky/block light is
transported from derived chunk `LightVolume` nibbles when available, with coarse
occupancy/emissive fallback; `sun` is a bounded 16-step macro horizon/occupancy march along
the near sun direction (no per-voxel rays). Shader applies the near sky/block/sun formulas;
`macro_light = 0` keeps the exact legacy formulas.

Deliberate far omissions (documented at the shader top and in `FAR_LOD_PHOTOREAL_POLICY`):
no per-voxel trilinear/bent-normal light field, no ray-marched voxel/puddle-wall sun shadow
(coarse horizon march instead), no sub-cell/thin-overhang shadowing, and no skin/hair/eye
coat paths (far macros are terrain). Those remain near-only features. The near photoreal
path is unchanged.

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
- Wetness/clearcoat/puddle path (round-22): rendering far-only with wetness 0 vs 0.65
  differs on `1404` pixels at 64×64 and `438482` pixels at 1920×1080 (all lit far pixels),
  asserting the puddle/clearcoat/porous-darkening path is active in the bodycam shader.
- `noop_backend_validates_far_photoreal_pipeline_in_bodycam_pass` validates the pipeline
  and encoded layers on the noop backend (also validates the upgraded WGSL).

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
  → world 39, mesher 19, runtime **63** (round-27 light tests +3), render **418** passed /
  76 ignored.
- `cargo test --locked -p voxy_app --bin voxy_app` → **68 passed / 3 ignored** (far light
  build/pack metrics included in prepack test); `-p voxy_shell --lib` → 33 passed; tool
  tests **23** OK. `metal_offscreen_bodycam_photoreal_pass_draws_far_and_near_occludes_handoff`
  passes: adds old-vs-new coarse far-light capture (64×64 + 1920×1080), legacy no-light
  pixel-equality assertion and offscreen far GPU cost (median of 3 alternating rounds).
- `cargo test --locked -p voxy_render --lib metal_offscreen_draws_far_and_near_to_far_handoff`
  and `metal_offscreen_bodycam_photoreal_pass_draws_far_and_near_occludes_handoff` → ok
  (both run 64x64 and 1920x1080).
- Round-27 workspace gates were blocked by concurrent external WIP at the final snapshot:
  `voxy_audio/src/checkpoint.rs` and `voxy_scene`/`voxy_model` clippy/build errors,
  `voxy_editor`/`voxy_model`/`voxy_web` rustfmt diffs, and depgraph over-budget external
  files (`voxy_audio/src/lib.rs` 1550, `voxy_editor/src/app/viewport.rs` 1600,
  `voxy_gameplay/src/audio_scene.rs` 1700). Round-27 clippy findings in our files were
  fixed and `cargo clippy --no-deps -p voxy_runtime -p voxy_render -p voxy_shell -p
  voxy_app --lib --tests -- -D warnings` is clean; `cargo fmt --all -- --check` is blocked
  only by those external files; our touched files are rustfmt-clean and `git diff --check`
  is 0.
- `cargo test --locked -p voxy_depgraph --offline` → module-tree tests pass; the line-budget
  test fails only on the three external files above; no round-27 file is listed (new
  `far_lod/macro_light.rs` is small; `far_lod.rs` stays within its recorded ceiling).
  Runtime/render/app/shell/world/tool tests pass as listed above.
- Rustfmt on round-27 files → clean; `git diff --check` → 0;
  `python3 -m unittest tools/test_qualify_window_stress.py` → **23** tests OK.
  Evidence binaries: `e1d29a45…` / `3a264b25…` / `3d9c1a86…`
  (round 21/22), `570d1113…` (round 23: built 12:48:43 from baseline `e242cb92` +
  round-23 working-tree changes as of 12:48); final rebuild `c30b10cb…` (13:11:31) also
  includes later physics/gameplay edits (editor edits do not link into `voxy_app`) and
  app helper/clippy changes. A short final-binary confirmation pair on the M27P6 160 Hz
  display is archived under `window-stress/final-binary-confirmation/` (far-edit far-sync
  p99 51.52/max 58.92 ms vs far-async p99 11.65/max 12.87 ms; bodycam GPU p50 7.10/p95
  12.10/p99 13.54 ms, fast GPU p50 7.47/p95 11.86/p99 14.61 ms). Round-24 evidence binary
  is `3e3882ce…` (built 14:29:15 from baseline `217d43ea` + round-24 changes + concurrent
  physics state); later `target/release` builds differ because other agents continued
  editing linked physics/gameplay crates (e.g. `6af32bc9…` at 14:49:36) and task-153
  fixes (custom `VoxyApp::default`, field order, test-only assertion; no runtime behavior
  change). See the round-24 section for the corrected evidence state.

## Windowed 1920x1080 stress qualification (round 21)

Windowed runs on this Mac's built-in 120 Hz display with `--far-lod --terrain-layers 2`
are documented in [`window-stress.md`](../window-stress.md) with raw artifacts under
`window-stress/feature/`, `window-stress/optimization/`, `window-stress/far-edit/` and
`window-stress/bodycam/`:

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
- **Round-22 genuine far-edit A/B** (`window-stress/far-edit`, 5 alternating pairs,
  binary `e1d29a45…`): `--profile-scenario far-edit` commits 142 far-affecting edit
  batches (4 corner-halo-chunk toggles each) per run, 0 terrain transitions. `far-sync`
  (`--far-refresh-sync`) p99 51.98 ms / median max 57.15 ms / 107.55 FPS / 265 intervals
  >12 ms total; `far-async` p99 8.59 ms / median max 10.42 ms / 120.00 FPS / **0 >12 ms**;
  `far_refresh` stage max median 56.66 ms → 0.42 ms; far-async counters: edits 710,
  started 318, completed 65, uploads 60, stale_discarded 253, coalesced 645, cancelled 0.
  This closes the round-21 residual where genuine far refreshes were not exercised.
  Cancellation/stale-center are now covered by dedicated unit tests and `far-edit-race`
  (`cancelled=2` per run); continuous race edits keep completed/uploads 0, so a
  post-cancel upload in the same race run is not shown (far-edit async covers uploads).
- **Round-22 windowed bodycam stress** (`window-stress/bodycam`, 3 pairs,
  binary `3a264b25…`): same far-edit stress with `--bodycam`; primary `far-async` holds
  p99 8.78 ms / 120.0 FPS (0 >12 ms except one 13.6 ms frame), while bodycam at
  1920×1080 is GPU-bound: HDR photoreal scene pass p50 6.99 / p95 13.10 / p99 14.99 ms
  (max ~16–17 ms), frame p95/p99 16.61/16.73 ms, mixed 111.95 FPS, 555 >12 ms intervals
  across 3 runs; foreground far refresh ≤0.39 ms and coalesces. Strict 8.33 ms fails for
  bodycam (and 120 Hz pacing cannot meet 8.33 ms anyway).

## Round-23: 160 Hz/intermediate presentation, cancellation, culling and far-detail LOD

- **Non-main-display runs:** all round-23 windowed runs used the secondary M27P6 display
  at 160 Hz via `--window-monitor refresh:160` (hidden window moved by winit position
  probe until `current_monitor()` reports 160 Hz, resized to 1920x1080, then shown;
  report records monitor/refresh/size/position). Built-in 120 Hz main display was not
  used after steering; earlier evidence remains 120 Hz FIFO. Caveats: the hidden window is
  briefly created on the default display before the move; warm-up monitor names are generic
  so refresh/size matching can pick the wrong display if two monitors share it; the tool
  records the actual display but does not fail on placement fallback — verify
  `display.refresh_hz` in each summary (all round-23 runs report 160 Hz on `Monitor #10100`).
- **Baseline/binary relation:** round-23 baseline commit is **`e242cb92`** (round 22);
  main evidence binary `570d1113…` was built 12:48:43 from `e242cb92` + round-23 changes
  as of 12:48, before later physics/gameplay (12:54–13:01), editor (13:03) and app
  helper/clippy (13:02–13:07) edits. Final rebuild `c30b10cb…` includes those later
  changes; renderer/far-LOD shaders and `terrain_window`/`far_edit` logic are unchanged
  after the evidence build, and the final-binary confirmation pair is archived under
  `window-stress/final-binary-confirmation/`.
- **Present-mode / strict budget:** 160 Hz FIFO terrain p99 = 11.81 (baseline) / 9.03
  (layered) / 8.98 ms (far-lod), far-edit far-async p99 8.80 ms; immediate (`--present-mode
  immediate`, winit `ControlFlow::Poll`) p99 = 12.9–13.1 (terrain), 14.71 (far-async),
  53.96 ms (far-sync) with 650–820 >12 ms intervals/run. **Strict 8.33 ms is not met**;
  immediate/uncapped is a diagnostic mode (tearing/backpressure), not a gate path.
- **Cancellation/stale-center:** dedicated tests
  `far_refresh_cancellation_discards_pending_build_on_terrain_publish` and
  `far_refresh_stale_center_discards_old_build_and_rebuilds_at_new_center` plus
  `--profile-scenario far-edit-race` (corner-halo edit every tick; character teleported
  +1 chunk at ticks 300/900 → two real window replacements) give `transitions=2,
  cancelled=2` per run with far_refresh stage max ~0.18 ms. Continuous edits leave
  completed/uploads 0 in race; far-edit async uploads cover that path.
- **Culling audit/measurement:** near/far chunks are clip-space frustum-culled per camera;
  vegetation instances are culled by camera clip, light clip and shadow-receiver band
  proof (pixel+shadow equivalence proven by ignored GPU test
  `clipped_vegetation_matches_full_draw_pixels`, passing). The culling OFF vs ON bodycam
  measurement is a **loose, non-alternating before/after** (OFF separate 3-run summary vs
  ON `bodycam` arm from a 5-run mixed summary; not paired): GPU p50 6.97 vs 7.64, p95
  10.91 vs 12.19, p99 12.82 vs 14.48 ms; only 13 plants, GPU clock/order variance; OFF
  even looked faster; inconclusive. Remaining unculled: combined skinned actor+animals draw
  (small; camera at actor), full-screen shadow receiver/post (cannot cull), unused indirect
  mesh; decals/overlays/water/medium absent in profile app. Distance/Hi-Z culling is not
  pixel-safe.
- **Far-detail LOD:** `--far-photoreal-fast`/`bodycam-fast` (single-octave macro/fine noise
  and one-octave normal gradient; disables mineral stain, micro noise, specular AA and
  puddle/water ripples; 2-step dust; palette/puddle mask/clearcoat/reflection/flashlight/
  fog shared) reduced GPU p50 7.64→7.11 ms (−7%) but p95/p99/frame tail were flat/worse;
  visual delta 406,734 px / mean RGB 0.02244 at 1080p. Bodycam remains GPU/frame-bound
  (p95/p99 ~15.1/18.8 ms; far upload spikes up to 8.2 ms foreground); no attempt to weaken
  the gate.

## Round-24: render-scale/quality tiers and far upload/publication stall removal

- **Render scale / quality path (default 1.0 unchanged):** `BodycamPostProcess` renders
  the HDR scene into a scaled target (and scaled depth) while the post output stays
  1920x1080; the post linear sampler upscales. `--photoreal-scale 0.25..=1.0` and
  `--bodycam-quality full|high|balanced|performance` (full=1.0, high=0.85,
  balanced=0.75+far LOD, performance=0.5+far LOD; explicit scale overrides preset scale).
  Bodycam passes build the camera uniform (viewport + view-projection) at the scaled
  render size and use the scaled depth; LCD/default rendering and full-quality output are
  untouched. `VoxyApp::default()` explicitly keeps `photoreal_scale=1.0`,
  `bodycam_quality="full"`. Profile reports `photoreal_scale`/`bodycam_quality`; tool arms
  `bodycam-75`, `bodycam-50`, `bodycam-high`, `bodycam-balanced`, `bodycam-performance`.
- **Evidence state (corrected): only 3 of 12 planned `window-stress/bodycam-quality/`
  runs are valid 160 Hz evidence.** Planned 3 pairs × 4 arms, binary `3e3882ce…`, base
  `217d43ea`. Valid: `pair01-bodycam`, `pair01-bodycam-75`, `pair01-bodycam-50` on M27P6
  `Monitor #10100` 160 Hz (1920x1080 at (160,-2130)). **Excluded:** `pair01-bodycam-balanced`
  and all pair02/pair03 arms landed on the 120 Hz main/default `Monitor #41055`
  (`pair01-bodycam-balanced` 3840x2160; others 1920x1080 at (1096,438)); moved to
  `rejected-120hz-fallback/` with `excluded-runs.json` and the original contaminated
  summary/README retained for audit. The tool did not reject fallback then; it now
  rejects requested-monitor mismatches (refresh/name) and mixed-display summaries.
  M27P6 was reachable only for the first three runs; exact offline instant unknown, found
  offline by ~14:36, still offline (built-in 120 Hz + LG 60 Hz only), so no rerun was
  possible. All former 3-pair/median claims and the “quiet pair pair03-bodycam-50 p99
  8.47/max 8.53/GPU p95 7.17” result (120 Hz main display) are **withdrawn**.
- **Valid 160 Hz results (pair01; one run per arm; host load ~9–11):** GPU p50/p95/p99:
  full 7.06/11.60/13.23; 0.75 5.84/10.65/12.94; **0.5 5.22/8.28/10.54** ms. Frame
  p50/p95/p99/max: full 8.343/15.520/21.341/22.471 (427 >12, 18 >20, 109.9 FPS); 0.75
  6.928/14.329/14.828/17.768 (262/0, 127.0 FPS); 0.5 **6.299/14.664/14.902/16.669**
  (346/0, 134.4 FPS). **Chosen tier `bodycam-50`** (`--photoreal-scale 0.5`, full far
  detail) follows only from this GPU ordering (p50/p95/p99 monotonic), the Metal visual
  deltas and raw prepack/upload stats; `balanced` has no valid 160 Hz run. **Strict
  8.33 ms is NOT proven:** the single 0.5 GPU p95 8.28 ms is just under 8.33, but frame
  p95/p99/max are 14.66/14.90/16.67 ms with 346 >12 ms intervals; one run per arm, host
  contention, no scanout measurement.
- **Visual deltas (Metal 1920x1080 far+near through BodycamPostProcess; scaled camera
  uniform asserted in test):** 0.5 = 22,601 diff pixels / mean abs RGB 0.408/255 /
  **PSNR 34.13 dB**; 0.75 = 17,974 px / 0.277 / **37.98 dB**; full unchanged. Captures
  beyond pixel readback not archived.
- **Upload/publication stall removal:** far edit-refresh and terrain-window workers
  return `PreparedFarLayer` (window + CPU-packed `PreparedFarLod` + content fingerprint);
  main validates/skips/uploads prepared data, removing main-loop quad packing and
  fingerprint hashing. Reports `far_refresh.prepacked` (valid runs: 10 each; uploads 9)
  and logs `prepacked=true upload_ms=...`. Raw CPU stats (display-independent; all 12
  runs' logs usable for these CPU-only numbers, but fallback runs remain excluded from
  interval claims): far_refresh foreground stage max 0.151–0.307 ms (median 0.172);
  valid 160 Hz runs 0.194/0.182/0.162 (median 0.183); edit-refresh `upload_ms`
  0.070–0.245 ms (median 0.105, 107 samples; valid subset 0.070–0.138, median 0.110,
  27 samples). Loose before/after (not alternating): round-23 160 Hz unpacked bodycam arm
  0.307–0.509 ms (median 0.366). Cancellation/stale-center/atomicity tests extended with
  prepacked assertions; terrain prepack unit-tested
  (`far_prepack_stages_worker_quads_and_fingerprint`). Residual: `queue.write_buffer`/
  state swap (~0.1–0.3 ms), GPU/driver/host stalls, baseline/layered near-upload spikes.
- **Limitations:** planned alternating 160 Hz far-edit stall A/B and terrain far-lod
  publication A/B fell back to main/LG displays and were discarded (not archived); no
  160 Hz terrain publication measurement. Tool now rejects refresh/name fallback and
  mixed-display summaries. Host load ~9–11 during pair01; scanout not measured.

## Round-25: near-PBR/vegetation quality tiers and terrain near/publication prepack (offscreen only)

- **Display/evidence state:** M27P6 160 Hz was offline all round (only built-in 120 Hz + LG
  UltraFine 60 Hz); **no windowed runs** were made and no main-display window was opened.
  All round-25 numbers are Metal offscreen or CPU unit tests (`window-stress/
  bodycam-quality-tiers/`); strict 8.33 ms remains unproven. Base `b026451b`; release
  binary `b5fdd9a5…` (16:31:37, not used for windowed runs).
- **Near-quality tier (`--bodycam-quality`; full 1.0/full/full/full default unchanged):**
  high = 0.85 + full near/far/veg; balanced = 0.75 + near-PBR LOD (`--near-photoreal-fast`,
  `camera.viewport.w`) + far LOD + full vegetation; performance = 0.5 + near/far LOD +
  reduced vegetation (`--vegetation-reduced`, every other active plant). Near LOD:
  single-octave macro/fine noise + one-octave normal gradient, no mineral stain/micro
  noise/specular AA/puddle ripples, 2-step dust; palette, puddle mask, porous wetness, wet
  clearcoat, sky reflection, flashlight, fog shared.
- **Visual deltas vs full at 1920x1080 (Metal far+near through BodycamPostProcess):** high
  16,834 px / 0.240 / 39.32 dB; scale 0.75 17,974 / 0.277 / 37.98; scale 0.5 22,601 / 0.408
  / 34.13; near-LOD-only 207 / 0.026 / **59.58 dB**; balanced 92,717 / 0.669 / 37.22;
  performance 92,728 / 0.761 / 33.81. 64x64: high 536/3.274/25.14, near-LOD 4/0.063/55.36,
  balanced 692/4.136/23.95, performance 819/6.650/19.87.
- **Near-shader offscreen cost (near-only Metal, 40 iters, submit+poll wall time):** full
  0.904 ms/iter vs near-LOD 0.417 ms/iter (**2.17×**); across three runs 1.38–2.21× (noisy
  relative wall-clock signal, not GPU timestamp/windowed evidence).
- **Vegetation reduced tier:** deterministic subset (every other active plant); unit test
  asserts `ceil(full/2)`/group-count subset on the 2-chunk test scene (1→1). Profile
  startup logs 13 seeded plants (expected 7 in reduced mode), but vegetation pixels/GPU
  cost were not measured offscreen or in-window.
- **Terrain near/publication:** `PreparedLitWindow::try_pack` now budgets actual payload/GPU
  allocation and lets `pack()` skip optional edit reserve instead of returning `None` when
  reserve overflows `next_power_of_two`; worker near prepack therefore succeeds (test:
  2 chunks/237 quads/70,340 bytes, `pack_cpu_ms=0.007`, anchored at `camera_anchor`).
  Near quads pack relative to `camera_anchor`; source changes re-run the worker refresh up
  to 2 rounds (main derive only as counted liveness fallback). Rebuilt near chunks use
  worker-packed `PreparedChunkUpdate` + `ChunkUpdateLayout`/epoch and bounded batches (max 4
  chunks / 256 KiB per frame), with atomic validation and stale-layout full-upload fallback.
  Telemetry in `voxel_workload.terrain` + logs (`near_prepacked`, `near_bytes`,
  `publish_ms`); tool README terrain table (23 tests). **No round-25 windowed measurement**
  of near upload/transition latency/rebuild batches; round-23 160 Hz reference: near upload
  median 0.409 ms, far 0.252 ms, transition latency 174.75 cold / 75.50 warm ms, startup far
  build 254.98 ms.
- **Residuals:** no 160 Hz validation of high/balanced or terrain near upload; vegetation
  reduced tier CPU-tested only; near-LOD diff tiny/offscreen cost noisy; main-loop
  `queue.write_buffer`/state swap/vegetation GPU prepare and counted main-derive fallback
  remain; strict 8.33 ms unproven; scanout unmeasured.

## Round-27: far photoreal coarse block light and bounded sun shadow (offscreen only)

- **Display/evidence state:** M27P6 160 Hz offline all round (built-in 120 Hz + LG 60 Hz);
  **no windowed runs**; no round-27 160 Hz intervals or in-window upload timings. Base
  `f801f312`; release binary `a994fd58…` (built 19:15:55, external WIP included, not used
  for windowed runs); evidence `window-stress/far-photoreal-blocklight/` (`README.md`,
  `results.json`, `metal-far-light.txt`, `runtime-release-build.txt`, `app-far-light.txt`).
- **Model:** `FarLodMacro.quad_light: Vec<FarQuadLight>` (sky/block/sun bytes per quad);
  renderer packs a valid flag into a per-quad `macro_light: u32` word (`FarGpuQuad` 32→36
  bytes); `macro_light = 0` keeps exact pre-round-27 shader formulas. Sky/block transport:
  adjacent-air-cell sample of derived chunk `LightVolume` nibbles when the covering source
  chunk has light (app passes startup scene chunks, terrain existing/background meshes and
  edit-refresh derived chunks via `build/refresh_far_lod_*_layered_lit`), else coarse
  column-top sky openness (overhang 0.22) + precomputed emissive-block splat grid (radius 2
  macro cells). Sun: deterministic 16-step coarse macro horizon/occupancy march along
  `[0.4214,0.8228,0.3813]` (2-block steps LOD1 / 4-block LOD2; 32/64-block reach); no
  per-voxel rays. Shader applies near formulas: `sky_exposure=clamp(light.x,0.05,1)`,
  `sun_visibility=smoothstep(0.34,0.86,sky_exposure)*raw_ao*light.z`,
  `block_light=pow(light.y,1.45)*vec3(3.35,2.15,1.08)`; palette/puddles/clearcoat/
  reflection/flashlight/fog unchanged. Cache/cutout/volume logic untouched; light included
  in fingerprint and `FarLodMetrics` (`light_quads`, `sun_occluded_quads`,
  `block_lit_quads`, `sky_open_quads`).
- **Visual old-vs-new (Metal offscreen far+near, representative coarse word sky 0.35 /
  block 0.71 / sun 0):** 64×64 = 1,224 diff pixels / mean abs HDR delta 0.06016 / PSNR
  **23.62 dB**; 1920×1080 = 382,554 px / 0.03695 / PSNR **25.76 dB**. Empty light slice and
  old `try_pack` render byte-identical to the old image at both resolutions (asserted).
- **Runtime distribution (release flat_scene):** 46 macros / 82,785 quads; light on all
  quads; `sun_occluded=29,801` (36.0%), `sky_open=58,377` (70.5%), `block_lit=0` (no
  emissive blocks in flat scene); transport changes fingerprint. Synthetic-lamp unit test
  gives block light >200/255 at distance 1 and sun 0 with pillar / 255 without.
- **Timings/bytes:** release far build 177.80 ms lit vs 173.98 ms plain (**+3.82 ms,
  +2.2%**) for 46 macros/82,785 quads; debug app test 9 macros/3,498 quads build 466.67 ms
  (debug), pack 0.121 ms/avg; upload 125,928 B = 3,498×36 B. `FarGpuQuad` +4 B/quad:
  startup profile 20,446 quads → 736,056 B (+81,784 B / +12.5% vs 32-B layout 654,272 B);
  flat-scene 82,785 quads → 2,980,260 B (+331,140 B). Offscreen far-only GPU cost
  (1920×1080, 1 quad, 40 iters, median of 3 alternating rounds): legacy 0.860 ms vs lit
  0.873 ms (**+0.013 ms, +1.5%**; samples in evidence; noisy wall clock, not windowed/GPU
  timestamp).
- **Residuals:** no 160 Hz windowed evidence; visual old-vs-new uses a representative
  coarse sample (runtime distribution measured separately); warm block-light pixels are
  unit-tested only (flat scene has no emissive blocks); sun shadow is coarse 16-step
  occupancy (no sub-cell/soft shadow, no bent-normal/trilinear light field, no puddle-wall
  ray-march); in-window upload/GPU timing unmeasured; large-scene GPU cost unmeasured.

## Gaps / residuals

- **Bodycam 1920×1080 (round 24/25):** valid 160 Hz evidence is still one pair only
  (3 runs; 9 fallback runs excluded). Chosen 0.5 render scale gave GPU p50/p95/p99
  5.22/8.28/10.54 ms and frame 6.30/14.66/14.90/16.67 ms (346 >12 ms, 134.4 FPS); full
  GPU 7.06/11.60/13.23 and frame 8.34/15.52/21.34/22.47 ms (109.9 FPS); 0.75 GPU
  5.84/10.65/12.94, frame 6.93/14.33/14.83/17.77 (127.0 FPS). Round-25 added near-PBR LOD
  and reduced-vegetation tiers validated only offscreen (balanced 92,717 px/0.669/37.22 dB;
  near-LOD-only 207 px/0.026/59.58 dB; near-only offscreen cost 0.90→0.42 ms/iter,
  1.38–2.21× noisy); no new 160 Hz windowed runs because M27P6 stayed offline. Strict
  8.33 ms is NOT proven; full quality remains GPU/frame-bound; far LOD alone adds no p95
  gain; culling is pixel-exact.
- **Upload/publication stall removal (round 24/25):** worker prepack + fingerprint gave
  far_refresh stage max 0.151–0.307 ms (median 0.172; valid 3: 0.162–0.194, median 0.183)
  vs loose round-23 0.307–0.509 ms (median 0.366), with upload_ms 0.070–0.245 ms (median
  0.105) and prepacked 10 per valid run. Round-25 near prepack/reserve fix, worker refresh
  retries and bounded near-chunk batch updates are unit/CPU tested only; **no round-25
  windowed measurement** of near upload/transition latency/rebuild batches (M27P6 offline).
  Residual foreground `queue.write_buffer`/state swap, counted main-derive fallback and
  vegetation GPU prepare remain.
- **Round-24 evidence contamination (corrected):** 9 of 12 planned quality runs landed on
  the 120 Hz main/default display (not the requested M27P6 160 Hz) and are excluded under
  `window-stress/bodycam-quality/rejected-120hz-fallback/`; 3-pair/median/quiet-pair
  claims were withdrawn. M27P6 remains offline; no rerun was possible. Tool now rejects
  refresh/name fallback and mixed-display summaries; the planned alternating 160 Hz
  far-edit/terrain stall A/B fell back and was discarded. Host load ~9–11; scanout not
  measured.
- Far photoreal gaps after round 27: no per-voxel trilinear/bent-normal light field, no
  ray-marched voxel/puddle-wall shadow (16-step coarse macro horizon/occupancy march
  instead), no sub-cell/thin-overhang shadowing, and no skin/hair/eye coats; warm block
  light is coarse/emissive-splat based. Near/far can still differ under deep overhangs,
  thin shadows and at the horizon. No 160 Hz windowed round-27 evidence (M27P6 offline).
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
