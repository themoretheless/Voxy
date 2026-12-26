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

## Reference-informed procedural pass

After inspecting the local `nyash` reference folder (aggregate analysis only), six adult,
non-identifying reference crops were selected locally (V1–V4 vulva/labia, B1–B2 breast/areola).
No photo pixels were copied into this repository. The reference traits were translated into
procedural generation:

- `female_pelvis_scene.py`: 1200 procedural short pubic-hair curves (Blender Hair Curves +
  Principled Hair BSDF), concentrated on labia majora/perineum/mons; warm directional key with
  reduced cool fill; less waxy clearcoat; `--no-hair` disables hair for A/B.
- `sculpt_vulva.py`: perineal/perianal warm hyperpigmentation, four procedural moles/freckles,
  follicular mottling, mild labia minora asymmetry, slightly warmer skin palette.
- `prepare_female.py`: five procedural chest moles/freckles, subtle left/right areola/nipple
  asymmetry, no photo textures.
- `female_chest_scene.py`: softer rose-brown areola/nipple palette, weaker radial streaks,
  moles, softer studio lighting.
- `post_process.py`: added `--pivot`; final grades calibrated to selected reference skin
  statistics (see `reference-selection.md` in the docs evidence folder).

Selected reference crops and their source filenames are kept **only** in
`/private/tmp/voxy-photoreal/reference/selection.json` (local, outside the repo) because the
source material is third-party explicit content of unverified provenance; it is not
redistributed and not used as textures. See
[`reference-selection.md`](../../docs/photoreal-anatomy-2026-12-16/reference-selection.md)
for criteria, traits, statistics and honest limits.

Updated commands for this pass (same export/prepare pipeline, then):

```sh
$PY tools/photoreal-anatomy/sculpt_vulva.py
$PY tools/photoreal-anatomy/make_vulva_skirt.py
$B --background --factory-startup --python tools/photoreal-anatomy/female_pelvis_scene.py -- \
  --mesh "$WORK/mesh/female_vulva_full.json" --out "$WORK/renders/labia_ref_raw.png" \
  --resx 1200 --resy 1800 --samples 128
$B --background --factory-startup --python tools/photoreal-anatomy/female_chest_scene.py -- \
  --mesh "$WORK/mesh/female_chest_cold.json" --out "$WORK/renders/breasts_ref_raw.png" \
  --resx 1600 --resy 1200 --samples 128
$PY tools/photoreal-anatomy/post_process.py "$WORK/renders/labia_ref_raw.png" \
  "$WORK/renders/labia_reference_lookdev.png" --exposure 1.04 --contrast 1.17 --pivot 0.53 \
  --saturation 1.0 --warmth 0.022 --bloom 0.10 --vignette 0.24 --grain 0.008 --sharpen 0.45
$PY tools/photoreal-anatomy/post_process.py "$WORK/renders/breasts_ref_raw.png" \
  "$WORK/renders/breasts_reference_cold.png" --exposure 1.055 --contrast 1.18 --pivot 0.55 \
  --saturation 1.0 --warmth 0.015 --bloom 0.10 --vignette 0.22 --grain 0.008 --sharpen 0.55
```

Note: `prepare_female.py` writes the prepared `female_chest.json` / `female_chest_cold.json`
from the raw exports (`female_orig_neutral.json` / `female_orig_cold.json`); do not overwrite
the raw exports with prepared files.

## Pass 2 — reference-informed procedural photorealism push

New in this pass:

- `prepare_female.py`: smooth areola mound geometry (1.1 mm; original body normals preserved
  to avoid UV-seam shading), 5 moles, 42 freckles, areola/nipple asymmetry, Montgomery mask.
- `sculpt_vulva.py`: minora folds, interlabial sulcus, perineal raphe, irregular introitus
  with hymenal tags, smaller urethral slit, flattened/narrowed prepuce, Fordyce papules,
  warmer/less uniform pigmentation.
- `female_pelvis_scene.py`: three procedural hair systems (2700 pubic dark/mid, 900 stubble,
  1500 vellus), 16 procedural water droplets, cell/grain/pore microrelief, sheen, wetter coat,
  softer reference-calibrated key/fill, 3/4 camera (55 mm), hotel-room HDRI environment,
  AgX exposure (`VOXY_EXPOSURE`, default 0.42).
- `female_chest_scene.py`: 4200 vellus + 220 areola fuzz + 110 terminal hair curves, hotel-room
  HDRI visible background + DOF, stronger Montgomery bumps, continuous areola streak pattern
  (no atan2 branch seam), microrelief/sheen, AgX exposure default 0.10.
- `post_process.py`: new `--ca`, `--distort`, `--halation`, `--clarity` optical/lens options.
- `assets/hdr/`: added `hotel_room_1k.hdr` and `lythwood_room_1k.hdr` (Poly Haven, CC0).

Pass 2 example commands:

