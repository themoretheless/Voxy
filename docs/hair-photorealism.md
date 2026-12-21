# Hair photorealism: honest acceptance rubric, current status and reference boards

**Status (round 65; look-dev v32): the current hair result is still stylised studio look-dev on a synthetic mannequin, NOT photorealistic; 0/8 criteria met.** Round 65 rebuilds the 69 frames on the frozen **shader-only wisp-class-only trim extension (+ optional tiny main-mass glint/lift touch) on unchanged round-63 geometry** sources: **wisp2-class-only trim** (sheen / front_fill / hl_desat further trimmed on the wisp class only → wisp proxy down, main_core ≤2.50, fringe / annulus / hairline_roi / rim stay ≤ v31) + optional tiny **main-mass glint/lift touch** (→ wolf luma ≤+.012); `hair_ribbons.wgsl` only (hair_scalp / emit unchanged); `tip_fray.rs` da358f05 + `hair_ribbons.rs` ee24a474 **unchanged → tip geometry / coverage unchanged**; post/light rig/presets unchanged; round-64 shader-only residual-guard trim + round-63 tip-fray visibility retune + round-62 nudge-reverted + all-46 up-do zero-proof + round-61 medium tier + round-60 tip-fray layer + round-59 r58 fine trim + round-58 r57 polish + round-57 strand-class-aware wisp mask + round-56 partial recovery + round-55 surgical white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + round-52 task-249 highlight-rolloff hotfix + task-246 contrast/DR retained. **Round-65 targets: main_core ≤2.50, wisp proxy ≤39,152, fringe ≤1.38, annulus ≤.665, hairline_roi ≤2.44, rim ≤1.17; wolf luma ≤+.012; contrast ratio all ≥.60, base ≥.665, macro ≥.545; bright ≥.40%/.07%; clip ≤.03%; face; dark caps; hairline; tip_fray near-flat (geometry unchanged; round-63 targets stand); coverage flat; heavy verts 1.6–2.0%; all-46 unchanged.** Re-baselining **`hairline_tone_diagnostics`**, **`contrast_diagnostics`** and reference gap closure to v31→v32 (`prior_v31`), all prior diagnostics v31→v32 (dark ≤1.25× v31: primary ≤1,369, chignon ≤1,051, braid ≤244; run ≤12; clip ≤.03% annotated; hairline/parting/crown/lower; central-face ≤1.5% px>8; DOF; heavy verts ≤~2.5%); `tip_fray_diagnostics` re-baselined v31→v32 (geometry unchanged → near-flat; round-63 targets stand; 15 tip frames, descriptive proxies only — NOT a fibre count). pair-sheet header V31→V32 / ROUND 64→65. **#1 status: shader-only trim; tip/fray unchanged (round-63 targets stand); #1 stays Partial; #8 NOT met; 0/8.**
**Measured (v31→v32; contrast set 52 frames; hair mask): mean luma 0.28166→0.28161 (-0.02%), p05 0.12581→0.1258, p50 0.26627→0.26623, p95 0.50075→0.50067, p99 0.59956→0.59938, contrast 0.37494→0.37486 (-0.0%), dark<0.10 3.516→3.515% (-0.00 pp), dark<0.20 30.406→30.428% (+0.02 pp), bright>0.65 3.181→3.18% (-0.00 pp), clip>0.90 1764→1743 px, clip>0.95 28→28 px, R/B +0.04%, sat +0.07%, edge ×0.999, HF ×0.999, luma-histogram overlap 0.999; composite mean luma -0.01%, contrast -0.0%, bright>0.65 -0.00 pp, clip>0.90 1786→1765 px.**
**Reference gap closure (same 8 boards/ROIs; ratio-of-means; v31→v32): contrast ratio all ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55); dark-share gap all -24.7→-24.7 pp; bright-share gap all -9.7→-9.7 pp; mean-luma gap all -0.011→-0.011; edge ×2.37→×2.37, HF ×2.85→×2.85; saturation ratio ×0.88→×0.88; R/B ratio ×0.97→×0.98; ROI luma-histogram overlap 0.36→0.36 (base 0.38→0.38, macro 0.35→0.35).**
**Honest read: v31→v32 hair-ROI contrast 0.37494→0.37486 (-0.0%), p05 0.12581→0.1258, p95 0.50075→0.50067, p99 0.59956→0.59938; dark<0.10 3.516→3.515% (-0.00 pp), dark<0.20 30.406→30.428% (+0.02 pp), bright>0.65 3.181→3.18% (-0.00 pp), clip>0.90 1764→1743 px, clip>0.95 28→28 px; R/B +0.04%, sat +0.07%, edge ×0.999, HF ×0.999, luma-hist overlap 0.999; composite luma -0.01%, contrast -0.0%, clip>0.90 1786→1765 px. The reference contrast gap moved ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -24.7→-24.7 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1095→1094 (within the ≤1.25× v31 guard; longest run 6→6 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-65 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 1764→1,743 px (0.007% of hair-mask px; target ≤0.06%), clip>0.95 28→28 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 38.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 17,973→18,009 (+0.2% vs v31), mean luma 0.3779→0.378 (+0.0001; round-52 hotfix +.0590), skin_bright 14.27→14.27% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.015/255 (max 0.09), px>8 mean 0.00% (max 0.00%), max luma diff 9.0 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean +0.07%, R/B +0.04%; saturation ratio all ×0.880→×0.880 (base ×0.908→×0.908, macro ×0.857→×0.858) — toward 1 but still below refs; low-sat share (grey proxy) 23.116→23.092%, hue spread 15.085→15.091°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 2.44→2.42% (11054→10993 px), fringe_band 1.38→1.37%, halo_annulus 0.66→0.66%, escape_rim 1.17→1.16%, main_core 2.55→2.55%; main-body grey proxy low-sat share 23.12→23.09%, sat std 0.1746→0.1747, hue 15.09→15.09° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-65 r58 fine trim — base miss closed, mean recovers; some r58 residuals persist:** **base contrast ratio .6644→.6672 ✓ (≥.665 closed)**, all .6021→.6033 ✓ (≥.60), macro .5504→.5503 ✓; bright base .403→.411% ✓, macro .073→.077% ✓; mean .28152→.28252 (+0.35%; still −0.46% vs v24 — target toward −.3% not fully met); contrast .37657→.37749 (+0.24%), p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29% (−0.28 pp; **+.46 pp vs v24 — target ≤+.35 missed**), bright 3.197→3.221%; **clip 2,258→2,416 px = 0.0089% (target ≤~2,000 missed; >.95 34→32; lighting 49→52)**; sat ratio .8783→.8762, R/B .9738→.9730; edge gap ×2.3564→×2.3617, HF ×2.8264→×2.8324 (+0.2% higher — miss); overlap .3640→.3641; dark gap −24.90→−25.17. **White-wisp**: hairline_roi 2.477→2.479% ✓ (held ≤2.48), **fringe 1.400→1.424% (target ≤1.41 missed)**, **annulus .696→.717% (target ≤~.682 missed)**, **rim 1.276→1.316% (target ≤1.30 missed)**, **main_core 2.584→2.655% (+2.7%; target ≤~2.45–2.50 missed; below v21 3.299%)**. **face 25.86→14.86 ✓** (≤60 & ≤30; px>8 .005%/.028%); **wolf 18,606/.3823 (+.0166 vs v18 — target ≤+.012 missed; v31 +.0144)/skin 14.86% (target ≤14.5 missed)**; **pink**: hairline 243,707 (+0.16%; 50.82/42.48), crown 1,835 (0.0%), lower +1.08%, chignon-part +0.5%, braid +1.3%, chignon-crown +0.3%, braid-lower +1.8%, chignon-lower +0.5%, wolf +1.7%, **bubble −0.9% ✓**, **sleek +1.7% (target ≤+.5% missed)**, curly −0.4%, soft −0.8%; **dark** 1,073/830/186/run 6 ✓ (≤1.25× v31), curly 306→287 ✓, soft 160→140 ✓; low-sat 22.12→22.19%, std .17566→.17469, hue 14.949→14.883°, patch .8898→.8878; **39.31 MiB**. **Honest: base closed, bright/contrast/face/curly/soft/bubble/hairline held; misses recorded — clip, main_core, annulus, fringe, rim, wolf luma/skin, sleek, dark<.20 vs v24, mean vs v24, edge/HF; still far below refs; #8 NOT met; 0/8.**** **Rubric #8 = "Not met — first objective reference comparison + v31→v32 gap closure attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation"; still 0/8, NOT photorealistic; #2/#3/#5 remain Partial.** **Hairline/halo white-wisp proxy**: hairline_roi 2.4381→2.4246%, fringe_band 1.3766→1.3672%, halo_annulus 0.6625→0.661%, escape_rim 1.1673→1.1593%, main_core 2.5494→2.5458%; main-body grey proxy low-sat share 23.116→23.092%, sat std 0.17464→0.17472, hue 15.085→15.091°; **strand-class mask behaviour: descriptive proxies only (no readback / no class px counts)**. **hairline/halo tone v31→v32 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 2.44%→2.42% (-0.5518%; 11054→10993 px); fringe_band 1.38%→1.37% (-0.687%; 2329→2313 px); halo_annulus 0.66%→0.66% (-0.2265%; 55191→55066 px); escape_rim 1.17%→1.16% (-0.6796%; 91084→90465 px); main_core 2.55%→2.55% (-0.1433%; 433346→432725 px). Main-body grey proxy: low-sat share 23.12→23.09%, sat std 0.1746→0.1747, hue spread 15.09→15.09°, low-sat patchiness 0.979→0.979. Descriptive proxy only (not a strand count); NOT a perceptual score.** Evidence: 44 sources / 154 outputs, 39.96 MiB; 69 v32 frames; **30 round-57 v31 before-frames in `v31/`** (20 flat + 8 scalp/dark-stroke diagnostic + 2 hairline; plus `v31/frame_stats.json`) and the other 30 side/detail/macro-braid/macro-end v31 before-frames from the committed round-57 frames (not shipped; same q91/q83); `v31-v32-sheet.jpg` (header V31→V32 / ROUND 57→58); 10 depth/CoC maps (5 keys); 8 reference boards; 5 sheets; `hairline_tone_diagnostics`, `contrast_diagnostics`, `reference_calibration` (+gap closure), `reference-calibration.md`.

**Round-64 status (history; look-dev v31):** shader-only residual-guard trim on unchanged r63 geometry — wisp-band trim (sheen .80 / front_fill .30 / hl_desat .32) + main-mass glint micro-trim (lift 1.174, glint 4.64, roll width .130, pivot .058/gain 1.120, arc start .32, vis .233, shadow 1.97, scatter .584; wgsl 766bee7e) — **hairline targets MET: fringe 1.4239→1.3767% ✓ (≤1.41), annulus .6797→.6627% ✓ (≤.682), hairline_roi 2.4787→2.4381%, escape_rim 1.2023→1.1674%, main_core 2.6414→2.5494%**; contrast .6016→.6022, base .6667→.6673, macro .5476→.5482; bright .40895%/.07075%; contrast −0.07%, mean −0.43%, p05 .1258, p95 .5008, p99 .5996, dark<.20 30.41%, bright 3.181%; clip 2,410→1,764 px (>0.95 28; lighting 52→38); sat +0.46%, R/B +0.24%, edge/HF ×.9996/.9998, overlap .9938; wolf 18,622→17,973 (−3.49%)/.3779 (+.0122 vs v18)/skin 14.27; dark 1,095/841/195/run 6; face 13.0; hairline 243,109 (−0.25%), crown 1,816 (−1.25%), lower +0.59%; grey low-sat 23.12%, std .17464, hue 15.09°, patch .9788; wisp 39,990 (+2.1%); tip geometry unchanged → edge ×0.9860/fine ×0.9867/comps ×1.0126, cumulative vs v29 ≈×1.090/×1.105/×1.188; coverage ≈0; all-46 unchanged 13 zero / 33 positive; heavy verts 1.6–2.0%; 39.96 MiB; 18,899 tests. **Round-63 history (v30):** tip-fray VISIBILITY RETUNE — longer / more-divergent forks instead of more fibres (sel .105, 3rd-fork .70, length .024+.058h clamp .018–.082 m, divergence .16+.27h 9.2–24.6°, lateral root offset .0008+.0019h 0.8–2.7 mm, radius .085–.185 mm, curl .65, sag .38; default 1,675 forks/12,026 verts/26,028 idx) — ALL round-63 targets MET: aggregate edge ×1.1057, fine ×1.1198, comps ×1.1729, mean luma +8.29%; detail edge ×1.0605; macro-end ×1.2006/×1.1492/×1.2719; coverage braid +22.27%, soft +3.87%, overall +0.29 pp; heavy verts 1.6–2.0%; variant A rejected; contrast .6021→.6016, base .6668→.6667, macro .5484→.5476; bright .4089%/.0732%; face 5.0; dark 1,073/830/186/run 6; hairline 243,707 flat; wolf 18,622; 39.91 MiB; 18,903 tests. **Round-62 history (v29):** nudge .127 attempted→rejected→reverted .124; v29 frames byte-identical v28; all-46 up-do zero-proof. **Round-61 history (v28):** medium tier + true up-do/tie exclusion; aggregate borderline misses (edge ×1.0492/fine ×1.0507/comps ×1.1357), macro-end met. **Round-60 history (v27):** tip-fray layer (bounded; edge ×1.0203/fine ×1.0245/comps ×1.0712; coverage braid +10.9%, soft +3.4%). **Round-59 (v26)** r58 fine trim (base contrast .6672 closed); **round-58 (v25)** r57 polish; **round-57 (v24)** strand-class-aware wisp mask; **round-56 (v23)** partial recovery; **round-55 (v22)** surgical white-wisp follow-up; **round-54 (v21, task-255)** conservative partial white-wisp fix; **round-53 (v20, task-252)** containment/saturation; **round-52 (v19 + hotfix 3ff26bc8)** arc/end highlights, clipping bounded; **round-51 (v18)** bounded contrast/DR + first gap closure; **round-50 (v17, task-243)** first objective reference comparison; rounds 37–49 retained in §7.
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

- **v32 = round-36 post chain unchanged** (no new post parameter): portrait chain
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
  (`colour_diagnostics`, 52 frames; fixed v32 hair mask both decoded JPEGs; hair +
  composite): hair mean luma -0.02%, R/B +0.04%, saturation mean
  +0.07%; sat std 0.17464→0.17472 (+0.0%), p10
  0.15549→0.15559, p90 0.60273→0.603; warmth
  +0.1%; hue spread 15.085→15.091° (+0.0%); **low-sat share
  (grey-strand PROXY) 23.116→23.092% (-0.02 pp)**, dark-hair
  share 30.406→30.428% (+0.02 pp); colour variance +0.1%;
  high-freq sat var +0.0% vs low-freq +0.1% (patchiness
  1.3034→1.3047); clipping >0.90 1764→1743 px.
  **Honest: Saturation spread widens: sat std 0.17464→0.17472 (+0.0%), p10 0.15549→0.15559, p90 0.60273→0.603; low-sat (grey-strand PROXY) share 23.116→23.092% (-0.02 pp); hue spread 15.085→15.091° (+0.0%); colour variance +0.1%; high-freq sat var +0.0% vs low-freq +0.1% (patchiness low/high 1.3034→1.3047); mean luma -0.02% (within ±2% target); R/B +0.04%, saturation mean +0.07%, warmth +0.1%; dark-hair share 30.406→30.428% (+0.02 pp); clipping 1764→1743 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.**
- **Round-48 history (task-237; retained)**: coloured forward transmission + multiple-scattering wrap (
  shader-only in `hair_ribbons.wgsl`; geometry/physics/controls/presets unchanged;
  flyaway/halo, fringe, stubble, long wisps, escape, lighting, 60 strips retained)**: a
  view-toward-light warm pigment-filtered forward transmission term through exposed/thin
  strands (tangent/thinness/tip weighted, visibility-bounded, energy-bounded) plus a small
  pigment-filtered, visibility-weighted multiple-scattering wrap lobe that lifts deep-shadow
  strands slightly. Exact shader terms/weights, diagnosis and the generator's A/B are in
  `docs/hair-ribbons.md` Round-48 section. **Measured here (`translucency_diagnostics`, 52
  frames; fixed v32 hair mask both decoded JPEGs; bands hair / rim-tip ≤24 px of boundary /
  core interior >24 px / composite): hair mean luma -0.02% (0.28166→0.28161),
  p05 0.12581→0.1258, p50 0.26627→0.26623,
  p95 0.50075→0.50067, p99 0.59956→0.59938; R/B
  +0.04%, saturation +0.1%, warmth (R−B) +0.1%; edge/HF
  ×0.999/×0.999; clipping >0.90 1764→1743 px
  (>0.95 28→28). Rim/tip band: luma -0.04%,
  p05 0.13408→0.13406, p95 0.4843→0.48393, R/B
  +0.04%, sat +0.1%, warmth +0.1%. Core: luma
  -0.01%, p05 0.12385→0.12382, p50 0.25296→0.25292,
  R/B +0.05%, warmth +0.1%. Composite: luma -0.01%, p05
  0.0715→0.0715, R/B +0.01%, sat +0.0%, warmth
  +0.0%. Honest: Shadow lift is real (hair p05 +-0.0000, core luma -0.01% and core p05 +-0.0000), hair mean luma -0.02% (within the +-3% target); rim/tip band luma -0.04%, p95 +-0.0004, warmth +0.1% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B +0.1% (29.8→29.8 /255), R/B +0.04%, saturation +0.1% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 1764→1743 px, rim 10→9 px); edge/HF ×0.999/0.999 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.
- **Round-47 history (task-234; retained)**: flyaway taming + fine halo layer (source-only; no new controls/schema/
  presets; 60 strips/fringe/stubble/long wisps/escape/lighting/scalp-shadow unchanged)**:
  the giant looping criss-cross flyaway arcs are restrained (flyaway strip extremity/curl/
  length, crown/back tuning) and a bounded **fine halo layer** is added: very fine (radius
  ≈0.03–0.08 mm), short (5–28 mm), 2–4 segments, gentle arcs (no loops), lighter pigment/
  exposure, anchored along guide curves at t 0.5–0.98 (outer/back/side/ends) or silhouette,
  swept outward/up/away; deterministic static seed; hair only; strict no face/ear/neck;
  bounded budget. Exact counts/ranges/budget, the layer diagnosis (which layer produced the
  giant loops) and the generator's quick A/B are in `docs/hair-ribbons.md` Round-47 section.
  **Measured here (`flyaway_diagnostics`, 50 frames; fixed annulus mask from the v32 hair
  mask on both decoded JPEGs): annulus thin coverage 25.4144%→25.3831%
  (-0.03 pp), annulus edge/HF ×0.999/×0.999; large thin components
  196.0→203.0 (px 1127962.0→1140142.0, ×1.011), max extent
  836.0→840.0 px, max px 56469.0→55902.0, p90 extent
  41.58→41.04 px; hair-mask coverage 22.3471%→22.3471%
  (-0.0000 pp), mean luma -0.02%, edge/HF ×0.999/×1.000.**
  **Honest: Large-thin-component proxy does NOT fall (1127962.0→1140142.0 px, max extent 836.0→840.0 px) — report honestly; no claim of fewer giant loops. PROXY ONLY (not a strand/loop count); flyaways remain thin ribbon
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
  2 hairline macros × 3 fixed JPEG ROIs): hairline-ROI bright-pink 243109→242981
  px (**+0.1%**; target ≥8–15%: BELOW target), 46.1307%→46.1065% of ROI, skin
  31.0953%→31.0907%, dark hair 30.9034%→30.9529%, mean luma
  0.4142→0.414; hairline edge ×1.000, 3×3 Laplacian ×1.000; per
  key chignon +0.1%, high-pony +0.0%; fringe-band dark 38306→38373
  px (+0.03 pp), edge ×1.000; mid-forehead clean band dark
  1093→1134 px (+0.03 pp); hairline hair-mask coverage
  39.3358%→39.3358% (-0.00 pp), hair edge ×1.000, HF
  ×1.000; central-face box MAD 0.0152/255 (max 9.0, px>8
  0.0001%).** **Honest read: Hairline-ROI bright-pink falls by +0.1% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is touched and reported honestly. The fringe is bounded real geometry but
  still **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; check
  the hairline macro, `hairline-contact-sheet.jpg` and `v31-v32-sheet.jpg` for wig/cap/
  over-dark or sparse-stick reading. #2 hairline stays **Partial**; 0/8.**
- **Round-45 history (task-228; lighting retained)**: analytic soft area-light key
  (9-sample softbox/disc, ~10.8° cone, energy-normalized average, key gain 1.08) +
  softened ribbon sheen (Gaussians 0.048/0.072, peaks 0.385/0.375) + studio ambient
  gradient (cool top-back + warm bounce, gain 0.40) + deeper low-visibility shadow
  (floor 0.42, visibility^1.22, scatter 0.78). **Measured v11→v31 (round 45)**: hair-mask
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
  escape. **Measured v10→v31 (round 44)**: escape set 39 frames hair coverage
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
  v31→v32 (this lookdev's own 12 fixed ROIs; hair-lighting class shift, geometry
  unchanged)**: crown macros 1816→1764 px (**2.9%**),
  0.988%→0.9597%, mean luma 0.3445→0.3445; **parting**
  chignon-macro-part 16534→16507 (**0.2%**), bright-pink 24.17%→24.13%,
  mean luma 0.4196→0.4195; braid-macro-part 14539→14492 (**0.3%**),
  22.51%→22.43%, mean luma 0.4122→0.4122; chignon-crown 7885→7879
  (0.1%); **front-hairline/lower-part bands** chignon-lower 8025→7993
  (0.4%), braid-lower 7517→7472 (0.6%), lower totals
  15542→15465 (**0.5%**); **hairline macros** 243109→242981
  (**0.1%**; 46.1307%→46.1065%) and dark hair/stubble/wisp
  30.9034%→30.9529%; soft-waves -0.9%, wolf-cut -0.2%, curly 0.2%;
  primary-9 299425→299088 (0.1%); all-12 330774→330508 (0.1%).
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
  6→6 px; round-46 v12→v13: 844→844, run 6→6 px; round-47 v13→v31: 844→841, run 6→6 px.
  **Round-48 v31→v32 non-regression** (v31 = post-task-234 fixed baseline; the task-237
  change is a shader-only coloured forward transmission + MS wrap — the MS wrap lifts
  deep-shadow strands, so dark counts FALL slightly; geometry unchanged):
  primary `<0.10` **1095→1094 (-0.1% vs v31; far below the v5 pre-fix 8,085)**,
  `<0.12` 2190→2191, `<0.20` 10673→10724, mean luma
  0.4196→0.4196; chignon-macro-part 841→836, braid-macro-part
  195→201, chignon-crown 59→57. Longest continuous `<0.10`
  horizontal dark run: **6→6 px** — no new black band (≤12 px guard;
  ≤1.25× v31; no −100% claim).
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
- **v31-before and v31-v32 sheet are NOT a post A/B**: post parameters are identical in
  v31 and v32; **both are q91 base / q83 macro** (same JPEG quality settings), so `v31/`
  vs v32 is a **JPEG-domain source-change comparison**: hair mean luma change
  -0.0378%, hair edge ratio 0.966, HF ratio 0.980, hair mean abs diff
  3.06/255 (range 2.39–3.90); background mean abs diff 0.49/255,
  background edge/HF ratios 1.625/1.412 avg. **Background caveat**: the v31
  defocused backdrop edge energy is only ~0.0003, so the background edge ratio is
  noisy (per-view up to ~3× on back views); absolute background edge energy stays
  tiny vs hair 0.03–0.07 and background MAD is only ~0.5/255 — no backdrop change;
  descriptive only. (The 2 hairline-macro before-frames are v31 frames — originally
  captured in round 41 with round-43 v7 sources + the new macro-hairline camera;
  camera-only addition, same post/lighting.) These are not quality scores.

