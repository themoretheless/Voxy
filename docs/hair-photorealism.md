# Hair photorealism: honest acceptance rubric, current status and reference boards

**Status (round 41, task-216/217; look-dev v8): the current hair result is still stylised
studio look-dev on a synthetic mannequin, NOT photorealistic.** It is not a photoreal
human-hair render, no photograph-reference validation has been performed, and all
presentation work is **image-space post**: it does not change hair geometry, BSDF,
lighting, AO/self-shadow or physics and adds no hair detail. Round 41 (v8) keeps the
round-36 post chain **unchanged** and rebuilds on the frozen **task-216** sources
(cluster-bias fix, denser seam/front stubble, baby-hair wisps, extended hairline shadow;
the round-40 task-213 crown/scalp root-shadow and round-39 task-210 body-skin UV/eye-branch
fixes are retained; hair guide topology unchanged). It adds **2 new `macro-hairline`
views** (chignon, high-ponytail; head-included front hairline/temple close-up, 24°,
~0.35 m) and **extends `scalp_coverage` to 12 fixed ROIs** (2 crown macros + 2 hairline
macros + 5 macro-part + chignon-crown + 2 front-hairline/lower-part bands; bright-pink/
skin px & %, mean luma, dark hair/stubble coverage, v7/ vs v8 decoded JPEGs) and re-checks
the dark-stroke fix (`dark_stroke`: v7→v8 non-regression; v7 is the post-fix baseline;
the v5 pre-fix baseline 8,085 is history). **Hairline/parting outcome: lower-front bands + parting
bright-pink materially reduced; hairline-macro ROI bright-pink essentially unchanged;
baby-hair wisps present but subtle — reduced, NOT fixed** (hairline macros
306131→298879, 2.4% lower — did NOT materially drop; front-hairline/
lower-part bands 32911→21886, 33.5%; chignon-macro-part bright-pink
56.65%→31.31%, braid-macro-part 51.85%→36.47%; residual pink at the
lower front hairline). Crown patch stays reduced-not-fixed (71.6% vs v7). The plan remains to stop
calling this work "photoreal" — historical names are kept for continuity only.

Evidence: [`docs/engine-status-2026-12-12/hair/lookdev/`](engine-status-2026-12-12/hair/lookdev/README.md)
(69 v8 frames = 50 base + 15 macro + 2 crown macro + 2 hairline macro, 1920x1080 4x MSAA
on Metal; 20 flat-grey A/B captures; **30 round-40 v7 before-frames in `v7/` = 20 flat +
8 scalp/dark-stroke diagnostic + 2 hairline-macro before-frames**; `v7-v8-sheet.jpg`;
`macro-contact-sheet.jpg`; `crown-contact-sheet.jpg`; **`hairline-contact-sheet.jpg`**;
10 depth/CoC maps (5 keys incl. both hairline macros); 8 reference boards (4 base + 4
macro, unchanged); `scalp_coverage` (12 ROIs) and `dark_stroke` diagnostics; **38.44 MiB**,
42 sources / 152 outputs; budget 37–40 MiB). Reference photos and
credits: `.../lookdev/references/CREDITS.md`.

## 1. How to read this rubric

Each criterion is marked with a blunt status and the concrete defect visible in the
committed frames. "Not met" means the criterion is a visible obstacle to reading the
image as a photograph; "partial" means some mechanism exists (e.g. analytic
self-shadow, multi-filament ribbon shading, scalp stubble geometry, depth-CoC DOF)
but is far from a photographic match. No perceptual similarity metric, user study or
calibrated capture was run, so there is **no perceptual score** here and none should
be inferred from the descriptive diagnostics in §4. Macro/crown/hairline views are not
a fix: they are closer, hair-focused evidence that makes the remaining defects more
visible. The 8 reference boards are qualitative prompts — not calibrated matches.

Round-41 presentation layers, all image-space and all **not** evidence of realism:

- **v8 = round-36 post chain unchanged** (no new post parameter): portrait chain
  (procedural backdrop/floor/practical discs blurred as a background layer,
  hair-weighted linear bloom + warm halation, refined filmic tone/contrast/saturation,
  vignette, deterministic 2/255 grain) **plus** round-36 subject-aware depth-CoC DOF:
  one extra 1x `Depth32Float` pass per view is read back (linear view depth, near
  0.01 m, far 10 m); focus = camera target distance; `CoC_px = 9*clamp((rel-0.22)/
  (1-0.22),0,1)^1.3`; pixels blend toward a Gaussian-blurred copy (sigma 4.05 px) by
  `coc/max_coc`. **Hair-mask pixels are pinned to CoC 0 before JPEG encoding**; no
  frame (0/69) reports blurred hair pixels. In-focus face/eyes stay sharp; far
  background, far non-hair subject and near foreground are defocused.
- **DOF limits (unchanged)**: depth-driven image-space CoC blend after the render, not
  ray-traced lens bokeh; no aperture/cat-eye shape; no fake foreground occlusion; not
  a physically modelled lens. It is *not* used to soften hair: hair is pinned sharp.
