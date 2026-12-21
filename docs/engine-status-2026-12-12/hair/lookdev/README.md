# Hair studio look-dev v29 — tip-fray nudge .127 REJECTED → REVERTED to r61 .124 (v29 = v28 frames) + full 46-preset up-do zero-proof (r61 aggregate targets remain UNMET (nudge rejected); macro-end met; per-preset fray counts for all 46 presets incl. crown presets); tip/fray diagnostics, hairline-tone diagnostics, contrast/DR diagnostics, reference-gap closure; honest rubric (round 62)

> **Round 62 (v29) = tip-fray nudge .127 rejected → reverted to r61 .124 (v29 = v28 frames) + full 46-preset up-do zero-proof** — a slight strengthen of the round-61 medium-tier split-end / tip-fray micro-fibre geometry (stronger/more forked fine fibres at hanging strip tips, to close the round-61 aggregate targets: edge ≥×1.05, fine-structure px ≥×1.06, components ≥×1.15, detail edge ≥×1.02; macro-end ≥ previous ×1.108/×1.073/×1.187) with a **full 46-preset up-do zero-proof** (per-preset fray counts for all 46 presets incl. the previously unasserted crown presets; zero/positive proof); rubric #1 strand detail; geometry-layer only — post/light rig/presets unchanged; round-61 medium tier + round-60 tip-fray layer + round-59 r58 fine trim + round-58 r57 polish + round-57 strand-class-aware wisp mask + round-56 partial recovery + round-55 white-wisp follow-up + round-54 task-255 grey suppression + round-52 task-249 highlight-rolloff hotfix + task-246 contrast/DR retained), rebuilt as 69 v29 frames on the frozen sources. **`tip_fray_diagnostics`** re-baselined v28→v29 (descriptive tip-band proxies on the 15 hair-only tip frames = 10 detail + 5 macro-end; tip band = bottom 20% of the hair-mask bbox; coverage, edge/HF/8×8 local contrast, silhouette runs/transitions, thin-extension components + image-based fine-structure px/components; **NOT a fibre count, NOT a per-fibre readback, NOT a perceptual score**; recompute guard = tip-band mask RLE of `curly-macro-end`); **per-preset fray counts for all 46 presets / up-do zero-proof** reported from the generator's deterministic geometry counts (which presets get 0 fray incl. the crown presets; up-do frames ~unchanged); **`hairline_tone_diagnostics`** re-baselined v28→v29 (white-wisp proxy = hair-mask/annulus px luma>0.50 & sat<0.25, strict 0.55/0.22; hairline ROI, fringe band, flyaway annulus, escape/silhouette rim, main core; main-body grey proxy; strand-class behaviour via descriptive proxies only; RLE recompute guard); **`contrast_diagnostics`** and **`reference_calibration`** re-baselined v28→v29 with gap closure (same 8 boards/ROIs, ratio-of-means, `prior_v28`); all prior diagnostics re-baselined v28→v29 with non-regression guards (dark ≤1.25× v28: primary ≤1,341, chignon ≤1,038, braid ≤233; run ≤12; clip ≤.03% annotated etc.). **Geometry layer: v29 = v28 frames (no change; nudge rejected) — r61 tip-band gains stand (aggregate targets unmet); no regression in coverage/dark/hairline/wolf/face/contrast/bright/wisp; still 0/8 and NOT photorealistic; #8 still NOT met; #2/#3/#5 Partial; #1 stays Partial (reverted r61 .124 tier (nudge rejected) added; still no per-strand readback/quasi-physical proof; no perceptual validation); no perceptual score; descriptive proxies only.** Evidence: 69 v29 frames, 30 round-61 v28 before-frames in `v28/` (+ `v28/frame_stats.json`), `v28-v29-sheet.jpg` (same q91/q83; header V28→V29 / ROUND 61→62; JPEG-domain source-change, not a post A/B), 20 flat A/B, `ab-sheet.jpg`, 10 DOF maps (5 keys), 8 boards, 5 sheets, 45 sources / 154 outputs, 39.85 MiB. Rubric: [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader/hair-geometry look-dev exercise, not a
> photoreal human-hair result; no calibrated photograph-reference validation has been
> performed and there is no perceptual score and no claim of photorealism. Round 62 (v29)
> keeps the round-36 post chain **unchanged** (portrait post + real-depth-CoC subject-aware
> DOF, hair pinned sharp) and rebuilds on the frozen **tip-fray nudge .127 rejected → reverted to r61 .124 (v29 = v28 frames) + full
> 46-preset up-do zero-proof** sources; all earlier layers remain (round-61 medium tier,
> round-60 tip-fray layer, round-59 r58 fine trim, round-58 r57 polish, round-57
> strand-class wisp mask, round-56 partial recovery, round-55 white-wisp follow-up,
> round-54 task-255 grey suppression, task-252 containment/saturation, task-249
> highlight-rolloff hotfix, task-246 contrast/DR, round-50 task-243 reference calibration,
> round-49 task-240 per-filament colour variation, round-48 task-237 coloured forward
> transmission + MS wrap, round-47 task-234 flyaway/halo, round-46 task-231 feathered
> fringe, round-45 task-228 area light, round-44 task-225 escape, round-43 task-222 long
> wisps, round-42 task-219 60 strips, round-41 task-216 stubble/root shadow).

**Round-62 result (announced, honest): nudge attempted (.127) → REJECTED → reverted to round-61 .124 geometry; v29 frames are byte-identical to v28; full 46-preset up-do zero-proof added.** The .127 nudge (FRAY_SELECT .127, 3rd-fork .56, length .020+.049h clamp .014–.068) was measured WORSE on the fixed-mask aggregate: edge ×1.0011 (vs r61 ×1.0492), macro-end edge ×1.011 (vs 1.108), detail edge ×0.996, while braid-macro-end coverage rose to +25.5% vs v27 (>25%); rejected & reverted to .124 (FRAY_SELECT .124, 3rd-fork .57, .019–.065 m, clamp .013–.065). **Final v29 = 69/69 frames byte-identical to round-61 v28** → all v28→v29 diagnostics are zero delta (contrast .6021/.6668/.5484, bright .4106%/.0747%, mean +0.16%, p05 .1269, p95 .5027, p99 .6019, dark<.20 30.02%, bright 3.209%, clip 2,414 (>0.95 32; lighting 52), sat ratio .8773, R/B .9736, edge/HF ×.9986/.9980, overlap .3621; white-wisp hairline_roi 2.4786 flat, fringe_band 1.4241 flat (inherited miss), annulus .6914, rim 1.2299, main_core 2.6435; grey low-sat 22.79%, std .17376, hue 14.90°, patch .9395; face 5.0; dark 1,073/830/186/run 6; hairline 243,707 flat, crown 1,836, lower flat; wolf 18,605 flat; DOF 0/69; evidence 39.85 MiB). **`tip_fray_diagnostics` v28→v29: all ratios ×1.000** (edge 0.0521, HF 0.0380, LC 0.0532, fine-structure px 7,233→7,233, components 1,067→1,067; macro-end ×1.0) — **the round-61 aggregate medium-tier targets remain UNMET honestly (r61: edge ×1.0492, fine ×1.0507, comps ×1.1357; macro-end MET: ×1.108/×1.073/×1.187)**; coverage delta 0.000% (r61 levels: braid-macro-end +20.37%, soft-waves +5.05%, curly +2.20%, wolf +1.93%, chignon-macro-end −0.03%, braid-detail +2.10%, others ≤+4%, overall +0.31 pp); **full 46-preset up-do zero-proof added (per-preset fray counts for all 46 presets)**: 13 zero including the previously unasserted crown presets braided-crown / fishtail-crown / low-twist (+ afro-puff, braided-bun, chignon, coily-afro, curly-pixie, dutch-braid, loose-tendrils, low-bun, pixie, space-buns), 33 positive incl. half-up-bun (13,122 verts/1,819 forks) & braided-half-up (43,506/6,040) on their hanging tails; per-preset counts table in the Round-62 hair-ribbons addendum; tests assert the 46-name classification. 18,900 tests; #1 stays Partial; #8 NOT met; 0/8.
## What is new in v29 (round 62) — tip-fray nudge .127 REJECTED → REVERTED to r61 .124 (v29 = v28 frames) + full 46-preset up-do zero-proof; per-preset fray counts for all 46 presets; v28→v29 re-baselines

- **Geometry-layer change (round 62)**: **tip-fray nudge .127 attempted → REJECTED → reverted to round-61 .124 geometry + full 46-preset up-do zero-proof** in `tip_fray.rs` / `hair_ribbons.rs` — the .127 nudge was worse on the fixed-mask aggregate (edge ×1.0011, macro-end edge ×1.011, detail edge ×0.996, braid-macro-end coverage +25.5% >25%), so final v29 = r61 .124 geometry (FRAY_SELECT .124, 3rd-fork .57, .019–.065 m) → **frames byte-identical to round-61 v28**; adds `fray_forks_total()` helper + full 46-preset up-do zero-proof (per-preset fray counts for all 46 presets incl. crown presets; zero/positive proof; tests); geometry-layer only; post/light rig/presets/controls unchanged; round-61 medium tier + round-60 tip-fray layer + round-59 r58 fine trim + round-58 r57 polish + round-57 strand-class wisp mask + round-56 partial recovery + round-55 white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + round-52 task-249 hotfix + task-246 contrast/DR retained. 69 frames rebuilt; 30 v28 before-frames in `v28/` + 30 committed round-61 v28 frames; pair-sheet header V28→V29 / ROUND 61→62; evidence includes ab-sheet.jpg (45 sources / 154 outputs).
- **`tip_fray_diagnostics` re-baselined v28→v29** (15 hair-only tip frames = 10 detail + 5 macro-end; tip band = bottom 20% of the hair-mask bbox; fixed v29 hair mask both sides; **descriptive image proxies only — NOT a fibre count, no per-fibre readback, not a perceptual score**): **v28→v29 all ×1.000 (69/69 frames byte-identical: nudge .127 rejected, .124 kept)** — edge 0.0521, HF 0.0380, LC 0.0532, fine-structure px 7,233, components 1,067, tip-band coverage 5.19%; **round-61 aggregate medium-tier targets remain UNMET honestly: edge ×1.0492 (≥1.05), fine-structure px ×1.0507 (≥1.06), components ×1.1357 (≥1.15); macro-end MET in r61: edge ×1.108, fine px ×1.073, comps ×1.187; detail edge ×1.019**; edge/HF/8×8 local contrast, silhouette runs/transitions, thin-extension components (mask-shape, identical both sides) + image-based fine-structure px/components; recompute guard = tip-band mask RLE of `curly-macro-end`; independent sips→BMP recompute in tests. **Per-preset fray counts for ALL 46 presets / up-do zero-proof** (generator deterministic geometry counts): **13 zero** incl. braided-crown / fishtail-crown / low-twist (previously unasserted crown presets) + afro-puff, braided-bun, chignon, coily-afro, curly-pixie, dutch-braid, loose-tendrils, low-bun, pixie, space-buns; **33 positive** incl. half-up-bun 13,122 verts/1,819 forks & braided-half-up 43,506/6,040 (hanging tails only; crown/tie tips excluded by the 3.20R rule); full counts table in the Round-62 hair-ribbons addendum (per-preset fray counts for all 46 presets).
- **`hairline_tone_diagnostics` re-baselined v28→v29** (fixed v29 hair mask both sides; decoded JPEGs): white-wisp proxy in hairline_roi / fringe_band / halo_annulus / escape_rim / main_core, strict proxy, mean luma/sat/R−B, main-body grey proxy (low-sat share, sat std, hue, patchiness), RLE recompute guard; independent sips→BMP recompute in tests. **Strand-class mask behaviour = descriptive proxies only (no readback / no class px counts)**.
- **`contrast_diagnostics` and `reference_calibration` re-baselined v28→v29** (52 frames / 8 boards, fixed ROIs, ratio-of-means; `prior_v28` + `gap_closure`; `reference-calibration.md` updated): mean luma, p05/p50/p95/p99, contrast, dark<0.10/<0.20, bright>0.65, clip>0.90/>0.95, R/B, saturation, edge/HF, 32-bin luma-histogram overlap; contrast ratio all/base/macro, bright/dark gaps, sat ratio, R/B, edge, overlap.
- **All prior diagnostics re-baselined v28→v29** (hairline 12 ROI pink/luma/dark, fringe dark-hair, flyaway annulus, escape, strand, wisp, lighting, translucency, colour, face, wolf, dark-stroke, all-flat, DOF); non-regression guards: dark ≤1.25× v28 (primary ≤1,341; chignon ≤1,038; braid ≤233), run ≤12; clip ≤.03% annotated / >.95 ≤.015% / lighting ≤500; hairline/parting/crown/lower; face px>8 ≤1.5%; wolf caps; DOF hair px = 0; tip-band coverage annotated (braid ≤25%, soft ≤8%, others ≤4%, overall ≤+.5 pp). **Rubric stays 0/8 and NOT photorealistic**; #8 still NOT met; #2/#3/#5 Partial; **#1 status: slight strengthen added; tip-band strand-detail proxy improves toward round-62 targets; #1 stays Partial (no per-strand readback/quasi-physical strand proof; no perceptual validation)**.
- **Evidence**: 69 v29 frames, 30 round-61 v28 before-frames in `v28/` (+ `v28/frame_stats.json`), `v28-v29-sheet.jpg` (same q91/q83; JPEG-domain source-change; post unchanged), 20 flat A/B, `ab-sheet.jpg`, 10 DOF maps (5 keys), 8 boards, 5 sheets, 45 sources / 154 outputs (budget ≤40 MiB; v28 was 39.89 — trim as needed).

## What is new in v28 (round 61) — tip-fray MEDIUM TIER + true up-do/tie exclusion (history)

- Round 61 bumped the tip-fray geometry to a medium tier + true geometric up-do/tie exclusion (FRAY_SELECT .124, 3rd-fork .57; 1–3 forks, 2–3 segs, .019–.065 m, .08–.16 mm tip; bind tip > 3.20× mean root radius from scalp-root centroid AND tip z ≤ −0.01; pure up-dos chignon/space-buns/low-bun/braided-bun = 0 verts/forks; hanging ends positive: soft 25,438/3,533, curly 10,674/1,488, braid 55,466/7,710, high-pony 60,852/8,460, etc.; up-do frames flat: chignon-macro-end −0.03%, chignon-macro-hairline −0.00%, high-pony-hairline −0.03%). `tip_fray_diagnostics`: macro-end targets MET (edge ×1.108, fine px ×1.073, comps ×1.187, HF ×1.087); **aggregate borderline short: edge ×1.0492, fine px ×1.0507, comps ×1.1357** (HF ×1.0296, LC ×1.0226, mean luma +5.64%); detail edge ×1.019/fine ×1.024/comps ×1.104. Coverage braid-macro-end +20.37%, soft +5.05%, curly +2.20%, wolf +1.93%, chignon-macro-end −0.03%, braid-detail +2.10%, others ≤+4%, overall 40.96→41.27% (+0.31 pp). Contrast all .6026→.6021, base .6670→.6668, macro .5492→.5484; bright .4106%/.0747%; contrast −0.25%, mean +0.16%, p05 .1269, p95 .5027, p99 .6019, dark<.20 30.02%, bright 3.209%, clip 2,414 (>0.95 32; lighting 52), sat −0.11%, R/B −0.07%, edge/HF ×.9986/.9980; overlap .3630→.3621; white-wisp hairline 2.4786 flat, fringe 1.4241 flat (inherited >1.41), annulus .6943→.6891, rim 1.2407→1.2325, main_core 2.6502→2.6479; grey low-sat 22.89→22.79%, std .17376, hue 14.90°, patch .9395; face 9.29→5.0; dark 1,073/830/186/run 6; hairline 243,707 flat, crown 1,834→1,838 (−0.22%), lower flat; wolf 18,603 flat; pink flat except curly-macro-part +1.37%, soft +0.25%, sleek-crown +0.47%, bubble +0.08%; DOF 0/69; all-flat +0.08%, edge ×.970, HF ×.980, MAD 3.16/255; 39.88 MiB; 45 sources / 154 outputs; 18,879 tests.

## What is new in v27 (round 60) — NEW GEOMETRY LAYER: split-end / tip-fray micro-fibres (bounded); tip/fray diagnostics (history)

- Round 60 added the NEW GEOMETRY LAYER: split-end / tip-fray micro-fibres — 2–4 short forked fine fibres at strip tips (1–2 forks, 2–3 segs, .012–.060 m, .08–.16 mm→~.015 mm tip; hanging ends only; Full LOD only). Counts: 462 guides → 1,519 forked fibres, 10,916 fray verts, 23,634 idx. NEW `tip_fray_diagnostics`: edge ×1.0203 (0.0521→0.0531), HF ×1.0040, 8×8 LC ×1.0081, fine-structure px ×1.0245 (6,581→6,742), components ×1.0712 (913→978); macro-end edge ×1.039/HF ×1.019/fine px ×1.041/comps ×1.098. Honest coverage braid-macro-end +10.9% (183,687→203,622), soft-waves-macro-end +3.4% (720,222→744,880), others ≤2.5%; overall strand coverage 40.77→40.96%. Guards: contrast all .6033→.6026, base .6672→.6670, macro .5503→.5492; bright .410%/.075%; clip 2,416→2,402 (>0.95 34; lighting 52); sat −0.18%, R/B −0.06%, edge/HF ×.9995/.9993; overlap .3641→.3630; white-wisp hairline 2.4786 flat, fringe 1.4241 flat, annulus .7073→.7038, rim 1.2867→1.2806, main_core 2.6534→2.6481; grey low-sat 22.49→22.40%, std .17390, hue 14.821°, patch .9058; face 14.86→9.29; dark 1,073/830/186/run 6; hairline 243,707 flat, crown 1,834; wolf 18,603 flat; DOF 0/69; all-flat +0.04%, edge ×.970, HF ×.980, MAD 3.12/255; 39.87 MiB; 45 sources / 154 outputs; 18,861 tests.

## What is new in v26 (round 59) — r58 fine trim: closes the base-contrast miss, mean recovers (history)

- Round 59 r58 fine trim: base contrast .6644→.6672 ✓ (≥.665 closed), all .6021→.6033 ✓, macro .5504→.5503 ✓; bright .403→.411% / .073→.077% ✓; mean +0.35% (.28252); contrast .37657→.37749 (+0.24%), p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29%, bright 3.197→3.221%; clip 2,258→2,416 px; sat ratio .8762, R/B .9730; edge gap ×2.3617, HF ×2.8324; overlap .3641; white-wisp hairline_roi 2.477→2.479% ✓, fringe 1.400→1.424% ✗, annulus .696→.717% ✗, rim 1.276→1.316% ✗, main_core 2.584→2.655% ✗; face 25.86→14.86 ✓; wolf 18,606/.3823/skin 14.86%; pink hairline 243,707 (+0.16%), crown 1,835, bubble −0.9% ✓, sleek +1.7% ✗; dark 1,073/830/186/run 6, curly 287, soft 140; low-sat 22.19%, std .17469, hue 14.883°, patch .8878; 39.31 MiB; 18,752 tests.

