# Windowed 1920x1080 frame-budget stress (far LOD + layered near)

- Generated: 2026-12-16 13:35:53 (local)
- Host: macOS-27.3-arm64-arm-64bit-Mach-O (arm64)
- App: `/private/tmp/voxy_app_r23_final2` sha256 `c30b10cbd707474227ba85efec735925356288fbee27301ebbc9c036778e7a14`
- Display refresh assumption: 120 Hz (period 8.3333 ms); strict target 8.33 ms
- Mode: windowed 1920x1080 profile (`--profile-scenario far-edit`, physical window; not offscreen).
- Runs: 2 (1 alternating A/B pairs)
- Presentation: requested `auto`; effective `fifo`
- Display/window: monitor `Monitor #10100` refresh 160 Hz, window 1920x1080 at (160, -2130) (requested via `--window-monitor refresh:160`)
- Provenance: Baseline/source: round-23 baseline commit is e242cb92 (round 22, committed 12:23:30). Evidence binary /private/tmp/voxy_app_r23_final sha256 570d1113103377735644d0c09594bd56992d53ab5b0c193bc437e8489f2a956b was built at 12:48:43 from e242cb92 + round-23 working-tree changes as of 12:48 (present-mode Poll/reporting, display/window-monitor placement, far-edit-race + cancellation tests, far-photoreal fast LOD, culling audit; render/far photoreal shaders last edited 12:37, terrain_window 12:32, app_tick/far_edit 12:48:39). Temp copy, not committed.
- Provenance: Later edits and final binary: after 12:48:43, concurrent agents changed physics/gameplay (12:54-13:01) and editor/rust_game debug (13:03); the app's window/mode/display helpers were moved to app_tick/present_pacing.rs (13:02) and present_pacing.rs/graphics_options.rs clippy fixes applied (13:07). Final rebuild is /private/tmp/voxy_app_r23_final2 sha256 c30b10cbd707474227ba85efec735925356288fbee27301ebbc9c036778e7a14 (13:11:31, target/release/voxy_app). It therefore differs from the evidence binary by more than the helper refactor + clippy: it also links the later physics/gameplay edits (editor edits do not link into voxy_app). Renderer/far-LOD/bodycam shader sources and terrain_window/far_edit logic are unchanged after the evidence build; far-LOD/bodycam paths are expected equivalent, and short final-binary confirmation runs were recorded (see final-binary-confirmation/): far-edit far-sync p99 51.52/max 58.92 ms vs far-async p99 11.65/max 12.87 ms (12 s, 1 pair); bodycam GPU p50 7.10/p95 12.10/p99 13.54 ms (frame p95 14.88/p99 18.99; fast: GPU p50 7.47/p95 11.86/p99 14.61, frame p95 14.88/p99 15.83), consistent with the main evidence within run noise.
- Provenance: Display/window placement: all round-23 runs used the secondary M27P6 display (3840x2160 @ 160 Hz; winit reports `Monitor #10100`), window 1920x1080 at (160, -2130), not the built-in 120 Hz main display. `--window-monitor refresh:160` creates the window hidden, probes winit positions until `current_monitor()` reports 160 Hz, resizes to 1920x1080 and only then shows it; each report records `display` and logs the move. Caveats: (a) a hidden window is briefly created on the default display before the move; (b) monitor names are generic (`Monitor #1010x`), so matching by refresh/size can pick the wrong monitor when two displays share that refresh/size; (c) the tool records the actual display in each report but does NOT fail if placement falls back to the default display — always verify `display.refresh_hz`/monitor in summary.json; all runs here report 160 Hz on `Monitor #10100`.
- Provenance: Old evidence dirs feature/optimization/far-edit/bodycam were captured earlier on the built-in 120 Hz main display (FIFO); do not compare their interval quanta directly with the 160 Hz secondary-display round-23 rows.
- Provenance: Final-binary confirmation pair on the secondary M27P6 160 Hz display: --profile-scenario far-edit --arms far-sync,far-async --pairs 1 --warmup 4 --seconds 12 with /private/tmp/voxy_app_r23_final2 sha256 c30b10cbd707474227ba85efec735925356288fbee27301ebbc9c036778e7a14 (target/release/voxy_app at 13:11:31, current tree). Short 12 s run, not part of the 5-pair main far-edit evidence: far-sync p50 6.28 / p95 8.94 / p99 51.52 / max 58.92 ms, >12 43; far-async p50 6.26 / p95 8.76 / p99 11.65 / max 12.87 ms, >12 17, FPS 157.7. Confirms the far-edit sync-stall vs bounded-async relation on the final binary (short-run tail noise; main 20 s evidence is authoritative).