- **Macro/crown/hairline views and DOF caveat**: `macro-braid` = hair-only 24 deg
  plait/strand body; `macro-end` = hair-only lowest tip cluster (chignon ends are tucked
  in the bun); `macro-part` = head-included 24 deg top-front crown/parting/hairline
  closeup; `macro-crown` = head-included 24 deg top view of the crown/whorl for
  `sleek-long` and `bubble-ponytail` (2 frames, ~0.65 m); **NEW `macro-hairline`** =
  head-included 24 deg front hairline/temple close-up for `chignon` and `high-ponytail`
  (2 frames, ~0.35 m; camera front, slightly above-right; framed on the front
  hairline/upper-forehead/temple box), exposing baby-hair wisps, the front-hairline
  pink band and the hairline silhouette. Cameras are refit from the framed
  hair-subset/head boxes (0.27–0.72 m, 24 deg). The hair-only macros (`macro-braid`,
  `macro-end`) have **no real backdrop** — their "background" is only the empty
  **clear-colour gradient** (blurred pixels are that clear field; "background
  defocused" is vacuous there). `macro-part`, `macro-crown`, `macro-hairline` and base
  head/backdrop views have a real backdrop. In `macro-part` only **0–149** non-hair
  subject pixels (far crown/scalp rim) get CoC → head/scalp **essentially sharp**;
  `macro-crown` is head-included and the far head rim/torso is defocused (95,012 /
  107,220 non-hair subject px blurred); **`macro-hairline` is head-included front
  hairline/temple: real backdrop defocused (1.1–1.3 M px), face/forehead/upper forehead
  in focus (non-hair subject blur 0 px)**. Macro/crown/hairline frames are JPEG q83
  (base q91). `crown-contact-sheet.jpg` / `hairline-contact-sheet.jpg` show the crown
  and hairline macros.
- **Round-41 hairline/parting fix (task-216; source-only)**: (a) fixes the round-40
  whorl cluster-size bias (near-whorl clusters are now actually 2–3 stubs); (b) raises
  seam/front-hairline stubble and the total stub budget (STUB_TARGET exactly 8,000,
  test range 7,600–8,500; seam weight 1.4→1.8; front-hairline/temple priority
  +2.4); (c) adds **baby-hair wisps** — exactly 700 fine short curved hairs (456
  candidates; clusters 1–2 = 212/488; 3.1–8.0 mm, radius 0.07–0.20 mm, 2–4
  segments, bent/curled, swept down/outward, lighter pigment ×0.72/exposure
  0.50–0.82) along the front hairline (mask includes temple, but all 700 selected
  wisps are on the front hairline; zero temple-only); (d) extends the localised
  scalp root shadow: centre-part band |x| 8–45 mm (coefficient 0.85→0.78 at x=0
  but widened; total deeper), lower-front hairline rim 0.52, temple bands 0.48,
  all ×0.92 (target (0.29,0.245,0.205)); NOT forehead/face; close-up non-hair MAD
  chignon/soft-waves 0.22/0.06/255.
  No new controls/schema/presets; hair guide topology unchanged. Measured with this
  lookdev's own fixed ROIs/classes (independent of the generator's quick ROIs; see
  `docs/hair-ribbons.md` Round-41 section for the exact source change and the
  generator's numbers): **hairline macros** (2 new, front hairline + temples + upper
  forehead): bright-pink 306131→298879 px (**2.4% lower — essentially
  unchanged; did NOT materially drop**), bright-pink 58.0894%→56.7133% of ROI,
  mean luma 0.4623→0.4599, broad bright-skin 1.7% lower, dark
  hair/stubble 22.7539%→23.088%, non-pink cover 41.9106%→43.2867%.
  **Why flat**: the hairline-macro ROI is forehead-dominated and the extended hairline
  root shadow is localised/soft (max ~0.5 mix, no forehead/face darkening); the material
  pink drops are in the lower-front bands and parting below. **Front-hairline/lower-part bands** (lower bands of the
  chignon/braid macro-part ROIs): 32911→21886 px (**33.5% lower**),
  59.4061%→39.5054% of ROI, mean luma 0.4462→0.438; per band:
  chignon-lower 17416→10737 (38.3%; 60.47%→37.28%),
  braid-lower 15495→11149 (28.0%; 58.25%→41.91%). **Parting bands**:
  chignon-macro-part 38746→21419 (44.7%), bright-pink 56.65%→31.31%,
  mean luma 0.4443→0.439; braid-macro-part 33496→23560 (29.7%),
  51.85%→36.47%, mean luma 0.4388→0.4381; chignon-crown 15642→11063
  (29.3%); secondary soft-waves 13.8%, wolf-cut 2.1%, curly 46.3%.
  **Crown macros** (retained from round 40): 14416→4098 (71.6%),
  7.8433%→2.2296%, mean luma 0.355→0.355. Primary-9 totals
  441342→380905 (13.7%); all 12 ROIs 489998→418118 (14.7%).
  **Residual/baby-hair read**: bright-pink dropped materially on the **lower-front
  bands** (chignon-lower 38.3%, braid-lower 28.0%) and the **parting** bands
  (chignon-macro-part 44.7%, braid-macro-part 29.7%, chignon-crown 29.3%), but
  the **hairline-macro ROI is essentially unchanged** (2.4%) and the lower front
  hairline is **still pinkish**; baby-hair wisps are **present but subtle** — they read
  as short fine dark dashes/wisps along the hairline/temple, not a full feathered
  fringe; the hairline silhouette is still fairly circular; crown patch stays
  reduced-not-fixed. **Reduced, not fixed.**
- **Dark-stroke root cause (task-210 A/B, NOT hair; round-39 fix, retained)**: the
  thick dark zigzag at the parting was NOT hair. With ALL ribbons+stubble hidden
  (`R39_HIDE=all`) the same pure-black angular band persisted on the bald body scalp;
  real cause = the **skin shader's iris branch + atlas sampling on mixed scalp/face
  UV-boundary triangles** (UV interpolation sweeps through the iris/eye UV rectangle
  u0.1–0.3, v0.004–0.044), with `shade_face` contact shading on top (disabling it
  alone: chignon 4,367→2,834 (−35%), braid 2,778→1,135 (−59%), band persisted).
  **Fix (task-210, 2 files, no hair geometry change)**: flat `eye_patch` vertex guard
  on the eye branch + clamped `skin_texel` fallback in `female_material.wgsl`; contact
  absorption cap 20/96 in `hair_ribbons/density.rs` (old dense-contact loss ≤96 of 128
  → old hair_visibility ≥0.25 — the earlier ~0.06 quote was the unreachable 1−120/128
  clamp value; new floor 1−20/128 = **0.84375**). Round-39 measured v5→v6 (decoded
  JPEG): primary-ROI `<0.10` **8,085→968 (−88.0%)**, chignon-macro-part 4,366→813,
  braid-macro-part 2,777→132, chignon-crown 942→23; round-40 v6→v7: 968→1,035 (+6.9%),
  longest run 5→7 px, no new band. **Round-41 v7→v8 non-regression** (v7 = post-fix
  baseline; denser stubble/baby-hair pixels can add legitimate dark px): primary
  `<0.10` **1035→1156 (-11.7% vs v7; far below the v5 pre-fix baseline
  8,085)**, `<0.12` 2118→2379, `<0.20` 6999→8760, mean luma
  0.4448→0.4418; chignon-macro-part 787→928, braid-macro-part
  179→177, chignon-crown 69→51. Longest continuous `<0.10`
  horizontal dark run (a band/rope would be long; stubble dashes short):
  **7→6 px** — no new black band; remaining dark px are
  stubble/baby-hair/rootlet pixels + residual. The dark zigzag remains gone.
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
  2,157 scalp triangles / 0.03258 m². Task-213 raised the crown/whorl priority
  (two-scale +4.6/+2.0, STUB_TARGET 7,000, seam 3.4→1.4) + scalp root-shadow tint;
  task-216 changes these hairline/seam/cluster rules as above.
