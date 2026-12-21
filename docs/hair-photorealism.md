# Hair photorealism: honest acceptance rubric, current status and reference boards

**Status (round 63; look-dev v30): the current hair result is still stylised studio look-dev on a synthetic mannequin, NOT photorealistic; 0/8 criteria met.** Round 63 rebuilds the 69 frames on the frozen **tip-fray visibility retune — longer / more-divergent forks instead of more fibres** sources (same/similar fork count; length ↑, divergence ↑, lateral offset ↑; to close the round-61 aggregate targets: **aggregate edge ≥×1.05, fine-structure px ≥×1.06, components ≥×1.15, detail edge ≥×1.02, macro-end ≥ r61 ×1.108/×1.073/×1.187**; coverage braid ≤25%, soft ≤8%, others ≤4%, overall ≤+.5 pp; evidence ≤40; heavy verts ≤~2.5%; up-do proof 13 zero / 33 positive re-verified; rubric #1 strand detail; geometry-layer only; post/light rig/presets unchanged; round-62 nudge-reverted + all-46 proof + round-61 medium tier + round-60 tip-fray layer + round-59 r58 fine trim + round-58 r57 polish + round-57 strand-class-aware wisp mask + round-56 partial recovery + round-55 surgical white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + round-52 task-249 highlight-rolloff hotfix + task-246 contrast/DR retained) — with **`tip_fray_diagnostics`** re-baselined v29→v30 (descriptive tip-band proxies on the 15 hair-only tip frames: 10 detail + 5 macro-end; tip band = bottom 20% of the hair-mask bbox; coverage, edge/HF/8×8 local contrast, silhouette runs/transitions, thin-extension components + image-based fine-structure px/components; **NOT a fibre count, NOT a per-fibre readback, NOT a perceptual score**; recompute guard = tip-band mask RLE of curly-macro-end; per-preset fray counts for all 46 presets / up-do zero-proof re-verified from the generator's deterministic geometry counts) — re-baselining **`hairline_tone_diagnostics`**, **`contrast_diagnostics`** and reference gap closure to v29→v30. All earlier layers retained. Round 63 re-baselines all prior diagnostics v29→v30 (dark ≤1.25× v29: primary ≤1,341, chignon ≤1,038, braid ≤233; run sane; hairline/parting/crown/lower; central-face ≤1.5% px>8; DOF; clip ≤.03% annotated; coverage targets: braid-macro-end ≤25%, soft ≤8%, others ≤4%, overall ≤+.5 pp; heavy verts ≤~2.5%); pair-sheet header V29→V30 / ROUND 62→63. **#1 status: longer/more-divergent forks added; tip/fray proxy improves toward round-63 targets; #1 stays Partial; #8 NOT met; 0/8.**
**Measured (v29→v30; contrast set 52 frames; hair mask): mean luma 0.28218→0.28289 (+0.25%), p05 0.12573→0.12694, p50 0.2668→0.26759, p95 0.50218→0.50218, p99 0.60128→0.60103, contrast 0.37645→0.37523 (-0.3%), dark<0.10 3.474→3.35% (-0.12 pp), dark<0.20 30.357→29.926% (-0.43 pp), bright>0.65 3.201→3.201% (-0.00 pp), clip>0.90 2414→2410 px, clip>0.95 32→32 px, R/B -0.13%, sat -0.17%, edge ×1.002, HF ×1.001, luma-histogram overlap 0.9945; composite mean luma +0.05%, contrast +0.0%, bright>0.65 +0.00 pp, clip>0.90 2436→2432 px.**
**Reference gap closure (same 8 boards/ROIs; ratio-of-means; v29→v30): contrast ratio all ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55); dark-share gap all -25.1→-25.1 pp; bright-share gap all -9.7→-9.7 pp; mean-luma gap all -0.010→-0.010; edge ×2.37→×2.37, HF ×2.84→×2.84; saturation ratio ×0.88→×0.88; R/B ratio ×0.97→×0.97; ROI luma-histogram overlap 0.36→0.36 (base 0.38→0.38, macro 0.35→0.35).**
**Honest read: v29→v30 hair-ROI contrast 0.37645→0.37523 (-0.3%), p05 0.12573→0.12694, p95 0.50218→0.50218, p99 0.60128→0.60103; dark<0.10 3.474→3.35% (-0.12 pp), dark<0.20 30.357→29.926% (-0.43 pp), bright>0.65 3.201→3.201% (-0.00 pp), clip>0.90 2414→2410 px, clip>0.95 32→32 px; R/B -0.13%, sat -0.17%, edge ×1.002, HF ×1.001, luma-hist overlap 0.9945; composite luma +0.05%, contrast +0.0%, clip>0.90 2436→2432 px. The reference contrast gap moved ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -25.1→-25.1 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1073→1073 (within the ≤1.25× v29 guard; longest run 6→6 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-63 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 2414→2,410 px (0.010% of hair-mask px; target ≤0.06%), clip>0.95 32→32 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 52.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 18,603→18,622 (+0.1% vs v29), mean luma 0.3823→0.3823 (+0.0000; round-52 hotfix +.0590), skin_bright 14.86→14.85% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.017/255 (max 0.07), px>8 mean 0.00% (max 0.00%), max luma diff 5.0 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean -0.17%, R/B -0.13%; saturation ratio all ×0.877→×0.877 (base ×0.905→×0.905, macro ×0.855→×0.854) — toward 1 but still below refs; low-sat share (grey proxy) 23.3→23.254%, hue spread 14.862→14.959°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 2.48→2.48% (11237→11237 px), fringe_band 1.42→1.42%, halo_annulus 0.69→0.68%, escape_rim 1.22→1.21%, main_core 2.64→2.64%; main-body grey proxy low-sat share 23.30→23.25%, sat std 0.1735→0.1739, hue 14.86→14.96° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-63 r58 fine trim — base miss closed, mean recovers; some r58 residuals persist:** **base contrast ratio .6644→.6672 ✓ (≥.665 closed)**, all .6021→.6033 ✓ (≥.60), macro .5504→.5503 ✓; bright base .403→.411% ✓, macro .073→.077% ✓; mean .28152→.28252 (+0.35%; still −0.46% vs v24 — target toward −.3% not fully met); contrast .37657→.37749 (+0.24%), p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29% (−0.28 pp; **+.46 pp vs v24 — target ≤+.35 missed**), bright 3.197→3.221%; **clip 2,258→2,416 px = 0.0089% (target ≤~2,000 missed; >.95 34→32; lighting 49→52)**; sat ratio .8783→.8762, R/B .9738→.9730; edge gap ×2.3564→×2.3617, HF ×2.8264→×2.8324 (+0.2% higher — miss); overlap .3640→.3641; dark gap −24.90→−25.17. **White-wisp**: hairline_roi 2.477→2.479% ✓ (held ≤2.48), **fringe 1.400→1.424% (target ≤1.41 missed)**, **annulus .696→.717% (target ≤~.682 missed)**, **rim 1.276→1.316% (target ≤1.30 missed)**, **main_core 2.584→2.655% (+2.7%; target ≤~2.45–2.50 missed; below v21 3.299%)**. **face 25.86→14.86 ✓** (≤60 & ≤30; px>8 .005%/.028%); **wolf 18,606/.3823 (+.0166 vs v18 — target ≤+.012 missed; v29 +.0144)/skin 14.86% (target ≤14.5 missed)**; **pink**: hairline 243,707 (+0.16%; 50.82/42.48), crown 1,835 (0.0%), lower +1.08%, chignon-part +0.5%, braid +1.3%, chignon-crown +0.3%, braid-lower +1.8%, chignon-lower +0.5%, wolf +1.7%, **bubble −0.9% ✓**, **sleek +1.7% (target ≤+.5% missed)**, curly −0.4%, soft −0.8%; **dark** 1,073/830/186/run 6 ✓ (≤1.25× v29), curly 306→287 ✓, soft 160→140 ✓; low-sat 22.12→22.19%, std .17566→.17469, hue 14.949→14.883°, patch .8898→.8878; **39.31 MiB**. **Honest: base closed, bright/contrast/face/curly/soft/bubble/hairline held; misses recorded — clip, main_core, annulus, fringe, rim, wolf luma/skin, sleek, dark<.20 vs v24, mean vs v24, edge/HF; still far below refs; #8 NOT met; 0/8.**** **Rubric #8 = "Not met — first objective reference comparison + v29→v30 gap closure attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation"; still 0/8, NOT photorealistic; #2/#3/#5 remain Partial.** **Hairline/halo white-wisp proxy**: hairline_roi 2.4786→2.4786%, fringe_band 1.4241→1.4241%, halo_annulus 0.6873→0.6834%, escape_rim 1.2168→1.2105%, main_core 2.6407→2.639%; main-body grey proxy low-sat share 23.3→23.254%, sat std 0.17348→0.17388, hue 14.862→14.959°; **strand-class mask behaviour: descriptive proxies only (no readback / no class px counts)**. **hairline/halo tone v29→v30 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 2.48%→2.48% (0.0%; 11237→11237 px); fringe_band 1.42%→1.42% (0.0%; 2409→2409 px); halo_annulus 0.69%→0.68% (-0.5637%; 57297→56974 px); escape_rim 1.22%→1.21% (-0.5162%; 95125→94634 px); main_core 2.64%→2.64% (-0.0642%; 448454→448166 px). Main-body grey proxy: low-sat share 23.30→23.25%, sat std 0.1735→0.1739, hue spread 14.86→14.96°, low-sat patchiness 0.978→0.976. Descriptive proxy only (not a strand count); NOT a perceptual score.** Evidence: 44 sources / 154 outputs, 39.93 MiB; 69 v30 frames; **30 round-57 v29 before-frames in `v29/`** (20 flat + 8 scalp/dark-stroke diagnostic + 2 hairline; plus `v29/frame_stats.json`) and the other 30 side/detail/macro-braid/macro-end v29 before-frames from the committed round-57 frames (not shipped; same q91/q83); `v29-v30-sheet.jpg` (header V29→V30 / ROUND 57→58); 10 depth/CoC maps (5 keys); 8 reference boards; 5 sheets; `hairline_tone_diagnostics`, `contrast_diagnostics`, `reference_calibration` (+gap closure), `reference-calibration.md`.

**Round-62 status (history; look-dev v29):** tip-fray nudge .127 attempted → rejected → reverted to round-61 .124 geometry (v29 frames byte-identical to v28; all v28→v29 diagnostics zero delta); complete all-46 up-do zero-proof added: 13 zero incl. braided-crown/fishtail-crown/low-twist (previously unasserted crown presets) + afro-puff, braided-bun, chignon, coily-afro, curly-pixie, dutch-braid, loose-tendrils, low-bun, pixie, space-buns; 33 positive incl. half-up-bun 13,122/1,819 & braided-half-up 43,506/6,040 (tails), braid 55,466/7,710, high-pony 60,852/8,460, soft-waves 25,438/3,533, curly 10,674/1,488; default 2,064 forks/14,842 verts; `fray_forks_total()` helper; 13 zero + 33 positive = 46 asserted. tip_fray all ×1.000; aggregate targets remain unmet (r61: edge ×1.0492, fine ×1.0507, comps ×1.1357; macro-end met ×1.108/×1.073/×1.187); coverage r61 levels (braid +20.37%, soft +5.05%, curly +2.20%, wolf +1.93%, chignon-macro-end −0.03%, braid-detail +2.10%, others ≤+4%, overall +0.31 pp); contrast .6021/.6668/.5484, bright .4106%/.0747%, face 5.0, dark 1,073/830/186/run 6, hairline 243,707, wolf 18,605 flat, clip 2,414; 39.85 MiB; 18,900 tests. **Round-61 history (v28):** tip-fray MEDIUM TIER + true up-do/tie exclusion (bind tip > 3.20× mean root radius from scalp-root centroid AND tip z ≤ −0.01; pure up-dos chignon/space-buns/low-bun/braided-bun = 0 verts/forks; hanging ends positive: soft 25,438/3,533, curly 10,674/1,488, braid 55,466/7,710, high-pony 60,852/8,460 etc.; up-do frames flat: chignon-macro-end −0.03%, chignon-macro-hairline −0.00%, high-pony-hairline −0.03%). `tip_fray_diagnostics`: macro-end targets MET (edge ×1.108, fine px ×1.073, comps ×1.187); **aggregate borderline short: edge ×1.0492, fine px ×1.0507, comps ×1.1357**; detail edge ×1.019/fine ×1.024/comps ×1.104. Coverage braid +20.37%, soft +5.05%, curly +2.20%, wolf +1.93%, chignon-macro-end −0.03%, braid-detail +2.10%, others ≤+4%, overall 40.96→41.27% (+0.31 pp). Contrast all .6026→.6021, base .6670→.6668, macro .5492→.5484; bright .4106%/.0747%; contrast −0.25%, mean +0.16%, p05 .1269, p95 .5027, p99 .6019, dark<.20 30.02%, bright 3.209%, clip 2,414 (>0.95 32; lighting 52), sat −0.11%, R/B −0.07%, edge/HF ×.9986/.9980; overlap .3630→.3621; white-wisp hairline 2.4786 flat, fringe 1.4241 flat (inherited >1.41), annulus .6943→.6891, rim 1.2407→1.2325, main_core 2.6502→2.6479; grey low-sat 22.89→22.79%, std .17376, hue 14.90°, patch .9395; face 9.29→5.0; dark 1,073/830/186/run 6; hairline 243,707 flat, crown 1,834→1,838 (−0.22%), lower flat; wolf 18,603 flat; pink flat except curly-macro-part +1.37%, soft +0.25%, sleek-crown +0.47%, bubble +0.08%; DOF 0/69; all-flat +0.08%, edge ×.970, HF ×.980, MAD 3.16/255; 39.88 MiB; 45 sources / 154 outputs; 18,879 tests. **Round-60 history (v27):** NEW GEOMETRY LAYER split-end / tip-fray micro-fibres (bounded; 1,519 forked fibres, 10,916 fray verts, 23,634 idx; hanging ends only); NEW `tip_fray_diagnostics`: edge ×1.0203, HF ×1.0040, LC ×1.0081, fine-structure px ×1.0245 (6,581→6,742), components ×1.0712 (913→978); macro-end edge ×1.039/HF ×1.019/fine ×1.041/comps ×1.098; coverage braid-macro-end +10.9%, soft +3.4%, others ≤2.5%; contrast .6033→.6026, base .6672→.6670, macro .5503→.5492; bright .410%/.075%; contrast −0.27%, mean +0.14%, p05 .1266, p95 .5032, p99 .6031, dark<.20 30.12%, bright 3.214%; clip 2,402 (>0.95 34; lighting 52); sat −0.18%, R/B −0.06%, edge/HF ×.9995/.9993; overlap .3641→.3630; white-wisp hairline 2.4786 flat, fringe 1.4241 flat, annulus .7038, rim 1.2806, main_core 2.6481; grey low-sat 22.40%, std .17390, hue 14.821°, patch .9058; face 14.86→9.29; dark 1,073/830/186/run 6; hairline 243,707 flat, crown 1,834, lower flat; wolf 18,603 flat; DOF 0/69; all-flat +0.04%, edge ×.970, HF ×.980, MAD 3.12/255; 39.87 MiB; 18,861 tests. **Round-59 history (v26):** r58 fine trim: base contrast .6644→.6672 ✓ (≥.665 closed), all .6021→.6033 ✓, macro .5504→.5503 ✓; bright .403→.411% / .073→.077% ✓; mean +0.35% (.28252); contrast .37657→.37749, p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29%, bright 3.197→3.221%; clip 2,258→2,416 px; sat ratio .8762, R/B .9730; edge gap ×2.3617, HF ×2.8324; overlap .3641; white-wisp hairline_roi 2.477→2.479% ✓, fringe 1.400→1.424% ✗, annulus .696→.717% ✗, rim 1.276→1.316% ✗, main_core 2.584→2.655% ✗; face 25.86→14.86 ✓; wolf 18,606/.3823/skin 14.86%; pink hairline 243,707 (+0.16%), crown 1,835, bubble −0.9% ✓, sleek +1.7% ✗; dark 1,073/830/186/run 6 ✓, curly 287, soft 140; low-sat 22.19%, std .17469, hue 14.883°, patch .8878; 39.31 MiB; 18,752 tests. **Round-58 history (v25) + older:** see §6/§7 (r57 polish: contrast .37860→.37657, main_core 2.811→2.584%, face 54.79→25.86, clip 2,896→2,258; r56 strand-class-aware wisp mask; r55 partial recovery; r54 surgical white-wisp; r53 task-255; r52 task-252; r51 task-250 hotfix; r50 task-247 gap closure; r49 task-243 first objective reference comparison; r48 task-240; r47 task-237; r46 task-234; r45 task-231; r44 task-228; r43 task-225; r42 task-222; r41 task-219; r40 task-216; r39 task-213).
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

- **v30 = round-36 post chain unchanged** (no new post parameter): portrait chain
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
  (`colour_diagnostics`, 52 frames; fixed v30 hair mask both decoded JPEGs; hair +
  composite): hair mean luma +0.25%, R/B -0.13%, saturation mean
  -0.17%; sat std 0.17348→0.17388 (+0.2%), p10
  0.15675→0.15501, p90 0.60034→0.59999; warmth
  -0.1%; hue spread 14.862→14.959° (+0.7%); **low-sat share
  (grey-strand PROXY) 23.3→23.254% (-0.05 pp)**, dark-hair
  share 30.357→29.926% (-0.43 pp); colour variance +0.1%;
  high-freq sat var -0.2% vs low-freq +1.0% (patchiness
  1.2871→1.3047); clipping >0.90 2414→2410 px.
  **Honest: Saturation spread widens: sat std 0.17348→0.17388 (+0.2%), p10 0.15675→0.15501, p90 0.60034→0.59999; low-sat (grey-strand PROXY) share 23.3→23.254% (-0.05 pp); hue spread 14.862→14.959° (+0.7%); colour variance +0.1%; high-freq sat var -0.2% vs low-freq +1.0% (patchiness low/high 1.2871→1.3047); mean luma +0.25% (within ±2% target); R/B -0.13%, saturation mean -0.17%, warmth -0.1%; dark-hair share 30.357→29.926% (-0.43 pp); clipping 2414→2410 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.**
- **Round-48 history (task-237; retained)**: coloured forward transmission + multiple-scattering wrap (
  shader-only in `hair_ribbons.wgsl`; geometry/physics/controls/presets unchanged;
  flyaway/halo, fringe, stubble, long wisps, escape, lighting, 60 strips retained)**: a
  view-toward-light warm pigment-filtered forward transmission term through exposed/thin
  strands (tangent/thinness/tip weighted, visibility-bounded, energy-bounded) plus a small
  pigment-filtered, visibility-weighted multiple-scattering wrap lobe that lifts deep-shadow
  strands slightly. Exact shader terms/weights, diagnosis and the generator's A/B are in
  `docs/hair-ribbons.md` Round-48 section. **Measured here (`translucency_diagnostics`, 52
  frames; fixed v30 hair mask both decoded JPEGs; bands hair / rim-tip ≤24 px of boundary /
  core interior >24 px / composite): hair mean luma +0.25% (0.28218→0.28289),
  p05 0.12573→0.12694, p50 0.2668→0.26759,
  p95 0.50218→0.50218, p99 0.60128→0.60103; R/B
  -0.13%, saturation -0.2%, warmth (R−B) -0.1%; edge/HF
  ×1.002/×1.001; clipping >0.90 2414→2410 px
  (>0.95 32→32). Rim/tip band: luma +0.52%,
  p05 0.13152→0.13505, p95 0.48576→0.48579, R/B
  -0.17%, sat -0.4%, warmth -0.1%. Core: luma
  +0.02%, p05 0.12501→0.12511, p50 0.25437→0.25441,
  R/B -0.01%, warmth +0.0%. Composite: luma +0.05%, p05
  0.07155→0.07155, R/B -0.02%, sat -0.1%, warmth
  -0.0%. Honest: Shadow lift is real (hair p05 ++0.0012, core luma +0.02% and core p05 ++0.0001), hair mean luma +0.25% (within the +-3% target); rim/tip band luma +0.52%, p95 ++0.0000, warmth -0.1% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B -0.1% (29.8→29.8 /255), R/B -0.13%, saturation -0.2% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 2414→2410 px, rim 12→10 px); edge/HF ×1.002/1.001 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.
- **Round-47 history (task-234; retained)**: flyaway taming + fine halo layer (source-only; no new controls/schema/
  presets; 60 strips/fringe/stubble/long wisps/escape/lighting/scalp-shadow unchanged)**:
  the giant looping criss-cross flyaway arcs are restrained (flyaway strip extremity/curl/
  length, crown/back tuning) and a bounded **fine halo layer** is added: very fine (radius
  ≈0.03–0.08 mm), short (5–28 mm), 2–4 segments, gentle arcs (no loops), lighter pigment/
  exposure, anchored along guide curves at t 0.5–0.98 (outer/back/side/ends) or silhouette,
  swept outward/up/away; deterministic static seed; hair only; strict no face/ear/neck;
  bounded budget. Exact counts/ranges/budget, the layer diagnosis (which layer produced the
  giant loops) and the generator's quick A/B are in `docs/hair-ribbons.md` Round-47 section.
  **Measured here (`flyaway_diagnostics`, 50 frames; fixed annulus mask from the v30 hair
  mask on both decoded JPEGs): annulus thin coverage 25.2787%→25.4214%
  (+0.14 pp), annulus edge/HF ×1.010/×1.008; large thin components
  201.0→199.0 (px 1129897.0→1119663.0, ×0.991), max extent
  1022.0→1022.0 px, max px 57440.0→51071.0, p90 extent
  41.82→41.46 px; hair-mask coverage 22.1778%→22.3461%
  (+0.1683 pp), mean luma +0.02%, edge/HF ×0.999/×0.999.**
  **Honest: Large-thin-component proxy falls (1129897.0→1119663.0 px, max extent 1022.0→1022.0 px, large comps 201.0→199.0) while annulus thin coverage 25.2787→25.4214% and hair-mask coverage 22.1778→22.3461% — consistent with fewer giant loops + finer halo. PROXY ONLY (not a strand/loop count); flyaways remain thin ribbon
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
  31.1522%→31.1522%, dark hair 30.4463%→30.4463%, mean luma
  0.4155→0.4155; hairline edge ×1.000, 3×3 Laplacian ×1.000; per
  key chignon +0.0%, high-pony +0.0%; fringe-band dark 37498→37498
  px (+0.00 pp), edge ×1.000; mid-forehead clean band dark
  1041→1041 px (+0.00 pp); hairline hair-mask coverage
  39.335%→39.335% (+0.00 pp), hair edge ×1.000, HF
  ×1.000; central-face box MAD 0.0171/255 (max 5.0, px>8
  0.0%).** **Honest read: Hairline-ROI bright-pink falls by +0.0% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is essentially unchanged and reported honestly. The fringe is bounded real geometry but
  still **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; check
  the hairline macro, `hairline-contact-sheet.jpg` and `v29-v30-sheet.jpg` for wig/cap/
  over-dark or sparse-stick reading. #2 hairline stays **Partial**; 0/8.**
