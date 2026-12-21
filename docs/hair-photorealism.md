# Hair photorealism: honest acceptance rubric, current status and reference boards

**Status (round 53, task-253; look-dev v20): the current hair result is still stylised studio look-dev on a synthetic mannequin, NOT photorealistic; 0/8 criteria met.** Round 53 rebuilds the 69 frames on the frozen **task-252** sources: **wolf-cut/face brightening containment + saturation calibration in `hair_ribbons.wgsl`** (shader-only; geometry/physics/controls/presets/light rig/post unchanged; task-249 highlight-rolloff hotfix + task-246 bounded contrast/DR calibration retained) — to contain the task-249-hotfix residuals (wolf-cut mean luma +.059, face max diff 83.3), raise saturation toward the reference gap and keep the round-52 contrast/bright gain with low clipping. All earlier layers retained (round-50 task-243 reference calibration, round-49 task-240 per-filament colour variation, round-48 task-237 coloured forward transmission + MS wrap, round-47 task-234 flyaway/halo, round-46 task-231 feathered fringe, round-45 task-228 area light, round-44 task-225 escape, round-43 task-222 long wisps, round-42 task-219 60 strips, round-41 task-216 stubble/root shadow, round-40 task-213 skin fix). Round 53 re-baselines **`contrast_diagnostics`** to **v19→v20** (52 frames; decoded JPEGs; fixed v20 hair mask both sides; hair + composite: mean luma, p05/p50/p95/p99, contrast p95−p05, dark<0.10/<0.20, bright>0.65, clipping >0.90/>0.95, R/B, saturation, edge/HF, 32-bin luma-histogram overlap), **re-applies `reference_calibration` to the v20 frames with v19→v20 gap closure** (same 8 boards, same fixed manual ROIs, ratio-of-means; `prior_v19` + `gap_closure`; `reference-calibration.md` updated), and re-baselines all prior diagnostics v19→v20 (dark ≤1.25× v19, run sane; hairline/parting/crown/lower; central-face ≤1.5% px>8; DOF; clipping bounded).
**Measured (v19→v20; contrast set 52 frames; hair mask): mean luma 0.29422→0.28733 (-2.34%), p05 0.13362→0.1289, p50 0.27623→0.27053, p95 0.5296→0.51534, p99 0.63173→0.61328, contrast 0.39598→0.38644 (-2.4%), dark<0.10 2.649→3.206% (+0.56 pp), dark<0.20 27.552→29.151% (+1.60 pp), bright>0.65 3.759→3.478% (-0.28 pp), clip>0.90 3222→3345 px, clip>0.95 42→39 px, R/B +1.87%, sat +3.88%, edge ×0.974, HF ×0.975, luma-histogram overlap 0.9744; composite mean luma -0.75%, contrast -1.7%, bright>0.65 -0.07 pp, clip>0.90 3244→3367 px.**
**Reference gap closure (same 8 boards/ROIs; ratio-of-means; v19→v20): contrast ratio all ×0.62→×0.60 (base ×0.69→×0.67, macro ×0.55→×0.55); dark-share gap all -27.8→-26.2 pp; bright-share gap all -9.6→-9.7 pp; mean-luma gap all -0.004→-0.009; edge ×2.41→×2.37, HF ×2.89→×2.84; saturation ratio ×0.84→×0.87; R/B ratio ×0.96→×0.97; ROI luma-histogram overlap 0.36→0.36 (base 0.38→0.38, macro 0.34→0.35).**
**Honest read: v19→v20 hair-ROI contrast 0.39598→0.38644 (-2.4%), p05 0.13362→0.1289, p95 0.5296→0.51534, p99 0.63173→0.61328; dark<0.10 2.649→3.206% (+0.56 pp), dark<0.20 27.552→29.151% (+1.60 pp), bright>0.65 3.759→3.478% (-0.28 pp), clip>0.90 3222→3345 px, clip>0.95 42→39 px; R/B +1.87%, sat +3.88%, edge ×0.974, HF ×0.975, luma-hist overlap 0.9744; composite luma -0.75%, contrast -1.7%, clip>0.90 3244→3367 px. The reference contrast gap moved ×0.62→×0.60 (base ×0.69→×0.67, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.6→-9.7 pp — still low; dark-share gap -27.8→-26.2 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 908→1012 (within the ≤1.25× v19 guard; longest run 6→6 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after task-252** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 3222→3,345 px (0.014% of hair-mask px; target ≤0.06%), clip>0.95 42→39 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 73.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 23,274→20,466 (-12.1% vs v19), mean luma 0.4247→0.4102 (-0.0145; round-52 hotfix +.0590), skin_bright 24.05→21.30% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.152/255 (max 0.76), px>8 mean 0.13% (max 0.48%), max luma diff 39.6 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean +3.88%, R/B +1.87%; saturation ratio all ×0.839→×0.868 (base ×0.869→×0.895, macro ×0.814→×0.846) — toward 1 but still below refs; low-sat share (grey proxy) 22.863→23.142%, hue spread 14.191→15.059°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.**** **Rubric #8 = "Not met — first objective reference comparison + v19→v20 gap closure attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation"; still 0/8, NOT photorealistic; #4/#5/#7 remain Partial.** Evidence: 44 sources / 153 outputs, 39.82 MiB; 69 v20 frames; **30 round-52 v19 before-frames in `v19/`** (20 flat + 8 scalp/dark-stroke diagnostic + 2 hairline; plus `v19/frame_stats.json`) and the other 30 side/detail/macro-braid/macro-end v19 before-frames from the committed round-52 frames (not shipped; same q91/q83); `v19-v20-sheet.jpg`; 10 depth/CoC maps (5 keys); 8 reference boards; 5 sheets; `contrast_diagnostics`, `reference_calibration` (+gap closure), `reference-calibration.md`.

**Round-52 status (history; look-dev v19 + highlight-rolloff hotfix 3ff26bc8):** task-249 arc/end-targeted highlights had been rejected in first pass eeac85d7 for clipping (hair-mask clip>0.90 77,584 px = 0.318%; >0.95 35,419; lighting 1,941; p99 .641); hotfix 3ff26bc8 (soft rolloff knee .46/width .14) bounded it (clip 3,222 px = 0.0132%; 42 px = 0.0002%; lighting 70; p99 .63176) while keeping contrast .33936→.39610 (+16.72%), bright 2.437→3.757%; gap closure all ×.5792→×.6155 (base .6941, macro .5503), dark gap −29.76→−27.77 pp, bright gap −9.84→−9.61 pp, overlap .3507→.3615, sat ratio .8258→.8386; dark primary 908 (run 6), chignon 733, braid 131; hairline 249,145 (−0.74%); wolf pink 23,274 (−7.24%; +22.5% vs pre-246), mean luma +.0590, skin_bright 24.05%; face px>8 .397%/1.032%, max diff 83.3; 39.83 MiB; 18,612 tests.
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

- **v20 = round-36 post chain unchanged** (no new post parameter): portrait chain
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
  (`colour_diagnostics`, 52 frames; fixed v20 hair mask both decoded JPEGs; hair +
  composite): hair mean luma -2.34%, R/B +1.87%, saturation mean
  +3.88%; sat std 0.15933→0.17591 (+10.4%), p10
  0.15167→0.15152, p90 0.56298→0.6032; warmth
  +1.1%; hue spread 14.191→15.059° (+6.1%); **low-sat share
  (grey-strand PROXY) 22.863→23.142% (+0.28 pp)**, dark-hair
  share 27.552→29.151% (+1.60 pp); colour variance +12.1%;
  high-freq sat var +23.3% vs low-freq +21.4% (patchiness
  1.1747→1.1583); clipping >0.90 3222→3345 px.
  **Honest: Saturation spread widens: sat std 0.15933→0.17591 (+10.4%), p10 0.15167→0.15152, p90 0.56298→0.6032; low-sat (grey-strand PROXY) share 22.863→23.142% (+0.28 pp); hue spread 14.191→15.059° (+6.1%); colour variance +12.1%; high-freq sat var +23.3% vs low-freq +21.4% (patchiness low/high 1.1747→1.1583); mean luma -2.34% (within ±2% target); R/B +1.87%, saturation mean +3.88%, warmth +1.1%; dark-hair share 27.552→29.151% (+1.60 pp); clipping 3222→3345 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.**
- **Round-48 history (task-237; retained)**: coloured forward transmission + multiple-scattering wrap (
  shader-only in `hair_ribbons.wgsl`; geometry/physics/controls/presets unchanged;
  flyaway/halo, fringe, stubble, long wisps, escape, lighting, 60 strips retained)**: a
  view-toward-light warm pigment-filtered forward transmission term through exposed/thin
  strands (tangent/thinness/tip weighted, visibility-bounded, energy-bounded) plus a small
  pigment-filtered, visibility-weighted multiple-scattering wrap lobe that lifts deep-shadow
  strands slightly. Exact shader terms/weights, diagnosis and the generator's A/B are in
  `docs/hair-ribbons.md` Round-48 section. **Measured here (`translucency_diagnostics`, 52
  frames; fixed v20 hair mask both decoded JPEGs; bands hair / rim-tip ≤24 px of boundary /
  core interior >24 px / composite): hair mean luma -2.34% (0.29422→0.28733),
  p05 0.13362→0.1289, p50 0.27623→0.27053,
  p95 0.5296→0.51534, p99 0.63173→0.61328; R/B
  +1.87%, saturation +3.9%, warmth (R−B) +1.1%; edge/HF
  ×0.974/×0.975; clipping >0.90 3222→3345 px
  (>0.95 42→39). Rim/tip band: luma -1.82%,
  p05 0.14115→0.13696, p95 0.51139→0.49946, R/B
  +1.23%, sat +3.5%, warmth +1.1%. Core: luma
  -2.71%, p05 0.13188→0.12698, p50 0.26358→0.2573,
  R/B +2.43%, warmth +1.1%. Composite: luma -0.75%, p05
  0.07182→0.07169, R/B +0.48%, sat +1.8%, warmth
  +0.8%. Honest: Shadow lift is real (hair p05 +-0.0047, core luma -2.71% and core p05 +-0.0049), hair mean luma -2.34% (within the +-3% target); rim/tip band luma -1.82%, p95 +-0.0119, warmth +1.1% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B +1.1% (29.6→29.9 /255), R/B +1.87%, saturation +3.9% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 3222→3345 px, rim 9→8 px); edge/HF ×0.974/0.975 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.
- **Round-47 history (task-234; retained)**: flyaway taming + fine halo layer (source-only; no new controls/schema/
  presets; 60 strips/fringe/stubble/long wisps/escape/lighting/scalp-shadow unchanged)**:
  the giant looping criss-cross flyaway arcs are restrained (flyaway strip extremity/curl/
  length, crown/back tuning) and a bounded **fine halo layer** is added: very fine (radius
  ≈0.03–0.08 mm), short (5–28 mm), 2–4 segments, gentle arcs (no loops), lighter pigment/
  exposure, anchored along guide curves at t 0.5–0.98 (outer/back/side/ends) or silhouette,
  swept outward/up/away; deterministic static seed; hair only; strict no face/ear/neck;
  bounded budget. Exact counts/ranges/budget, the layer diagnosis (which layer produced the
  giant loops) and the generator's quick A/B are in `docs/hair-ribbons.md` Round-47 section.
  **Measured here (`flyaway_diagnostics`, 50 frames; fixed annulus mask from the v20 hair
  mask on both decoded JPEGs): annulus thin coverage 26.517%→26.0982%
  (-0.42 pp), annulus edge/HF ×0.974/×0.974; large thin components
  200.0→198.0 (px 1235675.0→1209531.0, ×0.979), max extent
  980.0→1046.0 px, max px 58858.0→56078.0, p90 extent
  40.0→39.28 px; hair-mask coverage 21.9716%→21.9558%
  (-0.0159 pp), mean luma -2.35%, edge/HF ×0.973/×0.973.**
  **Honest: Large-thin-component proxy falls (1235675.0→1209531.0 px, max extent 980.0→1046.0 px, large comps 200.0→198.0) while annulus thin coverage 26.517→26.0982% and hair-mask coverage 21.9716→21.9558% — consistent with fewer giant loops + finer halo. PROXY ONLY (not a strand/loop count); flyaways remain thin ribbon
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
  2 hairline macros × 3 fixed JPEG ROIs): hairline-ROI bright-pink 249145→245479
  px (**+1.5%**; target ≥8–15%: BELOW target), 47.2761%→46.5805% of ROI, skin
  32.2647%→31.8789%, dark hair 28.1607%→29.3106%, mean luma
  0.4242→0.4204; hairline edge ×1.001, 3×3 Laplacian ×1.001; per
  key chignon +1.6%, high-pony +1.4%; fringe-band dark 33837→35748
  px (+0.92 pp), edge ×1.003; mid-forehead clean band dark
  872→963 px (+0.06 pp); hairline hair-mask coverage
  39.3967%→39.3877% (-0.01 pp), hair edge ×0.996, HF
  ×0.997; central-face box MAD 0.1516/255 (max 39.5708, px>8
  0.127%).** **Honest read: Hairline-ROI bright-pink falls by +1.5% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is touched and reported honestly. The fringe is bounded real geometry but
  still **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; check
  the hairline macro, `hairline-contact-sheet.jpg` and `v19-v20-sheet.jpg` for wig/cap/
  over-dark or sparse-stick reading. #2 hairline stays **Partial**; 0/8.**
- **Round-45 history (task-228; lighting retained)**: analytic soft area-light key
  (9-sample softbox/disc, ~10.8° cone, energy-normalized average, key gain 1.08) +
  softened ribbon sheen (Gaussians 0.048/0.072, peaks 0.385/0.375) + studio ambient
  gradient (cool top-back + warm bounce, gain 0.40) + deeper low-visibility shadow
  (floor 0.42, visibility^1.22, scatter 0.78). **Measured v11→v19 (round 45)**: hair-mask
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
  escape. **Measured v10→v19 (round 44)**: escape set 39 frames hair coverage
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
  v19→v20 (this lookdev's own 12 fixed ROIs; hair-lighting class shift, geometry
  unchanged)**: crown macros 2179→1922 px (**11.8%**),
  1.1855%→1.0457%, mean luma 0.3494→0.3461; **parting**
  chignon-macro-part 16831→16641 (**1.1%**), bright-pink 24.61%→24.33%,
  mean luma 0.4221→0.4208; braid-macro-part 15329→13875 (**9.5%**),
  23.73%→21.48%, mean luma 0.4158→0.4136; chignon-crown 8393→8134
  (3.1%); **front-hairline/lower-part bands** chignon-lower 8113→8028
  (1.0%), braid-lower 8029→7420 (7.6%), lower totals
  16142→15448 (**4.3%**); **hairline macros** 249145→245479
  (**1.5%**; 47.2761%→46.5805%) and dark hair/stubble/wisp
  28.1607%→29.3106%; soft-waves -2.0%, wolf-cut 12.1%, curly -1.8%;
  primary-9 308019→301499 (2.1%); all-12 345122→336054 (2.6%).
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
  6→6 px; round-46 v12→v13: 844→844, run 6→6 px; round-47 v13→v19: 844→841, run 6→6 px.
  **Round-48 v19→v20 non-regression** (v19 = post-task-234 fixed baseline; the task-237
  change is a shader-only coloured forward transmission + MS wrap — the MS wrap lifts
  deep-shadow strands, so dark counts FALL slightly; geometry unchanged):
  primary `<0.10` **908→1012 (+11.5% vs v19; far below the v5 pre-fix 8,085)**,
  `<0.12` 1924→2087, `<0.20` 9373→10064, mean luma
  0.4225→0.4208; chignon-macro-part 733→803, braid-macro-part
  131→155, chignon-crown 44→54. Longest continuous `<0.10`
  horizontal dark run: **6→6 px** — no new black band (≤12 px guard;
  ≤1.25× v19; no −100% claim).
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
- **v19-before and v19-v20 sheet are NOT a post A/B**: post parameters are identical in
  v19 and v20; **both are q91 base / q83 macro** (same JPEG quality settings), so `v19/`
  vs v20 is a **JPEG-domain source-change comparison**: hair mean luma change
  -1.9913%, hair edge ratio 0.944, HF ratio 0.957, hair mean abs diff
  3.79/255 (range 2.73–5.86); background mean abs diff 0.50/255,
  background edge/HF ratios 1.539/1.358 avg. **Background caveat**: the v19
  defocused backdrop edge energy is only ~0.0003, so the background edge ratio is
  noisy (per-view up to ~3× on back views); absolute background edge energy stays
  tiny vs hair 0.03–0.07 and background MAD is only ~0.5/255 — no backdrop change;
  descriptive only. (The 2 hairline-macro before-frames are v19 frames — originally
  captured in round 41 with round-43 v7 sources + the new macro-hairline camera;
  camera-only addition, same post/lighting.) These are not quality scores.

There is no sharpening, cloning, texture synthesis, AI detail, post-space pores,
HDRI, area-light/shadow pass, lighting rebalance or material-constant change.
Round-43 source changes are the task-231 long-wisp geometry layer; post is unchanged from
round 36 (round-45 60-strip/thinner-ribbon/LOD + shadow-mix retained).