- **v7-before and v7-v8 sheet are NOT a post A/B**: post parameters are identical in
  v7 and v8; **both are q91 base / q83 macro** (same JPEG quality settings), so `v7/`
  vs v8 is a **JPEG-domain source-change comparison**: hair mean luma change
  -0.1167%, hair edge ratio 0.971, HF ratio 0.985, hair mean abs diff
  3.15/255 (range 2.48–3.83); background mean abs diff 0.47/255,
  background edge/HF ratios 1.943/1.603 avg. **Background caveat**: the v7
  defocused backdrop edge energy is only ~0.0003, so the background edge ratio is
  noisy (per-view up to ~3× on back views); absolute background edge energy stays
  tiny vs hair 0.03–0.07 and background MAD is only ~0.5/255 — no backdrop change;
  descriptive only. **The 2 hairline-macro before-frames had no v7 macro-hairline
  view**: they were captured with the round-40 v7 sources + the new macro-hairline
  camera (camera-only addition; same post/lighting; v7 frozen hashes verified at
  capture). These are not quality scores.

There is no sharpening, cloning, texture synthesis, AI detail, post-space pores,
HDRI, area-light/shadow pass, lighting rebalance or material-constant change.
Round-41 changes are the task-216 cluster-bias fix + denser seam/front stubble +
baby-hair wisps + extended hairline shadow, the 2 hairline macros and the extended
`scalp_coverage` diagnostics; post is unchanged from round 36.

