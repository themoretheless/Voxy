# Hair photorealism: honest acceptance rubric, current status and reference boards

**Status (round 40, task-213/214; look-dev v7): the current hair result is still stylised
studio look-dev on a synthetic mannequin, NOT photorealistic.** It is not a photoreal
human-hair render, no photograph-reference validation has been performed, and all
presentation work is **image-space post**: it does not change hair geometry, BSDF,
lighting, AO/self-shadow or physics and adds no hair detail. Round 40 (v7) keeps the
round-36 post chain **unchanged** and rebuilds on the frozen **task-213** sources
(crown/whorl stubble density + localised scalp root-shadow tint), with the round-39
body-skin UV/atlas + eye-branch dark-zigzag fix retained and hair geometry unchanged
from task-210. It adds **objective crown/parting scalp-coverage diagnostics**
(`scalp_coverage`: fixed ROIs on the 2 crown macros + 5 macro-part frames +
chignon-crown; bright-pink/skin px & %, mean luma, dark hair/stubble coverage, v6/ vs
v7 decoded JPEGs) and re-checks the dark-stroke fix (`dark_stroke`: v6→v7
non-regression; v6 is the post-fix baseline, the v5 pre-fix baseline is history).
**Crown/parting patch outcome: reduced, NOT fixed** — crown-macro bright-pink pixels
dropped 77.3% (63428→14416, target ≥40–60% met on this ROI/class),
but parting bands dropped only modestly (chignon-macro-part 15.5%, braid-macro-part
19.3%, chignon-crown 21.0%), and scalp/stubble gaps + mannequin skin remain
visible. The plan remains to stop calling this work "photoreal" — historical names are
kept for continuity only.

Evidence: [`docs/engine-status-2026-12-12/hair/lookdev/`](engine-status-2026-12-12/hair/lookdev/README.md)
(67 v7 frames = 50 base + 15 macro + 2 crown macro, 1920x1080 4x MSAA on Metal; 20
flat-grey A/B captures; **28 round-39 v6 before-frames in `v6/` = 20 flat + 8
scalp/dark-stroke diagnostic**; `v6-v7-sheet.jpg`; `macro-contact-sheet.jpg`;
`crown-contact-sheet.jpg`; 12 depth/CoC maps (6 keys incl. both crown macros); 8
reference boards (4 base + 4 macro, unchanged); `scalp_coverage` and `dark_stroke` ROI
diagnostics; **38.16 MiB**, 42 sources / 149 outputs; budget
37–40 MiB). Reference photos and credits: `.../lookdev/references/CREDITS.md`.

## 1. How to read this rubric

Each criterion is marked with a blunt status and the concrete defect visible in the
committed frames. "Not met" means the criterion is a visible obstacle to reading the
image as a photograph; "partial" means some mechanism exists (e.g. analytic
self-shadow, multi-filament ribbon shading, scalp stubble geometry, depth-CoC DOF)
but is far from a photographic match. No perceptual similarity metric, user study or
calibrated capture was run, so there is **no perceptual score** here and none should
be inferred from the descriptive diagnostics in §4. Macro/crown views are not a fix:
they are closer, hair-focused evidence that makes the remaining defects more visible.
The 8 reference boards are qualitative prompts — not calibrated matches.

Round-40 presentation layers, all image-space and all **not** evidence of realism:

- **v7 = round-36 post chain unchanged** (no new post parameter): portrait chain
  (procedural backdrop/floor/practical discs blurred as a background layer,
  hair-weighted linear bloom + warm halation, refined filmic tone/contrast/saturation,
  vignette, deterministic 2/255 grain) **plus** round-36 subject-aware depth-CoC DOF:
  one extra 1x `Depth32Float` pass per view is read back (linear view depth, near
  0.01 m, far 10 m); focus = camera target distance; `CoC_px = 9*clamp((rel-0.22)/
  (1-0.22),0,1)^1.3`; pixels blend toward a Gaussian-blurred copy (sigma 4.05 px) by
  `coc/max_coc`. **Hair-mask pixels are pinned to CoC 0 before JPEG encoding**; no
  frame (0/67) reports blurred hair pixels. In-focus face/eyes stay sharp; far
  background, far non-hair subject and near foreground are defocused.
- **DOF limits (unchanged)**: depth-driven image-space CoC blend after the render, not
  ray-traced lens bokeh; no aperture/cat-eye shape; no fake foreground occlusion; not
  a physically modelled lens. It is *not* used to soften hair: hair is pinned sharp.
- **Macro/crown views and DOF caveat**: `macro-braid` = hair-only 24 deg plait/strand
  body; `macro-end` = hair-only lowest tip cluster (chignon ends are tucked in the
  bun); `macro-part` = head-included 24 deg top-front crown/parting/hairline closeup;
  `macro-crown` = head-included 24 deg top view of the crown/whorl for `sleek-long`
  and `bubble-ponytail` (2 frames, ~0.65 m) exposing the crown patches. Cameras are
  refit from the framed hair-subset/head boxes (0.27–0.72 m, 24 deg). The hair-only
  macros (`macro-braid`, `macro-end`) have **no real backdrop** — their "background"
  is only the empty **clear-colour gradient** (blurred pixels are that clear field;
  "background defocused" is vacuous there). `macro-part`, `macro-crown` and base
  head/backdrop views have a real backdrop. In `macro-part` only **0–149** non-hair
  subject pixels (far crown/scalp rim) get CoC → head/scalp **essentially sharp**;
  `macro-crown` is head-included and the far head rim/torso is defocused (95,012 /
  107,220 non-hair subject px blurred). Macro/crown frames are JPEG q83 (base q91).
  `crown-contact-sheet.jpg` shows both crown macro frames.
