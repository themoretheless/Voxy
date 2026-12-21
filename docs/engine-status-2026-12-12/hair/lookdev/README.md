# Hair studio look-dev v3 — depth-of-field, lens honesty and reference board (task-202, round 36)

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader look-dev exercise, not a photoreal
> human-hair result; there is no photograph-reference validation, no perceptual score,
> and no claim of photorealism. Round-36 adds a **subject-aware depth-driven CoC DOF**
> on top of the round-35 portrait post, using a real 1x Depth32Float pass read back
> from the offscreen renderer; hair/focal-plane pixels are pinned sharp and are
> **byte-identical to round-35 v2**. Everything remains image-space post: no geometry,
> BSDF, lighting, HDRI or material change. Rubric and per-criterion status:
> [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

## What is new in v3 (round 36)

- **Depth-of-field: renderer depth investigation.** The offscreen `SceneRenderer` does
  not retain its MSAA depth attachment, but it exposes a single-sample `encode` pass
  with a caller-supplied `Depth32Float` target and `new_msaa4` keeps the single-sample
  pipelines. `hair_lookdev` therefore runs **one extra 1x depth pass per view** with the
  same renderer, geometry, camera, clear colour and draw set into a
  `RENDER_ATTACHMENT | COPY_SRC` depth target, copies it to a MAP_READ buffer
  (bytes_per_row padded to 256), and reconstructs linear view depth
  (`near 0.01 m`, `far 10 m`). See `dof/depth-*.jpg` and `dof/coc-*.jpg` for four
  representative frames (depth: near = bright; CoC: white = max blur).
- **Subject-aware CoC DOF** (image-space, after the render):
  `z_view = near*far/(far − d*(far−near))`; focus = camera target distance (the
  fitted hair/head plane); `rel = |z_view − focus| / z_view`;
  `CoC_px = max_coc * clamp((rel − deadzone)/(1 − deadzone), 0, 1)^falloff` with
  deadzone 0.2199999988079071, max CoC 9.0 px, falloff 1.2999999523162842,
  blur sigma 0.44999998807907104 px per CoC. Each pixel is blended from v2 toward a
  Gaussian-blurred copy by `coc/max_coc`. **Hair-mask pixels are pinned to CoC 0**
  and copied byte-for-byte from v2; non-hair in-focus face/eyes stay sharp inside the
  focus deadzone; far background, far non-hair subject (shoulder/neck) and near
  foreground are defocused by depth.
  Proof (v2→v3 over the 20 flat views, **pre-JPEG raw RGBA**): hair mean abs diff **0.0**/255,
  hair edge ratio **1.000**, hair HF ratio **1.000**;
  **JPEG caveat:** those exact values hold for the raw RGBA before JPEG encoding. The shipped q94
  JPEGs differ only by block-edge bleed at hair edges: 5.11% of hair-mask pixels differ, max 11/255,
  and 0 after eroding the mask by 8 px — interior identical. The DOF post still never blurs hair;
  the bleed is ordinary JPEG DCT blocking where a sharp hair edge meets a newly blurred background.
  background edge ratio **0.186**, HF ratio
  **0.216** (was already backdrop-blurred in v2); mean abs diff
  0.63/255. DOF stats: hair pixels blurred = **0**;
  pixels blurred mean 1604349/frame; far non-hair subject pixels blurred total
  324504; focus range 0.24–1.614 m.
- **Honest limits of the DOF**: it is a depth-driven image-space CoC blend after the
  render — not ray-traced lens bokeh, no aperture shape/cat-eye, no fake foreground
  occlusion, no change to the renderer's MSAA depth; the pipeline is v2 (backdrop
  layer blur + bloom/halation + tone) followed by the depth-CoC pass. It is *not*
  used to make hair detail soft: hair is pinned sharp.
- **Stubble / scalp**: rebuilt on the frozen task-201 scalpt-stubble sources; see the
  rubric for what changed in hairline/parting observations.
