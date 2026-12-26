# Windowed 1920x1080 frame-budget stress (far LOD + layered near)

Round-21 ENG-09 qualification: reproducible **windowed** 1920x1080 stress run of
`voxy_app --profile CSV --profile-scenario terrain --stream-terrain --far-lod
--terrain-layers 2`, parsed by `tools/qualify_window_stress.py`, with baseline / layered /
far-lod comparison and a 5-pair before/after optimization A/B.

Raw tool output (summary JSON, README, per-run `frames.csv` / `frames.json` /
`frames.gpu.csv` / `stdout.log`) is archived next to this document:

- `docs/engine-status-2026-12-12/window-stress/feature/` — baseline vs layered vs far-lod,
  3 alternating pairs (9 runs), evidence binary sha256 `f46b4fbc…`.
- `docs/engine-status-2026-12-12/window-stress/optimization/` — before (`aa969a92…`) vs
  after (`f46b4fbc…`) far-lod, 5 alternating pairs (10 runs); `ab_comparison.json` is
  `summary["compare"]` (aggregate before-vs-after), **not** the
  `--compare-before/--compare-after` mode output.
- `docs/engine-status-2026-12-12/window-stress/far-edit/` — round-22 genuine far-affecting
  edit stress, `far-sync` vs `far-async`, 5 alternating pairs (10 runs); evidence binary
  sha256 `e1d29a45…` (pre-photoreal-shader build; far-edit arms run the primary LCD pass).
- `docs/engine-status-2026-12-12/window-stress/bodycam/` — round-22 windowed bodycam /
  photoreal stress at 1920×1080, `far-async` vs `bodycam`, 3 alternating pairs (6 runs),
  evidence binary sha256 `3a264b25…` (upgraded `far_photoreal.wgsl` + far-edit scenario).

## Environment / command / provenance

- Host: macOS 27.3 (26C60), arm64, Apple M4 Max, Metal; built-in Liquid Retina XDR display
  (`3456x2234`, 120 Hz ProMotion), profile window created at physical **1920x1080**,
  `--stream-terrain`, `--profile-scenario terrain`, `--profile-warmup 5
  --profile-seconds 30` unless noted. Physical window; not offscreen. App present mode is
  FIFO/vsync (`wgpu::PresentMode::Fifo`, see `renderer/target.rs`), so presented intervals
  are paced by the 120 Hz display/compositor (confirmed by p50 ≈ 8.33 ms and ~120.0 FPS).
- Evidence binary: `target/release/voxy_app` built at 09:35 from base commit `1acf145e` +
  round-21 production changes, sha256
  `f46b4fbc254390fb472f27dac5d9c957b1346a5be78c9eab235af6d12093732f`; the feature run used
  this path, the A/B run used a temp copy `/private/tmp/voxy_app_after` with the same hash.
  The pre-optimization A/B binary was a temp copy `/private/tmp/voxy_app_before`, sha256
  `aa969a92ce4ae68bf59eb9f1d15545c0df80705be0de73e91c0e29bb88158eb2` (same telemetry,
  synchronous far refresh + unfiltered dirty neighbors). Temp binaries are not committed.
- **Production app source is unchanged since the after build**: the only edit to
  `terrain_window.rs` after 09:35 was test-module additions/`assert_eq` (mtime 09:59); no
  production app/runtime/render edit happened after the evidence runs. A later task-133
  `cargo build --release -p voxy_app` produced sha256
  `5d6556b64b2544218173832b3b95719a8f9229822c6823daafda28d134defab0` because workspace
  dependencies (physics/gameplay) changed; the archived A/B numbers belong to
  `aa969a92…` vs `f46b4fbc…` as recorded in both `summary.json` files.
- Archived provenance: both tool runs originally wrote to `/private/tmp/ws_feature` and
  `/private/tmp/ws_ab`; `runs/` directories were copied byte-for-byte into this evidence
  directory, `summary.json` `output` fields were normalized to the durable archive paths
  and `archived_from` records the original temp paths. `run_details[].app` keeps the run-time
  paths (`target/release/voxy_app`, `/private/tmp/voxy_app_{before,after}`). `README.md`
  provenance lines repeat the binary hashes and temp-copy caveat; `tool` runs write
  durable `--output` paths directly.
- **Display placement (round 23):** the host has three displays — built-in main
  `Color LCD` (2056x1329 @ 120 Hz), `LG UltraFine` (3200x1800 @ 60 Hz) and secondary
  `M27P6` (3840x2160 @ 160 Hz). Per user steering ("запускай не на основном экране"),
  all round-23 windowed runs used `--window-monitor refresh:160`: the hidden window is
  created, moved by probing winit positions until `current_monitor()` reports 160 Hz,
  resized to physical 1920x1080 and only then shown; each report records
  `display: {monitor: "Monitor #10100", refresh_hz: 160.0, window_size: [1920,1080],
  window_position: [160,-2130]}`, and the log prints the move. **Caveats:** (a) a hidden
  window is briefly created on the default display before the move; (b) winit monitor
  names are generic (`Monitor #1010x`), so matching by refresh/size can select the wrong
  monitor if two displays share that refresh/size; (c) the tool records the actual display
  in each report but does **not** fail if placement falls back to the default display —
  always verify `display.refresh_hz`/monitor in `summary.json`; all round-23 runs here
  report 160 Hz on `Monitor #10100`. No offscreen path exists for the windowed tool.
  Earlier round-21/22 evidence (`feature/`, `optimization/`, `far-edit/`, `bodycam/`) was
  captured on the built-in 120 Hz main display under FIFO; do not compare its 8.33 ms
  quantum rows directly with the 160 Hz rows below.
- **Round-23 baseline and binaries:** the round-23 baseline commit is **`e242cb92`**
  (round 22, committed 12:23:30). The seven main round-23
  evidence dirs (`terrain-160fifo/`, `terrain-160immediate/`, `far-edit-160fifo/`,
  `far-edit-160immediate/`, `bodycam-lod-ab/`, `bodycam-culling-off/`, `far-edit-race/`)
  used evidence binary `/private/tmp/voxy_app_r23_final` sha256 `570d1113…`, built
  12:48:43 from `e242cb92` + round-23 working-tree changes as of 12:48 (present-mode
  Poll/reporting, display/window-monitor placement, far-edit-race + cancellation tests,
  far-photoreal fast LOD, culling audit; render/far shader sources last edited 12:37,
  `terrain_window` 12:32, `app_tick/far_edit` 12:48:39). After 12:48:43, concurrent agents
  changed physics/gameplay (12:54–13:01) and editor/rust_game debug (13:03); the app's
  window/mode/display helpers were moved to `app_tick/present_pacing.rs` (13:02) and
  `present_pacing.rs`/`graphics_options.rs` clippy fixes applied (13:07). Final rebuild
  `/private/tmp/voxy_app_r23_final2` = `c30b10cb…` (13:11:31, `target/release/voxy_app`)
  therefore differs from the evidence binary by **more than** the helper refactor +
  clippy: it also links the later physics/gameplay edits (editor edits do not link into
  `voxy_app`). Renderer/far-LOD/bodycam shader sources and `terrain_window`/`far_edit`
  logic are unchanged after the evidence build; far-LOD/bodycam paths are expected
  equivalent, and a short final-binary confirmation pair was run and archived under
  `final-binary-confirmation/` (far-edit: far-sync p99 51.52/max 58.92 ms vs far-async
  p99 11.65/max 12.87 ms; bodycam: GPU p50 7.10/p95 12.10/p99 13.54 ms, frame p95
  14.88/p99 18.99; fast: GPU p50 7.47/p95 11.86/p99 14.61, frame p95 14.88/p99 15.83).
- **Round-24 baseline and binary:** round-24 baseline commit is **`217d43ea`** (round 23,
  committed 14:10:05). Evidence binary is `/tmp/voxy_app_r24b` sha256
  `3e3882cebaceab0e64fecfc2f770ac7ba159e14aac275d20f056edae39c286aa`, built 14:29:15 from
  `217d43ea` + round-24 working-tree changes (scaled HDR scene target + scaled depth +
  linear bodycam-post upscale; `--photoreal-scale`/`--bodycam-quality` presets; worker-side
  far quad packing and fingerprint hashing) plus concurrent other-agent physics/gameplay
  state. Post-evidence edits: task-151 (14:42–14:47: `far_lod.rs` test-only, `terrain_window.rs`
  field order/tests, `bodycam.rs` removed a stale clippy `#[expect]`, no codegen); task-153
  (`VoxyApp` custom `Default`, `PendingFarRefresh` field order, scaled-camera-uniform test
  assertion, tooling/docs). No render/app runtime behavior changed after the evidence
  build; a later `target/release` rebuild `6af32bc9…` (14:49:36) includes subsequent
  physics/gameplay WIP. **Round-24 evidence state (corrected):** `bodycam-quality/` was
  planned as 3 pairs × 4 arms (12 runs), but **only 3 runs are valid 160 Hz evidence**:
  `pair01-bodycam`, `pair01-bodycam-75`, `pair01-bodycam-50` on the M27P6 `Monitor #10100`
  at 160 Hz (1920x1080 at (160,-2130)). **9 runs are excluded**: `pair01-bodycam-balanced`
  and all pair02/pair03 arms landed on the 120 Hz main/default `Monitor #41055`
  (`pair01-bodycam-balanced` at 3840x2160; the rest at 1920x1080 (1096,438)). They are
  moved to `rejected-120hz-fallback/` with per-run displays in `excluded-runs.json`, and
  the original contaminated summary/README are kept there for audit; they are not
  evidence for any 160 Hz or 8.33 ms claim. M27P6 was reachable only for the first three
  runs; the exact offline instant is unknown, it was found offline by ~14:36 and is still
  offline now, so no rerun was possible. The run-time tool did not yet reject fallback;
  it now rejects requested-monitor mismatches (refresh/name) and mixed-display summaries,
  and reports `far_refresh.prepacked`. No windowed runs were made after detecting the
  fallback. Host load was ~9–11 during pair01 and there is one run per arm; this is not a
  quiet-host repeat. Earlier round-23 commands remain below.
