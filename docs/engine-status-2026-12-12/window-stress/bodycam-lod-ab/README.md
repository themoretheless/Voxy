# Windowed 1920x1080 frame-budget stress (far LOD + layered near)

- Generated: 2026-12-16 13:07:07 (local)
- Host: macOS-27.3-arm64-arm-64bit-Mach-O (arm64)
- App: `/private/tmp/voxy_app_r23_final` sha256 `570d1113103377735644d0c09594bd56992d53ab5b0c193bc437e8489f2a956b`
- Display refresh assumption: 120 Hz (period 8.3333 ms); strict target 8.33 ms
- Mode: windowed 1920x1080 profile (`--profile-scenario far-edit`, physical window; not offscreen).
- Runs: 10 (5 alternating A/B pairs)
- Presentation: requested `auto`; effective `fifo`
- Display/window: monitor `Monitor #10100` refresh 160 Hz, window 1920x1080 at (160, -2130) (requested via `--window-monitor refresh:160`)
- Provenance: Baseline/source: round-23 baseline commit is e242cb92 (round 22, committed 12:23:30). Evidence binary /private/tmp/voxy_app_r23_final sha256 570d1113103377735644d0c09594bd56992d53ab5b0c193bc437e8489f2a956b was built at 12:48:43 from e242cb92 + round-23 working-tree changes as of 12:48 (present-mode Poll/reporting, display/window-monitor placement, far-edit-race + cancellation tests, far-photoreal fast LOD, culling audit; render/far photoreal shaders last edited 12:37, terrain_window 12:32, app_tick/far_edit 12:48:39). Temp copy, not committed.
- Provenance: Later edits and final binary: after 12:48:43, concurrent agents changed physics/gameplay (12:54-13:01) and editor/rust_game debug (13:03); the app's window/mode/display helpers were moved to app_tick/present_pacing.rs (13:02) and present_pacing.rs/graphics_options.rs clippy fixes applied (13:07). Final rebuild is /private/tmp/voxy_app_r23_final2 sha256 c30b10cbd707474227ba85efec735925356288fbee27301ebbc9c036778e7a14 (13:11:31, target/release/voxy_app). It therefore differs from the evidence binary by more than the helper refactor + clippy: it also links the later physics/gameplay edits (editor edits do not link into voxy_app). Renderer/far-LOD/bodycam shader sources and terrain_window/far_edit logic are unchanged after the evidence build; far-LOD/bodycam paths are expected equivalent, and short final-binary confirmation runs were recorded (see final-binary-confirmation/): far-edit far-sync p99 51.52/max 58.92 ms vs far-async p99 11.65/max 12.87 ms (12 s, 1 pair); bodycam GPU p50 7.10/p95 12.10/p99 13.54 ms (frame p95 14.88/p99 18.99; fast: GPU p50 7.47/p95 11.86/p99 14.61, frame p95 14.88/p99 15.83), consistent with the main evidence within run noise.
- Provenance: Display/window placement: all round-23 runs used the secondary M27P6 display (3840x2160 @ 160 Hz; winit reports `Monitor #10100`), window 1920x1080 at (160, -2130), not the built-in 120 Hz main display. `--window-monitor refresh:160` creates the window hidden, probes winit positions until `current_monitor()` reports 160 Hz, resizes to 1920x1080 and only then shows it; each report records `display` and logs the move. Caveats: (a) a hidden window is briefly created on the default display before the move; (b) monitor names are generic (`Monitor #1010x`), so matching by refresh/size can pick the wrong monitor when two displays share that refresh/size; (c) the tool records the actual display in each report but does NOT fail if placement falls back to the default display — always verify `display.refresh_hz`/monitor in summary.json; all runs here report 160 Hz on `Monitor #10100`.
- Provenance: Old evidence dirs feature/optimization/far-edit/bodycam were captured earlier on the built-in 120 Hz main display (FIFO); do not compare their interval quanta directly with the 160 Hz secondary-display round-23 rows.
- Provenance: Command: --profile-scenario far-edit --arms bodycam,bodycam-fast --pairs 5 --warmup 4 --seconds 15 (10 runs, FIFO on 160 Hz secondary display). bodycam = full far photoreal detail; bodycam-fast adds --far-photoreal-fast: single-octave macro/fine noise and one-octave normal gradient; disables mineral stain, micro noise, specular AA and puddle/water ripples; 2-step dust instead of 8; palette, puddle mask/porous wetness, wet clearcoat, sky reflection, flashlight and fog stay shared. Visual comparison: Metal 1920x1080 far fast/full differs on 406,734 pixels with mean absolute RGB delta 0.02244 (all 438,482 far pixels lit); fast is lower-detail, not pixel-identical.

