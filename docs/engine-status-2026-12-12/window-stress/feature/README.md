# Windowed 1920x1080 frame-budget stress (far LOD + layered near)

- Generated: 2026-12-16 09:44:35 (local)
- Host: macOS-27.3-arm64-arm-64bit-Mach-O (arm64)
- App: `/Users/themoretheless/Documents/Sources/voxy/target/release/voxy_app` sha256 `f46b4fbc254390fb472f27dac5d9c957b1346a5be78c9eab235af6d12093732f`
- Display refresh assumption: 120 Hz (period 8.3333 ms); strict target 8.33 ms
- Mode: windowed 1920x1080 profile (`--profile-scenario terrain --stream-terrain`), physical window; not offscreen.
- Runs: 9 (3 alternating A/B pairs)
- Provenance: Archived from a feature-mode tool run with --output /private/tmp/ws_feature (3 alternating pairs BLF/FLB/BLF, --warmup 5 --seconds 30, 1920x1080 windowed FIFO/vsync on the built-in 120 Hz display); runs/ files are byte-identical copies and summary output was normalized to this durable path. Raw run_details[].app paths are the original target/release/voxy_app path at run time.
- Provenance: Evidence binary: target/release/voxy_app sha256 f46b4fbc254390fb472f27dac5d9c957b1346a5be78c9eab235af6d12093732f. Production app/shell/runtime/render source for that build is unchanged in the current tree (the only later terrain_window.rs edit was test-only). A later task-133 rebuild of target/release/voxy_app has sha256 5d6556b64b2544218173832b3b95719a8f9229822c6823daafda28d134defab0 because workspace dependencies changed; reproduce against the recorded source state/hash.
- Provenance: Host was shared with concurrent agents' builds during qualification; run-to-run variability is documented in window-stress.md (pair02 far-lod outlier: 18 intervals >12 ms, pair03 far-lod smooth).

## Strict 8.33 ms target status

The strict 8.33 ms target requires every presented interval to be below the 120 Hz refresh period (8.3333 ms). On a 120 Hz paced window the refresh quantum itself is 8.333 ms, so intervals cluster around 8.33 ms and any compositor/timer jitter exceeds 8.33 ms; strict pass is expected to fail unless the display runs faster than 120 Hz. Measured separately: median-cadence health (p50 ~8.33), p99/max and long-stall counts (>10/12/15/20/30 ms).

| arm | strict pass | refresh budget pass | p50 ms | p95 ms | p99 ms | median max ms | worst max ms | >8.3333 ms | >8.33 ms | >10 ms | >12 ms | >15 ms | >20 ms | >30 ms | FPS |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| baseline | FAIL | FAIL | 8.335 | 8.486 | 8.824 | 10.298 | 32.672 | 1819 | 1877 | 6 | 0 | 0 | 0 | 0 | 120.00 |
| layered | FAIL | FAIL | 8.336 | 8.450 | 8.914 | 11.592 | 16.631 | 1834 | 1889 | 4 | 0 | 0 | 0 | 0 | 120.00 |
| far-lod | FAIL | FAIL | 8.335 | 8.521 | 9.717 | 11.920 | 18.814 | 1815 | 1869 | 22 | 0 | 0 | 0 | 0 | 120.00 |

## A/B comparison: baseline vs layered (medians across runs)

- A: `baseline`
- B: `layered`

| metric | A | B | delta | change % |
|---|---:|---:|---:|---:|
| p50_ms | 8.335 | 8.336 | +0.001 | +0.02% |
| p95_ms | 8.486 | 8.450 | -0.036 | -0.42% |
| p99_ms | 8.824 | 8.914 | +0.090 | +1.02% |
| max_ms | 10.298 | 11.592 | +1.293 | +12.56% |
| mean_presented_fps | 120.000 | 120.000 | +0.000 | +0.00% |
| misses_over_refresh | 1819.000 | 1834.000 | +15.000 | +0.82% |
| misses_over_strict | 1877.000 | 1889.000 | +12.000 | +0.64% |
| over_10ms | 6.000 | 4.000 | -2.000 | -33.33% |
| over_12ms | 0.000 | 0.000 | +0.000 | n/a |
| over_15ms | 0.000 | 0.000 | +0.000 | n/a |
| over_20ms | 0.000 | 0.000 | +0.000 | n/a |
| over_30ms | 0.000 | 0.000 | +0.000 | n/a |

