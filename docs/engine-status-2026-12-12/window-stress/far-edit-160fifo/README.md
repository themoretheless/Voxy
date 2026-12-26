# Windowed 1920x1080 frame-budget stress (far LOD + layered near)

- Generated: 2026-12-16 12:59:16 (local)
- Host: macOS-27.3-arm64-arm-64bit-Mach-O (arm64)
- App: `/private/tmp/voxy_app_r23_final` sha256 `570d1113103377735644d0c09594bd56992d53ab5b0c193bc437e8489f2a956b`
- Display refresh assumption: 120 Hz (period 8.3333 ms); strict target 8.33 ms
- Mode: windowed 1920x1080 profile (`--profile-scenario far-edit`, physical window; not offscreen).
- Runs: 2 (2 alternating A/B pairs)
- Presentation: requested `fifo`; effective `fifo`
- Display/window: monitor `Monitor #10100` refresh 160 Hz, window 1920x1080 at (160, -2130) (requested via `--window-monitor refresh:160`)
- Provenance: Baseline/source: round-23 baseline commit is e242cb92 (round 22, committed 12:23:30). Evidence binary /private/tmp/voxy_app_r23_final sha256 570d1113103377735644d0c09594bd56992d53ab5b0c193bc437e8489f2a956b was built at 12:48:43 from e242cb92 + round-23 working-tree changes as of 12:48 (present-mode Poll/reporting, display/window-monitor placement, far-edit-race + cancellation tests, far-photoreal fast LOD, culling audit; render/far photoreal shaders last edited 12:37, terrain_window 12:32, app_tick/far_edit 12:48:39). Temp copy, not committed.
- Provenance: Later edits and final binary: after 12:48:43, concurrent agents changed physics/gameplay (12:54-13:01) and editor/rust_game debug (13:03); the app's window/mode/display helpers were moved to app_tick/present_pacing.rs (13:02) and present_pacing.rs/graphics_options.rs clippy fixes applied (13:07). Final rebuild is /private/tmp/voxy_app_r23_final2 sha256 c30b10cbd707474227ba85efec735925356288fbee27301ebbc9c036778e7a14 (13:11:31, target/release/voxy_app). It therefore differs from the evidence binary by more than the helper refactor + clippy: it also links the later physics/gameplay edits (editor edits do not link into voxy_app). Renderer/far-LOD/bodycam shader sources and terrain_window/far_edit logic are unchanged after the evidence build; far-LOD/bodycam paths are expected equivalent, and short final-binary confirmation runs were recorded (see final-binary-confirmation/): far-edit far-sync p99 51.52/max 58.92 ms vs far-async p99 11.65/max 12.87 ms (12 s, 1 pair); bodycam GPU p50 7.10/p95 12.10/p99 13.54 ms (frame p95 14.88/p99 18.99; fast: GPU p50 7.47/p95 11.86/p99 14.61, frame p95 14.88/p99 15.83), consistent with the main evidence within run noise.
- Provenance: Display/window placement: all round-23 runs used the secondary M27P6 display (3840x2160 @ 160 Hz; winit reports `Monitor #10100`), window 1920x1080 at (160, -2130), not the built-in 120 Hz main display. `--window-monitor refresh:160` creates the window hidden, probes winit positions until `current_monitor()` reports 160 Hz, resizes to 1920x1080 and only then shows it; each report records `display` and logs the move. Caveats: (a) a hidden window is briefly created on the default display before the move; (b) monitor names are generic (`Monitor #1010x`), so matching by refresh/size can pick the wrong monitor when two displays share that refresh/size; (c) the tool records the actual display in each report but does NOT fail if placement falls back to the default display — always verify `display.refresh_hz`/monitor in summary.json; all runs here report 160 Hz on `Monitor #10100`.
- Provenance: Old evidence dirs feature/optimization/far-edit/bodycam were captured earlier on the built-in 120 Hz main display (FIFO); do not compare their interval quanta directly with the 160 Hz secondary-display round-23 rows.
- Provenance: Command: --profile-scenario far-edit --present-mode fifo --arms far-async --pairs 2 --warmup 5 --seconds 20 (2 runs, FIFO on 160 Hz secondary display). far-async p50 6.36 / p95 8.46 / p99 8.80 ms, median max 18.36 ms; strict p99 fails; no sync A/B in this run (far-sync A/B is in far-edit-160immediate and old 120 Hz far-edit).

## Strict 8.33 ms target status

The strict 8.33 ms target requires every presented interval to be below the 120 Hz refresh period (8.3333 ms). On a 120 Hz paced window the refresh quantum itself is 8.333 ms, so intervals cluster around 8.33 ms and any compositor/timer jitter exceeds 8.33 ms; strict pass is expected to fail unless the display runs faster than 120 Hz. Measured separately: median-cadence health (p50 ~8.33), p99/max and long-stall counts (>10/12/15/20/30 ms).

**Display pacing:** the profile report recorded a 160 Hz display (not 120 Hz); FIFO intervals are paced by that refresh quantum (6.2500 ms). The strict target remains the absolute 8.33 ms budget; compare against the recorded display, not the 120 Hz assumption.