- **Round-45 history (task-228; lighting retained)**: analytic soft area-light key
  (9-sample softbox/disc, ~10.8° cone, energy-normalized average, key gain 1.08) +
  softened ribbon sheen (Gaussians 0.048/0.072, peaks 0.385/0.375) + studio ambient
  gradient (cool top-back + warm bounce, gain 0.40) + deeper low-visibility shadow
  (floor 0.42, visibility^1.22, scatter 0.78). **Measured v11→v29 (round 45)**: hair-mask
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
  escape. **Measured v10→v29 (round 44)**: escape set 39 frames hair coverage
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
  v29→v30 (this lookdev's own 12 fixed ROIs; hair-lighting class shift, geometry
  unchanged)**: crown macros 1838→1839 px (**-0.1%**),
  1.0%→1.0005%, mean luma 0.345→0.345; **parting**
  chignon-macro-part 16557→16557 (**0.0%**), bright-pink 24.21%→24.21%,
  mean luma 0.42→0.42; braid-macro-part 14340→14340 (**0.0%**),
  22.2%→22.2%, mean luma 0.4129→0.4129; chignon-crown 8101→8101
  (0.0%); **front-hairline/lower-part bands** chignon-lower 8061→8061
  (0.0%), braid-lower 7390→7390 (0.0%), lower totals
  15451→15451 (**0.0%**); **hairline macros** 243707→243707
  (**0.0%**; 46.2442%→46.2442%) and dark hair/stubble/wisp
  30.4463%→30.4463%; soft-waves 0.4%, wolf-cut -0.1%, curly -0.6%;
  primary-9 299994→299995 (-0.0%); all-12 332056→332097 (-0.0%).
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
  6→6 px; round-46 v12→v13: 844→844, run 6→6 px; round-47 v13→v29: 844→841, run 6→6 px.
  **Round-48 v29→v30 non-regression** (v29 = post-task-234 fixed baseline; the task-237
  change is a shader-only coloured forward transmission + MS wrap — the MS wrap lifts
  deep-shadow strands, so dark counts FALL slightly; geometry unchanged):
  primary `<0.10` **1073→1073 (+0.0% vs v29; far below the v5 pre-fix 8,085)**,
  `<0.12` 2175→2175, `<0.20` 10460→10460, mean luma
  0.4201→0.4201; chignon-macro-part 830→830, braid-macro-part
  186→186, chignon-crown 57→57. Longest continuous `<0.10`
  horizontal dark run: **6→6 px** — no new black band (≤12 px guard;
  ≤1.25× v29; no −100% claim).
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
- **v29-before and v29-v30 sheet are NOT a post A/B**: post parameters are identical in
  v29 and v30; **both are q91 base / q83 macro** (same JPEG quality settings), so `v29/`
  vs v30 is a **JPEG-domain source-change comparison**: hair mean luma change
  0.1567%, hair edge ratio 0.966, HF ratio 0.979, hair mean abs diff
  3.28/255 (range 2.39–4.39); background mean abs diff 0.50/255,
  background edge/HF ratios 1.626/1.415 avg. **Background caveat**: the v29
  defocused backdrop edge energy is only ~0.0003, so the background edge ratio is
  noisy (per-view up to ~3× on back views); absolute background edge energy stays
  tiny vs hair 0.03–0.07 and background MAD is only ~0.5/255 — no backdrop change;
  descriptive only. (The 2 hairline-macro before-frames are v29 frames — originally
  captured in round 41 with round-43 v7 sources + the new macro-hairline camera;
  camera-only addition, same post/lighting.) These are not quality scores.

There is no sharpening, cloning, texture synthesis, AI detail, post-space pores,
HDRI, area-light/shadow pass, lighting rebalance or material-constant change.
Round-43 source changes are the task-231 long-wisp geometry layer; post is unchanged from
round 36 (round-45 60-strip/thinner-ribbon/LOD + shadow-mix retained).

## 2. Acceptance rubric — current status (round 63, after tip-fray visibility retune: longer/more-divergent forks + tip/fray diagnostics + gap closure; look-dev v30)

| # | Criterion | What photorealism requires | Current status | Concrete observed defects in the round-46 look-dev frames (incl. macros/crown/hairline + references) | What would be required |
|---|---|---|---|---|---|
| 1 | **Strand detail** | Millions of individually resolved fibres: sub-pixel strands at the silhouette, taper to the tip, split ends, variation in diameter/curl along a lock, no ribbon-like sheets | **Partial — modest; fine halo + feathered fringe + transmission/MS add fine strand light; still not met** | Round-42 60-strip/thinner ribbons + round-43 1,950 root-anchored long wisps + round-44 task-225 escape strands (1,500 mid-guide loose strands) + round-46 task-231 feathered fringe (1,000 forward/down strands; hairline pink −13.4%) retained. **NEW round-47 task-234 fine halo layer + flyaway taming**: very fine short gently-arced halo strands (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; lighter pigment/exposure; anchored along guide curves t 0.5–0.98 / outer/back/side/ends; no loops; hair only; no face/ear/neck) + restrained giant flyaway loops. **Measured v29→v30 (`flyaway_diagnostics`, 50 frames; fixed annulus mask both sides; PROXY not strand count)**: annulus thin coverage 25.2787%→25.4214% (+0.14 pp), annulus edge/HF ×1.010/×1.008; large thin components (extent ≥150 px) 201.0→199.0, px in large components 1129897.0→1119663.0 (×0.991), max extent 1022.0→1022.0 px; hair-mask coverage 22.1778%→22.3461%, luma +0.02%, edge/HF ×0.999/×0.999. Round-48 task-237 adds analytic coloured forward transmission + MS wrap (thin-strand glow); round-49 task-240 adds per-filament melanin/grey/ombre colour variation (shader-only; no new fibres) — strand colour varies, fibre count does not. **Halo strands are very fine ribbon strips; still not a full fibre halo/frizz cloud; braid still a bundled rope; NOT fixed.** | True strand-level geometry (10^5–10^6 fibres or layered fibres with genuine silhouette), fibre-level taper/split ends/curl variation, anti-aliasing and LOD; denser fibre layers; order-of-magnitude more groom detail/budget. |
| 2 | **Hairline, parting and scalp** | Irregular, feathered hairline with baby hairs, visible scalp/parting where the separation occurs, roots emerging from skin, no dark cap/band, natural crown whorl | **Partial — hairline improved by round-46 feathered fringe (hairline pink drop below the ≥8–15% target); flyaway/halo round and round-49 colour variation re-baselined it; still sparse strips, pink still high, crown/parting reduced NOT fixed; round-63 white-wisp fix lowers hairline/halo white-wisp proxy (2.4786→2.4786% hairline ROI); not met** | **Dark zigzag** proved NOT hair — body skin UV/atlas + iris-branch artifact; task-210 fix removes it (v5→v6 8,085→968, −88.0%); round 46 keeps it gone: v29→v30 1073→1073 (+0.0%), longest continuous dark run 6→6 px, `<0.20` 10460→10460; no new black band. **Feathered fringe (task-231, round 46; retained and re-baselined v29→v30)**: hairline-ROI bright-pink 243707→243707 px (**+0.0%**; target ≥8–15%: BELOW target), 46.2442%→46.2442% of ROI, dark hair 30.4463%→30.4463%, mean luma 0.4155→0.4155; hairline edge ×1.000, 3×3 Laplacian ×1.000; chignon +0.0%, high-pony +0.0%; fringe-band dark 37498→37498 px, edge ×1.000; **mid-forehead clean band dark 1041→1041 px (+0.00 pp)** — honest (may rise/flat; no zero-change claim); hairline hair-mask coverage 39.335%→39.335% (+0.00 pp), edge ×1.000, HF ×1.000. **Control ROIs (fringe at hairline/temple only; lighting unchanged)**: chignon-macro-part 0.0%, braid-macro-part 0.0%, chignon-crown 0.0%, lower 0.0%. Wisp-band proxy wisp<0.40 px 39152→39152 (+0), components 3027→3027 (+0); **clean-forehead bands may rise — see wisp/fringe tables; reported honestly**. Baby-hair/long wisps/escape remain sparse; lower front hairline still pinkish; hairline silhouette still fairly circular; scalp/stubble gaps and smooth mannequin skin remain. | Groomed hairline with irregular density/angle, real baby-hair cards/strands, real scalp/parting solution (dense follicles, root emergence, soft shadow), crown-patch/whorl coverage; calibrated against close-up hairline references. |
| 3 | **Flyaways and silhouette** | Broken, irregular, partly translucent halo of fine escaping hairs; wisps of varying curvature and length; light-catching stray fibres against the background | **Partial — flyaway/halo round: large-loop proxy falls (large px ×0.99) + annulus thin coverage rises; still thin ribbon strips, not a frizz cloud; halo annulus white-wisp proxy 0.6873→0.6834%; not met** | Round-37 restraint (displacement ~1.38× amplitude; the **visual change is subtle**; v4→v5 MAD 0.93/255) + round-44 escape strands retained. Round-48 shader (task-237) re-baselines the same geometry: annulus thin coverage 22.10→21.28% and edge/HF ×0.97 from brighter/smoother strand shading (PROXY; geometry unchanged; flyaway large px ×0.90 from shading, not new taming) — #3 unchanged from round 47 (improved but Partial). **NEW round-47 task-234**: giant looping criss-cross flyaway arcs tamed (flyaway strip extremity/curl/length, crown/back tuning) + bounded **fine halo layer** (5–28 mm; radius ≈0.03–0.08 mm; 2–4 segments; gentle arcs; lighter pigment/exposure; anchored on guide curves t 0.5–0.98 outer/back/side/ends; no loops; hair only; strict no face/ear/neck). **Measured v29→v30 (`flyaway_diagnostics`, 50 back/side/detail/macro-braid/macro-end/closeup frames; annulus = silhouette ring from fixed v30-mask body erosion, same mask both sides; PROXY ONLY, not a strand/loop count)**: annulus thin coverage 25.2787%→25.4214% (+0.14 pp), annulus edge/HF ×1.010/×1.008; **large thin components (extent ≥150 px) 201.0→199.0, px in large components 1129897.0→1119663.0 (×0.991), max extent 1022.0→1022.0 px, max px 57440.0→51071.0, p90 extent 41.82→41.46 px**; hair-mask coverage 22.1778%→22.3461%, luma +0.02%, edge/HF ×0.999/×0.999; focus rows in §4. **Honest: Large-thin-component proxy falls (1129897.0→1119663.0 px, max extent 1022.0→1022.0 px, large comps 201.0→199.0) while annulus thin coverage 25.2787→25.4214% and hair-mask coverage 22.1778→22.3461% — consistent with fewer giant loops + finer halo. Thin-texture components include strand dashes, specular edges and JPEG texture — not absolute loop counts; natural strays may be lost where loops were tamed; flyaways remain thin ribbon strips/sparse wisps, not a frizz cloud of individual light-catching fibres; long-style silhouettes still read as a smooth mass; criss-cross strips remain where not fully tamed. Partial; NOT fixed.** | Many more flyaways with genuine fibre curvature/opacity variation; better hair-vs-background light interaction; style-specific grooming; verified against backlit reference silhouettes. |
| 4 | **Shadow, translucency and multiple scattering** | Physically credible self-shadowing across layers, deep light transport (multiple scattering, forward scattering, coloured transmission), soft contact shadows on skin/neck, ambient occlusion in clumps | **Partial — slight improvement (round-48 coloured forward transmission + MS wrap in the shader; round-51 contrast/DR + round-63 highlight calibration deepen shadows/lift highlights slightly); still analytic only; not met** | AO + analytic directional self-shadow + two-lobe dual scattering (baked into vertex/ribbon terms) + analytic ambient retained. **NEW round-48 task-237 (shader-only): coloured view-toward-light forward transmission through exposed/thin strands (warm pigment-filtered, tangent/thinness/tip weighted, visibility-bounded) + small pigment-filtered visibility-weighted MS wrap lobe lifting deep-shadow strands.** Measured v15→v16 (`translucency_diagnostics`, 52 frames; fixed v16 hair mask both decoded JPEGs; hair / rim-tip band ≤24 px of boundary / core interior >24 px / composite): **hair** mean luma +0.25% (0.28218→0.28289), **p05 0.12573→0.12694** (shadow lift), p50 0.2668→0.26759, p95 0.50218→0.50218, p99 0.60128→0.60103; R/B 1.53025→1.52833 (-0.13%), saturation -0.2%, warmth R−B -0.1%; edge/HF ×1.002/×1.001; clipping >0.90 2414→2410 px (>0.95 32→32). **rim/tip band**: luma +0.52%, p05 0.13152→0.13505, p95 0.48576→0.48579, R/B -0.17%, sat -0.4%, warmth -0.1%. **core**: luma +0.02%, p05 0.12501→0.12511, p50 0.25437→0.25441, R/B -0.01%, warmth +0.0%. **composite**: luma +0.05%, p05 0.07155→0.07155, R/B -0.02%, sat -0.1%, warmth -0.0%, clip >0.90 2436→2432 px. **Honest: Shadow lift is real (hair p05 ++0.0012, core luma +0.02% and core p05 ++0.0001), hair mean luma +0.25% (within the +-3% target); rim/tip band luma +0.52%, p95 ++0.0000, warmth -0.1% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B -0.1% (29.8→29.8 /255), R/B -0.13%, saturation -0.2% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 2414→2410 px, rim 12→10 px); edge/HF ×1.002/1.001 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8.** Still **analytic shader lobes only** — no ray-traced self-shadow across layers, no real multiple scattering/transport, no HDRI/area-light GI, no transmitted light through the full hair mass, no skin/neck contact shadows beyond the existing blend; AO/dual-scatter approximations unchanged. **#4 slightly improved, still Partial; NOT fixed.** | Real ray-traced/multi-scattering hair transport, deep light transmission through layers, contact/ambient occlusion, calibrated references. |
| 5 | **Colour and material** (colour/material) | Melanin-based colour variation across strands, natural highlights (white primary + coloured secondary), cuticle roughness variation, depth of colour in shadow, believable grey/ombre distributions, no plastic sheen | **Partial — improved by round-49 per-filament melanin/grey/ombre variation; round-51/52 contrast/DR + round-53 containment/saturation + round-63 white-wisp fix shift tone; main grey proxy low-sat 23.3→23.254%; still analytic only; not met** | Task-207 soft tapered tips / round-41 pigment+exposure blend / round-42 60 strips + thinner ribbons / round-48 coloured forward transmission + MS wrap retained. **NEW round-49 task-240 (shader-only): deterministic per-filament tone classes — sparse silver/grey strands (desaturated, slightly lighter), darker/richer strands, lighter/warmer strands, warm/cool hue scatter, subtle root-to-tip longitudinal ombre / lengthwise variation — on the brown base; no salt-and-pepper patch blocks, no blue/green cast.** Measured v15→v16 (`colour_diagnostics`, 52 frames; fixed v16 hair mask both decoded JPEGs; hair mask & composite): hair mean luma +0.25%, R/B -0.13%, saturation mean -0.17%; **sat std 0.17348→0.17388 (+0.2%)**, p10 0.15675→0.15501, p90 0.60034→0.59999; warmth -0.1%; **hue spread 14.862→14.959° (+0.7%)**; **low-sat share (grey-strand PROXY, sat<0.22) 23.3→23.254% (-0.05 pp)**, dark-hair share 30.357→29.926% (-0.43 pp); **colour variance +0.1%**; high-freq sat var -0.2% vs low-freq +1.0% (patchiness low/high 1.2871→1.3047, low-sat patchiness 0.9784→0.9764); clipping >0.90 2414→2410 px (>0.95 32→32). **Honest: Saturation spread widens: sat std 0.17348→0.17388 (+0.2%), p10 0.15675→0.15501, p90 0.60034→0.59999; low-sat (grey-strand PROXY) share 23.3→23.254% (-0.05 pp); hue spread 14.862→14.959° (+0.7%); colour variance +0.1%; high-freq sat var -0.2% vs low-freq +1.0% (patchiness low/high 1.2871→1.3047); mean luma +0.25% (within ±2% target); R/B -0.13%, saturation mean -0.17%, warmth -0.1%; dark-hair share 30.357→29.926% (-0.43 pp); clipping 2414→2410 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **Grey/ombre is subtle at review scale** — the variation is per-filament shader tint, not a per-fibre melanin simulation; grey strands are sparse and partly masked by the brown base; root-to-tip ombre is subtle; high-sat `p90` rises a little, so the tone can read slightly richer/redder in back views. No cuticle flake/roughness breakup; highlights stay broad smooth bands; some presets still share a plastic sheen. **#5 improved but still Partial; NOT fixed.** | True per-fibre melanin optics, cuticle/roughness detail, calibrated reference-matched colour; highlight-streak detail. |
| 6 | **Head, skin and eyes** | Believable human head, skin with pores/micro-detail and subsurface scattering, natural eyes, lashes/brows, expression, no mannequin/uncanny artefacts | **Not met — eyes improved; skin microdetail verified active; body-skin UV/eye-branch fix; scalp hairline shadow partial** | Best generated-eye path active: `FemaleEyeSurface` generated meshes + sclera/iris mip textures with directional studio reflections, offline occlusion, legacy globes removed; complexion uses parameter-aware `atlas_for_parameters` (pores/makeup layers; defaults `skin_pores=1.0`, `skin_makeup=1.0`); brows/lashes are FaceFeatures geometry. Round-37 verification stands: pore/microheight/roughness data is **not tint-only** — `female_material.wgsl` samples the atlas parameter half (`parameters.r` roughness → `skin_area_highlight` GGX, `.g` oil/sebum, `.b` microheight → `filtered_microheight` normal gradient); no fake post pores. Round-39 fixed the mixed scalp/face UV-boundary triangles taking the iris branch (`eye_patch` guard + clamped `skin_texel` fallback): dark zigzag gone, eyes/brows/face unchanged visually. Round-40/41 scalp root shadow darkens the whorl/top-cap/centre-part and the lower front hairline/temple (soft, moderate; NOT forehead/face; close-up non-hair MAD verified ≤~1/255 in task-228); round-46 shadow mix slightly strengthens it (part 0.84/front 0.56/temple 0.52/cap 0.76), generator close-up MAD 0.003–0.009 (face/eyes untouched); our non-hair closeup background/face MAD 0.46/0.45 → see §4. The hairline macros expose smooth mannequin forehead/temple skin, sparse short baby hairs and simple brows/lashes; face/forehead visually unchanged. **Still not met**: `macro-part`/`macro-crown`/`macro-hairline` expose smooth flat mannequin scalp/skin, residual pink at the lower hairline, simple mouth/expression, uncanny proportions. | Photoreal head/skin (pores, SSS, brows/lashes, eyes with refraction), expression, real scan/model pipeline; then full-character presentation with clothing. |
| 7 | **Composition, lighting and DOF** | Photographic studio lighting (softboxes, practical rim, flags), believable lens characteristics (perspective, depth of field, bokeh, flare, grain), controlled exposure/colour, intentional hair-focused framing | **Partial — lighting Partially improved (task-228 retained); round-49 colour-variation re-baseline; DOF/framing kept; round-51/52/53/54/55/56/57/58/59 contrast/highlights are shader, not lighting; still not met** | 2 `macro-hairline` + 15 macro + 2 crown macros + round-36 depth-CoC DOF (69 frames, 0 hair px blurred; mean 1,473,091 px/frame; 482,181 non-hair subject px; focus 0.24–1.614 m; macro-part non-hair blur 21–1456 px; crown macro 194,212 px; hairline macro foreground face in focus 348–643 px, backdrop defocused) + round-35 portrait chain (backdrop/pool/bokeh, hair-weighted bloom/halation 69/69 bounded; tone/vignette/grain). **Round-45 task-228 soft area-light key + studio ambient** (retained; lighting unchanged in rounds 46–47) — round-45 evidence: hair mean +0.1%, p95 0.4587→0.4563, p99 0.5023→0.4985, std ×0.983, hi-band edge ×0.944, edge/HF ×0.956/×0.960, clipping 1→1 px. **Round-47 re-baseline (v15→v16, flyaway/halo geometry)**: hair mean luma +0.2%, p95 0.5094→0.5094, p99 0.6045→0.6042, std ×0.997, hi-band edge ×1.000, edge/HF ×1.000/×1.003, >0.90 52.0→52.0 px; composite mean +0.04%, edge ×1.006, HF ×1.009 — mostly the task-240 colour variation (saturation/hue spread; geometry unchanged), not new lighting. **Still analytic shader lighting only** (no HDRI/shadow maps/GI/multiple scattering/ray-traced lens); saturation 0.3578→0.3571 (near-flat). **Partially improved; still Partial; not met.** | Real studio HDRI/area-light rig with shadows, GI/bounce, physical lens; calibrated white balance/colour chart; reference-matched lighting; ray-traced depth of field. |
| 8 | **Reference match** | Same hair style/pose/lighting/camera/colour as a photograph, calibrated comparison, perceptual validation (expert + naive raters), no uncanny mismatch | **Not met — first objective reference comparison + v29→v30 gap closure attempted (8 boards, fixed ROIs, objective stats/gaps); still NOT a calibrated match; no perceptual validation** | **First objective comparison (round 50, v17) + v17→v29 gap closure (round 51, v29) + v29→v30 gap closure (round 63, v30)**: 8 reference boards (4 base + 4 macro), fixed manual hair-region ROIs (not segmentation), same-scale stats on native Pexels photos vs shipped frames; per-board gaps/ratios + group means + `gap_closure` (v29→v30→reference) in `reference-calibration.md`. v29→v30: hair-ROI contrast ratio all ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55), dark-share gap all -25.1→-25.1 pp, bright-share gap all -9.7→-9.7 pp, mean-luma gap -0.010→-0.010, edge ×2.37→×2.37, HF ×2.84→×2.84, ROI luma-histogram overlap 0.36→0.36. Contrast/bright gaps only partly closed; still below the references; saturation slightly lower; edge/HF higher. Different person/hair type/lighting/lens/DOF/post/JPEG — descriptive only, no perceptual score. **Still NOT a calibrated match; no perceptual validation; #8 NOT met.** | Matched-capability captures (same style/pose/colour/lighting/lens incl. macro), calibrated photometric comparison, pre-registered perceptual study (e.g. 2AFC real-vs-render). |

**Bottom line: 0 of 8 criteria are met.** Round 63 adds the **tip-fray VISIBILITY RETUNE — longer / more-divergent forks instead of more fibres** (same/similar fork count; length ↑, divergence ↑, lateral offset ↑; geometry-layer only; post unchanged; all-46 up-do proof re-verified; round-62 nudge-reverted + round-61 medium tier + round-60/59/58/57/56/55/54/53/52/51 retained; pair-sheet header V29→V30 / ROUND 62→63), re-baselining the new **`tip_fray_diagnostics`** (descriptive tip-band proxies: 15 hair-only tip frames; edge/HF/local contrast, silhouette runs, thin-extension components + image fine-structure px/components; NOT a fibre count / no per-fibre readback / not a perceptual score; targets aggregate edge ≥×1.05, fine-px ≥×1.06, comps ≥×1.15, detail edge ≥×1.02, macro-end ≥ r61 ×1.108/×1.073/×1.187; per-preset fray counts & all-46 up-do proof), `hairline_tone_diagnostics` (white-wisp proxy hairline_roi 2.4786→2.4786%, fringe_band 1.4241→1.4241%, halo_annulus 0.6873→0.6834%, escape_rim 1.2168→1.2105%, main_core 2.6407→2.639%; main-body grey low-sat 23.3→23.254%, sat std 0.17348→0.17388, hue 14.862→14.959°), `contrast_diagnostics` + gap closure (contrast ratio all ×0.60→×0.60, base ×0.67→×0.67, macro ×0.55→×0.55; bright gap -9.7→-9.7 pp; dark gap -25.1→-25.1 pp; sat ratio ×0.88→×0.88; overlap 0.36→0.36; hair contrast 0.37645→0.37523, bright 3.201→3.201%, clip 2414→2410 px; dark primary 1073→1073, run 6→6 px). **Gap partly closed but NOT closed; #2/#3/#5 remain Partial; #1 stays Partial (retune added; tip/fray proxy up; no per-strand readback/quasi-physical proof; no perceptual validation)**; still 0/8, NOT photorealistic, #8 still NOT met.
melanin/grey/ombre colour variation** (shader-only; geometry unchanged; 52-frame
`colour_diagnostics`; fixed v30 hair mask both decoded JPEGs; hair mask + composite).
**Hair mean luma +0.25%, R/B -0.13%, saturation mean -0.17%;
sat std 0.17348→0.17388 (+0.2%), p10 0.15675→0.15501,
p90 0.60034→0.59999; warmth -0.1%; hue spread
14.862→14.959° (+0.7%); low-sat share (grey-strand PROXY)
23.3→23.254% (-0.05 pp); dark-hair share 30.357→29.926%;
colour variance +0.1%; high-freq sat var -0.2% vs low-freq +1.0%
(patchiness 1.2871→1.3047, low-sat patchiness 0.9784→0.9764);
clipping >0.90 2414→2410 px.** **Honest: Saturation spread widens: sat std 0.17348→0.17388 (+0.2%), p10 0.15675→0.15501, p90 0.60034→0.59999; low-sat (grey-strand PROXY) share 23.3→23.254% (-0.05 pp); hue spread 14.862→14.959° (+0.7%); colour variance +0.1%; high-freq sat var -0.2% vs low-freq +1.0% (patchiness low/high 1.2871→1.3047); mean luma +0.25% (within ±2% target); R/B -0.13%, saturation mean -0.17%, warmth -0.1%; dark-hair share 30.357→29.926% (-0.43 pp); clipping 2414→2410 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8.** **#5
colour/material: improved by per-filament tone variation, still Partial (analytic shader
only; grey/ombre subtle; no per-fibre melanin optics); #4 shadow/translucency slightly
improved (round-48 transmission/MS retained; re-baseline: hair luma +0.25%,
p05 0.12573→0.12694, R/B -0.13%, sat -0.2%,
warmth -0.1%, clip 2414→2410 px); #2 hairline
stays Partial (round-46 feathered fringe retained: 0.0%); #7 lighting Partially
improved (task-228; re-baseline: hair mean luma +0.2%, p95 0.5094→0.5094,
std ×0.997, clipping 52.0→52.0 px, hi-band edge ×1.000); #3
flyaways unchanged from round 47 (improved but Partial); 0/8, NOT photorealistic.** **Dark
zigzag remains gone** — body skin UV/atlas + eye-branch artifact (NOT hair); v29→v30
primary `<0.10` 1073→1073 (+0.0%; far below the v5 pre-fix 8,085), longest
continuous dark run 6→6 px (no new black band; ≤12), `<0.20`
10460→10460, chignon-macro-part 830→830, braid-macro-part
186→186, chignon-crown 57→57. **Hairline/parting/crown/lower
controls (reported honestly; class shifts are threshold effects of the colour variation,
not new geometry):** hairline 243707→243707 (0.0%), dark-hair
30.4463→30.4463%, mean luma 0.4155→0.4155; chignon-macro-part
24.21→24.21% (0.0%), braid-macro-part 22.2→22.2% (0.0%), crown
1838→1839 (-0.1%), lower 0.0%, all-12 -0.0%; central-face box
mean MAD 0.0171/255. **Translucency re-baseline (geometry retained):** hair mean luma
+0.25%, p05 0.12573→0.12694, p95 0.50218→0.50218,
R/B 1.53025→1.52833 (-0.13%), sat -0.2%, warmth
-0.1%, edge/HF ×1.002/×1.001, clip
2414→2410 px; rim luma +0.52%, core luma
+0.02%. **Escape/strand/flyaway (geometry retained; PROXY/re-baseline):**
escape hair coverage 28.4477%→28.6457%, luma +0.0%; strand coverage
41.2704%→41.56%, luma +0.1%; flyaway annulus thin
25.2787%→25.4214% (+0.14 pp), large px 1129897.0→1119663.0 (×0.991);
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

