# Hair photorealism: honest acceptance rubric, current status and reference board

**Status (round 35, task-199; look-dev v2): the current hair result is still stylised
studio look-dev on a synthetic mannequin, NOT photorealistic.** It is not a photoreal
human-hair render, no photograph-reference validation has been performed, and the
round-35 portrait post (background-only DOF blur, hair-weighted linear bloom/halation,
new procedural backdrop/floor/bokeh, refined filmic tone/vignette/grain) is
**image-space only**: it does not change hair geometry, BSDF, lighting, AO/self-shadow
or physics and adds no hair detail. The plan remains to stop calling this work
"photoreal" — historical preset/section names are kept for continuity only.

Evidence: [`docs/engine-status-2026-12-12/hair/lookdev/`](engine-status-2026-12-12/hair/lookdev/README.md)
(50 v2 studio frames = 10 presets × 5 hair-focused views at 1920×1080 4× MSAA on Metal,
20 flat-grey A/B captures, 20 round-34 v1 frames, flat-vs-v2 and v1-vs-v2 sheets,
4 reference boards, metrics/provenance/logs; **29.33 MiB**, 38 sources /
106 outputs). Reference photos and credits:
`.../lookdev/references/CREDITS.md`.

## 1. How to read this rubric

Each criterion is marked with a blunt status and the concrete defect visible in the
committed frames. "Not met" means the criterion is a visible obstacle to reading the
image as a photograph; "partial" means some mechanism exists (e.g. analytic
self-shadow, sub-filament ribbon shading) but is far from a photographic match. No
perceptual similarity metric, user study or calibrated capture was run, so there is
**no perceptual score** here and none should be inferred from the descriptive
diagnostics in §4.

Round-35 presentation layers, all image-space and all **not** evidence of realism:
(a) background-only DOF — a new procedural backdrop (warm key pool, cool rim, floor
band/pool, seven studio practical discs) Gaussian-blurred at sigma 7 px; hair/face
pixels are never spatially filtered (subject blur sigma = 0.0, the renderer depth
buffer is not read back, so there is no subject-side DOF/bokeh); (b) hair-weighted
linear-light bloom + warm halation — thresholded, blurred, additive and bounded by
`max_added` 0.40; (c) refined filmic tone/contrast/saturation, vignette and
deterministic 2/255 grain. There is no sharpening, cloning, texture synthesis, AI
detail, HDRI, area-light/shadow pass, lighting rebalance or material-constant change.
The v1 frames in `v1/` are the round-34 studio post applied to the **current** flat
render (generated eyes + task-198 ribbons), not the actual round-34 evidence frames;
`v1-v2` isolates the post change only. Round-34 lookdev used legacy globe eyes and a
static complexion atlas — generated eyes and the parameter-aware atlas are new in
round 35.
Studio presentation cannot make the geometry, optics or head photographic; flat-grey
and round-34 v1 A/B captures (`ab-flat/`, `v1/`, `ab-sheet.jpg`, `v1-v2-sheet.jpg`)
keep what the presentation adds separate from the render.

The studio look-dev images remain the most favourable presentation the current
renderer has: hair-focused framing (hair-only `back`/`detail`; tight head/hair
`side`, `crown`, `closeup`), generated eyes and parameter-aware complexion active in
the head views, and the portrait studio backdrop/tone.