- **Round-40 crown/parting scalp fix (task-213)**: denser crown/whorl stubble
  (`hair_scalp.rs`: STUB_TARGET 5,600→7,000; two-scale crown/whorl priority +4.6
  whorl 18–66 mm +2.0 core ≤30 mm; whorl-radial sweep variation; crown lengths to
  7.0 mm; parting-seam weight 3.4→1.4) plus a localised **scalp root shadow** in
  `female_material.wgsl` (whorl/top cap + narrow centre-part band; blends skin colour
  toward a fixed shadowed hair-bearing tone (0.285, 0.23, 0.185) instead of
  multiplying, so already-dark contact pixels are not pushed below the dark
  threshold; face/forehead below hairline, eyes/brows untouched). No new
  controls/schema/presets; hair guide topology, `hair_generator.rs`, `density.rs`
  (contact cap 20/96, floor 0.84375), `hair_ribbons.wgsl` unchanged. Measured with
  this lookdev's own fixed ROIs/classes (independent of the generator's quick ROIs):
  crown-macro **bright-pink** px 63428→14416 (**77.3% lower**,
  target ≥40–60% met); bright-pink 34.5092%→7.8433% of ROI; broad
  bright-skin (luma≥0.55 & warm & sat≤0.45; also catches hair highlights)
  12.4543%→8.4706% (32.0% lower); mean luma
  0.361→0.355; dark hair/stubble 36.5642%→36.5734%; non-pink
  cover 65.4908%→92.1567%. Per crown preset: sleek-long
  43080→7437 (82.7%), 46.03%→7.95%; bubble-ponytail
  20348→6979 (65.7%), 22.56%→7.74%. Parting/crown-view bands
  dropped only modestly: chignon-macro-part 45852→38746 (15.5%), mean luma
  0.4651→0.4443; braid-macro-part 41514→33496 (19.3%), mean luma
  0.4567→0.4388; chignon-crown 19799→15642 (21.0%); secondary
  soft-waves 31.5%, wolf-cut 3.5%, curly 25.7%. Primary-5 totals
  170593→102300 (40.0%), mean luma 0.4254→0.4106 (unweighted mean of per-ROI means; pixel-weighted primary 0.4100→0.3974, crown 0.3617→0.3557, all-8 0.3788→0.3677); all 8 ROIs
  231908→150956 (34.9%). **Residual**: pink at the lower front hairline,
  scalp/stubble gaps and mannequin skin remain; crown/parting still stylised —
  **reduced, not fixed**.
- **Dark-stroke root cause (task-210 A/B, NOT hair; round-39 fix, retained)**:
  the thick dark zigzag at the parting was NOT hair. With ALL ribbons+stubble hidden
  (`R39_HIDE=all`) the same pure-black angular band persisted on the bald body scalp;
  real cause = the **skin shader's iris branch + atlas sampling on mixed scalp/face
  UV-boundary triangles** (UV interpolation between scalp verts uv 0,0 and face-atlas
  boundary verts sweeps through the iris/eye UV rectangle u0.1–0.3, v0.004–0.044 →
  eye/iris branch → dark iris texels), with `shade_face` contact shading on top
  (disabling it alone: chignon 4,367→2,834 (−35%), braid 2,778→1,135 (−59%), band
  persisted). **Fix (task-210, 2 files, no hair geometry change)**: flat `eye_patch`
  vertex guard on the eye branch + clamped `skin_texel` fallback in
  `female_material.wgsl`; contact absorption cap 20/96 in `hair_ribbons/density.rs`
  (old dense-contact loss ≤96 of 128 → old hair_visibility ≥0.25 — the earlier ~0.06
  quote was the unreachable 1−120/128 clamp value; new floor 1−20/128 = **0.84375**).
  Round-39 measured v5→v6 (decoded JPEG): primary-ROI `<0.10` **8,085→968 (−88.0%)**,
  chignon-macro-part 4,366→813, braid-macro-part 2,777→132, chignon-crown 942→23;
  <0.12 10,820→2,212; <0.20 20,347→9,592. **v6→v7 non-regression** (v6 = post-fix
  baseline; denser stubble can add legitimate dark pixels): primary `<0.10`
  **968→1035 (-6.9% vs v6; far below the v5 pre-fix baseline 8,085)**,
  <0.12 2212→2118, <0.20 9592→6999, mean luma
  0.465→0.4448; chignon-macro-part 813→787,
  braid-macro-part 132→179, chignon-crown 23→69. Longest
  continuous `<0.10` horizontal dark run (a continuous band/rope would have long
  runs; stubble dashes short): **5→7 px** — no new black band;
  remaining dark px are stubble/rootlets + residual. The dark zigzag remains gone.
- **Round-38 history (verifier38 corrections, kept for honesty)**: the round-38
  dark-stroke mitigation attempt was not visibly reduced — the shipped v4→v5 frames
  do not show the claimed reduction and the dark core was at least as dark/wide as v4
  (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; chignon-crown
  470→526; broad <0.20 13,229→10,848) — superseded by the round-39 body-UV/eye-branch
  root-cause fix. Round-38 source polish remains: soft tip alpha **works** but
  recedes visible ends (hair-mask coverage −8.7% soft-waves-macro-end, −5.8%
  braid-macro-end; ends recede ~7% frame height); braid 6-sub-fibre change is
  **subtle** (v4→v5 hair MAD 0.97/255, 4.1% px >8; still twisted ribbon bundle);
  flyaway restraint is **subtle** (MAD 0.93/255, 1.49% px >8; long straight
  criss-cross strips remain essentially unchanged; displacement can reach ~1.38×
  amplitude). Stubble baseline before task-213 (round 37): 5,600 clustered stubs
  (1–3-stub clusters); tangent-plane jitter **±0.55 mm/axis** primary (≈±0.78 mm radial) / **±2.25 mm/axis** mates (≈±3.18 mm radial) + 0.04–0.38 mm normal lift;
  length 1.2–6 mm, radius 0.11–0.5 mm, tilt 5–55°, 1–4 segments; seam +3.4 (60 mm);
  crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; hairline +1.0;
  2,157 scalp triangles / 0.03258 m². Task-213 changes these crown/whorl rules as
  above.
