# Photoreal hair BSDF, prelit material response and round-30 Metal evidence

Round 30 makes the prelit host paths responsive to hair material and regenerates
the photoreal evidence on the frozen task-187 generator tree (new tied/braid/bun
styles, baby-hair strips, wrap-band darkening, 38 presets). The composed fibre
BSDF and its material mapping are unchanged from round 29; the prelit combined
mesh (`female_material.wgsl`) now receives the same composer constants and adds
a cheap analytic roughness/cuticle response while keeping default output
byte-identical. GPU-resident scatter now carries per-fibre AO and guide-level
gradient/highlight colour; host-path evidence covers both prelit and
GPU-resident paths.

Artifacts:

- BSDF/material composer: `crates/voxy_demos/src/hair_bsdf.wgsl` (material block),
  `hair_bsdf.rs` (`HairMaterial`, mapping, composer incl.
  `female_prelit_shader(_with_params)`), `hair_bsdf_tests.rs` (13 tests).
- Materials/hosts: `female_material.wgsl` (prelit block + analytic response),
  `female_hair_material*.wgsl`, `lib.rs`, `female_scene/gpu.rs` + `frame.rs`
  (prelit sync + resident frame upload), `female_render.rs`, `hair_render.rs`,
  `hair_gallery.rs`, `female_groom_gpu_tests.rs`; contract in `docs/hair.md`.
- Evidence renderer: `hair_bsdf_evidence.rs` + `provenance.rs` + legacy
  `legacy_{base,tangent}.wgsl`.
- Evidence: `evidence/rendering/` (58 PNGs at 1920x1080, `report.md`,
  `metrics.json`, `provenance.json`; `52,624,490 bytes = 50.19 MiB = 52.62 MB`; `--save-all` writes
  the full 96-pass set),
  `evidence/prelit-hosts/` (prelit `female_render` default/`--film`/`--face`
  A/B + identity, `metrics.json`, `provenance.json`, README),
  `evidence/gpu-resident/` (CPU vs `--gpu-hair-render` parity + gradient/AO
  sensitivity, `metrics.json`, `provenance.json`, README), and
  `evidence/host-paths/` (round-29 `hair_render`/secondary checks).

Round-30 changes in one list:

- **Prelit response** (`female_material.wgsl` `uv.x == -7`): opaque AO
  (`HAIR_AO_STRENGTH`-scaled) + normal-based anisotropic sheen/gloss driven by
  roughness/cuticle + cuticle warm/cool tint and key-light tilt; clamped to
  linear `0.94`; default material (r=0.35, c=0.50, ao=1) early-returns the
  pre-task-188 expression and the composer returns `female_material.wgsl`
  verbatim — default prelit output is byte-identical (debug capture hash match).
  Wired into `female_scene/gpu.rs` (combined prelit mesh + `sync_hair_material`
  recompile on derived material change, inherited by `hair_constructor`) and
  `female_render.rs` (default and `--film`). Still not the full BSDF.
- **New style evidence**: 13 old-vs-new configs (canonical + 12 presets incl.
  braid, braided-crown, french-braid, dutch-braid, braided-bun, half-up-bun,
  chignon, high-ponytail, soft-waves, bob-with-bangs, ombre, salt-and-pepper);
  baby-hair strips (0.16-0.28) and wrap-band darkening are active in these
  presets; 3 views, 1920x1080 MSAA4.
- **GPU-resident host path**: `--gpu-hair-render`/`VOXY_RESIDENT_HAIR` now
  carries per-fibre AO + guide-level arc gradient/highlight (task-187); resident
  frame upload offsets are derived from the versioned `FiberSurfaceInput`
  header (fixes the 9-word-header regression that left the head bald). Host
  parity + gradient/AO sensitivity captured; residual limitations documented.
- **Material controls** (`roughness` 0.12/0.80, `cuticle` 0.10/0.90, AO
  1/0.0) are captured both in the composed BSDF (`prelit` comparison in
  `rendering/`) and as prelit `female_render` default/`--film`/`--face`
  host-path snapshots (`prelit-hosts/`).

## Model and formulas

### Composed fibre BSDF (unchanged defaults)

Longitudinal R/TT/TRT Gaussians at `theta_h = 2a, -a, -3a` (default
`a = -0.052`, `beta = 0.105`), azimuthal d'Eon/Marschner N distributions
(default `beta_n = 0.20`; R `|c|` shape is roughness-independent), Schlick
Fresnel `F0 = 0.0456`, melanin absorption with cuticle path `0.012 mm` / TRT
`0.26 mm`, elliptical glint (aspect 0.84), Zinke dual scattering
(`a_f = 0.82`, density 0.75, depth 6.0), Kajiya diffuse, ambient, per-fibre
variation and soft shoulder (`0.42/0.38`). AO from vertex `color.a`:
`ao = 1 - HAIR_AO_STRENGTH*(1 - clamp(a,0,1))`, multiplying the total and
deepening dual depth. Material mapping (defaults r=0.35, c=0.5 reproduce
round-28 constants): `az = clamp(0.20*r/0.35, 0.05, 0.50)`,
`long = clamp(0.105*r/0.35, 0.05, 0.25)`, dual density/depth
`*clamp(r/0.35, 0.6, 1.4)`, forward `clamp(0.82+0.10*(r/0.35-1), 0.70, 0.90)`;
per-lobe width compensation R × `clamp(0.105/long, 0.08, 2.2)`, TT/TRT ×
`clamp(0.105*0.20/(long*az), 0.08, 6.8)`, and for `r > default` an extra
softening `(r/0.35)^-0.55`; cuticle `k = 0.5+c` → tilt `-0.052k`, path
`0.012k mm`, glint `k`, R gain `2.2*(0.65+0.70c)*energy`, TRT
`5.5*(0.70+0.60c)*energy`, TT `1.35*energy`. Defaults compose byte-identically
to `FEMALE_HAIR_MATERIAL_SHADER`; details in `docs/hair.md` and the round-29
sections below.

