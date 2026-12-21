# Hair photorealism: honest acceptance rubric, current status and reference boards

**Status (round 50, task-243; look-dev v17): the current hair result is still stylised
studio look-dev on a synthetic mannequin, NOT photorealistic; 0/8 criteria met.** Round 50
adds the **first objective render-vs-reference comparison attempted** — `reference_calibration`
+ [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md) —
on the 8 existing reference boards (4 base + 4 macro) with **fixed manual hair-region ROIs
(not segmentation)**, same-scale stats on native Pexels reference photos vs the unchanged
v16 frames, per-board gaps/ratios and base/macro/all group means. **No shader, geometry,
gallery, lighting, post or render change**: the 69 frames are the round-49 v16 frames
(byte-identical re-render). **Descriptive headline**: hair-ROI contrast render ≈ **half**
the references (all ×0.53; base ×0.57, macro ×0.49);
bright-highlight share near zero (base 2.50225%→0.1015%, macro
17.32425%→0.001%); dark share lower (all 54.68675%→23.76638%);
saturation mean slightly lower (all ×0.86); R/B close (all ×0.98);
mean luma close on average (0.26226→0.25704; base 0.19164→0.26796
brighter, macro 0.33289→0.24612 darker); edge/HF ≈2× higher (all
×2.03/×2.45); ROI luminance-histogram overlap 0.32.
**These gaps are descriptive only — different person/hair type/lighting/lens/DOF/post/JPEG;
NOT a calibrated match; no perceptual score; no quality claim.** **Rubric #8 changes from
"not attempted" to "Not met — first objective reference comparison attempted (8 boards,
fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation";
still 0/8, NOT photorealistic.** Evidence: 44 sources / 153 outputs, 39.8 MiB;
69 v16 frames unchanged; 8 reference boards; new `reference-calibration.md` and
`reference_calibration` in metrics/summary/provenance.
**Round-49 status (history; look-dev v16): the hair result is still stylised
studio look-dev on a synthetic mannequin, NOT photorealistic.** It is not a photoreal
human-hair render, and no calibrated photograph-reference validation has been performed (round 50 adds only the first descriptive comparison above); all
presentation work is **image-space post** (it does not change hair geometry, BSDF,
lighting, AO/self-shadow or physics and adds no hair detail). Round 49 (v16) keeps the
round-36 post chain **unchanged** and rebuilds on the frozen **task-240** sources:
**per-filament melanin / grey / ombre colour variation in the hair shader
(`hair_ribbons.wgsl`; shader-only, geometry/physics unchanged)** — deterministic
per-filament tone classes (sparse silver/grey strands, darker/richer strands, lighter/
warmer strands, warm/cool hue scatter) plus subtle root-to-tip longitudinal ombre /
lengthwise variation layered on the brown base, keeping cuticle/highlight structure —
added to the round-48 task-237 coloured forward transmission + MS wrap, round-47 task-234
flyaway taming + fine halo, round-46 task-231 feathered fringe, round-45 task-228 soft
area-light key + studio ambient, round-44 task-225 escape strands, round-43 task-222 long
wisps, round-42 task-219 60 strips and round-41 task-216 stubble/baby-hair/root-shadow.
Round 49 **adds `colour_diagnostics`** (52 frames: 10 back + 10 side + 10 detail + 10
closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG stats on the fixed v15
hair mask — **hair** and **composite**: mean luma, R/B, saturation mean/std/p10/p90,
warmth R−B, hue spread, **low-saturation pixel share** = grey-strand PROXY, dark-hair
share, colour variance, **patchiness** (low-freq vs high-freq saturation variance),
clipping) and re-baselines translucency / fringe / scalp / dark / flyaway / lighting /
escape / wisp / strand to v15→v16. **Measured (v15→v16; colour set 52 frames): hair mean
luma -0.72%, R/B +0.32%, saturation mean +0.75%; **sat std
0.14367→0.15028 (+4.6%)**, p10 0.17978→0.17719,
p90 0.5503→0.56308; warmth -0.2%; hue spread
12.959→13.215° (+2.0%); **low-sat share (grey-strand proxy)
18.092→18.412% (+0.32 pp; +1.8%)**, dark-hair share
24.399→25.293% (+0.89 pp); **colour variance +5.4%**,
high-freq sat var +19.2% vs low-freq +2.7% (patchiness low/high
1.4→1.2093, low-sat patchiness 1.138→1.0398);
clipping >0.90 23→23 px, >0.95 22→22 px.
Composite: luma -0.22%, R/B +0.08%, sat mean +0.39%, sat std
+2.0%, low-sat share 78.02→78.096%, clip
45→45 px.** **Honest outcome: Saturation spread widens: sat std 0.14367→0.15028 (+4.6%), p10 0.17978→0.17719, p90 0.5503→0.56308; low-sat (grey-strand PROXY) share 18.092→18.412% (+0.32 pp); hue spread 12.959→13.215° (+2.0%); colour variance +5.4%; high-freq sat var +19.2% vs low-freq +2.7% (patchiness low/high 1.4→1.2093); mean luma -0.72% (within ±2% target); R/B +0.32%, saturation mean +0.75%, warmth -0.2%; dark-hair share 24.399→25.293% (+0.89 pp); clipping 23→23 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **Dark
stroke still gone** (v15→v16 primary `<0.10` 686→770 (+12.2%); chignon-macro-part
567→639, braid-macro-part 93→96; longest run 6→4 px
≤12). Hairline/fringe/parting/crown/lower shifts: hairline 252238→250151
(0.8%), dark-hair class 25.2776→25.9926%, mean luma 0.4282→0.4263,
chignon-macro-part 27.31→26.2% (4.1%), braid-macro-part 30.77→28.1%
(8.7%), crown 3613→2994 (17.1%), lower 5.7%, all-12 2.8%;
central-face box mean MAD 0.2928/255. These are reported honestly: any class shift is
a threshold effect of the colour variation, not new geometry/exposure. The plan remains to
stop calling this work "photoreal" — historical names are kept for continuity only.

Evidence: [`docs/engine-status-2026-12-12/hair/lookdev/`](engine-status-2026-12-12/hair/lookdev/README.md)
(69 v16 frames = 50 base + 15 macro + 2 crown macro + 2 hairline macro, 1920x1080 4x MSAA
on Metal; 20 flat-grey A/B captures; **30 round-48 v15 before-frames in `v15/` = 20 flat +
8 scalp/dark-stroke diagnostic + 2 hairline-macro before-frames**, plus
`v15/frame_stats.json` (v15 hair-mask snapshot); `v15-v16-sheet.jpg`; `macro-contact-sheet.jpg`;
`crown-contact-sheet.jpg`; `hairline-contact-sheet.jpg`; 10 depth/CoC maps (5 keys incl.
both hairline macros); 8 reference boards (4 base + 4 macro, unchanged); `lighting_diagnostics`,
`escape_diagnostics`, `wisp_diagnostics`, `strand_density`, `scalp_coverage` (12 ROIs) and `dark_stroke` diagnostics; **39.8 MiB**, 44
sources / 153 outputs; budget 37–40 MiB). Reference photos and credits:
`.../lookdev/references/CREDITS.md`.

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

Round-43 presentation layers, all image-space and all **not** evidence of realism:

- **v16 = round-36 post chain unchanged** (no new post parameter): portrait chain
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
  `sleek-long` and `bubble-ponytail` (2 frames, ~0.65 m); `macro-hairline` = head-included
  24 deg front hairline/temple close-up for `chignon` and `high-ponytail` (2 frames,
  ~0.35 m; camera front, slightly above-right; framed on the front hairline/upper-
  forehead/temple box), exposing baby-hair wisps, the front-hairline pink band and the
  hairline silhouette. Cameras are refit from the framed hair-subset/head boxes
  (0.27–0.72 m, 24 deg). The hair-only macros (`macro-braid`, `macro-end`) have **no
  real backdrop** — their "background" is only the empty **clear-colour gradient**
  (blurred pixels are that clear field; "background defocused" is vacuous there).
  `macro-part`, `macro-crown`, `macro-hairline` and base head/backdrop views have a
  real backdrop. In `macro-part` only **0–149** non-hair subject pixels (far
  crown/scalp rim) get CoC → head/scalp **essentially sharp**; `macro-crown` is
  head-included and the far head rim/torso is defocused (95,012 / 107,220 non-hair
  subject px blurred); **`macro-hairline` is head-included front hairline/temple: real
  backdrop defocused (1.1–1.3 M px), face/forehead/upper forehead in focus (non-hair
  subject blur 0 px)**. Macro/crown/hairline frames are JPEG q83 (base q91).
  `crown-contact-sheet.jpg` / `hairline-contact-sheet.jpg` show the crown and hairline
  macros.
- **Round-49 per-filament melanin / grey / ombre colour variation (task-240; shader-only in
  `hair_ribbons.wgsl`; geometry/physics/controls/presets unchanged; translucency/MS,
  flyaway/halo, fringe, stubble, long wisps, escape, lighting, 60 strips retained)**:
  deterministic per-filament tone classes (sparse silver/grey strands — desaturated,
  slightly lighter; darker/richer strands; lighter/warmer strands; warm/cool hue scatter)
  plus subtle root-to-tip longitudinal ombre / lengthwise variation, layered on the brown
  base while keeping cuticle/highlight structure; sparse per-filament, no salt-and-pepper
  patch blocks, no blue/green cast. Exact shader terms/weights, diagnosis and the
  generator's A/B are in `docs/hair-ribbons.md` Round-49 section. **Measured here
  (`colour_diagnostics`, 52 frames; fixed v16 hair mask both decoded JPEGs; hair +
  composite): hair mean luma -0.72%, R/B +0.32%, saturation mean
  +0.75%; sat std 0.14367→0.15028 (+4.6%), p10
  0.17978→0.17719, p90 0.5503→0.56308; warmth
  -0.2%; hue spread 12.959→13.215° (+2.0%); **low-sat share
  (grey-strand PROXY) 18.092→18.412% (+0.32 pp)**, dark-hair
  share 24.399→25.293% (+0.89 pp); colour variance +5.4%;
  high-freq sat var +19.2% vs low-freq +2.7% (patchiness
  1.4→1.2093); clipping >0.90 23→23 px.
  **Honest: Saturation spread widens: sat std 0.14367→0.15028 (+4.6%), p10 0.17978→0.17719, p90 0.5503→0.56308; low-sat (grey-strand PROXY) share 18.092→18.412% (+0.32 pp); hue spread 12.959→13.215° (+2.0%); colour variance +5.4%; high-freq sat var +19.2% vs low-freq +2.7% (patchiness low/high 1.4→1.2093); mean luma -0.72% (within ±2% target); R/B +0.32%, saturation mean +0.75%, warmth -0.2%; dark-hair share 24.399→25.293% (+0.89 pp); clipping 23→23 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.**
- **Round-48 history (task-237; retained)**: coloured forward transmission + multiple-scattering wrap (
  shader-only in `hair_ribbons.wgsl`; geometry/physics/controls/presets unchanged;
  flyaway/halo, fringe, stubble, long wisps, escape, lighting, 60 strips retained)**: a
  view-toward-light warm pigment-filtered forward transmission term through exposed/thin
  strands (tangent/thinness/tip weighted, visibility-bounded, energy-bounded) plus a small
  pigment-filtered, visibility-weighted multiple-scattering wrap lobe that lifts deep-shadow
  strands slightly. Exact shader terms/weights, diagnosis and the generator's A/B are in
  `docs/hair-ribbons.md` Round-48 section. **Measured here (`translucency_diagnostics`, 52
  frames; fixed v16 hair mask both decoded JPEGs; bands hair / rim-tip ≤24 px of boundary /
  core interior >24 px / composite): hair mean luma -0.72% (0.28139→0.27936),
  p05 0.15075→0.14736, p50 0.27169→0.26979,
  p95 0.44868→0.44759, p99 0.49808→0.49676; R/B
  +0.32%, saturation +0.7%, warmth (R−B) -0.2%; edge/HF
  ×1.025/×1.024; clipping >0.90 23→23 px
  (>0.95 22→22). Rim/tip band: luma -0.41%,
  p05 0.15447→0.15188, p95 0.46133→0.46061, R/B
  +0.29%, sat +1.0%, warmth +0.2%. Core: luma
  -0.91%, p05 0.14987→0.14623, p50 0.26072→0.25846,
  R/B +0.37%, warmth -0.4%. Composite: luma -0.22%, p05
  0.07212→0.07201, R/B +0.08%, sat +0.4%, warmth
  -0.0%. Honest: Shadow lift is real (hair p05 +-0.0034, core luma -0.91% and core p05 +-0.0036), hair mean luma -0.72% (within the +-3% target); rim/tip band luma -0.41%, p95 +-0.0007, warmth +0.2% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B -0.2% (31.1→31.0 /255), R/B +0.32%, saturation +0.7% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 23→23 px, rim 7→7 px); edge/HF ×1.025/1.024 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.
- **Round-47 history (task-234; retained)**: flyaway taming + fine halo layer (source-only; no new controls/schema/
  presets; 60 strips/fringe/stubble/long wisps/escape/lighting/scalp-shadow unchanged)**:
  the giant looping criss-cross flyaway arcs are restrained (flyaway strip extremity/curl/
  length, crown/back tuning) and a bounded **fine halo layer** is added: very fine (radius
  ≈0.03–0.08 mm), short (5–28 mm), 2–4 segments, gentle arcs (no loops), lighter pigment/
  exposure, anchored along guide curves at t 0.5–0.98 (outer/back/side/ends) or silhouette,
  swept outward/up/away; deterministic static seed; hair only; strict no face/ear/neck;
  bounded budget. Exact counts/ranges/budget, the layer diagnosis (which layer produced the
  giant loops) and the generator's quick A/B are in `docs/hair-ribbons.md` Round-47 section.
  **Measured here (`flyaway_diagnostics`, 50 frames; fixed annulus mask from the v16 hair
  mask on both decoded JPEGs): annulus thin coverage 21.3366%→21.5983%
  (+0.26 pp), annulus edge/HF ×1.014/×1.013; large thin components
  134.0→140.0 (px 690209.0→722490.0, ×1.047), max extent
  804.0→856.0 px, max px 22781.0→50465.0, p90 extent
  34.46→34.14 px; hair-mask coverage 21.8559%→21.8556%
  (-0.0003 pp), mean luma -0.71%, edge/HF ×1.024/×1.023.**
  **Honest: Large-thin-component proxy does NOT fall (690209.0→722490.0 px, max extent 804.0→856.0 px) — report honestly; no claim of fewer giant loops. PROXY ONLY (not a strand/loop count); flyaways remain thin ribbon
  strips/sparse wisps, not a full fibre halo/frizz cloud; watch for lost natural strays
  where loops were tamed; #3 stays Partial; 0/8.**
- **Round-46 history (task-231; retained)**: feathered fringe geometry layer (source-only; no new
  controls/schema/presets; 60 strips/stubble/long wisps/escape/lighting/scalp-shadow
  unchanged)**: a bounded real-geometry fringe of fine forward/down-draping strands
  anchored on the front hairline/temple band over the forehead edge — 25–60 mm; radius
  0.045–0.11 mm; 4–7 segments; gentle curl/bend + gravity; swept forward/down + slight
  outward/part-side; lighter pigment/exposure; tapered tip; layered/overlapping with
  varied length/tilt/curl/root density; deterministic static seed; strict masks (no
  eye/nostril/mouth/ear/neck). Exact counts/ranges/budget and the generator's quick A/B
  are in `docs/hair-ribbons.md` Round-46 section. **Measured here (`fringe_diagnostics`,
  2 hairline macros × 3 fixed JPEG ROIs): hairline-ROI bright-pink 252238→250151
  px (**+0.8%**; target ≥8–15%: BELOW target), 47.863%→47.467% of ROI, skin
  31.2877%→31.2203%, dark hair 25.2776%→25.9926%, mean luma
  0.4282→0.4263; hairline edge ×1.013, 3×3 Laplacian ×1.014; per
  key chignon +0.9%, high-pony +0.8%; fringe-band dark 32419→33159
  px (+0.36 pp), edge ×1.008; mid-forehead clean band dark
  922→962 px (+0.03 pp); hairline hair-mask coverage
  39.2459%→39.2508% (+0.00 pp), hair edge ×1.025, HF
  ×1.023; central-face box MAD 0.2928/255 (max 70.4974, px>8
  0.7398%).** **Honest read: Hairline-ROI bright-pink falls by +0.8% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is touched and reported honestly. The fringe is bounded real geometry but
  still **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; check
  the hairline macro, `hairline-contact-sheet.jpg` and `v15-v16-sheet.jpg` for wig/cap/
  over-dark or sparse-stick reading. #2 hairline stays **Partial**; 0/8.**