```sh
$B --background --factory-startup --python tools/photoreal-anatomy/female_pelvis_scene.py -- \
  --mesh "$WORK/mesh/female_vulva_full.json" --out "$WORK/renders/labia_p4_raw.png" \
  --resx 1200 --resy 1800 --samples 192
VOXY_ENV=hotel_room_1k.hdr $B --background --factory-startup --python tools/photoreal-anatomy/female_chest_scene.py -- \
  --mesh "$WORK/mesh/female_chest_cold.json" --out "$WORK/renders/breasts_p4_raw.png" \
  --resx 1600 --resy 1200 --samples 192
$PY tools/photoreal-anatomy/post_process.py "$WORK/renders/labia_p4_raw.png" \
  "$WORK/renders/labia_photoreal_pass.png" --exposure 1.12 --contrast 1.08 --pivot 0.55 \
  --saturation 0.95 --warmth 0.018 --bloom 0.09 --vignette 0.24 --grain 0.009 --sharpen 0.45 \
  --ca 0.0010 --distort -0.003 --halation 0.08 --clarity 0.13
$PY tools/photoreal-anatomy/post_process.py "$WORK/renders/breasts_p4_raw.png" \
  "$WORK/renders/breasts_photoreal_cold.png" --exposure 1.11 --contrast 1.14 --pivot 0.54 \
  --saturation 0.88 --warmth 0.01 --bloom 0.10 --vignette 0.21 --grain 0.009 --sharpen 0.50 \
  --ca 0.0008 --distort -0.0025 --halation 0.09 --clarity 0.10
```

Note: the areola/nipple medial crease is a known source-mesh/normal artifact, not fully
removed; the procedural areola mound is intentionally smooth because the exported chest mesh
resolution is ~5 mm. See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-2.md` for results,
statistics and remaining gaps.

## Pass 3 — resting vulva + areola crease fix

- `sculpt_vulva.py`: pass 3 adds the resting/closed vulva shape: minora adducted 42% toward the
  midline, relief flattened 45% around the minora, prepuce narrowed an extra 8%, interlabial
  groove softened; mucosa lifted/desaturated 42% toward pale rose; lighter perineal/edge pigment.
- `female_pelvis_scene.py`: hair density reduced to 1850 pubic + 750 stubble + 1100 vellus
  (shorter strands); default camera shifted to eye (0.030, -0.1615, 0.0406), target
  (0, -0.0605, 0.0300), lens 55 mm (~4.6 cm frame).
- `female_chest_scene.py`: fixed the medial areola crease. A/B diagnostics showed the radial
  streak-bump (`streak_b`) produced a step in the bump derivative at the areola mask edge;
  its height is now faded to zero before the boundary with `edge_fade` (ramp on `a_areola`
  0..0.38). Color streaks are unchanged.
- Pass 3 grading (labia): exposure 1.065, contrast 1.10, pivot 0.56, saturation 1.05,
  warmth 0.013, bloom 0.08, vignette 0.24, grain 0.009, sharpen 0.45, CA 0.0010,
  distortion -0.003, halation 0.07, clarity 0.12. Chest grade unchanged from pass 2.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-3.md` for numbers, comparison files and
remaining gaps.

## Pass 4 — labia petals/cleft + cleaner chest fuzz

- `sculpt_vulva.py`: adds a narrow midline cleft (`+1.15 mm` inward at x≈0, σ≈0.7 mm) and
  raised petal rims (`-0.85 mm` outward at |x|≈1.55 mm, σ≈0.68 mm) on the adducted minora
  (z=0.010..0.043); compresses prepuce z by 22% toward 0.0448; perineal pigment 0.36→0.28.
- `female_chest_scene.py`: vellus 4200→3300, areola fuzz 220→200, terminal 110→90; shorter
  vellus (0.30–1.25 mm).
- `post_process.py`: new `--edge_blur N` — radial peripheral blur blended in from r=0.55 to
  0.98 (used at 6 px on labia for a macro-falloff look; post-only).
- Pass 4 labia grade: exposure 1.065, contrast 1.10, pivot 0.56, saturation 1.05, warmth 0.013,
  bloom 0.08, vignette 0.24, grain 0.009, sharpen 0.45, CA 0.0010, distortion -0.003,
  halation 0.07, clarity 0.12, edge_blur 6.0. Chest grade unchanged from pass 3.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-4.md` for numbers, comparisons and limits.

## Pass 5 — hair grooming + WIP full-body context

- `female_pelvis_scene.py`: pubic hair rewritten as **clumps + scattered singles** (34 dark + 16
  mid-brown clumps, 13–15 hairs each, shared curl axis/flow; plus ~900/420 singles; 8-segment
  Rodrigues curls; 0.7–3.9 mm), 900 stubble strands, 850 vellus; hair zone concentrated on the
  lower/mid labia and perineum (`w_majora` upper cutoff z=0.029..0.040).
- `sculpt_vulva.py`: soft inguinal/outer-skin creases (sin ridges 0.45–0.85 mm, z wavelength
  3.5–4.5 mm) and 190 baked stubble/follicle dots in tone (σ≈0.13–0.28 mm, 20% darkening).
- **WIP full-body context** (not used in final pass 5 images): `prepare_body_context.py` merges the
  posed full body (`female_orig_neutral.json`) with the sculpted 24,897-vertex patch (1:1 position
  mapping) and writes `female_body_vulva.json`; `female_body_vulva_scene.py` renders it from
  below/front with the same procedural skin material, hair and droplets. First preview exposed
  patch-perimeter and anal-region artifacts (patch is a separate manifold overlay); needs
  stitching/blending before it can be a deliverable.
- Pass 5 labia grade: same as pass 4 (exposure 1.065, contrast 1.10, pivot 0.56, saturation 1.05,
  warmth 0.013, bloom 0.08, vignette 0.24, grain 0.009, sharpen 0.45, CA 0.0010,
  distortion -0.003, halation 0.07, clarity 0.12, edge_blur 6.0).

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-5.md`.