- **Face path** (verified active, unchanged from round 35, no new material edits):
  generated eyes — active: FemaleEyeSurface::new(..., directional=true) with generated meshes, generated sclera/iris mip textures and directional studio reflections; OFFLINE occlusion trace against the groom/face; legacy eye globes removed via partition_globes; complexion — active: female_complexion::atlas_for_parameters(&face_parameters) (parameter-aware atlas, same as interactive scene);
  brows/lashes — active: FaceFeatures brow/lash geometry is part of mesh_with_hair_ribbons() (already present in round-34 gallery/lookdev; unchanged); skin — female_material.wgsl with show_complexion=true, show_skin=false, surface_diffusion_enabled default; static rest-pose mesh path (same family as hair_gallery, plus generated eyes).
  Skin microdetail: existing parameter-aware complexion atlas already includes pores/makeup layers (FaceParameters defaults skin_pores=1.0, skin_makeup=1.0; atlas_for_parameters adds crease microheight); no new skin/eye material edits this round, no post-space pores/fake texture; generated eyes keep their lid/lining geometry and corneal highlights
- **No fake detail / no new material change**: no sharpening, cloning, texture
  synthesis, AI detail, post-space pores or copied photos; no HDRI, area lights, shadow
  pass, key/fill/rim rebalance or material-constant change this round (the lighting
  rig is the same fixed analytic key/rim/sky as rounds 34–35).

## What is here

- `frames/<preset>-<view>.jpg` — 50 **v3** studio frames, 1920x1080, 4x MSAA,
  JPEG quality 94, offscreen Metal with the frozen ribbon path + hair BSDF.
- `contact-sheet.jpg` — 10 presets × 5 views grid (v3).
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders (flat→v3 A/B).
- `ab-sheet.jpg` — flat vs v3 studio pairs (back, closeup).
- `v2/<preset>-<view>.jpg` — 20 round-35 v2 frames (same flat render, no depth DOF).
- `v2-v3-sheet.jpg` — round-35 v2 vs round-36 v3 pairs (back, closeup).
- `dof/{depth,coc}-<key>.jpg` — depth (near = bright) and CoC (bright = max blur) maps for
  braid-back, braid-closeup, curly-closeup, chignon-crown.
- `reference-boards/board-<style>.jpg` — four honest side-by-side reference boards
  (v3 render left, licensed Pexels photograph right, mismatch note printed).
- `references/` — the four Pexels JPEGs + `CREDITS.md` (authors, URLs, license, EXIF note).
- `metrics.json` — cameras, hair-mask stats, flat→v3 A/B, v2→v3 hair/background
  comparisons, per-frame DOF stats, depth proof, bloom/halation stats, determinism,
  post params, face-path record, whole-frame/reference stats.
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

`back` and `detail` are hair-only (mannequin body/head hidden); `side`, `crown`,
`closeup` include the head so hairline, face, skin and eye limitations are visible
honestly. No full-body framing. Cameras are fitted from rest-pose guide positions.

## A/B results (hair mask; descriptive, not perceptual scores)

- **flat → v3** over the 20 pairs: mean hair-mask luma shift **+0.14%**, edge
  ratio **1.076**, HF ratio **1.073** (grain + bloom + tone; no
  sharpening or added structure).
- **v2 → v3** over the same pairs: hair mean-luma change **+0.00%**, hair edge ratio
  **1.000**, hair HF ratio **1.000**, hair mean abs diff
  **0.0**/255 (DOF never touches hair); background mean abs diff
  0.63/255, background edge ratio 0.186, HF ratio
  0.216 (further defocus), plus far/near non-hair subject blur.
- **v2 background-layer DOF proof** (round 35): backdrop HF ratio 0.221, edge ratio 0.979.

Hair-mask diagnostics over the 50 v3 frames (Rec.709, 0..1):

- mean luma 0.179–0.407
- edge energy 0.0239–0.0598
- high-frequency energy 0.0170–0.0407
- 8x8 local contrast 0.0300–0.0644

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

## Best available face path (active, verified)

- Generated eyes: active: FemaleEyeSurface::new(..., directional=true) with generated meshes, generated sclera/iris mip textures and directional studio reflections; OFFLINE occlusion trace against the groom/face; legacy eye globes removed via partition_globes
- Complexion: active: female_complexion::atlas_for_parameters(&face_parameters) (parameter-aware atlas, same as interactive scene)
- Brows/lashes: active: FaceFeatures brow/lash geometry is part of mesh_with_hair_ribbons() (already present in round-34 gallery/lookdev; unchanged)
- Skin: female_material.wgsl with show_complexion=true, show_skin=false, surface_diffusion_enabled default; static rest-pose mesh path (same family as hair_gallery, plus generated eyes)
- Skin microdetail: existing parameter-aware complexion atlas already includes pores/makeup layers (FaceParameters defaults skin_pores=1.0, skin_makeup=1.0; atlas_for_parameters adds crease microheight); no new skin/eye material edits this round, no post-space pores/fake texture; generated eyes keep their lid/lining geometry and corneal highlights

