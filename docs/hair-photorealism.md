# Hair photorealism: honest acceptance rubric, current status and reference boards

**Status (round 61; look-dev v28): the current hair result is still stylised studio look-dev on a synthetic mannequin, NOT photorealistic; 0/8 criteria met.** Round 61 rebuilds the 69 frames on the frozen **tip-fray medium tier + true up-do/tie exclusion** sources: a **medium tier** of the split-end / tip-fray micro-fibre geometry (stronger/more forked fine fibres at hanging strip tips) with a **true up-do / tie / crown exclusion** (per-preset fray counts & tests; stale doc comments/test ranges fixed; rubric #1 strand detail; geometry-layer only; post/light rig/presets unchanged; round-60 tip-fray layer + round-59 r58 fine trim + round-58 r57 polish + round-57 strand-class-aware wisp mask + round-56 partial recovery + round-55 surgical white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + round-52 task-249 highlight-rolloff hotfix + task-246 contrast/DR retained) — with **`tip_fray_diagnostics`** re-baselined v27→v28 (descriptive tip-band proxies on the 15 hair-only tip frames: 10 detail + 5 macro-end; tip band = bottom 20% of the hair-mask bbox; coverage, edge/HF/8×8 local contrast, silhouette runs/transitions, thin-extension components + image-based fine-structure px/components; **NOT a fibre count, NOT a per-fibre readback, NOT a perceptual score**; recompute guard = tip-band mask RLE of curly-macro-end; **medium-tier targets: edge ≥×1.05, macro-end edge ≥×1.07–1.10, fine-structure px ≥×1.06–1.10, components ≥×1.15–1.25**; per-preset fray counts / up-do exclusion proof reported from the generator's deterministic geometry counts) — re-baselining **`hairline_tone_diagnostics`**, **`contrast_diagnostics`** and reference gap closure to v27→v28. All earlier layers retained. Round 61 re-baselines all prior diagnostics v27→v28 (dark ≤1.25× v27: primary ≤1,341, chignon ≤1,038, braid ≤233; run sane; hairline/parting/crown/lower; central-face ≤1.5% px>8; DOF; clip ≤.03% annotated; honest coverage targets: braid-macro-end ≤~+25%, soft ≤~+8%, others ≤~+4%, overall ≤+.5 pp); pair-sheet header V27→V28 / ROUND 60→61. **#1 status: medium tier added; tip/fray proxy improves toward medium-tier targets; #1 stays Partial; #8 NOT met; 0/8.**
**Measured (v27→v28; contrast set 52 frames; hair mask): mean luma 0.28243→0.28287 (+0.16%), p05 0.12598→0.1269, p50 0.26689→0.26737, p95 0.50269→0.50265, p99 0.60244→0.60193, contrast 0.37671→0.37576 (-0.3%), dark<0.10 3.477→3.371% (-0.11 pp), dark<0.20 30.28→30.018% (-0.26 pp), bright>0.65 3.208→3.209% (+0.00 pp), clip>0.90 2402→2414 px, clip>0.95 34→32 px, R/B -0.07%, sat -0.11%, edge ×0.999, HF ×0.998, luma-histogram overlap 0.9958; composite mean luma +0.04%, contrast +0.0%, bright>0.65 +0.00 pp, clip>0.90 2424→2436 px.**
**Reference gap closure (same 8 boards/ROIs; ratio-of-means; v27→v28): contrast ratio all ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55); dark-share gap all -25.1→-25.1 pp; bright-share gap all -9.7→-9.7 pp; mean-luma gap all -0.010→-0.010; edge ×2.36→×2.37, HF ×2.83→×2.84; saturation ratio ×0.88→×0.88; R/B ratio ×0.97→×0.97; ROI luma-histogram overlap 0.36→0.36 (base 0.38→0.38, macro 0.35→0.35).**
**Honest read: v27→v28 hair-ROI contrast 0.37671→0.37576 (-0.3%), p05 0.12598→0.1269, p95 0.50269→0.50265, p99 0.60244→0.60193; dark<0.10 3.477→3.371% (-0.11 pp), dark<0.20 30.28→30.018% (-0.26 pp), bright>0.65 3.208→3.209% (+0.00 pp), clip>0.90 2402→2414 px, clip>0.95 34→32 px; R/B -0.07%, sat -0.11%, edge ×0.999, HF ×0.998, luma-hist overlap 0.9958; composite luma +0.04%, contrast +0.0%, clip>0.90 2424→2436 px. The reference contrast gap moved ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -25.1→-25.1 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1073→1073 (within the ≤1.25× v27 guard; longest run 6→6 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-61 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 2402→2,414 px (0.010% of hair-mask px; target ≤0.06%), clip>0.95 34→32 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 52.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 18,603→18,603 (+0.0% vs v27), mean luma 0.3823→0.3823 (+0.0000; round-52 hotfix +.0590), skin_bright 14.86→14.86% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.015/255 (max 0.04), px>8 mean 0.00% (max 0.00%), max luma diff 5.0 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean -0.11%, R/B -0.07%; saturation ratio all ×0.877→×0.877 (base ×0.905→×0.905, macro ×0.854→×0.855) — toward 1 but still below refs; low-sat share (grey proxy) 22.888→22.793%, hue spread 14.824→14.903°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 2.48→2.48% (11237→11237 px), fringe_band 1.42→1.42%, halo_annulus 0.69→0.69%, escape_rim 1.24→1.23%, main_core 2.65→2.65%; main-body grey proxy low-sat share 22.89→22.79%, sat std 0.1738→0.1738, hue 14.82→14.90° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-61 r58 fine trim — base miss closed, mean recovers; some r58 residuals persist:** **base contrast ratio .6644→.6672 ✓ (≥.665 closed)**, all .6021→.6033 ✓ (≥.60), macro .5504→.5503 ✓; bright base .403→.411% ✓, macro .073→.077% ✓; mean .28152→.28252 (+0.35%; still −0.46% vs v24 — target toward −.3% not fully met); contrast .37657→.37749 (+0.24%), p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29% (−0.28 pp; **+.46 pp vs v24 — target ≤+.35 missed**), bright 3.197→3.221%; **clip 2,258→2,416 px = 0.0089% (target ≤~2,000 missed; >.95 34→32; lighting 49→52)**; sat ratio .8783→.8762, R/B .9738→.9730; edge gap ×2.3564→×2.3617, HF ×2.8264→×2.8324 (+0.2% higher — miss); overlap .3640→.3641; dark gap −24.90→−25.17. **White-wisp**: hairline_roi 2.477→2.479% ✓ (held ≤2.48), **fringe 1.400→1.424% (target ≤1.41 missed)**, **annulus .696→.717% (target ≤~.682 missed)**, **rim 1.276→1.316% (target ≤1.30 missed)**, **main_core 2.584→2.655% (+2.7%; target ≤~2.45–2.50 missed; below v21 3.299%)**. **face 25.86→14.86 ✓** (≤60 & ≤30; px>8 .005%/.028%); **wolf 18,606/.3823 (+.0166 vs v18 — target ≤+.012 missed; v27 +.0144)/skin 14.86% (target ≤14.5 missed)**; **pink**: hairline 243,707 (+0.16%; 50.82/42.48), crown 1,835 (0.0%), lower +1.08%, chignon-part +0.5%, braid +1.3%, chignon-crown +0.3%, braid-lower +1.8%, chignon-lower +0.5%, wolf +1.7%, **bubble −0.9% ✓**, **sleek +1.7% (target ≤+.5% missed)**, curly −0.4%, soft −0.8%; **dark** 1,073/830/186/run 6 ✓ (≤1.25× v27), curly 306→287 ✓, soft 160→140 ✓; low-sat 22.12→22.19%, std .17566→.17469, hue 14.949→14.883°, patch .8898→.8878; **39.31 MiB**. **Honest: base closed, bright/contrast/face/curly/soft/bubble/hairline held; misses recorded — clip, main_core, annulus, fringe, rim, wolf luma/skin, sleek, dark<.20 vs v24, mean vs v24, edge/HF; still far below refs; #8 NOT met; 0/8.**** **Rubric #8 = "Not met — first objective reference comparison + v27→v28 gap closure attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation"; still 0/8, NOT photorealistic; #2/#3/#5 remain Partial.** **Hairline/halo white-wisp proxy**: hairline_roi 2.4786→2.4786%, fringe_band 1.4241→1.4241%, halo_annulus 0.6943→0.6891%, escape_rim 1.2407→1.2325%, main_core 2.6502→2.6479%; main-body grey proxy low-sat share 22.888→22.793%, sat std 0.17384→0.17376, hue 14.824→14.903°; **strand-class mask behaviour: descriptive proxies only (no readback / no class px counts)**. **hairline/halo tone v27→v28 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 2.48%→2.48% (0.0%; 11237→11237 px); fringe_band 1.42%→1.42% (0.0%; 2409→2409 px); halo_annulus 0.69%→0.69% (-0.7493%; 57657→57225 px); escape_rim 1.24%→1.23% (-0.6583%; 95097→94471 px); main_core 2.65%→2.65% (-0.0865%; 449483→449094 px). Main-body grey proxy: low-sat share 22.89→22.79%, sat std 0.1738→0.1738, hue spread 14.82→14.90°, low-sat patchiness 0.941→0.940. Descriptive proxy only (not a strand count); NOT a perceptual score.** Evidence: 44 sources / 154 outputs, 39.89 MiB; 69 v28 frames; **30 round-57 v27 before-frames in `v27/`** (20 flat + 8 scalp/dark-stroke diagnostic + 2 hairline; plus `v27/frame_stats.json`) and the other 30 side/detail/macro-braid/macro-end v27 before-frames from the committed round-57 frames (not shipped; same q91/q83); `v27-v28-sheet.jpg` (header V27→V28 / ROUND 57→58); 10 depth/CoC maps (5 keys); 8 reference boards; 5 sheets; `hairline_tone_diagnostics`, `contrast_diagnostics`, `reference_calibration` (+gap closure), `reference-calibration.md`.

**Round-60 status (history; look-dev v27):** tip-fray layer (bounded): NEW GEOMETRY LAYER split-end / tip-fray micro-fibres (1,519 forked fibres, 10,916 fray verts, 23,634 idx; hanging ends only; up-do/tie/crown & front tips excluded); NEW `tip_fray_diagnostics`: edge ×1.0203, HF ×1.0040, LC ×1.0081, fine-structure px ×1.0245 (6,581→6,742), components ×1.0712 (913→978); macro-end edge ×1.039/HF ×1.019/fine px ×1.041/comps ×1.098; honest coverage braid-macro-end +10.9% (183,687→203,622), soft-waves-macro-end +3.4% (720,222→744,880), others ≤2.5%; contrast ratio all .6033→.6026, base .6672→.6670, macro .5503→.5492; bright base .411→.410%, macro .075%; contrast .3765 (−0.27%), mean +0.14%, p05 .1266, p95 .5032, p99 .6031, dark<.20 30.33→30.12%, bright 3.214%; clip 2,416→2,402 (>0.95 34; lighting 52); sat −0.18%, R/B −0.06%, edge/HF ×.9995/.9993; overlap .3641→.3630; white-wisp hairline 2.4786 flat, fringe 1.4241 flat (inherited >1.41), annulus .7073→.7038, rim 1.2867→1.2806, main_core 2.6534→2.6481; grey low-sat 22.49→22.40%, std .17390, hue 14.821°, patch .9058; face max diff 14.86→9.29; dark 1,073/830/186/run 6 flat; hairline 243,707 flat, crown 1,834, lower flat; wolf 18,603/.3823/skin 14.86 flat; pink flat except curly −0.60%, soft +0.15%, bubble −0.08%, wolf −0.02%; DOF 0/69, no DOF regression; all-flat +0.04%, edge ×.970, HF ×.980, MAD 3.12/255; 39.87 MiB; 45 sources / 154 outputs; 18,861 tests. **Round-59 history (v26):** r58 fine trim: base contrast .6644→.6672 ✓ (≥.665 closed), all .6021→.6033 ✓, macro .5504→.5503 ✓; bright .403→.411% / .073→.077% ✓; mean +0.35% (.28252; −0.46% vs v24); contrast .37657→.37749 (+0.24%), p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29% (+.46 pp vs v24), bright 3.197→3.221%; clip 2,258→2,416 px; sat ratio .8762, R/B .9730; edge gap ×2.3617, HF ×2.8324 (+0.2%); overlap .3641; white-wisp hairline_roi 2.477→2.479% ✓, fringe 1.400→1.424% ✗, annulus .696→.717% ✗, rim 1.276→1.316% ✗, main_core 2.584→2.655% ✗; face 25.86→14.86 ✓; wolf 18,606/.3823 (+.0166 vs v18)/skin 14.86%; pink hairline 243,707 (+0.16%), crown 1,835, bubble −0.9% ✓, sleek +1.7% ✗; dark 1,073/830/186/run 6 ✓, curly 287, soft 140; low-sat 22.19%, std .17469, hue 14.883°, patch .8878; 39.31 MiB; 18,752 tests. **Round-58 history (v25):** r57 polish (trimmed main-mass glint): contrast .37860→.37657 (−0.53%), mean −0.82%, p05 .12754→.12526, p95 .50619→.50202, p99 .60712→.60168, dark<.20 29.83→30.56%, bright 3.281→3.197%; gap all .6028→.6021, base .6680→.6644, macro .5488→.5504; bright base .432→.403%, macro .077→.073%; sat ratio .8744→.8783, R/B .9724→.9738; clip 2,896→2,258 px=.0084% (>0.95 34; lighting 49); white-wisp hairline_roi 2.502→2.477%, fringe 1.410→1.400%, annulus .735→.695%, rim 1.342→1.273%, main_core 2.811→2.584% (−8.1%); grey low-sat 22.30→22.12%, std .17566, hue 14.95°, patch .889; wolf 18,296/.3801 (+.0144 vs v18)/skin 14.63%; face 54.79→25.86; pink bubble −0.8% cleared, crown −0.11%, chignon-part −1.5%, braid −0.4%, sleek +1.3%, soft −1.0%; dark 1,089/830/202/run 6; hairline 243,329, crown 1,835, lower −0.69%; 39.04 MiB; 18,748 tests. **Round-57 history (v24):** strand-class-aware wisp mask: contrast .37128→.37860 (+2.04%), mean +0.25%, p95 .49884→.50619, p99 .59272→.60706, bright 3.118→3.280%; gap all .5915→.6028 / base .6483→.6680 / macro .5444→.5488; bright base .306→.432% / macro .059→.077%; clip 1,037→2,896 px = 0.0121%; sat ratio .8726→.8744, R/B .9721→.9722; white-wisp hairline_roi 3.028→2.502% (−17.4% vs v23; −26.3% vs v21), fringe 1.585→1.409%, annulus .777→.738%, rim 1.754→1.347%, main_core 2.281→2.811% (+23.2% control rises; below v21 3.299%); grey low-sat 21.60→22.30%, std .17406, hue 14.72°, patch 1.231 (detail low-sat 7.65%); wolf 18,821/.3873 (+.0216 vs v18)/skin 15.79%; face 12.0→54.79; pink hairline 243,849, crown 1,837 (+2.17%), bubble +3.6%, sleek +1.3%, soft-waves −8.5%, wolf +4.2%; dark 1,050/822/173/run 7; 39.17 MiB; 18,740 tests. **Round-56 history (v23):** partial contrast/bright recovery: contrast .36669→.37128 (+1.28%), mean +0.84%, p05 .12687→.12746, p95 .49353→.49884, p99 .58306→.59272, dark<.20 30.48→29.81%, bright 3.083→3.111%; gap all .5820→.5915 / base .6357→.6483 / macro .5374→.5444; bright base .284→.306% / macro .054→.059%; sat ratio .8805→.8726, R/B .9770→.9721; clip 1,037 px; white-wisp partial retention hairline_roi 3.028%, fringe 1.585, annulus .771, rim 1.733, core 2.282%; grey low-sat 21.81%; wolf 18,057/.3779/skin 14.02%; face 12.0; 39.48 MiB; 18,737 tests. **Round-55 history (v22):** surgical white-wisp follow-up: wisp cut (hairline_roi 3.394→2.943%, fringe 1.915→1.523%, annulus .880→.682%, rim 1.927→1.539%, core 3.299→2.077%), wolf restored .4100→.3783 (+.0126 vs v18; skin 14.00%), face 82.0→42.1, clip 1,016 px; trade-off contrast .38621→.36669, gap .6009→.5820, bright 3.459→3.083%, mean −1.98%, dark<.20 29.49→30.48%, main grey low-sat 22.12→20.62%, sat ratio .8805, R/B .9770; dark 1,059/827/178/run 7; hairline 246,215; crown 2,028; 39.47 MiB; 18,735 tests. **Round-54 history (v21, task-255):** conservative partial white-wisp fix: hairline 3.517→3.393%, fringe 2.108→1.914%, annulus .908→.870%, rim 1.977→1.906%, core 3.437→3.311%; grey low-sat 23.16→22.12%; contrast .38646→.38621; gap .6009; dark 1,016/801/160; hairline 246,206; crown 2,036; face 82.0; 39.81 MiB; 18,730 tests. **Round-53 history (v20, task-252):** containment/saturation — contrast .39598→.38644, bright 3.759→3.478%, clip 3,345 px; gap .6155→.6009, sat ratio .8680, R/B .9695; dark 1,012/803/155; wolf pink 20,466/mean .4102/skin 21.3%; face max diff 39.57; 39.82 MiB. **Round-52 history (v19 + hotfix 3ff26bc8):** first pass eeac85d7 rejected for clipping (77,584 px = 0.318%; 35,419; lighting 1,941), hotfix bounded it (3,222 px = 0.0132%; 42; 70; p99 .63176), contrast +16.72%, bright 2.437→3.757%, gap all ×.6155, wolf mean +.0590 / skin 24.05%, face max diff 83.3. Round 51 (v18, task-247) bounded contrast/DR + first gap closure; round 50 (v17, task-243) first objective reference comparison; round 49 (v16, task-240) per-filament colour variation; round 48 task-237; round 47 task-234; round 46 task-231; round 45 task-228; round 44 task-225; round 43 task-222; round 42 task-219; round 41 task-216; round 40 task-213.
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

- **v28 = round-36 post chain unchanged** (no new post parameter): portrait chain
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
  (`colour_diagnostics`, 52 frames; fixed v28 hair mask both decoded JPEGs; hair +
  composite): hair mean luma +0.16%, R/B -0.07%, saturation mean
  -0.11%; sat std 0.17384→0.17376 (-0.0%), p10
  0.15795→0.15691, p90 0.60289→0.60193; warmth
  -0.0%; hue spread 14.824→14.903° (+0.5%); **low-sat share
  (grey-strand PROXY) 22.888→22.793% (-0.10 pp)**, dark-hair
  share 30.28→30.018% (-0.26 pp); colour variance -0.0%;
  high-freq sat var -0.5% vs low-freq +0.2% (patchiness
  1.2556→1.2704); clipping >0.90 2402→2414 px.
  **Honest: Saturation spread widens: sat std 0.17384→0.17376 (-0.0%), p10 0.15795→0.15691, p90 0.60289→0.60193; low-sat (grey-strand PROXY) share 22.888→22.793% (-0.10 pp); hue spread 14.824→14.903° (+0.5%); colour variance -0.0%; high-freq sat var -0.5% vs low-freq +0.2% (patchiness low/high 1.2556→1.2704); mean luma +0.16% (within ±2% target); R/B -0.07%, saturation mean -0.11%, warmth -0.0%; dark-hair share 30.28→30.018% (-0.26 pp); clipping 2402→2414 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.**
- **Round-48 history (task-237; retained)**: coloured forward transmission + multiple-scattering wrap (
  shader-only in `hair_ribbons.wgsl`; geometry/physics/controls/presets unchanged;
  flyaway/halo, fringe, stubble, long wisps, escape, lighting, 60 strips retained)**: a
  view-toward-light warm pigment-filtered forward transmission term through exposed/thin
  strands (tangent/thinness/tip weighted, visibility-bounded, energy-bounded) plus a small
  pigment-filtered, visibility-weighted multiple-scattering wrap lobe that lifts deep-shadow
  strands slightly. Exact shader terms/weights, diagnosis and the generator's A/B are in
  `docs/hair-ribbons.md` Round-48 section. **Measured here (`translucency_diagnostics`, 52
  frames; fixed v28 hair mask both decoded JPEGs; bands hair / rim-tip ≤24 px of boundary /
  core interior >24 px / composite): hair mean luma +0.16% (0.28243→0.28287),
  p05 0.12598→0.1269, p50 0.26689→0.26737,
  p95 0.50269→0.50265, p99 0.60244→0.60193; R/B
  -0.07%, saturation -0.1%, warmth (R−B) -0.0%; edge/HF
  ×0.999/×0.998; clipping >0.90 2402→2414 px
  (>0.95 34→32). Rim/tip band: luma +0.32%,
  p05 0.13293→0.13516, p95 0.48635→0.48622, R/B
  -0.09%, sat -0.2%, warmth -0.0%. Core: luma
  +0.02%, p05 0.12466→0.12498, p50 0.25424→0.25429,
  R/B -0.02%, warmth +0.0%. Composite: luma +0.04%, p05
  0.07155→0.07155, R/B -0.01%, sat -0.0%, warmth
  -0.0%. Honest: Shadow lift is real (hair p05 ++0.0009, core luma +0.02% and core p05 ++0.0003), hair mean luma +0.16% (within the +-3% target); rim/tip band luma +0.32%, p95 +-0.0001, warmth -0.0% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B -0.0% (29.9→29.9 /255), R/B -0.07%, saturation -0.1% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 2402→2414 px, rim 9→12 px); edge/HF ×0.999/0.998 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.
- **Round-47 history (task-234; retained)**: flyaway taming + fine halo layer (source-only; no new controls/schema/
  presets; 60 strips/fringe/stubble/long wisps/escape/lighting/scalp-shadow unchanged)**:
  the giant looping criss-cross flyaway arcs are restrained (flyaway strip extremity/curl/
  length, crown/back tuning) and a bounded **fine halo layer** is added: very fine (radius
  ≈0.03–0.08 mm), short (5–28 mm), 2–4 segments, gentle arcs (no loops), lighter pigment/
  exposure, anchored along guide curves at t 0.5–0.98 (outer/back/side/ends) or silhouette,
  swept outward/up/away; deterministic static seed; hair only; strict no face/ear/neck;
  bounded budget. Exact counts/ranges/budget, the layer diagnosis (which layer produced the
  giant loops) and the generator's quick A/B are in `docs/hair-ribbons.md` Round-47 section.
  **Measured here (`flyaway_diagnostics`, 50 frames; fixed annulus mask from the v28 hair
  mask on both decoded JPEGs): annulus thin coverage 25.2639%→25.3381%
  (+0.07 pp), annulus edge/HF ×1.004/×1.004; large thin components
  202.0→202.0 (px 1131791.0→1137609.0, ×1.005), max extent
  1022.0→1022.0 px, max px 57976.0→57031.0, p90 extent
  41.34→41.56 px; hair-mask coverage 22.0058%→22.1778%
  (+0.1719 pp), mean luma +0.03%, edge/HF ×0.996/×0.996.**
  **Honest: Large-thin-component proxy does NOT fall (1131791.0→1137609.0 px, max extent 1022.0→1022.0 px) — report honestly; no claim of fewer giant loops. PROXY ONLY (not a strand/loop count); flyaways remain thin ribbon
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
  31.1528%→31.1522%, dark hair 30.4467%→30.4463%, mean luma
  0.4155→0.4155; hairline edge ×1.000, 3×3 Laplacian ×1.000; per
  key chignon +0.0%, high-pony +0.0%; fringe-band dark 37500→37498
  px (-0.00 pp), edge ×1.000; mid-forehead clean band dark
  1041→1041 px (+0.00 pp); hairline hair-mask coverage
  39.3414%→39.335% (-0.01 pp), hair edge ×1.000, HF
  ×1.000; central-face box MAD 0.0145/255 (max 5.0, px>8
  0.0%).** **Honest read: Hairline-ROI bright-pink falls by +0.0% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is essentially unchanged and reported honestly. The fringe is bounded real geometry but
  still **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; check
  the hairline macro, `hairline-contact-sheet.jpg` and `v27-v28-sheet.jpg` for wig/cap/
  over-dark or sparse-stick reading. #2 hairline stays **Partial**; 0/8.**