## Strict 8.33 ms target status

The strict 8.33 ms target requires every presented interval to be below the 120 Hz refresh period (8.3333 ms). On a 120 Hz paced window the refresh quantum itself is 8.333 ms, so intervals cluster around 8.33 ms and any compositor/timer jitter exceeds 8.33 ms; strict pass is expected to fail unless the display runs faster than 120 Hz. Measured separately: median-cadence health (p50 ~8.33), p99/max and long-stall counts (>10/12/15/20/30 ms).

**Display pacing:** the profile report recorded a 160 Hz display (not 120 Hz); FIFO intervals are paced by that refresh quantum (6.2500 ms). The strict target remains the absolute 8.33 ms budget; compare against the recorded display, not the 120 Hz assumption.

| arm | strict pass | refresh budget pass | p50 ms | p95 ms | p99 ms | median max ms | worst max ms | >8.3333 ms | >8.33 ms | >10 ms | >12 ms | >15 ms | >20 ms | >30 ms | FPS |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bodycam | FAIL | FAIL | 8.408 | 15.118 | 18.748 | 21.520 | 25.492 | 849 | 850 | 576 | 451 | 116 | 14 | 0 | 109.30 |
| bodycam-fast | FAIL | FAIL | 8.375 | 15.255 | 18.893 | 47.823 | 100.229 | 784 | 784 | 580 | 468 | 230 | 16 | 1 | 108.67 |

## A/B comparison: bodycam vs bodycam-fast (medians across runs)

- A: `bodycam`
- B: `bodycam-fast`

| metric | A | B | delta | change % |
|---|---:|---:|---:|---:|
| p50_ms | 8.408 | 8.375 | -0.034 | -0.40% |
| p95_ms | 15.118 | 15.255 | +0.137 | +0.91% |
| p99_ms | 18.748 | 18.893 | +0.145 | +0.77% |
| max_ms | 21.520 | 47.823 | +26.302 | +122.22% |
| mean_presented_fps | 109.297 | 108.670 | -0.627 | -0.57% |
| misses_over_refresh | 849.000 | 784.000 | -65.000 | -7.66% |
| misses_over_strict | 850.000 | 784.000 | -66.000 | -7.76% |
| over_10ms | 576.000 | 580.000 | +4.000 | +0.69% |
| over_12ms | 451.000 | 468.000 | +17.000 | +3.77% |
| over_15ms | 116.000 | 230.000 | +114.000 | +98.28% |
| over_20ms | 14.000 | 16.000 | +2.000 | +14.29% |
| over_30ms | 0.000 | 1.000 | +1.000 | n/a |
| far_refresh_stage_max_ms | 0.509 | 8.178 | +7.669 | +1506.14% |
| far_refresh_edits_total | 545.000 | 545.000 | +0.000 | +0.00% |
| far_refresh_started_total | 212.000 | 217.000 | +5.000 | +2.36% |
| far_refresh_completed_total | 50.000 | 50.000 | +0.000 | +0.00% |
| far_refresh_uploads_total | 45.000 | 45.000 | +0.000 | +0.00% |
| far_refresh_stale_total | 162.000 | 167.000 | +5.000 | +3.09% |
| far_refresh_cancelled_total | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_coalesced_total | 491.000 | 485.000 | -6.000 | -1.22% |

