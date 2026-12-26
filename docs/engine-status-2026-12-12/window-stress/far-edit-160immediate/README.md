# Windowed 1920x1080 frame-budget stress (far LOD + layered near)

- Generated: 2026-12-16 13:02:35 (local)
- Host: macOS-27.3-arm64-arm-64bit-Mach-O (arm64)
- App: `/private/tmp/voxy_app_r23_final` sha256 `570d1113103377735644d0c09594bd56992d53ab5b0c193bc437e8489f2a956b`
- Display refresh assumption: 120 Hz (period 8.3333 ms); strict target 8.33 ms
- Mode: windowed 1920x1080 profile (`--profile-scenario far-edit`, physical window; not offscreen).
- Runs: 6 (3 alternating A/B pairs)
- Presentation: requested `immediate`; effective `immediate`
- Display/window: monitor `Monitor #10100` refresh 160 Hz, window 1920x1080 at (160, -2130) (requested via `--window-monitor refresh:160`)
- Provenance: Baseline/source: round-23 baseline commit is e242cb92 (round 22, committed 12:23:30). Evidence binary /private/tmp/voxy_app_r23_final sha256 570d1113103377735644d0c09594bd56992d53ab5b0c193bc437e8489f2a956b was built at 12:48:43 from e242cb92 + round-23 working-tree changes as of 12:48 (present-mode Poll/reporting, display/window-monitor placement, far-edit-race + cancellation tests, far-photoreal fast LOD, culling audit; render/far photoreal shaders last edited 12:37, terrain_window 12:32, app_tick/far_edit 12:48:39). Temp copy, not committed.
- Provenance: Later edits and final binary: after 12:48:43, concurrent agents changed physics/gameplay (12:54-13:01) and editor/rust_game debug (13:03); the app's window/mode/display helpers were moved to app_tick/present_pacing.rs (13:02) and present_pacing.rs/graphics_options.rs clippy fixes applied (13:07). Final rebuild is /private/tmp/voxy_app_r23_final2 sha256 c30b10cbd707474227ba85efec735925356288fbee27301ebbc9c036778e7a14 (13:11:31, target/release/voxy_app). It therefore differs from the evidence binary by more than the helper refactor + clippy: it also links the later physics/gameplay edits (editor edits do not link into voxy_app). Renderer/far-LOD/bodycam shader sources and terrain_window/far_edit logic are unchanged after the evidence build; far-LOD/bodycam paths are expected equivalent, and short final-binary confirmation runs were recorded (see final-binary-confirmation/): far-edit far-sync p99 51.52/max 58.92 ms vs far-async p99 11.65/max 12.87 ms (12 s, 1 pair); bodycam GPU p50 7.10/p95 12.10/p99 13.54 ms (frame p95 14.88/p99 18.99; fast: GPU p50 7.47/p95 11.86/p99 14.61, frame p95 14.88/p99 15.83), consistent with the main evidence within run noise.
- Provenance: Display/window placement: all round-23 runs used the secondary M27P6 display (3840x2160 @ 160 Hz; winit reports `Monitor #10100`), window 1920x1080 at (160, -2130), not the built-in 120 Hz main display. `--window-monitor refresh:160` creates the window hidden, probes winit positions until `current_monitor()` reports 160 Hz, resizes to 1920x1080 and only then shows it; each report records `display` and logs the move. Caveats: (a) a hidden window is briefly created on the default display before the move; (b) monitor names are generic (`Monitor #1010x`), so matching by refresh/size can pick the wrong monitor when two displays share that refresh/size; (c) the tool records the actual display in each report but does NOT fail if placement falls back to the default display — always verify `display.refresh_hz`/monitor in summary.json; all runs here report 160 Hz on `Monitor #10100`.
- Provenance: Old evidence dirs feature/optimization/far-edit/bodycam were captured earlier on the built-in 120 Hz main display (FIFO); do not compare their interval quanta directly with the 160 Hz secondary-display round-23 rows.
- Provenance: Command: --profile-scenario far-edit --present-mode immediate --arms far-sync,far-async --pairs 3 --warmup 5 --seconds 20 (6 runs, immediate on 160 Hz secondary display). far-sync p99 53.96 ms (synchronous far rebuilds stall); far-async p99 14.71 ms / median max 16.66 ms / ~589 intervals >12 ms per run, worse than FIFO far-edit: immediate uncapped polling + far refresh/upload jitter produces bursty frames.

