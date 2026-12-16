# Windowed 1920x1080 frame-budget stress (far LOD + layered near)

- Generated: 2026-12-16 12:53:52 (local)
- Host: macOS-27.3-arm64-arm-64bit-Mach-O (arm64)
- App: `/private/tmp/voxy_app_r23_final` sha256 `570d1113103377735644d0c09594bd56992d53ab5b0c193bc437e8489f2a956b`
- Display refresh assumption: 120 Hz (period 8.3333 ms); strict target 8.33 ms
- Mode: windowed 1920x1080 profile (`--profile-scenario terrain`, physical window; not offscreen).
- Runs: 6 (2 alternating A/B pairs)
- Presentation: requested `fifo`; effective `fifo`
- Display/window: monitor `Monitor #10100` refresh 160 Hz, window 1920x1080 at (160, -2130) (requested via `--window-monitor refresh:160`)
- Provenance: Baseline/source: round-23 baseline commit is e242cb92 (round 22, committed 12:23:30). Evidence binary /private/tmp/voxy_app_r23_final sha256 570d1113103377735644d0c09594bd56992d53ab5b0c193bc437e8489f2a956b was built at 12:48:43 from e242cb92 + round-23 working-tree changes as of 12:48 (present-mode Poll/reporting, display/window-monitor placement, far-edit-race + cancellation tests, far-photoreal fast LOD, culling audit; render/far photoreal shaders last edited 12:37, terrain_window 12:32, app_tick/far_edit 12:48:39). Temp copy, not committed.
- Provenance: Later edits and final binary: after 12:48:43, concurrent agents changed physics/gameplay (12:54-13:01) and editor/rust_game debug (13:03); the app's window/mode/display helpers were moved to app_tick/present_pacing.rs (13:02) and present_pacing.rs/graphics_options.rs clippy fixes applied (13:07). Final rebuild is /private/tmp/voxy_app_r23_final2 sha256 c30b10cbd707474227ba85efec735925356288fbee27301ebbc9c036778e7a14 (13:11:31, target/release/voxy_app). It therefore differs from the evidence binary by more than the helper refactor + clippy: it also links the later physics/gameplay edits (editor edits do not link into voxy_app). Renderer/far-LOD/bodycam shader sources and terrain_window/far_edit logic are unchanged after the evidence build; far-LOD/bodycam paths are expected equivalent, and short final-binary confirmation runs were recorded (see final-binary-confirmation/): far-edit far-sync p99 51.52/max 58.92 ms vs far-async p99 11.65/max 12.87 ms (12 s, 1 pair); bodycam GPU p50 7.10/p95 12.10/p99 13.54 ms (frame p95 14.88/p99 18.99; fast: GPU p50 7.47/p95 11.86/p99 14.61, frame p95 14.88/p99 15.83), consistent with the main evidence within run noise.
- Provenance: Display/window placement: all round-23 runs used the secondary M27P6 display (3840x2160 @ 160 Hz; winit reports `Monitor #10100`), window 1920x1080 at (160, -2130), not the built-in 120 Hz main display. `--window-monitor refresh:160` creates the window hidden, probes winit positions until `current_monitor()` reports 160 Hz, resizes to 1920x1080 and only then shows it; each report records `display` and logs the move. Caveats: (a) a hidden window is briefly created on the default display before the move; (b) monitor names are generic (`Monitor #1010x`), so matching by refresh/size can pick the wrong monitor when two displays share that refresh/size; (c) the tool records the actual display in each report but does NOT fail if placement falls back to the default display — always verify `display.refresh_hz`/monitor in summary.json; all runs here report 160 Hz on `Monitor #10100`.
- Provenance: Old evidence dirs feature/optimization/far-edit/bodycam were captured earlier on the built-in 120 Hz main display (FIFO); do not compare their interval quanta directly with the 160 Hz secondary-display round-23 rows.
- Provenance: Command: --profile-scenario terrain --present-mode fifo --arms baseline,layered,far-lod --pairs 2 --warmup 5 --seconds 30 (6 runs, FIFO/vsync on 160 Hz secondary display). Strict 8.33 ms target fails at p99 (baseline 11.81, layered 9.03, far-lod 8.98 ms) even at 160 Hz; p50 6.35-6.44 ms reflects the 6.25 ms 160 Hz vsync quantum.

## Strict 8.33 ms target status

