# Hair studio look-dev v8 — hairline macro views, extended scalp-coverage diagnostics, baby-hair evidence, honest rubric (task-217, round 41)

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader look-dev exercise, not a photoreal
> human-hair result; there is no photograph-reference validation, no perceptual score,
> and no claim of photorealism. Round 41 (v8) keeps the round-36 post chain **unchanged**
> (portrait post + real-depth-CoC subject-aware DOF, hair pinned sharp), rebuilds on the
> frozen **task-216** sources (cluster-bias fix, denser seam/front stubble, baby-hair wisps,
> extended hairline shadow; the round-40 task-213 crown/scalp tint and round-39 task-210
> body-skin UV/iris-branch dark-zigzag fixes are retained; hair guide topology unchanged),
> adds **2 new `macro-hairline` views** (chignon, high-ponytail; head-included front
> hairline/temple close-up, 24°, ~0.35 m) and **extends `scalp_coverage` to 12 fixed
> ROIs** (2 crown macros + 2 hairline macros + 5 macro-part + chignon-crown + 2
> front-hairline/lower-part bands; bright-pink/skin px & %, mean luma, dark hair/stubble
> coverage, v7/ vs v8 decoded JPEGs). It also re-checks the dark-stroke fix
> (`dark_stroke`: v7→v8 non-regression; v7 is the post-fix baseline; the v5 pre-fix
> baseline is history). Round-38/39/40 source polish is unchanged from the corrected
> notes; the 4+4 reference boards are unchanged. Round-40 v7 evidence is kept in `v7/`;
> `v7-v8-sheet.jpg` is a **JPEG-domain source-change before/after, not a post A/B** (same
> quality settings). Rubric: [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

## What is new in v8 (round 41)

- **Hairline/parting fix (task-216, source-only)**: fixes the round-40 whorl cluster-size
  bias (now 2–3-stub clusters near the whorl), raises seam/front-hairline stubble and the
  total stub budget, adds **baby-hair wisps** (fine short curved hairs at the front
  hairline/temple) and extends the localised **scalp root shadow** to the lower front
  hairline/temple + lower front centre-part (away from the forehead/face). See
  `docs/hair-ribbons.md` Round-41 section for the exact source change and measurements.
  **Outcome (measured below): parting + lower-front bands bright-pink materially reduced**
  (chignon-macro-part −44.7%, braid-macro-part −29.7%; chignon-lower −38.3%,
  braid-lower −28.0%); **hairline-macro ROI bright-pink essentially unchanged** (2.4% lower;
  chignon flat, high-ponytail −4.3%; forehead-dominated ROI + localised/soft shadow, it did
  not materially drop); baby-hair wisps present but subtle; crown reduced-not-fixed; 0/8.
- **NEW `macro-hairline` views** (2 frames): `chignon-macro-hairline`,
  `high-ponytail-macro-hairline` — head-included front hairline/temple close-up, 24°,
  ~0.35 m; exposes the baby-hair wisps, front-hairline pink band, temples and hairline
  silhouette. New `hairline-contact-sheet.jpg` (2 presets × 1 view). `wolf-cut` was
  dropped to keep the evidence in the 38–39.5 MiB target (2 hairline presets).
- **Extended `scalp_coverage` diagnostics** in `metrics.json` / `summary.json`: 12 fixed
  ROIs at 1920x1080 — 2 crown macros, 2 hairline macros, 5 macro-part, chignon-crown,
  and 2 **front-hairline/lower-part** bands (lower bands of the chignon/braid macro-part
  ROIs). Classes on display-referred sRGB (0..1): **`pink_bright` (PRIMARY,
  bright-pink/skin)** = R>0.48 & R−G>0.07 & G−B>0.045 & B/R<0.80 & luma>0.40 & G/R<0.88;
  **`skin_bright` (broad sensitivity)** = luma≥0.55 & warm (R−B≥0.06, R≥G) & sat≤0.45;
  `dark_hair` = luma<0.28 (dark hair/stubble/baby-hair coverage); `hair_stubble_cover_pct`
  = 100−pink_bright_pct (non-bright-pink rest; coverage proxy, NOT real follicle coverage).
  before = decoded round-40 v7 JPEG in `v7/`, after = decoded round-41 v8 JPEG in
  `frames/` (both JPEG-decoded, same decoder).
- **v7 before-frames in `v7/` (30)**: 20 flat + 8 scalp/dark-stroke diagnostic + **2
  hairline-macro before-frames**. There was no macro-hairline view in v7, so the 2 hairline
  before-frames were captured with the **round-40 v7 sources + the new macro-hairline
  camera** (camera-only addition; same post/lighting; v7 frozen hashes verified at capture).
  `v7-v8-sheet.jpg` = 20 flat pairs (JPEG-domain source-change; same q91/q83).
- **Counts: 69 frames** = 50 base + 15 macro (5×3) + 2 crown macro + 2 hairline macro.
- **Dark stroke still gone / non-regression**: v7→v8 primary-ROI dark<0.10 px
  1035→1156 (-11.7% vs v7; v7 is the
  post-task-213 fixed baseline, far below the v5 pre-fix 8,085). The body-skin UV/atlas +
  eye-branch fix is retained; round-41's stubble/baby-hair/shadow change does not
  reintroduce the zigzag (longest continuous dark run
  7→6 px).
- **Round-38/39/40 source polish unchanged from the corrected notes** (modest effects;
  verifier38 measurements): soft tip alpha **works** but recedes visible ends (hair-mask
  coverage −8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame
  height); 6-sub-fibre braid **subtle** — the visual change is subtle at review scale (hair MAD 0.97/255, 4.1% px >8; still twisted
  ribbon bundle); flyaway restraint **subtle** (MAD 0.93/255, 1.49% px >8; long straight
  criss-cross strips remain essentially unchanged; displacement can reach ~1.38× amplitude);
  the round-38 dark-stroke mitigation attempt was not visibly reduced — the shipped
  v4→v5 frames do not show the claimed reduction and the dark core was at least as dark/wide as v4 (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38)
  — superseded by the task-210 root-cause fix. **Round-37 stubble v2 baseline** before
  task-213: 5,600 clustered stubs in 1–3-stub clusters; tangent-plane jitter ±0.55 mm/axis
  primary (≈±0.78 mm radial) / ±2.25 mm/axis mates (≈±3.18 mm radial); crown/whorl +2.8
  smooth falloff 20–75 mm (≈0.84 at 55 mm); hairline +1.0; 2,157 scalp triangles /
  0.03258 m². Task-213 raised crown/whorl priority (two-scale +4.6/+2.0), STUB_TARGET
  5,600→7,000, seam 3.4→1.4 + root-shadow tint; task-216 fixes the cluster bias, denser
  seam/front stubble, baby-hair wisps and extended hairline shadow as above.
- **Depth-CoC DOF unchanged** (round-36 chain; DOF caveats kept): one extra 1x
  `Depth32Float` pass per view, read back to linear depth (near 0.01 m, far 10 m),
  focus = camera target distance, `CoC_px = 9*clamp((rel-0.22)/(1-0.22),0,1)^1.3`,
  pixels blended toward a Gaussian-blurred copy (sigma 4.05 px) by coc/max_coc.
  Hair-mask pixels are pinned to CoC 0 before JPEG encoding; 0/69 frames report blurred
  hair pixels. **DOF caveat**: hair-only macros (`macro-braid`, `macro-end`) blur only
  the empty clear-colour gradient (no real backdrop); `macro-part`, `macro-crown`,
  `macro-hairline` and base head/backdrop views have a real backdrop. `macro-part`
  non-hair subject blur is 0–149 px (head/scalp essentially sharp); `macro-crown` is
  head-included (far head rim/torso defocused); **`macro-hairline` is head-included
  front hairline/temple: real backdrop defocused (1.1–1.3 M px), face/forehead in focus
  (non-hair subject blur 0 px)**.
- **No new post parameters, no new lights/material controls, no fake detail**: no
  sharpening, cloning, texture synthesis, AI detail, post-space pores or copied photos;
  no HDRI/area lights/shadows; lighting rig unchanged from rounds 34–40.

## Crown/parting/hairline scalp-coverage diagnostics (objective, v7 → v8)

ROIs (1920x1080): 2 crown macros — sleek-long (780,480,1040,840), bubble-ponytail
(800,440,1020,850); 2 hairline macros — chignon (430,730,1280,1010), high-ponytail
(450,640,1300,980); macro-part — chignon (560,880,920,1070), braid (520,860,900,1030),
soft-waves/wolf-cut/curly (518,864,922,1058); chignon-crown (740,700,960,830);
front-hairline/lower-part — chignon-lower (560,990,920,1070), braid-lower
(520,960,900,1030). Crown-macro ROIs are inside the hair/scalp; hairline ROIs are the
front hairline + temples + upper forehead band; `before` = decoded v7 JPEG in `v7/`,
`after` = decoded v8 JPEG in `frames/` (both JPEG domain; no mixed raw/JPEG).

**Task-216 context**: Round-41 task-216 fix (3 files; no new controls/schema/presets; guide topology unchanged): hair_scalp.rs 9d326920 - (1) cluster-bias inversion fixed: near_whorl=1-smooth01((d-35mm)/30mm); cluster_size=1+(near_whorl+h*(2.999-near_whorl)) -> near-whorl d<35mm only sizes 2-3 ([0,~1,110,~1,670] chignon; was 47.6/47.6/4.8% 1/2/3); overall main sizes 1/2/3=606/2,922/4,472; (2) STUB_TARGET 7,000->8,000 (candidates 18k; range 7,600-8,500), seam weight 1.4->1.8 (~3,060 seam stubs), lower-front/temple priority +1.0->+2.4; (3) dedicated baby-hair wisps: separate R2 sampling in hairline/temple band -> 700 baby stubs (456 candidates; clusters 1-2=212/488), length 3.1-8.0mm, radius 0.07-0.20mm, 2-4 segments, bend 0.30-0.75, swept down/outward, lighter pigment x0.72 & exposure 0.50-0.82; hairline/temple band only (no face/ear/sideburn/neck); same stubble mesh/indices/samples. female_material.wgsl 30d8ad53 - Round-41 scalp root-shadow extension: centre-part band widened |x| 30->45mm, deepened (part max 1.0), plus soft lower-front hairline rim (max 0.52; y>=0.770, z 0.072-0.120, |x|<0.09) and temple bands (0.48; |x| 0.066-0.118), crown/cap unchanged; neutral shadow target (0.29,0.245,0.205) at mix 0.92*shadow; face/forehead below hairline, eyes/brows untouched. hair_ribbons.rs a4e68bed - tests (cluster bias; baby_hair_wisps_are_fine_curved_and_hairline_only; count ranges 8,500-9,300 total / 7,600-8,500 main); density.rs unchanged (cap 20/96); hair_generator 18f30811/wgsl c5c71dec/female_hair 47d379c4 unchanged. Generator quick q93 A/B (their ROIs/mask): chignon-macro-part 56.64%->31.33% (-44.7%), luma 0.444->0.439; braid 51.86%->36.48% (-29.6%), luma 0.439->0.438; sleek-long 4.44%->0.19%; bubble-ponytail 10.44%->4.99%; closeups MAD chignon 0.22 / soft-waves 0.06; dark-stroke chignon <0.10 786->929 (<=1.25x787=984), braid 179->177, longest run 9 px, no rope/cap; budget main 8,000+baby 700=8,700 stubs, stubble verts 61,800 of 1,880,232=3.29%. Residuals: lower-front part/hairline still warm/pinkish (reduced, not gone); mean luma roughly flat in parting; pink fraction primary; baby wisps subtle at macro scale; 0/8. This lookdev block measures the shipped v8 frames with its own fixed ROIs/classes (independent of the generator quick ROIs/mask).

| key | group | ROI px | bright-pink px v7→v8 | bright-pink % v7→v8 | broad bright-skin % v7→v8 | mean luma v7→v8 | dark hair/stubble % v7→v8 | cover % v7→v8 | bright-pink red. |
|---|---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | crown | 93600 | 7437→1433 | 7.95→1.53 | 11.15→13.77 | 0.3955→0.3943 | 21.41→22.09 | 92.05→98.47 | 80.7% |
| bubble-ponytail-macro-crown | crown | 90200 | 6979→2665 | 7.74→2.95 | 5.7→7.55 | 0.3145→0.3156 | 52.31→52.42 | 92.26→97.05 | 61.8% |
| chignon-macro-part | parting | 68400 | 38746→21419 | 56.65→31.31 | 14.98→29.46 | 0.4443→0.439 | 14.05→16.2 | 43.35→68.69 | 44.7% |
| braid-macro-part | parting | 64600 | 33496→23560 | 51.85→36.47 | 12.74→17.28 | 0.4388→0.4381 | 10.04→10.98 | 48.15→63.53 | 29.7% |
| chignon-crown | crown-parting-view | 28600 | 15642→11063 | 54.69→38.68 | 33.0→32.63 | 0.4597→0.4571 | 10.17→11.29 | 45.31→61.32 | 29.3% |
| chignon-macro-hairline | hairline | 238000 | 137412→137485 | 57.74→57.77 | 45.41→45.38 | 0.4678→0.4678 | 22.68→22.66 | 42.26→42.23 | -0.1% |
| high-ponytail-macro-hairline | hairline | 289000 | 168719→161394 | 58.38→55.85 | 43.3→41.96 | 0.4567→0.4519 | 22.81→23.44 | 41.62→44.15 | 4.3% |
| chignon-macro-part-lower | front-hairline-lower | 28800 | 17416→10737 | 60.47→37.28 | 10.71→25.27 | 0.4436→0.43 | 14.15→17.82 | 39.53→62.72 | 38.3% |
| braid-macro-part-lower | front-hairline-lower | 26600 | 15495→11149 | 58.25→41.91 | 14.08→18.97 | 0.4487→0.4459 | 8.72→9.97 | 41.75→58.09 | 28.0% |
| soft-waves-macro-part | parting | 78376 | 10554→9099 | 13.47→11.61 | 1.77→2.54 | 0.2976→0.2998 | 52.65→52.31 | 86.53→88.39 | 13.8% |
| wolf-cut-macro-part | parting | 78376 | 17311→16950 | 22.09→21.63 | 3.21→3.44 | 0.3391→0.339 | 30.67→30.8 | 77.91→78.37 | 2.1% |
| curly-macro-part | parting | 78376 | 20791→11164 | 26.53→14.24 | 6.16→11.95 | 0.3355→0.3363 | 46.43→46.83 | 73.47→85.76 | 46.3% |

**Crown-macro (2 keys)**: bright-pink px 14416→4098 (+71.6% reduction); bright-pink 7.8433%→2.2296%; broad bright-skin 8.4706%→10.7176% (-26.5%); mean luma 0.355→0.355 (+0.0%); dark hair/stubble 36.5734%→36.9782%; cover 92.1567%→97.7704%.

**Hairline macros (2 keys, new)**: bright-pink px 306131→298879 (+2.4% reduction); bright-pink 58.0894%→56.7133%; broad bright-skin 44.2533%→43.5055% (+1.7%); mean luma 0.4623→0.4599 (+0.5%); dark hair/stubble 22.7539%→23.088%; cover 41.9106%→43.2867%.

**Front-hairline/lower-part bands (2 keys, new)**: bright-pink px 32911→21886 (+33.5% reduction); bright-pink 59.4061%→39.5054%; broad bright-skin 12.3303%→22.2437% (-80.4%); mean luma 0.4462→0.438 (+1.8%); dark hair/stubble 11.5415%→14.0523%; cover 40.5939%→60.4946%.

**Primary (9 keys)**: bright-pink px 441342→380905 (+13.7% reduction); bright-pink 47.5687%→41.0546%; broad bright-skin 30.5597%→32.544% (-6.5%); mean luma 0.43→0.4266 (+0.8%); dark hair/stubble 22.9071%→23.5854%; cover 52.4313%→58.9454%.

**All 12 ROIs**: bright-pink px 489998→418118 (+14.7% reduction); bright-pink 42.1349%→35.9539%; broad bright-skin 25.1317%→27.1724% (-8.1%); mean luma 0.4035→0.4012 (+0.6%); dark hair/stubble 27.0196%→27.5739%; cover 57.8651%→64.0461%.

**Measured verdict (v7→v8)**: crown-macro bright-pink px 14416->4098 (71.6% lower); hairline-macro bright-pink 306131->298879 (2.4% lower; essentially unchanged — did NOT materially drop; the ROI is forehead-dominated and the extended shadow is localised/soft (does not darken the forehead); bright-pink 58.1%->56.7% of ROI, mean luma 0.4623->0.4599, dark hair/stubble 22.8%->23.1%); front-hairline/lower-part: chignon-lower 60.5%->37.3% (+38.3%), braid-lower 58.2%->41.9% (+28.0%); parting/crown-view: chignon-macro-part 56.6%->31.3% (+44.7%), braid-macro-part 51.9%->36.5% (+29.7%), chignon-crown 54.7%->38.7% (+29.3%); all 12 ROIs 489998->418118 (+14.7%)..

These are objective pixel-class counts in fixed ROIs, not a perceptual score. The
bright-pink class is a **coverage proxy** (red/pink chroma + luma mask tuned to separate
bright scalp from neutral/brown hair highlights), not a skin segmentation; the broad
`skin_bright` sensitivity class also catches bright hair highlights. **Hairline macros:
bright-pink essentially unchanged** (306,131→298,879, −2.4%: chignon flat +0.05%,
high-ponytail −4.3%) — the hairline ROI is forehead-dominated and the extended hairline
shadow is localised/soft (it does not darken the forehead); dark hair/stubble
22.8%→23.1% (baby-hair wisps present but subtle). **Front-hairline/lower-part bands**
(lower bands of the chignon/braid macro-part ROIs) dropped materially: chignon-lower
60.5%→37.3% (−38.3%), braid-lower 58.2%→41.9% (−28.0%). **Parting** chignon-macro-part
56.65%→31.31% (−44.7%), braid-macro-part 51.85%→36.47% (−29.7%), chignon-crown
54.69%→38.68% (−29.3%); **crown** 14,416→4,098 (−71.6%). **The lower front hairline
still reads pinkish**; baby-hair wisps are sparse; the hairline silhouette is still fairly
circular. **Crown**
patch stays reduced-not-fixed; **parting** bands: chignon/braid macro-part v8 bright-pink
is 31.31% / 36.47% (v7 56.65% / 51.85%), residual pink at the lower front hairline.

## Dark-stroke stability diagnostics (v7 → v8; the fix is retained)

Round-39 proved the thick dark zigzag at the parting was **NOT hair**: it was the skin
shader's iris branch + atlas sampling on mixed scalp/face UV-boundary triangles (plus
`shade_face` contact shading); with ALL ribbons+stubble hidden (`R39_HIDE=all`) the band
persisted on the bald body scalp. The task-210 fix (flat `eye_patch` vertex guard +
clamped `skin_texel` fallback in `female_material.wgsl`; contact absorption cap (contact cap 20/96) in
`hair_ribbons/density.rs`; old dense-contact loss ≤96 of 128 → old hair_visibility ≥0.25,
new floor 1−20/128 = **0.84375**) brought the decoded-JPEG primary-ROI dark<0.10 count
8,085→968 (−88.0%, round 39); round 40 kept it at 968→1,035 (v6→v7, +6.9%, longest run
5→7 px); round 41 keeps it gone: `before` = v7 (post-fix baseline), `after` = v8.