- **Round-25 baseline, binary and display state:** round-25 baseline commit is
  **`b026451b`** (round 24, committed 15:37:52). The M27P6 160 Hz display was **offline for
  the whole round** (only built-in 120 Hz main + LG UltraFine 60 Hz online), so **no
  windowed runs were made** and no main-display window was opened. All round-25 evidence is
  Metal offscreen + CPU unit tests, archived under `bodycam-quality-tiers/`. Release binary
  `target/release/voxy_app` sha256 `b5fdd9a5…` was built at 16:31:37 from `b026451b` +
  round-25 working tree + concurrent external physics/audio WIP; it was **not** used for
  windowed runs. Round-23 baseline numbers below are the only in-window terrain/bodycam
  measurements; strict 8.33 ms status is unchanged (not proven).
- **Round-27 baseline, binary and display state:** round-27 baseline commit is
  **`f801f312`** (round 26, committed 18:55:34). M27P6 160 Hz was **offline** all round
  (built-in 120 Hz + LG 60 Hz only); **no windowed runs** were made. Round-27 evidence is
  offscreen Metal + CPU/runtime tests, archived under `far-photoreal-blocklight/`. Release
  binary `target/release/voxy_app` sha256 `a994fd58…` was built at 19:15:55 from `f801f312`
  + round-27 working tree + concurrent external WIP; it was **not** used for windowed runs.
- Round-23 commands:
  - `... --profile-scenario terrain --present-mode fifo|immediate --arms baseline,layered,far-lod --pairs 2 --warmup 5 --seconds 30`
  - `... --profile-scenario far-edit --present-mode fifo --arms far-async --pairs 2 --warmup 5 --seconds 20`
  - `... --profile-scenario far-edit --present-mode immediate --arms far-sync,far-async --pairs 3 --warmup 5 --seconds 20`
  - `... --profile-scenario far-edit --arms bodycam,bodycam-fast --pairs 5 --warmup 4 --seconds 15`
  - culling OFF: env `VOXY_VEGETATION_FULL_DRAWS=1 VOXY_VEGETATION_CULL_SHADOW_RECEIVERS=0`, `--arms bodycam --pairs 3 --warmup 4 --seconds 15`
  - `... --profile-scenario far-edit-race --arms far-async --pairs 3 --warmup 5 --seconds 25`
  - final-binary confirmation (binary `c30b10cb…`, M27P6 160 Hz): `--profile-scenario far-edit --arms far-sync,far-async --pairs 1 --warmup 4 --seconds 12`, and `--arms bodycam,bodycam-fast --pairs 1 --warmup 4 --seconds 10`
- Feature run:
  `python3 tools/qualify_window_stress.py --app target/release/voxy_app --arms baseline,layered,far-lod --pairs 3 --warmup 5 --seconds 30 --output <dir>`
  - `baseline`: `--stream-terrain --terrain-layers 1` (no far)
  - `layered`: `--stream-terrain --terrain-layers 2` (no far)
  - `far-lod`: `--stream-terrain --far-lod --terrain-layers 2`
- Optimization A/B:
  `python3 tools/qualify_window_stress.py --before-app <before> --after-app <after> --compare-arm far-lod --pairs 5 --warmup 5 --seconds 30 --output <dir>`
- Round-22 genuine far-edit A/B (same binary, explicit sync toggle):
  `python3 tools/qualify_window_stress.py --app <binary> --profile-scenario far-edit --arms far-sync,far-async --pairs 5 --warmup 5 --seconds 20 --output <dir>`
  — binary `e1d29a45…` (pre-photoreal-shader build).
- Round-22 windowed bodycam stress:
  `python3 tools/qualify_window_stress.py --app <binary> --profile-scenario far-edit --arms far-async,bodycam --pairs 3 --warmup 5 --seconds 20 --output <dir>`
  — binary `3a264b25…` (current source with upgraded `far_photoreal.wgsl`).
- Tool arms: `baseline`, `layered`, `far-lod`, `far-async`, `far-sync` (adds
  `--far-refresh-sync`), `bodycam` (adds `--bodycam`). Scenarios: `terrain` (walking +
  ≥2 window transitions) and `far-edit` (deterministic far-affecting edit bursts).
- Tool modes: feature (`--arms`), optimization A/B (`--before-app/--after-app`), summary
  comparison (`--compare-before/--compare-after`, compares two summary files by matching
  arm names), `--clean` (drops stale `runs/` and generated root metadata before a run;
  default keeps existing artifacts and overwrites matching `pairNN-arm` directories).
- Final round-22 source rebuild: `3d9c1a86…` (`target/release/voxy_app`). After the
  far-edit/bodycam evidence runs, `app_tick` far-edit code moved verbatim to
  `crates/voxy_app/src/app_tick/far_edit.rs` to stay under the 1500-line production
  budget, and one `frame_profile` test assertion was reworded for clippy — no behavior
  change; render/bodycam sources are unchanged since `3a264b25…`. A 1-pair far-edit smoke
  on `3d9c1a86…` reproduced the A/B (far-sync p99 51.6 ms / max 61.5 ms; far-async p99
  8.73 ms / max 8.87 ms; 109 edits; 49 started / 10 completed / 39 stale / 99 coalesced).
- The tool requires a real window/GPU/display session; on a headless host the app fails
  with no desktop window and the tool reports that limitation (no offscreen fallback for
  the app). Use the Metal offscreen tests for headless far/bodycam GPU coverage.

## Strict 8.33 ms target status (honest verdict)

**The strict 8.33 ms target FAILS on this 120 Hz built-in display, and it cannot pass
with 120 Hz presentation pacing**: the display refresh quantum itself is
`1000 / 120 = 8.3333 ms`, already above 8.33 ms. Measured presented intervals cluster at
p50 ≈ 8.33 ms (mean presented FPS ≈ 120.0), so ~50% of intervals exceed 8.3333 ms purely
from refresh/compositor quantization/timer jitter (optimized far-lod: 9114 / 17994
intervals > 8.3333 ms, 50.6%; before A/B: 9063 / 17971, 50.4%). The report's own
`frame_budget_met` is also `false` (`p99 <= 8.3333 ms` is not met). Meeting a strict
8.33 ms per-interval budget would require a >120 Hz display mode and a faster present
path, not a code change in this budget.

Round-22 arms below refine this picture: `far-sync` misses the 120 Hz cadence badly
(p99 ~52 ms, ~107.6 FPS), `far-async` restores 120 Hz cadence (p99 8.59 ms, 0 >12 ms),
and the windowed bodycam/photoreal arm is GPU-bound at 1080p (p95/p99 ~16.6/16.7 ms,
~112 FPS, HDR scene GPU p95 ~13.1 ms) — see the round-22 sections.

What *is* met / measured separately:

- **120 Hz cadence**: p50 8.33 ms, mean presented FPS 120.0; `over_60hz` (intervals
  > 16.667 ms) after optimization: **0 in all 5 runs** (before: 3, 5, 4, 3, 4 per run =
  **19 total**, median 4/run).
- **Long-stall tail (A/B, 5 runs each)**: after optimization p99 8.70 ms (median/run),
  median of per-run maxima 10.82 ms, worst-run max 16.65 ms; **totals across 5 runs: 1
  interval > 12 ms (also the only > 15 ms, pair02-after 16.65 ms), 0 > 20 ms, 0 > 30 ms**
  (medians/run: 0 / 0 / 0 / 0; > 10 ms totals 25, median 3/run). Before optimization:
  every run had 30+ ms stalls — totals **48 > 12 ms** (per run 16,7,9,8,8; median 8),
  **19 > 15 ms** (3,5,4,3,4; median 4), **12 > 20 ms** (2,2,4,2,2; median 2),
  **6 > 30 ms** (1,1,1,1,2; median 1), **106 > 10 ms** (median 12); median of per-run
  maxima 32.17 ms.
- GPU primary resident voxel pass (Metal timestamps, delayed samples): p50 1.7 ms,
  p99 5.0–5.3 ms, max 6.4–6.9 ms; far-lod adds ~0.26 ms to p99 vs baseline, so GPU
  execution is below the 8.33 ms frame period. Across all feature frames,
  `render_cpu_ms` p50 **8.235 ms** / mean 8.222 ms and `acquire_ms` p50 **7.987 ms** /
  mean 7.964 ms (A/B: render p50 8.234 / mean 8.208, acquire p50 7.981 / mean 7.949).
  `render_cpu_ms` therefore includes the ~8.0 ms presentation/acquire wait plus ~0.24 ms
  submission; it is not GPU execution time.

## Feature comparison (3 alternating pairs, 9 runs)

All per-arm numbers below are **medians across the 3 runs** unless labelled totals.
`>N ms` columns in the first table are median counts per run; the second table gives the
summed counts across all 3 runs of each arm.

| arm | near layers | near chunks / quads | far macros / quads | p50 | p95 | p99 | median max | worst max | >10 ms | >12 ms | >60 Hz | FPS |
|---|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| baseline | 1 | 9 / 2072 | — | 8.335 | 8.486 | 8.824 | 10.298 | 32.672 | 6 | 0 | 0 | 120.00 |
| layered | 2 | 18 / 2072 | — | 8.336 | 8.450 | 8.914 | 11.592 | 16.631 | 4 | 0 | 0 | 120.00 |
| far-lod | 2 | 18 / 2072 | 45 / 20446 | 8.335 | 8.521 | 9.717 | 11.920 | 18.814 | 22 | 0 | 0 | 120.00 |

Feature totals across the 3 runs per arm (summed raw CSV counts):

| arm | >8.3333 ms | >8.33 ms | >10 ms | >12 ms | >15 ms | >20 ms | >30 ms | >60 Hz |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| baseline | 5394 | 5575 | 16 | 2 | 1 | 1 | 1 | 1 |
| layered | 5479 | 5690 | 14 | 1 | 1 | 0 | 0 | 0 |
| far-lod | 5442 | 5594 | 97 | 18 | 1 | 0 | 0 | 1 |