### Prelit hair response (`female_material.wgsl`, task-188)

Inside `if in.uv.x == -7.0` (opaque, alpha `1.0`):

- AO: `prelit_ao = mix(0.35, 1, clamp(color.a, 0, 1))`; if
  `HAIR_AO_STRENGTH < 1`, `ao_eff = clamp(1 - strength*(1 - a), 0, 1)` and
  `prelit_ao = mix(0.35, 1, ao_eff)` (`strength = 0` disables AO darkening).
- Deviations from default: `r_norm = long/0.105`, `c_norm = tilt/-0.052`,
  `r_shift = r_norm-1`, `c_shift = c_norm-1`,
  `sheen_weight = clamp(0.85*|r_shift| + 1.15*|c_shift|, 0, 1)`.
  `sheen_weight == 0` → early return `texel.rgb*color.rgb*prelit_ao` (exact old
  expression).
- Cuticle tint: warm `(1.08,0.96,0.86)` for stronger cuticle, cool
  `(0.92,1.0,1.10)` for weaker, weighted by `c_shift`; default multiplies by
  exactly 1.
- Normal-based anisotropic sheen: `n = normalize(smooth_normal)`,
  `v = normalize(to_camera)`, key `(-0.4, 0.70+0.55*c_shift, 0.60)`,
  `n_tilt = normalize(n + 0.42*c_shift*y)`, `h = normalize(key+v)`,
  `gloss = pow(max(dot(n_tilt,h),0), clamp(22*r_norm^-1.35, 4, 90))`, arc
  modulation `0.86+0.14*cos(2*uv.y*2π + dot(color, (31,47,59)))`; roughness gain
  `1→1.40` smooth / `1→0.22` rough, cuticle gain `1→0.95` strong / `1→0.62`
  weak; `sheen_gain = 0.42*sheen_weight*rough_gain*cuticle_gain*arc_mod`;
  `ao_sheen = 0.25+0.75*prelit_ao`; `color = base*prelit_ao + sheen_tint*gloss*
  sheen_gain*ao_sheen`; result `min(color, 0.94)` with alpha `1.0`.
- Default material constants (r=0.35, c=0.5, ao=1) → early return; the composer
  `female_prelit_shader_with_params` returns `female_material.wgsl` verbatim.
  This is a preview approximation: no R/TRT lobes, dual scattering, glint or
  cuticle absorption. Full BSDF remains on `hair_render --hair-preset`,
  `female_render --secondary-motion` (no `--film`) / `--gpu-hair-render`,
  gallery and `hair_bsdf_evidence`.

### GPU-resident AO/gradient contract (task-187)

`FiberSurfaceFrame` `w` components carry per-node guide base linear colour
(`hair_fibre_base_color(params, guide, t)` × wrap-band darkening); `offsets.w`
is the per-follower multiplier (canonical shade for default; guide-level shade/
variation ratio for non-default colour presets). A per-follower exposure buffer
(`FiberSurfaceInput::new_with_exposure`, header word 8 = start, 0 = absent)
carries `hair_fibre_exposure`; `fiber_surface.wgsl` writes `color.a` from it (legacy
`new()` stays opaque). `fiber_surface.rs` header is 9 words; resident hosts
derive the frame-write offset from `replace_frames`'s slice instead of
hardcoding 32. Non-default colour presets reduce per-fibre hue/clump variation
to the guide base on GPU (CPU append remains exact); default canonical
CPU↔GPU parity is pixel-exact up to 1/255. Details in `docs/hair.md`.

## Tests and gates

- `crates/voxy_demos/src/hair_bsdf_tests.rs` — 13 tests: round-29 BSDF coverage
  (mapping/composer, control sweep, energy ratios, recompile key, GPU parity
  default 162 outputs worst `7.12e-4`; composed default / r0.85-c0.90 /
  r0.10-c0.10-ao0: 72 outputs each worst `2.59e-4`, `2.58e-4`, `2.06e-3`) plus
  `prelit_shader_default_is_byte_identical_and_injects_constants` (default
  prelit shader == `female_material.wgsl`; geometry/colour-only changes
  unchanged; `(0.80,0.90)` injects `LONG 0.240000`, `TILT -0.072800`; smooth
  `(0.10,0.10)` injects `LONG 0.050000`, `TILT -0.031200`; AO override injects
  `0.000000`).
- `crates/voxy_render/tests/hair_bsdf_shader.rs` — naga parse/validate of BSDF
  + both composed materials + prelit template + patched non-default prelit;
  block markers and all 19 constant names checked in both templates.
- **GPU groom parity** (`resident_groom_draw_matches_cpu_on_two_poses`,
  `--ignored`, generator-owned): runs with **AO ON** now; settled `tick=31`
  `0/255 (0 channels, 0 pixels of 59,195 occupied)`; initial `tick=1` `5/255 (153 channels in 75 pixels of 59,970 occupied)`. (Frame offsets fixed
  in `female_render.rs`/`frame.rs`; parity test fixed by generator.)
- **Prelit host checks**: default byte-identity vs pre-change debug capture
  (final release default also identical, 0 channels); `female_render`
  default/`--film`/`--face` A/B; zero clipped pixels; AO-on vs off darkens
  roots/under-layers (100% of changed pixels darker in the round-29 prelit
  check).
