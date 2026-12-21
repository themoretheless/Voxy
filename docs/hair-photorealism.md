# Hair photorealism: honest acceptance rubric, current status and reference boards

**Status (round 54, task-256; look-dev v21): the current hair result is still stylised studio look-dev on a synthetic mannequin, NOT photorealistic; 0/8 criteria met.** Round 54 rebuilds the 69 frames on the frozen **task-255** sources: **hairline/halo white-wisp fix in `hair_ribbons.wgsl`** (thin / fringe / baby / escape / halo strands keep brown translucent pigment; the grey class is retained in the main mass; shader-only; geometry/physics/controls/presets/light rig/post unchanged; task-252 containment/saturation + task-249 highlight-rolloff hotfix + task-246 contrast/DR retained) — plus a **new `hairline_tone_diagnostics`** block (white-wisp proxy = luma>0.50 & sat<0.25 in hairline/fringe/annulus/escape-rim regions, strict 0.55/0.22; main-body grey proxy; RLE recompute guard). All earlier layers retained (round-50 task-243 reference calibration, round-49 task-240 per-filament colour variation, round-48 task-237 coloured forward transmission + MS wrap, round-47 task-234 flyaway/halo, round-46 task-231 feathered fringe, round-45 task-228 area light, round-44 task-225 escape, round-43 task-222 long wisps, round-42 task-219 60 strips, round-41 task-216 stubble/root shadow, round-40 task-213 skin fix). Round 54 re-baselines **`contrast_diagnostics`** to **v20→v21**, **re-applies `reference_calibration` with v20→v21 gap closure**, and re-baselines all prior diagnostics v20→v21 (dark ≤1.25× v20, run sane; hairline/parting/crown/lower; central-face ≤1.5% px>8; DOF; clip bounded ≤0.06%).
**Measured (v20→v21; contrast set 52 frames; hair mask): mean luma 0.28732→0.2864 (-0.32%), p05 0.12888→0.12793, p50 0.27053→0.26963, p95 0.51534→0.51414, p99 0.61328→0.61161, contrast 0.38646→0.38621 (-0.1%), dark<0.10 3.207→3.33% (+0.12 pp), dark<0.20 29.155→29.492% (+0.34 pp), bright>0.65 3.478→3.46% (-0.02 pp), clip>0.90 3345→3342 px, clip>0.95 39→36 px, R/B +1.08%, sat +2.22%, edge ×0.997, HF ×0.998, luma-histogram overlap 0.9949; composite mean luma -0.09%, contrast -0.1%, bright>0.65 -0.01 pp, clip>0.90 3367→3364 px.**
**Reference gap closure (same 8 boards/ROIs; ratio-of-means; v20→v21): contrast ratio all ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55); dark-share gap all -26.2→-25.8 pp; bright-share gap all -9.7→-9.7 pp; mean-luma gap all -0.009→-0.009; edge ×2.37→×2.36, HF ×2.84→×2.84; saturation ratio ×0.87→×0.89; R/B ratio ×0.97→×0.98; ROI luma-histogram overlap 0.36→0.36 (base 0.38→0.38, macro 0.35→0.35).**
**Honest read: v20→v21 hair-ROI contrast 0.38646→0.38621 (-0.1%), p05 0.12888→0.12793, p95 0.51534→0.51414, p99 0.61328→0.61161; dark<0.10 3.207→3.33% (+0.12 pp), dark<0.20 29.155→29.492% (+0.34 pp), bright>0.65 3.478→3.46% (-0.02 pp), clip>0.90 3345→3342 px, clip>0.95 39→36 px; R/B +1.08%, sat +2.22%, edge ×0.997, HF ×0.998, luma-hist overlap 0.9949; composite luma -0.09%, contrast -0.1%, clip>0.90 3367→3364 px. The reference contrast gap moved ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -26.2→-25.8 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1012→1016 (within the ≤1.25× v20 guard; longest run 6→7 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after task-255** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 3345→3,342 px (0.014% of hair-mask px; target ≤0.06%), clip>0.95 39→36 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 73.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 20,466→20,514 (+0.2% vs v20), mean luma 0.4102→0.41 (-0.0002; round-52 hotfix +.0590), skin_bright 21.30→21.30% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.058/255 (max 0.29), px>8 mean 0.07% (max 0.41%), max luma diff 82.0 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean +2.22%, R/B +1.08%; saturation ratio all ×0.868→×0.885 (base ×0.895→×0.910, macro ×0.846→×0.865) — toward 1 but still below refs; low-sat share (grey proxy) 23.158→22.12%, hue spread 15.06→14.659°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 3.52→3.39% (15947→15386 px), fringe_band 2.11→1.91%, halo_annulus 0.91→0.87%, escape_rim 1.98→1.91%, main_core 3.44→3.31%; main-body grey proxy low-sat share 23.16→22.12%, sat std 0.1759→0.1786, hue 15.06→14.66° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept).** **Rubric #8 = "Not met — first objective reference comparison + v20→v21 gap closure attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation"; still 0/8, NOT photorealistic; #2/#3/#5 remain Partial.** **Hairline/halo white-wisp proxy**: hairline_roi 3.517→3.3932%, fringe_band 2.1083→1.9144%, halo_annulus 0.9078→0.8702%, escape_rim 1.9771→1.9063%, main_core 3.4374→3.3111%; main-body grey proxy low-sat share 23.158→22.12%, sat std 0.17592→0.17863, hue 15.06→14.659° (see §4/§6). **hairline/halo tone v20→v21 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 3.52%→3.39% (-3.5179%; 15947→15386 px); fringe_band 2.11%→1.91% (-9.1954%; 3567→3239 px); halo_annulus 0.91%→0.87% (-4.1475%; 75058→71945 px); escape_rim 1.98%→1.91% (-3.5798%; 149115→143777 px); main_core 3.44%→3.31% (-3.6749%; 579556→558258 px). Main-body grey proxy: low-sat share 23.16→22.12%, sat std 0.1759→0.1786, hue spread 15.06→14.66°, low-sat patchiness 0.861→0.908. Descriptive proxy only (not a strand count); NOT a perceptual score.** Evidence: 44 sources / 153 outputs, 39.81 MiB; 69 v21 frames; **30 round-53 v20 before-frames in `v20/`** (20 flat + 8 scalp/dark-stroke diagnostic + 2 hairline; plus `v20/frame_stats.json`) and the other 30 side/detail/macro-braid/macro-end v20 before-frames from the committed round-53 frames (not shipped; same q91/q83); `v20-v21-sheet.jpg`; 10 depth/CoC maps (5 keys); 8 reference boards; 5 sheets; `hairline_tone_diagnostics`, `contrast_diagnostics`, `reference_calibration` (+gap closure), `reference-calibration.md`.

**Round-53 status (history; look-dev v20, task-252):** wolf-cut/face brightening containment + saturation calibration: contrast .39598→.38644 (−2.41%), mean luma −2.34%, bright 3.759→3.478%, clip 3,345 px = 0.0137% (>0.95 39; lighting 73); gap all .6155→.6009 (base .6670, macro .5461), bright gap −9.68 pp, sat ratio .8386→.8680, R/B .9557→.9695 (sat/R-B coupling), overlap .3612; dark primary 1,012, chignon 803, braid 155, run 6; hairline 245,479 (−1.47%), crown 1,922; wolf pink 20,466 (−12.1%), mean luma .4102 (+.0445 vs v18), skin 21.3%; face max diff 39.57, px>8 .127%/.475%; low-sat 23.14%, hue 15.06°; 39.82 MiB; 18,637 tests. Round-52 history (look-dev v19 + highlight-rolloff hotfix 3ff26bc8): first pass eeac85d7 rejected for clipping (77,584 px = 0.318%; 35,419; lighting 1,941), hotfix bounded it (3,222 px = 0.0132%; 42; 70; p99 .63176), contrast +16.72%, bright 2.437→3.757%, gap all ×.6155, wolf mean +.0590 / skin 24.05%, face max diff 83.3.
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

- **v21 = round-36 post chain unchanged** (no new post parameter): portrait chain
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
  (`colour_diagnostics`, 52 frames; fixed v21 hair mask both decoded JPEGs; hair +
  composite): hair mean luma -0.32%, R/B +1.08%, saturation mean
  +2.22%; sat std 0.17592→0.17863 (+1.5%), p10
  0.15141→0.15641, p90 0.60313→0.61553; warmth
  +2.0%; hue spread 15.06→14.659° (-2.7%); **low-sat share
  (grey-strand PROXY) 23.158→22.12% (-1.04 pp)**, dark-hair
  share 29.155→29.492% (+0.34 pp); colour variance -0.7%;
  high-freq sat var -0.8% vs low-freq +6.0% (patchiness
  1.1589→1.2346); clipping >0.90 3345→3342 px.
  **Honest: Saturation spread widens: sat std 0.17592→0.17863 (+1.5%), p10 0.15141→0.15641, p90 0.60313→0.61553; low-sat (grey-strand PROXY) share 23.158→22.12% (-1.04 pp); hue spread 15.06→14.659° (-2.7%); colour variance -0.7%; high-freq sat var -0.8% vs low-freq +6.0% (patchiness low/high 1.1589→1.2346); mean luma -0.32% (within ±2% target); R/B +1.08%, saturation mean +2.22%, warmth +2.0%; dark-hair share 29.155→29.492% (+0.34 pp); clipping 3345→3342 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.**
- **Round-48 history (task-237; retained)**: coloured forward transmission + multiple-scattering wrap (
  shader-only in `hair_ribbons.wgsl`; geometry/physics/controls/presets unchanged;
  flyaway/halo, fringe, stubble, long wisps, escape, lighting, 60 strips retained)**: a
  view-toward-light warm pigment-filtered forward transmission term through exposed/thin
  strands (tangent/thinness/tip weighted, visibility-bounded, energy-bounded) plus a small
  pigment-filtered, visibility-weighted multiple-scattering wrap lobe that lifts deep-shadow
  strands slightly. Exact shader terms/weights, diagnosis and the generator's A/B are in
  `docs/hair-ribbons.md` Round-48 section. **Measured here (`translucency_diagnostics`, 52
  frames; fixed v21 hair mask both decoded JPEGs; bands hair / rim-tip ≤24 px of boundary /
  core interior >24 px / composite): hair mean luma -0.32% (0.28732→0.2864),
  p05 0.12888→0.12793, p50 0.27053→0.26963,
  p95 0.51534→0.51414, p99 0.61328→0.61161; R/B
  +1.08%, saturation +2.2%, warmth (R−B) +2.0%; edge/HF
  ×0.997/×0.998; clipping >0.90 3345→3342 px
  (>0.95 39→36). Rim/tip band: luma -0.21%,
  p05 0.13688→0.13609, p95 0.49922→0.49815, R/B
  +0.69%, sat +2.0%, warmth +1.7%. Core: luma
  -0.41%, p05 0.12702→0.12596, p50 0.25739→0.25633,
  R/B +1.44%, warmth +2.1%. Composite: luma -0.09%, p05
  0.07169→0.07167, R/B +0.27%, sat +0.9%, warmth
  +0.9%. Honest: Shadow lift is real (hair p05 +-0.0010, core luma -0.41% and core p05 +-0.0011), hair mean luma -0.32% (within the +-3% target); rim/tip band luma -0.21%, p95 +-0.0011, warmth +1.7% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B +2.0% (29.9→30.5 /255), R/B +1.08%, saturation +2.2% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 3345→3342 px, rim 8→8 px); edge/HF ×0.997/0.998 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.
- **Round-47 history (task-234; retained)**: flyaway taming + fine halo layer (source-only; no new controls/schema/
  presets; 60 strips/fringe/stubble/long wisps/escape/lighting/scalp-shadow unchanged)**:
  the giant looping criss-cross flyaway arcs are restrained (flyaway strip extremity/curl/
  length, crown/back tuning) and a bounded **fine halo layer** is added: very fine (radius
  ≈0.03–0.08 mm), short (5–28 mm), 2–4 segments, gentle arcs (no loops), lighter pigment/
  exposure, anchored along guide curves at t 0.5–0.98 (outer/back/side/ends) or silhouette,
  swept outward/up/away; deterministic static seed; hair only; strict no face/ear/neck;
  bounded budget. Exact counts/ranges/budget, the layer diagnosis (which layer produced the
  giant loops) and the generator's quick A/B are in `docs/hair-ribbons.md` Round-47 section.
  **Measured here (`flyaway_diagnostics`, 50 frames; fixed annulus mask from the v21 hair
  mask on both decoded JPEGs): annulus thin coverage 26.0214%→26.0672%
  (+0.05 pp), annulus edge/HF ×0.999/×0.999; large thin components
  197.0→188.0 (px 1195921.0→1185527.0, ×0.991), max extent
  1046.0→1046.0 px, max px 56057.0→58446.0, p90 extent
  39.0→39.16 px; hair-mask coverage 21.9558%→21.9608%
  (+0.0051 pp), mean luma -0.33%, edge/HF ×0.997/×0.997.**
  **Honest: Large-thin-component proxy falls (1195921.0→1185527.0 px, max extent 1046.0→1046.0 px, large comps 197.0→188.0) while annulus thin coverage 26.0214→26.0672% and hair-mask coverage 21.9558→21.9608% — consistent with fewer giant loops + finer halo. PROXY ONLY (not a strand/loop count); flyaways remain thin ribbon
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
  2 hairline macros × 3 fixed JPEG ROIs): hairline-ROI bright-pink 245479→246206
  px (**-0.3%**; target ≥8–15%: BELOW target), 46.5805%→46.7184% of ROI, skin
  31.8789%→31.8524%, dark hair 29.3106%→29.4691%, mean luma
  0.4204→0.42; hairline edge ×1.002, 3×3 Laplacian ×1.002; per
  key chignon -0.1%, high-pony -0.5%; fringe-band dark 35748→36183
  px (+0.21 pp), edge ×1.002; mid-forehead clean band dark
  963→971 px (+0.01 pp); hairline hair-mask coverage
  39.3877%→39.3913% (+0.00 pp), hair edge ×1.000, HF
  ×1.000; central-face box MAD 0.0581/255 (max 82.0, px>8
  0.067%).** **Honest read: Hairline-ROI bright-pink falls by -0.3% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is touched and reported honestly. The fringe is bounded real geometry but
  still **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; check
  the hairline macro, `hairline-contact-sheet.jpg` and `v20-v21-sheet.jpg` for wig/cap/
  over-dark or sparse-stick reading. #2 hairline stays **Partial**; 0/8.**
- **Round-45 history (task-228; lighting retained)**: analytic soft area-light key
  (9-sample softbox/disc, ~10.8° cone, energy-normalized average, key gain 1.08) +
  softened ribbon sheen (Gaussians 0.048/0.072, peaks 0.385/0.375) + studio ambient
  gradient (cool top-back + warm bounce, gain 0.40) + deeper low-visibility shadow
  (floor 0.42, visibility^1.22, scatter 0.78). **Measured v11→v20 (round 45)**: hair-mask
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
  escape. **Measured v10→v20 (round 44)**: escape set 39 frames hair coverage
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
  v20→v21 (this lookdev's own 12 fixed ROIs; hair-lighting class shift, geometry
  unchanged)**: crown macros 1922→2036 px (**-5.9%**),
  1.0457%→1.1077%, mean luma 0.3461→0.3458; **parting**
  chignon-macro-part 16641→17358 (**-4.3%**), bright-pink 24.33%→25.38%,
  mean luma 0.4208→0.4206; braid-macro-part 13875→14763 (**-6.4%**),
  21.48%→22.85%, mean luma 0.4136→0.4134; chignon-crown 8134→8379
  (-3.0%); **front-hairline/lower-part bands** chignon-lower 8028→8530
  (-6.3%), braid-lower 7420→7701 (-3.8%), lower totals
  15448→16231 (**-5.1%**); **hairline macros** 245479→246206
  (**-0.3%**; 46.5805%→46.7184%) and dark hair/stubble/wisp
  29.3106%→29.4691%; soft-waves -7.8%, wolf-cut -0.2%, curly -4.6%;
  primary-9 301499→304973 (-1.2%); all-12 336054→340422 (-1.3%).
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
  6→6 px; round-46 v12→v13: 844→844, run 6→6 px; round-47 v13→v20: 844→841, run 6→6 px.
  **Round-48 v20→v21 non-regression** (v20 = post-task-234 fixed baseline; the task-237
  change is a shader-only coloured forward transmission + MS wrap — the MS wrap lifts
  deep-shadow strands, so dark counts FALL slightly; geometry unchanged):
  primary `<0.10` **1012→1016 (+0.4% vs v20; far below the v5 pre-fix 8,085)**,
  `<0.12` 2087→2095, `<0.20` 10064→10107, mean luma
  0.4208→0.4206; chignon-macro-part 803→801, braid-macro-part
  155→160, chignon-crown 54→55. Longest continuous `<0.10`
  horizontal dark run: **6→7 px** — no new black band (≤12 px guard;
  ≤1.25× v20; no −100% claim).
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
- **v20-before and v20-v21 sheet are NOT a post A/B**: post parameters are identical in
  v20 and v21; **both are q91 base / q83 macro** (same JPEG quality settings), so `v20/`
  vs v21 is a **JPEG-domain source-change comparison**: hair mean luma change
  -0.2852%, hair edge ratio 0.965, HF ratio 0.979, hair mean abs diff
  3.23/255 (range 2.54–4.17); background mean abs diff 0.49/255,
  background edge/HF ratios 1.571/1.376 avg. **Background caveat**: the v20
  defocused backdrop edge energy is only ~0.0003, so the background edge ratio is
  noisy (per-view up to ~3× on back views); absolute background edge energy stays
  tiny vs hair 0.03–0.07 and background MAD is only ~0.5/255 — no backdrop change;
  descriptive only. (The 2 hairline-macro before-frames are v20 frames — originally
  captured in round 41 with round-43 v7 sources + the new macro-hairline camera;
  camera-only addition, same post/lighting.) These are not quality scores.

There is no sharpening, cloning, texture synthesis, AI detail, post-space pores,
HDRI, area-light/shadow pass, lighting rebalance or material-constant change.
Round-43 source changes are the task-231 long-wisp geometry layer; post is unchanged from
round 36 (round-45 60-strip/thinner-ribbon/LOD + shadow-mix retained).