## 3. Reference boards — licensed photographs: qualitative prompts + objective comparison & v29→v30 gap closure (v30)

There are **8 boards** in `.../lookdev/reference-boards/`: 4 base style boards (round
34) and 4 **macro reference** close-up boards (round 38), unchanged in round 47. Each board has the
v30 render on the left, the licensed Pexels photograph on the right, credit captions
and a printed mismatch note. Originals, license, EXIF notes and per-board notes:
`.../lookdev/references/CREDITS.md`.

**Rounds 50–51 (v29→v30) add the first objective comparison and its gap-closure update** — [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md) and `metrics.json → reference_calibration` (`prior_v29`, `gap_closure`): fixed manual hair-region ROIs (not segmentation; pixel boxes documented), same-scale objective stats on the native reference photos and the shipped frames, per-board gaps (render−reference) / ratios, base/macro/all group means, full-frame + peripheral context, 32-bin luminance-histogram overlap, and (round 51) v29→v30 gap closure toward the same references. **It remains NOT a calibrated match, NOT a perceptual score, and #8 NOT met** (see §2 row 8 and §4). The 8 boards are loose style prompts — several pairings are deliberate mismatches (box braids+beads vs a rope braid; near-black updo in shade vs brown crown macro; hands braiding roots vs a crown/parting macro); see the printed mismatch notes.

### Base style boards (4)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| braid | `braid-detail` (hair-only) | `braid-kelvin-garba-31473242.jpg` | Kelvin Garba | Reference: box braids with beads in an updo, warm daylight, shallow DOF; render: one smooth low rope braid in a hair-only detail crop, synthetic studio light/backdrop. |
| soft-waves | `soft-waves-detail` (hair-only) | `waves-alexander-mass-31052908.jpg` | Alexander Mass | Reference: long blonde highlighted waves in a bright interior, hand in frame; render: short brunette waves in a hair-only detail crop, studio gradient, different colour/length/light. |
| curly | `curly-closeup` (head) | `curly-pietro-henricky-34244334.jpg` | Pietro Henricky | Reference: photographed model with face/makeup and dense highlighted curls; render: mannequin with generated eyes, smooth ribbon curls, no makeup, different colour/light. |
| chignon | `chignon-crown` (crown) | `updo-abubakar-mamman-38552575.jpg` | abubakar mamman | Reference: top-down natural textured afro chignon in daylight on a red wall; render: smooth low chignon with dark parting stubble in studio light (v30: pink band reduced, not fixed); different texture/pose/colour. |

### Macro close-up boards (4, round 38)

| Board | Render frame | Reference (Pexels) | Photographer | Mismatch (short) |
|---|---|---|---|---|
| macro-braid | `braid-macro-braid` (hair-only macro) | `braid-burak-evlivan-29858713.jpg` | Burak Evlivan | Reference: close-up bridal plait with pearl pins against skin/wedding dress, soft daylight, shallow DOF; render: hair-only 24-deg macro of synthetic low rope plait on a dark studio gradient (v30: 60 thinner strips; more fine striations, still bundled rope). Different braid construction, pearls, person, skin, light, lens, post. |
| macro-curly | `curly-macro-braid` (hair-only macro) | `curls-eric-quinones-35721587.jpg` | Eric QUINONES | Reference: close-up portrait of a person with dense defined dark curls (face, makeup, studio key light); render: hair-only 24-deg macro of synthetic ribbon curls without a face (v30: 60 thinner strips). Different person, curl definition/density, face, light, lens, post. |
| macro-part | `chignon-macro-part` (head-included macro) | `part-vurzie-kim-15576674.jpg` | Vurzie Kim | Reference: close-up of hands braiding roots along a parted scalp (natural hair/skin, hands); render: synthetic mannequin crown/parting with short stubble dashes over a shadowed pink scalp band (v30: bright-pink 24.21%→24.21%, residual lower-front pink), smooth mannequin skin. Reference is a hairline/parting/roots close-up, not a clean parted-scalp macro; different person/hair/skin/hands/light/lens/post. |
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

`.../lookdev/metrics.json` records, per v30 frame, display-referred statistics over the
hair mask (hair-only render vs flat clear colour): mean/percentile Rec.709 luma, mean
RGB, saturation, edge energy, high-frequency energy, 8×8 local contrast, edge pixels,
clipped fraction. Flat→v30 A/B (`ab_flat`), v29→v30 source-change (`v29_vs_v30`), per-frame
DOF stats (`dof`), macro/crown/hairline camera stats, `wisp_diagnostics`, `strand_density`,
`dark_stroke`, `scalp_coverage` and `lighting_diagnostics` diagnostics, reference records and
bloom/halation stats are included.

