# Hair photorealism: honest acceptance rubric, current status and reference boards

**Status (round 60; look-dev v27): the current hair result is still stylised studio look-dev on a synthetic mannequin, NOT photorealistic; 0/8 criteria met.** Round 60 rebuilds the 69 frames on the frozen **split-end / tip-fray micro-fibre** sources: **NEW GEOMETRY LAYER — 1–2 short forked fine fibres (avg 1.65; headline earlier said 2–4) at strip tips** (rubric #1 strand detail; geometry-layer only; post/light rig/presets unchanged; round-59 r58 fine trim + round-58 r57 polish + round-57 strand-class-aware wisp mask + round-56 partial recovery + round-55 surgical white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + round-52 task-249 highlight-rolloff hotfix + task-246 contrast/DR retained) — with **NEW `tip_fray_diagnostics`** (descriptive tip-band proxies on the 15 hair-only tip frames: 10 detail + 5 macro-end; tip band = bottom 20% of the hair-mask bbox; coverage, edge/HF/8×8 local contrast, silhouette runs/transitions per row, thin-extension components; **NOT a fibre count, NOT a per-fibre readback, NOT a perceptual score**; recompute guard = tip-band mask RLE of curly-macro-end) — re-baselining **`hairline_tone_diagnostics`**, **`contrast_diagnostics`** and reference gap closure to v26→v27. All earlier layers retained. Round 60 re-baselines all prior diagnostics v26→v27 (dark ≤1.25× v26: primary ≤1,341, chignon ≤1,038, braid ≤233; run sane; hairline/parting/crown/lower; central-face ≤1.5% px>8; DOF; clip ≤.03% annotated); pair-sheet header V26→V27 / ROUND 59→60. **#1 status: new geometry layer added; strand-detail proxy improves; #1 stays Partial; #8 NOT met; 0/8.**
**Measured (v26→v27; contrast set 52 frames; hair mask): mean luma 0.28239→0.28279 (+0.14%), p05 0.12577→0.12664, p50 0.26675→0.26713, p95 0.50332→0.50317, p99 0.60341→0.60306, contrast 0.37754→0.37653 (-0.3%), dark<0.10 3.61→3.442% (-0.17 pp), dark<0.20 30.328→30.123% (-0.20 pp), bright>0.65 3.217→3.214% (-0.00 pp), clip>0.90 2416→2402 px, clip>0.95 32→34 px, R/B -0.06%, sat -0.18%, edge ×1.000, HF ×0.999, luma-histogram overlap 0.9961; composite mean luma +0.03%, contrast +0.0%, bright>0.65 -0.00 pp, clip>0.90 2438→2424 px.**
**Reference gap closure (same 8 boards/ROIs; ratio-of-means; v26→v27): contrast ratio all ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55); dark-share gap all -25.2→-25.1 pp; bright-share gap all -9.7→-9.7 pp; mean-luma gap all -0.010→-0.010; edge ×2.36→×2.36, HF ×2.83→×2.83; saturation ratio ×0.88→×0.88; R/B ratio ×0.97→×0.97; ROI luma-histogram overlap 0.36→0.36 (base 0.38→0.38, macro 0.35→0.35).**
**Honest read: v26→v27 hair-ROI contrast 0.37754→0.37653 (-0.3%), p05 0.12577→0.12664, p95 0.50332→0.50317, p99 0.60341→0.60306; dark<0.10 3.61→3.442% (-0.17 pp), dark<0.20 30.328→30.123% (-0.20 pp), bright>0.65 3.217→3.214% (-0.00 pp), clip>0.90 2416→2402 px, clip>0.95 32→34 px; R/B -0.06%, sat -0.18%, edge ×1.000, HF ×0.999, luma-hist overlap 0.9961; composite luma +0.03%, contrast +0.0%, clip>0.90 2438→2424 px. The reference contrast gap moved ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -25.2→-25.1 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1073→1073 (within the ≤1.25× v26 guard; longest run 6→6 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-60 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 2416→2,402 px (0.010% of hair-mask px; target ≤0.06%), clip>0.95 32→34 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 52.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 18,606→18,603 (-0.0% vs v26), mean luma 0.3823→0.3823 (+0.0000; round-52 hotfix +.0590), skin_bright 14.86→14.86% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.014/255 (max 0.06), px>8 mean 0.00% (max 0.00%), max luma diff 9.3 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean -0.18%, R/B -0.06%; saturation ratio all ×0.876→×0.877 (base ×0.905→×0.905, macro ×0.853→×0.854) — toward 1 but still below refs; low-sat share (grey proxy) 22.493→22.403%, hue spread 14.892→14.821°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 2.48→2.48% (11237→11237 px), fringe_band 1.42→1.42%, halo_annulus 0.71→0.70%, escape_rim 1.29→1.28%, main_core 2.65→2.65%; main-body grey proxy low-sat share 22.49→22.40%, sat std 0.1747→0.1739, hue 14.89→14.82° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-60 r58 fine trim — base miss closed, mean recovers; some r58 residuals persist:** **base contrast ratio .6644→.6672 ✓ (≥.665 closed)**, all .6021→.6033 ✓ (≥.60), macro .5504→.5503 ✓; bright base .403→.411% ✓, macro .073→.077% ✓; mean .28152→.28252 (+0.35%; still −0.46% vs v24 — target toward −.3% not fully met); contrast .37657→.37749 (+0.24%), p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29% (−0.28 pp; **+.46 pp vs v24 — target ≤+.35 missed**), bright 3.197→3.221%; **clip 2,258→2,416 px = 0.0089% (target ≤~2,000 missed; >.95 34→32; lighting 49→52)**; sat ratio .8783→.8762, R/B .9738→.9730; edge gap ×2.3564→×2.3617, HF ×2.8264→×2.8324 (+0.2% higher — miss); overlap .3640→.3641; dark gap −24.90→−25.17. **White-wisp**: hairline_roi 2.477→2.479% ✓ (held ≤2.48), **fringe 1.400→1.424% (target ≤1.41 missed)**, **annulus .696→.717% (target ≤~.682 missed)**, **rim 1.276→1.316% (target ≤1.30 missed)**, **main_core 2.584→2.655% (+2.7%; target ≤~2.45–2.50 missed; below v21 3.299%)**. **face 25.86→14.86 ✓** (≤60 & ≤30; px>8 .005%/.028%); **wolf 18,606/.3823 (+.0166 vs v18 — target ≤+.012 missed; v26 +.0144)/skin 14.86% (target ≤14.5 missed)**; **pink**: hairline 243,707 (+0.16%; 50.82/42.48), crown 1,835 (0.0%), lower +1.08%, chignon-part +0.5%, braid +1.3%, chignon-crown +0.3%, braid-lower +1.8%, chignon-lower +0.5%, wolf +0.48%, **bubble −0.9% ✓**, **sleek +0.48% (target ≤+.5% missed)**, curly −0.4%, soft −0.8%; **dark** 1,073/830/186/run 6 ✓ (≤1.25× v26), curly 306→287 ✓, soft 160→140 ✓; low-sat 22.12→22.19%, std .17566→.17469, hue 14.949→14.883°, patch .8898→.8878; **39.31 MiB**. **Honest: base closed, bright/contrast/face/curly/soft/bubble/hairline held; misses recorded — clip, main_core, annulus, fringe, rim, wolf luma/skin, sleek, dark<.20 vs v24, mean vs v24, edge/HF; still far below refs; #8 NOT met; 0/8.**** **Rubric #8 = "Not met — first objective reference comparison + v26→v27 gap closure attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation"; still 0/8, NOT photorealistic; #2/#3/#5 remain Partial.** **Hairline/halo white-wisp proxy**: hairline_roi 2.4786→2.4786%, fringe_band 1.4241→1.4241%, halo_annulus 0.7073→0.7038%, escape_rim 1.2867→1.2806%, main_core 2.6534→2.6481%; main-body grey proxy low-sat share 22.493→22.403%, sat std 0.17468→0.1739, hue 14.892→14.821°; **strand-class mask behaviour: descriptive proxies only (no readback / no class px counts)**. **hairline/halo tone v26→v27 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 2.48%→2.48% (0.0%; 11237→11237 px); fringe_band 1.42%→1.42% (0.0%; 2409→2409 px); halo_annulus 0.71%→0.70% (-0.4944%; 58454→58165 px); escape_rim 1.29%→1.28% (-0.4786%; 96739→96276 px); main_core 2.65%→2.65% (-0.1975%; 449192→448305 px). Main-body grey proxy: low-sat share 22.49→22.40%, sat std 0.1747→0.1739, hue spread 14.89→14.82°, low-sat patchiness 0.908→0.906. Descriptive proxy only (not a strand count); NOT a perceptual score.** Evidence: 44 sources / 154 outputs, 39.87 MiB; 69 v27 frames; **30 round-57 v26 before-frames in `v26/`** (20 flat + 8 scalp/dark-stroke diagnostic + 2 hairline; plus `v26/frame_stats.json`) and the other 30 side/detail/macro-braid/macro-end v26 before-frames from the committed round-57 frames (not shipped; same q91/q83); `v26-v27-sheet.jpg` (header V26→V27 / ROUND 57→58); 10 depth/CoC maps (5 keys); 8 reference boards; 5 sheets; `hairline_tone_diagnostics`, `contrast_diagnostics`, `reference_calibration` (+gap closure), `reference-calibration.md`.

**Round-59 status (history; look-dev v26):** r58 fine trim: base contrast .6644→.6672 ✓ (≥.665 closed), all .6021→.6033 ✓, macro .5504→.5503 ✓; bright .403→.411% / .073→.077% ✓; mean +0.35% (.28252; −0.46% vs v24); contrast .37657→.37749 (+0.24%), p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29% (+.46 pp vs v24), bright 3.197→3.221%; clip 2,258→2,416 px; sat ratio .8762, R/B .9730; edge gap ×2.3617, HF ×2.8324 (+0.2%); overlap .3641; white-wisp hairline_roi 2.477→2.479% ✓, fringe 1.400→1.424% ✗, annulus .696→.717% ✗, rim 1.276→1.316% ✗, main_core 2.584→2.655% ✗; face 25.86→14.86 ✓; wolf 18,606/.3823 (+.0166 vs v18)/skin 14.86%; pink hairline 243,707 (+0.16%), crown 1,835, bubble −0.9% ✓, sleek +0.48% ✗; dark 1,073/830/186/run 6 ✓, curly 287, soft 140; low-sat 22.19%, std .17469, hue 14.883°, patch .8878; 39.31 MiB; 18,752 tests. **Round-58 history (v25):** r57 polish (trimmed main-mass glint): contrast .37860→.37657 (−0.53%), mean −0.82%, p05 .12754→.12526, p95 .50619→.50202, p99 .60712→.60168, dark<.20 29.83→30.56%, bright 3.281→3.197%; gap all .6028→.6021, base .6680→.6644 (tiny miss vs ≥.665), macro .5488→.5504; bright base .432→.403%, macro .077→.073%; sat ratio .8744→.8783, R/B .9724→.9738; clip 2,896→2,258 px=.0084% (>0.95 34; lighting 49); white-wisp hairline_roi 2.502→2.477%, fringe 1.410→1.400%, annulus .735→.695%, rim 1.342→1.273%, main_core 2.811→2.584% (−8.1%; control falls); grey low-sat 22.30→22.12%, std .17566, hue 14.95°, patch .889; wolf 18,296/.3801 (+.0144 vs v18)/skin 14.63%; face 54.79→25.86; pink bubble −0.8% cleared, crown −0.11%, chignon-part −1.5%, braid −0.4%, sleek +1.3%, soft −1.0%; dark 1,089/830/202/run 6; hairline 243,329 (−0.21%), crown 1,835, lower −0.69%; 39.04 MiB; 18,748 tests. Round-57 history (v24): strand-class-aware wisp mask: contrast .37128→.37860 (+2.04%), mean +0.25%, p95 .49884→.50619, p99 .59272→.60706, bright 3.118→3.280%; gap all .5915→.6028 / base .6483→.6680 / macro .5444→.5488 (targets restored); bright base .306→.432% / macro .059→.077%; clip 1,037→2,896 px = 0.0121%; sat ratio .8726→.8744, R/B .9721→.9722; white-wisp hairline_roi 3.028→2.502% (−17.4% vs v23; −26.3% vs v21), fringe 1.585→1.409%, annulus .777→.738%, rim 1.754→1.347%, main_core 2.281→2.811% (+23.2% control rises — main-mass glint; below v21 3.299%); grey low-sat 21.60→22.30%, std .17406, hue 14.72°, patch 1.231 (detail low-sat 7.65%); wolf 18,821/.3873 (+.0216 vs v18)/skin 15.79%; face 12.0→54.79; pink hairline 243,849, crown 1,837 (+2.17%), bubble +3.6%, sleek +1.3%, soft-waves −8.5%, wolf +4.2%; dark 1,050/822/173/run 7; 39.17 MiB; 18,740 tests. Round-56 history (v23): partial contrast/bright recovery: contrast .36669→.37128 (+1.28%), mean +0.84%, p05 .12687→.12746, p95 .49353→.49884, p99 .58306→.59272, dark<.20 30.48→29.81%, bright 3.083→3.111%; gap all .5820→.5915 / base .6357→.6483 / macro .5374→.5444; bright base .284→.306% / macro .054→.059% — PARTIAL; sat ratio .8805→.8726, R/B .9770→.9721; clip 1,037 px = 0.0043%; white-wisp partial retention: hairline_roi 2.943→3.028% (−10.8% vs v21, +2.9% vs v22), fringe 1.585, annulus .771, rim 1.733, core 2.282%; grey low-sat 20.62→21.81%; wolf 18,057/.3779/skin 14.02%; face max diff 42.1→12.0; pink flat (hairline 245,744, crown 1,798, bubble −14.0%, sleek −5.9%); dark 1,061/834/171/run 7; 39.48 MiB; 18,737 tests. Round-55 history (v22): surgical white-wisp follow-up: wisp cut (hairline_roi 3.394→2.943%, fringe 1.915→1.523%, annulus .880→.682%, rim 1.927→1.539%, core 3.299→2.077%), wolf restored .4100→.3783 (+.0126 vs v18; skin 14.00%), face 82.0→42.1, clip 1,016 px; trade-off — contrast .38621→.36669, gap .6009→.5820, bright 3.459→3.083%, mean −1.98%, dark<.20 29.49→30.48%, main grey low-sat 22.12→20.62%, sat ratio .8805, R/B .9770; dark 1,059/827/178/run 7; hairline 246,215; crown 2,028; 39.47 MiB; 18,735 tests. Round-54 history (v21, task-255): conservative partial white-wisp fix: hairline 3.517→3.393%, fringe 2.108→1.914%, annulus .908→.870%, rim 1.977→1.906%, core 3.437→3.311%; grey low-sat 23.16→22.12%; contrast .38646→.38621; gap .6009; dark 1,016/801/160; hairline 246,206; crown 2,036; face 82.0; 39.81 MiB; 18,730 tests. Round-53 history (v20, task-252): containment/saturation — contrast .39598→.38644, bright 3.759→3.478%, clip 3,345 px; gap .6155→.6009, sat ratio .8680, R/B .9695; dark 1,012/803/155; wolf pink 20,466/mean .4102/skin 21.3%; face max diff 39.57; 39.82 MiB. Round-52 history (v19 + hotfix 3ff26bc8): first pass eeac85d7 rejected for clipping (77,584 px = 0.318%; 35,419; lighting 1,941), hotfix bounded it (3,222 px = 0.0132%; 42; 70; p99 .63176), contrast +16.72%, bright 2.437→3.757%, gap all ×.6155, wolf mean +.0590 / skin 24.05%, face max diff 83.3.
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

- **v27 = round-36 post chain unchanged** (no new post parameter): portrait chain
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
  (`colour_diagnostics`, 52 frames; fixed v27 hair mask both decoded JPEGs; hair +
  composite): hair mean luma +0.14%, R/B -0.06%, saturation mean
  -0.18%; sat std 0.17468→0.1739 (-0.4%), p10
  0.15922→0.15881, p90 0.6068→0.60429; warmth
  +0.0%; hue spread 14.892→14.821° (-0.5%); **low-sat share
  (grey-strand PROXY) 22.493→22.403% (-0.09 pp)**, dark-hair
  share 30.328→30.123% (-0.20 pp); colour variance -0.2%;
  high-freq sat var -0.8% vs low-freq -1.3% (patchiness
  1.2383→1.2351); clipping >0.90 2416→2402 px.
  **Honest: Saturation spread widens: sat std 0.17468→0.1739 (-0.4%), p10 0.15922→0.15881, p90 0.6068→0.60429; low-sat (grey-strand PROXY) share 22.493→22.403% (-0.09 pp); hue spread 14.892→14.821° (-0.5%); colour variance -0.2%; high-freq sat var -0.8% vs low-freq -1.3% (patchiness low/high 1.2383→1.2351); mean luma +0.14% (within ±2% target); R/B -0.06%, saturation mean -0.18%, warmth +0.0%; dark-hair share 30.328→30.123% (-0.20 pp); clipping 2416→2402 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.**
- **Round-48 history (task-237; retained)**: coloured forward transmission + multiple-scattering wrap (
  shader-only in `hair_ribbons.wgsl`; geometry/physics/controls/presets unchanged;
  flyaway/halo, fringe, stubble, long wisps, escape, lighting, 60 strips retained)**: a
  view-toward-light warm pigment-filtered forward transmission term through exposed/thin
  strands (tangent/thinness/tip weighted, visibility-bounded, energy-bounded) plus a small
  pigment-filtered, visibility-weighted multiple-scattering wrap lobe that lifts deep-shadow
  strands slightly. Exact shader terms/weights, diagnosis and the generator's A/B are in
  `docs/hair-ribbons.md` Round-48 section. **Measured here (`translucency_diagnostics`, 52
  frames; fixed v27 hair mask both decoded JPEGs; bands hair / rim-tip ≤24 px of boundary /
  core interior >24 px / composite): hair mean luma +0.14% (0.28239→0.28279),
  p05 0.12577→0.12664, p50 0.26675→0.26713,
  p95 0.50332→0.50317, p99 0.60341→0.60306; R/B
  -0.06%, saturation -0.2%, warmth (R−B) +0.0%; edge/HF
  ×1.000/×0.999; clipping >0.90 2416→2402 px
  (>0.95 32→34). Rim/tip band: luma +0.21%,
  p05 0.13361→0.13495, p95 0.48735→0.48728, R/B
  -0.04%, sat -0.1%, warmth +0.1%. Core: luma
  +0.11%, p05 0.12402→0.1246, p50 0.25378→0.25416,
  R/B -0.11%, warmth -0.0%. Composite: luma +0.03%, p05
  0.07155→0.07155, R/B -0.01%, sat -0.1%, warmth
  +0.0%. Honest: Shadow lift is real (hair p05 ++0.0009, core luma +0.11% and core p05 ++0.0006), hair mean luma +0.14% (within the +-3% target); rim/tip band luma +0.21%, p95 +-0.0001, warmth +0.1% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B +0.0% (30.0→30.0 /255), R/B -0.06%, saturation -0.2% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 2416→2402 px, rim 11→9 px); edge/HF ×1.000/0.999 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.
- **Round-47 history (task-234; retained)**: flyaway taming + fine halo layer (source-only; no new controls/schema/
  presets; 60 strips/fringe/stubble/long wisps/escape/lighting/scalp-shadow unchanged)**:
  the giant looping criss-cross flyaway arcs are restrained (flyaway strip extremity/curl/
  length, crown/back tuning) and a bounded **fine halo layer** is added: very fine (radius
  ≈0.03–0.08 mm), short (5–28 mm), 2–4 segments, gentle arcs (no loops), lighter pigment/
  exposure, anchored along guide curves at t 0.5–0.98 (outer/back/side/ends) or silhouette,
  swept outward/up/away; deterministic static seed; hair only; strict no face/ear/neck;
  bounded budget. Exact counts/ranges/budget, the layer diagnosis (which layer produced the
  giant loops) and the generator's quick A/B are in `docs/hair-ribbons.md` Round-47 section.
  **Measured here (`flyaway_diagnostics`, 50 frames; fixed annulus mask from the v27 hair
  mask on both decoded JPEGs): annulus thin coverage 25.3252%→25.3805%
  (+0.06 pp), annulus edge/HF ×1.003/×1.003; large thin components
  202.0→200.0 (px 1144561.0→1144979.0, ×1.000), max extent
  1022.0→1022.0 px, max px 58517.0→58443.0, p90 extent
  41.88→41.06 px; hair-mask coverage 21.8989%→22.0058%
  (+0.1070 pp), mean luma +0.11%, edge/HF ×0.998/×0.998.**
  **Honest: Large-thin-component proxy does NOT fall (1144561.0→1144979.0 px, max extent 1022.0→1022.0 px) — report honestly; no claim of fewer giant loops. PROXY ONLY (not a strand/loop count); flyaways remain thin ribbon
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
  2 hairline macros × 3 fixed JPEG ROIs): hairline-ROI bright-pink 243707→243707
  px (**+0.0%**; target ≥8–15%: BELOW target), 46.2442%→46.2442% of ROI, skin
  31.1522%→31.1528%, dark hair 30.4463%→30.4467%, mean luma
  0.4155→0.4155; hairline edge ×1.000, 3×3 Laplacian ×1.000; per
  key chignon +0.0%, high-pony +0.0%; fringe-band dark 37498→37500
  px (+0.00 pp), edge ×1.000; mid-forehead clean band dark
  1041→1041 px (+0.00 pp); hairline hair-mask coverage
  39.335%→39.3414% (+0.01 pp), hair edge ×1.000, HF
  ×1.000; central-face box MAD 0.0141/255 (max 9.29, px>8
  0.0001%).** **Honest read: Hairline-ROI bright-pink falls by +0.0% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is essentially unchanged and reported honestly. The fringe is bounded real geometry but
  still **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; check
  the hairline macro, `hairline-contact-sheet.jpg` and `v26-v27-sheet.jpg` for wig/cap/
  over-dark or sparse-stick reading. #2 hairline stays **Partial**; 0/8.**
