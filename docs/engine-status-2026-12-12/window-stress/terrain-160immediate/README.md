# Windowed 1920x1080 frame-budget stress (far LOD + layered near)

- Generated: 2026-12-16 12:58:10 (local)
- Host: macOS-27.3-arm64-arm-64bit-Mach-O (arm64)
- App: `/private/tmp/voxy_app_r23_final` sha256 `570d1113103377735644d0c09594bd56992d53ab5b0c193bc437e8489f2a956b`
- Display refresh assumption: 120 Hz (period 8.3333 ms); strict target 8.33 ms
- Mode: windowed 1920x1080 profile (`--profile-scenario terrain`, physical window; not offscreen).
- Runs: 6 (2 alternating A/B pairs)
- Presentation: requested `immediate`; effective `immediate`
- Display/window: monitor `Monitor #10100` refresh 160 Hz, window 1920x1080 at (160, -2130) (requested via `--window-monitor refresh:160`)
- Provenance: Baseline/source: round-23 baseline commit is e242cb92 (round 22, committed 12:23:30). Evidence binary /private/tmp/voxy_app_r23_final sha256 570d1113103377735644d0c09594bd56992d53ab5b0c193bc437e8489f2a956b was built at 12:48:43 from e242cb92 + round-23 working-tree changes as of 12:48 (present-mode Poll/reporting, display/window-monitor placement, far-edit-race + cancellation tests, far-photoreal fast LOD, culling audit; render/far photoreal shaders last edited 12:37, terrain_window 12:32, app_tick/far_edit 12:48:39). Temp copy, not committed.
- Provenance: Later edits and final binary: after 12:48:43, concurrent agents changed physics/gameplay (12:54-13:01) and editor/rust_game debug (13:03); the app's window/mode/display helpers were moved to app_tick/present_pacing.rs (13:02) and present_pacing.rs/graphics_options.rs clippy fixes applied (13:07). Final rebuild is /private/tmp/voxy_app_r23_final2 sha256 c30b10cbd707474227ba85efec735925356288fbee27301ebbc9c036778e7a14 (13:11:31, target/release/voxy_app). It therefore differs from the evidence binary by more than the helper refactor + clippy: it also links the later physics/gameplay edits (editor edits do not link into voxy_app). Renderer/far-LOD/bodycam shader sources and terrain_window/far_edit logic are unchanged after the evidence build; far-LOD/bodycam paths are expected equivalent, and short final-binary confirmation runs were recorded (see final-binary-confirmation/): far-edit far-sync p99 51.52/max 58.92 ms vs far-async p99 11.65/max 12.87 ms (12 s, 1 pair); bodycam GPU p50 7.10/p95 12.10/p99 13.54 ms (frame p95 14.88/p99 18.99; fast: GPU p50 7.47/p95 11.86/p99 14.61, frame p95 14.88/p99 15.83), consistent with the main evidence within run noise.
- Provenance: Display/window placement: all round-23 runs used the secondary M27P6 display (3840x2160 @ 160 Hz; winit reports `Monitor #10100`), window 1920x1080 at (160, -2130), not the built-in 120 Hz main display. `--window-monitor refresh:160` creates the window hidden, probes winit positions until `current_monitor()` reports 160 Hz, resizes to 1920x1080 and only then shows it; each report records `display` and logs the move. Caveats: (a) a hidden window is briefly created on the default display before the move; (b) monitor names are generic (`Monitor #1010x`), so matching by refresh/size can pick the wrong monitor when two displays share that refresh/size; (c) the tool records the actual display in each report but does NOT fail if placement falls back to the default display — always verify `display.refresh_hz`/monitor in summary.json; all runs here report 160 Hz on `Monitor #10100`.
- Provenance: Old evidence dirs feature/optimization/far-edit/bodycam were captured earlier on the built-in 120 Hz main display (FIFO); do not compare their interval quanta directly with the 160 Hz secondary-display round-23 rows.
- Provenance: Command: --profile-scenario terrain --present-mode immediate --arms baseline,layered,far-lod --pairs 2 --warmup 5 --seconds 30 (6 runs; effective present mode immediate, winit run loop driven with ControlFlow::Poll). Uncapped pacing (p50 ~6.2 ms, ~160 FPS) but p95 ~12.2 ms / p99 ~12.9-13.1 ms and ~650-820 intervals >12 ms per run: immediate presents without vsync, so frame cost/backpressure produces a worse tail than FIFO; not a gate path.

## Strict 8.33 ms target status

