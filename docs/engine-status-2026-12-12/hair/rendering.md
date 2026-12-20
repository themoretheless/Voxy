> **Snapshot notice (2026-12-21):** this rendering/BSDF evidence was captured on
> 2026-12-17 from the legacy mesh-path look-dev snapshot (before the ribbon hair
> renderer and the hairline/braid/walk look-dev changes documented in
> `docs/hair-ribbons.md`). It is retained as an A/B record for the BSDF, material,
> AO/exposure and GPU-resident fixes of rounds 30–32; it does **not** describe the
> current ribbon look-dev, which is still a stylised mannequin look-dev and **not
> photorealistic**. Current visual evidence: `gallery/` (regenerated 2026-12-21)
> and local `artifacts/hair-optics/index.html`.

# Photoreal hair BSDF, lighting, self-shadow and GPU-resident parity — round 32 Metal evidence

Round 32 adds lighting depth (back/rim light + calibrated sky/environment
gradient), consumes the task-191 directional self-shadow through the existing
exposure/AO stream, fixes the GPU-resident snapshot AO magnitude bug (stale
exposure), and removes the ≥~500-guide `InvalidBuffer` limit via chunked
scatter/transfer. Evidence is regenerated on the frozen 46-preset task-191 tree
(45 controls, 33 styles, 22 tie options; new styles bubble-ponytail,
ponytail-wrap, braided-half-up, low-twist, loose-tendrils, wolf-cut,
bob-with-curtain-bangs, fishtail-crown; new controls `self_shadow_strength`,
`part_width`, `widow_peak`, `hairline_irregularity`).

> **Status (round 32): stylised look-dev, not photorealistic.** This result is
> an artist-directed look-dev approximation rendered on a mannequin. There is no
> photograph-reference validation against real hair, no measured fibre
> distribution or BCSDF, and the AO, directional self-shadow, rim/back light and
> sky gradient are analytic approximations, not physically calibrated lighting.
> The plan is to stop describing this work as "photoreal" (the historical
> section/preset names are kept for continuity); treat it as a stylised hair
> shader on a synthetic character, not a photoreal human-hair result.

Artifacts:

- BSDF/material composer: `crates/voxy_demos/src/hair_bsdf.wgsl`,
  `hair_bsdf.rs` (`HairMaterial` incl. task-192 lighting constants, CPU mirror,
  composers), `hair_bsdf_tests.rs` (14 tests).
- Hosts/materials: `female_material.wgsl` (prelit), `female_hair_material*.wgsl`,
  `lib.rs`, `female_scene/gpu.rs` + `frame.rs` (chunked resident hair +
  per-tick exposure refresh), `female_render.rs` (chunked resident path,
  per-tick exposure refresh, `--debug-exposure` diagnostic), `hair_render.rs`,
  `full_model_worker.rs` (publishes `hair_exposure` with frames),
  `female_hair.rs` (`gpu_surface_exposure`), `female_demo/presentation.rs`,
  `voxy_render/src/fiber_surface.rs` (`exposure_byte_offset`,
  `replace_exposure`, `split_chunks`, `FIBER_SURFACE_CHUNK_BYTES`, Clone).
- Evidence renderer: `hair_bsdf_evidence.rs` + `provenance.rs` +
  `ab_specs.rs` + legacy shaders.
- Evidence: `evidence/rendering/` (`52,564,304 bytes = 50.13 MiB = 52.56 MB`), `evidence/prelit-hosts/`
  (`3.4 MiB`), `evidence/gpu-resident/` (`3.5 MiB`),
  `evidence/host-paths/` (round-29 host checks kept), `evidence/tests/`.

Round-32 changes:

1. **Lighting (task-192)** — new injectable material constants in
   `hair_bsdf.wgsl` + CPU mirror: rim/back light (`HAIR_RIM_GAIN`,
   `HAIR_RIM_DIR`, `HAIR_RIM_RADIANCE`, `HAIR_RIM_GLOW`, `HAIR_RIM_POWER`) and
   sky gradient (`HAIR_SKY_HORIZON`, `HAIR_SKY_ZENITH`, `HAIR_SKY_GRADIENT`,
   `HAIR_SKY_GAIN`). Rim evaluates transmission-weighted Marschner R/TT/TRT
   lobes for a back light plus a broad forward-scattered translucent glow;
   the sky fill is a calibrated horizon→zenith gradient. Defaults calibrated so
   the look stays close to round 30 (CPU view-sphere mean 0.0641→0.0758,
   +18.2%; peak 0.2435→0.2584; backlit on/off 0.0369→0.0669 = +81%, front
   toward-rim +2.3%). A/B: rim off→on (front/side/back/closeup) and sky
   legacy→gradient, with new `closeup` view.
2. **Directional self-shadow consumption (task-191)** — the generator bakes
   deterministic key-light self-shadow into per-fibre exposure (`color.a`,
   `self_shadow_strength` 0..1, default 1.0; 0 = round-30 AO bit-exactly). The
   BSDF consumes it via `ao = 1 − HAIR_AO_STRENGTH·(1 − a)` on every term
   (including rim) and dual-scattering depth; no separate shader term is
   needed. Self-shadow A/B: canonical, soft-waves, braid, wolf-cut (`1` vs `0`).
3. **GPU-resident snapshot AO fix (real bug)** — the resident GPU input baked
   `hair_fibre_exposure` once at setup and hosts refreshed only frames;
   exposure is pose/root dependent (and with task-191 self-shadow strongly so),
   which caused the round-30 CPU −15.0% vs GPU −7.4% AO gap. `gpu_surface_exposure()`
   + `FiberSurfaceInput::replace_exposure()` + per-tick refresh in
   `female_render.rs` and `female_scene/frame.rs` fix it: after refresh CPU and
   GPU `color.a` are identical on all hair pixels (debug-exposure alpha
   artifacts in `evidence/gpu-resident/alpha/`; mean abs diff 0.0, max 0.0).
   With `self_shadow_strength=0` in both AO states, **AO-only alpha** mean is
   1.0 → 0.7263 (−27.4%, CPU==GPU), and **rendered mean luma** drops −14.82%
   CPU / −14.83% GPU over 4,337/4,335 px. The **−47.1%/−47.1% rendered-luma**
   figure is AO+self-shadow combined vs flat alpha (canonical default vs
   `canonical-ao0`: 39.58→74.83 / 39.54→74.80, 4,337/4,335 px); self-shadow
   alone is −37.9% both paths. Default-pigment CPU↔GPU parity: canonical 1 px
   differs at all (max 2), canonical-ao1/ao0/ss0 2–4 px (max 1), all 0 px >3.
   `--debug-exposure` (diagnostic material drawing `color.a` as grey) was used
   as proof.
4. **Large-groom GPU-resident transfer** — `FiberSurfaceInput::split_chunks(96 MiB)`
   splits a groom into self-contained local frame/offset/exposure/output chunks;
   each chunk gets its own `ComputeJob` + `FiberSurfaceTransfer` writing to
   `vertex_base + local_vertex` in the shared draw geometry. Canonical
   (2 chunks), bob-with-bangs (502 guides, 2 chunks) and high-ponytail
   (505 guides, 2 chunks) now run full density; `bob-with-bangs`/`high-ponytail`
   previously failed with `InvalidBuffer`.