## Pass 6 — chest portrait + body-context WIP

- `female_chest_scene.py`: added `--eye`, `--target`, `--lens`, `--fstop` camera overrides;
  chest portrait framing (eye 0.050/0.355/0.450, target 0/0.350/0.140, lens 37.5, f/3.4,
  1400×1750); vein factor 0.20→0.29.
- `prepare_female.py`: areola boundary irregularity amplitudes increased (~1.8×) and areola
  edge transition softened to `smooth(edge-0.0032, edge+0.0040)`.
- `sculpt_vulva.py`: anal region flattened (`P += (base-P)*0.72*m_anal`) and recolored to muted
  dark brown (outside the close-up frame) for future body-context renders.
- **WIP body context**: `prepare_body_context.py` now writes both `female_body_vulva.json`
  (body + sculpted patch) and `female_body_skin.json` (body without the old patch faces,
  default tone); `female_body_solo_scene.py` renders the body, `female_body_overlay_scene.py`
  renders the patch (or patch+skirt) on transparent film with the same camera/lights;
  `composite_body_vulva.py` composites them with a projected elliptical feathered mask and
  optional ring color match. Current limitation: the patch is a separate flat manifold over
  the curved body, so a pale pad/strip remains at the boundary; needs a body-conforming
  transition skirt or stitching before it is a deliverable.
- Pass 6 chest grade: exposure 1.11, contrast 1.14, pivot 0.54, saturation 0.88, warmth 0.01,
  bloom 0.10, vignette 0.21, grain 0.009, sharpen 0.50, CA 0.0008, distortion -0.0025,
  halation 0.09, clarity 0.10.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-6.md`.

## Pass 7 — hair/droplet polish + body-context collar WIP

- `female_pelvis_scene.py`: pubic hair clumps reduced to 24 dark + 12 mid (11–13 hairs),
  scattered singles fill to 2400, 6% long flyaways (×1.9); droplets 22, radius 0.28–1.06 mm.
- **WIP body context**: `make_vulva_collar.py` extends the patch by 110 columns / 45 rows
  each way into a body-conforming collar (body surface sampled by IDW from 357 pelvis verts;
  patch normals inverted to outward −Y; hair restricted to overlay faces via `patch` attr),
  writing `female_body_full.json`; `female_body_context_scene.py` renders body+collar in one
  pass. Remaining issues: sparse body sampling makes the collar either sink under the body
  (dark gaps) or bulge; the overlay still reads as a vertical strip/pale pad. Not in final
  pass 7 images; needs a real stitch or relief transfer onto the base body.
- Pass 7 labia grade unchanged from pass 5/4.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-7.md`.

## Pass 8 — Random Walk Skin SSS + collar conclusion

- `female_pelvis_scene.py`: `Principled BSDF.subsurface_method='RANDOM_WALK_SKIN'`; dry SSS
  weight 0.05→0.075, radius (2.6,0.80,0.45)→(2.9,0.90,0.50) mm.
- `female_chest_scene.py`: `RANDOM_WALK_SKIN`; base SSS weight 0.11→0.13.
- `make_vulva_collar.py`: now rasterizes a 0.6 mm body heightfield (3201 pelvic triangles,
  closest-to-camera y) for collar targets; transition 1.8–14 mm, offset 0.55 mm; hair limited
  to overlay. Result: collar conforms but the base thighs protrude 40–90 mm in front of the
  flat vulva patch, producing wings/flaps; full-body context needs relief transfer onto the
  base body (local subdivision + heightfield displacement) or a true stitch. WIP only.
- Pass 8 grades unchanged from pass 7/6.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-8.md`.

## Pass 9 — chest striae/moles + relief-transfer WIP

- `prepare_female.py`: chest `striae` attribute (two wavy pale band families on lower/outer
  breast quadrants; broad enough for ~5 mm mesh) and 2 extra moles (7 total).
- `female_chest_scene.py`: loads `striae` and mixes pale bands into base color before
  freckles/moles.
- **WIP relief transfer**: `refine_body_pelvis.py` locally refines the body-only mesh
  (bmesh 3× `subdivide_edges` in x±45 mm, z −80…94 mm; 13,230→29,387 verts, 25,927→58,241
  tris, conforming); `displace_vulva_on_body.py` transfers vulva heightfield/normals/tone/
  wetness onto the body (11,917 moved verts; 22 mm blend ring) → `female_body_relief.json`;
  `female_body_relief_scene.py` renders it in one pass. First render tears into cliffs/gaps
  because the base pelvis/thighs protrude 40–90 mm in front of the flat patch; needs wide
  base-body deformation or retopology/scan. WIP only.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-9.md`.

## Pass 10 — chest vellus grooming + 3D relief transfer WIP

- `female_chest_scene.py`: vellus count 3300→2400, areola fuzz 200→180, terminal 90→65;
  vellus shorter (0.26–1.06 mm), finer radius (0.016 mm), more curl/randomness; density
  concentrated on the breasts via `0.42 + 0.58*exp(-((|x|-0.085)/0.075)^2)`.
