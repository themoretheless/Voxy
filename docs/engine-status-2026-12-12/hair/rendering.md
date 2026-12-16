# Photoreal hair BSDF: material controls and old-vs-new Metal evidence

Round 29 wires `HairSurfaceMaterial` (`roughness`, `cuticle`) and the
generator's per-fibre exposure/AO and colour-gradient channels into the shared
physically based hair BSDF, keeping the `Transform` ABI, vertex layout and
default-material constants unchanged. Both hair materials use the same BSDF:
`FEMALE_HAIR_MATERIAL_SHADER` (`female_hair_material.wgsl`, geometric arc
tangent) and `FEMALE_HAIR_MATERIAL_TANGENT_SHADER`
(`female_hair_material_tangent.wgsl`, explicit solved director); non-default
materials are composed per preset through
`voxy_demos::hair_material_shader(&HairSurfaceMaterial)` /
`hair_material_tangent_shader(&HairSurfaceMaterial)`.

This revision includes verifier round-29 fixes (task-184):

- **F1** — legacy evidence shaders now emit opaque alpha `1.0` (the opaque
  pipeline is `BlendState::ALPHA_BLENDING`; vertex `color.a` now carries AO in
  `[0.15, 1]`), so the old baseline is no longer alpha-blended by AO. All old
  PNGs/metrics were regenerated.
- **F2** — prelit `female_material.wgsl` hair branch returns opaque RGBA with
  AO as darkening (`mix(0.35, 1, color.a)`); opaque-AO darkening is verified
  offscreen. `hair_render` now draws dedicated partitioned hair with the
  composed BSDF; `sync_hair_material` compares shader-consuming constants only.
- **F5** — roughness mapping uses per-lobe width compensation plus a deliberate
  high-r softening attenuation; high roughness no longer boosts pixel-mean
  luminance (evidence A/B low→high +23%/+20% around a default that sits between
  them; hair close-up r=0.12 −11.4%, r=0.80 −7.2%, low→high +4.8%; integrated
  view-sphere energy is ~1.00× default at r≤0.35 and ~0.69× at r=0.80).
- **F6/F7** — counts/size wording fixed (`47.16 MiB / 49.45 MB`); test logs have
  command headers; provenance git status/diff snapshots filter external
  anatomy/HDR WIP paths.

Artifacts:

- BSDF and mapping: `crates/voxy_demos/src/hair_bsdf.wgsl` (WGSL template with
  a delimited `MATERIAL CONSTANTS` block), `hair_bsdf.rs` (`HairMaterial`,
  `from_controls`, composer, CPU mirror) and `hair_bsdf_tests.rs` (12 CPU/GPU
  tests).
- Materials: `female_hair_material.wgsl`, `female_hair_material_tangent.wgsl`,
  `lib.rs` (exports). Hosts: `female_scene/gpu.rs` + `frame.rs`,
  `female_material.wgsl` (prelit), `female_render.rs`, `hair_render.rs`,
  `hair_gallery.rs`, `female_groom_gpu_tests.rs`; model/contract in
  `docs/hair.md`.
- Evidence renderer: `hair_bsdf_evidence.rs` +
  `hair_bsdf_evidence/provenance.rs` + legacy baseline
  `hair_bsdf_evidence/legacy_{base,tangent}.wgsl`.
- Evidence: `evidence/rendering/` (60 PNGs at 1920x1080, `report.md`,
  `metrics.json`, `provenance.json`; 62 outputs, **49,446,180 bytes = 47.16 MiB
  = 49.45 MB**), `evidence/host-paths/` (F2 offscreen checks: prelit AO,
  `hair_render` A/B, `female_render --secondary-motion` A/B + `metrics.json` +
  `README.md`) and `evidence/tests/` (gates with command headers).

## Model and formulas

The shared module defines no bindings or entry points. Per fragment:

- **Longitudinal R/TT/TRT Gaussian lobes** at `theta_h = 2a, -a, -3a` with
  widths `beta, beta/2, 2 beta`, mirrored from
  `female_hair::marschner_longitudinal_lobes`. Defaults: tilt `a = -0.052 rad`,
  longitudinal roughness `beta = 0.105 rad` (injected from material).
- **Azimuthal d'Eon/Marschner N distributions** (`N_R = 0.25|c|`, TT Gaussian
  at `c = 0`, TRT Gaussian at `|c| = 0.5`), normalised to unit peak; default
  `beta_n = 0.20` (injected). R's azimuthal shape is roughness-independent.
