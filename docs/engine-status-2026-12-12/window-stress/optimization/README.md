# Windowed 1920x1080 frame-budget stress (far LOD + layered near)

- Generated: 2026-12-16 09:52:48 (local)
- Host: macOS-27.3-arm64-arm-64bit-Mach-O (arm64)
- App (before): `pre-optimization build copy (temp /private/tmp/voxy_app_before; not committed)` sha256 `aa969a92ce4ae68bf59eb9f1d15545c0df80705be0de73e91c0e29bb88158eb2`
- App (after): `target/release/voxy_app build at 09:35 (run copy /private/tmp/voxy_app_after)` sha256 `f46b4fbc254390fb472f27dac5d9c957b1346a5be78c9eab235af6d12093732f`
- Display refresh assumption: 120 Hz (period 8.3333 ms); strict target 8.33 ms
- Mode: windowed 1920x1080 profile (`--profile-scenario terrain --stream-terrain`), physical window; not offscreen.
- Runs: 10 (5 alternating A/B pairs)
- Provenance: Archived from an A/B tool run with --output /private/tmp/ws_ab (--before-app /private/tmp/voxy_app_before --after-app /private/tmp/voxy_app_after --compare-arm far-lod --pairs 5 --warmup 5 --seconds 30); runs/ files are byte-identical copies, summary output was normalized to this durable path, and run_details[].app keeps the temp binary paths used at run time.
- Provenance: Binaries (temp copies, not committed; sha256 recorded): before = pre-optimization build with round-21 telemetry but synchronous far refresh and unfiltered dirty-neighbor far invalidation (aa969a92...); after = build from base 1acf145e + telemetry + far-dirty revision filter + coalesced background far refresh (f46b4fbc...).
- Provenance: Production app source is unchanged since the after build; the only later terrain_window.rs edits are #[cfg(test)] tests and assert_eq. A task-133 cargo build --release of target/release/voxy_app now yields sha256 5d6556b6... because workspace dependencies (physics/gameplay) changed; the archived A/B numbers belong to aa969a92... vs f46b4fbc....
- Provenance: ab_comparison.json equals summary['compare'] (aggregate before-vs-after comparison produced by this A/B run). It is NOT the output shape of the --compare-before/--compare-after mode, which compares two summary files by matching arm names (see compare_summaries in the tool).

## Strict 8.33 ms target status

The strict 8.33 ms target requires every presented interval to be below the 120 Hz refresh period (8.3333 ms). On a 120 Hz paced window the refresh quantum itself is 8.333 ms, so intervals cluster around 8.33 ms and any compositor/timer jitter exceeds 8.33 ms; strict pass is expected to fail unless the display runs faster than 120 Hz. Measured separately: median-cadence health (p50 ~8.33), p99/max and long-stall counts (>10/12/15/20/30 ms).

| arm | strict pass | refresh budget pass | p50 ms | p95 ms | p99 ms | median max ms | worst max ms | >8.3333 ms | >8.33 ms | >10 ms | >12 ms | >15 ms | >20 ms | >30 ms | FPS |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| before | FAIL | FAIL | 8.334 | 8.484 | 9.370 | 32.169 | 32.574 | 1823 | 1865 | 12 | 8 | 4 | 2 | 1 | 119.83 |
| after | FAIL | FAIL | 8.335 | 8.470 | 8.697 | 10.816 | 16.654 | 1815 | 1875 | 3 | 0 | 0 | 0 | 0 | 120.00 |

## A/B comparison: before vs after (medians across runs)

- A: `before`
- B: `after`

| metric | A | B | delta | change % |
|---|---:|---:|---:|---:|
| p50_ms | 8.334 | 8.335 | +0.000 | +0.00% |
| p95_ms | 8.484 | 8.470 | -0.014 | -0.17% |
| p99_ms | 9.370 | 8.697 | -0.673 | -7.18% |
| max_ms | 32.169 | 10.816 | -21.353 | -66.38% |
| mean_presented_fps | 119.835 | 120.001 | +0.166 | +0.14% |
| misses_over_refresh | 1823.000 | 1815.000 | -8.000 | -0.44% |
| misses_over_strict | 1865.000 | 1875.000 | +10.000 | +0.54% |
| over_10ms | 12.000 | 3.000 | -9.000 | -75.00% |
| over_12ms | 8.000 | 0.000 | -8.000 | -100.00% |
| over_15ms | 4.000 | 0.000 | -4.000 | -100.00% |
| over_20ms | 2.000 | 0.000 | -2.000 | -100.00% |
| over_30ms | 1.000 | 0.000 | -1.000 | -100.00% |

## Near / far workload

- **before**: near_layers=2, near_quads=2072, resident_chunks=18, terrain_transitions=2
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20446, masked_cells=27820, source_generated=181, cache_hits=19, cache_misses=26
- **after**: near_layers=2, near_quads=2072, resident_chunks=18, terrain_transitions=2
  - far_lod: layers=2, macro_candidates=49, macro_chunks=45, quads=20446, masked_cells=27820, source_generated=181, cache_hits=19, cache_misses=26

## CPU preparation stages (median per-run p99 / max across runs)

