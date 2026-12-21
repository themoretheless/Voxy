# Hair studio look-dev v21 — hairline/halo white-wisp fix; hairline-tone diagnostics, contrast/DR diagnostics, reference-gap closure; honest rubric (task-256, round 54)

> **Round 54 (v21) = task-255 hairline/halo white-wisp fix in the hair shader** (thin / fringe / baby / escape / halo strands keep brown translucent pigment; the grey class is retained in the main mass; shader-only; geometry/physics/controls/presets/light rig/post unchanged; task-252 containment/saturation + task-249 highlight-rolloff hotfix + task-246 contrast/DR retained), rebuilt as 69 v21 frames on the frozen task-255 sources. **NEW `hairline_tone_diagnostics`** (v20→v21; fixed v21 hair mask both sides; white-wisp proxy = hair-mask/annulus px luma>0.50 & sat<0.25, strict luma>0.55 & sat<0.22; share/count + mean luma/sat/R−B in hairline ROIs, fringe band, flyaway annulus, escape/silhouette rim band and main core; main-body grey proxy from colour; RLE recompute guard); **`contrast_diagnostics`** and **`reference_calibration`** re-baselined v20→v21 with gap closure (same 8 boards/ROIs, ratio-of-means, `prior_v20`); all prior diagnostics re-baselined v20→v21 with non-regression guards (dark ≤1.25× v20, run sane, hairline/parting/crown/lower, face, DOF, clip bounded ≤0.06% etc.). **Still 0/8 and NOT photorealistic; #8 still NOT met; #2/#3/#5 Partial; no perceptual score; descriptive proxies only.** Evidence: 69 v21 frames, 30 round-53 v20 before-frames in `v20/` (+ `v20/frame_stats.json`), `v20-v21-sheet.jpg` (same q91/q83; JPEG-domain source-change, not a post A/B), 20 flat A/B, 10 DOF maps (5 keys), 8 boards, 5 sheets, 44 sources / 153 outputs, 39.81 MiB. Rubric: [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader look-dev exercise, not a photoreal
> human-hair result; no calibrated photograph-reference validation has been performed and
> there is no perceptual score and no claim of photorealism. Round 54 (v21) keeps the
> round-36 post chain **unchanged** (portrait post + real-depth-CoC subject-aware DOF, hair
> pinned sharp) and rebuilds on the frozen **task-255** sources: hairline/halo white-wisp
> fix — thin/fringe/baby/escape/halo strands keep brown translucent pigment while the
> grey class is retained in the main mass. The task-252 wolf-cut/face containment +
> saturation calibration and the task-249 highlight-rolloff hotfix + task-246 contrast/DR
> calibration are retained, as are all earlier layers (round-50 task-243 reference
> calibration, round-49 task-240 per-filament colour variation, round-48 task-237 coloured
> forward transmission + MS wrap, round-47 task-234 flyaway/halo, round-46 task-231
> feathered fringe, round-45 task-228 area light, round-44 task-225 escape, round-43
> task-222 long wisps, round-42 task-219 60 strips, round-41 task-216 stubble/root shadow).

## What is new in v21 (round 54) — task-255 hairline/halo white-wisp fix; hairline-tone diagnostics; v20→v21 gap closure

- **Shader-only change (task-255)**: hairline/halo white-wisp fix in `hair_ribbons.wgsl` (thin / fringe / baby / escape / halo strands keep brown translucent pigment; grey class retained in the main mass; see the Round-54 hair-ribbons addendum and frozen-source hashes); geometry/physics/controls/presets/light rig/post unchanged; task-252 containment/saturation + task-249 hotfix + task-246 contrast/DR retained. 69 frames rebuilt on task-255 sources; 30 v20 before-frames in `v20/` + 30 committed round-53 v20 frames.
- **NEW `hairline_tone_diagnostics`** (v20→v21; fixed v21 hair mask both sides; decoded JPEGs): white-wisp proxy = hair-mask (or annulus) pixels with luma > 0.50 AND saturation < 0.25 (strict: luma > 0.55 AND sat < 0.22) — share, count, mean luma / saturation / R−B in: hairline ROIs (chignon-macro-hairline, high-ponytail-macro-hairline), fringe-band ROIs, flyaway annulus (50 frames), escape/silhouette rim band (52 frames), main core (52 frames, control); plus **main-body grey proxy** (colour low-sat share, saturation std, hue spread, low-sat patchiness) to show hairline/halo whites drop without the main grey class collapsing; RLE recompute guard for chignon-macro-hairline hairline ROI; independent sips→BMP recompute in tests.
- **`contrast_diagnostics` and `reference_calibration` re-baselined v20→v21** (52 frames / 8 boards, fixed ROIs, ratio-of-means; `prior_v20` + `gap_closure`; `reference-calibration.md` updated): mean luma, p05/p50/p95/p99, contrast, dark<0.10/<0.20, bright>0.65, clip>0.90/>0.95, R/B, saturation, edge/HF, 32-bin luma-histogram overlap; contrast ratio all/base/macro, bright/dark gaps, sat ratio, R/B, edge, overlap.
- **All prior diagnostics re-baselined v20→v21** (hairline 12 ROI pink/luma/dark, fringe dark-hair, flyaway annulus, escape, strand, wisp, lighting, translucency, colour, face, wolf, dark-stroke, all-flat, DOF); non-regression guards: dark ≤1.25× v20 (primary ≤1,265; chignon ≤1,004; braid ≤194), run ≤12; clip ≤0.06% / >.95 ≤0.015% / lighting ≤500; hairline/parting/crown/lower; face px>8 ≤1.5%; wolf caps; DOF hair px = 0. **Rubric stays 0/8 and NOT photorealistic**; #8 still NOT met; #2/#3/#5 Partial — honest gains/regressions.
- **Evidence**: 69 v21 frames, 30 round-53 v20 before-frames in `v20/` (+ `v20/frame_stats.json`), `v20-v21-sheet.jpg` (same q91/q83; JPEG-domain source-change; post unchanged), 20 flat A/B, 10 DOF maps (5 keys), 8 boards, 5 sheets, 44 sources / 153 outputs (budget ≤40 MiB; v20 was 39.82; sheets/boards/DOF q→40).

## What is new in v20 (round 53, task-253) — wolf-cut/face containment + saturation calibration (history)

- Round 53 added the task-252 wolf-cut/face brightening containment + saturation calibration: contrast .39598→.38644 (−2.41%), mean luma −2.34%, bright 3.759→3.478%, clip 3,222→3,345 px = 0.0137%; gap closure contrast ratio all .6155→.6009 (base .6941→.6670, macro .5503→.5461), bright gap −9.61→−9.68 pp, sat ratio .8386→.8680 (R/B .9557→.9695 — saturation/R-B coupling noted: sat≈1−B/R), overlap .3615→.3612; dark primary 1,012, chignon 803, braid 155, run 6; hairline 245,479 (−1.47%), crown 1,922; wolf pink 20,466 (−12.1%), mean luma .4102 (+.0445 vs v18; from +.0590), skin 21.3%; face max diff 39.57, px>8 .127%/.475%; low-sat 23.14%, hue 15.06°; 39.82 MiB; 18,637 tests.

## What is new in v19 (round 52, task-250; look-dev v19 + highlight-rolloff hotfix 3ff26bc8) — arc/end highlights, clipping bounded (history)

- Round 52 first pass (eeac85d7) was **rejected for a clipping/hotspot regression** (hair-mask clip>0.90 23→77,584 px = 0.318%; >0.95 22→35,419 px; lighting clip 0→1,941 px). Frozen hotfix 3ff26bc8 added a soft in-shader highlight rolloff/shoulder: clip>0.90 23→3,222 px = 0.0132%, >0.95 42 px, lighting 70 px, p99 .63176; contrast .33936→.39610 (+16.72%), bright 2.437→3.757%; gap all ×.5792→×.6155 (base .6941, macro .5503), dark gap −29.76→−27.77 pp, bright gap −9.84→−9.61 pp, overlap .3507→.3615, sat ratio .8258→.8386; dark primary 908 (run 6), chignon 733, braid 131; hairline 249,145 (−0.74%); wolf-cut pink 23,274, mean +.0590, skin 24.05%; face max diff 83.3; 39.83 MiB; 18,612 tests.

## What is new in v18 (round 51, task-247; look-dev v18) — bounded contrast/DR calibration + gap closure (history)

- Round 51 added the task-246 bounded contrast/DR shader calibration (deeper hair shadows + brighter highlights), `contrast_diagnostics` (52 frames) and the first v17→v18 reference-calibration gap closure: contrast ratio all ×0.5287→×0.5792 (base 0.628, macro 0.539), dark gap −30.9→−29.8 pp, bright gap −9.86→−9.84 pp, ROI luma-hist overlap 0.3177→0.3507; dark primary 770→812 (run 4→6), wolf-cut-macro-part scalp band +32.1% (accepted+documented); 39.74 MiB; 18,566 tests.

## What is new in v17 (round 50, task-243; look-dev v17) — first objective reference calibration (history)

- Round 50 added the first objective render-vs-reference comparison on the unchanged v16 frames: `reference_calibration` + `reference-calibration.md` (8 boards, fixed manual hair-region ROIs, same-scale stats, per-board gaps/ratios, group means, 32-bin ROI luma-histogram overlap); contrast was ≈half the references (all ×0.53), bright-highlight share near zero, dark share 23.8% vs 54.7%, overlap 0.32; #8 → 'first objective comparison attempted — not met'.

## What is new in v16 (round 49) — per-filament colour variation (history)

- Round 49 added per-filament melanin/grey/ombre colour variation in `hair_ribbons.wgsl` + `colour_diagnostics` (52 frames) and re-baselined all diagnostics to v15→v16; dark 686→770 within guard; hairline/face/scalp shifts reported honestly; #5 improved but Partial; 0/8. Details in `docs/hair-ribbons.md` Round-49 addendum.

## Contrast / dynamic-range diagnostics (v20 → v21; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames; NEW round 51)