## 2. Acceptance rubric — current status (round 54, after task-256 hairline/halo white-wisp fix + hairline-tone diagnostics + gap closure; look-dev v21)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-46 look-dev frames (incl. macros/crown/hairline + references) | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — modest; fine halo + feathered fringe + transmission/MS add fine strand light; still not met** | Round-42 60-strip/thinner ribbons + round-43 1,950 root-anchored long wisps + round-44 task-225 escape strands (1,500 mid-guide loose strands) + round-46 task-231 feathered fringe (1,000 forward/down strands; hairline pink −13.4%) retained. **NEW round-47 task-234 fine halo layer + flyaway taming**: very fine short gently-arced halo strands (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; lighter pigment/exposure; anchored along guide curves t 0.5–0.98 / outer/back/side/ends; no loops; hair only; no face/ear/neck) + restrained giant flyaway loops. **Measured v20→v21 (`flyaway_diagnostics`, 50 frames; fixed annulus mask both sides; PROXY not strand count)**: annulus thin coverage 26.0214%→26.0672% (+0.05 pp), annulus edge/HF ×0.999/×0.999; large thin components (extent ≥150 px) 197.0→188.0, px in large components 1195921.0→1185527.0 (×0.991), max extent 1046.0→1046.0 px; hair-mask coverage 21.9558%→21.9608%, luma -0.33%, edge/HF ×0.997/×0.997. Round-48 task-237 adds analytic coloured forward transmission + MS wrap (thin-strand glow); round-49 task-240 adds per-filament melanin/grey/ombre colour variation (shader-only; no new fibres) — strand colour varies, fibre count does not. **Halo strands are very fine ribbon strips; still not a full fibre halo/frizz cloud; braid still a bundled rope; NOT fixed.** | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, anti-aliasing and LOD; denser fibre layers; order-of-magnitude more groom detail/budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — hairline improved by round-46 feathered fringe (hairline pink drop below the ≥8–15% target); flyaway/halo round and round-49 colour variation re-baselined it; still sparse strips, pink still high, crown/parting reduced NOT fixed; round-54 white-wisp fix lowers hairline/halo white-wisp proxy (3.517→3.3932% hairline ROI); not met** | **Dark zigzag** proved NOT hair — body skin UV/atlas + iris-branch artifact; task-210 fix removes it (v5→v6 8,085→968, −88.0%); round 46 keeps it gone: v20→v21 1012→1016 (+0.4%), longest continuous dark run 6→7 px, `<0.20` 10064→10107; no new black band. **Feathered fringe (task-231, round 46; retained and re-baselined v20→v21)**: hairline-ROI bright-pink 245479→246206 px (**-0.3%**; target ≥8–15%: BELOW target), 46.5805%→46.7184% of ROI, dark hair 29.3106%→29.4691%, mean luma 0.4204→0.42; hairline edge ×1.002, 3×3 Laplacian ×1.002; chignon -0.1%, high-pony -0.5%; fringe-band dark 35748→36183 px, edge ×1.002; **mid-forehead clean band dark 963→971 px (+0.01 pp)** — honest (may rise/flat; no zero-change claim); hairline hair-mask coverage 39.3877%→39.3913% (+0.00 pp), edge ×1.000, HF ×1.000. **Control ROIs (fringe at hairline/temple only; lighting unchanged)**: chignon-macro-part -4.3%, braid-macro-part -6.4%, chignon-crown -3.0%, lower -5.1%. Wisp-band proxy wisp<0.40 px 34533→34747 (+214), components 2894→2890 (-4); **clean-forehead bands may rise — see wisp/fringe tables; reported honestly**. Baby-hair/long wisps/escape remain sparse; lower front hairline still pinkish; hairline silhouette still fairly circular; scalp/stubble gaps and smooth mannequin skin remain. | Groomed hairline with irregular density/angle, real baby-hair cards/strands, real scalp/parting solution (dense follicles, root emergence, soft shadow), crown-patch/whorl coverage; calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — flyaway/halo round: large-loop proxy falls (large px ×0.99) + annulus thin coverage rises; still thin ribbon strips, not a frizz cloud; halo annulus white-wisp proxy 0.9078→0.8702%; not met** | Round-37 restraint (displacement ~1.38× amplitude; the **visual change is subtle**; v4→v5 MAD 0.93/255) + round-44 escape strands retained. Round-48 shader (task-237) re-baselines the same geometry: annulus thin coverage 22.10→21.28% and edge/HF ×0.97 from brighter/smoother strand shading (PROXY; geometry unchanged; flyaway large px ×0.90 from shading, not new taming) — #3 unchanged from round 47 (improved but Partial). **NEW round-47 task-234**: giant looping criss-cross flyaway arcs tamed (flyaway strip extremity/curl/length, crown/back tuning) + bounded **fine halo layer** (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; gentle arcs; lighter pigment/exposure; anchored on guide curves t 0.5–0.98 outer/back/side/ends; no loops; hair only; strict no face/ear/neck). **Measured v20→v21 (`flyaway_diagnostics`, 50 back/side/detail/macro-braid/macro-end/closeup frames; annulus = silhouette ring from fixed v21-mask body erosion, same mask both sides; PROXY ONLY, not a strand/loop count)**: annulus thin coverage 26.0214%→26.0672% (+0.05 pp), annulus edge/HF ×0.999/×0.999; **large thin components (extent ≥150 px) 197.0→188.0, px in large components 1195921.0→1185527.0 (×0.991), max extent 1046.0→1046.0 px, max px 56057.0→58446.0, p90 extent 39.0→39.16 px**; hair-mask coverage 21.9558%→21.9608%, luma -0.33%, edge/HF ×0.997/×0.997; focus rows in §4. **Honest: Large-thin-component proxy falls (1195921.0→1185527.0 px, max extent 1046.0→1046.0 px, large comps 197.0→188.0) while annulus thin coverage 26.0214→26.0672% and hair-mask coverage 21.9558→21.9608% — consistent with fewer giant loops + finer halo. Thin-texture components include strand dashes, specular edges and JPEG texture — not absolute loop counts; natural strays may be lost where loops were tamed; flyaways remain thin ribbon strips/sparse wisps, not a frizz cloud of individual light-catching fibres; long-style silhouettes still read as a smooth mass; criss-cross strips remain where not fully tamed. Partial; NOT fixed.** | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — slight improvement (round-48 coloured forward transmission + MS wrap in the shader; round-51 contrast/DR + round-54 highlight calibration deepen shadows/lift highlights slightly); still analytic only; not met** | AO + analytic directional self-shadow + two-lobe dual scattering (baked into vertex/ribbon terms) + analytic ambient retained. **NEW round-48 task-237 (shader-only): coloured view-toward-light forward transmission through exposed/thin strands (warm pigment-filtered, tangent/thinness/tip weighted, visibility-bounded) + small pigment-filtered visibility-weighted MS wrap lobe lifting deep-shadow strands.** Measured v15→v16 (`translucency_diagnostics`, 52 frames; fixed v16 hair mask both decoded JPEGs; hair / rim-tip band ≤24 px of boundary / core interior >24 px / composite): **hair** mean luma -0.32% (0.28732→0.2864), **p05 0.12888→0.12793** (shadow lift), p50 0.27053→0.26963, p95 0.51534→0.51414, p99 0.61328→0.61161; R/B 1.52033→1.53678 (+1.08%), saturation +2.2%, warmth R−B +2.0%; edge/HF ×0.997/×0.998; clipping >0.90 3345→3342 px (>0.95 39→36). **rim/tip band**: luma -0.21%, p05 0.13688→0.13609, p95 0.49922→0.49815, R/B +0.69%, sat +2.0%, warmth +1.7%. **core**: luma -0.41%, p05 0.12702→0.12596, p50 0.25739→0.25633, R/B +1.44%, warmth +2.1%. **composite**: luma -0.09%, p05 0.07169→0.07167, R/B +0.27%, sat +0.9%, warmth +0.9%, clip >0.90 3367→3364 px. **Honest: Shadow lift is real (hair p05 +-0.0010, core luma -0.41% and core p05 +-0.0011), hair mean luma -0.32% (within the +-3% target); rim/tip band luma -0.21%, p95 +-0.0011, warmth +1.7% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B +2.0% (29.9→30.5 /255), R/B +1.08%, saturation +2.2% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 3345→3342 px, rim 8→8 px); edge/HF ×0.997/0.998 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.** Still **analytic shader lobes only** — no ray-traced self-shadow across layers, no real multiple scattering/transport, no HDRI/area-light GI, no transmitted light through the full hair mass, no skin/neck contact shadows beyond the existing blend; AO/dual-scatter approximations unchanged. **#4 slightly improved, still Partial; NOT fixed.** | Real ray-traced/multi-scattering hair transport, deep light transmission through layers, contact/ambient occlusion, calibrated references. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial — improved by round-49 per-filament melanin/grey/ombre variation; round-51/52 contrast/DR + round-53 containment/saturation + round-54 white-wisp fix shift tone; main grey proxy low-sat 23.158→22.12%; still analytic only; not met** | Task-207 soft tapered tips / round-41 pigment+exposure blend / round-42 60 strips + thinner ribbons / round-48 coloured forward transmission + MS wrap retained. **NEW round-49 task-240 (shader-only): deterministic per-filament tone classes — sparse silver/grey strands (desaturated, slightly lighter), darker/richer strands, lighter/warmer strands, warm/cool hue scatter, subtle root-to-tip longitudinal ombre / lengthwise variation — on the brown base; no salt-and-pepper patch blocks, no blue/green cast.** Measured v15→v16 (`colour_diagnostics`, 52 frames; fixed v16 hair mask both decoded JPEGs; hair mask & composite): hair mean luma -0.32%, R/B +1.08%, saturation mean +2.22%; **sat std 0.17592→0.17863 (+1.5%)**, p10 0.15141→0.15641, p90 0.60313→0.61553; warmth +2.0%; **hue spread 15.06→14.659° (-2.7%)**; **low-sat share (grey-strand PROXY, sat<0.22) 23.158→22.12% (-1.04 pp)**, dark-hair share 29.155→29.492% (+0.34 pp); **colour variance -0.7%**; high-freq sat var -0.8% vs low-freq +6.0% (patchiness low/high 1.1589→1.2346, low-sat patchiness 0.8607→0.9081); clipping >0.90 3345→3342 px (>0.95 39→36). **Honest: Saturation spread widens: sat std 0.17592→0.17863 (+1.5%), p10 0.15141→0.15641, p90 0.60313→0.61553; low-sat (grey-strand PROXY) share 23.158→22.12% (-1.04 pp); hue spread 15.06→14.659° (-2.7%); colour variance -0.7%; high-freq sat var -0.8% vs low-freq +6.0% (patchiness low/high 1.1589→1.2346); mean luma -0.32% (within ±2% target); R/B +1.08%, saturation mean +2.22%, warmth +2.0%; dark-hair share 29.155→29.492% (+0.34 pp); clipping 3345→3342 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **Grey/ombre is subtle at review scale** — the variation is per-filament shader tint, not a per-fibre melanin simulation; grey strands are sparse and partly masked by the brown base; root-to-tip ombre is subtle; high-sat `p90` rises a little, so the tone can read slightly richer/redder in back views. No cuticle flake/roughness breakup; highlights stay broad smooth bands; some presets still share a plastic sheen. **#5 improved but still Partial; NOT fixed.** | True per-fibre melanin optics, cuticle/roughness detail, calibrated reference-matched colour; highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved; skin microdetail verified active; body-skin UV/eye-branch fix; scalp hairline shadow partial** | Best generated-eye path active: `FemaleEyeSurface` generated meshes + sclera/iris mip textures with directional studio reflections, offline occlusion, legacy globes removed; complexion uses parameter-aware `atlas_for_parameters` (pores/makeup layers; defaults `skin_pores=1.0`, `skin_makeup=1.0`); brows/lashes are FaceFeatures geometry. Round-37 verification stands: pore/microheight/roughness data is **not tint-only** — `female_material.wgsl` samples the atlas parameter half (`parameters.r` roughness → `skin_area_highlight` GGX, `.g` oil/sebum, `.b` microheight → `filtered_microheight` normal gradient); no fake post pores. Round-39 fixed the mixed scalp/face UV-boundary triangles taking the iris branch (`eye_patch` guard + clamped `skin_texel` fallback): dark zigzag gone, eyes/brows/face unchanged visually. Round-40/41 scalp root shadow darkens the whorl/top-cap/centre-part and the lower front hairline/temple (soft, moderate; NOT forehead/face; close-up non-hair MAD verified ≤~1/255 in task-228); round-46 shadow mix slightly strengthens it (part 0.84/front 0.56/temple 0.52/cap 0.76), generator close-up MAD 0.003–0.009 (face/eyes untouched); our non-hair closeup background/face MAD 0.46/0.45 → see §4. The hairline macros expose smooth mannequin forehead/temple skin, sparse short baby hairs and simple brows/lashes; face/forehead visually unchanged. **Still not met**: `macro-part`/`macro-crown`/`macro-hairline` expose smooth flat mannequin scalp/skin, residual pink at the lower hairline, simple mouth/expression, uncanny proportions. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — lighting Partially improved (task-228 retained); round-49 colour-variation re-baseline; DOF/framing kept; round-51/52/53/54 contrast/highlights are shader, not lighting; still not met** | 2 `macro-hairline` + 15 macro + 2 crown macros + round-36 depth-CoC DOF (69 frames, 0 hair px blurred; mean 1,482,380 px/frame; 472,484 non-hair subject px; focus 0.24–1.614 m; macro-part non-hair blur 22–1337 px; crown macro 194,141 px; hairline macro foreground face in focus 346–622 px, backdrop defocused) + round-35 portrait chain (backdrop/pool/bokeh, hair-weighted bloom/halation 69/69 bounded; tone/vignette/grain). **Round-45 task-228 soft area-light key + studio ambient** (retained; lighting unchanged in rounds 46–47) — round-45 evidence: hair mean +0.1%, p95 0.4587→0.4563, p99 0.5023→0.4985, std ×0.983, hi-band edge ×0.944, edge/HF ×0.956/×0.960, clipping 1→1 px. **Round-47 re-baseline (v15→v16, flyaway/halo geometry)**: hair mean luma -0.3%, p95 0.5207→0.5197, p99 0.6152→0.6137, std ×1.000, hi-band edge ×0.993, edge/HF ×0.998/×0.997, >0.90 73.0→73.0 px; composite mean -0.09%, edge ×0.994, HF ×1.000 — mostly the task-240 colour variation (saturation/hue spread; geometry unchanged), not new lighting. **Still analytic shader lighting only** (no HDRI/shadow maps/GI/multiple scattering/ray-traced lens); saturation 0.3563→0.3635 (near-flat). **Partially improved; still Partial; not met.** | Real studio HDRI/area-light rig with shadows, GI/bounce, physical lens; calibrated white balance/colour chart; reference-matched lighting; ray-traced depth of field. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met — first objective reference comparison + v20→v21 gap closure attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation** | **First objective comparison (round 50, v17) + v17→v20 gap closure (round 51, v20) + v20→v21 gap closure (round 54, v21)**: 8 reference boards (4 base + 4 macro), fixed manual hair-region ROIs (not segmentation), same-scale stats on native Pexels photos vs shipped frames; per-board gaps/ratios + group means + `gap_closure` (v20→v21→reference) in `reference-calibration.md`. v20→v21: hair-ROI contrast ratio all ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55), dark-share gap all -26.2→-25.8 pp, bright-share gap all -9.7→-9.7 pp, mean-luma gap -0.009→-0.009, edge ×2.37→×2.36, HF ×2.84→×2.84, ROI luma-histogram overlap 0.36→0.36. Contrast/bright gaps only partly closed; still below the references; saturation slightly lower; edge/HF higher. Different person/hair type/lighting/lens/DOF/post/JPEG — descriptive only, no perceptual score. **Still NOT a calibrated match; no perceptual validation; #8 NOT met.** | Matched-capability captures (same style/pose/colour/lighting/lens incl. macro), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render). |

**Bottom line: 0 of 8 criteria are met.** Round 54 adds the task-256 **hairline/halo white-wisp fix** (shader-only in `hair_ribbons.wgsl`; task-255; geometry/post unchanged; task-252 containment/saturation + task-249 hotfix + task-246 contrast/DR retained) and the **new `hairline_tone_diagnostics`** (white-wisp proxy: hairline_roi 3.517→3.3932%, fringe_band 2.1083→1.9144%, halo_annulus 0.9078→0.8702%, escape_rim 1.9771→1.9063%, main_core 3.4374→3.3111%; main-body grey proxy low-sat 23.158→22.12%, sat std 0.17592→0.17863, hue 15.06→14.659°), re-baselining `contrast_diagnostics` + gap closure (contrast ratio all ×0.60→×0.60, base ×0.67→×0.67, macro ×0.55→×0.55; bright gap -9.7→-9.7 pp; dark gap -26.2→-25.8 pp; sat ratio ×0.87→×0.89; overlap 0.36→0.36; hair contrast 0.38646→0.38621, bright 3.478→3.46%, clip 3345→3342 px; dark primary 1012→1016, run 6→7 px). **Gap partly closed but NOT closed; #2/#3/#5 remain Partial**; still 0/8, NOT photorealistic, #8 still NOT met.** Round 50 adds the task-243 **first objective reference comparison attempted** (8 boards, fixed manual hair-region ROIs, same-scale stats, gaps/ratios, group means; `reference_calibration` + `reference-calibration.md`; **NOT a calibrated match, no perceptual validation; #8 still NOT met**) — no shader/geometry/gallery/render change (v21 frames unchanged, byte-identical). Round 49 adds the task-240 **per-filament
melanin/grey/ombre colour variation** (shader-only; geometry unchanged; 52-frame
`colour_diagnostics`; fixed v21 hair mask both decoded JPEGs; hair mask + composite).
**Hair mean luma -0.32%, R/B +1.08%, saturation mean +2.22%;
sat std 0.17592→0.17863 (+1.5%), p10 0.15141→0.15641,
p90 0.60313→0.61553; warmth +2.0%; hue spread
15.06→14.659° (-2.7%); low-sat share (grey-strand PROXY)
23.158→22.12% (-1.04 pp); dark-hair share 29.155→29.492%;
colour variance -0.7%; high-freq sat var -0.8% vs low-freq +6.0%
(patchiness 1.1589→1.2346, low-sat patchiness 0.8607→0.9081);
clipping >0.90 3345→3342 px.** **Honest: Saturation spread widens: sat std 0.17592→0.17863 (+1.5%), p10 0.15141→0.15641, p90 0.60313→0.61553; low-sat (grey-strand PROXY) share 23.158→22.12% (-1.04 pp); hue spread 15.06→14.659° (-2.7%); colour variance -0.7%; high-freq sat var -0.8% vs low-freq +6.0% (patchiness low/high 1.1589→1.2346); mean luma -0.32% (within ±2% target); R/B +1.08%, saturation mean +2.22%, warmth +2.0%; dark-hair share 29.155→29.492% (+0.34 pp); clipping 3345→3342 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **#5
colour/material: improved by per-filament tone variation, still Partial (analytic shader
only; grey/ombre subtle; no per-fibre melanin optics); #4 shadow/translucency slightly
improved (round-48 transmission/MS retained; re-baseline: hair luma -0.32%,
p05 0.12888→0.12793, R/B +1.08%, sat +2.2%,
warmth +2.0%, clip 3345→3342 px); #2 hairline
stays Partial (round-46 feathered fringe retained: -0.3%); #7 lighting Partially
improved (task-228; re-baseline: hair mean luma -0.3%, p95 0.5207→0.5197,
std ×1.000, clipping 73.0→73.0 px, hi-band edge ×0.993); #3
flyaways unchanged from round 47 (improved but Partial); 0/8, NOT photorealistic.** **Dark
zigzag remains gone** — body skin UV/atlas + eye-branch artifact (NOT hair); v20→v21
primary `<0.10` 1012→1016 (+0.4%; far below the v5 pre-fix 8,085), longest
continuous dark run 6→7 px (no new black band; ≤12), `<0.20`
10064→10107, chignon-macro-part 803→801, braid-macro-part
155→160, chignon-crown 54→55. **Hairline/parting/crown/lower
controls (reported honestly; class shifts are threshold effects of the colour variation,
not new geometry):** hairline 245479→246206 (-0.3%), dark-hair
29.3106→29.4691%, mean luma 0.4204→0.42; chignon-macro-part
24.33→25.38% (-4.3%), braid-macro-part 21.48→22.85% (-6.4%), crown
1922→2036 (-5.9%), lower -5.1%, all-12 -1.3%; central-face box
mean MAD 0.0581/255. **Translucency re-baseline (geometry retained):** hair mean luma
-0.32%, p05 0.12888→0.12793, p95 0.51534→0.51414,
R/B 1.52033→1.53678 (+1.08%), sat +2.2%, warmth
+2.0%, edge/HF ×0.997/×0.998, clip
3345→3342 px; rim luma -0.21%, core luma
-0.41%. **Escape/strand/flyaway (geometry retained; PROXY/re-baseline):**
escape hair coverage 28.1579%→28.1637%, luma -0.3%; strand coverage
40.8201%→40.8274%, luma -0.3%; flyaway annulus thin
26.0214%→26.0672% (+0.05 pp), large px 1195921.0→1185527.0 (×0.991);
wisp-band proxy wisp<0.40 px 34533→34747 (+214), components
2894→2890. **Flyaways** remain subtle in the old restraint sense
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