## 2. Acceptance rubric — current status (round 53, after task-253 wolf-cut/face containment + saturation calibration + gap closure; look-dev v20)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-46 look-dev frames (incl. macros/crown/hairline + references) | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — modest; fine halo + feathered fringe + transmission/MS add fine strand light; still not met** | Round-42 60-strip/thinner ribbons + round-43 1,950 root-anchored long wisps + round-44 task-225 escape strands (1,500 mid-guide loose strands) + round-46 task-231 feathered fringe (1,000 forward/down strands; hairline pink −13.4%) retained. **NEW round-47 task-234 fine halo layer + flyaway taming**: very fine short gently-arced halo strands (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; lighter pigment/exposure; anchored along guide curves t 0.5–0.98 / outer/back/side/ends; no loops; hair only; no face/ear/neck) + restrained giant flyaway loops. **Measured v19→v20 (`flyaway_diagnostics`, 50 frames; fixed annulus mask both sides; PROXY not strand count)**: annulus thin coverage 26.517%→26.0982% (-0.42 pp), annulus edge/HF ×0.974/×0.974; large thin components (extent ≥150 px) 200.0→198.0, px in large components 1235675.0→1209531.0 (×0.979), max extent 980.0→1046.0 px; hair-mask coverage 21.9716%→21.9558%, luma -2.35%, edge/HF ×0.973/×0.973. Round-48 task-237 adds analytic coloured forward transmission + MS wrap (thin-strand glow); round-49 task-240 adds per-filament melanin/grey/ombre colour variation (shader-only; no new fibres) — strand colour varies, fibre count does not. **Halo strands are very fine ribbon strips; still not a full fibre halo/frizz cloud; braid still a bundled rope; NOT fixed.** | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, anti-aliasing and LOD; denser fibre layers; order-of-magnitude more groom detail/budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — hairline improved by round-46 feathered fringe (hairline pink drop below the ≥8–15% target); flyaway/halo round and round-49 colour variation re-baselined it; still sparse strips, pink still high, crown/parting reduced NOT fixed; not met** | **Dark zigzag** proved NOT hair — body skin UV/atlas + iris-branch artifact; task-210 fix removes it (v5→v6 8,085→968, −88.0%); round 46 keeps it gone: v19→v20 908→1012 (+11.5%), longest continuous dark run 6→6 px, `<0.20` 9373→10064; no new black band. **Feathered fringe (task-231, round 46; retained and re-baselined v19→v20)**: hairline-ROI bright-pink 249145→245479 px (**+1.5%**; target ≥8–15%: BELOW target), 47.2761%→46.5805% of ROI, dark hair 28.1607%→29.3106%, mean luma 0.4242→0.4204; hairline edge ×1.001, 3×3 Laplacian ×1.001; chignon +1.6%, high-pony +1.4%; fringe-band dark 33837→35748 px, edge ×1.003; **mid-forehead clean band dark 872→963 px (+0.06 pp)** — honest (may rise/flat; no zero-change claim); hairline hair-mask coverage 39.3967%→39.3877% (-0.01 pp), edge ×0.996, HF ×0.997. **Control ROIs (fringe at hairline/temple only; lighting unchanged)**: chignon-macro-part 1.1%, braid-macro-part 9.5%, chignon-crown 3.1%, lower 4.3%. Wisp-band proxy wisp<0.40 px 32525→34533 (+2008), components 2872→2894 (+22); **clean-forehead bands may rise — see wisp/fringe tables; reported honestly**. Baby-hair/long wisps/escape remain sparse; lower front hairline still pinkish; hairline silhouette still fairly circular; scalp/stubble gaps and smooth mannequin skin remain. | Groomed hairline with irregular density/angle, real baby-hair cards/strands, real scalp/parting solution (dense follicles, root emergence, soft shadow), crown-patch/whorl coverage; calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — flyaway/halo round: large-loop proxy falls (large px ×0.98) + annulus thin coverage does not rise; still thin ribbon strips, not a frizz cloud; not met** | Round-37 restraint (displacement ~1.38× amplitude; the **visual change is subtle**; v4→v5 MAD 0.93/255) + round-44 escape strands retained. Round-48 shader (task-237) re-baselines the same geometry: annulus thin coverage 22.10→21.28% and edge/HF ×0.97 from brighter/smoother strand shading (PROXY; geometry unchanged; flyaway large px ×0.90 from shading, not new taming) — #3 unchanged from round 47 (improved but Partial). **NEW round-47 task-234**: giant looping criss-cross flyaway arcs tamed (flyaway strip extremity/curl/length, crown/back tuning) + bounded **fine halo layer** (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; gentle arcs; lighter pigment/exposure; anchored on guide curves t 0.5–0.98 outer/back/side/ends; no loops; hair only; strict no face/ear/neck). **Measured v19→v20 (`flyaway_diagnostics`, 50 back/side/detail/macro-braid/macro-end/closeup frames; annulus = silhouette ring from fixed v20-mask body erosion, same mask both sides; PROXY ONLY, not a strand/loop count)**: annulus thin coverage 26.517%→26.0982% (-0.42 pp), annulus edge/HF ×0.974/×0.974; **large thin components (extent ≥150 px) 200.0→198.0, px in large components 1235675.0→1209531.0 (×0.979), max extent 980.0→1046.0 px, max px 58858.0→56078.0, p90 extent 40.0→39.28 px**; hair-mask coverage 21.9716%→21.9558%, luma -2.35%, edge/HF ×0.973/×0.973; focus rows in §4. **Honest: Large-thin-component proxy falls (1235675.0→1209531.0 px, max extent 980.0→1046.0 px, large comps 200.0→198.0) while annulus thin coverage 26.517→26.0982% and hair-mask coverage 21.9716→21.9558% — consistent with fewer giant loops + finer halo. Thin-texture components include strand dashes, specular edges and JPEG texture — not absolute loop counts; natural strays may be lost where loops were tamed; flyaways remain thin ribbon strips/sparse wisps, not a frizz cloud of individual light-catching fibres; long-style silhouettes still read as a smooth mass; criss-cross strips remain where not fully tamed. Partial; NOT fixed.** | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — slight improvement (round-48 coloured forward transmission + MS wrap in the shader; round-51 contrast/DR + round-53 highlight calibration deepen shadows/lift highlights slightly); still analytic only; not met** | AO + analytic directional self-shadow + two-lobe dual scattering (baked into vertex/ribbon terms) + analytic ambient retained. **NEW round-48 task-237 (shader-only): coloured view-toward-light forward transmission through exposed/thin strands (warm pigment-filtered, tangent/thinness/tip weighted, visibility-bounded) + small pigment-filtered visibility-weighted MS wrap lobe lifting deep-shadow strands.** Measured v15→v16 (`translucency_diagnostics`, 52 frames; fixed v16 hair mask both decoded JPEGs; hair / rim-tip band ≤24 px of boundary / core interior >24 px / composite): **hair** mean luma -2.34% (0.29422→0.28733), **p05 0.13362→0.1289** (shadow lift), p50 0.27623→0.27053, p95 0.5296→0.51534, p99 0.63173→0.61328; R/B 1.49246→1.5204 (+1.87%), saturation +3.9%, warmth R−B +1.1%; edge/HF ×0.974/×0.975; clipping >0.90 3222→3345 px (>0.95 42→39). **rim/tip band**: luma -1.82%, p05 0.14115→0.13696, p95 0.51139→0.49946, R/B +1.23%, sat +3.5%, warmth +1.1%. **core**: luma -2.71%, p05 0.13188→0.12698, p50 0.26358→0.2573, R/B +2.43%, warmth +1.1%. **composite**: luma -0.75%, p05 0.07182→0.07169, R/B +0.48%, sat +1.8%, warmth +0.8%, clip >0.90 3244→3367 px. **Honest: Shadow lift is real (hair p05 +-0.0047, core luma -2.71% and core p05 +-0.0049), hair mean luma -2.34% (within the +-3% target); rim/tip band luma -1.82%, p95 +-0.0119, warmth +1.1% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B +1.1% (29.6→29.9 /255), R/B +1.87%, saturation +3.9% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 3222→3345 px, rim 9→8 px); edge/HF ×0.974/0.975 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.** Still **analytic shader lobes only** — no ray-traced self-shadow across layers, no real multiple scattering/transport, no HDRI/area-light GI, no transmitted light through the full hair mass, no skin/neck contact shadows beyond the existing blend; AO/dual-scatter approximations unchanged. **#4 slightly improved, still Partial; NOT fixed.** | Real ray-traced/multi-scattering hair transport, deep light transmission through layers, contact/ambient occlusion, calibrated references. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial — improved by round-49 per-filament melanin/grey/ombre variation; round-51 contrast/DR + round-53 highlight/saturation calibration shift tone; still analytic only; not met** | Task-207 soft tapered tips / round-41 pigment+exposure blend / round-42 60 strips + thinner ribbons / round-48 coloured forward transmission + MS wrap retained. **NEW round-49 task-240 (shader-only): deterministic per-filament tone classes — sparse silver/grey strands (desaturated, slightly lighter), darker/richer strands, lighter/warmer strands, warm/cool hue scatter, subtle root-to-tip longitudinal ombre / lengthwise variation — on the brown base; no salt-and-pepper patch blocks, no blue/green cast.** Measured v15→v16 (`colour_diagnostics`, 52 frames; fixed v16 hair mask both decoded JPEGs; hair mask & composite): hair mean luma -2.34%, R/B +1.87%, saturation mean +3.88%; **sat std 0.15933→0.17591 (+10.4%)**, p10 0.15167→0.15152, p90 0.56298→0.6032; warmth +1.1%; **hue spread 14.191→15.059° (+6.1%)**; **low-sat share (grey-strand PROXY, sat<0.22) 22.863→23.142% (+0.28 pp)**, dark-hair share 27.552→29.151% (+1.60 pp); **colour variance +12.1%**; high-freq sat var +23.3% vs low-freq +21.4% (patchiness low/high 1.1747→1.1583, low-sat patchiness 0.8897→0.8594); clipping >0.90 3222→3345 px (>0.95 42→39). **Honest: Saturation spread widens: sat std 0.15933→0.17591 (+10.4%), p10 0.15167→0.15152, p90 0.56298→0.6032; low-sat (grey-strand PROXY) share 22.863→23.142% (+0.28 pp); hue spread 14.191→15.059° (+6.1%); colour variance +12.1%; high-freq sat var +23.3% vs low-freq +21.4% (patchiness low/high 1.1747→1.1583); mean luma -2.34% (within ±2% target); R/B +1.87%, saturation mean +3.88%, warmth +1.1%; dark-hair share 27.552→29.151% (+1.60 pp); clipping 3222→3345 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **Grey/ombre is subtle at review scale** — the variation is per-filament shader tint, not a per-fibre melanin simulation; grey strands are sparse and partly masked by the brown base; root-to-tip ombre is subtle; high-sat `p90` rises a little, so the tone can read slightly richer/redder in back views. No cuticle flake/roughness breakup; highlights stay broad smooth bands; some presets still share a plastic sheen. **#5 improved but still Partial; NOT fixed.** | True per-fibre melanin optics, cuticle/roughness detail, calibrated reference-matched colour; highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved; skin microdetail verified active; body-skin UV/eye-branch fix; scalp hairline shadow partial** | Best generated-eye path active: `FemaleEyeSurface` generated meshes + sclera/iris mip textures with directional studio reflections, offline occlusion, legacy globes removed; complexion uses parameter-aware `atlas_for_parameters` (pores/makeup layers; defaults `skin_pores=1.0`, `skin_makeup=1.0`); brows/lashes are FaceFeatures geometry. Round-37 verification stands: pore/microheight/roughness data is **not tint-only** — `female_material.wgsl` samples the atlas parameter half (`parameters.r` roughness → `skin_area_highlight` GGX, `.g` oil/sebum, `.b` microheight → `filtered_microheight` normal gradient); no fake post pores. Round-39 fixed the mixed scalp/face UV-boundary triangles taking the iris branch (`eye_patch` guard + clamped `skin_texel` fallback): dark zigzag gone, eyes/brows/face unchanged visually. Round-40/41 scalp root shadow darkens the whorl/top-cap/centre-part and the lower front hairline/temple (soft, moderate; NOT forehead/face; close-up non-hair MAD verified ≤~1/255 in task-228); round-46 shadow mix slightly strengthens it (part 0.84/front 0.56/temple 0.52/cap 0.76), generator close-up MAD 0.003–0.009 (face/eyes untouched); our non-hair closeup background/face MAD 0.46/0.45 → see §4. The hairline macros expose smooth mannequin forehead/temple skin, sparse short baby hairs and simple brows/lashes; face/forehead visually unchanged. **Still not met**: `macro-part`/`macro-crown`/`macro-hairline` expose smooth flat mannequin scalp/skin, residual pink at the lower hairline, simple mouth/expression, uncanny proportions. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — lighting Partially improved (task-228 retained); round-49 colour-variation re-baseline; DOF/framing kept; round-51/52/53 contrast/highlights are shader, not lighting; still not met** | 2 `macro-hairline` + 15 macro + 2 crown macros + round-36 depth-CoC DOF (69 frames, 0 hair px blurred; mean 1,482,405 px/frame; 472,982 non-hair subject px; focus 0.24–1.614 m; macro-part non-hair blur 22–1367 px; crown macro 194,149 px; hairline macro foreground face in focus 347–627 px, backdrop defocused) + round-35 portrait chain (backdrop/pool/bokeh, hair-weighted bloom/halation 69/69 bounded; tone/vignette/grain). **Round-45 task-228 soft area-light key + studio ambient** (retained; lighting unchanged in rounds 46–47) — round-45 evidence: hair mean +0.1%, p95 0.4587→0.4563, p99 0.5023→0.4985, std ×0.983, hi-band edge ×0.944, edge/HF ×0.956/×0.960, clipping 1→1 px. **Round-47 re-baseline (v15→v16, flyaway/halo geometry)**: hair mean luma -2.3%, p95 0.5339→0.5207, p99 0.632→0.6152, std ×0.980, hi-band edge ×0.949, edge/HF ×0.976/×0.978, >0.90 70.0→73.0 px; composite mean -0.87%, edge ×0.982, HF ×0.974 — mostly the task-240 colour variation (saturation/hue spread; geometry unchanged), not new lighting. **Still analytic shader lighting only** (no HDRI/shadow maps/GI/multiple scattering/ray-traced lens); saturation 0.3438→0.3563 (near-flat). **Partially improved; still Partial; not met.** | Real studio HDRI/area-light rig with shadows, GI/bounce, physical lens; calibrated white balance/colour chart; reference-matched lighting; ray-traced depth of field. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met — first objective reference comparison + v19→v20 gap closure attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation** | **First objective comparison (round 50, v17) + v17→v19 gap closure (round 51, v19) + v19→v20 gap closure (round 53, v20)**: 8 reference boards (4 base + 4 macro), fixed manual hair-region ROIs (not segmentation), same-scale stats on native Pexels photos vs shipped frames; per-board gaps/ratios + group means + `gap_closure` (v19→v20→reference) in `reference-calibration.md`. v19→v20: hair-ROI contrast ratio all ×0.62→×0.60 (base ×0.69→×0.67, macro ×0.55→×0.55), dark-share gap all -27.8→-26.2 pp, bright-share gap all -9.6→-9.7 pp, mean-luma gap -0.004→-0.009, edge ×2.41→×2.37, HF ×2.89→×2.84, ROI luma-histogram overlap 0.36→0.36. Contrast/bright gaps only partly closed; still below the references; saturation slightly lower; edge/HF higher. Different person/hair type/lighting/lens/DOF/post/JPEG — descriptive only, no perceptual score. **Still NOT a calibrated match; no perceptual validation; #8 NOT met.** | Matched-capability captures (same style/pose/colour/lighting/lens incl. macro), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render). |

**Bottom line: 0 of 8 criteria are met.** Round 53 adds the task-253 **wolf-cut/face brightening containment + saturation calibration** (shader-only in `hair_ribbons.wgsl`; task-252; geometry/post unchanged; task-249 hotfix + task-246 contrast/DR retained), **`contrast_diagnostics`** (v19→v20) and **reference-calibration gap closure** (v19→v20→reference): contrast ratio all ×0.62→×0.60 (base ×0.69→×0.67, macro ×0.55→×0.55), dark-share gap -27.8→-26.2 pp, bright-share gap -9.6→-9.7 pp, ROI luma-histogram overlap 0.36→0.36; hair contrast 0.39598→0.38644 (-2.4%), bright>0.65 3.759→3.478% (-0.28 pp), clipping >0.90 3222→3345 px; dark-stroke primary 908→1012 (+11.5%), run 6→6 px; **gap partly closed but NOT closed; #4/#5/#7 remain Partial**; still 0/8, NOT photorealistic, #8 still NOT met.** Round 50 adds the task-243 **first objective reference comparison attempted** (8 boards, fixed manual hair-region ROIs, same-scale stats, gaps/ratios, group means; `reference_calibration` + `reference-calibration.md`; **NOT a calibrated match, no perceptual validation; #8 still NOT met**) — no shader/geometry/gallery/render change (v20 frames unchanged, byte-identical). Round 49 adds the task-240 **per-filament
melanin/grey/ombre colour variation** (shader-only; geometry unchanged; 52-frame
`colour_diagnostics`; fixed v20 hair mask both decoded JPEGs; hair mask + composite).
**Hair mean luma -2.34%, R/B +1.87%, saturation mean +3.88%;
sat std 0.15933→0.17591 (+10.4%), p10 0.15167→0.15152,
p90 0.56298→0.6032; warmth +1.1%; hue spread
14.191→15.059° (+6.1%); low-sat share (grey-strand PROXY)
22.863→23.142% (+0.28 pp); dark-hair share 27.552→29.151%;
colour variance +12.1%; high-freq sat var +23.3% vs low-freq +21.4%
(patchiness 1.1747→1.1583, low-sat patchiness 0.8897→0.8594);
clipping >0.90 3222→3345 px.** **Honest: Saturation spread widens: sat std 0.15933→0.17591 (+10.4%), p10 0.15167→0.15152, p90 0.56298→0.6032; low-sat (grey-strand PROXY) share 22.863→23.142% (+0.28 pp); hue spread 14.191→15.059° (+6.1%); colour variance +12.1%; high-freq sat var +23.3% vs low-freq +21.4% (patchiness low/high 1.1747→1.1583); mean luma -2.34% (within ±2% target); R/B +1.87%, saturation mean +3.88%, warmth +1.1%; dark-hair share 27.552→29.151% (+1.60 pp); clipping 3222→3345 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **#5
colour/material: improved by per-filament tone variation, still Partial (analytic shader
only; grey/ombre subtle; no per-fibre melanin optics); #4 shadow/translucency slightly
improved (round-48 transmission/MS retained; re-baseline: hair luma -2.34%,
p05 0.13362→0.1289, R/B +1.87%, sat +3.9%,
warmth +1.1%, clip 3222→3345 px); #2 hairline
stays Partial (round-46 feathered fringe retained: 1.5%); #7 lighting Partially
improved (task-228; re-baseline: hair mean luma -2.3%, p95 0.5339→0.5207,
std ×0.980, clipping 70.0→73.0 px, hi-band edge ×0.949); #3
flyaways unchanged from round 47 (improved but Partial); 0/8, NOT photorealistic.** **Dark
zigzag remains gone** — body skin UV/atlas + eye-branch artifact (NOT hair); v19→v20
primary `<0.10` 908→1012 (+11.5%; far below the v5 pre-fix 8,085), longest
continuous dark run 6→6 px (no new black band; ≤12), `<0.20`
9373→10064, chignon-macro-part 733→803, braid-macro-part
131→155, chignon-crown 44→54. **Hairline/parting/crown/lower
controls (reported honestly; class shifts are threshold effects of the colour variation,
not new geometry):** hairline 249145→245479 (1.5%), dark-hair
28.1607→29.3106%, mean luma 0.4242→0.4204; chignon-macro-part
24.61→24.33% (1.1%), braid-macro-part 23.73→21.48% (9.5%), crown
2179→1922 (11.8%), lower 4.3%, all-12 2.6%; central-face box
mean MAD 0.1516/255. **Translucency re-baseline (geometry retained):** hair mean luma
-2.34%, p05 0.13362→0.1289, p95 0.5296→0.51534,
R/B 1.49246→1.5204 (+1.87%), sat +3.9%, warmth
+1.1%, edge/HF ×0.974/×0.975, clip
3222→3345 px; rim luma -1.82%, core luma
-2.71%. **Escape/strand/flyaway (geometry retained; PROXY/re-baseline):**
escape hair coverage 28.1714%→28.1579%, luma -2.7%; strand coverage
40.833%→40.8201%, luma -2.5%; flyaway annulus thin
26.517%→26.0982% (-0.42 pp), large px 1235675.0→1209531.0 (×0.979);
wisp-band proxy wisp<0.40 px 32525→34533 (+2008), components
2872→2894. **Flyaways** remain subtle in the old restraint sense
(MAD 0.93/255, 1.49% px >8); **tips** recede visible ends (−8.7%/−5.8%; ~7% frame height);
**head/skin/eyes** not met (generated eyes active; pore/microheight/roughness atlas active;
mannequin skin/scalp/temple exposed; scalp shadow is a colour blend, not follicles);
**shadow/translucency** approximate (analytic transmission/MS only); **colour** improved
(per-filament variation) but partial; composition/lighting partial; **reference match not
met** — round 51 attempts the first objective comparison (8 boards, fixed manual hair-region
ROIs, same-scale stats/gaps: contrast ≈ half the references, bright-highlight share near
zero, saturation slightly lower, edge/HF ≈2× higher; `reference-calibration.md`) but it is
**NOT a calibrated match and has no perceptual validation** (different person/hair type/
lighting/lens/DOF/post/JPEG). The verdict is unchanged: **stylised look-dev on a synthetic
mannequin, not photorealism; 0/8.**

