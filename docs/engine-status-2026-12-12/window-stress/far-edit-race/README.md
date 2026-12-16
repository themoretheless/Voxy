# Windowed 1920x1080 frame-budget stress (far LOD + layered near)

- Generated: 2026-12-16 13:09:02 (local)
- Host: macOS-27.3-arm64-arm-64bit-Mach-O (arm64)
- App: `/private/tmp/voxy_app_r23_final` sha256 `570d1113103377735644d0c09594bd56992d53ab5b0c193bc437e8489f2a956b`
- Display refresh assumption: 120 Hz (period 8.3333 ms); strict target 8.33 ms
- Mode: windowed 1920x1080 profile (`--profile-scenario far-edit-race`, physical window; not offscreen).
- Runs: 3 (3 alternating A/B pairs)
- Presentation: requested `auto`; effective `fifo`
- Display/window: monitor `Monitor #10100` refresh 160 Hz, window 1920x1080 at (160, -2130) (requested via `--window-monitor refresh:160`)
- Provenance: Baseline/source: round-23 baseline commit is e242cb92 (round 22, committed 12:23:30). Evidence binary /private/tmp/voxy_app_r23_final sha256 570d1113103377735644d0c09594bd56992d53ab5b0c193bc437e8489f2a956b was built at 12:48:43 from e242cb92 + round-23 working-tree changes as of 12:48 (present-mode Poll/reporting, display/window-monitor placement, far-edit-race + cancellation tests, far-photoreal fast LOD, culling audit; render/far photoreal shaders last edited 12:37, terrain_window 12:32, app_tick/far_edit 12:48:39). Temp copy, not committed.
- Provenance: Later edits and final binary: after 12:48:43, concurrent agents changed physics/gameplay (12:54-13:01) and editor/rust_game debug (13:03); the app's window/mode/display helpers were moved to app_tick/present_pacing.rs (13:02) and present_pacing.rs/graphics_options.rs clippy fixes applied (13:07). Final rebuild is /private/tmp/voxy_app_r23_final2 sha256 c30b10cbd707474227ba85efec735925356288fbee27301ebbc9c036778e7a14 (13:11:31, target/release/voxy_app). It therefore differs from the evidence binary by more than the helper refactor + clippy: it also links the later physics/gameplay edits (editor edits do not link into voxy_app). Renderer/far-LOD/bodycam shader sources and terrain_window/far_edit logic are unchanged after the evidence build; far-LOD/bodycam paths are expected equivalent, and short final-binary confirmation runs were recorded (see final-binary-confirmation/): far-edit far-sync p99 51.52/max 58.92 ms vs far-async p99 11.65/max 12.87 ms (12 s, 1 pair); bodycam GPU p50 7.10/p95 12.10/p99 13.54 ms (frame p95 14.88/p99 18.99; fast: GPU p50 7.47/p95 11.86/p99 14.61, frame p95 14.88/p99 15.83), consistent with the main evidence within run noise.
- Provenance: Display/window placement: all round-23 runs used the secondary M27P6 display (3840x2160 @ 160 Hz; winit reports `Monitor #10100`), window 1920x1080 at (160, -2130), not the built-in 120 Hz main display. `--window-monitor refresh:160` creates the window hidden, probes winit positions until `current_monitor()` reports 160 Hz, resizes to 1920x1080 and only then shows it; each report records `display` and logs the move. Caveats: (a) a hidden window is briefly created on the default display before the move; (b) monitor names are generic (`Monitor #1010x`), so matching by refresh/size can pick the wrong monitor when two displays share that refresh/size; (c) the tool records the actual display in each report but does NOT fail if placement falls back to the default display — always verify `display.refresh_hz`/monitor in summary.json; all runs here report 160 Hz on `Monitor #10100`.
- Provenance: Old evidence dirs feature/optimization/far-edit/bodycam were captured earlier on the built-in 120 Hz main display (FIFO); do not compare their interval quanta directly with the 160 Hz secondary-display round-23 rows.
- Provenance: Command: --profile-scenario far-edit-race --arms far-async --pairs 3 --warmup 5 --seconds 25 (3 runs, FIFO on 160 Hz secondary display). Scenario issues a far-affecting corner-halo edit every tick and teleports the character one chunk (+X) at ticks 300 and 900, triggering two real terrain-window replacements; continuous edits keep a PendingFarRefresh in flight so the window request/publish cancels it. Every run: transitions=2, cancelled=2, stale_discarded 613-626, coalesced 1783-1784, edits 1801-1802, started 616-629, completed=0/uploads=0 (continuous edits keep intermediate builds stale), far_refresh stage max ~0.18 ms; frame p50 6.28 / p99 8.70 ms, max 15-42 ms.

## Strict 8.33 ms target status

The strict 8.33 ms target requires every presented interval to be below the 120 Hz refresh period (8.3333 ms). On a 120 Hz paced window the refresh quantum itself is 8.333 ms, so intervals cluster around 8.33 ms and any compositor/timer jitter exceeds 8.33 ms; strict pass is expected to fail unless the display runs faster than 120 Hz. Measured separately: median-cadence health (p50 ~8.33), p99/max and long-stall counts (>10/12/15/20/30 ms).

**Display pacing:** the profile report recorded a 160 Hz display (not 120 Hz); FIFO intervals are paced by that refresh quantum (6.2500 ms). The strict target remains the absolute 8.33 ms budget; compare against the recorded display, not the 120 Hz assumption.