The strict 8.33 ms target requires every presented interval to be below the 120 Hz refresh period (8.3333 ms). On a 120 Hz paced window the refresh quantum itself is 8.333 ms, so intervals cluster around 8.33 ms and any compositor/timer jitter exceeds 8.33 ms; strict pass is expected to fail unless the display runs faster than 120 Hz. Measured separately: median-cadence health (p50 ~8.33), p99/max and long-stall counts (>10/12/15/20/30 ms).

**Display pacing:** the profile report recorded a 160 Hz display (not 120 Hz); FIFO intervals are paced by that refresh quantum (6.2500 ms). The strict target remains the absolute 8.33 ms budget; compare against the recorded display, not the 120 Hz assumption.

| arm | strict pass | refresh budget pass | p50 ms | p95 ms | p99 ms | median max ms | worst max ms | >8.3333 ms | >8.33 ms | >10 ms | >12 ms | >15 ms | >20 ms | >30 ms | FPS |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| baseline | FAIL | FAIL | 6.348 | 8.677 | 11.814 | 28.272 | 41.320 | 806 | 815 | 60 | 44 | 22 | 13 | 1 | 156.48 |
| layered | FAIL | FAIL | 6.388 | 8.660 | 9.032 | 14.445 | 15.472 | 813 | 820 | 14 | 6 | 0 | 0 | 0 | 158.80 |
| far-lod | FAIL | FAIL | 6.439 | 8.638 | 8.983 | 14.912 | 15.439 | 796 | 802 | 6 | 4 | 0 | 0 | 0 | 158.85 |

## A/B comparison: baseline vs layered (medians across runs)

- A: `baseline`
- B: `layered`

| metric | A | B | delta | change % |
|---|---:|---:|---:|---:|
| p50_ms | 6.348 | 6.388 | +0.039 | +0.62% |
| p95_ms | 8.677 | 8.660 | -0.017 | -0.20% |
| p99_ms | 11.814 | 9.032 | -2.782 | -23.55% |
| max_ms | 28.272 | 14.445 | -13.827 | -48.91% |
| mean_presented_fps | 156.484 | 158.805 | +2.321 | +1.48% |
| misses_over_refresh | 806.500 | 813.000 | +6.500 | +0.81% |
| misses_over_strict | 815.000 | 819.500 | +4.500 | +0.55% |
| over_10ms | 60.000 | 14.500 | -45.500 | -75.83% |
| over_12ms | 43.500 | 6.500 | -37.000 | -85.06% |
| over_15ms | 22.000 | 0.500 | -21.500 | -97.73% |
| over_20ms | 13.000 | 0.000 | -13.000 | -100.00% |
| over_30ms | 1.000 | 0.000 | -1.000 | -100.00% |
| far_refresh_stage_max_ms | 0.030 | 0.011 | -0.019 | -62.34% |
| far_refresh_edits_total | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_started_total | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_completed_total | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_uploads_total | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_stale_total | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_cancelled_total | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_coalesced_total | 0.000 | 0.000 | +0.000 | n/a |

## A/B comparison: baseline vs far-lod (medians across runs)

- A: `baseline`
- B: `far-lod`

| metric | A | B | delta | change % |
|---|---:|---:|---:|---:|
| p50_ms | 6.348 | 6.439 | +0.091 | +1.43% |
| p95_ms | 8.677 | 8.638 | -0.039 | -0.45% |
| p99_ms | 11.814 | 8.983 | -2.831 | -23.96% |
| max_ms | 28.272 | 14.912 | -13.360 | -47.25% |
| mean_presented_fps | 156.484 | 158.851 | +2.367 | +1.51% |
| misses_over_refresh | 806.500 | 795.500 | -11.000 | -1.36% |
| misses_over_strict | 815.000 | 801.500 | -13.500 | -1.66% |
| over_10ms | 60.000 | 5.500 | -54.500 | -90.83% |
| over_12ms | 43.500 | 3.500 | -40.000 | -91.95% |
| over_15ms | 22.000 | 0.500 | -21.500 | -97.73% |
| over_20ms | 13.000 | 0.000 | -13.000 | -100.00% |
| over_30ms | 1.000 | 0.000 | -1.000 | -100.00% |
| far_refresh_stage_max_ms | 0.030 | 0.223 | +0.193 | +646.44% |
| far_refresh_edits_total | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_started_total | 0.000 | 14.000 | +14.000 | n/a |
| far_refresh_completed_total | 0.000 | 12.000 | +12.000 | n/a |
| far_refresh_uploads_total | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_stale_total | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_cancelled_total | 0.000 | 2.000 | +2.000 | n/a |
| far_refresh_coalesced_total | 0.000 | 4.000 | +4.000 | n/a |