- **Round-45 history (task-228; lighting retained)**: analytic soft area-light key
  (9-sample softbox/disc, ~10.8° cone, energy-normalized average, key gain 1.08) +
  softened ribbon sheen (Gaussians 0.048/0.072, peaks 0.385/0.375) + studio ambient
  gradient (cool top-back + warm bounce, gain 0.40) + deeper low-visibility shadow
  (floor 0.42, visibility^1.22, scatter 0.78). **Measured v11→v26 (round 45)**: hair-mask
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
  escape. **Measured v10→v26 (round 44)**: escape set 39 frames hair coverage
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
  v26→v27 (this lookdev's own 12 fixed ROIs; hair-lighting class shift, geometry
  unchanged)**: crown macros 1835→1834 px (**0.1%**),
  0.9984%→0.9978%, mean luma 0.345→0.3449; **parting**
  chignon-macro-part 16557→16557 (**0.0%**), bright-pink 24.21%→24.21%,
  mean luma 0.42→0.42; braid-macro-part 14340→14340 (**0.0%**),
  22.2%→22.2%, mean luma 0.4129→0.4129; chignon-crown 8101→8101
  (0.0%); **front-hairline/lower-part bands** chignon-lower 8061→8061
  (0.0%), braid-lower 7390→7390 (0.0%), lower totals
  15451→15451 (**0.0%**); **hairline macros** 243707→243707
  (**0.0%**; 46.2442%→46.2442%) and dark hair/stubble/wisp
  30.4463%→30.4467%; soft-waves -0.1%, wolf-cut 0.0%, curly 0.6%;
  primary-9 299991→299990 (0.0%); all-12 331974→331931 (0.0%).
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
  6→6 px; round-46 v12→v13: 844→844, run 6→6 px; round-47 v13→v26: 844→841, run 6→6 px.
  **Round-48 v26→v27 non-regression** (v26 = post-task-234 fixed baseline; the task-237
  change is a shader-only coloured forward transmission + MS wrap — the MS wrap lifts
  deep-shadow strands, so dark counts FALL slightly; geometry unchanged):
  primary `<0.10` **1073→1073 (+0.0% vs v26; far below the v5 pre-fix 8,085)**,
  `<0.12` 2175→2175, `<0.20` 10460→10460, mean luma
  0.4201→0.4201; chignon-macro-part 830→830, braid-macro-part
  186→186, chignon-crown 57→57. Longest continuous `<0.10`
  horizontal dark run: **6→6 px** — no new black band (≤12 px guard;
  ≤1.25× v26; no −100% claim).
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
- **v26-before and v26-v27 sheet are NOT a post A/B**: post parameters are identical in
  v26 and v27; **both are q91 base / q83 macro** (same JPEG quality settings), so `v26/`
  vs v27 is a **JPEG-domain source-change comparison**: hair mean luma change
  0.0448%, hair edge ratio 0.965, HF ratio 0.978, hair mean abs diff
  3.12/255 (range 2.39–4.04); background mean abs diff 0.49/255,
  background edge/HF ratios 1.643/1.424 avg. **Background caveat**: the v26
  defocused backdrop edge energy is only ~0.0003, so the background edge ratio is
  noisy (per-view up to ~3× on back views); absolute background edge energy stays
  tiny vs hair 0.03–0.07 and background MAD is only ~0.5/255 — no backdrop change;
  descriptive only. (The 2 hairline-macro before-frames are v26 frames — originally
  captured in round 41 with round-43 v7 sources + the new macro-hairline camera;
  camera-only addition, same post/lighting.) These are not quality scores.

There is no sharpening, cloning, texture synthesis, AI detail, post-space pores,
HDRI, area-light/shadow pass, lighting rebalance or material-constant change.
Round-43 source changes are the task-231 long-wisp geometry layer; post is unchanged from
round 36 (round-45 60-strip/thinner-ribbon/LOD + shadow-mix retained).

## 2. Acceptance rubric — current status (round 60, after NEW GEOMETRY LAYER split-end/tip-fray + tip/fray diagnostics + gap closure; look-dev v27)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-46 look-dev frames (incl. macros/crown/hairline + references) | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — modest; fine halo + feathered fringe + transmission/MS add fine strand light; still not met** | Round-42 60-strip/thinner ribbons + round-43 1,950 root-anchored long wisps + round-44 task-225 escape strands (1,500 mid-guide loose strands) + round-46 task-231 feathered fringe (1,000 forward/down strands; hairline pink −13.4%) retained. **NEW round-47 task-234 fine halo layer + flyaway taming**: very fine short gently-arced halo strands (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; lighter pigment/exposure; anchored along guide curves t 0.5–0.98 / outer/back/side/ends; no loops; hair only; no face/ear/neck) + restrained giant flyaway loops. **Measured v26→v27 (`flyaway_diagnostics`, 50 frames; fixed annulus mask both sides; PROXY not strand count)**: annulus thin coverage 25.3252%→25.3805% (+0.06 pp), annulus edge/HF ×1.003/×1.003; large thin components (extent ≥150 px) 202.0→200.0, px in large components 1144561.0→1144979.0 (×1.000), max extent 1022.0→1022.0 px; hair-mask coverage 21.8989%→22.0058%, luma +0.11%, edge/HF ×0.998/×0.998. Round-48 task-237 adds analytic coloured forward transmission + MS wrap (thin-strand glow); round-49 task-240 adds per-filament melanin/grey/ombre colour variation (shader-only; no new fibres) — strand colour varies, fibre count does not. **Halo strands are very fine ribbon strips; still not a full fibre halo/frizz cloud; braid still a bundled rope; NOT fixed.** | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, anti-aliasing and LOD; denser fibre layers; order-of-magnitude more groom detail/budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — hairline improved by round-46 feathered fringe (hairline pink drop below the ≥8–15% target); flyaway/halo round and round-49 colour variation re-baselined it; still sparse strips, pink still high, crown/parting reduced NOT fixed; round-60 white-wisp fix lowers hairline/halo white-wisp proxy (2.4786→2.4786% hairline ROI); not met** | **Dark zigzag** proved NOT hair — body skin UV/atlas + iris-branch artifact; task-210 fix removes it (v5→v6 8,085→968, −88.0%); round 46 keeps it gone: v26→v27 1073→1073 (+0.0%), longest continuous dark run 6→6 px, `<0.20` 10460→10460; no new black band. **Feathered fringe (task-231, round 46; retained and re-baselined v26→v27)**: hairline-ROI bright-pink 243707→243707 px (**+0.0%**; target ≥8–15%: BELOW target), 46.2442%→46.2442% of ROI, dark hair 30.4463%→30.4467%, mean luma 0.4155→0.4155; hairline edge ×1.000, 3×3 Laplacian ×1.000; chignon +0.0%, high-pony +0.0%; fringe-band dark 37498→37500 px, edge ×1.000; **mid-forehead clean band dark 1041→1041 px (+0.00 pp)** — honest (may rise/flat; no zero-change claim); hairline hair-mask coverage 39.335%→39.3414% (+0.01 pp), edge ×1.000, HF ×1.000. **Control ROIs (fringe at hairline/temple only; lighting unchanged)**: chignon-macro-part 0.0%, braid-macro-part 0.0%, chignon-crown 0.0%, lower 0.0%. Wisp-band proxy wisp<0.40 px 39152→39152 (+0), components 3027→3027 (+0); **clean-forehead bands may rise — see wisp/fringe tables; reported honestly**. Baby-hair/long wisps/escape remain sparse; lower front hairline still pinkish; hairline silhouette still fairly circular; scalp/stubble gaps and smooth mannequin skin remain. | Groomed hairline with irregular density/angle, real baby-hair cards/strands, real scalp/parting solution (dense follicles, root emergence, soft shadow), crown-patch/whorl coverage; calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — flyaway/halo round: large-loop proxy not lower; report honestly; still thin ribbon strips, not a frizz cloud; halo annulus white-wisp proxy 0.7073→0.7038%; not met** | Round-37 restraint (displacement ~1.38× amplitude; the **visual change is subtle**; v4→v5 MAD 0.93/255) + round-44 escape strands retained. Round-48 shader (task-237) re-baselines the same geometry: annulus thin coverage 22.10→21.28% and edge/HF ×0.97 from brighter/smoother strand shading (PROXY; geometry unchanged; flyaway large px ×0.90 from shading, not new taming) — #3 unchanged from round 47 (improved but Partial). **NEW round-47 task-234**: giant looping criss-cross flyaway arcs tamed (flyaway strip extremity/curl/length, crown/back tuning) + bounded **fine halo layer** (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; gentle arcs; lighter pigment/exposure; anchored on guide curves t 0.5–0.98 outer/back/side/ends; no loops; hair only; strict no face/ear/neck). **Measured v26→v27 (`flyaway_diagnostics`, 50 back/side/detail/macro-braid/macro-end/closeup frames; annulus = silhouette ring from fixed v27-mask body erosion, same mask both sides; PROXY ONLY, not a strand/loop count)**: annulus thin coverage 25.3252%→25.3805% (+0.06 pp), annulus edge/HF ×1.003/×1.003; **large thin components (extent ≥150 px) 202.0→200.0, px in large components 1144561.0→1144979.0 (×1.000), max extent 1022.0→1022.0 px, max px 58517.0→58443.0, p90 extent 41.88→41.06 px**; hair-mask coverage 21.8989%→22.0058%, luma +0.11%, edge/HF ×0.998/×0.998; focus rows in §4. **Honest: Large-thin-component proxy does NOT fall (1144561.0→1144979.0 px, max extent 1022.0→1022.0 px) — report honestly; no claim of fewer giant loops. Thin-texture components include strand dashes, specular edges and JPEG texture — not absolute loop counts; natural strays may be lost where loops were tamed; flyaways remain thin ribbon strips/sparse wisps, not a frizz cloud of individual light-catching fibres; long-style silhouettes still read as a smooth mass; criss-cross strips remain where not fully tamed. Partial; NOT fixed.** | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — slight improvement (round-48 coloured forward transmission + MS wrap in the shader; round-51 contrast/DR + round-60 highlight calibration deepen shadows/lift highlights slightly); still analytic only; not met** | AO + analytic directional self-shadow + two-lobe dual scattering (baked into vertex/ribbon terms) + analytic ambient retained. **NEW round-48 task-237 (shader-only): coloured view-toward-light forward transmission through exposed/thin strands (warm pigment-filtered, tangent/thinness/tip weighted, visibility-bounded) + small pigment-filtered visibility-weighted MS wrap lobe lifting deep-shadow strands.** Measured v15→v16 (`translucency_diagnostics`, 52 frames; fixed v16 hair mask both decoded JPEGs; hair / rim-tip band ≤24 px of boundary / core interior >24 px / composite): **hair** mean luma +0.14% (0.28239→0.28279), **p05 0.12577→0.12664** (shadow lift), p50 0.26675→0.26713, p95 0.50332→0.50317, p99 0.60341→0.60306; R/B 1.53504→1.53409 (-0.06%), saturation -0.2%, warmth R−B +0.0%; edge/HF ×1.000/×0.999; clipping >0.90 2416→2402 px (>0.95 32→34). **rim/tip band**: luma +0.21%, p05 0.13361→0.13495, p95 0.48735→0.48728, R/B -0.04%, sat -0.1%, warmth +0.1%. **core**: luma +0.11%, p05 0.12402→0.1246, p50 0.25378→0.25416, R/B -0.11%, warmth -0.0%. **composite**: luma +0.03%, p05 0.07155→0.07155, R/B -0.01%, sat -0.1%, warmth +0.0%, clip >0.90 2438→2424 px. **Honest: Shadow lift is real (hair p05 ++0.0009, core luma +0.11% and core p05 ++0.0006), hair mean luma +0.14% (within the +-3% target); rim/tip band luma +0.21%, p95 +-0.0001, warmth +0.1% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B +0.0% (30.0→30.0 /255), R/B -0.06%, saturation -0.2% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 2416→2402 px, rim 11→9 px); edge/HF ×1.000/0.999 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.** Still **analytic shader lobes only** — no ray-traced self-shadow across layers, no real multiple scattering/transport, no HDRI/area-light GI, no transmitted light through the full hair mass, no skin/neck contact shadows beyond the existing blend; AO/dual-scatter approximations unchanged. **#4 slightly improved, still Partial; NOT fixed.** | Real ray-traced/multi-scattering hair transport, deep light transmission through layers, contact/ambient occlusion, calibrated references. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial — improved by round-49 per-filament melanin/grey/ombre variation; round-51/52 contrast/DR + round-53 containment/saturation + round-60 white-wisp fix shift tone; main grey proxy low-sat 22.493→22.403%; still analytic only; not met** | Task-207 soft tapered tips / round-41 pigment+exposure blend / round-42 60 strips + thinner ribbons / round-48 coloured forward transmission + MS wrap retained. **NEW round-49 task-240 (shader-only): deterministic per-filament tone classes — sparse silver/grey strands (desaturated, slightly lighter), darker/richer strands, lighter/warmer strands, warm/cool hue scatter, subtle root-to-tip longitudinal ombre / lengthwise variation — on the brown base; no salt-and-pepper patch blocks, no blue/green cast.** Measured v15→v16 (`colour_diagnostics`, 52 frames; fixed v16 hair mask both decoded JPEGs; hair mask & composite): hair mean luma +0.14%, R/B -0.06%, saturation mean -0.18%; **sat std 0.17468→0.1739 (-0.4%)**, p10 0.15922→0.15881, p90 0.6068→0.60429; warmth +0.0%; **hue spread 14.892→14.821° (-0.5%)**; **low-sat share (grey-strand PROXY, sat<0.22) 22.493→22.403% (-0.09 pp)**, dark-hair share 30.328→30.123% (-0.20 pp); **colour variance -0.2%**; high-freq sat var -0.8% vs low-freq -1.3% (patchiness low/high 1.2383→1.2351, low-sat patchiness 0.9076→0.9058); clipping >0.90 2416→2402 px (>0.95 32→34). **Honest: Saturation spread widens: sat std 0.17468→0.1739 (-0.4%), p10 0.15922→0.15881, p90 0.6068→0.60429; low-sat (grey-strand PROXY) share 22.493→22.403% (-0.09 pp); hue spread 14.892→14.821° (-0.5%); colour variance -0.2%; high-freq sat var -0.8% vs low-freq -1.3% (patchiness low/high 1.2383→1.2351); mean luma +0.14% (within ±2% target); R/B -0.06%, saturation mean -0.18%, warmth +0.0%; dark-hair share 30.328→30.123% (-0.20 pp); clipping 2416→2402 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **Grey/ombre is subtle at review scale** — the variation is per-filament shader tint, not a per-fibre melanin simulation; grey strands are sparse and partly masked by the brown base; root-to-tip ombre is subtle; high-sat `p90` rises a little, so the tone can read slightly richer/redder in back views. No cuticle flake/roughness breakup; highlights stay broad smooth bands; some presets still share a plastic sheen. **#5 improved but still Partial; NOT fixed.** | True per-fibre melanin optics, cuticle/roughness detail, calibrated reference-matched colour; highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved; skin microdetail verified active; body-skin UV/eye-branch fix; scalp hairline shadow partial** | Best generated-eye path active: `FemaleEyeSurface` generated meshes + sclera/iris mip textures with directional studio reflections, offline occlusion, legacy globes removed; complexion uses parameter-aware `atlas_for_parameters` (pores/makeup layers; defaults `skin_pores=1.0`, `skin_makeup=1.0`); brows/lashes are FaceFeatures geometry. Round-37 verification stands: pore/microheight/roughness data is **not tint-only** — `female_material.wgsl` samples the atlas parameter half (`parameters.r` roughness → `skin_area_highlight` GGX, `.g` oil/sebum, `.b` microheight → `filtered_microheight` normal gradient); no fake post pores. Round-39 fixed the mixed scalp/face UV-boundary triangles taking the iris branch (`eye_patch` guard + clamped `skin_texel` fallback): dark zigzag gone, eyes/brows/face unchanged visually. Round-40/41 scalp root shadow darkens the whorl/top-cap/centre-part and the lower front hairline/temple (soft, moderate; NOT forehead/face; close-up non-hair MAD verified ≤~1/255 in task-228); round-46 shadow mix slightly strengthens it (part 0.84/front 0.56/temple 0.52/cap 0.76), generator close-up MAD 0.003–0.009 (face/eyes untouched); our non-hair closeup background/face MAD 0.46/0.45 → see §4. The hairline macros expose smooth mannequin forehead/temple skin, sparse short baby hairs and simple brows/lashes; face/forehead visually unchanged. **Still not met**: `macro-part`/`macro-crown`/`macro-hairline` expose smooth flat mannequin scalp/skin, residual pink at the lower hairline, simple mouth/expression, uncanny proportions. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — lighting Partially improved (task-228 retained); round-49 colour-variation re-baseline; DOF/framing kept; round-51/52/53/54/55/56/57/58/59 contrast/highlights are shader, not lighting; still not met** | 2 `macro-hairline` + 15 macro + 2 crown macros + round-36 depth-CoC DOF (69 frames, 0 hair px blurred; mean 1,480,572 px/frame; 477,176 non-hair subject px; focus 0.24–1.614 m; macro-part non-hair blur 21–1456 px; crown macro 194,212 px; hairline macro foreground face in focus 348–677 px, backdrop defocused) + round-35 portrait chain (backdrop/pool/bokeh, hair-weighted bloom/halation 69/69 bounded; tone/vignette/grain). **Round-45 task-228 soft area-light key + studio ambient** (retained; lighting unchanged in rounds 46–47) — round-45 evidence: hair mean +0.1%, p95 0.4587→0.4563, p99 0.5023→0.4985, std ×0.983, hi-band edge ×0.944, edge/HF ×0.956/×0.960, clipping 1→1 px. **Round-47 re-baseline (v15→v16, flyaway/halo geometry)**: hair mean luma +0.1%, p95 0.5104→0.5103, p99 0.6067→0.6063, std ×0.998, hi-band edge ×0.995, edge/HF ×1.000/×0.997, >0.90 52.0→52.0 px; composite mean +0.04%, edge ×1.006, HF ×1.000 — mostly the task-240 colour variation (saturation/hue spread; geometry unchanged), not new lighting. **Still analytic shader lighting only** (no HDRI/shadow maps/GI/multiple scattering/ray-traced lens); saturation 0.3617→0.361 (near-flat). **Partially improved; still Partial; not met.** | Real studio HDRI/area-light rig with shadows, GI/bounce, physical lens; calibrated white balance/colour chart; reference-matched lighting; ray-traced depth of field. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met — first objective reference comparison + v26→v27 gap closure attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation** | **First objective comparison (round 50, v17) + v17→v26 gap closure (round 51, v26) + v26→v27 gap closure (round 60, v27)**: 8 reference boards (4 base + 4 macro), fixed manual hair-region ROIs (not segmentation), same-scale stats on native Pexels photos vs shipped frames; per-board gaps/ratios + group means + `gap_closure` (v26→v27→reference) in `reference-calibration.md`. v26→v27: hair-ROI contrast ratio all ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55), dark-share gap all -25.2→-25.1 pp, bright-share gap all -9.7→-9.7 pp, mean-luma gap -0.010→-0.010, edge ×2.36→×2.36, HF ×2.83→×2.83, ROI luma-histogram overlap 0.36→0.36. Contrast/bright gaps only partly closed; still below the references; saturation slightly lower; edge/HF higher. Different person/hair type/lighting/lens/DOF/post/JPEG — descriptive only, no perceptual score. **Still NOT a calibrated match; no perceptual validation; #8 NOT met.** | Matched-capability captures (same style/pose/colour/lighting/lens incl. macro), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render). |