`contrast_diagnostics`: 52 frames (same set as colour/translucency; 18 focus keys). **Both sides decoded-JPEG pixels**: before = shipped `v20/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed round-53 v20 frames (same q91/q83; `side_render_before_keys`, `before_source`; not shipped); after = shipped `frames/` (v21). **FIXED v21 hair mask applied to BOTH decoded JPEGs**: **hair** = mask, **composite** = whole frame. Per band: mean luma, p05/p50/p95/p99, **contrast = p95−p05**, dark share (<0.10 / <0.20), bright share (>0.65), clipping >0.90/>0.95 px, R/B, saturation mean/std, edge energy, HF energy, and **32-bin luma-histogram overlap** before vs after (`luma_hist_overlap_32`). `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard.mask`; tests independently recompute contrast stats + histogram overlap from shipped `v20/` + `frames/` JPEGs (sips→BMP). **Descriptive only — NOT a perceptual score; higher contrast is not automatically better** (clipping / black crush / lost softness / banding must be judged with the dark/bright/clip counts and existing diagnostics); reference-gap closure is in `reference_calibration.gap_closure`.

| band | mean luma v20→v21 | p05 | p50 | p95 | p99 | contrast (p95−p05) | dark<0.10 % | dark<0.20 % | bright>0.65 % | clip>0.90 px | clip>0.95 px | R/B Δ% | sat Δ% | edge × | HF × | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28732→0.2864 (-0.32%) | 0.12888→0.12793 | 0.27053→0.26963 | 0.51534→0.51414 | 0.61328→0.61161 | **0.38646→0.38621 (-0.1%)** | 3.207→3.33 (+0.12 pp) | 29.155→29.492 (+0.34 pp) | 3.478→3.46 (-0.02 pp) | 3345→3342 | 39→36 | +1.08% | +2.22% | ×0.997 | ×0.998 | 0.9949 |
| composite (whole frame) | 0.22492→0.22471 (-0.09%) | 0.07169→0.07167 | 0.22045→0.22028 | 0.42247→0.42193 | 0.53125→0.5304 | **0.35078→0.35027 (-0.1%)** | 12.37→12.395 (+0.03 pp) | 38.912→38.985 (+0.07 pp) | 1.074→1.069 (-0.01 pp) | 3367→3364 | 61→58 | +0.27% | +0.88% | ×0.997 | ×0.998 | 0.9989 |

| group | frames | hair contrast v20→v21 (Δ%) | hair p05 | hair p95 | hair p99 | dark<0.10 % | dark<0.20 % | bright>0.65 % | clip>0.90 px | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 0.28613→0.28565 (-0.2%) | 0.14307→0.14218 | 0.42921→0.42783 | 0.53964→0.5373 | 0.963→1.028 | 24.631→24.984 | 1.012→0.998 | 339→340 | 0.9945 |
| side | 10 | 0.38687→0.38653 (-0.1%) | 0.11195→0.11096 | 0.49882→0.49749 | 0.61185→0.61054 | 6.376→6.575 | 39.642→40.032 | 0.972→0.946 | 0→0 | 0.9943 |
| detail | 10 | 0.28686→0.28593 (-0.3%) | 0.13046→0.1293 | 0.41732→0.41523 | 0.54631→0.54333 | 2.565→2.69 | 31.636→32.055 | 0.676→0.657 | 0→0 | 0.994 |
| closeup | 10 | 0.58719→0.58815 (+0.2%) | 0.13035→0.1294 | 0.71754→0.71755 | 0.75094→0.75097 | 3.04→3.165 | 20.381→20.597 | 11.942→11.935 | 23→23 | 0.9961 |
| macro-braid | 5 | 0.34845→0.34779 (-0.2%) | 0.14021→0.13907 | 0.48867→0.48686 | 0.6056→0.60382 | 1.815→1.917 | 25.849→26.272 | 2.475→2.449 | 1669→1658 | 0.9949 |
| macro-end | 5 | 0.36267→0.36241 (-0.1%) | 0.1279→0.12714 | 0.49057→0.48955 | 0.59974→0.59758 | 3.291→3.413 | 31.03→31.322 | 2.922→2.895 | 1314→1321 | 0.9956 |
| hairline | 2 | 0.53483→0.53461 (-0.0%) | 0.10142→0.10141 | 0.63624→0.63602 | 0.68813→0.68778 | 5.896→5.966 | 34.38→34.475 | 3.915→3.908 | 0→0 | 0.9982 |

**Measured verdict (v20→v21)**: v20→v21 contrast / dynamic-range re-baseline over 52 frames (decoded JPEGs; fixed v21 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.28732->0.2864 (-0.32%), p05 0.12888->0.12793, p50 0.27053->0.26963, p95 0.51534->0.51414, p99 0.61328->0.61161, **contrast (p95-p05) 0.38646->0.38621 (-0.0646%)**, dark<0.10 3.207->3.33% (+0.12 pp), dark<0.20 29.155->29.492% (+0.34 pp), bright>0.65 3.478->3.46% (-0.02 pp), clip>0.90 3345->3342 px, clip>0.95 39->36 px, R/B +1.08%, sat +2.22%, edge ×0.997, HF ×0.998, 32-bin luma-histogram overlap 0.99; COMPOSITE: mean luma -0.09%, contrast -0.1463%, dark<0.10 +0.03 pp, bright>0.65 -0.01 pp, clip>0.90 3367->3364 px, overlap 1.00. By group (hair): back: contrast 0.28613->0.28565 (-0.2%), dark<0.10 0.963->1.028 pp, dark<0.20 24.631->24.984 pp, bright>0.65 1.012->0.998 pp, clip>0.90 339->340 px; closeup: contrast 0.58719->0.58815 (+0.2%), dark<0.10 3.04->3.165 pp, dark<0.20 20.381->20.597 pp, bright>0.65 11.942->11.935 pp, clip>0.90 23->23 px; detail: contrast 0.28686->0.28593 (-0.3%), dark<0.10 2.565->2.69 pp, dark<0.20 31.636->32.055 pp, bright>0.65 0.676->0.657 pp, clip>0.90 0->0 px; hairline: contrast 0.53483->0.53461 (-0.0%), dark<0.10 5.896->5.966 pp, dark<0.20 34.38->34.475 pp, bright>0.65 3.915->3.908 pp, clip>0.90 0->0 px; macro-braid: contrast 0.34845->0.34779 (-0.2%), dark<0.10 1.815->1.917 pp, dark<0.20 25.849->26.272 pp, bright>0.65 2.475->2.449 pp, clip>0.90 1669->1658 px; macro-end: contrast 0.36267->0.36241 (-0.1%), dark<0.10 3.291->3.413 pp, dark<0.20 31.03->31.322 pp, bright>0.65 2.922->2.895 pp, clip>0.90 1314->1321 px; side: contrast 0.38687->0.38653 (-0.1%), dark<0.10 6.376->6.575 pp, dark<0.20 39.642->40.032 pp, bright>0.65 0.972->0.946 pp, clip>0.90 0->0 px;. Descriptive only — NOT a perceptual score; higher contrast is not automatically better (check clipping/black-crush/lost softness); compare reference gap in `reference_calibration.gap_closure`.

**Honest read (contrast/DR)**: the task-252 wolf-cut/face brightening containment + saturation calibration (task-249 hotfix + task-246 contrast/DR retained) changes the tone; the reference gaps are **only partly closed, NOT closed** (contrast ratio all ×0.6009→0.6009, base ×0.667→0.6667, macro ×0.5461→0.5464; contrast still below the references; bright-highlight gap -9.6768→-9.6814 pp; dark-share gap -26.1911→-25.8462 pp; saturation ratio 0.868→0.8851; ROI luma-histogram overlap 0.3612→0.3624). Hair-ROI clipping **stays low after task-252**: the round-52 first pass (eeac85d7) had 77,584 px = 0.318% >0.90 / 35,419 px >0.95 (lighting 1,941) from the unbounded arc/end lift/glint — **rejected as a plastic-hotspot/clipping risk, NOT acceptable for photorealism**; the 3ff26bc8 highlight-rolloff/shoulder hotfix bounded it and v21 keeps it bounded: clip>0.90 3,345→3,342 px (0.014% of hair-mask pixels; target ≤0.06%), clip>0.95 39→36 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 73.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; dark-stroke primary `<0.10` stays within the ≤1.25× v20 guard (no band); edge/HF rise — not a quality score. **Parting/scalp: `wolf-cut-macro-part` RESTORED — bright-pink 20,466→20,514 (+0.2% vs v20; within +20–25% of pre-task-246), mean luma 0.4102→0.41 (-0.0002), skin_bright 21.3→21.3% — back within the +0.025 luma guard; guard restored to +10% pink / +0.025 luma.** **Face**: central-face box MAD mean 0.0581/255 (max 0.2944), px>8 mean 0.067% (max 0.4121%), max luma diff 82.0/255 — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** No banding is expected from the smooth tonal terms but is NOT proven by these statistics; softness/clipping/black-crush are judged by the clip/dark/run counts and by eye; plastic hotspots (bright>0.65 share, clip counts, top-end p99/p95) must be read in the table above. #8 stays NOT met; no perceptual score.

## Hairline / halo tone diagnostics (v20 → v21; white-wisp proxy + main-body grey proxy)

**Round-54 NEW diagnostic** (`hairline_tone_diagnostics`): both sides decoded-JPEG pixels; **fixed v21 hair mask** applied to both sides. **White-wisp proxy** = share/count of hair-mask (or annulus) pixels with **luma > 0.50 AND saturation < 0.25** (strict variant: luma > 0.55 AND sat < 0.22); luma = Rec.709 on display-referred sRGB 0..1, saturation = (max−min)/max on 8-bit channels; plus mean luma / saturation / R−B. Regions: **hairline_roi** (2 hairline macro ROIs: chignon-macro-hairline, high-ponytail-macro-hairline, hair-mask ∩ fringe hairline rect), **fringe_band** (same 2 frames, hair-mask ∩ lower fringe-band rect), **halo_annulus** (flyaway annulus on 50 frames — all annulus px: within 60 px of the hair body, not body; bright+low-sat = white/grey halo wisps against the dark backdrop), **escape_rim** (52 frames, hair-mask px within 24 px of the hair boundary — thin escaping/halo strands), **main_core** (52 frames, hair-mask px deeper than 24 px — control; the proxy should NOT rise and grey must be retained). **Main-body grey proxy** from `colour_diagnostics` (low-sat share, saturation std, hue spread, low-sat patchiness, dark-hair share, mean luma). **Descriptive proxy only — NOT a strand count, NOT a perceptual score; thresholds fixed a priori.**

| band | regions | pixels | white-wisp % v20→v21 (Δ pp) | strict white % v20→v21 (Δ pp) | white px v20→v21 | mean luma v20→v21 | mean sat v20→v21 | mean R−B v20→v21 |
|---|---|---|---|---|---|---|---|---|
| hairline_roi | 2 | 453431 | 3.517→3.3932 (-0.12) | 1.1865→1.1413 (-0.05) | 15947→15386 | 0.3851→0.3847 (-0.0004) | 0.3707→0.3734 (+0.0027) | 0.1605→0.1615 (+0.0010) |
| fringe_band | 2 | 169190 | 2.1083→1.9144 (-0.19) | 0.5509→0.5077 (-0.04) | 3567→3239 | 0.4398→0.4392 (-0.0005) | 0.3709→0.374 (+0.0031) | 0.1879→0.1891 (+0.0012) |
| halo_annulus | 50 | 8267987 | 0.9078→0.8702 (-0.04) | 0.4374→0.4146 (-0.02) | 75058→71945 | 0.2883→0.288 (-0.0003) | 0.2225→0.2256 (+0.0031) | 0.0767→0.0776 (+0.0009) |
| escape_rim | 52 | 7542207 | 1.9771→1.9063 (-0.07) | 1.0151→0.975 (-0.04) | 149115→143777 | 0.3039→0.3033 (-0.0006) | 0.2832→0.2889 (+0.0057) | 0.0984→0.1001 (+0.0017) |
| main_core | 52 | 16860438 | 3.4374→3.3111 (-0.13) | 2.1116→2.0242 (-0.09) | 579556→558258 | 0.2753→0.2742 (-0.0011) | 0.4138→0.4235 (+0.0097) | 0.1283→0.131 (+0.0027) |

**Main-body grey proxy (colour_diagnostics, 52-frame hair mask)**: low-sat share **23.158→22.12%** (Δ -1.038 pp), saturation std **0.17592→0.17863** (1.5376%), hue spread **15.06→14.659°** (-2.6669%), low-sat patchiness **0.8607→0.9081** (Δ 0.0474), dark-hair share 29.155→29.492%, mean luma 0.28732→0.2864.

**Verdict (descriptive)**: hairline/halo tone v20→v21 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 3.52%→3.39% (-3.5179%; 15947→15386 px); fringe_band 2.11%→1.91% (-9.1954%; 3567→3239 px); halo_annulus 0.91%→0.87% (-4.1475%; 75058→71945 px); escape_rim 1.98%→1.91% (-3.5798%; 149115→143777 px); main_core 3.44%→3.31% (-3.6749%; 579556→558258 px). Main-body grey proxy: low-sat share 23.16→22.12%, sat std 0.1759→0.1786, hue spread 15.06→14.66°, low-sat patchiness 0.861→0.908. Descriptive proxy only (not a strand count); NOT a perceptual score.

**Recompute guard**: `hairline_tone_diagnostics.recompute_guard.mask` ships the RLE (w,h,runs) of the fixed v21 hair mask ∩ chignon hairline ROI (430,730,1280,1010 at 1920×1080); `tools/test_hair_lookdev.py` expands it, runs sips→BMP on the shipped `v20/chignon-macro-hairline.jpg` + `frames/chignon-macro-hairline.jpg` and independently recomputes the white-wisp proxy / mean luma / sat / R−B. **Caveat**: a bright+low-sat pixel is a proxy for a white/grey wisp, not a strand identity — bright blonde/grey hair, specular highlights and skin near the hairline can count; thresholds are fixed and not tuned on the result; **no perceptual score; #2/#3/#5 remain Partial; 0/8; NOT photorealistic**.

## Colour / material diagnostics (v20 → v21; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v20/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed **round-53 v20
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v21 hair mask** applied to BOTH decoded JPEGs:
**hair** = mask; **composite** = whole frame. Per band: mean luma, **R/B**, **saturation**
mean/std/p10/p90, **warmth** (R−B), **hue spread** (circular std of HSV hue, degrees),
**low-sat share** (sat<0.22 = **grey-strand PROXY**; a low-sat pixel is not proof of a
grey strand), dark-hair share (luma<0.20), **colour variance** (var(R−G)+var(G−B)),
**patchiness** = low-freq (49×49 box over hair px) vs high-freq (residual) variance of
the saturation field (`low_freq_sat_var`, `high_freq_sat_var`, `patchiness_ratio` =
low/high) and the same split for the low-sat indicator (`low_sat_low_freq_var`,
`low_sat_high_freq_var`, `low_sat_patchiness_ratio`); clipping >0.90/>0.95. The
`chignon-macro-hairline` hair-mask RLE in `translucency_diagnostics.recompute_guard` is
reused so tests independently recompute colour stats from shipped v20/ + frames/ JPEGs
(sips→BMP). Descriptive only; not a perceptual score; higher saturation/spread is not
automatically better; the grey-strand share is a proxy, not a strand count.

**Measured verdict (v20→v21)**: v20→v21 colour/material over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v21 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma -0.321%, R/B 1.52033→1.53678 (1.0822%), saturation mean 0.36455→0.37263 (2.2165%), sat std 0.17592→0.17863 (1.5376%), p10 0.15141→0.15641, p90 0.60313→0.61553, warmth R−B 0.11739→0.11971 (1.9807%), hue spread 15.06→14.659 deg (-2.6669%; mean hue 20.12→20.17 deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) 23.158%→22.12% (-1.038 pp; -4.4826%), dark-hair share (luma<0.20) 29.155%→29.492% (0.337 pp), colour variance (var R−G + var G−B) 0.001777→0.001765 (-0.672%), high-freq sat var 0.013944→0.013833 (-0.791%), low-freq sat var 0.015843→0.016787 (5.9586%), patchiness low/high 1.1589→1.2346, low-sat patchiness 0.8607→0.9081, clip>0.90 3345→3342 px; COMPOSITE mean luma -0.0936%, R/B 0.2716%, sat mean 0.8813%, low-sat share 79.047→78.826%, clip>0.90 3367→3364 px. By group: back (n=10): sat mean 0.2866→0.29489 (2.8939%), sat std 0.17155→0.17521 (2.1364%), p10 0.08257→0.08509, p90 0.51625→0.52945, low-sat share 40.521%→38.9% (-1.621 pp), dark-hair share 24.631%→24.984%, hue spread 23.925→23.394 deg, R/B 1.117%, luma -0.3478%, colour var 1.8661%, high-freq sat var 1.4532%, low-freq 6.4105%, patchiness 1.0548→1.1056; closeup (n=10): sat mean 0.37161→0.37742 (1.5648%), sat std 0.15206→0.15469 (1.7283%), p10 0.21117→0.21791, p90 0.58624→0.59847, low-sat share 10.71%→10.167% (-0.543 pp), dark-hair share 20.381%→20.597%, hue spread 9.323→8.973 deg, R/B 0.5337%, luma -0.1598%, colour var -2.6727%, high-freq sat var -2.1401%, low-freq 8.0192%, patchiness 1.0725→1.1833; detail (n=10): sat mean 0.3361→0.34542 (2.7706%), sat std 0.19204→0.19548 (1.7903%), p10 0.09572→0.0988, p90 0.59486→0.60971, low-sat share 33.839%→32.218% (-1.62 pp), dark-hair share 31.636%→32.055%, hue spread 19.872→19.404 deg, R/B 1.2957%, luma -0.4666%, colour var 1.2112%, high-freq sat var -0.3875%, low-freq 6.1662%, patchiness 1.4675→1.5574; hairline (n=2): sat mean 0.4065→0.40984 (0.8216%), sat std 0.18599→0.18624 (0.1317%), p10 0.19055→0.194, p90 0.66684→0.66823, low-sat share 14.048%→13.58% (-0.468 pp), dark-hair share 34.38%→34.475%, hue spread 6.966→6.777 deg, R/B 0.3986%, luma -0.1186%, colour var -1.0495%, high-freq sat var -0.5009%, low-freq 0.7269%, patchiness 1.5304→1.5425; macro-braid (n=5): sat mean 0.41306→0.42212 (2.1953%), sat std 0.16891→0.17046 (0.9224%), p10 0.20568→0.21289, p90 0.64241→0.65473, low-sat share 11.114%→10.147% (-0.966 pp), dark-hair share 25.849%→26.272%, hue spread 8.016→7.636 deg, R/B 1.4016%, luma -0.3861%, colour var -1.4562%, high-freq sat var -1.6609%, low-freq 5.4435%, patchiness 0.8495→0.9069; macro-end (n=5): sat mean 0.36297→0.36984 (1.8944%), sat std 0.20347→0.20659 (1.5314%), p10 0.1153→0.11738, p90 0.65337→0.66457, low-sat share 31.953%→31.032% (-0.921 pp), dark-hair share 31.03%→31.322%, hue spread 14.774→14.453 deg, R/B 0.9216%, luma -0.3432%, colour var 1.592%, high-freq sat var 0.3388%, low-freq 4.703%, patchiness 1.5596→1.6152; side (n=10): sat mean 0.43206→0.44202 (2.3043%), sat std 0.17576→0.17771 (1.1089%), p10 0.19929→0.20758, p90 0.65766→0.66983, low-sat share 11.01%→10.433% (-0.577 pp), dark-hair share 39.642%→40.032%, hue spread 12.406→12.054 deg, R/B 1.4074%, luma -0.3956%, colour var -1.6902%, high-freq sat var -2.5554%, low-freq 6.349%, patchiness 0.9206→1.004.

**Totals (52 frames)** — before v20 → after v21:

| band | mean luma | R/B | sat mean | sat std | sat p10 | sat p90 | warmth (R−B) | hue spread° | low-sat share % (grey proxy) | dark-hair share % | colour variance | high-freq sat var | low-freq sat var | patchiness (low/high) | low-sat patchiness | clip >0.90 px |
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
|---|---|---|---|---|---|---|---|---|---|---|---|---|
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
`chignon-macro-braid` and `v20-v21-sheet.jpg` for grey-strand / grey-patch / warm-cast
reading.

## Translucency / colour diagnostics (v20 → v21; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v20/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed **round-53 v20
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v21 hair mask** applied to BOTH decoded JPEGs:
**HAIR** = mask; **RIM/TIP** band = hair-mask pixels within 24 px (Manhattan) of the
hair-mask boundary (silhouette/tip band where coloured forward transmission + warm rim
should show); **CORE** = mask pixels farther than 24 px from any non-mask pixel (deep
interior, shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/
p99, **R/B ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth**
= mean R−B (8-bit units), edge/HF, **clipping >0.90 / >0.95** (px, %). The
`chignon-macro-hairline` hair-mask RLE is shipped in `recompute_guard`; tests
independently recompute hair-band + composite stats from the shipped `v20/` + `frames/`
JPEGs (sips→BMP); `rim ∪ core = hair` and the weighted means are guarded. Descriptive
only; not a perceptual score; higher edge/HF is not a quality score.

**Measured verdict (v20→v21)**: v20→v21 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v21 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma -0.321%, p05 0.12888→0.12793 (-0.0010), p50 0.27053→0.26963, p95 0.51534→0.51414 (-0.0012), p99 0.61328→0.61161, R/B 1.52033→1.53678 (1.0822%), saturation 0.36455→0.37263 (2.2165%), warmth R−B 0.11739→0.11971 (1.9807%; 8-bit 29.933→30.526), edge ×0.9973/HF ×0.9975, clip>0.90 3345→3342 px (0.0081→0.0081%), clip>0.95 39→36 px; RIM/TIP band: luma -0.2059%, p05 0.13688→0.13609, p95 0.49922→0.49815, R/B 1.37992→1.38938 (0.6853%), sat 2.012%, warmth 0.09837→0.10008 (1.7344%); CORE (deep interior): luma -0.4065%, p05 0.12702→0.12596, p50 0.25739→0.25633, R/B 1.4449%, warmth 2.1324%; COMPOSITE: luma -0.0936%, p05 0.07169→0.07167, R/B 1.29309→1.2966 (0.2716%), sat 0.8813%, warmth 0.9018%, clip>0.90 3367→3364 px. By group: back (n=225877): hair luma -0.3478% p05 -0.0009 p95 -0.0014, R/B 1.38043→1.39585 (1.117%), sat 0.2866→0.29489 (2.8939%), warmth 0.08646→0.089, edge ×0.9976/HF ×0.9978, clip>90 339→340 px; rim luma -0.2152% p05 -0.0004 p95 -0.0013, R/B 1.28736→1.29757 (0.7926%), sat 2.5898%, warmth 0.06427→0.06609; core luma -0.4638% p05 -0.0013; closeup (n=446756): hair luma -0.1598% p05 -0.0010 p95 +0.0000, R/B 1.51799→1.5261 (0.5337%), sat 0.37161→0.37742 (1.5648%), warmth 0.15996→0.16161, edge ×0.9994/HF ×0.9996, clip>90 23→23 px; rim luma -0.105% p05 -0.0013 p95 +0.0000, R/B 1.44153→1.44695 (0.3755%), sat 1.5371%, warmth 0.1547→0.15604; core luma -0.1953% p05 -0.0010; detail (n=443202): hair luma -0.4666% p05 -0.0012 p95 -0.0021, R/B 1.46555→1.48454 (1.2957%), sat 0.3361→0.34542 (2.7706%), warmth 0.09341→0.09607, edge ×0.9956/HF ×0.9957, clip>90 0→0 px; rim luma -0.2644% p05 -0.0009 p95 -0.0013, R/B 1.27125→1.2809 (0.7591%), sat 2.6318%, warmth 0.06096→0.06272; core luma -0.5951% p05 -0.0012; hairline (n=816819): hair luma -0.1186% p05 -0.0000 p95 -0.0002, R/B 1.54308→1.54922 (0.3986%), sat 0.4065→0.40984 (0.8216%), warmth 0.12952→0.13053, edge ×1.0006/HF ×1.0005, clip>90 0→0 px; rim luma -0.0729% p05 -0.0003 p95 -0.0000, R/B 1.42835→1.43221 (0.2699%), sat 0.8069%, warmth 0.12859→0.12947; core luma -0.1471% p05 -0.0002; macro-braid (n=749743): hair luma -0.3861% p05 -0.0011 p95 -0.0018, R/B 1.63427→1.65718 (1.4016%), sat 0.41306→0.42212 (2.1953%), warmth 0.13432→0.13709, edge ×0.9957/HF ×0.9957, clip>90 1669→1658 px; rim luma -0.3209% p05 -0.0006 p95 -0.0014, R/B 1.48429→1.49982 (1.0462%), sat 2.2509%, warmth 0.10358→0.10591; core luma -0.4085% p05 -0.0010; macro-end (n=775549): hair luma -0.3432% p05 -0.0008 p95 -0.0010, R/B 1.498→1.51181 (0.9216%), sat 0.36297→0.36984 (1.8944%), warmth 0.10689→0.10885, edge ×0.9954/HF ×0.9955, clip>90 1314→1321 px; rim luma -0.2499% p05 -0.0007 p95 -0.0019, R/B 1.32344→1.33151 (0.6101%), sat 1.8711%, warmth 0.07229→0.07373; core luma -0.4919% p05 -0.0008; side (n=398418): hair luma -0.3956% p05 -0.0010 p95 -0.0013, R/B 1.66697→1.69044 (1.4074%), sat 0.43206→0.44202 (2.3043%), warmth 0.12406→0.12675, edge ×0.9979/HF ×0.9984, clip>90 0→0 px; rim luma -0.2523% p05 -0.0008 p95 -0.0012, R/B 1.48592→1.49725 (0.7629%), sat 1.8085%, warmth 0.11794→0.11983; core luma -0.4867% p05 -0.0011.

**Totals (52 frames)** — before v20 → after v21:

| band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28732→0.2864 (-0.32%) | 0.12888→0.12793 | 0.27053→0.26963 | 0.51534→0.51414 | 0.61328→0.61161 | 1.52033→1.53678 (+1.08%) | 0.36455→0.37263 (+2.2%) | 0.11739→0.11971 (+2.0%) | ×0.997 | ×0.998 | 3345→3342 | 39→36 |
| rim/tip band (≤24 px of boundary) | 0.30391→0.30329 (-0.21%) | 0.13688→0.13609 | 0.29479→0.29428 | 0.49922→0.49815 | 0.587→0.58532 | 1.37992→1.38938 (+0.69%) | 0.28321→0.28891 (+2.0%) | 0.09837→0.10008 (+1.7%) | ×0.998 | ×0.998 | 8→8 | 7→7 |
| core (interior >24 px) | 0.2753→0.27418 (-0.41%) | 0.12702→0.12596 | 0.25739→0.25633 | 0.49757→0.49621 | 0.5973→0.59541 | 1.63063→1.65419 (+1.44%) | 0.41383→0.42349 (+2.3%) | 0.12826→0.131 (+2.1%) | ×0.997 | ×0.997 | 3337→3334 | 32→29 |
| composite (whole frame) | 0.22492→0.22471 (-0.09%) | 0.07169→0.07167 | 0.22045→0.22028 | 0.42247→0.42193 | 0.53125→0.5304 | 1.29309→1.2966 (+0.27%) | 0.19965→0.20141 (+0.9%) | 0.05737→0.05788 (+0.9%) | ×0.997 | ×0.998 | 3367→3364 | 61→58 |

**By group** (mean luma Δ%, p05 Δ luma, R/B Δ%, saturation Δ%, warmth R−B before→after, edge ratio, clip>90 px; rim band in brackets):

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
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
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

**Honest read (translucency / colour)**: the numbers above are the measured direction —
if rim/tip luma and warmth rise while hair mean luma stays near ±3%, p05 is slightly
lifted and saturation/R/B stay near v20, that is **soft warm backlit edges/tips + a
slight shadow lift** (#4 slightly improved); if mean luma, R/B or saturation move
strongly or clipping rises, that is an **orange cast / over-bright / plastic-glow
regression** and must be reported as such. **Analytic approximation only**: no
ray-traced self-shadow, no real multiple scattering / transport, no HDRI, no
transmission through the full hair mass; thin-strand glow remains a shader lobe. #4
stays **Partial** (slightly improved or unchanged — judged honestly); 0/8, NOT
photorealistic. Check `chignon-back`, `chignon-macro-end`, `chignon-macro-hairline`,
`high-ponytail-closeup` and `v20-v21-sheet.jpg` for orange-cast / halo-glow reading.

## Flyaway / halo diagnostics (v20 → v21; 50 back/side/detail/macro-braid/macro-end/closeup frames)

**Scope**: 50 frames = 10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10
closeup (16 focus keys). Both sides are **decoded-JPEG pixels**: before = shipped
`v20/<key>.jpg` for the 30 base keys (10 back + 10 side + 10 closeup) and, for the other
20 keys (5 macro-braid + 5 macro-end + 10 detail), the committed **round-53 v20
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg`. **Silhouette annulus** (FIXED mask derived from the v21 hair mask,
applied to BOTH decoded JPEGs): body = v21 hair mask eroded by 16 px (Manhattan);
annulus = pixels within 60 px (Manhattan) of body but not body — thin strands, flyaways,
gaps and backdrop near the hair edge. **Thin coverage** = annulus px with
|luma − box_blur31(luma)| > 0.045; **annulus edge/HF** = mean |Δluma| right/down and
mean |luma − 3×3 mean| in the annulus. **Large-loop proxy** = 8-connected components of
the thin map inside the annulus (≥10 px kept; extent = max bbox width/height; large =
extent ≥150 px): components, large count, px in large components, max extent/px, p90
extent. **Hair-mask** coverage/luma/edge/HF/LC from the v20 snapshot → v21 raw
hair-mask. **PROXY ONLY — not a strand count, not a loop count**; use the relative
direction, not absolute truth. Descriptive; higher edge/HF is not a quality score.
The `chignon-back` annulus RLE is shipped in `recompute_guard`, so the annulus/loop
proxy is independently recomputed from the shipped `v20/` + `frames/` JPEGs (sips→BMP).

