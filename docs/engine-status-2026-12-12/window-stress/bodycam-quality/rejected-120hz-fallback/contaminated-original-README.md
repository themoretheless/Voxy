# Windowed 1920x1080 frame-budget stress (far LOD + layered near)

- Generated: 2026-12-16 14:35:03 (local)
- Host: macOS-27.3-arm64-arm-64bit-Mach-O (arm64)
- App: `/private/tmp/voxy_app_r24b` sha256 `3e3882cebaceab0e64fecfc2f770ac7ba159e14aac275d20f056edae39c286aa`
- Display refresh assumption: 120 Hz (period 8.3333 ms); strict target 8.33 ms
- Mode: windowed 1920x1080 profile (`--profile-scenario far-edit`, physical window; not offscreen).
- Runs: 12 (3 alternating A/B pairs)
- Presentation: requested `auto`; effective `fifo`
- Display/window: monitor `Monitor #10100` refresh 160 Hz, window 1920x1080 at (160, -2130) (requested via `--window-monitor refresh:160`)
- Photoreal/bodycam quality: bodycam: scale 1, quality full; bodycam-75: scale 0.75, quality custom; bodycam-50: scale 0.5, quality custom; bodycam-balanced: scale 0.75, quality balanced
- Provenance: Baseline/source: round-24 baseline commit is 217d43ea (round 23, committed 14:10:05). Evidence binary: /private/tmp/voxy_app_r24b sha256 3e3882cebaceab0e64fecfc2f770ac7ba159e14aac275d20f056edae39c286aa, built 14:29:15 from 217d43ea + round-24 working-tree changes (scaled HDR scene target + separate scaled depth + linear bodycam-post upscale; --photoreal-scale / --bodycam-quality parsing and presets; worker-side far quad packing and fingerprint hashing; tests) plus concurrent other-agent physics/gameplay state at 14:29. After the run, a later target/release rebuild (sha256 6af32bc9..., 14:49:36) differs because other agents continued editing linked physics/gameplay crates (task-148) and a stale clippy #[expect] attribute was removed from bodycam.rs (no codegen); round-24 render/app behavior edits were not changed after the evidence build. Use the recorded binary hash for reproduction.
- Provenance: Run command: --app /tmp/voxy_app_r24b --window-monitor refresh:160 --profile-scenario far-edit --arms bodycam,bodycam-75,bodycam-50,bodycam-balanced --pairs 3 --warmup 4 --seconds 15 (12 runs, FIFO on the secondary M27P6 display at 160 Hz). Arms: bodycam = full 1.0 scale/full far detail (default unchanged); bodycam-75 = --photoreal-scale 0.75; bodycam-50 = --photoreal-scale 0.5; bodycam-balanced = --bodycam-quality balanced (0.75 + far-detail LOD). Presets: full 1.0, high 0.85, balanced 0.75+far LOD, performance 0.5+far LOD; --photoreal-scale overrides preset scale. LCD/default rendering and full-quality output are unchanged.
- Provenance: Display/window: all 12 runs report display {monitor: "Monitor #10100", refresh_hz: 160.0, window_size: [1920,1080], window_position: [160,-2130]} on the secondary M27P6 display, not the built-in 120 Hz main display. Placement uses --window-monitor refresh:160 (hidden window probed/moved, resized, then shown). Caveats: a hidden window is briefly created on the default display; generic monitor names make refresh/size matching ambiguous if two displays share it; the tool records the actual display and (after this run) rejects refresh fallback, but earlier runs were verified by inspecting display.refresh_hz. The M27P6 display went offline later (~14:36-14:44), so no further 160 Hz windowed runs could be made.
- Provenance: Host contention caveat: other agents' cargo/wasm builds ran concurrently; load averages were ~9-21 during the run, pair01-bodycam-balanced hit an 869 ms outlier, and per-run tails vary strongly with host load. Arms are interleaved, but the host was not quiet; medians are noisy. Within-run GPU ordering (full > 0.75 > 0.5) is consistent: GPU p50 7.06/5.84/5.22 in pair01 and 8.27/7.39/6.74 in pair02. Best pair (pair03-bodycam-50): frame p50 8.33 / p95 8.43 / p99 8.47 / max 8.53 ms, GPU p50 6.28 / p95 7.17 / p99 7.32 ms - GPU fits the 8.33 budget but frame p99 still misses strict 8.33 by 0.14 ms.
- Provenance: Visual comparison (Metal offscreen, far+near through BodycamPostProcess, 1920x1080, test metal_offscreen_bodycam_photoreal_pass_draws_far_and_near_occludes_handoff): 1.0 vs 0.5 = 22601 differing pixels, mean abs RGB delta 0.408/255, PSNR 34.13 dB (64x64: 19.94 dB); 1.0 vs 0.75 = 17974 differing pixels, mean abs delta 0.277/255, PSNR 37.98 dB (64x64: 24.04 dB). Full 1.0/default rendering is unchanged.
- Provenance: Far-upload stall evidence in this dir: every run prepacked 9-10 far builds on workers (far_refresh.prepacked), far_refresh foreground stage max 0.151-0.307 ms (median ~0.18 ms), and edit-refresh logs report upload_ms 0.087-0.150 ms (quad packing and fingerprint hashing moved off the main loop). Loose before/after (not alternating): round-23 160 Hz bodycam-lod-ab bodycam arm had stage max 0.307-0.509 ms (median 0.366) without prepacking; round-24 quality bodycam arm 0.171-0.194 ms. A planned alternating 160 Hz before/after far-edit stall A/B could not be completed because M27P6 went offline: compare-mode runs fell back to main/LG displays and were discarded (not archived); the tool now rejects refresh mismatches. Terrain publication prepack is unit-tested (far_prepack_stages_worker_quads_and_fingerprint) but was not measured in a 160 Hz terrain run.