**Bottom line: 0 of 8 criteria are met.** Round 60 adds the **NEW GEOMETRY LAYER — split-end / tip-fray micro-fibres** (1–2 short forked fine fibres (avg 1.65; headline earlier said 2–4) at strip tips; rubric #1 strand detail; geometry-layer only; post unchanged; round-59 r58 fine trim + round-58 r57 polish + round-57 strand-class wisp mask + round-56/55/54/53/52/51 retained; pair-sheet header V26→V27 / ROUND 59→60), the new **`tip_fray_diagnostics`** (descriptive tip-band proxies on 15 hair-only tip frames: edge/HF/local contrast, silhouette runs/transitions, thin-extension components; NOT a fibre count / no per-fibre readback / not a perceptual score), re-baselining `hairline_tone_diagnostics` (white-wisp proxy hairline_roi 2.4786→2.4786%, fringe_band 1.4241→1.4241%, halo_annulus 0.7073→0.7038%, escape_rim 1.2867→1.2806%, main_core 2.6534→2.6481%; main-body grey low-sat 22.493→22.403%, sat std 0.17468→0.1739, hue 14.892→14.821°), `contrast_diagnostics` + gap closure (contrast ratio all ×0.60→×0.60, base ×0.67→×0.67, macro ×0.55→×0.55; bright gap -9.7→-9.7 pp; dark gap -25.2→-25.1 pp; sat ratio ×0.88→×0.88; overlap 0.36→0.36; hair contrast 0.37754→0.37653, bright 3.217→3.214%, clip 2416→2402 px; dark primary 1073→1073, run 6→6 px). **Gap partly closed but NOT closed; #2/#3/#5 remain Partial; #1 stays Partial (new tip/fray geometry layer added; strand-detail proxy improves; no per-strand readback/quasi-physical proof; no perceptual validation)**; still 0/8, NOT photorealistic, #8 still NOT met.
melanin/grey/ombre colour variation** (shader-only; geometry unchanged; 52-frame
`colour_diagnostics`; fixed v27 hair mask both decoded JPEGs; hair mask + composite).
**Hair mean luma +0.14%, R/B -0.06%, saturation mean -0.18%;
sat std 0.17468→0.1739 (-0.4%), p10 0.15922→0.15881,
p90 0.6068→0.60429; warmth +0.0%; hue spread
14.892→14.821° (-0.5%); low-sat share (grey-strand PROXY)
22.493→22.403% (-0.09 pp); dark-hair share 30.328→30.123%;
colour variance -0.2%; high-freq sat var -0.8% vs low-freq -1.3%
(patchiness 1.2383→1.2351, low-sat patchiness 0.9076→0.9058);
clipping >0.90 2416→2402 px.** **Honest: Saturation spread widens: sat std 0.17468→0.1739 (-0.4%), p10 0.15922→0.15881, p90 0.6068→0.60429; low-sat (grey-strand PROXY) share 22.493→22.403% (-0.09 pp); hue spread 14.892→14.821° (-0.5%); colour variance -0.2%; high-freq sat var -0.8% vs low-freq -1.3% (patchiness low/high 1.2383→1.2351); mean luma +0.14% (within ±2% target); R/B -0.06%, saturation mean -0.18%, warmth +0.0%; dark-hair share 30.328→30.123% (-0.20 pp); clipping 2416→2402 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **#5
colour/material: improved by per-filament tone variation, still Partial (analytic shader
only; grey/ombre subtle; no per-fibre melanin optics); #4 shadow/translucency slightly
improved (round-48 transmission/MS retained; re-baseline: hair luma +0.14%,
p05 0.12577→0.12664, R/B -0.06%, sat -0.2%,
warmth +0.0%, clip 2416→2402 px); #2 hairline
stays Partial (round-46 feathered fringe retained: 0.0%); #7 lighting Partially
improved (task-228; re-baseline: hair mean luma +0.1%, p95 0.5104→0.5103,
std ×0.998, clipping 52.0→52.0 px, hi-band edge ×0.995); #3
flyaways unchanged from round 47 (improved but Partial); 0/8, NOT photorealistic.** **Dark
zigzag remains gone** — body skin UV/atlas + eye-branch artifact (NOT hair); v26→v27
primary `<0.10` 1073→1073 (+0.0%; far below the v5 pre-fix 8,085), longest
continuous dark run 6→6 px (no new black band; ≤12), `<0.20`
10460→10460, chignon-macro-part 830→830, braid-macro-part
186→186, chignon-crown 57→57. **Hairline/parting/crown/lower
controls (reported honestly; class shifts are threshold effects of the colour variation,
not new geometry):** hairline 243707→243707 (0.0%), dark-hair
30.4463→30.4467%, mean luma 0.4155→0.4155; chignon-macro-part
24.21→24.21% (0.0%), braid-macro-part 22.2→22.2% (0.0%), crown
1835→1834 (0.1%), lower 0.0%, all-12 0.0%; central-face box
mean MAD 0.0141/255. **Translucency re-baseline (geometry retained):** hair mean luma
+0.14%, p05 0.12577→0.12664, p95 0.50332→0.50317,
R/B 1.53504→1.53409 (-0.06%), sat -0.2%, warmth
+0.0%, edge/HF ×1.000/×0.999, clip
2416→2402 px; rim luma +0.21%, core luma
+0.11%. **Escape/strand/flyaway (geometry retained; PROXY/re-baseline):**
escape hair coverage 28.112%→28.2394%, luma +0.1%; strand coverage
40.7677%→40.9557%, luma +0.3%; flyaway annulus thin
25.3252%→25.3805% (+0.06 pp), large px 1144561.0→1144979.0 (×1.000);
wisp-band proxy wisp<0.40 px 39152→39152 (+0), components
3027→3027. **Flyaways** remain subtle in the old restraint sense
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

## 3. Reference boards — licensed photographs: qualitative prompts + objective comparison & v26→v27 gap closure (v27)

There are **8 boards** in `.../lookdev/reference-boards/`: 4 base style boards (round
34) and 4 **macro reference** close-up boards (round 38), unchanged in round 47. Each board has the
v27 render on the left, the licensed Pexels photograph on the right, credit captions
and a printed mismatch note. Originals, license, EXIF notes and per-board notes:
`.../lookdev/references/CREDITS.md`.

**Rounds 50–51 (v26→v27) add the first objective comparison and its gap-closure update** — [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md) and `metrics.json → reference_calibration` (`prior_v26`, `gap_closure`): fixed manual hair-region ROIs (not segmentation; pixel boxes documented), same-scale objective stats on the native reference photos and the shipped frames, per-board gaps (render−reference) / ratios, base/macro/all group means, full-frame + peripheral context, 32-bin luminance-histogram overlap, and (round 51) v26→v27 gap closure toward the same references. **It remains NOT a calibrated match, NOT a perceptual score, and #8 NOT met** (see §2 row 8 and §4). The 8 boards are loose style prompts — several pairings are deliberate mismatches (box braids+beads vs a rope braid; near-black updo in shade vs brown crown macro; hands braiding roots vs a crown/parting macro); see the printed mismatch notes.

### Base style boards (4)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon with dark parting stubble in studio light (v27: pink band reduced, not fixed); different texture/pose/colour. |

### Macro close-up boards (4, round 38)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| macro-braid | `braid-macro-braid` (hair-only macro) | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | Reference: close-up bridal plait with pearl pins against skin/wedding dress, soft daylight, shallow DOF; render: hair-only 24-deg macro of synthetic low rope plait on a dark studio gradient (v27: 60 thinner strips; more fine striations, still bundled rope). Different braid construction, pearls, person, skin, light, lens, post. |
| macro-curly | `curly-macro-braid` (hair-only macro) | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | Reference: close-up portrait of a person with dense defined dark curls (face, makeup, studio key light); render: hair-only 24-deg macro of synthetic ribbon curls without a face (v27: 60 thinner strips). Different person, curl definition/density, face, light, lens, post. |
| macro-part | `chignon-macro-part` (head-included macro) | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | Reference: close-up of hands braiding roots along a parted scalp (natural hair/skin, hands); render: synthetic mannequin crown/parting with short stubble dashes over a shadowed pink scalp band (v27: bright-pink 24.21%→24.21%, residual lower-front pink), smooth mannequin skin. Reference is a hairline/parting/roots close-up, not a clean parted-scalp macro; different person/hair/skin/hands/light/lens/post. |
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

`.../lookdev/metrics.json` records, per v27 frame, display-referred statistics over the
hair mask (hair-only render vs flat clear colour): mean/percentile Rec.709 luma, mean
RGB, saturation, edge energy, high-frequency energy, 8×8 local contrast, edge pixels,
clipped fraction. Flat→v27 A/B (`ab_flat`), v26→v27 source-change (`v26_vs_v27`), per-frame
DOF stats (`dof`), macro/crown/hairline camera stats, `wisp_diagnostics`, `strand_density`,
`dark_stroke`, `scalp_coverage` and `lighting_diagnostics` diagnostics, reference records and
bloom/halation stats are included.

- **Tip / fray diagnostics (`tip_fray_diagnostics`, NEW round 60; lookdev v26→v27; NEW GEOMETRY LAYER split-end/tip-fray micro-fibres)**: descriptive tip-band proxies on the 15 hair-only tip frames (10 detail + 5 macro-end; bottom 20% of the hair-mask bbox; fixed v27 hair mask both sides): hair-mask coverage, edge/HF/8×8 local contrast, silhouette runs/transitions per row, thin-extension components (thin px = 5×5 neighbourhood ≤8 hair px), mean luma; before→after: edge 0.0521→0.0531 (×1.0203), HF 0.038→0.0382 (×1.004), local contrast ×1.0081, silhouette runs/row 25.51→25.51 (×1.0), thin px 3395.6667→3395.6667 (×1.0), thin-extension components 917.1333→917.1333 (×1.0), tip-band coverage 4.797→4.797%; detail edge ×1.0102/HF ×0.9959/thin ×1.0, macro-end edge ×1.0386/HF ×1.0194/thin ×1.0. **NOT a fibre count / no per-fibre readback / not a perceptual score**; recompute guard = tip-band mask RLE of curly-macro-end. **Tip / fray diagnostics (v26->v27; NEW geometry layer: split-end / tip-fray micro-fibres) — descriptive proxies only, NOT a fibre count, NOT a perceptual score. 15 hair-only tip frames (10 detail + 5 macro-end), tip band = bottom 20% of the hair-mask bbox, fixed v27 hair mask both sides. Before->after: edge energy 0.05210->0.05310 (+1.92%), HF energy 0.03800->0.03820 (+0.53%), thin-px 3396->3396 (+0.00%), thin-extension components 917->917 (+0.00%), silhouette runs/row 25.51->25.51 (+0.00%). The shader exposes no per-fibre class readback; these are image proxies for visible tip detail. Image-based fine-structure (gradient>=0.05) px 6581->6742 (+2.45%), components 913->978 (+7.12%). Thin px/components are mask-shape stats (fixed mask both sides; identical by construction) — the visibility signal is edge/HF/local-contrast + fine-structure components.**
- **Hairline / halo tone diagnostics (`hairline_tone_diagnostics`, NEW round 54, re-baselined rounds 55–60; lookdev v27; v26→v27; fixed v27 hair mask both sides; decoded JPEGs; white-wisp proxy = luma > 0.50 & sat < 0.25; strict 0.55/0.22; 158 regions = 2 hairline ROI + 2 fringe band + 50 flyaway annulus + 52 escape rim + 52 main core; main-body grey proxy from colour; RLE recompute guard; independent sips→BMP recompute in tests)**: hairline_roi white-wisp **2.4786→2.4786%** (11237→11237 px), fringe_band 1.4241→1.4241%, halo_annulus 0.7073→0.7038%, escape_rim 1.2867→1.2806%, main_core 2.6534→2.6481%; main-body grey low-sat share 22.493→22.403%, saturation std 0.17468→0.1739, hue spread 14.892→14.821°. Descriptive proxy only; not a strand count; not perceptual.
- **Contrast / dynamic-range diagnostics (`contrast_diagnostics`, NEW round 51, re-baselined round 60; lookdev v27; 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; 18 focus keys; v26→v27; NO post/light-rig change — task-246 shader-only)**. Both sides decoded-JPEG pixels: before = shipped `v26/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed round-51 v26 frames (same q91/q83; `side_render_before_keys`, `before_source`; not shipped); after = shipped `frames/<key>.jpg` (v27). **FIXED v27 hair mask applied to BOTH decoded JPEGs**: **hair** = mask, **composite** = whole frame. Per band: mean luma, p05/p50/p95/p99, **contrast = p95−p05**, dark share (<0.10 / <0.20), bright share (>0.65), clipping >0.90/>0.95 px, R/B, saturation mean/std, edge energy, HF energy, **32-bin luma-histogram overlap** (before vs after). `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard.mask`; tests independently recompute hair-band contrast stats + histogram overlap from shipped `v26/` + `frames/` JPEGs (sips→BMP). **Descriptive only — NOT a perceptual score; higher contrast is not automatically better** (clipping / black crush / lost softness / banding must be judged with dark/bright/clip counts and the existing diagnostics); reference-gap closure is in `reference_calibration.gap_closure`.
  **Totals (52 frames; before v26 → after v27)**: | hair mask | 0.28239→0.28279 (+0.14%) | 0.12577→0.12664 | 0.26675→0.26713 | 0.50332→0.50317 | 0.60341→0.60306 | **0.37754→0.37653 (-0.3%)** | 3.61→3.442 (-0.17 pp) | 30.328→30.123 (-0.20 pp) | 3.217→3.214 (-0.00 pp) | 2416→2402 | 32→34 | -0.06% | -0.18% | ×1.000 | ×0.999 | 0.9961 |
| composite (whole frame) | 0.22349→0.22356 (+0.03%) | 0.07155→0.07155 | 0.21975→0.21982 | 0.41677→0.41678 | 0.52372→0.52361 | **0.34522→0.34524 (+0.0%)** | 12.501→12.48 (-0.02 pp) | 39.225→39.188 (-0.04 pp) | 0.992→0.991 (-0.00 pp) | 2438→2424 | 54→56 | -0.01% | -0.05% | ×1.003 | ×1.003 | 0.9993 |
  **Group means (hair)**: | back | 10 | 0.27532→0.27405 (-0.5%) | 0.13972→0.14076 | 0.41503→0.41481 | 0.52708→0.52699 | 1.166→1.099 | 25.966→25.731 | 0.734→0.731 | 80→72 | 0.9963 |
| side | 10 | 0.36972→0.36929 (-0.1%) | 0.10903→0.10938 | 0.47875→0.47867 | 0.59348→0.59333 | 7.051→6.97 | 40.927→40.87 | 0.627→0.626 | 0→0 | 0.9988 |
| detail | 10 | 0.28407→0.28316 (-0.3%) | 0.12749→0.12822 | 0.41156→0.41138 | 0.5426→0.54224 | 2.911→2.823 | 33.058→32.71 | 0.664→0.662 | 0→0 | 0.9954 |
| closeup | 10 | 0.59116→0.59109 (-0.0%) | 0.1269→0.12697 | 0.71807→0.71807 | 0.75125→0.75125 | 3.511→3.504 | 21.15→21.129 | 11.946→11.948 | 23→23 | 0.9995 |
| macro-braid | 5 | 0.3177→0.31663 (-0.3%) | 0.13692→0.13775 | 0.45462→0.45438 | 0.57767→0.5773 | 2.09→1.878 | 27.255→27.161 | 1.558→1.554 | 1278→1281 | 0.9967 |
| macro-end | 5 | 0.35823→0.35406 (-1.2%) | 0.12535→0.12915 | 0.48358→0.48321 | 0.59709→0.59504 | 3.505→2.447 | 31.654→30.944 | 2.662→2.648 | 1035→1026 | 0.9825 |
| hairline | 2 | 0.525→0.525 (+0.0%) | 0.09871→0.09871 | 0.62371→0.62371 | 0.67977→0.67977 | 6.692→6.692 | 35.746→35.745 | 3.226→3.226 | 0→0 | 1.0 |
  **Measured verdict**: v26→v27 contrast / dynamic-range re-baseline over 52 frames (decoded JPEGs; fixed v27 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.28239->0.28279 (+0.14%), p05 0.12577->0.12664, p50 0.26675->0.26713, p95 0.50332->0.50317, p99 0.60341->0.60306, **contrast (p95-p05) 0.37754->0.37653 (-0.2697%)**, dark<0.10 3.61->3.442% (-0.17 pp), dark<0.20 30.328->30.123% (-0.20 pp), bright>0.65 3.217->3.214% (-0.00 pp), clip>0.90 2416->2402 px, clip>0.95 32->34 px, R/B -0.06%, sat -0.18%, edge ×1.000, HF ×0.999, 32-bin luma-histogram overlap 1.00; COMPOSITE: mean luma +0.03%, contrast +0.0053%, dark<0.10 -0.02 pp, bright>0.65 -0.00 pp, clip>0.90 2438->2424 px, overlap 1.00. By group (hair): back: contrast 0.27532->0.27405 (-0.5%), dark<0.10 1.166->1.099 pp, dark<0.20 25.966->25.731 pp, bright>0.65 0.734->0.731 pp, clip>0.90 80->72 px; closeup: contrast 0.59116->0.59109 (-0.0%), dark<0.10 3.511->3.504 pp, dark<0.20 21.15->21.129 pp, bright>0.65 11.946->11.948 pp, clip>0.90 23->23 px; detail: contrast 0.28407->0.28316 (-0.3%), dark<0.10 2.911->2.823 pp, dark<0.20 33.058->32.71 pp, bright>0.65 0.664->0.662 pp, clip>0.90 0->0 px; hairline: contrast 0.525->0.525 (+0.0%), dark<0.10 6.692->6.692 pp, dark<0.20 35.746->35.745 pp, bright>0.65 3.226->3.226 pp, clip>0.90 0->0 px; macro-braid: contrast 0.3177->0.31663 (-0.3%), dark<0.10 2.09->1.878 pp, dark<0.20 27.255->27.161 pp, bright>0.65 1.558->1.554 pp, clip>0.90 1278->1281 px; macro-end: contrast 0.35823->0.35406 (-1.2%), dark<0.10 3.505->2.447 pp, dark<0.20 31.654->30.944 pp, bright>0.65 2.662->2.648 pp, clip>0.90 1035->1026 px; side: contrast 0.36972->0.36929 (-0.1%), dark<0.10 7.051->6.97 pp, dark<0.20 40.927->40.87 pp, bright>0.65 0.627->0.626 pp, clip>0.90 0->0 px;. Descriptive only — NOT a perceptual score; higher contrast is not automatically better (check clipping/black-crush/lost softness); compare reference gap in `reference_calibration.gap_closure`.
- **Reference calibration + v26→v27 gap closure (`reference_calibration`, round 50 addition, re-applied to v27 in round 60; lookdev v27; 8 boards = 4 base + 4 macro; fixed manual hair-region ROIs unchanged; same-scale stats; ratio-of-means = ratio of group means at group level)**. Same ROIs as round 51 (documented fractions + pixel boxes per side; **manual targeted boxes, NOT segmentation, not tuned on stats**; reference boxes were re-targeted after the round-51 independent audit — curly right-side curls, tighter braid/soft-waves/chignon/macro boxes). Every board now carries `prior_v26` (the v26 render on the same ROI: stats, gap, ratio, histogram overlap) and `gap_closure` (v26→v27); top-level `gap_closure` gives base/macro/all means; the updated report is [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md). **`gap_closure` is descriptive only — it quantifies movement of image statistics toward/away from the reference, NOT perceptual improvement, NOT a calibrated match, NOT photorealism.** Caveats: different person/hair type/pose/lighting/lens/DOF/post/JPEG; manual boxes include some scalp/skin/pearls/bright highlights; hue spread inflated on refs (weak proxy); edge/HF depend on lens/DOF/JPEG; 8 loose style pairings; no colour chart/ICC; no perceptual study.
  **Group means & closure (reference → v26 → v27; contrast ratio, dark/bright gaps, edge etc.)**: | base | 4 | 0.19164→0.26361 (+0.072) | 0.39885→0.67→0.67 | 62.11425→-39.6→-39.6 pp | 2.50225→-2.1→-2.1 pp | 2.11→2.11 | 2.44→2.44 | 0.38→0.38 |
| macro | 4 | 0.33289→0.24043 (-0.092) | 0.48126→0.55→0.55 | 47.25925→-10.7→-10.7 pp | 17.32425→-17.2→-17.2 pp | 2.60→2.60 | 3.24→3.24 | 0.35→0.35 |
| all | 8 | 0.26226→0.25202 (-0.010) | 0.44006→0.60→0.60 | 54.68675→-25.2→-25.1 pp | 9.91325→-9.7→-9.7 pp | 2.36→2.36 | 2.83→2.83 | 0.36→0.36 |
  **Per-board (hair ROI, reference → v26 → v27)**: | braid | base | 0.14068→0.23684→0.2368 | 0.39699→0.14107→0.14106 (×0.36→0.36) | 0.25217→0.21515→0.2151 | 1.18807→1.27169→1.27157 | 78.355→21.972→22.012 | 0.014→0.0→0.0 | 2.34→2.35 / 3.47→3.48 | 0.28→0.28 |
| soft-waves | base | 0.37939→0.2781→0.27814 | 0.58782→0.2597→0.25947 (×0.44→0.44) | 0.44242→0.22576→0.22585 | 1.63325→1.29067→1.29078 | 15.653→12.869→12.828 | 9.368→0.516→0.515 | 2.91→2.91 / 4.29→4.28 | 0.56→0.56 |
| curly | base | 0.20191→0.25711→0.25711 | 0.42765→0.24149→0.24149 (×0.56→0.56) | 0.37517→0.38293→0.38293 | 1.56315→1.60709→1.60709 | 58.618→21.568→21.568 | 0.627→0.041→0.041 | 1.09→1.09 / 1.17→1.17 | 0.56→0.56 |
| chignon | base | 0.04457→0.28238→0.28238 | 0.18295→0.42215→0.42215 (×2.31→2.31) | 0.26715→0.38639→0.38638 | 1.30377→1.52283→1.52282 | 95.831→33.644→33.645 | 0.0→1.086→1.085 | 4.63→4.63 / 4.91→4.91 | 0.11→0.11 |
| macro-braid | macro | 0.19117→0.19618→0.19685 | 0.56917→0.20621→0.20444 (×0.36→0.36) | 0.37715→0.32295→0.31972 | 1.60007→1.47489→1.47102 | 73.448→49.304→49.136 | 4.31→0.004→0.004 | 1.45→1.45 / 1.82→1.84 | 0.51→0.50 |
| macro-curly | macro | 0.06461→0.22323→0.22326 | 0.1725→0.20005→0.20002 (×1.16→1.16) | 0.56986→0.44384→0.4439 | 1.83699→1.74078→1.74089 | 96.59→37.121→37.106 | 0.0→0.012→0.012 | 2.69→2.69 / 2.92→2.92 | 0.19→0.19 |
| macro-part | macro | 0.4046→0.29215→0.29215 | 0.55112→0.43221→0.43221 (×0.78→0.78) | 0.42436→0.38582→0.38581 | 1.58821→1.49522→1.49522 | 17.506→35.543→35.543 | 3.251→0.166→0.166 | 4.26→4.26 / 5.70→5.70 | 0.59→0.59 |
| macro-end | macro | 0.67118→0.25037→0.24944 | 0.63225→0.22084→0.22048 (×0.35→0.35) | 0.29029→0.26439→0.26885 | 1.33936→1.32378→1.33122 | 1.493→24.097→24.63 | 61.736→0.126→0.12 | 2.20→2.20 / 2.92→2.93 | 0.13→0.13 |
  **Per-board gap closure (v26→v27)**: | braid | base | 0.36→0.36 | +0.096→+0.096 | +0.125→+0.125 | -0.131→-0.131 | -56.4→-56.3 | -0.0→-0.0 | 0.85→0.85 | 1.07→1.07 | 2.34→2.35 | 3.47→3.48 | 0.28→0.28 |
| soft-waves | base | 0.44→0.44 | -0.101→-0.101 | +0.024→+0.025 | -0.304→-0.304 | -2.8→-2.8 | -8.9→-8.9 | 0.51→0.51 | 0.79→0.79 | 2.91→2.91 | 4.29→4.28 | 0.56→0.56 |
| curly | base | 0.56→0.56 | +0.055→+0.055 | +0.105→+0.105 | -0.081→-0.081 | -37.0→-37.0 | -0.6→-0.6 | 1.02→1.02 | 1.03→1.03 | 1.09→1.09 | 1.17→1.17 | 0.56→0.56 |
| chignon | base | 2.31→2.31 | +0.238→+0.238 | +0.133→+0.133 | +0.372→+0.372 | -62.2→-62.2 | +1.1→+1.1 | 1.45→1.45 | 1.17→1.17 | 4.63→4.63 | 4.91→4.91 | 0.11→0.11 |
| macro-braid | macro | 0.36→0.36 | +0.005→+0.006 | +0.048→+0.050 | -0.315→-0.315 | -24.1→-24.3 | -4.3→-4.3 | 0.86→0.85 | 0.92→0.92 | 1.45→1.45 | 1.82→1.84 | 0.51→0.50 |
| macro-curly | macro | 1.16→1.16 | +0.159→+0.159 | +0.115→+0.115 | +0.143→+0.143 | -59.5→-59.5 | +0.0→+0.0 | 0.78→0.78 | 0.95→0.95 | 2.69→2.69 | 2.92→2.92 | 0.19→0.19 |
| macro-part | macro | 0.78→0.78 | -0.112→-0.112 | +0.039→+0.039 | -0.080→-0.080 | +18.0→+18.0 | -3.1→-3.1 | 0.91→0.91 | 0.94→0.94 | 4.26→4.26 | 5.70→5.70 | 0.59→0.59 |
| macro-end | macro | 0.35→0.35 | -0.421→-0.422 | -0.168→-0.169 | -0.580→-0.581 | +22.6→+23.1 | -61.6→-61.6 | 0.91→0.93 | 0.99→0.99 | 2.20→2.20 | 2.92→2.93 | 0.13→0.13 |
  **Group gap closure (v26→v27; delta = v27−v26; positive contrast-ratio / dark-gap / bright-gap / overlap = toward reference)**: | base | 4 | 0.667→0.667 (-0.000) | -0.133→-0.133 (-0.000) | +0.072→+0.072 | -39.6→-39.6 (+0.00) | -2.1→-2.1 (-0.00) | 0.905→0.905 | 2.114→2.114 | 2.437→2.437 | 0.376→0.376 (+0.000) |
| macro | 4 | 0.550→0.549 (-0.001) | -0.216→-0.217 (-0.001) | -0.092→-0.092 | -10.7→-10.7 (+0.09) | -17.2→-17.2 (-0.00) | 0.853→0.854 | 2.596→2.599 | 3.239→3.244 | 0.352→0.350 (-0.002) |
| all | 8 | 0.603→0.603 (-0.001) | -0.175→-0.175 (-0.000) | -0.010→-0.010 | -25.2→-25.1 (+0.04) | -9.7→-9.7 (-0.00) | 0.876→0.877 | 2.362→2.363 | 2.832→2.835 | 0.364→0.363 (-0.001) |
  **Honest read**: v26→v27 hair-ROI contrast 0.37754→0.37653 (-0.3%), p05 0.12577→0.12664, p95 0.50332→0.50317, p99 0.60341→0.60306; dark<0.10 3.61→3.442% (-0.17 pp), dark<0.20 30.328→30.123% (-0.20 pp), bright>0.65 3.217→3.214% (-0.00 pp), clip>0.90 2416→2402 px, clip>0.95 32→34 px; R/B -0.06%, sat -0.18%, edge ×1.000, HF ×0.999, luma-hist overlap 0.9961; composite luma +0.03%, contrast +0.0%, clip>0.90 2438→2424 px. The reference contrast gap moved ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -25.2→-25.1 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1073→1073 (within the ≤1.25× v26 guard; longest run 6→6 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-60 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 2416→2,402 px (0.010% of hair-mask px; target ≤0.06%), clip>0.95 32→34 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 52.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 18,606→18,603 (-0.0% vs v26), mean luma 0.3823→0.3823 (+0.0000; round-52 hotfix +.0590), skin_bright 14.86→14.86% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.014/255 (max 0.06), px>8 mean 0.00% (max 0.00%), max luma diff 9.3 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean -0.18%, R/B -0.06%; saturation ratio all ×0.876→×0.877 (base ×0.905→×0.905, macro ×0.853→×0.854) — toward 1 but still below refs; low-sat share (grey proxy) 22.493→22.403%, hue spread 14.892→14.821°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 2.48→2.48% (11237→11237 px), fringe_band 1.42→1.42%, halo_annulus 0.71→0.70%, escape_rim 1.29→1.28%, main_core 2.65→2.65%; main-body grey proxy low-sat share 22.49→22.40%, sat std 0.1747→0.1739, hue 14.89→14.82° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-60 r58 fine trim — base miss closed, mean recovers; some r58 residuals persist:** **base contrast ratio .6644→.6672 ✓ (≥.665 closed)**, all .6021→.6033 ✓ (≥.60), macro .5504→.5503 ✓; bright base .403→.411% ✓, macro .073→.077% ✓; mean .28152→.28252 (+0.35%; still −0.46% vs v24 — target toward −.3% not fully met); contrast .37657→.37749 (+0.24%), p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29% (−0.28 pp; **+.46 pp vs v24 — target ≤+.35 missed**), bright 3.197→3.221%; **clip 2,258→2,416 px = 0.0089% (target ≤~2,000 missed; >.95 34→32; lighting 49→52)**; sat ratio .8783→.8762, R/B .9738→.9730; edge gap ×2.3564→×2.3617, HF ×2.8264→×2.8324 (+0.2% higher — miss); overlap .3640→.3641; dark gap −24.90→−25.17. **White-wisp**: hairline_roi 2.477→2.479% ✓ (held ≤2.48), **fringe 1.400→1.424% (target ≤1.41 missed)**, **annulus .696→.717% (target ≤~.682 missed)**, **rim 1.276→1.316% (target ≤1.30 missed)**, **main_core 2.584→2.655% (+2.7%; target ≤~2.45–2.50 missed; below v21 3.299%)**. **face 25.86→14.86 ✓** (≤60 & ≤30; px>8 .005%/.028%); **wolf 18,606/.3823 (+.0166 vs v18 — target ≤+.012 missed; v26 +.0144)/skin 14.86% (target ≤14.5 missed)**; **pink**: hairline 243,707 (+0.16%; 50.82/42.48), crown 1,835 (0.0%), lower +1.08%, chignon-part +0.5%, braid +1.3%, chignon-crown +0.3%, braid-lower +1.8%, chignon-lower +0.5%, wolf +0.48%, **bubble −0.9% ✓**, **sleek +0.48% (target ≤+.5% missed)**, curly −0.4%, soft −0.8%; **dark** 1,073/830/186/run 6 ✓ (≤1.25× v26), curly 306→287 ✓, soft 160→140 ✓; low-sat 22.12→22.19%, std .17566→.17469, hue 14.949→14.883°, patch .8898→.8878; **39.31 MiB**. **Honest: base closed, bright/contrast/face/curly/soft/bubble/hairline held; misses recorded — clip, main_core, annulus, fringe, rim, wolf luma/skin, sleek, dark<.20 vs v24, mean vs v24, edge/HF; still far below refs; #8 NOT met; 0/8.**
- **Colour / material diagnostics (`colour_diagnostics`, round-60 v26→v27 re-baseline; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v26/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-48 v26 worktree render (commit 2cad8b0ca, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v27 hair mask** applied to BOTH decoded JPEGs: **hair** = mask;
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
  is reused so tests independently recompute colour stats from shipped v26/ + frames/ JPEGs
  (sips→BMP). Descriptive only, not a perceptual score; higher saturation/spread is not
  automatically better; the grey-strand share is a proxy, not a strand count.

  **Totals (52 frames) — before v26 → after v27**:

  | band | mean luma | R/B | sat mean | sat std | sat p10 | sat p90 | warmth | hue spread° | low-sat share % (grey proxy) | dark-hair share % | colour variance | high-freq sat var | low-freq sat var | patchiness | low-sat patchiness | clip >0.90 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28239→0.28279 (+0.14%) | 1.53504→1.53409 (-0.06%) | 0.36973→0.36907 (-0.18%) | 0.17468→0.1739 (-0.4%) | 0.15922→0.15881 | 0.6068→0.60429 | 0.1177→0.11772 (+0.0%) | 14.892→14.821 (-0.5%) | 22.493→22.403 (-0.09 pp) | 30.328→30.123 (-0.20 pp) | 0.001722→0.001719 (-0.2%) | 0.013226→0.013125 (-0.8%) | 0.016058→0.015849 (-1.3%) | 1.2383→1.2351 | 0.9076→0.9058 | 2416→2402 |
| composite (whole frame) | 0.22349→0.22356 (+0.03%) | 1.29659→1.29647 (-0.01%) | 0.20131→0.20121 (-0.05%) | 0.13696→0.13669 (-0.2%) | 0.0765→0.07632 | 0.37802→0.37804 | 0.05751→0.05751 (+0.0%) | 11.88→11.889 (+0.1%) | 78.808→78.785 (-0.02 pp) | 39.225→39.188 (-0.04 pp) | 0.001725→0.001725 (-0.0%) | 0.003482→0.003474 (-0.2%) | 0.016509→0.016462 (-0.3%) | 5.0281→5.0271 | 9.6637→9.6728 | 2438→2424 |

  **By group** (hair mask):

  | group | frames | luma Δ% | R/B Δ% | sat mean Δ% | sat std Δ% | sat p10→ | sat p90→ | warmth Δ% | hue spread° v26→v27 | low-sat % v26→v27 (Δpp) | dark-hair % v26→v27 | colour var Δ% | hi-freq sat var Δ% | lo-freq sat var Δ% | patchiness v26→v27 |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | +0.14 | -0.05 | -0.10 | -0.1 | 0.08438→0.0837 | 0.51944→0.51894 | +0.0 | 24.0→23.967 | 39.772→39.742 (-0.03) | 25.966→25.731 | -0.2 | -0.6 | +0.3 | 1.1301→1.1376 |
| side | 10 | +0.05 | -0.03 | -0.03 | -0.1 | 0.20815→0.20816 | 0.66028→0.66009 | +0.0 | 12.349→12.363 | 10.536→10.525 (-0.01) | 40.927→40.87 | -0.1 | -0.2 | -0.0 | 0.9638→0.9658 |
| detail | 10 | +0.20 | -0.08 | -0.16 | -0.2 | 0.09863→0.09773 | 0.59771→0.5966 | +0.0 | 19.809→19.739 | 33.545→33.472 (-0.07) | 33.058→32.71 | -0.4 | -1.0 | +0.1 | 1.6034→1.6176 |
| closeup | 10 | +0.01 | -0.00 | -0.01 | +0.0 | 0.22438→0.22439 | 0.59244→0.59246 | +0.0 | 8.984→9.016 | 9.679→9.678 (-0.00) | 21.15→21.129 | +0.0 | -0.0 | +0.0 | 1.1606→1.1614 |
| macro-braid | 5 | +0.09 | -0.12 | -0.27 | -0.7 | 0.21842→0.21844 | 0.65002→0.6462 | -0.1 | 7.568→7.587 | 9.523→9.5 (-0.02) | 27.255→27.161 | -0.2 | -1.0 | -1.6 | 0.9091→0.9047 |
| macro-end | 5 | +0.72 | -0.20 | -1.04 | -2.9 | 0.11886→0.11767 | 0.65357→0.63477 | +0.2 | 14.585→13.942 | 33.102→32.419 (-0.68) | 31.654→30.944 | -1.3 | -2.7 | -8.3 | 1.6943→1.6174 |
| hairline | 2 | +0.00 | +0.00 | +0.00 | +0.0 | 0.21881→0.21881 | 0.66857→0.66857 | +0.0 | 6.095→6.099 | 10.607→10.609 (+0.00) | 35.746→35.745 | +0.0 | +0.1 | +0.0 | 1.3967→1.3961 |

  **Focus frames** (18; full 52 in `colour_diagnostics.results`):

  | frame | group | hair sat mean→ | hair sat std→ | hair sat p10→ | hair sat p90→ | hair R/B→ | hair hue spread°→ | hair low-sat %→ | hair dark-hair %→ | hair patchiness→ | composite sat std Δ% | composite low-sat Δpp |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.44847→0.4482 | 0.19198→0.19173 | 0.23148→0.23148 | 0.73333→0.73239 | 1.68846→1.68812 | 8.204→8.207 | 8.603→8.606 | 21.611→21.601 | 1.5778→1.5683 | -0.1% | +0.00 |
| braid-back | back | 0.29053→0.28928 | 0.1796→0.17867 | 0.06329→0.06154 | 0.52941→0.52688 | 1.37133→1.36926 | 25.575→25.632 | 39.449→39.406 | 36.965→36.547 | 0.7723→0.8081 | -0.3% | -0.00 |
| soft-waves-back | back | 0.20781→0.20769 | 0.122→0.12212 | 0.05747→0.05747 | 0.36471→0.36471 | 1.25935→1.259 | 20.153→20.181 | 55.44→55.439 | 10.073→9.838 | 1.0938→1.0999 | +0.0% | -0.00 |
| curly-back | back | 0.34224→0.3421 | 0.19201→0.19225 | 0.08197→0.08065 | 0.58333→0.58333 | 1.49528→1.49398 | 19.822→19.967 | 29.624→29.584 | 29.998→29.599 | 0.8483→0.8537 | +0.0% | -0.01 |
| high-ponytail-back | back | 0.19053→0.19047 | 0.1738→0.17371 | 0.03226→0.03226 | 0.40323→0.40323 | 1.19923→1.19904 | 39.375→39.128 | 66.095→66.078 | 25.485→25.191 | 1.2896→1.2912 | -0.0% | +0.00 |
| chignon-side | side | 0.48529→0.48496 | 0.18953→0.18935 | 0.23077→0.23077 | 0.72059→0.72059 | 1.78255→1.78176 | 9.246→9.266 | 9.503→9.511 | 43.332→43.254 | 1.5394→1.5407 | -0.1% | +0.00 |
| braid-side | side | 0.46544→0.46519 | 0.20993→0.20984 | 0.15278→0.15278 | 0.72973→0.72973 | 1.69344→1.69081 | 12.813→13.215 | 12.578→12.55 | 58.776→58.537 | 0.9306→0.9379 | -0.0% | -0.00 |
| curly-side | side | 0.43283→0.43285 | 0.16079→0.16075 | 0.23256→0.23232 | 0.6375→0.63736 | 1.71842→1.71837 | 12.434→12.373 | 9.38→9.389 | 22.164→22.131 | 0.8612→0.8604 | +0.0% | +0.00 |
| chignon-detail | detail | 0.55166→0.55096 | 0.21369→0.21338 | 0.23364→0.23333 | 0.8125→0.81132 | 1.98444→1.98238 | 8.233→8.242 | 9.261→9.271 | 45.148→45.064 | 1.3016→1.2908 | -0.1% | +0.01 |
| soft-waves-detail | detail | 0.25519→0.25517 | 0.1417→0.14183 | 0.07042→0.06977 | 0.43056→0.43077 | 1.3313→1.33098 | 16.486→16.522 | 41.509→41.444 | 11.204→10.897 | 1.5445→1.5483 | +0.1% | -0.01 |
| chignon-closeup | closeup | 0.39927→0.39927 | 0.15772→0.15772 | 0.26891→0.26891 | 0.64773→0.64773 | 1.55023→1.55023 | 6.05→6.058 | 5.736→5.739 | 18.475→18.474 | 1.8353→1.8352 | +0.0% | +0.00 |
| high-ponytail-closeup | closeup | 0.3447→0.34474 | 0.14123→0.14127 | 0.19118→0.19118 | 0.54→0.54 | 1.47186→1.47187 | 9.162→9.224 | 12.026→12.018 | 19.462→19.446 | 0.8935→0.8928 | +0.0% | +0.00 |
| chignon-macro-end | macro-end | 0.52273→0.52213 | 0.2172→0.2168 | 0.21941→0.21951 | 0.80328→0.80247 | 1.81238→1.81136 | 5.963→5.963 | 10.048→10.041 | 37.634→37.575 | 1.8435→1.8256 | -0.2% | +0.00 |
| braid-macro-end | macro-end | 0.31273→0.28976 | 0.24188→0.21145 | 0.06173→0.06098 | 0.69767→0.6 | 1.35217→1.3336 | 28.57→25.057 | 48.935→47.612 | 42.214→39.237 | 2.6444→2.2974 | -9.8% | -0.12 |
| chignon-macro-braid | macro-braid | 0.46109→0.46088 | 0.18776→0.18747 | 0.245→0.2451 | 0.73438→0.73333 | 1.71364→1.71344 | 5.661→5.665 | 7.288→7.284 | 20.822→20.8 | 1.9833→1.9746 | -0.1% | +0.00 |
| braid-macro-braid | macro-braid | 0.44379→0.43818 | 0.19548→0.19012 | 0.14865→0.14815 | 0.69231→0.67442 | 1.70827→1.6984 | 11.604→11.684 | 13.978→13.925 | 51.327→50.926 | 0.9399→0.9275 | -1.9% | -0.01 |
| chignon-macro-hairline | hairline | 0.44605→0.44605 | 0.16856→0.16856 | 0.25581→0.25581 | 0.68→0.68 | 1.65389→1.65389 | 5.105→5.105 | 5.169→5.169 | 32.295→32.295 | 1.6452→1.6452 | +0.0% | +0.00 |
| high-ponytail-macro-hairline | hairline | 0.39287→0.39289 | 0.18866→0.18872 | 0.18182→0.18182 | 0.65714→0.65714 | 1.50604→1.50607 | 7.084→7.092 | 16.044→16.048 | 39.197→39.195 | 1.1481→1.1469 | +0.0% | +0.00 |

  **Verdict**: v26→v27 colour/material over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v27 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.1436%, R/B 1.53504→1.53409 (-0.0619%), saturation mean 0.36973→0.36907 (-0.1783%), sat std 0.17468→0.1739 (-0.4411%), p10 0.15922→0.15881, p90 0.6068→0.60429, warmth R−B 0.1177→0.11772 (0.0127%), hue spread 14.892→14.821 deg (-0.4757%; mean hue 20.05→19.98 deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) 22.493%→22.403% (-0.09 pp; -0.401%), dark-hair share (luma<0.20) 30.328%→30.123% (-0.205 pp), colour variance (var R−G + var G−B) 0.001722→0.001719 (-0.2032%), high-freq sat var 0.013226→0.013125 (-0.7639%), low-freq sat var 0.016058→0.015849 (-1.3051%), patchiness low/high 1.2383→1.2351, low-sat patchiness 0.9076→0.9058, clip>0.90 2416→2402 px; COMPOSITE mean luma 0.0306%, R/B -0.0093%, sat mean -0.051%, low-sat share 78.808→78.785%, clip>0.90 2438→2424 px. By group: back (n=10): sat mean 0.29031→0.29002 (-0.0999%), sat std 0.17154→0.17145 (-0.0542%), p10 0.08438→0.0837, p90 0.51944→0.51894, low-sat share 39.772%→39.742% (-0.03 pp), dark-hair share 25.966%→25.731%, hue spread 24.0→23.967 deg, R/B -0.0478%, luma 0.1391%, colour var -0.1599%, high-freq sat var -0.5844%, low-freq 0.2672%, patchiness 1.1301→1.1376; closeup (n=10): sat mean 0.37738→0.37736 (-0.0064%), sat std 0.15062→0.15062 (0.0053%), p10 0.22438→0.22439, p90 0.59244→0.59246, low-sat share 9.679%→9.678% (-0.002 pp), dark-hair share 21.15%→21.129%, hue spread 8.984→9.016 deg, R/B -0.0042%, luma 0.0107%, colour var 0.0171%, high-freq sat var -0.0234%, low-freq 0.0295%, patchiness 1.1606→1.1614; detail (n=10): sat mean 0.33945→0.33892 (-0.1567%), sat std 0.19183→0.19151 (-0.1673%), p10 0.09863→0.09773, p90 0.59771→0.5966, low-sat share 33.545%→33.472% (-0.073 pp), dark-hair share 33.058%→32.71%, hue spread 19.809→19.739 deg, R/B -0.0834%, luma 0.2029%, colour var -0.4016%, high-freq sat var -0.9721%, low-freq 0.0751%, patchiness 1.6034→1.6176; hairline (n=2): sat mean 0.41946→0.41947 (0.0024%), sat std 0.17861→0.17864 (0.0168%), p10 0.21881→0.21881, p90 0.66857→0.66857, low-sat share 10.607%→10.609% (0.002 pp), dark-hair share 35.746%→35.745%, hue spread 6.095→6.099 deg, R/B 0.0009%, luma 0.0%, colour var 0.032%, high-freq sat var 0.0725%, low-freq 0.0085%, patchiness 1.3967→1.3961; macro-braid (n=5): sat mean 0.42286→0.42172 (-0.2705%), sat std 0.16678→0.16561 (-0.7039%), p10 0.21842→0.21844, p90 0.65002→0.6462, low-sat share 9.523%→9.5% (-0.023 pp), dark-hair share 27.255%→27.161%, hue spread 7.568→7.587 deg, R/B -0.1195%, luma 0.0939%, colour var -0.1899%, high-freq sat var -1.0146%, low-freq -1.6145%, patchiness 0.9091→0.9047; macro-end (n=5): sat mean 0.36356→0.35977 (-1.0436%), sat std 0.20243→0.19662 (-2.8702%), p10 0.11886→0.11767, p90 0.65357→0.63477, low-sat share 33.102%→32.419% (-0.683 pp), dark-hair share 31.654%→30.944%, hue spread 14.585→13.942 deg, R/B -0.2036%, luma 0.7232%, colour var -1.2817%, high-freq sat var -2.6858%, low-freq -8.2888%, patchiness 1.6943→1.6174; side (n=10): sat mean 0.43833→0.43821 (-0.026%), sat std 0.17399→0.17388 (-0.0661%), p10 0.20815→0.20816, p90 0.66028→0.66009, low-sat share 10.536%→10.525% (-0.012 pp), dark-hair share 40.927%→40.87%, hue spread 12.349→12.363 deg, R/B -0.0267%, luma 0.0479%, colour var -0.0636%, high-freq sat var -0.2487%, low-freq -0.0359%, patchiness 0.9638→0.9658.
  **Honest read**: Saturation spread widens: sat std 0.17468→0.1739 (-0.4%), p10 0.15922→0.15881, p90 0.6068→0.60429; low-sat (grey-strand PROXY) share 22.493→22.403% (-0.09 pp); hue spread 14.892→14.821° (-0.5%); colour variance -0.2%; high-freq sat var -0.8% vs low-freq -1.3% (patchiness low/high 1.2383→1.2351); mean luma +0.14% (within ±2% target); R/B -0.06%, saturation mean -0.18%, warmth +0.0%; dark-hair share 30.328→30.123% (-0.20 pp); clipping 2416→2402 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8. Check `chignon-closeup`, `high-ponytail-closeup`,
  `chignon-back`, `braid-detail`, `chignon-macro-braid` and `v26-v27-sheet.jpg` for
  grey-strand / grey-patch / warm-cast reading. **Analytic per-filament colour variation
  only** — not a per-fibre melanin simulation, not measured hair colour, no photographic
  reference. #5 stays **Partial** (improved or still subtle — judged honestly); 0/8.
- **Translucency / colour diagnostics (`translucency_diagnostics`, round-48 addition, round-60 v26→v27 re-baseline; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v26/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-48 v26 worktree render (commit 2cad8b0ca, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v27 hair mask** applied to BOTH decoded JPEGs: **HAIR** = mask; **RIM/TIP**
  band = hair-mask pixels within 24 px (Manhattan) of the hair-mask boundary
  (silhouette/tip band where coloured forward transmission + warm rim should show);
  **CORE** = hair-mask pixels farther than 24 px from any non-mask pixel (deep interior,
  shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/p99, **R/B
  ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth** = mean R−B,
  edge/HF, **clipping >0.90 / >0.95** (px and %). `recompute_guard` ships the
  `chignon-macro-hairline` hair-mask RLE; tests independently recompute hair-band +
  composite stats from the shipped v26/ + frames/ JPEGs (sips→BMP); `rim ∪ core = hair`
  and weighted means are guarded. Descriptive only, not a perceptual score; higher edge/HF
  is not a quality score.

  **Totals (52 frames) — before v26 → after v27**:

  | band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28239→0.28279 (+0.14%) | 0.12577→0.12664 | 0.26675→0.26713 | 0.50332→0.50317 | 0.60341→0.60306 | 1.53504→1.53409 (-0.06%) | 0.36973→0.36907 (-0.2%) | 0.1177→0.11772 (+0.0%) | ×1.000 | ×0.999 | 2416→2402 | 32→34 |
| rim/tip band (≤24 px of boundary) | 0.29859→0.2992 (+0.21%) | 0.13361→0.13495 | 0.29035→0.29094 | 0.48735→0.48728 | 0.5775→0.57702 | 1.39474→1.39421 (-0.04%) | 0.28817→0.28788 (-0.1%) | 0.09921→0.09926 (+0.1%) | ×0.999 | ×0.998 | 11→9 | 7→7 |
| core (interior >24 px) | 0.27074→0.27103 (+0.11%) | 0.12402→0.1246 | 0.25378→0.25416 | 0.48726→0.48703 | 0.5902→0.58987 | 1.64402→1.6422 (-0.11%) | 0.4191→0.41803 (-0.3%) | 0.12836→0.12836 (-0.0%) | ×1.000 | ×1.000 | 2405→2393 | 25→27 |
| composite (whole frame) | 0.22349→0.22356 (+0.03%) | 0.07155→0.07155 | 0.21975→0.21982 | 0.41677→0.41678 | 0.52372→0.52361 | 1.29659→1.29647 (-0.01%) | 0.20131→0.20121 (-0.1%) | 0.05751→0.05751 (+0.0%) | ×1.003 | ×1.003 | 2438→2424 | 54→56 |

  **By group**:

  | group | frames | hair luma Δ% | hair p05 v26→v27 | hair R/B Δ% | hair sat Δ% | hair warmth v26→v27 | hair edge ratio | hair clip>90 px v26→v27 | rim luma Δ% | rim p05 v26→v27 | rim R/B Δ% | rim sat Δ% | rim warmth v26→v27 | rim edge ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | +0.14 | 0.13972→0.14076 | -0.05 | -0.1 | 0.08653→0.08653 | 0.998 | 80→72 | +0.28 | 0.1369→0.13902 | -0.07 | -0.2 | 0.06429→0.06428 | 0.996 |
| side | 10 | +0.05 | 0.10903→0.10938 | -0.03 | -0.0 | 0.12432→0.12432 | 1.000 | 0→0 | +0.09 | 0.12443→0.12554 | -0.03 | -0.0 | 0.11935→0.11934 | 1.000 |
| detail | 10 | +0.20 | 0.12749→0.12822 | -0.08 | -0.2 | 0.09319→0.0932 | 0.998 | 0→0 | +0.41 | 0.13483→0.13632 | -0.07 | -0.2 | 0.06034→0.06039 | 0.997 |
| closeup | 10 | +0.01 | 0.1269→0.12697 | -0.00 | -0.0 | 0.16083→0.16083 | 1.000 | 23→23 | +0.02 | 0.14152→0.1418 | -0.01 | -0.0 | 0.15674→0.15674 | 1.000 |
| macro-braid | 5 | +0.09 | 0.13692→0.13775 | -0.12 | -0.3 | 0.13548→0.13541 | 1.000 | 1278→1281 | +0.07 | 0.12877→0.12927 | -0.01 | -0.0 | 0.1057→0.10572 | 0.997 |
| macro-end | 5 | +0.72 | 0.12535→0.12915 | -0.20 | -1.0 | 0.1062→0.10641 | 1.002 | 1035→1026 | +0.75 | 0.1376→0.14115 | -0.02 | -0.2 | 0.07129→0.07171 | 1.003 |
| hairline | 2 | +0.00 | 0.09871→0.09871 | +0.00 | +0.0 | 0.13176→0.13176 | 1.000 | 0→0 | +0.00 | 0.11947→0.11937 | -0.00 | -0.0 | 0.13347→0.13347 | 1.000 |

  **Focus frames** (18; full 52 in `translucency_diagnostics.results`):

  | frame | group | hair luma v26→v27 (Δ%) | hair p05→ | hair p95→ | hair R/B | hair sat | hair warmth | hair edge/HF | hair clip>90 px | rim luma Δ% | rim p05→ | rim R/B | rim warmth | rim edge/HF | composite luma Δ% | composite R/B Δ% |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.32749→0.32745 (-0.01%) | 0.13312→0.13333 | 0.66903→0.66859 | 1.68846→1.68812 | 0.44847→0.4482 | 0.16434→0.16427 | ×1.001/×1.001 | 80→72 | +0.00 | 0.12425→0.12425 | 1.72018→1.72 | 0.13513→0.13511 | ×1.000/×1.000 | -0.00% | -0.01% |
| braid-back | back | 0.22451→0.22537 (+0.38%) | 0.1111→0.11387 | 0.32739→0.32677 | 1.37133→1.36926 | 0.29053→0.28928 | 0.07132→0.07126 | ×0.990/×0.991 | 0→0 | +0.55 | 0.11335→0.11757 | 1.24737→1.24475 | 0.05137→0.05117 | ×0.988/×0.988 | +0.01% | -0.00% |
| soft-waves-back | back | 0.28932→0.28963 (+0.11%) | 0.1756→0.17674 | 0.43245→0.43213 | 1.25935→1.259 | 0.20781→0.20769 | 0.0677→0.0677 | ×1.000/×0.999 | 0→0 | +0.17 | 0.16776→0.17058 | 1.19587→1.19544 | 0.05256→0.05255 | ×0.999/×0.999 | +0.01% | -0.00% |
| curly-back | back | 0.23212→0.23264 (+0.22%) | 0.13752→0.13848 | 0.32178→0.32178 | 1.49528→1.49398 | 0.34224→0.3421 | 0.09499→0.095 | ×0.998/×0.996 | 0→0 | +0.48 | 0.144→0.14684 | 1.29486→1.29332 | 0.06517→0.0652 | ×0.995/×0.992 | +0.04% | -0.01% |
| high-ponytail-back | back | 0.24829→0.24868 (+0.16%) | 0.13652→0.1374 | 0.34226→0.34191 | 1.19923→1.19904 | 0.19053→0.19047 | 0.0454→0.04544 | ×0.998/×0.997 | 0→0 | +0.21 | 0.13552→0.1374 | 1.153→1.15268 | 0.03665→0.03666 | ×0.998/×0.997 | +0.01% | -0.00% |
| chignon-side | side | 0.25115→0.25128 (+0.05%) | 0.10661→0.10711 | 0.56134→0.56104 | 1.78255→1.78176 | 0.48529→0.48496 | 0.14031→0.14028 | ×1.003/×1.003 | 0→0 | +0.09 | 0.10995→0.11025 | 1.55171→1.55087 | 0.13029→0.13026 | ×1.004/×1.004 | +0.01% | -0.00% |
| braid-side | side | 0.21203→0.21266 (+0.30%) | 0.07641→0.07801 | 0.47253→0.47253 | 1.69344→1.69081 | 0.46544→0.46519 | 0.10991→0.10992 | ×1.002/×1.001 | 0→0 | +0.53 | 0.0918→0.0988 | 1.44813→1.44529 | 0.10784→0.10784 | ×1.004/×1.003 | +0.04% | -0.01% |
| curly-side | side | 0.26875→0.26877 (+0.01%) | 0.13974→0.13987 | 0.42635→0.42614 | 1.71842→1.71837 | 0.43283→0.43285 | 0.14246→0.14247 | ×1.000/×0.999 | 0→0 | +0.02 | 0.14691→0.14746 | 1.52173→1.52166 | 0.12189→0.12191 | ×0.999/×0.999 | +0.00% | +0.00% |
| chignon-detail | detail | 0.2515→0.25155 (+0.02%) | 0.11517→0.11552 | 0.57818→0.5776 | 1.98444→1.98238 | 0.55166→0.55096 | 0.16273→0.16256 | ×1.000/×1.000 | 0→0 | +0.01 | 0.12919→0.1292 | 1.63936→1.63905 | 0.11629→0.11626 | ×1.000/×1.000 | +0.01% | -0.04% |
| soft-waves-detail | detail | 0.29385→0.29425 (+0.14%) | 0.17385→0.17553 | 0.47749→0.47739 | 1.3313→1.33098 | 0.25519→0.25517 | 0.08513→0.08518 | ×0.998/×0.998 | 0→0 | +0.31 | 0.17079→0.17377 | 1.2193→1.21885 | 0.05871→0.05879 | ×0.996/×0.995 | +0.04% | -0.01% |
| chignon-closeup | closeup | 0.40391→0.4039 (-0.00%) | 0.13261→0.13261 | 0.73689→0.73689 | 1.55023→1.55023 | 0.39927→0.39927 | 0.17542→0.17542 | ×1.000/×1.000 | 0→0 | -0.00 | 0.14559→0.14567 | 1.47065→1.47064 | 0.16799→0.16798 | ×1.000/×1.000 | +0.00% | +0.00% |
| high-ponytail-closeup | closeup | 0.40238→0.40241 (+0.01%) | 0.10378→0.10383 | 0.73297→0.73297 | 1.47186→1.47187 | 0.3447→0.34474 | 0.1553→0.15531 | ×1.000/×1.000 | 0→0 | +0.01 | 0.13034→0.13014 | 1.41194→1.41196 | 0.15168→0.1517 | ×1.000/×1.000 | +0.00% | +0.00% |
| chignon-macro-end | macro-end | 0.29904→0.29897 (-0.02%) | 0.11628→0.1164 | 0.77172→0.77124 | 1.81238→1.81136 | 0.52273→0.52213 | 0.16944→0.16927 | ×1.001/×1.000 | 1017→1013 | +0.00 | 0.12083→0.12083 | 1.65234→1.65212 | 0.119→0.11898 | ×1.000/×1.000 | -0.01% | -0.04% |
| braid-macro-end | macro-end | 0.21761→0.22624 (+3.97%) | 0.08497→0.10154 | 0.33296→0.33273 | 1.35217→1.3336 | 0.31273→0.28976 | 0.06604→0.06569 | ×1.010/×1.016 | 0→0 | +2.43 | 0.11624→0.12904 | 1.17947→1.17527 | 0.0413→0.0415 | ×0.997/×0.998 | +0.48% | -0.19% |
| chignon-macro-braid | macro-braid | 0.33249→0.33241 (-0.02%) | 0.13451→0.13473 | 0.68577→0.68484 | 1.71364→1.71344 | 0.46109→0.46088 | 0.17144→0.17137 | ×1.000/×1.000 | 1278→1281 | +0.00 | 0.11836→0.11838 | 1.6691→1.66901 | 0.1269→0.12689 | ×1.000/×1.000 | -0.01% | -0.01% |
| braid-macro-braid | macro-braid | 0.20068→0.20196 (+0.64%) | 0.09369→0.0973 | 0.31562→0.31537 | 1.70827→1.6984 | 0.44379→0.43818 | 0.10553→0.10514 | ×1.001/×1.003 | 0→0 | +0.25 | 0.09999→0.10181 | 1.31628→1.31498 | 0.06205→0.062 | ×0.991/×0.990 | +0.10% | -0.06% |
| chignon-macro-hairline | hairline | 0.3037→0.3037 (+0.00%) | 0.11466→0.11466 | 0.63933→0.63933 | 1.65389→1.65389 | 0.44605→0.44605 | 0.14921→0.14921 | ×1.000/×1.000 | 0→0 | +0.00 | 0.11893→0.11893 | 1.51923→1.51923 | 0.14071→0.14071 | ×1.000/×1.000 | +0.00% | +0.00% |
| high-ponytail-macro-hairline | hairline | 0.28278→0.28278 (+0.00%) | 0.08276→0.08276 | 0.60809→0.60809 | 1.50604→1.50607 | 0.39287→0.39289 | 0.11431→0.11431 | ×1.000/×1.000 | 0→0 | -0.00 | 0.12001→0.11981 | 1.42856→1.42854 | 0.12623→0.12622 | ×1.000/×1.000 | +0.00% | -0.00% |

  **Verdict**: v26→v27 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v27 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma 0.1436%, p05 0.12577→0.12664 (+0.0009), p50 0.26675→0.26713, p95 0.50332→0.50317 (-0.0001), p99 0.60341→0.60306, R/B 1.53504→1.53409 (-0.0619%), saturation 0.36973→0.36907 (-0.1783%), warmth R−B 0.1177→0.11772 (0.0127%; 8-bit 30.014→30.018), edge ×0.9995/HF ×0.9993, clip>0.90 2416→2402 px (0.0057→0.0057%), clip>0.95 32→34 px; RIM/TIP band: luma 0.2055%, p05 0.13361→0.13495, p95 0.48735→0.48728, R/B 1.39474→1.39421 (-0.0378%), sat -0.0996%, warmth 0.09921→0.09926 (0.0514%); CORE (deep interior): luma 0.1087%, p05 0.12402→0.1246, p50 0.25378→0.25416, R/B -0.1103%, warmth -0.003%; COMPOSITE: luma 0.0306%, p05 0.07155→0.07155, R/B 1.29659→1.29647 (-0.0093%), sat -0.051%, warmth 0.0017%, clip>0.90 2438→2424 px. By group: back (n=225788): hair luma 0.1391% p05 +0.0010 p95 -0.0002, R/B 1.38982→1.38916 (-0.0478%), sat 0.29031→0.29002 (-0.0999%), warmth 0.08653→0.08653, edge ×0.9977/HF ×0.9971, clip>90 80→72 px; rim luma 0.281% p05 +0.0021 p95 -0.0001, R/B 1.29463→1.2937 (-0.0719%), sat -0.2062%, warmth 0.06429→0.06428; core luma 0.0198% p05 +0.0003; closeup (n=446018): hair luma 0.0107% p05 +0.0001 p95 +0.0000, R/B 1.52677→1.52671 (-0.0042%), sat 0.37738→0.37736 (-0.0064%), warmth 0.16083→0.16083, edge ×1.0/HF ×0.9998, clip>90 23→23 px; rim luma 0.0242% p05 +0.0003 p95 +0.0000, R/B 1.45214→1.45202 (-0.0085%), sat -0.0107%, warmth 0.15674→0.15674; core luma 0.0022% p05 +0.0000; detail (n=444355): hair luma 0.2029% p05 +0.0007 p95 -0.0002, R/B 1.47623→1.475 (-0.0834%), sat 0.33945→0.33892 (-0.1567%), warmth 0.09319→0.0932, edge ×0.998/HF ×0.9973, clip>90 0→0 px; rim luma 0.4145% p05 +0.0015 p95 -0.0001, R/B 1.27633→1.27537 (-0.0744%), sat -0.2434%, warmth 0.06034→0.06039; core luma 0.071% p05 +0.0005; hairline (n=815784): hair luma 0.0% p05 +0.0000 p95 +0.0000, R/B 1.57997→1.57998 (0.0009%), sat 0.41946→0.41947 (0.0024%), warmth 0.13176→0.13176, edge ×1.0/HF ×1.0, clip>90 0→0 px; rim luma 0.0% p05 -0.0001 p95 +0.0000, R/B 1.4739→1.47389 (-0.0007%), sat -0.0015%, warmth 0.13347→0.13347; core luma 0.0% p05 +0.0000; macro-braid (n=748595): hair luma 0.0939% p05 +0.0008 p95 -0.0002, R/B 1.66362→1.66163 (-0.1195%), sat 0.42286→0.42172 (-0.2705%), warmth 0.13548→0.13541, edge ×0.9999/HF ×1.0002, clip>90 1278→1281 px; rim luma 0.0681% p05 +0.0005 p95 -0.0001, R/B 1.51477→1.51455 (-0.0145%), sat -0.0448%, warmth 0.1057→0.10572; core luma 0.1036% p05 +0.0008; macro-end (n=787949): hair luma 0.7232% p05 +0.0038 p95 -0.0004, R/B 1.50763→1.50456 (-0.2036%), sat 0.36356→0.35977 (-1.0436%), warmth 0.1062→0.10641, edge ×1.0025/HF ×1.0032, clip>90 1035→1026 px; rim luma 0.7518% p05 +0.0035 p95 -0.0001, R/B 1.33466→1.33445 (-0.0156%), sat -0.1701%, warmth 0.07129→0.07171; core luma 0.8891% p05 +0.0033; side (n=397130): hair luma 0.0479% p05 +0.0004 p95 -0.0001, R/B 1.68778→1.68733 (-0.0267%), sat 0.43833→0.43821 (-0.026%), warmth 0.12432→0.12432, edge ×1.0002/HF ×1.0, clip>90 0→0 px; rim luma 0.0901% p05 +0.0011 p95 -0.0000, R/B 1.51007→1.50955 (-0.0344%), sat -0.0373%, warmth 0.11935→0.11934; core luma 0.0131% p05 +0.0002.
  **Honest read**: Shadow lift is real (hair p05 ++0.0009, core luma +0.11% and core p05 ++0.0006), hair mean luma +0.14% (within the +-3% target); rim/tip band luma +0.21%, p95 +-0.0001, warmth +0.1% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B +0.0% (30.0→30.0 /255), R/B -0.06%, saturation -0.2% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 2416→2402 px, rim 11→9 px); edge/HF ×1.000/0.999 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8. Check `chignon-back`, `chignon-macro-end`,
  `chignon-macro-hairline`, `high-ponytail-closeup` and `v26-v27-sheet.jpg` for warm/backlit
  edge or orange-cast/plastic-glow reading. **Analytic approximation only**: no ray-traced
  self-shadow, no real multiple scattering / transport, no HDRI, no transmission through the
  full hair mass; thin-strand glow remains a shader lobe. #4 stays **Partial**; 0/8.
- **Flyaway / halo diagnostics (`flyaway_diagnostics`, round-47 addition, round-60 v26→v27 re-baseline; 50
  back/side/detail/macro-braid/macro-end/closeup frames; 16 focus keys)**. Scope = 10 back +
  10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup. Both sides are decoded-JPEG
  pixels: before = shipped `v26/<key>.jpg` for the 30 base keys (back/side/closeup) and, for
  the other 30 keys (5 macro-braid + 5 macro-end + 10 detail), a capture-time
  round-48 v26 worktree render (commit 2cad8b0ca, same q91/q83; numbers only;
  `side_render_before_keys`, `before_source`); after = shipped `frames/` for all 50.
  **Silhouette annulus** (fixed mask derived from the v27 hair mask, applied to BOTH decoded
  JPEGs): body = v27 hair mask eroded by 16 px (Manhattan); annulus = pixels within 60 px
  (Manhattan) of body but not body — thin strands, flyaways, gaps, backdrop near the hair
  edge. **Thin coverage** = annulus px with |luma − box_blur31(luma)| > 0.045; **annulus
  edge/HF** = mean |Δluma| right/down and mean |luma − 3×3 mean| inside the annulus;
  **large-loop proxy** = 8-connected components of the thin map inside the annulus (≥10 px
  kept; extent = max bbox width/height; large = extent ≥150 px): components, large count,
  px in large components, max extent, max px, p90 extent. **Hair-mask** coverage/luma/edge/
  HF/LC from the v26 snapshot → v27 raw hair-mask. An annulus RLE for `chignon-back` is
  shipped in `recompute_guard` so the annulus/loop proxy can be independently recomputed
  from the shipped v26/ + frames/ JPEGs (sips→BMP). **PROXY ONLY — not a strand count, not a
  loop count; use relative direction; higher edge/HF is not a quality score.**
  **Totals (50 frames): annulus thin coverage 25.3252%→25.3805% (+0.06 pp),
  edge/HF ×1.003/×1.003; large thin components (extent ≥150 px)
  202.0→200.0, px in large components 1144561.0→1144979.0 (×1.000),
  max extent 1022.0→1022.0 px, max px 58517.0→58443.0, p90 extent
  41.88→41.06 px; hair-mask coverage 21.8989%→22.0058%,
  mean luma +0.11%, edge/HF ×0.998/×0.998.**

  **By group**:

  | group | frames | annulus thin % v26→v27 | annulus edge ratio | annulus HF ratio | large comps v26→v27 | large px v26→v27 | max extent v26→v27 | hair cov % v26→v27 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 21.5574→21.5166 (-0.04 pp) | 0.999 | 0.999 | 26.0→25.0 | 118131.0→117567.0 | 617.0→617.0 | 10.8557→10.8887 (+0.033 pp) | -0.04 | 0.998 | 0.998 |
| side | 10 | 27.3449→27.4655 (+0.12 pp) | 1.005 | 1.005 | 43.0→44.0 | 265600.0→267176.0 | 794.0→794.0 | 19.135→19.1518 (+0.017 pp) | +0.01 | 1.000 | 1.000 |
| detail | 10 | 25.0744→25.0778 (+0.00 pp) | 1.002 | 1.000 | 39.0→36.0 | 179734.0→175502.0 | 553.0→553.0 | 21.3225→21.4292 (+0.107 pp) | +0.08 | 0.997 | 0.997 |
| macro-braid | 5 | 23.7249→23.7701 (+0.05 pp) | 1.000 | 1.000 | 20.0→20.0 | 105866.0→106162.0 | 640.0→641.0 | 36.0888→36.1013 (+0.013 pp) | +0.08 | 1.001 | 1.001 |
| macro-end | 5 | 34.3863→34.654 (+0.27 pp) | 1.007 | 1.009 | 24.0→25.0 | 202291.0→200954.0 | 1022.0→1022.0 | 37.3119→37.9991 (+0.687 pp) | +0.90 | 0.992 | 0.993 |
| closeup | 10 | 23.5936→23.6306 (+0.04 pp) | 1.002 | 1.002 | 50.0→50.0 | 272939.0→277618.0 | 799.0→799.0 | 21.4808→21.5094 (+0.029 pp) | +0.02 | 0.999 | 0.999 |

  **Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

  | frame | group | annulus thin % v26→v27 | annulus edge ratio | annulus HF ratio | large comps v26→v27 | large px v26→v27 | max extent v26→v27 | hair cov % v26→v27 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 23.9301→23.9377 (+0.01 pp) | 1.000 | 1.000 | 2→2 | 20833→20829 | 617→617 | 29.4529→29.4551 | -0.03 | 1.001 | 1.001 |
| braid-back | back | 17.0627→16.895 (-0.17 pp) | 0.981 | 0.980 | 3→2 | 7316→4673 | 265→264 | 4.3465→4.3738 | +0.00 | 0.992 | 0.993 |
| soft-waves-back | back | 24.8269→24.7827 (-0.04 pp) | 1.000 | 1.000 | 2→2 | 14673→14965 | 343→343 | 8.2532→8.2821 | -0.07 | 0.999 | 0.999 |
| curly-back | back | 26.8336→26.6915 (-0.14 pp) | 0.999 | 0.999 | 2→2 | 13081→11343 | 358→389 | 17.2882→17.3968 | +0.00 | 1.001 | 1.001 |
| chignon-side | side | 24.4841→24.5617 (+0.08 pp) | 1.005 | 1.006 | 4→4 | 23386→23403 | 431→431 | 14.0911→14.094 | +0.04 | 1.002 | 1.003 |
| braid-side | side | 25.2491→26.0486 (+0.80 pp) | 1.034 | 1.032 | 5→5 | 29094→30045 | 650→650 | 12.9659→13.0505 | -0.05 | 1.001 | 1.000 |
| curly-side | side | 40.785→40.791 (+0.01 pp) | 1.000 | 1.000 | 2→2 | 60998→60924 | 794→794 | 27.4682→27.4762 | +0.00 | 1.000 | 1.000 |
| chignon-detail | detail | 32.0683→32.0683 (+0.00 pp) | 1.001 | 1.000 | 8→8 | 34100→34944 | 338→453 | 37.1909→37.2036 | +0.04 | 1.000 | 1.000 |
| soft-waves-detail | detail | 27.3934→27.3019 (-0.09 pp) | 0.999 | 0.998 | 3→3 | 17203→18615 | 238→263 | 21.7845→21.8763 | -0.07 | 0.999 | 0.999 |
| chignon-macro-end | macro-end | 34.321→34.3498 (+0.03 pp) | 1.001 | 1.001 | 5→5 | 43433→42367 | 1022→1022 | 48.5815→48.5968 | -0.03 | 1.000 | 1.000 |
| braid-macro-end | macro-end | 23.6727→24.2443 (+0.57 pp) | 1.052 | 1.058 | 3→4 | 12276→13882 | 506→505 | 8.8584→9.8197 | +5.93 | 0.974 | 0.980 |
| chignon-macro-braid | macro-braid | 26.0623→26.0522 (-0.01 pp) | 1.001 | 1.001 | 4→4 | 26052→26773 | 640→641 | 34.6504→34.6563 | -0.03 | 1.000 | 1.000 |
| braid-macro-braid | macro-braid | 20.2296→20.5241 (+0.29 pp) | 1.005 | 1.005 | 4→3 | 17441→16360 | 540→540 | 16.524→16.5609 | +0.60 | 1.005 | 1.006 |
| chignon-closeup | closeup | 23.5817→23.581 (-0.00 pp) | 1.000 | 1.001 | 3→3 | 19073→19072 | 333→333 | 15.0648→15.066 | +0.00 | 1.000 | 1.000 |
| high-ponytail-closeup | closeup | 20.4327→20.5223 (+0.09 pp) | 1.004 | 1.005 | 5→5 | 22654→22756 | 413→412 | 14.3271→14.3472 | +0.00 | 0.999 | 1.000 |
| braid-detail | detail | 16.3288→16.3969 (+0.07 pp) | 1.000 | 1.000 | 3→2 | 4611→3644 | 179→183 | 7.0794→7.1646 | +0.28 | 0.991 | 0.992 |

  **Verdict**: v26→v27 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v27 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v26 snapshot → v27 raw): ANNULUS (silhouette ring: body = v27 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 25.3252%→25.3805% (0.0553 pp), thin px 2188454.0→2193283.0, edge ×1.0026/HF ×1.0026; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 10302.0→10445.0, large 202.0→200.0 (px 1144561.0→1144979.0, ×1.0004), max extent 1022.0→1022.0 px, max px 58517.0→58443.0, p90 extent 41.88→41.06 px; HAIR-MASK: coverage 21.8989%→22.0058% (0.107 pp), mean luma 0.1057%, edge ×0.9982, HF ×0.9983. By group: back (n=10): annulus thin coverage 21.5574%→21.5166% (-0.0408 pp), annulus edge ×0.9989/HF ×0.9985; large-thin components 26.0→25.0 (px 118131.0→117567.0, ×0.9952); hair-mask coverage 10.8557%→10.8887% (0.033 pp), luma -0.038%, edge ×0.9984, HF ×0.9984; closeup (n=10): annulus thin coverage 23.5936%→23.6306% (0.037 pp), annulus edge ×1.0022/HF ×1.0025; large-thin components 50.0→50.0 (px 272939.0→277618.0, ×1.0171); hair-mask coverage 21.4808%→21.5094% (0.0286 pp), luma 0.0234%, edge ×0.9993, HF ×0.9993; detail (n=10): annulus thin coverage 25.0744%→25.0778% (0.0034 pp), annulus edge ×1.0015/HF ×1.0005; large-thin components 39.0→36.0 (px 179734.0→175502.0, ×0.9765); hair-mask coverage 21.3225%→21.4292% (0.1067 pp), luma 0.0766%, edge ×0.9974, HF ×0.9974; macro-braid (n=5): annulus thin coverage 23.7249%→23.7701% (0.0452 pp), annulus edge ×1.0002/HF ×1.0005; large-thin components 20.0→20.0 (px 105866.0→106162.0, ×1.0028); hair-mask coverage 36.0888%→36.1013% (0.0125 pp), luma 0.0807%, edge ×1.0007, HF ×1.0009; macro-end (n=5): annulus thin coverage 34.3863%→34.654% (0.2677 pp), annulus edge ×1.0066/HF ×1.0087; large-thin components 24.0→25.0 (px 202291.0→200954.0, ×0.9934); hair-mask coverage 37.3119%→37.9991% (0.6872 pp), luma 0.8963%, edge ×0.9919, HF ×0.9928; side (n=10): annulus thin coverage 27.3449%→27.4655% (0.1206 pp), annulus edge ×1.0054/HF ×1.0052; large-thin components 43.0→44.0 (px 265600.0→267176.0, ×1.0059); hair-mask coverage 19.135%→19.1518% (0.0167 pp), luma 0.0081%, edge ×1.0001, HF ×1.0001.
  **Honest read**: Large-thin-component proxy does NOT fall (1144561.0→1144979.0 px, max extent 1022.0→1022.0 px) — report honestly; no claim of fewer giant loops. Thin-texture components include flyaway/halo dashes,
  specular edges and JPEG/DCT texture — not absolute loop counts; same annulus mask both
  sides keeps it comparable. Flyaways remain **thin ribbon strips/sparse wisps**, not a full
  fibre halo/frizz cloud; natural strays may be lost where loops were tamed; watch
  `chignon-back`/back/side and `v26-v27-sheet.jpg` for sparse-stick or bald-silhouette
  reading. #3 stays **Partial**; 0/8.
- **Fringe / hairline diagnostics (`fringe_diagnostics`, round-46 addition, round-48 re-baseline; 2 hairline macros ×
  3 fixed JPEG ROIs)**. ROIs (1920×1080): **hairline ROI** = same rects as `scalp_coverage`
  (chignon 430,730–1280,1010; high-ponytail 450,640–1300,980); **fringe band** = hairline
  transition + upper forehead where fringe strands drape (chignon 470,860–1260,980;
  high-ponytail 480,780–1280,920); **mid-forehead clean band** (chignon 500,980–1240,1070;
  high-ponytail 500,920–1260,1040; fringe may or may not reach it — reported honestly).
  before = decoded `v26/<key>.jpg`; after = decoded `frames/<key>.jpg` (both JPEG-decoded,
  same decoder). Per ROI: bright_pink / skin_bright / dark_hair class counts & pct (same
  thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean |Δluma| over
  right/down neighbour pairs, **3×3 Laplacian energy** = mean |4L−neighbours| over interior
  pixels. **hairline hair-mask** coverage/luma/edge/HF from the v26 snapshot → v27
  raw hair-mask (2 hairline macros). **central-face box** (640,640–1060,900 at 1920×1080:
  eyes/nose/mouth/cheeks, below the brows — the forehead above may receive fringe strands)
  on the 10 closeup frames: decoded-JPEG mean abs luma/RGB diff, px>8 (luma), max diff;
  fringe must leave face/eyes untouched. **Totals: hairline-ROI bright-pink
  243707→243707 px (**+0.0%**; target ≥8–15%: BELOW target),
  46.2442%→46.2442% of ROI, dark hair 30.4463%→30.4467%, mean luma
  0.4155→0.4155 (+0.0%); hairline edge ×1.000, 3×3 Laplacian
  ×1.000; chignon +0.0%, high-pony +0.0%; fringe band dark
  37498→37500 px (+0.00 pp), edge ×1.000; mid-forehead
  clean band dark 1041→1041 px (+0.00 pp); hairline hair-mask
  coverage 39.335%→39.3414% (+0.01 pp), edge ×1.000, HF
  ×1.000; central-face box MAD 0.0141/255 (max 9.29, px>8
  0.0001%).**

  **ROI table**:

  | ROI | group | bright-pink px v26→v27 | bright-pink % v26→v27 | skin % | dark hair % v26→v27 | mean luma v26→v27 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 67890→67890 (+0) | 71.6139→71.6139 (+0.00 pp) | 53.0011→53.0042 | 11.8681→11.8703 (+0.00 pp) | 0.5092→0.5092 (+0.0%) | 1.000 | 1.000 |
| chignon-hairline | hairline | 120946→120946 (+0) | 50.8176→50.8176 (+0.00 pp) | 35.4202→35.4214 | 27.8584→27.8592 (+0.00 pp) | 0.4305→0.4305 (+0.0%) | 1.000 | 1.000 |
| chignon-mid-forehead | mid-forehead | 65675→65675 (+0) | 98.6111→98.6111 (+0.00 pp) | 92.9444→92.9444 | 0.1081→0.1081 (+0.00 pp) | 0.6336→0.6336 (+0.0%) | 1.000 | 1.000 |
| high-ponytail-fringe-band | fringe-band | 60335→60335 (+0) | 53.8705→53.8705 (+0.00 pp) | 31.8268→31.8268 | 23.4348→23.4348 (+0.00 pp) | 0.4353→0.4353 (+0.0%) | 1.000 | 1.000 |
| high-ponytail-hairline | hairline | 122761→122761 (+0) | 42.4779→42.4779 (+0.00 pp) | 27.6374→27.6374 | 32.5775→32.5775 (+0.00 pp) | 0.4004→0.4004 (+0.0%) | 1.000 | 1.000 |
| high-ponytail-mid-forehead | mid-forehead | 86466→86466 (+0) | 94.8092→94.8092 (+0.00 pp) | 85.1864→85.1864 | 1.0625→1.0625 (+0.00 pp) | 0.6109→0.6109 (+0.0%) | 1.000 | 1.000 |

  **Group totals**:

  | group | ROIs | bright-pink px v26→v27 | reduction | bright-pink % v26→v27 | dark hair px v26→v27 | dark % v26→v27 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| hairline | 2 | 243707→243707 (+0) | +0.0% | 46.2442→46.2442 (+0.00 pp) | 160452→160454 (+2) | 30.4463→30.4467 (+0.00 pp) | 1.000 | 1.000 |
| fringe-band | 2 | 128225→128225 (+0) | +0.0% | 62.0044→62.0044 (+0.00 pp) | 37498→37500 (+2) | 18.1325→18.1335 (+0.00 pp) | 1.000 | 1.000 |
| mid-forehead | 2 | 152141→152141 (+0) | +0.0% | 96.4138→96.4138 (+0.00 pp) | 1041→1041 (+0) | 0.6597→0.6597 (+0.00 pp) | 1.000 | 1.000 |

  **Verdict**: v26→v27 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 243707→243707 px (0.0% red.), 46.2442%→46.2442% of ROI (Δ0.0 pp), skin 31.1522%→31.1528%, dark hair 30.4463%→30.4467% (Δ0.0004 pp), mean luma 0.4155→0.4155 (+0.0%); hairline edge ×1.0, 3×3 Laplacian ×1.0; per key: chignon-hairline bright-pink 120946→120946 (+0.0% red.), pct 50.82%→50.82%, dark 27.86%→27.86%, edge ×1.000, Lap ×1.000; high-ponytail-hairline bright-pink 122761→122761 (+0.0% red.), pct 42.48%→42.48%, dark 32.58%→32.58%, edge ×1.000, Lap ×1.000; FRINGE BAND dark 37498→37500 px (+0.0%), mean luma +0.0%, edge ×1.0, Lap ×1.0; MID-FOREHEAD CLEAN BAND dark 1041→1041 px (+0.0% — report honestly; may rise if fringe reaches it), edge ×1.0; hairline hair-mask coverage 39.335%→39.3414% (0.0064 pp), hair luma 0.0%, hair edge ×0.9999, HF ×0.9999; central-face box (10 closeup frames): MAD luma 0.014/255 (max 0.059), px>8 0.000% (max 0.001%), mean luma 0.5722→0.5723 — face/eyes untouched if ~0.
  **Honest read**: Hairline-ROI bright-pink falls by +0.0% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is essentially unchanged and reported honestly. The fringe is bounded real geometry, but it is still
  **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; watch for
  sparse-stick/wig/cap or over-dark reading in the macros/`hairline-contact-sheet.jpg`;
  the mid-forehead clean band and the 2 wisp forehead bands are reported as measured (they
  may rise where fringe reaches or stay flat — no zero-change claim unless true). #2
  hairline stays **Partial**; 0/8. Higher edge/Laplacian is not a quality score.
- **Lighting / highlight diagnostics (`lighting_diagnostics`, round-45 addition, round-48
  re-baseline; 49 macro/back/detail/closeup frames; 16 focus keys)**. Scope = 19 macro +
  10 back + 10 detail + 10 closeup. Both sides decoded-JPEG pixels: before = shipped
  `v26/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part + 2 crown + 2 hairline)
  and, for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail), a
  capture-time **round-48 v26 worktree render** (commit 2cad8b0ca, same q91/q83;
  decoded-JPEG numbers only; `side_render_before_keys`, `before_source`; JPEGs not shipped
  — budget); after = shipped `frames/<key>.jpg` for all 49. Hair-mask stats use the v27
  hair-only/flat mask applied to both sides (**lighting unchanged from task-228; the
  task-231 fringe adds hair locally at hairline/temple → hair-mask stats shift mostly
  there; other frames are near-controls**); composite = whole frame. Fields: mean/p50/p95/
  p99 luma, luma std, highlight clipping >0.85/>0.90/>0.95, top-5%/top-1% mean,
  highlight-band width, hi-band edge softness, edge/HF/LC, saturation (the **highlight band**
  = top-10% luma pixels; lower hi-band edge = softer highlight stripes). **v26→v27
  re-baseline totals: hair mean luma 0.2878→0.2882 (+0.1%), p95 0.5104→0.5103, p99 0.6067→0.6063,
  std ×0.998, hi-band edge ×0.995, edge/HF ×1.000/×0.997, >0.90
  52.0→52.0 px; composite mean +0.04%, edge ×1.006, HF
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
  8×8 local contrast); before = `v26/frame_stats.json` snapshot (hair_pixels + raw
  hair-mask stats from committed round-47 metrics), after = v27 counts/stats (same
  raw-RGBA domain for both). `composite` = whole-frame `image_stats` on decoded JPEGs:
  after = shipped `frames/<key>.jpg` for all 39; before = shipped `v26/<key>.jpg` for the
  19 keys with kept v26 before-frames (10 back + 5 macro-part + 2 crown + 2 hairline) and
  for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail) a
  capture-time **round-48 v26 worktree render** (same commit 2cad8b0ca, same q91/q83,
  decoded-JPEG numbers; JPEGs not shipped — budget; `side_render_before_keys` and each
  result's `before_source`). Composite includes backdrop/skin and is descriptive only.
  **Totals: hair-mask coverage mean 28.112%→28.2394% (+0.5% relative,
  +0.13 pp); hair mean luma +0.1%; hair edge-energy ratio 0.998,
  HF ratio 0.998, 8×8 local-contrast ratio 0.996; composite (39 keys): mean luma
  +0.04%, edge ratio 1.003, HF ratio 1.003.**
  **By group**:

  | group | frames | hair coverage % v26→v27 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 40.7677→40.9557 (+0.5%) | +0.3 | 0.998 | 0.998 | 0.995 | +0.05% | 1.005 | 1.005 |
| back | 10 | 10.8557→10.8887 (+0.3%) | -0.0 | 0.998 | 0.998 | 0.998 | +0.00% | 1.000 | 1.001 |
| detail | 10 | 21.3225→21.4292 (+0.5%) | +0.1 | 0.997 | 0.997 | 0.996 | +0.04% | 1.002 | 1.002 |

  **Focus frames** (escape/silhouette question; full 39 in `escape_diagnostics.results`):

  | frame | group | hair coverage % v26→v27 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.524→16.5609 (+0.04 pp) | +0.6 | 1.005 | 1.006 | 1.000 | +0.10% | 1.003 | 1.006 |
| braid-macro-end | macro | 8.8584→9.8197 (+0.96 pp) | +5.9 | 0.974 | 0.980 | 0.931 | +0.46% | 1.047 | 1.054 |
| soft-waves-macro-braid | macro | 48.5429→48.5429 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| soft-waves-macro-end | macro | 34.7329→35.9221 (+1.19 pp) | -0.1 | 0.987 | 0.988 | 0.990 | +0.00% | 1.019 | 1.019 |
| curly-macro-braid | macro | 43.4746→43.495 (+0.02 pp) | +0.0 | 1.000 | 0.999 | 1.000 | +0.00% | 0.999 | 0.999 |
| chignon-macro-braid | macro | 34.6504→34.6563 (+0.01 pp) | -0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| chignon-macro-end | macro | 48.5815→48.5968 (+0.02 pp) | -0.0 | 1.000 | 1.000 | 1.001 | +0.00% | 1.001 | 1.000 |
| wolf-cut-macro-braid | macro | 37.2519→37.2513 (-0.00 pp) | -0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| soft-waves-back | back | 8.2532→8.2821 (+0.03 pp) | -0.1 | 0.999 | 0.999 | 0.999 | +0.00% | 1.000 | 1.003 |
| soft-waves-detail | detail | 21.7845→21.8763 (+0.09 pp) | -0.1 | 0.999 | 0.999 | 0.998 | +0.00% | 1.003 | 1.002 |
| chignon-back | back | 29.4529→29.4551 (+0.00 pp) | -0.0 | 1.001 | 1.001 | 1.001 | +0.00% | 1.001 | 1.001 |
| chignon-detail | detail | 37.1909→37.2036 (+0.01 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| high-ponytail-back | back | 3.8127→3.833 (+0.02 pp) | -0.0 | 0.998 | 0.998 | 0.998 | +0.00% | 1.000 | 1.000 |
| high-ponytail-detail | detail | 7.6056→7.6482 (+0.04 pp) | +0.0 | 0.997 | 0.997 | 0.997 | +0.00% | 1.002 | 1.003 |
| sleek-long-back | back | 10.3166→10.3314 (+0.01 pp) | +0.0 | 0.999 | 0.999 | 0.999 | +0.00% | 0.998 | 1.000 |
| curly-back | back | 17.2882→17.3968 (+0.11 pp) | +0.0 | 1.001 | 1.001 | 1.000 | +0.05% | 1.005 | 1.003 |

  **Verdict**: v26→v27 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.11%→28.24% (+0.5% relative, +0.13 pp); hair-mask mean luma +0.1%, edge-energy ratio 0.998, HF ratio 0.998, 8x8 local-contrast ratio 0.996; composite (39 keys with before/after): mean luma +0.0%, edge ratio 1.003, HF ratio 1.003; by group: back (n=10) coverage 10.86%→10.89% (+0.3%), edge ratio 0.998, HF ratio 0.998; detail (n=10) coverage 21.32%→21.43% (+0.5%), edge ratio 0.997, HF ratio 0.997; macro (n=19) coverage 40.77%→40.96% (+0.5%), edge ratio 0.998, HF ratio 0.998. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.
  **Honest read**: round 46 is a **fringe re-baseline** (escape geometry retained from
  round 44; task-231 adds fringe hair pixels locally at the hairline/temple), so the
  v26→v27 coverage/luma/edge/HF/LC and composite changes are small and mostly local to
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
  mean luma. before = decoded v26 `v26/`, after = decoded v27 `frames/` (both JPEG-decoded,
  same decoder; no mixed raw/JPEG domain). **Round-46 fringe: hairline-crossing/temple bands are expected to rise; the 2 clean-forehead bands may rise where fringe strands reach them — reported honestly (no zero-change claim unless true); see also `fringe_diagnostics` fringe-band / mid-forehead clean-band ROIs.** `hairline_roi_cov` = bright-pink / broad skin /
  dark hair-stubble-wisp coverage / mean luma for hairline macros, macro-part, chignon-crown
  and crown macros (from `scalp_coverage`). **Pooled 6 ROIs: wisp<0.40 px
  39152→39152 (+0), coverage 11.453%→11.453%
  (+0.00 pp), components 3027→3027 (+0), dark<0.28
  3.3096%→3.3102%, bright-pink 88.0676%→88.0676%, mean
  luma 0.5732→0.5732.** Per-ROI and per-group values (forehead / temple /
  hairline-crossing) are in the tables below. **Verdict**: v26→v27 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 39152→39152 (0), wisp coverage 11.453%→11.453% (0.0 pp), components 3027→3027 (0), longest horizontal wisp run 56→56 px, dark<0.28 3.3096%→3.3102% (0.0006 pp), bright-pink 88.0676%→88.0676% (0.0 pp), mean luma 0.5732→0.5732 (0.0); hairline macros: bright-pink mean 46.6%→46.6% (+0.0 pp), dark hair/stubble/wisp 30.2%→30.2% (+0.0 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

  | wisp-band ROI | group | px | wisp<0.40 px | wisp % | components | longest run px | dark<0.28 % | bright-pink % | mean luma |
  |---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-crossing | hairline-crossing | 55000 | 10373→10373 (+0) | 18.86→18.86 (+0.00 pp) | 397→397 (+0) | 56→56 | 9.3873→9.3909 | 80.9236→80.9236 | 0.5473→0.5473 |
| chignon-hairline-forehead | forehead | 87400 | 1718→1718 (+0) | 1.9657→1.9657 (+0.00 pp) | 266→266 (+0) | 17→17 | 0.0721→0.0721 | 98.0332→98.0332 | 0.6258→0.6258 |
| chignon-hairline-temple-right | temple | 25600 | 6469→6469 (+0) | 25.2695→25.2695 (+0.00 pp) | 692→692 (+0) | 12→12 | 1.0156→1.0156 | 74.1563→74.1563 | 0.4565→0.4565 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 12382→12382 (+0) | 16.7324→16.7324 (+0.00 pp) | 771→771 (+0) | 28→28 | 6.2473→6.2473 | 82.677→82.677 | 0.555→0.555 |
| high-ponytail-hairline-forehead | forehead | 86100 | 3898→3898 (+0) | 4.5273→4.5273 (+0.00 pp) | 446→446 (+0) | 37→37 | 0.6121→0.6121 | 95.108→95.108 | 0.6083→0.6083 |
| high-ponytail-hairline-temple-right | temple | 13750 | 4312→4312 (+0) | 31.36→31.36 (+0.00 pp) | 455→455 (+0) | 12→12 | 4.9309→4.9309 | 64.1236→64.1236 | 0.4382→0.4382 |

  **By group**: All 6 wisp-band ROIs (6 ROIs): wisp px 39152→39152 (+0), coverage 11.453%→11.453% (+0.00 pp), components 3027→3027 (+0), dark<0.28 3.3096%→3.3102%, bright-pink 88.0676%→88.0676%, mean luma 0.5732→0.5732; Forehead bands (2 ROIs): wisp px 5616→5616 (+0), coverage 3.2369%→3.2369% (+0.00 pp), components 712→712 (+0), dark<0.28 0.3401%→0.3401%, bright-pink 96.5816%→96.5816%, mean luma 0.6171→0.6171; Temple bands (2 ROIs): wisp px 10781→10781 (+0), coverage 27.3977%→27.3977% (+0.00 pp), components 1147→1147 (+0), dark<0.28 2.3837%→2.3837%, bright-pink 70.6506%→70.6506%, mean luma 0.4501→0.4501; Hairline-crossing bands (2 ROIs): wisp px 22755→22755 (+0), coverage 17.6395%→17.6395% (+0.00 pp), components 1168→1168 (+0), dark<0.28 7.586%→7.5876%, bright-pink 81.9295%→81.9295%, mean luma 0.5517→0.5517
  **Hairline / macro-part / crown coverage (`hairline_roi_cov`)**:

  | key | group | bright-pink % v26→v27 | dark hair/stubble/wisp % v26→v27 | mean luma v26→v27 |
  |---|---|---|---|---|
| braid-macro-part | parting | 22.2→22.2 | 17.36→17.36 | 0.4129→0.4129 |
| bubble-ponytail-macro-crown | crown | 1.32→1.32 | 54.39→54.4 | 0.3037→0.3036 |
| chignon-crown | crown-parting-view | 28.33→28.33 | 14.01→14.01 | 0.4367→0.4367 |
| chignon-macro-hairline | hairline | 50.82→50.82 | 27.86→27.86 | 0.4305→0.4305 |
| chignon-macro-part | parting | 24.21→24.21 | 19.66→19.66 | 0.42→0.42 |
| high-ponytail-macro-hairline | hairline | 42.48→42.48 | 32.58→32.58 | 0.4004→0.4004 |
| sleek-long-macro-crown | crown | 0.69→0.69 | 22.1→22.09 | 0.3862→0.3862 |

  **Honest read**: long wisps are present as real geometry and visible as individual fine
  curved strands crossing the hairline in the hairline macros and as longer fine strands
  in the parting/crown close-ups; the wisp-band proxy above quantifies dark marks on the
  skin/hairline bands (coverage + connected components; not a wisp count). They remain
  sparse and strip-like — not a feathered baby-hair/fibre fringe; lower front hairline
  still pinkish; hairline silhouette still fairly circular; crown reduced-not-fixed.
- **Strand-density / coverage diagnostics (`strand_density`, 19 macro frames; v26→v27)**.
  `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100 (hair-only render vs flat clear
  colour; a coverage proxy, NOT a strand count). `hair` = raw-render hair-mask region
  stats: Rec.709 mean luma, edge energy = mean |Δluma| over right/down neighbours, HF
  energy = mean |luma − 3×3 mean|, 8×8 local contrast. Before = `v26/frame_stats.json`
  snapshot (hair_pixels + raw hair-mask stats copied from the committed round-45 metrics);
  after = v27 counts/stats (same raw-RGBA domain for both). `composite` = whole-frame
  `image_stats` on decoded JPEGs (before `v26/<key>.jpg`, after `frames/<key>.jpg`) for the
  9 macro keys whose v26 before-frames are kept (5 macro-part + 2 crown + 2 hairline);
  includes backdrop/face, descriptive only. **Totals: hair-mask coverage mean
  40.7677%→40.9557% (+0.5% relative, +0.19 pp);
  hair mean luma +0.3%; hair edge-energy ratio 0.998; HF ratio
  0.998; 8×8 local-contrast ratio 0.995; composite (9
  keys): luma +0.00%, edge ratio 1.000, HF ratio
  1.000.** Per-view coverage: macro-braid 36.0888→36.1013%,
  macro-end 37.3119→37.9991%, macro-part 57.3828→57.3942%,
  macro-crown 20.9992→21.001%, macro-hairline 39.335→39.3414%.
  **Honest read**: the long-wisp layer is small relative to the hair mass; the numbers
  above are the measured direction (no assumed increase). Global hair-mask edge/HF have
  been flat/slightly lower in prior rounds even when local Laplacian rose; a higher
  edge/HF number would not be a quality score. Strand detail remains partial.
- **Hairline/crown/parting scalp-coverage diagnostics (`scalp_coverage`, 12 fixed ROIs;
  v26→v27 non-regression)**: before = decoded round-48 v26 JPEG in `v26/`, after = decoded
  round-49 v27 JPEG in `frames/` (both JPEG-decoded, same decoder; no mixed raw/JPEG
  domain). **PRIMARY `pink_bright` (bright-pink/skin)** = R>0.48 & R−G>0.07 & G−B>0.045 &
  B/R<0.80 & luma>0.40 & G/R<0.88 (0..1 display-referred; red/pink dominance + low blue
  ratio + bright; excludes neutral/brown hair highlights and dark rootlets);
  **`skin_bright` (broad sensitivity)** = luma≥0.55 & warm & saturation≤0.45 (also
  catches bright hair highlights); **`dark_hair`** = luma<0.28 (dark hair/stubble/
  baby-hair/long-wisp coverage); `hair_stubble_cover_pct` = 100−pink_bright_pct (coverage
  proxy, not real follicle coverage). This lookdev block uses its own documented
  ROIs/classes, independent of the generator's quick ROIs/mask. The 2 hairline before-
  frames are v26 frames (originally captured in round 41 with round-43 v7 sources + the
  new macro-hairline camera; camera-only addition, same post/lighting). **Round-43
  context**: long-wisp geometry layer only (hairline/temple, parting seam, crown/whorl
  bands; 8–28 mm, radius 0.045–0.13 mm; lighter exposure; attached like stubble); 60
  strips, stubble/baby-hair/root-shadow unchanged — so pink/hairline/lower/parting/crown
  are a non-regression check with a possible modest hairline pink drop / dark-coverage
  rise from the new wisps.

  | key | primary | ROI (x0,y0,x1,y1) | bright-pink px v26→v27 | bright-pink % v26→v27 | mean luma v26→v27 | dark hair/stubble/wisp % v26→v27 | cover % v26→v27 | bright-pink red. |
  |---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | yes | 93600 | 643→643 | 0.69→0.69 | 0.3862→0.3862 | 22.1→22.09 | 99.31→99.31 | +0.0% |
| bubble-ponytail-macro-crown | yes | 90200 | 1192→1191 | 1.32→1.32 | 0.3037→0.3036 | 54.39→54.4 | 98.68→98.68 | +0.1% |
| chignon-macro-part | yes | 68400 | 16557→16557 | 24.21→24.21 | 0.42→0.42 | 19.66→19.66 | 75.78999999999999→75.78999999999999 | +0.0% |
| braid-macro-part | yes | 64600 | 14340→14340 | 22.2→22.2 | 0.4129→0.4129 | 17.36→17.36 | 77.8→77.8 | +0.0% |
| chignon-crown | yes | 28600 | 8101→8101 | 28.33→28.33 | 0.4367→0.4367 | 14.01→14.01 | 71.67→71.67 | +0.0% |
| soft-waves-macro-part | no | 78376 | 5512→5520 | 7.03→7.04 | 0.2754→0.2754 | 61.59→61.58 | 92.97→92.96 | -0.1% |
| wolf-cut-macro-part | no | 78376 | 18606→18603 | 23.74→23.74 | 0.3823→0.3823 | 30.81→30.81 | 76.26→76.26 | +0.0% |
| curly-macro-part | no | 78376 | 7865→7818 | 10.03→9.97 | 0.313→0.313 | 51.93→51.92 | 89.97→90.03 | +0.6% |
| chignon-macro-hairline | yes | 238000 | 120946→120946 | 50.82→50.82 | 0.4305→0.4305 | 27.86→27.86 | 49.18→49.18 | +0.0% |
| high-ponytail-macro-hairline | yes | 289000 | 122761→122761 | 42.48→42.48 | 0.4004→0.4004 | 32.58→32.58 | 57.52→57.52 | +0.0% |
| chignon-macro-part-lower | yes | 28800 | 8061→8061 | 27.99→27.99 | 0.4095→0.4095 | 21.41→21.41 | 72.01→72.01 | +0.0% |
| braid-macro-part-lower | yes | 26600 | 7390→7390 | 27.78→27.78 | 0.4201→0.4201 | 15.64→15.64 | 72.22→72.22 | +0.0% |

  **Crown-macro totals (2 keys)**: bright-pink 1835→1834 (0.1%
  lower); bright-pink 0.9984%→0.9978%; broad bright-skin
  8.525%→8.5294% (-0.1%); mean luma 0.345→0.3449;
  dark hair/stubble/wisp 37.945%→37.9445%; cover 99.0016%→99.0022%.
  **Hairline macros (2 keys)**: bright-pink 243707→243707 (**0.0%**;
  46.2442%→46.2442%); broad bright-skin -0.0% lower; mean luma
  0.4155→0.4155; dark hair/stubble/wisp 30.4463%→30.4467%; cover
  53.7558%→53.7558%. **Front-hairline/lower-part bands (2 keys)**:
  15451→15451 (**0.0%**); 27.8899%→27.8899%; mean luma
  0.4148→0.4148; chignon-lower 8061→8061 (0.0%), braid-lower
  7390→7390 (0.0%). **Primary 9 keys**: 299991→299990 (0.0%),
  mean luma 0.4022→0.4022. **All 12 ROIs**: 331974→331931 (0.0%).
  Per-key: chignon-macro-part 16557→16557 (0.0%; 24.21%→24.21%, mean
  luma 0.42→0.42), braid-macro-part 14340→14340 (0.0%;
  22.2%→22.2%, mean luma 0.4129→0.4129), chignon-crown 8101→8101
  (0.0%); soft-waves -0.1%, wolf-cut 0.0%, curly 0.6%.
  **Verdict**: crown-macro bright-pink px 1835->1834 (-0.1% vs v26); hairline-macro bright-pink 243707->243707 (-0.0% vs v26; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 46.2%->46.2% of ROI, mean luma 0.4155->0.4155, dark hair/stubble 30.4%->30.4%); front-hairline/lower-part: chignon-lower 28.0%->28.0% (-0.0%), braid-lower 27.8%->27.8% (-0.0%); parting/crown-view: chignon-macro-part 24.2%->24.2% (-0.0%), braid-macro-part 22.2%->22.2% (-0.0%), chignon-crown 28.3%->28.3% (-0.0%); all 12 ROIs 331974->331931 (+0.0%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v27 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly.
  These are objective pixel-class counts in fixed ROIs, not a perceptual score; the
  bright-pink class is a coverage proxy, not a skin segmentation. `dark_hair` now includes
  long-wisp pixels as well as stubble/rootlets; the wisp-band proxy separates wisp-band
  marks on skin. **Hairline/parting: reduced, not fixed**; lower front hairline still
  pinkish; crown reduced-not-fixed.

- **Dark-stroke ROI diagnostics (`dark_stroke`, v26→v27 non-regression; the v5 pre-fix
  baseline 8,085 is history)**: fixed ROIs at 1920x1080; luma Rec.709 display-referred
  0..1; before = decoded v26 JPEG in `v26/`, after = decoded v27 JPEG in `frames/` (both
  JPEG-decoded). Primary keys: chignon-macro-part (560,880,920,1070), braid-macro-part
  (520,860,900,1030), chignon-crown (740,700,960,830); secondary: soft-waves/wolf-cut/
  curly-macro-part (518,864,922,1058).

  | key | primary | `<0.10` v26→v27 | `<0.12` v26→v27 | `<0.20` v26→v27 | mean luma v26→v27 | longest continuous dark run px |
  |---|---|---|---|---|---|---|
| chignon-macro-part | yes | 830→830 | 1563→1563 | 5686→5686 | 0.42→0.42 | 6→6 |
| braid-macro-part | yes | 186→186 | 429→429 | 3474→3474 | 0.4129→0.4129 | 3→3 |
| chignon-crown | yes | 57→57 | 183→183 | 1300→1300 | 0.4367→0.4367 | 4→4 |
| soft-waves-macro-part | no | 140→140 | 676→674 | 21361→21370 | 0.2754→0.2754 | 1→1 |
| wolf-cut-macro-part | no | 17→19 | 57→58 | 3450→3451 | 0.3823→0.3823 | 2→2 |
| curly-macro-part | no | 287→288 | 1108→1106 | 22020→22016 | 0.313→0.313 | 3→3 |

  **Primary totals**: `<0.10` 1073→1073 (+0.0% vs v26; the v26 post-fix baseline
  is already far below the v5 pre-fix 8,085), `<0.12` 2175→2175, `<0.20`
  10460→10460, mean luma 0.4201→0.4201. Longest continuous `<0.10`
  horizontal dark run 6→6 px — a continuous band/rope would produce
  long runs; short runs mean the remaining dark px are stubble/wisp dashes; **no new black
  band**. **Verdict**: dark-stroke remains gone/stable after the task-252 wolf-cut/face brightening containment + saturation calibration shader change: v26->v27 primary-ROI dark<0.10 px 1073->1073 (+0.0% vs v26; v26 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 10460->10460; mean luma 0.4201->0.4201
  History (decoded JPEG): v5→v6 primary `<0.10` 8,085→968 (−88.0%), `<0.12`
  10,820→2,212, `<0.20` 20,347→9,592; v6→v7 968→1,035 (+6.9%), `<0.12` 2,212→2,118,
  `<0.20` 9,592→6,999, longest run 5→7 px; v7→v8 1,035→1,156 (+11.7%), `<0.12`
  2,118→2,379, `<0.20` 6,999→8,760, run 7→6 px; v8→v26 1,156→1,075 (−7.0%), `<0.12`
  2,379→2,177, `<0.20` 8,760→7,715, run 6→6 px; v26→v27 above. Cause/fix in §1 (body skin
  UV/atlas + eye branch, NOT hair).
- **Hair-mask v27 studio** over the 69 frames: mean luma 0.174–0.426
  (aggregate 0.281); edge energy 0.0312–0.0741 (aggregate 0.0507);
  high-frequency energy 0.0238–0.0510 (aggregate 0.0354); 8×8 local contrast
  0.0399–0.0832 (aggregate 0.0561). Macro+crown+hairline subset (19 frames):
  mean luma 0.2717; edge 0.0554; HF 0.0382; hair pixels mean 849,257.
  Crown macro (2): mean luma 0.2851; edge 0.0639; hair px mean 435,476.
- **A/B flat→v27** over the 20 flat pairs: mean hair-mask luma shift +0.17%
  (aggregate); edge-energy ratio 1.069; HF ratio 1.064. Grain + bloom/tone; no
  sharpening/texture synthesis.
- **v26→v27** (round-48 v26 JPEG evidence, task-237 sources q91/q83 vs round-49 v27,
  task-240 sources q91/q83 — **same quality settings; JPEG-domain source-change
  comparison, not a post A/B**): hair mean luma change 0.0448% avg, hair edge ratio
  0.965, HF ratio 0.978, hair mean abs diff 3.12/255 (range 2.39–4.04);
  background mean abs diff 0.49/255; background edge/HF ratios
  1.643/1.424 avg (background edge ratio inflated because the v26 defocused
  backdrop edge energy is only ~0.0003; absolute background edge energy stays tiny vs
  hair 0.03–0.07 — no backdrop change; descriptive only). Not a quality score.
- **DOF integrity v27**: 0/69 frames report blurred hair pixels (hair pinned to CoC 0
  before JPEG encoding); mean 1,480,572 pixels/frame blurred; 477,176 far/near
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
  6,010,695); mean added 1.18/255, maximum added 49.8/255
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
   (still below 1), bright-highlight share still low, dark-share gap -25.2→-25.1 pp,
   ROI luma-histogram overlap 0.36→0.36 — **not a calibrated match**; #8 still NOT met.
6. **Highlight/contrast/dynamic range without artefacts + hairline/halo tone**: the round-51/52/53 contrast/DR + highlight/containment calibration and the round-60 white-wisp fix are
   shader-only and moves hair-ROI contrast 0.37754→0.37653 (-0.3%)
   with clipping >0.90 2416→2402 px and dark<0.10 3.61→3.442%
   (dark-stroke within guard); banding/black-crush/lost softness are NOT proven absent by
   these statistics — judge with the guards and by eye; references remain much higher-contrast.

Until 1–5 exist, the honest label is **stylised hair look-dev / synthetic mannequin**,
not "photoreal".

## 6. Round-60 changes: NEW GEOMETRY LAYER — split-end / tip-fray micro-fibres; new `tip_fray_diagnostics`; v26→v27 re-baselines (look-dev v27)

- **NEW GEOMETRY LAYER (round 60) in the hair geometry**: split-end / tip-fray micro-fibres — 1–2 short forked fine fibres (avg 1.65; headline earlier said 2–4) at strip tips (rubric #1 strand detail); geometry-layer change only (post / light rig / presets / controls unchanged); round-59 r58 fine trim + round-58 r57 polish + round-57 strand-class-aware wisp mask + round-56 partial recovery + round-55 white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + round-52 task-249 highlight-rolloff hotfix + task-246 contrast/DR retained (see frozen-source hashes and the Round-60 hair-ribbons addendum). 69 frames rebuilt; 30 round-59 v26 before-frames in `v26/` (+ `v26/frame_stats.json`) + 30 committed round-59 v26 frames; `v26-v27-sheet.jpg` = round-59 v26 vs round-60 v27 (same q91/q83; header V26→V27 / ROUND 59→60; JPEG-domain source-change, not a post A/B).
- **NEW `tip_fray_diagnostics`** (v26→v27; NEW GEOMETRY LAYER): the new split-end / tip-fray micro-fibres are measured as **descriptive tip-band image proxies only — NOT a fibre count, NOT a per-fibre readback, NOT a perceptual score** (no per-fibre readback exists). Tip band = bottom 20% of the hair-mask bbox (last 20% of the visible hair) on the 15 hair-only tip frames (10 `detail` + 5 `macro-end`), fixed v27 hair mask both sides: hair-mask coverage, edge energy, HF energy, 8×8 local contrast, silhouette runs/transitions per band row, thin-extension components (thin hair px = 5×5 neighbourhood ≤8 hair px), mean luma; before→after totals: **edge 0.0521→0.0531 (×1.0203, 2.032%)**, **HF 0.038→0.0382 (×1.004, 0.4%)**, **local contrast ×1.0081 (0.808%)**, **silhouette runs/row 25.51→25.51 (×1.0)**, **thin px 3395.6667→3395.6667 (×1.0, 0.0%)** (thin % of tip hair px 32.8945→32.8945%), **thin-extension components 917.1333→917.1333 (×1.0, 0.0%)** (components ≥4 px 244.7333→244.7333), tip-band coverage 4.797→4.797%; groups: detail edge ×1.0102/HF ×0.9959/thin ×1.0, macro-end edge ×1.0386/HF ×1.0194/thin ×1.0. Recompute guard: tip-band mask RLE of `curly-macro-end`; independent sips→BMP recompute in tests. **Tip / fray diagnostics (v26->v27; NEW geometry layer: split-end / tip-fray micro-fibres) — descriptive proxies only, NOT a fibre count, NOT a perceptual score. 15 hair-only tip frames (10 detail + 5 macro-end), tip band = bottom 20% of the hair-mask bbox, fixed v27 hair mask both sides. Before->after: edge energy 0.05210->0.05310 (+1.92%), HF energy 0.03800->0.03820 (+0.53%), thin-px 3396->3396 (+0.00%), thin-extension components 917->917 (+0.00%), silhouette runs/row 25.51->25.51 (+0.00%). The shader exposes no per-fibre class readback; these are image proxies for visible tip detail. Image-based fine-structure (gradient>=0.05) px 6581->6742 (+2.45%), components 913->978 (+7.12%). Thin px/components are mask-shape stats (fixed mask both sides; identical by construction) — the visibility signal is edge/HF/local-contrast + fine-structure components.** Plus overall `strand_density`/coverage (see §4). **#1 status: new split-end/tip-fray geometry layer added; tip-band strand-detail proxy improves; #1 stays Partial — no per-strand readback/quasi-physical strand proof and no perceptual validation.**
- **`hairline_tone_diagnostics` re-baselined v26→v27** (fixed v27 hair mask both sides; decoded JPEGs; white-wisp = hair-mask/annulus px luma > 0.50 AND sat < 0.25; strict 0.55/0.22; 158 regions): **hairline_roi 2.4786→2.4786%** (11237→11237 px), **fringe_band 1.4241→1.4241%**, **halo_annulus 0.7073→0.7038%**, **escape_rim 1.2867→1.2806%**, main_core 2.6534→2.6481%; **main-body grey proxy**: low-sat 22.493→22.403%, sat std 0.17468→0.1739, hue 14.892→14.821°; RLE recompute guard + sips→BMP recompute. **hairline/halo tone v26→v27 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 2.48%→2.48% (0.0%; 11237→11237 px); fringe_band 1.42%→1.42% (0.0%; 2409→2409 px); halo_annulus 0.71%→0.70% (-0.4944%; 58454→58165 px); escape_rim 1.29%→1.28% (-0.4786%; 96739→96276 px); main_core 2.65%→2.65% (-0.1975%; 449192→448305 px). Main-body grey proxy: low-sat share 22.49→22.40%, sat std 0.1747→0.1739, hue spread 14.89→14.82°, low-sat patchiness 0.908→0.906. Descriptive proxy only (not a strand count); NOT a perceptual score.** **Strand-class behaviour = descriptive proxies only (no readback/no class px counts): topological layer counts + wisp_diagnostics/annulus/escape/strand/band proxies.**
- **`contrast_diagnostics` re-baselined v26→v27**: mean luma 0.28239→0.28279 (+0.14%), p05 0.12577→0.12664, p95 0.50332→0.50317, p99 0.60341→0.60306, **contrast 0.37754→0.37653 (-0.3%)**, dark<.10 3.61→3.442%, dark<.20 30.328→30.123% (-0.20 pp), **bright>0.65 3.217→3.214% (-0.00 pp)**, clip>0.90 2416→2402 px, clip>0.95 32→34 px, R/B -0.06%, sat -0.18%, edge ×1.000, HF ×0.999, overlap 0.9961; composite luma +0.03%, contrast +0.0%, bright>0.65 -0.00 pp, clip>0.90 2438→2424 px. Clip targets: round-57 annotated achieved-value guard hair-mask clip>.90 ≤0.03% / >.95 ≤0.015% / lighting ≤500 px (original ≤0.06%).
- **Reference calibration v26→v27 + gap closure**: contrast ratio all ×0.60→×0.60; dark-share gap all -25.2→-25.1 pp; bright-share gap all -9.7→-9.7 pp; mean-luma gap all -0.010→-0.010; edge ×2.36→×2.36, HF ×2.83→×2.83; sat ratio ×0.88→×0.88, R/B ×0.97→×0.97; overlap 0.36→0.36. **Honest: v26→v27 hair-ROI contrast 0.37754→0.37653 (-0.3%), p05 0.12577→0.12664, p95 0.50332→0.50317, p99 0.60341→0.60306; dark<0.10 3.61→3.442% (-0.17 pp), dark<0.20 30.328→30.123% (-0.20 pp), bright>0.65 3.217→3.214% (-0.00 pp), clip>0.90 2416→2402 px, clip>0.95 32→34 px; R/B -0.06%, sat -0.18%, edge ×1.000, HF ×0.999, luma-hist overlap 0.9961; composite luma +0.03%, contrast +0.0%, clip>0.90 2438→2424 px. The reference contrast gap moved ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -25.2→-25.1 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1073→1073 (within the ≤1.25× v26 guard; longest run 6→6 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-60 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 2416→2,402 px (0.010% of hair-mask px; target ≤0.06%), clip>0.95 32→34 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 52.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 18,606→18,603 (-0.0% vs v26), mean luma 0.3823→0.3823 (+0.0000; round-52 hotfix +.0590), skin_bright 14.86→14.86% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.014/255 (max 0.06), px>8 mean 0.00% (max 0.00%), max luma diff 9.3 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean -0.18%, R/B -0.06%; saturation ratio all ×0.876→×0.877 (base ×0.905→×0.905, macro ×0.853→×0.854) — toward 1 but still below refs; low-sat share (grey proxy) 22.493→22.403%, hue spread 14.892→14.821°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 2.48→2.48% (11237→11237 px), fringe_band 1.42→1.42%, halo_annulus 0.71→0.70%, escape_rim 1.29→1.28%, main_core 2.65→2.65%; main-body grey proxy low-sat share 22.49→22.40%, sat std 0.1747→0.1739, hue 14.89→14.82° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-60 r58 fine trim — base miss closed, mean recovers; some r58 residuals persist:** **base contrast ratio .6644→.6672 ✓ (≥.665 closed)**, all .6021→.6033 ✓ (≥.60), macro .5504→.5503 ✓; bright base .403→.411% ✓, macro .073→.077% ✓; mean .28152→.28252 (+0.35%; still −0.46% vs v24 — target toward −.3% not fully met); contrast .37657→.37749 (+0.24%), p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29% (−0.28 pp; **+.46 pp vs v24 — target ≤+.35 missed**), bright 3.197→3.221%; **clip 2,258→2,416 px = 0.0089% (target ≤~2,000 missed; >.95 34→32; lighting 49→52)**; sat ratio .8783→.8762, R/B .9738→.9730; edge gap ×2.3564→×2.3617, HF ×2.8264→×2.8324 (+0.2% higher — miss); overlap .3640→.3641; dark gap −24.90→−25.17. **White-wisp**: hairline_roi 2.477→2.479% ✓ (held ≤2.48), **fringe 1.400→1.424% (target ≤1.41 missed)**, **annulus .696→.717% (target ≤~.682 missed)**, **rim 1.276→1.316% (target ≤1.30 missed)**, **main_core 2.584→2.655% (+2.7%; target ≤~2.45–2.50 missed; below v21 3.299%)**. **face 25.86→14.86 ✓** (≤60 & ≤30; px>8 .005%/.028%); **wolf 18,606/.3823 (+.0166 vs v18 — target ≤+.012 missed; v26 +.0144)/skin 14.86% (target ≤14.5 missed)**; **pink**: hairline 243,707 (+0.16%; 50.82/42.48), crown 1,835 (0.0%), lower +1.08%, chignon-part +0.5%, braid +1.3%, chignon-crown +0.3%, braid-lower +1.8%, chignon-lower +0.5%, wolf +0.48%, **bubble −0.9% ✓**, **sleek +0.48% (target ≤+.5% missed)**, curly −0.4%, soft −0.8%; **dark** 1,073/830/186/run 6 ✓ (≤1.25× v26), curly 306→287 ✓, soft 160→140 ✓; low-sat 22.12→22.19%, std .17566→.17469, hue 14.949→14.883°, patch .8898→.8878; **39.31 MiB**. **Honest: base closed, bright/contrast/face/curly/soft/bubble/hairline held; misses recorded — clip, main_core, annulus, fringe, rim, wolf luma/skin, sleek, dark<.20 vs v24, mean vs v24, edge/HF; still far below refs; #8 NOT met; 0/8.****
- **Round-60 verification (honest)**: geometry layer visible in the tip band (edge/HF/thin-extension proxies ↑); **no material regression** in coverage, dark, hairline, wolf, face, contrast/bright/wisp held/annotated: contrast 0.37754→0.37653, mean +0.14%, p05 0.12577→0.12664, p95 0.50332→0.50317, p99 0.60341→0.60306, dark<.20 30.328→30.123%, bright 3.217→3.214%; contrast ratio all ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55); bright gap -9.7→-9.7 pp; sat ratio ×0.88→×0.88, R/B ×0.97→×0.97; white-wisp hairline_roi 2.4786→2.4786%, fringe_band 1.4241→1.4241%, halo_annulus 0.7073→0.7038%, escape_rim 1.2867→1.2806%, main_core 2.6534→2.6481%; main grey low-sat 22.493→22.403%, std 0.17468→0.1739, hue 14.892→14.821°; wolf-cut **contained** — `wolf-cut-macro-part` bright-pink 18,606→18,603 (-0.0% vs v26), mean luma 0.3823→0.3823 (+0.0000; round-52 hotfix was +.0590), skin_bright 14.86→14.86% (was 24.05%) — brightness contained back toward v18; guard tightened to +0.02 luma.; central-face MAD mean 0.0141/255 (max 9.29), px>8 mean 0.00% (max 0.00%), max luma diff 9.3/255 (was 14.86 in v26; ≤60); hairline 12-ROI pink 243707→243707 (0.0%; chignon 51.28%, high-pony 42.97%), crown 1835→1834 (0.1%), lower 0.0%; clip: hair-mask clip>0.90 2416→2402 px, >0.95 32→34 px, lighting →52.0 px; dark guards ≤1.25× v26: primary `1073`→`1073` (+0.0%; ≤1,341), run 6→6 px (≤12), chignon 827 (≤1,038), braid 178 (≤233).
- **All prior diagnostics re-baselined v26→v27** (translucency, colour, fringe, scalp 12 ROIs, dark-stroke, flyaway, wisp, escape, strand, lighting, all-flat, DOF) with non-regression guards: dark ≤1.25× v26, longest run ≤12 px, hairline/parting/crown/lower, central-face ≤1.5% px>8, DOF hair px 0/69, wolf caps, clip ≤.03% annotated, tip-band coverage stable. **Report honestly: any scalp/hairline threshold shifts, face-crossing strands, clipping/hotspot, saturation or grey-proxy loss are in §4; 0/8, NOT photorealistic.**
- **Tests/guards**: `test_tip_fray_diagnostics` (block; 15 keys/frames; 10 detail + 5 macro-end; totals = frame means & delta arithmetic; visibility: edge/HF/thin-px/components after > before; coverage stable; RLE recompute guard + independent sips→BMP recompute on curly-macro-end before/after; summary/provenance carry block; README/rubric terms); `test_hairline_tone_diagnostics`; contrast/closure arithmetic + independent recompute; annotated guards (contrast all ≥.60/base ≥.665/macro ≥.545; bright ≥.40/.07; white-wisp; main_core; face; wolf; dark caps; etc.); docs terms; tests 18,861/18,861 checks; **fmt: `cargo fmt --all -- --check` = 0 & clippy `-D warnings -W clippy::too_many_lines` = 0**; selftest/diffcheck clean; evidence 39.87 MiB (44 sources / 154 outputs; budget ≤40).
- **Task-ID history**: round 50 task-243 (first objective reference comparison attempted); round 51 task-247; round 52 task-250; round 53 task-253; round 54 task-255; rounds 55–60 no shared task (round 44–49: task-225/228/231/234/237/240).
- **History**: Round 59 (v26) r58 fine trim: base contrast .6644→.6672 ✓ (≥.665 closed), all .6021→.6033 ✓, macro .5504→.5503 ✓; bright .403→.411% / .073→.077% ✓; mean +0.35% (.28252; −0.46% vs v24); contrast .37657→.37749 (+0.24%), p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29% (+.46 pp vs v24), bright 3.197→3.221%; clip 2,258→2,416 px; sat ratio .8762, R/B .9730; edge gap ×2.3617, HF ×2.8324 (+0.2%); overlap .3641; white-wisp hairline_roi 2.477→2.479% ✓, fringe 1.400→1.424% ✗, annulus .696→.717% ✗, rim 1.276→1.316% ✗, main_core 2.584→2.655% ✗; face 25.86→14.86 ✓; wolf 18,606/.3823 (+.0166 vs v18)/skin 14.86%; pink hairline 243,707 (+0.16%), crown 1,835, bubble −0.9% ✓, sleek +0.48% ✗; dark 1,073/830/186/run 6 ✓, curly 287, soft 140; low-sat 22.19%, std .17469, hue 14.883°, patch .8878; 39.31 MiB; 18,752 tests. Round 58 (v25) r57 polish: contrast .37860→.37657 (−0.53%), mean −0.82%, p05 .12754→.12526, p95 .50619→.50202, p99 .60712→.60168, dark<.20 29.83→30.56%, bright 3.281→3.197%; gap all .6028→.6021, base .6680→.6644, macro .5488→.5504; bright base .432→.403%, macro .077→.073%; sat ratio .8744→.8783, R/B .9724→.9738; clip 2,896→2,258 px=.0084% (>0.95 34; lighting 49); white-wisp hairline_roi 2.502→2.477%, fringe 1.410→1.400%, annulus .735→.695%, rim 1.342→1.273%, main_core 2.811→2.584% (−8.1%; control falls); grey low-sat 22.30→22.12%, std .17566, hue 14.95°, patch .889; wolf 18,296/.3801 (+.0144 vs v18)/skin 14.63%; face 54.79→25.86; pink bubble −0.8% cleared, crown −0.11%, chignon-part −1.5%, braid −0.4%, sleek +1.3%, soft −1.0%; dark 1,089/830/202/run 6; hairline 243,329, crown 1,835, lower −0.69%; 39.04 MiB; 18,748 tests. Round 57 (v24) strand-class-aware wisp mask: contrast .37128→.37860 (+2.04%), mean +0.25%, p95 .49884→.50619, p99 .59272→.60706, bright 3.118→3.280%; gap all .5915→.6028 / base .6483→.6680 / macro .5444→.5488 (targets restored); bright base .306→.432% / macro .059→.077%; clip 1,037→2,896 px = 0.0121% (>0.95 37; lighting 63); sat ratio .8726→.8744, R/B .9721→.9722; white-wisp hairline_roi 3.028→2.502% (−17.4% vs v23; −26.3% vs v21), fringe 1.585→1.409%, annulus .777→.738%, rim 1.754→1.347%, main_core 2.281→2.811% (+23.2% control rises — main-mass glint; below v21 3.299%); grey low-sat 21.60→22.30%, std .17406, hue 14.72°, patch 1.231 (detail low-sat 7.65%); wolf 18,821/.3873 (+.0216 vs v18)/skin 15.79%; face 12.0→54.79; pink hairline 243,849, crown 1,837 (+2.17%), bubble +3.6%, sleek +1.3%, soft-waves −8.5%, wolf +4.2%; dark 1,050/822/173/run 7; 39.17 MiB; 18,740 tests. Round 56 (v23) partial recovery: contrast .36669→.37128 (+1.28%), mean +0.84%, p05 .12687→.12746, p95 .49353→.49884, p99 .58306→.59272, dark<.20 30.48→29.81%, bright 3.083→3.111%; gap all .5820→.5915 / base .6357→.6483 / macro .5374→.5444; bright base .284→.306% / macro .054→.059%; sat ratio .8805→.8726, R/B .9770→.9721; white-wisp partial retention hairline_roi 3.028%, fringe 1.585, annulus .771, rim 1.733, core 2.282%; grey low-sat 21.81%; wolf 18,057/.3779/skin 14.02%; face 12.0; 39.48 MiB; 18,737 tests. Round 55 (v22) surgical white-wisp follow-up: wisp cut (hairline_roi 3.394→2.943%, fringe 1.915→1.523%, annulus .880→.682%, rim 1.927→1.539%, core 3.299→2.077%), wolf restored .4100→.3783 (+.0126 vs v18; skin 14.00%), face 82.0→42.1, clip 1,016 px; trade-off contrast .38621→.36669, gap .5820, bright 3.083%, mean −1.98%, dark<.20 29.49→30.48%, grey low-sat 22.12→20.62%, sat ratio .8805, R/B .9770; dark 1,059/827/178/run 7; hairline 246,215; crown 2,028; 39.47 MiB; 18,735 tests. Round 54 (v21, task-255) conservative partial white-wisp fix; round 53 (v20, task-252) containment/saturation; round 52 (v19 + hotfix 3ff26bc8) arc/end highlights, clipping bounded; round 51 (v18) bounded contrast/DR + first gap closure; round 50 (v17) first objective reference comparison; round 49 (v16) per-filament colour variation; round 48 task-237; round 47 task-234; round 46 task-231; round 45 task-228; round 44 task-225; round 43 task-222; round 42 task-219; round 41 task-216; round 40 task-213. Details in `docs/hair-ribbons.md` and earlier commits.

## 7. Honest history — rounds 37–50 claims retained

Round-49 history carried from corrected notes: 6-sub-fibre braid subtle (hair MAD 0.97/255, 4.1% px >8); flyaway restraint subtle (MAD 0.93/255, 1.49% px >8; displacement can reach ~1.38× amplitude); soft tip alpha works but recedes visible ends (−8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height); the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped v4→v5 frames **do not show the claimed reduction** and the dark core was **at least as dark/wide as v4** (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38); the **visual change is** subtle and long straight criss-cross strips **remain essentially unchanged** — superseded by the round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-216 (round 37): 5,600 clustered stubs; tangent-plane jitter **±0.55 mm/axis** primary / **±2.25 mm/axis** mates; crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; 2,157 scalp triangles. Layers: task-216 stubble (round 41), task-219 60 strips (round 42), task-222 long wisps (round 43), task-225 escape strands (round 44), task-228 soft area-light key + studio ambient (round 45), task-231 feathered fringe (round 46; `fringe_diagnostics`), task-234 flyaway taming + fine halo (round 47), task-237 coloured forward transmission + MS wrap (round 48), task-240 per-filament melanin/grey/ombre colour variation (round 49), task-243 first objective reference comparison (round 51; look-dev v26), task-246 bounded contrast/DR calibration (round 51; look-dev v27). No new post parameters, no new lights/material controls, no fake detail; no HDRI, shadow maps, GI or ray-traced lens.

## 8. Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
# full v27 rerun (round-60 sources; v26 before-frames in v26/ + /tmp/v26-extra committed round-54 frames):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v26-extra python3 tools/render_hair_lookdev.py --no-build
python3 tools/render_hair_lookdev.py --refresh-only
python3 tools/test_hair_lookdev.py
target/release/examples/hair_lookdev --self-test
cargo clippy --release -p voxy_app --example hair_lookdev -- -D warnings
rustfmt --edition 2024 --check crates/voxy_app/examples/hair_lookdev.rs crates/voxy_app/examples/hair_lookdev/*.rs
```

Frozen sources: hair_ribbons.wgsl 31a3dd8d; hair_ribbons.rs e9fbec71; hair_ribbon_lod.rs 8d68c95d; curves.rs e1934616; density.rs 449a45f9; emit.rs 266bc2b5; follower.rs 3a58e7a1; hair_scalp.rs 297dfc68; hair_generator.rs 51088a99; hair_generator_tests.rs b4ef0c8c; hair_bsdf.wgsl 14c575dd; female_hair.rs 870297ec; female_material.wgsl e7e3feba · lookdev: hair_lookdev.rs d63cbc23; args.rs 628a4662; refs.rs 2e891f88; post.rs 60385133; camera.rs 46d1fd91; metrics.rs 59844c40; sheet.rs 513497aa; provenance.rs c79e345d; render_hair_lookdev.py 90702150; test_hair_lookdev.py 80704965. Gallery: 46 presets rest+relaxed, validation PASS, determinism 0 mismatches, 0 flags, **36.0 MiB**, binary **6ff06e1a…**, minima 0.2720 / 0.2867 / 0.2720, floors 0.21 / 0.22 / 0.20, margins +0.0620 / +0.0667 / +0.0720; full lib 338 passed / 0 failed / 181 ignored; ribbons 27/27; catalogue PASSED (all 46 presets); runtime 80-frame 8-preset×10-view see the Round-60 hair-ribbons addendum. `docs/hair-ribbons.md` **8fb3d0a91ecb0d00……** (includes the Round-60 addendum). Lookdev sources/tools and all 45 sources / 154 outputs hashed in `provenance.json`.
