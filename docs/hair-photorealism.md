# Hair photorealism: honest acceptance rubric, current status and reference board

**Status (round 36, task-202; look-dev v3, after task-201 scalp stubble): the current
hair result is still stylised studio look-dev on a synthetic mannequin, NOT photorealistic.** It is not a photoreal human-hair render, no photograph-reference
validation has been performed, and all presentation work is **image-space post**:
it does not change hair geometry, BSDF, lighting, AO/self-shadow or physics and adds
no hair detail. Round 36 adds a real-depth-driven **subject-aware circle-of-confusion
DOF** (the first DOF that touches non-hair subject pixels), on top of the round-35
portrait post; task-201 adds dedicated scalp/follicle **stubble geometry**. The plan
remains to stop calling this work "photoreal" — historical preset/section names are
kept for continuity only.

Evidence: [`docs/engine-status-2026-12-12/hair/lookdev/`](engine-status-2026-12-12/hair/lookdev/README.md)
(50 v3 studio frames = 10 presets × 5 hair-focused views at 1920×1080 4× MSAA on Metal,
20 flat-grey A/B captures, 20 round-35 v2 before-frames, flat-vs-v3 and v2-vs-v3
sheets, depth/CoC diagnostics, 4 reference boards, metrics/provenance/logs;
**30.36 MiB**, 40 sources / 114 outputs). Reference photos and credits:
`.../lookdev/references/CREDITS.md`.

## 1. How to read this rubric

Each criterion is marked with a blunt status and the concrete defect visible in the
committed frames. "Not met" means the criterion is a visible obstacle to reading the
image as a photograph; "partial" means some mechanism exists (e.g. analytic
self-shadow, multi-filament ribbon shading, scalp stubble geometry, depth-CoC DOF)
but is far from a photographic match. No perceptual similarity metric, user study or
calibrated capture was run, so there is **no perceptual score** here and none should
be inferred from the descriptive diagnostics in §4.

Round-36 presentation layers, all image-space and all **not** evidence of realism:
the round-35 portrait chain (new procedural backdrop/floor/practical discs blurred as
a background layer, hair-weighted linear bloom + warm halation, refined filmic
tone/contrast/saturation, vignette, deterministic 2/255 grain) **plus** round-36
subject-aware depth-of-field:

- **Depth source (investigated and feasible).** The offscreen `SceneRenderer` does
  not retain its MSAA depth attachment, but `new_msaa4` keeps the single-sample
  pipelines and `SceneRenderer::encode` accepts a caller-supplied `Depth32Float`
  target. `hair_lookdev` runs **one extra 1x depth pass per view** with the same
  renderer, geometry, camera, clear colour and draw set into a
  `RENDER_ATTACHMENT | COPY_SRC` depth target, copies it to a `MAP_READ` buffer
  (256-byte padded rows) and reconstructs linear view depth (near 0.01 m, far 10 m).
  See `dof/depth-*.jpg` (near = bright) and `dof/coc-*.jpg` (white = max blur) for
  braid-back, braid-closeup, curly-closeup, chignon-crown.
- **CoC model**: `z_view = near·far/(far − d·(far−near))`; focus = camera target
  distance (fitted hair/head plane); `rel = |z_view − focus| / z_view`;
  `CoC_px = 9·clamp((rel − 0.22)/(1 − 0.22), 0, 1)^1.3`; each v2 pixel is blended
  toward a Gaussian-blurred copy (sigma 4.05 px) by `coc/max_coc`. **Hair-mask pixels
  are pinned to CoC 0 and copied byte-for-byte from v2 before JPEG encoding**;
  non-hair in-focus face/eyes stay sharp inside the focus deadzone; far background,
  far non-hair subject (shoulder/neck) and near foreground are defocused by depth.
  Proof (v2→v3 over the 20 flat views, **pre-JPEG raw RGBA**): hair mean-abs-diff
  **0.0/255** in every pair, hair edge and HF ratios **1.000** in every pair;
  background edge ratio 0.114–0.281, HF ratio 0.126–0.331, mean abs diff 0.47–0.88/255;
  0 hair pixels blurred, ~1.60 M pixels/frame blurred, 324,504 out-of-focus non-hair
  subject pixels in total (shoulders/neck in head views). **JPEG caveat:** the
  byte-identical hair claim holds before JPEG encoding; the shipped q94 JPEGs show
  only block-edge bleed at hair edges (5.11% of hair-mask pixels differ, max 11/255,
  0 after eroding 8 px; interior identical) — ordinary DCT blocking where a sharp
  hair edge meets a newly blurred background, not DOF blur on hair. The v2
  background-layer blur proof is unchanged (HF ratio 0.221, edge 0.979).