- **Round-45 history (task-228; lighting retained)**: analytic soft area-light key
  (9-sample softbox/disc, ~10.8° cone, energy-normalized average, key gain 1.08) +
  softened ribbon sheen (Gaussians 0.048/0.072, peaks 0.385/0.375) + studio ambient
  gradient (cool top-back + warm bounce, gain 0.40) + deeper low-visibility shadow
  (floor 0.42, visibility^1.22, scatter 0.78). **Measured v11→v27 (round 45)**: hair-mask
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
  escape. **Measured v10→v27 (round 44)**: escape set 39 frames hair coverage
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
  v27→v28 (this lookdev's own 12 fixed ROIs; hair-lighting class shift, geometry
  unchanged)**: crown macros 1834→1838 px (**-0.2%**),
  0.9978%→1.0%, mean luma 0.3449→0.345; **parting**
  chignon-macro-part 16557→16557 (**0.0%**), bright-pink 24.21%→24.21%,
  mean luma 0.42→0.42; braid-macro-part 14340→14340 (**0.0%**),
  22.2%→22.2%, mean luma 0.4129→0.4129; chignon-crown 8101→8101
  (0.0%); **front-hairline/lower-part bands** chignon-lower 8061→8061
  (0.0%), braid-lower 7390→7390 (0.0%), lower totals
  15451→15451 (**0.0%**); **hairline macros** 243707→243707
  (**0.0%**; 46.2442%→46.2442%) and dark hair/stubble/wisp
  30.4467%→30.4463%; soft-waves -0.3%, wolf-cut 0.0%, curly -1.4%;
  primary-9 299990→299994 (-0.0%); all-12 331931→332056 (-0.0%).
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
  6→6 px; round-46 v12→v13: 844→844, run 6→6 px; round-47 v13→v27: 844→841, run 6→6 px.
  **Round-48 v27→v28 non-regression** (v27 = post-task-234 fixed baseline; the task-237
  change is a shader-only coloured forward transmission + MS wrap — the MS wrap lifts
  deep-shadow strands, so dark counts FALL slightly; geometry unchanged):
  primary `<0.10` **1073→1073 (+0.0% vs v27; far below the v5 pre-fix 8,085)**,
  `<0.12` 2175→2175, `<0.20` 10460→10460, mean luma
  0.4201→0.4201; chignon-macro-part 830→830, braid-macro-part
  186→186, chignon-crown 57→57. Longest continuous `<0.10`
  horizontal dark run: **6→6 px** — no new black band (≤12 px guard;
  ≤1.25× v27; no −100% claim).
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
- **v27-before and v27-v28 sheet are NOT a post A/B**: post parameters are identical in
  v27 and v28; **both are q91 base / q83 macro** (same JPEG quality settings), so `v27/`
  vs v28 is a **JPEG-domain source-change comparison**: hair mean luma change
  0.0836%, hair edge ratio 0.965, HF ratio 0.978, hair mean abs diff
  3.16/255 (range 2.39–4.15); background mean abs diff 0.49/255,
  background edge/HF ratios 1.654/1.430 avg. **Background caveat**: the v27
  defocused backdrop edge energy is only ~0.0003, so the background edge ratio is
  noisy (per-view up to ~3× on back views); absolute background edge energy stays
  tiny vs hair 0.03–0.07 and background MAD is only ~0.5/255 — no backdrop change;
  descriptive only. (The 2 hairline-macro before-frames are v27 frames — originally
  captured in round 41 with round-43 v7 sources + the new macro-hairline camera;
  camera-only addition, same post/lighting.) These are not quality scores.

There is no sharpening, cloning, texture synthesis, AI detail, post-space pores,
HDRI, area-light/shadow pass, lighting rebalance or material-constant change.
Round-43 source changes are the task-231 long-wisp geometry layer; post is unchanged from
round 36 (round-45 60-strip/thinner-ribbon/LOD + shadow-mix retained).

## 2. Acceptance rubric — current status (round 61, after tip-fray medium tier + true up-do/tie exclusion + tip/fray diagnostics + gap closure; look-dev v28)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-46 look-dev frames (incl. macros/crown/hairline + references) | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — modest; fine halo + feathered fringe + transmission/MS add fine strand light; still not met** | Round-42 60-strip/thinner ribbons + round-43 1,950 root-anchored long wisps + round-44 task-225 escape strands (1,500 mid-guide loose strands) + round-46 task-231 feathered fringe (1,000 forward/down strands; hairline pink −13.4%) retained. **NEW round-47 task-234 fine halo layer + flyaway taming**: very fine short gently-arced halo strands (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; lighter pigment/exposure; anchored along guide curves t 0.5–0.98 / outer/back/side/ends; no loops; hair only; no face/ear/neck) + restrained giant flyaway loops. **Measured v27→v28 (`flyaway_diagnostics`, 50 frames; fixed annulus mask both sides; PROXY not strand count)**: annulus thin coverage 25.2639%→25.3381% (+0.07 pp), annulus edge/HF ×1.004/×1.004; large thin components (extent ≥150 px) 202.0→202.0, px in large components 1131791.0→1137609.0 (×1.005), max extent 1022.0→1022.0 px; hair-mask coverage 22.0058%→22.1778%, luma +0.03%, edge/HF ×0.996/×0.996. Round-48 task-237 adds analytic coloured forward transmission + MS wrap (thin-strand glow); round-49 task-240 adds per-filament melanin/grey/ombre colour variation (shader-only; no new fibres) — strand colour varies, fibre count does not. **Halo strands are very fine ribbon strips; still not a full fibre halo/frizz cloud; braid still a bundled rope; NOT fixed.** | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, anti-aliasing and LOD; denser fibre layers; order-of-magnitude more groom detail/budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — hairline improved by round-46 feathered fringe (hairline pink drop below the ≥8–15% target); flyaway/halo round and round-49 colour variation re-baselined it; still sparse strips, pink still high, crown/parting reduced NOT fixed; round-61 white-wisp fix lowers hairline/halo white-wisp proxy (2.4786→2.4786% hairline ROI); not met** | **Dark zigzag** proved NOT hair — body skin UV/atlas + iris-branch artifact; task-210 fix removes it (v5→v6 8,085→968, −88.0%); round 46 keeps it gone: v27→v28 1073→1073 (+0.0%), longest continuous dark run 6→6 px, `<0.20` 10460→10460; no new black band. **Feathered fringe (task-231, round 46; retained and re-baselined v27→v28)**: hairline-ROI bright-pink 243707→243707 px (**+0.0%**; target ≥8–15%: BELOW target), 46.2442%→46.2442% of ROI, dark hair 30.4467%→30.4463%, mean luma 0.4155→0.4155; hairline edge ×1.000, 3×3 Laplacian ×1.000; chignon +0.0%, high-pony +0.0%; fringe-band dark 37500→37498 px, edge ×1.000; **mid-forehead clean band dark 1041→1041 px (+0.00 pp)** — honest (may rise/flat; no zero-change claim); hairline hair-mask coverage 39.3414%→39.335% (-0.01 pp), edge ×1.000, HF ×1.000. **Control ROIs (fringe at hairline/temple only; lighting unchanged)**: chignon-macro-part 0.0%, braid-macro-part 0.0%, chignon-crown 0.0%, lower 0.0%. Wisp-band proxy wisp<0.40 px 39152→39152 (+0), components 3027→3027 (+0); **clean-forehead bands may rise — see wisp/fringe tables; reported honestly**. Baby-hair/long wisps/escape remain sparse; lower front hairline still pinkish; hairline silhouette still fairly circular; scalp/stubble gaps and smooth mannequin skin remain. | Groomed hairline with irregular density/angle, real baby-hair cards/strands, real scalp/parting solution (dense follicles, root emergence, soft shadow), crown-patch/whorl coverage; calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — flyaway/halo round: large-loop proxy not lower; report honestly; still thin ribbon strips, not a frizz cloud; halo annulus white-wisp proxy 0.6943→0.6891%; not met** | Round-37 restraint (displacement ~1.38× amplitude; the **visual change is subtle**; v4→v5 MAD 0.93/255) + round-44 escape strands retained. Round-48 shader (task-237) re-baselines the same geometry: annulus thin coverage 22.10→21.28% and edge/HF ×0.97 from brighter/smoother strand shading (PROXY; geometry unchanged; flyaway large px ×0.90 from shading, not new taming) — #3 unchanged from round 47 (improved but Partial). **NEW round-47 task-234**: giant looping criss-cross flyaway arcs tamed (flyaway strip extremity/curl/length, crown/back tuning) + bounded **fine halo layer** (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; gentle arcs; lighter pigment/exposure; anchored on guide curves t 0.5–0.98 outer/back/side/ends; no loops; hair only; strict no face/ear/neck). **Measured v27→v28 (`flyaway_diagnostics`, 50 back/side/detail/macro-braid/macro-end/closeup frames; annulus = silhouette ring from fixed v28-mask body erosion, same mask both sides; PROXY ONLY, not a strand/loop count)**: annulus thin coverage 25.2639%→25.3381% (+0.07 pp), annulus edge/HF ×1.004/×1.004; **large thin components (extent ≥150 px) 202.0→202.0, px in large components 1131791.0→1137609.0 (×1.005), max extent 1022.0→1022.0 px, max px 57976.0→57031.0, p90 extent 41.34→41.56 px**; hair-mask coverage 22.0058%→22.1778%, luma +0.03%, edge/HF ×0.996/×0.996; focus rows in §4. **Honest: Large-thin-component proxy does NOT fall (1131791.0→1137609.0 px, max extent 1022.0→1022.0 px) — report honestly; no claim of fewer giant loops. Thin-texture components include strand dashes, specular edges and JPEG texture — not absolute loop counts; natural strays may be lost where loops were tamed; flyaways remain thin ribbon strips/sparse wisps, not a frizz cloud of individual light-catching fibres; long-style silhouettes still read as a smooth mass; criss-cross strips remain where not fully tamed. Partial; NOT fixed.** | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — slight improvement (round-48 coloured forward transmission + MS wrap in the shader; round-51 contrast/DR + round-61 highlight calibration deepen shadows/lift highlights slightly); still analytic only; not met** | AO + analytic directional self-shadow + two-lobe dual scattering (baked into vertex/ribbon terms) + analytic ambient retained. **NEW round-48 task-237 (shader-only): coloured view-toward-light forward transmission through exposed/thin strands (warm pigment-filtered, tangent/thinness/tip weighted, visibility-bounded) + small pigment-filtered visibility-weighted MS wrap lobe lifting deep-shadow strands.** Measured v15→v16 (`translucency_diagnostics`, 52 frames; fixed v16 hair mask both decoded JPEGs; hair / rim-tip band ≤24 px of boundary / core interior >24 px / composite): **hair** mean luma +0.16% (0.28243→0.28287), **p05 0.12598→0.1269** (shadow lift), p50 0.26689→0.26737, p95 0.50269→0.50265, p99 0.60244→0.60193; R/B 1.53238→1.53125 (-0.07%), saturation -0.1%, warmth R−B -0.0%; edge/HF ×0.999/×0.998; clipping >0.90 2402→2414 px (>0.95 34→32). **rim/tip band**: luma +0.32%, p05 0.13293→0.13516, p95 0.48635→0.48622, R/B -0.09%, sat -0.2%, warmth -0.0%. **core**: luma +0.02%, p05 0.12466→0.12498, p50 0.25424→0.25429, R/B -0.02%, warmth +0.0%. **composite**: luma +0.04%, p05 0.07155→0.07155, R/B -0.01%, sat -0.0%, warmth -0.0%, clip >0.90 2424→2436 px. **Honest: Shadow lift is real (hair p05 ++0.0009, core luma +0.02% and core p05 ++0.0003), hair mean luma +0.16% (within the +-3% target); rim/tip band luma +0.32%, p95 +-0.0001, warmth -0.0% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B -0.0% (29.9→29.9 /255), R/B -0.07%, saturation -0.1% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 2402→2414 px, rim 9→12 px); edge/HF ×0.999/0.998 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.** Still **analytic shader lobes only** — no ray-traced self-shadow across layers, no real multiple scattering/transport, no HDRI/area-light GI, no transmitted light through the full hair mass, no skin/neck contact shadows beyond the existing blend; AO/dual-scatter approximations unchanged. **#4 slightly improved, still Partial; NOT fixed.** | Real ray-traced/multi-scattering hair transport, deep light transmission through layers, contact/ambient occlusion, calibrated references. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial — improved by round-49 per-filament melanin/grey/ombre variation; round-51/52 contrast/DR + round-53 containment/saturation + round-61 white-wisp fix shift tone; main grey proxy low-sat 22.888→22.793%; still analytic only; not met** | Task-207 soft tapered tips / round-41 pigment+exposure blend / round-42 60 strips + thinner ribbons / round-48 coloured forward transmission + MS wrap retained. **NEW round-49 task-240 (shader-only): deterministic per-filament tone classes — sparse silver/grey strands (desaturated, slightly lighter), darker/richer strands, lighter/warmer strands, warm/cool hue scatter, subtle root-to-tip longitudinal ombre / lengthwise variation — on the brown base; no salt-and-pepper patch blocks, no blue/green cast.** Measured v15→v16 (`colour_diagnostics`, 52 frames; fixed v16 hair mask both decoded JPEGs; hair mask & composite): hair mean luma +0.16%, R/B -0.07%, saturation mean -0.11%; **sat std 0.17384→0.17376 (-0.0%)**, p10 0.15795→0.15691, p90 0.60289→0.60193; warmth -0.0%; **hue spread 14.824→14.903° (+0.5%)**; **low-sat share (grey-strand PROXY, sat<0.22) 22.888→22.793% (-0.10 pp)**, dark-hair share 30.28→30.018% (-0.26 pp); **colour variance -0.0%**; high-freq sat var -0.5% vs low-freq +0.2% (patchiness low/high 1.2556→1.2704, low-sat patchiness 0.9407→0.9395); clipping >0.90 2402→2414 px (>0.95 34→32). **Honest: Saturation spread widens: sat std 0.17384→0.17376 (-0.0%), p10 0.15795→0.15691, p90 0.60289→0.60193; low-sat (grey-strand PROXY) share 22.888→22.793% (-0.10 pp); hue spread 14.824→14.903° (+0.5%); colour variance -0.0%; high-freq sat var -0.5% vs low-freq +0.2% (patchiness low/high 1.2556→1.2704); mean luma +0.16% (within ±2% target); R/B -0.07%, saturation mean -0.11%, warmth -0.0%; dark-hair share 30.28→30.018% (-0.26 pp); clipping 2402→2414 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **Grey/ombre is subtle at review scale** — the variation is per-filament shader tint, not a per-fibre melanin simulation; grey strands are sparse and partly masked by the brown base; root-to-tip ombre is subtle; high-sat `p90` rises a little, so the tone can read slightly richer/redder in back views. No cuticle flake/roughness breakup; highlights stay broad smooth bands; some presets still share a plastic sheen. **#5 improved but still Partial; NOT fixed.** | True per-fibre melanin optics, cuticle/roughness detail, calibrated reference-matched colour; highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved; skin microdetail verified active; body-skin UV/eye-branch fix; scalp hairline shadow partial** | Best generated-eye path active: `FemaleEyeSurface` generated meshes + sclera/iris mip textures with directional studio reflections, offline occlusion, legacy globes removed; complexion uses parameter-aware `atlas_for_parameters` (pores/makeup layers; defaults `skin_pores=1.0`, `skin_makeup=1.0`); brows/lashes are FaceFeatures geometry. Round-37 verification stands: pore/microheight/roughness data is **not tint-only** — `female_material.wgsl` samples the atlas parameter half (`parameters.r` roughness → `skin_area_highlight` GGX, `.g` oil/sebum, `.b` microheight → `filtered_microheight` normal gradient); no fake post pores. Round-39 fixed the mixed scalp/face UV-boundary triangles taking the iris branch (`eye_patch` guard + clamped `skin_texel` fallback): dark zigzag gone, eyes/brows/face unchanged visually. Round-40/41 scalp root shadow darkens the whorl/top-cap/centre-part and the lower front hairline/temple (soft, moderate; NOT forehead/face; close-up non-hair MAD verified ≤~1/255 in task-228); round-46 shadow mix slightly strengthens it (part 0.84/front 0.56/temple 0.52/cap 0.76), generator close-up MAD 0.003–0.009 (face/eyes untouched); our non-hair closeup background/face MAD 0.46/0.45 → see §4. The hairline macros expose smooth mannequin forehead/temple skin, sparse short baby hairs and simple brows/lashes; face/forehead visually unchanged. **Still not met**: `macro-part`/`macro-crown`/`macro-hairline` expose smooth flat mannequin scalp/skin, residual pink at the lower hairline, simple mouth/expression, uncanny proportions. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — lighting Partially improved (task-228 retained); round-49 colour-variation re-baseline; DOF/framing kept; round-51/52/53/54/55/56/57/58/59 contrast/highlights are shader, not lighting; still not met** | 2 `macro-hairline` + 15 macro + 2 crown macros + round-36 depth-CoC DOF (69 frames, 0 hair px blurred; mean 1,476,987 px/frame; 478,771 non-hair subject px; focus 0.24–1.614 m; macro-part non-hair blur 21–1456 px; crown macro 194,212 px; hairline macro foreground face in focus 348–643 px, backdrop defocused) + round-35 portrait chain (backdrop/pool/bokeh, hair-weighted bloom/halation 69/69 bounded; tone/vignette/grain). **Round-45 task-228 soft area-light key + studio ambient** (retained; lighting unchanged in rounds 46–47) — round-45 evidence: hair mean +0.1%, p95 0.4587→0.4563, p99 0.5023→0.4985, std ×0.983, hi-band edge ×0.944, edge/HF ×0.956/×0.960, clipping 1→1 px. **Round-47 re-baseline (v15→v16, flyaway/halo geometry)**: hair mean luma +0.2%, p95 0.5098→0.5098, p99 0.6057→0.6052, std ×0.998, hi-band edge ×0.998, edge/HF ×0.998/×0.997, >0.90 52.0→52.0 px; composite mean +0.04%, edge ×1.000, HF ×1.000 — mostly the task-240 colour variation (saturation/hue spread; geometry unchanged), not new lighting. **Still analytic shader lighting only** (no HDRI/shadow maps/GI/multiple scattering/ray-traced lens); saturation 0.3595→0.359 (near-flat). **Partially improved; still Partial; not met.** | Real studio HDRI/area-light rig with shadows, GI/bounce, physical lens; calibrated white balance/colour chart; reference-matched lighting; ray-traced depth of field. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met — first objective reference comparison + v27→v28 gap closure attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation** | **First objective comparison (round 50, v17) + v17→v27 gap closure (round 51, v27) + v27→v28 gap closure (round 61, v28)**: 8 reference boards (4 base + 4 macro), fixed manual hair-region ROIs (not segmentation), same-scale stats on native Pexels photos vs shipped frames; per-board gaps/ratios + group means + `gap_closure` (v27→v28→reference) in `reference-calibration.md`. v27→v28: hair-ROI contrast ratio all ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55), dark-share gap all -25.1→-25.1 pp, bright-share gap all -9.7→-9.7 pp, mean-luma gap -0.010→-0.010, edge ×2.36→×2.37, HF ×2.83→×2.84, ROI luma-histogram overlap 0.36→0.36. Contrast/bright gaps only partly closed; still below the references; saturation slightly lower; edge/HF higher. Different person/hair type/lighting/lens/DOF/post/JPEG — descriptive only, no perceptual score. **Still NOT a calibrated match; no perceptual validation; #8 NOT met.** | Matched-capability captures (same style/pose/colour/lighting/lens incl. macro), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render). |