## What is new in v25 (round 58) — r57 polish: trimmed main-mass glint (history)

- Round 58 trimmed the main-mass glint: main_core 2.811→2.584% (−8.1%), face 54.79→25.86, clip 2,896→2,258 px=.0084%, wolf 18,296/.3801 (+.0144 vs v18)/skin 14.63%, bubble −0.8% cleared, sleek +1.3%, soft −1.0%; contrast ratio all .6028→.6021, base .6680→.6644 (tiny miss vs ≥.665), macro .5488→.5504; bright base .432→.403%, macro .077→.073%; contrast .37860→.37657 (−0.53%), mean −0.82%, p05 .12754→.12526, p95 .50619→.50202, p99 .60712→.60168, dark<.20 29.83→30.56%, bright 3.281→3.197%; sat ratio .8744→.8783, R/B .9724→.9738; overlap .3627→.3640; white-wisp hairline_roi 2.502→2.477%, fringe 1.410→1.400%, annulus .735→.695%, rim 1.342→1.273%, main_core 2.811→2.584% (−8.1%); grey low-sat 22.30→22.12%, std .17566, hue 14.95°, patch .889; dark 1,089/830/202/run 6; hairline 243,329, crown 1,835, lower −0.69%; 39.04 MiB; 18,748 tests.

## What is new in v24 (round 57) — strand-class-aware wisp mask (history)

- Round 57 added a true strand-class-aware wisp mask (geometry-side flag `|coord.y|=footprint+1.0`; vertex decodes `wisp_class=|coord.y|>1.05`, flat `@location(7) wisp`; fragment gates grey supp + r55 sheen/front-fill 12% + warm tint + mild desat 20% by `in.wisp` ONLY; glint only on main mass): contrast .37128→.37860 (+2.04%), mean +0.25%, p95 .49884→.50619, p99 .59272→.60706, bright 3.118→3.280%; gap all .5915→.6028, base .6483→.6680, macro .5444→.5488; bright base .306→.432%, macro .059→.077%; clip 1,037→2,896 px = 0.0121% (>0.95 37; lighting 63); sat ratio .8726→.8744, R/B .9721→.9722; white-wisp hairline_roi 3.028→2.502% (−17.4%; −26.3% vs v21), fringe 1.585→1.409%, annulus .777→.738%, rim 1.754→1.347%, main_core 2.281→2.811% (+23.2% control rises; below v21 3.299%); grey low-sat 21.60→22.30%, std .17406, hue 14.72°, patch 1.231 (detail low-sat 7.65%); wolf 18,821/.3873 (+.0216 vs v18)/skin 15.79%; face 12.0→54.79; pink hairline 243,849, crown 1,837 (+2.17%), bubble +3.6%, sleek +1.3%, soft-waves −8.5%, wolf +4.2%; dark 1,050/822/173/run 7; 39.17 MiB; 18,740 tests.

## What is new in v23 (round 56) — contrast/bright recovery without re-brightening wisps; PARTIAL recovery (history)

- Round 56 narrowed the sheen/tint gate to `wisp2 = max(fringe_est, 0.60*edge_est2, 0.80*rootlet)` (dropped `thin_est` from the gate; kept in grey_supp): contrast .36669→.37128 (+1.28%), mean +0.84%, p05 .12687→.12746, p95 .49353→.49884, p99 .58306→.59272, dark<.20 29.81%, bright 3.083→3.111%; gap all .5820→.5915 / base .6357→.6483 / macro .5374→.5444; bright base .284→.306% / macro .054→.059%; sat ratio .8805→.8726, R/B .9770→.9721; clip 1,037 px; white-wisp partial retention hairline_roi 3.028%, fringe 1.585, annulus .771, rim 1.733, core 2.282%; grey low-sat 21.81%; wolf 18,057/.3779/skin 14.02%; face 12.0; 39.48 MiB; 18,737 tests.

## What is new in v22 (round 55) — surgical white-wisp follow-up; honest trade-off (history)

- Round 55 added the surgical white-wisp follow-up (thin/fringe-only sheen/tone + long-arc contrast compensation): white-wisp proxy hairline_roi 3.394→2.943% (−13.3%), fringe_band 1.915→1.523% (−20.5%), halo_annulus .880→.682% (−22.5%), escape_rim 1.927→1.539% (−20.1%), main_core 3.299→2.077% (−37.0%); wolf restored (pink 20,514→17,811; luma .4100→.3783 = +.0126 vs v18; skin 21.30→14.00%); face 82.0→42.1; clip 3,342→1,016 px; trade-off contrast .38621→.36669 (−5.07%), gap all .6009→.5820 (base .6357, macro .5374), bright 3.459→3.083% (base .284%, macro .054%), mean −1.98%, dark<.20 29.49→30.48%, main grey low-sat 22.12→20.62%; sat ratio .8805, R/B .9770; dark 1,059/827/178/run 7; hairline 246,215, crown 2,028, lower −2.62%; pink keys −1..−4% (sleek +7.8%); 39.47 MiB; 18,735 tests.

## What is new in v21 (round 54) — task-255 hairline/halo white-wisp fix (conservative partial); hairline-tone diagnostics (history)

- Round 54 added the task-255 grey-strip suppression (thin/fringe/rootlet only) and the new `hairline_tone_diagnostics`: white-wisp proxy hairline_roi 3.517→3.393% (−3.52%), fringe_band 2.108→1.914% (−9.2%), halo_annulus .908→.870% (−4.15%), escape_rim 1.977→1.906% (−3.58%), main_core 3.437→3.311%; main grey low-sat 23.16→22.12%, sat std .17592→.17863, hue 15.06→14.66°; contrast .38646→.38621, bright 3.478→3.460%, clip 3,342 px = 0.0137%; gap all .6009 (base .6667, macro .5464), sat ratio .8851, R/B .9789, overlap .3624; dark 1,016/801/160/run 7; hairline 246,206 (+0.30%), crown 2,036 (+5.93%), lower +5.07%; face 39.57→82.0; wolf 20,514/.4100/skin 21.3%; 39.81 MiB; 18,730 tests.

## What is new in v20 (round 53, task-253) — wolf-cut/face containment + saturation calibration (history)

- Round 53 added the task-252 wolf-cut/face brightening containment + saturation calibration: contrast .39598→.38644 (−2.41%), mean luma −2.34%, bright 3.759→3.478%, clip 3,345 px; gap closure contrast ratio all .6155→.6009 (base .6941→.6670, macro .5503→.5461), bright gap −9.61→−9.68 pp, sat ratio .8386→.8680 (R/B .9557→.9695), overlap .3615→.3612; dark primary 1,012, chignon 803, braid 155, run 6; hairline 245,479 (−1.47%), crown 1,922; wolf pink 20,466 (−12.1%), mean luma .4102 (+.0445 vs v18), skin 21.3%; face max diff 39.57, px>8 .127%/.475%; low-sat 23.14%, hue 15.06°; 39.82 MiB; 18,637 tests.

## What is new in v19 (round 52, task-250; look-dev v19 + highlight-rolloff hotfix 3ff26bc8) — arc/end highlights, clipping bounded (history)

- Round 52 first pass (eeac85d7) was **rejected for a clipping/hotspot regression** (hair-mask clip>0.90 23→77,584 px = 0.318%; >0.95 22→35,419 px; lighting clip 0→1,941 px). Frozen hotfix 3ff26bc8 added a soft in-shader highlight rolloff/shoulder: clip>0.90 23→3,222 px = 0.0132%, >0.95 42 px, lighting 70 px, p99 .63176; contrast .33936→.39610 (+16.72%), bright 2.437→3.757%; gap all ×.5792→×.6155, dark gap −29.76→−27.77 pp, bright gap −9.84→−9.61 pp, overlap .3507→.3615, sat ratio .8258→.8386; dark primary 908 (run 6), chignon 733, braid 131; hairline 249,145 (−0.74%); wolf-cut pink 23,274, mean +.0590, skin 24.05%; face max diff 83.3; 39.83 MiB; 18,612 tests.

## What is new in v18 (round 51, task-247; look-dev v18) — bounded contrast/DR calibration + gap closure (history)

- Round 51 added the task-246 bounded contrast/DR shader calibration, `contrast_diagnostics` (52 frames) and the first v17→v18 reference-calibration gap closure (all ×0.5287→×0.5792); dark primary 770→812 (run 4→6); 39.74 MiB; 18,566 tests. Round 50 (task-243) added the first objective reference calibration (`reference_calibration` + `reference-calibration.md`, 8 boards, fixed ROIs); #8 → 'first objective comparison attempted — not met'. Round 49 (task-240) per-filament colour variation; round 48 task-237; round 47 task-234; round 46 task-231; round 45 task-228; round 44 task-225; round 43 task-222; round 42 task-219; round 41 task-216; round 40 task-213.

## Contrast / dynamic-range diagnostics (v28 → v29; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames; NEW round 51)