- `refine_body_pelvis.py`: 4 bmesh iterations (wide x±80 mm, z −120…140 mm ×2; then
  x±40/28 mm) → 58,003 verts / 115,473 tris.
- `displace_vulva_on_body.py`: 3D-distance weighting `d3=sqrt(dx²+dz²+(y−y_patch)²)`,
  `w=1−smooth(0,RING,d3)`; RING 28 mm moved 18,865 verts, RING 50 mm moved 25,724; 2D
  column-collapse fixed, but deep black groin creases remain because the base body is a
  deep cleft (thigh columns span 6–8 cm in y at the same x,z). Needs base-body retopology /
  deformation or scan; WIP only.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-10.md`.

## Pass 11 — softer outer-skin microrelief

- `female_pelvis_scene.py`: outer-skin bump stack softened — wrinkle 0.36/0.90 mm→0.30/0.80 mm,
  pores 0.40/0.38→0.24/0.28 mm, cells 0.40/0.55→0.24/0.45 mm, grain 0.32/0.28→0.22/0.24 mm,
  sparse pores 0.48/0.34→0.28/0.28 mm. Mucosa/hair/tone/grade unchanged from pass 8/7.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-11.md`.

## Pass 12 — areola/nipple refinement + atan2 seam fix

- `prepare_female.py`: lighter areola/nip tones in `female_chest_scene.py`; nipple mound
  `disp += 0.0015 * (1-smooth(0.85*nip_radius, 1.35*nip_radius, d_nipple))`; precomputed
  `areola_streak = 0.5*(cos(23*ang)+cos(11*ang))` vertex attribute (replaces interpolated
  `areola_angle`, whose ±π branch cut produced a dark medial seam).
- `female_chest_scene.py`: areola base linear (0.455,0.205,0.160), nipple (0.400,0.170,0.135);
  streak pattern read from `areola_streak` instead of `cos_math(a_angle,...)`.
- Pass 12 grade unchanged from pass 10/9/8/6.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-12.md`.

## Pass 13 — mons pubis hair + shadow-ring composite WIP

- `female_pelvis_scene.py`: `w_mons` weight in pubic hair 0.16→0.62 (total 2400 unchanged)
  so sparse curls cover the mons/upper sides and frame the hood.
- `composite_body_vulva.py`: added `--ring-dark/--ring-range/--edge-dark/--edge-range` for
  a shadow-ring body-context composite; tested with body-only pass + transparent patch
  overlay + feathered mask; pale oval/seam remains because the patch is flat and lit
  differently; WIP only.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-13.md`.

## Pass 14 — smaller hood, exposed clitoral glans

- `sculpt_vulva.py`: prepuce x narrowing 8%→20%, z shortening 22%→36%, inward push
  1.10→1.45 mm, transverse fold amplitudes 0.20/0.22→0.14/0.16 mm; clitoral glans outward
  protrusion 0.48→0.92 mm. Mons hair (pass 13) and soft microrelief (pass 11) retained.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-14.md`.

## Pass 15 — outer-labia/mons volume + crease shading

- `sculpt_vulva.py`: soft outer-labia fullness 1.10 mm (|x|≈11.2 mm, z 4–51 mm), mons pubis
  convexity 1.35 mm (center z≈56 mm, σ 13.5 mm), tone shadows: interlabial sulcus 10%,
  outer groin crease 9%. Rests on pass 14 hood/glans, pass 13 mons hair, pass 11 soft
  microrelief.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-15.md`.

## Pass 16 — frilled minora free edges

- `sculpt_vulva.py`: free-edge frills on labia minora (edge weight along |x|≈1.9 mm +
  1.1 mm·sin((z−10 mm)·95), z 11–42 mm): folds 0.34 mm, lateral frill 0.32 mm, slow wave
  0.18 mm; rose edge tint 16% toward (0.76, 0.40, 0.39) linear along |x|≈2.6 mm, z 11–43 mm.
  Rests on pass 15 outer volume/crease shading, pass 14 hood/glans, pass 13 mons hair,
  pass 11 soft microrelief.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-16.md`.

## Pass 17 — window-lit chest portrait (alternative lighting)

- `female_chest_scene.py`: window/side-key lighting — Key (-0.72, 0.52, 0.56) 13 W 0.34 m warm;
  Fill 0.58 W cool; Rim 5.2 W; Bounce 0.24 W; env 0.060; scene exposure 0.17 (env overrides
  `VOXY_ENV_LIGHT` / `VOXY_EXPOSURE` still work). Geometry from pass 12 unchanged.
- Window grade: exposure 1.02, contrast 1.10, pivot 0.54, saturation 0.92, warmth 0.012,
  bloom 0.10, vignette 0.23, grain 0.009, sharpen 0.50, CA 0.0008, distortion -0.0025,
  halation 0.09, clarity 0.10. Soft frontal pass 12 kept as alternative.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-17.md`.

## Pass 18 — areola/nipple macro study

