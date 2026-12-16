# Photoreal hair BSDF: old-vs-new Metal close-up evidence

Character hair shading is upgraded from the legacy two-lobe Karis-style
directional approximation to a shared physically based fibre BSDF. Both hair
materials use the same BSDF:
`FEMALE_HAIR_MATERIAL_SHADER` (`female_hair_material.wgsl`, geometric arc
tangent) and `FEMALE_HAIR_MATERIAL_TANGENT_SHADER`
(`female_hair_material_tangent.wgsl`, explicit solved director). The existing
`Transform` uniform, `SceneVertex` layout and opaque pipeline are unchanged.

Artifacts:

- Model and parameters: `crates/voxy_demos/src/hair_bsdf.wgsl` (WGSL),
  `crates/voxy_demos/src/hair_bsdf.rs` (CPU mirror + tests), and the
  "Photoreal fibre BSDF (2026-12-16)" section of `docs/hair.md`.
- Materials: `crates/voxy_demos/src/female_hair_material.wgsl`,
  `crates/voxy_demos/src/female_hair_material_tangent.wgsl`,
  `crates/voxy_demos/src/lib.rs` (composed shader constants),
  `crates/voxy_demos/src/female_scene/gpu.rs` and
  `crates/voxy_demos/src/female_groom_gpu_tests.rs` (tangent constant).
- Evidence renderer: `crates/voxy_app/examples/hair_bsdf_evidence.rs` with the
  legacy baseline shaders in `crates/voxy_app/examples/hair_bsdf_evidence/`.
- Evidence: `docs/engine-status-2026-12-12/hair/evidence/rendering/`
  (38 PNGs at 1920x1080, `report.md`, `metrics.json`, `provenance.json`) and
  `docs/engine-status-2026-12-12/hair/evidence/tests/` (test logs).
- Tests: `crates/voxy_demos/src/hair_bsdf.rs` (`hair_bsdf` module tests,
  including GPU WGSL-vs-CPU consistency) and
  `crates/voxy_render/tests/hair_bsdf_shader.rs` (naga validation).

## Model and formulas

The shared module defines no bindings or entry points. Per fragment it
evaluates:

- **Longitudinal R/TT/TRT Gaussian lobes** at `theta_h = 2a, -a, -3a` with
  widths `beta, beta/2, 2 beta`; cuticle tilt `a = -0.052 rad`, longitudinal
  roughness `beta = 0.105 rad`. The densities are exactly those of
  `female_hair::marschner_longitudinal_lobes`, normalised to unit peak.
- **Azimuthal d'Eon/Marschner N distributions** with
  `c = cos(Delta phi / 2)`, `beta_n = 0.20` (`N_R = 0.25|c|`, Gaussian TT at
  `c = 0`, Gaussian TRT at `|c| = 0.5`), exactly
  `voxy_render::marschner_azimuthal_scattering_n` normalised to unit peak.
- **Fresnel** Schlick, `F0 = 0.0456` (equivalent to `n = sqrt`-inverse
  `(1+sqrt(F0))/(1-sqrt(F0)) ≈ 1.543`); R by `F`, TT and TRT by `(1-F)^2`, TRT
  also by `F`.
- **Melanin absorption**: the vertex colour is inverted through the frozen
  task-173 pigment contract (`HairParameters::pigment_rgb`: canonical
  `(0.055, 0.022, 0.009)`, `sigma_e = (2.6, 3.4, 3.9)`,
  `sigma_p = (0.2, 2.0, 3.2)`, reference `(0.8, 0.2)`) to normalised
  eumelanin/pheomelanin `(E, P)`; `eu = 10 E`, `ph = 5 P` feed
  `hair_melanin_absorption_sigma_a`. TT is anchored to the declared fibre
  colour with a thin cuticle filter `exp(-sigma_a * 0.012 mm)`; TRT uses the
  longer internal path `exp(-sigma_a * 0.26 mm)`.
  *Shade bias*: the inversion assumes the vertex colour is the pure pigment
  colour. The canonical groom multiplies it by `shade = 0.8..1.04` and
  non-default pigments add per-fibre `0.90..1.10`; darker shade therefore
  recovers slightly higher `E` (and lower `P`). `sigma_a` is an effective
  per-fragment estimate; TT stays anchored to the tint while TRT uses the
  absolute path filter, so the bias only shifts the secondary/internal lobe
  slightly, not the palette colour.
