# Windowed 1920x1080 frame-budget stress (far LOD + layered near)

- Generated: 2026-12-16 13:36:37 (local)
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
- Provenance: Final-binary confirmation pair on the secondary M27P6 160 Hz display: --profile-scenario far-edit --arms bodycam,bodycam-fast --pairs 1 --warmup 4 --seconds 10 with /private/tmp/voxy_app_r23_final2 sha256 c30b10cbd707474227ba85efec735925356288fbee27301ebbc9c036778e7a14. Short 10 s run: bodycam p50 8.35 / p95 14.88 / p99 18.99 ms, GPU p50 7.10 / p95 12.10 / p99 13.54 ms; bodycam-fast p50 8.51 / p95 14.88 / p99 15.83 ms, GPU p50 7.47 / p95 11.86 / p99 14.61 ms (frame p95 14.88 / p99 15.83). Consistent with the 5-pair bodycam-lod-ab evidence within run noise; confirms the fast LOD path still runs on the final binary.

## Strict 8.33 ms target status

The strict 8.33 ms target requires every presented interval to be below the 120 Hz refresh period (8.3333 ms). On a 120 Hz paced window the refresh quantum itself is 8.333 ms, so intervals cluster around 8.33 ms and any compositor/timer jitter exceeds 8.33 ms; strict pass is expected to fail unless the display runs faster than 120 Hz. Measured separately: median-cadence health (p50 ~8.33), p99/max and long-stall counts (>10/12/15/20/30 ms).

**Display pacing:** the profile report recorded a 160 Hz display (not 120 Hz); FIFO intervals are paced by that refresh quantum (6.2500 ms). The strict target remains the absolute 8.33 ms budget; compare against the recorded display, not the 120 Hz assumption.

| arm | strict pass | refresh budget pass | p50 ms | p95 ms | p99 ms | median max ms | worst max ms | >8.3333 ms | >8.33 ms | >10 ms | >12 ms | >15 ms | >20 ms | >30 ms | FPS |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bodycam | FAIL | FAIL | 8.346 | 14.883 | 18.985 | 21.584 | 21.584 | 575 | 576 | 430 | 317 | 38 | 11 | 0 | 114.40 |
| bodycam-fast | FAIL | FAIL | 8.515 | 14.885 | 15.832 | 21.532 | 21.532 | 576 | 577 | 481 | 378 | 41 | 8 | 0 | 108.85 |

## A/B comparison: bodycam vs bodycam-fast (medians across runs)

- A: `bodycam`
- B: `bodycam-fast`

| metric | A | B | delta | change % |
|---|---:|---:|---:|---:|
| p50_ms | 8.346 | 8.515 | +0.168 | +2.02% |
| p95_ms | 14.883 | 14.885 | +0.002 | +0.01% |
| p99_ms | 18.985 | 15.832 | -3.153 | -16.61% |
| max_ms | 21.584 | 21.532 | -0.052 | -0.24% |
| mean_presented_fps | 114.396 | 108.852 | -5.544 | -4.85% |
| misses_over_refresh | 575.000 | 576.000 | +1.000 | +0.17% |
| misses_over_strict | 576.000 | 577.000 | +1.000 | +0.17% |
| over_10ms | 430.000 | 481.000 | +51.000 | +11.86% |
| over_12ms | 317.000 | 378.000 | +61.000 | +19.24% |
| over_15ms | 38.000 | 41.000 | +3.000 | +7.89% |
| over_20ms | 11.000 | 8.000 | -3.000 | -27.27% |
| over_30ms | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_stage_max_ms | 0.340 | 0.343 | +0.002 | +0.73% |
| far_refresh_edits_total | 78.000 | 78.000 | +0.000 | +0.00% |
| far_refresh_started_total | 34.000 | 32.000 | -2.000 | -5.88% |
| far_refresh_completed_total | 7.000 | 7.000 | +0.000 | +0.00% |
| far_refresh_uploads_total | 6.000 | 6.000 | +0.000 | +0.00% |
| far_refresh_stale_total | 26.000 | 24.000 | -2.000 | -7.69% |
| far_refresh_cancelled_total | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_coalesced_total | 69.000 | 70.000 | +1.000 | +1.45% |

## Near / far workload

- **bodycam**: near_layers=2, near_quads=2000, resident_chunks=18, terrain_transitions=0
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20446, masked_cells=27822, source_generated=181, cache_hits=45, cache_misses=0
- **bodycam-fast**: near_layers=2, near_quads=2000, resident_chunks=18, terrain_transitions=0
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20446, masked_cells=27822, source_generated=181, cache_hits=21, cache_misses=24

## Far edit-refresh workload (genuine far-affecting edits)

Per-arm totals across runs; `far_refresh` CPU stage is the foreground time spent polling/starting/uploading (async) or building (sync).

| arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | far_refresh stage max ms |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| bodycam | no | 78 | 34 | 7 | 6 | 26 | 0 | 69 | 0.340 |
| bodycam-fast | no | 78 | 32 | 7 | 6 | 24 | 0 | 70 | 0.343 |

| run | arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | far_refresh max ms | foreground max ms | >12 ms | >20 ms |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| pair01-bodycam | bodycam | no | 78 | 34 | 7 | 6 | 26 | 0 | 69 | 0.340 | 21.584 | 317 | 11 |
| pair01-bodycam-fast | bodycam-fast | no | 78 | 32 | 7 | 6 | 24 | 0 | 70 | 0.343 | 21.532 | 378 | 8 |