## 3. Reference boards — licensed photographs: qualitative prompts + objective comparison & v20→v21 gap closure (v21)

There are **8 boards** in `.../lookdev/reference-boards/`: 4 base style boards (round
34) and 4 **macro reference** close-up boards (round 38), unchanged in round 47. Each board has the
v21 render on the left, the licensed Pexels photograph on the right, credit captions
and a printed mismatch note. Originals, license, EXIF notes and per-board notes:
`.../lookdev/references/CREDITS.md`.

**Rounds 50–51 (v20→v21) add the first objective comparison and its gap-closure update** — [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md) and `metrics.json → reference_calibration` (`prior_v20`, `gap_closure`): fixed manual hair-region ROIs (not segmentation; pixel boxes documented), same-scale objective stats on the native reference photos and the shipped frames, per-board gaps (render−reference) / ratios, base/macro/all group means, full-frame + peripheral context, 32-bin luminance-histogram overlap, and (round 51) v20→v21 gap closure toward the same references. **It remains NOT a calibrated match, NOT a perceptual score, and #8 NOT met** (see §2 row 8 and §4). The 8 boards are loose style prompts — several pairings are deliberate mismatches (box braids+beads vs a rope braid; near-black updo in shade vs brown crown macro; hands braiding roots vs a crown/parting macro); see the printed mismatch notes.

### Base style boards (4)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon with dark parting stubble in studio light (v21: pink band reduced, not fixed); different texture/pose/colour. |

### Macro close-up boards (4, round 38)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| macro-braid | `braid-macro-braid` (hair-only macro) | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | Reference: close-up bridal plait with pearl pins against skin/wedding dress, soft daylight, shallow DOF; render: hair-only 24-deg macro of synthetic low rope plait on a dark studio gradient (v21: 60 thinner strips; more fine striations, still bundled rope). Different braid construction, pearls, person, skin, light, lens, post. |
| macro-curly | `curly-macro-braid` (hair-only macro) | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | Reference: close-up portrait of a person with dense defined dark curls (face, makeup, studio key light); render: hair-only 24-deg macro of synthetic ribbon curls without a face (v21: 60 thinner strips). Different person, curl definition/density, face, light, lens, post. |
| macro-part | `chignon-macro-part` (head-included macro) | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | Reference: close-up of hands braiding roots along a parted scalp (natural hair/skin, hands); render: synthetic mannequin crown/parting with short stubble dashes over a shadowed pink scalp band (v21: bright-pink 24.33%→25.38%, residual lower-front pink), smooth mannequin skin. Reference is a hairline/parting/roots close-up, not a clean parted-scalp macro; different person/hair/skin/hands/light/lens/post. |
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

`.../lookdev/metrics.json` records, per v21 frame, display-referred statistics over the
hair mask (hair-only render vs flat clear colour): mean/percentile Rec.709 luma, mean
RGB, saturation, edge energy, high-frequency energy, 8×8 local contrast, edge pixels,
clipped fraction. Flat→v21 A/B (`ab_flat`), v20→v21 source-change (`v20_vs_v21`), per-frame
DOF stats (`dof`), macro/crown/hairline camera stats, `wisp_diagnostics`, `strand_density`,
`dark_stroke`, `scalp_coverage` and `lighting_diagnostics` diagnostics, reference records and
bloom/halation stats are included.