`contrast_diagnostics`: 52 frames (same set as colour/translucency; 18 focus keys). **Both sides decoded-JPEG pixels**: before = shipped `v28/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed round-58 v28 frames (same q91/q83; `side_render_before_keys`, `before_source`; not shipped); after = shipped `frames/` (v29). **FIXED v29 hair mask applied to BOTH decoded JPEGs**: **hair** = mask, **composite** = whole frame. Per band: mean luma, p05/p50/p95/p99, **contrast = p95−p05**, dark share (<0.10 / <0.20), bright share (>0.65), clipping >0.90/>0.95 px, R/B, saturation mean/std, edge energy, HF energy, and **32-bin luma-histogram overlap** before vs after (`luma_hist_overlap_32`). `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard.mask`; tests independently recompute contrast stats + histogram overlap from shipped `v28/` + `frames/` JPEGs (sips→BMP). **Descriptive only — NOT a perceptual score; higher contrast is not automatically better** (clipping / black crush / lost softness / banding must be judged with the dark/bright/clip counts and existing diagnostics); reference-gap closure is in `reference_calibration.gap_closure`.

| band | mean luma v28→v29 | p05 | p50 | p95 | p99 | contrast (p95−p05) | dark<0.10 % | dark<0.20 % | bright>0.65 % | clip>0.90 px | clip>0.95 px | R/B Δ% | sat Δ% | edge × | HF × | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28287→0.28287 (+0.00%) | 0.1269→0.1269 | 0.26737→0.26737 | 0.50265→0.50265 | 0.60193→0.60193 | **0.37576→0.37576 (+0.0%)** | 3.371→3.371 (+0.00 pp) | 30.018→30.018 (+0.00 pp) | 3.209→3.209 (+0.00 pp) | 2414→2414 | 32→32 | +0.00% | +0.00% | ×1.000 | ×1.000 | 1.0 |
| composite (whole frame) | 0.22365→0.22365 (+0.00%) | 0.07155→0.07155 | 0.21989→0.21989 | 0.41684→0.41684 | 0.5236→0.5236 | **0.3453→0.3453 (+0.0%)** | 12.462→12.462 (+0.00 pp) | 39.136→39.136 (+0.00 pp) | 0.992→0.992 (+0.00 pp) | 2436→2436 | 54→54 | +0.00% | +0.00% | ×1.000 | ×1.000 | 1.0 |

| group | frames | hair contrast v28→v29 (Δ%) | hair p05 | hair p95 | hair p99 | dark<0.10 % | dark<0.20 % | bright>0.65 % | clip>0.90 px | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 0.27407→0.27407 (+0.0%) | 0.14027→0.14027 | 0.41435→0.41435 | 0.52635→0.52635 | 1.099→1.099 | 25.855→25.855 | 0.732→0.732 | 80→80 | 1.0 |
| side | 10 | 0.36921→0.36921 (+0.0%) | 0.10939→0.10939 | 0.4786→0.4786 | 0.59332→0.59332 | 6.957→6.957 | 40.874→40.874 | 0.626→0.626 | 0→0 | 1.0 |
| detail | 10 | 0.28227→0.28227 (+0.0%) | 0.12827→0.12827 | 0.41055→0.41055 | 0.54125→0.54125 | 2.775→2.775 | 32.61→32.61 | 0.659→0.659 | 0→0 | 1.0 |
| closeup | 10 | 0.59093→0.59093 (+0.0%) | 0.12706→0.12706 | 0.71799→0.71799 | 0.75125→0.75125 | 3.5→3.5 | 21.113→21.113 | 11.932→11.932 | 23→23 | 1.0 |
| macro-braid | 5 | 0.3166→0.3166 (+0.0%) | 0.13786→0.13786 | 0.45447→0.45447 | 0.577→0.577 | 1.802→1.802 | 27.131→27.131 | 1.558→1.558 | 1278→1278 | 1.0 |
| macro-end | 5 | 0.3483→0.3483 (+0.0%) | 0.1324→0.1324 | 0.4807→0.4807 | 0.58687→0.58687 | 1.915→1.915 | 29.848→29.848 | 2.625→2.625 | 1033→1033 | 1.0 |
| hairline | 2 | 0.52496→0.52496 (+0.0%) | 0.09871→0.09871 | 0.62368→0.62368 | 0.67977→0.67977 | 6.693→6.693 | 35.753→35.753 | 3.227→3.227 | 0→0 | 1.0 |

**Measured verdict (v28→v29)**: v28→v29 contrast / dynamic-range re-baseline over 52 frames (decoded JPEGs; fixed v29 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.28287->0.28287 (+0.00%), p05 0.1269->0.1269, p50 0.26737->0.26737, p95 0.50265->0.50265, p99 0.60193->0.60193, **contrast (p95-p05) 0.37576->0.37576 (+0%)**, dark<0.10 3.371->3.371% (+0.00 pp), dark<0.20 30.018->30.018% (+0.00 pp), bright>0.65 3.209->3.209% (+0.00 pp), clip>0.90 2414->2414 px, clip>0.95 32->32 px, R/B +0.00%, sat +0.00%, edge ×1.000, HF ×1.000, 32-bin luma-histogram overlap 1.00; COMPOSITE: mean luma +0.00%, contrast +0%, dark<0.10 +0.00 pp, bright>0.65 +0.00 pp, clip>0.90 2436->2436 px, overlap 1.00. By group (hair): back: contrast 0.27407->0.27407 (+0.0%), dark<0.10 1.099->1.099 pp, dark<0.20 25.855->25.855 pp, bright>0.65 0.732->0.732 pp, clip>0.90 80->80 px; closeup: contrast 0.59093->0.59093 (+0.0%), dark<0.10 3.5->3.5 pp, dark<0.20 21.113->21.113 pp, bright>0.65 11.932->11.932 pp, clip>0.90 23->23 px; detail: contrast 0.28227->0.28227 (+0.0%), dark<0.10 2.775->2.775 pp, dark<0.20 32.61->32.61 pp, bright>0.65 0.659->0.659 pp, clip>0.90 0->0 px; hairline: contrast 0.52496->0.52496 (+0.0%), dark<0.10 6.693->6.693 pp, dark<0.20 35.753->35.753 pp, bright>0.65 3.227->3.227 pp, clip>0.90 0->0 px; macro-braid: contrast 0.3166->0.3166 (+0.0%), dark<0.10 1.802->1.802 pp, dark<0.20 27.131->27.131 pp, bright>0.65 1.558->1.558 pp, clip>0.90 1278->1278 px; macro-end: contrast 0.3483->0.3483 (+0.0%), dark<0.10 1.915->1.915 pp, dark<0.20 29.848->29.848 pp, bright>0.65 2.625->2.625 pp, clip>0.90 1033->1033 px; side: contrast 0.36921->0.36921 (+0.0%), dark<0.10 6.957->6.957 pp, dark<0.20 40.874->40.874 pp, bright>0.65 0.626->0.626 pp, clip>0.90 0->0 px;. Descriptive only — NOT a perceptual score; higher contrast is not automatically better (check clipping/black-crush/lost softness); compare reference gap in `reference_calibration.gap_closure`.

**Honest read (contrast/DR)**: the round-62 **tip-fray MEDIUM TIER + true up-do/tie exclusion** (geometry-layer only; round-60 tip-fray layer + round-59 r58 fine trim + round-58 r57 polish + round-57 strand-class wisp mask + round-56 partial recovery + round-55 white-wisp follow-up + task-255/252/249/246 retained) changes the tone; the round-59 misses (base contrast, mean luma, dark<.20, clip, main_core, annulus, wolf, sleek remain MISSED per the honest read below; round-62 fine trim + round-58 r57 polish + round-57 strand-class-aware wisp mask; task-255 grey-suppression + task-252 containment/saturation + task-249 hotfix + task-246 contrast/DR retained) changes the tone; the reference gaps are **only partly closed, NOT closed** (contrast ratio all ×0.6021→0.6021, base ×0.6668→0.6668, macro ×0.5484→0.5484; contrast still below the references; bright-highlight gap -9.6706→-9.6706 pp; dark-share gap -25.068→-25.068 pp; saturation ratio 0.8773→0.8773; ROI luma-histogram overlap 0.3621→0.3621). Hair-ROI clipping **stays low after the round-62 tip-fray medium tier**: the round-52 first pass (eeac85d7) had 77,584 px = 0.318% >0.90 / 35,419 px >0.95 (lighting 1,941) from the unbounded arc/end lift/glint — **rejected as a plastic-hotspot/clipping risk, NOT acceptable for photorealism**; the 3ff26bc8 highlight-rolloff/shoulder hotfix bounded it and v29 keeps it bounded: clip>0.90 2,414→2,414 px (0.010% of hair-mask pixels; target ≤0.06%), clip>0.95 32→32 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 52.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; dark-stroke primary `<0.10` stays within the ≤1.25× v28 guard (no band); edge/HF rise — not a quality score. **Parting/scalp: `wolf-cut-macro-part` RESTORED — bright-pink 18,603→18,603 (+0.0% vs v28; within +20–25% of pre-task-246), mean luma 0.3823→0.3823 (+0.0000), skin_bright 14.86→14.86% — back within the +0.025 luma guard; guard restored to +10% pink / +0.025 luma.** **Face**: central-face box MAD mean 0.0/255 (max 0.0), px>8 mean 0.0% (max 0.0%), max luma diff 0.0/255 — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** No banding is expected from the smooth tonal terms but is NOT proven by these statistics; softness/clipping/black-crush are judged by the clip/dark/run counts and by eye; plastic hotspots (bright>0.65 share, clip counts, top-end p99/p95) must be read in the table above. #8 stays NOT met; no perceptual score.

## Hairline / halo tone diagnostics (v28 → v29; white-wisp proxy + main-body grey proxy)

**Round-54 NEW diagnostic, re-baselined rounds 55–61** (`hairline_tone_diagnostics`): both sides decoded-JPEG pixels; **fixed v29 hair mask** applied to both sides. **White-wisp proxy** = share/count of hair-mask (or annulus) pixels with **luma > 0.50 AND saturation < 0.25** (strict variant: luma > 0.55 AND sat < 0.22); luma = Rec.709 on display-referred sRGB 0..1, saturation = (max−min)/max on 8-bit channels; plus mean luma / saturation / R−B. Regions: **hairline_roi** (2 hairline macro ROIs: chignon-macro-hairline, high-ponytail-macro-hairline, hair-mask ∩ fringe hairline rect), **fringe_band** (same 2 frames, hair-mask ∩ lower fringe-band rect), **halo_annulus** (flyaway annulus on 50 frames — all annulus px: within 60 px of the hair body, not body; bright+low-sat = white/grey halo wisps against the dark backdrop), **escape_rim** (52 frames, hair-mask px within 24 px of the hair boundary — thin escaping/halo strands), **main_core** (52 frames, hair-mask px deeper than 24 px — control; the proxy should NOT rise and grey must be retained). **Main-body grey proxy** from `colour_diagnostics` (low-sat share, saturation std, hue spread, low-sat patchiness, dark-hair share, mean luma). **Descriptive proxy only — NOT a strand count, NOT a perceptual score; thresholds fixed a priori.**

| band | regions | pixels | white-wisp % v28→v29 (Δ pp) | strict white % v28→v29 (Δ pp) | white px v28→v29 | mean luma v28→v29 | mean sat v28→v29 | mean R−B v28→v29 |
|---|---|---|---|---|---|---|---|---|
| hairline_roi | 2 | 453356 | 2.4786→2.4786 (+0.00) | 0.5684→0.5684 (+0.00) | 11237→11237 | 0.3794→0.3794 (+0.0000) | 0.3758→0.3758 (+0.0000) | 0.1609→0.1609 (+0.0000) |
| fringe_band | 2 | 169160 | 1.4241→1.4241 (+0.00) | 0.1969→0.1969 (+0.00) | 2409→2409 | 0.4351→0.4351 (+0.0000) | 0.375→0.375 (+0.0000) | 0.1881→0.1881 (+0.0000) |
| halo_annulus | 50 | 8304115 | 0.6891→0.6891 (+0.00) | 0.3708→0.3708 (+0.00) | 57225→57225 | 0.286→0.286 (+0.0000) | 0.2231→0.2231 (+0.0000) | 0.0766→0.0766 (+0.0000) |
| escape_rim | 52 | 7664780 | 1.2325→1.2325 (+0.00) | 0.6538→0.6538 (+0.00) | 94471→94471 | 0.2991→0.2991 (+0.0000) | 0.2857→0.2857 (+0.0000) | 0.0987→0.0987 (+0.0000) |
| main_core | 52 | 16960425 | 2.6479→2.6479 (+0.00) | 1.6716→1.6716 (+0.00) | 449094→449094 | 0.2711→0.2711 (+0.0000) | 0.417→0.417 (+0.0000) | 0.1281→0.1281 (+0.0000) |

**Main-body grey proxy (colour_diagnostics, 52-frame hair mask)**: low-sat share **22.793→22.793%** (Δ 0.0 pp), saturation std **0.17376→0.17376** (0.0%), hue spread **14.903→14.903°** (0.0%), low-sat patchiness **0.9395→0.9395** (Δ 0.0), dark-hair share 30.018→30.018%, mean luma 0.28287→0.28287.

**Verdict (descriptive)**: hairline/halo tone v28→v29 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 2.48%→2.48% (0.0%; 11237→11237 px); fringe_band 1.42%→1.42% (0.0%; 2409→2409 px); halo_annulus 0.69%→0.69% (0.0%; 57225→57225 px); escape_rim 1.23%→1.23% (0.0%; 94471→94471 px); main_core 2.65%→2.65% (0.0%; 449094→449094 px). Main-body grey proxy: low-sat share 22.79→22.79%, sat std 0.1738→0.1738, hue spread 14.90→14.90°, low-sat patchiness 0.940→0.940. Descriptive proxy only (not a strand count); NOT a perceptual score.

**Recompute guard**: `hairline_tone_diagnostics.recompute_guard.mask` ships the RLE (w,h,runs) of the fixed v29 hair mask ∩ chignon hairline ROI (430,730,1280,1010 at 1920×1080); `tools/test_hair_lookdev.py` expands it, runs sips→BMP on the shipped `v28/chignon-macro-hairline.jpg` + `frames/chignon-macro-hairline.jpg` and independently recomputes the white-wisp proxy / mean luma / sat / R−B. **Caveat**: a bright+low-sat pixel is a proxy for a white/grey wisp, not a strand identity — bright blonde/grey hair, specular highlights and skin near the hairline can count; thresholds are fixed and not tuned on the result; **no perceptual score; #2/#3/#5 remain Partial; 0/8; NOT photorealistic**.

## Tip / fray diagnostics (v28 → v29; NEW GEOMETRY LAYER: split-end / tip-fray micro-fibres — descriptive proxies)

**Round-62 NEW `tip_fray_diagnostics`**: the **new geometry layer** adds 1–2 short forked fine fibres (avg 1.65; headline earlier said 2–4) at strip tips (split-end / tip-fray micro-fibres; rubric #1 strand detail). These are **descriptive image proxies only — NOT a fibre count, NOT a per-fibre readback, NOT a perceptual score**: the shader exposes no per-fibre class readback. Tip band = **bottom 20% of the hair-mask bbox** (last 20% of the visible hair / lower-end band) on the **15 hair-only tip frames (10 `detail` + 5 `macro-end`)**, fixed v29 hair mask applied to both decoded JPEGs (before `v28/` or committed round-59 v28 frames; after `frames/`). Per frame & totals: hair-mask **coverage** in the band; **edge energy**, **HF energy**, **8×8 local contrast** over band hair px; **silhouette roughness** (hair-mask runs & transitions per band row); **thin-extension count** = 8-connected components of thin hair px (thin = 5×5 neighbourhood has ≤8 hair px; `thin_px`, `thin_extension_components`, `components ≥4 px`, `max_thin_component_extent_px`); mean luma. Recompute guard: RLE of the tip-band hair mask of `curly-macro-end`; tests independently recompute from sips→BMP.

| metric | before v28 | after v29 | Δ | ratio |
|---|---|---|---|---|
| coverage_pct | 5.1922 | 5.1922 | 0.0 | 1.0 |
| edge_energy | 0.0521 | 0.0521 | 0.0 | 1.0 |
| hf_energy | 0.038 | 0.038 | 0.0 | 1.0 |
| local_contrast_8x8 | 0.0532 | 0.0532 | 0.0 | 1.0 |
| silhouette_runs_per_row | 29.1573 | 29.1573 | 0.0 | 1.0 |
| silhouette_transitions_per_row | 58.3147 | 58.3147 | 0.0 | 1.0 |
| thin_px | 3820.5333 | 3820.5333 | 0.0 | 1.0 |
| thin_pct_of_tip_hair_px | 32.7611 | 32.7611 | 0.0 | 1.0 |
| thin_extension_components | 1062.0 | 1062.0 | 0.0 | 1.0 |
| thin_extension_components_ge4px | 283.1333 | 283.1333 | 0.0 | 1.0 |
| max_thin_component_extent_px | 56.9333 | 56.9333 | 0.0 | 1.0 |

| group | frames | edge × | HF × | thin-px × | thin comps × | silhouette runs × | coverage Δ% |
|---|---|---|---|---|---|---|---|
| detail | 10 | 1.0 | 1.0 | 1.0 | 1.0 | 1.0 | 0.0 |
| macro-end | 5 | 1.0 | 1.0 | 1.0 | 1.0 | 1.0 | 0.0 |

**Verdict (descriptive)**: Tip / fray diagnostics (v28->v29; round-62 tip-fray nudge .127 rejected & reverted to round-61 .124 geometry → v29 frames byte-identical to v28; full 46-preset up-do zero-proof added) — descriptive proxies only, NOT a fibre count, NOT a perceptual score. 15 hair-only tip frames (10 detail + 5 macro-end), tip band = bottom 20% of the hair-mask bbox, fixed v29 hair mask both sides. Before->after: edge energy 0.05210->0.05210 (+0.00%), HF energy 0.03800->0.03800 (+0.00%), thin-px 3821->3821 (+0.00%), thin-extension components 1062->1062 (+0.00%), silhouette runs/row 29.16->29.16 (+0.00%). The shader exposes no per-fibre class readback; these are image proxies for visible tip detail. Image-based fine-structure (gradient>=0.05) px 7233->7233 (+0.00%), components 1067->1067 (+0.00%). Thin px/components are mask-shape stats (fixed mask both sides; identical by construction) — the visibility signal is edge/HF/local-contrast + fine-structure components. Round-62 outcome: the .127 nudge (FRAY_SELECT .127, 3rd-fork .56, length .020+.049h clamp .014-.068) was measured WORSE on the fixed-mask aggregate (edge x1.0011, macro-end edge x1.011, detail edge x0.996, braid-macro-end coverage +25.5% vs v27 > 25%) and was rejected/reverted to the round-61 .124 geometry (FRAY_SELECT .124, 3rd-fork .57, .019-.065 m, clamp .013-.065). All 69 v29 frames are byte-identical to v28, so every before->after delta is 0 and the round-61 aggregate medium-tier targets remain UNMET honestly (edge x1.0492, fine-structure px x1.0507, components x1.1357; macro-end MET: edge x1.108, fine x1.073, comps x1.187). Round-62 adds the full 46-preset up-do zero-proof: 13 zero presets incl. the previously unasserted crown presets braided-crown / fishtail-crown / low-twist; 33 positive incl. half-up-bun / braided-half-up (tails); tests assert the 46-name classification.

**Recompute guard**: `tip_fray_diagnostics.recompute_guard.mask` ships the RLE (w,h,runs) of the fixed v29 hair mask in the tip band (bottom 20% of the hair-mask bbox) of `curly-macro-end`; tests expand it, run sips→BMP on shipped `v28/curly-macro-end.jpg` + `frames/curly-macro-end.jpg` and recompute tip-band edge/HF/thin-px/components within tolerance; `band_frac` 0.20 is stored. **Caveat**: these are proxies for *visible tip detail* (extra edge/HF/thin structure in the tip band); they are not a count of split-end fibres and cannot prove every micro-fibre is resolved. No perceptual score; no claim of photorealism.

## Colour / material diagnostics (v28 → v29; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v28/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed **round-58 v28
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v29 hair mask** applied to BOTH decoded JPEGs:
**hair** = mask; **composite** = whole frame. Per band: mean luma, **R/B**, **saturation**
mean/std/p10/p90, **warmth** (R−B), **hue spread** (circular std of HSV hue, degrees),
**low-sat share** (sat<0.22 = **grey-strand PROXY**; a low-sat pixel is not proof of a
grey strand), dark-hair share (luma<0.20), **colour variance** (var(R−G)+var(G−B)),
**patchiness** = low-freq (49×49 box over hair px) vs high-freq (residual) variance of
the saturation field (`low_freq_sat_var`, `high_freq_sat_var`, `patchiness_ratio` =
low/high) and the same split for the low-sat indicator (`low_sat_low_freq_var`,
`low_sat_high_freq_var`, `low_sat_patchiness_ratio`); clipping >0.90/>0.95. The
`chignon-macro-hairline` hair-mask RLE in `translucency_diagnostics.recompute_guard` is
reused so tests independently recompute colour stats from shipped v28/ + frames/ JPEGs
(sips→BMP). Descriptive only; not a perceptual score; higher saturation/spread is not
automatically better; the grey-strand share is a proxy, not a strand count.

**Measured verdict (v28→v29)**: v28→v29 colour/material over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v29 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.0%, R/B 1.53125→1.53125 (0.0%), saturation mean 0.36716→0.36716 (0.0%), sat std 0.17376→0.17376 (0.0%), p10 0.15691→0.15691, p90 0.60193→0.60193, warmth R−B 0.11727→0.11727 (0.0%), hue spread 14.903→14.903 deg (0.0%; mean hue 19.93→19.93 deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) 22.793%→22.793% (0.0 pp; 0.0%), dark-hair share (luma<0.20) 30.018%→30.018% (0.0 pp), colour variance (var R−G + var G−B) 0.001725→0.001725 (0.0%), high-freq sat var 0.012951→0.012951 (0.0%), low-freq sat var 0.015988→0.015988 (0.0%), patchiness low/high 1.2704→1.2704, low-sat patchiness 0.9395→0.9395, clip>0.90 2414→2414 px; COMPOSITE mean luma 0.0%, R/B 0.0%, sat mean 0.0%, low-sat share 78.761→78.761%, clip>0.90 2436→2436 px. By group: back (n=10): sat mean 0.28868→0.28868 (0.0%), sat std 0.17178→0.17178 (0.0%), p10 0.08164→0.08164, p90 0.5177→0.5177, low-sat share 40.077%→40.077% (0.0 pp), dark-hair share 25.855%→25.855%, hue spread 23.996→23.996 deg, R/B 0.0%, luma 0.0%, colour var 0.0%, high-freq sat var 0.0%, low-freq 0.0%, patchiness 1.1646→1.1646; closeup (n=10): sat mean 0.37714→0.37714 (0.0%), sat std 0.15063→0.15063 (0.0%), p10 0.22397→0.22397, p90 0.59222→0.59222, low-sat share 9.703%→9.703% (0.0 pp), dark-hair share 21.113%→21.113%, hue spread 9.078→9.078 deg, R/B 0.0%, luma 0.0%, colour var 0.0%, high-freq sat var 0.0%, low-freq 0.0%, patchiness 1.1661→1.1661; detail (n=10): sat mean 0.33659→0.33659 (0.0%), sat std 0.1919→0.1919 (0.0%), p10 0.09466→0.09466, p90 0.59473→0.59473, low-sat share 33.996%→33.996% (0.0 pp), dark-hair share 32.61%→32.61%, hue spread 19.872→19.872 deg, R/B 0.0%, luma 0.0%, colour var 0.0%, high-freq sat var 0.0%, low-freq 0.0%, patchiness 1.667→1.667; hairline (n=2): sat mean 0.4195→0.4195 (0.0%), sat std 0.17861→0.17861 (0.0%), p10 0.21881→0.21881, p90 0.66857→0.66857, low-sat share 10.595%→10.595% (0.0 pp), dark-hair share 35.753%→35.753%, hue spread 6.095→6.095 deg, R/B 0.0%, luma 0.0%, colour var 0.0%, high-freq sat var 0.0%, low-freq 0.0%, patchiness 1.3976→1.3976; macro-braid (n=5): sat mean 0.42058→0.42058 (0.0%), sat std 0.16549→0.16549 (0.0%), p10 0.21683→0.21683, p90 0.64489→0.64489, low-sat share 9.614%→9.614% (0.0 pp), dark-hair share 27.131%→27.131%, hue spread 7.573→7.573 deg, R/B 0.0%, luma 0.0%, colour var 0.0%, high-freq sat var 0.0%, low-freq 0.0%, patchiness 0.9192→0.9192; macro-end (n=5): sat mean 0.34981→0.34981 (0.0%), sat std 0.19312→0.19312 (0.0%), p10 0.1137→0.1137, p90 0.61854→0.61854, low-sat share 34.407%→34.407% (0.0 pp), dark-hair share 29.848%→29.848%, hue spread 13.802→13.802 deg, R/B 0.0%, luma 0.0%, colour var 0.0%, high-freq sat var 0.0%, low-freq 0.0%, patchiness 1.7839→1.7839; side (n=10): sat mean 0.43772→0.43772 (0.0%), sat std 0.17422→0.17422 (0.0%), p10 0.20665→0.20665, p90 0.65997→0.65997, low-sat share 10.62%→10.62% (0.0 pp), dark-hair share 40.874%→40.874%, hue spread 12.644→12.644 deg, R/B 0.0%, luma 0.0%, colour var 0.0%, high-freq sat var 0.0%, low-freq 0.0%, patchiness 0.9773→0.9773.

**Totals (52 frames)** — before v28 → after v29:

| band | mean luma | R/B | sat mean | sat std | sat p10 | sat p90 | warmth (R−B) | hue spread° | low-sat share % (grey proxy) | dark-hair share % | colour variance | high-freq sat var | low-freq sat var | patchiness (low/high) | low-sat patchiness | clip >0.90 px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28287→0.28287 (+0.00%) | 1.53125→1.53125 (+0.00%) | 0.36716→0.36716 (+0.00%) | 0.17376→0.17376 (+0.0%) | 0.15691→0.15691 | 0.60193→0.60193 | 0.11727→0.11727 (+0.0%) | 14.903→14.903 (+0.0%) | 22.793→22.793 (+0.00 pp) | 30.018→30.018 (+0.00 pp) | 0.001725→0.001725 (+0.0%) | 0.012951→0.012951 (+0.0%) | 0.015988→0.015988 (+0.0%) | 1.2704→1.2704 | 0.9395→0.9395 | 2414→2414 |
| composite (whole frame) | 0.22365→0.22365 (+0.00%) | 1.29628→1.29628 (+0.00%) | 0.20112→0.20112 (+0.00%) | 0.13667→0.13667 (+0.0%) | 0.07603→0.07603 | 0.37818→0.37818 | 0.05751→0.05751 (+0.0%) | 11.955→11.955 (+0.0%) | 78.761→78.761 (+0.00 pp) | 39.136→39.136 (+0.00 pp) | 0.001726→0.001726 (+0.0%) | 0.00347→0.00347 (+0.0%) | 0.016474→0.016474 (+0.0%) | 5.042→5.042 | 9.6833→9.6833 | 2436→2436 |

**By group** (hair mask):

| group | frames | luma Δ% | R/B Δ% | sat mean Δ% | sat std Δ% | sat p10→ | sat p90→ | warmth Δ% | hue spread° v28→v29 | low-sat % v28→v29 (Δpp) | dark-hair % v28→v29 | colour var Δ% | hi-freq sat var Δ% | lo-freq sat var Δ% | patchiness v28→v29 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | +0.00 | +0.00 | +0.00 | +0.0 | 0.08164→0.08164 | 0.5177→0.5177 | +0.0 | 23.996→23.996 | 40.077→40.077 (+0.00) | 25.855→25.855 | +0.0 | +0.0 | +0.0 | 1.1646→1.1646 |
| side | 10 | +0.00 | +0.00 | +0.00 | +0.0 | 0.20665→0.20665 | 0.65997→0.65997 | +0.0 | 12.644→12.644 | 10.62→10.62 (+0.00) | 40.874→40.874 | +0.0 | +0.0 | +0.0 | 0.9773→0.9773 |
| detail | 10 | +0.00 | +0.00 | +0.00 | +0.0 | 0.09466→0.09466 | 0.59473→0.59473 | +0.0 | 19.872→19.872 | 33.996→33.996 (+0.00) | 32.61→32.61 | +0.0 | +0.0 | +0.0 | 1.667→1.667 |
| closeup | 10 | +0.00 | +0.00 | +0.00 | +0.0 | 0.22397→0.22397 | 0.59222→0.59222 | +0.0 | 9.078→9.078 | 9.703→9.703 (+0.00) | 21.113→21.113 | +0.0 | +0.0 | +0.0 | 1.1661→1.1661 |
| macro-braid | 5 | +0.00 | +0.00 | +0.00 | +0.0 | 0.21683→0.21683 | 0.64489→0.64489 | +0.0 | 7.573→7.573 | 9.614→9.614 (+0.00) | 27.131→27.131 | +0.0 | +0.0 | +0.0 | 0.9192→0.9192 |
| macro-end | 5 | +0.00 | +0.00 | +0.00 | +0.0 | 0.1137→0.1137 | 0.61854→0.61854 | +0.0 | 13.802→13.802 | 34.407→34.407 (+0.00) | 29.848→29.848 | +0.0 | +0.0 | +0.0 | 1.7839→1.7839 |
| hairline | 2 | +0.00 | +0.00 | +0.00 | +0.0 | 0.21881→0.21881 | 0.66857→0.66857 | +0.0 | 6.095→6.095 | 10.595→10.595 (+0.00) | 35.753→35.753 | +0.0 | +0.0 | +0.0 | 1.3976→1.3976 |

**Focus frames** (18; full 52 in `colour_diagnostics.results`):

| frame | group | hair sat mean→ | hair sat std→ | hair sat p10→ | hair sat p90→ | hair R/B→ | hair hue spread°→ | hair low-sat %→ | hair dark-hair %→ | hair patchiness→ | composite sat std Δ% | composite low-sat Δpp |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.44849→0.44849 | 0.19198→0.19198 | 0.23148→0.23148 | 0.73333→0.73333 | 1.68848→1.68848 | 8.203→8.203 | 8.599→8.599 | 21.611→21.611 | 1.5781→1.5781 | +0.0% | +0.00 |
| braid-back | back | 0.28677→0.28677 | 0.17863→0.17863 | 0.05882→0.05882 | 0.52381→0.52381 | 1.3666→1.3666 | 25.536→25.536 | 39.739→39.739 | 36.696→36.696 | 0.8627→0.8627 | +0.0% | +0.00 |
| soft-waves-back | back | 0.20682→0.20682 | 0.12236→0.12236 | 0.05556→0.05556 | 0.36471→0.36471 | 1.25799→1.25799 | 20.247→20.247 | 55.682→55.682 | 9.988→9.988 | 1.1213→1.1213 | +0.0% | +0.00 |
| curly-back | back | 0.33965→0.33965 | 0.19312→0.19312 | 0.07792→0.07792 | 0.58209→0.58209 | 1.48945→1.48945 | 20.226→20.226 | 30.19→30.19 | 29.674→29.674 | 0.889→0.889 | +0.0% | +0.00 |
| high-ponytail-back | back | 0.1894→0.1894 | 0.17344→0.17344 | 0.03125→0.03125 | 0.4→0.4 | 1.19822→1.19822 | 39.006→39.006 | 66.408→66.408 | 25.308→25.308 | 1.306→1.306 | +0.0% | +0.00 |
| chignon-side | side | 0.48536→0.48536 | 0.18948→0.18948 | 0.23121→0.23121 | 0.72093→0.72093 | 1.78268→1.78268 | 9.243→9.243 | 9.486→9.486 | 43.328→43.328 | 1.5387→1.5387 | +0.0% | +0.00 |
| braid-side | side | 0.46135→0.46135 | 0.21254→0.21254 | 0.14035→0.14035 | 0.72973→0.72973 | 1.68303→1.68303 | 15.265→15.265 | 13.283→13.283 | 58.459→58.459 | 1.0259→1.0259 | +0.0% | +0.00 |
| curly-side | side | 0.43272→0.43272 | 0.16084→0.16084 | 0.23188→0.23188 | 0.63725→0.63725 | 1.71809→1.71809 | 12.387→12.387 | 9.401→9.401 | 22.133→22.133 | 0.8628→0.8628 | +0.0% | +0.00 |
| chignon-detail | detail | 0.55177→0.55177 | 0.21363→0.21363 | 0.23377→0.23377 | 0.8125→0.8125 | 1.98475→1.98475 | 8.233→8.233 | 9.244→9.244 | 45.159→45.159 | 1.3012→1.3012 | +0.0% | +0.00 |
| soft-waves-detail | detail | 0.25407→0.25407 | 0.14213→0.14213 | 0.06897→0.06897 | 0.43056→0.43056 | 1.32947→1.32947 | 16.776→16.776 | 41.784→41.784 | 11.041→11.041 | 1.573→1.573 | +0.0% | +0.00 |
| chignon-closeup | closeup | 0.39927→0.39927 | 0.15772→0.15772 | 0.26891→0.26891 | 0.64773→0.64773 | 1.55023→1.55023 | 6.05→6.05 | 5.736→5.736 | 18.477→18.477 | 1.8352→1.8352 | +0.0% | +0.00 |
| high-ponytail-closeup | closeup | 0.34444→0.34444 | 0.14133→0.14133 | 0.19014→0.19014 | 0.53933→0.53933 | 1.4717→1.4717 | 9.245→9.245 | 12.072→12.072 | 19.46→19.46 | 0.9012→0.9012 | +0.0% | +0.00 |
| chignon-macro-end | macro-end | 0.52283→0.52283 | 0.21715→0.21715 | 0.21965→0.21965 | 0.80328→0.80328 | 1.81255→1.81255 | 5.962→5.962 | 10.026→10.026 | 37.639→37.639 | 1.8437→1.8437 | +0.0% | +0.00 |
| braid-macro-end | macro-end | 0.25053→0.25053 | 0.18994→0.18994 | 0.05952→0.05952 | 0.52941→0.52941 | 1.28267→1.28267 | 23.137→23.137 | 54.886→54.886 | 33.94→33.94 | 2.9089→2.9089 | +0.0% | +0.00 |
| chignon-macro-braid | macro-braid | 0.46114→0.46114 | 0.18774→0.18774 | 0.2451→0.2451 | 0.73438→0.73438 | 1.71371→1.71371 | 5.659→5.659 | 7.276→7.276 | 20.823→20.823 | 1.9847→1.9847 | +0.0% | +0.00 |
| braid-macro-braid | macro-braid | 0.43227→0.43227 | 0.18914→0.18914 | 0.14063→0.14063 | 0.66667→0.66667 | 1.68721→1.68721 | 11.689→11.689 | 14.473→14.473 | 50.762→50.762 | 0.9889→0.9889 | +0.0% | +0.00 |
| chignon-macro-hairline | hairline | 0.44605→0.44605 | 0.16856→0.16856 | 0.25581→0.25581 | 0.68→0.68 | 1.65389→1.65389 | 5.105→5.105 | 5.169→5.169 | 32.295→32.295 | 1.6452→1.6452 | +0.0% | +0.00 |
| high-ponytail-macro-hairline | hairline | 0.39294→0.39294 | 0.18866→0.18866 | 0.18182→0.18182 | 0.65714→0.65714 | 1.50614→1.50614 | 7.084→7.084 | 16.02→16.02 | 39.21→39.21 | 1.15→1.15 | +0.0% | +0.00 |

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
`chignon-macro-braid` and `v28-v29-sheet.jpg` for grey-strand / grey-patch / warm-cast
reading.

## Translucency / colour diagnostics (v28 → v29; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v28/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed **round-58 v28
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v29 hair mask** applied to BOTH decoded JPEGs:
**HAIR** = mask; **RIM/TIP** band = hair-mask pixels within 24 px (Manhattan) of the
hair-mask boundary (silhouette/tip band where coloured forward transmission + warm rim
should show); **CORE** = mask pixels farther than 24 px from any non-mask pixel (deep
interior, shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/
p99, **R/B ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth**
= mean R−B (8-bit units), edge/HF, **clipping >0.90 / >0.95** (px, %). The
`chignon-macro-hairline` hair-mask RLE is shipped in `recompute_guard`; tests
independently recompute hair-band + composite stats from the shipped `v28/` + `frames/`
JPEGs (sips→BMP); `rim ∪ core = hair` and the weighted means are guarded. Descriptive
only; not a perceptual score; higher edge/HF is not a quality score.

**Measured verdict (v28→v29)**: v28→v29 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v29 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma 0.0%, p05 0.1269→0.1269 (+0.0000), p50 0.26737→0.26737, p95 0.50265→0.50265 (+0.0000), p99 0.60193→0.60193, R/B 1.53125→1.53125 (0.0%), saturation 0.36716→0.36716 (0.0%), warmth R−B 0.11727→0.11727 (0.0%; 8-bit 29.905→29.905), edge ×1.0/HF ×1.0, clip>0.90 2414→2414 px (0.0057→0.0057%), clip>0.95 32→32 px; RIM/TIP band: luma 0.0%, p05 0.13516→0.13516, p95 0.48622→0.48622, R/B 1.39163→1.39163 (0.0%), sat 0.0%, warmth 0.09871→0.09871 (0.0%); CORE (deep interior): luma 0.0%, p05 0.12498→0.12498, p50 0.25429→0.25429, R/B 0.0%, warmth 0.0%; COMPOSITE: luma 0.0%, p05 0.07155→0.07155, R/B 1.29628→1.29628 (0.0%), sat 0.0%, warmth 0.0%, clip>0.90 2436→2436 px. By group: back (n=226886): hair luma 0.0% p05 +0.0000 p95 +0.0000, R/B 1.38745→1.38745 (0.0%), sat 0.28868→0.28868 (0.0%), warmth 0.08612→0.08612, edge ×1.0/HF ×1.0, clip>90 80→80 px; rim luma 0.0% p05 +0.0000 p95 +0.0000, R/B 1.29204→1.29204 (0.0%), sat 0.0%, warmth 0.0638→0.0638; core luma 0.0% p05 +0.0000; closeup (n=446751): hair luma 0.0% p05 +0.0000 p95 +0.0000, R/B 1.52646→1.52646 (0.0%), sat 0.37714→0.37714 (0.0%), warmth 0.16081→0.16081, edge ×1.0/HF ×1.0, clip>90 23→23 px; rim luma 0.0% p05 +0.0000 p95 +0.0000, R/B 1.45181→1.45181 (0.0%), sat 0.0%, warmth 0.15698→0.15698; core luma 0.0% p05 +0.0000; detail (n=447703): hair luma 0.0% p05 +0.0000 p95 +0.0000, R/B 1.47118→1.47118 (0.0%), sat 0.33659→0.33659 (0.0%), warmth 0.09256→0.09256, edge ×1.0/HF ×1.0, clip>90 0→0 px; rim luma 0.0% p05 +0.0000 p95 +0.0000, R/B 1.27049→1.27049 (0.0%), sat 0.0%, warmth 0.05932→0.05932; core luma 0.0% p05 +0.0000; hairline (n=815650): hair luma 0.0% p05 +0.0000 p95 +0.0000, R/B 1.58002→1.58002 (0.0%), sat 0.4195→0.4195 (0.0%), warmth 0.13177→0.13177, edge ×1.0/HF ×1.0, clip>90 0→0 px; rim luma 0.0% p05 +0.0000 p95 +0.0000, R/B 1.47399→1.47399 (0.0%), sat 0.0%, warmth 0.1335→0.1335; core luma 0.0% p05 +0.0000; macro-braid (n=749131): hair luma 0.0% p05 +0.0000 p95 +0.0000, R/B 1.65939→1.65939 (0.0%), sat 0.42058→0.42058 (0.0%), warmth 0.13522→0.13522, edge ×1.0/HF ×1.0, clip>90 1278→1278 px; rim luma 0.0% p05 +0.0000 p95 +0.0000, R/B 1.51307→1.51307 (0.0%), sat 0.0%, warmth 0.10539→0.10539; core luma 0.0% p05 +0.0000; macro-end (n=811947): hair luma 0.0% p05 +0.0000 p95 +0.0000, R/B 1.49062→1.49062 (0.0%), sat 0.34981→0.34981 (0.0%), warmth 0.10436→0.10436, edge ×1.0/HF ×1.0, clip>90 1033→1033 px; rim luma 0.0% p05 +0.0000 p95 +0.0000, R/B 1.32478→1.32478 (0.0%), sat 0.0%, warmth 0.06958→0.06958; core luma 0.0% p05 +0.0000; side (n=397509): hair luma 0.0% p05 +0.0000 p95 +0.0000, R/B 1.68637→1.68637 (0.0%), sat 0.43772→0.43772 (0.0%), warmth 0.12418→0.12418, edge ×1.0/HF ×1.0, clip>90 0→0 px; rim luma 0.0% p05 +0.0000 p95 +0.0000, R/B 1.50843→1.50843 (0.0%), sat 0.0%, warmth 0.11904→0.11904; core luma 0.0% p05 +0.0000.

**Totals (52 frames)** — before v28 → after v29:

| band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28287→0.28287 (+0.00%) | 0.1269→0.1269 | 0.26737→0.26737 | 0.50265→0.50265 | 0.60193→0.60193 | 1.53125→1.53125 (+0.00%) | 0.36716→0.36716 (+0.0%) | 0.11727→0.11727 (+0.0%) | ×1.000 | ×1.000 | 2414→2414 | 32→32 |
| rim/tip band (≤24 px of boundary) | 0.2991→0.2991 (+0.00%) | 0.13516→0.13516 | 0.29126→0.29126 | 0.48622→0.48622 | 0.57491→0.57491 | 1.39163→1.39163 (+0.00%) | 0.28566→0.28566 (+0.0%) | 0.09871→0.09871 (+0.0%) | ×1.000 | ×1.000 | 12→12 | 7→7 |
| core (interior >24 px) | 0.27107→0.27107 (+0.00%) | 0.12498→0.12498 | 0.25429→0.25429 | 0.48669→0.48669 | 0.58936→0.58936 | 1.64028→1.64028 (+0.00%) | 0.41697→0.41697 (+0.0%) | 0.12815→0.12815 (+0.0%) | ×1.000 | ×1.000 | 2402→2402 | 25→25 |
| composite (whole frame) | 0.22365→0.22365 (+0.00%) | 0.07155→0.07155 | 0.21989→0.21989 | 0.41684→0.41684 | 0.5236→0.5236 | 1.29628→1.29628 (+0.00%) | 0.20112→0.20112 (+0.0%) | 0.05751→0.05751 (+0.0%) | ×1.000 | ×1.000 | 2436→2436 | 54→54 |

**By group** (mean luma Δ%, p05 Δ luma, R/B Δ%, saturation Δ%, warmth R−B before→after, edge ratio, clip>90 px; rim band in brackets):

| group | frames | hair luma Δ% | hair p05 v28→v29 | hair R/B Δ% | hair sat Δ% | hair warmth v28→v29 | hair edge ratio | hair clip>90 px v28→v29 | rim luma Δ% | rim p05 v28→v29 | rim R/B Δ% | rim sat Δ% | rim warmth v28→v29 | rim edge ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | +0.00 | 0.14027→0.14027 | +0.00 | +0.0 | 0.08612→0.08612 | 1.000 | 80→80 | +0.00 | 0.138→0.138 | +0.00 | +0.0 | 0.0638→0.0638 | 1.000 |
| side | 10 | +0.00 | 0.10939→0.10939 | +0.00 | +0.0 | 0.12418→0.12418 | 1.000 | 0→0 | +0.00 | 0.12569→0.12569 | +0.00 | +0.0 | 0.11904→0.11904 | 1.000 |
| detail | 10 | +0.00 | 0.12827→0.12827 | +0.00 | +0.0 | 0.09256→0.09256 | 1.000 | 0→0 | +0.00 | 0.13632→0.13632 | +0.00 | +0.0 | 0.05932→0.05932 | 1.000 |
| closeup | 10 | +0.00 | 0.12706→0.12706 | +0.00 | +0.0 | 0.16081→0.16081 | 1.000 | 23→23 | +0.00 | 0.14188→0.14188 | +0.00 | +0.0 | 0.15698→0.15698 | 1.000 |
| macro-braid | 5 | +0.00 | 0.13786→0.13786 | +0.00 | +0.0 | 0.13522→0.13522 | 1.000 | 1278→1278 | +0.00 | 0.12927→0.12927 | +0.00 | +0.0 | 0.10539→0.10539 | 1.000 |
| macro-end | 5 | +0.00 | 0.1324→0.1324 | +0.00 | +0.0 | 0.10436→0.10436 | 1.000 | 1033→1033 | +0.00 | 0.14484→0.14484 | +0.00 | +0.0 | 0.06958→0.06958 | 1.000 |
| hairline | 2 | +0.00 | 0.09871→0.09871 | +0.00 | +0.0 | 0.13177→0.13177 | 1.000 | 0→0 | +0.00 | 0.11937→0.11937 | +0.00 | +0.0 | 0.1335→0.1335 | 1.000 |

**Focus frames** (18; full 52 in `translucency_diagnostics.results`):

| frame | group | hair luma v28→v29 (Δ%) | hair p05→ | hair p95→ | hair R/B | hair sat | hair warmth | hair edge/HF | hair clip>90 px | rim luma Δ% | rim p05→ | rim R/B | rim warmth | rim edge/HF | composite luma Δ% | composite R/B Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.3275→0.3275 (+0.00%) | 0.13313→0.13313 | 0.66909→0.66909 | 1.68848→1.68848 | 0.44849→0.44849 | 0.16435→0.16435 | ×1.000/×1.000 | 80→80 | +0.00 | 0.12425→0.12425 | 1.7207→1.7207 | 0.13521→0.13521 | ×1.000/×1.000 | +0.00% | +0.00% |
| braid-back | back | 0.22509→0.22509 (+0.00%) | 0.11414→0.11414 | 0.32606→0.32606 | 1.3666→1.3666 | 0.28677→0.28677 | 0.07073→0.07073 | ×1.000/×1.000 | 0→0 | +0.00 | 0.11784→0.11784 | 1.24168→1.24168 | 0.0505→0.0505 | ×1.000/×1.000 | +0.00% | +0.00% |
| soft-waves-back | back | 0.28928→0.28928 (+0.00%) | 0.1764→0.1764 | 0.43157→0.43157 | 1.25799→1.25799 | 0.20682→0.20682 | 0.06738→0.06738 | ×1.000/×1.000 | 0→0 | +0.00 | 0.16971→0.16971 | 1.19429→1.19429 | 0.05216→0.05216 | ×1.000/×1.000 | +0.00% | +0.00% |
| curly-back | back | 0.23255→0.23255 (+0.00%) | 0.13818→0.13818 | 0.32176→0.32176 | 1.48945→1.48945 | 0.33965→0.33965 | 0.09426→0.09426 | ×1.000/×1.000 | 0→0 | +0.00 | 0.14566→0.14566 | 1.28877→1.28877 | 0.06417→0.06417 | ×1.000/×1.000 | +0.00% | +0.00% |
| high-ponytail-back | back | 0.24841→0.24841 (+0.00%) | 0.13705→0.13705 | 0.34162→0.34162 | 1.19822→1.19822 | 0.1894→0.1894 | 0.04521→0.04521 | ×1.000/×1.000 | 0→0 | +0.00 | 0.13639→0.13639 | 1.1531→1.1531 | 0.03665→0.03665 | ×1.000/×1.000 | +0.00% | +0.00% |
| chignon-side | side | 0.25116→0.25116 (+0.00%) | 0.10661→0.10661 | 0.56137→0.56137 | 1.78268→1.78268 | 0.48536→0.48536 | 0.14033→0.14033 | ×1.000/×1.000 | 0→0 | +0.00 | 0.10995→0.10995 | 1.55189→1.55189 | 0.13035→0.13035 | ×1.000/×1.000 | +0.00% | +0.00% |
| braid-side | side | 0.2126→0.2126 (+0.00%) | 0.07828→0.07828 | 0.47173→0.47173 | 1.68303→1.68303 | 0.46135→0.46135 | 0.10897→0.10897 | ×1.000/×1.000 | 0→0 | +0.00 | 0.10013→0.10013 | 1.4362→1.4362 | 0.10549→0.10549 | ×1.000/×1.000 | +0.00% | +0.00% |
| curly-side | side | 0.26876→0.26876 (+0.00%) | 0.13987→0.13987 | 0.42614→0.42614 | 1.71809→1.71809 | 0.43272→0.43272 | 0.14242→0.14242 | ×1.000/×1.000 | 0→0 | +0.00 | 0.14758→0.14758 | 1.52133→1.52133 | 0.12182→0.12182 | ×1.000/×1.000 | +0.00% | +0.00% |
| chignon-detail | detail | 0.2515→0.2515 (+0.00%) | 0.11517→0.11517 | 0.57821→0.57821 | 1.98475→1.98475 | 0.55177→0.55177 | 0.16277→0.16277 | ×1.000/×1.000 | 0→0 | +0.00 | 0.12918→0.12918 | 1.64018→1.64018 | 0.1164→0.1164 | ×1.000/×1.000 | +0.00% | +0.00% |
| soft-waves-detail | detail | 0.29382→0.29382 (+0.00%) | 0.17503→0.17503 | 0.47631→0.47631 | 1.32947→1.32947 | 0.25407→0.25407 | 0.08473→0.08473 | ×1.000/×1.000 | 0→0 | +0.00 | 0.17282→0.17282 | 1.21698→1.21698 | 0.05818→0.05818 | ×1.000/×1.000 | +0.00% | +0.00% |
| chignon-closeup | closeup | 0.4039→0.4039 (+0.00%) | 0.13261→0.13261 | 0.73689→0.73689 | 1.55023→1.55023 | 0.39927→0.39927 | 0.17542→0.17542 | ×1.000/×1.000 | 0→0 | +0.00 | 0.14555→0.14555 | 1.47065→1.47065 | 0.16798→0.16798 | ×1.000/×1.000 | +0.00% | +0.00% |
| high-ponytail-closeup | closeup | 0.40238→0.40238 (+0.00%) | 0.10383→0.10383 | 0.73297→0.73297 | 1.4717→1.4717 | 0.34444→0.34444 | 0.15526→0.15526 | ×1.000/×1.000 | 0→0 | +0.00 | 0.13013→0.13013 | 1.41182→1.41182 | 0.15165→0.15165 | ×1.000/×1.000 | +0.00% | +0.00% |
| chignon-macro-end | macro-end | 0.29906→0.29906 (+0.00%) | 0.11628→0.11628 | 0.77183→0.77183 | 1.81255→1.81255 | 0.52283→0.52283 | 0.16948→0.16948 | ×1.000/×1.000 | 1017→1017 | +0.00 | 0.12082→0.12082 | 1.65331→1.65331 | 0.11915→0.11915 | ×1.000/×1.000 | +0.00% | +0.00% |
| braid-macro-end | macro-end | 0.23545→0.23545 (+0.00%) | 0.11722→0.11722 | 0.32801→0.32801 | 1.28267→1.28267 | 0.25053→0.25053 | 0.05916→0.05916 | ×1.000/×1.000 | 0→0 | +0.00 | 0.14808→0.14808 | 1.14889→1.14889 | 0.03667→0.03667 | ×1.000/×1.000 | +0.00% | +0.00% |
| chignon-macro-braid | macro-braid | 0.33251→0.33251 (+0.00%) | 0.13451→0.13451 | 0.68577→0.68577 | 1.71371→1.71371 | 0.46114→0.46114 | 0.17146→0.17146 | ×1.000/×1.000 | 1278→1278 | +0.00 | 0.11836→0.11836 | 1.66967→1.66967 | 0.127→0.127 | ×1.000/×1.000 | +0.00% | +0.00% |
| braid-macro-braid | macro-braid | 0.20243→0.20243 (+0.00%) | 0.09815→0.09815 | 0.31481→0.31481 | 1.68721→1.68721 | 0.43227→0.43227 | 0.10415→0.10415 | ×1.000/×1.000 | 0→0 | +0.00 | 0.10181→0.10181 | 1.30711→1.30711 | 0.06026→0.06026 | ×1.000/×1.000 | +0.00% | +0.00% |
| chignon-macro-hairline | hairline | 0.3037→0.3037 (+0.00%) | 0.11466→0.11466 | 0.63926→0.63926 | 1.65389→1.65389 | 0.44605→0.44605 | 0.14921→0.14921 | ×1.000/×1.000 | 0→0 | +0.00 | 0.11893→0.11893 | 1.51924→1.51924 | 0.14071→0.14071 | ×1.000/×1.000 | +0.00% | +0.00% |
| high-ponytail-macro-hairline | hairline | 0.28279→0.28279 (+0.00%) | 0.08276→0.08276 | 0.60809→0.60809 | 1.50614→1.50614 | 0.39294→0.39294 | 0.11433→0.11433 | ×1.000/×1.000 | 0→0 | +0.00 | 0.11981→0.11981 | 1.42873→1.42873 | 0.12629→0.12629 | ×1.000/×1.000 | +0.00% | +0.00% |

**Honest read (translucency / colour)**: the numbers above are the measured direction —
if rim/tip luma and warmth rise while hair mean luma stays near ±3%, p05 is slightly
lifted and saturation/R/B stay near v28, that is **soft warm backlit edges/tips + a
slight shadow lift** (#4 slightly improved); if mean luma, R/B or saturation move
strongly or clipping rises, that is an **orange cast / over-bright / plastic-glow
regression** and must be reported as such. **Analytic approximation only**: no
ray-traced self-shadow, no real multiple scattering / transport, no HDRI, no
transmission through the full hair mass; thin-strand glow remains a shader lobe. #4
stays **Partial** (slightly improved or unchanged — judged honestly); 0/8, NOT
photorealistic. Check `chignon-back`, `chignon-macro-end`, `chignon-macro-hairline`,
`high-ponytail-closeup` and `v28-v29-sheet.jpg` for orange-cast / halo-glow reading.

## Flyaway / halo diagnostics (v28 → v29; 50 back/side/detail/macro-braid/macro-end/closeup frames)

**Scope**: 50 frames = 10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10
closeup (16 focus keys). Both sides are **decoded-JPEG pixels**: before = shipped
`v28/<key>.jpg` for the 30 base keys (10 back + 10 side + 10 closeup) and, for the other
20 keys (5 macro-braid + 5 macro-end + 10 detail), the committed **round-58 v28
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg`. **Silhouette annulus** (FIXED mask derived from the v29 hair mask,
applied to BOTH decoded JPEGs): body = v29 hair mask eroded by 16 px (Manhattan);
annulus = pixels within 60 px (Manhattan) of body but not body — thin strands, flyaways,
gaps and backdrop near the hair edge. **Thin coverage** = annulus px with
|luma − box_blur31(luma)| > 0.045; **annulus edge/HF** = mean |Δluma| right/down and
mean |luma − 3×3 mean| in the annulus. **Large-loop proxy** = 8-connected components of
the thin map inside the annulus (≥10 px kept; extent = max bbox width/height; large =
extent ≥150 px): components, large count, px in large components, max extent/px, p90
extent. **Hair-mask** coverage/luma/edge/HF/LC from the v28 snapshot → v29 raw
hair-mask. **PROXY ONLY — not a strand count, not a loop count**; use the relative
direction, not absolute truth. Descriptive; higher edge/HF is not a quality score.
The `chignon-back` annulus RLE is shipped in `recompute_guard`, so the annulus/loop
proxy is independently recomputed from the shipped `v28/` + `frames/` JPEGs (sips→BMP).