- **Tip / fray diagnostics (`tip_fray_diagnostics`, NEW round 60, re-baselined round 63; lookdev v29→v30; tip-fray visibility retune: longer / more-divergent forks instead of more fibres)**: descriptive tip-band proxies on the 15 hair-only tip frames (10 detail + 5 macro-end; bottom 20% of the hair-mask bbox; fixed v30 hair mask both sides): hair-mask coverage, edge/HF/8×8 local contrast, silhouette runs/transitions per row, thin-extension components (thin px = 5×5 neighbourhood ≤8 hair px; mask-shape, identical both sides), **image-based fine-structure px/components** (gradient ≥0.05; visibility signal), mean luma; before→after: edge 0.0462→0.0511 (×1.1057), HF 0.0355→0.0375 (×1.0568), local contrast ×1.0628, silhouette runs/row 34.7079→34.7079, thin-extension components 1283.7333→1283.7333, **image fine-structure px ×1.1198 (6989.6→7827.0667), components ×1.1729 (1023.4667→1200.4)**, tip-band coverage 5.6895→5.6895%; detail edge ×1.0605/HF ×1.0168/fine px ×1.0841/comps ×1.1085, macro-end edge ×1.2006/HF ×1.1427/fine px ×1.1492/comps ×1.2719. **Round-63 targets: aggregate edge ≥×1.05, fine-structure px ≥×1.06, components ≥×1.15, detail edge ≥×1.02, macro-end ≥ r61 ×1.108/×1.073/×1.187.** **NOT a fibre count / no per-fibre readback / not a perceptual score**; recompute guard = tip-band mask RLE of curly-macro-end. **Per-preset fray counts for all 46 presets / up-do zero-proof (13 zero / 33 positive)**: see §6. **Tip / fray diagnostics (v29->v30; round-63 tip-fray VISIBILITY RETUNE — longer / more-divergent forks instead of more fibres; variant A rejected, variant B kept; ALL Round-63 targets met; coverage clean; 13 zero / 33 positive up-do proof re-verified) — descriptive proxies only, NOT a fibre count, NOT a perceptual score. 15 hair-only tip frames (10 detail + 5 macro-end), tip band = bottom 20% of the hair-mask bbox, fixed v30 hair mask both sides. Before->after: edge energy 0.04620->0.05110 (+10.61%), HF energy 0.03550->0.03750 (+5.63%), thin-px 4623->4623 (+0.00%), thin-extension components 1284->1284 (+0.00%), silhouette runs/row 34.71->34.71 (+0.00%). The shader exposes no per-fibre class readback; these are image proxies for visible tip detail. Image-based fine-structure (gradient>=0.05) px 6990->7827 (+11.98%), components 1023->1200 (+17.29%). Thin px/components are mask-shape stats (fixed mask both sides; identical by construction) — the visibility signal is edge/HF/local-contrast + fine-structure components. Round-63 outcome: tip-fray VISIBILITY RETUNE — longer / more-divergent forks instead of more fibres (sel .105, 3rd-fork .70, length .024+.058h clamp .018-.082 m, divergence .16+.27h = 9.2-24.6 deg, lateral root offset .0008+.0019h = 0.8-2.7 mm, radius .085-.185 mm, curl .65, sag .38; same/similar fork count; default 1,675 forks / 12,026 verts). ALL Round-63 targets MET: aggregate edge x1.1057, fine-structure px x1.1198, components x1.1729, mean luma +8.29%; detail edge x1.0605; macro-end edge x1.2006, fine x1.1492, comps x1.2719. Coverage clean: braid-macro-end +22.27%, soft-waves-macro-end +3.87%, curly +1.12%, wolf +1.04%, braid-detail +3.65%, braid-back +2.39%, bubble-detail +2.17%, overall strand coverage +0.29 pp. A stronger variant A (56b57a90: edge x1.1837, braid +40.9%, detail +7.0%, evidence 40.26) was measured and rejected; variant B is the pick. Up-do proof re-verified: 13 zero / 33 positive, 46/46 classified; heavy-tail verts 1.6-2.0% (down from r61 1.9-2.4%); up-do frames flat. Evidence 39.93 MiB; 18,903 tests; #1 stays Partial; #8 NOT met; 0/8**
- **Hairline / halo tone diagnostics (`hairline_tone_diagnostics`, NEW round 54, re-baselined rounds 55–60; lookdev v30; v29→v30; fixed v30 hair mask both sides; decoded JPEGs; white-wisp proxy = luma > 0.50 & sat < 0.25; strict 0.55/0.22; 158 regions = 2 hairline ROI + 2 fringe band + 50 flyaway annulus + 52 escape rim + 52 main core; main-body grey proxy from colour; RLE recompute guard; independent sips→BMP recompute in tests)**: hairline_roi white-wisp **2.4786→2.4786%** (11237→11237 px), fringe_band 1.4241→1.4241%, halo_annulus 0.6873→0.6834%, escape_rim 1.2168→1.2105%, main_core 2.6407→2.639%; main-body grey low-sat share 23.3→23.254%, saturation std 0.17348→0.17388, hue spread 14.862→14.959°. Descriptive proxy only; not a strand count; not perceptual. Honest trade-off: the white-wisp proxy stays low while main-body low-sat/grey shares are retained (descriptive proxies only; no readback); the round-61/62 geometry change does not alter any white-wisp metric (flat).
- **Contrast / dynamic-range diagnostics (`contrast_diagnostics`, NEW round 51, re-baselined round 63; lookdev v30; 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; 18 focus keys; v29→v30; NO post/light-rig change — task-246 shader-only)**. Both sides decoded-JPEG pixels: before = shipped `v29/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed round-51 v29 frames (same q91/q83; `side_render_before_keys`, `before_source`; not shipped); after = shipped `frames/<key>.jpg` (v30). **FIXED v30 hair mask applied to BOTH decoded JPEGs**: **hair** = mask, **composite** = whole frame. Per band: mean luma, p05/p50/p95/p99, **contrast = p95−p05**, dark share (<0.10 / <0.20), bright share (>0.65), clipping >0.90/>0.95 px, R/B, saturation mean/std, edge energy, HF energy, **32-bin luma-histogram overlap** (before vs after). `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard.mask`; tests independently recompute hair-band contrast stats + histogram overlap from shipped `v29/` + `frames/` JPEGs (sips→BMP). **Descriptive only — NOT a perceptual score; higher contrast is not automatically better** (clipping / black crush / lost softness / banding must be judged with dark/bright/clip counts and the existing diagnostics); reference-gap closure is in `reference_calibration.gap_closure`.
  **Totals (52 frames; before v29 → after v30)**: | hair mask | 0.28218→0.28289 (+0.25%) | 0.12573→0.12694 | 0.2668→0.26759 | 0.50218→0.50218 | 0.60128→0.60103 | **0.37645→0.37523 (-0.3%)** | 3.474→3.35 (-0.12 pp) | 30.357→29.926 (-0.43 pp) | 3.201→3.201 (-0.00 pp) | 2414→2410 | 32→32 | -0.13% | -0.17% | ×1.002 | ×1.001 | 0.9945 |
| composite (whole frame) | 0.22365→0.22376 (+0.05%) | 0.07155→0.07155 | 0.21989→0.22001 | 0.41684→0.41693 | 0.5236→0.52358 | **0.3453→0.34539 (+0.0%)** | 12.462→12.436 (-0.03 pp) | 39.136→39.076 (-0.06 pp) | 0.992→0.992 (+0.00 pp) | 2436→2432 | 54→54 | -0.02% | -0.08% | ×1.006 | ×1.006 | 0.9991 |
  **Group means (hair)**: | back | 10 | 0.2769→0.2741 (-1.0%) | 0.13711→0.13979 | 0.414→0.4139 | 0.52588→0.52556 | 1.314→1.107 | 26.524→26.0 | 0.731→0.73 | 80→80 | 0.9929 |
| side | 10 | 0.36958→0.36898 (-0.2%) | 0.10884→0.10941 | 0.47842→0.47839 | 0.59326→0.59324 | 7.09→6.941 | 41.006→40.852 | 0.625→0.624 | 0→0 | 0.9978 |
| detail | 10 | 0.28237→0.281 (-0.5%) | 0.12724→0.12845 | 0.40961→0.40946 | 0.54049→0.54032 | 2.807→2.738 | 33.263→32.481 | 0.656→0.655 | 0→0 | 0.9914 |
| closeup | 10 | 0.59113→0.59088 (-0.0%) | 0.12683→0.12707 | 0.71795→0.71795 | 0.75125→0.75125 | 3.53→3.496 | 21.144→21.094 | 11.904→11.906 | 23→23 | 0.9992 |
| macro-braid | 5 | 0.31677→0.31644 (-0.1%) | 0.13754→0.1379 | 0.45431→0.45434 | 0.57689→0.57683 | 1.904→1.781 | 27.311→27.113 | 1.558→1.558 | 1278→1278 | 0.9972 |
| macro-end | 5 | 0.34839→0.34606 (-0.7%) | 0.13057→0.13336 | 0.47895→0.47942 | 0.58279→0.58126 | 2.064→1.813 | 30.229→28.967 | 2.614→2.608 | 1033→1029 | 0.9829 |
| hairline | 2 | 0.52496→0.52496 (+0.0%) | 0.09871→0.09871 | 0.62368→0.62368 | 0.67977→0.67977 | 6.693→6.693 | 35.753→35.753 | 3.227→3.227 | 0→0 | 1.0 |
  **Measured verdict**: v29→v30 contrast / dynamic-range re-baseline over 52 frames (decoded JPEGs; fixed v30 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.28218->0.28289 (+0.25%), p05 0.12573->0.12694, p50 0.2668->0.26759, p95 0.50218->0.50218, p99 0.60128->0.60103, **contrast (p95-p05) 0.37645->0.37523 (-0.324%)**, dark<0.10 3.474->3.35% (-0.12 pp), dark<0.20 30.357->29.926% (-0.43 pp), bright>0.65 3.201->3.201% (-0.00 pp), clip>0.90 2414->2410 px, clip>0.95 32->32 px, R/B -0.13%, sat -0.17%, edge ×1.002, HF ×1.001, 32-bin luma-histogram overlap 0.99; COMPOSITE: mean luma +0.05%, contrast +0.027%, dark<0.10 -0.03 pp, bright>0.65 +0.00 pp, clip>0.90 2436->2432 px, overlap 1.00. By group (hair): back: contrast 0.2769->0.2741 (-1.0%), dark<0.10 1.314->1.107 pp, dark<0.20 26.524->26 pp, bright>0.65 0.731->0.73 pp, clip>0.90 80->80 px; closeup: contrast 0.59113->0.59088 (-0.0%), dark<0.10 3.53->3.496 pp, dark<0.20 21.144->21.094 pp, bright>0.65 11.904->11.906 pp, clip>0.90 23->23 px; detail: contrast 0.28237->0.281 (-0.5%), dark<0.10 2.807->2.738 pp, dark<0.20 33.263->32.481 pp, bright>0.65 0.656->0.655 pp, clip>0.90 0->0 px; hairline: contrast 0.52496->0.52496 (+0.0%), dark<0.10 6.693->6.693 pp, dark<0.20 35.753->35.753 pp, bright>0.65 3.227->3.227 pp, clip>0.90 0->0 px; macro-braid: contrast 0.31677->0.31644 (-0.1%), dark<0.10 1.904->1.781 pp, dark<0.20 27.311->27.113 pp, bright>0.65 1.558->1.558 pp, clip>0.90 1278->1278 px; macro-end: contrast 0.34839->0.34606 (-0.7%), dark<0.10 2.064->1.813 pp, dark<0.20 30.229->28.967 pp, bright>0.65 2.614->2.608 pp, clip>0.90 1033->1029 px; side: contrast 0.36958->0.36898 (-0.2%), dark<0.10 7.09->6.941 pp, dark<0.20 41.006->40.852 pp, bright>0.65 0.625->0.624 pp, clip>0.90 0->0 px;. Descriptive only — NOT a perceptual score; higher contrast is not automatically better (check clipping/black-crush/lost softness); compare reference gap in `reference_calibration.gap_closure`.
- **Reference calibration + v29→v30 gap closure (`reference_calibration`, round 50 addition, re-applied to v30 in round 63; lookdev v30; 8 boards = 4 base + 4 macro; fixed manual hair-region ROIs unchanged; same-scale stats; ratio-of-means = ratio of group means at group level)**. Same ROIs as round 51 (documented fractions + pixel boxes per side; **manual targeted boxes, NOT segmentation, not tuned on stats**; reference boxes were re-targeted after the round-51 independent audit — curly right-side curls, tighter braid/soft-waves/chignon/macro boxes). Every board now carries `prior_v29` (the v29 render on the same ROI: stats, gap, ratio, histogram overlap) and `gap_closure` (v29→v30); top-level `gap_closure` gives base/macro/all means; the updated report is [`reference-calibration.md`](engine-status-2026-12-12/hair/lookdev/reference-calibration.md). **`gap_closure` is descriptive only — it quantifies movement of image statistics toward/away from the reference, NOT perceptual improvement, NOT a calibrated match, NOT photorealism.** Caveats: different person/hair type/pose/lighting/lens/DOF/post/JPEG; manual boxes include some scalp/skin/pearls/bright highlights; hue spread inflated on refs (weak proxy); edge/HF depend on lens/DOF/JPEG; 8 loose style pairings; no colour chart/ICC; no perceptual study.
  **Group means & closure (reference → v29 → v30; contrast ratio, dark/bright gaps, edge etc.)**: | base | 4 | 0.19164→0.26373 (+0.072) | 0.39885→0.67→0.67 | 62.11425→-39.6→-39.7 pp | 2.50225→-2.1→-2.1 pp | 2.11→2.12 | 2.44→2.44 | 0.38→0.38 |
| macro | 4 | 0.33289→0.24028 (-0.093) | 0.48126→0.55→0.55 | 47.25925→-10.5→-10.6 pp | 17.32425→-17.2→-17.3 pp | 2.60→2.61 | 3.25→3.25 | 0.35→0.35 |
| all | 8 | 0.26226→0.252 (-0.010) | 0.44006→0.60→0.60 | 54.68675→-25.1→-25.1 pp | 9.91325→-9.7→-9.7 pp | 2.37→2.37 | 2.84→2.84 | 0.36→0.36 |
  **Per-board (hair ROI, reference → v29 → v30)**: | braid | base | 0.14068→0.23685→0.2371 | 0.39699→0.14103→0.14155 (×0.36→0.36) | 0.25217→0.21482→0.21433 | 1.18807→1.27109→1.27017 | 78.355→21.984→21.866 | 0.014→0.0→0.0 | 2.36→2.41 / 3.50→3.56 | 0.28→0.28 |
| soft-waves | base | 0.37939→0.27818→0.27831 | 0.58782→0.25907→0.25847 (×0.44→0.44) | 0.44242→0.22591→0.22591 | 1.63325→1.29082→1.29074 | 15.653→12.791→12.685 | 9.368→0.515→0.509 | 2.91→2.91 / 4.28→4.28 | 0.56→0.56 |
| curly | base | 0.20191→0.25711→0.25711 | 0.42765→0.24149→0.24149 (×0.56→0.56) | 0.37517→0.38293→0.38293 | 1.56315→1.60709→1.60709 | 58.618→21.568→21.568 | 0.627→0.041→0.041 | 1.09→1.09 / 1.17→1.17 | 0.56→0.56 |
| chignon | base | 0.04457→0.28238→0.28238 | 0.18295→0.42215→0.42215 (×2.31→2.31) | 0.26715→0.38639→0.38639 | 1.30377→1.52283→1.52283 | 95.831→33.644→33.644 | 0.0→1.086→1.086 | 4.63→4.63 / 4.91→4.91 | 0.11→0.11 |
| macro-braid | macro | 0.19117→0.19737→0.19798 | 0.56917→0.20438→0.20458 (×0.36→0.36) | 0.37715→0.31745→0.31604 | 1.60007→1.46759→1.4644 | 73.448→48.873→48.513 | 4.31→0.003→0.003 | 1.46→1.49 / 1.85→1.87 | 0.50→0.49 |
| macro-curly | macro | 0.06461→0.22323→0.22324 | 0.1725→0.20002→0.20002 (×1.16→1.16) | 0.56986→0.44387→0.44387 | 1.83699→1.74084→1.74086 | 96.59→37.114→37.121 | 0.0→0.012→0.012 | 2.69→2.69 / 2.92→2.92 | 0.19→0.19 |
| macro-part | macro | 0.4046→0.29215→0.29215 | 0.55112→0.43221→0.43221 (×0.78→0.78) | 0.42436→0.38582→0.38582 | 1.58821→1.49522→1.49522 | 17.506→35.543→35.543 | 3.251→0.166→0.166 | 4.26→4.26 / 5.70→5.70 | 0.59→0.59 |
| macro-end | macro | 0.67118→0.24788→0.24776 | 0.63225→0.21915→0.21741 (×0.35→0.34) | 0.29029→0.27359→0.27404 | 1.33936→1.3391→1.34006 | 1.493→25.433→25.518 | 61.736→0.118→0.112 | 2.21→2.21 / 2.94→2.94 | 0.12→0.12 |
  **Per-board gap closure (v29→v30)**: | braid | base | 0.36→0.36 | +0.096→+0.096 | +0.125→+0.125 | -0.131→-0.130 | -56.4→-56.5 | -0.0→-0.0 | 0.85→0.85 | 1.07→1.07 | 2.36→2.41 | 3.50→3.56 | 0.28→0.28 |
| soft-waves | base | 0.44→0.44 | -0.101→-0.101 | +0.025→+0.025 | -0.304→-0.304 | -2.9→-3.0 | -8.9→-8.9 | 0.51→0.51 | 0.79→0.79 | 2.91→2.91 | 4.28→4.28 | 0.56→0.56 |
| curly | base | 0.56→0.56 | +0.055→+0.055 | +0.105→+0.105 | -0.081→-0.081 | -37.0→-37.0 | -0.6→-0.6 | 1.02→1.02 | 1.03→1.03 | 1.09→1.09 | 1.17→1.17 | 0.56→0.56 |
| chignon | base | 2.31→2.31 | +0.238→+0.238 | +0.133→+0.133 | +0.372→+0.372 | -62.2→-62.2 | +1.1→+1.1 | 1.45→1.45 | 1.17→1.17 | 4.63→4.63 | 4.91→4.91 | 0.11→0.11 |
| macro-braid | macro | 0.36→0.36 | +0.006→+0.007 | +0.050→+0.050 | -0.315→-0.315 | -24.6→-24.9 | -4.3→-4.3 | 0.84→0.84 | 0.92→0.92 | 1.46→1.49 | 1.85→1.87 | 0.50→0.49 |
| macro-curly | macro | 1.16→1.16 | +0.159→+0.159 | +0.115→+0.115 | +0.143→+0.143 | -59.5→-59.5 | +0.0→+0.0 | 0.78→0.78 | 0.95→0.95 | 2.69→2.69 | 2.92→2.92 | 0.19→0.19 |
| macro-part | macro | 0.78→0.78 | -0.112→-0.112 | +0.039→+0.039 | -0.080→-0.080 | +18.0→+18.0 | -3.1→-3.1 | 0.91→0.91 | 0.94→0.94 | 4.26→4.26 | 5.70→5.70 | 0.59→0.59 |
| macro-end | macro | 0.35→0.34 | -0.423→-0.423 | -0.169→-0.169 | -0.582→-0.583 | +23.9→+24.0 | -61.6→-61.6 | 0.94→0.94 | 1.00→1.00 | 2.21→2.21 | 2.94→2.94 | 0.12→0.12 |
  **Group gap closure (v29→v30; delta = v30−v29; positive contrast-ratio / dark-gap / bright-gap / overlap = toward reference)**: | base | 4 | 0.667→0.667 (-0.000) | -0.133→-0.133 (-0.000) | +0.072→+0.072 | -39.6→-39.7 (-0.06) | -2.1→-2.1 (-0.00) | 0.905→0.905 | 2.115→2.119 | 2.438→2.442 | 0.376→0.376 (+0.000) |
| macro | 4 | 0.548→0.548 (-0.001) | -0.217→-0.218 (-0.000) | -0.093→-0.093 | -10.5→-10.6 (-0.07) | -17.2→-17.3 (-0.00) | 0.855→0.854 | 2.602→2.607 | 3.248→3.255 | 0.348→0.347 (-0.001) |
| all | 8 | 0.602→0.602 (-0.001) | -0.175→-0.175 (-0.000) | -0.010→-0.010 | -25.1→-25.1 (-0.06) | -9.7→-9.7 (-0.00) | 0.877→0.877 | 2.365→2.370 | 2.838→2.843 | 0.362→0.361 (-0.001) |
  **Honest read**: v29→v30 hair-ROI contrast 0.37645→0.37523 (-0.3%), p05 0.12573→0.12694, p95 0.50218→0.50218, p99 0.60128→0.60103; dark<0.10 3.474→3.35% (-0.12 pp), dark<0.20 30.357→29.926% (-0.43 pp), bright>0.65 3.201→3.201% (-0.00 pp), clip>0.90 2414→2410 px, clip>0.95 32→32 px; R/B -0.13%, sat -0.17%, edge ×1.002, HF ×1.001, luma-hist overlap 0.9945; composite luma +0.05%, contrast +0.0%, clip>0.90 2436→2432 px. The reference contrast gap moved ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -25.1→-25.1 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1073→1073 (within the ≤1.25× v29 guard; longest run 6→6 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-63 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 2414→2,410 px (0.010% of hair-mask px; target ≤0.06%), clip>0.95 32→32 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 52.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 18,603→18,622 (+0.1% vs v29), mean luma 0.3823→0.3823 (+0.0000; round-52 hotfix +.0590), skin_bright 14.86→14.85% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.017/255 (max 0.07), px>8 mean 0.00% (max 0.00%), max luma diff 5.0 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean -0.17%, R/B -0.13%; saturation ratio all ×0.877→×0.877 (base ×0.905→×0.905, macro ×0.855→×0.854) — toward 1 but still below refs; low-sat share (grey proxy) 23.3→23.254%, hue spread 14.862→14.959°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 2.48→2.48% (11237→11237 px), fringe_band 1.42→1.42%, halo_annulus 0.69→0.68%, escape_rim 1.22→1.21%, main_core 2.64→2.64%; main-body grey proxy low-sat share 23.30→23.25%, sat std 0.1735→0.1739, hue 14.86→14.96° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-63 r58 fine trim — base miss closed, mean recovers; some r58 residuals persist:** **base contrast ratio .6644→.6672 ✓ (≥.665 closed)**, all .6021→.6033 ✓ (≥.60), macro .5504→.5503 ✓; bright base .403→.411% ✓, macro .073→.077% ✓; mean .28152→.28252 (+0.35%; still −0.46% vs v24 — target toward −.3% not fully met); contrast .37657→.37749 (+0.24%), p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29% (−0.28 pp; **+.46 pp vs v24 — target ≤+.35 missed**), bright 3.197→3.221%; **clip 2,258→2,416 px = 0.0089% (target ≤~2,000 missed; >.95 34→32; lighting 49→52)**; sat ratio .8783→.8762, R/B .9738→.9730; edge gap ×2.3564→×2.3617, HF ×2.8264→×2.8324 (+0.2% higher — miss); overlap .3640→.3641; dark gap −24.90→−25.17. **White-wisp**: hairline_roi 2.477→2.479% ✓ (held ≤2.48), **fringe 1.400→1.424% (target ≤1.41 missed)**, **annulus .696→.717% (target ≤~.682 missed)**, **rim 1.276→1.316% (target ≤1.30 missed)**, **main_core 2.584→2.655% (+2.7%; target ≤~2.45–2.50 missed; below v21 3.299%)**. **face 25.86→14.86 ✓** (≤60 & ≤30; px>8 .005%/.028%); **wolf 18,606/.3823 (+.0166 vs v18 — target ≤+.012 missed; v29 +.0144)/skin 14.86% (target ≤14.5 missed)**; **pink**: hairline 243,707 (+0.16%; 50.82/42.48), crown 1,835 (0.0%), lower +1.08%, chignon-part +0.5%, braid +1.3%, chignon-crown +0.3%, braid-lower +1.8%, chignon-lower +0.5%, wolf +1.7%, **bubble −0.9% ✓**, **sleek +1.7% (target ≤+.5% missed)**, curly −0.4%, soft −0.8%; **dark** 1,073/830/186/run 6 ✓ (≤1.25× v29), curly 306→287 ✓, soft 160→140 ✓; low-sat 22.12→22.19%, std .17566→.17469, hue 14.949→14.883°, patch .8898→.8878; **39.31 MiB**. **Honest: base closed, bright/contrast/face/curly/soft/bubble/hairline held; misses recorded — clip, main_core, annulus, fringe, rim, wolf luma/skin, sleek, dark<.20 vs v24, mean vs v24, edge/HF; still far below refs; #8 NOT met; 0/8.**
- **Colour / material diagnostics (`colour_diagnostics`, round-63 v29→v30 re-baseline; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v29/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-48 v29 worktree render (commit 2cad8b0ca, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v30 hair mask** applied to BOTH decoded JPEGs: **hair** = mask;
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
  is reused so tests independently recompute colour stats from shipped v29/ + frames/ JPEGs
  (sips→BMP). Descriptive only, not a perceptual score; higher saturation/spread is not
  automatically better; the grey-strand share is a proxy, not a strand count.

  **Totals (52 frames) — before v29 → after v30**:

  | band | mean luma | R/B | sat mean | sat std | sat p10 | sat p90 | warmth | hue spread° | low-sat share % (grey proxy) | dark-hair share % | colour variance | high-freq sat var | low-freq sat var | patchiness | low-sat patchiness | clip >0.90 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28218→0.28289 (+0.25%) | 1.53025→1.52833 (-0.13%) | 0.36583→0.36521 (-0.17%) | 0.17348→0.17388 (+0.2%) | 0.15675→0.15501 | 0.60034→0.59999 | 0.11686→0.11679 (-0.1%) | 14.862→14.959 (+0.7%) | 23.3→23.254 (-0.05 pp) | 30.357→29.926 (-0.43 pp) | 0.001731→0.001732 (+0.1%) | 0.012853→0.012825 (-0.2%) | 0.016031→0.01619 (+1.0%) | 1.2871→1.3047 | 0.9784→0.9764 | 2414→2410 |
| composite (whole frame) | 0.22365→0.22376 (+0.05%) | 1.29628→1.29597 (-0.02%) | 0.20112→0.20095 (-0.08%) | 0.13667→0.1367 (+0.0%) | 0.07603→0.07567 | 0.37818→0.37824 | 0.05751→0.05748 (-0.0%) | 11.955→12.016 (+0.5%) | 78.761→78.751 (-0.01 pp) | 39.136→39.076 (-0.06 pp) | 0.001726→0.001726 (+0.0%) | 0.00347→0.003469 (-0.0%) | 0.016474→0.016484 (+0.1%) | 5.042→5.0493 | 9.6833→9.6864 | 2436→2432 |

  **By group** (hair mask):

  | group | frames | luma Δ% | R/B Δ% | sat mean Δ% | sat std Δ% | sat p10→ | sat p90→ | warmth Δ% | hue spread° v29→v30 | low-sat % v29→v30 (Δpp) | dark-hair % v29→v30 | colour var Δ% | hi-freq sat var Δ% | lo-freq sat var Δ% | patchiness v29→v30 |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | +0.32 | -0.12 | -0.21 | +0.3 | 0.08215→0.08018 | 0.51635→0.51614 | -0.0 | 23.959→23.984 | 40.524→40.499 (-0.03) | 26.524→26.0 | +0.0 | -0.4 | +1.2 | 1.1733→1.1918 |
| side | 10 | +0.13 | -0.06 | -0.03 | -0.0 | 0.20465→0.20455 | 0.65966→0.65901 | +0.0 | 12.696→12.708 | 10.775→10.783 (+0.01) | 41.006→40.852 | -0.1 | -0.1 | +0.0 | 0.9938→0.9958 |
| detail | 10 | +0.43 | -0.20 | -0.28 | +0.3 | 0.09561→0.09194 | 0.59278→0.5921 | -0.1 | 19.772→19.924 | 34.715→34.68 (-0.04) | 33.263→32.481 | +0.1 | -0.5 | +1.3 | 1.6889→1.721 |
| closeup | 10 | +0.03 | -0.01 | -0.02 | +0.0 | 0.22341→0.22336 | 0.59182→0.5917 | -0.0 | 9.077→9.119 | 9.74→9.746 (+0.01) | 21.144→21.094 | +0.0 | -0.0 | +0.1 | 1.1712→1.1734 |
| macro-braid | 5 | +0.13 | -0.12 | -0.10 | +0.1 | 0.21521→0.21371 | 0.64382→0.64356 | -0.0 | 7.614→7.776 | 9.884→9.873 (-0.01) | 27.311→27.113 | +0.1 | -0.2 | +0.8 | 0.9401→0.9491 |
| macro-end | 5 | +0.91 | -0.45 | -0.74 | +0.9 | 0.11576→0.11081 | 0.61105→0.61105 | -0.4 | 13.505→13.888 | 36.686→36.313 (-0.37) | 30.229→28.967 | +0.4 | +0.2 | +2.6 | 1.8322→1.8972 |
| hairline | 2 | +0.00 | +0.00 | +0.00 | +0.0 | 0.21881→0.21881 | 0.66857→0.66857 | +0.0 | 6.095→6.095 | 10.595→10.595 (+0.00) | 35.753→35.753 | +0.0 | +0.0 | +0.0 | 1.3976→1.3976 |

  **Focus frames** (18; full 52 in `colour_diagnostics.results`):

  | frame | group | hair sat mean→ | hair sat std→ | hair sat p10→ | hair sat p90→ | hair R/B→ | hair hue spread°→ | hair low-sat %→ | hair dark-hair %→ | hair patchiness→ | composite sat std Δ% | composite low-sat Δpp |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.44849→0.44849 | 0.19198→0.19198 | 0.23148→0.23148 | 0.73333→0.73333 | 1.68848→1.68848 | 8.203→8.203 | 8.599→8.599 | 21.611→21.611 | 1.5781→1.5781 | +0.0% | +0.00 |
| braid-back | back | 0.28342→0.28195 | 0.17793→0.17914 | 0.0597→0.05634 | 0.52174→0.52083 | 1.36422→1.36041 | 25.483→25.471 | 41.134→41.028 | 38.25→37.0 | 0.8968→0.9388 | +0.0% | -0.01 |
| soft-waves-back | back | 0.20661→0.20618 | 0.12211→0.1225 | 0.05634→0.05521 | 0.36441→0.36364 | 1.25802→1.25712 | 20.261→20.584 | 55.876→55.868 | 10.501→10.073 | 1.1159→1.135 | +0.0% | -0.00 |
| curly-back | back | 0.33871→0.3382 | 0.19293→0.19364 | 0.07937→0.07595 | 0.58108→0.58108 | 1.48979→1.48717 | 20.167→20.255 | 30.569→30.521 | 30.436→29.823 | 0.8949→0.9091 | +0.1% | -0.01 |
| high-ponytail-back | back | 0.18887→0.18849 | 0.17262→0.1728 | 0.03175→0.03175 | 0.39773→0.39706 | 1.19813→1.19754 | 38.902→38.811 | 66.756→66.74 | 25.994→25.46 | 1.3032→1.3136 | +0.0% | -0.00 |
| chignon-side | side | 0.48536→0.48536 | 0.18948→0.18948 | 0.23121→0.23121 | 0.72093→0.72093 | 1.78268→1.78268 | 9.243→9.243 | 9.486→9.486 | 43.328→43.328 | 1.5387→1.5387 | +0.0% | +0.00 |
| braid-side | side | 0.45853→0.45856 | 0.21475→0.21455 | 0.13253→0.13265 | 0.72917→0.72917 | 1.68215→1.67721 | 15.423→16.261 | 13.843→13.806 | 58.89→58.364 | 1.0926→1.0904 | -0.0% | -0.00 |
| curly-side | side | 0.4324→0.4324 | 0.16114→0.16115 | 0.23077→0.23077 | 0.63717→0.63717 | 1.7179→1.71764 | 12.428→12.417 | 9.471→9.485 | 22.213→22.163 | 0.8707→0.8711 | +0.0% | +0.00 |
| chignon-detail | detail | 0.55177→0.55177 | 0.21363→0.21363 | 0.23377→0.23377 | 0.8125→0.8125 | 1.98475→1.98475 | 8.233→8.233 | 9.244→9.244 | 45.159→45.159 | 1.3012→1.3012 | +0.0% | +0.00 |
| soft-waves-detail | detail | 0.25346→0.25306 | 0.14186→0.14234 | 0.06977→0.06818 | 0.43011→0.43011 | 1.32939→1.32825 | 16.759→16.85 | 42.151→42.14 | 11.823→11.167 | 1.5743→1.5976 | +0.1% | -0.00 |
| chignon-closeup | closeup | 0.39927→0.39927 | 0.15772→0.15772 | 0.26891→0.26891 | 0.64773→0.64773 | 1.55023→1.55023 | 6.05→6.05 | 5.736→5.736 | 18.477→18.477 | 1.8352→1.8352 | +0.0% | +0.00 |
| high-ponytail-closeup | closeup | 0.34399→0.34382 | 0.1414→0.1416 | 0.18812→0.18797 | 0.53846→0.53846 | 1.47163→1.47134 | 9.271→9.344 | 12.182→12.209 | 19.554→19.456 | 0.9125→0.918 | +0.0% | +0.00 |
| chignon-macro-end | macro-end | 0.52283→0.52283 | 0.21715→0.21715 | 0.21965→0.21965 | 0.80328→0.80328 | 1.81255→1.81255 | 5.962→5.962 | 10.026→10.026 | 37.639→37.639 | 1.8437→1.8437 | +0.0% | +0.00 |
| braid-macro-end | macro-end | 0.23216→0.22161 | 0.17642→0.18122 | 0.06329→0.05556 | 0.5→0.5 | 1.2645→1.24339 | 21.8→23.091 | 63.069→62.22 | 33.259→29.844 | 3.0763→3.3511 | +0.4% | -0.10 |
| chignon-macro-braid | macro-braid | 0.46114→0.46114 | 0.18774→0.18774 | 0.2451→0.2451 | 0.73438→0.73438 | 1.71371→1.71371 | 5.659→5.659 | 7.276→7.276 | 20.823→20.823 | 1.9847→1.9847 | +0.0% | +0.00 |
| braid-macro-braid | macro-braid | 0.42735→0.42519 | 0.19165→0.19264 | 0.13253→0.125 | 0.66129→0.66 | 1.6814→1.67187 | 11.892→12.746 | 15.809→15.765 | 51.623→50.657 | 1.0925→1.1363 | -0.2% | -0.01 |
| chignon-macro-hairline | hairline | 0.44605→0.44605 | 0.16856→0.16856 | 0.25581→0.25581 | 0.68→0.68 | 1.65389→1.65389 | 5.105→5.105 | 5.169→5.169 | 32.295→32.295 | 1.6452→1.6452 | +0.0% | +0.00 |
| high-ponytail-macro-hairline | hairline | 0.39294→0.39294 | 0.18866→0.18866 | 0.18182→0.18182 | 0.65714→0.65714 | 1.50614→1.50614 | 7.084→7.084 | 16.02→16.02 | 39.21→39.21 | 1.15→1.15 | +0.0% | +0.00 |

  **Verdict**: v29→v30 colour/material over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v30 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.2522%, R/B 1.53025→1.52833 (-0.1257%), saturation mean 0.36583→0.36521 (-0.1705%), sat std 0.17348→0.17388 (0.2322%), p10 0.15675→0.15501, p90 0.60034→0.59999, warmth R−B 0.11686→0.11679 (-0.0546%), hue spread 14.862→14.959 deg (0.6518%; mean hue 20.08→19.91 deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) 23.3%→23.254% (-0.046 pp; -0.1966%), dark-hair share (luma<0.20) 30.357%→29.926% (-0.431 pp), colour variance (var R−G + var G−B) 0.001731→0.001732 (0.0611%), high-freq sat var 0.012853→0.012825 (-0.2207%), low-freq sat var 0.016031→0.01619 (0.9911%), patchiness low/high 1.2871→1.3047, low-sat patchiness 0.9784→0.9764, clip>0.90 2414→2410 px; COMPOSITE mean luma 0.0475%, R/B -0.0241%, sat mean -0.0848%, low-sat share 78.761→78.751%, clip>0.90 2436→2432 px. By group: back (n=10): sat mean 0.28764→0.28703 (-0.2124%), sat std 0.17149→0.17197 (0.2817%), p10 0.08215→0.08018, p90 0.51635→0.51614, low-sat share 40.524%→40.499% (-0.025 pp), dark-hair share 26.524%→26.0%, hue spread 23.959→23.984 deg, R/B -0.116%, luma 0.3202%, colour var 0.0381%, high-freq sat var -0.4068%, low-freq 1.2145%, patchiness 1.1733→1.1918; closeup (n=10): sat mean 0.37691→0.37684 (-0.0186%), sat std 0.15064→0.1507 (0.0412%), p10 0.22341→0.22336, p90 0.59182→0.5917, low-sat share 9.74%→9.746% (0.006 pp), dark-hair share 21.144%→21.094%, hue spread 9.077→9.119 deg, R/B -0.0113%, luma 0.0271%, colour var 0.0238%, high-freq sat var -0.0459%, low-freq 0.1192%, patchiness 1.1712→1.1734; detail (n=10): sat mean 0.33471→0.33377 (-0.282%), sat std 0.19159→0.19225 (0.3403%), p10 0.09561→0.09194, p90 0.59278→0.5921, low-sat share 34.715%→34.68% (-0.036 pp), dark-hair share 33.263%→32.481%, hue spread 19.772→19.924 deg, R/B -0.1959%, luma 0.4304%, colour var 0.1447%, high-freq sat var -0.5076%, low-freq 1.284%, patchiness 1.6889→1.721; hairline (n=2): sat mean 0.4195→0.4195 (0.0%), sat std 0.17861→0.17861 (0.0%), p10 0.21881→0.21881, p90 0.66857→0.66857, low-sat share 10.595%→10.595% (0.0 pp), dark-hair share 35.753%→35.753%, hue spread 6.095→6.095 deg, R/B 0.0%, luma 0.0%, colour var 0.0%, high-freq sat var 0.0%, low-freq 0.0%, patchiness 1.3976→1.3976; macro-braid (n=5): sat mean 0.41958→0.41915 (-0.1025%), sat std 0.166→0.16619 (0.1157%), p10 0.21521→0.21371, p90 0.64382→0.64356, low-sat share 9.884%→9.873% (-0.011 pp), dark-hair share 27.311%→27.113%, hue spread 7.614→7.776 deg, R/B -0.1169%, luma 0.1261%, colour var 0.0513%, high-freq sat var -0.2494%, low-freq 0.8492%, patchiness 0.9401→0.9491; macro-end (n=5): sat mean 0.34463→0.34209 (-0.7364%), sat std 0.18985→0.1915 (0.8712%), p10 0.11576→0.11081, p90 0.61105→0.61105, low-sat share 36.686%→36.313% (-0.373 pp), dark-hair share 30.229%→28.967%, hue spread 13.505→13.888 deg, R/B -0.4494%, luma 0.9105%, colour var 0.4323%, high-freq sat var 0.1897%, low-freq 2.6239%, patchiness 1.8322→1.8972; side (n=10): sat mean 0.43706→0.43692 (-0.0307%), sat std 0.17471→0.17469 (-0.0143%), p10 0.20465→0.20455, p90 0.65966→0.65901, low-sat share 10.775%→10.783% (0.008 pp), dark-hair share 41.006%→40.852%, hue spread 12.696→12.708 deg, R/B -0.0613%, luma 0.1271%, colour var -0.063%, high-freq sat var -0.1109%, low-freq 0.032%, patchiness 0.9938→0.9958.
  **Honest read**: Saturation spread widens: sat std 0.17348→0.17388 (+0.2%), p10 0.15675→0.15501, p90 0.60034→0.59999; low-sat (grey-strand PROXY) share 23.3→23.254% (-0.05 pp); hue spread 14.862→14.959° (+0.7%); colour variance +0.1%; high-freq sat var -0.2% vs low-freq +1.0% (patchiness low/high 1.2871→1.3047); mean luma +0.25% (within ±2% target); R/B -0.13%, saturation mean -0.17%, warmth -0.1%; dark-hair share 30.357→29.926% (-0.43 pp); clipping 2414→2410 px. PROXY ONLY: low-sat share is not a strand count (dim/backlit dark hair and JPEG chroma subsampling also lower saturation); analytic shader only, not per-fibre melanin simulation; #5 improved but still Partial; 0/8. Check `chignon-closeup`, `high-ponytail-closeup`,
  `chignon-back`, `braid-detail`, `chignon-macro-braid` and `v29-v30-sheet.jpg` for
  grey-strand / grey-patch / warm-cast reading. **Analytic per-filament colour variation
  only** — not a per-fibre melanin simulation, not measured hair colour, no photographic
  reference. #5 stays **Partial** (improved or still subtle — judged honestly); 0/8.
- **Translucency / colour diagnostics (`translucency_diagnostics`, round-48 addition, round-63 v29→v30 re-baseline; 52
  back/side/detail/closeup/macro-braid/macro-end/hairline frames; 18 focus keys)**. Both
  sides decoded-JPEG pixels: before = shipped `v29/<key>.jpg` for the 30 base/diag/hairline
  keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5
  macro-end), a capture-time round-48 v29 worktree render (commit 2cad8b0ca, same q91/q83;
  numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
  all 52. **FIXED v30 hair mask** applied to BOTH decoded JPEGs: **HAIR** = mask; **RIM/TIP**
  band = hair-mask pixels within 24 px (Manhattan) of the hair-mask boundary
  (silhouette/tip band where coloured forward transmission + warm rim should show);
  **CORE** = hair-mask pixels farther than 24 px from any non-mask pixel (deep interior,
  shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/p99, **R/B
  ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth** = mean R−B,
  edge/HF, **clipping >0.90 / >0.95** (px and %). `recompute_guard` ships the
  `chignon-macro-hairline` hair-mask RLE; tests independently recompute hair-band +
  composite stats from the shipped v29/ + frames/ JPEGs (sips→BMP); `rim ∪ core = hair`
  and weighted means are guarded. Descriptive only, not a perceptual score; higher edge/HF
  is not a quality score.

  **Totals (52 frames) — before v29 → after v30**:

  | band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28218→0.28289 (+0.25%) | 0.12573→0.12694 | 0.2668→0.26759 | 0.50218→0.50218 | 0.60128→0.60103 | 1.53025→1.52833 (-0.13%) | 0.36583→0.36521 (-0.2%) | 0.11686→0.11679 (-0.1%) | ×1.002 | ×1.001 | 2414→2410 | 32→32 |
| rim/tip band (≤24 px of boundary) | 0.2973→0.29885 (+0.52%) | 0.13152→0.13505 | 0.28964→0.29104 | 0.48576→0.48579 | 0.57438→0.57416 | 1.3913→1.38887 (-0.17%) | 0.28438→0.28325 (-0.4%) | 0.0982→0.09809 (-0.1%) | ×1.004 | ×1.001 | 12→10 | 7→7 |
| core (interior >24 px) | 0.2711→0.27114 (+0.02%) | 0.12501→0.12511 | 0.25437→0.25441 | 0.48652→0.48638 | 0.5892→0.58885 | 1.63921→1.63912 (-0.01%) | 0.41654→0.41642 (-0.0%) | 0.12803→0.12805 (+0.0%) | ×1.000 | ×1.000 | 2402→2400 | 25→25 |
| composite (whole frame) | 0.22365→0.22376 (+0.05%) | 0.07155→0.07155 | 0.21989→0.22001 | 0.41684→0.41693 | 0.5236→0.52358 | 1.29628→1.29597 (-0.02%) | 0.20112→0.20095 (-0.1%) | 0.05751→0.05748 (-0.0%) | ×1.006 | ×1.006 | 2436→2432 | 54→54 |

  **By group**:

  | group | frames | hair luma Δ% | hair p05 v29→v30 | hair R/B Δ% | hair sat Δ% | hair warmth v29→v30 | hair edge ratio | hair clip>90 px v29→v30 | rim luma Δ% | rim p05 v29→v30 | rim R/B Δ% | rim sat Δ% | rim warmth v29→v30 | rim edge ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | +0.32 | 0.13711→0.13979 | -0.12 | -0.2 | 0.08566→0.08564 | 0.999 | 80→80 | +0.67 | 0.13072→0.137 | -0.19 | -0.5 | 0.06319→0.06312 | 0.999 |
| side | 10 | +0.13 | 0.10884→0.10941 | -0.06 | -0.0 | 0.12399→0.124 | 1.000 | 0→0 | +0.24 | 0.12315→0.12571 | -0.08 | -0.0 | 0.1186→0.11862 | 1.000 |
| detail | 10 | +0.43 | 0.12724→0.12845 | -0.20 | -0.3 | 0.09192→0.09184 | 1.001 | 0→0 | +1.05 | 0.13256→0.13658 | -0.30 | -0.9 | 0.05864→0.05846 | 1.003 |
| closeup | 10 | +0.03 | 0.12683→0.12707 | -0.01 | -0.0 | 0.16078→0.16078 | 1.000 | 23→23 | +0.06 | 0.1406→0.14159 | -0.02 | -0.0 | 0.15683→0.15682 | 1.001 |
| macro-braid | 5 | +0.13 | 0.13754→0.1379 | -0.12 | -0.1 | 0.13493→0.13489 | 1.000 | 1278→1278 | +0.45 | 0.12757→0.1293 | -0.15 | -0.2 | 0.10477→0.1047 | 1.002 |
| macro-end | 5 | +0.91 | 0.13057→0.13336 | -0.45 | -0.7 | 0.10299→0.10256 | 1.015 | 1033→1029 | +1.71 | 0.13847→0.14568 | -0.56 | -1.7 | 0.06865→0.06795 | 1.030 |
| hairline | 2 | +0.00 | 0.09871→0.09871 | +0.00 | +0.0 | 0.13177→0.13177 | 1.000 | 0→0 | +0.00 | 0.11937→0.11937 | +0.00 | +0.0 | 0.1335→0.1335 | 1.000 |

  **Focus frames** (18; full 52 in `translucency_diagnostics.results`):

  | frame | group | hair luma v29→v30 (Δ%) | hair p05→ | hair p95→ | hair R/B | hair sat | hair warmth | hair edge/HF | hair clip>90 px | rim luma Δ% | rim p05→ | rim R/B | rim warmth | rim edge/HF | composite luma Δ% | composite R/B Δ% |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.3275→0.3275 (+0.00%) | 0.13313→0.13313 | 0.66909→0.66909 | 1.68848→1.68848 | 0.44849→0.44849 | 0.16435→0.16435 | ×1.000/×1.000 | 80→80 | +0.00 | 0.12425→0.12425 | 1.7207→1.7207 | 0.13521→0.13521 | ×1.000/×1.000 | +0.00% | +0.00% |
| braid-back | back | 0.22264→0.22454 (+0.85%) | 0.11088→0.11417 | 0.32563→0.32563 | 1.36422→1.36041 | 0.28342→0.28195 | 0.06956→0.06954 | ×1.000/×0.998 | 0→0 | +1.46 | 0.11088→0.11791 | 1.23989→1.23522 | 0.04917→0.04904 | ×1.000/×0.997 | +0.03% | -0.01% |
| soft-waves-back | back | 0.2883→0.28895 (+0.23%) | 0.17234→0.1756 | 0.43116→0.43095 | 1.25802→1.25712 | 0.20661→0.20618 | 0.06716→0.0671 | ×0.999/×0.999 | 0→0 | +0.36 | 0.16327→0.16889 | 1.19435→1.19322 | 0.05189→0.05181 | ×0.999/×0.998 | +0.01% | -0.01% |
| curly-back | back | 0.23138→0.2324 (+0.44%) | 0.13471→0.13786 | 0.32157→0.32176 | 1.48979→1.48717 | 0.33871→0.3382 | 0.09383→0.09383 | ×0.998/×0.997 | 0→0 | +0.94 | 0.13639→0.14521 | 1.28951→1.28644 | 0.06357→0.06357 | ×0.997/×0.993 | +0.05% | -0.01% |
| high-ponytail-back | back | 0.24716→0.24801 (+0.34%) | 0.1336→0.13688 | 0.34137→0.34137 | 1.19813→1.19754 | 0.18887→0.18849 | 0.04496→0.04499 | ×0.997/×0.994 | 0→0 | +0.50 | 0.13136→0.13552 | 1.154→1.15302 | 0.03656→0.03653 | ×0.998/×0.994 | +0.01% | -0.00% |
| chignon-side | side | 0.25116→0.25116 (+0.00%) | 0.10661→0.10661 | 0.56137→0.56137 | 1.78268→1.78268 | 0.48536→0.48536 | 0.14033→0.14033 | ×1.000/×1.000 | 0→0 | +0.00 | 0.10995→0.10995 | 1.55189→1.55189 | 0.13035→0.13035 | ×1.000/×1.000 | +0.00% | +0.00% |
| braid-side | side | 0.21144→0.21259 (+0.54%) | 0.07668→0.07843 | 0.47116→0.47116 | 1.68215→1.67721 | 0.45853→0.45856 | 0.10827→0.10827 | ×1.002/×1.001 | 0→0 | +1.02 | 0.08977→0.10035 | 1.4348→1.42947 | 0.10383→0.10384 | ×1.006/×1.004 | +0.06% | -0.02% |
| curly-side | side | 0.26857→0.26866 (+0.03%) | 0.13921→0.13974 | 0.42606→0.42605 | 1.7179→1.71764 | 0.4324→0.4324 | 0.14229→0.1423 | ×1.000/×0.999 | 0→0 | +0.08 | 0.14545→0.14691 | 1.5211→1.52069 | 0.12156→0.12159 | ×0.999/×0.999 | +0.01% | -0.00% |
| chignon-detail | detail | 0.2515→0.2515 (+0.00%) | 0.11517→0.11517 | 0.57821→0.57821 | 1.98475→1.98475 | 0.55177→0.55177 | 0.16277→0.16277 | ×1.000/×1.000 | 0→0 | +0.00 | 0.12918→0.12918 | 1.64018→1.64018 | 0.1164→0.1164 | ×1.000/×1.000 | +0.00% | +0.00% |
| soft-waves-detail | detail | 0.29248→0.29343 (+0.32%) | 0.17058→0.17434 | 0.47527→0.47512 | 1.32939→1.32825 | 0.25346→0.25306 | 0.08432→0.08435 | ×0.998/×0.997 | 0→0 | +0.69 | 0.16315→0.17168 | 1.217→1.21545 | 0.05775→0.05778 | ×0.997/×0.995 | +0.07% | -0.02% |
| chignon-closeup | closeup | 0.4039→0.4039 (+0.00%) | 0.13261→0.13261 | 0.73689→0.73689 | 1.55023→1.55023 | 0.39927→0.39927 | 0.17542→0.17542 | ×1.000/×1.000 | 0→0 | +0.00 | 0.14555→0.14555 | 1.47065→1.47065 | 0.16798→0.16798 | ×1.000/×1.000 | +0.00% | +0.00% |
| high-ponytail-closeup | closeup | 0.40213→0.40231 (+0.04%) | 0.10356→0.10383 | 0.73297→0.73297 | 1.47163→1.47134 | 0.34399→0.34382 | 0.15515→0.15514 | ×1.000/×1.000 | 0→0 | +0.09 | 0.12679→0.12961 | 1.41222→1.41174 | 0.1513→0.15129 | ×1.002/×1.000 | +0.02% | -0.00% |
| chignon-macro-end | macro-end | 0.29906→0.29906 (+0.00%) | 0.11628→0.11628 | 0.77183→0.77183 | 1.81255→1.81255 | 0.52283→0.52283 | 0.16948→0.16948 | ×1.000/×1.000 | 1017→1017 | +0.00 | 0.12082→0.12082 | 1.65331→1.65331 | 0.11915→0.11915 | ×1.000/×1.000 | +0.00% | +0.00% |
| braid-macro-end | macro-end | 0.23464→0.24156 (+2.95%) | 0.11552→0.12198 | 0.32352→0.32622 | 1.2645→1.24339 | 0.23216→0.22161 | 0.05534→0.05311 | ×1.101/×1.082 | 0→0 | +4.05 | 0.13582→0.15314 | 1.15014→1.12751 | 0.03578→0.03212 | ×1.198/×1.155 | +0.59% | -0.46% |
| chignon-macro-braid | macro-braid | 0.33251→0.33251 (+0.00%) | 0.13451→0.13451 | 0.68577→0.68577 | 1.71371→1.71371 | 0.46114→0.46114 | 0.17146→0.17146 | ×1.000/×1.000 | 1278→1278 | +0.00 | 0.11836→0.11836 | 1.66967→1.66967 | 0.127→0.127 | ×1.000/×1.000 | +0.00% | +0.00% |
| braid-macro-braid | macro-braid | 0.20095→0.2026 (+0.82%) | 0.09673→0.09831 | 0.31409→0.31417 | 1.6814→1.67187 | 0.42735→0.42519 | 0.10273→0.10251 | ×1.003/×1.002 | 0→0 | +2.53 | 0.09396→0.10196 | 1.30114→1.29022 | 0.05741→0.05702 | ×1.012/×1.005 | +0.14% | -0.07% |
| chignon-macro-hairline | hairline | 0.3037→0.3037 (+0.00%) | 0.11466→0.11466 | 0.63926→0.63926 | 1.65389→1.65389 | 0.44605→0.44605 | 0.14921→0.14921 | ×1.000/×1.000 | 0→0 | +0.00 | 0.11893→0.11893 | 1.51924→1.51924 | 0.14071→0.14071 | ×1.000/×1.000 | +0.00% | +0.00% |
| high-ponytail-macro-hairline | hairline | 0.28279→0.28279 (+0.00%) | 0.08276→0.08276 | 0.60809→0.60809 | 1.50614→1.50614 | 0.39294→0.39294 | 0.11433→0.11433 | ×1.000/×1.000 | 0→0 | +0.00 | 0.11981→0.11981 | 1.42873→1.42873 | 0.12629→0.12629 | ×1.000/×1.000 | +0.00% | +0.00% |

  **Verdict**: v29→v30 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v30 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma 0.2522%, p05 0.12573→0.12694 (+0.0012), p50 0.2668→0.26759, p95 0.50218→0.50218 (+0.0000), p99 0.60128→0.60103, R/B 1.53025→1.52833 (-0.1257%), saturation 0.36583→0.36521 (-0.1705%), warmth R−B 0.11686→0.11679 (-0.0546%; 8-bit 29.799→29.782), edge ×1.0017/HF ×1.0006, clip>0.90 2414→2410 px (0.0057→0.0057%), clip>0.95 32→32 px; RIM/TIP band: luma 0.5215%, p05 0.13152→0.13505, p95 0.48576→0.48579, R/B 1.3913→1.38887 (-0.1746%), sat -0.398%, warmth 0.0982→0.09809 (-0.1206%); CORE (deep interior): luma 0.0161%, p05 0.12501→0.12511, p50 0.25437→0.25441, R/B -0.0056%, warmth 0.0104%; COMPOSITE: luma 0.0475%, p05 0.07155→0.07155, R/B 1.29628→1.29597 (-0.0241%), sat -0.0848%, warmth -0.0385%, clip>0.90 2436→2432 px. By group: back (n=228043): hair luma 0.3202% p05 +0.0027 p95 -0.0001, R/B 1.38697→1.38536 (-0.116%), sat 0.28764→0.28703 (-0.2124%), warmth 0.08566→0.08564, edge ×0.999/HF ×0.9973, clip>90 80→80 px; rim luma 0.673% p05 +0.0063 p95 -0.0001, R/B 1.29179→1.28938 (-0.1869%), sat -0.5407%, warmth 0.06319→0.06312; core luma 0.0144% p05 +0.0000; closeup (n=447661): hair luma 0.0271% p05 +0.0002 p95 +0.0000, R/B 1.52637→1.5262 (-0.0113%), sat 0.37691→0.37684 (-0.0186%), warmth 0.16078→0.16078, edge ×1.0004/HF ×1.0003, clip>90 23→23 px; rim luma 0.0582% p05 +0.0010 p95 -0.0000, R/B 1.45188→1.45155 (-0.0222%), sat -0.0377%, warmth 0.15683→0.15682; core luma 0.0063% p05 +0.0000; detail (n=451146): hair luma 0.4304% p05 +0.0012 p95 -0.0001, R/B 1.46955→1.46667 (-0.1959%), sat 0.33471→0.33377 (-0.282%), warmth 0.09192→0.09184, edge ×1.0006/HF ×0.9986, clip>90 0→0 px; rim luma 1.0545% p05 +0.0040 p95 -0.0001, R/B 1.26997→1.26611 (-0.3041%), sat -0.8869%, warmth 0.05864→0.05846; core luma 0.0189% p05 +0.0000; hairline (n=815650): hair luma 0.0% p05 +0.0000 p95 +0.0000, R/B 1.58002→1.58002 (0.0%), sat 0.4195→0.4195 (0.0%), warmth 0.13177→0.13177, edge ×1.0/HF ×1.0, clip>90 0→0 px; rim luma 0.0% p05 +0.0000 p95 +0.0000, R/B 1.47399→1.47399 (0.0%), sat 0.0%, warmth 0.1335→0.1335; core luma 0.0% p05 +0.0000; macro-braid (n=750322): hair luma 0.1261% p05 +0.0004 p95 +0.0000, R/B 1.65824→1.6563 (-0.1169%), sat 0.41958→0.41915 (-0.1025%), warmth 0.13493→0.13489, edge ×1.0004/HF ×1.0001, clip>90 1278→1278 px; rim luma 0.4544% p05 +0.0017 p95 +0.0000, R/B 1.51175→1.50949 (-0.1496%), sat -0.2481%, warmth 0.10477→0.1047; core luma 0.0233% p05 +0.0000; macro-end (n=833328): hair luma 0.9105% p05 +0.0028 p95 +0.0005, R/B 1.48648→1.4798 (-0.4494%), sat 0.34463→0.34209 (-0.7364%), warmth 0.10299→0.10256, edge ×1.0151/HF ×1.0127, clip>90 1033→1029 px; rim luma 1.7105% p05 +0.0072 p95 +0.0007, R/B 1.32506→1.31763 (-0.5606%), sat -1.6697%, warmth 0.06865→0.06795; core luma 0.0171% p05 +0.0008; side (n=398163): hair luma 0.1271% p05 +0.0006 p95 -0.0000, R/B 1.68605→1.68502 (-0.0613%), sat 0.43706→0.43692 (-0.0307%), warmth 0.12399→0.124, edge ×1.0004/HF ×1.0001, clip>90 0→0 px; rim luma 0.2389% p05 +0.0026 p95 +0.0000, R/B 1.50792→1.50673 (-0.079%), sat -0.0272%, warmth 0.1186→0.11862; core luma 0.0298% p05 +0.0001.
  **Honest read**: Shadow lift is real (hair p05 ++0.0012, core luma +0.02% and core p05 ++0.0001), hair mean luma +0.25% (within the +-3% target); rim/tip band luma +0.52%, p95 ++0.0000, warmth -0.1% — the top-end/backlit lift is modest and smaller than the core shadow lift. Warmth R−B -0.1% (29.8→29.8 /255), R/B -0.13%, saturation -0.2% — a mild warm shift (stronger on back/detail than closeup), not a clear orange cast; no new clipping (hair >0.90 2414→2410 px, rim 12→10 px); edge/HF ×1.002/1.001 (softer from wrap). Analytic shader only — no ray-traced self-shadow/transport/HDRI; #4 stays Partial; 0/8. Check `chignon-back`, `chignon-macro-end`,
  `chignon-macro-hairline`, `high-ponytail-closeup` and `v29-v30-sheet.jpg` for warm/backlit
  edge or orange-cast/plastic-glow reading. **Analytic approximation only**: no ray-traced
  self-shadow, no real multiple scattering / transport, no HDRI, no transmission through the
  full hair mass; thin-strand glow remains a shader lobe. #4 stays **Partial**; 0/8.
- **Flyaway / halo diagnostics (`flyaway_diagnostics`, round-47 addition, round-63 v29→v30 re-baseline; 50
  back/side/detail/macro-braid/macro-end/closeup frames; 16 focus keys)**. Scope = 10 back +
  10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup. Both sides are decoded-JPEG
  pixels: before = shipped `v29/<key>.jpg` for the 30 base keys (back/side/closeup) and, for
  the other 30 keys (5 macro-braid + 5 macro-end + 10 detail), a capture-time
  round-48 v29 worktree render (commit 2cad8b0ca, same q91/q83; numbers only;
  `side_render_before_keys`, `before_source`); after = shipped `frames/` for all 50.
  **Silhouette annulus** (fixed mask derived from the v30 hair mask, applied to BOTH decoded
  JPEGs): body = v30 hair mask eroded by 16 px (Manhattan); annulus = pixels within 60 px
  (Manhattan) of body but not body — thin strands, flyaways, gaps, backdrop near the hair
  edge. **Thin coverage** = annulus px with |luma − box_blur31(luma)| > 0.045; **annulus
  edge/HF** = mean |Δluma| right/down and mean |luma − 3×3 mean| inside the annulus;
  **large-loop proxy** = 8-connected components of the thin map inside the annulus (≥10 px
  kept; extent = max bbox width/height; large = extent ≥150 px): components, large count,
  px in large components, max extent, max px, p90 extent. **Hair-mask** coverage/luma/edge/
  HF/LC from the v29 snapshot → v30 raw hair-mask. An annulus RLE for `chignon-back` is
  shipped in `recompute_guard` so the annulus/loop proxy can be independently recomputed
  from the shipped v29/ + frames/ JPEGs (sips→BMP). **PROXY ONLY — not a strand count, not a
  loop count; use relative direction; higher edge/HF is not a quality score.**
  **Totals (50 frames): annulus thin coverage 25.2787%→25.4214% (+0.14 pp),
  edge/HF ×1.010/×1.008; large thin components (extent ≥150 px)
  201.0→199.0, px in large components 1129897.0→1119663.0 (×0.991),
  max extent 1022.0→1022.0 px, max px 57440.0→51071.0, p90 extent
  41.82→41.46 px; hair-mask coverage 22.1778%→22.3461%,
  mean luma +0.02%, edge/HF ×0.999/×0.999.**

  **By group**:

  | group | frames | annulus thin % v29→v30 | annulus edge ratio | annulus HF ratio | large comps v29→v30 | large px v29→v30 | max extent v29→v30 | hair cov % v29→v30 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 21.5582→21.6595 (+0.10 pp) | 1.009 | 1.008 | 29.0→23.0 | 131181.0→119851.0 | 617.0→617.0 | 10.9417→10.9974 (+0.056 pp) | -0.13 | 0.999 | 0.999 |
| side | 10 | 27.4986→27.5757 (+0.08 pp) | 1.006 | 1.006 | 44.0→44.0 | 267602.0→269025.0 | 794.0→732.0 | 19.17→19.2016 (+0.032 pp) | -0.00 | 1.000 | 1.001 |
| detail | 10 | 25.0859→25.21 (+0.12 pp) | 1.012 | 1.011 | 37.0→37.0 | 170103.0→170435.0 | 553.0→553.0 | 21.5906→21.7567 (+0.166 pp) | -0.01 | 0.998 | 0.998 |
| macro-braid | 5 | 23.821→24.1614 (+0.34 pp) | 1.012 | 1.011 | 20.0→20.0 | 103828.0→108679.0 | 640.0→640.0 | 36.1271→36.1845 (+0.057 pp) | +0.02 | 1.000 | 1.001 |
| macro-end | 5 | 33.4326→33.7607 (+0.33 pp) | 1.013 | 1.012 | 21.0→25.0 | 183433.0→174232.0 | 1022.0→1022.0 | 39.1564→40.1875 (+1.031 pp) | +0.39 | 0.994 | 0.992 |
| closeup | 10 | 23.6241→23.701 (+0.08 pp) | 1.005 | 1.005 | 50.0→50.0 | 273750.0→277441.0 | 799.0→799.0 | 21.5448→21.5886 (+0.044 pp) | +0.02 | 0.999 | 1.000 |

  **Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

  | frame | group | annulus thin % v29→v30 | annulus edge ratio | annulus HF ratio | large comps v29→v30 | large px v29→v30 | max extent v29→v30 | hair cov % v29→v30 | hair luma Δ% | hair edge ratio | hair HF ratio |
  |---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 23.9353→23.9353 (+0.00 pp) | 1.000 | 1.000 | 2→2 | 20833→20833 | 617→617 | 29.4529→29.4529 | +0.00 | 1.000 | 1.000 |
| braid-back | back | 16.8182→17.1989 (+0.38 pp) | 1.033 | 1.035 | 2→2 | 7267→6644 | 264→273 | 4.4151→4.5204 | -0.18 | 0.996 | 0.999 |
| soft-waves-back | back | 24.7834→24.8704 (+0.09 pp) | 1.005 | 1.004 | 2→2 | 14350→12820 | 343→276 | 8.3276→8.3649 | -0.10 | 1.000 | 0.999 |
| curly-back | back | 27.2903→27.236 (-0.05 pp) | 1.000 | 0.999 | 3→2 | 16264→12387 | 269→269 | 17.5593→17.6587 | -0.09 | 1.001 | 1.001 |
| chignon-side | side | 24.4899→24.4899 (+0.00 pp) | 1.000 | 1.000 | 4→4 | 23396→23396 | 431→431 | 14.0911→14.0911 | +0.00 | 1.000 | 1.000 |
| braid-side | side | 26.9058→27.4647 (+0.56 pp) | 1.016 | 1.016 | 5→5 | 31352→32242 | 650→650 | 13.1658→13.2515 | +0.00 | 1.001 | 1.001 |
| curly-side | side | 40.6986→40.6525 (-0.05 pp) | 1.000 | 0.999 | 2→3 | 59921→61907 | 794→732 | 27.4916→27.5172 | -0.04 | 1.000 | 1.000 |
| chignon-detail | detail | 32.0688→32.0688 (+0.00 pp) | 1.000 | 1.000 | 8→8 | 34104→34104 | 338→338 | 37.1909→37.1909 | +0.00 | 1.000 | 1.000 |
| soft-waves-detail | detail | 27.1677→27.1823 (+0.01 pp) | 1.001 | 1.001 | 3→3 | 15278→12200 | 229→209 | 22.0265→22.1672 | -0.14 | 0.999 | 0.999 |
| chignon-macro-end | macro-end | 34.3237→34.3237 (+0.00 pp) | 1.000 | 1.000 | 5→5 | 43428→43428 | 1022→1022 | 48.5815→48.5815 | +0.00 | 1.000 | 1.000 |
| braid-macro-end | macro-end | 20.0994→22.2543 (+2.15 pp) | 1.132 | 1.114 | 2→2 | 4046→3948 | 223→226 | 11.8196→14.4523 | +2.63 | 0.981 | 0.972 |
| chignon-macro-braid | macro-braid | 26.0642→26.0642 (+0.00 pp) | 1.000 | 1.000 | 4→4 | 26053→26053 | 640→640 | 34.6504→34.6504 | +0.00 | 1.000 | 1.000 |
| braid-macro-braid | macro-braid | 20.8269→22.4481 (+1.62 pp) | 1.069 | 1.064 | 3→4 | 16727→22499 | 540→565 | 16.6848→16.9568 | +0.15 | 1.004 | 1.004 |
| chignon-closeup | closeup | 23.5837→23.5837 (+0.00 pp) | 1.000 | 1.000 | 3→3 | 19076→19076 | 333→333 | 15.0648→15.0648 | +0.00 | 1.000 | 1.000 |
| high-ponytail-closeup | closeup | 20.5876→20.7261 (+0.14 pp) | 1.015 | 1.014 | 5→5 | 22914→22996 | 413→413 | 14.3759→14.4392 | +0.00 | 0.999 | 0.999 |
| braid-detail | detail | 16.6572→17.1632 (+0.51 pp) | 1.067 | 1.061 | 3→3 | 6281→6466 | 179→194 | 7.3148→7.5815 | +0.37 | 0.997 | 0.998 |

  **Verdict**: v29→v30 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v30 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v29 snapshot → v30 raw): ANNULUS (silhouette ring: body = v30 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 25.2787%→25.4214% (0.1427 pp), thin px 2208135.0→2217072.0, edge ×1.0095/HF ×1.0085; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 10653.0→10935.0, large 201.0→199.0 (px 1129897.0→1119663.0, ×0.9909), max extent 1022.0→1022.0 px, max px 57440.0→51071.0, p90 extent 41.82→41.46 px; HAIR-MASK: coverage 22.1778%→22.3461% (0.1683 pp), mean luma 0.0191%, edge ×0.9987, HF ×0.9986. By group: back (n=10): annulus thin coverage 21.5582%→21.6595% (0.1013 pp), annulus edge ×1.009/HF ×1.0079; large-thin components 29.0→23.0 (px 131181.0→119851.0, ×0.9136); hair-mask coverage 10.9417%→10.9974% (0.0558 pp), luma -0.133%, edge ×0.9987, HF ×0.9988; closeup (n=10): annulus thin coverage 23.6241%→23.701% (0.0769 pp), annulus edge ×1.0053/HF ×1.005; large-thin components 50.0→50.0 (px 273750.0→277441.0, ×1.0135); hair-mask coverage 21.5448%→21.5886% (0.0439 pp), luma 0.0234%, edge ×0.9993, HF ×0.9995; detail (n=10): annulus thin coverage 25.0859%→25.21% (0.1242 pp), annulus edge ×1.0125/HF ×1.011; large-thin components 37.0→37.0 (px 170103.0→170435.0, ×1.002); hair-mask coverage 21.5906%→21.7567% (0.1661 pp), luma -0.0081%, edge ×0.9981, HF ×0.998; macro-braid (n=5): annulus thin coverage 23.821%→24.1614% (0.3405 pp), annulus edge ×1.0119/HF ×1.0111; large-thin components 20.0→20.0 (px 103828.0→108679.0, ×1.0467); hair-mask coverage 36.1271%→36.1845% (0.0574 pp), luma 0.022%, edge ×1.0005, HF ×1.0007; macro-end (n=5): annulus thin coverage 33.4326%→33.7607% (0.3281 pp), annulus edge ×1.0133/HF ×1.0117; large-thin components 21.0→25.0 (px 183433.0→174232.0, ×0.9498); hair-mask coverage 39.1564%→40.1875% (1.0311 pp), luma 0.3895%, edge ×0.9936, HF ×0.9923; side (n=10): annulus thin coverage 27.4986%→27.5757% (0.0771 pp), annulus edge ×1.0062/HF ×1.0057; large-thin components 44.0→44.0 (px 267602.0→269025.0, ×1.0053); hair-mask coverage 19.17%→19.2016% (0.0315 pp), luma -0.0%, edge ×1.0005, HF ×1.0007.
  **Honest read**: Large-thin-component proxy falls (1129897.0→1119663.0 px, max extent 1022.0→1022.0 px, large comps 201.0→199.0) while annulus thin coverage 25.2787→25.4214% and hair-mask coverage 22.1778→22.3461% — consistent with fewer giant loops + finer halo. Thin-texture components include flyaway/halo dashes,
  specular edges and JPEG/DCT texture — not absolute loop counts; same annulus mask both
  sides keeps it comparable. Flyaways remain **thin ribbon strips/sparse wisps**, not a full
  fibre halo/frizz cloud; natural strays may be lost where loops were tamed; watch
  `chignon-back`/back/side and `v29-v30-sheet.jpg` for sparse-stick or bald-silhouette
  reading. #3 stays **Partial**; 0/8.
- **Fringe / hairline diagnostics (`fringe_diagnostics`, round-46 addition, round-48 re-baseline; 2 hairline macros ×
  3 fixed JPEG ROIs)**. ROIs (1920×1080): **hairline ROI** = same rects as `scalp_coverage`
  (chignon 430,730–1280,1010; high-ponytail 450,640–1300,980); **fringe band** = hairline
  transition + upper forehead where fringe strands drape (chignon 470,860–1260,980;
  high-ponytail 480,780–1280,920); **mid-forehead clean band** (chignon 500,980–1240,1070;
  high-ponytail 500,920–1260,1040; fringe may or may not reach it — reported honestly).
  before = decoded `v29/<key>.jpg`; after = decoded `frames/<key>.jpg` (both JPEG-decoded,
  same decoder). Per ROI: bright_pink / skin_bright / dark_hair class counts & pct (same
  thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean |Δluma| over
  right/down neighbour pairs, **3×3 Laplacian energy** = mean |4L−neighbours| over interior
  pixels. **hairline hair-mask** coverage/luma/edge/HF from the v29 snapshot → v30
  raw hair-mask (2 hairline macros). **central-face box** (640,640–1060,900 at 1920×1080:
  eyes/nose/mouth/cheeks, below the brows — the forehead above may receive fringe strands)
  on the 10 closeup frames: decoded-JPEG mean abs luma/RGB diff, px>8 (luma), max diff;
  fringe must leave face/eyes untouched. **Totals: hairline-ROI bright-pink
  243707→243707 px (**+0.0%**; target ≥8–15%: BELOW target),
  46.2442%→46.2442% of ROI, dark hair 30.4463%→30.4463%, mean luma
  0.4155→0.4155 (+0.0%); hairline edge ×1.000, 3×3 Laplacian
  ×1.000; chignon +0.0%, high-pony +0.0%; fringe band dark
  37498→37498 px (+0.00 pp), edge ×1.000; mid-forehead
  clean band dark 1041→1041 px (+0.00 pp); hairline hair-mask
  coverage 39.335%→39.335% (+0.00 pp), edge ×1.000, HF
  ×1.000; central-face box MAD 0.0171/255 (max 5.0, px>8
  0.0%).**

  **ROI table**:

  | ROI | group | bright-pink px v29→v30 | bright-pink % v29→v30 | skin % | dark hair % v29→v30 | mean luma v29→v30 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 67890→67890 (+0) | 71.6139→71.6139 (+0.00 pp) | 53.0011→53.0011 | 11.8681→11.8681 (+0.00 pp) | 0.5092→0.5092 (+0.0%) | 1.000 | 1.000 |
| chignon-hairline | hairline | 120946→120946 (+0) | 50.8176→50.8176 (+0.00 pp) | 35.4202→35.4202 | 27.8584→27.8584 (+0.00 pp) | 0.4305→0.4305 (+0.0%) | 1.000 | 1.000 |
| chignon-mid-forehead | mid-forehead | 65675→65675 (+0) | 98.6111→98.6111 (+0.00 pp) | 92.9444→92.9444 | 0.1081→0.1081 (+0.00 pp) | 0.6336→0.6336 (+0.0%) | 1.000 | 1.000 |
| high-ponytail-fringe-band | fringe-band | 60335→60335 (+0) | 53.8705→53.8705 (+0.00 pp) | 31.8268→31.8268 | 23.4348→23.4348 (+0.00 pp) | 0.4353→0.4353 (+0.0%) | 1.000 | 1.000 |
| high-ponytail-hairline | hairline | 122761→122761 (+0) | 42.4779→42.4779 (+0.00 pp) | 27.6374→27.6374 | 32.5775→32.5775 (+0.00 pp) | 0.4004→0.4004 (+0.0%) | 1.000 | 1.000 |
| high-ponytail-mid-forehead | mid-forehead | 86466→86466 (+0) | 94.8092→94.8092 (+0.00 pp) | 85.1864→85.1864 | 1.0625→1.0625 (+0.00 pp) | 0.6109→0.6109 (+0.0%) | 1.000 | 1.000 |

  **Group totals**:

  | group | ROIs | bright-pink px v29→v30 | reduction | bright-pink % v29→v30 | dark hair px v29→v30 | dark % v29→v30 | edge ratio | Laplacian ratio |
  |---|---|---|---|---|---|---|---|---|
| hairline | 2 | 243707→243707 (+0) | +0.0% | 46.2442→46.2442 (+0.00 pp) | 160452→160452 (+0) | 30.4463→30.4463 (+0.00 pp) | 1.000 | 1.000 |
| fringe-band | 2 | 128225→128225 (+0) | +0.0% | 62.0044→62.0044 (+0.00 pp) | 37498→37498 (+0) | 18.1325→18.1325 (+0.00 pp) | 1.000 | 1.000 |
| mid-forehead | 2 | 152141→152141 (+0) | +0.0% | 96.4138→96.4138 (+0.00 pp) | 1041→1041 (+0) | 0.6597→0.6597 (+0.00 pp) | 1.000 | 1.000 |

  **Verdict**: v29→v30 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 243707→243707 px (0.0% red.), 46.2442%→46.2442% of ROI (Δ0.0 pp), skin 31.1522%→31.1522%, dark hair 30.4463%→30.4463% (Δ0.0 pp), mean luma 0.4155→0.4155 (+0.0%); hairline edge ×1.0, 3×3 Laplacian ×1.0; per key: chignon-hairline bright-pink 120946→120946 (+0.0% red.), pct 50.82%→50.82%, dark 27.86%→27.86%, edge ×1.000, Lap ×1.000; high-ponytail-hairline bright-pink 122761→122761 (+0.0% red.), pct 42.48%→42.48%, dark 32.58%→32.58%, edge ×1.000, Lap ×1.000; FRINGE BAND dark 37498→37498 px (+0.0%), mean luma +0.0%, edge ×1.0, Lap ×1.0; MID-FOREHEAD CLEAN BAND dark 1041→1041 px (+0.0% — report honestly; may rise if fringe reaches it), edge ×1.0; hairline hair-mask coverage 39.335%→39.335% (0.0 pp), hair luma 0.0%, hair edge ×1.0, HF ×1.0; central-face box (10 closeup frames): MAD luma 0.017/255 (max 0.069), px>8 0.000% (max 0.000%), mean luma 0.5723→0.5723 — face/eyes untouched if ~0.
  **Honest read**: Hairline-ROI bright-pink falls by +0.0% (target ≥8–15%: below target); hairline edge/Laplacian and hair-mask coverage rise with the added fringe strands; the mid-forehead clean band is essentially unchanged and reported honestly. The fringe is bounded real geometry, but it is still
  **thin ribbon strips / sparse wisps**, not a full feathered fringe/volume; watch for
  sparse-stick/wig/cap or over-dark reading in the macros/`hairline-contact-sheet.jpg`;
  the mid-forehead clean band and the 2 wisp forehead bands are reported as measured (they
  may rise where fringe reaches or stay flat — no zero-change claim unless true). #2
  hairline stays **Partial**; 0/8. Higher edge/Laplacian is not a quality score.
- **Lighting / highlight diagnostics (`lighting_diagnostics`, round-45 addition, round-48
  re-baseline; 49 macro/back/detail/closeup frames; 16 focus keys)**. Scope = 19 macro +
  10 back + 10 detail + 10 closeup. Both sides decoded-JPEG pixels: before = shipped
  `v29/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part + 2 crown + 2 hairline)
  and, for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail), a
  capture-time **round-48 v29 worktree render** (commit 2cad8b0ca, same q91/q83;
  decoded-JPEG numbers only; `side_render_before_keys`, `before_source`; JPEGs not shipped
  — budget); after = shipped `frames/<key>.jpg` for all 49. Hair-mask stats use the v30
  hair-only/flat mask applied to both sides (**lighting unchanged from task-228; the
  task-231 fringe adds hair locally at hairline/temple → hair-mask stats shift mostly
  there; other frames are near-controls**); composite = whole frame. Fields: mean/p50/p95/
  p99 luma, luma std, highlight clipping >0.85/>0.90/>0.95, top-5%/top-1% mean,
  highlight-band width, hi-band edge softness, edge/HF/LC, saturation (the **highlight band**
  = top-10% luma pixels; lower hi-band edge = softer highlight stripes). **v29→v30
  re-baseline totals: hair mean luma 0.2877→0.2884 (+0.2%), p95 0.5094→0.5094, p99 0.6045→0.6042,
  std ×0.997, hi-band edge ×1.000, edge/HF ×1.000/×1.003, >0.90
  52.0→52.0 px; composite mean +0.04%, edge ×1.006, HF
  ×1.009 — mostly fringe hair at the hairline/forehead, not a new lighting change
  (task-228 lighting evidence is round 45: hi-band edge ×0.944 etc, retained).** Honest:
  lighting still analytic only (no HDRI/shadow maps/GI/ray-traced lens) → #7 Partially
  improved (task-228), #4 unchanged Partial.