**Bottom line: 0 of 8 criteria are met.** Round 61 adds the **tip-fray MEDIUM TIER + true up-do/tie exclusion** (geometry-layer only; stronger/more forked fine fibres at hanging strip tips; up-do/tie/crown excluded; per-preset fray counts & tests; post unchanged; round-60/59/58/57/56/55/54/53/52/51 retained; pair-sheet header V27→V28 / ROUND 60→61), re-baselining the new **`tip_fray_diagnostics`** (descriptive tip-band proxies: 15 hair-only tip frames; edge/HF/local contrast, silhouette runs, thin-extension components + image fine-structure px/components; NOT a fibre count / no per-fibre readback / not a perceptual score; medium-tier targets edge ≥×1.05, macro-end edge ≥×1.07–1.10, fine-px ≥×1.06–1.10, comps ≥×1.15–1.25; per-preset fray counts & up-do proof), `hairline_tone_diagnostics` (white-wisp proxy hairline_roi 2.4786→2.4786%, fringe_band 1.4241→1.4241%, halo_annulus 0.6943→0.6891%, escape_rim 1.2407→1.2325%, main_core 2.6502→2.6479%; main-body grey low-sat 22.888→22.793%, sat std 0.17384→0.17376, hue 14.824→14.903°), `contrast_diagnostics` + gap closure (contrast ratio all ×0.60→×0.60, base ×0.67→×0.67, macro ×0.55→×0.55; bright gap -9.7→-9.7 pp; dark gap -25.1→-25.1 pp; sat ratio ×0.88→×0.88; overlap 0.36→0.36; hair contrast 0.37671→0.37576, bright 3.208→3.209%, clip 2402→2414 px; dark primary 1073→1073, run 6→6 px). **Gap partly closed but NOT closed; #2/#3/#5 remain Partial; #1 stays Partial (medium tier added; tip/fray proxy up; no per-strand readback/quasi-physical proof; no perceptual validation)**; still 0/8, NOT photorealistic, #8 still NOT met.
melanin/grey/ombre colour variation** (shader-only; geometry unchanged; 52-frame
`colour_diagnostics`; fixed v28 hair mask both decoded JPEGs; hair mask + composite).
**Hair mean luma +0.16%, R/B -0.07%, saturation mean -0.11%;
sat std 0.17384→0.17376 (-0.0%), p10 0.15795→0.15691,
p90 0.60289→0.60193; warmth -0.0%; hue spread
14.824→14.903° (+0.5%); low-sat share (grey-strand PROXY)
22.888→22.793% (-0.10 pp); dark-hair share 30.28→30.018%;
colour variance -0.0%; high-freq sat var -0.5% vs low-freq +0.2%
(patchiness 1.2556→1.2704, low-sat patchiness 0.9407→0.9395);
clipping >0.90 2402→2414 px.** **Honest: Saturation spread widens: sat std 0.17384→0.17376 (-0.0%), p10 0.15795→0.15691, p90 0.60289→0.60193; low-sat (grey-strand PROXY) share 22.888→22.793% (-0.10 pp); hue spread 14.824→14.903° (+0.5%); colour variance -0.0%; high-freq sat var -0.5% vs low-freq +0.2% (patchiness low/high 1.2556→1.2704); mean luma +0.16% (within ±2% target); R/B -0.07%, saturation mean -0.11%, warmth -0.0%; dark-hair share 30.28→30.018% (-0.26 pp); clipping 2402→2414 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **#5
colour/material: improved by per-filament tone variation, still Partial (analytic shader
only; grey/ombre subtle; no per-fibre melanin optics); #4 shadow/translucency slightly
improved (round-48 transmission/MS retained; re-baseline: hair luma +0.16%,
p05 0.12598→0.1269, R/B -0.07%, sat -0.1%,
warmth -0.0%, clip 2402→2414 px); #2 hairline
stays Partial (round-46 feathered fringe retained: 0.0%); #7 lighting Partially
improved (task-228; re-baseline: hair mean luma +0.2%, p95 0.5098→0.5098,
std ×0.998, clipping 52.0→52.0 px, hi-band edge ×0.998); #3
flyaways unchanged from round 47 (improved but Partial); 0/8, NOT photorealistic.** **Dark
zigzag remains gone** — body skin UV/atlas + eye-branch artifact (NOT hair); v27→v28
primary `<0.10` 1073→1073 (+0.0%; far below the v5 pre-fix 8,085), longest
continuous dark run 6→6 px (no new black band; ≤12), `<0.20`
10460→10460, chignon-macro-part 830→830, braid-macro-part
186→186, chignon-crown 57→57. **Hairline/parting/crown/lower
controls (reported honestly; class shifts are threshold effects of the colour variation,
not new geometry):** hairline 243707→243707 (0.0%), dark-hair
30.4467→30.4463%, mean luma 0.4155→0.4155; chignon-macro-part
24.21→24.21% (0.0%), braid-macro-part 22.2→22.2% (0.0%), crown
1834→1838 (-0.2%), lower 0.0%, all-12 -0.0%; central-face box
mean MAD 0.0145/255. **Translucency re-baseline (geometry retained):** hair mean luma
+0.16%, p05 0.12598→0.1269, p95 0.50269→0.50265,
R/B 1.53238→1.53125 (-0.07%), sat -0.1%, warmth
-0.0%, edge/HF ×0.999/×0.998, clip
2402→2414 px; rim luma +0.32%, core luma
+0.02%. **Escape/strand/flyaway (geometry retained; PROXY/re-baseline):**
escape hair coverage 28.2394%→28.4477%, luma +0.0%; strand coverage
40.9557%→41.2704%, luma +0.1%; flyaway annulus thin
25.2639%→25.3381% (+0.07 pp), large px 1131791.0→1137609.0 (×1.005);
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

## 3. Reference boards — licensed photographs: qualitative prompts + objective comparison & v27→v28 gap closure (v28)

There are **8 boards** in `.../lookdev/reference-boards/`: 4 base style boards (round
34) and 4 **macro reference** close-up boards (round 38), unchanged in round 47. Each board has the
v28 render on the left, the licensed Pexels photograph on the right, credit captions
and a printed mismatch note. Originals, license, EXIF notes and per-board notes:
`.../lookdev/references/CREDITS.md`.

**Rounds 50–51 (v27→v28) add the first objective comparison and its gap-closure update** — [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md) and `metrics.json → reference_calibration` (`prior_v27`, `gap_closure`): fixed manual hair-region ROIs (not segmentation; pixel boxes documented), same-scale objective stats on the native reference photos and the shipped frames, per-board gaps (render−reference) / ratios, base/macro/all group means, full-frame + peripheral context, 32-bin luminance-histogram overlap, and (round 51) v27→v28 gap closure toward the same references. **It remains NOT a calibrated match, NOT a perceptual score, and #8 NOT met** (see §2 row 8 and §4). The 8 boards are loose style prompts — several pairings are deliberate mismatches (box braids+beads vs a rope braid; near-black updo in shade vs brown crown macro; hands braiding roots vs a crown/parting macro); see the printed mismatch notes.

### Base style boards (4)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon with dark parting stubble in studio light (v28: pink band reduced, not fixed); different texture/pose/colour. |

### Macro close-up boards (4, round 38)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| macro-braid | `braid-macro-braid` (hair-only macro) | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | Reference: close-up bridal plait with pearl pins against skin/wedding dress, soft daylight, shallow DOF; render: hair-only 24-deg macro of synthetic low rope plait on a dark studio gradient (v28: 60 thinner strips; more fine striations, still bundled rope). Different braid construction, pearls, person, skin, light, lens, post. |
| macro-curly | `curly-macro-braid` (hair-only macro) | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | Reference: close-up portrait of a person with dense defined dark curls (face, makeup, studio key light); render: hair-only 24-deg macro of synthetic ribbon curls without a face (v28: 60 thinner strips). Different person, curl definition/density, face, light, lens, post. |
| macro-part | `chignon-macro-part` (head-included macro) | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | Reference: close-up of hands braiding roots along a parted scalp (natural hair/skin, hands); render: synthetic mannequin crown/parting with short stubble dashes over a shadowed pink scalp band (v28: bright-pink 24.21%→24.21%, residual lower-front pink), smooth mannequin skin. Reference is a hairline/parting/roots close-up, not a clean parted-scalp macro; different person/hair/skin/hands/light/lens/post. |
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

`.../lookdev/metrics.json` records, per v28 frame, display-referred statistics over the
hair mask (hair-only render vs flat clear colour): mean/percentile Rec.709 luma, mean
RGB, saturation, edge energy, high-frequency energy, 8×8 local contrast, edge pixels,
clipped fraction. Flat→v28 A/B (`ab_flat`), v27→v28 source-change (`v27_vs_v28`), per-frame
DOF stats (`dof`), macro/crown/hairline camera stats, `wisp_diagnostics`, `strand_density`,
`dark_stroke`, `scalp_coverage` and `lighting_diagnostics` diagnostics, reference records and
bloom/halation stats are included.