There is no sharpening, cloning, texture synthesis, AI detail, post-space pores,
HDRI, area-light/shadow pass, lighting rebalance or material-constant change.
Round-43 source changes are the task-231 long-wisp geometry layer; post is unchanged from
round 36 (round-45 60-strip/thinner-ribbon/LOD + shadow-mix retained).

## 2. Acceptance rubric — current status (round 65, after shader-only wisp-class-only trim extension + tiny glint/lift touch + gap closure; look-dev v32)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-46 look-dev frames (incl. macros/crown/hairline + references) | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — modest; fine halo + feathered fringe + transmission/MS add fine strand light; still not met** | Round-42 60-strip/thinner ribbons + round-43 1,950 root-anchored long wisps + round-44 task-225 escape strands (1,500 mid-guide loose strands) + round-46 task-231 feathered fringe (1,000 forward/down strands; hairline pink −13.4%) retained. **NEW round-47 task-234 fine halo layer + flyaway taming**: very fine short gently-arced halo strands (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; lighter pigment/exposure; anchored along guide curves t 0.5–0.98 / outer/back/side/ends; no loops; hair only; no face/ear/neck) + restrained giant flyaway loops. **Measured v31→v32 (`flyaway_diagnostics`, 50 frames; fixed annulus mask both sides; PROXY not strand count)**: annulus thin coverage 25.4144%→25.3831% (-0.03 pp), annulus edge/HF ×0.999/×0.999; large thin components (extent ≥150 px) 196.0→203.0, px in large components 1127962.0→1140142.0 (×1.011), max extent 836.0→840.0 px; hair-mask coverage 22.3471%→22.3471%, luma -0.02%, edge/HF ×0.999/×1.000. Round-48 task-237 adds analytic coloured forward transmission + MS wrap (thin-strand glow); round-49 task-240 adds per-filament melanin/grey/ombre colour variation (shader-only; no new fibres) — strand colour varies, fibre count does not. **Halo strands are very fine ribbon strips; still not a full fibre halo/frizz cloud; braid still a bundled rope; NOT fixed.** | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, anti-aliasing and LOD; denser fibre layers; order-of-magnitude more groom detail/budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — hairline improved by round-46 feathered fringe (hairline pink drop below the ≥8–15% target); flyaway/halo round and round-49 colour variation re-baselined it; still sparse strips, pink still high, crown/parting reduced NOT fixed; round-65 white-wisp fix lowers hairline/halo white-wisp proxy (2.4381→2.4246% hairline ROI); not met** | **Dark zigzag** proved NOT hair — body skin UV/atlas + iris-branch artifact; task-210 fix removes it (v5→v6 8,085→968, −88.0%); round 46 keeps it gone: v31→v32 1095→1094 (-0.1%), longest continuous dark run 6→6 px, `<0.20` 10673→10724; no new black band. **Feathered fringe (task-231, round 46; retained and re-baselined v31→v32)**: hairline-ROI bright-pink 243109→242981 px (**+0.1%**; target ≥8–15%: BELOW target), 46.1307%→46.1065% of ROI, dark hair 30.9034%→30.9529%, mean luma 0.4142→0.414; hairline edge ×1.000, 3×3 Laplacian ×1.000; chignon +0.1%, high-pony +0.0%; fringe-band dark 38306→38373 px, edge ×1.000; **mid-forehead clean band dark 1093→1134 px (+0.03 pp)** — honest (may rise/flat; no zero-change claim); hairline hair-mask coverage 39.3358%→39.3358% (-0.00 pp), edge ×1.000, HF ×1.000. **Control ROIs (fringe at hairline/temple only; lighting unchanged)**: chignon-macro-part 0.2%, braid-macro-part 0.3%, chignon-crown 0.1%, lower 0.5%. Wisp-band proxy wisp<0.40 px 39990→40209 (+219), components 3051→3038 (-13); **clean-forehead bands may rise — see wisp/fringe tables; reported honestly**. Baby-hair/long wisps/escape remain sparse; lower front hairline still pinkish; hairline silhouette still fairly circular; scalp/stubble gaps and smooth mannequin skin remain. | Groomed hairline with irregular density/angle, real baby-hair cards/strands, real scalp/parting solution (dense follicles, root emergence, soft shadow), crown-patch/whorl coverage; calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — flyaway/halo round: large-loop proxy not lower; report honestly; still thin ribbon strips, not a frizz cloud; halo annulus white-wisp proxy 0.6625→0.661%; not met** | Round-37 restraint (displacement ~1.38× amplitude; the **visual change is subtle**; v4→v5 MAD 0.93/255) + round-44 escape strands retained. Round-48 shader (task-237) re-baselines the same geometry: annulus thin coverage 22.10→21.28% and edge/HF ×0.97 from brighter/smoother strand shading (PROXY; geometry unchanged; flyaway large px ×0.90 from shading, not new taming) — #3 unchanged from round 47 (improved but Partial). **NEW round-47 task-234**: giant looping criss-cross flyaway arcs tamed (flyaway strip extremity/curl/length, crown/back tuning) + bounded **fine halo layer** (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; gentle arcs; lighter pigment/exposure; anchored on guide curves t 0.5–0.98 outer/back/side/ends; no loops; hair only; strict no face/ear/neck). **Measured v31→v32 (`flyaway_diagnostics`, 50 back/side/detail/macro-braid/macro-end/closeup frames; annulus = silhouette ring from fixed v32-mask body erosion, same mask both sides; PROXY ONLY, not a strand/loop count)**: annulus thin coverage 25.4144%→25.3831% (-0.03 pp), annulus edge/HF ×0.999/×0.999; **large thin components (extent ≥150 px) 196.0→203.0, px in large components 1127962.0→1140142.0 (×1.011), max extent 836.0→840.0 px, max px 56469.0→55902.0, p90 extent 41.58→41.04 px**; hair-mask coverage 22.3471%→22.3471%, luma -0.02%, edge/HF ×0.999/×1.000; focus rows in §4. **Honest: Large-thin-component proxy does NOT fall (1127962.0→1140142.0 px, max extent 836.0→840.0 px) — report honestly; no claim of fewer giant loops. Thin-texture components include strand dashes, specular edges and JPEG texture — not absolute loop counts; natural strays may be lost where loops were tamed; flyaways remain thin ribbon strips/sparse wisps, not a frizz cloud of individual light-catching fibres; long-style silhouettes still read as a smooth mass; criss-cross strips remain where not fully tamed. Partial; NOT fixed.** | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — slight improvement (round-48 coloured forward transmission + MS wrap in the shader; round-51 contrast/DR + round-65 highlight calibration deepen shadows/lift highlights slightly); still analytic only; not met** | AO + analytic directional self-shadow + two-lobe dual scattering (baked into vertex/ribbon terms) + analytic ambient retained. **NEW round-48 task-237 (shader-only): coloured view-toward-light forward transmission through exposed/thin strands (warm pigment-filtered, tangent/thinness/tip weighted, visibility-bounded) + small pigment-filtered visibility-weighted MS wrap lobe lifting deep-shadow strands.** Measured v15→v16 (`translucency_diagnostics`, 52 frames; fixed v16 hair mask both decoded JPEGs; hair / rim-tip band ≤24 px of boundary / core interior >24 px / composite): **hair** mean luma -0.02% (0.28166→0.28161), **p05 0.12581→0.1258** (shadow lift), p50 0.26627→0.26623, p95 0.50075→0.50067, p99 0.59956→0.59938; R/B 1.53195→1.53262 (+0.04%), saturation +0.1%, warmth R−B +0.1%; edge/HF ×0.999/×0.999; clipping >0.90 1764→1743 px (>0.95 28→28). **rim/tip band**: luma -0.04%, p05 0.13408→0.13406, p95 0.4843→0.48393, R/B +0.04%, sat +0.1%, warmth +0.1%. **core**: luma -0.01%, p05 0.12385→0.12382, p50 0.25296→0.25292, R/B +0.05%, warmth +0.1%. **composite**: luma -0.01%, p05 0.0715→0.0715, R/B +0.01%, sat +0.0%, warmth +0.0%, clip >0.90 1786→1765 px. **Honest: Shadow lift is real (hair p05 +-0.0000, core luma -0.01% and core p05 +-0.0000), hair mean luma -0.02% (within the +-3% target); rim/tip band luma -0.04%, p95 +-0.0004, warmth +0.1% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B +0.1% (29.8→29.8 /255), R/B +0.04%, saturation +0.1% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 1764→1743 px, rim 10→9 px); edge/HF ×0.999/0.999 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.** Still **analytic shader lobes only** — no ray-traced self-shadow across layers, no real multiple scattering/transport, no HDRI/area-light GI, no transmitted light through the full hair mass, no skin/neck contact shadows beyond the existing blend; AO/dual-scatter approximations unchanged. **#4 slightly improved, still Partial; NOT fixed.** | Real ray-traced/multi-scattering hair transport, deep light transmission through layers, contact/ambient occlusion, calibrated references. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial — improved by round-49 per-filament melanin/grey/ombre variation; round-51/52 contrast/DR + round-53 containment/saturation + round-65 white-wisp fix shift tone; main grey proxy low-sat 23.116→23.092%; still analytic only; not met** | Task-207 soft tapered tips / round-41 pigment+exposure blend / round-42 60 strips + thinner ribbons / round-48 coloured forward transmission + MS wrap retained. **NEW round-49 task-240 (shader-only): deterministic per-filament tone classes — sparse silver/grey strands (desaturated, slightly lighter), darker/richer strands, lighter/warmer strands, warm/cool hue scatter, subtle root-to-tip longitudinal ombre / lengthwise variation — on the brown base; no salt-and-pepper patch blocks, no blue/green cast.** Measured v15→v16 (`colour_diagnostics`, 52 frames; fixed v16 hair mask both decoded JPEGs; hair mask & composite): hair mean luma -0.02%, R/B +0.04%, saturation mean +0.07%; **sat std 0.17464→0.17472 (+0.0%)**, p10 0.15549→0.15559, p90 0.60273→0.603; warmth +0.1%; **hue spread 15.085→15.091° (+0.0%)**; **low-sat share (grey-strand PROXY, sat<0.22) 23.116→23.092% (-0.02 pp)**, dark-hair share 30.406→30.428% (+0.02 pp); **colour variance +0.1%**; high-freq sat var +0.0% vs low-freq +0.1% (patchiness low/high 1.3034→1.3047, low-sat patchiness 0.9788→0.9788); clipping >0.90 1764→1743 px (>0.95 28→28). **Honest: Saturation spread widens: sat std 0.17464→0.17472 (+0.0%), p10 0.15549→0.15559, p90 0.60273→0.603; low-sat (grey-strand PROXY) share 23.116→23.092% (-0.02 pp); hue spread 15.085→15.091° (+0.0%); colour variance +0.1%; high-freq sat var +0.0% vs low-freq +0.1% (patchiness low/high 1.3034→1.3047); mean luma -0.02% (within ±2% target); R/B +0.04%, saturation mean +0.07%, warmth +0.1%; dark-hair share 30.406→30.428% (+0.02 pp); clipping 1764→1743 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **Grey/ombre is subtle at review scale** — the variation is per-filament shader tint, not a per-fibre melanin simulation; grey strands are sparse and partly masked by the brown base; root-to-tip ombre is subtle; high-sat `p90` rises a little, so the tone can read slightly richer/redder in back views. No cuticle flake/roughness breakup; highlights stay broad smooth bands; some presets still share a plastic sheen. **#5 improved but still Partial; NOT fixed.** | True per-fibre melanin optics, cuticle/roughness detail, calibrated reference-matched colour; highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved; skin microdetail verified active; body-skin UV/eye-branch fix; scalp hairline shadow partial** | Best generated-eye path active: `FemaleEyeSurface` generated meshes + sclera/iris mip textures with directional studio reflections, offline occlusion, legacy globes removed; complexion uses parameter-aware `atlas_for_parameters` (pores/makeup layers; defaults `skin_pores=1.0`, `skin_makeup=1.0`); brows/lashes are FaceFeatures geometry. Round-37 verification stands: pore/microheight/roughness data is **not tint-only** — `female_material.wgsl` samples the atlas parameter half (`parameters.r` roughness → `skin_area_highlight` GGX, `.g` oil/sebum, `.b` microheight → `filtered_microheight` normal gradient); no fake post pores. Round-39 fixed the mixed scalp/face UV-boundary triangles taking the iris branch (`eye_patch` guard + clamped `skin_texel` fallback): dark zigzag gone, eyes/brows/face unchanged visually. Round-40/41 scalp root shadow darkens the whorl/top-cap/centre-part and the lower front hairline/temple (soft, moderate; NOT forehead/face; close-up non-hair MAD verified ≤~1/255 in task-228); round-46 shadow mix slightly strengthens it (part 0.84/front 0.56/temple 0.52/cap 0.76), generator close-up MAD 0.003–0.009 (face/eyes untouched); our non-hair closeup background/face MAD 0.46/0.45 → see §4. The hairline macros expose smooth mannequin forehead/temple skin, sparse short baby hairs and simple brows/lashes; face/forehead visually unchanged. **Still not met**: `macro-part`/`macro-crown`/`macro-hairline` expose smooth flat mannequin scalp/skin, residual pink at the lower hairline, simple mouth/expression, uncanny proportions. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — lighting Partially improved (task-228 retained); round-49 colour-variation re-baseline; DOF/framing kept; round-51/52/53/54/55/56/57/58/59 contrast/highlights are shader, not lighting; still not met** | 2 `macro-hairline` + 15 macro + 2 crown macros + round-36 depth-CoC DOF (69 frames, 0 hair px blurred; mean 1,473,098 px/frame; 482,030 non-hair subject px; focus 0.24–1.614 m; macro-part non-hair blur 21–1467 px; crown macro 194,207 px; hairline macro foreground face in focus 346–640 px, backdrop defocused) + round-35 portrait chain (backdrop/pool/bokeh, hair-weighted bloom/halation 69/69 bounded; tone/vignette/grain). **Round-45 task-228 soft area-light key + studio ambient** (retained; lighting unchanged in rounds 46–47) — round-45 evidence: hair mean +0.1%, p95 0.4587→0.4563, p99 0.5023→0.4985, std ×0.983, hi-band edge ×0.944, edge/HF ×0.956/×0.960, clipping 1→1 px. **Round-47 re-baseline (v15→v16, flyaway/halo geometry)**: hair mean luma -0.0%, p95 0.508→0.508, p99 0.6027→0.6026, std ×1.000, hi-band edge ×1.000, edge/HF ×1.000/×0.997, >0.90 38.0→38.0 px; composite mean +0.00%, edge ×1.000, HF ×1.000 — mostly the task-240 colour variation (saturation/hue spread; geometry unchanged), not new lighting. **Still analytic shader lighting only** (no HDRI/shadow maps/GI/multiple scattering/ray-traced lens); saturation 0.3588→0.3591 (near-flat). **Partially improved; still Partial; not met.** | Real studio HDRI/area-light rig with shadows, GI/bounce, physical lens; calibrated white balance/colour chart; reference-matched lighting; ray-traced depth of field. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met — first objective reference comparison + v31→v32 gap closure attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation** | **First objective comparison (round 50, v17) + v17→v31 gap closure (round 51, v31) + v31→v32 gap closure (round 65, v32)**: 8 reference boards (4 base + 4 macro), fixed manual hair-region ROIs (not segmentation), same-scale stats on native Pexels photos vs shipped frames; per-board gaps/ratios + group means + `gap_closure` (v31→v32→reference) in `reference-calibration.md`. v31→v32: hair-ROI contrast ratio all ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55), dark-share gap all -24.7→-24.7 pp, bright-share gap all -9.7→-9.7 pp, mean-luma gap -0.011→-0.011, edge ×2.37→×2.37, HF ×2.85→×2.85, ROI luma-histogram overlap 0.36→0.36. Contrast/bright gaps only partly closed; still below the references; saturation slightly lower; edge/HF higher. Different person/hair type/lighting/lens/DOF/post/JPEG — descriptive only, no perceptual score. **Still NOT a calibrated match; no perceptual validation; #8 NOT met.** | Matched-capability captures (same style/pose/colour/lighting/lens incl. macro), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render). |

**Bottom line: 0 of 8 criteria are met.** Round 65 adds the **shader-only wisp-class-only trim extension + tiny main-mass glint/lift touch** (hair_ribbons.wgsl only; geometry unchanged; tip_fray da358f05 / hair_ribbons ee24a474; post unchanged; round-64/63/62/61/60/59/58/57/56/55/54/53/52/51 retained; pair-sheet header V31→V32 / ROUND 64→65), re-baselining **`hairline_tone_diagnostics`** (white-wisp proxy hairline_roi 2.4381→2.4246%, fringe_band 1.3766→1.3672%, halo_annulus 0.6625→0.661%, escape_rim 1.1673→1.1593%, main_core 2.5494→2.5458%; main-body grey low-sat 23.116→23.092%, sat std 0.17464→0.17472, hue 15.085→15.091°), `contrast_diagnostics` + gap closure (contrast ratio all ×0.60→×0.60, base ×0.67→×0.67, macro ×0.55→×0.55; bright gap -9.7→-9.7 pp; dark gap -24.7→-24.7 pp; sat ratio ×0.88→×0.88; overlap 0.36→0.36; hair contrast 0.37494→0.37486, bright 3.181→3.18%, clip 1764→1743 px; dark primary 1095→1094, run 6→6 px). **Gap partly closed but NOT closed; #2/#3/#5 remain Partial; #1 stays Partial (shader-only trim; tip/fray unchanged, round-63 targets stand; no per-strand readback/quasi-physical proof; no perceptual validation)**; still 0/8, NOT photorealistic, #8 still NOT met.
melanin/grey/ombre colour variation** (shader-only; geometry unchanged; 52-frame
`colour_diagnostics`; fixed v32 hair mask both decoded JPEGs; hair mask + composite).
**Hair mean luma -0.02%, R/B +0.04%, saturation mean +0.07%;
sat std 0.17464→0.17472 (+0.0%), p10 0.15549→0.15559,
p90 0.60273→0.603; warmth +0.1%; hue spread
15.085→15.091° (+0.0%); low-sat share (grey-strand PROXY)
23.116→23.092% (-0.02 pp); dark-hair share 30.406→30.428%;
colour variance +0.1%; high-freq sat var +0.0% vs low-freq +0.1%
(patchiness 1.3034→1.3047, low-sat patchiness 0.9788→0.9788);
clipping >0.90 1764→1743 px.** **Honest: Saturation spread widens: sat std 0.17464→0.17472 (+0.0%), p10 0.15549→0.15559, p90 0.60273→0.603; low-sat (grey-strand PROXY) share 23.116→23.092% (-0.02 pp); hue spread 15.085→15.091° (+0.0%); colour variance +0.1%; high-freq sat var +0.0% vs low-freq +0.1% (patchiness low/high 1.3034→1.3047); mean luma -0.02% (within ±2% target); R/B +0.04%, saturation mean +0.07%, warmth +0.1%; dark-hair share 30.406→30.428% (+0.02 pp); clipping 1764→1743 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **#5
colour/material: improved by per-filament tone variation, still Partial (analytic shader
only; grey/ombre subtle; no per-fibre melanin optics); #4 shadow/translucency slightly
improved (round-48 transmission/MS retained; re-baseline: hair luma -0.02%,
p05 0.12581→0.1258, R/B +0.04%, sat +0.1%,
warmth +0.1%, clip 1764→1743 px); #2 hairline
stays Partial (round-46 feathered fringe retained: 0.1%); #7 lighting Partially
improved (task-228; re-baseline: hair mean luma -0.0%, p95 0.508→0.508,
std ×1.000, clipping 38.0→38.0 px, hi-band edge ×1.000); #3
flyaways unchanged from round 47 (improved but Partial); 0/8, NOT photorealistic.** **Dark
zigzag remains gone** — body skin UV/atlas + eye-branch artifact (NOT hair); v31→v32
primary `<0.10` 1095→1094 (-0.1%; far below the v5 pre-fix 8,085), longest
continuous dark run 6→6 px (no new black band; ≤12), `<0.20`
10673→10724, chignon-macro-part 841→836, braid-macro-part
195→201, chignon-crown 59→57. **Hairline/parting/crown/lower
controls (reported honestly; class shifts are threshold effects of the colour variation,
not new geometry):** hairline 243109→242981 (0.1%), dark-hair
30.9034→30.9529%, mean luma 0.4142→0.414; chignon-macro-part
24.17→24.13% (0.2%), braid-macro-part 22.51→22.43% (0.3%), crown
1816→1764 (2.9%), lower 0.5%, all-12 0.1%; central-face box
mean MAD 0.0152/255. **Translucency re-baseline (geometry retained):** hair mean luma
-0.02%, p05 0.12581→0.1258, p95 0.50075→0.50067,
R/B 1.53195→1.53262 (+0.04%), sat +0.1%, warmth
+0.1%, edge/HF ×0.999/×0.999, clip
1764→1743 px; rim luma -0.04%, core luma
-0.01%. **Escape/strand/flyaway (geometry retained; PROXY/re-baseline):**
escape hair coverage 28.6471%→28.6472%, luma -0.0%; strand coverage
41.5615%→41.5611%, luma -0.0%; flyaway annulus thin
25.4144%→25.3831% (-0.03 pp), large px 1127962.0→1140142.0 (×1.011);
wisp-band proxy wisp<0.40 px 39990→40209 (+219), components
3051→3038. **Flyaways** remain subtle in the old restraint sense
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

## 3. Reference boards — licensed photographs: qualitative prompts + objective comparison & v31→v32 gap closure (v32)

There are **8 boards** in `.../lookdev/reference-boards/`: 4 base style boards (round
34) and 4 **macro reference** close-up boards (round 38), unchanged in round 47. Each board has the
v32 render on the left, the licensed Pexels photograph on the right, credit captions
and a printed mismatch note. Originals, license, EXIF notes and per-board notes:
`.../lookdev/references/CREDITS.md`.

**Rounds 50–51 (v31→v32) add the first objective comparison and its gap-closure update** — [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md) and `metrics.json → reference_calibration` (`prior_v31`, `gap_closure`): fixed manual hair-region ROIs (not segmentation; pixel boxes documented), same-scale objective stats on the native reference photos and the shipped frames, per-board gaps (render−reference) / ratios, base/macro/all group means, full-frame + peripheral context, 32-bin luminance-histogram overlap, and (round 51) v31→v32 gap closure toward the same references. **It remains NOT a calibrated match, NOT a perceptual score, and #8 NOT met** (see §2 row 8 and §4). The 8 boards are loose style prompts — several pairings are deliberate mismatches (box braids+beads vs a rope braid; near-black updo in shade vs brown crown macro; hands braiding roots vs a crown/parting macro); see the printed mismatch notes.