- **Honest limits of the DOF**: this is a depth-driven **image-space CoC blend after
  the render**, not ray-traced lens bokeh: no aperture/cat-eye shape, no fake
  foreground occlusion, no change to the renderer's MSAA depth (the extra 1x pass is
  the depth source), no physically modelled circle-of-confusion from a lens/aperture.
  It is *not* used to make hair detail soft: hair is pinned sharp.

There is no sharpening, cloning, texture synthesis, AI detail, post-space pores,
HDRI, area-light/shadow pass, lighting rebalance or material-constant change. The
studio presentation cannot make the geometry, optics or head photographic; flat-grey
and round-35 v2 A/B captures (`ab-flat/`, `v2/`, `ab-sheet.jpg`, `v2-v3-sheet.jpg`)
keep what the presentation adds separate from the render.

## 2. Acceptance rubric — current status (round 36)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-36 look-dev frames | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — improved, still not met** | Task-198 adds multi-filament ribbon shading (2–4 sub-filament lobes, thin gaps/edge breakup, per-filament tint/exposure/tangent variation); the braid and wave bodies read as bundled strands with visible striations rather than single smooth tubes. This is shading on flat strips along ~450–500 guides (48/60 followers), not extra geometry: gaps are painted, not real fibre separation; at close-up the bundle still reads as regular parallel bands/painted stripes, tips still look frosted/forked rather than split fibres, and there is no per-fibre silhouette at the edge. Task-201's scalp stubble adds short rootlet strips at the scalp (see criterion 2) but not general strand detail. | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, fibre-level anti-aliasing and LOD; order-of-magnitude more groom detail and budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — improved, still not met** | Task-201 adds 3,400 deterministic short scalp/follicle stubble stubs (1.5–5 mm, 1–3 segments, base radius 0.15–0.45 mm, 10–40° off scalp normal, dark preset-derived pigment, tapered tip; attached to the nearest guide root so they follow the posed scalp; 20,458 verts / 40,974 indices ≈ 1–2% of ribbon verts; no extra pass/texture; included in LOD partitions). In the `crown` views the widest parting centres (`chignon-crown`, `bubble-ponytail-crown`) are **no longer clean bright smooth pink**: they are covered by visible short dark rootlets/stubble, and hairline/temple stubble is visible, without a solid dark cap. But the stubble is sparse — skin remains visible between/around the short dashes, the centre reads as evenly spaced rootlet dashes rather than dense irregular follicular emergence, crown/whorl stubble is mostly hidden, crown patches remain (`sleek-long`, `bubble-ponytail`), fringe roots are still dense/chunky (`wolf-cut`, `bob`), some crown wisps read pale against brown hair, and the hairline silhouette is still too circular. | Groomed hairline with irregular density/angle, dedicated baby-hair cards/strands, real scalp/parting solution (dense follicles, root emergence, soft shadow), calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — weak** | Task-196 adds 1–3 thin low-opacity flyaway wisps per guide where `flyaways`/`frizz` > 0; the silhouette still reads as a clean smooth mass with a few delicate loops. No frizz cloud, no light-catching translucent strays; flyaways are the same ribbon shader, and at the ends the staggered/split-looking tips read as pale, frosted, forked ribbons (`soft-waves-detail`, `curly-detail`) rather than split ends with individual fibres. Bloom/halation is image-space light scatter and does not create wisps. | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — approximate** | AO + analytic directional self-shadow + two-lobe dual scattering are baked into vertex `color.a`/the analytic BSDF: the braid has dark interstices and a soft sheen, but shadows read as painted darkening; rim/back light is a broad analytic glow, not thin light through individual fibres; no ray-traced self-shadow, no real multiple scattering, no soft shadow of hair on forehead/neck, no translucency through wisp tips. Round-35 bloom/halation is an additive highlight glow, not physically transported light; depth-CoC DOF is focus, not light transport. | Ray-traced/deep shadowing, proper multiple-scattering model, transmission through thin fibres, contact shadows/AO coupled to the actual groom and lights. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial** | The BSDF has pigment/melanin absorption, two specular lobes and per-fibre variation; task-198 adds per-filament tint/exposure variation, task-196's root-exposure-lift brightens dark roots, and task-201 stubble uses dark preset-derived pigment with root exposure; the palette is recognisable. But highlights are still broad smooth bands, `soft-waves` ends fade to a pale washed-out grey-blonde, `salt-and-pepper` reads as speckled noise, dark hair loses internal detail and several presets share a plastic sheen; no visible cuticle flake/roughness breakup. Bloom is image-space glow, not improved hair optics; stubble is uniformly dark and visually similar across presets. | Per-fibre pigment and highlight variation, more accurate cuticle/melanin optics, calibrated tone-mapping/colour management, reference-matched colour/lighting, highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved** | The best available generated-eye path is active: `FemaleEyeSurface` generated meshes + generated sclera/iris mip textures with directional studio reflections, offline occlusion, generated eye geometry replacing legacy globes; complexion uses parameter-aware `atlas_for_parameters` (which already carries pores/makeup layers, defaults skin_pores=1.0, skin_makeup=1.0); brows/lashes are the FaceFeatures geometry. `closeup`/`crown`/`side` show detailed irises, pupils and corneal highlights instead of flat globes. No new skin/eye material edits or post-space pores were added this round. The head is still a synthetic mannequin: waxy, overly smooth skin with seams/blotches, sparse brows/lashes, simple mouth/expression, uncanny proportions; the out-of-focus shoulder/neck blur (new in v3) does not change that. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — presentation improved (image-space only)** | Round-36 adds **real depth-driven subject-aware CoC DOF** (one extra 1x Depth32Float pass read back; hair pinned sharp, in-focus face/eyes sharp; far background, far non-hair subject and near foreground defocused): v2→v3 hair mean abs diff 0.0/255, hair edge/HF 1.000; background HF ratio 0.126–0.331; 0 hair pixels blurred, 324,504 non-hair subject pixels blurred. Round-35's portrait chain adds the floor/pool/bokeh backdrop, hair-weighted bloom/halation (bounded; 50/50 frames have highlights), refined tone/vignette/grain. Still missing: ray-traced lens bokeh/aperture shape, real HDRI/area lights, shadows cast on skin/backdrop, bounce, measured veiling glare; the depth-CoC is an image-space approximation after the render (explicit 1x pass because the renderer does not retain MSAA depth); backdrop is procedural; grain is uniform. Presentation cannot make the geometry/physics photographic. | Real studio HDRI/area-light rig with soft shadows and bounce, real lens model with aperture/DOF/bokeh, matched backdrop, calibrated exposure/tone-mapping; keep post clearly separated from render evidence. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met (not attempted as a match)** | The four reference boards pair a v3 render with a Pexels photo of a *different* person, hair type, length, colour, pose, lighting, lens and background (see §3 and `references/CREDITS.md`). They are qualitative prompts, explicitly **not a calibrated match**, with no perceptual/similarity score. Nobody has rated these images as photorealistic; this document asserts the opposite. | Matched-capability captures (same style/pose/colour/lighting/lens), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render); iteration against measured gaps. |

