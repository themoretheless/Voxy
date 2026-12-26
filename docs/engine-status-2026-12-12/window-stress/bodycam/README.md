# Windowed 1920x1080 frame-budget stress (far LOD + layered near)

- Generated: 2026-12-16 11:15:59 (local)
- Host: macOS-27.3-arm64-arm-64bit-Mach-O (arm64)
- App: `/private/tmp/voxy_app_final` sha256 `3a264b25ee48424e94645c32d382bd5baf5b80e308e887a28ae0bf83d8166b5c`
- Display refresh assumption: 120 Hz (period 8.3333 ms); strict target 8.33 ms
- Mode: windowed 1920x1080 profile (`--profile-scenario far-edit`, physical window; not offscreen).
- Runs: 6 (3 alternating A/B pairs)
- Provenance: Archived from a tool run with --output /private/tmp/ws_bodycam (--profile-scenario far-edit --arms far-async,bodycam --pairs 3 --warmup 5 --seconds 20, 1920x1080 windowed FIFO/vsync on the built-in 120 Hz display); runs/ files are byte-identical copies and summary output was normalized to this durable path. run_details[].app keeps the run-time temp binary path.
- Provenance: Binary: /private/tmp/voxy_app_final sha256 3a264b25ee48424e94645c32d382bd5baf5b80e308e887a28ae0bf83d8166b5c (temp copy, not committed), built from base e08736d8 + round-22 far-edit scenario/sync toggle/counters + upgraded far_photoreal.wgsl (FBM palette/relief, wet clearcoat, puddles/ripples, sky reflection, flashlight/dust) + wet/dry Metal GPU test. After these runs, app_tick far-edit code was moved verbatim to crates/voxy_app/src/app_tick/far_edit.rs for the 1500-line production budget and one frame_profile test assertion was reworded for clippy (no behavior change; render/bodycam sources unchanged); final round-22 rebuild is sha256 3d9c1a86145a36743446993d14c4fe9167df0b5832611bdaa0799f77088adfc3. The final-binary far-edit smoke reproduced the same A/B behavior.
- Provenance: Scenario: far-edit (11-tick odd bursts every 120 ticks, four corner halo chunks at distance terrain_radius+1, 142 far-affecting edit commits per 25 s run; terrain_transitions=0). bodycam arm adds --bodycam (photoreal HDR pass with far photoreal shader + CMOS/ISP post) while far-async is the primary LCD pass baseline on the same edit stress. A bodycam run with --profile-scenario terrain was probed first but observed 0 window transitions (profile walking uses the primary camera basis; the bodycam camera does not drive the terrain transition path), so the deterministic far-edit scenario is used for the windowed bodycam stress.
- Provenance: GPU note: in bodycam mode the profile GPU timestamp samples come from the HDR photoreal scene pass timestamp slot (far+near scene before CMOS/ISP post); the profile generic gpu_scope string still reads 'primary resident voxel pass only'. Bodycam GPU p50 ~7.0 ms, p95 ~13.1 ms, p99 ~15 ms: the photoreal pass is GPU-bound at 1080p, so ~182 intervals/run take two refresh periods (p95/p99 ~16.6/16.7 ms, mixed mean 112 FPS) while CPU/far prep is tiny and far refresh stays coalesced in the background.

## Strict 8.33 ms target status

The strict 8.33 ms target requires every presented interval to be below the 120 Hz refresh period (8.3333 ms). On a 120 Hz paced window the refresh quantum itself is 8.333 ms, so intervals cluster around 8.33 ms and any compositor/timer jitter exceeds 8.33 ms; strict pass is expected to fail unless the display runs faster than 120 Hz. Measured separately: median-cadence health (p50 ~8.33), p99/max and long-stall counts (>10/12/15/20/30 ms).

| arm | strict pass | refresh budget pass | p50 ms | p95 ms | p99 ms | median max ms | worst max ms | >8.3333 ms | >8.33 ms | >10 ms | >12 ms | >15 ms | >20 ms | >30 ms | FPS |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| far-async | FAIL | FAIL | 8.334 | 8.603 | 8.783 | 10.533 | 13.599 | 1211 | 1249 | 5 | 0 | 0 | 0 | 0 | 120.00 |
| bodycam | FAIL | FAIL | 8.342 | 16.614 | 16.733 | 25.061 | 25.104 | 1213 | 1251 | 182 | 182 | 182 | 1 | 0 | 111.95 |

## A/B comparison: far-async vs bodycam (medians across runs)

- A: `far-async`
- B: `bodycam`