- Per-run outliers behind those totals: baseline pair01 had max 32.67 ms (2 >12 ms, one
  >30 ms); far-lod pair02 had max 18.81 ms (18 >12 ms, 1 >15 ms, 73 >10 ms); layered
  pair02 had max 16.63 ms (1 >12 ms); pair03 was smooth for all arms (far-lod p99 8.65 ms,
  max 10.36 ms, >10 ms = 2, >12 ms = 0). `>60 Hz` totals are baseline 1 (pair01) and
  far-lod 1 (pair02); the per-arm median is 0.
- Baseline vs layered: p99 +1.0%, median max +12.6% — the second near layer is nearly free
  at 1080p; GPU p99 5.024 → 4.768 ms. Totals >12 ms: baseline 2 vs layered 1.
- Baseline vs far-lod: p99 +10.1% (8.82 → 9.72 ms), median max +15.8%, >10 ms total
  16 → 97; this is dominated by the pair02 far-lod render/acquire outlier (73 >10 ms incl.
  18 >12 ms) — pair01 far-lod had 22 >10 ms / 0 >12 ms and pair03 far-lod 2 >10 ms /
  0 >12 ms. GPU p99 5.024 → 5.282 ms.
- Terrain transition work is off the frame loop: in the far-lod arm, window transition
  `far_build_ms` medians are **157.54 ms cold** (range 155.68–158.20) and **54.80 ms warm**
  (53.70–55.88); transition wall latency medians are **174.75 ms** (174.42–175.63) and
  **75.52 ms** (75.49–75.53); startup far build median 254.98 ms (251.32–255.45). Across
  all 13 far-lod runs (feature + A/B) the corresponding medians/ranges are 157.54 ms
  (151.96–175.99) cold and 54.20 ms (53.52–82.14) warm, latency 174.75 ms
  (168.40–199.53) / 75.50 ms (75.41–108.77). Baseline/layered transitions (no far) have
  median latency 7.55/8.58 ms (baseline; one run 16.93/17.07) and 16.02/17.03 ms (layered).
  Main-loop transition uploads: near upload median **0.409 ms** (0.329–0.459), far upload
  median **0.252 ms** (0.236–0.304); near mesh derive median 8.974 ms (8.624–9.504) runs
  in the worker.
- Far workload captured in the JSON report (`voxel_workload.{near_layers, near_quads,
  far_lod}`): far_lod layers=2, macro_candidates=49, macro_chunks=45, quads=20446
  (19711 opaque, 735 translucent), masked_cells=27820, source_generated=181,
  source_resident=75, cache_hits=19, cache_misses=26, cache_entries=64,
  cache_bytes=449,964, volume_entries=68, volume_bytes=8,912,896. Baseline/layered have
  `near_layers` 1/2, `resident_chunks` 9/18 and `near_quads` 2072 in both.
- GPU primary pass (median across runs): baseline p50 1.710 / p99 5.024 / max 6.900 ms;
  layered 1.712 / 4.768 / 6.750 ms; far-lod 1.728 / 5.282 / 6.398 ms.
- **Variability**: the pair02 far-lod outlier (18 >12 ms, max 18.81 ms) and pair01 baseline
  spike (32.67 ms) are render/acquire spikes (`far_refresh` and `terrain_window` stages
  ≤0.8 ms in those runs), while pair03 far-lod is smooth; the host was shared with other
  agents' concurrent builds. Pair order alternates (BLF / FLB / BLF) so arm order is not
  systematically biased; median-per-run statistics are reported alongside raw totals.

## Optimization A/B (5 alternating pairs, 10 runs, far-lod arm)

Before = synchronous far edit refresh on the main loop and dirty-neighbor false positives;
after = only edited chunks outside the near cutout columns trigger a far refresh, and the
build runs on a coalesced background worker (`PendingFarRefresh`). Telemetry/CPU stages
(`rebuild_poll`, `terrain_window`, `far_refresh`, `vegetation_sync`) and near/far workload
were added to the profile report for attribution; both binaries include the telemetry.

Table values are medians across the 5 runs unless labelled totals; raw per-run counts are
in `summary.json` / `runs/`.

| metric | before | after | delta | change |
|---|---:|---:|---:|---:|
| p50 ms | 8.334 | 8.335 | +0.000 | +0.00% |
| p95 ms | 8.484 | 8.470 | −0.014 | −0.17% |
| p99 ms | 9.370 | 8.697 | −0.673 | **−7.18%** |
| median max ms | 32.169 | 10.816 | −21.353 | **−66.38%** |
| worst max ms | 32.574 | 16.654 | −15.920 | −48.87% |
| >12 ms intervals (median/run) | 8 | 0 | −8 | −100% |
| >15 ms intervals (median/run) | 4 | 0 | −4 | −100% |
| >20 ms intervals (median/run) | 2 | 0 | −2 | −100% |
| >30 ms intervals (median/run) | 1 | 0 | −1 | −100% |
| >10 ms intervals (median/run) | 12 | 3 | −9 | −75.0% |
| >60 Hz cadence intervals (`over_60hz`, median/run) | 4 | 0 | −4 | −100% |
| mean presented FPS | 119.83 | 120.00 | +0.17 | +0.14% |
| GPU primary p99 ms | 5.296 | 5.272 | −0.024 | −0.45% |

Totals across the 5 runs of each arm (summed raw CSV counts; 17971 before / 17994 after
presented intervals):

| metric | before total | after total | delta |
|---|---:|---:|---:|
| >8.3333 ms (refresh budget misses) | 9063 | 9114 | +51 |
| >8.33 ms (strict target misses) | 9379 | 9389 | +10 |
| >10 ms | 106 | 25 | −81 |
| >12 ms | **48** | **1** | −47 |
| >15 ms | **19** | **1** | −18 |
| >20 ms | **12** | **0** | −12 |
| >30 ms | **6** | **0** | −6 |
| >60 Hz cadence | **19** | **0** | −19 |

Per-run counts:
- >12 ms: before `[16, 7, 9, 8, 8]`; after `[0, 1, 0, 0, 0]` (only pair02-after, which
  also supplies the single >15 ms interval).
- >20 ms: before `[2, 2, 4, 2, 2]`; after all 0. >30 ms: before `[1, 1, 1, 1, 2]`; after
  all 0. >60 Hz: before `[3, 5, 4, 3, 4]`; after all 0.
- Per-pair frame maxima: before 31.51 / 32.12 / 32.57 / 32.18 / 32.17 ms → after 10.44 /
  16.65 / 11.00 / 10.82 / 10.47 ms.
- `far_refresh` stage max: before per-run `[30.013, 31.530, 31.006, 31.583, 31.567]` ms —
  **median 31.530 ms**, max across runs **31.583 ms**; after per-run
  `[0.0901, 0.0900, 0.0924, 0.0920, 0.0943]` ms — **median 0.092 ms**, max across runs
  **0.094 ms**. Preparation spike max: 31.705 ms → 0.734 ms.
- The only >12 ms frame in the after arm is pair02-after's 16.65 ms render/acquire spike
  (its `far_refresh` max is 0.090 ms); the remaining tail is render/present/compositor, not
  far/terrain prep.

### What changed

1. **Precise far-dirty filtering** (`app_tick.rs::refresh_world_geometry`): `dirty_chunks`
   contains derived-data invalidations (all six face neighbors), which previously marked
   far dirty when a neighbor landed outside the near column box even though only the
   near-cutout chunk was edited. Far macro content only changes for chunks whose **own
   revision** changed, so the app now filters dirty entries by comparing
   `derived_chunks.light.stamp.center` with the world chunk revision and feeds only those
   edited chunks to `far_lod_chunk_edits_affect_far`. In the terrain stress profile all
   edited chunks lie inside the near cutout, so the 30 ms far rebuild (which produced the
   same far fingerprint) no longer runs at all.
2. **Coalesced background far refresh** (`terrain_window.rs::PendingFarRefresh`): genuine
   far-affecting edits (edited chunk outside the near cutout, e.g. halo/side edits) spawn a
   `voxy-far-refresh` worker that builds the layered far window from a world snapshot and
   the shared `FarLodCache`. The main loop only polls (`is_finished`), validates that
   far-relevant resident revisions are unchanged, and uploads the finished layer (~0.1 ms
   measured stage max). Edits arriving while the worker runs leave `far_lod_dirty` set and
   coalesce into one follow-up; terrain-window publication cancels stale pending refreshes
   (code path; cancellation is not directly tested — see residual);
   near-cutout-only edits never start a worker. Unit tests:
   `far_refresh_inputs_ignore_near_cutout_edits` (outside-near revision detection),
   `far_refresh_runs_off_main_thread_and_coalesces_edits` (non-blocking spawn, coalesced
   follow-up, fingerprint-skip apply). These cover coalescing/stale-revision handling only,
   not cancellation.
3. **Telemetry**: `frame_profile` JSON now reports `cpu_stages` with `samples` + `max_ms`
   (`rebuild_poll`, `terrain_window`, `far_refresh`, `vegetation_sync` added in the app),
   GPU stage `max_ms`, and `voxel_workload.{near_layers, near_quads, far_lod}`; the tool
   reconstructs strict 8.33 ms / 8.3333 ms misses from CSV intervals and reports per-stage
   maxima and preparation spikes.

Other terrain/main-loop stages stayed tiny in all runs: `terrain_window` max 0.82 ms
(publish/upload/far upload), `rebuild_poll` 0.42 ms, `vegetation_sync` 0.13 ms,
`water` 1.58 ms, `pose_*` ≤3.1 ms.

## Round-22 genuine far-edit scenario and real A/B (5 alternating pairs)

The round-21 A/B removed false-positive far rebuilds; round-22 adds a scenario that
actually edits far terrain during the measured window and compares synchronous
main-loop far refresh (`far-sync`, `--far-refresh-sync`) against the coalesced background
worker (`far-async`). Raw evidence: `window-stress/far-edit/` (10 runs, binary
sha256 `e1d29a45f8019c642f6cd884c56cecd95310bff32da78936cf85c11df801be9a`).