- `female_chest_scene.py`: existing `--view close --right` (85 mm, eye 0.020/0.382/0.430,
  target 0.072/0.365/0.147) rendered at 1400×1400, f/3.4, 192 spp with the pass 17 window
  lighting and grade; geometry/material from pass 12. No script changes beyond pass 17.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-18.md`.

## Pass 19 — side/window-lit vulva close-up (alternative)

- `female_pelvis_scene.py`: side/window light — Key (-0.160, -0.125, 0.115) 0.62·1.02 W,
  0.09 m warm; Fill 0.085 W; Rim 0.18 W; env 0.095; scene exposure 0.43. Geometry from
  pass 16 unchanged.
- Side grade: exposure 1.09, contrast 1.11, pivot 0.56, saturation 1.05, warmth 0.013,
  bloom 0.08, vignette 0.25, grain 0.009, sharpen 0.45, CA 0.0010, distortion -0.003,
  halation 0.07, clarity 0.12, edge_blur 6.0. Soft pass 16 kept as primary.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-19.md`.

## Pass 20 — wet gloss + current best set

- `female_pelvis_scene.py`: wet coat weight 0.66→0.82; coat roughness 0.39−0.27·wet →
  0.36−0.28·wet. Geometry/hair/tone/soft light from pass 16.
- Current best set contact sheet `current-best-set_pass20.png`: labia pass 20 soft, labia
  pass 19 side/window, chest pass 17 window portrait, chest pass 18 areola macro.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-20.md`.

## Pass 21 — refined areola/nipple macro

- `female_chest_scene.py`: Montgomery glands `gland_fac` 0.58→0.74, Voronoi scale 420→380,
  bump strength 0.86→1.02, gland color (1.27,1.15,1.08); nipple radial creases
  `streak_n*a_nipple*0.65` added to the nipple bump height. Macro close view / window light
  unchanged from pass 18/17.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-21.md`.

## Pass 22 — refreshed chest portrait + updated best set

- `female_chest_scene.py`: no new code; window chest portrait re-rendered with pass 21
  material (glands 0.74, Voronoi 380, bump 1.02, radial nipple creases), same pass 17
  window light/grade.
- Updated best-set contact sheet `current-best-set_pass22.png` (labia pass 20, labia pass 19,
  chest pass 22, chest macro pass 21).

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-22.md`.

## Pass 23 — outer-skin moles + larger droplets

- `sculpt_vulva.py`: six small moles/freckles baked into tone on outer vulva skin (sigma
  0.58–0.90 mm, darkening 24–38%).
- `female_pelvis_scene.py`: droplets 22→24, radius 0.30–1.32 mm. Wet gloss (pass 20) and
  soft light (pass 16) retained.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-23.md`.

## Pass 24 — restored droplets + mons hair (correction)

- `female_pelvis_scene.py`: restored `add_droplets` (absent since pass 5): 18 water beads,
  r 0.22–1.00 mm, IOR 1.333, transmission 1.0, roughness 0.015, normal squash 0.62, on wet
  mucosa (w>0.55, z 6–36 mm, |x|<8 mm). Set `w_pubic` mons weight 0.62 (the pass 13 edit
  had not applied); total pubic hair 2400.
- Corrections recorded in `photoreal-pass-7/13/20/23.md`, `report.json`, `reference_stats.json`.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-24.md`.

## Pass 25 — side/window labia with real droplets/mons + surround WIP

- `female_pelvis_side_scene.py`: copy of pass 24 vulva scene with pass 19 side/window lights
  and grade; renders side variant with real droplets/mons.
- **WIP surround**: `make_vulva_surround.py` + `female_vulva_surround_scene.py` extend the
  patch into a procedural pelvis/thigh sheet (229,307 verts / 456,672 tris; 4:3 camera from
  below; vellus 2200; upper-mons hair). Test reads as a soft featureless sheet with a small
  vulva; rejected for final. Needs real pelvis/thigh geometry or scan.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-25.md`.

## Pass 26 — soft chest portrait refreshed with current areola material

- `female_chest_soft_scene.py`: current chest scene with pass 12 soft lights
  (key -0.58/0.82/0.60 11 W 0.40 m; fill 0.70 W; rim 4.2 W; bounce 0.38 W; env 0.075;
  exposure 0.10); pass 12 soft grade; pass 21 areola/nipple material. Renders the soft
  counterpart to pass 22 window portrait.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-26.md`.

## Pass 27 — macro DOF f/8 for vulva close-ups

- `female_pelvis_scene.py` / `female_pelvis_side_scene.py`: existing `--dof --fstop 8`
  (focus at camera-target ~0.106 m, 7 blades) used for the final soft and side/window
  vulva renders; outer skin/hair blur, mucosa/petals sharp. Geometry/material from pass 24.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-27.md`.

## Pass 28 — tighter window chest portrait + asset-path check

- `female_chest_scene.py`: tighter window portrait camera — eye (0.040, 0.350, 0.440), target
  (0, 0.350, 0.140), lens 40 mm, f/3.4, 1400×1750; pass 21 material; window grade pass 17.
- Asset search (no suitable CC0 anatomical scan): MakeHuman CC0 simplified genitals (low
  detail), Meshy CC0 stylized body, medical CC BY-SA models. Licensed scan/PBR/SSS asset
  remains the qualitative-leap path.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-28.md`.

## Pass 29 — mild 3/4 oblique macro of the vulva

- `female_pelvis_scene.py`: alternate camera — eye (0.050, -0.152, 0.050), target
  (0, -0.060, 0.032), lens 62 mm, f/8 DOF, 1200×1800, staying inside patch bounds; soft
  pass 24 light/grade/material/droplets/mons. Shows depth without exposing board edges.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-29.md`.

