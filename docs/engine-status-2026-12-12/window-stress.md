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
- Feature run:
  `python3 tools/qualify_window_stress.py --app target/release/voxy_app --arms baseline,layered,far-lod --pairs 3 --warmup 5 --seconds 30 --output <dir>`
  - `baseline`: `--stream-terrain --terrain-layers 1` (no far)
  - `layered`: `--stream-terrain --terrain-layers 2` (no far)
  - `far-lod`: `--stream-terrain --far-lod --terrain-layers 2`
- Optimization A/B:
  `python3 tools/qualify_window_stress.py --before-app <before> --after-app <after> --compare-arm far-lod --pairs 5 --warmup 5 --seconds 30 --output <dir>`
- Tool modes: feature (`--arms`), optimization A/B (`--before-app/--after-app`), summary
  comparison (`--compare-before/--compare-after`, compares two summary files by matching
  arm names), `--clean` (drops stale `runs/` and generated root metadata before a run;
  default keeps existing artifacts and overwrites matching `pairNN-arm` directories).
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
   coalesce into one follow-up; terrain-window publication cancels stale pending refreshes;
   near-cutout-only edits never start a worker. Unit tests:
   `far_refresh_inputs_ignore_near_cutout_edits` (outside-near revision detection),
   `far_refresh_runs_off_main_thread_and_coalesces_edits` (non-blocking spawn, coalesced
   follow-up, fingerprint-skip apply).
3. **Telemetry**: `frame_profile` JSON now reports `cpu_stages` with `samples` + `max_ms`
   (`rebuild_poll`, `terrain_window`, `far_refresh`, `vegetation_sync` added in the app),
   GPU stage `max_ms`, and `voxel_workload.{near_layers, near_quads, far_lod}`; the tool
   reconstructs strict 8.33 ms / 8.3333 ms misses from CSV intervals and reports per-stage
   maxima and preparation spikes.

Other terrain/main-loop stages stayed tiny in all runs: `terrain_window` max 0.82 ms
(publish/upload/far upload), `rebuild_poll` 0.42 ms, `vegetation_sync` 0.13 ms,
`water` 1.58 ms, `pose_*` ≤3.1 ms.

## Verification / artifacts

- `python3 -m unittest tools/test_qualify_window_stress.py` → **13 tests OK**: interval
  reconstruction, nearest-rank percentiles, strict/refresh budgets, skipped attempts,
  transitions validation, arm aggregation, A/B comparisons, README rendering (including
  multiple arm comparisons/app hashes/provenance), `prepare_output_dir` keep/`--clean`
  behavior, parser default `--clean` off and removal of `--keep-runs`.
- Archived artifacts: `docs/engine-status-2026-12-12/window-stress/{feature,optimization}/`
  (`summary.json`, `README.md`, `runs/pairNN-arm/{frames.csv,frames.json,frames.gpu.csv,stdout.log}`;
  `optimization/ab_comparison.json` = `summary["compare"]`). Provenance metadata is in each
  `summary.json` (`output`, `archived_from`, `provenance`, apps/hashes) and repeated in
  the READMEs.
- Rust gates for the same tree (task-130): `voxy_app` 56 tests (3 ignored), `voxy_shell`
  32, runtime 60, render 417 (76 ignored), world 39, mesher 19, GPU far/bodycam tests,
  affected no-deps clippy clean, depgraph, fmt and diff clean.
- Task-133 (this fix) runs: tool unit tests (13), `git diff --check`, depgraph; no
  production app/runtime code changed. rustfmt on changed files is clean; full
  `cargo fmt --all -- --check` and workspace clippy at hand-off had only external
  physics-joints files (`crates/physics/tests/oriented_joints_3d.rs`,
  `crates/physics/src/oriented_joints_3d/solver.rs`).

## Exact residual gaps

- **Strict 8.33 ms cannot be met on a 120 Hz paced display**: the refresh period is
  8.3333 ms; p50 is 8.33 ms and ~50% of intervals exceed 8.33 ms from quantization/jitter.
  Reported honestly rather than weakening the gate; a >120 Hz display mode + confirmation
  of actual scanout would be required to evaluate a strict below-refresh budget.
- **Remaining tail after optimization** is render/acquire/compositor (p99 8.70 ms median,
  median max 10.82 ms, one 16.65 ms frame across 5 runs; 1 total >12/>15 ms, 0 >20/>30 ms),
  plus host contention from other agents building concurrently. Far/terrain main-loop
  preparation is ≤0.8 ms.
- **Genuine far-refresh A/B not exercised by the terrain profile**: in the default
  `--terrain-radius 1` terrain stress, edits stay inside the near cutout or are superseded
  by a window publication, so the true far-refresh path (async worker) was validated by
  unit tests rather than a stress-run spike; the ~31.5 ms spikes removed in A/B were
  false-positive far rebuilds eliminated by revision filtering. A radius-0/water-bed probe
  also produced no genuine far refresh (edits inside near column or pending window).
  Coverage note: the stale-revision discard path uses the tested `far_lod_inputs_changed`
  predicate and snapshot/revision logic from the terrain worker; the stale-center /
  cancellation branch (`cancel_pending_far_refresh` on terrain publish) is exercised by
  code paths but has no dedicated unit test.
- GPU timestamps cover the primary resident voxel pass only (delayed samples; vegetation
  stages separate; external post-processing excluded); presented intervals end at
  application present and are not display scanout timestamps.
- `tools/qualify_window_stress.py` is windowed-only; headless CI cannot run it (documented
  in tool/READMEs), offscreen GPU coverage remains the Metal far/bodycam tests.
- Archived evidence binaries are temp copies identified by sha256, not committed; current
  `target/release/voxy_app` hash changed after a later rebuild due to workspace dependency
  updates, so exact reproduction requires the recorded source state/dependency state or
  the recorded hashes (source-level optimization and production app source are unchanged).