- **v6-before and v6-v7 sheet are NOT a post A/B**: post parameters are identical
  in v6 and v7; **both are q91 base / q83 macro** (same JPEG quality settings), so
  `v6/` (task-210 sources, 20 flat + 8 scalp/dark-stroke diagnostic frames) vs v7
  (task-213 sources) is a **JPEG-domain source-change comparison**: hair mean luma
  change -0.1095%, hair edge ratio 0.966, HF ratio 0.980, hair mean abs diff
  3.14/255 (range 2.51–3.83); background mean abs diff 0.47/255,
  background edge/HF ratios 1.942/1.603 avg. **Background caveat**: the v6
  defocused backdrop edge energy is only ~0.00027, so the background edge ratio is
  noisy (per-view up to ~3.1× on back views); absolute v7 background edge energy
  stays ≤0.001 vs hair 0.03–0.07 and background MAD is only 0.48/255 — no backdrop
  change; descriptive only. These are not quality scores.

There is no sharpening, cloning, texture synthesis, AI detail, post-space pores,
HDRI, area-light/shadow pass, lighting rebalance or material-constant change.
Round-40 changes are the task-213 crown/whorl stubble + scalp root-shadow, the
`scalp_coverage` diagnostics and the `dark_stroke`/`v6/` re-baselining; post is
unchanged from round 36.