## Strict 8.33 ms target status

The strict 8.33 ms target requires every presented interval to be below the 120 Hz refresh period (8.3333 ms). On a 120 Hz paced window the refresh quantum itself is 8.333 ms, so intervals cluster around 8.33 ms and any compositor/timer jitter exceeds 8.33 ms; strict pass is expected to fail unless the display runs faster than 120 Hz. Measured separately: median-cadence health (p50 ~8.33), p99/max and long-stall counts (>10/12/15/20/30 ms).

**Display pacing:** the profile report recorded a 160 Hz display (not 120 Hz); FIFO intervals are paced by that refresh quantum (6.2500 ms). The strict target remains the absolute 8.33 ms budget; compare against the recorded display, not the 120 Hz assumption.

| arm | strict pass | refresh budget pass | p50 ms | p95 ms | p99 ms | median max ms | worst max ms | >8.3333 ms | >8.33 ms | >10 ms | >12 ms | >15 ms | >20 ms | >30 ms | FPS |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bodycam | FAIL | FAIL | 8.362 | 16.770 | 25.049 | 32.761 | 32.826 | 855 | 875 | 420 | 417 | 371 | 60 | 3 | 96.27 |
| bodycam-75 | FAIL | FAIL | 8.349 | 16.666 | 24.998 | 25.142 | 31.331 | 847 | 859 | 409 | 262 | 252 | 31 | 0 | 106.73 |
| bodycam-50 | FAIL | FAIL | 8.330 | 8.483 | 14.902 | 16.669 | 26.170 | 866 | 907 | 45 | 42 | 9 | 0 | 0 | 120.00 |
| bodycam-balanced | FAIL | FAIL | 8.344 | 16.627 | 16.826 | 25.114 | 869.499 | 906 | 932 | 216 | 214 | 213 | 14 | 0 | 110.20 |

## A/B comparison: bodycam vs bodycam-75 (medians across runs)

- A: `bodycam`
- B: `bodycam-75`

