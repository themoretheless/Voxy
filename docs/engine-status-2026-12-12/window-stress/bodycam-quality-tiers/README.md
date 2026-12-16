# Round-25 offscreen evidence: bodycam near-quality tiers + terrain near/publication prepack

**This directory is offscreen-only.** The M27P6 160 Hz display was **offline** for the whole
round (only built-in 120 Hz main + LG UltraFine 60 Hz online), so **no windowed runs were
made** and there is **no round-25 160 Hz evidence**. All numbers here are from Metal
offscreen tests or CPU unit tests; they are labelled as such and must not be quoted as
windowed frame-interval evidence. Strict 8.33 ms status is unchanged from round 24 (not
proven).

- **Base:** `b026451b` (round 24, 2026-12-16 15:37:52 +0400).
- **Release binary:** `target/release/voxy_app` sha256
  `b5fdd9a545e1a322caf3ecd6f5fb85fbdd215107d3975e1c802aac1f03aea144` (built 16:31:37 from
  `b026451b` + `2a5f0000` (Stride parity) + round-25 working tree + concurrent external physics/audio WIP); it was not
  used for any windowed run. Metal/unit evidence ran from the same working tree via
  `cargo test` debug test binaries.
- **Display state:** M27P6 160 Hz offline; built-in 120 Hz + LG 60 Hz only. No main-display
  window was opened; no tool stress runs were invoked.
- **Source state note:** external agents had uncommitted physics/audio/particles WIP during
  the session; those files were not touched. `cargo check -p voxy_app` and workspace clippy
  succeeded once the external WIP compiled/landed.

## Bodycam near-quality tier beyond render scale

Presets (`--bodycam-quality`; full default unchanged):

| preset | render scale | far LOD | near-PBR LOD | vegetation |
|---|---:|---|---|---|
| full | 1.0 | off | off | full |
| high | 0.85 | off | off | full |
| balanced | 0.75 | on | on | full |
| performance | 0.5 | on | on | reduced (every other active plant) |

Explicit toggles: `--far-photoreal-fast`, `--near-photoreal-fast` (`viewport.w > 0.5` in
`voxel_photoreal.wgsl`), `--vegetation-reduced`. Near LOD = single-octave macro/fine noise +
one-octave normal gradient; disables mineral stain, micro noise, specular AA and puddle/water
ripples; 2-step dust. Palette, puddle mask, porous wetness, wet clearcoat, sky reflection,
flashlight and fog stay shared.

**Visual deltas vs full at 1920x1080 (Metal offscreen far+near through BodycamPostProcess;
raw log in `metal-bodycam-quality.txt`):**

| tier | diff pixels | mean abs RGB delta (/255) | PSNR dB |
|---|---:|---:|---:|
| high 0.85/full | 16,834 | 0.240 | 39.32 |
| scale 0.75/full | 17,974 | 0.277 | 37.98 |
| scale 0.5/full | 22,601 | 0.408 | 34.13 |
| near-LOD 1.0/full-far | 207 | 0.026 | 59.58 |
| balanced 0.75+near/far-LOD | 92,717 | 0.669 | 37.22 |
| performance 0.5+near/far-LOD | 92,728 | 0.761 | 33.81 |

- 64x64: high 536 px / 3.274 / 25.14 dB; 0.75 607 / 3.944 / 24.04; 0.5 761 / 6.535 / 19.94;
  near-LOD 4 / 0.063 / 55.36; balanced 692 / 4.136 / 23.95; performance 819 / 6.650 / 19.87.
- Near-only offscreen cost (Metal near-only pass, 40 iterations, submit+poll wall time, 2
  warmup; **not** GPU timestamps or windowed frame time): full **0.904 ms/iter**, near-LOD
  **0.417 ms/iter**, **2.17×** speedup. Across three runs the wall-time speedup ranged
  1.38–2.21× (full 0.90–1.77 ms, near-LOD 0.42–1.05 ms), so treat it as a noisy relative
  signal that the near shader work drops, not a precise GPU saving.
