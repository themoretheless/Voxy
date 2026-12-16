# GPU-resident AO/gradient host-path evidence — task-188 (round 30)

Offscreen Metal check of the task-187 GPU-resident scatter contract:
`female_render --secondary-motion --gpu-hair-render --snapshot` (GPU-resident
frames/exposure/colour) vs `female_render --secondary-motion --snapshot` (CPU
append stream), same preset and pose, composed hair BSDF on both. 576x768,
`Rgba8UnormSrgb`, release `target/release/examples/female_render`.

Commands (per `name`; `--hair-preset` uses `presets/<name>.json`, canonical
uses no preset):

```sh
target/release/examples/female_render --secondary-motion --snapshot cpu/<name>.png --hair-preset presets/<name>.json
target/release/examples/female_render --secondary-motion --gpu-hair-render --snapshot gpu/<name>.png --hair-preset presets/<name>.json
```

Presets are the frozen repo presets copied into `presets/`, plus derived
sensitivity presets: `braid-ao0.json` (`ao_strength = 0`), `ombre-nocolour.json`
and `salt-nocolour.json` (all colour-effect controls zeroed: `tip_*_delta`,
`highlight_strength`, `lowlight_strength`, `color_variation`).

## CPU vs GPU-resident parity (whole frame, pixels changing at all)

| preset | changed >3 | changed >8 | max diff | mean abs diff (hair mask) | mean luma CPU / GPU |
|---|---|---|---|---|---|
| canonical | 3835 | 595 | 16 | 0.33 | 140.9 / 141.2 |
| canonical-ao1 | 3836 | 595 | 16 | 0.33 | 140.9 / 141.2 |
| canonical-ao0 | 1 | 1 | 24 | 0.00 | 141.6 / 141.6 |
| braid | 1598 | 451 | 46 | 0.18 | 142.6 / 142.8 |
| braided-crown | 3974 | 1654 | 54 | 0.55 | 139.0 / 139.3 |
| french-braid | 1718 | 823 | 42 | 0.24 | 143.6 / 143.8 |
| dutch-braid | 1691 | 797 | 45 | 0.23 | 143.7 / 143.8 |
| braided-bun | 1688 | 800 | 51 | 0.24 | 143.5 / 143.7 |
| chignon | 2708 | 1240 | 57 | 0.35 | 141.3 / 141.6 |
| soft-waves | 7510 | 3585 | 66 | 1.13 | 133.8 / 134.4 |
| ombre | 16439 | 11104 | 96 | 3.62 | 126.6 / 128.1 |
| salt-and-pepper | 6308 | 3101 | 48 | 0.87 | 139.3 / 139.9 |

`bob-with-bangs` (502 guides, 2,530,080 hair vertices) and `high-ponytail` (505,
2,545,200) cannot run the single-buffer GPU-resident path: the packed
`FiberSurfaceInput` is ~53.3 B per hair vertex (~134.8 MB / ~135.6 MB) and
exceeds Metal's 128 MiB `max_storage_buffer_binding_size`; the host returns
`InvalidBuffer` before any draw (CPU snapshots exist; failing logs are kept in
`logs/gpu-bob-with-bangs.log` / `logs/gpu-high-ponytail.log`). This is a
single-buffer packing limitation (split buffers or packed uint8/vec4
exposure/offsets needed).

## AO and gradient/colour sensitivity

`affected_px` = pixels where the two states differ at all; luma is Rec.709 on
sRGB 0..255; `Δ%` = mean luma on / off over affected pixels; R/B = mean linear
red/blue ratio on affected pixels.

| test | path | affected px | mean luma on / off | Δ% | >8 px | max diff | R/B on / off |
|---|---|---|---|---|---|---|---|
| ombre gradient on/off | cpu | 18814 | 78.7 / 59.6 | +32.1% | 16207 | 112 | 1.68 / 1.62 |
| ombre gradient on/off | gpu | 18805 | 83.7 / 63.6 | +31.5% | 16436 | 105 | 1.67 / 1.61 |
| salt-and-pepper gradient on/off | cpu | 7855 | 86.4 / 76.7 | +12.7% | 5226 | 56 | 1.15 / 1.25 |
| salt-and-pepper gradient on/off | gpu | 7849 | 91.3 / 80.8 | +12.9% | 5359 | 49 | 1.15 / 1.25 |
| canonical AO on/off | cpu | 4336 | 54.5 / 64.1 | -15.0% | 2884 | 66 | 1.73 / 1.71 |
| canonical AO on/off | gpu | 4327 | 59.4 / 64.2 | -7.4% | 800 | 55 | 1.72 / 1.71 |
| braid AO on/off | cpu | 2646 | 36.6 / 49.0 | -25.3% | 1763 | 74 | 2.52 / 2.34 |
| braid AO on/off | gpu | 2455 | 40.2 / 49.8 | -19.2% | 1399 | 71 | 2.43 / 2.31 |

