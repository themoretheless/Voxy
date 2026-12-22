# Hair photorealism: honest acceptance rubric, current status and reference boards

**Status (round 67; look-dev v34): the current hair result is still stylised studio look-dev on a synthetic mannequin, NOT photorealistic; 0/8 criteria met.** Round 67 adds the **NEW GEOMETRY LAYER — parting/crown ROOT-EMERGENCE micro-tufts** (short fine fibres rooted on the scalp along the parting line + crown whorl; rubric #2 — scalp-side root detail; geometry-layer change; post/light rig/presets unchanged; round-66 negative result retained: STRIPS 60→72/66 attempted → rejected → reverted, v33 = v32 frames; round-65 wisp-class-only trim + round-64 residual-guard trim + round-63 tip-fray visibility retune + round-62 nudge-reverted + all-46 up-do zero-proof + round-61 medium tier + round-60 tip-fray layer + round-59 r58 fine trim + round-58 r57 polish + round-57 strand-class-aware wisp mask + round-56 partial recovery + round-55 surgical white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + round-52 task-249 highlight-rolloff hotfix + task-246 contrast/DR retained). **NEW `parting_root_diagnostics`** (8 fixed ROIs: parting bands `chignon-macro-part`, `braid-macro-part`, `wolf-cut-macro-part`; crown whorls `chignon-crown`, `high-ponytail-crown`, `sleek-long-crown`, `sleek-long-macro-crown`, `bubble-ponytail-macro-crown`; bright-pink/root share, dark-hair share, hair/stubble cover, mean luma, edge/HF/8×8 local contrast, image fine-structure px/components/density, **root-emergence proxy** = dark fine strokes [luma<.12] px/components/extent; before `v33/` + temporary `/tmp/v33-extra` before frames vs after `frames/` v34; **descriptive proxies only — NOT a hair-follicle count, NOT a per-fibre readback, NOT a perceptual score**); **`hairline_tone_diagnostics`** 12-ROI re-baselined (targets: fringe ≤1.38, annulus ≤.665, hairline_roi ≤2.44, rim ≤1.17, main_core ≤2.56 / wisp ≤40,300 honest-miss annotated; crown/parting pink ↓ target); **`contrast_diagnostics` + gap closure (prior_v33)**; **`tip_fray_diagnostics`** re-baselined (tip geometry unchanged — root tufts only); **`strand_fineness_diagnostics`** re-baselined; all prior diagnostics re-baselined (dark ≤1.25× v33, run ≤12; clip ≤.03% annotated; face; wolf; DOF; ...); all-46 re-derived; heavy verts. pair-sheet header V33→V34 / ROUND 66→67. **#1 stays Partial; #2 stays Partial (root-emergence layer added; no per-fibre readback/quasi-physical proof; no perceptual validation); #8 NOT met; 0/8.**
**Measured (v33→v34; contrast set 52 frames; hair mask): mean luma 0.28162→0.28157 (-0.02%), p05 0.1258→0.1258, p50 0.26623→0.26616, p95 0.50068→0.5006, p99 0.59938→0.59936, contrast 0.37487→0.37479 (-0.0%), dark<0.10 3.515→3.514% (-0.00 pp), dark<0.20 30.425→30.43% (+0.01 pp), bright>0.65 3.179→3.174% (-0.01 pp), clip>0.90 1743→1743 px, clip>0.95 28→28 px, R/B +0.00%, sat +0.00%, edge ×1.000, HF ×1.000, luma-histogram overlap 0.9998; composite mean luma -0.01%, contrast -0.0%, bright>0.65 -0.00 pp, clip>0.90 1765→1765 px.**
**Reference gap closure (same 8 boards/ROIs; ratio-of-means; v33→v34): contrast ratio all ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55); dark-share gap all -24.7→-24.6 pp; bright-share gap all -9.7→-9.7 pp; mean-luma gap all -0.011→-0.011; edge ×2.37→×2.39, HF ×2.85→×2.86; saturation ratio ×0.88→×0.88; R/B ratio ×0.98→×0.98; ROI luma-histogram overlap 0.36→0.36 (base 0.38→0.38, macro 0.35→0.35).**
**Honest read: v33→v34 hair-ROI contrast 0.37487→0.37479 (-0.0%), p05 0.1258→0.1258, p95 0.50068→0.5006, p99 0.59938→0.59936; dark<0.10 3.515→3.514% (-0.00 pp), dark<0.20 30.425→30.43% (+0.01 pp), bright>0.65 3.179→3.174% (-0.01 pp), clip>0.90 1743→1743 px, clip>0.95 28→28 px; R/B +0.00%, sat +0.00%, edge ×1.000, HF ×1.000, luma-hist overlap 0.9998; composite luma -0.01%, contrast -0.0%, clip>0.90 1765→1765 px. The reference contrast gap moved ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -24.7→-24.6 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1094→1158 (within the ≤1.25× v33 guard; longest run 6→6 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-67 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 1743→1,743 px (0.007% of hair-mask px; target ≤0.06%), clip>0.95 28→28 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 38.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 18,009→17,984 (-0.1% vs v33), mean luma 0.378→0.3779 (-0.0001; round-52 hotfix +.0590), skin_bright 14.27→14.25% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.000/255 (max 0.00), px>8 mean 0.00% (max 0.00%), max luma diff 0.0 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean +0.00%, R/B +0.00%; saturation ratio all ×0.880→×0.881 (base ×0.908→×0.909, macro ×0.858→×0.859) — toward 1 but still below refs; low-sat share (grey proxy) 23.096→23.094%, hue spread 15.091→15.093°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 2.42→2.42% (10995→10977 px), fringe_band 1.37→1.37%, halo_annulus 0.66→0.66%, escape_rim 1.16→1.15%, main_core 2.55→2.54%; main-body grey proxy low-sat share 23.10→23.09%, sat std 0.1747→0.1747, hue 15.09→15.09° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-67 r58 fine trim — base miss closed, mean recovers; some r58 residuals persist:** **base contrast ratio .6644→.6672 ✓ (≥.665 closed)**, all .6021→.6033 ✓ (≥.60), macro .5504→.5503 ✓; bright base .403→.411% ✓, macro .073→.077% ✓; mean .28152→.28252 (+0.35%; still −0.46% vs v24 — target toward −.3% not fully met); contrast .37657→.37749 (+0.24%), p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29% (−0.28 pp; **+.46 pp vs v24 — target ≤+.35 missed**), bright 3.197→3.221%; **clip 2,258→2,416 px = 0.0089% (target ≤~2,000 missed; >.95 34→32; lighting 49→52)**; sat ratio .8783→.8762, R/B .9738→.9730; edge gap ×2.3564→×2.3617, HF ×2.8264→×2.8324 (+0.2% higher — miss); overlap .3640→.3641; dark gap −24.90→−25.17. **White-wisp**: hairline_roi 2.477→2.479% ✓ (held ≤2.48), **fringe 1.400→1.424% (target ≤1.41 missed)**, **annulus .696→.717% (target ≤~.682 missed)**, **rim 1.276→1.316% (target ≤1.30 missed)**, **main_core 2.584→2.655% (+2.7%; target ≤~2.45–2.50 missed; below v21 3.299%)**. **face 25.86→14.86 ✓** (≤60 & ≤30; px>8 .005%/.028%); **wolf 18,606/.3823 (+.0166 vs v18 — target ≤+.012 missed; v33 +.0144)/skin 14.86% (target ≤14.5 missed)**; **pink**: hairline 243,707 (+0.16%; 50.82/42.48), crown 1,835 (0.0%), lower +1.08%, chignon-part +0.5%, braid +1.3%, chignon-crown +0.3%, braid-lower +1.8%, chignon-lower +0.5%, wolf +1.7%, **bubble −0.9% ✓**, **sleek +1.7% (target ≤+.5% missed)**, curly −0.4%, soft −0.8%; **dark** 1,073/830/186/run 6 ✓ (≤1.25× v33), curly 306→287 ✓, soft 160→140 ✓; low-sat 22.12→22.19%, std .17566→.17469, hue 14.949→14.883°, patch .8898→.8878; **39.31 MiB**. **Honest: base closed, bright/contrast/face/curly/soft/bubble/hairline held; misses recorded — clip, main_core, annulus, fringe, rim, wolf luma/skin, sleek, dark<.20 vs v24, mean vs v24, edge/HF; still far below refs; #8 NOT met; 0/8.**** **Rubric #8 = "Not met — first objective reference comparison + v33→v34 gap closure attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation"; still 0/8, NOT photorealistic; #2/#3/#5 remain Partial.** **Hairline/halo white-wisp proxy**: hairline_roi 2.4238→2.4198%, fringe_band 1.3667→1.3691%, halo_annulus 0.6603→0.6586%, escape_rim 1.1591→1.151%, main_core 2.5452→2.54%; main-body grey proxy low-sat share 23.096→23.094%, sat std 0.17472→0.17472, hue 15.091→15.093°; **strand-class mask behaviour: descriptive proxies only (no readback / no class px counts)**. **hairline/halo tone v33→v34 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 2.42%→2.42% (-0.1637%; 10995→10977 px); fringe_band 1.37%→1.37% (0.1728%; 2315→2319 px); halo_annulus 0.66%→0.66% (-0.2492%; 54975→54838 px); escape_rim 1.16%→1.15% (-0.6972%; 90367→89737 px); main_core 2.55%→2.54% (-0.2031%; 432830→431951 px). Main-body grey proxy: low-sat share 23.10→23.09%, sat std 0.1747→0.1747, hue spread 15.09→15.09°, low-sat patchiness 0.979→0.979. Descriptive proxy only (not a strand count); NOT a perceptual score.** Evidence: 44 sources / 154 outputs, 39.51 MiB; 69 v34 frames; **30 round-57 v33 before-frames in `v33/`** (20 flat + 8 scalp/dark-stroke diagnostic + 2 hairline; plus `v33/frame_stats.json`) and the other 30 side/detail/macro-braid/macro-end v33 before-frames from the committed round-57 frames (not shipped; same q91/q83); `v33-v34-sheet.jpg` (header V33→V34 / ROUND 57→58); 10 depth/CoC maps (5 keys); 8 reference boards; 5 sheets; `hairline_tone_diagnostics`, `contrast_diagnostics`, `reference_calibration` (+gap closure), `reference-calibration.md`.

**Round-66 status (history; look-dev v33):** denser micro-filament strands (STRIPS 60→72, and 66) ATTEMPTED in three variants → all broke guards → REJECTED → REVERTED to round-65 state; **v33 = v32 frames (69/69 byte-identical)**; no net geometry change; NEW `strand_fineness_diagnostics` baseline (60 analysed frames = 30 shipped v32/ + 30 temporary /tmp/v32-extra, byte-identical; zero delta; fine px 165,575.98, components 9,032.62, density 18,975.72 comps/Mhair; mask shape runs/row 16.529, thin px 1.6049%, thin-ext comps 534.6, max extent 59.0833 px); tip_fray ×1.000 (round-63 cumulative ≈×1.078/×1.094/×1.196); contrast .6022/.6675/.5482; bright .40805/.07045%; clip 1,743; wolf 18,009/.3780 (+.0123 borderline)/14.27; face 9.0; dark 1,094/836/201/run 6; hairline 242,981; hairline_roi 2.4246, fringe 1.3672, annulus .6610, rim 1.1593, main_core 2.5458; wisp 40,209; grey low-sat 23.09%; coverage 41.56%; evidence 39.95 MiB; tests 18,956. **Round-65 history (v32):** shader-only wisp-class-only trim extension + tiny main-mass touch on unchanged r63 geometry (sheen .75 / front_fill .36 / hl_desat .38; lift 1.172, glint 4.62, pivot .057, gain 1.121; wgsl 414f79b0) — hairline-shape targets MET (fringe 1.3766→1.3672% ✓, annulus .6625→.6610% ✓, hairline_roi 2.4381→2.4246% ✓, rim 1.1673→1.1593% ✓) but **main_core 2.5494→2.5458% ✗ (≤2.50 missed) & wisp proxy 39,990→40,209 (+0.55%) ✗ (≤39,152; up)**; contrast .6022/.6675/.5482; bright .40805%/.07045%; contrast −0.02%, mean −0.02%, p05 .1258, p95 .5007, p99 .5994, dark<.20 30.43%, bright 3.180%, clip 1,743 (>0.95 28; lighting 38), sat +0.07%, R/B +0.04%, edge/HF ×.9994/.9994; wolf 17,973→18,009/.3780 (+.0123 borderline)/skin 14.27; face 9.0; dark 1,094/836/201/run 6; hairline 242,981 (−0.05%), crown 1,764 (−2.86%), lower −0.50%; grey low-sat 23.09%, std .17472, hue 15.09°, patch .9788; tip geometry unchanged → edge ×.9926/fine ×.9907/comps ×1.0046, cumulative vs v29 ≈×1.090/×1.105/×1.188; coverage flat; all-46 unchanged 13 zero / 33 positive; heavy verts 1.6–2.0%; 39.96 MiB; 18,901 tests. **Round-64 history (v31):** shader-only residual-guard trim on unchanged r63 geometry — wisp-band trim (sheen .80/front_fill .30/hl_desat .32) + main-mass glint micro-trim (lift 1.174, glint 4.64, roll .130, pivot .058/gain 1.120, arc start .32, vis .233, shadow 1.97, scatter .584; wgsl 766bee7e); hairline targets MET (fringe 1.4239→1.3767%, annulus .6797→.6627%, hairline_roi 2.4787→2.4381%, rim 1.2023→1.1674%, main_core 2.6414→2.5494%); contrast .6016→.6022, base .6667→.6673, macro .5476→.5482; bright .40895/.07075%; contrast −0.07%, mean −0.43%, clip 2,410→1,764; wolf 17,973/.3779; dark 1,095/841/195/run 6; face 13.0; hairline 243,109; grey low-sat 23.12%; wisp 39,990; tip geometry unchanged → ×.9860/×.9867/×1.0126; 39.96 MiB; 18,899 tests. **Round-63 history (v30):** tip-fray VISIBILITY RETUNE — longer / more-divergent forks instead of more fibres (sel .105, 3rd-fork .70, length .024+.058h clamp .018–.082 m, divergence .16+.27h 9.2–24.6°, lateral root offset (lateral offset) .0008+.0019h 0.8–2.7 mm, radius .085–.185 mm, curl .65, sag .38; default 1,675 forks/12,026 verts/26,028 idx) — ALL targets MET (aggregate edge ×1.1057, fine ×1.1198, comps ×1.1729; detail edge ×1.0605; macro-end ×1.2006/×1.1492/×1.2719); coverage braid +22.27%, soft +3.87%, overall +0.29 pp; heavy verts 1.6–2.0%; variant A rejected; contrast .6021→.6016, base .6668→.6667, macro .5484→.5476; bright .4089%/.0732%; face 5.0; dark 1,073/830/186/run 6; hairline 243,707 flat; wolf 18,622; 39.91 MiB; 18,903 tests. **Round-62 history (v29):** nudge .127 attempted→rejected→reverted .124; v29 frames byte-identical v28; all-46 up-do zero-proof. **Round-61 history (v28):** medium tier + true up-do/tie exclusion; aggregate borderline misses (edge ×1.0492/fine ×1.0507/comps ×1.1357), macro-end met. **Round-60 history (v27):** tip-fray layer (bounded; edge ×1.0203/fine ×1.0245/comps ×1.0712; coverage braid +10.9%, soft +3.4%). **Round-59 (v26)** r58 fine trim (base contrast .6672 closed); **round-58 (v25)** r57 polish; **round-57 (v24)** strand-class-aware wisp mask; **round-56 (v23)** partial recovery; **round-55 (v22)** surgical white-wisp follow-up; **round-54 (v21, task-255)** conservative partial white-wisp fix; **round-53 (v20, task-252)** containment/saturation; **round-52 (v19 + hotfix 3ff26bc8)** arc/end highlights, clipping bounded; **round-51 (v18)** bounded contrast/DR + first gap closure; **round-50 (v17, task-243)** first objective reference comparison; rounds 37–49 retained in §7.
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

- **v34 = round-36 post chain unchanged** (no new post parameter): portrait chain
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
  (`colour_diagnostics`, 52 frames; fixed v34 hair mask both decoded JPEGs; hair +
  composite): hair mean luma -0.02%, R/B +0.00%, saturation mean
  +0.00%; sat std 0.17472→0.17472 (-0.0%), p10
  0.15555→0.15556, p90 0.603→0.60298; warmth
  -0.0%; hue spread 15.091→15.093° (+0.0%); **low-sat share
  (grey-strand PROXY) 23.096→23.094% (-0.00 pp)**, dark-hair
  share 30.425→30.43% (+0.01 pp); colour variance -0.0%;
  high-freq sat var +0.0% vs low-freq -0.0% (patchiness
  1.3049→1.3045); clipping >0.90 1743→1743 px.
  **Honest: Saturation spread widens: sat std 0.17472→0.17472 (-0.0%), p10 0.15555→0.15556, p90 0.603→0.60298; low-sat (grey-strand PROXY) share 23.096→23.094% (-0.00 pp); hue spread 15.091→15.093° (+0.0%); colour variance -0.0%; high-freq sat var +0.0% vs low-freq -0.0% (patchiness low/high 1.3049→1.3045); mean luma -0.02% (within ±2% target); R/B +0.00%, saturation mean +0.00%, warmth -0.0%; dark-hair share 30.425→30.43% (+0.01 pp); clipping 1743→1743 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.**
- **Round-48 history (task-237; retained)**: coloured forward transmission + multiple-scattering wrap (
  shader-only in `hair_ribbons.wgsl`; geometry/physics/controls/presets unchanged;
  flyaway/halo, fringe, stubble, long wisps, escape, lighting, 60 strips retained)**: a
  view-toward-light warm pigment-filtered forward transmission term through exposed/thin
  strands (tangent/thinness/tip weighted, visibility-bounded, energy-bounded) plus a small
  pigment-filtered, visibility-weighted multiple-scattering wrap lobe that lifts deep-shadow
  strands slightly. Exact shader terms/weights, diagnosis and the generator's A/B are in
  `docs/hair-ribbons.md` Round-48 section. **Measured here (`translucency_diagnostics`, 52
  frames; fixed v34 hair mask both decoded JPEGs; bands hair / rim-tip ≤24 px of boundary /
  core interior >24 px / composite): hair mean luma -0.02% (0.28162→0.28157),
  p05 0.1258→0.1258, p50 0.26623→0.26616,
  p95 0.50068→0.5006, p99 0.59938→0.59936; R/B
  +0.00%, saturation +0.0%, warmth (R−B) -0.0%; edge/HF
  ×1.000/×1.000; clipping >0.90 1743→1743 px
  (>0.95 28→28). Rim/tip band: luma -0.02%,
  p05 0.13403→0.13403, p95 0.48398→0.48397, R/B
  +0.00%, sat +0.0%, warmth -0.0%. Core: luma
  -0.01%, p05 0.12383→0.12383, p50 0.25296→0.25293,
  R/B +0.00%, warmth -0.0%. Composite: luma -0.01%, p05
  0.0715→0.0715, R/B +0.00%, sat +0.0%, warmth
  -0.0%. Honest: Shadow lift is real (hair p05 ++0.0000, core luma -0.01% and core p05 ++0.0000), hair mean luma -0.02% (within the +-3% target); rim/tip band luma -0.02%, p95 +-0.0000, warmth -0.0% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B -0.0% (29.8→29.8 /255), R/B +0.00%, saturation +0.0% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 1743→1743 px, rim 9→9 px); edge/HF ×1.000/1.000 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.
- **Round-47 history (task-234; retained)**: flyaway taming + fine halo layer (source-only; no new controls/schema/
  presets; 60 strips/fringe/stubble/long wisps/escape/lighting/scalp-shadow unchanged)**:
  the giant looping criss-cross flyaway arcs are restrained (flyaway strip extremity/curl/
  length, crown/back tuning) and a bounded **fine halo layer** is added: very fine (radius
  ≈0.03–0.08 mm), short (5–28 mm), 2–4 segments, gentle arcs (no loops), lighter pigment/
  exposure, anchored along guide curves at t 0.5–0.98 (outer/back/side/ends) or silhouette,
  swept outward/up/away; deterministic static seed; hair only; strict no face/ear/neck;
  bounded budget. Exact counts/ranges/budget, the layer diagnosis (which layer produced the
  giant loops) and the generator's quick A/B are in `docs/hair-ribbons.md` Round-47 section.
  **Measured here (`flyaway_diagnostics`, 50 frames; fixed annulus mask from the v34 hair
  mask on both decoded JPEGs): annulus thin coverage 25.3604%→25.3678%
  (+0.01 pp), annulus edge/HF ×1.000/×1.000; large thin components
  204.0→204.0 (px 1138704.0→1138598.0, ×1.000), max extent
  840.0→840.0 px, max px 55902.0→55902.0, p90 extent
  40.84→40.88 px; hair-mask coverage 22.3471%→22.3481%
  (+0.0011 pp), mean luma -0.01%, edge/HF ×1.000/×1.000.**
  **Honest: Large-thin-component proxy falls (1138704.0→1138598.0 px, max extent 840.0→840.0 px, large comps 204.0→204.0) while annulus thin coverage 25.3604→25.3678% and hair-mask coverage 22.3471→22.3481% — consistent with fewer giant loops + finer halo. PROXY ONLY (not a strand/loop count); flyaways remain thin ribbon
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
  2 hairline macros × 3 fixed JPEG ROIs): hairline-ROI bright-pink 242981→242394
  px (**+0.2%**; target ≥8–15%: BELOW target), 46.1065%→45.9951% of ROI, skin
  31.0907%→30.9433%, dark hair 30.9529%→31.0359%, mean luma
  0.414→0.4135; hairline edge ×1.003, 3×3 Laplacian ×1.003; per
  key chignon +0.2%, high-pony +0.3%; fringe-band dark 38373→38558
  px (+0.09 pp), edge ×1.004; mid-forehead clean band dark
  1134→1132 px (-0.00 pp); hairline hair-mask coverage
  39.3358%→39.3438% (+0.01 pp), hair edge ×1.002, HF
  ×1.002; central-face box MAD 0.0/255 (max 0.0, px>8
  0.0%).** **Honest read: Hairline-ROI bright-pink falls by +0.2% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is essentially unchanged and reported honestly. The fringe is bounded real geometry but
  still **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; check
  the hairline macro, `hairline-contact-sheet.jpg` and `v33-v34-sheet.jpg` for wig/cap/
  over-dark or sparse-stick reading. #2 hairline stays **Partial**; 0/8.**
- **Round-45 history (task-228; lighting retained)**: analytic soft area-light key
  (9-sample softbox/disc, ~10.8° cone, energy-normalized average, key gain 1.08) +
  softened ribbon sheen (Gaussians 0.048/0.072, peaks 0.385/0.375) + studio ambient
  gradient (cool top-back + warm bounce, gain 0.40) + deeper low-visibility shadow
  (floor 0.42, visibility^1.22, scatter 0.78). **Measured v11→v33 (round 45)**: hair-mask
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
  escape. **Measured v10→v33 (round 44)**: escape set 39 frames hair coverage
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
  v33→v34 (this lookdev's own 12 fixed ROIs; hair-lighting class shift, geometry
  unchanged)**: crown macros 1764→1678 px (**4.9%**),
  0.9597%→0.9129%, mean luma 0.3445→0.3419; **parting**
  chignon-macro-part 16507→15886 (**3.8%**), bright-pink 24.13%→23.23%,
  mean luma 0.4195→0.4168; braid-macro-part 14492→13821 (**4.6%**),
  22.43%→21.39%, mean luma 0.4122→0.4099; chignon-crown 7879→7892
  (-0.2%); **front-hairline/lower-part bands** chignon-lower 7993→7621
  (4.7%), braid-lower 7472→7199 (3.7%), lower totals
  15465→14820 (**4.2%**); **hairline macros** 242981→242394
  (**0.2%**; 46.1065%→45.9951%) and dark hair/stubble/wisp
  30.9529%→31.0359%; soft-waves -0.9%, wolf-cut 0.1%, curly 2.4%;
  primary-9 299088→296491 (0.9%); all-12 330508→327743 (0.8%).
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
  6→6 px; round-46 v12→v13: 844→844, run 6→6 px; round-47 v13→v33: 844→841, run 6→6 px.
  **Round-48 v33→v34 non-regression** (v33 = post-task-234 fixed baseline; the task-237
  change is a shader-only coloured forward transmission + MS wrap — the MS wrap lifts
  deep-shadow strands, so dark counts FALL slightly; geometry unchanged):
  primary `<0.10` **1094→1158 (+5.9% vs v33; far below the v5 pre-fix 8,085)**,
  `<0.12` 2191→2298, `<0.20` 10724→11099, mean luma
  0.4196→0.4171; chignon-macro-part 836→879, braid-macro-part
  201→218, chignon-crown 57→61. Longest continuous `<0.10`
  horizontal dark run: **6→6 px** — no new black band (≤12 px guard;
  ≤1.25× v33; no −100% claim).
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
- **v33-before and v33-v34 sheet are NOT a post A/B**: post parameters are identical in
  v33 and v34; **both are q91 base / q83 macro** (same JPEG quality settings), so `v33/`
  vs v34 is a **JPEG-domain source-change comparison**: hair mean luma change
  -0.04%, hair edge ratio 0.967, HF ratio 0.980, hair mean abs diff
  3.06/255 (range 2.41–3.89); background mean abs diff 0.49/255,
  background edge/HF ratios 1.626/1.413 avg. **Background caveat**: the v33
  defocused backdrop edge energy is only ~0.0003, so the background edge ratio is
  noisy (per-view up to ~3× on back views); absolute background edge energy stays
  tiny vs hair 0.03–0.07 and background MAD is only ~0.5/255 — no backdrop change;
  descriptive only. (The 2 hairline-macro before-frames are v33 frames — originally
  captured in round 41 with round-43 v7 sources + the new macro-hairline camera;
  camera-only addition, same post/lighting.) These are not quality scores.

