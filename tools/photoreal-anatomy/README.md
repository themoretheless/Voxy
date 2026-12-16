# Offline photoreal look-dev for Voxy anatomy

This directory contains the offline (Blender + Cycles) look-dev pipeline used to
retry the labia and breast renders after the in-engine prototypes were judged
unacceptable as photorealism. It is **not** the Voxy real-time renderer: it
exports the same anatomical meshes from Voxy, applies a look-dev sculpt/material
pass in Blender, path-traces them with Cycles, and applies a film-style post pass.
The resulting PNGs are reference targets, not an in-engine parity claim.

The evidence renders and a detailed honest assessment are in
[`docs/photoreal-anatomy-2026-12-16/README.md`](../../docs/photoreal-anatomy-2026-12-16/README.md).

## What was added on the Voxy side

Two existing examples gained an export-only mode (normal snapshot/window paths are
unchanged):

- `crates/voxy_app/examples/labia_tube_insertion.rs --export-json PATH [--export-time T] [--export-tube]`
- `crates/voxy_app/examples/female_render.rs --export-json PATH` (uses the active
  `--body-preset`; body + organs + pelvic patch, without hair)

The export is a plain JSON document (positions, normals, indices, material
coordinates, UV, skin/tissue metadata) so offline renderers do not need to
reimplement any Voxy shader.

## Reproduction (macOS, Blender 5.3 Alpha, Apple M4 Max)

All scripts use the work directory `/private/tmp/voxy-photoreal` by default. The
HDRI is resolved from `assets/hdr/studio_small_03_1k.hdr` (CC0, Poly Haven
"Studio Small 03"; see `assets/hdr/studio_small_03_1k.LICENSE.md`) unless
`VOXY_PHOTOREAL_HDRI` overrides it.

```sh
WORK=/private/tmp/voxy-photoreal
mkdir -p "$WORK"/{mesh,renders,hdri,scripts}
cp assets/hdr/studio_small_03_1k.hdr "$WORK/hdri/"

cargo build -p voxy_app --example labia_tube_insertion --example female_render

# 1) Export source meshes from Voxy.
target/debug/examples/female_render --chest --no-surface-diffusion \
  --body-preset assets/characters/blender-female/presets/nipple-neutral.json \
  --export-json "$WORK/mesh/female_orig_neutral.json"
target/debug/examples/female_render --chest --no-surface-diffusion \
  --body-preset assets/characters/blender-female/presets/nipple-cold.json \
  --export-json "$WORK/mesh/female_orig_cold.json"

# Optional: standalone labia tube-insertion simulation surfaces.
target/debug/examples/labia_tube_insertion --export-json "$WORK/mesh/labia_rest.json" --export-time 0.05
target/debug/examples/labia_tube_insertion --export-json "$WORK/mesh/labia_inserted.json" --export-time 0.50 --export-tube

# 2) Prepare region meshes, tissue masks, areola/nipple masks.
PY=/Users/themoretheless/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/python/bin/python3
$PY tools/photoreal-anatomy/prepare_female.py

# 3) Labia: split the FemaleDemo pelvic manifold (129x193), reinterpret its
#    exaggerated relief as a natural vulva, add a seamless surrounding skin skirt.
$PY tools/photoreal-anatomy/split_vulva_patch.py
$PY tools/photoreal-anatomy/sculpt_vulva.py
$PY tools/photoreal-anatomy/make_vulva_skirt.py

# 4) Path-traced renders (Cycles, Metal GPU, 128 samples, denoise, AgX).
B=/Applications/Blender.app/Contents/MacOS/Blender
$B --background --factory-startup --python tools/photoreal-anatomy/female_pelvis_scene.py -- \
  --mesh "$WORK/mesh/female_vulva_full.json" --out "$WORK/renders/labia_cycles_raw.png" \
  --resx 1200 --resy 1800 --samples 128
$B --background --factory-startup --python tools/photoreal-anatomy/female_chest_scene.py -- \
  --mesh "$WORK/mesh/female_chest_cold.json" --out "$WORK/renders/breasts_cold_raw.png" \
  --resx 1600 --resy 1200 --samples 128
$B --background --factory-startup --python tools/photoreal-anatomy/female_chest_scene.py -- \
  --mesh "$WORK/mesh/female_chest.json" --out "$WORK/renders/breasts_neutral_raw.png" \
  --resx 1600 --resy 1200 --samples 128

# 5) Film-style post pass (bloom, grade, vignette, grain, unsharp mask).
$PY tools/photoreal-anatomy/post_process.py "$WORK/renders/labia_cycles_raw.png" "$WORK/renders/labia_cycles.png" \
  --exposure 1.02 --contrast 1.11 --saturation 0.93 --warmth 0.012 --bloom 0.15 --vignette 0.28 --grain 0.009 --sharpen 0.45
$PY tools/photoreal-anatomy/post_process.py "$WORK/renders/breasts_cold_raw.png" "$WORK/renders/breasts_cold.png" \
  --exposure 1.02 --contrast 1.11 --saturation 1.04 --warmth 0.018 --bloom 0.12 --vignette 0.24 --grain 0.008 --sharpen 0.55
$PY tools/photoreal-anatomy/post_process.py "$WORK/renders/breasts_neutral_raw.png" "$WORK/renders/breasts_neutral.png" \
  --exposure 1.02 --contrast 1.11 --saturation 1.04 --warmth 0.018 --bloom 0.12 --vignette 0.24 --grain 0.008 --sharpen 0.55
```