The strict 8.33 ms target requires every presented interval to be below the 120 Hz refresh period (8.3333 ms). On a 120 Hz paced window the refresh quantum itself is 8.333 ms, so intervals cluster around 8.33 ms and any compositor/timer jitter exceeds 8.33 ms; strict pass is expected to fail unless the display runs faster than 120 Hz. Measured separately: median-cadence health (p50 ~8.33), p99/max and long-stall counts (>10/12/15/20/30 ms).

**Display pacing:** the profile report recorded a 160 Hz display (not 120 Hz); FIFO intervals are paced by that refresh quantum (6.2500 ms). The strict target remains the absolute 8.33 ms budget; compare against the recorded display, not the 120 Hz assumption.

**Non-vsync presentation:** at least one arm ran with effective `immediate`/`mailbox`; intervals are no longer quantized by the 120 Hz vsync/compositor quantum and may exceed the display refresh (tearing / uncapped pacing). The strict <=8.33 ms target then measures application frame cost, not display scanout; intervals still end at application present and are not scanout timestamps. A FIFO run remains the display-paced evidence.

| arm | strict pass | refresh budget pass | p50 ms | p95 ms | p99 ms | median max ms | worst max ms | >8.3333 ms | >8.33 ms | >10 ms | >12 ms | >15 ms | >20 ms | >30 ms | FPS |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| baseline | FAIL | FAIL | 6.214 | 12.182 | 12.945 | 16.491 | 17.933 | 1216 | 1217 | 1044 | 777 | 4 | 0 | 0 | 160.53 |
| layered | FAIL | FAIL | 6.244 | 12.179 | 13.053 | 27.678 | 39.891 | 1208 | 1210 | 1070 | 816 | 14 | 5 | 0 | 158.89 |
| far-lod | FAIL | FAIL | 6.192 | 12.144 | 12.900 | 16.983 | 17.306 | 1160 | 1161 | 989 | 652 | 6 | 0 | 0 | 160.40 |

## A/B comparison: baseline vs layered (medians across runs)

- A: `baseline`
- B: `layered`

| metric | A | B | delta | change % |
|---|---:|---:|---:|---:|
| p50_ms | 6.214 | 6.244 | +0.030 | +0.48% |
| p95_ms | 12.182 | 12.179 | -0.002 | -0.02% |
| p99_ms | 12.945 | 13.053 | +0.108 | +0.84% |
| max_ms | 16.491 | 27.678 | +11.187 | +67.84% |
| mean_presented_fps | 160.529 | 158.888 | -1.641 | -1.02% |
| misses_over_refresh | 1216.000 | 1208.500 | -7.500 | -0.62% |
| misses_over_strict | 1217.000 | 1209.500 | -7.500 | -0.62% |
| over_10ms | 1044.000 | 1070.500 | +26.500 | +2.54% |
| over_12ms | 777.000 | 816.500 | +39.500 | +5.08% |
| over_15ms | 3.500 | 14.000 | +10.500 | +300.00% |
| over_20ms | 0.000 | 5.000 | +5.000 | n/a |
| over_30ms | 0.000 | 0.500 | +0.500 | n/a |
| far_refresh_stage_max_ms | 0.015 | 0.015 | +0.000 | +0.29% |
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
| p50_ms | 6.214 | 6.192 | -0.022 | -0.35% |
| p95_ms | 12.182 | 12.144 | -0.038 | -0.31% |
| p99_ms | 12.945 | 12.900 | -0.045 | -0.35% |
| max_ms | 16.491 | 16.983 | +0.491 | +2.98% |
| mean_presented_fps | 160.529 | 160.400 | -0.129 | -0.08% |
| misses_over_refresh | 1216.000 | 1160.500 | -55.500 | -4.56% |
| misses_over_strict | 1217.000 | 1161.000 | -56.000 | -4.60% |
| over_10ms | 1044.000 | 989.000 | -55.000 | -5.27% |
| over_12ms | 777.000 | 652.000 | -125.000 | -16.09% |
| over_15ms | 3.500 | 6.500 | +3.000 | +85.71% |
| over_20ms | 0.000 | 0.000 | +0.000 | n/a |
| over_30ms | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_stage_max_ms | 0.015 | 0.228 | +0.213 | +1469.54% |
| far_refresh_edits_total | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_started_total | 0.000 | 14.000 | +14.000 | n/a |
| far_refresh_completed_total | 0.000 | 12.000 | +12.000 | n/a |
| far_refresh_uploads_total | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_stale_total | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_cancelled_total | 0.000 | 2.000 | +2.000 | n/a |
| far_refresh_coalesced_total | 0.000 | 2.000 | +2.000 | n/a |