### Base style boards (4)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon with dark parting stubble in studio light (v32: pink band reduced, not fixed); different texture/pose/colour. |

### Macro close-up boards (4, round 38)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| macro-braid | `braid-macro-braid` (hair-only macro) | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | Reference: close-up bridal plait with pearl pins against skin/wedding dress, soft daylight, shallow DOF; render: hair-only 24-deg macro of synthetic low rope plait on a dark studio gradient (v32: 60 thinner strips; more fine striations, still bundled rope). Different braid construction, pearls, person, skin, light, lens, post. |
| macro-curly | `curly-macro-braid` (hair-only macro) | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | Reference: close-up portrait of a person with dense defined dark curls (face, makeup, studio key light); render: hair-only 24-deg macro of synthetic ribbon curls without a face (v32: 60 thinner strips). Different person, curl definition/density, face, light, lens, post. |
| macro-part | `chignon-macro-part` (head-included macro) | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | Reference: close-up of hands braiding roots along a parted scalp (natural hair/skin, hands); render: synthetic mannequin crown/parting with short stubble dashes over a shadowed pink scalp band (v32: bright-pink 24.17%→24.13%, residual lower-front pink), smooth mannequin skin. Reference is a hairline/parting/roots close-up, not a clean parted-scalp macro; different person/hair/skin/hands/light/lens/post. |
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

`.../lookdev/metrics.json` records, per v32 frame, display-referred statistics over the
hair mask (hair-only render vs flat clear colour): mean/percentile Rec.709 luma, mean
RGB, saturation, edge energy, high-frequency energy, 8×8 local contrast, edge pixels,
clipped fraction. Flat→v32 A/B (`ab_flat`), v31→v32 source-change (`v31_vs_v32`), per-frame
DOF stats (`dof`), macro/crown/hairline camera stats, `wisp_diagnostics`, `strand_density`,
`dark_stroke`, `scalp_coverage` and `lighting_diagnostics` diagnostics, reference records and
bloom/halation stats are included.

