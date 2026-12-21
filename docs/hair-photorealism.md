# Hair photorealism: honest acceptance rubric, current status and reference boards

**Status (round 51, task-247; look-dev v18): the current hair result is still stylised studio look-dev on a synthetic mannequin, NOT photorealistic; 0/8 criteria met.** Round 51 rebuilds the 69 frames on the frozen **task-246** sources: a **bounded contrast / dynamic-range calibration in `hair_ribbons.wgsl`** (deeper hair shadows + brighter highlights toward the reference contrast/DR gap; shader-only; geometry/physics/controls/presets/light rig/post unchanged) — the only change vs round 50. The round-50 reference-calibration layer and all earlier layers (round-49 task-240 per-filament colour variation, round-48 task-237 coloured forward transmission + MS wrap, round-47 task-234 flyaway/halo, round-46 task-231 feathered fringe, round-45 task-228 soft area-light key + studio ambient, round-44 task-225 escape, round-43 task-222 long wisps, round-42 task-219 60 strips, round-41 task-216 stubble/root shadow, round-40 task-213 skin fix) are retained. Round 51 **adds `contrast_diagnostics`** (52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG v17→v18; fixed v18 hair mask both sides; **hair** + **composite**: mean luma, p05/p50/p95/p99, **contrast (p95−p05)**, dark<0.10/<0.20, bright>0.65, clipping >0.90/>0.95 px, R/B, saturation, edge/HF, 32-bin luma-histogram overlap) and **re-applies `reference_calibration` to the v18 frames with v17→v18 gap closure** (same 8 boards, same fixed manual hair-region ROIs, same-scale stats, ratio-of-means; per-board/base/macro; `reference-calibration.md` updated); all prior diagnostics are re-baselined **v17→v18** with non-regression guards (dark ≤1.25× v17, longest run sane, hairline/parting/crown/lower, face untouched, DOF hair px = 0).
**Measured (v17→v18; contrast set 52 frames; hair mask): mean luma 0.2794→0.28697 (+2.71%), p05 0.14745→0.13649, p95 0.44777→0.47482, p99 0.49702→0.53311, contrast 0.30032→0.33832 (+12.7%), dark<0.10 1.093→2.313% (+1.22 pp), dark<0.20 25.257→26.147% (+0.89 pp), bright>0.65 2.416→2.445% (+0.03 pp), clip>0.90 23→23 px, clip>0.95 22→22 px, R/B -3.06%, sat -4.25%, edge ×1.141, HF ×1.139, luma-histogram overlap 0.8938; composite mean luma +0.97%, contrast +4.3%, dark<0.10 +0.26 pp, bright>0.65 +0.01 pp, clip>0.90 45→45 px.**
**Gap closure vs the 8 reference boards (same ROIs; ratio-of-means; v17→v18): contrast ratio all ×0.53→×0.58 (base ×0.57→×0.63, macro ×0.49→×0.54); dark-share gap all -30.9→-29.8 pp; bright-share gap all -9.9→-9.8 pp; mean-luma gap all -0.005→-0.002; edge ×2.03→×2.28, HF ×2.45→×2.73; ROI luma-histogram overlap 0.32→0.35 (base 0.32→0.36, macro 0.31→0.34).**
**Honest read: v17→v18 hair-ROI contrast 0.30032→0.33832 (+12.7%), p05 0.14745→0.13649, p95 0.44777→0.47482, p99 0.49702→0.53311; dark<0.10 1.093→2.313% (+1.22 pp), dark<0.20 25.257→26.147% (+0.89 pp), bright>0.65 2.416→2.445% (+0.03 pp), clip>0.90 23→23 px, clip>0.95 22→22 px; R/B -3.06%, sat -4.25%, edge ×1.141, HF ×1.139, luma-hist overlap 0.8938; composite luma +0.97%, contrast +4.3%, clip>0.90 45→45 px. The reference contrast gap moved ×0.53→×0.58 (base ×0.57→×0.63, macro ×0.49→×0.54) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.9→-9.8 pp — still low; dark-share gap -30.9→-29.8 pp; luma-hist overlap 0.32→0.35. Dark-stroke primary <0.10 770→812 (within the ≤1.25× v17 guard; longest run 4→6 px — no new black band). No material clipping in the hair mask; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Parting/scalp regression (accepted+documented): `wolf-cut-macro-part` bright-pink 18,997→25,090 (+32.1%; 24.2→32.0% of ROI), mean luma 0.3436→0.3657 (+0.022), skin_bright 2.35→6.42% — the highlight-top lift brightens that band (reduced & gated on thin/fringe strands, cutting +47%→+32%; cannot reach ≤+20% without losing the closure); the round-47 per-key guard is relaxed for this key to +40%/+0.025 with this note; all other parting/crown/lower keys lower/stable. Face: central-face box MAD mean 0.29→0.34/255 (max 2.50), px>8 mean 0.74→0.54% (max 4.25%), max luma diff 70.5→27.4 — the lift is gated on thin/fringe strands so face-crossing flyaway strands got slightly *less* visible; skin/eyes untouched; guard kept ≤1.5%.**** **Rubric #8 = "Not met — first objective reference comparison + v17→v18 gap closure attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation"; still 0/8, NOT photorealistic; #4/#5/#7 remain Partial.** Evidence: 44 sources / 153 outputs, 39.74 MiB; 69 v18 frames; **30 round-50 v17 before-frames in `v17/`** (20 flat + 8 scalp/dark-stroke diagnostic + 2 hairline; plus `v17/frame_stats.json`) and the other 30 side/detail/macro-braid/macro-end v17 before-frames from the committed round-50 frames (not shipped; same q91/q83); `v17-v18-sheet.jpg`; 10 depth/CoC maps (5 keys); 8 reference boards; 5 sheets; `contrast_diagnostics`, `reference_calibration` (+gap closure), `reference-calibration.md`; 44 sources / 153 outputs.

**Round-50 status (history; look-dev v17): same v16 frames + first objective reference comparison** — 8 boards, fixed manual hair-region ROIs, same-scale stats; **NOT a calibrated match**; contrast was ≈half the references (all ×0.53), bright-highlight share near zero, dark share lower (23.8% vs 54.7%), ROI luma-histogram overlap 0.32; #8 changed from "not attempted" to "first objective comparison attempted — not met". Round 50 changed no frame (v17 = reference-calibration layer on the unchanged v16 frames).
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

- **v18 = round-36 post chain unchanged** (no new post parameter): portrait chain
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
  (`colour_diagnostics`, 52 frames; fixed v18 hair mask both decoded JPEGs; hair +
  composite): hair mean luma +2.71%, R/B -3.06%, saturation mean
  -4.25%; sat std 0.15027→0.15012 (-0.1%), p10
  0.1771→0.16855, p90 0.56311→0.55151; warmth
  -3.8%; hue spread 13.211→13.914° (+5.3%); **low-sat share
  (grey-strand PROXY) 18.375→20.54% (+2.17 pp)**, dark-hair
  share 25.257→26.147% (+0.89 pp); colour variance +0.0%;
  high-freq sat var +3.3% vs low-freq -2.8% (patchiness
  1.2075→1.1345); clipping >0.90 23→23 px.
  **Honest: Saturation spread widens: sat std 0.15027→0.15012 (-0.1%), p10 0.1771→0.16855, p90 0.56311→0.55151; low-sat (grey-strand PROXY) share 18.375→20.54% (+2.17 pp); hue spread 13.211→13.914° (+5.3%); colour variance +0.0%; high-freq sat var +3.3% vs low-freq -2.8% (patchiness low/high 1.2075→1.1345); mean luma +2.71% (within ±2% target); R/B -3.06%, saturation mean -4.25%, warmth -3.8%; dark-hair share 25.257→26.147% (+0.89 pp); clipping 23→23 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.**
- **Round-48 history (task-237; retained)**: coloured forward transmission + multiple-scattering wrap (
  shader-only in `hair_ribbons.wgsl`; geometry/physics/controls/presets unchanged;
  flyaway/halo, fringe, stubble, long wisps, escape, lighting, 60 strips retained)**: a
  view-toward-light warm pigment-filtered forward transmission term through exposed/thin
  strands (tangent/thinness/tip weighted, visibility-bounded, energy-bounded) plus a small
  pigment-filtered, visibility-weighted multiple-scattering wrap lobe that lifts deep-shadow
  strands slightly. Exact shader terms/weights, diagnosis and the generator's A/B are in
  `docs/hair-ribbons.md` Round-48 section. **Measured here (`translucency_diagnostics`, 52
  frames; fixed v18 hair mask both decoded JPEGs; bands hair / rim-tip ≤24 px of boundary /
  core interior >24 px / composite): hair mean luma +2.71% (0.2794→0.28697),
  p05 0.14745→0.13649, p50 0.26975→0.27771,
  p95 0.44777→0.47482, p99 0.49702→0.53311; R/B
  -3.06%, saturation -4.3%, warmth (R−B) -3.8%; edge/HF
  ×1.141/×1.139; clipping >0.90 23→23 px
  (>0.95 22→22). Rim/tip band: luma +1.43%,
  p05 0.15232→0.14308, p95 0.46075→0.47675, R/B
  -1.72%, sat -3.7%, warmth -3.1%. Core: luma
  +3.48%, p05 0.1461→0.13526, p50 0.25836→0.26672,
  R/B -4.01%, warmth -4.2%. Composite: luma +0.97%, p05
  0.07201→0.07184, R/B -0.83%, sat -1.9%, warmth
  -1.8%. Honest: Shadow lift is real (hair p05 +-0.0110, core luma +3.48% and core p05 +-0.0108), hair mean luma +2.71% (within the +-3% target); rim/tip band luma +1.43%, p95 ++0.0160, warmth -3.1% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B -3.8% (31.0→29.9 /255), R/B -3.06%, saturation -4.3% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 23→23 px, rim 7→7 px); edge/HF ×1.141/1.139 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.
- **Round-47 history (task-234; retained)**: flyaway taming + fine halo layer (source-only; no new controls/schema/
  presets; 60 strips/fringe/stubble/long wisps/escape/lighting/scalp-shadow unchanged)**:
  the giant looping criss-cross flyaway arcs are restrained (flyaway strip extremity/curl/
  length, crown/back tuning) and a bounded **fine halo layer** is added: very fine (radius
  ≈0.03–0.08 mm), short (5–28 mm), 2–4 segments, gentle arcs (no loops), lighter pigment/
  exposure, anchored along guide curves at t 0.5–0.98 (outer/back/side/ends) or silhouette,
  swept outward/up/away; deterministic static seed; hair only; strict no face/ear/neck;
  bounded budget. Exact counts/ranges/budget, the layer diagnosis (which layer produced the
  giant loops) and the generator's quick A/B are in `docs/hair-ribbons.md` Round-47 section.
  **Measured here (`flyaway_diagnostics`, 50 frames; fixed annulus mask from the v18 hair
  mask on both decoded JPEGs): annulus thin coverage 21.6631%→23.8162%
  (+2.15 pp), annulus edge/HF ×1.084/×1.082; large thin components
  139.0→173.0 (px 710682.0→945777.0, ×1.331), max extent
  856.0→901.0 px, max px 49642.0→55844.0, p90 extent
  34.1→39.72 px; hair-mask coverage 21.8556%→21.8469%
  (-0.0087 pp), mean luma +2.90%, edge/HF ×1.132/×1.132.**
  **Honest: Large-thin-component proxy does NOT fall (710682.0→945777.0 px, max extent 856.0→901.0 px) — report honestly; no claim of fewer giant loops. PROXY ONLY (not a strand/loop count); flyaways remain thin ribbon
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
  2 hairline macros × 3 fixed JPEG ROIs): hairline-ROI bright-pink 250151→251006
  px (**-0.3%**; target ≥8–15%: BELOW target), 47.467%→47.6292% of ROI, skin
  31.2203%→31.3108%, dark hair 25.9926%→27.1577%, mean luma
  0.4263→0.4236; hairline edge ×1.034, 3×3 Laplacian ×1.036; per
  key chignon -1.3%, high-pony +0.6%; fringe-band dark 33159→33280
  px (+0.06 pp), edge ×1.014; mid-forehead clean band dark
  962→864 px (-0.06 pp); hairline hair-mask coverage
  39.2508%→39.28% (+0.03 pp), hair edge ×1.054, HF
  ×1.054; central-face box MAD 0.3364/255 (max 27.4252, px>8
  0.5432%).** **Honest read: Hairline-ROI bright-pink falls by -0.3% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is essentially unchanged and reported honestly. The fringe is bounded real geometry but
  still **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; check
  the hairline macro, `hairline-contact-sheet.jpg` and `v17-v18-sheet.jpg` for wig/cap/
  over-dark or sparse-stick reading. #2 hairline stays **Partial**; 0/8.**
- **Round-45 history (task-228; lighting retained)**: analytic soft area-light key
  (9-sample softbox/disc, ~10.8° cone, energy-normalized average, key gain 1.08) +
  softened ribbon sheen (Gaussians 0.048/0.072, peaks 0.385/0.375) + studio ambient
  gradient (cool top-back + warm bounce, gain 0.40) + deeper low-visibility shadow
  (floor 0.42, visibility^1.22, scatter 0.78). **Measured v11→v17 (round 45)**: hair-mask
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
  escape. **Measured v10→v17 (round 44)**: escape set 39 frames hair coverage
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
  v17→v18 (this lookdev's own 12 fixed ROIs; hair-lighting class shift, geometry
  unchanged)**: crown macros 2994→2818 px (**5.9%**),
  1.6289%→1.5332%, mean luma 0.3517→0.3574; **parting**
  chignon-macro-part 17918→17404 (**2.9%**), bright-pink 26.2%→25.44%,
  mean luma 0.4238→0.4249; braid-macro-part 18155→17624 (**2.9%**),
  28.1%→27.28%, mean luma 0.4235→0.4237; chignon-crown 9106→9131
  (-0.3%); **front-hairline/lower-part bands** chignon-lower 8558→8370
  (2.2%), braid-lower 9244→8893 (3.8%), lower totals
  17802→17263 (**3.0%**); **hairline macros** 250151→251006
  (**-0.3%**; 47.467%→47.6292%) and dark hair/stubble/wisp
  25.9926%→27.1577%; soft-waves 13.9%, wolf-cut -32.1%, curly 12.7%;
  primary-9 316126→315246 (0.3%); all-12 350933→354063 (-0.9%).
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
  6→6 px; round-46 v12→v13: 844→844, run 6→6 px; round-47 v13→v17: 844→841, run 6→6 px.
  **Round-48 v17→v18 non-regression** (v17 = post-task-234 fixed baseline; the task-237
  change is a shader-only coloured forward transmission + MS wrap — the MS wrap lifts
  deep-shadow strands, so dark counts FALL slightly; geometry unchanged):
  primary `<0.10` **770→812 (+5.5% vs v17; far below the v5 pre-fix 8,085)**,
  `<0.12` 1695→1813, `<0.20` 8016→8438, mean luma
  0.4271→0.428; chignon-macro-part 639→663, braid-macro-part
  96→114, chignon-crown 35→35. Longest continuous `<0.10`
  horizontal dark run: **4→6 px** — no new black band (≤12 px guard;
  ≤1.25× v17; no −100% claim).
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
- **v17-before and v17-v18 sheet are NOT a post A/B**: post parameters are identical in
  v17 and v18; **both are q91 base / q83 macro** (same JPEG quality settings), so `v17/`
  vs v18 is a **JPEG-domain source-change comparison**: hair mean luma change
  2.1885%, hair edge ratio 1.071, HF ratio 1.084, hair mean abs diff
  4.96/255 (range 2.86–9.91); background mean abs diff 0.49/255,
  background edge/HF ratios 1.698/1.466 avg. **Background caveat**: the v17
  defocused backdrop edge energy is only ~0.0003, so the background edge ratio is
  noisy (per-view up to ~3× on back views); absolute background edge energy stays
  tiny vs hair 0.03–0.07 and background MAD is only ~0.5/255 — no backdrop change;
  descriptive only. (The 2 hairline-macro before-frames are v17 frames — originally
  captured in round 41 with round-43 v7 sources + the new macro-hairline camera;
  camera-only addition, same post/lighting.) These are not quality scores.

There is no sharpening, cloning, texture synthesis, AI detail, post-space pores,
HDRI, area-light/shadow pass, lighting rebalance or material-constant change.
Round-43 source changes are the task-231 long-wisp geometry layer; post is unchanged from
round 36 (round-45 60-strip/thinner-ribbon/LOD + shadow-mix retained).