## Near / far workload

- **baseline**: near_layers=1.0, near_quads=2072.0, resident_chunks=9.0, terrain_transitions=2.0
- **layered**: near_layers=2.0, near_quads=2072.0, resident_chunks=18.0, terrain_transitions=2.0
- **far-lod**: near_layers=2.0, near_quads=2072.0, resident_chunks=18.0, terrain_transitions=2.0
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20446, masked_cells=27820, source_generated=181, cache_hits=19, cache_misses=26

## Far edit-refresh workload (genuine far-affecting edits)

Per-arm totals across runs; `far_refresh` CPU stage is the foreground time spent polling/starting/uploading (async) or building (sync).

| arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | far_refresh stage max ms |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| baseline | no | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.015 |
| layered | no | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.015 |
| far-lod | no | 0 | 14 | 12 | 0 | 0 | 2 | 2 | 0.228 |

| run | arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | far_refresh max ms | foreground max ms | >12 ms | >20 ms |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| pair01-baseline | baseline | no | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.015 | 17.933 | 717 | 0 |
| pair01-layered | layered | no | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.011 | 15.465 | 827 | 0 |
| pair01-far-lod | far-lod | no | 0 | 7 | 6 | 0 | 0 | 1 | 1 | 0.077 | 17.306 | 811 | 0 |
| pair02-far-lod | far-lod | no | 0 | 7 | 6 | 0 | 0 | 1 | 1 | 0.228 | 16.659 | 493 | 0 |
| pair02-layered | layered | no | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.015 | 39.891 | 806 | 10 |
| pair02-baseline | baseline | no | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0.007 | 15.050 | 837 | 0 |

## CPU preparation stages (median per-run p99 / max across runs)

### baseline

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0000 | 0.0887 | 0.5125 | 4817 |
| far_refresh | 0.0003 | 0.0008 | 0.0145 | 4817 |
| pose_admission | 0.0405 | 0.0877 | 0.5445 | 1800 |
| pose_caller_cpu | 0.0433 | 0.0867 | 0.1400 | 1800 |
| pose_family_certificate | 0.0405 | 0.0877 | 0.5445 | 1800 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 1800 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 1800 |
| pose_publication | 0.0002 | 0.1629 | 2.2767 | 4817 |
| pose_queue_writes | 0.0360 | 0.0988 | 2.2295 | 1800 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 1800 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 1800 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 1800 |
| rebuild_poll | 0.0008 | 0.0018 | 0.3449 | 4817 |
| terrain_window | 0.0002 | 0.0006 | 0.4986 | 4817 |
| vegetation_sync | 0.0015 | 0.0036 | 0.3000 | 4817 |
| water | 0.0000 | 0.0005 | 2.7190 | 4817 |

Top preparation spikes (ms, CSV frame): f1605=0.51, f1609=0.42, f1607=0.38, f1610=0.36, f1279=0.35, f1118=0.32

### layered

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0000 | 0.0708 | 0.5998 | 4768 |
| far_refresh | 0.0003 | 0.0008 | 0.0145 | 4768 |
| pose_admission | 0.0406 | 0.0615 | 0.1158 | 1798 |
| pose_caller_cpu | 0.0434 | 0.0616 | 0.1139 | 1798 |
| pose_family_certificate | 0.0406 | 0.0615 | 0.1158 | 1798 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 1798 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 1798 |
| pose_publication | 0.0002 | 0.1192 | 0.5353 | 4768 |
| pose_queue_writes | 0.0364 | 0.0829 | 0.4280 | 1798 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 1798 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 1798 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 1798 |
| rebuild_poll | 0.0008 | 0.0017 | 0.3712 | 4768 |
| terrain_window | 0.0002 | 0.0006 | 0.4582 | 4768 |
| vegetation_sync | 0.0015 | 0.0035 | 0.1114 | 4768 |
| water | 0.0000 | 0.0005 | 1.5173 | 4768 |

Top preparation spikes (ms, CSV frame): f1609=0.47, f1604=0.46, f1600=0.44, f1605=0.44, f1613=0.41, f1609=0.41