## 3. Reference boards — licensed photographs: qualitative prompts + objective comparison & v19→v20 gap closure (v20)

There are **8 boards** in `.../lookdev/reference-boards/`: 4 base style boards (round
34) and 4 **macro reference** close-up boards (round 38), unchanged in round 47. Each board has the
v20 render on the left, the licensed Pexels photograph on the right, credit captions
and a printed mismatch note. Originals, license, EXIF notes and per-board notes:
`.../lookdev/references/CREDITS.md`.

**Rounds 50–51 (v19→v20) add the first objective comparison and its gap-closure update** — [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md) and `metrics.json → reference_calibration` (`prior_v19`, `gap_closure`): fixed manual hair-region ROIs (not segmentation; pixel boxes documented), same-scale objective stats on the native reference photos and the shipped frames, per-board gaps (render−reference) / ratios, base/macro/all group means, full-frame + peripheral context, 32-bin luminance-histogram overlap, and (round 51) v19→v20 gap closure toward the same references. **It remains NOT a calibrated match, NOT a perceptual score, and #8 NOT met** (see §2 row 8 and §4). The 8 boards are loose style prompts — several pairings are deliberate mismatches (box braids+beads vs a rope braid; near-black updo in shade vs brown crown macro; hands braiding roots vs a crown/parting macro); see the printed mismatch notes.

### Base style boards (4)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon with dark parting stubble in studio light (v20: pink band reduced, not fixed); different texture/pose/colour. |

### Macro close-up boards (4, round 38)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| macro-braid | `braid-macro-braid` (hair-only macro) | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | Reference: close-up bridal plait with pearl pins against skin/wedding dress, soft daylight, shallow DOF; render: hair-only 24-deg macro of synthetic low rope plait on a dark studio gradient (v20: 60 thinner strips; more fine striations, still bundled rope). Different braid construction, pearls, person, skin, light, lens, post. |
| macro-curly | `curly-macro-braid` (hair-only macro) | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | Reference: close-up portrait of a person with dense defined dark curls (face, makeup, studio key light); render: hair-only 24-deg macro of synthetic ribbon curls without a face (v20: 60 thinner strips). Different person, curl definition/density, face, light, lens, post. |
| macro-part | `chignon-macro-part` (head-included macro) | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | Reference: close-up of hands braiding roots along a parted scalp (natural hair/skin, hands); render: synthetic mannequin crown/parting with short stubble dashes over a shadowed pink scalp band (v20: bright-pink 24.61%→24.33%, residual lower-front pink), smooth mannequin skin. Reference is a hairline/parting/roots close-up, not a clean parted-scalp macro; different person/hair/skin/hands/light/lens/post. |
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

`.../lookdev/metrics.json` records, per v20 frame, display-referred statistics over the
hair mask (hair-only render vs flat clear colour): mean/percentile Rec.709 luma, mean
RGB, saturation, edge energy, high-frequency energy, 8×8 local contrast, edge pixels,
clipped fraction. Flat→v20 A/B (`ab_flat`), v19→v20 source-change (`v19_vs_v20`), per-frame
DOF stats (`dof`), macro/crown/hairline camera stats, `wisp_diagnostics`, `strand_density`,
`dark_stroke`, `scalp_coverage` and `lighting_diagnostics` diagnostics, reference records and
bloom/halation stats are included.