| metric | A | B | delta | change % |
|---|---:|---:|---:|---:|
| p50_ms | 8.362 | 8.349 | -0.013 | -0.16% |
| p95_ms | 16.770 | 16.666 | -0.104 | -0.62% |
| p99_ms | 25.049 | 24.998 | -0.051 | -0.20% |
| max_ms | 32.761 | 25.142 | -7.618 | -23.25% |
| mean_presented_fps | 96.267 | 106.734 | +10.467 | +10.87% |
| misses_over_refresh | 855.000 | 847.000 | -8.000 | -0.94% |
| misses_over_strict | 875.000 | 859.000 | -16.000 | -1.83% |
| over_10ms | 420.000 | 409.000 | -11.000 | -2.62% |
| over_12ms | 417.000 | 262.000 | -155.000 | -37.17% |
| over_15ms | 371.000 | 252.000 | -119.000 | -32.08% |
| over_20ms | 60.000 | 31.000 | -29.000 | -48.33% |
| over_30ms | 3.000 | 0.000 | -3.000 | -100.00% |
| far_refresh_stage_max_ms | 0.194 | 0.182 | -0.011 | -5.85% |
| far_refresh_edits_total | 327.000 | 327.000 | +0.000 | +0.00% |
| far_refresh_started_total | 133.000 | 140.000 | +7.000 | +5.26% |
| far_refresh_completed_total | 30.000 | 30.000 | +0.000 | +0.00% |
| far_refresh_uploads_total | 27.000 | 27.000 | +0.000 | +0.00% |
| far_refresh_stale_total | 103.000 | 110.000 | +7.000 | +6.80% |
| far_refresh_cancelled_total | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_coalesced_total | 294.000 | 296.000 | +2.000 | +0.68% |

## A/B comparison: bodycam vs bodycam-50 (medians across runs)

- A: `bodycam`
- B: `bodycam-50`

| metric | A | B | delta | change % |
|---|---:|---:|---:|---:|
| p50_ms | 8.362 | 8.330 | -0.031 | -0.38% |
| p95_ms | 16.770 | 8.483 | -8.288 | -49.42% |
| p99_ms | 25.049 | 14.902 | -10.147 | -40.51% |
| max_ms | 32.761 | 16.669 | -16.092 | -49.12% |
| mean_presented_fps | 96.267 | 120.002 | +23.734 | +24.65% |
| misses_over_refresh | 855.000 | 866.000 | +11.000 | +1.29% |
| misses_over_strict | 875.000 | 907.000 | +32.000 | +3.66% |
| over_10ms | 420.000 | 45.000 | -375.000 | -89.29% |
| over_12ms | 417.000 | 42.000 | -375.000 | -89.93% |
| over_15ms | 371.000 | 9.000 | -362.000 | -97.57% |
| over_20ms | 60.000 | 0.000 | -60.000 | -100.00% |
| over_30ms | 3.000 | 0.000 | -3.000 | -100.00% |
| far_refresh_stage_max_ms | 0.194 | 0.307 | +0.113 | +58.21% |
| far_refresh_edits_total | 327.000 | 327.000 | +0.000 | +0.00% |
| far_refresh_started_total | 133.000 | 143.000 | +10.000 | +7.52% |
| far_refresh_completed_total | 30.000 | 30.000 | +0.000 | +0.00% |
| far_refresh_uploads_total | 27.000 | 27.000 | +0.000 | +0.00% |
| far_refresh_stale_total | 103.000 | 113.000 | +10.000 | +9.71% |
| far_refresh_cancelled_total | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_coalesced_total | 294.000 | 297.000 | +3.000 | +1.02% |

## A/B comparison: bodycam vs bodycam-balanced (medians across runs)

- A: `bodycam`
- B: `bodycam-balanced`

| metric | A | B | delta | change % |
|---|---:|---:|---:|---:|
| p50_ms | 8.362 | 8.344 | -0.018 | -0.21% |
| p95_ms | 16.770 | 16.627 | -0.144 | -0.86% |
| p99_ms | 25.049 | 16.826 | -8.223 | -32.83% |
| max_ms | 32.761 | 25.114 | -7.647 | -23.34% |
| mean_presented_fps | 96.267 | 110.201 | +13.934 | +14.47% |
| misses_over_refresh | 855.000 | 906.000 | +51.000 | +5.96% |
| misses_over_strict | 875.000 | 932.000 | +57.000 | +6.51% |
| over_10ms | 420.000 | 216.000 | -204.000 | -48.57% |
| over_12ms | 417.000 | 214.000 | -203.000 | -48.68% |
| over_15ms | 371.000 | 213.000 | -158.000 | -42.59% |
| over_20ms | 60.000 | 14.000 | -46.000 | -76.67% |
| over_30ms | 3.000 | 0.000 | -3.000 | -100.00% |
| far_refresh_stage_max_ms | 0.194 | 0.173 | -0.021 | -10.62% |
| far_refresh_edits_total | 327.000 | 316.000 | -11.000 | -3.36% |
| far_refresh_started_total | 133.000 | 137.000 | +4.000 | +3.01% |
| far_refresh_completed_total | 30.000 | 29.000 | -1.000 | -3.33% |
| far_refresh_uploads_total | 27.000 | 26.000 | -1.000 | -3.70% |
| far_refresh_stale_total | 103.000 | 108.000 | +5.000 | +4.85% |
| far_refresh_cancelled_total | 0.000 | 0.000 | +0.000 | n/a |
| far_refresh_coalesced_total | 294.000 | 286.000 | -8.000 | -2.72% |