## 2. Acceptance rubric — current status (round 40, after task-213 crown/scalp fix)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-40 look-dev frames (incl. macros/crown + references) | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — improved, still not met** | Task-207 raises gathered/braid sub-fibres **4→6** (phase 1.05, lane inner_base ×1.28 cap 0.30, lobe wobble 0.08–0.33, gap 0.66, exposure 0.78–1.14, tint amp 0.30, tangent/normal jitter ×1.28/1.30; fringe 2/default 3; topology unchanged). In `braid-macro-braid` the code uses 6 sub-fibres, but the **visual change is subtle / not clearly discernible at review scale** (v4→v5 hair MAD 0.97/255, 4.1% px >8); the braid still reads as a **twisted ribbon bundle** of flat strips, not individual free plait strands; gaps are painted; no per-fibre silhouette or fibre-level taper. `soft-waves-macro-braid` shows broad parallel painted stripes; `wolf-cut-macro-braid` stacked ribbon ends (softened) and criss-cross strips. The macro reference (`board-macro-braid`, bridal plait with pearls) shows the gap: loose strands, flyaways, real depth/translucency and fibre-level highlights. Task-213/round-40 does not change fibre rendering. | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, anti-aliasing and LOD; order-of-magnitude more groom detail/budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — dark zigzag gone (body-UV artifact, not hair); crown/parting bright-pink reduced but NOT fixed; still not met** | **Dark zigzag** (pre-existing "dark crossing ribbon stroke"): proved NOT hair — body skin UV/atlas + iris-branch artifact; task-210 fix removes it (v5→v6 primary `<0.10` 8,085→968, −88.0%); round 40 keeps it gone (v6→v7 968→1035; longest continuous dark run 5→7 px; no new black band; high stubble dark px are legitimate rootlets). **Crown/parting bright-pink (task-213)**: crown macros 63428→14416 (77.3% lower; sleek-long 82.7%, bubble-ponytail 65.7%), bright-pink 34.5092%→7.8433% of ROI; mean luma 0.361→0.355; dark hair/stubble 36.5642%→36.5734%. **But parting bands dropped only modestly**: chignon-macro-part 15.5% (bright-pink still 38746 px, 56.65% of ROI), braid-macro-part 19.3%, chignon-crown 21.0%; residual **pink band** at the lower front hairline; scalp/stubble gaps and mannequin skin visible; no baby hairs, hairline still circular; a faint tonal step at the bald scalp/hairline boundary remains. Stubble is denser at crown/whorl (STUB_TARGET 5,600→7,000; two-scale +4.6/+2.0; radial sweep; 1.2–7 mm; seam weight 3.4→1.4) and the scalp root shadow darkens/desaturates the whorl/top-cap/centre-part without a black cap; but it reads as painted/shadowed mannequin skin + dashes, not real follicles. `board-macro-part` reference (hands braiding roots along a parted scalp) shows real scalp texture/root emergence. | Groomed hairline with irregular density/angle, baby-hair cards/strands, real scalp/parting solution (dense follicles, root emergence, soft shadow), crown-patch/whorl coverage; calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — weak; criss-cross strips remain** | Task-207 flyaway restraint: direction `up·(0.55+0.45r) + side·(r−0.5)·0.65 + back·(r−0.5)·0.45` (was 1.25/0.90), amplitude 4–14 mm (was 6–23), release 0.35–0.75, sideways curl 0.18, long guides (>0.35 m) ×0.82, extra `fly_long` radius −0.12 / exposure −0.12 / visibility −0.10. The code reduces input amplitude/direction (displacement can reach ~1.38× amplitude), but the v5 **visual change is subtle** (v4→v5 hair mean abs diff 0.93/255, 1.49% px >8) and the **long straight criss-cross strips remain essentially unchanged**. Still: flyaway wisps are ribbon strips (flat, translucent, pale at grazing angles), not a frizz cloud of individual light-catching fibres; long-style silhouettes read as a smooth mass; flyaway count/curvature range is small. Task-213/round-40 does not change flyaways. Macro references show natural loose stray fibres/halo. | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — approximate** | AO + analytic directional self-shadow + two-lobe dual scattering are baked into vertex `color.a`/the analytic BSDF; braid interstices and a soft sheen are visible, but shadows read as painted darkening; the macros show flat overlapping ribbon sheets without internal fibre-level shadow depth; rim/back light is a broad analytic glow, not light through individual fibres; no ray-traced self-shadow, no real multiple scattering, no soft shadow of hair on forehead/neck/scalp, no translucency through wisp tips. Round-39 contact-absorption cap (`density.rs`, 20/96 units; floor 0.84375) reduces over-darkening at roots; round-40 adds a localised **scalp root-shadow colour blend** (not a light-transport model; no cast shadows from the denser stubble). Bloom/halation is additive glow; depth-CoC is focus. | Ray-traced/deep shadowing, proper multiple-scattering model, transmission through thin fibres, contact shadows/AO coupled to the actual groom and lights. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial — tips improved, still not met** | Task-207 soft tapered tips: WGSL `tip_alpha = 1 − 0.85·smoothstep(0.90, 1.0, arc)` multiplied into coverage (1.0 ≤0.90, 0.575 at 0.95, 0.15 at tip), stacking with geometric taper, round-37 pigment/exposure blend, `tip_dim`, CPU `tip_alpha_fade` tests. The alpha fade **works** — ends fade into finer tapered translucent wisps and the stacked-tab look is softened — but the trade-off is that **visible ends recede/soften**: hair-mask coverage drops soft-waves-macro-end 741,095→676,698 px (−8.7%) and braid-macro-end 179,287→168,963 px (−5.8%), visible ends receding ~7% of frame height (intentional end softening/cut-shorter effect; NOT "length unchanged"). Still not met: grazing tips still read pale/grey and slightly ghostly against the dark backdrop; highlights are broad smooth bands; `salt-and-pepper` reads as speckled noise; several presets share a plastic sheen; no cuticle flake/roughness breakup; stubble uniformly dark; bloom is image-space glow. Round-40 scalp root shadow is a skin-colour blend (not hair material). | Per-fibre pigment and highlight variation, cuticle/melanin optics, calibrated tone-mapping/colour management, reference-matched colour/lighting, highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved; skin microdetail verified active; body-skin UV/eye-branch fix; scalp shadow partial** | Best generated-eye path active: `FemaleEyeSurface` generated meshes + sclera/iris mip textures with directional studio reflections, offline occlusion, legacy globes removed; complexion uses parameter-aware `atlas_for_parameters` (pores/makeup layers; defaults `skin_pores=1.0`, `skin_makeup=1.0`); brows/lashes are FaceFeatures geometry. Round-37 verification stands: pore/microheight/roughness data is **not tint-only** — `female_material.wgsl` samples the atlas parameter half (`parameters.r` roughness → `skin_area_highlight` GGX, `.g` oil/sebum, `.b` microheight → `filtered_microheight` normal gradient); no fake post pores. Round-39 fixed the mixed scalp/face UV-boundary triangles taking the iris branch (`eye_patch` guard + clamped `skin_texel` fallback): dark zigzag gone, eyes/brows/face unchanged visually. Round-40 scalp root shadow darkens the whorl/top-cap/centre-part (blend toward (0.285, 0.23, 0.185)); close-up MAD chignon 0.21/255, soft-waves 0.06/255 vs round 39 (face/eyes unchanged); bald scalp still shows a faint tonal step. **Still not met**: `macro-part`/`macro-crown` expose smooth flat mannequin scalp/skin, pink residual at the lower hairline, sparse simple brows/lashes, simple mouth/expression, uncanny proportions. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — presentation/framing improved (image-space only)** | Round-40 adds no post parameter; keeps 15 macro closeups (24 deg, 0.27–0.72 m; `macro-part`/`macro-crown` head-included, `macro-braid`/`macro-end` hair-only) + 2 crown macros + round-36 depth-CoC DOF (all 67 frames, 0 hair px blurred; mean 1,503,182 px/frame; 560,406 far/near non-hair subject px; focus 0.24–1.614 m; macro-part non-hair blur 0–149 px; crown macro 202,232 non-hair subject px) + round-35 portrait chain (backdrop/pool/bokeh, hair-weighted bloom/halation 67/67 bounded; tone/vignette/grain). Still missing: ray-traced lens bokeh/aperture shape, real HDRI/area lights, shadows on skin/backdrop, bounce, measured veiling glare; depth-CoC is an image-space approximation after the render; backdrop procedural; grain uniform. References show natural soft light/lens. | Real studio HDRI/area-light rig with soft shadows/bounce, real lens model with aperture/DOF/bokeh, matched backdrop, calibrated exposure/tone-mapping. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met (not attempted as a calibrated match)** | **8 reference boards** (reference photos/layout unchanged from round 38; composite boards regenerated from v7 renders — 6/8 differ only in the left render panel): 4 base style boards + 4 macro close-up boards (`macro-braid` vs `braid-macro-braid` = bridal plait with pearls; `macro-curly` vs `curly-macro-braid` = face-included curly portrait; `macro-part` vs `chignon-macro-part` = hands braiding roots along a parted scalp; `macro-end` vs `soft-waves-macro-end` = pale wavy blonde hair/loose tips on a light backdrop). Macro pairs are closer in framing and make the gaps concrete (fibre detail, loose strands, natural scalp/roots, soft translucent tips, real light/lens), but they are still **different person, hair type/colour, lighting, lens, depth of field and post** in every pair; every macro board prints **NOT A CALIBRATED MATCH**. No matched-capability capture, no calibrated photometric comparison, no perceptual/similarity score, no user study. | Matched-capability captures (same style/pose/colour/lighting/lens incl. macro), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render). |