## Near / far workload

- **bodycam**: near_layers=2, near_quads=2000, resident_chunks=18, terrain_transitions=0
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20470, masked_cells=27825, source_generated=181, cache_hits=21, cache_misses=24
- **bodycam-fast**: near_layers=2, near_quads=2000, resident_chunks=18, terrain_transitions=0
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20470, masked_cells=27825, source_generated=181, cache_hits=45, cache_misses=0

## Far edit-refresh workload (genuine far-affecting edits)

Per-arm totals across runs; `far_refresh` CPU stage is the foreground time spent polling/starting/uploading (async) or building (sync).

| arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | far_refresh stage max ms |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| bodycam | no | 545 | 212 | 50 | 45 | 162 | 0 | 491 | 0.509 |
| bodycam-fast | no | 545 | 217 | 50 | 45 | 167 | 0 | 485 | 8.178 |

| run | arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | far_refresh max ms | foreground max ms | >12 ms | >20 ms |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| pair01-bodycam | bodycam | no | 109 | 42 | 10 | 9 | 32 | 0 | 98 | 0.509 | 21.253 | 426 | 5 |
| pair01-bodycam-fast | bodycam-fast | no | 109 | 47 | 10 | 9 | 37 | 0 | 99 | 0.348 | 47.823 | 437 | 5 |
| pair02-bodycam-fast | bodycam-fast | no | 109 | 41 | 10 | 9 | 31 | 0 | 94 | 0.405 | 21.377 | 411 | 6 |
| pair02-bodycam | bodycam | no | 109 | 37 | 10 | 9 | 27 | 0 | 98 | 0.497 | 22.364 | 451 | 14 |
| pair03-bodycam | bodycam | no | 109 | 45 | 10 | 9 | 35 | 0 | 99 | 0.307 | 25.492 | 513 | 65 |
| pair03-bodycam-fast | bodycam-fast | no | 109 | 46 | 10 | 9 | 36 | 0 | 98 | 0.467 | 21.569 | 588 | 16 |
| pair04-bodycam-fast | bodycam-fast | no | 109 | 42 | 10 | 9 | 32 | 0 | 95 | 8.178 | 100.229 | 468 | 94 |
| pair04-bodycam | bodycam | no | 109 | 43 | 10 | 9 | 33 | 0 | 98 | 0.334 | 21.520 | 549 | 14 |
| pair05-bodycam | bodycam | no | 109 | 45 | 10 | 9 | 35 | 0 | 98 | 0.366 | 21.409 | 428 | 9 |
| pair05-bodycam-fast | bodycam-fast | no | 109 | 41 | 10 | 9 | 31 | 0 | 99 | 4.059 | 86.733 | 525 | 72 |

## CPU preparation stages (median per-run p99 / max across runs)

### bodycam

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0484 | 0.0703 | 0.1668 | 1640 |
| far_refresh | 0.0003 | 0.0443 | 0.5092 | 1640 |
| pose_admission | 0.0407 | 0.0551 | 0.1290 | 900 |
| pose_caller_cpu | 0.0434 | 0.0587 | 0.1197 | 900 |
| pose_family_certificate | 0.0407 | 0.0551 | 0.1290 | 900 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 900 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 900 |
| pose_publication | 0.0623 | 0.1028 | 0.2121 | 1640 |
| pose_queue_writes | 0.0239 | 0.0634 | 0.0981 | 900 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 900 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 900 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 900 |
| rebuild_poll | 0.0008 | 0.0018 | 0.0093 | 1640 |
| terrain_window | 0.0002 | 0.0005 | 0.0079 | 1640 |
| vegetation_sync | 0.0019 | 0.0040 | 0.0197 | 1640 |
| water | 0.0001 | 0.0006 | 0.0066 | 1640 |

