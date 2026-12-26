# Windowed 1920x1080 frame-budget stress (far LOD + layered near)

- Generated: 2026-12-16 11:08:43 (local)
- Host: macOS-27.3-arm64-arm-64bit-Mach-O (arm64)
- App: `/private/tmp/voxy_app_faredit` sha256 `e1d29a45f8019c642f6cd884c56cecd95310bff32da78936cf85c11df801be9a`
- Display refresh assumption: 120 Hz (period 8.3333 ms); strict target 8.33 ms
- Mode: windowed 1920x1080 profile (`--profile-scenario far-edit`, physical window; not offscreen).
- Runs: 10 (5 alternating A/B pairs)
- Provenance: Archived from an A/B far-edit tool run with --output /private/tmp/ws_faredit (--profile-scenario far-edit --arms far-sync,far-async --pairs 5 --warmup 5 --seconds 20, 1920x1080 windowed FIFO/vsync on the built-in 120 Hz display); runs/ files are byte-identical copies and summary output was normalized to this durable path. run_details[].app keeps the run-time temp binary path.
- Provenance: Scenario: deterministic 11-tick (odd) bursts every 120 ticks; each edit tick commits four stone/air toggles at fixed local (16,12,16) positions in the four corner halo chunks at distance terrain_radius+1 (chunk (x,z)=(+-2,+-2) at radius 1), one chunk outside the near cutout in both X and Z; no near resident chunk is invalidated and terrain_transitions=0. 142 edit commits per 25 s run (4 block writes each).
- Provenance: Binaries (temp copies, not committed; sha256 recorded): far-edit A/B used /private/tmp/voxy_app_faredit sha256 e1d29a45f8019c642f6cd884c56cecd95310bff32da78936cf85c11df801be9a, built from base e08736d8 + round-22 far-edit scenario, sync toggle and counters. The far_photoreal.wgsl fidelity upgrade and GPU test changes came later; far-edit arms run the primary LCD pass only, so they do not exercise the photoreal shader. After evidence runs, app_tick far-edit code was moved verbatim to crates/voxy_app/src/app_tick/far_edit.rs to meet the 1500-line production budget (no behavior change) and one frame_profile test assertion was reworded for clippy; the final round-22 rebuild is sha256 3d9c1a86145a36743446993d14c4fe9167df0b5832611bdaa0799f77088adfc3 (target/release/voxy_app, /private/tmp/voxy_app_final2). A 1-pair smoke on that final binary reproduced the A/B (far-sync p99 51.6 ms / max 61.5 ms; far-async p99 8.73 ms / max 8.87 ms, 109 edits, 49 started, 39 stale, 99 coalesced).
- Provenance: far-sync forces synchronous main-loop far rebuilds via --far-refresh-sync; far-async uses the coalesced PendingFarRefresh worker. far_frame metrics: far_refresh CPU stage is foreground poll/start/upload time for async and full build time for sync; counters come from voxel_workload.far_refresh.
- Provenance: Host was shared with concurrent agents' builds; far-sync p99 is dominated by the synchronous far rebuilds (~52 ms), far-async stays at display cadence (p99 8.59 ms, max 10.53 ms, 0 intervals >12 ms).

## Strict 8.33 ms target status

The strict 8.33 ms target requires every presented interval to be below the 120 Hz refresh period (8.3333 ms). On a 120 Hz paced window the refresh quantum itself is 8.333 ms, so intervals cluster around 8.33 ms and any compositor/timer jitter exceeds 8.33 ms; strict pass is expected to fail unless the display runs faster than 120 Hz. Measured separately: median-cadence health (p50 ~8.33), p99/max and long-stall counts (>10/12/15/20/30 ms).

| arm | strict pass | refresh budget pass | p50 ms | p95 ms | p99 ms | median max ms | worst max ms | >8.3333 ms | >8.33 ms | >10 ms | >12 ms | >15 ms | >20 ms | >30 ms | FPS |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| far-sync | FAIL | FAIL | 8.337 | 8.605 | 51.977 | 57.146 | 58.260 | 1112 | 1135 | 55 | 53 | 50 | 50 | 50 | 107.55 |
| far-async | FAIL | FAIL | 8.334 | 8.460 | 8.588 | 10.415 | 10.534 | 1211 | 1245 | 4 | 0 | 0 | 0 | 0 | 120.00 |

## A/B comparison: far-sync vs far-async (medians across runs)

- A: `far-sync`
- B: `far-async`