**Scenario (`--profile-scenario far-edit`)**: a stationary 1920×1080 window at
`terrain_center` (anchor 0,0,0, radius 1, near layers 2); every 120 ticks (2 s) an
11-tick (odd) burst runs where each edit tick commits four stone/air toggles at fixed
local `(16,12,16)` positions in the four corner halo chunks at distance
`terrain_radius + 1` — chunks `(±2,0,±2)` at radius 1, one chunk outside the near cutout
in **both** X and Z. Neither the edited chunks nor any face neighbor are near resident
chunks, so no near rebuild is triggered; terrain transitions stay 0 and the camera does
not move. Each 25 s run issues **142 edit commits × 4 writes = 568 far-affecting block
edits**; each commit invalidates the far macro containing its chunk and cache neighbors.
The profile report gained `voxel_workload.far_refresh` counters (`sync`, `edit_commits`,
`started`, `completed`, `uploads`, `stale_discarded`, `cancelled`, `coalesced`) plus the
`far_refresh` CPU stage (`p50/p95/p99/max`).

**A/B result (5 alternating pairs, medians across runs unless labelled totals)**:

| metric | far-sync | far-async | delta | change |
|---|---:|---:|---:|---:|
| p50 ms | 8.337 | 8.334 | −0.003 | −0.03% |
| p95 ms | 8.605 | 8.460 | −0.146 | −1.69% |
| p99 ms | 51.977 | 8.588 | −43.389 | **−83.48%** |
| median max ms | 57.146 | 10.415 | −46.731 | **−81.78%** |
| worst max ms | 58.260 | 10.534 | −47.726 | −81.92% |
| >12 ms intervals (median/run) | 53 | 0 | −53 | −100% |
| >20 ms intervals (median/run) | 50 | 0 | −50 | −100% |
| >30 ms intervals (median/run) | 50 | 0 | −50 | −100% |
| >10 ms intervals (median/run) | 55 | 4 | −51 | −92.7% |
| mean presented FPS | 107.55 | 120.00 | +12.45 | +11.58% |
| `far_refresh` stage max (max across runs) | 57.585 ms | 1.232 ms | −56.353 | −97.86% |
| GPU primary p99 ms | 5.687 | 5.693 | +0.006 | +0.11% |

Totals across the 5 runs: far-sync had 10749 presented intervals (FPS 107.55) with
**265 >12 ms, 251 >15 ms, 248 >20 ms, 248 >30 ms, 248 >60 Hz** (per-run >12
`[55,53,52,54,51]`, >30 `[50,49,50,50,49]`; `far_refresh` per-run max
`[57.585,56.663,52.391,53.698,57.032]` ms, median 56.663 ms). far-async had **11995**
intervals (FPS 120.00) with **16 >10 ms and 0 >12/>15/>20/>30/>60 Hz** (per-run >10
`[4,3,1,4,4]`; `far_refresh` per-run max `[1.232,0.348,0.426,0.419,0.331]` ms, median
0.419 ms). `far_refresh` foreground p99: far-sync ~51 ms, far-async ~0.06 ms.

Far-refresh counters (totals across 5 runs): **far-sync**: edits 710, started 316,
completed 316, uploads 304, stale 0, cancelled 0, coalesced 0 — every edit batch built
and uploaded synchronously on the main loop, stalling ~50–57 ms per burst tick.
**far-async**: edits 710, started 318, completed 65, uploads 60, stale_discarded 253,
cancelled 0, coalesced 645 — edits during an in-flight build coalesce (`coalesced` 645,
~129/run); most intermediate builds are discarded as stale because further edits landed
while they ran (`stale_discarded` 253); the layer converges to the toggled state at the
end of each odd burst (`uploads` 60, ~12/run = one per burst) while the main loop only
polls/starts/uploads (≤1.23 ms max, median per-run 0.42 ms). `cancelled` is 0 because
the scenario has no terrain window publication/center changes. **Cancellation is not
exercised by any stress run and has no dedicated unit test**: the round-21 unit test
covers coalescing and stale-revision handling only, while `cancel_pending_far_refresh`
(terrain publication / stale-center cancellation) remains untested — listed as a
residual.

## Windowed bodycam / photoreal stress at 1920×1080 (3 alternating pairs)

Raw evidence: `window-stress/bodycam/` (6 runs, final binary sha256
`3a264b25ee48424e94645c32d382bd5baf5b80e308e887a28ae0bf83d8166b5c`).
Command:
`python3 tools/qualify_window_stress.py --app target/release/voxy_app --profile-scenario far-edit --arms far-async,bodycam --pairs 3 --warmup 5 --seconds 20 --output <dir>`
(`bodycam` arm adds `--bodycam`: photoreal HDR pass with the upgraded far photoreal
shader + near photoreal + CMOS/ISP post; `far-async` is the primary LCD pass baseline on
the same far-edit stress). A `--profile-scenario terrain --bodycam` probe was run first
and produced a valid 3600-frame profile (p99 8.86 ms, GPU HDR p99 5.42 ms) but
`terrain_transitions=0`: profile walking uses the primary camera basis, and the bodycam
camera does not drive the terrain transition path, so the app rejects terrain profiles
with <2 transitions. The deterministic `far-edit` scenario avoids that dependency and
also exercises far refresh during bodycam rendering.

| arm | p50 | p95 | p99 | median max | worst max | >12 ms (total) | >20 ms | >60 Hz | FPS | GPU p50 / p95 / p99 / max |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| far-async | 8.334 | 8.603 | 8.783 | 10.533 | 13.599 | 1 (7196 intervals) | 0 | 0 | 120.00 | 1.834 / 4.690 / 5.688 / 6.689 ms (primary LCD pass) |
| bodycam | 8.342 | 16.614 | 16.733 | 25.061 | 25.104 | 555 (6715 intervals) | 2 | 209 | 111.95 | 6.989 / 13.097 / 14.990 / 15.958 ms (HDR photoreal scene slot, pre-CMOS/ISP) |

- Far refresh stayed off the frame loop in both arms: 190 bodycam starts, 39 completed,
  36 uploads, 151 stale, 386 coalesced across 3 runs (far-async: 192/39/36/153/387);
  `far_refresh` stage max 0.389 ms (bodycam) / 4.865 ms (far-async, one outlier run);
  CPU `terrain_window`/`rebuild_poll`/`vegetation_sync` are sub-millisecond in both arms.
- **Honest strict/120 Hz status**: the primary LCD far-edit arm holds 120 Hz cadence
  (p99 8.78 ms, 0 >12 ms except one 13.6 ms spike). The bodycam/photoreal arm at
  1920×1080 is **GPU-bound**: the HDR photoreal scene pass itself has p50 ~7.0 ms,
  p95 ~13.1 ms, p99 ~15.0 ms (max ~16–17 ms), so ~182 intervals/run take two refresh
  periods (p95/p99 ≈ 16.6/16.7 ms, mixed mean 112 FPS; 555 >12 ms, 209 >60 Hz, 2 >20 ms;
  worst single interval 25.1 ms). Strict 8.33 ms fails for the bodycam arm (and cannot
  pass on 120 Hz pacing anyway); this is photoreal GPU cost, not far edit refresh
  (foreground far prep ≤0.39 ms; far layer uploads coalesce in the background).
- GPU note: in bodycam mode the profile's GPU timestamp samples come from the HDR
  photoreal scene pass timestamp slot (pre-CMOS/ISP post), while the generic
  `gpu_scope` string still says "primary resident voxel pass only"; frame intervals and
  CPU stages remain the foreground metrics.

## Far photoreal shader fidelity upgrade

`far_photoreal.wgsl` was extended from the round-20 subset toward near parity with
`voxel_photoreal.wgsl` while keeping the far constraints:

- added the shared multi-scale FBM detail (`hash31`/`value_noise_3d`/`fbm3`), rock/moss/
  soil/water palette calibration with mineral/stain detail, FBM normal-gradient relief
  projected to the tangent plane and **Tokuyoshi/Kaplanyan screen-space specular AA**;
- added **puddles + concentric rain ripples** (`puddle_mask` from macro FBM, ripple
  gradient, porous wet darkening, roughness → 0.03), **dual-lobe wet clearcoat** (wet
  sun/flashlight GGX + clearcoat lobe + Fresnel), **sky/environment reflection
  approximation** with Lagarde specular occlusion, and the **IES tactical flashlight +
  Henyey-Greenstein volumetric dust cone** (8-step ray-march);
- kept the documented far omissions: no per-voxel light field (sky exposure approximated
  from coarse macro AO), no ray-marched voxel sun shadow or puddle wall occlusion, no
  warm block light, and no skin/hair/eye coat paths (far terrain only). Policy constant
  `FAR_LOD_PHOTOREAL_POLICY` and shader/module docs updated. (Round 27 supersedes the
  lighting part with coarse block-light transport + bounded sun shadow; remaining
  omissions are listed in the round-27 section/gaps.)

Metal offscreen bodycam evidence (`cargo test --locked -p voxy_render --lib
metal_offscreen_bodycam_photoreal -- --nocapture`, 2.1–2.5 s):

- 64×64: `far_lit=1404 near_lit=264 both_far=1224 both_near=264`; wet/dry
  `differing_pixels=1404` (wetness/clearcoat/puddle path active).
- 1920×1080: `far_lit=438482 near_lit=78320 both_far=382554 both_near=78320`; wet/dry
  `differing_pixels=438482`.
- The near-occludes-far handoff centre assertion and far/near shading difference still
  hold; `noop_backend_validates_far_photoreal_pipeline_in_bodycam_pass` validates the
  upgraded WGSL. Far build/upload costs are unchanged by the shader (far-edit and
  bodycam runs show same far workload: 45 macros / 20,446 quads / 27,822 masked cells);
  the added shading cost is captured by the bodycam GPU measurements above.

## Round-23 present-mode / 160 Hz experiment (strict 8.33 ms)

FIFO at 160 Hz has a 6.25 ms refresh quantum, so a FIFO run can in principle keep every
interval below 8.33 ms if frame cost stays under one refresh; `immediate` removes vsync
(tearing/uncapped) and the app drives the winit run loop with `ControlFlow::Poll` when the
effective mode is Immediate/Mailbox (`--present-mode mailbox` falls back to FIFO on Metal;
Mailbox is not advertised). Per-run reports record `present_mode_requested`,
`present_mode` (effective) and `display`.

**Terrain, 2 pairs (6 runs per mode), M27P6 160 Hz:** medians across runs; strict p99 ≤ 8.33 ms.