- **Fresnel** Schlick, `F0 = 0.0456` (`n ≈ 1.543`); R by `F`, TT/TRT by
  `(1-F)^2`, TRT also by `F`.
- **Melanin absorption**: vertex `color.rgb` inverted through the frozen
  task-173 pigment contract; TT uses the cuticle filter
  `exp(-sigma_a * cuticle_path_mm)`, TRT the internal `0.26 mm` path. Since
  task-181 `color.rgb` includes root→tip gradient, highlight/lowlight ribbons
  and per-clump/fibre variation; `(E, P)` is an effective estimate.
- **Elliptical glint** `1 + 1.8 e max(cos(2 phi_h), 0)^2`, base aspect `0.84`,
  period 180°, scaled by `glint_strength`.
- **Dual-scattering** Zinke `T_f = a_f^n exp(-n(1-a_f))` with defaults
  `a_f = 0.82`, `density = 0.75`, `depth = 6.0`; `n = density * depth *
  (1.2 - 0.5 AO)`; `mix(1, T_f, 0.55)` attenuates TT and `(1 - T_f)` feeds sky
  glow.
- **Kajiya-Kay diffuse** `0.25 + 0.75 cos(theta_i)` under the fixed key light,
  plus hemispheric ambient and multiple scattering.
- **Per-fibre variation** (hash of colour + arc) around material bases: tilt
  `0.56..1.56x`, long roughness `0.82..1.18x`, az roughness `0.85..1.15x`,
  aspect `0.805..0.875`.
- **Exposure/AO** from vertex `color.a`: `ao = 1 - HAIR_AO_STRENGTH * (1 -
  clamp(a, 0, 1))`, default strength `1.0`; multiplies total response and
  deepens dual depth. Task-181 CPU append emits AO in `[0.15, 1.0]`
  (`ao_strength = 0` → `1.0`); the resident GPU scatter stream still emits
  `1.0`. The material writes opaque alpha `1.0`.
- **Soft highlight shoulder**: identity below `0.42`, exponential roll-off
  over `0.38`, clamped `0.98`.

### Material mapping (`HairParameters::{roughness, cuticle}` → shader constants)

`HairMaterial::from_controls(roughness, cuticle)` mirrors the WGSL injection;
`(0.35, 0.5)` reproduces every round-28 constant exactly
(`hair_material_shader(&default)` is byte-identical to
`FEMALE_HAIR_MATERIAL_SHADER`). With `r, c` clamped `0..=1`, `r_ratio = r/0.35`,
`k = 0.5 + c`:

| constant | mapping | default |
|---|---|---|
| `HAIR_AZ_ROUGHNESS` | `clamp(0.20 * r_ratio, 0.05, 0.50)` | 0.20 |
| `HAIR_LONG_ROUGHNESS` | `clamp(0.105 * r_ratio, 0.05, 0.25)` | 0.105 |
| `HAIR_DUAL_DENSITY` | `0.75 * clamp(r_ratio, 0.6, 1.4)` | 0.75 |
| `HAIR_DUAL_DEPTH` | `6.0 * clamp(r_ratio, 0.6, 1.4)` | 6.0 |
| `HAIR_DUAL_FORWARD` | `clamp(0.82 + 0.10 * (r_ratio - 1), 0.70, 0.90)` | 0.82 |
| R lobe gain | `2.2 * (0.65 + 0.70 c) * r_energy` | 2.2 |
| TT lobe gain | `1.35 * tt_trt_energy` | 1.35 |
| TRT lobe gain | `5.5 * (0.70 + 0.60 c) * tt_trt_energy` | 5.5 |
| `HAIR_CUTICLE_TILT` / path / glint | `-0.052 k` / `0.012 k mm` / `k` | -0.052 / 0.012 / 1.0 |
| `HAIR_AO_STRENGTH` | injectable override (default 1.0) | 1.0 |

Roughness energy/luminance calibration:

- `r_energy = clamp(0.105 / long, 0.08, 2.2)` — R's integral scales with
  longitudinal width only (its azimuthal `|c|` shape is roughness-independent).
- `tt_trt_energy = clamp((0.105 * 0.20) / (long * az), 0.08, 6.8)` — TT/TRT
  integrate with both widths.
- For `r > 0.35`, both are multiplied by the extra softening attenuation
  `(r/0.35)^-0.55`. A broad unit-peak sheen covers more pixels; without this
  attenuation r=0.80 rendered ~40% brighter in mean pixel luminance.