## Pass 30 — stronger chest veins

- `female_chest_scene.py`: `vein_fac` 0.29→0.42; vein color unchanged (0.74,0.77,0.86
  linear). Tight window camera/light/grade from pass 28; pass 21 material.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-30.md`.

## Pass 31 — mild natural breast asymmetry

- `prepare_female.py` (`make_chest`): mild asymmetry fields — left x −1.6 mm, y −2.6 mm,
  normal +1.8 mm; right x +0.8 mm, y +1.2 mm, normal −0.8 mm; Gaussian y=0.325, σ=0.080,
  side masks 0.015–0.075. Material coords stay vertex-bound (areolae move with tissue).
  Rest from pass 30 (veins 0.42, tight window camera, pass 21 material).

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-31.md`.

## Pass 32 — finer/smoother pubic hair

- `female_pelvis_scene.py`: pubic hair `segs` 8→12 (13 points), root radius 0.052→0.047 mm,
  taper 0.80→0.86; stubble `segs` 3→4 (5 points). Rest from pass 27/24.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-32.md`.

## Pass 33 — soft chest portrait refreshed with current geometry/veins

- `female_chest_soft_scene.py`: soft light/grade (pass 12) + current chest scene (veins 0.42),
  current asymmetric mesh (pass 31), tight lens-40 camera (pass 28), pass 21 material.
  Soft counterpart to pass 31 window portrait.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-33.md`.

## Pass 34 — consistent set: side vulva + areola macro refreshed

- `female_pelvis_side_scene.py`: rebuilt from current vulva scene (pass 32 finer hair, pass 24
  droplets/mons) + pass 19 side light/grade + DOF f/8.
- `female_chest_scene.py`: areola macro re-rendered with current asymmetric mesh (pass 31),
  veins 0.42 (pass 30), pass 21 material, window light.
- Current-best set updated to all-current variants.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-34.md`.

## Pass 35 — integrated body-context WIP (edge band fitted to body)

- `make_vulva_bridge.py`: exact patch-boundary-to-body-surface distance (median 0.2 mm,
  p90 0.6 mm, max 1.7 mm); outer 10 mm band (`band=0.010`) blended to nearest body triangle
  surface, offset −0.8 mm (tucked under body), normals/tone/wet/rough blended; patch outer
  tone matched to body; body + patch combined (38,127 verts / 75,079 tris).
- `female_body_fit_scene.py`: body-context camera eye (0.020, −0.285, 0.060), target
  (0, −0.055, 0.030), lens 64, f/8 DOF, 1600×1200; body lights; pubic 2400, vellus 2600
  (incl. body), stubble 900, 18 droplets. Residual seam/tonal patch; WIP, not in best set.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-35.md`.

## Pass 36 — body-context fit v2

- `make_vulva_bridge.py`: outer patch normals blended to nearest body normals (k=6, σ=6 mm;
  22,837 verts); band 12 mm; tuck 1.5 mm under body; body-tone match; soft groin-crease
  shading (13% tone, +0.06 roughness) along |x|≈16.8 mm.
- `female_body_fit_scene.py`: boundary vellus weight 0.70·exp(−((|x|−17.5 mm)/3 mm)²),
  vellus 3200. Residual thin right-side seam; WIP only.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-36.md`.

## Pass 37 — body-context WIP: local right-seam retouch

- `retouch_body_seam.py`: detect the right seam x per row (x≈977 px, rows 320–899), heal
  by horizontal interpolation across ±14 px with a gaussian mask (σ≈5 px) and end fades,
  then masked 1.2 px blur; geometry/hair outside band untouched. Post-only retouch for the
  body-context WIP; residual pale zone; not in best set.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-37.md`.

## Pass 38 — body-context v3

- `make_vulva_bridge.py`: local body tone near vulva (rosy +0.012/−0.006/−0.012 + ±2%
  mottle), right band darkened/warmed (−0.024/−0.022/−0.024).
- `female_body_fit_scene.py`: lens 68, eye (0.016, −0.282, 0.058), target (0, −0.055, 0.032);
  vellus 3600 incl. right-band weight 0.70·exp(−((|x|−24 mm)/7.5 mm)²).
- `retouch_body_seam.py` (v2): seam x≈1002, rows 300–920, horizontal interpolation ±14 px,
  mask σ≈5 px, masked blur 1.2 px. Residual pale right zone; WIP only.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-38.md`.

## Pass 39 — body-context balanced light

- `female_body_fit_scene.py`: key (−0.18, −0.18, 0.32) 1.6×0.62 W; fill 0.11 W; new front
  fill (0.00, −0.27, 0.08) 0.17 W / 0.25 m; rim 0.40 W; env 0.08; exposure 0.46. Seam
  retouched x≈995. Residual pale right zone; WIP only.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-39.md`.

## Pass 40 — tighter body-context frame

- `female_body_fit_scene.py` run with lens 80, eye (0.012, −0.276, 0.054), target
  (0, −0.055, 0.032); pass 39 light; pass 38 geometry/tone/vellus.