**Bottom line: 0 of 8 criteria are met.** Round 40 reduces the crown/parting pink
exposure but does not cross a photorealism threshold. **Crown/parting patch: reduced,
NOT fixed.** With the task-213 crown/whorl stubble + scalp root shadow, the crown-macro
bright-pink area fell from 63428 to 14416 px (**77.3% lower**;
bright-pink 34.5092%→7.8433% of ROI; sleek-long 82.7%, bubble-ponytail
65.7%; target ≥40–60% met on this ROI/class), mean luma 0.361→0.355,
non-pink cover 65.4908%→92.1567%. The broad bright-skin sensitivity class
(which also catches bright hair highlights) fell only 32.0%. Parting bands
dropped only modestly (chignon-macro-part 15.5%, braid-macro-part 19.3%,
chignon-crown 21.0%; residual pink at the lower front hairline; scalp/stubble gaps
and mannequin skin still visible). **The dark zigzag remains gone** — it was a body
skin UV/atlas + eye-branch artifact (NOT hair); v6→v7 primary `<0.10` 968→1035
(-6.9%; far below the v5 pre-fix baseline 8,085), longest continuous dark run
5→7 px (no new black band), dark `<0.20` 9592→6999.
**Strand detail** remains partial: 6-sub-fibre braid is subtle (MAD 0.97/255, 4.1% px
>8) and still a twisted ribbon bundle; **flyaways** are subtle (MAD 0.93/255, 1.49%
px >8; long straight criss-cross strips remain essentially unchanged); **tips** fade
into finer wisps but recede visible ends (−8.7%/−5.8% coverage; ~7% frame height) and
still read pale at grazing angles; **head/skin/eyes** remains not met (generated eyes
active; pore/microheight/roughness atlas data verified reaching the body shader;
mannequin skin/scalp exposed by macros and references; scalp shadow is a colour blend,
not follicles); shadow/translucency approximate; colour partial;
composition/lighting partial (DOF and framing improved; no HDRI/area lights/ray-traced
bokeh); **reference match not met** (8 boards, uncalibrated, no perceptual score).
The verdict is unchanged: **stylised look-dev on a synthetic mannequin, not
photorealism.**

## 3. Reference boards — licensed photographs, qualitative only

There are **8 boards** in `.../lookdev/reference-boards/`: 4 base style boards (round
34) and 4 macro close-up boards (round 38), unchanged in round 40. Each board has the
v7 render on the left, the licensed Pexels photograph on the right, credit captions
and a printed mismatch note. Originals, license, EXIF notes and per-board notes:
`.../lookdev/references/CREDITS.md`.

### Base style boards (4)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon with dark parting stubble in studio light (v7: pink band reduced, not fixed); different texture/pose/colour. |

### Macro close-up boards (4, round 38)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| macro-braid | `braid-macro-braid` (hair-only macro) | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | Reference: close-up bridal plait with pearl pins against skin/wedding dress, soft daylight, shallow DOF; render: hair-only 24-deg macro of synthetic low rope plait on a dark studio gradient. Different braid construction, pearls, person, skin, light, lens, post. |
| macro-curly | `curly-macro-braid` (hair-only macro) | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | Reference: close-up portrait of a person with dense defined dark curls (face, makeup, studio key light); render: hair-only 24-deg macro of synthetic ribbon curls without a face. Different person, curl definition/density, face, light, lens, post. |
| macro-part | `chignon-macro-part` (head-included macro) | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | Reference: close-up of hands braiding roots along a parted scalp (natural hair/skin, hands); render: synthetic mannequin crown/parting with short stubble dashes over a shadowed pink scalp band (v7: bright-pink reduced 15.5% overall, residual lower-front pink), smooth mannequin skin. Reference is a hairline/parting/roots close-up, not a clean parted-scalp macro; different person/hair/skin/hands/light/lens/post. |
| macro-end | `soft-waves-macro-end` (hair-only macro) | `waves-rdne-stock-project-6923472.jpg` | RDNE Stock project | Reference: pale wavy blonde hair mass with loose tips on a light backdrop; render: darker brunet synthetic waves, tapered ribbon tips on a dark studio gradient. Different colour, density, hair type, tips, light, lens, post. |

All eight are covered by the [Pexels License](https://www.pexels.com/license/) (free to
use; attribution not required, credited here). EXIF notes: the waves base photo carries
an inherited `artist` tag `www.renatocardosofotografo.com.br` (Pexels author Alexander
Mass; informational); `braid-burak-evlivan-29858713.jpg` EXIF `burakevlivan` matches
Burak Evlivan; `curls-eric-quinones-35721587.jpg` EXIF `ERQ` / `ERQ PHOTOGRAPHY` is an
alias for Eric QUINONES (credit follows the Pexels page); `part-vurzie-kim-15576674.jpg`
EXIF `VURZIE KIM` matches; RDNE 6923472 has no EXIF artist (French Pexels title quoted
as listed + translated). See `references/CREDITS.md`. The photos are **not** Voxy output
and must not be presented as such. **These are not calibrated matches:** pose,
lighting, lens, depth of field, hair type, colour, styling and post differ in every
pair; macro pairs are closer in framing but remain qualitative prompts, not a
similarity score, perceptual validation or evidence of photorealism.

## 4. Descriptive diagnostics (not a perceptual score)

`.../lookdev/metrics.json` records, per v7 frame, display-referred statistics over the
hair mask (hair-only render vs flat clear colour): mean/percentile Rec.709 luma, mean
RGB, saturation, edge energy, high-frequency energy, 8×8 local contrast, edge pixels,
clipped fraction. Flat→v7 A/B (`ab_flat`), v6→v7 source-change (`v6_vs_v7`), per-frame
DOF stats (`dof`), macro/crown camera stats, `dark_stroke` and `scalp_coverage` ROI
diagnostics, reference records and bloom/halation stats are included.