## Determinism

First frame `braid-back` re-rendered at the end of the same process (generated eyes +
1x depth pass active): flat identical = **True**, v2 identical =
**True**, v3 studio identical = **True** (after one
warm-up pass). Deterministic post (fixed hash grain; no RNG/time). The Python tests
additionally re-run a small 480x270 subset twice in separate processes and compare
frame bytes (v3 frames, ab-flat and v2).

## Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
target/release/examples/hair_lookdev --self-test
python3 tools/render_hair_lookdev.py                  # full evidence run (sips needed for refs)
python3 tools/render_hair_lookdev.py --refresh-only   # rehash docs after edits
python3 tools/test_hair_lookdev.py                    # evidence/provenance/docs/determinism tests
```

## Provenance and scope

- `provenance.json` (`voxy.hair.lookdev.provenance.v1`) hashes 40 lookdev/ribbon/BSDF/face/stubble
  sources, 10 preset inputs, 5 reference/credits inputs and 114 outputs;
  includes git HEAD/branch, whole-tree status/diff hashes, binary hash, adapter and post config.
- **Filtering scope:** only anatomy/HDR WIP paths are filtered (454 entries; 0 anatomy/HDR
  remain in status). **23 non-hair external working-tree entries** remain in the
  whole-tree `status_sha256`/`tracked_diff_sha256`; those hashes are not hair-only. Round-34/35/36
  hair files — ribbon sources, stubble/scalp, lookdev, gallery tools/evidence and docs — are counted as hair.
  The whole-tree snapshot is captured at finalize time and may go stale after concurrent
  edits (`--refresh-only` refreshes it); per-file `sources`/`outputs` hashes are authoritative.
- Round-36 lookdev was built on the FROZEN task-201 scalp-stubble ribbon sources
  (hair_ribbons.rs 7bc0147d…, hair_ribbons.wgsl 02589574…,
  curves d9748599…, emit e54c2217…, follower 3a58e7a1…,
  hair_scalp.rs 45e2fea4…; docs/hair-ribbons.md ca96f7c6… — includes the
  task-195/199/202 studio look-dev addendum). The full 46-preset gallery rebuild is
  task-201's own evidence; this directory is the selected studio look-dev refresh.
- Evidence size: **30.36 MiB** (31,829,730 bytes; budget 30–36 MiB).
- Files are JPEG (frames quality 94; sheets 92; reference boards 91; DOF diagnostics 90)
  because low-amplitude grain makes lossless PNG much larger; the frames are rendered
  evidence, not lossless masters.

## Known limitations / gaps

- **Not photorealistic**; `docs/hair-photorealism.md` has the criterion-by-criterion
  status, observed defects and what would be required. Round-36 presentation cannot fix
  geometry/BSDF/groom/head limitations.
- **DOF is an image-space depth-CoC approximation**: one extra 1x depth pass read back,
  linear depth → CoC → blend toward a Gaussian-blurred copy; no ray-traced lens bokeh,
  no aperture/cat-eye shape, no fake foreground occlusion; the renderer does not
  retain its MSAA depth. Hair is pinned sharp; in-focus face/eyes sharp; far
  background/far subject/near foreground defocused.
- Bloom/halation are image-space approximations of light scatter, not measured lens
  flare/veiling glare; hair-weighted.
- No HDRI, area lights, shadow pass, key/fill/rim rebalance or material-constant
  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–35.
- Generated eyes/complexion path is active and verified, with existing pores/makeup
  layers in the parameter-aware atlas; no new skin/eye material edits or post-space
  pores were added. The head/skin remains a synthetic mannequin: waxy skin, sparse
  brows/lashes, no expression, uncanny face.
- Reference boards are qualitative, mismatched and unmatched in pose/lighting/colour;
  no perceptual similarity metric or user study was run.
- `back`/`detail` hide the body and `side`/`crown`/`closeup` crop tight: hair-focused
  look-dev views, not full-character beauty shots.