## Near / far workload

- **bodycam**: near_layers=2, near_quads=2000, resident_chunks=18, terrain_transitions=0
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20470, masked_cells=27825, source_generated=181, cache_hits=21, cache_misses=24
- **bodycam-75**: near_layers=2, near_quads=2000, resident_chunks=18, terrain_transitions=0
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20470, masked_cells=27825, source_generated=181, cache_hits=45, cache_misses=0
- **bodycam-50**: near_layers=2, near_quads=2000, resident_chunks=18, terrain_transitions=0
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20470, masked_cells=27825, source_generated=181, cache_hits=45, cache_misses=0
- **bodycam-balanced**: near_layers=2, near_quads=2000, resident_chunks=18, terrain_transitions=0
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20446, masked_cells=27822, source_generated=181, cache_hits=21, cache_misses=24

## Far edit-refresh workload (genuine far-affecting edits)

Per-arm totals across runs; `far_refresh` CPU stage is the foreground time spent polling/starting/uploading (async) or building (sync).

| arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | far_refresh stage max ms |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| bodycam | no | 327 | 133 | 30 | 27 | 103 | 0 | 294 | 0.194 |
| bodycam-75 | no | 327 | 140 | 30 | 27 | 110 | 0 | 296 | 0.182 |
| bodycam-50 | no | 327 | 143 | 30 | 27 | 113 | 0 | 297 | 0.307 |
| bodycam-balanced | no | 316 | 137 | 29 | 26 | 108 | 0 | 286 | 0.173 |

| run | arm | sync | edits | started | completed | uploads | stale | cancelled | coalesced | far_refresh max ms | foreground max ms | >12 ms | >20 ms |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| pair01-bodycam | bodycam | no | 109 | 35 | 10 | 9 | 25 | 0 | 98 | 0.194 | 22.471 | 427 | 18 |
| pair01-bodycam-75 | bodycam-75 | no | 109 | 44 | 10 | 9 | 34 | 0 | 99 | 0.182 | 17.768 | 262 | 0 |
| pair01-bodycam-50 | bodycam-50 | no | 109 | 45 | 10 | 9 | 35 | 0 | 99 | 0.162 | 16.669 | 346 | 0 |
| pair01-bodycam-balanced | bodycam-balanced | no | 98 | 41 | 9 | 8 | 32 | 0 | 89 | 0.171 | 869.499 | 561 | 48 |
| pair02-bodycam-balanced | bodycam-balanced | no | 109 | 48 | 10 | 9 | 38 | 0 | 98 | 0.173 | 25.114 | 199 | 14 |
| pair02-bodycam-50 | bodycam-50 | no | 109 | 49 | 10 | 9 | 39 | 0 | 99 | 0.180 | 26.170 | 42 | 13 |
| pair02-bodycam-75 | bodycam-75 | no | 109 | 47 | 10 | 9 | 37 | 0 | 99 | 0.151 | 31.331 | 408 | 111 |
| pair02-bodycam | bodycam | no | 109 | 50 | 10 | 9 | 40 | 0 | 98 | 0.187 | 32.761 | 417 | 90 |
| pair03-bodycam | bodycam | no | 109 | 48 | 10 | 9 | 38 | 0 | 98 | 0.171 | 32.826 | 371 | 60 |
| pair03-bodycam-75 | bodycam-75 | no | 109 | 49 | 10 | 9 | 39 | 0 | 98 | 0.167 | 25.142 | 252 | 31 |
| pair03-bodycam-50 | bodycam-50 | no | 109 | 49 | 10 | 9 | 39 | 0 | 99 | 0.307 | 8.529 | 0 | 0 |
| pair03-bodycam-balanced | bodycam-balanced | no | 109 | 48 | 10 | 9 | 38 | 0 | 99 | 0.159 | 24.909 | 214 | 13 |