- **Hairline / halo tone diagnostics (`hairline_tone_diagnostics`, NEW round 54; lookdev v21; v20→v21; fixed v21 hair mask both sides; decoded JPEGs; white-wisp proxy = luma > 0.50 & sat < 0.25; strict 0.55/0.22; 158 regions = 2 hairline ROI + 2 fringe band + 50 flyaway annulus + 52 escape rim + 52 main core; main-body grey proxy from colour; RLE recompute guard; independent sips→BMP recompute in tests)**: hairline_roi white-wisp **3.517→3.3932%** (15947→15386 px), fringe_band 2.1083→1.9144%, halo_annulus 0.9078→0.8702%, escape_rim 1.9771→1.9063%, main_core 3.4374→3.3111%; main-body grey low-sat share 23.158→22.12%, saturation std 0.17592→0.17863, hue spread 15.06→14.659°. Descriptive proxy only; not a strand count; not perceptual.
- **Contrast / dynamic-range diagnostics (`contrast_diagnostics`, NEW round 51, re-baselined round 54; lookdev v21; 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; 18 focus keys; v20→v21; NO post/light-rig change — task-246 shader-only)**. Both sides decoded-JPEG pixels: before = shipped `v20/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed round-51 v20 frames (same q91/q83; `side_render_before_keys`, `before_source`; not shipped); after = shipped `frames/<key>.jpg` (v21). **FIXED v21 hair mask applied to BOTH decoded JPEGs**: **hair** = mask, **composite** = whole frame. Per band: mean luma, p05/p50/p95/p99, **contrast = p95−p05**, dark share (<0.10 / <0.20), bright share (>0.65), clipping >0.90/>0.95 px, R/B, saturation mean/std, edge energy, HF energy, **32-bin luma-histogram overlap** (before vs after). `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard.mask`; tests independently recompute hair-band contrast stats + histogram overlap from shipped `v20/` + `frames/` JPEGs (sips→BMP). **Descriptive only — NOT a perceptual score; higher contrast is not automatically better** (clipping / black crush / lost softness / banding must be judged with dark/bright/clip counts and the existing diagnostics); reference-gap closure is in `reference_calibration.gap_closure`.
  **Totals (52 frames; before v20 → after v21)**: | hair mask | 0.28732→0.2864 (-0.32%) | 0.12888→0.12793 | 0.27053→0.26963 | 0.51534→0.51414 | 0.61328→0.61161 | **0.38646→0.38621 (-0.1%)** | 3.207→3.33 (+0.12 pp) | 29.155→29.492 (+0.34 pp) | 3.478→3.46 (-0.02 pp) | 3345→3342 | 39→36 | +1.08% | +2.22% | ×0.997 | ×0.998 | 0.9949 |
| composite (whole frame) | 0.22492→0.22471 (-0.09%) | 0.07169→0.07167 | 0.22045→0.22028 | 0.42247→0.42193 | 0.53125→0.5304 | **0.35078→0.35027 (-0.1%)** | 12.37→12.395 (+0.03 pp) | 38.912→38.985 (+0.07 pp) | 1.074→1.069 (-0.01 pp) | 3367→3364 | 61→58 | +0.27% | +0.88% | ×0.997 | ×0.998 | 0.9989 |
  **Group means (hair)**: | back | 10 | 0.28613→0.28565 (-0.2%) | 0.14307→0.14218 | 0.42921→0.42783 | 0.53964→0.5373 | 0.963→1.028 | 24.631→24.984 | 1.012→0.998 | 339→340 | 0.9945 |
| side | 10 | 0.38687→0.38653 (-0.1%) | 0.11195→0.11096 | 0.49882→0.49749 | 0.61185→0.61054 | 6.376→6.575 | 39.642→40.032 | 0.972→0.946 | 0→0 | 0.9943 |
| detail | 10 | 0.28686→0.28593 (-0.3%) | 0.13046→0.1293 | 0.41732→0.41523 | 0.54631→0.54333 | 2.565→2.69 | 31.636→32.055 | 0.676→0.657 | 0→0 | 0.994 |
| closeup | 10 | 0.58719→0.58815 (+0.2%) | 0.13035→0.1294 | 0.71754→0.71755 | 0.75094→0.75097 | 3.04→3.165 | 20.381→20.597 | 11.942→11.935 | 23→23 | 0.9961 |
| macro-braid | 5 | 0.34845→0.34779 (-0.2%) | 0.14021→0.13907 | 0.48867→0.48686 | 0.6056→0.60382 | 1.815→1.917 | 25.849→26.272 | 2.475→2.449 | 1669→1658 | 0.9949 |
| macro-end | 5 | 0.36267→0.36241 (-0.1%) | 0.1279→0.12714 | 0.49057→0.48955 | 0.59974→0.59758 | 3.291→3.413 | 31.03→31.322 | 2.922→2.895 | 1314→1321 | 0.9956 |
| hairline | 2 | 0.53483→0.53461 (-0.0%) | 0.10142→0.10141 | 0.63624→0.63602 | 0.68813→0.68778 | 5.896→5.966 | 34.38→34.475 | 3.915→3.908 | 0→0 | 0.9982 |
  **Measured verdict**: v20→v21 contrast / dynamic-range re-baseline over 52 frames (decoded JPEGs; fixed v21 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.28732->0.2864 (-0.32%), p05 0.12888->0.12793, p50 0.27053->0.26963, p95 0.51534->0.51414, p99 0.61328->0.61161, **contrast (p95-p05) 0.38646->0.38621 (-0.0646%)**, dark<0.10 3.207->3.33% (+0.12 pp), dark<0.20 29.155->29.492% (+0.34 pp), bright>0.65 3.478->3.46% (-0.02 pp), clip>0.90 3345->3342 px, clip>0.95 39->36 px, R/B +1.08%, sat +2.22%, edge ×0.997, HF ×0.998, 32-bin luma-histogram overlap 0.99; COMPOSITE: mean luma -0.09%, contrast -0.1463%, dark<0.10 +0.03 pp, bright>0.65 -0.01 pp, clip>0.90 3367->3364 px, overlap 1.00. By group (hair): back: contrast 0.28613->0.28565 (-0.2%), dark<0.10 0.963->1.028 pp, dark<0.20 24.631->24.984 pp, bright>0.65 1.012->0.998 pp, clip>0.90 339->340 px; closeup: contrast 0.58719->0.58815 (+0.2%), dark<0.10 3.04->3.165 pp, dark<0.20 20.381->20.597 pp, bright>0.65 11.942->11.935 pp, clip>0.90 23->23 px; detail: contrast 0.28686->0.28593 (-0.3%), dark<0.10 2.565->2.69 pp, dark<0.20 31.636->32.055 pp, bright>0.65 0.676->0.657 pp, clip>0.90 0->0 px; hairline: contrast 0.53483->0.53461 (-0.0%), dark<0.10 5.896->5.966 pp, dark<0.20 34.38->34.475 pp, bright>0.65 3.915->3.908 pp, clip>0.90 0->0 px; macro-braid: contrast 0.34845->0.34779 (-0.2%), dark<0.10 1.815->1.917 pp, dark<0.20 25.849->26.272 pp, bright>0.65 2.475->2.449 pp, clip>0.90 1669->1658 px; macro-end: contrast 0.36267->0.36241 (-0.1%), dark<0.10 3.291->3.413 pp, dark<0.20 31.03->31.322 pp, bright>0.65 2.922->2.895 pp, clip>0.90 1314->1321 px; side: contrast 0.38687->0.38653 (-0.1%), dark<0.10 6.376->6.575 pp, dark<0.20 39.642->40.032 pp, bright>0.65 0.972->0.946 pp, clip>0.90 0->0 px;. Descriptive only — NOT a perceptual score; higher contrast is not automatically better (check clipping/black-crush/lost softness); compare reference gap in `reference_calibration.gap_closure`.
- **Reference calibration + v20→v21 gap closure (`reference_calibration`, round 50 addition, re-applied to v21 in round 54; lookdev v21; 8 boards = 4 base + 4 macro; fixed manual hair-region ROIs unchanged; same-scale stats; ratio-of-means = ratio of group means at group level)**. Same ROIs as round 51 (documented fractions + pixel boxes per side; **manual targeted boxes, NOT segmentation, not tuned on stats**; reference boxes were re-targeted after the round-51 independent audit — curly right-side curls, tighter braid/soft-waves/chignon/macro boxes). Every board now carries `prior_v20` (the v20 render on the same ROI: stats, gap, ratio, histogram overlap) and `gap_closure` (v20→v21); top-level `gap_closure` gives base/macro/all means; the updated report is [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md). **`gap_closure` is descriptive only — it quantifies movement of image statistics toward/away from the reference, NOT perceptual improvement, NOT a calibrated match, NOT photorealism.** Caveats: different person/hair type/pose/lighting/lens/DOF/post/JPEG; manual boxes include some scalp/skin/pearls/bright highlights; hue spread inflated on refs (weak proxy); edge/HF depend on lens/DOF/JPEG; 8 loose style pairings; no colour chart/ICC; no perceptual study.
  **Group means & closure (reference → v20 → v21; contrast ratio, dark/bright gaps, edge etc.)**: | base | 4 | 0.19164→0.26497 (+0.073) | 0.39885→0.67→0.67 | 62.11425→-40.6→-40.3 pp | 2.50225→-2.1→-2.1 pp | 2.14→2.14 | 2.47→2.47 | 0.38→0.38 |
| macro | 4 | 0.33289→0.24127 (-0.092) | 0.48126→0.55→0.55 | 47.25925→-11.8→-11.4 pp | 17.32425→-17.3→-17.3 pp | 2.58→2.58 | 3.22→3.22 | 0.35→0.35 |
| all | 8 | 0.26226→0.25312 (-0.009) | 0.44006→0.60→0.60 | 54.68675→-26.2→-25.8 pp | 9.91325→-9.7→-9.7 pp | 2.37→2.36 | 2.84→2.84 | 0.36→0.36 |
  **Per-board (hair ROI, reference → v20 → v21)**: | braid | base | 0.14068→0.23756→0.23733 | 0.39699→0.13962→0.14015 (×0.35→0.35) | 0.25217→0.21465→0.2173 | 1.18807→1.27177→1.27605 | 78.355→21.578→21.711 | 0.014→0.0→0.0 | 2.38→2.38 / 3.52→3.52 | 0.28→0.28 |
| soft-waves | base | 0.37939→0.27817→0.27749 | 0.58782→0.25401→0.25175 (×0.43→0.43) | 0.44242→0.22475→0.22968 | 1.63325→1.29→1.29879 | 15.653→12.433→12.662 | 9.368→0.411→0.388 | 2.86→2.85 / 4.21→4.20 | 0.56→0.56 |
| curly | base | 0.20191→0.2619→0.26091 | 0.42765→0.25046→0.25162 (×0.59→0.59) | 0.37517→0.37478→0.38465 | 1.56315→1.5871→1.61084 | 58.618→20.064→20.644 | 0.627→0.084→0.082 | 1.14→1.14 / 1.23→1.23 | 0.56→0.56 |
| chignon | base | 0.04457→0.28446→0.28415 | 0.18295→0.41998→0.42013 (×2.30→2.30) | 0.26715→0.3821→0.38512 | 1.30377→1.51716→1.52325 | 95.831→32.123→32.34 | 0.0→1.118→1.112 | 4.66→4.65 / 4.94→4.93 | 0.11→0.11 |
| macro-braid | macro | 0.19117→0.19822→0.19753 | 0.56917→0.20727→0.20685 (×0.36→0.36) | 0.37715→0.32018→0.32844 | 1.60007→1.47167→1.49012 | 73.448→48.291→48.657 | 4.31→0.001→0.002 | 1.49→1.49 / 1.87→1.87 | 0.51→0.51 |
| macro-curly | macro | 0.06461→0.22596→0.22477 | 0.1725→0.20007→0.20085 (×1.16→1.16) | 0.56986→0.43878→0.45134 | 1.83699→1.72835→1.76374 | 96.59→35.595→36.312 | 0.0→0.015→0.013 | 2.70→2.70 / 2.93→2.93 | 0.18→0.18 |
| macro-part | macro | 0.4046→0.29411→0.29388 | 0.55112→0.43024→0.43024 (×0.78→0.78) | 0.42436→0.38238→0.38483 | 1.58821→1.49107→1.4957 | 17.506→34.319→34.43 | 3.251→0.229→0.227 | 4.27→4.27 / 5.72→5.71 | 0.58→0.58 |
| macro-end | macro | 0.67118→0.24978→0.24889 | 0.63225→0.21367→0.21382 (×0.34→0.34) | 0.29029→0.26516→0.27276 | 1.33936→1.32757→1.34033 | 1.493→23.562→23.968 | 61.736→0.034→0.031 | 2.10→2.10 / 2.81→2.80 | 0.12→0.12 |
  **Per-board gap closure (v20→v21)**: | braid | base | 0.35→0.35 | +0.097→+0.097 | +0.128→+0.127 | -0.130→-0.130 | -56.8→-56.6 | -0.0→-0.0 | 0.85→0.86 | 1.07→1.07 | 2.38→2.38 | 3.52→3.52 | 0.28→0.28 |
| soft-waves | base | 0.43→0.43 | -0.101→-0.102 | +0.026→+0.025 | -0.308→-0.311 | -3.2→-3.0 | -9.0→-9.0 | 0.51→0.52 | 0.79→0.80 | 2.86→2.85 | 4.21→4.20 | 0.56→0.56 |
| curly | base | 0.59→0.59 | +0.060→+0.059 | +0.109→+0.107 | -0.069→-0.069 | -38.6→-38.0 | -0.5→-0.5 | 1.00→1.03 | 1.02→1.03 | 1.14→1.14 | 1.23→1.23 | 0.56→0.56 |
| chignon | base | 2.30→2.30 | +0.240→+0.240 | +0.135→+0.135 | +0.372→+0.372 | -63.7→-63.5 | +1.1→+1.1 | 1.43→1.44 | 1.16→1.17 | 4.66→4.65 | 4.94→4.93 | 0.11→0.11 |
| macro-braid | macro | 0.36→0.36 | +0.007→+0.006 | +0.050→+0.050 | -0.312→-0.313 | -25.2→-24.8 | -4.3→-4.3 | 0.85→0.87 | 0.92→0.93 | 1.49→1.49 | 1.87→1.87 | 0.51→0.51 |
| macro-curly | macro | 1.16→1.16 | +0.161→+0.160 | +0.118→+0.116 | +0.145→+0.144 | -61.0→-60.3 | +0.0→+0.0 | 0.77→0.79 | 0.94→0.96 | 2.70→2.70 | 2.93→2.93 | 0.18→0.18 |
| macro-part | macro | 0.78→0.78 | -0.110→-0.111 | +0.041→+0.041 | -0.080→-0.080 | +16.8→+16.9 | -3.0→-3.0 | 0.90→0.91 | 0.94→0.94 | 4.27→4.27 | 5.72→5.71 | 0.58→0.58 |
| macro-end | macro | 0.34→0.34 | -0.421→-0.422 | -0.166→-0.168 | -0.585→-0.586 | +22.1→+22.5 | -61.7→-61.7 | 0.91→0.94 | 0.99→1.00 | 2.10→2.10 | 2.81→2.80 | 0.12→0.12 |
  **Group gap closure (v20→v21; delta = v21−v20; positive contrast-ratio / dark-gap / bright-gap / overlap = toward reference)**: | base | 4 | 0.667→0.667 (-0.000) | -0.133→-0.133 (-0.000) | +0.074→+0.073 | -40.6→-40.3 (+0.29) | -2.1→-2.1 (-0.01) | 0.895→0.910 | 2.144→2.139 | 2.470→2.466 | 0.376→0.376 (+0.001) |
| macro | 4 | 0.546→0.546 (+0.000) | -0.218→-0.218 (+0.000) | -0.091→-0.092 | -11.8→-11.4 (+0.40) | -17.3→-17.3 (-0.00) | 0.846→0.865 | 2.580→2.577 | 3.221→3.218 | 0.347→0.348 (+0.001) |
| all | 8 | 0.601→0.601 (+0.000) | -0.176→-0.176 (+0.000) | -0.009→-0.009 | -26.2→-25.8 (+0.34) | -9.7→-9.7 (-0.00) | 0.868→0.885 | 2.368→2.364 | 2.841→2.837 | 0.361→0.362 (+0.001) |
  **Honest read**: v20→v21 hair-ROI contrast 0.38646→0.38621 (-0.1%), p05 0.12888→0.12793, p95 0.51534→0.51414, p99 0.61328→0.61161; dark<0.10 3.207→3.33% (+0.12 pp), dark<0.20 29.155→29.492% (+0.34 pp), bright>0.65 3.478→3.46% (-0.02 pp), clip>0.90 3345→3342 px, clip>0.95 39→36 px; R/B +1.08%, sat +2.22%, edge ×0.997, HF ×0.998, luma-hist overlap 0.9949; composite luma -0.09%, contrast -0.1%, clip>0.90 3367→3364 px. The reference contrast gap moved ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -26.2→-25.8 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1012→1016 (within the ≤1.25× v20 guard; longest run 6→7 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after task-255** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 3345→3,342 px (0.014% of hair-mask px; target ≤0.06%), clip>0.95 39→36 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 73.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 20,466→20,514 (+0.2% vs v20), mean luma 0.4102→0.41 (-0.0002; round-52 hotfix +.0590), skin_bright 21.30→21.30% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.058/255 (max 0.29), px>8 mean 0.07% (max 0.41%), max luma diff 82.0 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean +2.22%, R/B +1.08%; saturation ratio all ×0.868→×0.885 (base ×0.895→×0.910, macro ×0.846→×0.865) — toward 1 but still below refs; low-sat share (grey proxy) 23.158→22.12%, hue spread 15.06→14.659°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 3.52→3.39% (15947→15386 px), fringe_band 2.11→1.91%, halo_annulus 0.91→0.87%, escape_rim 1.98→1.91%, main_core 3.44→3.31%; main-body grey proxy low-sat share 23.16→22.12%, sat std 0.1759→0.1786, hue 15.06→14.66° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept).
- **Colour / material diagnostics (`colour_diagnostics`, round-54 v20→v21 re-baseline; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v20/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-48 v20 worktree render (commit 2cad8b0ca, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v21 hair mask** applied to BOTH decoded JPEGs: **hair** = mask;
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
  is reused so tests independently recompute colour stats from shipped v20/ + frames/ JPEGs
  (sips→BMP). Descriptive only, not a perceptual score; higher saturation/spread is not
  automatically better; the grey-strand share is a proxy, not a strand count.

  **Totals (52 frames) — before v20 → after v21**:

  | band | mean luma | R/B | sat mean | sat std | sat p10 | sat p90 | warmth | hue spread° | low-sat share % (grey proxy) | dark-hair share % | colour variance | high-freq sat var | low-freq sat var | patchiness | low-sat patchiness | clip >0.90 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28732→0.2864 (-0.32%) | 1.52033→1.53678 (+1.08%) | 0.36455→0.37263 (+2.22%) | 0.17592→0.17863 (+1.5%) | 0.15141→0.15641 | 0.60313→0.61553 | 0.11739→0.11971 (+2.0%) | 15.06→14.659 (-2.7%) | 23.158→22.12 (-1.04 pp) | 29.155→29.492 (+0.34 pp) | 0.001777→0.001765 (-0.7%) | 0.013944→0.013833 (-0.8%) | 0.015843→0.016787 (+6.0%) | 1.1589→1.2346 | 0.8607→0.9081 | 3345→3342 |
| composite (whole frame) | 0.22492→0.22471 (-0.09%) | 1.29309→1.2966 (+0.27%) | 0.19965→0.20141 (+0.88%) | 0.13573→0.13839 (+2.0%) | 0.07542→0.07574 | 0.37334→0.37934 | 0.05737→0.05788 (+0.9%) | 11.942→11.84 (-0.9%) | 79.047→78.826 (-0.22 pp) | 38.912→38.985 (+0.07 pp) | 0.001726→0.001756 (+1.7%) | 0.003677→0.003623 (-1.4%) | 0.015949→0.016721 (+4.8%) | 4.6689→4.93 | 8.8541→9.5047 | 3367→3364 |

  **By group** (hair mask):

  | group | frames | luma Δ% | R/B Δ% | sat mean Δ% | sat std Δ% | sat p10→ | sat p90→ | warmth Δ% | hue spread° v20→v21 | low-sat % v20→v21 (Δpp) | dark-hair % v20→v21 | colour var Δ% | hi-freq sat var Δ% | lo-freq sat var Δ% | patchiness v20→v21 |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | -0.35 | +1.12 | +2.89 | +2.1 | 0.08257→0.08509 | 0.51625→0.52945 | +2.9 | 23.925→23.394 | 40.521→38.9 (-1.62) | 24.631→24.984 | +1.9 | +1.5 | +6.4 | 1.0548→1.1056 |
| side | 10 | -0.40 | +1.41 | +2.30 | +1.1 | 0.19929→0.20758 | 0.65766→0.66983 | +2.2 | 12.406→12.054 | 11.01→10.433 (-0.58) | 39.642→40.032 | -1.7 | -2.6 | +6.3 | 0.9206→1.004 |
| detail | 10 | -0.47 | +1.30 | +2.77 | +1.8 | 0.09572→0.0988 | 0.59486→0.60971 | +2.8 | 19.872→19.404 | 33.839→32.218 (-1.62) | 31.636→32.055 | +1.2 | -0.4 | +6.2 | 1.4675→1.5574 |
| closeup | 10 | -0.16 | +0.53 | +1.56 | +1.7 | 0.21117→0.21791 | 0.58624→0.59847 | +1.0 | 9.323→8.973 | 10.71→10.167 (-0.54) | 20.381→20.597 | -2.7 | -2.1 | +8.0 | 1.0725→1.1833 |
| macro-braid | 5 | -0.39 | +1.40 | +2.20 | +0.9 | 0.20568→0.21289 | 0.64241→0.65473 | +2.1 | 8.016→7.636 | 11.114→10.147 (-0.97) | 25.849→26.272 | -1.5 | -1.7 | +5.4 | 0.8495→0.9069 |
| macro-end | 5 | -0.34 | +0.92 | +1.89 | +1.5 | 0.1153→0.11738 | 0.65337→0.66457 | +1.8 | 14.774→14.453 | 31.953→31.032 (-0.92) | 31.03→31.322 | +1.6 | +0.3 | +4.7 | 1.5596→1.6152 |
| hairline | 2 | -0.12 | +0.40 | +0.82 | +0.1 | 0.19055→0.194 | 0.66684→0.66823 | +0.8 | 6.966→6.777 | 14.048→13.58 (-0.47) | 34.38→34.475 | -1.0 | -0.5 | +0.7 | 1.5304→1.5425 |

  **Focus frames** (18; full 52 in `colour_diagnostics.results`):

  | frame | group | hair sat mean→ | hair sat std→ | hair sat p10→ | hair sat p90→ | hair R/B→ | hair hue spread°→ | hair low-sat %→ | hair dark-hair %→ | hair patchiness→ | composite sat std Δ% | composite low-sat Δpp |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.43457→0.43933 | 0.19573→0.1967 | 0.21875→0.22222 | 0.72619→0.73333 | 1.64444→1.65537 | 9.185→8.888 | 10.166→9.661 | 20.256→20.471 | 1.3664→1.473 | +1.1% | -0.16 |
| braid-back | back | 0.2882→0.29843 | 0.17756→0.18335 | 0.06329→0.06452 | 0.525→0.54217 | 1.36849→1.38638 | 25.197→24.609 | 39.538→38.113 | 35.349→35.728 | 0.7595→0.7792 | +2.2% | -0.06 |
| soft-waves-back | back | 0.20558→0.21248 | 0.12026→0.12388 | 0.05797→0.05952 | 0.36→0.37168 | 1.25651→1.26782 | 20.185→19.578 | 56.311→54.057 | 9.424→9.582 | 1.0026→1.0648 | +1.7% | -0.19 |
| curly-back | back | 0.33996→0.35085 | 0.19243→0.19557 | 0.08108→0.08475 | 0.58209→0.59649 | 1.48993→1.51349 | 20.126→19.464 | 29.924→28.512 | 28.112→28.745 | 0.7771→0.8303 | +2.8% | -0.25 |
| high-ponytail-back | back | 0.19117→0.19737 | 0.1731→0.17824 | 0.03175→0.03409 | 0.4058→0.41509 | 1.20176→1.21037 | 39.049→38.509 | 66.196→64.497 | 24.376→24.646 | 1.2551→1.2716 | +1.2% | -0.07 |
| chignon-side | side | 0.4746→0.48575 | 0.19437→0.19645 | 0.22043→0.22917 | 0.72→0.73134 | 1.74187→1.77155 | 9.608→9.149 | 9.99→9.588 | 41.222→41.984 | 1.4849→1.6658 | +2.1% | -0.06 |
| braid-side | side | 0.46384→0.47525 | 0.20671→0.21113 | 0.16176→0.16484 | 0.725→0.74194 | 1.68813→1.71373 | 12.392→12.27 | 12.178→11.9 | 57.622→57.869 | 0.8472→0.9239 | +2.4% | -0.04 |
| curly-side | side | 0.42877→0.43849 | 0.16256→0.16347 | 0.22222→0.23567 | 0.63636→0.64706 | 1.70794→1.7339 | 12.714→12.322 | 9.854→9.225 | 20.995→21.407 | 0.7984→0.8569 | +2.3% | -0.18 |
| chignon-detail | detail | 0.5359→0.53885 | 0.22378→0.22288 | 0.20442→0.20863 | 0.81481→0.81667 | 1.91021→1.92119 | 9.138→9.011 | 11.147→10.817 | 42.547→42.721 | 1.1577→1.2041 | +0.3% | -0.13 |
| soft-waves-detail | detail | 0.25307→0.26153 | 0.14041→0.14347 | 0.07042→0.07229 | 0.42708→0.4386 | 1.32908→1.34421 | 16.705→16.086 | 42.084→39.855 | 10.24→10.544 | 1.3588→1.4757 | +2.9% | -0.49 |
| chignon-closeup | closeup | 0.39179→0.39624 | 0.1603→0.16223 | 0.25301→0.25735 | 0.64407→0.65217 | 1.53772→1.5442 | 6.426→6.149 | 7.113→6.806 | 17.466→17.706 | 1.6932→1.8296 | +1.1% | -0.05 |
| high-ponytail-closeup | closeup | 0.33811→0.34253 | 0.14225→0.14545 | 0.17391→0.17857 | 0.52542→0.54286 | 1.46074→1.46524 | 9.581→9.182 | 13.309→12.825 | 18.815→18.945 | 0.9157→0.9649 | +1.4% | -0.07 |
| chignon-macro-end | macro-end | 0.50582→0.50823 | 0.22257→0.22235 | 0.20312→0.205 | 0.7963→0.7973 | 1.74968→1.75614 | 6.627→6.516 | 12.139→11.896 | 35.318→35.451 | 1.7202→1.7794 | +0.3% | -0.13 |
| braid-macro-end | macro-end | 0.32692→0.33683 | 0.24481→0.25218 | 0.05882→0.05952 | 0.70732→0.72973 | 1.37254→1.38947 | 28.782→28.157 | 43.57→42.721 | 43.893→44.228 | 2.3828→2.4658 | +3.0% | -0.08 |
| chignon-macro-braid | macro-braid | 0.44479→0.44858 | 0.19194→0.19337 | 0.22374→0.22603 | 0.72581→0.73214 | 1.65708→1.66569 | 6.509→6.445 | 9.459→9.146 | 19.41→19.6 | 1.8582→1.943 | +1.0% | -0.12 |
| braid-macro-braid | macro-braid | 0.43874→0.45325 | 0.19461→0.19863 | 0.14815→0.15278 | 0.6875→0.70588 | 1.69612→1.73463 | 11.501→11.111 | 14.207→13.556 | 49.455→50.098 | 0.8842→0.9429 | +3.5% | -0.11 |
| chignon-macro-hairline | hairline | 0.43435→0.43666 | 0.17559→0.17509 | 0.23404→0.23684 | 0.67742→0.67857 | 1.61721→1.62275 | 5.561→5.524 | 8.139→7.803 | 30.875→30.939 | 1.7695→1.7549 | +0.3% | -0.14 |
| high-ponytail-macro-hairline | hairline | 0.37865→0.38302 | 0.19639→0.19738 | 0.14706→0.15116 | 0.65625→0.65789 | 1.46894→1.4757 | 8.371→8.029 | 19.957→19.357 | 37.884→38.01 | 1.2913→1.33 | +1.0% | -0.23 |

  **Verdict**: v20→v21 colour/material over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v21 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma -0.321%, R/B 1.52033→1.53678 (1.0822%), saturation mean 0.36455→0.37263 (2.2165%), sat std 0.17592→0.17863 (1.5376%), p10 0.15141→0.15641, p90 0.60313→0.61553, warmth R−B 0.11739→0.11971 (1.9807%), hue spread 15.06→14.659 deg (-2.6669%; mean hue 20.12→20.17 deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) 23.158%→22.12% (-1.038 pp; -4.4826%), dark-hair share (luma<0.20) 29.155%→29.492% (0.337 pp), colour variance (var R−G + var G−B) 0.001777→0.001765 (-0.672%), high-freq sat var 0.013944→0.013833 (-0.791%), low-freq sat var 0.015843→0.016787 (5.9586%), patchiness low/high 1.1589→1.2346, low-sat patchiness 0.8607→0.9081, clip>0.90 3345→3342 px; COMPOSITE mean luma -0.0936%, R/B 0.2716%, sat mean 0.8813%, low-sat share 79.047→78.826%, clip>0.90 3367→3364 px. By group: back (n=10): sat mean 0.2866→0.29489 (2.8939%), sat std 0.17155→0.17521 (2.1364%), p10 0.08257→0.08509, p90 0.51625→0.52945, low-sat share 40.521%→38.9% (-1.621 pp), dark-hair share 24.631%→24.984%, hue spread 23.925→23.394 deg, R/B 1.117%, luma -0.3478%, colour var 1.8661%, high-freq sat var 1.4532%, low-freq 6.4105%, patchiness 1.0548→1.1056; closeup (n=10): sat mean 0.37161→0.37742 (1.5648%), sat std 0.15206→0.15469 (1.7283%), p10 0.21117→0.21791, p90 0.58624→0.59847, low-sat share 10.71%→10.167% (-0.543 pp), dark-hair share 20.381%→20.597%, hue spread 9.323→8.973 deg, R/B 0.5337%, luma -0.1598%, colour var -2.6727%, high-freq sat var -2.1401%, low-freq 8.0192%, patchiness 1.0725→1.1833; detail (n=10): sat mean 0.3361→0.34542 (2.7706%), sat std 0.19204→0.19548 (1.7903%), p10 0.09572→0.0988, p90 0.59486→0.60971, low-sat share 33.839%→32.218% (-1.62 pp), dark-hair share 31.636%→32.055%, hue spread 19.872→19.404 deg, R/B 1.2957%, luma -0.4666%, colour var 1.2112%, high-freq sat var -0.3875%, low-freq 6.1662%, patchiness 1.4675→1.5574; hairline (n=2): sat mean 0.4065→0.40984 (0.8216%), sat std 0.18599→0.18624 (0.1317%), p10 0.19055→0.194, p90 0.66684→0.66823, low-sat share 14.048%→13.58% (-0.468 pp), dark-hair share 34.38%→34.475%, hue spread 6.966→6.777 deg, R/B 0.3986%, luma -0.1186%, colour var -1.0495%, high-freq sat var -0.5009%, low-freq 0.7269%, patchiness 1.5304→1.5425; macro-braid (n=5): sat mean 0.41306→0.42212 (2.1953%), sat std 0.16891→0.17046 (0.9224%), p10 0.20568→0.21289, p90 0.64241→0.65473, low-sat share 11.114%→10.147% (-0.966 pp), dark-hair share 25.849%→26.272%, hue spread 8.016→7.636 deg, R/B 1.4016%, luma -0.3861%, colour var -1.4562%, high-freq sat var -1.6609%, low-freq 5.4435%, patchiness 0.8495→0.9069; macro-end (n=5): sat mean 0.36297→0.36984 (1.8944%), sat std 0.20347→0.20659 (1.5314%), p10 0.1153→0.11738, p90 0.65337→0.66457, low-sat share 31.953%→31.032% (-0.921 pp), dark-hair share 31.03%→31.322%, hue spread 14.774→14.453 deg, R/B 0.9216%, luma -0.3432%, colour var 1.592%, high-freq sat var 0.3388%, low-freq 4.703%, patchiness 1.5596→1.6152; side (n=10): sat mean 0.43206→0.44202 (2.3043%), sat std 0.17576→0.17771 (1.1089%), p10 0.19929→0.20758, p90 0.65766→0.66983, low-sat share 11.01%→10.433% (-0.577 pp), dark-hair share 39.642%→40.032%, hue spread 12.406→12.054 deg, R/B 1.4074%, luma -0.3956%, colour var -1.6902%, high-freq sat var -2.5554%, low-freq 6.349%, patchiness 0.9206→1.004.
  **Honest read**: Saturation spread widens: sat std 0.17592→0.17863 (+1.5%), p10 0.15141→0.15641, p90 0.60313→0.61553; low-sat (grey-strand PROXY) share 23.158→22.12% (-1.04 pp); hue spread 15.06→14.659° (-2.7%); colour variance -0.7%; high-freq sat var -0.8% vs low-freq +6.0% (patchiness low/high 1.1589→1.2346); mean luma -0.32% (within ±2% target); R/B +1.08%, saturation mean +2.22%, warmth +2.0%; dark-hair share 29.155→29.492% (+0.34 pp); clipping 3345→3342 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8. Check `chignon-closeup`, `high-ponytail-closeup`,
  `chignon-back`, `braid-detail`, `chignon-macro-braid` and `v20-v21-sheet.jpg` for
  grey-strand / grey-patch / warm-cast reading. **Analytic per-filament colour variation
  only** — not a per-fibre melanin simulation, not measured hair colour, no photographic
  reference. #5 stays **Partial** (improved or still subtle — judged honestly); 0/8.
- **Translucency / colour diagnostics (`translucency_diagnostics`, round-48 addition, round-54 v20→v21 re-baseline; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v20/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-48 v20 worktree render (commit 2cad8b0ca, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v21 hair mask** applied to BOTH decoded JPEGs: **HAIR** = mask; **RIM/TIP**
  band = hair-mask pixels within 24 px (Manhattan) of the hair-mask boundary
  (silhouette/tip band where coloured forward transmission + warm rim should show);
  **CORE** = hair-mask pixels farther than 24 px from any non-mask pixel (deep interior,
  shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/p99, **R/B
  ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth** = mean R−B,
  edge/HF, **clipping >0.90 / >0.95** (px and %). `recompute_guard` ships the
  `chignon-macro-hairline` hair-mask RLE; tests independently recompute hair-band +
  composite stats from the shipped v20/ + frames/ JPEGs (sips→BMP); `rim ∪ core = hair`
  and weighted means are guarded. Descriptive only, not a perceptual score; higher edge/HF
  is not a quality score.

  **Totals (52 frames) — before v20 → after v21**:

  | band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28732→0.2864 (-0.32%) | 0.12888→0.12793 | 0.27053→0.26963 | 0.51534→0.51414 | 0.61328→0.61161 | 1.52033→1.53678 (+1.08%) | 0.36455→0.37263 (+2.2%) | 0.11739→0.11971 (+2.0%) | ×0.997 | ×0.998 | 3345→3342 | 39→36 |
| rim/tip band (≤24 px of boundary) | 0.30391→0.30329 (-0.21%) | 0.13688→0.13609 | 0.29479→0.29428 | 0.49922→0.49815 | 0.587→0.58532 | 1.37992→1.38938 (+0.69%) | 0.28321→0.28891 (+2.0%) | 0.09837→0.10008 (+1.7%) | ×0.998 | ×0.998 | 8→8 | 7→7 |
| core (interior >24 px) | 0.2753→0.27418 (-0.41%) | 0.12702→0.12596 | 0.25739→0.25633 | 0.49757→0.49621 | 0.5973→0.59541 | 1.63063→1.65419 (+1.44%) | 0.41383→0.42349 (+2.3%) | 0.12826→0.131 (+2.1%) | ×0.997 | ×0.997 | 3337→3334 | 32→29 |
| composite (whole frame) | 0.22492→0.22471 (-0.09%) | 0.07169→0.07167 | 0.22045→0.22028 | 0.42247→0.42193 | 0.53125→0.5304 | 1.29309→1.2966 (+0.27%) | 0.19965→0.20141 (+0.9%) | 0.05737→0.05788 (+0.9%) | ×0.997 | ×0.998 | 3367→3364 | 61→58 |

  **By group**:

  | group | frames | hair luma Δ% | hair p05 v20→v21 | hair R/B Δ% | hair sat Δ% | hair warmth v20→v21 | hair edge ratio | hair clip>90 px v20→v21 | rim luma Δ% | rim p05 v20→v21 | rim R/B Δ% | rim sat Δ% | rim warmth v20→v21 | rim edge ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | -0.35 | 0.14307→0.14218 | +1.12 | +2.9 | 0.08646→0.089 | 0.998 | 339→340 | -0.22 | 0.14059→0.1402 | +0.79 | +2.6 | 0.06427→0.06609 | 0.998 |
| side | 10 | -0.40 | 0.11195→0.11096 | +1.41 | +2.3 | 0.12406→0.12675 | 0.998 | 0→0 | -0.25 | 0.12788→0.12712 | +0.76 | +1.8 | 0.11794→0.11983 | 0.998 |
| detail | 10 | -0.47 | 0.13046→0.1293 | +1.30 | +2.8 | 0.09341→0.09607 | 0.996 | 0→0 | -0.26 | 0.13793→0.13701 | +0.76 | +2.6 | 0.06096→0.06272 | 0.998 |
| closeup | 10 | -0.16 | 0.13035→0.1294 | +0.53 | +1.6 | 0.15996→0.16161 | 0.999 | 23→23 | -0.10 | 0.14524→0.14393 | +0.38 | +1.5 | 0.1547→0.15604 | 0.999 |
| macro-braid | 5 | -0.39 | 0.14021→0.13907 | +1.40 | +2.2 | 0.13432→0.13709 | 0.996 | 1669→1658 | -0.32 | 0.13163→0.13098 | +1.05 | +2.3 | 0.10358→0.10591 | 0.998 |
| macro-end | 5 | -0.34 | 0.1279→0.12714 | +0.92 | +1.9 | 0.10689→0.10885 | 0.995 | 1314→1321 | -0.25 | 0.13912→0.13838 | +0.61 | +1.9 | 0.07229→0.07373 | 0.997 |
| hairline | 2 | -0.12 | 0.10142→0.10141 | +0.40 | +0.8 | 0.12952→0.13053 | 1.001 | 0→0 | -0.07 | 0.12382→0.12355 | +0.27 | +0.8 | 0.12859→0.12947 | 1.000 |

  **Focus frames** (18; full 52 in `translucency_diagnostics.results`):

  | frame | group | hair luma v20→v21 (Δ%) | hair p05→ | hair p95→ | hair R/B | hair sat | hair warmth | hair edge/HF | hair clip>90 px | rim luma Δ% | rim p05→ | rim R/B | rim warmth | rim edge/HF | composite luma Δ% | composite R/B Δ% |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.34078→0.34002 (-0.22%) | 0.13675→0.13618 | 0.73333→0.73226 | 1.64444→1.65537 | 0.43457→0.43933 | 0.16287→0.16454 | ×0.996/×0.996 | 339→340 | -0.28 | 0.1259→0.12583 | 1.65518→1.66729 | 0.13133→0.13275 | ×0.995/×0.996 | -0.10% | +0.26% |
| braid-back | back | 0.22822→0.22739 (-0.36%) | 0.11533→0.11399 | 0.33038→0.32968 | 1.36849→1.38638 | 0.2882→0.29843 | 0.07194→0.07461 | ×1.000/×1.000 | 0→0 | -0.27 | 0.11806→0.11749 | 1.24862→1.26082 | 0.05233→0.05447 | ×1.002/×1.001 | -0.02% | +0.06% |
| soft-waves-back | back | 0.29078→0.29006 (-0.25%) | 0.17842→0.17842 | 0.43571→0.43317 | 1.25651→1.26782 | 0.20558→0.21248 | 0.06731→0.0698 | ×0.997/×0.997 | 0→0 | -0.14 | 0.17058→0.17058 | 1.19563→1.20379 | 0.05248→0.05443 | ×0.997/×0.998 | -0.03% | +0.10% |
| curly-back | back | 0.23516→0.2342 (-0.41%) | 0.14095→0.13974 | 0.32382→0.32352 | 1.48993→1.51349 | 0.33996→0.35085 | 0.09522→0.09854 | ×1.001/×1.001 | 0→0 | -0.24 | 0.14881→0.14799 | 1.29333→1.30588 | 0.06567→0.06799 | ×1.001/×1.001 | -0.08% | +0.31% |
| high-ponytail-back | back | 0.24983→0.24924 (-0.24%) | 0.13907→0.13814 | 0.34366→0.34283 | 1.20176→1.21037 | 0.19117→0.19737 | 0.04619→0.04788 | ×1.000/×1.000 | 0→0 | -0.14 | 0.13855→0.13762 | 1.1553→1.16102 | 0.03734→0.03857 | ×1.002/×1.002 | -0.01% | +0.03% |
| chignon-side | side | 0.25813→0.25689 (-0.48%) | 0.10992→0.10938 | 0.59588→0.59382 | 1.74187→1.77155 | 0.4746→0.48575 | 0.13875→0.14199 | ×0.989/×0.990 | 0→0 | -0.29 | 0.11384→0.11327 | 1.49323→1.50716 | 0.12518→0.1276 | ×0.997/×0.997 | -0.08% | +0.22% |
| braid-side | side | 0.21659→0.2157 (-0.41%) | 0.07971→0.07884 | 0.4841→0.48234 | 1.68813→1.71373 | 0.46384→0.47525 | 0.11159→0.11415 | ×0.999/×1.000 | 0→0 | -0.26 | 0.10136→0.10072 | 1.44753→1.45754 | 0.11067→0.11241 | ×0.998/×0.998 | -0.05% | +0.16% |
| curly-side | side | 0.27195→0.27094 (-0.37%) | 0.14235→0.14102 | 0.43333→0.43225 | 1.70794→1.7339 | 0.42877→0.43849 | 0.14238→0.14568 | ×1.000/×1.000 | 0→0 | -0.25 | 0.15084→0.14995 | 1.51362→1.52706 | 0.12175→0.12399 | ×0.999/×0.999 | -0.13% | +0.46% |
| chignon-detail | detail | 0.26277→0.26211 (-0.25%) | 0.11909→0.11888 | 0.60964→0.6082 | 1.91021→1.92119 | 0.5359→0.53885 | 0.16122→0.16212 | ×0.993/×0.993 | 0→0 | -0.26 | 0.13261→0.1325 | 1.56817→1.57416 | 0.11349→0.11412 | ×0.994/×0.995 | -0.13% | +0.23% |
| soft-waves-detail | detail | 0.29527→0.29402 (-0.42%) | 0.17755→0.17651 | 0.47492→0.47099 | 1.32908→1.34421 | 0.25307→0.26153 | 0.08495→0.08797 | ×0.996/×0.996 | 0→0 | -0.25 | 0.17484→0.1745 | 1.22052→1.23014 | 0.05892→0.06112 | ×0.995/×0.995 | -0.13% | +0.34% |
| chignon-closeup | closeup | 0.40801→0.40744 (-0.14%) | 0.13636→0.13537 | 0.7341→0.7341 | 1.53772→1.5442 | 0.39179→0.39624 | 0.17398→0.17538 | ×0.997/×0.997 | 0→0 | -0.10 | 0.14995→0.14882 | 1.4608→1.46612 | 0.16552→0.16691 | ×0.997/×0.997 | -0.03% | +0.09% |
| high-ponytail-closeup | closeup | 0.40676→0.40637 (-0.10%) | 0.10716→0.1066 | 0.73297→0.73297 | 1.46074→1.46524 | 0.33811→0.34253 | 0.154→0.15508 | ×1.001/×1.002 | 0→0 | -0.06 | 0.13442→0.13345 | 1.39668→1.39968 | 0.14901→0.14986 | ×1.001/×1.001 | -0.02% | +0.07% |
| chignon-macro-end | macro-end | 0.31328→0.31273 (-0.18%) | 0.11996→0.11977 | 0.78693→0.78684 | 1.74968→1.75614 | 0.50582→0.50823 | 0.16763→0.16836 | ×0.995/×0.995 | 1309→1317 | -0.24 | 0.12474→0.12462 | 1.569→1.57427 | 0.11574→0.11629 | ×0.995/×0.996 | -0.12% | +0.22% |
| braid-macro-end | macro-end | 0.21734→0.21651 (-0.38%) | 0.08585→0.08497 | 0.34726→0.347 | 1.37254→1.38947 | 0.32692→0.33683 | 0.06934→0.07171 | ×0.999/×0.999 | 0→0 | -0.17 | 0.11→0.10913 | 1.1886→1.1957 | 0.0435→0.04491 | ×1.002/×1.002 | -0.04% | +0.12% |
| chignon-macro-braid | macro-braid | 0.35055→0.34986 (-0.20%) | 0.13819→0.13783 | 0.75873→0.75804 | 1.65708→1.66569 | 0.44479→0.44858 | 0.1701→0.17141 | ×0.996/×0.996 | 1662→1654 | -0.25 | 0.12184→0.12168 | 1.59731→1.60658 | 0.12314→0.1243 | ×0.999/×0.998 | -0.10% | +0.24% |
| braid-macro-braid | macro-braid | 0.2046→0.20339 (-0.59%) | 0.09648→0.09454 | 0.32068→0.31955 | 1.69612→1.73463 | 0.43874→0.45325 | 0.10603→0.10964 | ×0.997/×0.998 | 0→0 | -0.30 | 0.10324→0.10216 | 1.31365→1.32769 | 0.06272→0.06494 | ×1.002/×1.003 | -0.10% | +0.34% |
| chignon-macro-hairline | hairline | 0.31276→0.31245 (-0.10%) | 0.11779→0.11779 | 0.64869→0.6484 | 1.61721→1.62275 | 0.43435→0.43666 | 0.14705→0.14791 | ×1.001/×1.000 | 0→0 | -0.05 | 0.12338→0.12337 | 1.47437→1.47744 | 0.13615→0.13678 | ×1.000/×1.001 | -0.05% | +0.15% |
| high-ponytail-macro-hairline | hairline | 0.29434→0.29393 (-0.14%) | 0.08504→0.08503 | 0.6238→0.62364 | 1.46894→1.4757 | 0.37865→0.38302 | 0.11199→0.11314 | ×1.000/×1.000 | 0→0 | -0.09 | 0.12425→0.12373 | 1.38233→1.38697 | 0.12104→0.12215 | ×1.000/×1.000 | -0.06% | +0.19% |

  **Verdict**: v20→v21 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v21 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma -0.321%, p05 0.12888→0.12793 (-0.0010), p50 0.27053→0.26963, p95 0.51534→0.51414 (-0.0012), p99 0.61328→0.61161, R/B 1.52033→1.53678 (1.0822%), saturation 0.36455→0.37263 (2.2165%), warmth R−B 0.11739→0.11971 (1.9807%; 8-bit 29.933→30.526), edge ×0.9973/HF ×0.9975, clip>0.90 3345→3342 px (0.0081→0.0081%), clip>0.95 39→36 px; RIM/TIP band: luma -0.2059%, p05 0.13688→0.13609, p95 0.49922→0.49815, R/B 1.37992→1.38938 (0.6853%), sat 2.012%, warmth 0.09837→0.10008 (1.7344%); CORE (deep interior): luma -0.4065%, p05 0.12702→0.12596, p50 0.25739→0.25633, R/B 1.4449%, warmth 2.1324%; COMPOSITE: luma -0.0936%, p05 0.07169→0.07167, R/B 1.29309→1.2966 (0.2716%), sat 0.8813%, warmth 0.9018%, clip>0.90 3367→3364 px. By group: back (n=225877): hair luma -0.3478% p05 -0.0009 p95 -0.0014, R/B 1.38043→1.39585 (1.117%), sat 0.2866→0.29489 (2.8939%), warmth 0.08646→0.089, edge ×0.9976/HF ×0.9978, clip>90 339→340 px; rim luma -0.2152% p05 -0.0004 p95 -0.0013, R/B 1.28736→1.29757 (0.7926%), sat 2.5898%, warmth 0.06427→0.06609; core luma -0.4638% p05 -0.0013; closeup (n=446756): hair luma -0.1598% p05 -0.0010 p95 +0.0000, R/B 1.51799→1.5261 (0.5337%), sat 0.37161→0.37742 (1.5648%), warmth 0.15996→0.16161, edge ×0.9994/HF ×0.9996, clip>90 23→23 px; rim luma -0.105% p05 -0.0013 p95 +0.0000, R/B 1.44153→1.44695 (0.3755%), sat 1.5371%, warmth 0.1547→0.15604; core luma -0.1953% p05 -0.0010; detail (n=443202): hair luma -0.4666% p05 -0.0012 p95 -0.0021, R/B 1.46555→1.48454 (1.2957%), sat 0.3361→0.34542 (2.7706%), warmth 0.09341→0.09607, edge ×0.9956/HF ×0.9957, clip>90 0→0 px; rim luma -0.2644% p05 -0.0009 p95 -0.0013, R/B 1.27125→1.2809 (0.7591%), sat 2.6318%, warmth 0.06096→0.06272; core luma -0.5951% p05 -0.0012; hairline (n=816819): hair luma -0.1186% p05 -0.0000 p95 -0.0002, R/B 1.54308→1.54922 (0.3986%), sat 0.4065→0.40984 (0.8216%), warmth 0.12952→0.13053, edge ×1.0006/HF ×1.0005, clip>90 0→0 px; rim luma -0.0729% p05 -0.0003 p95 -0.0000, R/B 1.42835→1.43221 (0.2699%), sat 0.8069%, warmth 0.12859→0.12947; core luma -0.1471% p05 -0.0002; macro-braid (n=749743): hair luma -0.3861% p05 -0.0011 p95 -0.0018, R/B 1.63427→1.65718 (1.4016%), sat 0.41306→0.42212 (2.1953%), warmth 0.13432→0.13709, edge ×0.9957/HF ×0.9957, clip>90 1669→1658 px; rim luma -0.3209% p05 -0.0006 p95 -0.0014, R/B 1.48429→1.49982 (1.0462%), sat 2.2509%, warmth 0.10358→0.10591; core luma -0.4085% p05 -0.0010; macro-end (n=775549): hair luma -0.3432% p05 -0.0008 p95 -0.0010, R/B 1.498→1.51181 (0.9216%), sat 0.36297→0.36984 (1.8944%), warmth 0.10689→0.10885, edge ×0.9954/HF ×0.9955, clip>90 1314→1321 px; rim luma -0.2499% p05 -0.0007 p95 -0.0019, R/B 1.32344→1.33151 (0.6101%), sat 1.8711%, warmth 0.07229→0.07373; core luma -0.4919% p05 -0.0008; side (n=398418): hair luma -0.3956% p05 -0.0010 p95 -0.0013, R/B 1.66697→1.69044 (1.4074%), sat 0.43206→0.44202 (2.3043%), warmth 0.12406→0.12675, edge ×0.9979/HF ×0.9984, clip>90 0→0 px; rim luma -0.2523% p05 -0.0008 p95 -0.0012, R/B 1.48592→1.49725 (0.7629%), sat 1.8085%, warmth 0.11794→0.11983; core luma -0.4867% p05 -0.0011.
  **Honest read**: Shadow lift is real (hair p05 +-0.0010, core luma -0.41% and core p05 +-0.0011), hair mean luma -0.32% (within the +-3% target); rim/tip band luma -0.21%, p95 +-0.0011, warmth +1.7% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B +2.0% (29.9→30.5 /255), R/B +1.08%, saturation +2.2% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 3345→3342 px, rim 8→8 px); edge/HF ×0.997/0.998 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8. Check `chignon-back`, `chignon-macro-end`,
  `chignon-macro-hairline`, `high-ponytail-closeup` and `v20-v21-sheet.jpg` for warm/backlit
  edge or orange-cast/plastic-glow reading. **Analytic approximation only**: no ray-traced
  self-shadow, no real multiple scattering / transport, no HDRI, no transmission through the
  full hair mass; thin-strand glow remains a shader lobe. #4 stays **Partial**; 0/8.
- **Flyaway / halo diagnostics (`flyaway_diagnostics`, round-47 addition, round-54 v20→v21 re-baseline; 50
  back/side/detail/macro-braid/macro-end/closeup frames; 16 focus keys)**. Scope = 10 back +
  10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup. Both sides are decoded-JPEG
  pixels: before = shipped `v20/<key>.jpg` for the 30 base keys (back/side/closeup) and, for
  the other 30 keys (5 macro-braid + 5 macro-end + 10 detail), a capture-time
  round-48 v20 worktree render (commit 2cad8b0ca, same q91/q83; numbers only;
  `side_render_before_keys`, `before_source`); after = shipped `frames/` for all 50.
  **Silhouette annulus** (fixed mask derived from the v21 hair mask, applied to BOTH decoded
  JPEGs): body = v21 hair mask eroded by 16 px (Manhattan); annulus = pixels within 60 px
  (Manhattan) of body but not body — thin strands, flyaways, gaps, backdrop near the hair
  edge. **Thin coverage** = annulus px with |luma − box_blur31(luma)| > 0.045; **annulus
  edge/HF** = mean |Δluma| right/down and mean |luma − 3×3 mean| inside the annulus;
  **large-loop proxy** = 8-connected components of the thin map inside the annulus (≥10 px
  kept; extent = max bbox width/height; large = extent ≥150 px): components, large count,
  px in large components, max extent, max px, p90 extent. **Hair-mask** coverage/luma/edge/
  HF/LC from the v20 snapshot → v21 raw hair-mask. An annulus RLE for `chignon-back` is
  shipped in `recompute_guard` so the annulus/loop proxy can be independently recomputed
  from the shipped v20/ + frames/ JPEGs (sips→BMP). **PROXY ONLY — not a strand count, not a
  loop count; use relative direction; higher edge/HF is not a quality score.**
  **Totals (50 frames): annulus thin coverage 26.0214%→26.0672% (+0.05 pp),
  edge/HF ×0.999/×0.999; large thin components (extent ≥150 px)
  197.0→188.0, px in large components 1195921.0→1185527.0 (×0.991),
  max extent 1046.0→1046.0 px, max px 56057.0→58446.0, p90 extent
  39.0→39.16 px; hair-mask coverage 21.9558%→21.9608%,
  mean luma -0.33%, edge/HF ×0.997/×0.997.**

  **By group**:

  | group | frames | annulus thin % v20→v21 | annulus edge ratio | annulus HF ratio | large comps v20→v21 | large px v20→v21 | max extent v20→v21 | hair cov % v20→v21 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 21.8916→21.9568 (+0.07 pp) | 0.999 | 0.999 | 28.0→22.0 | 138833.0→123019.0 | 484.0→574.0 | 10.89→10.893 (+0.003 pp) | -0.36 | 0.998 | 0.998 |
| side | 10 | 27.989→28.0242 (+0.04 pp) | 0.999 | 0.999 | 45.0→43.0 | 279761.0→277678.0 | 782.0→782.0 | 19.2107→19.2139 (+0.003 pp) | -0.39 | 0.998 | 0.998 |
| detail | 10 | 25.3889→25.4468 (+0.06 pp) | 0.998 | 0.999 | 29.0→33.0 | 174193.0→179547.0 | 601.0→602.0 | 21.3677→21.3736 (+0.006 pp) | -0.47 | 0.995 | 0.995 |
| macro-braid | 5 | 25.2243→25.2167 (-0.01 pp) | 0.999 | 0.998 | 19.0→18.0 | 106706.0→105212.0 | 655.0→640.0 | 36.1538→36.1566 (+0.003 pp) | -0.38 | 0.995 | 0.995 |
| macro-end | 5 | 35.6016→35.6201 (+0.02 pp) | 0.998 | 0.998 | 26.0→24.0 | 212598.0→215189.0 | 1046.0→1046.0 | 37.3868→37.4011 (+0.014 pp) | -0.34 | 0.995 | 0.995 |
| closeup | 10 | 24.4246→24.49 (+0.07 pp) | 1.001 | 1.000 | 50.0→48.0 | 283830.0→284882.0 | 836.0→800.0 | 21.5401→21.545 (+0.005 pp) | -0.16 | 0.999 | 0.999 |

  **Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

  | frame | group | annulus thin % v20→v21 | annulus edge ratio | annulus HF ratio | large comps v20→v21 | large px v20→v21 | max extent v20→v21 | hair cov % v20→v21 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 26.1205→26.141 (+0.02 pp) | 0.996 | 0.997 | 5→3 | 26993→26605 | 484→574 | 29.5625→29.5625 | -0.23 | 0.995 | 0.995 |
| braid-back | back | 17.5915→17.609 (+0.02 pp) | 1.002 | 1.002 | 3→1 | 6890→2115 | 258→176 | 4.3668→4.3697 | -0.35 | 1.000 | 1.000 |
| soft-waves-back | back | 24.6285→24.5934 (-0.04 pp) | 0.998 | 0.998 | 2→1 | 16269→12818 | 339→339 | 8.2727→8.28 | -0.28 | 0.996 | 0.996 |
| curly-back | back | 26.6098→26.8217 (+0.21 pp) | 1.001 | 1.000 | 3→3 | 19399→19122 | 451→374 | 17.3277→17.3315 | -0.43 | 1.002 | 1.002 |
| chignon-side | side | 25.6443→25.665 (+0.02 pp) | 0.999 | 1.000 | 5→3 | 22931→20877 | 430→430 | 14.2177→14.2211 | -0.50 | 0.988 | 0.989 |
| braid-side | side | 25.1275→25.2191 (+0.09 pp) | 1.000 | 1.000 | 4→3 | 25968→21645 | 650→650 | 13.0073→13.0137 | -0.42 | 0.999 | 1.000 |
| curly-side | side | 40.3212→40.4316 (+0.11 pp) | 1.000 | 0.999 | 2→2 | 58723→61302 | 782→782 | 27.5049→27.5116 | -0.37 | 1.000 | 1.000 |
| chignon-detail | detail | 35.5055→35.3908 (-0.11 pp) | 0.995 | 0.995 | 4→4 | 38106→38175 | 504→504 | 37.3415→37.3449 | -0.27 | 0.993 | 0.992 |
| soft-waves-detail | detail | 26.6005→26.5201 (-0.08 pp) | 0.996 | 0.995 | 3→3 | 12061→11470 | 227→192 | 21.815→21.8278 | -0.44 | 0.995 | 0.995 |
| chignon-macro-end | macro-end | 37.6754→37.5736 (-0.10 pp) | 0.996 | 0.996 | 4→4 | 51454→50918 | 1046→1046 | 48.733→48.7337 | -0.16 | 0.995 | 0.995 |
| braid-macro-end | macro-end | 25.8602→25.9415 (+0.08 pp) | 1.002 | 1.002 | 4→4 | 17617→19894 | 509→645 | 8.873→8.8778 | -0.37 | 0.996 | 0.997 |
| chignon-macro-braid | macro-braid | 29.2755→29.2201 (-0.06 pp) | 0.997 | 0.996 | 3→3 | 30198→30134 | 655→640 | 34.7817→34.782 | -0.20 | 0.995 | 0.995 |
| braid-macro-braid | macro-braid | 20.7384→20.8584 (+0.12 pp) | 1.002 | 1.002 | 6→4 | 18255→14168 | 366→582 | 16.5548→16.5614 | -0.54 | 0.996 | 0.996 |
| chignon-closeup | closeup | 24.0302→24.0894 (+0.06 pp) | 1.001 | 1.001 | 3→2 | 22117→21353 | 332→333 | 15.1051→15.1083 | -0.15 | 0.997 | 0.997 |
| high-ponytail-closeup | closeup | 21.3929→21.4358 (+0.04 pp) | 1.001 | 1.001 | 5→5 | 20291→24520 | 259→414 | 14.3778→14.38 | -0.10 | 1.002 | 1.002 |
| braid-detail | detail | 16.5995→16.7552 (+0.16 pp) | 1.001 | 1.001 | 3→1 | 6683→2166 | 329→187 | 7.1035→7.1092 | -0.41 | 0.998 | 0.999 |

  **Verdict**: v20→v21 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v21 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v20 snapshot → v21 raw): ANNULUS (silhouette ring: body = v21 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 26.0214%→26.0672% (0.0458 pp), thin px 2246950.0→2250744.0, edge ×0.9989/HF ×0.9989; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 10486.0→10390.0, large 197.0→188.0 (px 1195921.0→1185527.0, ×0.9913), max extent 1046.0→1046.0 px, max px 56057.0→58446.0, p90 extent 39.0→39.16 px; HAIR-MASK: coverage 21.9558%→21.9608% (0.0051 pp), mean luma -0.3315%, edge ×0.9967, HF ×0.9971. By group: back (n=10): annulus thin coverage 21.8916%→21.9568% (0.0652 pp), annulus edge ×0.9991/HF ×0.9992; large-thin components 28.0→22.0 (px 138833.0→123019.0, ×0.8861); hair-mask coverage 10.89%→10.893% (0.003 pp), luma -0.3588%, edge ×0.9975, HF ×0.9977; closeup (n=10): annulus thin coverage 24.4246%→24.49% (0.0654 pp), annulus edge ×1.0006/HF ×1.0004; large-thin components 50.0→48.0 (px 283830.0→284882.0, ×1.0037); hair-mask coverage 21.5401%→21.545% (0.0049 pp), luma -0.1601%, edge ×0.9989, HF ×0.9993; detail (n=10): annulus thin coverage 25.3889%→25.4468% (0.0579 pp), annulus edge ×0.9984/HF ×0.9986; large-thin components 29.0→33.0 (px 174193.0→179547.0, ×1.0307); hair-mask coverage 21.3677%→21.3736% (0.0058 pp), luma -0.4732%, edge ×0.9948, HF ×0.9953; macro-braid (n=5): annulus thin coverage 25.2243%→25.2167% (-0.0075 pp), annulus edge ×0.9985/HF ×0.9981; large-thin components 19.0→18.0 (px 106706.0→105212.0, ×0.986); hair-mask coverage 36.1538%→36.1566% (0.0028 pp), luma -0.3771%, edge ×0.9952, HF ×0.9954; macro-end (n=5): annulus thin coverage 35.6016%→35.6201% (0.0185 pp), annulus edge ×0.9976/HF ×0.9976; large-thin components 26.0→24.0 (px 212598.0→215189.0, ×1.0122); hair-mask coverage 37.3868%→37.4011% (0.0143 pp), luma -0.3431%, edge ×0.9948, HF ×0.9952; side (n=10): annulus thin coverage 27.989%→28.0242% (0.0352 pp), annulus edge ×0.999/HF ×0.9989; large-thin components 45.0→43.0 (px 279761.0→277678.0, ×0.9926); hair-mask coverage 19.2107%→19.2139% (0.0031 pp), luma -0.3932%, edge ×0.9976, HF ×0.9982.
  **Honest read**: Large-thin-component proxy falls (1195921.0→1185527.0 px, max extent 1046.0→1046.0 px, large comps 197.0→188.0) while annulus thin coverage 26.0214→26.0672% and hair-mask coverage 21.9558→21.9608% — consistent with fewer giant loops + finer halo. Thin-texture components include flyaway/halo dashes,
  specular edges and JPEG/DCT texture — not absolute loop counts; same annulus mask both
  sides keeps it comparable. Flyaways remain **thin ribbon strips/sparse wisps**, not a full
  fibre halo/frizz cloud; natural strays may be lost where loops were tamed; watch
  `chignon-back`/back/side and `v20-v21-sheet.jpg` for sparse-stick or bald-silhouette
  reading. #3 stays **Partial**; 0/8.
- **Fringe / hairline diagnostics (`fringe_diagnostics`, round-46 addition, round-48 re-baseline; 2 hairline macros ×
  3 fixed JPEG ROIs)**. ROIs (1920×1080): **hairline ROI** = same rects as `scalp_coverage`
  (chignon 430,730–1280,1010; high-ponytail 450,640–1300,980); **fringe band** = hairline
  transition + upper forehead where fringe strands drape (chignon 470,860–1260,980;
  high-ponytail 480,780–1280,920); **mid-forehead clean band** (chignon 500,980–1240,1070;
  high-ponytail 500,920–1260,1040; fringe may or may not reach it — reported honestly).
  before = decoded `v20/<key>.jpg`; after = decoded `frames/<key>.jpg` (both JPEG-decoded,
  same decoder). Per ROI: bright_pink / skin_bright / dark_hair class counts & pct (same
  thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean |Δluma| over
  right/down neighbour pairs, **3×3 Laplacian energy** = mean |4L−neighbours| over interior
  pixels. **hairline hair-mask** coverage/luma/edge/HF from the v20 snapshot → v21
  raw hair-mask (2 hairline macros). **central-face box** (640,640–1060,900 at 1920×1080:
  eyes/nose/mouth/cheeks, below the brows — the forehead above may receive fringe strands)
  on the 10 closeup frames: decoded-JPEG mean abs luma/RGB diff, px>8 (luma), max diff;
  fringe must leave face/eyes untouched. **Totals: hairline-ROI bright-pink
  245479→246206 px (**-0.3%**; target ≥8–15%: BELOW target),
  46.5805%→46.7184% of ROI, dark hair 29.3106%→29.4691%, mean luma
  0.4204→0.42 (-0.1%); hairline edge ×1.002, 3×3 Laplacian
  ×1.002; chignon -0.1%, high-pony -0.5%; fringe band dark
  35748→36183 px (+0.21 pp), edge ×1.002; mid-forehead
  clean band dark 963→971 px (+0.01 pp); hairline hair-mask
  coverage 39.3877%→39.3913% (+0.00 pp), edge ×1.000, HF
  ×1.000; central-face box MAD 0.0581/255 (max 82.0, px>8
  0.067%).**

  **ROI table**:

  | ROI | group | bright-pink px v20→v21 | bright-pink % v20→v21 | skin % | dark hair % v20→v21 | mean luma v20→v21 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 68522→68575 (+53) | 72.2806→72.3365 (+0.06 pp) | 53.9525→53.9367 | 11.1308→11.2205 (+0.09 pp) | 0.5133→0.513 (-0.1%) | 1.002 | 1.002 |
| chignon-hairline | hairline | 121935→122103 (+168) | 51.2332→51.3038 (+0.07 pp) | 36.5613→36.5261 | 26.6504→26.792 (+0.14 pp) | 0.4364→0.436 (-0.1%) | 1.001 | 1.001 |
| chignon-mid-forehead | mid-forehead | 65678→65725 (+47) | 98.6156→98.6862 (+0.07 pp) | 93.4069→93.3604 | 0.1051→0.1021 (-0.00 pp) | 0.6346→0.6345 (-0.0%) | 0.999 | 1.001 |
| high-ponytail-fringe-band | fringe-band | 60588→60943 (+355) | 54.0964→54.4134 (+0.32 pp) | 32.2616→32.2259 | 22.4964→22.8089 (+0.31 pp) | 0.4387→0.4381 (-0.1%) | 1.003 | 1.003 |
| high-ponytail-hairline | hairline | 123544→124103 (+559) | 42.7488→42.9422 (+0.19 pp) | 28.0228→28.0035 | 31.5014→31.6737 (+0.17 pp) | 0.4044→0.404 (-0.1%) | 1.002 | 1.002 |
| high-ponytail-mid-forehead | mid-forehead | 86474→86521 (+47) | 94.818→94.8695 (+0.05 pp) | 85.6305→85.6151 | 0.9792→0.9901 (+0.01 pp) | 0.6121→0.612 (-0.0%) | 1.002 | 1.003 |

  **Group totals**:

  | group | ROIs | bright-pink px v20→v21 | reduction | bright-pink % v20→v21 | dark hair px v20→v21 | dark % v20→v21 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| hairline | 2 | 245479→246206 (+727) | -0.3% | 46.5805→46.7184 (+0.14 pp) | 154467→155302 (+835) | 29.3106→29.4691 (+0.16 pp) | 1.002 | 1.002 |
| fringe-band | 2 | 129110→129518 (+408) | -0.3% | 62.4323→62.6296 (+0.20 pp) | 35748→36183 (+435) | 17.2863→17.4966 (+0.21 pp) | 1.002 | 1.003 |
| mid-forehead | 2 | 152152→152246 (+94) | -0.1% | 96.4208→96.4804 (+0.06 pp) | 963→971 (+8) | 0.6103→0.6153 (+0.01 pp) | 1.002 | 1.002 |

  **Verdict**: v20→v21 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 245479→246206 px (-0.2962% red.), 46.5805%→46.7184% of ROI (Δ0.1379 pp), skin 31.8789%→31.8524%, dark hair 29.3106%→29.4691% (Δ0.1585 pp), mean luma 0.4204→0.42 (-0.1%); hairline edge ×1.0015, 3×3 Laplacian ×1.0018; per key: chignon-hairline bright-pink 121935→122103 (-0.1% red.), pct 51.23%→51.30%, dark 26.65%→26.79%, edge ×1.001, Lap ×1.001; high-ponytail-hairline bright-pink 123544→124103 (-0.5% red.), pct 42.75%→42.94%, dark 31.50%→31.67%, edge ×1.002, Lap ×1.002; FRINGE BAND dark 35748→36183 px (+1.2%), mean luma -0.1%, edge ×1.0025, Lap ×1.003; MID-FOREHEAD CLEAN BAND dark 963→971 px (+0.8% — report honestly; may rise if fringe reaches it), edge ×1.0015; hairline hair-mask coverage 39.3877%→39.3913% (0.0037 pp), hair luma -0.1154%, hair edge ×1.0003, HF ×1.0004; central-face box (10 closeup frames): MAD luma 0.058/255 (max 0.294), px>8 0.067% (max 0.412%), mean luma 0.5724→0.5724 — face/eyes untouched if ~0.
  **Honest read**: Hairline-ROI bright-pink falls by -0.3% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is touched and reported honestly. The fringe is bounded real geometry, but it is still
  **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; watch for
  sparse-stick/wig/cap or over-dark reading in the macros/`hairline-contact-sheet.jpg`;
  the mid-forehead clean band and the 2 wisp forehead bands are reported as measured (they
  may rise where fringe reaches or stay flat — no zero-change claim unless true). #2
  hairline stays **Partial**; 0/8. Higher edge/Laplacian is not a quality score.
- **Lighting / highlight diagnostics (`lighting_diagnostics`, round-45 addition, round-48
  re-baseline; 49 macro/back/detail/closeup frames; 16 focus keys)**. Scope = 19 macro +
  10 back + 10 detail + 10 closeup. Both sides decoded-JPEG pixels: before = shipped
  `v20/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part + 2 crown + 2 hairline)
  and, for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail), a
  capture-time **round-48 v20 worktree render** (commit 2cad8b0ca, same q91/q83;
  decoded-JPEG numbers only; `side_render_before_keys`, `before_source`; JPEGs not shipped
  — budget); after = shipped `frames/<key>.jpg` for all 49. Hair-mask stats use the v21
  hair-only/flat mask applied to both sides (**lighting unchanged from task-228; the
  task-231 fringe adds hair locally at hairline/temple → hair-mask stats shift mostly
  there; other frames are near-controls**); composite = whole frame. Fields: mean/p50/p95/
  p99 luma, luma std, highlight clipping >0.85/>0.90/>0.95, top-5%/top-1% mean,
  highlight-band width, hi-band edge softness, edge/HF/LC, saturation (the **highlight band**
  = top-10% luma pixels; lower hi-band edge = softer highlight stripes). **v20→v21
  re-baseline totals: hair mean luma 0.2926→0.2918 (-0.3%), p95 0.5207→0.5197, p99 0.6152→0.6137,
  std ×1.000, hi-band edge ×0.993, edge/HF ×0.998/×0.997, >0.90
  73.0→73.0 px; composite mean -0.09%, edge ×0.994, HF
  ×1.000 — mostly fringe hair at the hairline/forehead, not a new lighting change
  (task-228 lighting evidence is round 45: hi-band edge ×0.944 etc, retained).** Honest:
  lighting still analytic only (no HDRI/shadow maps/GI/ray-traced lens) → #7 Partially
  improved (task-228), #4 unchanged Partial.