## 2. Acceptance rubric — current status (round 35)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-35 look-dev frames | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — improved, still not met** | Task-198 adds multi-filament ribbon shading (2–4 sub-filament lobes, thin gaps/edge breakup, per-filament tint/exposure/tangent variation) plus root stubble; the braid and wave bodies now read as bundled strands with visible striations rather than single smooth tubes. But this is shading added to flat strips along ~450–500 guides (48/60 followers), not extra geometry: gaps are painted, not real fibre separation; at close-up the bundle still reads as regular parallel bands/painted stripes, tips still look frosted/forked rather than split fibres, and there is no per-fibre silhouette at the edge. F1/F2/F3 fixes make the sub-filament seed rest-pigment-only (pose-stable, no visibility/time term), exact-match the CPU mirrors, and cap the root width boost additively at 1.0 (seam roots 0.62→1.00, gathered crown 0.008→1.00) so root coverage is bounded rather than chunky. | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, fibre-level anti-aliasing and LOD; order-of-magnitude more groom detail and budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — improved, still not met** | Task-196 root feathering + root-exposure-lift (roots brightened toward exposure 1, 0.50→0.65 typical) removed the earlier dense dark cap; task-198 adds rootlet narrowing/gaps over the first 8.5% of arc, dark follicle stipple and a root-only seam/crown width boost (post-F1/F2/F3: additive, capped at 1.0: seam 0.62→1.00, gathered crown 0.008→1.00, short fringe seam 1.12→1.00), which darkens/stipples the hairline and narrows the parting seam along ribbon edges without chunky roots. But the **centre of the widest partings** (`chignon-crown`, `bubble-ponytail-crown`) still shows a clean, smooth, bright pink mannequin-scalp gap with an abrupt geometric seam and no follicular relief; crown patches remain (`sleek-long`, `bubble-ponytail`), fringe roots look chunky (`wolf-cut`, `bob`), crown wisps can read pale against brown hair, and the hairline silhouette is still too circular. | Groomed hairline with irregular density/angle, dedicated baby-hair cards/strands, real scalp/parting solution (follicles, root emergence, soft shadow), calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — weak** | Task-196 adds 1–3 thin low-opacity flyaway wisps per guide where `flyaways`/`frizz` > 0; the silhouette still reads as a clean smooth mass with a few delicate loops. No frizz cloud, no light-catching translucent strays; flyaways are the same ribbon shader, and at the ends the staggered/split-looking tips read as pale, frosted, forked ribbons (`soft-waves-detail`, `curly-detail`) rather than split ends with individual fibres. Bloom/halation is image-space light scatter and does not create wisps. | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — approximate** | AO + analytic directional self-shadow + two-lobe dual scattering are baked into vertex `color.a`/the analytic BSDF: the braid has dark interstices and a soft sheen, but shadows read as painted darkening; rim/back light is a broad analytic glow, not thin light through individual fibres; no ray-traced self-shadow, no real multiple scattering, no soft shadow of hair on forehead/neck, no translucency through wisp tips. Round-35 bloom/halation is an additive highlight glow, not physically transported light. | Ray-traced/deep shadowing, proper multiple-scattering model, transmission through thin fibres, contact shadows/AO coupled to the actual groom and lights. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial** | The BSDF has pigment/melanin absorption, two specular lobes and per-fibre variation; task-198 adds per-filament tint/exposure variation and task-196's root-exposure-lift brightens dark roots; the palette is recognisable. But highlights are still broad smooth bands, `soft-waves` ends fade to a pale washed-out grey-blonde, `salt-and-pepper` reads as speckled noise, dark hair loses internal detail and several presets share a plastic sheen; no visible cuticle flake/roughness breakup. Bloom is image-space glow, not improved hair optics. | Per-fibre pigment and highlight variation, more accurate cuticle/melanin optics, calibrated tone-mapping/colour management, reference-matched colour/lighting, highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved** | Round-35 activates the best available generated-eye path: `FemaleEyeSurface` generated meshes + generated sclera/iris mip textures with directional studio reflections, offline occlusion and generated eye geometry replacing the legacy globes; complexion now uses `atlas_for_parameters`; brows/lashes are the FaceFeatures geometry. `closeup`/`crown`/`side` now show detailed irises, pupils and corneal highlights instead of flat globes — a clear improvement. The head is still a synthetic mannequin: waxy, overly smooth skin with seams/blotches, sparse brows/lashes, simple mouth/expression, uncanny proportions. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — presentation improved (image-space only)** | Round-35 adds a background-only portrait DOF (new backdrop/floor/pool + studio practical discs blurred as a background layer; sharp-vs-blurred backdrop HF ratio 0.221, edge ratio 0.979), hair-weighted bloom/halation (bounded; 50/50 frames have highlight pixels), a refined warm-key/cool-rim backdrop with floor and bokeh, refined tone, vignette and grain. Still missing: subject-side DOF/bokeh (background-only, no depth buffer), HDRI/area lights, shadows cast on skin/backdrop, bounce, real lens/veiling glare; bloom/halation are approximations. The backdrop is procedural, not a photographed studio; grain is uniform. Presentation cannot make the geometry/physics photographic. | Real studio HDRI/area-light rig with soft shadows and bounce, lens model with aperture/DOF/bokeh on the subject, real or matched backdrop, calibrated exposure/tone-mapping; keep post clearly separated from render evidence. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met (not attempted as a match)** | The four reference boards pair a v2 render with a Pexels photo of a *different* person, hair type, length, colour, pose, lighting, lens and background (see §3 and `references/CREDITS.md`). They are qualitative prompts, explicitly **not a calibrated match**, with no perceptual/similarity score. Nobody has rated these images as photorealistic; this document asserts the opposite. | Matched-capability captures (same style/pose/colour/lighting/lens), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render); iteration against measured gaps. |