## 2. Acceptance rubric — current status (round 41, after task-216 hairline/stubble fix)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-41 look-dev frames (incl. macros/crown/hairline + references) | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — improved, still not met** | Task-207 raises gathered/braid sub-fibres **4→6** (phase 1.05, lane inner_base ×1.28 cap 0.30, lobe wobble 0.08–0.33, gap 0.66, exposure 0.78–1.14, tint amp 0.30, tangent/normal jitter ×1.28/1.30; fringe 2/default 3; topology unchanged). In `braid-macro-braid` the code uses 6 sub-fibres, but the **visual change is subtle / not clearly discernible at review scale** (v4→v5 hair MAD 0.97/255, 4.1% px >8); the braid still reads as a **twisted ribbon bundle** of flat strips, not individual free plait strands; gaps are painted; no per-fibre silhouette or fibre-level taper. `soft-waves-macro-braid` shows broad parallel painted stripes; `wolf-cut-macro-braid` stacked ribbon ends (softened) and criss-cross strips. The macro reference (`board-macro-braid`, bridal plait with pearls) shows the gap: loose strands, flyaways, real depth/translucency and fibre-level highlights. Task-216 adds short baby-hair wisps at the hairline, not strand-level body hair. | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, anti-aliasing and LOD; order-of-magnitude more groom detail/budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — dark zigzag gone (body-UV artifact, not hair); hairline/parting pink reduced, baby-hair wisps present but sparse; crown/parting reduced NOT fixed; still not met** | **Dark zigzag** (pre-existing "dark crossing ribbon stroke"): proved NOT hair — body skin UV/atlas + iris-branch artifact; task-210 fix removes it (v5→v6 8,085→968, −88.0%); round 41 keeps it gone (v7→v8 1035→1156; longest continuous dark run 7→6 px; no new black band; high stubble dark px are legitimate rootlets/baby hairs). **Hairline/parting (task-216)**: **2 new `macro-hairline` views** (chignon, high-ponytail; head-included front hairline/temple, ~0.35 m) expose baby-hair wisps — fine short curved dark hairs along the hairline/temple are **present but sparse** and read as short dashes/wisps, not a feathered baby-hair fringe; the **hairline-macro ROI bright-pink is essentially unchanged** (306131→298879, 2.4% lower — did NOT materially drop; forehead-dominated ROI + localised/soft shadow), while the **front-hairline/lower-part bands** 32911→21886 (33.5%; chignon-lower 38.3%, braid-lower 28.0%) and **parting** **chignon-macro-part** bright-pink 56.65%→31.31% (44.7%), **braid-macro-part** 51.85%→36.47% (29.7%), chignon-crown 29.3% dropped materially — **but the lower front hairline is still pinkish**, scalp/stubble gaps and smooth mannequin skin remain, hairline silhouette is still fairly circular, no real follicle/root emergence. **Crown patch** (round-40 task-213) stays reduced-not-fixed: 14416→4098 (71.6%), 7.8433%→2.2296%, mean luma 0.355→0.355; crown/whorl stubble is now 2–3-stub clusters (task-216 bias fix), STUB_TARGET 7,000→8,000–8,500, seam weight 1.4→2.4–3.0, front-hairline/temple band, baby-hair wisps, extended hairline root shadow; no dark cap/rope. `board-macro-part` reference (hands braiding roots along a parted scalp) shows real scalp texture/root emergence. | Groomed hairline with irregular density/angle, real baby-hair cards/strands, real scalp/parting solution (dense follicles, root emergence, soft shadow), crown-patch/whorl coverage; calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — weak; criss-cross strips remain** | Task-207 flyaway restraint: direction `up·(0.55+0.45r) + side·(r−0.5)·0.65 + back·(r−0.5)·0.45` (was 1.25/0.90), amplitude 4–14 mm (was 6–23), release 0.35–0.75, sideways curl 0.18, long guides (>0.35 m) ×0.82, extra `fly_long` radius −0.12 / exposure −0.12 / visibility −0.10. The code reduces input amplitude/direction (displacement can reach ~1.38× amplitude), but the v5 **visual change is subtle** (v4→v5 hair mean abs diff 0.93/255, 1.49% px >8) and the **long straight criss-cross strips remain essentially unchanged**. Still: flyaway wisps are ribbon strips (flat, translucent, pale at grazing angles), not a frizz cloud of individual light-catching fibres; long-style silhouettes read as a smooth mass; flyaway count/curvature range is small. Task-216 baby-hair wisps are short hairline/temple hairs, not free-flying silhouette flyaways. Macro references show natural loose stray fibres/halo. | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — approximate** | AO + analytic directional self-shadow + two-lobe dual scattering are baked into vertex `color.a`/the analytic BSDF; braid interstices and a soft sheen are visible, but shadows read as painted darkening; the macros show flat overlapping ribbon sheets without internal fibre-level shadow depth; rim/back light is a broad analytic glow, not light through individual fibres; no ray-traced self-shadow, no real multiple scattering, no soft shadow of hair on forehead/neck/scalp, no translucency through wisp tips. Round-39 contact-absorption cap (`density.rs`, 20/96 units; floor 0.84375) reduces over-darkening at roots; round-40/41 add a localised **scalp root-shadow colour blend** (crown/whorl + extended hairline/temple + lower centre-part; not a light-transport model; no cast shadows from the denser stubble or baby hairs). Bloom/halation is additive glow; depth-CoC is focus. | Ray-traced/deep shadowing, proper multiple-scattering model, transmission through thin fibres, contact shadows/AO coupled to the actual groom and lights. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial — tips improved, still not met** | Task-207 soft tapered tips: WGSL `tip_alpha = 1 − 0.85·smoothstep(0.90, 1.0, arc)` multiplied into coverage (1.0 ≤0.90, 0.575 at 0.95, 0.15 at tip), stacking with geometric taper, round-37 pigment/exposure blend, `tip_dim`, CPU `tip_alpha_fade` tests. The alpha fade **works** — ends fade into finer tapered translucent wisps and the stacked-tab look is softened — but the trade-off is that **visible ends recede/soften**: hair-mask coverage drops soft-waves-macro-end 741,095→676,698 px (−8.7%) and braid-macro-end 179,287→168,963 px (−5.8%), visible ends receding ~7% of frame height (intentional end softening/cut-shorter effect; NOT "length unchanged"). Still not met: grazing tips still read pale/grey and slightly ghostly against the dark backdrop; highlights are broad smooth bands; `salt-and-pepper` reads as speckled noise; several presets share a plastic sheen; no cuticle flake/roughness breakup; stubble uniformly dark; bloom is image-space glow. Round-40/41 scalp root shadow is a skin-colour blend (not hair material). | Per-fibre pigment and highlight variation, cuticle/melanin optics, calibrated tone-mapping/colour management, reference-matched colour/lighting, highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved; skin microdetail verified active; body-skin UV/eye-branch fix; scalp hairline shadow partial** | Best generated-eye path active: `FemaleEyeSurface` generated meshes + sclera/iris mip textures with directional studio reflections, offline occlusion, legacy globes removed; complexion uses parameter-aware `atlas_for_parameters` (pores/makeup layers; defaults `skin_pores=1.0`, `skin_makeup=1.0`); brows/lashes are FaceFeatures geometry. Round-37 verification stands: pore/microheight/roughness data is **not tint-only** — `female_material.wgsl` samples the atlas parameter half (`parameters.r` roughness → `skin_area_highlight` GGX, `.g` oil/sebum, `.b` microheight → `filtered_microheight` normal gradient); no fake post pores. Round-39 fixed the mixed scalp/face UV-boundary triangles taking the iris branch (`eye_patch` guard + clamped `skin_texel` fallback): dark zigzag gone, eyes/brows/face unchanged visually. Round-40/41 scalp root shadow darkens the whorl/top-cap/centre-part and now the lower front hairline/temple (soft, moderate; NOT forehead/face; close-up non-hair MAD verified ≤~1/255 in task-216); the hairline macros expose smooth mannequin forehead/temple skin, sparse short baby hairs and simple brows/lashes; face/forehead visually unchanged (closeup non-hair background MAD small). **Still not met**: `macro-part`/`macro-crown`/`macro-hairline` expose smooth flat mannequin scalp/skin, residual pink at the lower hairline, simple mouth/expression, uncanny proportions. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — presentation/framing improved (image-space only)** | Round-41 adds 2 `macro-hairline` front-hairline/temple frames and keeps 15 macro + 2 crown macros (24 deg, 0.27–0.72 m; `macro-part`/`macro-crown`/`macro-hairline` head-included, `macro-braid`/`macro-end` hair-only; hairline ~0.35 m) + round-36 depth-CoC DOF (all 69 frames, 0 hair px blurred; mean 1,494,940 px/frame; 560,356 far/near non-hair subject px; focus 0.24–1.614 m; macro-part non-hair blur 0–149 px; crown macro 202,232 non-hair subject px; hairline macro foreground face in focus 0 px, backdrop defocused) + round-35 portrait chain (backdrop/pool/bokeh, hair-weighted bloom/halation 69/69 bounded; tone/vignette/grain). Still missing: ray-traced lens bokeh/aperture shape, real HDRI/area lights, shadows on skin/backdrop, bounce, measured veiling glare; depth-CoC is an image-space approximation after the render; backdrop procedural; grain uniform; the 5 DOF keys/10 maps retired 3 earlier keys (braid-closeup, braid-macro-braid, soft-waves-macro-end) to make budget room. References show natural soft light/lens. | Real studio HDRI/area-light rig with soft shadows/bounce, real lens model with aperture/DOF/bokeh, matched backdrop, calibrated exposure/tone-mapping. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met (not attempted as a calibrated match)** | **8 reference boards** (unchanged from round 38): 4 base style boards + 4 macro close-up boards (`macro-braid` vs `braid-macro-braid` = bridal plait with pearls; `macro-curly` vs `curly-macro-braid` = face-included curly portrait; `macro-part` vs `chignon-macro-part` = hands braiding roots along a parted scalp; `macro-end` vs `soft-waves-macro-end` = pale wavy blonde hair/loose tips on a light backdrop). Macro pairs are closer in framing and make the gaps concrete (fibre detail, loose strands, natural scalp/roots, soft translucent tips, real light/lens), but they are still **different person, hair type/colour, lighting, lens, depth of field and post** in every pair; every macro board prints **NOT A CALIBRATED MATCH**. No matched-capability capture, no calibrated photometric comparison, no perceptual/similarity score, no user study. | Matched-capability captures (same style/pose/colour/lighting/lens incl. macro), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render). |