## CPU preparation stages (median per-run p99 / max across runs)

### bodycam

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0509 | 0.0966 | 0.1478 | 1445 |
| far_refresh | 0.0004 | 0.0479 | 0.1938 | 1445 |
| pose_admission | 0.0408 | 0.0493 | 0.0904 | 865 |
| pose_caller_cpu | 0.0435 | 0.0530 | 0.0940 | 865 |
| pose_family_certificate | 0.0408 | 0.0493 | 0.0904 | 865 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 865 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 865 |
| pose_publication | 0.0676 | 0.1047 | 0.1991 | 1445 |
| pose_queue_writes | 0.0245 | 0.0629 | 0.1112 | 865 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 865 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 865 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 865 |
| rebuild_poll | 0.0010 | 0.0015 | 0.0056 | 1445 |
| terrain_window | 0.0003 | 0.0006 | 0.0013 | 1445 |
| vegetation_sync | 0.0022 | 0.0035 | 0.0129 | 1445 |
| water | 0.0002 | 0.0005 | 0.0090 | 1445 |

Top preparation spikes (ms, CSV frame): f472=0.20, f921=0.20, f1133=0.19, f25=0.19, f755=0.18, f25=0.18

### bodycam-75

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0488 | 0.1048 | 0.4345 | 1602 |
| far_refresh | 0.0004 | 0.0453 | 0.1825 | 1602 |
| pose_admission | 0.0416 | 0.0520 | 0.5887 | 884 |
| pose_caller_cpu | 0.0442 | 0.0555 | 0.1699 | 884 |
| pose_family_certificate | 0.0416 | 0.0520 | 0.5887 | 884 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 884 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 884 |
| pose_publication | 0.0645 | 0.1035 | 0.7994 | 1602 |
| pose_queue_writes | 0.0244 | 0.0567 | 0.3047 | 884 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 884 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 884 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 884 |
| rebuild_poll | 0.0009 | 0.0015 | 0.0096 | 1602 |
| terrain_window | 0.0003 | 0.0006 | 0.0091 | 1602 |
| vegetation_sync | 0.0021 | 0.0035 | 0.0270 | 1602 |
| water | 0.0002 | 0.0006 | 0.0010 | 1602 |

Top preparation spikes (ms, CSV frame): f1037=0.19, f282=0.18, f20=0.17, f251=0.17, f1336=0.16, f566=0.16

### bodycam-50

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0000 | 0.0636 | 0.0983 | 1801 |
| far_refresh | 0.0004 | 0.0478 | 0.3067 | 1801 |
| pose_admission | 0.0413 | 0.0507 | 0.0690 | 900 |
| pose_caller_cpu | 0.0440 | 0.0540 | 0.0717 | 900 |
| pose_family_certificate | 0.0413 | 0.0507 | 0.0690 | 900 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 900 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 900 |
| pose_publication | 0.0008 | 0.0904 | 0.1360 | 1801 |
| pose_queue_writes | 0.0222 | 0.0564 | 0.0819 | 900 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 900 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 900 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 900 |
| rebuild_poll | 0.0009 | 0.0015 | 0.0118 | 1801 |
| terrain_window | 0.0003 | 0.0006 | 0.0044 | 1801 |
| vegetation_sync | 0.0022 | 0.0036 | 0.0107 | 1801 |
| water | 0.0000 | 0.0006 | 0.0011 | 1801 |

Top preparation spikes (ms, CSV frame): f1226=0.31, f987=0.29, f1466=0.19, f1448=0.18, f1683=0.18, f571=0.17

### bodycam-balanced

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0490 | 0.0811 | 0.5783 | 1654 |
| far_refresh | 0.0004 | 0.0468 | 0.1733 | 1654 |
| pose_admission | 0.0398 | 0.0516 | 0.0960 | 893 |
| pose_caller_cpu | 0.0425 | 0.0573 | 0.0994 | 893 |
| pose_family_certificate | 0.0398 | 0.0516 | 0.0960 | 893 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 893 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 893 |
| pose_publication | 0.0612 | 0.0965 | 1.6481 | 1654 |
| pose_queue_writes | 0.0218 | 0.0517 | 1.6031 | 893 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 893 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 893 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 893 |
| rebuild_poll | 0.0008 | 0.0013 | 0.0080 | 1654 |
| terrain_window | 0.0002 | 0.0005 | 0.0009 | 1654 |
| vegetation_sync | 0.0018 | 0.0035 | 0.0104 | 1654 |
| water | 0.0001 | 0.0005 | 0.0058 | 1654 |