## Strict 8.33 ms target status

The strict 8.33 ms target requires every presented interval to be below the 120 Hz refresh period (8.3333 ms). On a 120 Hz paced window the refresh quantum itself is 8.333 ms, so intervals cluster around 8.33 ms and any compositor/timer jitter exceeds 8.33 ms; strict pass is expected to fail unless the display runs faster than 120 Hz. Measured separately: median-cadence health (p50 ~8.33), p99/max and long-stall counts (>10/12/15/20/30 ms).

**Display pacing:** the profile report recorded a 160 Hz display (not 120 Hz); FIFO intervals are paced by that refresh quantum (6.2500 ms). The strict target remains the absolute 8.33 ms budget; compare against the recorded display, not the 120 Hz assumption.

| arm | strict pass | refresh budget pass | p50 ms | p95 ms | p99 ms | median max ms | worst max ms | >8.3333 ms | >8.33 ms | >10 ms | >12 ms | >15 ms | >20 ms | >30 ms | FPS |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| far-sync | FAIL | FAIL | 6.283 | 8.937 | 51.515 | 58.919 | 58.919 | 237 | 238 | 56 | 43 | 29 | 29 | 28 | 140.56 |
| far-async | FAIL | FAIL | 6.263 | 8.757 | 11.651 | 12.866 | 12.866 | 277 | 277 | 28 | 17 | 0 | 0 | 0 | 157.75 |

## A/B comparison: far-sync vs far-async (medians across runs)

- A: `far-sync`
- B: `far-async`

| metric | A | B | delta | change % |
|---|---:|---:|---:|---:|
| p50_ms | 6.283 | 6.263 | -0.020 | -0.31% |
| p95_ms | 8.937 | 8.757 | -0.180 | -2.01% |
| p99_ms | 51.515 | 11.651 | -39.864 | -77.38% |
| max_ms | 58.919 | 12.866 | -46.054 | -78.16% |
| mean_presented_fps | 140.562 | 157.750 | +17.188 | +12.23% |
| misses_over_refresh | 237.000 | 277.000 | +40.000 | +16.88% |
| misses_over_strict | 238.000 | 277.000 | +39.000 | +16.39% |
| over_10ms | 56.000 | 28.000 | -28.000 | -50.00% |
| over_12ms | 43.000 | 17.000 | -26.000 | -60.47% |
| over_15ms | 29.000 | 0.000 | -29.000 | -100.00% |
| over_20ms | 29.000 | 0.000 | -29.000 | -100.00% |
| over_30ms | 28.000 | 0.000 | -28.000 | -100.00% |
| far_refresh_stage_max_ms | 58.108 | 0.287 | -57.821 | -99.51% |
| far_refresh_edits_total | 91.000 | 89.000 | -2.000 | -2.20% |
| far_refresh_started_total | 38.000 | 34.000 | -4.000 | -10.53% |
| far_refresh_completed_total | 38.000 | 8.000 | -30.000 | -78.95% |
| far_refresh_uploads_total | 37.000 | 7.000 | -30.000 | -81.08% |
| far_refresh_stale_total | 0.000 | 25.000 | +25.000 | n/a |
| far_refresh_cancelled_total | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_coalesced_total | 0.000 | 80.000 | +80.000 | n/a |

## Near / far workload

- **far-sync**: near_layers=2, near_quads=2000, resident_chunks=18, terrain_transitions=0
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20470, masked_cells=27825, source_generated=181, cache_hits=21, cache_misses=24
- **far-async**: near_layers=2, near_quads=2000, resident_chunks=18, terrain_transitions=0
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20470, masked_cells=27825, source_generated=181, cache_hits=45, cache_misses=0

## Far edit-refresh workload (genuine far-affecting edits)

Per-arm totals across runs; `far_refresh` CPU stage is the foreground time spent polling/starting/uploading (async) or building (sync).

| arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | far_refresh stage max ms |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| far-sync | yes | 91 | 38 | 38 | 37 | 0 | 0 | 0 | 58.108 |
| far-async | no | 89 | 34 | 8 | 7 | 25 | 0 | 80 | 0.287 |

| run | arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | far_refresh max ms | foreground max ms | >12 ms | >20 ms |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| pair01-far-sync | far-sync | yes | 91 | 38 | 38 | 37 | 0 | 0 | 0 | 58.108 | 58.919 | 43 | 29 |
| pair01-far-async | far-async | no | 89 | 34 | 8 | 7 | 25 | 0 | 80 | 0.287 | 12.866 | 17 | 0 |

