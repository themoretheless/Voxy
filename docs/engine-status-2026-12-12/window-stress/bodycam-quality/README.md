# Windowed 1920x1080 frame-budget stress (far LOD + layered near)

- Generated: 2026-12-16 14:35:03 (local)
- Host: macOS-27.3-arm64-arm-64bit-Mach-O (arm64)
- App: `/private/tmp/voxy_app_r24b` sha256 `3e3882cebaceab0e64fecfc2f770ac7ba159e14aac275d20f056edae39c286aa`
- Display refresh assumption: 120 Hz (period 8.3333 ms); strict target 8.33 ms
- Mode: windowed 1920x1080 profile (`--profile-scenario far-edit`, physical window; not offscreen).
- Runs: 3 (1 alternating A/B pairs)
- Presentation: requested `auto`; effective `fifo`
- Display/window: monitor `Monitor #10100` refresh 160 Hz, window 1920x1080 at (160, -2130) (requested via `--window-monitor refresh:160`)
- Photoreal/bodycam quality: bodycam: scale 1, quality full; bodycam-75: scale 0.75, quality custom; bodycam-50: scale 0.5, quality custom
- Provenance: Baseline/source: round-24 baseline commit is 217d43ea (round 23, committed 14:10:05). Evidence binary: /private/tmp/voxy_app_r24b sha256 3e3882cebaceab0e64fecfc2f770ac7ba159e14aac275d20f056edae39c286aa, built 14:29:15 from 217d43ea + round-24 working-tree changes (scaled HDR scene target + scaled depth + linear bodycam-post upscale; --photoreal-scale/--bodycam-quality; worker-side far quad packing + fingerprint) plus concurrent other-agent physics/gameplay state. Post-evidence edits: task-151 (14:42-14:47): far_lod.rs 14:42 test-only scaled visual test, terrain_window.rs 14:42 field-order/test, bodycam.rs 14:47 removed a stale clippy #[expect] (no codegen); task-153 (15:14-15:18): VoxyApp custom Default (present_pacing.rs), terrain_window.rs PendingFarRefresh field order, far_lod.rs scaled-camera-uniform test assertion (test-only), tooling/docs changes. No render/app runtime behavior changed after the evidence build. A later target/release rebuild 6af32bc9... (14:49:36) includes subsequent physics/gameplay WIP; use the recorded binary hash.
- Provenance: Evidence contamination and exclusion (critical): the planned 3 pairs x 4 arms (12 runs) are NOT valid. Only 3 runs landed on the requested M27P6 160 Hz secondary display (Monitor #10100, 160 Hz, 1920x1080 at (160,-2130)): pair01-bodycam, pair01-bodycam-75, pair01-bodycam-50. The other 9 runs (pair01-bodycam-balanced and all pair02/pair03 arms) silently opened on the 120 Hz main/default display Monitor #41055; pair01-bodycam-balanced reported 3840x2160, the rest 1920x1080 at (1096,438). All 9 are moved to rejected-120hz-fallback/ with per-run displays in excluded-runs.json and are excluded from every 160 Hz table/claim in this summary/README. The run-time tool did not yet reject fallback when these runs were made; the mismatch was found by a post-run per-run display audit. M27P6 was reachable only for the first three runs; the exact offline instant is unknown, it was found offline by ~14:36 and is still offline now, so no rerun was possible. There is therefore no valid 3-pair, pair02/pair03, or 'quiet pair p99 8.47' claim; those numbers (120 Hz main display) are withdrawn.
- Provenance: Valid 160 Hz result (single pair, one run per arm; host load ~9-11, not a quiet-host repeat): bodycam full = GPU p50/p95/p99 7.06/11.60/13.23 ms, frame p50/p95/p99/max 8.343/15.520/21.341/22.471 ms, >12 ms 427, >20 ms 18, 109.9 FPS; bodycam-75 = GPU 5.84/10.65/12.94, frame 6.928/14.329/14.828/17.768, >12 262, >20 0, 127.0 FPS; bodycam-50 = GPU 5.22/8.28/10.54, frame 6.30/14.66/14.90/16.67, >12 346, >20 0, 134.4 FPS. Chosen tier bodycam-50 (--photoreal-scale 0.5, full far detail) is recommended from the valid 160 Hz pair01 GPU ordering (p50 5.22<5.84<7.06, p95 8.28<10.65<11.60, p99 10.54<12.94<13.23), Metal visual deltas, and raw prepack/upload stats - not from a multi-pair 160 Hz pass. Strict 8.33 ms is NOT proven: one valid 160 Hz run per arm, at 0.5 GPU p95 8.28 ms is just under 8.33 in that run but frame p95/p99/max are 14.66/14.90/16.67 ms with 346 >12 ms intervals; no repeated 160 Hz confirmation and no scanout measurement.
- Provenance: Visual comparison (Metal offscreen, far+near through BodycamPostProcess, 1920x1080): 1.0 vs 0.5 = 22601 differing pixels, mean abs RGB delta 0.408/255, PSNR 34.13 dB (64x64: 19.94 dB); 1.0 vs 0.75 = 17974 differing pixels, mean abs delta 0.277/255, PSNR 37.98 dB (64x64: 24.04 dB). Full-quality default output is unchanged.
- Provenance: Far-upload stall evidence (raw stats; CPU stage/upload timing are display-independent, so all 12 runs' logs/counters are usable for these CPU-only numbers, but the 9 fallback runs remain excluded from interval claims): across all 12 runs far_refresh foreground stage max 0.151-0.307 ms (median 0.172 ms); the 3 valid 160 Hz runs had 0.194/0.182/0.162 ms (median 0.183). Edit-refresh log upload_ms across all runs: 0.070-0.245 ms (median 0.105 ms, 107 samples); valid 160 Hz subset 0.070-0.138 ms (median 0.110 ms, 27 samples). Valid runs each had prepacked=10, uploads=9; workers packed quads and computed fingerprints off-main. Loose before/after (not alternating): round-23 160 Hz bodycam-lod-ab bodycam arm had stage max 0.307-0.509 ms (median 0.366) without prepacking.
- Provenance: Display/tool state: the M27P6 160 Hz display is still offline at report time (only 120 Hz built-in + LG 60 Hz online). No further windowed runs were made. Tool now rejects requested-monitor mismatches (refresh and name) and mixed-display summaries, and reports far_refresh.prepacked; these checks were added after this run. rejected-120hz-fallback/ keeps the excluded runs and original contaminated summary/README for audit. The 9 fallback runs are not evidence for any 160 Hz or 8.33 ms claim.

## Strict 8.33 ms target status

The strict 8.33 ms target requires every presented interval to be below the 120 Hz refresh period (8.3333 ms). On a 120 Hz paced window the refresh quantum itself is 8.333 ms, so intervals cluster around 8.33 ms and any compositor/timer jitter exceeds 8.33 ms; strict pass is expected to fail unless the display runs faster than 120 Hz. Measured separately: median-cadence health (p50 ~8.33), p99/max and long-stall counts (>10/12/15/20/30 ms).

**Display pacing:** the profile report recorded a 160 Hz display (not 120 Hz); FIFO intervals are paced by that refresh quantum (6.2500 ms). The strict target remains the absolute 8.33 ms budget; compare against the recorded display, not the 120 Hz assumption.

| arm | strict pass | refresh budget pass | p50 ms | p95 ms | p99 ms | median max ms | worst max ms | >8.3333 ms | >8.33 ms | >10 ms | >12 ms | >15 ms | >20 ms | >30 ms | FPS |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bodycam | FAIL | FAIL | 8.343 | 15.520 | 21.341 | 22.471 | 22.471 | 824 | 824 | 559 | 427 | 202 | 18 | 0 | 109.87 |
| bodycam-75 | FAIL | FAIL | 6.928 | 14.329 | 14.828 | 17.768 | 17.768 | 626 | 627 | 487 | 262 | 9 | 0 | 0 | 127.00 |
| bodycam-50 | FAIL | FAIL | 6.299 | 14.664 | 14.902 | 16.669 | 16.669 | 452 | 456 | 387 | 346 | 9 | 0 | 0 | 134.40 |

## A/B comparison: bodycam vs bodycam-75 (medians across runs)

- A: `bodycam`
- B: `bodycam-75`

| metric | A | B | delta | change % |
|---|---:|---:|---:|---:|
| p50_ms | 8.343 | 6.928 | -1.414 | -16.95% |
| p95_ms | 15.520 | 14.329 | -1.191 | -7.67% |
| p99_ms | 21.341 | 14.828 | -6.513 | -30.52% |
| max_ms | 22.471 | 17.768 | -4.703 | -20.93% |
| mean_presented_fps | 109.865 | 127.000 | +17.135 | +15.60% |
| misses_over_refresh | 824.000 | 626.000 | -198.000 | -24.03% |
| misses_over_strict | 824.000 | 627.000 | -197.000 | -23.91% |
| over_10ms | 559.000 | 487.000 | -72.000 | -12.88% |
| over_12ms | 427.000 | 262.000 | -165.000 | -38.64% |
| over_15ms | 202.000 | 9.000 | -193.000 | -95.54% |
| over_20ms | 18.000 | 0.000 | -18.000 | -100.00% |
| over_30ms | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_stage_max_ms | 0.194 | 0.182 | -0.011 | -5.85% |
| far_refresh_edits_total | 109.000 | 109.000 | +0.000 | +0.00% |
| far_refresh_started_total | 35.000 | 44.000 | +9.000 | +25.71% |
| far_refresh_completed_total | 10.000 | 10.000 | +0.000 | +0.00% |
| far_refresh_uploads_total | 9.000 | 9.000 | +0.000 | +0.00% |
| far_refresh_stale_total | 25.000 | 34.000 | +9.000 | +36.00% |
| far_refresh_cancelled_total | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_coalesced_total | 98.000 | 99.000 | +1.000 | +1.02% |
| far_refresh_prepacked_total | 10.000 | 10.000 | +0.000 | +0.00% |

## A/B comparison: bodycam vs bodycam-50 (medians across runs)

- A: `bodycam`
- B: `bodycam-50`

| metric | A | B | delta | change % |
|---|---:|---:|---:|---:|
| p50_ms | 8.343 | 6.299 | -2.044 | -24.50% |
| p95_ms | 15.520 | 14.664 | -0.857 | -5.52% |
| p99_ms | 21.341 | 14.902 | -6.439 | -30.17% |
| max_ms | 22.471 | 16.669 | -5.802 | -25.82% |
| mean_presented_fps | 109.865 | 134.399 | +24.534 | +22.33% |
| misses_over_refresh | 824.000 | 452.000 | -372.000 | -45.15% |
| misses_over_strict | 824.000 | 456.000 | -368.000 | -44.66% |
| over_10ms | 559.000 | 387.000 | -172.000 | -30.77% |
| over_12ms | 427.000 | 346.000 | -81.000 | -18.97% |
| over_15ms | 202.000 | 9.000 | -193.000 | -95.54% |
| over_20ms | 18.000 | 0.000 | -18.000 | -100.00% |
| over_30ms | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_stage_max_ms | 0.194 | 0.162 | -0.032 | -16.36% |
| far_refresh_edits_total | 109.000 | 109.000 | +0.000 | +0.00% |
| far_refresh_started_total | 35.000 | 45.000 | +10.000 | +28.57% |
| far_refresh_completed_total | 10.000 | 10.000 | +0.000 | +0.00% |
| far_refresh_uploads_total | 9.000 | 9.000 | +0.000 | +0.00% |
| far_refresh_stale_total | 25.000 | 35.000 | +10.000 | +40.00% |
| far_refresh_cancelled_total | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_coalesced_total | 98.000 | 99.000 | +1.000 | +1.02% |
| far_refresh_prepacked_total | 10.000 | 10.000 | +0.000 | +0.00% |

## Near / far workload

- **bodycam**: near_layers=2, near_quads=2000, resident_chunks=18, terrain_transitions=0
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20470, masked_cells=27825, source_generated=181, cache_hits=21, cache_misses=24
- **bodycam-75**: near_layers=2, near_quads=2000, resident_chunks=18, terrain_transitions=0
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20470, masked_cells=27825, source_generated=181, cache_hits=45, cache_misses=0
- **bodycam-50**: near_layers=2, near_quads=2000, resident_chunks=18, terrain_transitions=0
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20470, masked_cells=27825, source_generated=181, cache_hits=45, cache_misses=0

## Far edit-refresh workload (genuine far-affecting edits)

Per-arm totals across runs; `far_refresh` CPU stage is the foreground time spent polling/starting/uploading (async) or building (sync).

| arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | prepacked | far_refresh stage max ms |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bodycam | no | 109 | 35 | 10 | 9 | 25 | 0 | 98 | 10 | 0.194 |
| bodycam-75 | no | 109 | 44 | 10 | 9 | 34 | 0 | 99 | 10 | 0.182 |
| bodycam-50 | no | 109 | 45 | 10 | 9 | 35 | 0 | 99 | 10 | 0.162 |

| run | arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | prepacked | far_refresh max ms | foreground max ms | >12 ms | >20 ms |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| pair01-bodycam | bodycam | no | 109 | 35 | 10 | 9 | 25 | 0 | 98 | 10 | 0.194 | 22.471 | 427 | 18 |
| pair01-bodycam-75 | bodycam-75 | no | 109 | 44 | 10 | 9 | 34 | 0 | 99 | 10 | 0.182 | 17.768 | 262 | 0 |
| pair01-bodycam-50 | bodycam-50 | no | 109 | 45 | 10 | 9 | 35 | 0 | 99 | 10 | 0.162 | 16.669 | 346 | 0 |

## CPU preparation stages (median per-run p99 / max across runs)

### bodycam

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0642 | 0.1037 | 0.1478 | 1649 |
| far_refresh | 0.0004 | 0.0585 | 0.1938 | 1649 |
| pose_admission | 0.0608 | 0.0830 | 0.0904 | 895 |
| pose_caller_cpu | 0.0637 | 0.0866 | 0.0940 | 895 |
| pose_family_certificate | 0.0608 | 0.0830 | 0.0904 | 895 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 895 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 895 |
| pose_publication | 0.0856 | 0.1670 | 0.1991 | 1649 |
| pose_queue_writes | 0.0354 | 0.0974 | 0.1112 | 895 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 895 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 895 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 895 |
| rebuild_poll | 0.0010 | 0.0023 | 0.0056 | 1649 |
| terrain_window | 0.0003 | 0.0008 | 0.0013 | 1649 |
| vegetation_sync | 0.0025 | 0.0054 | 0.0129 | 1649 |
| water | 0.0002 | 0.0007 | 0.0090 | 1649 |

Top preparation spikes (ms, CSV frame): f472=0.20, f921=0.20, f1133=0.19

### bodycam-75

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0000 | 0.1222 | 0.4345 | 1906 |
| far_refresh | 0.0004 | 0.0454 | 0.1825 | 1906 |
| pose_admission | 0.0433 | 0.1515 | 0.5887 | 898 |
| pose_caller_cpu | 0.0459 | 0.1357 | 0.1699 | 898 |
| pose_family_certificate | 0.0433 | 0.1515 | 0.5887 | 898 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 898 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 898 |
| pose_publication | 0.0003 | 0.2442 | 0.7994 | 1906 |
| pose_queue_writes | 0.0254 | 0.1384 | 0.3047 | 898 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 898 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 898 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 898 |
| rebuild_poll | 0.0009 | 0.0019 | 0.0096 | 1906 |
| terrain_window | 0.0003 | 0.0007 | 0.0091 | 1906 |
| vegetation_sync | 0.0020 | 0.0052 | 0.0270 | 1906 |
| water | 0.0000 | 0.0007 | 0.0010 | 1906 |

Top preparation spikes (ms, CSV frame): f1037=0.19, f282=0.18, f1293=0.14

### bodycam-50

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0000 | 0.0670 | 0.0834 | 2017 |
| far_refresh | 0.0003 | 0.0443 | 0.1621 | 2017 |
| pose_admission | 0.0413 | 0.0510 | 0.0551 | 900 |
| pose_caller_cpu | 0.0440 | 0.0540 | 0.0591 | 900 |
| pose_family_certificate | 0.0413 | 0.0510 | 0.0551 | 900 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 900 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 900 |
| pose_publication | 0.0003 | 0.1014 | 0.1360 | 2017 |
| pose_queue_writes | 0.0232 | 0.0591 | 0.0819 | 900 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 900 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 900 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 900 |
| rebuild_poll | 0.0008 | 0.0020 | 0.0118 | 2017 |
| terrain_window | 0.0003 | 0.0007 | 0.0044 | 2017 |
| vegetation_sync | 0.0020 | 0.0040 | 0.0107 | 2017 |
| water | 0.0000 | 0.0006 | 0.0011 | 2017 |

Top preparation spikes (ms, CSV frame): f571=0.17, f1113=0.16, f1643=0.16

## Per-run results

| run | arm | frames | skipped | p50 | p95 | p99 | max | >8.3333 | >8.33 | >12 | >20 | FPS | transitions | near/far chunks |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| pair01-bodycam | bodycam | 1648 | 0 | 8.343 | 15.520 | 21.341 | 22.471 | 824 | 824 | 427 | 18 | 109.87 | 0 | 18/45 |
| pair01-bodycam-75 | bodycam-75 | 1905 | 0 | 6.928 | 14.329 | 14.828 | 17.768 | 626 | 627 | 262 | 0 | 127.00 | 0 | 18/45 |
| pair01-bodycam-50 | bodycam-50 | 2016 | 0 | 6.299 | 14.664 | 14.902 | 16.669 | 452 | 456 | 346 | 0 | 134.40 | 0 | 18/45 |

## GPU (delayed Metal timestamps; primary resident voxel pass)

- **bodycam**: p50=7.064 ms, p95=11.595 ms, p99=13.225 ms, max=18.881 ms
- **bodycam-75**: p50=5.837 ms, p95=10.646 ms, p99=12.940 ms, max=14.926 ms
- **bodycam-50**: p50=5.222 ms, p95=8.282 ms, p99=10.544 ms, max=12.942 ms

## Notes / limitations

- Windowed run requires a real desktop window and physical GPU; headless CI cannot run this tool. Use `cargo test --locked -p voxy_render --lib metal_offscreen_...` for offscreen far/bodycam GPU checks.
- Presented intervals end at application present, include intervening skipped attempts, and are paced by the 120 Hz display/compositor; they are not display scanout timestamps and include compositor jitter.
- `render_cpu_ms` includes submission/presentation/acquire wait (median ~refresh period); it is not GPU execution time.
- GPU timestamps are delayed samples of the primary resident voxel pass only; vegetation stages are separate.
- Far edit refreshes run on a coalesced background worker; the main loop only polls and uploads the finished layer. Only edited chunks outside the near cutout columns trigger a refresh; near-cutout-only and neighbor-only invalidations are filtered to avoid a rebuild.
- `far_refresh.prepacked` counts far builds whose quad packing and fingerprint hashing ran on a worker (round-24 upload-stall removal); `far_refresh stage max ms` is the foreground poll/apply/upload stage, not worker CPU time.
- `far-edit` scenario: an 11-tick (odd) burst every 120 ticks toggles stone/air at fixed positions in the four corner halo chunks at distance `terrain_radius + 1` (one chunk outside the near cutout in both X and Z), committing four far-affecting block edits per edit tick without invalidating near resident chunks.
- `far-sync` arm forces synchronous main-loop far rebuilds (`--far-refresh-sync`) as the A/B baseline; `far-async` uses the coalesced `PendingFarRefresh` worker.
- Bodycam arm requires `--profile-scenario far-edit` and adds `--bodycam` (photoreal HDR pass with the far photoreal shader + CMOS/ISP post). When GPU timestamp samples are present in a bodycam run they come from the HDR photoreal scene pass timestamp slot (pre-CMOS/ISP post), while the profile's generic `gpu_scope` label still reads 'primary resident voxel pass only'; frame intervals/CPU stages remain the foreground metrics.
- `bodycam-fast` adds `--far-photoreal-fast` (far-detail LOD: single-octave macro/fine noise and one-octave normal gradient; disables mineral stain, micro noise, specular AA and puddle/water ripples; 2-step dust instead of 8; palette, puddle mask/porous wetness, wet clearcoat, sky reflection, flashlight and fog stay shared). Default `bodycam` keeps full multi-octave detail, specular AA, ripples and 8-step dust.
- Scaled photoreal arms render the HDR scene target at the listed fraction of the 1920x1080 output (0.75 = 1440x810, 0.5 = 960x540) and let the bodycam post linear sampler upscale to full output; LCD/default rendering and full-quality output are unchanged. Presets: `high`=0.85/full far detail, `balanced`=0.75+far-detail LOD, `performance`=0.5+far-detail LOD.
- In far-edit arms `far-sync` produces fewer presented intervals because every edit burst stalls frames; compare p99/max and long-stall counts/FPS rather than raw >8.33 ms miss totals alone.