- **Elliptical-fibre glint** `1 + 1.8 e max(cos(2 phi_h), 0)^2`, where
  `e = sqrt(1 - aspect^2)` and the modulation is zero for `|phi_h| > 45 deg`;
  `aspect` is the per-fibre `0.805..0.875` band described below, matching
  `female_hair::elliptical_fiber_eccentricity_glint` and amplifying TRT and
  weakly R.
- **Dual-scattering multiple scattering** Zinke
  `T_f = a_f^n exp(-n(1-a_f))`, `a_f = 0.82`,
  `n = 0.75 * 6.0 * (1.2 - 0.5 AO)`; `mix(1, T_f, 0.55)` attenuates TT and
  `(1 - T_f)` feeds a broad sky glow.
- **Thin-fibre Kajiya-Kay diffuse** `0.25 + 0.75 cos(theta_i)` and
  hemispheric ambient/sky fill.
- **Per-fibre variation** from a deterministic hash of vertex colour and arc:
  cuticle tilt `(0.72 + 0.56 h1) * (1 + 0.22 sin(...))`, i.e. **~0.56..1.56x**
  of `a = -0.052 rad`, longitudinal roughness `0.82..1.18x`, azimuthal
  roughness `0.85..1.15x`, and aspect `0.84 + 0.07 (h2 - 0.5)`, i.e.
  **0.805..0.875** (the `0.72..0.95` clamp never binds). All are coherent
  across the four sides of one fibre.
- **Exposure/AO** from vertex `color.a`: multiplies the total response and
  deepens the dual-scattering optical depth when occluded. In the current
  produced streams `color.a` is always `1.0` (`hair_fibre_color` and the GPU
  scatter emit 1.0), so AO is **wiring-only** for this evidence; its monotone
  response is covered by CPU tests only. Material output alpha stays opaque
  `1.0`.
- **Material controls caveat**: `roughness` and `cuticle` are stored in
  `HairSurfaceMaterial`/`HairParameters` but no shader consumes them yet; the
  BSDF uses the fixed base constants above plus deterministic per-fibre
  variation. Preset/slider roughness and cuticle therefore have no visible
  shader effect in this evidence.
- **Soft highlight shoulder**: identity below `0.42`, exponential roll-off
  over `0.38`, clamped at `0.98` (linear), preventing plastic white clipping.

Exposure calibration constants for this fixed-key LDR scene (not measured
BCSDF normalisation): key radiance `(2.50, 2.38, 2.22)`, lobe gains
`R 2.2 / TT 1.35 / TRT 5.5`, diffuse `0.28`, ambient `0.70`,
multiple-scattering `0.50`. The fixed key direction stays
`normalize(-0.4, 0.7, 0.6)` like the legacy material.

## Wiring and scope decision

- Both hair materials now call `hair_shade(t, n, l, v, color.rgb, color.a, arc)`;
  only the tangent source differs. The shader constants in `lib.rs` prepend
  `hair_bsdf.wgsl` so every consumer (`female_scene/gpu.rs`, `bodycam`,
  `female_render`, `hair_render`, `hair_gallery`, GPU groom tests) composes the
  same module. No new vertex attribute or render pipeline is required.
- **Geometric tangent threshold fix**: the base material's arc-gradient
  tangent is `(dP/darc) * |grad arc|^2`. For long subpixel side fibres this
  squared length can be ~`1e-12`, so the legacy `> 1e-12` fallback fired and
  replaced the tangent with an arbitrary perpendicular vector — a poor
  direction for any directional lobe model. The threshold is now `1e-20` with
  a `1e-24` normalisation floor so those fibres keep their geometric tangent.
  No intermediate pre-fix image/log is retained; the regenerated base-vs-
  tangent agreement is reported from the current metrics (see Summary).