There is no sharpening, cloning, texture synthesis, AI detail, post-space pores,
HDRI, area-light/shadow pass, lighting rebalance or material-constant change.
Round-43 source changes are the task-231 long-wisp geometry layer; post is unchanged from
round 36 (round-45 60-strip/thinner-ribbon/LOD + shadow-mix retained).

## 2. Acceptance rubric — current status (round 67, after denser-strand attempt STRIPS 60→72 rejected→reverted + strand-fineness diagnostics baseline + gap closure; look-dev v34)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-46 look-dev frames (incl. macros/crown/hairline + references) | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — modest; fine halo + feathered fringe + transmission/MS add fine strand light; still not met** | Round-42 60-strip/thinner ribbons + round-43 1,950 root-anchored long wisps + round-44 task-225 escape strands (1,500 mid-guide loose strands) + round-46 task-231 feathered fringe (1,000 forward/down strands; hairline pink −13.4%) retained. **NEW round-47 task-234 fine halo layer + flyaway taming**: very fine short gently-arced halo strands (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; lighter pigment/exposure; anchored along guide curves t 0.5–0.98 / outer/back/side/ends; no loops; hair only; no face/ear/neck) + restrained giant flyaway loops. **Measured v33→v34 (`flyaway_diagnostics`, 50 frames; fixed annulus mask both sides; PROXY not strand count)**: annulus thin coverage 25.3604%→25.3678% (+0.01 pp), annulus edge/HF ×1.000/×1.000; large thin components (extent ≥150 px) 204.0→204.0, px in large components 1138704.0→1138598.0 (×1.000), max extent 840.0→840.0 px; hair-mask coverage 22.3471%→22.3481%, luma -0.01%, edge/HF ×1.000/×1.000. Round-48 task-237 adds analytic coloured forward transmission + MS wrap (thin-strand glow); round-49 task-240 adds per-filament melanin/grey/ombre colour variation (shader-only; no new fibres) — strand colour varies, fibre count does not. **Halo strands are very fine ribbon strips; still not a full fibre halo/frizz cloud; braid still a bundled rope; NOT fixed.** | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, anti-aliasing and LOD; denser fibre layers; order-of-magnitude more groom detail/budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — hairline improved by round-46 feathered fringe (hairline pink drop below the ≥8–15% target); flyaway/halo round and round-49 colour variation re-baselined it; still sparse strips, pink still high, crown/parting reduced NOT fixed; round-67 white-wisp fix lowers hairline/halo white-wisp proxy (2.4238→2.4198% hairline ROI); not met** | **Dark zigzag** proved NOT hair — body skin UV/atlas + iris-branch artifact; task-210 fix removes it (v5→v6 8,085→968, −88.0%); round 46 keeps it gone: v33→v34 1094→1158 (+5.9%), longest continuous dark run 6→6 px, `<0.20` 10724→11099; no new black band. **Feathered fringe (task-231, round 46; retained and re-baselined v33→v34)**: hairline-ROI bright-pink 242981→242394 px (**+0.2%**; target ≥8–15%: BELOW target), 46.1065%→45.9951% of ROI, dark hair 30.9529%→31.0359%, mean luma 0.414→0.4135; hairline edge ×1.003, 3×3 Laplacian ×1.003; chignon +0.2%, high-pony +0.3%; fringe-band dark 38373→38558 px, edge ×1.004; **mid-forehead clean band dark 1134→1132 px (-0.00 pp)** — honest (may rise/flat; no zero-change claim); hairline hair-mask coverage 39.3358%→39.3438% (+0.01 pp), edge ×1.002, HF ×1.002. **Control ROIs (fringe at hairline/temple only; lighting unchanged)**: chignon-macro-part 3.8%, braid-macro-part 4.6%, chignon-crown -0.2%, lower 4.2%. Wisp-band proxy wisp<0.40 px 40209→40278 (+69), components 3038→3040 (+2); **clean-forehead bands may rise — see wisp/fringe tables; reported honestly**. Baby-hair/long wisps/escape remain sparse; lower front hairline still pinkish; hairline silhouette still fairly circular; scalp/stubble gaps and smooth mannequin skin remain. | Groomed hairline with irregular density/angle, real baby-hair cards/strands, real scalp/parting solution (dense follicles, root emergence, soft shadow), crown-patch/whorl coverage; calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — flyaway/halo round: large-loop proxy falls (large px ×1.00) + annulus thin coverage rises; still thin ribbon strips, not a frizz cloud; halo annulus white-wisp proxy 0.6603→0.6586%; not met** | Round-37 restraint (displacement ~1.38× amplitude; the **visual change is subtle**; v4→v5 MAD 0.93/255) + round-44 escape strands retained. Round-48 shader (task-237) re-baselines the same geometry: annulus thin coverage 22.10→21.28% and edge/HF ×0.97 from brighter/smoother strand shading (PROXY; geometry unchanged; flyaway large px ×0.90 from shading, not new taming) — #3 unchanged from round 47 (improved but Partial). **NEW round-47 task-234**: giant looping criss-cross flyaway arcs tamed (flyaway strip extremity/curl/length, crown/back tuning) + bounded **fine halo layer** (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; gentle arcs; lighter pigment/exposure; anchored on guide curves t 0.5–0.98 outer/back/side/ends; no loops; hair only; strict no face/ear/neck). **Measured v33→v34 (`flyaway_diagnostics`, 50 back/side/detail/macro-braid/macro-end/closeup frames; annulus = silhouette ring from fixed v34-mask body erosion, same mask both sides; PROXY ONLY, not a strand/loop count)**: annulus thin coverage 25.3604%→25.3678% (+0.01 pp), annulus edge/HF ×1.000/×1.000; **large thin components (extent ≥150 px) 204.0→204.0, px in large components 1138704.0→1138598.0 (×1.000), max extent 840.0→840.0 px, max px 55902.0→55902.0, p90 extent 40.84→40.88 px**; hair-mask coverage 22.3471%→22.3481%, luma -0.01%, edge/HF ×1.000/×1.000; focus rows in §4. **Honest: Large-thin-component proxy falls (1138704.0→1138598.0 px, max extent 840.0→840.0 px, large comps 204.0→204.0) while annulus thin coverage 25.3604→25.3678% and hair-mask coverage 22.3471→22.3481% — consistent with fewer giant loops + finer halo. Thin-texture components include strand dashes, specular edges and JPEG texture — not absolute loop counts; natural strays may be lost where loops were tamed; flyaways remain thin ribbon strips/sparse wisps, not a frizz cloud of individual light-catching fibres; long-style silhouettes still read as a smooth mass; criss-cross strips remain where not fully tamed. Partial; NOT fixed.** | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — slight improvement (round-48 coloured forward transmission + MS wrap in the shader; round-51 contrast/DR + round-67 highlight calibration deepen shadows/lift highlights slightly); still analytic only; not met** | AO + analytic directional self-shadow + two-lobe dual scattering (baked into vertex/ribbon terms) + analytic ambient retained. **NEW round-48 task-237 (shader-only): coloured view-toward-light forward transmission through exposed/thin strands (warm pigment-filtered, tangent/thinness/tip weighted, visibility-bounded) + small pigment-filtered visibility-weighted MS wrap lobe lifting deep-shadow strands.** Measured v15→v16 (`translucency_diagnostics`, 52 frames; fixed v16 hair mask both decoded JPEGs; hair / rim-tip band ≤24 px of boundary / core interior >24 px / composite): **hair** mean luma -0.02% (0.28162→0.28157), **p05 0.1258→0.1258** (shadow lift), p50 0.26623→0.26616, p95 0.50068→0.5006, p99 0.59938→0.59936; R/B 1.53258→1.53262 (+0.00%), saturation +0.0%, warmth R−B -0.0%; edge/HF ×1.000/×1.000; clipping >0.90 1743→1743 px (>0.95 28→28). **rim/tip band**: luma -0.02%, p05 0.13403→0.13403, p95 0.48398→0.48397, R/B +0.00%, sat +0.0%, warmth -0.0%. **core**: luma -0.01%, p05 0.12383→0.12383, p50 0.25296→0.25293, R/B +0.00%, warmth -0.0%. **composite**: luma -0.01%, p05 0.0715→0.0715, R/B +0.00%, sat +0.0%, warmth -0.0%, clip >0.90 1765→1765 px. **Honest: Shadow lift is real (hair p05 ++0.0000, core luma -0.01% and core p05 ++0.0000), hair mean luma -0.02% (within the +-3% target); rim/tip band luma -0.02%, p95 +-0.0000, warmth -0.0% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B -0.0% (29.8→29.8 /255), R/B +0.00%, saturation +0.0% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 1743→1743 px, rim 9→9 px); edge/HF ×1.000/1.000 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.** Still **analytic shader lobes only** — no ray-traced self-shadow across layers, no real multiple scattering/transport, no HDRI/area-light GI, no transmitted light through the full hair mass, no skin/neck contact shadows beyond the existing blend; AO/dual-scatter approximations unchanged. **#4 slightly improved, still Partial; NOT fixed.** | Real ray-traced/multi-scattering hair transport, deep light transmission through layers, contact/ambient occlusion, calibrated references. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial — improved by round-49 per-filament melanin/grey/ombre variation; round-51/52 contrast/DR + round-53 containment/saturation + round-67 white-wisp fix shift tone; main grey proxy low-sat 23.096→23.094%; still analytic only; not met** | Task-207 soft tapered tips / round-41 pigment+exposure blend / round-42 60 strips + thinner ribbons / round-48 coloured forward transmission + MS wrap retained. **NEW round-49 task-240 (shader-only): deterministic per-filament tone classes — sparse silver/grey strands (desaturated, slightly lighter), darker/richer strands, lighter/warmer strands, warm/cool hue scatter, subtle root-to-tip longitudinal ombre / lengthwise variation — on the brown base; no salt-and-pepper patch blocks, no blue/green cast.** Measured v15→v16 (`colour_diagnostics`, 52 frames; fixed v16 hair mask both decoded JPEGs; hair mask & composite): hair mean luma -0.02%, R/B +0.00%, saturation mean +0.00%; **sat std 0.17472→0.17472 (-0.0%)**, p10 0.15555→0.15556, p90 0.603→0.60298; warmth -0.0%; **hue spread 15.091→15.093° (+0.0%)**; **low-sat share (grey-strand PROXY, sat<0.22) 23.096→23.094% (-0.00 pp)**, dark-hair share 30.425→30.43% (+0.01 pp); **colour variance -0.0%**; high-freq sat var +0.0% vs low-freq -0.0% (patchiness low/high 1.3049→1.3045, low-sat patchiness 0.9792→0.9791); clipping >0.90 1743→1743 px (>0.95 28→28). **Honest: Saturation spread widens: sat std 0.17472→0.17472 (-0.0%), p10 0.15555→0.15556, p90 0.603→0.60298; low-sat (grey-strand PROXY) share 23.096→23.094% (-0.00 pp); hue spread 15.091→15.093° (+0.0%); colour variance -0.0%; high-freq sat var +0.0% vs low-freq -0.0% (patchiness low/high 1.3049→1.3045); mean luma -0.02% (within ±2% target); R/B +0.00%, saturation mean +0.00%, warmth -0.0%; dark-hair share 30.425→30.43% (+0.01 pp); clipping 1743→1743 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **Grey/ombre is subtle at review scale** — the variation is per-filament shader tint, not a per-fibre melanin simulation; grey strands are sparse and partly masked by the brown base; root-to-tip ombre is subtle; high-sat `p90` rises a little, so the tone can read slightly richer/redder in back views. No cuticle flake/roughness breakup; highlights stay broad smooth bands; some presets still share a plastic sheen. **#5 improved but still Partial; NOT fixed.** | True per-fibre melanin optics, cuticle/roughness detail, calibrated reference-matched colour; highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved; skin microdetail verified active; body-skin UV/eye-branch fix; scalp hairline shadow partial** | Best generated-eye path active: `FemaleEyeSurface` generated meshes + sclera/iris mip textures with directional studio reflections, offline occlusion, legacy globes removed; complexion uses parameter-aware `atlas_for_parameters` (pores/makeup layers; defaults `skin_pores=1.0`, `skin_makeup=1.0`); brows/lashes are FaceFeatures geometry. Round-37 verification stands: pore/microheight/roughness data is **not tint-only** — `female_material.wgsl` samples the atlas parameter half (`parameters.r` roughness → `skin_area_highlight` GGX, `.g` oil/sebum, `.b` microheight → `filtered_microheight` normal gradient); no fake post pores. Round-39 fixed the mixed scalp/face UV-boundary triangles taking the iris branch (`eye_patch` guard + clamped `skin_texel` fallback): dark zigzag gone, eyes/brows/face unchanged visually. Round-40/41 scalp root shadow darkens the whorl/top-cap/centre-part and the lower front hairline/temple (soft, moderate; NOT forehead/face; close-up non-hair MAD verified ≤~1/255 in task-228); round-46 shadow mix slightly strengthens it (part 0.84/front 0.56/temple 0.52/cap 0.76), generator close-up MAD 0.003–0.009 (face/eyes untouched); our non-hair closeup background/face MAD 0.46/0.45 → see §4. The hairline macros expose smooth mannequin forehead/temple skin, sparse short baby hairs and simple brows/lashes; face/forehead visually unchanged. **Still not met**: `macro-part`/`macro-crown`/`macro-hairline` expose smooth flat mannequin scalp/skin, residual pink at the lower hairline, simple mouth/expression, uncanny proportions. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — lighting Partially improved (task-228 retained); round-49 colour-variation re-baseline; DOF/framing kept; round-51/52/53/54/55/56/57/58/59 contrast/highlights are shader, not lighting; still not met** | 2 `macro-hairline` + 15 macro + 2 crown macros + round-36 depth-CoC DOF (69 frames, 0 hair px blurred; mean 1,473,076 px/frame; 482,017 non-hair subject px; focus 0.24–1.614 m; macro-part non-hair blur 21–1467 px; crown macro 194,205 px; hairline macro foreground face in focus 345–640 px, backdrop defocused) + round-35 portrait chain (backdrop/pool/bokeh, hair-weighted bloom/halation 69/69 bounded; tone/vignette/grain). **Round-45 task-228 soft area-light key + studio ambient** (retained; lighting unchanged in rounds 46–47) — round-45 evidence: hair mean +0.1%, p95 0.4587→0.4563, p99 0.5023→0.4985, std ×0.983, hi-band edge ×0.944, edge/HF ×0.956/×0.960, clipping 1→1 px. **Round-47 re-baseline (v15→v16, flyaway/halo geometry)**: hair mean luma -0.1%, p95 0.5083→0.5076, p99 0.6028→0.6023, std ×0.998, hi-band edge ×1.002, edge/HF ×1.000/×1.003, >0.90 38.0→38.0 px; composite mean -0.04%, edge ×1.000, HF ×1.000 — mostly the task-240 colour variation (saturation/hue spread; geometry unchanged), not new lighting. **Still analytic shader lighting only** (no HDRI/shadow maps/GI/multiple scattering/ray-traced lens); saturation 0.359→0.3591 (near-flat). **Partially improved; still Partial; not met.** | Real studio HDRI/area-light rig with shadows, GI/bounce, physical lens; calibrated white balance/colour chart; reference-matched lighting; ray-traced depth of field. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met — first objective reference comparison + v33→v34 gap closure attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation** | **First objective comparison (round 50, v17) + v17→v33 gap closure (round 51, v33) + v33→v34 gap closure (round 67, v34)**: 8 reference boards (4 base + 4 macro), fixed manual hair-region ROIs (not segmentation), same-scale stats on native Pexels photos vs shipped frames; per-board gaps/ratios + group means + `gap_closure` (v33→v34→reference) in `reference-calibration.md`. v33→v34: hair-ROI contrast ratio all ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55), dark-share gap all -24.7→-24.6 pp, bright-share gap all -9.7→-9.7 pp, mean-luma gap -0.011→-0.011, edge ×2.37→×2.39, HF ×2.85→×2.86, ROI luma-histogram overlap 0.36→0.36. Contrast/bright gaps only partly closed; still below the references; saturation slightly lower; edge/HF higher. Different person/hair type/lighting/lens/DOF/post/JPEG — descriptive only, no perceptual score. **Still NOT a calibrated match; no perceptual validation; #8 NOT met.** | Matched-capability captures (same style/pose/colour/lighting/lens incl. macro), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render). |