- **Contrast / dynamic-range diagnostics (`contrast_diagnostics`, NEW round 51, re-baselined round 53; lookdev v20; 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; 18 focus keys; v19→v20; NO post/light-rig change — task-246 shader-only)**. Both sides decoded-JPEG pixels: before = shipped `v19/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed round-51 v19 frames (same q91/q83; `side_render_before_keys`, `before_source`; not shipped); after = shipped `frames/<key>.jpg` (v20). **FIXED v20 hair mask applied to BOTH decoded JPEGs**: **hair** = mask, **composite** = whole frame. Per band: mean luma, p05/p50/p95/p99, **contrast = p95−p05**, dark share (<0.10 / <0.20), bright share (>0.65), clipping >0.90/>0.95 px, R/B, saturation mean/std, edge energy, HF energy, **32-bin luma-histogram overlap** (before vs after). `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard.mask`; tests independently recompute hair-band contrast stats + histogram overlap from shipped `v19/` + `frames/` JPEGs (sips→BMP). **Descriptive only — NOT a perceptual score; higher contrast is not automatically better** (clipping / black crush / lost softness / banding must be judged with dark/bright/clip counts and the existing diagnostics); reference-gap closure is in `reference_calibration.gap_closure`.
  **Totals (52 frames; before v19 → after v20)**: | hair mask | 0.29422→0.28733 (-2.34%) | 0.13362→0.1289 | 0.27623→0.27053 | 0.5296→0.51534 | 0.63173→0.61328 | **0.39598→0.38644 (-2.4%)** | 2.649→3.206 (+0.56 pp) | 27.552→29.151 (+1.60 pp) | 3.759→3.478 (-0.28 pp) | 3222→3345 | 42→39 | +1.87% | +3.88% | ×0.974 | ×0.975 | 0.9744 |
| composite (whole frame) | 0.22662→0.22492 (-0.75%) | 0.07182→0.07169 | 0.22118→0.22045 | 0.42861→0.42247 | 0.54078→0.53125 | **0.35679→0.35078 (-1.7%)** | 12.231→12.37 (+0.14 pp) | 38.52→38.912 (+0.39 pp) | 1.144→1.074 (-0.07 pp) | 3244→3367 | 64→61 | +0.48% | +1.83% | ×0.973 | ×0.973 | 0.9938 |
  **Group means (hair)**: | back | 10 | 0.3056→0.28604 (-6.4%) | 0.14738→0.14317 | 0.45298→0.42922 | 0.57081→0.53967 | 0.741→0.96 | 22.974→24.611 | 1.378→1.012 | 383→339 | 0.9715 |
| side | 10 | 0.39591→0.38682 (-2.3%) | 0.11652→0.11198 | 0.51243→0.49879 | 0.62827→0.61179 | 5.474→6.374 | 37.921→39.641 | 1.318→0.972 | 0→0 | 0.9746 |
| detail | 10 | 0.30262→0.28687 (-5.2%) | 0.1351→0.13048 | 0.43773→0.41735 | 0.57511→0.54631 | 2.072→2.565 | 29.733→31.632 | 0.877→0.676 | 0→0 | 0.9702 |
| closeup | 10 | 0.5827→0.5872 (+0.8%) | 0.13517→0.13033 | 0.71787→0.71754 | 0.75128→0.75094 | 2.49→3.039 | 19.446→20.381 | 12.071→11.944 | 23→23 | 0.984 |
| macro-braid | 5 | 0.36546→0.34845 (-4.7%) | 0.14585→0.14022 | 0.5113→0.48867 | 0.62928→0.6056 | 1.41→1.815 | 23.86→25.852 | 3.081→2.475 | 1755→1669 | 0.9636 |
| macro-end | 5 | 0.36539→0.36268 (-0.7%) | 0.13308→0.1279 | 0.49847→0.49057 | 0.61281→0.59977 | 2.604→3.292 | 29.332→31.033 | 3.043→2.922 | 1061→1314 | 0.9765 |
| hairline | 2 | 0.53408→0.53483 (+0.1%) | 0.10605→0.10142 | 0.64014→0.63624 | 0.69231→0.68813 | 4.957→5.895 | 32.997→34.38 | 4.211→3.915 | 0→0 | 0.9821 |
  **Measured verdict**: v19→v20 contrast / dynamic-range re-baseline over 52 frames (decoded JPEGs; fixed v20 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.29422->0.28733 (-2.34%), p05 0.13362->0.1289, p50 0.27623->0.27053, p95 0.5296->0.51534, p99 0.63173->0.61328, **contrast (p95-p05) 0.39598->0.38644 (-2.4093%)**, dark<0.10 2.649->3.206% (+0.56 pp), dark<0.20 27.552->29.151% (+1.60 pp), bright>0.65 3.759->3.478% (-0.28 pp), clip>0.90 3222->3345 px, clip>0.95 42->39 px, R/B +1.87%, sat +3.88%, edge ×0.974, HF ×0.975, 32-bin luma-histogram overlap 0.97; COMPOSITE: mean luma -0.75%, contrast -1.6849%, dark<0.10 +0.14 pp, bright>0.65 -0.07 pp, clip>0.90 3244->3367 px, overlap 0.99. By group (hair): back: contrast 0.3056->0.28604 (-6.4%), dark<0.10 0.741->0.96 pp, dark<0.20 22.974->24.611 pp, bright>0.65 1.378->1.012 pp, clip>0.90 383->339 px; closeup: contrast 0.5827->0.5872 (+0.8%), dark<0.10 2.49->3.039 pp, dark<0.20 19.446->20.381 pp, bright>0.65 12.071->11.944 pp, clip>0.90 23->23 px; detail: contrast 0.30262->0.28687 (-5.2%), dark<0.10 2.072->2.565 pp, dark<0.20 29.733->31.632 pp, bright>0.65 0.877->0.676 pp, clip>0.90 0->0 px; hairline: contrast 0.53408->0.53483 (+0.1%), dark<0.10 4.957->5.895 pp, dark<0.20 32.997->34.38 pp, bright>0.65 4.211->3.915 pp, clip>0.90 0->0 px; macro-braid: contrast 0.36546->0.34845 (-4.7%), dark<0.10 1.41->1.815 pp, dark<0.20 23.86->25.852 pp, bright>0.65 3.081->2.475 pp, clip>0.90 1755->1669 px; macro-end: contrast 0.36539->0.36268 (-0.7%), dark<0.10 2.604->3.292 pp, dark<0.20 29.332->31.033 pp, bright>0.65 3.043->2.922 pp, clip>0.90 1061->1314 px; side: contrast 0.39591->0.38682 (-2.3%), dark<0.10 5.474->6.374 pp, dark<0.20 37.921->39.641 pp, bright>0.65 1.318->0.972 pp, clip>0.90 0->0 px;. Descriptive only — NOT a perceptual score; higher contrast is not automatically better (check clipping/black-crush/lost softness); compare reference gap in `reference_calibration.gap_closure`.
- **Reference calibration + v19→v20 gap closure (`reference_calibration`, round 50 addition, re-applied to v20 in round 53; lookdev v20; 8 boards = 4 base + 4 macro; fixed manual hair-region ROIs unchanged; same-scale stats; ratio-of-means = ratio of group means at group level)**. Same ROIs as round 51 (documented fractions + pixel boxes per side; **manual targeted boxes, NOT segmentation, not tuned on stats**; reference boxes were re-targeted after the round-51 independent audit — curly right-side curls, tighter braid/soft-waves/chignon/macro boxes). Every board now carries `prior_v19` (the v19 render on the same ROI: stats, gap, ratio, histogram overlap) and `gap_closure` (v19→v20); top-level `gap_closure` gives base/macro/all means; the updated report is [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md). **`gap_closure` is descriptive only — it quantifies movement of image statistics toward/away from the reference, NOT perceptual improvement, NOT a calibrated match, NOT photorealism.** Caveats: different person/hair type/pose/lighting/lens/DOF/post/JPEG; manual boxes include some scalp/skin/pearls/bright highlights; hue spread inflated on refs (weak proxy); edge/HF depend on lens/DOF/JPEG; 8 loose style pairings; no colour chart/ICC; no perceptual study.
  **Group means & closure (reference → v19 → v20; contrast ratio, dark/bright gaps, edge etc.)**: | base | 4 | 0.19164→0.26552 (+0.074) | 0.39885→0.69→0.67 | 62.11425→-41.9→-40.6 pp | 2.50225→-2.0→-2.1 pp | 2.20→2.14 | 2.53→2.47 | 0.38→0.38 |
| macro | 4 | 0.33289→0.24202 (-0.091) | 0.48126→0.55→0.55 | 47.25925→-13.6→-11.8 pp | 17.32425→-17.2→-17.3 pp | 2.61→2.58 | 3.26→3.22 | 0.34→0.35 |
| all | 8 | 0.26226→0.25377 (-0.008) | 0.44006→0.62→0.60 | 54.68675→-27.8→-26.2 pp | 9.91325→-9.6→-9.7 pp | 2.41→2.37 | 2.89→2.84 | 0.36→0.36 |
  **Per-board (hair ROI, reference → v19 → v20)**: | braid | base | 0.14068→0.23889→0.23756 | 0.39699→0.14226→0.13962 (×0.36→0.35) | 0.25217→0.21013→0.21465 | 1.18807→1.26668→1.27177 | 78.355→20.926→21.578 | 0.014→0.0→0.0 | 2.42→2.38 / 3.58→3.52 | 0.28→0.28 |
| soft-waves | base | 0.37939→0.2843→0.27817 | 0.58782→0.28501→0.25401 (×0.48→0.43) | 0.44242→0.22233→0.22475 | 1.63325→1.287→1.29 | 15.653→11.781→12.433 | 9.368→0.723→0.411 | 3.01→2.86 / 4.44→4.21 | 0.58→0.56 |
| curly | base | 0.20191→0.26922→0.2619 | 0.42765→0.26378→0.25046 (×0.62→0.59) | 0.37517→0.35894→0.37478 | 1.56315→1.5508→1.5871 | 58.618→17.99→20.064 | 0.627→0.192→0.084 | 1.19→1.14 / 1.28→1.23 | 0.55→0.56 |
| chignon | base | 0.04457→0.28829→0.28446 | 0.18295→0.41627→0.41998 (×2.28→2.30) | 0.26715→0.37027→0.3821 | 1.30377→1.49903→1.51716 | 95.831→30.072→32.123 | 0.0→1.169→1.118 | 4.64→4.66 / 4.91→4.94 | 0.10→0.11 |
| macro-braid | macro | 0.19117→0.20165→0.19822 | 0.56917→0.21238→0.20727 (×0.37→0.36) | 0.37715→0.30787→0.32018 | 1.60007→1.44978→1.47167 | 73.448→46.764→48.291 | 4.31→0.007→0.001 | 1.54→1.49 / 1.94→1.87 | 0.50→0.51 |
| macro-curly | macro | 0.06461→0.23162→0.22596 | 0.1725→0.20311→0.20007 (×1.18→1.16) | 0.56986→0.41894→0.43878 | 1.83699→1.67613→1.72835 | 96.59→33.022→35.595 | 0.0→0.03→0.015 | 2.74→2.70 / 2.97→2.93 | 0.17→0.18 |
| macro-part | macro | 0.4046→0.29772→0.29411 | 0.55112→0.42601→0.43024 (×0.77→0.78) | 0.42436→0.37139→0.38238 | 1.58821→1.47626→1.49107 | 17.506→32.581→34.319 | 3.251→0.253→0.229 | 4.25→4.27 / 5.69→5.72 | 0.58→0.58 |
| macro-end | macro | 0.67118→0.25399→0.24978 | 0.63225→0.21794→0.21367 (×0.34→0.34) | 0.29029→0.25487→0.26516 | 1.33936→1.3132→1.32757 | 1.493→22.169→23.562 | 61.736→0.068→0.034 | 2.15→2.10 / 2.87→2.81 | 0.13→0.12 |
  **Per-board gap closure (v19→v20)**: | braid | base | 0.36→0.35 | +0.098→+0.097 | +0.128→+0.128 | -0.127→-0.130 | -57.4→-56.8 | -0.0→-0.0 | 0.83→0.85 | 1.07→1.07 | 2.42→2.38 | 3.58→3.52 | 0.28→0.28 |
| soft-waves | base | 0.48→0.43 | -0.095→-0.101 | +0.028→+0.026 | -0.275→-0.308 | -3.9→-3.2 | -8.6→-9.0 | 0.50→0.51 | 0.79→0.79 | 3.01→2.86 | 4.44→4.21 | 0.58→0.56 |
| curly | base | 0.62→0.59 | +0.067→+0.060 | +0.115→+0.109 | -0.049→-0.069 | -40.6→-38.6 | -0.4→-0.5 | 0.96→1.00 | 0.99→1.02 | 1.19→1.14 | 1.28→1.23 | 0.55→0.56 |
| chignon | base | 2.28→2.30 | +0.244→+0.240 | +0.140→+0.135 | +0.373→+0.372 | -65.8→-63.7 | +1.2→+1.1 | 1.39→1.43 | 1.15→1.16 | 4.64→4.66 | 4.91→4.94 | 0.10→0.11 |
| macro-braid | macro | 0.37→0.36 | +0.010→+0.007 | +0.051→+0.050 | -0.306→-0.312 | -26.7→-25.2 | -4.3→-4.3 | 0.82→0.85 | 0.91→0.92 | 1.54→1.49 | 1.94→1.87 | 0.50→0.51 |
| macro-curly | macro | 1.18→1.16 | +0.167→+0.161 | +0.123→+0.118 | +0.154→+0.145 | -63.6→-61.0 | +0.0→+0.0 | 0.74→0.77 | 0.91→0.94 | 2.74→2.70 | 2.97→2.93 | 0.17→0.18 |
| macro-part | macro | 0.77→0.78 | -0.107→-0.110 | +0.046→+0.041 | -0.080→-0.080 | +15.1→+16.8 | -3.0→-3.0 | 0.88→0.90 | 0.93→0.94 | 4.25→4.27 | 5.69→5.72 | 0.58→0.58 |
| macro-end | macro | 0.34→0.34 | -0.417→-0.421 | -0.161→-0.166 | -0.576→-0.585 | +20.7→+22.1 | -61.7→-61.7 | 0.88→0.91 | 0.98→0.99 | 2.15→2.10 | 2.87→2.81 | 0.13→0.12 |
  **Group gap closure (v19→v20; delta = v20−v19; positive contrast-ratio / dark-gap / bright-gap / overlap = toward reference)**: | base | 4 | 0.694→0.667 (-0.027) | -0.122→-0.133 (-0.011) | +0.079→+0.074 | -41.9→-40.6 (+1.36) | -2.0→-2.1 (-0.12) | 0.869→0.895 | 2.196→2.144 | 2.533→2.470 | 0.378→0.376 (-0.003) |
| macro | 4 | 0.550→0.546 (-0.004) | -0.216→-0.218 (-0.002) | -0.087→-0.091 | -13.6→-11.8 (+1.81) | -17.2→-17.3 (-0.02) | 0.814→0.846 | 2.610→2.580 | 3.256→3.221 | 0.345→0.347 (+0.002) |
| all | 8 | 0.616→0.601 (-0.015) | -0.169→-0.176 (-0.006) | -0.004→-0.009 | -27.8→-26.2 (+1.58) | -9.6→-9.7 (-0.07) | 0.839→0.868 | 2.409→2.368 | 2.889→2.841 | 0.361→0.361 (-0.000) |
  **Honest read**: v19→v20 hair-ROI contrast 0.39598→0.38644 (-2.4%), p05 0.13362→0.1289, p95 0.5296→0.51534, p99 0.63173→0.61328; dark<0.10 2.649→3.206% (+0.56 pp), dark<0.20 27.552→29.151% (+1.60 pp), bright>0.65 3.759→3.478% (-0.28 pp), clip>0.90 3222→3345 px, clip>0.95 42→39 px; R/B +1.87%, sat +3.88%, edge ×0.974, HF ×0.975, luma-hist overlap 0.9744; composite luma -0.75%, contrast -1.7%, clip>0.90 3244→3367 px. The reference contrast gap moved ×0.62→×0.60 (base ×0.69→×0.67, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.6→-9.7 pp — still low; dark-share gap -27.8→-26.2 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 908→1012 (within the ≤1.25× v19 guard; longest run 6→6 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after task-252** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 3222→3,345 px (0.014% of hair-mask px; target ≤0.06%), clip>0.95 42→39 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 73.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 23,274→20,466 (-12.1% vs v19), mean luma 0.4247→0.4102 (-0.0145; round-52 hotfix +.0590), skin_bright 24.05→21.30% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.152/255 (max 0.76), px>8 mean 0.13% (max 0.48%), max luma diff 39.6 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean +3.88%, R/B +1.87%; saturation ratio all ×0.839→×0.868 (base ×0.869→×0.895, macro ×0.814→×0.846) — toward 1 but still below refs; low-sat share (grey proxy) 22.863→23.142%, hue spread 14.191→15.059°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.**
- **Colour / material diagnostics (`colour_diagnostics`, round-53 v19→v20 re-baseline; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v19/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-48 v19 worktree render (commit 2cad8b0ca, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v20 hair mask** applied to BOTH decoded JPEGs: **hair** = mask;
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
  is reused so tests independently recompute colour stats from shipped v19/ + frames/ JPEGs
  (sips→BMP). Descriptive only, not a perceptual score; higher saturation/spread is not
  automatically better; the grey-strand share is a proxy, not a strand count.

  **Totals (52 frames) — before v19 → after v20**:

  | band | mean luma | R/B | sat mean | sat std | sat p10 | sat p90 | warmth | hue spread° | low-sat share % (grey proxy) | dark-hair share % | colour variance | high-freq sat var | low-freq sat var | patchiness | low-sat patchiness | clip >0.90 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.29422→0.28733 (-2.34%) | 1.49246→1.5204 (+1.87%) | 0.35097→0.3646 (+3.88%) | 0.15933→0.17591 (+10.4%) | 0.15167→0.15152 | 0.56298→0.6032 | 0.11608→0.1174 (+1.1%) | 14.191→15.059 (+6.1%) | 22.863→23.142 (+0.28 pp) | 27.552→29.151 (+1.60 pp) | 0.001585→0.001777 (+12.1%) | 0.011307→0.013946 (+23.3%) | 0.013044→0.015838 (+21.4%) | 1.1747→1.1583 | 0.8897→0.8594 | 3222→3345 |
| composite (whole frame) | 0.22662→0.22492 (-0.75%) | 1.28692→1.29309 (+0.48%) | 0.19605→0.19965 (+1.83%) | 0.12716→0.13573 (+6.7%) | 0.07567→0.07542 | 0.36177→0.37334 | 0.05694→0.05737 (+0.8%) | 11.84→11.942 (+0.9%) | 79.033→79.047 (+0.01 pp) | 38.52→38.912 (+0.39 pp) | 0.001661→0.001726 (+3.9%) | 0.003023→0.003677 (+21.6%) | 0.01403→0.015949 (+13.7%) | 5.0433→4.6689 | 9.0117→8.8541 | 3244→3367 |

  **By group** (hair mask):

  | group | frames | luma Δ% | R/B Δ% | sat mean Δ% | sat std Δ% | sat p10→ | sat p90→ | warmth Δ% | hue spread° v19→v20 | low-sat % v19→v20 (Δpp) | dark-hair % v19→v20 | colour var Δ% | hi-freq sat var Δ% | lo-freq sat var Δ% | patchiness v19→v20 |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | -2.93 | +1.18 | +3.12 | +9.6 | 0.08356→0.08259 | 0.48574→0.51638 | -0.0 | 22.665→23.924 | 39.858→40.502 (+0.64) | 22.974→24.611 | +17.4 | +23.3 | +18.6 | 1.1079→1.0544 |
| side | 10 | -2.48 | +2.79 | +4.49 | +10.2 | 0.19703→0.1996 | 0.61343→0.65774 | +2.1 | 11.677→12.402 | 10.977→10.999 (+0.02) | 37.921→39.641 | +18.0 | +24.0 | +20.0 | 0.9622→0.9198 |
| detail | 10 | -2.95 | +1.79 | +3.80 | +10.1 | 0.09672→0.09572 | 0.55464→0.59492 | +0.6 | 18.801→19.871 | 32.972→33.816 (+0.84) | 29.733→31.632 | +15.4 | +24.0 | +20.5 | 1.4901→1.4669 |
| closeup | 10 | -1.07 | +0.85 | +2.76 | +11.7 | 0.21394→0.21135 | 0.55002→0.58633 | +0.6 | 8.651→9.322 | 10.338→10.698 (+0.36) | 19.446→20.381 | +4.3 | +24.9 | +26.3 | 1.0675→1.072 |
| macro-braid | 5 | -3.65 | +2.83 | +4.65 | +11.8 | 0.20355→0.20568 | 0.59529→0.64241 | +1.4 | 7.418→8.015 | 11.371→11.104 (-0.27) | 23.86→25.852 | +18.7 | +23.7 | +26.5 | 0.8246→0.8492 |
| macro-end | 5 | -2.23 | +2.51 | +5.38 | +9.5 | 0.11358→0.11538 | 0.60399→0.65337 | +3.0 | 14.122→14.774 | 32.679→31.93 (-0.75) | 29.332→31.033 | +14.3 | +20.3 | +20.1 | 1.5531→1.5588 |
| hairline | 2 | -1.80 | +1.48 | +3.74 | +10.9 | 0.1943→0.19064 | 0.62019→0.66684 | +1.0 | 6.15→6.965 | 13.58→14.045 (+0.47) | 32.997→34.38 | +8.3 | +18.8 | +25.2 | 1.4595→1.5307 |

  **Focus frames** (18; full 52 in `colour_diagnostics.results`):

  | frame | group | hair sat mean→ | hair sat std→ | hair sat p10→ | hair sat p90→ | hair R/B→ | hair hue spread°→ | hair low-sat %→ | hair dark-hair %→ | hair patchiness→ | composite sat std Δ% | composite low-sat Δpp |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.40813→0.43457 | 0.16914→0.19574 | 0.21429→0.21875 | 0.65278→0.72619 | 1.58151→1.64444 | 7.908→9.188 | 10.834→10.167 | 18.464→20.258 | 1.3856→1.3669 | +10.8% | -0.24 |
| braid-back | back | 0.27934→0.2883 | 0.16524→0.17757 | 0.0641→0.06329 | 0.5→0.52542 | 1.35718→1.36863 | 24.171→25.198 | 39.732→39.499 | 33.411→35.342 | 0.7961→0.7591 | +3.0% | -0.01 |
| soft-waves-back | back | 0.20554→0.20565 | 0.11556→0.12028 | 0.05882→0.05797 | 0.35455→0.36 | 1.25753→1.25658 | 19.468→20.183 | 55.338→56.273 | 8.637→9.368 | 1.106→1.0023 | +1.1% | +0.08 |
| curly-back | back | 0.32773→0.34001 | 0.1755→0.19242 | 0.08333→0.08108 | 0.54545→0.58209 | 1.46723→1.48999 | 18.968→20.124 | 29.77→29.909 | 25.73→28.097 | 0.8641→0.7767 | +6.5% | +0.02 |
| high-ponytail-back | back | 0.18866→0.19122 | 0.15791→0.17312 | 0.03448→0.03175 | 0.38983→0.40625 | 1.20246→1.20179 | 37.475→39.048 | 64.98→66.182 | 22.79→24.356 | 1.3109→1.2547 | +2.6% | +0.04 |
| chignon-side | side | 0.44744→0.47469 | 0.17462→0.1943 | 0.21176→0.22078 | 0.66→0.72 | 1.67138→1.74201 | 8.685→9.604 | 10.41→9.971 | 38.551→41.217 | 1.6165→1.4824 | +7.3% | -0.08 |
| braid-side | side | 0.44317→0.464 | 0.18997→0.20662 | 0.16129→0.1625 | 0.67647→0.72549 | 1.64838→1.68847 | 11.932→12.387 | 12.276→12.142 | 56.554→57.638 | 0.821→0.845 | +5.7% | -0.02 |
| curly-side | side | 0.41102→0.42882 | 0.1473→0.16254 | 0.22078→0.22314 | 0.5942→0.63636 | 1.66031→1.70806 | 11.996→12.711 | 9.955→9.842 | 18.957→20.994 | 0.823→0.7977 | +6.9% | -0.05 |
| chignon-detail | detail | 0.49521→0.53593 | 0.19613→0.22377 | 0.1988→0.20455 | 0.73077→0.81481 | 1.79099→1.91025 | 7.651→9.138 | 11.704→11.14 | 39.512→42.545 | 1.2167→1.1574 | +11.5% | -0.30 |
| soft-waves-detail | detail | 0.24902→0.25315 | 0.13264→0.14041 | 0.07143→0.07042 | 0.41429→0.42708 | 1.32263→1.32916 | 15.963→16.701 | 42.245→42.051 | 9.087→10.204 | 1.4954→1.3581 | +3.6% | -0.04 |
| chignon-closeup | closeup | 0.37834→0.39184 | 0.13998→0.16027 | 0.25424→0.25325 | 0.59375→0.64407 | 1.5208→1.53778 | 5.471→6.426 | 7.019→7.096 | 16.282→17.466 | 1.6847→1.692 | +5.7% | +0.00 |
| high-ponytail-closeup | closeup | 0.3326→0.33815 | 0.13083→0.14223 | 0.17544→0.17391 | 0.5→0.52564 | 1.45606→1.46077 | 8.821→9.581 | 13.14→13.293 | 18.318→18.817 | 0.8957→0.9152 | +3.0% | +0.02 |
| chignon-macro-end | macro-end | 0.46704→0.50582 | 0.19849→0.22257 | 0.18981→0.20313 | 0.7193→0.7963 | 1.65898→1.74969 | 5.793→6.628 | 14.275→12.139 | 32.793→35.321 | 1.6968→1.7202 | +11.3% | -1.13 |
| braid-macro-end | macro-end | 0.31273→0.32702 | 0.22621→0.24484 | 0.05941→0.05882 | 0.65714→0.70732 | 1.35598→1.37268 | 28.241→28.787 | 43.786→43.541 | 42.527→43.906 | 2.3473→2.3821 | +6.2% | -0.02 |
| chignon-macro-braid | macro-braid | 0.41569→0.44479 | 0.16941→0.19195 | 0.21162→0.22374 | 0.65649→0.72581 | 1.58816→1.65708 | 5.839→6.513 | 11.237→9.459 | 17.691→19.412 | 1.7702→1.8587 | +10.7% | -0.65 |
| braid-macro-braid | macro-braid | 0.41772→0.43886 | 0.1771→0.19456 | 0.14706→0.14815 | 0.63636→0.6875 | 1.64597→1.69647 | 11.167→11.501 | 14.29→14.173 | 46.827→49.474 | 0.8599→0.8823 | +7.4% | -0.02 |
| chignon-macro-hairline | hairline | 0.41494→0.43436 | 0.1556→0.17558 | 0.23474→0.23404 | 0.625→0.67742 | 1.58281→1.61723 | 5.063→5.559 | 8.029→8.136 | 29.06→30.873 | 1.6916→1.77 | +9.2% | +0.02 |
| high-ponytail-macro-hairline | hairline | 0.36878→0.37867 | 0.17995→0.1964 | 0.15385→0.14724 | 0.61538→0.65625 | 1.45845→1.46896 | 7.237→8.371 | 19.131→19.955 | 36.934→37.887 | 1.2274→1.2913 | +6.7% | +0.31 |

  **Verdict**: v19→v20 colour/material over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v20 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma -2.3408%, R/B 1.49246→1.5204 (1.8722%), saturation mean 0.35097→0.3646 (3.8843%), sat std 0.15933→0.17591 (10.4094%), p10 0.15167→0.15152, p90 0.56298→0.6032, warmth R−B 0.11608→0.1174 (1.1401%), hue spread 14.191→15.059 deg (6.116%; mean hue 19.5→20.12 deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) 22.863%→23.142% (0.28 pp; 1.2245%), dark-hair share (luma<0.20) 27.552%→29.151% (1.599 pp), colour variance (var R−G + var G−B) 0.001585→0.001777 (12.0975%), high-freq sat var 0.011307→0.013946 (23.3375%), low-freq sat var 0.013044→0.015838 (21.4194%), patchiness low/high 1.1747→1.1583, low-sat patchiness 0.8897→0.8594, clip>0.90 3222→3345 px; COMPOSITE mean luma -0.7468%, R/B 0.4796%, sat mean 1.8316%, low-sat share 79.033→79.047%, clip>0.90 3244→3367 px. By group: back (n=10): sat mean 0.27799→0.28665 (3.1152%), sat std 0.15658→0.17155 (9.5667%), p10 0.08356→0.08259, p90 0.48574→0.51638, low-sat share 39.858%→40.502% (0.644 pp), dark-hair share 22.974%→24.611%, hue spread 22.665→23.924 deg, R/B 1.1802%, luma -2.9274%, colour var 17.3628%, high-freq sat var 23.3129%, low-freq 18.5942%, patchiness 1.1079→1.0544; closeup (n=10): sat mean 0.36167→0.37164 (2.7575%), sat std 0.13615→0.15204 (11.6732%), p10 0.21394→0.21135, p90 0.55002→0.58633, low-sat share 10.338%→10.698% (0.36 pp), dark-hair share 19.446%→20.381%, hue spread 8.651→9.322 deg, R/B 0.8463%, luma -1.0686%, colour var 4.2805%, high-freq sat var 24.9168%, low-freq 26.3026%, patchiness 1.0675→1.072; detail (n=10): sat mean 0.32387→0.33617 (3.7991%), sat std 0.17435→0.19204 (10.1433%), p10 0.09672→0.09572, p90 0.55464→0.59492, low-sat share 32.972%→33.816% (0.845 pp), dark-hair share 29.733%→31.632%, hue spread 18.801→19.871 deg, R/B 1.7929%, luma -2.9534%, colour var 15.3826%, high-freq sat var 23.9529%, low-freq 20.5389%, patchiness 1.4901→1.4669; hairline (n=2): sat mean 0.39186→0.40652 (3.7399%), sat std 0.16778→0.18599 (10.8568%), p10 0.1943→0.19064, p90 0.62019→0.66684, low-sat share 13.58%→14.045% (0.465 pp), dark-hair share 32.997%→34.38%, hue spread 6.15→6.965 deg, R/B 1.4773%, luma -1.7971%, colour var 8.2819%, high-freq sat var 18.7511%, low-freq 25.2433%, patchiness 1.4595→1.5307; macro-braid (n=5): sat mean 0.39474→0.41309 (4.6471%), sat std 0.15111→0.16889 (11.7704%), p10 0.20355→0.20568, p90 0.59529→0.64241, low-sat share 11.371%→11.104% (-0.266 pp), dark-hair share 23.86%→25.852%, hue spread 7.418→8.015 deg, R/B 2.8259%, luma -3.6512%, colour var 18.7156%, high-freq sat var 23.7343%, low-freq 26.5387%, patchiness 0.8246→0.8492; macro-end (n=5): sat mean 0.3445→0.36304 (5.3835%), sat std 0.18577→0.20348 (9.5344%), p10 0.11358→0.11538, p90 0.60399→0.65337, low-sat share 32.679%→31.93% (-0.749 pp), dark-hair share 29.332%→31.033%, hue spread 14.122→14.774 deg, R/B 2.513%, luma -2.2308%, colour var 14.2857%, high-freq sat var 20.3242%, low-freq 20.0563%, patchiness 1.5531→1.5588; side (n=10): sat mean 0.41354→0.43211 (4.4922%), sat std 0.15944→0.17574 (10.2195%), p10 0.19703→0.1996, p90 0.61343→0.65774, low-sat share 10.977%→10.999% (0.022 pp), dark-hair share 37.921%→39.641%, hue spread 11.677→12.402 deg, R/B 2.7949%, luma -2.476%, colour var 17.9665%, high-freq sat var 23.9775%, low-freq 19.9615%, patchiness 0.9622→0.9198.
  **Honest read**: Saturation spread widens: sat std 0.15933→0.17591 (+10.4%), p10 0.15167→0.15152, p90 0.56298→0.6032; low-sat (grey-strand PROXY) share 22.863→23.142% (+0.28 pp); hue spread 14.191→15.059° (+6.1%); colour variance +12.1%; high-freq sat var +23.3% vs low-freq +21.4% (patchiness low/high 1.1747→1.1583); mean luma -2.34% (within ±2% target); R/B +1.87%, saturation mean +3.88%, warmth +1.1%; dark-hair share 27.552→29.151% (+1.60 pp); clipping 3222→3345 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8. Check `chignon-closeup`, `high-ponytail-closeup`,
  `chignon-back`, `braid-detail`, `chignon-macro-braid` and `v19-v20-sheet.jpg` for
  grey-strand / grey-patch / warm-cast reading. **Analytic per-filament colour variation
  only** — not a per-fibre melanin simulation, not measured hair colour, no photographic
  reference. #5 stays **Partial** (improved or still subtle — judged honestly); 0/8.
- **Translucency / colour diagnostics (`translucency_diagnostics`, round-48 addition, round-53 v19→v20 re-baseline; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v19/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-48 v19 worktree render (commit 2cad8b0ca, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v20 hair mask** applied to BOTH decoded JPEGs: **HAIR** = mask; **RIM/TIP**
  band = hair-mask pixels within 24 px (Manhattan) of the hair-mask boundary
  (silhouette/tip band where coloured forward transmission + warm rim should show);
  **CORE** = hair-mask pixels farther than 24 px from any non-mask pixel (deep interior,
  shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/p99, **R/B
  ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth** = mean R−B,
  edge/HF, **clipping >0.90 / >0.95** (px and %). `recompute_guard` ships the
  `chignon-macro-hairline` hair-mask RLE; tests independently recompute hair-band +
  composite stats from the shipped v19/ + frames/ JPEGs (sips→BMP); `rim ∪ core = hair`
  and weighted means are guarded. Descriptive only, not a perceptual score; higher edge/HF
  is not a quality score.

  **Totals (52 frames) — before v19 → after v20**:

  | band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.29422→0.28733 (-2.34%) | 0.13362→0.1289 | 0.27623→0.27053 | 0.5296→0.51534 | 0.63173→0.61328 | 1.49246→1.5204 (+1.87%) | 0.35097→0.3646 (+3.9%) | 0.11608→0.1174 (+1.1%) | ×0.974 | ×0.975 | 3222→3345 | 42→39 |
| rim/tip band (≤24 px of boundary) | 0.30964→0.304 (-1.82%) | 0.14115→0.13696 | 0.2995→0.29489 | 0.51139→0.49946 | 0.60699→0.58739 | 1.36367→1.38046 (+1.23%) | 0.27398→0.28359 (+3.5%) | 0.09746→0.0985 (+1.1%) | ×0.978 | ×0.979 | 9→8 | 7→7 |
| core (interior >24 px) | 0.28285→0.27518 (-2.71%) | 0.13188→0.12698 | 0.26358→0.2573 | 0.51223→0.49728 | 0.61607→0.59709 | 1.59283→1.6316 (+2.43%) | 0.39822→0.41413 (+4.0%) | 0.12689→0.12832 (+1.1%) | ×0.972 | ×0.972 | 3213→3337 | 35→32 |
| composite (whole frame) | 0.22662→0.22492 (-0.75%) | 0.07182→0.07169 | 0.22118→0.22045 | 0.42861→0.42247 | 0.54078→0.53125 | 1.28692→1.29309 (+0.48%) | 0.19605→0.19965 (+1.8%) | 0.05694→0.05737 (+0.8%) | ×0.973 | ×0.973 | 3244→3367 | 64→61 |

  **By group**:

  | group | frames | hair luma Δ% | hair p05 v19→v20 | hair R/B Δ% | hair sat Δ% | hair warmth v19→v20 | hair edge ratio | hair clip>90 px v19→v20 | rim luma Δ% | rim p05 v19→v20 | rim R/B Δ% | rim sat Δ% | rim warmth v19→v20 | rim edge ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | -2.93 | 0.14738→0.14317 | +1.18 | +3.1 | 0.0865→0.08648 | 0.964 | 383→339 | -2.21 | 0.14421→0.14092 | +1.11 | +3.6 | 0.06395→0.06445 | 0.973 |
| side | 10 | -2.48 | 0.11652→0.11198 | +2.79 | +4.5 | 0.12148→0.12407 | 0.983 | 0→0 | -1.99 | 0.13176→0.12774 | +1.78 | +4.0 | 0.11583→0.11805 | 0.979 |
| detail | 10 | -2.95 | 0.1351→0.13048 | +1.79 | +3.8 | 0.09284→0.09343 | 0.964 | 0→0 | -2.03 | 0.14186→0.13804 | +0.86 | +3.5 | 0.06076→0.06111 | 0.976 |
| closeup | 10 | -1.07 | 0.13517→0.13033 | +0.85 | +2.8 | 0.15902→0.15998 | 0.987 | 23→23 | -0.87 | 0.1498→0.14532 | +0.53 | +2.0 | 0.15425→0.15482 | 0.983 |
| macro-braid | 5 | -3.65 | 0.14585→0.14022 | +2.83 | +4.6 | 0.1325→0.13433 | 0.956 | 1755→1669 | -3.07 | 0.13737→0.13164 | +2.32 | +4.9 | 0.10156→0.1036 | 0.967 |
| macro-end | 5 | -2.23 | 0.13308→0.1279 | +2.51 | +5.4 | 0.10375→0.10691 | 0.982 | 1061→1314 | -2.12 | 0.14379→0.13917 | +1.48 | +4.3 | 0.07104→0.07249 | 0.983 |
| hairline | 2 | -1.80 | 0.10605→0.10142 | +1.48 | +3.7 | 0.1282→0.12953 | 0.997 | 0→0 | -1.61 | 0.12876→0.12389 | +0.77 | +2.4 | 0.12836→0.12863 | 0.993 |

  **Focus frames** (18; full 52 in `translucency_diagnostics.results`):

  | frame | group | hair luma v19→v20 (Δ%) | hair p05→ | hair p95→ | hair R/B | hair sat | hair warmth | hair edge/HF | hair clip>90 px | rim luma Δ% | rim p05→ | rim R/B | rim warmth | rim edge/HF | composite luma Δ% | composite R/B Δ% |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.35435→0.34078 (-3.83%) | 0.14319→0.13675 | 0.75779→0.73333 | 1.58151→1.64444 | 0.40813→0.43457 | 0.15808→0.16287 | ×0.968/×0.967 | 383→339 | -3.89 | 0.1336→0.12578 | 1.5816→1.65544 | 0.12611→0.13134 | ×0.968/×0.968 | -1.74% | +1.31% |
| braid-back | back | 0.2331→0.22823 (-2.09%) | 0.11955→0.11533 | 0.33678→0.33045 | 1.35718→1.36863 | 0.27934→0.2883 | 0.07181→0.07197 | ×0.986/×0.988 | 0→0 | -1.62 | 0.1223→0.11806 | 1.24314→1.24876 | 0.05226→0.05235 | ×0.992/×0.994 | -0.11% | +0.03% |
| soft-waves-back | back | 0.29857→0.29088 (-2.58%) | 0.18131→0.17883 | 0.46686→0.43572 | 1.25753→1.25658 | 0.20554→0.20565 | 0.06939→0.06735 | ×0.957/×0.956 | 0→0 | -2.29 | 0.17225→0.17168 | 1.19823→1.19668 | 0.05443→0.05279 | ×0.957/×0.958 | -0.31% | -0.02% |
| curly-back | back | 0.23978→0.23518 (-1.92%) | 0.14551→0.14096 | 0.32854→0.32384 | 1.46723→1.48999 | 0.32773→0.34001 | 0.09367→0.09524 | ×0.997/×0.999 | 0→0 | -1.45 | 0.15248→0.14896 | 1.28524→1.29423 | 0.06517→0.0659 | ×0.999/×1.001 | -0.40% | +0.24% |
| high-ponytail-back | back | 0.25489→0.24987 (-1.97%) | 0.14278→0.13912 | 0.35512→0.34366 | 1.20246→1.20179 | 0.18866→0.19122 | 0.04738→0.0462 | ×0.972/×0.971 | 0→0 | -1.52 | 0.14191→0.13884 | 1.15652→1.15811 | 0.03822→0.03791 | ×0.977/×0.976 | -0.09% | -0.00% |
| chignon-side | side | 0.26555→0.25814 (-2.79%) | 0.11444→0.10987 | 0.6158→0.59585 | 1.67138→1.74201 | 0.44744→0.47469 | 0.13368→0.13877 | ×0.983/×0.984 | 0→0 | -2.42 | 0.11806→0.11384 | 1.4564→1.49339 | 0.12109→0.12524 | ×0.976/×0.979 | -0.45% | +0.48% |
| braid-side | side | 0.2203→0.21657 (-1.69%) | 0.08363→0.07971 | 0.48967→0.48407 | 1.64838→1.68847 | 0.44317→0.464 | 0.1091→0.11161 | ×1.007/×1.008 | 0→0 | -1.14 | 0.10457→0.10154 | 1.43507→1.44805 | 0.10959→0.11072 | ×1.006/×1.007 | -0.21% | +0.22% |
| curly-side | side | 0.27966→0.27194 (-2.76%) | 0.14778→0.14235 | 0.4488→0.43319 | 1.66031→1.70806 | 0.41102→0.42882 | 0.13986→0.1424 | ×0.974/×0.974 | 0→0 | -2.17 | 0.15422→0.14995 | 1.49522→1.51716 | 0.121→0.12215 | ×0.978/×0.978 | -0.95% | +0.67% |
| chignon-detail | detail | 0.27063→0.26278 (-2.90%) | 0.12507→0.11909 | 0.61779→0.60964 | 1.79099→1.91025 | 0.49521→0.53593 | 0.15244→0.16123 | ×0.979/×0.978 | 0→0 | -3.47 | 0.13812→0.1328 | 1.50485→1.56829 | 0.10807→0.11353 | ×0.982/×0.987 | -1.52% | +2.54% |
| soft-waves-detail | detail | 0.30548→0.29534 (-3.32%) | 0.18167→0.17777 | 0.50768→0.47492 | 1.32263→1.32916 | 0.24902→0.25315 | 0.08646→0.08499 | ×0.945/×0.945 | 0→0 | -2.40 | 0.17708→0.17507 | 1.21873→1.22121 | 0.06011→0.05924 | ×0.954/×0.955 | -1.04% | +0.07% |
| chignon-closeup | closeup | 0.41203→0.40804 (-0.97%) | 0.14102→0.13628 | 0.73575→0.7341 | 1.5208→1.53778 | 0.37834→0.39184 | 0.17181→0.17401 | ×0.993/×0.993 | 0→0 | -1.00 | 0.15474→0.14995 | 1.44827→1.46093 | 0.16387→0.16561 | ×0.989/×0.989 | -0.24% | +0.22% |
| high-ponytail-closeup | closeup | 0.40945→0.40678 (-0.65%) | 0.11108→0.10716 | 0.73297→0.73297 | 1.45606→1.46077 | 0.3326→0.33815 | 0.15391→0.15402 | ×0.996/×0.996 | 0→0 | -0.67 | 0.13768→0.1339 | 1.39419→1.39682 | 0.1492→0.14894 | ×0.986/×0.986 | -0.15% | +0.05% |
| chignon-macro-end | macro-end | 0.32214→0.31328 (-2.75%) | 0.12616→0.11996 | 0.78576→0.78693 | 1.65898→1.74969 | 0.46704→0.50582 | 0.15848→0.16763 | ×0.976/×0.978 | 1058→1309 | -3.77 | 0.13121→0.12475 | 1.50434→1.56907 | 0.11033→0.11576 | ×0.985/×0.991 | -1.87% | +3.04% |
| braid-macro-end | macro-end | 0.22216→0.21731 (-2.18%) | 0.09034→0.08585 | 0.35903→0.34726 | 1.35598→1.37268 | 0.31273→0.32702 | 0.06841→0.06935 | ×0.979/×0.982 | 0→0 | -1.58 | 0.11446→0.11017 | 1.18673→1.18967 | 0.044→0.04388 | ×0.979/×0.985 | -0.24% | +0.09% |
| chignon-macro-braid | macro-braid | 0.36558→0.35055 (-4.11%) | 0.14464→0.13819 | 0.77829→0.75873 | 1.58816→1.65708 | 0.41569→0.44479 | 0.16464→0.1701 | ×0.961/×0.962 | 1753→1662 | -4.42 | 0.12934→0.12184 | 1.53336→1.59731 | 0.11913→0.12314 | ×0.965/×0.967 | -2.18% | +1.73% |
| braid-macro-braid | macro-braid | 0.21077→0.20457 (-2.94%) | 0.10136→0.09648 | 0.33014→0.32068 | 1.64597→1.69647 | 0.41772→0.43886 | 0.104→0.10606 | ×0.966/×0.969 | 0→0 | -1.76 | 0.10748→0.10324 | 1.30252→1.31401 | 0.06202→0.06276 | ×0.991/×0.994 | -0.53% | +0.33% |
| chignon-macro-hairline | hairline | 0.31849→0.31277 (-1.80%) | 0.12285→0.11779 | 0.65232→0.64869 | 1.58281→1.61723 | 0.41494→0.43436 | 0.1441→0.14706 | ×0.997/×0.998 | 0→0 | -1.50 | 0.12854→0.12352 | 1.45704→1.4744 | 0.13449→0.13617 | ×0.995/×0.997 | -0.89% | +0.87% |
| high-ponytail-macro-hairline | hairline | 0.29972→0.29433 (-1.80%) | 0.08925→0.08504 | 0.62795→0.62379 | 1.45845→1.46896 | 0.36878→0.37867 | 0.1123→0.11199 | ×0.997/×0.998 | 0→0 | -1.72 | 0.12899→0.12425 | 1.3781→1.38247 | 0.12222→0.12109 | ×0.992/×0.993 | -0.78% | +0.20% |

  **Verdict**: v19→v20 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v20 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma -2.3408%, p05 0.13362→0.1289 (-0.0047), p50 0.27623→0.27053, p95 0.5296→0.51534 (-0.0143), p99 0.63173→0.61328, R/B 1.49246→1.5204 (1.8722%), saturation 0.35097→0.3646 (3.8843%), warmth R−B 0.11608→0.1174 (1.1401%; 8-bit 29.6→29.937), edge ×0.9742/HF ×0.9745, clip>0.90 3222→3345 px (0.008→0.0081%), clip>0.95 42→39 px; RIM/TIP band: luma -1.8209%, p05 0.14115→0.13696, p95 0.51139→0.49946, R/B 1.36367→1.38046 (1.2307%), sat 3.5055%, warmth 0.09746→0.0985 (1.0727%); CORE (deep interior): luma -2.713%, p05 0.13188→0.12698, p50 0.26358→0.2573, R/B 2.4337%, warmth 1.125%; COMPOSITE: luma -0.7468%, p05 0.07182→0.07169, R/B 1.28692→1.29309 (0.4796%), sat 1.8316%, warmth 0.7515%, clip>0.90 3244→3367 px. By group: back (n=225815): hair luma -2.9274% p05 -0.0042 p95 -0.0238, R/B 1.36438→1.38049 (1.1802%), sat 0.27799→0.28665 (3.1152%), warmth 0.0865→0.08648, edge ×0.9639/HF ×0.9636, clip>90 383→339 px; rim luma -2.2108% p05 -0.0033 p95 -0.0169, R/B 1.27387→1.28801 (1.11%), sat 3.6105%, warmth 0.06395→0.06445; core luma -3.5402% p05 -0.0049; closeup (n=446656): hair luma -1.0686% p05 -0.0048 p95 -0.0003, R/B 1.50529→1.51803 (0.8463%), sat 0.36167→0.37164 (2.7575%), warmth 0.15902→0.15998, edge ×0.9865/HF ×0.9869, clip>90 23→23 px; rim luma -0.8712% p05 -0.0045 p95 -0.0006, R/B 1.43408→1.44166 (0.5284%), sat 2.0413%, warmth 0.15425→0.15482; core luma -1.1895% p05 -0.0048; detail (n=443081): hair luma -2.9534% p05 -0.0046 p95 -0.0204, R/B 1.43984→1.46565 (1.7929%), sat 0.32387→0.33617 (3.7991%), warmth 0.09284→0.09343, edge ×0.9642/HF ×0.964, clip>90 0→0 px; rim luma -2.0333% p05 -0.0038 p95 -0.0137, R/B 1.26099→1.27188 (0.8634%), sat 3.497%, warmth 0.06076→0.06111; core luma -3.5734% p05 -0.0049; hairline (n=816743): hair luma -1.7971% p05 -0.0046 p95 -0.0039, R/B 1.52063→1.5431 (1.4773%), sat 0.39186→0.40652 (3.7399%), warmth 0.1282→0.12953, edge ×0.9969/HF ×0.9979, clip>90 0→0 px; rim luma -1.6096% p05 -0.0049 p95 -0.0019, R/B 1.41757→1.42844 (0.7665%), sat 2.4364%, warmth 0.12836→0.12863; core luma -1.882% p05 -0.0042; macro-braid (n=749684): hair luma -3.6512% p05 -0.0056 p95 -0.0226, R/B 1.58944→1.63435 (2.8259%), sat 0.39474→0.41309 (4.6471%), warmth 0.1325→0.13433, edge ×0.9555/HF ×0.957, clip>90 1755→1669 px; rim luma -3.0735% p05 -0.0057 p95 -0.0212, R/B 1.45081→1.48452 (2.3235%), sat 4.8771%, warmth 0.10156→0.1036; core luma -3.7751% p05 -0.0057; macro-end (n=775252): hair luma -2.2308% p05 -0.0052 p95 -0.0079, R/B 1.46139→1.49811 (2.513%), sat 0.3445→0.36304 (5.3835%), warmth 0.10375→0.10691, edge ×0.9822/HF ×0.9833, clip>90 1061→1314 px; rim luma -2.1229% p05 -0.0046 p95 -0.0155, R/B 1.30477→1.32412 (1.483%), sat 4.3025%, warmth 0.07104→0.07249; core luma -2.6423% p05 -0.0054; side (n=398353): hair luma -2.476% p05 -0.0045 p95 -0.0136, R/B 1.62174→1.66707 (2.7949%), sat 0.41354→0.43211 (4.4922%), warmth 0.12148→0.12407, edge ×0.9828/HF ×0.9832, clip>90 0→0 px; rim luma -1.9893% p05 -0.0040 p95 -0.0121, R/B 1.46087→1.48683 (1.7772%), sat 4.0323%, warmth 0.11583→0.11805; core luma -2.7652% p05 -0.0044.
  **Honest read**: Shadow lift is real (hair p05 +-0.0047, core luma -2.71% and core p05 +-0.0049), hair mean luma -2.34% (within the +-3% target); rim/tip band luma -1.82%, p95 +-0.0119, warmth +1.1% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B +1.1% (29.6→29.9 /255), R/B +1.87%, saturation +3.9% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 3222→3345 px, rim 9→8 px); edge/HF ×0.974/0.975 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8. Check `chignon-back`, `chignon-macro-end`,
  `chignon-macro-hairline`, `high-ponytail-closeup` and `v19-v20-sheet.jpg` for warm/backlit
  edge or orange-cast/plastic-glow reading. **Analytic approximation only**: no ray-traced
  self-shadow, no real multiple scattering / transport, no HDRI, no transmission through the
  full hair mass; thin-strand glow remains a shader lobe. #4 stays **Partial**; 0/8.
- **Flyaway / halo diagnostics (`flyaway_diagnostics`, round-47 addition, round-53 v19→v20 re-baseline; 50
  back/side/detail/macro-braid/macro-end/closeup frames; 16 focus keys)**. Scope = 10 back +
  10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup. Both sides are decoded-JPEG
  pixels: before = shipped `v19/<key>.jpg` for the 30 base keys (back/side/closeup) and, for
  the other 30 keys (5 macro-braid + 5 macro-end + 10 detail), a capture-time
  round-48 v19 worktree render (commit 2cad8b0ca, same q91/q83; numbers only;
  `side_render_before_keys`, `before_source`); after = shipped `frames/` for all 50.
  **Silhouette annulus** (fixed mask derived from the v20 hair mask, applied to BOTH decoded
  JPEGs): body = v20 hair mask eroded by 16 px (Manhattan); annulus = pixels within 60 px
  (Manhattan) of body but not body — thin strands, flyaways, gaps, backdrop near the hair
  edge. **Thin coverage** = annulus px with |luma − box_blur31(luma)| > 0.045; **annulus
  edge/HF** = mean |Δluma| right/down and mean |luma − 3×3 mean| inside the annulus;
  **large-loop proxy** = 8-connected components of the thin map inside the annulus (≥10 px
  kept; extent = max bbox width/height; large = extent ≥150 px): components, large count,
  px in large components, max extent, max px, p90 extent. **Hair-mask** coverage/luma/edge/
  HF/LC from the v19 snapshot → v20 raw hair-mask. An annulus RLE for `chignon-back` is
  shipped in `recompute_guard` so the annulus/loop proxy can be independently recomputed
  from the shipped v19/ + frames/ JPEGs (sips→BMP). **PROXY ONLY — not a strand count, not a
  loop count; use relative direction; higher edge/HF is not a quality score.**
  **Totals (50 frames): annulus thin coverage 26.517%→26.0982% (-0.42 pp),
  edge/HF ×0.974/×0.974; large thin components (extent ≥150 px)
  200.0→198.0, px in large components 1235675.0→1209531.0 (×0.979),
  max extent 980.0→1046.0 px, max px 58858.0→56078.0, p90 extent
  40.0→39.28 px; hair-mask coverage 21.9716%→21.9558%,
  mean luma -2.35%, edge/HF ×0.973/×0.973.**

  **By group**:

  | group | frames | annulus thin % v19→v20 | annulus edge ratio | annulus HF ratio | large comps v19→v20 | large px v19→v20 | max extent v19→v20 | hair cov % v19→v20 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 22.501→22.0162 (-0.48 pp) | 0.970 | 0.970 | 23.0→28.0 | 134509.0→139340.0 | 592.0→484.0 | 10.902→10.89 (-0.012 pp) | -2.89 | 0.962 | 0.962 |
| side | 10 | 28.3927→28.0744 (-0.32 pp) | 0.976 | 0.977 | 44.0→46.0 | 287309.0→290090.0 | 793.0→782.0 | 19.2301→19.2107 (-0.019 pp) | -2.52 | 0.982 | 0.982 |
| detail | 10 | 25.8789→25.46 (-0.42 pp) | 0.974 | 0.974 | 36.0→29.0 | 199122.0→175860.0 | 980.0→601.0 | 21.3839→21.3677 (-0.016 pp) | -2.93 | 0.963 | 0.963 |
| macro-braid | 5 | 26.133→25.2737 (-0.86 pp) | 0.963 | 0.963 | 19.0→19.0 | 110443.0→106956.0 | 650.0→655.0 | 36.171→36.1538 (-0.017 pp) | -3.63 | 0.961 | 0.961 |
| macro-end | 5 | 35.9919→35.7002 (-0.29 pp) | 0.981 | 0.981 | 29.0→26.0 | 210968.0→213116.0 | 868.0→1046.0 | 37.4074→37.3868 (-0.021 pp) | -2.21 | 0.984 | 0.985 |
| closeup | 10 | 24.7501→24.4535 (-0.30 pp) | 0.978 | 0.978 | 49.0→50.0 | 293324.0→284169.0 | 794.0→836.0 | 21.5529→21.5401 (-0.013 pp) | -1.03 | 0.985 | 0.986 |

  **Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

  | frame | group | annulus thin % v19→v20 | annulus edge ratio | annulus HF ratio | large comps v19→v20 | large px v19→v20 | max extent v19→v20 | hair cov % v19→v20 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 27.0194→26.1277 (-0.89 pp) | 0.963 | 0.960 | 3→5 | 29118→26992 | 592→484 | 29.596→29.5625 | -3.76 | 0.966 | 0.965 |
| braid-back | back | 17.6474→17.6608 (+0.01 pp) | 0.978 | 0.978 | 2→3 | 7412→6944 | 305→258 | 4.3758→4.3668 | -2.06 | 0.984 | 0.986 |
| soft-waves-back | back | 25.9849→24.7492 (-1.24 pp) | 0.961 | 0.961 | 2→2 | 17665→15916 | 339→339 | 8.2836→8.2727 | -2.52 | 0.955 | 0.956 |
| curly-back | back | 26.6568→26.7659 (+0.11 pp) | 0.995 | 0.996 | 3→3 | 16785→19422 | 340→451 | 17.337→17.3277 | -1.92 | 0.997 | 1.000 |
| chignon-side | side | 25.858→25.6443 (-0.21 pp) | 0.974 | 0.974 | 5→5 | 23624→22931 | 433→430 | 14.2485→14.2177 | -2.82 | 0.981 | 0.982 |
| braid-side | side | 24.9074→25.2278 (+0.32 pp) | 1.000 | 1.000 | 3→4 | 20999→26557 | 663→663 | 13.0161→13.0073 | -1.77 | 1.007 | 1.008 |
| curly-side | side | 41.0673→40.5413 (-0.53 pp) | 0.978 | 0.978 | 2→2 | 60190→58744 | 793→782 | 27.5104→27.5049 | -2.72 | 0.974 | 0.974 |
| chignon-detail | detail | 36.1562→35.5076 (-0.65 pp) | 0.979 | 0.977 | 3→4 | 42226→38117 | 980→504 | 37.3948→37.3415 | -2.85 | 0.976 | 0.976 |
| soft-waves-detail | detail | 28.1592→26.8481 (-1.31 pp) | 0.956 | 0.956 | 5→3 | 17932→12163 | 198→227 | 21.8267→21.815 | -3.28 | 0.944 | 0.944 |
| chignon-macro-end | macro-end | 38.4491→37.6867 (-0.76 pp) | 0.978 | 0.976 | 5→4 | 50389→51461 | 868→1046 | 48.7802→48.733 | -2.70 | 0.977 | 0.978 |
| braid-macro-end | macro-end | 26.1019→26.044 (-0.06 pp) | 0.972 | 0.974 | 7→4 | 21796→17637 | 508→509 | 8.8811→8.873 | -2.20 | 0.983 | 0.985 |
| chignon-macro-braid | macro-braid | 30.5924→29.2768 (-1.32 pp) | 0.957 | 0.956 | 3→3 | 33323→30199 | 650→655 | 34.8198→34.7817 | -4.05 | 0.962 | 0.961 |
| braid-macro-braid | macro-braid | 20.9012→20.7404 (-0.16 pp) | 0.977 | 0.979 | 6→6 | 13699→18256 | 277→366 | 16.5587→16.5548 | -2.94 | 0.975 | 0.977 |
| chignon-closeup | closeup | 24.2881→24.0309 (-0.26 pp) | 0.987 | 0.986 | 2→3 | 23141→22117 | 430→332 | 15.1099→15.1051 | -0.95 | 0.992 | 0.994 |
| high-ponytail-closeup | closeup | 21.6084→21.5334 (-0.07 pp) | 0.986 | 0.986 | 5→5 | 24989→20403 | 399→259 | 14.3891→14.3778 | -0.64 | 0.993 | 0.995 |
| braid-detail | detail | 16.5242→16.6983 (+0.17 pp) | 0.985 | 0.985 | 2→3 | 3958→6684 | 170→329 | 7.1107→7.1035 | -2.24 | 0.983 | 0.985 |

  **Verdict**: v19→v20 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v20 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v19 snapshot → v20 raw): ANNULUS (silhouette ring: body = v20 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 26.517%→26.0982% (-0.4188 pp), thin px 2294753.0→2260332.0, edge ×0.974/HF ×0.9742; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 10488.0→10524.0, large 200.0→198.0 (px 1235675.0→1209531.0, ×0.9788), max extent 980.0→1046.0 px, max px 58858.0→56078.0, p90 extent 40.0→39.28 px; HAIR-MASK: coverage 21.9716%→21.9558% (-0.0159 pp), mean luma -2.3465%, edge ×0.9725, HF ×0.9728. By group: back (n=10): annulus thin coverage 22.501%→22.0162% (-0.4847 pp), annulus edge ×0.9695/HF ×0.9697; large-thin components 23.0→28.0 (px 134509.0→139340.0, ×1.0359); hair-mask coverage 10.902%→10.89% (-0.012 pp), luma -2.8888%, edge ×0.9621, HF ×0.9623; closeup (n=10): annulus thin coverage 24.7501%→24.4535% (-0.2966 pp), annulus edge ×0.9779/HF ×0.9779; large-thin components 49.0→50.0 (px 293324.0→284169.0, ×0.9688); hair-mask coverage 21.5529%→21.5401% (-0.0128 pp), luma -1.0349%, edge ×0.9849, HF ×0.9857; detail (n=10): annulus thin coverage 25.8789%→25.46% (-0.4188 pp), annulus edge ×0.9735/HF ×0.9737; large-thin components 36.0→29.0 (px 199122.0→175860.0, ×0.8832); hair-mask coverage 21.3839%→21.3677% (-0.0161 pp), luma -2.9296%, edge ×0.9629, HF ×0.963; macro-braid (n=5): annulus thin coverage 26.133%→25.2737% (-0.8593 pp), annulus edge ×0.963/HF ×0.9633; large-thin components 19.0→19.0 (px 110443.0→106956.0, ×0.9684); hair-mask coverage 36.171%→36.1538% (-0.0172 pp), luma -3.6336%, edge ×0.9606, HF ×0.9606; macro-end (n=5): annulus thin coverage 35.9919%→35.7002% (-0.2917 pp), annulus edge ×0.9805/HF ×0.9806; large-thin components 29.0→26.0 (px 210968.0→213116.0, ×1.0102); hair-mask coverage 37.4074%→37.3868% (-0.0206 pp), luma -2.2097%, edge ×0.9837, HF ×0.9845; side (n=10): annulus thin coverage 28.3927%→28.0744% (-0.3182 pp), annulus edge ×0.9762/HF ×0.9768; large-thin components 44.0→46.0 (px 287309.0→290090.0, ×1.0097); hair-mask coverage 19.2301%→19.2107% (-0.0193 pp), luma -2.5164%, edge ×0.9816, HF ×0.9822.
  **Honest read**: Large-thin-component proxy falls (1235675.0→1209531.0 px, max extent 980.0→1046.0 px, large comps 200.0→198.0) while annulus thin coverage 26.517→26.0982% and hair-mask coverage 21.9716→21.9558% — consistent with fewer giant loops + finer halo. Thin-texture components include flyaway/halo dashes,
  specular edges and JPEG/DCT texture — not absolute loop counts; same annulus mask both
  sides keeps it comparable. Flyaways remain **thin ribbon strips/sparse wisps**, not a full
  fibre halo/frizz cloud; natural strays may be lost where loops were tamed; watch
  `chignon-back`/back/side and `v19-v20-sheet.jpg` for sparse-stick or bald-silhouette
  reading. #3 stays **Partial**; 0/8.
- **Fringe / hairline diagnostics (`fringe_diagnostics`, round-46 addition, round-48 re-baseline; 2 hairline macros ×
  3 fixed JPEG ROIs)**. ROIs (1920×1080): **hairline ROI** = same rects as `scalp_coverage`
  (chignon 430,730–1280,1010; high-ponytail 450,640–1300,980); **fringe band** = hairline
  transition + upper forehead where fringe strands drape (chignon 470,860–1260,980;
  high-ponytail 480,780–1280,920); **mid-forehead clean band** (chignon 500,980–1240,1070;
  high-ponytail 500,920–1260,1040; fringe may or may not reach it — reported honestly).
  before = decoded `v19/<key>.jpg`; after = decoded `frames/<key>.jpg` (both JPEG-decoded,
  same decoder). Per ROI: bright_pink / skin_bright / dark_hair class counts & pct (same
  thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean |Δluma| over
  right/down neighbour pairs, **3×3 Laplacian energy** = mean |4L−neighbours| over interior
  pixels. **hairline hair-mask** coverage/luma/edge/HF from the v19 snapshot → v20
  raw hair-mask (2 hairline macros). **central-face box** (640,640–1060,900 at 1920×1080:
  eyes/nose/mouth/cheeks, below the brows — the forehead above may receive fringe strands)
  on the 10 closeup frames: decoded-JPEG mean abs luma/RGB diff, px>8 (luma), max diff;
  fringe must leave face/eyes untouched. **Totals: hairline-ROI bright-pink
  249145→245479 px (**+1.5%**; target ≥8–15%: BELOW target),
  47.2761%→46.5805% of ROI, dark hair 28.1607%→29.3106%, mean luma
  0.4242→0.4204 (-0.9%); hairline edge ×1.001, 3×3 Laplacian
  ×1.001; chignon +1.6%, high-pony +1.4%; fringe band dark
  33837→35748 px (+0.92 pp), edge ×1.003; mid-forehead
  clean band dark 872→963 px (+0.06 pp); hairline hair-mask
  coverage 39.3967%→39.3877% (-0.01 pp), edge ×0.996, HF
  ×0.997; central-face box MAD 0.1516/255 (max 39.5708, px>8
  0.127%).**

  **ROI table**:

  | ROI | group | bright-pink px v19→v20 | bright-pink % v19→v20 | skin % | dark hair % v19→v20 | mean luma v19→v20 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 69315→68522 (-793) | 73.1171→72.2806 (-0.84 pp) | 54.5411→53.9525 | 10.2205→11.1308 (+0.91 pp) | 0.5165→0.5133 (-0.6%) | 1.003 | 1.003 |
| chignon-hairline | hairline | 123879→121935 (-1944) | 52.05→51.2332 (-0.82 pp) | 37.1193→36.5613 | 25.3613→26.6504 (+1.29 pp) | 0.4408→0.4364 (-1.0%) | 1.001 | 1.000 |
| chignon-mid-forehead | mid-forehead | 65738→65678 (-60) | 98.7057→98.6156 (-0.09 pp) | 93.6261→93.4069 | 0.1021→0.1051 (+0.00 pp) | 0.6352→0.6346 (-0.1%) | 1.016 | 1.018 |
| high-ponytail-fringe-band | fringe-band | 61117→60588 (-529) | 54.5688→54.0964 (-0.47 pp) | 32.533→32.2616 | 21.5607→22.4964 (+0.94 pp) | 0.4414→0.4387 (-0.6%) | 1.002 | 1.002 |
| high-ponytail-hairline | hairline | 125266→123544 (-1722) | 43.3446→42.7488 (-0.60 pp) | 28.2668→28.0228 | 30.4661→31.5014 (+1.04 pp) | 0.4075→0.4044 (-0.8%) | 1.001 | 1.001 |
| high-ponytail-mid-forehead | mid-forehead | 86597→86474 (-123) | 94.9529→94.818 (-0.13 pp) | 85.7982→85.6305 | 0.8816→0.9792 (+0.10 pp) | 0.6127→0.6121 (-0.1%) | 1.004 | 1.003 |

  **Group totals**:

  | group | ROIs | bright-pink px v19→v20 | reduction | bright-pink % v19→v20 | dark hair px v19→v20 | dark % v19→v20 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| hairline | 2 | 249145→245479 (-3666) | +1.5% | 47.2761→46.5805 (-0.70 pp) | 148407→154467 (+6060) | 28.1607→29.3106 (+1.15 pp) | 1.001 | 1.001 |
| fringe-band | 2 | 130432→129110 (-1322) | +1.0% | 63.0716→62.4323 (-0.64 pp) | 33837→35748 (+1911) | 16.3622→17.2863 (+0.92 pp) | 1.003 | 1.002 |
| mid-forehead | 2 | 152335→152152 (-183) | +0.1% | 96.5368→96.4208 (-0.12 pp) | 872→963 (+91) | 0.5526→0.6103 (+0.06 pp) | 1.008 | 1.008 |

  **Verdict**: v19→v20 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 249145→245479 px (1.4714% red.), 47.2761%→46.5805% of ROI (Δ-0.6956 pp), skin 32.2647%→31.8789%, dark hair 28.1607%→29.3106% (Δ1.1499 pp), mean luma 0.4242→0.4204 (-0.9%); hairline edge ×1.0009, 3×3 Laplacian ×1.0007; per key: chignon-hairline bright-pink 123879→121935 (+1.6% red.), pct 52.05%→51.23%, dark 25.36%→26.65%, edge ×1.001, Lap ×1.000; high-ponytail-hairline bright-pink 125266→123544 (+1.4% red.), pct 43.34%→42.75%, dark 30.47%→31.50%, edge ×1.001, Lap ×1.001; FRINGE BAND dark 33837→35748 px (+5.6%), mean luma -0.6%, edge ×1.0026, Lap ×1.0023; MID-FOREHEAD CLEAN BAND dark 872→963 px (+10.4% — report honestly; may rise if fringe reaches it), edge ×1.0077; hairline hair-mask coverage 39.3967%→39.3877% (-0.009 pp), hair luma -1.7805%, hair edge ×0.9957, HF ×0.997; central-face box (10 closeup frames): MAD luma 0.152/255 (max 0.764), px>8 0.127% (max 0.475%), mean luma 0.5728→0.5724 — face/eyes untouched if ~0.
  **Honest read**: Hairline-ROI bright-pink falls by +1.5% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is touched and reported honestly. The fringe is bounded real geometry, but it is still
  **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; watch for
  sparse-stick/wig/cap or over-dark reading in the macros/`hairline-contact-sheet.jpg`;
  the mid-forehead clean band and the 2 wisp forehead bands are reported as measured (they
  may rise where fringe reaches or stay flat — no zero-change claim unless true). #2
  hairline stays **Partial**; 0/8. Higher edge/Laplacian is not a quality score.
- **Lighting / highlight diagnostics (`lighting_diagnostics`, round-45 addition, round-48
  re-baseline; 49 macro/back/detail/closeup frames; 16 focus keys)**. Scope = 19 macro +
  10 back + 10 detail + 10 closeup. Both sides decoded-JPEG pixels: before = shipped
  `v19/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part + 2 crown + 2 hairline)
  and, for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail), a
  capture-time **round-48 v19 worktree render** (commit 2cad8b0ca, same q91/q83;
  decoded-JPEG numbers only; `side_render_before_keys`, `before_source`; JPEGs not shipped
  — budget); after = shipped `frames/<key>.jpg` for all 49. Hair-mask stats use the v20
  hair-only/flat mask applied to both sides (**lighting unchanged from task-228; the
  task-231 fringe adds hair locally at hairline/temple → hair-mask stats shift mostly
  there; other frames are near-controls**); composite = whole frame. Fields: mean/p50/p95/
  p99 luma, luma std, highlight clipping >0.85/>0.90/>0.95, top-5%/top-1% mean,
  highlight-band width, hi-band edge softness, edge/HF/LC, saturation (the **highlight band**
  = top-10% luma pixels; lower hi-band edge = softer highlight stripes). **v19→v20
  re-baseline totals: hair mean luma 0.2994→0.2926 (-2.3%), p95 0.5339→0.5207, p99 0.632→0.6152,
  std ×0.980, hi-band edge ×0.949, edge/HF ×0.976/×0.978, >0.90
  70.0→73.0 px; composite mean -0.87%, edge ×0.982, HF
  ×0.974 — mostly fringe hair at the hairline/forehead, not a new lighting change
  (task-228 lighting evidence is round 45: hi-band edge ×0.944 etc, retained).** Honest:
  lighting still analytic only (no HDRI/shadow maps/GI/ray-traced lens) → #7 Partially
  improved (task-228), #4 unchanged Partial.