- Measured view-sphere integrated energy ratios vs default: r=0.12 `0.997`,
  r=0.22 `0.991`, r=0.35 `1.000`, r=0.60 `0.793`, r=0.80 `0.689`, r=1.00
  `0.646` — high-r integrated energy is deliberately *below* default rather
  than boosted.
- Rendered pixel-mean luminance (hair close-up A/B, `hair_render`, copper-red):
  r=0.12 `-11.4%`, r=0.35 `0%`, r=0.80 `-7.2%`, low→high `+4.8%`. Evidence
  A/B front: r=0.12 `0.192` → r=0.80 `0.236` (`+23.1%`); default canonical
  front is `0.221`, so the high-r state is `+7%` vs default and the low-r state
  `-13%`. Low r narrows/sharpens highlights; high r broadens/dims peaks.
- The high-r attenuation is an artistic luminance calibration, **not** pure
  energy conservation; the mapping and compensation are stylised.

## Wiring and host paths

- **Composer** (`voxy_demos`): `hair_material_shader`,
  `hair_material_tangent_shader`, `*_with_params`, `hair_bsdf_shader_with_material`
  / `_with_params`, `HairMaterial`, `FemaleDemo::hair_surface_material()` /
  `hair_parameters()`. Only `const` lines inside the delimited block are
  replaced; `Transform`, vertex layout, entry points and pipeline are unchanged.
  `FEMALE_HAIR_MATERIAL_SHADER` / `_TANGENT` remain default-material strings
  (`bodycam` uses the default base shader).
- **`female_scene/gpu.rs` + `frame.rs`**: resident/async hair paths compose the
  active material; `sync_hair_material` recompiles on changes to the derived
  `HairMaterial` only (shader-consuming roughness/cuticle/AO constants), so
  `strand_radius_m`/`fibre_color_linear` changes do not recompile. Covered by
  `hair_material_recompile_key_uses_only_shader_constants`.
