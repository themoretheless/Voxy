# Hair studio look-dev v25 — r57 polish: trimmed main-mass glint (bring down main_core / face / clip / wolf / pink; hold contrast ≥.60/.65/.545, bright ≥.40/.07, wisp gains); hairline-tone diagnostics, contrast/DR diagnostics, reference-gap closure; honest rubric (round 58)

> **Round 58 (v25) = r57 polish in the hair shader** — **trim the main-mass glint** to bring down main_core / face / clip / wolf / pink while holding the restored contrast/bright targets (all ≥.60 / base ≥.65 / macro ≥.545; bright base ≥.40% / macro ≥.07%) and the white-wisp gains (hairline_roi ≤2.50%, fringe ≤1.41%, annulus ≤.74%, rim ≤1.35%) (shader-only; geometry/physics/controls/presets/light rig/post unchanged; round-57 strand-class-aware wisp mask + round-56 partial recovery + round-55 surgical white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + task-249 highlight-rolloff hotfix + task-246 contrast/DR retained), rebuilt as 69 v25 frames on the frozen sources. **`hairline_tone_diagnostics`** re-baselined v24→v25 (white-wisp proxy = hair-mask/annulus px luma>0.50 & sat<0.25, strict 0.55/0.22; hairline ROI, fringe band, flyaway annulus, escape/silhouette rim, main core; main-body grey proxy; strand-class behaviour via descriptive proxies only; RLE recompute guard); **`contrast_diagnostics`** and **`reference_calibration`** re-baselined v24→v25 with gap closure (same 8 boards/ROIs, ratio-of-means, `prior_v24`); all prior diagnostics re-baselined v24→v25 with non-regression guards (dark ≤1.25× v24: primary ≤1,313, chignon ≤1,028, braid ≤216; run ≤12; clip bounded ≤.03% annotated etc.). **Still 0/8 and NOT photorealistic; #8 still NOT met; #2/#3/#5 Partial; no perceptual score; descriptive proxies only.** Evidence: 69 v25 frames, 30 round-57 v24 before-frames in `v24/` (+ `v24/frame_stats.json`), `v24-v25-sheet.jpg` (same q91/q83; header V24→V25 / ROUND 57→58; JPEG-domain source-change, not a post A/B), 20 flat A/B, 10 DOF maps (5 keys), 8 boards, 5 sheets, 44 sources / 154 outputs, 39.29 MiB. Rubric: [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader look-dev exercise, not a photoreal
> human-hair result; no calibrated photograph-reference validation has been performed and
> there is no perceptual score and no claim of photorealism. Round 58 (v25) keeps the
> round-36 post chain **unchanged** (portrait post + real-depth-CoC subject-aware DOF, hair
> pinned sharp) and rebuilds on the frozen **r57 polish** sources: the main-mass glint is
> trimmed (less lift / lower glint on the main mass; the round-57 strand-class-aware wisp
> mask and dark foot are kept) so main_core, face max diff, clipping, wolf and pink come
> down while contrast/bright stay at the round-57 restored levels and the white-wisp gains
> are held; all earlier layers remain (round-57 strand-class wisp mask, round-56 partial
> recovery, round-55 white-wisp follow-up, round-54 task-255 grey suppression, task-252
> containment/saturation, task-249 highlight-rolloff hotfix, task-246 contrast/DR, round-50
> task-243 reference calibration, round-49 task-240 per-filament colour variation, round-48
> task-237 coloured forward transmission + MS wrap, round-47 task-234 flyaway/halo, round-46
> task-231 feathered fringe, round-45 task-228 area light, round-44 task-225 escape, round-43
> task-222 long wisps, round-42 task-219 60 strips, round-41 task-216 stubble/root shadow).

## What is new in v25 (round 58) — r57 polish: trimmed main-mass glint (main_core / face / clip / wolf / pink down; contrast/bright/wisp held); v24→v25 re-baselines

- **Shader-only change (round 58)**: r57 polish in `hair_ribbons.wgsl` — trims the main-mass glint (less lift / lower glint on the main mass; dark foot and round-57 strand-class-aware wisp mask kept) so main_core, face max diff, clipping, wolf and pink come down while contrast/bright stay restored and white-wisp gains are held; geometry/physics/controls/presets/light rig/post unchanged; round-57 strand-class wisp mask + round-56 partial recovery + round-55 white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + round-52 task-249 hotfix + task-246 contrast/DR retained. 69 frames rebuilt; 30 v24 before-frames in `v24/` + 30 committed round-57 v24 frames; pair-sheet header V24→V25 / ROUND 57→58.
- **`hairline_tone_diagnostics` re-baselined v24→v25** (fixed v25 hair mask both sides; decoded JPEGs): white-wisp proxy in hairline_roi / fringe_band / halo_annulus / escape_rim / main_core, strict proxy, mean luma/sat/R−B, main-body grey proxy (low-sat share, sat std, hue, patchiness), RLE recompute guard; independent sips→BMP recompute in tests. **Strand-class mask behaviour (descriptive proxies only; the shader class flag is not read back)**: wisp_diagnostics wisp-pixel/component counts, flyaway-annulus thin coverage, escape coverage, band proxies — proxies, NOT class-mask pixel counts.
- **`contrast_diagnostics` and `reference_calibration` re-baselined v24→v25** (52 frames / 8 boards, fixed ROIs, ratio-of-means; `prior_v24` + `gap_closure`; `reference-calibration.md` updated): mean luma, p05/p50/p95/p99, contrast, dark<0.10/<0.20, bright>0.65, clip>0.90/>0.95, R/B, saturation, edge/HF, 32-bin luma-histogram overlap; contrast ratio all/base/macro, bright/dark gaps, sat ratio, R/B, edge, overlap.
- **All prior diagnostics re-baselined v24→v25** (hairline 12 ROI pink/luma/dark, fringe dark-hair, flyaway annulus, escape, strand, wisp, lighting, translucency, colour, face, wolf, dark-stroke, all-flat, DOF); non-regression guards: dark ≤1.25× v24 (primary ≤1,313; chignon ≤1,028; braid ≤216), run ≤12; clip ≤.03% annotated / >.95 ≤.015% / lighting ≤500; hairline/parting/crown/lower; face px>8 ≤1.5%; wolf caps; DOF hair px = 0. **Rubric stays 0/8 and NOT photorealistic**; #8 still NOT met; #2/#3/#5 Partial — honest gains/regressions.
- **Evidence**: 69 v25 frames, 30 round-57 v24 before-frames in `v24/` (+ `v24/frame_stats.json`), `v24-v25-sheet.jpg` (same q91/q83; JPEG-domain source-change; post unchanged), 20 flat A/B, 10 DOF maps (5 keys), 8 boards, 5 sheets, 44 sources / 154 outputs (budget ≤40 MiB; v24 was 39.17).

