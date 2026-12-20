# Hair studio portrait look-dev v2 + honest reference board (task-199, round 35)

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader look-dev exercise, not a photoreal
> human-hair result; there is no photograph-reference validation and no perceptual
> score. Round-35 adds **image-space** portrait presentation only (background-only
> DOF blur, hair-weighted linear bloom/halation, a new procedural backdrop, refined
> filmic tone/vignette/grain). It does not change hair geometry, BSDF, lighting,
> AO/self-shadow or physics and adds no hair detail. Acceptance rubric and
> per-criterion status: [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

## What is new in v2 (round 35)

- **Background-only portrait DOF**: the new procedural backdrop (warm key pool,
  cool rim falloff, soft floor/horizon, out-of-focus studio practical discs) is
  Gaussian-blurred (sigma 7 px at 1920x1080) as a *background layer only*, then
  bilinearly upsampled. Subject/hair pixels are **never** spatially filtered —
  the flat-grey coverage mask composites the sharp subject over the blurred
  background. The renderer depth buffer is not read back, so there is no
  subject-side DOF/bokeh (no fake blur of hair detail).
  DOF proof (same backdrop layer, sharp vs blurred): HF energy ratio **0.221**
  (sharp 0.000008 → blurred 0.000002),
  edge ratio 0.979 (gradient-dominated); subject blur sigma = 0.0.
- **Bloom + halation** (linear light, hair-weighted): hair-partition highlights feed a
  soft-knee threshold at 0.14 linear (knee 0.12, sigma 5.0 px,
  strength 0.40); non-hair subject highlights (skin/eyes) use the higher
  0.60 threshold so the face does not wash out. A wider warm
  halation blur (sigma 12.0 px, threshold 0.11, tint
  1.00/0.70/0.52, strength 0.06) is added.
  Both are additive and bounded per channel by `max_added` = 0.40 linear, then the filmic
  shoulder/clamp. They cannot add strands or real detail.
- **Improved studio backdrop**: warm-to-cool vertical gradient, overhead warm key pool,
  cool lower-right rim, soft floor band + reflected floor pool, seven sharp-edged
  studio practical discs that become bokeh after the background blur.
- **Refined filmic tone/vignette/grain**: exposure 1.10, contrast 1.07 around
  0.18, saturation 1.05, shoulder 0.11, warm balance
  1.02/1.00/0.985, vignette 0.27, deterministic uniform
  grain 2.0/255 (seed 1592594996).
- **Before/after**: round-34 studio post (v1) is reproduced unchanged and applied to
  the **current** flat render (with generated eyes + task-198 ribbons) for the 20
  flat views (`v1/`), then compared in `v1-v2-sheet.jpg` and `v2_vs_v1` metrics; the
  same untouched flat render is the baseline for both (`ab-flat/`, `ab-sheet.jpg`).
  `v1-v2` therefore isolates the post change only. The actual round-34 evidence
  (committed in the round-34 review) used legacy globe eyes and task-196 ribbons;
  round-34 lookdev did NOT have generated eyes — only round-35 does.
- **Best available face path active**: generated eyes (`FemaleEyeSurface`, generated
  meshes + sclera/iris mip textures, directional studio reflections, OFFLINE
  occlusion trace, legacy eye globes removed), parameter-aware complexion atlas
  (`atlas_for_parameters`), brows/lashes from FaceFeatures (already in the ribbon
  mesh). Round-34 lookdev used legacy globe material + static atlas; v2 wires the
  generated eyes + parameter-aware atlas into `hair_lookdev` (see `best_face_path`).
- **Lighting/BSDF unchanged**: no HDRI, area lights, shadows, key/fill/rim
  rebalance or material-constant change — this task is image-space presentation
  only; the default gallery and renderer are untouched.

## What is here

- `frames/<preset>-<view>.jpg` — 50 **v2** studio frames, 1920x1080, 4x MSAA,
  JPEG quality 93, offscreen Metal with the frozen ribbon path and hair BSDF.
- `contact-sheet.jpg` — 10 presets x 5 views grid (v2).
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders.
- `ab-sheet.jpg` — flat vs v2 studio pairs (back, closeup).
- `v1/<preset>-<view>.jpg` — 20 round-34 studio-post frames (same flat render).
- `v1-v2-sheet.jpg` — round-34 v1 vs round-35 v2 pairs (back, closeup).
- `reference-boards/board-<style>.jpg` — four honest side-by-side reference boards
  (v2 render left, licensed Pexels photograph right, mismatch note printed).
- `references/` — the four Pexels JPEGs + `CREDITS.md` (authors, URLs, license,
  EXIF note for the waves photo, per-board mismatch notes).
- `metrics.json` — cameras, hair-mask stats, flat→v2 A/B, v1→v2 hair/background
  comparisons, DOF proof, bloom/halation stats, whole-frame/reference stats,
  determinism, post params, best-face-path record.
- `summary.json`, `provenance.json`, `README.md`, `logs/`.

## Presets and views

Presets: `braid`, `soft-waves`, `high-ponytail`, `bubble-ponytail`, `wolf-cut`, `chignon`, `bob`, `sleek-long`, `curly`, `ponytail-wrap`.

| view | framing | body/head in frame |
|---|---|---|
| `back` | full hair from behind, hair-only studio frame | no (hair only) |
| `side` | tight profile head/hair close-up | yes (head + generated eyes, no torso) |
| `crown` | high-angle crown/hairline/parting close-up | yes (head top/forehead, generated eyes) |
| `detail` | close 3/4-back on the braid/ponytail/lower hair | no (hair only) |
| `closeup` | 3/4 front head/hair close-up | yes (head/neck + generated eyes) |

`back` and `detail` are hair-only (the mannequin body/head is hidden) so the frame
is about the hair; `side`, `crown` and `closeup` include the head (and generated
eyes) so hairline, face, skin and eye limitations are visible honestly. No
full-body framing is used. Cameras are fitted from rest-pose guide positions.

## Image-space pipeline (exact scope)

Input = untouched flat-grey render (clear 0.11/0.12/0.14 linear). Order:
1. linear-light exposure/balance; hair-weighted highlight maps (bloom scalar/colour,
   halation scalar) at half resolution; Gaussian blur (bloom sigma 5, halation 12);
   additive bounded glow added to the subject's linear light;
2. refined filmic tone/contrast/saturation/shoulder; sRGB encode;
3. composite over the blurred procedural studio backdrop using the soft flat-grey
   coverage mask (anti-aliased edges blend);
4. soft lens vignette and deterministic uniform grain over the whole frame.

No sharpening, cloning, texture synthesis, AI upscaling, added strands/hair detail,
depth-buffer readback, subject-side DOF, HDRI, area lights, shadow pass, or geometry/
shading change. The render/lighting rig is identical to round 34.

## A/B results (hair mask; descriptive, not perceptual scores)

- **flat → v2** over the 20 pairs: mean hair-mask luma shift
  **+0.14%** (range -7.16%..+6.23%), edge-energy ratio
  **1.077**, high-frequency-energy ratio **1.074**
  (uniform grain + subtle bloom; no sharpening or added structure).
- **v1 → v2** over the same pairs: hair-mask mean-luma change **+1.26%**,
  hair edge ratio **1.005**, hair HF ratio **1.004**
  → hair detail is preserved (DOF never filters subject pixels). Background pixels
  change (mean abs diff **4.66**/255; new blurred backdrop,
  edge ratio 1.002, HF ratio 1.000).
- **Bloom/halation**: 50/50 frames have highlight pixels
  above threshold (sum 2627277); mean added 0.80/255,
  maximum added 42.6/255 (bounded by max_added).

Hair-mask diagnostics over the 50 v2 frames (Rec.709, 0..1):

- mean luma 0.179–0.407
- edge energy 0.0236–0.0587
- high-frequency energy 0.0168–0.0399
- 8x8 local contrast 0.0294–0.0619

Reference statistics are whole-image (face/background/model included: mean luma
0.196–0.587, edge 0.0043–0.0084, HF 0.0018–0.0046, local contrast 0.0130–0.0184).
They are not directly comparable to hair-mask render stats and no perceptual
metric or user study was run.

## Reference board — licensed, not a calibrated match

| board | render frame | reference | author | source | license |
|---|---|---|---|---|---|
| braid | `braid-detail` | `references/braid-kelvin-garba-31473242.jpg` | Kelvin Garba | https://www.pexels.com/photo/elegant-braided-hairstyle-with-bead-adornments-31473242/ | Pexels License |
| soft-waves | `soft-waves-detail` | `references/waves-alexander-mass-31052908.jpg` | Alexander Mass | https://www.pexels.com/photo/elegant-blonde-hair-in-modern-indoor-setting-31052908/ | Pexels License |
| curly | `curly-closeup` | `references/curly-pietro-henricky-34244334.jpg` | Pietro Henricky | https://www.pexels.com/photo/stylish-portrait-of-a-woman-with-curly-hair-34244334/ | Pexels License |
| chignon | `chignon-crown` | `references/updo-abubakar-mamman-38552575.jpg` | abubakar mamman | https://www.pexels.com/fr-fr/photo/vue-de-dessus-d-une-femme-avec-un-chignon-naturel-38552575/ | Pexels License |

All four photos are from Pexels (Pexels License: free to use, attribution not
required, credited here); `references/CREDITS.md` has the full table, per-board
mismatch notes, the EXIF note (`www.renatocardosofotografo.com.br` inherited artist
tag on the waves file vs Pexels author Alexander Mass — informational only) and
license notes. Pose, lighting, lens, DOF, hair type, colour, styling and post
differ in every pair; the boards are qualitative rubric prompts, **not** a
calibrated match, similarity score or photorealism claim.

## Best available face path (active)

- Generated eyes: active: FemaleEyeSurface::new(..., directional=true) with generated meshes, generated sclera/iris mip textures and directional studio reflections; OFFLINE occlusion trace against the groom/face; legacy eye globes removed via partition_globes
- Complexion: active: female_complexion::atlas_for_parameters(&face_parameters) (parameter-aware atlas, same as interactive scene)
- Brows/lashes: active: FaceFeatures brow/lash geometry is part of mesh_with_hair_ribbons() (already present in round-34 gallery/lookdev; unchanged)
- Skin: female_material.wgsl with show_complexion=true, show_skin=false, surface_diffusion_enabled default; static rest-pose mesh path (same family as hair_gallery, plus generated eyes)

## Determinism

First frame `braid-back` re-rendered at the end of the same process (with generated
eyes active): flat identical = **True**, v1 identical = **True**,
v2 studio identical = **True** (after one warm-up pass).
Deterministic post (fixed hash grain; no RNG/time). The Python tests additionally
re-run a small 480x270 subset twice in separate processes and compare frame bytes
(frames, ab-flat and v1).

## Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
target/release/examples/hair_lookdev --self-test
python3 tools/render_hair_lookdev.py                  # full evidence run (sips needed for refs)
python3 tools/render_hair_lookdev.py --refresh-only   # rehash docs after edits
python3 tools/test_hair_lookdev.py                    # evidence/provenance/docs/determinism tests
```

## Provenance and scope

- `provenance.json` (`voxy.hair.lookdev.provenance.v1`) hashes 38 lookdev/ribbon/BSDF/face
  sources, 10 preset inputs, 5 reference/credits inputs and 106 outputs;
  includes git HEAD/branch, whole-tree status/diff hashes, binary hash, adapter and post config.
- **Filtering scope:** only anatomy/HDR WIP paths are filtered (454 entries; 0 anatomy/HDR
  remain in status). **24 non-hair external working-tree entries** remain in the
  whole-tree `status_sha256`/`tracked_diff_sha256`; those hashes are not hair-only. Round-34/35
  hair files — ribbon sources, lookdev, gallery tools/evidence and docs — are counted as hair.
  The whole-tree snapshot is captured at finalize time and may go stale after concurrent
  edits (`--refresh-only` refreshes it); per-file `sources`/`outputs` hashes are authoritative.
- Round-35 lookdev was built on the FROZEN task-198 ribbon sources
  (hair_ribbons.rs 73a2d46c…, hair_ribbons.wgsl 02589574…,
  curves d9748599…, emit e54c2217…, follower 3a58e7a1…;
  docs/hair-ribbons.md fadc5aaa… — includes the task-195/199 studio look-dev addendum).
  The full 46-preset gallery rebuild is task-198's own evidence; this directory is the
  selected studio look-dev refresh.
- Evidence size: **29.33 MiB** (30,757,505 bytes; budget 20–30 MiB).
- Files are JPEG (frames quality 93; sheets 92; reference boards 91) because low-amplitude
  grain makes lossless PNG much larger; the frames are rendered evidence, not lossless masters.

## Known limitations / gaps

- **Not photorealistic**; `docs/hair-photorealism.md` has the criterion-by-criterion
  status, observed defects and what would be required. Round-35 post is presentation
  only and cannot fix geometry/BSDF/groom/head limitations.
- DOF is background-layer only: no depth-buffer readback, no subject-side defocus/
  bokeh, no foreground blur; hair/face pixels are not spatially filtered.
- Bloom/halation are image-space approximations of light scatter, not measured lens
  flare/veiling glare; they are hair-weighted (lower threshold on hair than skin/eyes).
- No HDRI, area lights, shadow pass, key/fill/rim rebalance or material-constant
  change in this task; lighting rig is the same fixed analytic key/rim/sky as round 34.
- Generated eyes/complexion path is active (see above), but the head/skin remains a
  synthetic mannequin: waxy skin, sparse brows/lashes, no expression, uncanny face.
- Reference boards are qualitative, mismatched and unmatched in pose/lighting/colour;
  no perceptual similarity metric or user study was run.
- `back`/`detail` hide the body and `side`/`crown`/`closeup` crop tight, so these are
  hair-focused look-dev views, not full-character beauty shots.