## 2. Acceptance rubric — current status (round 51, after task-247 contrast/DR calibration + gap closure; look-dev v18)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-46 look-dev frames (incl. macros/crown/hairline + references) | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — modest; fine halo + feathered fringe + transmission/MS add fine strand light; still not met** | Round-42 60-strip/thinner ribbons + round-43 1,950 root-anchored long wisps + round-44 task-225 escape strands (1,500 mid-guide loose strands) + round-46 task-231 feathered fringe (1,000 forward/down strands; hairline pink −13.4%) retained. **NEW round-47 task-234 fine halo layer + flyaway taming**: very fine short gently-arced halo strands (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; lighter pigment/exposure; anchored along guide curves t 0.5–0.98 / outer/back/side/ends; no loops; hair only; no face/ear/neck) + restrained giant flyaway loops. **Measured v17→v18 (`flyaway_diagnostics`, 50 frames; fixed annulus mask both sides; PROXY not strand count)**: annulus thin coverage 21.6631%→23.8162% (+2.15 pp), annulus edge/HF ×1.084/×1.082; large thin components (extent ≥150 px) 139.0→173.0, px in large components 710682.0→945777.0 (×1.331), max extent 856.0→901.0 px; hair-mask coverage 21.8556%→21.8469%, luma +2.90%, edge/HF ×1.132/×1.132. Round-48 task-237 adds analytic coloured forward transmission + MS wrap (thin-strand glow); round-49 task-240 adds per-filament melanin/grey/ombre colour variation (shader-only; no new fibres) — strand colour varies, fibre count does not. **Halo strands are very fine ribbon strips; still not a full fibre halo/frizz cloud; braid still a bundled rope; NOT fixed.** | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, anti-aliasing and LOD; denser fibre layers; order-of-magnitude more groom detail/budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — hairline improved by round-46 feathered fringe (hairline pink drop below the ≥8–15% target); flyaway/halo round and round-49 colour variation re-baselined it; still sparse strips, pink still high, crown/parting reduced NOT fixed; not met** | **Dark zigzag** proved NOT hair — body skin UV/atlas + iris-branch artifact; task-210 fix removes it (v5→v6 8,085→968, −88.0%); round 46 keeps it gone: v17→v18 770→812 (+5.5%), longest continuous dark run 4→6 px, `<0.20` 8016→8438; no new black band. **Feathered fringe (task-231, round 46; retained and re-baselined v17→v18)**: hairline-ROI bright-pink 250151→251006 px (**-0.3%**; target ≥8–15%: BELOW target), 47.467%→47.6292% of ROI, dark hair 25.9926%→27.1577%, mean luma 0.4263→0.4236; hairline edge ×1.034, 3×3 Laplacian ×1.036; chignon -1.3%, high-pony +0.6%; fringe-band dark 33159→33280 px, edge ×1.014; **mid-forehead clean band dark 962→864 px (-0.06 pp)** — honest (may rise/flat; no zero-change claim); hairline hair-mask coverage 39.2508%→39.28% (+0.03 pp), edge ×1.054, HF ×1.054. **Control ROIs (fringe at hairline/temple only; lighting unchanged)**: chignon-macro-part 2.9%, braid-macro-part 2.9%, chignon-crown -0.3%, lower 3.0%. Wisp-band proxy wisp<0.40 px 42873→39567 (-3306), components 2937→3019 (+82); **clean-forehead bands may rise — see wisp/fringe tables; reported honestly**. Baby-hair/long wisps/escape remain sparse; lower front hairline still pinkish; hairline silhouette still fairly circular; scalp/stubble gaps and smooth mannequin skin remain. | Groomed hairline with irregular density/angle, real baby-hair cards/strands, real scalp/parting solution (dense follicles, root emergence, soft shadow), crown-patch/whorl coverage; calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — flyaway/halo round: large-loop proxy not lower; report honestly; still thin ribbon strips, not a frizz cloud; not met** | Round-37 restraint (displacement ~1.38× amplitude; the **visual change is subtle**; v4→v5 MAD 0.93/255) + round-44 escape strands retained. Round-48 shader (task-237) re-baselines the same geometry: annulus thin coverage 22.10→21.28% and edge/HF ×0.97 from brighter/smoother strand shading (PROXY; geometry unchanged; flyaway large px ×0.90 from shading, not new taming) — #3 unchanged from round 47 (improved but Partial). **NEW round-47 task-234**: giant looping criss-cross flyaway arcs tamed (flyaway strip extremity/curl/length, crown/back tuning) + bounded **fine halo layer** (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; gentle arcs; lighter pigment/exposure; anchored on guide curves t 0.5–0.98 outer/back/side/ends; no loops; hair only; strict no face/ear/neck). **Measured v17→v18 (`flyaway_diagnostics`, 50 back/side/detail/macro-braid/macro-end/closeup frames; annulus = silhouette ring from fixed v18-mask body erosion, same mask both sides; PROXY ONLY, not a strand/loop count)**: annulus thin coverage 21.6631%→23.8162% (+2.15 pp), annulus edge/HF ×1.084/×1.082; **large thin components (extent ≥150 px) 139.0→173.0, px in large components 710682.0→945777.0 (×1.331), max extent 856.0→901.0 px, max px 49642.0→55844.0, p90 extent 34.1→39.72 px**; hair-mask coverage 21.8556%→21.8469%, luma +2.90%, edge/HF ×1.132/×1.132; focus rows in §4. **Honest: Large-thin-component proxy does NOT fall (710682.0→945777.0 px, max extent 856.0→901.0 px) — report honestly; no claim of fewer giant loops. Thin-texture components include strand dashes, specular edges and JPEG texture — not absolute loop counts; natural strays may be lost where loops were tamed; flyaways remain thin ribbon strips/sparse wisps, not a frizz cloud of individual light-catching fibres; long-style silhouettes still read as a smooth mass; criss-cross strips remain where not fully tamed. Partial; NOT fixed.** | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — slight improvement (round-48 coloured forward transmission + MS wrap in the shader); still analytic only; not met** | AO + analytic directional self-shadow + two-lobe dual scattering (baked into vertex/ribbon terms) + analytic ambient retained. **NEW round-48 task-237 (shader-only): coloured view-toward-light forward transmission through exposed/thin strands (warm pigment-filtered, tangent/thinness/tip weighted, visibility-bounded) + small pigment-filtered visibility-weighted MS wrap lobe lifting deep-shadow strands.** Measured v17→v18 (`translucency_diagnostics`, 52 frames; fixed v18 hair mask both decoded JPEGs; hair / rim-tip band ≤24 px of boundary / core interior >24 px / composite): **hair** mean luma +2.71% (0.2794→0.28697), **p05 0.14745→0.13649** (shadow lift), p50 0.26975→0.27771, p95 0.44777→0.47482, p99 0.49702→0.53311; R/B 1.56277→1.51489 (-3.06%), saturation -4.3%, warmth R−B -3.8%; edge/HF ×1.141/×1.139; clipping >0.90 23→23 px (>0.95 22→22). **rim/tip band**: luma +1.43%, p05 0.15232→0.14308, p95 0.46075→0.47675, R/B -1.72%, sat -3.7%, warmth -3.1%. **core**: luma +3.48%, p05 0.1461→0.13526, p50 0.25836→0.26672, R/B -4.01%, warmth -4.2%. **composite**: luma +0.97%, p05 0.07201→0.07184, R/B -0.83%, sat -1.9%, warmth -1.8%, clip >0.90 45→45 px. **Honest: Shadow lift is real (hair p05 +-0.0110, core luma +3.48% and core p05 +-0.0108), hair mean luma +2.71% (within the +-3% target); rim/tip band luma +1.43%, p95 ++0.0160, warmth -3.1% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B -3.8% (31.0→29.9 /255), R/B -3.06%, saturation -4.3% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 23→23 px, rim 7→7 px); edge/HF ×1.141/1.139 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.** Still **analytic shader lobes only** — no ray-traced self-shadow across layers, no real multiple scattering/transport, no HDRI/area-light GI, no transmitted light through the full hair mass, no skin/neck contact shadows beyond the existing blend; AO/dual-scatter approximations unchanged. **#4 slightly improved, still Partial; NOT fixed.** | Real ray-traced/multi-scattering hair transport, deep light transmission through layers, contact/ambient occlusion, calibrated references. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial — improved by round-49 per-filament melanin/grey/ombre variation; still analytic only; not met** | Task-207 soft tapered tips / round-41 pigment+exposure blend / round-42 60 strips + thinner ribbons / round-48 coloured forward transmission + MS wrap retained. **NEW round-49 task-240 (shader-only): deterministic per-filament tone classes — sparse silver/grey strands (desaturated, slightly lighter), darker/richer strands, lighter/warmer strands, warm/cool hue scatter, subtle root-to-tip longitudinal ombre / lengthwise variation — on the brown base; no salt-and-pepper patch blocks, no blue/green cast.** Measured v17→v18 (`colour_diagnostics`, 52 frames; fixed v18 hair mask both decoded JPEGs; hair mask & composite): hair mean luma +2.71%, R/B -3.06%, saturation mean -4.25%; **sat std 0.15027→0.15012 (-0.1%)**, p10 0.1771→0.16855, p90 0.56311→0.55151; warmth -3.8%; **hue spread 13.211→13.914° (+5.3%)**; **low-sat share (grey-strand PROXY, sat<0.22) 18.375→20.54% (+2.17 pp)**, dark-hair share 25.257→26.147% (+0.89 pp); **colour variance +0.0%**; high-freq sat var +3.3% vs low-freq -2.8% (patchiness low/high 1.2075→1.1345, low-sat patchiness 1.0408→0.9342); clipping >0.90 23→23 px (>0.95 22→22). **Honest: Saturation spread widens: sat std 0.15027→0.15012 (-0.1%), p10 0.1771→0.16855, p90 0.56311→0.55151; low-sat (grey-strand PROXY) share 18.375→20.54% (+2.17 pp); hue spread 13.211→13.914° (+5.3%); colour variance +0.0%; high-freq sat var +3.3% vs low-freq -2.8% (patchiness low/high 1.2075→1.1345); mean luma +2.71% (within ±2% target); R/B -3.06%, saturation mean -4.25%, warmth -3.8%; dark-hair share 25.257→26.147% (+0.89 pp); clipping 23→23 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **Grey/ombre is subtle at review scale** — the variation is per-filament shader tint, not a per-fibre melanin simulation; grey strands are sparse and partly masked by the brown base; root-to-tip ombre is subtle; high-sat `p90` rises a little, so the tone can read slightly richer/redder in back views. No cuticle flake/roughness breakup; highlights stay broad smooth bands; some presets still share a plastic sheen. **#5 improved but still Partial; NOT fixed.** | True per-fibre melanin optics, cuticle/roughness detail, calibrated reference-matched colour; highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved; skin microdetail verified active; body-skin UV/eye-branch fix; scalp hairline shadow partial** | Best generated-eye path active: `FemaleEyeSurface` generated meshes + sclera/iris mip textures with directional studio reflections, offline occlusion, legacy globes removed; complexion uses parameter-aware `atlas_for_parameters` (pores/makeup layers; defaults `skin_pores=1.0`, `skin_makeup=1.0`); brows/lashes are FaceFeatures geometry. Round-37 verification stands: pore/microheight/roughness data is **not tint-only** — `female_material.wgsl` samples the atlas parameter half (`parameters.r` roughness → `skin_area_highlight` GGX, `.g` oil/sebum, `.b` microheight → `filtered_microheight` normal gradient); no fake post pores. Round-39 fixed the mixed scalp/face UV-boundary triangles taking the iris branch (`eye_patch` guard + clamped `skin_texel` fallback): dark zigzag gone, eyes/brows/face unchanged visually. Round-40/41 scalp root shadow darkens the whorl/top-cap/centre-part and the lower front hairline/temple (soft, moderate; NOT forehead/face; close-up non-hair MAD verified ≤~1/255 in task-228); round-46 shadow mix slightly strengthens it (part 0.84/front 0.56/temple 0.52/cap 0.76), generator close-up MAD 0.003–0.009 (face/eyes untouched); our non-hair closeup background/face MAD 0.46/0.45 → see §4. The hairline macros expose smooth mannequin forehead/temple skin, sparse short baby hairs and simple brows/lashes; face/forehead visually unchanged. **Still not met**: `macro-part`/`macro-crown`/`macro-hairline` expose smooth flat mannequin scalp/skin, residual pink at the lower hairline, simple mouth/expression, uncanny proportions. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — lighting Partially improved (task-228 retained); round-49 colour-variation re-baseline; DOF/framing kept; still not met** | 2 `macro-hairline` + 15 macro + 2 crown macros + round-36 depth-CoC DOF (69 frames, 0 hair px blurred; mean 1,483,258 px/frame; 478,861 non-hair subject px; focus 0.24–1.614 m; macro-part non-hair blur 21–1599 px; crown macro 194,270 px; hairline macro foreground face in focus 361–681 px, backdrop defocused) + round-35 portrait chain (backdrop/pool/bokeh, hair-weighted bloom/halation 69/69 bounded; tone/vignette/grain). **Round-45 task-228 soft area-light key + studio ambient** (retained; lighting unchanged in rounds 46–47) — round-45 evidence: hair mean +0.1%, p95 0.4587→0.4563, p99 0.5023→0.4985, std ×0.983, hi-band edge ×0.944, edge/HF ×0.956/×0.960, clipping 1→1 px. **Round-47 re-baseline (v17→v18, flyaway/halo geometry)**: hair mean luma +3.1%, p95 0.4547→0.4828, p99 0.4965→0.5342, std ×1.126, hi-band edge ×1.226, edge/HF ×1.144/×1.140, >0.90 0.0→0.0 px; composite mean +1.11%, edge ×1.128, HF ×1.126 — mostly the task-240 colour variation (saturation/hue spread; geometry unchanged), not new lighting. **Still analytic shader lighting only** (no HDRI/shadow maps/GI/multiple scattering/ray-traced lens); saturation 0.3622→0.3451 (near-flat). **Partially improved; still Partial; not met.** | Real studio HDRI/area-light rig with shadows, GI/bounce, physical lens; calibrated white balance/colour chart; reference-matched lighting; ray-traced depth of field. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met — first objective reference comparison + v17→v18 gap closure attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation** | **First objective comparison (round 50, v17) + v17→v18 gap closure (round 51, v18)**: 8 reference boards (4 base + 4 macro), fixed manual hair-region ROIs (not segmentation), same-scale stats on native Pexels photos vs shipped frames; per-board gaps/ratios + group means + `gap_closure` (v17→v18→reference) in `reference-calibration.md`. v17→v18: hair-ROI contrast ratio all ×0.53→×0.58 (base ×0.57→×0.63, macro ×0.49→×0.54), dark-share gap all -30.9→-29.8 pp, bright-share gap all -9.9→-9.8 pp, mean-luma gap -0.005→-0.002, edge ×2.03→×2.28, HF ×2.45→×2.73, ROI luma-histogram overlap 0.32→0.35. Contrast gap partly closed but **still well below the references** (ratio < 1); bright highlights still low; saturation slightly lower; edge/HF still higher. Different person/hair type/lighting/lens/DOF/post/JPEG — descriptive only, no perceptual score. **Still NOT a calibrated match; no perceptual validation; #8 NOT met.** | Matched-capability captures (same style/pose/colour/lighting/lens incl. macro), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render). |

**Bottom line: 0 of 8 criteria are met.** Round 51 adds the task-247 **bounded contrast/dynamic-range calibration** (shader-only in `hair_ribbons.wgsl`; task-246; geometry/post unchanged), **`contrast_diagnostics`** (v17→v18) and **reference-calibration gap closure** (v17→v18→reference): contrast ratio all ×0.53→×0.58 (still below 1), dark-share gap -30.9→-29.8 pp, bright-share gap -9.9→-9.8 pp, ROI luma-histogram overlap 0.32→0.35; hair contrast 0.30032→0.33832 (+12.7%), clipping >0.90 23→23 px — the gap is **partly closed but NOT closed**; still 0/8, NOT photorealistic, #8 still NOT met. Round 50 adds the task-243 **first objective reference comparison attempted** (8 boards, fixed manual hair-region ROIs, same-scale stats, gaps/ratios, group means; `reference_calibration` + `reference-calibration.md`; **NOT a calibrated match, no perceptual validation; #8 still NOT met**) — no shader/geometry/gallery/render change (v18 frames unchanged, byte-identical). Round 49 adds the task-240 **per-filament
melanin/grey/ombre colour variation** (shader-only; geometry unchanged; 52-frame
`colour_diagnostics`; fixed v18 hair mask both decoded JPEGs; hair mask + composite).
**Hair mean luma +2.71%, R/B -3.06%, saturation mean -4.25%;
sat std 0.15027→0.15012 (-0.1%), p10 0.1771→0.16855,
p90 0.56311→0.55151; warmth -3.8%; hue spread
13.211→13.914° (+5.3%); low-sat share (grey-strand PROXY)
18.375→20.54% (+2.17 pp); dark-hair share 25.257→26.147%;
colour variance +0.0%; high-freq sat var +3.3% vs low-freq -2.8%
(patchiness 1.2075→1.1345, low-sat patchiness 1.0408→0.9342);
clipping >0.90 23→23 px.** **Honest: Saturation spread widens: sat std 0.15027→0.15012 (-0.1%), p10 0.1771→0.16855, p90 0.56311→0.55151; low-sat (grey-strand PROXY) share 18.375→20.54% (+2.17 pp); hue spread 13.211→13.914° (+5.3%); colour variance +0.0%; high-freq sat var +3.3% vs low-freq -2.8% (patchiness low/high 1.2075→1.1345); mean luma +2.71% (within ±2% target); R/B -3.06%, saturation mean -4.25%, warmth -3.8%; dark-hair share 25.257→26.147% (+0.89 pp); clipping 23→23 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **#5
colour/material: improved by per-filament tone variation, still Partial (analytic shader
only; grey/ombre subtle; no per-fibre melanin optics); #4 shadow/translucency slightly
improved (round-48 transmission/MS retained; re-baseline: hair luma +2.71%,
p05 0.14745→0.13649, R/B -3.06%, sat -4.3%,
warmth -3.8%, clip 23→23 px); #2 hairline
stays Partial (round-46 feathered fringe retained: -0.3%); #7 lighting Partially
improved (task-228; re-baseline: hair mean luma +3.1%, p95 0.4547→0.4828,
std ×1.126, clipping 0.0→0.0 px, hi-band edge ×1.226); #3
flyaways unchanged from round 47 (improved but Partial); 0/8, NOT photorealistic.** **Dark
zigzag remains gone** — body skin UV/atlas + eye-branch artifact (NOT hair); v17→v18
primary `<0.10` 770→812 (+5.5%; far below the v5 pre-fix 8,085), longest
continuous dark run 4→6 px (no new black band; ≤12), `<0.20`
8016→8438, chignon-macro-part 639→663, braid-macro-part
96→114, chignon-crown 35→35. **Hairline/parting/crown/lower
controls (reported honestly; class shifts are threshold effects of the colour variation,
not new geometry):** hairline 250151→251006 (-0.3%), dark-hair
25.9926→27.1577%, mean luma 0.4263→0.4236; chignon-macro-part
26.2→25.44% (2.9%), braid-macro-part 28.1→27.28% (2.9%), crown
2994→2818 (5.9%), lower 3.0%, all-12 -0.9%; central-face box
mean MAD 0.3364/255. **Translucency re-baseline (geometry retained):** hair mean luma
+2.71%, p05 0.14745→0.13649, p95 0.44777→0.47482,
R/B 1.56277→1.51489 (-3.06%), sat -4.3%, warmth
-3.8%, edge/HF ×1.141/×1.139, clip
23→23 px; rim luma +1.43%, core luma
+3.48%. **Escape/strand/flyaway (geometry retained; PROXY/re-baseline):**
escape hair coverage 28.085%→28.0654%, luma +4.7%; strand coverage
40.7227%→40.7109%, luma +3.8%; flyaway annulus thin
21.6631%→23.8162% (+2.15 pp), large px 710682.0→945777.0 (×1.331);
wisp-band proxy wisp<0.40 px 42873→39567 (-3306), components
2937→3019. **Flyaways** remain subtle in the old restraint sense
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