## Strict 8.33 ms target status

The strict 8.33 ms target requires every presented interval to be below the 120 Hz refresh period (8.3333 ms). On a 120 Hz paced window the refresh quantum itself is 8.333 ms, so intervals cluster around 8.33 ms and any compositor/timer jitter exceeds 8.33 ms; strict pass is expected to fail unless the display runs faster than 120 Hz. Measured separately: median-cadence health (p50 ~8.33), p99/max and long-stall counts (>10/12/15/20/30 ms).

**Display pacing:** the profile report recorded a 160 Hz display (not 120 Hz); FIFO intervals are paced by that refresh quantum (6.2500 ms). The strict target remains the absolute 8.33 ms budget; compare against the recorded display, not the 120 Hz assumption.

**Non-vsync presentation:** at least one arm ran with effective `immediate`/`mailbox`; intervals are no longer quantized by the 120 Hz vsync/compositor quantum and may exceed the display refresh (tearing / uncapped pacing). The strict <=8.33 ms target then measures application frame cost, not display scanout; intervals still end at application present and are not scanout timestamps. A FIFO run remains the display-paced evidence.

| arm | strict pass | refresh budget pass | p50 ms | p95 ms | p99 ms | median max ms | worst max ms | >8.3333 ms | >8.33 ms | >10 ms | >12 ms | >15 ms | >20 ms | >30 ms | FPS |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| far-sync | FAIL | FAIL | 6.284 | 12.808 | 53.959 | 56.344 | 72.822 | 821 | 822 | 708 | 550 | 55 | 51 | 45 | 144.75 |
| far-async | FAIL | FAIL | 5.965 | 12.233 | 14.709 | 16.658 | 32.438 | 847 | 850 | 746 | 589 | 4 | 0 | 0 | 161.06 |

## A/B comparison: far-sync vs far-async (medians across runs)

- A: `far-sync`
- B: `far-async`

| metric | A | B | delta | change % |
|---|---:|---:|---:|---:|
| p50_ms | 6.284 | 5.965 | -0.319 | -5.07% |
| p95_ms | 12.808 | 12.233 | -0.574 | -4.48% |
| p99_ms | 53.959 | 14.709 | -39.250 | -72.74% |
| max_ms | 56.344 | 16.658 | -39.686 | -70.43% |
| mean_presented_fps | 144.750 | 161.063 | +16.313 | +11.27% |
| misses_over_refresh | 821.000 | 847.000 | +26.000 | +3.17% |
| misses_over_strict | 822.000 | 850.000 | +28.000 | +3.41% |
| over_10ms | 708.000 | 746.000 | +38.000 | +5.37% |
| over_12ms | 550.000 | 589.000 | +39.000 | +7.09% |
| over_15ms | 55.000 | 4.000 | -51.000 | -92.73% |
| over_20ms | 51.000 | 0.000 | -51.000 | -100.00% |
| over_30ms | 45.000 | 0.000 | -45.000 | -100.00% |
| far_refresh_stage_max_ms | 59.935 | 4.402 | -55.534 | -92.66% |
| far_refresh_edits_total | 426.000 | 426.000 | +0.000 | +0.00% |
| far_refresh_started_total | 173.000 | 176.000 | +3.000 | +1.73% |
| far_refresh_completed_total | 173.000 | 39.000 | -134.000 | -77.46% |
| far_refresh_uploads_total | 114.000 | 36.000 | -78.000 | -68.42% |
| far_refresh_stale_total | 0.000 | 137.000 | +137.000 | n/a |
| far_refresh_cancelled_total | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_coalesced_total | 0.000 | 380.000 | +380.000 | n/a |