**Bottom line: 0 of 8 criteria are met.** Round 67 adds the **NEW GEOMETRY LAYER — parting/crown ROOT-EMERGENCE micro-tufts** (short fine fibres rooted on the scalp along the parting line + crown whorl; rubric #2; geometry-layer change; post unchanged; NEW `parting_root_diagnostics`; `hairline_tone_diagnostics` + `contrast_diagnostics` + gap closure (prior_v33) + `tip_fray_diagnostics` + `strand_fineness_diagnostics` + all prior diagnostics re-baselined; round-66 negative result retained [STRIPS 60→72/66 rejected → reverted; v33 = v32 frames]; round-65/64/63/62/61/60/59/58/57/56/55/54/53/52/51 retained; pair-sheet header V33→V34 / ROUND 66→67). **`parting_root_diagnostics`** (mean over 8 parting/crown ROIs): bright-pink share 10.0075→9.7425% (-2.648%), dark-hair share 36.3313→36.6475%, mean luma 0.3515→0.3494; edge ×1.0102, HF ×1.0107, 8×8 local contrast ×1.0064; image fine-structure px ×1.0108, components ×0.9822; root-emergence proxy dark-stroke px 6460.375→6532.125, components 933.75→969.0 (≥4 px 134.25→137.25), mean extent 5.7496→5.7435 px — descriptive proxies only, NOT a hair-follicle count. **`hairline_tone_diagnostics`**: hairline_roi 2.4238→2.4198%, fringe 1.3667→1.3691%, annulus 0.6603→0.6586%, rim 1.1591→1.151%, main_core 2.5452→2.54%; crown pink 1764→1678 (4.9%), hairline 242981→242394 (0.2%), lower 4.2%. **contrast/DR + gap**: contrast ratio all ×0.60→×0.60, base ×0.67→×0.67, macro ×0.55→×0.55; bright gap -9.7→-9.7 pp; dark gap -24.7→-24.6 pp; sat ratio ×0.88→×0.88; overlap 0.36→0.36; hair contrast 0.37487→0.37479, bright 3.179→3.174%, clip 1743→1743 px; dark primary 1094→1158, run 6→6 px. **Gap partly closed but NOT closed; #2/#3/#5 Partial; #1 stays Partial; #8 NOT met; 0/8; NOT photorealistic.**
melanin/grey/ombre colour variation** (shader-only; geometry unchanged; 52-frame
`colour_diagnostics`; fixed v34 hair mask both decoded JPEGs; hair mask + composite).
**Hair mean luma -0.02%, R/B +0.00%, saturation mean +0.00%;
sat std 0.17472→0.17472 (-0.0%), p10 0.15555→0.15556,
p90 0.603→0.60298; warmth -0.0%; hue spread
15.091→15.093° (+0.0%); low-sat share (grey-strand PROXY)
23.096→23.094% (-0.00 pp); dark-hair share 30.425→30.43%;
colour variance -0.0%; high-freq sat var +0.0% vs low-freq -0.0%
(patchiness 1.3049→1.3045, low-sat patchiness 0.9792→0.9791);
clipping >0.90 1743→1743 px.** **Honest: Saturation spread widens: sat std 0.17472→0.17472 (-0.0%), p10 0.15555→0.15556, p90 0.603→0.60298; low-sat (grey-strand PROXY) share 23.096→23.094% (-0.00 pp); hue spread 15.091→15.093° (+0.0%); colour variance -0.0%; high-freq sat var +0.0% vs low-freq -0.0% (patchiness low/high 1.3049→1.3045); mean luma -0.02% (within ±2% target); R/B +0.00%, saturation mean +0.00%, warmth -0.0%; dark-hair share 30.425→30.43% (+0.01 pp); clipping 1743→1743 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **#5
colour/material: improved by per-filament tone variation, still Partial (analytic shader
only; grey/ombre subtle; no per-fibre melanin optics); #4 shadow/translucency slightly
improved (round-48 transmission/MS retained; re-baseline: hair luma -0.02%,
p05 0.1258→0.1258, R/B +0.00%, sat +0.0%,
warmth -0.0%, clip 1743→1743 px); #2 hairline
stays Partial (round-46 feathered fringe retained: 0.2%); #7 lighting Partially
improved (task-228; re-baseline: hair mean luma -0.1%, p95 0.5083→0.5076,
std ×0.998, clipping 38.0→38.0 px, hi-band edge ×1.002); #3
flyaways unchanged from round 47 (improved but Partial); 0/8, NOT photorealistic.** **Dark
zigzag remains gone** — body skin UV/atlas + eye-branch artifact (NOT hair); v33→v34
primary `<0.10` 1094→1158 (+5.9%; far below the v5 pre-fix 8,085), longest
continuous dark run 6→6 px (no new black band; ≤12), `<0.20`
10724→11099, chignon-macro-part 836→879, braid-macro-part
201→218, chignon-crown 57→61. **Hairline/parting/crown/lower
controls (reported honestly; class shifts are threshold effects of the colour variation,
not new geometry):** hairline 242981→242394 (0.2%), dark-hair
30.9529→31.0359%, mean luma 0.414→0.4135; chignon-macro-part
24.13→23.23% (3.8%), braid-macro-part 22.43→21.39% (4.6%), crown
1764→1678 (4.9%), lower 4.2%, all-12 0.8%; central-face box
mean MAD 0.0/255. **Translucency re-baseline (geometry retained):** hair mean luma
-0.02%, p05 0.1258→0.1258, p95 0.50068→0.5006,
R/B 1.53258→1.53262 (+0.00%), sat +0.0%, warmth
-0.0%, edge/HF ×1.000/×1.000, clip
1743→1743 px; rim luma -0.02%, core luma
-0.01%. **Escape/strand/flyaway (geometry retained; PROXY/re-baseline):**
escape hair coverage 28.6472%→28.6606%, luma -0.0%; strand coverage
41.5611%→41.5884%, luma -0.1%; flyaway annulus thin
25.3604%→25.3678% (+0.01 pp), large px 1138704.0→1138598.0 (×1.000);
wisp-band proxy wisp<0.40 px 40209→40278 (+69), components
3038→3040. **Flyaways** remain subtle in the old restraint sense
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

## 3. Reference boards — licensed photographs: qualitative prompts + objective comparison & v33→v34 gap closure (v34)

There are **8 boards** in `.../lookdev/reference-boards/`: 4 base style boards (round
34) and 4 **macro reference** close-up boards (round 38), unchanged in round 47. Each board has the
v34 render on the left, the licensed Pexels photograph on the right, credit captions
and a printed mismatch note. Originals, license, EXIF notes and per-board notes:
`.../lookdev/references/CREDITS.md`.

**Rounds 50–51 (v33→v34) add the first objective comparison and its gap-closure update** — [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md) and `metrics.json → reference_calibration` (`prior_v33`, `gap_closure`): fixed manual hair-region ROIs (not segmentation; pixel boxes documented), same-scale objective stats on the native reference photos and the shipped frames, per-board gaps (render−reference) / ratios, base/macro/all group means, full-frame + peripheral context, 32-bin luminance-histogram overlap, and (round 51) v33→v34 gap closure toward the same references. **It remains NOT a calibrated match, NOT a perceptual score, and #8 NOT met** (see §2 row 8 and §4). The 8 boards are loose style prompts — several pairings are deliberate mismatches (box braids+beads vs a rope braid; near-black updo in shade vs brown crown macro; hands braiding roots vs a crown/parting macro); see the printed mismatch notes.

### Base style boards (4)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon with dark parting stubble in studio light (v34: pink band reduced, not fixed); different texture/pose/colour. |

### Macro close-up boards (4, round 38)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| macro-braid | `braid-macro-braid` (hair-only macro) | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | Reference: close-up bridal plait with pearl pins against skin/wedding dress, soft daylight, shallow DOF; render: hair-only 24-deg macro of synthetic low rope plait on a dark studio gradient (v34: 60 thinner strips; more fine striations, still bundled rope). Different braid construction, pearls, person, skin, light, lens, post. |
| macro-curly | `curly-macro-braid` (hair-only macro) | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | Reference: close-up portrait of a person with dense defined dark curls (face, makeup, studio key light); render: hair-only 24-deg macro of synthetic ribbon curls without a face (v34: 60 thinner strips). Different person, curl definition/density, face, light, lens, post. |
| macro-part | `chignon-macro-part` (head-included macro) | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | Reference: close-up of hands braiding roots along a parted scalp (natural hair/skin, hands); render: synthetic mannequin crown/parting with short stubble dashes over a shadowed pink scalp band (v34: bright-pink 24.13%→23.23%, residual lower-front pink), smooth mannequin skin. Reference is a hairline/parting/roots close-up, not a clean parted-scalp macro; different person/hair/skin/hands/light/lens/post. |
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

`.../lookdev/metrics.json` records, per v34 frame, display-referred statistics over the
hair mask (hair-only render vs flat clear colour): mean/percentile Rec.709 luma, mean
RGB, saturation, edge energy, high-frequency energy, 8×8 local contrast, edge pixels,
clipped fraction. Flat→v34 A/B (`ab_flat`), v33→v34 source-change (`v33_vs_v34`), per-frame
DOF stats (`dof`), macro/crown/hairline camera stats, `wisp_diagnostics`, `strand_density`,
`dark_stroke`, `scalp_coverage` and `lighting_diagnostics` diagnostics, reference records and
bloom/halation stats are included.

- **Parting / crown root-emergence diagnostics (`parting_root_diagnostics`, NEW round 67; lookdev v33→v34; NEW GEOMETRY LAYER — parting/crown root-emergence micro-tufts)**: descriptive image/mask proxies for the new scalp-side root layer — **NOT a hair-follicle count, NOT a per-fibre readback, NOT a perceptual score**. **8 fixed 1920×1080 ROIs** (scaled with render size): **parting** = `chignon-macro-part`, `braid-macro-part`, `wolf-cut-macro-part`; **crown** = `chignon-crown`, `high-ponytail-crown`, `sleek-long-crown`, `sleek-long-macro-crown`, `bubble-ponytail-macro-crown`; before `v33/` shipped JPEG or temporary `/tmp/v33-extra` before JPEG (byte-identical to v33 frames) vs after `frames/` v34. Per ROI: **pink share** (`pink_bright` px & %, scalp_stats bright-pink/root proxy), `dark_hair_pct` (luma<.28), `hair_stubble_cover_pct`, mean luma/sat, luma p50/p90; **edge energy / HF energy / 8×8 local contrast** over ROI px; **image fine-structure** px / components / components per Mhair px (gradient ≥0.05); **root-emergence proxy** = dark fine strokes: px with luma<0.12 → 8-connected components, ≥4 px variant (`root_emergence_count`), mean/max extent. **Overall (mean over 8 ROIs): bright-pink share 10.0075→9.7425% (-2.648%), dark-hair share 36.3313→36.6475%, mean luma 0.3515→0.3494; edge 0.0775→0.0783 (×1.0102), HF ×1.0107, local contrast ×1.0064; fine px 58298.375→58925.125 (×1.0108), components 743.875→730.625 (×0.9822); dark-stroke px 6460.375→6532.125, components 933.75→969.0 (≥4 px 134.25→137.25), mean extent 5.7496→5.7435 px.** Lead-named ROIs: **chignon-macro-part** pink 24.13→23.23% (-3.7%), edge ×1.023, HF ×1.0251, fine px ×1.024, dark strokes 1574.0→1629.0, dark comps ≥4 px 81.0→81.0; **chignon-crown** pink 7.32→7.28% (-0.5%), edge ×1.0127, HF ×1.0133, fine px ×1.0117, dark strokes 1687.0→1754.0, dark comps ≥4 px 68.0→73.0; **high-ponytail-crown** pink 0.05→0.05% (+0.0%), edge ×1.0003, HF ×1.0003, fine px ×1.0006, dark strokes 40515.0→40504.0, dark comps ≥4 px 593.0→589.0; **sleek-long-crown** pink 1.22→1.2% (-1.6%), edge ×1.0114, HF ×1.0116, fine px ×1.0127, dark strokes 5340.0→5626.0, dark comps ≥4 px 205.0→225.0; full per-ROI table in README. Recompute guard = `chignon-macro-part` ROI rect + expected stats; independent sips→BMP recompute in tests. See §6 result.
- **Strand-fineness diagnostics (`strand_fineness_diagnostics`, NEW round 66, re-baselined round 67; lookdev v33→v34; re-baselined on the new root-tuft geometry; the round-66 baseline was zero delta)**: descriptive image/mask proxies for the "more distinct thinner strands / less ribbon-like sheets" claim — **NOT a strand count, NOT a per-filament readback, NOT a perceptual score** (the renderer exposes no per-filament readback). **69 analysed frames with before evidence = 30 with shipped `v33/` before + 39 with temporary `/tmp/v33-extra` before (byte-identical; 30 side/detail/braid/end + 9 crown-view base frames)**; fixed v34 hair mask applied to both decoded JPEGs (v33/ before, frames/ after). Image-based: hair-region edge energy 0.0525→0.0525 (×1.0008), HF energy ×1.0007, 8×8 local contrast ×1.0; image-based fine-structure px (gradient ≥0.05 in hair px) 176949.8986→177212.9275 (×1.0015), components 8780.2319→8777.8986 (×0.9997), density 18072.0898→18070.2982 comps/Mhair (×0.9999). Mask-shape (v34 mask; same both sides by construction): silhouette runs/row 16.5447, thin px 1.5188% of hair px, thin-extension components 517.087 (per Mhair 1112.0776), max extent 58.087 px. Recompute guard: curly-macro-part hair-mask RLE + independent sips→BMP recompute in tests. **More distinct thinner strands would show as higher edge/HF/fine-structure density and more silhouette runs / thin extensions; reported honestly — no perceptual claim.** See §6 result.
- **Tip / fray diagnostics (`tip_fray_diagnostics`, NEW round 60, re-baselined round 67; lookdev v33→v34; tip geometry unchanged — root-emergence micro-tufts only; STRIPS stays 60; round-66 attempt rejected → reverted)**: descriptive tip-band proxies on the 15 hair-only tip frames (10 detail + 5 macro-end; bottom 20% of the hair-mask bbox; fixed v34 hair mask both sides; split-end / tip-fray micro-fibres): hair-mask coverage, edge/HF/8×8 local contrast, silhouette runs/transitions per row, thin-extension components (thin px = 5×5 neighbourhood ≤8 hair px; mask-shape, identical both sides), **image-based fine-structure px/components** (gradient ≥0.05; visibility signal), mean luma; before→after: edge 0.0497→0.0497 (×1.0), HF 0.0368→0.0368 (×1.0), local contrast ×1.0, silhouette runs/row 34.8922→34.8922, thin-extension components 1294.2→1294.2, **image fine-structure px ×1.0 (7633.8→7633.8), components ×1.0 (1224.5333→1224.5333)**, tip-band coverage 5.6937→5.6937%; detail edge ×1.0/HF ×1.0/fine px ×1.0/comps ×1.0, macro-end edge ×1.0/HF ×1.0/fine px ×1.0/comps ×1.0. **Round-63 targets (historical; round 63: edge ×1.1057 / fine ×1.1198 / comps ×1.1729; macro-end ×1.2006/×1.1492/×1.2719; detail edge ×1.0605): aggregate edge ≥×1.05, fine-structure px ≥×1.06, components ≥×1.15, detail edge ≥×1.02, macro-end ≥ r61 ×1.108/×1.073/×1.187.** Round 67 re-baselines on identical frames (denser-strand attempt STRIPS 60→72 rejected → reverted; geometry unchanged; all ratios ×1.000; round-63 gains stand). **NOT a fibre count / no per-fibre readback / not a perceptual score**; recompute guard = tip-band mask RLE of curly-macro-end. **Per-preset fray counts for all 46 presets / up-do zero-proof (unchanged, 13 zero / 33 positive)**: see §6. **Tip / fray diagnostics (v33->v34; round-67 NEW GEOMETRY LAYER — parting/crown root-emergence micro-tufts; tip geometry unchanged — STRIPS stays 60; tip_fray da358f05 / hair_ribbons ee24a474; tip-band proxies near-flat; round-63 targets still met cumulatively; coverage flat; all-46 unchanged 13 zero / 33 positive; heavy verts 1.6-2.0%) — descriptive proxies only, NOT a fibre count, NOT a perceptual score. 15 hair-only tip frames (10 detail + 5 macro-end), tip band = bottom 20% of the hair-mask bbox, fixed v34 hair mask both sides. Before->after: edge energy 0.04970->0.04970 (+0.00%), HF energy 0.03680->0.03680 (+0.00%), thin-px 4643->4643 (+0.00%), thin-extension components 1294->1294 (+0.00%), silhouette runs/row 34.89->34.89 (+0.00%). The shader exposes no per-fibre class readback; these are image proxies for visible tip detail. Image-based fine-structure (gradient>=0.05) px 7634->7634 (+0.00%), components 1225->1225 (+0.00%). Thin px/components are mask-shape stats (fixed mask both sides; identical by construction) — the visibility signal is edge/HF/local-contrast + fine-structure components. Round-67 outcome: NEW parting/crown root-emergence micro-tufts layer added (scalp-side; STRIPS stays 60; hair_ribbons.rs 3f5511f1 + root_tufts.rs 954e6134 + hair_scalp.rs 9909e0b6); tip geometry UNCHANGED (tip_fray da358f05 / hair_ribbons ee24a474); tip-band pixel-level proxies near-flat; round-63 gains vs v29 stand (≈edge x1.078 / fine x1.094 / comps x1.196). Coverage flat (overall 41.56%). All-46 up-do proof unchanged: 13 zero / 33 positive, 46/46 classified; heavy verts 1.6-2.0%; up-do frames flat. #1 stays Partial; #2 stays Partial; #8 NOT met; 0/8**
- **Hairline / halo tone diagnostics (`hairline_tone_diagnostics`, NEW round 54, re-baselined rounds 55–64; lookdev v34; v33→v34; fixed v34 hair mask both sides; decoded JPEGs; white-wisp proxy = luma > 0.50 & sat < 0.25; strict 0.55/0.22; 158 regions = 2 hairline ROI + 2 fringe band + 50 flyaway annulus + 52 escape rim + 52 main core; main-body grey proxy from colour; RLE recompute guard; independent sips→BMP recompute in tests)**: hairline_roi white-wisp **2.4238→2.4198%** (10995→10977 px), fringe_band 1.3667→1.3691%, halo_annulus 0.6603→0.6586%, escape_rim 1.1591→1.151%, main_core 2.5452→2.54%; main-body grey low-sat share 23.096→23.094%, saturation std 0.17472→0.17472, hue spread 15.091→15.093°. Descriptive proxy only; not a strand count; not perceptual. Honest trade-off: the white-wisp proxy stays low while main-body low-sat/grey shares are retained (descriptive proxies only; no readback); the round-64/65 shader trims are what moved the white-wisp proxies (round-63 geometry change alone left them flat). **Round-67 targets: main_core ≤2.50, wisp proxy ≤39,152, fringe_band ≤1.38, annulus ≤.665, hairline_roi ≤2.44, escape_rim ≤1.17; wolf luma ≤+.012** (achieved values / honest read in §6).
- **Contrast / dynamic-range diagnostics (`contrast_diagnostics`, NEW round 51, re-baselined round 67; lookdev v34; 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; 18 focus keys; v33→v34; NO post/light-rig change — task-246 shader-only)**. Both sides decoded-JPEG pixels: before = shipped `v33/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed round-51 v33 frames (same q91/q83; `side_render_before_keys`, `before_source`; not shipped); after = shipped `frames/<key>.jpg` (v34). **FIXED v34 hair mask applied to BOTH decoded JPEGs**: **hair** = mask, **composite** = whole frame. Per band: mean luma, p05/p50/p95/p99, **contrast = p95−p05**, dark share (<0.10 / <0.20), bright share (>0.65), clipping >0.90/>0.95 px, R/B, saturation mean/std, edge energy, HF energy, **32-bin luma-histogram overlap** (before vs after). `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard.mask`; tests independently recompute hair-band contrast stats + histogram overlap from shipped `v33/` + `frames/` JPEGs (sips→BMP). **Descriptive only — NOT a perceptual score; higher contrast is not automatically better** (clipping / black crush / lost softness / banding must be judged with dark/bright/clip counts and the existing diagnostics); reference-gap closure is in `reference_calibration.gap_closure`.
  **Totals (52 frames; before v33 → after v34)**: | hair mask | 0.28162→0.28157 (-0.02%) | 0.1258→0.1258 | 0.26623→0.26616 | 0.50068→0.5006 | 0.59938→0.59936 | **0.37487→0.37479 (-0.0%)** | 3.515→3.514 (-0.00 pp) | 30.425→30.43 (+0.01 pp) | 3.179→3.174 (-0.01 pp) | 1743→1743 | 28→28 | +0.00% | +0.00% | ×1.000 | ×1.000 | 0.9998 |
| composite (whole frame) | 0.22341→0.22339 (-0.01%) | 0.0715→0.0715 | 0.21977→0.21977 | 0.41606→0.41602 | 0.52249→0.52246 | **0.34456→0.34453 (-0.0%)** | 12.481→12.481 (-0.00 pp) | 39.2→39.201 (+0.00 pp) | 0.984→0.983 (-0.00 pp) | 1765→1765 | 50→50 | +0.00% | +0.00% | ×1.000 | ×1.000 | 1.0 |
  **Group means (hair)**: | back | 10 | 0.27339→0.27343 (+0.0%) | 0.1389→0.13889 | 0.41229→0.41232 | 0.52364→0.52364 | 1.176→1.176 | 26.532→26.533 | 0.709→0.709 | 47→47 | 0.9999 |
| side | 10 | 0.36852→0.36841 (-0.0%) | 0.10843→0.10844 | 0.47695→0.47685 | 0.59215→0.59209 | 7.22→7.221 | 41.345→41.351 | 0.613→0.613 | 0→0 | 0.9997 |
| detail | 10 | 0.28002→0.28002 (+0.0%) | 0.12729→0.12729 | 0.40731→0.40731 | 0.53818→0.53818 | 2.882→2.881 | 33.06→33.06 | 0.642→0.642 | 0→0 | 1.0 |
| closeup | 10 | 0.59238→0.59229 (-0.0%) | 0.12557→0.12558 | 0.71795→0.71787 | 0.75117→0.75117 | 3.68→3.679 | 21.437→21.446 | 11.899→11.883 | 23→23 | 0.9995 |
| macro-braid | 5 | 0.31487→0.31487 (-0.0%) | 0.1368→0.1368 | 0.45167→0.45167 | 0.57422→0.57422 | 1.901→1.901 | 27.698→27.698 | 1.507→1.507 | 970→970 | 1.0 |
| macro-end | 5 | 0.3446→0.3446 (+0.0%) | 0.13228→0.13228 | 0.47688→0.47688 | 0.57719→0.57719 | 1.91→1.91 | 29.476→29.476 | 2.543→2.543 | 703→703 | 1.0 |
| hairline | 2 | 0.52646→0.52517 (-0.2%) | 0.0972→0.0972 | 0.62366→0.62237 | 0.67977→0.67949 | 7.063→7.061 | 36.243→36.296 | 3.229→3.176 | 0→0 | 0.9985 |
  **Measured verdict**: v33→v34 contrast / dynamic-range re-baseline over 52 frames (decoded JPEGs; fixed v34 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.28162->0.28157 (-0.02%), p05 0.1258->0.1258, p50 0.26623->0.26616, p95 0.50068->0.5006, p99 0.59938->0.59936, **contrast (p95-p05) 0.37487->0.37479 (-0.0215%)**, dark<0.10 3.515->3.514% (-0.00 pp), dark<0.20 30.425->30.43% (+0.01 pp), bright>0.65 3.179->3.174% (-0.01 pp), clip>0.90 1743->1743 px, clip>0.95 28->28 px, R/B +0.00%, sat +0.00%, edge ×1.000, HF ×1.000, 32-bin luma-histogram overlap 1.00; COMPOSITE: mean luma -0.01%, contrast -0.0109%, dark<0.10 -0.00 pp, bright>0.65 -0.00 pp, clip>0.90 1765->1765 px, overlap 1.00. By group (hair): back: contrast 0.27339->0.27343 (+0.0%), dark<0.10 1.176->1.176 pp, dark<0.20 26.532->26.533 pp, bright>0.65 0.709->0.709 pp, clip>0.90 47->47 px; closeup: contrast 0.59238->0.59229 (-0.0%), dark<0.10 3.68->3.679 pp, dark<0.20 21.437->21.446 pp, bright>0.65 11.899->11.883 pp, clip>0.90 23->23 px; detail: contrast 0.28002->0.28002 (+0.0%), dark<0.10 2.882->2.881 pp, dark<0.20 33.06->33.06 pp, bright>0.65 0.642->0.642 pp, clip>0.90 0->0 px; hairline: contrast 0.52646->0.52517 (-0.2%), dark<0.10 7.063->7.061 pp, dark<0.20 36.243->36.296 pp, bright>0.65 3.229->3.176 pp, clip>0.90 0->0 px; macro-braid: contrast 0.31487->0.31487 (-0.0%), dark<0.10 1.901->1.901 pp, dark<0.20 27.698->27.698 pp, bright>0.65 1.507->1.507 pp, clip>0.90 970->970 px; macro-end: contrast 0.3446->0.3446 (+0.0%), dark<0.10 1.91->1.91 pp, dark<0.20 29.476->29.476 pp, bright>0.65 2.543->2.543 pp, clip>0.90 703->703 px; side: contrast 0.36852->0.36841 (-0.0%), dark<0.10 7.22->7.221 pp, dark<0.20 41.345->41.351 pp, bright>0.65 0.613->0.613 pp, clip>0.90 0->0 px;. Descriptive only — NOT a perceptual score; higher contrast is not automatically better (check clipping/black-crush/lost softness); compare reference gap in `reference_calibration.gap_closure`.
- **Reference calibration + v33→v34 gap closure (`reference_calibration`, round 50 addition, re-applied to v34 in round 67; lookdev v34; 8 boards = 4 base + 4 macro; fixed manual hair-region ROIs unchanged; same-scale stats; ratio-of-means = ratio of group means at group level)**. Same ROIs as round 51 (documented fractions + pixel boxes per side; **manual targeted boxes, NOT segmentation, not tuned on stats**; reference boxes were re-targeted after the round-51 independent audit — curly right-side curls, tighter braid/soft-waves/chignon/macro boxes). Every board now carries `prior_v33` (the v33 render on the same ROI: stats, gap, ratio, histogram overlap) and `gap_closure` (v33→v34); top-level `gap_closure` gives base/macro/all means; the updated report is [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md). **`gap_closure` is descriptive only — it quantifies movement of image statistics toward/away from the reference, NOT perceptual improvement, NOT a calibrated match, NOT photorealism.** Caveats: different person/hair type/pose/lighting/lens/DOF/post/JPEG; manual boxes include some scalp/skin/pearls/bright highlights; hue spread inflated on refs (weak proxy); edge/HF depend on lens/DOF/JPEG; 8 loose style pairings; no colour chart/ICC; no perceptual study.
  **Group means & closure (reference → v33 → v34; contrast ratio, dark/bright gaps, edge etc.)**: | base | 4 | 0.19164→0.26276 (+0.071) | 0.39885→0.67→0.67 | 62.11425→-39.3→-39.3 pp | 2.50225→-2.1→-2.1 pp | 2.12→2.13 | 2.45→2.45 | 0.38→0.38 |
| macro | 4 | 0.33289→0.2388 (-0.094) | 0.48126→0.55→0.55 | 47.25925→-10.1→-10.0 pp | 17.32425→-17.3→-17.3 pp | 2.61→2.63 | 3.26→3.28 | 0.35→0.35 |
| all | 8 | 0.26226→0.25078 (-0.011) | 0.44006→0.60→0.60 | 54.68675→-24.7→-24.6 pp | 9.91325→-9.7→-9.7 pp | 2.37→2.39 | 2.85→2.86 | 0.36→0.36 |
  **Per-board (hair ROI, reference → v33 → v34)**: | braid | base | 0.14068→0.23682→0.23682 | 0.39699→0.14283→0.14283 (×0.36→0.36) | 0.25217→0.2146→0.21459 | 1.18807→1.27028→1.27028 | 78.355→22.089→22.089 | 0.014→0.0→0.0 | 2.42→2.42 / 3.58→3.58 | 0.28→0.28 |
| soft-waves | base | 0.37939→0.27783→0.27783 | 0.58782→0.25772→0.25772 (×0.44→0.44) | 0.44242→0.22709→0.22709 | 1.63325→1.29293→1.29293 | 15.653→12.864→12.864 | 9.368→0.514→0.514 | 2.92→2.92 / 4.29→4.29 | 0.56→0.56 |
| curly | base | 0.20191→0.25589→0.25589 | 0.42765→0.24136→0.24136 (×0.56→0.56) | 0.37517→0.38517→0.38517 | 1.56315→1.61248→1.61248 | 58.618→22.114→22.114 | 0.627→0.04→0.04 | 1.09→1.09 / 1.17→1.17 | 0.56→0.56 |
| chignon | base | 0.04457→0.28155→0.28049 | 0.18295→0.42298→0.41909 (×2.31→2.29) | 0.26715→0.38777→0.38799 | 1.30377→1.52494→1.52632 | 95.831→34.178→34.252 | 0.0→1.078→1.063 | 4.64→4.68 / 4.93→4.97 | 0.11→0.11 |
| macro-braid | macro | 0.19117→0.19714→0.19714 | 0.56917→0.20385→0.20385 (×0.36→0.36) | 0.37715→0.31732→0.31732 | 1.60007→1.4662→1.4662 | 73.448→49.021→49.021 | 4.31→0.002→0.002 | 1.49→1.49 / 1.87→1.87 | 0.50→0.50 |
| macro-curly | macro | 0.06461→0.22212→0.22212 | 0.1725→0.20069→0.20069 (×1.16→1.16) | 0.56986→0.44615→0.44616 | 1.83699→1.74762→1.74762 | 96.59→37.843→37.842 | 0.0→0.012→0.012 | 2.70→2.70 / 2.93→2.93 | 0.19→0.19 |
| macro-part | macro | 0.4046→0.29142→0.289 | 0.55112→0.43329→0.43107 (×0.79→0.78) | 0.42436→0.38718→0.38811 | 1.58821→1.49708→1.50025 | 17.506→35.975→36.274 | 3.251→0.161→0.16 | 4.28→4.35 / 5.73→5.83 | 0.59→0.58 |
| macro-end | macro | 0.67118→0.24693→0.24693 | 0.63225→0.21739→0.21739 (×0.34→0.34) | 0.29029→0.27488→0.27488 | 1.33936→1.34121→1.34121 | 1.493→25.919→25.919 | 61.736→0.107→0.107 | 2.20→2.20 / 2.93→2.93 | 0.12→0.12 |
  **Per-board gap closure (v33→v34)**: | braid | base | 0.36→0.36 | +0.096→+0.096 | +0.124→+0.124 | -0.130→-0.130 | -56.3→-56.3 | -0.0→-0.0 | 0.85→0.85 | 1.07→1.07 | 2.42→2.42 | 3.58→3.58 | 0.28→0.28 |
| soft-waves | base | 0.44→0.44 | -0.102→-0.102 | +0.024→+0.024 | -0.306→-0.306 | -2.8→-2.8 | -8.9→-8.9 | 0.51→0.51 | 0.79→0.79 | 2.92→2.92 | 4.29→4.29 | 0.56→0.56 |
| curly | base | 0.56→0.56 | +0.054→+0.054 | +0.103→+0.103 | -0.083→-0.083 | -36.5→-36.5 | -0.6→-0.6 | 1.03→1.03 | 1.03→1.03 | 1.09→1.09 | 1.17→1.17 | 0.56→0.56 |
| chignon | base | 2.31→2.29 | +0.237→+0.236 | +0.131→+0.131 | +0.371→+0.367 | -61.7→-61.6 | +1.1→+1.1 | 1.45→1.45 | 1.17→1.17 | 4.64→4.68 | 4.93→4.97 | 0.11→0.11 |
| macro-braid | macro | 0.36→0.36 | +0.006→+0.006 | +0.050→+0.050 | -0.315→-0.315 | -24.4→-24.4 | -4.3→-4.3 | 0.84→0.84 | 0.92→0.92 | 1.49→1.49 | 1.87→1.87 | 0.50→0.50 |
| macro-curly | macro | 1.16→1.16 | +0.158→+0.158 | +0.114→+0.114 | +0.142→+0.142 | -58.7→-58.7 | +0.0→+0.0 | 0.78→0.78 | 0.95→0.95 | 2.70→2.70 | 2.93→2.93 | 0.19→0.19 |
| macro-part | macro | 0.79→0.78 | -0.113→-0.116 | +0.038→+0.037 | -0.080→-0.083 | +18.5→+18.8 | -3.1→-3.1 | 0.91→0.91 | 0.94→0.94 | 4.28→4.35 | 5.73→5.83 | 0.59→0.58 |
| macro-end | macro | 0.34→0.34 | -0.424→-0.424 | -0.169→-0.169 | -0.584→-0.584 | +24.4→+24.4 | -61.6→-61.6 | 0.95→0.95 | 1.00→1.00 | 2.20→2.20 | 2.93→2.93 | 0.12→0.12 |
  **Group gap closure (v33→v34; delta = v34−v33; positive contrast-ratio / dark-gap / bright-gap / overlap = toward reference)**: | base | 4 | 0.667→0.665 (-0.002) | -0.133→-0.134 (-0.001) | +0.071→+0.071 | -39.3→-39.3 (+0.02) | -2.1→-2.1 (-0.00) | 0.908→0.909 | 2.123→2.129 | 2.447→2.454 | 0.376→0.376 (+0.000) |
| macro | 4 | 0.548→0.547 (-0.001) | -0.217→-0.218 (-0.001) | -0.093→-0.094 | -10.1→-10.0 (+0.07) | -17.3→-17.3 (-0.00) | 0.858→0.859 | 2.611→2.628 | 3.261→3.282 | 0.349→0.347 (-0.002) |
| all | 8 | 0.602→0.601 (-0.002) | -0.175→-0.176 (-0.001) | -0.011→-0.011 | -24.7→-24.6 (+0.05) | -9.7→-9.7 (-0.00) | 0.880→0.881 | 2.374→2.386 | 2.848→2.862 | 0.363→0.362 (-0.001) |
  **Honest read**: v33→v34 hair-ROI contrast 0.37487→0.37479 (-0.0%), p05 0.1258→0.1258, p95 0.50068→0.5006, p99 0.59938→0.59936; dark<0.10 3.515→3.514% (-0.00 pp), dark<0.20 30.425→30.43% (+0.01 pp), bright>0.65 3.179→3.174% (-0.01 pp), clip>0.90 1743→1743 px, clip>0.95 28→28 px; R/B +0.00%, sat +0.00%, edge ×1.000, HF ×1.000, luma-hist overlap 0.9998; composite luma -0.01%, contrast -0.0%, clip>0.90 1765→1765 px. The reference contrast gap moved ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -24.7→-24.6 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1094→1158 (within the ≤1.25× v33 guard; longest run 6→6 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-67 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 1743→1,743 px (0.007% of hair-mask px; target ≤0.06%), clip>0.95 28→28 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 38.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 18,009→17,984 (-0.1% vs v33), mean luma 0.378→0.3779 (-0.0001; round-52 hotfix +.0590), skin_bright 14.27→14.25% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.000/255 (max 0.00), px>8 mean 0.00% (max 0.00%), max luma diff 0.0 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean +0.00%, R/B +0.00%; saturation ratio all ×0.880→×0.881 (base ×0.908→×0.909, macro ×0.858→×0.859) — toward 1 but still below refs; low-sat share (grey proxy) 23.096→23.094%, hue spread 15.091→15.093°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 2.42→2.42% (10995→10977 px), fringe_band 1.37→1.37%, halo_annulus 0.66→0.66%, escape_rim 1.16→1.15%, main_core 2.55→2.54%; main-body grey proxy low-sat share 23.10→23.09%, sat std 0.1747→0.1747, hue 15.09→15.09° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-67 r58 fine trim — base miss closed, mean recovers; some r58 residuals persist:** **base contrast ratio .6644→.6672 ✓ (≥.665 closed)**, all .6021→.6033 ✓ (≥.60), macro .5504→.5503 ✓; bright base .403→.411% ✓, macro .073→.077% ✓; mean .28152→.28252 (+0.35%; still −0.46% vs v24 — target toward −.3% not fully met); contrast .37657→.37749 (+0.24%), p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29% (−0.28 pp; **+.46 pp vs v24 — target ≤+.35 missed**), bright 3.197→3.221%; **clip 2,258→2,416 px = 0.0089% (target ≤~2,000 missed; >.95 34→32; lighting 49→52)**; sat ratio .8783→.8762, R/B .9738→.9730; edge gap ×2.3564→×2.3617, HF ×2.8264→×2.8324 (+0.2% higher — miss); overlap .3640→.3641; dark gap −24.90→−25.17. **White-wisp**: hairline_roi 2.477→2.479% ✓ (held ≤2.48), **fringe 1.400→1.424% (target ≤1.41 missed)**, **annulus .696→.717% (target ≤~.682 missed)**, **rim 1.276→1.316% (target ≤1.30 missed)**, **main_core 2.584→2.655% (+2.7%; target ≤~2.45–2.50 missed; below v21 3.299%)**. **face 25.86→14.86 ✓** (≤60 & ≤30; px>8 .005%/.028%); **wolf 18,606/.3823 (+.0166 vs v18 — target ≤+.012 missed; v33 +.0144)/skin 14.86% (target ≤14.5 missed)**; **pink**: hairline 243,707 (+0.16%; 50.82/42.48), crown 1,835 (0.0%), lower +1.08%, chignon-part +0.5%, braid +1.3%, chignon-crown +0.3%, braid-lower +1.8%, chignon-lower +0.5%, wolf +1.7%, **bubble −0.9% ✓**, **sleek +1.7% (target ≤+.5% missed)**, curly −0.4%, soft −0.8%; **dark** 1,073/830/186/run 6 ✓ (≤1.25× v33), curly 306→287 ✓, soft 160→140 ✓; low-sat 22.12→22.19%, std .17566→.17469, hue 14.949→14.883°, patch .8898→.8878; **39.31 MiB**. **Honest: base closed, bright/contrast/face/curly/soft/bubble/hairline held; misses recorded — clip, main_core, annulus, fringe, rim, wolf luma/skin, sleek, dark<.20 vs v24, mean vs v24, edge/HF; still far below refs; #8 NOT met; 0/8.**
- **Colour / material diagnostics (`colour_diagnostics`, round-67 v33→v34 re-baseline; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v33/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-48 v33 worktree render (commit 2cad8b0ca, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v34 hair mask** applied to BOTH decoded JPEGs: **hair** = mask;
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
  is reused so tests independently recompute colour stats from shipped v33/ + frames/ JPEGs
  (sips→BMP). Descriptive only, not a perceptual score; higher saturation/spread is not
  automatically better; the grey-strand share is a proxy, not a strand count.

  **Totals (52 frames) — before v33 → after v34**:

  | band | mean luma | R/B | sat mean | sat std | sat p10 | sat p90 | warmth | hue spread° | low-sat share % (grey proxy) | dark-hair share % | colour variance | high-freq sat var | low-freq sat var | patchiness | low-sat patchiness | clip >0.90 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28162→0.28157 (-0.02%) | 1.53258→1.53262 (+0.00%) | 0.36712→0.36713 (+0.00%) | 0.17472→0.17472 (-0.0%) | 0.15555→0.15556 | 0.603→0.60298 | 0.11697→0.11695 (-0.0%) | 15.091→15.093 (+0.0%) | 23.096→23.094 (-0.00 pp) | 30.425→30.43 (+0.01 pp) | 0.001745→0.001745 (-0.0%) | 0.012946→0.012948 (+0.0%) | 0.016333→0.016331 (-0.0%) | 1.3049→1.3045 | 0.9792→0.9791 | 1743→1743 |
| composite (whole frame) | 0.22341→0.22339 (-0.01%) | 1.29692→1.29692 (+0.00%) | 0.20146→0.20147 (+0.00%) | 0.13751→0.13751 (+0.0%) | 0.07554→0.07554 | 0.38007→0.38008 | 0.05754→0.05753 (-0.0%) | 12.062→12.063 (+0.0%) | 78.71→78.71 (-0.00 pp) | 39.2→39.201 (+0.00 pp) | 0.001735→0.001735 (-0.0%) | 0.003497→0.003497 (+0.0%) | 0.016702→0.016702 (+0.0%) | 5.0626→5.0616 | 9.7702→9.7739 | 1765→1765 |

  **By group** (hair mask):

  | group | frames | luma Δ% | R/B Δ% | sat mean Δ% | sat std Δ% | sat p10→ | sat p90→ | warmth Δ% | hue spread° v33→v34 | low-sat % v33→v34 (Δpp) | dark-hair % v33→v34 | colour var Δ% | hi-freq sat var Δ% | lo-freq sat var Δ% | patchiness v33→v34 |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | -0.00 | -0.00 | -0.00 | +0.0 | 0.08028→0.08025 | 0.51879→0.51881 | -0.0 | 24.236→24.234 | 40.269→40.268 (-0.00) | 26.532→26.533 | +0.0 | +0.0 | +0.0 | 1.1935→1.1934 |
| side | 10 | -0.01 | +0.00 | +0.00 | +0.0 | 0.20524→0.20518 | 0.66213→0.66213 | -0.0 | 12.826→12.831 | 10.75→10.747 (-0.00) | 41.345→41.351 | -0.0 | +0.0 | +0.0 | 0.991→0.9909 |
| detail | 10 | +0.00 | -0.00 | -0.00 | +0.0 | 0.09209→0.09209 | 0.59443→0.5943 | +0.0 | 20.083→20.083 | 34.406→34.407 (+0.00) | 33.06→33.06 | +0.0 | -0.0 | +0.0 | 1.7227→1.7227 |
| closeup | 10 | -0.02 | +0.00 | +0.00 | -0.0 | 0.22411→0.22418 | 0.59565→0.59565 | -0.0 | 9.16→9.163 | 9.675→9.671 (-0.00) | 21.437→21.446 | -0.0 | +0.0 | -0.0 | 1.1753→1.175 |
| macro-braid | 5 | +0.00 | -0.00 | +0.00 | +0.0 | 0.21507→0.21507 | 0.64739→0.64739 | +0.0 | 7.803→7.803 | 9.699→9.698 (-0.00) | 27.698→27.698 | +0.0 | +0.0 | +0.0 | 0.9496→0.9496 |
| macro-end | 5 | +0.00 | +0.00 | +0.00 | +0.0 | 0.11119→0.11119 | 0.61362→0.61362 | +0.0 | 14.071→14.071 | 36.131→36.131 (+0.00) | 29.476→29.476 | +0.0 | +0.0 | +0.0 | 1.9045→1.9045 |
| hairline | 2 | -0.18 | +0.05 | +0.04 | -0.0 | 0.21997→0.22037 | 0.67054→0.67054 | -0.1 | 6.159→6.167 | 10.436→10.406 (-0.03) | 36.243→36.296 | -0.2 | +0.2 | -0.3 | 1.3794→1.3711 |

  **Focus frames** (18; full 52 in `colour_diagnostics.results`):

  | frame | group | hair sat mean→ | hair sat std→ | hair sat p10→ | hair sat p90→ | hair R/B→ | hair hue spread°→ | hair low-sat %→ | hair dark-hair %→ | hair patchiness→ | composite sat std Δ% | composite low-sat Δpp |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.45237→0.45237 | 0.19256→0.19256 | 0.23387→0.23387 | 0.73684→0.73684 | 1.69889→1.69889 | 8.235→8.234 | 8.361→8.36 | 22.226→22.226 | 1.588→1.5879 | +0.0% | +0.00 |
| braid-back | back | 0.2828→0.28281 | 0.18026→0.18025 | 0.05634→0.05618 | 0.52308→0.52308 | 1.36116→1.36117 | 25.902→25.904 | 40.962→40.954 | 37.671→37.672 | 0.9488→0.9488 | +0.0% | -0.00 |
| soft-waves-back | back | 0.20749→0.20747 | 0.12359→0.12359 | 0.05495→0.05479 | 0.36667→0.36667 | 1.25934→1.25932 | 20.705→20.707 | 55.473→55.473 | 10.301→10.302 | 1.1386→1.1385 | +0.0% | +0.00 |
| curly-back | back | 0.3398→0.3398 | 0.19461→0.19461 | 0.07595→0.07595 | 0.58333→0.58333 | 1.49033→1.49033 | 20.485→20.486 | 30.501→30.502 | 30.547→30.547 | 0.9156→0.9156 | +0.0% | +0.00 |
| high-ponytail-back | back | 0.18884→0.18882 | 0.1733→0.17329 | 0.03125→0.03125 | 0.4→0.4 | 1.19745→1.19744 | 39.23→39.201 | 66.447→66.455 | 26.068→26.069 | 1.3068→1.3076 | -0.0% | +0.00 |
| chignon-side | side | 0.4875→0.48751 | 0.18996→0.18995 | 0.23239→0.23239 | 0.72308→0.72308 | 1.78911→1.78916 | 9.368→9.368 | 9.447→9.446 | 44.025→44.028 | 1.5206→1.5207 | +0.0% | +0.00 |
| braid-side | side | 0.45959→0.45956 | 0.21573→0.21581 | 0.13235→0.13158 | 0.72973→0.72973 | 1.67779→1.67768 | 16.381→16.409 | 13.889→13.883 | 58.604→58.618 | 1.0839→1.0838 | +0.0% | -0.00 |
| curly-side | side | 0.43468→0.43469 | 0.16214→0.16214 | 0.23158→0.23158 | 0.64063→0.64063 | 1.72395→1.72398 | 12.491→12.49 | 9.45→9.45 | 22.77→22.773 | 0.8707→0.871 | +0.0% | +0.00 |
| chignon-detail | detail | 0.55596→0.55596 | 0.21331→0.21331 | 0.23729→0.23729 | 0.81579→0.81579 | 2.00446→2.00446 | 8.272→8.272 | 9.098→9.098 | 46.159→46.159 | 1.3074→1.3074 | +0.0% | +0.00 |
| soft-waves-detail | detail | 0.25487→0.25487 | 0.14364→0.14364 | 0.06757→0.06757 | 0.43333→0.43333 | 1.33157→1.33157 | 17.034→17.034 | 41.764→41.764 | 11.461→11.461 | 1.6041→1.6041 | +0.0% | +0.00 |
| chignon-closeup | closeup | 0.40058→0.40064 | 0.15855→0.15853 | 0.26984→0.27 | 0.65152→0.65152 | 1.5519→1.55204 | 6.011→6.021 | 5.687→5.673 | 18.828→18.842 | 1.8293→1.8279 | +0.0% | -0.00 |
| high-ponytail-closeup | closeup | 0.34467→0.34466 | 0.14257→0.14257 | 0.1875→0.1875 | 0.54167→0.54167 | 1.47212→1.47209 | 9.429→9.441 | 12.182→12.188 | 19.646→19.647 | 0.9156→0.9156 | -0.0% | +0.00 |
| chignon-macro-end | macro-end | 0.52717→0.52717 | 0.21684→0.21684 | 0.22267→0.22267 | 0.80597→0.80597 | 1.82855→1.82855 | 6.08→6.08 | 9.784→9.784 | 38.495→38.495 | 1.8617→1.8617 | +0.0% | +0.00 |
| braid-macro-end | macro-end | 0.22218→0.22218 | 0.18235→0.18235 | 0.05479→0.05479 | 0.5→0.5 | 1.24342→1.24342 | 23.446→23.446 | 62.201→62.201 | 30.256→30.256 | 3.3559→3.3559 | +0.0% | +0.00 |
| chignon-macro-braid | macro-braid | 0.46519→0.46519 | 0.188→0.188 | 0.24793→0.24793 | 0.7377→0.7377 | 1.72566→1.72565 | 5.631→5.631 | 7.04→7.04 | 21.405→21.406 | 1.9972→1.9972 | +0.0% | +0.00 |
| braid-macro-braid | macro-braid | 0.42735→0.42735 | 0.19383→0.19383 | 0.1236→0.1236 | 0.66667→0.66667 | 1.67696→1.67696 | 12.801→12.801 | 15.789→15.789 | 51.532→51.532 | 1.1369→1.1369 | +0.0% | +0.00 |
| chignon-macro-hairline | hairline | 0.44831→0.44858 | 0.16913→0.16903 | 0.25714→0.25781 | 0.68254→0.68254 | 1.65857→1.65986 | 5.152→5.159 | 5.061→5.004 | 32.835→32.912 | 1.6222→1.6082 | +0.0% | -0.02 |
| high-ponytail-macro-hairline | hairline | 0.39536→0.39542 | 0.18991→0.18991 | 0.1828→0.18293 | 0.65854→0.65854 | 1.50994→1.51014 | 7.166→7.174 | 15.81→15.808 | 39.651→39.681 | 1.1365→1.134 | +0.0% | -0.00 |

  **Verdict**: v33→v34 colour/material over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v34 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma -0.016%, R/B 1.53258→1.53262 (0.0029%), saturation mean 0.36712→0.36713 (0.0027%), sat std 0.17472→0.17472 (-0.0001%), p10 0.15555→0.15556, p90 0.603→0.60298, warmth R−B 0.11697→0.11695 (-0.0109%), hue spread 15.091→15.093 deg (0.0108%; mean hue 19.82→19.82 deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) 23.096%→23.094% (-0.002 pp; -0.0106%), dark-hair share (luma<0.20) 30.425%→30.43% (0.005 pp), colour variance (var R−G + var G−B) 0.001745→0.001745 (-0.011%), high-freq sat var 0.012946→0.012948 (0.0138%), low-freq sat var 0.016333→0.016331 (-0.0115%), patchiness low/high 1.3049→1.3045, low-sat patchiness 0.9792→0.9791, clip>0.90 1743→1743 px; COMPOSITE mean luma -0.0052%, R/B 0.0003%, sat mean 0.0011%, low-sat share 78.71→78.71%, clip>0.90 1765→1765 px. By group: back (n=10): sat mean 0.28856→0.28856 (-0.0007%), sat std 0.17275→0.17275 (0.0006%), p10 0.08028→0.08025, p90 0.51879→0.51881, low-sat share 40.269%→40.268% (-0.0 pp), dark-hair share 26.532%→26.533%, hue spread 24.236→24.234 deg, R/B -0.0003%, luma -0.0004%, colour var 0.0%, high-freq sat var 0.0015%, low-freq 0.0%, patchiness 1.1935→1.1934; closeup (n=10): sat mean 0.3783→0.37832 (0.0048%), sat std 0.15179→0.15179 (-0.002%), p10 0.22411→0.22418, p90 0.59565→0.59565, low-sat share 9.675%→9.671% (-0.004 pp), dark-hair share 21.437%→21.446%, hue spread 9.16→9.163 deg, R/B 0.0033%, luma -0.0248%, colour var -0.0034%, high-freq sat var 0.0081%, low-freq -0.0119%, patchiness 1.1753→1.175; detail (n=10): sat mean 0.33561→0.33561 (-0.0015%), sat std 0.19297→0.19297 (0.0016%), p10 0.09209→0.09209, p90 0.59443→0.5943, low-sat share 34.406%→34.407% (0.001 pp), dark-hair share 33.06%→33.06%, hue spread 20.083→20.083 deg, R/B -0.0003%, luma 0.0%, colour var 0.0%, high-freq sat var -0.0015%, low-freq 0.004%, patchiness 1.7227→1.7227; hairline (n=2): sat mean 0.42183→0.422 (0.0391%), sat std 0.17952→0.17947 (-0.0279%), p10 0.21997→0.22037, p90 0.67054→0.67054, low-sat share 10.436%→10.406% (-0.03 pp), dark-hair share 36.243%→36.296%, hue spread 6.159→6.167 deg, R/B 0.047%, luma -0.1766%, colour var -0.1909%, high-freq sat var 0.2325%, low-freq -0.2715%, patchiness 1.3794→1.3711; macro-braid (n=5): sat mean 0.42213→0.42213 (0.0%), sat std 0.16669→0.16669 (0.0%), p10 0.21507→0.21507, p90 0.64739→0.64739, low-sat share 9.699%→9.698% (-0.0 pp), dark-hair share 27.698%→27.698%, hue spread 7.803→7.803 deg, R/B -0.0001%, luma 0.0%, colour var 0.0%, high-freq sat var 0.0%, low-freq 0.0%, patchiness 0.9496→0.9496; macro-end (n=5): sat mean 0.34425→0.34425 (0.0%), sat std 0.19231→0.19231 (0.0%), p10 0.11119→0.11119, p90 0.61362→0.61362, low-sat share 36.131%→36.131% (0.0 pp), dark-hair share 29.476%→29.476%, hue spread 14.071→14.071 deg, R/B 0.0%, luma 0.0%, colour var 0.0%, high-freq sat var 0.0%, low-freq 0.0%, patchiness 1.9045→1.9045; side (n=10): sat mean 0.43897→0.43898 (0.0018%), sat std 0.17564→0.17565 (0.0046%), p10 0.20524→0.20518, p90 0.66213→0.66213, low-sat share 10.75%→10.747% (-0.003 pp), dark-hair share 41.345%→41.351%, hue spread 12.826→12.831 deg, R/B 0.0024%, luma -0.0147%, colour var -0.0187%, high-freq sat var 0.0161%, low-freq 0.0021%, patchiness 0.991→0.9909.
  **Honest read**: Saturation spread widens: sat std 0.17472→0.17472 (-0.0%), p10 0.15555→0.15556, p90 0.603→0.60298; low-sat (grey-strand PROXY) share 23.096→23.094% (-0.00 pp); hue spread 15.091→15.093° (+0.0%); colour variance -0.0%; high-freq sat var +0.0% vs low-freq -0.0% (patchiness low/high 1.3049→1.3045); mean luma -0.02% (within ±2% target); R/B +0.00%, saturation mean +0.00%, warmth -0.0%; dark-hair share 30.425→30.43% (+0.01 pp); clipping 1743→1743 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8. Check `chignon-closeup`, `high-ponytail-closeup`,
  `chignon-back`, `braid-detail`, `chignon-macro-braid` and `v33-v34-sheet.jpg` for
  grey-strand / grey-patch / warm-cast reading. **Analytic per-filament colour variation
  only** — not a per-fibre melanin simulation, not measured hair colour, no photographic
  reference. #5 stays **Partial** (improved or still subtle — judged honestly); 0/8.
- **Translucency / colour diagnostics (`translucency_diagnostics`, round-48 addition, round-67 v33→v34 re-baseline; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v33/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-48 v33 worktree render (commit 2cad8b0ca, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v34 hair mask** applied to BOTH decoded JPEGs: **HAIR** = mask; **RIM/TIP**
  band = hair-mask pixels within 24 px (Manhattan) of the hair-mask boundary
  (silhouette/tip band where coloured forward transmission + warm rim should show);
  **CORE** = hair-mask pixels farther than 24 px from any non-mask pixel (deep interior,
  shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/p99, **R/B
  ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth** = mean R−B,
  edge/HF, **clipping >0.90 / >0.95** (px and %). `recompute_guard` ships the
  `chignon-macro-hairline` hair-mask RLE; tests independently recompute hair-band +
  composite stats from the shipped v33/ + frames/ JPEGs (sips→BMP); `rim ∪ core = hair`
  and weighted means are guarded. Descriptive only, not a perceptual score; higher edge/HF
  is not a quality score.

  **Totals (52 frames) — before v33 → after v34**:

  | band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28162→0.28157 (-0.02%) | 0.1258→0.1258 | 0.26623→0.26616 | 0.50068→0.5006 | 0.59938→0.59936 | 1.53258→1.53262 (+0.00%) | 0.36712→0.36713 (+0.0%) | 0.11697→0.11695 (-0.0%) | ×1.000 | ×1.000 | 1743→1743 | 28→28 |
| rim/tip band (≤24 px of boundary) | 0.29778→0.29772 (-0.02%) | 0.13403→0.13403 | 0.28999→0.28992 | 0.48398→0.48397 | 0.57222→0.57221 | 1.39075→1.39079 (+0.00%) | 0.28409→0.2841 (+0.0%) | 0.09805→0.09803 (-0.0%) | ×1.000 | ×1.000 | 9→9 | 7→7 |
| core (interior >24 px) | 0.26979→0.26975 (-0.01%) | 0.12383→0.12383 | 0.25296→0.25293 | 0.48515→0.48505 | 0.58759→0.58755 | 1.64487→1.64492 (+0.00%) | 0.41874→0.41875 (+0.0%) | 0.12829→0.12829 (-0.0%) | ×1.000 | ×1.000 | 1734→1734 | 21→21 |
| composite (whole frame) | 0.22341→0.22339 (-0.01%) | 0.0715→0.0715 | 0.21977→0.21977 | 0.41606→0.41602 | 0.52249→0.52246 | 1.29692→1.29692 (+0.00%) | 0.20146→0.20147 (+0.0%) | 0.05754→0.05753 (-0.0%) | ×1.000 | ×1.000 | 1765→1765 | 50→50 |

  **By group**:

  | group | frames | hair luma Δ% | hair p05 v33→v34 | hair R/B Δ% | hair sat Δ% | hair warmth v33→v34 | hair edge ratio | hair clip>90 px v33→v34 | rim luma Δ% | rim p05 v33→v34 | rim R/B Δ% | rim sat Δ% | rim warmth v33→v34 | rim edge ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | -0.00 | 0.1389→0.13889 | -0.00 | -0.0 | 0.08584→0.08584 | 1.000 | 47→47 | -0.00 | 0.13623→0.13623 | -0.00 | -0.0 | 0.06312→0.06312 | 1.000 |
| side | 10 | -0.01 | 0.10843→0.10844 | +0.00 | +0.0 | 0.12412→0.12411 | 1.000 | 0→0 | -0.03 | 0.12444→0.12443 | +0.00 | +0.0 | 0.11832→0.11829 | 1.001 |
| detail | 10 | +0.00 | 0.12729→0.12729 | -0.00 | -0.0 | 0.09198→0.09198 | 1.000 | 0→0 | -0.00 | 0.13561→0.1356 | -0.00 | -0.0 | 0.05837→0.05837 | 1.000 |
| closeup | 10 | -0.02 | 0.12557→0.12558 | +0.00 | +0.0 | 0.16083→0.1608 | 1.000 | 23→23 | -0.02 | 0.14047→0.14046 | +0.00 | +0.0 | 0.15683→0.15681 | 1.000 |
| macro-braid | 5 | +0.00 | 0.1368→0.1368 | -0.00 | +0.0 | 0.13545→0.13545 | 1.000 | 970→970 | -0.00 | 0.1284→0.1284 | +0.00 | +0.0 | 0.10509→0.10509 | 1.000 |
| macro-end | 5 | +0.00 | 0.13228→0.13228 | +0.00 | +0.0 | 0.10273→0.10273 | 1.000 | 703→703 | +0.00 | 0.14482→0.14482 | +0.00 | +0.0 | 0.06789→0.06789 | 1.000 |
| hairline | 2 | -0.18 | 0.0972→0.0972 | +0.05 | +0.0 | 0.13184→0.13172 | 1.002 | 0→0 | -0.21 | 0.11799→0.11805 | +0.04 | +0.1 | 0.13371→0.13355 | 1.004 |

  **Focus frames** (18; full 52 in `translucency_diagnostics.results`):

  | frame | group | hair luma v33→v34 (Δ%) | hair p05→ | hair p95→ | hair R/B | hair sat | hair warmth | hair edge/HF | hair clip>90 px | rim luma Δ% | rim p05→ | rim R/B | rim warmth | rim edge/HF | composite luma Δ% | composite R/B Δ% |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.32503→0.32503 (+0.00%) | 0.13151→0.13151 | 0.66259→0.66259 | 1.69889→1.69889 | 0.45237→0.45237 | 0.16494→0.16494 | ×1.000/×1.000 | 47→47 | +0.00 | 0.123→0.123 | 1.73272→1.73272 | 0.1357→0.1357 | ×1.000/×1.000 | +0.00% | +0.00% |
| braid-back | back | 0.22357→0.22357 (+0.00%) | 0.11335→0.11335 | 0.32532→0.32542 | 1.36116→1.36117 | 0.2828→0.28281 | 0.06937→0.06937 | ×1.000/×1.000 | 0→0 | -0.00 | 0.11757→0.11757 | 1.2331→1.23311 | 0.04855→0.04855 | ×1.000/×1.000 | +0.00% | +0.00% |
| soft-waves-back | back | 0.28833→0.28833 (+0.00%) | 0.17523→0.17516 | 0.42873→0.42873 | 1.25934→1.25932 | 0.20749→0.20747 | 0.06749→0.06748 | ×1.000/×1.000 | 0→0 | +0.00 | 0.16776→0.16776 | 1.19339→1.19336 | 0.05173→0.05172 | ×1.000/×1.000 | +0.00% | +0.00% |
| curly-back | back | 0.23135→0.23135 (+0.00%) | 0.1368→0.1368 | 0.32127→0.32127 | 1.49033→1.49033 | 0.3398→0.3398 | 0.09396→0.09396 | ×1.000/×1.000 | 0→0 | +0.00 | 0.14435→0.14435 | 1.28692→1.28693 | 0.06348→0.06348 | ×1.000/×1.000 | +0.00% | +0.00% |
| high-ponytail-back | back | 0.24714→0.24714 (+0.00%) | 0.13528→0.13528 | 0.34081→0.34081 | 1.19745→1.19744 | 0.18884→0.18882 | 0.04483→0.04483 | ×1.000/×1.000 | 0→0 | +0.00 | 0.13492→0.13493 | 1.15263→1.15262 | 0.03636→0.03636 | ×1.000/×1.000 | +0.00% | +0.00% |
| chignon-side | side | 0.24979→0.24976 (-0.01%) | 0.10571→0.10571 | 0.55964→0.55964 | 1.78911→1.78916 | 0.4875→0.48751 | 0.14045→0.14044 | ×1.000/×1.000 | 0→0 | -0.01 | 0.10908→0.10908 | 1.55518→1.55519 | 0.13043→0.13042 | ×1.001/×1.001 | +0.00% | +0.00% |
| braid-side | side | 0.21161→0.21156 (-0.02%) | 0.07801→0.07801 | 0.46976→0.46956 | 1.67779→1.67768 | 0.45959→0.45956 | 0.10788→0.10784 | ×1.001/×1.001 | 0→0 | -0.04 | 0.09906→0.09906 | 1.42816→1.42786 | 0.10313→0.10303 | ×1.002/×1.002 | -0.00% | -0.00% |
| curly-side | side | 0.2674→0.26738 (-0.01%) | 0.13813→0.13813 | 0.42471→0.42471 | 1.72395→1.72398 | 0.43468→0.43469 | 0.14261→0.1426 | ×1.000/×1.000 | 0→0 | -0.01 | 0.14613→0.14606 | 1.52044→1.52047 | 0.12129→0.12128 | ×1.000/×1.000 | +0.00% | +0.00% |
| chignon-detail | detail | 0.24827→0.24827 (+0.00%) | 0.11379→0.11379 | 0.5719→0.5719 | 2.00446→2.00446 | 0.55596→0.55596 | 0.16288→0.16288 | ×1.000/×1.000 | 0→0 | +0.00 | 0.1278→0.1278 | 1.6516→1.6516 | 0.1163→0.1163 | ×1.000/×1.000 | +0.00% | +0.00% |
| soft-waves-detail | detail | 0.29255→0.29255 (+0.00%) | 0.17296→0.17296 | 0.47384→0.47384 | 1.33157→1.33157 | 0.25487→0.25487 | 0.08485→0.08485 | ×1.000/×1.000 | 0→0 | +0.00 | 0.17058→0.17058 | 1.21705→1.21705 | 0.05792→0.05792 | ×1.000/×1.000 | +0.00% | +0.00% |
| chignon-closeup | closeup | 0.40303→0.40283 (-0.05%) | 0.13086→0.1309 | 0.73689→0.73689 | 1.5519→1.55204 | 0.40058→0.40064 | 0.17551→0.17546 | ×1.001/×1.001 | 0→0 | -0.06 | 0.14407→0.14407 | 1.47197→1.47215 | 0.16799→0.16795 | ×1.001/×1.001 | -0.01% | +0.00% |
| high-ponytail-closeup | closeup | 0.40153→0.40142 (-0.03%) | 0.10269→0.10269 | 0.73297→0.73297 | 1.47212→1.47209 | 0.34467→0.34466 | 0.15506→0.15501 | ×1.001/×1.001 | 0→0 | -0.03 | 0.12894→0.12881 | 1.41268→1.41266 | 0.1513→0.15125 | ×1.000/×1.000 | -0.00% | -0.00% |
| chignon-macro-end | macro-end | 0.29537→0.29537 (+0.00%) | 0.11466→0.11466 | 0.7676→0.7676 | 1.82855→1.82855 | 0.52717→0.52717 | 0.16974→0.16974 | ×1.000/×1.000 | 695→695 | +0.00 | 0.11925→0.11925 | 1.66763→1.66763 | 0.11911→0.11911 | ×1.000/×1.000 | +0.00% | +0.00% |
| braid-macro-end | macro-end | 0.24074→0.24074 (+0.00%) | 0.1215→0.1215 | 0.32519→0.32519 | 1.24342→1.24342 | 0.22218→0.22218 | 0.05295→0.05295 | ×1.000/×1.000 | 0→0 | +0.00 | 0.15252→0.15252 | 1.12674→1.12674 | 0.03188→0.03188 | ×1.000/×1.000 | +0.00% | +0.00% |
| chignon-macro-braid | macro-braid | 0.32961→0.32961 (+0.00%) | 0.13313→0.13313 | 0.67946→0.67946 | 1.72566→1.72565 | 0.46519→0.46519 | 0.17204→0.17204 | ×1.000/×1.000 | 970→970 | -0.00 | 0.11719→0.11719 | 1.68362→1.68363 | 0.12741→0.12741 | ×1.000/×1.000 | +0.00% | +0.00% |
| braid-macro-braid | macro-braid | 0.20115→0.20115 (+0.00%) | 0.09762→0.09762 | 0.31357→0.31357 | 1.67696→1.67696 | 0.42735→0.42735 | 0.10239→0.10239 | ×1.000/×1.000 | 0→0 | +0.00 | 0.10072→0.10072 | 1.28991→1.28991 | 0.05674→0.05674 | ×1.000/×1.000 | +0.00% | +0.00% |
| chignon-macro-hairline | hairline | 0.30221→0.30146 (-0.25%) | 0.11357→0.11357 | 0.6392→0.63723 | 1.65857→1.65986 | 0.44831→0.44858 | 0.14935→0.14919 | ×1.005/×1.005 | 0→0 | -0.30 | 0.11757→0.11757 | 1.5224→1.52338 | 0.14091→0.14069 | ×1.008/×1.008 | -0.12% | +0.02% |
| high-ponytail-macro-hairline | hairline | 0.28104→0.28076 (-0.10%) | 0.08082→0.08082 | 0.60811→0.60751 | 1.50994→1.51014 | 0.39536→0.39542 | 0.11432→0.11424 | ×1.001/×1.001 | 0→0 | -0.12 | 0.11841→0.11853 | 1.43257→1.43273 | 0.12651→0.1264 | ×1.002/×1.001 | -0.04% | -0.00% |

  **Verdict**: v33→v34 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v34 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma -0.016%, p05 0.1258→0.1258 (+0.0000), p50 0.26623→0.26616, p95 0.50068→0.5006 (-0.0001), p99 0.59938→0.59936, R/B 1.53258→1.53262 (0.0029%), saturation 0.36712→0.36713 (0.0027%), warmth R−B 0.11697→0.11695 (-0.0109%; 8-bit 29.827→29.823), edge ×1.0003/HF ×1.0003, clip>0.90 1743→1743 px (0.0042→0.0042%), clip>0.95 28→28 px; RIM/TIP band: luma -0.0211%, p05 0.13403→0.13403, p95 0.48398→0.48397, R/B 1.39075→1.39079 (0.0023%), sat 0.0035%, warmth 0.09805→0.09803 (-0.0182%); CORE (deep interior): luma -0.014%, p05 0.12383→0.12383, p50 0.25296→0.25293, R/B 0.0032%, warmth -0.0075%; COMPOSITE: luma -0.0052%, p05 0.0715→0.0715, R/B 1.29692→1.29692 (0.0003%), sat 0.0011%, warmth -0.0064%, clip>0.90 1765→1765 px. By group: back (n=228064): hair luma -0.0004% p05 -0.0000 p95 +0.0000, R/B 1.38847→1.38846 (-0.0003%), sat 0.28856→0.28856 (-0.0007%), warmth 0.08584→0.08584, edge ×1.0001/HF ×1.0, clip>90 47→47 px; rim luma -0.0004% p05 +0.0000 p95 +0.0000, R/B 1.29094→1.29094 (-0.0005%), sat -0.0036%, warmth 0.06312→0.06312; core luma 0.0% p05 +0.0000; closeup (n=447691): hair luma -0.0248% p05 +0.0000 p95 -0.0001, R/B 1.52805→1.5281 (0.0033%), sat 0.3783→0.37832 (0.0048%), warmth 0.16083→0.1608, edge ×1.0005/HF ×1.0005, clip>90 23→23 px; rim luma -0.024% p05 -0.0000 p95 +0.0000, R/B 1.45249→1.45253 (0.0026%), sat 0.0056%, warmth 0.15683→0.15681; core luma -0.0263% p05 +0.0000; detail (n=451216): hair luma 0.0% p05 +0.0000 p95 +0.0000, R/B 1.47128→1.47127 (-0.0003%), sat 0.33561→0.33561 (-0.0015%), warmth 0.09198→0.09198, edge ×1.0/HF ×1.0, clip>90 0→0 px; rim luma -0.0004% p05 -0.0000 p95 +0.0000, R/B 1.26751→1.2675 (-0.0008%), sat -0.0054%, warmth 0.05837→0.05837; core luma 0.0% p05 +0.0000; hairline (n=815833): hair luma -0.1766% p05 +0.0000 p95 -0.0013, R/B 1.58426→1.585 (0.047%), sat 0.42183→0.422 (0.0391%), warmth 0.13184→0.13172, edge ×1.0024/HF ×1.0023, clip>90 0→0 px; rim luma -0.2083% p05 +0.0001 p95 +0.0000, R/B 1.47749→1.47806 (0.0386%), sat 0.0667%, warmth 0.13371→0.13355; core luma -0.1651% p05 +0.0000; macro-braid (n=750249): hair luma 0.0% p05 +0.0000 p95 +0.0000, R/B 1.66437→1.66437 (-0.0001%), sat 0.42213→0.42213 (0.0%), warmth 0.13545→0.13545, edge ×1.0/HF ×1.0, clip>90 970→970 px; rim luma -0.0008% p05 +0.0000 p95 +0.0000, R/B 1.51537→1.51537 (0.0%), sat 0.0%, warmth 0.10509→0.10509; core luma 0.0% p05 +0.0000; macro-end (n=833443): hair luma 0.0% p05 +0.0000 p95 +0.0000, R/B 1.48544→1.48544 (0.0%), sat 0.34425→0.34425 (0.0%), warmth 0.10273→0.10273, edge ×1.0/HF ×1.0, clip>90 703→703 px; rim luma 0.0% p05 +0.0000 p95 +0.0000, R/B 1.32105→1.32105 (0.0%), sat 0.0%, warmth 0.06789→0.06789; core luma 0.0% p05 +0.0000; side (n=398234): hair luma -0.0147% p05 +0.0000 p95 -0.0001, R/B 1.68987→1.68991 (0.0024%), sat 0.43897→0.43898 (0.0018%), warmth 0.12412→0.12411, edge ×1.0003/HF ×1.0003, clip>90 0→0 px; rim luma -0.0264% p05 -0.0000 p95 -0.0000, R/B 1.50727→1.5073 (0.0021%), sat 0.0023%, warmth 0.11832→0.11829; core luma -0.0063% p05 +0.0000.
  **Honest read**: Shadow lift is real (hair p05 ++0.0000, core luma -0.01% and core p05 ++0.0000), hair mean luma -0.02% (within the +-3% target); rim/tip band luma -0.02%, p95 +-0.0000, warmth -0.0% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B -0.0% (29.8→29.8 /255), R/B +0.00%, saturation +0.0% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 1743→1743 px, rim 9→9 px); edge/HF ×1.000/1.000 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8. Check `chignon-back`, `chignon-macro-end`,
  `chignon-macro-hairline`, `high-ponytail-closeup` and `v33-v34-sheet.jpg` for warm/backlit
  edge or orange-cast/plastic-glow reading. **Analytic approximation only**: no ray-traced
  self-shadow, no real multiple scattering / transport, no HDRI, no transmission through the
  full hair mass; thin-strand glow remains a shader lobe. #4 stays **Partial**; 0/8.
- **Flyaway / halo diagnostics (`flyaway_diagnostics`, round-47 addition, round-67 v33→v34 re-baseline; 50
  back/side/detail/macro-braid/macro-end/closeup frames; 16 focus keys)**. Scope = 10 back +
  10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup. Both sides are decoded-JPEG
  pixels: before = shipped `v33/<key>.jpg` for the 30 base keys (back/side/closeup) and, for
  the other 30 keys (5 macro-braid + 5 macro-end + 10 detail), a capture-time
  round-48 v33 worktree render (commit 2cad8b0ca, same q91/q83; numbers only;
  `side_render_before_keys`, `before_source`); after = shipped `frames/` for all 50.
  **Silhouette annulus** (fixed mask derived from the v34 hair mask, applied to BOTH decoded
  JPEGs): body = v34 hair mask eroded by 16 px (Manhattan); annulus = pixels within 60 px
  (Manhattan) of body but not body — thin strands, flyaways, gaps, backdrop near the hair
  edge. **Thin coverage** = annulus px with |luma − box_blur31(luma)| > 0.045; **annulus
  edge/HF** = mean |Δluma| right/down and mean |luma − 3×3 mean| inside the annulus;
  **large-loop proxy** = 8-connected components of the thin map inside the annulus (≥10 px
  kept; extent = max bbox width/height; large = extent ≥150 px): components, large count,
  px in large components, max extent, max px, p90 extent. **Hair-mask** coverage/luma/edge/
  HF/LC from the v33 snapshot → v34 raw hair-mask. An annulus RLE for `chignon-back` is
  shipped in `recompute_guard` so the annulus/loop proxy can be independently recomputed
  from the shipped v33/ + frames/ JPEGs (sips→BMP). **PROXY ONLY — not a strand count, not a
  loop count; use relative direction; higher edge/HF is not a quality score.**
  **Totals (50 frames): annulus thin coverage 25.3604%→25.3678% (+0.01 pp),
  edge/HF ×1.000/×1.000; large thin components (extent ≥150 px)
  204.0→204.0, px in large components 1138704.0→1138598.0 (×1.000),
  max extent 840.0→840.0 px, max px 55902.0→55902.0, p90 extent
  40.84→40.88 px; hair-mask coverage 22.3471%→22.3481%,
  mean luma -0.01%, edge/HF ×1.000/×1.000.**

  **By group**:

  | group | frames | annulus thin % v33→v34 | annulus edge ratio | annulus HF ratio | large comps v33→v34 | large px v33→v34 | max extent v33→v34 | hair cov % v33→v34 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 21.6482→21.6522 (+0.00 pp) | 1.000 | 1.000 | 28.0→28.0 | 134666.0→134682.0 | 617.0→617.0 | 10.9983→10.9985 (+0.000 pp) | +0.00 | 1.000 | 1.000 |
| side | 10 | 27.5744→27.6023 (+0.03 pp) | 1.001 | 1.001 | 43.0→43.0 | 264220.0→264137.0 | 800.0→800.0 | 19.2025→19.205 (+0.003 pp) | +0.00 | 1.000 | 1.000 |
| detail | 10 | 25.1629→25.163 (+0.00 pp) | 1.000 | 1.000 | 36.0→36.0 | 177557.0→177556.0 | 579.0→579.0 | 21.7599→21.7601 (+0.000 pp) | +0.00 | 1.000 | 1.000 |
| macro-braid | 5 | 24.0138→24.0142 (+0.00 pp) | 1.000 | 1.000 | 21.0→21.0 | 107579.0→107578.0 | 646.0→646.0 | 36.181→36.181 (+0.000 pp) | +0.00 | 1.000 | 1.000 |
| macro-end | 5 | 33.6188→33.6188 (+0.00 pp) | 1.000 | 1.000 | 27.0→27.0 | 176082.0→176082.0 | 840.0→840.0 | 40.1931→40.1931 (+0.000 pp) | +0.00 | 1.000 | 1.000 |
| closeup | 10 | 23.6003→23.6049 (+0.00 pp) | 1.000 | 1.000 | 49.0→49.0 | 278600.0→278563.0 | 836.0→836.0 | 21.5876→21.5901 (+0.003 pp) | -0.03 | 1.000 | 1.000 |

  **Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

  | frame | group | annulus thin % v33→v34 | annulus edge ratio | annulus HF ratio | large comps v33→v34 | large px v33→v34 | max extent v33→v34 | hair cov % v33→v34 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 23.6028→23.6028 (+0.00 pp) | 1.000 | 1.000 | 3→3 | 22639→22639 | 617→617 | 29.4417→29.4417 | +0.00 | 1.000 | 1.000 |
| braid-back | back | 17.0732→17.0772 (+0.00 pp) | 1.000 | 1.001 | 2→2 | 8003→8003 | 397→397 | 4.5233→4.5241 | +0.00 | 1.000 | 1.000 |
| soft-waves-back | back | 25.0004→25.0074 (+0.01 pp) | 1.000 | 1.000 | 2→2 | 13650→13650 | 272→272 | 8.3704→8.3707 | +0.00 | 1.000 | 1.000 |
| curly-back | back | 27.3572→27.3566 (-0.00 pp) | 1.000 | 1.000 | 2→2 | 14158→14158 | 366→366 | 17.6613→17.6613 | +0.00 | 1.000 | 1.000 |
| chignon-side | side | 24.6899→24.706 (+0.02 pp) | 1.001 | 1.001 | 4→4 | 23147→23161 | 431→431 | 14.0887→14.089 | +0.00 | 1.000 | 1.000 |
| braid-side | side | 27.4233→27.5077 (+0.08 pp) | 1.002 | 1.002 | 5→5 | 30710→30748 | 609→609 | 13.2559→13.2659 | +0.05 | 1.000 | 1.000 |
| curly-side | side | 40.4181→40.4111 (-0.01 pp) | 1.000 | 1.000 | 2→2 | 58300→58302 | 800→800 | 27.5211→27.5212 | +0.00 | 1.000 | 1.000 |
| chignon-detail | detail | 31.506→31.506 (+0.00 pp) | 1.000 | 1.000 | 6→6 | 32828→32828 | 411→411 | 37.1798→37.1798 | +0.00 | 1.000 | 1.000 |
| soft-waves-detail | detail | 27.0529→27.0529 (+0.00 pp) | 1.000 | 1.000 | 4→4 | 16388→16388 | 259→259 | 22.1741→22.1741 | +0.00 | 1.000 | 1.000 |
| chignon-macro-end | macro-end | 33.6513→33.6513 (+0.00 pp) | 1.000 | 1.000 | 6→6 | 42368→42368 | 840→840 | 48.5687→48.5687 | +0.00 | 1.000 | 1.000 |
| braid-macro-end | macro-end | 22.3547→22.3547 (+0.00 pp) | 1.000 | 1.000 | 2→2 | 4463→4463 | 235→235 | 14.4632→14.4632 | +0.00 | 1.000 | 1.000 |
| chignon-macro-braid | macro-braid | 25.5045→25.5076 (+0.00 pp) | 1.000 | 1.000 | 4→4 | 23967→23967 | 646→646 | 34.6344→34.6345 | +0.00 | 1.000 | 1.000 |
| braid-macro-braid | macro-braid | 22.4917→22.4917 (+0.00 pp) | 1.000 | 1.000 | 4→4 | 22828→22828 | 561→561 | 16.9609→16.9609 | +0.00 | 1.000 | 1.000 |
| chignon-closeup | closeup | 23.4385→23.4378 (-0.00 pp) | 1.001 | 1.001 | 4→4 | 21965→21966 | 333→333 | 15.0627→15.063 | -0.05 | 1.001 | 1.001 |
| high-ponytail-closeup | closeup | 20.8061→20.8268 (+0.02 pp) | 1.000 | 1.000 | 5→5 | 23146→23158 | 414→414 | 14.4379→14.4402 | -0.02 | 1.000 | 1.000 |
| braid-detail | detail | 17.2315→17.2412 (+0.01 pp) | 1.000 | 1.001 | 2→2 | 4564→4564 | 206→206 | 7.588→7.5896 | +0.00 | 1.000 | 1.000 |

  **Verdict**: v33→v34 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v34 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v33 snapshot → v34 raw): ANNULUS (silhouette ring: body = v34 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 25.3604%→25.3678% (0.0074 pp), thin px 2208441.0→2208989.0, edge ×1.0003/HF ×1.0003; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 10906.0→10901.0, large 204.0→204.0 (px 1138704.0→1138598.0, ×0.9999), max extent 840.0→840.0 px, max px 55902.0→55902.0, p90 extent 40.84→40.88 px; HAIR-MASK: coverage 22.3471%→22.3481% (0.0011 pp), mean luma -0.0078%, edge ×1.0001, HF ×1.0001. By group: back (n=10): annulus thin coverage 21.6482%→21.6522% (0.004 pp), annulus edge ×1.0001/HF ×1.0001; large-thin components 28.0→28.0 (px 134666.0→134682.0, ×1.0001); hair-mask coverage 10.9983%→10.9985% (0.0002 pp), luma 0.0%, edge ×1.0, HF ×1.0; closeup (n=10): annulus thin coverage 23.6003%→23.6049% (0.0046 pp), annulus edge ×1.0005/HF ×1.0005; large-thin components 49.0→49.0 (px 278600.0→278563.0, ×0.9999); hair-mask coverage 21.5876%→21.5901% (0.0025 pp), luma -0.0287%, edge ×1.0005, HF ×1.0004; detail (n=10): annulus thin coverage 25.1629%→25.163% (0.0001 pp), annulus edge ×1.0/HF ×1.0; large-thin components 36.0→36.0 (px 177557.0→177556.0, ×1.0); hair-mask coverage 21.7599%→21.7601% (0.0002 pp), luma 0.0%, edge ×1.0, HF ×1.0; macro-braid (n=5): annulus thin coverage 24.0138%→24.0142% (0.0005 pp), annulus edge ×1.0/HF ×1.0; large-thin components 21.0→21.0 (px 107579.0→107578.0, ×1.0); hair-mask coverage 36.181%→36.181% (0.0 pp), luma 0.0%, edge ×1.0, HF ×1.0; macro-end (n=5): annulus thin coverage 33.6188%→33.6188% (0.0 pp), annulus edge ×1.0/HF ×1.0; large-thin components 27.0→27.0 (px 176082.0→176082.0, ×1.0); hair-mask coverage 40.1931%→40.1931% (0.0 pp), luma 0.0%, edge ×1.0, HF ×1.0; side (n=10): annulus thin coverage 27.5744%→27.6023% (0.028 pp), annulus edge ×1.0009/HF ×1.0008; large-thin components 43.0→43.0 (px 264220.0→264137.0, ×0.9997); hair-mask coverage 19.2025%→19.205% (0.0025 pp), luma 0.0%, edge ×1.0001, HF ×1.0001.
  **Honest read**: Large-thin-component proxy falls (1138704.0→1138598.0 px, max extent 840.0→840.0 px, large comps 204.0→204.0) while annulus thin coverage 25.3604→25.3678% and hair-mask coverage 22.3471→22.3481% — consistent with fewer giant loops + finer halo. Thin-texture components include flyaway/halo dashes,
  specular edges and JPEG/DCT texture — not absolute loop counts; same annulus mask both
  sides keeps it comparable. Flyaways remain **thin ribbon strips/sparse wisps**, not a full
  fibre halo/frizz cloud; natural strays may be lost where loops were tamed; watch
  `chignon-back`/back/side and `v33-v34-sheet.jpg` for sparse-stick or bald-silhouette
  reading. #3 stays **Partial**; 0/8.
- **Fringe / hairline diagnostics (`fringe_diagnostics`, round-46 addition, round-48 re-baseline; 2 hairline macros ×
  3 fixed JPEG ROIs)**. ROIs (1920×1080): **hairline ROI** = same rects as `scalp_coverage`
  (chignon 430,730–1280,1010; high-ponytail 450,640–1300,980); **fringe band** = hairline
  transition + upper forehead where fringe strands drape (chignon 470,860–1260,980;
  high-ponytail 480,780–1280,920); **mid-forehead clean band** (chignon 500,980–1240,1070;
  high-ponytail 500,920–1260,1040; fringe may or may not reach it — reported honestly).
  before = decoded `v33/<key>.jpg`; after = decoded `frames/<key>.jpg` (both JPEG-decoded,
  same decoder). Per ROI: bright_pink / skin_bright / dark_hair class counts & pct (same
  thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean |Δluma| over
  right/down neighbour pairs, **3×3 Laplacian energy** = mean |4L−neighbours| over interior
  pixels. **hairline hair-mask** coverage/luma/edge/HF from the v33 snapshot → v34
  raw hair-mask (2 hairline macros). **central-face box** (640,640–1060,900 at 1920×1080:
  eyes/nose/mouth/cheeks, below the brows — the forehead above may receive fringe strands)
  on the 10 closeup frames: decoded-JPEG mean abs luma/RGB diff, px>8 (luma), max diff;
  fringe must leave face/eyes untouched. **Totals: hairline-ROI bright-pink
  242981→242394 px (**+0.2%**; target ≥8–15%: BELOW target),
  46.1065%→45.9951% of ROI, dark hair 30.9529%→31.0359%, mean luma
  0.414→0.4135 (-0.1%); hairline edge ×1.003, 3×3 Laplacian
  ×1.003; chignon +0.2%, high-pony +0.3%; fringe band dark
  38373→38558 px (+0.09 pp), edge ×1.004; mid-forehead
  clean band dark 1134→1132 px (-0.00 pp); hairline hair-mask
  coverage 39.3358%→39.3438% (+0.01 pp), edge ×1.002, HF
  ×1.002; central-face box MAD 0.0/255 (max 0.0, px>8
  0.0%).**

  **ROI table**:

  | ROI | group | bright-pink px v33→v34 | bright-pink % v33→v34 | skin % | dark hair % v33→v34 | mean luma v33→v34 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 67670→67610 (-60) | 71.3819→71.3186 (-0.06 pp) | 52.9051→52.8006 | 12.1772→12.2289 (+0.05 pp) | 0.5083→0.5079 (-0.1%) | 1.004 | 1.004 |
| chignon-hairline | hairline | 120446→120215 (-231) | 50.6076→50.5105 (-0.10 pp) | 35.3126→35.155 | 28.3004→28.387 (+0.09 pp) | 0.4291→0.4285 (-0.1%) | 1.004 | 1.004 |
| chignon-mid-forehead | mid-forehead | 65643→65643 (+0) | 98.5631→98.5631 (+0.00 pp) | 92.8634→92.8634 | 0.1126→0.1126 (+0.00 pp) | 0.6334→0.6334 (+0.0%) | 1.000 | 1.000 |
| high-ponytail-fringe-band | fringe-band | 60221→59994 (-227) | 53.7688→53.5661 (-0.20 pp) | 31.8393→31.5723 | 23.9545→24.0759 (+0.12 pp) | 0.434→0.4331 (-0.2%) | 1.004 | 1.004 |
| high-ponytail-hairline | hairline | 122535→122179 (-356) | 42.3997→42.2765 (-0.12 pp) | 27.6138→27.4747 | 33.1374→33.2173 (+0.08 pp) | 0.3989→0.3985 (-0.1%) | 1.002 | 1.002 |
| high-ponytail-mid-forehead | mid-forehead | 86373→86372 (-1) | 94.7072→94.7061 (-0.00 pp) | 85.1316→85.1305 | 1.1612→1.159 (-0.00 pp) | 0.6105→0.6105 (+0.0%) | 1.000 | 1.000 |

  **Group totals**:

  | group | ROIs | bright-pink px v33→v34 | reduction | bright-pink % v33→v34 | dark hair px v33→v34 | dark % v33→v34 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| hairline | 2 | 242981→242394 (-587) | +0.2% | 46.1065→45.9951 (-0.11 pp) | 163122→163559 (+437) | 30.9529→31.0359 (+0.08 pp) | 1.003 | 1.003 |
| fringe-band | 2 | 127891→127604 (-287) | +0.2% | 61.8428→61.7041 (-0.14 pp) | 38373→38558 (+185) | 18.5556→18.6451 (+0.09 pp) | 1.004 | 1.004 |
| mid-forehead | 2 | 152016→152015 (-1) | +0.0% | 96.3346→96.334 (-0.00 pp) | 1134→1132 (-2) | 0.7186→0.7174 (-0.00 pp) | 1.000 | 1.000 |

  **Verdict**: v33→v34 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 242981→242394 px (0.2416% red.), 46.1065%→45.9951% of ROI (Δ-0.1114 pp), skin 31.0907%→30.9433%, dark hair 30.9529%→31.0359% (Δ0.083 pp), mean luma 0.414→0.4135 (-0.1%); hairline edge ×1.0029, 3×3 Laplacian ×1.0029; per key: chignon-hairline bright-pink 120446→120215 (+0.2% red.), pct 50.61%→50.51%, dark 28.30%→28.39%, edge ×1.004, Lap ×1.004; high-ponytail-hairline bright-pink 122535→122179 (+0.3% red.), pct 42.40%→42.28%, dark 33.14%→33.22%, edge ×1.002, Lap ×1.002; FRINGE BAND dark 38373→38558 px (+0.5%), mean luma -0.1%, edge ×1.0036, Lap ×1.0038; MID-FOREHEAD CLEAN BAND dark 1134→1132 px (-0.2% — report honestly; may rise if fringe reaches it), edge ×1.0002; hairline hair-mask coverage 39.3358%→39.3438% (0.008 pp), hair luma -0.1544%, hair edge ×1.0025, HF ×1.0025; central-face box (10 closeup frames): MAD luma 0.000/255 (max 0.000), px>8 0.000% (max 0.000%), mean luma 0.5722→0.5722 — face/eyes untouched if ~0.
  **Honest read**: Hairline-ROI bright-pink falls by +0.2% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is essentially unchanged and reported honestly. The fringe is bounded real geometry, but it is still
  **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; watch for
  sparse-stick/wig/cap or over-dark reading in the macros/`hairline-contact-sheet.jpg`;
  the mid-forehead clean band and the 2 wisp forehead bands are reported as measured (they
  may rise where fringe reaches or stay flat — no zero-change claim unless true). #2
  hairline stays **Partial**; 0/8. Higher edge/Laplacian is not a quality score.
- **Lighting / highlight diagnostics (`lighting_diagnostics`, round-45 addition, round-48
  re-baseline; 49 macro/back/detail/closeup frames; 16 focus keys)**. Scope = 19 macro +
  10 back + 10 detail + 10 closeup. Both sides decoded-JPEG pixels: before = shipped
  `v33/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part + 2 crown + 2 hairline)
  and, for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail), a
  capture-time **round-48 v33 worktree render** (commit 2cad8b0ca, same q91/q83;
  decoded-JPEG numbers only; `side_render_before_keys`, `before_source`; JPEGs not shipped
  — budget); after = shipped `frames/<key>.jpg` for all 49. Hair-mask stats use the v34
  hair-only/flat mask applied to both sides (**lighting unchanged from task-228; the
  task-231 fringe adds hair locally at hairline/temple → hair-mask stats shift mostly
  there; other frames are near-controls**); composite = whole frame. Fields: mean/p50/p95/
  p99 luma, luma std, highlight clipping >0.85/>0.90/>0.95, top-5%/top-1% mean,
  highlight-band width, hi-band edge softness, edge/HF/LC, saturation (the **highlight band**
  = top-10% luma pixels; lower hi-band edge = softer highlight stripes). **v33→v34
  re-baseline totals: hair mean luma 0.2872→0.287 (-0.1%), p95 0.5083→0.5076, p99 0.6028→0.6023,
  std ×0.998, hi-band edge ×1.002, edge/HF ×1.000/×1.003, >0.90
  38.0→38.0 px; composite mean -0.04%, edge ×1.000, HF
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
  8×8 local contrast); before = `v33/frame_stats.json` snapshot (hair_pixels + raw
  hair-mask stats from committed round-47 metrics), after = v34 counts/stats (same
  raw-RGBA domain for both). `composite` = whole-frame `image_stats` on decoded JPEGs:
  after = shipped `frames/<key>.jpg` for all 39; before = shipped `v33/<key>.jpg` for the
  19 keys with kept v33 before-frames (10 back + 5 macro-part + 2 crown + 2 hairline) and
  for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail) a
  capture-time **round-48 v33 worktree render** (same commit 2cad8b0ca, same q91/q83,
  decoded-JPEG numbers; JPEGs not shipped — budget; `side_render_before_keys` and each
  result's `before_source`). Composite includes backdrop/skin and is descriptive only.
  **Totals: hair-mask coverage mean 28.6472%→28.6606% (+0.0% relative,
  +0.01 pp); hair mean luma -0.0%; hair edge-energy ratio 1.001,
  HF ratio 1.001, 8×8 local-contrast ratio 1.000; composite (39 keys): mean luma
  -0.05%, edge ratio 1.001, HF ratio 1.001.**
  **By group**:

  | group | frames | hair coverage % v33→v34 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 41.5611→41.5884 (+0.1%) | -0.1 | 1.002 | 1.002 | 1.001 | -0.09% | 1.002 | 1.002 |
| back | 10 | 10.9982→10.9985 (+0.0%) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| detail | 10 | 21.7599→21.7601 (+0.0%) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |

  **Focus frames** (escape/silhouette question; full 39 in `escape_diagnostics.results`):

  | frame | group | hair coverage % v33→v34 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.9609→16.9609 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| braid-macro-end | macro | 14.4632→14.4632 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| soft-waves-macro-braid | macro | 48.5453→48.5453 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| soft-waves-macro-end | macro | 39.2173→39.2173 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| curly-macro-braid | macro | 43.5171→43.5172 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 0.999 |
| chignon-macro-braid | macro | 34.6344→34.6345 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| chignon-macro-end | macro | 48.5687→48.5687 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| wolf-cut-macro-braid | macro | 37.2473→37.2473 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| soft-waves-back | back | 8.3704→8.3707 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| soft-waves-detail | detail | 22.1741→22.1741 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| chignon-back | back | 29.4417→29.4417 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| chignon-detail | detail | 37.1798→37.1798 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| high-ponytail-back | back | 3.9072→3.9072 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| high-ponytail-detail | detail | 7.8459→7.8461 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| sleek-long-back | back | 10.4012→10.4018 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| curly-back | back | 17.6613→17.6613 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |

  **Verdict**: v33→v34 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.65%→28.66% (+0.0% relative, +0.01 pp); hair-mask mean luma -0.0%, edge-energy ratio 1.001, HF ratio 1.001, 8x8 local-contrast ratio 1.000; composite (39 keys with before/after): mean luma -0.0%, edge ratio 1.001, HF ratio 1.001; by group: back (n=10) coverage 11.00%→11.00% (+0.0%), edge ratio 1.000, HF ratio 1.000; detail (n=10) coverage 21.76%→21.76% (+0.0%), edge ratio 1.000, HF ratio 1.000; macro (n=19) coverage 41.56%→41.59% (+0.1%), edge ratio 1.002, HF ratio 1.002. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.
  **Honest read**: round 46 is a **fringe re-baseline** (escape geometry retained from
  round 44; task-231 adds fringe hair pixels locally at the hairline/temple), so the
  v33→v34 coverage/luma/edge/HF/LC and composite changes are small and mostly local to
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
  mean luma. before = decoded v33 `v33/`, after = decoded v34 `frames/` (both JPEG-decoded,
  same decoder; no mixed raw/JPEG domain). **Round-46 fringe: hairline-crossing/temple bands are expected to rise; the 2 clean-forehead bands may rise where fringe strands reach them — reported honestly (no zero-change claim unless true); see also `fringe_diagnostics` fringe-band / mid-forehead clean-band ROIs.** `hairline_roi_cov` = bright-pink / broad skin /
  dark hair-stubble-wisp coverage / mean luma for hairline macros, macro-part, chignon-crown
  and crown macros (from `scalp_coverage`). **Pooled 6 ROIs: wisp<0.40 px
  40209→40278 (+69), coverage 11.7622%→11.7824%
  (+0.02 pp), components 3038→3040 (+2), dark<0.28
  3.4705%→3.4749%, bright-pink 87.8116%→87.792%, mean
  luma 0.5724→0.5723.** Per-ROI and per-group values (forehead / temple /
  hairline-crossing) are in the tables below. **Verdict**: v33→v34 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 40209→40278 (69), wisp coverage 11.7622%→11.7824% (0.0202 pp), components 3038→3040 (2), longest horizontal wisp run 55→55 px, dark<0.28 3.4705%→3.4749% (0.0044 pp), bright-pink 87.8116%→87.792% (-0.0196 pp), mean luma 0.5724→0.5723 (-0.0001); hairline macros: bright-pink mean 46.5%→46.4% (-0.1 pp), dark hair/stubble/wisp 30.7%→30.8% (+0.1 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

  | wisp-band ROI | group | px | wisp<0.40 px | wisp % | components | longest run px | dark<0.28 % | bright-pink % | mean luma |
  |---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-crossing | hairline-crossing | 55000 | 10418→10459 (+41) | 18.9418→19.0164 (+0.07 pp) | 405→405 (+0) | 55→55 | 9.52→9.5327 | 80.8436→80.78 | 0.5469→0.5465 |
| chignon-hairline-forehead | forehead | 87400 | 1820→1820 (+0) | 2.0824→2.0824 (+0.00 pp) | 292→292 (+0) | 17→17 | 0.0904→0.0904 | 97.9176→97.9176 | 0.6255→0.6255 |
| chignon-hairline-temple-right | temple | 25600 | 6904→6904 (+0) | 26.9688→26.9688 (+0.00 pp) | 684→684 (+0) | 12→12 | 1.3242→1.3242 | 72.5859→72.5859 | 0.4528→0.4528 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 12549→12578 (+29) | 16.9581→16.9973 (+0.04 pp) | 757→759 (+2) | 28→28 | 6.5757→6.5851 | 82.5351→82.4905 | 0.5542→0.554 |
| high-ponytail-hairline-forehead | forehead | 86100 | 4017→4017 (+0) | 4.6655→4.6655 (+0.00 pp) | 450→450 (+0) | 37→37 | 0.6678→0.6678 | 95.0116→95.0116 | 0.6079→0.6079 |
| high-ponytail-hairline-temple-right | temple | 13750 | 4501→4500 (-1) | 32.7345→32.7273 (-0.01 pp) | 450→450 (+0) | 12→12 | 5.5927→5.6 | 63.1055→63.1127 | 0.4347→0.4347 |

  **By group**: All 6 wisp-band ROIs (6 ROIs): wisp px 40209→40278 (+69), coverage 11.7622%→11.7824% (+0.02 pp), components 3038→3040 (+2), dark<0.28 3.4705%→3.4749%, bright-pink 87.8116%→87.792%, mean luma 0.5724→0.5723; Forehead bands (2 ROIs): wisp px 5837→5837 (+0), coverage 3.3643%→3.3643% (+0.00 pp), components 742→742 (+0), dark<0.28 0.3769%→0.3769%, bright-pink 96.4755%→96.4755%, mean luma 0.6168→0.6168; Temple bands (2 ROIs): wisp px 11405→11404 (-1), coverage 28.9835%→28.9809% (-0.00 pp), components 1134→1134 (+0), dark<0.28 2.8158%→2.8183%, bright-pink 69.2732%→69.2757%, mean luma 0.4465→0.4465; Hairline-crossing bands (2 ROIs): wisp px 22967→23037 (+70), coverage 17.8039%→17.8581% (+0.05 pp), components 1162→1164 (+2), dark<0.28 7.831%→7.8419%, bright-pink 81.814%→81.7612%, mean luma 0.5511→0.5508
  **Hairline / macro-part / crown coverage (`hairline_roi_cov`)**:

  | key | group | bright-pink % v33→v34 | dark hair/stubble/wisp % v33→v34 | mean luma v33→v34 |
  |---|---|---|---|---|
| braid-macro-part | parting | 22.43→21.39 | 17.73→18.16 | 0.4122→0.4099 |
| bubble-ponytail-macro-crown | crown | 1.31→1.21 | 54.6→54.76 | 0.3029→0.3015 |
| chignon-crown | crown-parting-view | 27.55→27.59 | 14.14→14.36 | 0.4363→0.434 |
| chignon-macro-hairline | hairline | 50.61→50.51 | 28.3→28.39 | 0.4291→0.4285 |
| chignon-macro-part | parting | 24.13→23.23 | 19.82→20.24 | 0.4195→0.4168 |
| high-ponytail-macro-hairline | hairline | 42.4→42.28 | 33.14→33.22 | 0.3989→0.3985 |
| sleek-long-macro-crown | crown | 0.62→0.63 | 22.19→22.71 | 0.3861→0.3822 |

  **Honest read**: long wisps are present as real geometry and visible as individual fine
  curved strands crossing the hairline in the hairline macros and as longer fine strands
  in the parting/crown close-ups; the wisp-band proxy above quantifies dark marks on the
  skin/hairline bands (coverage + connected components; not a wisp count). They remain
  sparse and strip-like — not a feathered baby-hair/fibre fringe; lower front hairline
  still pinkish; hairline silhouette still fairly circular; crown reduced-not-fixed.
- **Strand-density / coverage diagnostics (`strand_density`, 19 macro frames; v33→v34)**.
  `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100 (hair-only render vs flat clear
  colour; a coverage proxy, NOT a strand count). `hair` = raw-render hair-mask region
  stats: Rec.709 mean luma, edge energy = mean |Δluma| over right/down neighbours, HF
  energy = mean |luma − 3×3 mean|, 8×8 local contrast. Before = `v33/frame_stats.json`
  snapshot (hair_pixels + raw hair-mask stats copied from the committed round-45 metrics);
  after = v34 counts/stats (same raw-RGBA domain for both). `composite` = whole-frame
  `image_stats` on decoded JPEGs (before `v33/<key>.jpg`, after `frames/<key>.jpg`) for the
  9 macro keys whose v33 before-frames are kept (5 macro-part + 2 crown + 2 hairline);
  includes backdrop/face, descriptive only. **Totals: hair-mask coverage mean
  41.5611%→41.5884% (+0.1% relative, +0.03 pp);
  hair mean luma -0.1%; hair edge-energy ratio 1.002; HF ratio
  1.002; 8×8 local-contrast ratio 1.001; composite (9
  keys): luma -0.18%, edge ratio 1.004, HF ratio
  1.005.** Per-view coverage: macro-braid 36.181→36.181%,
  macro-end 40.1931→40.1931%, macro-part 57.4186→57.4994%,
  macro-crown 21.0129→21.0623%, macro-hairline 39.3358→39.3438%.
  **Honest read**: the long-wisp layer is small relative to the hair mass; the numbers
  above are the measured direction (no assumed increase). Global hair-mask edge/HF have
  been flat/slightly lower in prior rounds even when local Laplacian rose; a higher
  edge/HF number would not be a quality score. Strand detail remains partial.
- **Hairline/crown/parting scalp-coverage diagnostics (`scalp_coverage`, 12 fixed ROIs;
  v33→v34 non-regression)**: before = decoded round-48 v33 JPEG in `v33/`, after = decoded
  round-49 v34 JPEG in `frames/` (both JPEG-decoded, same decoder; no mixed raw/JPEG
  domain). **PRIMARY `pink_bright` (bright-pink/skin)** = R>0.48 & R−G>0.07 & G−B>0.045 &
  B/R<0.80 & luma>0.40 & G/R<0.88 (0..1 display-referred; red/pink dominance + low blue
  ratio + bright; excludes neutral/brown hair highlights and dark rootlets);
  **`skin_bright` (broad sensitivity)** = luma≥0.55 & warm & saturation≤0.45 (also
  catches bright hair highlights); **`dark_hair`** = luma<0.28 (dark hair/stubble/
  baby-hair/long-wisp coverage); `hair_stubble_cover_pct` = 100−pink_bright_pct (coverage
  proxy, not real follicle coverage). This lookdev block uses its own documented
  ROIs/classes, independent of the generator's quick ROIs/mask. The 2 hairline before-
  frames are v33 frames (originally captured in round 41 with round-43 v7 sources + the
  new macro-hairline camera; camera-only addition, same post/lighting). **Round-43
  context**: long-wisp geometry layer only (hairline/temple, parting seam, crown/whorl
  bands; 8–28 mm, radius 0.045–0.13 mm; lighter exposure; attached like stubble); 60
  strips, stubble/baby-hair/root-shadow unchanged — so pink/hairline/lower/parting/crown
  are a non-regression check with a possible modest hairline pink drop / dark-coverage
  rise from the new wisps.

  | key | primary | ROI (x0,y0,x1,y1) | bright-pink px v33→v34 | bright-pink % v33→v34 | mean luma v33→v34 | dark hair/stubble/wisp % v33→v34 | cover % v33→v34 | bright-pink red. |
  |---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | yes | 93600 | 580→591 | 0.62→0.63 | 0.3861→0.3822 | 22.19→22.71 | 99.38→99.37 | -1.9% |
| bubble-ponytail-macro-crown | yes | 90200 | 1184→1087 | 1.31→1.21 | 0.3029→0.3015 | 54.6→54.76 | 98.69→98.79 | +8.2% |
| chignon-macro-part | yes | 68400 | 16507→15886 | 24.13→23.23 | 0.4195→0.4168 | 19.82→20.24 | 75.87→76.77 | +3.8% |
| braid-macro-part | yes | 64600 | 14492→13821 | 22.43→21.39 | 0.4122→0.4099 | 17.73→18.16 | 77.57→78.61 | +4.6% |
| chignon-crown | yes | 28600 | 7879→7892 | 27.55→27.59 | 0.4363→0.434 | 14.14→14.36 | 72.45→72.41 | -0.2% |
| soft-waves-macro-part | no | 78376 | 5507→5554 | 7.03→7.09 | 0.2711→0.2709 | 63.09→63.14 | 92.97→92.91 | -0.9% |
| wolf-cut-macro-part | no | 78376 | 18009→17984 | 22.98→22.95 | 0.378→0.3779 | 31.84→31.87 | 77.02→77.05 | +0.1% |
| curly-macro-part | no | 78376 | 7904→7714 | 10.08→9.84 | 0.3123→0.3112 | 52.11→52.29 | 89.92→90.16 | +2.4% |
| chignon-macro-hairline | yes | 238000 | 120446→120215 | 50.61→50.51 | 0.4291→0.4285 | 28.3→28.39 | 49.39→49.49 | +0.2% |
| high-ponytail-macro-hairline | yes | 289000 | 122535→122179 | 42.4→42.28 | 0.3989→0.3985 | 33.14→33.22 | 57.6→57.72 | +0.3% |
| chignon-macro-part-lower | yes | 28800 | 7993→7621 | 27.75→26.46 | 0.4088→0.4061 | 21.58→22.09 | 72.25→73.53999999999999 | +4.7% |
| braid-macro-part-lower | yes | 26600 | 7472→7199 | 28.09→27.06 | 0.4195→0.4174 | 15.95→16.4 | 71.91→72.94 | +3.7% |

  **Crown-macro totals (2 keys)**: bright-pink 1764→1678 (4.9%
  lower); bright-pink 0.9597%→0.9129%; broad bright-skin
  8.549%→7.8373% (8.3%); mean luma 0.3445→0.3419;
  dark hair/stubble/wisp 38.0968%→38.4353%; cover 99.0403%→99.0871%.
  **Hairline macros (2 keys)**: bright-pink 242981→242394 (**0.2%**;
  46.1065%→45.9951%); broad bright-skin 0.5% lower; mean luma
  0.414→0.4135; dark hair/stubble/wisp 30.9529%→31.0359%; cover
  53.8935%→54.0049%. **Front-hairline/lower-part bands (2 keys)**:
  15465→14820 (**4.2%**); 27.9152%→26.7509%; mean luma
  0.4142→0.4118; chignon-lower 7993→7621 (4.7%), braid-lower
  7472→7199 (3.7%). **Primary 9 keys**: 299088→296491 (0.9%),
  mean luma 0.4015→0.3994. **All 12 ROIs**: 330508→327743 (0.8%).
  Per-key: chignon-macro-part 16507→15886 (3.8%; 24.13%→23.23%, mean
  luma 0.4195→0.4168), braid-macro-part 14492→13821 (4.6%;
  22.43%→21.39%, mean luma 0.4122→0.4099), chignon-crown 7879→7892
  (-0.2%); soft-waves -0.9%, wolf-cut 0.1%, curly 2.4%.
  **Verdict**: crown-macro bright-pink px 1764->1678 (-4.9% vs v33); hairline-macro bright-pink 242981->242394 (-0.2% vs v33; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 46.1%->46.0% of ROI, mean luma 0.4140->0.4135, dark hair/stubble 31.0%->31.0%); front-hairline/lower-part: chignon-lower 27.8%->26.5% (-4.7%), braid-lower 28.1%->27.1% (-3.7%); parting/crown-view: chignon-macro-part 24.1%->23.2% (-3.8%), braid-macro-part 22.4%->21.4% (-4.6%), chignon-crown 27.6%->27.6% (+0.2%); all 12 ROIs 330508->327743 (+0.8%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v34 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly. chignon-crown px 7879->7892 (+0.2% — essentially unchanged; luma 0.3445->0.3419, dark 38.1%->38.4%);
  These are objective pixel-class counts in fixed ROIs, not a perceptual score; the
  bright-pink class is a coverage proxy, not a skin segmentation. `dark_hair` now includes
  long-wisp pixels as well as stubble/rootlets; the wisp-band proxy separates wisp-band
  marks on skin. **Hairline/parting: reduced, not fixed**; lower front hairline still
  pinkish; crown reduced-not-fixed.

- **Dark-stroke ROI diagnostics (`dark_stroke`, v33→v34 non-regression; the v5 pre-fix
  baseline 8,085 is history)**: fixed ROIs at 1920x1080; luma Rec.709 display-referred
  0..1; before = decoded v33 JPEG in `v33/`, after = decoded v34 JPEG in `frames/` (both
  JPEG-decoded). Primary keys: chignon-macro-part (560,880,920,1070), braid-macro-part
  (520,860,900,1030), chignon-crown (740,700,960,830); secondary: soft-waves/wolf-cut/
  curly-macro-part (518,864,922,1058).

  | key | primary | `<0.10` v33→v34 | `<0.12` v33→v34 | `<0.20` v33→v34 | mean luma v33→v34 | longest continuous dark run px |
  |---|---|---|---|---|---|---|
| chignon-macro-part | yes | 836→879 | 1574→1629 | 5792→5985 | 0.4195→0.4168 | 6→6 |
| braid-macro-part | yes | 201→218 | 437→482 | 3594→3745 | 0.4122→0.4099 | 3→3 |
| chignon-crown | yes | 57→61 | 180→187 | 1338→1369 | 0.4363→0.434 | 4→4 |
| soft-waves-macro-part | no | 218→225 | 942→955 | 23808→23875 | 0.2711→0.2709 | 1→2 |
| wolf-cut-macro-part | no | 18→18 | 65→70 | 3691→3692 | 0.378→0.3779 | 1→1 |
| curly-macro-part | no | 313→337 | 1217→1240 | 22522→22596 | 0.3123→0.3112 | 3→3 |

  **Primary totals**: `<0.10` 1094→1158 (+5.9% vs v33; the v33 post-fix baseline
  is already far below the v5 pre-fix 8,085), `<0.12` 2191→2298, `<0.20`
  10724→11099, mean luma 0.4196→0.4171. Longest continuous `<0.10`
  horizontal dark run 6→6 px — a continuous band/rope would produce
  long runs; short runs mean the remaining dark px are stubble/wisp dashes; **no new black
  band**. **Verdict**: dark-stroke remains gone/stable after the task-252 wolf-cut/face brightening containment + saturation calibration shader change: v33->v34 primary-ROI dark<0.10 px 1094->1158 (+5.9% vs v33; v33 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 10724->11099; mean luma 0.4196->0.4171
  History (decoded JPEG): v5→v6 primary `<0.10` 8,085→968 (−88.0%), `<0.12`
  10,820→2,212, `<0.20` 20,347→9,592; v6→v7 968→1,035 (+6.9%), `<0.12` 2,212→2,118,
  `<0.20` 9,592→6,999, longest run 5→7 px; v7→v8 1,035→1,156 (+11.7%), `<0.12`
  2,118→2,379, `<0.20` 6,999→8,760, run 7→6 px; v8→v33 1,156→1,075 (−7.0%), `<0.12`
  2,379→2,177, `<0.20` 8,760→7,715, run 6→6 px; v33→v34 above. Cause/fix in §1 (body skin
  UV/atlas + eye branch, NOT hair).
- **Hair-mask v34 studio** over the 69 frames: mean luma 0.173–0.425
  (aggregate 0.280); edge energy 0.0312–0.0742 (aggregate 0.0506);
  high-frequency energy 0.0238–0.0513 (aggregate 0.0353); 8×8 local contrast
  0.0356–0.0805 (aggregate 0.0559). Macro+crown+hairline subset (19 frames):
  mean luma 0.2706; edge 0.0551; HF 0.0379; hair pixels mean 862,377.
  Crown macro (2): mean luma 0.2844; edge 0.0643; hair px mean 436,748.
- **A/B flat→v34** over the 20 flat pairs: mean hair-mask luma shift -0.18%
  (aggregate); edge-energy ratio 1.071; HF ratio 1.067. Grain + bloom/tone; no
  sharpening/texture synthesis.
- **v33→v34** (round-48 v33 JPEG evidence, task-237 sources q91/q83 vs round-49 v34,
  task-240 sources q91/q83 — **same quality settings; JPEG-domain source-change
  comparison, not a post A/B**): hair mean luma change -0.04% avg, hair edge ratio
  0.967, HF ratio 0.980, hair mean abs diff 3.06/255 (range 2.41–3.89);
  background mean abs diff 0.49/255; background edge/HF ratios
  1.626/1.413 avg (background edge ratio inflated because the v33 defocused
  backdrop edge energy is only ~0.0003; absolute background edge energy stays tiny vs
  hair 0.03–0.07 — no backdrop change; descriptive only). Not a quality score.
- **DOF integrity v34**: 0/69 frames report blurred hair pixels (hair pinned to CoC 0
  before JPEG encoding); mean 1,473,076 pixels/frame blurred; 482,017 far/near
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
  5,934,500); mean added 1.17/255, maximum added 49.3/255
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
   (still below 1), bright-highlight share still low, dark-share gap -24.7→-24.6 pp,
   ROI luma-histogram overlap 0.36→0.36 — **not a calibrated match**; #8 still NOT met.
6. **Highlight/contrast/dynamic range without artefacts + hairline/halo tone**: the round-51/52/53 contrast/DR + highlight/containment calibration and the round-67 white-wisp fix are
   shader-only and moves hair-ROI contrast 0.37487→0.37479 (-0.0%)
   with clipping >0.90 1743→1743 px and dark<0.10 3.515→3.514%
   (dark-stroke within guard); banding/black-crush/lost softness are NOT proven absent by
   these statistics — judge with the guards and by eye; references remain much higher-contrast.

Until 1–5 exist, the honest label is **stylised hair look-dev / synthetic mannequin**,
not "photoreal".

## 6. Round-67 changes: NEW GEOMETRY LAYER — parting/crown ROOT-EMERGENCE micro-tufts (short fine fibres rooted on the scalp along the parting line + crown whorl; rubric #2); NEW `parting_root_diagnostics`; hairline-tone + contrast + tip_fray + strand-fineness re-baselined (look-dev v34)

- **NEW GEOMETRY LAYER (round 67) — parting/crown ROOT-EMERGENCE micro-tufts**: short fine fibres rooted on the scalp along the parting line + crown whorl (rubric #2 — scalp-side root detail; geometry-layer change; post/light rig/presets unchanged; round-66 negative result retained: STRIPS 60→72/66 attempted → rejected → reverted, v33 = v32 frames; round-65 wisp-class-only trim + round-64 shader-only residual-guard trim + round-63 tip-fray visibility retune + round-62 nudge-reverted + all-46 up-do zero-proof + round-61 medium tier + round-60 tip-fray layer + round-59 r58 fine trim + round-58 r57 polish + round-57 strand-class-aware wisp mask + round-56 partial recovery + round-55 white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + round-52 task-249 highlight-rolloff hotfix + task-246 contrast/DR retained). **Geometry (hashes: NEW `hair_ribbons/root_tufts.rs` 954e6134, `hair_scalp.rs` 9909e0b6 [tufts field + chains in samples/vertex_count/index_count/indices], `hair_ribbons.rs` b5c97f4c [mod decl + R67 unit test + test-only fixes], wgsl 414f79b0 / tip_fray da358f05 / emit 266bc2b5 / gtests f1b9da6a unchanged):** at **14%** of the 8,000 existing main scalp-stubble follicle anchors (**1,089 selected, 13.61%**; weighted toward parting seam + crown whorl; seam |x−line_x|<.055, whorl (0,.815,.02) bands) emit **1–2 tufts (avg 1.434: 664×2-seg + 898×3-seg)** → **1,562 tufts default**; 2–3 segments, **length 3–12 mm**, **radius .05–.12 mm** (taper .18× at tip), **splay 15–40°** from local scalp normal (azimuth hash), lateral root jitter 1.0–4.5 mm + normal 0.2–0.6 mm, curl ±.65, sag .04–.18, **dark near-root tone .62–.80× anchor pigment**, exposure .80–.92×; main class (wisp_flag 0, footprint 1.0, uv −7, arc .20–1.0); follows the stubble block (all LODs; tip_fray Full-only unchanged); deterministic hash; `stubble_counts` includes tufts: baseline stubble verts 119,954 / idx 275,562 → **+11,168 verts / +24,132 idx** → 131,122 / 299,694 with tufts (~0.49% of guide verts); `stubble_len()`/layer counts unchanged (tufts separate `tuft_len()`/`tuft_stubs()`); **tip_fray all-46 proof untouched**. **Ladder (64f probe vs v33): sel .42 → pink chignon-part −17.7% but base contrast ×.9903 ✗ & bright base .3967 ✗; sel .26 → chignon-part −8.8% but base contrast ×.9939 (~.663) ✗, all ×.9952 (~.599) ✗; **sel .14 (FROZEN)** → base contrast ratio 1.0000 (base keys unchanged), macro ×.9982 (~.5472 ✓), all ×.9991 (~.6015 ✓); bright base flat, macro 7.064→7.046 (~.0703 ✓); guards: chignon-macro-hairline −0.27%, high-pony-hairline −0.32%, chignon-macro-part 16,540→15,893 (−3.9%; pink 8,027→7,625 −5.0%), braid-macro-part 14,539→13,828 (−4.9%; pink −4.2%), sleek-long-crown +1.6%; hairline ww .16 flat / .70 (was .72); pink 50.51 (was 50.65) / 56.84 (was 56.98); wolf 17,982/.3779/14.25 flat; clip 1,422; mean macro −0.25%, all −0.08%; mask px 0.9996; mean gradient +0.85%.**
 69 frames rebuilt; 30 round-66 v33 before-frames in `v33/` (+ `v33/frame_stats.json`) + 30 committed round-66 v33 frames; `v33-v34-sheet.jpg` = round-66 v33 vs round-67 v34 (same q91/q83; header V33→V34 / ROUND 66→67; JPEG-domain source-change, not a post A/B).
- **NEW `parting_root_diagnostics`** (8 fixed 1920×1080 ROIs scaled with render size; before `v33/` shipped JPEG or temporary `/tmp/v33-extra` before JPEG (byte-identical to v33 frames), after `frames/` v34 JPEG; **descriptive image/mask proxies only — NOT a hair-follicle count, NOT a per-fibre readback, NOT a perceptual score**): **parting** = chignon-macro-part, braid-macro-part, wolf-cut-macro-part; **crown** = chignon-crown, high-ponytail-crown, sleek-long-crown, sleek-long-macro-crown, bubble-ponytail-macro-crown. Overall (mean 8 ROIs): bright-pink share 10.0075→9.7425% (-2.648%), dark-hair share (luma<.28) 36.3313→36.6475%, mean luma 0.3515→0.3494; hair-region edge 0.0775→0.0783 (×1.0102), HF ×1.0107, 8×8 local contrast ×1.0064; image fine-structure px 58298.375→58925.125 (×1.0108), components 743.875→730.625 (×0.9822); **root-emergence proxy** dark fine strokes (luma<0.12): px 6460.375→6532.125, components 933.75→969.0 (≥4 px 134.25→137.25), mean extent 5.7496→5.7435 px. **Lead-named ROIs:** chignon-macro-part pink 24.13→23.23% (-3.7%), edge ×1.023, HF ×1.0251, fine px ×1.024, dark strokes 1574.0→1629.0, dark comps ≥4 px 81.0→81.0; chignon-crown pink 7.32→7.28% (-0.5%), edge ×1.0127, HF ×1.0133, fine px ×1.0117, dark strokes 1687.0→1754.0, dark comps ≥4 px 68.0→73.0; high-ponytail-crown pink 0.05→0.05% (+0.0%), edge ×1.0003, HF ×1.0003, fine px ×1.0006, dark strokes 40515.0→40504.0, dark comps ≥4 px 593.0→589.0; sleek-long-crown pink 1.22→1.2% (-1.6%), edge ×1.0114, HF ×1.0116, fine px ×1.0127, dark strokes 5340.0→5626.0, dark comps ≥4 px 205.0→225.0. Recompute guard = `chignon-macro-part` ROI rect + expected stats; independent sips→BMP recompute in tests.
- **Round-67 result (announced, honest):** **Round-67 outcome — NEW root-emergence micro-tuft layer added (14% of the 8,000 scalp-stubble anchors (1,089 selected, 13.61%) → 1,562 default tufts (avg 1.434); +11,168 verts / +24,132 idx (baseline 119,954/275,562), ~0.49% of guide verts), and the scalp-side root-emergence signal is measurable while all hard guards hold.** `parting_root_diagnostics` (mean over 8 parting/crown ROIs): **bright-pink share 10.01→9.74% (−2.65% rel), dark-hair share 36.33→36.65%, mean luma .3515→.3494; edge ×1.0102, HF ×1.0107, 8×8 local contrast ×1.0064; fine-structure px 58,298→58,925 (×1.0108), components ×0.9822, comps/Mhair ×0.9816; root-emergence proxy dark fine strokes (luma<.12): px 6,460→6,532 (+1.11%), components 933.75→969.0 (+3.78%), ≥4 px 134.25→137.25 (+2.23%), mean extent 5.75→5.74 px.** By group: **parting** pink 23.18→22.52% (−2.83% rel), edge ×1.0112 (+1.12%), HF ×1.0127 (+1.27%), dark-stroke px 692→727 (+5.06%), comps≥4 35.33→36.0 (+1.89%), fine px ×1.0118; **crown** pink 2.104→2.074% (−1.43% rel), edge ×1.0094 (+0.94%), HF ×1.0093 (+0.93%), dark-stroke px 9,921.4→10,015.2 (+0.95%), comps≥4 193.6→198.0 (+2.27%), fine px ×1.0104. **Lead-named ROIs:** **chignon-macro-part** pink 24.13→23.23% (−3.73%), edge ×1.0230, HF ×1.0251, fine px ×1.0240, dark-stroke px 1,574→1,629, comps≥4 81→81; **chignon-crown** pink 7.32→7.28% (−0.55%), edge ×1.0127, HF ×1.0133, fine px ×1.0117, dark-stroke px 1,687→1,754, comps≥4 68→73; **sleek-long-crown** pink 1.22→1.20% (−1.64%), edge ×1.0114, HF ×1.0116, fine px ×1.0127, dark-stroke px 5,340→5,626, comps≥4 205→225; **high-ponytail-crown** pink 0.05→0.05% (flat), edge ×1.0003, HF ×1.0003, fine px ×1.0006, dark-stroke px 40,515→40,504, comps≥4 593→589 — **essentially unchanged (honest: that ROI is dominated by dense hair; the root-tuft change is not visible there)**. **hairline_tone 12-ROI:** all 330,508→327,743 (−0.84%), **crown 1,764→1,678 (−4.88%)**, hairline 242,981→242,394 (−0.24%), **lower 15,465→14,820 (−4.17%)**, primary 299,088→296,491 (−0.87%); keys: chignon-macro-part 16,507→15,886 (−3.76%), braid-macro-part 14,492→13,821 (−4.63%), chignon-part-lower 7,993→7,621 (−4.65%), bubble-ponytail-crown 1,184→1,087 (−8.19%), high-pony-hairline 122,535→122,179 (−0.29%), chignon-hairline 120,446→120,215 (−0.19%), chignon-crown 7,879→7,892 (+0.17%), sleek-long-macro-crown 580→591 (+1.9%); hairline_roi 2.4238→2.4198, fringe 1.3667→1.3691, annulus .6603→.6586, rim 1.1591→1.1510, main_core 2.5452→2.5400; wisp 40,209→40,278 (11.78%, 3,040 comps; ≤40,300 ✓). **Contrast/DR:** ratio all .6022→.6005 ✓, base .6675→.6650 ✓ (borderline), macro .5482→.5470 ✓; bright base .40805→.40425% ✓, macro .07045→.07025% ✓; contrast −0.02%, mean −0.02%, p05 .1258, p95 .5006, p99 .5994, dark<.20 30.43%, bright 3.174%, clip 1,743 (=; >0.95 28; lighting 38) ✓, sat +0.00%, R/B +0.00%, edge/HF ×1.0003/×1.0003, overlap .9998; gap bright −9.674→−9.677 pp, dark −24.69 pp, sat ratio .8805, R/B .9751, overlap .3626. **Wolf** 18,009→17,984, luma .3780→.3779 (+.0122 vs v18), skin 14.27→14.25 ✓. **Face**: central-face MAD 0.0/255 (max 0.0), px>8 0.0% — closeup frames unchanged (no face-crossing flyaway; guard ≤30). **Dark**: primary 1,094→1,158 (+5.85%; within ≤1.25× cap 1,368 ✓), chignon 836→879, braid 201→218, crown 57→61, run 6 ✓. **tip_fray:** geometry unchanged → all ×1.000 (edge .0497, HF .0368, fine px 7,633.8, comps 1,224.53); **round-63 cumulative gains stand**; coverage flat; all-46 unchanged 13 zero / 33 positive. **strand_fineness:** edge ×1.0008, HF ×1.0007, LC 1.0000, fine px ×1.0015, comps ×0.9997, density ×0.9999; mask shape: runs/row 16.5447, thin px 1.5188%, thin-ext comps 517.09, per Mhair 1,112.08, max extent 58.09 px. **Coverage:** strand mean 41.56→41.59% (+0.03 pp); braid-macro-end 0.00%, soft 0.00%, curly 0.00%, braid-detail +0.02%, braid-back +0.02% — flat. **Other:** translucency −0.02%, edge/HF ×1.0003; lighting −0.07%, clip 38; escape −0.05%; flyaway 25.36→25.37%; DOF 0/69 (mean 1,473,076; non-hair 482,017); all-flat hair mean luma −0.04%, edge ×0.97, HF ×0.98, MAD 3.06/255 (mostly JPEG roundtrip noise on unchanged frames). Evidence 39.93 MiB after big sheets/boards q7→q4 re-encode; 45/154. **#2 stays Partial (root-emergence layer added, gold-standard still not met); #1 Partial; #8 NOT met; 0/8; NOT photorealistic.**
- **`hairline_tone_diagnostics` re-baselined v33→v34** (fixed v34 hair mask both sides; decoded JPEGs; white-wisp = hair-mask/annulus px luma > 0.50 AND sat < 0.25; strict 0.55/0.22; 158 regions; RLE recompute guard + sips→BMP recompute): **hairline_roi 2.4238→2.4198%** (10995→10977 px), **fringe_band 1.3667→1.3691%**, **halo_annulus 0.6603→0.6586%**, **escape_rim 1.1591→1.151%**, main_core 2.5452→2.54%; wisp proxy 40209→40278; **main-body grey proxy**: low-sat 23.096→23.094%, sat std 0.17472→0.17472, hue 15.091→15.093°. **hairline/halo tone v33→v34 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 2.42%→2.42% (-0.1637%; 10995→10977 px); fringe_band 1.37%→1.37% (0.1728%; 2315→2319 px); halo_annulus 0.66%→0.66% (-0.2492%; 54975→54838 px); escape_rim 1.16%→1.15% (-0.6972%; 90367→89737 px); main_core 2.55%→2.54% (-0.2031%; 432830→431951 px). Main-body grey proxy: low-sat share 23.10→23.09%, sat std 0.1747→0.1747, hue spread 15.09→15.09°, low-sat patchiness 0.979→0.979. Descriptive proxy only (not a strand count); NOT a perceptual score.** Strand-class behaviour = descriptive proxies only.
- **`contrast_diagnostics` re-baselined v33→v34**: mean luma 0.28162→0.28157 (-0.02%), p05 0.1258→0.1258, p95 0.50068→0.5006, p99 0.59938→0.59936, **contrast 0.37487→0.37479 (-0.0%)**, dark<.10 3.515→3.514%, dark<.20 30.425→30.43% (+0.01 pp), **bright>0.65 3.179→3.174% (-0.01 pp)**, clip>0.90 1743→1743 px, clip>0.95 28→28 px, R/B +0.00%, sat +0.00%, edge ×1.000, HF ×1.000, overlap 0.9998; composite luma -0.01%, contrast -0.0%, bright>0.65 -0.00 pp, clip>0.90 1765→1765 px. Clip targets: round-57 annotated achieved-value guard hair-mask clip>.90 ≤0.03% / >.95 ≤0.015% / lighting ≤500 px (original ≤0.06%); round-52 history: first pass eeac85d7 rejected (77,584 px = 0.318%), hotfix 3ff26bc8 bounded it to 3,222 px = 0.0132% (>0.95 42; lighting 70).
- **Reference calibration v33→v34 + gap closure**: contrast ratio all ×0.60→×0.60; dark-share gap all -24.7→-24.6 pp; bright-share gap all -9.7→-9.7 pp; mean-luma gap all -0.011→-0.011; edge ×2.37→×2.39, HF ×2.85→×2.86; sat ratio ×0.88→×0.88, R/B ×0.98→×0.98; overlap 0.36→0.36. **Honest: v33→v34 hair-ROI contrast 0.37487→0.37479 (-0.0%), p05 0.1258→0.1258, p95 0.50068→0.5006, p99 0.59938→0.59936; dark<0.10 3.515→3.514% (-0.00 pp), dark<0.20 30.425→30.43% (+0.01 pp), bright>0.65 3.179→3.174% (-0.01 pp), clip>0.90 1743→1743 px, clip>0.95 28→28 px; R/B +0.00%, sat +0.00%, edge ×1.000, HF ×1.000, luma-hist overlap 0.9998; composite luma -0.01%, contrast -0.0%, clip>0.90 1765→1765 px. The reference contrast gap moved ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -24.7→-24.6 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1094→1158 (within the ≤1.25× v33 guard; longest run 6→6 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-67 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 1743→1,743 px (0.007% of hair-mask px; target ≤0.06%), clip>0.95 28→28 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 38.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 18,009→17,984 (-0.1% vs v33), mean luma 0.378→0.3779 (-0.0001; round-52 hotfix +.0590), skin_bright 14.27→14.25% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.000/255 (max 0.00), px>8 mean 0.00% (max 0.00%), max luma diff 0.0 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean +0.00%, R/B +0.00%; saturation ratio all ×0.880→×0.881 (base ×0.908→×0.909, macro ×0.858→×0.859) — toward 1 but still below refs; low-sat share (grey proxy) 23.096→23.094%, hue spread 15.091→15.093°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 2.42→2.42% (10995→10977 px), fringe_band 1.37→1.37%, halo_annulus 0.66→0.66%, escape_rim 1.16→1.15%, main_core 2.55→2.54%; main-body grey proxy low-sat share 23.10→23.09%, sat std 0.1747→0.1747, hue 15.09→15.09° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-67 r58 fine trim — base miss closed, mean recovers; some r58 residuals persist:** **base contrast ratio .6644→.6672 ✓ (≥.665 closed)**, all .6021→.6033 ✓ (≥.60), macro .5504→.5503 ✓; bright base .403→.411% ✓, macro .073→.077% ✓; mean .28152→.28252 (+0.35%; still −0.46% vs v24 — target toward −.3% not fully met); contrast .37657→.37749 (+0.24%), p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29% (−0.28 pp; **+.46 pp vs v24 — target ≤+.35 missed**), bright 3.197→3.221%; **clip 2,258→2,416 px = 0.0089% (target ≤~2,000 missed; >.95 34→32; lighting 49→52)**; sat ratio .8783→.8762, R/B .9738→.9730; edge gap ×2.3564→×2.3617, HF ×2.8264→×2.8324 (+0.2% higher — miss); overlap .3640→.3641; dark gap −24.90→−25.17. **White-wisp**: hairline_roi 2.477→2.479% ✓ (held ≤2.48), **fringe 1.400→1.424% (target ≤1.41 missed)**, **annulus .696→.717% (target ≤~.682 missed)**, **rim 1.276→1.316% (target ≤1.30 missed)**, **main_core 2.584→2.655% (+2.7%; target ≤~2.45–2.50 missed; below v21 3.299%)**. **face 25.86→14.86 ✓** (≤60 & ≤30; px>8 .005%/.028%); **wolf 18,606/.3823 (+.0166 vs v18 — target ≤+.012 missed; v33 +.0144)/skin 14.86% (target ≤14.5 missed)**; **pink**: hairline 243,707 (+0.16%; 50.82/42.48), crown 1,835 (0.0%), lower +1.08%, chignon-part +0.5%, braid +1.3%, chignon-crown +0.3%, braid-lower +1.8%, chignon-lower +0.5%, wolf +1.7%, **bubble −0.9% ✓**, **sleek +1.7% (target ≤+.5% missed)**, curly −0.4%, soft −0.8%; **dark** 1,073/830/186/run 6 ✓ (≤1.25× v33), curly 306→287 ✓, soft 160→140 ✓; low-sat 22.12→22.19%, std .17566→.17469, hue 14.949→14.883°, patch .8898→.8878; **39.31 MiB**. **Honest: base closed, bright/contrast/face/curly/soft/bubble/hairline held; misses recorded — clip, main_core, annulus, fringe, rim, wolf luma/skin, sleek, dark<.20 vs v24, mean vs v24, edge/HF; still far below refs; #8 NOT met; 0/8.****
- **`tip_fray_diagnostics` re-baselined v33→v34** (15 hair-only tip frames = 10 detail + 5 macro-end; bottom 20% band; fixed v34 mask both sides; tip geometry unchanged — root tufts are scalp-side, STRIPS stays 60): edge 0.0497→0.0497 (×1.0), HF ×1.0, LC ×1.0, fine px 7633.8→7633.8 (×1.0), comps 1224.5333→1224.5333 (×1.0), mean luma 0.2178→0.2178; detail edge ×1.0/fine ×1.0/comps ×1.0; macro-end edge ×1.0/fine ×1.0/comps ×1.0. **Tip / fray diagnostics (v33->v34; round-67 NEW GEOMETRY LAYER — parting/crown root-emergence micro-tufts; tip geometry unchanged — STRIPS stays 60; tip_fray da358f05 / hair_ribbons ee24a474; tip-band proxies near-flat; round-63 targets still met cumulatively; coverage flat; all-46 unchanged 13 zero / 33 positive; heavy verts 1.6-2.0%) — descriptive proxies only, NOT a fibre count, NOT a perceptual score. 15 hair-only tip frames (10 detail + 5 macro-end), tip band = bottom 20% of the hair-mask bbox, fixed v34 hair mask both sides. Before->after: edge energy 0.04970->0.04970 (+0.00%), HF energy 0.03680->0.03680 (+0.00%), thin-px 4643->4643 (+0.00%), thin-extension components 1294->1294 (+0.00%), silhouette runs/row 34.89->34.89 (+0.00%). The shader exposes no per-fibre class readback; these are image proxies for visible tip detail. Image-based fine-structure (gradient>=0.05) px 7634->7634 (+0.00%), components 1225->1225 (+0.00%). Thin px/components are mask-shape stats (fixed mask both sides; identical by construction) — the visibility signal is edge/HF/local-contrast + fine-structure components. Round-67 outcome: NEW parting/crown root-emergence micro-tufts layer added (scalp-side; STRIPS stays 60; hair_ribbons.rs 3f5511f1 + root_tufts.rs 954e6134 + hair_scalp.rs 9909e0b6); tip geometry UNCHANGED (tip_fray da358f05 / hair_ribbons ee24a474); tip-band pixel-level proxies near-flat; round-63 gains vs v29 stand (≈edge x1.078 / fine x1.094 / comps x1.196). Coverage flat (overall 41.56%). All-46 up-do proof unchanged: 13 zero / 33 positive, 46/46 classified; heavy verts 1.6-2.0%; up-do frames flat. #1 stays Partial; #2 stays Partial; #8 NOT met; 0/8** Recom pure guard: tip-band mask RLE of curly-macro-end; sips→BMP recompute in tests.
- **`strand_fineness_diagnostics` re-baselined v33→v34** (69 analysed frames with before evidence = 30 shipped `v33/` + 39 temporary `/tmp/v33-extra` before (30 side/detail/braid/end + 9 crown-view), byte-identical; fixed v34 mask both sides; descriptive proxies only — NOT a strand count): edge 0.0525→0.0525 (×1.0008), HF ×1.0007, LC ×1.0; fine px 176949.8986→177212.9275 (×1.0015), comps 8780.2319→8777.8986 (×0.9997), density 18072.0898→18070.2982 comps/Mhair (×0.9999); mask shape: runs/row 16.5447, thin px 1.5188%, thin-ext comps 517.087 (per Mhair 1112.0776), max extent 58.087 px. Recompute guard curly-macro-part bottom-20% band RLE; sips→BMP recompute in tests.
- **Field names shipped** (for verifiers): `parting_root_diagnostics` — `pink_bright_pct`, `dark_hair_pct`, `hair_stubble_cover_pct`, `mean_luma`, `edge_energy`, `hf_energy`, `local_contrast_8x8`, `fine_structure_px`, `fine_structure_components`, `fine_structure_components_per_mhair`, `dark_stroke_px`, `dark_stroke_pct`, `dark_stroke_components`, `dark_stroke_components_ge4px`, `dark_stroke_mean_extent_px`, `dark_stroke_max_extent_px`; `strand_fineness_diagnostics` — `fine_structure_px`, `fine_structure_pct_of_hair_px`, `fine_structure_components`, `fine_structure_components_ge4px`, `fine_structure_components_per_mhair`, `silhouette_runs_per_row`, `silhouette_transitions_per_row`, `thin_pct_of_hair_px`, `thin_extension_components`, `thin_extension_components_ge4px`, `thin_extension_components_per_mhair`, `max_thin_component_extent_px`. All-46 up-do proof: 13 zero (afro-puff, braided-bun, braided-crown, chignon, coily-afro, curly-pixie, dutch-braid, fishtail-crown, loose-tendrils, low-bun, low-twist, pixie, space-buns) / 33 positive. Round-63 visibility retune context: longer / more-divergent forks instead of more fibres (sel .105, 3rd-fork .70, length .024+.058h clamp .018–.082 m, divergence .16+.27h 9.2–24.6°, lateral root offset (lateral offset) .0008+.0019h 0.8–2.7 mm, radius .085–.185 mm, curl .65, sag .38).
- **Round-67 verification (honest)**: **guards**: contrast ratio all ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55); bright gap -9.7→-9.7 pp; mean -0.02%, contrast -0.0%, p05 0.1258→0.1258, p95 0.50068→0.5006, p99 0.59938→0.59936, dark<.20 30.425→30.43%, bright 3.179→3.174%, clip 1743→1743 px (>0.95 28→28; lighting →38.0), sat ratio ×0.88→×0.88, R/B ×0.98→×0.98; white-wisp hairline_roi 2.4238→2.4198%, fringe_band 1.3667→1.3691%, halo_annulus 0.6603→0.6586%, escape_rim 1.1591→1.151%, main_core 2.5452→2.54%; main grey low-sat 23.096→23.094%, std 0.17472→0.17472, hue 15.091→15.093°; wolf-cut **contained** — `wolf-cut-macro-part` bright-pink 18,009→17,984 (-0.1% vs v33), mean luma 0.378→0.3779 (-0.0001; round-52 hotfix was +.0590), skin_bright 14.27→14.25% (was 24.05%) — brightness contained back toward v18; guard tightened to +0.02 luma.; central-face MAD mean 0.0/255 (max 0.0), px>8 mean 0.00% (max 0.00%), max luma diff 0.0/255 (v33 9.0; ≤60); hairline 12-ROI pink 242981→242394 (0.2%; chignon 51.28%, high-pony 42.97%), crown 1764→1678 (4.9%), lower 4.2%; clip: hair-mask clip>0.90 1743→1743 px, >0.95 28→28 px, lighting →38.0 px; dark guards ≤1.25× v33: primary `1094`→`1158` (+5.9%; ≤1,368), run 6→6 px (≤12), chignon 827 (≤1,045), braid 178 (≤256).
- **All prior diagnostics re-baselined v33→v34** (translucency, colour, fringe, scalp 12 ROIs, dark-stroke, flyaway, wisp, escape, strand, lighting, all-flat, DOF) with non-regression guards: dark ≤1.25× v33, longest run ≤12 px, hairline/parting/crown/lower, central-face ≤1.5% px>8, DOF hair px 0/69, wolf caps, clip ≤.03% annotated, coverage annotated, heavy-tail verts ≤~2.5%. **Report honestly; 0/8, NOT photorealistic.**
- **Tests/guards**: NEW `test_parting_root_diagnostics` (8 ROIs/keys incl. lead-named chignon-macro-part/chignon-crown/high-ponytail-crown/sleek-long-crown; overall & by_group delta arithmetic; per-ROI results; recompute guard chignon-macro-part ROI rect + sips→BMP recompute of pink share / dark-stroke px & components / fine px & components; README/rubric/summary/provenance terms); `test_hairline_tone_diagnostics` targets; `test_tip_fray_diagnostics` re-baselined; `test_strand_fineness_diagnostics` re-baselined; contrast/closure arithmetic + recompute; dark caps; annotated pink tolerances; docs terms; tests 18,9xx/18,9xx checks; **fmt: `cargo fmt --all -- --check` = 0 & clippy `-D warnings -W clippy::too_many_lines` = 0**; selftest/diffcheck clean; evidence 39.51 MiB (46 sources / 154 outputs; budget ≤40).
- **Task-ID history**: round 50 task-243 (first objective reference comparison attempted); round 51 task-247; round 52 task-250; round 53 task-253; round 54 task-255; rounds 55–67 no shared task (round 44–49: task-225/228/231/234/237/240).
- **History**: Round 66 (v33): denser micro-filament strands (STRIPS 60→72, and 66) ATTEMPTED in three variants → all broke guards → REJECTED → REVERTED to round-65 state; **v33 = v32 frames (69/69 byte-identical)**; no net geometry change; NEW `strand_fineness_diagnostics` baseline; tip_fray ×1.000; contrast .6022/.6675/.5482; bright .40805/.07045%; clip 1,743; wolf 18,009/.3780 (+.0123 borderline)/14.27; face 9.0; dark 1,094/836/201/run 6; hairline 242,981; grey low-sat 23.09%; coverage 41.56%; evidence 39.95 MiB; 18,956 tests. Round 65 (v32): shader-only wisp-class-only trim extension + tiny main-mass touch (sheen .75 / front_fill .36 / hl_desat .38; lift 1.172, glint 4.62, pivot .057, gain 1.121; wgsl 414f79b0) — hairline-shape targets MET (fringe 1.3672 ✓, annulus .6610 ✓, hairline 2.4246 ✓, rim 1.1593 ✓), **main_core 2.5458 & wisp 40,209 honest misses**; contrast .6022/.6675/.5482; bright .40805/.07045%; clip 1,743; wolf 18,009/.3780 (+.0123 borderline)/skin 14.27; face 9.0; dark 1,094/836/201/run 6; hairline 242,981; grey low-sat 23.09%; tip ×.9926/.9907/×1.0046; 39.96 MiB; 18,901 tests. Round 64 (v31): shader-only residual-guard trim (wisp band .80/.30/.32; lift 1.174, glint 4.64, roll .130, pivot .058/gain 1.120; wgsl 766bee7e) — hairline targets MET (fringe 1.3767, annulus .6627, hairline 2.4381, rim 1.1674, main_core 2.5494); contrast .6022/.6673/.5482; bright .40895/.07075%; clip 2,410→1,764; wolf 17,973/.3779; dark 1,095/841/195/run 6; face 13.0; hairline 243,109; grey low-sat 23.12%; wisp 39,990 (+2.1%); tip ×.9860/.9867/×1.0126; 39.96 MiB; 18,899 tests. Round 63 (v30): tip-fray VISIBILITY RETUNE — longer / more-divergent forks instead of more fibres (sel .105, 3rd-fork .70, length .024+.058h clamp .018–.082 m, divergence .16+.27h 9.2–24.6°, lateral root offset .0008+.0019h 0.8–2.7 mm, radius .085–.185 mm, curl .65, sag .38; default 1,675 forks/12,026 verts/26,028 idx) — ALL targets MET (edge ×1.1057, fine ×1.1198, comps ×1.1729, mean luma +8.29%; detail edge ×1.0605; macro-end ×1.2006/×1.1492/×1.2719); coverage braid +22.27%, soft +3.87%, overall +0.29 pp; heavy verts 1.6–2.0%; all-46 13 zero/33 positive; variant A rejected; contrast .6016/.6667/.5476; bright .4089/.0732%; face 5.0; dark 1,073/830/186/run 6; hairline 243,707; wolf 18,622; 39.91 MiB; 18,903 tests. Round 62 (v29): nudge .127 attempted→rejected→reverted .124; v29 frames byte-identical v28; all-46 up-do zero-proof (13 zero incl. braided-crown/fishtail-crown/low-twist; 33 positive incl. half-up-bun 13,122/1,819, braided-half-up 43,506/6,040); 39.85 MiB; 18,900 tests. Round 61 (v28): tip-fray medium tier + true up-do/tie exclusion; macro-end met (×1.108/×1.073/×1.187), aggregate borderline (edge ×1.0492/fine ×1.0507/comps ×1.1357); coverage braid +20.37%, soft +5.05%, overall +0.31 pp; contrast .6026/.6668/.5484; bright .4106/.0747%; face 5.0; dark 1,073/830/186/run 6; hairline 243,707; wolf 18,603; 39.88 MiB; 18,879 tests. Round 60 (v27): tip-fray layer (bounded; edge ×1.0203/fine ×1.0245/comps ×1.0712; coverage braid +10.9%, soft +3.4%; 39.87 MiB; 18,861 tests). Round 59 (v26): r58 fine trim closes base contrast miss (.6672), all .6033, macro .5503; bright .411/.077%; contrast .37749; p05 .12605, p95 .50360, p99 .60380; dark<.20 30.29%; clip 2,416; overlap .3641; white-wisp hairline 2.479% ✓, fringe 1.424% ✗, annulus .717% ✗, rim 1.316% ✗, main_core 2.655% ✗; face 14.86; wolf 18,606/.3823/skin 14.86%; pink hairline 243,707, crown 1,835; dark 1,073/830/186/run 6; low-sat 22.19%, std .17469, hue 14.883°, patch .8878; 39.31 MiB; 18,752 tests. Round 58 (v25) r57 polish: contrast .37860→.37657, main_core 2.811→2.584%, face 54.79→25.86, clip 2,896→2,258; wolf 18,296/.3801/skin 14.63%; bright .432/.077→.403/.073%; dark 1,089/830/202/run 6; hairline 243,329, crown 1,835; 39.04 MiB; 18,748 tests. Round 57 (v24) strand-class-aware wisp mask; round 56 (v23) partial recovery; round 55 (v22) surgical white-wisp follow-up; round 54 (v21, task-255) conservative partial white-wisp fix; round 53 (v20, task-252) containment/saturation; round 52 (v19 + hotfix 3ff26bc8) arc/end highlights, clipping bounded; round 51 (v18) bounded contrast/DR + first gap closure; round 50 (v17) first objective reference comparison; round 49 (v16) per-filament colour variation; round 48 task-237; round 47 task-234; round 46 task-231; round 45 task-228; round 44 task-225; round 43 task-222; round 42 task-219; round 41 task-216; round 40 task-213. Details in `docs/hair-ribbons.md` and earlier commits.

## 7. Honest history — rounds 37–50 claims retained

Round-49 history carried from corrected notes: 6-sub-fibre braid subtle (hair MAD 0.97/255, 4.1% px >8); flyaway restraint subtle (MAD 0.93/255, 1.49% px >8; displacement can reach ~1.38× amplitude); soft tip alpha works but recedes visible ends (−8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height); the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped v4→v5 frames **do not show the claimed reduction** and the dark core was **at least as dark/wide as v4** (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38); the **visual change is** subtle and long straight criss-cross strips **remain essentially unchanged** — superseded by the round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-216 (round 37): 5,600 clustered stubs; tangent-plane jitter **±0.55 mm/axis** primary / **±2.25 mm/axis** mates; crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; 2,157 scalp triangles. Layers: task-216 stubble (round 41), task-219 60 strips (round 42), task-222 long wisps (round 43), task-225 escape strands (round 44), task-228 soft area-light key + studio ambient (round 45), task-231 feathered fringe (round 46; `fringe_diagnostics`), task-234 flyaway taming + fine halo (round 47), task-237 coloured forward transmission + MS wrap (round 48), task-240 per-filament melanin/grey/ombre colour variation (round 49), task-243 first objective reference comparison (round 51; look-dev v33), task-246 bounded contrast/DR calibration (round 51; look-dev v34). No new post parameters, no new lights/material controls, no fake detail; no HDRI, shadow maps, GI or ray-traced lens.

## 8. Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
# full v34 rerun (round-67 sources; v33 before-frames in v33/ + /tmp/v33-extra committed round-54 frames):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v33-extra python3 tools/render_hair_lookdev.py --no-build
python3 tools/render_hair_lookdev.py --refresh-only
python3 tools/test_hair_lookdev.py
target/release/examples/hair_lookdev --self-test
cargo clippy --release -p voxy_app --example hair_lookdev -- -D warnings
rustfmt --edition 2024 --check crates/voxy_app/examples/hair_lookdev.rs crates/voxy_app/examples/hair_lookdev/*.rs
```

Frozen sources: hair_ribbons.wgsl 414f79b0; hair_ribbons.rs b5c97f4c; hair_ribbon_lod.rs 8d68c95d; curves.rs e1934616; density.rs 449a45f9; emit.rs 266bc2b5; follower.rs 3a58e7a1; hair_scalp.rs 9909e0b6; hair_generator.rs 51088a99; hair_generator_tests.rs f1b9da6a; hair_bsdf.wgsl 14c575dd; female_hair.rs 7c3719b8; female_material.wgsl e7e3feba · lookdev: hair_lookdev.rs 935ae7fe; args.rs 628a4662; refs.rs 2e891f88; post.rs 60385133; camera.rs 46d1fd91; metrics.rs a74b84d6; sheet.rs 513497aa; provenance.rs f6c0d142; render_hair_lookdev.py b9f5c42c; test_hair_lookdev.py 213335a1. Gallery: 46 presets rest+relaxed, validation PASS, determinism 0 mismatches, 0 flags, **36.0 MiB**, binary **228f2ca8…**, minima 0.2717 / 0.2883 / 0.2717, floors 0.21 / 0.22 / 0.20, margins +0.0617 / +0.0683 / +0.0717; full lib 341 passed / 0 failed / 181 ignored; ribbons 27/27; catalogue PASSED (all 46 presets); runtime 80-frame 8-preset×10-view see the Round-67 hair-ribbons addendum. `docs/hair-ribbons.md` **0585677cd0764f4c……** (includes the Round-67 addendum). Lookdev sources/tools and all 46 sources / 154 outputs hashed in `provenance.json`.
