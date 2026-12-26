# Windowed 1920x1080 frame-budget stress (far LOD + layered near)

- Generated: 2026-12-16 13:10:55 (local)
- Host: macOS-27.3-arm64-arm-64bit-Mach-O (arm64)
- App: `/private/tmp/voxy_app_r23_final` sha256 `570d1113103377735644d0c09594bd56992d53ab5b0c193bc437e8489f2a956b`
- Display refresh assumption: 120 Hz (period 8.3333 ms); strict target 8.33 ms
- Mode: windowed 1920x1080 profile (`--profile-scenario far-edit`, physical window; not offscreen).
- Runs: 3 (3 alternating A/B pairs)
- Presentation: requested `auto`; effective `fifo`
- Display/window: monitor `Monitor #10100` refresh 160 Hz, window 1920x1080 at (160, -2130) (requested via `--window-monitor refresh:160`)
- Provenance: Baseline/source: round-23 baseline commit is e242cb92 (round 22, committed 12:23:30). Evidence binary /private/tmp/voxy_app_r23_final sha256 570d1113103377735644d0c09594bd56992d53ab5b0c193bc437e8489f2a956b was built at 12:48:43 from e242cb92 + round-23 working-tree changes as of 12:48 (present-mode Poll/reporting, display/window-monitor placement, far-edit-race + cancellation tests, far-photoreal fast LOD, culling audit; render/far photoreal shaders last edited 12:37, terrain_window 12:32, app_tick/far_edit 12:48:39). Temp copy, not committed.
- Provenance: Later edits and final binary: after 12:48:43, concurrent agents changed physics/gameplay (12:54-13:01) and editor/rust_game debug (13:03); the app's window/mode/display helpers were moved to app_tick/present_pacing.rs (13:02) and present_pacing.rs/graphics_options.rs clippy fixes applied (13:07). Final rebuild is /private/tmp/voxy_app_r23_final2 sha256 c30b10cbd707474227ba85efec735925356288fbee27301ebbc9c036778e7a14 (13:11:31, target/release/voxy_app). It therefore differs from the evidence binary by more than the helper refactor + clippy: it also links the later physics/gameplay edits (editor edits do not link into voxy_app). Renderer/far-LOD/bodycam shader sources and terrain_window/far_edit logic are unchanged after the evidence build; far-LOD/bodycam paths are expected equivalent, and short final-binary confirmation runs were recorded (see final-binary-confirmation/): far-edit far-sync p99 51.52/max 58.92 ms vs far-async p99 11.65/max 12.87 ms (12 s, 1 pair); bodycam GPU p50 7.10/p95 12.10/p99 13.54 ms (frame p95 14.88/p99 18.99; fast: GPU p50 7.47/p95 11.86/p99 14.61, frame p95 14.88/p99 15.83), consistent with the main evidence within run noise.
- Provenance: Display/window placement: all round-23 runs used the secondary M27P6 display (3840x2160 @ 160 Hz; winit reports `Monitor #10100`), window 1920x1080 at (160, -2130), not the built-in 120 Hz main display. `--window-monitor refresh:160` creates the window hidden, probes winit positions until `current_monitor()` reports 160 Hz, resizes to 1920x1080 and only then shows it; each report records `display` and logs the move. Caveats: (a) a hidden window is briefly created on the default display before the move; (b) monitor names are generic (`Monitor #1010x`), so matching by refresh/size can pick the wrong monitor when two displays share that refresh/size; (c) the tool records the actual display in each report but does NOT fail if placement falls back to the default display — always verify `display.refresh_hz`/monitor in summary.json; all runs here report 160 Hz on `Monitor #10100`.
- Provenance: Old evidence dirs feature/optimization/far-edit/bodycam were captured earlier on the built-in 120 Hz main display (FIFO); do not compare their interval quanta directly with the 160 Hz secondary-display round-23 rows.
- Provenance: Command (culling disabled): env VOXY_VEGETATION_FULL_DRAWS=1 VOXY_VEGETATION_CULL_SHADOW_RECEIVERS=0, --profile-scenario far-edit --arms bodycam --pairs 3 --warmup 4 --seconds 15 (3 runs, FIFO on 160 Hz secondary display). LOOSE non-alternating before/after comparison: ON rows are the bodycam arm of ../bodycam-lod-ab (5 runs interleaved with bodycam-fast, different binary-era/time window), OFF rows are this separate 3-run summary; compare.json is the summary-level ON-vs-OFF diff, not an alternating-pair A/B. GPU p50 6.97 vs 7.64, p95 10.91 vs 12.19, p99 12.82 vs 14.48 ms; frame p50 7.96 vs 8.41, p95 15.10 vs 15.12, p99 15.76 vs 18.75 ms. This is NOT evidence that culling helps (only 13 plants; run order/GPU clock variance dominates; OFF even looked faster). Pixel equivalence of vegetation instance/shadow-receiver culling vs full draws is proven offscreen by metal test clipped_vegetation_matches_full_draw_pixels (pixel bytes and shadow depth bytes identical).