## Near / far workload

- **baseline**: near_layers=1.0, near_quads=2072.0, resident_chunks=9.0, terrain_transitions=2.0
- **layered**: near_layers=2.0, near_quads=2072.0, resident_chunks=18.0, terrain_transitions=2.0
- **far-lod**: near_layers=2.0, near_quads=2072.0, resident_chunks=18.0, terrain_transitions=2.0
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20446, masked_cells=27820, source_generated=181, cache_hits=19, cache_misses=26

## Far edit-refresh workload (genuine far-affecting edits)

Per-arm totals across runs; `far_refresh` CPU stage is the foreground time spent polling/starting/uploading (async) or building (sync).

| arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | far_refresh stage max ms |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| baseline | no | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.030 |
| layered | no | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.011 |
| far-lod | no | 0 | 14 | 12 | 0 | 0 | 2 | 4 | 0.223 |

| run | arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | far_refresh max ms | foreground max ms | >12 ms | >20 ms |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| pair01-baseline | baseline | no | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.007 | 15.225 | 2 | 0 |
| pair01-layered | layered | no | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.007 | 15.472 | 10 | 0 |
| pair01-far-lod | far-lod | no | 0 | 7 | 6 | 0 | 0 | 1 | 2 | 0.084 | 15.439 | 1 | 0 |
| pair02-far-lod | far-lod | no | 0 | 7 | 6 | 0 | 0 | 1 | 2 | 0.223 | 14.386 | 6 | 0 |
| pair02-layered | layered | no | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.011 | 13.419 | 3 | 0 |
| pair02-baseline | baseline | no | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.030 | 41.320 | 85 | 26 |

## CPU preparation stages (median per-run p99 / max across runs)

### baseline

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0000 | 0.1041 | 0.2454 | 4696 |
| far_refresh | 0.0004 | 0.0008 | 0.0299 | 4696 |
| pose_admission | 0.0405 | 0.1034 | 0.2485 | 1792 |
| pose_caller_cpu | 0.0435 | 0.1043 | 0.2165 | 1792 |
| pose_family_certificate | 0.0405 | 0.1034 | 0.2485 | 1792 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 1792 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 1792 |
| pose_publication | 0.0003 | 0.1836 | 0.5004 | 4696 |
| pose_queue_writes | 0.0356 | 0.1026 | 0.2680 | 1792 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 1792 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 1792 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 1792 |
| rebuild_poll | 0.0009 | 0.0018 | 0.3172 | 4696 |
| terrain_window | 0.0002 | 0.0006 | 5.9787 | 4696 |
| vegetation_sync | 0.0017 | 0.0040 | 0.1322 | 4696 |
| water | 0.0000 | 0.0005 | 1.4795 | 4696 |

Top preparation spikes (ms, CSV frame): f1553=5.99, f1551=5.97, f1556=3.93, f1582=0.47, f1584=0.40, f1580=0.32

### layered

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0000 | 0.0733 | 0.1839 | 4764 |
| far_refresh | 0.0004 | 0.0008 | 0.0113 | 4764 |
| pose_admission | 0.0408 | 0.0799 | 0.1711 | 1800 |
| pose_caller_cpu | 0.0436 | 0.0806 | 0.1610 | 1800 |
| pose_family_certificate | 0.0408 | 0.0799 | 0.1711 | 1800 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 1800 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 1800 |
| pose_publication | 0.0003 | 0.1209 | 0.3043 | 4764 |
| pose_queue_writes | 0.0362 | 0.0838 | 0.1749 | 1800 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 1800 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 1800 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 1800 |
| rebuild_poll | 0.0009 | 0.0016 | 0.3632 | 4764 |
| terrain_window | 0.0002 | 0.0005 | 0.4321 | 4764 |
| vegetation_sync | 0.0017 | 0.0036 | 0.1215 | 4764 |
| water | 0.0000 | 0.0005 | 1.5685 | 4764 |

Top preparation spikes (ms, CSV frame): f1589=0.47, f1592=0.44, f1597=0.40, f1606=0.39, f1599=0.38, f1602=0.37

