# Hair studio look-dev v5 — macro reference boards, post-polish evidence, honest rubric (task-208, round 38)

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader look-dev exercise, not a photoreal
> human-hair result; there is no photograph-reference validation, no perceptual score,
> and no claim of photorealism. Round 38 (v5) keeps the round-36/v4 post chain
> **unchanged** (portrait post + real-depth-CoC subject-aware DOF, hair pinned sharp),
> rebuilds on the frozen **task-207** sources (soft tapered tip alpha, braid/gathered
> 6-sub-fibre definition, a dark-crossing-stroke mitigation attempt, flyaway restraint —
> the braid/stroke/flyaway visual change is subtle, and the dark stroke was NOT visibly
> reduced; see the honest correction below), keeps
> the 15 macro views and adds **4 licensed Pexels close-up macro reference boards**
> (braid/plait, curly strands, hairline/parting roots, wavy ends) next to the 4 base
> style boards. Round-37 v4 evidence is kept in `v4/`; `v4-v5-sheet.jpg` is a
> **JPEG-domain source-change before/after, not a post A/B**. Rubric and per-criterion
> status: [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

## What is new in v5 (round 38)

- **4 new macro reference boards** (in addition to the 4 base style boards) using
  newly sourced, licensed **Pexels close-up photographs**:
  - `reference-boards/board-macro-braid.jpg` — `braid-macro-braid` vs Burak Evlivan,
    *Elegant Bridal Hairstyle with Pearl Accessories* (Pexels 29858713): close-up
    bridal plait with pearls against skin/wedding dress.
  - `reference-boards/board-macro-curly.jpg` — `curly-macro-braid` vs Eric QUINONES,
    *Close-up Portrait of Woman with Curly Hair* (Pexels 35721587): close-up portrait
    with defined dense curls.
  - `reference-boards/board-macro-part.jpg` — `chignon-macro-part` vs Vurzie Kim,
    *A Young Woman Having Her Hair Braided* (Pexels 15576674): close-up of hands
    braiding roots along a parted scalp.
  - `reference-boards/board-macro-end.jpg` — `soft-waves-macro-end` vs RDNE Stock
    project, *Gros plan détaillé de la texture des cheveux blonds ondulés sur un fond
    clair* (Pexels 6923472): close-up of wavy blonde hair with loose tips on a light
    backdrop.
  Each board has the v5 macro frame on the left, the close-up photograph on the
  right, credit captions and a printed **MISMATCH / NOT A CALIBRATED MATCH** note.
  All 8 references are licensed under the Pexels License (credited; see
  `references/CREDITS.md` for authors, titles, URLs, EXIF notes and per-board notes).
  The macro boards are **qualitative prompts, not calibrated matches**: different
  person, hair type, lighting, lens, depth of field and post in every pair; no
  perceptual/similarity score is computed.
- **Stubble v2 (unchanged from round 37, retuned in task-204)**: 5,600 stubs in
  1–3-stub follicle clusters from 12,000 candidates; tangent-plane jitter **±0.55 mm/axis
  primary (≈±0.78 mm radial)** and **±2.25 mm/axis mates (≈±3.18 mm radial)** + 0.04–0.38 mm
  normal lift; length 1.2–6 mm, radius 0.11–0.5 mm, tilt 5–55°, 1–4 segments; seam +3.4
  (60 mm); crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; hairline +1.0;
  2,157 scalp triangles / 0.03258 m² post ear/sideburn exclusion; 38,924 verts / 83,172
  indices ≈2.1% of ribbon verts. See `docs/hair-ribbons.md` for formulas/limits.
- **Task-207 frozen sources** (round-38 polish, all geometry/alpha/shading — no post
  change) — **honest result after verifier38 pixel checks**:
  - *Soft tapered tip alpha* (`1 − 0.85·smoothstep(0.90, 1.0, arc)`): **works** — ends
    fade into finer tapered translucent wisps and the stacked-tab look is softened; the
    trade-off is that visible ends **recede/soften**: hair-mask coverage drops
    soft-waves-macro-end 741,095→676,698 px (−8.7%) and braid-macro-end
    179,287→168,963 px (−5.8%), visible ends recede ~7% of frame height. Intentional
    end softening/cut-shorter effect — NOT "length unchanged".
  - *Braid/gathered 6 sub-fibres* (4→6): code change landed, but the visual change is
    **subtle / not clearly discernible at review scale** (v4→v5 hair mean abs diff
    0.97/255, 4.1% of hair-mask px differ by >8/255); the braid still reads as a
    **twisted ribbon bundle**.
  - *Dark crossing stroke*: mitigation **attempted** (seam width boost retired, seam
    exposure lift +0.55, seam root radius ×0.45), but the shipped v5 frames **do NOT show the claimed reduction**: dark core (<0.10 luma px) is at least as dark/wide
    as v4 — chignon-macro-part 3,572→4,367 (+22%), braid-macro-part 2,289→2,778
    (+21%), chignon-crown 470→526; broad dark area (<0.20) is slightly smaller
    (13,229→10,848; crown 3,640→2,477); the same angular dark polyline is present and
    braid v5 is visibly thicker/longer. True cause remains unconfirmed/open; the thick
    dark crossing arc stays an unresolved defect. No 3-way A/B evidence was checked in.
  - *Flyaway restraint*: code reduces input amplitude/direction (direction
    up·(0.55+0.45r)+side·(r−0.5)·0.65+back·(r−0.5)·0.45; amplitude 4–14 mm; release
    0.35–0.75; sideways curl 0.18; long-guide ×0.82; extra fly_long radius −0.12 /
    exposure −0.12 / visibility −0.10; displacement can reach ~1.38× amplitude), but
    the v5 visual change is **subtle** (v4→v5 hair mean abs diff 0.93/255, 1.49% px
    >8) and the **long straight criss-cross strips remain essentially unchanged**.
  See `docs/hair-ribbons.md` Round-38 section for formulas and the rubric for the
  conservative status.
- **v4-before in `v4/` + `v4-v5-sheet.jpg`**: the round-37 v4 frames (task-204
  sources, q93) are kept in `v4/` (20 flat views) and paired with the new v5 frames.
  Post parameters are identical between v4 and v5, and both sides are q93 JPEG for
  the base flat views, so this is a **JPEG-domain source-change comparison**
  (task-207 sources + JPEG), **not** a post A/B and not a DOF proof.
- **Depth-CoC DOF unchanged** (round-36 chain; DOF caveats kept): one extra
  single-sample 1x `Depth32Float` pass per view (same renderer/geometry/camera/
  clear/draws; the renderer does not retain its MSAA depth), copied to a MAP_READ
  buffer (256-byte-padded rows), linearised (near 0.01 m, far 10 m), focus = camera
  target distance, `CoC_px = 9*clamp((rel-0.22)/(1-0.22),0,1)^1.3`, v4 pixels
  blended toward a Gaussian-blurred copy (sigma 4.05 px) by coc/max_coc. Hair-mask
  pixels are pinned to CoC 0 before JPEG encoding; in-focus face/eyes stay sharp;
  far background, far non-hair subject and near foreground are defocused. All
  **65/65 frames** report `hair_pixels_blurred = 0`;
  mean blurred pixels 1499118/frame;
  358163 far/near non-hair subject pixels blurred in total;
  focus range 0.24–1.614 m; macro cameras
  0.271–0.721 m at 24 deg (bbox-refit).
  **DOF caveat**: "background defocused" is meaningful only where a real backdrop
  exists (base views incl. the head/backdrop and `macro-part`); the hair-only macros
  (`macro-braid`, `macro-end`) only blur the empty clear-colour gradient field. In
  `macro-part` the blurred non-hair subject area is tiny (0–149 px at the far
  crown/scalp rim), so the head/scalp is essentially sharp, not defocused.
- **DOF history / JPEG caveat (round 36)**: the raw-RGBA v2→v3 proof was hair
  mean-abs-diff 0.0/255 and hair edge/HF ratio 1.000 in every pair; shipped q94
  JPEGs showed only block-edge bleed at hair edges (5.11% hair-mask px differ, max
  11/255, 0 after eroding 8 px; interior identical). In v5 there is no v2 pair;
  hair protection is structural (CoC pinned 0) and recorded per frame.
- **No new post parameters, no new material/lighting changes, no fake detail**:
  no sharpening, cloning, texture synthesis, AI detail, post-space pores or copied
  photos; no HDRI/area lights/shadows; lighting rig unchanged from rounds 34–37.

## What is here

- `frames/<preset>-<view>.jpg` — **65 v5 frames** (50 base + 15
   macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q93 (macro q86).
- `contact-sheet.jpg` — 10 presets x 5 base views (v5);
  `macro-contact-sheet.jpg` — 5 macro presets x 3 macro views (v5).
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;
  `ab-sheet.jpg` = flat vs v5 pairs (back, closeup).
- `v4/<preset>-<view>.jpg` — 20 round-37 v4 frames (task-204 sources, q93);
  `v4-v5-sheet.jpg` = round-37 v4 vs round-38 v5 pairs (JPEG-domain source-change
  comparison; post unchanged).
- `dof/{depth,coc}-<key>.jpg` — depth (near = bright) and CoC (bright = max blur) maps
  for 6 keys: braid-closeup, chignon-crown, braid-macro-braid, soft-waves-macro-end, chignon-macro-part, wolf-cut-macro-part.
- `reference-boards/board-<style>.jpg` — **8 boards**: 4 base style boards (`braid`,
  `soft-waves`, `curly`, `chignon`) + 4 new macro close-up boards (`macro-braid`,
  `macro-curly`, `macro-part`, `macro-end`); v5 render left, licensed Pexels photo
  right, credit captions + printed mismatch note.
- `references/` — 8 Pexels JPEGs + `CREDITS.md` (authors, titles, URLs, license, EXIF
  notes, per-board mismatch notes).
- `metrics.json` — per-frame cameras/DOF stats/hair-mask stats/flat→v5 A/B/v4→v5
  source-change comparison, macro aggregates, reference records (base + macro), DOF
  proof, bloom/halation, determinism, post params, face path + skin verification.
- `summary.json`, `provenance.json`, `README.md`, `logs/`.

## Presets and views / reference mapping

Presets: `braid`, `soft-waves`, `high-ponytail`, `bubble-ponytail`, `wolf-cut`, `chignon`, `bob`, `sleek-long`, `curly`, `ponytail-wrap`.

Base views (10 presets): `back` (hair-only), `side` (head profile), `crown`
(high-angle crown/hairline/parting, head), `detail` (hair-only lower detail),
`closeup` (3/4 front head/hair). Macro views (braid, soft-waves, curly, chignon,
wolf-cut only): `macro-braid` (hair-only plait/strand body), `macro-end` (hair-only
tip cluster), `macro-part` (head-included crown/parting/hairline stubble + scalp).
Macro cameras are refit from the actual framed hair-subset bounds (bbox centre,
whole subset inside the frame with margin; 0.27–0.72 m, 24 deg).

Reference boards: base = style-level pairs (braid-detail, soft-waves-detail,
curly-closeup, chignon-crown); macro = close-up pairs (braid-macro-braid,
curly-macro-braid, chignon-macro-part, soft-waves-macro-end).

## A/B and before/after results (descriptive, not perceptual scores)

- **flat → v5** over the 20 flat pairs: mean hair-mask luma shift **+0.38%**,
  edge ratio **1.068**, HF ratio **1.064** (grain + bloom + tone;
  no sharpening or added structure).
- **v4 → v5** (round-37 v4 JPEG evidence on task-204 sources vs round-38 v5 on task-207
  sources; **JPEG-domain source-change comparison, NOT a post A/B**): hair mean-luma
  change **+0.03%**, hair edge ratio **0.998**, HF ratio
  **1.010**, hair mean abs diff 3.94/255 (range
  2.39–6.67); background mean abs diff
  0.48/255, background edge ratio 1.609, HF ratio
  1.384. Deltas include task-207 source/alpha/shading changes and JPEG
  differences; they are not evidence that v5 post is better.
- **DOF integrity**: 65/65 frames report 0 hair pixels blurred; 1499118
  pixels/frame blurred on average; 358163 far/near non-hair subject pixels;
  v2 backdrop-layer proof (round 35): HF ratio 0.221, edge 0.979.

Hair-mask diagnostics over the 65 v5 frames (Rec.709, 0..1):

- mean luma 0.179–0.406 (aggregate 0.264)
- edge energy 0.0243–0.0639 (aggregate 0.0403)
- high-frequency energy 0.0171–0.0435 (aggregate 0.0281)
- 8x8 local contrast 0.0307–0.0660 (aggregate 0.0455)
- macro frames: hair pixels mean 898808; mean luma 0.246; edge 0.0404; HF 0.0276

Reference whole-image statistics (face/background/model included, NOT directly comparable
to hair-mask render stats): mean luma 0.196–0.861; edge energy
0.0043–0.0142; high-frequency energy 0.0018–0.0085;
8x8 local contrast 0.0130–0.0269. The reference
photographs are much softer than the crisp ribbon renders; framing and masking differ.
No perceptual metric or user study was run.

## Reference boards — licensed photographs, NOT calibrated matches

### Base style boards (4)

| board | render frame | reference | author | source | license |
|---|---|---|---|---|---|
| braid | `braid-detail` | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | https://www.pexels.com/photo/elegant-braided-hairstyle-with-bead-adornments-31473242/ | Pexels License |
| soft-waves | `soft-waves-detail` | `waves-alexander-mass-31052908.jpg` | Alexander Mass | https://www.pexels.com/photo/elegant-blonde-hair-in-modern-indoor-setting-31052908/ | Pexels License |
| curly | `curly-closeup` | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | https://www.pexels.com/photo/stylish-portrait-of-a-woman-with-curly-hair-34244334/ | Pexels License |
| chignon | `chignon-crown` | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | https://www.pexels.com/fr-fr/photo/vue-de-dessus-d-une-femme-avec-un-chignon-naturel-38552575/ | Pexels License |

### NEW macro close-up boards (4, round 38)

| board | render frame | reference | author | source | license |
|---|---|---|---|---|---|
| macro-braid | `braid-macro-braid` | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | https://www.pexels.com/photo/elegant-bridal-hairstyle-with-pearl-accessories-29858713/ | Pexels License |
| macro-curly | `curly-macro-braid` | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | https://www.pexels.com/photo/close-up-portrait-of-woman-with-curly-hair-35721587/ | Pexels License |
| macro-part | `chignon-macro-part` | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | https://www.pexels.com/photo/a-young-woman-having-her-hair-braided-15576674/ | Pexels License |
| macro-end | `soft-waves-macro-end` | `waves-rdne-stock-project-6923472.jpg` | RDNE Stock project | https://www.pexels.com/fr-fr/photo/6923472/ | Pexels License |

All 8 photos are from Pexels (Pexels License: free to use, attribution not required,
credited here). `references/CREDITS.md` has the full table, per-board mismatch notes,
EXIF notes and license notes. The new macro boards explicitly say **not calibrated:**
**different person, hair type, lighting, lens, depth of field and post**. The macro
pairs are more comparable in framing (close-up hair detail) than the base boards,
but they are still qualitative rubric prompts — not calibrated matches, not a
similarity score, not perceptual validation, not evidence of photorealism. No
macro-reference photographs match the synthetic groom/preset exactly; the reference
for `macro-part` is a braiding-at-the-roots photo (hands, different hair/skin), and
`macro-curly` is a face-included portrait; mismatch notes say so on the boards.

## Best available face path + skin microdetail verification

- Generated eyes: active: FemaleEyeSurface::new(..., directional=true) with generated meshes, generated sclera/iris mip textures and directional studio reflections; OFFLINE occlusion trace against the groom/face; legacy eye globes removed via partition_globes
- Complexion: active: female_complexion::atlas_for_parameters(&face_parameters) (parameter-aware atlas, same as interactive scene)
- Brows/lashes: active: FaceFeatures brow/lash geometry is part of mesh_with_hair_ribbons() (already present in round-34 gallery/lookdev; unchanged)
- Skin: female_material.wgsl with show_complexion=true, show_skin=false, surface_diffusion_enabled default; static rest-pose mesh path (same family as hair_gallery, plus generated eyes)
- **Skin microdetail verification**: verified ACTIVE in round 37 (not tint-only): female_material.wgsl (loaded via female_eyes::MATERIAL_SHADER) samples the atlas parameter half at material_uv = uv + (0.5,0): parameters.r = roughness (clamped 0.15..0.9, fed to skin_area_highlight GGX), parameters.g = oil/sebum coverage, parameters.b = microheight (0.5 + height/0.002) sampled by filtered_microheight(±x/±y) and converted to a normal gradient; atlas_for_parameters packs roughness/sebum/microheight in that half from FaceParameters (defaults skin_pores=1.0, skin_makeup=1.0). So pore/microheight/roughness data already reaches the body shader; no new wiring was needed and no material edits or post-space pores were added. Limits: atlas resolution + analytic skin BSDF; skin still reads as a smooth mannequin (criterion 6)

## Determinism

First frame `braid-back` re-rendered at the end of the same process (generated eyes +
1x depth pass active): flat identical = **True**, v5 studio identical =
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
  sources, 10 preset inputs, 9 reference/credits inputs and 138 outputs;
  includes git HEAD/branch, whole-tree status/diff hashes, binary hash, adapter and post config.
- **Filtering scope:** only anatomy/HDR WIP paths are filtered (454 entries; 0 anatomy/HDR
  remain in status). **24 non-hair external working-tree entries** remain in the
  whole-tree `status_sha256`/`tracked_diff_sha256`; those hashes are not hair-only. Hair files —
  ribbon/stubble, lookdev, gallery tools/evidence and docs — are counted as hair. The
  whole-tree snapshot is captured at finalize time and may go stale after concurrent
  edits (`--refresh-only` refreshes it); per-file `sources`/`outputs` hashes are authoritative.
  `non_hair_external_entries` is a finalize-time snapshot; it may differ by ±1 from the
  current tree as external non-hair files change (verifier38 saw 23 recorded vs 24 current).
- Round-38 lookdev was built on the FROZEN task-207 sources (see provenance for hashes:
  hair_ribbons.rs 6244ab16…, hair_scalp.rs 207ad01b…,
  female_hair.rs 47d379c4…, hair_ribbons.wgsl c5c71dec…,
  docs/hair-ribbons.md f3780f93… — includes the round-36/37/38 lookdev addenda).
  The full 46-preset gallery rebuild is task-207's own evidence; this directory is the
  selected studio look-dev refresh.
- Evidence size: **36.94 MiB** (38,733,521 bytes; raised budget
  36–40 MiB, task-208 target <= ~40 MiB, prefer 36–39).
- Files are JPEG (base frames q93, macro frames q86, sheets q92, reference boards q91,
  DOF diagnostics q90) because low-amplitude grain makes lossless PNG much larger; the
  round-37 `v4/` evidence was q93, so the v4→v5 JPEG-domain comparison is q93-to-q93
  for base views. Frames are rendered evidence, not lossless masters.

## Known limitations / gaps

- **Not photorealistic**; `docs/hair-photorealism.md` has the criterion-by-criterion
  status, observed macro/close-up defects and what would be required. Round-38
  polish/presentation/macro framing cannot make the geometry, optics or head photographic.
- **DOF is an image-space depth-CoC approximation**: one extra 1x depth pass read back,
  linear depth → CoC → blend toward a Gaussian-blurred copy; no ray-traced lens bokeh,
  no aperture/cat-eye shape, no fake foreground occlusion; the renderer does not
  retain its MSAA depth. Hair is pinned sharp; in-focus face/eyes sharp; far
  background/far subject/near foreground defocused. Hair-only macros blur only the
  clear-colour gradient; macro-part head/scalp is essentially sharp (0–149 px).
- Bloom/halation are image-space approximations of light scatter, not measured lens
  flare/veiling glare; hair-weighted. No HDRI, area lights, shadow pass or material
  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–37.
- **Round-38 polish is modest and mixed**: the soft tip fade works but recedes/softens
  visible ends (coverage −8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends
  recede ~7% frame height); the 6-sub-fibre braid and flyaway restraint are code
  changes with a **subtle** visual effect at review scale (hair MAD 0.97 / 0.93 per
  255; 4.1% / 1.49% px >8), and the long straight criss-cross flyaway strips remain
  essentially unchanged; the dark crossing stroke was NOT visibly reduced (see §What
  is new and rubric).
- **Macro views are honest close-ups, not a fix**: they make the stubble dashes,
  strand striping, pale/forked tips, fringe roots, scalp gaps, the still-visible pink band
  of scalp with dashes over it, a pre-existing **dark crossing ribbon stroke** across
  the forehead/parting seam (mitigation attempted in round 38 but NOT visibly reduced:
  dark core at least as dark/wide as v4; the thick dark crossing arc remains an
  unresolved defect), and mannequin skin easier to judge (see rubric). `macro-end` on
  chignon frames the tucked bun, not loose ends. `macro-braid` is a 24 deg close lens
  (0.271–0.721 m), not a true 1:1 macro.
  The new macro reference photos still differ in person/lighting/lens/post; they are
  not calibrated matches and do not validate photorealism.
- Generated eyes/complexion path is active; pore/microheight/roughness data reaches
  the body shader (verified), but the head/skin still read as a synthetic mannequin
  (atlas resolution, analytic BSDF, no SSS/expression, sparse brows/lashes).
- Reference boards are qualitative and mismatched in pose/lighting/colour; no
  perceptual similarity metric or user study was run.