- **Crown/parting scalp-coverage diagnostics (`scalp_coverage`, new, objective)**:
  fixed pixel ROIs at 1920x1080; before = decoded round-39 v6 JPEG in `v6/`, after =
  decoded round-40 v7 JPEG in `frames/` (both JPEG-decoded, same decoder; no mixed
  raw/JPEG domain). **PRIMARY `pink_bright` (bright-pink/skin)** = R>0.48 & R−G>0.07 &
  G−B>0.045 & B/R<0.80 & luma>0.40 & G/R<0.88 (0..1 display-referred sRGB; red/pink
  dominance + low blue ratio + bright; excludes neutral/brown hair highlights and
  dark rootlets); **`skin_bright` (broad sensitivity)** = luma≥0.55 & warm (R−B≥0.06,
  R≥G) & saturation≤0.45 (also catches bright hair highlights); **`dark_hair`** =
  luma<0.28 (dark hair/stubble coverage); `hair_stubble_cover_pct` = 100−pink_bright_pct
  (non-bright-pink rest; a coverage proxy, not real follicle coverage). This lookdev
  block uses its own documented ROIs/classes, independent of the generator's quick
  ROIs/mask.

  | key | primary | ROI (x0,y0,x1,y1) | bright-pink px v6→v7 | bright-pink % v6→v7 | mean luma v6→v7 | dark hair/stubble % v6→v7 | cover % v6→v7 | bright-pink red. |
  |---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | yes | 93600 | 43080→7437 | 46.03→7.95 | 0.4013→0.3955 | 21.74→21.41 | 53.97→92.05 | +82.7% |
| bubble-ponytail-macro-crown | yes | 90200 | 20348→6979 | 22.56→7.74 | 0.3207→0.3145 | 51.95→52.31 | 77.44→92.26 | +65.7% |
| chignon-macro-part | yes | 68400 | 45852→38746 | 67.04→56.65 | 0.4651→0.4443 | 15.92→14.05 | 32.959999999999994→43.35 | +15.5% |
| braid-macro-part | yes | 64600 | 41514→33496 | 64.26→51.85 | 0.4567→0.4388 | 11.09→10.04 | 35.739999999999995→48.15 | +19.3% |
| chignon-crown | yes | 28600 | 19799→15642 | 69.23→54.69 | 0.4834→0.4597 | 11.3→10.17 | 30.769999999999996→45.31 | +21.0% |
| soft-waves-macro-part | no | 78376 | 15408→10554 | 19.66→13.47 | 0.3077→0.2976 | 50.65→52.65 | 80.34→86.53 | +31.5% |
| wolf-cut-macro-part | no | 78376 | 17931→17311 | 22.88→22.09 | 0.3398→0.3391 | 30.81→30.67 | 77.12→77.91 | +3.5% |
| curly-macro-part | no | 78376 | 27976→20791 | 35.69→26.53 | 0.3509→0.3355 | 45.38→46.43 | 64.31→73.47 | +25.7% |

  **Crown-macro totals (2 keys, primary target)**: bright-pink 63428→14416
  (**77.3% lower**); bright-pink 34.5092%→7.8433%; broad bright-skin
  12.4543%→8.4706% (32.0%); mean luma 0.361→0.355;
  dark hair/stubble 36.5642%→36.5734%; cover 65.4908%→92.1567%.
  **Primary 5 keys**: 170593→102300 (40.0%), mean luma 0.4254→0.4106 (unweighted mean of per-ROI means; pixel-weighted primary 0.4100→0.3974, crown 0.3617→0.3557, all-8 0.3788→0.3677).
  **All 8 ROIs**: 231908→150956 (34.9%). Per-key: sleek-long 43080→7437
  (82.7%), 46.03%→7.95%; bubble-ponytail 20348→6979 (65.7%),
  22.56%→7.74%; chignon-macro-part 45852→38746 (15.5%), mean luma
  0.4651→0.4443, broad bright-skin 29579→10248; braid-macro-part
  41514→33496 (19.3%), mean luma 0.4567→0.4388; chignon-crown
  19799→15642 (21.0%); soft-waves 31.5%, wolf-cut 3.5%, curly 25.7%.
  **Verdict**: crown-macro bright-pink px 63428->14416 (77.3% lower; task-213 target >=40-60% met on this ROI/class); bright-pink 34.5%->7.8% of ROI; broad bright-skin (luma>=0.55) 12.5%->8.5% (+32.0% lower; also catches bright hair highlights); mean luma 0.3610->0.3550; dark hair/stubble 36.6%->36.6%; cover 65.5%->92.2%. Parting/crown-view pink-bright: chignon-macro-part +15.5%, braid-macro-part +19.3%, chignon-crown +21.0% (modest; residual pink at lower front hairline). All 8 ROIs: 231908->150956 (+34.9%).
  These are objective pixel-class counts in fixed ROIs, not a perceptual score; the
  bright-pink class is a coverage proxy (also sensitive to bright scalp-coloured
  pixels), not a skin segmentation. **Crown patch: reduced, not fixed**; parting pink
  bands only modestly reduced; residual pink at the lower front hairline.

- **Dark-stroke ROI diagnostics (`dark_stroke`, v6→v7 non-regression; the v5 pre-fix
  baseline 8,085 is history)**: fixed ROIs at 1920x1080; luma Rec.709 display-referred
  0..1; before = decoded v6 JPEG in `v6/`, after = decoded v7 JPEG in `frames/` (both
  JPEG-decoded). Primary keys: chignon-macro-part (560,880,920,1070), braid-macro-part
  (520,860,900,1030), chignon-crown (740,700,960,830); secondary: soft-waves/wolf-cut/
  curly-macro-part (518,864,922,1058).

  | key | primary | `<0.10` v6→v7 | `<0.12` v6→v7 | `<0.20` v6→v7 | mean luma v6→v7 | longest continuous dark run px |
  |---|---|---|---|---|---|---|