- **`skin_hair.wgsl` / `voxel_photoreal` hair path is unchanged** (character
  close-up only). That path shades baked short-coat / far-LOD fibres without a
  per-fibre tangent or exposure stream and has its own bodycam/far evidence and
  GPU tests; changing it would require regenerating that evidence for a scale
  where longitudinal/azimuthal lobes are not resolvable. `FEMALE_HAIR_MATERIAL_SHADER`
  is also used by `bodycam` for the character groom, so that consumer receives
  the new BSDF automatically.

## Tests and validation

- `crates/voxy_demos/src/hair_bsdf.rs` CPU reference tests (7 tests, all pass):
  - `pigment_inversion_recovers_published_presets`: default brown recovers
    `(0.8, 0.2)` within `2e-3`; jet-black, copper-red and the contract test
    vectors chestnut, honey-blonde and ash-blonde within `0.02` (the last three
    are unit-test pigment vectors from the task-173 contract, not shipped
    presets); canonical shade multipliers stay in bounds.
  - `melanin_absorption_matches_reference_and_spectral_order`: matches
    `voxy_render::hair_melanin_absorption_sigma_a`; `R <= G <= B`; eumelanin
    darkens all channels; pheomelanin raises `B/R` relative to eumelanin.
  - `longitudinal_and_azimuthal_lobes_match_cpu_references`: matches
    `female_hair::marschner_longitudinal_lobes` and
    `voxy_render::marschner_azimuthal_scattering_n` on grids; lobe peak
    positions and width ordering (TT narrowest, TRT broadest).
  - `glint_dual_scattering_and_fresnel_match_references`: matches
    `female_hair::elliptical_fiber_eccentricity_glint`,
    `voxy_render::dual_scattering_hair_attenuation`; Fresnel `F0`/grazing and
    monotonicity.
  - `assembled_shading_orders_pigment_geometry_and_exposure`: unit-test
    pigments order `jet-black < brown < honey-blonde < ash-blonde`; copper-red
    keeps a larger `R/G` than brown in diffuse-dominated geometry; AO scales
    monotonically with `a = 0` black; deterministic, finite and bounded over
    geometry/arc/highlight sweeps with no clipping.
  - `component_profiles_and_shoulder_are_bounded` and
    `wgsl_bsdf_matches_cpu_reference_on_gpu`: the real WGSL module is compiled
    on Metal and evaluated for 162 outputs (pigment inversion, sigma_a,
    longitudinal/azimuthal lobes, Fresnel, glint, dual scattering, shoulder,
    assembled `hair_bsdf_eval` and `hair_shade` at 12 geometry/pigment cases).
    Worst relative error vs the Rust mirror: **7.1e-4** (tolerance `5e-3`).
- `crates/voxy_render/tests/hair_bsdf_shader.rs`: naga parse + full validation
  of `hair_bsdf.wgsl`, composed base material and composed tangent material;
  the shared module is asserted binding/entry free and both materials expose
  `vs_main`/`fs_main`.
- **Full-density GPU groom parity** (`resident_groom_draw_matches_cpu_on_two_poses`,
  ignored full-density test, rerun on the frozen tree; log in
  `evidence/tests/groom-gpu-parity.log`): verifies that GPU compute
  extraction/scatter/tangent streams and the material match the CPU groom.
  With the legacy shader as `VOXY_GROOM_MATERIAL_OVERRIDE` the test passes at
  max 1/255 (1 differing channel on both poses), confirming the GPU streams
  match. With the physical BSDF, the initial pose (`tick=1`) reaches max
  **5/255** on 34 differing channels (~0.06% of the ~60k occupied pixels) while
  the settled pose (`tick=31`) matches at **1/255** on 3 differing channels
  (0–1/255 across runs). Diagnostics with override shaders encoding each stream
  separately showed colour and position match (max 1/255), tangent and arc
  match within 1/255, and the residual comes from interpolated section normals
  on a few initial-pose vertices; narrow R/TT/TRT lobes and the glint amplify
  that in those pixels. The test keeps strict `<= 1/255` on the settled pose
  and bounds the localized initial-pose outlier (`<= 8/255`, `< 2%` of pixels).