**Bottom line: 0 of 8 criteria are met.** Round 35 moves two criteria within their
"not met/partial" band without crossing a threshold: **strand detail** is now
*partial* (multi-filament breakup) instead of not met, and **head/skin/eyes** remains
not met but the generated eyes are a clear improvement (skin/head still mannequin);
**composition/lighting/DOF** is still partial with better presentation (background
DOF, bloom/halation, floor/pool/bokeh); **hairline/parting/scalp** is still partial
(root stubble/follicles help, scalp is still smooth mannequin skin with an abrupt
seam). Shadow/translucency, colour, and flyaways remain partial/weak; reference
match is not attempted. The studio presentation and the round-34/35 ribbon work have
not changed the verdict.

## 3. Reference board — licensed photographs, qualitative only

The four boards are in `.../lookdev/reference-boards/` (built from the v2 frames).
Each board has the studio render on the left, the licensed photograph on the right,
captions naming both, and a printed mismatch note. Originals, license and per-board
notes: `.../lookdev/references/CREDITS.md`.

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon in studio light; different texture/pose/colour. |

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

`.../lookdev/metrics.json` records, per v2 frame, display-referred statistics over the
hair mask (from a hair-only render vs the flat clear colour): mean/percentile Rec.709
luma, mean RGB, saturation, edge energy (mean absolute luminance gradient),
high-frequency energy (mean |luma − 3×3 mean|), 8×8 local contrast, edge pixels,
clipped fraction. Flat→v2 (`ab_flat`) and v1→v2 (`v2_vs_v1`) comparisons and
bloom/halation stats are included; the DOF proof compares the sharp vs blurred
background layer.

- **Hair-mask v2 studio** stats over the 50 frames: mean luma 0.179–0.407 (aggregate
  0.270); edge energy 0.0236–0.0587 (aggregate 0.039); high-frequency energy
  0.0168–0.0399 (aggregate 0.027); 8×8 local contrast 0.0294–0.0619 (aggregate 0.044).
- **A/B flat→v2** over the 20 pairs: mean hair-mask luma shift -7.16%..+6.23%
  (aggregate +0.14%); edge-energy ratio 1.042–1.147 (aggregate 1.077);
  high-frequency-energy ratio 1.042–1.154 (aggregate 1.074). The ~7–8% increase is
  the uniform 2/255 grain plus the subtle bloom; no sharpening or texture synthesis.
- **A/B v1→v2** (round-34 post vs portrait post on the same flat render): hair-mask
  mean-luma change +1.26%; hair edge ratio 0.990–1.029
  (aggregate 1.005), hair HF ratio 0.987–1.030 (aggregate
  1.004) — hair detail is preserved because the DOF never filters subject
  pixels. Background pixels change (mean abs diff 4.54–4.85/255; edge ratio
  1.000–1.003, HF ratio 1.000–1.000) because the backdrop/floor/bokeh
  discs are new and blurred.
- **DOF proof** (same synthetic backdrop layer, sharp vs blurred): HF energy
  0.000008 → 0.000002 (ratio 0.221), edge energy ratio
  0.979 (edge energy is gradient-dominated, so the HF ratio is the meaningful
  one); background-only, subject blur sigma = 0.0.
- **Bloom/halation**: 50/50 frames have highlight pixels above threshold
  (sum 2627277); mean added 0.80/255, maximum added
  42.6/255 (bounded by max_added 0.40 linear); additive, hair-weighted
  (lower hair threshold than skin/eyes), never part of the hair mask statistics above.
- **Reference whole-image** statistics (face/background/lens included, so NOT directly
  comparable to hair-mask render stats): mean luma 0.196–0.587; edge energy
  0.0043–0.0084; high-frequency energy 0.0018–0.0046; 8×8 local contrast
  0.0130–0.0184. Directionally the reference photographs are much softer (shallow
  DOF, lens/sensor softness, softer hair light) than the crisp ribbon renders; our
  frames have more edge/high-frequency energy than the photos, which is structure, not
  realism. The masking caveat (references include smooth background/face, renders use
  the hair mask) makes this a qualitative signal only, not a perceptual score.