| chignon-macro-part | yes | 813→787 | 1715→1453 | 5538→3946 | 0.4651→0.4443 | 5→7 |
| braid-macro-part | yes | 132→179 | 366→447 | 2826→2152 | 0.4567→0.4388 | 2→2 |
| chignon-crown | yes | 23→69 | 131→218 | 1228→901 | 0.4834→0.4597 | 1→2 |
| soft-waves-macro-part | no | 66→36 | 238→168 | 11099→11797 | 0.3077→0.2976 | 2→1 |
| wolf-cut-macro-part | no | 20→12 | 48→28 | 1627→1460 | 0.3398→0.3391 | 2→1 |
| curly-macro-part | no | 209→164 | 579→485 | 14013→14642 | 0.3509→0.3355 | 3→3 |

  **Primary totals**: `<0.10` 968→1035 (-6.9% vs v6; the v6 post-fix
  baseline is already far below the v5 pre-fix 8,085), `<0.12` 2212→2118,
  `<0.20` 9592→6999, mean luma 0.465→0.4448. Longest continuous
  `<0.10` horizontal dark run 5→7 px — a continuous band/rope
  would produce long runs; short runs mean the remaining dark px are stubble dashes/
  rootlets; **no new black band**. **Verdict**: dark-stroke remains gone/stable after the task-213 crown/stubble/scalp-occlusion change: v6->v7 primary-ROI dark<0.10 px 968->1035 (+6.9% vs v6; v6 is already the post-task-210 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 5->7 px (short stubble dashes, no new black band); dark<0.20 9592->6999; mean luma 0.4650->0.4448
  Round-39 history (v5→v6, decoded JPEG, before v5 was removed from this tree):
  primary `<0.10` 8,085→968 (−88.0%), `<0.12` 10,820→2,212, `<0.20` 20,347→9,592;
  chignon-macro-part 4,366→813 (then 813→787 here), braid-macro-part
  2,777→132 (then 132→179), chignon-crown 942→23 (then 23→69). Cause/fix
  in §1 (body skin UV/atlas + eye branch, NOT hair).
- **Hair-mask v7 studio** over the 67 frames: mean luma 0.180–0.440
  (aggregate 0.274); edge energy 0.0288–0.0751 (aggregate 0.0452);
  high-frequency energy 0.0209–0.0516 (aggregate 0.0316); 8×8 local contrast
  0.0360–0.0742 (aggregate 0.0506). Macro+crown subset (17 frames): mean
  luma 0.2571; edge 0.0471; HF 0.0324; hair pixels mean 841,700. Crown macro
  (2): mean luma 0.2819; edge 0.0639; hair px mean 414,080.
- **A/B flat→v7** over the 20 flat pairs: mean hair-mask luma shift +0.66%
  (aggregate); edge-energy ratio 1.063; HF ratio 1.059; ranges 1.035–1.136 /
  1.038–1.143. Grain + bloom/tone; no sharpening/texture synthesis.
- **v6→v7** (round-39 v6 JPEG evidence, task-210 sources q91/q83 vs round-40 v7,
  task-213 sources q91/q83 — **same quality settings; JPEG-domain source-change
  comparison, not a post A/B**): hair mean luma change -0.1095% avg, hair edge ratio
  0.966, HF ratio 0.980, hair mean abs diff 3.14/255 (range 2.51–3.83);
  background mean abs diff 0.47/255; background edge/HF ratios
  1.942/1.603 avg (background edge ratio inflated because the v6 defocused
  backdrop edge energy is only ~0.00027; absolute v7 background edge energy ≤0.001
  vs hair 0.03–0.07 — no backdrop change; descriptive only). Not a quality score.
- **DOF integrity v7**: 0/67 frames report blurred hair pixels (hair pinned to CoC 0
  before JPEG encoding); mean 1,503,182 pixels/frame blurred; 560,406 far/near
  non-hair subject pixels blurred in total; focus 0.24–1.614 m; depth from one
  extra 1x `Depth32Float` pass per view. Macro cameras 0.271–0.721 m at 24 deg; crown
  macro camera 0.65 m. **Caveat**: "background defocused" is meaningful only where a
  real backdrop exists (base views with head/backdrop, `macro-part`, `macro-crown`);
  the hair-only macros (`macro-braid`, `macro-end`) blur only the empty clear-colour
  gradient. `macro-part` non-hair subject blur 0–149 px → head/scalp essentially
  sharp; `macro-crown` is head-included (95,012 / 107,220 non-hair subject px blurred
  at the far head rim/torso). v2 background-layer proof (round 35): HF ratio 0.221,
  edge 0.979.
- **Bloom/halation**: 67/67 frames have highlight pixels above threshold (sum
  4,615,760); mean added 0.77/255, maximum added 42.6/255
  (bounded by max_added 0.40 linear); additive, hair-weighted, not part of hair-mask
  statistics.
- **Reference whole-image** statistics over the 8 references (face/background/model
  included, NOT directly comparable to hair-mask render stats): mean luma
  0.196–0.861; edge energy 0.0043–0.0142; high-frequency energy 0.0018–0.0085; 8×8
  local contrast 0.0130–0.0269. Reference photographs are much softer than the crisp
  ribbon renders.
- **No perceptual metric** (LPIPS/FID/user study) was computed; none of these numbers
  can establish photorealism. Higher edge/HF energy is not "more realistic".

## 5. What would actually be needed to revisit the verdict

1. **Strand-level hair**: orders-of-magnitude more fibres, true fibre silhouette, taper,
   split ends, flyaways, frizz and hairline baby hairs; real multi-filament geometry
   (not shading bands); denser irregular follicle stubble/root emergence with scalp
   contact shadows; real crown/whorl coverage (the round-40 shadow + radial stubble is
   a visual mitigation, not follicles); groom authoring and LOD.
2. **Physically credible light transport**: deep/ray-traced self-shadow, multiple
   scattering, fibre transmission, contact shadows on skin/backdrop; studio area
   lights/HDRI.
3. **Photoreal head and skin**: real skin micro-detail/SSS (atlas data reaches the
   shader, but resolution + analytic BSDF are not photoreal), natural eyes/brows/lashes,
   expression; hairline/parting/crown solved together with the scalp; clothing and
   full-character composition.
4. **Camera/colour pipeline**: ray-traced lens bokeh/aperture shape, calibrated
   exposure/tone-mapping, real studio backdrop; sensor-realistic grain.
5. **Matched reference validation**: references matching style/pose/lighting/camera
   incl. macro close-ups; pre-registered perceptual study with explicit thresholds.

Until 1–5 exist, the honest label is **stylised hair look-dev / synthetic mannequin**,
not "photoreal".

## 6. Round-40 changes, crown/parting scalp fix, diagnostics, and reproduce

- **Crown/parting pink fix (task-213, 3 files; no new controls/schema/presets; hair
  guide topology unchanged)**: `hair_scalp.rs` — STUB_TARGET 5,600→**7,000** (budget
  6,500–7,500; candidates 12k→16k); crown/whorl priority two-scale **+4.6** (whorl
  18–66 mm) **+2.0** core (≤30 mm); seam weight 3.4→**1.4** (keeps ~2,480 seam stubs
  to protect the dark-stroke ROI); cluster-size bias at whorl actually yields ≈47.6/47.6/4.8% sizes 1/2/3 (bias toward 1–2-stub clusters, NOT 2–3 as an earlier draft said; canonical 1,436/2,996/2,568; unintended inversion documented, no test asserts it); whorl-radial sweep
  variation (80% blend toward hash-chosen radial+swirl); lengths 1.2–**7.0 mm** with
  crown bias; new test `crown_stubble_is_denser_tighter_and_whorl_radial`.
  `female_material.wgsl` — **scalp root shadow**: localised mask (whorl/top cap
  y>0.79 + narrow centre-part band |x|<0.03, z 0.02–0.112, y>0.756) blends skin colour
  toward fixed shadowed hair-bearing tone (0.285, 0.23, 0.185) (mix 0.92·shadow)
  instead of multiplying; crown 1.0 / cap 0.70 / part 0.85; face/forehead below
  hairline, eyes/brows untouched (close-up MAD chignon 0.21/255, soft-waves
  0.06/255). `hair_ribbons.rs` — tests only; `density.rs` unchanged (contact cap
  20/96, floor 0.84375); hair_generator 18f30811…, hair_ribbons.wgsl c5c71dec…,
  female_hair 47d379c4… unchanged.
- **Scalp-coverage diagnostics**: added `scalp_coverage` to metrics/summary/README/
  tests; 8 fixed ROIs (2 crown macros + 5 macro-part + chignon-crown); classes above;
  independent sips→BMP JPEG recompute guard (decoder tolerance documented: bright-pink
  chroma thresholds can flip near-threshold pixels between ImageIO and Rust `image`
  decoders; mean luma tight, crown reduction ≥40% confirmed from recomputed values);
  tests guard before/after/ROI/arithmetic/v7 lower/mean luma not up.
- **Dark-stroke diagnostics re-baselined to v6→v7**: v6 is the post-fix baseline;
  added longest-continuous-dark-run (`dark_run_max_px`) band metric and v5 pre-fix
  baseline record (8,085); verdict states "remains gone/stable ... no new black band";
  tests/selfcheck guard non-regression, band metric and absolute low count.
- **v6/ + v6-v7 sheet**: 28 round-39 v6 frames (20 flat + 8 scalp/dark-stroke
  diagnostic) on task-210 sources, q91/q83; v7 same quality; `v6-v7-sheet.jpg` is
  JPEG-domain source-change, not a post A/B. `v5/` was removed (history in rubric).
- **Frozen hashes**: hair_scalp.rs **0a3a8c4f…**, female_material.wgsl
  **061c1ff5…**, hair_ribbons.rs **9f334055…** (tests only), density.rs 4c496efd…,
  hair_generator.rs 18f30811…, hair_ribbons.wgsl c5c71dec…, female_hair.rs 47d379c4…;
  lookdev sources hair_lookdev.rs, camera.rs, metrics.rs, sheet.rs, post.rs, args.rs,
  provenance.rs, refs.rs; tools/render_hair_lookdev.py, tools/test_hair_lookdev.py;
  all 42 sources / 149 outputs are hashed in `provenance.json`. docs/hair-ribbons.md
  **fe7c879b18bf5e6a…** at final refresh (lookdev provenance; includes the task-213
  Round-40 section + round-40 v7 addendum). Task-213 final gallery: 46 presets
  rest+relaxed rebuilt on the final tree, validation PASS, determinism 0 mismatches
  within the documented gallery tolerance, 0 flags, 35.4 MiB; **minima
  0.2393/0.2645/0.2393, floors 0.22/0.22/0.21, margins +0.0193/+0.0445/+0.0293**;
  ribbons 20/20, density 2/2, full lib 331 passed, catalogue geometry PASSED,
  Python gallery 41 OK / presets 14 OK.
- **Skin microdetail verification (round 37, unchanged)**: verified ACTIVE —
  `female_material.wgsl` samples the atlas parameter half (`material_uv = uv +
  (0.5,0)`): `parameters.r` roughness → `skin_area_highlight` GGX (0.15–0.9),
  `parameters.g` oil/sebum, `parameters.b` microheight → `filtered_microheight`
  normal gradient; `atlas_for_parameters` packs them from FaceParameters
  (`skin_pores=1.0`, `skin_makeup=1.0`). Not tint-only; no new wiring/material
  edits or post-space pores added. Generated eyes/brows/lashes untouched.
- **Reproduce**:
  ```sh
  cargo build --release -p voxy_app --example hair_lookdev
  target/release/examples/hair_lookdev --self-test
  python3 tools/render_hair_lookdev.py            # render + 8 reference boards + README/summary/provenance
  python3 tools/test_hair_lookdev.py              # manifest, docs, scalp/dark diagnostics, JPEG recompute, determinism rerun
  ```
- **Gates at final run**: see `.../lookdev/logs/` (test log, selftest, clippy, fmt-check,
  git-diff-check).