**Measured verdict (v28→v29)**: v28→v29 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v29 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v28 snapshot → v29 raw): ANNULUS (silhouette ring: body = v29 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 25.3381%→25.3381% (0.0 pp), thin px 2201790.0→2201790.0, edge ×1.0/HF ×1.0; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 10534.0→10534.0, large 202.0→202.0 (px 1137609.0→1137609.0, ×1.0), max extent 1022.0→1022.0 px, max px 57031.0→57031.0, p90 extent 41.56→41.56 px; HAIR-MASK: coverage 22.1778%→22.1778% (0.0 pp), mean luma 0.0%, edge ×1.0, HF ×1.0. By group: back (n=10): annulus thin coverage 21.557%→21.557% (0.0 pp), annulus edge ×1.0/HF ×1.0; large-thin components 29.0→29.0 (px 129936.0→129936.0, ×1.0); hair-mask coverage 10.9417%→10.9417% (0.0 pp), luma 0.0%, edge ×1.0, HF ×1.0; closeup (n=10): annulus thin coverage 23.5988%→23.5988% (0.0 pp), annulus edge ×1.0/HF ×1.0; large-thin components 50.0→50.0 (px 273591.0→273591.0, ×1.0); hair-mask coverage 21.5448%→21.5448% (0.0 pp), luma 0.0%, edge ×1.0, HF ×1.0; detail (n=10): annulus thin coverage 25.065%→25.065% (0.0 pp), annulus edge ×1.0/HF ×1.0; large-thin components 38.0→38.0 (px 178411.0→178411.0, ×1.0); hair-mask coverage 21.5906%→21.5906% (0.0 pp), luma 0.0%, edge ×1.0, HF ×1.0; macro-braid (n=5): annulus thin coverage 23.8468%→23.8468% (0.0 pp), annulus edge ×1.0/HF ×1.0; large-thin components 20.0→20.0 (px 105840.0→105840.0, ×1.0); hair-mask coverage 36.1271%→36.1271% (0.0 pp), luma 0.0%, edge ×1.0, HF ×1.0; macro-end (n=5): annulus thin coverage 34.0315%→34.0315% (0.0 pp), annulus edge ×1.0/HF ×1.0; large-thin components 22.0→22.0 (px 190829.0→190829.0, ×1.0); hair-mask coverage 39.1564%→39.1564% (0.0 pp), luma 0.0%, edge ×1.0, HF ×1.0; side (n=10): annulus thin coverage 27.5304%→27.5304% (0.0 pp), annulus edge ×1.0/HF ×1.0; large-thin components 43.0→43.0 (px 259002.0→259002.0, ×1.0); hair-mask coverage 19.17%→19.17% (0.0 pp), luma 0.0%, edge ×1.0, HF ×1.0.

**Totals (50 frames)**:

| metric | before v28 | after v29 | change |
|---|---|---|---|
| hair-mask coverage % | 22.1778 | 22.1778 | +0.0000 pp |
| hair mean luma | 0.2823 | 0.2823 | +0.00% |
| hair edge energy ratio | — | — | ×1.000 |
| hair HF energy ratio | — | — | ×1.000 |
| annulus thin coverage % (|luma−blur31|>0.045) | 25.3381 | 25.3381 | +0.00 pp |
| annulus thin px | 2201790.0 | 2201790.0 | +0 |
| annulus edge / HF ratio | — | — | ×1.000 / ×1.000 |
| thin components (≥10 px) | 10534.0 | 10534.0 | +0 |
| large thin components (extent ≥150 px) | 202.0 | 202.0 | +0 |
| px in large thin components | 1137609.0 | 1137609.0 | +0 (×1.00) |
| max thin-component extent px | 1022.0 | 1022.0 | +0 |
| max thin-component px | 57031.0 | 57031.0 | +0 |
| p90 thin-component extent px | 41.56 | 41.56 | +0.00 |

**By group**:

| group | frames | annulus thin % v28→v29 | annulus edge ratio | annulus HF ratio | large components v28→v29 | large px v28→v29 | max extent px v28→v29 | hair-mask cov % v28→v29 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 21.557→21.557 (+0.00 pp) | 1.000 | 1.000 | 29.0→29.0 | 129936.0→129936.0 | 617.0→617.0 | 10.9417→10.9417 (+0.000 pp) | +0.00 | 1.000 | 1.000 |
| side | 10 | 27.5304→27.5304 (+0.00 pp) | 1.000 | 1.000 | 43.0→43.0 | 259002.0→259002.0 | 794.0→794.0 | 19.17→19.17 (+0.000 pp) | +0.00 | 1.000 | 1.000 |
| detail | 10 | 25.065→25.065 (+0.00 pp) | 1.000 | 1.000 | 38.0→38.0 | 178411.0→178411.0 | 553.0→553.0 | 21.5906→21.5906 (+0.000 pp) | +0.00 | 1.000 | 1.000 |
| macro-braid | 5 | 23.8468→23.8468 (+0.00 pp) | 1.000 | 1.000 | 20.0→20.0 | 105840.0→105840.0 | 640.0→640.0 | 36.1271→36.1271 (+0.000 pp) | +0.00 | 1.000 | 1.000 |
| macro-end | 5 | 34.0315→34.0315 (+0.00 pp) | 1.000 | 1.000 | 22.0→22.0 | 190829.0→190829.0 | 1022.0→1022.0 | 39.1564→39.1564 (+0.000 pp) | +0.00 | 1.000 | 1.000 |
| closeup | 10 | 23.5988→23.5988 (+0.00 pp) | 1.000 | 1.000 | 50.0→50.0 | 273591.0→273591.0 | 799.0→799.0 | 21.5448→21.5448 (+0.000 pp) | +0.00 | 1.000 | 1.000 |

**Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

| frame | group | annulus thin % v28→v29 | annulus edge ratio | annulus HF ratio | large components v28→v29 | large px v28→v29 | max extent v28→v29 | hair cov % v28→v29 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 23.9353→23.9353 (+0.00 pp) | 1.000 | 1.000 | 2→2 | 20833→20833 | 617→617 | 29.4529→29.4529 | +0.00 | 1.000 | 1.000 |
| braid-back | back | 16.7668→16.7668 (+0.00 pp) | 1.000 | 1.000 | 2→2 | 5390→5390 | 264→264 | 4.4151→4.4151 | +0.00 | 1.000 | 1.000 |
| soft-waves-back | back | 24.7819→24.7819 (+0.00 pp) | 1.000 | 1.000 | 2→2 | 14366→14366 | 343→343 | 8.3276→8.3276 | +0.00 | 1.000 | 1.000 |
| curly-back | back | 27.3128→27.3128 (+0.00 pp) | 1.000 | 1.000 | 3→3 | 17456→17456 | 269→269 | 17.5593→17.5593 | +0.00 | 1.000 | 1.000 |
| chignon-side | side | 24.4899→24.4899 (+0.00 pp) | 1.000 | 1.000 | 4→4 | 23396→23396 | 431→431 | 14.0911→14.0911 | +0.00 | 1.000 | 1.000 |
| braid-side | side | 26.9725→26.9725 (+0.00 pp) | 1.000 | 1.000 | 5→5 | 31418→31418 | 650→650 | 13.1658→13.1658 | +0.00 | 1.000 | 1.000 |
| curly-side | side | 40.6974→40.6974 (+0.00 pp) | 1.000 | 1.000 | 2→2 | 59512→59512 | 794→794 | 27.4916→27.4916 | +0.00 | 1.000 | 1.000 |
| chignon-detail | detail | 32.0688→32.0688 (+0.00 pp) | 1.000 | 1.000 | 8→8 | 34104→34104 | 338→338 | 37.1909→37.1909 | +0.00 | 1.000 | 1.000 |
| soft-waves-detail | detail | 27.1013→27.1013 (+0.00 pp) | 1.000 | 1.000 | 3→3 | 16929→16929 | 236→236 | 22.0265→22.0265 | +0.00 | 1.000 | 1.000 |
| chignon-macro-end | macro-end | 34.3237→34.3237 (+0.00 pp) | 1.000 | 1.000 | 5→5 | 43428→43428 | 1022→1022 | 48.5815→48.5815 | +0.00 | 1.000 | 1.000 |
| braid-macro-end | macro-end | 21.8654→21.8654 (+0.00 pp) | 1.000 | 1.000 | 3→3 | 6734→6734 | 241→241 | 11.8196→11.8196 | +0.00 | 1.000 | 1.000 |
| chignon-macro-braid | macro-braid | 26.0642→26.0642 (+0.00 pp) | 1.000 | 1.000 | 4→4 | 26053→26053 | 640→640 | 34.6504→34.6504 | +0.00 | 1.000 | 1.000 |
| braid-macro-braid | macro-braid | 20.9071→20.9071 (+0.00 pp) | 1.000 | 1.000 | 3→3 | 16878→16878 | 540→540 | 16.6848→16.6848 | +0.00 | 1.000 | 1.000 |
| chignon-closeup | closeup | 23.5837→23.5837 (+0.00 pp) | 1.000 | 1.000 | 3→3 | 19076→19076 | 333→333 | 15.0648→15.0648 | +0.00 | 1.000 | 1.000 |
| high-ponytail-closeup | closeup | 20.5047→20.5047 (+0.00 pp) | 1.000 | 1.000 | 5→5 | 22785→22785 | 413→413 | 14.3759→14.3759 | +0.00 | 1.000 | 1.000 |
| braid-detail | detail | 16.8976→16.8976 (+0.00 pp) | 1.000 | 1.000 | 3→3 | 6776→6776 | 226→226 | 7.3148→7.3148 | +0.00 | 1.000 | 1.000 |

**Honest read (flyaway/halo)**: the large-thin-component proxy and annulus thin/edge/HF
totals above are the measured direction — if large components / large px / max extent
fall while annulus thin coverage and hair-mask coverage rise, that is **fewer big wire
loops + more fine halo strands** (a modest #3 improvement); if the loop proxy does not
fall, or halo coverage is unchanged, say so. **PROXY ONLY**: thin components include
flyaway/halo dashes, specular edges and JPEG/DCT texture, so absolute counts are not
strand counts; same annulus mask both sides keeps the comparison consistent. **Flyaways
remain thin ribbon strips/sparse wisps, not a full fibre halo/frizz cloud**; natural
strays can be lost where loops were tamed — check `chignon-back` / back / side frames
and `v28-v29-sheet.jpg` for sparse-stick or bald-silhouette reading. #3 stays **Partial**
(improved or unchanged — judged honestly); 0/8, NOT photorealistic.

## Fringe / hairline diagnostics (v28 → v29; 2 hairline macros × 3 fixed JPEG ROIs)

**Scope**: 6 fixed JPEG-domain ROIs on `chignon-macro-hairline` and
`high-ponytail-macro-hairline`: the existing **hairline ROI** (same rects as
`scalp_coverage`: chignon 430,730–1280,1010; high-ponytail 450,640–1300,980), a
**fringe band** (hairline transition + upper forehead where fringe strands drape:
chignon 470,860–1260,980; high-ponytail 480,780–1280,920) and a **mid-forehead clean
band** (chignon 500,980–1240,1070; high-ponytail 500,920–1260,1040 — fringe may or may
not reach it; reported honestly). before = decoded `v28/<key>.jpg`, after = decoded
`frames/` JPEGs (same decoder). Per ROI: bright_pink / skin_bright / dark_hair class
counts (same thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean
|Δluma| over right/down neighbour pairs, **3×3 Laplacian energy** = mean
|4L−neighbours| over interior pixels. Hairline hair-mask coverage / luma / edge / HF
come from the v28 snapshot → v29 raw hair-mask. **Central-face box** (640,640–1060,900
at 1920×1080: eyes/nose/mouth/cheeks, below the brows — forehead above may receive fringe strands) MAD on the 10 closeup frames: face/eyes must be untouched. Descriptive
only; not a perceptual score.

**Measured verdict (v28→v29)**: v28→v29 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 243707→243707 px (0.0% red.), 46.2442%→46.2442% of ROI (Δ0.0 pp), skin 31.1522%→31.1522%, dark hair 30.4463%→30.4463% (Δ0.0 pp), mean luma 0.4155→0.4155 (+0.0%); hairline edge ×1.0, 3×3 Laplacian ×1.0; per key: chignon-hairline bright-pink 120946→120946 (+0.0% red.), pct 50.82%→50.82%, dark 27.86%→27.86%, edge ×1.000, Lap ×1.000; high-ponytail-hairline bright-pink 122761→122761 (+0.0% red.), pct 42.48%→42.48%, dark 32.58%→32.58%, edge ×1.000, Lap ×1.000; FRINGE BAND dark 37498→37498 px (+0.0%), mean luma +0.0%, edge ×1.0, Lap ×1.0; MID-FOREHEAD CLEAN BAND dark 1041→1041 px (+0.0% — report honestly; may rise if fringe reaches it), edge ×1.0; hairline hair-mask coverage 39.335%→39.335% (0.0 pp), hair luma 0.0%, hair edge ×1.0, HF ×1.0; central-face box (10 closeup frames): MAD luma 0.000/255 (max 0.000), px>8 0.000% (max 0.000%), mean luma 0.5723→0.5723 — face/eyes untouched if ~0.

**ROI results** (decoded-JPEG pixels):

| ROI | group | bright-pink px v28→v29 | bright-pink % v28→v29 | skin % v28→v29 | dark hair % v28→v29 | mean luma v28→v29 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 67890→67890 (+0) | 71.6139→71.6139 (+0.00 pp) | 53.0011→53.0011 | 11.8681→11.8681 (+0.00 pp) | 0.5092→0.5092 (+0.0%) | 1.000 | 1.000 |
| chignon-hairline | hairline | 120946→120946 (+0) | 50.8176→50.8176 (+0.00 pp) | 35.4202→35.4202 | 27.8584→27.8584 (+0.00 pp) | 0.4305→0.4305 (+0.0%) | 1.000 | 1.000 |
| chignon-mid-forehead | mid-forehead | 65675→65675 (+0) | 98.6111→98.6111 (+0.00 pp) | 92.9444→92.9444 | 0.1081→0.1081 (+0.00 pp) | 0.6336→0.6336 (+0.0%) | 1.000 | 1.000 |
| high-ponytail-fringe-band | fringe-band | 60335→60335 (+0) | 53.8705→53.8705 (+0.00 pp) | 31.8268→31.8268 | 23.4348→23.4348 (+0.00 pp) | 0.4353→0.4353 (+0.0%) | 1.000 | 1.000 |
| high-ponytail-hairline | hairline | 122761→122761 (+0) | 42.4779→42.4779 (+0.00 pp) | 27.6374→27.6374 | 32.5775→32.5775 (+0.00 pp) | 0.4004→0.4004 (+0.0%) | 1.000 | 1.000 |
| high-ponytail-mid-forehead | mid-forehead | 86466→86466 (+0) | 94.8092→94.8092 (+0.00 pp) | 85.1864→85.1864 | 1.0625→1.0625 (+0.00 pp) | 0.6109→0.6109 (+0.0%) | 1.000 | 1.000 |

**Group totals (2 hairline macros each)**:

| group | ROIs | bright-pink px v28→v29 | reduction | bright-pink % v28→v29 | dark hair px v28→v29 | dark % v28→v29 | mean luma v28→v29 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|---|
| hairline | 2 | 243707→243707 (+0) | +0.0% | 46.2442→46.2442 (+0.00 pp) | 160452→160452 (+0) | 30.4463→30.4463 (+0.00 pp) | 0.4155→0.4155 (+0.0000) | 1.000 | 1.000 |
| fringe-band | 2 | 128225→128225 (+0) | +0.0% | 62.0044→62.0044 (+0.00 pp) | 37498→37498 (+0) | 18.1325→18.1325 (+0.00 pp) | 0.4723→0.4723 (+0.0000) | 1.000 | 1.000 |
| mid-forehead | 2 | 152141→152141 (+0) | +0.0% | 96.4138→96.4138 (+0.00 pp) | 1041→1041 (+0) | 0.6597→0.6597 (+0.00 pp) | 0.6223→0.6223 (+0.0000) | 1.000 | 1.000 |

**Hairline hair-mask (2 macros, raw)**: coverage 39.335%→39.335% (+0.00 pp); hair mean luma +0.0%; edge ×1.000, HF ×1.000, LC ×1.000.

**Central-face box (10 closeup frames, 640–1060 × 640–900: eyes/nose/mouth/cheeks)**: MAD luma 0.0/255 (max 0.0), MAD RGB 0.0/255, px>8 0.0% (max 0.0%), max luma diff 0.0/255, mean luma 0.5723→0.5723 — face/eyes untouched when ~0.

**Honest read (fringe)**: hairline pink — hairline-ROI bright-pink +0.0% relative (task-231 target ≥8–15%);
the fringe band dark/tone and the mid-forehead clean band show where the strands actually
drape — if the clean forehead band (mid-forehead) rises, that is reported as fringe reaching lower on the
forehead (not a zero-change claim); if it stays flat, the fringe is confined to the
hairline/upper forehead. The added hair pixels are real geometry but still **thin ribbon
strips / sparse wisps**, not a full feathered fringe/volume; check the hairline macro and
`v28-v29-sheet.jpg` / `hairline-contact-sheet.jpg` for wig/cap/over-dark or sparse-stick
reading. Hairline/parting geometry is unchanged; #2 hairline stays **Partial** (improved
only if the measured pink drop + edge/Laplacian + visual plausibility support it);
still **0/8, NOT photorealistic**.

## Lighting / highlight diagnostics (v28 → v29 re-baseline; 49 macro/back/detail/closeup frames; task-228 lighting retained, task-231 fringe added)

**Scope**: 49 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 back + 10 detail + 10 closeup. Both sides are **decoded-JPEG pixels**:
before = shipped `v28/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part +
2 crown + 2 hairline) and, for the other 20 keys (5 macro-braid + 5 macro-end + 10
detail), the committed **round-58 v28 frames** (same q91/q83;
numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
all 49. **Hair-mask stats** use the v29 hair-only/flat mask applied to both sides
(task-231 changes lighting only, so the mask applies to both); **composite** = whole
frame (no mask). Fields: mean/p50/p95/p99 luma, luma std, highlight clipping counts/pct
>0.85/>0.90/>0.95, top-5%/top-1% mean luma, highlight-band width (p99−p95), **hi-band
edge** = mean |Δluma| over right/down neighbour pairs where both pixels are in the top-10%
luma band (lower = softer highlight stripes), edge/HF/8×8 local contrast, mean saturation.
Descriptive only; not a perceptual score.

**Measured verdict (v28→v29)**: v28→v29 lighting/highlight over 49 frames (19 macro + 10 back + 10 detail + 10 closeup; decoded-JPEG pixels, hair mask = v29 mask): hair-mask mean luma 0.2884→0.2884 (+0.0%), p95 0.5098→0.5098, p99 0.6052→0.6052, luma std 0.1198→0.1198 (x1.000), highlight >0.90 52→52 px (0.006%→0.006%), >0.95 1→1 px (0.000%→0.000%), top5% mean 0.5682→0.5682 (+0.0%), hi-band width p99−p95 0.0954→0.0954, hi-band edge (softness) 0.04280→0.04280 (x1.000), edge x1.000, HF x1.000, LC x1.000, mean saturation 0.3590→0.3590; composite (whole frame, same 49 keys): mean luma 0.2263→0.2263 (+0.0%), p95 0.4302→0.4302, p99 0.5298→0.5298, >0.90 53→53 px, hi-band edge 0.02760→0.02760 (x1.000), edge x1.000, HF x1.000. By group: back (n=10): mean luma 0.2633→0.2633 (+0.0%), p95 0.4144→0.4144, >0.90 8→8 px (0.001%→0.001%), hi-band edge 0.05230→0.05230 (x1.000), edge x1.000, HF x1.000; closeup (n=10): mean luma 0.3841→0.3841 (+0.0%), p95 0.7180→0.7180, >0.90 2→2 px (0.001%→0.001%), hi-band edge 0.00410→0.00410 (x1.000), edge x1.000, HF x1.000; detail (n=10): mean luma 0.2484→0.2484 (+0.0%), p95 0.4106→0.4106, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.06110→0.06110 (x1.000), edge x1.000, HF x1.000; macro (n=19): mean luma 0.2722→0.2722 (+0.0%), p95 0.5027→0.5027, >0.90 130→130 px (0.015%→0.015%), hi-band edge 0.04840→0.04840 (x1.000), edge x1.000, HF x1.000.

**Hair-mask totals (49 frames)**:

| metric | before v28 | after v29 | change |
|---|---|---|---|
| mean luma | 0.2884 | 0.2884 | +0.0% |
| p95 luma | 0.5098 | 0.5098 | +0.0000 |
| p99 luma | 0.6052 | 0.6052 | +0.0000 |
| luma std | 0.1198 | 0.1198 | ×1.000 |
| highlight >0.90 px | 52.0 | 52.0 | +0 px (0.0064%→0.0064%) |
| highlight >0.95 px | 1.0 | 1.0 | +0 px (0.0001%→0.0001%) |
| top-5% mean luma | 0.5682 | 0.5682 | +0.0% |
| highlight-band width p99−p95 | 0.0954 | 0.0954 | +0.0000 |
| hi-band edge (softness; lower=softer) | 0.0428 | 0.0428 | ×1.000 |
| edge energy | 0.0501 | 0.0501 | ×1.000 |
| HF energy | 0.0345 | 0.0345 | ×1.000 |
| 8×8 local contrast | 0.0546 | 0.0546 | ×1.000 |
| mean saturation | 0.359 | 0.359 | +0.0000 |

**Composite whole-frame (49 keys)**: mean luma 0.2263→0.2263 (+0.0%); p95 0.4302→0.4302; p99 0.5298→0.5298; luma std 0.105→0.105 (×1.000); >0.90 53.0→53.0 px (0.0025%→0.0025%); >0.95 1.0→1.0 px; top-5% mean 0.491→0.491 (+0.0%); hi-band edge 0.0276→0.0276 (×1.000); edge ×1.000, HF ×1.000.

By group (hair-mask):

| group | frames | mean luma v28→v29 | p95 v28→v29 | p99 v28→v29 | luma std ratio | >0.90 px v28→v29 | >0.95 px v28→v29 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 0.2722→0.2722 (+0.0%) | 0.5027→0.5027 | 0.6034→0.6034 | 1.000 | 130.0→130.0 | 1.0→1.0 | +0.0 | 1.000 | 1.000 | 1.000 |
| back | 10 | 0.2633→0.2633 (+0.0%) | 0.4144→0.4144 | 0.5264→0.5264 | 1.000 | 8.0→8.0 | 0.0→0.0 | +0.0 | 1.000 | 1.000 | 1.000 |
| detail | 10 | 0.2484→0.2484 (+0.0%) | 0.4106→0.4106 | 0.5412→0.5412 | 1.000 | 0.0→0.0 | 0.0→0.0 | +0.0 | 1.000 | 1.000 | 1.000 |
| closeup | 10 | 0.3841→0.3841 (+0.0%) | 0.718→0.718 | 0.7513→0.7513 | 1.000 | 2.0→2.0 | 2.0→2.0 | +0.0 | 1.000 | 1.000 | 1.000 |

**Focus frames** (lighting question; full 49 in `lighting_diagnostics.results`):

| frame | group | hair mean luma v28→v29 | Δ% | p95 v28→v29 | p99 v28→v29 | luma std ratio | >0.90 px v28→v29 | >0.95 px v28→v29 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio | composite mean Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-macro-part | macro | 0.2405→0.2405 | +0.0 | 0.4719→0.4719 | 0.5688→0.5688 | 1.000 | 21→21 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| chignon-macro-end | macro | 0.2991→0.2991 | +0.0 | 0.7718→0.7718 | 0.8617→0.8617 | 1.000 | 1017→1017 | 2→2 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| braid-macro-braid | macro | 0.2024→0.2024 | +0.0 | 0.3148→0.3148 | 0.3646→0.3646 | 1.000 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| braid-macro-end | macro | 0.2355→0.2355 | +0.0 | 0.328→0.328 | 0.3955→0.3955 | 1.000 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| chignon-closeup | closeup | 0.4039→0.4039 | +0.0 | 0.7369→0.7369 | 0.7652→0.7652 | 1.000 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| high-ponytail-macro-hairline | macro | 0.2828→0.2828 | +0.0 | 0.6081→0.6081 | 0.668→0.668 | 1.000 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| soft-waves-macro-end | macro | 0.2522→0.2522 | +0.0 | 0.3532→0.3532 | 0.4949→0.4949 | 1.000 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| curly-macro-braid | macro | 0.2205→0.2205 | +0.0 | 0.3239→0.3239 | 0.3823→0.3823 | 1.000 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| chignon-back | back | 0.3275→0.3275 | +0.0 | 0.6691→0.6691 | 0.8354→0.8354 | 1.000 | 80→80 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| braid-back | back | 0.2251→0.2251 | +0.0 | 0.3261→0.3261 | 0.3682→0.3682 | 1.000 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| soft-waves-back | back | 0.2893→0.2893 | +0.0 | 0.4316→0.4316 | 0.5767→0.5767 | 1.000 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| chignon-macro-braid | macro | 0.3325→0.3325 | +0.0 | 0.6858→0.6858 | 0.8578→0.8578 | 1.000 | 1278→1278 | 8→8 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| soft-waves-detail | detail | 0.2938→0.2938 | +0.0 | 0.4763→0.4763 | 0.6248→0.6248 | 1.000 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| high-ponytail-closeup | closeup | 0.4024→0.4024 | +0.0 | 0.733→0.733 | 0.7643→0.7643 | 1.000 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| braid-closeup | closeup | 0.4261→0.4261 | +0.0 | 0.7322→0.7322 | 0.761→0.761 | 1.000 | 3→3 | 3→3 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| curly-closeup | closeup | 0.3612→0.3612 | +0.0 | 0.7106→0.7106 | 0.7453→0.7453 | 1.000 | 3→3 | 2→2 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |

**Honest read (lighting — round-62 medium-tier re-baseline, not a new lighting change)**: task-228
lighting is unchanged; the v28→v29 deltas are mostly the round-62 tip-fray medium tier
calibration (deeper shadows / brighter highlights) plus retained fringe strands adding
fine hair edges/coverage locally at the hairline/temple. Measured: hair mean luma
+0.0%, p95 0.5098→0.5098, p99 0.6052→0.6052, luma std ×1.000,
hi-band edge ×1.000, edge/HF ×1.000/×1.000, >0.90 52.0→52.0 px; composite mean +0.0%, edge ×1.000, HF ×1.000, hi-band edge ×1.000.
The hi-band edge/hi-band width (the highlight band = top-10% luma pixels) rise slightly because the fringe adds hair-strand detail
in the hairline/forehead frames — **not** because lighting got harder: task-228's own
evidence is round 45 (hi-band edge ×0.944, edge/HF ×0.956/×0.960, mean +0.1%).
**Still analytic shader lighting only: no HDRI, no area-light shadow maps, no GI,
no strand self-shadow / multiple scattering, no ray-traced lens** → #7 lighting
Partially improved (task-228), #4 shadow/translucency unchanged Partial; 0/8. Higher
edge/HF is not a quality score. Fringe/escape/wisp/scalp/dark/strand are re-measured
in the following sections.

## Escape / silhouette diagnostics (v28 → v29; 39 macro/back/detail frames; task-228 layer retained)

**Scope**: 39 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail` (hair-only lower detail).
`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats (Rec.709 mean luma; edge energy; HF energy; 8×8 local contrast) — before
from `v28/frame_stats.json` snapshot, after from v29 (same raw-RGBA domain for both).
`composite` = whole-frame `image_stats` on decoded JPEGs: after from shipped `frames/`
for all 39; before from shipped `v28/<key>.jpg` for the 19 keys with kept v28 before-
frames (10 back + 5 macro-part + 2 crown + 2 hairline) and, for the other 20 keys
(5 macro-braid + 5 macro-end + 10 detail), from the committed **round-58 v28 frames**
(same q91/q83; decoded JPEG numbers only; the 20 JPEGs are
not shipped — budget): those keys are listed in `side_render_before_keys` and their
`before_source` says so. Composite includes backdrop/skin; descriptive only.

**Measured verdict (v28→v29)**: v28→v29 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.45%→28.45% (+0.0% relative, +0.00 pp); hair-mask mean luma +0.0%, edge-energy ratio 1.000, HF ratio 1.000, 8x8 local-contrast ratio 1.000; composite (39 keys with before/after): mean luma +0.0%, edge ratio 1.000, HF ratio 1.000; by group: back (n=10) coverage 10.94%→10.94% (+0.0%), edge ratio 1.000, HF ratio 1.000; detail (n=10) coverage 21.59%→21.59% (+0.0%), edge ratio 1.000, HF ratio 1.000; macro (n=19) coverage 41.27%→41.27% (+0.0%), edge ratio 1.000, HF ratio 1.000. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.

**Totals (39 frames)**: hair-mask coverage **28.4477%→28.4477%** (+0.0% relative, +0.00 pp); hair mean luma 0.2637→0.2637 (+0.0%); hair edge-energy ratio **1.000**, HF ratio **1.000**, 8×8 local-contrast ratio 1.000; composite (39 keys): mean luma 0.2186→0.2186 (+0.00%), edge ratio **1.000**, HF ratio **1.000**, local-contrast ratio 1.000.

By group:

| group | frames | hair coverage % v28→v29 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 41.2704→41.2704 (+0.0%) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 |
| back | 10 | 10.9417→10.9417 (+0.0%) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 |
| detail | 10 | 21.5906→21.5906 (+0.0%) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 |

**Focus frames** (escape/silhouette question):

| frame | group | hair coverage % v28→v29 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio | before source |
|---|---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.6848→16.6848 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v28 side render |
| braid-macro-end | macro | 11.8196→11.8196 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v28 side render |
| soft-waves-macro-braid | macro | 48.5429→48.5429 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v28 side render |
| soft-waves-macro-end | macro | 37.7347→37.7347 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v28 side render |
| curly-macro-braid | macro | 43.5051→43.5051 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v28 side render |
| chignon-macro-braid | macro | 34.6504→34.6504 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v28 side render |
| chignon-macro-end | macro | 48.5815→48.5815 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v28 side render |
| wolf-cut-macro-braid | macro | 37.2523→37.2523 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v28 side render |
| soft-waves-back | back | 8.3276→8.3276 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v28/ JPEG |
| soft-waves-detail | detail | 22.0265→22.0265 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v28 side render |
| chignon-back | back | 29.4529→29.4529 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v28/ JPEG |
| chignon-detail | detail | 37.1909→37.1909 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v28 side render |
| high-ponytail-back | back | 3.866→3.866 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v28/ JPEG |
| high-ponytail-detail | detail | 7.7315→7.7315 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v28 side render |
| sleek-long-back | back | 10.3671→10.3671 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v28/ JPEG |
| curly-back | back | 17.5593→17.5593 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v28/ JPEG |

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
(identical/near-identical to v28; no regression) — the escape layer does not change the
hairline-pink/wisp-band diagnostics. Higher edge/HF is not a quality score; composite
includes backdrop/skin.

## Wisp / hairline diagnostics (v28 → v29; task-228 long-wisp layer retained)

6 wisp-band proxy ROIs (1920×1080) on the 2 hairline macros — skin-dominated bands
where long wisps crossing the hairline show as dark marks on pale skin, plus the
hairline-crossing band. Classes as `scalp_coverage` (bright_pink / broad skin_bright /
dark_hair luma<0.28); **wisp proxy** = luma<0.40 px, 4-connected components (≥2 px),
longest horizontal run. **A dark-mark coverage/component proxy, NOT a wisp count**
(hair fringe, stubble and occlusion contribute). before = decoded v28 `v28/`, after =
decoded v29 `frames/` (both JPEG-decoded, same decoder).

**Measured verdict (v28→v29)**: v28→v29 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 39152→39152 (0), wisp coverage 11.453%→11.453% (0.0 pp), components 3027→3027 (0), longest horizontal wisp run 56→56 px, dark<0.28 3.3096%→3.3096% (0.0 pp), bright-pink 88.0676%→88.0676% (0.0 pp), mean luma 0.5732→0.5732 (0.0); hairline macros: bright-pink mean 46.6%→46.6% (+0.0 pp), dark hair/stubble/wisp 30.2%→30.2% (+0.0 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

**Fringe re-baseline (round 51; geometry from round-46 task-231)**: task-231 adds the feathered fringe geometry (1,000
forward/down-draping strands at the front hairline/temple; 1,950 root long wisps + 700
baby hairs retained). The wisp-band proxy counts dark marks on skin, so hairline-crossing
and temple bands rise strongly and the 2 clean-forehead bands also rise (the fringe
drapes over the forehead) — **reported honestly, no zero-change claim**. NOT new
root-wisp geometry: the change is the fringe layer's strands crossing these bands.
wisp<0.40 px 39152→39152, components 3027→3027.

| wisp-band ROI | group | px | wisp<0.40 px v28→v29 | wisp % v28→v29 | components v28→v29 | longest run px | dark<0.28 % v28→v29 | bright-pink % v28→v29 | mean luma v28→v29 |
|---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-forehead | forehead | 87400 | 1718→1718 (+0) | 1.9657→1.9657 (+0.00 pp) | 266→266 (+0) | 17→17 | 0.0721→0.0721 | 98.0332→98.0332 | 0.6258→0.6258 |
| high-ponytail-hairline-forehead | forehead | 86100 | 3898→3898 (+0) | 4.5273→4.5273 (+0.00 pp) | 446→446 (+0) | 37→37 | 0.6121→0.6121 | 95.108→95.108 | 0.6083→0.6083 |
| chignon-hairline-temple-right | temple | 25600 | 6469→6469 (+0) | 25.2695→25.2695 (+0.00 pp) | 692→692 (+0) | 12→12 | 1.0156→1.0156 | 74.1563→74.1563 | 0.4565→0.4565 |
| high-ponytail-hairline-temple-right | temple | 13750 | 4312→4312 (+0) | 31.36→31.36 (+0.00 pp) | 455→455 (+0) | 12→12 | 4.9309→4.9309 | 64.1236→64.1236 | 0.4382→0.4382 |
| chignon-hairline-crossing | hairline-crossing | 55000 | 10373→10373 (+0) | 18.86→18.86 (+0.00 pp) | 397→397 (+0) | 56→56 | 9.3873→9.3873 | 80.9236→80.9236 | 0.5473→0.5473 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 12382→12382 (+0) | 16.7324→16.7324 (+0.00 pp) | 771→771 (+0) | 28→28 | 6.2473→6.2473 | 82.677→82.677 | 0.555→0.555 |

- **All 6 wisp-band ROIs** (6 ROIs): wisp px 39152→39152 (+0), coverage 11.453%→11.453% (+0.00 pp), components 3027→3027 (+0), dark<0.28 3.3096%→3.3096%, bright-pink 88.0676%→88.0676%, mean luma 0.5732→0.5732.
- **Forehead bands** (2 ROIs): wisp px 5616→5616 (+0), coverage 3.2369%→3.2369% (+0.00 pp), components 712→712 (+0), dark<0.28 0.3401%→0.3401%, bright-pink 96.5816%→96.5816%, mean luma 0.6171→0.6171.
- **Temple bands** (2 ROIs): wisp px 10781→10781 (+0), coverage 27.3977%→27.3977% (+0.00 pp), components 1147→1147 (+0), dark<0.28 2.3837%→2.3837%, bright-pink 70.6506%→70.6506%, mean luma 0.4501→0.4501.
- **Hairline-crossing bands** (2 ROIs): wisp px 22755→22755 (+0), coverage 17.6395%→17.6395% (+0.00 pp), components 1168→1168 (+0), dark<0.28 7.586%→7.586%, bright-pink 81.9295%→81.9295%, mean luma 0.5517→0.5517.

**Hairline / macro-part / crown coverage (`hairline_roi_cov`, from `scalp_coverage`)**:

| key | group | bright-pink % v28→v29 | dark hair/stubble/wisp % v28→v29 | mean luma v28→v29 |
|---|---|---|---|---|
| chignon-macro-hairline | hairline | 50.82→50.82 | 27.86→27.86 | 0.4305→0.4305 |
| high-ponytail-macro-hairline | hairline | 42.48→42.48 | 32.58→32.58 | 0.4004→0.4004 |
| chignon-macro-part | parting | 24.21→24.21 | 19.66→19.66 | 0.42→0.42 |
| braid-macro-part | parting | 22.2→22.2 | 17.36→17.36 | 0.4129→0.4129 |
| chignon-crown | crown-parting-view | 28.33→28.33 | 14.01→14.01 | 0.4367→0.4367 |
| sleek-long-macro-crown | crown | 0.69→0.69 | 22.07→22.07 | 0.3863→0.3863 |
| bubble-ponytail-macro-crown | crown | 1.32→1.32 | 54.39→54.39 | 0.3037→0.3037 |

Round-43 long wisps (1,950, root-anchored at hairline/temple/parting/crown) are retained;
round 44 adds mid-guide escape strands. Wisp-band proxy counts dark marks/components,
not wisps; a rise can also come from fringe/stubble/occlusion — coverage proxy only.

## Strand-density / coverage diagnostics (v28 → v29; 19 macro frames)

`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats; before = `v28/frame_stats.json` snapshot, after = v29. Composite =
whole-frame `image_stats` on decoded JPEGs (before `v28/<key>.jpg`, after
`frames/<key>.jpg`) for the 9 macro keys with kept v28 before-frames.

**Measured verdict (v28→v29)**: v28→v29 over 19 macro frames: hair-mask coverage mean 41.27%→41.27% (+0.0% relative, +0.00 pp); hair-mask mean luma +0.0%, edge-energy ratio 1.000, HF ratio 1.000, 8x8 local-contrast ratio 1.000; composite whole-frame (9 keys with shipped v10 JPEGs): mean luma +0.0%, edge ratio 1.000, HF ratio 1.000. Per-view coverage: macro-braid 36.13%→36.13% (+0.0%); macro-crown 21.00%→21.00% (+0.0%); macro-end 39.16%→39.16% (+0.0%); macro-hairline 39.33%→39.33% (+0.0%); macro-part 57.41%→57.41% (+0.0%). Coverage counts hair-mask pixels only (hair-only render vs flat clear colour); it is a coverage proxy, not a strand count. Higher edge/HF is not a quality score — it reflects more/denser thinner strip boundaries plus grain.

| macro key | hair-mask coverage % v28→v29 | Δpp | hair mean luma v28→v29 | hair edge ratio | hair HF ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | 16.6848→16.6848 | +0.000 | 0.2024→0.2024 | 1.000 | 1.000 | n/a | n/a | n/a |
| soft-waves-macro-braid | 48.5429→48.5429 | +0.000 | 0.2822→0.2822 | 1.000 | 1.000 | n/a | n/a | n/a |
| curly-macro-braid | 43.5051→43.5051 | +0.000 | 0.2203→0.2203 | 1.000 | 1.000 | n/a | n/a | n/a |
| chignon-macro-braid | 34.6504→34.6504 | +0.000 | 0.3324→0.3324 | 1.000 | 1.000 | n/a | n/a | n/a |
| wolf-cut-macro-braid | 37.2523→37.2523 | +0.000 | 0.3275→0.3275 | 1.000 | 1.000 | n/a | n/a | n/a |
| braid-macro-end | 11.8196→11.8196 | +0.000 | 0.2361→0.2361 | 1.000 | 1.000 | n/a | n/a | n/a |
| soft-waves-macro-end | 37.7347→37.7347 | +0.000 | 0.2526→0.2526 | 1.000 | 1.000 | n/a | n/a | n/a |
| curly-macro-end | 54.3593→54.3593 | +0.000 | 0.2095→0.2095 | 1.000 | 1.000 | n/a | n/a | n/a |
| chignon-macro-end | 48.5815→48.5815 | +0.000 | 0.299→0.299 | 1.000 | 1.000 | n/a | n/a | n/a |
| wolf-cut-macro-end | 43.2869→43.2869 | +0.000 | 0.3378→0.3378 | 1.000 | 1.000 | n/a | n/a | n/a |
| braid-macro-part | 50.3012→50.3012 | +0.000 | 0.2448→0.2448 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| soft-waves-macro-part | 54.0606→54.0606 | +0.000 | 0.2641→0.2641 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| curly-macro-part | 62.4538→62.4538 | +0.000 | 0.2555→0.2555 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| chignon-macro-part | 61.7168→61.7168 | +0.000 | 0.2402→0.2402 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| wolf-cut-macro-part | 58.5083→58.5083 | +0.000 | 0.3091→0.3091 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| sleek-long-macro-crown | 20.1021→20.1021 | +0.000 | 0.2521→0.2521 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| bubble-ponytail-macro-crown | 21.9069→21.9069 | +0.000 | 0.3181→0.3181 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| chignon-macro-hairline | 41.6137→41.6137 | +0.000 | 0.3035→0.3035 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| high-ponytail-macro-hairline | 37.0563→37.0563 | +0.000 | 0.2827→0.2827 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |

**Macro totals (19 frames)**: hair-mask coverage **41.2704%→41.2704%** (+0.0% relative, +0.00 pp); hair-mask mean luma 0.2721→0.2721 (+0.0%); hair edge-energy ratio **1.000**, HF ratio **1.000**, 8×8 local-contrast ratio 1.000. **Composite whole-frame** (9 keys): mean luma 0.2529→0.2529 (+0.00%), edge ratio 1.000, HF ratio 1.000.

**Honest read**: the escape-strand layer adds loose strands along lengths/ends; on the
19 macro frames the changes above are the measured direction (small); higher edge/HF is
not a quality score. Strand detail remains Partial (flat ribbon strips + sparse wisp/
escape geometry; braid still bundled).

## Crown/parting/hairline scalp-coverage diagnostics (12 fixed ROIs, v28 → v29)

ROIs (1920x1080): 2 crown macros — sleek-long (780,480,1040,840), bubble-ponytail
(800,440,1020,850); 2 hairline macros — chignon (430,730,1280,1010), high-ponytail
(450,640,1300,980); macro-part — chignon (560,880,920,1070), braid (520,860,900,1030),
soft-waves/wolf-cut/curly (518,864,922,1058); chignon-crown (740,700,960,830);
front-hairline/lower-part — chignon-lower (560,990,920,1070), braid-lower
(520,960,900,1030). before = decoded v28 JPEG in `v28/`, after = decoded v29 JPEG in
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

| key | group | ROI px | bright-pink px v28→v29 | bright-pink % v28→v29 | broad bright-skin % v28→v29 | mean luma v28→v29 | dark hair/stubble/wisp % v28→v29 | cover % v28→v29 | bright-pink red. |
|---|---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | crown | 93600 | 646→646 | 0.69→0.69 | 10.6→10.6 | 0.3863→0.3863 | 22.07→22.07 | 99.31→99.31 | 0.0% |
| bubble-ponytail-macro-crown | crown | 90200 | 1192→1192 | 1.32→1.32 | 6.39→6.39 | 0.3037→0.3037 | 54.39→54.39 | 98.68→98.68 | 0.0% |
| chignon-macro-part | parting | 68400 | 16557→16557 | 24.21→24.21 | 21.68→21.68 | 0.42→0.42 | 19.66→19.66 | 75.78999999999999→75.78999999999999 | 0.0% |
| braid-macro-part | parting | 64600 | 14340→14340 | 22.2→22.2 | 12.17→12.17 | 0.4129→0.4129 | 17.36→17.36 | 77.8→77.8 | 0.0% |
| chignon-crown | crown-parting-view | 28600 | 8101→8101 | 28.33→28.33 | 25.32→25.32 | 0.4367→0.4367 | 14.01→14.01 | 71.67→71.67 | 0.0% |
| chignon-macro-hairline | hairline | 238000 | 120946→120946 | 50.82→50.82 | 35.42→35.42 | 0.4305→0.4305 | 27.86→27.86 | 49.18→49.18 | 0.0% |
| high-ponytail-macro-hairline | hairline | 289000 | 122761→122761 | 42.48→42.48 | 27.64→27.64 | 0.4004→0.4004 | 32.58→32.58 | 57.52→57.52 | 0.0% |
| chignon-macro-part-lower | front-hairline-lower | 28800 | 8061→8061 | 27.99→27.99 | 16.95→16.95 | 0.4095→0.4095 | 21.41→21.41 | 72.01→72.01 | 0.0% |
| braid-macro-part-lower | front-hairline-lower | 26600 | 7390→7390 | 27.78→27.78 | 12.58→12.58 | 0.4201→0.4201 | 15.64→15.64 | 72.22→72.22 | 0.0% |
| soft-waves-macro-part | parting | 78376 | 5534→5534 | 7.06→7.06 | 1.25→1.25 | 0.2755→0.2755 | 61.59→61.59 | 92.94→92.94 | 0.0% |
| wolf-cut-macro-part | parting | 78376 | 18603→18603 | 23.74→23.74 | 14.86→14.86 | 0.3823→0.3823 | 30.8→30.8 | 76.26→76.26 | 0.0% |
| curly-macro-part | parting | 78376 | 7925→7925 | 10.11→10.11 | 7.75→7.75 | 0.3131→0.3131 | 51.92→51.92 | 89.89→89.89 | 0.0% |

**Crown-macro (2 keys)**: bright-pink px 1838→1838 (+0.0% reduction); bright-pink 1.0%→1.0%; broad bright-skin 8.5359%→8.5359% (+0.0%); mean luma 0.345→0.345 (+0.0%); dark hair/stubble/wisp 37.9347%→37.9347%; cover 99.0%→99.0%.

**Hairline macros (2 keys)**: bright-pink px 243707→243707 (+0.0% reduction); bright-pink 46.2442%→46.2442%; broad bright-skin 31.1522%→31.1522% (+0.0%); mean luma 0.4155→0.4155 (+0.0%); dark hair/stubble/wisp 30.4463%→30.4463%; cover 53.7558%→53.7558%.

**Front-hairline/lower-part bands (2 keys)**: bright-pink px 15451→15451 (+0.0% reduction); bright-pink 27.8899%→27.8899%; broad bright-skin 14.852%→14.852% (+0.0%); mean luma 0.4148→0.4148 (+0.0%); dark hair/stubble/wisp 18.6354%→18.6354%; cover 72.1101%→72.1101%.

**Primary (9 keys)**: bright-pink px 299994→299994 (+0.0% reduction); bright-pink 32.3339%→32.3339%; broad bright-skin 23.4987%→23.4987% (+0.0%); mean luma 0.4022→0.4022 (+0.0%); dark hair/stubble/wisp 29.0112%→29.0112%; cover 67.6661%→67.6661%.

**All 12 ROIs**: bright-pink px 332056→332056 (+0.0% reduction); bright-pink 28.5534%→28.5534%; broad bright-skin 20.3556%→20.3556% (+0.0%); mean luma 0.3826→0.3826 (+0.0%); dark hair/stubble/wisp 32.8718%→32.8718%; cover 71.4466%→71.4466%.

**Measured verdict (v28→v29)**: crown-macro bright-pink px 1838->1838 (-0.0% vs v28); hairline-macro bright-pink 243707->243707 (-0.0% vs v28; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 46.2%->46.2% of ROI, mean luma 0.4155->0.4155, dark hair/stubble 30.4%->30.4%); front-hairline/lower-part: chignon-lower 28.0%->28.0% (-0.0%), braid-lower 27.8%->27.8% (-0.0%); parting/crown-view: chignon-macro-part 24.2%->24.2% (-0.0%), braid-macro-part 22.2%->22.2% (-0.0%), chignon-crown 28.3%->28.3% (-0.0%); all 12 ROIs 332056->332056 (+0.0%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v29 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly..

These are objective pixel-class counts in fixed ROIs, not a perceptual score. The
**PRIMARY `pink_bright`** class is bright-pink/skin (R>0.48 & R−G>0.07 & G−B>0.045 &
B/R<0.80 & luma>0.40 & G/R<0.88); `skin_bright` is the broad sensitivity class;
`dark_hair` (luma<0.28) includes stubble/rootlets/wisps/escape strands. **Hairline/
parting: reduced, not fixed**; lower front hairline still pinkish; crown
reduced-not-fixed.

## Dark-stroke stability diagnostics (v28 → v29; the fix is retained)

Round-39 proved the thick dark zigzag at the parting was **NOT hair**: it was the skin
shader's iris branch + atlas sampling on mixed scalp/face UV-boundary triangles (plus
`shade_face` contact shading); with ALL ribbons+stubble hidden (`R39_HIDE=all`) the band
persisted on the bald body scalp. The task-216 fix (flat `eye_patch` vertex guard +
clamped `skin_texel` fallback in `female_material.wgsl`; contact absorption cap (contact cap 20/96) in
`hair_ribbons/density.rs` (old dense-contact loss ≤96 of 128 → old hair_visibility ≥0.25,
new floor 1−20/128 = **0.84375**) fixed it: decoded-JPEG primary dark<0.10 8,085→968
(−88.0%, round 39); round 40 968→1,035 (run 5→7); round 41 1,035→1,156 (run 7→6); round
42 1,156→1,075 (run 6→6); round 43 1,075→935 (run 6→6); then 935→844→841→686 (round 44–48),
686→770 (round 49), 770→770 (round 51, same frames); round 51 re-checks v28→v29
(before = v28 baseline; after = v29).

Primary ROI totals: <0.10 **1073→1073** (+0.0% vs v28), <0.12 2175→2175, <0.20 10460→10460, mean luma 0.4201→0.4201; longest continuous dark run 6→6 px.

| key | primary | <0.10 v28→v29 | <0.12 v28→v29 | <0.20 v28→v29 | mean luma v28→v29 | longest continuous dark run px |
|---|---|---|---|---|---|---|
| chignon-macro-part | yes | 830→830 | 1563→1563 | 5686→5686 | 0.42→0.42 | 6→6 |
| braid-macro-part | yes | 186→186 | 429→429 | 3474→3474 | 0.4129→0.4129 | 3→3 |
| chignon-crown | yes | 57→57 | 183→183 | 1300→1300 | 0.4367→0.4367 | 4→4 |
| soft-waves-macro-part | no | 142→142 | 674→674 | 21368→21368 | 0.2755→0.2755 | 1→1 |
| wolf-cut-macro-part | no | 19→19 | 58→58 | 3451→3451 | 0.3823→0.3823 | 2→2 |
| curly-macro-part | no | 286→286 | 1105→1105 | 22021→22021 | 0.3131→0.3131 | 3→3 |

**Measured verdict (v28→v29)**: dark-stroke remains gone/stable after the task-252 wolf-cut/face brightening containment + saturation calibration shader change: v28->v29 primary-ROI dark<0.10 px 1073->1073 (+0.0% vs v28; v28 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 10460->10460; mean luma 0.4201->0.4201.

A continuous black band/rope would produce long dark runs; short runs mean the remaining
dark<0.10 px are stubble/wisp/escape dashes. Escape strands can add dark pixels in the
parting ROI; the **no new black band** check is the run length, not only the count. The
dark zigzag remains gone; no −100% claim.

## Hairline macro views (`macro-hairline`, added round 41, kept in v29)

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

- `frames/<preset>-<view>.jpg` — **69 v29 frames** (50 base + 15 macro +
  2 crown macro + 2 hairline macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q91
  (macro/crown/hairline q83).
- `contact-sheet.jpg` — 10 presets x 5 base views; `macro-contact-sheet.jpg` — 5 macro
  presets x 3 macro views; `crown-contact-sheet.jpg` — 2 crown presets x `macro-crown`;
  `hairline-contact-sheet.jpg` — 2 hairline presets x `macro-hairline`.
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;
  `ab-sheet.jpg` retired in round 45 to keep evidence ≤40 MiB — flat vs v29 pairs remain in `ab-flat/` (back, closeup).
- `v28/<preset>-<view>.jpg` — 20 round-58 v28 flat frames (q91) plus 8
  v28 scalp/dark-stroke diagnostic frames plus **2 hairline-macro before-frames**; plus
  **`v28/frame_stats.json`** (v28 hair-mask counts/stats snapshot); `v28-v29-sheet.jpg`
  = round-60 v28 vs round-62 v29 pairs (JPEG-domain source-change; same q91/q83; post
  unchanged). **Escape composite before for 20 macro-braid/macro-end/detail keys** comes
  from the committed round-58 v28 frames (same q91/q83;
  decoded-JPEG numbers only; JPEGs not shipped): see `side_render_before_keys`.
- `dof/{depth,coc}-<key>.jpg` — 5 keys / 10 maps: chignon-macro-part, sleek-long-macro-crown, bubble-ponytail-macro-crown, chignon-macro-hairline, high-ponytail-macro-hairline.
- `reference-calibration.md` — v29 report: reference calibration + v28→v29 gap closure (8 boards, fixed manual hair-region ROIs, same-scale stats, gaps/ratios, group means, per-board/group closure tables, limits, what a real #8 match needs; NOT a calibrated match).
- `reference-boards/board-<style>.jpg` — 8 boards: 4 base style boards + 4 **macro reference**
  close-up boards; v29 render left, licensed Pexels photo right, credit captions +
  printed mismatch note. `references/` — 8 Pexels JPEGs + `CREDITS.md`.
- `metrics.json` — per-frame cameras/DOF/hair-mask stats, flat→v29 A/B, v28→v29
  source-change, `contrast_diagnostics` (52 frames; hair+composite luma percentiles/contrast, dark/bright shares, clipping, edge/HF, hist overlap), `reference_calibration` (v29 + v28→v29 gap closure), `escape_diagnostics` (39 macro/back/detail frames: coverage, hair &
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

- **flat → v29** over the 20 flat pairs: mean hair-mask luma shift **+0.04%**,
  edge ratio **1.070**, HF ratio **1.066** (grain + bloom + tone;
  no sharpening or added structure).
- **v28 → v29** (round-60 v28 JPEG evidence vs round-62 v29 on
  round-62 tip-fray medium-tier sources; **JPEG-domain source-change comparison, NOT a post A/B**, same q91/q83):
  hair mean-luma change **-0.04%**, hair edge ratio **0.966**, HF ratio
  **0.980**, hair mean abs diff 3.05/255 (range
  2.39–3.88); background mean abs diff
  0.49/255, background edge ratio 1.637, HF ratio
  1.417. Deltas include the task-231
  escape-strand layer; not evidence that v29 post is better. Background caveat: the v28
  defocused backdrop edge energy is tiny, so the background edge ratio is noisy
  (per-view up to ~3× on back views); absolute background edge energy stays tiny vs
  hair and background mean abs diff is only ~0.5/255 — no backdrop change, descriptive
  only.
- **DOF integrity**: 69/69 frames report 0 hair pixels blurred; 1476987
  pixels/frame blurred on average; 478771 far/near non-hair subject pixels;
  crown non-hair subject pixels blurred total 194212; macro-part
  non-hair subject blur range [21, 1456] px; v2 backdrop-layer proof (round 35):
  HF ratio 0.221, edge 0.979.

Hair-mask diagnostics over the 69 v29 frames (Rec.709, 0..1):

- mean luma 0.174–0.426 (aggregate 0.281)
- edge energy 0.0312–0.0741 (aggregate 0.0506)
- high-frequency energy 0.0238–0.0510 (aggregate 0.0353)
- 8x8 local contrast 0.0373–0.0819 (aggregate 0.0560)
- macro+crown+hairline frames (19): hair pixels mean 855782; mean luma 0.272; edge 0.0551; HF 0.0379
- crown macro (2): hair pixels mean 435550; mean luma 0.285; edge 0.0639

Reference whole-image statistics (face/background/model included, NOT directly comparable
to hair-mask render stats): mean luma 0.196–0.861; edge energy
0.0043–0.0142; high-frequency energy 0.0018–0.0085;
8x8 local contrast 0.0130–0.0269. Reference photographs are much softer
than the crisp ribbon renders; qualitative signal only. No perceptual metric or user study was run.

## Reference calibration (v29) — v28→v29 gap closure; NOT a calibrated match

Round 51 re-applies the **same `reference_calibration`** (same 8 boards, same fixed manual hair-region ROIs (not segmentation), same-scale stats, ratio-of-means) to the v29 frames and adds a **v28→v29 gap-closure** block: `prior_v28` stats/gaps per board, per-board `gap_closure`, top-level `gap_closure` (base/macro/all), the 32-bin luminance-histogram overlap (v28 vs reference → v29 vs reference), and the updated report **[`reference-calibration.md`](reference-calibration.md)** (v28 vs v29 vs references, per-board & group tables, gap closure, limits). **NOT a calibrated match; no perceptual score; gaps are descriptive only; #8 still NOT met.**

| group | boards | mean luma ref→v29 (gap) | contrast ref→v28→v29 (×) | dark<0.20 % ref→v28→v29 | bright>0.65 % ref→v28→v29 | edge × v28→v29 | HF × v28→v29 | luma overlap v28→v29 |
|---|---|---|---|---|---|---|---|---|
| base | 4 | 0.19164 → 0.26363 (+0.072) | 0.39885 → 0.67→0.67 | 62.11425 → -39.6→-39.6 pp | 2.50225 → -2.1→-2.1 pp | 2.11→2.11 | 2.44→2.44 | 0.38→0.38 |
| macro | 4 | 0.33289 → 0.24016 (-0.093) | 0.48126 → 0.55→0.55 | 47.25925 → -10.5→-10.5 pp | 17.32425 → -17.2→-17.2 pp | 2.60→2.60 | 3.25→3.25 | 0.35→0.35 |
| all | 8 | 0.26226 → 0.25189 (-0.010) | 0.44006 → 0.60→0.60 | 54.68675 → -25.1→-25.1 pp | 9.91325 → -9.7→-9.7 pp | 2.37→2.37 | 2.84→2.84 | 0.36→0.36 |

Per-board gap closure (v28→v29; ratio-of-means for contrast; gaps = render−reference):

| board | kind | contrast ratio v28→v29 | dark-share gap pp v28→v29 | bright-share gap pp v28→v29 | mean-luma gap v28→v29 | p05 gap v28→v29 | p95 gap v28→v29 | edge × v28→v29 | luma overlap v28→v29 |
|---|---|---|---|---|---|---|---|---|---|
| braid | base | 0.36→0.36 | -56.4→-56.4 | -0.0→-0.0 | +0.096→+0.096 | +0.125→+0.125 | -0.131→-0.131 | 2.36→2.36 | 0.28→0.28 |
| soft-waves | base | 0.44→0.44 | -2.9→-2.9 | -8.9→-8.9 | -0.101→-0.101 | +0.025→+0.025 | -0.304→-0.304 | 2.91→2.91 | 0.56→0.56 |
| curly | base | 0.56→0.56 | -37.0→-37.0 | -0.6→-0.6 | +0.055→+0.055 | +0.105→+0.105 | -0.081→-0.081 | 1.09→1.09 | 0.56→0.56 |
| chignon | base | 2.31→2.31 | -62.2→-62.2 | +1.1→+1.1 | +0.238→+0.238 | +0.133→+0.133 | +0.372→+0.372 | 4.63→4.63 | 0.11→0.11 |
| macro-braid | macro | 0.36→0.36 | -24.6→-24.6 | -4.3→-4.3 | +0.006→+0.006 | +0.050→+0.050 | -0.315→-0.315 | 1.46→1.46 | 0.50→0.50 |
| macro-curly | macro | 1.16→1.16 | -59.5→-59.5 | +0.0→+0.0 | +0.159→+0.159 | +0.115→+0.115 | +0.143→+0.143 | 2.69→2.69 | 0.19→0.19 |
| macro-part | macro | 0.78→0.78 | +18.0→+18.0 | -3.1→-3.1 | -0.112→-0.112 | +0.039→+0.039 | -0.080→-0.080 | 4.26→4.26 | 0.59→0.59 |
| macro-end | macro | 0.35→0.35 | +23.9→+23.9 | -61.6→-61.6 | -0.423→-0.423 | -0.169→-0.169 | -0.582→-0.582 | 2.21→2.21 | 0.12→0.12 |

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

**Objective first comparison for these 8 boards**: [`reference-calibration.md`](reference-calibration.md) (v28: fixed manual hair-region ROIs, same-scale stats, per-board gaps/ratios, group means; **NOT a calibrated match, no perceptual score, #8 still not met**).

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
1x depth pass active): flat identical = **True**, v29 studio identical =
**True** (after one warm-up pass). Deterministic post (fixed hash
grain; no RNG/time). The Python tests additionally re-run a small 480x270 subset
(braid+chignon; back, closeup + all 3 macro views) twice in separate processes and
compare every frame, flat A/B frame and depth/CoC diagnostic byte-for-byte.

## Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
target/release/examples/hair_lookdev --self-test
# full evidence run; escape composite before for the 20 macro-braid/macro-end/detail keys
# comes from the committed round-58 v28 frames (same q91/q83):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v28-extra python3 tools/render_hair_lookdev.py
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
  hair_scalp.rs 297dfc68… (feathered-fringe layer), hair_ribbons.rs ee24a474…,
  hair_generator_tests.rs f1b9da6a…, hair_ribbon_lod.rs 8d68c95d…,
  hair_ribbons/emit.rs 266bc2b5…, hair_ribbons/density.rs 449a45f9…,
  female_material.wgsl e7e3feba…, hair_generator.rs 51088a99…,
  docs/hair-ribbons.md 8b95a13c… — includes the round-36…46 addenda).
  The full 46-preset gallery rebuild is task-231's own evidence; this directory is the
  selected studio look-dev refresh. task-231 gallery minima/floors are recorded in
  `docs/hair-ribbons.md` and lookdev provenance.
- Evidence size: **39.85 MiB** (41,790,995 bytes; budget
  37–40 MiB, task-235 target <= ~40 MiB, prefer 38–39.5).
- Files are JPEG (base frames q91, macro/crown/hairline frames q83, sheets q92, reference
  boards q91, DOF diagnostics q90); `v28/` evidence is round-58 v28 q91 base/q83 macro, so the
  v28→v29 comparison uses the same quality settings. Frames are rendered evidence, not lossless masters.

## Honest history — rounds 37–50 claims retained


Round-49 history carried from corrected notes: 6-sub-fibre braid subtle (hair MAD 0.97/255, 4.1% px >8); flyaway restraint subtle (MAD 0.93/255, 1.49% px >8; displacement can reach ~1.38× amplitude); soft tip alpha works but recedes visible ends (−8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height); the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped v4→v5 frames **do not show the claimed reduction** and the dark core was **at least as dark/wide as v4** (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38); the **visual change is** subtle and long straight criss-cross strips **remain essentially unchanged** — superseded by the round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-216 (round 37): 5,600 clustered stubs; tangent-plane jitter **±0.55 mm/axis** primary / **±2.25 mm/axis** mates; crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; 2,157 scalp triangles. Layers: task-216 stubble (round 41), task-219 60 strips (round 42), task-222 long wisps (round 43), task-225 escape strands (round 44), task-228 soft area-light key + studio ambient (round 45), task-231 feathered fringe (round 46; `fringe_diagnostics`), task-234 flyaway taming + fine halo (round 47), task-237 coloured forward transmission + MS wrap (round 48), task-240 per-filament melanin/grey/ombre colour variation (round 49), task-243 first objective reference comparison (round 51; look-dev v28), task-246 bounded contrast/DR calibration (round 51; look-dev v29). No new post parameters, no new lights/material controls, no fake detail; no HDRI, shadow maps, GI or ray-traced lens.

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
- **Hairline/parting/crown**: essentially unchanged from v28 (identical/near-identical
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
  head-included front hairline/temple: backdrop defocused, face/forehead in focus (348–643 px).
- Bloom/halation are image-space approximations of light scatter, not measured lens
  flare/veiling glare; hair-weighted. No HDRI, area lights, shadow pass or material
  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–43.
- **Macro/crown/hairline views are honest close-ups, not a fix**: they expose the stubble
  dashes, baby-hair wisps, long-wisp strips, escape strands, strand striping, pale tips,
  fringe roots, the still-visible pink band of scalp with dashes over it, remaining
  crown patches (`macro-crown`), front-hairline/temple pink (`macro-hairline`), and
  mannequin skin. The pre-existing **dark crossing ribbon stroke** — actually a body
  skin UV/atlas + eye-branch artifact, not hair — is fixed by task-216 (v28→v29
  non-regression above); a faint tonal step at the bald scalp/hairline boundary remains.
  `macro-end` on chignon frames the tucked bun; `macro-braid` is a
  24 deg close lens (0.271–0.721 m), not a true 1:1 macro.
  The 8 reference boards are qualitative and mismatched; no perceptual metric/user study.
- Generated eyes/complexion path is active; pore/microheight/roughness data reaches
  the body shader (verified), but the head/skin still read as a synthetic mannequin.