The optional standalone labia_tube path uses `prepare_labia.py` and
`labia_scene.py`; it was explored during look-dev but the final labia render uses
the richer `FemaleDemo` pelvic manifold instead.

## What each script does

- `prepare_female.py` — extracts pelvis and chest sub-meshes from the exported
  FemaleDemo mesh; ports the tissue-tone/wetness/roughness masks from
  `crates/voxy_demos/src/female_pelvic.rs` (sRGB→linear); adds areola, nipple,
  radial-coordinate and angle masks from the body preset (areola radius/side,
  nipple radius/cold response, pigmentation).
- `split_vulva_patch.py` — isolates the 129×193 pelvic manifold surface.
- `sculpt_vulva.py` — look-dev reinterpretation of the procedural pelvic grid:
  blends the exaggerated rosette/prolapse and urethral/clitoral relief toward a
  smooth anatomical base, adds a soft introitus dimple, gentle glans mound,
  subtle asymmetry and fold variation; slightly desaturates the tissue palette.
- `make_vulva_skirt.py` — extends the patch with a seamless surrounding skin
  skirt so the render has no patch boundary in frame.
- `female_pelvis_scene.py` — Cycles material (subsurface scattering, wet
  clearcoat, multi-octave pores/micro-wrinkles, mottling, vein bands), HDRI +
  softbox lighting, macro camera, 1200×1800 render.
- `female_chest_scene.py` — Cycles skin/areola/nipple material (SSS, pores,
  micro-wrinkles, Montgomery gland bumps, radial areola fibres, cold-response
  nipple), three-point area lighting + HDRI, dark studio backdrop, DOF, wide and
  close views.
- `post_process.py` — deterministic grade/bloom/vignette/grain/unsharp pass.
- `make_comparison.py` — before/after contact sheets.

## Limits

This pipeline still does not produce photographic evidence: the geometry is a
CC0 mannequin plus a procedural pelvic manifold (not a scan or high-end sculpt),
all skin/areola detail is procedural (no photo PBR textures), there is no
vellus/pubic hair, no measured SSS, and the scene is path-traced offline rather
than rendered by Voxy. See the docs README for the full gap list.

## Reference photo analysis

See [`docs/photoreal-anatomy-2026-12-16/reference-analysis.md`](../../docs/photoreal-anatomy-2026-12-16/reference-analysis.md) for the aggregate analysis of the local `nyash` photo folder and why it can only be used as a private visual/statistical reference, not as texture or model input.