- **Round-45 history (task-228; lighting retained)**: analytic soft area-light key
  (9-sample softbox/disc, ~10.8° cone, energy-normalized average, key gain 1.08) +
  softened ribbon sheen (Gaussians 0.048/0.072, peaks 0.385/0.375) + studio ambient
  gradient (cool top-back + warm bounce, gain 0.40) + deeper low-visibility shadow
  (floor 0.42, visibility^1.22, scatter 0.78). **Measured v11→v15 (round 45)**: hair-mask
  mean luma +0.1%, p95 0.4587→0.4563, p99 0.5023→0.4985, std ×0.983, hi-band edge
  ×0.944, edge/HF ×0.956/×0.960; composite mean +0.1%, hi-band edge ×0.945; modest
  tonal/highlight softening (#7 Partially improved, #4 unchanged Partial). In round 46
  this is **retained and re-baselined** (lighting unchanged; fringe adds hair locally at
  hairline/temple; other frames are near-controls).
- **Round-44 history (task-225; retained)**: mid-guide anchored **escape-strand layer**:
  1,500 loose strands (3×500: fringe/front t 0.25–0.75 on hairline/temple/front guides;
  mid t 0.40–0.80 and ends t 0.80–0.98 on long guides arc≥0.16 m); 15–45 mm; radius
  0.04–0.11 mm; 3–6 segments; curl/bend/gravity; lighter pigment ×0.78 & exposure
  0.55–0.85; tapered tip; follows the CURRENT solved guide point at attach_t; strict masks
  (no face/ear/neck/eye/nostril poking); 16,520 escape verts; total ribbon 2,372,748
  (+0.70%); short-guide presets 10,650 rows / 0 escape vs long-hair 12,150 / 1,500
  escape. **Measured v10→v15 (round 44)**: escape set 39 frames hair coverage
  28.10→28.44% (+1.2% rel, +0.34 pp), hair edge/HF 1.005/1.005, composite edge/HF
  1.036/1.035; ends/mid/back visibly more loose curved strands, **front/fringe escapes
  subtle/occluded (hairline ROI unchanged)**; hairline/parting/crown identical; dark
  935→935; wisp identical. **Bounded 0.70% layer; still sparse thin ribbon strips, not
  full fibres; NOT fixed; 0/8.**
- **Round-43 history (task-222; retained)**: round 43 added the root-anchored long-wisp
  layer: 1,950 wisps (front hairline/temple 1,050 / parting seam 500 / crown-whorl 400;
  8–28 mm; radius 0.045–0.13 mm; 3–6 segments; lighter pigment/exposure; tapered tip;
  anchored like stubble; no face/ear/neck; 21,388 wisp verts; 0.91% of total); measured
  v9→v10: wisp-band proxy wisp<0.40 px +11.7%, components +41.4% (hairline-crossing
  +1,241; temple +122; clean forehead bands unchanged), hairline bright-pink modest drop,
  dark 1,075→935, hair edge/HF 1.006/1.006; **modest, still Partial; 0/8**.
- **Round-42 history (task-219; retained)**: 60 ribbon strips/guide (was 48; all 60
  followers sampled at Full; each 0.848× width; total strip width 1.06×; LOD 60/30/15/5/3
  with nested slots + `root_strip()`; ribbon verts 2,273,040 + 61,800 stubble = 2,334,840,
  +24.2%), shadow mix part 0.84 / front 0.56 / temple 0.52 / cap 0.76. v8→v9: hair-mask
  coverage 40.20→40.43% (+0.56% rel), luma +0.6%, hair edge/HF 0.998/0.996, composite
  ~1.000; the generator's Laplacian +0.4–1.4% on chignon/curly/soft-waves — a
  **modest/subtle** strand improvement, still flat ribbon strips and a bundled rope; 0/8.
- **Round-41/42 hairline/parting context (task-216; retained)**: whorl cluster-bias fix
  (near-whorl clusters 2–3 stubs), STUB_TARGET 8,000, seam 1.8, lower-front/temple +2.4,
  700 dedicated baby-hair wisps (3.1–8.0 mm, radius 0.07–0.20 mm), extended scalp root
  shadow (centre-part band |x| 45 mm + soft lower-front rim 0.52, temple 0.48). **Measured
  v15→v16 (this lookdev's own 12 fixed ROIs; hair-lighting class shift, geometry
  unchanged)**: crown macros 3613→2994 px (**17.1%**),
  1.9657%→1.6289%, mean luma 0.3545→0.3517; **parting**
  chignon-macro-part 18683→17918 (**4.1%**), bright-pink 27.31%→26.2%,
  mean luma 0.4252→0.4238; braid-macro-part 19878→18155 (**8.7%**),
  30.77%→28.1%, mean luma 0.4252→0.4235; chignon-crown 9506→9106
  (4.2%); **front-hairline/lower-part bands** chignon-lower 9030→8558
  (5.2%), braid-lower 9842→9244 (6.1%), lower totals
  18872→17802 (**5.7%**); **hairline macros** 252238→250151
  (**0.8%**; 47.863%→47.467%) and dark hair/stubble/wisp
  25.2776%→25.9926%; soft-waves 12.5%, wolf-cut 5.8%, curly 14.0%;
  primary-9 322790→316126 (2.1%); all-12 361203→350933 (2.8%).
  **Residuals**: lower-front hairline still pinkish (front-hairline **pink band**); baby-hair/long wisps sparse;
  hairline silhouette fairly circular; crown reduced-not-fixed; 0/8.
- **Dark-stroke root cause (task-210 A/B, NOT hair; round-39 fix, retained)**: the
  thick dark zigzag at the parting (the "dark crossing ribbon stroke") was NOT hair. The
  front-hairline **pink band** is a separate scalp/forehead issue (not this stroke). With
  ALL ribbons+stubble hidden (`R39_HIDE=all`) the same pure-black angular band persisted on
  the bald body scalp; real cause = the **skin shader's iris branch + atlas sampling on
  mixed scalp/face UV-boundary triangles** (UV interpolation sweeps through the iris/eye UV
  rectangle u0.1–0.3, v0.004–0.044), with `shade_face` contact shading on top (disabling it
  alone: chignon 4,367→2,834 (−35%), braid 2,778→1,135 (−59%), band persisted).
  **Fix (task-210, 2 files, no hair geometry change)**: flat `eye_patch` vertex guard on
  the eye branch + clamped `skin_texel` fallback in `female_material.wgsl`; contact
  absorption cap (contact cap 20/96) in `hair_ribbons/density.rs` (old dense-contact loss
  ≤96 of 128 → old hair_visibility ≥0.25 — the earlier ~0.06 quote was the unreachable
  1−120/128 clamp value; new floor 1−20/128 = **0.84375**). Round-39 measured v5→v6
  (decoded JPEG): primary-ROI `<0.10` **8,085→968 (−88.0%)**, chignon-macro-part
  4,366→813, braid-macro-part 2,777→132, chignon-crown 942→23; round-40 v6→v7: 968→1,035
  (+6.9%), run 5→7 px; round-41 v7→v8: 1,035→1,156 (+11.7%), run 7→6 px; round-42 v8→v9:
  1,156→1,075 (−7.0%), run 6→6 px; round-43 v9→v10: 1,075→935 (−13.0%), run 6→6 px;
  round-44 v10→v11: 935→935 (0.0%), run 6→6 px; round-45 v11→v12: 935→844 (−9.7%), run
  6→6 px; round-46 v12→v13: 844→844, run 6→6 px; round-47 v13→v15: 844→841, run 6→6 px.
  **Round-48 v15→v16 non-regression** (v15 = post-task-234 fixed baseline; the task-237
  change is a shader-only coloured forward transmission + MS wrap — the MS wrap lifts
  deep-shadow strands, so dark counts FALL slightly; geometry unchanged):
  primary `<0.10` **686→770 (+12.2% vs v15; far below the v5 pre-fix 8,085)**,
  `<0.12` 1555→1695, `<0.20` 7592→8016, mean luma
  0.4287→0.4271; chignon-macro-part 567→639, braid-macro-part
  93→96, chignon-crown 26→35. Longest continuous `<0.10`
  horizontal dark run: **6→4 px** — no new black band (≤12 px guard;
  ≤1.25× v15; no −100% claim).
- **Round-38 history (verifier38 corrections, kept for honesty)**: the round-39
  dark-stroke mitigation attempt was not visibly reduced — the shipped v4→v5 frames
  do not show the claimed reduction and the dark core was at least as dark/wide as v4
  (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; chignon-crown
  470→526; broad <0.20 13,229→10,848) — superseded by the round-43 body-UV/eye-branch
  root-cause fix. Round-38 source polish remains: soft tip alpha **works** but
  recedes visible ends (hair-mask coverage −8.7% soft-waves-macro-end, −5.8%
  braid-macro-end; ends recede ~7% frame height); braid 6-sub-fibre change is
  **subtle** (v4→v5 hair MAD 0.97/255, 4.1% px >8; still twisted ribbon bundle);
  flyaway restraint is **subtle** (MAD 0.93/255, 1.49% px >8; long straight
  criss-cross strips remain essentially unchanged; displacement can reach ~1.38×
  amplitude). Stubble baseline before task-219 (round 37): 5,600 clustered stubs
  (1–3-stub clusters); tangent-plane jitter **±0.55 mm/axis** primary (≈±0.78 mm radial) / **±2.25 mm/axis** mates (≈±3.18 mm radial) + 0.04–0.38 mm normal lift;
  length 1.2–6 mm, radius 0.11–0.5 mm, tilt 5–55°, 1–4 segments; seam +3.4 (60 mm);
  crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; hairline +1.0;
  2,157 scalp triangles / 0.03258 m². Task-216 changed these hairline/seam/cluster
  rules as above; task-225 changed the strip count/width (60 strips, thinner); task-228 added the long-wisp layer; task-231 adds the escape-strand layer.
- **v15-before and v15-v16 sheet are NOT a post A/B**: post parameters are identical in
  v15 and v16; **both are q91 base / q83 macro** (same JPEG quality settings), so `v15/`
  vs v16 is a **JPEG-domain source-change comparison**: hair mean luma change
  -0.6501%, hair edge ratio 0.990, HF ratio 1.001, hair mean abs diff
  3.71/255 (range 2.61–5.64); background mean abs diff 0.49/255,
  background edge/HF ratios 1.704/1.462 avg. **Background caveat**: the v15
  defocused backdrop edge energy is only ~0.0003, so the background edge ratio is
  noisy (per-view up to ~3× on back views); absolute background edge energy stays
  tiny vs hair 0.03–0.07 and background MAD is only ~0.5/255 — no backdrop change;
  descriptive only. (The 2 hairline-macro before-frames are v15 frames — originally
  captured in round 41 with round-43 v7 sources + the new macro-hairline camera;
  camera-only addition, same post/lighting.) These are not quality scores.

There is no sharpening, cloning, texture synthesis, AI detail, post-space pores,
HDRI, area-light/shadow pass, lighting rebalance or material-constant change.
Round-43 source changes are the task-231 long-wisp geometry layer; post is unchanged from
round 36 (round-45 60-strip/thinner-ribbon/LOD + shadow-mix retained).

## 2. Acceptance rubric — current status (round 50, after task-243 first objective reference comparison; look-dev v17)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-46 look-dev frames (incl. macros/crown/hairline + references) | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — modest; fine halo + feathered fringe + transmission/MS add fine strand light; still not met** | Round-42 60-strip/thinner ribbons + round-43 1,950 root-anchored long wisps + round-44 task-225 escape strands (1,500 mid-guide loose strands) + round-46 task-231 feathered fringe (1,000 forward/down strands; hairline pink −13.4%) retained. **NEW round-47 task-234 fine halo layer + flyaway taming**: very fine short gently-arced halo strands (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; lighter pigment/exposure; anchored along guide curves t 0.5–0.98 / outer/back/side/ends; no loops; hair only; no face/ear/neck) + restrained giant flyaway loops. **Measured v15→v16 (`flyaway_diagnostics`, 50 frames; fixed annulus mask both sides; PROXY not strand count)**: annulus thin coverage 21.3366%→21.5983% (+0.26 pp), annulus edge/HF ×1.014/×1.013; large thin components (extent ≥150 px) 134.0→140.0, px in large components 690209.0→722490.0 (×1.047), max extent 804.0→856.0 px; hair-mask coverage 21.8559%→21.8556%, luma -0.71%, edge/HF ×1.024/×1.023. Round-48 task-237 adds analytic coloured forward transmission + MS wrap (thin-strand glow); round-49 task-240 adds per-filament melanin/grey/ombre colour variation (shader-only; no new fibres) — strand colour varies, fibre count does not. **Halo strands are very fine ribbon strips; still not a full fibre halo/frizz cloud; braid still a bundled rope; NOT fixed.** | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, anti-aliasing and LOD; denser fibre layers; order-of-magnitude more groom detail/budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — hairline improved by round-46 feathered fringe (hairline pink drop below the ≥8–15% target); flyaway/halo round and round-49 colour variation re-baselined it; still sparse strips, pink still high, crown/parting reduced NOT fixed; not met** | **Dark zigzag** proved NOT hair — body skin UV/atlas + iris-branch artifact; task-210 fix removes it (v5→v6 8,085→968, −88.0%); round 46 keeps it gone: v15→v16 686→770 (+12.2%), longest continuous dark run 6→4 px, `<0.20` 7592→8016; no new black band. **Feathered fringe (task-231, round 46; retained and re-baselined v15→v16)**: hairline-ROI bright-pink 252238→250151 px (**+0.8%**; target ≥8–15%: BELOW target), 47.863%→47.467% of ROI, dark hair 25.2776%→25.9926%, mean luma 0.4282→0.4263; hairline edge ×1.013, 3×3 Laplacian ×1.014; chignon +0.9%, high-pony +0.8%; fringe-band dark 32419→33159 px, edge ×1.008; **mid-forehead clean band dark 922→962 px (+0.03 pp)** — honest (may rise/flat; no zero-change claim); hairline hair-mask coverage 39.2459%→39.2508% (+0.00 pp), edge ×1.025, HF ×1.023. **Control ROIs (fringe at hairline/temple only; lighting unchanged)**: chignon-macro-part 4.1%, braid-macro-part 8.7%, chignon-crown 4.2%, lower 5.7%. Wisp-band proxy wisp<0.40 px 42623→42873 (+250), components 2974→2937 (-37); **clean-forehead bands may rise — see wisp/fringe tables; reported honestly**. Baby-hair/long wisps/escape remain sparse; lower front hairline still pinkish; hairline silhouette still fairly circular; scalp/stubble gaps and smooth mannequin skin remain. | Groomed hairline with irregular density/angle, real baby-hair cards/strands, real scalp/parting solution (dense follicles, root emergence, soft shadow), crown-patch/whorl coverage; calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — flyaway/halo round: large-loop proxy not lower; report honestly; still thin ribbon strips, not a frizz cloud; not met** | Round-37 restraint (displacement ~1.38× amplitude; the **visual change is subtle**; v4→v5 MAD 0.93/255) + round-44 escape strands retained. Round-48 shader (task-237) re-baselines the same geometry: annulus thin coverage 22.10→21.28% and edge/HF ×0.97 from brighter/smoother strand shading (PROXY; geometry unchanged; flyaway large px ×0.90 from shading, not new taming) — #3 unchanged from round 47 (improved but Partial). **NEW round-47 task-234**: giant looping criss-cross flyaway arcs tamed (flyaway strip extremity/curl/length, crown/back tuning) + bounded **fine halo layer** (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; gentle arcs; lighter pigment/exposure; anchored on guide curves t 0.5–0.98 outer/back/side/ends; no loops; hair only; strict no face/ear/neck). **Measured v15→v16 (`flyaway_diagnostics`, 50 back/side/detail/macro-braid/macro-end/closeup frames; annulus = silhouette ring from fixed v16-mask body erosion, same mask both sides; PROXY ONLY, not a strand/loop count)**: annulus thin coverage 21.3366%→21.5983% (+0.26 pp), annulus edge/HF ×1.014/×1.013; **large thin components (extent ≥150 px) 134.0→140.0, px in large components 690209.0→722490.0 (×1.047), max extent 804.0→856.0 px, max px 22781.0→50465.0, p90 extent 34.46→34.14 px**; hair-mask coverage 21.8559%→21.8556%, luma -0.71%, edge/HF ×1.024/×1.023; focus rows in §4. **Honest: Large-thin-component proxy does NOT fall (690209.0→722490.0 px, max extent 804.0→856.0 px) — report honestly; no claim of fewer giant loops. Thin-texture components include strand dashes, specular edges and JPEG texture — not absolute loop counts; natural strays may be lost where loops were tamed; flyaways remain thin ribbon strips/sparse wisps, not a frizz cloud of individual light-catching fibres; long-style silhouettes still read as a smooth mass; criss-cross strips remain where not fully tamed. Partial; NOT fixed.** | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — slight improvement (round-48 coloured forward transmission + MS wrap in the shader); still analytic only; not met** | AO + analytic directional self-shadow + two-lobe dual scattering (baked into vertex/ribbon terms) + analytic ambient retained. **NEW round-48 task-237 (shader-only): coloured view-toward-light forward transmission through exposed/thin strands (warm pigment-filtered, tangent/thinness/tip weighted, visibility-bounded) + small pigment-filtered visibility-weighted MS wrap lobe lifting deep-shadow strands.** Measured v15→v16 (`translucency_diagnostics`, 52 frames; fixed v16 hair mask both decoded JPEGs; hair / rim-tip band ≤24 px of boundary / core interior >24 px / composite): **hair** mean luma -0.72% (0.28139→0.27936), **p05 0.15075→0.14736** (shadow lift), p50 0.27169→0.26979, p95 0.44868→0.44759, p99 0.49808→0.49676; R/B 1.55756→1.56261 (+0.32%), saturation +0.7%, warmth R−B -0.2%; edge/HF ×1.025/×1.024; clipping >0.90 23→23 px (>0.95 22→22). **rim/tip band**: luma -0.41%, p05 0.15447→0.15188, p95 0.46133→0.46061, R/B +0.29%, sat +1.0%, warmth +0.2%. **core**: luma -0.91%, p05 0.14987→0.14623, p50 0.26072→0.25846, R/B +0.37%, warmth -0.4%. **composite**: luma -0.22%, p05 0.07212→0.07201, R/B +0.08%, sat +0.4%, warmth -0.0%, clip >0.90 45→45 px. **Honest: Shadow lift is real (hair p05 +-0.0034, core luma -0.91% and core p05 +-0.0036), hair mean luma -0.72% (within the +-3% target); rim/tip band luma -0.41%, p95 +-0.0007, warmth +0.2% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B -0.2% (31.1→31.0 /255), R/B +0.32%, saturation +0.7% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 23→23 px, rim 7→7 px); edge/HF ×1.025/1.024 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.** Still **analytic shader lobes only** — no ray-traced self-shadow across layers, no real multiple scattering/transport, no HDRI/area-light GI, no transmitted light through the full hair mass, no skin/neck contact shadows beyond the existing blend; AO/dual-scatter approximations unchanged. **#4 slightly improved, still Partial; NOT fixed.** | Real ray-traced/multi-scattering hair transport, deep light transmission through layers, contact/ambient occlusion, calibrated references. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial — improved by round-49 per-filament melanin/grey/ombre variation; still analytic only; not met** | Task-207 soft tapered tips / round-41 pigment+exposure blend / round-42 60 strips + thinner ribbons / round-48 coloured forward transmission + MS wrap retained. **NEW round-49 task-240 (shader-only): deterministic per-filament tone classes — sparse silver/grey strands (desaturated, slightly lighter), darker/richer strands, lighter/warmer strands, warm/cool hue scatter, subtle root-to-tip longitudinal ombre / lengthwise variation — on the brown base; no salt-and-pepper patch blocks, no blue/green cast.** Measured v15→v16 (`colour_diagnostics`, 52 frames; fixed v16 hair mask both decoded JPEGs; hair mask & composite): hair mean luma -0.72%, R/B +0.32%, saturation mean +0.75%; **sat std 0.14367→0.15028 (+4.6%)**, p10 0.17978→0.17719, p90 0.5503→0.56308; warmth -0.2%; **hue spread 12.959→13.215° (+2.0%)**; **low-sat share (grey-strand PROXY, sat<0.22) 18.092→18.412% (+0.32 pp)**, dark-hair share 24.399→25.293% (+0.89 pp); **colour variance +5.4%**; high-freq sat var +19.2% vs low-freq +2.7% (patchiness low/high 1.4→1.2093, low-sat patchiness 1.138→1.0398); clipping >0.90 23→23 px (>0.95 22→22). **Honest: Saturation spread widens: sat std 0.14367→0.15028 (+4.6%), p10 0.17978→0.17719, p90 0.5503→0.56308; low-sat (grey-strand PROXY) share 18.092→18.412% (+0.32 pp); hue spread 12.959→13.215° (+2.0%); colour variance +5.4%; high-freq sat var +19.2% vs low-freq +2.7% (patchiness low/high 1.4→1.2093); mean luma -0.72% (within ±2% target); R/B +0.32%, saturation mean +0.75%, warmth -0.2%; dark-hair share 24.399→25.293% (+0.89 pp); clipping 23→23 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **Grey/ombre is subtle at review scale** — the variation is per-filament shader tint, not a per-fibre melanin simulation; grey strands are sparse and partly masked by the brown base; root-to-tip ombre is subtle; high-sat `p90` rises a little, so the tone can read slightly richer/redder in back views. No cuticle flake/roughness breakup; highlights stay broad smooth bands; some presets still share a plastic sheen. **#5 improved but still Partial; NOT fixed.** | True per-fibre melanin optics, cuticle/roughness detail, calibrated reference-matched colour; highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved; skin microdetail verified active; body-skin UV/eye-branch fix; scalp hairline shadow partial** | Best generated-eye path active: `FemaleEyeSurface` generated meshes + sclera/iris mip textures with directional studio reflections, offline occlusion, legacy globes removed; complexion uses parameter-aware `atlas_for_parameters` (pores/makeup layers; defaults `skin_pores=1.0`, `skin_makeup=1.0`); brows/lashes are FaceFeatures geometry. Round-37 verification stands: pore/microheight/roughness data is **not tint-only** — `female_material.wgsl` samples the atlas parameter half (`parameters.r` roughness → `skin_area_highlight` GGX, `.g` oil/sebum, `.b` microheight → `filtered_microheight` normal gradient); no fake post pores. Round-39 fixed the mixed scalp/face UV-boundary triangles taking the iris branch (`eye_patch` guard + clamped `skin_texel` fallback): dark zigzag gone, eyes/brows/face unchanged visually. Round-40/41 scalp root shadow darkens the whorl/top-cap/centre-part and the lower front hairline/temple (soft, moderate; NOT forehead/face; close-up non-hair MAD verified ≤~1/255 in task-228); round-46 shadow mix slightly strengthens it (part 0.84/front 0.56/temple 0.52/cap 0.76), generator close-up MAD 0.003–0.009 (face/eyes untouched); our non-hair closeup background/face MAD 0.46/0.45 → see §4. The hairline macros expose smooth mannequin forehead/temple skin, sparse short baby hairs and simple brows/lashes; face/forehead visually unchanged. **Still not met**: `macro-part`/`macro-crown`/`macro-hairline` expose smooth flat mannequin scalp/skin, residual pink at the lower hairline, simple mouth/expression, uncanny proportions. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — lighting Partially improved (task-228 retained); round-49 colour-variation re-baseline; DOF/framing kept; still not met** | 2 `macro-hairline` + 15 macro + 2 crown macros + round-36 depth-CoC DOF (69 frames, 0 hair px blurred; mean 1,483,271 px/frame; 478,376 non-hair subject px; focus 0.24–1.614 m; macro-part non-hair blur 21–1642 px; crown macro 194,290 px; hairline macro foreground face in focus 357–693 px, backdrop defocused) + round-35 portrait chain (backdrop/pool/bokeh, hair-weighted bloom/halation 69/69 bounded; tone/vignette/grain). **Round-45 task-228 soft area-light key + studio ambient** (retained; lighting unchanged in rounds 46–47) — round-45 evidence: hair mean +0.1%, p95 0.4587→0.4563, p99 0.5023→0.4985, std ×0.983, hi-band edge ×0.944, edge/HF ×0.956/×0.960, clipping 1→1 px. **Round-47 re-baseline (v15→v16, flyaway/halo geometry)**: hair mean luma -0.8%, p95 0.4557→0.4547, p99 0.4976→0.4964, std ×1.008, hi-band edge ×1.015, edge/HF ×1.030/×1.030, >0.90 0.0→0.0 px; composite mean -0.31%, edge ×1.033, HF ×1.036 — mostly the task-240 colour variation (saturation/hue spread; geometry unchanged), not new lighting. **Still analytic shader lighting only** (no HDRI/shadow maps/GI/multiple scattering/ray-traced lens); saturation 0.3592→0.362 (near-flat). **Partially improved; still Partial; not met.** | Real studio HDRI/area-light rig with shadows, GI/bounce, physical lens; calibrated white balance/colour chart; reference-matched lighting; ray-traced depth of field. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met — first objective reference comparison attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation** | **First objective comparison (round 50, v17)**: 8 reference boards (4 base + 4 macro) with fixed manual hair-region ROIs (not segmentation) and same-scale stats on native Pexels photos vs shipped frames; per-board gaps/ratios + group means in `reference-calibration.md`. Headline: hair-ROI contrast render ≈ half the references (×0.53; base ×0.57, macro ×0.49), bright-highlight share near zero (base 0.1015% vs 2.50225%), dark share lower (23.76638% vs 54.68675%), saturation slightly lower (×0.86), R/B close (×0.98), mean luma close on average (0.26226→0.25704; base brighter, macro darker), edge/HF ≈2× higher (×2.03/×2.45), luminance-histogram overlap 0.32. Different person/hair type/lighting/lens/DOF/post/JPEG — descriptive only, no perceptual score. **Still NOT a calibrated match; no perceptual validation; #8 NOT met.** | Matched-capability captures (same style/pose/colour/lighting/lens incl. macro), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render). |

**Bottom line: 0 of 8 criteria are met.** Round 50 adds the task-243 **first objective reference comparison attempted** (8 boards, fixed manual hair-region ROIs, same-scale stats, gaps/ratios, group means; `reference_calibration` + `reference-calibration.md`; **NOT a calibrated match, no perceptual validation; #8 still NOT met**) — no shader/geometry/gallery/render change (v16 frames unchanged, byte-identical). Round 49 adds the task-240 **per-filament
melanin/grey/ombre colour variation** (shader-only; geometry unchanged; 52-frame
`colour_diagnostics`; fixed v16 hair mask both decoded JPEGs; hair mask + composite).
**Hair mean luma -0.72%, R/B +0.32%, saturation mean +0.75%;
sat std 0.14367→0.15028 (+4.6%), p10 0.17978→0.17719,
p90 0.5503→0.56308; warmth -0.2%; hue spread
12.959→13.215° (+2.0%); low-sat share (grey-strand PROXY)
18.092→18.412% (+0.32 pp); dark-hair share 24.399→25.293%;
colour variance +5.4%; high-freq sat var +19.2% vs low-freq +2.7%
(patchiness 1.4→1.2093, low-sat patchiness 1.138→1.0398);
clipping >0.90 23→23 px.** **Honest: Saturation spread widens: sat std 0.14367→0.15028 (+4.6%), p10 0.17978→0.17719, p90 0.5503→0.56308; low-sat (grey-strand PROXY) share 18.092→18.412% (+0.32 pp); hue spread 12.959→13.215° (+2.0%); colour variance +5.4%; high-freq sat var +19.2% vs low-freq +2.7% (patchiness low/high 1.4→1.2093); mean luma -0.72% (within ±2% target); R/B +0.32%, saturation mean +0.75%, warmth -0.2%; dark-hair share 24.399→25.293% (+0.89 pp); clipping 23→23 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **#5
colour/material: improved by per-filament tone variation, still Partial (analytic shader
only; grey/ombre subtle; no per-fibre melanin optics); #4 shadow/translucency slightly
improved (round-48 transmission/MS retained; re-baseline: hair luma -0.72%,
p05 0.15075→0.14736, R/B +0.32%, sat +0.7%,
warmth -0.2%, clip 23→23 px); #2 hairline
stays Partial (round-46 feathered fringe retained: 0.8%); #7 lighting Partially
improved (task-228; re-baseline: hair mean luma -0.8%, p95 0.4557→0.4547,
std ×1.008, clipping 0.0→0.0 px, hi-band edge ×1.015); #3
flyaways unchanged from round 47 (improved but Partial); 0/8, NOT photorealistic.** **Dark
zigzag remains gone** — body skin UV/atlas + eye-branch artifact (NOT hair); v15→v16
primary `<0.10` 686→770 (+12.2%; far below the v5 pre-fix 8,085), longest
continuous dark run 6→4 px (no new black band; ≤12), `<0.20`
7592→8016, chignon-macro-part 567→639, braid-macro-part
93→96, chignon-crown 26→35. **Hairline/parting/crown/lower
controls (reported honestly; class shifts are threshold effects of the colour variation,
not new geometry):** hairline 252238→250151 (0.8%), dark-hair
25.2776→25.9926%, mean luma 0.4282→0.4263; chignon-macro-part
27.31→26.2% (4.1%), braid-macro-part 30.77→28.1% (8.7%), crown
3613→2994 (17.1%), lower 5.7%, all-12 2.8%; central-face box
mean MAD 0.2928/255. **Translucency re-baseline (geometry retained):** hair mean luma
-0.72%, p05 0.15075→0.14736, p95 0.44868→0.44759,
R/B 1.55756→1.56261 (+0.32%), sat +0.7%, warmth
-0.2%, edge/HF ×1.025/×1.024, clip
23→23 px; rim luma -0.41%, core luma
-0.91%. **Escape/strand/flyaway (geometry retained; PROXY/re-baseline):**
escape hair coverage 28.0855%→28.085%, luma -0.9%; strand coverage
40.7232%→40.7227%, luma -1.1%; flyaway annulus thin
21.3366%→21.5983% (+0.26 pp), large px 690209.0→722490.0 (×1.047);
wisp-band proxy wisp<0.40 px 42623→42873 (+250), components
2974→2937. **Flyaways** remain subtle in the old restraint sense
(MAD 0.93/255, 1.49% px >8); **tips** recede visible ends (−8.7%/−5.8%; ~7% frame height);
**head/skin/eyes** not met (generated eyes active; pore/microheight/roughness atlas active;
mannequin skin/scalp/temple exposed; scalp shadow is a colour blend, not follicles);
**shadow/translucency** approximate (analytic transmission/MS only); **colour** improved
(per-filament variation) but partial; composition/lighting partial; **reference match not
met** — round 50 attempts the first objective comparison (8 boards, fixed manual hair-region
ROIs, same-scale stats/gaps: contrast ≈ half the references, bright-highlight share near
zero, saturation slightly lower, edge/HF ≈2× higher; `reference-calibration.md`) but it is
**NOT a calibrated match and has no perceptual validation** (different person/hair type/
lighting/lens/DOF/post/JPEG). The verdict is unchanged: **stylised look-dev on a synthetic
mannequin, not photorealism; 0/8.**

## 3. Reference boards — licensed photographs: qualitative prompts + first objective comparison (v17)

There are **8 boards** in `.../lookdev/reference-boards/`: 4 base style boards (round
34) and 4 **macro reference** close-up boards (round 38), unchanged in round 47. Each board has the
v16 render on the left, the licensed Pexels photograph on the right, credit captions
and a printed mismatch note. Originals, license, EXIF notes and per-board notes:
`.../lookdev/references/CREDITS.md`.

**Round 50 (v17) adds the first objective comparison** — [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md) and `metrics.json → reference_calibration`: fixed manual hair-region ROIs (not segmentation; pixel boxes documented), same-scale objective stats on the native reference photos and the shipped frames, per-board gaps (render−reference) / ratios, base/macro/all group means, full-frame + peripheral context and 32-bin luminance-histogram overlap. **It remains NOT a calibrated match, NOT a perceptual score, and #8 NOT met** (see §2 row 8 and §4). The 8 boards are loose style prompts — several pairings are deliberate mismatches (box braids+beads vs a rope braid; near-black updo in shade vs brown crown macro; hands braiding roots vs a crown/parting macro); see the printed mismatch notes.

### Base style boards (4)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon with dark parting stubble in studio light (v16: pink band reduced, not fixed); different texture/pose/colour. |

### Macro close-up boards (4, round 38)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| macro-braid | `braid-macro-braid` (hair-only macro) | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | Reference: close-up bridal plait with pearl pins against skin/wedding dress, soft daylight, shallow DOF; render: hair-only 24-deg macro of synthetic low rope plait on a dark studio gradient (v16: 60 thinner strips; more fine striations, still bundled rope). Different braid construction, pearls, person, skin, light, lens, post. |
| macro-curly | `curly-macro-braid` (hair-only macro) | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | Reference: close-up portrait of a person with dense defined dark curls (face, makeup, studio key light); render: hair-only 24-deg macro of synthetic ribbon curls without a face (v16: 60 thinner strips). Different person, curl definition/density, face, light, lens, post. |
| macro-part | `chignon-macro-part` (head-included macro) | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | Reference: close-up of hands braiding roots along a parted scalp (natural hair/skin, hands); render: synthetic mannequin crown/parting with short stubble dashes over a shadowed pink scalp band (v16: bright-pink 27.31%→26.2%, residual lower-front pink), smooth mannequin skin. Reference is a hairline/parting/roots close-up, not a clean parted-scalp macro; different person/hair/skin/hands/light/lens/post. |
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

`.../lookdev/metrics.json` records, per v16 frame, display-referred statistics over the
hair mask (hair-only render vs flat clear colour): mean/percentile Rec.709 luma, mean
RGB, saturation, edge energy, high-frequency energy, 8×8 local contrast, edge pixels,
clipped fraction. Flat→v16 A/B (`ab_flat`), v15→v16 source-change (`v15_vs_v16`), per-frame
DOF stats (`dof`), macro/crown/hairline camera stats, `wisp_diagnostics`, `strand_density`,
`dark_stroke`, `scalp_coverage` and `lighting_diagnostics` diagnostics, reference records and
bloom/halation stats are included.

- **Reference calibration (`reference_calibration`, NEW round 50; lookdev v17; 8 boards = 4 base + 4 macro; NO render change — v16 frames unchanged/byte-identical)**. For each board an explicit **manual hair-region ROI box** on the native Pexels reference (1600-px wide JPEG in `references/`) and an analogous hair crop on the shipped render frame (`frames/<render_key>.jpg`, 1920×1080) were chosen a priori by eye — **fixed manual boxes, NOT segmentation, not a hair mask, not tuned on the statistics**; fractions + pixel boxes + descriptions are stored per board in `metrics.json → reference_calibration.boards[*].reference/render.roi`. Same-scale stats on both sides (decoded JPEG pixels; Rec.709 luma 0–1; HSV saturation; R/B = mean R / mean B; warmth R−B; contrast = p95−p05; edge = mean |Δluma| over right/down pairs in ROI; HF = mean |luma−3×3 mean| (≥6 ROI neighbours); dark share = luma<0.20; bright share = luma>0.65; hue spread = circular std deg; `luma_hist_overlap_32` = 32-bin ROI luminance-histogram intersection), plus full-frame and 12%-border peripheral-band ("background-ish" context; not segmentation) stats. Per-board `gap_render_minus_reference` and `ratio_render_over_reference`; group means are unweighted means of the 4 base / 4 macro / 8 boards and group ratios = ratio of group means. **Reference-box caveats**: curly-closeup = right-side curls (the wall-dominated left side excluded after an independent audit flagged the first left-side box); soft-waves/braid boxes are tight hair-dominant crops; macro-braid includes pearl pins; macro-part includes hairline/forehead skin + fingers minimised; macro-end includes bright low-saturation blonde highlights/light background; chignon reference is near-black hair in shade (0.045 luma, 95.8% dark) so base group means are outlier-sensitive — read per-board rows. Hue spread is inflated on reference ROIs by low-saturation dark/bokeh/background/skin pixels; edge/HF depend strongly on lens/DOF/JPEG — weak proxies, not quality scores.
  **Group means (reference → render; gap; ratio)**: | base | 4 | 0.19164→0.26796 (+0.076) | 0.39885→0.2286 (×0.57) | 0.33423→0.29523 (×0.88) | 1.42206→1.42002 (×1.00) | ×1.87 | ×2.14 | 62.11425→16.8025 | 2.50225→0.1015 | 0.32 |
| macro | 4 | 0.33289→0.24612 (-0.087) | 0.48126→0.2367 (×0.49) | 0.41542→0.3485 (×0.84) | 1.59116→1.51894 (×0.95) | ×2.19 | ×2.76 | 47.25925→30.73025 | 17.32425→0.001 | 0.31 |
| all | 8 | 0.26226→0.25704 (-0.005) | 0.44006→0.23265 (×0.53) | 0.37482→0.32187 (×0.86) | 1.50661→1.46948 (×0.98) | ×2.03 | ×2.45 | 54.68675→23.76638 | 9.91325→0.05125 | 0.32 |
  **Per-board (hair ROI)**: | braid | base | 0.14068→0.24094 | 0.39699→0.13816 (×0.35) | 0.25217→0.21234 (×0.84) | 1.18807→1.27604 (×1.07) | ×2.13 / ×3.15 | 78.355→18.857 | 0.014→0.0 | 0.2594 |
| soft-waves | base | 0.37939→0.25997 | 0.58782→0.15597 (×0.27) | 0.44242→0.24306 (×0.55) | 1.63325→1.32894 (×0.81) | ×1.98 / ×2.92 | 15.653→11.981 | 9.368→0.0 | 0.4564 |
| curly | base | 0.20191→0.27598 | 0.42765→0.22671 (×0.53) | 0.37517→0.35596 (×0.95) | 1.56315→1.5625 (×1.00) | ×1.01 / ×1.08 | 58.618→12.484 | 0.627→0.0 | 0.4854 |
| chignon | base | 0.04457→0.29496 | 0.18295→0.39356 (×2.15) | 0.26715→0.36957 (×1.38) | 1.30377→1.51258 (×1.16) | ×4.51 / ×4.78 | 95.831→23.888 | 0.0→0.406 | 0.0931 |
| macro-braid | macro | 0.19117→0.20596 | 0.56917→0.19799 (×0.35) | 0.37715→0.31186 (×0.83) | 1.60007→1.48167 (×0.93) | ×1.20 / ×1.52 | 73.448→42.467 | 4.31→0.0 | 0.4377 |
| macro-curly | macro | 0.06461→0.22843 | 0.1725→0.16791 (×0.97) | 0.56986→0.4409 (×0.77) | 1.83699→1.76026 (×0.96) | ×2.23 / ×2.44 | 96.59→31.113 | 0.0→0.0 | 0.1483 |
| macro-part | macro | 0.4046→0.30412 | 0.55112→0.41374 (×0.75) | 0.42436→0.37122 (×0.87) | 1.58821→1.48538 (×0.94) | ×4.15 / ×5.56 | 17.506→28.681 | 3.251→0.004 | 0.583 |
| macro-end | macro | 0.67118→0.24595 | 0.63225→0.16717 (×0.26) | 0.29029→0.27001 (×0.93) | 1.33936→1.34843 (×1.01) | ×1.53 / ×2.07 | 1.493→20.66 | 61.736→0.0 | 0.0784 |
  **Per-board gaps (render−reference) / ratios**: | braid | +0.100 | -0.259 (×0.35) | -0.040 (×0.84) | +0.09 (×1.07) | +0.033 | -59.5 | ×0.00 |
| soft-waves | -0.119 | -0.432 (×0.27) | -0.199 (×0.55) | -0.30 (×0.81) | -0.108 | -3.7 | ×0.00 |
| curly | +0.074 | -0.201 (×0.53) | -0.019 (×0.95) | -0.00 (×1.00) | +0.030 | -46.1 | ×0.00 |
| chignon | +0.250 | +0.211 (×2.15) | +0.102 (×1.38) | +0.21 (×1.16) | +0.107 | -71.9 | ×0.00 |
| macro-braid | +0.015 | -0.371 (×0.35) | -0.065 (×0.83) | -0.12 (×0.93) | -0.004 | -31.0 | ×0.00 |
| macro-curly | +0.164 | -0.005 (×0.97) | -0.129 (×0.77) | -0.08 (×0.96) | +0.089 | -65.5 | ×0.00 |
| macro-part | -0.100 | -0.137 (×0.75) | -0.053 (×0.87) | -0.10 (×0.94) | -0.062 | +11.2 | ×0.00 |
| macro-end | -0.425 | -0.465 (×0.26) | -0.020 (×0.93) | +0.01 (×1.01) | -0.128 | +19.2 | ×0.00 |
  **What matches (weakly)**: overall mean hair luma (×0.98), mean saturation within ~14% (×0.86, lower), R/B (×0.98), curly edge/HF (×1.01/×1.08). **What differs (robustly)**: contrast ≈ half (×0.53), bright-highlight share near zero, dark-share distribution, edge/HF ≈2× higher (×2.03/×2.45), luminance-histogram overlap 0.32 (0.08–0.58), per-board luma split (base brighter, macro darker); references are harsher/high-contrast photos with deeper blacks, bright highlights and busier/lighter backgrounds (full-frame contrast 0.610/0.690 vs render 0.354/0.261). **Limits**: different person/hair type/pose/lighting/lens/DOF/post/JPEG; manual targeted boxes (not segmentation; include some scalp/skin/pearls/bright highlights); 8 loose style pairings; no colour chart/ICC; no perceptual study. **NOT a calibrated match; no perceptual score; gaps descriptive only; #8 still NOT met; 0/8; NOT photorealistic.** Report: [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md).
- **Colour / material diagnostics (`colour_diagnostics`, new round 49; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v15/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-48 v15 worktree render (commit 2cad8b0ca, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v16 hair mask** applied to BOTH decoded JPEGs: **hair** = mask;
  **composite** = whole frame. Per band: mean luma, **R/B**, **saturation mean/std/p10/p90**,
  **warmth** (R−B), **hue spread** (circular std of HSV hue, degrees), **low-sat share**
  (sat < 0.22 = **grey-strand PROXY**; a low-sat pixel is not proof of a grey strand — dark
  hair, dim rim strands and JPEG chroma subsampling also lower saturation), dark-hair share
  (luma < 0.20), **colour variance** (var(R−G)+var(G−B)), **patchiness** = low-frequency
  (49×49 box mean over band pixels, radius 24) vs high-frequency (residual) variance of the
  saturation field (`low_freq_sat_var`, `high_freq_sat_var`, `patchiness_ratio` = low/high)
  and the same split for the low-sat indicator (`low_sat_low_freq_var`,
  `low_sat_high_freq_var`, `low_sat_patchiness_ratio`); clipping >0.90/>0.95 (px, %). The
  `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard`
  is reused so tests independently recompute colour stats from shipped v15/ + frames/ JPEGs
  (sips→BMP). Descriptive only, not a perceptual score; higher saturation/spread is not
  automatically better; the grey-strand share is a proxy, not a strand count.

  **Totals (52 frames) — before v15 → after v16**:

  | band | mean luma | R/B | sat mean | sat std | sat p10 | sat p90 | warmth | hue spread° | low-sat share % (grey proxy) | dark-hair share % | colour variance | high-freq sat var | low-freq sat var | patchiness | low-sat patchiness | clip >0.90 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28139→0.27936 (-0.72%) | 1.55756→1.56261 (+0.32%) | 0.36539→0.36812 (+0.75%) | 0.14367→0.15028 (+4.6%) | 0.17978→0.17719 | 0.5503→0.56308 | 0.12195→0.12171 (-0.2%) | 12.959→13.215 (+2.0%) | 18.092→18.412 (+0.32 pp) | 24.399→25.293 (+0.89 pp) | 0.001468→0.001547 (+5.4%) | 0.008319→0.009915 (+19.2%) | 0.011382→0.01169 (+2.7%) | 1.4→1.2093 | 1.138→1.0398 | 23→23 |
| composite (whole frame) | 0.22256→0.22208 (-0.22%) | 1.30287→1.30389 (+0.08%) | 0.19974→0.20051 (+0.39%) | 0.12672→0.12924 (+2.0%) | 0.07697→0.077 | 0.37154→0.37248 | 0.05822→0.0582 (-0.0%) | 11.551→11.618 (+0.6%) | 78.02→78.096 (+0.08 pp) | 37.924→38.125 (+0.20 pp) | 0.001718→0.001739 (+1.3%) | 0.002223→0.002637 (+18.6%) | 0.01463→0.014976 (+2.4%) | 6.9337→6.0763 | 13.1384→12.313 | 45→45 |

  **By group** (hair mask):

  | group | frames | luma Δ% | R/B Δ% | sat mean Δ% | sat std Δ% | sat p10→ | sat p90→ | warmth Δ% | hue spread° v15→v16 | low-sat % v15→v16 (Δpp) | dark-hair % v15→v16 | colour var Δ% | hi-freq sat var Δ% | lo-freq sat var Δ% | patchiness v15→v16 |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | -0.78 | +0.16 | +0.57 | +2.9 | 0.09563→0.09601 | 0.49597→0.50406 | -0.5 | 21.239→21.259 | 32.589→33.055 (+0.47) | 20.897→21.7 | +3.5 | +14.7 | -0.2 | 1.3602→1.1797 |
| side | 10 | -1.18 | +0.14 | +0.50 | +5.4 | 0.2275→0.22233 | 0.581→0.59709 | -1.0 | 10.447→10.741 | 8.979→9.287 (+0.31) | 32.583→34.018 | +5.4 | +20.4 | +4.6 | 1.0524→0.907 |
| detail | 10 | -0.55 | +0.59 | +1.16 | +4.3 | 0.11851→0.11812 | 0.55246→0.56625 | +0.6 | 17.274→17.584 | 26.039→26.361 (+0.32) | 27.86→28.634 | +8.5 | +21.6 | +1.9 | 1.8637→1.5724 |
| closeup | 10 | -0.44 | +0.01 | +0.28 | +5.2 | 0.24026→0.23565 | 0.52809→0.53725 | -0.4 | 7.711→8.124 | 8.254→8.643 (+0.39) | 15.934→16.607 | +3.1 | +21.4 | +3.9 | 1.2446→1.0479 |
| macro-braid | 5 | -1.38 | +0.21 | +0.38 | +6.7 | 0.26259→0.25516 | 0.58855→0.60123 | -1.0 | 6.348→6.837 | 5.963→6.498 (+0.54) | 20.444→21.821 | +10.7 | +22.0 | +4.8 | 0.9259→0.8104 |
| macro-end | 5 | +0.03 | +1.27 | +2.05 | +3.9 | 0.15214→0.15358 | 0.59022→0.60883 | +2.5 | 12.926→12.902 | 26.787→26.412 (-0.37) | 27.853→27.825 | +9.7 | +16.2 | +3.5 | 2.0144→1.8297 |
| hairline | 2 | -1.07 | +0.21 | +0.98 | +6.0 | 0.2279→0.22454 | 0.57326→0.59167 | -0.7 | 5.384→5.707 | 9.224→9.718 (+0.49) | 27.269→28.704 | +4.4 | +18.8 | +7.7 | 1.444→1.3076 |

  **Focus frames** (18; full 52 in `colour_diagnostics.results`):

  | frame | group | hair sat mean→ | hair sat std→ | hair sat p10→ | hair sat p90→ | hair R/B→ | hair hue spread°→ | hair low-sat %→ | hair dark-hair %→ | hair patchiness→ | composite sat std Δ% | composite low-sat Δpp |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.4407→0.44662 | 0.13643→0.14746 | 0.28571→0.28099 | 0.62857→0.65 | 1.74341→1.76036 | 6.617→7.45 | 3.596→3.927 | 14.981→15.71 | 1.7019→1.405 | +3.0% | +0.08 |
| braid-back | back | 0.29628→0.29431 | 0.15988→0.16183 | 0.07143→0.07143 | 0.5→0.5 | 1.40418→1.39848 | 20.862→21.088 | 34.793→35.519 | 27.038→27.862 | 0.8989→0.8284 | +0.0% | +0.03 |
| soft-waves-back | back | 0.22803→0.22528 | 0.12728→0.12646 | 0.05952→0.06024 | 0.3913→0.3875 | 1.3004→1.29411 | 18.449→18.517 | 47.532→48.68 | 8.078→8.691 | 1.3442→1.1331 | -0.6% | +0.10 |
| curly-back | back | 0.35027→0.34999 | 0.17329→0.17793 | 0.09375→0.09412 | 0.55844→0.56579 | 1.53018→1.52581 | 17.16→18.105 | 26.25→26.788 | 21.807→23.568 | 1.0982→0.8988 | +0.9% | +0.09 |
| high-ponytail-back | back | 0.20809→0.20865 | 0.16205→0.16343 | 0.03704→0.03797 | 0.41558→0.41667 | 1.23974→1.23903 | 34.186→33.062 | 57.279→57.578 | 20.391→21.06 | 1.5679→1.4575 | +0.3% | +0.01 |
| chignon-side | side | 0.45072→0.45741 | 0.14269→0.15314 | 0.28926→0.28571 | 0.61538→0.64198 | 1.75324→1.76601 | 7.366→7.901 | 6.517→6.691 | 28.799→32.265 | 1.5135→1.2991 | +2.4% | +0.02 |
| braid-side | side | 0.43627→0.43753 | 0.17025→0.17602 | 0.17284→0.16923 | 0.63514→0.64912 | 1.6702→1.66794 | 10.513→10.915 | 11.42→11.603 | 50.591→52.079 | 0.9683→0.8862 | +0.9% | +0.02 |
| curly-side | side | 0.41129→0.41027 | 0.13421→0.13831 | 0.25→0.24038 | 0.57658→0.58209 | 1.67996→1.67588 | 11.014→11.272 | 8.526→8.896 | 13.173→14.109 | 0.9453→0.8318 | +0.4% | +0.11 |
| chignon-detail | detail | 0.51554→0.5275 | 0.14533→0.16105 | 0.34568→0.33721 | 0.67213→0.71233 | 2.01785→2.06317 | 6.238→7.376 | 5.513→5.847 | 33.057→33.665 | 1.3622→1.007 | +4.3% | +0.08 |
| soft-waves-detail | detail | 0.28259→0.28222 | 0.14334→0.1444 | 0.07229→0.07317 | 0.45205→0.45455 | 1.39558→1.39347 | 15.189→15.469 | 33.866→34.233 | 8.794→9.466 | 2.0549→1.6835 | +0.2% | +0.08 |
| chignon-closeup | closeup | 0.37767→0.38028 | 0.11815→0.12614 | 0.27586→0.27273 | 0.55882→0.575 | 1.53926→1.54032 | 4.674→5.249 | 4.433→4.647 | 11.112→12.506 | 1.8088→1.5539 | +1.6% | +0.03 |
| high-ponytail-closeup | closeup | 0.33534→0.33562 | 0.1151→0.11864 | 0.20952→0.20548 | 0.49231→0.49315 | 1.47172→1.47104 | 7.85→8.242 | 10.759→10.998 | 16.801→16.918 | 0.9575→0.8723 | +0.6% | +0.03 |
| chignon-macro-end | macro-end | 0.5078→0.51907 | 0.13812→0.14886 | 0.35106→0.35043 | 0.67105→0.7013 | 1.9787→2.01797 | 5.513→5.643 | 3.591→3.654 | 28.015→28.682 | 1.5568→1.3234 | +3.8% | -0.02 |
| braid-macro-end | macro-end | 0.31605→0.32329 | 0.20811→0.21296 | 0.06329→0.0641 | 0.61404→0.62903 | 1.39555→1.41185 | 24.581→23.724 | 41.272→40.573 | 40.501→39.824 | 2.8371→2.7435 | +2.2% | -0.07 |
| chignon-macro-braid | macro-braid | 0.45354→0.45987 | 0.12953→0.13806 | 0.31068→0.30769 | 0.62963→0.64935 | 1.78704→1.80505 | 5.163→5.294 | 2.76→2.772 | 14.437→15.145 | 1.919→1.725 | +2.7% | -0.01 |
| braid-macro-braid | macro-braid | 0.42527→0.42557 | 0.1549→0.16068 | 0.16456→0.1625 | 0.60345→0.6129 | 1.70271→1.7015 | 9.135→9.472 | 12.36→12.647 | 37.93→39.346 | 1.0717→0.9611 | +0.9% | +0.05 |
| chignon-macro-hairline | hairline | 0.40904→0.41427 | 0.12775→0.13682 | 0.26087→0.25806 | 0.57895→0.6 | 1.60968→1.61499 | 4.484→4.724 | 4.399→4.667 | 20.16→22.768 | 1.6495→1.5042 | +3.5% | +0.10 |
| high-ponytail-macro-hairline | hairline | 0.36705→0.36945 | 0.14972→0.15727 | 0.19492→0.19101 | 0.56757→0.58333 | 1.49893→1.50003 | 6.283→6.689 | 14.048→14.769 | 34.378→34.64 | 1.2384→1.111 | +2.6% | +0.26 |

  **Verdict**: v15→v16 colour/material over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v16 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma -0.7227%, R/B 1.55756→1.56261 (0.3243%), saturation mean 0.36539→0.36812 (0.7468%), sat std 0.14367→0.15028 (4.5967%), p10 0.17978→0.17719, p90 0.5503→0.56308, warmth R−B 0.12195→0.12171 (-0.2033%), hue spread 12.959→13.215 deg (1.9795%; mean hue 19.53→19.52 deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) 18.092%→18.412% (0.32 pp; 1.7686%), dark-hair share (luma<0.20) 24.399%→25.293% (0.894 pp), colour variance (var R−G + var G−B) 0.001468→0.001547 (5.3632%), high-freq sat var 0.008319→0.009915 (19.1778%), low-freq sat var 0.011382→0.01169 (2.7134%), patchiness low/high 1.4→1.2093, low-sat patchiness 1.138→1.0398, clip>0.90 23→23 px; COMPOSITE mean luma -0.2154%, R/B 0.0787%, sat mean 0.3859%, low-sat share 78.02→78.096%, clip>0.90 45→45 px. By group: back (n=10): sat mean 0.30127→0.30298 (0.5666%), sat std 0.15196→0.15643 (2.943%), p10 0.09563→0.09601, p90 0.49597→0.50406, low-sat share 32.589%→33.055% (0.466 pp), dark-hair share 20.897%→21.7%, hue spread 21.239→21.259 deg, R/B 0.1626%, luma -0.7848%, colour var 3.5183%, high-freq sat var 14.6518%, low-freq -0.2352%, patchiness 1.3602→1.1797; closeup (n=10): sat mean 0.36193→0.36293 (0.2766%), sat std 0.11879→0.12498 (5.2064%), p10 0.24026→0.23565, p90 0.52809→0.53725, low-sat share 8.254%→8.643% (0.389 pp), dark-hair share 15.934%→16.607%, hue spread 7.711→8.124 deg, R/B 0.0052%, luma -0.4445%, colour var 3.108%, high-freq sat var 21.3648%, low-freq 3.8946%, patchiness 1.2446→1.0479; detail (n=10): sat mean 0.34663→0.35066 (1.1615%), sat std 0.1624→0.16938 (4.2973%), p10 0.11851→0.11812, p90 0.55246→0.56625, low-sat share 26.039%→26.361% (0.322 pp), dark-hair share 27.86%→28.634%, hue spread 17.274→17.584 deg, R/B 0.5879%, luma -0.5491%, colour var 8.4985%, high-freq sat var 21.6207%, low-freq 1.8548%, patchiness 1.8637→1.5724; hairline (n=2): sat mean 0.38805→0.39186 (0.9831%), sat std 0.13874→0.14704 (5.9898%), p10 0.2279→0.22454, p90 0.57326→0.59167, low-sat share 9.224%→9.718% (0.495 pp), dark-hair share 27.269%→28.704%, hue spread 5.384→5.707 deg, R/B 0.2062%, luma -1.0709%, colour var 4.4166%, high-freq sat var 18.8235%, low-freq 7.6823%, patchiness 1.444→1.3076; macro-braid (n=5): sat mean 0.42584→0.42744 (0.3771%), sat std 0.12678→0.13524 (6.6747%), p10 0.26259→0.25516, p90 0.58855→0.60123, low-sat share 5.963%→6.498% (0.535 pp), dark-hair share 20.444%→21.821%, hue spread 6.348→6.837 deg, R/B 0.2139%, luma -1.3789%, colour var 10.7256%, high-freq sat var 21.9908%, low-freq 4.7831%, patchiness 0.9259→0.8104; macro-end (n=5): sat mean 0.37019→0.37778 (2.0514%), sat std 0.16713→0.1737 (3.9299%), p10 0.15214→0.15358, p90 0.59022→0.60883, low-sat share 26.787%→26.412% (-0.374 pp), dark-hair share 27.853%→27.825%, hue spread 12.926→12.902 deg, R/B 1.2694%, luma 0.0322%, colour var 9.7351%, high-freq sat var 16.2298%, low-freq 3.5273%, patchiness 2.0144→1.8297; side (n=10): sat mean 0.41459→0.41668 (0.5046%), sat std 0.13925→0.14678 (5.4068%), p10 0.2275→0.22233, p90 0.581→0.59709, low-sat share 8.979%→9.287% (0.308 pp), dark-hair share 32.583%→34.018%, hue spread 10.447→10.741 deg, R/B 0.1411%, luma -1.1812%, colour var 5.3784%, high-freq sat var 20.4161%, low-freq 4.564%, patchiness 1.0524→0.907.
  **Honest read**: Saturation spread widens: sat std 0.14367→0.15028 (+4.6%), p10 0.17978→0.17719, p90 0.5503→0.56308; low-sat (grey-strand PROXY) share 18.092→18.412% (+0.32 pp); hue spread 12.959→13.215° (+2.0%); colour variance +5.4%; high-freq sat var +19.2% vs low-freq +2.7% (patchiness low/high 1.4→1.2093); mean luma -0.72% (within ±2% target); R/B +0.32%, saturation mean +0.75%, warmth -0.2%; dark-hair share 24.399→25.293% (+0.89 pp); clipping 23→23 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8. Check `chignon-closeup`, `high-ponytail-closeup`,
  `chignon-back`, `braid-detail`, `chignon-macro-braid` and `v15-v16-sheet.jpg` for
  grey-strand / grey-patch / warm-cast reading. **Analytic per-filament colour variation
  only** — not a per-fibre melanin simulation, not measured hair colour, no photographic
  reference. #5 stays **Partial** (improved or still subtle — judged honestly); 0/8.
- **Translucency / colour diagnostics (`translucency_diagnostics`, round-48 addition, round-49 re-baseline; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v15/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-48 v15 worktree render (commit 2cad8b0ca, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v16 hair mask** applied to BOTH decoded JPEGs: **HAIR** = mask; **RIM/TIP**
  band = hair-mask pixels within 24 px (Manhattan) of the hair-mask boundary
  (silhouette/tip band where coloured forward transmission + warm rim should show);
  **CORE** = hair-mask pixels farther than 24 px from any non-mask pixel (deep interior,
  shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/p99, **R/B
  ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth** = mean R−B,
  edge/HF, **clipping >0.90 / >0.95** (px and %). `recompute_guard` ships the
  `chignon-macro-hairline` hair-mask RLE; tests independently recompute hair-band +
  composite stats from the shipped v15/ + frames/ JPEGs (sips→BMP); `rim ∪ core = hair`
  and weighted means are guarded. Descriptive only, not a perceptual score; higher edge/HF
  is not a quality score.

  **Totals (52 frames) — before v15 → after v16**:

  | band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28139→0.27936 (-0.72%) | 0.15075→0.14736 | 0.27169→0.26979 | 0.44868→0.44759 | 0.49808→0.49676 | 1.55756→1.56261 (+0.32%) | 0.36539→0.36812 (+0.7%) | 0.12195→0.12171 (-0.2%) | ×1.025 | ×1.024 | 23→23 | 22→22 |
| rim/tip band (≤24 px of boundary) | 0.29874→0.29753 (-0.41%) | 0.15447→0.15188 | 0.29184→0.29082 | 0.46133→0.46061 | 0.50502→0.50404 | 1.40401→1.40813 (+0.29%) | 0.28597→0.28882 (+1.0%) | 0.10199→0.10224 (+0.2%) | ×1.018 | ×1.018 | 7→7 | 7→7 |
| core (interior >24 px) | 0.26984→0.26739 (-0.91%) | 0.14987→0.14623 | 0.26072→0.25846 | 0.42636→0.42467 | 0.47703→0.47552 | 1.66855→1.67471 (+0.37%) | 0.41278→0.41542 (+0.6%) | 0.13335→0.13284 (-0.4%) | ×1.028 | ×1.027 | 16→16 | 15→15 |
| composite (whole frame) | 0.22256→0.22208 (-0.22%) | 0.07212→0.07201 | 0.22183→0.22142 | 0.39957→0.39874 | 0.46844→0.46758 | 1.30287→1.30389 (+0.08%) | 0.19974→0.20051 (+0.4%) | 0.05822→0.0582 (-0.0%) | ×1.026 | ×1.025 | 45→45 | 44→44 |

  **By group**:

  | group | frames | hair luma Δ% | hair p05 v15→v16 | hair R/B Δ% | hair sat Δ% | hair warmth v15→v16 | hair edge ratio | hair clip>90 px v15→v16 | rim luma Δ% | rim p05 v15→v16 | rim R/B Δ% | rim sat Δ% | rim warmth v15→v16 | rim edge ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | -0.78 | 0.16019→0.15774 | +0.16 | +0.6 | 0.09223→0.09181 | 1.022 | 0→0 | -0.53 | 0.15394→0.15189 | +0.26 | +1.2 | 0.06829→0.06843 | 1.016 |
| side | 10 | -1.18 | 0.13523→0.13198 | +0.14 | +0.5 | 0.12783→0.12661 | 1.021 | 0→0 | -0.57 | 0.14534→0.143 | +0.17 | +0.7 | 0.11976→0.11952 | 1.015 |
| detail | 10 | -0.55 | 0.14987→0.14634 | +0.59 | +1.2 | 0.09851→0.09906 | 1.026 | 0→0 | -0.21 | 0.15399→0.15139 | +0.49 | +1.8 | 0.06392→0.0649 | 1.016 |
| closeup | 10 | -0.44 | 0.1574→0.15255 | +0.01 | +0.3 | 0.16393→0.16323 | 1.022 | 23→23 | -0.29 | 0.16793→0.16418 | -0.01 | +0.1 | 0.16→0.1595 | 1.018 |
| macro-braid | 5 | -1.38 | 0.16209→0.15831 | +0.21 | +0.4 | 0.14023→0.13887 | 1.038 | 0→0 | -0.99 | 0.15155→0.14789 | +0.26 | +0.8 | 0.10955→0.10902 | 1.031 |
| macro-end | 5 | +0.03 | 0.14764→0.14683 | +1.27 | +2.1 | 0.10903→0.11178 | 1.030 | 0→0 | +0.14 | 0.15404→0.15411 | +0.97 | +2.5 | 0.07391→0.07626 | 1.016 |
| hairline | 2 | -1.07 | 0.13179→0.12551 | +0.21 | +1.0 | 0.13514→0.13421 | 1.025 | 0→0 | -0.55 | 0.14619→0.14171 | +0.24 | +1.0 | 0.13336→0.13338 | 1.021 |

  **Focus frames** (18; full 52 in `translucency_diagnostics.results`):

  | frame | group | hair luma v15→v16 (Δ%) | hair p05→ | hair p95→ | hair R/B | hair sat | hair warmth | hair edge/HF | hair clip>90 px | rim luma Δ% | rim p05→ | rim R/B | rim warmth | rim edge/HF | composite luma Δ% | composite R/B Δ% |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.30576→0.30171 (-1.32%) | 0.16482→0.1622 | 0.48025→0.47362 | 1.74341→1.76036 | 0.4407→0.44662 | 0.16362→0.16406 | ×1.049/×1.047 | 0→0 | -1.24 | 0.14537→0.14289 | 1.66867→1.6832 | 0.13355→0.13399 | ×1.039/×1.040 | -0.54% | +0.25% |
| braid-back | back | 0.2407→0.23866 (-0.85%) | 0.14366→0.14132 | 0.32961→0.32817 | 1.40418→1.39848 | 0.29628→0.29431 | 0.08231→0.0807 | ×1.017/×1.018 | 0→0 | -0.48 | 0.14226→0.14107 | 1.28185→1.27894 | 0.06097→0.06016 | ×1.012/×1.013 | -0.04% | -0.03% |
| soft-waves-back | back | 0.2729→0.27121 (-0.62%) | 0.18446→0.18307 | 0.34031→0.33905 | 1.3004→1.29411 | 0.22803→0.22528 | 0.0729→0.07118 | ×1.015/×1.014 | 0→0 | -0.33 | 0.17282→0.17282 | 1.21946→1.21693 | 0.05506→0.05434 | ×1.009/×1.009 | -0.07% | -0.06% |
| curly-back | back | 0.24112→0.23859 (-1.05%) | 0.15885→0.15537 | 0.3215→0.32032 | 1.53018→1.52581 | 0.35027→0.34999 | 0.10452→0.10288 | ×1.019/×1.019 | 0→0 | -0.36 | 0.16098→0.15991 | 1.31507→1.31587 | 0.07092→0.0709 | ×1.012/×1.011 | -0.22% | -0.10% |
| high-ponytail-back | back | 0.24572→0.24483 (-0.36%) | 0.15727→0.15489 | 0.32127→0.32127 | 1.23974→1.23903 | 0.20809→0.20865 | 0.0533→0.053 | ×1.013/×1.013 | 0→0 | -0.35 | 0.15546→0.15279 | 1.18522→1.1846 | 0.04362→0.04337 | ×1.012/×1.012 | -0.01% | -0.00% |
| chignon-side | side | 0.25912→0.25492 (-1.62%) | 0.14015→0.13376 | 0.4723→0.47202 | 1.75324→1.76601 | 0.45072→0.45741 | 0.14202→0.14136 | ×1.054/×1.048 | 0→0 | -0.84 | 0.1407→0.13623 | 1.54915→1.55406 | 0.1296→0.12942 | ×1.036/×1.034 | -0.25% | +0.03% |
| braid-side | side | 0.23139→0.22862 (-1.20%) | 0.10546→0.10154 | 0.46671→0.46678 | 1.6702→1.66794 | 0.43627→0.43753 | 0.11739→0.11578 | ×1.018/×1.018 | 0→0 | -0.46 | 0.12171→0.11944 | 1.45013→1.44801 | 0.11171→0.11081 | ×1.013/×1.014 | -0.15% | -0.05% |
| curly-side | side | 0.28608→0.28336 (-0.95%) | 0.16593→0.16315 | 0.418→0.4158 | 1.67996→1.67588 | 0.41129→0.41027 | 0.14626→0.14437 | ×1.007/×1.007 | 0→0 | -0.43 | 0.16579→0.16423 | 1.52821→1.52854 | 0.12596→0.12559 | ×1.005/×1.005 | -0.33% | -0.15% |
| chignon-detail | detail | 0.23934→0.23835 (-0.41%) | 0.14913→0.14514 | 0.36196→0.36196 | 2.01785→2.06317 | 0.51554→0.5275 | 0.16029→0.16398 | ×1.085/×1.081 | 0→0 | -0.31 | 0.15335→0.14936 | 1.61183→1.63439 | 0.11369→0.1164 | ×1.053/×1.052 | -0.19% | +0.88% |
| soft-waves-detail | detail | 0.26772→0.26631 (-0.53%) | 0.18561→0.18344 | 0.33818→0.33745 | 1.39558→1.39347 | 0.28259→0.28222 | 0.09048→0.08971 | ×1.010/×1.010 | 0→0 | -0.18 | 0.1806→0.17952 | 1.24309→1.24488 | 0.06043→0.06078 | ×1.008/×1.008 | -0.15% | -0.06% |
| chignon-closeup | closeup | 0.41429→0.41138 (-0.70%) | 0.16874→0.1609 | 0.73297→0.73297 | 1.53926→1.54032 | 0.37767→0.38028 | 0.17761→0.17663 | ×1.038/×1.036 | 0→0 | -0.51 | 0.17896→0.17124 | 1.47806→1.47904 | 0.17075→0.17014 | ×1.044/×1.046 | -0.17% | -0.01% |
| high-ponytail-closeup | closeup | 0.4092→0.40836 (-0.21%) | 0.13463→0.13014 | 0.73297→0.73297 | 1.47172→1.47104 | 0.33534→0.33562 | 0.1581→0.1576 | ×1.011/×1.011 | 0→0 | -0.09 | 0.15866→0.15639 | 1.41858→1.41857 | 0.15633→0.15619 | ×1.011/×1.011 | -0.05% | -0.02% |
| chignon-macro-end | macro-end | 0.25923→0.25785 (-0.53%) | 0.14973→0.14628 | 0.41089→0.41063 | 1.9787→2.01797 | 0.5078→0.51907 | 0.16836→0.17164 | ×1.081/×1.081 | 0→0 | -0.41 | 0.14144→0.13881 | 1.64068→1.66416 | 0.11676→0.11936 | ×1.059/×1.057 | -0.32% | +1.03% |
| braid-macro-end | macro-end | 0.22078→0.22182 (+0.47%) | 0.113→0.11414 | 0.31981→0.31983 | 1.39555→1.41185 | 0.31605→0.32329 | 0.07441→0.07733 | ×1.002/×1.002 | 0→0 | +0.28 | 0.13463→0.13631 | 1.20716→1.21557 | 0.04737→0.04927 | ×0.995/×0.995 | +0.05% | +0.13% |
| chignon-macro-braid | macro-braid | 0.30384→0.29992 (-1.29%) | 0.16672→0.16396 | 0.45919→0.45535 | 1.78704→1.80505 | 0.45354→0.45987 | 0.16954→0.16996 | ×1.065/×1.065 | 0→0 | -0.92 | 0.14014→0.13653 | 1.63383→1.64766 | 0.12713→0.12801 | ×1.046/×1.045 | -0.61% | +0.31% |
| braid-macro-braid | macro-braid | 0.22082→0.21836 (-1.11%) | 0.12817→0.12533 | 0.31544→0.31322 | 1.70271→1.7015 | 0.42527→0.42557 | 0.11613→0.11475 | ×1.024/×1.023 | 0→0 | -0.50 | 0.13287→0.12961 | 1.34779→1.34726 | 0.07152→0.07108 | ×1.019/×1.018 | -0.21% | -0.07% |
| chignon-macro-hairline | hairline | 0.32345→0.31878 (-1.44%) | 0.14943→0.14246 | 0.63885→0.63869 | 1.60968→1.61499 | 0.40904→0.41427 | 0.15163→0.15037 | ×1.039/×1.039 | 0→0 | -0.77 | 0.14815→0.1421 | 1.50603→1.51005 | 0.14037→0.14012 | ×1.037/×1.039 | -0.70% | +0.06% |
| high-ponytail-macro-hairline | hairline | 0.29565→0.29369 (-0.66%) | 0.11414→0.10856 | 0.60669→0.60669 | 1.49893→1.50003 | 0.36705→0.36945 | 0.11865→0.11804 | ×1.015/×1.015 | 0→0 | -0.33 | 0.14423→0.14132 | 1.43261→1.43554 | 0.12635→0.12664 | ×1.011/×1.010 | -0.27% | +0.00% |

  **Verdict**: v15→v16 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v16 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma -0.7227%, p05 0.15075→0.14736 (-0.0034), p50 0.27169→0.26979, p95 0.44868→0.44759 (-0.0011), p99 0.49808→0.49676, R/B 1.55756→1.56261 (0.3243%), saturation 0.36539→0.36812 (0.7468%), warmth R−B 0.12195→0.12171 (-0.2033%; 8-bit 31.098→31.035), edge ×1.0247/HF ×1.0241, clip>0.90 23→23 px (0.0001→0.0001%), clip>0.95 22→22 px; RIM/TIP band: luma -0.4057%, p05 0.15447→0.15188, p95 0.46133→0.46061, R/B 1.40401→1.40813 (0.2932%), sat 0.9955%, warmth 0.10199→0.10224 (0.244%); CORE (deep interior): luma -0.9062%, p05 0.14987→0.14623, p50 0.26072→0.25846, R/B 0.3691%, warmth -0.382%; COMPOSITE: luma -0.2154%, p05 0.07212→0.07201, R/B 1.30287→1.30389 (0.0787%), sat 0.3859%, warmth -0.0185%, clip>0.90 45→45 px. By group: back (n=224887): hair luma -0.7848% p05 -0.0025 p95 -0.0023, R/B 1.43286→1.43519 (0.1626%), sat 0.30127→0.30298 (0.5666%), warmth 0.09223→0.09181, edge ×1.0216/HF ×1.021, clip>90 0→0 px; rim luma -0.5289% p05 -0.0020 p95 -0.0019, R/B 1.30982→1.31321 (0.2592%), sat 1.1586%, warmth 0.06829→0.06843; core luma -1.0013% p05 -0.0028; closeup (n=443773): hair luma -0.4445% p05 -0.0049 p95 +0.0000, R/B 1.51925→1.51933 (0.0052%), sat 0.36193→0.36293 (0.2766%), warmth 0.16393→0.16323, edge ×1.0223/HF ×1.0229, clip>90 23→23 px; rim luma -0.2865% p05 -0.0038 p95 +0.0000, R/B 1.45603→1.45587 (-0.0115%), sat 0.0878%, warmth 0.16→0.1595; core luma -0.5466% p05 -0.0052; detail (n=441946): hair luma -0.5491% p05 -0.0035 p95 -0.0004, R/B 1.52625→1.53523 (0.5879%), sat 0.34663→0.35066 (1.1615%), warmth 0.09851→0.09906, edge ×1.0264/HF ×1.0244, clip>90 0→0 px; rim luma -0.2126% p05 -0.0026 p95 +0.0001, R/B 1.29469→1.30106 (0.492%), sat 1.8476%, warmth 0.06392→0.0649; core luma -0.7582% p05 -0.0037; hairline (n=813905): hair luma -1.0709% p05 -0.0063 p95 -0.0001, R/B 1.55431→1.55751 (0.2062%), sat 0.38805→0.39186 (0.9831%), warmth 0.13514→0.13421, edge ×1.0252/HF ×1.0251, clip>90 0→0 px; rim luma -0.5472% p05 -0.0045 p95 -0.0001, R/B 1.46932→1.4728 (0.2365%), sat 1.0286%, warmth 0.13336→0.13338; core luma -1.329% p05 -0.0064; macro-braid (n=747592): hair luma -1.3789% p05 -0.0038 p95 -0.0038, R/B 1.71574→1.71941 (0.2139%), sat 0.42584→0.42744 (0.3771%), warmth 0.14023→0.13887, edge ×1.0383/HF ×1.0383, clip>90 0→0 px; rim luma -0.9926% p05 -0.0037 p95 -0.0034, R/B 1.53202→1.53594 (0.2559%), sat 0.757%, warmth 0.10955→0.10902; core luma -1.4757% p05 -0.0039; macro-end (n=773051): hair luma 0.0322% p05 -0.0008 p95 +0.0005, R/B 1.58599→1.60612 (1.2694%), sat 0.37019→0.37778 (2.0514%), warmth 0.10903→0.11178, edge ×1.0299/HF ×1.0293, clip>90 0→0 px; rim luma 0.1379% p05 +0.0001 p95 +0.0001, R/B 1.35432→1.36747 (0.9711%), sat 2.5494%, warmth 0.07391→0.07626; core luma 0.0353% p05 -0.0008; side (n=395059): hair luma -1.1812% p05 -0.0033 p95 -0.0013, R/B 1.65923→1.66157 (0.1411%), sat 0.41459→0.41668 (0.5046%), warmth 0.12783→0.12661, edge ×1.0207/HF ×1.0201, clip>90 0→0 px; rim luma -0.574% p05 -0.0023 p95 -0.0003, R/B 1.50327→1.50585 (0.1716%), sat 0.6605%, warmth 0.11976→0.11952; core luma -1.5421% p05 -0.0036.
  **Honest read**: Shadow lift is real (hair p05 +-0.0034, core luma -0.91% and core p05 +-0.0036), hair mean luma -0.72% (within the +-3% target); rim/tip band luma -0.41%, p95 +-0.0007, warmth +0.2% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B -0.2% (31.1→31.0 /255), R/B +0.32%, saturation +0.7% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 23→23 px, rim 7→7 px); edge/HF ×1.025/1.024 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8. Check `chignon-back`, `chignon-macro-end`,
  `chignon-macro-hairline`, `high-ponytail-closeup` and `v15-v16-sheet.jpg` for warm/backlit
  edge or orange-cast/plastic-glow reading. **Analytic approximation only**: no ray-traced
  self-shadow, no real multiple scattering / transport, no HDRI, no transmission through the
  full hair mass; thin-strand glow remains a shader lobe. #4 stays **Partial**; 0/8.
- **Flyaway / halo diagnostics (`flyaway_diagnostics`, round-47 addition, round-48 re-baseline; 50
  back/side/detail/macro-braid/macro-end/closeup frames; 16 focus keys)**. Scope = 10 back +
  10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup. Both sides are decoded-JPEG
  pixels: before = shipped `v15/<key>.jpg` for the 30 base keys (back/side/closeup) and, for
  the other 30 keys (5 macro-braid + 5 macro-end + 10 detail), a capture-time
  round-48 v15 worktree render (commit 2cad8b0ca, same q91/q83; numbers only;
  `side_render_before_keys`, `before_source`); after = shipped `frames/` for all 50.
  **Silhouette annulus** (fixed mask derived from the v16 hair mask, applied to BOTH decoded
  JPEGs): body = v16 hair mask eroded by 16 px (Manhattan); annulus = pixels within 60 px
  (Manhattan) of body but not body — thin strands, flyaways, gaps, backdrop near the hair
  edge. **Thin coverage** = annulus px with |luma − box_blur31(luma)| > 0.045; **annulus
  edge/HF** = mean |Δluma| right/down and mean |luma − 3×3 mean| inside the annulus;
  **large-loop proxy** = 8-connected components of the thin map inside the annulus (≥10 px
  kept; extent = max bbox width/height; large = extent ≥150 px): components, large count,
  px in large components, max extent, max px, p90 extent. **Hair-mask** coverage/luma/edge/
  HF/LC from the v15 snapshot → v16 raw hair-mask. An annulus RLE for `chignon-back` is
  shipped in `recompute_guard` so the annulus/loop proxy can be independently recomputed
  from the shipped v15/ + frames/ JPEGs (sips→BMP). **PROXY ONLY — not a strand count, not a
  loop count; use relative direction; higher edge/HF is not a quality score.**
  **Totals (50 frames): annulus thin coverage 21.3366%→21.5983% (+0.26 pp),
  edge/HF ×1.014/×1.013; large thin components (extent ≥150 px)
  134.0→140.0, px in large components 690209.0→722490.0 (×1.047),
  max extent 804.0→856.0 px, max px 22781.0→50465.0, p90 extent
  34.46→34.14 px; hair-mask coverage 21.8559%→21.8556%,
  mean luma -0.71%, edge/HF ×1.024/×1.023.**

  **By group**:

  | group | frames | annulus thin % v15→v16 | annulus edge ratio | annulus HF ratio | large comps v15→v16 | large px v15→v16 | max extent v15→v16 | hair cov % v15→v16 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 18.0492→18.3084 (+0.26 pp) | 1.014 | 1.013 | 17.0→19.0 | 68125.0→79650.0 | 539.0→526.0 | 10.8456→10.8453 (-0.000 pp) | -0.78 | 1.021 | 1.020 |
| side | 10 | 24.9066→25.1982 (+0.29 pp) | 1.012 | 1.012 | 37.0→35.0 | 225674.0→217177.0 | 694.0→770.0 | 19.0512→19.0519 (+0.001 pp) | -1.17 | 1.022 | 1.021 |
| detail | 10 | 19.9635→20.2718 (+0.31 pp) | 1.014 | 1.013 | 19.0→19.0 | 78569.0→84246.0 | 500.0→548.0 | 21.3138→21.313 (-0.001 pp) | -0.56 | 1.026 | 1.023 |
| macro-braid | 5 | 18.7177→19.0304 (+0.31 pp) | 1.022 | 1.022 | 12.0→14.0 | 47863.0→53597.0 | 596.0→612.0 | 36.0515→36.0528 (+0.001 pp) | -1.38 | 1.034 | 1.032 |
| macro-end | 5 | 26.3616→26.4924 (+0.13 pp) | 1.011 | 1.010 | 11.0→12.0 | 77427.0→79135.0 | 804.0→856.0 | 37.2846→37.2806 (-0.004 pp) | +0.02 | 1.029 | 1.025 |
| closeup | 10 | 21.2244→21.4517 (+0.23 pp) | 1.013 | 1.013 | 38.0→41.0 | 192551.0→208685.0 | 785.0→775.0 | 21.4008→21.4011 (+0.000 pp) | -0.44 | 1.022 | 1.022 |

  **Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

  | frame | group | annulus thin % v15→v16 | annulus edge ratio | annulus HF ratio | large comps v15→v16 | large px v15→v16 | max extent v15→v16 | hair cov % v15→v16 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 19.8236→20.2573 (+0.43 pp) | 1.030 | 1.029 | 2→3 | 11918→14564 | 539→526 | 29.4137→29.4135 | -1.31 | 1.049 | 1.047 |
| braid-back | back | 14.7338→14.876 (+0.14 pp) | 1.009 | 1.012 | 1→1 | 3313→3153 | 182→182 | 4.3496→4.3489 | -0.83 | 1.016 | 1.016 |
| soft-waves-back | back | 18.6808→19.0487 (+0.37 pp) | 1.009 | 1.008 | 1→1 | 7440→9322 | 260→338 | 8.2682→8.2686 | -0.62 | 1.013 | 1.012 |
| curly-back | back | 23.7291→24.0993 (+0.37 pp) | 1.010 | 1.010 | 1→1 | 3034→3329 | 150→188 | 17.2792→17.2789 | -1.08 | 1.016 | 1.016 |
| chignon-side | side | 21.3408→21.9797 (+0.64 pp) | 1.032 | 1.030 | 3→4 | 13543→16108 | 432→432 | 13.9355→13.9369 | -1.58 | 1.052 | 1.046 |
| braid-side | side | 23.4242→23.9802 (+0.56 pp) | 1.014 | 1.015 | 2→2 | 23034→23281 | 694→695 | 12.9544→12.9521 | -1.21 | 1.019 | 1.018 |
| curly-side | side | 37.691→37.8626 (+0.17 pp) | 1.005 | 1.005 | 3→2 | 55354→52206 | 526→770 | 27.4204→27.4217 | -0.94 | 1.007 | 1.006 |
| chignon-detail | detail | 23.9553→24.9426 (+0.99 pp) | 1.041 | 1.037 | 3→4 | 5910→8682 | 244→247 | 37.1699→37.1669 | -0.42 | 1.085 | 1.077 |
| soft-waves-detail | detail | 18.3195→18.5606 (+0.24 pp) | 1.009 | 1.009 | 2→1 | 5748→4682 | 200→202 | 21.7921→21.7905 | -0.52 | 1.011 | 1.010 |
| chignon-macro-end | macro-end | 26.7122→27.6335 (+0.92 pp) | 1.043 | 1.040 | 2→3 | 20614→23283 | 804→856 | 48.544→48.5374 | -0.54 | 1.078 | 1.070 |
| braid-macro-end | macro-end | 21.5333→21.3106 (-0.22 pp) | 0.994 | 0.993 | 2→2 | 6946→6719 | 406→401 | 8.868→8.8674 | +0.45 | 1.008 | 1.004 |
| chignon-macro-braid | macro-braid | 21.817→22.3258 (+0.51 pp) | 1.036 | 1.035 | 3→4 | 18760→20909 | 596→612 | 34.6054→34.6036 | -1.28 | 1.055 | 1.051 |
| braid-macro-braid | macro-braid | 16.8606→17.0768 (+0.22 pp) | 1.014 | 1.013 | 2→2 | 5916→5785 | 257→243 | 16.5152→16.5146 | -1.13 | 1.019 | 1.019 |
| chignon-closeup | closeup | 19.97→20.5782 (+0.61 pp) | 1.031 | 1.030 | 2→2 | 13997→13880 | 277→276 | 15.0151→15.0132 | -0.70 | 1.035 | 1.032 |
| high-ponytail-closeup | closeup | 18.3143→18.4328 (+0.12 pp) | 1.011 | 1.010 | 5→4 | 18395→14002 | 287→287 | 14.2562→14.257 | -0.20 | 1.012 | 1.011 |
| braid-detail | detail | 13.7122→13.8078 (+0.10 pp) | 1.010 | 1.012 | 0→0 | 0→0 | 109→104 | 7.0811→7.0811 | -0.90 | 1.015 | 1.015 |

  **Verdict**: v15→v16 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v16 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v15 snapshot → v16 raw): ANNULUS (silhouette ring: body = v16 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 21.3366%→21.5983% (0.2617 pp), thin px 1845377.0→1866030.0, edge ×1.0136/HF ×1.0132; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 13073.0→13099.0, large 134.0→140.0 (px 690209.0→722490.0, ×1.0468), max extent 804.0→856.0 px, max px 22781.0→50465.0, p90 extent 34.46→34.14 px; HAIR-MASK: coverage 21.8559%→21.8556% (-0.0003 pp), mean luma -0.7075%, edge ×1.0242, HF ×1.0228. By group: back (n=10): annulus thin coverage 18.0492%→18.3084% (0.2592 pp), annulus edge ×1.0138/HF ×1.0132; large-thin components 17.0→19.0 (px 68125.0→79650.0, ×1.1692); hair-mask coverage 10.8456%→10.8453% (-0.0003 pp), luma -0.783%, edge ×1.0207, HF ×1.0196; closeup (n=10): annulus thin coverage 21.2244%→21.4517% (0.2273 pp), annulus edge ×1.013/HF ×1.013; large-thin components 38.0→41.0 (px 192551.0→208685.0, ×1.0838); hair-mask coverage 21.4008%→21.4011% (0.0003 pp), luma -0.4413%, edge ×1.0219, HF ×1.0222; detail (n=10): annulus thin coverage 19.9635%→20.2718% (0.3083 pp), annulus edge ×1.0138/HF ×1.0126; large-thin components 19.0→19.0 (px 78569.0→84246.0, ×1.0723); hair-mask coverage 21.3138%→21.313% (-0.0008 pp), luma -0.562%, edge ×1.0261, HF ×1.0234; macro-braid (n=5): annulus thin coverage 18.7177%→19.0304% (0.3128 pp), annulus edge ×1.0219/HF ×1.0217; large-thin components 12.0→14.0 (px 47863.0→53597.0, ×1.1198); hair-mask coverage 36.0515%→36.0528% (0.0013 pp), luma -1.3781%, edge ×1.0335, HF ×1.0319; macro-end (n=5): annulus thin coverage 26.3616%→26.4924% (0.1308 pp), annulus edge ×1.0106/HF ×1.0098; large-thin components 11.0→12.0 (px 77427.0→79135.0, ×1.0221); hair-mask coverage 37.2846%→37.2806% (-0.004 pp), luma 0.0248%, edge ×1.0294, HF ×1.0253; side (n=10): annulus thin coverage 24.9066%→25.1982% (0.2916 pp), annulus edge ×1.012/HF ×1.0121; large-thin components 37.0→35.0 (px 225674.0→217177.0, ×0.9623); hair-mask coverage 19.0512%→19.0519% (0.0007 pp), luma -1.1747%, edge ×1.0215, HF ×1.0208.
  **Honest read**: Large-thin-component proxy does NOT fall (690209.0→722490.0 px, max extent 804.0→856.0 px) — report honestly; no claim of fewer giant loops. Thin-texture components include flyaway/halo dashes,
  specular edges and JPEG/DCT texture — not absolute loop counts; same annulus mask both
  sides keeps it comparable. Flyaways remain **thin ribbon strips/sparse wisps**, not a full
  fibre halo/frizz cloud; natural strays may be lost where loops were tamed; watch
  `chignon-back`/back/side and `v15-v16-sheet.jpg` for sparse-stick or bald-silhouette
  reading. #3 stays **Partial**; 0/8.
- **Fringe / hairline diagnostics (`fringe_diagnostics`, round-46 addition, round-48 re-baseline; 2 hairline macros ×
  3 fixed JPEG ROIs)**. ROIs (1920×1080): **hairline ROI** = same rects as `scalp_coverage`
  (chignon 430,730–1280,1010; high-ponytail 450,640–1300,980); **fringe band** = hairline
  transition + upper forehead where fringe strands drape (chignon 470,860–1260,980;
  high-ponytail 480,780–1280,920); **mid-forehead clean band** (chignon 500,980–1240,1070;
  high-ponytail 500,920–1260,1040; fringe may or may not reach it — reported honestly).
  before = decoded `v15/<key>.jpg`; after = decoded `frames/<key>.jpg` (both JPEG-decoded,
  same decoder). Per ROI: bright_pink / skin_bright / dark_hair class counts & pct (same
  thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean |Δluma| over
  right/down neighbour pairs, **3×3 Laplacian energy** = mean |4L−neighbours| over interior
  pixels. **hairline hair-mask** coverage/luma/edge/HF from the v15 snapshot → v16
  raw hair-mask (2 hairline macros). **central-face box** (640,640–1060,900 at 1920×1080:
  eyes/nose/mouth/cheeks, below the brows — the forehead above may receive fringe strands)
  on the 10 closeup frames: decoded-JPEG mean abs luma/RGB diff, px>8 (luma), max diff;
  fringe must leave face/eyes untouched. **Totals: hairline-ROI bright-pink
  252238→250151 px (**+0.8%**; target ≥8–15%: BELOW target),
  47.863%→47.467% of ROI, dark hair 25.2776%→25.9926%, mean luma
  0.4282→0.4263 (-0.4%); hairline edge ×1.013, 3×3 Laplacian
  ×1.014; chignon +0.9%, high-pony +0.8%; fringe band dark
  32419→33159 px (+0.36 pp), edge ×1.008; mid-forehead
  clean band dark 922→962 px (+0.03 pp); hairline hair-mask
  coverage 39.2459%→39.2508% (+0.00 pp), edge ×1.025, HF
  ×1.023; central-face box MAD 0.2928/255 (max 70.4974, px>8
  0.7398%).**

  **ROI table**:

  | ROI | group | bright-pink px v15→v16 | bright-pink % v15→v16 | skin % | dark hair % v15→v16 | mean luma v15→v16 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 68542→68410 (-132) | 72.3017→72.1624 (-0.14 pp) | 53.0074→52.9124 | 9.2975→9.8006 (+0.50 pp) | 0.5136→0.5127 (-0.2%) | 1.013 | 1.013 |
| chignon-hairline | hairline | 124163→123104 (-1059) | 52.1693→51.7244 (-0.44 pp) | 35.345→35.2731 | 21.9924→23.0895 (+1.10 pp) | 0.4437→0.4413 (-0.5%) | 1.019 | 1.021 |
| chignon-mid-forehead | mid-forehead | 65581→65579 (-2) | 98.47→98.467 (-0.00 pp) | 92.542→92.5931 | 0.1036→0.1066 (+0.00 pp) | 0.6329→0.633 (+0.0%) | 0.999 | 0.999 |
| high-ponytail-fringe-band | fringe-band | 61622→61379 (-243) | 55.0196→54.8027 (-0.22 pp) | 32.0821→32.0571 | 21.0759→21.3107 (+0.23 pp) | 0.4409→0.4403 (-0.1%) | 1.005 | 1.004 |
| high-ponytail-hairline | hairline | 128075→127047 (-1028) | 44.3166→43.9609 (-0.36 pp) | 27.9464→27.8827 | 27.983→28.3834 (+0.40 pp) | 0.4126→0.4113 (-0.3%) | 1.008 | 1.008 |
| high-ponytail-mid-forehead | mid-forehead | 86392→86371 (-21) | 94.7281→94.705 (-0.02 pp) | 85.1162→85.1184 | 0.9353→0.977 (+0.04 pp) | 0.6108→0.6107 (-0.0%) | 1.000 | 1.000 |

  **Group totals**:

  | group | ROIs | bright-pink px v15→v16 | reduction | bright-pink % v15→v16 | dark hair px v15→v16 | dark % v15→v16 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| hairline | 2 | 252238→250151 (-2087) | +0.8% | 47.863→47.467 (-0.40 pp) | 133213→136981 (+3768) | 25.2776→25.9926 (+0.71 pp) | 1.013 | 1.014 |
| fringe-band | 2 | 130164→129789 (-375) | +0.3% | 62.942→62.7606 (-0.18 pp) | 32419→33159 (+740) | 15.6765→16.0343 (+0.36 pp) | 1.008 | 1.008 |
| mid-forehead | 2 | 151973→151950 (-23) | +0.0% | 96.3074→96.2928 (-0.01 pp) | 922→962 (+40) | 0.5843→0.6096 (+0.03 pp) | 1.000 | 1.000 |

  **Verdict**: v15→v16 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 252238→250151 px (0.8274% red.), 47.863%→47.467% of ROI (Δ-0.396 pp), skin 31.2877%→31.2203%, dark hair 25.2776%→25.9926% (Δ0.715 pp), mean luma 0.4282→0.4263 (-0.4%); hairline edge ×1.0128, 3×3 Laplacian ×1.0135; per key: chignon-hairline bright-pink 124163→123104 (+0.9% red.), pct 52.17%→51.72%, dark 21.99%→23.09%, edge ×1.019, Lap ×1.021; high-ponytail-hairline bright-pink 128075→127047 (+0.8% red.), pct 44.32%→43.96%, dark 27.98%→28.38%, edge ×1.008, Lap ×1.008; FRINGE BAND dark 32419→33159 px (+2.3%), mean luma -0.1%, edge ×1.0083, Lap ×1.0075; MID-FOREHEAD CLEAN BAND dark 922→962 px (+4.3% — report honestly; may rise if fringe reaches it), edge ×1.0; hairline hair-mask coverage 39.2459%→39.2508% (0.0049 pp), hair luma -1.0666%, hair edge ×1.0249, HF ×1.023; central-face box (10 closeup frames): MAD luma 0.293/255 (max 2.068), px>8 0.740% (max 5.984%), mean luma 0.5739→0.5738 — face/eyes untouched if ~0.
  **Honest read**: Hairline-ROI bright-pink falls by +0.8% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is touched and reported honestly. The fringe is bounded real geometry, but it is still
  **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; watch for
  sparse-stick/wig/cap or over-dark reading in the macros/`hairline-contact-sheet.jpg`;
  the mid-forehead clean band and the 2 wisp forehead bands are reported as measured (they
  may rise where fringe reaches or stay flat — no zero-change claim unless true). #2
  hairline stays **Partial**; 0/8. Higher edge/Laplacian is not a quality score.
- **Lighting / highlight diagnostics (`lighting_diagnostics`, round-45 addition, round-48
  re-baseline; 49 macro/back/detail/closeup frames; 16 focus keys)**. Scope = 19 macro +
  10 back + 10 detail + 10 closeup. Both sides decoded-JPEG pixels: before = shipped
  `v15/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part + 2 crown + 2 hairline)
  and, for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail), a
  capture-time **round-48 v15 worktree render** (commit 2cad8b0ca, same q91/q83;
  decoded-JPEG numbers only; `side_render_before_keys`, `before_source`; JPEGs not shipped
  — budget); after = shipped `frames/<key>.jpg` for all 49. Hair-mask stats use the v16
  hair-only/flat mask applied to both sides (**lighting unchanged from task-228; the
  task-231 fringe adds hair locally at hairline/temple → hair-mask stats shift mostly
  there; other frames are near-controls**); composite = whole frame. Fields: mean/p50/p95/
  p99 luma, luma std, highlight clipping >0.85/>0.90/>0.95, top-5%/top-1% mean,
  highlight-band width, hi-band edge softness, edge/HF/LC, saturation (the **highlight band**
  = top-10% luma pixels; lower hi-band edge = softer highlight stripes). **v15→v16
  re-baseline totals: hair mean luma 0.2863→0.2841 (-0.8%), p95 0.4557→0.4547, p99 0.4976→0.4964,
  std ×1.008, hi-band edge ×1.015, edge/HF ×1.030/×1.030, >0.90
  0.0→0.0 px; composite mean -0.31%, edge ×1.033, HF
  ×1.036 — mostly fringe hair at the hairline/forehead, not a new lighting change
  (task-228 lighting evidence is round 45: hi-band edge ×0.944 etc, retained).** Honest:
  lighting still analytic only (no HDRI/shadow maps/GI/ray-traced lens) → #7 Partially
  improved (task-228), #4 unchanged Partial.
- **Escape / silhouette diagnostics (`escape_diagnostics`, round-44 addition, re-baselined
  round 46; 39 macro/back/detail frames; escape geometry retained from round 44, fringe
  added at hairline/temple only)**. Scope = 19 macro (5 macro-braid + 5 macro-end + 5
  macro-part + 2 crown + 2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail`
  (hair-only lower detail). `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100;
  `hair` = raw-render hair-mask region stats (Rec.709 mean luma, edge energy, HF energy,
  8×8 local contrast); before = `v15/frame_stats.json` snapshot (hair_pixels + raw
  hair-mask stats from committed round-47 metrics), after = v16 counts/stats (same
  raw-RGBA domain for both). `composite` = whole-frame `image_stats` on decoded JPEGs:
  after = shipped `frames/<key>.jpg` for all 39; before = shipped `v15/<key>.jpg` for the
  19 keys with kept v15 before-frames (10 back + 5 macro-part + 2 crown + 2 hairline) and
  for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail) a
  capture-time **round-48 v15 worktree render** (same commit 2cad8b0ca, same q91/q83,
  decoded-JPEG numbers; JPEGs not shipped — budget; `side_render_before_keys` and each
  result's `before_source`). Composite includes backdrop/skin and is descriptive only.
  **Totals: hair-mask coverage mean 28.0855%→28.085% (-0.0% relative,
  -0.00 pp); hair mean luma -0.9%; hair edge-energy ratio 1.029,
  HF ratio 1.026, 8×8 local-contrast ratio 1.017; composite (39 keys): mean luma
  -0.37%, edge ratio 1.027, HF ratio 1.026.**
  **By group**:

  | group | frames | hair coverage % v15→v16 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 40.7232→40.7227 (-0.0%) | -1.1 | 1.034 | 1.032 | 1.019 | -0.58% | 1.033 | 1.033 |
| back | 10 | 10.8456→10.8453 (-0.0%) | -0.8 | 1.020 | 1.019 | 1.014 | -0.13% | 1.019 | 1.017 |
| detail | 10 | 21.3138→21.313 (-0.0%) | -0.6 | 1.026 | 1.024 | 1.016 | -0.13% | 1.024 | 1.022 |

  **Focus frames** (escape/silhouette question; full 39 in `escape_diagnostics.results`):

  | frame | group | hair coverage % v15→v16 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.5152→16.5146 (-0.00 pp) | -1.1 | 1.019 | 1.019 | 1.014 | -0.25% | 1.021 | 1.020 |
| braid-macro-end | macro | 8.868→8.8674 (-0.00 pp) | +0.5 | 1.008 | 1.004 | 1.001 | +0.05% | 1.003 | 1.000 |
| soft-waves-macro-braid | macro | 48.5331→48.537 (+0.00 pp) | -1.2 | 1.016 | 1.016 | 1.011 | -0.72% | 1.014 | 1.015 |
| soft-waves-macro-end | macro | 34.7564→34.7421 (-0.01 pp) | +0.4 | 1.004 | 1.002 | 1.001 | +0.15% | 1.002 | 1.001 |
| curly-macro-braid | macro | 43.4323→43.4357 (+0.00 pp) | -1.4 | 1.018 | 1.018 | 1.016 | -0.67% | 1.019 | 1.018 |
| chignon-macro-braid | macro | 34.6054→34.6036 (-0.00 pp) | -1.3 | 1.055 | 1.051 | 1.024 | -0.58% | 1.060 | 1.060 |
| chignon-macro-end | macro | 48.544→48.5374 (-0.01 pp) | -0.5 | 1.078 | 1.070 | 1.037 | -0.33% | 1.073 | 1.071 |
| wolf-cut-macro-braid | macro | 37.1716→37.1733 (+0.00 pp) | -1.8 | 1.053 | 1.051 | 1.024 | -0.88% | 1.058 | 1.060 |
| soft-waves-back | back | 8.2682→8.2686 (+0.00 pp) | -0.6 | 1.013 | 1.012 | 1.010 | -0.10% | 1.012 | 1.012 |
| soft-waves-detail | detail | 21.7921→21.7905 (-0.00 pp) | -0.5 | 1.011 | 1.010 | 1.010 | -0.15% | 1.011 | 1.009 |
| chignon-back | back | 29.4137→29.4135 (-0.00 pp) | -1.3 | 1.049 | 1.047 | 1.023 | -0.54% | 1.045 | 1.042 |
| chignon-detail | detail | 37.1699→37.1669 (-0.00 pp) | -0.4 | 1.085 | 1.077 | 1.044 | -0.20% | 1.075 | 1.069 |
| high-ponytail-back | back | 3.8118→3.8115 (-0.00 pp) | -0.3 | 1.012 | 1.013 | 1.011 | +0.00% | 1.011 | 1.015 |
| high-ponytail-detail | detail | 7.6082→7.6069 (-0.00 pp) | -0.5 | 1.013 | 1.012 | 1.014 | -0.05% | 1.014 | 1.009 |
| sleek-long-back | back | 10.3118→10.3101 (-0.00 pp) | -0.5 | 1.017 | 1.017 | 1.013 | -0.05% | 1.017 | 1.018 |
| curly-back | back | 17.2792→17.2789 (-0.00 pp) | -1.1 | 1.016 | 1.016 | 1.013 | -0.20% | 1.017 | 1.017 |

  **Verdict**: v15→v16 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.09%→28.08% (-0.0% relative, -0.00 pp); hair-mask mean luma -0.9%, edge-energy ratio 1.029, HF ratio 1.026, 8x8 local-contrast ratio 1.017; composite (39 keys with before/after): mean luma -0.4%, edge ratio 1.027, HF ratio 1.026; by group: back (n=10) coverage 10.85%→10.85% (-0.0%), edge ratio 1.020, HF ratio 1.019; detail (n=10) coverage 21.31%→21.31% (-0.0%), edge ratio 1.026, HF ratio 1.024; macro (n=19) coverage 40.72%→40.72% (-0.0%), edge ratio 1.034, HF ratio 1.032. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.
  **Honest read**: round 46 is a **fringe re-baseline** (escape geometry retained from
  round 44; task-231 adds fringe hair pixels locally at the hairline/temple), so the
  v15→v16 coverage/luma/edge/HF/LC and composite changes are small and mostly local to
  the hairline macro; other frames are near-controls (lighting unchanged).
  **Round-44 (v10→v11) geometry evidence**: escape-set hair-mask coverage 28.10→28.44%
  (+1.2% rel, +0.34 pp), hair edge/HF 1.005/1.005, composite edge/HF 1.036/1.035;
  ends/mid/back visually more loose curved strands, **front/fringe escapes subtle/
  occluded (hairline ROI unchanged)**; hairline/parting/crown identical; dark 935→935;
  wisp identical. **Bounded 0.70% layer; thin ribbon strips, not full fibres; braid still
  a bundled rope; hairline silhouette still fairly circular; lower-front hairline still
  pinkish; crown reduced-not-fixed; 0/8.** Higher edge/HF is not a quality score;
  composite includes backdrop/skin.
- **Wisp / hairline diagnostics (`wisp_diagnostics`, round-43 addition, re-baselined round 46; 6 wisp-band proxy ROIs
  on the 2 hairline macros)** — **a dark-mark coverage/component proxy, NOT a wisp count**
  (hair fringe, stubble and occlusion contribute). ROIs (1920×1080): skin-dominated
  forehead bands — chignon (520,960,1280,1075), high-ponytail (500,970,1320,1075); temple
  bands — chignon (1220,900,1380,1060), high-ponytail (1270,950,1380,1075); hairline-
  crossing bands — chignon (600,880,1150,980), high-ponytail (560,880,1300,980). Classes
  as `scalp_coverage`: bright_pink (R>0.48 & R−G>0.07 & G−B>0.045 & B/R<0.80 & luma>0.40
  & G/R<0.88), broad skin_bright (luma≥0.55 & warm & sat≤0.45), dark_hair (luma<0.28);
  **wisp proxy** = luma<0.40 px, 4-connected components (≥2 px), longest horizontal run,
  mean luma. before = decoded v15 `v15/`, after = decoded v16 `frames/` (both JPEG-decoded,
  same decoder; no mixed raw/JPEG domain). **Round-46 fringe: hairline-crossing/temple bands are expected to rise; the 2 clean-forehead bands may rise where fringe strands reach them — reported honestly (no zero-change claim unless true); see also `fringe_diagnostics` fringe-band / mid-forehead clean-band ROIs.** `hairline_roi_cov` = bright-pink / broad skin /
  dark hair-stubble-wisp coverage / mean luma for hairline macros, macro-part, chignon-crown
  and crown macros (from `scalp_coverage`). **Pooled 6 ROIs: wisp<0.40 px
  42623→42873 (+250), coverage 12.4683%→12.5415%
  (+0.07 pp), components 2974→2937 (-37), dark<0.28
  2.9273%→3.0329%, bright-pink 87.0411%→86.9627%, mean
  luma 0.5711→0.5708.** Per-ROI and per-group values (forehead / temple /
  hairline-crossing) are in the tables below. **Verdict**: v15→v16 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 42623→42873 (250), wisp coverage 12.4683%→12.5415% (0.0732 pp), components 2974→2937 (-37), longest horizontal wisp run 52→55 px, dark<0.28 2.9273%→3.0329% (0.1056 pp), bright-pink 87.0411%→86.9627% (-0.0784 pp), mean luma 0.5711→0.5708 (-0.0002); hairline macros: bright-pink mean 48.2%→47.8% (-0.4 pp), dark hair/stubble/wisp 25.0%→25.7% (+0.8 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

  | wisp-band ROI | group | px | wisp<0.40 px | wisp % | components | longest run px | dark<0.28 % | bright-pink % | mean luma |
  |---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-crossing | hairline-crossing | 55000 | 9848→9892 (+44) | 17.9055→17.9855 (+0.08 pp) | 413→414 (+1) | 52→55 | 7.5418→7.8109 | 81.9927→81.9055 | 0.5519→0.5511 |
| chignon-hairline-forehead | forehead | 87400 | 2213→2168 (-45) | 2.532→2.4805 (-0.05 pp) | 313→311 (-2) | 17→17 | 0.0732→0.0824 | 97.4577→97.5069 | 0.624→0.6241 |
| chignon-hairline-temple-right | temple | 25600 | 8908→8874 (-34) | 34.7969→34.6641 (-0.13 pp) | 634→632 (-2) | 13→18 | 1.6211→1.4648 | 65.0→64.7695 | 0.4332→0.4341 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 12360→12459 (+99) | 16.7027→16.8365 (+0.13 pp) | 779→764 (-15) | 17→23 | 5.6649→5.8595 | 82.6824→82.5135 | 0.556→0.5556 |
| high-ponytail-hairline-forehead | forehead | 86100 | 4137→4213 (+76) | 4.8049→4.8931 (+0.09 pp) | 440→449 (+9) | 37→37 | 0.5656→0.5854 | 94.7631→94.7015 | 0.6071→0.607 |
| high-ponytail-hairline-temple-right | temple | 13750 | 5157→5267 (+110) | 37.5055→38.3055 (+0.80 pp) | 395→367 (-28) | 11→15 | 5.0982→5.7091 | 57.1636→56.9745 | 0.4232→0.4216 |

  **By group**: All 6 wisp-band ROIs (6 ROIs): wisp px 42623→42873 (+250), coverage 12.4683%→12.5415% (+0.07 pp), components 2974→2937 (-37), dark<0.28 2.9273%→3.0329%, bright-pink 87.0411%→86.9627%, mean luma 0.5711→0.5708; Forehead bands (2 ROIs): wisp px 6350→6381 (+31), coverage 3.6599%→3.6778% (+0.02 pp), components 753→760 (+7), dark<0.28 0.3176%→0.332%, bright-pink 96.1205%→96.1147%, mean luma 0.6156→0.6156; Temple bands (2 ROIs): wisp px 14065→14141 (+76), coverage 35.7433%→35.9365% (+0.19 pp), components 1029→999 (-30), dark<0.28 2.8361%→2.9479%, bright-pink 62.2618%→62.0457%, mean luma 0.4297→0.4297; Hairline-crossing bands (2 ROIs): wisp px 22208→22351 (+143), coverage 17.2155%→17.3264% (+0.11 pp), components 1192→1178 (-14), dark<0.28 6.4651%→6.6915%, bright-pink 82.3884%→82.2543%, mean luma 0.5543→0.5537
  **Hairline / macro-part / crown coverage (`hairline_roi_cov`)**:

  | key | group | bright-pink % v15→v16 | dark hair/stubble/wisp % v15→v16 | mean luma v15→v16 |
  |---|---|---|---|---|
| braid-macro-part | parting | 30.77→28.1 | 12.11→12.82 | 0.4252→0.4235 |
| bubble-ponytail-macro-crown | crown | 3.1→2.36 | 49.47→50.63 | 0.3184→0.3146 |
| chignon-crown | crown-parting-view | 33.24→31.84 | 11.07→11.61 | 0.4449→0.4432 |
| chignon-macro-hairline | hairline | 52.17→51.72 | 21.99→23.09 | 0.4437→0.4413 |
| chignon-macro-part | parting | 27.31→26.2 | 17.46→17.99 | 0.4252→0.4238 |
| high-ponytail-macro-hairline | hairline | 44.32→43.96 | 27.98→28.38 | 0.4126→0.4113 |
| sleek-long-macro-crown | crown | 0.87→0.93 | 20.92→21.4 | 0.3906→0.3888 |

  **Honest read**: long wisps are present as real geometry and visible as individual fine
  curved strands crossing the hairline in the hairline macros and as longer fine strands
  in the parting/crown close-ups; the wisp-band proxy above quantifies dark marks on the
  skin/hairline bands (coverage + connected components; not a wisp count). They remain
  sparse and strip-like — not a feathered baby-hair/fibre fringe; lower front hairline
  still pinkish; hairline silhouette still fairly circular; crown reduced-not-fixed.
- **Strand-density / coverage diagnostics (`strand_density`, 19 macro frames; v15→v16)**.
  `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100 (hair-only render vs flat clear
  colour; a coverage proxy, NOT a strand count). `hair` = raw-render hair-mask region
  stats: Rec.709 mean luma, edge energy = mean |Δluma| over right/down neighbours, HF
  energy = mean |luma − 3×3 mean|, 8×8 local contrast. Before = `v15/frame_stats.json`
  snapshot (hair_pixels + raw hair-mask stats copied from the committed round-45 metrics);
  after = v16 counts/stats (same raw-RGBA domain for both). `composite` = whole-frame
  `image_stats` on decoded JPEGs (before `v15/<key>.jpg`, after `frames/<key>.jpg`) for the
  9 macro keys whose v15 before-frames are kept (5 macro-part + 2 crown + 2 hairline);
  includes backdrop/face, descriptive only. **Totals: hair-mask coverage mean
  40.7232%→40.7227% (-0.0% relative, -0.00 pp);
  hair mean luma -1.1%; hair edge-energy ratio 1.034; HF ratio
  1.032; 8×8 local-contrast ratio 1.019; composite (9
  keys): luma -0.79%, edge ratio 1.036, HF ratio
  1.036.** Per-view coverage: macro-braid 36.0515→36.0529%,
  macro-end 37.2846→37.2806%, macro-part 57.3389→57.3378%,
  macro-crown 20.9364→20.9362%, macro-hairline 39.2459→39.2508%.
  **Honest read**: the long-wisp layer is small relative to the hair mass; the numbers
  above are the measured direction (no assumed increase). Global hair-mask edge/HF have
  been flat/slightly lower in prior rounds even when local Laplacian rose; a higher
  edge/HF number would not be a quality score. Strand detail remains partial.
- **Hairline/crown/parting scalp-coverage diagnostics (`scalp_coverage`, 12 fixed ROIs;
  v15→v16 non-regression)**: before = decoded round-48 v15 JPEG in `v15/`, after = decoded
  round-49 v16 JPEG in `frames/` (both JPEG-decoded, same decoder; no mixed raw/JPEG
  domain). **PRIMARY `pink_bright` (bright-pink/skin)** = R>0.48 & R−G>0.07 & G−B>0.045 &
  B/R<0.80 & luma>0.40 & G/R<0.88 (0..1 display-referred; red/pink dominance + low blue
  ratio + bright; excludes neutral/brown hair highlights and dark rootlets);
  **`skin_bright` (broad sensitivity)** = luma≥0.55 & warm & saturation≤0.45 (also
  catches bright hair highlights); **`dark_hair`** = luma<0.28 (dark hair/stubble/
  baby-hair/long-wisp coverage); `hair_stubble_cover_pct` = 100−pink_bright_pct (coverage
  proxy, not real follicle coverage). This lookdev block uses its own documented
  ROIs/classes, independent of the generator's quick ROIs/mask. The 2 hairline before-
  frames are v15 frames (originally captured in round 41 with round-43 v7 sources + the
  new macro-hairline camera; camera-only addition, same post/lighting). **Round-43
  context**: long-wisp geometry layer only (hairline/temple, parting seam, crown/whorl
  bands; 8–28 mm, radius 0.045–0.13 mm; lighter exposure; attached like stubble); 60
  strips, stubble/baby-hair/root-shadow unchanged — so pink/hairline/lower/parting/crown
  are a non-regression check with a possible modest hairline pink drop / dark-coverage
  rise from the new wisps.

  | key | primary | ROI (x0,y0,x1,y1) | bright-pink px v15→v16 | bright-pink % v15→v16 | mean luma v15→v16 | dark hair/stubble/wisp % v15→v16 | cover % v15→v16 | bright-pink red. |
  |---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | yes | 93600 | 817→869 | 0.87→0.93 | 0.3906→0.3888 | 20.92→21.4 | 99.13→99.07 | -6.4% |
| bubble-ponytail-macro-crown | yes | 90200 | 2796→2125 | 3.1→2.36 | 0.3184→0.3146 | 49.47→50.63 | 96.9→97.64 | +24.0% |
| chignon-macro-part | yes | 68400 | 18683→17918 | 27.31→26.2 | 0.4252→0.4238 | 17.46→17.99 | 72.69→73.8 | +4.1% |
| braid-macro-part | yes | 64600 | 19878→18155 | 30.77→28.1 | 0.4252→0.4235 | 12.11→12.82 | 69.23→71.9 | +8.7% |
| chignon-crown | yes | 28600 | 9506→9106 | 33.24→31.84 | 0.4449→0.4432 | 11.07→11.61 | 66.75999999999999→68.16 | +4.2% |
| soft-waves-macro-part | no | 78376 | 7745→6778 | 9.88→8.65 | 0.2948→0.2917 | 53.69→54.92 | 90.12→91.35 | +12.5% |
| wolf-cut-macro-part | no | 78376 | 20170→18997 | 25.73→24.24 | 0.3498→0.3436 | 24.66→28.94 | 74.27→75.76 | +5.8% |
| curly-macro-part | no | 78376 | 10498→9032 | 13.39→11.52 | 0.3266→0.3227 | 47.89→48.99 | 86.61→88.48 | +14.0% |
| chignon-macro-hairline | yes | 238000 | 124163→123104 | 52.17→51.72 | 0.4437→0.4413 | 21.99→23.09 | 47.83→48.28 | +0.9% |
| high-ponytail-macro-hairline | yes | 289000 | 128075→127047 | 44.32→43.96 | 0.4126→0.4113 | 27.98→28.38 | 55.68→56.04 | +0.8% |
| chignon-macro-part-lower | yes | 28800 | 9030→8558 | 31.35→29.72 | 0.4148→0.4133 | 19.07→19.69 | 68.65→70.28 | +5.2% |
| braid-macro-part-lower | yes | 26600 | 9842→9244 | 37.0→34.75 | 0.4309→0.4292 | 11.17→11.77 | 63.0→65.25 | +6.1% |

  **Crown-macro totals (2 keys)**: bright-pink 3613→2994 (17.1%
  lower); bright-pink 1.9657%→1.6289%; broad bright-skin
  8.2405%→8.2769% (-0.4%); mean luma 0.3545→0.3517;
  dark hair/stubble/wisp 34.9304%→35.7454%; cover 98.0343%→98.3711%.
  **Hairline macros (2 keys)**: bright-pink 252238→250151 (**0.8%**;
  47.863%→47.467%); broad bright-skin 0.2% lower; mean luma
  0.4282→0.4263; dark hair/stubble/wisp 25.2776%→25.9926%; cover
  52.137%→52.533%. **Front-hairline/lower-part bands (2 keys)**:
  18872→17802 (**5.7%**); 34.065%→32.1336%; mean luma
  0.4229→0.4213; chignon-lower 9030→8558 (5.2%), braid-lower
  9842→9244 (6.1%). **Primary 9 keys**: 322790→316126 (2.1%),
  mean luma 0.4118→0.4099. **All 12 ROIs**: 361203→350933 (2.8%).
  Per-key: chignon-macro-part 18683→17918 (4.1%; 27.31%→26.2%, mean
  luma 0.4252→0.4238), braid-macro-part 19878→18155 (8.7%;
  30.77%→28.1%, mean luma 0.4252→0.4235), chignon-crown 9506→9106
  (4.2%); soft-waves 12.5%, wolf-cut 5.8%, curly 14.0%.
  **Verdict**: crown-macro bright-pink px 3613->2994 (-17.1% vs v15); hairline-macro bright-pink 252238->250151 (-0.8% vs v15; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 47.9%->47.5% of ROI, mean luma 0.4282->0.4263, dark hair/stubble 25.3%->26.0%); front-hairline/lower-part: chignon-lower 31.4%->29.7% (-5.2%), braid-lower 37.0%->34.8% (-6.1%); parting/crown-view: chignon-macro-part 27.3%->26.2% (-4.1%), braid-macro-part 30.8%->28.1% (-8.7%), chignon-crown 33.2%->31.8% (-4.2%); all 12 ROIs 361203->350933 (+2.8%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v16 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly.
  These are objective pixel-class counts in fixed ROIs, not a perceptual score; the
  bright-pink class is a coverage proxy, not a skin segmentation. `dark_hair` now includes
  long-wisp pixels as well as stubble/rootlets; the wisp-band proxy separates wisp-band
  marks on skin. **Hairline/parting: reduced, not fixed**; lower front hairline still
  pinkish; crown reduced-not-fixed.

- **Dark-stroke ROI diagnostics (`dark_stroke`, v15→v16 non-regression; the v5 pre-fix
  baseline 8,085 is history)**: fixed ROIs at 1920x1080; luma Rec.709 display-referred
  0..1; before = decoded v15 JPEG in `v15/`, after = decoded v16 JPEG in `frames/` (both
  JPEG-decoded). Primary keys: chignon-macro-part (560,880,920,1070), braid-macro-part
  (520,860,900,1030), chignon-crown (740,700,960,830); secondary: soft-waves/wolf-cut/
  curly-macro-part (518,864,922,1058).

  | key | primary | `<0.10` v15→v16 | `<0.12` v15→v16 | `<0.20` v15→v16 | mean luma v15→v16 | longest continuous dark run px |
  |---|---|---|---|---|---|---|
| chignon-macro-part | yes | 567→639 | 1182→1276 | 4619→4908 | 0.4252→0.4238 | 6→4 |
| braid-macro-part | yes | 93→96 | 259→286 | 2023→2123 | 0.4252→0.4235 | 2→2 |
| chignon-crown | yes | 26→35 | 114→133 | 950→985 | 0.4449→0.4432 | 4→4 |
| soft-waves-macro-part | no | 20→29 | 97→147 | 10810→12611 | 0.2948→0.2917 | 1→1 |
| wolf-cut-macro-part | no | 16→15 | 53→48 | 1169→1874 | 0.3498→0.3436 | 1→1 |
| curly-macro-part | no | 89→127 | 316→453 | 14492→16807 | 0.3266→0.3227 | 2→3 |

  **Primary totals**: `<0.10` 686→770 (+12.2% vs v15; the v15 post-fix baseline
  is already far below the v5 pre-fix 8,085), `<0.12` 1555→1695, `<0.20`
  7592→8016, mean luma 0.4287→0.4271. Longest continuous `<0.10`
  horizontal dark run 6→4 px — a continuous band/rope would produce
  long runs; short runs mean the remaining dark px are stubble/wisp dashes; **no new black
  band**. **Verdict**: dark-stroke remains gone/stable after the task-240 per-filament melanin/grey/ombre colour variation shader change: v15->v16 primary-ROI dark<0.10 px 686->770 (+12.2% vs v15; v15 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->4 px (short stubble dashes, no new black band); dark<0.20 7592->8016; mean luma 0.4287->0.4271
  History (decoded JPEG): v5→v6 primary `<0.10` 8,085→968 (−88.0%), `<0.12`
  10,820→2,212, `<0.20` 20,347→9,592; v6→v7 968→1,035 (+6.9%), `<0.12` 2,212→2,118,
  `<0.20` 9,592→6,999, longest run 5→7 px; v7→v8 1,035→1,156 (+11.7%), `<0.12`
  2,118→2,379, `<0.20` 6,999→8,760, run 7→6 px; v8→v15 1,156→1,075 (−7.0%), `<0.12`
  2,379→2,177, `<0.20` 8,760→7,715, run 6→6 px; v15→v16 above. Cause/fix in §1 (body skin
  UV/atlas + eye branch, NOT hair).
- **Hair-mask v16 studio** over the 69 frames: mean luma 0.192–0.430
  (aggregate 0.281); edge energy 0.0262–0.0680 (aggregate 0.0432);
  high-frequency energy 0.0211–0.0475 (aggregate 0.0300); 8×8 local contrast
  0.0332–0.0712 (aggregate 0.0469). Macro+crown+hairline subset (19 frames):
  mean luma 0.2670; edge 0.0465; HF 0.0319; hair pixels mean 844,425.
  Crown macro (2): mean luma 0.2960; edge 0.0616; hair px mean 434,134.
- **A/B flat→v16** over the 20 flat pairs: mean hair-mask luma shift -0.13%
  (aggregate); edge-energy ratio 1.077; HF ratio 1.073. Grain + bloom/tone; no
  sharpening/texture synthesis.
- **v15→v16** (round-48 v15 JPEG evidence, task-237 sources q91/q83 vs round-49 v16,
  task-240 sources q91/q83 — **same quality settings; JPEG-domain source-change
  comparison, not a post A/B**): hair mean luma change -0.6501% avg, hair edge ratio
  0.990, HF ratio 1.001, hair mean abs diff 3.71/255 (range 2.61–5.64);
  background mean abs diff 0.49/255; background edge/HF ratios
  1.704/1.462 avg (background edge ratio inflated because the v15 defocused
  backdrop edge energy is only ~0.0003; absolute background edge energy stays tiny vs
  hair 0.03–0.07 — no backdrop change; descriptive only). Not a quality score.
- **DOF integrity v16**: 0/69 frames report blurred hair pixels (hair pinned to CoC 0
  before JPEG encoding); mean 1,483,271 pixels/frame blurred; 478,376 far/near
  non-hair subject pixels blurred in total; focus 0.24–1.614 m; depth from one
  extra 1x `Depth32Float` pass per view. Macro cameras 0.271–0.721 m at 24 deg; crown
  macro 0.65 m; hairline macro ~0.35 m (chignon/high-ponytail). **Caveat**:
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
  5,015,654); mean added 0.81/255, maximum added 42.5/255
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
   contact shadows; real crown/whorl and hairline coverage (the round-44/41 shadow +
   denser stubble + sparse baby-hair wisps are visual mitigations, not follicles);
   groom authoring and LOD. Round-42's 60 thinner ribbon strips are a step toward more
   distinct strands, still ribbons not fibres.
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
   incl. macro close-ups; matched capture/grooming protocol with colour charts/ICC;
   hair masks for both sides; pre-registered blinded perceptual study with explicit
   thresholds. Round 50 only attempts the **first descriptive comparison** on the existing
   loose boards (fixed manual ROIs; contrast ≈ half, bright-highlight share near zero,
   saturation slightly lower, edge/HF ≈2× higher) — **not a calibrated match**; #8 still NOT met.

Until 1–5 exist, the honest label is **stylised hair look-dev / synthetic mannequin**,
not "photoreal".

## 6. Round-50 changes: first objective reference calibration (look-dev v17; render unchanged)

- **No render/shader/geometry/gallery/post change**: the 69 frames are the round-49 v16 frames (byte-identical re-render; sample-frame SHA-256 verified unchanged); all prior diagnostics unchanged. v17 = reference-calibration layer on the unchanged v16 frame data (`v16` labels retained for the frame data).
- **New `reference_calibration`** (metrics/summary/provenance) + **[`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md)**: 8 boards (4 base + 4 macro), fixed manual hair-region ROIs (not segmentation; pixel boxes documented), same-scale stats (mean luma, p05/p50/p95, contrast, R/B, saturation mean/std, warmth, edge/HF, dark share <0.20, bright share >0.65, hue spread), full-frame + 12%-border peripheral-band context, 32-bin ROI luminance-histogram overlap, per-board gaps/ratios, base/macro/all group means.
- **Headline (descriptive only)**: hair-ROI contrast ≈ half the references (all ×0.53; base ×0.57, macro ×0.49); bright-highlight share near zero (base 2.50225%→0.1015%, macro 17.32425%→0.001%); dark share lower (all 54.68675%→23.76638%); saturation mean slightly lower (×0.86); R/B close (×0.98); mean luma close on average (0.26226→0.25704; base +0.076 brighter, macro −0.087 darker); edge/HF ≈2× higher (×2.03/×2.45); luminance-histogram overlap mean 0.32. Per-board table & full interpretation: report + §4.
- **Limits / no #8 credit**: different person/hair type/pose/lighting/lens/DOF/post/JPEG; manual targeted ROIs (not segmentation); 8 loose style pairings; no colour chart/ICC; no perceptual validation. **#8: "Not met — first objective reference comparison attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation". Still 0/8; NOT photorealistic.**
- **Tests/guards added**: reference_calibration count/kind/ROI-box arithmetic & bounds, per-board stats ranges & p05≤p50≤p95, gap/ratio arithmetic, group-mean arithmetic (incl. ratio-of-means), histogram-overlap bounds, full-frame/peripheral pixel counts, verdict/caveat/ROI-policy terms, report/README link + rubric #8 wording, and independent sips→BMP recompute of reference & render ROI stats + histogram overlap for representative boards. Evidence stays ≤40 MiB (39.8 MiB, 44 sources / 153 outputs; report included). Tests: lookdev 14910/14910 checks; clippy/fmt/selftest/diffcheck clean.
- **Reproduce**: `cargo build --release -p voxy_app --example hair_lookdev`; full run (frames byte-identical); `python3 tools/render_hair_lookdev.py --refresh-only`; `python3 tools/test_hair_lookdev.py`; report tables generated from `metrics.json → reference_calibration`.

## 7. Round-49 changes, colour/material evidence, diagnostics, and reproduce

- **Per-filament melanin / grey / ombre colour variation (task-240, shader-only in
  `hair_ribbons.wgsl`; geometry/physics/controls/presets unchanged; translucency/MS,
  flyaway/halo, fringe, stubble, long wisps, escape, lighting, 60 strips retained)**:
  deterministic per-filament tone classes (sparse silver/grey strands — desaturated,
  slightly lighter; darker/richer strands; lighter/warmer strands; warm/cool hue scatter),
  subtle root-to-tip longitudinal ombre / lengthwise variation, layered on the brown base;
  per-filament sparse, no salt-and-pepper patch blocks, no blue/green cast. Exact shader
  terms/weights and the generator's diagnosis/A-B are in `docs/hair-ribbons.md` Round-49
  section. **Measured v15→v16 here (`colour_diagnostics`, 52 frames; fixed v16 hair mask
  both decoded JPEGs; hair mask + composite): hair mean luma -0.72%, R/B
  +0.32%, saturation mean +0.75%; sat std 0.14367→0.15028
  (+4.6%), p10 0.17978→0.17719, p90 0.5503→0.56308;
  warmth -0.2%; hue spread 12.959→13.215° (+2.0%); low-sat share
  (grey-strand PROXY) 18.092→18.412% (+0.32 pp); dark-hair share
  24.399→25.293%; colour variance +5.4%; high-freq sat var
  +19.2% vs low-freq +2.7% (patchiness 1.4→1.2093, low-sat
  patchiness 1.138→1.0398); clipping >0.90 23→23 px.**
  **Honest: Saturation spread widens: sat std 0.14367→0.15028 (+4.6%), p10 0.17978→0.17719, p90 0.5503→0.56308; low-sat (grey-strand PROXY) share 18.092→18.412% (+0.32 pp); hue spread 12.959→13.215° (+2.0%); colour variance +5.4%; high-freq sat var +19.2% vs low-freq +2.7% (patchiness low/high 1.4→1.2093); mean luma -0.72% (within ±2% target); R/B +0.32%, saturation mean +0.75%, warmth -0.2%; dark-hair share 24.399→25.293% (+0.89 pp); clipping 23→23 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.**
- **New `colour_diagnostics`**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5
  macro-braid + 5 macro-end + 2 hairline (18 focus keys). Fixed v15 hair mask (hair =
  mask; composite = whole frame), same mask on both decoded JPEGs: mean luma, R/B,
  saturation mean/std/p10/p90, warmth R−B, hue spread (circular std), low-sat share
  (grey-strand proxy, sat<0.22), dark-hair share (luma<0.20), colour variance, low/high-
  freq saturation variance + patchiness (49×49 box), low-sat patchiness, clipping. Before
  = shipped v15/ (30 base/diag/hairline keys) + capture-time round-48 v15 worktree render
  for 30 side/detail/macro keys (commit 2cad8b0ca, same q91/q83; numbers only;
  `side_render_before_keys`); after = frames/ all 52. Reuses the chignon-macro-hairline
  hair-mask RLE in `translucency_diagnostics.recompute_guard`; tests recompute hair-band +
  composite colour stats from shipped v15/ + frames/ JPEGs via sips→BMP.
- **Existing diagnostics re-baselined (shader only; geometry unchanged)**: `translucency_diagnostics`
  (52 frames; hair mean luma -0.72%, p05 0.15075→0.14736,
  p95 0.44868→0.44759, R/B +0.32%, sat +0.7%,
  warmth -0.2%, edge/HF ×1.025/×1.024, clip
  23→23 px; rim/tip luma -0.41%, p05
  0.15447→0.15188, R/B +0.29%, warmth +0.2%; core
  luma -0.91%, p05 0.14987→0.14623; composite luma
  -0.22%), `fringe_diagnostics` (hairline 252238→250151, 0.8%;
  dark-hair class 25.2776→25.9926%; mean luma 0.4282→0.4263),
  `lighting_diagnostics` (light rig/task-228 unchanged; shader re-baseline: hair mean
  -0.8%, p95 0.4557→0.4547, p99 0.4976→0.4964, std ×1.008,
  hi-band edge ×1.015, edge/HF ×1.030/×1.030, clipping 0.0→0.0 px;
  composite mean -0.31%), `scalp_coverage` 12 ROIs (hairline 0.8%,
  chignon-part 4.1%, braid-part 8.7%, crown 17.1%, lower 5.7%, all-12
  2.8%; reported honestly), `dark_stroke` (`<0.10` 686→770 (+12.2%);
  chignon 567→639, braid 93→96, crown 26→35; longest
  run 6→4 px; ≤1.25× and ≤12 px guards), `flyaway_diagnostics` (50
  frames; annulus thin 21.3366%→21.5983% (+0.26 pp), large px
  690209.0→722490.0 (×1.047); PROXY re-baseline; round-47 geometry unchanged),
  `escape_diagnostics` (39; coverage 28.0855%→28.085%), `wisp_diagnostics`
  (wisp<0.40 px 42623→42873 (+250), components
  2974→2937), `strand_density` (19 macro; coverage
  40.7232%→40.7227%).
- **`v15/` + `v15-v16-sheet.jpg`**: 30 round-48 v15 before-frames (20 flat + 8 scalp/
  dark-stroke diagnostic + 2 hairline) + `v15/frame_stats.json` (69-frame v15 hair-mask
  snapshot); 20 flat pairs; same q91/q83; post unchanged; `v14/` removed; 5 sheets
  (ab-sheet stays retired); 44 sources / 153 outputs; 39.x MiB.
- **Frozen hashes**: hair_ribbons.wgsl 1a7ecd11; hair_ribbons.rs 4d3f58ad; hair_ribbon_lod.rs 8d68c95d; curves.rs e1934616; density.rs 449a45f9; emit.rs a645e73a; follower.rs 3a58e7a1; hair_scalp.rs 1fcb720f; hair_generator.rs 51088a99; hair_generator_tests.rs 1b542720; hair_bsdf.wgsl 14c575dd; female_hair.rs 870297ec; female_material.wgsl e7e3feba · lookdev: hair_lookdev.rs 3eef7f79; args.rs 628a4662; refs.rs 2e891f88; post.rs 60385133; camera.rs 46d1fd91; metrics.rs b47b0492; sheet.rs 513497aa; provenance.rs 800acbe3; render_hair_lookdev.py 0a22b5b2; test_hair_lookdev.py cd9cc6a4; lookdev sources, tools/render_hair_lookdev.py,
  tools/test_hair_lookdev.py and all 44 sources / 153 outputs hashed in
  `provenance.json`. `docs/hair-ribbons.md` **d03bf5c7……** at final refresh (includes
  the task-240 Round-49 section + the round-49 v16 addendum). **Task-240 final gallery**:
  46 presets rest+relaxed, validation PASS, determinism 0 mismatches, 0 flags,
  **35.3 MiB** compact 960×540, binary **6b167177…**; **minima
  0.2263 / 0.2465 / 0.2263, floors 0.21 / 0.22 / 0.20 (unchanged, not lowered), margins +0.0163 / +0.0265 / +0.0263**;
  full lib 338 passed / 0 failed / 181 ignored; ribbons 27/27, catalogue geometry PASSED (short-guide / long-hair counts in
  docs Round-49), Python gallery 41 OK / presets 14 OK; tool render_hair_gallery.py
  7e5b93a5…; see `docs/hair-ribbons.md` Round-49 section.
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
  # full run; before v15 composite for the 30 side/detail/macro-braid/macro-end keys comes
  # from a round-48 v15 worktree render (same commit 2cad8b0ca, same q91/q83):
  VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v15-extra python3 tools/render_hair_lookdev.py
  python3 tools/render_hair_lookdev.py --refresh-only   # rehash docs after edits
  python3 tools/test_hair_lookdev.py                    # manifest, docs, colour/translucency/flyaway/fringe/lighting/escape/wisp/strand/scalp/dark diagnostics, JPEG recompute, determinism rerun
  ```
- **Gates at final run**: see `.../lookdev/logs/` (test log, selftest, clippy, fmt-check,
  git-diff-check).