**Bottom line: 0 of 8 criteria are met.** Round 41 reduces the hairline/parting pink
exposure and adds baby-hair wisps, but does not cross a photorealism threshold.
**Hairline/parting: reduced, NOT fixed.** With the task-216 cluster-bias fix + denser
seam/front stubble + baby-hair wisps + extended hairline shadow: **hairline macros**
bright-pink 306131→298879 (2.4% lower — **essentially unchanged, did NOT
materially drop**; 58.0894%→56.7133% of ROI; mean luma 0.4623→0.4599);
**front-hairline/lower-part bands** 32911→21886 (**33.5%**; chignon-lower
38.3%, braid-lower 28.0%); **parting** chignon-macro-part 56.65%→31.31%
(44.7%), braid-macro-part 51.85%→36.47% (29.7%), chignon-crown 29.3%.
Baby-hair wisps are **present but subtle**; the lower front hairline is **still
pinkish**; hairline silhouette still fairly circular; scalp/stubble gaps and mannequin
skin remain. **Crown patch** stays
reduced-not-fixed: 14416→4098 (71.6% vs v7), 7.8433%→2.2296%,
mean luma 0.355→0.355. **The dark zigzag remains gone** — it was a body
skin UV/atlas + eye-branch artifact (NOT hair); v7→v8 primary `<0.10` 1035→1156
(-11.7%; far below the v5 pre-fix 8,085), longest continuous dark run
7→6 px (no new black band), `<0.20` 6999→8760.
**Strand detail** remains partial: 6-sub-fibre braid is subtle (MAD 0.97/255, 4.1% px
>8) and still a twisted ribbon bundle; **flyaways** are subtle (MAD 0.93/255, 1.49%
px >8; long straight criss-cross strips remain essentially unchanged); **tips** fade
into finer wisps but recede visible ends (−8.7%/−5.8% coverage; ~7% frame height) and
still read pale at grazing angles; **head/skin/eyes** remains not met (generated eyes
active; pore/microheight/roughness atlas data verified reaching the body shader;
mannequin skin/scalp/temple exposed by macros; scalp shadow is a colour blend, not
follicles); shadow/translucency approximate; colour partial; composition/lighting
partial (DOF and framing improved; no HDRI/area lights/ray-traced bokeh); **reference
match not met** (8 boards, uncalibrated, no perceptual score). The verdict is
unchanged: **stylised look-dev on a synthetic mannequin, not photorealism.**

## 3. Reference boards — licensed photographs, qualitative only

There are **8 boards** in `.../lookdev/reference-boards/`: 4 base style boards (round
34) and 4 macro close-up boards (round 38), unchanged in round 41. Each board has the
v8 render on the left, the licensed Pexels photograph on the right, credit captions
and a printed mismatch note. Originals, license, EXIF notes and per-board notes:
`.../lookdev/references/CREDITS.md`.

### Base style boards (4)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon with dark parting stubble in studio light (v8: pink band reduced, not fixed); different texture/pose/colour. |

### Macro close-up boards (4, round 38)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| macro-braid | `braid-macro-braid` (hair-only macro) | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | Reference: close-up bridal plait with pearl pins against skin/wedding dress, soft daylight, shallow DOF; render: hair-only 24-deg macro of synthetic low rope plait on a dark studio gradient. Different braid construction, pearls, person, skin, light, lens, post. |
| macro-curly | `curly-macro-braid` (hair-only macro) | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | Reference: close-up portrait of a person with dense defined dark curls (face, makeup, studio key light); render: hair-only 24-deg macro of synthetic ribbon curls without a face. Different person, curl definition/density, face, light, lens, post. |
| macro-part | `chignon-macro-part` (head-included macro) | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | Reference: close-up of hands braiding roots along a parted scalp (natural hair/skin, hands); render: synthetic mannequin crown/parting with short stubble dashes over a shadowed pink scalp band (v8: bright-pink 44.7% lower overall, residual lower-front pink), smooth mannequin skin. Reference is a hairline/parting/roots close-up, not a clean parted-scalp macro; different person/hair/skin/hands/light/lens/post. |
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

`.../lookdev/metrics.json` records, per v8 frame, display-referred statistics over the
hair mask (hair-only render vs flat clear colour): mean/percentile Rec.709 luma, mean
RGB, saturation, edge energy, high-frequency energy, 8×8 local contrast, edge pixels,
clipped fraction. Flat→v8 A/B (`ab_flat`), v7→v8 source-change (`v7_vs_v8`), per-frame
DOF stats (`dof`), macro/crown/hairline camera stats, `dark_stroke` and `scalp_coverage`
ROI diagnostics, reference records and bloom/halation stats are included.