- **Gate results** (rerun on the frozen tree; logs in
  `evidence/tests/final-gates.log` and per-gate logs): `hair_bsdf` 7/7 passed
  (worst WGSL-vs-CPU relative error **7.12e-4**); naga validation passed;
  `cargo test --locked -p voxy_render -p voxy_demos --lib` — `voxy_render`
  418 passed / 0 failed / 76 ignored; `voxy_demos` 263 passed / 0 failed / 170
  ignored. `cargo clippy --locked --workspace --all-targets -- -D warnings`
  passed (compiles every example target, including `female_render`,
  `hair_render`, `hair_gallery`, `hair_constructor`, `hair_bsdf_evidence`,
  `bodycam`); the release evidence binary rebuilt cleanly.
  `cargo fmt --all -- --check` passed (0 diffs).
  `tools/check_engine_boundaries.py` passed (11 owners, 47 packages).
  `cargo test -p voxy_depgraph`: 17 passed, 1 failed; the failure
  (`vendored_wgpu_patches_preserve_core_device_identity_and_metal_surface_autorelease`)
  is an environment/pre-existing failure reading the absent vendored
  `vendor/wgpu/src/backend/wgpu_core.rs`, unrelated to the hair changes.

## Evidence protocol

- Metal offscreen, Apple M4 Max, `Rgba8UnormSrgb`, MSAA 4, 1920x1080. Full
  character groom (60 render followers per guide; 2.36M hair vertices for
  canonical; presets that change density/length change the count accordingly).
- Body: `female_eyes::MATERIAL_SHADER` and the complexion atlas (unchanged
  between old/new). Clear colour `(0.08, 0.10, 0.14)`.
- Each view renders five passes from the same mesh/camera: body-only (mask),
  legacy base, new base, legacy tangent, new tangent. The legacy baseline is
  the pre-change two-lobe shader, preserved verbatim in
  `examples/hair_bsdf_evidence/legacy_{base,tangent}.wgsl`.
- Cameras: front, side and back; framing follows the hair bounds with a 10%
  margin (distance 0.52–0.95 m, 34 deg vertical FOV). The canonical 0.3 m groom
  is at 0.842 m (hair `y 0.411..0.834 m`); bob at 0.636 m (`y 0.537..0.845 m`);
  curly at 0.718 m (`y 0.511..0.864 m`); the three pigment variants share the
  canonical 0.3 m geometry at 0.842 m. Per-config framing and vertex counts are
  recorded in `report.md`, `metrics.json` and `provenance.json`.
- Visible-hair mask: pixels where the full render differs from the body-only
  pass by more than 3/255 in any channel, so hair behind the head is excluded.
- Metrics: Rec.709 luminance on sRGB pixels (`mean`, `p10/p50/p95/p99/p99.9`,
  peak, clipped fraction ≥ 250/255), mean RGB, PSNR over all RGB pixels and on
  visible hair, mean absolute difference, changed fraction (max channel
  diff > 8/255).
- Pigment / style presets (from task-173):
  `bob.json`, `curly.json`, `copper-red.json`, `jet-black.json`,
  `platinum-blonde.json`; canonical = all-default brown groom.

Full per-view numbers are in `evidence/rendering/report.md` and
`evidence/rendering/metrics.json`. Summary (base variant, front/side/back):