## CPU preparation stages (median per-run p99 / max across runs)

### far-sync

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0000 | 0.1829 | 0.4030 | 1687 |
| far_refresh | 0.0003 | 50.7851 | 58.1080 | 1687 |
| pose_admission | 0.0436 | 0.1750 | 0.2963 | 661 |
| pose_caller_cpu | 0.0470 | 0.1274 | 0.1472 | 661 |
| pose_family_certificate | 0.0436 | 0.1750 | 0.2963 | 661 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 661 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 661 |
| pose_publication | 0.0002 | 0.2810 | 0.4169 | 1687 |
| pose_queue_writes | 0.0365 | 0.1568 | 0.2673 | 661 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 661 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 661 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 661 |
| rebuild_poll | 0.0008 | 0.0019 | 0.0218 | 1687 |
| terrain_window | 0.0002 | 0.0007 | 0.1392 | 1687 |
| vegetation_sync | 0.0020 | 0.0072 | 0.1902 | 1687 |
| water | 0.0000 | 0.0008 | 0.0075 | 1687 |

Top preparation spikes (ms, CSV frame): f1123=58.11, f1684=55.49, f564=55.40

### far-async

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0000 | 0.1303 | 0.5231 | 1894 |
| far_refresh | 0.0004 | 0.0417 | 0.2870 | 1894 |
| pose_admission | 0.0406 | 0.1614 | 0.3994 | 720 |
| pose_caller_cpu | 0.0435 | 0.1239 | 0.1601 | 720 |
| pose_family_certificate | 0.0406 | 0.1614 | 0.3994 | 720 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 720 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 720 |
| pose_publication | 0.0002 | 0.2617 | 0.6258 | 1894 |
| pose_queue_writes | 0.0339 | 0.1470 | 0.5075 | 720 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 720 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 720 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 720 |
| rebuild_poll | 0.0008 | 0.0018 | 0.0814 | 1894 |
| terrain_window | 0.0002 | 0.0006 | 0.0066 | 1894 |
| vegetation_sync | 0.0018 | 0.0092 | 0.0425 | 1894 |
| water | 0.0000 | 0.0007 | 0.0464 | 1894 |

Top preparation spikes (ms, CSV frame): f1604=0.29, f655=0.27, f27=0.26

## Per-run results

| run | arm | frames | skipped | p50 | p95 | p99 | max | >8.3333 | >8.33 | >12 | >20 | FPS | transitions | near/far chunks |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| pair01-far-sync | far-sync | 1686 | 0 | 6.283 | 8.937 | 51.515 | 58.919 | 237 | 238 | 43 | 29 | 140.56 | 0 | 18/45 |
| pair01-far-async | far-async | 1893 | 0 | 6.263 | 8.757 | 11.651 | 12.866 | 277 | 277 | 17 | 0 | 157.75 | 0 | 18/45 |

## GPU (delayed Metal timestamps; primary resident voxel pass)

- **far-sync**: p50=1.053 ms, p95=3.006 ms, p99=4.441 ms, max=8.209 ms
- **far-async**: p50=1.106 ms, p95=2.929 ms, p99=3.978 ms, max=6.072 ms

## Notes / limitations

- Windowed run requires a real desktop window and physical GPU; headless CI cannot run this tool. Use `cargo test --locked -p voxy_render --lib metal_offscreen_...` for offscreen far/bodycam GPU checks.
- Presented intervals end at application present, include intervening skipped attempts, and are paced by the 120 Hz display/compositor; they are not display scanout timestamps and include compositor jitter.
- `render_cpu_ms` includes submission/presentation/acquire wait (median ~refresh period); it is not GPU execution time.
- GPU timestamps are delayed samples of the primary resident voxel pass only; vegetation stages are separate.
- Far edit refreshes run on a coalesced background worker; the main loop only polls and uploads the finished layer. Only edited chunks outside the near cutout columns trigger a refresh; near-cutout-only and neighbor-only invalidations are filtered to avoid a rebuild.
- `far-edit` scenario: an 11-tick (odd) burst every 120 ticks toggles stone/air at fixed positions in the four corner halo chunks at distance `terrain_radius + 1` (one chunk outside the near cutout in both X and Z), committing four far-affecting block edits per edit tick without invalidating near resident chunks.
- `far-sync` arm forces synchronous main-loop far rebuilds (`--far-refresh-sync`) as the A/B baseline; `far-async` uses the coalesced `PendingFarRefresh` worker.
- In far-edit arms `far-sync` produces fewer presented intervals because every edit burst stalls frames; compare p99/max and long-stall counts/FPS rather than raw >8.33 ms miss totals alone.