- **Vegetation reduced tier:** deterministic subset — every other active plant instance
  kept; test `reduced_vegetation_tier_keeps_every_other_active_plant` asserts
  `reduced == ceil(full/2)`, subset/group-count rule on the 2-chunk test scene (1 active
  plant → 1). The profile startup scene reports 13 seeded plants (expected 7 drawn in
  reduced mode), but vegetation pixels/GPU cost were **not** measured in-window or
  offscreen; this is an unmeasured gap.
- **Validation status:** high/balanced visual deltas and the near-shader cost were validated
  offscreen; neither `high` nor `balanced` was measured on 160 Hz (display offline). Full
  default presets are unchanged (`full` = 1.0/full/full/full).

## Terrain near-upload / publication (offscreen + unit/CPU only)

See `terrain-publication.txt` and `results.json`. Summary of changes:

1. `PreparedLitWindow::try_pack` no longer rejects a near window merely because its optional
   edit reserve pushes past `next_power_of_two`; it budgets the actual payload/GPU
   allocation and lets `pack()` skip reserve when it does not fit. Worker-side near prepack
   now succeeds instead of falling back to main-loop raw `upload_lit_window` packing.
   Test `terrain_prepare_packs_near_and_far_off_main_with_camera_anchor`: 2 chunks / 237
   quads / 70,340 bytes packed in the worker; `pack_cpu_ms=0.007` (20-iteration average);
   asserted `content.packed` anchored at `camera_anchor`.
2. Near quads are packed relative to `camera_anchor` in the worker, so main `reanchor` is a
   no-op.
3. Source changes during a pending terrain preparation re-run the worker refresh up to 2
   rounds (tested policy); main-loop derive is only the rare counted liveness fallback.
4. Rebuilt near chunks are packed on a worker (`PreparedChunkUpdate` + `ChunkUpdateLayout` +
   layout epoch) and applied in bounded batches (max 4 chunks / 256 KiB per frame) with
   all-or-nothing layout validation; stale layout falls back to the existing atomic full
   upload. Tests: `upload_batch_plan_bounds_chunks_and_bytes`,
   `prepared_chunk_update_packs_against_layout_and_rejects_stale_or_overflow`.
5. Telemetry: `voxel_workload.terrain` + publication log fields (`near_prepacked`,
   `near_bytes`, `publish_ms`); tool README renders a terrain table; 23 tool tests include
   extraction coverage.

**Unmeasured:** no round-25 windowed measurement of near upload ms/bytes, transition
latency, or rebuild upload batches. Round-23 160 Hz baseline (for reference): near upload
median 0.409 ms, far upload median 0.252 ms, transition latency 174.75 ms cold / 75.50 ms
warm, startup far build 254.98 ms. Whether the prepack fix changes the 9-chunk/2027-quad
startup near upload in-window is **not measured**; only the unit test path and counters are
proven.

## Gates

- Tool tests **23 OK**; app **68 passed / 3 ignored**; render **418 passed / 76 ignored**
  (includes Metal bodycam quality/scale); shell 33; runtime 60.
- `voxy_app`/`voxy_render`/`voxy_shell`/`voxy_runtime` clippy clean; **workspace clippy
  clean at the final snapshot** (intermediate snapshots hit concurrent external audio WIP
  that later landed).
- `cargo fmt --all -- --check` clean; `git diff --check` clean; depgraph clean; production
  lines under budget (`terrain_window.rs` production 1088, total 1529; `main.rs` 1453).
- No windowed runs; M27P6 offline; strict 8.33 ms not proven.

## Exact residual gaps

- No 160 Hz windowed validation of `high`/`balanced` tiers or of terrain near upload /
  transition latency / rebuild batching (M27P6 offline; no main-display runs).
- Vegetation reduced tier is CPU-tested only; no visual diff/PSNR or GPU cost for dropped
  plant instances.
- Near-LOD visual delta is tiny on the offscreen far+near test (207 px / PSNR 59.6 dB) while
  the offscreen near-only wall-time speedup is noisy (1.38–2.21×); actual 1080p scene impact
  in-window is unmeasured.
- Full/performance near+far LOD combined diff is dominated by far LOD (≈92.7k px); the
  near-LOD-only contribution is small in this test scene.
- Main-loop publication still performs `queue.write_buffer`/state swap and vegetation GPU
  prepare; terrain `main_derive` fallback remains as a liveness path (counted).
- Strict 8.33 ms remains unproven; scanout unmeasured.