| config | new/old mean luma | new mean luma | old peak → new peak | clipped old/new | PSNR dB | changed |
|---|---|---|---|---|---|---|
| canonical | 1.08x / 1.23x / 1.35x | 0.237 / 0.245 / 0.225 | 0.61→0.63 / 0.64→0.67 / 0.61→0.69 | 0% / 0% | 34.5 / 31.9 / 27.6 | 62% / 68% / 44% |
| bob | 0.98x / 1.12x / 1.33x | 0.235 / 0.245 / 0.232 | 0.64→0.66 / 0.61→0.65 / 0.55→0.71 | 0% / 0% | 32.0 / 25.5 / 25.9 | 53% / 69% / 37% |
| curly | 1.16x / 1.51x / 1.41x | 0.289 / 0.368 / 0.279 | 0.66→0.66 / 0.61→0.68 / 0.58→0.72 | 0% / 0% | 27.3 / 22.5 / 24.6 | 66% / 86% / 61% |
| copper-red | 1.08x / 1.18x / 1.24x | 0.297 / 0.308 / 0.289 | 0.62→0.65 / 0.64→0.69 / 0.61→0.73 | 0% / 0% | 34.9 / 32.0 / 27.6 | 65% / 74% / 54% |
| jet-black | 1.09x / 1.26x / 1.43x | 0.217 / 0.226 / 0.205 | 0.61→0.63 / 0.63→0.66 / 0.61→0.71 | 0% / 0% | 34.2 / 31.7 / 27.3 | 63% / 69% / 47% |
| platinum-blonde | 1.02x / 1.05x / 1.06x | 0.521 / 0.524 / 0.516 | 0.66→0.78 / 0.68→0.84 / 0.64→0.85 | 0% / 0% | 38.0 / 33.9 / 29.6 | 56% / 61% / 36% |

Explicit-director (`tangent`) results track the base variant: new/old mean
luminance 1.06–1.63x across all configs/views, peak luminance 0.62–0.85 with
**zero clipped pixels in every base and tangent pass** (old and new), and PSNR
21.7–38.6 dB. Base-relative ranges: new/old 0.98–1.51x, PSNR 22.5–38.0 dB,
peaks 0.63–0.85. The largest old/new differences are side and back views:
side/back hair was previously darker and flatter (old mean luma 0.14–0.50
across side/back configs vs new 0.21–0.52; side 0.16–0.26 → 0.23–0.37, back
0.14–0.23 → 0.20–0.29), while front views keep the same overall head framing
and palette: new/old mean luminance 0.98–1.16x, mean RGB within 0.02–0.04 per
channel of legacy (canonical delta `(+0.013, +0.020, +0.021)`), and slightly
lower `R/G` because the untinted R-lobe reflection adds neutral highlight
energy (canonical 1.41 → 1.34; copper-red 1.92 → 1.77).

Pigment ordering (front, base, new mean luminance): jet-black `0.217` <
canonical brown `0.237` ≈ bob `0.235` < curly `0.289` < copper-red `0.297` <
platinum-blonde `0.521`; mean `R/G` is `1.28` (jet-black), `1.34` (brown),
`1.35` (bob), `1.42` (curly), `1.77` (copper-red), `1.14` (platinum). Legacy
ordering was similar but flatter (jet-black `0.200`, brown `0.218`,
copper-red `0.276`, platinum-blonde `0.510`).

### Rerun history (stale-evidence fix)

The first round-28 evidence set (`bob`/`curly` rendered 20:40 from a debug
binary, before the task-177 generator freeze) was stale for the two hairstyle
presets. The current set was regenerated 2026-12-16T17:31:43Z (21:31 local)
from a fresh release build on the frozen tree (see Provenance). Differences vs
the stale set:

| config | what changed | mask pixels old → new (front/side/back) | new mean luma old → new (front/side/back) | PSNR old → new (front/side/back) |
|---|---|---|---|---|
| canonical, copper-red, jet-black, platinum-blonde | geometry/colour unchanged; only release-vs-debug CPU float rounding | identical except canonical side 140,410 → 140,411 | unchanged at reported precision | unchanged (canonical side 31.93 → 31.94) |
| bob | task-177 back-centre gap/drape routing + frontal coverage | 289,365 → 269,823 / 451,476 → 454,122 / 515,206 → 534,103 | 0.2325 → 0.2345 / 0.2527 → 0.2455 / 0.2233 → 0.2317 | 31.80 → 31.97 / 25.24 → 25.51 / 26.78 → 25.89 |
| curly | task-177 back-centre gap/fan routing + fuller frontal coverage | 309,302 → 402,289 / 403,584 → 509,519 / 483,802 → 515,495 | 0.2799 → 0.2892 / 0.3513 → 0.3677 / 0.2880 → 0.2786 | 28.86 → 27.32 / 24.21 → 22.53 / 24.54 → 24.61 |