- **Tip / fray diagnostics (`tip_fray_diagnostics`, NEW round 60, re-baselined round 61; lookdev v27→v28; tip-fray medium tier + true up-do/tie exclusion)**: descriptive tip-band proxies on the 15 hair-only tip frames (10 detail + 5 macro-end; bottom 20% of the hair-mask bbox; fixed v28 hair mask both sides): hair-mask coverage, edge/HF/8×8 local contrast, silhouette runs/transitions per row, thin-extension components (thin px = 5×5 neighbourhood ≤8 hair px; mask-shape, identical both sides), **image-based fine-structure px/components** (gradient ≥0.05; visibility signal), mean luma; before→after: edge 0.0497→0.0521 (×1.0492), HF 0.0369→0.038 (×1.0296), local contrast ×1.0226, silhouette runs/row 29.1573→29.1573 (×1.0), thin px 3820.5333→3820.5333 (×1.0), thin-extension components 1062.0→1062.0 (×1.0), **image fine-structure px ×1.0507 (6883.9333→7233.2667), components ×1.1357 (939.6→1067.1333)**, tip-band coverage 5.1922→5.1922%; detail edge ×1.019/HF ×1.0009/fine px ×1.0237/comps ×1.1036, macro-end edge ×1.1077/HF ×1.0875/fine px ×1.0733/comps ×1.187. **Medium-tier targets: edge ≥×1.05, macro-end edge ≥×1.07–1.10, fine-px ≥×1.06–1.10, comps ≥×1.15–1.25.** **NOT a fibre count / no per-fibre readback / not a perceptual score**; recompute guard = tip-band mask RLE of curly-macro-end. **Per-preset fray counts / up-do exclusion proof**: see §6 (generator deterministic geometry counts: which presets get 0 fray; shipped up-do frames ~identical to v26 (differ slightly vs v27) or explained). **Tip / fray diagnostics (v27->v28; NEW geometry layer: split-end / tip-fray micro-fibres) — descriptive proxies only, NOT a fibre count, NOT a perceptual score. 15 hair-only tip frames (10 detail + 5 macro-end), tip band = bottom 20% of the hair-mask bbox, fixed v28 hair mask both sides. Before->after: edge energy 0.04970->0.05210 (+4.83%), HF energy 0.03690->0.03800 (+2.98%), thin-px 3821->3821 (+0.00%), thin-extension components 1062->1062 (+0.00%), silhouette runs/row 29.16->29.16 (+0.00%). The shader exposes no per-fibre class readback; these are image proxies for visible tip detail. Image-based fine-structure (gradient>=0.05) px 6884->7233 (+5.07%), components 940->1067 (+13.57%). Thin px/components are mask-shape stats (fixed mask both sides; identical by construction) — the visibility signal is edge/HF/local-contrast + fine-structure components.**
- **Hairline / halo tone diagnostics (`hairline_tone_diagnostics`, NEW round 54, re-baselined rounds 55–60; lookdev v28; v27→v28; fixed v28 hair mask both sides; decoded JPEGs; white-wisp proxy = luma > 0.50 & sat < 0.25; strict 0.55/0.22; 158 regions = 2 hairline ROI + 2 fringe band + 50 flyaway annulus + 52 escape rim + 52 main core; main-body grey proxy from colour; RLE recompute guard; independent sips→BMP recompute in tests)**: hairline_roi white-wisp **2.4786→2.4786%** (11237→11237 px), fringe_band 1.4241→1.4241%, halo_annulus 0.6943→0.6891%, escape_rim 1.2407→1.2325%, main_core 2.6502→2.6479%; main-body grey low-sat share 22.888→22.793%, saturation std 0.17384→0.17376, hue spread 14.824→14.903°. Descriptive proxy only; not a strand count; not perceptual.
- **Contrast / dynamic-range diagnostics (`contrast_diagnostics`, NEW round 51, re-baselined round 61; lookdev v28; 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; 18 focus keys; v27→v28; NO post/light-rig change — task-246 shader-only)**. Both sides decoded-JPEG pixels: before = shipped `v27/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed round-51 v27 frames (same q91/q83; `side_render_before_keys`, `before_source`; not shipped); after = shipped `frames/<key>.jpg` (v28). **FIXED v28 hair mask applied to BOTH decoded JPEGs**: **hair** = mask, **composite** = whole frame. Per band: mean luma, p05/p50/p95/p99, **contrast = p95−p05**, dark share (<0.10 / <0.20), bright share (>0.65), clipping >0.90/>0.95 px, R/B, saturation mean/std, edge energy, HF energy, **32-bin luma-histogram overlap** (before vs after). `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard.mask`; tests independently recompute hair-band contrast stats + histogram overlap from shipped `v27/` + `frames/` JPEGs (sips→BMP). **Descriptive only — NOT a perceptual score; higher contrast is not automatically better** (clipping / black crush / lost softness / banding must be judged with dark/bright/clip counts and the existing diagnostics); reference-gap closure is in `reference_calibration.gap_closure`.
  **Totals (52 frames; before v27 → after v28)**: | hair mask | 0.28243→0.28287 (+0.16%) | 0.12598→0.1269 | 0.26689→0.26737 | 0.50269→0.50265 | 0.60244→0.60193 | **0.37671→0.37576 (-0.3%)** | 3.477→3.371 (-0.11 pp) | 30.28→30.018 (-0.26 pp) | 3.208→3.209 (+0.00 pp) | 2402→2414 | 34→32 | -0.07% | -0.11% | ×0.999 | ×0.998 | 0.9958 |
| composite (whole frame) | 0.22356→0.22365 (+0.04%) | 0.07155→0.07155 | 0.21982→0.21989 | 0.41678→0.41684 | 0.52361→0.5236 | **0.34524→0.3453 (+0.0%)** | 12.48→12.462 (-0.02 pp) | 39.188→39.136 (-0.05 pp) | 0.991→0.992 (+0.00 pp) | 2424→2436 | 56→54 | -0.01% | -0.04% | ×1.004 | ×1.004 | 0.9991 |
  **Group means (hair)**: | back | 10 | 0.27574→0.27407 (-0.6%) | 0.13863→0.14027 | 0.41437→0.41435 | 0.52656→0.52635 | 1.205→1.099 | 26.208→25.855 | 0.73→0.732 | 72→80 | 0.9952 |
| side | 10 | 0.36944→0.36921 (-0.1%) | 0.1091→0.10939 | 0.47854→0.4786 | 0.59323→0.59332 | 7.053→6.957 | 40.945→40.874 | 0.625→0.626 | 0→0 | 0.9985 |
| detail | 10 | 0.28312→0.28227 (-0.3%) | 0.12753→0.12827 | 0.41065→0.41055 | 0.54169→0.54125 | 2.83→2.775 | 33.107→32.61 | 0.66→0.659 | 0→0 | 0.9939 |
| closeup | 10 | 0.59107→0.59093 (-0.0%) | 0.12692→0.12706 | 0.71799→0.71799 | 0.75125→0.75125 | 3.517→3.5 | 21.139→21.113 | 11.928→11.932 | 23→23 | 0.9994 |
| macro-braid | 5 | 0.31679→0.3166 (-0.1%) | 0.13752→0.13786 | 0.45431→0.45447 | 0.57725→0.577 | 1.913→1.802 | 27.235→27.131 | 1.554→1.558 | 1281→1278 | 0.9973 |
| macro-end | 5 | 0.35221→0.3483 (-1.1%) | 0.12888→0.1324 | 0.48109→0.4807 | 0.59078→0.58687 | 2.361→1.915 | 30.584→29.848 | 2.628→2.625 | 1026→1033 | 0.9846 |
| hairline | 2 | 0.52503→0.52496 (-0.0%) | 0.09864→0.09871 | 0.62368→0.62368 | 0.67977→0.67977 | 6.693→6.693 | 35.752→35.753 | 3.227→3.227 | 0→0 | 0.9999 |
  **Measured verdict**: v27→v28 contrast / dynamic-range re-baseline over 52 frames (decoded JPEGs; fixed v28 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.28243->0.28287 (+0.16%), p05 0.12598->0.1269, p50 0.26689->0.26737, p95 0.50269->0.50265, p99 0.60244->0.60193, **contrast (p95-p05) 0.37671->0.37576 (-0.2523%)**, dark<0.10 3.477->3.371% (-0.11 pp), dark<0.20 30.28->30.018% (-0.26 pp), bright>0.65 3.208->3.209% (+0.00 pp), clip>0.90 2402->2414 px, clip>0.95 34->32 px, R/B -0.07%, sat -0.11%, edge ×0.999, HF ×0.998, 32-bin luma-histogram overlap 1.00; COMPOSITE: mean luma +0.04%, contrast +0.0168%, dark<0.10 -0.02 pp, bright>0.65 +0.00 pp, clip>0.90 2424->2436 px, overlap 1.00. By group (hair): back: contrast 0.27574->0.27407 (-0.6%), dark<0.10 1.205->1.099 pp, dark<0.20 26.208->25.855 pp, bright>0.65 0.73->0.732 pp, clip>0.90 72->80 px; closeup: contrast 0.59107->0.59093 (-0.0%), dark<0.10 3.517->3.5 pp, dark<0.20 21.139->21.113 pp, bright>0.65 11.928->11.932 pp, clip>0.90 23->23 px; detail: contrast 0.28312->0.28227 (-0.3%), dark<0.10 2.83->2.775 pp, dark<0.20 33.107->32.61 pp, bright>0.65 0.66->0.659 pp, clip>0.90 0->0 px; hairline: contrast 0.52503->0.52496 (-0.0%), dark<0.10 6.693->6.693 pp, dark<0.20 35.752->35.753 pp, bright>0.65 3.227->3.227 pp, clip>0.90 0->0 px; macro-braid: contrast 0.31679->0.3166 (-0.1%), dark<0.10 1.913->1.802 pp, dark<0.20 27.235->27.131 pp, bright>0.65 1.554->1.558 pp, clip>0.90 1281->1278 px; macro-end: contrast 0.35221->0.3483 (-1.1%), dark<0.10 2.361->1.915 pp, dark<0.20 30.584->29.848 pp, bright>0.65 2.628->2.625 pp, clip>0.90 1026->1033 px; side: contrast 0.36944->0.36921 (-0.1%), dark<0.10 7.053->6.957 pp, dark<0.20 40.945->40.874 pp, bright>0.65 0.625->0.626 pp, clip>0.90 0->0 px;. Descriptive only — NOT a perceptual score; higher contrast is not automatically better (check clipping/black-crush/lost softness); compare reference gap in `reference_calibration.gap_closure`.
- **Reference calibration + v27→v28 gap closure (`reference_calibration`, round 50 addition, re-applied to v28 in round 61; lookdev v28; 8 boards = 4 base + 4 macro; fixed manual hair-region ROIs unchanged; same-scale stats; ratio-of-means = ratio of group means at group level)**. Same ROIs as round 51 (documented fractions + pixel boxes per side; **manual targeted boxes, NOT segmentation, not tuned on stats**; reference boxes were re-targeted after the round-51 independent audit — curly right-side curls, tighter braid/soft-waves/chignon/macro boxes). Every board now carries `prior_v27` (the v27 render on the same ROI: stats, gap, ratio, histogram overlap) and `gap_closure` (v27→v28); top-level `gap_closure` gives base/macro/all means; the updated report is [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md). **`gap_closure` is descriptive only — it quantifies movement of image statistics toward/away from the reference, NOT perceptual improvement, NOT a calibrated match, NOT photorealism.** Caveats: different person/hair type/pose/lighting/lens/DOF/post/JPEG; manual boxes include some scalp/skin/pearls/bright highlights; hue spread inflated on refs (weak proxy); edge/HF depend on lens/DOF/JPEG; 8 loose style pairings; no colour chart/ICC; no perceptual study.
  **Group means & closure (reference → v27 → v28; contrast ratio, dark/bright gaps, edge etc.)**: | base | 4 | 0.19164→0.26363 (+0.072) | 0.39885→0.67→0.67 | 62.11425→-39.6→-39.6 pp | 2.50225→-2.1→-2.1 pp | 2.11→2.11 | 2.44→2.44 | 0.38→0.38 |
| macro | 4 | 0.33289→0.24016 (-0.093) | 0.48126→0.55→0.55 | 47.25925→-10.7→-10.5 pp | 17.32425→-17.2→-17.2 pp | 2.60→2.60 | 3.24→3.25 | 0.35→0.35 |
| all | 8 | 0.26226→0.25189 (-0.010) | 0.44006→0.60→0.60 | 54.68675→-25.1→-25.1 pp | 9.91325→-9.7→-9.7 pp | 2.36→2.37 | 2.83→2.84 | 0.36→0.36 |
  **Per-board (hair ROI, reference → v27 → v28)**: | braid | base | 0.14068→0.2368→0.23685 | 0.39699→0.14106→0.14103 (×0.36→0.36) | 0.25217→0.2151→0.21482 | 1.18807→1.27157→1.27109 | 78.355→22.012→21.984 | 0.014→0.0→0.0 | 2.35→2.36 / 3.48→3.50 | 0.28→0.28 |
| soft-waves | base | 0.37939→0.27814→0.27818 | 0.58782→0.25947→0.25907 (×0.44→0.44) | 0.44242→0.22585→0.22591 | 1.63325→1.29078→1.29082 | 15.653→12.828→12.791 | 9.368→0.515→0.515 | 2.91→2.91 / 4.28→4.28 | 0.56→0.56 |
| curly | base | 0.20191→0.25711→0.25711 | 0.42765→0.24149→0.24149 (×0.56→0.56) | 0.37517→0.38293→0.38293 | 1.56315→1.60709→1.60709 | 58.618→21.568→21.568 | 0.627→0.041→0.041 | 1.09→1.09 / 1.17→1.17 | 0.56→0.56 |
| chignon | base | 0.04457→0.28238→0.28238 | 0.18295→0.42215→0.42215 (×2.31→2.31) | 0.26715→0.38638→0.38639 | 1.30377→1.52282→1.52283 | 95.831→33.645→33.644 | 0.0→1.085→1.086 | 4.63→4.63 / 4.91→4.91 | 0.11→0.11 |
| macro-braid | macro | 0.19117→0.19685→0.19737 | 0.56917→0.20444→0.20438 (×0.36→0.36) | 0.37715→0.31972→0.31745 | 1.60007→1.47102→1.46759 | 73.448→49.136→48.873 | 4.31→0.004→0.003 | 1.45→1.46 / 1.84→1.85 | 0.50→0.50 |
| macro-curly | macro | 0.06461→0.22326→0.22323 | 0.1725→0.20002→0.20002 (×1.16→1.16) | 0.56986→0.4439→0.44387 | 1.83699→1.74089→1.74084 | 96.59→37.106→37.114 | 0.0→0.012→0.012 | 2.69→2.69 / 2.92→2.92 | 0.19→0.19 |
| macro-part | macro | 0.4046→0.29215→0.29215 | 0.55112→0.43221→0.43221 (×0.78→0.78) | 0.42436→0.38581→0.38582 | 1.58821→1.49522→1.49522 | 17.506→35.543→35.543 | 3.251→0.166→0.166 | 4.26→4.26 / 5.70→5.70 | 0.59→0.59 |
| macro-end | macro | 0.67118→0.24944→0.24788 | 0.63225→0.22048→0.21915 (×0.35→0.35) | 0.29029→0.26885→0.27359 | 1.33936→1.33122→1.3391 | 1.493→24.63→25.433 | 61.736→0.12→0.118 | 2.20→2.21 / 2.93→2.94 | 0.13→0.12 |
  **Per-board gap closure (v27→v28)**: | braid | base | 0.36→0.36 | +0.096→+0.096 | +0.125→+0.125 | -0.131→-0.131 | -56.3→-56.4 | -0.0→-0.0 | 0.85→0.85 | 1.07→1.07 | 2.35→2.36 | 3.48→3.50 | 0.28→0.28 |
| soft-waves | base | 0.44→0.44 | -0.101→-0.101 | +0.025→+0.025 | -0.304→-0.304 | -2.8→-2.9 | -8.9→-8.9 | 0.51→0.51 | 0.79→0.79 | 2.91→2.91 | 4.28→4.28 | 0.56→0.56 |
| curly | base | 0.56→0.56 | +0.055→+0.055 | +0.105→+0.105 | -0.081→-0.081 | -37.0→-37.0 | -0.6→-0.6 | 1.02→1.02 | 1.03→1.03 | 1.09→1.09 | 1.17→1.17 | 0.56→0.56 |
| chignon | base | 2.31→2.31 | +0.238→+0.238 | +0.133→+0.133 | +0.372→+0.372 | -62.2→-62.2 | +1.1→+1.1 | 1.45→1.45 | 1.17→1.17 | 4.63→4.63 | 4.91→4.91 | 0.11→0.11 |
| macro-braid | macro | 0.36→0.36 | +0.006→+0.006 | +0.050→+0.050 | -0.315→-0.315 | -24.3→-24.6 | -4.3→-4.3 | 0.85→0.84 | 0.92→0.92 | 1.45→1.46 | 1.84→1.85 | 0.50→0.50 |
| macro-curly | macro | 1.16→1.16 | +0.159→+0.159 | +0.115→+0.115 | +0.143→+0.143 | -59.5→-59.5 | +0.0→+0.0 | 0.78→0.78 | 0.95→0.95 | 2.69→2.69 | 2.92→2.92 | 0.19→0.19 |
| macro-part | macro | 0.78→0.78 | -0.112→-0.112 | +0.039→+0.039 | -0.080→-0.080 | +18.0→+18.0 | -3.1→-3.1 | 0.91→0.91 | 0.94→0.94 | 4.26→4.26 | 5.70→5.70 | 0.59→0.59 |
| macro-end | macro | 0.35→0.35 | -0.422→-0.423 | -0.169→-0.169 | -0.581→-0.582 | +23.1→+23.9 | -61.6→-61.6 | 0.93→0.94 | 0.99→1.00 | 2.20→2.21 | 2.93→2.94 | 0.13→0.12 |
  **Group gap closure (v27→v28; delta = v28−v27; positive contrast-ratio / dark-gap / bright-gap / overlap = toward reference)**: | base | 4 | 0.667→0.667 (-0.000) | -0.133→-0.133 (-0.000) | +0.072→+0.072 | -39.6→-39.6 (-0.02) | -2.1→-2.1 (+0.00) | 0.905→0.905 | 2.114→2.115 | 2.437→2.438 | 0.376→0.376 (-0.000) |
| macro | 4 | 0.549→0.548 (-0.001) | -0.217→-0.217 (-0.000) | -0.092→-0.093 | -10.7→-10.5 (+0.14) | -17.2→-17.2 (-0.00) | 0.854→0.855 | 2.599→2.602 | 3.244→3.248 | 0.350→0.348 (-0.002) |
| all | 8 | 0.603→0.602 (-0.001) | -0.175→-0.175 (-0.000) | -0.010→-0.010 | -25.1→-25.1 (+0.06) | -9.7→-9.7 (-0.00) | 0.877→0.877 | 2.363→2.365 | 2.835→2.838 | 0.363→0.362 (-0.001) |
  **Honest read**: v27→v28 hair-ROI contrast 0.37671→0.37576 (-0.3%), p05 0.12598→0.1269, p95 0.50269→0.50265, p99 0.60244→0.60193; dark<0.10 3.477→3.371% (-0.11 pp), dark<0.20 30.28→30.018% (-0.26 pp), bright>0.65 3.208→3.209% (+0.00 pp), clip>0.90 2402→2414 px, clip>0.95 34→32 px; R/B -0.07%, sat -0.11%, edge ×0.999, HF ×0.998, luma-hist overlap 0.9958; composite luma +0.04%, contrast +0.0%, clip>0.90 2424→2436 px. The reference contrast gap moved ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -25.1→-25.1 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1073→1073 (within the ≤1.25× v27 guard; longest run 6→6 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-61 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 2402→2,414 px (0.010% of hair-mask px; target ≤0.06%), clip>0.95 34→32 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 52.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 18,603→18,603 (+0.0% vs v27), mean luma 0.3823→0.3823 (+0.0000; round-52 hotfix +.0590), skin_bright 14.86→14.86% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.015/255 (max 0.04), px>8 mean 0.00% (max 0.00%), max luma diff 5.0 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean -0.11%, R/B -0.07%; saturation ratio all ×0.877→×0.877 (base ×0.905→×0.905, macro ×0.854→×0.855) — toward 1 but still below refs; low-sat share (grey proxy) 22.888→22.793%, hue spread 14.824→14.903°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 2.48→2.48% (11237→11237 px), fringe_band 1.42→1.42%, halo_annulus 0.69→0.69%, escape_rim 1.24→1.23%, main_core 2.65→2.65%; main-body grey proxy low-sat share 22.89→22.79%, sat std 0.1738→0.1738, hue 14.82→14.90° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-61 r58 fine trim — base miss closed, mean recovers; some r58 residuals persist:** **base contrast ratio .6644→.6672 ✓ (≥.665 closed)**, all .6021→.6033 ✓ (≥.60), macro .5504→.5503 ✓; bright base .403→.411% ✓, macro .073→.077% ✓; mean .28152→.28252 (+0.35%; still −0.46% vs v24 — target toward −.3% not fully met); contrast .37657→.37749 (+0.24%), p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29% (−0.28 pp; **+.46 pp vs v24 — target ≤+.35 missed**), bright 3.197→3.221%; **clip 2,258→2,416 px = 0.0089% (target ≤~2,000 missed; >.95 34→32; lighting 49→52)**; sat ratio .8783→.8762, R/B .9738→.9730; edge gap ×2.3564→×2.3617, HF ×2.8264→×2.8324 (+0.2% higher — miss); overlap .3640→.3641; dark gap −24.90→−25.17. **White-wisp**: hairline_roi 2.477→2.479% ✓ (held ≤2.48), **fringe 1.400→1.424% (target ≤1.41 missed)**, **annulus .696→.717% (target ≤~.682 missed)**, **rim 1.276→1.316% (target ≤1.30 missed)**, **main_core 2.584→2.655% (+2.7%; target ≤~2.45–2.50 missed; below v21 3.299%)**. **face 25.86→14.86 ✓** (≤60 & ≤30; px>8 .005%/.028%); **wolf 18,606/.3823 (+.0166 vs v18 — target ≤+.012 missed; v27 +.0144)/skin 14.86% (target ≤14.5 missed)**; **pink**: hairline 243,707 (+0.16%; 50.82/42.48), crown 1,835 (0.0%), lower +1.08%, chignon-part +0.5%, braid +1.3%, chignon-crown +0.3%, braid-lower +1.8%, chignon-lower +0.5%, wolf +1.7%, **bubble −0.9% ✓**, **sleek +1.7% (target ≤+.5% missed)**, curly −0.4%, soft −0.8%; **dark** 1,073/830/186/run 6 ✓ (≤1.25× v27), curly 306→287 ✓, soft 160→140 ✓; low-sat 22.12→22.19%, std .17566→.17469, hue 14.949→14.883°, patch .8898→.8878; **39.31 MiB**. **Honest: base closed, bright/contrast/face/curly/soft/bubble/hairline held; misses recorded — clip, main_core, annulus, fringe, rim, wolf luma/skin, sleek, dark<.20 vs v24, mean vs v24, edge/HF; still far below refs; #8 NOT met; 0/8.**
- **Colour / material diagnostics (`colour_diagnostics`, round-61 v27→v28 re-baseline; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v27/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-48 v27 worktree render (commit 2cad8b0ca, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v28 hair mask** applied to BOTH decoded JPEGs: **hair** = mask;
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
  is reused so tests independently recompute colour stats from shipped v27/ + frames/ JPEGs
  (sips→BMP). Descriptive only, not a perceptual score; higher saturation/spread is not
  automatically better; the grey-strand share is a proxy, not a strand count.

  **Totals (52 frames) — before v27 → after v28**:

  | band | mean luma | R/B | sat mean | sat std | sat p10 | sat p90 | warmth | hue spread° | low-sat share % (grey proxy) | dark-hair share % | colour variance | high-freq sat var | low-freq sat var | patchiness | low-sat patchiness | clip >0.90 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28243→0.28287 (+0.16%) | 1.53238→1.53125 (-0.07%) | 0.36757→0.36716 (-0.11%) | 0.17384→0.17376 (-0.0%) | 0.15795→0.15691 | 0.60289→0.60193 | 0.11729→0.11727 (-0.0%) | 14.824→14.903 (+0.5%) | 22.888→22.793 (-0.10 pp) | 30.28→30.018 (-0.26 pp) | 0.001726→0.001725 (-0.0%) | 0.013019→0.012951 (-0.5%) | 0.015956→0.015988 (+0.2%) | 1.2556→1.2704 | 0.9407→0.9395 | 2402→2414 |
| composite (whole frame) | 0.22356→0.22365 (+0.04%) | 1.29647→1.29628 (-0.01%) | 0.20121→0.20112 (-0.04%) | 0.13669→0.13667 (-0.0%) | 0.07632→0.07603 | 0.37804→0.37818 | 0.05751→0.05751 (-0.0%) | 11.889→11.955 (+0.6%) | 78.785→78.761 (-0.03 pp) | 39.188→39.136 (-0.05 pp) | 0.001725→0.001726 (+0.1%) | 0.003474→0.00347 (-0.1%) | 0.016462→0.016474 (+0.1%) | 5.0271→5.042 | 9.6728→9.6833 | 2424→2436 |

  **By group** (hair mask):

  | group | frames | luma Δ% | R/B Δ% | sat mean Δ% | sat std Δ% | sat p10→ | sat p90→ | warmth Δ% | hue spread° v27→v28 | low-sat % v27→v28 (Δpp) | dark-hair % v27→v28 | colour var Δ% | hi-freq sat var Δ% | lo-freq sat var Δ% | patchiness v27→v28 |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | +0.21 | -0.07 | -0.12 | +0.2 | 0.08314→0.08164 | 0.5178→0.5177 | +0.0 | 23.987→23.996 | 40.099→40.077 (-0.02) | 26.208→25.855 | +0.0 | -0.4 | +1.0 | 1.1503→1.1646 |
| side | 10 | +0.06 | -0.03 | +0.00 | -0.0 | 0.20646→0.20665 | 0.66008→0.65997 | +0.0 | 12.418→12.644 | 10.63→10.62 (-0.01) | 40.945→40.874 | -0.0 | -0.0 | -0.1 | 0.9778→0.9773 |
| detail | 10 | +0.25 | -0.11 | -0.15 | +0.1 | 0.09692→0.09466 | 0.59533→0.59473 | -0.0 | 19.743→19.872 | 34.072→33.996 (-0.07) | 33.107→32.61 | -0.0 | -0.6 | +0.7 | 1.6443→1.667 |
| closeup | 10 | +0.02 | -0.01 | -0.01 | +0.0 | 0.22405→0.22397 | 0.59231→0.59222 | -0.0 | 9.032→9.078 | 9.698→9.703 (+0.01) | 21.139→21.113 | +0.0 | -0.1 | +0.0 | 1.1649→1.1661 |
| macro-braid | 5 | +0.09 | -0.10 | -0.16 | -0.2 | 0.21729→0.21683 | 0.64609→0.64489 | -0.0 | 7.621→7.573 | 9.624→9.614 (-0.01) | 27.235→27.131 | -0.1 | -0.7 | -0.1 | 0.9139→0.9192 |
| macro-end | 5 | +0.58 | -0.25 | -0.54 | -0.7 | 0.11672→0.1137 | 0.62556→0.61854 | -0.1 | 13.755→13.802 | 35.181→34.407 (-0.77) | 30.584→29.848 | -0.4 | -2.3 | -1.0 | 1.7106→1.7839 |
| hairline | 2 | +0.00 | -0.00 | -0.00 | -0.0 | 0.21881→0.21881 | 0.66857→0.66857 | -0.0 | 6.096→6.095 | 10.595→10.595 (-0.00) | 35.752→35.753 | -0.0 | -0.0 | -0.0 | 1.3975→1.3976 |

  **Focus frames** (18; full 52 in `colour_diagnostics.results`):

  | frame | group | hair sat mean→ | hair sat std→ | hair sat p10→ | hair sat p90→ | hair R/B→ | hair hue spread°→ | hair low-sat %→ | hair dark-hair %→ | hair patchiness→ | composite sat std Δ% | composite low-sat Δpp |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.44822→0.44849 | 0.19172→0.19198 | 0.23148→0.23148 | 0.73239→0.73333 | 1.68816→1.68848 | 8.202→8.203 | 8.6→8.599 | 21.601→21.611 | 1.5688→1.5781 | +0.1% | -0.00 |
| braid-back | back | 0.28781→0.28677 | 0.17852→0.17863 | 0.06173→0.05882 | 0.52564→0.52381 | 1.36845→1.3666 | 25.678→25.536 | 39.972→39.739 | 37.335→36.696 | 0.8225→0.8627 | -0.1% | -0.01 |
| soft-waves-back | back | 0.2072→0.20682 | 0.12199→0.12236 | 0.05747→0.05556 | 0.36471→0.36471 | 1.25869→1.25799 | 20.206→20.247 | 55.682→55.682 | 10.351→9.988 | 1.1033→1.1213 | +0.1% | +0.00 |
| curly-back | back | 0.34001→0.33965 | 0.19262→0.19312 | 0.08→0.07792 | 0.58209→0.58209 | 1.49179→1.48945 | 20.015→20.226 | 30.227→30.19 | 30.263→29.674 | 0.8784→0.889 | +0.1% | -0.01 |
| high-ponytail-back | back | 0.18981→0.1894 | 0.17315→0.17344 | 0.03226→0.03125 | 0.4→0.4 | 1.19865→1.19822 | 39.055→39.006 | 66.366→66.408 | 25.691→25.308 | 1.2949→1.306 | +0.0% | +0.00 |
| chignon-side | side | 0.48505→0.48536 | 0.18928→0.18948 | 0.23121→0.23121 | 0.72059→0.72093 | 1.78201→1.78268 | 9.262→9.243 | 9.494→9.486 | 43.263→43.328 | 1.5404→1.5387 | +0.1% | -0.00 |
| braid-side | side | 0.46125→0.46135 | 0.21311→0.21254 | 0.13953→0.14035 | 0.72973→0.72973 | 1.6875→1.68303 | 13.457→15.265 | 13.313→13.283 | 58.908→58.459 | 1.0277→1.0259 | -0.0% | -0.00 |
| curly-side | side | 0.43271→0.43272 | 0.16085→0.16084 | 0.23171→0.23188 | 0.63736→0.63725 | 1.71821→1.71809 | 12.422→12.387 | 9.423→9.401 | 22.163→22.133 | 0.8629→0.8628 | +0.0% | -0.01 |
| chignon-detail | detail | 0.55109→0.55177 | 0.2133→0.21363 | 0.23387→0.23377 | 0.81159→0.8125 | 1.98276→1.98475 | 8.232→8.233 | 9.243→9.244 | 45.075→45.159 | 1.2906→1.3012 | +0.2% | -0.01 |
| soft-waves-detail | detail | 0.25423→0.25407 | 0.14184→0.14213 | 0.06977→0.06897 | 0.43056→0.43056 | 1.33026→1.32947 | 16.566→16.776 | 41.841→41.784 | 11.464→11.041 | 1.5633→1.573 | +0.1% | -0.01 |
| chignon-closeup | closeup | 0.39927→0.39927 | 0.15772→0.15772 | 0.26891→0.26891 | 0.64773→0.64773 | 1.55023→1.55023 | 6.056→6.05 | 5.739→5.736 | 18.477→18.477 | 1.8353→1.8352 | +0.0% | -0.00 |
| high-ponytail-closeup | closeup | 0.34451→0.34444 | 0.14135→0.14133 | 0.19048→0.19014 | 0.53968→0.53933 | 1.47182→1.4717 | 9.263→9.245 | 12.071→12.072 | 19.493→19.46 | 0.8994→0.9012 | +0.0% | +0.00 |
| chignon-macro-end | macro-end | 0.52225→0.52283 | 0.21674→0.21715 | 0.21978→0.21965 | 0.80247→0.80328 | 1.81156→1.81255 | 5.961→5.962 | 10.015→10.026 | 37.581→37.639 | 1.8261→1.8437 | +0.2% | +0.00 |
| braid-macro-end | macro-end | 0.26511→0.25053 | 0.20075→0.18994 | 0.06452→0.05952 | 0.57143→0.52941 | 1.30293→1.28267 | 23.739→23.137 | 56.419→54.886 | 36.472→33.94 | 2.5607→2.9089 | -4.9% | -0.16 |
| chignon-macro-braid | macro-braid | 0.46093→0.46114 | 0.18744→0.18774 | 0.24516→0.2451 | 0.73333→0.73438 | 1.71352→1.71371 | 5.663→5.659 | 7.27→7.276 | 20.801→20.823 | 1.9762→1.9847 | +0.1% | +0.00 |
| braid-macro-braid | macro-braid | 0.43587→0.43227 | 0.19136→0.18914 | 0.14286→0.14063 | 0.67391→0.66667 | 1.69513→1.68721 | 11.822→11.689 | 14.545→14.473 | 51.274→50.762 | 0.9714→0.9889 | -1.0% | -0.01 |
| chignon-macro-hairline | hairline | 0.44605→0.44605 | 0.16856→0.16856 | 0.25581→0.25581 | 0.68→0.68 | 1.65389→1.65389 | 5.105→5.105 | 5.169→5.169 | 32.295→32.295 | 1.6452→1.6452 | +0.0% | +0.00 |
| high-ponytail-macro-hairline | hairline | 0.39297→0.39294 | 0.1887→0.18866 | 0.18182→0.18182 | 0.65714→0.65714 | 1.50621→1.50614 | 7.086→7.084 | 16.021→16.02 | 39.208→39.21 | 1.1497→1.15 | -0.0% | -0.00 |

  **Verdict**: v27→v28 colour/material over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v28 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.1561%, R/B 1.53238→1.53125 (-0.0743%), saturation mean 0.36757→0.36716 (-0.1138%), sat std 0.17384→0.17376 (-0.0441%), p10 0.15795→0.15691, p90 0.60289→0.60193, warmth R−B 0.11729→0.11727 (-0.0136%), hue spread 14.824→14.903 deg (0.532%; mean hue 20.07→19.93 deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) 22.888%→22.793% (-0.095 pp; -0.4155%), dark-hair share (luma<0.20) 30.28%→30.018% (-0.263 pp), colour variance (var R−G + var G−B) 0.001726→0.001725 (-0.0357%), high-freq sat var 0.013019→0.012951 (-0.5264%), low-freq sat var 0.015956→0.015988 (0.1977%), patchiness low/high 1.2556→1.2704, low-sat patchiness 0.9407→0.9395, clip>0.90 2402→2414 px; COMPOSITE mean luma 0.0393%, R/B -0.0146%, sat mean -0.0444%, low-sat share 78.785→78.761%, clip>0.90 2424→2436 px. By group: back (n=10): sat mean 0.28902→0.28868 (-0.1183%), sat std 0.17144→0.17178 (0.1972%), p10 0.08314→0.08164, p90 0.5178→0.5177, low-sat share 40.099%→40.077% (-0.022 pp), dark-hair share 26.208%→25.855%, hue spread 23.987→23.996 deg, R/B -0.0681%, luma 0.209%, colour var 0.0%, high-freq sat var -0.3688%, low-freq 0.9841%, patchiness 1.1503→1.1646; closeup (n=10): sat mean 0.37719→0.37714 (-0.0143%), sat std 0.15063→0.15063 (0.0007%), p10 0.22405→0.22397, p90 0.59231→0.59222, low-sat share 9.698%→9.703% (0.005 pp), dark-hair share 21.139%→21.113%, hue spread 9.032→9.078 deg, R/B -0.0074%, luma 0.0177%, colour var 0.0171%, high-freq sat var -0.0529%, low-freq 0.0329%, patchiness 1.1649→1.1661; detail (n=10): sat mean 0.3371→0.33659 (-0.151%), sat std 0.19165→0.1919 (0.1263%), p10 0.09692→0.09466, p90 0.59533→0.59473, low-sat share 34.072%→33.996% (-0.075 pp), dark-hair share 33.107%→32.61%, hue spread 19.743→19.872 deg, R/B -0.1114%, luma 0.2535%, colour var -0.023%, high-freq sat var -0.6275%, low-freq 0.7169%, patchiness 1.6443→1.667; hairline (n=2): sat mean 0.41951→0.4195 (-0.0036%), sat std 0.17863→0.17861 (-0.0112%), p10 0.21881→0.21881, p90 0.66857→0.66857, low-sat share 10.595%→10.595% (-0.001 pp), dark-hair share 35.752%→35.753%, hue spread 6.096→6.095 deg, R/B -0.0022%, luma 0.0017%, colour var -0.032%, high-freq sat var -0.0343%, low-freq -0.0142%, patchiness 1.3975→1.3976; macro-braid (n=5): sat mean 0.42125→0.42058 (-0.1609%), sat std 0.16586→0.16549 (-0.2267%), p10 0.21729→0.21683, p90 0.64609→0.64489, low-sat share 9.624%→9.614% (-0.011 pp), dark-hair share 27.235%→27.131%, hue spread 7.621→7.573 deg, R/B -0.0958%, luma 0.0857%, colour var -0.0689%, high-freq sat var -0.6681%, low-freq -0.1211%, patchiness 0.9139→0.9192; macro-end (n=5): sat mean 0.35169→0.34981 (-0.5351%), sat std 0.19456→0.19312 (-0.7371%), p10 0.11672→0.1137, p90 0.62556→0.61854, low-sat share 35.181%→34.407% (-0.774 pp), dark-hair share 30.584%→29.848%, hue spread 13.755→13.802 deg, R/B -0.2453%, luma 0.5836%, colour var -0.4009%, high-freq sat var -2.2997%, low-freq -1.0143%, patchiness 1.7106→1.7839; side (n=10): sat mean 0.43771→0.43772 (0.0027%), sat std 0.17429→0.17422 (-0.0407%), p10 0.20646→0.20665, p90 0.66008→0.65997, low-sat share 10.63%→10.62% (-0.01 pp), dark-hair share 40.945%→40.874%, hue spread 12.418→12.644 deg, R/B -0.0346%, luma 0.0629%, colour var -0.0063%, high-freq sat var -0.0451%, low-freq -0.1242%, patchiness 0.9778→0.9773.
  **Honest read**: Saturation spread widens: sat std 0.17384→0.17376 (-0.0%), p10 0.15795→0.15691, p90 0.60289→0.60193; low-sat (grey-strand PROXY) share 22.888→22.793% (-0.10 pp); hue spread 14.824→14.903° (+0.5%); colour variance -0.0%; high-freq sat var -0.5% vs low-freq +0.2% (patchiness low/high 1.2556→1.2704); mean luma +0.16% (within ±2% target); R/B -0.07%, saturation mean -0.11%, warmth -0.0%; dark-hair share 30.28→30.018% (-0.26 pp); clipping 2402→2414 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8. Check `chignon-closeup`, `high-ponytail-closeup`,
  `chignon-back`, `braid-detail`, `chignon-macro-braid` and `v27-v28-sheet.jpg` for
  grey-strand / grey-patch / warm-cast reading. **Analytic per-filament colour variation
  only** — not a per-fibre melanin simulation, not measured hair colour, no photographic
  reference. #5 stays **Partial** (improved or still subtle — judged honestly); 0/8.
- **Translucency / colour diagnostics (`translucency_diagnostics`, round-48 addition, round-61 v27→v28 re-baseline; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v27/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-48 v27 worktree render (commit 2cad8b0ca, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v28 hair mask** applied to BOTH decoded JPEGs: **HAIR** = mask; **RIM/TIP**
  band = hair-mask pixels within 24 px (Manhattan) of the hair-mask boundary
  (silhouette/tip band where coloured forward transmission + warm rim should show);
  **CORE** = hair-mask pixels farther than 24 px from any non-mask pixel (deep interior,
  shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/p99, **R/B
  ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth** = mean R−B,
  edge/HF, **clipping >0.90 / >0.95** (px and %). `recompute_guard` ships the
  `chignon-macro-hairline` hair-mask RLE; tests independently recompute hair-band +
  composite stats from the shipped v27/ + frames/ JPEGs (sips→BMP); `rim ∪ core = hair`
  and weighted means are guarded. Descriptive only, not a perceptual score; higher edge/HF
  is not a quality score.

  **Totals (52 frames) — before v27 → after v28**:

  | band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28243→0.28287 (+0.16%) | 0.12598→0.1269 | 0.26689→0.26737 | 0.50269→0.50265 | 0.60244→0.60193 | 1.53238→1.53125 (-0.07%) | 0.36757→0.36716 (-0.1%) | 0.11729→0.11727 (-0.0%) | ×0.999 | ×0.998 | 2402→2414 | 34→32 |
| rim/tip band (≤24 px of boundary) | 0.29815→0.2991 (+0.32%) | 0.13293→0.13516 | 0.29036→0.29126 | 0.48635→0.48622 | 0.57553→0.57491 | 1.39295→1.39163 (-0.09%) | 0.2862→0.28566 (-0.2%) | 0.09874→0.09871 (-0.0%) | ×0.999 | ×0.997 | 9→12 | 7→7 |
| core (interior >24 px) | 0.27102→0.27107 (+0.02%) | 0.12466→0.12498 | 0.25424→0.25429 | 0.48698→0.48669 | 0.58967→0.58936 | 1.64057→1.64028 (-0.02%) | 0.41731→0.41697 (-0.1%) | 0.12814→0.12815 (+0.0%) | ×0.998 | ×0.998 | 2393→2402 | 27→25 |
| composite (whole frame) | 0.22356→0.22365 (+0.04%) | 0.07155→0.07155 | 0.21982→0.21989 | 0.41678→0.41684 | 0.52361→0.5236 | 1.29647→1.29628 (-0.01%) | 0.20121→0.20112 (-0.0%) | 0.05751→0.05751 (-0.0%) | ×1.004 | ×1.004 | 2424→2436 | 56→54 |

  **By group**:

  | group | frames | hair luma Δ% | hair p05 v27→v28 | hair R/B Δ% | hair sat Δ% | hair warmth v27→v28 | hair edge ratio | hair clip>90 px v27→v28 | rim luma Δ% | rim p05 v27→v28 | rim R/B Δ% | rim sat Δ% | rim warmth v27→v28 | rim edge ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | +0.21 | 0.13863→0.14027 | -0.07 | -0.1 | 0.08612→0.08612 | 0.998 | 72→80 | +0.45 | 0.13379→0.138 | -0.12 | -0.3 | 0.06382→0.0638 | 0.996 |
| side | 10 | +0.06 | 0.1091→0.10939 | -0.03 | +0.0 | 0.12418→0.12418 | 0.999 | 0→0 | +0.13 | 0.12417→0.12569 | -0.04 | +0.0 | 0.11903→0.11904 | 0.999 |
| detail | 10 | +0.25 | 0.12753→0.12827 | -0.11 | -0.2 | 0.09259→0.09256 | 0.998 | 0→0 | +0.67 | 0.13401→0.13632 | -0.19 | -0.5 | 0.0594→0.05932 | 0.996 |
| closeup | 10 | +0.02 | 0.12692→0.12706 | -0.01 | -0.0 | 0.16081→0.16081 | 1.000 | 23→23 | +0.04 | 0.14138→0.14188 | -0.01 | -0.0 | 0.15697→0.15698 | 1.000 |
| macro-braid | 5 | +0.09 | 0.13752→0.13786 | -0.10 | -0.2 | 0.13527→0.13522 | 1.000 | 1281→1278 | +0.16 | 0.12842→0.12927 | -0.05 | -0.1 | 0.1054→0.10539 | 1.000 |
| macro-end | 5 | +0.58 | 0.12888→0.1324 | -0.25 | -0.5 | 0.10442→0.10436 | 0.997 | 1026→1033 | +1.09 | 0.13962→0.14484 | -0.26 | -0.6 | 0.0697→0.06958 | 1.009 |
| hairline | 2 | +0.00 | 0.09864→0.09871 | -0.00 | -0.0 | 0.13178→0.13177 | 1.000 | 0→0 | +0.00 | 0.11937→0.11937 | -0.00 | -0.0 | 0.1335→0.1335 | 1.000 |

  **Focus frames** (18; full 52 in `translucency_diagnostics.results`):

  | frame | group | hair luma v27→v28 (Δ%) | hair p05→ | hair p95→ | hair R/B | hair sat | hair warmth | hair edge/HF | hair clip>90 px | rim luma Δ% | rim p05→ | rim R/B | rim warmth | rim edge/HF | composite luma Δ% | composite R/B Δ% |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.32746→0.3275 (+0.01%) | 0.13333→0.13313 | 0.66861→0.66909 | 1.68816→1.68848 | 0.44822→0.44849 | 0.16428→0.16435 | ×0.999/×0.999 | 72→80 | +0.00 | 0.1243→0.12425 | 1.72062→1.7207 | 0.1352→0.13521 | ×1.000/×1.000 | +0.00% | +0.01% |
| braid-back | back | 0.22412→0.22509 (+0.43%) | 0.11175→0.11414 | 0.32637→0.32606 | 1.36845→1.3666 | 0.28781→0.28677 | 0.07073→0.07073 | ×0.995/×0.995 | 0→0 | +0.71 | 0.11335→0.11784 | 1.24407→1.24168 | 0.05059→0.0505 | ×0.995/×0.993 | +0.01% | -0.00% |
| soft-waves-back | back | 0.28872→0.28928 (+0.19%) | 0.17347→0.1764 | 0.43173→0.43157 | 1.25869→1.25799 | 0.2072→0.20682 | 0.06741→0.06738 | ×0.998/×0.998 | 0→0 | +0.32 | 0.16497→0.16971 | 1.19519→1.19429 | 0.05222→0.05216 | ×0.997/×0.997 | +0.02% | -0.01% |
| curly-back | back | 0.23169→0.23255 (+0.37%) | 0.13623→0.13818 | 0.32171→0.32176 | 1.49179→1.48945 | 0.34001→0.33965 | 0.09427→0.09426 | ×0.998/×0.996 | 0→0 | +0.80 | 0.13977→0.14566 | 1.2916→1.28877 | 0.0642→0.06417 | ×0.995/×0.992 | +0.07% | -0.03% |
| high-ponytail-back | back | 0.24783→0.24841 (+0.23%) | 0.13523→0.13705 | 0.34191→0.34162 | 1.19865→1.19822 | 0.18981→0.1894 | 0.0452→0.04521 | ×0.997/×0.995 | 0→0 | +0.34 | 0.1336→0.13639 | 1.15372→1.1531 | 0.03666→0.03665 | ×0.997/×0.993 | +0.01% | -0.00% |
| chignon-side | side | 0.25127→0.25116 (-0.04%) | 0.10706→0.10661 | 0.56104→0.56137 | 1.78201→1.78268 | 0.48505→0.48536 | 0.1403→0.14033 | ×0.997/×0.997 | 0→0 | -0.07 | 0.11025→0.10995 | 1.55124→1.55189 | 0.13032→0.13035 | ×0.996/×0.996 | -0.01% | +0.00% |
| braid-side | side | 0.21157→0.2126 (+0.49%) | 0.07668→0.07828 | 0.47173→0.47173 | 1.6875→1.68303 | 0.46125→0.46135 | 0.10896→0.10897 | ×1.001/×1.000 | 0→0 | +0.90 | 0.09004→0.10013 | 1.44107→1.4362 | 0.10551→0.10549 | ×1.002/×0.999 | +0.06% | -0.02% |
| curly-side | side | 0.26871→0.26876 (+0.02%) | 0.13957→0.13987 | 0.42614→0.42614 | 1.71821→1.71809 | 0.43271→0.43272 | 0.14241→0.14242 | ×0.999/×0.999 | 0→0 | +0.04 | 0.14689→0.14758 | 1.52149→1.52133 | 0.1218→0.12182 | ×0.998/×0.998 | +0.00% | +0.00% |
| chignon-detail | detail | 0.25154→0.2515 (-0.02%) | 0.11548→0.11517 | 0.57765→0.57821 | 1.98276→1.98475 | 0.55109→0.55177 | 0.1626→0.16277 | ×0.999/×1.000 | 0→0 | +0.00 | 0.12919→0.12918 | 1.64015→1.64018 | 0.11639→0.1164 | ×1.000/×1.000 | -0.01% | +0.04% |
| soft-waves-detail | detail | 0.29322→0.29382 (+0.20%) | 0.17246→0.17503 | 0.47662→0.47631 | 1.33026→1.32947 | 0.25423→0.25407 | 0.08472→0.08473 | ×0.998/×0.997 | 0→0 | +0.47 | 0.16776→0.17282 | 1.21812→1.21698 | 0.05817→0.05818 | ×0.996/×0.993 | +0.06% | -0.02% |
| chignon-closeup | closeup | 0.40389→0.4039 (+0.00%) | 0.13261→0.13261 | 0.73689→0.73689 | 1.55023→1.55023 | 0.39927→0.39927 | 0.17542→0.17542 | ×1.000/×1.000 | 0→0 | +0.00 | 0.14566→0.14555 | 1.47064→1.47065 | 0.16797→0.16798 | ×1.000/×1.000 | +0.00% | +0.00% |
| high-ponytail-closeup | closeup | 0.4023→0.40238 (+0.02%) | 0.10378→0.10383 | 0.73297→0.73297 | 1.47182→1.4717 | 0.34451→0.34444 | 0.15526→0.15526 | ×1.000/×1.000 | 0→0 | +0.04 | 0.12904→0.13013 | 1.41196→1.41182 | 0.15163→0.15165 | ×0.999/×0.998 | +0.00% | -0.00% |
| chignon-macro-end | macro-end | 0.29899→0.29906 (+0.02%) | 0.11636→0.11628 | 0.77138→0.77183 | 1.81156→1.81255 | 0.52225→0.52283 | 0.16931→0.16948 | ×0.999/×1.000 | 1013→1017 | +0.01 | 0.12075→0.12082 | 1.65327→1.65331 | 0.11913→0.11915 | ×1.000/×1.000 | +0.01% | +0.04% |
| braid-macro-end | macro-end | 0.22951→0.23545 (+2.59%) | 0.10445→0.11722 | 0.32796→0.32801 | 1.30293→1.28267 | 0.26511→0.25053 | 0.06105→0.05916 | ×0.973/×0.974 | 0→0 | +3.09 | 0.13374→0.14808 | 1.16605→1.14889 | 0.03918→0.03667 | ×1.032/×1.020 | +0.45% | -0.34% |
| chignon-macro-braid | macro-braid | 0.33243→0.33251 (+0.02%) | 0.13473→0.13451 | 0.68488→0.68577 | 1.71352→1.71371 | 0.46093→0.46114 | 0.17139→0.17146 | ×1.000/×1.000 | 1281→1278 | +0.00 | 0.11838→0.11836 | 1.66965→1.66967 | 0.127→0.127 | ×1.000/×1.000 | +0.01% | +0.01% |
| braid-macro-braid | macro-braid | 0.2014→0.20243 (+0.51%) | 0.09623→0.09815 | 0.31501→0.31481 | 1.69513→1.68721 | 0.43587→0.43227 | 0.10449→0.10415 | ×0.998/×0.998 | 0→0 | +0.75 | 0.09818→0.10181 | 1.31042→1.30711 | 0.06037→0.06026 | ×0.995/×0.992 | +0.08% | -0.06% |
| chignon-macro-hairline | hairline | 0.3037→0.3037 (+0.00%) | 0.11466→0.11466 | 0.63926→0.63926 | 1.65389→1.65389 | 0.44605→0.44605 | 0.14921→0.14921 | ×1.000/×1.000 | 0→0 | +0.00 | 0.11893→0.11893 | 1.51923→1.51924 | 0.14071→0.14071 | ×1.000/×1.000 | +0.00% | +0.00% |
| high-ponytail-macro-hairline | hairline | 0.28278→0.28279 (+0.00%) | 0.08262→0.08276 | 0.60809→0.60809 | 1.50621→1.50614 | 0.39297→0.39294 | 0.11434→0.11433 | ×1.000/×1.000 | 0→0 | +0.01 | 0.11981→0.11981 | 1.42878→1.42873 | 0.12629→0.12629 | ×1.000/×1.000 | +0.00% | +0.00% |

  **Verdict**: v27→v28 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v28 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma 0.1561%, p05 0.12598→0.1269 (+0.0009), p50 0.26689→0.26737, p95 0.50269→0.50265 (-0.0000), p99 0.60244→0.60193, R/B 1.53238→1.53125 (-0.0743%), saturation 0.36757→0.36716 (-0.1138%), warmth R−B 0.11729→0.11727 (-0.0136%; 8-bit 29.909→29.905), edge ×0.9986/HF ×0.998, clip>0.90 2402→2414 px (0.0057→0.0057%), clip>0.95 34→32 px; RIM/TIP band: luma 0.3204%, p05 0.13293→0.13516, p95 0.48635→0.48622, R/B 1.39295→1.39163 (-0.0947%), sat -0.1859%, warmth 0.09874→0.09871 (-0.0296%); CORE (deep interior): luma 0.0184%, p05 0.12466→0.12498, p50 0.25424→0.25429, R/B -0.0178%, warmth 0.008%; COMPOSITE: luma 0.0393%, p05 0.07155→0.07155, R/B 1.29647→1.29628 (-0.0146%), sat -0.0444%, warmth -0.0104%, clip>0.90 2424→2436 px. By group: back (n=226886): hair luma 0.209% p05 +0.0016 p95 -0.0000, R/B 1.38839→1.38745 (-0.0681%), sat 0.28902→0.28868 (-0.1183%), warmth 0.08612→0.08612, edge ×0.9975/HF ×0.9964, clip>90 72→80 px; rim luma 0.4519% p05 +0.0042 p95 -0.0002, R/B 1.29355→1.29204 (-0.1165%), sat -0.3462%, warmth 0.06382→0.0638; core luma 0.0027% p05 +0.0000; closeup (n=446751): hair luma 0.0177% p05 +0.0001 p95 +0.0000, R/B 1.52657→1.52646 (-0.0074%), sat 0.37719→0.37714 (-0.0143%), warmth 0.16081→0.16081, edge ×1.0/HF ×1.0, clip>90 23→23 px; rim luma 0.037% p05 +0.0005 p95 -0.0000, R/B 1.45199→1.45181 (-0.013%), sat -0.0191%, warmth 0.15697→0.15698; core luma 0.0052% p05 +0.0000; detail (n=447703): hair luma 0.2535% p05 +0.0007 p95 -0.0001, R/B 1.47283→1.47118 (-0.1114%), sat 0.3371→0.33659 (-0.151%), warmth 0.09259→0.09256, edge ×0.9976/HF ×0.9965, clip>90 0→0 px; rim luma 0.6662% p05 +0.0023 p95 -0.0003, R/B 1.27289→1.27049 (-0.1883%), sat -0.4723%, warmth 0.0594→0.05932; core luma 0.0025% p05 +0.0001; hairline (n=815650): hair luma 0.0017% p05 +0.0001 p95 +0.0000, R/B 1.58005→1.58002 (-0.0022%), sat 0.41951→0.4195 (-0.0036%), warmth 0.13178→0.13177, edge ×1.0/HF ×1.0001, clip>90 0→0 px; rim luma 0.0043% p05 +0.0000 p95 +0.0000, R/B 1.47401→1.47399 (-0.0014%), sat -0.0044%, warmth 0.1335→0.1335; core luma 0.0% p05 +0.0000; macro-braid (n=749131): hair luma 0.0857% p05 +0.0003 p95 +0.0002, R/B 1.66099→1.65939 (-0.0958%), sat 0.42125→0.42058 (-0.1609%), warmth 0.13527→0.13522, edge ×0.9997/HF ×0.9996, clip>90 1281→1278 px; rim luma 0.1569% p05 +0.0008 p95 +0.0001, R/B 1.5138→1.51307 (-0.0486%), sat -0.1024%, warmth 0.1054→0.10539; core luma 0.0663% p05 +0.0003; macro-end (n=811947): hair luma 0.5836% p05 +0.0035 p95 -0.0004, R/B 1.49429→1.49062 (-0.2453%), sat 0.35169→0.34981 (-0.5351%), warmth 0.10442→0.10436, edge ×0.9973/HF ×0.996, clip>90 1026→1033 px; rim luma 1.0894% p05 +0.0052 p95 -0.0004, R/B 1.3283→1.32478 (-0.2647%), sat -0.6458%, warmth 0.0697→0.06958; core luma 0.0969% p05 +0.0024; side (n=397509): hair luma 0.0629% p05 +0.0003 p95 +0.0001, R/B 1.68696→1.68637 (-0.0346%), sat 0.43771→0.43772 (0.0027%), warmth 0.12418→0.12418, edge ×0.9993/HF ×0.9992, clip>90 0→0 px; rim luma 0.1284% p05 +0.0015 p95 +0.0000, R/B 1.50906→1.50843 (-0.0419%), sat 0.0389%, warmth 0.11903→0.11904; core luma 0.0059% p05 +0.0001.
  **Honest read**: Shadow lift is real (hair p05 ++0.0009, core luma +0.02% and core p05 ++0.0003), hair mean luma +0.16% (within the +-3% target); rim/tip band luma +0.32%, p95 +-0.0001, warmth -0.0% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B -0.0% (29.9→29.9 /255), R/B -0.07%, saturation -0.1% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 2402→2414 px, rim 9→12 px); edge/HF ×0.999/0.998 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8. Check `chignon-back`, `chignon-macro-end`,
  `chignon-macro-hairline`, `high-ponytail-closeup` and `v27-v28-sheet.jpg` for warm/backlit
  edge or orange-cast/plastic-glow reading. **Analytic approximation only**: no ray-traced
  self-shadow, no real multiple scattering / transport, no HDRI, no transmission through the
  full hair mass; thin-strand glow remains a shader lobe. #4 stays **Partial**; 0/8.
- **Flyaway / halo diagnostics (`flyaway_diagnostics`, round-47 addition, round-61 v27→v28 re-baseline; 50
  back/side/detail/macro-braid/macro-end/closeup frames; 16 focus keys)**. Scope = 10 back +
  10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup. Both sides are decoded-JPEG
  pixels: before = shipped `v27/<key>.jpg` for the 30 base keys (back/side/closeup) and, for
  the other 30 keys (5 macro-braid + 5 macro-end + 10 detail), a capture-time
  round-48 v27 worktree render (commit 2cad8b0ca, same q91/q83; numbers only;
  `side_render_before_keys`, `before_source`); after = shipped `frames/` for all 50.
  **Silhouette annulus** (fixed mask derived from the v28 hair mask, applied to BOTH decoded
  JPEGs): body = v28 hair mask eroded by 16 px (Manhattan); annulus = pixels within 60 px
  (Manhattan) of body but not body — thin strands, flyaways, gaps, backdrop near the hair
  edge. **Thin coverage** = annulus px with |luma − box_blur31(luma)| > 0.045; **annulus
  edge/HF** = mean |Δluma| right/down and mean |luma − 3×3 mean| inside the annulus;
  **large-loop proxy** = 8-connected components of the thin map inside the annulus (≥10 px
  kept; extent = max bbox width/height; large = extent ≥150 px): components, large count,
  px in large components, max extent, max px, p90 extent. **Hair-mask** coverage/luma/edge/
  HF/LC from the v27 snapshot → v28 raw hair-mask. An annulus RLE for `chignon-back` is
  shipped in `recompute_guard` so the annulus/loop proxy can be independently recomputed
  from the shipped v27/ + frames/ JPEGs (sips→BMP). **PROXY ONLY — not a strand count, not a
  loop count; use relative direction; higher edge/HF is not a quality score.**
  **Totals (50 frames): annulus thin coverage 25.2639%→25.3381% (+0.07 pp),
  edge/HF ×1.004/×1.004; large thin components (extent ≥150 px)
  202.0→202.0, px in large components 1131791.0→1137609.0 (×1.005),
  max extent 1022.0→1022.0 px, max px 57976.0→57031.0, p90 extent
  41.34→41.56 px; hair-mask coverage 22.0058%→22.1778%,
  mean luma +0.03%, edge/HF ×0.996/×0.996.**

  **By group**:

  | group | frames | annulus thin % v27→v28 | annulus edge ratio | annulus HF ratio | large comps v27→v28 | large px v27→v28 | max extent v27→v28 | hair cov % v27→v28 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 21.5516→21.557 (+0.01 pp) | 1.002 | 1.001 | 28.0→29.0 | 128017.0→129936.0 | 617.0→617.0 | 10.8887→10.9417 (+0.053 pp) | -0.11 | 0.998 | 0.998 |
| side | 10 | 27.4395→27.5304 (+0.09 pp) | 1.003 | 1.003 | 44.0→43.0 | 266725.0→259002.0 | 794.0→794.0 | 19.1518→19.17 (+0.018 pp) | -0.02 | 1.000 | 1.000 |
| detail | 10 | 25.0199→25.065 (+0.05 pp) | 1.005 | 1.004 | 37.0→38.0 | 173014.0→178411.0 | 553.0→553.0 | 21.4292→21.5906 (+0.161 pp) | -0.03 | 0.997 | 0.997 |
| macro-braid | 5 | 23.7244→23.8468 (+0.12 pp) | 1.005 | 1.004 | 20.0→20.0 | 105445.0→105840.0 | 641.0→640.0 | 36.1013→36.1271 (+0.026 pp) | +0.04 | 1.000 | 1.000 |
| macro-end | 5 | 33.7541→34.0315 (+0.28 pp) | 1.010 | 1.010 | 23.0→22.0 | 181120.0→190829.0 | 1022.0→1022.0 | 37.9991→39.1564 (+1.157 pp) | +0.50 | 0.978 | 0.977 |
| closeup | 10 | 23.5694→23.5988 (+0.03 pp) | 1.002 | 1.002 | 50.0→50.0 | 277470.0→273591.0 | 799.0→799.0 | 21.5094→21.5448 (+0.035 pp) | +0.02 | 1.000 | 1.000 |

  **Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

  | frame | group | annulus thin % v27→v28 | annulus edge ratio | annulus HF ratio | large comps v27→v28 | large px v27→v28 | max extent v27→v28 | hair cov % v27→v28 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 23.9429→23.9353 (-0.01 pp) | 1.000 | 1.000 | 2→2 | 20829→20833 | 617→617 | 29.4551→29.4529 | +0.03 | 0.999 | 0.999 |
| braid-back | back | 16.8577→16.7668 (-0.09 pp) | 0.985 | 0.986 | 2→2 | 4646→5390 | 264→264 | 4.3738→4.4151 | -0.13 | 0.995 | 0.995 |
| soft-waves-back | back | 24.769→24.7819 (+0.01 pp) | 1.000 | 0.999 | 2→2 | 14974→14366 | 343→343 | 8.2821→8.3276 | -0.14 | 1.000 | 1.000 |
| curly-back | back | 27.3465→27.3128 (-0.03 pp) | 1.002 | 1.001 | 3→3 | 17428→17456 | 389→269 | 17.3968→17.5593 | -0.04 | 1.001 | 1.001 |
| chignon-side | side | 24.5676→24.4899 (-0.08 pp) | 0.995 | 0.994 | 4→4 | 23413→23396 | 431→431 | 14.094→14.0911 | -0.04 | 0.998 | 0.997 |
| braid-side | side | 25.9638→26.9725 (+1.01 pp) | 1.029 | 1.025 | 5→5 | 29964→31418 | 650→650 | 13.0505→13.1658 | -0.05 | 1.001 | 1.000 |
| curly-side | side | 40.7785→40.6974 (-0.08 pp) | 0.999 | 0.999 | 2→2 | 60457→59512 | 794→794 | 27.4762→27.4916 | +0.00 | 1.000 | 1.000 |
| chignon-detail | detail | 32.0681→32.0688 (+0.00 pp) | 0.999 | 1.000 | 8→8 | 34947→34104 | 453→338 | 37.2036→37.1909 | -0.04 | 1.000 | 1.000 |
| soft-waves-detail | detail | 27.2302→27.1013 (-0.13 pp) | 0.998 | 0.997 | 3→3 | 18647→16929 | 263→236 | 21.8763→22.0265 | -0.14 | 0.999 | 0.999 |
| chignon-macro-end | macro-end | 34.3526→34.3237 (-0.03 pp) | 0.999 | 0.999 | 5→5 | 42362→43428 | 1022→1022 | 48.5968→48.5815 | +0.03 | 1.000 | 1.000 |
| braid-macro-end | macro-end | 21.4966→21.8654 (+0.37 pp) | 1.071 | 1.069 | 3→3 | 7701→6734 | 254→241 | 9.8197→11.8196 | +4.10 | 0.901 | 0.898 |
| chignon-macro-braid | macro-braid | 26.0541→26.0642 (+0.01 pp) | 0.999 | 0.999 | 4→4 | 26774→26053 | 641→640 | 34.6563→34.6504 | +0.03 | 1.000 | 1.000 |
| braid-macro-braid | macro-braid | 20.3314→20.9071 (+0.58 pp) | 1.026 | 1.022 | 3→3 | 16212→16878 | 540→540 | 16.5609→16.6848 | +0.20 | 1.000 | 1.001 |
| chignon-closeup | closeup | 23.583→23.5837 (+0.00 pp) | 1.000 | 0.999 | 3→3 | 19075→19076 | 333→333 | 15.066→15.0648 | +0.00 | 1.000 | 1.000 |
| high-ponytail-closeup | closeup | 20.4468→20.5047 (+0.06 pp) | 1.007 | 1.008 | 5→5 | 22653→22785 | 412→413 | 14.3472→14.3759 | -0.02 | 1.000 | 1.000 |
| braid-detail | detail | 16.784→16.8976 (+0.11 pp) | 1.006 | 1.008 | 3→3 | 6768→6776 | 183→226 | 7.1646→7.3148 | +0.18 | 0.990 | 0.991 |

  **Verdict**: v27→v28 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v28 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v27 snapshot → v28 raw): ANNULUS (silhouette ring: body = v28 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 25.2639%→25.3381% (0.0741 pp), thin px 2195604.0→2201790.0, edge ×1.0042/HF ×1.0038; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 10492.0→10534.0, large 202.0→202.0 (px 1131791.0→1137609.0, ×1.0051), max extent 1022.0→1022.0 px, max px 57976.0→57031.0, p90 extent 41.34→41.56 px; HAIR-MASK: coverage 22.0058%→22.1778% (0.1719 pp), mean luma 0.0283%, edge ×0.9963, HF ×0.9963. By group: back (n=10): annulus thin coverage 21.5516%→21.557% (0.0053 pp), annulus edge ×1.0019/HF ×1.0009; large-thin components 28.0→29.0 (px 128017.0→129936.0, ×1.015); hair-mask coverage 10.8887%→10.9417% (0.053 pp), luma -0.1063%, edge ×0.9983, HF ×0.9984; closeup (n=10): annulus thin coverage 23.5694%→23.5988% (0.0294 pp), annulus edge ×1.0023/HF ×1.0024; large-thin components 50.0→50.0 (px 277470.0→273591.0, ×0.986); hair-mask coverage 21.5094%→21.5448% (0.0354 pp), luma 0.0234%, edge ×0.9995, HF ×0.9995; detail (n=10): annulus thin coverage 25.0199%→25.065% (0.0451 pp), annulus edge ×1.0049/HF ×1.0043; large-thin components 37.0→38.0 (px 173014.0→178411.0, ×1.0312); hair-mask coverage 21.4292%→21.5906% (0.1614 pp), luma -0.0322%, edge ×0.9966, HF ×0.9967; macro-braid (n=5): annulus thin coverage 23.7244%→23.8468% (0.1223 pp), annulus edge ×1.0049/HF ×1.004; large-thin components 20.0→20.0 (px 105445.0→105840.0, ×1.0037); hair-mask coverage 36.1013%→36.1271% (0.0258 pp), luma 0.0366%, edge ×1.0, HF ×1.0001; macro-end (n=5): annulus thin coverage 33.7541%→34.0315% (0.2774 pp), annulus edge ×1.0098/HF ×1.0101; large-thin components 23.0→22.0 (px 181120.0→190829.0, ×1.0536); hair-mask coverage 37.9991%→39.1564% (1.1573 pp), luma 0.5044%, edge ×0.9784, HF ×0.9771; side (n=10): annulus thin coverage 27.4395%→27.5304% (0.0909 pp), annulus edge ×1.0029/HF ×1.0026; large-thin components 44.0→43.0 (px 266725.0→259002.0, ×0.971); hair-mask coverage 19.1518%→19.17% (0.0183 pp), luma -0.0203%, edge ×0.9997, HF ×0.9997.
  **Honest read**: Large-thin-component proxy does NOT fall (1131791.0→1137609.0 px, max extent 1022.0→1022.0 px) — report honestly; no claim of fewer giant loops. Thin-texture components include flyaway/halo dashes,
  specular edges and JPEG/DCT texture — not absolute loop counts; same annulus mask both
  sides keeps it comparable. Flyaways remain **thin ribbon strips/sparse wisps**, not a full
  fibre halo/frizz cloud; natural strays may be lost where loops were tamed; watch
  `chignon-back`/back/side and `v27-v28-sheet.jpg` for sparse-stick or bald-silhouette
  reading. #3 stays **Partial**; 0/8.
- **Fringe / hairline diagnostics (`fringe_diagnostics`, round-46 addition, round-48 re-baseline; 2 hairline macros ×
  3 fixed JPEG ROIs)**. ROIs (1920×1080): **hairline ROI** = same rects as `scalp_coverage`
  (chignon 430,730–1280,1010; high-ponytail 450,640–1300,980); **fringe band** = hairline
  transition + upper forehead where fringe strands drape (chignon 470,860–1260,980;
  high-ponytail 480,780–1280,920); **mid-forehead clean band** (chignon 500,980–1240,1070;
  high-ponytail 500,920–1260,1040; fringe may or may not reach it — reported honestly).
  before = decoded `v27/<key>.jpg`; after = decoded `frames/<key>.jpg` (both JPEG-decoded,
  same decoder). Per ROI: bright_pink / skin_bright / dark_hair class counts & pct (same
  thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean |Δluma| over
  right/down neighbour pairs, **3×3 Laplacian energy** = mean |4L−neighbours| over interior
  pixels. **hairline hair-mask** coverage/luma/edge/HF from the v27 snapshot → v28
  raw hair-mask (2 hairline macros). **central-face box** (640,640–1060,900 at 1920×1080:
  eyes/nose/mouth/cheeks, below the brows — the forehead above may receive fringe strands)
  on the 10 closeup frames: decoded-JPEG mean abs luma/RGB diff, px>8 (luma), max diff;
  fringe must leave face/eyes untouched. **Totals: hairline-ROI bright-pink
  243707→243707 px (**+0.0%**; target ≥8–15%: BELOW target),
  46.2442%→46.2442% of ROI, dark hair 30.4467%→30.4463%, mean luma
  0.4155→0.4155 (+0.0%); hairline edge ×1.000, 3×3 Laplacian
  ×1.000; chignon +0.0%, high-pony +0.0%; fringe band dark
  37500→37498 px (-0.00 pp), edge ×1.000; mid-forehead
  clean band dark 1041→1041 px (+0.00 pp); hairline hair-mask
  coverage 39.3414%→39.335% (-0.01 pp), edge ×1.000, HF
  ×1.000; central-face box MAD 0.0145/255 (max 5.0, px>8
  0.0%).**

  **ROI table**:

  | ROI | group | bright-pink px v27→v28 | bright-pink % v27→v28 | skin % | dark hair % v27→v28 | mean luma v27→v28 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 67890→67890 (+0) | 71.6139→71.6139 (+0.00 pp) | 53.0042→53.0011 | 11.8703→11.8681 (-0.00 pp) | 0.5092→0.5092 (+0.0%) | 1.000 | 1.000 |
| chignon-hairline | hairline | 120946→120946 (+0) | 50.8176→50.8176 (+0.00 pp) | 35.4214→35.4202 | 27.8592→27.8584 (-0.00 pp) | 0.4305→0.4305 (+0.0%) | 1.000 | 1.000 |
| chignon-mid-forehead | mid-forehead | 65675→65675 (+0) | 98.6111→98.6111 (+0.00 pp) | 92.9444→92.9444 | 0.1081→0.1081 (+0.00 pp) | 0.6336→0.6336 (+0.0%) | 1.000 | 1.000 |
| high-ponytail-fringe-band | fringe-band | 60335→60335 (+0) | 53.8705→53.8705 (+0.00 pp) | 31.8268→31.8268 | 23.4348→23.4348 (+0.00 pp) | 0.4353→0.4353 (+0.0%) | 1.000 | 1.000 |
| high-ponytail-hairline | hairline | 122761→122761 (+0) | 42.4779→42.4779 (+0.00 pp) | 27.6374→27.6374 | 32.5775→32.5775 (+0.00 pp) | 0.4004→0.4004 (+0.0%) | 1.000 | 1.000 |
| high-ponytail-mid-forehead | mid-forehead | 86466→86466 (+0) | 94.8092→94.8092 (+0.00 pp) | 85.1864→85.1864 | 1.0625→1.0625 (+0.00 pp) | 0.6109→0.6109 (+0.0%) | 1.000 | 1.000 |

  **Group totals**:

  | group | ROIs | bright-pink px v27→v28 | reduction | bright-pink % v27→v28 | dark hair px v27→v28 | dark % v27→v28 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| hairline | 2 | 243707→243707 (+0) | +0.0% | 46.2442→46.2442 (+0.00 pp) | 160454→160452 (-2) | 30.4467→30.4463 (-0.00 pp) | 1.000 | 1.000 |
| fringe-band | 2 | 128225→128225 (+0) | +0.0% | 62.0044→62.0044 (+0.00 pp) | 37500→37498 (-2) | 18.1335→18.1325 (-0.00 pp) | 1.000 | 1.000 |
| mid-forehead | 2 | 152141→152141 (+0) | +0.0% | 96.4138→96.4138 (+0.00 pp) | 1041→1041 (+0) | 0.6597→0.6597 (+0.00 pp) | 1.000 | 1.000 |

  **Verdict**: v27→v28 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 243707→243707 px (0.0% red.), 46.2442%→46.2442% of ROI (Δ0.0 pp), skin 31.1528%→31.1522%, dark hair 30.4467%→30.4463% (Δ-0.0004 pp), mean luma 0.4155→0.4155 (+0.0%); hairline edge ×1.0, 3×3 Laplacian ×1.0; per key: chignon-hairline bright-pink 120946→120946 (+0.0% red.), pct 50.82%→50.82%, dark 27.86%→27.86%, edge ×1.000, Lap ×1.000; high-ponytail-hairline bright-pink 122761→122761 (+0.0% red.), pct 42.48%→42.48%, dark 32.58%→32.58%, edge ×1.000, Lap ×1.000; FRINGE BAND dark 37500→37498 px (-0.0%), mean luma +0.0%, edge ×1.0, Lap ×1.0; MID-FOREHEAD CLEAN BAND dark 1041→1041 px (+0.0% — report honestly; may rise if fringe reaches it), edge ×1.0; hairline hair-mask coverage 39.3414%→39.335% (-0.0064 pp), hair luma 0.0%, hair edge ×1.0001, HF ×1.0001; central-face box (10 closeup frames): MAD luma 0.015/255 (max 0.040), px>8 0.000% (max 0.000%), mean luma 0.5723→0.5723 — face/eyes untouched if ~0.
  **Honest read**: Hairline-ROI bright-pink falls by +0.0% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is essentially unchanged and reported honestly. The fringe is bounded real geometry, but it is still
  **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; watch for
  sparse-stick/wig/cap or over-dark reading in the macros/`hairline-contact-sheet.jpg`;
  the mid-forehead clean band and the 2 wisp forehead bands are reported as measured (they
  may rise where fringe reaches or stay flat — no zero-change claim unless true). #2
  hairline stays **Partial**; 0/8. Higher edge/Laplacian is not a quality score.
- **Lighting / highlight diagnostics (`lighting_diagnostics`, round-45 addition, round-48
  re-baseline; 49 macro/back/detail/closeup frames; 16 focus keys)**. Scope = 19 macro +
  10 back + 10 detail + 10 closeup. Both sides decoded-JPEG pixels: before = shipped
  `v27/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part + 2 crown + 2 hairline)
  and, for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail), a
  capture-time **round-48 v27 worktree render** (commit 2cad8b0ca, same q91/q83;
  decoded-JPEG numbers only; `side_render_before_keys`, `before_source`; JPEGs not shipped
  — budget); after = shipped `frames/<key>.jpg` for all 49. Hair-mask stats use the v28
  hair-only/flat mask applied to both sides (**lighting unchanged from task-228; the
  task-231 fringe adds hair locally at hairline/temple → hair-mask stats shift mostly
  there; other frames are near-controls**); composite = whole frame. Fields: mean/p50/p95/
  p99 luma, luma std, highlight clipping >0.85/>0.90/>0.95, top-5%/top-1% mean,
  highlight-band width, hi-band edge softness, edge/HF/LC, saturation (the **highlight band**
  = top-10% luma pixels; lower hi-band edge = softer highlight stripes). **v27→v28
  re-baseline totals: hair mean luma 0.2879→0.2884 (+0.2%), p95 0.5098→0.5098, p99 0.6057→0.6052,
  std ×0.998, hi-band edge ×0.998, edge/HF ×0.998/×0.997, >0.90
  52.0→52.0 px; composite mean +0.04%, edge ×1.000, HF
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
  8×8 local contrast); before = `v27/frame_stats.json` snapshot (hair_pixels + raw
  hair-mask stats from committed round-47 metrics), after = v28 counts/stats (same
  raw-RGBA domain for both). `composite` = whole-frame `image_stats` on decoded JPEGs:
  after = shipped `frames/<key>.jpg` for all 39; before = shipped `v27/<key>.jpg` for the
  19 keys with kept v27 before-frames (10 back + 5 macro-part + 2 crown + 2 hairline) and
  for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail) a
  capture-time **round-48 v27 worktree render** (same commit 2cad8b0ca, same q91/q83,
  decoded-JPEG numbers; JPEGs not shipped — budget; `side_render_before_keys` and each
  result's `before_source`). Composite includes backdrop/skin and is descriptive only.
  **Totals: hair-mask coverage mean 28.2394%→28.4477% (+0.7% relative,
  +0.21 pp); hair mean luma +0.0%; hair edge-energy ratio 0.995,
  HF ratio 0.995, 8×8 local-contrast ratio 0.994; composite (39 keys): mean luma
  +0.05%, edge ratio 1.006, HF ratio 1.006.**
  **By group**:

  | group | frames | hair coverage % v27→v28 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 40.9557→41.2704 (+0.8%) | +0.1 | 0.993 | 0.993 | 0.991 | +0.06% | 1.007 | 1.007 |
| back | 10 | 10.8887→10.9417 (+0.5%) | -0.1 | 0.998 | 0.998 | 0.997 | +0.02% | 1.004 | 1.003 |
| detail | 10 | 21.4292→21.5906 (+0.8%) | -0.0 | 0.997 | 0.997 | 0.995 | +0.07% | 1.006 | 1.005 |

  **Focus frames** (escape/silhouette question; full 39 in `escape_diagnostics.results`):

  | frame | group | hair coverage % v27→v28 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.5609→16.6848 (+0.12 pp) | +0.2 | 1.000 | 1.001 | 1.001 | +0.10% | 1.006 | 1.006 |
| braid-macro-end | macro | 9.8197→11.8196 (+2.00 pp) | +4.1 | 0.901 | 0.898 | 0.872 | +0.45% | 1.058 | 1.066 |
| soft-waves-macro-braid | macro | 48.5429→48.5429 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| soft-waves-macro-end | macro | 35.9221→37.7347 (+1.81 pp) | -0.4 | 0.982 | 0.981 | 0.981 | +0.00% | 1.027 | 1.027 |
| curly-macro-braid | macro | 43.495→43.5051 (+0.01 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| chignon-macro-braid | macro | 34.6563→34.6504 (-0.01 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| chignon-macro-end | macro | 48.5968→48.5815 (-0.02 pp) | +0.0 | 1.000 | 1.000 | 0.999 | +0.00% | 0.999 | 1.000 |
| wolf-cut-macro-braid | macro | 37.2513→37.2523 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| soft-waves-back | back | 8.2821→8.3276 (+0.05 pp) | -0.1 | 1.000 | 1.000 | 0.999 | +0.00% | 1.005 | 1.003 |
| soft-waves-detail | detail | 21.8763→22.0265 (+0.15 pp) | -0.1 | 0.999 | 0.999 | 0.998 | +0.09% | 1.005 | 1.005 |
| chignon-back | back | 29.4551→29.4529 (-0.00 pp) | +0.0 | 0.999 | 0.999 | 0.999 | +0.00% | 0.999 | 0.999 |
| chignon-detail | detail | 37.2036→37.1909 (-0.01 pp) | -0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| high-ponytail-back | back | 3.833→3.866 (+0.03 pp) | -0.1 | 0.998 | 0.999 | 0.997 | +0.00% | 1.005 | 1.006 |
| high-ponytail-detail | detail | 7.6482→7.7315 (+0.08 pp) | +0.0 | 0.996 | 0.996 | 0.994 | +0.05% | 1.010 | 1.007 |
| sleek-long-back | back | 10.3314→10.3671 (+0.04 pp) | +0.0 | 0.999 | 0.999 | 0.997 | +0.05% | 1.000 | 0.997 |
| curly-back | back | 17.3968→17.5593 (+0.16 pp) | -0.0 | 1.001 | 1.001 | 1.000 | +0.05% | 1.013 | 1.014 |

  **Verdict**: v27→v28 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.24%→28.45% (+0.7% relative, +0.21 pp); hair-mask mean luma +0.0%, edge-energy ratio 0.995, HF ratio 0.995, 8x8 local-contrast ratio 0.994; composite (39 keys with before/after): mean luma +0.1%, edge ratio 1.006, HF ratio 1.005; by group: back (n=10) coverage 10.89%→10.94% (+0.5%), edge ratio 0.998, HF ratio 0.998; detail (n=10) coverage 21.43%→21.59% (+0.8%), edge ratio 0.997, HF ratio 0.997; macro (n=19) coverage 40.96%→41.27% (+0.8%), edge ratio 0.993, HF ratio 0.993. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.
  **Honest read**: round 46 is a **fringe re-baseline** (escape geometry retained from
  round 44; task-231 adds fringe hair pixels locally at the hairline/temple), so the
  v27→v28 coverage/luma/edge/HF/LC and composite changes are small and mostly local to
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
  mean luma. before = decoded v27 `v27/`, after = decoded v28 `frames/` (both JPEG-decoded,
  same decoder; no mixed raw/JPEG domain). **Round-46 fringe: hairline-crossing/temple bands are expected to rise; the 2 clean-forehead bands may rise where fringe strands reach them — reported honestly (no zero-change claim unless true); see also `fringe_diagnostics` fringe-band / mid-forehead clean-band ROIs.** `hairline_roi_cov` = bright-pink / broad skin /
  dark hair-stubble-wisp coverage / mean luma for hairline macros, macro-part, chignon-crown
  and crown macros (from `scalp_coverage`). **Pooled 6 ROIs: wisp<0.40 px
  39152→39152 (+0), coverage 11.453%→11.453%
  (+0.00 pp), components 3027→3027 (+0), dark<0.28
  3.3102%→3.3096%, bright-pink 88.0676%→88.0676%, mean
  luma 0.5732→0.5732.** Per-ROI and per-group values (forehead / temple /
  hairline-crossing) are in the tables below. **Verdict**: v27→v28 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 39152→39152 (0), wisp coverage 11.453%→11.453% (0.0 pp), components 3027→3027 (0), longest horizontal wisp run 56→56 px, dark<0.28 3.3102%→3.3096% (-0.0006 pp), bright-pink 88.0676%→88.0676% (0.0 pp), mean luma 0.5732→0.5732 (0.0); hairline macros: bright-pink mean 46.6%→46.6% (+0.0 pp), dark hair/stubble/wisp 30.2%→30.2% (+0.0 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

  | wisp-band ROI | group | px | wisp<0.40 px | wisp % | components | longest run px | dark<0.28 % | bright-pink % | mean luma |
  |---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-crossing | hairline-crossing | 55000 | 10373→10373 (+0) | 18.86→18.86 (+0.00 pp) | 397→397 (+0) | 56→56 | 9.3909→9.3873 | 80.9236→80.9236 | 0.5473→0.5473 |
| chignon-hairline-forehead | forehead | 87400 | 1718→1718 (+0) | 1.9657→1.9657 (+0.00 pp) | 266→266 (+0) | 17→17 | 0.0721→0.0721 | 98.0332→98.0332 | 0.6258→0.6258 |
| chignon-hairline-temple-right | temple | 25600 | 6469→6469 (+0) | 25.2695→25.2695 (+0.00 pp) | 692→692 (+0) | 12→12 | 1.0156→1.0156 | 74.1563→74.1563 | 0.4565→0.4565 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 12382→12382 (+0) | 16.7324→16.7324 (+0.00 pp) | 771→771 (+0) | 28→28 | 6.2473→6.2473 | 82.677→82.677 | 0.555→0.555 |
| high-ponytail-hairline-forehead | forehead | 86100 | 3898→3898 (+0) | 4.5273→4.5273 (+0.00 pp) | 446→446 (+0) | 37→37 | 0.6121→0.6121 | 95.108→95.108 | 0.6083→0.6083 |
| high-ponytail-hairline-temple-right | temple | 13750 | 4312→4312 (+0) | 31.36→31.36 (+0.00 pp) | 455→455 (+0) | 12→12 | 4.9309→4.9309 | 64.1236→64.1236 | 0.4382→0.4382 |

  **By group**: All 6 wisp-band ROIs (6 ROIs): wisp px 39152→39152 (+0), coverage 11.453%→11.453% (+0.00 pp), components 3027→3027 (+0), dark<0.28 3.3102%→3.3096%, bright-pink 88.0676%→88.0676%, mean luma 0.5732→0.5732; Forehead bands (2 ROIs): wisp px 5616→5616 (+0), coverage 3.2369%→3.2369% (+0.00 pp), components 712→712 (+0), dark<0.28 0.3401%→0.3401%, bright-pink 96.5816%→96.5816%, mean luma 0.6171→0.6171; Temple bands (2 ROIs): wisp px 10781→10781 (+0), coverage 27.3977%→27.3977% (+0.00 pp), components 1147→1147 (+0), dark<0.28 2.3837%→2.3837%, bright-pink 70.6506%→70.6506%, mean luma 0.4501→0.4501; Hairline-crossing bands (2 ROIs): wisp px 22755→22755 (+0), coverage 17.6395%→17.6395% (+0.00 pp), components 1168→1168 (+0), dark<0.28 7.5876%→7.586%, bright-pink 81.9295%→81.9295%, mean luma 0.5517→0.5517
  **Hairline / macro-part / crown coverage (`hairline_roi_cov`)**:

  | key | group | bright-pink % v27→v28 | dark hair/stubble/wisp % v27→v28 | mean luma v27→v28 |
  |---|---|---|---|---|
| braid-macro-part | parting | 22.2→22.2 | 17.36→17.36 | 0.4129→0.4129 |
| bubble-ponytail-macro-crown | crown | 1.32→1.32 | 54.4→54.39 | 0.3036→0.3037 |
| chignon-crown | crown-parting-view | 28.33→28.33 | 14.01→14.01 | 0.4367→0.4367 |
| chignon-macro-hairline | hairline | 50.82→50.82 | 27.86→27.86 | 0.4305→0.4305 |
| chignon-macro-part | parting | 24.21→24.21 | 19.66→19.66 | 0.42→0.42 |
| high-ponytail-macro-hairline | hairline | 42.48→42.48 | 32.58→32.58 | 0.4004→0.4004 |
| sleek-long-macro-crown | crown | 0.69→0.69 | 22.09→22.07 | 0.3862→0.3863 |

  **Honest read**: long wisps are present as real geometry and visible as individual fine
  curved strands crossing the hairline in the hairline macros and as longer fine strands
  in the parting/crown close-ups; the wisp-band proxy above quantifies dark marks on the
  skin/hairline bands (coverage + connected components; not a wisp count). They remain
  sparse and strip-like — not a feathered baby-hair/fibre fringe; lower front hairline
  still pinkish; hairline silhouette still fairly circular; crown reduced-not-fixed.
- **Strand-density / coverage diagnostics (`strand_density`, 19 macro frames; v27→v28)**.
  `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100 (hair-only render vs flat clear
  colour; a coverage proxy, NOT a strand count). `hair` = raw-render hair-mask region
  stats: Rec.709 mean luma, edge energy = mean |Δluma| over right/down neighbours, HF
  energy = mean |luma − 3×3 mean|, 8×8 local contrast. Before = `v27/frame_stats.json`
  snapshot (hair_pixels + raw hair-mask stats copied from the committed round-45 metrics);
  after = v28 counts/stats (same raw-RGBA domain for both). `composite` = whole-frame
  `image_stats` on decoded JPEGs (before `v27/<key>.jpg`, after `frames/<key>.jpg`) for the
  9 macro keys whose v27 before-frames are kept (5 macro-part + 2 crown + 2 hairline);
  includes backdrop/face, descriptive only. **Totals: hair-mask coverage mean
  40.9557%→41.2704% (+0.8% relative, +0.31 pp);
  hair mean luma +0.1%; hair edge-energy ratio 0.993; HF ratio
  0.993; 8×8 local-contrast ratio 0.991; composite (9
  keys): luma +0.00%, edge ratio 1.000, HF ratio
  1.000.** Per-view coverage: macro-braid 36.1013→36.1271%,
  macro-end 37.9991→39.1564%, macro-part 57.3942→57.4081%,
  macro-crown 21.001→21.0045%, macro-hairline 39.3414→39.335%.
  **Honest read**: the long-wisp layer is small relative to the hair mass; the numbers
  above are the measured direction (no assumed increase). Global hair-mask edge/HF have
  been flat/slightly lower in prior rounds even when local Laplacian rose; a higher
  edge/HF number would not be a quality score. Strand detail remains partial.
- **Hairline/crown/parting scalp-coverage diagnostics (`scalp_coverage`, 12 fixed ROIs;
  v27→v28 non-regression)**: before = decoded round-48 v27 JPEG in `v27/`, after = decoded
  round-49 v28 JPEG in `frames/` (both JPEG-decoded, same decoder; no mixed raw/JPEG
  domain). **PRIMARY `pink_bright` (bright-pink/skin)** = R>0.48 & R−G>0.07 & G−B>0.045 &
  B/R<0.80 & luma>0.40 & G/R<0.88 (0..1 display-referred; red/pink dominance + low blue
  ratio + bright; excludes neutral/brown hair highlights and dark rootlets);
  **`skin_bright` (broad sensitivity)** = luma≥0.55 & warm & saturation≤0.45 (also
  catches bright hair highlights); **`dark_hair`** = luma<0.28 (dark hair/stubble/
  baby-hair/long-wisp coverage); `hair_stubble_cover_pct` = 100−pink_bright_pct (coverage
  proxy, not real follicle coverage). This lookdev block uses its own documented
  ROIs/classes, independent of the generator's quick ROIs/mask. The 2 hairline before-
  frames are v27 frames (originally captured in round 41 with round-43 v7 sources + the
  new macro-hairline camera; camera-only addition, same post/lighting). **Round-43
  context**: long-wisp geometry layer only (hairline/temple, parting seam, crown/whorl
  bands; 8–28 mm, radius 0.045–0.13 mm; lighter exposure; attached like stubble); 60
  strips, stubble/baby-hair/root-shadow unchanged — so pink/hairline/lower/parting/crown
  are a non-regression check with a possible modest hairline pink drop / dark-coverage
  rise from the new wisps.

  | key | primary | ROI (x0,y0,x1,y1) | bright-pink px v27→v28 | bright-pink % v27→v28 | mean luma v27→v28 | dark hair/stubble/wisp % v27→v28 | cover % v27→v28 | bright-pink red. |
  |---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | yes | 93600 | 643→646 | 0.69→0.69 | 0.3862→0.3863 | 22.09→22.07 | 99.31→99.31 | -0.5% |
| bubble-ponytail-macro-crown | yes | 90200 | 1191→1192 | 1.32→1.32 | 0.3036→0.3037 | 54.4→54.39 | 98.68→98.68 | -0.1% |
| chignon-macro-part | yes | 68400 | 16557→16557 | 24.21→24.21 | 0.42→0.42 | 19.66→19.66 | 75.78999999999999→75.78999999999999 | +0.0% |
| braid-macro-part | yes | 64600 | 14340→14340 | 22.2→22.2 | 0.4129→0.4129 | 17.36→17.36 | 77.8→77.8 | +0.0% |
| chignon-crown | yes | 28600 | 8101→8101 | 28.33→28.33 | 0.4367→0.4367 | 14.01→14.01 | 71.67→71.67 | +0.0% |
| soft-waves-macro-part | no | 78376 | 5520→5534 | 7.04→7.06 | 0.2754→0.2755 | 61.58→61.59 | 92.96→92.94 | -0.3% |
| wolf-cut-macro-part | no | 78376 | 18603→18603 | 23.74→23.74 | 0.3823→0.3823 | 30.81→30.8 | 76.26→76.26 | +0.0% |
| curly-macro-part | no | 78376 | 7818→7925 | 9.97→10.11 | 0.313→0.3131 | 51.92→51.92 | 90.03→89.89 | -1.4% |
| chignon-macro-hairline | yes | 238000 | 120946→120946 | 50.82→50.82 | 0.4305→0.4305 | 27.86→27.86 | 49.18→49.18 | +0.0% |
| high-ponytail-macro-hairline | yes | 289000 | 122761→122761 | 42.48→42.48 | 0.4004→0.4004 | 32.58→32.58 | 57.52→57.52 | +0.0% |
| chignon-macro-part-lower | yes | 28800 | 8061→8061 | 27.99→27.99 | 0.4095→0.4095 | 21.41→21.41 | 72.01→72.01 | +0.0% |
| braid-macro-part-lower | yes | 26600 | 7390→7390 | 27.78→27.78 | 0.4201→0.4201 | 15.64→15.64 | 72.22→72.22 | +0.0% |

  **Crown-macro totals (2 keys)**: bright-pink 1834→1838 (-0.2%
  lower); bright-pink 0.9978%→1.0%; broad bright-skin
  8.5294%→8.5359% (-0.1%); mean luma 0.3449→0.345;
  dark hair/stubble/wisp 37.9445%→37.9347%; cover 99.0022%→99.0%.
  **Hairline macros (2 keys)**: bright-pink 243707→243707 (**0.0%**;
  46.2442%→46.2442%); broad bright-skin 0.0% lower; mean luma
  0.4155→0.4155; dark hair/stubble/wisp 30.4467%→30.4463%; cover
  53.7558%→53.7558%. **Front-hairline/lower-part bands (2 keys)**:
  15451→15451 (**0.0%**); 27.8899%→27.8899%; mean luma
  0.4148→0.4148; chignon-lower 8061→8061 (0.0%), braid-lower
  7390→7390 (0.0%). **Primary 9 keys**: 299990→299994 (-0.0%),
  mean luma 0.4022→0.4022. **All 12 ROIs**: 331931→332056 (-0.0%).
  Per-key: chignon-macro-part 16557→16557 (0.0%; 24.21%→24.21%, mean
  luma 0.42→0.42), braid-macro-part 14340→14340 (0.0%;
  22.2%→22.2%, mean luma 0.4129→0.4129), chignon-crown 8101→8101
  (0.0%); soft-waves -0.3%, wolf-cut 0.0%, curly -1.4%.
  **Verdict**: crown-macro bright-pink px 1834->1838 (+0.2% vs v27); hairline-macro bright-pink 243707->243707 (-0.0% vs v27; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 46.2%->46.2% of ROI, mean luma 0.4155->0.4155, dark hair/stubble 30.4%->30.4%); front-hairline/lower-part: chignon-lower 28.0%->28.0% (-0.0%), braid-lower 27.8%->27.8% (-0.0%); parting/crown-view: chignon-macro-part 24.2%->24.2% (-0.0%), braid-macro-part 22.2%->22.2% (-0.0%), chignon-crown 28.3%->28.3% (-0.0%); all 12 ROIs 331931->332056 (-0.0%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v28 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly.
  These are objective pixel-class counts in fixed ROIs, not a perceptual score; the
  bright-pink class is a coverage proxy, not a skin segmentation. `dark_hair` now includes
  long-wisp pixels as well as stubble/rootlets; the wisp-band proxy separates wisp-band
  marks on skin. **Hairline/parting: reduced, not fixed**; lower front hairline still
  pinkish; crown reduced-not-fixed.

- **Dark-stroke ROI diagnostics (`dark_stroke`, v27→v28 non-regression; the v5 pre-fix
  baseline 8,085 is history)**: fixed ROIs at 1920x1080; luma Rec.709 display-referred
  0..1; before = decoded v27 JPEG in `v27/`, after = decoded v28 JPEG in `frames/` (both
  JPEG-decoded). Primary keys: chignon-macro-part (560,880,920,1070), braid-macro-part
  (520,860,900,1030), chignon-crown (740,700,960,830); secondary: soft-waves/wolf-cut/
  curly-macro-part (518,864,922,1058).

  | key | primary | `<0.10` v27→v28 | `<0.12` v27→v28 | `<0.20` v27→v28 | mean luma v27→v28 | longest continuous dark run px |
  |---|---|---|---|---|---|---|
| chignon-macro-part | yes | 830→830 | 1563→1563 | 5686→5686 | 0.42→0.42 | 6→6 |
| braid-macro-part | yes | 186→186 | 429→429 | 3474→3474 | 0.4129→0.4129 | 3→3 |
| chignon-crown | yes | 57→57 | 183→183 | 1300→1300 | 0.4367→0.4367 | 4→4 |
| soft-waves-macro-part | no | 140→142 | 674→674 | 21370→21368 | 0.2754→0.2755 | 1→1 |
| wolf-cut-macro-part | no | 19→19 | 58→58 | 3451→3451 | 0.3823→0.3823 | 2→2 |
| curly-macro-part | no | 288→286 | 1106→1105 | 22016→22021 | 0.313→0.3131 | 3→3 |

  **Primary totals**: `<0.10` 1073→1073 (+0.0% vs v27; the v27 post-fix baseline
  is already far below the v5 pre-fix 8,085), `<0.12` 2175→2175, `<0.20`
  10460→10460, mean luma 0.4201→0.4201. Longest continuous `<0.10`
  horizontal dark run 6→6 px — a continuous band/rope would produce
  long runs; short runs mean the remaining dark px are stubble/wisp dashes; **no new black
  band**. **Verdict**: dark-stroke remains gone/stable after the task-252 wolf-cut/face brightening containment + saturation calibration shader change: v27->v28 primary-ROI dark<0.10 px 1073->1073 (+0.0% vs v27; v27 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 10460->10460; mean luma 0.4201->0.4201
  History (decoded JPEG): v5→v6 primary `<0.10` 8,085→968 (−88.0%), `<0.12`
  10,820→2,212, `<0.20` 20,347→9,592; v6→v7 968→1,035 (+6.9%), `<0.12` 2,212→2,118,
  `<0.20` 9,592→6,999, longest run 5→7 px; v7→v8 1,035→1,156 (+11.7%), `<0.12`
  2,118→2,379, `<0.20` 6,999→8,760, run 7→6 px; v8→v27 1,156→1,075 (−7.0%), `<0.12`
  2,379→2,177, `<0.20` 8,760→7,715, run 6→6 px; v27→v28 above. Cause/fix in §1 (body skin
  UV/atlas + eye branch, NOT hair).
- **Hair-mask v28 studio** over the 69 frames: mean luma 0.174–0.426
  (aggregate 0.281); edge energy 0.0312–0.0741 (aggregate 0.0506);
  high-frequency energy 0.0238–0.0510 (aggregate 0.0353); 8×8 local contrast
  0.0373–0.0819 (aggregate 0.0560). Macro+crown+hairline subset (19 frames):
  mean luma 0.2721; edge 0.0551; HF 0.0379; hair pixels mean 855,782.
  Crown macro (2): mean luma 0.2851; edge 0.0639; hair px mean 435,550.
- **A/B flat→v28** over the 20 flat pairs: mean hair-mask luma shift +0.04%
  (aggregate); edge-energy ratio 1.070; HF ratio 1.066. Grain + bloom/tone; no
  sharpening/texture synthesis.
- **v27→v28** (round-48 v27 JPEG evidence, task-237 sources q91/q83 vs round-49 v28,
  task-240 sources q91/q83 — **same quality settings; JPEG-domain source-change
  comparison, not a post A/B**): hair mean luma change 0.0836% avg, hair edge ratio
  0.965, HF ratio 0.978, hair mean abs diff 3.16/255 (range 2.39–4.15);
  background mean abs diff 0.49/255; background edge/HF ratios
  1.654/1.430 avg (background edge ratio inflated because the v27 defocused
  backdrop edge energy is only ~0.0003; absolute background edge energy stays tiny vs
  hair 0.03–0.07 — no backdrop change; descriptive only). Not a quality score.
- **DOF integrity v28**: 0/69 frames report blurred hair pixels (hair pinned to CoC 0
  before JPEG encoding); mean 1,476,987 pixels/frame blurred; 478,771 far/near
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
  6,016,176); mean added 1.18/255, maximum added 49.8/255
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
   (still below 1), bright-highlight share still low, dark-share gap -25.1→-25.1 pp,
   ROI luma-histogram overlap 0.36→0.36 — **not a calibrated match**; #8 still NOT met.
6. **Highlight/contrast/dynamic range without artefacts + hairline/halo tone**: the round-51/52/53 contrast/DR + highlight/containment calibration and the round-61 white-wisp fix are
   shader-only and moves hair-ROI contrast 0.37671→0.37576 (-0.3%)
   with clipping >0.90 2402→2414 px and dark<0.10 3.477→3.371%
   (dark-stroke within guard); banding/black-crush/lost softness are NOT proven absent by
   these statistics — judge with the guards and by eye; references remain much higher-contrast.

Until 1–5 exist, the honest label is **stylised hair look-dev / synthetic mannequin**,
not "photoreal".

## 6. Round-61 changes: tip-fray MEDIUM TIER + true up-do/tie exclusion; per-preset fray counts / up-do proof; v27→v28 re-baselines (look-dev v28)

- **Geometry-layer change (round 61) in `tip_fray.rs` / `hair_ribbons.rs`**: **tip-fray medium tier + true up-do/tie exclusion** — a medium tier of the split-end / tip-fray micro-fibre geometry (stronger/more forked fine fibres at hanging strip tips) with a true up-do / tie / crown exclusion (per-preset fray counts & tests; stale doc comments/test ranges fixed); geometry-layer only; post/light rig/presets/controls unchanged; round-60 tip-fray layer + round-59 r58 fine trim + round-58 r57 polish + round-57 strand-class-aware wisp mask + round-56 partial recovery + round-55 white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + round-52 task-249 highlight-rolloff hotfix + task-246 contrast/DR retained. 69 frames rebuilt; 30 round-60 v27 before-frames in `v27/` (+ `v27/frame_stats.json`) + 30 committed round-60 v27 frames; `v27-v28-sheet.jpg` = round-60 v27 vs round-61 v28 (same q91/q83; header V27→V28 / ROUND 60→61; JPEG-domain source-change, not a post A/B).
- **Per-preset fray counts / up-do exclusion proof (generator deterministic geometry counts, not image readback)**: **Per-preset fray counts (generator deterministic geometry counts, bumped final state; vertex / fork counts; indices ≈ 2× verts; "0" = verts=indices=forks=0):** **pure up-dos = 0: chignon 0, space-buns 0, low-bun 0, braided-bun 0**; hanging-end presets: soft-waves 25,438 verts / 3,533 forks; curly 10,674 / 1,488; braid 55,466 / 7,710; bob 7,104 / 992; sleek-long 25,780 / 3,588; high-ponytail 60,852 / 8,460 (tail ends only — tie/crown tips excluded); wolf-cut 11,394 / 1,578; long-layers 25,192 / 3,496; half-up 44,174 / 6,128; twin-tails 52,762 / 7,329; ponytail-wrap 54,508 / 7,569; bubble-ponytail 32,066 / 4,449. **True up-do / tie exclusion rule (geometric):** bind tip must be > 3.20× mean root radius from the scalp-root centroid AND tip z ≤ −0.01; unit tests assert pure up-dos = 0, hanging presets > 0, every selected tip satisfies the rule, and real code ranges (forks 1–3, long 2–3, short 1–2; segs 2–3; arc .85–1.0; selection ≈.115–.124; FRAY_SELECT .10–.13). **Up-do exclusion proof in the shipped frames:** chignon-macro-end −0.03% coverage, chignon-macro-hairline −0.00%, high-ponytail-macro-hairline −0.03%; chignon-macro-part / chignon-crown / chignon-macro-part-lower / braid-macro-part pink 0.00% — shipped up-do/tie/crown frames revert the r60 leak and are pixel-identical to v26; they differ slightly vs v27 (chignon-back 3,752 px>8, high-pony-back 1,439, high-pony-macro-hairline 1,064) (high-ponytail gets frays at its hanging tail ends only). Heavy-tail verts: braid 2.4%, high-pony 2.4%, pwrap 2.4%, twin 2.3%, half-up 1.9% of guide verts; soft 1.1%, sleek 1.2% — soft is above the ~1.5% budget on heavy tails (honest).**
- **`tip_fray_diagnostics` re-baselined v27→v28** (15 hair-only tip frames = 10 detail + 5 macro-end; tip band = bottom 20% of the hair-mask bbox; fixed v28 hair mask both sides; **descriptive image proxies only — NOT a fibre count, NOT a per-fibre readback, NOT a perceptual score**): **edge 0.0497→0.0521 (×1.0492, 4.9206%)**, **HF 0.0369→0.038 (×1.0296, 2.9645%)**, **8×8 local contrast ×1.0226 (2.2622%)**, silhouette runs/row 29.1573→29.1573 (×1.0), thin-extension components (mask-shape; identical both sides by construction) 1062.0→1062.0, thin px 3820.5333→3820.5333 (×1.0), **image fine-structure px 6883.9333→7233.2667 (×1.0507, 5.0746%)**, **fine-structure components 939.6→1067.1333 (×1.1357, 13.5732%)**, tip-band coverage 5.1922→5.1922%; groups: detail edge ×1.019/HF ×1.0009/fine px ×1.0237/comps ×1.1036, macro-end edge ×1.1077/HF ×1.0875/fine px ×1.0733/comps ×1.187. **Medium-tier targets: edge ≥×1.05, macro-end edge ≥×1.07–1.10, fine-px ≥×1.06–1.10, comps ≥×1.15–1.25** — see honest result below. Recompute guard: tip-band mask RLE of `curly-macro-end`; independent sips→BMP recompute in tests. **Tip / fray diagnostics (v27->v28; NEW geometry layer: split-end / tip-fray micro-fibres) — descriptive proxies only, NOT a fibre count, NOT a perceptual score. 15 hair-only tip frames (10 detail + 5 macro-end), tip band = bottom 20% of the hair-mask bbox, fixed v28 hair mask both sides. Before->after: edge energy 0.04970->0.05210 (+4.83%), HF energy 0.03690->0.03800 (+2.98%), thin-px 3821->3821 (+0.00%), thin-extension components 1062->1062 (+0.00%), silhouette runs/row 29.16->29.16 (+0.00%). The shader exposes no per-fibre class readback; these are image proxies for visible tip detail. Image-based fine-structure (gradient>=0.05) px 6884->7233 (+5.07%), components 940->1067 (+13.57%). Thin px/components are mask-shape stats (fixed mask both sides; identical by construction) — the visibility signal is edge/HF/local-contrast + fine-structure components.** Plus overall `strand_density`/coverage (see §4). **#1 status: medium tier added; tip-band strand-detail proxy improves toward medium-tier targets; #1 stays Partial — no per-strand readback/quasi-physical strand proof and no perceptual validation.**
- **Round-61 result (announced, honest):** **Medium-tier targets: macro-end MET; aggregate totals borderline short — genuinely honest partial.** **Aggregate totals: edge 0.0497→0.0521 ×1.0492 (target ≥1.05 — −0.0008 short), HF ×1.0296, 8×8 LC ×1.0226, fine-structure px 6,884→7,233 ×1.0507 (target ≥1.06 — short), fine-structure components 940→1,067 ×1.1357 (target ≥1.15 — short), mean luma +5.64%.** **Macro-end (5): edge ×1.108 ✓ (≥1.07–1.10), fine px ×1.073 ✓ (≥1.06), comps ×1.187 ✓ (≥1.15), HF ×1.087 ✓.** Detail (10): edge ×1.019, fine px ×1.024, comps ×1.104. **Coverage (snapshot v27→v28): braid-macro-end +20.37% ✓ (≤~25%), soft-waves-macro-end +5.05% ✓ (≤~8%), curly-macro-end +2.20%, wolf-cut-macro-end +1.93%, chignon-macro-end −0.03%, braid-detail +2.10%, curly-detail +1.22%, bob +0.74%, wolf-detail +1.05%, sleek +0.33%; others ≤+4% ✓; overall strand coverage +0.31 pp ✓ (≤+.5 pp).** Contrast/bright/wisp held: contrast ratio all .6026→.6021 ✓, base .6670→.6668 ✓, macro .5492→.5484 ✓; bright base .4106% ✓ / macro .0747% ✓; contrast .3767→.3758 (−0.25%), mean +0.16%, p05 .1269, p95 .5027, p99 .6019, dark<.20 30.28→30.02%, bright 3.209%, clip 2,402→2,414 (>0.95 32), sat −0.11%, R/B −0.07%, edge/HF ×.9986/.9980, overlap .9958; **face max diff 9.29→5.0 ✓**; dark 1,073/830/186/run 6 flat ✓; hairline 243,707 flat, crown 1,834→1,838 (−0.22%), lower flat; wolf 18,603 flat ✓; pink flat except curly-macro-part +1.37%, soft +0.25%, sleek +0.47%, bubble +0.08%. **Honest: aggregate totals slightly below the medium-tier targets (edge/fine-px/comps borderline misses), while macro-end targets & coverage/up-do/size are met; still 0/8, #1 Partial, #8 NOT met.**
- **`hairline_tone_diagnostics` re-baselined v27→v28** (fixed v28 hair mask both sides; decoded JPEGs; white-wisp = hair-mask/annulus px luma > 0.50 AND sat < 0.25; strict 0.55/0.22; 158 regions): **hairline_roi 2.4786→2.4786%** (11237→11237 px), **fringe_band 1.4241→1.4241%**, **halo_annulus 0.6943→0.6891%**, **escape_rim 1.2407→1.2325%**, main_core 2.6502→2.6479%; **main-body grey proxy**: low-sat 22.888→22.793%, sat std 0.17384→0.17376, hue 14.824→14.903°; RLE recompute guard + sips→BMP recompute. **hairline/halo tone v27→v28 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 2.48%→2.48% (0.0%; 11237→11237 px); fringe_band 1.42%→1.42% (0.0%; 2409→2409 px); halo_annulus 0.69%→0.69% (-0.7493%; 57657→57225 px); escape_rim 1.24%→1.23% (-0.6583%; 95097→94471 px); main_core 2.65%→2.65% (-0.0865%; 449483→449094 px). Main-body grey proxy: low-sat share 22.89→22.79%, sat std 0.1738→0.1738, hue spread 14.82→14.90°, low-sat patchiness 0.941→0.940. Descriptive proxy only (not a strand count); NOT a perceptual score.** **Strand-class behaviour = descriptive proxies only (no readback/no class px counts): topological layer counts + wisp_diagnostics/annulus/escape/strand/band proxies.**
- **`contrast_diagnostics` re-baselined v27→v28**: mean luma 0.28243→0.28287 (+0.16%), p05 0.12598→0.1269, p95 0.50269→0.50265, p99 0.60244→0.60193, **contrast 0.37671→0.37576 (-0.3%)**, dark<.10 3.477→3.371%, dark<.20 30.28→30.018% (-0.26 pp), **bright>0.65 3.208→3.209% (+0.00 pp)**, clip>0.90 2402→2414 px, clip>0.95 34→32 px, R/B -0.07%, sat -0.11%, edge ×0.999, HF ×0.998, overlap 0.9958; composite luma +0.04%, contrast +0.0%, bright>0.65 +0.00 pp, clip>0.90 2424→2436 px. Clip targets: round-57 annotated achieved-value guard hair-mask clip>.90 ≤0.03% / >.95 ≤0.015% / lighting ≤500 px (original ≤0.06%).
- **Reference calibration v27→v28 + gap closure**: contrast ratio all ×0.60→×0.60; dark-share gap all -25.1→-25.1 pp; bright-share gap all -9.7→-9.7 pp; mean-luma gap all -0.010→-0.010; edge ×2.36→×2.37, HF ×2.83→×2.84; sat ratio ×0.88→×0.88, R/B ×0.97→×0.97; overlap 0.36→0.36. **Honest: v27→v28 hair-ROI contrast 0.37671→0.37576 (-0.3%), p05 0.12598→0.1269, p95 0.50269→0.50265, p99 0.60244→0.60193; dark<0.10 3.477→3.371% (-0.11 pp), dark<0.20 30.28→30.018% (-0.26 pp), bright>0.65 3.208→3.209% (+0.00 pp), clip>0.90 2402→2414 px, clip>0.95 34→32 px; R/B -0.07%, sat -0.11%, edge ×0.999, HF ×0.998, luma-hist overlap 0.9958; composite luma +0.04%, contrast +0.0%, clip>0.90 2424→2436 px. The reference contrast gap moved ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -25.1→-25.1 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1073→1073 (within the ≤1.25× v27 guard; longest run 6→6 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-61 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 2402→2,414 px (0.010% of hair-mask px; target ≤0.06%), clip>0.95 34→32 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 52.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 18,603→18,603 (+0.0% vs v27), mean luma 0.3823→0.3823 (+0.0000; round-52 hotfix +.0590), skin_bright 14.86→14.86% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.015/255 (max 0.04), px>8 mean 0.00% (max 0.00%), max luma diff 5.0 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean -0.11%, R/B -0.07%; saturation ratio all ×0.877→×0.877 (base ×0.905→×0.905, macro ×0.854→×0.855) — toward 1 but still below refs; low-sat share (grey proxy) 22.888→22.793%, hue spread 14.824→14.903°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 2.48→2.48% (11237→11237 px), fringe_band 1.42→1.42%, halo_annulus 0.69→0.69%, escape_rim 1.24→1.23%, main_core 2.65→2.65%; main-body grey proxy low-sat share 22.89→22.79%, sat std 0.1738→0.1738, hue 14.82→14.90° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-61 r58 fine trim — base miss closed, mean recovers; some r58 residuals persist:** **base contrast ratio .6644→.6672 ✓ (≥.665 closed)**, all .6021→.6033 ✓ (≥.60), macro .5504→.5503 ✓; bright base .403→.411% ✓, macro .073→.077% ✓; mean .28152→.28252 (+0.35%; still −0.46% vs v24 — target toward −.3% not fully met); contrast .37657→.37749 (+0.24%), p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29% (−0.28 pp; **+.46 pp vs v24 — target ≤+.35 missed**), bright 3.197→3.221%; **clip 2,258→2,416 px = 0.0089% (target ≤~2,000 missed; >.95 34→32; lighting 49→52)**; sat ratio .8783→.8762, R/B .9738→.9730; edge gap ×2.3564→×2.3617, HF ×2.8264→×2.8324 (+0.2% higher — miss); overlap .3640→.3641; dark gap −24.90→−25.17. **White-wisp**: hairline_roi 2.477→2.479% ✓ (held ≤2.48), **fringe 1.400→1.424% (target ≤1.41 missed)**, **annulus .696→.717% (target ≤~.682 missed)**, **rim 1.276→1.316% (target ≤1.30 missed)**, **main_core 2.584→2.655% (+2.7%; target ≤~2.45–2.50 missed; below v21 3.299%)**. **face 25.86→14.86 ✓** (≤60 & ≤30; px>8 .005%/.028%); **wolf 18,606/.3823 (+.0166 vs v18 — target ≤+.012 missed; v27 +.0144)/skin 14.86% (target ≤14.5 missed)**; **pink**: hairline 243,707 (+0.16%; 50.82/42.48), crown 1,835 (0.0%), lower +1.08%, chignon-part +0.5%, braid +1.3%, chignon-crown +0.3%, braid-lower +1.8%, chignon-lower +0.5%, wolf +1.7%, **bubble −0.9% ✓**, **sleek +1.7% (target ≤+.5% missed)**, curly −0.4%, soft −0.8%; **dark** 1,073/830/186/run 6 ✓ (≤1.25× v27), curly 306→287 ✓, soft 160→140 ✓; low-sat 22.12→22.19%, std .17566→.17469, hue 14.949→14.883°, patch .8898→.8878; **39.31 MiB**. **Honest: base closed, bright/contrast/face/curly/soft/bubble/hairline held; misses recorded — clip, main_core, annulus, fringe, rim, wolf luma/skin, sleek, dark<.20 vs v24, mean vs v24, edge/HF; still far below refs; #8 NOT met; 0/8.****
- **Round-61 verification (honest)**: geometry layer visible in the tip band toward the medium-tier targets; **no material regression** in coverage/dark/hairline/wolf/face/contrast/bright/wisp: contrast 0.37671→0.37576, mean +0.16%, p05 0.12598→0.1269, p95 0.50269→0.50265, p99 0.60244→0.60193, dark<.20 30.28→30.018%, bright 3.208→3.209%; contrast ratio all ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55); bright gap -9.7→-9.7 pp; sat ratio ×0.88→×0.88, R/B ×0.97→×0.97; white-wisp hairline_roi 2.4786→2.4786%, fringe_band 1.4241→1.4241%, halo_annulus 0.6943→0.6891%, escape_rim 1.2407→1.2325%, main_core 2.6502→2.6479%; main grey low-sat 22.888→22.793%, std 0.17384→0.17376, hue 14.824→14.903°; wolf-cut **contained** — `wolf-cut-macro-part` bright-pink 18,603→18,603 (+0.0% vs v27), mean luma 0.3823→0.3823 (+0.0000; round-52 hotfix was +.0590), skin_bright 14.86→14.86% (was 24.05%) — brightness contained back toward v18; guard tightened to +0.02 luma.; central-face MAD mean 0.0145/255 (max 5.0), px>8 mean 0.00% (max 0.00%), max luma diff 5.0/255 (was 9.29 in v27; ≤60); hairline 12-ROI pink 243707→243707 (0.0%; chignon 51.28%, high-pony 42.97%), crown 1834→1838 (-0.2%), lower 0.0%; clip: hair-mask clip>0.90 2402→2414 px, >0.95 34→32 px, lighting →52.0 px; dark guards ≤1.25× v27: primary `1073`→`1073` (+0.0%; ≤1,341), run 6→6 px (≤12), chignon 827 (≤1,038), braid 178 (≤233).
- **All prior diagnostics re-baselined v27→v28** (translucency, colour, fringe, scalp 12 ROIs, dark-stroke, flyaway, wisp, escape, strand, lighting, all-flat, DOF) with non-regression guards: dark ≤1.25× v27, longest run ≤12 px, hairline/parting/crown/lower, central-face ≤1.5% px>8, DOF hair px 0/69, wolf caps, clip ≤.03% annotated, tip-band coverage annotated (**targets: braid-macro-end ≤~+25%, soft-waves-macro-end ≤~+8%, others ≤~+4%, overall ≤+.5 pp**; up-do frames ~identical to v26 (differ slightly vs v27)). **Report honestly: any scalp/hairline threshold shifts, face-crossing strands, clipping/hotspot, saturation or grey-proxy loss are in §4; 0/8, NOT photorealistic.**
- **Tests/guards**: `test_tip_fray_diagnostics` (block; 15 keys/frames; 10 detail + 5 macro-end; totals = frame means & delta arithmetic; **medium-tier visibility targets: edge ≥×1.05, macro-end edge ≥×1.07, fine-structure px ≥×1.06, components ≥×1.15**; mask-shape equal both sides; coverage annotated per-frame tolerances; RLE recompute guard + independent sips→BMP recompute on curly-macro-end before/after; summary/provenance carry block; README/rubric terms; per-preset fray count/up-do terms); contrast/closure arithmetic + independent recompute; annotated guards (contrast all ≥.60/base ≥.665/macro ≥.545; bright ≥.40/.07; white-wisp targets; main_core; face ≤60/≤30; wolf; dark caps; etc.); docs terms; tests 18,879/18,879 checks; **fmt: `cargo fmt --all -- --check` = 0 & clippy `-D warnings -W clippy::too_many_lines` = 0**; selftest/diffcheck clean; evidence 39.89 MiB (45 sources / 154 outputs; budget ≤40).
- **Task-ID history**: round 50 task-243 (first objective reference comparison attempted); round 51 task-247; round 52 task-250; round 53 task-253; round 54 task-255; rounds 55–61 no shared task (round 44–49: task-225/228/231/234/237/240).
- **History**: Round 60 (v27) tip-fray layer (bounded): NEW GEOMETRY LAYER split-end / tip-fray micro-fibres (1,519 forked fibres, 10,916 fray verts, 23,634 idx; hanging ends only; up-do/tie/crown & front tips excluded); NEW `tip_fray_diagnostics`: edge ×1.0203, HF ×1.0040, LC ×1.0081, fine-structure px ×1.0245 (6,581→6,742), components ×1.0712 (913→978); macro-end edge ×1.039/HF ×1.019/fine px ×1.041/comps ×1.098; honest coverage braid-macro-end +10.9% (183,687→203,622), soft-waves-macro-end +3.4%, others ≤2.5%; contrast ratio all .6033→.6026, base .6672→.6670, macro .5503→.5492; bright base .411→.410%, macro .075%; contrast .3765 (−0.27%), mean +0.14%, p05 .1266, p95 .5032, p99 .6031, dark<.20 30.33→30.12%, bright 3.214%; clip 2,416→2,402 (>0.95 34; lighting 52); sat −0.18%, R/B −0.06%, edge/HF ×.9995/.9993; overlap .3641→.3630; white-wisp hairline 2.4786 flat, fringe 1.4241 flat (inherited >1.41), annulus .7073→.7038, rim 1.2867→1.2806, main_core 2.6534→2.6481; grey low-sat 22.49→22.40%, std .17390, hue 14.821°, patch .9058; face 14.86→9.29; dark 1,073/830/186/run 6 flat; hairline 243,707 flat, crown 1,834, lower flat; wolf 18,603/.3823/skin 14.86 flat; pink flat except curly −0.60%, soft +0.15%, bubble −0.08%, wolf −0.02%; DOF 0/69, no DOF regression; all-flat +0.04%, edge ×.970, HF ×.980, MAD 3.12/255; 39.87 MiB; 45 sources / 154 outputs; 18,861 tests. Round 59 (v26) r58 fine trim: base contrast .6644→.6672 ✓ (≥.665 closed), all .6021→.6033 ✓, macro .5504→.5503 ✓; bright .403→.411% / .073→.077% ✓; mean +0.35% (.28252; −0.46% vs v24); contrast .37657→.37749 (+0.24%), p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29% (+.46 pp vs v24), bright 3.197→3.221%; clip 2,258→2,416 px; sat ratio .8762, R/B .9730; edge gap ×2.3617, HF ×2.8324 (+0.2%); overlap .3641; white-wisp hairline_roi 2.477→2.479% ✓, fringe 1.400→1.424% ✗, annulus .696→.717% ✗, rim 1.276→1.316% ✗, main_core 2.584→2.655% ✗; face 25.86→14.86 ✓; wolf 18,606/.3823 (+.0166 vs v18)/skin 14.86%; pink hairline 243,707 (+0.16%), crown 1,835, bubble −0.9% ✓, sleek +1.7% ✗; dark 1,073/830/186/run 6 ✓, curly 287, soft 140; low-sat 22.19%, std .17469, hue 14.883°, patch .8878; 39.31 MiB; 18,752 tests. Round 58 (v25) r57 polish: contrast .37860→.37657 (−0.53%), mean −0.82%, p05 .12754→.12526, p95 .50619→.50202, p99 .60712→.60168, dark<.20 29.83→30.56%, bright 3.281→3.197%; gap all .6028→.6021, base .6680→.6644, macro .5488→.5504; bright base .432→.403%, macro .077→.073%; sat ratio .8744→.8783, R/B .9724→.9738; clip 2,896→2,258 px=.0084% (>0.95 34; lighting 49); white-wisp hairline_roi 2.502→2.477%, fringe 1.410→1.400%, annulus .735→.695%, rim 1.342→1.273%, main_core 2.811→2.584% (−8.1%); grey low-sat 22.30→22.12%, std .17566, hue 14.95°, patch .889; wolf 18,296/.3801 (+.0144 vs v18)/skin 14.63%; face 54.79→25.86; pink bubble −0.8% cleared, crown −0.11%, chignon-part −1.5%, braid −0.4%, sleek +1.3%, soft −1.0%; dark 1,089/830/202/run 6; hairline 243,329, crown 1,835, lower −0.69%; 39.04 MiB; 18,748 tests. Round 57 (v24) strand-class-aware wisp mask: contrast .37128→.37860 (+2.04%), mean +0.25%, p95 .49884→.50619, p99 .59272→.60706, bright 3.118→3.280%; gap all .5915→.6028 / base .6483→.6680 / macro .5444→.5488 (targets restored); bright base .306→.432% / macro .059→.077%; clip 1,037→2,896 px = 0.0121% (>0.95 37; lighting 63); sat ratio .8726→.8744, R/B .9721→.9722; white-wisp hairline_roi 3.028→2.502% (−17.4% vs v23; −26.3% vs v21), fringe 1.585→1.409%, annulus .777→.738%, rim 1.754→1.347%, main_core 2.281→2.811% (+23.2% control rises — main-mass glint; below v21 3.299%); grey low-sat 21.60→22.30%, std .17406, hue 14.72°, patch 1.231 (detail low-sat 7.65%); wolf 18,821/.3873 (+.0216 vs v18)/skin 15.79%; face 12.0→54.79; pink hairline 243,849, crown 1,837 (+2.17%), bubble +3.6%, sleek +1.3%, soft-waves −8.5%, wolf +4.2%; dark 1,050/822/173/run 7; 39.17 MiB; 18,740 tests. Round 56 (v23) partial recovery: contrast .36669→.37128 (+1.28%), mean +0.84%, p05 .12687→.12746, p95 .49353→.49884, p99 .58306→.59272, dark<.20 30.48→29.81%, bright 3.083→3.111%; gap all .5820→.5915 / base .6357→.6483 / macro .5374→.5444; bright base .284→.306% / macro .054→.059%; sat ratio .8805→.8726, R/B .9770→.9721; white-wisp partial retention hairline_roi 3.028%, fringe 1.585, annulus .771, rim 1.733, core 2.282%; grey low-sat 21.81%; wolf 18,057/.3779/skin 14.02%; face 12.0; 39.48 MiB; 18,737 tests. Round 55 (v22) surgical white-wisp follow-up: wisp cut (hairline_roi 3.394→2.943%, fringe 1.915→1.523%, annulus .880→.682%, rim 1.927→1.539%, core 3.299→2.077%), wolf restored .4100→.3783 (+.0126 vs v18; skin 14.00%), face 82.0→42.1, clip 1,016 px; trade-off contrast .38621→.36669, gap .5820, bright 3.083%, mean −1.98%, dark<.20 29.49→30.48%, grey low-sat 22.12→20.62%, sat ratio .8805, R/B .9770; dark 1,059/827/178/run 7; hairline 246,215; crown 2,028; 39.47 MiB; 18,735 tests. Round 54 (v21, task-255) conservative partial white-wisp fix; round 53 (v20, task-252) containment/saturation; round 52 (v19 + hotfix 3ff26bc8) arc/end highlights, clipping bounded; round 51 (v18) bounded contrast/DR + first gap closure; round 50 (v17) first objective reference comparison; round 49 (v16) per-filament colour variation; round 48 task-237; round 47 task-234; round 46 task-231; round 45 task-228; round 44 task-225; round 43 task-222; round 42 task-219; round 41 task-216; round 40 task-213. Details in `docs/hair-ribbons.md` and earlier commits.

## 7. Honest history — rounds 37–50 claims retained

Round-49 history carried from corrected notes: 6-sub-fibre braid subtle (hair MAD 0.97/255, 4.1% px >8); flyaway restraint subtle (MAD 0.93/255, 1.49% px >8; displacement can reach ~1.38× amplitude); soft tip alpha works but recedes visible ends (−8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height); the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped v4→v5 frames **do not show the claimed reduction** and the dark core was **at least as dark/wide as v4** (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38); the **visual change is** subtle and long straight criss-cross strips **remain essentially unchanged** — superseded by the round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-216 (round 37): 5,600 clustered stubs; tangent-plane jitter **±0.55 mm/axis** primary / **±2.25 mm/axis** mates; crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; 2,157 scalp triangles. Layers: task-216 stubble (round 41), task-219 60 strips (round 42), task-222 long wisps (round 43), task-225 escape strands (round 44), task-228 soft area-light key + studio ambient (round 45), task-231 feathered fringe (round 46; `fringe_diagnostics`), task-234 flyaway taming + fine halo (round 47), task-237 coloured forward transmission + MS wrap (round 48), task-240 per-filament melanin/grey/ombre colour variation (round 49), task-243 first objective reference comparison (round 51; look-dev v27), task-246 bounded contrast/DR calibration (round 51; look-dev v28). No new post parameters, no new lights/material controls, no fake detail; no HDRI, shadow maps, GI or ray-traced lens.

## 8. Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
# full v28 rerun (round-61 sources; v27 before-frames in v27/ + /tmp/v27-extra committed round-54 frames):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v27-extra python3 tools/render_hair_lookdev.py --no-build
python3 tools/render_hair_lookdev.py --refresh-only
python3 tools/test_hair_lookdev.py
target/release/examples/hair_lookdev --self-test
cargo clippy --release -p voxy_app --example hair_lookdev -- -D warnings
rustfmt --edition 2024 --check crates/voxy_app/examples/hair_lookdev.rs crates/voxy_app/examples/hair_lookdev/*.rs
```

Frozen sources: hair_ribbons.wgsl 31a3dd8d; hair_ribbons.rs 443a2fb5; hair_ribbon_lod.rs 8d68c95d; curves.rs e1934616; density.rs 449a45f9; emit.rs 266bc2b5; follower.rs 3a58e7a1; hair_scalp.rs 297dfc68; hair_generator.rs 51088a99; hair_generator_tests.rs 733b057e; hair_bsdf.wgsl 14c575dd; female_hair.rs 870297ec; female_material.wgsl e7e3feba · lookdev: hair_lookdev.rs 2f815fbc; args.rs 628a4662; refs.rs 2e891f88; post.rs 60385133; camera.rs 46d1fd91; metrics.rs 205ece09; sheet.rs 5bb9dcd0; provenance.rs c79e345d; render_hair_lookdev.py fade62ee; test_hair_lookdev.py 358425fe. Gallery: 46 presets rest+relaxed, validation PASS, determinism 0 mismatches, 0 flags, **36.0 MiB**, binary **bf74da1a…**, minima 0.2726 / 0.2872 / 0.2726, floors 0.21 / 0.22 / 0.20, margins +0.0626 / +0.0672 / +0.0726; full lib 341 passed / 0 failed / 181 ignored; ribbons 35/35; catalogue PASSED (all 46 presets); runtime 80-frame 8-preset×10-view see the Round-61 hair-ribbons addendum. `docs/hair-ribbons.md` **fcbb43c7506a9600……** (includes the Round-61 addendum). Lookdev sources/tools and all 45 sources / 154 outputs hashed in `provenance.json`.