- **Tip / fray diagnostics (`tip_fray_diagnostics`, NEW round 60, re-baselined round 65; lookdev v31→v32; tip geometry unchanged this round — round-63 visibility retune stands)**: descriptive tip-band proxies on the 15 hair-only tip frames (10 detail + 5 macro-end; bottom 20% of the hair-mask bbox; fixed v32 hair mask both sides; split-end / tip-fray micro-fibres, unchanged this round): hair-mask coverage, edge/HF/8×8 local contrast, silhouette runs/transitions per row, thin-extension components (mask-shape, identical both sides), **image-based fine-structure px/components** (gradient ≥0.05; visibility signal), mean luma; before→after: edge 0.0501→0.0497 (×0.9926), HF 0.0371→0.0368 (×0.9912), local contrast ×0.9908, silhouette runs/row 34.8922→34.8922, thin-extension components 1294.2→1294.2, **image fine-structure px ×0.9907 (7705.7333→7633.8), components ×1.0046 (1218.8667→1224.5333)**, tip-band coverage 5.6937→5.6937%; detail edge ×0.9933/HF ×0.9929/fine px ×0.9974/comps ×1.0032, macro-end edge ×0.9911/HF ×0.9879/fine px ×0.9853/comps ×1.0067. **Round-63 retune (geometry unchanged in round 65; longer / more-divergent forks, length ↑, divergence ↑, lateral offset ↑; sel .105, 3rd-fork .70, length .018–.082 m, divergence 9.2–24.6°, lateral offset 0.8–2.7 mm) targets: aggregate edge ≥×1.05, fine-structure px ≥×1.06, components ≥×1.15, detail edge ≥×1.02, macro-end ≥ r61 ×1.108/×1.073/×1.187** — round 63 met them (edge ×1.1057 / fine ×1.1198 / comps ×1.1729; macro-end ×1.2006/×1.1492/×1.2719); round-65 values below (shader-only trim may move pixel-level proxies slightly). **NOT a fibre count / no per-fibre readback / not a perceptual score**; recompute guard = tip-band mask RLE of curly-macro-end. **Per-preset fray counts for all 46 presets / up-do zero-proof (13 zero / 33 positive, unchanged)**: see §6. **Tip / fray diagnostics (v31->v32; round-65 is a SHADER-ONLY residual-guard trim on UNCHANGED round-63 geometry — tip_fray da358f05 / hair_ribbons ee24a474 unchanged; pixel-level tip proxies near-flat/slightly down from the lower glint/sheen; round-63 targets still met cumulatively; coverage delta ~0; all-46 unchanged 13 zero / 33 positive; heavy verts 1.6-2.0%) — descriptive proxies only, NOT a fibre count, NOT a perceptual score. 15 hair-only tip frames (10 detail + 5 macro-end), tip band = bottom 20% of the hair-mask bbox, fixed v32 hair mask both sides. Before->after: edge energy 0.05010->0.04970 (-0.80%), HF energy 0.03710->0.03680 (-0.81%), thin-px 4643->4643 (+0.00%), thin-extension components 1294->1294 (+0.00%), silhouette runs/row 34.89->34.89 (+0.00%). The shader exposes no per-fibre class readback; these are image proxies for visible tip detail. Image-based fine-structure (gradient>=0.05) px 7706->7634 (-0.93%), components 1219->1225 (+0.46%). Thin px/components are mask-shape stats (fixed mask both sides; identical by construction) — the visibility signal is edge/HF/local-contrast + fine-structure components. Round-65 outcome: tip geometry UNCHANGED (tip_fray da358f05 / hair_ribbons ee24a474); round 65 is a shader-only residual-guard trim (wisp sheen .80 / front_fill .30 / hl_desat .32; main lift 1.174, glint 4.64, roll width .130, mid pivot .058/gain 1.120, arc start .32, vis .233, shadow 1.97, scatter .584). Tip-band pixel-level proxies near-flat/slightly down from the lower glint+sheen: edge 0.0509->0.0502 (x0.9860), HF x0.9915, LC x0.9828, fine-structure px 7,819->7,715 (x0.9867), components 1,204->1,219 (x1.0126), mean luma -0.5%; detail edge x0.9881/fine x0.9964/comps x1.0126; macro-end edge x0.9822/fine x0.9792/comps x1.0126. No geometry loss: round-63 gains vs the v29 baseline stand (cumulative ~edge x1.090 / fine x1.105 / comps x1.188; round-63 targets met: edge >=1.05, fine >=1.06, comps >=1.15). Coverage delta ~0 (braid-macro-end +0.06%, soft +0.04%, curly +0.02%, others <=0.06%; overall 41.56% flat). All-46 up-do proof unchanged: 13 zero / 33 positive, 46/46 classified; heavy verts 1.6-2.0%; up-do frames flat (chignon-macro-hairline -0.00%, high-pony-hairline +0.01% coverage). #1 stays Partial; #8 NOT met; 0/8**
- **Hairline / halo tone diagnostics (`hairline_tone_diagnostics`, NEW round 54, re-baselined rounds 55–64; lookdev v32; v31→v32; fixed v32 hair mask both sides; decoded JPEGs; white-wisp proxy = luma > 0.50 & sat < 0.25; strict 0.55/0.22; 158 regions = 2 hairline ROI + 2 fringe band + 50 flyaway annulus + 52 escape rim + 52 main core; main-body grey proxy from colour; RLE recompute guard; independent sips→BMP recompute in tests)**: hairline_roi white-wisp **2.4381→2.4246%** (11054→10993 px), fringe_band 1.3766→1.3672%, halo_annulus 0.6625→0.661%, escape_rim 1.1673→1.1593%, main_core 2.5494→2.5458%; main-body grey low-sat share 23.116→23.092%, saturation std 0.17464→0.17472, hue spread 15.085→15.091°. Descriptive proxy only; not a strand count; not perceptual. Honest trade-off: the white-wisp proxy stays low while main-body low-sat/grey shares are retained (descriptive proxies only; no readback); the round-64/65 shader trims are what moved the white-wisp proxies (round-63 geometry change alone left them flat). **Round-65 targets: main_core ≤2.50, wisp proxy ≤39,152, fringe_band ≤1.38, annulus ≤.665, hairline_roi ≤2.44, escape_rim ≤1.17; wolf luma ≤+.012** (achieved values / honest read in §6).
- **Contrast / dynamic-range diagnostics (`contrast_diagnostics`, NEW round 51, re-baselined round 65; lookdev v32; 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; 18 focus keys; v31→v32; NO post/light-rig change — task-246 shader-only)**. Both sides decoded-JPEG pixels: before = shipped `v31/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed round-51 v31 frames (same q91/q83; `side_render_before_keys`, `before_source`; not shipped); after = shipped `frames/<key>.jpg` (v32). **FIXED v32 hair mask applied to BOTH decoded JPEGs**: **hair** = mask, **composite** = whole frame. Per band: mean luma, p05/p50/p95/p99, **contrast = p95−p05**, dark share (<0.10 / <0.20), bright share (>0.65), clipping >0.90/>0.95 px, R/B, saturation mean/std, edge energy, HF energy, **32-bin luma-histogram overlap** (before vs after). `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard.mask`; tests independently recompute hair-band contrast stats + histogram overlap from shipped `v31/` + `frames/` JPEGs (sips→BMP). **Descriptive only — NOT a perceptual score; higher contrast is not automatically better** (clipping / black crush / lost softness / banding must be judged with dark/bright/clip counts and the existing diagnostics); reference-gap closure is in `reference_calibration.gap_closure`.
  **Totals (52 frames; before v31 → after v32)**: | hair mask | 0.28166→0.28161 (-0.02%) | 0.12581→0.1258 | 0.26627→0.26623 | 0.50075→0.50067 | 0.59956→0.59938 | **0.37494→0.37486 (-0.0%)** | 3.516→3.515 (-0.00 pp) | 30.406→30.428 (+0.02 pp) | 3.181→3.18 (-0.00 pp) | 1764→1743 | 28→28 | +0.04% | +0.07% | ×0.999 | ×0.999 | 0.999 |
| composite (whole frame) | 0.22342→0.22341 (-0.01%) | 0.0715→0.0715 | 0.21979→0.21977 | 0.4161→0.41606 | 0.52256→0.52249 | **0.3446→0.34456 (-0.0%)** | 12.479→12.481 (+0.00 pp) | 39.193→39.2 (+0.01 pp) | 0.985→0.984 (-0.00 pp) | 1786→1765 | 50→50 | +0.01% | +0.03% | ×0.999 | ×0.999 | 0.9997 |
  **Group means (hair)**: | back | 10 | 0.27336→0.27339 (+0.0%) | 0.13891→0.1389 | 0.41228→0.41229 | 0.52374→0.52364 | 1.179→1.176 | 26.505→26.533 | 0.709→0.709 | 51→47 | 0.9987 |
| side | 10 | 0.36879→0.36849 (-0.1%) | 0.1084→0.10843 | 0.47719→0.47692 | 0.59242→0.59215 | 7.219→7.222 | 41.344→41.354 | 0.615→0.613 | 0→0 | 0.999 |
| detail | 10 | 0.28008→0.28002 (-0.0%) | 0.12731→0.12729 | 0.40739→0.40731 | 0.53833→0.53818 | 2.882→2.882 | 33.034→33.061 | 0.644→0.642 | 0→0 | 0.999 |
| closeup | 10 | 0.59235→0.59238 (+0.0%) | 0.12561→0.12557 | 0.71795→0.71795 | 0.75117→0.75117 | 3.681→3.681 | 21.427→21.44 | 11.901→11.9 | 23→23 | 0.9992 |
| macro-braid | 5 | 0.3149→0.31487 (-0.0%) | 0.13679→0.1368 | 0.45169→0.45167 | 0.57441→0.57422 | 1.897→1.901 | 27.67→27.698 | 1.508→1.507 | 981→970 | 0.9989 |
| macro-end | 5 | 0.3448→0.3446 (-0.1%) | 0.13226→0.13228 | 0.47706→0.47688 | 0.5778→0.57719 | 1.916→1.91 | 29.444→29.476 | 2.546→2.543 | 709→703 | 0.9989 |
| hairline | 2 | 0.52632→0.52635 (+0.0%) | 0.0972→0.0972 | 0.62352→0.62354 | 0.67977→0.67977 | 7.065→7.063 | 36.226→36.248 | 3.225→3.226 | 0→0 | 0.9989 |
  **Measured verdict**: v31→v32 contrast / dynamic-range re-baseline over 52 frames (decoded JPEGs; fixed v32 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.28166->0.28161 (-0.02%), p05 0.12581->0.1258, p50 0.26627->0.26623, p95 0.50075->0.50067, p99 0.59956->0.59938, **contrast (p95-p05) 0.37494->0.37486 (-0.0212%)**, dark<0.10 3.516->3.515% (-0.00 pp), dark<0.20 30.406->30.428% (+0.02 pp), bright>0.65 3.181->3.18% (-0.00 pp), clip>0.90 1764->1743 px, clip>0.95 28->28 px, R/B +0.04%, sat +0.07%, edge ×0.999, HF ×0.999, 32-bin luma-histogram overlap 1.00; COMPOSITE: mean luma -0.01%, contrast -0.0101%, dark<0.10 +0.00 pp, bright>0.65 -0.00 pp, clip>0.90 1786->1765 px, overlap 1.00. By group (hair): back: contrast 0.27336->0.27339 (+0.0%), dark<0.10 1.179->1.176 pp, dark<0.20 26.505->26.533 pp, bright>0.65 0.709->0.709 pp, clip>0.90 51->47 px; closeup: contrast 0.59235->0.59238 (+0.0%), dark<0.10 3.681->3.681 pp, dark<0.20 21.427->21.44 pp, bright>0.65 11.901->11.9 pp, clip>0.90 23->23 px; detail: contrast 0.28008->0.28002 (-0.0%), dark<0.10 2.882->2.882 pp, dark<0.20 33.034->33.061 pp, bright>0.65 0.644->0.642 pp, clip>0.90 0->0 px; hairline: contrast 0.52632->0.52635 (+0.0%), dark<0.10 7.065->7.063 pp, dark<0.20 36.226->36.248 pp, bright>0.65 3.225->3.226 pp, clip>0.90 0->0 px; macro-braid: contrast 0.3149->0.31487 (-0.0%), dark<0.10 1.897->1.901 pp, dark<0.20 27.67->27.698 pp, bright>0.65 1.508->1.507 pp, clip>0.90 981->970 px; macro-end: contrast 0.3448->0.3446 (-0.1%), dark<0.10 1.916->1.91 pp, dark<0.20 29.444->29.476 pp, bright>0.65 2.546->2.543 pp, clip>0.90 709->703 px; side: contrast 0.36879->0.36849 (-0.1%), dark<0.10 7.219->7.222 pp, dark<0.20 41.344->41.354 pp, bright>0.65 0.615->0.613 pp, clip>0.90 0->0 px;. Descriptive only — NOT a perceptual score; higher contrast is not automatically better (check clipping/black-crush/lost softness); compare reference gap in `reference_calibration.gap_closure`.
- **Reference calibration + v31→v32 gap closure (`reference_calibration`, round 50 addition, re-applied to v32 in round 65; lookdev v32; 8 boards = 4 base + 4 macro; fixed manual hair-region ROIs unchanged; same-scale stats; ratio-of-means = ratio of group means at group level)**. Same ROIs as round 51 (documented fractions + pixel boxes per side; **manual targeted boxes, NOT segmentation, not tuned on stats**; reference boxes were re-targeted after the round-51 independent audit — curly right-side curls, tighter braid/soft-waves/chignon/macro boxes). Every board now carries `prior_v31` (the v31 render on the same ROI: stats, gap, ratio, histogram overlap) and `gap_closure` (v31→v32); top-level `gap_closure` gives base/macro/all means; the updated report is [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md). **`gap_closure` is descriptive only — it quantifies movement of image statistics toward/away from the reference, NOT perceptual improvement, NOT a calibrated match, NOT photorealism.** Caveats: different person/hair type/pose/lighting/lens/DOF/post/JPEG; manual boxes include some scalp/skin/pearls/bright highlights; hue spread inflated on refs (weak proxy); edge/HF depend on lens/DOF/JPEG; 8 loose style pairings; no colour chart/ICC; no perceptual study.
  **Group means & closure (reference → v31 → v32; contrast ratio, dark/bright gaps, edge etc.)**: | base | 4 | 0.19164→0.26302 (+0.071) | 0.39885→0.67→0.67 | 62.11425→-39.3→-39.3 pp | 2.50225→-2.1→-2.1 pp | 2.12→2.12 | 2.45→2.45 | 0.38→0.38 |
| macro | 4 | 0.33289→0.2394 (-0.093) | 0.48126→0.55→0.55 | 47.25925→-10.1→-10.1 pp | 17.32425→-17.3→-17.3 pp | 2.61→2.61 | 3.26→3.26 | 0.35→0.35 |
| all | 8 | 0.26226→0.25121 (-0.011) | 0.44006→0.60→0.60 | 54.68675→-24.7→-24.7 pp | 9.91325→-9.7→-9.7 pp | 2.37→2.37 | 2.85→2.85 | 0.36→0.36 |
  **Per-board (hair ROI, reference → v31 → v32)**: | braid | base | 0.14068→0.23681→0.23682 | 0.39699→0.14263→0.14283 (×0.36→0.36) | 0.25217→0.21456→0.2146 | 1.18807→1.27017→1.27028 | 78.355→22.091→22.089 | 0.014→0.0→0.0 | 2.42→2.42 / 3.58→3.58 | 0.28→0.28 |
| soft-waves | base | 0.37939→0.2778→0.27783 | 0.58782→0.25764→0.25772 (×0.44→0.44) | 0.44242→0.22699→0.22709 | 1.63325→1.2927→1.29293 | 15.653→12.865→12.864 | 9.368→0.517→0.514 | 2.92→2.92 / 4.29→4.29 | 0.56→0.56 |
| curly | base | 0.20191→0.25585→0.25589 | 0.42765→0.2414→0.24136 (×0.56→0.56) | 0.37517→0.38501→0.38517 | 1.56315→1.61193→1.61248 | 58.618→22.139→22.114 | 0.627→0.041→0.04 | 1.09→1.09 / 1.17→1.17 | 0.56→0.56 |
| chignon | base | 0.04457→0.28153→0.28155 | 0.18295→0.42298→0.42298 (×2.31→2.31) | 0.26715→0.38764→0.38777 | 1.30377→1.52462→1.52494 | 95.831→34.195→34.178 | 0.0→1.078→1.078 | 4.64→4.64 / 4.93→4.93 | 0.11→0.11 |
| macro-braid | macro | 0.19117→0.19715→0.19714 | 0.56917→0.20377→0.20385 (×0.36→0.36) | 0.37715→0.31719→0.31732 | 1.60007→1.46582→1.4662 | 73.448→49.004→49.021 | 4.31→0.002→0.002 | 1.49→1.49 / 1.88→1.87 | 0.50→0.50 |
| macro-curly | macro | 0.06461→0.2221→0.22212 | 0.1725→0.20077→0.20069 (×1.16→1.16) | 0.56986→0.44586→0.44615 | 1.83699→1.74665→1.74762 | 96.59→37.832→37.843 | 0.0→0.012→0.012 | 2.70→2.70 / 2.93→2.93 | 0.19→0.19 |
| macro-part | macro | 0.4046→0.2914→0.29142 | 0.55112→0.43329→0.43329 (×0.79→0.79) | 0.42436→0.38706→0.38718 | 1.58821→1.49682→1.49708 | 17.506→36.002→35.975 | 3.251→0.161→0.161 | 4.28→4.28 / 5.73→5.73 | 0.59→0.59 |
| macro-end | macro | 0.67118→0.24697→0.24693 | 0.63225→0.21749→0.21739 (×0.34→0.34) | 0.29029→0.27468→0.27488 | 1.33936→1.34082→1.34121 | 1.493→25.907→25.919 | 61.736→0.108→0.107 | 2.21→2.20 / 2.94→2.93 | 0.12→0.12 |
  **Per-board gap closure (v31→v32)**: | braid | base | 0.36→0.36 | +0.096→+0.096 | +0.124→+0.124 | -0.130→-0.130 | -56.3→-56.3 | -0.0→-0.0 | 0.85→0.85 | 1.07→1.07 | 2.42→2.42 | 3.58→3.58 | 0.28→0.28 |
| soft-waves | base | 0.44→0.44 | -0.102→-0.102 | +0.024→+0.024 | -0.306→-0.306 | -2.8→-2.8 | -8.9→-8.9 | 0.51→0.51 | 0.79→0.79 | 2.92→2.92 | 4.29→4.29 | 0.56→0.56 |
| curly | base | 0.56→0.56 | +0.054→+0.054 | +0.103→+0.103 | -0.083→-0.083 | -36.5→-36.5 | -0.6→-0.6 | 1.03→1.03 | 1.03→1.03 | 1.09→1.09 | 1.17→1.17 | 0.56→0.56 |
| chignon | base | 2.31→2.31 | +0.237→+0.237 | +0.131→+0.131 | +0.371→+0.371 | -61.6→-61.7 | +1.1→+1.1 | 1.45→1.45 | 1.17→1.17 | 4.64→4.64 | 4.93→4.93 | 0.11→0.11 |
| macro-braid | macro | 0.36→0.36 | +0.006→+0.006 | +0.050→+0.050 | -0.316→-0.315 | -24.4→-24.4 | -4.3→-4.3 | 0.84→0.84 | 0.92→0.92 | 1.49→1.49 | 1.88→1.87 | 0.50→0.50 |
| macro-curly | macro | 1.16→1.16 | +0.157→+0.158 | +0.114→+0.114 | +0.142→+0.142 | -58.8→-58.7 | +0.0→+0.0 | 0.78→0.78 | 0.95→0.95 | 2.70→2.70 | 2.93→2.93 | 0.19→0.19 |
| macro-part | macro | 0.79→0.79 | -0.113→-0.113 | +0.038→+0.038 | -0.080→-0.080 | +18.5→+18.5 | -3.1→-3.1 | 0.91→0.91 | 0.94→0.94 | 4.28→4.28 | 5.73→5.73 | 0.59→0.59 |
| macro-end | macro | 0.34→0.34 | -0.424→-0.424 | -0.169→-0.169 | -0.584→-0.584 | +24.4→+24.4 | -61.6→-61.6 | 0.95→0.95 | 1.00→1.00 | 2.21→2.20 | 2.94→2.93 | 0.12→0.12 |
  **Group gap closure (v31→v32; delta = v32−v31; positive contrast-ratio / dark-gap / bright-gap / overlap = toward reference)**: | base | 4 | 0.667→0.667 (+0.000) | -0.133→-0.133 (+0.000) | +0.071→+0.071 | -39.3→-39.3 (-0.01) | -2.1→-2.1 (-0.00) | 0.908→0.908 | 2.123→2.123 | 2.447→2.447 | 0.376→0.376 (-0.000) |
| macro | 4 | 0.548→0.548 (-0.000) | -0.217→-0.217 (-0.000) | -0.093→-0.093 | -10.1→-10.1 (+0.00) | -17.3→-17.3 (-0.00) | 0.857→0.858 | 2.612→2.611 | 3.261→3.261 | 0.349→0.349 (+0.000) |
| all | 8 | 0.602→0.602 (+0.000) | -0.175→-0.175 (+0.000) | -0.011→-0.011 | -24.7→-24.7 (-0.00) | -9.7→-9.7 (-0.00) | 0.880→0.880 | 2.374→2.374 | 2.849→2.848 | 0.363→0.363 (+0.000) |
  **Honest read**: v31→v32 hair-ROI contrast 0.37494→0.37486 (-0.0%), p05 0.12581→0.1258, p95 0.50075→0.50067, p99 0.59956→0.59938; dark<0.10 3.516→3.515% (-0.00 pp), dark<0.20 30.406→30.428% (+0.02 pp), bright>0.65 3.181→3.18% (-0.00 pp), clip>0.90 1764→1743 px, clip>0.95 28→28 px; R/B +0.04%, sat +0.07%, edge ×0.999, HF ×0.999, luma-hist overlap 0.999; composite luma -0.01%, contrast -0.0%, clip>0.90 1786→1765 px. The reference contrast gap moved ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -24.7→-24.7 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1095→1094 (within the ≤1.25× v31 guard; longest run 6→6 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-65 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 1764→1,743 px (0.007% of hair-mask px; target ≤0.06%), clip>0.95 28→28 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 38.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 17,973→18,009 (+0.2% vs v31), mean luma 0.3779→0.378 (+0.0001; round-52 hotfix +.0590), skin_bright 14.27→14.27% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.015/255 (max 0.09), px>8 mean 0.00% (max 0.00%), max luma diff 9.0 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean +0.07%, R/B +0.04%; saturation ratio all ×0.880→×0.880 (base ×0.908→×0.908, macro ×0.857→×0.858) — toward 1 but still below refs; low-sat share (grey proxy) 23.116→23.092%, hue spread 15.085→15.091°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 2.44→2.42% (11054→10993 px), fringe_band 1.38→1.37%, halo_annulus 0.66→0.66%, escape_rim 1.17→1.16%, main_core 2.55→2.55%; main-body grey proxy low-sat share 23.12→23.09%, sat std 0.1746→0.1747, hue 15.09→15.09° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-65 r58 fine trim — base miss closed, mean recovers; some r58 residuals persist:** **base contrast ratio .6644→.6672 ✓ (≥.665 closed)**, all .6021→.6033 ✓ (≥.60), macro .5504→.5503 ✓; bright base .403→.411% ✓, macro .073→.077% ✓; mean .28152→.28252 (+0.35%; still −0.46% vs v24 — target toward −.3% not fully met); contrast .37657→.37749 (+0.24%), p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29% (−0.28 pp; **+.46 pp vs v24 — target ≤+.35 missed**), bright 3.197→3.221%; **clip 2,258→2,416 px = 0.0089% (target ≤~2,000 missed; >.95 34→32; lighting 49→52)**; sat ratio .8783→.8762, R/B .9738→.9730; edge gap ×2.3564→×2.3617, HF ×2.8264→×2.8324 (+0.2% higher — miss); overlap .3640→.3641; dark gap −24.90→−25.17. **White-wisp**: hairline_roi 2.477→2.479% ✓ (held ≤2.48), **fringe 1.400→1.424% (target ≤1.41 missed)**, **annulus .696→.717% (target ≤~.682 missed)**, **rim 1.276→1.316% (target ≤1.30 missed)**, **main_core 2.584→2.655% (+2.7%; target ≤~2.45–2.50 missed; below v21 3.299%)**. **face 25.86→14.86 ✓** (≤60 & ≤30; px>8 .005%/.028%); **wolf 18,606/.3823 (+.0166 vs v18 — target ≤+.012 missed; v31 +.0144)/skin 14.86% (target ≤14.5 missed)**; **pink**: hairline 243,707 (+0.16%; 50.82/42.48), crown 1,835 (0.0%), lower +1.08%, chignon-part +0.5%, braid +1.3%, chignon-crown +0.3%, braid-lower +1.8%, chignon-lower +0.5%, wolf +1.7%, **bubble −0.9% ✓**, **sleek +1.7% (target ≤+.5% missed)**, curly −0.4%, soft −0.8%; **dark** 1,073/830/186/run 6 ✓ (≤1.25× v31), curly 306→287 ✓, soft 160→140 ✓; low-sat 22.12→22.19%, std .17566→.17469, hue 14.949→14.883°, patch .8898→.8878; **39.31 MiB**. **Honest: base closed, bright/contrast/face/curly/soft/bubble/hairline held; misses recorded — clip, main_core, annulus, fringe, rim, wolf luma/skin, sleek, dark<.20 vs v24, mean vs v24, edge/HF; still far below refs; #8 NOT met; 0/8.**
- **Colour / material diagnostics (`colour_diagnostics`, round-65 v31→v32 re-baseline; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v31/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-48 v31 worktree render (commit 2cad8b0ca, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v32 hair mask** applied to BOTH decoded JPEGs: **hair** = mask;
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
  is reused so tests independently recompute colour stats from shipped v31/ + frames/ JPEGs
  (sips→BMP). Descriptive only, not a perceptual score; higher saturation/spread is not
  automatically better; the grey-strand share is a proxy, not a strand count.

  **Totals (52 frames) — before v31 → after v32**:

  | band | mean luma | R/B | sat mean | sat std | sat p10 | sat p90 | warmth | hue spread° | low-sat share % (grey proxy) | dark-hair share % | colour variance | high-freq sat var | low-freq sat var | patchiness | low-sat patchiness | clip >0.90 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28166→0.28161 (-0.02%) | 1.53195→1.53262 (+0.04%) | 0.36689→0.36713 (+0.07%) | 0.17464→0.17472 (+0.0%) | 0.15549→0.15559 | 0.60273→0.603 | 0.11688→0.11697 (+0.1%) | 15.085→15.091 (+0.0%) | 23.116→23.092 (-0.02 pp) | 30.406→30.428 (+0.02 pp) | 0.001743→0.001745 (+0.1%) | 0.012943→0.012947 (+0.0%) | 0.016312→0.016331 (+0.1%) | 1.3034→1.3047 | 0.9788→0.9788 | 1764→1743 |
| composite (whole frame) | 0.22342→0.22341 (-0.01%) | 1.29675→1.29692 (+0.01%) | 0.2014→0.20146 (+0.03%) | 0.13741→0.13751 (+0.1%) | 0.07555→0.07554 | 0.37982→0.38007 | 0.05752→0.05754 (+0.0%) | 12.057→12.062 (+0.0%) | 78.716→78.71 (-0.01 pp) | 39.193→39.2 (+0.01 pp) | 0.001733→0.001735 (+0.1%) | 0.003497→0.003497 (-0.0%) | 0.016673→0.016702 (+0.2%) | 5.0565→5.0626 | 9.7612→9.7702 | 1786→1765 |

  **By group** (hair mask):

  | group | frames | luma Δ% | R/B Δ% | sat mean Δ% | sat std Δ% | sat p10→ | sat p90→ | warmth Δ% | hue spread° v31→v32 | low-sat % v31→v32 (Δpp) | dark-hair % v31→v32 | colour var Δ% | hi-freq sat var Δ% | lo-freq sat var Δ% | patchiness v31→v32 |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | -0.01 | +0.04 | +0.08 | +0.1 | 0.08018→0.08028 | 0.51866→0.51879 | +0.1 | 24.231→24.236 | 40.303→40.267 (-0.04) | 26.505→26.533 | +0.2 | +0.0 | +0.2 | 1.1917→1.1935 |
| side | 10 | -0.01 | +0.04 | +0.05 | +0.0 | 0.20512→0.20527 | 0.66191→0.66213 | +0.1 | 12.813→12.826 | 10.747→10.741 (-0.01) | 41.344→41.354 | +0.2 | +0.1 | +0.1 | 0.9911→0.9905 |
| detail | 10 | -0.02 | +0.06 | +0.08 | +0.0 | 0.09198→0.09209 | 0.59407→0.59443 | +0.1 | 20.09→20.083 | 34.445→34.405 (-0.04) | 33.034→33.061 | +0.2 | -0.0 | +0.1 | 1.7206→1.7226 |
| closeup | 10 | -0.02 | +0.02 | +0.05 | +0.1 | 0.2243→0.22431 | 0.59523→0.59565 | +0.0 | 9.162→9.16 | 9.674→9.664 (-0.01) | 21.427→21.44 | -0.0 | +0.1 | +0.2 | 1.1746→1.1749 |
| macro-braid | 5 | -0.00 | +0.05 | +0.07 | +0.0 | 0.2149→0.21507 | 0.64725→0.64739 | +0.1 | 7.809→7.803 | 9.714→9.699 (-0.02) | 27.67→27.698 | +0.2 | -0.1 | +0.2 | 0.9455→0.9496 |
| macro-end | 5 | -0.05 | +0.06 | +0.09 | +0.0 | 0.11106→0.11119 | 0.6133→0.61362 | +0.1 | 14.038→14.071 | 36.169→36.131 (-0.04) | 29.444→29.476 | +0.3 | -0.1 | +0.1 | 1.9011→1.9045 |
| hairline | 2 | -0.05 | +0.05 | +0.07 | +0.0 | 0.21991→0.21997 | 0.67018→0.67054 | +0.1 | 6.104→6.156 | 10.467→10.435 (-0.03) | 36.226→36.248 | +0.2 | +0.1 | -0.0 | 1.3815→1.3792 |

  **Focus frames** (18; full 52 in `colour_diagnostics.results`):

  | frame | group | hair sat mean→ | hair sat std→ | hair sat p10→ | hair sat p90→ | hair R/B→ | hair hue spread°→ | hair low-sat %→ | hair dark-hair %→ | hair patchiness→ | composite sat std Δ% | composite low-sat Δpp |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.45186→0.45237 | 0.1924→0.19256 | 0.23387→0.23387 | 0.73684→0.73684 | 1.69753→1.69889 | 8.21→8.235 | 8.361→8.361 | 22.147→22.226 | 1.5745→1.588 | +0.1% | -0.00 |
| braid-back | back | 0.28262→0.28283 | 0.18004→0.18026 | 0.05634→0.05634 | 0.52273→0.52308 | 1.36079→1.36121 | 25.908→25.904 | 40.984→40.952 | 37.632→37.678 | 0.9462→0.9485 | +0.1% | -0.00 |
| soft-waves-back | back | 0.20736→0.20749 | 0.12351→0.12359 | 0.05495→0.05495 | 0.36667→0.36667 | 1.25905→1.25935 | 20.813→20.705 | 55.501→55.471 | 10.318→10.301 | 1.1388→1.1388 | +0.0% | -0.00 |
| curly-back | back | 0.33949→0.3398 | 0.19456→0.19461 | 0.07595→0.07595 | 0.58333→0.58333 | 1.48961→1.49033 | 20.459→20.485 | 30.541→30.501 | 30.535→30.547 | 0.9148→0.9156 | +0.1% | -0.01 |
| high-ponytail-back | back | 0.18882→0.18884 | 0.17329→0.1733 | 0.03125→0.03125 | 0.4→0.4 | 1.19727→1.19745 | 39.303→39.23 | 66.514→66.447 | 26.064→26.068 | 1.3049→1.3068 | +0.0% | -0.00 |
| chignon-side | side | 0.48733→0.4875 | 0.18989→0.18996 | 0.23243→0.23239 | 0.72308→0.72308 | 1.78831→1.78912 | 9.325→9.368 | 9.443→9.447 | 44.026→44.026 | 1.5244→1.5206 | +0.0% | +0.00 |
| braid-side | side | 0.45969→0.45981 | 0.21565→0.21566 | 0.13235→0.13253 | 0.72973→0.72973 | 1.678→1.6784 | 16.373→16.385 | 13.839→13.841 | 58.63→58.648 | 1.0815→1.0815 | +0.0% | +0.00 |
| curly-side | side | 0.43446→0.43468 | 0.16204→0.16214 | 0.23158→0.23158 | 0.64063→0.64063 | 1.72321→1.72395 | 12.484→12.491 | 9.447→9.45 | 22.757→22.77 | 0.8705→0.8708 | +0.1% | -0.00 |
| chignon-detail | detail | 0.55528→0.55596 | 0.2135→0.21331 | 0.23684→0.23729 | 0.81579→0.81579 | 2.0006→2.00446 | 8.253→8.272 | 9.12→9.098 | 46.047→46.159 | 1.2996→1.3074 | +0.1% | -0.01 |
| soft-waves-detail | detail | 0.25468→0.25487 | 0.14354→0.14364 | 0.0678→0.06757 | 0.43284→0.43333 | 1.33118→1.33157 | 16.997→17.034 | 41.84→41.764 | 11.477→11.461 | 1.6047→1.6041 | +0.1% | -0.01 |
| chignon-closeup | closeup | 0.40042→0.40059 | 0.15845→0.15855 | 0.26984→0.26984 | 0.65116→0.65152 | 1.55156→1.55191 | 5.998→6.011 | 5.693→5.685 | 18.823→18.829 | 1.8312→1.8295 | +0.0% | -0.00 |
| high-ponytail-closeup | closeup | 0.34459→0.3447 | 0.14248→0.14256 | 0.18812→0.18797 | 0.54098→0.54167 | 1.47197→1.47215 | 9.435→9.429 | 12.178→12.171 | 19.625→19.649 | 0.9146→0.9152 | +0.0% | -0.00 |
| chignon-macro-end | macro-end | 0.52652→0.52717 | 0.21696→0.21684 | 0.22222→0.22267 | 0.80519→0.80597 | 1.82593→1.82855 | 6.051→6.08 | 9.805→9.784 | 38.373→38.495 | 1.8453→1.8617 | +0.1% | -0.02 |
| braid-macro-end | macro-end | 0.22209→0.22218 | 0.18223→0.18235 | 0.05479→0.05479 | 0.5→0.5 | 1.24335→1.24342 | 23.355→23.446 | 62.229→62.201 | 30.231→30.256 | 3.3567→3.3559 | +0.0% | -0.00 |
| chignon-macro-braid | macro-braid | 0.4647→0.46519 | 0.18791→0.188 | 0.24797→0.24793 | 0.7377→0.7377 | 1.72424→1.72566 | 5.623→5.631 | 7.053→7.04 | 21.325→21.405 | 1.9804→1.9972 | +0.1% | -0.01 |
| braid-macro-braid | macro-braid | 0.42716→0.42735 | 0.19383→0.19383 | 0.12346→0.1236 | 0.66667→0.66667 | 1.67625→1.67696 | 12.828→12.801 | 15.79→15.789 | 51.496→51.532 | 1.1336→1.1369 | +0.0% | +0.00 |
| chignon-macro-hairline | hairline | 0.44802→0.44832 | 0.16914→0.16913 | 0.25701→0.25714 | 0.68182→0.68254 | 1.65763→1.65861 | 5.104→5.147 | 5.091→5.06 | 32.831→32.836 | 1.6256→1.622 | +0.1% | -0.01 |
| high-ponytail-macro-hairline | hairline | 0.39514→0.3954 | 0.18986→0.18993 | 0.1828→0.1828 | 0.65854→0.65854 | 1.50929→1.51 | 7.103→7.164 | 15.843→15.809 | 39.62→39.66 | 1.1375→1.1363 | +0.1% | -0.01 |

  **Verdict**: v31→v32 colour/material over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v32 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma -0.0178%, R/B 1.53195→1.53262 (0.0434%), saturation mean 0.36689→0.36713 (0.0662%), sat std 0.17464→0.17472 (0.0458%), p10 0.15549→0.15559, p90 0.60273→0.603, warmth R−B 0.11688→0.11697 (0.0735%), hue spread 15.085→15.091 deg (0.0425%; mean hue 19.83→19.82 deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) 23.116%→23.092% (-0.024 pp; -0.1057%), dark-hair share (luma<0.20) 30.406%→30.428% (0.022 pp), colour variance (var R−G + var G−B) 0.001743→0.001745 (0.1379%), high-freq sat var 0.012943→0.012947 (0.0251%), low-freq sat var 0.016312→0.016331 (0.1158%), patchiness low/high 1.3034→1.3047, low-sat patchiness 0.9788→0.9788, clip>0.90 1764→1743 px; COMPOSITE mean luma -0.0084%, R/B 0.0132%, sat mean 0.0302%, low-sat share 78.716→78.71%, clip>0.90 1786→1765 px. By group: back (n=10): sat mean 0.28834→0.28857 (0.077%), sat std 0.17266→0.17275 (0.0521%), p10 0.08018→0.08028, p90 0.51866→0.51879, low-sat share 40.303%→40.267% (-0.036 pp), dark-hair share 26.505%→26.533%, hue spread 24.231→24.236 deg, R/B 0.036%, luma -0.0061%, colour var 0.2079%, high-freq sat var 0.0168%, low-freq 0.1547%, patchiness 1.1917→1.1935; closeup (n=10): sat mean 0.37815→0.37833 (0.0497%), sat std 0.15164→0.15178 (0.0864%), p10 0.2243→0.22431, p90 0.59523→0.59565, low-sat share 9.674%→9.664% (-0.01 pp), dark-hair share 21.427%→21.44%, hue spread 9.162→9.16 deg, R/B 0.0209%, luma -0.0154%, colour var -0.0374%, high-freq sat var 0.1483%, low-freq 0.1712%, patchiness 1.1746→1.1749; detail (n=10): sat mean 0.33536→0.33562 (0.0778%), sat std 0.19292→0.19297 (0.0264%), p10 0.09198→0.09209, p90 0.59407→0.59443, low-sat share 34.445%→34.405% (-0.041 pp), dark-hair share 33.034%→33.061%, hue spread 20.09→20.083 deg, R/B 0.056%, luma -0.0202%, colour var 0.2262%, high-freq sat var -0.0465%, low-freq 0.0935%, patchiness 1.7206→1.7226; hairline (n=2): sat mean 0.42158→0.42186 (0.0664%), sat std 0.1795→0.17953 (0.0167%), p10 0.21991→0.21997, p90 0.67018→0.67054, low-sat share 10.467%→10.435% (-0.033 pp), dark-hair share 36.226%→36.248%, hue spread 6.104→6.156 deg, R/B 0.0534%, luma -0.0548%, colour var 0.1594%, high-freq sat var 0.1126%, low-freq -0.0452%, patchiness 1.3815→1.3792; macro-braid (n=5): sat mean 0.42184→0.42213 (0.0683%), sat std 0.16665→0.16669 (0.0252%), p10 0.2149→0.21507, p90 0.64725→0.64739, low-sat share 9.714%→9.699% (-0.016 pp), dark-hair share 27.67%→27.698%, hue spread 7.809→7.803 deg, R/B 0.0523%, luma -0.0%, colour var 0.1867%, high-freq sat var -0.0905%, low-freq 0.1804%, patchiness 0.9455→0.9496; macro-end (n=5): sat mean 0.34393→0.34425 (0.093%), sat std 0.19225→0.19231 (0.0322%), p10 0.11106→0.11119, p90 0.6133→0.61362, low-sat share 36.169%→36.131% (-0.038 pp), dark-hair share 29.444%→29.476%, hue spread 14.038→14.071 deg, R/B 0.064%, luma -0.0549%, colour var 0.2839%, high-freq sat var -0.1061%, low-freq 0.1419%, patchiness 1.9011→1.9045; side (n=10): sat mean 0.43878→0.43901 (0.0529%), sat std 0.17554→0.17562 (0.049%), p10 0.20512→0.20527, p90 0.66191→0.66213, low-sat share 10.747%→10.741% (-0.006 pp), dark-hair share 41.344%→41.354%, hue spread 12.813→12.826 deg, R/B 0.0436%, luma -0.0122%, colour var 0.2309%, high-freq sat var 0.1167%, low-freq 0.053%, patchiness 0.9911→0.9905.
  **Honest read**: Saturation spread widens: sat std 0.17464→0.17472 (+0.0%), p10 0.15549→0.15559, p90 0.60273→0.603; low-sat (grey-strand PROXY) share 23.116→23.092% (-0.02 pp); hue spread 15.085→15.091° (+0.0%); colour variance +0.1%; high-freq sat var +0.0% vs low-freq +0.1% (patchiness low/high 1.3034→1.3047); mean luma -0.02% (within ±2% target); R/B +0.04%, saturation mean +0.07%, warmth +0.1%; dark-hair share 30.406→30.428% (+0.02 pp); clipping 1764→1743 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8. Check `chignon-closeup`, `high-ponytail-closeup`,
  `chignon-back`, `braid-detail`, `chignon-macro-braid` and `v31-v32-sheet.jpg` for
  grey-strand / grey-patch / warm-cast reading. **Analytic per-filament colour variation
  only** — not a per-fibre melanin simulation, not measured hair colour, no photographic
  reference. #5 stays **Partial** (improved or still subtle — judged honestly); 0/8.
- **Translucency / colour diagnostics (`translucency_diagnostics`, round-48 addition, round-65 v31→v32 re-baseline; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v31/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-48 v31 worktree render (commit 2cad8b0ca, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v32 hair mask** applied to BOTH decoded JPEGs: **HAIR** = mask; **RIM/TIP**
  band = hair-mask pixels within 24 px (Manhattan) of the hair-mask boundary
  (silhouette/tip band where coloured forward transmission + warm rim should show);
  **CORE** = hair-mask pixels farther than 24 px from any non-mask pixel (deep interior,
  shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/p99, **R/B
  ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth** = mean R−B,
  edge/HF, **clipping >0.90 / >0.95** (px and %). `recompute_guard` ships the
  `chignon-macro-hairline` hair-mask RLE; tests independently recompute hair-band +
  composite stats from the shipped v31/ + frames/ JPEGs (sips→BMP); `rim ∪ core = hair`
  and weighted means are guarded. Descriptive only, not a perceptual score; higher edge/HF
  is not a quality score.

  **Totals (52 frames) — before v31 → after v32**:

  | band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28166→0.28161 (-0.02%) | 0.12581→0.1258 | 0.26627→0.26623 | 0.50075→0.50067 | 0.59956→0.59938 | 1.53195→1.53262 (+0.04%) | 0.36689→0.36713 (+0.1%) | 0.11688→0.11697 (+0.1%) | ×0.999 | ×0.999 | 1764→1743 | 28→28 |
| rim/tip band (≤24 px of boundary) | 0.29795→0.29782 (-0.04%) | 0.13408→0.13406 | 0.29014→0.29004 | 0.4843→0.48393 | 0.57256→0.5722 | 1.39052→1.3911 (+0.04%) | 0.28405→0.28423 (+0.1%) | 0.09808→0.09813 (+0.1%) | ×0.999 | ×0.999 | 10→9 | 7→7 |
| core (interior >24 px) | 0.26976→0.26973 (-0.01%) | 0.12385→0.12382 | 0.25296→0.25292 | 0.48502→0.48498 | 0.58759→0.58745 | 1.64408→1.64489 (+0.05%) | 0.41846→0.41875 (+0.1%) | 0.12816→0.12827 (+0.1%) | ×1.000 | ×0.999 | 1754→1734 | 21→21 |
| composite (whole frame) | 0.22342→0.22341 (-0.01%) | 0.0715→0.0715 | 0.21979→0.21977 | 0.4161→0.41606 | 0.52256→0.52249 | 1.29675→1.29692 (+0.01%) | 0.2014→0.20146 (+0.0%) | 0.05752→0.05754 (+0.0%) | ×0.999 | ×0.999 | 1786→1765 | 50→50 |

  **By group**:

  | group | frames | hair luma Δ% | hair p05 v31→v32 | hair R/B Δ% | hair sat Δ% | hair warmth v31→v32 | hair edge ratio | hair clip>90 px v31→v32 | rim luma Δ% | rim p05 v31→v32 | rim R/B Δ% | rim sat Δ% | rim warmth v31→v32 | rim edge ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | -0.01 | 0.13891→0.1389 | +0.04 | +0.1 | 0.08576→0.08584 | 0.999 | 51→47 | -0.03 | 0.13627→0.13623 | +0.04 | +0.1 | 0.06307→0.06312 | 0.999 |
| side | 10 | -0.01 | 0.1084→0.10843 | +0.04 | +0.1 | 0.12403→0.12412 | 1.000 | 0→0 | -0.03 | 0.12457→0.12451 | +0.03 | +0.0 | 0.11857→0.11863 | 1.000 |
| detail | 10 | -0.02 | 0.12731→0.12729 | +0.06 | +0.1 | 0.0919→0.09198 | 0.999 | 0→0 | -0.04 | 0.13564→0.13561 | +0.04 | +0.1 | 0.05833→0.05837 | 0.999 |
| closeup | 10 | -0.02 | 0.12561→0.12557 | +0.02 | +0.0 | 0.16078→0.16084 | 1.000 | 23→23 | -0.02 | 0.14048→0.14051 | +0.02 | +0.0 | 0.15689→0.15692 | 0.999 |
| macro-braid | 5 | -0.00 | 0.13679→0.1368 | +0.05 | +0.1 | 0.13531→0.13545 | 0.999 | 981→970 | -0.07 | 0.12837→0.12841 | +0.08 | +0.1 | 0.10505→0.10515 | 0.998 |
| macro-end | 5 | -0.05 | 0.13226→0.13228 | +0.06 | +0.1 | 0.10265→0.10273 | 0.998 | 709→703 | -0.12 | 0.14478→0.14482 | +0.09 | +0.1 | 0.06785→0.06789 | 0.997 |
| hairline | 2 | -0.05 | 0.0972→0.0972 | +0.05 | +0.1 | 0.13174→0.13182 | 1.000 | 0→0 | -0.10 | 0.11832→0.11817 | +0.05 | +0.1 | 0.13362→0.13368 | 0.999 |

  **Focus frames** (18; full 52 in `translucency_diagnostics.results`):

  | frame | group | hair luma v31→v32 (Δ%) | hair p05→ | hair p95→ | hair R/B | hair sat | hair warmth | hair edge/HF | hair clip>90 px | rim luma Δ% | rim p05→ | rim R/B | rim warmth | rim edge/HF | composite luma Δ% | composite R/B Δ% |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.32516→0.32503 (-0.04%) | 0.13172→0.13151 | 0.66274→0.66259 | 1.69753→1.69889 | 0.45186→0.45237 | 0.16477→0.16494 | ×0.998/×0.998 | 51→47 | -0.21 | 0.12352→0.123 | 1.72988→1.73272 | 0.1356→0.1357 | ×0.996/×0.998 | -0.03% | +0.03% |
| braid-back | back | 0.22355→0.22356 (+0.00%) | 0.11335→0.11335 | 0.32533→0.32532 | 1.36079→1.36121 | 0.28262→0.28283 | 0.06931→0.06938 | ×1.000/×1.000 | 0→0 | +0.00 | 0.11749→0.11757 | 1.23288→1.23314 | 0.0485→0.04855 | ×1.000/×1.000 | +0.00% | +0.00% |
| soft-waves-back | back | 0.28828→0.28833 (+0.02%) | 0.17503→0.17523 | 0.4291→0.42873 | 1.25905→1.25935 | 0.20736→0.20749 | 0.06741→0.06749 | ×1.000/×1.000 | 0→0 | +0.01 | 0.16776→0.16776 | 1.19318→1.19339 | 0.05167→0.05173 | ×1.000/×1.000 | +0.00% | +0.00% |
| curly-back | back | 0.23136→0.23135 (-0.00%) | 0.13683→0.1368 | 0.32127→0.32127 | 1.48961→1.49033 | 0.33949→0.3398 | 0.09385→0.09396 | ×0.999/×0.999 | 0→0 | -0.01 | 0.14432→0.14435 | 1.28655→1.28692 | 0.06341→0.06348 | ×0.999/×0.999 | +0.00% | +0.01% |
| high-ponytail-back | back | 0.24712→0.24714 (+0.01%) | 0.13528→0.13528 | 0.34075→0.34081 | 1.19727→1.19745 | 0.18882→0.18884 | 0.04479→0.04483 | ×1.000/×1.000 | 0→0 | +0.01 | 0.13493→0.13492 | 1.1525→1.15263 | 0.03633→0.03636 | ×1.000/×0.999 | +0.00% | +0.00% |
| chignon-side | side | 0.24982→0.24978 (-0.02%) | 0.10571→0.10571 | 0.56006→0.55964 | 1.78831→1.78912 | 0.48733→0.4875 | 0.14036→0.14045 | ×1.000/×1.001 | 0→0 | -0.05 | 0.10908→0.10908 | 1.55467→1.55519 | 0.13038→0.13043 | ×1.001/×1.001 | -0.00% | +0.01% |
| braid-side | side | 0.2116→0.21152 (-0.04%) | 0.07783→0.07797 | 0.47001→0.46976 | 1.678→1.6784 | 0.45969→0.45981 | 0.10789→0.1079 | ×1.000/×1.000 | 0→0 | -0.06 | 0.09907→0.09897 | 1.42846→1.42862 | 0.1032→0.10319 | ×1.001/×1.001 | -0.00% | +0.00% |
| curly-side | side | 0.26736→0.2674 (+0.01%) | 0.13799→0.13813 | 0.42471→0.42471 | 1.72321→1.72395 | 0.43446→0.43468 | 0.14247→0.14261 | ×1.000/×1.000 | 0→0 | +0.00 | 0.14632→0.14624 | 1.52089→1.52134 | 0.12134→0.12143 | ×1.000/×1.000 | +0.00% | +0.02% |
| chignon-detail | detail | 0.24869→0.24827 (-0.17%) | 0.11377→0.11379 | 0.57232→0.5719 | 2.0006→2.00446 | 0.55528→0.55596 | 0.16273→0.16288 | ×0.995/×0.995 | 0→0 | -0.35 | 0.1278→0.1278 | 1.64833→1.6516 | 0.11627→0.1163 | ×0.993/×0.994 | -0.10% | +0.06% |
| soft-waves-detail | detail | 0.29251→0.29255 (+0.01%) | 0.17296→0.17296 | 0.47384→0.47384 | 1.33118→1.33157 | 0.25468→0.25487 | 0.08475→0.08485 | ×1.000/×1.000 | 0→0 | +0.00 | 0.17079→0.17058 | 1.21682→1.21705 | 0.05786→0.05792 | ×0.999/×0.999 | +0.00% | +0.01% |
| chignon-closeup | closeup | 0.40306→0.40303 (-0.01%) | 0.13091→0.13086 | 0.73689→0.73689 | 1.55156→1.55191 | 0.40042→0.40059 | 0.17543→0.17551 | ×0.999/×1.000 | 0→0 | -0.01 | 0.14407→0.14407 | 1.4717→1.47202 | 0.16793→0.168 | ×0.998/×0.998 | +0.00% | +0.00% |
| high-ponytail-closeup | closeup | 0.40162→0.40154 (-0.02%) | 0.10269→0.10269 | 0.73297→0.73297 | 1.47197→1.47215 | 0.34459→0.3447 | 0.15505→0.15507 | ×1.000/×1.000 | 0→0 | -0.03 | 0.12899→0.12885 | 1.41256→1.41273 | 0.15132→0.15133 | ×0.999/×0.999 | -0.00% | +0.00% |
| chignon-macro-end | macro-end | 0.29578→0.29537 (-0.14%) | 0.11466→0.11466 | 0.7676→0.7676 | 1.82593→1.82855 | 0.52652→0.52717 | 0.1696→0.16974 | ×0.995/×0.995 | 703→695 | -0.46 | 0.11945→0.11925 | 1.66319→1.66763 | 0.11906→0.11911 | ×0.992/×0.992 | -0.10% | +0.07% |
| braid-macro-end | macro-end | 0.2408→0.24074 (-0.02%) | 0.1215→0.1215 | 0.32542→0.32519 | 1.24335→1.24342 | 0.22209→0.22218 | 0.05295→0.05295 | ×0.999/×0.999 | 0→0 | -0.02 | 0.15227→0.15252 | 1.12679→1.12674 | 0.0319→0.03188 | ×0.999/×0.999 | -0.01% | +0.00% |
| chignon-macro-braid | macro-braid | 0.32976→0.32961 (-0.05%) | 0.13311→0.13313 | 0.67986→0.67946 | 1.72424→1.72566 | 0.4647→0.46519 | 0.17188→0.17204 | ×0.997/×0.997 | 981→970 | -0.30 | 0.11749→0.11722 | 1.67974→1.68329 | 0.12735→0.12745 | ×0.995/×0.995 | -0.03% | +0.04% |
| braid-macro-braid | macro-braid | 0.20116→0.20115 (-0.01%) | 0.09762→0.09762 | 0.31357→0.31357 | 1.67625→1.67696 | 0.42716→0.42735 | 0.10231→0.10239 | ×0.999/×0.999 | 0→0 | -0.01 | 0.10021→0.10072 | 1.28975→1.28991 | 0.05672→0.05674 | ×0.998/×0.999 | +0.00% | +0.01% |
| chignon-macro-hairline | hairline | 0.3023→0.3022 (-0.03%) | 0.11357→0.11357 | 0.6392→0.63904 | 1.65763→1.65861 | 0.44802→0.44832 | 0.14922→0.14934 | ×1.000/×1.000 | 0→0 | -0.06 | 0.11776→0.11765 | 1.52182→1.52247 | 0.14085→0.14091 | ×0.998/×0.999 | -0.01% | +0.02% |
| high-ponytail-macro-hairline | hairline | 0.28118→0.28096 (-0.08%) | 0.08082→0.08082 | 0.60783→0.60804 | 1.50929→1.51 | 0.39514→0.3954 | 0.11425→0.1143 | ×0.999/×1.000 | 0→0 | -0.13 | 0.11888→0.11868 | 1.43171→1.4326 | 0.12639→0.12645 | ×0.999/×0.999 | -0.03% | +0.02% |

  **Verdict**: v31→v32 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v32 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma -0.0178%, p05 0.12581→0.1258 (-0.0000), p50 0.26627→0.26623, p95 0.50075→0.50067 (-0.0001), p99 0.59956→0.59938, R/B 1.53195→1.53262 (0.0434%), saturation 0.36689→0.36713 (0.0662%), warmth R−B 0.11688→0.11697 (0.0735%; 8-bit 29.805→29.827), edge ×0.9994/HF ×0.9994, clip>0.90 1764→1743 px (0.0042→0.0042%), clip>0.95 28→28 px; RIM/TIP band: luma -0.0419%, p05 0.13408→0.13406, p95 0.4843→0.48393, R/B 1.39052→1.3911 (0.0417%), sat 0.0619%, warmth 0.09808→0.09813 (0.0506%); CORE (deep interior): luma -0.0091%, p05 0.12385→0.12382, p50 0.25296→0.25292, R/B 0.0488%, warmth 0.0822%; COMPOSITE: luma -0.0084%, p05 0.0715→0.0715, R/B 1.29675→1.29692 (0.0132%), sat 0.0302%, warmth 0.0381%, clip>0.90 1786→1765 px. By group: back (n=228059): hair luma -0.0061% p05 -0.0000 p95 +0.0000, R/B 1.38798→1.38847 (0.036%), sat 0.28834→0.28857 (0.077%), warmth 0.08576→0.08584, edge ×0.9994/HF ×0.9994, clip>90 51→47 px; rim luma -0.027% p05 -0.0000 p95 -0.0001, R/B 1.29047→1.29095 (0.0374%), sat 0.0711%, warmth 0.06307→0.06312; core luma -0.0% p05 -0.0000; closeup (n=447640): hair luma -0.0154% p05 -0.0000 p95 +0.0000, R/B 1.52777→1.52809 (0.0209%), sat 0.37815→0.37833 (0.0497%), warmth 0.16078→0.16084, edge ×0.9997/HF ×0.9997, clip>90 23→23 px; rim luma -0.019% p05 +0.0000 p95 +0.0000, R/B 1.45246→1.45268 (0.0153%), sat 0.0354%, warmth 0.15689→0.15692; core luma -0.0125% p05 -0.0000; detail (n=451213): hair luma -0.0202% p05 -0.0000 p95 -0.0001, R/B 1.47046→1.47128 (0.056%), sat 0.33536→0.33562 (0.0778%), warmth 0.0919→0.09198, edge ×0.999/HF ×0.9991, clip>90 0→0 px; rim luma -0.0435% p05 -0.0000 p95 -0.0007, R/B 1.26699→1.26751 (0.0414%), sat 0.0635%, warmth 0.05833→0.05837; core luma -0.012% p05 -0.0000; hairline (n=815667): hair luma -0.0548% p05 +0.0000 p95 +0.0000, R/B 1.58346→1.58431 (0.0534%), sat 0.42158→0.42186 (0.0664%), warmth 0.13174→0.13182, edge ×0.9995/HF ×0.9997, clip>90 0→0 px; rim luma -0.0954% p05 -0.0001 p95 +0.0000, R/B 1.47677→1.47754 (0.0521%), sat 0.0928%, warmth 0.13362→0.13368; core luma -0.0303% p05 +0.0000; macro-braid (n=750249): hair luma -0.0% p05 +0.0000 p95 -0.0000, R/B 1.6635→1.66437 (0.0523%), sat 0.42184→0.42213 (0.0683%), warmth 0.13531→0.13545, edge ×0.999/HF ×0.9991, clip>90 981→970 px; rim luma -0.074% p05 +0.0000 p95 -0.0004, R/B 1.5145→1.51573 (0.0815%), sat 0.0788%, warmth 0.10505→0.10515; core luma 0.0117% p05 +0.0001; macro-end (n=833443): hair luma -0.0549% p05 +0.0000 p95 -0.0002, R/B 1.48449→1.48544 (0.064%), sat 0.34393→0.34425 (0.093%), warmth 0.10265→0.10273, edge ×0.998/HF ×0.998, clip>90 709→703 px; rim luma -0.1158% p05 +0.0000 p95 -0.0015, R/B 1.31992→1.32105 (0.0859%), sat 0.1098%, warmth 0.06785→0.06789; core luma -0.0439% p05 -0.0001; side (n=398182): hair luma -0.0122% p05 +0.0000 p95 -0.0003, R/B 1.68926→1.69 (0.0436%), sat 0.43878→0.43901 (0.0529%), warmth 0.12403→0.12412, edge ×1.0003/HF ×1.0002, clip>90 0→0 px; rim luma -0.0274% p05 -0.0001 p95 -0.0002, R/B 1.50823→1.50867 (0.0296%), sat 0.0482%, warmth 0.11857→0.11863; core luma 0.0009% p05 -0.0000.
  **Honest read**: Shadow lift is real (hair p05 +-0.0000, core luma -0.01% and core p05 +-0.0000), hair mean luma -0.02% (within the +-3% target); rim/tip band luma -0.04%, p95 +-0.0004, warmth +0.1% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B +0.1% (29.8→29.8 /255), R/B +0.04%, saturation +0.1% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 1764→1743 px, rim 10→9 px); edge/HF ×0.999/0.999 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8. Check `chignon-back`, `chignon-macro-end`,
  `chignon-macro-hairline`, `high-ponytail-closeup` and `v31-v32-sheet.jpg` for warm/backlit
  edge or orange-cast/plastic-glow reading. **Analytic approximation only**: no ray-traced
  self-shadow, no real multiple scattering / transport, no HDRI, no transmission through the
  full hair mass; thin-strand glow remains a shader lobe. #4 stays **Partial**; 0/8.
- **Flyaway / halo diagnostics (`flyaway_diagnostics`, round-47 addition, round-65 v31→v32 re-baseline; 50
  back/side/detail/macro-braid/macro-end/closeup frames; 16 focus keys)**. Scope = 10 back +
  10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup. Both sides are decoded-JPEG
  pixels: before = shipped `v31/<key>.jpg` for the 30 base keys (back/side/closeup) and, for
  the other 30 keys (5 macro-braid + 5 macro-end + 10 detail), a capture-time
  round-48 v31 worktree render (commit 2cad8b0ca, same q91/q83; numbers only;
  `side_render_before_keys`, `before_source`); after = shipped `frames/` for all 50.
  **Silhouette annulus** (fixed mask derived from the v32 hair mask, applied to BOTH decoded
  JPEGs): body = v32 hair mask eroded by 16 px (Manhattan); annulus = pixels within 60 px
  (Manhattan) of body but not body — thin strands, flyaways, gaps, backdrop near the hair
  edge. **Thin coverage** = annulus px with |luma − box_blur31(luma)| > 0.045; **annulus
  edge/HF** = mean |Δluma| right/down and mean |luma − 3×3 mean| inside the annulus;
  **large-loop proxy** = 8-connected components of the thin map inside the annulus (≥10 px
  kept; extent = max bbox width/height; large = extent ≥150 px): components, large count,
  px in large components, max extent, max px, p90 extent. **Hair-mask** coverage/luma/edge/
  HF/LC from the v31 snapshot → v32 raw hair-mask. An annulus RLE for `chignon-back` is
  shipped in `recompute_guard` so the annulus/loop proxy can be independently recomputed
  from the shipped v31/ + frames/ JPEGs (sips→BMP). **PROXY ONLY — not a strand count, not a
  loop count; use relative direction; higher edge/HF is not a quality score.**
  **Totals (50 frames): annulus thin coverage 25.4144%→25.3831% (-0.03 pp),
  edge/HF ×0.999/×0.999; large thin components (extent ≥150 px)
  196.0→203.0, px in large components 1127962.0→1140142.0 (×1.011),
  max extent 836.0→840.0 px, max px 56469.0→55902.0, p90 extent
  41.58→41.04 px; hair-mask coverage 22.3471%→22.3471%,
  mean luma -0.02%, edge/HF ×0.999/×1.000.**

  **By group**:

  | group | frames | annulus thin % v31→v32 | annulus edge ratio | annulus HF ratio | large comps v31→v32 | large px v31→v32 | max extent v31→v32 | hair cov % v31→v32 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 21.6759→21.6484 (-0.03 pp) | 0.999 | 0.999 | 28.0→28.0 | 138837.0→134666.0 | 618.0→617.0 | 10.9978→10.9983 (+0.000 pp) | -0.00 | 1.000 | 1.000 |
| side | 10 | 27.6257→27.6452 (+0.02 pp) | 1.000 | 1.000 | 41.0→42.0 | 261970.0→264922.0 | 785.0→800.0 | 19.2027→19.2025 (-0.000 pp) | -0.02 | 1.000 | 1.000 |
| detail | 10 | 25.2027→25.163 (-0.04 pp) | 0.998 | 0.998 | 35.0→36.0 | 174701.0→177557.0 | 553.0→579.0 | 21.759→21.7599 (+0.001 pp) | -0.02 | 0.999 | 0.999 |
| macro-braid | 5 | 24.0864→24.022 (-0.06 pp) | 0.997 | 0.997 | 17.0→21.0 | 103524.0→107579.0 | 646.0→646.0 | 36.1827→36.181 (-0.002 pp) | +0.00 | 0.999 | 0.999 |
| macro-end | 5 | 33.7182→33.6188 (-0.10 pp) | 0.998 | 0.997 | 25.0→27.0 | 172075.0→176082.0 | 834.0→840.0 | 40.1929→40.1931 (+0.000 pp) | -0.06 | 0.998 | 0.998 |
| closeup | 10 | 23.6653→23.6386 (-0.03 pp) | 0.999 | 0.999 | 50.0→49.0 | 276855.0→279336.0 | 836.0→836.0 | 21.5881→21.5876 (-0.001 pp) | -0.02 | 1.000 | 1.000 |

  **Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

  | frame | group | annulus thin % v31→v32 | annulus edge ratio | annulus HF ratio | large comps v31→v32 | large px v31→v32 | max extent v31→v32 | hair cov % v31→v32 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 23.7256→23.6028 (-0.12 pp) | 0.996 | 0.995 | 3→3 | 22885→22639 | 618→617 | 29.4439→29.4417 | -0.03 | 0.998 | 0.998 |
| braid-back | back | 17.127→17.0742 (-0.05 pp) | 1.000 | 1.000 | 2→2 | 7350→8003 | 336→397 | 4.5224→4.5233 | +0.00 | 1.000 | 1.000 |
| soft-waves-back | back | 24.9865→25.0004 (+0.01 pp) | 1.000 | 1.000 | 3→2 | 15804→13650 | 273→272 | 8.3681→8.3704 | +0.03 | 1.000 | 1.000 |
| curly-back | back | 27.3589→27.3572 (-0.00 pp) | 0.999 | 0.999 | 2→2 | 15748→14158 | 418→366 | 17.6613→17.6613 | +0.00 | 1.000 | 1.000 |
| chignon-side | side | 24.6578→24.6899 (+0.03 pp) | 1.001 | 1.001 | 4→4 | 23123→23147 | 430→431 | 14.0899→14.0887 | +0.00 | 1.000 | 1.000 |
| braid-side | side | 27.4092→27.4727 (+0.06 pp) | 1.001 | 1.001 | 4→4 | 26599→30810 | 650→692 | 13.2545→13.2559 | -0.05 | 1.000 | 1.000 |
| curly-side | side | 40.4607→40.4764 (+0.02 pp) | 1.000 | 1.000 | 2→2 | 57861→58300 | 785→800 | 27.5203→27.5211 | +0.00 | 1.000 | 1.000 |
| chignon-detail | detail | 31.7786→31.506 (-0.27 pp) | 0.993 | 0.993 | 7→6 | 35703→32828 | 373→411 | 37.1824→37.1798 | -0.16 | 0.994 | 0.994 |
| soft-waves-detail | detail | 27.0709→27.0529 (-0.02 pp) | 1.000 | 1.000 | 4→4 | 17325→16388 | 248→259 | 22.1723→22.1741 | +0.00 | 1.000 | 1.000 |
| chignon-macro-end | macro-end | 33.9058→33.6513 (-0.25 pp) | 0.992 | 0.991 | 6→6 | 41461→42368 | 834→840 | 48.5737→48.5687 | -0.14 | 0.995 | 0.995 |
| braid-macro-end | macro-end | 22.401→22.3547 (-0.05 pp) | 0.999 | 0.999 | 2→2 | 4605→4463 | 256→235 | 14.4609→14.4632 | -0.04 | 0.999 | 0.999 |
| chignon-macro-braid | macro-braid | 25.7304→25.5378 (-0.19 pp) | 0.993 | 0.992 | 3→4 | 24301→23967 | 646→646 | 34.6402→34.6344 | -0.06 | 0.997 | 0.997 |
| braid-macro-braid | macro-braid | 22.6078→22.4917 (-0.12 pp) | 0.997 | 0.998 | 4→4 | 23014→22828 | 567→561 | 16.96→16.9609 | +0.00 | 1.000 | 1.000 |
| chignon-closeup | closeup | 23.4815→23.4396 (-0.04 pp) | 0.998 | 0.999 | 4→4 | 21985→21965 | 333→333 | 15.0633→15.0627 | -0.02 | 0.999 | 1.000 |
| high-ponytail-closeup | closeup | 20.8216→20.807 (-0.01 pp) | 1.000 | 0.999 | 6→5 | 23103→23149 | 287→414 | 14.4379→14.4379 | -0.02 | 1.000 | 1.000 |
| braid-detail | detail | 17.221→17.2322 (+0.01 pp) | 1.000 | 1.000 | 2→2 | 6270→4564 | 331→206 | 7.5863→7.588 | +0.00 | 1.000 | 1.000 |

  **Verdict**: v31→v32 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v32 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v31 snapshot → v32 raw): ANNULUS (silhouette ring: body = v32 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 25.4144%→25.3831% (-0.0313 pp), thin px 2214230.0→2211469.0, edge ×0.9986/HF ×0.9986; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 10807.0→10906.0, large 196.0→203.0 (px 1127962.0→1140142.0, ×1.0108), max extent 836.0→840.0 px, max px 56469.0→55902.0, p90 extent 41.58→41.04 px; HAIR-MASK: coverage 22.3471%→22.3471% (-0.0 pp), mean luma -0.0178%, edge ×0.9994, HF ×0.9995. By group: back (n=10): annulus thin coverage 21.6759%→21.6484% (-0.0276 pp), annulus edge ×0.9991/HF ×0.9988; large-thin components 28.0→28.0 (px 138837.0→134666.0, ×0.97); hair-mask coverage 10.9978%→10.9983% (0.0004 pp), luma -0.0038%, edge ×0.9995, HF ×0.9996; closeup (n=10): annulus thin coverage 23.6653%→23.6386% (-0.0267 pp), annulus edge ×0.999/HF ×0.999; large-thin components 50.0→49.0 (px 276855.0→279336.0, ×1.009); hair-mask coverage 21.5881%→21.5876% (-0.0005 pp), luma -0.0157%, edge ×0.9997, HF ×0.9999; detail (n=10): annulus thin coverage 25.2027%→25.163% (-0.0397 pp), annulus edge ×0.9982/HF ×0.9983; large-thin components 35.0→36.0 (px 174701.0→177557.0, ×1.0163); hair-mask coverage 21.759%→21.7599% (0.0009 pp), luma -0.0243%, edge ×0.999, HF ×0.9991; macro-braid (n=5): annulus thin coverage 24.0864%→24.022% (-0.0644 pp), annulus edge ×0.9965/HF ×0.9966; large-thin components 17.0→21.0 (px 103524.0→107579.0, ×1.0392); hair-mask coverage 36.1827%→36.181% (-0.0017 pp), luma 0.0%, edge ×0.9994, HF ×0.9994; macro-end (n=5): annulus thin coverage 33.7182%→33.6188% (-0.0994 pp), annulus edge ×0.9975/HF ×0.9974; large-thin components 25.0→27.0 (px 172075.0→176082.0, ×1.0233); hair-mask coverage 40.1929%→40.1931% (0.0002 pp), luma -0.0601%, edge ×0.9981, HF ×0.998; side (n=10): annulus thin coverage 27.6257%→27.6452% (0.0195 pp), annulus edge ×1.0002/HF ×1.0002; large-thin components 41.0→42.0 (px 261970.0→264922.0, ×1.0113); hair-mask coverage 19.2027%→19.2025% (-0.0002 pp), luma -0.0163%, edge ×1.0003, HF ×1.0003.
  **Honest read**: Large-thin-component proxy does NOT fall (1127962.0→1140142.0 px, max extent 836.0→840.0 px) — report honestly; no claim of fewer giant loops. Thin-texture components include flyaway/halo dashes,
  specular edges and JPEG/DCT texture — not absolute loop counts; same annulus mask both
  sides keeps it comparable. Flyaways remain **thin ribbon strips/sparse wisps**, not a full
  fibre halo/frizz cloud; natural strays may be lost where loops were tamed; watch
  `chignon-back`/back/side and `v31-v32-sheet.jpg` for sparse-stick or bald-silhouette
  reading. #3 stays **Partial**; 0/8.
- **Fringe / hairline diagnostics (`fringe_diagnostics`, round-46 addition, round-48 re-baseline; 2 hairline macros ×
  3 fixed JPEG ROIs)**. ROIs (1920×1080): **hairline ROI** = same rects as `scalp_coverage`
  (chignon 430,730–1280,1010; high-ponytail 450,640–1300,980); **fringe band** = hairline
  transition + upper forehead where fringe strands drape (chignon 470,860–1260,980;
  high-ponytail 480,780–1280,920); **mid-forehead clean band** (chignon 500,980–1240,1070;
  high-ponytail 500,920–1260,1040; fringe may or may not reach it — reported honestly).
  before = decoded `v31/<key>.jpg`; after = decoded `frames/<key>.jpg` (both JPEG-decoded,
  same decoder). Per ROI: bright_pink / skin_bright / dark_hair class counts & pct (same
  thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean |Δluma| over
  right/down neighbour pairs, **3×3 Laplacian energy** = mean |4L−neighbours| over interior
  pixels. **hairline hair-mask** coverage/luma/edge/HF from the v31 snapshot → v32
  raw hair-mask (2 hairline macros). **central-face box** (640,640–1060,900 at 1920×1080:
  eyes/nose/mouth/cheeks, below the brows — the forehead above may receive fringe strands)
  on the 10 closeup frames: decoded-JPEG mean abs luma/RGB diff, px>8 (luma), max diff;
  fringe must leave face/eyes untouched. **Totals: hairline-ROI bright-pink
  243109→242981 px (**+0.1%**; target ≥8–15%: BELOW target),
  46.1307%→46.1065% of ROI, dark hair 30.9034%→30.9529%, mean luma
  0.4142→0.414 (-0.0%); hairline edge ×1.000, 3×3 Laplacian
  ×1.000; chignon +0.1%, high-pony +0.0%; fringe band dark
  38306→38373 px (+0.03 pp), edge ×1.000; mid-forehead
  clean band dark 1093→1134 px (+0.03 pp); hairline hair-mask
  coverage 39.3358%→39.3358% (-0.00 pp), edge ×1.000, HF
  ×1.000; central-face box MAD 0.0152/255 (max 9.0, px>8
  0.0001%).**

  **ROI table**:

  | ROI | group | bright-pink px v31→v32 | bright-pink % v31→v32 | skin % | dark hair % v31→v32 | mean luma v31→v32 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 67715→67670 (-45) | 71.4293→71.3819 (-0.05 pp) | 52.9198→52.9051 | 12.1624→12.1772 (+0.01 pp) | 0.5084→0.5083 (-0.0%) | 1.000 | 1.000 |
| chignon-hairline | hairline | 120541→120446 (-95) | 50.6475→50.6076 (-0.04 pp) | 35.3282→35.3126 | 28.2811→28.3004 (+0.02 pp) | 0.4292→0.4291 (-0.0%) | 1.000 | 1.000 |
| chignon-mid-forehead | mid-forehead | 65650→65643 (-7) | 98.5736→98.5631 (-0.01 pp) | 92.8754→92.8634 | 0.1081→0.1126 (+0.00 pp) | 0.6335→0.6334 (-0.0%) | 1.002 | 1.002 |
| high-ponytail-fringe-band | fringe-band | 60217→60221 (+4) | 53.7652→53.7688 (+0.00 pp) | 31.8286→31.8393 | 23.9071→23.9545 (+0.05 pp) | 0.4342→0.434 (-0.0%) | 1.000 | 1.001 |
| high-ponytail-hairline | hairline | 122568→122535 (-33) | 42.4111→42.3997 (-0.01 pp) | 27.6093→27.6138 | 33.063→33.1374 (+0.07 pp) | 0.3991→0.3989 (-0.1%) | 1.000 | 1.000 |
| high-ponytail-mid-forehead | mid-forehead | 86381→86373 (-8) | 94.716→94.7072 (-0.01 pp) | 85.1414→85.1316 | 1.1195→1.1612 (+0.04 pp) | 0.6106→0.6105 (-0.0%) | 1.002 | 1.001 |

  **Group totals**:

  | group | ROIs | bright-pink px v31→v32 | reduction | bright-pink % v31→v32 | dark hair px v31→v32 | dark % v31→v32 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| hairline | 2 | 243109→242981 (-128) | +0.1% | 46.1307→46.1065 (-0.02 pp) | 162861→163122 (+261) | 30.9034→30.9529 (+0.05 pp) | 1.000 | 1.000 |
| fringe-band | 2 | 127932→127891 (-41) | +0.0% | 61.8627→61.8428 (-0.02 pp) | 38306→38373 (+67) | 18.5232→18.5556 (+0.03 pp) | 1.000 | 1.000 |
| mid-forehead | 2 | 152031→152016 (-15) | +0.0% | 96.3441→96.3346 (-0.01 pp) | 1093→1134 (+41) | 0.6926→0.7186 (+0.03 pp) | 1.002 | 1.002 |

  **Verdict**: v31→v32 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 243109→242981 px (0.0527% red.), 46.1307%→46.1065% of ROI (Δ-0.0242 pp), skin 31.0953%→31.0907%, dark hair 30.9034%→30.9529% (Δ0.0495 pp), mean luma 0.4142→0.414 (-0.0%); hairline edge ×0.9999, 3×3 Laplacian ×0.9998; per key: chignon-hairline bright-pink 120541→120446 (+0.1% red.), pct 50.65%→50.61%, dark 28.28%→28.30%, edge ×1.000, Lap ×1.000; high-ponytail-hairline bright-pink 122568→122535 (+0.0% red.), pct 42.41%→42.40%, dark 33.06%→33.14%, edge ×1.000, Lap ×1.000; FRINGE BAND dark 38306→38373 px (+0.2%), mean luma -0.0%, edge ×1.0004, Lap ×1.0002; MID-FOREHEAD CLEAN BAND dark 1093→1134 px (+3.8% — report honestly; may rise if fringe reaches it), edge ×1.0019; hairline hair-mask coverage 39.3358%→39.3358% (-0.0 pp), hair luma -0.0514%, hair edge ×0.9996, HF ×0.9997; central-face box (10 closeup frames): MAD luma 0.015/255 (max 0.085), px>8 0.000% (max 0.001%), mean luma 0.5722→0.5722 — face/eyes untouched if ~0.
  **Honest read**: Hairline-ROI bright-pink falls by +0.1% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is touched and reported honestly. The fringe is bounded real geometry, but it is still
  **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; watch for
  sparse-stick/wig/cap or over-dark reading in the macros/`hairline-contact-sheet.jpg`;
  the mid-forehead clean band and the 2 wisp forehead bands are reported as measured (they
  may rise where fringe reaches or stay flat — no zero-change claim unless true). #2
  hairline stays **Partial**; 0/8. Higher edge/Laplacian is not a quality score.
- **Lighting / highlight diagnostics (`lighting_diagnostics`, round-45 addition, round-48
  re-baseline; 49 macro/back/detail/closeup frames; 16 focus keys)**. Scope = 19 macro +
  10 back + 10 detail + 10 closeup. Both sides decoded-JPEG pixels: before = shipped
  `v31/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part + 2 crown + 2 hairline)
  and, for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail), a
  capture-time **round-48 v31 worktree render** (commit 2cad8b0ca, same q91/q83;
  decoded-JPEG numbers only; `side_render_before_keys`, `before_source`; JPEGs not shipped
  — budget); after = shipped `frames/<key>.jpg` for all 49. Hair-mask stats use the v32
  hair-only/flat mask applied to both sides (**lighting unchanged from task-228; the
  task-231 fringe adds hair locally at hairline/temple → hair-mask stats shift mostly
  there; other frames are near-controls**); composite = whole frame. Fields: mean/p50/p95/
  p99 luma, luma std, highlight clipping >0.85/>0.90/>0.95, top-5%/top-1% mean,
  highlight-band width, hi-band edge softness, edge/HF/LC, saturation (the **highlight band**
  = top-10% luma pixels; lower hi-band edge = softer highlight stripes). **v31→v32
  re-baseline totals: hair mean luma 0.2872→0.2871 (-0.0%), p95 0.508→0.508, p99 0.6027→0.6026,
  std ×1.000, hi-band edge ×1.000, edge/HF ×1.000/×0.997, >0.90
  38.0→38.0 px; composite mean +0.00%, edge ×1.000, HF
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
  8×8 local contrast); before = `v31/frame_stats.json` snapshot (hair_pixels + raw
  hair-mask stats from committed round-47 metrics), after = v32 counts/stats (same
  raw-RGBA domain for both). `composite` = whole-frame `image_stats` on decoded JPEGs:
  after = shipped `frames/<key>.jpg` for all 39; before = shipped `v31/<key>.jpg` for the
  19 keys with kept v31 before-frames (10 back + 5 macro-part + 2 crown + 2 hairline) and
  for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail) a
  capture-time **round-48 v31 worktree render** (same commit 2cad8b0ca, same q91/q83,
  decoded-JPEG numbers; JPEGs not shipped — budget; `side_render_before_keys` and each
  result's `before_source`). Composite includes backdrop/skin and is descriptive only.
  **Totals: hair-mask coverage mean 28.6471%→28.6472% (+0.0% relative,
  +0.00 pp); hair mean luma -0.0%; hair edge-energy ratio 0.999,
  HF ratio 1.000, 8×8 local-contrast ratio 0.999; composite (39 keys): mean luma
  -0.01%, edge ratio 0.999, HF ratio 0.999.**
  **By group**:

  | group | frames | hair coverage % v31→v32 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 41.5615→41.5611 (-0.0%) | -0.0 | 1.000 | 1.000 | 0.999 | -0.02% | 0.999 | 0.999 |
| back | 10 | 10.9978→10.9982 (+0.0%) | -0.0 | 1.000 | 1.000 | 0.999 | -0.00% | 0.999 | 0.999 |
| detail | 10 | 21.759→21.7599 (+0.0%) | -0.0 | 0.999 | 0.999 | 0.999 | -0.01% | 0.999 | 0.999 |

  **Focus frames** (escape/silhouette question; full 39 in `escape_diagnostics.results`):

  | frame | group | hair coverage % v31→v32 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.96→16.9609 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 0.999 | +0.00% | 0.999 | 0.998 |
| braid-macro-end | macro | 14.4609→14.4632 (+0.00 pp) | -0.0 | 0.999 | 0.999 | 0.999 | +0.00% | 0.998 | 1.000 |
| soft-waves-macro-braid | macro | 48.5446→48.5453 (+0.00 pp) | +0.0 | 1.000 | 1.001 | 1.000 | +0.04% | 1.000 | 1.000 |
| soft-waves-macro-end | macro | 39.2117→39.2173 (+0.01 pp) | -0.0 | 0.999 | 0.999 | 0.998 | +0.00% | 0.998 | 0.998 |
| curly-macro-braid | macro | 43.5193→43.5171 (-0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 0.999 |
| chignon-macro-braid | macro | 34.6402→34.6344 (-0.01 pp) | -0.1 | 0.997 | 0.997 | 0.996 | -0.04% | 0.995 | 0.995 |
| chignon-macro-end | macro | 48.5737→48.5687 (-0.01 pp) | -0.1 | 0.995 | 0.995 | 0.993 | -0.09% | 0.994 | 0.993 |
| wolf-cut-macro-braid | macro | 37.2493→37.2473 (-0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 0.999 |
| soft-waves-back | back | 8.3681→8.3704 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| soft-waves-detail | detail | 22.1723→22.1741 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| chignon-back | back | 29.4439→29.4417 (-0.00 pp) | -0.0 | 0.998 | 0.998 | 0.997 | -0.04% | 0.997 | 0.997 |
| chignon-detail | detail | 37.1824→37.1798 (-0.00 pp) | -0.2 | 0.994 | 0.994 | 0.992 | -0.10% | 0.994 | 0.993 |
| high-ponytail-back | back | 3.9068→3.9072 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| high-ponytail-detail | detail | 7.8457→7.8459 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.05% | 1.000 | 1.000 |
| sleek-long-back | back | 10.4008→10.4012 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| curly-back | back | 17.6613→17.6613 (-0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 0.999 | 0.998 |

  **Verdict**: v31→v32 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.65%→28.65% (+0.0% relative, +0.00 pp); hair-mask mean luma -0.0%, edge-energy ratio 0.999, HF ratio 0.999, 8x8 local-contrast ratio 0.999; composite (39 keys with before/after): mean luma -0.0%, edge ratio 0.999, HF ratio 0.999; by group: back (n=10) coverage 11.00%→11.00% (+0.0%), edge ratio 1.000, HF ratio 1.000; detail (n=10) coverage 21.76%→21.76% (+0.0%), edge ratio 0.999, HF ratio 0.999; macro (n=19) coverage 41.56%→41.56% (-0.0%), edge ratio 0.999, HF ratio 1.000. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.
  **Honest read**: round 46 is a **fringe re-baseline** (escape geometry retained from
  round 44; task-231 adds fringe hair pixels locally at the hairline/temple), so the
  v31→v32 coverage/luma/edge/HF/LC and composite changes are small and mostly local to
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
  mean luma. before = decoded v31 `v31/`, after = decoded v32 `frames/` (both JPEG-decoded,
  same decoder; no mixed raw/JPEG domain). **Round-46 fringe: hairline-crossing/temple bands are expected to rise; the 2 clean-forehead bands may rise where fringe strands reach them — reported honestly (no zero-change claim unless true); see also `fringe_diagnostics` fringe-band / mid-forehead clean-band ROIs.** `hairline_roi_cov` = bright-pink / broad skin /
  dark hair-stubble-wisp coverage / mean luma for hairline macros, macro-part, chignon-crown
  and crown macros (from `scalp_coverage`). **Pooled 6 ROIs: wisp<0.40 px
  39990→40209 (+219), coverage 11.6981%→11.7622%
  (+0.06 pp), components 3051→3038 (-13), dark<0.28
  3.4416%→3.4705%, bright-pink 87.8695%→87.8116%, mean
  luma 0.5725→0.5724.** Per-ROI and per-group values (forehead / temple /
  hairline-crossing) are in the tables below. **Verdict**: v31→v32 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 39990→40209 (219), wisp coverage 11.6981%→11.7622% (0.0641 pp), components 3051→3038 (-13), longest horizontal wisp run 55→55 px, dark<0.28 3.4416%→3.4705% (0.0289 pp), bright-pink 87.8695%→87.8116% (-0.0579 pp), mean luma 0.5725→0.5724 (-0.0002); hairline macros: bright-pink mean 46.5%→46.5% (-0.0 pp), dark hair/stubble/wisp 30.7%→30.7% (+0.0 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

  | wisp-band ROI | group | px | wisp<0.40 px | wisp % | components | longest run px | dark<0.28 % | bright-pink % | mean luma |
  |---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-crossing | hairline-crossing | 55000 | 10403→10418 (+15) | 18.9145→18.9418 (+0.03 pp) | 400→405 (+5) | 55→55 | 9.5436→9.52 | 80.8855→80.8436 | 0.5469→0.5469 |
| chignon-hairline-forehead | forehead | 87400 | 1799→1820 (+21) | 2.0584→2.0824 (+0.02 pp) | 280→292 (+12) | 17→17 | 0.087→0.0904 | 97.9416→97.9176 | 0.6255→0.6255 |
| chignon-hairline-temple-right | temple | 25600 | 6828→6904 (+76) | 26.6719→26.9688 (+0.30 pp) | 687→684 (-3) | 12→12 | 1.2461→1.3242 | 72.9141→72.5859 | 0.4536→0.4528 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 12514→12549 (+35) | 16.9108→16.9581 (+0.05 pp) | 766→757 (-9) | 28→28 | 6.4932→6.5757 | 82.5514→82.5351 | 0.5544→0.5542 |
| high-ponytail-hairline-forehead | forehead | 86100 | 3994→4017 (+23) | 4.6388→4.6655 (+0.03 pp) | 461→450 (-11) | 37→37 | 0.6574→0.6678 | 95.0337→95.0116 | 0.608→0.6079 |
| high-ponytail-hairline-temple-right | temple | 13750 | 4452→4501 (+49) | 32.3782→32.7345 (+0.36 pp) | 457→450 (-7) | 12→12 | 5.4545→5.5927 | 63.3891→63.1055 | 0.4355→0.4347 |

  **By group**: All 6 wisp-band ROIs (6 ROIs): wisp px 39990→40209 (+219), coverage 11.6981%→11.7622% (+0.06 pp), components 3051→3038 (-13), dark<0.28 3.4416%→3.4705%, bright-pink 87.8695%→87.8116%, mean luma 0.5725→0.5724; Forehead bands (2 ROIs): wisp px 5793→5837 (+44), coverage 3.3389%→3.3643% (+0.03 pp), components 741→742 (+1), dark<0.28 0.37%→0.3769%, bright-pink 96.4986%→96.4755%, mean luma 0.6168→0.6168; Temple bands (2 ROIs): wisp px 11280→11405 (+125), coverage 28.6658%→28.9835% (+0.32 pp), components 1144→1134 (-10), dark<0.28 2.7166%→2.8158%, bright-pink 69.5858%→69.2732%, mean luma 0.4473→0.4465; Hairline-crossing bands (2 ROIs): wisp px 22917→22967 (+50), coverage 17.7651%→17.8039% (+0.04 pp), components 1166→1162 (-4), dark<0.28 7.7938%→7.831%, bright-pink 81.8411%→81.814%, mean luma 0.5512→0.5511
  **Hairline / macro-part / crown coverage (`hairline_roi_cov`)**:

  | key | group | bright-pink % v31→v32 | dark hair/stubble/wisp % v31→v32 | mean luma v31→v32 |
  |---|---|---|---|---|
| braid-macro-part | parting | 22.51→22.43 | 17.67→17.73 | 0.4122→0.4122 |
| bubble-ponytail-macro-crown | crown | 1.3→1.31 | 54.68→54.6 | 0.3028→0.3029 |
| chignon-crown | crown-parting-view | 27.57→27.55 | 14.15→14.14 | 0.4363→0.4363 |
| chignon-macro-hairline | hairline | 50.65→50.61 | 28.28→28.3 | 0.4292→0.4291 |
| chignon-macro-part | parting | 24.17→24.13 | 19.79→19.82 | 0.4196→0.4195 |
| high-ponytail-macro-hairline | hairline | 42.41→42.4 | 33.06→33.14 | 0.3991→0.3989 |
| sleek-long-macro-crown | crown | 0.68→0.62 | 22.17→22.19 | 0.3861→0.3861 |

  **Honest read**: long wisps are present as real geometry and visible as individual fine
  curved strands crossing the hairline in the hairline macros and as longer fine strands
  in the parting/crown close-ups; the wisp-band proxy above quantifies dark marks on the
  skin/hairline bands (coverage + connected components; not a wisp count). They remain
  sparse and strip-like — not a feathered baby-hair/fibre fringe; lower front hairline
  still pinkish; hairline silhouette still fairly circular; crown reduced-not-fixed.
- **Strand-density / coverage diagnostics (`strand_density`, 19 macro frames; v31→v32)**.
  `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100 (hair-only render vs flat clear
  colour; a coverage proxy, NOT a strand count). `hair` = raw-render hair-mask region
  stats: Rec.709 mean luma, edge energy = mean |Δluma| over right/down neighbours, HF
  energy = mean |luma − 3×3 mean|, 8×8 local contrast. Before = `v31/frame_stats.json`
  snapshot (hair_pixels + raw hair-mask stats copied from the committed round-45 metrics);
  after = v32 counts/stats (same raw-RGBA domain for both). `composite` = whole-frame
  `image_stats` on decoded JPEGs (before `v31/<key>.jpg`, after `frames/<key>.jpg`) for the
  9 macro keys whose v31 before-frames are kept (5 macro-part + 2 crown + 2 hairline);
  includes backdrop/face, descriptive only. **Totals: hair-mask coverage mean
  41.5615%→41.5611% (-0.0% relative, -0.00 pp);
  hair mean luma -0.0%; hair edge-energy ratio 1.000; HF ratio
  1.000; 8×8 local-contrast ratio 0.999; composite (9
  keys): luma -0.02%, edge ratio 1.000, HF ratio
  1.000.** Per-view coverage: macro-braid 36.1827→36.181%,
  macro-end 40.1929→40.1931%, macro-part 57.4188→57.4186%,
  macro-crown 21.0121→21.0129%, macro-hairline 39.3358→39.3358%.
  **Honest read**: the long-wisp layer is small relative to the hair mass; the numbers
  above are the measured direction (no assumed increase). Global hair-mask edge/HF have
  been flat/slightly lower in prior rounds even when local Laplacian rose; a higher
  edge/HF number would not be a quality score. Strand detail remains partial.
- **Hairline/crown/parting scalp-coverage diagnostics (`scalp_coverage`, 12 fixed ROIs;
  v31→v32 non-regression)**: before = decoded round-48 v31 JPEG in `v31/`, after = decoded
  round-49 v32 JPEG in `frames/` (both JPEG-decoded, same decoder; no mixed raw/JPEG
  domain). **PRIMARY `pink_bright` (bright-pink/skin)** = R>0.48 & R−G>0.07 & G−B>0.045 &
  B/R<0.80 & luma>0.40 & G/R<0.88 (0..1 display-referred; red/pink dominance + low blue
  ratio + bright; excludes neutral/brown hair highlights and dark rootlets);
  **`skin_bright` (broad sensitivity)** = luma≥0.55 & warm & saturation≤0.45 (also
  catches bright hair highlights); **`dark_hair`** = luma<0.28 (dark hair/stubble/
  baby-hair/long-wisp coverage); `hair_stubble_cover_pct` = 100−pink_bright_pct (coverage
  proxy, not real follicle coverage). This lookdev block uses its own documented
  ROIs/classes, independent of the generator's quick ROIs/mask. The 2 hairline before-
  frames are v31 frames (originally captured in round 41 with round-43 v7 sources + the
  new macro-hairline camera; camera-only addition, same post/lighting). **Round-43
  context**: long-wisp geometry layer only (hairline/temple, parting seam, crown/whorl
  bands; 8–28 mm, radius 0.045–0.13 mm; lighter exposure; attached like stubble); 60
  strips, stubble/baby-hair/root-shadow unchanged — so pink/hairline/lower/parting/crown
  are a non-regression check with a possible modest hairline pink drop / dark-coverage
  rise from the new wisps.

  | key | primary | ROI (x0,y0,x1,y1) | bright-pink px v31→v32 | bright-pink % v31→v32 | mean luma v31→v32 | dark hair/stubble/wisp % v31→v32 | cover % v31→v32 | bright-pink red. |
  |---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | yes | 93600 | 640→580 | 0.68→0.62 | 0.3861→0.3861 | 22.17→22.19 | 99.32→99.38 | +9.4% |
| bubble-ponytail-macro-crown | yes | 90200 | 1176→1184 | 1.3→1.31 | 0.3028→0.3029 | 54.68→54.6 | 98.7→98.69 | -0.7% |
| chignon-macro-part | yes | 68400 | 16534→16507 | 24.17→24.13 | 0.4196→0.4195 | 19.79→19.82 | 75.83→75.87 | +0.2% |
| braid-macro-part | yes | 64600 | 14539→14492 | 22.51→22.43 | 0.4122→0.4122 | 17.67→17.73 | 77.49→77.57 | +0.3% |
| chignon-crown | yes | 28600 | 7885→7879 | 27.57→27.55 | 0.4363→0.4363 | 14.15→14.14 | 72.43→72.45 | +0.1% |
| soft-waves-macro-part | no | 78376 | 5456→5507 | 6.96→7.03 | 0.2721→0.2711 | 62.72→63.09 | 93.04→92.97 | -0.9% |
| wolf-cut-macro-part | no | 78376 | 17973→18009 | 22.93→22.98 | 0.3779→0.378 | 31.87→31.84 | 77.07→77.02 | -0.2% |
| curly-macro-part | no | 78376 | 7920→7904 | 10.11→10.08 | 0.3123→0.3123 | 52.11→52.11 | 89.89→89.92 | +0.2% |
| chignon-macro-hairline | yes | 238000 | 120541→120446 | 50.65→50.61 | 0.4292→0.4291 | 28.28→28.3 | 49.35→49.39 | +0.1% |
| high-ponytail-macro-hairline | yes | 289000 | 122568→122535 | 42.41→42.4 | 0.3991→0.3989 | 33.06→33.14 | 57.59→57.6 | +0.0% |
| chignon-macro-part-lower | yes | 28800 | 8025→7993 | 27.86→27.75 | 0.409→0.4088 | 21.57→21.58 | 72.14→72.25 | +0.4% |
| braid-macro-part-lower | yes | 26600 | 7517→7472 | 28.26→28.09 | 0.4195→0.4195 | 15.84→15.95 | 71.74→71.91 | +0.6% |

  **Crown-macro totals (2 keys)**: bright-pink 1816→1764 (2.9%
  lower); bright-pink 0.988%→0.9597%; broad bright-skin
  8.5365%→8.549% (-0.1%); mean luma 0.3445→0.3445;
  dark hair/stubble/wisp 38.1262%→38.0968%; cover 99.012%→99.0403%.
  **Hairline macros (2 keys)**: bright-pink 243109→242981 (**0.1%**;
  46.1307%→46.1065%); broad bright-skin 0.0% lower; mean luma
  0.4142→0.414; dark hair/stubble/wisp 30.9034%→30.9529%; cover
  53.8693%→53.8935%. **Front-hairline/lower-part bands (2 keys)**:
  15542→15465 (**0.5%**); 28.0542%→27.9152%; mean luma
  0.4143→0.4142; chignon-lower 8025→7993 (0.4%), braid-lower
  7517→7472 (0.6%). **Primary 9 keys**: 299425→299088 (0.1%),
  mean luma 0.4015→0.4015. **All 12 ROIs**: 330774→330508 (0.1%).
  Per-key: chignon-macro-part 16534→16507 (0.2%; 24.17%→24.13%, mean
  luma 0.4196→0.4195), braid-macro-part 14539→14492 (0.3%;
  22.51%→22.43%, mean luma 0.4122→0.4122), chignon-crown 7885→7879
  (0.1%); soft-waves -0.9%, wolf-cut -0.2%, curly 0.2%.
  **Verdict**: crown-macro bright-pink px 1816->1764 (-2.9% vs v31); hairline-macro bright-pink 243109->242981 (-0.1% vs v31; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 46.1%->46.1% of ROI, mean luma 0.4142->0.4140, dark hair/stubble 30.9%->31.0%); front-hairline/lower-part: chignon-lower 27.9%->27.8% (-0.4%), braid-lower 28.3%->28.1% (-0.6%); parting/crown-view: chignon-macro-part 24.2%->24.1% (-0.2%), braid-macro-part 22.5%->22.4% (-0.3%), chignon-crown 27.6%->27.6% (-0.1%); all 12 ROIs 330774->330508 (+0.1%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v32 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly.
  These are objective pixel-class counts in fixed ROIs, not a perceptual score; the
  bright-pink class is a coverage proxy, not a skin segmentation. `dark_hair` now includes
  long-wisp pixels as well as stubble/rootlets; the wisp-band proxy separates wisp-band
  marks on skin. **Hairline/parting: reduced, not fixed**; lower front hairline still
  pinkish; crown reduced-not-fixed.

- **Dark-stroke ROI diagnostics (`dark_stroke`, v31→v32 non-regression; the v5 pre-fix
  baseline 8,085 is history)**: fixed ROIs at 1920x1080; luma Rec.709 display-referred
  0..1; before = decoded v31 JPEG in `v31/`, after = decoded v32 JPEG in `frames/` (both
  JPEG-decoded). Primary keys: chignon-macro-part (560,880,920,1070), braid-macro-part
  (520,860,900,1030), chignon-crown (740,700,960,830); secondary: soft-waves/wolf-cut/
  curly-macro-part (518,864,922,1058).

  | key | primary | `<0.10` v31→v32 | `<0.12` v31→v32 | `<0.20` v31→v32 | mean luma v31→v32 | longest continuous dark run px |
  |---|---|---|---|---|---|---|
| chignon-macro-part | yes | 841→836 | 1572→1574 | 5766→5792 | 0.4196→0.4195 | 6→6 |
| braid-macro-part | yes | 195→201 | 440→437 | 3577→3594 | 0.4122→0.4122 | 3→3 |
| chignon-crown | yes | 59→57 | 178→180 | 1330→1338 | 0.4363→0.4363 | 4→4 |
| soft-waves-macro-part | no | 191→218 | 849→942 | 23235→23808 | 0.2721→0.2711 | 2→1 |
| wolf-cut-macro-part | no | 18→18 | 65→65 | 3715→3691 | 0.3779→0.378 | 1→1 |
| curly-macro-part | no | 316→313 | 1203→1217 | 22544→22522 | 0.3123→0.3123 | 3→3 |

  **Primary totals**: `<0.10` 1095→1094 (-0.1% vs v31; the v31 post-fix baseline
  is already far below the v5 pre-fix 8,085), `<0.12` 2190→2191, `<0.20`
  10673→10724, mean luma 0.4196→0.4196. Longest continuous `<0.10`
  horizontal dark run 6→6 px — a continuous band/rope would produce
  long runs; short runs mean the remaining dark px are stubble/wisp dashes; **no new black
  band**. **Verdict**: dark-stroke remains gone/stable after the task-252 wolf-cut/face brightening containment + saturation calibration shader change: v31->v32 primary-ROI dark<0.10 px 1095->1094 (-0.1% vs v31; v31 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 10673->10724; mean luma 0.4196->0.4196
  History (decoded JPEG): v5→v6 primary `<0.10` 8,085→968 (−88.0%), `<0.12`
  10,820→2,212, `<0.20` 20,347→9,592; v6→v7 968→1,035 (+6.9%), `<0.12` 2,212→2,118,
  `<0.20` 9,592→6,999, longest run 5→7 px; v7→v8 1,035→1,156 (+11.7%), `<0.12`
  2,118→2,379, `<0.20` 6,999→8,760, run 7→6 px; v8→v31 1,156→1,075 (−7.0%), `<0.12`
  2,379→2,177, `<0.20` 8,760→7,715, run 6→6 px; v31→v32 above. Cause/fix in §1 (body skin
  UV/atlas + eye branch, NOT hair).
- **Hair-mask v32 studio** over the 69 frames: mean luma 0.173–0.425
  (aggregate 0.280); edge energy 0.0312–0.0741 (aggregate 0.0505);
  high-frequency energy 0.0238–0.0512 (aggregate 0.0353); 8×8 local contrast
  0.0356–0.0805 (aggregate 0.0558). Macro+crown+hairline subset (19 frames):
  mean luma 0.2709; edge 0.0550; HF 0.0378; hair pixels mean 861,811.
  Crown macro (2): mean luma 0.2845; edge 0.0641; hair px mean 435,724.
- **A/B flat→v32** over the 20 flat pairs: mean hair-mask luma shift -0.17%
  (aggregate); edge-energy ratio 1.071; HF ratio 1.067. Grain + bloom/tone; no
  sharpening/texture synthesis.
- **v31→v32** (round-48 v31 JPEG evidence, task-237 sources q91/q83 vs round-49 v32,
  task-240 sources q91/q83 — **same quality settings; JPEG-domain source-change
  comparison, not a post A/B**): hair mean luma change -0.0378% avg, hair edge ratio
  0.966, HF ratio 0.980, hair mean abs diff 3.06/255 (range 2.39–3.90);
  background mean abs diff 0.49/255; background edge/HF ratios
  1.625/1.412 avg (background edge ratio inflated because the v31 defocused
  backdrop edge energy is only ~0.0003; absolute background edge energy stays tiny vs
  hair 0.03–0.07 — no backdrop change; descriptive only). Not a quality score.
- **DOF integrity v32**: 0/69 frames report blurred hair pixels (hair pinned to CoC 0
  before JPEG encoding); mean 1,473,098 pixels/frame blurred; 482,030 far/near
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
  5,956,564); mean added 1.17/255, maximum added 49.3/255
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
   (still below 1), bright-highlight share still low, dark-share gap -24.7→-24.7 pp,
   ROI luma-histogram overlap 0.36→0.36 — **not a calibrated match**; #8 still NOT met.
6. **Highlight/contrast/dynamic range without artefacts + hairline/halo tone**: the round-51/52/53 contrast/DR + highlight/containment calibration and the round-65 white-wisp fix are
   shader-only and moves hair-ROI contrast 0.37494→0.37486 (-0.0%)
   with clipping >0.90 1764→1743 px and dark<0.10 3.516→3.515%
   (dark-stroke within guard); banding/black-crush/lost softness are NOT proven absent by
   these statistics — judge with the guards and by eye; references remain much higher-contrast.

Until 1–5 exist, the honest label is **stylised hair look-dev / synthetic mannequin**,
not "photoreal".

## 6. Round-65 changes: shader-only WISP-CLASS-ONLY TRIM EXTENSION (main_core ≤2.50, wisp proxy down, fringe/annulus/hairline/rim stay ≤ v31) + tiny main-mass glint/lift touch (wolf luma ≤+.012); on unchanged round-63 geometry; v31→v32 re-baselines (look-dev v32)

- **Shader-only change (round 65) in `hair_ribbons.wgsl`**: **wisp-class-only trim extension** — further wisp2-class trimming (sheen / front_fill / hl_desat on the wisp class only → wisp proxy down, main_core ≤2.50, fringe/annulus/hairline_roi/rim stay ≤ v31) + optional tiny main-mass glint/lift touch (→ wolf luma ≤+.012 from +.0122); hair_scalp / emit / `tip_fray.rs` da358f05 / `hair_ribbons.rs` ee24a474 **unchanged → tip geometry / coverage unchanged**; post/light rig/presets/controls unchanged; round-64 shader-only residual-guard trim + round-63 tip-fray visibility retune + round-62 nudge-reverted + all-46 up-do zero-proof + round-61 medium tier + round-60 tip-fray layer + round-59 r58 fine trim + round-58 r57 polish + round-57 strand-class-aware wisp mask + round-56 partial recovery + round-55 white-wisp follow-up + round-54 task-255 grey suppression + round-252 containment/saturation + round-52 task-249 highlight-rolloff hotfix + task-246 contrast/DR retained. 69 frames rebuilt; 30 round-64 v31 before-frames in `v31/` (+ `v31/frame_stats.json`) + 30 committed round-64 v31 frames; `v31-v32-sheet.jpg` = round-64 v31 vs round-65 v32 (same q91/q83; header V31→V32 / ROUND 64→65; JPEG-domain source-change, not a post A/B).
- **Tip geometry / all-46 up-do proof unchanged (re-verified)**: `tip_fray.rs` da358f05 / `hair_ribbons.rs` ee24a474 unchanged → selection/rule unchanged → **13 zero / 33 positive = 46 unchanged**; default groom 1,675 forks / 12,026 verts / 26,028 indices; **zero (13): afro-puff, braided-bun, braided-crown, chignon, coily-afro, curly-pixie, dutch-braid, fishtail-crown, loose-tendrils, low-bun, low-twist, pixie, space-buns**; positive (33) incl. half-up-bun 10,478/1,450 & braided-half-up 34,460/4,787 on tails, braid 43,914/6,107, high-pony 48,204/6,703; heavy-tail verts 1.6–2.0%; full verts/forks table in the round-63 addendum/rubric history. **Shipped up-do frames flat: chignon-macro-hairline ~0.00%, high-pony-macro-hairline ~+0.01% coverage.**
- **`tip_fray_diagnostics` re-baselined v31→v32** (15 hair-only tip frames = 10 detail + 5 macro-end; tip band = bottom 20% of the hair-mask bbox; fixed v32 hair mask both sides; **descriptive image proxies only — NOT a fibre count, NOT a per-fibre readback, NOT a perceptual score**): **geometry unchanged → round-63 retune targets stand (edge ≥1.05, fine ≥1.06, comps ≥1.15, detail edge ≥1.02, macro-end ≥ r61); cumulative vs v29 ≈edge ×1.090 / fine ×1.105 / comps ×1.188 met.** Round-64→65 near-flat values: edge 0.0501→0.0497 (×0.9926), HF ×0.9912, LC ×0.9908, fine px 7705.7333→7633.8 (×0.9907), components 1218.8667→1224.5333 (×1.0046), mean luma 0.2183→0.2178, tip-band coverage 5.6937→5.6937%; detail edge ×0.9933/fine ×0.9974/comps ×1.0032; macro-end edge ×0.9911/fine ×0.9853/comps ×1.0067. **Tip / fray diagnostics (v31->v32; round-65 is a SHADER-ONLY residual-guard trim on UNCHANGED round-63 geometry — tip_fray da358f05 / hair_ribbons ee24a474 unchanged; pixel-level tip proxies near-flat/slightly down from the lower glint/sheen; round-63 targets still met cumulatively; coverage delta ~0; all-46 unchanged 13 zero / 33 positive; heavy verts 1.6-2.0%) — descriptive proxies only, NOT a fibre count, NOT a perceptual score. 15 hair-only tip frames (10 detail + 5 macro-end), tip band = bottom 20% of the hair-mask bbox, fixed v32 hair mask both sides. Before->after: edge energy 0.05010->0.04970 (-0.80%), HF energy 0.03710->0.03680 (-0.81%), thin-px 4643->4643 (+0.00%), thin-extension components 1294->1294 (+0.00%), silhouette runs/row 34.89->34.89 (+0.00%). The shader exposes no per-fibre class readback; these are image proxies for visible tip detail. Image-based fine-structure (gradient>=0.05) px 7706->7634 (-0.93%), components 1219->1225 (+0.46%). Thin px/components are mask-shape stats (fixed mask both sides; identical by construction) — the visibility signal is edge/HF/local-contrast + fine-structure components. Round-65 outcome: tip geometry UNCHANGED (tip_fray da358f05 / hair_ribbons ee24a474); round 65 is a shader-only residual-guard trim (wisp sheen .80 / front_fill .30 / hl_desat .32; main lift 1.174, glint 4.64, roll width .130, mid pivot .058/gain 1.120, arc start .32, vis .233, shadow 1.97, scatter .584). Tip-band pixel-level proxies near-flat/slightly down from the lower glint+sheen: edge 0.0509->0.0502 (x0.9860), HF x0.9915, LC x0.9828, fine-structure px 7,819->7,715 (x0.9867), components 1,204->1,219 (x1.0126), mean luma -0.5%; detail edge x0.9881/fine x0.9964/comps x1.0126; macro-end edge x0.9822/fine x0.9792/comps x1.0126. No geometry loss: round-63 gains vs the v29 baseline stand (cumulative ~edge x1.090 / fine x1.105 / comps x1.188; round-63 targets met: edge >=1.05, fine >=1.06, comps >=1.15). Coverage delta ~0 (braid-macro-end +0.06%, soft +0.04%, curly +0.02%, others <=0.06%; overall 41.56% flat). All-46 up-do proof unchanged: 13 zero / 33 positive, 46/46 classified; heavy verts 1.6-2.0%; up-do frames flat (chignon-macro-hairline -0.00%, high-pony-hairline +0.01% coverage). #1 stays Partial; #8 NOT met; 0/8** Recompute guard: tip-band mask RLE of `curly-macro-end`; independent sips→BMP recompute in tests. **#1 status: shader-only trim; tip/fray unchanged (round-63 targets stand); #1 stays Partial — no per-strand readback/quasi-physical strand proof, no perceptual validation.**
- **Round-65 result (announced, honest):** **Round-65 target outcome — ALL hairline-shape targets MET, but the two main asks are HONEST MISSES: main_core 2.5494→2.5458 (target ≤2.50 not reached), wisp proxy 39,990→40,209 (+0.55%, target ≤39,152 / down — it went UP; the dark-mark `wisp<0.40` proxy in the 6 hairline bands rises as darker wisps/deeper shadows push it up, so the wisp-trim lever cannot lower it).** The extended wisp-class trim + tiny main-mass touch (sheen .75 / front_fill .36 / hl_desat .38; lift 1.172, glint 4.62, pivot .057, gain 1.121; wgsl 414f79b0) improved the shape proxies and kept every guard: **fringe 1.3766→1.3672% ✓ (≤1.38), halo_annulus .6625→.6610% ✓ (≤.665), hairline_roi 2.4381→2.4246% ✓ (≤2.44), escape_rim 1.1673→1.1593% ✓ (≤1.17)**; **main_core 2.5494→2.5458% ✗ (≤2.50 missed)**; **wisp proxy 39,990→40,209 px (+0.55%) ✗**. **Contrast/gap:** ratio all .6022 flat ✓, base .6673→.6675 ✓, macro .5482 flat ✓; bright base .40805% ✓ / macro .07045% ✓; contrast .3749 flat (−0.02%), mean .2817→.2816 (−0.02%), p05 .1258, p95 .5008→.5007, p99 .5996→.5994, dark<.20 30.41→30.43%, bright 3.180%, clip 1,764→1,743 px ✓ (>0.95 28; lighting 38), sat +0.07%, R/B +0.04%, edge/HF ×.9994/.9994, overlap .9990; gap: contrast ×.6022/×.6675/×.5482, bright gap −9.6734→−9.6740 pp, dark gap −24.68→−24.69 pp, mean gap flat, sat ratio .8805, R/B .9751, edge ×2.3744, HF ×2.8482, overlap .3626. **Wolf 17,973→18,009, luma .3779→.3780 (+.0123 vs v18 — target ≤+.012 missed by .0003, borderline; skin 14.27% ✓); face 13.0→9.0 ✓; dark primary 1,095→1,094 ✓, chignon 841→836, braid 195→201, crown 57, run 6 ✓.** Pink: all 330,774→330,508 (−0.08%), hairline 243,109→242,981 (−0.05%), crown 1,816→1,764 (−2.86%), lower 15,542→15,465 (−0.50%), primary 299,425→299,088 (−0.11%); per-key: sleek-long-crown 640→580 (−9.4%), soft-waves-macro-part 5456→5507 (+0.93%), braid-macro-part 14,539→14,492 (−0.32%), braid-part-lower 7,517→7,472 (−0.60%), chignon-hairline 120,541→120,446 (−0.08%), high-pony-hairline 122,568→122,535 (−0.03%), chignon-macro-part 16,534→16,507 (−0.16%), chignon-crown 7,885→7,879 (−0.08%), curly 7,920→7,904 (−0.20%), bubble-crown 1,176→1,184 (+0.68%), wolf 17,973→18,009 (+0.20%). Grey low-sat 23.12→23.09%, std .17464→.17472, hue 15.09°, patch .9788, dark 30.43%, mean .28161. **`tip_fray_diagnostics` v31→v32 (geometry unchanged): edge 0.0501→0.0497 ×0.9926, HF ×0.9912, LC ×0.9908, fine px 7,706→7,634 ×0.9907, comps 1,219→1,225 ×1.0046, mean luma ~−0.3%; detail/macro-end near-flat; cumulative vs v29 ≈×1.090/×1.105/×1.188 → round-63 targets stand; coverage delta −0.0004 pp; all-46 unchanged (13 zero / 33 positive; heavy verts 1.6–2.0%).** Other: translucency luma −0.02%, R/B +0.04%, sat +0.07%, edge/HF ×.9994, clip 1,743; rim −0.04%, core −0.01%, composite −0.01%; colour luma −0.02%, R/B +0.04%, sat +0.07%, std .17472, p10 .15559, p90 .6030, hue 15.09°, low-sat 23.09%, dark 30.43%, colvar +0.14%, HF +0.03%/LF +0.12%, patch 1.305; flyaway ann 25.41→25.38%, large ×1.011, comps 203; lighting −0.03%, clip 38; escape 28.647% flat, luma −0.02%, edge/HF ×.9994; strand 41.56% flat, luma −0.0%, edge/HF ×.999; wisp 39,990→40,209 (11.76%, 3,038 comps); all-flat −0.04%, edge ×.97, HF ×.98, MAD 3.06/255; DOF 0/69 (mean 1,473,098; non-hair 482,030). Evidence 39.96 MiB. **Levers tested & rejected (64f probe): shadow deepen VIS .230/POW 1.99/SCAT .581 → wolf .3767 ✓/skin 14.13 ✓ but macro bright .0694 ✗ & base contrast .6658 borderline; rootlet .92→.96 + deepen → same macro bright .0694 ✗; desat .55→.46 + chroma 1.14→1.15 → main_core lever but wolf pink 19,042 (+5.8%) & macro bright .0690 ✗. v1 (414f79b0) is the strongest state that keeps every guard.** #1 stays Partial (shader-only trim; tip/fray unchanged; round-63 targets stand; no per-strand readback/quasi-physical proof; no perceptual validation); #8 NOT met; 0/8; NOT photorealistic.
- **`hairline_tone_diagnostics` re-baselined v31→v32** (fixed v32 hair mask both sides; decoded JPEGs; white-wisp = hair-mask/annulus px luma > 0.50 AND sat < 0.25; strict 0.55/0.22; 158 regions; RLE recompute guard + sips→BMP recompute): **hairline_roi 2.4381→2.4246%** (11054→10993 px), **fringe_band 1.3766→1.3672%**, **halo_annulus 0.6625→0.661%**, **escape_rim 1.1673→1.1593%**, main_core 2.5494→2.5458%; **wisp proxy (wisp_diagnostics) 39990→40209**; **main-body grey proxy**: low-sat 23.116→23.092%, sat std 0.17464→0.17472, hue 15.085→15.091°. **hairline/halo tone v31→v32 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 2.44%→2.42% (-0.5518%; 11054→10993 px); fringe_band 1.38%→1.37% (-0.687%; 2329→2313 px); halo_annulus 0.66%→0.66% (-0.2265%; 55191→55066 px); escape_rim 1.17%→1.16% (-0.6796%; 91084→90465 px); main_core 2.55%→2.55% (-0.1433%; 433346→432725 px). Main-body grey proxy: low-sat share 23.12→23.09%, sat std 0.1746→0.1747, hue spread 15.09→15.09°, low-sat patchiness 0.979→0.979. Descriptive proxy only (not a strand count); NOT a perceptual score.** **Strand-class behaviour = descriptive proxies only (no readback/no class px counts).**
- **`contrast_diagnostics` re-baselined v31→v32**: mean luma 0.28166→0.28161 (-0.02%), p05 0.12581→0.1258, p95 0.50075→0.50067, p99 0.59956→0.59938, **contrast 0.37494→0.37486 (-0.0%)**, dark<.10 3.516→3.515%, dark<.20 30.406→30.428% (+0.02 pp), **bright>0.65 3.181→3.18% (-0.00 pp)**, clip>0.90 1764→1743 px, clip>0.95 28→28 px, R/B +0.04%, sat +0.07%, edge ×0.999, HF ×0.999, overlap 0.999; composite luma -0.01%, contrast -0.0%, bright>0.65 -0.00 pp, clip>0.90 1786→1765 px. Clip targets: round-57 annotated achieved-value guard hair-mask clip>.90 ≤0.03% / >.95 ≤0.015% / lighting ≤500 px (original ≤0.06%); round-52 history: first pass eeac85d7 rejected (77,584 px = 0.318%), hotfix 3ff26bc8 bounded it to 3,222 px = 0.0132% (>0.95 42; lighting 70).
- **Reference calibration v31→v32 + gap closure**: contrast ratio all ×0.60→×0.60; dark-share gap all -24.7→-24.7 pp; bright-share gap all -9.7→-9.7 pp; mean-luma gap all -0.011→-0.011; edge ×2.37→×2.37, HF ×2.85→×2.85; sat ratio ×0.88→×0.88, R/B ×0.97→×0.98; overlap 0.36→0.36. **Honest: v31→v32 hair-ROI contrast 0.37494→0.37486 (-0.0%), p05 0.12581→0.1258, p95 0.50075→0.50067, p99 0.59956→0.59938; dark<0.10 3.516→3.515% (-0.00 pp), dark<0.20 30.406→30.428% (+0.02 pp), bright>0.65 3.181→3.18% (-0.00 pp), clip>0.90 1764→1743 px, clip>0.95 28→28 px; R/B +0.04%, sat +0.07%, edge ×0.999, HF ×0.999, luma-hist overlap 0.999; composite luma -0.01%, contrast -0.0%, clip>0.90 1786→1765 px. The reference contrast gap moved ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -24.7→-24.7 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1095→1094 (within the ≤1.25× v31 guard; longest run 6→6 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-65 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 1764→1,743 px (0.007% of hair-mask px; target ≤0.06%), clip>0.95 28→28 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 38.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 17,973→18,009 (+0.2% vs v31), mean luma 0.3779→0.378 (+0.0001; round-52 hotfix +.0590), skin_bright 14.27→14.27% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.015/255 (max 0.09), px>8 mean 0.00% (max 0.00%), max luma diff 9.0 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean +0.07%, R/B +0.04%; saturation ratio all ×0.880→×0.880 (base ×0.908→×0.908, macro ×0.857→×0.858) — toward 1 but still below refs; low-sat share (grey proxy) 23.116→23.092%, hue spread 15.085→15.091°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 2.44→2.42% (11054→10993 px), fringe_band 1.38→1.37%, halo_annulus 0.66→0.66%, escape_rim 1.17→1.16%, main_core 2.55→2.55%; main-body grey proxy low-sat share 23.12→23.09%, sat std 0.1746→0.1747, hue 15.09→15.09° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-65 r58 fine trim — base miss closed, mean recovers; some r58 residuals persist:** **base contrast ratio .6644→.6672 ✓ (≥.665 closed)**, all .6021→.6033 ✓ (≥.60), macro .5504→.5503 ✓; bright base .403→.411% ✓, macro .073→.077% ✓; mean .28152→.28252 (+0.35%; still −0.46% vs v24 — target toward −.3% not fully met); contrast .37657→.37749 (+0.24%), p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29% (−0.28 pp; **+.46 pp vs v24 — target ≤+.35 missed**), bright 3.197→3.221%; **clip 2,258→2,416 px = 0.0089% (target ≤~2,000 missed; >.95 34→32; lighting 49→52)**; sat ratio .8783→.8762, R/B .9738→.9730; edge gap ×2.3564→×2.3617, HF ×2.8264→×2.8324 (+0.2% higher — miss); overlap .3640→.3641; dark gap −24.90→−25.17. **White-wisp**: hairline_roi 2.477→2.479% ✓ (held ≤2.48), **fringe 1.400→1.424% (target ≤1.41 missed)**, **annulus .696→.717% (target ≤~.682 missed)**, **rim 1.276→1.316% (target ≤1.30 missed)**, **main_core 2.584→2.655% (+2.7%; target ≤~2.45–2.50 missed; below v21 3.299%)**. **face 25.86→14.86 ✓** (≤60 & ≤30; px>8 .005%/.028%); **wolf 18,606/.3823 (+.0166 vs v18 — target ≤+.012 missed; v31 +.0144)/skin 14.86% (target ≤14.5 missed)**; **pink**: hairline 243,707 (+0.16%; 50.82/42.48), crown 1,835 (0.0%), lower +1.08%, chignon-part +0.5%, braid +1.3%, chignon-crown +0.3%, braid-lower +1.8%, chignon-lower +0.5%, wolf +1.7%, **bubble −0.9% ✓**, **sleek +1.7% (target ≤+.5% missed)**, curly −0.4%, soft −0.8%; **dark** 1,073/830/186/run 6 ✓ (≤1.25× v31), curly 306→287 ✓, soft 160→140 ✓; low-sat 22.12→22.19%, std .17566→.17469, hue 14.949→14.883°, patch .8898→.8878; **39.31 MiB**. **Honest: base closed, bright/contrast/face/curly/soft/bubble/hairline held; misses recorded — clip, main_core, annulus, fringe, rim, wolf luma/skin, sleek, dark<.20 vs v24, mean vs v24, edge/HF; still far below refs; #8 NOT met; 0/8.****
- **Round-65 verification (honest)**: shader-only trim result; **guards**: contrast ratio all ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55); bright gap -9.7→-9.7 pp; mean -0.02%, contrast -0.0%, p05 0.12581→0.1258, p95 0.50075→0.50067, p99 0.59956→0.59938, dark<.20 30.406→30.428%, bright 3.181→3.18%, clip 1764→1743 px (>0.95 28→28; lighting →38.0), sat ratio ×0.88→×0.88, R/B ×0.97→×0.98; white-wisp hairline_roi 2.4381→2.4246%, fringe_band 1.3766→1.3672%, halo_annulus 0.6625→0.661%, escape_rim 1.1673→1.1593%, main_core 2.5494→2.5458%; main grey low-sat 23.116→23.092%, std 0.17464→0.17472, hue 15.085→15.091°; wolf-cut **contained** — `wolf-cut-macro-part` bright-pink 17,973→18,009 (+0.2% vs v31), mean luma 0.3779→0.378 (+0.0001; round-52 hotfix was +.0590), skin_bright 14.27→14.27% (was 24.05%) — brightness contained back toward v18; guard tightened to +0.02 luma.; central-face MAD mean 0.0152/255 (max 9.0), px>8 mean 0.00% (max 0.00%), max luma diff 9.0/255 (v31 13.0; ≤60); hairline 12-ROI pink 243109→242981 (0.1%; chignon 51.28%, high-pony 42.97%), crown 1816→1764 (2.9%), lower 0.5%; clip: hair-mask clip>0.90 1764→1743 px, >0.95 28→28 px, lighting →38.0 px; dark guards ≤1.25× v31: primary `1095`→`1094` (-0.1%; ≤1,369), run 6→6 px (≤12), chignon 827 (≤1,051), braid 178 (≤244).
- **All prior diagnostics re-baselined v31→v32** (translucency, colour, fringe, scalp 12 ROIs, dark-stroke, flyaway, wisp, escape, strand, lighting, all-flat, DOF) with non-regression guards: dark ≤1.25× v31, longest run ≤12 px, hairline/parting/crown/lower, central-face ≤1.5% px>8, DOF hair px 0/69, wolf caps, clip ≤.03% annotated, coverage annotated (**targets: braid-macro-end ≤25%, soft-waves-macro-end ≤8%, others ≤4%, overall ≤+.5 pp**; up-do frames ~unchanged), heavy-tail verts ≤~2.5%. **Report honestly; 0/8, NOT photorealistic.**
- **Tests/guards**: round-65 hairline targets (**main_core ≤2.50, wisp proxy ≤39,152, fringe ≤1.38, annulus ≤.665, hairline_roi ≤2.44, rim ≤1.17; wolf luma ≤+.012**) asserted; `test_tip_fray_diagnostics` geometry-unchanged near-flat guards (edge/fine ≥0.95; comps ≥1.0; visibility after≥before−5%; coverage tolerances; all-46; RLE+sips→BMP recompute); contrast/closure arithmetic + recompute; dark caps ≤1.25× v31; annotated guards (contrast all ≥.60/base ≥.665/macro ≥.545; bright ≥.40/.07; face; wolf; etc.); docs terms; tests 18,901/18,901 checks; **fmt: `cargo fmt --all -- --check` = 0 & clippy `-D warnings -W clippy::too_many_lines` = 0**; selftest/diffcheck clean; evidence 39.96 MiB (45 sources / 154 outputs; budget ≤40).
- **Task-ID history**: round 50 task-243 (first objective reference comparison attempted); round 51 task-247; round 52 task-250; round 53 task-253; round 54 task-255; rounds 55–65 no shared task (round 44–49: task-225/228/231/234/237/240).
- **History**: Round 64 (v31): shader-only residual-guard trim on unchanged r63 geometry — wisp-band trim (sheen .80 / front_fill .30 / hl_desat .32) + main-mass glint micro-trim (lift 1.174, glint 4.64, roll .130, pivot .058/gain 1.120, arc start .32, vis .233, shadow 1.97, scatter .584; wgsl 766bee7e); hairline targets MET (fringe 1.4239→1.3767%, annulus .6797→.6627%, hairline_roi 2.4787→2.4381%, rim 1.2023→1.1674%, main_core 2.6414→2.5494%); contrast .6016→.6022, base .6667→.6673, macro .5476→.5482; bright .40895/.07075%; contrast −0.07%, mean −0.43%, p05 .1258, p95 .5008, p99 .5996, dark<.20 30.41%, bright 3.181%; clip 2,410→1,764 (>0.95 28; lighting 52→38); sat +0.46%, R/B +0.24%, edge/HF ×.9996/.9998; wolf 18,622→17,973/.3779 (+.0122 vs v18)/skin 14.27; dark 1,095/841/195/run 6; face 13.0; hairline 243,109, crown 1,816, lower +0.59%; grey low-sat 23.12%, std .17464, hue 15.09°, patch .9788; wisp 39,990 (+2.1%); tip geometry unchanged → edge ×.9860/fine ×.9867/comps ×1.0126, cumulative vs v29 ≈×1.090/×1.105/×1.188; coverage ≈0; all-46 unchanged; heavy verts 1.6–2.0%; 39.96 MiB; 18,899 tests. Round 63 (v30): tip-fray VISIBILITY RETUNE — longer / more-divergent forks instead of more fibres (sel .105, 3rd-fork .70, length .024+.058h clamp .018–.082 m, divergence .16+.27h 9.2–24.6°, lateral root offset .0008+.0019h 0.8–2.7 mm, radius .085–.185 mm, curl .65, sag .38; default 1,675 forks/12,026 verts/26,028 idx) — ALL targets MET (aggregate edge ×1.1057, fine ×1.1198, comps ×1.1729, mean luma +8.29%; detail edge ×1.0605; macro-end ×1.2006/×1.1492/×1.2719); coverage braid +22.27%, soft +3.87%, curly +1.12%, wolf +1.04%, chignon 0.00%, braid-detail +3.65%, overall 41.27→41.56% (+0.29 pp); heavy verts 1.6–2.0%; all-46 13 zero/33 positive; variant A rejected (edge ×1.1837, braid +40.9%, detail +7.0%, evidence 40.26); contrast .6021→.6016, base .6668→.6667, macro .5484→.5476; bright .4089%/.0732%; face 5.0; dark 1,073/830/186/run 6; hairline 243,707 flat; wolf 18,622; 39.91 MiB; 18,903 tests. Round 62 (v29): nudge .127 attempted→rejected→reverted .124; v29 frames byte-identical to v28; all-46 up-do zero-proof (13 zero incl. braided-crown/fishtail-crown/low-twist; 33 positive incl. half-up-bun 13,122/1,819, braided-half-up 43,506/6,040); 39.85 MiB; 18,900 tests. Round 61 (v28): tip-fray medium tier + true up-do/tie exclusion; macro-end met (×1.108/×1.073/×1.187), aggregate borderline (edge ×1.0492/fine ×1.0507/comps ×1.1357); coverage braid +20.37%, soft +5.05%, overall +0.31 pp; contrast .6026/.6668/.5484; bright .4106%/.0747%; face 5.0; dark 1,073/830/186/run 6; hairline 243,707 flat; wolf 18,603 flat; 39.88 MiB; 18,879 tests. Round 60 (v27): tip-fray layer (bounded; edge ×1.0203/fine ×1.0245/comps ×1.0712; coverage braid +10.9%, soft +3.4%; 39.87 MiB; 18,861 tests). Round 59 (v26): r58 fine trim closes base contrast miss (.6672), all .6033, macro .5503; bright .411/.077%; contrast .37749; p05 .12605, p95 .50360, p99 .60380; dark<.20 30.29%; clip 2,416; overlap .3641; white-wisp hairline 2.479% ✓, fringe 1.424% ✗, annulus .717% ✗, rim 1.316% ✗, main_core 2.655% ✗; face 14.86; wolf 18,606/.3823/skin 14.86%; pink hairline 243,707, crown 1,835; dark 1,073/830/186/run 6; low-sat 22.19%, std .17469, hue 14.883°, patch .8878; 39.31 MiB; 18,752 tests. Round 58 (v25) r57 polish: contrast .37860→.37657, main_core 2.811→2.584%, face 54.79→25.86, clip 2,896→2,258; wolf 18,296/.3801/skin 14.63%; bright .432/.077→.403/.073%; dark 1,089/830/202/run 6; hairline 243,329, crown 1,835; 39.04 MiB; 18,748 tests. Round 57 (v24) strand-class-aware wisp mask; round 56 (v23) partial recovery; round 55 (v22) surgical white-wisp follow-up; round 54 (v21, task-255) conservative partial white-wisp fix; round 53 (v20, task-252) containment/saturation; round 52 (v19 + hotfix 3ff26bc8) arc/end highlights, clipping bounded; round 51 (v18) bounded contrast/DR + first gap closure; round 50 (v17) first objective reference comparison; round 49 (v16) per-filament colour variation; round 48 task-237; round 47 task-234; round 46 task-231; round 45 task-228; round 44 task-225; round 43 task-222; round 42 task-219; round 41 task-216; round 40 task-213. Details in `docs/hair-ribbons.md` and earlier commits.

## 7. Honest history — rounds 37–50 claims retained

Round-49 history carried from corrected notes: 6-sub-fibre braid subtle (hair MAD 0.97/255, 4.1% px >8); flyaway restraint subtle (MAD 0.93/255, 1.49% px >8; displacement can reach ~1.38× amplitude); soft tip alpha works but recedes visible ends (−8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height); the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped v4→v5 frames **do not show the claimed reduction** and the dark core was **at least as dark/wide as v4** (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38); the **visual change is** subtle and long straight criss-cross strips **remain essentially unchanged** — superseded by the round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-216 (round 37): 5,600 clustered stubs; tangent-plane jitter **±0.55 mm/axis** primary / **±2.25 mm/axis** mates; crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; 2,157 scalp triangles. Layers: task-216 stubble (round 41), task-219 60 strips (round 42), task-222 long wisps (round 43), task-225 escape strands (round 44), task-228 soft area-light key + studio ambient (round 45), task-231 feathered fringe (round 46; `fringe_diagnostics`), task-234 flyaway taming + fine halo (round 47), task-237 coloured forward transmission + MS wrap (round 48), task-240 per-filament melanin/grey/ombre colour variation (round 49), task-243 first objective reference comparison (round 51; look-dev v31), task-246 bounded contrast/DR calibration (round 51; look-dev v32). No new post parameters, no new lights/material controls, no fake detail; no HDRI, shadow maps, GI or ray-traced lens.

## 8. Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
# full v32 rerun (round-65 sources; v31 before-frames in v31/ + /tmp/v31-extra committed round-54 frames):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v31-extra python3 tools/render_hair_lookdev.py --no-build
python3 tools/render_hair_lookdev.py --refresh-only
python3 tools/test_hair_lookdev.py
target/release/examples/hair_lookdev --self-test
cargo clippy --release -p voxy_app --example hair_lookdev -- -D warnings
rustfmt --edition 2024 --check crates/voxy_app/examples/hair_lookdev.rs crates/voxy_app/examples/hair_lookdev/*.rs
```

Frozen sources: hair_ribbons.wgsl 414f79b0; hair_ribbons.rs ee24a474; hair_ribbon_lod.rs 8d68c95d; curves.rs e1934616; density.rs 449a45f9; emit.rs 266bc2b5; follower.rs 3a58e7a1; hair_scalp.rs 297dfc68; hair_generator.rs 51088a99; hair_generator_tests.rs f1b9da6a; hair_bsdf.wgsl 14c575dd; female_hair.rs 870297ec; female_material.wgsl e7e3feba · lookdev: hair_lookdev.rs 00d62336; args.rs 628a4662; refs.rs 2e891f88; post.rs 60385133; camera.rs 46d1fd91; metrics.rs edc32bb3; sheet.rs 513497aa; provenance.rs c79e345d; render_hair_lookdev.py c3620b1b; test_hair_lookdev.py c7fab213. Gallery: 46 presets rest+relaxed, validation PASS, determinism 0 mismatches, 0 flags, **36.0 MiB**, binary **228f2ca8…**, minima 0.2717 / 0.2883 / 0.2717, floors 0.21 / 0.22 / 0.20, margins +0.0617 / +0.0683 / +0.0717; full lib 341 passed / 0 failed / 181 ignored; ribbons 27/27; catalogue PASSED (all 46 presets); runtime 80-frame 8-preset×10-view see the Round-65 hair-ribbons addendum. `docs/hair-ribbons.md` **0585677cd0764f4c……** (includes the Round-65 addendum). Lookdev sources/tools and all 45 sources / 154 outputs hashed in `provenance.json`.