| arm | FIFO p50 / p95 / p99 / max | FIFO >12 ms | immediate p50 / p95 / p99 / max | immediate >12 ms |
|---|---:|---:|---:|---:|
| baseline | 6.35 / 8.68 / **11.81** / 28.27 | 43.5 | 6.21 / 12.18 / **12.94** / 16.49 | 777 |
| layered | 6.39 / 8.66 / **9.03** / 14.45 | 6.5 | 6.24 / 12.18 / **13.05** / 27.68 | 816.5 |
| far-lod | 6.44 / 8.64 / **8.98** / 14.91 | 3.5 | 6.19 / 12.14 / **12.90** / 16.98 | 652 |

**Far-edit, 160 Hz:** FIFO `far-async` (2 runs): p50 6.36 / p95 8.46 / p99 **8.80** ms,
median max 18.36, >12 median 5.5/run. Immediate A/B (3 pairs): `far-sync` p50 6.28 /
p99 **53.96** ms (synchronous far builds); `far-async` p50 5.97 / p95 12.23 / p99 **14.71**
ms, ~589 >12 ms intervals/run. Reference 120 Hz FIFO far-edit (`far-edit/`): far-async
p99 8.59 ms, 0 >12.

**Verdict (honest):**
- **Strict per-interval p99 ≤ 8.33 ms is not met on this Mac**, neither at 160 Hz FIFO
  (p99 8.80–11.81) nor immediate (p99 12.9–14.7). p50 is 6.2–6.4 ms at 160 Hz, so the
  median frame fits one 160 Hz period, but the tail (far refresh/upload, terrain
  publication/prep, host jitter) misses and lands at 12.5 ms/2 periods; baseline terrain
  shows 28–41 ms spikes.
- **Immediate/uncapped is worse, not a gate path:** removing vsync with Poll gave ~160 FPS
  but p95 ~12.2 ms and 650–820 intervals >12 ms per run (queue/backpressure bursts); it
  bypasses display sync (tearing), is not scanout-verified, and should be treated as a
  measurement/diagnostic mode only.
- 160 Hz FIFO is the legitimate, display-paced path and is much closer to budget than
  120 Hz FIFO, but still fails strict 8.33 ms without reducing frame cost/jitter below
  one 160 Hz period (6.25 ms) and eliminating far-refresh/publication stalls.
- The 120 Hz FIFO evidence in earlier sections remains intact and unchanged.

## Round-23 cancellation/stale-center coverage and far-edit-race

- New unit tests in `crates/voxy_app/src/terrain_window.rs`:
  `far_refresh_cancellation_discards_pending_build_on_terrain_publish` (cancel token set
  by `cancel_pending_far_refresh` -> finished build discarded, `cancelled=1`, no
  apply/upload) and
  `far_refresh_stale_center_discards_old_build_and_rebuilds_at_new_center` (pending build
  for center A discarded when center moves to B, `cancelled=1`, dirty schedules a follow-up
  build for B which applies with `completed=1`). Both pass with the existing coalescing
  and near-cutout revision tests.
- Deterministic stress case `--profile-scenario far-edit-race`: same corner-halo edits but
  issued **every tick**; the character is teleported one chunk (+X) at ticks 300 and 900
  to trigger two real terrain-window replacements. Continuous edits keep a
  `PendingFarRefresh` in flight so the window request cancels it via
  `cancel_pending_far_refresh` (same call path as publish).
- Evidence `far-edit-race/` (3 runs, M27P6 160 Hz): every run transitions=2,
  **cancelled=2**, stale_discarded 613–626, coalesced 1783–1784, edits 1801–1802,
  started 616–629, completed/uploads 0 (continuous edits keep intermediate builds stale),
  far_refresh foreground stage max ~0.18 ms; frame p50 6.28 / p99 8.70 ms, max 15–42 ms.
  This closes the round-22 residual where cancellation was untested.

## Round-23 bodycam optimization: culling audit, far-detail LOD A/B

**Culling audit.** Camera-visibility culling is already applied on the main paths:
- near chunks (`encode_voxel_layers`) and far macro chunks (`encode_far_layers`) are
  clip-space AABB frustum-culled per camera (bodycam pass uses the bodycam camera
  view-projection; `clip_space_aabb_culling_rejects_fully_outside_chunks`).
- native vegetation instances are culled per camera frustum, per light/shadow frustum and
  by the conservative shadow-receiver band proof (`ClipVolume`), with per-instance bounds;
  `cull_instances` and `cull_shadow_receivers` are on by default. GPU pixel equivalence is
  proven by the ignored Metal test `clipped_vegetation_matches_full_draw_pixels` (passes:
  full draws vs instance culling vs receiver culling produce identical pixel bytes and
  identical shadow-depth bytes). `capture_shadow_receiver_comparison` is the app shadow
  audit path.
- The shadow receiver pass is a full-screen triangle (cannot be culled); skinned actor +
  two companion animal meshes are one combined skinned mesh drawn with all opaque/fibre
  ranges (no frustum/self-occlusion cull; small vertex count and the bodycam eye sits at
  the actor); the indirect mesh draw is unused in the profile app; decals/scene overlays/
  separate water or medium passes are not present in the profile app. Distance/fog culling
  of visible far terrain or plants and Hi-Z occlusion culling would change visible pixels
  and are **not** pixel-safe; the first-person actor body cannot be safely dropped because
  looking down can reveal it.
- Measured culling comparison — **loose, non-alternating before/after, not an alternating-pair
  A/B**: culling OFF (`VOXY_VEGETATION_FULL_DRAWS=1 VOXY_VEGETATION_CULL_SHADOW_RECEIVERS=0`,
  `bodycam-culling-off/`, separate 3-run summary) vs culling ON (`bodycam-lod-ab/`
  `bodycam` arm, 5 runs interleaved with `bodycam-fast`, different time window):
  GPU p50 6.97 vs 7.64, p95 10.91 vs 12.19, p99 12.82 vs 14.48 ms; frame p50 7.96 vs
  8.41, p95 15.10 vs 15.12, p99 15.76 vs 18.75 ms. `bodycam-culling-off/compare.json`
  is a summary-level ON-vs-OFF diff, not paired evidence.
  **This is not evidence that culling helps** — only 13 plants are active in the near
  window, run order/GPU clock variance dominates, and culling OFF even measured faster;
  the pixel-equivalence test is the reliable correctness evidence, not a speed win.
- Far-detail LOD A/B (`--far-photoreal-fast`): 5 alternating pairs bodycam-full vs
  bodycam-fast (`bodycam-lod-ab/`, 160 Hz). GPU p50 7.64 vs 7.11 ms (−0.53 ms, −7%),
  p95 12.19 vs 12.44 (+0.25), p99 14.48 vs 14.24 (−0.24), max 16.89 vs 15.72 ms; frame
  p50 8.41 vs 8.37, p95 15.12 vs 15.26, p99 18.75 vs 18.89 ms, FPS 109.3 vs 108.7
  (medians). Some fast runs hit far-upload foreground spikes (far_refresh stage max up to
  8.18 ms; max frame 100 ms) — far layer upload bursts remain a tail source. Visual
  comparison at 1920x1080: fast/full differ on 406,734 pixels with mean absolute RGB delta
  0.02244 (all 438,482 far pixels lit) — fast keeps palette, puddle mask/porous wetness,
  wet clearcoat, sky reflection, flashlight and fog shared, but uses single-octave
  macro/fine noise and one-octave normal gradient and **disables mineral stain, micro
  noise, specular AA and puddle/water ripples**, with 2-step dust instead of 8; not
  pixel-identical.
- **Exact gap:** bodycam 1080p remains GPU/frame-bound (p95/p99 ~15.1/18.8 ms vs 8.33 ms
  budget; HDR scene GPU p95 ~12.2 ms). The dominant cost is the visible near+far PBR
  pixels (near photoreal + far photoreal), not culled-off-screen work; far-detail LOD
  reduces GPU p50 modestly but not the tail, and culling is already active/pixel-exact.
  Reaching 8.33 ms would require reducing visible near/far pixel shader cost (near PBR,
  far PBR/clearcoat/reflection) and far-upload/foreground spikes, not more culling.

## Round-24 bodycam render-scale/quality tiers and upload-stall removal

**Implementation**
- `BodycamPostProcess` owns a scaled HDR scene target and a matching scaled depth target
  (`new_with_scale`, `set_render_scale`, `render_size`, `depth_view`); output resolution
  and post uniforms stay 1920x1080 and the post linear sampler upscales the scaled HDR
  scene. `Renderer::set_bodycam_render_scale`/`bodycam_render_size`; bodycam passes build
  the camera uniform (viewport + view-projection) at the scaled render size and use the
  scaled depth view (near/far, skinned, vegetation, overlays, instancer). `--photoreal-scale
  <0.25..=1.0>` and `--bodycam-quality full|high|balanced|performance` (full=1.0, high=0.85,
  balanced=0.75+far detail LOD, performance=0.5+far detail LOD; explicit scale overrides
  preset; `--far-photoreal-fast` forces far LOD). Full-quality default remains 1.0; LCD
  path unchanged. `VoxyApp::default()` now explicitly keeps `photoreal_scale=1.0`,
  `bodycam_quality="full"` (derived Default had left 0.0/""). Profile reports
  `photoreal_scale`/`bodycam_quality`; tool arms `bodycam-75`, `bodycam-50`, `bodycam-high`,
  `bodycam-balanced`, `bodycam-performance`.
- Far-upload/publication stall removal: far edit-refresh and terrain-window workers build
  `PreparedFarLayer` = far window + CPU-packed `PreparedFarLod` + content fingerprint; the
  main loop only validates/revision-checks, skips unchanged fingerprints, and uploads
  prepared data (`upload_prepared_far_lod`). Sync `--far-refresh-sync` remains the on-main
  baseline. Validation/cancellation/atomicity preserved (cancel checks before return; main
  checks center/radius/layers/anchor/revisions). Reports add `far_refresh.prepacked`;
  logs add `prepacked=true upload_ms=…`. Tests: `far_prepack_stages_worker_quads_and_fingerprint`;
  prepacked assertions in coalescing/cancel/stale-center tests; quality preset/rejection
  tests; Metal scale comparison with scaled camera uniform.