| metric | A | B | delta | change % |
|---|---:|---:|---:|---:|
| p50_ms | 8.337 | 8.334 | -0.003 | -0.03% |
| p95_ms | 8.605 | 8.460 | -0.146 | -1.69% |
| p99_ms | 51.977 | 8.588 | -43.389 | -83.48% |
| max_ms | 57.146 | 10.415 | -46.731 | -81.78% |
| mean_presented_fps | 107.550 | 120.001 | +12.451 | +11.58% |
| misses_over_refresh | 1112.000 | 1211.000 | +99.000 | +8.90% |
| misses_over_strict | 1135.000 | 1245.000 | +110.000 | +9.69% |
| over_10ms | 55.000 | 4.000 | -51.000 | -92.73% |
| over_12ms | 53.000 | 0.000 | -53.000 | -100.00% |
| over_15ms | 50.000 | 0.000 | -50.000 | -100.00% |
| over_20ms | 50.000 | 0.000 | -50.000 | -100.00% |
| over_30ms | 50.000 | 0.000 | -50.000 | -100.00% |
| far_refresh_stage_max_ms | 57.585 | 1.232 | -56.353 | -97.86% |
| far_refresh_edits_total | 710.000 | 710.000 | +0.000 | +0.00% |
| far_refresh_started_total | 316.000 | 318.000 | +2.000 | +0.63% |
| far_refresh_completed_total | 316.000 | 65.000 | -251.000 | -79.43% |
| far_refresh_uploads_total | 304.000 | 60.000 | -244.000 | -80.26% |
| far_refresh_stale_total | 0.000 | 253.000 | +253.000 | n/a |
| far_refresh_cancelled_total | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_coalesced_total | 0.000 | 645.000 | +645.000 | n/a |

## Near / far workload

- **far-sync**: near_layers=2, near_quads=2000, resident_chunks=18, terrain_transitions=0
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20446, masked_cells=27822, source_generated=181, cache_hits=21, cache_misses=24
- **far-async**: near_layers=2, near_quads=2000, resident_chunks=18, terrain_transitions=0
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20446, masked_cells=27822, source_generated=181, cache_hits=21, cache_misses=24

## Far edit-refresh workload (genuine far-affecting edits)

Per-arm totals across runs; `far_refresh` CPU stage is the foreground time spent polling/starting/uploading (async) or building (sync).

| arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | far_refresh stage max ms |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| far-sync | yes | 710 | 316 | 316 | 304 | 0 | 0 | 0 | 57.585 |
| far-async | no | 710 | 318 | 65 | 60 | 253 | 0 | 645 | 1.232 |

| run | arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | far_refresh max ms | foreground max ms | >12 ms | >20 ms |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| pair01-far-sync | far-sync | yes | 142 | 64 | 64 | 64 | 0 | 0 | 0 | 57.585 | 58.260 | 55 | 50 |
| pair01-far-async | far-async | no | 142 | 63 | 13 | 12 | 50 | 0 | 129 | 1.232 | 10.415 | 0 | 0 |
| pair02-far-async | far-async | no | 142 | 63 | 13 | 12 | 50 | 0 | 129 | 0.348 | 10.403 | 0 | 0 |
| pair02-far-sync | far-sync | yes | 142 | 62 | 62 | 60 | 0 | 0 | 0 | 56.663 | 57.146 | 53 | 49 |
| pair03-far-sync | far-sync | yes | 142 | 63 | 63 | 62 | 0 | 0 | 0 | 52.391 | 53.029 | 52 | 50 |
| pair03-far-async | far-async | no | 142 | 65 | 13 | 12 | 52 | 0 | 129 | 0.426 | 10.241 | 0 | 0 |
| pair04-far-async | far-async | no | 142 | 62 | 13 | 12 | 49 | 0 | 129 | 0.419 | 10.493 | 0 | 0 |
| pair04-far-sync | far-sync | yes | 142 | 64 | 64 | 62 | 0 | 0 | 0 | 53.698 | 54.217 | 54 | 50 |
| pair05-far-sync | far-sync | yes | 142 | 63 | 63 | 56 | 0 | 0 | 0 | 57.032 | 57.928 | 51 | 49 |
| pair05-far-async | far-async | no | 142 | 65 | 13 | 12 | 52 | 0 | 129 | 0.331 | 10.534 | 0 | 0 |

## CPU preparation stages (median per-run p99 / max across runs)

### far-sync

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0482 | 0.1377 | 0.1992 | 2152 |
| far_refresh | 0.0003 | 51.3513 | 57.5847 | 2152 |
| pose_admission | 0.0417 | 0.1036 | 0.1802 | 1101 |
| pose_caller_cpu | 0.0441 | 0.1053 | 0.1676 | 1101 |
| pose_family_certificate | 0.0417 | 0.1036 | 0.1802 | 1101 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 1101 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 1101 |
| pose_publication | 0.0660 | 0.1760 | 2.1875 | 2152 |
| pose_queue_writes | 0.0319 | 0.0760 | 2.1423 | 1101 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 1101 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 1101 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 1101 |
| rebuild_poll | 0.0008 | 0.0013 | 0.0070 | 2152 |
| terrain_window | 0.0003 | 0.0005 | 0.0057 | 2152 |
| vegetation_sync | 0.0020 | 0.0039 | 0.0165 | 2152 |
| water | 0.0001 | 0.0004 | 0.0008 | 2152 |

Top preparation spikes (ms, CSV frame): f325=57.59, f1840=57.04, f973=57.03, f111=56.98, f754=56.67, f540=56.02