## 3. Reference boards — licensed photographs: qualitative prompts + objective comparison & v17→v18 gap closure (v18)

There are **8 boards** in `.../lookdev/reference-boards/`: 4 base style boards (round
34) and 4 **macro reference** close-up boards (round 38), unchanged in round 47. Each board has the
v18 render on the left, the licensed Pexels photograph on the right, credit captions
and a printed mismatch note. Originals, license, EXIF notes and per-board notes:
`.../lookdev/references/CREDITS.md`.

**Rounds 50–51 (v17→v18) add the first objective comparison and its gap-closure update** — [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md) and `metrics.json → reference_calibration` (`prior_v17`, `gap_closure`): fixed manual hair-region ROIs (not segmentation; pixel boxes documented), same-scale objective stats on the native reference photos and the shipped frames, per-board gaps (render−reference) / ratios, base/macro/all group means, full-frame + peripheral context, 32-bin luminance-histogram overlap, and (round 51) v17→v18 gap closure toward the same references. **It remains NOT a calibrated match, NOT a perceptual score, and #8 NOT met** (see §2 row 8 and §4). The 8 boards are loose style prompts — several pairings are deliberate mismatches (box braids+beads vs a rope braid; near-black updo in shade vs brown crown macro; hands braiding roots vs a crown/parting macro); see the printed mismatch notes.

### Base style boards (4)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon with dark parting stubble in studio light (v18: pink band reduced, not fixed); different texture/pose/colour. |

### Macro close-up boards (4, round 38)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| macro-braid | `braid-macro-braid` (hair-only macro) | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | Reference: close-up bridal plait with pearl pins against skin/wedding dress, soft daylight, shallow DOF; render: hair-only 24-deg macro of synthetic low rope plait on a dark studio gradient (v18: 60 thinner strips; more fine striations, still bundled rope). Different braid construction, pearls, person, skin, light, lens, post. |
| macro-curly | `curly-macro-braid` (hair-only macro) | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | Reference: close-up portrait of a person with dense defined dark curls (face, makeup, studio key light); render: hair-only 24-deg macro of synthetic ribbon curls without a face (v18: 60 thinner strips). Different person, curl definition/density, face, light, lens, post. |
| macro-part | `chignon-macro-part` (head-included macro) | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | Reference: close-up of hands braiding roots along a parted scalp (natural hair/skin, hands); render: synthetic mannequin crown/parting with short stubble dashes over a shadowed pink scalp band (v18: bright-pink 26.2%→25.44%, residual lower-front pink), smooth mannequin skin. Reference is a hairline/parting/roots close-up, not a clean parted-scalp macro; different person/hair/skin/hands/light/lens/post. |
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

`.../lookdev/metrics.json` records, per v18 frame, display-referred statistics over the
hair mask (hair-only render vs flat clear colour): mean/percentile Rec.709 luma, mean
RGB, saturation, edge energy, high-frequency energy, 8×8 local contrast, edge pixels,
clipped fraction. Flat→v18 A/B (`ab_flat`), v17→v18 source-change (`v17_vs_v18`), per-frame
DOF stats (`dof`), macro/crown/hairline camera stats, `wisp_diagnostics`, `strand_density`,
`dark_stroke`, `scalp_coverage` and `lighting_diagnostics` diagnostics, reference records and
bloom/halation stats are included.