**Bottom line: 0 of 8 criteria are met.** Round 36 moves two criteria within their
"partial" band without crossing a threshold: **hairline/parting/scalp** is clearly
improved (task-201 stubble now covers the widest parting centres with short dark
rootlets — no longer a clean pink patch — but it is sparse, skin remains visible
between stubs, the centre reads as regular short dashes rather than dense follicular
emergence, crown/whorl stubble is mostly hidden, crown patches and dense fringe roots
remain); **composition/lighting/DOF** is improved because the DOF is now
**subject-aware and depth-driven** (real 1x depth readback; hair pinned byte-identical
to v2; in-focus face/eyes sharp; far background/far subject/near foreground
defocused), though it remains an image-space CoC approximation without ray-traced
lens bokeh or HDRI/area lights. **Strand detail** remains partial (multi-filament
shading; no fibre-level geometry/silhouette). **Head/skin/eyes** remains not met
(generated eyes improved; mannequin skin). Shadow/translucency and colour remain
partial; flyaways weak; reference match not attempted. The verdict is unchanged:
**stylised look-dev on a synthetic mannequin, not photorealism.**

## 3. Reference board — licensed photographs, qualitative only

The four boards are in `.../lookdev/reference-boards/` (built from the v3 frames).
Each board has the studio render on the left, the licensed photograph on the right,
captions naming both, and a printed mismatch note. Originals, license and per-board
notes: `.../lookdev/references/CREDITS.md`.

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon with short dark parting stubble in studio light; different texture/pose/colour. |

All four are covered by the [Pexels License](https://www.pexels.com/license/) (free to
use; attribution not required, credited here). One file carries an inherited EXIF
`artist` tag (`www.renatocardosofotografo.com.br` on the waves photo); the Pexels-listed
author is Alexander Mass and that is the credit used — see `references/CREDITS.md`.
They are **not** Voxy output and must not be presented as such. **These are not
calibrated matches:** pose, lighting, lens, depth of field, hair type, colour, styling
and post differ in every pair. The boards are qualitative prompts for the rubric and
guard against overclaim; they are not a similarity score, perceptual validation or
evidence of photorealism.