## Strict 8.33 ms target status

The strict 8.33 ms target requires every presented interval to be below the 120 Hz refresh period (8.3333 ms). On a 120 Hz paced window the refresh quantum itself is 8.333 ms, so intervals cluster around 8.33 ms and any compositor/timer jitter exceeds 8.33 ms; strict pass is expected to fail unless the display runs faster than 120 Hz. Measured separately: median-cadence health (p50 ~8.33), p99/max and long-stall counts (>10/12/15/20/30 ms).

**Display pacing:** the profile report recorded a 160 Hz display (not 120 Hz); FIFO intervals are paced by that refresh quantum (6.2500 ms). The strict target remains the absolute 8.33 ms budget; compare against the recorded display, not the 120 Hz assumption.

| arm | strict pass | refresh budget pass | p50 ms | p95 ms | p99 ms | median max ms | worst max ms | >8.3333 ms | >8.33 ms | >10 ms | >12 ms | >15 ms | >20 ms | >30 ms | FPS |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bodycam | FAIL | FAIL | 7.965 | 15.098 | 15.760 | 21.349 | 21.594 | 785 | 786 | 602 | 472 | 120 | 9 | 0 | 116.19 |

## Near / far workload

- **bodycam**: near_layers=2, near_quads=2000, resident_chunks=18, terrain_transitions=0
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20470, masked_cells=27825, source_generated=181, cache_hits=21, cache_misses=24

## Far edit-refresh workload (genuine far-affecting edits)

Per-arm totals across runs; `far_refresh` CPU stage is the foreground time spent polling/starting/uploading (async) or building (sync).

| arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | far_refresh stage max ms |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| bodycam | no | 327 | 137 | 30 | 27 | 107 | 0 | 290 | 0.364 |

| run | arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | far_refresh max ms | foreground max ms | >12 ms | >20 ms |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| pair01-bodycam | bodycam | no | 109 | 45 | 10 | 9 | 35 | 0 | 98 | 0.294 | 21.594 | 489 | 9 |
| pair02-bodycam | bodycam | no | 109 | 46 | 10 | 9 | 36 | 0 | 94 | 0.364 | 21.349 | 472 | 9 |
| pair03-bodycam | bodycam | no | 109 | 46 | 10 | 9 | 36 | 0 | 98 | 0.301 | 21.338 | 448 | 7 |

## CPU preparation stages (median per-run p99 / max across runs)

### bodycam

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0473 | 0.0765 | 0.1598 | 1744 |
| far_refresh | 0.0004 | 0.0465 | 0.3643 | 1744 |
| pose_admission | 0.0410 | 0.0595 | 0.2017 | 896 |
| pose_caller_cpu | 0.0436 | 0.0619 | 0.2043 | 896 |
| pose_family_certificate | 0.0410 | 0.0595 | 0.2017 | 896 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 896 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 896 |
| pose_publication | 0.0586 | 0.0971 | 0.2355 | 1744 |
| pose_queue_writes | 0.0221 | 0.0636 | 0.0896 | 896 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 896 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 896 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 896 |
| rebuild_poll | 0.0008 | 0.0018 | 0.0150 | 1744 |
| terrain_window | 0.0002 | 0.0005 | 0.0074 | 1744 |
| vegetation_sync | 0.0019 | 0.0033 | 0.0175 | 1744 |
| water | 0.0001 | 0.0007 | 0.0103 | 1744 |

Top preparation spikes (ms, CSV frame): f1176=0.37, f1435=0.31, f31=0.30, f29=0.28, f1670=0.28, f716=0.27

## Per-run results

| run | arm | frames | skipped | p50 | p95 | p99 | max | >8.3333 | >8.33 | >12 | >20 | FPS | transitions | near/far chunks |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| pair01-bodycam | bodycam | 1743 | 0 | 7.478 | 15.125 | 16.478 | 21.594 | 731 | 732 | 489 | 9 | 116.13 | 0 | 18/45 |
| pair02-bodycam | bodycam | 1742 | 0 | 8.082 | 15.098 | 15.720 | 21.349 | 805 | 808 | 472 | 9 | 116.19 | 0 | 18/45 |
| pair03-bodycam | bodycam | 1758 | 0 | 7.965 | 15.066 | 15.760 | 21.338 | 785 | 786 | 448 | 7 | 117.20 | 0 | 18/45 |

## GPU (delayed Metal timestamps; primary resident voxel pass)

- **bodycam**: p50=6.974 ms, p95=10.913 ms, p99=12.818 ms, max=15.984 ms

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