- Tooling/evidence integrity: `summarize_run` rejects requested-monitor mismatches for
  `refresh:MHZ` and name selectors (`size:` monitor selection cannot be verified from the
  report, since it records window size not monitor size; mixed-display detection still
  applies); summaries refuse mixed displays; `format_readme` shows a MIXED-display warning
  and per-run displays instead of a first-run display line; `far_refresh.prepacked` is
  extracted into per-arm totals/medians, A/B metrics and README tables.

**Bodycam quality evidence (`bodycam-quality/`): only 3 of 12 planned runs are valid
160 Hz evidence.** Planned 3 pairs × 4 arms (`--profile-scenario far-edit --window-monitor
refresh:160 --warmup 4 --seconds 15`, binary `3e3882ce…`, base `217d43ea`).
Only `pair01-bodycam`, `pair01-bodycam-75`, `pair01-bodycam-50` landed on the M27P6
`Monitor #10100` at 160 Hz (1920x1080 at (160,-2130)). **9 runs are excluded**:
`pair01-bodycam-balanced` and all pair02/pair03 arms landed on the 120 Hz main/default
`Monitor #41055` (`pair01-bodycam-balanced` at 3840x2160; others 1920x1080 at (1096,438)).
They are moved to `rejected-120hz-fallback/` (per-run displays in `excluded-runs.json`;
original contaminated summary/README retained for audit) and are **not** evidence for any
160 Hz or 8.33 ms claim. The run-time tool did not yet reject fallback; the contamination
was found by a post-run display audit. M27P6 was reachable only for the first three runs;
exact offline time unknown, found offline by ~14:36, still offline (only built-in 120 Hz +
LG 60 Hz online); no rerun possible. All former 3-pair/median claims and the “quiet pair
pair03-bodycam-50 p99 8.47/max 8.53/GPU p95 7.17” result are **withdrawn** (they were on
the 120 Hz main display).

| valid 160 Hz run (pair01) | scale / quality | GPU p50 / p95 / p99 ms | frame p50 / p95 / p99 / max ms | >12 / >20 ms | FPS |
|---|---|---:|---:|---:|---:|
| bodycam | 1.0 / full | 7.06 / 11.60 / 13.23 | 8.343 / 15.520 / 21.341 / 22.471 | 427 / 18 | 109.9 |
| bodycam-75 | 0.75 / custom | 5.84 / 10.65 / 12.94 | 6.928 / 14.329 / 14.828 / 17.768 | 262 / 0 | 127.0 |
| **bodycam-50** | **0.5 / custom** | **5.22 / 8.28 / 10.54** | **6.299 / 14.664 / 14.902 / 16.669** | **346 / 0** | **134.4** |

- **Chosen tier: `bodycam-50` (`--photoreal-scale 0.5`, full far detail)** — justified only
  by the valid 160 Hz pair01 GPU ordering (p50 5.22<5.84<7.06; p95 8.28<10.65<11.60; p99
  10.54<12.94<13.23), the Metal visual deltas, and raw prepack/upload stats. `balanced`
  (0.75+far LOD) has no valid 160 Hz run; `performance` = 0.5+far LOD if far LOD is
  acceptable; `0.75`/full remain fidelity options.
- **Strict 8.33 ms is NOT proven.** At 0.5, GPU p95 8.28 ms is just under 8.33 in this
  single 160 Hz run, but frame p95/p99/max are 14.664/14.902/16.669 ms with 346 >12 ms
  intervals; full and 0.75 frame p95/p99 are 15.52/21.34 and 14.33/14.83 ms. There is one
  run per arm on 160 Hz, host load ~9–11, no repeated confirmation, and no scanout
  measurement. Do not read the single-run GPU p95 as a strict pass.
- **Visual deltas (Metal 1920x1080 far+near through BodycamPostProcess, 1.0 reference):**
  0.5 = 22,601 differing pixels (1.09%), mean abs RGB delta **0.408/255**, **PSNR 34.13
  dB**; 0.75 = 17,974 px (0.87%), 0.277/255, **PSNR 37.98 dB** (64x64: 19.94/24.04 dB).
  Full-quality output unchanged; no frame captures beyond pixel readback archived.
- **Far-upload stall raw stats (CPU-only; display-independent):** across all 12 runs
  far_refresh foreground stage max **0.151–0.307 ms (median 0.172 ms)**; the 3 valid 160 Hz
  runs were **0.194/0.182/0.162 ms (median 0.183)**. Edit-refresh `upload_ms` across all
  logged refreshes: **0.070–0.245 ms (median 0.105 ms, 107 samples)**; valid 160 Hz subset
  **0.070–0.138 ms (median 0.110 ms, 27 samples)**. Valid runs each had `prepacked=10`,
  `uploads=9`; workers packed quads and hashed fingerprints off-main. Loose before/after
  (not alternating; round-23 160 Hz `bodycam-lod-ab` bodycam arm, binary `570d1113…`,
  unpacked): far_refresh stage max `[0.509, 0.497, 0.307, 0.334, 0.366]` ms (median 0.366,
  max 0.509). The raw CPU stats include logs from all 12 runs; the 9 fallback runs remain
  excluded from all interval claims. Residual foreground cost is `queue.write_buffer`/state
  swap (~0.1–0.3 ms) and any GPU/driver/host stall.
- **Alternating 160 Hz stall/terrain A/B not completed:** the planned before/after
  far-edit and terrain far-lod compare runs fell back to main/LG displays (M27P6 offline;
  pair03-after skipped all frames) and were discarded, not archived. Terrain publication
  prepack is unit-tested only; no 160 Hz terrain measurement.

## Round-25 bodycam near-PBR/vegetation tiers and terrain near/publication prepack (offscreen only)

**Display/evidence state:** M27P6 160 Hz offline all round (only built-in 120 Hz + LG 60 Hz);
no windowed runs, no main-display window. Everything below is Metal offscreen or CPU unit
evidence; no round-25 160 Hz intervals or transition latencies were measured. Base
`b026451b`; release binary `b5fdd9a5…` (16:31:37, not used for windowed runs); evidence
`bodycam-quality-tiers/` (`metal-bodycam-quality.txt`, `terrain-publication.txt`,
`results.json`, `README.md`).

**Near-quality tier beyond render scale (`--bodycam-quality`; full default unchanged):**

| preset | scale | far LOD | near-PBR LOD | vegetation |
|---|---:|---|---|---|
| full | 1.0 | off | off | full |
| high | 0.85 | off | off | full |
| balanced | 0.75 | on | on | full |
| performance | 0.5 | on | on | reduced (every other active plant) |

- Explicit toggles `--near-photoreal-fast` (`camera.viewport.w > 0.5` in
  `voxel_photoreal.wgsl`) and `--vegetation-reduced`; far LOD unchanged. Near LOD =
  single-octave macro/fine noise + one-octave normal gradient; disables mineral stain,
  micro noise, specular AA and puddle/water ripples; 2-step dust. Palette, puddle mask,
  porous wetness, wet clearcoat, sky reflection, flashlight and fog stay shared. `VoxyApp`
  default remains 1.0/full/full/full; profile reports `photoreal_near_fast` and
  `vegetation_reduced`; tool README quality line includes near-LOD/vegetation state.
- **Visual deltas vs full (Metal 1920x1080 far+near through BodycamPostProcess):** high
  0.85 = 16,834 px / 0.240 / PSNR 39.32 dB; 0.75 = 17,974 / 0.277 / 37.98; 0.5 = 22,601 /
  0.408 / 34.13; near-LOD-only 1.0 = 207 / 0.026 / **59.58**; balanced 0.75+near/far-LOD =
  92,717 / 0.669 / 37.22; performance 0.5+near/far-LOD = 92,728 / 0.761 / 33.81. 64x64:
  high 536/3.274/25.14 dB, near-LOD 4/0.063/55.36, balanced 692/4.136/23.95, performance
  819/6.650/19.87. Combined near+far LOD deltas are dominated by far LOD.
- **Offscreen near-shader cost (near-only Metal pass, 40 iterations, submit+poll wall time,
  2 warmup):** full **0.904 ms/iter**, near-LOD **0.417 ms/iter**, **2.17×**; across three
  runs speedup ranged 1.38–2.21× (full 0.90–1.77 ms, near-LOD 0.42–1.05 ms) — noisy
  relative signal, not GPU timestamps or windowed frame time.
- **Vegetation reduced tier:** deterministic subset keeping every other active plant;
  test `reduced_vegetation_tier_keeps_every_other_active_plant` asserts
  `reduced == ceil(full/2)` and group-count subset on the 2-chunk test scene (1→1). Profile
  startup reports 13 seeded plants (expected 7 drawn in reduced mode), but reduced
  vegetation pixels/GPU cost were **not** measured in-window or offscreen.
- **Validation:** high/balanced visual deltas and near-shader cost validated offscreen only;
  neither tier was measured on 160 Hz (display offline); full default unchanged.

**Terrain near-upload/publication prepack (offscreen + unit/CPU only):**
- `PreparedLitWindow::try_pack` no longer rejects a near window when its optional edit
  reserve pushes past `next_power_of_two`; it budgets the real payload/GPU allocation and
  `pack()` skips reserve when it does not fit. Worker near prepack now succeeds instead of
  publish falling back to main-loop raw `upload_lit_window` packing. Test
  `terrain_prepare_packs_near_and_far_off_main_with_camera_anchor`: 2 chunks / 237 quads /
  70,340 bytes packed in the worker (`pack_cpu_ms=0.007`, 20-iteration avg), anchored at
  `camera_anchor`; the scene exercises the reserve-overflow path (old code returned `None`).
- Near quads are packed relative to `camera_anchor` in the worker (main `reanchor` no-op).
  Source changes during a pending preparation re-run the worker refresh up to 2 rounds
  (`source_change_retries_worker_before_main_derive_fallback` — policy predicate only; the
  refresh loop/main-derive fallback are code-reviewed, not exercised end-to-end); main-loop derive is only the
  counted liveness fallback (`worker_refresh_rounds`, `main_derive_fallbacks`,
  `max_main_derive_ms`).