5. **Evidence refresh + trim** — 10 old-vs-new configs incl. new styles, saved
   subset trimmed so total hair evidence stays ≤ ~60 MB (`--save-all` restores
   every pass); new lighting / self-shadow A/B sections; prelit-hosts recaptured
   with `self_shadow_strength=0` pinned (isolates the prelit material response);
   gpu-resident recaptured for AO/self-shadow/gradient/chunked large grooms.

## Model and formulas

### Composed fibre BSDF

Longitudinal R/TT/TRT Gaussians at `theta_h = 2a, -a, -3a` (`a = -0.052`,
`beta = 0.105` defaults), azimuthal d'Eon/Marschner N distributions
(`beta_n = 0.20`), Schlick Fresnel `F0 = 0.0456`, melanin absorption with
cuticle path `0.012 mm` / TRT `0.26 mm`, elliptical glint (aspect 0.84), Zinke
dual scattering (`a_f = 0.82`, density 0.75, depth 6.0), Kajiya diffuse,
per-fibre variation and soft shoulder (`0.42/0.38`, clamp 0.98). Material
mapping from `HairSurfaceMaterial` is unchanged from rounds 29–30 (roughness
width/gain compensation incl. `(r/0.35)^-0.55` softening; cuticle tilt/gains/
glint/cuticle path; defaults r=0.35/c=0.5 reproduce round-28 constants).

**AO and task-191 self-shadow:** `ao = 1 − HAIR_AO_STRENGTH·(1 − clamp(a,0,1))`
from vertex `color.a`; `ao` multiplies direct + diffuse + ambient + multiple +
rim and sets `dual_depth = HAIR_DUAL_DEPTH·(1.2 − 0.5·ao)`. The exposure
producer (`hair_colour.rs::hair_fibre_exposure`, shared by CPU append and
`gpu_surface_exposure()`) combines root/back/low/inner AO, deterministic
per-fibre jitter and directional key-light self-shadow (analytic key-light
occlusion: root facing, under-layer and clump shadow side, outer flyaways
exempt, oriented to the key direction `(-0.4, 0.7, 0.6)` — not a light-space
grid), scaled by
`self_shadow_strength` (default 1.0; 0 = round-30 AO bit-exactly; `ao_strength`
= 0 = flat 1.0). Details in `docs/hair.md`.

**Task-192 lighting constants (defaults):**

| constant | default | meaning |
|---|---|---|
| `HAIR_RIM_GAIN` | 1.0 | scales the whole rim/back-light term; 0 disables it |
| `HAIR_RIM_DIR` | (0.3495, 0.5493, -0.7590) | unit direction from fragment toward the rim light (behind character, above-right) |
| `HAIR_RIM_RADIANCE` | (0.80, 0.88, 1.02) | cool back-light radiance scale |
| `HAIR_RIM_GLOW` | 0.55 | broad forward-scattered translucent glow strength |
| `HAIR_RIM_POWER` | 2.0 | back-light angular exponent (dot(l,v)) |
| `HAIR_SKY_HORIZON` | (0.12, 0.125, 0.15) | sky fill at n.y = -1 |
| `HAIR_SKY_ZENITH` | (0.40, 0.50, 0.68) | sky fill at n.y = +1 (legacy was 0.46,0.52,0.62) |
| `HAIR_SKY_GRADIENT` | 1.5 | exponent of `0.5+0.5·n.y` (1.0 = legacy linear; >1 darkens mid-sky, endpoints unchanged) |
| `HAIR_SKY_GAIN` | 0.80 | scales ambient + multiple-scattering sky fill |

Rim term (mirrored in `hair_rim_radiance` in WGSL and `rim_radiance` in Rust):
same longitudinal lobes / azimuthal N / Fresnel / pigment absorption as the
key light (no glint), reflection weighted ×0.30 and TT/TRT at full gains:
`direct = HAIR_RIM_RADIANCE·cosθi·(0.30·R·HAIR_R_GAIN + TT·HAIR_TT_GAIN +
TRT·HAIR_TRT_GAIN)`, plus a broad forward glow
`(tint·0.85+0.02)·HAIR_RIM_RADIANCE·HAIR_RIM_GLOW·back·veil·(0.35+0.65·cosθi·cosθo)`
with `back = pow(clamp(0.5 − 0.5·dot(l,v),0,1), HAIR_RIM_POWER)` (1 when the
light is opposite the view) and `veil = 0.35+0.65·pow(0.5+0.5·dot(t,l),1.5)`.
Total `(key direct + diffuse + ambient + multiple + HAIR_RIM_GAIN·rim)·ao`.

Sky fill: `sky_t0 = clamp(0.5+0.5·n.y,0,1)`, `sky_t = pow(sky_t0, HAIR_SKY_GRADIENT)`
(exact linear at gradient 1.0), `sky = mix(HAIR_SKY_HORIZON, HAIR_SKY_ZENITH, sky_t)·HAIR_SKY_GAIN`.

Calibration/ordering (unit-tested in
`rim_backlight_and_sky_gradient_are_calibrated_and_bounded`): 512-direction
view-sphere sweep at default tangent/colour/exposure 1 gives round-30
key+legacy-sky mean 0.0641 / peak 0.2435 → new default mean 0.0758 / peak
0.2584 (+18.2% mean, far below the 0.94/0.98 shoulder bound); backlit view rim
on/off 0.0669/0.0369 (+81%), front toward-rim 0.0265/0.0259 (+2.3%); AO
darkens the rim (`ao=0.35` < 0.75× exposed backlit luma); `ao_strength=0`
exactly ignores exposure; sky-only zenith > mid > side > down; gradient 1.5 vs
1.0 darkens mid-sky but not the endpoints; `sky_gain`/horizon/zenith=0 yields
zero; defaults stay finite, ≥0 and ≤0.98; deterministic; `rim_gain=0` /
`sky_gradient=1` inject `0.000000` / `1.000000` constants.

### Prelit host material

`female_material.wgsl` prelit branch unchanged from round 30: opaque AO
(`mix(0.35,1,clamp(a,0,1))`, `HAIR_AO_STRENGTH`-scaled) + cheap normal-based
analytic anisotropic sheen/gloss and cuticle warm/cool tint/key tilt; default
material early-returns the old expression; clamp 0.94. Still not the full BSDF
(no R/TRT lobes, dual scattering, glint, cuticle absorption) and it does not
use the task-192 rim/sky constants. With task-191 default
`self_shadow_strength=1` the prelit AO now also receives directional
self-shadow via vertex `color.a`. `evidence/prelit-hosts/` recaptures the
material A/B with `self_shadow_strength=0` pinned to isolate the prelit
response (see that README; round-30 identity capture retained as material-path
evidence — the new default groom geometry/exposure differs because task-191
changed the groom, not the prelit expression).

### GPU-resident contract (task-187/task-192)

- `FiberSurfaceFrame` `w` carries per-node guide base linear colour × wrap
  darkening; `offsets.w` is the per-follower multiplier; optional per-follower
  exposure stream at header word 8 = `color.a`.
- **Exposure is dynamic**: `gpu_surface_exposure()` produces the current-pose
  values (roots/pose + task-191 self-shadow); hosts call
  `FiberSurfaceInput::replace_exposure()` each tick at
  `exposure_byte_offset()` alongside `replace_frames()` and `replace_transform()`.
  `FiberSurfaceInput` also exposes `frame_count()`, `followers()`,
  `exposure_len()`, `exposure_value(i)`.