- `retouch_body_seam.py` v3: seam x≈1050, rows 300–920. Residual pale right zone; WIP only.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-40.md`.

## Pass 41 — body-context: stray body hair + right-band tone

- `make_vulva_bridge.py`: right band tone −0.036/−0.032/−0.034 + bmottle ±2.6%/1.5%.
- `female_body_fit_scene.py`: `w_body_stray` (|x| 10–44 mm, z 0–64 mm, not patch); +0.12 into
  pubic, +0.65 into stubble. Seam retouched x≈1052. Residual pale right zone; WIP only.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-41.md`.

## Pass 42 — 3/4 oblique body-context

- `female_body_fit_scene.py`: eye (0.045, −0.272, 0.062), target (0, −0.055, 0.030),
  lens 80, f/8 DOF; pass 41 tone/hair/geometry. Seam retouched x≈1045. Best body-context
  WIP so far; residual smoother/lighter right edge.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-42.md`.

## Pass 43 — 3/4 body-context with lateral window light

- `female_body_fit_scene.py`: key (−0.30, −0.13, 0.19) 1.75×0.62 W / 0.14 m; fill 0.10 W;
  front 0.22 W; rim 0.50 W; env 0.065; exposure 0.48. Seam retouched x≈1042. Residual
  lighter upper-right zone; WIP only.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-43.md`.

## Pass 44 — 3/4 chest studies (portrait + areola focus)

- `female_chest_scene.py` with new cameras: portrait eye (0.175, 0.342, 0.405), target
  (0.025, 0.345, 0.140), lens 55, f/3.4; areola focus eye (0.175, 0.350, 0.400), target
  (0.075, 0.355, 0.152), lens 62, f/3.4. Window light/grade pass 17; mesh/material pass 31/21.
  3/4 areola frame entered the current-best set.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-44.md`.

## Pass 45 — warped irregular areola folds

- `prepare_female.py`: warped areola streak (`ang_w` with 4/7/11-frequency warps, second
  family phase, radial envelope); chest mesh rebuilt.
- `female_chest_scene.py`: 3/4 areola camera from pass 44; window light/grade pass 17;
  material pass 21. 3/4 areola remains the best chest frame.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-45.md`.

## Pass 46 — clitoral hood / glans macro

- `female_pelvis_scene.py` with camera eye (0.008, −0.150, 0.054), target (0, −0.060, 0.044),
  lens 70, f/13 DOF, 1200×1800; soft light pass 27; grade exp 0.98, contrast 1.13,
  sat 1.04, vignette 0.28. Additional detail view; not in best set.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-46.md`.

## Pass 47 — hood rim softened + irregular folds

- `sculpt_vulva.py`: `hood_rim` (z≈48 mm, |x|<3–5.8 mm); 62% blend toward gauss_blur σ2.6 +
  irregular warped folds (−0.00024·sin(X·980+2.4·sin(Z·380+0.6)+0.7) −
  0.00012·sin(Z·1250+1.1·sin(X·520)))·hood_rim; rebuild `female_vulva_natural/full`.
- Hood macro camera/grade from pass 46. Residual mons top blur; not in best set.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-47.md`.

## Pass 48 — reframed hood + upper minora macro

- `female_pelvis_scene.py`: eye (0.008, −0.152, 0.046), target (0, −0.060, 0.038), lens 74,
  f/13 DOF, 1200×1800; pass 47 sculpt; soft light pass 27; grade exp 0.98, contrast 1.13,
  sat 1.04, vignette 0.28. Balanced macro; not in best set.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-48.md`.

## Pass 49 — softer, irregular minora free edges

- `sculpt_vulva.py`: warped minora frill phases `ph1/ph2/ph3` (X+Z warps); amplitudes
  0.34→0.27, 0.32→0.27, 0.18→0.14 mm; rebuild natural/full. Upper macro camera/grade from
  pass 48; not in best set.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-49.md`.

## Pass 50 — body-context rebuilt on the pass 49 sculpt

- `make_vulva_bridge.py` re-run from pass 49 `female_vulva_natural.json` + body skin;
  38,127 verts / 75,079 tris. Pass 43 camera/lateral light; seam retouch x≈1044.5.
  Residual lighter upper-right zone; WIP only.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-50.md`.

## Pass 51 — left 3/4 areola/nipple

- `female_chest_scene.py`: eye (−0.175, 0.350, 0.400), target (−0.075, 0.355, 0.152),
  lens 62, f/3.4; mesh/material pass 31/45/21; window light/grade pass 17. Nipple reads
  more projected; entered the current-best set.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-51.md`.

## Pass 52 — nipple micro-crack network (Voronoi)

- `female_chest_scene.py`: Voronoi `DISTANCE_TO_EDGE` scale 1550, ramp 0–0.045, ×a_nipple
  ×0.90 into `nip_bump`; bump strength 0.96, distance 0.00065. Left 3/4 camera/window
  light/material from pass 51; replaced pass 51 in the best set.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-52.md`.

## Pass 53 — closer left areola/nipple 3/4 macro

- `female_chest_scene.py`: eye (−0.150, 0.350, 0.390), target (−0.078, 0.358, 0.155),
  lens 75, f/4.0; mesh/material pass 31/45/21/52; window light/grade pass 17. Alternate to
  pass 52 (more detail, less breast context); not in best set.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-53.md`.

## Pass 55 — nipple tip lobulation + central dimple

- `prepare_female.py`: `disp += 0.00034·a_nip·(0.5+0.5·cos(3·ang_n+0.8·sign(x))−0.5)`;
  `disp −= 0.00030·a_nip·exp(−(rn/1.1 mm)²)`; `ncx=±0.08`; chest mesh rebuilt.