- Near-chunk rebuild updates: `PreparedChunkUpdate` + `ChunkUpdateLayout` + resident layout
  epoch; worker thread packs quads/light; main applies bounded batches max 4 chunks /
  256 KiB per frame with all-or-nothing layout validation; stale layout falls back to the
  existing atomic full upload. Tests: `upload_batch_plan_bounds_chunks_and_bytes`,
  `prepared_chunk_update_packs_against_layout_and_rejects_stale_or_overflow`; renderer
  `try_update_lit_chunks` now uses the same prepare/apply path.
- Telemetry: `voxel_workload.terrain` (publications, near_prepacked/near_raw_fallbacks,
  near upload ms/bytes, content/publish/far upload ms, worker refreshes, main derive
  fallbacks, rebuild prepacked/batches/bytes/deferred/full fallbacks); publication logs add
  `near_prepacked=`, `near_bytes=`, `publish_ms=`; tool README renders a terrain table
  (23 tests include extraction).
- **Not measured in-window:** no round-25 near upload ms/bytes, transition latency, or
  rebuild batch measurement. Round-23 160 Hz reference: near upload median 0.409 ms
  (0.329–0.459), far upload 0.252 ms, transition latency 174.75 cold / 75.50 warm ms,
  startup far build 254.98 ms, `rebuild_poll` max 0.36 ms, `terrain_window` stage max
  5.979 ms (baseline pair02 outlier) / 0.682–0.728 ms far-lod. The prepack fix's effect on
  the 9-chunk/2027-quad startup near upload in-window is unmeasured; unit path/counters only.

## Round-27 far photoreal coarse block light + bounded sun shadow (offscreen only)

**Display/evidence state:** M27P6 160 Hz offline all round; no windowed runs; no round-27
160 Hz intervals or in-window upload timings. Base `f801f312`; release binary `a994fd58…`
(19:15:55, external WIP included, not used for windowed runs); evidence
`far-photoreal-blocklight/` (`README.md`, `results.json`, `metal-far-light.txt`,
`runtime-release-build.txt`, `app-far-light.txt`).

- **Model:** `FarLodMacro.quad_light` carries per-quad coarse `(sky, block, sun)`; renderer
  packs a valid flag into a per-quad `macro_light` vertex word (`FarGpuQuad` 32→36 B);
  `macro_light=0` keeps exact pre-round-27 shader formulas. Sky/block transport samples
  derived chunk `LightVolume` nibbles at the adjacent air cell when the source chunk has
  light (app passes startup scene chunks, terrain existing/background meshes and
  edit-refresh derived chunks via `*_layered_lit` APIs), else coarse column-top sky
  openness (overhang 0.22) + precomputed emissive-block splat grid (radius 2 macro cells).
  Sun = deterministic 16-step coarse macro horizon/occupancy march along near sun direction
  `[0.4214,0.8228,0.3813]` (2-block LOD1 / 4-block LOD2 steps, 32/64-block reach); no
  per-voxel rays. Shader uses near formulas (`sky_exposure=clamp(light.x,0.05,1)`,
  `sun_visibility=smoothstep(0.34,0.86,sky_exposure)*raw_ao*light.z`,
  `block_light=pow(light.y,1.45)*vec3(3.35,2.15,1.08)`); palette/puddles/clearcoat/
  reflection/flashlight/fog unchanged; cache/cutout/volume behavior preserved; light is in
  `FarLodWindow::fingerprint` and `FarLodMetrics`.
- **Visual old-vs-new (Metal offscreen far+near, representative coarse word sky 0.35 /
  block 0.71 / sun 0):** 64×64 = 1,224 diff pixels / mean abs HDR delta 0.06016 / PSNR
  **23.62 dB**; 1920×1080 = 382,554 px / 0.03695 / **25.76 dB**. Empty light slice and old
  `try_pack` reproduce old rendered bytes exactly at both resolutions (asserted).
- **Runtime distribution (release flat_scene):** 46 macros / 82,785 quads; all light-sampled;
  `sun_occluded=29,801` (36.0%), `sky_open=58,377` (70.5%), `block_lit=0` (no emissive
  blocks in flat scene); transport changes fingerprint. Synthetic-lamp unit test:
  block >200/255 at distance 1; pillar on sun ray → sun 0, removed → 255.
- **Timings/bytes:** release far build 177.80 ms lit vs 173.98 ms plain (**+3.82 ms, +2.2%**)
  for 46 macros/82,785 quads; debug app test (9 macros/3,498 quads) build 466.67 ms (debug),
  pack 0.121 ms/avg, upload 125,928 B; `FarGpuQuad` +4 B/quad → startup profile 20,446
  quads 736,056 B (+81,784 B / +12.5% vs 32-B 654,272 B), flat-scene 82,785 quads 2,980,260
  B (+331,140 B). Offscreen far-only GPU cost (1920×1080, 1 quad, 40 iters, median of 3
  alternating rounds): 0.860 → 0.873 ms/iter (**+0.013 ms, +1.5%**; noisy wall clock, not
  windowed/GPU timestamp).
- **Residuals:** no 160 Hz windowed evidence; visual old-vs-new uses a representative
  sample (runtime distribution measured separately); warm block-light pixels unit-tested
  only; sun shadow coarse 16-step occupancy (no sub-cell/soft shadow, no bent-normal/
  trilinear light field, no puddle-wall ray-march); in-window upload/GPU timing and
  large-scene GPU cost unmeasured.

## Verification / artifacts

- `python3 -m unittest tools/test_qualify_window_stress.py` → **23 tests OK**: interval
  reconstruction, nearest-rank percentiles, strict/refresh budgets, skipped attempts,
  transitions validation, arm aggregation, A/B comparisons, README rendering (multiple
  arm comparisons/app hashes/provenance/quality lines), `prepare_output_dir` keep/`--clean`,
  parser defaults, far-edit scenario/counter validation, bodycam arms requiring far-edit,
  present-mode recording/fallback/non-vsync notes, window-monitor display recording,
  `--window-monitor` refresh/name fallback rejection, mixed-display summary rejection and
  MIXED README warning, `far_refresh.prepacked` extraction, far-edit-race cancelled counts,
  scaled photoreal arms, near-LOD/vegetation quality lines, and terrain telemetry
  extraction/README table. (Round 27 changed no tool code; the 23 tests re-ran OK.)
- Archived artifacts: `docs/engine-status-2026-12-12/window-stress/{feature,optimization,far-edit,bodycam,terrain-160fifo,terrain-160immediate,far-edit-160fifo,far-edit-160immediate,bodycam-lod-ab,bodycam-culling-off,far-edit-race,final-binary-confirmation,bodycam-quality,bodycam-quality-tiers,far-photoreal-blocklight}/`
  (`summary.json`, `README.md`, `runs/pairNN-arm/{frames.csv,frames.json,frames.gpu.csv,stdout.log}`;
  `optimization/ab_comparison.json` = `summary["compare"]`; `bodycam-culling-off/compare.json`
  is the `--compare-before/--compare-after` ON-vs-OFF summary diff). Provenance metadata is
  in each `summary.json` (`output`, `archived_from`, `provenance`, display, binary hashes)
  and repeated in the READMEs. Round-23 evidence used binary `570d1113…` (built 12:48:43
  from `e242cb92` + round-23 changes as of 12:48); final rebuild `c30b10cb…` (13:11:31)
  also includes later physics/gameplay edits and app helper/clippy changes (editor edits do
  not link into `voxy_app`); the confirmation pair in `final-binary-confirmation/` ran on
  `c30b10cb…` at 160 Hz. Round-24 `bodycam-quality/` used binary `3e3882ce…` and baseline
  `217d43ea`; only 3 runs are valid 160 Hz evidence and 9 are excluded under
  `bodycam-quality/rejected-120hz-fallback/` (with `excluded-runs.json` and the original
  contaminated summary/README); the attempted compare-mode stall runs are not archived.
  **Archived size (exact bytes):** seven main round-23 dirs = 25,435,854 bytes (24.26 MiB /
  25.44 MB); final-binary confirmation = 1,519,451 bytes (1.45 MiB / 1.52 MB);
  `bodycam-quality/` = **4,749,690 bytes (4.53 MiB / 4.75 MB)**, of which valid `runs/` =
  1,249,939 bytes (12 files) and `rejected-120hz-fallback/` = 3,396,977 bytes (40 files,
  9 runs + audit metadata); `bodycam-quality-tiers/` = 21,796 bytes (0.02 MiB / 0.02 MB,
  4 files); `far-photoreal-blocklight/` = **19,178 bytes (0.02 MiB / 0.02 MB)**, 5
  offscreen-evidence files; whole `window-stress/` (all 15 dirs, 391 files) =
  **39,747,749 bytes (37.91 MiB / 39.75 MB)**. Use these exact byte counts; block-rounded
  `du` output also includes the four older 120 Hz evidence dirs.
- Rust gates for the current tree (task-172): `voxy_app` **68** tests (3 ignored; prepack
  test now also measures far coarse-light build/pack), `voxy_shell` **33**, world **39**,
  runtime **63** (+3 light encode/emissive+shadow/transport-build tests), render **418**
  (76 ignored; Metal bodycam test adds round-27 old-vs-new far-light capture, legacy-exact
  assertion and far offscreen GPU cost; plus packed near-update and quality/scale tests),
  `tools/test_qualify_window_stress.py` **23** OK; `git diff --check` clean; `cargo fmt
  --all -- --check` and workspace clippy/depgraph are **blocked by concurrent external
  WIP** at the final snapshot: `voxy_audio/src/checkpoint.rs`, `voxy_scene`/`voxy_model`
  clippy/build errors, `voxy_editor`/`voxy_model`/`voxy_web` rustfmt diffs, and depgraph
  over-ceiling external files (`voxy_audio/src/lib.rs` 1550, `voxy_editor/src/app/viewport.rs`
  1600, `voxy_gameplay/src/audio_scene.rs` 1700); round-27 clippy findings in our files were
  fixed and `cargo clippy --no-deps -p voxy_runtime -p voxy_render -p voxy_shell -p
  voxy_app --lib --tests -- -D warnings` is clean; round-27 files are rustfmt-clean (no
  round-27 file listed by depgraph; `far_lod/macro_light.rs` is new and small,
  `far_lod.rs` stays within its recorded ceiling). Earlier task-153/159 notes about
  terrain field order/editor/physics/audio were historical or external.

