# Hair studio look-dev v4 — macro hair closeups, depth-CoC DOF, skin microdetail check (task-205, round 37)

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader look-dev exercise, not a photoreal
> human-hair result; there is no photograph-reference validation, no perceptual score,
> and no claim of photorealism. Round 37 (v4) keeps the round-36 v3 post chain
> **unchanged** (portrait post + real-depth-CoC subject-aware DOF, hair pinned sharp),
> rebuilds on the frozen **task-204** sources (denser/varied stubble v2, tip/fringe
> polish) and adds **15 hair macro closeups** (5 presets x 3 views, 24 deg close lens,
> depth-CoC focus on hair). Round-36 v3 evidence is kept in `v3/`; `v3-v4-sheet.jpg`
> is a **JPEG-domain source-change before/after, not a post A/B**. Rubric and
> per-criterion status: [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

## What is new in v4 (round 37)

- **15 macro hair views** (1920x1080, 4x MSAA, 24 deg lens, depth-CoC focused on the
  hair plane; hair pinned sharp; cameras refit from the actual framed hair-subset
  bounds — bbox centre, whole subset inside the frame with margin — so no crop):
  - `macro-braid` — hair-only close-up of the plait / strand body (mid-strand arc
    region, 3/4 rear; braid shows the rope plait, waves/curls show strand bodies);
  - `macro-end` — hair-only close-up of the lowest tip cluster (arc >= 0.90) showing
    strand ends/tips (for `chignon` the ends are coiled in the bun, so it frames the bun);
  - `macro-part` — **head-included** close-up of the crown/parting/hairline so the
    scalp skin under the stubble is visible; hairline/temple stubble and the wide
    parting centres are judged here.
  - **DOF caveat for the hair-only macros**: `macro-braid`/`macro-end` are hair-only —
    their "background" is only the clear-colour gradient, so "background defocused" is
    not a meaningful backdrop claim there (the blurred pixels are the empty clear field).
    Only `macro-part` and the base views that include the head/backdrop have a real
    backdrop; in `macro-part` only 0–80 non-hair subject pixels (far crown/scalp rim)
    get CoC → the head/scalp is essentially sharp, not defocused.
  Macro presets: **braid, soft-waves, curly, chignon, wolf-cut** (5 x 3 = 15 new
  frames; the 50 existing base frames are kept → **65 frames**). Macro frames are
  saved at JPEG q86 (base q93) to keep the evidence within the raised budget (round-36 v3/ evidence was q94).
- **Task-204 frozen sources**: stubble v2 = 5,600 stubs in 1–3-stub follicle clusters
  from 12,000 candidates; deterministic jitter **±0.55 mm/axis primary (≈±0.78 mm radial)**
  and **±2.25 mm/axis mates (≈±3.18 mm radial)** + normal lift; length 1.2–6 mm, radius
  0.11–0.5 mm, tilt 5–55°, 1–4 segments; seam +3.4 (60 mm), **crown/whorl +2.8 smooth
  falloff 20–75 mm (≈0.84 at 55 mm)**, hairline +1.0; tamed tips (darker/less
  frosted/forked, trim 1.0–8.0%/1.2–11.7%, tip width ±19%) and finer fringe roots
  (short feather 0.26, cap 0.86). See `docs/hair-ribbons.md` Round-37 section for
  formulas, counts and honest before/after observations.
- **v3-before in `v3/` + `v3-v4-sheet.jpg`**: the round-36 v3 frames (task-201
  sources) are kept in `v3/` (20 flat views) and paired with the new v4 frames.
  Post parameters are identical between v3 and v4, and the v3 side exists only as
  q94 JPEG evidence, so this is a **JPEG-domain source-change comparison** (task-204
  geometry/pigment + JPEG encoding), **not** a post A/B and not a DOF proof.
- **Depth-CoC DOF unchanged** (round-36 chain): one extra single-sample 1x
  `Depth32Float` pass per view (same renderer/geometry/camera/clear/draws; the
  renderer does not retain its MSAA depth), copied to a MAP_READ buffer
  (256-byte-padded rows), linearised (near 0.01 m, far 10 m), focus = camera target
  distance, `CoC_px = 9*clamp((rel-0.22)/(1-0.22),0,1)^1.3`, v3 pixels blended
  toward a Gaussian-blurred copy (sigma 4.05 px) by coc/max_coc. **Hair-mask pixels
  are pinned to CoC 0 before JPEG encoding**; in-focus face/eyes stay sharp;
  far background, far non-hair subject and near foreground are defocused. All
  **65/65 frames** report `hair_pixels_blurred = 0`;
  mean blurred pixels 1497932/frame;
  338738 far/near non-hair subject pixels blurred in total;
  focus range 0.24–1.614 m; macro cameras
  0.271–0.721 m at 24 deg.
  **DOF caveat**: "background defocused" is meaningful only where a real backdrop exists
  (base views incl. the head/backdrop and `macro-part`); the hair-only macros
  (`macro-braid`, `macro-end`) only blur the empty clear-colour gradient field. In
  `macro-part` the blurred non-hair subject area is tiny (0–80 px at the far crown/scalp
  rim), so the head/scalp is essentially sharp.
- **DOF history / JPEG caveat (round 36)**: the raw-RGBA v2→v3 proof was hair
  mean-abs-diff 0.0/255 and hair edge/HF ratio 1.000 in every pair; shipped q94
  JPEGs showed only block-edge bleed at hair edges (5.11% hair-mask px differ, max
  11/255, 0 after eroding 8 px; interior identical). In v4 there is no v2-before
  pair; hair protection is structural (CoC pinned 0) and recorded per frame.
- **Skin microdetail investigation — verified already wired**: the body skin shader
  (`female_material.wgsl`, loaded via `female_eyes::MATERIAL_SHADER`) samples the
  atlas parameter half at `material_uv = uv + (0.5, 0)`: `parameters.r` = roughness
  (clamp 0.15–0.9, fed to `skin_area_highlight` GGX), `parameters.g` = oil/sebum
  coat, `parameters.b` = microheight (`0.5 + height/0.002`) sampled by
  `filtered_microheight(±x/±y)` and converted to a normal gradient. The
  parameter-aware `atlas_for_parameters` packs pore/makeup/roughness data into
  that half (defaults `skin_pores=1.0`, `skin_makeup=1.0`). So **pores/microheight/
  roughness data already reach the body shader — it is not tint-only**; no new
  wiring, material edit or post-space pores were added. The remaining mannequin
  look is atlas resolution + analytic BSDF, not a missing connection.
- **Best face path** (verified active, unchanged): generated eyes —
  active: FemaleEyeSurface::new(..., directional=true) with generated meshes, generated sclera/iris mip textures and directional studio reflections; OFFLINE occlusion trace against the groom/face; legacy eye globes removed via partition_globes; complexion — active: female_complexion::atlas_for_parameters(&face_parameters) (parameter-aware atlas, same as interactive scene);
  brows/lashes — active: FaceFeatures brow/lash geometry is part of mesh_with_hair_ribbons() (already present in round-34 gallery/lookdev; unchanged).
- **No new post parameters, no new material/lighting changes, no fake detail**:
  no sharpening, cloning, texture synthesis, AI detail, post-space pores or copied
  photos; no HDRI/area lights/shadows; lighting rig unchanged from rounds 34–36.

## What is here

- `frames/<preset>-<view>.jpg` — **65 v4 frames** (50 base + 15
   macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q93 (macro q86).
- `contact-sheet.jpg` — 10 presets x 5 base views (v4).
- `macro-contact-sheet.jpg` — 5 macro presets x 3 macro views (v4).
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;
  `ab-sheet.jpg` = flat vs v4 pairs (back, closeup).
- `v3/<preset>-<view>.jpg` — 20 round-36 v3 frames (task-201 sources, JPEG evidence);
  `v3-v4-sheet.jpg` = round-36 v3 vs round-37 v4 pairs (JPEG-domain source-change
  comparison; post unchanged).
- `dof/{depth,coc}-<key>.jpg` — depth (near = bright) and CoC (bright = max blur) maps
  for 6 keys: braid-closeup, chignon-crown, braid-macro-braid, soft-waves-macro-end, chignon-macro-part, wolf-cut-macro-part.
- `reference-boards/board-<style>.jpg` — four honest side-by-side reference boards
  (v4 render left, licensed Pexels photograph right, mismatch note printed).
- `references/` — four Pexels JPEGs + `CREDITS.md` (authors, URLs, license, EXIF note).
- `metrics.json` — per-frame cameras/DOF stats/hair-mask stats/flat→v4 A/B/v3→v4
  source-change comparison, macro aggregates, DOF proof, bloom/halation, determinism,
  post params, face path + skin verification, whole-frame/reference stats.
- `summary.json`, `provenance.json`, `README.md`, `logs/`.

## Presets and views

Presets: `braid`, `soft-waves`, `high-ponytail`, `bubble-ponytail`, `wolf-cut`, `chignon`, `bob`, `sleek-long`, `curly`, `ponytail-wrap`.

Base views (all 10 presets): `back` (hair-only, full hair from behind), `side`
(head profile close-up), `crown` (high-angle crown/hairline/parting, head),
`detail` (hair-only lower/braid detail), `closeup` (3/4 front head/hair, head).
`back`/`detail` are hair-only; `side`/`crown`/`closeup` include the head so
hairline, skin and eye limitations are visible honestly. No view frames the full body.

Macro views (braid, soft-waves, curly, chignon, wolf-cut only; 24 deg lens):
`macro-braid` (hair-only plait/strand body), `macro-end` (hair-only tip cluster),
`macro-part` (head-included crown/parting/hairline stubble + scalp).
Cameras are fitted from rest-pose strand samples (arc-aware for tips) or a tight
scalp box; macro-part includes the head/body, the other macros are hair-only.

## A/B and before/after results (descriptive, not perceptual scores)

- **flat → v4** over the 20 flat pairs: mean hair-mask luma shift **+0.12%**,
  edge ratio **1.075**, HF ratio **1.071** (grain + bloom + tone;
  no sharpening or added structure).
- **v3 → v4** (round-36 v3 JPEG evidence on task-201 sources vs round-37 v4 on task-204
  sources; **JPEG-domain source-change comparison, NOT a post A/B**): hair mean-luma
  change **+0.33%**, hair edge ratio **0.985**, HF ratio
  **0.995**, hair mean abs diff 4.79/255 (range
  1.98–7.52); background mean abs diff
  0.50/255, background edge ratio 1.729, HF ratio
  1.458. Deltas include task-204 geometry/pigment and JPEG differences;
  they are not evidence that v4 post is better.
- **DOF integrity**: 65/65 frames report 0 hair pixels blurred; 1497932
  pixels/frame blurred on average; 338738 far/near non-hair subject pixels;
  v2 backdrop-layer proof (round 35): HF ratio 0.221, edge 0.979.

Hair-mask diagnostics over the 65 v4 frames (Rec.709, 0..1):

- mean luma 0.179–0.405 (aggregate 0.263)
- edge energy 0.0241–0.0604 (aggregate 0.0394)
- high-frequency energy 0.0172–0.0411 (aggregate 0.0276)
- 8x8 local contrast 0.0303–0.0654 (aggregate 0.0450)
- macro frames: hair pixels mean 908904; mean luma 0.245; edge 0.0397; HF 0.0272

Reference statistics are whole-image (face/background/model included: mean luma
0.196–0.587, edge 0.0043–0.0084, HF 0.0018–0.0046, local contrast 0.0130–0.0184). They
are not directly comparable to hair-mask render stats; no perceptual metric or user
study was run.

## Reference board — licensed, not a calibrated match

| board | render frame | reference | author | source | license |
|---|---|---|---|---|---|
| braid | `braid-detail` | `references/braid-kelvin-garba-31473242.jpg` | Kelvin Garba | https://www.pexels.com/photo/elegant-braided-hairstyle-with-bead-adornments-31473242/ | Pexels License |
| soft-waves | `soft-waves-detail` | `references/waves-alexander-mass-31052908.jpg` | Alexander Mass | https://www.pexels.com/photo/elegant-blonde-hair-in-modern-indoor-setting-31052908/ | Pexels License |
| curly | `curly-closeup` | `references/curly-pietro-henricky-34244334.jpg` | Pietro Henricky | https://www.pexels.com/photo/stylish-portrait-of-a-woman-with-curly-hair-34244334/ | Pexels License |
| chignon | `chignon-crown` | `references/updo-abubakar-mamman-38552575.jpg` | abubakar mamman | https://www.pexels.com/fr-fr/photo/vue-de-dessus-d-une-femme-avec-un-chignon-naturel-38552575/ | Pexels License |

All four photos are from Pexels (Pexels License: free to use, attribution not required,
credited here); `references/CREDITS.md` has the full table, per-board mismatch notes,
the EXIF note (`www.renatocardosofotografo.com.br` inherited artist tag on the waves
file vs Pexels author Alexander Mass — informational only) and license notes. Pose,
lighting, lens, DOF, hair type, colour, styling and post differ in every pair; boards
are qualitative rubric prompts, **not** calibrated matches, similarity scores or
photorealism claims.

## Best available face path + skin microdetail verification

- Generated eyes: active: FemaleEyeSurface::new(..., directional=true) with generated meshes, generated sclera/iris mip textures and directional studio reflections; OFFLINE occlusion trace against the groom/face; legacy eye globes removed via partition_globes
- Complexion: active: female_complexion::atlas_for_parameters(&face_parameters) (parameter-aware atlas, same as interactive scene)
- Brows/lashes: active: FaceFeatures brow/lash geometry is part of mesh_with_hair_ribbons() (already present in round-34 gallery/lookdev; unchanged)
- Skin: female_material.wgsl with show_complexion=true, show_skin=false, surface_diffusion_enabled default; static rest-pose mesh path (same family as hair_gallery, plus generated eyes)
- **Skin microdetail verification**: verified ACTIVE in round 37 (not tint-only): female_material.wgsl (loaded via female_eyes::MATERIAL_SHADER) samples the atlas parameter half at material_uv = uv + (0.5,0): parameters.r = roughness (clamped 0.15..0.9, fed to skin_area_highlight GGX), parameters.g = oil/sebum coverage, parameters.b = microheight (0.5 + height/0.002) sampled by filtered_microheight(±x/±y) and converted to a normal gradient; atlas_for_parameters packs roughness/sebum/microheight in that half from FaceParameters (defaults skin_pores=1.0, skin_makeup=1.0). So pore/microheight/roughness data already reaches the body shader; no new wiring was needed and no material edits or post-space pores were added. Limits: atlas resolution + analytic skin BSDF; skin still reads as a smooth mannequin (criterion 6)

## Determinism

First frame `braid-back` re-rendered at the end of the same process (generated eyes +
1x depth pass active): flat identical = **True**, v4 studio identical =
**True** (after one warm-up pass). Deterministic post (fixed hash
grain; no RNG/time). The Python tests additionally re-run a small 480x270 subset
(braid+chignon; back, closeup + all 3 macro views) twice in separate processes and
compare every frame, flat A/B frame and depth/CoC diagnostic byte-for-byte.

## Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
target/release/examples/hair_lookdev --self-test
python3 tools/render_hair_lookdev.py                  # full evidence run (sips needed for refs)
python3 tools/render_hair_lookdev.py --refresh-only   # rehash docs after edits
python3 tools/test_hair_lookdev.py                    # manifest/docs/determinism tests
```

## Provenance and scope

- `provenance.json` (`voxy.hair.lookdev.provenance.v1`) hashes 41 lookdev/ribbon/BSDF/face/stubble
  sources, 10 preset inputs, 5 reference/credits inputs and 134 outputs;
  includes git HEAD/branch, whole-tree status/diff hashes, binary hash, adapter and post config.
- **Filtering scope:** only anatomy/HDR WIP paths are filtered (454 entries; 0 anatomy/HDR
  remain in status). **24 non-hair external working-tree entries** remain in the
  whole-tree `status_sha256`/`tracked_diff_sha256`; those hashes are not hair-only. Hair files —
  ribbon/stubble, lookdev, gallery tools/evidence and docs — are counted as hair. The
  whole-tree snapshot is captured at finalize time and may go stale after concurrent
  edits (`--refresh-only` refreshes it); per-file `sources`/`outputs` hashes are authoritative.
- Round-37 lookdev was built on the FROZEN task-204 sources (see provenance for hashes:
  hair_ribbons.rs 4bc5cc64…, hair_scalp.rs 207ad01b…,
  female_hair.rs 47d379c4…, hair_ribbons.wgsl 988d4ae8…,
  docs/hair-ribbons.md 7b988aad… — includes the round-36/37 lookdev addenda).
  The full 46-preset gallery rebuild is task-204's own evidence; this directory is the
  selected studio look-dev refresh.
- Evidence size: **35.32 MiB** (37,035,190 bytes; raised budget
  34–40 MiB, task-205 target <= ~40 MiB, prefer 34–38).
- Files are JPEG (base frames q93, macro frames q86, sheets q92, reference boards q91,
  DOF diagnostics q90) because low-amplitude grain makes lossless PNG much larger; the
  round-36 `v3/` evidence was q94, so the v3→v4 JPEG-domain comparison also includes
  this one-step quality change. Frames are rendered evidence, not lossless masters.

## Known limitations / gaps

- **Not photorealistic**; `docs/hair-photorealism.md` has the criterion-by-criterion
  status, observed macro/close-up defects and what would be required. Round-37
  presentation/macro framing cannot make the geometry, optics or head photographic.
- **DOF is an image-space depth-CoC approximation**: one extra 1x depth pass read back,
  linear depth → CoC → blend toward a Gaussian-blurred copy; no ray-traced lens bokeh,
  no aperture/cat-eye shape, no fake foreground occlusion; the renderer does not
  retain its MSAA depth. Hair is pinned sharp; in-focus face/eyes sharp; far
  background/far subject/near foreground defocused.
- Bloom/halation are image-space approximations of light scatter, not measured lens
  flare/veiling glare; hair-weighted. No HDRI, area lights, shadow pass or material
  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–36.
- **Macro views are honest close-ups, not a fix**: they make the stubble dashes,
  strand striping, pale/forked tips, fringe roots, scalp gaps, the still-visible pink
  scalp band with dashes over it, a pre-existing **dark crossing ribbon stroke** across
  the forehead/parting seam (`chignon-macro-part`, `braid-macro-part`, `chignon-crown`,
  also visible in `chignon-crown` base view) and mannequin skin easier to judge (see
  rubric). `macro-end` on chignon frames the tucked bun, not loose ends. `macro-braid`
  is a 24 deg close lens (0.271–0.721 m), not a true 1:1 macro.
  Stubble fills the parting instead of a clean smooth pink field, though a pink band
  is still visible with dashes over it; clusters read as short dark rootlets, not
  dense follicular emergence.
- Generated eyes/complexion path is active; pore/microheight/roughness data reaches
  the body shader (verified), but the head/skin still read as a synthetic mannequin
  (atlas resolution, analytic BSDF, no SSS/expression, sparse brows/lashes).
- Reference boards are qualitative, mismatched and unmatched in pose/lighting/colour;
  no perceptual similarity metric or user study was run.