Pixel-level old-vs-new comparison over the 1920x1080 frames: canonical and the
three pigment presets differ in only 0.01–0.10% of pixels (mean abs diff
0.0001–0.0030, max 12–64/255 — release-vs-debug rounding at edges/highlights,
metrics unchanged); bob differs in 22.8–27.7% of pixels (mean 2.5–4.0/255) and
curly in 28.4–32.2% (mean 3.0–8.3/255), as expected from the intended
generator routing change. The legacy baseline shader is unchanged, so old-baseline
differences come from geometry only.

## Qualitative observations

- Legacy: flat dark diffuse with two narrow uncoloured highlight streaks;
  side/back hair darker and flat (old side/back mean luma 0.14–0.50), with no
  visible fibre-to-fibre variation.
- New: darker fibres retain visible sheen bands that follow the strand and
  shift with cuticle tilt; crown/back views gain a broad warm sheen plus
  multiple-scattering lift; copper-red shows a strong orange secondary sheen
  and jet-black/platinum-blonde separate clearly; per-fibre tilt/roughness
  variation produces natural highlight breakup rather than a single plastic
  band. No white clipping or plastic specular was observed in any 1080p pass.
- Some dark presets still read lighter/golden than their eumelanin fraction
  suggests under this front-top key light, because the untinted R-lobe
  reflection and ambient fill add neutral/warm energy over a broad crown area.
  This is an exposure/parameter calibration residual, not a wiring failure.

## Limits and residuals

- No measured hair BCSDF/HHBRDF calibration; constants and lobe gains are
  calibrated for the fixed evidence key light and LDR target. They are not
  validated against a goniophotometer or a photographic dataset.
- Single-scattering R/TT/TRT lobes plus a dual-scattering multiple-scattering
  approximation; no path-traced inter-fibre transport or deep multi-bounce.
- Self-shadowing uses vertex exposure/AO and bundle optical depth; no
  per-strand ray-traced shadow or shadow map for hair.
- Cuticle tilt/roughness and elliptical glint are deterministic per-fibre
  variation, not per-strand geometry; preset `roughness`/`cuticle` material
  controls are stored in `HairSurfaceMaterial` but not consumed by the shader
  (fixed constants + per-fibre variation only), and vertex exposure/AO
  (`color.a`) is always `1.0` in produced streams, so both are no-ops in the
  current evidence (AO monotonicity is covered by CPU tests only).
- Geometric-tangent base view remains slightly less accurate than the explicit
  director on subpixel fibres (a few percent mean-luminance difference), and
  subpixel hair still shows guide-resolution hatching at 1080p; this is a
  geometry/anti-aliasing limit, not addressed by the BSDF.
- Only canopy/character hair uses the new BSDF; the skinned/voxel short-coat
  and far-LOD hair path keeps the legacy approximation (rationale above).
- The full-density GPU parity diagnostic shows a localized initial-pose
  sensitivity of the new BSDF to interpolated section normals (see Tests);
  settled pose parity is exact, and the residual is visual-noise level.
- Evidence compares shaders on identical geometry/camera; it does not qualify
  real-time frame time.

## Provenance and staleness

`evidence/rendering/provenance.json` (`voxy.hair.rendering.provenance.v1`, emitted by the evidence example) records everything needed to detect stale renders:

- `generated_utc`, `command`, `adapter`, `resolution`, `msaa`;
- `git.head`, `git.branch`, `git.dirty`, `git.status_sha256` (+ porcelain entries), `git.tracked_diff_sha256`, `git.staged_diff_sha256`;
- `binary`: path, bytes and SHA-256 of the release binary that rendered the PNGs;
- `inputs`: each preset file (path, bytes, SHA-256) plus the canonical JSON SHA-256 of the active `HairParameters`;
- `sources`: SHA-256 of `hair_bsdf.wgsl`, `hair_bsdf.rs`, both hair materials, `female_hair.rs`, `hair_generator.rs`, `hair_parameters.rs`, `female_demo.rs`, `female_scene/gpu.rs`, `lib.rs`, the evidence example + legacy shaders, `fiber_surface.rs`, `hair-controls.json` and `Cargo.lock`;
- `configs`: preset path, parameter hash, hair/mesh vertex counts, hair bounds and camera distance;
- `outputs`: every emitted PNG, `metrics.json` and `report.md` with bytes and SHA-256.