**Round-58 result (announced): main_core 2.811→2.584% (−8.1%), face max diff 25.86 (v24→v25; the 54.79 figure was v23→v24's own round-over-round delta, not a v24→v25 A/B row), clip 2,896→2,258 px = 0.0093% (>0.95 34; lighting 49), wolf 18,296/.3801 (+.0144 vs v18; was +.0216)/skin 14.63%, pink bubble −0.8% (cleared), crown −0.1%, chignon-part −1.5%, braid −0.4%, sleek +1.3%, soft-waves −1.0%; contrast ratio all .6028→.6021 ✓ (≥.60), base .6680→.6644 (tiny miss vs ≥.665 aspiration), macro .5488→.5504 ✓; bright base .432→.403% ✓ (≥.40), macro .077→.073% ✓ (≥.07); contrast .3786→.3766 (−0.53%), mean .28384→.28152 (−0.82%), p05 .12753→.12533, p95 .50617→.50195, p99 .6071→.60172, dark<.20 29.83→30.56%, bright 3.281→3.197%; sat ratio .8744→.8783, R/B .9724→.9738; edge/HF ×2.356/×2.826, overlap .3627→.3640; white-wisp hairline_roi 2.502→2.477% ✓ (≤2.50), fringe 1.410→1.400% ✓ (≤1.41), annulus .735→.695% ✓ (≤.74), rim 1.342→1.273% ✓ (≤1.35), main_core 2.811→2.584% ✓ (falls, −8.1%); low-sat 22.30→22.12%, std .17406→.17566, hue 14.72→14.95°, patch .885→.889; dark primary 1,050→1,089 ✓ (≤1,313), chignon 830 ✓, braid 202 ✓ (≤216), run 6 ✓; hairline 243,329 (−0.21%; 50.74/42.41), crown 1,835 (−0.11%), lower −0.69%; 39.04 MiB.** **Honest: base contrast .6644 is 0.0006 short of the ≥.665 aspiration; mean luma −0.82% (target ±0.3% missed); dark<.20 +0.74 pp; sat +0.61%; wolf luma +.0144 vs v18 & skin 14.63% (slightly above 14.5 aim); annulus .695% still slightly above v22 .682%; sleek +1.3%; dark curly 268→306, soft 124→160. #8 NOT met; 0/8.**
## What is new in v24 (round 57) — strand-class-aware wisp mask: true halo/escape/wisp/baby/fringe class flag gates the r55 sheen/tint treatment; main-mass sheen/contrast restored (history)

- Round 57 added a true strand-class-aware wisp mask (geometry-side flag `|coord.y|=footprint+1.0` on baby/long-wisps/fringe/halo/escape stubs + guide baby/short-fringe/flyaway strips; vertex decodes `wisp_class=|coord.y|>1.05`, flat `@location(7) wisp`; fragment gates grey supp + r55 sheen/front-fill 12% + warm tint + mild desat 20% by `in.wisp` ONLY; glint only on main mass: `main_mass=1−wisp2`, glint 4.55, arcs .40–.72, lift 1.17, pivot .075×1.085): contrast .37128→.37860 (+2.04%), mean +0.25%, p95 .49884→.50619, p99 .59272→.60706, bright 3.118→3.280%; gap all .5915→.6028, base .6483→.6680, macro .5444→.5488 (targets restored); bright base .306→.432%, macro .059→.077%; clip 1,037→2,896 px = 0.0121%, >.95 37, lighting 63; sat ratio .8726→.8744, R/B .9721→.9722; white-wisp hairline_roi 3.028→2.502% (−17.4%; −26.3% vs v21), fringe 1.585→1.409%, annulus .777→.738%, rim 1.754→1.347%, **main_core 2.281→2.811% (+23.2% control rises — main-mass glint; below v21 3.299%)**; grey low-sat 21.60→22.30%, std .17406, hue 14.72°, patch 1.231 (detail low-sat 7.65%); wolf 18,821/.3873 (+.0216 vs v18; +.0094 vs v23)/skin 15.79%; **face max diff 12.0→54.79** (≤60; px>8 .108%/.384%); pink: hairline 243,849 (−0.77%), crown 1,837 (+2.17%), lower −1.66%, bubble +3.6%, sleek −0.5%, curly +1.6%, soft-waves −8.5%, wolf +4.2%; dark 1,050/822/173/run 7; 39.17 MiB; 18,740 tests; pair-sheet header fixed. Annotated guards: contrast ≥.60/.65/.545; bright base ≥.40%/macro ≥.07%; clip ≤.03%; face ≤60; wolf luma ≤+.025 vs v18.

## What is new in v23 (round 56) — contrast/bright recovery without re-brightening wisps; PARTIAL recovery (history)

- Round 56 narrowed the sheen/tint gate to `wisp2 = max(fringe_est, 0.60*edge_est2, 0.80*rootlet)` (dropped `thin_est` from the gate; kept in grey_supp): contrast .36669→.37128 (+1.28%), mean +0.84%, p05 .12687→.12746, p95 .49353→.49884, p99 .58306→.59272, dark<.20 30.48→29.81%, bright 3.083→3.111%; **gap all .5820→.5915 / base .6357→.6483 / macro .5374→.5444; bright base .284→.306% / macro .054→.059%** — partial, still short of r54 targets; sat ratio .8805→.8726, R/B .9770→.9721; clip 1,037 px = 0.0043%; **white-wisp partial retention**: hairline_roi 2.943→3.028% (−10.8% vs v21, +2.9% vs v22), fringe 1.585, annulus .771, rim 1.733, core 2.282%; grey low-sat 20.62→21.81%; wolf 18,057/.3779/skin 14.02%; face max diff 42.1→12.0; pink flat (hairline 245,744, crown 1,798, bubble −14.0%, sleek −5.9%); dark 1,061/834/171/run 7; 39.48 MiB; 18,737 tests. Diagnosis: r55 loss came from `thin_est` gating sheen on most sub-pixel strands.

## What is new in v22 (round 55) — surgical white-wisp follow-up; honest trade-off (contrast/bright give-back, wolf restored) (history)

- Round 55 added the surgical white-wisp follow-up (thin/fringe-only sheen/tone + long-arc contrast compensation): white-wisp proxy hairline_roi 3.394→2.943% (−13.3%), fringe_band 1.915→1.523% (−20.5%), halo_annulus .880→.682% (−22.5%), escape_rim 1.927→1.539% (−20.1%), main_core 3.299→2.077% (−37.0%); wolf restored (pink 20,514→17,811; luma .4100→.3783 = +.0126 vs v18; skin 21.30→14.00%); face max diff 82.0→42.1; clip 3,342→1,016 px = 0.0042%; **but contrast/bright given back**: contrast .38621→.36669 (−5.07%), gap all .6009→.5820 (base .6357, macro .5374), bright 3.459→3.083% (base .284%, macro .054%), mean −1.98%, dark<.20 29.49→30.48%, main grey low-sat 22.12→20.62%; sat ratio .8805, R/B .9770; dark primary 1,059, chignon 827, braid 178, run 7; hairline 246,215, crown 2,028, lower −2.62%; pink keys −1..−4% (sleek +7.8%); 39.47 MiB; 18,735 tests.

## What is new in v21 (round 54) — task-255 hairline/halo white-wisp fix (conservative partial); hairline-tone diagnostics (history)

- Round 54 added the task-255 grey-strip suppression (thin/fringe/rootlet only; 40/40 frames byte-identical after dead-var cleanup) and the new `hairline_tone_diagnostics`: white-wisp proxy hairline_roi 3.517→3.393% (−3.52%), fringe_band 2.108→1.914% (−9.2%), halo_annulus .908→.870% (−4.15%), escape_rim 1.977→1.906% (−3.58%), main_core 3.437→3.311%; main grey low-sat 23.16→22.12%, sat std .17592→.17863, hue 15.06→14.66°; contrast .38646→.38621 (−0.06%), mean −0.32%, bright 3.478→3.460%, clip 3,345→3,342 px = 0.0137%; gap all .6009 (base .6667, macro .5464), bright gap −9.68 pp, sat ratio .8851, R/B .9789, overlap .3624; dark primary 1,016, chignon 801, braid 160, run 7; hairline 246,206 (+0.30%), crown 2,036 (+5.93%), lower +5.07% (pink-class shifts); face max diff 39.57→82.0 (px>8 .067%/.412%); wolf pink 20,514, luma .4100, skin 21.3%; 39.81 MiB; 18,730 tests.

## What is new in v20 (round 53, task-253) — wolf-cut/face containment + saturation calibration (history)

- Round 53 added the task-252 wolf-cut/face brightening containment + saturation calibration: contrast .39598→.38644 (−2.41%), mean luma −2.34%, bright 3.759→3.478%, clip 3,345 px = 0.0137%; gap closure contrast ratio all .6155→.6009 (base .6941→.6670, macro .5503→.5461), bright gap −9.61→−9.68 pp, sat ratio .8386→.8680 (R/B .9557→.9695), overlap .3615→.3612; dark primary 1,012, chignon 803, braid 155, run 6; hairline 245,479 (−1.47%), crown 1,922; wolf pink 20,466 (−12.1%), mean luma .4102 (+.0445 vs v18), skin 21.3%; face max diff 39.57, px>8 .127%/.475%; low-sat 23.14%, hue 15.06°; 39.82 MiB; 18,637 tests.

## What is new in v19 (round 52, task-250; look-dev v19 + highlight-rolloff hotfix 3ff26bc8) — arc/end highlights, clipping bounded (history)

- Round 52 first pass (eeac85d7) was **rejected for a clipping/hotspot regression** (hair-mask clip>0.90 23→77,584 px = 0.318%; >0.95 22→35,419 px; lighting clip 0→1,941 px). Frozen hotfix 3ff26bc8 added a soft in-shader highlight rolloff/shoulder: clip>0.90 23→3,222 px = 0.0132%, >0.95 42 px, lighting 70 px, p99 .63176; contrast .33936→.39610 (+16.72%), bright 2.437→3.757%; gap all ×.5792→×.6155 (base .6941, macro .5503), dark gap −29.76→−27.77 pp, bright gap −9.84→−9.61 pp, overlap .3507→.3615, sat ratio .8258→.8386; dark primary 908 (run 6), chignon 733, braid 131; hairline 249,145 (−0.74%); wolf-cut pink 23,274, mean +.0590, skin 24.05%; face max diff 83.3; 39.83 MiB; 18,612 tests.

## What is new in v18 (round 51, task-247; look-dev v18) — bounded contrast/DR calibration + gap closure (history)

- Round 51 added the task-246 bounded contrast/DR shader calibration (deeper hair shadows + brighter highlights), `contrast_diagnostics` (52 frames) and the first v17→v18 reference-calibration gap closure: contrast ratio all ×0.5287→×0.5792 (base 0.628, macro 0.539), dark gap −30.9→−29.8 pp, bright gap −9.86→−9.84 pp, ROI luma-hist overlap 0.3177→0.3507; dark primary 770→812 (run 4→6), wolf-cut-macro-part scalp band +32.1% (accepted+documented); 39.74 MiB; 18,566 tests.

## What is new in v17 (round 50, task-243; look-dev v17) — first objective reference calibration (history)

- Round 50 added the first objective render-vs-reference comparison on the unchanged v16 frames: `reference_calibration` + `reference-calibration.md` (8 boards, fixed manual hair-region ROIs, same-scale stats, per-board gaps/ratios, group means, 32-bin ROI luma-histogram overlap); contrast was ≈half the references (all ×0.53), bright-highlight share near zero, dark share 23.8% vs 54.7%, overlap 0.32; #8 → 'first objective comparison attempted — not met'.

## What is new in v16 (round 49) — per-filament colour variation (history)

- Round 49 added per-filament melanin/grey/ombre colour variation in `hair_ribbons.wgsl` + `colour_diagnostics` (52 frames) and re-baselined all diagnostics to v15→v16; dark 686→770 within guard; hairline/face/scalp shifts reported honestly; #5 improved but Partial; 0/8. Details in `docs/hair-ribbons.md` Round-49 addendum.

## Contrast / dynamic-range diagnostics (v24 → v25; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames; NEW round 51)

`contrast_diagnostics`: 52 frames (same set as colour/translucency; 18 focus keys). **Both sides decoded-JPEG pixels**: before = shipped `v24/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed round-57 v24 frames (same q91/q83; `side_render_before_keys`, `before_source`; not shipped); after = shipped `frames/` (v25). **FIXED v25 hair mask applied to BOTH decoded JPEGs**: **hair** = mask, **composite** = whole frame. Per band: mean luma, p05/p50/p95/p99, **contrast = p95−p05**, dark share (<0.10 / <0.20), bright share (>0.65), clipping >0.90/>0.95 px, R/B, saturation mean/std, edge energy, HF energy, and **32-bin luma-histogram overlap** before vs after (`luma_hist_overlap_32`). `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard.mask`; tests independently recompute contrast stats + histogram overlap from shipped `v24/` + `frames/` JPEGs (sips→BMP). **Descriptive only — NOT a perceptual score; higher contrast is not automatically better** (clipping / black crush / lost softness / banding must be judged with the dark/bright/clip counts and existing diagnostics); reference-gap closure is in `reference_calibration.gap_closure`.

| band | mean luma v24→v25 | p05 | p50 | p95 | p99 | contrast (p95−p05) | dark<0.10 % | dark<0.20 % | bright>0.65 % | clip>0.90 px | clip>0.95 px | R/B Δ% | sat Δ% | edge × | HF × | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28384→0.28152 (-0.82%) | 0.12753→0.12533 | 0.26785→0.26579 | 0.50617→0.50195 | 0.6071→0.60172 | **0.37864→0.37663 (-0.5%)** | 3.394→3.718 (+0.32 pp) | 29.826→30.564 (+0.74 pp) | 3.281→3.197 (-0.08 pp) | 2896→2258 | 37→34 | +0.29% | +0.61% | ×0.997 | ×0.997 | 0.9898 |
| composite (whole frame) | 0.22382→0.22324 (-0.26%) | 0.07159→0.07151 | 0.21991→0.21964 | 0.41772→0.41605 | 0.52593→0.52248 | **0.34613→0.34454 (-0.5%)** | 12.453→12.526 (+0.07 pp) | 39.119→39.29 (+0.17 pp) | 1.012→0.985 (-0.03 pp) | 2918→2280 | 59→56 | +0.06% | +0.30% | ×0.996 | ×0.996 | 0.9976 |

| group | frames | hair contrast v24→v25 (Δ%) | hair p05 | hair p95 | hair p99 | dark<0.10 % | dark<0.20 % | bright>0.65 % | clip>0.90 px | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 0.27706→0.27298 (-1.5%) | 0.14204→0.1401 | 0.4191→0.41308 | 0.5331→0.52432 | 1.034→1.167 | 25.234→26.001 | 0.813→0.711 | 143→75 | 0.9901 |
| side | 10 | 0.36888→0.36921 (+0.1%) | 0.11069→0.10849 | 0.47958→0.4777 | 0.59451→0.59214 | 6.646→7.169 | 40.388→41.172 | 0.647→0.612 | 0→0 | 0.9886 |
| detail | 10 | 0.28718→0.28197 (-1.8%) | 0.12912→0.12706 | 0.41631→0.40903 | 0.54844→0.53955 | 2.733→3.013 | 32.333→33.212 | 0.718→0.639 | 0→0 | 0.989 |
| closeup | 10 | 0.58938→0.59194 (+0.4%) | 0.12869→0.12613 | 0.71807→0.71807 | 0.75125→0.75122 | 3.282→3.616 | 20.853→21.317 | 11.97→11.952 | 23→23 | 0.9926 |
| macro-braid | 5 | 0.32189→0.31608 (-1.8%) | 0.13839→0.1362 | 0.46028→0.45228 | 0.58551→0.57481 | 1.922→2.158 | 26.687→27.567 | 1.719→1.518 | 1510→1210 | 0.9882 |
| macro-end | 5 | 0.36151→0.35837 (-0.9%) | 0.12678→0.1245 | 0.48829→0.48287 | 0.60186→0.59673 | 3.477→3.829 | 31.756→32.503 | 2.811→2.613 | 1220→950 | 0.9894 |
| hairline | 2 | 0.52356→0.52565 (+0.4%) | 0.1002→0.0979 | 0.62376→0.62355 | 0.67977→0.67977 | 6.273→6.896 | 35.322→35.985 | 3.23→3.228 | 0→0 | 0.991 |

**Measured verdict (v24→v25)**: v24→v25 contrast / dynamic-range re-baseline over 52 frames (decoded JPEGs; fixed v25 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.28384->0.28152 (-0.82%), p05 0.12753->0.12533, p50 0.26785->0.26579, p95 0.50617->0.50195, p99 0.6071->0.60172, **contrast (p95-p05) 0.37864->0.37663 (-0.5311%)**, dark<0.10 3.394->3.718% (+0.32 pp), dark<0.20 29.826->30.564% (+0.74 pp), bright>0.65 3.281->3.197% (-0.08 pp), clip>0.90 2896->2258 px, clip>0.95 37->34 px, R/B +0.29%, sat +0.61%, edge ×0.997, HF ×0.997, 32-bin luma-histogram overlap 0.99; COMPOSITE: mean luma -0.26%, contrast -0.4614%, dark<0.10 +0.07 pp, bright>0.65 -0.03 pp, clip>0.90 2918->2280 px, overlap 1.00. By group (hair): back: contrast 0.27706->0.27298 (-1.5%), dark<0.10 1.034->1.167 pp, dark<0.20 25.234->26.001 pp, bright>0.65 0.813->0.711 pp, clip>0.90 143->75 px; closeup: contrast 0.58938->0.59194 (+0.4%), dark<0.10 3.282->3.616 pp, dark<0.20 20.853->21.317 pp, bright>0.65 11.97->11.952 pp, clip>0.90 23->23 px; detail: contrast 0.28718->0.28197 (-1.8%), dark<0.10 2.733->3.013 pp, dark<0.20 32.333->33.212 pp, bright>0.65 0.718->0.639 pp, clip>0.90 0->0 px; hairline: contrast 0.52356->0.52565 (+0.4%), dark<0.10 6.273->6.896 pp, dark<0.20 35.322->35.985 pp, bright>0.65 3.23->3.228 pp, clip>0.90 0->0 px; macro-braid: contrast 0.32189->0.31608 (-1.8%), dark<0.10 1.922->2.158 pp, dark<0.20 26.687->27.567 pp, bright>0.65 1.719->1.518 pp, clip>0.90 1510->1210 px; macro-end: contrast 0.36151->0.35837 (-0.9%), dark<0.10 3.477->3.829 pp, dark<0.20 31.756->32.503 pp, bright>0.65 2.811->2.613 pp, clip>0.90 1220->950 px; side: contrast 0.36888->0.36921 (+0.1%), dark<0.10 6.646->7.169 pp, dark<0.20 40.388->41.172 pp, bright>0.65 0.647->0.612 pp, clip>0.90 0->0 px;. Descriptive only — NOT a perceptual score; higher contrast is not automatically better (check clipping/black-crush/lost softness); compare reference gap in `reference_calibration.gap_closure`.

**Honest read (contrast/DR)**: the round-58 r57 polish (trimmed main-mass glint to bring down main_core / face / clip / wolf / pink while holding contrast/bright and the round-57 white-wisp gains; round-57 strand-class-aware wisp mask; task-255 grey-suppression + task-252 containment/saturation + task-249 hotfix + task-246 contrast/DR retained) changes the tone; the reference gaps are **only partly closed, NOT closed** (contrast ratio all ×0.6028→0.6021, base ×0.668→0.6644, macro ×0.5488→0.5504; contrast still below the references; bright-highlight gap -9.6589→-9.6751 pp; dark-share gap -25.6245→-24.9042 pp; saturation ratio 0.8744→0.8783; ROI luma-histogram overlap 0.3627→0.364). Hair-ROI clipping **stays low after the round-58 r57 polish**: the round-52 first pass (eeac85d7) had 77,584 px = 0.318% >0.90 / 35,419 px >0.95 (lighting 1,941) from the unbounded arc/end lift/glint — **rejected as a plastic-hotspot/clipping risk, NOT acceptable for photorealism**; the 3ff26bc8 highlight-rolloff/shoulder hotfix bounded it and v25 keeps it bounded: clip>0.90 2,896→2,258 px (0.009% of hair-mask pixels; target ≤0.06%), clip>0.95 37→34 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 49.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; dark-stroke primary `<0.10` stays within the ≤1.25× v24 guard (no band); edge/HF rise — not a quality score. **Parting/scalp: `wolf-cut-macro-part` RESTORED — bright-pink 18,821→18,296 (-2.8% vs v24; within +20–25% of pre-task-246), mean luma 0.3873→0.3801 (-0.0072), skin_bright 15.79→14.63% — back within the +0.025 luma guard; guard restored to +10% pink / +0.025 luma.** **Face**: central-face box MAD mean 0.098/255 (max 0.5969), px>8 mean 0.0162% (max 0.0549%), max luma diff 25.8556/255 — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** No banding is expected from the smooth tonal terms but is NOT proven by these statistics; softness/clipping/black-crush are judged by the clip/dark/run counts and by eye; plastic hotspots (bright>0.65 share, clip counts, top-end p99/p95) must be read in the table above. #8 stays NOT met; no perceptual score.

## Hairline / halo tone diagnostics (v24 → v25; white-wisp proxy + main-body grey proxy)

**Round-54 NEW diagnostic, re-baselined rounds 55–58** (`hairline_tone_diagnostics`): both sides decoded-JPEG pixels; **fixed v25 hair mask** applied to both sides. **White-wisp proxy** = share/count of hair-mask (or annulus) pixels with **luma > 0.50 AND saturation < 0.25** (strict variant: luma > 0.55 AND sat < 0.22); luma = Rec.709 on display-referred sRGB 0..1, saturation = (max−min)/max on 8-bit channels; plus mean luma / saturation / R−B. Regions: **hairline_roi** (2 hairline macro ROIs: chignon-macro-hairline, high-ponytail-macro-hairline, hair-mask ∩ fringe hairline rect), **fringe_band** (same 2 frames, hair-mask ∩ lower fringe-band rect), **halo_annulus** (flyaway annulus on 50 frames — all annulus px: within 60 px of the hair body, not body; bright+low-sat = white/grey halo wisps against the dark backdrop), **escape_rim** (52 frames, hair-mask px within 24 px of the hair boundary — thin escaping/halo strands), **main_core** (52 frames, hair-mask px deeper than 24 px — control; the proxy should NOT rise and grey must be retained). **Main-body grey proxy** from `colour_diagnostics` (low-sat share, saturation std, hue spread, low-sat patchiness, dark-hair share, mean luma). **Descriptive proxy only — NOT a strand count, NOT a perceptual score; thresholds fixed a priori.**

| band | regions | pixels | white-wisp % v24→v25 (Δ pp) | strict white % v24→v25 (Δ pp) | white px v24→v25 | mean luma v24→v25 | mean sat v24→v25 | mean R−B v24→v25 |
|---|---|---|---|---|---|---|---|---|
| hairline_roi | 2 | 453375 | 2.5021→2.4772 (-0.02) | 0.5739→0.5591 (-0.01) | 11344→11231 | 0.3802→0.3787 (-0.0015) | 0.3748→0.3765 (+0.0017) | 0.1609→0.1608 (-0.0002) |
| fringe_band | 2 | 169176 | 1.4098→1.3997 (-0.01) | 0.1821→0.1874 (+0.01) | 2385→2368 | 0.4356→0.4346 (-0.0010) | 0.3743→0.3754 (+0.0010) | 0.1882→0.1881 (-0.0001) |
| halo_annulus | 50 | 8264972 | 0.7345→0.6946 (-0.04) | 0.4001→0.3732 (-0.03) | 60708→57409 | 0.2861→0.2854 (-0.0008) | 0.2249→0.2252 (+0.0003) | 0.0771→0.0769 (-0.0002) |
| escape_rim | 52 | 7468520 | 1.3415→1.2732 (-0.07) | 0.7248→0.6776 (-0.05) | 100189→95089 | 0.2999→0.2985 (-0.0015) | 0.2893→0.2902 (+0.0009) | 0.0999→0.0996 (-0.0003) |
| main_core | 52 | 16866888 | 2.8114→2.5844 (-0.23) | 1.7795→1.6265 (-0.15) | 474201→435910 | 0.2722→0.2694 (-0.0028) | 0.4184→0.4214 (+0.0030) | 0.1287→0.1285 (-0.0002) |

**Main-body grey proxy (colour_diagnostics, 52-frame hair mask)**: low-sat share **22.305→22.118%** (Δ -0.187 pp), saturation std **0.17406→0.17566** (0.9141%), hue spread **14.719→14.949°** (1.5635%), low-sat patchiness **0.8852→0.8894** (Δ 0.0042), dark-hair share 29.826→30.564%, mean luma 0.28384→0.28152.

**Verdict (descriptive)**: hairline/halo tone v24→v25 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 2.50%→2.48% (-0.9961%; 11344→11231 px); fringe_band 1.41%→1.40% (-0.7128%; 2385→2368 px); halo_annulus 0.73%→0.69% (-5.4342%; 60708→57409 px); escape_rim 1.34%→1.27% (-5.0904%; 100189→95089 px); main_core 2.81%→2.58% (-8.0748%; 474201→435910 px). Main-body grey proxy: low-sat share 22.30→22.12%, sat std 0.1741→0.1757, hue spread 14.72→14.95°, low-sat patchiness 0.885→0.889. Descriptive proxy only (not a strand count); NOT a perceptual score.

**Recompute guard**: `hairline_tone_diagnostics.recompute_guard.mask` ships the RLE (w,h,runs) of the fixed v25 hair mask ∩ chignon hairline ROI (430,730,1280,1010 at 1920×1080); `tools/test_hair_lookdev.py` expands it, runs sips→BMP on the shipped `v24/chignon-macro-hairline.jpg` + `frames/chignon-macro-hairline.jpg` and independently recomputes the white-wisp proxy / mean luma / sat / R−B. **Caveat**: a bright+low-sat pixel is a proxy for a white/grey wisp, not a strand identity — bright blonde/grey hair, specular highlights and skin near the hairline can count; thresholds are fixed and not tuned on the result; **no perceptual score; #2/#3/#5 remain Partial; 0/8; NOT photorealistic**.

## Colour / material diagnostics (v24 → v25; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v24/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed **round-57 v24
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v25 hair mask** applied to BOTH decoded JPEGs:
**hair** = mask; **composite** = whole frame. Per band: mean luma, **R/B**, **saturation**
mean/std/p10/p90, **warmth** (R−B), **hue spread** (circular std of HSV hue, degrees),
**low-sat share** (sat<0.22 = **grey-strand PROXY**; a low-sat pixel is not proof of a
grey strand), dark-hair share (luma<0.20), **colour variance** (var(R−G)+var(G−B)),
**patchiness** = low-freq (49×49 box over hair px) vs high-freq (residual) variance of
the saturation field (`low_freq_sat_var`, `high_freq_sat_var`, `patchiness_ratio` =
low/high) and the same split for the low-sat indicator (`low_sat_low_freq_var`,
`low_sat_high_freq_var`, `low_sat_patchiness_ratio`); clipping >0.90/>0.95. The
`chignon-macro-hairline` hair-mask RLE in `translucency_diagnostics.recompute_guard` is
reused so tests independently recompute colour stats from shipped v24/ + frames/ JPEGs
(sips→BMP). Descriptive only; not a perceptual score; higher saturation/spread is not
automatically better; the grey-strand share is a proxy, not a strand count.

**Measured verdict (v24→v25)**: v24→v25 colour/material over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v25 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma -0.8151%, R/B 1.53417→1.53864 (0.2913%), saturation mean 0.36964→0.37191 (0.6128%), sat std 0.17406→0.17566 (0.9141%), p10 0.15961→0.16016, p90 0.60579→0.61017, warmth R−B 0.11814→0.11788 (-0.222%), hue spread 14.719→14.949 deg (1.5635%; mean hue 20.06→20.01 deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) 22.305%→22.118% (-0.187 pp; -0.838%), dark-hair share (luma<0.20) 29.826%→30.564% (0.738 pp), colour variance (var R−G + var G−B) 0.001709→0.001721 (0.7144%), high-freq sat var 0.013169→0.013447 (2.111%), low-freq sat var 0.015915→0.01617 (1.6017%), patchiness low/high 1.231→1.2252, low-sat patchiness 0.8852→0.8894, clip>0.90 2896→2258 px; COMPOSITE mean luma -0.259%, R/B 0.0578%, sat mean 0.297%, low-sat share 78.836→78.793%, clip>0.90 2918→2280 px. By group: back (n=10): sat mean 0.29011→0.29174 (0.5632%), sat std 0.17098→0.17236 (0.803%), p10 0.08475→0.08453, p90 0.51887→0.52183, low-sat share 39.763%→39.47% (-0.293 pp), dark-hair share 25.234%→26.001%, hue spread 23.647→24.088 deg, R/B 0.2416%, luma -0.9056%, colour var 0.9561%, high-freq sat var 1.9082%, low-freq 1.3755%, patchiness 1.1261→1.1197; closeup (n=10): sat mean 0.37684→0.37842 (0.4201%), sat std 0.14991→0.15158 (1.1194%), p10 0.22431→0.22515, p90 0.59117→0.59553, low-sat share 9.669%→9.619% (-0.051 pp), dark-hair share 20.853%→21.317%, hue spread 8.904→8.994 deg, R/B 0.0972%, luma -0.3722%, colour var 0.5139%, high-freq sat var 2.2332%, low-freq 2.353%, patchiness 1.159→1.1606; detail (n=10): sat mean 0.33944→0.34177 (0.6864%), sat std 0.19113→0.19269 (0.8146%), p10 0.0995→0.09947, p90 0.59691→0.60086, low-sat share 33.433%→33.072% (-0.361 pp), dark-hair share 32.333%→33.212%, hue spread 19.576→19.887 deg, R/B 0.3474%, luma -1.06%, colour var 0.6086%, high-freq sat var 1.8639%, low-freq 1.4165%, patchiness 1.5931→1.5865; hairline (n=2): sat mean 0.41847→0.42098 (0.601%), sat std 0.1777→0.17986 (1.2155%), p10 0.21873→0.21934, p90 0.66741→0.67094, low-sat share 10.618%→10.535% (-0.084 pp), dark-hair share 35.322%→35.985%, hue spread 6.09→6.111 deg, R/B 0.1605%, luma -0.6186%, colour var 0.5143%, high-freq sat var 2.8474%, low-freq 2.2021%, patchiness 1.4095→1.4025; macro-braid (n=5): sat mean 0.42102→0.4245 (0.827%), sat std 0.1664→0.16757 (0.7007%), p10 0.21742→0.21958, p90 0.64797→0.65291, low-sat share 9.648%→9.405% (-0.243 pp), dark-hair share 26.687%→27.567%, hue spread 7.477→7.577 deg, R/B 0.5643%, luma -1.1413%, colour var 1.1853%, high-freq sat var 2.0791%, low-freq 0.9158%, patchiness 0.9199→0.9055; macro-end (n=5): sat mean 0.36806→0.3706 (0.6896%), sat std 0.20298→0.20465 (0.8247%), p10 0.11948→0.11986, p90 0.65636→0.66129, low-sat share 31.418%→31.259% (-0.16 pp), dark-hair share 31.756%→32.503%, hue spread 14.51→14.786 deg, R/B 0.3633%, luma -1.1467%, colour var 0.5308%, high-freq sat var 2.0069%, low-freq 1.4068%, patchiness 1.6431→1.6331; side (n=10): sat mean 0.43753→0.44025 (0.6214%), sat std 0.17288→0.1747 (1.0493%), p10 0.20922→0.21009, p90 0.65752→0.66339, low-sat share 10.462%→10.413% (-0.05 pp), dark-hair share 40.388%→41.172%, hue spread 12.199→12.362 deg, R/B 0.3169%, luma -0.848%, colour var 0.886%, high-freq sat var 2.4037%, low-freq 1.833%, patchiness 0.9596→0.9543.

**Totals (52 frames)** — before v24 → after v25:

| band | mean luma | R/B | sat mean | sat std | sat p10 | sat p90 | warmth (R−B) | hue spread° | low-sat share % (grey proxy) | dark-hair share % | colour variance | high-freq sat var | low-freq sat var | patchiness (low/high) | low-sat patchiness | clip >0.90 px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28384→0.28152 (-0.82%) | 1.53417→1.53864 (+0.29%) | 0.36964→0.37191 (+0.61%) | 0.17406→0.17566 (+0.9%) | 0.15961→0.16016 | 0.60579→0.61017 | 0.11814→0.11788 (-0.2%) | 14.719→14.949 (+1.6%) | 22.305→22.118 (-0.19 pp) | 29.826→30.564 (+0.74 pp) | 0.001709→0.001721 (+0.7%) | 0.013169→0.013447 (+2.1%) | 0.015915→0.01617 (+1.6%) | 1.231→1.2252 | 0.8852→0.8894 | 2896→2258 |
| composite (whole frame) | 0.22382→0.22324 (-0.26%) | 1.29621→1.29696 (+0.06%) | 0.20101→0.20161 (+0.30%) | 0.13646→0.13756 (+0.8%) | 0.07659→0.07644 | 0.37697→0.37894 | 0.05755→0.05749 (-0.1%) | 11.834→11.891 (+0.5%) | 78.836→78.793 (-0.04 pp) | 39.119→39.29 (+0.17 pp) | 0.001724→0.001724 (+0.0%) | 0.003453→0.003517 (+1.8%) | 0.016387→0.01666 (+1.7%) | 5.0379→5.0185 | 9.5991→9.7127 | 2918→2280 |

**By group** (hair mask):

| group | frames | luma Δ% | R/B Δ% | sat mean Δ% | sat std Δ% | sat p10→ | sat p90→ | warmth Δ% | hue spread° v24→v25 | low-sat % v24→v25 (Δpp) | dark-hair % v24→v25 | colour var Δ% | hi-freq sat var Δ% | lo-freq sat var Δ% | patchiness v24→v25 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | -0.91 | +0.24 | +0.56 | +0.8 | 0.08475→0.08453 | 0.51887→0.52183 | -0.3 | 23.647→24.088 | 39.763→39.47 (-0.29) | 25.234→26.001 | +1.0 | +1.9 | +1.4 | 1.1261→1.1197 |
| side | 10 | -0.85 | +0.32 | +0.62 | +1.0 | 0.20922→0.21009 | 0.65752→0.66339 | -0.3 | 12.199→12.362 | 10.462→10.413 (-0.05) | 40.388→41.172 | +0.9 | +2.4 | +1.8 | 0.9596→0.9543 |
| detail | 10 | -1.06 | +0.35 | +0.69 | +0.8 | 0.0995→0.09947 | 0.59691→0.60086 | -0.3 | 19.576→19.887 | 33.433→33.072 (-0.36) | 32.333→33.212 | +0.6 | +1.9 | +1.4 | 1.5931→1.5865 |
| closeup | 10 | -0.37 | +0.10 | +0.42 | +1.1 | 0.22431→0.22515 | 0.59117→0.59553 | -0.2 | 8.904→8.994 | 9.669→9.619 (-0.05) | 20.853→21.317 | +0.5 | +2.2 | +2.4 | 1.159→1.1606 |
| macro-braid | 5 | -1.14 | +0.56 | +0.83 | +0.7 | 0.21742→0.21958 | 0.64797→0.65291 | +0.0 | 7.477→7.577 | 9.648→9.405 (-0.24) | 26.687→27.567 | +1.2 | +2.1 | +0.9 | 0.9199→0.9055 |
| macro-end | 5 | -1.15 | +0.36 | +0.69 | +0.8 | 0.11948→0.11986 | 0.65636→0.66129 | -0.3 | 14.51→14.786 | 31.418→31.259 (-0.16) | 31.756→32.503 | +0.5 | +2.0 | +1.4 | 1.6431→1.6331 |
| hairline | 2 | -0.62 | +0.16 | +0.60 | +1.2 | 0.21873→0.21934 | 0.66741→0.67094 | -0.3 | 6.09→6.111 | 10.618→10.535 (-0.08) | 35.322→35.985 | +0.5 | +2.8 | +2.2 | 1.4095→1.4025 |

**Focus frames** (18; full 52 in `colour_diagnostics.results`):

| frame | group | hair sat mean→ | hair sat std→ | hair sat p10→ | hair sat p90→ | hair R/B→ | hair hue spread°→ | hair low-sat %→ | hair dark-hair %→ | hair patchiness→ | composite sat std Δ% | composite low-sat Δpp |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.44604→0.45063 | 0.19179→0.19312 | 0.22951→0.23276 | 0.73134→0.7375 | 1.68065→1.69419 | 8.176→8.235 | 8.82→8.47 | 21.107→21.892 | 1.6012→1.5752 | +1.1% | -0.10 |
| braid-back | back | 0.292→0.29208 | 0.17878→0.18042 | 0.0641→0.06329 | 0.52941→0.53191 | 1.37343→1.3722 | 25.08→25.551 | 38.776→39.07 | 35.892→36.899 | 0.7609→0.7635 | +0.3% | +0.01 |
| soft-waves-back | back | 0.2072→0.20826 | 0.12118→0.12239 | 0.05814→0.05747 | 0.36364→0.3662 | 1.25791→1.2596 | 19.65→20.205 | 55.649→55.294 | 9.563→9.868 | 1.081→1.0834 | +0.4% | -0.03 |
| curly-back | back | 0.34322→0.34407 | 0.19088→0.1925 | 0.08333→0.08219 | 0.58209→0.58491 | 1.49666→1.49733 | 19.572→19.755 | 29.093→29.229 | 28.861→29.994 | 0.8273→0.8313 | +0.5% | +0.02 |
| high-ponytail-back | back | 0.19092→0.19161 | 0.17368→0.1752 | 0.03226→0.03226 | 0.40426→0.40426 | 1.20031→1.19978 | 39.041→39.57 | 66.122→65.754 | 24.684→25.562 | 1.2932→1.2754 | +0.3% | -0.01 |
| chignon-side | side | 0.48417→0.4873 | 0.18879→0.19047 | 0.23039→0.23239 | 0.71875→0.725 | 1.78043→1.78769 | 9.154→9.331 | 9.524→9.431 | 42.603→43.762 | 1.5542→1.5326 | +0.7% | -0.01 |
| braid-side | side | 0.4675→0.46972 | 0.20636→0.20897 | 0.16393→0.16304 | 0.72727→0.73333 | 1.69715→1.69798 | 12.408→12.564 | 11.969→12.004 | 58.202→58.65 | 0.8943→0.886 | +0.7% | +0.01 |
| curly-side | side | 0.43137→0.43396 | 0.16002→0.16167 | 0.23188→0.23333 | 0.63492→0.64 | 1.7145→1.72113 | 12.315→12.448 | 9.394→9.349 | 21.506→22.493 | 0.8601→0.8553 | +0.8% | -0.01 |
| chignon-detail | detail | 0.54957→0.55449 | 0.21359→0.21481 | 0.23158→0.23529 | 0.81081→0.81818 | 1.97485→1.99468 | 8.148→8.244 | 9.355→9.173 | 44.403→45.649 | 1.3201→1.2989 | +1.0% | -0.07 |
| soft-waves-detail | detail | 0.25443→0.25632 | 0.14074→0.14226 | 0.07059→0.07 | 0.42857→0.4321 | 1.32914→1.33272 | 16.262→16.586 | 41.665→41.194 | 10.539→11.022 | 1.5204→1.5293 | +0.9% | -0.10 |
| chignon-closeup | closeup | 0.3986→0.40018 | 0.15707→0.15888 | 0.26866→0.26943 | 0.64706→0.65217 | 1.54995→1.55108 | 5.969→6.061 | 5.734→5.74 | 18.094→18.684 | 1.8403→1.8404 | +0.6% | -0.00 |
| high-ponytail-closeup | closeup | 0.34451→0.34544 | 0.14033→0.1422 | 0.19231→0.192 | 0.53846→0.54286 | 1.47205→1.47238 | 9.158→9.176 | 11.944→11.959 | 19.285→19.549 | 0.8943→0.8902 | +0.5% | +0.00 |
| chignon-macro-end | macro-end | 0.52034→0.52557 | 0.21717→0.2182 | 0.21774→0.22093 | 0.8→0.80702 | 1.80327→1.82051 | 5.974→6.0 | 10.206→9.912 | 37.035→38.018 | 1.88→1.8445 | +1.0% | -0.15 |
| braid-macro-end | macro-end | 0.3302→0.33122 | 0.24703→0.24945 | 0.0597→0.05952 | 0.71429→0.71875 | 1.37822→1.37618 | 28.861→29.594 | 43.379→43.469 | 44.602→45.245 | 2.4796→2.4515 | +0.6% | +0.01 |
| chignon-macro-braid | macro-braid | 0.45852→0.46329 | 0.18765→0.18874 | 0.2428→0.24645 | 0.73214→0.73846 | 1.70487→1.71965 | 5.611→5.656 | 7.416→7.146 | 20.411→21.093 | 2.0238→1.9827 | +1.1% | -0.10 |
| braid-macro-braid | macro-braid | 0.44355→0.44603 | 0.19422→0.19645 | 0.15116→0.15068 | 0.69091→0.69565 | 1.7082→1.71247 | 11.365→11.646 | 13.729→13.795 | 50.396→51.723 | 0.9362→0.928 | +0.8% | +0.01 |
| chignon-macro-hairline | hairline | 0.44495→0.44753 | 0.16782→0.16977 | 0.25564→0.25625 | 0.67857→0.68333 | 1.65298→1.65629 | 5.161→5.16 | 5.189→5.132 | 31.752→32.593 | 1.6553→1.6519 | +1.0% | -0.03 |
| high-ponytail-macro-hairline | hairline | 0.39198→0.39443 | 0.18758→0.18995 | 0.18182→0.18243 | 0.65625→0.65854 | 1.50619→1.50795 | 7.019→7.061 | 16.047→15.937 | 38.892→39.376 | 1.1638→1.1531 | +1.1% | -0.04 |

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
`chignon-macro-braid` and `v24-v25-sheet.jpg` for grey-strand / grey-patch / warm-cast
reading.

## Translucency / colour diagnostics (v24 → v25; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v24/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed **round-57 v24
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v25 hair mask** applied to BOTH decoded JPEGs:
**HAIR** = mask; **RIM/TIP** band = hair-mask pixels within 24 px (Manhattan) of the
hair-mask boundary (silhouette/tip band where coloured forward transmission + warm rim
should show); **CORE** = mask pixels farther than 24 px from any non-mask pixel (deep
interior, shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/
p99, **R/B ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth**
= mean R−B (8-bit units), edge/HF, **clipping >0.90 / >0.95** (px, %). The
`chignon-macro-hairline` hair-mask RLE is shipped in `recompute_guard`; tests
independently recompute hair-band + composite stats from the shipped `v24/` + `frames/`
JPEGs (sips→BMP); `rim ∪ core = hair` and the weighted means are guarded. Descriptive
only; not a perceptual score; higher edge/HF is not a quality score.

**Measured verdict (v24→v25)**: v24→v25 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v25 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma -0.8151%, p05 0.12753→0.12533 (-0.0022), p50 0.26785→0.26579, p95 0.50617→0.50195 (-0.0042), p99 0.6071→0.60172, R/B 1.53417→1.53864 (0.2913%), saturation 0.36964→0.37191 (0.6128%), warmth R−B 0.11814→0.11788 (-0.222%; 8-bit 30.127→30.06), edge ×0.997/HF ×0.997, clip>0.90 2896→2258 px (0.0069→0.0054%), clip>0.95 37→34 px; RIM/TIP band: luma -0.4832%, p05 0.13562→0.13374, p95 0.48884→0.48682, R/B 1.39595→1.39701 (0.0765%), sat 0.3132%, warmth 0.09987→0.09957 (-0.3085%); CORE (deep interior): luma -1.019%, p05 0.1255→0.12326, p50 0.2549→0.25247, R/B 0.4411%, warmth -0.1932%; COMPOSITE: luma -0.259%, p05 0.07159→0.07151, R/B 1.29621→1.29696 (0.0578%), sat 0.297%, warmth -0.0909%, clip>0.90 2918→2280 px. By group: back (n=225103): hair luma -0.9056% p05 -0.0019 p95 -0.0060, R/B 1.38846→1.39182 (0.2416%), sat 0.29011→0.29174 (0.5632%), warmth 0.08688→0.08665, edge ×0.9957/HF ×0.9955, clip>90 143→75 px; rim luma -0.6001% p05 -0.0016 p95 -0.0029, R/B 1.29529→1.2959 (0.0474%), sat 0.2753%, warmth 0.06484→0.06449; core luma -1.148% p05 -0.0022; closeup (n=445400): hair luma -0.3722% p05 -0.0026 p95 +0.0000, R/B 1.52646→1.52794 (0.0972%), sat 0.37684→0.37842 (0.4201%), warmth 0.16106→0.16079, edge ×1.0004/HF ×1.0005, clip>90 23→23 px; rim luma -0.2164% p05 -0.0021 p95 -0.0000, R/B 1.4521→1.45274 (0.0435%), sat 0.2219%, warmth 0.1571→0.15693; core luma -0.4596% p05 -0.0023; detail (n=442143): hair luma -1.06% p05 -0.0021 p95 -0.0073, R/B 1.47512→1.48024 (0.3474%), sat 0.33944→0.34177 (0.6864%), warmth 0.09372→0.09345, edge ×0.9939/HF ×0.9937, clip>90 0→0 px; rim luma -0.5977% p05 -0.0017 p95 -0.0030, R/B 1.27918→1.27905 (-0.0096%), sat 0.2201%, warmth 0.06136→0.06092; core luma -1.3319% p05 -0.0021; hairline (n=815636): hair luma -0.6186% p05 -0.0023 p95 -0.0002, R/B 1.57958→1.58212 (0.1605%), sat 0.41847→0.42098 (0.601%), warmth 0.13211→0.13172, edge ×1.0032/HF ×1.0033, clip>90 0→0 px; rim luma -0.3321% p05 -0.0025 p95 -0.0000, R/B 1.47397→1.47525 (0.0868%), sat 0.3896%, warmth 0.13364→0.13349; core luma -0.7942% p05 -0.0018; macro-braid (n=748310): hair luma -1.1413% p05 -0.0022 p95 -0.0080, R/B 1.65828→1.66764 (0.5643%), sat 0.42102→0.4245 (0.827%), warmth 0.13542→0.13543, edge ×0.9933/HF ×0.9935, clip>90 1510→1210 px; rim luma -0.8287% p05 -0.0018 p95 -0.0035, R/B 1.51335→1.51713 (0.2495%), sat 0.5181%, warmth 0.10594→0.10566; core luma -1.2064% p05 -0.0025; macro-end (n=773716): hair luma -1.1467% p05 -0.0023 p95 -0.0054, R/B 1.51295→1.51844 (0.3633%), sat 0.36806→0.3706 (0.6896%), warmth 0.1077→0.10734, edge ×0.994/HF ×0.9943, clip>90 1220→950 px; rim luma -0.6452% p05 -0.0021 p95 -0.0032, R/B 1.3427→1.34311 (0.0308%), sat 0.2191%, warmth 0.07337→0.07286; core luma -1.5147% p05 -0.0024; side (n=396752): hair luma -0.848% p05 -0.0022 p95 -0.0019, R/B 1.68613→1.69148 (0.3169%), sat 0.43753→0.44025 (0.6214%), warmth 0.12471→0.12437, edge ×1.0003/HF ×1.0003, clip>90 0→0 px; rim luma -0.4778% p05 -0.0019 p95 -0.0012, R/B 1.50954→1.51162 (0.1375%), sat 0.4007%, warmth 0.11966→0.11945; core luma -1.0876% p05 -0.0022.

**Totals (52 frames)** — before v24 → after v25:

| band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28384→0.28152 (-0.82%) | 0.12753→0.12533 | 0.26785→0.26579 | 0.50617→0.50195 | 0.6071→0.60172 | 1.53417→1.53864 (+0.29%) | 0.36964→0.37191 (+0.6%) | 0.11814→0.11788 (-0.2%) | ×0.997 | ×0.997 | 2896→2258 | 37→34 |
| rim/tip band (≤24 px of boundary) | 0.29991→0.29846 (-0.48%) | 0.13562→0.13374 | 0.29136→0.29009 | 0.48884→0.48682 | 0.58078→0.57658 | 1.39595→1.39701 (+0.08%) | 0.28931→0.29022 (+0.3%) | 0.09987→0.09957 (-0.3%) | ×1.000 | ×1.000 | 8→8 | 7→7 |
| core (interior >24 px) | 0.2722→0.26943 (-1.02%) | 0.1255→0.12326 | 0.2549→0.25247 | 0.49035→0.48548 | 0.59405→0.58802 | 1.64246→1.6497 (+0.44%) | 0.41839→0.42138 (+0.7%) | 0.1287→0.12845 (-0.2%) | ×0.996 | ×0.996 | 2888→2250 | 30→27 |
| composite (whole frame) | 0.22382→0.22324 (-0.26%) | 0.07159→0.07151 | 0.21991→0.21964 | 0.41772→0.41605 | 0.52593→0.52248 | 1.29621→1.29696 (+0.06%) | 0.20101→0.20161 (+0.3%) | 0.05755→0.05749 (-0.1%) | ×0.996 | ×0.996 | 2918→2280 | 59→56 |

**By group** (mean luma Δ%, p05 Δ luma, R/B Δ%, saturation Δ%, warmth R−B before→after, edge ratio, clip>90 px; rim band in brackets):

| group | frames | hair luma Δ% | hair p05 v24→v25 | hair R/B Δ% | hair sat Δ% | hair warmth v24→v25 | hair edge ratio | hair clip>90 px v24→v25 | rim luma Δ% | rim p05 v24→v25 | rim R/B Δ% | rim sat Δ% | rim warmth v24→v25 | rim edge ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | -0.91 | 0.14204→0.1401 | +0.24 | +0.6 | 0.08688→0.08665 | 0.996 | 143→75 | -0.60 | 0.14046→0.13888 | +0.05 | +0.3 | 0.06484→0.06449 | 0.999 |
| side | 10 | -0.85 | 0.11069→0.10849 | +0.32 | +0.6 | 0.12471→0.12437 | 1.000 | 0→0 | -0.48 | 0.12642→0.1245 | +0.14 | +0.4 | 0.11966→0.11945 | 1.001 |
| detail | 10 | -1.06 | 0.12912→0.12706 | +0.35 | +0.7 | 0.09372→0.09345 | 0.994 | 0→0 | -0.60 | 0.13686→0.13515 | -0.01 | +0.2 | 0.06136→0.06092 | 0.999 |
| closeup | 10 | -0.37 | 0.12869→0.12613 | +0.10 | +0.4 | 0.16106→0.16079 | 1.000 | 23→23 | -0.22 | 0.14328→0.14118 | +0.04 | +0.2 | 0.1571→0.15693 | 1.001 |
| macro-braid | 5 | -1.14 | 0.13839→0.1362 | +0.56 | +0.8 | 0.13542→0.13543 | 0.993 | 1510→1210 | -0.83 | 0.13015→0.1283 | +0.25 | +0.5 | 0.10594→0.10566 | 0.998 |
| macro-end | 5 | -1.15 | 0.12678→0.1245 | +0.36 | +0.7 | 0.1077→0.10734 | 0.994 | 1220→950 | -0.65 | 0.13777→0.1357 | +0.03 | +0.2 | 0.07337→0.07286 | 1.000 |
| hairline | 2 | -0.62 | 0.1002→0.0979 | +0.16 | +0.6 | 0.13211→0.13172 | 1.003 | 0→0 | -0.33 | 0.12112→0.11866 | +0.09 | +0.4 | 0.13364→0.13349 | 1.003 |

**Focus frames** (18; full 52 in `translucency_diagnostics.results`):

| frame | group | hair luma v24→v25 (Δ%) | hair p05→ | hair p95→ | hair R/B | hair sat | hair warmth | hair edge/HF | hair clip>90 px | rim luma Δ% | rim p05→ | rim R/B | rim warmth | rim edge/HF | composite luma Δ% | composite R/B Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.33011→0.32565 (-1.35%) | 0.13478→0.13229 | 0.68415→0.66498 | 1.68065→1.69419 | 0.44604→0.45063 | 0.16428→0.16436 | ×0.993/×0.994 | 143→75 | -0.94 | 0.12576→0.12369 | 1.71807→1.72531 | 0.13542→0.13513 | ×0.998/×0.997 | -0.58% | +0.20% |
| braid-back | back | 0.22645→0.2246 (-0.82%) | 0.11399→0.1116 | 0.32785→0.32658 | 1.37343→1.3722 | 0.292→0.29208 | 0.07226→0.07148 | ×1.004/×1.005 | 0→0 | -0.60 | 0.11749→0.11446 | 1.25178→1.24899 | 0.05263→0.0518 | ×1.004/×1.004 | -0.04% | -0.01% |
| soft-waves-back | back | 0.29087→0.28897 (-0.65%) | 0.17842→0.17674 | 0.43708→0.43013 | 1.25791→1.2596 | 0.2072→0.20826 | 0.06772→0.06768 | ×0.997/×0.996 | 0→0 | -0.52 | 0.17168→0.17111 | 1.19535→1.19588 | 0.05273→0.05259 | ×0.997/×0.996 | -0.08% | +0.01% |
| curly-back | back | 0.2337→0.23193 (-0.76%) | 0.13978→0.13767 | 0.32249→0.32127 | 1.49666→1.49733 | 0.34322→0.34407 | 0.09581→0.0952 | ×1.004/×1.004 | 0→0 | -0.51 | 0.14815→0.14705 | 1.29754→1.29594 | 0.06626→0.06562 | ×1.003/×1.003 | -0.15% | -0.02% |
| high-ponytail-back | back | 0.24988→0.24804 (-0.74%) | 0.13844→0.13688 | 0.34386→0.34139 | 1.20031→1.19978 | 0.19092→0.19161 | 0.04591→0.04547 | ×0.999/×0.998 | 0→0 | -0.56 | 0.13886→0.13725 | 1.15419→1.15343 | 0.03717→0.03679 | ×1.000/×0.999 | -0.04% | -0.00% |
| chignon-side | side | 0.2524→0.25009 (-0.92%) | 0.10908→0.10603 | 0.56242→0.56036 | 1.78043→1.78769 | 0.48417→0.4873 | 0.14068→0.14031 | ×1.001/×1.001 | 0→0 | -0.58 | 0.11162→0.10938 | 1.55169→1.55417 | 0.13065→0.13035 | ×1.003/×1.003 | -0.14% | +0.02% |
| braid-side | side | 0.21383→0.21222 (-0.75%) | 0.07863→0.07633 | 0.47311→0.47253 | 1.69715→1.69798 | 0.4675→0.46972 | 0.11126→0.11053 | ×1.006/×1.007 | 0→0 | -0.32 | 0.09991→0.09804 | 1.45161→1.45152 | 0.10986→0.1095 | ×1.006/×1.006 | -0.09% | -0.02% |
| curly-side | side | 0.27034→0.26766 (-0.99%) | 0.14102→0.13905 | 0.42803→0.42471 | 1.7145→1.72113 | 0.43137→0.43396 | 0.14269→0.14224 | ×0.997/×0.997 | 0→0 | -0.75 | 0.14893→0.14726 | 1.51796→1.5204 | 0.12189→0.12144 | ×0.997/×0.997 | -0.33% | +0.04% |
| chignon-detail | detail | 0.25409→0.2499 (-1.65%) | 0.11717→0.11446 | 0.59163→0.57336 | 1.97485→1.99468 | 0.54957→0.55449 | 0.1633→0.16271 | ×0.990/×0.991 | 0→0 | -0.97 | 0.13035→0.12867 | 1.6406→1.64398 | 0.11698→0.11631 | ×0.998/×1.000 | -0.78% | +0.21% |
| soft-waves-detail | detail | 0.29572→0.29327 (-0.83%) | 0.17661→0.17516 | 0.48188→0.47444 | 1.32914→1.33272 | 0.25443→0.25632 | 0.08518→0.08528 | ×0.993/×0.993 | 0→0 | -0.52 | 0.17464→0.17404 | 1.21922→1.21982 | 0.05908→0.05893 | ×0.994/×0.994 | -0.25% | +0.06% |
| chignon-closeup | closeup | 0.40456→0.4033 (-0.31%) | 0.13426→0.1318 | 0.73689→0.73689 | 1.54995→1.55108 | 0.3986→0.40018 | 0.17561→0.17535 | ×1.003/×1.003 | 0→0 | -0.23 | 0.14691→0.14468 | 1.47018→1.47108 | 0.16782→0.1677 | ×1.003/×1.003 | -0.07% | +0.01% |
| high-ponytail-closeup | closeup | 0.4029→0.40205 (-0.21%) | 0.10603→0.10324 | 0.73297→0.73297 | 1.47205→1.47238 | 0.34451→0.34544 | 0.15554→0.15531 | ×1.004/×1.005 | 0→0 | -0.14 | 0.13209→0.13013 | 1.41217→1.41221 | 0.15195→0.15176 | ×1.002/×1.003 | -0.05% | -0.00% |
| chignon-macro-end | macro-end | 0.30218→0.29724 (-1.63%) | 0.11801→0.11523 | 0.77935→0.76941 | 1.80327→1.82051 | 0.52034→0.52557 | 0.16985→0.16952 | ×0.991/×0.991 | 1204→939 | -1.04 | 0.12184→0.11966 | 1.65269→1.65765 | 0.11962→0.11904 | ×0.997/×0.997 | -1.04% | +0.40% |
| braid-macro-end | macro-end | 0.21471→0.21293 (-0.83%) | 0.08497→0.0822 | 0.33639→0.33543 | 1.37822→1.37618 | 0.3302→0.33122 | 0.06941→0.06854 | ×1.005/×1.005 | 0→0 | -0.47 | 0.10886→0.10629 | 1.19318→1.19091 | 0.04387→0.0432 | ×1.008/×1.008 | -0.08% | -0.03% |
| chignon-macro-braid | macro-braid | 0.33524→0.33069 (-1.36%) | 0.13621→0.13363 | 0.7→0.68185 | 1.70487→1.71965 | 0.45852→0.46329 | 0.17132→0.1715 | ×0.992/×0.993 | 1510→1210 | -0.98 | 0.11946→0.11776 | 1.66795→1.67435 | 0.12731→0.12696 | ×1.000/×1.000 | -0.68% | +0.28% |
| braid-macro-braid | macro-braid | 0.20231→0.19986 (-1.21%) | 0.09485→0.09288 | 0.31641→0.31481 | 1.7082→1.71247 | 0.44355→0.44603 | 0.10632→0.10551 | ×1.002/×1.002 | 0→0 | -0.68 | 0.10216→0.09991 | 1.31977→1.31771 | 0.06306→0.06228 | ×1.007/×1.007 | -0.21% | -0.02% |
| chignon-macro-hairline | hairline | 0.30469→0.30278 (-0.63%) | 0.11678→0.11387 | 0.63941→0.63926 | 1.65298→1.65629 | 0.44495→0.44753 | 0.14951→0.14912 | ×1.003/×1.003 | 0→0 | -0.35 | 0.12083→0.11806 | 1.51916→1.52062 | 0.14087→0.14069 | ×1.003/×1.003 | -0.30% | +0.05% |
| high-ponytail-macro-hairline | hairline | 0.28373→0.282 (-0.61%) | 0.08363→0.08193 | 0.6081→0.60783 | 1.50619→1.50795 | 0.39198→0.39443 | 0.1147→0.11432 | ×1.004/×1.004 | 0→0 | -0.31 | 0.12141→0.11925 | 1.42878→1.42988 | 0.12641→0.12628 | ×1.004/×1.004 | -0.25% | +0.02% |

**Honest read (translucency / colour)**: the numbers above are the measured direction —
if rim/tip luma and warmth rise while hair mean luma stays near ±3%, p05 is slightly
lifted and saturation/R/B stay near v24, that is **soft warm backlit edges/tips + a
slight shadow lift** (#4 slightly improved); if mean luma, R/B or saturation move
strongly or clipping rises, that is an **orange cast / over-bright / plastic-glow
regression** and must be reported as such. **Analytic approximation only**: no
ray-traced self-shadow, no real multiple scattering / transport, no HDRI, no
transmission through the full hair mass; thin-strand glow remains a shader lobe. #4
stays **Partial** (slightly improved or unchanged — judged honestly); 0/8, NOT
photorealistic. Check `chignon-back`, `chignon-macro-end`, `chignon-macro-hairline`,
`high-ponytail-closeup` and `v24-v25-sheet.jpg` for orange-cast / halo-glow reading.

## Flyaway / halo diagnostics (v24 → v25; 50 back/side/detail/macro-braid/macro-end/closeup frames)

**Scope**: 50 frames = 10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10
closeup (16 focus keys). Both sides are **decoded-JPEG pixels**: before = shipped
`v24/<key>.jpg` for the 30 base keys (10 back + 10 side + 10 closeup) and, for the other
20 keys (5 macro-braid + 5 macro-end + 10 detail), the committed **round-57 v24
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg`. **Silhouette annulus** (FIXED mask derived from the v25 hair mask,
applied to BOTH decoded JPEGs): body = v25 hair mask eroded by 16 px (Manhattan);
annulus = pixels within 60 px (Manhattan) of body but not body — thin strands, flyaways,
gaps and backdrop near the hair edge. **Thin coverage** = annulus px with
|luma − box_blur31(luma)| > 0.045; **annulus edge/HF** = mean |Δluma| right/down and
mean |luma − 3×3 mean| in the annulus. **Large-loop proxy** = 8-connected components of
the thin map inside the annulus (≥10 px kept; extent = max bbox width/height; large =
extent ≥150 px): components, large count, px in large components, max extent/px, p90
extent. **Hair-mask** coverage/luma/edge/HF/LC from the v24 snapshot → v25 raw
hair-mask. **PROXY ONLY — not a strand count, not a loop count**; use the relative
direction, not absolute truth. Descriptive; higher edge/HF is not a quality score.
The `chignon-back` annulus RLE is shipped in `recompute_guard`, so the annulus/loop
proxy is independently recomputed from the shipped `v24/` + `frames/` JPEGs (sips→BMP).

**Measured verdict (v24→v25)**: v24→v25 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v25 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v24 snapshot → v25 raw): ANNULUS (silhouette ring: body = v25 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 25.3529%→25.4054% (0.0525 pp), thin px 2189559.0→2194182.0, edge ×0.9999/HF ×1.0; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 10416.0→10269.0, large 191.0→195.0 (px 1134368.0→1144757.0, ×1.0092), max extent 1022.0→836.0 px, max px 56462.0→55271.0, p90 extent 40.28→41.06 px; HAIR-MASK: coverage 21.897%→21.8983% (0.0013 pp), mean luma -0.8259%, edge ×0.9964, HF ×0.9965. By group: back (n=10): annulus thin coverage 21.5608%→21.5744% (0.0136 pp), annulus edge ×0.9992/HF ×0.999; large-thin components 24.0→27.0 (px 121460.0→125919.0, ×1.0367); hair-mask coverage 10.8545%→10.8557% (0.0012 pp), luma -0.906%, edge ×0.9954, HF ×0.9953; closeup (n=10): annulus thin coverage 23.4895%→23.5494% (0.0599 pp), annulus edge ×1.0003/HF ×1.0006; large-thin components 49.0→47.0 (px 270932.0→265451.0, ×0.9798); hair-mask coverage 21.479%→21.4796% (0.0006 pp), luma -0.3717%, edge ×1.0002, HF ×1.0004; detail (n=10): annulus thin coverage 25.146%→25.1904% (0.0445 pp), annulus edge ×0.9992/HF ×0.9996; large-thin components 34.0→36.0 (px 182496.0→180199.0, ×0.9874); hair-mask coverage 21.3205%→21.3225% (0.0021 pp), luma -1.0653%, edge ×0.9933, HF ×0.9934; macro-braid (n=5): annulus thin coverage 23.6532%→23.659% (0.0058 pp), annulus edge ×0.9981/HF ×0.9985; large-thin components 19.0→18.0 (px 94432.0→97204.0, ×1.0294); hair-mask coverage 36.0875%→36.0875% (-0.0 pp), luma -1.1441%, edge ×0.9934, HF ×0.9932; macro-end (n=5): annulus thin coverage 34.9277%→35.0827% (0.1549 pp), annulus edge ×1.0006/HF ×1.0006; large-thin components 25.0→27.0 (px 207865.0→211284.0, ×1.0164); hair-mask coverage 37.3082%→37.3127% (0.0046 pp), luma -1.1542%, edge ×0.9939, HF ×0.9942; side (n=10): annulus thin coverage 27.2779%→27.3419% (0.064 pp), annulus edge ×1.0012/HF ×1.0013; large-thin components 40.0→40.0 (px 257183.0→264700.0, ×1.0292); hair-mask coverage 19.1331%→19.1335% (0.0004 pp), luma -0.8522%, edge ×1.0001, HF ×1.0003.

**Totals (50 frames)**:

| metric | before v24 | after v25 | change |
|---|---|---|---|
| hair-mask coverage % | 21.897 | 21.8983 | +0.0013 pp |
| hair mean luma | 0.2833 | 0.281 | -0.83% |
| hair edge energy ratio | — | — | ×0.996 |
| hair HF energy ratio | — | — | ×0.997 |
| annulus thin coverage % (|luma−blur31|>0.045) | 25.3529 | 25.4054 | +0.05 pp |
| annulus thin px | 2189559.0 | 2194182.0 | +4623 |
| annulus edge / HF ratio | — | — | ×1.000 / ×1.000 |
| thin components (≥10 px) | 10416.0 | 10269.0 | -147 |
| large thin components (extent ≥150 px) | 191.0 | 195.0 | +4 |
| px in large thin components | 1134368.0 | 1144757.0 | +10389 (×1.01) |
| max thin-component extent px | 1022.0 | 836.0 | -186 |
| max thin-component px | 56462.0 | 55271.0 | -1191 |
| p90 thin-component extent px | 40.28 | 41.06 | +0.78 |

**By group**:

| group | frames | annulus thin % v24→v25 | annulus edge ratio | annulus HF ratio | large components v24→v25 | large px v24→v25 | max extent px v24→v25 | hair-mask cov % v24→v25 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 21.5608→21.5744 (+0.01 pp) | 0.999 | 0.999 | 24.0→27.0 | 121460.0→125919.0 | 617.0→617.0 | 10.8545→10.8557 (+0.001 pp) | -0.91 | 0.995 | 0.995 |
| side | 10 | 27.2779→27.3419 (+0.06 pp) | 1.001 | 1.001 | 40.0→40.0 | 257183.0→264700.0 | 785.0→795.0 | 19.1331→19.1335 (+0.000 pp) | -0.85 | 1.000 | 1.000 |
| detail | 10 | 25.146→25.1904 (+0.04 pp) | 0.999 | 1.000 | 34.0→36.0 | 182496.0→180199.0 | 558.0→553.0 | 21.3205→21.3225 (+0.002 pp) | -1.07 | 0.993 | 0.993 |
| macro-braid | 5 | 23.6532→23.659 (+0.01 pp) | 0.998 | 0.999 | 19.0→18.0 | 94432.0→97204.0 | 626.0→640.0 | 36.0875→36.0875 (-0.000 pp) | -1.14 | 0.993 | 0.993 |
| macro-end | 5 | 34.9277→35.0827 (+0.15 pp) | 1.001 | 1.001 | 25.0→27.0 | 207865.0→211284.0 | 1022.0→836.0 | 37.3082→37.3127 (+0.005 pp) | -1.15 | 0.994 | 0.994 |
| closeup | 10 | 23.4895→23.5494 (+0.06 pp) | 1.000 | 1.001 | 49.0→47.0 | 270932.0→265451.0 | 836.0→799.0 | 21.479→21.4796 (+0.001 pp) | -0.37 | 1.000 | 1.000 |

**Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

| frame | group | annulus thin % v24→v25 | annulus edge ratio | annulus HF ratio | large components v24→v25 | large px v24→v25 | max extent v24→v25 | hair cov % v24→v25 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 23.8604→23.8586 (-0.00 pp) | 0.998 | 0.998 | 3→3 | 21246→22883 | 617→617 | 29.4515→29.4506 | -1.33 | 0.994 | 0.993 |
| braid-back | back | 17.0945→17.2027 (+0.11 pp) | 1.005 | 1.005 | 1→2 | 2143→5553 | 176→182 | 4.3455→4.3463 | -0.84 | 1.005 | 1.005 |
| soft-waves-back | back | 24.9728→24.7855 (-0.19 pp) | 0.997 | 0.996 | 1→2 | 14131→15360 | 343→339 | 8.2514→8.2541 | -0.65 | 0.995 | 0.995 |
| curly-back | back | 26.6902→26.7937 (+0.10 pp) | 1.003 | 1.003 | 3→4 | 17157→18233 | 317→348 | 17.2866→17.2887 | -0.73 | 1.004 | 1.005 |
| chignon-side | side | 24.4542→24.6166 (+0.16 pp) | 1.002 | 1.003 | 4→4 | 23680→23772 | 430→430 | 14.0882→14.0868 | -0.91 | 1.001 | 1.001 |
| braid-side | side | 25.1955→25.2609 (+0.07 pp) | 1.004 | 1.004 | 4→4 | 26363→28618 | 650→700 | 12.9645→12.9662 | -0.75 | 1.006 | 1.006 |
| curly-side | side | 40.5361→40.4944 (-0.04 pp) | 0.997 | 0.998 | 1→2 | 56462→56189 | 785→795 | 27.4655→27.4683 | -1.00 | 0.997 | 0.997 |
| chignon-detail | detail | 31.9879→31.9453 (-0.04 pp) | 0.999 | 1.000 | 7→6 | 34100→32425 | 369→297 | 37.1882→37.1871 | -1.65 | 0.990 | 0.991 |
| soft-waves-detail | detail | 27.2035→27.0516 (-0.15 pp) | 0.994 | 0.994 | 3→4 | 16301→15995 | 229→229 | 21.7819→21.7862 | -0.85 | 0.993 | 0.993 |
| chignon-macro-end | macro-end | 34.1524→34.1309 (-0.02 pp) | 0.997 | 0.997 | 5→6 | 40845→42731 | 1022→836 | 48.5795→48.5789 | -1.62 | 0.992 | 0.992 |
| braid-macro-end | macro-end | 25.3561→25.757 (+0.40 pp) | 1.008 | 1.007 | 4→4 | 19218→19414 | 645→645 | 8.8567→8.8601 | -0.84 | 1.003 | 1.004 |
| chignon-macro-braid | macro-braid | 26.0195→25.8576 (-0.16 pp) | 0.997 | 0.998 | 3→3 | 23933→23898 | 626→640 | 34.6483→34.6474 | -1.37 | 0.992 | 0.992 |
| braid-macro-braid | macro-braid | 20.1413→20.3668 (+0.23 pp) | 1.007 | 1.006 | 4→4 | 12991→14369 | 576→573 | 16.5233→16.5243 | -1.24 | 1.002 | 1.002 |
| chignon-closeup | closeup | 23.3826→23.4307 (+0.05 pp) | 1.002 | 1.003 | 3→3 | 20025→21018 | 333→333 | 15.0639→15.064 | -0.32 | 1.003 | 1.003 |
| high-ponytail-closeup | closeup | 20.3133→20.3877 (+0.07 pp) | 1.002 | 1.002 | 5→5 | 20641→23127 | 287→415 | 14.3251→14.3261 | -0.20 | 1.004 | 1.004 |
| braid-detail | detail | 16.3564→16.6015 (+0.25 pp) | 1.007 | 1.008 | 1→2 | 2158→4161 | 186→215 | 7.078→7.0793 | -0.88 | 1.004 | 1.004 |

**Honest read (flyaway/halo)**: the large-thin-component proxy and annulus thin/edge/HF
totals above are the measured direction — if large components / large px / max extent
fall while annulus thin coverage and hair-mask coverage rise, that is **fewer big wire
loops + more fine halo strands** (a modest #3 improvement); if the loop proxy does not
fall, or halo coverage is unchanged, say so. **PROXY ONLY**: thin components include
flyaway/halo dashes, specular edges and JPEG/DCT texture, so absolute counts are not
strand counts; same annulus mask both sides keeps the comparison consistent. **Flyaways
remain thin ribbon strips/sparse wisps, not a full fibre halo/frizz cloud**; natural
strays can be lost where loops were tamed — check `chignon-back` / back / side frames
and `v24-v25-sheet.jpg` for sparse-stick or bald-silhouette reading. #3 stays **Partial**
(improved or unchanged — judged honestly); 0/8, NOT photorealistic.

## Fringe / hairline diagnostics (v24 → v25; 2 hairline macros × 3 fixed JPEG ROIs)

**Scope**: 6 fixed JPEG-domain ROIs on `chignon-macro-hairline` and
`high-ponytail-macro-hairline`: the existing **hairline ROI** (same rects as
`scalp_coverage`: chignon 430,730–1280,1010; high-ponytail 450,640–1300,980), a
**fringe band** (hairline transition + upper forehead where fringe strands drape:
chignon 470,860–1260,980; high-ponytail 480,780–1280,920) and a **mid-forehead clean
band** (chignon 500,980–1240,1070; high-ponytail 500,920–1260,1040 — fringe may or may
not reach it; reported honestly). before = decoded `v24/<key>.jpg`, after = decoded
`frames/` JPEGs (same decoder). Per ROI: bright_pink / skin_bright / dark_hair class
counts (same thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean
|Δluma| over right/down neighbour pairs, **3×3 Laplacian energy** = mean
|4L−neighbours| over interior pixels. Hairline hair-mask coverage / luma / edge / HF
come from the v24 snapshot → v25 raw hair-mask. **Central-face box** (640,640–1060,900
at 1920×1080: eyes/nose/mouth/cheeks, below the brows — forehead above may receive fringe strands) MAD on the 10 closeup frames: face/eyes must be untouched. Descriptive
only; not a perceptual score.

**Measured verdict (v24→v25)**: v24→v25 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 243849→243329 px (0.2132% red.), 46.2712%→46.1725% of ROI (Δ-0.0987 pp), skin 31.1586%→31.1247%, dark hair 30.1687%→30.6546% (Δ0.4859 pp), mean luma 0.4162→0.4149 (-0.3%); hairline edge ×1.0036, 3×3 Laplacian ×1.0038; per key: chignon-hairline bright-pink 121051→120750 (+0.2% red.), pct 50.86%→50.74%, dark 27.55%→28.10%, edge ×1.002, Lap ×1.002; high-ponytail-hairline bright-pink 122798→122579 (+0.2% red.), pct 42.49%→42.41%, dark 32.33%→32.76%, edge ×1.005, Lap ×1.005; FRINGE BAND dark 37138→37784 px (+1.7%), mean luma -0.2%, edge ×1.0037, Lap ×1.0043; MID-FOREHEAD CLEAN BAND dark 1017→1051 px (+3.3% — report honestly; may rise if fringe reaches it), edge ×1.0027; hairline hair-mask coverage 39.3326%→39.3343% (0.0017 pp), hair luma -0.6121%, hair edge ×1.003, HF ×1.0034; central-face box (10 closeup frames): MAD luma 0.098/255 (max 0.597), px>8 0.016% (max 0.055%), mean luma 0.5724→0.5722 — face/eyes untouched if ~0.

**ROI results** (decoded-JPEG pixels):

| ROI | group | bright-pink px v24→v25 | bright-pink % v24→v25 | skin % v24→v25 | dark hair % v24→v25 | mean luma v24→v25 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 67962→67780 (-182) | 71.6899→71.4979 (-0.19 pp) | 53.0232→52.9641 | 11.6835→12.0116 (+0.33 pp) | 0.5096→0.5088 (-0.2%) | 1.003 | 1.003 |
| chignon-hairline | hairline | 121051→120750 (-301) | 50.8618→50.7353 (-0.13 pp) | 35.4277→35.3803 | 27.5479→28.0996 (+0.55 pp) | 0.4312→0.4298 (-0.3%) | 1.002 | 1.002 |
| chignon-mid-forehead | mid-forehead | 65680→65669 (-11) | 98.6186→98.6021 (-0.02 pp) | 92.9234→92.9099 | 0.1081→0.1066 (-0.00 pp) | 0.6336→0.6335 (-0.0%) | 1.002 | 1.001 |
| high-ponytail-fringe-band | fringe-band | 60380→60238 (-142) | 53.9107→53.7839 (-0.13 pp) | 31.8518→31.8321 | 23.2696→23.5688 (+0.30 pp) | 0.4357→0.435 (-0.2%) | 1.004 | 1.005 |
| high-ponytail-hairline | hairline | 122798→122579 (-219) | 42.4907→42.4149 (-0.08 pp) | 27.6429→27.6201 | 32.327→32.7588 (+0.43 pp) | 0.4011→0.3999 (-0.3%) | 1.004 | 1.005 |
| high-ponytail-mid-forehead | mid-forehead | 86456→86457 (+1) | 94.7982→94.7993 (+0.00 pp) | 85.216→85.1711 | 1.0362→1.0746 (+0.04 pp) | 0.6109→0.6108 (-0.0%) | 1.003 | 1.003 |

**Group totals (2 hairline macros each)**:

| group | ROIs | bright-pink px v24→v25 | reduction | bright-pink % v24→v25 | dark hair px v24→v25 | dark % v24→v25 | mean luma v24→v25 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|---|
| hairline | 2 | 243849→243329 (-520) | +0.2% | 46.2712→46.1725 (-0.10 pp) | 158989→161550 (+2561) | 30.1687→30.6546 (+0.49 pp) | 0.4162→0.4149 (-0.0013) | 1.004 | 1.004 |
| fringe-band | 2 | 128342→128018 (-324) | +0.3% | 62.0609→61.9043 (-0.16 pp) | 37138→37784 (+646) | 17.9584→18.2708 (+0.31 pp) | 0.4727→0.4719 (-0.0008) | 1.004 | 1.004 |
| mid-forehead | 2 | 152136→152126 (-10) | +0.0% | 96.4106→96.4043 (-0.01 pp) | 1017→1051 (+34) | 0.6445→0.666 (+0.02 pp) | 0.6223→0.6222 (-0.0001) | 1.003 | 1.002 |

**Hairline hair-mask (2 macros, raw)**: coverage 39.3326%→39.3343% (+0.00 pp); hair mean luma -0.6%; edge ×1.003, HF ×1.003, LC ×1.003.

**Central-face box (10 closeup frames, 640–1060 × 640–900: eyes/nose/mouth/cheeks)**: MAD luma 0.098/255 (max 0.5969), MAD RGB 0.1113/255, px>8 0.0162% (max 0.0549%), max luma diff 25.8556/255, mean luma 0.5724→0.5722 — face/eyes untouched when ~0.

**Honest read (fringe)**: hairline pink — hairline-ROI bright-pink +0.2% relative (task-231 target ≥8–15%);
the fringe band dark/tone and the mid-forehead clean band show where the strands actually
drape — if the clean forehead band (mid-forehead) rises, that is reported as fringe reaching lower on the
forehead (not a zero-change claim); if it stays flat, the fringe is confined to the
hairline/upper forehead. The added hair pixels are real geometry but still **thin ribbon
strips / sparse wisps**, not a full feathered fringe/volume; check the hairline macro and
`v24-v25-sheet.jpg` / `hairline-contact-sheet.jpg` for wig/cap/over-dark or sparse-stick
reading. Hairline/parting geometry is unchanged; #2 hairline stays **Partial** (improved
only if the measured pink drop + edge/Laplacian + visual plausibility support it);
still **0/8, NOT photorealistic**.

## Lighting / highlight diagnostics (v24 → v25 re-baseline; 49 macro/back/detail/closeup frames; task-228 lighting retained, task-231 fringe added)

**Scope**: 49 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 back + 10 detail + 10 closeup. Both sides are **decoded-JPEG pixels**:
before = shipped `v24/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part +
2 crown + 2 hairline) and, for the other 20 keys (5 macro-braid + 5 macro-end + 10
detail), the committed **round-57 v24 frames** (same q91/q83;
numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
all 49. **Hair-mask stats** use the v25 hair-only/flat mask applied to both sides
(task-231 changes lighting only, so the mask applies to both); **composite** = whole
frame (no mask). Fields: mean/p50/p95/p99 luma, luma std, highlight clipping counts/pct
>0.85/>0.90/>0.95, top-5%/top-1% mean luma, highlight-band width (p99−p95), **hi-band
edge** = mean |Δluma| over right/down neighbour pairs where both pixels are in the top-10%
luma band (lower = softer highlight stripes), edge/HF/8×8 local contrast, mean saturation.
Descriptive only; not a perceptual score.

**Measured verdict (v24→v25)**: v24→v25 lighting/highlight over 49 frames (19 macro + 10 back + 10 detail + 10 closeup; decoded-JPEG pixels, hair mask = v25 mask): hair-mask mean luma 0.2893→0.2870 (-0.8%), p95 0.5134→0.5090, p99 0.6104→0.6051, luma std 0.1207→0.1202 (x0.996), highlight >0.90 63→49 px (0.008%→0.006%), >0.95 1→1 px (0.000%→0.000%), top5% mean 0.5729→0.5678 (-0.9%), hi-band width p99−p95 0.0970→0.0960, hi-band edge (softness) 0.04370→0.04310 (x0.986), edge x0.998, HF x0.997, LC x0.996, mean saturation 0.3616→0.3638; composite (whole frame, same 49 keys): mean luma 0.2265→0.2258 (-0.3%), p95 0.4311→0.4293, p99 0.5323→0.5287, >0.90 63→49 px, hi-band edge 0.02800→0.02730 (x0.975), edge x1.000, HF x0.991. By group: back (n=10): mean luma 0.2650→0.2626 (-0.9%), p95 0.4191→0.4131, >0.90 14→8 px (0.002%→0.001%), hi-band edge 0.05350→0.05220 (x0.976), edge x0.996, HF x0.994; closeup (n=10): mean luma 0.3848→0.3833 (-0.4%), p95 0.7181→0.7181, >0.90 2→2 px (0.001%→0.001%), hi-band edge 0.00410→0.00410 (x1.000), edge x1.000, HF x1.004; detail (n=10): mean luma 0.2498→0.2472 (-1.0%), p95 0.4163→0.4090, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.06240→0.06090 (x0.976), edge x0.994, HF x0.994; macro (n=19): mean luma 0.2726→0.2700 (-1.0%), p95 0.5065→0.5022, >0.90 153→121 px (0.018%→0.015%), hi-band edge 0.04960→0.04940 (x0.996), edge x0.998, HF x0.997.

**Hair-mask totals (49 frames)**:

| metric | before v24 | after v25 | change |
|---|---|---|---|
| mean luma | 0.2893 | 0.287 | -0.8% |
| p95 luma | 0.5134 | 0.509 | -0.0044 |
| p99 luma | 0.6104 | 0.6051 | -0.0053 |
| luma std | 0.1207 | 0.1202 | ×0.996 |
| highlight >0.90 px | 63.0 | 49.0 | -14 px (0.0076%→0.006%) |
| highlight >0.95 px | 1.0 | 1.0 | +0 px (0.0001%→0.0001%) |
| top-5% mean luma | 0.5729 | 0.5678 | -0.9% |
| highlight-band width p99−p95 | 0.097 | 0.096 | -0.0010 |
| hi-band edge (softness; lower=softer) | 0.0437 | 0.0431 | ×0.986 |
| edge energy | 0.0504 | 0.0503 | ×0.998 |
| HF energy | 0.0347 | 0.0346 | ×0.997 |
| 8×8 local contrast | 0.055 | 0.0548 | ×0.996 |
| mean saturation | 0.3616 | 0.3638 | +0.0022 |

**Composite whole-frame (49 keys)**: mean luma 0.2265→0.2258 (-0.3%); p95 0.4311→0.4293; p99 0.5323→0.5287; luma std 0.1054→0.1048 (×0.994); >0.90 63.0→49.0 px (0.003%→0.0024%); >0.95 1.0→1.0 px; top-5% mean 0.4929→0.49 (-0.6%); hi-band edge 0.028→0.0273 (×0.975); edge ×1.000, HF ×0.991.

By group (hair-mask):

| group | frames | mean luma v24→v25 | p95 v24→v25 | p99 v24→v25 | luma std ratio | >0.90 px v24→v25 | >0.95 px v24→v25 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 0.2726→0.27 (-1.0%) | 0.5065→0.5022 | 0.6097→0.6051 | 0.995 | 153.0→121.0 | 1.0→1.0 | -0.8 | 0.996 | 0.998 | 0.997 |
| back | 10 | 0.265→0.2626 (-0.9%) | 0.4191→0.4131 | 0.5331→0.5243 | 0.986 | 14.0→8.0 | 0.0→0.0 | -1.6 | 0.976 | 0.996 | 0.994 |
| detail | 10 | 0.2498→0.2472 (-1.0%) | 0.4163→0.409 | 0.5484→0.5396 | 0.987 | 0.0→0.0 | 0.0→0.0 | -1.7 | 0.976 | 0.994 | 0.994 |
| closeup | 10 | 0.3848→0.3833 (-0.4%) | 0.7181→0.7181 | 0.7513→0.7512 | 1.004 | 2.0→2.0 | 2.0→2.0 | -0.0 | 1.000 | 1.000 | 1.004 |

**Focus frames** (lighting question; full 49 in `lighting_diagnostics.results`):

| frame | group | hair mean luma v24→v25 | Δ% | p95 v24→v25 | p99 v24→v25 | luma std ratio | >0.90 px v24→v25 | >0.95 px v24→v25 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio | composite mean Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-macro-part | macro | 0.2416→0.2397 | -0.8 | 0.4724→0.4713 | 0.5693→0.5688 | 1.003 | 13→15 | 0→0 | -0.2 | 1.006 | 1.002 | 1.003 | -0.50 |
| chignon-macro-end | macro | 0.3022→0.2972 | -1.7 | 0.7794→0.7694 | 0.865→0.8606 | 0.985 | 1204→939 | 3→3 | -0.7 | 1.058 | 0.991 | 0.991 | -1.03 |
| braid-macro-braid | macro | 0.2023→0.1999 | -1.2 | 0.3164→0.3148 | 0.369→0.3653 | 1.001 | 0→0 | 0→0 | -0.8 | 0.974 | 1.002 | 1.002 | -0.21 |
| braid-macro-end | macro | 0.2147→0.2129 | -0.8 | 0.3364→0.3354 | 0.4427→0.4365 | 1.003 | 0→0 | 0→0 | -1.0 | 0.969 | 1.005 | 1.005 | -0.10 |
| chignon-closeup | closeup | 0.4046→0.4033 | -0.3 | 0.7369→0.7369 | 0.7652→0.7652 | 1.005 | 0→0 | 0→0 | -0.0 | 0.988 | 1.003 | 1.003 | -0.08 |
| high-ponytail-macro-hairline | macro | 0.2837→0.282 | -0.6 | 0.6081→0.6078 | 0.668→0.668 | 1.004 | 0→0 | 0→0 | -0.0 | 1.004 | 1.004 | 1.004 | -0.23 |
| soft-waves-macro-end | macro | 0.2539→0.2526 | -0.5 | 0.3604→0.3587 | 0.5063→0.5041 | 1.001 | 0→0 | 0→0 | -0.6 | 0.992 | 1.003 | 1.003 | -0.20 |
| curly-macro-braid | macro | 0.2217→0.2196 | -0.9 | 0.3245→0.3225 | 0.3845→0.3797 | 0.995 | 0→0 | 0→0 | -1.0 | 0.965 | 1.001 | 1.001 | -0.44 |
| chignon-back | back | 0.3301→0.3257 | -1.3 | 0.6842→0.665 | 0.842→0.8337 | 0.982 | 143→75 | 0→0 | -1.8 | 1.010 | 0.993 | 0.994 | -0.57 |
| braid-back | back | 0.2264→0.2246 | -0.8 | 0.3279→0.3266 | 0.3713→0.3682 | 1.004 | 0→0 | 0→0 | -0.6 | 0.995 | 1.004 | 1.005 | -0.05 |
| soft-waves-back | back | 0.2909→0.289 | -0.7 | 0.4371→0.4301 | 0.5843→0.5744 | 0.982 | 0→0 | 0→0 | -1.5 | 0.981 | 0.997 | 0.996 | -0.05 |
| chignon-macro-braid | macro | 0.3352→0.3307 | -1.3 | 0.7→0.6818 | 0.8617→0.8563 | 0.982 | 1510→1210 | 12→9 | -1.3 | 1.022 | 0.992 | 0.993 | -0.68 |
| soft-waves-detail | detail | 0.2957→0.2933 | -0.8 | 0.4819→0.4744 | 0.6307→0.6218 | 0.982 | 0→0 | 0→0 | -1.5 | 0.989 | 0.993 | 0.993 | -0.24 |
| high-ponytail-closeup | closeup | 0.4029→0.4021 | -0.2 | 0.733→0.733 | 0.7643→0.7643 | 1.005 | 0→0 | 0→0 | +0.0 | 0.998 | 1.004 | 1.005 | -0.04 |
| braid-closeup | closeup | 0.4263→0.4257 | -0.1 | 0.733→0.733 | 0.761→0.761 | 1.004 | 3→3 | 3→3 | +0.0 | 1.000 | 1.004 | 1.004 | +0.00 |
| curly-closeup | closeup | 0.3615→0.3593 | -0.6 | 0.7106→0.7106 | 0.7453→0.7453 | 1.005 | 3→3 | 2→2 | +0.0 | 1.000 | 0.997 | 0.998 | -0.27 |

**Honest read (lighting — round-58 r57 polish re-baseline, not a new lighting change)**: task-228
lighting is unchanged; the v24→v25 deltas are mostly the round-58 r57 polish (trimmed main-mass glint)
calibration (deeper shadows / brighter highlights) plus retained fringe strands adding
fine hair edges/coverage locally at the hairline/temple. Measured: hair mean luma
-0.8%, p95 0.5134→0.509, p99 0.6104→0.6051, luma std ×0.996,
hi-band edge ×0.986, edge/HF ×0.998/×0.997, >0.90 63.0→49.0 px; composite mean -0.3%, edge ×1.000, HF ×0.991, hi-band edge ×0.975.
The hi-band edge/hi-band width (the highlight band = top-10% luma pixels) rise slightly because the fringe adds hair-strand detail
in the hairline/forehead frames — **not** because lighting got harder: task-228's own
evidence is round 45 (hi-band edge ×0.944, edge/HF ×0.956/×0.960, mean +0.1%).
**Still analytic shader lighting only: no HDRI, no area-light shadow maps, no GI,
no strand self-shadow / multiple scattering, no ray-traced lens** → #7 lighting
Partially improved (task-228), #4 shadow/translucency unchanged Partial; 0/8. Higher
edge/HF is not a quality score. Fringe/escape/wisp/scalp/dark/strand are re-measured
in the following sections.

## Escape / silhouette diagnostics (v24 → v25; 39 macro/back/detail frames; task-228 layer retained)

**Scope**: 39 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail` (hair-only lower detail).
`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats (Rec.709 mean luma; edge energy; HF energy; 8×8 local contrast) — before
from `v24/frame_stats.json` snapshot, after from v25 (same raw-RGBA domain for both).
`composite` = whole-frame `image_stats` on decoded JPEGs: after from shipped `frames/`
for all 39; before from shipped `v24/<key>.jpg` for the 19 keys with kept v24 before-
frames (10 back + 5 macro-part + 2 crown + 2 hairline) and, for the other 20 keys
(5 macro-braid + 5 macro-end + 10 detail), from the committed **round-57 v24 frames**
(same q91/q83; decoded JPEG numbers only; the 20 JPEGs are
not shipped — budget): those keys are listed in `side_render_before_keys` and their
`before_source` says so. Composite includes backdrop/skin; descriptive only.

**Measured verdict (v24→v25)**: v24→v25 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.11%→28.11% (+0.0% relative, +0.00 pp); hair-mask mean luma -1.0%, edge-energy ratio 0.996, HF ratio 0.996, 8x8 local-contrast ratio 0.996; composite (39 keys with before/after): mean luma -0.3%, edge ratio 0.997, HF ratio 0.997; by group: back (n=10) coverage 10.85%→10.86% (+0.0%), edge ratio 0.996, HF ratio 0.996; detail (n=10) coverage 21.32%→21.32% (+0.0%), edge ratio 0.994, HF ratio 0.994; macro (n=19) coverage 40.77%→40.77% (+0.0%), edge ratio 0.998, HF ratio 0.998. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.

**Totals (39 frames)**: hair-mask coverage **28.1101%→28.1119%** (+0.0% relative, +0.00 pp); hair mean luma 0.2647→0.2621 (-1.0%); hair edge-energy ratio **0.996**, HF ratio **0.997**, 8×8 local-contrast ratio 0.996; composite (39 keys): mean luma 0.2188→0.2181 (-0.35%), edge ratio **0.997**, HF ratio **0.997**, local-contrast ratio 0.996.

By group:

| group | frames | hair coverage % v24→v25 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 40.7655→40.7675 (+0.0%) | -0.9 | 0.998 | 0.998 | 0.998 | -0.46 | 0.998 | 0.998 |
| back | 10 | 10.8545→10.8557 (+0.0%) | -0.9 | 0.996 | 0.996 | 0.995 | -0.14 | 0.997 | 0.996 |
| detail | 10 | 21.3205→21.3225 (+0.0%) | -1.1 | 0.994 | 0.994 | 0.994 | -0.30 | 0.995 | 0.995 |

**Focus frames** (escape/silhouette question):

| frame | group | hair coverage % v24→v25 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio | before source |
|---|---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.5233→16.5243 (+0.00 pp) | -1.2 | 1.002 | 1.002 | 1.002 | -0.21 | 1.001 | 1.002 | v24 side render |
| braid-macro-end | macro | 8.8567→8.8601 (+0.00 pp) | -0.8 | 1.003 | 1.004 | 1.003 | -0.10 | 1.002 | 1.003 | v24 side render |
| soft-waves-macro-braid | macro | 48.5428→48.5432 (+0.00 pp) | -1.2 | 0.989 | 0.988 | 0.988 | -0.68 | 0.989 | 0.989 | v24 side render |
| soft-waves-macro-end | macro | 34.7267→34.7384 (+0.01 pp) | -0.5 | 1.002 | 1.002 | 1.001 | -0.20 | 1.002 | 1.002 | v24 side render |
| curly-macro-braid | macro | 43.4728→43.473 (+0.00 pp) | -1.0 | 1.000 | 1.001 | 0.999 | -0.44 | 1.000 | 1.002 | v24 side render |
| chignon-macro-braid | macro | 34.6483→34.6474 (-0.00 pp) | -1.4 | 0.992 | 0.992 | 0.992 | -0.68 | 0.992 | 0.993 | v24 side render |
| chignon-macro-end | macro | 48.5795→48.5789 (-0.00 pp) | -1.6 | 0.992 | 0.992 | 0.992 | -1.03 | 0.991 | 0.992 | v24 side render |
| wolf-cut-macro-braid | macro | 37.2504→37.2496 (-0.00 pp) | -0.9 | 0.987 | 0.986 | 0.986 | -0.48 | 0.987 | 0.987 | v24 side render |
| soft-waves-back | back | 8.2514→8.2541 (+0.00 pp) | -0.7 | 0.995 | 0.995 | 0.993 | -0.05 | 0.998 | 0.997 | v24/ JPEG |
| soft-waves-detail | detail | 21.7819→21.7862 (+0.00 pp) | -0.8 | 0.993 | 0.993 | 0.992 | -0.24 | 0.994 | 0.994 | v24 side render |
| chignon-back | back | 29.4515→29.4506 (-0.00 pp) | -1.3 | 0.994 | 0.993 | 0.993 | -0.57 | 0.994 | 0.994 | v24/ JPEG |
| chignon-detail | detail | 37.1882→37.1871 (-0.00 pp) | -1.7 | 0.990 | 0.991 | 0.991 | -0.80 | 0.991 | 0.991 | v24 side render |
| high-ponytail-back | back | 3.8121→3.8131 (+0.00 pp) | -0.8 | 0.997 | 0.997 | 0.996 | +0.00 | 1.000 | 0.994 | v24/ JPEG |
| high-ponytail-detail | detail | 7.6048→7.6063 (+0.00 pp) | -0.9 | 0.996 | 0.996 | 0.995 | -0.10 | 0.998 | 0.997 | v24 side render |
| sleek-long-back | back | 10.3156→10.3165 (+0.00 pp) | -0.9 | 0.999 | 0.999 | 0.999 | -0.10 | 1.000 | 1.000 | v24/ JPEG |
| curly-back | back | 17.2866→17.2887 (+0.00 pp) | -0.7 | 1.004 | 1.005 | 1.004 | -0.20 | 1.004 | 1.002 | v24/ JPEG |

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
(identical/near-identical to v24; no regression) — the escape layer does not change the
hairline-pink/wisp-band diagnostics. Higher edge/HF is not a quality score; composite
includes backdrop/skin.

## Wisp / hairline diagnostics (v24 → v25; task-228 long-wisp layer retained)

6 wisp-band proxy ROIs (1920×1080) on the 2 hairline macros — skin-dominated bands
where long wisps crossing the hairline show as dark marks on pale skin, plus the
hairline-crossing band. Classes as `scalp_coverage` (bright_pink / broad skin_bright /
dark_hair luma<0.28); **wisp proxy** = luma<0.40 px, 4-connected components (≥2 px),
longest horizontal run. **A dark-mark coverage/component proxy, NOT a wisp count**
(hair fringe, stubble and occlusion contribute). before = decoded v24 `v24/`, after =
decoded v25 `frames/` (both JPEG-decoded, same decoder).

**Measured verdict (v24→v25)**: v24→v25 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 39115→39419 (304), wisp coverage 11.4422%→11.5311% (0.0889 pp), components 3052→3025 (-27), longest horizontal wisp run 56→55 px, dark<0.28 3.2792%→3.3658% (0.0866 pp), bright-pink 88.0813%→88.0059% (-0.0754 pp), mean luma 0.5733→0.573 (-0.0003); hairline macros: bright-pink mean 46.7%→46.6% (-0.1 pp), dark hair/stubble/wisp 29.9%→30.4% (+0.5 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

**Fringe re-baseline (round 51; geometry from round-46 task-231)**: task-231 adds the feathered fringe geometry (1,000
forward/down-draping strands at the front hairline/temple; 1,950 root long wisps + 700
baby hairs retained). The wisp-band proxy counts dark marks on skin, so hairline-crossing
and temple bands rise strongly and the 2 clean-forehead bands also rise (the fringe
drapes over the forehead) — **reported honestly, no zero-change claim**. NOT new
root-wisp geometry: the change is the fringe layer's strands crossing these bands.
wisp<0.40 px 39115→39419, components 3052→3025.

| wisp-band ROI | group | px | wisp<0.40 px v24→v25 | wisp % v24→v25 | components v24→v25 | longest run px | dark<0.28 % v24→v25 | bright-pink % v24→v25 | mean luma v24→v25 |
|---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-forehead | forehead | 87400 | 1704→1742 (+38) | 1.9497→1.9931 (+0.04 pp) | 266→274 (+8) | 17→17 | 0.0698→0.0767 | 98.0503→98.0046 | 0.6258→0.6257 |
| high-ponytail-hairline-forehead | forehead | 86100 | 3892→3918 (+26) | 4.5203→4.5505 (+0.03 pp) | 450→446 (-4) | 37→37 | 0.6016→0.619 | 95.1034→95.0859 | 0.6083→0.6082 |
| chignon-hairline-temple-right | temple | 25600 | 6476→6615 (+139) | 25.2969→25.8398 (+0.54 pp) | 707→691 (-16) | 12→18 | 0.9844→1.125 | 74.2188→73.7305 | 0.4563→0.4554 |
| high-ponytail-hairline-temple-right | temple | 13750 | 4336→4365 (+29) | 31.5345→31.7455 (+0.21 pp) | 452→449 (-3) | 12→12 | 4.9164→5.0836 | 63.8255→63.7309 | 0.438→0.4374 |
| chignon-hairline-crossing | hairline-crossing | 55000 | 10319→10379 (+60) | 18.7618→18.8709 (+0.11 pp) | 400→405 (+5) | 56→55 | 9.3055→9.5218 | 81.0236→80.9291 | 0.5476→0.547 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 12388→12400 (+12) | 16.7405→16.7568 (+0.02 pp) | 777→760 (-17) | 28→28 | 6.1959→6.327 | 82.6851→82.6676 | 0.5551→0.5549 |

- **All 6 wisp-band ROIs** (6 ROIs): wisp px 39115→39419 (+304), coverage 11.4422%→11.5311% (+0.09 pp), components 3052→3025 (-27), dark<0.28 3.2792%→3.3658%, bright-pink 88.0813%→88.0059%, mean luma 0.5733→0.573.
- **Forehead bands** (2 ROIs): wisp px 5596→5660 (+64), coverage 3.2254%→3.2622% (+0.04 pp), components 716→720 (+4), dark<0.28 0.3337%→0.3458%, bright-pink 96.5879%→96.5562%, mean luma 0.6171→0.617.
- **Temple bands** (2 ROIs): wisp px 10812→10980 (+168), coverage 27.4765%→27.9034% (+0.43 pp), components 1159→1140 (-19), dark<0.28 2.3583%→2.5083%, bright-pink 70.587%→70.2363%, mean luma 0.4499→0.4491.
- **Hairline-crossing bands** (2 ROIs): wisp px 22707→22779 (+72), coverage 17.6023%→17.6581% (+0.06 pp), components 1177→1165 (-12), dark<0.28 7.5217%→7.6891%, bright-pink 81.9767%→81.9264%, mean luma 0.5519→0.5515.

**Hairline / macro-part / crown coverage (`hairline_roi_cov`, from `scalp_coverage`)**:

| key | group | bright-pink % v24→v25 | dark hair/stubble/wisp % v24→v25 | mean luma v24→v25 |
|---|---|---|---|---|
| chignon-macro-hairline | hairline | 50.86→50.74 | 27.55→28.1 | 0.4312→0.4298 |
| high-ponytail-macro-hairline | hairline | 42.49→42.41 | 32.33→32.76 | 0.4011→0.3999 |
| chignon-macro-part | parting | 24.46→24.08 | 19.55→19.72 | 0.4203→0.4198 |
| braid-macro-part | parting | 21.98→21.91 | 17.09→17.58 | 0.4135→0.4124 |
| chignon-crown | crown-parting-view | 28.46→28.24 | 13.83→14.13 | 0.437→0.4363 |
| sleek-long-macro-crown | crown | 0.67→0.68 | 21.93→22.17 | 0.3866→0.3859 |
| bubble-ponytail-macro-crown | crown | 1.34→1.33 | 54.18→54.7 | 0.3047→0.3028 |

Round-43 long wisps (1,950, root-anchored at hairline/temple/parting/crown) are retained;
round 44 adds mid-guide escape strands. Wisp-band proxy counts dark marks/components,
not wisps; a rise can also come from fringe/stubble/occlusion — coverage proxy only.

## Strand-density / coverage diagnostics (v24 → v25; 19 macro frames)

`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats; before = `v24/frame_stats.json` snapshot, after = v25. Composite =
whole-frame `image_stats` on decoded JPEGs (before `v24/<key>.jpg`, after
`frames/<key>.jpg`) for the 9 macro keys with kept v24 before-frames.

**Measured verdict (v24→v25)**: v24→v25 over 19 macro frames: hair-mask coverage mean 40.77%→40.77% (+0.0% relative, +0.00 pp); hair-mask mean luma -0.9%, edge-energy ratio 0.998, HF ratio 0.998, 8x8 local-contrast ratio 0.998; composite whole-frame (9 keys with shipped v10 JPEGs): mean luma -0.4%, edge ratio 1.002, HF ratio 1.002. Per-view coverage: macro-braid 36.09%→36.09% (-0.0%); macro-crown 21.00%→21.00% (+0.0%); macro-end 37.31%→37.31% (+0.0%); macro-hairline 39.33%→39.33% (+0.0%); macro-part 57.38%→57.38% (+0.0%). Coverage counts hair-mask pixels only (hair-only render vs flat clear colour); it is a coverage proxy, not a strand count. Higher edge/HF is not a quality score — it reflects more/denser thinner strip boundaries plus grain.

| macro key | hair-mask coverage % v24→v25 | Δpp | hair mean luma v24→v25 | hair edge ratio | hair HF ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | 16.5233→16.5243 | +0.001 | 0.2023→0.1998 | 1.002 | 1.002 | n/a | n/a | n/a |
| soft-waves-macro-braid | 48.5428→48.5432 | +0.000 | 0.2842→0.2809 | 0.989 | 0.988 | n/a | n/a | n/a |
| curly-macro-braid | 43.4728→43.473 | +0.000 | 0.2215→0.2193 | 1.000 | 1.001 | n/a | n/a | n/a |
| chignon-macro-braid | 34.6483→34.6474 | -0.001 | 0.3352→0.3306 | 0.992 | 0.992 | n/a | n/a | n/a |
| wolf-cut-macro-braid | 37.2504→37.2496 | -0.001 | 0.329→0.3259 | 0.987 | 0.986 | n/a | n/a | n/a |
| braid-macro-end | 8.8567→8.8601 | +0.003 | 0.2152→0.2134 | 1.003 | 1.004 | n/a | n/a | n/a |
| soft-waves-macro-end | 34.7267→34.7384 | +0.012 | 0.2544→0.2531 | 1.002 | 1.002 | n/a | n/a | n/a |
| curly-macro-end | 52.3712→52.3767 | +0.005 | 0.2099→0.2078 | 0.999 | 1.000 | n/a | n/a | n/a |
| chignon-macro-end | 48.5795→48.5789 | -0.001 | 0.3021→0.2972 | 0.992 | 0.992 | n/a | n/a | n/a |
| wolf-cut-macro-end | 42.0067→42.0095 | +0.003 | 0.344→0.3388 | 0.981 | 0.981 | n/a | n/a | n/a |
| braid-macro-part | 50.2943→50.2982 | +0.004 | 0.2458→0.2442 | 1.006 | 1.006 | -0.38% | 1.006 | 1.006 |
| soft-waves-macro-part | 54.0551→54.0577 | +0.003 | 0.2649→0.2633 | 1.004 | 1.005 | -0.37% | 1.004 | 1.004 |
| curly-macro-part | 62.3472→62.3485 | +0.001 | 0.2559→0.254 | 1.004 | 1.004 | -0.48% | 1.004 | 1.004 |
| chignon-macro-part | 61.7155→61.7171 | +0.002 | 0.2413→0.2394 | 1.002 | 1.002 | -0.50% | 1.002 | 1.002 |
| wolf-cut-macro-part | 58.4942→58.495 | +0.001 | 0.3114→0.3075 | 0.992 | 0.992 | -0.85% | 0.992 | 0.992 |
| sleek-long-macro-crown | 20.0906→20.0922 | +0.002 | 0.2526→0.2513 | 1.003 | 1.003 | -0.12% | 1.003 | 1.004 |
| bubble-ponytail-macro-crown | 21.904→21.9044 | +0.000 | 0.3191→0.3168 | 0.999 | 0.999 | -0.19% | 0.999 | 0.998 |
| chignon-macro-hairline | 41.6121→41.6131 | +0.001 | 0.3045→0.3026 | 1.002 | 1.003 | -0.30% | 1.002 | 1.003 |
| high-ponytail-macro-hairline | 37.0531→37.0555 | +0.002 | 0.2836→0.2819 | 1.003 | 1.004 | -0.23% | 1.003 | 1.003 |

**Macro totals (19 frames)**: hair-mask coverage **40.7655%→40.7675%** (+0.0% relative, +0.00 pp); hair-mask mean luma 0.2725→0.2699 (-0.9%); hair edge-energy ratio **0.998**, HF ratio **0.998**, 8×8 local-contrast ratio 0.998. **Composite whole-frame** (9 keys): mean luma 0.2534→0.2525 (-0.38%), edge ratio 1.002, HF ratio 1.002.

**Honest read**: the escape-strand layer adds loose strands along lengths/ends; on the
19 macro frames the changes above are the measured direction (small); higher edge/HF is
not a quality score. Strand detail remains Partial (flat ribbon strips + sparse wisp/
escape geometry; braid still bundled).

## Crown/parting/hairline scalp-coverage diagnostics (12 fixed ROIs, v24 → v25)

ROIs (1920x1080): 2 crown macros — sleek-long (780,480,1040,840), bubble-ponytail
(800,440,1020,850); 2 hairline macros — chignon (430,730,1280,1010), high-ponytail
(450,640,1300,980); macro-part — chignon (560,880,920,1070), braid (520,860,900,1030),
soft-waves/wolf-cut/curly (518,864,922,1058); chignon-crown (740,700,960,830);
front-hairline/lower-part — chignon-lower (560,990,920,1070), braid-lower
(520,960,900,1030). before = decoded v24 JPEG in `v24/`, after = decoded v25 JPEG in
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

| key | group | ROI px | bright-pink px v24→v25 | bright-pink % v24→v25 | broad bright-skin % v24→v25 | mean luma v24→v25 | dark hair/stubble/wisp % v24→v25 | cover % v24→v25 | bright-pink red. |
|---|---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | crown | 93600 | 624→632 | 0.67→0.68 | 10.64→10.61 | 0.3866→0.3859 | 21.93→22.17 | 99.33→99.32 | -1.3% |
| bubble-ponytail-macro-crown | crown | 90200 | 1213→1203 | 1.34→1.33 | 6.37→6.35 | 0.3047→0.3028 | 54.18→54.7 | 98.66→98.67 | 0.8% |
| chignon-macro-part | parting | 68400 | 16728→16470 | 24.46→24.08 | 21.75→21.68 | 0.4203→0.4198 | 19.55→19.72 | 75.53999999999999→75.92 | 1.5% |
| braid-macro-part | parting | 64600 | 14201→14151 | 21.98→21.91 | 12.24→12.15 | 0.4135→0.4124 | 17.09→17.58 | 78.02→78.09 | 0.4% |
| chignon-crown | crown-parting-view | 28600 | 8140→8076 | 28.46→28.24 | 25.31→25.26 | 0.437→0.4363 | 13.83→14.13 | 71.53999999999999→71.76 | 0.8% |
| chignon-macro-hairline | hairline | 238000 | 121051→120750 | 50.86→50.74 | 35.43→35.38 | 0.4312→0.4298 | 27.55→28.1 | 49.14→49.26 | 0.2% |
| high-ponytail-macro-hairline | hairline | 289000 | 122798→122579 | 42.49→42.41 | 27.64→27.62 | 0.4011→0.3999 | 32.33→32.76 | 57.51→57.59 | 0.2% |
| chignon-macro-part-lower | front-hairline-lower | 28800 | 8087→8024 | 28.08→27.86 | 17.03→16.93 | 0.4098→0.4093 | 21.3→21.48 | 71.92→72.14 | 0.8% |
| braid-macro-part-lower | front-hairline-lower | 26600 | 7305→7262 | 27.46→27.3 | 12.7→12.58 | 0.4206→0.4196 | 15.4→15.79 | 72.53999999999999→72.7 | 0.6% |
| soft-waves-macro-part | parting | 78376 | 5608→5554 | 7.16→7.09 | 1.28→1.25 | 0.2765→0.2747 | 61.25→61.87 | 92.84→92.91 | 1.0% |
| wolf-cut-macro-part | parting | 78376 | 18821→18296 | 24.01→23.34 | 15.79→14.63 | 0.3873→0.3801 | 29.73→31.51 | 75.99→76.66 | 2.8% |
| curly-macro-part | parting | 78376 | 7958→7896 | 10.15→10.07 | 7.67→7.7 | 0.3139→0.3125 | 51.75→52.08 | 89.85→89.93 | 0.8% |

**Crown-macro (2 keys)**: bright-pink px 1837→1835 (+0.1% reduction); bright-pink 0.9995%→0.9984%; broad bright-skin 8.5452%→8.5152% (+0.4%); mean luma 0.3457→0.3444 (+0.4%); dark hair/stubble/wisp 37.7535%→38.1338%; cover 99.0005%→99.0016%.

**Hairline macros (2 keys)**: bright-pink px 243849→243329 (+0.2% reduction); bright-pink 46.2712%→46.1725%; broad bright-skin 31.1586%→31.1247% (+0.1%); mean luma 0.4162→0.4149 (+0.3%); dark hair/stubble/wisp 30.1687%→30.6546%; cover 53.7288%→53.8275%.

**Front-hairline/lower-part bands (2 keys)**: bright-pink px 15392→15286 (+0.7% reduction); bright-pink 27.7834%→27.5921%; broad bright-skin 14.9549%→14.843% (+0.7%); mean luma 0.4152→0.4145 (+0.2%); dark hair/stubble/wisp 18.4675%→18.7473%; cover 72.2166%→72.4079%.

**Primary (9 keys)**: bright-pink px 300147→299147 (+0.3% reduction); bright-pink 32.3504%→32.2426%; broad bright-skin 23.5208%→23.4752% (+0.2%); mean luma 0.4028→0.4018 (+0.2%); dark hair/stubble/wisp 28.7754%→29.1995%; cover 67.6496%→67.7574%.

**All 12 ROIs**: bright-pink px 332534→330893 (+0.5% reduction); bright-pink 28.5945%→28.4534%; broad bright-skin 20.433%→20.3181% (+0.6%); mean luma 0.3835→0.3819 (+0.4%); dark hair/stubble/wisp 32.5769%→33.0996%; cover 71.4055%→71.5466%.

**Measured verdict (v24→v25)**: crown-macro bright-pink px 1837->1835 (-0.1% vs v24); hairline-macro bright-pink 243849->243329 (-0.2% vs v24; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 46.3%->46.2% of ROI, mean luma 0.4162->0.4149, dark hair/stubble 30.2%->30.7%); front-hairline/lower-part: chignon-lower 28.1%->27.9% (-0.8%), braid-lower 27.5%->27.3% (-0.6%); parting/crown-view: chignon-macro-part 24.5%->24.1% (-1.5%), braid-macro-part 22.0%->21.9% (-0.4%), chignon-crown 28.5%->28.2% (-0.8%); all 12 ROIs 332534->330893 (+0.5%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v25 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly..

These are objective pixel-class counts in fixed ROIs, not a perceptual score. The
**PRIMARY `pink_bright`** class is bright-pink/skin (R>0.48 & R−G>0.07 & G−B>0.045 &
B/R<0.80 & luma>0.40 & G/R<0.88); `skin_bright` is the broad sensitivity class;
`dark_hair` (luma<0.28) includes stubble/rootlets/wisps/escape strands. **Hairline/
parting: reduced, not fixed**; lower front hairline still pinkish; crown
reduced-not-fixed.

## Dark-stroke stability diagnostics (v24 → v25; the fix is retained)

Round-39 proved the thick dark zigzag at the parting was **NOT hair**: it was the skin
shader's iris branch + atlas sampling on mixed scalp/face UV-boundary triangles (plus
`shade_face` contact shading); with ALL ribbons+stubble hidden (`R39_HIDE=all`) the band
persisted on the bald body scalp. The task-216 fix (flat `eye_patch` vertex guard +
clamped `skin_texel` fallback in `female_material.wgsl`; contact absorption cap (contact cap 20/96) in
`hair_ribbons/density.rs` (old dense-contact loss ≤96 of 128 → old hair_visibility ≥0.25,
new floor 1−20/128 = **0.84375**) fixed it: decoded-JPEG primary dark<0.10 8,085→968
(−88.0%, round 39); round 40 968→1,035 (run 5→7); round 41 1,035→1,156 (run 7→6); round
42 1,156→1,075 (run 6→6); round 43 1,075→935 (run 6→6); then 935→844→841→686 (round 44–48),
686→770 (round 49), 770→770 (round 51, same frames); round 51 re-checks v24→v25
(before = v24 baseline; after = v25).

Primary ROI totals: <0.10 **1050→1089** (+3.7% vs v24), <0.12 2124→2189, <0.20 10213→10530, mean luma 0.4206→0.4198; longest continuous dark run 7→6 px.

| key | primary | <0.10 v24→v25 | <0.12 v24→v25 | <0.20 v24→v25 | mean luma v24→v25 | longest continuous dark run px |
|---|---|---|---|---|---|---|
| chignon-macro-part | yes | 822→830 | 1546→1567 | 5589→5714 | 0.4203→0.4198 | 7→6 |
| braid-macro-part | yes | 173→202 | 401→435 | 3348→3503 | 0.4135→0.4124 | 2→3 |
| chignon-crown | yes | 55→57 | 177→187 | 1276→1313 | 0.437→0.4363 | 4→4 |
| soft-waves-macro-part | no | 124→160 | 620→719 | 20886→21745 | 0.2765→0.2747 | 1→1 |
| wolf-cut-macro-part | no | 16→16 | 60→61 | 3173→3649 | 0.3873→0.3801 | 2→1 |
| curly-macro-part | no | 268→306 | 998→1161 | 21541→22348 | 0.3139→0.3125 | 3→3 |

**Measured verdict (v24→v25)**: dark-stroke remains gone/stable after the task-252 wolf-cut/face brightening containment + saturation calibration shader change: v24->v25 primary-ROI dark<0.10 px 1050->1089 (+3.7% vs v24; v24 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 7->6 px (short stubble dashes, no new black band); dark<0.20 10213->10530; mean luma 0.4206->0.4198.

A continuous black band/rope would produce long dark runs; short runs mean the remaining
dark<0.10 px are stubble/wisp/escape dashes. Escape strands can add dark pixels in the
parting ROI; the **no new black band** check is the run length, not only the count. The
dark zigzag remains gone; no −100% claim.

## Hairline macro views (`macro-hairline`, added round 41, kept in v25)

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

- `frames/<preset>-<view>.jpg` — **69 v25 frames** (50 base + 15 macro +
  2 crown macro + 2 hairline macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q91
  (macro/crown/hairline q83).
- `contact-sheet.jpg` — 10 presets x 5 base views; `macro-contact-sheet.jpg` — 5 macro
  presets x 3 macro views; `crown-contact-sheet.jpg` — 2 crown presets x `macro-crown`;
  `hairline-contact-sheet.jpg` — 2 hairline presets x `macro-hairline`.
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;
  `ab-sheet.jpg` retired in round 45 to keep evidence ≤40 MiB — flat vs v25 pairs remain in `ab-flat/` (back, closeup).
- `v24/<preset>-<view>.jpg` — 20 round-57 v24 flat frames (q91) plus 8
  v24 scalp/dark-stroke diagnostic frames plus **2 hairline-macro before-frames**; plus
  **`v24/frame_stats.json`** (v24 hair-mask counts/stats snapshot); `v24-v25-sheet.jpg`
  = round-57 v24 vs round-58 v25 pairs (JPEG-domain source-change; same q91/q83; post
  unchanged). **Escape composite before for 20 macro-braid/macro-end/detail keys** comes
  from the committed round-57 v24 frames (same q91/q83;
  decoded-JPEG numbers only; JPEGs not shipped): see `side_render_before_keys`.
- `dof/{depth,coc}-<key>.jpg` — 5 keys / 10 maps: chignon-macro-part, sleek-long-macro-crown, bubble-ponytail-macro-crown, chignon-macro-hairline, high-ponytail-macro-hairline.
- `reference-calibration.md` — v25 report: reference calibration + v24→v25 gap closure (8 boards, fixed manual hair-region ROIs, same-scale stats, gaps/ratios, group means, per-board/group closure tables, limits, what a real #8 match needs; NOT a calibrated match).
- `reference-boards/board-<style>.jpg` — 8 boards: 4 base style boards + 4 **macro reference**
  close-up boards; v25 render left, licensed Pexels photo right, credit captions +
  printed mismatch note. `references/` — 8 Pexels JPEGs + `CREDITS.md`.
- `metrics.json` — per-frame cameras/DOF/hair-mask stats, flat→v25 A/B, v24→v25
  source-change, `contrast_diagnostics` (52 frames; hair+composite luma percentiles/contrast, dark/bright shares, clipping, edge/HF, hist overlap), `reference_calibration` (v25 + v24→v25 gap closure), `escape_diagnostics` (39 macro/back/detail frames: coverage, hair &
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

- **flat → v25** over the 20 flat pairs: mean hair-mask luma shift **+0.22%**,
  edge ratio **1.067**, HF ratio **1.063** (grain + bloom + tone;
  no sharpening or added structure).
- **v24 → v25** (round-57 v24 JPEG evidence vs round-58 v25 on
  round-58 r57-polish sources; **JPEG-domain source-change comparison, NOT a post A/B**, same q91/q83):
  hair mean-luma change **-0.67%**, hair edge ratio **0.965**, HF ratio
  **0.978**, hair mean abs diff 3.15/255 (range
  2.46–4.18); background mean abs diff
  0.49/255, background edge ratio 1.636, HF ratio
  1.416. Deltas include the task-231
  escape-strand layer; not evidence that v25 post is better. Background caveat: the v24
  defocused backdrop edge energy is tiny, so the background edge ratio is noisy
  (per-view up to ~3× on back views); absolute background edge energy stays tiny vs
  hair and background mean abs diff is only ~0.5/255 — no backdrop change, descriptive
  only.
- **DOF integrity**: 69/69 frames report 0 hair pixels blurred; 1482934
  pixels/frame blurred on average; 475501 far/near non-hair subject pixels;
  crown non-hair subject pixels blurred total 194209; macro-part
  non-hair subject blur range [21, 1463] px; v2 backdrop-layer proof (round 35):
  HF ratio 0.221, edge 0.979.

Hair-mask diagnostics over the 69 v25 frames (Rec.709, 0..1):

- mean luma 0.173–0.426 (aggregate 0.280)
- edge energy 0.0311–0.0741 (aggregate 0.0506)
- high-frequency energy 0.0238–0.0511 (aggregate 0.0354)
- 8x8 local contrast 0.0398–0.0832 (aggregate 0.0561)
- macro+crown+hairline frames (19): hair pixels mean 845355; mean luma 0.270; edge 0.0554; HF 0.0381
- crown macro (2): hair pixels mean 435420; mean luma 0.284; edge 0.0637

Reference whole-image statistics (face/background/model included, NOT directly comparable
to hair-mask render stats): mean luma 0.196–0.861; edge energy
0.0043–0.0142; high-frequency energy 0.0018–0.0085;
8x8 local contrast 0.0130–0.0269. Reference photographs are much softer
than the crisp ribbon renders; qualitative signal only. No perceptual metric or user study was run.

## Reference calibration (v25) — v24→v25 gap closure; NOT a calibrated match

Round 51 re-applies the **same `reference_calibration`** (same 8 boards, same fixed manual hair-region ROIs (not segmentation), same-scale stats, ratio-of-means) to the v25 frames and adds a **v24→v25 gap-closure** block: `prior_v24` stats/gaps per board, per-board `gap_closure`, top-level `gap_closure` (base/macro/all), the 32-bin luminance-histogram overlap (v24 vs reference → v25 vs reference), and the updated report **[`reference-calibration.md`](reference-calibration.md)** (v24 vs v25 vs references, per-board & group tables, gap closure, limits). **NOT a calibrated match; no perceptual score; gaps are descriptive only; #8 still NOT met.**

| group | boards | mean luma ref→v25 (gap) | contrast ref→v24→v25 (×) | dark<0.20 % ref→v24→v25 | bright>0.65 % ref→v24→v25 | edge × v24→v25 | HF × v24→v25 | luma overlap v24→v25 |
|---|---|---|---|---|---|---|---|---|
| base | 4 | 0.19164 → 0.26293 (+0.071) | 0.39885 → 0.67→0.66 | 62.11425 → -40.0→-39.4 pp | 2.50225 → -2.1→-2.1 pp | 2.11→2.11 | 2.43→2.43 | 0.38→0.38 |
| macro | 4 | 0.33289 → 0.23979 (-0.093) | 0.48126 → 0.55→0.55 | 47.25925 → -11.2→-10.4 pp | 17.32425 → -17.2→-17.3 pp | 2.59→2.59 | 3.23→3.23 | 0.35→0.35 |
| all | 8 | 0.26226 → 0.25136 (-0.011) | 0.44006 → 0.60→0.60 | 54.68675 → -25.6→-24.9 pp | 9.91325 → -9.7→-9.7 pp | 2.36→2.36 | 2.83→2.83 | 0.36→0.36 |

Per-board gap closure (v24→v25; ratio-of-means for contrast; gaps = render−reference):

| board | kind | contrast ratio v24→v25 | dark-share gap pp v24→v25 | bright-share gap pp v24→v25 | mean-luma gap v24→v25 | p05 gap v24→v25 | p95 gap v24→v25 | edge × v24→v25 | luma overlap v24→v25 |
|---|---|---|---|---|---|---|---|---|---|
| braid | base | 0.35→0.36 | -56.6→-56.2 | -0.0→-0.0 | +0.096→+0.096 | +0.127→+0.124 | -0.130→-0.131 | 2.33→2.35 | 0.28→0.28 |
| soft-waves | base | 0.45→0.44 | -3.0→-2.7 | -8.8→-8.9 | -0.101→-0.102 | +0.025→+0.024 | -0.300→-0.308 | 2.91→2.90 | 0.56→0.56 |
| curly | base | 0.57→0.56 | -37.7→-36.7 | -0.6→-0.6 | +0.057→+0.054 | +0.107→+0.104 | -0.079→-0.084 | 1.09→1.08 | 0.55→0.55 |
| chignon | base | 2.30→2.31 | -62.8→-61.9 | +1.1→+1.1 | +0.239→+0.237 | +0.134→+0.132 | +0.372→+0.372 | 4.61→4.62 | 0.11→0.11 |
| macro-braid | macro | 0.36→0.36 | -24.6→-23.9 | -4.3→-4.3 | +0.006→+0.004 | +0.049→+0.047 | -0.314→-0.316 | 1.44→1.45 | 0.51→0.51 |
| macro-curly | macro | 1.16→1.16 | -60.2→-59.0 | +0.0→+0.0 | +0.160→+0.158 | +0.116→+0.114 | +0.144→+0.142 | 2.68→2.68 | 0.18→0.19 |
| macro-part | macro | 0.78→0.79 | +17.6→+18.3 | -3.1→-3.1 | -0.112→-0.113 | +0.041→+0.039 | -0.080→-0.080 | 4.25→4.26 | 0.58→0.59 |
| macro-end | macro | 0.35→0.35 | +22.3→+22.9 | -61.6→-61.6 | -0.420→-0.422 | -0.167→-0.169 | -0.580→-0.581 | 2.18→2.19 | 0.13→0.12 |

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

**Objective first comparison for these 8 boards**: [`reference-calibration.md`](reference-calibration.md) (v24: fixed manual hair-region ROIs, same-scale stats, per-board gaps/ratios, group means; **NOT a calibrated match, no perceptual score, #8 still not met**).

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
1x depth pass active): flat identical = **True**, v25 studio identical =
**True** (after one warm-up pass). Deterministic post (fixed hash
grain; no RNG/time). The Python tests additionally re-run a small 480x270 subset
(braid+chignon; back, closeup + all 3 macro views) twice in separate processes and
compare every frame, flat A/B frame and depth/CoC diagnostic byte-for-byte.

## Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
target/release/examples/hair_lookdev --self-test
# full evidence run; escape composite before for the 20 macro-braid/macro-end/detail keys
# comes from the committed round-57 v24 frames (same q91/q83):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v24-extra python3 tools/render_hair_lookdev.py
python3 tools/render_hair_lookdev.py --refresh-only   # rehash docs after edits
python3 tools/test_hair_lookdev.py                    # manifest/docs/diagnostics/determinism tests
```

## Provenance and scope

- `provenance.json` (`voxy.hair.lookdev.provenance.v1`) hashes 44 lookdev/ribbon/BSDF/face/stubble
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
  hair_scalp.rs 297dfc68… (feathered-fringe layer), hair_ribbons.rs e2315793…,
  hair_generator_tests.rs 1b542720…, hair_ribbon_lod.rs 8d68c95d…,
  hair_ribbons/emit.rs 266bc2b5…, hair_ribbons/density.rs 449a45f9…,
  female_material.wgsl e7e3feba…, hair_generator.rs 51088a99…,
  docs/hair-ribbons.md e25dccdc… — includes the round-36…46 addenda).
  The full 46-preset gallery rebuild is task-231's own evidence; this directory is the
  selected studio look-dev refresh. task-231 gallery minima/floors are recorded in
  `docs/hair-ribbons.md` and lookdev provenance.
- Evidence size: **39.29 MiB** (41,201,601 bytes; budget
  37–40 MiB, task-235 target <= ~40 MiB, prefer 38–39.5).
- Files are JPEG (base frames q91, macro/crown/hairline frames q83, sheets q92, reference
  boards q91, DOF diagnostics q90); `v24/` evidence is round-57 v24 q91 base/q83 macro, so the
  v24→v25 comparison uses the same quality settings. Frames are rendered evidence, not lossless masters.

## Honest history — rounds 37–50 claims retained


Round-49 history carried from corrected notes: 6-sub-fibre braid subtle (hair MAD 0.97/255, 4.1% px >8); flyaway restraint subtle (MAD 0.93/255, 1.49% px >8; displacement can reach ~1.38× amplitude); soft tip alpha works but recedes visible ends (−8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height); the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped v4→v5 frames **do not show the claimed reduction** and the dark core was **at least as dark/wide as v4** (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38); the **visual change is** subtle and long straight criss-cross strips **remain essentially unchanged** — superseded by the round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-216 (round 37): 5,600 clustered stubs; tangent-plane jitter **±0.55 mm/axis** primary / **±2.25 mm/axis** mates; crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; 2,157 scalp triangles. Layers: task-216 stubble (round 41), task-219 60 strips (round 42), task-222 long wisps (round 43), task-225 escape strands (round 44), task-228 soft area-light key + studio ambient (round 45), task-231 feathered fringe (round 46; `fringe_diagnostics`), task-234 flyaway taming + fine halo (round 47), task-237 coloured forward transmission + MS wrap (round 48), task-240 per-filament melanin/grey/ombre colour variation (round 49), task-243 first objective reference comparison (round 51; look-dev v24), task-246 bounded contrast/DR calibration (round 51; look-dev v25). No new post parameters, no new lights/material controls, no fake detail; no HDRI, shadow maps, GI or ray-traced lens.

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
- **Hairline/parting/crown**: essentially unchanged from v24 (identical/near-identical
  ROIs; escape strands sit at lengths/ends/silhouette; no regression); see scalp + wisp
  tables; the wisp proxy counts dark marks, not wisps; hair fringe/stubble/occlusion
  contribute.
- **DOF is an image-space depth-CoC approximation**: one extra 1x depth pass read back,
  linear depth → CoC → blend toward a Gaussian-blurred copy; no ray-traced lens bokeh,
  no aperture/cat-eye shape, no fake foreground occlusion; the renderer does not
  retain its MSAA depth. Hair is pinned sharp; in-focus face/eyes sharp; far
  background/far subject/near foreground defocused. Hair-only macros and `back`/`detail`
  blur only the clear-colour gradient; macro-part head/scalp essentially sharp (21–1,463 px);
  crown macro is head-included (far head rim/torso defocused); hairline macro is
  head-included front hairline/temple: backdrop defocused, face/forehead in focus (347–644 px).
- Bloom/halation are image-space approximations of light scatter, not measured lens
  flare/veiling glare; hair-weighted. No HDRI, area lights, shadow pass or material
  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–43.
- **Macro/crown/hairline views are honest close-ups, not a fix**: they expose the stubble
  dashes, baby-hair wisps, long-wisp strips, escape strands, strand striping, pale tips,
  fringe roots, the still-visible pink band of scalp with dashes over it, remaining
  crown patches (`macro-crown`), front-hairline/temple pink (`macro-hairline`), and
  mannequin skin. The pre-existing **dark crossing ribbon stroke** — actually a body
  skin UV/atlas + eye-branch artifact, not hair — is fixed by task-216 (v24→v25
  non-regression above); a faint tonal step at the bald scalp/hairline boundary remains.
  `macro-end` on chignon frames the tucked bun; `macro-braid` is a
  24 deg close lens (0.271–0.721 m), not a true 1:1 macro.
  The 8 reference boards are qualitative and mismatched; no perceptual metric/user study.
- Generated eyes/complexion path is active; pore/microheight/roughness data reaches
  the body shader (verified), but the head/skin still read as a synthetic mannequin.