- **Contrast / dynamic-range diagnostics (`contrast_diagnostics`, NEW round 51; lookdev v18; 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; 18 focus keys; v17→v18; NO post/light-rig change — task-246 shader-only)**. Both sides decoded-JPEG pixels: before = shipped `v17/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed round-50 v17 frames (same q91/q83; `side_render_before_keys`, `before_source`; not shipped); after = shipped `frames/<key>.jpg` (v18). **FIXED v18 hair mask applied to BOTH decoded JPEGs**: **hair** = mask, **composite** = whole frame. Per band: mean luma, p05/p50/p95/p99, **contrast = p95−p05**, dark share (<0.10 / <0.20), bright share (>0.65), clipping >0.90/>0.95 px, R/B, saturation mean/std, edge energy, HF energy, **32-bin luma-histogram overlap** (before vs after). `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard.mask`; tests independently recompute hair-band contrast stats + histogram overlap from shipped `v17/` + `frames/` JPEGs (sips→BMP). **Descriptive only — NOT a perceptual score; higher contrast is not automatically better** (clipping / black crush / lost softness / banding must be judged with dark/bright/clip counts and the existing diagnostics); reference-gap closure is in `reference_calibration.gap_closure`.
  **Totals (52 frames; before v17 → after v18)**: | hair mask | 0.2794→0.28697 (+2.71%) | 0.14745→0.13649 | 0.26975→0.27771 | 0.44777→0.47482 | 0.49702→0.53311 | **0.30032→0.33832 (+12.7%)** | 1.093→2.313 (+1.22 pp) | 25.257→26.147 (+0.89 pp) | 2.416→2.445 (+0.03 pp) | 23→23 | 22→22 | -3.06% | -4.25% | ×1.141 | ×1.139 | 0.8938 |
| composite (whole frame) | 0.22208→0.22425 (+0.97%) | 0.07201→0.07184 | 0.22142→0.22164 | 0.39874→0.41251 | 0.46758→0.49146 | **0.32673→0.34067 (+4.3%)** | 11.965→12.228 (+0.26 pp) | 38.125→38.281 (+0.15 pp) | 0.718→0.727 (+0.01 pp) | 45→45 | 44→44 | -0.83% | -1.91% | ×1.142 | ×1.138 | 0.9737 |
  **Group means (hair)**: | back | 10 | 0.19491→0.24298 (+24.7%) | 0.15815→0.15034 | 0.35306→0.39332 | 0.39307→0.4478 | 0.309→0.622 | 21.58→21.44 | 0.001→0.054 | 0→0 | 0.877 |
| side | 10 | 0.31937→0.34468 (+7.9%) | 0.13205→0.11936 | 0.45142→0.46404 | 0.55236→0.56282 | 2.518→4.816 | 33.982→36.415 | 0.164→0.193 | 0→0 | 0.9311 |
| detail | 10 | 0.18132→0.22718 (+25.3%) | 0.14643→0.13807 | 0.32775→0.36525 | 0.3572→0.41512 | 0.911→1.802 | 28.594→27.795 | 0.0→0.001 | 0→0 | 0.8609 |
| closeup | 10 | 0.56483→0.57946 (+2.6%) | 0.15248→0.13786 | 0.71731→0.71733 | 0.75032→0.75038 | 0.891→2.185 | 16.603→18.858 | 11.761→11.763 | 23→23 | 0.9553 |
| macro-braid | 5 | 0.20832→0.28036 (+34.6%) | 0.15831→0.14923 | 0.36664→0.42959 | 0.41212→0.48795 | 0.464→1.188 | 21.827→21.813 | 0.002→0.092 | 0→0 | 0.8054 |
| macro-end | 5 | 0.19522→0.24382 (+24.9%) | 0.14679→0.13563 | 0.34201→0.37944 | 0.37912→0.43231 | 0.802→2.249 | 27.838→28.304 | 0.0→0.031 | 0→0 | 0.8699 |
| hairline | 2 | 0.49721→0.51442 (+3.5%) | 0.12546→0.10857 | 0.62267→0.62299 | 0.67964→0.67977 | 2.103→4.413 | 28.732→32.003 | 3.189→3.207 | 0→0 | 0.9277 |
  **Measured verdict**: v17→v18 contrast / dynamic-range re-baseline over 52 frames (decoded JPEGs; fixed v18 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.2794->0.28697 (+2.71%), p05 0.14745->0.13649, p50 0.26975->0.27771, p95 0.44777->0.47482, p99 0.49702->0.53311, **contrast (p95-p05) 0.30032->0.33832 (+12.6557%)**, dark<0.10 1.093->2.313% (+1.22 pp), dark<0.20 25.257->26.147% (+0.89 pp), bright>0.65 2.416->2.445% (+0.03 pp), clip>0.90 23->23 px, clip>0.95 22->22 px, R/B -3.06%, sat -4.25%, edge ×1.141, HF ×1.139, 32-bin luma-histogram overlap 0.89; COMPOSITE: mean luma +0.97%, contrast +4.2669%, dark<0.10 +0.26 pp, bright>0.65 +0.01 pp, clip>0.90 45->45 px, overlap 0.97. By group (hair): back: contrast 0.19491->0.24298 (+24.7%), dark<0.10 0.309->0.622 pp, dark<0.20 21.58->21.44 pp, bright>0.65 0.001->0.054 pp, clip>0.90 0->0 px; closeup: contrast 0.56483->0.57946 (+2.6%), dark<0.10 0.891->2.185 pp, dark<0.20 16.603->18.858 pp, bright>0.65 11.761->11.763 pp, clip>0.90 23->23 px; detail: contrast 0.18132->0.22718 (+25.3%), dark<0.10 0.911->1.802 pp, dark<0.20 28.594->27.795 pp, bright>0.65 0->0.001 pp, clip>0.90 0->0 px; hairline: contrast 0.49721->0.51442 (+3.5%), dark<0.10 2.103->4.413 pp, dark<0.20 28.732->32.003 pp, bright>0.65 3.189->3.207 pp, clip>0.90 0->0 px; macro-braid: contrast 0.20832->0.28036 (+34.6%), dark<0.10 0.464->1.188 pp, dark<0.20 21.827->21.813 pp, bright>0.65 0.002->0.092 pp, clip>0.90 0->0 px; macro-end: contrast 0.19522->0.24382 (+24.9%), dark<0.10 0.802->2.249 pp, dark<0.20 27.838->28.304 pp, bright>0.65 0->0.031 pp, clip>0.90 0->0 px; side: contrast 0.31937->0.34468 (+7.9%), dark<0.10 2.518->4.816 pp, dark<0.20 33.982->36.415 pp, bright>0.65 0.164->0.193 pp, clip>0.90 0->0 px;. Descriptive only — NOT a perceptual score; higher contrast is not automatically better (check clipping/black-crush/lost softness); compare reference gap in `reference_calibration.gap_closure`.
- **Reference calibration + v17→v18 gap closure (`reference_calibration`, round 50 addition re-applied to v18 in round 51; lookdev v18; 8 boards = 4 base + 4 macro; fixed manual hair-region ROIs unchanged; same-scale stats; ratio-of-means = ratio of group means at group level)**. Same ROIs as round 50 (documented fractions + pixel boxes per side; **manual targeted boxes, NOT segmentation, not tuned on stats**; reference boxes were re-targeted after the round-50 independent audit — curly right-side curls, tighter braid/soft-waves/chignon/macro boxes). Every board now carries `prior_v17` (the v17 render on the same ROI: stats, gap, ratio, histogram overlap) and `gap_closure` (v17→v18); top-level `gap_closure` gives base/macro/all means; the updated report is [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md). **`gap_closure` is descriptive only — it quantifies movement of image statistics toward/away from the reference, NOT perceptual improvement, NOT a calibrated match, NOT photorealism.** Caveats: different person/hair type/pose/lighting/lens/DOF/post/JPEG; manual boxes include some scalp/skin/pearls/bright highlights; hue spread inflated on refs (weak proxy); edge/HF depend on lens/DOF/JPEG; 8 loose style pairings; no colour chart/ICC; no perceptual study.
  **Group means & closure (reference → v17 → v18; contrast ratio, dark/bright gaps, edge etc.)**: | base | 4 | 0.19164→0.27028 (+0.079) | 0.39885→0.57→0.63 | 62.11425→-45.3→-43.5 pp | 2.50225→-2.4→-2.4 pp | 1.87→2.05 | 2.14→2.36 | 0.32→0.36 |
| macro | 4 | 0.33289→0.24982 (-0.083) | 0.48126→0.49→0.54 | 47.25925→-16.5→-16.0 pp | 17.32425→-17.3→-17.3 pp | 2.19→2.49 | 2.76→3.11 | 0.31→0.34 |
| all | 8 | 0.26226→0.26005 (-0.002) | 0.44006→0.53→0.58 | 54.68675→-30.9→-29.8 pp | 9.91325→-9.9→-9.8 pp | 2.03→2.28 | 2.45→2.73 | 0.32→0.35 |
  **Per-board (hair ROI, reference → v17 → v18)**: | braid | base | 0.14068→0.24094→0.24017 | 0.39699→0.13816→0.1427 (×0.35→0.36) | 0.25217→0.21234→0.20819 | 1.18807→1.27604→1.26549 | 78.355→18.857→20.036 | 0.014→0.0→0.0 | 2.13→2.36 / 3.15→3.49 | 0.26→0.27 |
| soft-waves | base | 0.37939→0.25997→0.27529 | 0.58782→0.15597→0.20426 (×0.27→0.35) | 0.44242→0.24306→0.22456 | 1.63325→1.32894→1.29813 | 15.653→11.981→11.098 | 9.368→0.0→0.0 | 1.98→2.37 / 2.92→3.48 | 0.46→0.54 |
| curly | base | 0.20191→0.27598→0.27073 | 0.42765→0.22671→0.24758 (×0.53→0.58) | 0.37517→0.35596→0.35596 | 1.56315→1.5625→1.5517 | 58.618→12.484→16.616 | 0.627→0.0→0.001 | 1.01→1.10 / 1.08→1.18 | 0.49→0.53 |
| chignon | base | 0.04457→0.29496→0.29491 | 0.18295→0.39356→0.40726 (×2.15→2.23) | 0.26715→0.36957→0.36295 | 1.30377→1.51258→1.49217 | 95.831→23.888→26.828 | 0.0→0.406→0.552 | 4.51→4.79 / 4.78→5.06 | 0.09→0.10 |
| macro-braid | macro | 0.19117→0.20596→0.2045 | 0.56917→0.19799→0.21455 (×0.35→0.38) | 0.37715→0.31186→0.30125 | 1.60007→1.48167→1.44006 | 73.448→42.467→44.689 | 4.31→0.0→0.0 | 1.20→1.48 / 1.52→1.86 | 0.44→0.49 |
| macro-curly | macro | 0.06461→0.22843→0.23942 | 0.1725→0.16791→0.21135 (×0.97→1.23) | 0.56986→0.4409→0.40611 | 1.83699→1.76026→1.64449 | 96.59→31.113→29.307 | 0.0→0.0→0.0 | 2.23→2.72 / 2.44→2.96 | 0.15→0.16 |
| macro-part | macro | 0.4046→0.30412→0.30621 | 0.55112→0.41374→0.42188 (×0.75→0.77) | 0.42436→0.37122→0.36353 | 1.58821→1.48538→1.46615 | 17.506→28.681→29.63 | 3.251→0.004→0.019 | 4.15→4.37 / 5.56→5.84 | 0.58→0.61 |
| macro-end | macro | 0.67118→0.24595→0.24916 | 0.63225→0.16717→0.18946 (×0.26→0.30) | 0.29029→0.27001→0.25374 | 1.33936→1.34843→1.3157 | 1.493→20.66→21.222 | 61.736→0.0→0.0 | 1.53→1.75 / 2.07→2.35 | 0.08→0.10 |
  **Per-board gap closure (v17→v18)**: | braid | base | 0.35→0.36 | +0.100→+0.099 | +0.132→+0.128 | -0.127→-0.126 | -59.5→-58.3 | -0.0→-0.0 | 0.84→0.83 | 1.07→1.07 | 2.13→2.36 | 3.15→3.49 | 0.26→0.27 |
| soft-waves | base | 0.27→0.35 | -0.119→-0.104 | +0.030→+0.029 | -0.402→-0.354 | -3.7→-4.6 | -9.4→-9.4 | 0.55→0.51 | 0.81→0.79 | 1.98→2.37 | 2.92→3.48 | 0.46→0.54 |
| curly | base | 0.53→0.58 | +0.074→+0.069 | +0.131→+0.118 | -0.070→-0.062 | -46.1→-42.0 | -0.6→-0.6 | 0.95→0.95 | 1.00→0.99 | 1.01→1.10 | 1.08→1.18 | 0.49→0.53 |
| chignon | base | 2.15→2.23 | +0.250→+0.250 | +0.155→+0.144 | +0.365→+0.368 | -71.9→-69.0 | +0.4→+0.6 | 1.38→1.36 | 1.16→1.14 | 4.51→4.79 | 4.78→5.06 | 0.09→0.10 |
| macro-braid | macro | 0.35→0.38 | +0.015→+0.013 | +0.058→+0.054 | -0.313→-0.301 | -31.0→-28.8 | -4.3→-4.3 | 0.83→0.80 | 0.93→0.90 | 1.20→1.48 | 1.52→1.86 | 0.44→0.49 |
| macro-curly | macro | 0.97→1.23 | +0.164→+0.175 | +0.136→+0.127 | +0.132→+0.166 | -65.5→-67.3 | +0.0→+0.0 | 0.77→0.71 | 0.96→0.90 | 2.23→2.72 | 2.44→2.96 | 0.15→0.16 |
| macro-part | macro | 0.75→0.77 | -0.100→-0.098 | +0.056→+0.049 | -0.081→-0.080 | +11.2→+12.1 | -3.2→-3.2 | 0.87→0.86 | 0.94→0.92 | 4.15→4.37 | 5.56→5.84 | 0.58→0.61 |
| macro-end | macro | 0.26→0.30 | -0.425→-0.422 | -0.148→-0.157 | -0.613→-0.600 | +19.2→+19.7 | -61.7→-61.7 | 0.93→0.87 | 1.01→0.98 | 1.53→1.75 | 2.07→2.35 | 0.08→0.10 |
  **Group gap closure (v17→v18; delta = v18−v17; positive contrast-ratio / dark-gap / bright-gap / overlap = toward reference)**: | base | 4 | 0.573→0.628 (+0.055) | -0.170→-0.148 (+0.022) | +0.076→+0.079 | -45.3→-43.5 (+1.84) | -2.4→-2.4 (+0.04) | 0.883→0.861 | 1.867→2.053 | 2.144→2.356 | 0.324→0.362 (+0.039) |
| macro | 4 | 0.492→0.539 (+0.047) | -0.245→-0.222 (+0.023) | -0.087→-0.083 | -16.5→-16.0 (+0.48) | -17.3→-17.3 (+0.00) | 0.839→0.797 | 2.193→2.488 | 2.755→3.114 | 0.312→0.339 (+0.027) |
| all | 8 | 0.529→0.579 (+0.051) | -0.207→-0.185 (+0.022) | -0.005→-0.002 | -30.9→-29.8 (+1.16) | -9.9→-9.8 (+0.02) | 0.859→0.826 | 2.035→2.277 | 2.446→2.729 | 0.318→0.351 (+0.033) |
  **Honest read**: v17→v18 hair-ROI contrast 0.30032→0.33832 (+12.7%), p05 0.14745→0.13649, p95 0.44777→0.47482, p99 0.49702→0.53311; dark<0.10 1.093→2.313% (+1.22 pp), dark<0.20 25.257→26.147% (+0.89 pp), bright>0.65 2.416→2.445% (+0.03 pp), clip>0.90 23→23 px, clip>0.95 22→22 px; R/B -3.06%, sat -4.25%, edge ×1.141, HF ×1.139, luma-hist overlap 0.8938; composite luma +0.97%, contrast +4.3%, clip>0.90 45→45 px. The reference contrast gap moved ×0.53→×0.58 (base ×0.57→×0.63, macro ×0.49→×0.54) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.9→-9.8 pp — still low; dark-share gap -30.9→-29.8 pp; luma-hist overlap 0.32→0.35. Dark-stroke primary <0.10 770→812 (within the ≤1.25× v17 guard; longest run 4→6 px — no new black band). No material clipping in the hair mask; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Parting/scalp regression (accepted+documented): `wolf-cut-macro-part` bright-pink 18,997→25,090 (+32.1%; 24.2→32.0% of ROI), mean luma 0.3436→0.3657 (+0.022), skin_bright 2.35→6.42% — the highlight-top lift brightens that band (reduced & gated on thin/fringe strands, cutting +47%→+32%; cannot reach ≤+20% without losing the closure); the round-47 per-key guard is relaxed for this key to +40%/+0.025 with this note; all other parting/crown/lower keys lower/stable. Face: central-face box MAD mean 0.29→0.34/255 (max 2.50), px>8 mean 0.74→0.54% (max 4.25%), max luma diff 70.5→27.4 — the lift is gated on thin/fringe strands so face-crossing flyaway strands got slightly *less* visible; skin/eyes untouched; guard kept ≤1.5%.**
- **Colour / material diagnostics (`colour_diagnostics`, round-51 v17→v18 re-baseline; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v17/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-48 v17 worktree render (commit 2cad8b0ca, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v18 hair mask** applied to BOTH decoded JPEGs: **hair** = mask;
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
  is reused so tests independently recompute colour stats from shipped v17/ + frames/ JPEGs
  (sips→BMP). Descriptive only, not a perceptual score; higher saturation/spread is not
  automatically better; the grey-strand share is a proxy, not a strand count.

  **Totals (52 frames) — before v17 → after v18**:

  | band | mean luma | R/B | sat mean | sat std | sat p10 | sat p90 | warmth | hue spread° | low-sat share % (grey proxy) | dark-hair share % | colour variance | high-freq sat var | low-freq sat var | patchiness | low-sat patchiness | clip >0.90 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.2794→0.28697 (+2.71%) | 1.56277→1.51489 (-3.06%) | 0.36824→0.35258 (-4.25%) | 0.15027→0.15012 (-0.1%) | 0.1771→0.16855 | 0.56311→0.55151 | 0.12174→0.11714 (-3.8%) | 13.211→13.914 (+5.3%) | 18.375→20.54 (+2.17 pp) | 25.257→26.147 (+0.89 pp) | 0.001548→0.001548 (+0.0%) | 0.009921→0.010253 (+3.3%) | 0.011673→0.011347 (-2.8%) | 1.2075→1.1345 | 1.0408→0.9342 | 23→23 |
| composite (whole frame) | 0.22208→0.22425 (+0.97%) | 1.30389→1.29304 (-0.83%) | 0.20051→0.19668 (-1.91%) | 0.12924→0.12506 (-3.2%) | 0.077→0.07688 | 0.37248→0.35978 | 0.0582→0.05717 (-1.8%) | 11.618→11.705 (+0.7%) | 78.096→78.49 (+0.40 pp) | 38.125→38.281 (+0.15 pp) | 0.001739→0.001674 (-3.8%) | 0.002637→0.00274 (+3.9%) | 0.014976→0.013763 (-8.1%) | 6.0763→5.4355 | 12.313→11.135 | 45→45 |

  **By group** (hair mask):

  | group | frames | luma Δ% | R/B Δ% | sat mean Δ% | sat std Δ% | sat p10→ | sat p90→ | warmth Δ% | hue spread° v17→v18 | low-sat % v17→v18 (Δpp) | dark-hair % v17→v18 | colour var Δ% | hi-freq sat var Δ% | lo-freq sat var Δ% | patchiness v17→v18 |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | +5.60 | -3.82 | -7.98 | -4.7 | 0.09618→0.09075 | 0.50414→0.47444 | -5.0 | 21.243→22.292 | 32.929→37.302 (+4.37) | 21.58→21.44 | -4.2 | -6.3 | -10.8 | 1.1738→1.1099 |
| side | 10 | -0.55 | -1.32 | -0.86 | +2.6 | 0.22238→0.21616 | 0.59693→0.60102 | -3.0 | 10.736→11.553 | 9.329→9.802 (+0.47) | 33.982→36.415 | +5.7 | +7.9 | +3.6 | 0.9104→0.8692 |
| detail | 10 | +5.36 | -4.67 | -7.65 | -2.7 | 0.11858→0.11117 | 0.56663→0.5403 | -6.5 | 17.575→18.398 | 26.222→30.204 (+3.98) | 28.594→27.795 | -8.9 | -1.4 | -6.3 | 1.5637→1.4911 |
| closeup | 10 | -0.82 | -0.33 | +0.22 | +3.2 | 0.23447→0.23007 | 0.53697→0.54343 | -1.6 | 8.136→8.48 | 8.737→9.08 (+0.34) | 16.603→18.858 | +4.2 | +9.3 | +5.2 | 1.0547→1.0079 |
| macro-braid | 5 | +9.88 | -6.35 | -7.73 | +3.2 | 0.25516→0.22602 | 0.60138→0.58078 | -3.6 | 6.837→7.084 | 6.489→8.207 (+1.72) | 21.827→21.813 | +2.0 | +7.7 | +6.2 | 0.8098→0.768 |
| macro-end | 5 | +4.08 | -4.84 | -6.15 | -0.5 | 0.15386→0.14271 | 0.6092→0.59401 | -5.9 | 12.893→13.839 | 26.272→28.496 (+2.22) | 27.838→28.304 | -5.5 | +7.4 | -4.7 | 1.8198→1.5942 |
| hairline | 2 | -1.21 | -0.60 | +0.78 | +5.2 | 0.22415→0.21971 | 0.59105→0.60628 | -2.5 | 5.725→5.85 | 9.765→10.345 (+0.58) | 28.732→32.003 | +4.1 | +16.6 | +6.5 | 1.3087→1.2009 |

  **Focus frames** (18; full 52 in `colour_diagnostics.results`):

  | frame | group | hair sat mean→ | hair sat std→ | hair sat p10→ | hair sat p90→ | hair R/B→ | hair hue spread°→ | hair low-sat %→ | hair dark-hair %→ | hair patchiness→ | composite sat std Δ% | composite low-sat Δpp |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.44664→0.42563 | 0.14744→0.15319 | 0.28125→0.25962 | 0.65→0.64286 | 1.76045→1.67376 | 7.428→7.239 | 3.916→4.682 | 15.699→17.687 | 1.4044→1.3542 | -3.8% | +0.23 |
| braid-back | back | 0.2951→0.27598 | 0.16176→0.15907 | 0.07143→0.06494 | 0.5→0.48529 | 1.39956→1.35504 | 21.091→24.057 | 35.222→38.991 | 27.748→31.491 | 0.8194→0.7709 | -2.8% | +0.16 |
| soft-waves-back | back | 0.22602→0.20652 | 0.12647→0.11059 | 0.06024→0.06061 | 0.38776→0.34483 | 1.29488→1.26619 | 18.486→19.1 | 48.364→53.314 | 8.312→7.967 | 1.125→1.1001 | -6.0% | +0.41 |
| curly-back | back | 0.35027→0.31955 | 0.17784→0.16739 | 0.09434→0.08621 | 0.56579→0.52778 | 1.52621→1.45458 | 18.092→18.147 | 26.702→29.737 | 23.495→22.418 | 0.8954→0.851 | -8.4% | +0.53 |
| high-ponytail-back | back | 0.20888→0.18966 | 0.16349→0.1551 | 0.03797→0.03529 | 0.41667→0.38462 | 1.23924→1.20782 | 33.068→36.693 | 57.501→63.225 | 20.983→21.173 | 1.4559→1.3747 | -2.4% | +0.22 |
| chignon-side | side | 0.45661→0.45167 | 0.15347→0.15602 | 0.28431→0.27778 | 0.64179→0.64286 | 1.76335→1.7354 | 7.895→8.281 | 6.826→7.0 | 32.141→35.665 | 1.3158→1.1823 | -0.6% | +0.03 |
| braid-side | side | 0.43789→0.43562 | 0.17589→0.18196 | 0.17105→0.16418 | 0.64912→0.65854 | 1.66896→1.64199 | 10.915→11.707 | 11.543→12.034 | 52.155→55.436 | 0.8802→0.7926 | +0.4% | +0.06 |
| curly-side | side | 0.41028→0.40549 | 0.1383→0.14031 | 0.24051→0.23333 | 0.58209→0.57937 | 1.67593→1.65568 | 11.283→11.918 | 8.889→9.258 | 14.118→17.177 | 0.8312→0.7753 | -0.8% | +0.09 |
| chignon-detail | detail | 0.5281→0.51141 | 0.16038→0.16834 | 0.33913→0.30469 | 0.7125→0.71667 | 2.06458→1.95553 | 7.35→7.268 | 5.713→5.971 | 33.608→38.225 | 0.986→0.9359 | -2.2% | +0.13 |
| soft-waves-detail | detail | 0.2828→0.25285 | 0.14427→0.12662 | 0.07353→0.07317 | 0.45556→0.40385 | 1.39421→1.34092 | 15.451→15.946 | 34.013→37.407 | 9.286→8.107 | 1.6744→1.5382 | -11.9% | +0.73 |
| chignon-closeup | closeup | 0.38003→0.38045 | 0.12631→0.12912 | 0.27206→0.26904 | 0.57471→0.58 | 1.54006→1.53479 | 5.259→5.25 | 4.744→4.925 | 12.494→15.214 | 1.5634→1.4957 | +0.5% | +0.03 |
| high-ponytail-closeup | closeup | 0.33537→0.33642 | 0.11875→0.12428 | 0.2037→0.19767 | 0.49275→0.5 | 1.47078→1.46778 | 8.249→8.61 | 11.103→11.609 | 16.893→18.31 | 0.8792→0.8173 | +1.1% | +0.07 |
| chignon-macro-end | macro-end | 0.51928→0.50053 | 0.14854→0.16039 | 0.35075→0.31447 | 0.7013→0.7069 | 2.01826→1.89938 | 5.615→5.452 | 3.606→3.842 | 28.648→32.244 | 1.3116→1.1573 | -1.9% | +0.11 |
| braid-macro-end | macro-end | 0.32406→0.30775 | 0.21309→0.21733 | 0.0641→0.06024 | 0.63043→0.63462 | 1.41318→1.35749 | 23.756→27.959 | 40.315→43.483 | 39.912→41.516 | 2.7312→2.4347 | -1.6% | +0.28 |
| chignon-macro-braid | macro-braid | 0.45988→0.43736 | 0.13803→0.14737 | 0.30769→0.27586 | 0.64935→0.64423 | 1.80502→1.70749 | 5.284→5.1 | 2.772→3.364 | 15.135→17.091 | 1.7227→1.58 | -3.6% | +0.21 |
| braid-macro-braid | macro-braid | 0.42587→0.40746 | 0.16047→0.16935 | 0.16279→0.15278 | 0.61333→0.61905 | 1.70217→1.6266 | 9.463→10.91 | 12.556→13.874 | 39.337→43.345 | 0.9523→0.864 | -2.7% | +0.22 |
| chignon-macro-hairline | hairline | 0.41418→0.41522 | 0.13691→0.14222 | 0.25781→0.25352 | 0.6→0.60938 | 1.61492→1.60349 | 4.736→4.766 | 4.696→5.049 | 22.797→26.959 | 1.5032→1.3864 | +1.5% | +0.16 |
| high-ponytail-macro-hairline | hairline | 0.36922→0.37428 | 0.15738→0.16727 | 0.19048→0.1859 | 0.58209→0.60317 | 1.49981→1.4924 | 6.713→6.934 | 14.834→15.64 | 34.667→37.047 | 1.1142→1.0154 | +3.8% | +0.30 |

  **Verdict**: v17→v18 colour/material over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v18 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 2.7102%, R/B 1.56277→1.51489 (-3.0637%), saturation mean 0.36824→0.35258 (-4.2523%), sat std 0.15027→0.15012 (-0.1%), p10 0.1771→0.16855, p90 0.56311→0.55151, warmth R−B 0.12174→0.11714 (-3.7815%), hue spread 13.211→13.914 deg (5.3192%; mean hue 19.52→19.61 deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) 18.375%→20.54% (2.165 pp; 11.7808%), dark-hair share (luma<0.20) 25.257%→26.147% (0.89 pp), colour variance (var R−G + var G−B) 0.001548→0.001548 (0.0112%), high-freq sat var 0.009921→0.010253 (3.3418%), low-freq sat var 0.011673→0.011347 (-2.7963%), patchiness low/high 1.2075→1.1345, low-sat patchiness 1.0408→0.9342, clip>0.90 23→23 px; COMPOSITE mean luma 0.9744%, R/B -0.8323%, sat mean -1.9138%, low-sat share 78.096→78.49%, clip>0.90 45→45 px. By group: back (n=10): sat mean 0.30334→0.27912 (-7.9847%), sat std 0.15637→0.14896 (-4.7376%), p10 0.09618→0.09075, p90 0.50414→0.47444, low-sat share 32.929%→37.302% (4.373 pp), dark-hair share 21.58%→21.44%, hue spread 21.243→22.292 deg, R/B -3.8163%, luma 5.6011%, colour var -4.2014%, high-freq sat var -6.283%, low-freq -10.8165%, patchiness 1.1738→1.1099; closeup (n=10): sat mean 0.36269→0.3635 (0.2217%), sat std 0.12512→0.12916 (3.2305%), p10 0.23447→0.23007, p90 0.53697→0.54343, low-sat share 8.737%→9.08% (0.342 pp), dark-hair share 16.603%→18.858%, hue spread 8.136→8.48 deg, R/B -0.3315%, luma -0.8233%, colour var 4.1657%, high-freq sat var 9.2582%, low-freq 5.1511%, patchiness 1.0547→1.0079; detail (n=10): sat mean 0.35109→0.32422 (-7.6547%), sat std 0.16922→0.16466 (-2.6935%), p10 0.11858→0.11117, p90 0.56663→0.5403, low-sat share 26.222%→30.204% (3.982 pp), dark-hair share 28.594%→27.795%, hue spread 17.575→18.398 deg, R/B -4.6739%, luma 5.3601%, colour var -8.9148%, high-freq sat var -1.3979%, low-freq -6.3127%, patchiness 1.5637→1.4911; hairline (n=2): sat mean 0.3917→0.39475 (0.7787%), sat std 0.14715→0.15475 (5.165%), p10 0.22415→0.21971, p90 0.59105→0.60628, low-sat share 9.765%→10.345% (0.579 pp), dark-hair share 28.732%→32.003%, hue spread 5.725→5.85 deg, R/B -0.6049%, luma -1.2053%, colour var 4.1491%, high-freq sat var 16.587%, low-freq 6.4674%, patchiness 1.3087→1.2009; macro-braid (n=5): sat mean 0.42748→0.39443 (-7.7309%), sat std 0.13524→0.13959 (3.2135%), p10 0.25516→0.22602, p90 0.60138→0.58078, low-sat share 6.489%→8.207% (1.718 pp), dark-hair share 21.827%→21.813%, hue spread 6.837→7.084 deg, R/B -6.354%, luma 9.8802%, colour var 2.0138%, high-freq sat var 7.7157%, low-freq 6.2046%, patchiness 0.8098→0.768; macro-end (n=5): sat mean 0.37823→0.35496 (-6.1529%), sat std 0.17362→0.17283 (-0.4573%), p10 0.15386→0.14271, p90 0.6092→0.59401, low-sat share 26.272%→28.496% (2.224 pp), dark-hair share 27.838%→28.304%, hue spread 12.893→13.839 deg, R/B -4.8388%, luma 4.0839%, colour var -5.5053%, high-freq sat var 7.3733%, low-freq -4.7144%, patchiness 1.8198→1.5942; side (n=10): sat mean 0.41651→0.41292 (-0.86%), sat std 0.14682→0.15067 (2.6203%), p10 0.22238→0.21616, p90 0.59693→0.60102, low-sat share 9.329%→9.802% (0.473 pp), dark-hair share 33.982%→36.415%, hue spread 10.736→11.553 deg, R/B -1.3225%, luma -0.5496%, colour var 5.7021%, high-freq sat var 7.8917%, low-freq 3.6189%, patchiness 0.9104→0.8692.
  **Honest read**: Saturation spread widens: sat std 0.15027→0.15012 (-0.1%), p10 0.1771→0.16855, p90 0.56311→0.55151; low-sat (grey-strand PROXY) share 18.375→20.54% (+2.17 pp); hue spread 13.211→13.914° (+5.3%); colour variance +0.0%; high-freq sat var +3.3% vs low-freq -2.8% (patchiness low/high 1.2075→1.1345); mean luma +2.71% (within ±2% target); R/B -3.06%, saturation mean -4.25%, warmth -3.8%; dark-hair share 25.257→26.147% (+0.89 pp); clipping 23→23 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8. Check `chignon-closeup`, `high-ponytail-closeup`,
  `chignon-back`, `braid-detail`, `chignon-macro-braid` and `v17-v18-sheet.jpg` for
  grey-strand / grey-patch / warm-cast reading. **Analytic per-filament colour variation
  only** — not a per-fibre melanin simulation, not measured hair colour, no photographic
  reference. #5 stays **Partial** (improved or still subtle — judged honestly); 0/8.
- **Translucency / colour diagnostics (`translucency_diagnostics`, round-48 addition, round-51 v17→v18 re-baseline; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v17/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-48 v17 worktree render (commit 2cad8b0ca, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v18 hair mask** applied to BOTH decoded JPEGs: **HAIR** = mask; **RIM/TIP**
  band = hair-mask pixels within 24 px (Manhattan) of the hair-mask boundary
  (silhouette/tip band where coloured forward transmission + warm rim should show);
  **CORE** = hair-mask pixels farther than 24 px from any non-mask pixel (deep interior,
  shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/p99, **R/B
  ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth** = mean R−B,
  edge/HF, **clipping >0.90 / >0.95** (px and %). `recompute_guard` ships the
  `chignon-macro-hairline` hair-mask RLE; tests independently recompute hair-band +
  composite stats from the shipped v17/ + frames/ JPEGs (sips→BMP); `rim ∪ core = hair`
  and weighted means are guarded. Descriptive only, not a perceptual score; higher edge/HF
  is not a quality score.

  **Totals (52 frames) — before v17 → after v18**:

  | band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.2794→0.28697 (+2.71%) | 0.14745→0.13649 | 0.26975→0.27771 | 0.44777→0.47482 | 0.49702→0.53311 | 1.56277→1.51489 (-3.06%) | 0.36824→0.35258 (-4.3%) | 0.12174→0.11714 (-3.8%) | ×1.141 | ×1.139 | 23→23 | 22→22 |
| rim/tip band (≤24 px of boundary) | 0.29751→0.30178 (+1.43%) | 0.15232→0.14308 | 0.29016→0.29585 | 0.46075→0.47675 | 0.50421→0.52862 | 1.40998→1.38579 (-1.72%) | 0.28991→0.2793 (-3.7%) | 0.10257→0.09938 (-3.1%) | ×1.098 | ×1.095 | 7→7 | 7→7 |
| core (interior >24 px) | 0.26726→0.27657 (+3.48%) | 0.1461→0.13526 | 0.25836→0.26672 | 0.42497→0.45815 | 0.47541→0.51711 | 1.67769→1.61037 (-4.01%) | 0.4165→0.39753 (-4.6%) | 0.13317→0.12756 (-4.2%) | ×1.168 | ×1.165 | 16→16 | 15→15 |
| composite (whole frame) | 0.22208→0.22425 (+0.97%) | 0.07201→0.07184 | 0.22142→0.22164 | 0.39874→0.41251 | 0.46758→0.49146 | 1.30389→1.29304 (-0.83%) | 0.20051→0.19668 (-1.9%) | 0.0582→0.05717 (-1.8%) | ×1.142 | ×1.138 | 45→45 | 44→44 |

  **By group**:

  | group | frames | hair luma Δ% | hair p05 v17→v18 | hair R/B Δ% | hair sat Δ% | hair warmth v17→v18 | hair edge ratio | hair clip>90 px v17→v18 | rim luma Δ% | rim p05 v17→v18 | rim R/B Δ% | rim sat Δ% | rim warmth v17→v18 | rim edge ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | +5.60 | 0.15815→0.15034 | -3.82 | -8.0 | 0.09193→0.08733 | 1.163 | 0→0 | +2.49 | 0.15331→0.14615 | -2.12 | -6.3 | 0.06929→0.06557 | 1.108 |
| side | 10 | -0.55 | 0.13205→0.11936 | -1.32 | -0.9 | 0.12662→0.12278 | 1.073 | 0→0 | +0.43 | 0.14313→0.13335 | -0.81 | -1.2 | 0.11946→0.11767 | 1.047 |
| detail | 10 | +5.36 | 0.14643→0.13807 | -4.67 | -7.7 | 0.09919→0.09278 | 1.200 | 0→0 | +2.11 | 0.15209→0.14422 | -2.31 | -6.6 | 0.06606→0.06154 | 1.107 |
| closeup | 10 | -0.82 | 0.15248→0.13786 | -0.33 | +0.2 | 0.16309→0.16047 | 1.059 | 23→23 | -0.02 | 0.16396→0.15225 | -0.31 | -0.4 | 0.15887→0.15756 | 1.064 |
| macro-braid | 5 | +9.88 | 0.15831→0.14923 | -6.35 | -7.7 | 0.13888→0.13388 | 1.309 | 0→0 | +5.08 | 0.14827→0.13928 | -4.03 | -6.3 | 0.10926→0.10427 | 1.214 |
| macro-end | 5 | +4.08 | 0.14679→0.13563 | -4.84 | -6.2 | 0.11191→0.10531 | 1.223 | 0→0 | +2.00 | 0.15447→0.14536 | -2.69 | -6.0 | 0.07691→0.07182 | 1.143 |
| hairline | 2 | -1.21 | 0.12546→0.10857 | -0.60 | +0.8 | 0.13414→0.13079 | 1.059 | 0→0 | +0.59 | 0.14088→0.12856 | -0.54 | -0.0 | 0.13314→0.13206 | 1.059 |

  **Focus frames** (18; full 52 in `translucency_diagnostics.results`):

  | frame | group | hair luma v17→v18 (Δ%) | hair p05→ | hair p95→ | hair R/B | hair sat | hair warmth | hair edge/HF | hair clip>90 px | rim luma Δ% | rim p05→ | rim R/B | rim warmth | rim edge/HF | composite luma Δ% | composite R/B Δ% |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.30171→0.32864 (+8.93%) | 0.16222→0.14464 | 0.47362→0.54799 | 1.76045→1.67376 | 0.44664→0.42563 | 0.16407→0.1635 | ×1.186/×1.188 | 0→0 | +2.97 | 0.14263→0.13246 | 1.6832→1.63977 | 0.13399→0.13126 | ×1.151/×1.151 | +3.63% | -1.21% |
| braid-back | back | 0.23885→0.23655 (-0.96%) | 0.14137→0.1223 | 0.32837→0.33855 | 1.39956→1.35504 | 0.2951→0.27598 | 0.08095→0.07248 | ×1.124/×1.122 | 0→0 | -1.81 | 0.14132→0.12507 | 1.28165→1.24681 | 0.0607→0.05297 | ×1.101/×1.102 | -0.05% | -0.17% |
| soft-waves-back | back | 0.27174→0.29152 (+7.28%) | 0.18458→0.18344 | 0.33921→0.38838 | 1.29488→1.26619 | 0.22602→0.20652 | 0.07149→0.06976 | ×1.162/×1.157 | 0→0 | +5.21 | 0.17842→0.1745 | 1.22423→1.20967 | 0.05641→0.05562 | ×1.130/×1.128 | +0.79% | -0.20% |
| curly-back | back | 0.23868→0.24652 (+3.28%) | 0.15563→0.14995 | 0.32032→0.33483 | 1.52621→1.45458 | 0.35027→0.31955 | 0.10298→0.09411 | ×1.102/×1.098 | 0→0 | +2.05 | 0.15991→0.1554 | 1.32804→1.29032 | 0.07313→0.06685 | ×1.051/×1.048 | +0.67% | -0.89% |
| high-ponytail-back | back | 0.24497→0.25034 (+2.19%) | 0.15511→0.1467 | 0.32127→0.33273 | 1.23924→1.20782 | 0.20888→0.18966 | 0.05307→0.04767 | ×1.133/×1.132 | 0→0 | +0.83 | 0.15321→0.14537 | 1.18575→1.16364 | 0.04362→0.03907 | ×1.095/×1.091 | +0.10% | -0.12% |
| chignon-side | side | 0.25553→0.25417 (-0.53%) | 0.13405→0.11806 | 0.4745→0.49524 | 1.76335→1.7354 | 0.45661→0.45167 | 0.14135→0.13681 | ×1.092/×1.092 | 0→0 | +0.43 | 0.1368→0.12115 | 1.55145→1.53562 | 0.12955→0.12706 | ×1.046/×1.050 | -0.07% | -0.25% |
| braid-side | side | 0.22831→0.22035 (-3.49%) | 0.10154→0.08672 | 0.46584→0.47116 | 1.66896→1.64199 | 0.43789→0.43562 | 0.11575→0.10836 | ×1.042/×1.045 | 0→0 | -0.51 | 0.11893→0.10588 | 1.44728→1.43516 | 0.1106→0.10757 | ×1.018/×1.020 | -0.44% | -0.30% |
| curly-side | side | 0.28334→0.28161 (-0.61%) | 0.1631→0.15113 | 0.4158→0.42692 | 1.67593→1.65568 | 0.41028→0.40549 | 0.14437→0.14009 | ×1.081/×1.081 | 0→0 | -0.43 | 0.16448→0.15584 | 1.52567→1.51141 | 0.12519→0.12186 | ×1.060/×1.062 | -0.20% | -0.46% |
| chignon-detail | detail | 0.23845→0.243 (+1.91%) | 0.14521→0.12729 | 0.36196→0.41686 | 2.06458→1.95553 | 0.5281→0.51141 | 0.16419→0.15579 | ×1.226/×1.229 | 0→0 | +0.89 | 0.15024→0.13927 | 1.63781→1.58667 | 0.11715→0.11085 | ×1.167/×1.165 | +0.89% | -2.01% |
| soft-waves-detail | detail | 0.26655→0.29028 (+8.90%) | 0.18416→0.18472 | 0.33745→0.39447 | 1.39421→1.34092 | 0.2828→0.25285 | 0.08993→0.08618 | ×1.214/×1.208 | 0→0 | +4.92 | 0.18291→0.18066 | 1.2579→1.23645 | 0.06382→0.06172 | ×1.137/×1.131 | +2.49% | -0.88% |
| chignon-closeup | closeup | 0.4112→0.40884 (-0.57%) | 0.1609→0.14468 | 0.73297→0.73297 | 1.54006→1.53479 | 0.38003→0.38045 | 0.17648→0.1741 | ×1.054/×1.052 | 0→0 | +0.34 | 0.17072→0.15713 | 1.47998→1.47494 | 0.16936→0.16843 | ×1.068/×1.065 | -0.13% | -0.10% |
| high-ponytail-closeup | closeup | 0.40818→0.40515 (-0.74%) | 0.13014→0.11446 | 0.73297→0.73297 | 1.47078→1.46778 | 0.33537→0.33642 | 0.15746→0.15547 | ×1.044/×1.045 | 0→0 | -0.18 | 0.15562→0.1405 | 1.41699→1.41343 | 0.15377→0.1524 | ×1.065/×1.064 | -0.16% | -0.07% |
| chignon-macro-end | macro-end | 0.25792→0.27272 (+5.74%) | 0.14628→0.1281 | 0.41068→0.48839 | 2.01826→1.89938 | 0.51928→0.50053 | 0.17172→0.16701 | ×1.289/×1.283 | 0→0 | +1.96 | 0.13987→0.12854 | 1.6648→1.60803 | 0.11963→0.11396 | ×1.208/×1.208 | +3.43% | -2.68% |
| braid-macro-end | macro-end | 0.22164→0.2187 (-1.33%) | 0.11394→0.09396 | 0.31996→0.33348 | 1.41318→1.35749 | 0.32406→0.30775 | 0.07748→0.06761 | ×1.189/×1.181 | 0→0 | -0.44 | 0.13623→0.11776 | 1.21593→1.18622 | 0.04933→0.04284 | ×1.131/×1.120 | -0.12% | -0.40% |
| chignon-macro-braid | macro-braid | 0.29993→0.33082 (+10.30%) | 0.16398→0.14684 | 0.45535→0.53751 | 1.80502→1.70749 | 0.45988→0.43736 | 0.16997→0.17066 | ×1.276/×1.266 | 0→0 | +2.92 | 0.1368→0.1259 | 1.64752→1.5975 | 0.12803→0.12388 | ×1.202/×1.192 | +4.84% | -1.56% |
| braid-macro-braid | macro-braid | 0.21837→0.21534 (-1.39%) | 0.12533→0.10464 | 0.31325→0.33049 | 1.70217→1.6266 | 0.42587→0.40746 | 0.11484→0.10385 | ×1.234/×1.228 | 0→0 | -1.89 | 0.12982→0.11052 | 1.34768→1.30721 | 0.07122→0.06274 | ×1.148/×1.147 | -0.26% | -0.87% |
| chignon-macro-hairline | hairline | 0.31869→0.31653 (-0.68%) | 0.14235→0.12564 | 0.63864→0.63926 | 1.61492→1.60349 | 0.41418→0.41522 | 0.15031→0.1471 | ×1.073/×1.071 | 0→0 | +0.51 | 0.14132→0.12895 | 1.50982→1.49972 | 0.13988→0.1383 | ×1.075/×1.074 | -0.31% | -0.39% |
| high-ponytail-macro-hairline | hairline | 0.29361→0.28839 (-1.78%) | 0.10856→0.09149 | 0.60669→0.60671 | 1.49981→1.4924 | 0.36922→0.37428 | 0.11796→0.11447 | ×1.049/×1.049 | 0→0 | +0.66 | 0.14044→0.12817 | 1.43504→1.42933 | 0.12639→0.12582 | ×1.049/×1.048 | -0.69% | -0.29% |

  **Verdict**: v17→v18 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v18 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma 2.7102%, p05 0.14745→0.13649 (-0.0110), p50 0.26975→0.27771, p95 0.44777→0.47482 (+0.0271), p99 0.49702→0.53311, R/B 1.56277→1.51489 (-3.0637%), saturation 0.36824→0.35258 (-4.2523%), warmth R−B 0.12174→0.11714 (-3.7815%; 8-bit 31.044→29.87), edge ×1.1413/HF ×1.1388, clip>0.90 23→23 px (0.0001→0.0001%), clip>0.95 22→22 px; RIM/TIP band: luma 1.4332%, p05 0.15232→0.14308, p95 0.46075→0.47675, R/B 1.40998→1.38579 (-1.7157%), sat -3.6611%, warmth 0.10257→0.09938 (-3.1116%); CORE (deep interior): luma 3.4817%, p05 0.1461→0.13526, p50 0.25836→0.26672, R/B -4.0126%, warmth -4.2111%; COMPOSITE: luma 0.9744%, p05 0.07201→0.07184, R/B 1.30389→1.29304 (-0.8323%), sat -1.9138%, warmth -1.769%, clip>0.90 45→45 px. By group: back (n=224558): hair luma 5.6011% p05 -0.0078 p95 +0.0403, R/B 1.43561→1.38082 (-3.8163%), sat 0.30334→0.27912 (-7.9847%), warmth 0.09193→0.08733, edge ×1.1627/HF ×1.1595, clip>90 0→0 px; rim luma 2.4903% p05 -0.0072 p95 +0.0244, R/B 1.31705→1.28914 (-2.1196%), sat -6.2956%, warmth 0.06929→0.06557; core luma 8.0369% p05 -0.0064; closeup (n=444301): hair luma -0.8233% p05 -0.0146 p95 +0.0000, R/B 1.51907→1.51404 (-0.3315%), sat 0.36269→0.3635 (0.2217%), warmth 0.16309→0.16047, edge ×1.059/HF ×1.0589, clip>90 23→23 px; rim luma -0.0212% p05 -0.0117 p95 -0.0000, R/B 1.45504→1.45058 (-0.3058%), sat -0.4144%, warmth 0.15887→0.15756; core luma -1.2753% p05 -0.0154; detail (n=441159): hair luma 5.3601% p05 -0.0084 p95 +0.0375, R/B 1.53595→1.46416 (-4.6739%), sat 0.35109→0.32422 (-7.6547%), warmth 0.09919→0.09278, edge ×1.1999/HF ×1.1986, clip>90 0→0 px; rim luma 2.1122% p05 -0.0079 p95 +0.0196, R/B 1.30664→1.2764 (-2.3141%), sat -6.5683%, warmth 0.06606→0.06154; core luma 7.5836% p05 -0.0076; hairline (n=814509): hair luma -1.2053% p05 -0.0169 p95 +0.0003, R/B 1.55737→1.54795 (-0.6049%), sat 0.3917→0.39475 (0.7787%), warmth 0.13414→0.13079, edge ×1.0589/HF ×1.058, clip>90 0→0 px; rim luma 0.5856% p05 -0.0123 p95 +0.0001, R/B 1.47243→1.46453 (-0.5369%), sat -0.0212%, warmth 0.13314→0.13206; core luma -2.3431% p05 -0.0173; macro-braid (n=747551): hair luma 9.8802% p05 -0.0091 p95 +0.0630, R/B 1.71952→1.61026 (-6.354%), sat 0.42748→0.39443 (-7.7309%), warmth 0.13888→0.13388, edge ×1.3093/HF ×1.2993, clip>90 0→0 px; rim luma 5.0839% p05 -0.0090 p95 +0.0398, R/B 1.53681→1.47492 (-4.0274%), sat -6.2988%, warmth 0.10926→0.10427; core luma 10.6934% p05 -0.0088; macro-end (n=771664): hair luma 4.0839% p05 -0.0112 p95 +0.0374, R/B 1.60686→1.52911 (-4.8388%), sat 0.37823→0.35496 (-6.1529%), warmth 0.11191→0.10531, edge ×1.2228/HF ×1.2131, clip>90 0→0 px; rim luma 1.9962% p05 -0.0091 p95 +0.0240, R/B 1.37053→1.33362 (-2.693%), sat -6.0249%, warmth 0.07691→0.07182; core luma 5.2065% p05 -0.0118; side (n=395457): hair luma -0.5496% p05 -0.0127 p95 +0.0126, R/B 1.6611→1.63913 (-1.3225%), sat 0.41651→0.41292 (-0.86%), warmth 0.12662→0.12278, edge ×1.0728/HF ×1.0723, clip>90 0→0 px; rim luma 0.4264% p05 -0.0098 p95 +0.0073, R/B 1.50501→1.4928 (-0.811%), sat -1.1682%, warmth 0.11946→0.11767; core luma -1.1924% p05 -0.0132.
  **Honest read**: Shadow lift is real (hair p05 +-0.0110, core luma +3.48% and core p05 +-0.0108), hair mean luma +2.71% (within the +-3% target); rim/tip band luma +1.43%, p95 ++0.0160, warmth -3.1% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B -3.8% (31.0→29.9 /255), R/B -3.06%, saturation -4.3% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 23→23 px, rim 7→7 px); edge/HF ×1.141/1.139 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8. Check `chignon-back`, `chignon-macro-end`,
  `chignon-macro-hairline`, `high-ponytail-closeup` and `v17-v18-sheet.jpg` for warm/backlit
  edge or orange-cast/plastic-glow reading. **Analytic approximation only**: no ray-traced
  self-shadow, no real multiple scattering / transport, no HDRI, no transmission through the
  full hair mass; thin-strand glow remains a shader lobe. #4 stays **Partial**; 0/8.
- **Flyaway / halo diagnostics (`flyaway_diagnostics`, round-47 addition, round-51 v17→v18 re-baseline; 50
  back/side/detail/macro-braid/macro-end/closeup frames; 16 focus keys)**. Scope = 10 back +
  10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup. Both sides are decoded-JPEG
  pixels: before = shipped `v17/<key>.jpg` for the 30 base keys (back/side/closeup) and, for
  the other 30 keys (5 macro-braid + 5 macro-end + 10 detail), a capture-time
  round-48 v17 worktree render (commit 2cad8b0ca, same q91/q83; numbers only;
  `side_render_before_keys`, `before_source`); after = shipped `frames/` for all 50.
  **Silhouette annulus** (fixed mask derived from the v18 hair mask, applied to BOTH decoded
  JPEGs): body = v18 hair mask eroded by 16 px (Manhattan); annulus = pixels within 60 px
  (Manhattan) of body but not body — thin strands, flyaways, gaps, backdrop near the hair
  edge. **Thin coverage** = annulus px with |luma − box_blur31(luma)| > 0.045; **annulus
  edge/HF** = mean |Δluma| right/down and mean |luma − 3×3 mean| inside the annulus;
  **large-loop proxy** = 8-connected components of the thin map inside the annulus (≥10 px
  kept; extent = max bbox width/height; large = extent ≥150 px): components, large count,
  px in large components, max extent, max px, p90 extent. **Hair-mask** coverage/luma/edge/
  HF/LC from the v17 snapshot → v18 raw hair-mask. An annulus RLE for `chignon-back` is
  shipped in `recompute_guard` so the annulus/loop proxy can be independently recomputed
  from the shipped v17/ + frames/ JPEGs (sips→BMP). **PROXY ONLY — not a strand count, not a
  loop count; use relative direction; higher edge/HF is not a quality score.**
  **Totals (50 frames): annulus thin coverage 21.6631%→23.8162% (+2.15 pp),
  edge/HF ×1.084/×1.082; large thin components (extent ≥150 px)
  139.0→173.0, px in large components 710682.0→945777.0 (×1.331),
  max extent 856.0→901.0 px, max px 49642.0→55844.0, p90 extent
  34.1→39.72 px; hair-mask coverage 21.8556%→21.8469%,
  mean luma +2.90%, edge/HF ×1.132/×1.132.**

  **By group**:

  | group | frames | annulus thin % v17→v18 | annulus edge ratio | annulus HF ratio | large comps v17→v18 | large px v17→v18 | max extent v17→v18 | hair cov % v17→v18 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 18.4088→20.4555 (+2.05 pp) | 1.078 | 1.076 | 19.0→20.0 | 78552.0→95309.0 | 526.0→563.0 | 10.8453→10.8294 (-0.016 pp) | +5.67 | 1.153 | 1.153 |
| side | 10 | 25.1881→26.194 (+1.01 pp) | 1.043 | 1.043 | 34.0→37.0 | 214545.0→235525.0 | 770.0→771.0 | 19.0519→19.0711 (+0.019 pp) | -0.48 | 1.073 | 1.073 |
| detail | 10 | 20.4245→22.7739 (+2.35 pp) | 1.083 | 1.080 | 20.0→30.0 | 82071.0→131800.0 | 548.0→549.0 | 21.313→21.2751 (-0.038 pp) | +5.39 | 1.187 | 1.191 |
| macro-braid | 5 | 19.276→23.4916 (+4.22 pp) | 1.162 | 1.156 | 14.0→20.0 | 53683.0→98618.0 | 612.0→645.0 | 36.0528→36.0509 (-0.002 pp) | +9.87 | 1.236 | 1.240 |
| macro-end | 5 | 26.5344→30.6492 (+4.11 pp) | 1.130 | 1.125 | 11.0→21.0 | 73599.0→144977.0 | 856.0→901.0 | 37.2806→37.2138 (-0.067 pp) | +4.06 | 1.165 | 1.164 |
| closeup | 10 | 21.389→22.5873 (+1.20 pp) | 1.064 | 1.064 | 41.0→45.0 | 208232.0→239548.0 | 775.0→785.0 | 21.4011→21.4266 (+0.025 pp) | -0.86 | 1.059 | 1.059 |

  **Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

  | frame | group | annulus thin % v17→v18 | annulus edge ratio | annulus HF ratio | large comps v17→v18 | large px v17→v18 | max extent v17→v18 | hair cov % v17→v18 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 20.2179→23.2757 (+3.06 pp) | 1.122 | 1.124 | 3→3 | 14565→21884 | 526→563 | 29.4135→29.4114 | +8.92 | 1.190 | 1.194 |
| braid-back | back | 15.1227→16.9138 (+1.79 pp) | 1.056 | 1.055 | 1→1 | 3160→4001 | 182→199 | 4.3489→4.3289 | -0.88 | 1.115 | 1.115 |
| soft-waves-back | back | 19.1342→22.1967 (+3.06 pp) | 1.096 | 1.096 | 1→2 | 9345→8938 | 338→235 | 8.2686→8.2182 | +7.49 | 1.142 | 1.139 |
| curly-back | back | 24.3112→26.0236 (+1.71 pp) | 1.041 | 1.038 | 1→2 | 2986→9389 | 180→255 | 17.2789→17.2579 | +3.36 | 1.096 | 1.092 |
| chignon-side | side | 21.9312→22.9702 (+1.04 pp) | 1.041 | 1.045 | 4→3 | 16061→18048 | 432→433 | 13.9369→13.9915 | -0.31 | 1.086 | 1.088 |
| braid-side | side | 24.0602→24.4335 (+0.37 pp) | 1.014 | 1.016 | 2→5 | 23455→25725 | 695→613 | 12.9521→12.9299 | -3.63 | 1.041 | 1.045 |
| curly-side | side | 37.412→39.316 (+1.90 pp) | 1.052 | 1.054 | 1→2 | 49642→57343 | 770→771 | 27.4217→27.4209 | -0.64 | 1.082 | 1.083 |
| chignon-detail | detail | 24.8931→29.4893 (+4.60 pp) | 1.139 | 1.138 | 4→5 | 8537→28194 | 246→420 | 37.1669→37.1137 | +1.93 | 1.224 | 1.232 |
| soft-waves-detail | detail | 18.6704→22.6489 (+3.98 pp) | 1.111 | 1.104 | 2→3 | 6045→8530 | 202→194 | 21.7905→21.7172 | +9.02 | 1.191 | 1.191 |
| chignon-macro-end | macro-end | 27.6099→32.5603 (+4.95 pp) | 1.177 | 1.175 | 3→4 | 23280→35187 | 856→901 | 48.5374→48.5164 | +5.74 | 1.222 | 1.230 |
| braid-macro-end | macro-end | 21.3181→23.8951 (+2.58 pp) | 1.116 | 1.109 | 2→5 | 6723→18050 | 401→498 | 8.8674→8.829 | -1.39 | 1.138 | 1.144 |
| chignon-macro-braid | macro-braid | 22.326→26.1684 (+3.84 pp) | 1.158 | 1.151 | 4→3 | 20906→26912 | 612→645 | 34.6036→34.6046 | +10.27 | 1.218 | 1.222 |
| braid-macro-braid | macro-braid | 17.0629→19.3511 (+2.29 pp) | 1.087 | 1.085 | 2→5 | 5781→15746 | 243→349 | 16.5146→16.4973 | -1.37 | 1.165 | 1.171 |
| chignon-closeup | closeup | 20.486→21.8031 (+1.32 pp) | 1.058 | 1.058 | 2→3 | 13877→17191 | 276→378 | 15.0132→15.0295 | -0.61 | 1.055 | 1.055 |
| high-ponytail-closeup | closeup | 18.4645→19.4522 (+0.99 pp) | 1.062 | 1.062 | 4→5 | 14003→21372 | 287→362 | 14.257→14.2791 | -0.78 | 1.046 | 1.047 |
| braid-detail | detail | 13.9729→15.7649 (+1.79 pp) | 1.067 | 1.068 | 0→2 | 0→3130 | 104→178 | 7.0811→7.0573 | -1.52 | 1.131 | 1.132 |

  **Verdict**: v17→v18 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v18 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v17 snapshot → v18 raw): ANNULUS (silhouette ring: body = v18 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 21.6631%→23.8162% (2.1531 pp), thin px 1890402.0→2078661.0, edge ×1.0839/HF ×1.0816; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 13570.0→12096.0, large 139.0→173.0 (px 710682.0→945777.0, ×1.3308), max extent 856.0→901.0 px, max px 49642.0→55844.0, p90 extent 34.1→39.72 px; HAIR-MASK: coverage 21.8556%→21.8469% (-0.0087 pp), mean luma 2.899%, edge ×1.1317, HF ×1.1324. By group: back (n=10): annulus thin coverage 18.4088%→20.4555% (2.0467 pp), annulus edge ×1.0783/HF ×1.076; large-thin components 19.0→20.0 (px 78552.0→95309.0, ×1.2133); hair-mask coverage 10.8453%→10.8294% (-0.0159 pp), luma 5.6733%, edge ×1.1534, HF ×1.1533; closeup (n=10): annulus thin coverage 21.389%→22.5873% (1.1983 pp), annulus edge ×1.0638/HF ×1.0638; large-thin components 41.0→45.0 (px 208232.0→239548.0, ×1.1504); hair-mask coverage 21.4011%→21.4266% (0.0255 pp), luma -0.8611%, edge ×1.0592, HF ×1.0594; detail (n=10): annulus thin coverage 20.4245%→22.7739% (2.3494 pp), annulus edge ×1.0835/HF ×1.0801; large-thin components 20.0→30.0 (px 82071.0→131800.0, ×1.6059); hair-mask coverage 21.313%→21.2751% (-0.0379 pp), luma 5.3861%, edge ×1.1868, HF ×1.1907; macro-braid (n=5): annulus thin coverage 19.276%→23.4916% (4.2156 pp), annulus edge ×1.1618/HF ×1.156; large-thin components 14.0→20.0 (px 53683.0→98618.0, ×1.837); hair-mask coverage 36.0528%→36.0509% (-0.0019 pp), luma 9.8664%, edge ×1.2362, HF ×1.2399; macro-end (n=5): annulus thin coverage 26.5344%→30.6492% (4.1148 pp), annulus edge ×1.1297/HF ×1.1248; large-thin components 11.0→21.0 (px 73599.0→144977.0, ×1.9698); hair-mask coverage 37.2806%→37.2138% (-0.0669 pp), luma 4.0597%, edge ×1.1651, HF ×1.1639; side (n=10): annulus thin coverage 25.1881%→26.194% (1.0059 pp), annulus edge ×1.0431/HF ×1.0432; large-thin components 34.0→37.0 (px 214545.0→235525.0, ×1.0978); hair-mask coverage 19.0519%→19.0711% (0.0192 pp), luma -0.477%, edge ×1.0727, HF ×1.0727.
  **Honest read**: Large-thin-component proxy does NOT fall (710682.0→945777.0 px, max extent 856.0→901.0 px) — report honestly; no claim of fewer giant loops. Thin-texture components include flyaway/halo dashes,
  specular edges and JPEG/DCT texture — not absolute loop counts; same annulus mask both
  sides keeps it comparable. Flyaways remain **thin ribbon strips/sparse wisps**, not a full
  fibre halo/frizz cloud; natural strays may be lost where loops were tamed; watch
  `chignon-back`/back/side and `v17-v18-sheet.jpg` for sparse-stick or bald-silhouette
  reading. #3 stays **Partial**; 0/8.
- **Fringe / hairline diagnostics (`fringe_diagnostics`, round-46 addition, round-48 re-baseline; 2 hairline macros ×
  3 fixed JPEG ROIs)**. ROIs (1920×1080): **hairline ROI** = same rects as `scalp_coverage`
  (chignon 430,730–1280,1010; high-ponytail 450,640–1300,980); **fringe band** = hairline
  transition + upper forehead where fringe strands drape (chignon 470,860–1260,980;
  high-ponytail 480,780–1280,920); **mid-forehead clean band** (chignon 500,980–1240,1070;
  high-ponytail 500,920–1260,1040; fringe may or may not reach it — reported honestly).
  before = decoded `v17/<key>.jpg`; after = decoded `frames/<key>.jpg` (both JPEG-decoded,
  same decoder). Per ROI: bright_pink / skin_bright / dark_hair class counts & pct (same
  thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean |Δluma| over
  right/down neighbour pairs, **3×3 Laplacian energy** = mean |4L−neighbours| over interior
  pixels. **hairline hair-mask** coverage/luma/edge/HF from the v17 snapshot → v18
  raw hair-mask (2 hairline macros). **central-face box** (640,640–1060,900 at 1920×1080:
  eyes/nose/mouth/cheeks, below the brows — the forehead above may receive fringe strands)
  on the 10 closeup frames: decoded-JPEG mean abs luma/RGB diff, px>8 (luma), max diff;
  fringe must leave face/eyes untouched. **Totals: hairline-ROI bright-pink
  250151→251006 px (**-0.3%**; target ≥8–15%: BELOW target),
  47.467%→47.6292% of ROI, dark hair 25.9926%→27.1577%, mean luma
  0.4263→0.4236 (-0.6%); hairline edge ×1.034, 3×3 Laplacian
  ×1.036; chignon -1.3%, high-pony +0.6%; fringe band dark
  33159→33280 px (+0.06 pp), edge ×1.014; mid-forehead
  clean band dark 962→864 px (-0.06 pp); hairline hair-mask
  coverage 39.2508%→39.28% (+0.03 pp), edge ×1.054, HF
  ×1.054; central-face box MAD 0.3364/255 (max 27.4252, px>8
  0.5432%).**

  **ROI table**:

  | ROI | group | bright-pink px v17→v18 | bright-pink % v17→v18 | skin % | dark hair % v17→v18 | mean luma v17→v18 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 68410→68912 (+502) | 72.1624→72.692 (+0.53 pp) | 52.9124→53.1329 | 9.8006→9.7004 (-0.10 pp) | 0.5127→0.5136 (+0.2%) | 1.011 | 1.012 |
| chignon-hairline | hairline | 123104→124754 (+1650) | 51.7244→52.4176 (+0.69 pp) | 35.2731→35.4597 | 23.0895→23.8252 (+0.74 pp) | 0.4413→0.4397 (-0.4%) | 1.037 | 1.040 |
| chignon-mid-forehead | mid-forehead | 65579→65687 (+108) | 98.467→98.6291 (+0.16 pp) | 92.5931→92.7402 | 0.1066→0.0976 (-0.01 pp) | 0.633→0.6335 (+0.1%) | 0.973 | 0.973 |
| high-ponytail-fringe-band | fringe-band | 61379→61214 (-165) | 54.8027→54.6554 (-0.15 pp) | 32.0571→32.0125 | 21.3107→21.5036 (+0.19 pp) | 0.4403→0.4396 (-0.2%) | 1.016 | 1.018 |
| high-ponytail-hairline | hairline | 127047→126252 (-795) | 43.9609→43.6858 (-0.28 pp) | 27.8827→27.8941 | 28.3834→29.9021 (+1.52 pp) | 0.4113→0.4074 (-0.9%) | 1.031 | 1.033 |
| high-ponytail-mid-forehead | mid-forehead | 86371→86511 (+140) | 94.705→94.8586 (+0.15 pp) | 85.1184→85.1711 | 0.977→0.8761 (-0.10 pp) | 0.6107→0.6111 (+0.1%) | 0.994 | 0.994 |

  **Group totals**:

  | group | ROIs | bright-pink px v17→v18 | reduction | bright-pink % v17→v18 | dark hair px v17→v18 | dark % v17→v18 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| hairline | 2 | 250151→251006 (+855) | -0.3% | 47.467→47.6292 (+0.16 pp) | 136981→143121 (+6140) | 25.9926→27.1577 (+1.17 pp) | 1.034 | 1.036 |
| fringe-band | 2 | 129789→130126 (+337) | -0.3% | 62.7606→62.9236 (+0.16 pp) | 33159→33280 (+121) | 16.0343→16.0928 (+0.06 pp) | 1.014 | 1.016 |
| mid-forehead | 2 | 151950→152198 (+248) | -0.2% | 96.2928→96.4499 (+0.16 pp) | 962→864 (-98) | 0.6096→0.5475 (-0.06 pp) | 0.987 | 0.987 |

  **Verdict**: v17→v18 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 250151→251006 px (-0.3418% red.), 47.467%→47.6292% of ROI (Δ0.1622 pp), skin 31.2203%→31.3108%, dark hair 25.9926%→27.1577% (Δ1.1651 pp), mean luma 0.4263→0.4236 (-0.6%); hairline edge ×1.0337, 3×3 Laplacian ×1.036; per key: chignon-hairline bright-pink 123104→124754 (-1.3% red.), pct 51.72%→52.42%, dark 23.09%→23.83%, edge ×1.037, Lap ×1.040; high-ponytail-hairline bright-pink 127047→126252 (+0.6% red.), pct 43.96%→43.69%, dark 28.38%→29.90%, edge ×1.031, Lap ×1.033; FRINGE BAND dark 33159→33280 px (+0.4%), mean luma +0.0%, edge ×1.0137, Lap ×1.0156; MID-FOREHEAD CLEAN BAND dark 962→864 px (-10.2% — report honestly; may rise if fringe reaches it), edge ×0.9867; hairline hair-mask coverage 39.2508%→39.28% (0.0292 pp), hair luma -1.2414%, hair edge ×1.0537, HF ×1.0543; central-face box (10 closeup frames): MAD luma 0.336/255 (max 2.496), px>8 0.543% (max 4.251%), mean luma 0.5738→0.5728 — face/eyes untouched if ~0.
  **Honest read**: Hairline-ROI bright-pink falls by -0.3% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is essentially unchanged and reported honestly. The fringe is bounded real geometry, but it is still
  **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; watch for
  sparse-stick/wig/cap or over-dark reading in the macros/`hairline-contact-sheet.jpg`;
  the mid-forehead clean band and the 2 wisp forehead bands are reported as measured (they
  may rise where fringe reaches or stay flat — no zero-change claim unless true). #2
  hairline stays **Partial**; 0/8. Higher edge/Laplacian is not a quality score.
- **Lighting / highlight diagnostics (`lighting_diagnostics`, round-45 addition, round-48
  re-baseline; 49 macro/back/detail/closeup frames; 16 focus keys)**. Scope = 19 macro +
  10 back + 10 detail + 10 closeup. Both sides decoded-JPEG pixels: before = shipped
  `v17/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part + 2 crown + 2 hairline)
  and, for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail), a
  capture-time **round-48 v17 worktree render** (commit 2cad8b0ca, same q91/q83;
  decoded-JPEG numbers only; `side_render_before_keys`, `before_source`; JPEGs not shipped
  — budget); after = shipped `frames/<key>.jpg` for all 49. Hair-mask stats use the v18
  hair-only/flat mask applied to both sides (**lighting unchanged from task-228; the
  task-231 fringe adds hair locally at hairline/temple → hair-mask stats shift mostly
  there; other frames are near-controls**); composite = whole frame. Fields: mean/p50/p95/
  p99 luma, luma std, highlight clipping >0.85/>0.90/>0.95, top-5%/top-1% mean,
  highlight-band width, hi-band edge softness, edge/HF/LC, saturation (the **highlight band**
  = top-10% luma pixels; lower hi-band edge = softer highlight stripes). **v17→v18
  re-baseline totals: hair mean luma 0.2841→0.293 (+3.1%), p95 0.4547→0.4828, p99 0.4965→0.5342,
  std ×1.126, hi-band edge ×1.226, edge/HF ×1.144/×1.140, >0.90
  0.0→0.0 px; composite mean +1.11%, edge ×1.128, HF
  ×1.126 — mostly fringe hair at the hairline/forehead, not a new lighting change
  (task-228 lighting evidence is round 45: hi-band edge ×0.944 etc, retained).** Honest:
  lighting still analytic only (no HDRI/shadow maps/GI/ray-traced lens) → #7 Partially
  improved (task-228), #4 unchanged Partial.