## A/B comparison: baseline vs far-lod (medians across runs)

- A: `baseline`
- B: `far-lod`

| metric | A | B | delta | change % |
|---|---:|---:|---:|---:|
| p50_ms | 8.335 | 8.335 | +0.000 | +0.00% |
| p95_ms | 8.486 | 8.521 | +0.036 | +0.42% |
| p99_ms | 8.824 | 9.717 | +0.893 | +10.12% |
| max_ms | 10.298 | 11.920 | +1.622 | +15.75% |
| mean_presented_fps | 120.000 | 120.001 | +0.001 | +0.00% |
| misses_over_refresh | 1819.000 | 1815.000 | -4.000 | -0.22% |
| misses_over_strict | 1877.000 | 1869.000 | -8.000 | -0.43% |
| over_10ms | 6.000 | 22.000 | +16.000 | +266.67% |
| over_12ms | 0.000 | 0.000 | +0.000 | n/a |
| over_15ms | 0.000 | 0.000 | +0.000 | n/a |
| over_20ms | 0.000 | 0.000 | +0.000 | n/a |
| over_30ms | 0.000 | 0.000 | +0.000 | n/a |

## Near / far workload

- **baseline**: near_layers=1, near_quads=2072, resident_chunks=9, terrain_transitions=2
- **layered**: near_layers=2, near_quads=2072, resident_chunks=18, terrain_transitions=2
- **far-lod**: near_layers=2, near_quads=2072, resident_chunks=18, terrain_transitions=2
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20446, masked_cells=27820, source_generated=181, cache_hits=19, cache_misses=26

## CPU preparation stages (median per-run p99 / max across runs)

### baseline

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0457 | 0.1038 | 0.2362 | 3601 |
| far_refresh | 0.0003 | 0.0006 | 0.0042 | 3601 |
| pose_admission | 0.0440 | 0.1089 | 0.1495 | 1801 |
| pose_caller_cpu | 0.0467 | 0.1108 | 0.1336 | 1801 |
| pose_family_certificate | 0.0440 | 0.1089 | 0.1495 | 1801 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 1801 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 1801 |
| pose_publication | 0.0638 | 0.1872 | 2.2420 | 3601 |
| pose_queue_writes | 0.0341 | 0.0859 | 2.1921 | 1801 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 1801 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 1801 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 1801 |
| rebuild_poll | 0.0008 | 0.0014 | 0.4048 | 3601 |
| terrain_window | 0.0002 | 0.0005 | 0.4185 | 3601 |
| vegetation_sync | 0.0016 | 0.0030 | 0.1040 | 3601 |
| water | 0.0000 | 0.0005 | 1.4223 | 3601 |

Top preparation spikes (ms, CSV frame): f1207=0.42, f1203=0.42, f958=0.41, f1199=0.41, f958=0.41, f1204=0.39

### layered

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0449 | 0.0618 | 0.0844 | 3601 |
| far_refresh | 0.0003 | 0.0006 | 0.0034 | 3601 |
| pose_admission | 0.0435 | 0.0520 | 0.0598 | 1801 |
| pose_caller_cpu | 0.0465 | 0.0549 | 0.0634 | 1801 |
| pose_family_certificate | 0.0435 | 0.0520 | 0.0598 | 1801 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 1801 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 1801 |
| pose_publication | 0.0602 | 0.0954 | 2.3323 | 3601 |
| pose_queue_writes | 0.0312 | 0.0439 | 2.2840 | 1801 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 1801 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 1801 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 1801 |
| rebuild_poll | 0.0008 | 0.0012 | 0.3529 | 3601 |
| terrain_window | 0.0002 | 0.0005 | 0.4780 | 3601 |
| vegetation_sync | 0.0018 | 0.0030 | 0.1077 | 3601 |
| water | 0.0000 | 0.0004 | 1.4896 | 3601 |

Top preparation spikes (ms, CSV frame): f1207=0.48, f1207=0.44, f1203=0.41, f1201=0.41, f1203=0.40, f1201=0.40