- **Hairline/crown/parting scalp-coverage diagnostics (`scalp_coverage`, extended to 12
  fixed ROIs)**: before = decoded round-40 v7 JPEG in `v7/`, after = decoded round-41
  v8 JPEG in `frames/` (both JPEG-decoded, same decoder; no mixed raw/JPEG domain).
  **PRIMARY `pink_bright` (bright-pink/skin)** = R>0.48 & R−G>0.07 & G−B>0.045 &
  B/R<0.80 & luma>0.40 & G/R<0.88 (0..1 display-referred; red/pink dominance + low blue
  ratio + bright; excludes neutral/brown hair highlights and dark rootlets);
  **`skin_bright` (broad sensitivity)** = luma≥0.55 & warm & saturation≤0.45 (also
  catches bright hair highlights); **`dark_hair`** = luma<0.28 (dark hair/stubble/
  baby-hair coverage); `hair_stubble_cover_pct` = 100−pink_bright_pct (coverage proxy,
  not real follicle coverage). This lookdev block uses its own documented ROIs/classes,
  independent of the generator's quick ROIs/mask. **2 hairline before-frames** were
  captured with the round-40 v7 sources + the new macro-hairline camera (camera-only
  addition; same post/lighting).

  | key | primary | ROI (x0,y0,x1,y1) | bright-pink px v7→v8 | bright-pink % v7→v8 | mean luma v7→v8 | dark hair/stubble % v7→v8 | cover % v7→v8 | bright-pink red. |
  |---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | yes | 93600 | 7437→1433 | 7.95→1.53 | 0.3955→0.3943 | 21.41→22.09 | 92.05→98.47 | +80.7% |
| bubble-ponytail-macro-crown | yes | 90200 | 6979→2665 | 7.74→2.95 | 0.3145→0.3156 | 52.31→52.42 | 92.26→97.05 | +61.8% |
| chignon-macro-part | yes | 68400 | 38746→21419 | 56.65→31.31 | 0.4443→0.439 | 14.05→16.2 | 43.35→68.69 | +44.7% |
| braid-macro-part | yes | 64600 | 33496→23560 | 51.85→36.47 | 0.4388→0.4381 | 10.04→10.98 | 48.15→63.53 | +29.7% |
| chignon-crown | yes | 28600 | 15642→11063 | 54.69→38.68 | 0.4597→0.4571 | 10.17→11.29 | 45.31→61.32 | +29.3% |
| soft-waves-macro-part | no | 78376 | 10554→9099 | 13.47→11.61 | 0.2976→0.2998 | 52.65→52.31 | 86.53→88.39 | +13.8% |
| wolf-cut-macro-part | no | 78376 | 17311→16950 | 22.09→21.63 | 0.3391→0.339 | 30.67→30.8 | 77.91→78.37 | +2.1% |
| curly-macro-part | no | 78376 | 20791→11164 | 26.53→14.24 | 0.3355→0.3363 | 46.43→46.83 | 73.47→85.76 | +46.3% |
| chignon-macro-hairline | yes | 238000 | 137412→137485 | 57.74→57.77 | 0.4678→0.4678 | 22.68→22.66 | 42.26→42.23 | -0.1% |
| high-ponytail-macro-hairline | yes | 289000 | 168719→161394 | 58.38→55.85 | 0.4567→0.4519 | 22.81→23.44 | 41.62→44.15 | +4.3% |
| chignon-macro-part-lower | yes | 28800 | 17416→10737 | 60.47→37.28 | 0.4436→0.43 | 14.15→17.82 | 39.53→62.72 | +38.3% |
| braid-macro-part-lower | yes | 26600 | 15495→11149 | 58.25→41.91 | 0.4487→0.4459 | 8.72→9.97 | 41.75→58.09 | +28.0% |

  **Crown-macro totals (2 keys)**: bright-pink 14416→4098 (71.6%
  lower); bright-pink 7.8433%→2.2296%; broad bright-skin
  8.4706%→10.7176% (-26.5%); mean luma 0.355→0.355;
  dark hair/stubble 36.5734%→36.9782%; cover 92.1567%→97.7704%.
  **Hairline macros (2 new keys)**: bright-pink 306131→298879 (**2.4%
  lower — essentially unchanged; did NOT materially drop**; chignon flat, high-ponytail
  −4.3%; forehead-dominated ROI + localised/soft shadow); bright-pink
  58.0894%→56.7133%; broad bright-skin 1.7% lower; mean luma
  0.4623→0.4599; dark hair/stubble 22.7539%→23.088%; cover
  41.9106%→43.2867%. **Front-hairline/lower-part bands (2 new keys)**:
  32911→21886 (**33.5% lower**); 59.4061%→39.5054%; mean luma
  0.4462→0.438; chignon-lower 17416→10737 (38.3%), braid-lower
  15495→11149 (28.0%). **Primary 9 keys**: 441342→380905 (13.7%),
  mean luma 0.43→0.4266. **All 12 ROIs**: 489998→418118 (14.7%).
  Per-key: chignon-macro-part 38746→21419 (44.7%; 56.65%→31.31%, mean
  luma 0.4443→0.439), braid-macro-part 33496→23560 (29.7%;
  51.85%→36.47%, mean luma 0.4388→0.4381), chignon-crown 15642→11063
  (29.3%); soft-waves 13.8%, wolf-cut 2.1%, curly 46.3%.
  **Verdict**: crown-macro bright-pink px 14416->4098 (71.6% lower); hairline-macro bright-pink 306131->298879 (2.4% lower; essentially unchanged — did NOT materially drop; the ROI is forehead-dominated and the extended shadow is localised/soft (does not darken the forehead); bright-pink 58.1%->56.7% of ROI, mean luma 0.4623->0.4599, dark hair/stubble 22.8%->23.1%); front-hairline/lower-part: chignon-lower 60.5%->37.3% (+38.3%), braid-lower 58.2%->41.9% (+28.0%); parting/crown-view: chignon-macro-part 56.6%->31.3% (+44.7%), braid-macro-part 51.9%->36.5% (+29.7%), chignon-crown 54.7%->38.7% (+29.3%); all 12 ROIs 489998->418118 (+14.7%).
  These are objective pixel-class counts in fixed ROIs, not a perceptual score; the
  bright-pink class is a coverage proxy, not a skin segmentation. **Hairline/parting:
  reduced, not fixed** (lower-front/parting pink materially reduced; hairline-macro ROI
  essentially unchanged; lower front hairline still pinkish; baby-hair wisps subtle);
  **crown patch: reduced, not fixed**.