Primary ROI totals: <0.10 **1035→1156** (-11.7% vs v7), <0.12 2118→2379, <0.20 6999→8760, mean luma 0.4448→0.4418; longest continuous dark run 7→6 px.

| key | primary | <0.10 v7→v8 | <0.12 v7→v8 | <0.20 v7→v8 | mean luma v7→v8 | longest continuous dark run px |
|---|---|---|---|---|---|---|
| chignon-macro-part | yes | 787→928 | 1453→1725 | 3946→5066 | 0.4443→0.439 | 7→6 |
| braid-macro-part | yes | 179→177 | 447→459 | 2152→2571 | 0.4388→0.4381 | 2→2 |
| chignon-crown | yes | 69→51 | 218→195 | 901→1123 | 0.4597→0.4571 | 2→4 |
| soft-waves-macro-part | no | 36→58 | 168→181 | 11797→11661 | 0.2976→0.2998 | 1→2 |
| wolf-cut-macro-part | no | 12→18 | 28→55 | 1460→1562 | 0.3391→0.339 | 1→2 |
| curly-macro-part | no | 164→180 | 485→561 | 14642→14865 | 0.3355→0.3363 | 3→2 |

**Measured verdict (v7→v8)**: dark-stroke remains gone/stable after the task-216 cluster-bias/denser-stubble/baby-hair/hairline-shadow change: v7->v8 primary-ROI dark<0.10 px 1035->1156 (+11.7% vs v7; v7 is already the post-task-213 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 7->6 px (short stubble dashes, no new black band); dark<0.20 6999->8760; mean luma 0.4448->0.4418.

A continuous black band/rope would produce long dark runs; short runs mean the remaining
dark<0.10 px are stubble dashes / baby-hair/rootlet pixels. Counts can rise slightly when
stubble gets denser; the **no new black band** check is the run length, not only the
count. The dark zigzag remains gone; no −100% claim.

## Hairline macro views (`macro-hairline`, new in round 41)

`chignon-macro-hairline` and `high-ponytail-macro-hairline`: head-included front
hairline/temple close-up at 24°, camera ~0.35 m, framed on the front hairline/upper-
forehead/temple box (camera front, slightly above-right); `hairline-contact-sheet.jpg`
shows both. They expose the front hairline, temples, upper forehead and hairline
silhouette at close range: **baby-hair wisps are present** as fine short curved dark
hairs along the hairline/temple (task-216) but remain subtle/sparse and read as short
dashes/wisps rather than a full feathered baby-hair fringe. **Hairline-macro bright-pink
is essentially unchanged (2.4% lower)** — the ROI is forehead-dominated and the extended
hairline shadow is localised/soft (does not darken the forehead); the material pink drops
are in the **lower-front bands** (chignon-lower −38.3%, braid-lower −28.0%) and the
**parting** (chignon-macro-part −44.7%, braid-macro-part −29.7%) measured on the
macro-part ROIs, above. The lower front hairline is **still pinkish**; the hairline
outline is still fairly circular; the temples and forehead remain smooth mannequin skin.
A `wolf-cut` hairline view was considered and dropped (2 presets chosen) to keep the
evidence at 38–39.5 MiB.

## What is here

- `frames/<preset>-<view>.jpg` — **69 v8 frames** (50 base + 15 macro +
  2 crown macro + 2 hairline macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q91
  (macro/crown/hairline q83).
- `contact-sheet.jpg` — 10 presets x 5 base views; `macro-contact-sheet.jpg` — 5 macro
  presets x 3 macro views; `crown-contact-sheet.jpg` — 2 crown presets x `macro-crown`;
  **`hairline-contact-sheet.jpg`** — 2 hairline presets x `macro-hairline`.
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;
  `ab-sheet.jpg` = flat vs v8 pairs (back, closeup).
- `v7/<preset>-<view>.jpg` — 20 round-40 v7 flat frames (task-213 sources, q91) plus 8
  v7 scalp/dark-stroke diagnostic frames (sleek-long-macro-crown,
  bubble-ponytail-macro-crown, chignon-macro-part, braid-macro-part, chignon-crown,
  soft-waves-macro-part, wolf-cut-macro-part, curly-macro-part) plus **2 hairline-macro
  before-frames** (chignon-macro-hairline, high-ponytail-macro-hairline; round-40 v7
  sources + the new macro-hairline camera); `v7-v8-sheet.jpg` = round-40 v7 vs round-41
  v8 pairs (JPEG-domain source-change; same q91/q83; post unchanged).
- `dof/{depth,coc}-<key>.jpg` — 5 keys / 10 maps: chignon-macro-part, sleek-long-macro-crown, bubble-ponytail-macro-crown, chignon-macro-hairline, high-ponytail-macro-hairline (the
  earlier braid-closeup / braid-macro-braid / soft-waves-macro-end maps were retired to
  make budget room for the 2 hairline macros).
- `reference-boards/board-<style>.jpg` — 8 boards: 4 base style boards + 4 **macro reference**
  close-up boards; v8 render left, licensed Pexels photo right, credit captions +
  printed mismatch note. `references/` — 8 Pexels JPEGs + `CREDITS.md`.
- `metrics.json` — per-frame cameras/DOF/hair-mask stats, flat→v8 A/B, v7→v8
  source-change, `dark_stroke` (v7→v8 non-regression), `scalp_coverage` (12 ROIs,
  v7→v8 hairline/crown/parting/lower-part), macro/crown/hairline aggregates, DOF proof,
  bloom/halation, determinism, post params, face path + skin verification, reference
  records. `summary.json`, `provenance.json`, `README.md`, `logs/`.

## Presets and views / reference mapping

Presets: `braid`, `soft-waves`, `high-ponytail`, `bubble-ponytail`, `wolf-cut`, `chignon`, `bob`, `sleek-long`, `curly`, `ponytail-wrap`.

Base views (10 presets): `back` (hair-only), `side` (head profile), `crown`
(high-angle crown/hairline/parting, head), `detail` (hair-only lower detail),
`closeup` (3/4 front head/hair). Macro views (braid, soft-waves, curly, chignon,
wolf-cut): `macro-braid` (hair-only plait/strand body), `macro-end` (hair-only tip
cluster), `macro-part` (head-included crown/parting/hairline stubble + scalp).
Crown macro: `macro-crown` (head-included top view of crown/whorl) for `sleek-long`
and `bubble-ponytail`. Hairline macro: `macro-hairline` (head-included front
hairline/temple close-up) for `chignon` and `high-ponytail`. Macro/crown/hairline
cameras 0.27–0.72 m (hairline 0.35 m) at 24 deg; macro-part/crown/hairline
head-included, macro-braid/end hair-only.

Reference boards (unchanged from round 38): base = braid-detail, soft-waves-detail,
curly-closeup, chignon-crown; macro = braid-macro-braid, curly-macro-braid,
chignon-macro-part, soft-waves-macro-end.

## A/B and before/after results (descriptive, not perceptual scores)

- **flat → v8** over the 20 flat pairs: mean hair-mask luma shift **+0.65%**,
  edge ratio **1.063**, HF ratio **1.059** (grain + bloom + tone;
  no sharpening or added structure; ranges 1.035–1.136 / 1.038–1.143).
- **v7 → v8** (round-40 v7 JPEG evidence on task-213 sources vs round-41 v8 on task-216
  sources; **JPEG-domain source-change comparison, NOT a post A/B**, same q91/q83):
  hair mean-luma change **-0.12%**, hair edge ratio **0.971**, HF ratio
  **0.985**, hair mean abs diff 3.15/255 (range
  2.48–3.83); background mean abs diff
  0.47/255, background edge ratio 1.943, HF ratio
  1.603. Deltas include the task-216 cluster-bias fix + denser
  seam/front stubble + baby-hair wisps + extended hairline shadow; they are not
  evidence that v8 post is better. Background caveat: the v7 defocused backdrop edge
  energy is only ~0.0003, so the background edge ratio is noisy (per-view up to ~3× on
  back views); absolute background edge energy stays tiny vs hair 0.03–0.07 and
  background mean abs diff is only ~0.5/255 — no backdrop change, descriptive only.
- **DOF integrity**: 69/69 frames report 0 hair pixels blurred; 1494940
  pixels/frame blurred on average; 560356 far/near non-hair subject pixels;
  crown non-hair subject pixels blurred total 202232; macro-part
  non-hair subject blur range [0, 149] px; v2 backdrop-layer proof (round 35):
  HF ratio 0.221, edge 0.979.

Hair-mask diagnostics over the 69 v8 frames (Rec.709, 0..1):

- mean luma 0.180–0.439 (aggregate 0.276)
- edge energy 0.0288–0.0754 (aggregate 0.0457)
- high-frequency energy 0.0210–0.0518 (aggregate 0.0320)
- 8x8 local contrast 0.0364–0.0746 (aggregate 0.0511)
- macro+crown+hairline frames (19): hair pixels mean 833680; mean luma 0.264; edge 0.0482; HF 0.0332
- crown macro (2): hair pixels mean 415888; mean luma 0.283; edge 0.0646

Reference whole-image statistics (face/background/model included, NOT directly comparable
to hair-mask render stats): mean luma 0.196–0.861; edge energy
0.0043–0.0142; high-frequency energy 0.0018–0.0085;
8x8 local contrast 0.0130–0.0269. Reference photographs are much softer
than the crisp ribbon renders; qualitative signal only. No perceptual metric or user study was run.

## Reference boards — licensed photographs, NOT calibrated matches

| board | kind | render frame | reference | author | source |
|---|---|---|---|---|---|
| braid | base | `braid-detail` | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | https://www.pexels.com/photo/elegant-braided-hairstyle-with-bead-adornments-31473242/ |
| soft-waves | base | `soft-waves-detail` | `waves-alexander-mass-31052908.jpg` | Alexander Mass | https://www.pexels.com/photo/elegant-blonde-hair-in-modern-indoor-setting-31052908/ |
| curly | base | `curly-closeup` | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | https://www.pexels.com/photo/stylish-portrait-of-a-woman-with-curly-hair-34244334/ |
| chignon | base | `chignon-crown` | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | https://www.pexels.com/fr-fr/photo/vue-de-dessus-d-une-femme-avec-un-chignon-naturel-38552575/ |
| macro-braid | macro | `braid-macro-braid` | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | https://www.pexels.com/photo/elegant-bridal-hairstyle-with-pearl-accessories-29858713/ |
| macro-curly | macro | `curly-macro-braid` | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | https://www.pexels.com/photo/close-up-portrait-of-woman-with-curly-hair-35721587/ |
| macro-part | macro | `chignon-macro-part` | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | https://www.pexels.com/photo/a-young-woman-having-her-hair-braided-15576674/ |
| macro-end | macro | `soft-waves-macro-end` | `waves-rdne-stock-project-6923472.jpg` | RDNE Stock project | https://www.pexels.com/fr-fr/photo/6923472/ |

All 8 photos are Pexels License (credited; see `references/CREDITS.md` for titles, EXIF
notes and per-board mismatch notes). Every board is **not calibrated:** different
person, hair type, lighting, lens, depth of field and post; no similarity/perceptual
score. The macro pairs are closer in framing but still qualitative prompts; the
`macro-part` reference is a braiding-at-the-roots photo (hands), `macro-curly` is a
face-included portrait; mismatch notes say so on the boards.

## Best available face path + skin microdetail verification

- Generated eyes: active: FemaleEyeSurface::new(..., directional=true) with generated meshes, generated sclera/iris mip textures and directional studio reflections; OFFLINE occlusion trace against the groom/face; legacy eye globes removed via partition_globes
- Complexion: active: female_complexion::atlas_for_parameters(&face_parameters) (parameter-aware atlas, same as interactive scene)
- Brows/lashes: active: FaceFeatures brow/lash geometry is part of mesh_with_hair_ribbons() (already present in round-34 gallery/lookdev; unchanged)
- Skin: female_material.wgsl with show_complexion=true, show_skin=false, surface_diffusion_enabled default; static rest-pose mesh path (same family as hair_gallery, plus generated eyes)
- **Skin microdetail verification**: verified ACTIVE in round 37 (not tint-only): female_material.wgsl (loaded via female_eyes::MATERIAL_SHADER) samples the atlas parameter half at material_uv = uv + (0.5,0): parameters.r = roughness (clamped 0.15..0.9, fed to skin_area_highlight GGX), parameters.g = oil/sebum coverage, parameters.b = microheight (0.5 + height/0.002) sampled by filtered_microheight(±x/±y) and converted to a normal gradient; atlas_for_parameters packs roughness/sebum/microheight in that half from FaceParameters (defaults skin_pores=1.0, skin_makeup=1.0). So pore/microheight/roughness data already reaches the body shader; no new wiring was needed and no material edits or post-space pores were added. Limits: atlas resolution + analytic skin BSDF; skin still reads as a smooth mannequin (criterion 6)

## Determinism

First frame `braid-back` re-rendered at the end of the same process (generated eyes +
1x depth pass active): flat identical = **True**, v8 studio identical =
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
python3 tools/test_hair_lookdev.py                    # manifest/docs/diagnostics/determinism tests
```

## Provenance and scope

- `provenance.json` (`voxy.hair.lookdev.provenance.v1`) hashes 42 lookdev/ribbon/BSDF/face/stubble
  sources, 10 preset inputs, 9 reference/credits inputs and 152 outputs;
  includes git HEAD/branch, whole-tree status/diff hashes, binary hash, adapter and post config.
- **Filtering scope:** only anatomy/HDR WIP paths are filtered (454 entries; 0 anatomy/HDR
  remain in status). **24 non-hair external working-tree entries** remain in the
  whole-tree `status_sha256`/`tracked_diff_sha256`; those hashes are not hair-only. Hair files —
  ribbon/stubble, lookdev, gallery tools/evidence and docs — are counted as hair. The
  whole-tree snapshot is captured at finalize time and may go stale after concurrent
  edits (`--refresh-only` refreshes it); per-file `sources`/`outputs` hashes are authoritative.
  `non_hair_external_entries` is a finalize-time snapshot; it may differ by ±1 from the
  current tree as external non-hair files change.
- Round-41 lookdev was built on the FROZEN task-216 sources (see provenance for hashes:
  hair_scalp.rs 9d326920…, hair_ribbons.rs ce2030b4…, hair_ribbons/density.rs 4c496efd…,
  hair_ribbons.wgsl c5c71dec…, female_material.wgsl 30d8ad53…, hair_generator.rs 18f30811…,
  docs/hair-ribbons.md 3cf398fc… — includes the round-36/37/38/39/40/41 lookdev addenda).
  The full 46-preset gallery rebuild is task-216's own evidence; this directory is the
  selected studio look-dev refresh. task-216 gallery minima/floors are recorded in
  `docs/hair-ribbons.md` and lookdev provenance.
- Evidence size: **38.44 MiB** (40,307,881 bytes; budget
  37–40 MiB, task-217 target <= ~40 MiB, prefer 38–39.5).
- Files are JPEG (base frames q91, macro/crown/hairline frames q83, sheets q92, reference
  boards q91, DOF diagnostics q90); round-40 `v7/` evidence is q91 base/q83 macro, so the
  v7→v8 comparison uses the same quality settings. Frames are rendered evidence, not lossless masters.

## Known limitations / gaps

- **Not photorealistic**; `docs/hair-photorealism.md` has the criterion-by-criterion
  status, observed defects and what would be required. Round-41 hairline/stubble changes
  cannot make the geometry, optics or head photographic.
- **Hairline/parting: lower-front and parting pink materially reduced, but NOT fixed.**
  Hairline-macro bright-pink is **essentially unchanged** (2.4% lower; forehead-dominated
  ROI, localised/soft shadow that does not darken the forehead); the material drops are
  the lower-front bands (chignon-lower −38.3%, braid-lower −28.0%) and parting
  (chignon-macro-part −44.7%, braid-macro-part −29.7%). The lower front hairline still
  shows pink; baby hairs are short fine dashes/wisps (subtle), not a feathered fringe;
  hairline silhouette still fairly circular; forehead/temple remain smooth mannequin
  skin. **Crown patch: reduced, not fixed** (71.6% vs v7).
- **DOF is an image-space depth-CoC approximation**: one extra 1x depth pass read back,
  linear depth → CoC → blend toward a Gaussian-blurred copy; no ray-traced lens bokeh,
  no aperture/cat-eye shape, no fake foreground occlusion; the renderer does not
  retain its MSAA depth. Hair is pinned sharp; in-focus face/eyes sharp; far
  background/far subject/near foreground defocused. Hair-only macros blur only the
  clear-colour gradient; macro-part head/scalp essentially sharp (0–149 px); crown macro
  is head-included (far head rim/torso defocused); hairline macro is head-included front
  hairline/temple: backdrop defocused, face/forehead in focus (0 px subject blur).
- Bloom/halation are image-space approximations of light scatter, not measured lens
  flare/veiling glare; hair-weighted. No HDRI, area lights, shadow pass or material
  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–40.
- **Macro/crown/hairline views are honest close-ups, not a fix**: they expose the stubble
  dashes, baby-hair wisps, strand striping, pale tips, fringe roots, the still-visible
  pink band of scalp with dashes over it, remaining crown patches (`macro-crown`),
  front-hairline/temple pink (`macro-hairline`), and mannequin skin. The
  pre-existing **dark crossing ribbon stroke** — actually a body skin UV/atlas + eye-branch
  artifact, not hair — is fixed by task-210 (v7→v8 non-regression above); a faint tonal
  step at the bald scalp/hairline boundary remains. `macro-end` on chignon frames the
  tucked bun; `macro-braid` is a
  24 deg close lens (0.271–0.721 m), not a true 1:1 macro.
  The 8 reference boards are qualitative and mismatched; no perceptual metric/user study.
- Generated eyes/complexion path is active; pore/microheight/roughness data reaches
  the body shader (verified), but the head/skin still read as a synthetic mannequin.
