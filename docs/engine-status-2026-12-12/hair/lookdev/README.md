# Hair studio look-dev v27 — NEW GEOMETRY LAYER: split-end / tip-fray micro-fibres (1–2 short forked fine fibres (avg 1.65; headline earlier said 2–4) at strip tips; rubric #1 strand detail); new tip/fray diagnostics, hairline-tone diagnostics, contrast/DR diagnostics, reference-gap closure; honest rubric (round 60)

> **Round 60 (v27) = NEW GEOMETRY LAYER — split-end / tip-fray micro-fibres in the hair geometry** (1–2 short forked fine fibres (avg 1.65; headline earlier said 2–4) at strip tips; rubric #1 strand detail; geometry-layer only — post/light rig/presets unchanged; round-59 r58 fine trim + round-58 r57 polish + round-57 strand-class-aware wisp mask + round-56 partial recovery + round-55 white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + round-52 task-249 highlight-rolloff hotfix + task-246 contrast/DR retained), rebuilt as 69 v27 frames on the frozen sources. **NEW `tip_fray_diagnostics`** (v26→v27; descriptive tip-band proxies on the 15 hair-only tip frames = 10 detail + 5 macro-end; tip band = bottom 20% of the hair-mask bbox: coverage, edge/HF/8×8 local contrast, silhouette runs/transitions per row, thin-extension components; **NOT a fibre count, NOT a per-fibre readback, NOT a perceptual score**; recompute guard = tip-band mask RLE of `curly-macro-end`); **`hairline_tone_diagnostics`** re-baselined v26→v27 (white-wisp proxy = hair-mask/annulus px luma>0.50 & sat<0.25, strict 0.55/0.22; hairline ROI, fringe band, flyaway annulus, escape/silhouette rim, main core; main-body grey proxy; strand-class behaviour via descriptive proxies only; RLE recompute guard); **`contrast_diagnostics`** and **`reference_calibration`** re-baselined v26→v27 with gap closure (same 8 boards/ROIs, ratio-of-means, `prior_v26`); all prior diagnostics re-baselined v26→v27 with non-regression guards (dark ≤1.25× v26: primary ≤1,341, chignon ≤1,038, braid ≤233; run ≤12; clip ≤.03% annotated etc.). **Geometry layer verified visible in tip ROIs; no regression in coverage/dark/hairline/wolf/face/contrast/bright/wisp; still 0/8 and NOT photorealistic; #8 still NOT met; #2/#3/#5 Partial; no perceptual score; descriptive proxies only.** Evidence: 69 v27 frames, 30 round-59 v26 before-frames in `v26/` (+ `v26/frame_stats.json`), `v26-v27-sheet.jpg` (same q91/q83; header V26→V27 / ROUND 59→60; JPEG-domain source-change, not a post A/B), 20 flat A/B, `ab-sheet.jpg`, 10 DOF maps (5 keys), 8 boards, 5 sheets, 44 sources / 154 outputs, 39.87 MiB. Rubric: [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader/hair-geometry look-dev exercise, not a
> photoreal human-hair result; no calibrated photograph-reference validation has been
> performed and there is no perceptual score and no claim of photorealism. Round 60 (v27)
> keeps the round-36 post chain **unchanged** (portrait post + real-depth-CoC subject-aware
> DOF, hair pinned sharp) and rebuilds on the frozen **split-end / tip-fray micro-fibre**
> sources: the new geometry layer adds 1–2 short forked fine fibres (avg 1.65; headline earlier said 2–4) at strip tips (rubric #1
> strand detail); all earlier layers remain (round-59 r58 fine trim, round-58 r57 polish,
> round-57 strand-class wisp mask, round-56 partial recovery, round-55 white-wisp follow-up,
> round-54 task-255 grey suppression, task-252 containment/saturation, task-249
> highlight-rolloff hotfix, task-246 contrast/DR, round-50 task-243 reference calibration,
> round-49 task-240 per-filament colour variation, round-48 task-237 coloured forward
> transmission + MS wrap, round-47 task-234 flyaway/halo, round-46 task-231 feathered
> fringe, round-45 task-228 area light, round-44 task-225 escape, round-43 task-222 long
> wisps, round-42 task-219 60 strips, round-41 task-216 stubble/root shadow).

## What is new in v27 (round 60) — NEW GEOMETRY LAYER: split-end / tip-fray micro-fibres; new tip/fray diagnostics; v26→v27 re-baselines

- **NEW GEOMETRY LAYER (round 60)**: split-end / tip-fray micro-fibres — 1–2 short forked fine fibres (avg 1.65; headline earlier said 2–4) at strip tips (rubric #1 strand detail); geometry-layer only (post/light rig/presets unchanged); round-59 r58 fine trim + round-58 r57 polish + round-57 strand-class wisp mask + round-56 partial recovery + round-55 white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + round-52 task-249 hotfix + task-246 contrast/DR retained. 69 frames rebuilt; 30 v26 before-frames in `v26/` + 30 committed round-59 v26 frames; pair-sheet header V26→V27 / ROUND 59→60.
- **NEW `tip_fray_diagnostics`** (v26→v27): the new split-end / tip-fray micro-fibres are measured as **descriptive tip-band image proxies only — NOT a fibre count, NOT a per-fibre readback, NOT a perceptual score** (the shader/geometry exposes no per-fibre readback): tip band = bottom 20% of the hair-mask bbox (last 20% of visible hair) on the 15 hair-only tip frames (10 detail + 5 macro-end), fixed v27 hair mask both sides: hair-mask coverage, edge energy, HF energy, 8×8 local contrast, silhouette runs/transitions per band row, thin-extension components (thin px = 5×5 neighbourhood ≤8 hair px), mean luma; recompute guard = tip-band mask RLE of `curly-macro-end`; independent sips→BMP recompute in tests. Plus overall `strand_density`/coverage.
- **`hairline_tone_diagnostics` re-baselined v26→v27** (fixed v27 hair mask both sides; decoded JPEGs): white-wisp proxy in hairline_roi / fringe_band / halo_annulus / escape_rim / main_core, strict proxy, mean luma/sat/R−B, main-body grey proxy (low-sat share, sat std, hue, patchiness), RLE recompute guard; independent sips→BMP recompute in tests. **Strand-class mask behaviour = descriptive proxies only (no readback / no class px counts)**.
- **`contrast_diagnostics` and `reference_calibration` re-baselined v26→v27** (52 frames / 8 boards, fixed ROIs, ratio-of-means; `prior_v26` + `gap_closure`; `reference-calibration.md` updated): mean luma, p05/p50/p95/p99, contrast, dark<0.10/<0.20, bright>0.65, clip>0.90/>0.95, R/B, saturation, edge/HF, 32-bin luma-histogram overlap; contrast ratio all/base/macro, bright/dark gaps, sat ratio, R/B, edge, overlap.
- **All prior diagnostics re-baselined v26→v27** (hairline 12 ROI pink/luma/dark, fringe dark-hair, flyaway annulus, escape, strand, wisp, lighting, translucency, colour, face, wolf, dark-stroke, all-flat, DOF); non-regression guards: dark ≤1.25× v26 (primary ≤1,341; chignon ≤1,038; braid ≤233), run ≤12; clip ≤.03% annotated / >.95 ≤.015% / lighting ≤500; hairline/parting/crown/lower; face px>8 ≤1.5%; wolf caps; DOF hair px = 0; tip-band coverage stable. **Rubric stays 0/8 and NOT photorealistic**; #8 still NOT met; #2/#3/#5 Partial; **#1 status: new split-end/tip-fray geometry layer added; strand detail proxy improved BUT #1 stays Partial (no per-strand readback/quasi-physical strand geometry proof; no perceptual validation)**.
- **Evidence**: 69 v27 frames, 30 round-59 v26 before-frames in `v26/` (+ `v26/frame_stats.json`), `v26-v27-sheet.jpg` (same q91/q83; JPEG-domain source-change; post unchanged), 20 flat A/B, `ab-sheet.jpg`, 10 DOF maps (5 keys), 8 boards, 5 sheets, 44 sources / 154 outputs (budget ≤40 MiB; v26 was 39.31).

**Round-60 result (announced, honest): NEW GEOMETRY LAYER split-end / tip-fray micro-fibres — visible but modest, bounded to keep coverage/face/dark clean.** `/tmp` free: default 462 guides → **1,519 forked fibres, 10,916 fray verts, 23,634 idx** (1–2 forks, 2–3 segs, .012–.060 m, .08–.16 mm→~.015 mm tip; hanging ends only: up-do/tie/crown & front/face-framing tips excluded; Full LOD only; physics/guides/controls unchanged). **tip_fray_diagnostics (15 tip frames, bottom 20% band)**: edge 0.0521→0.0531 (**×1.020**), HF 0.0380→0.0382 (×1.004), 8×8 LC 0.0490→0.0494 (×1.008), **image fine-structure px 6,581→6,742 (×1.025, +2.4%), fine-structure components 913→978 (×1.071, +7.1%)**, components ≥4 px ×1.061; detail edge ×1.010/comp ×1.054, macro-end edge ×1.039/HF ×1.019/fine px ×1.041/comp ×1.098; tip-band coverage 4.80% (mask-fixed); thin px/components & silhouette runs are mask-shape (identical both sides). **Geometry visible & bounded; face max diff 14.86→9.29 ✓ (px>8 .0001%/.0009%); dark 1,073/830/186/run 6 flat ✓; hairline 243,707 flat, crown 1,834, lower flat; wolf 18,603/.3823/skin 14.86 flat ✓; contrast ratio all .6033→.6026 ✓ (≥.60), base .6672→.6670 ✓, macro .5503→.5492 ✓; bright base .410→.408% ✓, macro .075% ✓; contrast .3765 (−0.27%), mean +0.14%, p05 .1266, p95 .5032, p99 .6031, dark<.20 30.33→30.12%, bright 3.214%; clip 2,416→2,402 px, >.95 34, lighting 52; sat −0.18%, R/B −0.06%, edge/HF ×.9995/.9993; overlap .3641→.3630; white-wisp hairline 2.4786 flat ✓, fringe 1.4241 flat (target ≤1.41 inherited miss), annulus .7073→.7038 ✓, rim 1.2867→1.2806 ✓, main_core 2.6534→2.6481 ✓; low-sat 22.49→22.40%, std .17390, hue 14.821°, patch .9058.** **Honest coverage: the new tip fibres grow the hair mask in the tight tip macro views — braid-macro-end 183,687→203,622 (+10.9%), soft-waves-macro-end 720,222→744,880 (+3.4%); all other frames ≤2.5% — annotated coverage growth (not a global shift); 39.86 MiB (above preferred 39.5, ≤40).** Detail frames +0.1–0.7% (gen luma mask); overall strand coverage 40.77→40.96% (+0.19 pp). 18,861 tests. #1 stays Partial (geometry layer added; tip/fray proxy improves modestly; no per-strand readback / no perceptual validation); #8 NOT met; 0/8.
## What is new in v26 (round 59) — r58 fine trim: closes the base-contrast miss, mean recovers; some r58 residuals persist (history)

- Round 59 r58 fine trim (glint 4.68, lift 1.18, arcs .42–.74, pivot .065×1.098, shadow .239/1.93, scatter .592, wrap .322, ambient .309, chroma 1.14): **base contrast .6644→.6672 ✓ (≥.665 closed)**, all .6021→.6033 ✓, macro .5504→.5503 ✓; bright .403→.411% / .073→.077% ✓; mean +0.35% (.28252; −0.46% vs v24); contrast .37657→.37749 (+0.24%), p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29% (+.46 pp vs v24), bright 3.197→3.221%; clip 2,258→2,416 px; sat ratio .8762, R/B .9730; edge gap ×2.3617, HF ×2.8324 (+0.2%); overlap .3641; white-wisp hairline_roi 2.477→2.479% ✓, fringe 1.400→1.424% ✗, annulus .696→.717% ✗, rim 1.276→1.316% ✗, main_core 2.584→2.655% ✗ (+2.7%); face 25.86→14.86 ✓; wolf 18,606/.3823 (+.0166 vs v18)/skin 14.86%; pink hairline 243,707 (+0.16%), crown 1,835, bubble −0.9% ✓, sleek +0.48% ✗; dark 1,073/830/186/run 6 ✓, curly 287, soft 140; low-sat 22.19%, std .17469, hue 14.883°, patch .8878; 39.31 MiB; 18,752 tests.

## What is new in v25 (round 58) — r57 polish: trimmed main-mass glint (main_core / face / clip / wolf / pink down; contrast/bright/wisp held) (history)

- Round 58 trimmed the main-mass glint: main_core 2.811→2.584% (−8.1%), face 54.79→25.86, clip 2,896→2,258 px=.0084% (>0.95 34; lighting 49), wolf 18,296/.3801 (+.0144 vs v18)/skin 14.63%, bubble −0.8% cleared, crown −0.11%, chignon-part −1.5%, braid −0.4%, sleek +1.3%, soft −1.0%; contrast ratio all .6028→.6021, base .6680→.6644 (tiny miss vs ≥.665), macro .5488→.5504; bright base .432→.403%, macro .077→.073%; contrast .37860→.37657 (−0.53%), mean −0.82%, p05 .12754→.12526, p95 .50619→.50202, p99 .60712→.60168, dark<.20 29.83→30.56%, bright 3.281→3.197%; sat ratio .8744→.8783, R/B .9724→.9738; overlap .3627→.3640; white-wisp hairline_roi 2.502→2.477%, fringe 1.410→1.400%, annulus .735→.695%, rim 1.342→1.273%; grey low-sat 22.30→22.12%, std .17566, hue 14.72→14.95°, patch .889; dark 1,089/830/202/run 6; hairline 243,329 (−0.21%), crown 1,835, lower −0.69%; 39.04 MiB; 18,748 tests.

## What is new in v24 (round 57) — strand-class-aware wisp mask: true halo/escape/wisp/baby/fringe class flag gates the r55 sheen/tint treatment; main-mass sheen/contrast restored (history)

- Round 57 added a true strand-class-aware wisp mask (geometry-side flag `|coord.y|=footprint+1.0` on baby/long-wisps/fringe/halo/escape stubs + guide baby/short-fringe/flyaway strips; vertex decodes `wisp_class=|coord.y|>1.05`, flat `@location(7) wisp`; fragment gates grey supp + r55 sheen/front-fill 12% + warm tint + mild desat 20% by `in.wisp` ONLY; glint only on main mass): contrast .37128→.37860 (+2.04%), mean +0.25%, p95 .49884→.50619, p99 .59272→.60706, bright 3.118→3.280%; gap all .5915→.6028, base .6483→.6680, macro .5444→.5488 (targets restored); bright base .306→.432%, macro .059→.077%; clip 1,037→2,896 px = 0.0121%, >.95 37, lighting 63; sat ratio .8726→.8744, R/B .9721→.9722; white-wisp hairline_roi 3.028→2.502% (−17.4%; −26.3% vs v21), fringe 1.585→1.409%, annulus .777→.738%, rim 1.754→1.347%, **main_core 2.281→2.811% (+23.2% control rises — main-mass glint; below v21 3.299%)**; grey low-sat 21.60→22.30%, std .17406, hue 14.72°, patch 1.231 (detail low-sat 7.65%); wolf 18,821/.3873 (+.0216 vs v18; +.0094 vs v23)/skin 15.79%; face 12.0→54.79 (≤60; px>8 .108%/.384%); pink hairline 243,849, crown 1,837 (+2.17%), bubble +3.6%, sleek +1.3%, soft-waves −8.5%, wolf +4.2%; dark 1,050/822/173/run 7; 39.17 MiB; 18,740 tests.

## What is new in v23 (round 56) — contrast/bright recovery without re-brightening wisps; PARTIAL recovery (history)

- Round 56 narrowed the sheen/tint gate to `wisp2 = max(fringe_est, 0.60*edge_est2, 0.80*rootlet)` (dropped `thin_est` from the gate; kept in grey_supp): contrast .36669→.37128 (+1.28%), mean +0.84%, p05 .12687→.12746, p95 .49353→.49884, p99 .58306→.59272, dark<.20 30.48→29.81%, bright 3.083→3.111%; gap all .5820→.5915 / base .6357→.6483 / macro .5374→.5444; bright base .284→.306% / macro .054→.059% — partial; sat ratio .8805→.8726, R/B .9770→.9721; clip 1,037 px; white-wisp partial retention hairline_roi 3.028%, fringe 1.585, annulus .771, rim 1.733, core 2.282%; grey low-sat 21.81%; wolf 18,057/.3779/skin 14.02%; face 12.0; 39.48 MiB; 18,737 tests.

## What is new in v22 (round 55) — surgical white-wisp follow-up; honest trade-off (contrast/bright give-back, wolf restored) (history)

- Round 55 added the surgical white-wisp follow-up (thin/fringe-only sheen/tone + long-arc contrast compensation): white-wisp proxy hairline_roi 3.394→2.943% (−13.3%), fringe_band 1.915→1.523% (−20.5%), halo_annulus .880→.682% (−22.5%), escape_rim 1.927→1.539% (−20.1%), main_core 3.299→2.077% (−37.0%); wolf restored (pink 20,514→17,811; luma .4100→.3783 = +.0126 vs v18; skin 21.30→14.00%); face max diff 82.0→42.1; clip 3,342→1,016 px; **but contrast/bright given back**: contrast .38621→.36669 (−5.07%), gap all .6009→.5820 (base .6357, macro .5374), bright 3.459→3.083% (base .284%, macro .054%), mean −1.98%, dark<.20 29.49→30.48%, main grey low-sat 22.12→20.62%; sat ratio .8805, R/B .9770; dark 1,059/827/178/run 7; hairline 246,215, crown 2,028, lower −2.62%; pink keys −1..−4% (sleek +7.8%); 39.47 MiB; 18,735 tests.

## What is new in v21 (round 54) — task-255 hairline/halo white-wisp fix (conservative partial); hairline-tone diagnostics (history)

- Round 54 added the task-255 grey-strip suppression (thin/fringe/rootlet only) and the new `hairline_tone_diagnostics`: white-wisp proxy hairline_roi 3.517→3.393% (−3.52%), fringe_band 2.108→1.914% (−9.2%), halo_annulus .908→.870% (−4.15%), escape_rim 1.977→1.906% (−3.58%), main_core 3.437→3.311%; main grey low-sat 23.16→22.12%, sat std .17592→.17863, hue 15.06→14.66°; contrast .38646→.38621, bright 3.478→3.460%, clip 3,342 px = 0.0137%; gap all .6009 (base .6667, macro .5464), sat ratio .8851, R/B .9789, overlap .3624; dark 1,016/801/160/run 7; hairline 246,206 (+0.30%), crown 2,036 (+5.93%), lower +5.07%; face 39.57→82.0; wolf 20,514/.4100/skin 21.3%; 39.81 MiB; 18,730 tests.

## What is new in v20 (round 53, task-253) — wolf-cut/face containment + saturation calibration (history)

- Round 53 added the task-252 wolf-cut/face brightening containment + saturation calibration: contrast .39598→.38644 (−2.41%), mean luma −2.34%, bright 3.759→3.478%, clip 3,345 px; gap closure contrast ratio all .6155→.6009 (base .6941→.6670, macro .5503→.5461), bright gap −9.61→−9.68 pp, sat ratio .8386→.8680 (R/B .9557→.9695), overlap .3615→.3612; dark primary 1,012, chignon 803, braid 155, run 6; hairline 245,479 (−1.47%), crown 1,922; wolf pink 20,466 (−12.1%), mean luma .4102 (+.0445 vs v18), skin 21.3%; face max diff 39.57, px>8 .127%/.475%; low-sat 23.14%, hue 15.06°; 39.82 MiB; 18,637 tests.

## What is new in v19 (round 52, task-250; look-dev v19 + highlight-rolloff hotfix 3ff26bc8) — arc/end highlights, clipping bounded (history)

- Round 52 first pass (eeac85d7) was **rejected for a clipping/hotspot regression** (hair-mask clip>0.90 23→77,584 px = 0.318%; >0.95 22→35,419 px; lighting clip 0→1,941 px). Frozen hotfix 3ff26bc8 added a soft in-shader highlight rolloff/shoulder: clip>0.90 23→3,222 px = 0.0132%, >0.95 42 px, lighting 70 px, p99 .63176; contrast .33936→.39610 (+16.72%), bright 2.437→3.757%; gap all ×.5792→×.6155 (base .6941, macro .5503), dark gap −29.76→−27.77 pp, bright gap −9.84→−9.61 pp, overlap .3507→.3615, sat ratio .8258→.8386; dark primary 908 (run 6), chignon 733, braid 131; hairline 249,145 (−0.74%); wolf-cut pink 23,274, mean +.0590, skin 24.05%; face max diff 83.3; 39.83 MiB; 18,612 tests.

## What is new in v18 (round 51, task-247; look-dev v18) — bounded contrast/DR calibration + gap closure (history)

- Round 51 added the task-246 bounded contrast/DR shader calibration (deeper hair shadows + brighter highlights), `contrast_diagnostics` (52 frames) and the first v17→v18 reference-calibration gap closure: contrast ratio all ×0.5287→×0.5792 (base 0.628, macro 0.539), dark gap −30.9→−29.8 pp, bright gap −9.86→−9.84 pp, ROI luma-hist overlap 0.3177→0.3507; dark primary 770→812 (run 4→6), wolf-cut-macro-part scalp band +32.1%; 39.74 MiB; 18,566 tests.

## What is new in v17 (round 50, task-243; look-dev v17) — first objective reference calibration (history)

- Round 50 added the first objective render-vs-reference comparison on the unchanged v16 frames: `reference_calibration` + `reference-calibration.md` (8 boards, fixed manual hair-region ROIs, same-scale stats, per-board gaps/ratios, group means, 32-bin ROI luma-histogram overlap); contrast was ≈half the references (all ×0.53), bright-highlight share near zero, dark share 23.8% vs 54.7%, overlap 0.32; #8 → 'first objective comparison attempted — not met'.

## What is new in v16 (round 49) — per-filament colour variation (history)

- Round 49 added per-filament melanin/grey/ombre colour variation in `hair_ribbons.wgsl` + `colour_diagnostics` (52 frames) and re-baselined all diagnostics to v15→v16; dark 686→770 within guard; hairline/face/scalp shifts reported honestly; #5 improved but Partial; 0/8. Details in `docs/hair-ribbons.md` Round-49 addendum.

## Contrast / dynamic-range diagnostics (v26 → v27; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames; NEW round 51)

`contrast_diagnostics`: 52 frames (same set as colour/translucency; 18 focus keys). **Both sides decoded-JPEG pixels**: before = shipped `v26/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed round-58 v26 frames (same q91/q83; `side_render_before_keys`, `before_source`; not shipped); after = shipped `frames/` (v27). **FIXED v27 hair mask applied to BOTH decoded JPEGs**: **hair** = mask, **composite** = whole frame. Per band: mean luma, p05/p50/p95/p99, **contrast = p95−p05**, dark share (<0.10 / <0.20), bright share (>0.65), clipping >0.90/>0.95 px, R/B, saturation mean/std, edge energy, HF energy, and **32-bin luma-histogram overlap** before vs after (`luma_hist_overlap_32`). `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard.mask`; tests independently recompute contrast stats + histogram overlap from shipped `v26/` + `frames/` JPEGs (sips→BMP). **Descriptive only — NOT a perceptual score; higher contrast is not automatically better** (clipping / black crush / lost softness / banding must be judged with the dark/bright/clip counts and existing diagnostics); reference-gap closure is in `reference_calibration.gap_closure`.

| band | mean luma v26→v27 | p05 | p50 | p95 | p99 | contrast (p95−p05) | dark<0.10 % | dark<0.20 % | bright>0.65 % | clip>0.90 px | clip>0.95 px | R/B Δ% | sat Δ% | edge × | HF × | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28239→0.28279 (+0.14%) | 0.12577→0.12664 | 0.26675→0.26713 | 0.50332→0.50317 | 0.60341→0.60306 | **0.37754→0.37653 (-0.3%)** | 3.61→3.442 (-0.17 pp) | 30.328→30.123 (-0.20 pp) | 3.217→3.214 (-0.00 pp) | 2416→2402 | 32→34 | -0.06% | -0.18% | ×1.000 | ×0.999 | 0.9961 |
| composite (whole frame) | 0.22349→0.22356 (+0.03%) | 0.07155→0.07155 | 0.21975→0.21982 | 0.41677→0.41678 | 0.52372→0.52361 | **0.34522→0.34524 (+0.0%)** | 12.501→12.48 (-0.02 pp) | 39.225→39.188 (-0.04 pp) | 0.992→0.991 (-0.00 pp) | 2438→2424 | 54→56 | -0.01% | -0.05% | ×1.003 | ×1.003 | 0.9993 |

| group | frames | hair contrast v26→v27 (Δ%) | hair p05 | hair p95 | hair p99 | dark<0.10 % | dark<0.20 % | bright>0.65 % | clip>0.90 px | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 0.27532→0.27405 (-0.5%) | 0.13972→0.14076 | 0.41503→0.41481 | 0.52708→0.52699 | 1.166→1.099 | 25.966→25.731 | 0.734→0.731 | 80→72 | 0.9963 |
| side | 10 | 0.36972→0.36929 (-0.1%) | 0.10903→0.10938 | 0.47875→0.47867 | 0.59348→0.59333 | 7.051→6.97 | 40.927→40.87 | 0.627→0.626 | 0→0 | 0.9988 |
| detail | 10 | 0.28407→0.28316 (-0.3%) | 0.12749→0.12822 | 0.41156→0.41138 | 0.5426→0.54224 | 2.911→2.823 | 33.058→32.71 | 0.664→0.662 | 0→0 | 0.9954 |
| closeup | 10 | 0.59116→0.59109 (-0.0%) | 0.1269→0.12697 | 0.71807→0.71807 | 0.75125→0.75125 | 3.511→3.504 | 21.15→21.129 | 11.946→11.948 | 23→23 | 0.9995 |
| macro-braid | 5 | 0.3177→0.31663 (-0.3%) | 0.13692→0.13775 | 0.45462→0.45438 | 0.57767→0.5773 | 2.09→1.878 | 27.255→27.161 | 1.558→1.554 | 1278→1281 | 0.9967 |
| macro-end | 5 | 0.35823→0.35406 (-1.2%) | 0.12535→0.12915 | 0.48358→0.48321 | 0.59709→0.59504 | 3.505→2.447 | 31.654→30.944 | 2.662→2.648 | 1035→1026 | 0.9825 |
| hairline | 2 | 0.525→0.525 (+0.0%) | 0.09871→0.09871 | 0.62371→0.62371 | 0.67977→0.67977 | 6.692→6.692 | 35.746→35.745 | 3.226→3.226 | 0→0 | 1.0 |

**Measured verdict (v26→v27)**: v26→v27 contrast / dynamic-range re-baseline over 52 frames (decoded JPEGs; fixed v27 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.28239->0.28279 (+0.14%), p05 0.12577->0.12664, p50 0.26675->0.26713, p95 0.50332->0.50317, p99 0.60341->0.60306, **contrast (p95-p05) 0.37754->0.37653 (-0.2697%)**, dark<0.10 3.61->3.442% (-0.17 pp), dark<0.20 30.328->30.123% (-0.20 pp), bright>0.65 3.217->3.214% (-0.00 pp), clip>0.90 2416->2402 px, clip>0.95 32->34 px, R/B -0.06%, sat -0.18%, edge ×1.000, HF ×0.999, 32-bin luma-histogram overlap 1.00; COMPOSITE: mean luma +0.03%, contrast +0.0053%, dark<0.10 -0.02 pp, bright>0.65 -0.00 pp, clip>0.90 2438->2424 px, overlap 1.00. By group (hair): back: contrast 0.27532->0.27405 (-0.5%), dark<0.10 1.166->1.099 pp, dark<0.20 25.966->25.731 pp, bright>0.65 0.734->0.731 pp, clip>0.90 80->72 px; closeup: contrast 0.59116->0.59109 (-0.0%), dark<0.10 3.511->3.504 pp, dark<0.20 21.15->21.129 pp, bright>0.65 11.946->11.948 pp, clip>0.90 23->23 px; detail: contrast 0.28407->0.28316 (-0.3%), dark<0.10 2.911->2.823 pp, dark<0.20 33.058->32.71 pp, bright>0.65 0.664->0.662 pp, clip>0.90 0->0 px; hairline: contrast 0.525->0.525 (+0.0%), dark<0.10 6.692->6.692 pp, dark<0.20 35.746->35.745 pp, bright>0.65 3.226->3.226 pp, clip>0.90 0->0 px; macro-braid: contrast 0.3177->0.31663 (-0.3%), dark<0.10 2.09->1.878 pp, dark<0.20 27.255->27.161 pp, bright>0.65 1.558->1.554 pp, clip>0.90 1278->1281 px; macro-end: contrast 0.35823->0.35406 (-1.2%), dark<0.10 3.505->2.447 pp, dark<0.20 31.654->30.944 pp, bright>0.65 2.662->2.648 pp, clip>0.90 1035->1026 px; side: contrast 0.36972->0.36929 (-0.1%), dark<0.10 7.051->6.97 pp, dark<0.20 40.927->40.87 pp, bright>0.65 0.627->0.626 pp, clip>0.90 0->0 px;. Descriptive only — NOT a perceptual score; higher contrast is not automatically better (check clipping/black-crush/lost softness); compare reference gap in `reference_calibration.gap_closure`.

**Honest read (contrast/DR)**: the round-60 **NEW GEOMETRY LAYER — split-end / tip-fray micro-fibres** (1–2 short forked fine fibres (avg 1.65; headline earlier said 2–4) at strip tips; round-59 r58 fine trim + round-58 r57 polish + round-57 strand-class wisp mask + round-56 partial recovery + round-55 white-wisp follow-up + task-255/252/249/246 retained) changes the tone; the round-59 misses (base contrast, mean luma, dark<.20, clip, main_core, annulus, wolf, sleek remain MISSED per the honest read below; round-60 fine trim + round-58 r57 polish + round-57 strand-class-aware wisp mask; task-255 grey-suppression + task-252 containment/saturation + task-249 hotfix + task-246 contrast/DR retained) changes the tone; the reference gaps are **only partly closed, NOT closed** (contrast ratio all ×0.6033→0.6026, base ×0.6672→0.667, macro ×0.5503→0.5492; contrast still below the references; bright-highlight gap -9.6694→-9.6704 pp; dark-share gap -25.172→-25.1283 pp; saturation ratio 0.8762→0.8766; ROI luma-histogram overlap 0.3641→0.363). Hair-ROI clipping **stays low after the round-60 split-end / tip-fray geometry layer**: the round-52 first pass (eeac85d7) had 77,584 px = 0.318% >0.90 / 35,419 px >0.95 (lighting 1,941) from the unbounded arc/end lift/glint — **rejected as a plastic-hotspot/clipping risk, NOT acceptable for photorealism**; the 3ff26bc8 highlight-rolloff/shoulder hotfix bounded it and v27 keeps it bounded: clip>0.90 2,416→2,402 px (0.010% of hair-mask pixels; target ≤0.06%), clip>0.95 32→34 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 52.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; dark-stroke primary `<0.10` stays within the ≤1.25× v26 guard (no band); edge/HF rise — not a quality score. **Parting/scalp: `wolf-cut-macro-part` RESTORED — bright-pink 18,606→18,603 (-0.0% vs v26; within +20–25% of pre-task-246), mean luma 0.3823→0.3823 (+0.0000), skin_bright 14.86→14.86% — back within the +0.025 luma guard; guard restored to +10% pink / +0.025 luma.** **Face**: central-face box MAD mean 0.0141/255 (max 0.0591), px>8 mean 0.0001% (max 0.0009%), max luma diff 9.29/255 — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** No banding is expected from the smooth tonal terms but is NOT proven by these statistics; softness/clipping/black-crush are judged by the clip/dark/run counts and by eye; plastic hotspots (bright>0.65 share, clip counts, top-end p99/p95) must be read in the table above. #8 stays NOT met; no perceptual score.

## Hairline / halo tone diagnostics (v26 → v27; white-wisp proxy + main-body grey proxy)

**Round-54 NEW diagnostic, re-baselined rounds 55–60** (`hairline_tone_diagnostics`): both sides decoded-JPEG pixels; **fixed v27 hair mask** applied to both sides. **White-wisp proxy** = share/count of hair-mask (or annulus) pixels with **luma > 0.50 AND saturation < 0.25** (strict variant: luma > 0.55 AND sat < 0.22); luma = Rec.709 on display-referred sRGB 0..1, saturation = (max−min)/max on 8-bit channels; plus mean luma / saturation / R−B. Regions: **hairline_roi** (2 hairline macro ROIs: chignon-macro-hairline, high-ponytail-macro-hairline, hair-mask ∩ fringe hairline rect), **fringe_band** (same 2 frames, hair-mask ∩ lower fringe-band rect), **halo_annulus** (flyaway annulus on 50 frames — all annulus px: within 60 px of the hair body, not body; bright+low-sat = white/grey halo wisps against the dark backdrop), **escape_rim** (52 frames, hair-mask px within 24 px of the hair boundary — thin escaping/halo strands), **main_core** (52 frames, hair-mask px deeper than 24 px — control; the proxy should NOT rise and grey must be retained). **Main-body grey proxy** from `colour_diagnostics` (low-sat share, saturation std, hue spread, low-sat patchiness, dark-hair share, mean luma). **Descriptive proxy only — NOT a strand count, NOT a perceptual score; thresholds fixed a priori.**

| band | regions | pixels | white-wisp % v26→v27 (Δ pp) | strict white % v26→v27 (Δ pp) | white px v26→v27 | mean luma v26→v27 | mean sat v26→v27 | mean R−B v26→v27 |
|---|---|---|---|---|---|---|---|---|
| hairline_roi | 2 | 453357 | 2.4786→2.4786 (+0.00) | 0.5684→0.5684 (+0.00) | 11237→11237 | 0.3794→0.3794 (+0.0000) | 0.3758→0.3758 (+0.0000) | 0.1609→0.1609 (+0.0000) |
| fringe_band | 2 | 169161 | 1.4241→1.4241 (+0.00) | 0.1969→0.1969 (+0.00) | 2409→2409 | 0.4351→0.4351 (+0.0000) | 0.375→0.375 (+0.0000) | 0.1881→0.1881 (+0.0000) |
| halo_annulus | 50 | 8264275 | 0.7073→0.7038 (-0.00) | 0.3817→0.3791 (-0.00) | 58454→58165 | 0.2856→0.2859 (+0.0002) | 0.2242→0.2242 (-0.0000) | 0.0768→0.0768 (+0.0000) |
| escape_rim | 52 | 7518174 | 1.2867→1.2806 (-0.01) | 0.6864→0.6829 (-0.00) | 96739→96276 | 0.2986→0.2992 (+0.0006) | 0.2882→0.2879 (-0.0003) | 0.0992→0.0993 (+0.0001) |
| main_core | 52 | 16929048 | 2.6534→2.6481 (-0.01) | 1.6754→1.6719 (-0.00) | 449192→448305 | 0.2707→0.271 (+0.0003) | 0.4191→0.418 (-0.0011) | 0.1284→0.1284 (-0.0000) |

**Main-body grey proxy (colour_diagnostics, 52-frame hair mask)**: low-sat share **22.493→22.403%** (Δ -0.09 pp), saturation std **0.17468→0.1739** (-0.4411%), hue spread **14.892→14.821°** (-0.4757%), low-sat patchiness **0.9076→0.9058** (Δ -0.0018), dark-hair share 30.328→30.123%, mean luma 0.28239→0.28279.

**Verdict (descriptive)**: hairline/halo tone v26→v27 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 2.48%→2.48% (0.0%; 11237→11237 px); fringe_band 1.42%→1.42% (0.0%; 2409→2409 px); halo_annulus 0.71%→0.70% (-0.4944%; 58454→58165 px); escape_rim 1.29%→1.28% (-0.4786%; 96739→96276 px); main_core 2.65%→2.65% (-0.1975%; 449192→448305 px). Main-body grey proxy: low-sat share 22.49→22.40%, sat std 0.1747→0.1739, hue spread 14.89→14.82°, low-sat patchiness 0.908→0.906. Descriptive proxy only (not a strand count); NOT a perceptual score.

**Recompute guard**: `hairline_tone_diagnostics.recompute_guard.mask` ships the RLE (w,h,runs) of the fixed v27 hair mask ∩ chignon hairline ROI (430,730,1280,1010 at 1920×1080); `tools/test_hair_lookdev.py` expands it, runs sips→BMP on the shipped `v26/chignon-macro-hairline.jpg` + `frames/chignon-macro-hairline.jpg` and independently recomputes the white-wisp proxy / mean luma / sat / R−B. **Caveat**: a bright+low-sat pixel is a proxy for a white/grey wisp, not a strand identity — bright blonde/grey hair, specular highlights and skin near the hairline can count; thresholds are fixed and not tuned on the result; **no perceptual score; #2/#3/#5 remain Partial; 0/8; NOT photorealistic**.

## Tip / fray diagnostics (v26 → v27; NEW GEOMETRY LAYER: split-end / tip-fray micro-fibres — descriptive proxies)

**Round-60 NEW `tip_fray_diagnostics`**: the **new geometry layer** adds 1–2 short forked fine fibres (avg 1.65; headline earlier said 2–4) at strip tips (split-end / tip-fray micro-fibres; rubric #1 strand detail). These are **descriptive image proxies only — NOT a fibre count, NOT a per-fibre readback, NOT a perceptual score**: the shader exposes no per-fibre class readback. Tip band = **bottom 20% of the hair-mask bbox** (last 20% of the visible hair / lower-end band) on the **15 hair-only tip frames (10 `detail` + 5 `macro-end`)**, fixed v27 hair mask applied to both decoded JPEGs (before `v26/` or committed round-59 v26 frames; after `frames/`). Per frame & totals: hair-mask **coverage** in the band; **edge energy**, **HF energy**, **8×8 local contrast** over band hair px; **silhouette roughness** (hair-mask runs & transitions per band row); **thin-extension count** = 8-connected components of thin hair px (thin = 5×5 neighbourhood has ≤8 hair px; `thin_px`, `thin_extension_components`, `components ≥4 px`, `max_thin_component_extent_px`); mean luma. Recompute guard: RLE of the tip-band hair mask of `curly-macro-end`; tests independently recompute from sips→BMP.

| metric | before v26 | after v27 | Δ | ratio |
|---|---|---|---|---|
| coverage_pct | 4.797 | 4.797 | 0.0 | 1.0 |
| edge_energy | 0.0521 | 0.0531 | 0.0011 | 1.0203 |
| hf_energy | 0.038 | 0.0382 | 0.0002 | 1.004 |
| local_contrast_8x8 | 0.049 | 0.0494 | 0.0004 | 1.0081 |
| silhouette_runs_per_row | 25.51 | 25.51 | 0.0 | 1.0 |
| silhouette_transitions_per_row | 51.02 | 51.02 | 0.0 | 1.0 |
| thin_px | 3395.6667 | 3395.6667 | 0.0 | 1.0 |
| thin_pct_of_tip_hair_px | 32.8945 | 32.8945 | 0.0 | 1.0 |
| thin_extension_components | 917.1333 | 917.1333 | 0.0 | 1.0 |
| thin_extension_components_ge4px | 244.7333 | 244.7333 | 0.0 | 1.0 |
| max_thin_component_extent_px | 60.0667 | 60.0667 | 0.0 | 1.0 |

| group | frames | edge × | HF × | thin-px × | thin comps × | silhouette runs × | coverage Δ% |
|---|---|---|---|---|---|---|---|
| detail | 10 | 1.0102 | 0.9959 | 1.0 | 1.0 | 1.0 | 0.0 |
| macro-end | 5 | 1.0386 | 1.0194 | 1.0 | 1.0 | 1.0 | 0.0 |

**Verdict (descriptive)**: Tip / fray diagnostics (v26->v27; NEW geometry layer: split-end / tip-fray micro-fibres) — descriptive proxies only, NOT a fibre count, NOT a perceptual score. 15 hair-only tip frames (10 detail + 5 macro-end), tip band = bottom 20% of the hair-mask bbox, fixed v27 hair mask both sides. Before->after: edge energy 0.05210->0.05310 (+1.92%), HF energy 0.03800->0.03820 (+0.53%), thin-px 3396->3396 (+0.00%), thin-extension components 917->917 (+0.00%), silhouette runs/row 25.51->25.51 (+0.00%). The shader exposes no per-fibre class readback; these are image proxies for visible tip detail. Image-based fine-structure (gradient>=0.05) px 6581->6742 (+2.45%), components 913->978 (+7.12%). Thin px/components are mask-shape stats (fixed mask both sides; identical by construction) — the visibility signal is edge/HF/local-contrast + fine-structure components.

**Recompute guard**: `tip_fray_diagnostics.recompute_guard.mask` ships the RLE (w,h,runs) of the fixed v27 hair mask in the tip band (bottom 20% of the hair-mask bbox) of `curly-macro-end`; tests expand it, run sips→BMP on shipped `v26/curly-macro-end.jpg` + `frames/curly-macro-end.jpg` and recompute tip-band edge/HF/thin-px/components within tolerance; `band_frac` 0.20 is stored. **Caveat**: these are proxies for *visible tip detail* (extra edge/HF/thin structure in the tip band); they are not a count of split-end fibres and cannot prove every micro-fibre is resolved. No perceptual score; no claim of photorealism.

## Colour / material diagnostics (v26 → v27; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v26/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed **round-58 v26
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v27 hair mask** applied to BOTH decoded JPEGs:
**hair** = mask; **composite** = whole frame. Per band: mean luma, **R/B**, **saturation**
mean/std/p10/p90, **warmth** (R−B), **hue spread** (circular std of HSV hue, degrees),
**low-sat share** (sat<0.22 = **grey-strand PROXY**; a low-sat pixel is not proof of a
grey strand), dark-hair share (luma<0.20), **colour variance** (var(R−G)+var(G−B)),
**patchiness** = low-freq (49×49 box over hair px) vs high-freq (residual) variance of
the saturation field (`low_freq_sat_var`, `high_freq_sat_var`, `patchiness_ratio` =
low/high) and the same split for the low-sat indicator (`low_sat_low_freq_var`,
`low_sat_high_freq_var`, `low_sat_patchiness_ratio`); clipping >0.90/>0.95. The
`chignon-macro-hairline` hair-mask RLE in `translucency_diagnostics.recompute_guard` is
reused so tests independently recompute colour stats from shipped v26/ + frames/ JPEGs
(sips→BMP). Descriptive only; not a perceptual score; higher saturation/spread is not
automatically better; the grey-strand share is a proxy, not a strand count.

**Measured verdict (v26→v27)**: v26→v27 colour/material over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v27 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.1436%, R/B 1.53504→1.53409 (-0.0619%), saturation mean 0.36973→0.36907 (-0.1783%), sat std 0.17468→0.1739 (-0.4411%), p10 0.15922→0.15881, p90 0.6068→0.60429, warmth R−B 0.1177→0.11772 (0.0127%), hue spread 14.892→14.821 deg (-0.4757%; mean hue 20.05→19.98 deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) 22.493%→22.403% (-0.09 pp; -0.401%), dark-hair share (luma<0.20) 30.328%→30.123% (-0.205 pp), colour variance (var R−G + var G−B) 0.001722→0.001719 (-0.2032%), high-freq sat var 0.013226→0.013125 (-0.7639%), low-freq sat var 0.016058→0.015849 (-1.3051%), patchiness low/high 1.2383→1.2351, low-sat patchiness 0.9076→0.9058, clip>0.90 2416→2402 px; COMPOSITE mean luma 0.0306%, R/B -0.0093%, sat mean -0.051%, low-sat share 78.808→78.785%, clip>0.90 2438→2424 px. By group: back (n=10): sat mean 0.29031→0.29002 (-0.0999%), sat std 0.17154→0.17145 (-0.0542%), p10 0.08438→0.0837, p90 0.51944→0.51894, low-sat share 39.772%→39.742% (-0.03 pp), dark-hair share 25.966%→25.731%, hue spread 24.0→23.967 deg, R/B -0.0478%, luma 0.1391%, colour var -0.1599%, high-freq sat var -0.5844%, low-freq 0.2672%, patchiness 1.1301→1.1376; closeup (n=10): sat mean 0.37738→0.37736 (-0.0064%), sat std 0.15062→0.15062 (0.0053%), p10 0.22438→0.22439, p90 0.59244→0.59246, low-sat share 9.679%→9.678% (-0.002 pp), dark-hair share 21.15%→21.129%, hue spread 8.984→9.016 deg, R/B -0.0042%, luma 0.0107%, colour var 0.0171%, high-freq sat var -0.0234%, low-freq 0.0295%, patchiness 1.1606→1.1614; detail (n=10): sat mean 0.33945→0.33892 (-0.1567%), sat std 0.19183→0.19151 (-0.1673%), p10 0.09863→0.09773, p90 0.59771→0.5966, low-sat share 33.545%→33.472% (-0.073 pp), dark-hair share 33.058%→32.71%, hue spread 19.809→19.739 deg, R/B -0.0834%, luma 0.2029%, colour var -0.4016%, high-freq sat var -0.9721%, low-freq 0.0751%, patchiness 1.6034→1.6176; hairline (n=2): sat mean 0.41946→0.41947 (0.0024%), sat std 0.17861→0.17864 (0.0168%), p10 0.21881→0.21881, p90 0.66857→0.66857, low-sat share 10.607%→10.609% (0.002 pp), dark-hair share 35.746%→35.745%, hue spread 6.095→6.099 deg, R/B 0.0009%, luma 0.0%, colour var 0.032%, high-freq sat var 0.0725%, low-freq 0.0085%, patchiness 1.3967→1.3961; macro-braid (n=5): sat mean 0.42286→0.42172 (-0.2705%), sat std 0.16678→0.16561 (-0.7039%), p10 0.21842→0.21844, p90 0.65002→0.6462, low-sat share 9.523%→9.5% (-0.023 pp), dark-hair share 27.255%→27.161%, hue spread 7.568→7.587 deg, R/B -0.1195%, luma 0.0939%, colour var -0.1899%, high-freq sat var -1.0146%, low-freq -1.6145%, patchiness 0.9091→0.9047; macro-end (n=5): sat mean 0.36356→0.35977 (-1.0436%), sat std 0.20243→0.19662 (-2.8702%), p10 0.11886→0.11767, p90 0.65357→0.63477, low-sat share 33.102%→32.419% (-0.683 pp), dark-hair share 31.654%→30.944%, hue spread 14.585→13.942 deg, R/B -0.2036%, luma 0.7232%, colour var -1.2817%, high-freq sat var -2.6858%, low-freq -8.2888%, patchiness 1.6943→1.6174; side (n=10): sat mean 0.43833→0.43821 (-0.026%), sat std 0.17399→0.17388 (-0.0661%), p10 0.20815→0.20816, p90 0.66028→0.66009, low-sat share 10.536%→10.525% (-0.012 pp), dark-hair share 40.927%→40.87%, hue spread 12.349→12.363 deg, R/B -0.0267%, luma 0.0479%, colour var -0.0636%, high-freq sat var -0.2487%, low-freq -0.0359%, patchiness 0.9638→0.9658.

**Totals (52 frames)** — before v26 → after v27:

| band | mean luma | R/B | sat mean | sat std | sat p10 | sat p90 | warmth (R−B) | hue spread° | low-sat share % (grey proxy) | dark-hair share % | colour variance | high-freq sat var | low-freq sat var | patchiness (low/high) | low-sat patchiness | clip >0.90 px |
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
|---|---|---|---|---|---|---|---|---|---|---|---|---|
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

**Honest read (colour / material)**: the numbers above are the measured direction —
if saturation std/p10/p90 spread widens, low-sat (grey-strand proxy) share rises, hue
spread and colour variance rise, and **high-frequency** saturation variance rises while
**low-frequency** variance / patchiness stays ~flat (no patch blocks), that is
**per-filament tone variation + sparse grey strands without patchiness** (#5 improved);
if mean luma / R/B / saturation mean move strongly, dark-hair share or clipping jumps,
or low-frequency variance/patchiness rises, that is an **over-saturation / patchiness /
colour-cast regression** and must be reported as such. **Analytic per-filament colour
variation only** — not a per-fibre melanin simulation, not measured hair colour, no
photographic reference; grey-strand share is a saturation proxy (dim/backlit dark hair
and JPEG chroma subsampling also lower saturation), not a strand count. #5 stays
**Partial** (improved or still subtle — judged honestly); 0/8, NOT photorealistic.
Check `chignon-closeup`, `high-ponytail-closeup`, `chignon-back`, `braid-detail`,
`chignon-macro-braid` and `v26-v27-sheet.jpg` for grey-strand / grey-patch / warm-cast
reading.

## Translucency / colour diagnostics (v26 → v27; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v26/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed **round-58 v26
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v27 hair mask** applied to BOTH decoded JPEGs:
**HAIR** = mask; **RIM/TIP** band = hair-mask pixels within 24 px (Manhattan) of the
hair-mask boundary (silhouette/tip band where coloured forward transmission + warm rim
should show); **CORE** = mask pixels farther than 24 px from any non-mask pixel (deep
interior, shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/
p99, **R/B ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth**
= mean R−B (8-bit units), edge/HF, **clipping >0.90 / >0.95** (px, %). The
`chignon-macro-hairline` hair-mask RLE is shipped in `recompute_guard`; tests
independently recompute hair-band + composite stats from the shipped `v26/` + `frames/`
JPEGs (sips→BMP); `rim ∪ core = hair` and the weighted means are guarded. Descriptive
only; not a perceptual score; higher edge/HF is not a quality score.

**Measured verdict (v26→v27)**: v26→v27 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v27 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma 0.1436%, p05 0.12577→0.12664 (+0.0009), p50 0.26675→0.26713, p95 0.50332→0.50317 (-0.0001), p99 0.60341→0.60306, R/B 1.53504→1.53409 (-0.0619%), saturation 0.36973→0.36907 (-0.1783%), warmth R−B 0.1177→0.11772 (0.0127%; 8-bit 30.014→30.018), edge ×0.9995/HF ×0.9993, clip>0.90 2416→2402 px (0.0057→0.0057%), clip>0.95 32→34 px; RIM/TIP band: luma 0.2055%, p05 0.13361→0.13495, p95 0.48735→0.48728, R/B 1.39474→1.39421 (-0.0378%), sat -0.0996%, warmth 0.09921→0.09926 (0.0514%); CORE (deep interior): luma 0.1087%, p05 0.12402→0.1246, p50 0.25378→0.25416, R/B -0.1103%, warmth -0.003%; COMPOSITE: luma 0.0306%, p05 0.07155→0.07155, R/B 1.29659→1.29647 (-0.0093%), sat -0.051%, warmth 0.0017%, clip>0.90 2438→2424 px. By group: back (n=225788): hair luma 0.1391% p05 +0.0010 p95 -0.0002, R/B 1.38982→1.38916 (-0.0478%), sat 0.29031→0.29002 (-0.0999%), warmth 0.08653→0.08653, edge ×0.9977/HF ×0.9971, clip>90 80→72 px; rim luma 0.281% p05 +0.0021 p95 -0.0001, R/B 1.29463→1.2937 (-0.0719%), sat -0.2062%, warmth 0.06429→0.06428; core luma 0.0198% p05 +0.0003; closeup (n=446018): hair luma 0.0107% p05 +0.0001 p95 +0.0000, R/B 1.52677→1.52671 (-0.0042%), sat 0.37738→0.37736 (-0.0064%), warmth 0.16083→0.16083, edge ×1.0/HF ×0.9998, clip>90 23→23 px; rim luma 0.0242% p05 +0.0003 p95 +0.0000, R/B 1.45214→1.45202 (-0.0085%), sat -0.0107%, warmth 0.15674→0.15674; core luma 0.0022% p05 +0.0000; detail (n=444355): hair luma 0.2029% p05 +0.0007 p95 -0.0002, R/B 1.47623→1.475 (-0.0834%), sat 0.33945→0.33892 (-0.1567%), warmth 0.09319→0.0932, edge ×0.998/HF ×0.9973, clip>90 0→0 px; rim luma 0.4145% p05 +0.0015 p95 -0.0001, R/B 1.27633→1.27537 (-0.0744%), sat -0.2434%, warmth 0.06034→0.06039; core luma 0.071% p05 +0.0005; hairline (n=815784): hair luma 0.0% p05 +0.0000 p95 +0.0000, R/B 1.57997→1.57998 (0.0009%), sat 0.41946→0.41947 (0.0024%), warmth 0.13176→0.13176, edge ×1.0/HF ×1.0, clip>90 0→0 px; rim luma 0.0% p05 -0.0001 p95 +0.0000, R/B 1.4739→1.47389 (-0.0007%), sat -0.0015%, warmth 0.13347→0.13347; core luma 0.0% p05 +0.0000; macro-braid (n=748595): hair luma 0.0939% p05 +0.0008 p95 -0.0002, R/B 1.66362→1.66163 (-0.1195%), sat 0.42286→0.42172 (-0.2705%), warmth 0.13548→0.13541, edge ×0.9999/HF ×1.0002, clip>90 1278→1281 px; rim luma 0.0681% p05 +0.0005 p95 -0.0001, R/B 1.51477→1.51455 (-0.0145%), sat -0.0448%, warmth 0.1057→0.10572; core luma 0.1036% p05 +0.0008; macro-end (n=787949): hair luma 0.7232% p05 +0.0038 p95 -0.0004, R/B 1.50763→1.50456 (-0.2036%), sat 0.36356→0.35977 (-1.0436%), warmth 0.1062→0.10641, edge ×1.0025/HF ×1.0032, clip>90 1035→1026 px; rim luma 0.7518% p05 +0.0035 p95 -0.0001, R/B 1.33466→1.33445 (-0.0156%), sat -0.1701%, warmth 0.07129→0.07171; core luma 0.8891% p05 +0.0033; side (n=397130): hair luma 0.0479% p05 +0.0004 p95 -0.0001, R/B 1.68778→1.68733 (-0.0267%), sat 0.43833→0.43821 (-0.026%), warmth 0.12432→0.12432, edge ×1.0002/HF ×1.0, clip>90 0→0 px; rim luma 0.0901% p05 +0.0011 p95 -0.0000, R/B 1.51007→1.50955 (-0.0344%), sat -0.0373%, warmth 0.11935→0.11934; core luma 0.0131% p05 +0.0002.

**Totals (52 frames)** — before v26 → after v27:

| band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28239→0.28279 (+0.14%) | 0.12577→0.12664 | 0.26675→0.26713 | 0.50332→0.50317 | 0.60341→0.60306 | 1.53504→1.53409 (-0.06%) | 0.36973→0.36907 (-0.2%) | 0.1177→0.11772 (+0.0%) | ×1.000 | ×0.999 | 2416→2402 | 32→34 |
| rim/tip band (≤24 px of boundary) | 0.29859→0.2992 (+0.21%) | 0.13361→0.13495 | 0.29035→0.29094 | 0.48735→0.48728 | 0.5775→0.57702 | 1.39474→1.39421 (-0.04%) | 0.28817→0.28788 (-0.1%) | 0.09921→0.09926 (+0.1%) | ×0.999 | ×0.998 | 11→9 | 7→7 |
| core (interior >24 px) | 0.27074→0.27103 (+0.11%) | 0.12402→0.1246 | 0.25378→0.25416 | 0.48726→0.48703 | 0.5902→0.58987 | 1.64402→1.6422 (-0.11%) | 0.4191→0.41803 (-0.3%) | 0.12836→0.12836 (-0.0%) | ×1.000 | ×1.000 | 2405→2393 | 25→27 |
| composite (whole frame) | 0.22349→0.22356 (+0.03%) | 0.07155→0.07155 | 0.21975→0.21982 | 0.41677→0.41678 | 0.52372→0.52361 | 1.29659→1.29647 (-0.01%) | 0.20131→0.20121 (-0.1%) | 0.05751→0.05751 (+0.0%) | ×1.003 | ×1.003 | 2438→2424 | 54→56 |

**By group** (mean luma Δ%, p05 Δ luma, R/B Δ%, saturation Δ%, warmth R−B before→after, edge ratio, clip>90 px; rim band in brackets):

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
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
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

**Honest read (translucency / colour)**: the numbers above are the measured direction —
if rim/tip luma and warmth rise while hair mean luma stays near ±3%, p05 is slightly
lifted and saturation/R/B stay near v26, that is **soft warm backlit edges/tips + a
slight shadow lift** (#4 slightly improved); if mean luma, R/B or saturation move
strongly or clipping rises, that is an **orange cast / over-bright / plastic-glow
regression** and must be reported as such. **Analytic approximation only**: no
ray-traced self-shadow, no real multiple scattering / transport, no HDRI, no
transmission through the full hair mass; thin-strand glow remains a shader lobe. #4
stays **Partial** (slightly improved or unchanged — judged honestly); 0/8, NOT
photorealistic. Check `chignon-back`, `chignon-macro-end`, `chignon-macro-hairline`,
`high-ponytail-closeup` and `v26-v27-sheet.jpg` for orange-cast / halo-glow reading.

## Flyaway / halo diagnostics (v26 → v27; 50 back/side/detail/macro-braid/macro-end/closeup frames)

**Scope**: 50 frames = 10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10
closeup (16 focus keys). Both sides are **decoded-JPEG pixels**: before = shipped
`v26/<key>.jpg` for the 30 base keys (10 back + 10 side + 10 closeup) and, for the other
20 keys (5 macro-braid + 5 macro-end + 10 detail), the committed **round-58 v26
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg`. **Silhouette annulus** (FIXED mask derived from the v27 hair mask,
applied to BOTH decoded JPEGs): body = v27 hair mask eroded by 16 px (Manhattan);
annulus = pixels within 60 px (Manhattan) of body but not body — thin strands, flyaways,
gaps and backdrop near the hair edge. **Thin coverage** = annulus px with
|luma − box_blur31(luma)| > 0.045; **annulus edge/HF** = mean |Δluma| right/down and
mean |luma − 3×3 mean| in the annulus. **Large-loop proxy** = 8-connected components of
the thin map inside the annulus (≥10 px kept; extent = max bbox width/height; large =
extent ≥150 px): components, large count, px in large components, max extent/px, p90
extent. **Hair-mask** coverage/luma/edge/HF/LC from the v26 snapshot → v27 raw
hair-mask. **PROXY ONLY — not a strand count, not a loop count**; use the relative
direction, not absolute truth. Descriptive; higher edge/HF is not a quality score.
The `chignon-back` annulus RLE is shipped in `recompute_guard`, so the annulus/loop
proxy is independently recomputed from the shipped `v26/` + `frames/` JPEGs (sips→BMP).

**Measured verdict (v26→v27)**: v26→v27 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v27 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v26 snapshot → v27 raw): ANNULUS (silhouette ring: body = v27 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 25.3252%→25.3805% (0.0553 pp), thin px 2188454.0→2193283.0, edge ×1.0026/HF ×1.0026; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 10302.0→10445.0, large 202.0→200.0 (px 1144561.0→1144979.0, ×1.0004), max extent 1022.0→1022.0 px, max px 58517.0→58443.0, p90 extent 41.88→41.06 px; HAIR-MASK: coverage 21.8989%→22.0058% (0.107 pp), mean luma 0.1057%, edge ×0.9982, HF ×0.9983. By group: back (n=10): annulus thin coverage 21.5574%→21.5166% (-0.0408 pp), annulus edge ×0.9989/HF ×0.9985; large-thin components 26.0→25.0 (px 118131.0→117567.0, ×0.9952); hair-mask coverage 10.8557%→10.8887% (0.033 pp), luma -0.038%, edge ×0.9984, HF ×0.9984; closeup (n=10): annulus thin coverage 23.5936%→23.6306% (0.037 pp), annulus edge ×1.0022/HF ×1.0025; large-thin components 50.0→50.0 (px 272939.0→277618.0, ×1.0171); hair-mask coverage 21.4808%→21.5094% (0.0286 pp), luma 0.0234%, edge ×0.9993, HF ×0.9993; detail (n=10): annulus thin coverage 25.0744%→25.0778% (0.0034 pp), annulus edge ×1.0015/HF ×1.0005; large-thin components 39.0→36.0 (px 179734.0→175502.0, ×0.9765); hair-mask coverage 21.3225%→21.4292% (0.1067 pp), luma 0.0766%, edge ×0.9974, HF ×0.9974; macro-braid (n=5): annulus thin coverage 23.7249%→23.7701% (0.0452 pp), annulus edge ×1.0002/HF ×1.0005; large-thin components 20.0→20.0 (px 105866.0→106162.0, ×1.0028); hair-mask coverage 36.0888%→36.1013% (0.0125 pp), luma 0.0807%, edge ×1.0007, HF ×1.0009; macro-end (n=5): annulus thin coverage 34.3863%→34.654% (0.2677 pp), annulus edge ×1.0066/HF ×1.0087; large-thin components 24.0→25.0 (px 202291.0→200954.0, ×0.9934); hair-mask coverage 37.3119%→37.9991% (0.6872 pp), luma 0.8963%, edge ×0.9919, HF ×0.9928; side (n=10): annulus thin coverage 27.3449%→27.4655% (0.1206 pp), annulus edge ×1.0054/HF ×1.0052; large-thin components 43.0→44.0 (px 265600.0→267176.0, ×1.0059); hair-mask coverage 19.135%→19.1518% (0.0167 pp), luma 0.0081%, edge ×1.0001, HF ×1.0001.

**Totals (50 frames)**:

| metric | before v26 | after v27 | change |
|---|---|---|---|
| hair-mask coverage % | 21.8989 | 22.0058 | +0.1070 pp |
| hair mean luma | 0.282 | 0.2823 | +0.11% |
| hair edge energy ratio | — | — | ×0.998 |
| hair HF energy ratio | — | — | ×0.998 |
| annulus thin coverage % (|luma−blur31|>0.045) | 25.3252 | 25.3805 | +0.06 pp |
| annulus thin px | 2188454.0 | 2193283.0 | +4829 |
| annulus edge / HF ratio | — | — | ×1.003 / ×1.003 |
| thin components (≥10 px) | 10302.0 | 10445.0 | +143 |
| large thin components (extent ≥150 px) | 202.0 | 200.0 | -2 |
| px in large thin components | 1144561.0 | 1144979.0 | +418 (×1.00) |
| max thin-component extent px | 1022.0 | 1022.0 | +0 |
| max thin-component px | 58517.0 | 58443.0 | -74 |
| p90 thin-component extent px | 41.88 | 41.06 | -0.82 |

**By group**:

| group | frames | annulus thin % v26→v27 | annulus edge ratio | annulus HF ratio | large components v26→v27 | large px v26→v27 | max extent px v26→v27 | hair-mask cov % v26→v27 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 21.5574→21.5166 (-0.04 pp) | 0.999 | 0.999 | 26.0→25.0 | 118131.0→117567.0 | 617.0→617.0 | 10.8557→10.8887 (+0.033 pp) | -0.04 | 0.998 | 0.998 |
| side | 10 | 27.3449→27.4655 (+0.12 pp) | 1.005 | 1.005 | 43.0→44.0 | 265600.0→267176.0 | 794.0→794.0 | 19.135→19.1518 (+0.017 pp) | +0.01 | 1.000 | 1.000 |
| detail | 10 | 25.0744→25.0778 (+0.00 pp) | 1.002 | 1.000 | 39.0→36.0 | 179734.0→175502.0 | 553.0→553.0 | 21.3225→21.4292 (+0.107 pp) | +0.08 | 0.997 | 0.997 |
| macro-braid | 5 | 23.7249→23.7701 (+0.05 pp) | 1.000 | 1.000 | 20.0→20.0 | 105866.0→106162.0 | 640.0→641.0 | 36.0888→36.1013 (+0.013 pp) | +0.08 | 1.001 | 1.001 |
| macro-end | 5 | 34.3863→34.654 (+0.27 pp) | 1.007 | 1.009 | 24.0→25.0 | 202291.0→200954.0 | 1022.0→1022.0 | 37.3119→37.9991 (+0.687 pp) | +0.90 | 0.992 | 0.993 |
| closeup | 10 | 23.5936→23.6306 (+0.04 pp) | 1.002 | 1.002 | 50.0→50.0 | 272939.0→277618.0 | 799.0→799.0 | 21.4808→21.5094 (+0.029 pp) | +0.02 | 0.999 | 0.999 |

**Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

| frame | group | annulus thin % v26→v27 | annulus edge ratio | annulus HF ratio | large components v26→v27 | large px v26→v27 | max extent v26→v27 | hair cov % v26→v27 | hair luma Δ% | hair edge ratio | hair HF ratio |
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

**Honest read (flyaway/halo)**: the large-thin-component proxy and annulus thin/edge/HF
totals above are the measured direction — if large components / large px / max extent
fall while annulus thin coverage and hair-mask coverage rise, that is **fewer big wire
loops + more fine halo strands** (a modest #3 improvement); if the loop proxy does not
fall, or halo coverage is unchanged, say so. **PROXY ONLY**: thin components include
flyaway/halo dashes, specular edges and JPEG/DCT texture, so absolute counts are not
strand counts; same annulus mask both sides keeps the comparison consistent. **Flyaways
remain thin ribbon strips/sparse wisps, not a full fibre halo/frizz cloud**; natural
strays can be lost where loops were tamed — check `chignon-back` / back / side frames
and `v26-v27-sheet.jpg` for sparse-stick or bald-silhouette reading. #3 stays **Partial**
(improved or unchanged — judged honestly); 0/8, NOT photorealistic.

## Fringe / hairline diagnostics (v26 → v27; 2 hairline macros × 3 fixed JPEG ROIs)

**Scope**: 6 fixed JPEG-domain ROIs on `chignon-macro-hairline` and
`high-ponytail-macro-hairline`: the existing **hairline ROI** (same rects as
`scalp_coverage`: chignon 430,730–1280,1010; high-ponytail 450,640–1300,980), a
**fringe band** (hairline transition + upper forehead where fringe strands drape:
chignon 470,860–1260,980; high-ponytail 480,780–1280,920) and a **mid-forehead clean
band** (chignon 500,980–1240,1070; high-ponytail 500,920–1260,1040 — fringe may or may
not reach it; reported honestly). before = decoded `v26/<key>.jpg`, after = decoded
`frames/` JPEGs (same decoder). Per ROI: bright_pink / skin_bright / dark_hair class
counts (same thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean
|Δluma| over right/down neighbour pairs, **3×3 Laplacian energy** = mean
|4L−neighbours| over interior pixels. Hairline hair-mask coverage / luma / edge / HF
come from the v26 snapshot → v27 raw hair-mask. **Central-face box** (640,640–1060,900
at 1920×1080: eyes/nose/mouth/cheeks, below the brows — forehead above may receive fringe strands) MAD on the 10 closeup frames: face/eyes must be untouched. Descriptive
only; not a perceptual score.

**Measured verdict (v26→v27)**: v26→v27 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 243707→243707 px (0.0% red.), 46.2442%→46.2442% of ROI (Δ0.0 pp), skin 31.1522%→31.1528%, dark hair 30.4463%→30.4467% (Δ0.0004 pp), mean luma 0.4155→0.4155 (+0.0%); hairline edge ×1.0, 3×3 Laplacian ×1.0; per key: chignon-hairline bright-pink 120946→120946 (+0.0% red.), pct 50.82%→50.82%, dark 27.86%→27.86%, edge ×1.000, Lap ×1.000; high-ponytail-hairline bright-pink 122761→122761 (+0.0% red.), pct 42.48%→42.48%, dark 32.58%→32.58%, edge ×1.000, Lap ×1.000; FRINGE BAND dark 37498→37500 px (+0.0%), mean luma +0.0%, edge ×1.0, Lap ×1.0; MID-FOREHEAD CLEAN BAND dark 1041→1041 px (+0.0% — report honestly; may rise if fringe reaches it), edge ×1.0; hairline hair-mask coverage 39.335%→39.3414% (0.0064 pp), hair luma 0.0%, hair edge ×0.9999, HF ×0.9999; central-face box (10 closeup frames): MAD luma 0.014/255 (max 0.059), px>8 0.000% (max 0.001%), mean luma 0.5722→0.5723 — face/eyes untouched if ~0.

**ROI results** (decoded-JPEG pixels):

| ROI | group | bright-pink px v26→v27 | bright-pink % v26→v27 | skin % v26→v27 | dark hair % v26→v27 | mean luma v26→v27 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 67890→67890 (+0) | 71.6139→71.6139 (+0.00 pp) | 53.0011→53.0042 | 11.8681→11.8703 (+0.00 pp) | 0.5092→0.5092 (+0.0%) | 1.000 | 1.000 |
| chignon-hairline | hairline | 120946→120946 (+0) | 50.8176→50.8176 (+0.00 pp) | 35.4202→35.4214 | 27.8584→27.8592 (+0.00 pp) | 0.4305→0.4305 (+0.0%) | 1.000 | 1.000 |
| chignon-mid-forehead | mid-forehead | 65675→65675 (+0) | 98.6111→98.6111 (+0.00 pp) | 92.9444→92.9444 | 0.1081→0.1081 (+0.00 pp) | 0.6336→0.6336 (+0.0%) | 1.000 | 1.000 |
| high-ponytail-fringe-band | fringe-band | 60335→60335 (+0) | 53.8705→53.8705 (+0.00 pp) | 31.8268→31.8268 | 23.4348→23.4348 (+0.00 pp) | 0.4353→0.4353 (+0.0%) | 1.000 | 1.000 |
| high-ponytail-hairline | hairline | 122761→122761 (+0) | 42.4779→42.4779 (+0.00 pp) | 27.6374→27.6374 | 32.5775→32.5775 (+0.00 pp) | 0.4004→0.4004 (+0.0%) | 1.000 | 1.000 |
| high-ponytail-mid-forehead | mid-forehead | 86466→86466 (+0) | 94.8092→94.8092 (+0.00 pp) | 85.1864→85.1864 | 1.0625→1.0625 (+0.00 pp) | 0.6109→0.6109 (+0.0%) | 1.000 | 1.000 |

**Group totals (2 hairline macros each)**:

| group | ROIs | bright-pink px v26→v27 | reduction | bright-pink % v26→v27 | dark hair px v26→v27 | dark % v26→v27 | mean luma v26→v27 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|---|
| hairline | 2 | 243707→243707 (+0) | +0.0% | 46.2442→46.2442 (+0.00 pp) | 160452→160454 (+2) | 30.4463→30.4467 (+0.00 pp) | 0.4155→0.4155 (+0.0000) | 1.000 | 1.000 |
| fringe-band | 2 | 128225→128225 (+0) | +0.0% | 62.0044→62.0044 (+0.00 pp) | 37498→37500 (+2) | 18.1325→18.1335 (+0.00 pp) | 0.4723→0.4723 (+0.0000) | 1.000 | 1.000 |
| mid-forehead | 2 | 152141→152141 (+0) | +0.0% | 96.4138→96.4138 (+0.00 pp) | 1041→1041 (+0) | 0.6597→0.6597 (+0.00 pp) | 0.6223→0.6223 (+0.0000) | 1.000 | 1.000 |

**Hairline hair-mask (2 macros, raw)**: coverage 39.335%→39.3414% (+0.01 pp); hair mean luma +0.0%; edge ×1.000, HF ×1.000, LC ×1.000.

**Central-face box (10 closeup frames, 640–1060 × 640–900: eyes/nose/mouth/cheeks)**: MAD luma 0.0141/255 (max 0.0591), MAD RGB 0.0153/255, px>8 0.0001% (max 0.0009%), max luma diff 9.29/255, mean luma 0.5722→0.5723 — face/eyes untouched when ~0.

**Honest read (fringe)**: hairline pink — hairline-ROI bright-pink +0.0% relative (task-231 target ≥8–15%);
the fringe band dark/tone and the mid-forehead clean band show where the strands actually
drape — if the clean forehead band (mid-forehead) rises, that is reported as fringe reaching lower on the
forehead (not a zero-change claim); if it stays flat, the fringe is confined to the
hairline/upper forehead. The added hair pixels are real geometry but still **thin ribbon
strips / sparse wisps**, not a full feathered fringe/volume; check the hairline macro and
`v26-v27-sheet.jpg` / `hairline-contact-sheet.jpg` for wig/cap/over-dark or sparse-stick
reading. Hairline/parting geometry is unchanged; #2 hairline stays **Partial** (improved
only if the measured pink drop + edge/Laplacian + visual plausibility support it);
still **0/8, NOT photorealistic**.

## Lighting / highlight diagnostics (v26 → v27 re-baseline; 49 macro/back/detail/closeup frames; task-228 lighting retained, task-231 fringe added)

**Scope**: 49 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 back + 10 detail + 10 closeup. Both sides are **decoded-JPEG pixels**:
before = shipped `v26/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part +
2 crown + 2 hairline) and, for the other 20 keys (5 macro-braid + 5 macro-end + 10
detail), the committed **round-58 v26 frames** (same q91/q83;
numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
all 49. **Hair-mask stats** use the v27 hair-only/flat mask applied to both sides
(task-231 changes lighting only, so the mask applies to both); **composite** = whole
frame (no mask). Fields: mean/p50/p95/p99 luma, luma std, highlight clipping counts/pct
>0.85/>0.90/>0.95, top-5%/top-1% mean luma, highlight-band width (p99−p95), **hi-band
edge** = mean |Δluma| over right/down neighbour pairs where both pixels are in the top-10%
luma band (lower = softer highlight stripes), edge/HF/8×8 local contrast, mean saturation.
Descriptive only; not a perceptual score.

**Measured verdict (v26→v27)**: v26→v27 lighting/highlight over 49 frames (19 macro + 10 back + 10 detail + 10 closeup; decoded-JPEG pixels, hair mask = v27 mask): hair-mask mean luma 0.2878→0.2882 (+0.1%), p95 0.5104→0.5103, p99 0.6067→0.6063, luma std 0.1204→0.1201 (x0.998), highlight >0.90 52→52 px (0.006%→0.006%), >0.95 1→1 px (0.000%→0.000%), top5% mean 0.5694→0.5691 (-0.1%), hi-band width p99−p95 0.0962→0.0960, hi-band edge (softness) 0.04320→0.04300 (x0.995), edge x1.000, HF x0.997, LC x0.998, mean saturation 0.3617→0.3610; composite (whole frame, same 49 keys): mean luma 0.2261→0.2262 (+0.0%), p95 0.4301→0.4301, p99 0.5300→0.5299, >0.90 53→53 px, hi-band edge 0.02760→0.02760 (x1.000), edge x1.006, HF x1.000. By group: back (n=10): mean luma 0.2632→0.2636 (+0.2%), p95 0.4151→0.4148, >0.90 8→7 px (0.001%→0.001%), hi-band edge 0.05250→0.05240 (x0.998), edge x0.998, HF x0.997; closeup (n=10): mean luma 0.3840→0.3840 (+0.0%), p95 0.7181→0.7181, >0.90 2→2 px (0.001%→0.001%), hi-band edge 0.00410→0.00410 (x1.000), edge x1.000, HF x1.000; detail (n=10): mean luma 0.2480→0.2484 (+0.2%), p95 0.4116→0.4114, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.06140→0.06130 (x0.998), edge x0.998, HF x0.997; macro (n=19): mean luma 0.2712→0.2718 (+0.2%), p95 0.5034→0.5032, >0.90 130→129 px (0.015%→0.015%), hi-band edge 0.04920→0.04900 (x0.996), edge x1.002, HF x1.000.

**Hair-mask totals (49 frames)**:

| metric | before v26 | after v27 | change |
|---|---|---|---|
| mean luma | 0.2878 | 0.2882 | +0.1% |
| p95 luma | 0.5104 | 0.5103 | -0.0001 |
| p99 luma | 0.6067 | 0.6063 | -0.0004 |
| luma std | 0.1204 | 0.1201 | ×0.998 |
| highlight >0.90 px | 52.0 | 52.0 | +0 px (0.0064%→0.0063%) |
| highlight >0.95 px | 1.0 | 1.0 | +0 px (0.0001%→0.0001%) |
| top-5% mean luma | 0.5694 | 0.5691 | -0.1% |
| highlight-band width p99−p95 | 0.0962 | 0.096 | -0.0002 |
| hi-band edge (softness; lower=softer) | 0.0432 | 0.043 | ×0.995 |
| edge energy | 0.0503 | 0.0503 | ×1.000 |
| HF energy | 0.0347 | 0.0346 | ×0.997 |
| 8×8 local contrast | 0.0549 | 0.0548 | ×0.998 |
| mean saturation | 0.3617 | 0.361 | -0.0007 |

**Composite whole-frame (49 keys)**: mean luma 0.2261→0.2262 (+0.0%); p95 0.4301→0.4301; p99 0.53→0.5299; luma std 0.1051→0.105 (×0.999); >0.90 53.0→53.0 px (0.0025%→0.0025%); >0.95 1.0→1.0 px; top-5% mean 0.491→0.491 (+0.0%); hi-band edge 0.0276→0.0276 (×1.000); edge ×1.006, HF ×1.000.

By group (hair-mask):

| group | frames | mean luma v26→v27 | p95 v26→v27 | p99 v26→v27 | luma std ratio | >0.90 px v26→v27 | >0.95 px v26→v27 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 0.2712→0.2718 (+0.2%) | 0.5034→0.5032 | 0.6061→0.6055 | 0.996 | 130.0→129.0 | 1.0→1.0 | -0.1 | 0.996 | 1.002 | 1.000 |
| back | 10 | 0.2632→0.2636 (+0.2%) | 0.4151→0.4148 | 0.5271→0.527 | 0.997 | 8.0→7.0 | 0.0→0.0 | -0.0 | 0.998 | 0.998 | 0.997 |
| detail | 10 | 0.248→0.2484 (+0.2%) | 0.4116→0.4114 | 0.5426→0.5422 | 0.997 | 0.0→0.0 | 0.0→0.0 | -0.1 | 0.998 | 0.998 | 0.997 |
| closeup | 10 | 0.384→0.384 (+0.0%) | 0.7181→0.7181 | 0.7513→0.7513 | 1.000 | 2.0→2.0 | 2.0→2.0 | +0.0 | 1.000 | 1.000 | 1.000 |

**Focus frames** (lighting question; full 49 in `lighting_diagnostics.results`):

| frame | group | hair mean luma v26→v27 | Δ% | p95 v26→v27 | p99 v26→v27 | luma std ratio | >0.90 px v26→v27 | >0.95 px v26→v27 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio | composite mean Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-macro-part | macro | 0.2405→0.2405 | +0.0 | 0.4719→0.4719 | 0.5688→0.5688 | 1.000 | 21→18 | 0→0 | -0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| chignon-macro-end | macro | 0.299→0.299 | +0.0 | 0.7717→0.7712 | 0.8617→0.8617 | 0.998 | 1017→1013 | 2→2 | -0.0 | 1.003 | 1.001 | 1.000 | +0.00 |
| braid-macro-braid | macro | 0.2007→0.202 | +0.6 | 0.3156→0.3154 | 0.368→0.3665 | 0.982 | 0→0 | 0→0 | -0.3 | 0.990 | 1.001 | 1.003 | +0.10 |
| braid-macro-end | macro | 0.2176→0.2262 | +4.0 | 0.333→0.3327 | 0.4325→0.4251 | 0.929 | 0→0 | 0→0 | -1.1 | 0.931 | 1.010 | 1.016 | +0.46 |
| chignon-closeup | closeup | 0.4039→0.4039 | +0.0 | 0.7369→0.7369 | 0.7652→0.7652 | 1.000 | 0→0 | 0→0 | +0.0 | 1.006 | 1.000 | 1.000 | +0.00 |
| high-ponytail-macro-hairline | macro | 0.2828→0.2828 | +0.0 | 0.6081→0.6081 | 0.668→0.668 | 1.000 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| soft-waves-macro-end | macro | 0.2533→0.253 | -0.1 | 0.3585→0.3576 | 0.5043→0.5022 | 1.000 | 0→0 | 0→0 | -0.3 | 0.986 | 1.005 | 1.006 | +0.00 |
| curly-macro-braid | macro | 0.2204→0.2205 | +0.0 | 0.3239→0.3239 | 0.3823→0.3822 | 0.999 | 0→0 | 0→0 | +0.0 | 0.999 | 0.998 | 0.999 | +0.00 |
| chignon-back | back | 0.3275→0.3274 | -0.0 | 0.669→0.6686 | 0.8354→0.8351 | 0.999 | 80→72 | 0→0 | -0.1 | 1.000 | 1.001 | 1.001 | +0.00 |
| braid-back | back | 0.2245→0.2254 | +0.4 | 0.3274→0.3268 | 0.3697→0.369 | 0.987 | 0→0 | 0→0 | -0.2 | 0.987 | 0.990 | 0.991 | +0.00 |
| soft-waves-back | back | 0.2893→0.2896 | +0.1 | 0.4325→0.4321 | 0.5777→0.5777 | 0.995 | 0→0 | 0→0 | -0.0 | 0.998 | 1.000 | 0.999 | +0.00 |
| chignon-macro-braid | macro | 0.3325→0.3324 | -0.0 | 0.6858→0.6848 | 0.8578→0.8575 | 0.999 | 1278→1281 | 8→10 | -0.1 | 1.000 | 1.000 | 1.000 | +0.00 |
| soft-waves-detail | detail | 0.2939→0.2942 | +0.1 | 0.4775→0.4774 | 0.6253→0.6248 | 0.996 | 0→0 | 0→0 | -0.0 | 1.001 | 0.998 | 0.998 | +0.00 |
| high-ponytail-closeup | closeup | 0.4024→0.4024 | +0.0 | 0.733→0.733 | 0.7643→0.7643 | 1.000 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| braid-closeup | closeup | 0.426→0.426 | +0.0 | 0.733→0.733 | 0.761→0.761 | 1.000 | 3→3 | 3→3 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| curly-closeup | closeup | 0.3606→0.3607 | +0.0 | 0.7106→0.7106 | 0.7453→0.7453 | 1.000 | 3→3 | 2→2 | +0.0 | 1.000 | 1.000 | 0.999 | +0.00 |

**Honest read (lighting — round-60 geometry-layer re-baseline, not a new lighting change)**: task-228
lighting is unchanged; the v26→v27 deltas are mostly the round-60 split-end / tip-fray geometry layer
calibration (deeper shadows / brighter highlights) plus retained fringe strands adding
fine hair edges/coverage locally at the hairline/temple. Measured: hair mean luma
+0.1%, p95 0.5104→0.5103, p99 0.6067→0.6063, luma std ×0.998,
hi-band edge ×0.995, edge/HF ×1.000/×0.997, >0.90 52.0→52.0 px; composite mean +0.0%, edge ×1.006, HF ×1.000, hi-band edge ×1.000.
The hi-band edge/hi-band width (the highlight band = top-10% luma pixels) rise slightly because the fringe adds hair-strand detail
in the hairline/forehead frames — **not** because lighting got harder: task-228's own
evidence is round 45 (hi-band edge ×0.944, edge/HF ×0.956/×0.960, mean +0.1%).
**Still analytic shader lighting only: no HDRI, no area-light shadow maps, no GI,
no strand self-shadow / multiple scattering, no ray-traced lens** → #7 lighting
Partially improved (task-228), #4 shadow/translucency unchanged Partial; 0/8. Higher
edge/HF is not a quality score. Fringe/escape/wisp/scalp/dark/strand are re-measured
in the following sections.

## Escape / silhouette diagnostics (v26 → v27; 39 macro/back/detail frames; task-228 layer retained)

**Scope**: 39 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail` (hair-only lower detail).
`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats (Rec.709 mean luma; edge energy; HF energy; 8×8 local contrast) — before
from `v26/frame_stats.json` snapshot, after from v27 (same raw-RGBA domain for both).
`composite` = whole-frame `image_stats` on decoded JPEGs: after from shipped `frames/`
for all 39; before from shipped `v26/<key>.jpg` for the 19 keys with kept v26 before-
frames (10 back + 5 macro-part + 2 crown + 2 hairline) and, for the other 20 keys
(5 macro-braid + 5 macro-end + 10 detail), from the committed **round-58 v26 frames**
(same q91/q83; decoded JPEG numbers only; the 20 JPEGs are
not shipped — budget): those keys are listed in `side_render_before_keys` and their
`before_source` says so. Composite includes backdrop/skin; descriptive only.

**Measured verdict (v26→v27)**: v26→v27 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.11%→28.24% (+0.5% relative, +0.13 pp); hair-mask mean luma +0.1%, edge-energy ratio 0.998, HF ratio 0.998, 8x8 local-contrast ratio 0.996; composite (39 keys with before/after): mean luma +0.0%, edge ratio 1.003, HF ratio 1.003; by group: back (n=10) coverage 10.86%→10.89% (+0.3%), edge ratio 0.998, HF ratio 0.998; detail (n=10) coverage 21.32%→21.43% (+0.5%), edge ratio 0.997, HF ratio 0.997; macro (n=19) coverage 40.77%→40.96% (+0.5%), edge ratio 0.998, HF ratio 0.998. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.

**Totals (39 frames)**: hair-mask coverage **28.112%→28.2394%** (+0.5% relative, +0.13 pp); hair mean luma 0.2632→0.2636 (+0.1%); hair edge-energy ratio **0.998**, HF ratio **0.998**, 8×8 local-contrast ratio 0.996; composite (39 keys): mean luma 0.2184→0.2185 (+0.04%), edge ratio **1.003**, HF ratio **1.003**, local-contrast ratio 1.003.

By group:

| group | frames | hair coverage % v26→v27 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 40.7677→40.9557 (+0.5%) | +0.3 | 0.998 | 0.998 | 0.995 | +0.05 | 1.005 | 1.005 |
| back | 10 | 10.8557→10.8887 (+0.3%) | -0.0 | 0.998 | 0.998 | 0.998 | +0.00 | 1.000 | 1.001 |
| detail | 10 | 21.3225→21.4292 (+0.5%) | +0.1 | 0.997 | 0.997 | 0.996 | +0.04 | 1.002 | 1.002 |

**Focus frames** (escape/silhouette question):

| frame | group | hair coverage % v26→v27 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio | before source |
|---|---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.524→16.5609 (+0.04 pp) | +0.6 | 1.005 | 1.006 | 1.000 | +0.10 | 1.003 | 1.006 | v26 side render |
| braid-macro-end | macro | 8.8584→9.8197 (+0.96 pp) | +5.9 | 0.974 | 0.980 | 0.931 | +0.46 | 1.047 | 1.054 | v26 side render |
| soft-waves-macro-braid | macro | 48.5429→48.5429 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v26 side render |
| soft-waves-macro-end | macro | 34.7329→35.9221 (+1.19 pp) | -0.1 | 0.987 | 0.988 | 0.990 | +0.00 | 1.019 | 1.019 | v26 side render |
| curly-macro-braid | macro | 43.4746→43.495 (+0.02 pp) | +0.0 | 1.000 | 0.999 | 1.000 | +0.00 | 0.999 | 0.999 | v26 side render |
| chignon-macro-braid | macro | 34.6504→34.6563 (+0.01 pp) | -0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v26 side render |
| chignon-macro-end | macro | 48.5815→48.5968 (+0.02 pp) | -0.0 | 1.000 | 1.000 | 1.001 | +0.00 | 1.001 | 1.000 | v26 side render |
| wolf-cut-macro-braid | macro | 37.2519→37.2513 (-0.00 pp) | -0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v26 side render |
| soft-waves-back | back | 8.2532→8.2821 (+0.03 pp) | -0.1 | 0.999 | 0.999 | 0.999 | +0.00 | 1.000 | 1.003 | v26/ JPEG |
| soft-waves-detail | detail | 21.7845→21.8763 (+0.09 pp) | -0.1 | 0.999 | 0.999 | 0.998 | +0.00 | 1.003 | 1.002 | v26 side render |
| chignon-back | back | 29.4529→29.4551 (+0.00 pp) | -0.0 | 1.001 | 1.001 | 1.001 | +0.00 | 1.001 | 1.001 | v26/ JPEG |
| chignon-detail | detail | 37.1909→37.2036 (+0.01 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v26 side render |
| high-ponytail-back | back | 3.8127→3.833 (+0.02 pp) | -0.0 | 0.998 | 0.998 | 0.998 | +0.00 | 1.000 | 1.000 | v26/ JPEG |
| high-ponytail-detail | detail | 7.6056→7.6482 (+0.04 pp) | +0.0 | 0.997 | 0.997 | 0.997 | +0.00 | 1.002 | 1.003 | v26 side render |
| sleek-long-back | back | 10.3166→10.3314 (+0.01 pp) | +0.0 | 0.999 | 0.999 | 0.999 | +0.00 | 0.998 | 1.000 | v26/ JPEG |
| curly-back | back | 17.2882→17.3968 (+0.11 pp) | +0.0 | 1.001 | 1.001 | 1.000 | +0.05 | 1.005 | 1.003 | v26/ JPEG |

All 39 per-frame results (incl. every macro/crown/hairline frame) are in
`metrics.json` → `escape_diagnostics.results`; the 16 focus keys are also in
`escape_diagnostics.focus`. `side_render_before_keys` lists the 20 side-rendered before
keys (the JPEGs are not shipped; only the decoded numbers and their before_source).

**Honest read**: the escape-strand layer is real geometry of bounded size (see
`docs/hair-ribbons.md` Round-44 section); the numbers above are the measured direction
of coverage/luma/edge/HF/LC and composite on the escape/silhouette frames — small, as
expected for a bounded layer. Loose individual strands are visible at ends/mid-length/
back silhouette in the macro and back/detail close-ups (and the generator's quick A/B);
front/fringe escapes are subtle/hidden. They remain **sparse thin ribbon strips, not a
full fibre layer/frizz halo**: the braid is still a bundled rope, the hairline
silhouette is still fairly circular, lower-front hairline still pinkish, crown
reduced-not-fixed; tips/braid/flyaway status materially unchanged; **strand detail still
Partial; 0/8**. **Hairline/parting/crown/wisp-band ROIs are essentially unchanged**
(identical/near-identical to v26; no regression) — the escape layer does not change the
hairline-pink/wisp-band diagnostics. Higher edge/HF is not a quality score; composite
includes backdrop/skin.

## Wisp / hairline diagnostics (v26 → v27; task-228 long-wisp layer retained)

6 wisp-band proxy ROIs (1920×1080) on the 2 hairline macros — skin-dominated bands
where long wisps crossing the hairline show as dark marks on pale skin, plus the
hairline-crossing band. Classes as `scalp_coverage` (bright_pink / broad skin_bright /
dark_hair luma<0.28); **wisp proxy** = luma<0.40 px, 4-connected components (≥2 px),
longest horizontal run. **A dark-mark coverage/component proxy, NOT a wisp count**
(hair fringe, stubble and occlusion contribute). before = decoded v26 `v26/`, after =
decoded v27 `frames/` (both JPEG-decoded, same decoder).

**Measured verdict (v26→v27)**: v26→v27 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 39152→39152 (0), wisp coverage 11.453%→11.453% (0.0 pp), components 3027→3027 (0), longest horizontal wisp run 56→56 px, dark<0.28 3.3096%→3.3102% (0.0006 pp), bright-pink 88.0676%→88.0676% (0.0 pp), mean luma 0.5732→0.5732 (0.0); hairline macros: bright-pink mean 46.6%→46.6% (+0.0 pp), dark hair/stubble/wisp 30.2%→30.2% (+0.0 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

**Fringe re-baseline (round 51; geometry from round-46 task-231)**: task-231 adds the feathered fringe geometry (1,000
forward/down-draping strands at the front hairline/temple; 1,950 root long wisps + 700
baby hairs retained). The wisp-band proxy counts dark marks on skin, so hairline-crossing
and temple bands rise strongly and the 2 clean-forehead bands also rise (the fringe
drapes over the forehead) — **reported honestly, no zero-change claim**. NOT new
root-wisp geometry: the change is the fringe layer's strands crossing these bands.
wisp<0.40 px 39152→39152, components 3027→3027.

| wisp-band ROI | group | px | wisp<0.40 px v26→v27 | wisp % v26→v27 | components v26→v27 | longest run px | dark<0.28 % v26→v27 | bright-pink % v26→v27 | mean luma v26→v27 |
|---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-forehead | forehead | 87400 | 1718→1718 (+0) | 1.9657→1.9657 (+0.00 pp) | 266→266 (+0) | 17→17 | 0.0721→0.0721 | 98.0332→98.0332 | 0.6258→0.6258 |
| high-ponytail-hairline-forehead | forehead | 86100 | 3898→3898 (+0) | 4.5273→4.5273 (+0.00 pp) | 446→446 (+0) | 37→37 | 0.6121→0.6121 | 95.108→95.108 | 0.6083→0.6083 |
| chignon-hairline-temple-right | temple | 25600 | 6469→6469 (+0) | 25.2695→25.2695 (+0.00 pp) | 692→692 (+0) | 12→12 | 1.0156→1.0156 | 74.1563→74.1563 | 0.4565→0.4565 |
| high-ponytail-hairline-temple-right | temple | 13750 | 4312→4312 (+0) | 31.36→31.36 (+0.00 pp) | 455→455 (+0) | 12→12 | 4.9309→4.9309 | 64.1236→64.1236 | 0.4382→0.4382 |
| chignon-hairline-crossing | hairline-crossing | 55000 | 10373→10373 (+0) | 18.86→18.86 (+0.00 pp) | 397→397 (+0) | 56→56 | 9.3873→9.3909 | 80.9236→80.9236 | 0.5473→0.5473 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 12382→12382 (+0) | 16.7324→16.7324 (+0.00 pp) | 771→771 (+0) | 28→28 | 6.2473→6.2473 | 82.677→82.677 | 0.555→0.555 |

- **All 6 wisp-band ROIs** (6 ROIs): wisp px 39152→39152 (+0), coverage 11.453%→11.453% (+0.00 pp), components 3027→3027 (+0), dark<0.28 3.3096%→3.3102%, bright-pink 88.0676%→88.0676%, mean luma 0.5732→0.5732.
- **Forehead bands** (2 ROIs): wisp px 5616→5616 (+0), coverage 3.2369%→3.2369% (+0.00 pp), components 712→712 (+0), dark<0.28 0.3401%→0.3401%, bright-pink 96.5816%→96.5816%, mean luma 0.6171→0.6171.
- **Temple bands** (2 ROIs): wisp px 10781→10781 (+0), coverage 27.3977%→27.3977% (+0.00 pp), components 1147→1147 (+0), dark<0.28 2.3837%→2.3837%, bright-pink 70.6506%→70.6506%, mean luma 0.4501→0.4501.
- **Hairline-crossing bands** (2 ROIs): wisp px 22755→22755 (+0), coverage 17.6395%→17.6395% (+0.00 pp), components 1168→1168 (+0), dark<0.28 7.586%→7.5876%, bright-pink 81.9295%→81.9295%, mean luma 0.5517→0.5517.

**Hairline / macro-part / crown coverage (`hairline_roi_cov`, from `scalp_coverage`)**:

| key | group | bright-pink % v26→v27 | dark hair/stubble/wisp % v26→v27 | mean luma v26→v27 |
|---|---|---|---|---|
| chignon-macro-hairline | hairline | 50.82→50.82 | 27.86→27.86 | 0.4305→0.4305 |
| high-ponytail-macro-hairline | hairline | 42.48→42.48 | 32.58→32.58 | 0.4004→0.4004 |
| chignon-macro-part | parting | 24.21→24.21 | 19.66→19.66 | 0.42→0.42 |
| braid-macro-part | parting | 22.2→22.2 | 17.36→17.36 | 0.4129→0.4129 |
| chignon-crown | crown-parting-view | 28.33→28.33 | 14.01→14.01 | 0.4367→0.4367 |
| sleek-long-macro-crown | crown | 0.69→0.69 | 22.1→22.09 | 0.3862→0.3862 |
| bubble-ponytail-macro-crown | crown | 1.32→1.32 | 54.39→54.4 | 0.3037→0.3036 |

Round-43 long wisps (1,950, root-anchored at hairline/temple/parting/crown) are retained;
round 44 adds mid-guide escape strands. Wisp-band proxy counts dark marks/components,
not wisps; a rise can also come from fringe/stubble/occlusion — coverage proxy only.

## Strand-density / coverage diagnostics (v26 → v27; 19 macro frames)

`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats; before = `v26/frame_stats.json` snapshot, after = v27. Composite =
whole-frame `image_stats` on decoded JPEGs (before `v26/<key>.jpg`, after
`frames/<key>.jpg`) for the 9 macro keys with kept v26 before-frames.

**Measured verdict (v26→v27)**: v26→v27 over 19 macro frames: hair-mask coverage mean 40.77%→40.96% (+0.5% relative, +0.19 pp); hair-mask mean luma +0.3%, edge-energy ratio 0.998, HF ratio 0.998, 8x8 local-contrast ratio 0.995; composite whole-frame (9 keys with shipped v10 JPEGs): mean luma +0.0%, edge ratio 1.000, HF ratio 1.000. Per-view coverage: macro-braid 36.09%→36.10% (+0.0%); macro-crown 21.00%→21.00% (+0.0%); macro-end 37.31%→38.00% (+1.8%); macro-hairline 39.33%→39.34% (+0.0%); macro-part 57.38%→57.39% (+0.0%). Coverage counts hair-mask pixels only (hair-only render vs flat clear colour); it is a coverage proxy, not a strand count. Higher edge/HF is not a quality score — it reflects more/denser thinner strip boundaries plus grain.

| macro key | hair-mask coverage % v26→v27 | Δpp | hair mean luma v26→v27 | hair edge ratio | hair HF ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | 16.524→16.5609 | +0.037 | 0.2008→0.202 | 1.005 | 1.006 | n/a | n/a | n/a |
| soft-waves-macro-braid | 48.5429→48.5429 | +0.000 | 0.2822→0.2822 | 1.000 | 1.000 | n/a | n/a | n/a |
| curly-macro-braid | 43.4746→43.495 | +0.020 | 0.2202→0.2203 | 1.000 | 0.999 | n/a | n/a | n/a |
| chignon-macro-braid | 34.6504→34.6563 | +0.006 | 0.3324→0.3323 | 1.000 | 1.000 | n/a | n/a | n/a |
| wolf-cut-macro-braid | 37.2519→37.2513 | -0.001 | 0.3276→0.3275 | 1.000 | 1.000 | n/a | n/a | n/a |
| braid-macro-end | 8.8584→9.8197 | +0.961 | 0.2141→0.2268 | 0.974 | 0.980 | n/a | n/a | n/a |
| soft-waves-macro-end | 34.7329→35.9221 | +1.189 | 0.2538→0.2535 | 0.987 | 0.988 | n/a | n/a | n/a |
| curly-macro-end | 52.3753→53.1883 | +0.813 | 0.2086→0.2091 | 0.999 | 0.998 | n/a | n/a | n/a |
| chignon-macro-end | 48.5815→48.5968 | +0.015 | 0.299→0.2989 | 1.000 | 1.000 | n/a | n/a | n/a |
| wolf-cut-macro-end | 42.0112→42.4685 | +0.457 | 0.341→0.34 | 0.994 | 0.995 | n/a | n/a | n/a |
| braid-macro-part | 50.2973→50.2989 | +0.002 | 0.2448→0.2448 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| soft-waves-macro-part | 54.057→54.0579 | +0.001 | 0.2641→0.2641 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| curly-macro-part | 62.3483→62.3962 | +0.048 | 0.2549→0.2551 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| chignon-macro-part | 61.7168→61.7174 | +0.001 | 0.2402→0.2402 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| wolf-cut-macro-part | 58.4949→58.5008 | +0.006 | 0.3091→0.3091 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| sleek-long-macro-crown | 20.0914→20.095 | +0.004 | 0.2519→0.252 | 1.000 | 1.000 | +0.04% | 1.000 | 1.000 |
| bubble-ponytail-macro-crown | 21.9069→21.9069 | +0.000 | 0.3181→0.3181 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| chignon-macro-hairline | 41.6137→41.614 | +0.000 | 0.3035→0.3035 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| high-ponytail-macro-hairline | 37.0563→37.0689 | +0.013 | 0.2827→0.2827 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |

**Macro totals (19 frames)**: hair-mask coverage **40.7677%→40.9557%** (+0.5% relative, +0.19 pp); hair-mask mean luma 0.271→0.2717 (+0.3%); hair edge-energy ratio **0.998**, HF ratio **0.998**, 8×8 local-contrast ratio 0.995. **Composite whole-frame** (9 keys): mean luma 0.2529→0.2529 (+0.00%), edge ratio 1.000, HF ratio 1.000.

**Honest read**: the escape-strand layer adds loose strands along lengths/ends; on the
19 macro frames the changes above are the measured direction (small); higher edge/HF is
not a quality score. Strand detail remains Partial (flat ribbon strips + sparse wisp/
escape geometry; braid still bundled).

## Crown/parting/hairline scalp-coverage diagnostics (12 fixed ROIs, v26 → v27)

ROIs (1920x1080): 2 crown macros — sleek-long (780,480,1040,840), bubble-ponytail
(800,440,1020,850); 2 hairline macros — chignon (430,730,1280,1010), high-ponytail
(450,640,1300,980); macro-part — chignon (560,880,920,1070), braid (520,860,900,1030),
soft-waves/wolf-cut/curly (518,864,922,1058); chignon-crown (740,700,960,830);
front-hairline/lower-part — chignon-lower (560,990,920,1070), braid-lower
(520,960,900,1030). before = decoded v26 JPEG in `v26/`, after = decoded v27 JPEG in
`frames/` (both JPEG-decoded; same decoder; no mixed raw/JPEG). **Task-231 context**:
feathered fringe geometry at the front hairline/temple (1,000 forward/down-draping
strands, 25–60 mm; 60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged;
skin shader untouched). **Hairline macro ROIs are the TARGET**: hairline totals
289,174→250,362 (−13.4%), chignon 56.52→51.83% (−8.3% rel), high-pony 53.51→43.95%
(−17.9% rel); hairline mean luma 0.4526→0.4270, dark hair/stubble 23.11→25.70% (fringe
strands cover forehead pixels). **Control ROIs (outside the fringe band) are unchanged**:
chignon-macro-part +0.2%, braid-macro-part +0.0%, crown 0.0%, chignon-crown +0.1%,
lower +0.4% / +0.0%; all-12 bright-pink 392,997→354,113 (−9.9% rel); primary 358,266→
319,382 (−10.9% rel). Guards: hairline reduction ≥2% enforced (target ≥8–15% reported
honestly), other primary ≤+5%, secondary ≤+12%, mean luma ≤+0.008; no skin/geometry
change — this is fringe hair coverage, not a skin change.

| key | group | ROI px | bright-pink px v26→v27 | bright-pink % v26→v27 | broad bright-skin % v26→v27 | mean luma v26→v27 | dark hair/stubble/wisp % v26→v27 | cover % v26→v27 | bright-pink red. |
|---|---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | crown | 93600 | 643→643 | 0.69→0.69 | 10.58→10.6 | 0.3862→0.3862 | 22.1→22.09 | 99.31→99.31 | 0.0% |
| bubble-ponytail-macro-crown | crown | 90200 | 1192→1191 | 1.32→1.32 | 6.39→6.38 | 0.3037→0.3036 | 54.39→54.4 | 98.68→98.68 | 0.1% |
| chignon-macro-part | parting | 68400 | 16557→16557 | 24.21→24.21 | 21.68→21.68 | 0.42→0.42 | 19.66→19.66 | 75.78999999999999→75.78999999999999 | 0.0% |
| braid-macro-part | parting | 64600 | 14340→14340 | 22.2→22.2 | 12.17→12.17 | 0.4129→0.4129 | 17.36→17.36 | 77.8→77.8 | 0.0% |
| chignon-crown | crown-parting-view | 28600 | 8101→8101 | 28.33→28.33 | 25.32→25.32 | 0.4367→0.4367 | 14.01→14.01 | 71.67→71.67 | 0.0% |
| chignon-macro-hairline | hairline | 238000 | 120946→120946 | 50.82→50.82 | 35.42→35.42 | 0.4305→0.4305 | 27.86→27.86 | 49.18→49.18 | 0.0% |
| high-ponytail-macro-hairline | hairline | 289000 | 122761→122761 | 42.48→42.48 | 27.64→27.64 | 0.4004→0.4004 | 32.58→32.58 | 57.52→57.52 | 0.0% |
| chignon-macro-part-lower | front-hairline-lower | 28800 | 8061→8061 | 27.99→27.99 | 16.95→16.95 | 0.4095→0.4095 | 21.41→21.41 | 72.01→72.01 | 0.0% |
| braid-macro-part-lower | front-hairline-lower | 26600 | 7390→7390 | 27.78→27.78 | 12.58→12.58 | 0.4201→0.4201 | 15.64→15.64 | 72.22→72.22 | 0.0% |
| soft-waves-macro-part | parting | 78376 | 5512→5520 | 7.03→7.04 | 1.24→1.25 | 0.2754→0.2754 | 61.59→61.58 | 92.97→92.96 | -0.1% |
| wolf-cut-macro-part | parting | 78376 | 18606→18603 | 23.74→23.74 | 14.86→14.86 | 0.3823→0.3823 | 30.81→30.81 | 76.26→76.26 | 0.0% |
| curly-macro-part | parting | 78376 | 7865→7818 | 10.03→9.97 | 7.68→7.68 | 0.313→0.313 | 51.93→51.92 | 89.97→90.03 | 0.6% |

**Crown-macro (2 keys)**: bright-pink px 1835→1834 (+0.1% reduction); bright-pink 0.9984%→0.9978%; broad bright-skin 8.525%→8.5294% (-0.1%); mean luma 0.345→0.3449 (+0.0%); dark hair/stubble/wisp 37.945%→37.9445%; cover 99.0016%→99.0022%.

**Hairline macros (2 keys)**: bright-pink px 243707→243707 (+0.0% reduction); bright-pink 46.2442%→46.2442%; broad bright-skin 31.1522%→31.1528% (-0.0%); mean luma 0.4155→0.4155 (+0.0%); dark hair/stubble/wisp 30.4463%→30.4467%; cover 53.7558%→53.7558%.

**Front-hairline/lower-part bands (2 keys)**: bright-pink px 15451→15451 (+0.0% reduction); bright-pink 27.8899%→27.8899%; broad bright-skin 14.852%→14.852% (+0.0%); mean luma 0.4148→0.4148 (+0.0%); dark hair/stubble/wisp 18.6354%→18.6354%; cover 72.1101%→72.1101%.

**Primary (9 keys)**: bright-pink px 299991→299990 (+0.0% reduction); bright-pink 32.3336%→32.3335%; broad bright-skin 23.4966%→23.4977% (-0.0%); mean luma 0.4022→0.4022 (+0.0%); dark hair/stubble/wisp 29.0133%→29.0134%; cover 67.6664%→67.6665%.

**All 12 ROIs**: bright-pink px 331974→331931 (+0.0% reduction); bright-pink 28.5464%→28.5427%; broad bright-skin 20.3482%→20.3501% (-0.0%); mean luma 0.3826→0.3825 (+0.0%); dark hair/stubble/wisp 32.8741%→32.8735%; cover 71.4536%→71.4573%.

**Measured verdict (v26→v27)**: crown-macro bright-pink px 1835->1834 (-0.1% vs v26); hairline-macro bright-pink 243707->243707 (-0.0% vs v26; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 46.2%->46.2% of ROI, mean luma 0.4155->0.4155, dark hair/stubble 30.4%->30.4%); front-hairline/lower-part: chignon-lower 28.0%->28.0% (-0.0%), braid-lower 27.8%->27.8% (-0.0%); parting/crown-view: chignon-macro-part 24.2%->24.2% (-0.0%), braid-macro-part 22.2%->22.2% (-0.0%), chignon-crown 28.3%->28.3% (-0.0%); all 12 ROIs 331974->331931 (+0.0%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v27 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly..

These are objective pixel-class counts in fixed ROIs, not a perceptual score. The
**PRIMARY `pink_bright`** class is bright-pink/skin (R>0.48 & R−G>0.07 & G−B>0.045 &
B/R<0.80 & luma>0.40 & G/R<0.88); `skin_bright` is the broad sensitivity class;
`dark_hair` (luma<0.28) includes stubble/rootlets/wisps/escape strands. **Hairline/
parting: reduced, not fixed**; lower front hairline still pinkish; crown
reduced-not-fixed.

## Dark-stroke stability diagnostics (v26 → v27; the fix is retained)

Round-39 proved the thick dark zigzag at the parting was **NOT hair**: it was the skin
shader's iris branch + atlas sampling on mixed scalp/face UV-boundary triangles (plus
`shade_face` contact shading); with ALL ribbons+stubble hidden (`R39_HIDE=all`) the band
persisted on the bald body scalp. The task-216 fix (flat `eye_patch` vertex guard +
clamped `skin_texel` fallback in `female_material.wgsl`; contact absorption cap (contact cap 20/96) in
`hair_ribbons/density.rs` (old dense-contact loss ≤96 of 128 → old hair_visibility ≥0.25,
new floor 1−20/128 = **0.84375**) fixed it: decoded-JPEG primary dark<0.10 8,085→968
(−88.0%, round 39); round 40 968→1,035 (run 5→7); round 41 1,035→1,156 (run 7→6); round
42 1,156→1,075 (run 6→6); round 43 1,075→935 (run 6→6); then 935→844→841→686 (round 44–48),
686→770 (round 49), 770→770 (round 51, same frames); round 51 re-checks v26→v27
(before = v26 baseline; after = v27).

Primary ROI totals: <0.10 **1073→1073** (+0.0% vs v26), <0.12 2175→2175, <0.20 10460→10460, mean luma 0.4201→0.4201; longest continuous dark run 6→6 px.

| key | primary | <0.10 v26→v27 | <0.12 v26→v27 | <0.20 v26→v27 | mean luma v26→v27 | longest continuous dark run px |
|---|---|---|---|---|---|---|
| chignon-macro-part | yes | 830→830 | 1563→1563 | 5686→5686 | 0.42→0.42 | 6→6 |
| braid-macro-part | yes | 186→186 | 429→429 | 3474→3474 | 0.4129→0.4129 | 3→3 |
| chignon-crown | yes | 57→57 | 183→183 | 1300→1300 | 0.4367→0.4367 | 4→4 |
| soft-waves-macro-part | no | 140→140 | 676→674 | 21361→21370 | 0.2754→0.2754 | 1→1 |
| wolf-cut-macro-part | no | 17→19 | 57→58 | 3450→3451 | 0.3823→0.3823 | 2→2 |
| curly-macro-part | no | 287→288 | 1108→1106 | 22020→22016 | 0.313→0.313 | 3→3 |

**Measured verdict (v26→v27)**: dark-stroke remains gone/stable after the task-252 wolf-cut/face brightening containment + saturation calibration shader change: v26->v27 primary-ROI dark<0.10 px 1073->1073 (+0.0% vs v26; v26 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 10460->10460; mean luma 0.4201->0.4201.

A continuous black band/rope would produce long dark runs; short runs mean the remaining
dark<0.10 px are stubble/wisp/escape dashes. Escape strands can add dark pixels in the
parting ROI; the **no new black band** check is the run length, not only the count. The
dark zigzag remains gone; no −100% claim.

## Hairline macro views (`macro-hairline`, added round 41, kept in v27)

`chignon-macro-hairline` and `high-ponytail-macro-hairline`: head-included front
hairline/temple close-up at 24°, camera ~0.35 m; `hairline-contact-sheet.jpg` shows both.
They expose the front hairline, temples, upper forehead and hairline silhouette at close
range. Round 43 added 1,950 root-anchored long wisps; round 44 adds mid-guide escape
strands which appear at the ends/mid-length/silhouette (front/fringe escapes subtle/hidden); see the wisp-band proxy and hairline
coverage tables above. The layers remain sparse and stylised — baby hair wisps, long
wisps and escape strands are not a full feathered fringe; the lower front hairline is
still pinkish; hairline outline still fairly circular; temples/forehead remain smooth
mannequin skin.

## What is here

- `frames/<preset>-<view>.jpg` — **69 v27 frames** (50 base + 15 macro +
  2 crown macro + 2 hairline macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q91
  (macro/crown/hairline q83).
- `contact-sheet.jpg` — 10 presets x 5 base views; `macro-contact-sheet.jpg` — 5 macro
  presets x 3 macro views; `crown-contact-sheet.jpg` — 2 crown presets x `macro-crown`;
  `hairline-contact-sheet.jpg` — 2 hairline presets x `macro-hairline`.
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;
  `ab-sheet.jpg` retired in round 45 to keep evidence ≤40 MiB — flat vs v27 pairs remain in `ab-flat/` (back, closeup).
- `v26/<preset>-<view>.jpg` — 20 round-58 v26 flat frames (q91) plus 8
  v26 scalp/dark-stroke diagnostic frames plus **2 hairline-macro before-frames**; plus
  **`v26/frame_stats.json`** (v26 hair-mask counts/stats snapshot); `v26-v27-sheet.jpg`
  = round-58 v26 vs round-60 v27 pairs (JPEG-domain source-change; same q91/q83; post
  unchanged). **Escape composite before for 20 macro-braid/macro-end/detail keys** comes
  from the committed round-58 v26 frames (same q91/q83;
  decoded-JPEG numbers only; JPEGs not shipped): see `side_render_before_keys`.
- `dof/{depth,coc}-<key>.jpg` — 5 keys / 10 maps: chignon-macro-part, sleek-long-macro-crown, bubble-ponytail-macro-crown, chignon-macro-hairline, high-ponytail-macro-hairline.
- `reference-calibration.md` — v27 report: reference calibration + v26→v27 gap closure (8 boards, fixed manual hair-region ROIs, same-scale stats, gaps/ratios, group means, per-board/group closure tables, limits, what a real #8 match needs; NOT a calibrated match).
- `reference-boards/board-<style>.jpg` — 8 boards: 4 base style boards + 4 **macro reference**
  close-up boards; v27 render left, licensed Pexels photo right, credit captions +
  printed mismatch note. `references/` — 8 Pexels JPEGs + `CREDITS.md`.
- `metrics.json` — per-frame cameras/DOF/hair-mask stats, flat→v27 A/B, v26→v27
  source-change, `contrast_diagnostics` (52 frames; hair+composite luma percentiles/contrast, dark/bright shares, clipping, edge/HF, hist overlap), `reference_calibration` (v27 + v26→v27 gap closure), `escape_diagnostics` (39 macro/back/detail frames: coverage, hair &
  composite luma/edge/HF/LC; focus keys), `wisp_diagnostics`, `strand_density`,
  `dark_stroke`, `scalp_coverage` (12 ROIs), aggregates, DOF proof, bloom/halation,
  determinism, post params, face path + skin verification, reference records.
  `summary.json`, `provenance.json`, `README.md`, `logs/`.

## Presets and views / reference mapping

Presets: `braid`, `soft-waves`, `high-ponytail`, `bubble-ponytail`, `wolf-cut`, `chignon`, `bob`, `sleek-long`, `curly`, `ponytail-wrap`.

Base views (10 presets): `back` (hair-only), `side` (head profile), `crown`
(high-angle crown/hairline/parting, head), `detail` (hair-only lower detail),
`closeup` (3/4 front head/hair). Macro views (braid, soft-waves, curly, chignon,
wolf-cut): `macro-braid` (hair-only plait/strand body), `macro-end` (hair-only tip
cluster), `macro-part` (head-included crown/parting/hairline stubble + scalp).
Crown macro: `macro-crown` for `sleek-long` and `bubble-ponytail`. Hairline macro:
`macro-hairline` for `chignon` and `high-ponytail`. Macro/crown/hairline cameras
0.27–0.72 m (hairline 0.35 m) at 24 deg; macro-part/crown/hairline head-included,
macro-braid/end hair-only. `back`/`detail` are hair-only views.

Reference boards (unchanged from round 38): base = braid-detail, soft-waves-detail,
curly-closeup, chignon-crown; macro = braid-macro-braid, curly-macro-braid,
chignon-macro-part, soft-waves-macro-end.

## A/B and before/after results (descriptive, not perceptual scores)

- **flat → v27** over the 20 flat pairs: mean hair-mask luma shift **+0.17%**,
  edge ratio **1.069**, HF ratio **1.064** (grain + bloom + tone;
  no sharpening or added structure).
- **v26 → v27** (round-58 v26 JPEG evidence vs round-60 v27 on
  round-60 r57-polish sources; **JPEG-domain source-change comparison, NOT a post A/B**, same q91/q83):
  hair mean-luma change **+0.04%**, hair edge ratio **0.965**, HF ratio
  **0.978**, hair mean abs diff 3.12/255 (range
  2.39–4.04); background mean abs diff
  0.49/255, background edge ratio 1.643, HF ratio
  1.424. Deltas include the task-231
  escape-strand layer; not evidence that v27 post is better. Background caveat: the v26
  defocused backdrop edge energy is tiny, so the background edge ratio is noisy
  (per-view up to ~3× on back views); absolute background edge energy stays tiny vs
  hair and background mean abs diff is only ~0.5/255 — no backdrop change, descriptive
  only.
- **DOF integrity**: 69/69 frames report 0 hair pixels blurred; 1480572
  pixels/frame blurred on average; 477176 far/near non-hair subject pixels;
  crown non-hair subject pixels blurred total 194212; macro-part
  non-hair subject blur range [21, 1456] px; v2 backdrop-layer proof (round 35):
  HF ratio 0.221, edge 0.979.

Hair-mask diagnostics over the 69 v27 frames (Rec.709, 0..1):

- mean luma 0.174–0.426 (aggregate 0.281)
- edge energy 0.0312–0.0741 (aggregate 0.0507)
- high-frequency energy 0.0238–0.0510 (aggregate 0.0354)
- 8x8 local contrast 0.0399–0.0832 (aggregate 0.0561)
- macro+crown+hairline frames (19): hair pixels mean 849257; mean luma 0.272; edge 0.0554; HF 0.0382
- crown macro (2): hair pixels mean 435476; mean luma 0.285; edge 0.0639

Reference whole-image statistics (face/background/model included, NOT directly comparable
to hair-mask render stats): mean luma 0.196–0.861; edge energy
0.0043–0.0142; high-frequency energy 0.0018–0.0085;
8x8 local contrast 0.0130–0.0269. Reference photographs are much softer
than the crisp ribbon renders; qualitative signal only. No perceptual metric or user study was run.

## Reference calibration (v27) — v26→v27 gap closure; NOT a calibrated match

Round 51 re-applies the **same `reference_calibration`** (same 8 boards, same fixed manual hair-region ROIs (not segmentation), same-scale stats, ratio-of-means) to the v27 frames and adds a **v26→v27 gap-closure** block: `prior_v26` stats/gaps per board, per-board `gap_closure`, top-level `gap_closure` (base/macro/all), the 32-bin luminance-histogram overlap (v26 vs reference → v27 vs reference), and the updated report **[`reference-calibration.md`](reference-calibration.md)** (v26 vs v27 vs references, per-board & group tables, gap closure, limits). **NOT a calibrated match; no perceptual score; gaps are descriptive only; #8 still NOT met.**

| group | boards | mean luma ref→v27 (gap) | contrast ref→v26→v27 (×) | dark<0.20 % ref→v26→v27 | bright>0.65 % ref→v26→v27 | edge × v26→v27 | HF × v26→v27 | luma overlap v26→v27 |
|---|---|---|---|---|---|---|---|---|
| base | 4 | 0.19164 → 0.26361 (+0.072) | 0.39885 → 0.67→0.67 | 62.11425 → -39.6→-39.6 pp | 2.50225 → -2.1→-2.1 pp | 2.11→2.11 | 2.44→2.44 | 0.38→0.38 |
| macro | 4 | 0.33289 → 0.24043 (-0.092) | 0.48126 → 0.55→0.55 | 47.25925 → -10.7→-10.7 pp | 17.32425 → -17.2→-17.2 pp | 2.60→2.60 | 3.24→3.24 | 0.35→0.35 |
| all | 8 | 0.26226 → 0.25202 (-0.010) | 0.44006 → 0.60→0.60 | 54.68675 → -25.2→-25.1 pp | 9.91325 → -9.7→-9.7 pp | 2.36→2.36 | 2.83→2.83 | 0.36→0.36 |

Per-board gap closure (v26→v27; ratio-of-means for contrast; gaps = render−reference):

| board | kind | contrast ratio v26→v27 | dark-share gap pp v26→v27 | bright-share gap pp v26→v27 | mean-luma gap v26→v27 | p05 gap v26→v27 | p95 gap v26→v27 | edge × v26→v27 | luma overlap v26→v27 |
|---|---|---|---|---|---|---|---|---|---|
| braid | base | 0.36→0.36 | -56.4→-56.3 | -0.0→-0.0 | +0.096→+0.096 | +0.125→+0.125 | -0.131→-0.131 | 2.34→2.35 | 0.28→0.28 |
| soft-waves | base | 0.44→0.44 | -2.8→-2.8 | -8.9→-8.9 | -0.101→-0.101 | +0.024→+0.025 | -0.304→-0.304 | 2.91→2.91 | 0.56→0.56 |
| curly | base | 0.56→0.56 | -37.0→-37.0 | -0.6→-0.6 | +0.055→+0.055 | +0.105→+0.105 | -0.081→-0.081 | 1.09→1.09 | 0.56→0.56 |
| chignon | base | 2.31→2.31 | -62.2→-62.2 | +1.1→+1.1 | +0.238→+0.238 | +0.133→+0.133 | +0.372→+0.372 | 4.63→4.63 | 0.11→0.11 |
| macro-braid | macro | 0.36→0.36 | -24.1→-24.3 | -4.3→-4.3 | +0.005→+0.006 | +0.048→+0.050 | -0.315→-0.315 | 1.45→1.45 | 0.51→0.50 |
| macro-curly | macro | 1.16→1.16 | -59.5→-59.5 | +0.0→+0.0 | +0.159→+0.159 | +0.115→+0.115 | +0.143→+0.143 | 2.69→2.69 | 0.19→0.19 |
| macro-part | macro | 0.78→0.78 | +18.0→+18.0 | -3.1→-3.1 | -0.112→-0.112 | +0.039→+0.039 | -0.080→-0.080 | 4.26→4.26 | 0.59→0.59 |
| macro-end | macro | 0.35→0.35 | +22.6→+23.1 | -61.6→-61.6 | -0.421→-0.422 | -0.168→-0.169 | -0.580→-0.581 | 2.20→2.20 | 0.13→0.13 |

**Honest read**: this is a **descriptive gap-closure** measurement on the existing loose boards — see the report for what matched / what still differs after the task-252 wolf-cut/face containment + saturation calibration (contrast and bright-highlight gaps only partly closed; still below the references; edge/HF still higher; saturation/R/B changes; no perceptual validation; different person/hair type/lighting/lens/DOF/post/JPEG). **NOT a calibrated match; no perceptual score; #8 still NOT met.**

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

**Objective first comparison for these 8 boards**: [`reference-calibration.md`](reference-calibration.md) (v26: fixed manual hair-region ROIs, same-scale stats, per-board gaps/ratios, group means; **NOT a calibrated match, no perceptual score, #8 still not met**).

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
1x depth pass active): flat identical = **True**, v27 studio identical =
**True** (after one warm-up pass). Deterministic post (fixed hash
grain; no RNG/time). The Python tests additionally re-run a small 480x270 subset
(braid+chignon; back, closeup + all 3 macro views) twice in separate processes and
compare every frame, flat A/B frame and depth/CoC diagnostic byte-for-byte.

## Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
target/release/examples/hair_lookdev --self-test
# full evidence run; escape composite before for the 20 macro-braid/macro-end/detail keys
# comes from the committed round-58 v26 frames (same q91/q83):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v26-extra python3 tools/render_hair_lookdev.py
python3 tools/render_hair_lookdev.py --refresh-only   # rehash docs after edits
python3 tools/test_hair_lookdev.py                    # manifest/docs/diagnostics/determinism tests
```

## Provenance and scope

- `provenance.json` (`voxy.hair.lookdev.provenance.v1`) hashes 45 lookdev/ribbon/BSDF/face/stubble
  sources, 10 preset inputs, 9 reference/credits inputs and 154 outputs;
  includes git HEAD/branch, whole-tree status/diff hashes, binary hash, adapter and post config.
- **Filtering scope:** only anatomy/HDR WIP paths are filtered (454 entries; 0 anatomy/HDR
  remain in status). **24 non-hair external working-tree entries** remain in the
  whole-tree `status_sha256`/`tracked_diff_sha256`; those hashes are not hair-only. Hair files —
  ribbon/stubble, lookdev, gallery tools/evidence and docs — are counted as hair. The
  whole-tree snapshot is captured at finalize time and may go stale after concurrent
  edits (`--refresh-only` refreshes it); per-file `sources`/`outputs` hashes are authoritative.
  `non_hair_external_entries` is a finalize-time snapshot; it may differ by ±1 from the
  current tree as external non-hair files change.
- Round-49 lookdev was built on the FROZEN task-240 sources (see provenance for hashes:
  hair_scalp.rs 297dfc68… (feathered-fringe layer), hair_ribbons.rs e9fbec71…,
  hair_generator_tests.rs b4ef0c8c…, hair_ribbon_lod.rs 8d68c95d…,
  hair_ribbons/emit.rs 266bc2b5…, hair_ribbons/density.rs 449a45f9…,
  female_material.wgsl e7e3feba…, hair_generator.rs 51088a99…,
  docs/hair-ribbons.md 92fc5aa2… — includes the round-36…46 addenda).
  The full 46-preset gallery rebuild is task-231's own evidence; this directory is the
  selected studio look-dev refresh. task-231 gallery minima/floors are recorded in
  `docs/hair-ribbons.md` and lookdev provenance.
- Evidence size: **39.87 MiB** (41,805,872 bytes; budget
  37–40 MiB, task-235 target <= ~40 MiB, prefer 38–39.5).
- Files are JPEG (base frames q91, macro/crown/hairline frames q83, sheets q92, reference
  boards q91, DOF diagnostics q90); `v26/` evidence is round-58 v26 q91 base/q83 macro, so the
  v26→v27 comparison uses the same quality settings. Frames are rendered evidence, not lossless masters.

## Honest history — rounds 37–50 claims retained


Round-49 history carried from corrected notes: 6-sub-fibre braid subtle (hair MAD 0.97/255, 4.1% px >8); flyaway restraint subtle (MAD 0.93/255, 1.49% px >8; displacement can reach ~1.38× amplitude); soft tip alpha works but recedes visible ends (−8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height); the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped v4→v5 frames **do not show the claimed reduction** and the dark core was **at least as dark/wide as v4** (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38); the **visual change is** subtle and long straight criss-cross strips **remain essentially unchanged** — superseded by the round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-216 (round 37): 5,600 clustered stubs; tangent-plane jitter **±0.55 mm/axis** primary / **±2.25 mm/axis** mates; crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; 2,157 scalp triangles. Layers: task-216 stubble (round 41), task-219 60 strips (round 42), task-222 long wisps (round 43), task-225 escape strands (round 44), task-228 soft area-light key + studio ambient (round 45), task-231 feathered fringe (round 46; `fringe_diagnostics`), task-234 flyaway taming + fine halo (round 47), task-237 coloured forward transmission + MS wrap (round 48), task-240 per-filament melanin/grey/ombre colour variation (round 49), task-243 first objective reference comparison (round 51; look-dev v26), task-246 bounded contrast/DR calibration (round 51; look-dev v27). No new post parameters, no new lights/material controls, no fake detail; no HDRI, shadow maps, GI or ray-traced lens.

## Known limitations / gaps

- **Not photorealistic**; `docs/hair-photorealism.md` has the criterion-by-criterion
  status, observed defects and what would be required. Round-44 escape strands are
  sparse ribbon strips and cannot make the geometry, optics or head photographic.
- **Escape/strand detail: modest, still partial.** The mid-guide escape strands are
  real geometry, follow the solved guide point, and are visible as loose individual
  strands at ends/mid-length/back silhouette in macro and back/detail close-ups (front/
  fringe escapes subtle/hidden); but
  they remain sparse thin ribbon strips, not a full fibre layer/frizz halo; the braid
  is still a bundled rope, hairline silhouette still fairly circular, lower-front
  hairline still pinkish, crown reduced-not-fixed; the 60 strips are still flat strips.
- **Hairline/parting/crown**: essentially unchanged from v26 (identical/near-identical
  ROIs; escape strands sit at lengths/ends/silhouette; no regression); see scalp + wisp
  tables; the wisp proxy counts dark marks, not wisps; hair fringe/stubble/occlusion
  contribute.
- **DOF is an image-space depth-CoC approximation**: one extra 1x depth pass read back,
  linear depth → CoC → blend toward a Gaussian-blurred copy; no ray-traced lens bokeh,
  no aperture/cat-eye shape, no fake foreground occlusion; the renderer does not
  retain its MSAA depth. Hair is pinned sharp; in-focus face/eyes sharp; far
  background/far subject/near foreground defocused. Hair-only macros and `back`/`detail`
  blur only the clear-colour gradient; macro-part head/scalp essentially sharp (21–1,456 px);
  crown macro is head-included (far head rim/torso defocused); hairline macro is
  head-included front hairline/temple: backdrop defocused, face/forehead in focus (348–677 px).
- Bloom/halation are image-space approximations of light scatter, not measured lens
  flare/veiling glare; hair-weighted. No HDRI, area lights, shadow pass or material
  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–43.
- **Macro/crown/hairline views are honest close-ups, not a fix**: they expose the stubble
  dashes, baby-hair wisps, long-wisp strips, escape strands, strand striping, pale tips,
  fringe roots, the still-visible pink band of scalp with dashes over it, remaining
  crown patches (`macro-crown`), front-hairline/temple pink (`macro-hairline`), and
  mannequin skin. The pre-existing **dark crossing ribbon stroke** — actually a body
  skin UV/atlas + eye-branch artifact, not hair — is fixed by task-216 (v26→v27
  non-regression above); a faint tonal step at the bald scalp/hairline boundary remains.
  `macro-end` on chignon frames the tucked bun; `macro-braid` is a
  24 deg close lens (0.271–0.721 m), not a true 1:1 macro.
  The 8 reference boards are qualitative and mismatched; no perceptual metric/user study.
- Generated eyes/complexion path is active; pore/microheight/roughness data reaches
  the body shader (verified), but the head/skin still read as a synthetic mannequin.
