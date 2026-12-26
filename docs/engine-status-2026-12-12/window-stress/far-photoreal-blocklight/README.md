# Round-27 offscreen evidence: far photoreal coarse block light + bounded sun shadow

**Offscreen/CPU-only.** M27P6 160 Hz was offline the whole round (built-in 120 Hz + LG
UltraFine 60 Hz only); **no windowed runs were made** and no main-display window was opened.
No round-27 160 Hz frame intervals or in-window upload timings exist; strict 8.33 ms status
is unchanged (not proven).

- **Base:** `f801f312` (round 26, 2026-12-16 18:55:34 +0400).
- **Release binary:** `target/release/voxy_app` sha256
  `a994fd5812bf09ec781c7d7927d3c917896be954068401a2ef68ed4275513627` (built 19:15:55 from
  `f801f312` + round-27 working tree + concurrent external auth/audio/model WIP); not used
  for windowed runs.
- **Files:** `metal-far-light.txt` (Metal old-vs-new/legacy-exact/GPU cost),
  `runtime-release-build.txt` (release build + light distribution), `app-far-light.txt`
  (app pack/build test), `results.json` (structured metrics).

## Model

- **Per-quad coarse light:** `FarLodMacro.quad_light: Vec<FarQuadLight>` (opaque/cutout/
  translucent order) carries `sky`, `block`, `sun` bytes per quad. The renderer packs them
  with a valid flag into a per-quad `macro_light: u32` vertex word (`bits 0..8 sky, 8..16
  block, 16..24 sun, bit 24 valid`); `FarGpuQuad` grows 32→36 bytes. `macro_light = 0`
  (legacy `try_pack` / empty light slice) selects the exact pre-round-27 shader formulas.
- **Transport:** the air cell adjacent to each quad samples derived chunk `LightVolume`
  sky/block nibbles when the covering source chunk has light — the app passes the startup
  scene chunks, terrain existing/background meshes and edit-refresh derived chunks
  (`build/refresh_far_lod_*_layered_lit`). Out-of-window/generated source chunks without a
  light volume fall back to coarse occupancy: column-top sky openness (overhang factor
  0.22) and a precomputed emissive-block splat grid (radius 2 macro cells with attenuation).
- **Bounded sun shadow:** deterministic horizon/occupancy march along the near shader's sun
  direction `[0.4214, 0.8228, 0.3813]`, one coarse macro cell per step (2 blocks LOD1 /
  4 blocks LOD2), max 16 steps (32/64 blocks); any solid macro cell on the ray marks the
  quad `sun = 0` (else 255). **No per-voxel rays.**
- **Shader consistency:** `sky_exposure = clamp(light.x, 0.05, 1)`;
  `sun_visibility = smoothstep(0.34, 0.86, sky_exposure) * raw_ao * light.z`;
  `block_light = pow(light.y, 1.45) * vec3(3.35, 2.15, 1.08)`; palette, puddles/ripples,
  clearcoat, sky reflection, flashlight, dust and fog are unchanged. Near/far omissions
  now: per-voxel trilinear/bent-normal light field, ray-marched voxel/puddle-wall shadows
  and skin/hair/eye coats.
- **Cache/fingerprint/cutout:** volumes/meshes/cutout logic unchanged; light is recomputed
  deterministically per window, included in `FarLodWindow::fingerprint`, and counted in
  `FarLodMetrics` (`light_quads`, `sun_occluded_quads`, `block_lit_quads`,
  `sky_open_quads`). Cached and fresh builds match (runtime far_lod tests 20 → 23).

## Visual old-vs-new (Metal offscreen far+near through BodycamPostProcess)

Representative coarse word: sky 0.35, block 0.71, sun 0 (shadowed + warm). This is a
representative sample, not a captured runtime window; runtime distribution is below.

| resolution | diff pixels | mean abs HDR delta | PSNR |
|---|---:|---:|---:|
| 64×64 | 1,224 / 4,096 | 0.06016 | 23.62 dB |
| 1920×1080 | 382,554 / 2,073,600 | 0.03695 | 25.76 dB |

- **Legacy exact:** `PreparedFarLod::try_pack` and `try_pack_with_light(..., &[])` produce
  identical quads and rendered image bytes equal to the old far output at 64×64 and
  1920×1080 (test assertion `legacy_both == both`).
- **Runtime distribution (release, flat_scene):** 46 macros / 82,785 quads; all quads
  sampled (`light_quads=82,785`); `sun_occluded=29,801` (36.0%), `sky_open=58,377` (70.5%),
  `block_lit=0` (flat scene has no emissive blocks); transporting chunk lights changes the
  fingerprint (`transport_changed=true`). Warm block light is covered by the synthetic-lamp
  unit test (`block > 200/255` at manhattan distance 1; pillar on the sun ray → sun 0,
  removed → sun 255).

## Timings / upload bytes

- **Far build (release, flat_scene 46 macros / 82,785 quads):** lit 177.80 ms vs plain
  empty-light 173.98 ms → **+3.82 ms (+2.2%)** for light sampling/sun march/transport.
  (Debug test: 466.67 ms; not representative absolute.)
- **Far pack (debug app test, 3,498 quads):** 0.121 ms/avg.
- **GPU cost (offscreen 1920×1080 far-only, 1 quad, 40 iters, 2 warmup, median of 3
  alternating rounds, submit+poll):** legacy 0.860 ms/iter vs lit 0.873 ms/iter →
  **+0.013 ms (+1.5%)**; samples `[0.989,0.827,0.860]` / `[0.873,0.872,0.884]`. Noisy
  wall-clock on tiny geometry, not GPU timestamps or windowed frame time.
- **Upload bytes:** `FarGpuQuad` 36 B (legacy and lit) vs 32 B pre-round-27 → **+4 B/quad**.
  App test 3,498 quads → 125,928 B. Startup profile window 20,446 quads → **736,056 B**
  (+81,784 B / +12.5% vs 654,272 B). Flat-scene 82,785 quads → 2,980,260 B (+331,140 B).
  In-window upload timing unmeasured.

## Residual gaps

- No 160 Hz windowed evidence; far build/upload/GPU timings are offscreen/CPU.
- Visual old-vs-new uses a representative coarse sample; the profile flat scene has no
  emissive blocks, so warm block-light pixels are unit-tested only (synthetic lamp).
- Sun shadow is a 16-step coarse macro occupancy horizon march: no per-voxel soft shadow,
  no sub-cell/thin-overhang shadowing, no bent-normal/trilinear light field, no puddle wall
  ray-march.
- Offscreen GPU delta is small/noisy on a one-quad pass; large-scene GPU cost unmeasured.
- Workspace gates were blocked by concurrent external WIP at the final snapshot
  (`voxy_audio`, `voxy_scene`, `voxy_model`, editor/web fmt/ceilings); round-27 files are
  rustfmt-clean, `cargo clippy --no-deps -p voxy_runtime -p voxy_render -p voxy_shell -p
  voxy_app --lib --tests -- -D warnings` is clean, and depgraph lists only external files.