### before

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0460 | 0.0980 | 0.1750 | 3596 |
| far_refresh | 0.0001 | 0.0003 | 31.5826 | 3596 |
| pose_admission | 0.0445 | 0.1080 | 0.1812 | 1799 |
| pose_caller_cpu | 0.0470 | 0.1107 | 0.1733 | 1799 |
| pose_family_certificate | 0.0445 | 0.1080 | 0.1812 | 1799 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 1799 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 1799 |
| pose_publication | 0.0623 | 0.1841 | 3.1184 | 3596 |
| pose_queue_writes | 0.0321 | 0.0822 | 3.0129 | 1799 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 1799 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 1799 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 1799 |
| rebuild_poll | 0.0008 | 0.0014 | 0.4158 | 3596 |
| terrain_window | 0.0002 | 0.0005 | 0.6828 | 3596 |
| vegetation_sync | 0.0017 | 0.0034 | 0.1281 | 3596 |
| water | 0.0000 | 0.0005 | 1.4498 | 3596 |

Top preparation spikes (ms, CSV frame): f1197=31.70, f1197=31.69, f1198=31.65, f1195=31.17, f2399=30.85, f1198=30.17

### after

| stage | p50 ms | p99 ms | max ms | samples |
|---|---:|---:|---:|---:|
| actor_animation | 0.0461 | 0.0625 | 0.1738 | 3601 |
| far_refresh | 0.0003 | 0.0006 | 0.0943 | 3601 |
| pose_admission | 0.0437 | 0.0527 | 0.1605 | 1801 |
| pose_caller_cpu | 0.0463 | 0.0556 | 0.1430 | 1801 |
| pose_family_certificate | 0.0437 | 0.0527 | 0.1605 | 1801 |
| pose_join_cpu | 0.0000 | 0.0000 | 0.0000 | 1801 |
| pose_join_wall | 0.0000 | 0.0000 | 0.0000 | 1801 |
| pose_publication | 0.0609 | 0.0971 | 2.1155 | 3601 |
| pose_queue_writes | 0.0332 | 0.0503 | 2.0732 | 1801 |
| pose_spawn_wall | 0.0000 | 0.0000 | 0.0000 | 1801 |
| pose_worker_cpu_sum | 0.0000 | 0.0000 | 0.0000 | 1801 |
| pose_worker_launch_max | 0.0000 | 0.0000 | 0.0000 | 1801 |
| rebuild_poll | 0.0008 | 0.0013 | 0.3999 | 3601 |
| terrain_window | 0.0003 | 0.0005 | 0.7252 | 3601 |
| vegetation_sync | 0.0018 | 0.0030 | 0.1103 | 3601 |
| water | 0.0000 | 0.0004 | 1.5785 | 3601 |

Top preparation spikes (ms, CSV frame): f1224=0.73, f1221=0.73, f1234=0.72, f1236=0.72, f1240=0.70, f1223=0.69

## Per-run results

| run | arm | frames | skipped | p50 | p95 | p99 | max | >8.3333 | >8.33 | >12 | >20 | FPS | transitions | near/far chunks |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| pair01-before | before | 3596 | 0 | 8.335 | 8.484 | 10.380 | 31.507 | 1823 | 1865 | 16 | 2 | 119.87 | 2 | 18/45 |
| pair01-after | after | 3600 | 0 | 8.335 | 8.470 | 8.592 | 10.440 | 1831 | 1888 | 0 | 0 | 120.00 | 2 | 18/45 |
| pair02-after | after | 3599 | 0 | 8.333 | 8.487 | 8.841 | 16.654 | 1794 | 1849 | 1 | 0 | 119.97 | 2 | 18/45 |
| pair02-before | before | 3597 | 0 | 8.333 | 8.482 | 9.370 | 32.123 | 1781 | 1855 | 7 | 2 | 119.90 | 2 | 18/45 |
| pair03-before | before | 3593 | 0 | 8.333 | 8.611 | 9.943 | 32.574 | 1792 | 1856 | 9 | 4 | 119.77 | 2 | 18/45 |
| pair03-after | after | 3600 | 0 | 8.335 | 8.672 | 8.809 | 10.999 | 1815 | 1844 | 0 | 0 | 120.00 | 2 | 18/45 |
| pair04-after | after | 3600 | 0 | 8.334 | 8.470 | 8.697 | 10.816 | 1811 | 1875 | 0 | 0 | 120.00 | 2 | 18/45 |
| pair04-before | before | 3595 | 0 | 8.334 | 8.478 | 8.731 | 32.182 | 1828 | 1897 | 8 | 2 | 119.83 | 2 | 18/45 |
| pair05-before | before | 3595 | 0 | 8.335 | 8.515 | 8.772 | 32.169 | 1839 | 1906 | 8 | 2 | 119.83 | 2 | 18/45 |
| pair05-after | after | 3600 | 0 | 8.337 | 8.456 | 8.503 | 10.468 | 1863 | 1933 | 0 | 0 | 120.00 | 2 | 18/45 |

## GPU (delayed Metal timestamps; primary resident voxel pass)

- **before**: p50=1.730 ms, p95=4.515 ms, p99=5.296 ms, max=7.212 ms
- **after**: p50=1.730 ms, p95=4.401 ms, p99=5.272 ms, max=6.390 ms

## Notes / limitations

- Windowed run requires a real desktop window and physical GPU; headless CI cannot run this tool. Use `cargo test --locked -p voxy_render --lib metal_offscreen_...` for offscreen far/bodycam GPU checks.
- Presented intervals end at application present, include intervening skipped attempts, and are paced by the 120 Hz display/compositor; they are not display scanout timestamps and include compositor jitter.
- `render_cpu_ms` includes submission/presentation/acquire wait (median ~refresh period); it is not GPU execution time.
- GPU timestamps are delayed samples of the primary resident voxel pass only; vegetation stages are separate.
- Far edit refreshes run on a coalesced background worker; the main loop only polls and uploads the finished layer. Only edited chunks outside the near cutout columns trigger a refresh; near-cutout-only and neighbor-only invalidations are filtered to avoid a rebuild.