- **Chunking**: `split_chunks(max_bytes)` returns contiguous self-contained
  chunks (local frames / offsets / exposure / output; fresh identity transform);
  host creates one job + transfer per chunk, `vertex_base = base +
  Σ previous chunk vertex_count`, writes each chunk's frames, exposure slice and
  pose each tick. `FIBER_SURFACE_CHUNK_BYTES = 96 MiB` (below Metal's 128 MiB
  storage-binding limit). Same chunking for the interactive `FemaleScene`
  tangent-resident path (`ResidentHairChunk`), with `hair_exposure` published
  by `full_model_worker::Frame` next to `hair_frames`.
- Non-default colour presets reduce per-fibre hue/clump variation to
  guide-level colour on GPU (CPU append exact) — the dominant remaining
  CPU↔GPU pixel difference.

## Tests and gates

- `hair_bsdf_tests.rs` — **14** tests: round-29/30 BSDF coverage (mapping/
  composer, control sweep, energy ratios incl. roughness energy, recompile key,
  GPU parity: default 162 outputs worst `7.12e-4`; composed default /
  r0.85-c0.90 / r0.10-c0.10-ao0 72 outputs each worst `2.59e-4`, `2.58e-4`,
  `2.06e-3`), prelit composer invariants, and new
  `rim_backlight_and_sky_gradient_are_calibrated_and_bounded` (rim ordering/
  backlit bias, AO/self-shadow consumption, sky gradient, determinism,
  bounds/shoulder, constants injection incl. `HAIR_RIM_GAIN`/`HAIR_RIM_DIR`/
  `HAIR_SKY_*`; default composer still byte-identical to
  `FEMALE_HAIR_MATERIAL_SHADER`).
- `voxy_render/tests/hair_bsdf_shader.rs` — naga parse/validate: BSDF (29
  injectable constants) + both composed materials + prelit template (19
  constants) + patched prelit; defaults assertions incl. rim/sky constants.
- `voxy_render/src/fiber_surface.rs` unit tests: existing admission/frame/
  exposure tests + `exposure_refresh_and_chunk_split_preserve_local_streams`
  (replace_exposure atomicity/validation, legacy path rejection, chunking sizes
  and local streams).
- **End-to-end exposure-refresh regression** (`voxy_render` lib test
  `resident_exposure_refresh_changes_draw_vertex_alpha`,
  `fiber_surface_draw_tests.rs`; log `evidence/tests/fiber-exposure-refresh-test.log`):
  scatters through the real job+transfer into `deformation_vertices`, shows a
  frames-only refresh leaves stale alpha, then `replace_exposure` + job-buffer
  write changes the draw alpha for every follower corner while all other
  vertex words stay identical. Plus committed `--debug-exposure` alpha
  artifacts (`evidence/gpu-resident/alpha/`) with CPU==GPU alpha after refresh.
- GPU groom parity (`resident_groom_draw_matches_cpu_on_two_poses`, AO +
  self-shadow ON): `0/255 (0 channels, 0 px)` at tick31 settled; `6/255 (72 px localized; within documented bound)`
  tick1 initial.
- Gates (`evidence/tests/`): `- **hair_bsdf unit (evidence-era code)**: 14 passed, 0 failed (`hair-bsdf-tests.log`; worst WGSL-vs-CPU rel. err default 7.12e-4; composed 2.59e-4 / 2.58e-4 / 2.06e-3; lighting sweep round-30 mean 0.0641/peak 0.2435 → new 0.0758/0.2584, backlit 0.0669/0.0369). On the current tree after the concurrent post-freeze edits: 15 passed / naga 1 passed (04:41; evidence predates those edits).
- **naga**: `hair_bsdf_shader` 1 passed (`hair-bsdf-naga.log`; 29 BSDF constants + prelit 19).
- **fiber_surface unit**: 6 passed evidence-era (`fiber-surface-tests.log`); now 7 passed including the new `resident_exposure_refresh_changes_draw_vertex_alpha` (`fiber-exposure-refresh-test.log`, 0.47s, EXIT 0): real job+transfer scatter, frames-only refresh leaves stale alpha, `replace_exposure` changes draw vertex alpha for every follower corner, other vertex words identical.
- **GPU groom parity**: passed (`groom-gpu-parity.log`: tick31 0/255 0 px, tick1 2/255 59 ch/35 px; direct-binary recheck tick1 5/255 108 ch/55 px; generator run 6/255 72 px — initial-pose jitter within the documented bound; AO + task-191 self-shadow ON).
- **Full lib (evidence-era)**: `voxy_render` 280 passed / 171 ignored; `voxy_demos` 419 passed / 76 ignored (`lib-tests.log`).
- **Examples**: hair_constructor, hair_render, female_render, hair_gallery, bodycam, hair_bsdf_evidence build clean (`examples-build.log`, 1m16s; evidence-era).
- **Clippy (evidence-era)**: `cargo clippy -p voxy_render --all-targets -- -D warnings` EXIT 0 (`clippy-voxy-render.log`); `voxy_demos`/`voxy_app` clippy was blocked by external `voxy_gameplay` WIP errors (not hair; `clippy-hair-scope.log`). A bool-assert lint in the new fiber_surface test was fixed.
- **Boundary** passed (11 owners, 47 packages); **rustfmt** 0 diffs and **git diff --check** exit 0 were verified at 04:22 on the evidence-era tree — after the concurrent post-freeze edits these are not claimed for the current tree.
- **Depgraph**: 4 passed / 1 failed — the known vendored-wgpu environment test fails in this environment (outside hair).
- **Current-tree caveat**: a concurrent hair session changed `hair_bsdf.{wgsl,rs}`, `female_hair_material.wgsl`, `hair_generator.rs`, presets and tests after the evidence freeze; current-tree hair tests (15 + naga 1) pass, but the evidence in this directory predates those semantic edits (`post_evidence_source_changes`; `evidence_matches_current_tree=false`).`.

## Evidence protocol (round 32)

- Metal offscreen, Apple M4 Max, `Rgba8UnormSrgb`, MSAA 4, 1920x1080; full
  character groom; body `female_eyes::MATERIAL_SHADER` + complexion atlas;
  clear `(0.08, 0.10, 0.14)`.
- **10 old-vs-new configs**: canonical, `bob-with-curtain-bangs`, `soft-waves`,
  `braid`, `braided-crown`, `chignon`, `bubble-ponytail`, `loose-tendrils`,
  `wolf-cut`, `brown-to-blonde-ombre`; 3 views (front/side/back); each view
  renders body-only, legacy base, new base, legacy tangent, new tangent.
- **6 material A/B** configs on canonical geometry (roughness 0.12/0.80,
  cuticle 0.10/0.90 front+side, AO 1/0 front).