Top preparation spikes (ms, CSV frame): f1000=0.51, f651=0.50, f32=0.45, f850=0.43, f27=0.37, f692=0.34

### bodycam-fast

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0495 | 0.0706 | 0.2725 | 1632 |
| far_refresh | 0.0004 | 0.0449 | 8.1779 | 1632 |
| pose_admission | 0.0407 | 0.0537 | 0.1377 | 896 |
| pose_caller_cpu | 0.0435 | 0.0570 | 0.1277 | 896 |
| pose_family_certificate | 0.0407 | 0.0537 | 0.1377 | 896 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 896 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 896 |
| pose_publication | 0.0630 | 0.1089 | 2.0870 | 1632 |
| pose_queue_writes | 0.0234 | 0.0734 | 2.0438 | 896 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 896 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 896 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 896 |
| rebuild_poll | 0.0009 | 0.0019 | 0.0161 | 1632 |
| terrain_window | 0.0002 | 0.0005 | 0.0097 | 1632 |
| vegetation_sync | 0.0019 | 0.0047 | 0.0117 | 1632 |
| water | 0.0001 | 0.0006 | 0.0077 | 1632 |

Top preparation spikes (ms, CSV frame): f919=8.19, f1100=5.55, f1351=4.55, f1116=4.07, f799=4.04, f950=4.04

## Per-run results

| run | arm | frames | skipped | p50 | p95 | p99 | max | >8.3333 | >8.33 | >12 | >20 | FPS | transitions | near/far chunks |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| pair01-bodycam | bodycam | 1808 | 0 | 6.973 | 14.932 | 15.509 | 21.253 | 794 | 796 | 426 | 5 | 120.53 | 0 | 18/45 |
| pair01-bodycam-fast | bodycam-fast | 1775 | 0 | 7.423 | 15.155 | 15.765 | 47.823 | 784 | 784 | 437 | 5 | 118.33 | 0 | 18/45 |
| pair02-bodycam-fast | bodycam-fast | 1800 | 0 | 7.734 | 15.078 | 15.489 | 21.377 | 783 | 783 | 411 | 6 | 120.00 | 0 | 18/45 |
| pair02-bodycam | bodycam | 1542 | 0 | 8.842 | 16.152 | 18.948 | 22.364 | 929 | 931 | 451 | 14 | 102.80 | 0 | 18/45 |
| pair03-bodycam | bodycam | 1519 | 0 | 8.679 | 18.776 | 22.123 | 25.492 | 855 | 856 | 513 | 65 | 101.22 | 0 | 18/45 |
| pair03-bodycam-fast | bodycam-fast | 1631 | 0 | 8.375 | 15.255 | 18.893 | 21.569 | 830 | 831 | 588 | 16 | 108.67 | 0 | 18/45 |
| pair04-bodycam-fast | bodycam-fast | 1371 | 0 | 8.702 | 22.230 | 48.453 | 100.229 | 772 | 773 | 468 | 94 | 91.33 | 0 | 18/45 |
| pair04-bodycam | bodycam | 1639 | 0 | 8.408 | 15.034 | 18.748 | 21.520 | 849 | 850 | 549 | 14 | 109.30 | 0 | 18/45 |
| pair05-bodycam | bodycam | 1758 | 0 | 8.202 | 15.118 | 16.692 | 21.409 | 817 | 819 | 428 | 9 | 117.20 | 0 | 18/45 |
| pair05-bodycam-fast | bodycam-fast | 1366 | 0 | 9.818 | 20.777 | 27.670 | 86.733 | 918 | 918 | 525 | 72 | 91.04 | 0 | 18/45 |

## GPU (delayed Metal timestamps; primary resident voxel pass)

- **bodycam**: p50=7.637 ms, p95=12.185 ms, p99=14.483 ms, max=16.891 ms
- **bodycam-fast**: p50=7.112 ms, p95=12.443 ms, p99=14.242 ms, max=15.721 ms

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