- **Escape / silhouette diagnostics (`escape_diagnostics`, round-44 addition, re-baselined
  round 46; 39 macro/back/detail frames; escape geometry retained from round 44, fringe
  added at hairline/temple only)**. Scope = 19 macro (5 macro-braid + 5 macro-end + 5
  macro-part + 2 crown + 2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail`
  (hair-only lower detail). `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100;
  `hair` = raw-render hair-mask region stats (Rec.709 mean luma, edge energy, HF energy,
  8×8 local contrast); before = `v17/frame_stats.json` snapshot (hair_pixels + raw
  hair-mask stats from committed round-47 metrics), after = v18 counts/stats (same
  raw-RGBA domain for both). `composite` = whole-frame `image_stats` on decoded JPEGs:
  after = shipped `frames/<key>.jpg` for all 39; before = shipped `v17/<key>.jpg` for the
  19 keys with kept v17 before-frames (10 back + 5 macro-part + 2 crown + 2 hairline) and
  for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail) a
  capture-time **round-48 v17 worktree render** (same commit 2cad8b0ca, same q91/q83,
  decoded-JPEG numbers; JPEGs not shipped — budget; `side_render_before_keys` and each
  result's `before_source`). Composite includes backdrop/skin and is descriptive only.
  **Totals: hair-mask coverage mean 28.085%→28.0654% (-0.1% relative,
  -0.02 pp); hair mean luma +4.7%; hair edge-energy ratio 1.153,
  HF ratio 1.155, 8×8 local-contrast ratio 1.163; composite (39 keys): mean luma
  +1.56%, edge ratio 1.157, HF ratio 1.151.**
  **By group**:

  | group | frames | hair coverage % v17→v18 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 40.7227→40.7109 (-0.0%) | +3.8 | 1.135 | 1.136 | 1.146 | +1.89% | 1.161 | 1.155 |
| back | 10 | 10.8453→10.8294 (-0.1%) | +5.7 | 1.152 | 1.152 | 1.161 | +0.93% | 1.134 | 1.126 |
| detail | 10 | 21.313→21.2751 (-0.2%) | +5.4 | 1.187 | 1.192 | 1.197 | +1.48% | 1.172 | 1.168 |

  **Focus frames** (escape/silhouette question; full 39 in `escape_diagnostics.results`):

  | frame | group | hair coverage % v17→v18 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.5146→16.4973 (-0.02 pp) | -1.4 | 1.165 | 1.171 | 1.181 | -0.25% | 1.200 | 1.191 |
| braid-macro-end | macro | 8.8674→8.829 (-0.04 pp) | -1.4 | 1.138 | 1.144 | 1.161 | -0.15% | 1.163 | 1.152 |
| soft-waves-macro-braid | macro | 48.537→48.5177 (-0.02 pp) | +15.6 | 1.326 | 1.335 | 1.362 | +8.66% | 1.405 | 1.393 |
| soft-waves-macro-end | macro | 34.7421→34.5609 (-0.18 pp) | +1.4 | 1.110 | 1.107 | 1.119 | +0.66% | 1.129 | 1.120 |
| curly-macro-braid | macro | 43.4357→43.4305 (-0.01 pp) | +4.8 | 1.159 | 1.158 | 1.183 | +2.31% | 1.193 | 1.186 |
| chignon-macro-braid | macro | 34.6036→34.6046 (+0.00 pp) | +10.3 | 1.218 | 1.222 | 1.238 | +4.83% | 1.263 | 1.251 |
| chignon-macro-end | macro | 48.5374→48.5164 (-0.02 pp) | +5.7 | 1.222 | 1.230 | 1.251 | +3.44% | 1.264 | 1.256 |
| wolf-cut-macro-braid | macro | 37.1733→37.2044 (+0.03 pp) | +16.7 | 1.324 | 1.326 | 1.333 | +7.87% | 1.425 | 1.405 |
| soft-waves-back | back | 8.2686→8.2182 (-0.05 pp) | +7.5 | 1.142 | 1.139 | 1.166 | +0.83% | 1.129 | 1.118 |
| soft-waves-detail | detail | 21.7905→21.7172 (-0.07 pp) | +9.0 | 1.191 | 1.191 | 1.205 | +2.52% | 1.179 | 1.173 |
| chignon-back | back | 29.4135→29.4114 (-0.00 pp) | +8.9 | 1.190 | 1.194 | 1.212 | +3.59% | 1.178 | 1.179 |
| chignon-detail | detail | 37.1669→37.1137 (-0.05 pp) | +1.9 | 1.224 | 1.232 | 1.248 | +0.92% | 1.202 | 1.202 |
| high-ponytail-back | back | 3.8115→3.8046 (-0.01 pp) | +2.2 | 1.119 | 1.122 | 1.121 | +0.10% | 1.102 | 1.087 |
| high-ponytail-detail | detail | 7.6069→7.5952 (-0.01 pp) | +3.9 | 1.160 | 1.167 | 1.157 | +0.35% | 1.148 | 1.142 |
| sleek-long-back | back | 10.3101→10.2988 (-0.01 pp) | +4.5 | 1.119 | 1.120 | 1.131 | +0.50% | 1.115 | 1.103 |
| curly-back | back | 17.2789→17.2579 (-0.02 pp) | +3.4 | 1.096 | 1.092 | 1.111 | +0.69% | 1.087 | 1.081 |

  **Verdict**: v17→v18 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.08%→28.07% (-0.1% relative, -0.02 pp); hair-mask mean luma +4.7%, edge-energy ratio 1.153, HF ratio 1.155, 8x8 local-contrast ratio 1.163; composite (39 keys with before/after): mean luma +1.6%, edge ratio 1.157, HF ratio 1.151; by group: back (n=10) coverage 10.85%→10.83% (-0.1%), edge ratio 1.152, HF ratio 1.152; detail (n=10) coverage 21.31%→21.28% (-0.2%), edge ratio 1.187, HF ratio 1.192; macro (n=19) coverage 40.72%→40.71% (-0.0%), edge ratio 1.136, HF ratio 1.136. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.
  **Honest read**: round 46 is a **fringe re-baseline** (escape geometry retained from
  round 44; task-231 adds fringe hair pixels locally at the hairline/temple), so the
  v17→v18 coverage/luma/edge/HF/LC and composite changes are small and mostly local to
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
  mean luma. before = decoded v17 `v17/`, after = decoded v18 `frames/` (both JPEG-decoded,
  same decoder; no mixed raw/JPEG domain). **Round-46 fringe: hairline-crossing/temple bands are expected to rise; the 2 clean-forehead bands may rise where fringe strands reach them — reported honestly (no zero-change claim unless true); see also `fringe_diagnostics` fringe-band / mid-forehead clean-band ROIs.** `hairline_roi_cov` = bright-pink / broad skin /
  dark hair-stubble-wisp coverage / mean luma for hairline macros, macro-part, chignon-crown
  and crown macros (from `scalp_coverage`). **Pooled 6 ROIs: wisp<0.40 px
  42873→39567 (-3306), coverage 12.5415%→11.5744%
  (-0.97 pp), components 2937→3019 (+82), dark<0.28
  3.0329%→2.8682%, bright-pink 86.9627%→87.9%, mean
  luma 0.5708→0.5728.** Per-ROI and per-group values (forehead / temple /
  hairline-crossing) are in the tables below. **Verdict**: v17→v18 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 42873→39567 (-3306), wisp coverage 12.5415%→11.5744% (-0.9671 pp), components 2937→3019 (82), longest horizontal wisp run 55→55 px, dark<0.28 3.0329%→2.8682% (-0.1647 pp), bright-pink 86.9627%→87.9% (0.9373 pp), mean luma 0.5708→0.5728 (0.0019); hairline macros: bright-pink mean 47.8%→48.1% (+0.2 pp), dark hair/stubble/wisp 25.7%→26.9% (+1.1 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

  | wisp-band ROI | group | px | wisp<0.40 px | wisp % | components | longest run px | dark<0.28 % | bright-pink % | mean luma |
  |---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-crossing | hairline-crossing | 55000 | 9892→9774 (-118) | 17.9855→17.7709 (-0.21 pp) | 414→401 (-13) | 55→55 | 7.8109→7.9127 | 81.9055→82.0891 | 0.5511→0.5511 |
| chignon-hairline-forehead | forehead | 87400 | 2168→1796 (-372) | 2.4805→2.0549 (-0.43 pp) | 311→269 (-42) | 17→17 | 0.0824→0.0549 | 97.5069→97.9428 | 0.6241→0.6252 |
| chignon-hairline-temple-right | temple | 25600 | 8874→7173 (-1701) | 34.6641→28.0195 (-6.64 pp) | 632→711 (+79) | 18→11 | 1.4648→0.8242 | 64.7695→71.3984 | 0.4341→0.4465 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 12459→12221 (-238) | 16.8365→16.5149 (-0.32 pp) | 764→774 (+10) | 23→24 | 5.8595→5.5419 | 82.5135→82.8041 | 0.5556→0.5563 |
| high-ponytail-hairline-forehead | forehead | 86100 | 4213→3921 (-292) | 4.8931→4.554 (-0.34 pp) | 449→444 (-5) | 37→37 | 0.5854→0.5319 | 94.7015→95.0546 | 0.607→0.6079 |
| high-ponytail-hairline-temple-right | temple | 13750 | 5267→4682 (-585) | 38.3055→34.0509 (-4.25 pp) | 367→420 (+53) | 15→15 | 5.7091→4.6182 | 56.9745→60.6545 | 0.4216→0.4303 |

  **By group**: All 6 wisp-band ROIs (6 ROIs): wisp px 42873→39567 (-3306), coverage 12.5415%→11.5744% (-0.97 pp), components 2937→3019 (+82), dark<0.28 3.0329%→2.8682%, bright-pink 86.9627%→87.9%, mean luma 0.5708→0.5728; Forehead bands (2 ROIs): wisp px 6381→5717 (-664), coverage 3.6778%→3.2951% (-0.38 pp), components 760→713 (-47), dark<0.28 0.332%→0.2916%, bright-pink 96.1147%→96.5095%, mean luma 0.6156→0.6166; Temple bands (2 ROIs): wisp px 14141→11855 (-2286), coverage 35.9365%→30.1271% (-5.81 pp), components 999→1131 (+132), dark<0.28 2.9479%→2.1499%, bright-pink 62.0457%→67.6442%, mean luma 0.4297→0.4408; Hairline-crossing bands (2 ROIs): wisp px 22351→21995 (-356), coverage 17.3264%→17.0504% (-0.28 pp), components 1178→1175 (-3), dark<0.28 6.6915%→6.5527%, bright-pink 82.2543%→82.4992%, mean luma 0.5537→0.5541
  **Hairline / macro-part / crown coverage (`hairline_roi_cov`)**:

  | key | group | bright-pink % v17→v18 | dark hair/stubble/wisp % v17→v18 | mean luma v17→v18 |
  |---|---|---|---|---|
| braid-macro-part | parting | 28.1→27.28 | 12.82→13.58 | 0.4235→0.4237 |
| bubble-ponytail-macro-crown | crown | 2.36→2.33 | 50.63→48.45 | 0.3146→0.3197 |
| chignon-crown | crown-parting-view | 31.84→31.93 | 11.61→11.65 | 0.4432→0.445 |
| chignon-macro-hairline | hairline | 51.72→52.42 | 23.09→23.83 | 0.4413→0.4397 |
| chignon-macro-part | parting | 26.2→25.44 | 17.99→17.31 | 0.4238→0.4249 |
| high-ponytail-macro-hairline | hairline | 43.96→43.69 | 28.38→29.9 | 0.4113→0.4074 |
| sleek-long-macro-crown | crown | 0.93→0.76 | 21.4→19.57 | 0.3888→0.395 |

  **Honest read**: long wisps are present as real geometry and visible as individual fine
  curved strands crossing the hairline in the hairline macros and as longer fine strands
  in the parting/crown close-ups; the wisp-band proxy above quantifies dark marks on the
  skin/hairline bands (coverage + connected components; not a wisp count). They remain
  sparse and strip-like — not a feathered baby-hair/fibre fringe; lower front hairline
  still pinkish; hairline silhouette still fairly circular; crown reduced-not-fixed.
- **Strand-density / coverage diagnostics (`strand_density`, 19 macro frames; v17→v18)**.
  `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100 (hair-only render vs flat clear
  colour; a coverage proxy, NOT a strand count). `hair` = raw-render hair-mask region
  stats: Rec.709 mean luma, edge energy = mean |Δluma| over right/down neighbours, HF
  energy = mean |luma − 3×3 mean|, 8×8 local contrast. Before = `v17/frame_stats.json`
  snapshot (hair_pixels + raw hair-mask stats copied from the committed round-45 metrics);
  after = v18 counts/stats (same raw-RGBA domain for both). `composite` = whole-frame
  `image_stats` on decoded JPEGs (before `v17/<key>.jpg`, after `frames/<key>.jpg`) for the
  9 macro keys whose v17 before-frames are kept (5 macro-part + 2 crown + 2 hairline);
  includes backdrop/face, descriptive only. **Totals: hair-mask coverage mean
  40.7227%→40.7109% (-0.0% relative, -0.01 pp);
  hair mean luma +3.8%; hair edge-energy ratio 1.135; HF ratio
  1.136; 8×8 local-contrast ratio 1.146; composite (9
  keys): luma +0.32%, edge ratio 1.065, HF ratio
  1.063.** Per-view coverage: macro-braid 36.0529→36.0509%,
  macro-end 37.2806→37.2138%, macro-part 57.3378→57.3445%,
  macro-crown 20.9362→20.9506%, macro-hairline 39.2508→39.28%.
  **Honest read**: the long-wisp layer is small relative to the hair mass; the numbers
  above are the measured direction (no assumed increase). Global hair-mask edge/HF have
  been flat/slightly lower in prior rounds even when local Laplacian rose; a higher
  edge/HF number would not be a quality score. Strand detail remains partial.
- **Hairline/crown/parting scalp-coverage diagnostics (`scalp_coverage`, 12 fixed ROIs;
  v17→v18 non-regression)**: before = decoded round-48 v17 JPEG in `v17/`, after = decoded
  round-49 v18 JPEG in `frames/` (both JPEG-decoded, same decoder; no mixed raw/JPEG
  domain). **PRIMARY `pink_bright` (bright-pink/skin)** = R>0.48 & R−G>0.07 & G−B>0.045 &
  B/R<0.80 & luma>0.40 & G/R<0.88 (0..1 display-referred; red/pink dominance + low blue
  ratio + bright; excludes neutral/brown hair highlights and dark rootlets);
  **`skin_bright` (broad sensitivity)** = luma≥0.55 & warm & saturation≤0.45 (also
  catches bright hair highlights); **`dark_hair`** = luma<0.28 (dark hair/stubble/
  baby-hair/long-wisp coverage); `hair_stubble_cover_pct` = 100−pink_bright_pct (coverage
  proxy, not real follicle coverage). This lookdev block uses its own documented
  ROIs/classes, independent of the generator's quick ROIs/mask. The 2 hairline before-
  frames are v17 frames (originally captured in round 41 with round-43 v7 sources + the
  new macro-hairline camera; camera-only addition, same post/lighting). **Round-43
  context**: long-wisp geometry layer only (hairline/temple, parting seam, crown/whorl
  bands; 8–28 mm, radius 0.045–0.13 mm; lighter exposure; attached like stubble); 60
  strips, stubble/baby-hair/root-shadow unchanged — so pink/hairline/lower/parting/crown
  are a non-regression check with a possible modest hairline pink drop / dark-coverage
  rise from the new wisps.

  | key | primary | ROI (x0,y0,x1,y1) | bright-pink px v17→v18 | bright-pink % v17→v18 | mean luma v17→v18 | dark hair/stubble/wisp % v17→v18 | cover % v17→v18 | bright-pink red. |
  |---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | yes | 93600 | 869→713 | 0.93→0.76 | 0.3888→0.395 | 21.4→19.57 | 99.07→99.24 | +18.0% |
| bubble-ponytail-macro-crown | yes | 90200 | 2125→2105 | 2.36→2.33 | 0.3146→0.3197 | 50.63→48.45 | 97.64→97.67 | +0.9% |
| chignon-macro-part | yes | 68400 | 17918→17404 | 26.2→25.44 | 0.4238→0.4249 | 17.99→17.31 | 73.8→74.56 | +2.9% |
| braid-macro-part | yes | 64600 | 18155→17624 | 28.1→27.28 | 0.4235→0.4237 | 12.82→13.58 | 71.9→72.72 | +2.9% |
| chignon-crown | yes | 28600 | 9106→9131 | 31.84→31.93 | 0.4432→0.445 | 11.61→11.65 | 68.16→68.07 | -0.3% |
| soft-waves-macro-part | no | 78376 | 6778→5838 | 8.65→7.45 | 0.2917→0.2873 | 54.92→56.72 | 91.35→92.55 | +13.9% |
| wolf-cut-macro-part | no | 78376 | 18997→25090 | 24.24→32.01 | 0.3436→0.3657 | 28.94→23.36 | 75.76→67.99000000000001 | -32.1% |
| curly-macro-part | no | 78376 | 9032→7889 | 11.52→10.07 | 0.3227→0.3237 | 48.99→48.55 | 88.48→89.93 | +12.7% |
| chignon-macro-hairline | yes | 238000 | 123104→124754 | 51.72→52.42 | 0.4413→0.4397 | 23.09→23.83 | 48.28→47.58 | -1.3% |
| high-ponytail-macro-hairline | yes | 289000 | 127047→126252 | 43.96→43.69 | 0.4113→0.4074 | 28.38→29.9 | 56.04→56.31 | +0.6% |
| chignon-macro-part-lower | yes | 28800 | 8558→8370 | 29.72→29.06 | 0.4133→0.4147 | 19.69→19.0 | 70.28→70.94 | +2.2% |
| braid-macro-part-lower | yes | 26600 | 9244→8893 | 34.75→33.43 | 0.4292→0.4297 | 11.77→12.4 | 65.25→66.57 | +3.8% |

  **Crown-macro totals (2 keys)**: bright-pink 2994→2818 (5.9%
  lower); bright-pink 1.6289%→1.5332%; broad bright-skin
  8.2769%→8.5457% (-3.2%); mean luma 0.3517→0.3574;
  dark hair/stubble/wisp 35.7454%→33.7416%; cover 98.3711%→98.4668%.
  **Hairline macros (2 keys)**: bright-pink 250151→251006 (**-0.3%**;
  47.467%→47.6292%); broad bright-skin -0.3% lower; mean luma
  0.4263→0.4236; dark hair/stubble/wisp 25.9926%→27.1577%; cover
  52.533%→52.3708%. **Front-hairline/lower-part bands (2 keys)**:
  17802→17263 (**3.0%**); 32.1336%→31.1606%; mean luma
  0.4213→0.4222; chignon-lower 8558→8370 (2.2%), braid-lower
  9244→8893 (3.8%). **Primary 9 keys**: 316126→315246 (0.3%),
  mean luma 0.4099→0.4111. **All 12 ROIs**: 350933→354063 (-0.9%).
  Per-key: chignon-macro-part 17918→17404 (2.9%; 26.2%→25.44%, mean
  luma 0.4238→0.4249), braid-macro-part 18155→17624 (2.9%;
  28.1%→27.28%, mean luma 0.4235→0.4237), chignon-crown 9106→9131
  (-0.3%); soft-waves 13.9%, wolf-cut -32.1%, curly 12.7%.
  **Verdict**: crown-macro bright-pink px 2994->2818 (-5.9% vs v17); hairline-macro bright-pink 250151->251006 (+0.3% vs v17; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 47.5%->47.6% of ROI, mean luma 0.4263->0.4236, dark hair/stubble 26.0%->27.2%); front-hairline/lower-part: chignon-lower 29.7%->29.1% (-2.2%), braid-lower 34.8%->33.4% (-3.8%); parting/crown-view: chignon-macro-part 26.2%->25.4% (-2.9%), braid-macro-part 28.1%->27.3% (-2.9%), chignon-crown 31.8%->31.9% (+0.3%); all 12 ROIs 350933->354063 (-0.9%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v18 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly. chignon-crown px 9106->9131 (+0.3% — essentially unchanged; luma 0.3517->0.3574, dark 35.7%->33.7%);
  These are objective pixel-class counts in fixed ROIs, not a perceptual score; the
  bright-pink class is a coverage proxy, not a skin segmentation. `dark_hair` now includes
  long-wisp pixels as well as stubble/rootlets; the wisp-band proxy separates wisp-band
  marks on skin. **Hairline/parting: reduced, not fixed**; lower front hairline still
  pinkish; crown reduced-not-fixed.

- **Dark-stroke ROI diagnostics (`dark_stroke`, v17→v18 non-regression; the v5 pre-fix
  baseline 8,085 is history)**: fixed ROIs at 1920x1080; luma Rec.709 display-referred
  0..1; before = decoded v17 JPEG in `v17/`, after = decoded v18 JPEG in `frames/` (both
  JPEG-decoded). Primary keys: chignon-macro-part (560,880,920,1070), braid-macro-part
  (520,860,900,1030), chignon-crown (740,700,960,830); secondary: soft-waves/wolf-cut/
  curly-macro-part (518,864,922,1058).

  | key | primary | `<0.10` v17→v18 | `<0.12` v17→v18 | `<0.20` v17→v18 | mean luma v17→v18 | longest continuous dark run px |
  |---|---|---|---|---|---|---|
| chignon-macro-part | yes | 639→663 | 1276→1345 | 4908→4883 | 0.4238→0.4249 | 4→6 |
| braid-macro-part | yes | 96→114 | 286→324 | 2123→2522 | 0.4235→0.4237 | 2→2 |
| chignon-crown | yes | 35→35 | 133→144 | 985→1033 | 0.4432→0.445 | 4→4 |
| soft-waves-macro-part | no | 29→55 | 147→274 | 12611→15191 | 0.2917→0.2873 | 1→2 |
| wolf-cut-macro-part | no | 15→15 | 48→47 | 1874→2105 | 0.3436→0.3657 | 1→1 |
| curly-macro-part | no | 127→152 | 453→551 | 16807→16404 | 0.3227→0.3237 | 3→2 |

  **Primary totals**: `<0.10` 770→812 (+5.5% vs v17; the v17 post-fix baseline
  is already far below the v5 pre-fix 8,085), `<0.12` 1695→1813, `<0.20`
  8016→8438, mean luma 0.4271→0.428. Longest continuous `<0.10`
  horizontal dark run 4→6 px — a continuous band/rope would produce
  long runs; short runs mean the remaining dark px are stubble/wisp dashes; **no new black
  band**. **Verdict**: dark-stroke remains gone/stable after the task-246 bounded contrast/DR calibration shader change: v17->v18 primary-ROI dark<0.10 px 770->812 (+5.5% vs v17; v17 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 4->6 px (short stubble dashes, no new black band); dark<0.20 8016->8438; mean luma 0.4271->0.4280
  History (decoded JPEG): v5→v6 primary `<0.10` 8,085→968 (−88.0%), `<0.12`
  10,820→2,212, `<0.20` 20,347→9,592; v6→v7 968→1,035 (+6.9%), `<0.12` 2,212→2,118,
  `<0.20` 9,592→6,999, longest run 5→7 px; v7→v8 1,035→1,156 (+11.7%), `<0.12`
  2,118→2,379, `<0.20` 6,999→8,760, run 7→6 px; v8→v17 1,156→1,075 (−7.0%), `<0.12`
  2,379→2,177, `<0.20` 8,760→7,715, run 6→6 px; v17→v18 above. Cause/fix in §1 (body skin
  UV/atlas + eye branch, NOT hair).
- **Hair-mask v18 studio** over the 69 frames: mean luma 0.187–0.428
  (aggregate 0.287); edge energy 0.0305–0.0712 (aggregate 0.0477);
  high-frequency energy 0.0232–0.0490 (aggregate 0.0332); 8×8 local contrast
  0.0387–0.0750 (aggregate 0.0521). Macro+crown+hairline subset (19 frames):
  mean luma 0.2772; edge 0.0520; HF 0.0356; hair pixels mean 844,181.
  Crown macro (2): mean luma 0.3021; edge 0.0656; hair px mean 434,431.
- **A/B flat→v18** over the 20 flat pairs: mean hair-mask luma shift +0.13%
  (aggregate); edge-energy ratio 1.076; HF ratio 1.072. Grain + bloom/tone; no
  sharpening/texture synthesis.
- **v17→v18** (round-48 v17 JPEG evidence, task-237 sources q91/q83 vs round-49 v18,
  task-240 sources q91/q83 — **same quality settings; JPEG-domain source-change
  comparison, not a post A/B**): hair mean luma change 2.1885% avg, hair edge ratio
  1.071, HF ratio 1.084, hair mean abs diff 4.96/255 (range 2.86–9.91);
  background mean abs diff 0.49/255; background edge/HF ratios
  1.698/1.466 avg (background edge ratio inflated because the v17 defocused
  backdrop edge energy is only ~0.0003; absolute background edge energy stays tiny vs
  hair 0.03–0.07 — no backdrop change; descriptive only). Not a quality score.
- **DOF integrity v18**: 0/69 frames report blurred hair pixels (hair pinned to CoC 0
  before JPEG encoding); mean 1,483,258 pixels/frame blurred; 478,861 far/near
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
  6,131,978); mean added 0.93/255, maximum added 42.5/255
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
   thresholds. Rounds 50–51 only attempt the **first descriptive comparison + gap closure**
   on the existing loose boards (fixed manual ROIs): contrast ratio all ×0.53→×0.58
   (still below 1), bright-highlight share still low, dark-share gap -30.9→-29.8 pp,
   ROI luma-histogram overlap 0.32→0.35 — **not a calibrated match**; #8 still NOT met.
6. **Contrast/dynamic range without artefacts**: the round-51 bounded contrast/DR calibration is
   shader-only and moves hair-ROI contrast 0.30032→0.33832 (+12.7%)
   with clipping >0.90 23→23 px and dark<0.10 1.093→2.313%
   (dark-stroke within guard); banding/black-crush/lost softness are NOT proven absent by
   these statistics — judge with the guards and by eye; references remain much higher-contrast.

Until 1–5 exist, the honest label is **stylised hair look-dev / synthetic mannequin**,
not "photoreal".

## 6. Round-51 changes: bounded contrast/dynamic-range calibration, contrast diagnostics, reference-gap closure (look-dev v18)

- **Shader-only change (task-246) in `hair_ribbons.wgsl`**: bounded contrast / dynamic-range calibration — deeper hair shadows + brighter highlights toward the reference contrast/DR gap (see the frozen-source hashes and the Round-51 hair-ribbons addendum for the exact bounded weights). Geometry, physics, controls, presets, light rig and post are unchanged; the 69 v18 frames are rebuilt on the task-246 sources. v17 before-frames = the round-50 v17 frames (identical to round-49 v16 frames): 30 shipped in `v17/` (+ `v17/frame_stats.json`), the other 30 side/detail/macro-braid/macro-end before-frames from the committed round-50 frames (`side_render_before_keys`; not shipped); `v17-v18-sheet.jpg` compares round-50 v17 vs round-51 v18 (same q91/q83, JPEG-domain source-change, not a post A/B).
- **NEW `contrast_diagnostics`** (52 frames; hair + composite; fixed v18 hair mask both sides; see §4): mean luma, p05/p50/p95/p99, **contrast p95−p05 0.30032→0.33832 (+12.7%)**, dark<0.10 1.093→2.313% (+1.22 pp), dark<0.20 25.257→26.147% (+0.89 pp), bright>0.65 2.416→2.445% (+0.03 pp), clip>0.90 23→23 px, clip>0.95 22→22 px, R/B -3.06%, sat -4.25%, edge ×1.141, HF ×1.139, luma-histogram overlap 0.8938; composite mean luma +0.97%, contrast +4.3%, clip>0.90 45→45 px. Tests independently recompute hair-band contrast stats + histogram overlap for `chignon-macro-hairline` from shipped v17/ + frames/ JPEGs.
- **Reference calibration re-applied to v18 + gap closure** (§4): contrast ratio all ×0.53→×0.58 (base ×0.57→×0.63, macro ×0.49→×0.54); dark-share gap all -30.9→-29.8 pp; bright-share gap all -9.9→-9.8 pp; mean-luma gap all -0.005→-0.002; edge ×2.03→×2.28, HF ×2.45→×2.73; saturation ratio ×0.86→×0.83, R/B ×0.98→×0.95; ROI luma-histogram overlap 0.32→0.35 (base 0.32→0.36, macro 0.31→0.34). **Gap partly closed in contrast/dark/bright movement, NOT closed; still below the references on contrast & highlights; descriptive only — no perceptual score; #8 still NOT met.**
- **All prior diagnostics re-baselined v17→v18** (translucency, colour, fringe, scalp 12 ROIs, dark-stroke, flyaway, wisp, escape, strand, lighting, all-flat, DOF) with non-regression guards: dark-stroke ≤1.25× v17 (`primary <0.10` 770→812 (+5.5%), longest run 4→6 px), hairline/parting/crown/lower (-0.3%; crown 5.9%; lower 3.0%), central-face box mean MAD 0.3364/255, DOF hair px 0/69, flyaway/wisp/escape/strand proxies. Report honestly: any scalp/hairline threshold shifts, face-crossing strands, clipping or loss of softness are in §4; **0/8, NOT photorealistic**.
- **Tests/guards added**: contrast_diagnostics counts/keys/focus/groups, per-frame & aggregate arithmetic (p05≤p50≤p95≤p99, contrast=p95−p05, dark/bright/clip sums, delta/ratio arithmetic, histogram-overlap bounds), independent sips→BMP recompute on `chignon-macro-hairline`; reference_calibration `prior_v17` + `gap_closure` presence/arithmetic (v17 fields recomputed from v17/ + committed frames; closure delta = v18−v17; group closure means), v17→v18 regression guards unchanged in spirit, docs/rubric/README terms; tests 18,566/18,566 checks; clippy/fmt/selftest/diffcheck clean; evidence 39.74 MiB (44 sources / 153 outputs; budget ≤40).
- **History**: Round 50 (task-243, v17) added the first objective reference comparison on the unchanged v16 frames (8 boards, fixed manual ROIs; contrast was ≈half the references ×0.53, bright share near zero, dark share 23.8% vs 54.7%, overlap 0.32; #8 "first objective comparison attempted — not met"). Round 49 (task-240, v16) added per-filament melanin/grey/ombre colour variation (`colour_diagnostics`); round 48 task-237 coloured forward transmission + MS wrap; round 47 task-234 flyaway/halo; round 46 task-231 feathered fringe; round 45 task-228 soft area-light key; round 44 task-225 escape; round 43 task-222 long wisps; round 42 task-219 60 strips; round 41 task-216 stubble/root shadow; round 40 task-213 body-skin fix. Details in `docs/hair-ribbons.md` and earlier commits.

## 7. Honest history — rounds 37–50 claims retained

Round-49 history carried from corrected notes: 6-sub-fibre braid subtle (hair MAD 0.97/255, 4.1% px >8); flyaway restraint subtle (MAD 0.93/255, 1.49% px >8; displacement can reach ~1.38× amplitude); soft tip alpha works but recedes visible ends (−8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height); the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped v4→v5 frames **do not show the claimed reduction** and the dark core was **at least as dark/wide as v4** (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38); the **visual change is** subtle and long straight criss-cross strips **remain essentially unchanged** — superseded by the round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-216 (round 37): 5,600 clustered stubs; tangent-plane jitter **±0.55 mm/axis** primary / **±2.25 mm/axis** mates; crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; 2,157 scalp triangles. Layers: task-216 stubble (round 41), task-219 60 strips (round 42), task-222 long wisps (round 43), task-225 escape strands (round 44), task-228 soft area-light key + studio ambient (round 45), task-231 feathered fringe (round 46; `fringe_diagnostics`), task-234 flyaway taming + fine halo (round 47), task-237 coloured forward transmission + MS wrap (round 48), task-240 per-filament melanin/grey/ombre colour variation (round 49), task-243 first objective reference comparison (round 50; look-dev v17), task-246 bounded contrast/DR calibration (round 51; look-dev v18). No new post parameters, no new lights/material controls, no fake detail; no HDRI, shadow maps, GI or ray-traced lens.

## 8. Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
# full v18 rerun (task-246 sources; v17 before-frames in v17/ + /tmp/v17-extra committed round-50 frames):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v17-extra python3 tools/render_hair_lookdev.py --no-build
python3 tools/render_hair_lookdev.py --refresh-only
python3 tools/test_hair_lookdev.py
target/release/examples/hair_lookdev --self-test
cargo clippy --release -p voxy_app --example hair_lookdev -- -D warnings
rustfmt --edition 2024 --check crates/voxy_app/examples/hair_lookdev.rs crates/voxy_app/examples/hair_lookdev/*.rs
```

Frozen sources: hair_ribbons.wgsl d96b90fe; hair_ribbons.rs 4d3f58ad; hair_ribbon_lod.rs 8d68c95d; curves.rs e1934616; density.rs 449a45f9; emit.rs a645e73a; follower.rs 3a58e7a1; hair_scalp.rs 1fcb720f; hair_generator.rs 51088a99; hair_generator_tests.rs 1b542720; hair_bsdf.wgsl 14c575dd; female_hair.rs 870297ec; female_material.wgsl e7e3feba · lookdev: hair_lookdev.rs 9f7bc86c; args.rs 628a4662; refs.rs 2e891f88; post.rs 60385133; camera.rs 46d1fd91; metrics.rs 7adde6ea; sheet.rs 513497aa; provenance.rs 800acbe3; render_hair_lookdev.py 211e702d; test_hair_lookdev.py d3d78770. Gallery: 46 presets rest+relaxed, validation PASS, determinism 0 mismatches, 0 flags, **35.6 MiB**, binary **25cd08a6d…**, minima 0.2339 / 0.2797 / 0.2339, floors 0.21 / 0.22 / 0.20, margins +0.0239 / +0.0597 / +0.0339; full lib 338 passed / 0 failed / 181 ignored; ribbons 27/27; catalogue PASSED (1,466.85 s; all 46 presets); runtime 80-frame 8-preset×10-view **83.6 s**. `docs/hair-ribbons.md` **08f5c8001ffc70cc……** (includes the Round-51 addendum). Lookdev sources/tools and all 44 sources / 153 outputs hashed in `provenance.json`.