### far-lod

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0000 | 0.0708 | 0.1260 | 4814 |
| far_refresh | 0.0004 | 0.0009 | 0.2276 | 4814 |
| pose_admission | 0.0410 | 0.0537 | 0.0723 | 1800 |
| pose_caller_cpu | 0.0442 | 0.0571 | 0.0731 | 1800 |
| pose_family_certificate | 0.0410 | 0.0537 | 0.0723 | 1800 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 1800 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 1800 |
| pose_publication | 0.0002 | 0.1176 | 1.8377 | 4814 |
| pose_queue_writes | 0.0383 | 0.0774 | 1.7855 | 1800 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 1800 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 1800 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 1800 |
| rebuild_poll | 0.0009 | 0.0018 | 0.3503 | 4814 |
| terrain_window | 0.0002 | 0.0006 | 0.6335 | 4814 |
| vegetation_sync | 0.0017 | 0.0035 | 0.1055 | 4814 |
| water | 0.0000 | 0.0006 | 1.5009 | 4814 |

Top preparation spikes (ms, CSV frame): f1630=0.64, f1644=0.62, f1649=0.62, f1634=0.58, f1602=0.37, f1278=0.35

## Per-run results

| run | arm | frames | skipped | p50 | p95 | p99 | max | >8.3333 | >8.33 | >12 | >20 | FPS | transitions | near/far chunks |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| pair01-baseline | baseline | 4819 | 0 | 6.214 | 12.199 | 13.597 | 17.933 | 1229 | 1230 | 717 | 0 | 160.62 | 2 | 9/0 |
| pair01-layered | layered | 4813 | 0 | 6.214 | 12.184 | 12.516 | 15.465 | 1192 | 1193 | 827 | 0 | 160.43 | 2 | 18/0 |
| pair01-far-lod | far-lod | 4805 | 0 | 6.167 | 12.166 | 13.530 | 17.306 | 1197 | 1198 | 811 | 0 | 160.15 | 2 | 18/45 |
| pair02-far-lod | far-lod | 4820 | 0 | 6.218 | 12.122 | 12.269 | 16.659 | 1124 | 1124 | 493 | 0 | 160.65 | 2 | 18/45 |
| pair02-layered | layered | 4721 | 0 | 6.274 | 12.174 | 13.590 | 39.891 | 1225 | 1226 | 806 | 10 | 157.34 | 2 | 18/0 |
| pair02-baseline | baseline | 4813 | 0 | 6.215 | 12.164 | 12.292 | 15.050 | 1203 | 1204 | 837 | 0 | 160.43 | 2 | 9/0 |

## GPU (delayed Metal timestamps; primary resident voxel pass)

- **baseline**: p50=0.960 ms, p95=3.495 ms, p99=4.644 ms, max=6.050 ms
- **layered**: p50=0.959 ms, p95=3.485 ms, p99=4.603 ms, max=5.683 ms
- **far-lod**: p50=0.957 ms, p95=3.323 ms, p99=4.536 ms, max=5.559 ms

## Notes / limitations

- Windowed run requires a real desktop window and physical GPU; headless CI cannot run this tool. Use `cargo test --locked -p voxy_render --lib metal_offscreen_...` for offscreen far/bodycam GPU checks.
- Presented intervals end at application present, include intervening skipped attempts, and are paced by the 120 Hz display/compositor; they are not display scanout timestamps and include compositor jitter.
- `render_cpu_ms` includes submission/presentation/acquire wait (median ~refresh period); it is not GPU execution time.
- GPU timestamps are delayed samples of the primary resident voxel pass only; vegetation stages are separate.
- Far edit refreshes run on a coalesced background worker; the main loop only polls and uploads the finished layer. Only edited chunks outside the near cutout columns trigger a refresh; near-cutout-only and neighbor-only invalidations are filtered to avoid a rebuild.
- `far-edit` scenario: an 11-tick (odd) burst every 120 ticks toggles stone/air at fixed positions in the four corner halo chunks at distance `terrain_radius + 1` (one chunk outside the near cutout in both X and Z), committing four far-affecting block edits per edit tick without invalidating near resident chunks.
- `far-sync` arm forces synchronous main-loop far rebuilds (`--far-refresh-sync`) as the A/B baseline; `far-async` uses the coalesced `PendingFarRefresh` worker.
- Non-vsync arms (`immediate`/`mailbox` effective) bypass the swapchain display-sync wait; expect tearing/uncapped pacing (FPS above the display refresh), not scanout-verified frames. `--present-mode mailbox` falls back to FIFO on Metal (Mailbox is not advertised); `immediate` is available via `CAMetalLayer.displaySyncEnabled = false`.