| arm | strict pass | refresh budget pass | p50 ms | p95 ms | p99 ms | median max ms | worst max ms | >8.3333 ms | >8.33 ms | >10 ms | >12 ms | >15 ms | >20 ms | >30 ms | FPS |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| far-async | FAIL | FAIL | 6.359 | 8.462 | 8.800 | 18.362 | 21.474 | 304 | 307 | 10 | 6 | 2 | 0 | 0 | 159.60 |

## Near / far workload

- **far-async**: near_layers=2.0, near_quads=2000.0, resident_chunks=18.0, terrain_transitions=0.0
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20446, masked_cells=27822, source_generated=181, cache_hits=21, cache_misses=24

## Far edit-refresh workload (genuine far-affecting edits)

Per-arm totals across runs; `far_refresh` CPU stage is the foreground time spent polling/starting/uploading (async) or building (sync).

| arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | far_refresh stage max ms |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| far-async | no | 284 | 124 | 26 | 24 | 98 | 0 | 257 | 0.329 |

| run | arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | far_refresh max ms | foreground max ms | >12 ms | >20 ms |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| pair01-far-async | far-async | no | 142 | 63 | 13 | 12 | 50 | 0 | 128 | 0.321 | 15.250 | 4 | 0 |
| pair02-far-async | far-async | no | 142 | 61 | 13 | 12 | 48 | 0 | 129 | 0.329 | 21.474 | 7 | 1 |

## CPU preparation stages (median per-run p99 / max across runs)

### far-async

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0000 | 0.0839 | 0.4844 | 3193 |
| far_refresh | 0.0004 | 0.0427 | 0.3291 | 3193 |
| pose_admission | 0.0406 | 0.0820 | 0.2580 | 1200 |
| pose_caller_cpu | 0.0436 | 0.0856 | 0.1185 | 1200 |
| pose_family_certificate | 0.0406 | 0.0820 | 0.2580 | 1200 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 1200 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 1200 |
| pose_publication | 0.0003 | 0.1566 | 0.5285 | 3193 |
| pose_queue_writes | 0.0337 | 0.0897 | 0.3940 | 1200 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 1200 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 1200 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 1200 |
| rebuild_poll | 0.0009 | 0.0016 | 0.0150 | 3193 |
| terrain_window | 0.0002 | 0.0006 | 0.0093 | 3193 |
| vegetation_sync | 0.0019 | 0.0037 | 0.0128 | 3193 |
| water | 0.0000 | 0.0005 | 0.0135 | 3193 |

Top preparation spikes (ms, CSV frame): f2111=0.33, f506=0.32, f2741=0.32, f192=0.30, f2103=0.30, f1472=0.29

## Per-run results

| run | arm | frames | skipped | p50 | p95 | p99 | max | >8.3333 | >8.33 | >12 | >20 | FPS | transitions | near/far chunks |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| pair01-far-async | far-async | 3195 | 0 | 6.368 | 8.440 | 8.693 | 15.250 | 314 | 317 | 4 | 0 | 159.75 | 0 | 18/45 |
| pair02-far-async | far-async | 3189 | 0 | 6.350 | 8.484 | 8.907 | 21.474 | 293 | 297 | 7 | 1 | 159.45 | 0 | 18/45 |

## GPU (delayed Metal timestamps; primary resident voxel pass)

- **far-async**: p50=1.078 ms, p95=2.900 ms, p99=3.449 ms, max=5.613 ms

## Notes / limitations

- Windowed run requires a real desktop window and physical GPU; headless CI cannot run this tool. Use `cargo test --locked -p voxy_render --lib metal_offscreen_...` for offscreen far/bodycam GPU checks.
- Presented intervals end at application present, include intervening skipped attempts, and are paced by the 120 Hz display/compositor; they are not display scanout timestamps and include compositor jitter.
- `render_cpu_ms` includes submission/presentation/acquire wait (median ~refresh period); it is not GPU execution time.
- GPU timestamps are delayed samples of the primary resident voxel pass only; vegetation stages are separate.
- Far edit refreshes run on a coalesced background worker; the main loop only polls and uploads the finished layer. Only edited chunks outside the near cutout columns trigger a refresh; near-cutout-only and neighbor-only invalidations are filtered to avoid a rebuild.
- `far-edit` scenario: an 11-tick (odd) burst every 120 ticks toggles stone/air at fixed positions in the four corner halo chunks at distance `terrain_radius + 1` (one chunk outside the near cutout in both X and Z), committing four far-affecting block edits per edit tick without invalidating near resident chunks.
- `far-sync` arm forces synchronous main-loop far rebuilds (`--far-refresh-sync`) as the A/B baseline; `far-async` uses the coalesced `PendingFarRefresh` worker.
- In far-edit arms `far-sync` produces fewer presented intervals because every edit burst stalls frames; compare p99/max and long-stall counts/FPS rather than raw >8.33 ms miss totals alone.