## CPU preparation stages (median per-run p99 / max across runs)

### bodycam

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0487 | 0.0665 | 0.0921 | 1145 |
| far_refresh | 0.0004 | 0.0502 | 0.3401 | 1145 |
| pose_admission | 0.0415 | 0.0523 | 0.0553 | 599 |
| pose_caller_cpu | 0.0441 | 0.0556 | 0.0590 | 599 |
| pose_family_certificate | 0.0415 | 0.0523 | 0.0553 | 599 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 599 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 599 |
| pose_publication | 0.0641 | 0.1097 | 0.1344 | 1145 |
| pose_queue_writes | 0.0251 | 0.0702 | 0.0840 | 599 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 599 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 599 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 599 |
| rebuild_poll | 0.0009 | 0.0015 | 0.0021 | 1145 |
| terrain_window | 0.0002 | 0.0006 | 0.0011 | 1145 |
| vegetation_sync | 0.0023 | 0.0043 | 0.0093 | 1145 |
| water | 0.0000 | 0.0006 | 0.0010 | 1145 |

Top preparation spikes (ms, CSV frame): f942=0.35, f479=0.29, f713=0.29

### bodycam-fast

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0495 | 0.0733 | 0.0989 | 1090 |
| far_refresh | 0.0004 | 0.0457 | 0.3426 | 1090 |
| pose_admission | 0.0409 | 0.0565 | 0.1041 | 599 |
| pose_caller_cpu | 0.0435 | 0.0614 | 0.1072 | 599 |
| pose_family_certificate | 0.0409 | 0.0565 | 0.1041 | 599 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 599 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 599 |
| pose_publication | 0.0633 | 0.1000 | 0.1623 | 1090 |
| pose_queue_writes | 0.0228 | 0.0539 | 0.1076 | 599 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 599 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 599 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 599 |
| rebuild_poll | 0.0009 | 0.0019 | 0.0106 | 1090 |
| terrain_window | 0.0002 | 0.0008 | 0.0013 | 1090 |
| vegetation_sync | 0.0021 | 0.0050 | 0.0133 | 1090 |
| water | 0.0001 | 0.0006 | 0.0010 | 1090 |

Top preparation spikes (ms, CSV frame): f681=0.35, f259=0.35, f901=0.26

## Per-run results

| run | arm | frames | skipped | p50 | p95 | p99 | max | >8.3333 | >8.33 | >12 | >20 | FPS | transitions | near/far chunks |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| pair01-bodycam | bodycam | 1144 | 0 | 8.346 | 14.883 | 18.985 | 21.584 | 575 | 576 | 317 | 11 | 114.40 | 0 | 18/45 |
| pair01-bodycam-fast | bodycam-fast | 1089 | 0 | 8.515 | 14.885 | 15.832 | 21.532 | 576 | 577 | 378 | 8 | 108.85 | 0 | 18/45 |

## GPU (delayed Metal timestamps; primary resident voxel pass)

- **bodycam**: p50=7.103 ms, p95=12.103 ms, p99=13.544 ms, max=15.513 ms
- **bodycam-fast**: p50=7.471 ms, p95=11.856 ms, p99=14.611 ms, max=20.063 ms

## Notes / limitations

- Windowed run requires a real desktop window and physical GPU; headless CI cannot run this tool. Use `cargo test --locked -p voxy_render --lib metal_offscreen_...` for offscreen far/bodycam GPU checks.
- Presented intervals end at application present, include intervening skipped attempts, and are paced by the 120 Hz display/compositor; they are not display scanout timestamps and include compositor jitter.
- `render_cpu_ms` includes submission/presentation/acquire wait (median ~refresh period); it is not GPU execution time.
- GPU timestamps are delayed samples of the primary resident voxel pass only; vegetation stages are separate.
- Far edit refreshes run on a coalesced background worker; the main loop only polls and uploads the finished layer. Only edited chunks outside the near cutout columns trigger a refresh; near-cutout-only and neighbor-only invalidations are filtered to avoid a rebuild.
- `far-edit` scenario: an 11-tick (odd) burst every 120 ticks toggles stone/air at fixed positions in the four corner halo chunks at distance `terrain_radius + 1` (one chunk outside the near cutout in both X and Z), committing four far-affecting block edits per edit tick without invalidating near resident chunks.
- `far-sync` arm forces synchronous main-loop far rebuilds (`--far-refresh-sync`) as the A/B baseline; `far-async` uses the coalesced `PendingFarRefresh` worker.
- Bodycam arm requires `--profile-scenario far-edit` and adds `--bodycam` (photoreal HDR pass with the far photoreal shader + CMOS/ISP post). When GPU timestamp samples are present in a bodycam run they come from the HDR photoreal scene pass timestamp slot (pre-CMOS/ISP post), while the profile's generic `gpu_scope` label still reads 'primary resident voxel pass only'; frame intervals/CPU stages remain the foreground metrics.
- `bodycam-fast` adds `--far-photoreal-fast` (far-detail LOD: single-octave macro/fine noise and one-octave normal gradient; disables mineral stain, micro noise, specular AA and puddle/water ripples; 2-step dust instead of 8; palette, puddle mask/porous wetness, wet clearcoat, sky reflection, flashlight and fog stay shared). Default `bodycam` keeps full multi-octave detail, specular AA, ripples and 8-step dust.
- In far-edit arms `far-sync` produces fewer presented intervals because every edit burst stalls frames; compare p99/max and long-stall counts/FPS rather than raw >8.33 ms miss totals alone.