## Near / far workload

- **far-sync**: near_layers=2, near_quads=2000, resident_chunks=18, terrain_transitions=0
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20446, masked_cells=27822, source_generated=181, cache_hits=21, cache_misses=24
- **far-async**: near_layers=2, near_quads=2000, resident_chunks=18, terrain_transitions=0
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20446, masked_cells=27822, source_generated=181, cache_hits=45, cache_misses=0

## Far edit-refresh workload (genuine far-affecting edits)

Per-arm totals across runs; `far_refresh` CPU stage is the foreground time spent polling/starting/uploading (async) or building (sync).

| arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | far_refresh stage max ms |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| far-sync | yes | 426 | 173 | 173 | 114 | 0 | 0 | 0 | 59.935 |
| far-async | no | 426 | 176 | 39 | 36 | 137 | 0 | 380 | 4.402 |

| run | arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | far_refresh max ms | foreground max ms | >12 ms | >20 ms |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| pair01-far-sync | far-sync | yes | 142 | 54 | 54 | 36 | 0 | 0 | 0 | 59.935 | 72.822 | 583 | 54 |
| pair01-far-async | far-async | no | 142 | 54 | 13 | 12 | 41 | 0 | 124 | 0.276 | 16.658 | 478 | 0 |
| pair02-far-async | far-async | no | 142 | 61 | 13 | 12 | 48 | 0 | 127 | 0.320 | 15.659 | 589 | 0 |
| pair02-far-sync | far-sync | yes | 142 | 57 | 57 | 46 | 0 | 0 | 0 | 55.094 | 56.344 | 550 | 46 |
| pair03-far-sync | far-sync | yes | 142 | 62 | 62 | 32 | 0 | 0 | 0 | 55.279 | 55.886 | 411 | 51 |
| pair03-far-async | far-async | no | 142 | 61 | 13 | 12 | 48 | 0 | 129 | 4.402 | 32.438 | 635 | 13 |

## CPU preparation stages (median per-run p99 / max across runs)

### far-sync

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0000 | 0.1280 | 0.1910 | 2896 |
| far_refresh | 0.0003 | 53.1445 | 59.9352 | 2896 |
| pose_admission | 0.0402 | 0.0537 | 0.0703 | 1109 |
| pose_caller_cpu | 0.0428 | 0.0563 | 0.0730 | 1109 |
| pose_family_certificate | 0.0402 | 0.0537 | 0.0703 | 1109 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 1109 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 1109 |
| pose_publication | 0.0002 | 0.1216 | 2.1409 | 2896 |
| pose_queue_writes | 0.0364 | 0.0799 | 2.0944 | 1109 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 1109 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 1109 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 1109 |
| rebuild_poll | 0.0008 | 0.0016 | 0.0145 | 2896 |
| terrain_window | 0.0002 | 0.0005 | 0.0084 | 2896 |
| vegetation_sync | 0.0020 | 0.0036 | 0.0239 | 2896 |
| water | 0.0000 | 0.0005 | 0.0070 | 2896 |

Top preparation spikes (ms, CSV frame): f676=59.94, f675=57.80, f434=56.58, f1589=55.29, f1316=55.10, f1015=54.94

### far-async

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0000 | 0.0645 | 0.1768 | 3222 |
| far_refresh | 0.0003 | 0.0414 | 4.4016 | 3222 |
| pose_admission | 0.0401 | 0.0532 | 0.3717 | 1200 |
| pose_caller_cpu | 0.0429 | 0.0573 | 0.1513 | 1200 |
| pose_family_certificate | 0.0401 | 0.0532 | 0.3717 | 1200 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 1200 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 1200 |
| pose_publication | 0.0002 | 0.1210 | 2.2488 | 3222 |
| pose_queue_writes | 0.0336 | 0.0800 | 2.1961 | 1200 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 1200 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 1200 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 1200 |
| rebuild_poll | 0.0007 | 0.0015 | 0.0274 | 3222 |
| terrain_window | 0.0002 | 0.0005 | 0.0016 | 3222 |
| vegetation_sync | 0.0016 | 0.0034 | 0.1096 | 3222 |
| water | 0.0000 | 0.0005 | 0.0009 | 3222 |