- Left 3/4 camera/window light/grade and Voronoi cracks from pass 52; replaced pass 52 in
  the best set.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-55.md`.

## Pass 56 — closer areola macro with lobulated nipple

- Re-render pass 53 camera (eye −0.150, 0.350, 0.390; target −0.078, 0.358, 0.155; lens 75;
  f/4.0) on pass 55 chest mesh; window light/grade pass 17. Alternate to pass 55; not in
  best set.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-56.md`.

## Pass 57 — mucosal micro-cobble microrelief

- `female_pelvis_scene.py`: Voronoi F1 scale 2600, ramp 0–0.38, ×a_wet ×0.90, bump_muc
  strength 0.26 / distance 0.00042 between bump1 and bump2. Upper macro pass 48 camera/grade;
  subtle effect; not in best set.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-57.md`.

## Pass 58 — soft DOF close-up refreshed on current sculpt/material

- Re-render pass 27/32 soft DOF camera (eye 0.030, −0.1615, 0.0406; target 0, −0.0605, 0.030;
  lens 55; f/8) on pass 49 mesh + pass 57 material; 1200×1800, 192 spp. Replaced pass 32 in
  the best set.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-58.md`.

## Pass 59 — side/window variant refreshed on current sculpt/material

- `female_pelvis_side_scene.py` rebuilt from current vulva scene + pass 19 side light/grade;
  eye (0.030, −0.1615, 0.0406), target (0, −0.0605, 0.030), lens 55, f/8; 1200×1800, 192 spp.
  Replaced pass 34 in the best set.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-59.md`.

## Pass 61 — fine areola skin microrelief

- `female_chest_scene.py`: noise 1050/5/0.62/0.5, ramp 0.36–0.66, ×a_areola ×0.75,
  bump_af 0.34/0.00038 between bump_g and bump_n. Left 3/4 camera/window light/grade from
  pass 52; replaced pass 55 in the best set.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-61.md`.

## Pass 62 — body-context light shifted left

- `female_body_fit_scene.py`: front fill (−0.06, −0.27, 0.08) 0.22 W; fill 0.055 W; key
  (−0.32, −0.12, 0.18) 1.8×0.62 W; rim 0.45 W; env 0.060; exposure 0.50. Seam retouched
  x≈1046. Residual lighter right zone; WIP only.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-62.md`.

## Pass 65 — body-context on refined body + freckles/mottle

- `make_vulva_bridge_refined.py`: refined body (58,003 verts / 115,473 tris); 12 mm band fit
  (grid nearest-tri; 16,040 band verts; median 1.0 mm); tuck 1.5 mm; outer normals k=6
  σ=4.5 mm; body tone mottle + 34 freckles + 10 reddish spots + right-band darkening; groin
  crease 16%; combined 82,900 verts / 164,625 tris. Pass 62 camera/light; seam retouch x≈1035.
  Residual lighter right zone; WIP only.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-65.md`.

## Pass 67 — soft labia-majora/thigh crease on the body

- `make_vulva_bridge_refined.py`: crease `line_x=0.0245+0.003·sin((z−0.005)·85)`, width
  3.5 mm, inward +1.8 mm, outer bulge −0.6 mm; side 1.0/0.78; crease tone (−8.5/−10.5/−11.5%,
  +0.010 R); normals recomputed after deformation; band fit to deformed surface; combined
  82,900 verts / 164,625 tris. Pass 62/65 light; seam retouch x≈1036. WIP only.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-67.md`.

## Pass 69 — soft frontal chest refreshed on current mesh/material

- `female_chest_soft_scene.py` rebuilt from current chest scene (pass 61 material) + pass 12
  soft light; camera eye (0.040, 0.350, 0.440), target (0, 0.350, 0.140), lens 40, f/3.4;
  1400×1750, 192 spp. Replaced pass 33 in the best set.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-69.md`.

## Pass 71 — right 3/4 areola refreshed on current material

- `female_chest_scene.py`: eye (0.175, 0.350, 0.400), target (0.075, 0.355, 0.152),
  lens 62, f/3.4; current mesh/material. Alternate to pass 61; not in best set.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-71.md`.

## Pass 72 — 3/4 chest portrait refreshed on current material

- `female_chest_scene.py`: eye (0.175, 0.342, 0.405), target (0.025, 0.345, 0.140),
  lens 55, f/3.4; current mesh/material. Alternate; not in best set.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-72.md`.

## Pass 74 — wet folds/introitus macro

- `female_pelvis_scene.py`: eye (0.016, −0.148, 0.034), target (0, −0.058, 0.026), lens 66,
  f/16 DOF, 1200×1800; pass 57 material; grade exp 0.98, contrast 1.13, sat 1.04,
  vignette 0.28. Alternate detail; not in best set.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-74.md`.

## Pass 75 — portrait body-context (1200×1600)

- `female_body_fit_scene.py`: lens 72, eye (0.045, −0.272, 0.062), target (0, −0.055, 0.030),
  f/8, 1200×1600; refined body + fold + freckles. `retouch_body_seam_v4.py`: rows 360–1240,
  search x 830–920, seam median x≈872. WIP only.

See `docs/photoreal-anatomy-2026-12-16/photoreal-pass-75.md`.