### far-lod

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0000 | 0.0988 | 0.2351 | 4766 |
| far_refresh | 0.0004 | 0.0009 | 0.2230 | 4766 |
| pose_admission | 0.0409 | 0.0960 | 0.2039 | 1800 |
| pose_caller_cpu | 0.0438 | 0.0935 | 0.2004 | 1800 |
| pose_family_certificate | 0.0409 | 0.0960 | 0.2039 | 1800 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 1800 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 1800 |
| pose_publication | 0.0003 | 0.1726 | 2.8026 | 4766 |
| pose_queue_writes | 0.0382 | 0.0961 | 2.6927 | 1800 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 1800 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 1800 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 1800 |
| rebuild_poll | 0.0010 | 0.0017 | 0.4183 | 4766 |
| terrain_window | 0.0003 | 0.0006 | 0.7276 | 4766 |
| vegetation_sync | 0.0019 | 0.0038 | 0.1147 | 4766 |
| water | 0.0000 | 0.0005 | 1.4980 | 4766 |

Top preparation spikes (ms, CSV frame): f1632=0.73, f1632=0.69, f1606=0.66, f1647=0.65, f1277=0.43, f1254=0.42

## Per-run results

| run | arm | frames | skipped | p50 | p95 | p99 | max | >8.3333 | >8.33 | >12 | >20 | FPS | transitions | near/far chunks |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| pair01-baseline | baseline | 4773 | 0 | 6.412 | 8.645 | 8.981 | 15.225 | 784 | 792 | 2 | 0 | 159.10 | 2 | 9/0 |
| pair01-layered | layered | 4741 | 0 | 6.397 | 8.724 | 9.252 | 15.472 | 836 | 842 | 10 | 0 | 158.03 | 2 | 18/0 |
| pair01-far-lod | far-lod | 4788 | 0 | 6.381 | 8.617 | 8.885 | 15.439 | 789 | 796 | 1 | 0 | 159.60 | 2 | 18/45 |
| pair02-far-lod | far-lod | 4743 | 0 | 6.497 | 8.660 | 9.082 | 14.386 | 802 | 807 | 6 | 0 | 158.10 | 2 | 18/45 |
| pair02-layered | layered | 4786 | 0 | 6.378 | 8.596 | 8.813 | 13.419 | 790 | 797 | 3 | 0 | 159.58 | 2 | 18/0 |
| pair02-baseline | baseline | 4616 | 0 | 6.285 | 8.710 | 14.647 | 41.320 | 829 | 838 | 85 | 26 | 153.87 | 2 | 9/0 |

## GPU (delayed Metal timestamps; primary resident voxel pass)

- **baseline**: p50=1.241 ms, p95=2.894 ms, p99=3.802 ms, max=6.310 ms
- **layered**: p50=1.035 ms, p95=2.888 ms, p99=3.739 ms, max=7.045 ms
- **far-lod**: p50=1.079 ms, p95=2.782 ms, p99=3.577 ms, max=6.046 ms

## Notes / limitations

- Windowed run requires a real desktop window and physical GPU; headless CI cannot run this tool. Use `cargo test --locked -p voxy_render --lib metal_offscreen_...` for offscreen far/bodycam GPU checks.
- Presented intervals end at application present, include intervening skipped attempts, and are paced by the 120 Hz display/compositor; they are not display scanout timestamps and include compositor jitter.
- `render_cpu_ms` includes submission/presentation/acquire wait (median ~refresh period); it is not GPU execution time.
- GPU timestamps are delayed samples of the primary resident voxel pass only; vegetation stages are separate.
- Far edit refreshes run on a coalesced background worker; the main loop only polls and uploads the finished layer. Only edited chunks outside the near cutout columns trigger a refresh; near-cutout-only and neighbor-only invalidations are filtered to avoid a rebuild.
- `far-edit` scenario: an 11-tick (odd) burst every 120 ticks toggles stone/air at fixed positions in the four corner halo chunks at distance `terrain_radius + 1` (one chunk outside the near cutout in both X and Z), committing four far-affecting block edits per edit tick without invalidating near resident chunks.
- `far-sync` arm forces synchronous main-loop far rebuilds (`--far-refresh-sync`) as the A/B baseline; `far-async` uses the coalesced `PendingFarRefresh` worker.