Top preparation spikes (ms, CSV frame): f120=4.41, f830=0.33, f729=0.32, f1477=0.29, f1808=0.28, f1048=0.28

## Per-run results

| run | arm | frames | skipped | p50 | p95 | p99 | max | >8.3333 | >8.33 | >12 | >20 | FPS | transitions | near/far chunks |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| pair01-far-sync | far-sync | 2751 | 0 | 6.552 | 12.808 | 53.959 | 72.822 | 821 | 822 | 583 | 54 | 137.55 | 0 | 18/45 |
| pair01-far-async | far-async | 3221 | 0 | 5.965 | 12.233 | 14.543 | 16.658 | 843 | 843 | 478 | 0 | 161.06 | 0 | 18/45 |
| pair02-far-async | far-async | 3231 | 0 | 5.136 | 13.624 | 14.709 | 15.659 | 930 | 931 | 589 | 0 | 161.50 | 0 | 18/45 |
| pair02-far-sync | far-sync | 2903 | 0 | 5.263 | 13.716 | 54.563 | 56.344 | 841 | 841 | 550 | 46 | 145.15 | 0 | 18/45 |
| pair03-far-sync | far-sync | 2895 | 0 | 6.284 | 12.139 | 37.253 | 55.886 | 760 | 760 | 411 | 51 | 144.75 | 0 | 18/45 |
| pair03-far-async | far-async | 3097 | 0 | 6.301 | 12.227 | 14.768 | 32.438 | 847 | 850 | 635 | 13 | 154.85 | 0 | 18/45 |

## GPU (delayed Metal timestamps; primary resident voxel pass)

- **far-sync**: p50=1.289 ms, p95=4.141 ms, p99=5.252 ms, max=8.124 ms
- **far-async**: p50=1.463 ms, p95=4.078 ms, p99=5.005 ms, max=5.716 ms

## Notes / limitations

- Windowed run requires a real desktop window and physical GPU; headless CI cannot run this tool. Use `cargo test --locked -p voxy_render --lib metal_offscreen_...` for offscreen far/bodycam GPU checks.
- Presented intervals end at application present, include intervening skipped attempts, and are paced by the 120 Hz display/compositor; they are not display scanout timestamps and include compositor jitter.
- `render_cpu_ms` includes submission/presentation/acquire wait (median ~refresh period); it is not GPU execution time.
- GPU timestamps are delayed samples of the primary resident voxel pass only; vegetation stages are separate.
- Far edit refreshes run on a coalesced background worker; the main loop only polls and uploads the finished layer. Only edited chunks outside the near cutout columns trigger a refresh; near-cutout-only and neighbor-only invalidations are filtered to avoid a rebuild.
- `far-edit` scenario: an 11-tick (odd) burst every 120 ticks toggles stone/air at fixed positions in the four corner halo chunks at distance `terrain_radius + 1` (one chunk outside the near cutout in both X and Z), committing four far-affecting block edits per edit tick without invalidating near resident chunks.
- `far-sync` arm forces synchronous main-loop far rebuilds (`--far-refresh-sync`) as the A/B baseline; `far-async` uses the coalesced `PendingFarRefresh` worker.
- In far-edit arms `far-sync` produces fewer presented intervals because every edit burst stalls frames; compare p99/max and long-stall counts/FPS rather than raw >8.33 ms miss totals alone.
- Non-vsync arms (`immediate`/`mailbox` effective) bypass the swapchain display-sync wait; expect tearing/uncapped pacing (FPS above the display refresh), not scanout-verified frames. `--present-mode mailbox` falls back to FIFO on Metal (Mailbox is not advertised); `immediate` is available via `CAMetalLayer.displaySyncEnabled = false`.