- **Dark-stroke ROI diagnostics (`dark_stroke`, v7→v8 non-regression; the v5 pre-fix
  baseline 8,085 is history)**: fixed ROIs at 1920x1080; luma Rec.709 display-referred
  0..1; before = decoded v7 JPEG in `v7/`, after = decoded v8 JPEG in `frames/` (both
  JPEG-decoded). Primary keys: chignon-macro-part (560,880,920,1070), braid-macro-part
  (520,860,900,1030), chignon-crown (740,700,960,830); secondary: soft-waves/wolf-cut/
  curly-macro-part (518,864,922,1058).

  | key | primary | `<0.10` v7→v8 | `<0.12` v7→v8 | `<0.20` v7→v8 | mean luma v7→v8 | longest continuous dark run px |
  |---|---|---|---|---|---|---|
| chignon-macro-part | yes | 787→928 | 1453→1725 | 3946→5066 | 0.4443→0.439 | 7→6 |
| braid-macro-part | yes | 179→177 | 447→459 | 2152→2571 | 0.4388→0.4381 | 2→2 |
| chignon-crown | yes | 69→51 | 218→195 | 901→1123 | 0.4597→0.4571 | 2→4 |
| soft-waves-macro-part | no | 36→58 | 168→181 | 11797→11661 | 0.2976→0.2998 | 1→2 |
| wolf-cut-macro-part | no | 12→18 | 28→55 | 1460→1562 | 0.3391→0.339 | 1→2 |
| curly-macro-part | no | 164→180 | 485→561 | 14642→14865 | 0.3355→0.3363 | 3→2 |

  **Primary totals**: `<0.10` 1035→1156 (-11.7% vs v7; the v7 post-fix
  baseline is already far below the v5 pre-fix 8,085), `<0.12` 2118→2379,
  `<0.20` 6999→8760, mean luma 0.4448→0.4418. Longest continuous
  `<0.10` horizontal dark run 7→6 px — a continuous band/rope
  would produce long runs; short runs mean the remaining dark px are stubble dashes /
  baby-hair/rootlet pixels; **no new black band**. **Verdict**: dark-stroke remains gone/stable after the task-216 cluster-bias/denser-stubble/baby-hair/hairline-shadow change: v7->v8 primary-ROI dark<0.10 px 1035->1156 (+11.7% vs v7; v7 is already the post-task-213 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 7->6 px (short stubble dashes, no new black band); dark<0.20 6999->8760; mean luma 0.4448->0.4418
  History (decoded JPEG): v5→v6 primary `<0.10` 8,085→968 (−88.0%), `<0.12`
  10,820→2,212, `<0.20` 20,347→9,592; v6→v7 968→1,035 (+6.9%), `<0.12` 2,212→2,118,
  `<0.20` 9,592→6,999, longest run 5→7 px; v7→v8 above (chignon-macro-part
  787→928, braid-macro-part 179→177, chignon-crown
  69→51). Cause/fix in §1 (body skin UV/atlas + eye branch, NOT hair).
- **Hair-mask v8 studio** over the 69 frames: mean luma 0.180–0.439
  (aggregate 0.276); edge energy 0.0288–0.0754 (aggregate 0.0457);
  high-frequency energy 0.0210–0.0518 (aggregate 0.0320); 8×8 local contrast
  0.0364–0.0746 (aggregate 0.0511). Macro+crown+hairline subset (19
  frames): mean luma 0.2635; edge 0.0482; HF 0.0332; hair pixels mean 833,680.
  Crown macro (2): mean luma 0.2826; edge 0.0646; hair px mean 415,888.
- **A/B flat→v8** over the 20 flat pairs: mean hair-mask luma shift +0.65%
  (aggregate); edge-energy ratio 1.063; HF ratio 1.059; ranges 1.035–1.136 /
  1.038–1.143. Grain + bloom/tone; no sharpening/texture synthesis.
- **v7→v8** (round-40 v7 JPEG evidence, task-213 sources q91/q83 vs round-41 v8,
  task-216 sources q91/q83 — **same quality settings; JPEG-domain source-change
  comparison, not a post A/B**): hair mean luma change -0.1167% avg, hair edge ratio
  0.971, HF ratio 0.985, hair mean abs diff 3.15/255 (range 2.48–3.83);
  background mean abs diff 0.47/255; background edge/HF ratios
  1.943/1.603 avg (background edge ratio inflated because the v7 defocused
  backdrop edge energy is only ~0.0003; absolute background edge energy stays tiny vs
  hair 0.03–0.07 — no backdrop change; descriptive only). Not a quality score.
- **DOF integrity v8**: 0/69 frames report blurred hair pixels (hair pinned to CoC 0
  before JPEG encoding); mean 1,494,940 pixels/frame blurred; 560,356 far/near
  non-hair subject pixels blurred in total; focus 0.24–1.614 m; depth from one
  extra 1x `Depth32Float` pass per view. Macro cameras 0.271–0.721 m at 24 deg; crown
  macro 0.65 m; **hairline macro ~0.35 m** (chignon/high-ponytail). **Caveat**:
  "background defocused" is meaningful only where a real backdrop exists (base views
  with head/backdrop, `macro-part`, `macro-crown`, `macro-hairline`); the hair-only
  macros (`macro-braid`, `macro-end`) blur only the empty clear-colour gradient.
  `macro-part` non-hair subject blur 0–149 px → head/scalp essentially sharp;
  `macro-crown` is head-included (far head rim/torso); **`macro-hairline` head-included
  front hairline/temple: face/forehead in focus (non-hair subject blur 0 px), backdrop
  defocused (1.1–1.3 M px)**. v2 background-layer proof (round 35): HF ratio 0.221,
  edge 0.979. DOF key set 5 keys / 10 maps (chignon-macro-part, 2 crown macros, 2
  hairline macros); earlier braid-closeup / braid-macro-braid / soft-waves-macro-end
  maps retired for budget.
- **Bloom/halation**: 69/69 frames have highlight pixels above threshold (sum
  5,046,811); mean added 0.82/255, maximum added 42.6/255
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
   contact shadows; real crown/whorl and hairline coverage (the round-40/41 shadow +
   denser stubble + sparse baby-hair wisps are visual mitigations, not follicles);
   groom authoring and LOD.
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

## 6. Round-41 changes, hairline/baby-hair fix, diagnostics, and reproduce

- **Hairline/parting fix (task-216, source-only; no new controls/schema/presets; hair
  guide topology unchanged)**: (a) whorl cluster-size bias fixed (proper offset; near-
  whorl clusters actually 2–3 stubs); (b) denser seam/front-hairline/temple stubble
  (seam weight 1.4→1.8; front-hairline/temple priority +2.4; STUB_TARGET exactly
  8,000, test range 7,600–8,500; +700 baby wisps = 8,700); (c) **baby-hair wisps**
  — 700 fine short curved hairs (456 candidates; clusters 1–2 = 212/488; 3.1–8.0 mm,
  radius 0.07–0.20 mm, 2–4 segments, bent/curled, swept down/outward, lighter
  pigment ×0.72/exposure 0.50–0.82; integrated in existing stubble/ribbon mesh;
  hairline band; all 700 front hairline, 0 temple-only; no face/ear/neck);
  (d) localised scalp root shadow extended: centre-part band |x| 8–45 mm
  (coefficient 0.85→0.78 at x=0, wider band), front hairline rim 0.52, temple 0.48,
  ×0.92 target (0.29,0.245,0.205); NOT forehead/face; close-up non-hair MAD
  verified). Exact source change/number in `docs/hair-ribbons.md` Round-41 section.