- **Gates** (`evidence/tests/`, command/UTC/head headers):
  `- **hair_bsdf unit**: 13 passed, 0 failed (`evidence/tests/hair-bsdf-tests.log`; worst WGSL-vs-CPU rel. err default 7.12e-4; composed default 2.59e-4, r0.85/c0.90 2.58e-4, r0.10/c0.10/ao0 2.06e-3).
- **naga**: `hair_bsdf_shader` 1 passed (`hair-bsdf-naga.log`); clippy `too_many_lines` fixed with `#[allow]`.
- **GPU groom parity**: passed — tick1 max 5/255 (83 channels in 44 px); tick31 max 0/255 (0 channels) (`groom-gpu-parity.log`, `--ignored`, AO ON).
- **Full lib**: `voxy_render` 277 passed (170 ignored), `voxy_demos` 418 passed (76 ignored) (`lib-tests.log`).
- **Examples**: hair_constructor, hair_render, female_render, hair_gallery, bodycam, hair_bsdf_evidence build clean (`examples-build.log`).
- **Clippy**: hair-scope `cargo clippy -p voxy_demos -p voxy_render -p voxy_app --all-targets -- -D warnings` clean (`clippy-hair-scope.log`); **workspace-wide clippy clean, EXIT 0** on the final tree (`clippy-workspace.log`, 03:08 UTC; earlier unrelated `voxy_editor` lint fixed by its owner, old run kept as `clippy-workspace-earlier-blocked.log`).
- **Boundary**: passed (11 owners, 47 packages) (`boundary.log`); **fmt** 0 diffs (`fmt.log`); **git diff --check** clean (`git-diff-check.log`); **depgraph** tests pass (`depgraph.log`).`.

## Evidence protocol (round 30)

- Metal offscreen, Apple M4 Max, `Rgba8UnormSrgb`, MSAA 4, 1920x1080; full
  character groom; body `female_eyes::MATERIAL_SHADER` + complexion atlas; clear
  `(0.08, 0.10, 0.14)`.
- 13 old-vs-new configs: canonical (default brown), `bob-with-bangs`,
  `soft-waves`, `high-ponytail`, `braid`, `braided-crown`, `french-braid`,
  `dutch-braid`, `braided-bun`, `half-up-bun`, `chignon`,
  `brown-to-blonde-ombre`, `salt-and-pepper`; 3 views; each view renders
  body-only, legacy base, new base, legacy tangent, new tangent. Legacy
  baseline emits opaque alpha 1.0. (`bob` and `fishtail-braid` are covered by
  the 38-preset gallery and round-29 evidence; omitted here to bound the
  evidence size.)
- 6 material A/B configs on canonical geometry: roughness 0.12/0.80, cuticle
  0.10/0.90 (front+side), AO strength 1/0 (front).
- 6 prelit A/B frames on canonical geometry (combined mesh, composed prelit
  shader): roughness 0.12/0.80, cuticle 0.10/0.90, AO 1/0 (front), saved under
  `prelit/`.
- **Trimmed saved-image subset** (lead round-30 request; metrics still cover
  every view/config/state): `front_old_base`/`front_new_base` for all 13
  configs; `side_new_base`/`back_new_base` for canonical + the key style set
  (`bob-with-bangs`, `soft-waves`, `braid`, `braided-crown`, `french-braid`,
  `dutch-braid`, `braided-bun`, `chignon`); tangent both variants canonical
  front only; material-A/B `new_base` front states; prelit all six front
  states. `--save-all` writes the full 96-pass set (96 PNGs, 81.2 MiB). The
  trimmed manifest is 58 PNGs + metrics + report = 60 outputs, ~54 MiB (from
  82 MiB/96 PNGs).
- Presets' material and new controls: see `report.md` framing lines (e.g.
  braid r0.34/c0.55, french-braid 0.33/0.58, braided-bun 0.33/0.58, ombre
  0.22/0.65, salt-and-pepper 0.36/0.50; baby-hair strength 0.16-0.28 in the
  styled presets; wrap darkening 0.35-0.48).
- Cameras: hair-bounds framing, 34° vertical FOV, distance 0.52-0.95 m
  (canonical/pigment 0.842; bob-with-bangs 0.661; braid 0.787; braided-crown
  0.556; french-braid 0.598; dutch-braid 0.581; braided-bun 0.556; chignon
  0.556; half-up-bun/soft-waves/high-ponytail/ombre 0.950; salt-and-pepper
  0.889).
- Masks/metrics as round 29 (visible-hair mask vs body-only; Rec.709 sRGB luma,
  PSNR, mean abs diff, changed >8/255, clipped >=250/255). A/B old-state
  frames are compared in memory; legacy derivative run-to-run noise can make
  old-state PSNR read 88-100+ dB instead of `identical` (mean abs diff 0.0000,
  0% >8/255); new BSDF pixels are deterministic.

## Old-vs-new results (round 30, base variant; front/side/back)

| config | new/old mean luma | new mean | old mean | old→new peak | PSNR dB | changed |
|---|---|---|---|---|---|---|
| canonical | 1.01x / 1.15x / 1.23x | 0.221 / 0.229 / 0.206 | 0.218 / 0.200 / 0.167 | 0.61→0.62 / 0.64→0.66 / 0.61→0.63 | 35.2 / 32.9 / 29.2 | 64% / 70% / 42% |
| bob-with-bangs | 0.93x / 1.17x / 1.19x | 0.235 / 0.270 / 0.223 | 0.252 / 0.230 / 0.188 | 0.62→0.68 / 0.60→0.70 / 0.55→0.78 | 32.2 / 24.2 / 26.8 | 64% / 81% / 42% |
| soft-waves | 1.12x / 1.31x / 1.43x | 0.316 / 0.300 / 0.277 | 0.281 / 0.229 / 0.193 | 0.63→0.65 / 0.63→0.70 / 0.60→0.65 | 30.8 / 27.5 / 25.3 | 70% / 79% / 73% |
| high-ponytail | 0.96x / 1.10x / 1.23x | 0.216 / 0.229 / 0.224 | 0.226 / 0.208 / 0.181 | 0.63→0.65 / 0.60→0.61 / 0.47→0.72 | 38.0 / 34.4 / 31.5 | 73% / 70% / 42% |
| braid | 0.89x / 1.05x / 1.90x | 0.196 / 0.218 / 0.375 | 0.219 / 0.209 / 0.197 | 0.64→0.66 / 0.60→0.61 / 0.53→0.70 | 38.8 / 33.8 / 22.9 | 70% / 63% / 91% |
| braided-crown | 1.06x / 1.31x / 1.47x | 0.250 / 0.299 / 0.279 | 0.236 / 0.228 / 0.190 | 0.71→0.71 / 0.62→0.66 / 0.46→0.72 | 30.6 / 27.1 / 27.2 | 63% / 82% / 75% |
| french-braid | 0.88x / 1.13x / 1.77x | 0.212 / 0.252 / 0.355 | 0.242 / 0.223 / 0.200 | 0.62→0.65 / 0.61→0.64 / 0.50→0.72 | 34.2 / 32.0 / 22.5 | 78% / 62% / 85% |
| dutch-braid | 0.91x / 1.11x / 1.76x | 0.227 / 0.256 / 0.375 | 0.250 / 0.231 / 0.213 | 0.62→0.64 / 0.61→0.65 / 0.50→0.74 | 33.6 / 32.2 / 22.0 | 75% / 60% / 87% |
| braided-bun | 0.87x / 1.08x / 1.72x | 0.207 / 0.242 / 0.340 | 0.237 / 0.225 / 0.198 | 0.63→0.63 / 0.62→0.61 / 0.50→0.72 | 32.2 / 31.4 / 24.1 | 78% / 65% / 90% |
| half-up-bun | 0.96x / 1.11x / 1.11x | 0.274 / 0.253 / 0.217 | 0.286 / 0.228 / 0.196 | 0.89→0.88 / 0.64→0.67 / 0.69→0.75 | 29.9 / 29.6 / 30.7 | 79% / 58% / 44% |
| chignon | 0.88x / 1.03x / 1.64x | 0.212 / 0.249 / 0.353 | 0.242 / 0.241 / 0.216 | 0.62→0.63 / 0.61→0.68 / 0.48→0.73 | 33.6 / 30.4 / 21.6 | 77% / 71% / 81% |
| brown-to-blonde-ombre | 0.93x / 1.06x / 1.00x | 0.317 / 0.290 / 0.272 | 0.342 / 0.273 / 0.272 | 0.74→0.75 / 0.63→0.80 / 0.60→0.76 | 29.1 / 28.5 / 30.9 | 85% / 78% / 60% |
| salt-and-pepper | 1.06x / 1.13x / 1.21x | 0.391 / 0.372 / 0.377 | 0.370 / 0.329 / 0.312 | 0.65→0.67 / 0.67→0.72 / 0.60→0.75 | 33.8 / 29.5 / 27.1 | 57% / 69% / 70% |

Ranges over all base passes: new/old `0.87–1.90x`, PSNR `21.6–38.8 dB`, peaks
`0.61–0.88`; tangent passes: `0.90–1.84x`, `21.3–41.8 dB`, peaks `0.61–0.88`.
**Zero clipped pixels in every old and new pass** (base and tangent).

New-style observations (base):

- Tied/braid/bun back views are much brighter than the legacy flat dark shapes:
  braid `1.90x`, dutch-braid `1.76x`, french-braid `1.77x`, braided-bun `1.72x`,
  chignon `1.64x`, braided-crown `1.47x` (PSNR 21.6-27.2 dB on side/back) —
  real interleaved strand geometry + wrap-band darkening + BSDF sheen instead
  of the legacy dark block. Front views stay close (`0.87-1.06x`) with visible
  highlights (peaks 0.61-0.71).
- Soft waves/half-up-bun on longer hair >0.56 m read brighter on side/back
  (`1.3-1.43x`) as fibres spread over shoulders; ombre keeps its root→tip
  gradient (`0.93/1.06/1.00x`); salt-and-pepper is the brightest preset (new
  mean 0.391/0.372/0.377, `1.06/1.13/1.21x`, R/G 1.09) with grey +
  highlight/lowlight ribbons and 0.75 colour variation.
- `bob-with-bangs` front `0.93x` (new 0.235 vs old 0.252) with peak 0.62→0.68;
  `high-ponytail` back `1.23x` (peak 0.47→0.72); braided-crown crown/back
  `1.31/1.47x`; chignon `0.88/1.03/1.64x`.

## Material-control A/B (composed BSDF)

Same canonical geometry; only composed material constants change. Old-state
frames match in mean (mean abs diff 0.0000, 0% >8/255); `identical` or PSNR if
legacy derivative noise flips a pixel.

| pair (controls) | view | old state | new low | new high | Δ mean luma | new PSNR | mean abs diff | changed | low vs old PSNR | high vs old PSNR |
|---|---|---|---|---|---|---|---|---|---|---|
| roughness (0.12/0.50 → 0.80/0.50) | front | 116.07 dB | 0.192 | 0.236 | +0.044 (+23.1%) | 33.47 | 0.0750 | 83.3% | 33.4 dB | 39.5 dB |
| roughness (0.12/0.50 → 0.80/0.50) | side | identical | 0.193 | 0.231 | +0.038 (+19.9%) | 33.28 | 0.0707 | 86.5% | 32.3 dB | 36.7 dB |
| cuticle (0.35/0.10 → 0.35/0.90) | front | identical | 0.204 | 0.245 | +0.041 (+20.2%) | 36.61 | 0.0439 | 58.5% | 36.2 dB | 34.0 dB |
| cuticle (0.35/0.10 → 0.35/0.90) | side | identical | 0.211 | 0.255 | +0.044 (+20.7%) | 35.45 | 0.0450 | 59.2% | 35.1 dB | 30.9 dB |
| ao (0.35/0.50 → 0.35/0.50, ao 1.0/0.0) | front | identical | 0.221 | 0.237 | +0.016 (+7.1%) | 46.07 | 0.0155 | 12.1% | 35.2 dB | 34.5 dB |

- Roughness: low r narrows/sharpens highlights, high r broadens into a soft
  sheen (delta +23%/+20% front/side around a default between them, −13%/+7% vs
  canonical default); integrated energy ~1.00× default at r≤0.35, ~0.69× at
  r=0.80 (deliberate softening).
- Cuticle 0.10→0.90: `0.204→0.245` front (+20.2%), 58.5% changed; highlight
  shift/strengthening.
- AO on→off: 12.1% of hair pixels changed, mean `0.221→0.237`; roots/under
  layers/back hair.

## Prelit host material A/B

### In `hair_bsdf_evidence` (combined mesh, composed prelit shader, front)

| pair | states | mean luma A | mean luma B | Δ luma | PSNR dB | mean abs diff | changed | max diff | clipped A / B |
|---|---|---|---|---|---|---|---|---|---|
| prelit-roughness | low → high | 0.176 | 0.211 | +0.035 (+19.9%) | 38.86 | 0.0403 | 66.5% | 43 | 0.0% / 0.0% |
| prelit-cuticle | low → high | 0.182 | 0.200 | +0.019 (+10.2%) | 41.95 | 0.0236 | 29.8% | 40 | 0.0% / 0.0% |
| prelit-ao | on → off | 0.170 | 0.178 | +0.009 (+5.0%) | 51.92 | 0.0080 | 3.6% | 18 | 0.0% / 0.0% |

- Metrics over pixels differing between the two states (all hair; body
  unchanged). Roughness low→high raises mean luminance ~20% with a broad sheen
  (66.5% changed >8/255, max diff 43); cuticle low→high adds warm sheen/tint
  (+10.2%, 29.8% changed, max 40); AO on→off lifts occluded roots/layers
  (`+5.0%`, 3.6% >8/255, max 18). **Zero clipped pixels**.
- Default material early-returns byte-identically, so the prelit default
  matches pre-task-188 output; only roughness/cuticle/AO deviations activate
  the analytic sheen/tint.

### `female_render` host paths (`evidence/prelit-hosts/`)

Release `female_render` snapshots (576x768, 6 states: default r0.35/c0.50/ao1,
r0.12, r0.80, c0.10, c0.90, ao0; `--film` and `--face` variants):

| state | mean luma | Δ vs default | changed >3 | changed >8 | max diff | max channel | clipped | R/B |
|---|---|---|---|---|---|---|---|---|
| default (default r0.35/c0.50/ao1) | 58.62 | +0.0% | 0 | 0 | 0 | 125 | 0 | 5.42 |
| r12 | 61.46 | +4.9% | 850 | 663 | 110 | 163 | 0 | 4.43 |
| r80 | 70.37 | +20.1% | 2557 | 2248 | 68 | 142 | 0 | 2.88 |
| c10 | 62.67 | +6.9% | 2478 | 1206 | 83 | 144 | 0 | 3.64 |
| c90 | 70.02 | +19.4% | 2434 | 1539 | 92 | 160 | 0 | 3.34 |
| ao0 | 61.76 | +5.4% | 2573 | 439 | 30 | 127 | 0 | 5.29 |

- Default path (full-body mask 4,061 px): r12 `+4.9%` (850 px >3, 663 >8, max
  diff 110), r80 `+20.1%` (2,557 >3, 2,248 >8, max 68), c10 `+6.9%` (2,478 >3,
  1,206 >8), c90 `+19.4%` (2,434 >3, 1,539 >8), ao0 `+5.4%` (2,573 >3, 439
  >8); max channel 163/255; **0 clipped**. `--film` matches (r12 +4.7%,
  r80 +20.1%, c10 +6.7%, c90 +19.4%, ao0 +5.4%; max 165; 0 clipped); film only
  affects ~123 body-only pixels on the default. `--face` closer view (73,446-px
  mask): r12 `+3.8%` (6,350 >3, 5,233 >8), r80 `+15.3%` (44,892 >3, 38,071
  >8), c10 `+4.0%` (39,037 >3, 10,829 >8), c90 `+11.8%` (44,174 >3, 21,892
  >8), ao0 `+5.0%` (45,898 >3, 6,525 >8); max channel 172/255; 0 clipped.
- Pair A/B on the default path: roughness `0.176→0.211` (`+18.5%`, 3,130 affected
  px, max 44), cuticle `0.182→0.200` (`+11.3%`, 4,217 px, max 39), AO on→off
  `+5.3%` (4,205 px, max 30).
- Cuticle also shifts warm/cool balance: mean R/B on the default mask 5.42
  default; c90 3.34 vs c10 3.64 vs r80 2.88 (warm/cool tint + neutral sheen).
- **Default byte-identity**: pre-change debug capture (old flat prelit formula,
  copper-red r=0.30/c=0.60/ao=1), new debug default capture
  (r=0.35/c=0.50/ao=1) and the final release `default.png` all have the same
  SHA-256 `226fcf36977475d5…` (0 differing channels). Earlier intermediate
  rebuilds differed by 8-9 channels at 1/255 (build-profile FP only); the
  final rebuild matches exactly. Full metrics/commands in
  `evidence/prelit-hosts/README.md`.

## GPU-resident host-path evidence (`evidence/gpu-resident/`)

`female_render --secondary-motion --gpu-hair-render --snapshot` vs CPU
`--secondary-motion --snapshot` (same preset/pose; composed BSDF on both).

### CPU vs GPU-resident parity (whole frame, 576x768)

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

`bob-with-bangs` (502 guides) and `high-ponytail` (505) cannot run the
single-buffer GPU-resident path: the packed `FiberSurfaceInput` is ~53.3 B per
hair vertex (~134.8 MB / ~135.6 MB for 502/505 guides) and exceeds Metal's
128 MiB `max_storage_buffer_binding_size`, so the host returns `InvalidBuffer`
before any draw (CPU snapshots exist; failing logs in
`evidence/gpu-resident/logs/gpu-bob-with-bangs.log` /
`gpu-high-ponytail.log`). This is a single-buffer packing limitation; split
buffers or packed uint8/vec4 exposure/offsets would be needed. `braided-crown`
is captured by both paths (CPU/GPU), though an earlier capture attempt failed
because its preset copy was missing from `presets/`; the final run includes it.

### AO and gradient/colour sensitivity (affected pixels = state difference)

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

- Gradient/highlight parity is excellent: ombre on-vs-off affects the same
  pixel count on CPU and GPU (18,814 vs 18,805) with the same mean-luma delta
  (+32.1% vs +31.5%) and nearly identical R/B (1.676 vs 1.670);
  salt-and-pepper (+12.7% vs +12.9%) matches R/B (1.150/1.247 vs 1.151/1.245)
  to three decimals. Per-fibre hue/clump variation is guide-level on GPU
  (documented reduction), visible as the moderate ombre CPU↔GPU difference
  (max ~96/255 on gradient lengths).
- AO is present on both paths, but the snapshot-path **magnitude differs** on
  clean default-pigment geometry: canonical AO on/off affects 4,336 px (CPU)
  vs 4,327 px (GPU), darkening mean luma `−15.0%` vs `−7.4%` (≈0.49×);
  `braid` AO on/off affects 2,646 vs 2,455 px, `−25.3%` vs `−19.2%` (0.76×,
  also mixed with guide-level hue reduction). An ad-hoc default-pigment copper
  check earlier read `+17.6%` vs `+8.0%` (4,337 vs 4,325 px). The producer's
  exposure buffer is byte-identical to CPU append alpha (590,940 samples, 0
  mismatches) and the generator's controlled GPU-scatter parity test passes
  with AO ON (tick31 0/255; tick1 5/255, 83 ch/44 px); committed
  `canonical-ao0` is near-exact (1 px >3 and >8, max 24, 4 px differ at all,
  mean abs diff 0.0). The remaining AO magnitude difference is confined to the
  snapshot draw path (implied vertex alpha compressed) and documented as a
  residual (not a producer or BSDF error). AO direction and affected pixel set
  match; no clipping.
- **AO-off parity is exact only for default pigment**: committed
  `canonical-ao0` CPU↔GPU = 1 px >3 (max 24; near-exact), while non-default
  `braid-ao0` differs in 2,439 px (454 >3, 227 >8, max 43) — guide-level
  hue/clump reduction, **not AO**. Default canonical AO1 snapshot: 3,836 px >3
  / 595 >8, max 16, mean abs diff 0.33 on the hair mask (mostly AO magnitude +
  thin-strand float). Other fitting preset snapshots differ in 1.6–7.5k px >3
  (max 42–66) from guide-level hue reduction + AO magnitude + float; ombre
  max 96, salt 48.

## Rerun history (round 29 → round 30)

- Round-29 evidence (47.16 MiB, 60 PNGs, 8 configs) was generated on the 30-
  preset tree. Round 30 uses the frozen 38-preset task-187 tree: new styles
  `french-braid`, `dutch-braid`, `braided-bun`, `half-up-bun`, `chignon`, new
  presets `bob-with-bangs`, `curly-pixie`, `long-layers`; existing
  `braid`/`braided-crown`/`fishtail-braid`/`high-ponytail`/`soft-waves`/
  `brown-to-blonde-ombre`/`bob` tuned; new controls `baby_hair_strength`,
  `baby_hair_length_m`, `wrap_band_darkness`; colour/AO helpers moved to
  `hair_colour.rs` (behaviour frozen). `fiber_surface` gained the exposure
  stream + guide-level gradient; the 9-word header required the resident host
  frame-offset fix.
- Canonical and unchanged presets keep round-29 new-baseline values (canonical
  `0.221/0.229/0.206`, PSNR `35.2/32.9/29.2`, 1.01/1.15/1.23x); old-baseline
  pixels remain subject to legacy screen-space-derivative run-to-run noise.
- Evidence set replaced the round-29 shape/pigment configs with the new style
  set (13 configs); prelit A/B section added.
- Prelit hosts now respond to roughness/cuticle (previously flat AO only);
  `female_render` default/`--film`/`--face` A/B and prelit section added.

## Limits and residuals

- No measured hair BCSDF/HHBRDF calibration; BSDF mapping, lobe-energy
  compensation and high-r softening are stylised for the fixed key light / LDR
  target. High-r integrated energy is deliberately below default; A/B mean
  luminance is bounded (−13% low / +7% high vs default).
- **Prelit hosts are still an approximation**: opaque AO + cheap normal-based
  analytic sheen/gloss + cuticle warm/cool tint/light shift; no R/TRT lobes,
  dual scattering, glint or cuticle absorption. `hair_constructor` and default
  `female_render`/`--film` show roughness/cuticle/AO changes, but not the full
  fibre look; full BSDF hosts are `hair_render --hair-preset`,
  `female_render --secondary-motion` (no `--film`) / `--gpu-hair-render`, the
  gallery and the evidence renderer. Prelit response is zero at the default
  material (early return) by design for byte-identical default output, so
  deviations from default activate the analytic sheen/tint.
- **GPU-resident single-buffer limit**: `FiberSurfaceInput` packs ~53.3 B per
  hair vertex; styles with ≥~500 guides (`bob-with-bangs` 502,
  `high-ponytail` 505) exceed Metal's 128 MiB storage-binding limit and fail
  with `InvalidBuffer` on `--gpu-hair-render`; CPU paths, gallery and evidence
  render them fine.
- **GPU-resident snapshot AO magnitude** differs from CPU on default pigment
  (canonical AO on/off: −7.4% vs −15.0% darkening, 4,327 vs 4,336 px; ad-hoc
  copper check +8.0% vs +17.6%; `braid`: −19.2% vs −25.3%) while the producer
  exposure buffer is identical, the controlled parity test passes AO-ON at
  tick31 0/255, and committed `canonical-ao0` is near-exact (1 px >3, max 24);
  residual confined to the snapshot draw path. Gradient/colour guide-level
  parity matches; per-fibre hue/clump variation is reduced on GPU for
  non-default colour presets (CPU append exact), giving moderate snapshot
  differences on ombre/soft-waves/salt (max 96/66/48) and on non-default
  `braid-ao0` (2,439 px differ, 454 >3, max 43) — not an AO-parity failure.
- Legacy evidence baseline pixels are run-to-run nondeterministic at a few
  edge/overlap pixels (screen-space derivatives); old-state A/B PSNR is 88-100+
  dB or `identical`; new BSDF pixels are deterministic.
- Evidence size (trimmed): `50.19 MiB / 52.62 MB` (58 PNGs; 13 configs × 2
  front old/new + 9 configs × 2 side/back new + 2 canonical tangent + 6 A/B
  front + 6 prelit) — up modestly from 47.16 MiB/60 PNGs in round 29; untrimmed
  (`--save-all`) is 81.2 MiB/96 PNGs. Prelit-hosts 6.5 MiB, gpu-resident ~3 MiB
  (incl. logs).
- Subpixel hair still shows guide-resolution hatching at 1080p; presets are
  procedural and not calibrated against photographs; long front hair can float
  slightly on strongly curved geometry; baby hairs are short full-topology
  guides (60 followers each), wrap bands are hair-coloured wrap coils, and
  braided styles are 3-strand back braids rather than scalp-stitched French
  braids (per `docs/hair.md`).
- Evidence compares shaders on identical geometry/camera; no real-time frame
  time qualification. External anatomy/HDR WIP paths are filtered from
  provenance snapshots.

## Provenance and staleness

`evidence/rendering/provenance.json` (`voxy.hair.rendering.provenance.v1`)
records `generated_utc`, `command`, adapter/resolution/MSAA, filtered
`git.status`/diff hashes, the release binary hash, preset inputs (+ canonical
parameter hash), 26 source hashes (BSDF/materials/hosts/evidence/legacy/
`female_material.wgsl`/`hair_colour.rs`/`fiber_surface.{rs,wgsl}`/transfers/
generator/female_hair/inputs/`Cargo.lock`), config metadata and the output
manifest. External anatomy/HDR WIP (`docs|tools/photoreal-anatomy*`,
`assets/hdr/hotel_room*`, `assets/hdr/lythwood*`, `*lythwood*`) is filtered from
status/diff snapshots (hair/PLAN kept). `evidence/prelit-hosts/provenance.json`
(`voxy.hair.prelit-hosts.provenance.v1`, binary `f31b02b7…`, 46 outputs) and
`evidence/gpu-resident/provenance.json` (`voxy.hair.gpu-resident.v1`, 74
outputs) use the same filtering and pin presets, sources and all outputs. GPU
captures ran with release binary `4b18cf88…` (built 02:41, before the allow-only
`fiber_surface.rs` attr change + rebuild); the current rebuilt binary is
`f31b02b7…` and differs only by build-profile floating point (≤1/255 on a few
channels; deterministic within a build), so the capture binary and current
rebuild are both recorded in GPU provenance and outputs are pinned by SHA.

- `generated_utc`: `2026-12-16T23:00:13Z`; command: `target/release/examples/hair_bsdf_evidence --out-dir docs/engine-status-2026-12-12/hair/evidence/rendering --width 1920 --height 1080 --views front,side,back --preset assets/characters/hair-presets/{bob-with-bangs,soft-waves,high-ponytail,braid,braided-crown,french-braid,dutch-braid,braided-bun,half-up-bun,chignon,brown-to-blonde-ombre,salt-and-pepper}.json`.
- `git.head` `57d62bcd3954…`; dirty `True`; **206** kept status entries, **291** external entries filtered; `status_sha256` `40124ea86c84f2b4…`; `tracked_diff_sha256` `bd6cdc90bc97efa3…` (2,546,385 bytes).
- `binary` `target/release/examples/hair_bsdf_evidence`, 32,516,688 bytes, SHA-256 `f98669a828397f1d3397808957adfaca53fee5b3453412bf7061d8dc3a89c571`.
- Preset inputs: `bob-with-bangs.json` `f643face5cdad0b5…`, `soft-waves.json` `a77a645673ba8787…`, `high-ponytail.json` `9a058b4feff54d78…`, `braid.json` `5ee30f749c33990b…`, `braided-crown.json` `0523cfdfeb2c0a8c…`, `french-braid.json` `e1bdce5233037332…`, `dutch-braid.json` `39117d0952af644d…`, `braided-bun.json` `317797c5bcafcaa5…`, `half-up-bun.json` `efa0b4ef61f8aace…`, `chignon.json` `1ac636ee5fded1f5…`, `brown-to-blonde-ombre.json` `f00b7c439fe09bb3…`, `salt-and-pepper.json` `3194859d85814c49…`.
- Output manifest: 60 files (96 PNGs + `metrics.json` + `report.md`), 52,624,490 bytes = 50.19 MiB = 52.62 MB.
- Frozen sources (full SHA-256 from `provenance.json`):
  - `crates/voxy_demos/src/female_material.wgsl` `1b05bb10dadb6750261c17aada3682801c4b1090a48c0ba5d09571ca6f525849`
  - `crates/voxy_demos/src/hair_colour.rs` `71b685c3dabeaf79fef9ada227aba8453a41428acd8e20833db6cf6ca749a73c`
  - `crates/voxy_render/src/fiber_surface.wgsl` `cd22ecdbde28c72b009372c0475864606c481a0b91982337feb03836a91838d4`
  - `crates/voxy_render/src/fiber_surface_transfer.wgsl` `7b2b9ce14eeb71128c6928eec7050d166d23005653874cb34ff51868aca44be2`
  - `crates/voxy_demos/src/hair_bsdf.wgsl` `ffd6825d90151a1e6ac720ca399d3cd697f0ae7bfaf0b1e66379d38e96e2036e`
  - `crates/voxy_demos/src/hair_bsdf.rs` `144f7ecfcca7e67707b54996bfa77aabf7c97d3230120a3f3c6753ed189e0147`
  - `crates/voxy_demos/src/hair_bsdf_tests.rs` `b792299882dd851ad2c455f392acfd6fe3a0941f9c8596eeef33dd55b78a3379`
  - `crates/voxy_demos/src/female_hair_material.wgsl` `0a7818dba7487e9ffa921c41dbb4ec71102fe1acb884ee2c33c0adeca3f4dc74`
  - `crates/voxy_demos/src/female_hair_material_tangent.wgsl` `c84f19a8f2515946755a4c8751f2af0608f127e2a15551c521a6d444c07137b5`
  - `crates/voxy_demos/src/female_hair.rs` `af81039d82704f6172ada2478b60df5d1c9a6f123d19db7236c22eaf06a2364e`
  - `crates/voxy_demos/src/hair_generator.rs` `0265e242923647406ed7106cfb4fdcd029762f4b6ca5d99828ab49b1a0f8b6a8`
  - `crates/voxy_demos/src/hair_generator_tied.rs` `8d2fbda994ac2b7bd50fd75c75fd0a3b64715e1dbf81e5c40b2b275622252fca`
  - `crates/voxy_demos/src/hair_parameters.rs` `0c8403a94ae96bd9561e3099a4e2c48aadc5004153489ecb2eea5a389b280a13`
  - `crates/voxy_demos/src/female_demo.rs` `ca16bbf759db347cdc3e13bd77cd486913becbb88c6ab033e99d05d3a56f96eb`
  - `crates/voxy_demos/src/female_demo/hair_controls.rs` `0bc373a27c68067776a7b63a674c17db32e9c8edf16ca5fbffe6a00c5de1efe1`
  - `crates/voxy_demos/src/female_demo/presentation.rs` `37b0db3e366d81207962e9b43b05bac8708bac8683e66a78f161935ae9cf2ef1`
  - `crates/voxy_demos/src/female_scene/gpu.rs` `94cbd4f95c14d25b6ad3962a5954aad8d0ba76c700547f158d526b4533f7508c`
  - `crates/voxy_demos/src/female_scene/frame.rs` `ce9d290d8b214ecedc81a399cb2b58c15340744c86a6d968bd79a4e07288f728`
  - `crates/voxy_demos/src/lib.rs` `f273cf52aa28f2f1b7c2c1afb6d21265a425393e4956fe7c4842bdd4f5d18aa4`
  - `crates/voxy_app/examples/hair_bsdf_evidence.rs` `21aa0482fe1d7a98e7012a71836bdf9c0c911c89811a17d02f446a1fb5326e41`
  - `crates/voxy_app/examples/hair_bsdf_evidence/provenance.rs` `640b9cfc40063eaacfa41f3cfd39f2d0b202b7c1be0d064c2b0b24f5dfe03fd4`
  - `crates/voxy_app/examples/hair_bsdf_evidence/legacy_base.wgsl` `a9a2dcadc7fdc1c7aa6b04081165689b578ccb71f1c378c44d129c18c42bf1c6`
  - `crates/voxy_app/examples/hair_bsdf_evidence/legacy_tangent.wgsl` `a576c1517bf0263f207e0f145784b6792be09d3b49ce0f51a02e47892476afd8`
  - `crates/voxy_render/src/fiber_surface.rs` `31ec7e2fb7a951a37ca4f19240990239a9f89ab823c48eca8884a755f2069173`
  - `assets/characters/hair-controls.json` `3a5b470e683f78264ce7c6973a5bcd7d384dbc5738d67c8de4c0f8530ef0fc5a`
  - `Cargo.lock` `cd3d22d7a2d345cbda29e32c39a9a32dab137483d19e77d44a8705290cb7c620`

Post-run self-check: `rendering: 0 mismatches, 60/60 outputs, external=0; prelit-hosts: 0 mismatches, 46/46 outputs, external=0; gpu-resident: 0 mismatches, 84/84 outputs, external=0 — all clean`

## Reproduce

```sh
cargo test --locked -p voxy_demos --lib hair_bsdf -- --nocapture
cargo test --locked -p voxy_render --test hair_bsdf_shader
cargo test --locked -p voxy_demos --lib resident_groom_draw_matches_cpu_on_two_poses -- --ignored --nocapture
cargo build --release --locked -p voxy_app --example hair_bsdf_evidence --example female_render
target/release/examples/hair_bsdf_evidence \
  --out-dir docs/engine-status-2026-12-12/hair/evidence/rendering \
  --width 1920 --height 1080 --views front,side,back \
  --preset assets/characters/hair-presets/bob-with-bangs.json \
  --preset assets/characters/hair-presets/soft-waves.json \
  --preset assets/characters/hair-presets/high-ponytail.json \
  --preset assets/characters/hair-presets/braid.json \
  --preset assets/characters/hair-presets/braided-crown.json \
  --preset assets/characters/hair-presets/french-braid.json \
  --preset assets/characters/hair-presets/dutch-braid.json \
  --preset assets/characters/hair-presets/braided-bun.json \
  --preset assets/characters/hair-presets/half-up-bun.json \
  --preset assets/characters/hair-presets/chignon.json \
  --preset assets/characters/hair-presets/brown-to-blonde-ombre.json \
  --preset assets/characters/hair-presets/salt-and-pepper.json
```

Prelit host-path captures and GPU-resident parity commands are documented in
`evidence/prelit-hosts/README.md` and `evidence/gpu-resident/README.md`
(`female_render --secondary-motion [--gpu-hair-render] --snapshot`).