## 4. Descriptive diagnostics (not a perceptual score)

`.../lookdev/metrics.json` records, per v3 frame, display-referred statistics over the
hair mask (from a hair-only render vs the flat clear colour): mean/percentile Rec.709
luma, mean RGB, saturation, edge energy (mean absolute luminance gradient),
high-frequency energy (mean |luma − 3×3 mean|), 8×8 local contrast, edge pixels,
clipped fraction. Flat→v3 (`ab_flat`) and v2→v3 (`v3_vs_v2`) comparisons, per-frame
DOF stats (`dof`), and bloom/halation stats are included.

- **Hair-mask v3 studio** stats over the 50 frames: mean luma 0.179–0.407 (aggregate
  0.270); edge energy 0.0239–0.0598 (aggregate 0.039); high-frequency energy
  0.0170–0.0407 (aggregate 0.028); 8×8 local contrast 0.0300–0.0645 (aggregate 0.045).
- **A/B flat→v3** over the 20 pairs: mean hair-mask luma shift −7.16%..+6.24%
  (aggregate +0.14%); edge-energy ratio 1.042–1.147 (aggregate 1.076);
  high-frequency-energy ratio 1.040–1.154 (aggregate 1.073). This increase is the
  uniform 2/255 grain plus the subtle bloom and tone; no sharpening or texture
  synthesis.
- **A/B v2→v3** (round-35 post vs depth-DOF post on the same flat render): hair
  mean-abs-diff **0.0/255** in every pair and hair edge/HF ratios **1.000** in every
  pair — the depth-CoC pass does not touch hair pixels (pinned CoC 0, byte-identical
  copy before JPEG encoding; shipped q94 JPEGs differ only by block-edge bleed:
  5.11% hair-mask px, max 11/255, 0 after eroding 8 px, interior identical).
  Background/far-subject pixels change: background mean abs diff 0.47–0.88/255;
  background edge ratio 0.114–0.281, HF ratio 0.126–0.331 (further defocus).
  ~1.60 M pixels/frame are blurred in total, 0 hair pixels; 324,504 far/near
  non-hair subject pixels (shoulders/neck in head views) are blurred across the set.
- **DOF stats**: depth from one extra 1x `Depth32Float` pass per view (same
  renderer/geometry/camera/draws); focus = camera target distance (0.24–1.61 m across
  views); deadzone 0.22 relative; max CoC 9 px; falloff 1.3; blur sigma 4.05 px.
  v2 background-layer blur proof (sharp vs blurred backdrop): HF ratio 0.221, edge
  ratio 0.979.
- **Bloom/halation**: 50/50 frames have highlight pixels above threshold (sum
  2,608,873); mean added 0.80/255, maximum added 42.6/255 (bounded by max_added 0.40
  linear); additive, hair-weighted (lower hair threshold than skin/eyes), not part of
  the hair-mask statistics above.
- **Reference whole-image** statistics (face/background/lens included, so NOT directly
  comparable to hair-mask render stats): mean luma 0.196–0.587; edge energy
  0.0043–0.0084; high-frequency energy 0.0018–0.0046; 8×8 local contrast
  0.0130–0.0184. Directionally the reference photographs are much softer (shallow
  DOF, lens/sensor softness, softer hair light) than the crisp ribbon renders; the
  masking caveat makes this a qualitative signal only, not a perceptual score.
- **No perceptual metric** (LPIPS/FID/user study) was computed; none of these numbers
  can establish photorealism. Higher edge/high-frequency energy is not "more
  realistic"; DOF/bloom change presentation, not hair structure.

## 5. What would actually be needed to revisit the verdict

1. **Strand-level hair**: orders-of-magnitude more fibres, true fibre silhouette, taper,
   split ends, flyaways, frizz and hairline baby hairs; real multi-filament geometry
   (not shading bands); denser irregular follicle stubble/root emergence; groom
   authoring and LOD.
2. **Physically credible light transport**: deep/ray-traced self-shadow, multiple
   scattering, fibre transmission, contact shadows on skin/backdrop; studio area
   lights/HDRI.
3. **Photoreal head and skin**: real skin micro-detail/SSS, natural eyes/brows/lashes
   (generated eyes are a start, not a photographic eye), expression; hairline/parting
   solved together with the scalp; clothing and full-character composition.
4. **Camera/colour pipeline**: ray-traced lens bokeh/aperture shape (the depth-CoC is
   an image-space approximation), calibrated exposure/tone-mapping, real studio
   backdrop; sensor-realistic grain.