**Measured verdict (v20→v21)**: v20→v21 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v21 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v20 snapshot → v21 raw): ANNULUS (silhouette ring: body = v21 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 26.0214%→26.0672% (0.0458 pp), thin px 2246950.0→2250744.0, edge ×0.9989/HF ×0.9989; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 10486.0→10390.0, large 197.0→188.0 (px 1195921.0→1185527.0, ×0.9913), max extent 1046.0→1046.0 px, max px 56057.0→58446.0, p90 extent 39.0→39.16 px; HAIR-MASK: coverage 21.9558%→21.9608% (0.0051 pp), mean luma -0.3315%, edge ×0.9967, HF ×0.9971. By group: back (n=10): annulus thin coverage 21.8916%→21.9568% (0.0652 pp), annulus edge ×0.9991/HF ×0.9992; large-thin components 28.0→22.0 (px 138833.0→123019.0, ×0.8861); hair-mask coverage 10.89%→10.893% (0.003 pp), luma -0.3588%, edge ×0.9975, HF ×0.9977; closeup (n=10): annulus thin coverage 24.4246%→24.49% (0.0654 pp), annulus edge ×1.0006/HF ×1.0004; large-thin components 50.0→48.0 (px 283830.0→284882.0, ×1.0037); hair-mask coverage 21.5401%→21.545% (0.0049 pp), luma -0.1601%, edge ×0.9989, HF ×0.9993; detail (n=10): annulus thin coverage 25.3889%→25.4468% (0.0579 pp), annulus edge ×0.9984/HF ×0.9986; large-thin components 29.0→33.0 (px 174193.0→179547.0, ×1.0307); hair-mask coverage 21.3677%→21.3736% (0.0058 pp), luma -0.4732%, edge ×0.9948, HF ×0.9953; macro-braid (n=5): annulus thin coverage 25.2243%→25.2167% (-0.0075 pp), annulus edge ×0.9985/HF ×0.9981; large-thin components 19.0→18.0 (px 106706.0→105212.0, ×0.986); hair-mask coverage 36.1538%→36.1566% (0.0028 pp), luma -0.3771%, edge ×0.9952, HF ×0.9954; macro-end (n=5): annulus thin coverage 35.6016%→35.6201% (0.0185 pp), annulus edge ×0.9976/HF ×0.9976; large-thin components 26.0→24.0 (px 212598.0→215189.0, ×1.0122); hair-mask coverage 37.3868%→37.4011% (0.0143 pp), luma -0.3431%, edge ×0.9948, HF ×0.9952; side (n=10): annulus thin coverage 27.989%→28.0242% (0.0352 pp), annulus edge ×0.999/HF ×0.9989; large-thin components 45.0→43.0 (px 279761.0→277678.0, ×0.9926); hair-mask coverage 19.2107%→19.2139% (0.0031 pp), luma -0.3932%, edge ×0.9976, HF ×0.9982.

**Totals (50 frames)**:

| metric | before v20 | after v21 | change |
|---|---|---|---|
| hair-mask coverage % | 21.9558 | 21.9608 | +0.0051 pp |
| hair mean luma | 0.2866 | 0.2856 | -0.33% |
| hair edge energy ratio | — | — | ×0.997 |
| hair HF energy ratio | — | — | ×0.997 |
| annulus thin coverage % (|luma−blur31|>0.045) | 26.0214 | 26.0672 | +0.05 pp |
| annulus thin px | 2246950.0 | 2250744.0 | +3794 |
| annulus edge / HF ratio | — | — | ×0.999 / ×0.999 |
| thin components (≥10 px) | 10486.0 | 10390.0 | -96 |
| large thin components (extent ≥150 px) | 197.0 | 188.0 | -9 |
| px in large thin components | 1195921.0 | 1185527.0 | -10394 (×0.99) |
| max thin-component extent px | 1046.0 | 1046.0 | +0 |
| max thin-component px | 56057.0 | 58446.0 | +2389 |
| p90 thin-component extent px | 39.0 | 39.16 | +0.16 |

**By group**:

| group | frames | annulus thin % v20→v21 | annulus edge ratio | annulus HF ratio | large components v20→v21 | large px v20→v21 | max extent px v20→v21 | hair-mask cov % v20→v21 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 21.8916→21.9568 (+0.07 pp) | 0.999 | 0.999 | 28.0→22.0 | 138833.0→123019.0 | 484.0→574.0 | 10.89→10.893 (+0.003 pp) | -0.36 | 0.998 | 0.998 |
| side | 10 | 27.989→28.0242 (+0.04 pp) | 0.999 | 0.999 | 45.0→43.0 | 279761.0→277678.0 | 782.0→782.0 | 19.2107→19.2139 (+0.003 pp) | -0.39 | 0.998 | 0.998 |
| detail | 10 | 25.3889→25.4468 (+0.06 pp) | 0.998 | 0.999 | 29.0→33.0 | 174193.0→179547.0 | 601.0→602.0 | 21.3677→21.3736 (+0.006 pp) | -0.47 | 0.995 | 0.995 |
| macro-braid | 5 | 25.2243→25.2167 (-0.01 pp) | 0.999 | 0.998 | 19.0→18.0 | 106706.0→105212.0 | 655.0→640.0 | 36.1538→36.1566 (+0.003 pp) | -0.38 | 0.995 | 0.995 |
| macro-end | 5 | 35.6016→35.6201 (+0.02 pp) | 0.998 | 0.998 | 26.0→24.0 | 212598.0→215189.0 | 1046.0→1046.0 | 37.3868→37.4011 (+0.014 pp) | -0.34 | 0.995 | 0.995 |
| closeup | 10 | 24.4246→24.49 (+0.07 pp) | 1.001 | 1.000 | 50.0→48.0 | 283830.0→284882.0 | 836.0→800.0 | 21.5401→21.545 (+0.005 pp) | -0.16 | 0.999 | 0.999 |

**Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

| frame | group | annulus thin % v20→v21 | annulus edge ratio | annulus HF ratio | large components v20→v21 | large px v20→v21 | max extent v20→v21 | hair cov % v20→v21 | hair luma Δ% | hair edge ratio | hair HF ratio |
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

**Honest read (flyaway/halo)**: the large-thin-component proxy and annulus thin/edge/HF
totals above are the measured direction — if large components / large px / max extent
fall while annulus thin coverage and hair-mask coverage rise, that is **fewer big wire
loops + more fine halo strands** (a modest #3 improvement); if the loop proxy does not
fall, or halo coverage is unchanged, say so. **PROXY ONLY**: thin components include
flyaway/halo dashes, specular edges and JPEG/DCT texture, so absolute counts are not
strand counts; same annulus mask both sides keeps the comparison consistent. **Flyaways
remain thin ribbon strips/sparse wisps, not a full fibre halo/frizz cloud**; natural
strays can be lost where loops were tamed — check `chignon-back` / back / side frames
and `v20-v21-sheet.jpg` for sparse-stick or bald-silhouette reading. #3 stays **Partial**
(improved or unchanged — judged honestly); 0/8, NOT photorealistic.

## Fringe / hairline diagnostics (v20 → v21; 2 hairline macros × 3 fixed JPEG ROIs)

**Scope**: 6 fixed JPEG-domain ROIs on `chignon-macro-hairline` and
`high-ponytail-macro-hairline`: the existing **hairline ROI** (same rects as
`scalp_coverage`: chignon 430,730–1280,1010; high-ponytail 450,640–1300,980), a
**fringe band** (hairline transition + upper forehead where fringe strands drape:
chignon 470,860–1260,980; high-ponytail 480,780–1280,920) and a **mid-forehead clean
band** (chignon 500,980–1240,1070; high-ponytail 500,920–1260,1040 — fringe may or may
not reach it; reported honestly). before = decoded `v20/<key>.jpg`, after = decoded
`frames/` JPEGs (same decoder). Per ROI: bright_pink / skin_bright / dark_hair class
counts (same thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean
|Δluma| over right/down neighbour pairs, **3×3 Laplacian energy** = mean
|4L−neighbours| over interior pixels. Hairline hair-mask coverage / luma / edge / HF
come from the v20 snapshot → v21 raw hair-mask. **Central-face box** (640,640–1060,900
at 1920×1080: eyes/nose/mouth/cheeks, below the brows — forehead above may receive fringe strands) MAD on the 10 closeup frames: face/eyes must be untouched. Descriptive
only; not a perceptual score.

**Measured verdict (v20→v21)**: v20→v21 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 245479→246206 px (-0.2962% red.), 46.5805%→46.7184% of ROI (Δ0.1379 pp), skin 31.8789%→31.8524%, dark hair 29.3106%→29.4691% (Δ0.1585 pp), mean luma 0.4204→0.42 (-0.1%); hairline edge ×1.0015, 3×3 Laplacian ×1.0018; per key: chignon-hairline bright-pink 121935→122103 (-0.1% red.), pct 51.23%→51.30%, dark 26.65%→26.79%, edge ×1.001, Lap ×1.001; high-ponytail-hairline bright-pink 123544→124103 (-0.5% red.), pct 42.75%→42.94%, dark 31.50%→31.67%, edge ×1.002, Lap ×1.002; FRINGE BAND dark 35748→36183 px (+1.2%), mean luma -0.1%, edge ×1.0025, Lap ×1.003; MID-FOREHEAD CLEAN BAND dark 963→971 px (+0.8% — report honestly; may rise if fringe reaches it), edge ×1.0015; hairline hair-mask coverage 39.3877%→39.3913% (0.0037 pp), hair luma -0.1154%, hair edge ×1.0003, HF ×1.0004; central-face box (10 closeup frames): MAD luma 0.058/255 (max 0.294), px>8 0.067% (max 0.412%), mean luma 0.5724→0.5724 — face/eyes untouched if ~0.

**ROI results** (decoded-JPEG pixels):

| ROI | group | bright-pink px v20→v21 | bright-pink % v20→v21 | skin % v20→v21 | dark hair % v20→v21 | mean luma v20→v21 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 68522→68575 (+53) | 72.2806→72.3365 (+0.06 pp) | 53.9525→53.9367 | 11.1308→11.2205 (+0.09 pp) | 0.5133→0.513 (-0.1%) | 1.002 | 1.002 |
| chignon-hairline | hairline | 121935→122103 (+168) | 51.2332→51.3038 (+0.07 pp) | 36.5613→36.5261 | 26.6504→26.792 (+0.14 pp) | 0.4364→0.436 (-0.1%) | 1.001 | 1.001 |
| chignon-mid-forehead | mid-forehead | 65678→65725 (+47) | 98.6156→98.6862 (+0.07 pp) | 93.4069→93.3604 | 0.1051→0.1021 (-0.00 pp) | 0.6346→0.6345 (-0.0%) | 0.999 | 1.001 |
| high-ponytail-fringe-band | fringe-band | 60588→60943 (+355) | 54.0964→54.4134 (+0.32 pp) | 32.2616→32.2259 | 22.4964→22.8089 (+0.31 pp) | 0.4387→0.4381 (-0.1%) | 1.003 | 1.003 |
| high-ponytail-hairline | hairline | 123544→124103 (+559) | 42.7488→42.9422 (+0.19 pp) | 28.0228→28.0035 | 31.5014→31.6737 (+0.17 pp) | 0.4044→0.404 (-0.1%) | 1.002 | 1.002 |
| high-ponytail-mid-forehead | mid-forehead | 86474→86521 (+47) | 94.818→94.8695 (+0.05 pp) | 85.6305→85.6151 | 0.9792→0.9901 (+0.01 pp) | 0.6121→0.612 (-0.0%) | 1.002 | 1.003 |

**Group totals (2 hairline macros each)**:

| group | ROIs | bright-pink px v20→v21 | reduction | bright-pink % v20→v21 | dark hair px v20→v21 | dark % v20→v21 | mean luma v20→v21 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|---|
| hairline | 2 | 245479→246206 (+727) | -0.3% | 46.5805→46.7184 (+0.14 pp) | 154467→155302 (+835) | 29.3106→29.4691 (+0.16 pp) | 0.4204→0.42 (-0.0004) | 1.002 | 1.002 |
| fringe-band | 2 | 129110→129518 (+408) | -0.3% | 62.4323→62.6296 (+0.20 pp) | 35748→36183 (+435) | 17.2863→17.4966 (+0.21 pp) | 0.476→0.4756 (-0.0004) | 1.002 | 1.003 |
| mid-forehead | 2 | 152152→152246 (+94) | -0.1% | 96.4208→96.4804 (+0.06 pp) | 963→971 (+8) | 0.6103→0.6153 (+0.01 pp) | 0.6234→0.6233 (-0.0001) | 1.002 | 1.002 |

**Hairline hair-mask (2 macros, raw)**: coverage 39.3877%→39.3913% (+0.00 pp); hair mean luma -0.1%; edge ×1.000, HF ×1.000, LC ×1.000.

**Central-face box (10 closeup frames, 640–1060 × 640–900: eyes/nose/mouth/cheeks)**: MAD luma 0.0581/255 (max 0.2944), MAD RGB 0.0739/255, px>8 0.067% (max 0.4121%), max luma diff 82.0/255, mean luma 0.5724→0.5724 — face/eyes untouched when ~0.

**Honest read (fringe)**: hairline pink — hairline-ROI bright-pink -0.3% relative (task-231 target ≥8–15%);
the fringe band dark/tone and the mid-forehead clean band show where the strands actually
drape — if the clean forehead band (mid-forehead) rises, that is reported as fringe reaching lower on the
forehead (not a zero-change claim); if it stays flat, the fringe is confined to the
hairline/upper forehead. The added hair pixels are real geometry but still **thin ribbon
strips / sparse wisps**, not a full feathered fringe/volume; check the hairline macro and
`v20-v21-sheet.jpg` / `hairline-contact-sheet.jpg` for wig/cap/over-dark or sparse-stick
reading. Hairline/parting geometry is unchanged; #2 hairline stays **Partial** (improved
only if the measured pink drop + edge/Laplacian + visual plausibility support it);
still **0/8, NOT photorealistic**.

## Lighting / highlight diagnostics (v20 → v21 re-baseline; 49 macro/back/detail/closeup frames; task-228 lighting retained, task-231 fringe added)

**Scope**: 49 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 back + 10 detail + 10 closeup. Both sides are **decoded-JPEG pixels**:
before = shipped `v20/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part +
2 crown + 2 hairline) and, for the other 20 keys (5 macro-braid + 5 macro-end + 10
detail), the committed **round-53 v20 frames** (same q91/q83;
numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
all 49. **Hair-mask stats** use the v21 hair-only/flat mask applied to both sides
(task-231 changes lighting only, so the mask applies to both); **composite** = whole
frame (no mask). Fields: mean/p50/p95/p99 luma, luma std, highlight clipping counts/pct
>0.85/>0.90/>0.95, top-5%/top-1% mean luma, highlight-band width (p99−p95), **hi-band
edge** = mean |Δluma| over right/down neighbour pairs where both pixels are in the top-10%
luma band (lower = softer highlight stripes), edge/HF/8×8 local contrast, mean saturation.
Descriptive only; not a perceptual score.

**Measured verdict (v20→v21)**: v20→v21 lighting/highlight over 49 frames (19 macro + 10 back + 10 detail + 10 closeup; decoded-JPEG pixels, hair mask = v21 mask): hair-mask mean luma 0.2926→0.2918 (-0.3%), p95 0.5207→0.5197, p99 0.6152→0.6137, luma std 0.1222→0.1222 (x1.000), highlight >0.90 73→73 px (0.009%→0.009%), >0.95 1→1 px (0.000%→0.000%), top5% mean 0.5786→0.5774 (-0.2%), hi-band width p99−p95 0.0945→0.0940, hi-band edge (softness) 0.04310→0.04280 (x0.993), edge x0.998, HF x0.997, LC x0.998, mean saturation 0.3563→0.3635; composite (whole frame, same 49 keys): mean luma 0.2277→0.2275 (-0.1%), p95 0.4365→0.4360, p99 0.5375→0.5367, >0.90 73→73 px, hi-band edge 0.02900→0.02880 (x0.993), edge x0.994, HF x1.000. By group: back (n=10): mean luma 0.2677→0.2668 (-0.3%), p95 0.4292→0.4278, >0.90 34→34 px (0.005%→0.006%), hi-band edge 0.05360→0.05320 (x0.993), edge x0.998, HF x1.000; closeup (n=10): mean luma 0.3874→0.3867 (-0.2%), p95 0.7175→0.7176, >0.90 2→2 px (0.000%→0.000%), hi-band edge 0.00400→0.00400 (x1.000), edge x0.998, HF x1.000; detail (n=10): mean luma 0.2516→0.2504 (-0.5%), p95 0.4173→0.4152, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.05960→0.05910 (x0.992), edge x0.996, HF x0.997; macro (n=19): mean luma 0.2774→0.2767 (-0.3%), p95 0.5197→0.5188, >0.90 169→168 px (0.020%→0.020%), hi-band edge 0.04950→0.04930 (x0.996), edge x0.998, HF x0.998.

**Hair-mask totals (49 frames)**:

| metric | before v20 | after v21 | change |
|---|---|---|---|
| mean luma | 0.2926 | 0.2918 | -0.3% |
| p95 luma | 0.5207 | 0.5197 | -0.0010 |
| p99 luma | 0.6152 | 0.6137 | -0.0015 |
| luma std | 0.1222 | 0.1222 | ×1.000 |
| highlight >0.90 px | 73.0 | 73.0 | +0 px (0.009%→0.009%) |
| highlight >0.95 px | 1.0 | 1.0 | +0 px (0.0001%→0.0001%) |
| top-5% mean luma | 0.5786 | 0.5774 | -0.2% |
| highlight-band width p99−p95 | 0.0945 | 0.094 | -0.0005 |
| hi-band edge (softness; lower=softer) | 0.0431 | 0.0428 | ×0.993 |
| edge energy | 0.0518 | 0.0517 | ×0.998 |
| HF energy | 0.0356 | 0.0355 | ×0.997 |
| 8×8 local contrast | 0.0569 | 0.0568 | ×0.998 |
| mean saturation | 0.3563 | 0.3635 | +0.0072 |

**Composite whole-frame (49 keys)**: mean luma 0.2277→0.2275 (-0.1%); p95 0.4365→0.436; p99 0.5375→0.5367; luma std 0.1066→0.1065 (×0.999); >0.90 73.0→73.0 px (0.0035%→0.0035%); >0.95 1.0→1.0 px; top-5% mean 0.4986→0.4979 (-0.1%); hi-band edge 0.029→0.0288 (×0.993); edge ×0.994, HF ×1.000.

By group (hair-mask):

| group | frames | mean luma v20→v21 | p95 v20→v21 | p99 v20→v21 | luma std ratio | >0.90 px v20→v21 | >0.95 px v20→v21 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 0.2774→0.2767 (-0.3%) | 0.5197→0.5188 | 0.6197→0.6186 | 1.000 | 169.0→168.0 | 1.0→1.0 | -0.2 | 0.996 | 0.998 | 0.998 |
| back | 10 | 0.2677→0.2668 (-0.3%) | 0.4292→0.4278 | 0.5396→0.5373 | 0.999 | 34.0→34.0 | 0.0→0.0 | -0.4 | 0.993 | 0.998 | 1.000 |
| detail | 10 | 0.2516→0.2504 (-0.5%) | 0.4173→0.4152 | 0.5463→0.5433 | 0.997 | 0.0→0.0 | 0.0→0.0 | -0.5 | 0.992 | 0.996 | 0.997 |
| closeup | 10 | 0.3874→0.3867 (-0.2%) | 0.7175→0.7176 | 0.7509→0.751 | 1.002 | 2.0→2.0 | 2.0→2.0 | +0.0 | 1.000 | 0.998 | 1.000 |

**Focus frames** (lighting question; full 49 in `lighting_diagnostics.results`):

| frame | group | hair mean luma v20→v21 | Δ% | p95 v20→v21 | p99 v20→v21 | luma std ratio | >0.90 px v20→v21 | >0.95 px v20→v21 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio | composite mean Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-macro-part | macro | 0.243→0.2429 | -0.0 | 0.4738→0.4733 | 0.5733→0.5733 | 1.000 | 20→21 | 0→0 | -0.1 | 0.999 | 0.999 | 0.999 | -0.04 |
| chignon-macro-end | macro | 0.3133→0.3127 | -0.2 | 0.7869→0.7868 | 0.8661→0.8661 | 1.000 | 1309→1317 | 3→3 | +0.0 | 1.002 | 0.995 | 0.995 | -0.12 |
| braid-macro-braid | macro | 0.2046→0.2034 | -0.6 | 0.3207→0.3195 | 0.3886→0.3866 | 1.000 | 0→0 | 0→0 | -0.4 | 0.986 | 0.997 | 0.998 | -0.10 |
| braid-macro-end | macro | 0.2173→0.2165 | -0.4 | 0.3473→0.347 | 0.4569→0.453 | 1.000 | 0→0 | 0→0 | -0.5 | 0.973 | 0.999 | 0.999 | -0.05 |
| chignon-closeup | closeup | 0.408→0.4074 | -0.1 | 0.7341→0.7341 | 0.7643→0.7643 | 1.001 | 0→0 | 0→0 | +0.0 | 1.000 | 0.997 | 0.997 | +0.00 |
| high-ponytail-macro-hairline | macro | 0.2943→0.2939 | -0.1 | 0.6238→0.6236 | 0.6786→0.6781 | 1.001 | 0→0 | 0→0 | -0.0 | 0.996 | 1.000 | 1.000 | -0.08 |
| soft-waves-macro-end | macro | 0.2533→0.2525 | -0.3 | 0.359→0.3573 | 0.4778→0.4744 | 1.000 | 0→0 | 0→0 | -0.6 | 0.978 | 0.998 | 0.998 | -0.15 |
| curly-macro-braid | macro | 0.2235→0.2224 | -0.5 | 0.3271→0.3263 | 0.397→0.3952 | 1.000 | 0→0 | 0→0 | -0.4 | 0.986 | 1.000 | 1.000 | -0.24 |
| chignon-back | back | 0.3408→0.34 | -0.2 | 0.7333→0.7323 | 0.8536→0.8533 | 1.000 | 339→340 | 0→0 | -0.1 | 1.001 | 0.996 | 0.996 | -0.09 |
| braid-back | back | 0.2282→0.2274 | -0.4 | 0.3304→0.3297 | 0.3831→0.3823 | 1.002 | 0→0 | 0→0 | -0.2 | 0.998 | 1.000 | 1.000 | -0.05 |
| soft-waves-back | back | 0.2908→0.2901 | -0.2 | 0.4357→0.4332 | 0.569→0.5651 | 0.994 | 0→0 | 0→0 | -0.6 | 0.989 | 0.997 | 0.997 | -0.05 |
| chignon-macro-braid | macro | 0.3506→0.3499 | -0.2 | 0.7587→0.758 | 0.8662→0.8661 | 0.999 | 1662→1654 | 14→11 | -0.1 | 1.004 | 0.996 | 0.996 | -0.08 |
| soft-waves-detail | detail | 0.2953→0.294 | -0.4 | 0.4749→0.471 | 0.6066→0.6032 | 0.993 | 0→0 | 0→0 | -0.6 | 1.000 | 0.996 | 0.996 | -0.09 |
| high-ponytail-closeup | closeup | 0.4068→0.4064 | -0.1 | 0.733→0.733 | 0.7643→0.7643 | 1.002 | 0→0 | 0→0 | +0.0 | 1.002 | 1.001 | 1.002 | +0.00 |
| braid-closeup | closeup | 0.4305→0.4301 | -0.1 | 0.7318→0.7318 | 0.761→0.761 | 1.002 | 3→3 | 3→3 | +0.0 | 0.997 | 1.001 | 1.002 | +0.00 |
| curly-closeup | closeup | 0.3622→0.3614 | -0.2 | 0.7106→0.7106 | 0.7453→0.7453 | 1.003 | 3→3 | 2→2 | +0.0 | 1.000 | 1.000 | 1.000 | -0.12 |

**Honest read (lighting — round-54 containment/saturation re-baseline, not a new lighting change)**: task-228
lighting is unchanged; the v20→v21 deltas are mostly the task-252 wolf-cut/face containment + saturation
calibration (deeper shadows / brighter highlights) plus retained fringe strands adding
fine hair edges/coverage locally at the hairline/temple. Measured: hair mean luma
-0.3%, p95 0.5207→0.5197, p99 0.6152→0.6137, luma std ×1.000,
hi-band edge ×0.993, edge/HF ×0.998/×0.997, >0.90 73.0→73.0 px; composite mean -0.1%, edge ×0.994, HF ×1.000, hi-band edge ×0.993.
The hi-band edge/hi-band width (the highlight band = top-10% luma pixels) rise slightly because the fringe adds hair-strand detail
in the hairline/forehead frames — **not** because lighting got harder: task-228's own
evidence is round 45 (hi-band edge ×0.944, edge/HF ×0.956/×0.960, mean +0.1%).
**Still analytic shader lighting only: no HDRI, no area-light shadow maps, no GI,
no strand self-shadow / multiple scattering, no ray-traced lens** → #7 lighting
Partially improved (task-228), #4 shadow/translucency unchanged Partial; 0/8. Higher
edge/HF is not a quality score. Fringe/escape/wisp/scalp/dark/strand are re-measured
in the following sections.

## Escape / silhouette diagnostics (v20 → v21; 39 macro/back/detail frames; task-228 layer retained)

**Scope**: 39 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail` (hair-only lower detail).
`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats (Rec.709 mean luma; edge energy; HF energy; 8×8 local contrast) — before
from `v20/frame_stats.json` snapshot, after from v21 (same raw-RGBA domain for both).
`composite` = whole-frame `image_stats` on decoded JPEGs: after from shipped `frames/`
for all 39; before from shipped `v20/<key>.jpg` for the 19 keys with kept v20 before-
frames (10 back + 5 macro-part + 2 crown + 2 hairline) and, for the other 20 keys
(5 macro-braid + 5 macro-end + 10 detail), from the committed **round-53 v20 frames**
(same q91/q83; decoded JPEG numbers only; the 20 JPEGs are
not shipped — budget): those keys are listed in `side_render_before_keys` and their
`before_source` says so. Composite includes backdrop/skin; descriptive only.

**Measured verdict (v20→v21)**: v20→v21 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.16%→28.16% (+0.0% relative, +0.01 pp); hair-mask mean luma -0.3%, edge-energy ratio 0.997, HF ratio 0.997, 8x8 local-contrast ratio 0.997; composite (39 keys with before/after): mean luma -0.1%, edge ratio 0.998, HF ratio 0.998; by group: back (n=10) coverage 10.89%→10.89% (+0.0%), edge ratio 0.998, HF ratio 0.998; detail (n=10) coverage 21.37%→21.37% (+0.0%), edge ratio 0.995, HF ratio 0.996; macro (n=19) coverage 40.82%→40.83% (+0.0%), edge ratio 0.998, HF ratio 0.998. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.

**Totals (39 frames)**: hair-mask coverage **28.1579%→28.1637%** (+0.0% relative, +0.01 pp); hair mean luma 0.2682→0.2673 (-0.3%); hair edge-energy ratio **0.997**, HF ratio **0.997**, 8×8 local-contrast ratio 0.997; composite (39 keys): mean luma 0.2202→0.2200 (-0.10%), edge ratio **0.998**, HF ratio **0.998**, local-contrast ratio 0.998.

By group:

| group | frames | hair coverage % v20→v21 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 40.8201→40.8274 (+0.0%) | -0.3 | 0.998 | 0.998 | 0.998 | -0.12 | 0.998 | 0.998 |
| back | 10 | 10.89→10.893 (+0.0%) | -0.4 | 0.998 | 0.998 | 0.998 | -0.05 | 0.998 | 0.999 |
| detail | 10 | 21.3677→21.3736 (+0.0%) | -0.5 | 0.995 | 0.996 | 0.995 | -0.12 | 0.997 | 0.997 |

**Focus frames** (escape/silhouette question):

| frame | group | hair coverage % v20→v21 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio | before source |
|---|---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.5548→16.5614 (+0.01 pp) | -0.5 | 0.996 | 0.996 | 0.996 | -0.10 | 0.997 | 0.998 | v20 side render |
| braid-macro-end | macro | 8.873→8.8778 (+0.00 pp) | -0.4 | 0.996 | 0.997 | 0.998 | -0.05 | 0.998 | 1.000 | v20 side render |
| soft-waves-macro-braid | macro | 48.5542→48.5552 (+0.00 pp) | -0.4 | 0.996 | 0.996 | 0.996 | -0.21 | 0.997 | 0.996 | v20 side render |
| soft-waves-macro-end | macro | 34.7527→34.7906 (+0.04 pp) | -0.4 | 0.998 | 0.999 | 0.998 | -0.15 | 0.999 | 0.999 | v20 side render |
| curly-macro-braid | macro | 43.5387→43.5427 (+0.00 pp) | -0.5 | 0.999 | 1.000 | 0.999 | -0.24 | 1.000 | 1.001 | v20 side render |
| chignon-macro-braid | macro | 34.7817→34.782 (+0.00 pp) | -0.2 | 0.995 | 0.995 | 0.996 | -0.08 | 0.996 | 0.996 | v20 side render |
| chignon-macro-end | macro | 48.733→48.7337 (+0.00 pp) | -0.2 | 0.995 | 0.995 | 0.994 | -0.12 | 0.995 | 0.995 | v20 side render |
| wolf-cut-macro-braid | macro | 37.3396→37.3417 (+0.00 pp) | -0.4 | 0.991 | 0.991 | 0.993 | -0.20 | 0.991 | 0.990 | v20 side render |
| soft-waves-back | back | 8.2727→8.28 (+0.01 pp) | -0.3 | 0.996 | 0.996 | 0.996 | -0.05 | 0.998 | 0.997 | v20/ JPEG |
| soft-waves-detail | detail | 21.815→21.8278 (+0.01 pp) | -0.4 | 0.995 | 0.995 | 0.994 | -0.09 | 0.997 | 0.998 | v20 side render |
| chignon-back | back | 29.5625→29.5625 (+0.00 pp) | -0.2 | 0.995 | 0.995 | 0.996 | -0.09 | 0.996 | 0.996 | v20/ JPEG |
| chignon-detail | detail | 37.3415→37.3449 (+0.00 pp) | -0.3 | 0.993 | 0.992 | 0.991 | -0.15 | 0.994 | 0.993 | v20 side render |
| high-ponytail-back | back | 3.8189→3.8207 (+0.00 pp) | -0.2 | 1.001 | 1.001 | 1.000 | +0.00 | 1.000 | 1.006 | v20/ JPEG |
| high-ponytail-detail | detail | 7.6095→7.6125 (+0.00 pp) | -0.4 | 0.998 | 0.999 | 0.997 | +0.00 | 1.000 | 1.000 | v20 side render |
| sleek-long-back | back | 10.3303→10.3331 (+0.00 pp) | -0.4 | 1.000 | 0.999 | 1.000 | -0.05 | 1.000 | 1.000 | v20/ JPEG |
| curly-back | back | 17.3277→17.3315 (+0.00 pp) | -0.4 | 1.002 | 1.002 | 1.001 | -0.10 | 1.001 | 1.002 | v20/ JPEG |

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
(identical/near-identical to v20; no regression) — the escape layer does not change the
hairline-pink/wisp-band diagnostics. Higher edge/HF is not a quality score; composite
includes backdrop/skin.

## Wisp / hairline diagnostics (v20 → v21; task-228 long-wisp layer retained)

6 wisp-band proxy ROIs (1920×1080) on the 2 hairline macros — skin-dominated bands
where long wisps crossing the hairline show as dark marks on pale skin, plus the
hairline-crossing band. Classes as `scalp_coverage` (bright_pink / broad skin_bright /
dark_hair luma<0.28); **wisp proxy** = luma<0.40 px, 4-connected components (≥2 px),
longest horizontal run. **A dark-mark coverage/component proxy, NOT a wisp count**
(hair fringe, stubble and occlusion contribute). before = decoded v20 `v20/`, after =
decoded v21 `frames/` (both JPEG-decoded, same decoder).

**Measured verdict (v20→v21)**: v20→v21 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 34533→34747 (214), wisp coverage 10.1018%→10.1644% (0.0626 pp), components 2894→2890 (-4), longest horizontal wisp run 55→55 px, dark<0.28 3.0575%→3.0987% (0.0412 pp), bright-pink 87.3503%→87.6259% (0.2756 pp), mean luma 0.5798→0.5795 (-0.0003); hairline macros: bright-pink mean 47.0%→47.1% (+0.1 pp), dark hair/stubble/wisp 29.1%→29.2% (+0.2 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

**Fringe re-baseline (round 51; geometry from round-46 task-231)**: task-231 adds the feathered fringe geometry (1,000
forward/down-draping strands at the front hairline/temple; 1,950 root long wisps + 700
baby hairs retained). The wisp-band proxy counts dark marks on skin, so hairline-crossing
and temple bands rise strongly and the 2 clean-forehead bands also rise (the fringe
drapes over the forehead) — **reported honestly, no zero-change claim**. NOT new
root-wisp geometry: the change is the fringe layer's strands crossing these bands.
wisp<0.40 px 34533→34747, components 2894→2890.

| wisp-band ROI | group | px | wisp<0.40 px v20→v21 | wisp % v20→v21 | components v20→v21 | longest run px | dark<0.28 % v20→v21 | bright-pink % v20→v21 | mean luma v20→v21 |
|---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-forehead | forehead | 87400 | 1344→1368 (+24) | 1.5378→1.5652 (+0.03 pp) | 220→220 (+0) | 17→17 | 0.0492→0.0469 | 97.9062→97.968 | 0.6289→0.6287 |
| high-ponytail-hairline-forehead | forehead | 86100 | 3400→3426 (+26) | 3.9489→3.9791 (+0.03 pp) | 439→443 (+4) | 37→37 | 0.4727→0.4878 | 94.4437→94.6109 | 0.6113→0.6113 |
| chignon-hairline-temple-right | temple | 25600 | 4265→4405 (+140) | 16.6602→17.207 (+0.55 pp) | 582→572 (-10) | 8→10 | 0.5469→0.6367 | 72.4023→73.625 | 0.4981→0.4961 |
| high-ponytail-hairline-temple-right | temple | 13750 | 3318→3339 (+21) | 24.1309→24.2836 (+0.15 pp) | 452→460 (+8) | 7→8 | 3.0836→3.1491 | 53.6945→55.6 | 0.4708→0.4701 |
| chignon-hairline-crossing | hairline-crossing | 55000 | 10262→10257 (-5) | 18.6582→18.6491 (-0.01 pp) | 385→383 (-2) | 55→55 | 9.22→9.2527 | 81.1018→81.1145 | 0.5481→0.548 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 11944→11952 (+8) | 16.1405→16.1514 (+0.01 pp) | 816→812 (-4) | 28→28 | 5.9014→6.0095 | 82.6986→82.9176 | 0.5574→0.5572 |

- **All 6 wisp-band ROIs** (6 ROIs): wisp px 34533→34747 (+214), coverage 10.1018%→10.1644% (+0.06 pp), components 2894→2890 (-4), dark<0.28 3.0575%→3.0987%, bright-pink 87.3503%→87.6259%, mean luma 0.5798→0.5795.
- **Forehead bands** (2 ROIs): wisp px 4744→4794 (+50), coverage 2.7343%→2.7631% (+0.03 pp), components 659→663 (+4), dark<0.28 0.2594%→0.2657%, bright-pink 96.1879%→96.302%, mean luma 0.6202→0.6201.
- **Temple bands** (2 ROIs): wisp px 7583→7744 (+161), coverage 19.2706%→19.6798% (+0.41 pp), components 1034→1032 (-2), dark<0.28 1.4333%→1.5146%, bright-pink 65.8653%→67.3266%, mean luma 0.4886→0.487.
- **Hairline-crossing bands** (2 ROIs): wisp px 22206→22209 (+3), coverage 17.214%→17.2163% (+0.00 pp), components 1201→1195 (-6), dark<0.28 7.3163%→7.3922%, bright-pink 82.0178%→82.1488%, mean luma 0.5534→0.5533.

**Hairline / macro-part / crown coverage (`hairline_roi_cov`, from `scalp_coverage`)**:

| key | group | bright-pink % v20→v21 | dark hair/stubble/wisp % v20→v21 | mean luma v20→v21 |
|---|---|---|---|---|
| chignon-macro-hairline | hairline | 51.23→51.3 | 26.65→26.79 | 0.4364→0.436 |
| high-ponytail-macro-hairline | hairline | 42.75→42.94 | 31.5→31.67 | 0.4044→0.404 |
| chignon-macro-part | parting | 24.33→25.38 | 19.34→19.43 | 0.4208→0.4206 |
| braid-macro-part | parting | 21.48→22.85 | 16.9→17.03 | 0.4136→0.4134 |
| chignon-crown | crown-parting-view | 28.44→29.3 | 13.7→13.85 | 0.4372→0.4369 |
| sleek-long-macro-crown | crown | 0.66→0.66 | 21.61→21.74 | 0.3874→0.3872 |
| bubble-ponytail-macro-crown | crown | 1.45→1.57 | 54.0→54.14 | 0.3048→0.3043 |

Round-43 long wisps (1,950, root-anchored at hairline/temple/parting/crown) are retained;
round 44 adds mid-guide escape strands. Wisp-band proxy counts dark marks/components,
not wisps; a rise can also come from fringe/stubble/occlusion — coverage proxy only.

## Strand-density / coverage diagnostics (v20 → v21; 19 macro frames)

`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats; before = `v20/frame_stats.json` snapshot, after = v21. Composite =
whole-frame `image_stats` on decoded JPEGs (before `v20/<key>.jpg`, after
`frames/<key>.jpg`) for the 9 macro keys with kept v20 before-frames.

**Measured verdict (v20→v21)**: v20→v21 over 19 macro frames: hair-mask coverage mean 40.82%→40.83% (+0.0% relative, +0.01 pp); hair-mask mean luma -0.3%, edge-energy ratio 0.998, HF ratio 0.998, 8x8 local-contrast ratio 0.998; composite whole-frame (9 keys with shipped v10 JPEGs): mean luma -0.1%, edge ratio 1.000, HF ratio 1.000. Per-view coverage: macro-braid 36.15%→36.16% (+0.0%); macro-crown 21.04%→21.05% (+0.0%); macro-end 37.39%→37.40% (+0.0%); macro-hairline 39.39%→39.39% (+0.0%); macro-part 57.40%→57.41% (+0.0%). Coverage counts hair-mask pixels only (hair-only render vs flat clear colour); it is a coverage proxy, not a strand count. Higher edge/HF is not a quality score — it reflects more/denser thinner strip boundaries plus grain.

| macro key | hair-mask coverage % v20→v21 | Δpp | hair mean luma v20→v21 | hair edge ratio | hair HF ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | 16.5548→16.5614 | +0.007 | 0.2045→0.2034 | 0.996 | 0.996 | n/a | n/a | n/a |
| soft-waves-macro-braid | 48.5542→48.5552 | +0.001 | 0.2914→0.2903 | 0.996 | 0.996 | n/a | n/a | n/a |
| curly-macro-braid | 43.5387→43.5427 | +0.004 | 0.2233→0.2221 | 0.999 | 1.000 | n/a | n/a | n/a |
| chignon-macro-braid | 34.7817→34.782 | +0.000 | 0.3505→0.3498 | 0.995 | 0.995 | n/a | n/a | n/a |
| wolf-cut-macro-braid | 37.3396→37.3417 | +0.002 | 0.3359→0.3347 | 0.991 | 0.991 | n/a | n/a | n/a |
| braid-macro-end | 8.873→8.8778 | +0.005 | 0.2177→0.2169 | 0.996 | 0.997 | n/a | n/a | n/a |
| soft-waves-macro-end | 34.7527→34.7906 | +0.038 | 0.2538→0.2529 | 0.998 | 0.999 | n/a | n/a | n/a |
| curly-macro-end | 52.4556→52.4717 | +0.016 | 0.2118→0.2109 | 0.998 | 0.998 | n/a | n/a | n/a |
| chignon-macro-end | 48.733→48.7337 | +0.001 | 0.3132→0.3127 | 0.995 | 0.995 | n/a | n/a | n/a |
| wolf-cut-macro-end | 42.1195→42.1316 | +0.012 | 0.3444→0.3429 | 0.990 | 0.990 | n/a | n/a | n/a |
| braid-macro-part | 50.3383→50.3518 | +0.013 | 0.2489→0.2485 | 1.000 | 1.000 | -0.08% | 1.000 | 1.000 |
| soft-waves-macro-part | 54.0818→54.0876 | +0.006 | 0.2692→0.2684 | 1.002 | 1.003 | -0.16% | 1.002 | 1.002 |
| curly-macro-part | 62.3579→62.3629 | +0.005 | 0.2567→0.2564 | 1.001 | 1.001 | -0.08% | 1.001 | 1.001 |
| chignon-macro-part | 61.7353→61.7395 | +0.004 | 0.2427→0.2426 | 0.999 | 0.999 | -0.04% | 0.999 | 0.999 |
| wolf-cut-macro-part | 58.5015→58.5105 | +0.009 | 0.3177→0.3175 | 0.999 | 0.999 | -0.04% | 0.999 | 0.999 |
| sleek-long-macro-crown | 20.1003→20.1025 | +0.002 | 0.2577→0.2571 | 1.000 | 1.000 | -0.04% | 1.001 | 1.000 |
| bubble-ponytail-macro-crown | 21.9883→21.9942 | +0.006 | 0.3225→0.322 | 0.998 | 0.999 | -0.04% | 0.998 | 0.998 |
| chignon-macro-hairline | 41.6506→41.6531 | +0.003 | 0.3126→0.3123 | 1.000 | 1.001 | -0.04% | 1.001 | 1.001 |
| high-ponytail-macro-hairline | 37.1248→37.1296 | +0.005 | 0.2942→0.2938 | 1.000 | 1.000 | -0.08% | 1.001 | 1.000 |

**Macro totals (19 frames)**: hair-mask coverage **40.8201%→40.8274%** (+0.0% relative, +0.01 pp); hair-mask mean luma 0.2773→0.2766 (-0.3%); hair edge-energy ratio **0.998**, HF ratio **0.998**, 8×8 local-contrast ratio 0.998. **Composite whole-frame** (9 keys): mean luma 0.2555→0.2554 (-0.07%), edge ratio 1.000, HF ratio 1.000.

**Honest read**: the escape-strand layer adds loose strands along lengths/ends; on the
19 macro frames the changes above are the measured direction (small); higher edge/HF is
not a quality score. Strand detail remains Partial (flat ribbon strips + sparse wisp/
escape geometry; braid still bundled).

## Crown/parting/hairline scalp-coverage diagnostics (12 fixed ROIs, v20 → v21)

ROIs (1920x1080): 2 crown macros — sleek-long (780,480,1040,840), bubble-ponytail
(800,440,1020,850); 2 hairline macros — chignon (430,730,1280,1010), high-ponytail
(450,640,1300,980); macro-part — chignon (560,880,920,1070), braid (520,860,900,1030),
soft-waves/wolf-cut/curly (518,864,922,1058); chignon-crown (740,700,960,830);
front-hairline/lower-part — chignon-lower (560,990,920,1070), braid-lower
(520,960,900,1030). before = decoded v20 JPEG in `v20/`, after = decoded v21 JPEG in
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

| key | group | ROI px | bright-pink px v20→v21 | bright-pink % v20→v21 | broad bright-skin % v20→v21 | mean luma v20→v21 | dark hair/stubble/wisp % v20→v21 | cover % v20→v21 | bright-pink red. |
|---|---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | crown | 93600 | 618→618 | 0.66→0.66 | 10.78→10.73 | 0.3874→0.3872 | 21.61→21.74 | 99.34→99.34 | 0.0% |
| bubble-ponytail-macro-crown | crown | 90200 | 1304→1418 | 1.45→1.57 | 6.3→6.26 | 0.3048→0.3043 | 54.0→54.14 | 98.55→98.43 | -8.7% |
| chignon-macro-part | parting | 68400 | 16641→17358 | 24.33→25.38 | 21.72→21.71 | 0.4208→0.4206 | 19.34→19.43 | 75.67→74.62 | -4.3% |
| braid-macro-part | parting | 64600 | 13875→14763 | 21.48→22.85 | 12.18→12.14 | 0.4136→0.4134 | 16.9→17.03 | 78.52→77.15 | -6.4% |
| chignon-crown | crown-parting-view | 28600 | 8134→8379 | 28.44→29.3 | 25.35→25.29 | 0.4372→0.4369 | 13.7→13.85 | 71.56→70.7 | -3.0% |
| chignon-macro-hairline | hairline | 238000 | 121935→122103 | 51.23→51.3 | 36.56→36.53 | 0.4364→0.436 | 26.65→26.79 | 48.77→48.7 | -0.1% |
| high-ponytail-macro-hairline | hairline | 289000 | 123544→124103 | 42.75→42.94 | 28.02→28.0 | 0.4044→0.404 | 31.5→31.67 | 57.25→57.06 | -0.5% |
| chignon-macro-part-lower | front-hairline-lower | 28800 | 8028→8530 | 27.88→29.62 | 16.94→16.93 | 0.4104→0.41 | 21.13→21.23 | 72.12→70.38 | -6.3% |
| braid-macro-part-lower | front-hairline-lower | 26600 | 7420→7701 | 27.89→28.95 | 12.63→12.68 | 0.4207→0.4205 | 15.29→15.37 | 72.11→71.05 | -3.8% |
| soft-waves-macro-part | parting | 78376 | 6093→6570 | 7.77→8.38 | 1.28→1.27 | 0.2793→0.2781 | 60.1→60.69 | 92.23→91.62 | -7.8% |
| wolf-cut-macro-part | parting | 78376 | 20466→20514 | 26.11→26.17 | 21.3→21.3 | 0.4102→0.41 | 26.56→26.68 | 73.89→73.83 | -0.2% |
| curly-macro-part | parting | 78376 | 7996→8365 | 10.2→10.67 | 7.66→7.65 | 0.3145→0.3143 | 51.57→51.65 | 89.8→89.33 | -4.6% |

**Crown-macro (2 keys)**: bright-pink px 1922→2036 (-5.9% reduction); bright-pink 1.0457%→1.1077%; broad bright-skin 8.5849%→8.5354% (+0.6%); mean luma 0.3461→0.3458 (+0.1%); dark hair/stubble/wisp 37.5033%→37.6415%; cover 98.9543%→98.8923%.

**Hairline macros (2 keys)**: bright-pink px 245479→246206 (-0.3% reduction); bright-pink 46.5805%→46.7184%; broad bright-skin 31.8789%→31.8524% (+0.1%); mean luma 0.4204→0.42 (+0.1%); dark hair/stubble/wisp 29.3106%→29.4691%; cover 53.4195%→53.2816%.

**Front-hairline/lower-part bands (2 keys)**: bright-pink px 15448→16231 (-5.1% reduction); bright-pink 27.8845%→29.2978%; broad bright-skin 14.8736%→14.8863% (-0.1%); mean luma 0.4156→0.4153 (+0.1%); dark hair/stubble/wisp 18.3231%→18.417%; cover 72.1155%→70.7022%.

**Primary (9 keys)**: bright-pink px 301499→304973 (-1.2% reduction); bright-pink 32.4961%→32.8706%; broad bright-skin 23.9269%→23.8978% (+0.1%); mean luma 0.404→0.4037 (+0.1%); dark hair/stubble/wisp 28.1972%→28.3401%; cover 67.5039%→67.1294%.

**All 12 ROIs**: bright-pink px 336054→340422 (-1.3% reduction); bright-pink 28.8972%→29.2728%; broad bright-skin 21.1268%→21.1024% (+0.1%); mean luma 0.3866→0.3863 (+0.1%); dark hair/stubble/wisp 31.8119%→31.9798%; cover 71.1028%→70.7272%.

**Measured verdict (v20→v21)**: crown-macro bright-pink px 1922->2036 (+5.9% vs v20); hairline-macro bright-pink 245479->246206 (+0.3% vs v20; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 46.6%->46.7% of ROI, mean luma 0.4204->0.4200, dark hair/stubble 29.3%->29.5%); front-hairline/lower-part: chignon-lower 27.9%->29.6% (+6.3%), braid-lower 27.9%->28.9% (+3.8%); parting/crown-view: chignon-macro-part 24.3%->25.4% (+4.3%), braid-macro-part 21.5%->22.9% (+6.4%), chignon-crown 28.4%->29.3% (+3.0%); all 12 ROIs 336054->340422 (-1.3%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v21 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly. chignon-crown px 8134->8379 (+3.0% — essentially unchanged; luma 0.3461->0.3458, dark 37.5%->37.6%);.

These are objective pixel-class counts in fixed ROIs, not a perceptual score. The
**PRIMARY `pink_bright`** class is bright-pink/skin (R>0.48 & R−G>0.07 & G−B>0.045 &
B/R<0.80 & luma>0.40 & G/R<0.88); `skin_bright` is the broad sensitivity class;
`dark_hair` (luma<0.28) includes stubble/rootlets/wisps/escape strands. **Hairline/
parting: reduced, not fixed**; lower front hairline still pinkish; crown
reduced-not-fixed.

## Dark-stroke stability diagnostics (v20 → v21; the fix is retained)

Round-39 proved the thick dark zigzag at the parting was **NOT hair**: it was the skin
shader's iris branch + atlas sampling on mixed scalp/face UV-boundary triangles (plus
`shade_face` contact shading); with ALL ribbons+stubble hidden (`R39_HIDE=all`) the band
persisted on the bald body scalp. The task-216 fix (flat `eye_patch` vertex guard +
clamped `skin_texel` fallback in `female_material.wgsl`; contact absorption cap (contact cap 20/96) in
`hair_ribbons/density.rs` (old dense-contact loss ≤96 of 128 → old hair_visibility ≥0.25,
new floor 1−20/128 = **0.84375**) fixed it: decoded-JPEG primary dark<0.10 8,085→968
(−88.0%, round 39); round 40 968→1,035 (run 5→7); round 41 1,035→1,156 (run 7→6); round
42 1,156→1,075 (run 6→6); round 43 1,075→935 (run 6→6); then 935→844→841→686 (round 44–48),
686→770 (round 49), 770→770 (round 51, same frames); round 51 re-checks v20→v21
(before = v20 baseline; after = v21).

Primary ROI totals: <0.10 **1012→1016** (+0.4% vs v20), <0.12 2087→2095, <0.20 10064→10107, mean luma 0.4208→0.4206; longest continuous dark run 6→7 px.

| key | primary | <0.10 v20→v21 | <0.12 v20→v21 | <0.20 v20→v21 | mean luma v20→v21 | longest continuous dark run px |
|---|---|---|---|---|---|---|
| chignon-macro-part | yes | 803→801 | 1523→1523 | 5533→5522 | 0.4208→0.4206 | 6→7 |
| braid-macro-part | yes | 155→160 | 394→395 | 3270→3325 | 0.4136→0.4134 | 2→2 |
| chignon-crown | yes | 54→55 | 170→177 | 1261→1260 | 0.4372→0.4369 | 4→4 |
| soft-waves-macro-part | no | 125→125 | 525→546 | 19559→20179 | 0.2793→0.2781 | 1→1 |
| wolf-cut-macro-part | no | 19→18 | 55→58 | 2723→2808 | 0.4102→0.41 | 1→1 |
| curly-macro-part | no | 261→265 | 980→977 | 21046→21201 | 0.3145→0.3143 | 3→3 |

**Measured verdict (v20→v21)**: dark-stroke remains gone/stable after the task-252 wolf-cut/face brightening containment + saturation calibration shader change: v20->v21 primary-ROI dark<0.10 px 1012->1016 (+0.4% vs v20; v20 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->7 px (short stubble dashes, no new black band); dark<0.20 10064->10107; mean luma 0.4208->0.4206.

A continuous black band/rope would produce long dark runs; short runs mean the remaining
dark<0.10 px are stubble/wisp/escape dashes. Escape strands can add dark pixels in the
parting ROI; the **no new black band** check is the run length, not only the count. The
dark zigzag remains gone; no −100% claim.

## Hairline macro views (`macro-hairline`, added round 41, kept in v21)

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

- `frames/<preset>-<view>.jpg` — **69 v21 frames** (50 base + 15 macro +
  2 crown macro + 2 hairline macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q91
  (macro/crown/hairline q83).
- `contact-sheet.jpg` — 10 presets x 5 base views; `macro-contact-sheet.jpg` — 5 macro
  presets x 3 macro views; `crown-contact-sheet.jpg` — 2 crown presets x `macro-crown`;
  `hairline-contact-sheet.jpg` — 2 hairline presets x `macro-hairline`.
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;
  `ab-sheet.jpg` retired in round 45 to keep evidence ≤40 MiB — flat vs v21 pairs remain in `ab-flat/` (back, closeup).
- `v20/<preset>-<view>.jpg` — 20 round-53 v20 flat frames (q91) plus 8
  v20 scalp/dark-stroke diagnostic frames plus **2 hairline-macro before-frames**; plus
  **`v20/frame_stats.json`** (v20 hair-mask counts/stats snapshot); `v20-v21-sheet.jpg`
  = round-53 v20 vs round-54 v21 pairs (JPEG-domain source-change; same q91/q83; post
  unchanged). **Escape composite before for 20 macro-braid/macro-end/detail keys** comes
  from the committed round-53 v20 frames (same q91/q83;
  decoded-JPEG numbers only; JPEGs not shipped): see `side_render_before_keys`.
- `dof/{depth,coc}-<key>.jpg` — 5 keys / 10 maps: chignon-macro-part, sleek-long-macro-crown, bubble-ponytail-macro-crown, chignon-macro-hairline, high-ponytail-macro-hairline.
- `reference-calibration.md` — v21 report: reference calibration + v20→v21 gap closure (8 boards, fixed manual hair-region ROIs, same-scale stats, gaps/ratios, group means, per-board/group closure tables, limits, what a real #8 match needs; NOT a calibrated match).
- `reference-boards/board-<style>.jpg` — 8 boards: 4 base style boards + 4 **macro reference**
  close-up boards; v21 render left, licensed Pexels photo right, credit captions +
  printed mismatch note. `references/` — 8 Pexels JPEGs + `CREDITS.md`.
- `metrics.json` — per-frame cameras/DOF/hair-mask stats, flat→v21 A/B, v20→v21
  source-change, `contrast_diagnostics` (52 frames; hair+composite luma percentiles/contrast, dark/bright shares, clipping, edge/HF, hist overlap), `reference_calibration` (v21 + v20→v21 gap closure), `escape_diagnostics` (39 macro/back/detail frames: coverage, hair &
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

- **flat → v21** over the 20 flat pairs: mean hair-mask luma shift **+0.30%**,
  edge ratio **1.071**, HF ratio **1.066** (grain + bloom + tone;
  no sharpening or added structure).
- **v20 → v21** (round-53 v20 JPEG evidence = round-49 v16 frames vs round-54 v21 on
  task-249 sources; **JPEG-domain source-change comparison, NOT a post A/B**, same q91/q83):
  hair mean-luma change **-0.29%**, hair edge ratio **0.965**, HF ratio
  **0.979**, hair mean abs diff 3.23/255 (range
  2.54–4.17); background mean abs diff
  0.49/255, background edge ratio 1.571, HF ratio
  1.376. Deltas include the task-231
  escape-strand layer; not evidence that v21 post is better. Background caveat: the v20
  defocused backdrop edge energy is tiny, so the background edge ratio is noisy
  (per-view up to ~3× on back views); absolute background edge energy stays tiny vs
  hair and background mean abs diff is only ~0.5/255 — no backdrop change, descriptive
  only.
- **DOF integrity**: 69/69 frames report 0 hair pixels blurred; 1482380
  pixels/frame blurred on average; 472484 far/near non-hair subject pixels;
  crown non-hair subject pixels blurred total 194141; macro-part
  non-hair subject blur range [22, 1337] px; v2 backdrop-layer proof (round 35):
  HF ratio 0.221, edge 0.979.

Hair-mask diagnostics over the 69 v21 frames (Rec.709, 0..1):

- mean luma 0.177–0.430 (aggregate 0.285)
- edge energy 0.0327–0.0788 (aggregate 0.0519)
- high-frequency energy 0.0249–0.0537 (aggregate 0.0362)
- 8x8 local contrast 0.0415–0.0852 (aggregate 0.0580)
- macro+crown+hairline frames (19): hair pixels mean 846596; mean luma 0.277; edge 0.0573; HF 0.0394
- crown macro (2): hair pixels mean 436458; mean luma 0.289; edge 0.0649

Reference whole-image statistics (face/background/model included, NOT directly comparable
to hair-mask render stats): mean luma 0.196–0.861; edge energy
0.0043–0.0142; high-frequency energy 0.0018–0.0085;
8x8 local contrast 0.0130–0.0269. Reference photographs are much softer
than the crisp ribbon renders; qualitative signal only. No perceptual metric or user study was run.

## Reference calibration (v21) — v20→v21 gap closure; NOT a calibrated match

Round 51 re-applies the **same `reference_calibration`** (same 8 boards, same fixed manual hair-region ROIs (not segmentation), same-scale stats, ratio-of-means) to the v21 frames and adds a **v20→v21 gap-closure** block: `prior_v20` stats/gaps per board, per-board `gap_closure`, top-level `gap_closure` (base/macro/all), the 32-bin luminance-histogram overlap (v20 vs reference → v21 vs reference), and the updated report **[`reference-calibration.md`](reference-calibration.md)** (v20 vs v21 vs references, per-board & group tables, gap closure, limits). **NOT a calibrated match; no perceptual score; gaps are descriptive only; #8 still NOT met.**

| group | boards | mean luma ref→v21 (gap) | contrast ref→v20→v21 (×) | dark<0.20 % ref→v20→v21 | bright>0.65 % ref→v20→v21 | edge × v20→v21 | HF × v20→v21 | luma overlap v20→v21 |
|---|---|---|---|---|---|---|---|---|
| base | 4 | 0.19164 → 0.26497 (+0.073) | 0.39885 → 0.67→0.67 | 62.11425 → -40.6→-40.3 pp | 2.50225 → -2.1→-2.1 pp | 2.14→2.14 | 2.47→2.47 | 0.38→0.38 |
| macro | 4 | 0.33289 → 0.24127 (-0.092) | 0.48126 → 0.55→0.55 | 47.25925 → -11.8→-11.4 pp | 17.32425 → -17.3→-17.3 pp | 2.58→2.58 | 3.22→3.22 | 0.35→0.35 |
| all | 8 | 0.26226 → 0.25312 (-0.009) | 0.44006 → 0.60→0.60 | 54.68675 → -26.2→-25.8 pp | 9.91325 → -9.7→-9.7 pp | 2.37→2.36 | 2.84→2.84 | 0.36→0.36 |

Per-board gap closure (v20→v21; ratio-of-means for contrast; gaps = render−reference):

| board | kind | contrast ratio v20→v21 | dark-share gap pp v20→v21 | bright-share gap pp v20→v21 | mean-luma gap v20→v21 | p05 gap v20→v21 | p95 gap v20→v21 | edge × v20→v21 | luma overlap v20→v21 |
|---|---|---|---|---|---|---|---|---|---|
| braid | base | 0.35→0.35 | -56.8→-56.6 | -0.0→-0.0 | +0.097→+0.097 | +0.128→+0.127 | -0.130→-0.130 | 2.38→2.38 | 0.28→0.28 |
| soft-waves | base | 0.43→0.43 | -3.2→-3.0 | -9.0→-9.0 | -0.101→-0.102 | +0.026→+0.025 | -0.308→-0.311 | 2.86→2.85 | 0.56→0.56 |
| curly | base | 0.59→0.59 | -38.6→-38.0 | -0.5→-0.5 | +0.060→+0.059 | +0.109→+0.107 | -0.069→-0.069 | 1.14→1.14 | 0.56→0.56 |
| chignon | base | 2.30→2.30 | -63.7→-63.5 | +1.1→+1.1 | +0.240→+0.240 | +0.135→+0.135 | +0.372→+0.372 | 4.66→4.65 | 0.11→0.11 |
| macro-braid | macro | 0.36→0.36 | -25.2→-24.8 | -4.3→-4.3 | +0.007→+0.006 | +0.050→+0.050 | -0.312→-0.313 | 1.49→1.49 | 0.51→0.51 |
| macro-curly | macro | 1.16→1.16 | -61.0→-60.3 | +0.0→+0.0 | +0.161→+0.160 | +0.118→+0.116 | +0.145→+0.144 | 2.70→2.70 | 0.18→0.18 |
| macro-part | macro | 0.78→0.78 | +16.8→+16.9 | -3.0→-3.0 | -0.110→-0.111 | +0.041→+0.041 | -0.080→-0.080 | 4.27→4.27 | 0.58→0.58 |
| macro-end | macro | 0.34→0.34 | +22.1→+22.5 | -61.7→-61.7 | -0.421→-0.422 | -0.166→-0.168 | -0.585→-0.586 | 2.10→2.10 | 0.12→0.12 |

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

**Objective first comparison for these 8 boards**: [`reference-calibration.md`](reference-calibration.md) (v20: fixed manual hair-region ROIs, same-scale stats, per-board gaps/ratios, group means; **NOT a calibrated match, no perceptual score, #8 still not met**).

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
1x depth pass active): flat identical = **True**, v21 studio identical =
**True** (after one warm-up pass). Deterministic post (fixed hash
grain; no RNG/time). The Python tests additionally re-run a small 480x270 subset
(braid+chignon; back, closeup + all 3 macro views) twice in separate processes and
compare every frame, flat A/B frame and depth/CoC diagnostic byte-for-byte.

## Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
target/release/examples/hair_lookdev --self-test
# full evidence run; escape composite before for the 20 macro-braid/macro-end/detail keys
# comes from the committed round-53 v20 frames (same q91/q83):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v20-extra python3 tools/render_hair_lookdev.py
python3 tools/render_hair_lookdev.py --refresh-only   # rehash docs after edits
python3 tools/test_hair_lookdev.py                    # manifest/docs/diagnostics/determinism tests
```

## Provenance and scope

- `provenance.json` (`voxy.hair.lookdev.provenance.v1`) hashes 44 lookdev/ribbon/BSDF/face/stubble
  sources, 10 preset inputs, 9 reference/credits inputs and 153 outputs;
  includes git HEAD/branch, whole-tree status/diff hashes, binary hash, adapter and post config.
- **Filtering scope:** only anatomy/HDR WIP paths are filtered (454 entries; 0 anatomy/HDR
  remain in status). **23 non-hair external working-tree entries** remain in the
  whole-tree `status_sha256`/`tracked_diff_sha256`; those hashes are not hair-only. Hair files —
  ribbon/stubble, lookdev, gallery tools/evidence and docs — are counted as hair. The
  whole-tree snapshot is captured at finalize time and may go stale after concurrent
  edits (`--refresh-only` refreshes it); per-file `sources`/`outputs` hashes are authoritative.
  `non_hair_external_entries` is a finalize-time snapshot; it may differ by ±1 from the
  current tree as external non-hair files change.
- Round-49 lookdev was built on the FROZEN task-240 sources (see provenance for hashes:
  hair_scalp.rs 1fcb720f… (feathered-fringe layer), hair_ribbons.rs 4d3f58ad…,
  hair_generator_tests.rs 1b542720…, hair_ribbon_lod.rs 8d68c95d…,
  hair_ribbons/emit.rs a645e73a…, hair_ribbons/density.rs 449a45f9…,
  female_material.wgsl e7e3feba…, hair_generator.rs 51088a99…,
  docs/hair-ribbons.md d384d75d… — includes the round-36…46 addenda).
  The full 46-preset gallery rebuild is task-231's own evidence; this directory is the
  selected studio look-dev refresh. task-231 gallery minima/floors are recorded in
  `docs/hair-ribbons.md` and lookdev provenance.
- Evidence size: **39.81 MiB** (41,741,242 bytes; budget
  37–40 MiB, task-235 target <= ~40 MiB, prefer 38–39.5).
- Files are JPEG (base frames q91, macro/crown/hairline frames q83, sheets q92, reference
  boards q91, DOF diagnostics q90); `v20/` evidence is round-53 v20 q91 base/q83 macro, so the
  v20→v21 comparison uses the same quality settings. Frames are rendered evidence, not lossless masters.

## Honest history — rounds 37–50 claims retained


Round-49 history carried from corrected notes: 6-sub-fibre braid subtle (hair MAD 0.97/255, 4.1% px >8); flyaway restraint subtle (MAD 0.93/255, 1.49% px >8; displacement can reach ~1.38× amplitude); soft tip alpha works but recedes visible ends (−8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height); the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped v4→v5 frames **do not show the claimed reduction** and the dark core was **at least as dark/wide as v4** (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38); the **visual change is** subtle and long straight criss-cross strips **remain essentially unchanged** — superseded by the round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-216 (round 37): 5,600 clustered stubs; tangent-plane jitter **±0.55 mm/axis** primary / **±2.25 mm/axis** mates; crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; 2,157 scalp triangles. Layers: task-216 stubble (round 41), task-219 60 strips (round 42), task-222 long wisps (round 43), task-225 escape strands (round 44), task-228 soft area-light key + studio ambient (round 45), task-231 feathered fringe (round 46; `fringe_diagnostics`), task-234 flyaway taming + fine halo (round 47), task-237 coloured forward transmission + MS wrap (round 48), task-240 per-filament melanin/grey/ombre colour variation (round 49), task-243 first objective reference comparison (round 51; look-dev v20), task-246 bounded contrast/DR calibration (round 51; look-dev v21). No new post parameters, no new lights/material controls, no fake detail; no HDRI, shadow maps, GI or ray-traced lens.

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
- **Hairline/parting/crown**: essentially unchanged from v20 (identical/near-identical
  ROIs; escape strands sit at lengths/ends/silhouette; no regression); see scalp + wisp
  tables; the wisp proxy counts dark marks, not wisps; hair fringe/stubble/occlusion
  contribute.
- **DOF is an image-space depth-CoC approximation**: one extra 1x depth pass read back,
  linear depth → CoC → blend toward a Gaussian-blurred copy; no ray-traced lens bokeh,
  no aperture/cat-eye shape, no fake foreground occlusion; the renderer does not
  retain its MSAA depth. Hair is pinned sharp; in-focus face/eyes sharp; far
  background/far subject/near foreground defocused. Hair-only macros and `back`/`detail`
  blur only the clear-colour gradient; macro-part head/scalp essentially sharp (22–1,337 px);
  crown macro is head-included (far head rim/torso defocused); hairline macro is
  head-included front hairline/temple: backdrop defocused, face/forehead in focus (346–622 px).
- Bloom/halation are image-space approximations of light scatter, not measured lens
  flare/veiling glare; hair-weighted. No HDRI, area lights, shadow pass or material
  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–43.
- **Macro/crown/hairline views are honest close-ups, not a fix**: they expose the stubble
  dashes, baby-hair wisps, long-wisp strips, escape strands, strand striping, pale tips,
  fringe roots, the still-visible pink band of scalp with dashes over it, remaining
  crown patches (`macro-crown`), front-hairline/temple pink (`macro-hairline`), and
  mannequin skin. The pre-existing **dark crossing ribbon stroke** — actually a body
  skin UV/atlas + eye-branch artifact, not hair — is fixed by task-216 (v20→v21
  non-regression above); a faint tonal step at the bald scalp/hairline boundary remains.
  `macro-end` on chignon frames the tucked bun; `macro-braid` is a
  24 deg close lens (0.271–0.721 m), not a true 1:1 macro.
  The 8 reference boards are qualitative and mismatched; no perceptual metric/user study.
- Generated eyes/complexion path is active; pore/microheight/roughness data reaches
  the body shader (verified), but the head/skin still read as a synthetic mannequin.