| arm | strict pass | refresh budget pass | p50 ms | p95 ms | p99 ms | median max ms | worst max ms | >8.3333 ms | >8.33 ms | >10 ms | >12 ms | >15 ms | >20 ms | >30 ms | FPS |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| far-async | FAIL | FAIL | 6.278 | 8.499 | 8.696 | 41.717 | 42.469 | 476 | 481 | 10 | 7 | 2 | 1 | 1 | 159.48 |

## Near / far workload

- **far-async**: near_layers=2, near_quads=2395, resident_chunks=18, terrain_transitions=2
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20853, masked_cells=26697, source_generated=68, cache_hits=45, cache_misses=0

## Far edit-refresh workload (genuine far-affecting edits)

Per-arm totals across runs; `far_refresh` CPU stage is the foreground time spent polling/starting/uploading (async) or building (sync).

| arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | far_refresh stage max ms |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| far-async | no | 5404 | 1868 | 0 | 0 | 1859 | 6 | 5351 | 0.178 |

| run | arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | far_refresh max ms | foreground max ms | >12 ms | >20 ms |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| pair01-far-async | far-async | no | 1802 | 616 | 0 | 0 | 613 | 2 | 1784 | 0.178 | 14.988 | 5 | 0 |
| pair02-far-async | far-async | no | 1801 | 629 | 0 | 0 | 626 | 2 | 1784 | 0.178 | 41.717 | 7 | 1 |
| pair03-far-async | far-async | no | 1801 | 623 | 0 | 0 | 620 | 2 | 1783 | 0.176 | 42.469 | 95 | 17 |

## CPU preparation stages (median per-run p99 / max across runs)

### far-async

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0000 | 0.0674 | 0.1866 | 3988 |
| far_refresh | 0.0003 | 0.0617 | 0.1776 | 3988 |
| pose_admission | 0.0392 | 0.0620 | 0.7265 | 1499 |
| pose_caller_cpu | 0.0419 | 0.0616 | 0.4133 | 1499 |
| pose_family_certificate | 0.0391 | 0.0525 | 0.1061 | 1486 |
| pose_group_certificate | 0.3396 | 0.6895 | 0.7265 | 13 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.1728 | 1499 |
| pose_join_wall | 0.0000 | 0.0000 | 0.4995 | 1499 |
| pose_publication | 0.0002 | 0.1175 | 0.7705 | 3988 |
| pose_queue_writes | 0.0295 | 0.0754 | 0.1360 | 1499 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.1859 | 1499 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 2.9130 | 1499 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.3742 | 1499 |
| rebuild_poll | 0.0007 | 0.0014 | 0.0195 | 3988 |
| terrain_window | 0.0002 | 0.0005 | 11.3160 | 3988 |
| vegetation_sync | 0.0022 | 0.0041 | 0.0205 | 3988 |
| water | 0.0000 | 0.0005 | 1.2607 | 3988 |

Top preparation spikes (ms, CSV frame): f10=11.32, f11=11.08, f12=10.94, f1612=10.78, f1615=10.76, f1608=10.34

## Per-run results

| run | arm | frames | skipped | p50 | p95 | p99 | max | >8.3333 | >8.33 | >12 | >20 | FPS | transitions | near/far chunks |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| pair01-far-async | far-async | 3993 | 0 | 6.276 | 8.490 | 8.686 | 14.988 | 476 | 481 | 5 | 0 | 159.72 | 2 | 18/45 |
| pair02-far-async | far-async | 3987 | 0 | 6.278 | 8.499 | 8.696 | 41.717 | 469 | 472 | 7 | 1 | 159.48 | 2 | 18/45 |
| pair03-far-async | far-async | 3817 | 0 | 6.317 | 8.758 | 15.770 | 42.469 | 606 | 610 | 95 | 17 | 152.68 | 2 | 18/45 |

## GPU (delayed Metal timestamps; primary resident voxel pass)

- **far-async**: p50=1.363 ms, p95=3.723 ms, p99=5.112 ms, max=7.030 ms

## Notes / limitations

- Windowed run requires a real desktop window and physical GPU; headless CI cannot run this tool. Use `cargo test --locked -p voxy_render --lib metal_offscreen_...` for offscreen far/bodycam GPU checks.
- Presented intervals end at application present, include intervening skipped attempts, and are paced by the 120 Hz display/compositor; they are not display scanout timestamps and include compositor jitter.
- `render_cpu_ms` includes submission/presentation/acquire wait (median ~refresh period); it is not GPU execution time.
- GPU timestamps are delayed samples of the primary resident voxel pass only; vegetation stages are separate.
- Far edit refreshes run on a coalesced background worker; the main loop only polls and uploads the finished layer. Only edited chunks outside the near cutout columns trigger a refresh; near-cutout-only and neighbor-only invalidations are filtered to avoid a rebuild.
- `far-edit` scenario: an 11-tick (odd) burst every 120 ticks toggles stone/air at fixed positions in the four corner halo chunks at distance `terrain_radius + 1` (one chunk outside the near cutout in both X and Z), committing four far-affecting block edits per edit tick without invalidating near resident chunks.
- `far-edit-race` scenario: same corner-halo far edits issued every tick; the character is teleported one chunk (+X) at ticks 300 and 900 to trigger two real terrain-window replacements while continuous edits keep a `PendingFarRefresh` in flight. The window request cancels it via `cancel_pending_far_refresh` (the same call terrain request/publish makes), so `cancelled > 0` is stress-verified; continuous dirty edits keep intermediate builds stale (completed/uploads may stay 0).
- `far-sync` arm forces synchronous main-loop far rebuilds (`--far-refresh-sync`) as the A/B baseline; `far-async` uses the coalesced `PendingFarRefresh` worker.