- **No perceptual metric** (LPIPS/FID/user study) was computed; none of these numbers
  can establish photorealism. Higher edge/high-frequency energy is not "more
  realistic"; bloom and DOF change presentation, not hair structure.

## 5. What would actually be needed to revisit the verdict

1. **Strand-level hair**: orders-of-magnitude more fibres, true fibre silhouette, taper,
   split ends, flyaways, frizz and hairline baby hairs; real multi-filament geometry
   (not shading bands); groom authoring and LOD.
2. **Physically credible light transport**: deep/ray-traced self-shadow, multiple
   scattering, fibre transmission, contact shadows on skin/backdrop; studio area
   lights/HDRI.
3. **Photoreal head and skin**: real skin micro-detail/SSS, natural eyes/brows/lashes
   (generated eyes are a start, not a photographic eye), expression; hairline/parting
   solved together with the scalp; clothing and full-character composition.
4. **Camera/colour pipeline**: lens/aperture/DOF/bokeh on the subject (not only the
   backdrop), calibrated exposure/tone-mapping; real studio backdrop; sensor-realistic
   grain.
5. **Matched reference validation**: capture references matching style/pose/lighting/
   camera; pre-registered perceptual study with explicit thresholds.

Until 1–5 exist, the honest label is **stylised hair look-dev / synthetic mannequin**,
not "photoreal".

## 6. Round-35 changes, face path, and reproduce

- **Posting v2** (image-space only; see §1 and the lookdev README for exact params):
  background-only DOF (sigma 7 px, target = procedural backdrop layer), hair-weighted
  bloom/halation (hair 0.14/0.11 linear; skin/eyes 0.60/0.42; sigma 5/12 px; additive,
  bounded 0.40), new backdrop (pool, cool rim, floor band/pool, seven blurred practical
  discs), refined tone/vignette/grain. v1 (round-34 post) is kept unchanged in `v1/` and
  `v1-v2-sheet.jpg`. Flat-grey is the untouched baseline for both. No geometry, BSDF,
  lighting, HDRI or shadow changes.
- **Best available face path is active** in `hair_lookdev`: generated eyes
  (`FemaleEyeSurface`, directional studio reflections, OFFLINE occlusion, generated
  meshes/textures replacing legacy globes), parameter-aware complexion
  (`atlas_for_parameters`), FaceFeatures brows/lashes. Round-34 lookdev used the legacy
  globe material and static atlas; round-35 wires the generated eye surface + parameter
  atlas in. Hair-only `back`/`detail` views do not draw eyes by design. The `v1/`
  frames are the round-34 post on the current flat render (generated eyes + task-198
  ribbons); the round-34 evidence itself used legacy eyes — only round-35 has generated
  eyes — so `v1-v2` isolates the post change, not the eye-path change.
- **Frozen inputs**: round-35 lookdev was rebuilt on the frozen task-198 ribbon sources
  (hair_ribbons.rs 73a2d46c…, hair_ribbons.wgsl 02589574…, curves d9748599…,
  emit e54c2217…, follower 3a58e7a1…; docs/hair-ribbons.md
  fadc5aaa… at final refresh). Task-198's final frozen-tree gallery validated 46 presets rest+relaxed with
  measured minima 0.2509 (chignon/low-twist, all/variant) and 0.2685
  (braided-crown/fishtail-crown, style) against floors 0.23/0.23/0.23 (margins
  +0.0209/+0.0385/+0.0209).
  `provenance.json` has the full source/output/input hashes and scope
  (anatomy/HDR-only filtering; round-34/35 hair files incl. gallery tools/docs count as
  hair; 24 non-hair external whole-tree entries; whole-tree hashes may go stale
  after concurrent edits — refresh with `--refresh-only`).
- **Reproduce**:
  ```sh
  cargo build --release -p voxy_app --example hair_lookdev
  target/release/examples/hair_lookdev --self-test
  python3 tools/render_hair_lookdev.py            # render + reference boards + README/summary/provenance
  python3 tools/test_hair_lookdev.py              # manifest, docs, determinism rerun, DOF/bloom checks
  ```
- **Gates at final run**: see `.../lookdev/logs/` (test log, selftest, clippy, fmt-check,
  git-diff-check).