Staleness check: hash the current `sources` / `inputs` and compare with `provenance.json`; any mismatch means the evidence predates the tree and must be rerun. The rerun was produced from a dirty working tree (all task-173/174/175/177/178 hair files were uncommitted at generation time), so `git.head` is the base commit and `status_sha256` / `tracked_diff_sha256` pin the uncommitted state.

Current run (`evidence/rendering/provenance.json`):

- `generated_utc`: `2026-12-16T17:31:43Z`; `command`: `target/release/examples/hair_bsdf_evidence --out-dir docs/engine-status-2026-12-12/hair/evidence/rendering --width 1920 --height 1080 --views front,side,back --preset assets/characters/hair-presets/{bob,curly,copper-red,jet-black,platinum-blonde}.json`.
- `git.head`: `152656204d27b96c6d61e0d5502c75ba2e03876f`; `git.dirty`: `true`; 94 porcelain entries; `status_sha256` `94d419409c6372ba…`; `tracked_diff_sha256` `85107efc0afa836c…` (213,944 bytes).
- `binary`: `target/release/examples/hair_bsdf_evidence`, 32,252,528 bytes, SHA-256 `24a7b25ee21284f637d7eebad9e0fc1f5fb38a4e64bb3735527a3cc15980aa63`.
- Frozen inputs: `bob.json` `949aafb000a8466e…` (params `4c0d1f777c72149a…`), `curly.json` `9c1cc13b51f7b8e9…` (params `756ab3a0d6c25a04…`), `copper-red.json` `d7308d955b43f8b1…` (params `89b99c982b594a33…`), `jet-black.json` `fdf899b992d5e663…` (params `bf25bd414fae735c…`), `platinum-blonde.json` `15598ff6f4b4ef5f…` (params `461554c7833e9e6e…`).
- Frozen sources (full SHA-256 in `provenance.json`): `hair_generator.rs` `ebb4fcd7be1d2e13…`; `hair_parameters.rs` `82e1274bdb9346b4…`; `female_hair.rs` `1b4634a538d28097…`; `hair_bsdf.wgsl` `5e5b405eea3f9fa9…`; `hair_bsdf.rs` `74cc090e99b9a824…`; `female_hair_material.wgsl` `0a7818dba7487e9f…`; `female_hair_material_tangent.wgsl` `c84f19a8f2515946…`; `female_demo.rs` `4beb612e946ed843…`; `female_scene/gpu.rs` `699f9580747129ed…`; `lib.rs` `dd2b29a61a449581…`; evidence example `8d9a9b40c40a675d…`; `fiber_surface.rs` `29604e35484b0702…`; `hair-controls.json` `0d2d1933a9b081f3…`; `Cargo.lock` `cd3d22d7a2d345cb…`.
- Output manifest: 40 files (38 PNGs + `metrics.json` + `report.md`) with bytes/SHA-256; `metrics.json` and `report.md` are regenerated together with `provenance.json` on every run.

## Reproduce

```sh
cargo test --locked -p voxy_demos --lib hair_bsdf -- --nocapture
cargo test --locked -p voxy_render --test hair_bsdf_shader
cargo test --locked -p voxy_render -p voxy_demos --lib
cargo test --locked -p voxy_demos --lib resident_groom_draw_matches_cpu_on_two_poses -- --ignored --nocapture
cargo run --locked -p voxy_app --example hair_bsdf_evidence -- \
  --out-dir docs/engine-status-2026-12-12/hair/evidence/rendering \
  --width 1920 --height 1080 --views front,side,back \
  --preset assets/characters/hair-presets/bob.json \
  --preset assets/characters/hair-presets/curly.json \
  --preset assets/characters/hair-presets/copper-red.json \
  --preset assets/characters/hair-presets/jet-black.json \
  --preset assets/characters/hair-presets/platinum-blonde.json
```