5. **Matched reference validation**: capture references matching style/pose/lighting/
   camera; pre-registered perceptual study with explicit thresholds.

Until 1–5 exist, the honest label is **stylised hair look-dev / synthetic mannequin**,
not "photoreal".

## 6. Round-36 changes, depth proof, face path, and reproduce

- **DOF v3 (image-space post, real depth source)**: one extra single-sample 1x
  `Depth32Float` pass per view (the renderer does not retain its MSAA depth; the
  single-sample pipelines exist alongside MSAA, and `SceneRenderer::encode` renders
  into a caller-created `Depth32Float` `RENDER_ATTACHMENT | COPY_SRC` target with the
  same geometry/camera/clear/draw set), copied to a `MAP_READ` buffer
  (256-byte-padded rows), reconstructed to linear view depth and converted to CoC
  (focus = camera target distance; deadzone 0.22; max CoC 9 px; falloff 1.3). v2
  pixels are blended toward a Gaussian-blurred copy by `coc/max_coc`; **hair-mask
  pixels are pinned to CoC 0 and copied byte-for-byte from v2 before JPEG encoding**
  (v2→v3 raw-RGBA hair mean abs diff 0.0; edge/HF ratio 1.000; shipped q94 JPEGs show
  only block-edge bleed: 5.11% hair-mask px, max 11/255, 0 after eroding 8 px);
  in-focus face/eyes sharp; far background, far
  non-hair subject and near foreground defocused. This is a depth-driven image-space
  CoC approximation — not ray-traced lens bokeh, no aperture/cat-eye shape, no fake
  foreground occlusion. `v2/` + `v2-v3-sheet.jpg` keep round-35 vs round-36 separate;
  `ab-flat/` + `ab-sheet.jpg` keep the untouched render baseline.
- **Scalp/follicle stubble (task-201, geometry)**: 3,400 deterministic short rootlet
  stubs sampled from the rest body mesh (hairline/parting/crown mask; face/ear/neck
  excluded), 1.5–5 mm, base radius 0.15–0.45 mm, 1–3 segments, 10–40° off scalp
  normal, dark preset-derived pigment, root exposure 0.28–0.62, tapered tip, attached
  to the nearest guide root so they follow the posed scalp; emitted as tiny ribbon
  strips in the ribbon path (canonical 20,458 verts / 40,974 indices ≈ 1–2% of ribbon
  verts; all LOD partitions; no extra pass/texture). In `chignon-crown` /
  `bubble-ponytail-crown` the widest parting centre is no longer clean bright smooth
  pink: short dark rootlets/stubble fill it (skin still visible between; sparse;
  centre reads as fairly regular short dashes; crown/whorl stubble mostly hidden).
  No solid dark cap; no face/ear poke-through observed in the look-dev frames.
- **Best face path verified active** (unchanged from round 35; no new material edits):
  generated eyes — `FemaleEyeSurface::new(..., directional=true)` generated meshes +
  generated sclera/iris mip textures, directional studio reflections, OFFLINE
  occlusion trace, legacy globes removed by `partition_globes`; complexion —
  `female_complexion::atlas_for_parameters(&face_parameters)` (existing pores/makeup
  layers: `FaceParameters` defaults `skin_pores=1.0`, `skin_makeup=1.0`; crease
  microheight); brows/lashes — FaceFeatures geometry. No post-space pores/fake
  texture were added; generated eyes kept intact.
- **Frozen inputs**: rebuilt on the frozen task-201 scalp-stubble sources:
  hair_ribbons.rs 7bc0147d… (post-freeze clippy test-only edit; no shader/production change),
  hair_scalp.rs 45e2fea4…, female_hair.rs 47d379c4…,
  hair_ribbons.wgsl 02589574…, curves d9748599…, emit e54c2217…, follower 3a58e7a1…;
  docs/hair-ribbons.md ed39f67c… at final refresh).
  Task-201's final frozen-tree gallery validated 46 presets rest+relaxed with measured
  minima 0.2455 (chignon/low-twist, all/variant) and 0.2674 (braided-crown/fishtail-crown,
  style) against floors 0.22/0.22/0.22 (margins +0.0255/+0.0474/+0.0255).
- **Reproduce**:
  ```sh
  cargo build --release -p voxy_app --example hair_lookdev
  target/release/examples/hair_lookdev --self-test
  python3 tools/render_hair_lookdev.py            # render + reference boards + README/summary/provenance
  python3 tools/test_hair_lookdev.py              # manifest, docs, determinism rerun, depth-DOF proof
  ```
- **Gates at final run**: see `.../lookdev/logs/` (test log, selftest, clippy, fmt-check,
  git-diff-check).
