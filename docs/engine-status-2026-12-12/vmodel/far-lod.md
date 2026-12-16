# Far-LOD macro chunks: stitching, layered budgets and cross-window cache

Round-19 follow-up evidence for the ENG-09 far-LOD layer (`voxy_world::macro_chunk`,
`voxy_mesher::macro_lod`, `voxy_runtime::far_lod`, `voxy_render::renderer::far_lod`,
`voxy_app`). Default (no `--far-lod`) rendering is unchanged; the far layer remains
opt-in via `--far-lod`, `--far-lod-lod 1|2`, `--far-lod-radius 1..4`.

## Reproducible release timing

Run on this Mac (aarch64, Metal) against the default hierarchy
(`lod=1` radius 2 + `lod=2` radius 2), near radius 1, real
`ProceduralTerrainGenerator`:

```sh
cargo test --locked --release -p voxy_runtime --lib real_generator_hierarchy -- --nocapture
```

Measured output (2026-12-16):

- cold build: **260.9 ms** — 49 macro candidates, 45 macro chunks, 4 elided,
  92,464 quads (92,282 opaque / 182 translucent), 37,465 cutout-masked cells,
  1,550 generated + 50 resident source chunks.
- warm rebuild (same center, shared `FarLodCache`): **3.67 ms** — 45/45 mesh hits,
  49/49 raw-volume hits, 0 source chunks generated.
- moved center (+1 chunk): **23.4 ms** — 26 mesh hits / 19 misses (edited cutout row),
  49/49 raw-volume hits, 0 source chunks generated.
- cache residency after the run: 45 meshes / 1.31 MB + 49 raw macro volumes / 6.42 MB
  (bounded by 192 entries and 16 MiB per cache, LRU eviction).

The cold build now includes stitching skirts at LOD seams and near-cutout walls
(691 more quads than the pre-stitching 91,773).

## Layered near-window budgets

`far_lod_budget_usage_layered(config, near_layers)` evaluates worst-case candidates and
source chunks at `near_radius = 0`; it is a monotone upper bound in `near_layers` and the
single-layer `far_lod_budget_usage` equals it at `near_layers = 1`. Layered builds enforce
the actual budget at runtime.

Default hierarchy (`[lod1 r2, lod2 r2]`):

| near_layers | candidates | source chunks | result |
|---:|---:|---:|---|
| 8 | 150 | 3200 | fits (`max_near_layers_within_budget() == 8`) |
| 9 | 200 | 4800 | `SourceBudget` (4096 limit) |
| 12 | 225 | 4800 | `SourceBudget` (4096 limit) |
| 16 | 300 | 6400 | `MacroBudget` (256 limit) |

Other accepted configurations: `single(2,3)` fits up to `near_layers = 4`;
`single(1,4)` fits up to `near_layers = 6`; `single(1,2)` fits all `1..=16`.

## Tests and scope

- Stitching: mesher unit tests for stitched macro sides and cutout masks (tiling,
  no duplicate/inverted faces, overhang curtains) and runtime LOD-seam watertight tests
  with inner terrain above and below the outer coarse surface.
- Edit refresh: `refresh_far_lod_after_edits` rebuilds only affected macros + same-LOD
  neighbors (9 misses / 16 hits, 1 volume miss / 24 hits, 0 source generation) and keeps
  the near/far cutout wall gap-free; app marks far dirty only when edited chunks can
  reach far volumes and uploads the refreshed layer without near-window re-derivation.
- Layered near window: runtime `*_layered` APIs and budget tests; app near rendering
  remains single-layer because `BootstrapTerrainSource::generate_window` visible positions
  are single-layer (out of round-19 scope).
- Photoreal/bodycam far draw remains a documented gap (see
  `crates/voxy_render/src/renderer/bodycam_capture.rs`): the capture path is HDR PBR
  with the 320-byte `PhotorealCamera` uniform, while far shares the neutral LCD shader
  and 64-byte voxel camera layout.
- Cache schema bumped to 2 for stitching/cutout-keyed meshes (in-memory per session).
- The cache implementation lives in `crates/voxy_runtime/src/far_lod/cache.rs`; both
  `far_lod.rs` and `far_lod/cache.rs` stay under the 1500 production-line budget.
- Non-streaming `--far-lod` now initializes `terrain_center` from `scene.anchor` (via
  `terrain_window::initial_terrain_center`) and retains the generator in
  `far_lod_source`, so far edit refreshes target the same origin as the startup build.

Verification: `cargo test --locked -p voxy_world -p voxy_mesher -p voxy_runtime
-p voxy_render --lib` (world 39, mesher 19, runtime 55, render 415 passed / 76 ignored),
`cargo test --locked -p voxy_app --bin voxy_app` (50 passed / 3 ignored),
Metal offscreen far handoff test, clippy on affected crates, fmt and diff checks.