| metric | A | B | delta | change % |
|---|---:|---:|---:|---:|
| p50_ms | 8.334 | 8.342 | +0.007 | +0.09% |
| p95_ms | 8.603 | 16.614 | +8.012 | +93.13% |
| p99_ms | 8.783 | 16.733 | +7.950 | +90.52% |
| max_ms | 10.533 | 25.061 | +14.528 | +137.94% |
| mean_presented_fps | 120.000 | 111.951 | -8.048 | -6.71% |
| misses_over_refresh | 1211.000 | 1213.000 | +2.000 | +0.17% |
| misses_over_strict | 1249.000 | 1251.000 | +2.000 | +0.16% |
| over_10ms | 5.000 | 182.000 | +177.000 | +3540.00% |
| over_12ms | 0.000 | 182.000 | +182.000 | n/a |
| over_15ms | 0.000 | 182.000 | +182.000 | n/a |
| over_20ms | 0.000 | 1.000 | +1.000 | n/a |
| over_30ms | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_stage_max_ms | 4.865 | 0.389 | -4.476 | -92.00% |
| far_refresh_edits_total | 426.000 | 426.000 | +0.000 | +0.00% |
| far_refresh_started_total | 192.000 | 190.000 | -2.000 | -1.04% |
| far_refresh_completed_total | 39.000 | 39.000 | +0.000 | +0.00% |
| far_refresh_uploads_total | 36.000 | 36.000 | +0.000 | +0.00% |
| far_refresh_stale_total | 153.000 | 151.000 | -2.000 | -1.31% |
| far_refresh_cancelled_total | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_coalesced_total | 387.000 | 386.000 | -1.000 | -0.26% |

## Near / far workload

- **far-async**: near_layers=2, near_quads=2000, resident_chunks=18, terrain_transitions=0
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20446, masked_cells=27822, source_generated=181, cache_hits=21, cache_misses=24
- **bodycam**: near_layers=2, near_quads=2000, resident_chunks=18, terrain_transitions=0
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20446, masked_cells=27822, source_generated=181, cache_hits=21, cache_misses=24

## Far edit-refresh workload (genuine far-affecting edits)

Per-arm totals across runs; `far_refresh` CPU stage is the foreground time spent polling/starting/uploading (async) or building (sync).

| arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | far_refresh stage max ms |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| far-async | no | 426 | 192 | 39 | 36 | 153 | 0 | 387 | 4.865 |
| bodycam | no | 426 | 190 | 39 | 36 | 151 | 0 | 386 | 0.389 |

| run | arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | far_refresh max ms | foreground max ms | >12 ms | >20 ms |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| pair01-far-async | far-async | no | 142 | 65 | 13 | 12 | 52 | 0 | 129 | 0.368 | 13.599 | 1 | 0 |
| pair01-bodycam | bodycam | no | 142 | 64 | 13 | 12 | 51 | 0 | 129 | 0.389 | 19.767 | 192 | 0 |
| pair02-bodycam | bodycam | no | 142 | 62 | 13 | 12 | 49 | 0 | 128 | 0.323 | 25.104 | 181 | 1 |
| pair02-far-async | far-async | no | 142 | 64 | 13 | 12 | 51 | 0 | 129 | 4.865 | 10.533 | 0 | 0 |
| pair03-far-async | far-async | no | 142 | 63 | 13 | 12 | 50 | 0 | 129 | 0.329 | 10.306 | 0 | 0 |
| pair03-bodycam | bodycam | no | 142 | 64 | 13 | 12 | 51 | 0 | 129 | 0.316 | 25.061 | 182 | 1 |

## CPU preparation stages (median per-run p99 / max across runs)

### far-async

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0462 | 0.0978 | 0.1434 | 2401 |
| far_refresh | 0.0004 | 0.0450 | 4.8652 | 2401 |
| pose_admission | 0.0417 | 0.1052 | 0.1818 | 1201 |
| pose_caller_cpu | 0.0445 | 0.1077 | 0.1342 | 1201 |
| pose_family_certificate | 0.0417 | 0.1052 | 0.1818 | 1201 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 1201 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 1201 |
| pose_publication | 0.0596 | 0.1859 | 0.2730 | 2401 |
| pose_queue_writes | 0.0327 | 0.0853 | 0.1456 | 1201 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 1201 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 1201 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 1201 |
| rebuild_poll | 0.0008 | 0.0013 | 0.0073 | 2401 |
| terrain_window | 0.0003 | 0.0005 | 0.0009 | 2401 |
| vegetation_sync | 0.0020 | 0.0040 | 0.0149 | 2401 |
| water | 0.0000 | 0.0004 | 0.0039 | 2401 |

Top preparation spikes (ms, CSV frame): f1106=4.87, f2065=0.37, f146=0.34, f1825=0.34, f866=0.33, f1105=0.33