- **`hair_render.rs`** (task-184): partitions the mesh
  (`full_model_worker::partition_hair`), draws body + hair separately and sets
  the composed `hair_material_shader(&model.hair_surface_material())` on the
  hair geometry (same pattern as `female_render`'s secondary path), so
  `--hair-preset` roughness/cuticle now affect it. Verified offscreen:
  roughness 0.12→0.80 changes 51,599 pixels (max diff 107); hair-mask mean luma
  r=0.12 `21.20` (−11.4%), r=0.35 `23.94` (0%), r=0.80 `22.22` (−7.2%).
- **Prelit hair branch** (`female_material.wgsl`, `uv.x == -7`): now
  `rgba(texel.rgb * color.rgb * mix(0.35, 1, clamp(color.a, 0, 1)), 1.0)` —
  opaque alpha, AO darkening instead of transparency. Used by
  `hair_constructor` (`FemaleScene::animation()`), default `female_render` and
  `female_render --film`: **no BSDF, so no roughness/cuticle**; vertex RGB
  (gradient/highlight/lowlight/variation) and opaque AO approximation still
  apply. Verified offscreen (`female_render` default snapshot, 576x768,
  copper-red `ao_strength` 1 vs 0): 2,573 pixels change by >3/255 (846 >6, 439
  >8, max 30); **100% of changed pixels are darker with AO on** (mean luma
  57.83 vs 61.96 over changed pixels, −6.7%); all changes inside the
  head+strand region; pre-fix `texel*in.color` was alpha-blended by AO.
- **Composed hosts**: `hair_render`, `female_render --secondary-motion`
  (without `--film`), `female_render --gpu-hair-render`, `hair_gallery`, and
  the evidence renderer. `female_render --secondary-motion` A/B: roughness
  0.12→0.80 changes 3,888 px, mean hair-mask luma `60.65` vs `69.65`
  (`+14.8%`), 85.5% darker at low r.
- **`skin_hair.wgsl` / `voxel_photoreal` body hair path is unchanged**
  (short-coat/far-LOD, no per-fibre tangent/AO stream).
- **Resident GPU scatter** (`VOXY_RESIDENT_HAIR`, `--gpu-hair-render`) still
  emits `color.a = 1.0` and the fixed base colour; AO/gradient/highlight
  controls apply on the CPU append path only (composed roughness/cuticle
  constants still apply there).

## Tests and gates

- `crates/voxy_demos/src/hair_bsdf_tests.rs` — 12 tests pass:
  - pigment inversion/absorption/lobes/Fresnel/glint/dual-scattering/assembled
    shading/boundedness (round-28 coverage);
  - `material_mapping_and_composer_are_consistent`: defaults equal round-28;
    all mapped constants in range; non-default `(0.12, 0.85)` injects
    `AZ 0.068571`, `LONG 0.050000`, `TILT -0.070200`, `GLINT 1.350000`,
    `R_GAIN 5.751900`, `TT_GAIN 8.268749`, `TRT_GAIN 40.761871`,
    `AO_STRENGTH 1.000000`; ABI/entry points intact; default composition
    byte-identical to published default shaders;
  - `material_controls_change_shading`: roughness low > high on-peak, high >
    low tail; cuticle raises highlight energy; AO strength 1 dims, 0 equals
    exposed; dual density/depth and glint change shading; all bounded `<=0.98`;
  - `roughness_does_not_boost_high_r_energy`: view-sphere integrated energy
    ratios as listed above; high-r held below default; no high-r boost;
  - `hair_material_recompile_key_uses_only_shader_constants`: geometry/colour
    ignored, roughness/cuticle/AO override change the key;
  - `wgsl_bsdf_matches_cpu_reference_on_gpu`: 162 outputs, worst relative error
    `7.12e-4`;
  - `wgsl_material_parameters_match_cpu_on_gpu`: real Metal composed shaders
    for default, `r=0.85/c=0.90`, and `r=0.10/c=0.10/ao_strength=0`; 72 outputs
    each, worst errors `2.59e-4`, `2.58e-4`, `2.06e-3` (tol `6e-3`).
- `crates/voxy_render/tests/hair_bsdf_shader.rs`: naga parse/validate of
  template + both default materials; material-block markers and all 19
  injectable constant names checked; template remains binding/entry-free.
- **GPU groom parity** (`resident_groom_draw_matches_cpu_on_two_poses`,
  `--ignored`): uses composed tangent shader with `ao_strength = 0` (GPU
  scatter alpha stays 1.0). Settled `tick=31`: `0/255` max error, 0 differing
  channels/pixels of 59,195 occupied. Initial `tick=1`: `6/255` max error,
  186 differing channels in 94 pixels of 59,970 occupied (0.16% of occupied
  pixels; test bounds `<=8/255` and `<2%`). Residual isolated to interpolated
  section normals at a few initial-pose vertices.
- **Gates** (logs with command/UTC/head headers in `evidence/tests/`):
  `hair-bsdf-tests.log` 12 passed; `hair-bsdf-naga.log` 1 passed;
  `groom-gpu-parity.log` 1 passed; `lib-tests.log` `voxy_demos` 273 passed,
  `voxy_render` 418 passed; `clippy-workspace.log` clean; `examples-build.log`
  clean (`female_render`, `hair_render`, `hair_gallery`, `hair_constructor`,
  `hair_bsdf_evidence`, `bodycam`); `boundary.log` passed (11 owners,
  47 packages); `fmt.log` 0 diffs; `depgraph.log` 4/5, known environment
  failure `vendored_wgpu_patches_preserve_core_device_identity_and_metal_surface_autorelease`
  (`vendor/wgpu/src/backend/wgpu_core.rs` absent), unrelated.

## Evidence protocol

- Metal offscreen, Apple M4 Max, `Rgba8UnormSrgb`, MSAA 4, 1920x1080; full
  character groom (60 followers/guide); body `female_eyes::MATERIAL_SHADER` +
  complexion atlas; clear `(0.08, 0.10, 0.14)`.
- 8 old-vs-new configs: canonical, `bob`, `curly`, `copper-red`, `jet-black`,
  `platinum-blonde`, `fishtail-braid`, `brown-to-blonde-ombre`; 3 views; each
  renders body-only, legacy base, new base, legacy tangent, new tangent.
  Legacy baseline = `legacy_{base,tangent}.wgsl`, which now emits **opaque
  alpha 1.0** and ignores vertex AO/material (true round-28 behavior).
- 6 material A/B configs on canonical geometry: roughness 0.12 / 0.80 and
  cuticle 0.10 / 0.90 on front+side; `ao_strength` 1 / 0 on front. Only
  `new_base` PNGs saved; old-baseline frames compared in memory.
- Cameras: hair-bounds framing, 34° vertical FOV, distance 0.52–0.95 m:
  canonical/pigment 0.842 m; bob 0.636 m; curly 0.718 m; fishtail-braid
  0.906 m; brown-to-blonde-ombre 0.950 m.
- Mask: pixels where full render differs from body-only by >3/255. Metrics:
  Rec.709 sRGB luma distribution, mean RGB, PSNR, mean abs diff, changed
  fraction (max channel diff >8/255), clipped (`>=250/255`).
- Presets' material controls now apply: bob 0.30/0.55; curly 0.42/0.45;
  copper-red 0.30/0.60; jet-black 0.24/0.68; platinum-blonde 0.24/0.70;
  canonical 0.35/0.50; fishtail-braid 0.35/0.50; ombre 0.22/0.65.
- **Legacy baseline determinism**: the legacy shader derives its tangent from
  screen-space derivatives (`dpdx`/`dpdy`), which is run-to-run nondeterministic
  at a few edge/overlap pixels on Metal. Two identical canonical runs at
  256x256 differed in 9 pixels (max 6/255); the new BSDF renders were
  byte-identical across repeated runs. At 1080p the old baseline can differ
  from the round-28 old PNGs or between A/B states at a few pixels (old-state
  A/B PSNR 88–100+ dB, mean abs diff ~0.0000, 0% of pixels changed by >8/255;
  the report shows `identical` when max diff is 0 and PSNR otherwise). New
  BSDF pixels are deterministic.

## Old-vs-new results

Base variant, front/side/back (full numbers in `report.md`/`metrics.json`):

| config | new/old mean luma | new mean luma | old mean luma | old peak → new peak | PSNR dB | changed |
|---|---|---|---|---|---|---|
| canonical | 1.01x / 1.15x / 1.23x | 0.221 / 0.229 / 0.206 | 0.218 / 0.200 / 0.167 | 0.61→0.62 / 0.64→0.66 / 0.61→0.63 | 35.2 / 32.9 / 29.2 | 64% / 70% / 42% |
| bob | 0.91x / 1.06x / 1.21x | 0.218 / 0.231 / 0.212 | 0.239 / 0.218 / 0.175 | 0.64→0.66 / 0.61→0.70 / 0.55→0.74 | 31.9 / 25.0 / 26.7 | 60% / 74% / 39% |
| curly | 1.13x / 1.38x / 1.32x | 0.282 / 0.337 / 0.262 | 0.250 / 0.243 / 0.198 | 0.66→0.66 / 0.61→0.64 / 0.58→0.64 | 28.6 / 24.8 / 26.6 | 68% / 86% / 67% |
| copper-red | 0.98x / 1.08x / 1.11x | 0.271 / 0.280 / 0.259 | 0.276 / 0.260 / 0.234 | 0.62→0.67 / 0.64→0.69 / 0.61→0.72 | 35.0 / 32.3 / 28.7 | 74% / 89% / 83% |
| jet-black | 0.93x / 1.08x / 1.22x | 0.186 / 0.195 / 0.175 | 0.200 / 0.180 / 0.143 | 0.61→0.67 / 0.63→0.75 / 0.61→0.79 | 33.3 / 31.4 / 28.1 | 65% / 72% / 37% |
| platinum-blonde | 0.93x / 0.95x / 0.95x | 0.473 / 0.473 / 0.462 | 0.510 / 0.497 / 0.489 | 0.66→0.79 / 0.68→0.84 / 0.64→0.90 | 36.1 / 33.1 / 29.4 | 79% / 87% / 91% |
| fishtail-braid | 0.88x / 1.08x / 1.79x | 0.190 / 0.231 / 0.361 | 0.216 / 0.215 / 0.202 | 0.62→0.62 / 0.60→0.62 / 0.45→0.68 | 40.7 / 35.4 / 25.3 | 69% / 60% / 88% |
| brown-to-blonde-ombre | 0.92x / 1.06x / 1.00x | 0.312 / 0.281 / 0.268 | 0.337 / 0.266 / 0.268 | 0.74→0.76 / 0.63→0.82 / 0.60→0.77 | 29.2 / 28.7 / 30.7 | 86% / 76% / 63% |

Explicit-director (`tangent`) results: new/old `0.93–1.72x`, peaks `0.61–0.90`,
PSNR `23.7–43.8 dB`. Ranges over all base/tangent old-vs-new passes: new/old
`0.88–1.79x`, PSNR `24.8–40.7 dB` (base), peaks `0.62–0.90`; **zero clipped
pixels in every old and new pass** (base and tangent).

Pigment order (front, base, new mean luma): jet-black `0.186` < fishtail-braid
`0.190` < bob `0.218` < canonical `0.221` < copper-red `0.271` < curly `0.282`
< brown-to-blonde-ombre `0.312` < platinum-blonde `0.473`. `R/G`: jet-black
`1.34→1.30`, canonical `1.41→1.35`, bob `1.38→1.36`, copper-red `1.92→1.80`,
curly `1.55→1.42`, platinum `1.16→1.14`, ombre `1.36→1.35`. Ombre shows the
root→tip gradient; fishtail-braid shows tied/braided geometry with a much
brighter new back view (`1.79x`; legacy flat dark braid).

## Material-control A/B results

Same canonical geometry; only composed material constants change. Old-state
frames match in mean (mean abs diff `0.0000`, 0% changed >8/255); if the legacy
derivative nondeterminism flips any pixel the table reports PSNR instead of
`identical` (this run: cuticle front 100.39 dB, AO front 99.26 dB; earlier run:
88.55 dB on cuticle side; max channel diff up to ~13/255).

| pair | view | old state | new low mean | new high mean | Δ mean luma | new low-vs-high PSNR | mean abs diff | changed | low vs old PSNR | high vs old PSNR |
|---|---|---|---|---|---|---|---|---|---|---|
| roughness (0.12 → 0.80) | front | identical | 0.192 | 0.236 | +0.044 (+23.1%) | 33.47 | 0.0750 | 83.3% | 33.4 dB | 39.5 dB |
| roughness (0.12 → 0.80) | side | identical | 0.193 | 0.231 | +0.038 (+19.9%) | 33.28 | 0.0707 | 86.5% | 32.3 dB | 36.7 dB |
| cuticle (0.10 → 0.90) | front | 100.39 dB | 0.204 | 0.245 | +0.041 (+20.2%) | 36.61 | 0.0439 | 58.5% | 36.2 dB | 34.0 dB |
| cuticle (0.10 → 0.90) | side | identical | 0.211 | 0.255 | +0.044 (+20.7%) | 35.45 | 0.0450 | 59.2% | 35.1 dB | 30.9 dB |
| AO strength (1 → 0) | front | 99.26 dB | 0.221 | 0.237 | +0.016 (+7.1%) | 46.07 | 0.0155 | 12.1% | 35.2 dB | 34.5 dB |

- **Roughness**: low r narrows/sharpens highlights (most changed pixels
  darker: 85%+ in the hair close-up); high r broadens into a soft sheen. Mean
  luminance rises from `0.192` to `0.236`: the default (`0.221`) sits between
  them, so relative to default low is `-13%` and high is `+7%`; the old mapping
  (before the extra `(r/0.35)^-0.55` attenuation and per-lobe clamps) rendered
  r=0.80 ~40% brighter than default and is replaced. Integrated view-sphere
  energy is ~1.00×/0.69× at r=0.12/0.80 (deliberately held down at high r).
- **Cuticle** (0.10→0.90): `0.204→0.245` front, 58–59% changed; clear
  highlight shift.
- **AO** (on→off): 12.1% of hair pixels changed, mean `0.221→0.237`; effect
  concentrates on roots/under-layers/back hair.

## Rerun history (round 28 → round 29 pre-fix → task-184 fixed)

- **Round 28** (generated 2026-12-16T17:31:43Z, binary `24a7b25e…`): fixed
  constants, `color.a = 1.0`, legacy shader returned `in.color.a` (=1.0, so old
  PNGs were opaque); 38 PNGs / 32 MB.
- **Round 29 pre-fix** (22:17 local, binary `53e96de2…`): material wiring + AO
  added, but legacy shader still returned `in.color.a`; with AO in `[0.15,1]`
  the opaque pipeline alpha-blended old baseline RGB with background/underlying
  fragments. Canonical front old mean was `0.22148` instead of round-28
  `0.21837`; 100,561 pixels / 245,295 channels differed from round-28 old
  (max 100/255, lighter overall), and old A/B states looked identical only
  because both were blended.
- **Task-184 fixed** (this run; generated 2026-12-16T19:46:43Z, binary
  `da82cb98…`): legacy alpha `1.0`; old baseline is opaque again. Canonical
  front old mean returns to **`0.21838`** (round-28 `0.21837`); difference vs
  round-28 old drops to 13,977 pixels / 31,059 channels (max 49/255),
  concentrated in overlap/AO<1 regions and explained by legacy derivative
  run-to-run nondeterminism plus frozen-generator/solver state differences;
  pre-fix old differed by 100,561 pixels / 245,295 channels (max 100/255).
  New-baseline numbers changed vs pre-fix only through the F5 roughness mapping
  and the frozen generator; canonical/pigment geometry masks are unchanged
  (e.g. canonical front mask 117,630 both; new mean 0.221). A/B evidence was
  regenerated with the new mapping (pre-fix: low 0.191 → high 0.268, +40%;
  fixed: 0.192 → 0.236, +23%; hair close-up 0.192→0.236 becomes
  −11.4%/+7.2% around default). F1/F2/F5/F6/F7 fixes and host-path evidence
  are in the list at the top; `evidence/host-paths/` holds the prelit AO and
  composed-host checks.

## Limits and residuals

- No measured hair BCSDF/HHBRDF calibration; constants, roughness/cuticle
  mapping, per-lobe compensation and high-r softening attenuation are stylised
  for the fixed key light and LDR target. High-r integrated energy is
  deliberately reduced; A/B mean luminance is bounded but not identical
  (low→high +23%/+20% on the evidence views; around default −13%/+7%).
- Single-scattering lobes plus dual-scattering approximation; no path-traced
  inter-fibre transport.
- Self-shadowing from vertex AO/bundle depth, not per-strand ray-traced
  shadows. AO/gradient/highlight colour apply on the CPU append path only;
  resident GPU scatter/`--gpu-hair-render` still writes `color.a = 1.0` and
  the fixed base colour (roughness/cuticle composed there).
- Prelit hosts (`hair_constructor`, default `female_render`, `--film`) have no
  BSDF: opaque AO approximation (`mix(0.35, 1, color.a)`), no
  roughness/cuticle; composed hosts are `hair_render`,
  `--secondary-motion` (no `--film`), `--gpu-hair-render`, gallery and
  evidence.
- Legacy evidence baseline pixels are run-to-run nondeterministic at a few
  edge/overlap pixels (screen-space derivatives); old-state A/B PSNR 88–100+
  dB and old-vs-round-28 residual (13,977 px) reflect this plus generator
  refactor differences. New BSDF pixels are deterministic.
- Roughness/cuticle are global material constants per groom; per-fibre
  variation remains a hash around those bases. `strand_thickness_mm` affects
  geometry/radius, not the BSDF.
- Subpixel hair still shows guide-resolution hatching at 1080p; the long
  `brown-to-blonde-ombre` front view has strands over face/chest (preset
  geometry, framed to the full 0.56 m length).
- Evidence compares shaders on identical geometry/camera; no real-time frame
  time qualification.

## Provenance and staleness

`evidence/rendering/provenance.json` (`voxy.hair.rendering.provenance.v1`)
records: `generated_utc`, `command`, `adapter`, `resolution`, `msaa`;
`git.head/branch/dirty`, filtered `status_sha256` + entries + `status`,
filtered `tracked_diff`/`staged_diff` hashes and bytes; `binary` path/bytes/
SHA-256; `inputs` (preset files + canonical parameter JSON hashes); `sources`
(22 files, SHA-256); `configs` (label, kind, presets, parameter hashes, vertex
counts, bounds, camera distance, roughness/cuticle/AO controls, material
constants); `outputs` (every PNG + metrics + report, bytes/SHA-256).

**External WIP filtering (F7)**: `git.status`, `tracked_diff` and
`staged_diff` snapshots exclude `docs/photoreal-anatomy*`,
`tools/photoreal-anatomy*`, `assets/hdr/hotel_room*`, `assets/hdr/lythwood*`
and `*lythwood*` (documented in `git.status_filter_prefixes` /
`status_filter_note` / `status_filtered_external`); hair, PLAN and other
workspace entries stay. `dirty` is computed from the filtered snapshots.

Staleness check: hash current sources/inputs/outputs/binary and compare with
`provenance.json`; any mismatch means stale. The run was produced from a dirty
tree (hair/PLAN files uncommitted at generation time), so `git.head` is base
commit `bb5d37e87119…` and `status_sha256`/`tracked_diff_sha256` pin the dirty
state.

Current run (`evidence/rendering/provenance.json`):

- `generated_utc` `2026-12-16T19:46:43Z`; command: `target/release/examples/hair_bsdf_evidence --out-dir docs/engine-status-2026-12-12/hair/evidence/rendering --width 1920 --height 1080 --views front,side,back --preset assets/characters/hair-presets/{bob,curly,copper-red,jet-black,platinum-blonde,fishtail-braid,brown-to-blonde-ombre}.json`.
- `git.head` `bb5d37e87119…`; `dirty=true`; **161** kept status entries,
  **206** external entries filtered; `status_sha256` `909f3fa76f54d379…`;
  `tracked_diff_sha256` `3dbc574de5ab5606…` (1,421,371 bytes).
- `binary` `target/release/examples/hair_bsdf_evidence` 32,370,912 bytes,
  SHA-256 `da82cb98e2d1b66142c62aec371f7307e6f72ac1ebb4b2677e3b5fc2e3330fb1`.
- Frozen inputs: bob `bd0e045802aba153…`, curly `389e51b3428dda60…`,
  copper-red `f1ed523bc58739cb…`, jet-black `d7afcaaf91980678…`,
  platinum-blonde `3ef6f46b2854d8fd…`, fishtail-braid `bea3560e30c4bbea…`,
  brown-to-blonde-ombre `e6ce0dbe357c71ff…` (parameter hashes in
  `provenance.json`).
- Frozen sources (full hashes in `provenance.json`): `hair_bsdf.wgsl`
  `ffd6825d90151a1e…`; `hair_bsdf.rs` `b1650eaad0979589…`; `hair_bsdf_tests.rs`
  `5cd2e27a6f04f8e6…`; `female_hair_material.wgsl` `0a7818dba7487e9f…`;
  `female_hair_material_tangent.wgsl` `c84f19a8f2515946…`; `female_hair.rs`
  `5c0ef3f0df79eb3a…`; `hair_generator.rs` `728b6fab21824f44…`;
  `hair_generator_tied.rs` `2c935e916569db71…`; `hair_parameters.rs`
  `ff435388a943ae5b…` (behaviour freeze unchanged; task-185 comment/dead-code/
  test edits changed the file hash, so the run pins the current hash);
  `female_demo.rs` `ca16bbf759db347c…`;
  `female_demo/hair_controls.rs` `0bc373a27c680677…`;
  `female_demo/presentation.rs` `37b0db3e366d8120…`; `female_scene/gpu.rs`
  `9e1223e478e12c65…`; `female_scene/frame.rs` `b10fc04c9f235842…`; `lib.rs`
  `ecb79d5e1c9ccb5c…`; evidence example `7ec5d2169f1e32e6…`; provenance module
  `7cdd710a4c804660…`; `legacy_base.wgsl` `a9a2dcadc7fdc1c7…`;
  `legacy_tangent.wgsl` `a576c1517bf0263f…`; `fiber_surface.rs`
  `29604e35484b0702…`; `hair-controls.json` `2fecef327b8d9b5c…`; `Cargo.lock`
  `cd3d22d7a2d345cb…`.
- Output manifest: 62 files (60 PNGs + `metrics.json` + `report.md`),
  49,446,180 bytes = 47.16 MiB / 49.45 MB (up from 32 MB in round 28: two new
  presets + 10 material-control A/B PNGs).
- Post-run self-check: 0 mismatches over 22 sources, 7 inputs, 62 outputs and
  the binary; manifest 62 listed / 62 on disk; no external anatomy/HDR paths
  in `git.status`; `docs/PLAN.md` and 155+ hair entries retained.

## Reproduce

```sh
cargo test --locked -p voxy_demos --lib hair_bsdf -- --nocapture
cargo test --locked -p voxy_render --test hair_bsdf_shader
cargo test --locked -p voxy_render -p voxy_demos --lib
cargo test --locked -p voxy_demos --lib resident_groom_draw_matches_cpu_on_two_poses -- --ignored --nocapture
cargo build --release --locked -p voxy_app --example hair_bsdf_evidence
target/release/examples/hair_bsdf_evidence \
  --out-dir docs/engine-status-2026-12-12/hair/evidence/rendering \
  --width 1920 --height 1080 --views front,side,back \
  --preset assets/characters/hair-presets/bob.json \
  --preset assets/characters/hair-presets/curly.json \
  --preset assets/characters/hair-presets/copper-red.json \
  --preset assets/characters/hair-presets/jet-black.json \
  --preset assets/characters/hair-presets/platinum-blonde.json \
  --preset assets/characters/hair-presets/fishtail-braid.json \
  --preset assets/characters/hair-presets/brown-to-blonde-ombre.json
```

Host-path checks (presets are `copper-red.json` patched to `cuticle=0.5` and
`roughness=0.12/0.35/0.80`, plus `ao_strength=0` for prelit AO):

```sh
target/debug/examples/hair_render --hair-preset /tmp/hair-184-r12.json --output rest_and_sim_r12.png
target/debug/examples/hair_render --hair-preset /tmp/hair-184-r80.json --output rest_and_sim_r80.png
target/debug/examples/female_render --snapshot ao-on.png  --hair-preset /tmp/hair-184-ao1.json
target/debug/examples/female_render --snapshot ao-off.png --hair-preset /tmp/hair-184-ao0.json
target/debug/examples/female_render --snapshot r12.png --secondary-motion --hair-preset /tmp/hair-184-r12.json
target/debug/examples/female_render --snapshot r80.png --secondary-motion --hair-preset /tmp/hair-184-r80.json
```