- **Gradient/highlight colour parity is excellent**: ombre on-vs-off affects
  18,814 px (CPU) vs 18,805 px (GPU) with the same mean-luma delta (+32.1% vs
  +31.5%) and nearly identical R/B (1.676 vs 1.670); salt-and-pepper (+12.7% vs
  +12.9%) matches R/B (1.150/1.247 vs 1.151/1.245) to three decimals.
  Guide-level arc gradient/highlight is live on the GPU-resident path.
  Per-fibre hue/clump colour variation is reduced to the guide base on GPU for
  non-default colour presets (documented reduction), which explains the
  moderate ombre CPU↔GPU difference (max ~96/255 on gradient lengths).
  **Non-default pigment at AO off still differs**: committed `braid-ao0`
  CPU↔GPU = 2,439 px differ (454 >3, 227 >8, max 43) — that is guide-level
  hue/clump colour reduction, not AO. The committed default-pigment
  `canonical-ao0` pair is near-exact: 1 px >3 (and >8), max 24, only 4 px
  differ at all, mean abs diff on the hair mask 0.0 (a thin-edge float
  residual; an earlier ad-hoc default-pigment check read 0 px >3 / max 1 but
  was not committed).
- **AO is present on both paths** but the snapshot-path magnitude differs on
  clean default-pigment geometry: canonical AO on/off affects 4,336 px (CPU)
  vs 4,327 px (GPU), darkening mean luma −15.0% (CPU) vs −7.4% (GPU) (≈0.49×);
  `braid` AO on/off affects 2,646 vs 2,455 px, −25.3% vs −19.2% (0.76×, also
  mixed with guide-level hue reduction). An ad-hoc default-pigment copper
  check earlier read +17.6% vs +8.0% (4,337 vs 4,325 px). The producer exposure
  stream is identical to CPU append alpha (dedicated check: 590,940 samples, 0
  mismatches, range 0.15..1.0), the generator's controlled
  `resident_groom_draw_matches_cpu_on_two_poses` parity test passes **with AO
  ON** (tick31 0/255; tick1 5/255, 83 channels/44 px), and committed
  `canonical-ao0` is near-exact (1 px >3, max 24). The remaining AO magnitude
  difference is confined to the snapshot draw path (implied vertex alpha
  compressed relative to CPU), not the producer or composed BSDF; documented
  as a residual.
- Default canonical snapshot (`canonical-ao1`/`canonical`): CPU↔GPU differs in
  3,836 px >3 / 595 >8, max 16, mean abs diff 0.33 on the hair mask (mostly
  the AO magnitude above + thin-strand float differences); `canonical-ao0` is
  near-exact (1 px >3, max 24). Other fitting style snapshots differ by
  1.6-7.5k px >3 (max 42-66) from guide-level hue reduction + AO magnitude +
  float; ombre max 96, salt 48.

## Provenance

`provenance.json` (`voxy.hair.gpu-resident.v1`) records generated UTC, commands,
filtered git status/diff (external anatomy/HDR WIP excluded), the
`female_render` release binary hash, preset hashes (repo + derived), relevant
sources (`female_hair.rs`, `hair_colour.rs`, `hair_parameters.rs`,
`hair_generator*.rs`, `fiber_surface.{rs,wgsl}`, `fiber_surface_transfer.wgsl`,
`female_demo/presentation.rs`, `female_render.rs`, `female_scene/frame.rs`,
`hair_bsdf.rs/.wgsl`, `female_hair_material*.wgsl`, `hair-controls.json`,
`Cargo.lock`) and every output (PNGs, logs, metrics, README) with SHA-256.
Staleness: re-hash and compare.

## Residuals

1. Single-buffer limit: `≥~500` guides (`bob-with-bangs`, `high-ponytail`)
   fail `--gpu-hair-render` with `InvalidBuffer` (>128 MiB binding).
2. Snapshot AO magnitude ~0.5× CPU on default pigment (canonical AO on/off
   −15.0% CPU vs −7.4% GPU; affected 4,336 vs 4,327 px) while the exposure
   stream is identical and the controlled AO-ON parity test passes (tick31
   0/255); `canonical-ao0` is near-exact (1 px >3, max 24); non-default
   `braid-ao0` differs 2,439 px (454 >3, 227 >8, max 43) from guide-level hue
   reduction, not AO. ROOT CAUSE not in producer/exposure/composed BSDF;
   snapshot host draw path only.
3. Per-fibre hue/clump colour variation reduced to guide level on GPU for
   non-default colour presets (CPU append exact).