Top preparation spikes (ms, CSV frame): f465=0.18, f29=0.18, f1341=0.17, f26=0.16, f1579=0.16, f1320=0.15

## Per-run results

| run | arm | frames | skipped | p50 | p95 | p99 | max | >8.3333 | >8.33 | >12 | >20 | FPS | transitions | near/far chunks |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| pair01-bodycam | bodycam | 1648 | 0 | 8.343 | 15.520 | 21.341 | 22.471 | 824 | 824 | 427 | 18 | 109.87 | 0 | 18/45 |
| pair01-bodycam-75 | bodycam-75 | 1905 | 0 | 6.928 | 14.329 | 14.828 | 17.768 | 626 | 627 | 262 | 0 | 127.00 | 0 | 18/45 |
| pair01-bodycam-50 | bodycam-50 | 2016 | 0 | 6.299 | 14.664 | 14.902 | 16.669 | 452 | 456 | 346 | 0 | 134.40 | 0 | 18/45 |
| pair01-bodycam-balanced | bodycam-balanced | 1037 | 0 | 15.311 | 17.122 | 25.110 | 869.499 | 747 | 752 | 561 | 48 | 69.12 | 0 | 18/45 |
| pair02-bodycam-balanced | bodycam-balanced | 1653 | 0 | 8.340 | 16.627 | 16.826 | 25.114 | 906 | 933 | 199 | 14 | 110.20 | 0 | 18/45 |
| pair02-bodycam-50 | bodycam-50 | 1763 | 0 | 8.332 | 8.483 | 16.666 | 26.170 | 871 | 907 | 42 | 13 | 117.53 | 0 | 18/45 |
| pair02-bodycam-75 | bodycam-75 | 1420 | 0 | 8.361 | 25.000 | 25.109 | 31.331 | 847 | 859 | 408 | 111 | 94.67 | 0 | 18/45 |
| pair02-bodycam | bodycam | 1384 | 0 | 8.371 | 24.848 | 25.086 | 32.761 | 855 | 875 | 417 | 90 | 92.27 | 0 | 18/45 |
| pair03-bodycam | bodycam | 1444 | 0 | 8.362 | 16.770 | 25.049 | 32.826 | 894 | 917 | 371 | 60 | 96.27 | 0 | 18/45 |
| pair03-bodycam-75 | bodycam-75 | 1601 | 0 | 8.349 | 16.666 | 24.998 | 25.142 | 906 | 927 | 252 | 31 | 106.73 | 0 | 18/45 |
| pair03-bodycam-50 | bodycam-50 | 1800 | 0 | 8.330 | 8.429 | 8.474 | 8.529 | 866 | 908 | 0 | 0 | 120.00 | 0 | 18/45 |
| pair03-bodycam-balanced | bodycam-balanced | 1661 | 0 | 8.344 | 16.617 | 16.780 | 24.909 | 906 | 932 | 214 | 13 | 110.73 | 0 | 18/45 |

## GPU (delayed Metal timestamps; primary resident voxel pass)

- **bodycam**: p50=7.987 ms, p95=13.923 ms, p99=16.020 ms, max=18.881 ms
- **bodycam-75**: p50=6.792 ms, p95=12.162 ms, p99=14.299 ms, max=16.027 ms
- **bodycam-50**: p50=6.276 ms, p95=7.629 ms, p99=9.730 ms, max=12.942 ms
- **bodycam-balanced**: p50=6.676 ms, p95=12.749 ms, p99=14.336 ms, max=15.722 ms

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
- Scaled photoreal arms render the HDR scene target at the listed fraction of the 1920x1080 output (0.75 = 1440x810, 0.5 = 960x540) and let the bodycam post linear sampler upscale to full output; LCD/default rendering and full-quality output are unchanged. Presets: `high`=0.85/full far detail, `balanced`=0.75+far-detail LOD, `performance`=0.5+far-detail LOD.
- In far-edit arms `far-sync` produces fewer presented intervals because every edit burst stalls frames; compare p99/max and long-stall counts/FPS rather than raw >8.33 ms miss totals alone.