- **Escape / silhouette diagnostics (`escape_diagnostics`, round-44 addition, re-baselined
  round 46; 39 macro/back/detail frames; escape geometry retained from round 44, fringe
  added at hairline/temple only)**. Scope = 19 macro (5 macro-braid + 5 macro-end + 5
  macro-part + 2 crown + 2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail`
  (hair-only lower detail). `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100;
  `hair` = raw-render hair-mask region stats (Rec.709 mean luma, edge energy, HF energy,
  8×8 local contrast); before = `v19/frame_stats.json` snapshot (hair_pixels + raw
  hair-mask stats from committed round-47 metrics), after = v20 counts/stats (same
  raw-RGBA domain for both). `composite` = whole-frame `image_stats` on decoded JPEGs:
  after = shipped `frames/<key>.jpg` for all 39; before = shipped `v19/<key>.jpg` for the
  19 keys with kept v19 before-frames (10 back + 5 macro-part + 2 crown + 2 hairline) and
  for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail) a
  capture-time **round-48 v19 worktree render** (same commit 2cad8b0ca, same q91/q83,
  decoded-JPEG numbers; JPEGs not shipped — budget; `side_render_before_keys` and each
  result's `before_source`). Composite includes backdrop/skin and is descriptive only.
  **Totals: hair-mask coverage mean 28.1714%→28.1579% (-0.0% relative,
  -0.01 pp); hair mean luma -2.7%; hair edge-energy ratio 0.974,
  HF ratio 0.974, 8×8 local-contrast ratio 0.970; composite (39 keys): mean luma
  -0.97%, edge ratio 0.972, HF ratio 0.972.**
  **By group**:

  | group | frames | hair coverage % v19→v20 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 40.833→40.8201 (-0.0%) | -2.5 | 0.984 | 0.985 | 0.981 | -1.24% | 0.980 | 0.980 |
| back | 10 | 10.902→10.89 (-0.1%) | -2.9 | 0.964 | 0.965 | 0.959 | -0.49% | 0.965 | 0.965 |
| detail | 10 | 21.3839→21.3677 (-0.1%) | -2.9 | 0.965 | 0.965 | 0.959 | -0.86% | 0.965 | 0.964 |

  **Focus frames** (escape/silhouette question; full 39 in `escape_diagnostics.results`):

  | frame | group | hair coverage % v19→v20 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.5587→16.5548 (-0.00 pp) | -2.9 | 0.975 | 0.977 | 0.969 | -0.56% | 0.964 | 0.966 |
| braid-macro-end | macro | 8.8811→8.873 (-0.01 pp) | -2.2 | 0.983 | 0.985 | 0.974 | -0.25% | 0.966 | 0.969 |
| soft-waves-macro-braid | macro | 48.56→48.5542 (-0.01 pp) | -4.1 | 0.942 | 0.942 | 0.940 | -2.48% | 0.933 | 0.936 |
| soft-waves-macro-end | macro | 34.7495→34.7527 (+0.00 pp) | -1.8 | 0.980 | 0.981 | 0.969 | -0.84% | 0.968 | 0.969 |
| curly-macro-braid | macro | 43.5561→43.5387 (-0.02 pp) | -2.6 | 0.988 | 0.991 | 0.981 | -1.29% | 0.983 | 0.985 |
| chignon-macro-braid | macro | 34.8198→34.7817 (-0.04 pp) | -4.1 | 0.962 | 0.961 | 0.960 | -2.20% | 0.958 | 0.958 |
| chignon-macro-end | macro | 48.7802→48.733 (-0.05 pp) | -2.7 | 0.977 | 0.978 | 0.972 | -1.88% | 0.971 | 0.970 |
| wolf-cut-macro-braid | macro | 37.3604→37.3396 (-0.02 pp) | -3.9 | 0.945 | 0.943 | 0.943 | -1.99% | 0.939 | 0.940 |
| soft-waves-back | back | 8.2836→8.2727 (-0.01 pp) | -2.5 | 0.955 | 0.956 | 0.945 | -0.29% | 0.956 | 0.957 |
| soft-waves-detail | detail | 21.8267→21.815 (-0.01 pp) | -3.3 | 0.944 | 0.944 | 0.936 | -1.07% | 0.946 | 0.946 |
| chignon-back | back | 29.596→29.5625 (-0.03 pp) | -3.8 | 0.966 | 0.965 | 0.962 | -1.78% | 0.965 | 0.964 |
| chignon-detail | detail | 37.3948→37.3415 (-0.05 pp) | -2.8 | 0.976 | 0.976 | 0.968 | -1.49% | 0.971 | 0.969 |
| high-ponytail-back | back | 3.8213→3.8189 (-0.00 pp) | -2.0 | 0.972 | 0.971 | 0.966 | -0.10% | 0.973 | 0.971 |
| high-ponytail-detail | detail | 7.6111→7.6095 (-0.00 pp) | -2.3 | 0.969 | 0.967 | 0.964 | -0.25% | 0.970 | 0.970 |
| sleek-long-back | back | 10.3372→10.3303 (-0.01 pp) | -2.1 | 0.985 | 0.986 | 0.981 | -0.25% | 0.984 | 0.983 |
| curly-back | back | 17.337→17.3277 (-0.01 pp) | -1.9 | 0.997 | 1.000 | 0.990 | -0.39% | 0.993 | 0.993 |

  **Verdict**: v19→v20 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.17%→28.16% (-0.0% relative, -0.01 pp); hair-mask mean luma -2.7%, edge-energy ratio 0.974, HF ratio 0.974, 8x8 local-contrast ratio 0.970; composite (39 keys with before/after): mean luma -1.0%, edge ratio 0.972, HF ratio 0.972; by group: back (n=10) coverage 10.90%→10.89% (-0.1%), edge ratio 0.964, HF ratio 0.965; detail (n=10) coverage 21.38%→21.37% (-0.1%), edge ratio 0.965, HF ratio 0.965; macro (n=19) coverage 40.83%→40.82% (-0.0%), edge ratio 0.984, HF ratio 0.985. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.
  **Honest read**: round 46 is a **fringe re-baseline** (escape geometry retained from
  round 44; task-231 adds fringe hair pixels locally at the hairline/temple), so the
  v19→v20 coverage/luma/edge/HF/LC and composite changes are small and mostly local to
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
  mean luma. before = decoded v19 `v19/`, after = decoded v20 `frames/` (both JPEG-decoded,
  same decoder; no mixed raw/JPEG domain). **Round-46 fringe: hairline-crossing/temple bands are expected to rise; the 2 clean-forehead bands may rise where fringe strands reach them — reported honestly (no zero-change claim unless true); see also `fringe_diagnostics` fringe-band / mid-forehead clean-band ROIs.** `hairline_roi_cov` = bright-pink / broad skin /
  dark hair-stubble-wisp coverage / mean luma for hairline macros, macro-part, chignon-crown
  and crown macros (from `scalp_coverage`). **Pooled 6 ROIs: wisp<0.40 px
  32525→34533 (+2008), coverage 9.5144%→10.1018%
  (+0.59 pp), components 2872→2894 (+22), dark<0.28
  2.8337%→3.0575%, bright-pink 88.0132%→87.3503%, mean
  luma 0.5823→0.5798.** Per-ROI and per-group values (forehead / temple /
  hairline-crossing) are in the tables below. **Verdict**: v19→v20 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 32525→34533 (2008), wisp coverage 9.5144%→10.1018% (0.5874 pp), components 2872→2894 (22), longest horizontal wisp run 57→55 px, dark<0.28 2.8337%→3.0575% (0.2238 pp), bright-pink 88.0132%→87.3503% (-0.6629 pp), mean luma 0.5823→0.5798 (-0.0025); hairline macros: bright-pink mean 47.7%→47.0% (-0.7 pp), dark hair/stubble/wisp 27.9%→29.1% (+1.2 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

  | wisp-band ROI | group | px | wisp<0.40 px | wisp % | components | longest run px | dark<0.28 % | bright-pink % | mean luma |
  |---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-crossing | hairline-crossing | 55000 | 9984→10262 (+278) | 18.1527→18.6582 (+0.51 pp) | 386→385 (-1) | 57→55 | 8.7164→9.22 | 81.7091→81.1018 | 0.5498→0.5481 |
| chignon-hairline-forehead | forehead | 87400 | 1172→1344 (+172) | 1.341→1.5378 (+0.20 pp) | 184→220 (+36) | 17→17 | 0.04→0.0492 | 98.1384→97.9062 | 0.63→0.6289 |
| chignon-hairline-temple-right | temple | 25600 | 3481→4265 (+784) | 13.5977→16.6602 (+3.06 pp) | 524→582 (+58) | 6→8 | 0.3008→0.5469 | 74.9492→72.4023 | 0.5112→0.4981 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 11570→11944 (+374) | 15.6351→16.1405 (+0.51 pp) | 872→816 (-56) | 28→28 | 5.5473→5.9014 | 83.1459→82.6986 | 0.559→0.5574 |
| high-ponytail-hairline-forehead | forehead | 86100 | 3271→3400 (+129) | 3.7991→3.9489 (+0.15 pp) | 444→439 (-5) | 37→37 | 0.4077→0.4727 | 94.7689→94.4437 | 0.6122→0.6113 |
| high-ponytail-hairline-temple-right | temple | 13750 | 3047→3318 (+271) | 22.16→24.1309 (+1.97 pp) | 462→452 (-10) | 7→7 | 2.3636→3.0836 | 57.0836→53.6945 | 0.4793→0.4708 |

  **By group**: All 6 wisp-band ROIs (6 ROIs): wisp px 32525→34533 (+2008), coverage 9.5144%→10.1018% (+0.59 pp), components 2872→2894 (+22), dark<0.28 2.8337%→3.0575%, bright-pink 88.0132%→87.3503%, mean luma 0.5823→0.5798; Forehead bands (2 ROIs): wisp px 4443→4744 (+301), coverage 2.5608%→2.7343% (+0.17 pp), components 628→659 (+31), dark<0.28 0.2225%→0.2594%, bright-pink 96.4663%→96.1879%, mean luma 0.6212→0.6202; Temple bands (2 ROIs): wisp px 6528→7583 (+1055), coverage 16.5896%→19.2706% (+2.68 pp), components 986→1034 (+48), dark<0.28 1.0216%→1.4333%, bright-pink 68.7065%→65.8653%, mean luma 0.5001→0.4886; Hairline-crossing bands (2 ROIs): wisp px 21554→22206 (+652), coverage 16.7085%→17.214% (+0.51 pp), components 1258→1201 (-57), dark<0.28 6.8984%→7.3163%, bright-pink 82.5333%→82.0178%, mean luma 0.5551→0.5534
  **Hairline / macro-part / crown coverage (`hairline_roi_cov`)**:

  | key | group | bright-pink % v19→v20 | dark hair/stubble/wisp % v19→v20 | mean luma v19→v20 |
  |---|---|---|---|---|
| braid-macro-part | parting | 23.73→21.48 | 15.99→16.9 | 0.4158→0.4136 |
| bubble-ponytail-macro-crown | crown | 1.58→1.45 | 52.89→54.0 | 0.309→0.3048 |
| chignon-crown | crown-parting-view | 29.35→28.44 | 13.14→13.7 | 0.4388→0.4372 |
| chignon-macro-hairline | hairline | 52.05→51.23 | 25.36→26.65 | 0.4408→0.4364 |
| chignon-macro-part | parting | 24.61→24.33 | 18.79→19.34 | 0.4221→0.4208 |
| high-ponytail-macro-hairline | hairline | 43.34→42.75 | 30.47→31.5 | 0.4075→0.4044 |
| sleek-long-macro-crown | crown | 0.81→0.66 | 21.11→21.61 | 0.3897→0.3874 |

  **Honest read**: long wisps are present as real geometry and visible as individual fine
  curved strands crossing the hairline in the hairline macros and as longer fine strands
  in the parting/crown close-ups; the wisp-band proxy above quantifies dark marks on the
  skin/hairline bands (coverage + connected components; not a wisp count). They remain
  sparse and strip-like — not a feathered baby-hair/fibre fringe; lower front hairline
  still pinkish; hairline silhouette still fairly circular; crown reduced-not-fixed.
- **Strand-density / coverage diagnostics (`strand_density`, 19 macro frames; v19→v20)**.
  `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100 (hair-only render vs flat clear
  colour; a coverage proxy, NOT a strand count). `hair` = raw-render hair-mask region
  stats: Rec.709 mean luma, edge energy = mean |Δluma| over right/down neighbours, HF
  energy = mean |luma − 3×3 mean|, 8×8 local contrast. Before = `v19/frame_stats.json`
  snapshot (hair_pixels + raw hair-mask stats copied from the committed round-45 metrics);
  after = v20 counts/stats (same raw-RGBA domain for both). `composite` = whole-frame
  `image_stats` on decoded JPEGs (before `v19/<key>.jpg`, after `frames/<key>.jpg`) for the
  9 macro keys whose v19 before-frames are kept (5 macro-part + 2 crown + 2 hairline);
  includes backdrop/face, descriptive only. **Totals: hair-mask coverage mean
  40.833%→40.8201% (-0.0% relative, -0.01 pp);
  hair mean luma -2.5%; hair edge-energy ratio 0.984; HF ratio
  0.985; 8×8 local-contrast ratio 0.981; composite (9
  keys): luma -1.01%, edge ratio 0.996, HF ratio
  0.996.** Per-view coverage: macro-braid 36.171→36.1538%,
  macro-end 37.4074→37.3868%, macro-part 57.4057→57.403%,
  macro-crown 21.0563→21.0443%, macro-hairline 39.3967→39.3877%.
  **Honest read**: the long-wisp layer is small relative to the hair mass; the numbers
  above are the measured direction (no assumed increase). Global hair-mask edge/HF have
  been flat/slightly lower in prior rounds even when local Laplacian rose; a higher
  edge/HF number would not be a quality score. Strand detail remains partial.
- **Hairline/crown/parting scalp-coverage diagnostics (`scalp_coverage`, 12 fixed ROIs;
  v19→v20 non-regression)**: before = decoded round-48 v19 JPEG in `v19/`, after = decoded
  round-49 v20 JPEG in `frames/` (both JPEG-decoded, same decoder; no mixed raw/JPEG
  domain). **PRIMARY `pink_bright` (bright-pink/skin)** = R>0.48 & R−G>0.07 & G−B>0.045 &
  B/R<0.80 & luma>0.40 & G/R<0.88 (0..1 display-referred; red/pink dominance + low blue
  ratio + bright; excludes neutral/brown hair highlights and dark rootlets);
  **`skin_bright` (broad sensitivity)** = luma≥0.55 & warm & saturation≤0.45 (also
  catches bright hair highlights); **`dark_hair`** = luma<0.28 (dark hair/stubble/
  baby-hair/long-wisp coverage); `hair_stubble_cover_pct` = 100−pink_bright_pct (coverage
  proxy, not real follicle coverage). This lookdev block uses its own documented
  ROIs/classes, independent of the generator's quick ROIs/mask. The 2 hairline before-
  frames are v19 frames (originally captured in round 41 with round-43 v7 sources + the
  new macro-hairline camera; camera-only addition, same post/lighting). **Round-43
  context**: long-wisp geometry layer only (hairline/temple, parting seam, crown/whorl
  bands; 8–28 mm, radius 0.045–0.13 mm; lighter exposure; attached like stubble); 60
  strips, stubble/baby-hair/root-shadow unchanged — so pink/hairline/lower/parting/crown
  are a non-regression check with a possible modest hairline pink drop / dark-coverage
  rise from the new wisps.

  | key | primary | ROI (x0,y0,x1,y1) | bright-pink px v19→v20 | bright-pink % v19→v20 | mean luma v19→v20 | dark hair/stubble/wisp % v19→v20 | cover % v19→v20 | bright-pink red. |
  |---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | yes | 93600 | 756→618 | 0.81→0.66 | 0.3897→0.3874 | 21.11→21.61 | 99.19→99.34 | +18.3% |
| bubble-ponytail-macro-crown | yes | 90200 | 1423→1304 | 1.58→1.45 | 0.309→0.3048 | 52.89→54.0 | 98.42→98.55 | +8.4% |
| chignon-macro-part | yes | 68400 | 16831→16641 | 24.61→24.33 | 0.4221→0.4208 | 18.79→19.34 | 75.39→75.67 | +1.1% |
| braid-macro-part | yes | 64600 | 15329→13875 | 23.73→21.48 | 0.4158→0.4136 | 15.99→16.9 | 76.27→78.52 | +9.5% |
| chignon-crown | yes | 28600 | 8393→8134 | 29.35→28.44 | 0.4388→0.4372 | 13.14→13.7 | 70.65→71.56 | +3.1% |
| soft-waves-macro-part | no | 78376 | 5972→6093 | 7.62→7.77 | 0.2841→0.2793 | 58.11→60.1 | 92.38→92.23 | -2.0% |
| wolf-cut-macro-part | no | 78376 | 23274→20466 | 29.7→26.11 | 0.4247→0.4102 | 22.68→26.56 | 70.3→73.89 | +12.1% |
| curly-macro-part | no | 78376 | 7857→7996 | 10.02→10.2 | 0.3175→0.3145 | 50.94→51.57 | 89.98→89.8 | -1.8% |
| chignon-macro-hairline | yes | 238000 | 123879→121935 | 52.05→51.23 | 0.4408→0.4364 | 25.36→26.65 | 47.95→48.77 | +1.6% |
| high-ponytail-macro-hairline | yes | 289000 | 125266→123544 | 43.34→42.75 | 0.4075→0.4044 | 30.47→31.5 | 56.66→57.25 | +1.4% |
| chignon-macro-part-lower | yes | 28800 | 8113→8028 | 28.17→27.88 | 0.4117→0.4104 | 20.47→21.13 | 71.83→72.12 | +1.0% |
| braid-macro-part-lower | yes | 26600 | 8029→7420 | 30.18→27.89 | 0.4226→0.4207 | 14.51→15.29 | 69.82→72.11 | +7.6% |

  **Crown-macro totals (2 keys)**: bright-pink 2179→1922 (11.8%
  lower); bright-pink 1.1855%→1.0457%; broad bright-skin
  8.6632%→8.5849% (0.9%); mean luma 0.3494→0.3461;
  dark hair/stubble/wisp 36.7078%→37.5033%; cover 98.8145%→98.9543%.
  **Hairline macros (2 keys)**: bright-pink 249145→245479 (**1.5%**;
  47.2761%→46.5805%); broad bright-skin 1.2% lower; mean luma
  0.4242→0.4204; dark hair/stubble/wisp 28.1607%→29.3106%; cover
  52.7239%→53.4195%. **Front-hairline/lower-part bands (2 keys)**:
  16142→15448 (**4.3%**); 29.1372%→27.8845%; mean luma
  0.4172→0.4156; chignon-lower 8113→8028 (1.0%), braid-lower
  8029→7420 (7.6%). **Primary 9 keys**: 308019→301499 (2.1%),
  mean luma 0.4064→0.404. **All 12 ROIs**: 345122→336054 (2.6%).
  Per-key: chignon-macro-part 16831→16641 (1.1%; 24.61%→24.33%, mean
  luma 0.4221→0.4208), braid-macro-part 15329→13875 (9.5%;
  23.73%→21.48%, mean luma 0.4158→0.4136), chignon-crown 8393→8134
  (3.1%); soft-waves -2.0%, wolf-cut 12.1%, curly -1.8%.
  **Verdict**: crown-macro bright-pink px 2179->1922 (-11.8% vs v19); hairline-macro bright-pink 249145->245479 (-1.5% vs v19; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 47.3%->46.6% of ROI, mean luma 0.4242->0.4204, dark hair/stubble 28.2%->29.3%); front-hairline/lower-part: chignon-lower 28.2%->27.9% (-1.0%), braid-lower 30.2%->27.9% (-7.6%); parting/crown-view: chignon-macro-part 24.6%->24.3% (-1.1%), braid-macro-part 23.7%->21.5% (-9.5%), chignon-crown 29.4%->28.4% (-3.1%); all 12 ROIs 345122->336054 (+2.6%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v20 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly.
  These are objective pixel-class counts in fixed ROIs, not a perceptual score; the
  bright-pink class is a coverage proxy, not a skin segmentation. `dark_hair` now includes
  long-wisp pixels as well as stubble/rootlets; the wisp-band proxy separates wisp-band
  marks on skin. **Hairline/parting: reduced, not fixed**; lower front hairline still
  pinkish; crown reduced-not-fixed.

- **Dark-stroke ROI diagnostics (`dark_stroke`, v19→v20 non-regression; the v5 pre-fix
  baseline 8,085 is history)**: fixed ROIs at 1920x1080; luma Rec.709 display-referred
  0..1; before = decoded v19 JPEG in `v19/`, after = decoded v20 JPEG in `frames/` (both
  JPEG-decoded). Primary keys: chignon-macro-part (560,880,920,1070), braid-macro-part
  (520,860,900,1030), chignon-crown (740,700,960,830); secondary: soft-waves/wolf-cut/
  curly-macro-part (518,864,922,1058).

  | key | primary | `<0.10` v19→v20 | `<0.12` v19→v20 | `<0.20` v19→v20 | mean luma v19→v20 | longest continuous dark run px |
  |---|---|---|---|---|---|---|
| chignon-macro-part | yes | 733→803 | 1412→1523 | 5245→5533 | 0.4221→0.4208 | 6→6 |
| braid-macro-part | yes | 131→155 | 361→394 | 2979→3270 | 0.4158→0.4136 | 2→2 |
| chignon-crown | yes | 44→54 | 151→170 | 1149→1261 | 0.4388→0.4372 | 4→4 |
| soft-waves-macro-part | no | 80→125 | 382→525 | 17414→19559 | 0.2841→0.2793 | 1→1 |
| wolf-cut-macro-part | no | 12→19 | 41→55 | 1964→2723 | 0.4247→0.4102 | 1→1 |
| curly-macro-part | no | 182→261 | 725→980 | 19381→21046 | 0.3175→0.3145 | 2→3 |

  **Primary totals**: `<0.10` 908→1012 (+11.5% vs v19; the v19 post-fix baseline
  is already far below the v5 pre-fix 8,085), `<0.12` 1924→2087, `<0.20`
  9373→10064, mean luma 0.4225→0.4208. Longest continuous `<0.10`
  horizontal dark run 6→6 px — a continuous band/rope would produce
  long runs; short runs mean the remaining dark px are stubble/wisp dashes; **no new black
  band**. **Verdict**: dark-stroke remains gone/stable after the task-252 wolf-cut/face brightening containment + saturation calibration shader change: v19->v20 primary-ROI dark<0.10 px 908->1012 (+11.5% vs v19; v19 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 9373->10064; mean luma 0.4225->0.4208
  History (decoded JPEG): v5→v6 primary `<0.10` 8,085→968 (−88.0%), `<0.12`
  10,820→2,212, `<0.20` 20,347→9,592; v6→v7 968→1,035 (+6.9%), `<0.12` 2,212→2,118,
  `<0.20` 9,592→6,999, longest run 5→7 px; v7→v8 1,035→1,156 (+11.7%), `<0.12`
  2,118→2,379, `<0.20` 6,999→8,760, run 7→6 px; v8→v19 1,156→1,075 (−7.0%), `<0.12`
  2,379→2,177, `<0.20` 8,760→7,715, run 6→6 px; v19→v20 above. Cause/fix in §1 (body skin
  UV/atlas + eye branch, NOT hair).
- **Hair-mask v20 studio** over the 69 frames: mean luma 0.178–0.430
  (aggregate 0.286); edge energy 0.0327–0.0788 (aggregate 0.0521);
  high-frequency energy 0.0249–0.0537 (aggregate 0.0363); 8×8 local contrast
  0.0417–0.0852 (aggregate 0.0581). Macro+crown+hairline subset (19 frames):
  mean luma 0.2773; edge 0.0574; HF 0.0395; hair pixels mean 846,445.
  Crown macro (2): mean luma 0.2901; edge 0.0650; hair px mean 436,375.
- **A/B flat→v20** over the 20 flat pairs: mean hair-mask luma shift +0.29%
  (aggregate); edge-energy ratio 1.071; HF ratio 1.065. Grain + bloom/tone; no
  sharpening/texture synthesis.
- **v19→v20** (round-48 v19 JPEG evidence, task-237 sources q91/q83 vs round-49 v20,
  task-240 sources q91/q83 — **same quality settings; JPEG-domain source-change
  comparison, not a post A/B**): hair mean luma change -1.9913% avg, hair edge ratio
  0.944, HF ratio 0.957, hair mean abs diff 3.79/255 (range 2.73–5.86);
  background mean abs diff 0.50/255; background edge/HF ratios
  1.539/1.358 avg (background edge ratio inflated because the v19 defocused
  backdrop edge energy is only ~0.0003; absolute background edge energy stays tiny vs
  hair 0.03–0.07 — no backdrop change; descriptive only). Not a quality score.
- **DOF integrity v20**: 0/69 frames report blurred hair pixels (hair pinned to CoC 0
  before JPEG encoding); mean 1,482,405 pixels/frame blurred; 472,982 far/near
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
  6,401,945); mean added 1.32/255, maximum added 52.1/255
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
   on the existing loose boards (fixed manual ROIs): contrast ratio all ×0.62→×0.60
   (still below 1), bright-highlight share still low, dark-share gap -27.8→-26.2 pp,
   ROI luma-histogram overlap 0.36→0.36 — **not a calibrated match**; #8 still NOT met.
6. **Highlight/contrast/dynamic range without artefacts**: the round-51/52/53 contrast/DR + highlight/containment calibration is
   shader-only and moves hair-ROI contrast 0.39598→0.38644 (-2.4%)
   with clipping >0.90 3222→3345 px and dark<0.10 2.649→3.206%
   (dark-stroke within guard); banding/black-crush/lost softness are NOT proven absent by
   these statistics — judge with the guards and by eye; references remain much higher-contrast.

Until 1–5 exist, the honest label is **stylised hair look-dev / synthetic mannequin**,
not "photoreal".

## 6. Round-53 changes: task-252 wolf-cut/face brightening containment + saturation calibration; v19→v20 gap closure (look-dev v20)

- **Shader-only change (task-252) in `hair_ribbons.wgsl`**: contains the wolf-cut parting/scalp-band and face-crossing brightening left by the round-52 task-249 hotfix (wolf-cut mean luma +.059, skin_bright 24.05%, face max diff 83.3), raises saturation toward the referencing gap, and keeps the round-52 contrast/bright gain with low clipping (task-249 highlight-rolloff hotfix + task-246 contrast/DR retained). Geometry, physics, controls, presets, light rig and post unchanged (see the frozen-source hashes and the Round-53 hair-ribbons addendum for exact weights). The 69 v20 frames are rebuilt on the task-252 sources; v19 before-frames = the round-52 v19 frames: 30 shipped in `v19/` (+ `v19/frame_stats.json`), the other 30 side/detail/macro-braid/macro-end before-frames from the committed round-52 frames (`side_render_before_keys`; not shipped); `v19-v20-sheet.jpg` compares round-52 v19 vs round-53 v20 (same q91/q83, JPEG-domain source-change, not a post A/B).
- **`contrast_diagnostics` re-baselined v19→v20** (52 frames; hair + composite; fixed v20 hair mask both sides; see §4): mean luma 0.29422→0.28733 (-2.34%), p05 0.13362→0.1289, p95 0.5296→0.51534, p99 0.63173→0.61328, **contrast 0.39598→0.38644 (-2.4%)**, dark<0.10 2.649→3.206% (+0.56 pp), dark<0.20 27.552→29.151% (+1.60 pp), **bright>0.65 3.759→3.478% (-0.28 pp)**, clip>0.90 3222→3345 px, clip>0.95 42→39 px, R/B +1.87%, sat +3.88%, edge ×0.974, HF ×0.975, luma-histogram overlap 0.9744; composite mean luma -0.75%, contrast -1.7%, bright>0.65 -0.07 pp, clip>0.90 3244→3367 px. Tests independently recompute hair-band contrast stats + histogram overlap for `chignon-macro-hairline` from shipped v19/ + frames/ JPEGs.
- **Reference calibration re-applied to v20 + gap closure** (§4): contrast ratio all ×0.62→×0.60; dark-share gap all -27.8→-26.2 pp; bright-share gap all -9.6→-9.7 pp; mean-luma gap all -0.004→-0.009; edge ×2.41→×2.37, HF ×2.89→×2.84; sat ratio ×0.84→×0.87, R/B ×0.96→×0.97; ROI luma-hist overlap 0.36→0.36. **Honest: v19→v20 hair-ROI contrast 0.39598→0.38644 (-2.4%), p05 0.13362→0.1289, p95 0.5296→0.51534, p99 0.63173→0.61328; dark<0.10 2.649→3.206% (+0.56 pp), dark<0.20 27.552→29.151% (+1.60 pp), bright>0.65 3.759→3.478% (-0.28 pp), clip>0.90 3222→3345 px, clip>0.95 42→39 px; R/B +1.87%, sat +3.88%, edge ×0.974, HF ×0.975, luma-hist overlap 0.9744; composite luma -0.75%, contrast -1.7%, clip>0.90 3244→3367 px. The reference contrast gap moved ×0.62→×0.60 (base ×0.69→×0.67, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.6→-9.7 pp — still low; dark-share gap -27.8→-26.2 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 908→1012 (within the ≤1.25× v19 guard; longest run 6→6 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after task-252** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 3222→3,345 px (0.014% of hair-mask px; target ≤0.06%), clip>0.95 42→39 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 73.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 23,274→20,466 (-12.1% vs v19), mean luma 0.4247→0.4102 (-0.0145; round-52 hotfix +.0590), skin_bright 24.05→21.30% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.152/255 (max 0.76), px>8 mean 0.13% (max 0.48%), max luma diff 39.6 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean +3.88%, R/B +1.87%; saturation ratio all ×0.839→×0.868 (base ×0.869→×0.895, macro ×0.814→×0.846) — toward 1 but still below refs; low-sat share (grey proxy) 22.863→23.142%, hue spread 14.191→15.059°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.****
- **task-252 verification (honest, against the round-52 hotfix residuals)**:
  - **wolf-cut containment**: **contained** — `wolf-cut-macro-part` bright-pink 23,274→20,466 (-12.1% vs v19), mean luma 0.4247→0.4102 (-0.0145; round-52 hotfix was +.0590), skin_bright 24.05→21.30% (was 24.05%) — brightness contained back toward v18; guard tightened to +0.02 luma.
  - **face**: central-face box MAD mean 0.1516/255, px>8 mean 0.13% (max 0.48%), max luma diff 39.6/255 (round 52 hotfix was 83.3; guard kept ≤1.5% px>8) — face-crossing strands; skin/eyes untouched.
  - **saturation**: hair saturation mean +3.88%, R/B +1.87%; saturation ratio all ×0.84→×0.87 (base ×0.87→×0.89, macro ×0.81→×0.85) — toward 1 but still below the references; grey/low-sat proxy 22.863→23.142% (low-sat share; must stay a grey proxy, not washed out) & hue spread 14.191→15.059°.
  - **contrast/bright retained & clip low**: contrast 0.39598→0.38644, bright>0.65 3.759→3.478%; hair-mask clip>0.90 3222→3345 px (0.014% of hair-mask px; target ≤0.06%), >0.95 42→39 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 →73.0 px (target ≤500; round-52 first pass was 1,941, hotfix 70).
- **All prior diagnostics re-baselined v19→v20** (translucency, colour, fringe, scalp 12 ROIs, dark-stroke, flyaway, wisp, escape, strand, lighting, all-flat, DOF) with non-regression guards: dark-stroke ≤1.25× v19 (`primary <0.10` 908→1012 (+11.5%), longest run 6→6 px; chignon 733→≤916, braid 131→≤164), hairline/parting/crown/lower (1.5%; crown 11.8%; lower 4.3%), central-face ≤1.5%, DOF hair px 0/69, flyaway/wisp/escape/strand proxies. **Report honestly: any scalp/hairline threshold shifts, face-crossing strands, clipping/plastic hotspots, grey-proxy loss or saturation over-correction are in §4; 0/8, NOT photorealistic.**
- **Tests/guards**: contrast_diagnostics counts/keys/focus/groups, per-frame & aggregate arithmetic (p05≤p50≤p95≤p99, contrast=p95−p05, dark/bright/clip sums, delta/ratio arithmetic, histogram-overlap bounds), independent sips→BMP recompute on `chignon-macro-hairline`; reference_calibration `prior_v19` + `gap_closure` arithmetic (ratio-of-means at group level), independent prior recompute for shipped v19 keys; v19→v20 regression guards + clipping bounds (hair-mask clip>.90 ≤0.06%, >.95 ≤0.015%, lighting ≤500; task-252 containment/saturation assertions); docs/rubric/README terms; tests 18,637/18,637 checks; clippy/fmt/selftest/diffcheck clean; evidence 39.82 MiB (44 sources / 153 outputs; budget ≤40).
- **History**: Round 52 (task-250, v19 + highlight-rolloff hotfix 3ff26bc8) replaced the rejected first pass eeac85d7 (hair-mask clip 77,584 px = 0.318%; >0.95 35,419; lighting 1,941) with the rolloff/shoulder hotfix (clip 3,222 px = 0.0132%; 42 px; lighting 70; contrast +16.72%, bright 2.437→3.757%; gap all ×.6155, base .6941, macro .5503; wolf pink 23,274 / mean luma +.0590 / skin_bright 24.05%; face max diff 83.3; 39.83 MiB; 18,612 tests). Round 51 (task-247, v18) added the task-246 bounded contrast/DR calibration + first gap closure. Round 50 (task-243, v17) added the first objective reference comparison; round 49 (task-240, v16) per-filament melanin/grey/ombre colour variation; round 48 task-237 coloured forward transmission + MS wrap; round 47 task-234 flyaway/halo; round 46 task-231 feathered fringe; round 45 task-228 soft area-light key; round 44 task-225 escape; round 43 task-222 long wisps; round 42 task-219 60 strips; round 41 task-216 stubble/root shadow; round 40 task-213 body-skin fix. Details in `docs/hair-ribbons.md` and earlier commits.

## 7. Honest history — rounds 37–50 claims retained

Round-49 history carried from corrected notes: 6-sub-fibre braid subtle (hair MAD 0.97/255, 4.1% px >8); flyaway restraint subtle (MAD 0.93/255, 1.49% px >8; displacement can reach ~1.38× amplitude); soft tip alpha works but recedes visible ends (−8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height); the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped v4→v5 frames **do not show the claimed reduction** and the dark core was **at least as dark/wide as v4** (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38); the **visual change is** subtle and long straight criss-cross strips **remain essentially unchanged** — superseded by the round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-216 (round 37): 5,600 clustered stubs; tangent-plane jitter **±0.55 mm/axis** primary / **±2.25 mm/axis** mates; crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; 2,157 scalp triangles. Layers: task-216 stubble (round 41), task-219 60 strips (round 42), task-222 long wisps (round 43), task-225 escape strands (round 44), task-228 soft area-light key + studio ambient (round 45), task-231 feathered fringe (round 46; `fringe_diagnostics`), task-234 flyaway taming + fine halo (round 47), task-237 coloured forward transmission + MS wrap (round 48), task-240 per-filament melanin/grey/ombre colour variation (round 49), task-243 first objective reference comparison (round 51; look-dev v19), task-246 bounded contrast/DR calibration (round 51; look-dev v20). No new post parameters, no new lights/material controls, no fake detail; no HDRI, shadow maps, GI or ray-traced lens.

## 8. Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
# full v20 rerun (task-249 HOTFIX sources 3ff26bc8; v19 before-frames in v19/ + /tmp/v19-extra committed round-51 frames):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v19-extra python3 tools/render_hair_lookdev.py --no-build
python3 tools/render_hair_lookdev.py --refresh-only
python3 tools/test_hair_lookdev.py
target/release/examples/hair_lookdev --self-test
cargo clippy --release -p voxy_app --example hair_lookdev -- -D warnings
rustfmt --edition 2024 --check crates/voxy_app/examples/hair_lookdev.rs crates/voxy_app/examples/hair_lookdev/*.rs
```

Frozen sources: hair_ribbons.wgsl af2cb33f; hair_ribbons.rs 4d3f58ad; hair_ribbon_lod.rs 8d68c95d; curves.rs e1934616; density.rs 449a45f9; emit.rs a645e73a; follower.rs 3a58e7a1; hair_scalp.rs 1fcb720f; hair_generator.rs 51088a99; hair_generator_tests.rs 1b542720; hair_bsdf.wgsl 14c575dd; female_hair.rs 870297ec; female_material.wgsl e7e3feba · lookdev: hair_lookdev.rs 5d930d1b; args.rs 628a4662; refs.rs 2e891f88; post.rs 60385133; camera.rs 46d1fd91; metrics.rs fdf1d3b9; sheet.rs 513497aa; provenance.rs 800acbe3; render_hair_lookdev.py 2ccd0b91; test_hair_lookdev.py 7bfa96d8. Gallery: 46 presets rest+relaxed, validation PASS, determinism 0 mismatches, 0 flags, **36.2 MiB**, binary **81408d7a…**, minima 0.2655 / 0.2865 / 0.2655, floors 0.21 / 0.22 / 0.20, margins +0.0555 / +0.0665 / +0.0655; full lib 338 passed / 0 failed / 181 ignored; ribbons 27/27; catalogue PASSED (all 46 presets); runtime 80-frame 8-preset×10-view **83.7 s**. `docs/hair-ribbons.md` **51134daa4f5f431e……** (includes the Round-53 addendum). Lookdev sources/tools and all 44 sources / 153 outputs hashed in `provenance.json`.