### far-lod

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0479 | 0.0917 | 0.2551 | 3601 |
| far_refresh | 0.0003 | 0.0006 | 0.0996 | 3601 |
| pose_admission | 0.0450 | 0.0977 | 0.1983 | 1800 |
| pose_caller_cpu | 0.0477 | 0.1005 | 0.1375 | 1800 |
| pose_family_certificate | 0.0450 | 0.0977 | 0.1983 | 1800 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 1800 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 1800 |
| pose_publication | 0.0639 | 0.1277 | 2.0897 | 3601 |
| pose_queue_writes | 0.0337 | 0.0738 | 2.0419 | 1800 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 1800 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 1800 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 1800 |
| rebuild_poll | 0.0008 | 0.0013 | 0.3578 | 3601 |
| terrain_window | 0.0003 | 0.0005 | 0.8153 | 3601 |
| vegetation_sync | 0.0017 | 0.0031 | 0.1118 | 3601 |
| water | 0.0000 | 0.0005 | 1.5127 | 3601 |

Top preparation spikes (ms, CSV frame): f1222=0.82, f1216=0.73, f1226=0.72, f1221=0.69, f1231=0.68, f1232=0.64

## Per-run results

| run | arm | frames | skipped | p50 | p95 | p99 | max | >8.3333 | >8.33 | >12 | >20 | FPS | transitions | near/far chunks |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| pair01-baseline | baseline | 3597 | 0 | 8.331 | 8.616 | 9.138 | 32.672 | 1753 | 1818 | 2 | 1 | 119.90 | 2 | 9/0 |
| pair01-layered | layered | 3600 | 0 | 8.333 | 8.431 | 8.919 | 11.592 | 1790 | 1889 | 0 | 0 | 120.00 | 2 | 18/0 |
| pair01-far-lod | far-lod | 3600 | 0 | 8.332 | 8.696 | 9.717 | 11.920 | 1777 | 1822 | 0 | 0 | 120.00 | 2 | 18/45 |
| pair02-far-lod | far-lod | 3595 | 0 | 8.335 | 8.521 | 11.666 | 18.814 | 1815 | 1869 | 18 | 0 | 119.83 | 2 | 18/45 |
| pair02-layered | layered | 3599 | 0 | 8.338 | 8.648 | 8.914 | 16.631 | 1834 | 1882 | 1 | 0 | 119.97 | 2 | 18/0 |
| pair02-baseline | baseline | 3600 | 0 | 8.335 | 8.486 | 8.824 | 10.298 | 1819 | 1880 | 0 | 0 | 120.00 | 2 | 9/0 |
| pair03-baseline | baseline | 3600 | 0 | 8.335 | 8.483 | 8.718 | 10.212 | 1822 | 1877 | 0 | 0 | 120.00 | 2 | 9/0 |
| pair03-layered | layered | 3600 | 0 | 8.336 | 8.450 | 8.499 | 10.725 | 1855 | 1919 | 0 | 0 | 120.00 | 2 | 18/0 |
| pair03-far-lod | far-lod | 3600 | 0 | 8.336 | 8.465 | 8.654 | 10.364 | 1850 | 1903 | 0 | 0 | 120.00 | 2 | 18/45 |

## GPU (delayed Metal timestamps; primary resident voxel pass)

- **baseline**: p50=1.710 ms, p95=4.433 ms, p99=5.024 ms, max=6.900 ms
- **layered**: p50=1.712 ms, p95=4.392 ms, p99=4.768 ms, max=6.750 ms
- **far-lod**: p50=1.728 ms, p95=4.405 ms, p99=5.282 ms, max=6.398 ms

## Notes / limitations

- Windowed run requires a real desktop window and physical GPU; headless CI cannot run this tool. Use `cargo test --locked -p voxy_render --lib metal_offscreen_...` for offscreen far/bodycam GPU checks.
- Presented intervals end at application present, include intervening skipped attempts, and are paced by the 120 Hz display/compositor; they are not display scanout timestamps and include compositor jitter.
- `render_cpu_ms` includes submission/presentation/acquire wait (median ~refresh period); it is not GPU execution time.
- GPU timestamps are delayed samples of the primary resident voxel pass only; vegetation stages are separate.
- Far edit refreshes run on a coalesced background worker; the main loop only polls and uploads the finished layer. Only edited chunks outside the near cutout columns trigger a refresh; near-cutout-only and neighbor-only invalidations are filtered to avoid a rebuild.