### bodycam

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0492 | 0.0619 | 0.1839 | 2240 |
| far_refresh | 0.0004 | 0.0469 | 0.3891 | 2240 |
| pose_admission | 0.0418 | 0.0513 | 0.0730 | 1200 |
| pose_caller_cpu | 0.0444 | 0.0542 | 0.0757 | 1200 |
| pose_family_certificate | 0.0418 | 0.0513 | 0.0730 | 1200 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 1200 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 1200 |
| pose_publication | 0.0632 | 0.0839 | 1.9423 | 2240 |
| pose_queue_writes | 0.0212 | 0.0374 | 1.8940 | 1200 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 1200 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 1200 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 1200 |
| rebuild_poll | 0.0009 | 0.0015 | 0.0081 | 2240 |
| terrain_window | 0.0002 | 0.0006 | 0.0015 | 2240 |
| vegetation_sync | 0.0020 | 0.0031 | 0.0108 | 2240 |
| water | 0.0001 | 0.0004 | 0.0011 | 2240 |

Top preparation spikes (ms, CSV frame): f1031=0.40, f2154=0.33, f1930=0.32, f1258=0.32, f2157=0.32, f2154=0.31

## Per-run results

| run | arm | frames | skipped | p50 | p95 | p99 | max | >8.3333 | >8.33 | >12 | >20 | FPS | transitions | near/far chunks |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| pair01-far-async | far-async | 2399 | 0 | 8.335 | 8.603 | 9.802 | 13.599 | 1215 | 1249 | 1 | 0 | 119.95 | 0 | 18/45 |
| pair01-bodycam | bodycam | 2239 | 0 | 8.342 | 16.610 | 16.733 | 19.767 | 1212 | 1251 | 192 | 0 | 111.95 | 0 | 18/45 |
| pair02-bodycam | bodycam | 2240 | 0 | 8.344 | 16.614 | 16.732 | 25.104 | 1227 | 1254 | 181 | 1 | 112.00 | 0 | 18/45 |
| pair02-far-async | far-async | 2400 | 0 | 8.334 | 8.622 | 8.783 | 10.533 | 1211 | 1239 | 0 | 0 | 120.00 | 0 | 18/45 |
| pair03-far-async | far-async | 2400 | 0 | 8.334 | 8.469 | 8.723 | 10.306 | 1206 | 1263 | 0 | 0 | 120.00 | 0 | 18/45 |
| pair03-bodycam | bodycam | 2239 | 0 | 8.341 | 16.631 | 16.741 | 25.061 | 1213 | 1234 | 182 | 1 | 111.95 | 0 | 18/45 |

## GPU (delayed Metal timestamps; primary resident voxel pass)

- **far-async**: p50=1.834 ms, p95=4.690 ms, p99=5.688 ms, max=6.689 ms
- **bodycam**: p50=6.989 ms, p95=13.097 ms, p99=14.990 ms, max=15.958 ms

## Notes / limitations

- Windowed run requires a real desktop window and physical GPU; headless CI cannot run this tool. Use `cargo test --locked -p voxy_render --lib metal_offscreen_...` for offscreen far/bodycam GPU checks.
- Presented intervals end at application present, include intervening skipped attempts, and are paced by the 120 Hz display/compositor; they are not display scanout timestamps and include compositor jitter.
- `render_cpu_ms` includes submission/presentation/acquire wait (median ~refresh period); it is not GPU execution time.
- GPU timestamps are delayed samples of the primary resident voxel pass only; vegetation stages are separate.
- Far edit refreshes run on a coalesced background worker; the main loop only polls and uploads the finished layer. Only edited chunks outside the near cutout columns trigger a refresh; near-cutout-only and neighbor-only invalidations are filtered to avoid a rebuild.
- `far-edit` scenario: an 11-tick (odd) burst every 120 ticks toggles stone/air at fixed positions in the four corner halo chunks at distance `terrain_radius + 1` (one chunk outside the near cutout in both X and Z), committing four far-affecting block edits per edit tick without invalidating near resident chunks.
- `far-sync` arm forces synchronous main-loop far rebuilds (`--far-refresh-sync`) as the A/B baseline; `far-async` uses the coalesced `PendingFarRefresh` worker.
- Bodycam arm uses `--bodycam` (photoreal HDR pass with the far photoreal shader + CMOS/ISP post). When GPU timestamp samples are present in a bodycam run they come from the HDR photoreal scene pass timestamp slot (pre-CMOS/ISP post), while the profile's generic `gpu_scope` label still reads 'primary resident voxel pass only'; frame intervals/CPU stages remain the foreground metrics.
- In far-edit arms `far-sync` produces fewer presented intervals because every edit burst stalls frames; compare p99/max and long-stall counts/FPS rather than raw >8.33 ms miss totals alone.