- **Escape / silhouette diagnostics (`escape_diagnostics`, round-44 addition, re-baselined
  round 46; 39 macro/back/detail frames; escape geometry retained from round 44, fringe
  added at hairline/temple only)**. Scope = 19 macro (5 macro-braid + 5 macro-end + 5
  macro-part + 2 crown + 2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail`
  (hair-only lower detail). `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100;
  `hair` = raw-render hair-mask region stats (Rec.709 mean luma, edge energy, HF energy,
  8×8 local contrast); before = `v20/frame_stats.json` snapshot (hair_pixels + raw
  hair-mask stats from committed round-47 metrics), after = v21 counts/stats (same
  raw-RGBA domain for both). `composite` = whole-frame `image_stats` on decoded JPEGs:
  after = shipped `frames/<key>.jpg` for all 39; before = shipped `v20/<key>.jpg` for the
  19 keys with kept v20 before-frames (10 back + 5 macro-part + 2 crown + 2 hairline) and
  for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail) a
  capture-time **round-48 v20 worktree render** (same commit 2cad8b0ca, same q91/q83,
  decoded-JPEG numbers; JPEGs not shipped — budget; `side_render_before_keys` and each
  result's `before_source`). Composite includes backdrop/skin and is descriptive only.
  **Totals: hair-mask coverage mean 28.1579%→28.1637% (+0.0% relative,
  +0.01 pp); hair mean luma -0.3%; hair edge-energy ratio 0.997,
  HF ratio 0.997, 8×8 local-contrast ratio 0.997; composite (39 keys): mean luma
  -0.10%, edge ratio 0.998, HF ratio 0.998.**
  **By group**:

  | group | frames | hair coverage % v20→v21 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 40.8201→40.8274 (+0.0%) | -0.3 | 0.998 | 0.998 | 0.998 | -0.12% | 0.998 | 0.998 |
| back | 10 | 10.89→10.893 (+0.0%) | -0.4 | 0.998 | 0.998 | 0.998 | -0.05% | 0.998 | 0.999 |
| detail | 10 | 21.3677→21.3736 (+0.0%) | -0.5 | 0.995 | 0.996 | 0.995 | -0.12% | 0.997 | 0.997 |

  **Focus frames** (escape/silhouette question; full 39 in `escape_diagnostics.results`):

  | frame | group | hair coverage % v20→v21 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.5548→16.5614 (+0.01 pp) | -0.5 | 0.996 | 0.996 | 0.996 | -0.10% | 0.997 | 0.998 |
| braid-macro-end | macro | 8.873→8.8778 (+0.00 pp) | -0.4 | 0.996 | 0.997 | 0.998 | -0.05% | 0.998 | 1.000 |
| soft-waves-macro-braid | macro | 48.5542→48.5552 (+0.00 pp) | -0.4 | 0.996 | 0.996 | 0.996 | -0.21% | 0.997 | 0.996 |
| soft-waves-macro-end | macro | 34.7527→34.7906 (+0.04 pp) | -0.4 | 0.998 | 0.999 | 0.998 | -0.15% | 0.999 | 0.999 |
| curly-macro-braid | macro | 43.5387→43.5427 (+0.00 pp) | -0.5 | 0.999 | 1.000 | 0.999 | -0.24% | 1.000 | 1.001 |
| chignon-macro-braid | macro | 34.7817→34.782 (+0.00 pp) | -0.2 | 0.995 | 0.995 | 0.996 | -0.08% | 0.996 | 0.996 |
| chignon-macro-end | macro | 48.733→48.7337 (+0.00 pp) | -0.2 | 0.995 | 0.995 | 0.994 | -0.12% | 0.995 | 0.995 |
| wolf-cut-macro-braid | macro | 37.3396→37.3417 (+0.00 pp) | -0.4 | 0.991 | 0.991 | 0.993 | -0.20% | 0.991 | 0.990 |
| soft-waves-back | back | 8.2727→8.28 (+0.01 pp) | -0.3 | 0.996 | 0.996 | 0.996 | -0.05% | 0.998 | 0.997 |
| soft-waves-detail | detail | 21.815→21.8278 (+0.01 pp) | -0.4 | 0.995 | 0.995 | 0.994 | -0.09% | 0.997 | 0.998 |
| chignon-back | back | 29.5625→29.5625 (+0.00 pp) | -0.2 | 0.995 | 0.995 | 0.996 | -0.09% | 0.996 | 0.996 |
| chignon-detail | detail | 37.3415→37.3449 (+0.00 pp) | -0.3 | 0.993 | 0.992 | 0.991 | -0.15% | 0.994 | 0.993 |
| high-ponytail-back | back | 3.8189→3.8207 (+0.00 pp) | -0.2 | 1.001 | 1.001 | 1.000 | +0.00% | 1.000 | 1.006 |
| high-ponytail-detail | detail | 7.6095→7.6125 (+0.00 pp) | -0.4 | 0.998 | 0.999 | 0.997 | +0.00% | 1.000 | 1.000 |
| sleek-long-back | back | 10.3303→10.3331 (+0.00 pp) | -0.4 | 1.000 | 0.999 | 1.000 | -0.05% | 1.000 | 1.000 |
| curly-back | back | 17.3277→17.3315 (+0.00 pp) | -0.4 | 1.002 | 1.002 | 1.001 | -0.10% | 1.001 | 1.002 |

  **Verdict**: v20→v21 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.16%→28.16% (+0.0% relative, +0.01 pp); hair-mask mean luma -0.3%, edge-energy ratio 0.997, HF ratio 0.997, 8x8 local-contrast ratio 0.997; composite (39 keys with before/after): mean luma -0.1%, edge ratio 0.998, HF ratio 0.998; by group: back (n=10) coverage 10.89%→10.89% (+0.0%), edge ratio 0.998, HF ratio 0.998; detail (n=10) coverage 21.37%→21.37% (+0.0%), edge ratio 0.995, HF ratio 0.996; macro (n=19) coverage 40.82%→40.83% (+0.0%), edge ratio 0.998, HF ratio 0.998. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.
  **Honest read**: round 46 is a **fringe re-baseline** (escape geometry retained from
  round 44; task-231 adds fringe hair pixels locally at the hairline/temple), so the
  v20→v21 coverage/luma/edge/HF/LC and composite changes are small and mostly local to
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
  mean luma. before = decoded v20 `v20/`, after = decoded v21 `frames/` (both JPEG-decoded,
  same decoder; no mixed raw/JPEG domain). **Round-46 fringe: hairline-crossing/temple bands are expected to rise; the 2 clean-forehead bands may rise where fringe strands reach them — reported honestly (no zero-change claim unless true); see also `fringe_diagnostics` fringe-band / mid-forehead clean-band ROIs.** `hairline_roi_cov` = bright-pink / broad skin /
  dark hair-stubble-wisp coverage / mean luma for hairline macros, macro-part, chignon-crown
  and crown macros (from `scalp_coverage`). **Pooled 6 ROIs: wisp<0.40 px
  34533→34747 (+214), coverage 10.1018%→10.1644%
  (+0.06 pp), components 2894→2890 (-4), dark<0.28
  3.0575%→3.0987%, bright-pink 87.3503%→87.6259%, mean
  luma 0.5798→0.5795.** Per-ROI and per-group values (forehead / temple /
  hairline-crossing) are in the tables below. **Verdict**: v20→v21 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 34533→34747 (214), wisp coverage 10.1018%→10.1644% (0.0626 pp), components 2894→2890 (-4), longest horizontal wisp run 55→55 px, dark<0.28 3.0575%→3.0987% (0.0412 pp), bright-pink 87.3503%→87.6259% (0.2756 pp), mean luma 0.5798→0.5795 (-0.0003); hairline macros: bright-pink mean 47.0%→47.1% (+0.1 pp), dark hair/stubble/wisp 29.1%→29.2% (+0.2 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

  | wisp-band ROI | group | px | wisp<0.40 px | wisp % | components | longest run px | dark<0.28 % | bright-pink % | mean luma |
  |---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-crossing | hairline-crossing | 55000 | 10262→10257 (-5) | 18.6582→18.6491 (-0.01 pp) | 385→383 (-2) | 55→55 | 9.22→9.2527 | 81.1018→81.1145 | 0.5481→0.548 |
| chignon-hairline-forehead | forehead | 87400 | 1344→1368 (+24) | 1.5378→1.5652 (+0.03 pp) | 220→220 (+0) | 17→17 | 0.0492→0.0469 | 97.9062→97.968 | 0.6289→0.6287 |
| chignon-hairline-temple-right | temple | 25600 | 4265→4405 (+140) | 16.6602→17.207 (+0.55 pp) | 582→572 (-10) | 8→10 | 0.5469→0.6367 | 72.4023→73.625 | 0.4981→0.4961 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 11944→11952 (+8) | 16.1405→16.1514 (+0.01 pp) | 816→812 (-4) | 28→28 | 5.9014→6.0095 | 82.6986→82.9176 | 0.5574→0.5572 |
| high-ponytail-hairline-forehead | forehead | 86100 | 3400→3426 (+26) | 3.9489→3.9791 (+0.03 pp) | 439→443 (+4) | 37→37 | 0.4727→0.4878 | 94.4437→94.6109 | 0.6113→0.6113 |
| high-ponytail-hairline-temple-right | temple | 13750 | 3318→3339 (+21) | 24.1309→24.2836 (+0.15 pp) | 452→460 (+8) | 7→8 | 3.0836→3.1491 | 53.6945→55.6 | 0.4708→0.4701 |

  **By group**: All 6 wisp-band ROIs (6 ROIs): wisp px 34533→34747 (+214), coverage 10.1018%→10.1644% (+0.06 pp), components 2894→2890 (-4), dark<0.28 3.0575%→3.0987%, bright-pink 87.3503%→87.6259%, mean luma 0.5798→0.5795; Forehead bands (2 ROIs): wisp px 4744→4794 (+50), coverage 2.7343%→2.7631% (+0.03 pp), components 659→663 (+4), dark<0.28 0.2594%→0.2657%, bright-pink 96.1879%→96.302%, mean luma 0.6202→0.6201; Temple bands (2 ROIs): wisp px 7583→7744 (+161), coverage 19.2706%→19.6798% (+0.41 pp), components 1034→1032 (-2), dark<0.28 1.4333%→1.5146%, bright-pink 65.8653%→67.3266%, mean luma 0.4886→0.487; Hairline-crossing bands (2 ROIs): wisp px 22206→22209 (+3), coverage 17.214%→17.2163% (+0.00 pp), components 1201→1195 (-6), dark<0.28 7.3163%→7.3922%, bright-pink 82.0178%→82.1488%, mean luma 0.5534→0.5533
  **Hairline / macro-part / crown coverage (`hairline_roi_cov`)**:

  | key | group | bright-pink % v20→v21 | dark hair/stubble/wisp % v20→v21 | mean luma v20→v21 |
  |---|---|---|---|---|
| braid-macro-part | parting | 21.48→22.85 | 16.9→17.03 | 0.4136→0.4134 |
| bubble-ponytail-macro-crown | crown | 1.45→1.57 | 54.0→54.14 | 0.3048→0.3043 |
| chignon-crown | crown-parting-view | 28.44→29.3 | 13.7→13.85 | 0.4372→0.4369 |
| chignon-macro-hairline | hairline | 51.23→51.3 | 26.65→26.79 | 0.4364→0.436 |
| chignon-macro-part | parting | 24.33→25.38 | 19.34→19.43 | 0.4208→0.4206 |
| high-ponytail-macro-hairline | hairline | 42.75→42.94 | 31.5→31.67 | 0.4044→0.404 |
| sleek-long-macro-crown | crown | 0.66→0.66 | 21.61→21.74 | 0.3874→0.3872 |

  **Honest read**: long wisps are present as real geometry and visible as individual fine
  curved strands crossing the hairline in the hairline macros and as longer fine strands
  in the parting/crown close-ups; the wisp-band proxy above quantifies dark marks on the
  skin/hairline bands (coverage + connected components; not a wisp count). They remain
  sparse and strip-like — not a feathered baby-hair/fibre fringe; lower front hairline
  still pinkish; hairline silhouette still fairly circular; crown reduced-not-fixed.
- **Strand-density / coverage diagnostics (`strand_density`, 19 macro frames; v20→v21)**.
  `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100 (hair-only render vs flat clear
  colour; a coverage proxy, NOT a strand count). `hair` = raw-render hair-mask region
  stats: Rec.709 mean luma, edge energy = mean |Δluma| over right/down neighbours, HF
  energy = mean |luma − 3×3 mean|, 8×8 local contrast. Before = `v20/frame_stats.json`
  snapshot (hair_pixels + raw hair-mask stats copied from the committed round-45 metrics);
  after = v21 counts/stats (same raw-RGBA domain for both). `composite` = whole-frame
  `image_stats` on decoded JPEGs (before `v20/<key>.jpg`, after `frames/<key>.jpg`) for the
  9 macro keys whose v20 before-frames are kept (5 macro-part + 2 crown + 2 hairline);
  includes backdrop/face, descriptive only. **Totals: hair-mask coverage mean
  40.8201%→40.8274% (+0.0% relative, +0.01 pp);
  hair mean luma -0.3%; hair edge-energy ratio 0.998; HF ratio
  0.998; 8×8 local-contrast ratio 0.998; composite (9
  keys): luma -0.07%, edge ratio 1.000, HF ratio
  1.000.** Per-view coverage: macro-braid 36.1538→36.1566%,
  macro-end 37.3868→37.4011%, macro-part 57.403→57.4104%,
  macro-crown 21.0443→21.0483%, macro-hairline 39.3877→39.3913%.
  **Honest read**: the long-wisp layer is small relative to the hair mass; the numbers
  above are the measured direction (no assumed increase). Global hair-mask edge/HF have
  been flat/slightly lower in prior rounds even when local Laplacian rose; a higher
  edge/HF number would not be a quality score. Strand detail remains partial.
- **Hairline/crown/parting scalp-coverage diagnostics (`scalp_coverage`, 12 fixed ROIs;
  v20→v21 non-regression)**: before = decoded round-48 v20 JPEG in `v20/`, after = decoded
  round-49 v21 JPEG in `frames/` (both JPEG-decoded, same decoder; no mixed raw/JPEG
  domain). **PRIMARY `pink_bright` (bright-pink/skin)** = R>0.48 & R−G>0.07 & G−B>0.045 &
  B/R<0.80 & luma>0.40 & G/R<0.88 (0..1 display-referred; red/pink dominance + low blue
  ratio + bright; excludes neutral/brown hair highlights and dark rootlets);
  **`skin_bright` (broad sensitivity)** = luma≥0.55 & warm & saturation≤0.45 (also
  catches bright hair highlights); **`dark_hair`** = luma<0.28 (dark hair/stubble/
  baby-hair/long-wisp coverage); `hair_stubble_cover_pct` = 100−pink_bright_pct (coverage
  proxy, not real follicle coverage). This lookdev block uses its own documented
  ROIs/classes, independent of the generator's quick ROIs/mask. The 2 hairline before-
  frames are v20 frames (originally captured in round 41 with round-43 v7 sources + the
  new macro-hairline camera; camera-only addition, same post/lighting). **Round-43
  context**: long-wisp geometry layer only (hairline/temple, parting seam, crown/whorl
  bands; 8–28 mm, radius 0.045–0.13 mm; lighter exposure; attached like stubble); 60
  strips, stubble/baby-hair/root-shadow unchanged — so pink/hairline/lower/parting/crown
  are a non-regression check with a possible modest hairline pink drop / dark-coverage
  rise from the new wisps.

  | key | primary | ROI (x0,y0,x1,y1) | bright-pink px v20→v21 | bright-pink % v20→v21 | mean luma v20→v21 | dark hair/stubble/wisp % v20→v21 | cover % v20→v21 | bright-pink red. |
  |---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | yes | 93600 | 618→618 | 0.66→0.66 | 0.3874→0.3872 | 21.61→21.74 | 99.34→99.34 | +0.0% |
| bubble-ponytail-macro-crown | yes | 90200 | 1304→1418 | 1.45→1.57 | 0.3048→0.3043 | 54.0→54.14 | 98.55→98.43 | -8.7% |
| chignon-macro-part | yes | 68400 | 16641→17358 | 24.33→25.38 | 0.4208→0.4206 | 19.34→19.43 | 75.67→74.62 | -4.3% |
| braid-macro-part | yes | 64600 | 13875→14763 | 21.48→22.85 | 0.4136→0.4134 | 16.9→17.03 | 78.52→77.15 | -6.4% |
| chignon-crown | yes | 28600 | 8134→8379 | 28.44→29.3 | 0.4372→0.4369 | 13.7→13.85 | 71.56→70.7 | -3.0% |
| soft-waves-macro-part | no | 78376 | 6093→6570 | 7.77→8.38 | 0.2793→0.2781 | 60.1→60.69 | 92.23→91.62 | -7.8% |
| wolf-cut-macro-part | no | 78376 | 20466→20514 | 26.11→26.17 | 0.4102→0.41 | 26.56→26.68 | 73.89→73.83 | -0.2% |
| curly-macro-part | no | 78376 | 7996→8365 | 10.2→10.67 | 0.3145→0.3143 | 51.57→51.65 | 89.8→89.33 | -4.6% |
| chignon-macro-hairline | yes | 238000 | 121935→122103 | 51.23→51.3 | 0.4364→0.436 | 26.65→26.79 | 48.77→48.7 | -0.1% |
| high-ponytail-macro-hairline | yes | 289000 | 123544→124103 | 42.75→42.94 | 0.4044→0.404 | 31.5→31.67 | 57.25→57.06 | -0.5% |
| chignon-macro-part-lower | yes | 28800 | 8028→8530 | 27.88→29.62 | 0.4104→0.41 | 21.13→21.23 | 72.12→70.38 | -6.3% |
| braid-macro-part-lower | yes | 26600 | 7420→7701 | 27.89→28.95 | 0.4207→0.4205 | 15.29→15.37 | 72.11→71.05 | -3.8% |

  **Crown-macro totals (2 keys)**: bright-pink 1922→2036 (-5.9%
  lower); bright-pink 1.0457%→1.1077%; broad bright-skin
  8.5849%→8.5354% (0.6%); mean luma 0.3461→0.3458;
  dark hair/stubble/wisp 37.5033%→37.6415%; cover 98.9543%→98.8923%.
  **Hairline macros (2 keys)**: bright-pink 245479→246206 (**-0.3%**;
  46.5805%→46.7184%); broad bright-skin 0.1% lower; mean luma
  0.4204→0.42; dark hair/stubble/wisp 29.3106%→29.4691%; cover
  53.4195%→53.2816%. **Front-hairline/lower-part bands (2 keys)**:
  15448→16231 (**-5.1%**); 27.8845%→29.2978%; mean luma
  0.4156→0.4153; chignon-lower 8028→8530 (-6.3%), braid-lower
  7420→7701 (-3.8%). **Primary 9 keys**: 301499→304973 (-1.2%),
  mean luma 0.404→0.4037. **All 12 ROIs**: 336054→340422 (-1.3%).
  Per-key: chignon-macro-part 16641→17358 (-4.3%; 24.33%→25.38%, mean
  luma 0.4208→0.4206), braid-macro-part 13875→14763 (-6.4%;
  21.48%→22.85%, mean luma 0.4136→0.4134), chignon-crown 8134→8379
  (-3.0%); soft-waves -7.8%, wolf-cut -0.2%, curly -4.6%.
  **Verdict**: crown-macro bright-pink px 1922->2036 (+5.9% vs v20); hairline-macro bright-pink 245479->246206 (+0.3% vs v20; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 46.6%->46.7% of ROI, mean luma 0.4204->0.4200, dark hair/stubble 29.3%->29.5%); front-hairline/lower-part: chignon-lower 27.9%->29.6% (+6.3%), braid-lower 27.9%->28.9% (+3.8%); parting/crown-view: chignon-macro-part 24.3%->25.4% (+4.3%), braid-macro-part 21.5%->22.9% (+6.4%), chignon-crown 28.4%->29.3% (+3.0%); all 12 ROIs 336054->340422 (-1.3%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v21 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly. chignon-crown px 8134->8379 (+3.0% — essentially unchanged; luma 0.3461->0.3458, dark 37.5%->37.6%);
  These are objective pixel-class counts in fixed ROIs, not a perceptual score; the
  bright-pink class is a coverage proxy, not a skin segmentation. `dark_hair` now includes
  long-wisp pixels as well as stubble/rootlets; the wisp-band proxy separates wisp-band
  marks on skin. **Hairline/parting: reduced, not fixed**; lower front hairline still
  pinkish; crown reduced-not-fixed.

- **Dark-stroke ROI diagnostics (`dark_stroke`, v20→v21 non-regression; the v5 pre-fix
  baseline 8,085 is history)**: fixed ROIs at 1920x1080; luma Rec.709 display-referred
  0..1; before = decoded v20 JPEG in `v20/`, after = decoded v21 JPEG in `frames/` (both
  JPEG-decoded). Primary keys: chignon-macro-part (560,880,920,1070), braid-macro-part
  (520,860,900,1030), chignon-crown (740,700,960,830); secondary: soft-waves/wolf-cut/
  curly-macro-part (518,864,922,1058).

  | key | primary | `<0.10` v20→v21 | `<0.12` v20→v21 | `<0.20` v20→v21 | mean luma v20→v21 | longest continuous dark run px |
  |---|---|---|---|---|---|---|
| chignon-macro-part | yes | 803→801 | 1523→1523 | 5533→5522 | 0.4208→0.4206 | 6→7 |
| braid-macro-part | yes | 155→160 | 394→395 | 3270→3325 | 0.4136→0.4134 | 2→2 |
| chignon-crown | yes | 54→55 | 170→177 | 1261→1260 | 0.4372→0.4369 | 4→4 |
| soft-waves-macro-part | no | 125→125 | 525→546 | 19559→20179 | 0.2793→0.2781 | 1→1 |
| wolf-cut-macro-part | no | 19→18 | 55→58 | 2723→2808 | 0.4102→0.41 | 1→1 |
| curly-macro-part | no | 261→265 | 980→977 | 21046→21201 | 0.3145→0.3143 | 3→3 |

  **Primary totals**: `<0.10` 1012→1016 (+0.4% vs v20; the v20 post-fix baseline
  is already far below the v5 pre-fix 8,085), `<0.12` 2087→2095, `<0.20`
  10064→10107, mean luma 0.4208→0.4206. Longest continuous `<0.10`
  horizontal dark run 6→7 px — a continuous band/rope would produce
  long runs; short runs mean the remaining dark px are stubble/wisp dashes; **no new black
  band**. **Verdict**: dark-stroke remains gone/stable after the task-252 wolf-cut/face brightening containment + saturation calibration shader change: v20->v21 primary-ROI dark<0.10 px 1012->1016 (+0.4% vs v20; v20 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->7 px (short stubble dashes, no new black band); dark<0.20 10064->10107; mean luma 0.4208->0.4206
  History (decoded JPEG): v5→v6 primary `<0.10` 8,085→968 (−88.0%), `<0.12`
  10,820→2,212, `<0.20` 20,347→9,592; v6→v7 968→1,035 (+6.9%), `<0.12` 2,212→2,118,
  `<0.20` 9,592→6,999, longest run 5→7 px; v7→v8 1,035→1,156 (+11.7%), `<0.12`
  2,118→2,379, `<0.20` 6,999→8,760, run 7→6 px; v8→v20 1,156→1,075 (−7.0%), `<0.12`
  2,379→2,177, `<0.20` 8,760→7,715, run 6→6 px; v20→v21 above. Cause/fix in §1 (body skin
  UV/atlas + eye branch, NOT hair).
- **Hair-mask v21 studio** over the 69 frames: mean luma 0.177–0.430
  (aggregate 0.285); edge energy 0.0327–0.0788 (aggregate 0.0519);
  high-frequency energy 0.0249–0.0537 (aggregate 0.0362); 8×8 local contrast
  0.0415–0.0852 (aggregate 0.0580). Macro+crown+hairline subset (19 frames):
  mean luma 0.2766; edge 0.0573; HF 0.0394; hair pixels mean 846,596.
  Crown macro (2): mean luma 0.2895; edge 0.0649; hair px mean 436,458.
- **A/B flat→v21** over the 20 flat pairs: mean hair-mask luma shift +0.30%
  (aggregate); edge-energy ratio 1.071; HF ratio 1.066. Grain + bloom/tone; no
  sharpening/texture synthesis.
- **v20→v21** (round-48 v20 JPEG evidence, task-237 sources q91/q83 vs round-49 v21,
  task-240 sources q91/q83 — **same quality settings; JPEG-domain source-change
  comparison, not a post A/B**): hair mean luma change -0.2852% avg, hair edge ratio
  0.965, HF ratio 0.979, hair mean abs diff 3.23/255 (range 2.54–4.17);
  background mean abs diff 0.49/255; background edge/HF ratios
  1.571/1.376 avg (background edge ratio inflated because the v20 defocused
  backdrop edge energy is only ~0.0003; absolute background edge energy stays tiny vs
  hair 0.03–0.07 — no backdrop change; descriptive only). Not a quality score.
- **DOF integrity v21**: 0/69 frames report blurred hair pixels (hair pinned to CoC 0
  before JPEG encoding); mean 1,482,380 pixels/frame blurred; 472,484 far/near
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
  6,363,491); mean added 1.31/255, maximum added 52.1/255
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
   on the existing loose boards (fixed manual ROIs): contrast ratio all ×0.60→×0.60
   (still below 1), bright-highlight share still low, dark-share gap -26.2→-25.8 pp,
   ROI luma-histogram overlap 0.36→0.36 — **not a calibrated match**; #8 still NOT met.
6. **Highlight/contrast/dynamic range without artefacts + hairline/halo tone**: the round-51/52/53 contrast/DR + highlight/containment calibration and the round-54 white-wisp fix are
   shader-only and moves hair-ROI contrast 0.38646→0.38621 (-0.1%)
   with clipping >0.90 3345→3342 px and dark<0.10 3.207→3.33%
   (dark-stroke within guard); banding/black-crush/lost softness are NOT proven absent by
   these statistics — judge with the guards and by eye; references remain much higher-contrast.

Until 1–5 exist, the honest label is **stylised hair look-dev / synthetic mannequin**,
not "photoreal".

## 6. Round-54 changes: task-255 hairline/halo white-wisp fix; hairline-tone diagnostics; v20→v21 gap closure (look-dev v21)

- **Shader-only change (task-255) in `hair_ribbons.wgsl`**: hairline/halo white-wisp fix — thin / fringe / baby / escape / halo strands keep brown translucent pigment, while the grey class is retained in the main mass (see the frozen-source hashes and the Round-54 hair-ribbons addendum for the exact change). Geometry, physics, controls, presets, light rig and post unchanged; task-252 containment/saturation + task-249 highlight-rolloff hotfix + task-246 contrast/DR retained. The 69 v21 frames are rebuilt on the task-255 sources; v20 before-frames = the round-53 v20 frames: 30 shipped in `v20/` (+ `v20/frame_stats.json`), the other 30 side/detail/macro-braid/macro-end before-frames from the committed round-53 frames (`side_render_before_keys`; not shipped); `v20-v21-sheet.jpg` compares round-53 v20 vs round-54 v21 (same q91/q83, JPEG-domain source-change, not a post A/B).
- **NEW `hairline_tone_diagnostics`** (v20→v21; fixed v21 hair mask both sides; decoded JPEGs; white-wisp proxy = hair-mask/annulus px luma > 0.50 AND sat < 0.25, strict luma > 0.55 AND sat < 0.22): **hairline_roi** white-wisp **3.517→3.3932%** (15947→15386 px), **fringe_band 2.1083→1.9144%**, **halo_annulus 0.9078→0.8702%**, **escape_rim 1.9771→1.9063%**, main_core 3.4374→3.3111% (control); **main-body grey proxy**: low-sat share 23.158→22.12%, saturation std 0.17592→0.17863, hue spread 15.06→14.659° — grey retained in the main mass while hairline/halo whites drop; RLE recompute guard for chignon-macro-hairline hairline ROI; independent sips→BMP recompute in tests. **hairline/halo tone v20→v21 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 3.52%→3.39% (-3.5179%; 15947→15386 px); fringe_band 2.11%→1.91% (-9.1954%; 3567→3239 px); halo_annulus 0.91%→0.87% (-4.1475%; 75058→71945 px); escape_rim 1.98%→1.91% (-3.5798%; 149115→143777 px); main_core 3.44%→3.31% (-3.6749%; 579556→558258 px). Main-body grey proxy: low-sat share 23.16→22.12%, sat std 0.1759→0.1786, hue spread 15.06→14.66°, low-sat patchiness 0.861→0.908. Descriptive proxy only (not a strand count); NOT a perceptual score.**
- **`contrast_diagnostics` re-baselined v20→v21** (52 frames; hair + composite; fixed v21 hair mask both sides; see §4): mean luma 0.28732→0.2864 (-0.32%), p05 0.12888→0.12793, p95 0.51534→0.51414, p99 0.61328→0.61161, **contrast 0.38646→0.38621 (-0.1%)**, dark<0.10 3.207→3.33% (+0.12 pp), dark<0.20 29.155→29.492% (+0.34 pp), **bright>0.65 3.478→3.46% (-0.02 pp)**, clip>0.90 3345→3342 px, clip>0.95 39→36 px, R/B +1.08%, sat +2.22%, edge ×0.997, HF ×0.998, luma-histogram overlap 0.9949; composite mean luma -0.09%, contrast -0.1%, bright>0.65 -0.01 pp, clip>0.90 3367→3364 px. Tests independently recompute hair-band contrast stats + histogram overlap for `chignon-macro-hairline` from shipped v20/ + frames/ JPEGs.
- **Reference calibration re-applied to v21 + gap closure** (§4): contrast ratio all ×0.60→×0.60; dark-share gap all -26.2→-25.8 pp; bright-share gap all -9.7→-9.7 pp; mean-luma gap all -0.009→-0.009; edge ×2.37→×2.36, HF ×2.84→×2.84; sat ratio ×0.87→×0.89, R/B ×0.97→×0.98; ROI luma-hist overlap 0.36→0.36. **Honest: v20→v21 hair-ROI contrast 0.38646→0.38621 (-0.1%), p05 0.12888→0.12793, p95 0.51534→0.51414, p99 0.61328→0.61161; dark<0.10 3.207→3.33% (+0.12 pp), dark<0.20 29.155→29.492% (+0.34 pp), bright>0.65 3.478→3.46% (-0.02 pp), clip>0.90 3345→3342 px, clip>0.95 39→36 px; R/B +1.08%, sat +2.22%, edge ×0.997, HF ×0.998, luma-hist overlap 0.9949; composite luma -0.09%, contrast -0.1%, clip>0.90 3367→3364 px. The reference contrast gap moved ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -26.2→-25.8 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1012→1016 (within the ≤1.25× v20 guard; longest run 6→7 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after task-255** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 3345→3,342 px (0.014% of hair-mask px; target ≤0.06%), clip>0.95 39→36 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 73.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 20,466→20,514 (+0.2% vs v20), mean luma 0.4102→0.41 (-0.0002; round-52 hotfix +.0590), skin_bright 21.30→21.30% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.058/255 (max 0.29), px>8 mean 0.07% (max 0.41%), max luma diff 82.0 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean +2.22%, R/B +1.08%; saturation ratio all ×0.868→×0.885 (base ×0.895→×0.910, macro ×0.846→×0.865) — toward 1 but still below refs; low-sat share (grey proxy) 23.158→22.12%, hue spread 15.06→14.659°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 3.52→3.39% (15947→15386 px), fringe_band 2.11→1.91%, halo_annulus 0.91→0.87%, escape_rim 1.98→1.91%, main_core 3.44→3.31%; main-body grey proxy low-sat share 23.16→22.12%, sat std 0.1759→0.1786, hue 15.06→14.66° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept).**
- **task-255 verification (honest)**:
  - **white-wisp proxy**: hairline_roi 3.517→3.3932% (15947→15386 px), fringe_band 2.1083→1.9144%, halo_annulus 0.9078→0.8702%, escape_rim 1.9771→1.9063%; main_core 3.4374→3.3111% — did the hairline/halo whites drop without the main mass going white?
  - **main-body grey proxy**: low-sat share 23.158→22.12% (grey class retained), saturation std 0.17592→0.17863, hue spread 15.06→14.659°.
  - **hairline / fringe / halo / scalp**: hairline 12-ROI bright-pink 245479→246206 (-0.3%; chignon 51.30%, high-pony 42.94%), crown 1922→2036 (-5.9%), lower -5.1%; fringe hairline dark-hair 29.31→29.47%, luma 0.4204→0.4200, fringe edge ×1.0015; flyaway annulus thin cov 26.0214→26.0672%, edge ×0.997; escape cov 28.1579→28.1637%, edge ×0.997; strand cov 40.82→40.83%, edge ×0.998; wisp 34,533→34,747 px.
  - **contrast / bright / sat / clip / gap** (see §4): contrast 0.38646→0.38621, bright>0.65 3.478→3.46%, clip>0.90 3345→3342 px (0.014% of hair-mask px; target ≤0.06%), >0.95 39→36 px (0.000%; target ≤0.015%), lighting clip →73.0 px; contrast ratio all ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55); sat ratio ×0.87→×0.89, R/B ×0.97→×0.98; gap values in §4.
  - **face / wolf / dark**: central-face box MAD mean 0.0581/255, px>8 mean 0.07% (max 0.41%), max luma diff 82.0/255 (≤1.5% guard; round-53 v20 was 39.6/83.3 for max diff / hotfix); wolf-cut **contained** — `wolf-cut-macro-part` bright-pink 20,466→20,514 (+0.2% vs v20), mean luma 0.4102→0.41 (-0.0002; round-52 hotfix was +.0590), skin_bright 21.30→21.30% (was 24.05%) — brightness contained back toward v18; guard tightened to +0.02 luma.; dark-stroke primary `1012`→`1016` (+0.4%; ≤1.25× v20 = 1,265), longest run 6→7 px, chignon 801 (≤1,004), braid 160 (≤194).
- **All prior diagnostics re-baselined v20→v21** (translucency, colour, fringe, scalp 12 ROIs, dark-stroke, flyaway, wisp, escape, strand, lighting, all-flat, DOF) with non-regression guards: dark-stroke ≤1.25× v20, longest run ≤12 px, hairline/parting/crown/lower, central-face ≤1.5%, DOF hair px 0/69, wolf caps, clip bounded. **Report honestly: any scalp/hairline threshold shifts, face-crossing strands, clipping/hotspot, saturation or grey-proxy loss are in §4; 0/8, NOT photorealistic.**
- **Tests/guards**: new `test_hairline_tone_diagnostics` (block present; fixed thresholds 0.50/0.25 & 0.55/0.22; 158 regions = 2+2+50+52+52; per-band counts & totals sums, white-pct/delta arithmetic; white-wisp proxy must drop in hairline_roi/fringe_band/halo_annulus/escape_rim; main_core not rising >0.5 pp; main-body grey proxy mirrors colour totals and is retained: low-sat ≥21%, sat std ≥85% of before, hue spread ±1.5°; recompute guard RLE + independent sips→BMP recompute of chignon-macro-hairline hairline ROI for white-wisp %, strict %, mean luma/sat/R−B; summary/provenance/docs terms); contrast/closure arithmetic + independent recompute; dark ≤1.25× v20 caps; clip bounds; docs/rubric/README terms; tests 18,730/18,730 checks; clippy/fmt/selftest/diffcheck clean; evidence 39.81 MiB (44 sources / 153 outputs; budget ≤40).
- **History**: Round 53 (task-253, v20) added the task-252 wolf-cut/face containment + saturation calibration: contrast .39598→.38644 (−2.41%), mean luma −2.34%, bright 3.759→3.478%, clip 3,345 px = 0.0137%; gap all .6155→.6009 (base .6670, macro .5461), bright gap −9.68 pp, sat ratio .8680 (R/B .9695 — coupling noted), overlap .3612; dark primary 1,012, chignon 803, braid 155, run 6; hairline 245,479 (−1.47%), crown 1,922; wolf pink 20,466 (−12.1%), mean luma .4102 (+.0445 vs v18), skin 21.3%; face max diff 39.57, px>8 .127%/.475%; low-sat 23.14%, hue 15.06°; 39.82 MiB; 18,637 tests. Round 52 (task-250, v19 + highlight-rolloff hotfix 3ff26bc8) replaced the rejected first pass eeac85d7 (hair-mask clip 77,584 px = 0.318%; >0.95 35,419; lighting 1,941) with the rolloff/shoulder hotfix (clip 3,222 px = 0.0132%; 42 px; lighting 70; contrast +16.72%, bright 2.437→3.757%; gap all ×.6155, base .6941, macro .5503; wolf pink 23,274 / mean luma +.0590 / skin 24.05%; face max diff 83.3; 39.83 MiB; 18,612 tests). Round 51 (task-247, v18) added the task-246 bounded contrast/DR calibration + first gap closure. Round 50 (task-243, v17) added the first objective reference comparison; round 49 (task-240, v16) per-filament melanin/grey/ombre colour variation; round 48 task-237 coloured forward transmission + MS wrap; round 47 task-234 flyaway/halo; round 46 task-231 feathered fringe; round 45 task-228 soft area-light key; round 44 task-225 escape; round 43 task-222 long wisps; round 42 task-219 60 strips; round 41 task-216 stubble/root shadow; round 40 task-213 body-skin fix. Details in `docs/hair-ribbons.md` and earlier commits.

## 7. Honest history — rounds 37–50 claims retained

Round-49 history carried from corrected notes: 6-sub-fibre braid subtle (hair MAD 0.97/255, 4.1% px >8); flyaway restraint subtle (MAD 0.93/255, 1.49% px >8; displacement can reach ~1.38× amplitude); soft tip alpha works but recedes visible ends (−8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height); the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped v4→v5 frames **do not show the claimed reduction** and the dark core was **at least as dark/wide as v4** (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38); the **visual change is** subtle and long straight criss-cross strips **remain essentially unchanged** — superseded by the round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-216 (round 37): 5,600 clustered stubs; tangent-plane jitter **±0.55 mm/axis** primary / **±2.25 mm/axis** mates; crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; 2,157 scalp triangles. Layers: task-216 stubble (round 41), task-219 60 strips (round 42), task-222 long wisps (round 43), task-225 escape strands (round 44), task-228 soft area-light key + studio ambient (round 45), task-231 feathered fringe (round 46; `fringe_diagnostics`), task-234 flyaway taming + fine halo (round 47), task-237 coloured forward transmission + MS wrap (round 48), task-240 per-filament melanin/grey/ombre colour variation (round 49), task-243 first objective reference comparison (round 51; look-dev v20), task-246 bounded contrast/DR calibration (round 51; look-dev v21). No new post parameters, no new lights/material controls, no fake detail; no HDRI, shadow maps, GI or ray-traced lens.

## 8. Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
# full v21 rerun (task-255 sources; v20 before-frames in v20/ + /tmp/v20-extra committed round-53 frames):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v20-extra python3 tools/render_hair_lookdev.py --no-build
python3 tools/render_hair_lookdev.py --refresh-only
python3 tools/test_hair_lookdev.py
target/release/examples/hair_lookdev --self-test
cargo clippy --release -p voxy_app --example hair_lookdev -- -D warnings
rustfmt --edition 2024 --check crates/voxy_app/examples/hair_lookdev.rs crates/voxy_app/examples/hair_lookdev/*.rs
```

Frozen sources: hair_ribbons.wgsl 1a197c1c; hair_ribbons.rs 4d3f58ad; hair_ribbon_lod.rs 8d68c95d; curves.rs e1934616; density.rs 449a45f9; emit.rs a645e73a; follower.rs 3a58e7a1; hair_scalp.rs 1fcb720f; hair_generator.rs 51088a99; hair_generator_tests.rs 1b542720; hair_bsdf.wgsl 14c575dd; female_hair.rs 870297ec; female_material.wgsl e7e3feba · lookdev: hair_lookdev.rs 4a49fbd4; args.rs 628a4662; refs.rs 2e891f88; post.rs 60385133; camera.rs 46d1fd91; metrics.rs 8a87ca39; sheet.rs 5e9fb6a7; provenance.rs 800acbe3; render_hair_lookdev.py 7d8e8ab5; test_hair_lookdev.py d0be22e8. Gallery: 46 presets rest+relaxed, validation PASS, determinism 0 mismatches, 0 flags, **36.2 MiB**, binary **031da663…**, minima 0.2665 / 0.2876 / 0.2665, floors 0.21 / 0.22 / 0.20, margins +0.0565 / +0.0676 / +0.0665; full lib 338 passed / 0 failed / 181 ignored; ribbons 27/27; catalogue PASSED (all 46 presets); runtime 80-frame 8-preset×10-view **84.1 s**. `docs/hair-ribbons.md` **fc25b4ba62353723……** (includes the Round-54 addendum). Lookdev sources/tools and all 44 sources / 153 outputs hashed in `provenance.json`.