- **New `macro-hairline` views**: `chignon-macro-hairline`, `high-ponytail-macro-hairline`
  — head-included 24 deg front hairline/temple close-up, camera ~0.35 m, framed on the
  front hairline/upper-forehead/temple box (camera front, slightly above-right);
  `hairline-contact-sheet.jpg`. `wolf-cut` hairline view dropped (2 presets) to keep
  the evidence in the 38–39.5 MiB target. The 2 v7 before-frames for these views were
  captured with the round-40 v7 sources + the new macro-hairline camera (camera-only
  addition; same post/lighting; v7 frozen hashes verified).
- **Extended `scalp_coverage`**: 12 fixed ROIs (2 crown + 2 hairline + 3 parting + 2
  front-hairline/lower-part + 3 secondary); new `hairline_keys`, `lower_keys`,
  `hairline_totals`, `lower_totals`; verdict covers crown/hairline/lower/parting;
  independent sips→BMP JPEG recompute guard for all 12 ROIs (decoder tolerance
  documented; mean luma tight; hairline/lower/crown reductions confirmed from
  recomputed values); tests guard per-key lower/luma, totals ≥10%/≥15%, and task-216
  chignon/braid bright-pink targets (≤~45% / ≤~44%).
- **`dark_stroke` v7→v8 non-regression**: v7 is the post-fix baseline; v5 pre-fix
  8,085 history; longest-continuous-dark-run band metric; verdict "remains gone/
  stable ... no new black band"; guards non-regression, band metric, absolute low
  count, `v7/` before-frames.
- **`v7/` + `v7-v8-sheet.jpg`**: 30 round-40 v7 before-frames (20 flat + 8
  scalp/dark-stroke diagnostic + 2 hairline before); 20 flat pairs; same q91/q83
  settings; post unchanged. `v6/` was removed (history in rubric).
- **Frozen hashes**: hair_scalp.rs **9d326920…**, female_material.wgsl
  **30d8ad53…**, hair_ribbons.rs **a4e68bed…** (tests + wisp generation as
  applicable), density.rs 4c496efd… (contact cap 20/96 kept), hair_generator.rs
  18f30811…, hair_ribbons.wgsl c5c71dec…, female_hair.rs 47d379c4…; lookdev sources
  (hair_lookdev.rs, camera.rs, metrics.rs, sheet.rs, post.rs, args.rs, provenance.rs,
  refs.rs), tools/render_hair_lookdev.py, tools/test_hair_lookdev.py and all 42
  sources / 152 outputs are hashed in `provenance.json`. `docs/hair-ribbons.md`
  **02226689……** at final refresh (includes the task-216 Round-41 section + the
  round-41 v8 addendum). **Task-216 final gallery**: 46 presets rest+relaxed rebuilt on
  the final tree, validation PASS, determinism 0 mismatches within the documented
  tolerance, 0 flags, 35.4 MiB, binary 7fdbb2cb…; **minima 0.2378/0.2649/0.2378,
  floors 0.22/0.22/0.21 (unchanged), margins +0.0178/+0.0449/+0.0278**; ribbons 21/21,
  density 2/2, full lib 332 passed, catalogue geometry PASSED, Python gallery 41 OK /
  presets 14 OK.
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
  python3 tools/test_hair_lookdev.py              # manifest, docs, scalp/hairline/dark diagnostics, JPEG recompute, determinism rerun
  ```
- **Gates at final run**: see `.../lookdev/logs/` (test log, selftest, clippy, fmt-check,
  git-diff-check).