- **4 lighting A/B** configs on canonical default geometry: `rim` off→on
  (front/side/back/**closeup**, both states saved), `sky` legacy→gradient
  (front; both states saved).
- **8 self-shadow A/B** configs: canonical, soft-waves, braid, wolf-cut ×
  `self_shadow_strength` 0/1 (front/side/back metrics; front states saved).
- **6 prelit A/B frames** (combined mesh, composed prelit shader, front) and
  `evidence/prelit-hosts/` (`female_render` default/`--film`/`--face`, 6 states,
  `self_shadow_strength=0`).
- **GPU-resident** (`evidence/gpu-resident/`): CPU vs GPU-resident snapshots
  for canonical, canonical-ao1/ao0 (self_shadow=0), canonical-ss0, braid,
  loose-tendrils, wolf-cut, bubble-ponytail, ombre, salt-and-pepper,
  bob-with-bangs, high-ponytail (chunked; 576x768), AO/self-shadow/gradient
  sensitivity + chunk layout.
- **Trimmed saved images**: old+new base front for every old-vs-new config;
  side/back new-base for canonical only; no tangent PNGs
  (all tangent metrics computed); material A/B front states; lighting rim all
  4 views + sky front; self-shadow front states; prelit 6. `--save-all` writes
  every pass (96+ PNGs); `closeup` view = head/hair three-quarter close-up.
- Metrics as before (visible-hair mask vs body-only; Rec.709 sRGB luma, PSNR,
  mean abs diff, changed >8/255, clipped ≥250/255). Legacy derivative
  baseline nondeterminism remains (old-state A/B PSNR 88–130+ dB or
  `identical`; new BSDF deterministic).

## Old-vs-new results (round 32, base variant; front/side/back)

| config | new/old mean luma | new mean | old mean | old→new peak | PSNR dB | changed |
|---|---|---|---|---|---|---|
| canonical | 0.96x / 0.97x / 0.99x | 0.209 / 0.194 / 0.166 | 0.218 / 0.200 / 0.167 | 0.61→0.61 / 0.64→0.65 / 0.61→0.60 | 34.1 / 33.4 / 30.2 | 84% / 85% / 92% |
| bob-with-curtain-bangs | 1.05x / 1.21x / 1.03x | 0.268 / 0.281 / 0.201 | 0.256 / 0.233 / 0.196 | 0.88→0.89 / 0.62→0.69 / 0.56→0.75 | 32.6 / 25.3 / 27.1 | 75% / 88% / 87% |
| soft-waves | 1.15x / 1.21x / 1.32x | 0.320 / 0.280 / 0.254 | 0.279 / 0.231 / 0.193 | 0.63→0.67 / 0.63→0.67 / 0.56→0.66 | 31.2 / 28.6 / 26.5 | 79% / 87% / 93% |
| braid | 0.99x / 1.06x / 1.72x | 0.216 / 0.221 / 0.339 | 0.219 / 0.208 / 0.197 | 0.62→0.66 / 0.60→0.62 / 0.53→0.70 | 39.2 / 34.0 / 24.3 | 73% / 74% / 94% |
| braided-crown | 1.11x / 1.19x / 1.33x | 0.262 / 0.271 / 0.252 | 0.236 / 0.228 / 0.190 | 0.71→0.70 / 0.62→0.68 / 0.48→0.71 | 30.5 / 27.9 / 27.6 | 78% / 86% / 84% |
| chignon | 0.97x / 1.06x / 1.57x | 0.235 / 0.254 / 0.339 | 0.241 / 0.241 / 0.216 | 0.63→0.63 / 0.61→0.68 / 0.48→0.73 | 34.5 / 30.8 / 22.2 | 72% / 72% / 87% |
| bubble-ponytail | 0.99x / 1.02x / 1.16x | 0.235 / 0.236 / 0.233 | 0.238 / 0.232 / 0.201 | 0.63→0.67 / 0.62→0.63 / 0.49→0.69 | 37.9 / 34.3 / 30.6 | 76% / 77% / 75% |
| loose-tendrils | 0.99x / 1.04x / 1.43x | 0.270 / 0.247 / 0.307 | 0.274 / 0.238 / 0.214 | 0.78→0.75 / 0.64→0.64 / 0.56→0.74 | 29.3 / 27.7 / 25.4 | 78% / 82% / 82% |
| wolf-cut | 1.17x / 1.18x / 1.32x | 0.341 / 0.322 / 0.313 | 0.292 / 0.272 / 0.237 | 0.67→0.68 / 0.63→0.70 / 0.56→0.72 | 31.0 / 27.2 / 25.3 | 81% / 85% / 92% |
| brown-to-blonde-ombre | 0.93x / 1.01x / 0.91x | 0.318 / 0.277 / 0.248 | 0.343 / 0.274 / 0.272 | 0.74→0.77 / 0.63→0.82 / 0.60→0.78 | 29.3 / 28.8 / 28.7 | 85% / 87% / 94% |

Ranges over all base passes: new/old `0.91–1.72x`, PSNR `22.2–39.2 dB`, peak `0.60–0.89`; tangent passes: `0.92–1.67x`, `21.8–40.6 dB`, peak `0.61–0.89`. **Zero clipped pixels in every old and new pass** (base and tangent). Old-vs-new changed fraction spans 72–94% of visible hair; braid back = 1.72x (new mean 0.339), loose-tendrils back = 1.43x, wolf-cut front/back = 1.17/1.32x, bubble-ponytail back = 1.16x, chignon back = 1.57x, canonical = 0.96/0.97/0.99x (PSNR 34.1/33.4/30.2 dB).

## Material-control A/B (composed BSDF)

| pair | view | old state | new low | new high | Δ mean luma | new PSNR | mean abs diff | changed | low vs old PSNR | high vs old PSNR |
|---|---|---|---|---|---|---|---|---|---|---|
| roughness | front | identical | 0.178 | 0.212 | +0.034 (+19.0%) | 34.92 | 0.0627 | 82.5% | 32.8 dB | 37.3 dB |
| roughness | side | identical | 0.157 | 0.190 | +0.033 (+21.0%) | 34.42 | 0.0608 | 83.0% | 31.7 dB | 36.4 dB |
| cuticle | front | identical | 0.194 | 0.229 | +0.035 (+17.8%) | 38.29 | 0.0366 | 50.9% | 34.4 dB | 33.8 dB |
| cuticle | side | 97.38 dB | 0.176 | 0.218 | +0.043 (+24.3%) | 36.28 | 0.0435 | 64.2% | 34.4 dB | 32.2 dB |
| ao | front | identical | 0.209 | 0.268 | +0.059 (+28.4%) | 35.67 | 0.0583 | 88.7% | 34.1 dB | 32.8 dB |

- Roughness low→high raises mean luminance (broad sheen; high-r energy held
  below default by `(r/0.35)^-0.55`); cuticle low→high strengthens/warms
  highlights; AO on→off moves roots/under/back hair. Old baseline states match
  in mean (legacy shader ignores material + AO).

## Lighting A/B: back/rim light + sky gradient (task-192)

`rim` = rim light off (round-30 key-only) → on (default); `sky` = legacy
linear fill (0.10,0.11,0.13)→(0.46,0.52,0.62), gain 1.0 → calibrated gradient
(0.12,0.125,0.15)→(0.40,0.50,0.68), exponent 1.5, gain 0.80; default rim on in
both sky states.

| pair | view | states | old state | low mean | high mean | Δ mean luma | new PSNR | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|
| rim | front | off → on | identical | 0.176 | 0.209 | +0.032 (+18.4%) | 40.34 | 0.0317 | 31.9% |
| rim | side | off → on | identical | 0.175 | 0.194 | +0.019 (+10.8%) | 43.89 | 0.0186 | 22.0% |
| rim | back | off → on | identical | 0.152 | 0.166 | +0.013 (+8.8%) | 41.34 | 0.0142 | 19.1% |
| rim | closeup | off → on | identical | 0.174 | 0.212 | +0.038 (+21.6%) | 36.72 | 0.0358 | 38.9% |
| sky | front | legacy → gradient | identical | 0.215 | 0.209 | -0.006 (-2.8%) | 55.62 | 0.0060 | 0.0% |
| sky | closeup | legacy → gradient | identical | 0.218 | 0.212 | -0.006 (-2.7%) | 53.88 | 0.0059 | 0.0% |

Rim on-vs-off: rim front `0.176→0.209` (+18.4%, PSNR 40.3, changed 32%); rim side `0.175→0.194` (+10.8%, PSNR 43.9, changed 22%); rim back `0.152→0.166` (+8.8%, PSNR 41.3, changed 19%); rim closeup `0.174→0.212` (+21.6%, PSNR 36.7, changed 39%); sky front `0.215→0.209` (-2.8%, PSNR 55.6); sky closeup `0.218→0.212` (-2.7%, PSNR 53.9). Rim increases backlit strands strongly while the front view gains least; `sky` gradient vs legacy fill changes the fill while keeping the rim on. Clipping is state-independent: hair-mask pixels >=250 are canonical front 4 px (max 255; identical for rim off/on and sky legacy/gradient), side/back/closeup 0 — the rim and sky gradient add no hair clipping (the 4 front pixels are pre-existing task-191 groom/highlight clipping, present with rim off and legacy sky); whole-frame clipped counts (46 total over all 12 frames: front 9, closeup 2, side 1 per state) include body/face highlights, unchanged by the hair lighting. The CPU view-sphere calibration (unit test) reports round-30 mean 0.0641/peak 0.2435 → new default mean 0.0758/peak 0.2584 (+18.2%, peak below shoulder), backlit rim on/off 0.0669/0.0369 (+81%), front toward-rim 0.0265/0.0259 (+2.3%).

## Directional self-shadow A/B (task-191)

Same groom, `self_shadow_strength` 0 (round-30 AO) → 1 (default), new lighting
on both states; the BSDF consumes the resulting exposure via `color.a`.

| pair | view | states | old state | off mean | on mean | Δ mean luma | new PSNR | mean abs diff | changed |
|---|---|---|---|---|---|---|---|---|---|
| self-shadow-canonical | front | off → on | identical | 0.250 | 0.209 | -0.041 (-16.4%) | 38.77 | 0.0405 | 66.8% |
| self-shadow-canonical | side | off → on | 106.53 dB | 0.244 | 0.194 | -0.050 (-20.5%) | 36.75 | 0.0491 | 84.0% |
| self-shadow-canonical | back | off → on | 106.53 dB | 0.213 | 0.166 | -0.047 (-22.2%) | 32.93 | 0.0467 | 83.0% |
| self-shadow-soft-waves | front | off → on | 87.89 dB | 0.339 | 0.314 | -0.025 (-7.4%) | 39.19 | 0.0250 | 38.9% |
| self-shadow-soft-waves | side | off → on | identical | 0.311 | 0.270 | -0.042 (-13.4%) | 34.00 | 0.0407 | 60.0% |
| self-shadow-soft-waves | back | off → on | 93.28 dB | 0.285 | 0.245 | -0.040 (-14.1%) | 32.61 | 0.0396 | 60.2% |
| self-shadow-brown-to-blonde-ombre | front | off → on | identical | 0.329 | 0.315 | -0.013 (-4.0%) | 41.93 | 0.0131 | 12.6% |
| self-shadow-brown-to-blonde-ombre | side | off → on | identical | 0.298 | 0.271 | -0.026 (-8.9%) | 36.42 | 0.0261 | 37.8% |
| self-shadow-brown-to-blonde-ombre | back | off → on | 110.05 dB | 0.275 | 0.242 | -0.033 (-12.0%) | 33.94 | 0.0325 | 54.7% |
| self-shadow-braid | front | off → on | identical | 0.234 | 0.216 | -0.018 (-7.8%) | 45.52 | 0.0180 | 24.9% |
| self-shadow-braid | side | off → on | 116.07 dB | 0.242 | 0.221 | -0.021 (-8.6%) | 40.53 | 0.0204 | 30.9% |
| self-shadow-braid | back | off → on | 101.92 dB | 0.375 | 0.339 | -0.036 (-9.6%) | 34.44 | 0.0348 | 44.9% |
| self-shadow-wolf-cut | front | off → on | identical | 0.360 | 0.337 | -0.023 (-6.3%) | 38.17 | 0.0222 | 32.6% |
| self-shadow-wolf-cut | side | off → on | 79.50 dB | 0.351 | 0.316 | -0.035 (-10.1%) | 33.48 | 0.0345 | 49.1% |
| self-shadow-wolf-cut | back | off → on | 113.06 dB | 0.343 | 0.307 | -0.036 (-10.6%) | 31.71 | 0.0355 | 45.6% |

Self-shadow on (default 1) vs off (0) darkens the groom: canonical front `0.250→0.209` (-16.4%, PSNR 38.8, max diff 56/255, changed 67%); soft-waves front `0.339→0.314` (-7.4%, PSNR 39.2, max diff 49/255, changed 39%); braid front `0.234→0.216` (-7.8%, PSNR 45.5, max diff 44/255, changed 25%); wolf-cut front `0.360→0.337` (-6.3%, PSNR 38.2, max diff 54/255, changed 33%). Hair-mask clipping (>=250) is identical on and off (canonical front 4 px max 255; soft-waves 5 px; braid/wolf-cut/ombre 0) — the self-shadow adds no clipping; whole-frame clipped pixels are body highlights (unchanged off/on). Side/back metrics are in `metrics.json`; on-vs-off affects roots/under-layers/clumps behind the key light, with flyaways exempt (producer detail in `docs/hair.md`); AO strength 0 stays flat 1.0 and `self_shadow_strength=0` reproduces round-30 AO bit-exactly (generator tests).

## Prelit host material A/B

### In `hair_bsdf_evidence` (combined mesh, composed prelit shader, front)

| pair | states | mean luma A | mean luma B | Δ luma | PSNR dB | mean abs diff | changed | max diff | clipped A / B |
|---|---|---|---|---|---|---|---|---|---|
| prelit-roughness | low → high | 0.157 | 0.190 | +0.034 (+21.5%) | 39.24 | 0.0388 | 65.7% | 41 | 0.0% / 0.0% |
| prelit-cuticle | low → high | 0.163 | 0.180 | +0.018 (+10.8%) | 42.42 | 0.0223 | 27.2% | 37 | 0.0% / 0.0% |
| prelit-ao | on → off | 0.154 | 0.180 | +0.026 (+17.0%) | 43.08 | 0.0253 | 51.7% | 24 | 0.0% / 0.0% |

### `female_render` host paths (`evidence/prelit-hosts/`)

Recaptured on the frozen 46-preset tree with `self_shadow_strength=0` pinned in
the A/B presets (isolates the prelit material response; the default
`self_shadow_strength=1` AO is evidenced above and in gpu-resident).

| state | mean luma | Δ vs default | changed >3 | changed >8 | max diff | max channel | clipped | R/B |
|---|---|---|---|---|---|---|---|---|
| default | 58.62 | +0.0% | 0 | 0 | 0 | 125 | 0 | 5.42 |
| r12 | 61.46 | +4.9% | 850 | 663 | 110 | 163 | 0 | 4.43 |
| r80 | 70.37 | +20.1% | 2557 | 2248 | 68 | 142 | 0 | 2.88 |
| c10 | 62.67 | +6.9% | 2478 | 1206 | 83 | 144 | 0 | 3.64 |
| c90 | 70.02 | +19.4% | 2434 | 1539 | 92 | 160 | 0 | 3.34 |
| ao0 | 61.76 | +5.4% | 2573 | 439 | 30 | 127 | 0 | 5.29 |

Default path mask 4061 px: r12 +4.9% (850 >3, 663 >8, max 110, 0 clip), r80 +20.1% (2557 >3, 2248 >8, max 68, 0 clip), c10 +6.9% (2478 >3, 1206 >8, max 83, 0 clip), c90 +19.4% (2434 >3, 1539 >8, max 92, 0 clip), ao0 +5.4% (2573 >3, 439 >8, max 30, 0 clip); max channel 163, 0 clipped. `--film` mask 4062: r12 +4.7% (820 >3, 650 >8, max 112, 0 clip), r80 +20.1% (2577 >3, 2257 >8, max 69, 0 clip), c10 +6.7% (2481 >3, 1204 >8, max 82, 0 clip), c90 +19.4% (2443 >3, 1552 >8, max 90, 0 clip), ao0 +5.4% (2573 >3, 439 >8, max 30, 0 clip); max channel 165, 0 clipped. `--face` mask 73446: r12 +3.8% (6350 >3, 5233 >8, max 116, 0 clip), r80 +15.3% (44892 >3, 38071 >8, max 69, 0 clip), c10 +4.0% (39037 >3, 10829 >8, max 86, 0 clip), c90 +11.8% (44174 >3, 21892 >8, max 92, 0 clip), ao0 +5.0% (45898 >3, 6525 >8, max 33, 0 clip); max channel 172, 0 clipped. Pair deltas default path: roughness +18.6% (3126 px, max 44), cuticle +11.3% (4214 px, max 39), ao +5.3% (4209 px, max 30). Identity: see prelit-hosts README (round-30 material identity 226fcf36…; round-32 geometry/exposure changed by task-191).

## GPU-resident host-path evidence (`evidence/gpu-resident/`)

Full round-32 table and chunk layout in `evidence/gpu-resident/README.md`
(`metrics.json`, `alpha/` debug-exposure artifacts, provenance 90 outputs incl. logs).

- **CPU ↔ GPU-resident parity after the exposure fix** (whole frame, 576x768): canonical: 0 >3 / 0 >8 / max 2; canonical-ao1: 0 >3 / 0 >8 / max 1; canonical-ao0: 0 >3 / 0 >8 / max 1; canonical-ss0: 0 >3 / 0 >8 / max 1; high-ponytail (chunked, 505 guides): 0 >3 / 0 >8 / max 1; bob-with-bangs (chunked, 502 guides): 2415 >3 / 799 >8 / max 63; braid: 709 >3 / 118 >8 / max 35; loose-tendrils: 4114 >3 / 1515 >8 / max 56; wolf-cut: 4008 >3 / 1552 >8 / max 43; bubble-ponytail: 901 >3 / 279 >8 / max 43; ombre: 14592 >3 / 8355 >8 / max 85; salt-and-pepper: 4782 >3 / 1458 >8 / max 36.
- **Exposure refresh proof:** before the fix CPU vs GPU alpha differed on 1,015 of 62,513 px (max 0.515); after the fix alpha is identical on all hair pixels (debug-exposure artifacts `alpha/canonical-ao{1,0}-{cpu,gpu}.png`; mean/max abs diff 0.0). **AO-only** (`self_shadow=0`, `canonical-ao1` vs `canonical-ao0`): alpha mean 1.0 → 0.7263 (−27.4%, CPU==GPU), rendered mean luma −14.82% CPU / −14.83% GPU (4337/4335 px, max diff 68). **AO+self-shadow combined** vs flat alpha (`canonical` default vs `canonical-ao0`): rendered mean luma −47.1% CPU / −47.1% GPU (39.58→74.83 / 39.54→74.80; 4337/4335 px, max diff 96) — this is the '~47%' figure, not the AO-only alpha reduction. **Self-shadow-only** (`canonical` vs `canonical-ss0`, ao=1): −37.9% CPU / −37.9% GPU (4338/4340 px).
- **Chunk layout:** canonical 2 chunks 100661316, 25248500 B (verts 2363760); canonical-ao1 2 chunks 100661316, 25248500 B (verts 2363760); canonical-ao0 2 chunks 100661316, 25248500 B (verts 2363760); canonical-ss0 2 chunks 100661316, 25248500 B (verts 2363760); braid 2 chunks 100661316, 20416148 B (verts 2273040); loose-tendrils 2 chunks 100661316, 18268436 B (verts 2232720); wolf-cut 2 chunks 100661316, 23906180 B (verts 2338560); bubble-ponytail 1 chunks 99600244 B (verts 1869840); ombre 2 chunks 100661316, 27933140 B (verts 2414160); salt-and-pepper 2 chunks 100661316, 19610756 B (verts 2257920); bob-with-bangs 2 chunks 100661316, 34107812 B (verts 2530080); high-ponytail 2 chunks 100661316, 34913204 B (verts 2545200). Both former `InvalidBuffer` grooms (bob-with-bangs 502, high-ponytail 505 guides) run full density with 2 chunks under the 96 MiB budget.
- **Gradient/colour:** ombre CPU 18726 px +28.9% vs GPU 18721 +28.0% (R/B 1.60 vs 1.60); salt-and-pepper +11.3% vs +11.6%, R/B match. AO-off parity is now measured on default pigment (`canonical-ao0`: 0 px >3, max 1); remaining CPU↔GPU differences are non-default-pigment guide-level hue/clump reduction (not AO): braid 709 >3/118 >8/max 35, loose-tendrils 4,114/1,515/56, wolf-cut 4,008/1,552/43, bubble-ponytail 1,111/311/44, ombre 14,592/8,355/85, salt-and-pepper 4,782/1,458/36; bob-with-bangs 2,415/799/63; canonical 0/0/max 2, high-ponytail 0/0/max 1 (chunked, exact modulo 1/255).

## Rerun history (round 30 → round 32)

- Round-30 evidence: 13 configs, 58 PNGs, 50.2 MiB, prelit/GUP-resident from
  the 38-preset tree. Round 32: frozen 46-preset task-191 tree, 10 old-vs-new
  configs + lighting/self-shadow A/B; trimmed saved subset keeps total hair
  evidence `59.2 MiB (62.1 MB; rendering 50.1 + prelit-hosts 3.4 + gpu-resident 3.5 + host-paths 2.1 + tests 0.14)` (rendering `50.13 MiB`, 62 PNGs).
- Canonical new-baseline values shift with task-191 AO/self-shadow and new
  lighting; old legacy baseline remains nondeterministic at a few edge pixels.
- GPU-resident AO magnitude residual from round 30 is **fixed** (stale
  exposure) and the ≥500-guide `InvalidBuffer` is **fixed** (chunking); both
  round-30 residuals are retired (`docs/hair.md` updated).
- prelit-hosts recaptured (round-32 geometry with `self_shadow_strength=0`
  A/B); its README notes the changed identity scope.
- Constructor task-193 minimally tuned `assets/characters/hair-presets/bubble-ponytail.json`
  after its 120-tick relaxed-motion admission (length 0.52→0.46, density
  0.86→0.78, volume_lift 0.14→0.10, tie_hold 0.92→0.95, tie_tightness
  0.86→0.90, flyaways 0.10→0.08, clump_strength 0.42→0.38; sha256
  `7fecb7a4…`). Its rendering config (old/new front PNGs, metrics rows, report
  section) and its gpu-resident capture were recaptured on the tuned preset and
  merged (no other config rerun); provenance inputs/outputs refreshed
  accordingly (selfcheck 0 mismatches).

## Limits and residuals

- No measured hair BCSDF/HHBRDF calibration; the BSDF mapping, rim light and
  sky gradient are stylised for the fixed key light / close-up LDR evidence
  scene. The rim light is a second, transmission-weighted Marschner evaluation
  plus a broad forward glow (no glint, no shadow map); it is not a calibrated
  second light. Default calibration: view-sphere mean +18.2%, backlit +81%,
  front +2.3%, peak 0.2584 (< 0.94/0.98 shoulder). Rim/sky add no hair
  clipping: hair-mask ≥250 counts are identical for rim off/on and sky
  legacy/gradient (canonical front 4 px, max 255; side/back/closeup 0;
  pre-existing task-191 groom/highlight pixels); whole-frame clipped pixels
  are body highlights. Old-vs-new base/tangent passes have 0 clipped pixels.
- **Prelit hosts remain an approximation**: opaque AO + analytic rough/cuticle
  sheen + tint; no rim/sky, R/TRT, dual scattering, glint or cuticle absorption.
  `hair_constructor`/default `female_render`/`--film` show roughness/cuticle/AO
  and task-191 self-shadow AO; full BSDF = `hair_render --hair-preset`,
  `female_render --secondary-motion`/`--gpu-hair-render`, gallery, evidence.
- **GPU-resident per-fibre hue/clump reduction** remains for non-default colour
  presets (guide-level colour on GPU; CPU append exact): dominant remaining
  CPU↔GPU difference (loose-tendrils/wolf-cut/bubble-ponytail/braid/ombre
  numbers in gpu-resident README); canonical 0 px >3 (1 px differs at all,
  max 2), high-ponytail 0 px >3 (5 px at all, max 1; chunked), canonical-ao0
  0 px >3 (2 px at all, max 1), canonical-ao1 0 px >3 (2 px at all, max 1).
- `--debug-exposure` is a diagnostic shader override (draws `color.a` as grey)
  on the hair partition; not a shipped material. `--gpu-hair-check` full
  readback diagnostic still builds the unchunked input and is therefore usable
  for canonical-sized grooms only.
- Snapshot GPU captures are deterministic within a binary build; rebuilt
  binaries differ only by build-profile FP (≤1/255 on a few channels).
  GPU captures use the same release binary as prelit-hosts/rendering.
- Legacy baseline tangent nondeterminism remains (screen-space derivatives);
  new BSDF pixels are deterministic. Evidence trimmed subset: metrics cover
  every view/config/state; tangent PNGs only with `--save-all`.
- Subpixel hair shows guide-resolution hatching at 1080p; presets are
  procedural; long front hair can float slightly on curved geometry; baby
  hairs are short full-topology guides; wrap bands are hair-coloured coils;
  braided styles are 3-strand/crown-tie braids (per `docs/hair.md`).
- **Provenance scope:** only anatomy/HDR WIP prefixes are filtered (321
  entries). Non-hair external working-tree entries (other agents' gameplay/
  editor/audio/native_player/web/player/renderer/WIP docs) remain in
  `status_sha256` / `tracked_diff_sha256`; the count is recorded as
  `non_hair_external_entries` in each provenance JSON (current tree: 25;
  verifier32 saw 67 at its earlier snapshot before other agents' commits).
  Those hashes cover the whole dirty tree and are not hair-only — check hair
  staleness from the per-file `sources`/`outputs` hashes. 0 anatomy/HDR entries
  remain in status.
- **Honesty:** current result is stylised look-dev on a mannequin, not
  photorealistic; no photo-reference validation; AO/rim/sky/self-shadow are
  approximations. The plan is to stop calling it photoreal; historical
  section/preset names ("Photoreal ...") are kept for continuity only.
- Workspace-wide gates depend on other agents' crates.

## Provenance and staleness

`evidence/rendering/provenance.json` (`voxy.hair.rendering.provenance.v1`)
records `generated_utc`, command, adapter/resolution/MSAA, filtered git
status/diff hashes, release binary SHA-256, preset inputs (+ hash), 29 source
hashes (BSDF/ab_specs/legacy/materials/hosts/generator/female_hair/
fiber_surface{,.wgsl}/transfers/full_model_worker/hair-controls/Cargo.lock),
config metadata and the output manifest (PNGs + metrics + report).
`evidence/prelit-hosts/provenance.json` (`voxy.hair.prelit-hosts.provenance.v1`)
and `evidence/gpu-resident/provenance.json` (`voxy.hair.gpu-resident.v2`) pin
the `female_render` release binary, presets, sources and all outputs with the
same anatomy/HDR-only filtering; each records `non_hair_external_entries`
(whole-tree status/diff hashes), `filtered_scope` and a scope note.
Post-evidence workspace `cargo fmt` (04:35:22) reformatted generator/tied
sources (`hair_generator.rs` 94dcf267…, `hair_generator_tied.rs` 911c908d…);
formatting-only, semantically identical, source hashes refreshed.

- `generated_utc`: `2026-12-17T00:00:05Z`; `command`: `target/release/examples/hair_bsdf_evidence --out-dir docs/engine-status-2026-12-12/hair/evidence/rendering --width 1920 --height 1080 --views front,side,back --preset <bob-with-curtain-bangs,soft-waves,braid,braided-crown,chignon,bubble-ponytail,loose-tendrils,wolf-cut,brown-to-blonde-ombre>.json`.
- `git.head` `177ccf1e3677…`, dirty `True`; **445** kept status entries; **321** anatomy/HDR WIP entries filtered (0 anatomy/HDR remain); **25** non-hair external working-tree entries remain (gameplay/editor/audio/native_player/web/player/renderer/WIP docs — not filtered); `status_sha256` `07e22fbdb263dd3f…`; `tracked_diff_sha256` `a10a19ba1a940883…` (9,918,087 bytes) cover the whole dirty tree, not just hair. Post-evidence workspace rustfmt reformatted generator/tied sources (`hair_generator.rs` 94dcf267…, `hair_generator_tied.rs` 911c908d…; formatting-only, semantically identical; hashes refreshed).
- `binary` `target/release/examples/hair_bsdf_evidence`, 32,559,216 bytes, SHA-256 `fce6899670acb099383b6e51879551df4bc17ec55f6adcff4c569237f610a493`.
- Output manifest: 64 files, 52,564,304 bytes = 50.13 MiB; preset inputs: `bob-with-curtain-bangs.json` `25143c10a132…`, `soft-waves.json` `4cef41f80350…`, `braid.json` `4f644ea9b2f4…`, `braided-crown.json` `ec71715cc0f3…`, `chignon.json` `446eddb7903f…`, `bubble-ponytail.json` `7fecb7a46158…`, `loose-tendrils.json` `8c1f2c41bf55…`, `wolf-cut.json` `daa167be1622…`, `brown-to-blonde-ombre.json` `58ada4b226c7…`.
- Frozen sources (full SHA-256 from `provenance.json`):
  - `crates/voxy_demos/src/female_material.wgsl` `1b05bb10dadb6750261c17aada3682801c4b1090a48c0ba5d09571ca6f525849`
  - `crates/voxy_demos/src/hair_colour.rs` `142ac5faff61a267505b13537cf92e14aa1393056a35ec531d9c10726c39804d`
  - `crates/voxy_render/src/fiber_surface.wgsl` `cd22ecdbde28c72b009372c0475864606c481a0b91982337feb03836a91838d4`
  - `crates/voxy_render/src/fiber_surface_transfer.wgsl` `7b2b9ce14eeb71128c6928eec7050d166d23005653874cb34ff51868aca44be2`
  - `crates/voxy_render/src/fiber_surface_transfer_tangent.wgsl` `3f2b61b8d11814cbdb06ecea6bd15ea328f6ad9c9e6208ea787e6ba044282f92`
  - `crates/voxy_demos/src/full_model_worker.rs` `f45f19b19f703115813a029bc7d75da95dbb98649f0740fcd90974cc58827ca0`
  - `crates/voxy_app/examples/hair_bsdf_evidence/ab_specs.rs` `9534b7bc014fdba535e58b90227b7b8c606dd309c4c6abc6f47d75aada31a094`
  - `crates/voxy_demos/src/hair_bsdf.wgsl` `b469384d6283eaa80994cdcbe7709afc97b16b736a4b5eb9bf03adb8e5193ce3`
  - `crates/voxy_demos/src/hair_bsdf.rs` `23ff063a6e8b5a9b7fbebf941c5101c894a9c239a04f0f1895e93aaf7f9f1954`
  - `crates/voxy_demos/src/hair_bsdf_tests.rs` `04328ac81ad19c95f63c0e51a4a46bcc376627b4f8d74e2d7777649d702d261f`
  - `crates/voxy_demos/src/female_hair_material.wgsl` `0a7818dba7487e9ffa921c41dbb4ec71102fe1acb884ee2c33c0adeca3f4dc74`
  - `crates/voxy_demos/src/female_hair_material_tangent.wgsl` `c84f19a8f2515946755a4c8751f2af0608f127e2a15551c521a6d444c07137b5`
  - `crates/voxy_demos/src/female_hair.rs` `a0f411e66ab065839752266d1a5de004067e1dc984afe55ce36c5375ead019c8`
  - `crates/voxy_demos/src/hair_generator.rs` `94dcf2674647844ed28373e94e523826bc143eb872a68e923947df5e2521826c`
  - `crates/voxy_demos/src/hair_generator_tied.rs` `911c908d25f28ef58a246c3fc48b03a4f4565659fdab7c43f57e25dba24f2302`
  - `crates/voxy_demos/src/hair_parameters.rs` `c05d74b49e8313e0927ba312182e2f93c9eafb07fc7a790a9eca51c5930524d1`
  - `crates/voxy_demos/src/female_demo.rs` `1f8dc7bcac774211cb2efca1afa801c812d9204bbff246eaabcf2373ee93207f`
  - `crates/voxy_demos/src/female_demo/hair_controls.rs` `4959343b7759df8e6d92f7b7cff734ae92b13e70dff2e879afff2a76bc483aa5`
  - `crates/voxy_demos/src/female_demo/presentation.rs` `9d2cd318ecf6408b1c2af5a33292d734187c7356c957d5aa88c6c1ce3d9bf0f3`
  - `crates/voxy_demos/src/female_scene/gpu.rs` `0d97ce10805bf7a3984a9a4694a61f8b4d2e2fd2896ba930c8bc0a75c5d09e6d`
  - `crates/voxy_demos/src/female_scene/frame.rs` `8e8f2780e94832bb0eea10dbee9e5c7a30fde686fcee99ad1d64c7bf41085ef9`
  - `crates/voxy_demos/src/lib.rs` `f273cf52aa28f2f1b7c2c1afb6d21265a425393e4956fe7c4842bdd4f5d18aa4`
  - `crates/voxy_app/examples/hair_bsdf_evidence.rs` `32a63c689449040c`
  - `crates/voxy_app/examples/hair_bsdf_evidence/provenance.rs` `8f18432613a5a98d01dca521547aee89ead59f50dedcda58fb0e7e64c7ae688c`
  - `crates/voxy_app/examples/hair_bsdf_evidence/legacy_base.wgsl` `a9a2dcadc7fdc1c7aa6b04081165689b578ccb71f1c378c44d129c18c42bf1c6`
  - `crates/voxy_app/examples/hair_bsdf_evidence/legacy_tangent.wgsl` `a576c1517bf0263f207e0f145784b6792be09d3b49ce0f51a02e47892476afd8`
  - `crates/voxy_render/src/fiber_surface.rs` `ee25e9869ed5a9469992b9fbb2c22aef9d450f2234c1db8c61bb55f7f0634902`
  - `assets/characters/hair-controls.json` `582dbcf8789c0cb93e7618a5ae8846ab678aaffda7a027feda2d2794d59fd06a`
  - `Cargo.lock` `cd3d22d7a2d345cbda29e32c39a9a32dab137483d19e77d44a8705290cb7c620`

**Evidence-time snapshot vs current tree (important):** this evidence was
rendered before concurrent hair-session semantic edits made after the freeze
(`hair_bsdf.wgsl`/`hair_bsdf.rs` per-fibre variation hash31→continuous sinusoids
04:38; `female_hair_material.wgsl` screen-metric tangent 04:34;
`hair_generator.rs` further edit; repo presets `soft-waves`/`braid` retuned;
`hair_bsdf_tests.rs` test-only). Provenance `sources`/`inputs` hold the
**evidence-time** hashes; `post_evidence_source_changes` /
`post_evidence_input_changes` list the current-tree hashes and
`evidence_matches_current_tree` is false. **This evidence does not claim parity
with the current tree**; lead decides rerun vs revert. Purely doc/wording edits
(report strings, README, docs, hash refresh) after the captures do not change
pixels.

Post-run provenance self-check: `OK: rendering: 0 source/output/input mismatches vs evidence-time snapshot, 64/64 outputs, evidence_matches_current_tree=False (6 src + 2 input post-evidence changes documented); prelit-hosts: 0 source/output/input mismatches vs evidence-time snapshot, 29/29 outputs, evidence_matches_current_tree=False (4 src + 0 input post-evidence changes documented); gpu-resident: 0 source/output/input mismatches vs evidence-time snapshot, 90/90 outputs, evidence_matches_current_tree=False (5 src + 0 input post-evidence changes documented); anatomy/HDR filtered=321, 0 in status; non_hair_external=25 (whole-tree status/diff hashes cover them; not filtered) — evidence predates concurrent semantic edits; not a current-tree parity claim`

## Reproduce

```sh
cargo test --locked -p voxy_demos --lib hair_bsdf -- --nocapture
cargo test --locked -p voxy_render --test hair_bsdf_shader
cargo test --locked -p voxy_render --lib fiber_surface
cargo test --locked -p voxy_demos --lib resident_groom_draw_matches_cpu_on_two_poses -- --ignored --nocapture
cargo build --release --locked -p voxy_app --example hair_bsdf_evidence --example female_render
target/release/examples/hair_bsdf_evidence \
  --out-dir docs/engine-status-2026-12-12/hair/evidence/rendering \
  --width 1920 --height 1080 --views front,side,back \
  --preset assets/characters/hair-presets/bob-with-curtain-bangs.json \
  --preset assets/characters/hair-presets/soft-waves.json \
  --preset assets/characters/hair-presets/braid.json \
  --preset assets/characters/hair-presets/braided-crown.json \
  --preset assets/characters/hair-presets/chignon.json \
  --preset assets/characters/hair-presets/bubble-ponytail.json \
  --preset assets/characters/hair-presets/loose-tendrils.json \
  --preset assets/characters/hair-presets/wolf-cut.json \
  --preset assets/characters/hair-presets/brown-to-blonde-ombre.json
```

GPU-resident and prelit commands are in their READMEs (`female_render
--secondary-motion --gpu-hair-render --snapshot <png> --hair-preset <json>`;
`--debug-exposure` for the alpha diagnostic; `--save-all` for every evidence
pass).