## Exact residual gaps

- **Strict 8.33 ms is not met in any tested configuration**: at 120 Hz FIFO the refresh
  quantum is 8.3333 ms (~50% of intervals exceed it); at 160 Hz FIFO (secondary M27P6)
  p99 is 8.80–11.81 ms (p50 ~6.4 ms) because frame cost/jitter and far-refresh/publication
  stalls miss periods; immediate/uncapped gives p95 ~12.2 / p99 ~12.9–14.7 ms and is worse.
  A legitimate strict gate needs frame cost < one display period, low jitter and no
  far-upload/publication stalls; display scanout is still not measured.
- **Remaining tail after optimization** is render/acquire/compositor (p99 8.70 ms median,
  median max 10.82 ms, one 16.65 ms frame across 5 runs; 1 total >12/>15 ms, 0 >20/>30 ms),
  plus host contention from other agents building concurrently. Far/terrain main-loop
  preparation is ≤0.8 ms.
- **Bodycam/photoreal 1080p: 0.5 render scale is the chosen tier, but strict 8.33 ms is
  not proven.** Valid 160 Hz evidence is only **one run per arm** (pair01; 3 of 12 planned
  runs; the other 9 ran on the 120 Hz main/default display and are excluded): 0.5 gave GPU
  p50/p95/p99 5.22/8.28/10.54 ms and frame p50/p95/p99/max 6.30/14.66/14.90/16.67 ms
  (346 >12 ms, 0 >20, 134.4 FPS); full GPU 7.06/11.60/13.23, frame 8.34/15.52/21.34/22.47
  (109.9 FPS); 0.75 GPU 5.84/10.65/12.94, frame 6.93/14.33/14.83/17.77 (127.0 FPS). The
  single-run 0.5 GPU p95 is just under 8.33, but frame p95/p99/max remain well above it;
  no repeated 160 Hz confirmation, host load ~9–11, scanout unmeasured. Visual tradeoff
  at 0.5: 22,601 diff pixels / mean delta 0.408/255 / PSNR 34.13 dB (0.75: 17,974 / 0.277 /
  37.98 dB). Full quality remains GPU/frame-bound; far-detail LOD alone adds no p95 gain;
  culling is already active/pixel-exact.
- **Upload/publication stall removal verified only for edit refresh + loose before/after
  CPU stats:** across all 12 runs far_refresh foreground stage max was 0.151–0.307 ms
  (median 0.172), with valid 160 Hz runs at 0.194/0.182/0.162 ms (median 0.183); edit-refresh
  upload_ms was 0.070–0.245 ms (median 0.105, 107 samples; valid subset 0.070–0.138, median
  0.110, 27 samples); valid runs had prepacked=10/uploads=9. Loose before/after (not
  alternating): round-23 160 Hz unpacked bodycam arm stage max 0.307–0.509 ms (median
  0.366, and up to ~8 ms spikes in its fast arms). Residual foreground cost is
  `queue.write_buffer`/state swap and any GPU/driver/host stall. Terrain publication
  prepack is implemented and unit-tested (`far_prepack_stages_worker_quads_and_fingerprint`)
  but was **not** measured in a 160 Hz terrain run; baseline/layered near-upload transition
  spikes are unchanged.
- **Display/measurement limitations and evidence correction (round 24):** the planned
  M27P6 160 Hz quality run was contaminated: only 3 of 12 runs landed on M27P6 160 Hz
  (`pair01-bodycam[-75|-50]`); `pair01-bodycam-balanced` and all pair02/pair03 runs landed
  on the 120 Hz main/default `Monitor #41055` (one at 3840x2160). Those 9 runs were
  excluded to `rejected-120hz-fallback/`; all 3-pair/quiet-pair/median claims were
  withdrawn. M27P6 was reachable only for the first three runs; exact offline instant
  unknown, found offline by ~14:36, still offline (built-in 120 Hz + LG 60 Hz only), so no
  rerun was possible. The tool did not reject fallback then; it now rejects requested
  monitor mismatches (refresh/name) and mixed-display summaries. The planned alternating
  160 Hz far-edit/terrain stall A/B also fell back to main/LG and was discarded (not
  archived). No alternating 160 Hz stall or terrain publication measurement exists; host
  load ~9–11 during pair01; scanout is not measured.
- **Culling audit**: near/far chunk frustum culling and vegetation instance + shadow
  receiver-band culling are active in bodycam (pixel/shadow equivalence proven by
  `clipped_vegetation_matches_full_draw_pixels`). Remaining unculled draws in the profile
  app are the combined skinned actor+animals mesh (small; camera sits at actor), the
  full-screen shadow-receiver and post passes (cannot be culled), and the unused indirect
  mesh; decals/overlays/separate water/medium passes are absent. Distance/fog and Hi-Z
  occlusion culling would change visible pixels and are not safe; the first-person body
  cannot be dropped (visible when looking down). No safe additional culling with a
  measurable bodycam gain was identified.
- **Far-edit A/B provenance**: far-edit `far-sync`/`far-async` evidence used binary
  `e1d29a45…` built before the far photoreal shader upgrade and GPU-test edits; far-edit
  arms exercise the primary LCD far path only, so the A/B behavior is unaffected by the
  bodycam shader change (final binary `3a264b25…` used for bodycam rows). Stale-revision
  discard (`stale_discarded=253` in far-edit A/B) and coalescing (`coalesced=645`) are
  exercised by the stress scenario itself.
- **Cancellation coverage (round 23)**: now covered by dedicated unit tests
  (`far_refresh_cancellation_discards_pending_build_on_terrain_publish`,
  `far_refresh_stale_center_discards_old_build_and_rebuilds_at_new_center`) and by
  `far-edit-race` with `cancelled=2` per run. Residual: the race scenario cancels via the
  same `cancel_pending_far_refresh` call as request/publish but uses teleport-driven
  window replacements; continuous edits keep `completed/uploads=0` there, so there is no
  race run showing a post-cancel upload (covered separately by far-edit async runs).
- **Far photoreal gaps after round 27:** coarse per-quad sky/block transport + bounded
  16-step macro horizon/occupancy sun shadow are in place; still omitted: per-voxel
  trilinear/bent-normal light field, ray-marched voxel/puddle-wall sun shadow, sub-cell
  shadowing, and skin/hair/eye coats; far terrain matches near's FBM/wet/puddle/reflection/
  flashlight/dust model up to those omissions. No 160 Hz windowed round-27 evidence
  (M27P6 offline).
- GPU timestamps cover the primary resident voxel pass only (delayed samples; vegetation
  stages separate; external post-processing excluded); presented intervals end at
  application present and are not display scanout timestamps.
- `tools/qualify_window_stress.py` is windowed-only; headless CI cannot run it (documented
  in tool/READMEs), offscreen GPU coverage remains the Metal far/bodycam tests.
- **Round-25 offscreen-only evidence (M27P6 offline all round):** no windowed validation
  of `high`/`balanced` tiers, near upload/transition latency, or rebuild batching; strict
  8.33 ms status unchanged (not proven). Vegetation reduced tier is CPU-tested only (every
  other active plant; 13-seeded profile scene expected 7; no pixels/GPU cost measured).
  Near-LOD visual delta is tiny on the offscreen far+near test (207 px / PSNR 59.58 dB) while
  near-only offscreen submit+poll speedup is noisy (1.38–2.21×); combined balanced/performance
  deltas (≈92.7k px) are far-LOD-dominated. Terrain `main_derive` fallback remains as a
  counted liveness path; main-run `queue.write_buffer`/state swap and vegetation GPU prepare
  remain; rebuild worker path was not exercised by a windowed rebuild. Release binary
  `b5fdd9a5…` includes concurrent external WIP and was not used for windowed runs.
- **Round-27 offscreen-only evidence (M27P6 offline):** no 160 Hz windowed validation of
  far coarse block light/sun shadow; in-window far build/upload/GPU timings and large-scene
  GPU cost unmeasured. Visual old-vs-new uses a representative coarse word (sky 0.35,
  block 0.71, sun 0); runtime distribution measured separately (36.0% sun-occluded,
  70.5% sky-open, 0 block-lit in flat scene). Warm block-light pixels are unit-tested only
  (synthetic emissive lamp); far sun shadow is a coarse 16-step occupancy horizon march
  (no per-voxel/sub-cell/soft shadow, no bent-normal/trilinear light field, no puddle-wall
  ray-march). `FarGpuQuad` grows +4 B/quad (+12.5% upload bytes for the startup profile
  window). Offscreen GPU delta +0.013 ms on a 1-quad pass is noisy; release far build
  +3.82 ms (+2.2%) on 46 macros/82,785 quads.
- Archived evidence binaries are temp copies identified by sha256, not committed:
  round-21/22 used `aa969a92…`, `f46b4fbc…`, `e1d29a45…`, `3a264b25…`, `3d9c1a86…`;
  round-23 evidence used `570d1113…`; final rebuild `c30b10cb…` (later physics/gameplay
  edits + app helper refactor + clippy fixes; confirmation in `final-binary-confirmation/`);
  round-24 evidence binary is `3e3882ce…` (built 14:29:15 from `217d43ea` + round-24
  changes + concurrent physics state); later `target/release` builds include other
  agents' physics/gameplay edits (e.g. `6af32bc9…` at 14:49:36) and task-153 fixes
  (`VoxyApp` Default, field order, test-only assertion; no runtime behavior change).
  Round-25 offscreen evidence ran from source at base `b026451b` + working tree; release
  binary `b5fdd9a5…` (16:31:37) includes external WIP and was not used for windowed runs
  (M27P6 offline). Round-27 offscreen evidence ran from source at base `f801f312` + working
  tree; release binary `a994fd58…` (19:15:55) includes external WIP and was not used for
  windowed runs (M27P6 still offline). Exact reproduction requires the recorded source
  state or binary hashes.