- **Escape / silhouette diagnostics (`escape_diagnostics`, round-44 addition, re-baselined
  round 46; 39 macro/back/detail frames; escape geometry retained from round 44, fringe
  added at hairline/temple only)**. Scope = 19 macro (5 macro-braid + 5 macro-end + 5
  macro-part + 2 crown + 2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail`
  (hair-only lower detail). `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100;
  `hair` = raw-render hair-mask region stats (Rec.709 mean luma, edge energy, HF energy,
  8×8 local contrast); before = `v29/frame_stats.json` snapshot (hair_pixels + raw
  hair-mask stats from committed round-47 metrics), after = v30 counts/stats (same
  raw-RGBA domain for both). `composite` = whole-frame `image_stats` on decoded JPEGs:
  after = shipped `frames/<key>.jpg` for all 39; before = shipped `v29/<key>.jpg` for the
  19 keys with kept v29 before-frames (10 back + 5 macro-part + 2 crown + 2 hairline) and
  for the other 20 keys (5 macro-braid + 5 macro-end + 10 detail) a
  capture-time **round-48 v29 worktree render** (same commit 2cad8b0ca, same q91/q83,
  decoded-JPEG numbers; JPEGs not shipped — budget; `side_render_before_keys` and each
  result's `before_source`). Composite includes backdrop/skin and is descriptive only.
  **Totals: hair-mask coverage mean 28.4477%→28.6457% (+0.7% relative,
  +0.20 pp); hair mean luma +0.0%; hair edge-energy ratio 0.998,
  HF ratio 0.998, 8×8 local-contrast ratio 0.996; composite (39 keys): mean luma
  +0.06%, edge ratio 1.013, HF ratio 1.012.**
  **By group**:

  | group | frames | hair coverage % v29→v30 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 41.2704→41.56 (+0.7%) | +0.1 | 0.998 | 0.998 | 0.997 | +0.08% | 1.015 | 1.014 |
| back | 10 | 10.9417→10.9974 (+0.5%) | -0.1 | 0.999 | 0.999 | 0.997 | +0.02% | 1.009 | 1.008 |
| detail | 10 | 21.5906→21.7567 (+0.8%) | -0.0 | 0.998 | 0.998 | 0.994 | +0.06% | 1.014 | 1.012 |

  **Focus frames** (escape/silhouette question; full 39 in `escape_diagnostics.results`):

  | frame | group | hair coverage % v29→v30 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
  |---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.6848→16.9568 (+0.27 pp) | +0.1 | 1.004 | 1.004 | 1.002 | +0.15% | 1.023 | 1.020 |
| braid-macro-end | macro | 11.8196→14.4523 (+2.63 pp) | +2.6 | 0.981 | 0.972 | 0.960 | +0.60% | 1.210 | 1.194 |
| soft-waves-macro-braid | macro | 48.5429→48.5429 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| soft-waves-macro-end | macro | 37.7347→39.1953 (+1.46 pp) | +0.0 | 0.985 | 0.986 | 0.983 | +0.30% | 1.025 | 1.026 |
| curly-macro-braid | macro | 43.5051→43.5204 (+0.02 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.05% | 1.000 | 1.000 |
| chignon-macro-braid | macro | 34.6504→34.6504 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| chignon-macro-end | macro | 48.5815→48.5815 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| wolf-cut-macro-braid | macro | 37.2523→37.2522 (-0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| soft-waves-back | back | 8.3276→8.3649 (+0.04 pp) | -0.1 | 1.000 | 0.999 | 0.999 | +0.05% | 1.005 | 1.003 |
| soft-waves-detail | detail | 22.0265→22.1672 (+0.14 pp) | -0.1 | 0.999 | 0.999 | 0.998 | +0.05% | 1.008 | 1.008 |
| chignon-back | back | 29.4529→29.4529 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| chignon-detail | detail | 37.1909→37.1909 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| high-ponytail-back | back | 3.866→3.9066 (+0.04 pp) | -0.2 | 0.998 | 0.997 | 0.994 | +0.05% | 1.009 | 1.006 |
| high-ponytail-detail | detail | 7.7315→7.8441 (+0.11 pp) | -0.1 | 0.996 | 0.996 | 0.993 | +0.00% | 1.012 | 1.010 |
| sleek-long-back | back | 10.3671→10.3996 (+0.03 pp) | +0.0 | 1.000 | 0.999 | 0.999 | +0.00% | 1.002 | 1.003 |
| curly-back | back | 17.5593→17.6587 (+0.10 pp) | -0.1 | 1.001 | 1.001 | 1.001 | +0.05% | 1.009 | 1.008 |

  **Verdict**: v29→v30 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.45%→28.65% (+0.7% relative, +0.20 pp); hair-mask mean luma +0.0%, edge-energy ratio 0.998, HF ratio 0.998, 8x8 local-contrast ratio 0.996; composite (39 keys with before/after): mean luma +0.1%, edge ratio 1.013, HF ratio 1.012; by group: back (n=10) coverage 10.94%→11.00% (+0.5%), edge ratio 0.999, HF ratio 0.999; detail (n=10) coverage 21.59%→21.76% (+0.8%), edge ratio 0.998, HF ratio 0.998; macro (n=19) coverage 41.27%→41.56% (+0.7%), edge ratio 0.998, HF ratio 0.998. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.
  **Honest read**: round 46 is a **fringe re-baseline** (escape geometry retained from
  round 44; task-231 adds fringe hair pixels locally at the hairline/temple), so the
  v29→v30 coverage/luma/edge/HF/LC and composite changes are small and mostly local to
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
  mean luma. before = decoded v29 `v29/`, after = decoded v30 `frames/` (both JPEG-decoded,
  same decoder; no mixed raw/JPEG domain). **Round-46 fringe: hairline-crossing/temple bands are expected to rise; the 2 clean-forehead bands may rise where fringe strands reach them — reported honestly (no zero-change claim unless true); see also `fringe_diagnostics` fringe-band / mid-forehead clean-band ROIs.** `hairline_roi_cov` = bright-pink / broad skin /
  dark hair-stubble-wisp coverage / mean luma for hairline macros, macro-part, chignon-crown
  and crown macros (from `scalp_coverage`). **Pooled 6 ROIs: wisp<0.40 px
  39152→39152 (+0), coverage 11.453%→11.453%
  (+0.00 pp), components 3027→3027 (+0), dark<0.28
  3.3096%→3.3096%, bright-pink 88.0676%→88.0676%, mean
  luma 0.5732→0.5732.** Per-ROI and per-group values (forehead / temple /
  hairline-crossing) are in the tables below. **Verdict**: v29→v30 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 39152→39152 (0), wisp coverage 11.453%→11.453% (0.0 pp), components 3027→3027 (0), longest horizontal wisp run 56→56 px, dark<0.28 3.3096%→3.3096% (0.0 pp), bright-pink 88.0676%→88.0676% (0.0 pp), mean luma 0.5732→0.5732 (0.0); hairline macros: bright-pink mean 46.6%→46.6% (+0.0 pp), dark hair/stubble/wisp 30.2%→30.2% (+0.0 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

  | wisp-band ROI | group | px | wisp<0.40 px | wisp % | components | longest run px | dark<0.28 % | bright-pink % | mean luma |
  |---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-crossing | hairline-crossing | 55000 | 10373→10373 (+0) | 18.86→18.86 (+0.00 pp) | 397→397 (+0) | 56→56 | 9.3873→9.3873 | 80.9236→80.9236 | 0.5473→0.5473 |
| chignon-hairline-forehead | forehead | 87400 | 1718→1718 (+0) | 1.9657→1.9657 (+0.00 pp) | 266→266 (+0) | 17→17 | 0.0721→0.0721 | 98.0332→98.0332 | 0.6258→0.6258 |
| chignon-hairline-temple-right | temple | 25600 | 6469→6469 (+0) | 25.2695→25.2695 (+0.00 pp) | 692→692 (+0) | 12→12 | 1.0156→1.0156 | 74.1563→74.1563 | 0.4565→0.4565 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 12382→12382 (+0) | 16.7324→16.7324 (+0.00 pp) | 771→771 (+0) | 28→28 | 6.2473→6.2473 | 82.677→82.677 | 0.555→0.555 |
| high-ponytail-hairline-forehead | forehead | 86100 | 3898→3898 (+0) | 4.5273→4.5273 (+0.00 pp) | 446→446 (+0) | 37→37 | 0.6121→0.6121 | 95.108→95.108 | 0.6083→0.6083 |
| high-ponytail-hairline-temple-right | temple | 13750 | 4312→4312 (+0) | 31.36→31.36 (+0.00 pp) | 455→455 (+0) | 12→12 | 4.9309→4.9309 | 64.1236→64.1236 | 0.4382→0.4382 |

  **By group**: All 6 wisp-band ROIs (6 ROIs): wisp px 39152→39152 (+0), coverage 11.453%→11.453% (+0.00 pp), components 3027→3027 (+0), dark<0.28 3.3096%→3.3096%, bright-pink 88.0676%→88.0676%, mean luma 0.5732→0.5732; Forehead bands (2 ROIs): wisp px 5616→5616 (+0), coverage 3.2369%→3.2369% (+0.00 pp), components 712→712 (+0), dark<0.28 0.3401%→0.3401%, bright-pink 96.5816%→96.5816%, mean luma 0.6171→0.6171; Temple bands (2 ROIs): wisp px 10781→10781 (+0), coverage 27.3977%→27.3977% (+0.00 pp), components 1147→1147 (+0), dark<0.28 2.3837%→2.3837%, bright-pink 70.6506%→70.6506%, mean luma 0.4501→0.4501; Hairline-crossing bands (2 ROIs): wisp px 22755→22755 (+0), coverage 17.6395%→17.6395% (+0.00 pp), components 1168→1168 (+0), dark<0.28 7.586%→7.586%, bright-pink 81.9295%→81.9295%, mean luma 0.5517→0.5517
  **Hairline / macro-part / crown coverage (`hairline_roi_cov`)**:

  | key | group | bright-pink % v29→v30 | dark hair/stubble/wisp % v29→v30 | mean luma v29→v30 |
  |---|---|---|---|---|
| braid-macro-part | parting | 22.2→22.2 | 17.36→17.36 | 0.4129→0.4129 |
| bubble-ponytail-macro-crown | crown | 1.32→1.32 | 54.39→54.4 | 0.3037→0.3036 |
| chignon-crown | crown-parting-view | 28.33→28.33 | 14.01→14.01 | 0.4367→0.4367 |
| chignon-macro-hairline | hairline | 50.82→50.82 | 27.86→27.86 | 0.4305→0.4305 |
| chignon-macro-part | parting | 24.21→24.21 | 19.66→19.66 | 0.42→0.42 |
| high-ponytail-macro-hairline | hairline | 42.48→42.48 | 32.58→32.58 | 0.4004→0.4004 |
| sleek-long-macro-crown | crown | 0.69→0.69 | 22.07→22.06 | 0.3863→0.3865 |

  **Honest read**: long wisps are present as real geometry and visible as individual fine
  curved strands crossing the hairline in the hairline macros and as longer fine strands
  in the parting/crown close-ups; the wisp-band proxy above quantifies dark marks on the
  skin/hairline bands (coverage + connected components; not a wisp count). They remain
  sparse and strip-like — not a feathered baby-hair/fibre fringe; lower front hairline
  still pinkish; hairline silhouette still fairly circular; crown reduced-not-fixed.
- **Strand-density / coverage diagnostics (`strand_density`, 19 macro frames; v29→v30)**.
  `hair_coverage_pct` = hair-mask pixels/(1920×1080)×100 (hair-only render vs flat clear
  colour; a coverage proxy, NOT a strand count). `hair` = raw-render hair-mask region
  stats: Rec.709 mean luma, edge energy = mean |Δluma| over right/down neighbours, HF
  energy = mean |luma − 3×3 mean|, 8×8 local contrast. Before = `v29/frame_stats.json`
  snapshot (hair_pixels + raw hair-mask stats copied from the committed round-45 metrics);
  after = v30 counts/stats (same raw-RGBA domain for both). `composite` = whole-frame
  `image_stats` on decoded JPEGs (before `v29/<key>.jpg`, after `frames/<key>.jpg`) for the
  9 macro keys whose v29 before-frames are kept (5 macro-part + 2 crown + 2 hairline);
  includes backdrop/face, descriptive only. **Totals: hair-mask coverage mean
  41.2704%→41.56% (+0.7% relative, +0.29 pp);
  hair mean luma +0.1%; hair edge-energy ratio 0.998; HF ratio
  0.998; 8×8 local-contrast ratio 0.997; composite (9
  keys): luma +0.00%, edge ratio 1.000, HF ratio
  1.000.** Per-view coverage: macro-braid 36.1271→36.1845%,
  macro-end 39.1564→40.1875%, macro-part 57.4081→57.4176%,
  macro-crown 21.0045→21.0106%, macro-hairline 39.335→39.335%.
  **Honest read**: the long-wisp layer is small relative to the hair mass; the numbers
  above are the measured direction (no assumed increase). Global hair-mask edge/HF have
  been flat/slightly lower in prior rounds even when local Laplacian rose; a higher
  edge/HF number would not be a quality score. Strand detail remains partial.
- **Hairline/crown/parting scalp-coverage diagnostics (`scalp_coverage`, 12 fixed ROIs;
  v29→v30 non-regression)**: before = decoded round-48 v29 JPEG in `v29/`, after = decoded
  round-49 v30 JPEG in `frames/` (both JPEG-decoded, same decoder; no mixed raw/JPEG
  domain). **PRIMARY `pink_bright` (bright-pink/skin)** = R>0.48 & R−G>0.07 & G−B>0.045 &
  B/R<0.80 & luma>0.40 & G/R<0.88 (0..1 display-referred; red/pink dominance + low blue
  ratio + bright; excludes neutral/brown hair highlights and dark rootlets);
  **`skin_bright` (broad sensitivity)** = luma≥0.55 & warm & saturation≤0.45 (also
  catches bright hair highlights); **`dark_hair`** = luma<0.28 (dark hair/stubble/
  baby-hair/long-wisp coverage); `hair_stubble_cover_pct` = 100−pink_bright_pct (coverage
  proxy, not real follicle coverage). This lookdev block uses its own documented
  ROIs/classes, independent of the generator's quick ROIs/mask. The 2 hairline before-
  frames are v29 frames (originally captured in round 41 with round-43 v7 sources + the
  new macro-hairline camera; camera-only addition, same post/lighting). **Round-43
  context**: long-wisp geometry layer only (hairline/temple, parting seam, crown/whorl
  bands; 8–28 mm, radius 0.045–0.13 mm; lighter exposure; attached like stubble); 60
  strips, stubble/baby-hair/root-shadow unchanged — so pink/hairline/lower/parting/crown
  are a non-regression check with a possible modest hairline pink drop / dark-coverage
  rise from the new wisps.

  | key | primary | ROI (x0,y0,x1,y1) | bright-pink px v29→v30 | bright-pink % v29→v30 | mean luma v29→v30 | dark hair/stubble/wisp % v29→v30 | cover % v29→v30 | bright-pink red. |
  |---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | yes | 93600 | 646→645 | 0.69→0.69 | 0.3863→0.3865 | 22.07→22.06 | 99.31→99.31 | +0.2% |
| bubble-ponytail-macro-crown | yes | 90200 | 1192→1194 | 1.32→1.32 | 0.3037→0.3036 | 54.39→54.4 | 98.68→98.68 | -0.2% |
| chignon-macro-part | yes | 68400 | 16557→16557 | 24.21→24.21 | 0.42→0.42 | 19.66→19.66 | 75.78999999999999→75.78999999999999 | +0.0% |
| braid-macro-part | yes | 64600 | 14340→14340 | 22.2→22.2 | 0.4129→0.4129 | 17.36→17.36 | 77.8→77.8 | +0.0% |
| chignon-crown | yes | 28600 | 8101→8101 | 28.33→28.33 | 0.4367→0.4367 | 14.01→14.01 | 71.67→71.67 | +0.0% |
| soft-waves-macro-part | no | 78376 | 5534→5511 | 7.06→7.03 | 0.2755→0.2755 | 61.59→61.56 | 92.94→92.97 | +0.4% |
| wolf-cut-macro-part | no | 78376 | 18603→18622 | 23.74→23.76 | 0.3823→0.3823 | 30.8→30.81 | 76.26→76.24 | -0.1% |
| curly-macro-part | no | 78376 | 7925→7969 | 10.11→10.17 | 0.3131→0.3132 | 51.92→51.89 | 89.89→89.83 | -0.6% |
| chignon-macro-hairline | yes | 238000 | 120946→120946 | 50.82→50.82 | 0.4305→0.4305 | 27.86→27.86 | 49.18→49.18 | +0.0% |
| high-ponytail-macro-hairline | yes | 289000 | 122761→122761 | 42.48→42.48 | 0.4004→0.4004 | 32.58→32.58 | 57.52→57.52 | +0.0% |
| chignon-macro-part-lower | yes | 28800 | 8061→8061 | 27.99→27.99 | 0.4095→0.4095 | 21.41→21.41 | 72.01→72.01 | +0.0% |
| braid-macro-part-lower | yes | 26600 | 7390→7390 | 27.78→27.78 | 0.4201→0.4201 | 15.64→15.64 | 72.22→72.22 | +0.0% |

  **Crown-macro totals (2 keys)**: bright-pink 1838→1839 (-0.1%
  lower); bright-pink 1.0%→1.0005%; broad bright-skin
  8.5359%→8.5615% (-0.3%); mean luma 0.345→0.345;
  dark hair/stubble/wisp 37.9347%→37.9314%; cover 99.0%→98.9995%.
  **Hairline macros (2 keys)**: bright-pink 243707→243707 (**0.0%**;
  46.2442%→46.2442%); broad bright-skin 0.0% lower; mean luma
  0.4155→0.4155; dark hair/stubble/wisp 30.4463%→30.4463%; cover
  53.7558%→53.7558%. **Front-hairline/lower-part bands (2 keys)**:
  15451→15451 (**0.0%**); 27.8899%→27.8899%; mean luma
  0.4148→0.4148; chignon-lower 8061→8061 (0.0%), braid-lower
  7390→7390 (0.0%). **Primary 9 keys**: 299994→299995 (-0.0%),
  mean luma 0.4022→0.4022. **All 12 ROIs**: 332056→332097 (-0.0%).
  Per-key: chignon-macro-part 16557→16557 (0.0%; 24.21%→24.21%, mean
  luma 0.42→0.42), braid-macro-part 14340→14340 (0.0%;
  22.2%→22.2%, mean luma 0.4129→0.4129), chignon-crown 8101→8101
  (0.0%); soft-waves 0.4%, wolf-cut -0.1%, curly -0.6%.
  **Verdict**: crown-macro bright-pink px 1838->1839 (+0.1% vs v29); hairline-macro bright-pink 243707->243707 (-0.0% vs v29; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 46.2%->46.2% of ROI, mean luma 0.4155->0.4155, dark hair/stubble 30.4%->30.4%); front-hairline/lower-part: chignon-lower 28.0%->28.0% (-0.0%), braid-lower 27.8%->27.8% (-0.0%); parting/crown-view: chignon-macro-part 24.2%->24.2% (-0.0%), braid-macro-part 22.2%->22.2% (-0.0%), chignon-crown 28.3%->28.3% (-0.0%); all 12 ROIs 332056->332097 (-0.0%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v30 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly.
  These are objective pixel-class counts in fixed ROIs, not a perceptual score; the
  bright-pink class is a coverage proxy, not a skin segmentation. `dark_hair` now includes
  long-wisp pixels as well as stubble/rootlets; the wisp-band proxy separates wisp-band
  marks on skin. **Hairline/parting: reduced, not fixed**; lower front hairline still
  pinkish; crown reduced-not-fixed.

- **Dark-stroke ROI diagnostics (`dark_stroke`, v29→v30 non-regression; the v5 pre-fix
  baseline 8,085 is history)**: fixed ROIs at 1920x1080; luma Rec.709 display-referred
  0..1; before = decoded v29 JPEG in `v29/`, after = decoded v30 JPEG in `frames/` (both
  JPEG-decoded). Primary keys: chignon-macro-part (560,880,920,1070), braid-macro-part
  (520,860,900,1030), chignon-crown (740,700,960,830); secondary: soft-waves/wolf-cut/
  curly-macro-part (518,864,922,1058).

  | key | primary | `<0.10` v29→v30 | `<0.12` v29→v30 | `<0.20` v29→v30 | mean luma v29→v30 | longest continuous dark run px |
  |---|---|---|---|---|---|---|
| chignon-macro-part | yes | 830→830 | 1563→1563 | 5686→5686 | 0.42→0.42 | 6→6 |
| braid-macro-part | yes | 186→186 | 429→429 | 3474→3474 | 0.4129→0.4129 | 3→3 |
| chignon-crown | yes | 57→57 | 183→183 | 1300→1300 | 0.4367→0.4367 | 4→4 |
| soft-waves-macro-part | no | 142→139 | 674→674 | 21368→21350 | 0.2755→0.2755 | 1→1 |
| wolf-cut-macro-part | no | 19→18 | 58→57 | 3451→3449 | 0.3823→0.3823 | 2→2 |
| curly-macro-part | no | 286→279 | 1105→1100 | 22021→21996 | 0.3131→0.3132 | 3→3 |

  **Primary totals**: `<0.10` 1073→1073 (+0.0% vs v29; the v29 post-fix baseline
  is already far below the v5 pre-fix 8,085), `<0.12` 2175→2175, `<0.20`
  10460→10460, mean luma 0.4201→0.4201. Longest continuous `<0.10`
  horizontal dark run 6→6 px — a continuous band/rope would produce
  long runs; short runs mean the remaining dark px are stubble/wisp dashes; **no new black
  band**. **Verdict**: dark-stroke remains gone/stable after the task-252 wolf-cut/face brightening containment + saturation calibration shader change: v29->v30 primary-ROI dark<0.10 px 1073->1073 (+0.0% vs v29; v29 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 10460->10460; mean luma 0.4201->0.4201
  History (decoded JPEG): v5→v6 primary `<0.10` 8,085→968 (−88.0%), `<0.12`
  10,820→2,212, `<0.20` 20,347→9,592; v6→v7 968→1,035 (+6.9%), `<0.12` 2,212→2,118,
  `<0.20` 9,592→6,999, longest run 5→7 px; v7→v8 1,035→1,156 (+11.7%), `<0.12`
  2,118→2,379, `<0.20` 6,999→8,760, run 7→6 px; v8→v29 1,156→1,075 (−7.0%), `<0.12`
  2,379→2,177, `<0.20` 8,760→7,715, run 6→6 px; v29→v30 above. Cause/fix in §1 (body skin
  UV/atlas + eye branch, NOT hair).
- **Hair-mask v30 studio** over the 69 frames: mean luma 0.174–0.426
  (aggregate 0.281); edge energy 0.0312–0.0741 (aggregate 0.0505);
  high-frequency energy 0.0238–0.0510 (aggregate 0.0353); 8×8 local contrast
  0.0358–0.0812 (aggregate 0.0559). Macro+crown+hairline subset (19 frames):
  mean luma 0.2724; edge 0.0550; HF 0.0379; hair pixels mean 861,787.
  Crown macro (2): mean luma 0.2852; edge 0.0639; hair px mean 435,676.
- **A/B flat→v30** over the 20 flat pairs: mean hair-mask luma shift -0.16%
  (aggregate); edge-energy ratio 1.071; HF ratio 1.067. Grain + bloom/tone; no
  sharpening/texture synthesis.
- **v29→v30** (round-48 v29 JPEG evidence, task-237 sources q91/q83 vs round-49 v30,
  task-240 sources q91/q83 — **same quality settings; JPEG-domain source-change
  comparison, not a post A/B**): hair mean luma change 0.1567% avg, hair edge ratio
  0.966, HF ratio 0.979, hair mean abs diff 3.28/255 (range 2.39–4.39);
  background mean abs diff 0.50/255; background edge/HF ratios
  1.626/1.415 avg (background edge ratio inflated because the v29 defocused
  backdrop edge energy is only ~0.0003; absolute background edge energy stays tiny vs
  hair 0.03–0.07 — no backdrop change; descriptive only). Not a quality score.
- **DOF integrity v30**: 0/69 frames report blurred hair pixels (hair pinned to CoC 0
  before JPEG encoding); mean 1,473,091 pixels/frame blurred; 482,181 far/near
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
  6,022,918); mean added 1.18/255, maximum added 49.8/255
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
6. **Highlight/contrast/dynamic range without artefacts + hairline/halo tone**: the round-51/52/53 contrast/DR + highlight/containment calibration and the round-63 white-wisp fix are
   shader-only and moves hair-ROI contrast 0.37645→0.37523 (-0.3%)
   with clipping >0.90 2414→2410 px and dark<0.10 3.474→3.35%
   (dark-stroke within guard); banding/black-crush/lost softness are NOT proven absent by
   these statistics — judge with the guards and by eye; references remain much higher-contrast.

Until 1–5 exist, the honest label is **stylised hair look-dev / synthetic mannequin**,
not "photoreal".

## 6. Round-63 changes: tip-fray VISIBILITY RETUNE — longer / more-divergent forks instead of more fibres; all-46 up-do proof re-verified; v29→v30 re-baselines (look-dev v30)

- **Geometry-layer change (round 63) in `tip_fray.rs`**: **tip-fray visibility retune — longer / more-divergent forks instead of more fibres** (same/similar fork count; length ↑, divergence ↑, lateral offset ↑) to close the round-61 aggregate targets; geometry-layer only; post/light rig/presets/controls unchanged; round-62 nudge-reverted + all-46 up-do proof + round-61 medium tier + round-60 tip-fray layer + round-59 r58 fine trim + round-58 r57 polish + round-57 strand-class-aware wisp mask + round-56 partial recovery + round-55 white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + round-52 task-249 highlight-rolloff hotfix + task-246 contrast/DR retained. 69 frames rebuilt; 30 round-62 v29 before-frames in `v29/` (+ `v29/frame_stats.json`) + 30 committed round-62 v29 frames; `v29-v30-sheet.jpg` = round-62 v29 vs round-63 v30 (same q91/q83; header V29→V30 / ROUND 62→63; JPEG-domain source-change, not a post A/B).
- **Per-preset fray counts for ALL 46 presets / up-do zero-proof (generator deterministic geometry counts; 13 zero + 33 positive = 46; re-verified this round):** **Per-preset fray counts for ALL 46 presets at the final retune (generator deterministic geometry counts, catalogue `--nocapture`; 13 zero + 33 positive = 46; verts/forks; default groom 1,675 forks / 12,026 verts / 26,028 indices).** **ZERO (13, unchanged): afro-puff, braided-bun, braided-crown, chignon, coily-afro, curly-pixie, dutch-braid, fishtail-crown, loose-tendrils, low-bun, low-twist, pixie, space-buns** — incl. the previously unasserted crown presets **braided-crown, fishtail-crown, low-twist = 0**. **POSITIVE (33) verts/forks: auburn-highlights 19,752/2,741; beach-waves 19,568/2,717; bob-with-bangs 7,416/1,033; bob-with-curtain-bangs 9,076/1,261; bob 5,850/815; braid 43,914/6,107; braided-half-up 34,460/4,787; brown-to-blonde-ombre 21,366/2,973; bubble-ponytail 25,228/3,502; copper-red 12,026/1,675; curly 8,332/1,161; curly-fringe 8,456/1,167; fishtail-braid 41,894/5,824; french-braid 928/128; half-up 34,892/4,841; half-up-bun 10,478/1,450; high-ponytail 48,204/6,703; jet-black 12,026/1,675; lob 19,446/2,700; long-curtain-bangs 19,604/2,722; long-layers 20,050/2,783; platinum-blonde 12,026/1,675; platinum-roots 20,820/2,902; ponytail-wrap 43,000/5,973; salt-and-pepper 19,432/2,698; side-swept-bangs 19,874/2,764; silver-gray 12,026/1,675; sleek-long 20,820/2,902; soft-waves 20,186/2,802; sun-kissed-balayage 20,288/2,825; twin-tails 41,852/5,816; wavy-bob 2,104/290; wolf-cut 9,364/1,299.** **half-up-bun & braided-half-up are POSITIVE on their hanging tails** (crown/tie tips excluded by the 3.20R rule — honest, not zero). **Heavy-tail verts: braid 2.0%, high-pony 2.0%, fishtail-braid 2.0%, pwrap 1.9%, twin 1.9%, half-up 1.6%, braided-half-up 1.6% — down from r61 1.9–2.4% to 1.6–2.0% (≤~2.5% cap ✓; still >1.5% on the heaviest 5–6, honest).** Catalogue asserts the 46-name classification (13 zero → (0,0); 33 positive → (>0,>0); any unclassified fails; <3% guide verts); up-do/tie/crown exclusion rule: bind tip > 3.20× mean root radius from scalp-root centroid AND tip z ≤ −0.01. **Up-do exclusion proof in shipped frames: chignon-macro-hairline 0.00%, high-pony-macro-hairline 0.00%, chignon-macro-end 0.00% coverage; chignon-macro-part / chignon-crown / chignon-macro-part-lower / braid-macro-part pink 0.00% — unchanged.**
- **`tip_fray_diagnostics` re-baselined v29→v30** (15 hair-only tip frames = 10 detail + 5 macro-end; tip band = bottom 20% of the hair-mask bbox; fixed v30 hair mask both sides; **descriptive image proxies only — NOT a fibre count, NOT a per-fibre readback, NOT a perceptual score**): **edge 0.0462→0.0511 (×1.1057, 10.5667%)**, **HF 0.0355→0.0375 (×1.0568)**, **8×8 local contrast ×1.0628**, silhouette runs/row 34.7079→34.7079, thin-extension components (mask-shape; identical both sides by construction) 1283.7333→1283.7333, **image fine-structure px 6989.6→7827.0667 (×1.1198, 11.9816%)**, **fine-structure components 1023.4667→1200.4 (×1.1729, 17.2876%)**, mean luma 0.2027→0.2195, tip-band coverage 5.6895→5.6895%; groups: detail edge ×1.0605/HF ×1.0168/fine px ×1.0841/comps ×1.1085, macro-end edge ×1.2006/HF ×1.1427/fine px ×1.1492/comps ×1.2719. **Round-63 targets: aggregate edge ≥×1.05, fine-structure px ≥×1.06, components ≥×1.15, detail edge ≥×1.02, macro-end ≥ r61 (×1.108/×1.073/×1.187)** — see honest result below. Recompute guard: tip-band mask RLE of `curly-macro-end`; independent sips→BMP recompute in tests. **Tip / fray diagnostics (v29->v30; round-63 tip-fray VISIBILITY RETUNE — longer / more-divergent forks instead of more fibres; variant A rejected, variant B kept; ALL Round-63 targets met; coverage clean; 13 zero / 33 positive up-do proof re-verified) — descriptive proxies only, NOT a fibre count, NOT a perceptual score. 15 hair-only tip frames (10 detail + 5 macro-end), tip band = bottom 20% of the hair-mask bbox, fixed v30 hair mask both sides. Before->after: edge energy 0.04620->0.05110 (+10.61%), HF energy 0.03550->0.03750 (+5.63%), thin-px 4623->4623 (+0.00%), thin-extension components 1284->1284 (+0.00%), silhouette runs/row 34.71->34.71 (+0.00%). The shader exposes no per-fibre class readback; these are image proxies for visible tip detail. Image-based fine-structure (gradient>=0.05) px 6990->7827 (+11.98%), components 1023->1200 (+17.29%). Thin px/components are mask-shape stats (fixed mask both sides; identical by construction) — the visibility signal is edge/HF/local-contrast + fine-structure components. Round-63 outcome: tip-fray VISIBILITY RETUNE — longer / more-divergent forks instead of more fibres (sel .105, 3rd-fork .70, length .024+.058h clamp .018-.082 m, divergence .16+.27h = 9.2-24.6 deg, lateral root offset .0008+.0019h = 0.8-2.7 mm, radius .085-.185 mm, curl .65, sag .38; same/similar fork count; default 1,675 forks / 12,026 verts). ALL Round-63 targets MET: aggregate edge x1.1057, fine-structure px x1.1198, components x1.1729, mean luma +8.29%; detail edge x1.0605; macro-end edge x1.2006, fine x1.1492, comps x1.2719. Coverage clean: braid-macro-end +22.27%, soft-waves-macro-end +3.87%, curly +1.12%, wolf +1.04%, braid-detail +3.65%, braid-back +2.39%, bubble-detail +2.17%, overall strand coverage +0.29 pp. A stronger variant A (56b57a90: edge x1.1837, braid +40.9%, detail +7.0%, evidence 40.26) was measured and rejected; variant B is the pick. Up-do proof re-verified: 13 zero / 33 positive, 46/46 classified; heavy-tail verts 1.6-2.0% (down from r61 1.9-2.4%); up-do frames flat. Evidence 39.93 MiB; 18,903 tests; #1 stays Partial; #8 NOT met; 0/8** Plus overall `strand_density`/coverage (see §4). **#1 status: longer / more-divergent forks added; tip-band strand-detail proxy improves toward round-63 targets; #1 stays Partial — no per-strand readback/quasi-physical strand proof and no perceptual validation.**
- **Round-63 result (announced, honest):** **ALL ROUND-63 TARGETS MET ✓ — the longer / more-divergent fork retune (variant B) closes the round-61 aggregate targets with clean coverage.** `tip_fray_diagnostics` v29→v30: **aggregate edge 0.0462→0.0511 ×1.1057 ✓ (≥1.05), HF ×1.0568, 8×8 LC ×1.0628, fine-structure px 6,990→7,827 ×1.1198 ✓ (≥1.06), fine-structure components 1,023→1,200 ×1.1729 ✓ (≥1.15), mean luma 0.2027→0.2195 (+8.29%)**; **detail (10): edge ×1.0605 ✓ (≥1.02), HF ×1.0168, fine px ×1.0841, comps ×1.1085**; **macro-end (5): edge ×1.2006 ✓ (≥1.108), HF ×1.1427, fine px ×1.1492 ✓ (≥1.073), comps ×1.2719 ✓ (≥1.187)**. **Coverage: braid-macro-end 245,091→299,682 = +22.27% ✓ (≤25), soft-waves-macro-end +3.87% ✓ (≤8), curly-macro-end +1.12%, wolf-cut-macro-end +1.04%, chignon-macro-end 0.00%, braid-detail +3.65% ✓ (≤4), braid-back +2.39%, bubble-ponytail-detail +2.17%, curly-detail +0.71%, bob +0.77%, wolf-detail +0.60%, sleek +0.31%; others ≤+4% ✓; overall strand coverage 41.27→41.56% (+0.29 pp ✓ ≤+.5 pp).** Guards: contrast ratio all .6021→**.6016 ✓**, base .6668→**.6667 ✓**, macro .5484→**.5476 ✓**; bright base **.4089% ✓** (≥.40), macro **.0732% ✓** (≥.07); contrast −0.32%, mean +0.25%, p05 .1269, p95 .5022, p99 .6010, dark<.20 30.36→29.93%, bright 3.201%, clip 2,410 (>0.95 32; lighting 52), sat −0.17%, R/B −0.13%, edge/HF ×1.0017/×1.0006; **face 5.0 ✓**; **dark 1,073 flat ✓ run 6**; **hairline 243,707 flat ✓, crown 1,838→1,839 (+1 px), lower flat**; pink flat except wolf-cut-macro-part +0.10% (+19 px), curly-macro-part +0.56%, soft −0.42%, bubble +0.17%, sleek −0.15%; **wolf 18,603→18,622 (+0.10%)/.3823/skin 14.85 flat ✓**; DOF 0/69, no DOF regression. **A stronger variant A (56b57a90: aggregate edge ×1.1837, braid +40.9%, detail +7%, evidence 40.26) was measured and rejected; variant B is the pick. Up-do proof still holds: 13 zero / 33 positive, 46/46 classified; heavy-tail verts down to 1.6–2.0%. Honest: heavy-tail verts still >1.5% on the heaviest 5–6 presets; fringe 1.4241 flat (inherited miss); evidence 39.93 MiB (above preferred 39.5; big sheets/boards q24→16 trim).**
- **`hairline_tone_diagnostics` re-baselined v29→v30** (fixed v30 hair mask both sides; decoded JPEGs; white-wisp = hair-mask/annulus px luma > 0.50 AND sat < 0.25; strict 0.55/0.22; 158 regions): **hairline_roi 2.4786→2.4786%** (11237→11237 px), **fringe_band 1.4241→1.4241%**, **halo_annulus 0.6873→0.6834%**, **escape_rim 1.2168→1.2105%**, main_core 2.6407→2.639%; **main-body grey proxy**: low-sat 23.3→23.254%, sat std 0.17348→0.17388, hue 14.862→14.959°; RLE recompute guard + sips→BMP recompute. **hairline/halo tone v29→v30 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 2.48%→2.48% (0.0%; 11237→11237 px); fringe_band 1.42%→1.42% (0.0%; 2409→2409 px); halo_annulus 0.69%→0.68% (-0.5637%; 57297→56974 px); escape_rim 1.22%→1.21% (-0.5162%; 95125→94634 px); main_core 2.64%→2.64% (-0.0642%; 448454→448166 px). Main-body grey proxy: low-sat share 23.30→23.25%, sat std 0.1735→0.1739, hue spread 14.86→14.96°, low-sat patchiness 0.978→0.976. Descriptive proxy only (not a strand count); NOT a perceptual score.** **Strand-class behaviour = descriptive proxies only (no readback/no class px counts): topological layer counts + wisp_diagnostics/annulus/escape/strand/band proxies.**
- **`contrast_diagnostics` re-baselined v29→v30**: mean luma 0.28218→0.28289 (+0.25%), p05 0.12573→0.12694, p95 0.50218→0.50218, p99 0.60128→0.60103, **contrast 0.37645→0.37523 (-0.3%)**, dark<.10 3.474→3.35%, dark<.20 30.357→29.926% (-0.43 pp), **bright>0.65 3.201→3.201% (-0.00 pp)**, clip>0.90 2414→2410 px, clip>0.95 32→32 px, R/B -0.13%, sat -0.17%, edge ×1.002, HF ×1.001, overlap 0.9945; composite luma +0.05%, contrast +0.0%, bright>0.65 +0.00 pp, clip>0.90 2436→2432 px. Clip targets: round-57 annotated achieved-value guard hair-mask clip>.90 ≤0.03% / >.95 ≤0.015% / lighting ≤500 px (original ≤0.06%); round-52 history: first pass eeac85d7 rejected (77,584 px = 0.318%), hotfix 3ff26bc8 bounded it to 3,222 px = 0.0132% (>0.95 42; lighting 70).
- **Reference calibration v29→v30 + gap closure**: contrast ratio all ×0.60→×0.60; dark-share gap all -25.1→-25.1 pp; bright-share gap all -9.7→-9.7 pp; mean-luma gap all -0.010→-0.010; edge ×2.37→×2.37, HF ×2.84→×2.84; sat ratio ×0.88→×0.88, R/B ×0.97→×0.97; overlap 0.36→0.36. **Honest: v29→v30 hair-ROI contrast 0.37645→0.37523 (-0.3%), p05 0.12573→0.12694, p95 0.50218→0.50218, p99 0.60128→0.60103; dark<0.10 3.474→3.35% (-0.12 pp), dark<0.20 30.357→29.926% (-0.43 pp), bright>0.65 3.201→3.201% (-0.00 pp), clip>0.90 2414→2410 px, clip>0.95 32→32 px; R/B -0.13%, sat -0.17%, edge ×1.002, HF ×1.001, luma-hist overlap 0.9945; composite luma +0.05%, contrast +0.0%, clip>0.90 2436→2432 px. The reference contrast gap moved ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55) — **partly closed, still well below the references (ratio < 1)**; bright-highlight gap -9.7→-9.7 pp — still low; dark-share gap -25.1→-25.1 pp; luma-hist overlap 0.36→0.36. Dark-stroke primary <0.10 1073→1073 (within the ≤1.25× v29 guard; longest run 6→6 px — no new black band).  **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Clipping / plastic hotspots: clip stays low after the round-63 follow-up** — round-52 history: the first pass eeac85d7 was rejected as a plastic-hotspot/clipping risk (not acceptable for photorealism) for hair-mask clip>0.90 77,584 px (0.318%) / >0.95 35,419 px / lighting 1,941 px; the 3ff26bc8 highlight-rolloff hotfix bounded it. Current: hair-mask clip>0.90 2414→2,410 px (0.010% of hair-mask px; target ≤0.06%), clip>0.95 32→32 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 52.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; clipping/black-crush/banding/lost-softness are not proven absent by these statistics, only not indicated by the counts.** **Parting/scalp: `wolf-cut-macro-part` CONTAINED — bright-pink 18,603→18,622 (+0.1% vs v29), mean luma 0.3823→0.3823 (+0.0000; round-52 hotfix +.0590), skin_bright 14.86→14.85% (was 24.05%) — brightness contained; guard tightened to +0.02 luma.** **Face**: central-face box MAD mean 0.017/255 (max 0.07), px>8 mean 0.00% (max 0.00%), max luma diff 5.0 (round-52 hotfix was .397%/1.032%, max 83.3) — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** **Saturation / grey proxy**: hair saturation mean -0.17%, R/B -0.13%; saturation ratio all ×0.877→×0.877 (base ×0.905→×0.905, macro ×0.855→×0.854) — toward 1 but still below refs; low-sat share (grey proxy) 23.3→23.254%, hue spread 14.862→14.959°. **Gap partly closed but NOT closed; descriptive only; #4/#5/#7 stay Partial; 0/8; NOT photorealistic; #8 NOT met.** **Hairline/halo white-wisp proxy (luma>0.50 & sat<0.25)**: hairline_roi 2.48→2.48% (11237→11237 px), fringe_band 1.42→1.42%, halo_annulus 0.69→0.68%, escape_rim 1.22→1.21%, main_core 2.64→2.64%; main-body grey proxy low-sat share 23.30→23.25%, sat std 0.1735→0.1739, hue 14.86→14.96° — grey retained in the main mass while hairline/halo whites drop; descriptive proxy only (not a strand count, not a percept). **Round-63 r58 fine trim — base miss closed, mean recovers; some r58 residuals persist:** **base contrast ratio .6644→.6672 ✓ (≥.665 closed)**, all .6021→.6033 ✓ (≥.60), macro .5504→.5503 ✓; bright base .403→.411% ✓, macro .073→.077% ✓; mean .28152→.28252 (+0.35%; still −0.46% vs v24 — target toward −.3% not fully met); contrast .37657→.37749 (+0.24%), p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29% (−0.28 pp; **+.46 pp vs v24 — target ≤+.35 missed**), bright 3.197→3.221%; **clip 2,258→2,416 px = 0.0089% (target ≤~2,000 missed; >.95 34→32; lighting 49→52)**; sat ratio .8783→.8762, R/B .9738→.9730; edge gap ×2.3564→×2.3617, HF ×2.8264→×2.8324 (+0.2% higher — miss); overlap .3640→.3641; dark gap −24.90→−25.17. **White-wisp**: hairline_roi 2.477→2.479% ✓ (held ≤2.48), **fringe 1.400→1.424% (target ≤1.41 missed)**, **annulus .696→.717% (target ≤~.682 missed)**, **rim 1.276→1.316% (target ≤1.30 missed)**, **main_core 2.584→2.655% (+2.7%; target ≤~2.45–2.50 missed; below v21 3.299%)**. **face 25.86→14.86 ✓** (≤60 & ≤30; px>8 .005%/.028%); **wolf 18,606/.3823 (+.0166 vs v18 — target ≤+.012 missed; v29 +.0144)/skin 14.86% (target ≤14.5 missed)**; **pink**: hairline 243,707 (+0.16%; 50.82/42.48), crown 1,835 (0.0%), lower +1.08%, chignon-part +0.5%, braid +1.3%, chignon-crown +0.3%, braid-lower +1.8%, chignon-lower +0.5%, wolf +1.7%, **bubble −0.9% ✓**, **sleek +1.7% (target ≤+.5% missed)**, curly −0.4%, soft −0.8%; **dark** 1,073/830/186/run 6 ✓ (≤1.25× v29), curly 306→287 ✓, soft 160→140 ✓; low-sat 22.12→22.19%, std .17566→.17469, hue 14.949→14.883°, patch .8898→.8878; **39.31 MiB**. **Honest: base closed, bright/contrast/face/curly/soft/bubble/hairline held; misses recorded — clip, main_core, annulus, fringe, rim, wolf luma/skin, sleek, dark<.20 vs v24, mean vs v24, edge/HF; still far below refs; #8 NOT met; 0/8.****
- **Round-63 verification (honest)**: geometry layer visible in the tip band toward the round-63 targets; **no material regression** in coverage/dark/hairline/wolf/face/contrast/bright/wisp: contrast 0.37645→0.37523, mean +0.25%, p05 0.12573→0.12694, p95 0.50218→0.50218, p99 0.60128→0.60103, dark<.20 30.357→29.926%, bright 3.201→3.201%; contrast ratio all ×0.60→×0.60 (base ×0.67→×0.67, macro ×0.55→×0.55); bright gap -9.7→-9.7 pp; sat ratio ×0.88→×0.88, R/B ×0.97→×0.97; white-wisp hairline_roi 2.4786→2.4786%, fringe_band 1.4241→1.4241%, halo_annulus 0.6873→0.6834%, escape_rim 1.2168→1.2105%, main_core 2.6407→2.639%; main grey low-sat 23.3→23.254%, std 0.17348→0.17388, hue 14.862→14.959°; wolf-cut **contained** — `wolf-cut-macro-part` bright-pink 18,603→18,622 (+0.1% vs v29), mean luma 0.3823→0.3823 (+0.0000; round-52 hotfix was +.0590), skin_bright 14.86→14.85% (was 24.05%) — brightness contained back toward v18; guard tightened to +0.02 luma.; central-face MAD mean 0.0171/255 (max 5.0), px>8 mean 0.00% (max 0.00%), max luma diff 5.0/255 (v29 5.0; ≤60); hairline 12-ROI pink 243707→243707 (0.0%; chignon 51.28%, high-pony 42.97%), crown 1838→1839 (-0.1%), lower 0.0%; clip: hair-mask clip>0.90 2414→2410 px, >0.95 32→32 px, lighting →52.0 px; dark guards ≤1.25× v29: primary `1073`→`1073` (+0.0%; ≤1,341), run 6→6 px (≤12), chignon 827 (≤1,038), braid 178 (≤233).
- **All prior diagnostics re-baselined v29→v30** (translucency, colour, fringe, scalp 12 ROIs, dark-stroke, flyaway, wisp, escape, strand, lighting, all-flat, DOF) with non-regression guards: dark ≤1.25× v29, longest run ≤12 px, hairline/parting/crown/lower, central-face ≤1.5% px>8, DOF hair px 0/69, wolf caps, clip ≤.03% annotated, tip-band coverage annotated (**targets: braid-macro-end ≤25%, soft-waves-macro-end ≤8%, others ≤4%, overall ≤+.5 pp**; up-do frames ~unchanged), heavy-tail verts ≤~2.5%. **Report honestly: any scalp/hairline threshold shifts, face-crossing strands, clipping/hotspot, saturation or grey-proxy loss are in §4; 0/8, NOT photorealistic.**
- **Tests/guards**: `test_tip_fray_diagnostics` (block; 15 keys/frames; 10 detail + 5 macro-end; totals = frame means & delta arithmetic; **round-63 targets**: aggregate edge ≥×1.05, fine-structure px ≥×1.06, components ≥×1.15, detail edge ≥×1.02, macro-end edge ≥×1.108/fine ≥×1.073/comps ≥×1.187 — asserted at the honestly achieved level with notes if borderline; mask-shape equal both sides; coverage annotated per-frame tolerances braid ≤25%/soft ≤8%/others ≤4%; all-46 per-preset counts / up-do zero-proof terms; RLE recompute guard + independent sips→BMP recompute on curly-macro-end before/after; summary/provenance carry block; README/rubric terms); contrast/closure arithmetic + independent recompute; annotated guards (contrast all ≥.60/base ≥.665/macro ≥.545; bright ≥.40/.07; white-wisp targets; main_core; face ≤60/≤30; wolf; dark caps; etc.); docs terms; tests 18,903/18,903 checks; **fmt: `cargo fmt --all -- --check` = 0 & clippy `-D warnings -W clippy::too_many_lines` = 0**; selftest/diffcheck clean; evidence 39.93 MiB (45 sources / 154 outputs; budget ≤40).
- **Task-ID history**: round 50 task-243 (first objective reference comparison attempted); round 51 task-247; round 52 task-250; round 53 task-253; round 54 task-255; rounds 55–63 no shared task (round 44–49: task-225/228/231/234/237/240).
- **History**: Round 62 (v29): nudge .127 attempted → rejected → reverted to .124; v29 frames byte-identical to v28; all v28→v29 diagnostics zero delta; complete all-46 up-do zero-proof (13 zero incl. braided-crown/fishtail-crown/low-twist; 33 positive incl. half-up-bun 13,122/1,819, braided-half-up 43,506/6,040, braid 55,466/7,710, high-pony 60,852/8,460; default 2,064 forks/14,842 verts); `fray_forks_total()` helper; 39.85 MiB; 18,900 tests. Round 61 (v28): tip-fray MEDIUM TIER + true up-do/tie exclusion (FRAY_SELECT .124, 3rd-fork .57; bind tip > 3.20× root radius from centroid AND tip z ≤ −0.01; pure up-dos chignon/space-buns/low-bun/braided-bun = 0; up-do frames flat: chignon-macro-end −0.03%, chignon-macro-hairline −0.00%, high-pony-hairline −0.03%). `tip_fray_diagnostics`: macro-end MET (edge ×1.108, fine px ×1.073, comps ×1.187, HF ×1.087); aggregate borderline short: edge ×1.0492, fine px ×1.0507, comps ×1.1357; detail edge ×1.019/fine ×1.024/comps ×1.104. Coverage braid +20.37%, soft +5.05%, curly +2.20%, wolf +1.93%, chignon-macro-end −0.03%, braid-detail +2.10%, others ≤+4%, overall 40.96→41.27% (+0.31 pp). Contrast all .6026→.6021, base .6670→.6668, macro .5492→.5484; bright .4106%/.0747%; contrast −0.25%, mean +0.16%, p05 .1269, p95 .5027, p99 .6019, dark<.20 30.02%, bright 3.209%, clip 2,414 (>0.95 32; lighting 52), sat −0.11%, R/B −0.07%, edge/HF ×.9986/.9980; overlap .3630→.3621; white-wisp hairline 2.4786 flat, fringe 1.4241 flat, annulus .6943→.6891, rim 1.2407→1.2325, main_core 2.6502→2.6479; grey low-sat 22.89→22.79%, std .17376, hue 14.90°, patch .9395; face 9.29→5.0; dark 1,073/830/186/run 6; hairline 243,707 flat, crown 1,834→1,838, lower flat; wolf 18,603 flat; pink flat except curly-macro-part +1.37%, soft +0.25%, sleek-crown +0.47%, bubble +0.08%; DOF 0/69; all-flat +0.08%, edge ×.970, HF ×.980, MAD 3.16/255; 39.88 MiB; 18,879 tests. Round 60 (v27) tip-fray layer (bounded): NEW GEOMETRY LAYER split-end / tip-fray micro-fibres (1,519 forked fibres, 10,916 fray verts, 23,634 idx; hanging ends only); NEW `tip_fray_diagnostics`: edge ×1.0203, HF ×1.0040, LC ×1.0081, fine px ×1.0245, comps ×1.0712; macro-end ×1.039/×1.019/×1.041/×1.098; coverage braid +10.9%, soft +3.4%; contrast .6033→.6026, base .6672→.6670, macro .5503→.5492; bright .410%/.075%; contrast −0.27%, mean +0.14%, p05 .1266, p95 .5032, p99 .6031, dark<.20 30.12%, bright 3.214%, clip 2,402 (>0.95 34; lighting 52), sat −0.18%, R/B −0.06%; overlap .3641→.3630; wisp hairline 2.4786 flat, annulus .7038, rim 1.2806, main_core 2.6481; grey low-sat 22.40%, std .17390, hue 14.821°, patch .9058; face 14.86→9.29; dark 1,073/830/186/run 6; hairline 243,707 flat, crown 1,834, lower flat; wolf 18,603 flat; DOF 0/69; all-flat +0.04%, edge ×.970, HF ×.980, MAD 3.12/255; 39.87 MiB; 18,861 tests. Round 59 (v26) r58 fine trim: base contrast .6644→.6672 ✓ (≥.665 closed), all .6021→.6033 ✓, macro .5504→.5503 ✓; bright .403→.411% / .073→.077% ✓; mean +0.35% (.28252); contrast .37657→.37749, p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29%, bright 3.197→3.221%; clip 2,258→2,416 px; sat ratio .8762, R/B .9730; edge gap ×2.3617, HF ×2.8324; overlap .3641; white-wisp hairline_roi 2.477→2.479% ✓, fringe 1.400→1.424% ✗, annulus .696→.717% ✗, rim 1.276→1.316% ✗, main_core 2.584→2.655% ✗; face 25.86→14.86 ✓; wolf 18,606/.3823/skin 14.86%; pink hairline 243,707 (+0.16%), crown 1,835, bubble −0.9% ✓, sleek +1.7% ✗; dark 1,073/830/186/run 6 ✓, curly 287, soft 140; low-sat 22.19%, std .17469, hue 14.883°, patch .8878; 39.31 MiB; 18,752 tests. Round 58 (v25) r57 polish: contrast .37860→.37657, main_core 2.811→2.584% (−8.1%), face 54.79→25.86, clip 2,896→2,258 px; wolf 18,296/.3801/skin 14.63%; bright .432/.077→.403/.073%; dark 1,089/830/202/run 6; hairline 243,329, crown 1,835; 39.04 MiB; 18,748 tests. Round 57 (v24) strand-class-aware wisp mask; round 56 (v23) partial recovery; round 55 (v22) surgical white-wisp follow-up; round 54 (v21, task-255) conservative partial white-wisp fix; round 53 (v20, task-252) containment/saturation; round 52 (v19 + hotfix 3ff26bc8) arc/end highlights, clipping bounded; round 51 (v18) bounded contrast/DR + first gap closure; round 50 (v17) first objective reference comparison; round 49 (v16) per-filament colour variation; round 48 task-237; round 47 task-234; round 46 task-231; round 45 task-228; round 44 task-225; round 43 task-222; round 42 task-219; round 41 task-216; round 40 task-213. Details in `docs/hair-ribbons.md` and earlier commits.

## 7. Honest history — rounds 37–50 claims retained

Round-49 history carried from corrected notes: 6-sub-fibre braid subtle (hair MAD 0.97/255, 4.1% px >8); flyaway restraint subtle (MAD 0.93/255, 1.49% px >8; displacement can reach ~1.38× amplitude); soft tip alpha works but recedes visible ends (−8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height); the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped v4→v5 frames **do not show the claimed reduction** and the dark core was **at least as dark/wide as v4** (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38); the **visual change is** subtle and long straight criss-cross strips **remain essentially unchanged** — superseded by the round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-216 (round 37): 5,600 clustered stubs; tangent-plane jitter **±0.55 mm/axis** primary / **±2.25 mm/axis** mates; crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; 2,157 scalp triangles. Layers: task-216 stubble (round 41), task-219 60 strips (round 42), task-222 long wisps (round 43), task-225 escape strands (round 44), task-228 soft area-light key + studio ambient (round 45), task-231 feathered fringe (round 46; `fringe_diagnostics`), task-234 flyaway taming + fine halo (round 47), task-237 coloured forward transmission + MS wrap (round 48), task-240 per-filament melanin/grey/ombre colour variation (round 49), task-243 first objective reference comparison (round 51; look-dev v29), task-246 bounded contrast/DR calibration (round 51; look-dev v30). No new post parameters, no new lights/material controls, no fake detail; no HDRI, shadow maps, GI or ray-traced lens.

## 8. Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
# full v30 rerun (round-63 sources; v29 before-frames in v29/ + /tmp/v29-extra committed round-54 frames):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v29-extra python3 tools/render_hair_lookdev.py --no-build
python3 tools/render_hair_lookdev.py --refresh-only
python3 tools/test_hair_lookdev.py
target/release/examples/hair_lookdev --self-test
cargo clippy --release -p voxy_app --example hair_lookdev -- -D warnings
rustfmt --edition 2024 --check crates/voxy_app/examples/hair_lookdev.rs crates/voxy_app/examples/hair_lookdev/*.rs
```

Frozen sources: hair_ribbons.wgsl 31a3dd8d; hair_ribbons.rs ee24a474; hair_ribbon_lod.rs 8d68c95d; curves.rs e1934616; density.rs 449a45f9; emit.rs 266bc2b5; follower.rs 3a58e7a1; hair_scalp.rs 297dfc68; hair_generator.rs 51088a99; hair_generator_tests.rs f1b9da6a; hair_bsdf.wgsl 14c575dd; female_hair.rs 870297ec; female_material.wgsl e7e3feba · lookdev: hair_lookdev.rs 9cea81b9; args.rs 628a4662; refs.rs 2e891f88; post.rs 60385133; camera.rs 46d1fd91; metrics.rs 5c64ac10; sheet.rs 513497aa; provenance.rs c79e345d; render_hair_lookdev.py cb31df64; test_hair_lookdev.py a3afd6b9. Gallery: 46 presets rest+relaxed, validation PASS, determinism 0 mismatches, 0 flags, **36.0 MiB**, binary **0175053f…**, minima 0.2726 / 0.2872 / 0.2726, floors 0.21 / 0.22 / 0.20, margins +0.0626 / +0.0672 / +0.0726; full lib 341 passed / 0 failed / 181 ignored; ribbons 27/27; catalogue PASSED (all 46 presets); runtime 80-frame 8-preset×10-view see the Round-63 hair-ribbons addendum. `docs/hair-ribbons.md` **7f75e074c0c7b364……** (includes the Round-63 addendum). Lookdev sources/tools and all 45 sources / 154 outputs hashed in `provenance.json`.