### far-async

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0000 | 0.0883 | 0.2586 | 2401 |
| far_refresh | 0.0004 | 0.0429 | 1.2316 | 2401 |
| pose_admission | 0.0412 | 0.0993 | 0.1522 | 1200 |
| pose_caller_cpu | 0.0437 | 0.1030 | 0.1290 | 1200 |
| pose_family_certificate | 0.0412 | 0.0993 | 0.1522 | 1200 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 1200 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 1200 |
| pose_publication | 0.0082 | 0.1689 | 1.8733 | 2401 |
| pose_queue_writes | 0.0325 | 0.0706 | 1.8232 | 1200 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 1200 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 1200 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 1200 |
| rebuild_poll | 0.0008 | 0.0013 | 0.0085 | 2401 |
| terrain_window | 0.0002 | 0.0005 | 0.0025 | 2401 |
| vegetation_sync | 0.0020 | 0.0037 | 0.0297 | 2401 |
| water | 0.0000 | 0.0004 | 0.0344 | 2401 |

Top preparation spikes (ms, CSV frame): f626=1.24, f1825=0.43, f1346=0.42, f1106=0.38, f2066=0.36, f1345=0.35

## Per-run results

| run | arm | frames | skipped | p50 | p95 | p99 | max | >8.3333 | >8.33 | >12 | >20 | FPS | transitions | near/far chunks |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| pair01-far-sync | far-sync | 2145 | 0 | 8.339 | 8.849 | 52.127 | 58.260 | 1112 | 1142 | 55 | 50 | 107.25 | 0 | 18/45 |
| pair01-far-async | far-async | 2400 | 0 | 8.334 | 8.483 | 8.695 | 10.415 | 1203 | 1236 | 0 | 0 | 120.00 | 0 | 18/45 |
| pair02-far-async | far-async | 2400 | 0 | 8.336 | 8.460 | 8.539 | 10.403 | 1227 | 1266 | 0 | 0 | 120.00 | 0 | 18/45 |
| pair02-far-sync | far-sync | 2154 | 0 | 8.337 | 8.605 | 51.977 | 57.146 | 1120 | 1141 | 53 | 49 | 107.70 | 0 | 18/45 |
| pair03-far-sync | far-sync | 2151 | 0 | 8.335 | 8.491 | 51.515 | 53.029 | 1093 | 1129 | 52 | 50 | 107.55 | 0 | 18/45 |
| pair03-far-async | far-async | 2400 | 0 | 8.335 | 8.435 | 8.481 | 10.241 | 1227 | 1276 | 0 | 0 | 120.00 | 0 | 18/45 |
| pair04-far-async | far-async | 2400 | 0 | 8.334 | 8.460 | 8.588 | 10.493 | 1211 | 1245 | 0 | 0 | 120.00 | 0 | 18/45 |
| pair04-far-sync | far-sync | 2146 | 0 | 8.334 | 8.458 | 51.892 | 54.217 | 1085 | 1122 | 54 | 50 | 107.30 | 0 | 18/45 |
| pair05-far-sync | far-sync | 2158 | 0 | 8.338 | 8.756 | 52.291 | 57.928 | 1113 | 1135 | 51 | 49 | 107.90 | 0 | 18/45 |
| pair05-far-async | far-async | 2400 | 0 | 8.333 | 8.686 | 8.801 | 10.534 | 1195 | 1231 | 0 | 0 | 120.00 | 0 | 18/45 |

## GPU (delayed Metal timestamps; primary resident voxel pass)

- **far-sync**: p50=1.835 ms, p95=4.691 ms, p99=5.687 ms, max=6.772 ms
- **far-async**: p50=1.834 ms, p95=4.696 ms, p99=5.693 ms, max=6.899 ms

## Notes / limitations

- Windowed run requires a real desktop window and physical GPU; headless CI cannot run this tool. Use `cargo test --locked -p voxy_render --lib metal_offscreen_...` for offscreen far/bodycam GPU checks.
- Presented intervals end at application present, include intervening skipped attempts, and are paced by the 120 Hz display/compositor; they are not display scanout timestamps and include compositor jitter.
- `render_cpu_ms` includes submission/presentation/acquire wait (median ~refresh period); it is not GPU execution time.
- GPU timestamps are delayed samples of the primary resident voxel pass only; vegetation stages are separate.
- Far edit refreshes run on a coalesced background worker; the main loop only polls and uploads the finished layer. Only edited chunks outside the near cutout columns trigger a refresh; near-cutout-only and neighbor-only invalidations are filtered to avoid a rebuild.
- `far-edit` scenario: an 11-tick (odd) burst every 120 ticks toggles stone/air at fixed positions in the four corner halo chunks at distance `terrain_radius + 1` (one chunk outside the near cutout in both X and Z), committing four far-affecting block edits per edit tick without invalidating near resident chunks.
- `far-sync` arm forces synchronous main-loop far rebuilds (`--far-refresh-sync`) as the A/B baseline; `far-async` uses the coalesced `PendingFarRefresh` worker.
- In far-edit arms `far-sync` produces fewer presented intervals because every edit burst stalls frames; compare p99/max and long-stall counts/FPS rather than raw >8.33 ms miss totals alone.

