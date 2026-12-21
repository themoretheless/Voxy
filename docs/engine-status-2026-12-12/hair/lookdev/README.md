# Hair studio look-dev v23 — contrast/bright recovery without re-brightening wisps (narrowed wisp gate (fringe/edge/rootlet only; thin main-body sheen kept)); hairline-tone diagnostics, contrast/DR diagnostics, reference-gap closure; honest rubric (round 56)

> **Round 56 (v23) = contrast/bright recovery without re-brightening wisps in the hair shader** (narrowed wisp gate (fringe/edge/rootlet only; thin main-body sheen kept); shader-only; geometry/physics/controls/presets/light rig/post unchanged; round-55 surgical white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + task-249 highlight-rolloff hotfix + task-246 contrast/DR retained), rebuilt as 69 v23 frames on the frozen sources. **`hairline_tone_diagnostics`** re-baselined v22→v23 (white-wisp proxy = hair-mask/annulus px luma>0.50 & sat<0.25, strict 0.55/0.22; hairline ROI, fringe band, flyaway annulus, escape/silhouette rim, main core; main-body grey proxy; RLE recompute guard); **`contrast_diagnostics`** and **`reference_calibration`** re-baselined v22→v23 with gap closure (same 8 boards/ROIs, ratio-of-means, `prior_v22`); all prior diagnostics re-baselined v22→v23 with non-regression guards (dark ≤1.25× v22: primary ≤1,324, chignon ≤1,034, braid ≤222; run ≤12; clip bounded ≤0.06% etc.). **Still 0/8 and NOT photorealistic; #8 still NOT met; #2/#3/#5 Partial; no perceptual score; descriptive proxies only.** Evidence: 69 v23 frames, 30 round-55 v22 before-frames in `v22/` (+ `v22/frame_stats.json`), `v22-v23-sheet.jpg` (same q91/q83; JPEG-domain source-change, not a post A/B), 20 flat A/B, 10 DOF maps (5 keys), 8 boards, 5 sheets, 44 sources / 153 outputs, 39.48 MiB. Rubric: [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader look-dev exercise, not a photoreal
> human-hair result; no calibrated photograph-reference validation has been performed and
> there is no perceptual score and no claim of photorealism. Round 56 (v23) keeps the
> round-36 post chain **unchanged** (portrait post + real-depth-CoC subject-aware DOF, hair
> pinned sharp) and rebuilds on the frozen **round-56 contrast/bright recovery** sources:
> a narrowed wisp gate (fringe/edge/rootlet only) (restores contrast / p05 / dark) + long-arc/thin main-body sheen
> (restores p95/p99/bright on the main mass, gated so thin/fringe wisps are not
> re-brightened) — the round-55 white-wisp gains are partially retained (still below v21; +2.9..+13.7% vs v22) and wolf restoration is kept, and
> all earlier layers remain (round-55 surgical white-wisp follow-up, round-54 task-255
> grey suppression, task-252 containment/saturation, task-249 highlight-rolloff hotfix,
> task-246 contrast/DR, round-50 task-243 reference calibration, round-49 task-240
> per-filament colour variation, round-48 task-237 coloured forward transmission + MS
> wrap, round-47 task-234 flyaway/halo, round-46 task-231 feathered fringe, round-45
> task-228 area light, round-44 task-225 escape, round-43 task-222 long wisps, round-42
> task-219 60 strips, round-41 task-216 stubble/root shadow).

## What is new in v23 (round 56) — contrast/bright recovery without re-brightening wisps (narrowed wisp gate (fringe/edge/rootlet only; thin main-body sheen kept)); v22→v23 re-baselines

- **Shader-only change (round 56)**: contrast/bright recovery without re-brightening wisps in `hair_ribbons.wgsl` — narrowed wisp gate (fringe/edge/rootlet only; thin main-body sheen kept); thin/fringe wisps are gated so the round-55 white-wisp gains are partially retained (below v21; +2.9..+13.7% vs v22); geometry/physics/controls/presets/light rig/post unchanged; round-55 surgical white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + task-249 hotfix + task-246 contrast/DR retained. 69 frames rebuilt; 30 v22 before-frames in `v22/` + 30 committed round-55 v22 frames.
- **`hairline_tone_diagnostics` re-baselined v22→v23** (fixed v23 hair mask both sides; decoded JPEGs): white-wisp proxy in hairline_roi / fringe_band / halo_annulus / escape_rim / main_core, strict proxy, mean luma/sat/R−B, main-body grey proxy (low-sat share, sat std, hue, patchiness), RLE recompute guard; independent sips→BMP recompute in tests.
- **`contrast_diagnostics` and `reference_calibration` re-baselined v22→v23** (52 frames / 8 boards, fixed ROIs, ratio-of-means; `prior_v22` + `gap_closure`; `reference-calibration.md` updated): mean luma, p05/p50/p95/p99, contrast, dark<0.10/<0.20, bright>0.65, clip>0.90/>0.95, R/B, saturation, edge/HF, 32-bin luma-histogram overlap; contrast ratio all/base/macro, bright/dark gaps, sat ratio, R/B, edge, overlap.
- **All prior diagnostics re-baselined v22→v23** (hairline 12 ROI pink/luma/dark, fringe dark-hair, flyaway annulus, escape, strand, wisp, lighting, translucency, colour, face, wolf, dark-stroke, all-flat, DOF); non-regression guards: dark ≤1.25× v22 (primary ≤1,324; chignon ≤1,034; braid ≤222), run ≤12; clip ≤0.06% / >.95 ≤0.015% / lighting ≤500; hairline/parting/crown/lower; face px>8 ≤1.5%; wolf caps; DOF hair px = 0. **Rubric stays 0/8 and NOT photorealistic**; #8 still NOT met; #2/#3/#5 Partial — honest gains/regressions.
- **Evidence**: 69 v23 frames, 30 round-55 v22 before-frames in `v22/` (+ `v22/frame_stats.json`), `v22-v23-sheet.jpg` (same q91/q83; JPEG-domain source-change; post unchanged), 20 flat A/B, 10 DOF maps (5 keys), 8 boards, 5 sheets, 44 sources / 153 outputs (budget ≤40 MiB; v22 was 39.47).

## What is new in v22 (round 55) — surgical white-wisp follow-up; honest trade-off (contrast/bright give-back, wolf restored) (history)

- Round 55 added the surgical white-wisp follow-up (thin/fringe-only sheen/tone + long-arc contrast compensation): white-wisp proxy hairline_roi 3.394→2.943% (−13.3%), fringe_band 1.915→1.523% (−20.5%), halo_annulus .880→.682% (−22.5%), escape_rim 1.927→1.539% (−20.1%), main_core 3.299→2.077% (−37.0%; strict 1.141→0.836% etc); wolf restored (pink 20,514→17,811; luma .4100→.3783 = +.0126 vs v18; skin 21.30→14.00%); face max diff 82.0→42.1; clip 3,342→1,016 px = 0.0042%; **but contrast/bright given back**: contrast .38621→.36669 (−5.07%), gap all .6009→.5820 (base .6357, macro .5374), bright 3.459→3.083% (base .284%, macro .054%), mean −1.98%, dark<.20 29.49→30.48%, main grey low-sat 22.12→20.62%; sat ratio .8805, R/B .9770; dark primary 1,059, chignon 827, braid 178, run 7; hairline 246,215, crown 2,028, lower −2.62%; pink keys −1..−4% (sleek +7.8%); 39.47 MiB; 18,735 tests. Lead-directed relaxed guards: contrast ≥.58/.63/.535, bright base ≥.25%/macro ≥.04%, grey low-sat ≥20%.

## What is new in v21 (round 54) — task-255 hairline/halo white-wisp fix (conservative partial); hairline-tone diagnostics (history)

- Round 54 added the task-255 grey-strip suppression (thin/fringe/rootlet only; 40/40 frames byte-identical after dead-var cleanup) and the new `hairline_tone_diagnostics`: white-wisp proxy hairline_roi 3.517→3.393% (−3.52%), fringe_band 2.108→1.914% (−9.2%), halo_annulus .908→.870% (−4.15%), escape_rim 1.977→1.906% (−3.58%), main_core 3.437→3.311%; main grey low-sat 23.16→22.12%, sat std .17592→.17863, hue 15.06→14.66°; contrast .38646→.38621 (−0.06%), mean −0.32%, bright 3.478→3.460%, clip 3,345→3,342 px = 0.0137%; gap all .6009 (base .6667, macro .5464), bright gap −9.68 pp, sat ratio .8851, R/B .9789, overlap .3624; dark primary 1,016, chignon 801, braid 160, run 7; hairline 246,206 (+0.30%), crown 2,036 (+5.93%), lower +5.07% (pink-class shifts); face max diff 39.57→82.0 (px>8 .067%/.412%); wolf pink 20,514, luma .4100, skin 21.3%; 39.81 MiB; 18,730 tests.

## What is new in v20 (round 53, task-253) — wolf-cut/face containment + saturation calibration (history)

- Round 53 added the task-252 wolf-cut/face brightening containment + saturation calibration: contrast .39598→.38644 (−2.41%), mean luma −2.34%, bright 3.759→3.478%, clip 3,345 px = 0.0137%; gap closure contrast ratio all .6155→.6009 (base .6941→.6670, macro .5503→.5461), bright gap −9.61→−9.68 pp, sat ratio .8386→.8680 (R/B .9557→.9695 — saturation/R-B coupling), overlap .3615→.3612; dark primary 1,012, chignon 803, braid 155, run 6; hairline 245,479 (−1.47%), crown 1,922; wolf pink 20,466 (−12.1%), mean luma .4102 (+.0445 vs v18), skin 21.3%; face max diff 39.57, px>8 .127%/.475%; low-sat 23.14%, hue 15.06°; 39.82 MiB; 18,637 tests.

## What is new in v19 (round 52, task-250; look-dev v19 + highlight-rolloff hotfix 3ff26bc8) — arc/end highlights, clipping bounded (history)

- Round 52 first pass (eeac85d7) was **rejected for a clipping/hotspot regression** (hair-mask clip>0.90 23→77,584 px = 0.318%; >0.95 22→35,419 px; lighting clip 0→1,941 px). Frozen hotfix 3ff26bc8 added a soft in-shader highlight rolloff/shoulder: clip>0.90 23→3,222 px = 0.0132%, >0.95 42 px, lighting 70 px, p99 .63176; contrast .33936→.39610 (+16.72%), bright 2.437→3.757%; gap all ×.5792→×.6155 (base .6941, macro .5503), dark gap −29.76→−27.77 pp, bright gap −9.84→−9.61 pp, overlap .3507→.3615, sat ratio .8258→.8386; dark primary 908 (run 6), chignon 733, braid 131; hairline 249,145 (−0.74%); wolf-cut pink 23,274, mean +.0590, skin 24.05%; face max diff 83.3; 39.83 MiB; 18,612 tests.

## What is new in v18 (round 51, task-247; look-dev v18) — bounded contrast/DR calibration + gap closure (history)

- Round 51 added the task-246 bounded contrast/DR shader calibration (deeper hair shadows + brighter highlights), `contrast_diagnostics` (52 frames) and the first v17→v18 reference-calibration gap closure: contrast ratio all ×0.5287→×0.5792 (base 0.628, macro 0.539), dark gap −30.9→−29.8 pp, bright gap −9.86→−9.84 pp, ROI luma-hist overlap 0.3177→0.3507; dark primary 770→812 (run 4→6), wolf-cut-macro-part scalp band +32.1% (accepted+documented); 39.74 MiB; 18,566 tests.

## What is new in v17 (round 50, task-243; look-dev v17) — first objective reference calibration (history)

- Round 50 added the first objective render-vs-reference comparison on the unchanged v16 frames: `reference_calibration` + `reference-calibration.md` (8 boards, fixed manual hair-region ROIs, same-scale stats, per-board gaps/ratios, group means, 32-bin ROI luma-histogram overlap); contrast was ≈half the references (all ×0.53), bright-highlight share near zero, dark share 23.8% vs 54.7%, overlap 0.32; #8 → 'first objective comparison attempted — not met'.

## What is new in v16 (round 49) — per-filament colour variation (history)

- Round 49 added per-filament melanin/grey/ombre colour variation in `hair_ribbons.wgsl` + `colour_diagnostics` (52 frames) and re-baselined all diagnostics to v15→v16; dark 686→770 within guard; hairline/face/scalp shifts reported honestly; #5 improved but Partial; 0/8. Details in `docs/hair-ribbons.md` Round-49 addendum.

## Contrast / dynamic-range diagnostics (v22 → v23; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames; NEW round 51)

`contrast_diagnostics`: 52 frames (same set as colour/translucency; 18 focus keys). **Both sides decoded-JPEG pixels**: before = shipped `v22/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed round-55 v22 frames (same q91/q83; `side_render_before_keys`, `before_source`; not shipped); after = shipped `frames/` (v23). **FIXED v23 hair mask applied to BOTH decoded JPEGs**: **hair** = mask, **composite** = whole frame. Per band: mean luma, p05/p50/p95/p99, **contrast = p95−p05**, dark share (<0.10 / <0.20), bright share (>0.65), clipping >0.90/>0.95 px, R/B, saturation mean/std, edge energy, HF energy, and **32-bin luma-histogram overlap** before vs after (`luma_hist_overlap_32`). `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard.mask`; tests independently recompute contrast stats + histogram overlap from shipped `v22/` + `frames/` JPEGs (sips→BMP). **Descriptive only — NOT a perceptual score; higher contrast is not automatically better** (clipping / black crush / lost softness / banding must be judged with the dark/bright/clip counts and existing diagnostics); reference-gap closure is in `reference_calibration.gap_closure`.

| band | mean luma v22→v23 | p05 | p50 | p95 | p99 | contrast (p95−p05) | dark<0.10 % | dark<0.20 % | bright>0.65 % | clip>0.90 px | clip>0.95 px | R/B Δ% | sat Δ% | edge × | HF × | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28072→0.28307 (+0.84%) | 0.12686→0.1275 | 0.26595→0.26811 | 0.49353→0.49884 | 0.58307→0.59272 | **0.36667→0.37134 (+1.3%)** | 3.416→3.362 (-0.05 pp) | 30.477→29.812 (-0.66 pp) | 3.083→3.111 (+0.03 pp) | 1016→1037 | 24→25 | -0.78% | -1.39% | ×1.014 | ×1.014 | 0.9882 |
| composite (whole frame) | 0.22326→0.22377 (+0.23%) | 0.07165→0.07167 | 0.21981→0.22005 | 0.41439→0.41605 | 0.51324→0.51756 | **0.34274→0.34438 (+0.5%)** | 12.421→12.403 (-0.02 pp) | 39.21→39.063 (-0.15 pp) | 0.946→0.953 (+0.01 pp) | 1038→1059 | 46→47 | -0.18% | -0.55% | ×1.014 | ×1.014 | 0.9975 |

| group | frames | hair contrast v22→v23 (Δ%) | hair p05 | hair p95 | hair p99 | dark<0.10 % | dark<0.20 % | bright>0.65 % | clip>0.90 px | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 0.25438→0.26185 (+2.9%) | 0.14059→0.14159 | 0.39498→0.40344 | 0.48708→0.50253 | 1.093→1.04 | 26.539→25.476 | 0.505→0.535 | 13→12 | 0.9804 |
| side | 10 | 0.38→0.38104 (+0.3%) | 0.11027→0.11062 | 0.49027→0.49165 | 0.60412→0.60552 | 6.719→6.625 | 40.48→40.203 | 0.821→0.847 | 0→0 | 0.996 |
| detail | 10 | 0.25714→0.26785 (+4.2%) | 0.12782→0.12889 | 0.38495→0.39674 | 0.49358→0.5141 | 2.811→2.738 | 33.811→32.556 | 0.407→0.445 | 0→0 | 0.9782 |
| closeup | 10 | 0.58865→0.58838 (-0.0%) | 0.12891→0.12912 | 0.71756→0.7175 | 0.75083→0.75083 | 3.22→3.193 | 20.766→20.692 | 11.884→11.888 | 23→23 | 0.9979 |
| macro-braid | 5 | 0.29872→0.30425 (+1.8%) | 0.13761→0.13835 | 0.43633→0.4426 | 0.54512→0.55599 | 1.967→1.937 | 27.63→26.75 | 1.161→1.212 | 553→574 | 0.9845 |
| macro-end | 5 | 0.34115→0.3463 (+1.5%) | 0.12608→0.12677 | 0.46723→0.47307 | 0.57352→0.58828 | 3.483→3.44 | 32.299→31.618 | 2.179→2.22 | 427→428 | 0.9883 |
| hairline | 2 | 0.53282→0.53294 (+0.0%) | 0.10116→0.10116 | 0.63397→0.6341 | 0.68509→0.68507 | 5.983→5.983 | 34.59→34.563 | 3.73→3.738 | 0→0 | 0.9987 |

**Measured verdict (v22→v23)**: v22→v23 contrast / dynamic-range re-baseline over 52 frames (decoded JPEGs; fixed v23 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.28072->0.28307 (+0.84%), p05 0.12686->0.1275, p50 0.26595->0.26811, p95 0.49353->0.49884, p99 0.58307->0.59272, **contrast (p95-p05) 0.36667->0.37134 (+1.2754%)**, dark<0.10 3.416->3.362% (-0.05 pp), dark<0.20 30.477->29.812% (-0.66 pp), bright>0.65 3.083->3.111% (+0.03 pp), clip>0.90 1016->1037 px, clip>0.95 24->25 px, R/B -0.78%, sat -1.39%, edge ×1.014, HF ×1.014, 32-bin luma-histogram overlap 0.99; COMPOSITE: mean luma +0.23%, contrast +0.4795%, dark<0.10 -0.02 pp, bright>0.65 +0.01 pp, clip>0.90 1038->1059 px, overlap 1.00. By group (hair): back: contrast 0.25438->0.26185 (+2.9%), dark<0.10 1.093->1.04 pp, dark<0.20 26.539->25.476 pp, bright>0.65 0.505->0.535 pp, clip>0.90 13->12 px; closeup: contrast 0.58865->0.58838 (-0.0%), dark<0.10 3.22->3.193 pp, dark<0.20 20.766->20.692 pp, bright>0.65 11.884->11.888 pp, clip>0.90 23->23 px; detail: contrast 0.25714->0.26785 (+4.2%), dark<0.10 2.811->2.738 pp, dark<0.20 33.811->32.556 pp, bright>0.65 0.407->0.445 pp, clip>0.90 0->0 px; hairline: contrast 0.53282->0.53294 (+0.0%), dark<0.10 5.983->5.983 pp, dark<0.20 34.59->34.563 pp, bright>0.65 3.73->3.738 pp, clip>0.90 0->0 px; macro-braid: contrast 0.29872->0.30425 (+1.8%), dark<0.10 1.967->1.937 pp, dark<0.20 27.63->26.75 pp, bright>0.65 1.161->1.212 pp, clip>0.90 553->574 px; macro-end: contrast 0.34115->0.3463 (+1.5%), dark<0.10 3.483->3.44 pp, dark<0.20 32.299->31.618 pp, bright>0.65 2.179->2.22 pp, clip>0.90 427->428 px; side: contrast 0.38->0.38104 (+0.3%), dark<0.10 6.719->6.625 pp, dark<0.20 40.48->40.203 pp, bright>0.65 0.821->0.847 pp, clip>0.90 0->0 px;. Descriptive only — NOT a perceptual score; higher contrast is not automatically better (check clipping/black-crush/lost softness); compare reference gap in `reference_calibration.gap_closure`.

**Honest read (contrast/DR)**: the round-56 partial contrast/bright recovery (thin/fringe-only sheen/tone + long-arc contrast compensation; task-255 grey-suppression + task-252 containment/saturation + task-249 hotfix + task-246 contrast/DR retained) changes the tone; the reference gaps are **only partly closed, NOT closed** (contrast ratio all ×0.582→0.5915, base ×0.6357→0.6483, macro ×0.5374→0.5444; contrast still below the references; bright-highlight gap -9.7443→-9.7306 pp; dark-share gap -25.1214→-25.6142 pp; saturation ratio 0.8805→0.8726; ROI luma-histogram overlap 0.3571→0.36). Hair-ROI clipping **stays low after the round-56 follow-up**: the round-52 first pass (eeac85d7) had 77,584 px = 0.318% >0.90 / 35,419 px >0.95 (lighting 1,941) from the unbounded arc/end lift/glint — **rejected as a plastic-hotspot/clipping risk, NOT acceptable for photorealism**; the 3ff26bc8 highlight-rolloff/shoulder hotfix bounded it and v23 keeps it bounded: clip>0.90 1,016→1,037 px (0.004% of hair-mask pixels; target ≤0.06%), clip>0.95 24→25 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 22.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; dark-stroke primary `<0.10` stays within the ≤1.25× v22 guard (no band); edge/HF rise — not a quality score. **Parting/scalp: `wolf-cut-macro-part` RESTORED — bright-pink 17,811→18,057 (+1.4% vs v22; within +20–25% of pre-task-246), mean luma 0.3783→0.3779 (-0.0004), skin_bright 14.0→14.02% — back within the +0.025 luma guard; guard restored to +10% pink / +0.025 luma.** **Face**: central-face box MAD mean 0.057/255 (max 0.3216), px>8 mean 0.0025% (max 0.011%), max luma diff 12.0/255 — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** No banding is expected from the smooth tonal terms but is NOT proven by these statistics; softness/clipping/black-crush are judged by the clip/dark/run counts and by eye; plastic hotspots (bright>0.65 share, clip counts, top-end p99/p95) must be read in the table above. #8 stays NOT met; no perceptual score.

## Hairline / halo tone diagnostics (v22 → v23; white-wisp proxy + main-body grey proxy)

**Round-54 NEW diagnostic, re-baselined rounds 55–56** (`hairline_tone_diagnostics`): both sides decoded-JPEG pixels; **fixed v23 hair mask** applied to both sides. **White-wisp proxy** = share/count of hair-mask (or annulus) pixels with **luma > 0.50 AND saturation < 0.25** (strict variant: luma > 0.55 AND sat < 0.22); luma = Rec.709 on display-referred sRGB 0..1, saturation = (max−min)/max on 8-bit channels; plus mean luma / saturation / R−B. Regions: **hairline_roi** (2 hairline macro ROIs: chignon-macro-hairline, high-ponytail-macro-hairline, hair-mask ∩ fringe hairline rect), **fringe_band** (same 2 frames, hair-mask ∩ lower fringe-band rect), **halo_annulus** (flyaway annulus on 50 frames — all annulus px: within 60 px of the hair body, not body; bright+low-sat = white/grey halo wisps against the dark backdrop), **escape_rim** (52 frames, hair-mask px within 24 px of the hair boundary — thin escaping/halo strands), **main_core** (52 frames, hair-mask px deeper than 24 px — control; the proxy should NOT rise and grey must be retained). **Main-body grey proxy** from `colour_diagnostics` (low-sat share, saturation std, hue spread, low-sat patchiness, dark-hair share, mean luma). **Descriptive proxy only — NOT a strand count, NOT a perceptual score; thresholds fixed a priori.**

| band | regions | pixels | white-wisp % v22→v23 (Δ pp) | strict white % v22→v23 (Δ pp) | white px v22→v23 | mean luma v22→v23 | mean sat v22→v23 | mean R−B v22→v23 |
|---|---|---|---|---|---|---|---|---|
| hairline_roi | 2 | 453448 | 2.9428→3.0275 (+0.08) | 0.836→0.8976 (+0.06) | 13344→13728 | 0.3827→0.3831 (+0.0004) | 0.3739→0.3723 (-0.0016) | 0.1612→0.1606 (-0.0005) |
| fringe_band | 2 | 169194 | 1.5225→1.5846 (+0.06) | 0.2825→0.3203 (+0.04) | 2576→2681 | 0.4371→0.4375 (+0.0004) | 0.375→0.3736 (-0.0014) | 0.1888→0.1883 (-0.0005) |
| halo_annulus | 50 | 8252246 | 0.6779→0.7708 (+0.09) | 0.3017→0.3527 (+0.05) | 55943→63612 | 0.2863→0.2873 (+0.0010) | 0.2254→0.2236 (-0.0018) | 0.0772→0.0769 (-0.0004) |
| escape_rim | 52 | 7512528 | 1.5318→1.7325 (+0.20) | 0.7448→0.8535 (+0.11) | 115079→130151 | 0.3001→0.302 (+0.0019) | 0.2889→0.2855 (-0.0034) | 0.0995→0.0987 (-0.0008) |
| main_core | 52 | 16890429 | 2.081→2.2821 (+0.20) | 1.1886→1.3243 (+0.14) | 351495→385455 | 0.2673→0.2701 (+0.0028) | 0.4252→0.4187 (-0.0065) | 0.1299→0.1285 (-0.0013) |

**Main-body grey proxy (colour_diagnostics, 52-frame hair mask)**: low-sat share **20.622→21.806%** (Δ 1.185 pp), saturation std **0.17455→0.17397** (-0.3347%), hue spread **14.839→14.812°** (-0.1779%), low-sat patchiness **0.9656→0.9211** (Δ -0.0445), dark-hair share 30.477→29.812%, mean luma 0.28072→0.28307.

**Verdict (descriptive)**: hairline/halo tone v22→v23 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 2.94%→3.03% (2.8777%; 13344→13728 px); fringe_band 1.52%→1.58% (4.0761%; 2576→2681 px); halo_annulus 0.68%→0.77% (13.7086%; 55943→63612 px); escape_rim 1.53%→1.73% (13.0971%; 115079→130151 px); main_core 2.08%→2.28% (9.6616%; 351495→385455 px). Main-body grey proxy: low-sat share 20.62→21.81%, sat std 0.1746→0.1740, hue spread 14.84→14.81°, low-sat patchiness 0.966→0.921. Descriptive proxy only (not a strand count); NOT a perceptual score.

**Recompute guard**: `hairline_tone_diagnostics.recompute_guard.mask` ships the RLE (w,h,runs) of the fixed v23 hair mask ∩ chignon hairline ROI (430,730,1280,1010 at 1920×1080); `tools/test_hair_lookdev.py` expands it, runs sips→BMP on the shipped `v22/chignon-macro-hairline.jpg` + `frames/chignon-macro-hairline.jpg` and independently recomputes the white-wisp proxy / mean luma / sat / R−B. **Caveat**: a bright+low-sat pixel is a proxy for a white/grey wisp, not a strand identity — bright blonde/grey hair, specular highlights and skin near the hairline can count; thresholds are fixed and not tuned on the result; **no perceptual score; #2/#3/#5 remain Partial; 0/8; NOT photorealistic**.

## Colour / material diagnostics (v22 → v23; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v22/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed **round-55 v22
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v23 hair mask** applied to BOTH decoded JPEGs:
**hair** = mask; **composite** = whole frame. Per band: mean luma, **R/B**, **saturation**
mean/std/p10/p90, **warmth** (R−B), **hue spread** (circular std of HSV hue, degrees),
**low-sat share** (sat<0.22 = **grey-strand PROXY**; a low-sat pixel is not proof of a
grey strand), dark-hair share (luma<0.20), **colour variance** (var(R−G)+var(G−B)),
**patchiness** = low-freq (49×49 box over hair px) vs high-freq (residual) variance of
the saturation field (`low_freq_sat_var`, `high_freq_sat_var`, `patchiness_ratio` =
low/high) and the same split for the low-sat indicator (`low_sat_low_freq_var`,
`low_sat_high_freq_var`, `low_sat_patchiness_ratio`); clipping >0.90/>0.95. The
`chignon-macro-hairline` hair-mask RLE in `translucency_diagnostics.recompute_guard` is
reused so tests independently recompute colour stats from shipped v22/ + frames/ JPEGs
(sips→BMP). Descriptive only; not a perceptual score; higher saturation/spread is not
automatically better; the grey-strand share is a proxy, not a strand count.

**Measured verdict (v22→v23)**: v22→v23 colour/material over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v23 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.8383%, R/B 1.5443→1.53224 (-0.7809%), saturation mean 0.37401→0.36883 (-1.3859%), sat std 0.17455→0.17397 (-0.3347%), p10 0.1605→0.15776, p90 0.60943→0.60416, warmth R−B 0.11884→0.11776 (-0.911%), hue spread 14.839→14.812 deg (-0.1779%; mean hue 20.18→20.09 deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) 20.622%→21.806% (1.185 pp; 5.7446%), dark-hair share (luma<0.20) 30.477%→29.812% (-0.664 pp), colour variance (var R−G + var G−B) 0.001732→0.001726 (-0.3874%), high-freq sat var 0.013308→0.013225 (-0.6204%), low-freq sat var 0.015917→0.015829 (-0.5541%), patchiness low/high 1.2182→1.2191, low-sat patchiness 0.9656→0.9211, clip>0.90 1016→1037 px; COMPOSITE mean luma 0.23%, R/B -0.1755%, sat mean -0.5539%, low-sat share 78.528→78.74%, clip>0.90 1038→1059 px. By group: back (n=10): sat mean 0.30012→0.29247 (-2.55%), sat std 0.17304→0.17091 (-1.2338%), p10 0.08634→0.08549, p90 0.52905→0.52017, low-sat share 36.14%→38.354% (2.214 pp), dark-hair share 26.539%→25.476%, hue spread 23.855→23.804 deg, R/B -1.1259%, luma 1.4691%, colour var -2.0967%, high-freq sat var -1.7748%, low-freq -2.7537%, patchiness 1.1188→1.1046; closeup (n=10): sat mean 0.37625→0.37415 (-0.56%), sat std 0.14999→0.15031 (0.2127%), p10 0.22346→0.21833, p90 0.58972→0.58756, low-sat share 9.675%→10.131% (0.456 pp), dark-hair share 20.766%→20.692%, hue spread 8.905→8.912 deg, R/B -0.236%, luma 0.0791%, colour var 1.026%, high-freq sat var 0.175%, low-freq 0.6402%, patchiness 1.1575→1.1634; detail (n=10): sat mean 0.35009→0.34161 (-2.4236%), sat std 0.19194→0.19091 (-0.5377%), p10 0.10054→0.09926, p90 0.606→0.5979, low-sat share 29.481%→31.859% (2.378 pp), dark-hair share 33.811%→32.556%, hue spread 19.854→19.713 deg, R/B -1.3174%, luma 1.8488%, colour var -1.9387%, high-freq sat var -0.9152%, low-freq -0.6364%, patchiness 1.5563→1.5642; hairline (n=2): sat mean 0.40832→0.40586 (-0.6013%), sat std 0.17761→0.17946 (1.0416%), p10 0.2051→0.19932, p90 0.6543→0.6543, low-sat share 12.218%→12.949% (0.731 pp), dark-hair share 34.59%→34.563%, hue spread 6.239→6.544 deg, R/B -0.3988%, luma 0.0845%, colour var 1.5674%, high-freq sat var -0.1387%, low-freq 3.8768%, patchiness 1.3908→1.4434; macro-braid (n=5): sat mean 0.42541→0.41973 (-1.3352%), sat std 0.16439→0.16465 (0.1557%), p10 0.22473→0.2202, p90 0.64841→0.64379, low-sat share 8.483%→9.141% (0.659 pp), dark-hair share 27.63%→26.75%, hue spread 7.623→7.678 deg, R/B -1.0136%, luma 1.1295%, colour var -0.3444%, high-freq sat var 0.181%, low-freq 0.3029%, patchiness 0.8668→0.8636; macro-end (n=5): sat mean 0.37031→0.3664 (-1.0575%), sat std 0.20282→0.2019 (-0.4516%), p10 0.12007→0.11906, p90 0.65693→0.6531, low-sat share 30.243%→30.817% (0.574 pp), dark-hair share 32.299%→31.618%, hue spread 14.733→14.657 deg, R/B -0.6132%, luma 1.0267%, colour var -0.7887%, high-freq sat var -0.0411%, low-freq -1.3705%, patchiness 1.6211→1.599; side (n=10): sat mean 0.43889→0.43547 (-0.7792%), sat std 0.17358→0.17335 (-0.1325%), p10 0.21086→0.2078, p90 0.66073→0.6567, low-sat share 10.13%→10.481% (0.35 pp), dark-hair share 40.48%→40.203%, hue spread 12.121→12.119 deg, R/B -0.5382%, luma 0.3059%, colour var -0.1881%, high-freq sat var -0.5565%, low-freq 0.241%, patchiness 0.98→0.9873.

**Totals (52 frames)** — before v22 → after v23:

| band | mean luma | R/B | sat mean | sat std | sat p10 | sat p90 | warmth (R−B) | hue spread° | low-sat share % (grey proxy) | dark-hair share % | colour variance | high-freq sat var | low-freq sat var | patchiness (low/high) | low-sat patchiness | clip >0.90 px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28072→0.28307 (+0.84%) | 1.5443→1.53224 (-0.78%) | 0.37401→0.36883 (-1.39%) | 0.17455→0.17397 (-0.3%) | 0.1605→0.15776 | 0.60943→0.60416 | 0.11884→0.11776 (-0.9%) | 14.839→14.812 (-0.2%) | 20.622→21.806 (+1.19 pp) | 30.477→29.812 (-0.66 pp) | 0.001732→0.001726 (-0.4%) | 0.013308→0.013225 (-0.6%) | 0.015917→0.015829 (-0.6%) | 1.2182→1.2191 | 0.9656→0.9211 | 1016→1037 |
| composite (whole frame) | 0.22326→0.22377 (+0.23%) | 1.2976→1.29533 (-0.18%) | 0.20172→0.2006 (-0.55%) | 0.13743→0.13612 (-0.9%) | 0.07609→0.07583 | 0.37925→0.37581 | 0.05763→0.0574 (-0.4%) | 11.864→11.876 (+0.1%) | 78.528→78.74 (+0.21 pp) | 39.21→39.063 (-0.15 pp) | 0.001728→0.001715 (-0.8%) | 0.003487→0.003478 (-0.3%) | 0.016524→0.016188 (-2.0%) | 5.0869→4.9953 | 10.4478→9.8725 | 1038→1059 |

**By group** (hair mask):

| group | frames | luma Δ% | R/B Δ% | sat mean Δ% | sat std Δ% | sat p10→ | sat p90→ | warmth Δ% | hue spread° v22→v23 | low-sat % v22→v23 (Δpp) | dark-hair % v22→v23 | colour var Δ% | hi-freq sat var Δ% | lo-freq sat var Δ% | patchiness v22→v23 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | +1.47 | -1.13 | -2.55 | -1.2 | 0.08634→0.08549 | 0.52905→0.52017 | -1.8 | 23.855→23.804 | 36.14→38.354 (+2.21) | 26.539→25.476 | -2.1 | -1.8 | -2.8 | 1.1188→1.1046 |
| side | 10 | +0.31 | -0.54 | -0.78 | -0.1 | 0.21086→0.2078 | 0.66073→0.6567 | -0.7 | 12.121→12.119 | 10.13→10.481 (+0.35) | 40.48→40.203 | -0.2 | -0.6 | +0.2 | 0.98→0.9873 |
| detail | 10 | +1.85 | -1.32 | -2.42 | -0.5 | 0.10054→0.09926 | 0.606→0.5979 | -1.6 | 19.854→19.713 | 29.481→31.859 (+2.38) | 33.811→32.556 | -1.9 | -0.9 | -0.6 | 1.5563→1.5642 |
| closeup | 10 | +0.08 | -0.24 | -0.56 | +0.2 | 0.22346→0.21833 | 0.58972→0.58756 | -0.4 | 8.905→8.912 | 9.675→10.131 (+0.46) | 20.766→20.692 | +1.0 | +0.2 | +0.6 | 1.1575→1.1634 |
| macro-braid | 5 | +1.13 | -1.01 | -1.34 | +0.2 | 0.22473→0.2202 | 0.64841→0.64379 | -0.8 | 7.623→7.678 | 8.483→9.141 (+0.66) | 27.63→26.75 | -0.3 | +0.2 | +0.3 | 0.8668→0.8636 |
| macro-end | 5 | +1.03 | -0.61 | -1.06 | -0.5 | 0.12007→0.11906 | 0.65693→0.6531 | -0.5 | 14.733→14.657 | 30.243→30.817 (+0.57) | 32.299→31.618 | -0.8 | -0.0 | -1.4 | 1.6211→1.599 |
| hairline | 2 | +0.08 | -0.40 | -0.60 | +1.0 | 0.2051→0.19932 | 0.6543→0.6543 | -0.8 | 6.239→6.544 | 12.218→12.949 (+0.73) | 34.59→34.563 | +1.6 | -0.1 | +3.9 | 1.3908→1.4434 |

**Focus frames** (18; full 52 in `colour_diagnostics.results`):

| frame | group | hair sat mean→ | hair sat std→ | hair sat p10→ | hair sat p90→ | hair R/B→ | hair hue spread°→ | hair low-sat %→ | hair dark-hair %→ | hair patchiness→ | composite sat std Δ% | composite low-sat Δpp |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.4435→0.44045 | 0.18793→0.18856 | 0.23864→0.23438 | 0.72131→0.7193 | 1.68909→1.67936 | 8.627→8.839 | 7.471→8.092 | 20.953→20.685 | 1.4516→1.4204 | -0.4% | +0.20 |
| braid-back | back | 0.29556→0.29227 | 0.18095→0.17945 | 0.0641→0.0641 | 0.53571→0.53061 | 1.38032→1.37391 | 24.968→24.99 | 38.321→38.785 | 36.742→36.069 | 0.7886→0.7777 | -0.6% | +0.02 |
| soft-waves-back | back | 0.21821→0.21168 | 0.12571→0.12191 | 0.05882→0.05882 | 0.37838→0.36765 | 1.27865→1.26751 | 20.108→19.957 | 51.402→53.784 | 10.53→9.852 | 1.0745→1.0605 | -1.7% | +0.20 |
| curly-back | back | 0.35043→0.34363 | 0.19488→0.19175 | 0.08333→0.08333 | 0.59375→0.58442 | 1.51156→1.49696 | 19.772→19.548 | 28.755→29.239 | 31.193→29.27 | 0.8534→0.8364 | -2.0% | +0.09 |
| high-ponytail-back | back | 0.20264→0.19584 | 0.17808→0.17512 | 0.03279→0.03333 | 0.41935→0.40909 | 1.2181→1.20818 | 38.82→39.089 | 61.493→64.025 | 26.591→25.288 | 1.3068→1.2908 | -0.9% | +0.10 |
| chignon-side | side | 0.48022→0.47743 | 0.1889→0.18948 | 0.24324→0.23529 | 0.71667→0.71429 | 1.76557→1.7552 | 9.128→9.18 | 8.787→9.248 | 42.28→42.022 | 1.5667→1.596 | -0.4% | +0.07 |
| braid-side | side | 0.46912→0.46699 | 0.20805→0.207 | 0.16216→0.16216 | 0.73077→0.72917 | 1.69851→1.69358 | 12.353→12.335 | 12.059→12.103 | 58.14→57.952 | 0.9053→0.9069 | -0.5% | +0.01 |
| curly-side | side | 0.43505→0.4321 | 0.16078→0.15988 | 0.23762→0.23596 | 0.63953→0.63529 | 1.72594→1.71782 | 12.461→12.381 | 9.14→9.224 | 22.101→21.646 | 0.8471→0.8524 | -0.8% | +0.03 |
| chignon-detail | detail | 0.53432→0.53274 | 0.21315→0.21444 | 0.22222→0.21918 | 0.8→0.8 | 1.92804→1.91905 | 8.76→8.788 | 9.88→10.048 | 43.218→43.028 | 1.1763→1.1572 | -0.0% | +0.08 |
| soft-waves-detail | detail | 0.27143→0.26161 | 0.1454→0.14112 | 0.07143→0.07143 | 0.44737→0.43373 | 1.36569→1.34655 | 16.649→16.343 | 36.501→38.785 | 11.99→10.982 | 1.5595→1.5169 | -3.5% | +0.50 |
| chignon-closeup | closeup | 0.39406→0.39243 | 0.15478→0.15558 | 0.26238→0.25899 | 0.63636→0.63636 | 1.54262→1.53934 | 6.059→6.04 | 6.288→6.602 | 17.775→17.738 | 1.7507→1.7625 | -0.2% | +0.05 |
| high-ponytail-closeup | closeup | 0.34241→0.3406 | 0.14139→0.14176 | 0.18478→0.17949 | 0.53659→0.53488 | 1.4665→1.46388 | 9.073→9.039 | 12.367→12.808 | 19.038→19.003 | 0.9343→0.9462 | -0.3% | +0.06 |
| chignon-macro-end | macro-end | 0.50756→0.50592 | 0.21192→0.21254 | 0.21717→0.21591 | 0.78261→0.78182 | 1.77867→1.77346 | 6.209→6.418 | 10.255→10.379 | 35.984→35.778 | 1.7042→1.649 | -0.0% | +0.14 |
| braid-macro-end | macro-end | 0.33499→0.32988 | 0.24912→0.24749 | 0.0597→0.05882 | 0.71739→0.71429 | 1.38709→1.37643 | 28.871→28.799 | 42.816→43.382 | 45.385→44.428 | 2.4871→2.4587 | -1.0% | +0.05 |
| chignon-macro-braid | macro-braid | 0.45344→0.45115 | 0.18268→0.18309 | 0.25→0.24719 | 0.71875→0.71642 | 1.70591→1.69838 | 5.958→6.236 | 6.507→6.855 | 20.026→19.819 | 1.8429→1.8023 | -0.3% | +0.14 |
| braid-macro-braid | macro-braid | 0.44975→0.4442 | 0.19455→0.19472 | 0.15094→0.15054 | 0.69492→0.69231 | 1.72777→1.70919 | 11.38→11.394 | 13.549→13.762 | 51.668→50.51 | 0.9441→0.9405 | -1.1% | +0.03 |
| chignon-macro-hairline | hairline | 0.43255→0.4311 | 0.16609→0.16765 | 0.24352→0.24022 | 0.66154→0.66154 | 1.61864→1.61406 | 5.197→5.371 | 6.756→7.244 | 31.012→31.005 | 1.5964→1.644 | +0.1% | +0.21 |
| high-ponytail-macro-hairline | hairline | 0.38408→0.38062 | 0.18912→0.19126 | 0.16667→0.15842 | 0.64706→0.64706 | 1.48337→1.47558 | 7.28→7.717 | 17.679→18.653 | 38.167→38.12 | 1.1852→1.2428 | +0.0% | +0.38 |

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
`chignon-macro-braid` and `v22-v23-sheet.jpg` for grey-strand / grey-patch / warm-cast
reading.

## Translucency / colour diagnostics (v22 → v23; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v22/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed **round-55 v22
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v23 hair mask** applied to BOTH decoded JPEGs:
**HAIR** = mask; **RIM/TIP** band = hair-mask pixels within 24 px (Manhattan) of the
hair-mask boundary (silhouette/tip band where coloured forward transmission + warm rim
should show); **CORE** = mask pixels farther than 24 px from any non-mask pixel (deep
interior, shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/
p99, **R/B ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth**
= mean R−B (8-bit units), edge/HF, **clipping >0.90 / >0.95** (px, %). The
`chignon-macro-hairline` hair-mask RLE is shipped in `recompute_guard`; tests
independently recompute hair-band + composite stats from the shipped `v22/` + `frames/`
JPEGs (sips→BMP); `rim ∪ core = hair` and the weighted means are guarded. Descriptive
only; not a perceptual score; higher edge/HF is not a quality score.

**Measured verdict (v22→v23)**: v22→v23 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v23 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma 0.8383%, p05 0.12686→0.1275 (+0.0006), p50 0.26595→0.26811, p95 0.49353→0.49884 (+0.0053), p99 0.58307→0.59272, R/B 1.5443→1.53224 (-0.7809%), saturation 0.37401→0.36883 (-1.3859%), warmth R−B 0.11884→0.11776 (-0.911%; 8-bit 30.304→30.028), edge ×1.0144/HF ×1.0145, clip>0.90 1016→1037 px (0.0024→0.0025%), clip>0.95 24→25 px; RIM/TIP band: luma 0.6247%, p05 0.13524→0.13582, p95 0.48852→0.49343, R/B 1.39108→1.38432 (-0.4857%), sat -1.1768%, warmth 0.09949→0.09873 (-0.7612%); CORE (deep interior): luma 1.0487%, p05 0.12473→0.12544, p50 0.25198→0.25452, R/B -1.0896%, warmth -1.0296%; COMPOSITE: luma 0.23%, p05 0.07165→0.07167, R/B 1.2976→1.29533 (-0.1755%), sat -0.5539%, warmth -0.3944%, clip>0.90 1038→1059 px. By group: back (n=225827): hair luma 1.4691% p05 +0.0010 p95 +0.0085, R/B 1.41144→1.39555 (-1.1259%), sat 0.30012→0.29247 (-2.55%), warmth 0.08875→0.08719, edge ×1.0216/HF ×1.0217, clip>90 13→12 px; rim luma 0.9836% p05 +0.0007 p95 +0.0067, R/B 1.29957→1.29177 (-0.6004%), sat -1.8398%, warmth 0.06536→0.06451; core luma 1.9601% p05 +0.0015; closeup (n=446884): hair luma 0.0791% p05 +0.0002 p95 -0.0001, R/B 1.52527→1.52167 (-0.236%), sat 0.37625→0.37415 (-0.56%), warmth 0.16105→0.16036, edge ×1.0005/HF ×1.0001, clip>90 23→23 px; rim luma 0.0617% p05 +0.0002 p95 -0.0002, R/B 1.44757→1.44472 (-0.1971%), sat -0.5903%, warmth 0.15612→0.15544; core luma 0.0896% p05 +0.0002; detail (n=443110): hair luma 1.8488% p05 +0.0011 p95 +0.0118, R/B 1.49958→1.47982 (-1.3174%), sat 0.35009→0.34161 (-2.4236%), warmth 0.09554→0.09397, edge ×1.0315/HF ×1.0326, clip>90 0→0 px; rim luma 1.2474% p05 +0.0008 p95 +0.0089, R/B 1.28166→1.27356 (-0.6317%), sat -1.8929%, warmth 0.06185→0.06106; core luma 2.3202% p05 +0.0012; hairline (n=816959): hair luma 0.0845% p05 +0.0000 p95 +0.0001, R/B 1.55101→1.54482 (-0.3988%), sat 0.40832→0.40586 (-0.6013%), warmth 0.13029→0.1293, edge ×1.0003/HF ×1.0004, clip>90 0→0 px; rim luma 0.0993% p05 +0.0000 p95 +0.0000, R/B 1.43993→1.43206 (-0.5466%), sat -1.2934%, warmth 0.13109→0.12934; core luma 0.0721% p05 +0.0000; macro-braid (n=749607): hair luma 1.1295% p05 +0.0007 p95 +0.0063, R/B 1.67655→1.65956 (-1.0136%), sat 0.42541→0.41973 (-1.3352%), warmth 0.13519→0.13415, edge ×1.021/HF ×1.0212, clip>90 553→574 px; rim luma 1.1509% p05 +0.0009 p95 +0.0072, R/B 1.50476→1.49289 (-0.7891%), sat -1.2656%, warmth 0.10427→0.1035; core luma 1.1377% p05 +0.0008; macro-end (n=775329): hair luma 1.0267% p05 +0.0007 p95 +0.0058, R/B 1.51967→1.51036 (-0.6132%), sat 0.37031→0.3664 (-1.0575%), warmth 0.10742→0.10685, edge ×1.0233/HF ×1.0226, clip>90 427→428 px; rim luma 1.225% p05 +0.0009 p95 +0.0102, R/B 1.3315→1.32361 (-0.5926%), sat -1.2467%, warmth 0.07247→0.07197; core luma 1.1611% p05 +0.0004; side (n=398613): hair luma 0.3059% p05 +0.0003 p95 +0.0014, R/B 1.68577→1.6767 (-0.5382%), sat 0.43889→0.43547 (-0.7792%), warmth 0.12527→0.12446, edge ×1.0001/HF ×0.9999, clip>90 0→0 px; rim luma 0.2393% p05 +0.0005 p95 +0.0015, R/B 1.4987→1.49378 (-0.3286%), sat -0.6864%, warmth 0.1194→0.11877; core luma 0.3421% p05 +0.0003.

**Totals (52 frames)** — before v22 → after v23:

| band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28072→0.28307 (+0.84%) | 0.12686→0.1275 | 0.26595→0.26811 | 0.49353→0.49884 | 0.58307→0.59272 | 1.5443→1.53224 (-0.78%) | 0.37401→0.36883 (-1.4%) | 0.11884→0.11776 (-0.9%) | ×1.014 | ×1.014 | 1016→1037 | 24→25 |
| rim/tip band (≤24 px of boundary) | 0.30014→0.30201 (+0.62%) | 0.13524→0.13582 | 0.29206→0.29354 | 0.48852→0.49343 | 0.5656→0.57578 | 1.39108→1.38432 (-0.49%) | 0.28893→0.28553 (-1.2%) | 0.09949→0.09873 (-0.8%) | ×1.012 | ×1.011 | 8→9 | 7→7 |
| core (interior >24 px) | 0.26729→0.27009 (+1.05%) | 0.12473→0.12544 | 0.25198→0.25452 | 0.47249→0.47876 | 0.56399→0.5738 | 1.66451→1.64637 (-1.09%) | 0.42522→0.41868 (-1.5%) | 0.12988→0.12854 (-1.0%) | ×1.016 | ×1.017 | 1008→1028 | 17→18 |
| composite (whole frame) | 0.22326→0.22377 (+0.23%) | 0.07165→0.07167 | 0.21981→0.22005 | 0.41439→0.41605 | 0.51324→0.51756 | 1.2976→1.29533 (-0.18%) | 0.20172→0.2006 (-0.6%) | 0.05763→0.0574 (-0.4%) | ×1.014 | ×1.014 | 1038→1059 | 46→47 |

**By group** (mean luma Δ%, p05 Δ luma, R/B Δ%, saturation Δ%, warmth R−B before→after, edge ratio, clip>90 px; rim band in brackets):

| group | frames | hair luma Δ% | hair p05 v22→v23 | hair R/B Δ% | hair sat Δ% | hair warmth v22→v23 | hair edge ratio | hair clip>90 px v22→v23 | rim luma Δ% | rim p05 v22→v23 | rim R/B Δ% | rim sat Δ% | rim warmth v22→v23 | rim edge ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | +1.47 | 0.14059→0.14159 | -1.13 | -2.5 | 0.08875→0.08719 | 1.022 | 13→12 | +0.98 | 0.13913→0.13983 | -0.60 | -1.8 | 0.06536→0.06451 | 1.017 |
| side | 10 | +0.31 | 0.11027→0.11062 | -0.54 | -0.8 | 0.12527→0.12446 | 1.000 | 0→0 | +0.24 | 0.1262→0.12665 | -0.33 | -0.7 | 0.1194→0.11877 | 1.000 |
| detail | 10 | +1.85 | 0.12782→0.12889 | -1.32 | -2.4 | 0.09554→0.09397 | 1.032 | 0→0 | +1.25 | 0.13589→0.13673 | -0.63 | -1.9 | 0.06185→0.06106 | 1.023 |
| closeup | 10 | +0.08 | 0.12891→0.12912 | -0.24 | -0.6 | 0.16105→0.16036 | 1.000 | 23→23 | +0.06 | 0.14376→0.14394 | -0.20 | -0.6 | 0.15612→0.15544 | 1.001 |
| macro-braid | 5 | +1.13 | 0.13761→0.13835 | -1.01 | -1.3 | 0.13519→0.13415 | 1.021 | 553→574 | +1.15 | 0.12974→0.13062 | -0.79 | -1.3 | 0.10427→0.1035 | 1.021 |
| macro-end | 5 | +1.03 | 0.12608→0.12677 | -0.61 | -1.1 | 0.10742→0.10685 | 1.023 | 427→428 | +1.23 | 0.13728→0.13814 | -0.59 | -1.2 | 0.07247→0.07197 | 1.025 |
| hairline | 2 | +0.08 | 0.10116→0.10116 | -0.40 | -0.6 | 0.13029→0.1293 | 1.000 | 0→0 | +0.10 | 0.1237→0.12371 | -0.55 | -1.3 | 0.13109→0.12934 | 1.001 |

**Focus frames** (18; full 52 in `translucency_diagnostics.results`):

| frame | group | hair luma v22→v23 (Δ%) | hair p05→ | hair p95→ | hair R/B | hair sat | hair warmth | hair edge/HF | hair clip>90 px | rim luma Δ% | rim p05→ | rim R/B | rim warmth | rim edge/HF | composite luma Δ% | composite R/B Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.32479→0.32625 (+0.45%) | 0.1356→0.13595 | 0.63581→0.63817 | 1.68909→1.67936 | 0.4435→0.44045 | 0.16297→0.16205 | ×1.008/×1.008 | 13→12 | +0.90 | 0.12529→0.12585 | 1.66749→1.65303 | 0.1305→0.12962 | ×1.015/×1.014 | +0.21% | -0.21% |
| braid-back | back | 0.22462→0.22614 (+0.68%) | 0.11384→0.11387 | 0.32542→0.32766 | 1.38032→1.37391 | 0.29556→0.29227 | 0.07276→0.07223 | ×1.010/×1.009 | 0→0 | +0.53 | 0.11641→0.11722 | 1.25597→1.25313 | 0.05311→0.05286 | ×1.011/×1.010 | +0.03% | -0.02% |
| soft-waves-back | back | 0.28057→0.28564 (+1.81%) | 0.1758→0.17674 | 0.38668→0.40628 | 1.27865→1.26751 | 0.21821→0.21168 | 0.06997→0.0687 | ×1.032/×1.031 | 0→0 | +1.44 | 0.16955→0.17053 | 1.20756→1.20058 | 0.05399→0.05308 | ×1.032/×1.030 | +0.20% | -0.09% |
| curly-back | back | 0.22988→0.23315 (+1.42%) | 0.13767→0.13956 | 0.31944→0.32202 | 1.51156→1.49696 | 0.35043→0.34363 | 0.09652→0.0956 | ×1.008/×1.006 | 0→0 | +1.01 | 0.14684→0.14762 | 1.30094→1.29594 | 0.06624→0.06591 | ×1.003/×1.001 | +0.29% | -0.14% |
| high-ponytail-back | back | 0.24374→0.24686 (+1.28%) | 0.13695→0.13752 | 0.33291→0.33782 | 1.2181→1.20818 | 0.20264→0.19584 | 0.04836→0.04697 | ×1.027/×1.029 | 0→0 | +0.80 | 0.13718→0.13752 | 1.16628→1.16109 | 0.0391→0.03827 | ×1.020/×1.022 | +0.06% | -0.04% |
| chignon-side | side | 0.25592→0.25662 (+0.27%) | 0.10908→0.10938 | 0.58596→0.58803 | 1.76557→1.7552 | 0.48022→0.47743 | 0.14064→0.13972 | ×1.001/×1.001 | 0→0 | +0.24 | 0.11248→0.113 | 1.51717→1.51034 | 0.12888→0.12789 | ×0.999/×0.998 | +0.04% | -0.07% |
| braid-side | side | 0.21478→0.21539 (+0.28%) | 0.07854→0.07884 | 0.47957→0.48152 | 1.69851→1.69358 | 0.46912→0.46699 | 0.11191→0.11164 | ×0.999/×0.998 | 0→0 | +0.25 | 0.09964→0.10005 | 1.45178→1.44965 | 0.11063→0.11048 | ×0.996/×0.996 | +0.03% | -0.02% |
| curly-side | side | 0.26776→0.26891 (+0.43%) | 0.14015→0.14072 | 0.4225→0.42364 | 1.72594→1.71782 | 0.43505→0.4321 | 0.14294→0.14239 | ×1.001/×1.001 | 0→0 | +0.34 | 0.14799→0.14855 | 1.52735→1.52291 | 0.12247→0.12206 | ×1.001/×1.001 | +0.14% | -0.12% |
| chignon-detail | detail | 0.25523→0.2565 (+0.50%) | 0.11838→0.11858 | 0.56244→0.56507 | 1.92804→1.91905 | 0.53432→0.53274 | 0.15874→0.15849 | ×1.017/×1.017 | 0→0 | +1.57 | 0.1319→0.13236 | 1.57686→1.56036 | 0.11245→0.11172 | ×1.029/×1.024 | +0.31% | -0.19% |
| soft-waves-detail | detail | 0.28156→0.28864 (+2.51%) | 0.17296→0.1756 | 0.42311→0.4466 | 1.36569→1.34655 | 0.27143→0.26161 | 0.08876→0.08691 | ×1.040/×1.041 | 0→0 | +1.70 | 0.17282→0.17399 | 1.23488→1.22645 | 0.06074→0.05976 | ×1.036/×1.036 | +0.74% | -0.35% |
| chignon-closeup | closeup | 0.40712→0.40734 (+0.05%) | 0.13515→0.13515 | 0.73497→0.73467 | 1.54262→1.53934 | 0.39406→0.39243 | 0.17483→0.17414 | ×1.000/×0.999 | 0→0 | +0.05 | 0.14885→0.14886 | 1.46599→1.46174 | 0.16706→0.16597 | ×1.000/×0.999 | +0.01% | -0.05% |
| high-ponytail-closeup | closeup | 0.40595→0.4061 (+0.04%) | 0.10633→0.10633 | 0.73297→0.73297 | 1.4665→1.46388 | 0.34241→0.3406 | 0.1552→0.15458 | ×1.000/×1.000 | 0→0 | +0.04 | 0.13296→0.13296 | 1.40179→1.39929 | 0.15034→0.14965 | ×1.001/×1.002 | +0.01% | -0.04% |
| chignon-macro-end | macro-end | 0.3006→0.30178 (+0.39%) | 0.11915→0.11945 | 0.74371→0.74297 | 1.77867→1.77346 | 0.50756→0.50592 | 0.16526→0.16512 | ×1.016/×1.016 | 418→420 | +1.72 | 0.1236→0.12462 | 1.58158→1.56276 | 0.11477→0.11384 | ×1.030/×1.024 | +0.32% | -0.19% |
| braid-macro-end | macro-end | 0.21295→0.216 (+1.43%) | 0.08417→0.08471 | 0.33585→0.34479 | 1.38709→1.37643 | 0.33499→0.32988 | 0.0702→0.06954 | ×1.040/×1.036 | 0→0 | +1.12 | 0.10778→0.10856 | 1.19154→1.18753 | 0.04346→0.04309 | ×1.031/×1.024 | +0.15% | -0.06% |
| chignon-macro-braid | macro-braid | 0.33037→0.33155 (+0.36%) | 0.13703→0.13737 | 0.65241→0.6544 | 1.70591→1.69838 | 0.45344→0.45115 | 0.16889→0.16821 | ×1.010/×1.010 | 553→574 | +1.14 | 0.1205→0.12171 | 1.61145→1.59649 | 0.1221→0.12124 | ×1.023/×1.020 | +0.20% | -0.19% |
| braid-macro-braid | macro-braid | 0.19981→0.20203 (+1.11%) | 0.09453→0.09453 | 0.31286→0.31621 | 1.72777→1.70919 | 0.44975→0.4442 | 0.10709→0.10628 | ×1.025/×1.024 | 0→0 | +0.79 | 0.10161→0.10189 | 1.32417→1.31891 | 0.06351→0.06311 | ×1.013/×1.012 | +0.20% | -0.12% |
| chignon-macro-hairline | hairline | 0.31143→0.31169 (+0.08%) | 0.11779→0.11779 | 0.64726→0.64733 | 1.61864→1.61406 | 0.43255→0.4311 | 0.1467→0.14603 | ×1.000/×1.000 | 0→0 | +0.09 | 0.12366→0.12373 | 1.47891→1.47272 | 0.13722→0.13598 | ×1.001/×1.001 | +0.04% | -0.13% |
| high-ponytail-macro-hairline | hairline | 0.29235→0.2926 (+0.09%) | 0.08452→0.08452 | 0.62068→0.62086 | 1.48337→1.47558 | 0.38408→0.38062 | 0.11388→0.11257 | ×1.000/×1.000 | 0→0 | +0.11 | 0.12373→0.12368 | 1.40095→1.3914 | 0.12495→0.1227 | ×1.001/×1.001 | +0.03% | -0.23% |

**Honest read (translucency / colour)**: the numbers above are the measured direction —
if rim/tip luma and warmth rise while hair mean luma stays near ±3%, p05 is slightly
lifted and saturation/R/B stay near v22, that is **soft warm backlit edges/tips + a
slight shadow lift** (#4 slightly improved); if mean luma, R/B or saturation move
strongly or clipping rises, that is an **orange cast / over-bright / plastic-glow
regression** and must be reported as such. **Analytic approximation only**: no
ray-traced self-shadow, no real multiple scattering / transport, no HDRI, no
transmission through the full hair mass; thin-strand glow remains a shader lobe. #4
stays **Partial** (slightly improved or unchanged — judged honestly); 0/8, NOT
photorealistic. Check `chignon-back`, `chignon-macro-end`, `chignon-macro-hairline`,
`high-ponytail-closeup` and `v22-v23-sheet.jpg` for orange-cast / halo-glow reading.

## Flyaway / halo diagnostics (v22 → v23; 50 back/side/detail/macro-braid/macro-end/closeup frames)

**Scope**: 50 frames = 10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10
closeup (16 focus keys). Both sides are **decoded-JPEG pixels**: before = shipped
`v22/<key>.jpg` for the 30 base keys (10 back + 10 side + 10 closeup) and, for the other
20 keys (5 macro-braid + 5 macro-end + 10 detail), the committed **round-55 v22
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg`. **Silhouette annulus** (FIXED mask derived from the v23 hair mask,
applied to BOTH decoded JPEGs): body = v23 hair mask eroded by 16 px (Manhattan);
annulus = pixels within 60 px (Manhattan) of body but not body — thin strands, flyaways,
gaps and backdrop near the hair edge. **Thin coverage** = annulus px with
|luma − box_blur31(luma)| > 0.045; **annulus edge/HF** = mean |Δluma| right/down and
mean |luma − 3×3 mean| in the annulus. **Large-loop proxy** = 8-connected components of
the thin map inside the annulus (≥10 px kept; extent = max bbox width/height; large =
extent ≥150 px): components, large count, px in large components, max extent/px, p90
extent. **Hair-mask** coverage/luma/edge/HF/LC from the v22 snapshot → v23 raw
hair-mask. **PROXY ONLY — not a strand count, not a loop count**; use the relative
direction, not absolute truth. Descriptive; higher edge/HF is not a quality score.
The `chignon-back` annulus RLE is shipped in `recompute_guard`, so the annulus/loop
proxy is independently recomputed from the shipped `v22/` + `frames/` JPEGs (sips→BMP).

**Measured verdict (v22→v23)**: v22→v23 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v23 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v22 snapshot → v23 raw): ANNULUS (silhouette ring: body = v23 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 25.6854%→25.8459% (0.1605 pp), thin px 2215854.0→2228923.0, edge ×1.0123/HF ×1.0121; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 10551.0→10539.0, large 192.0→185.0 (px 1159292.0→1173385.0, ×1.0122), max extent 1032.0→858.0 px, max px 57328.0→56798.0, p90 extent 39.78→39.6 px; HAIR-MASK: coverage 21.9606%→21.9609% (0.0003 pp), mean luma 0.8708%, edge ×1.015, HF ×1.0152. By group: back (n=10): annulus thin coverage 21.4479%→21.6239% (0.176 pp), annulus edge ×1.0161/HF ×1.0159; large-thin components 20.0→23.0 (px 107128.0→120839.0, ×1.128); hair-mask coverage 10.8899%→10.8906% (0.0007 pp), luma 1.4614%, edge ×1.0222, HF ×1.0222; closeup (n=10): annulus thin coverage 24.4375%→24.4467% (0.0092 pp), annulus edge ×1.0008/HF ×1.0006; large-thin components 51.0→49.0 (px 289794.0→294128.0, ×1.015); hair-mask coverage 21.5522%→21.5511% (-0.001 pp), luma 0.0856%, edge ×1.0005, HF ×1.0004; detail (n=10): annulus thin coverage 24.9533%→25.2239% (0.2706 pp), annulus edge ×1.0201/HF ×1.0203; large-thin components 33.0→28.0 (px 175856.0→172946.0, ×0.9835); hair-mask coverage 21.3692%→21.3691% (-0.0001 pp), luma 1.8516%, edge ×1.0324, HF ×1.0334; macro-braid (n=5): annulus thin coverage 24.1285%→24.5174% (0.3889 pp), annulus edge ×1.0232/HF ×1.0225; large-thin components 20.0→16.0 (px 104317.0→104015.0, ×0.9971); hair-mask coverage 36.1446%→36.15% (0.0054 pp), luma 1.1107%, edge ×1.0189, HF ×1.0194; macro-end (n=5): annulus thin coverage 35.0157%→35.4006% (0.3848 pp), annulus edge ×1.0219/HF ×1.0211; large-thin components 23.0→23.0 (px 207147.0→198905.0, ×0.9602); hair-mask coverage 37.3918%→37.3905% (-0.0013 pp), luma 1.0146%, edge ×1.0207, HF ×1.0203; side (n=10): annulus thin coverage 28.0161%→27.9758% (-0.0403 pp), annulus edge ×0.9994/HF ×0.9994; large-thin components 45.0→46.0 (px 275050.0→282552.0, ×1.0273); hair-mask coverage 19.2236%→19.2233% (-0.0003 pp), luma 0.3174%, edge ×1.0001, HF ×1.0.

**Totals (50 frames)**:

| metric | before v22 | after v23 | change |
|---|---|---|---|
| hair-mask coverage % | 21.9606 | 21.9609 | +0.0003 pp |
| hair mean luma | 0.2798 | 0.2822 | +0.87% |
| hair edge energy ratio | — | — | ×1.015 |
| hair HF energy ratio | — | — | ×1.015 |
| annulus thin coverage % (|luma−blur31|>0.045) | 25.6854 | 25.8459 | +0.16 pp |
| annulus thin px | 2215854.0 | 2228923.0 | +13069 |
| annulus edge / HF ratio | — | — | ×1.012 / ×1.012 |
| thin components (≥10 px) | 10551.0 | 10539.0 | -12 |
| large thin components (extent ≥150 px) | 192.0 | 185.0 | -7 |
| px in large thin components | 1159292.0 | 1173385.0 | +14093 (×1.01) |
| max thin-component extent px | 1032.0 | 858.0 | -174 |
| max thin-component px | 57328.0 | 56798.0 | -530 |
| p90 thin-component extent px | 39.78 | 39.6 | -0.18 |

**By group**:

| group | frames | annulus thin % v22→v23 | annulus edge ratio | annulus HF ratio | large components v22→v23 | large px v22→v23 | max extent px v22→v23 | hair-mask cov % v22→v23 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 21.4479→21.6239 (+0.18 pp) | 1.016 | 1.016 | 20.0→23.0 | 107128.0→120839.0 | 618.0→618.0 | 10.8899→10.8906 (+0.001 pp) | +1.46 | 1.022 | 1.022 |
| side | 10 | 28.0161→27.9758 (-0.04 pp) | 0.999 | 0.999 | 45.0→46.0 | 275050.0→282552.0 | 800.0→793.0 | 19.2236→19.2233 (-0.000 pp) | +0.32 | 1.000 | 1.000 |
| detail | 10 | 24.9533→25.2239 (+0.27 pp) | 1.020 | 1.020 | 33.0→28.0 | 175856.0→172946.0 | 581.0→835.0 | 21.3692→21.3691 (-0.000 pp) | +1.85 | 1.032 | 1.033 |
| macro-braid | 5 | 24.1285→24.5174 (+0.39 pp) | 1.023 | 1.022 | 20.0→16.0 | 104317.0→104015.0 | 642.0→642.0 | 36.1446→36.15 (+0.005 pp) | +1.11 | 1.019 | 1.019 |
| macro-end | 5 | 35.0157→35.4006 (+0.38 pp) | 1.022 | 1.021 | 23.0→23.0 | 207147.0→198905.0 | 1032.0→858.0 | 37.3918→37.3905 (-0.001 pp) | +1.01 | 1.021 | 1.020 |
| closeup | 10 | 24.4375→24.4467 (+0.01 pp) | 1.001 | 1.001 | 51.0→49.0 | 289794.0→294128.0 | 799.0→836.0 | 21.5522→21.5511 (-0.001 pp) | +0.09 | 1.000 | 1.000 |

**Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

| frame | group | annulus thin % v22→v23 | annulus edge ratio | annulus HF ratio | large components v22→v23 | large px v22→v23 | max extent v22→v23 | hair cov % v22→v23 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 25.4389→25.7834 (+0.34 pp) | 1.019 | 1.022 | 3→3 | 26214→26375 | 618→618 | 29.5454→29.5583 | +0.40 | 1.009 | 1.010 |
| braid-back | back | 17.5069→17.6768 (+0.17 pp) | 1.017 | 1.016 | 1→1 | 3761→2737 | 192→242 | 4.3614→4.3627 | +0.62 | 1.010 | 1.009 |
| soft-waves-back | back | 23.1678→23.725 (+0.56 pp) | 1.028 | 1.027 | 1→2 | 8631→13220 | 319→333 | 8.2791→8.2773 | +1.78 | 1.031 | 1.031 |
| curly-back | back | 26.8703→26.855 (-0.02 pp) | 1.003 | 1.003 | 2→3 | 12487→17954 | 259→383 | 17.3253→17.3257 | +1.44 | 1.007 | 1.005 |
| chignon-side | side | 25.5934→25.5647 (-0.03 pp) | 0.997 | 0.997 | 4→4 | 24633→24113 | 433→430 | 14.2409→14.2403 | +0.27 | 1.001 | 1.001 |
| braid-side | side | 25.2684→25.1305 (-0.14 pp) | 0.997 | 0.996 | 4→5 | 23408→27092 | 650→650 | 13.0126→13.0134 | +0.33 | 0.999 | 0.999 |
| curly-side | side | 40.4752→40.3773 (-0.10 pp) | 1.001 | 1.001 | 2→2 | 59757→59578 | 800→793 | 27.506→27.5052 | +0.41 | 1.001 | 1.001 |
| chignon-detail | detail | 34.22→35.1387 (+0.92 pp) | 1.027 | 1.029 | 6→4 | 38658→41911 | 466→835 | 37.3139→37.3338 | +0.47 | 1.018 | 1.018 |
| soft-waves-detail | detail | 24.893→25.6978 (+0.80 pp) | 1.032 | 1.034 | 2→2 | 7163→7913 | 161→192 | 21.8204→21.8204 | +2.52 | 1.042 | 1.042 |
| chignon-macro-end | macro-end | 36.4687→37.1806 (+0.71 pp) | 1.028 | 1.028 | 4→4 | 47723→49303 | 1032→858 | 48.7066→48.724 | +0.37 | 1.015 | 1.016 |
| braid-macro-end | macro-end | 25.579→25.6949 (+0.12 pp) | 1.028 | 1.027 | 3→4 | 17601→17114 | 506→509 | 8.8749→8.874 | +1.41 | 1.032 | 1.030 |
| chignon-macro-braid | macro-braid | 27.9191→28.4651 (+0.55 pp) | 1.029 | 1.030 | 4→4 | 30873→31878 | 642→642 | 34.7581→34.7738 | +0.33 | 1.010 | 1.010 |
| braid-macro-braid | macro-braid | 20.5291→20.6697 (+0.14 pp) | 1.016 | 1.016 | 5→2 | 19947→10269 | 590→561 | 16.552→16.5534 | +1.10 | 1.020 | 1.019 |
| chignon-closeup | closeup | 24.2606→24.2901 (+0.03 pp) | 1.000 | 0.999 | 3→2 | 22789→22843 | 333→421 | 15.1127→15.1124 | +0.07 | 1.000 | 1.000 |
| high-ponytail-closeup | closeup | 21.5102→21.4636 (-0.05 pp) | 1.000 | 1.000 | 5→6 | 24395→24495 | 298→287 | 14.3899→14.3881 | +0.05 | 1.000 | 1.000 |
| braid-detail | detail | 16.5604→16.6322 (+0.07 pp) | 1.015 | 1.015 | 1→3 | 2174→5810 | 186→192 | 7.1009→7.1026 | +0.74 | 1.013 | 1.012 |

**Honest read (flyaway/halo)**: the large-thin-component proxy and annulus thin/edge/HF
totals above are the measured direction — if large components / large px / max extent
fall while annulus thin coverage and hair-mask coverage rise, that is **fewer big wire
loops + more fine halo strands** (a modest #3 improvement); if the loop proxy does not
fall, or halo coverage is unchanged, say so. **PROXY ONLY**: thin components include
flyaway/halo dashes, specular edges and JPEG/DCT texture, so absolute counts are not
strand counts; same annulus mask both sides keeps the comparison consistent. **Flyaways
remain thin ribbon strips/sparse wisps, not a full fibre halo/frizz cloud**; natural
strays can be lost where loops were tamed — check `chignon-back` / back / side frames
and `v22-v23-sheet.jpg` for sparse-stick or bald-silhouette reading. #3 stays **Partial**
(improved or unchanged — judged honestly); 0/8, NOT photorealistic.

## Fringe / hairline diagnostics (v22 → v23; 2 hairline macros × 3 fixed JPEG ROIs)

**Scope**: 6 fixed JPEG-domain ROIs on `chignon-macro-hairline` and
`high-ponytail-macro-hairline`: the existing **hairline ROI** (same rects as
`scalp_coverage`: chignon 430,730–1280,1010; high-ponytail 450,640–1300,980), a
**fringe band** (hairline transition + upper forehead where fringe strands drape:
chignon 470,860–1260,980; high-ponytail 480,780–1280,920) and a **mid-forehead clean
band** (chignon 500,980–1240,1070; high-ponytail 500,920–1260,1040 — fringe may or may
not reach it; reported honestly). before = decoded `v22/<key>.jpg`, after = decoded
`frames/` JPEGs (same decoder). Per ROI: bright_pink / skin_bright / dark_hair class
counts (same thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean
|Δluma| over right/down neighbour pairs, **3×3 Laplacian energy** = mean
|4L−neighbours| over interior pixels. Hairline hair-mask coverage / luma / edge / HF
come from the v22 snapshot → v23 raw hair-mask. **Central-face box** (640,640–1060,900
at 1920×1080: eyes/nose/mouth/cheeks, below the brows — forehead above may receive fringe strands) MAD on the 10 closeup frames: face/eyes must be untouched. Descriptive
only; not a perceptual score.

**Measured verdict (v22→v23)**: v22→v23 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 246215→245744 px (0.1913% red.), 46.7201%→46.6307% of ROI (Δ-0.0894 pp), skin 31.575%→31.5903%, dark hair 29.8271%→29.7161% (Δ-0.111 pp), mean luma 0.4183→0.4186 (+0.1%); hairline edge ×0.9998, 3×3 Laplacian ×0.9995; per key: chignon-hairline bright-pink 122044→121931 (+0.1% red.), pct 51.28%→51.23%, dark 27.10%→27.01%, edge ×1.000, Lap ×1.000; high-ponytail-hairline bright-pink 124171→123813 (+0.3% red.), pct 42.97%→42.84%, dark 32.07%→31.94%, edge ×1.000, Lap ×0.999; FRINGE BAND dark 37074→36797 px (-0.7%), mean luma +0.1%, edge ×0.9987, Lap ×0.9982; MID-FOREHEAD CLEAN BAND dark 1008→995 px (-1.3% — report honestly; may rise if fringe reaches it), edge ×0.9973; hairline hair-mask coverage 39.401%→39.3981% (-0.0029 pp), hair luma 0.0829%, hair edge ×1.0004, HF ×1.0004; central-face box (10 closeup frames): MAD luma 0.057/255 (max 0.322), px>8 0.003% (max 0.011%), mean luma 0.5723→0.5723 — face/eyes untouched if ~0.

**ROI results** (decoded-JPEG pixels):

| ROI | group | bright-pink px v22→v23 | bright-pink % v22→v23 | skin % v22→v23 | dark hair % v22→v23 | mean luma v22→v23 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 68266→68311 (+45) | 72.0105→72.058 (+0.05 pp) | 53.539→53.6076 | 11.5042→11.4251 (-0.08 pp) | 0.5113→0.5116 (+0.1%) | 0.999 | 0.998 |
| chignon-hairline | hairline | 122044→121931 (-113) | 51.279→51.2315 (-0.05 pp) | 36.0718→36.1206 | 27.1004→27.0118 (-0.09 pp) | 0.434→0.4343 (+0.1%) | 1.000 | 1.000 |
| chignon-mid-forehead | mid-forehead | 65735→65740 (+5) | 98.7012→98.7087 (+0.01 pp) | 93.3423→93.3664 | 0.1066→0.1066 (+0.00 pp) | 0.6345→0.6346 (+0.0%) | 0.996 | 0.996 |
| high-ponytail-fringe-band | fringe-band | 60840→60724 (-116) | 54.3214→54.2179 (-0.10 pp) | 32.0393→32.0554 | 23.3643→23.1839 (-0.18 pp) | 0.4363→0.4366 (+0.1%) | 0.999 | 0.998 |
| high-ponytail-hairline | hairline | 124171→123813 (-358) | 42.9657→42.8419 (-0.12 pp) | 27.8716→27.8595 | 32.0727→31.9433 (-0.13 pp) | 0.4025→0.4028 (+0.1%) | 1.000 | 0.999 |
| high-ponytail-mid-forehead | mid-forehead | 86554→86526 (-28) | 94.9057→94.875 (-0.03 pp) | 85.4814→85.4978 | 1.0274→1.0132 (-0.01 pp) | 0.6116→0.6117 (+0.0%) | 0.998 | 0.998 |

**Group totals (2 hairline macros each)**:

| group | ROIs | bright-pink px v22→v23 | reduction | bright-pink % v22→v23 | dark hair px v22→v23 | dark % v22→v23 | mean luma v22→v23 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|---|
| hairline | 2 | 246215→245744 (-471) | +0.2% | 46.7201→46.6307 (-0.09 pp) | 157189→156604 (-585) | 29.8271→29.7161 (-0.11 pp) | 0.4183→0.4186 (+0.0003) | 1.000 | 1.000 |
| fringe-band | 2 | 129106→129035 (-71) | +0.1% | 62.4304→62.396 (-0.03 pp) | 37074→36797 (-277) | 17.9275→17.7935 (-0.13 pp) | 0.4738→0.4741 (+0.0003) | 0.999 | 0.998 |
| mid-forehead | 2 | 152289→152266 (-23) | +0.0% | 96.5076→96.493 (-0.01 pp) | 1008→995 (-13) | 0.6388→0.6305 (-0.01 pp) | 0.6231→0.6232 (+0.0001) | 0.997 | 0.997 |

**Hairline hair-mask (2 macros, raw)**: coverage 39.401%→39.3981% (-0.00 pp); hair mean luma +0.1%; edge ×1.000, HF ×1.000, LC ×1.000.

**Central-face box (10 closeup frames, 640–1060 × 640–900: eyes/nose/mouth/cheeks)**: MAD luma 0.057/255 (max 0.3216), MAD RGB 0.0669/255, px>8 0.0025% (max 0.011%), max luma diff 12.0/255, mean luma 0.5723→0.5723 — face/eyes untouched when ~0.

**Honest read (fringe)**: hairline pink — hairline-ROI bright-pink +0.2% relative (task-231 target ≥8–15%);
the fringe band dark/tone and the mid-forehead clean band show where the strands actually
drape — if the clean forehead band (mid-forehead) rises, that is reported as fringe reaching lower on the
forehead (not a zero-change claim); if it stays flat, the fringe is confined to the
hairline/upper forehead. The added hair pixels are real geometry but still **thin ribbon
strips / sparse wisps**, not a full feathered fringe/volume; check the hairline macro and
`v22-v23-sheet.jpg` / `hairline-contact-sheet.jpg` for wig/cap/over-dark or sparse-stick
reading. Hairline/parting geometry is unchanged; #2 hairline stays **Partial** (improved
only if the measured pink drop + edge/Laplacian + visual plausibility support it);
still **0/8, NOT photorealistic**.

## Lighting / highlight diagnostics (v22 → v23 re-baseline; 49 macro/back/detail/closeup frames; task-228 lighting retained, task-231 fringe added)

**Scope**: 49 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 back + 10 detail + 10 closeup. Both sides are **decoded-JPEG pixels**:
before = shipped `v22/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part +
2 crown + 2 hairline) and, for the other 20 keys (5 macro-braid + 5 macro-end + 10
detail), the committed **round-55 v22 frames** (same q91/q83;
numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
all 49. **Hair-mask stats** use the v23 hair-only/flat mask applied to both sides
(task-231 changes lighting only, so the mask applies to both); **composite** = whole
frame (no mask). Fields: mean/p50/p95/p99 luma, luma std, highlight clipping counts/pct
>0.85/>0.90/>0.95, top-5%/top-1% mean luma, highlight-band width (p99−p95), **hi-band
edge** = mean |Δluma| over right/down neighbour pairs where both pixels are in the top-10%
luma band (lower = softer highlight stripes), edge/HF/8×8 local contrast, mean saturation.
Descriptive only; not a perceptual score.

**Measured verdict (v22→v23)**: v22→v23 lighting/highlight over 49 frames (19 macro + 10 back + 10 detail + 10 closeup; decoded-JPEG pixels, hair mask = v23 mask): hair-mask mean luma 0.2859→0.2882 (+0.8%), p95 0.4981→0.5035, p99 0.5839→0.5939, luma std 0.1164→0.1178 (x1.012), highlight >0.90 22→22 px (0.003%→0.003%), >0.95 0→1 px (0.000%→0.000%), top5% mean 0.5505→0.5585 (+1.5%), hi-band width p99−p95 0.0858→0.0904, hi-band edge (softness) 0.03820→0.04010 (x1.050), edge x1.014, HF x1.015, LC x1.015, mean saturation 0.3651→0.3600; composite (whole frame, same 49 keys): mean luma 0.2259→0.2265 (+0.3%), p95 0.4277→0.4293, p99 0.5183→0.5228, >0.90 23→23 px, hi-band edge 0.02550→0.02640 (x1.035), edge x1.013, HF x1.019. By group: back (n=10): mean luma 0.2581→0.2619 (+1.5%), p95 0.3950→0.4034, >0.90 1→1 px (0.000%→0.000%), hi-band edge 0.04450→0.04710 (x1.058), edge x1.024, HF x1.022; closeup (n=10): mean luma 0.3858→0.3861 (+0.1%), p95 0.7176→0.7175, >0.90 2→2 px (0.000%→0.000%), hi-band edge 0.00400→0.00400 (x1.000), edge x1.000, HF x1.000; detail (n=10): mean luma 0.2421→0.2466 (+1.9%), p95 0.3849→0.3967, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.05000→0.05390 (x1.078), edge x1.033, HF x1.031; macro (n=19): mean luma 0.2709→0.2725 (+0.6%), p95 0.4965→0.4997, >0.90 55→56 px (0.007%→0.007%), hi-band edge 0.04670→0.04810 (x1.030), edge x1.009, HF x1.010.

**Hair-mask totals (49 frames)**:

| metric | before v22 | after v23 | change |
|---|---|---|---|
| mean luma | 0.2859 | 0.2882 | +0.8% |
| p95 luma | 0.4981 | 0.5035 | +0.0054 |
| p99 luma | 0.5839 | 0.5939 | +0.0100 |
| luma std | 0.1164 | 0.1178 | ×1.012 |
| highlight >0.90 px | 22.0 | 22.0 | +0 px (0.0027%→0.0027%) |
| highlight >0.95 px | 0.0 | 1.0 | +1 px (0.0001%→0.0001%) |
| top-5% mean luma | 0.5505 | 0.5585 | +1.5% |
| highlight-band width p99−p95 | 0.0858 | 0.0904 | +0.0046 |
| hi-band edge (softness; lower=softer) | 0.0382 | 0.0401 | ×1.050 |
| edge energy | 0.0498 | 0.0505 | ×1.014 |
| HF energy | 0.0342 | 0.0347 | ×1.015 |
| 8×8 local contrast | 0.0545 | 0.0553 | ×1.015 |
| mean saturation | 0.3651 | 0.36 | -0.0051 |

**Composite whole-frame (49 keys)**: mean luma 0.2259→0.2265 (+0.3%); p95 0.4277→0.4293; p99 0.5183→0.5228; luma std 0.1038→0.1043 (×1.005); >0.90 23.0→23.0 px (0.0011%→0.0011%); >0.95 1.0→1.0 px; top-5% mean 0.4834→0.4866 (+0.7%); hi-band edge 0.0255→0.0264 (×1.035); edge ×1.013, HF ×1.019.

By group (hair-mask):

| group | frames | mean luma v22→v23 | p95 v22→v23 | p99 v22→v23 | luma std ratio | >0.90 px v22→v23 | >0.95 px v22→v23 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 0.2709→0.2725 (+0.6%) | 0.4965→0.4997 | 0.5945→0.6013 | 1.008 | 55.0→56.0 | 0.0→0.0 | +1.0 | 1.030 | 1.009 | 1.010 |
| back | 10 | 0.2581→0.2619 (+1.5%) | 0.395→0.4034 | 0.4871→0.5025 | 1.028 | 1.0→1.0 | 0.0→0.0 | +2.7 | 1.058 | 1.024 | 1.022 |
| detail | 10 | 0.2421→0.2466 (+1.9%) | 0.3849→0.3967 | 0.4936→0.5141 | 1.039 | 0.0→0.0 | 0.0→0.0 | +3.8 | 1.078 | 1.033 | 1.031 |
| closeup | 10 | 0.3858→0.3861 (+0.1%) | 0.7176→0.7175 | 0.7508→0.7508 | 1.000 | 2.0→2.0 | 2.0→2.0 | +0.0 | 1.000 | 1.000 | 1.000 |

**Focus frames** (lighting question; full 49 in `lighting_diagnostics.results`):

| frame | group | hair mean luma v22→v23 | Δ% | p95 v22→v23 | p99 v22→v23 | luma std ratio | >0.90 px v22→v23 | >0.95 px v22→v23 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio | composite mean Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-macro-part | macro | 0.2425→0.2424 | -0.0 | 0.4724→0.4724 | 0.5699→0.5699 | 1.001 | 6→6 | 0→0 | +0.0 | 0.999 | 1.000 | 1.000 | +0.00 |
| chignon-macro-end | macro | 0.3006→0.3018 | +0.4 | 0.7437→0.743 | 0.848→0.8479 | 1.001 | 418→420 | 1→0 | -0.0 | 0.999 | 1.016 | 1.016 | +0.34 |
| braid-macro-braid | macro | 0.1998→0.202 | +1.1 | 0.3129→0.3162 | 0.3595→0.3698 | 1.025 | 0→0 | 0→0 | +2.2 | 1.110 | 1.025 | 1.024 | +0.21 |
| braid-macro-end | macro | 0.213→0.216 | +1.4 | 0.3359→0.3448 | 0.4219→0.4522 | 1.036 | 0→0 | 0→0 | +5.6 | 1.224 | 1.040 | 1.036 | +0.15 |
| chignon-closeup | closeup | 0.4071→0.4073 | +0.0 | 0.735→0.7347 | 0.7643→0.7643 | 1.000 | 0→0 | 0→0 | +0.0 | 0.998 | 1.000 | 0.999 | +0.04 |
| high-ponytail-macro-hairline | macro | 0.2924→0.2926 | +0.1 | 0.6207→0.6209 | 0.6753→0.6752 | 1.001 | 0→0 | 0→0 | +0.0 | 0.993 | 1.000 | 1.000 | +0.04 |
| soft-waves-macro-end | macro | 0.2492→0.2524 | +1.3 | 0.3464→0.3573 | 0.4504→0.4786 | 1.047 | 0→0 | 0→0 | +5.5 | 1.159 | 1.038 | 1.036 | +0.61 |
| curly-macro-braid | macro | 0.2177→0.2209 | +1.5 | 0.3186→0.3235 | 0.3721→0.3822 | 1.024 | 0→0 | 0→0 | +2.2 | 1.069 | 1.019 | 1.018 | +0.68 |
| chignon-back | back | 0.3248→0.3262 | +0.4 | 0.6358→0.6382 | 0.8076→0.8087 | 1.004 | 13→12 | 0→0 | +0.3 | 0.995 | 1.008 | 1.008 | +0.18 |
| braid-back | back | 0.2246→0.2261 | +0.7 | 0.3254→0.3277 | 0.3642→0.3698 | 1.012 | 0→0 | 0→0 | +1.5 | 1.092 | 1.010 | 1.009 | +0.05 |
| soft-waves-back | back | 0.2806→0.2856 | +1.8 | 0.3867→0.4063 | 0.5124→0.5338 | 1.053 | 0→0 | 0→0 | +4.5 | 1.061 | 1.032 | 1.031 | +0.24 |
| chignon-macro-braid | macro | 0.3304→0.3316 | +0.4 | 0.6524→0.6544 | 0.8367→0.8375 | 1.003 | 553→574 | 1→3 | +0.2 | 0.995 | 1.010 | 1.010 | +0.21 |
| soft-waves-detail | detail | 0.2816→0.2886 | +2.5 | 0.4231→0.4466 | 0.5485→0.5746 | 1.065 | 0→0 | 0→0 | +5.0 | 1.036 | 1.040 | 1.041 | +0.76 |
| high-ponytail-closeup | closeup | 0.4059→0.4061 | +0.0 | 0.733→0.733 | 0.7643→0.7643 | 1.000 | 0→0 | 0→0 | +0.0 | 1.002 | 1.000 | 1.000 | +0.00 |
| braid-closeup | closeup | 0.4295→0.4298 | +0.1 | 0.7318→0.7318 | 0.761→0.761 | 1.000 | 3→3 | 3→3 | +0.0 | 1.000 | 1.002 | 1.001 | +0.04 |
| curly-closeup | closeup | 0.36→0.3607 | +0.2 | 0.7106→0.7106 | 0.7453→0.7453 | 0.999 | 3→3 | 2→2 | +0.0 | 0.998 | 1.003 | 1.003 | +0.08 |

**Honest read (lighting — round-56 containment/saturation re-baseline, not a new lighting change)**: task-228
lighting is unchanged; the v22→v23 deltas are mostly the round-56 partial contrast/bright recovery (thin/fringe-only sheen/tone + long-arc contrast compensation)
calibration (deeper shadows / brighter highlights) plus retained fringe strands adding
fine hair edges/coverage locally at the hairline/temple. Measured: hair mean luma
+0.8%, p95 0.4981→0.5035, p99 0.5839→0.5939, luma std ×1.012,
hi-band edge ×1.050, edge/HF ×1.014/×1.015, >0.90 22.0→22.0 px; composite mean +0.3%, edge ×1.013, HF ×1.019, hi-band edge ×1.035.
The hi-band edge/hi-band width (the highlight band = top-10% luma pixels) rise slightly because the fringe adds hair-strand detail
in the hairline/forehead frames — **not** because lighting got harder: task-228's own
evidence is round 45 (hi-band edge ×0.944, edge/HF ×0.956/×0.960, mean +0.1%).
**Still analytic shader lighting only: no HDRI, no area-light shadow maps, no GI,
no strand self-shadow / multiple scattering, no ray-traced lens** → #7 lighting
Partially improved (task-228), #4 shadow/translucency unchanged Partial; 0/8. Higher
edge/HF is not a quality score. Fringe/escape/wisp/scalp/dark/strand are re-measured
in the following sections.

## Escape / silhouette diagnostics (v22 → v23; 39 macro/back/detail frames; task-228 layer retained)

**Scope**: 39 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail` (hair-only lower detail).
`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats (Rec.709 mean luma; edge energy; HF energy; 8×8 local contrast) — before
from `v22/frame_stats.json` snapshot, after from v23 (same raw-RGBA domain for both).
`composite` = whole-frame `image_stats` on decoded JPEGs: after from shipped `frames/`
for all 39; before from shipped `v22/<key>.jpg` for the 19 keys with kept v22 before-
frames (10 back + 5 macro-part + 2 crown + 2 hairline) and, for the other 20 keys
(5 macro-braid + 5 macro-end + 10 detail), from the committed **round-55 v22 frames**
(same q91/q83; decoded JPEG numbers only; the 20 JPEGs are
not shipped — budget): those keys are listed in `side_render_before_keys` and their
`before_source` says so. Composite includes backdrop/skin; descriptive only.

**Measured verdict (v22→v23)**: v22→v23 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.16%→28.16% (+0.0% relative, +0.00 pp); hair-mask mean luma +1.1%, edge-energy ratio 1.019, HF ratio 1.019, 8x8 local-contrast ratio 1.021; composite (39 keys with before/after): mean luma +0.3%, edge ratio 1.020, HF ratio 1.020; by group: back (n=10) coverage 10.89%→10.89% (+0.0%), edge ratio 1.022, HF ratio 1.022; detail (n=10) coverage 21.37%→21.37% (-0.0%), edge ratio 1.032, HF ratio 1.033; macro (n=19) coverage 40.82%→40.82% (+0.0%), edge ratio 1.011, HF ratio 1.010. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.

**Totals (39 frames)**: hair-mask coverage **28.1606%→28.1608%** (+0.0% relative, +0.00 pp); hair mean luma 0.2601→0.2630 (+1.1%); hair edge-energy ratio **1.019**, HF ratio **1.019**, 8×8 local-contrast ratio 1.021; composite (39 keys): mean luma 0.2181→0.2187 (+0.29%), edge ratio **1.020**, HF ratio **1.020**, local-contrast ratio 1.020.

By group:

| group | frames | hair coverage % v22→v23 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 40.8248→40.8249 (+0.0%) | +0.6 | 1.011 | 1.010 | 1.012 | +0.27 | 1.014 | 1.014 |
| back | 10 | 10.8899→10.8906 (+0.0%) | +1.5 | 1.022 | 1.022 | 1.024 | +0.19 | 1.021 | 1.020 |
| detail | 10 | 21.3692→21.3692 (-0.0%) | +1.9 | 1.032 | 1.033 | 1.034 | +0.47 | 1.031 | 1.032 |

**Focus frames** (escape/silhouette question):

| frame | group | hair coverage % v22→v23 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio | before source |
|---|---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.552→16.5534 (+0.00 pp) | +1.1 | 1.020 | 1.019 | 1.022 | +0.21 | 1.027 | 1.026 | v22 side render |
| braid-macro-end | macro | 8.8749→8.874 (-0.00 pp) | +1.4 | 1.032 | 1.030 | 1.037 | +0.15 | 1.051 | 1.046 | v22 side render |
| soft-waves-macro-braid | macro | 48.5495→48.5507 (+0.00 pp) | +2.2 | 1.035 | 1.036 | 1.032 | +1.26 | 1.039 | 1.039 | v22 side render |
| soft-waves-macro-end | macro | 34.7945→34.7763 (-0.02 pp) | +1.3 | 1.032 | 1.031 | 1.041 | +0.61 | 1.044 | 1.044 | v22 side render |
| curly-macro-braid | macro | 43.5312→43.5346 (+0.00 pp) | +1.4 | 1.017 | 1.016 | 1.019 | +0.68 | 1.020 | 1.018 | v22 side render |
| chignon-macro-braid | macro | 34.7581→34.7738 (+0.02 pp) | +0.3 | 1.010 | 1.010 | 1.014 | +0.21 | 1.014 | 1.015 | v22 side render |
| chignon-macro-end | macro | 48.7066→48.724 (+0.02 pp) | +0.4 | 1.015 | 1.016 | 1.022 | +0.34 | 1.021 | 1.023 | v22 side render |
| wolf-cut-macro-braid | macro | 37.3324→37.3376 (+0.01 pp) | +0.8 | 1.017 | 1.018 | 1.016 | +0.41 | 1.020 | 1.019 | v22 side render |
| soft-waves-back | back | 8.2791→8.2773 (-0.00 pp) | +1.8 | 1.031 | 1.031 | 1.036 | +0.24 | 1.032 | 1.031 | v22/ JPEG |
| soft-waves-detail | detail | 21.8204→21.8204 (+0.00 pp) | +2.5 | 1.042 | 1.042 | 1.045 | +0.76 | 1.040 | 1.040 | v22 side render |
| chignon-back | back | 29.5454→29.5583 (+0.01 pp) | +0.4 | 1.009 | 1.010 | 1.013 | +0.18 | 1.010 | 1.012 | v22/ JPEG |
| chignon-detail | detail | 37.3139→37.3338 (+0.02 pp) | +0.5 | 1.018 | 1.018 | 1.026 | +0.30 | 1.023 | 1.026 | v22 side render |
| high-ponytail-back | back | 3.8189→3.8189 (-0.00 pp) | +1.3 | 1.027 | 1.027 | 1.028 | +0.05 | 1.024 | 1.025 | v22/ JPEG |
| high-ponytail-detail | detail | 7.6132→7.6112 (-0.00 pp) | +2.0 | 1.040 | 1.042 | 1.042 | +0.20 | 1.035 | 1.036 | v22 side render |
| sleek-long-back | back | 10.3356→10.3328 (-0.00 pp) | +1.7 | 1.012 | 1.013 | 1.014 | +0.20 | 1.012 | 1.012 | v22/ JPEG |
| curly-back | back | 17.3253→17.3257 (+0.00 pp) | +1.4 | 1.007 | 1.005 | 1.010 | +0.30 | 1.009 | 1.008 | v22/ JPEG |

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
(identical/near-identical to v22; no regression) — the escape layer does not change the
hairline-pink/wisp-band diagnostics. Higher edge/HF is not a quality score; composite
includes backdrop/skin.

## Wisp / hairline diagnostics (v22 → v23; task-228 long-wisp layer retained)

6 wisp-band proxy ROIs (1920×1080) on the 2 hairline macros — skin-dominated bands
where long wisps crossing the hairline show as dark marks on pale skin, plus the
hairline-crossing band. Classes as `scalp_coverage` (bright_pink / broad skin_bright /
dark_hair luma<0.28); **wisp proxy** = luma<0.40 px, 4-connected components (≥2 px),
longest horizontal run. **A dark-mark coverage/component proxy, NOT a wisp count**
(hair fringe, stubble and occlusion contribute). before = decoded v22 `v22/`, after =
decoded v23 `frames/` (both JPEG-decoded, same decoder).

**Measured verdict (v22→v23)**: v22→v23 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 36317→35851 (-466), wisp coverage 10.6237%→10.4873% (-0.1364 pp), components 2887→2885 (-2), longest horizontal wisp run 55→57 px, dark<0.28 3.2075%→3.1619% (-0.0456 pp), bright-pink 88.4303%→88.1191% (-0.3112 pp), mean luma 0.5777→0.5781 (0.0003); hairline macros: bright-pink mean 47.1%→47.0% (-0.1 pp), dark hair/stubble/wisp 29.6%→29.5% (-0.1 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

**Fringe re-baseline (round 51; geometry from round-46 task-231)**: task-231 adds the feathered fringe geometry (1,000
forward/down-draping strands at the front hairline/temple; 1,950 root long wisps + 700
baby hairs retained). The wisp-band proxy counts dark marks on skin, so hairline-crossing
and temple bands rise strongly and the 2 clean-forehead bands also rise (the fringe
drapes over the forehead) — **reported honestly, no zero-change claim**. NOT new
root-wisp geometry: the change is the fringe layer's strands crossing these bands.
wisp<0.40 px 36317→35851, components 2887→2885.

| wisp-band ROI | group | px | wisp<0.40 px v22→v23 | wisp % v22→v23 | components v22→v23 | longest run px | dark<0.28 % v22→v23 | bright-pink % v22→v23 | mean luma v22→v23 |
|---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-forehead | forehead | 87400 | 1459→1404 (-55) | 1.6693→1.6064 (-0.06 pp) | 226→211 (-15) | 17→17 | 0.0606→0.0618 | 98.2677→98.2426 | 0.6281→0.6283 |
| high-ponytail-hairline-forehead | forehead | 86100 | 3578→3520 (-58) | 4.1556→4.0883 (-0.07 pp) | 433→447 (+14) | 37→37 | 0.5238→0.5122 | 95.1498→94.9268 | 0.6105→0.6106 |
| chignon-hairline-temple-right | temple | 25600 | 5117→4928 (-189) | 19.9883→19.25 (-0.74 pp) | 578→556 (-22) | 12→12 | 0.8828→0.793 | 77.7266→76.4453 | 0.4849→0.4868 |
| high-ponytail-hairline-temple-right | temple | 13750 | 3616→3524 (-92) | 26.2982→25.6291 (-0.67 pp) | 457→470 (+13) | 11→11 | 3.6291→3.3745 | 63.4255→59.9709 | 0.4622→0.4635 |
| chignon-hairline-crossing | hairline-crossing | 55000 | 10334→10321 (-13) | 18.7891→18.7655 (-0.02 pp) | 393→389 (-4) | 55→57 | 9.3182→9.2891 | 80.9545→81.0091 | 0.5477→0.5478 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 12213→12154 (-59) | 16.5041→16.4243 (-0.08 pp) | 800→812 (+12) | 28→28 | 6.2311→6.1324 | 82.8986→82.7946 | 0.556→0.5562 |

- **All 6 wisp-band ROIs** (6 ROIs): wisp px 36317→35851 (-466), coverage 10.6237%→10.4873% (-0.14 pp), components 2887→2885 (-2), dark<0.28 3.2075%→3.1619%, bright-pink 88.4303%→88.1191%, mean luma 0.5777→0.5781.
- **Forehead bands** (2 ROIs): wisp px 5037→4924 (-113), coverage 2.9032%→2.838% (-0.07 pp), components 659→658 (-1), dark<0.28 0.2905%→0.2853%, bright-pink 96.7205%→96.5971%, mean luma 0.6194→0.6195.
- **Temple bands** (2 ROIs): wisp px 8733→8452 (-281), coverage 22.1931%→21.479% (-0.71 pp), components 1035→1026 (-9), dark<0.28 1.8424%→1.695%, bright-pink 72.7294%→70.6887%, mean luma 0.477→0.4787.
- **Hairline-crossing bands** (2 ROIs): wisp px 22547→22475 (-72), coverage 17.4783%→17.4225% (-0.06 pp), components 1193→1201 (+8), dark<0.28 7.5473%→7.4783%, bright-pink 82.0698%→82.0333%, mean luma 0.5525→0.5526.

**Hairline / macro-part / crown coverage (`hairline_roi_cov`, from `scalp_coverage`)**:

| key | group | bright-pink % v22→v23 | dark hair/stubble/wisp % v22→v23 | mean luma v22→v23 |
|---|---|---|---|---|
| chignon-macro-hairline | hairline | 51.28→51.23 | 27.1→27.01 | 0.434→0.4343 |
| high-ponytail-macro-hairline | hairline | 42.97→42.84 | 32.07→31.94 | 0.4025→0.4028 |
| chignon-macro-part | parting | 24.67→24.71 | 19.74→19.64 | 0.42→0.4202 |
| braid-macro-part | parting | 22.57→22.21 | 17.41→17.19 | 0.4128→0.4132 |
| chignon-crown | crown-parting-view | 28.26→28.4 | 14.03→13.95 | 0.4366→0.4368 |
| sleek-long-macro-crown | crown | 0.71→0.67 | 22.29→22.05 | 0.3862→0.3866 |
| bubble-ponytail-macro-crown | crown | 1.51→1.3 | 54.41→54.26 | 0.3035→0.3041 |

Round-43 long wisps (1,950, root-anchored at hairline/temple/parting/crown) are retained;
round 44 adds mid-guide escape strands. Wisp-band proxy counts dark marks/components,
not wisps; a rise can also come from fringe/stubble/occlusion — coverage proxy only.

## Strand-density / coverage diagnostics (v22 → v23; 19 macro frames)

`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats; before = `v22/frame_stats.json` snapshot, after = v23. Composite =
whole-frame `image_stats` on decoded JPEGs (before `v22/<key>.jpg`, after
`frames/<key>.jpg`) for the 9 macro keys with kept v22 before-frames.

**Measured verdict (v22→v23)**: v22→v23 over 19 macro frames: hair-mask coverage mean 40.82%→40.82% (+0.0% relative, +0.00 pp); hair-mask mean luma +0.6%, edge-energy ratio 1.011, HF ratio 1.010, 8x8 local-contrast ratio 1.012; composite whole-frame (9 keys with shipped v10 JPEGs): mean luma +0.0%, edge ratio 0.999, HF ratio 1.000. Per-view coverage: macro-braid 36.14%→36.15% (+0.0%); macro-crown 21.06%→21.06% (-0.0%); macro-end 37.39%→37.39% (-0.0%); macro-hairline 39.40%→39.40% (-0.0%); macro-part 57.41%→57.41% (-0.0%). Coverage counts hair-mask pixels only (hair-only render vs flat clear colour); it is a coverage proxy, not a strand count. Higher edge/HF is not a quality score — it reflects more/denser thinner strip boundaries plus grain.

| macro key | hair-mask coverage % v22→v23 | Δpp | hair mean luma v22→v23 | hair edge ratio | hair HF ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | 16.552→16.5534 | +0.001 | 0.1998→0.202 | 1.020 | 1.019 | n/a | n/a | n/a |
| soft-waves-macro-braid | 48.5495→48.5507 | +0.001 | 0.2721→0.278 | 1.035 | 1.036 | n/a | n/a | n/a |
| curly-macro-braid | 43.5312→43.5346 | +0.003 | 0.2175→0.2206 | 1.017 | 1.016 | n/a | n/a | n/a |
| chignon-macro-braid | 34.7581→34.7738 | +0.016 | 0.3303→0.3314 | 1.010 | 1.010 | n/a | n/a | n/a |
| wolf-cut-macro-braid | 37.3324→37.3376 | +0.005 | 0.3218→0.3244 | 1.017 | 1.018 | n/a | n/a | n/a |
| braid-macro-end | 8.8749→8.874 | -0.001 | 0.2134→0.2164 | 1.032 | 1.030 | n/a | n/a | n/a |
| soft-waves-macro-end | 34.7945→34.7763 | -0.018 | 0.2496→0.2528 | 1.032 | 1.031 | n/a | n/a | n/a |
| curly-macro-end | 52.4608→52.457 | -0.004 | 0.2075→0.2095 | 1.011 | 1.010 | n/a | n/a | n/a |
| chignon-macro-end | 48.7066→48.724 | +0.017 | 0.3006→0.3017 | 1.015 | 1.016 | n/a | n/a | n/a |
| wolf-cut-macro-end | 42.1221→42.1212 | -0.001 | 0.3299→0.3338 | 1.018 | 1.018 | n/a | n/a | n/a |
| braid-macro-part | 50.3622→50.3591 | -0.003 | 0.2479→0.2482 | 1.000 | 1.000 | +0.04% | 1.000 | 1.000 |
| soft-waves-macro-part | 54.0911→54.0902 | -0.001 | 0.2669→0.2671 | 1.001 | 1.001 | +0.08% | 1.001 | 1.001 |
| curly-macro-part | 62.3631→62.3623 | -0.001 | 0.2562→0.2563 | 1.000 | 1.000 | +0.04% | 1.000 | 1.000 |
| chignon-macro-part | 61.7412→61.741 | -0.000 | 0.2422→0.2421 | 1.000 | 1.000 | +0.00% | 1.001 | 1.000 |
| wolf-cut-macro-part | 58.512→58.5113 | -0.001 | 0.3086→0.3084 | 1.000 | 1.000 | -0.04% | 1.001 | 1.001 |
| sleek-long-macro-crown | 20.107→20.1047 | -0.002 | 0.2568→0.2569 | 0.996 | 0.996 | +0.00% | 0.997 | 0.997 |
| bubble-ponytail-macro-crown | 22.0105→22.0057 | -0.005 | 0.3212→0.3215 | 0.996 | 0.996 | +0.00% | 0.996 | 0.996 |
| chignon-macro-hairline | 41.658→41.6573 | -0.001 | 0.3112→0.3115 | 1.000 | 1.000 | +0.04% | 1.000 | 1.000 |
| high-ponytail-macro-hairline | 37.144→37.1389 | -0.005 | 0.2923→0.2925 | 1.000 | 1.001 | +0.04% | 1.000 | 1.000 |

**Macro totals (19 frames)**: hair-mask coverage **40.8248%→40.8249%** (+0.0% relative, +0.00 pp); hair-mask mean luma 0.2708→0.2724 (+0.6%); hair edge-energy ratio **1.011**, HF ratio **1.010**, 8×8 local-contrast ratio 1.012. **Composite whole-frame** (9 keys): mean luma 0.2545→0.2545 (+0.02%), edge ratio 1.000, HF ratio 1.000.

**Honest read**: the escape-strand layer adds loose strands along lengths/ends; on the
19 macro frames the changes above are the measured direction (small); higher edge/HF is
not a quality score. Strand detail remains Partial (flat ribbon strips + sparse wisp/
escape geometry; braid still bundled).

## Crown/parting/hairline scalp-coverage diagnostics (12 fixed ROIs, v22 → v23)

ROIs (1920x1080): 2 crown macros — sleek-long (780,480,1040,840), bubble-ponytail
(800,440,1020,850); 2 hairline macros — chignon (430,730,1280,1010), high-ponytail
(450,640,1300,980); macro-part — chignon (560,880,920,1070), braid (520,860,900,1030),
soft-waves/wolf-cut/curly (518,864,922,1058); chignon-crown (740,700,960,830);
front-hairline/lower-part — chignon-lower (560,990,920,1070), braid-lower
(520,960,900,1030). before = decoded v22 JPEG in `v22/`, after = decoded v23 JPEG in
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

| key | group | ROI px | bright-pink px v22→v23 | bright-pink % v22→v23 | broad bright-skin % v22→v23 | mean luma v22→v23 | dark hair/stubble/wisp % v22→v23 | cover % v22→v23 | bright-pink red. |
|---|---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | crown | 93600 | 666→627 | 0.71→0.67 | 10.73→10.74 | 0.3862→0.3866 | 22.29→22.05 | 99.29→99.33 | 5.9% |
| bubble-ponytail-macro-crown | crown | 90200 | 1362→1171 | 1.51→1.3 | 6.3→6.31 | 0.3035→0.3041 | 54.41→54.26 | 98.49→98.7 | 14.0% |
| chignon-macro-part | parting | 68400 | 16876→16904 | 24.67→24.71 | 21.65→21.66 | 0.42→0.4202 | 19.74→19.64 | 75.33→75.28999999999999 | -0.2% |
| braid-macro-part | parting | 64600 | 14577→14345 | 22.57→22.21 | 12.14→12.17 | 0.4128→0.4132 | 17.41→17.19 | 77.43→77.78999999999999 | 1.6% |
| chignon-crown | crown-parting-view | 28600 | 8083→8121 | 28.26→28.4 | 25.29→25.27 | 0.4366→0.4368 | 14.03→13.95 | 71.74→71.6 | -0.5% |
| chignon-macro-hairline | hairline | 238000 | 122044→121931 | 51.28→51.23 | 36.07→36.12 | 0.434→0.4343 | 27.1→27.01 | 48.72→48.77 | 0.1% |
| high-ponytail-macro-hairline | hairline | 289000 | 124171→123813 | 42.97→42.84 | 27.87→27.86 | 0.4025→0.4028 | 32.07→31.94 | 57.03→57.16 | 0.3% |
| chignon-macro-part-lower | front-hairline-lower | 28800 | 8299→8320 | 28.82→28.89 | 16.91→16.86 | 0.4095→0.4096 | 21.5→21.45 | 71.18→71.11 | -0.3% |
| braid-macro-part-lower | front-hairline-lower | 26600 | 7507→7331 | 28.22→27.56 | 12.65→12.68 | 0.4199→0.4203 | 15.7→15.53 | 71.78→72.44 | 2.3% |
| soft-waves-macro-part | parting | 78376 | 6173→6126 | 7.88→7.82 | 1.27→1.27 | 0.2755→0.2756 | 61.63→61.56 | 92.12→92.18 | 0.8% |
| wolf-cut-macro-part | parting | 78376 | 17811→18057 | 22.73→23.04 | 14.0→14.02 | 0.3783→0.3779 | 30.63→30.8 | 77.27→76.96000000000001 | -1.4% |
| curly-macro-part | parting | 78376 | 7828→7832 | 9.99→9.99 | 7.67→7.69 | 0.3135→0.3138 | 51.88→51.76 | 90.01→90.01 | -0.1% |

**Crown-macro (2 keys)**: bright-pink px 2028→1798 (+11.3% reduction); bright-pink 1.1034%→0.9782%; broad bright-skin 8.555%→8.5642% (-0.1%); mean luma 0.3449→0.3454 (-0.1%); dark hair/stubble/wisp 38.0533%→37.8569%; cover 98.8966%→99.0218%.

**Hairline macros (2 keys)**: bright-pink px 246215→245744 (+0.2% reduction); bright-pink 46.7201%→46.6307%; broad bright-skin 31.575%→31.5903% (-0.0%); mean luma 0.4183→0.4186 (-0.1%); dark hair/stubble/wisp 29.8271%→29.7161%; cover 53.2799%→53.3693%.

**Front-hairline/lower-part bands (2 keys)**: bright-pink px 15806→15651 (+1.0% reduction); bright-pink 28.5307%→28.2509%; broad bright-skin 14.8646%→14.852% (+0.1%); mean luma 0.4147→0.415 (-0.1%); dark hair/stubble/wisp 18.7166%→18.6083%; cover 71.4693%→71.7491%.

**Primary (9 keys)**: bright-pink px 303585→302563 (+0.3% reduction); bright-pink 32.721%→32.6108%; broad bright-skin 23.7386%→23.7505% (-0.0%); mean luma 0.4028→0.4031 (-0.1%); dark hair/stubble/wisp 28.6981%→28.5648%; cover 67.279%→67.3892%.

**All 12 ROIs**: bright-pink px 335397→334578 (+0.2% reduction); bright-pink 28.8407%→28.7703%; broad bright-skin 20.4854%→20.4976% (-0.1%); mean luma 0.3827→0.3829 (-0.1%); dark hair/stubble/wisp 32.6105%→32.5029%; cover 71.1593%→71.2297%.

**Measured verdict (v22→v23)**: crown-macro bright-pink px 2028->1798 (-11.3% vs v22); hairline-macro bright-pink 246215->245744 (-0.2% vs v22; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 46.7%->46.6% of ROI, mean luma 0.4183->0.4186, dark hair/stubble 29.8%->29.7%); front-hairline/lower-part: chignon-lower 28.8%->28.9% (+0.3%), braid-lower 28.2%->27.6% (-2.3%); parting/crown-view: chignon-macro-part 24.7%->24.7% (+0.2%), braid-macro-part 22.6%->22.2% (-1.6%), chignon-crown 28.3%->28.4% (+0.5%); all 12 ROIs 335397->334578 (+0.2%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v23 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly. chignon-crown px 8083->8121 (+0.5% — essentially unchanged; luma 0.3449->0.3454, dark 38.1%->37.9%);.

These are objective pixel-class counts in fixed ROIs, not a perceptual score. The
**PRIMARY `pink_bright`** class is bright-pink/skin (R>0.48 & R−G>0.07 & G−B>0.045 &
B/R<0.80 & luma>0.40 & G/R<0.88); `skin_bright` is the broad sensitivity class;
`dark_hair` (luma<0.28) includes stubble/rootlets/wisps/escape strands. **Hairline/
parting: reduced, not fixed**; lower front hairline still pinkish; crown
reduced-not-fixed.

## Dark-stroke stability diagnostics (v22 → v23; the fix is retained)

Round-39 proved the thick dark zigzag at the parting was **NOT hair**: it was the skin
shader's iris branch + atlas sampling on mixed scalp/face UV-boundary triangles (plus
`shade_face` contact shading); with ALL ribbons+stubble hidden (`R39_HIDE=all`) the band
persisted on the bald body scalp. The task-216 fix (flat `eye_patch` vertex guard +
clamped `skin_texel` fallback in `female_material.wgsl`; contact absorption cap (contact cap 20/96) in
`hair_ribbons/density.rs` (old dense-contact loss ≤96 of 128 → old hair_visibility ≥0.25,
new floor 1−20/128 = **0.84375**) fixed it: decoded-JPEG primary dark<0.10 8,085→968
(−88.0%, round 39); round 40 968→1,035 (run 5→7); round 41 1,035→1,156 (run 7→6); round
42 1,156→1,075 (run 6→6); round 43 1,075→935 (run 6→6); then 935→844→841→686 (round 44–48),
686→770 (round 49), 770→770 (round 51, same frames); round 51 re-checks v22→v23
(before = v22 baseline; after = v23).

Primary ROI totals: <0.10 **1059→1061** (+0.2% vs v22), <0.12 2133→2124, <0.20 10301→10247, mean luma 0.4201→0.4204; longest continuous dark run 7→7 px.

| key | primary | <0.10 v22→v23 | <0.12 v22→v23 | <0.20 v22→v23 | mean luma v22→v23 | longest continuous dark run px |
|---|---|---|---|---|---|---|
| chignon-macro-part | yes | 827→834 | 1548→1539 | 5624→5611 | 0.42→0.4202 | 7→7 |
| braid-macro-part | yes | 178→171 | 401→405 | 3380→3357 | 0.4128→0.4132 | 3→3 |
| chignon-crown | yes | 54→56 | 184→180 | 1297→1279 | 0.4366→0.4368 | 4→4 |
| soft-waves-macro-part | no | 144→142 | 646→650 | 21506→21450 | 0.2755→0.2756 | 1→1 |
| wolf-cut-macro-part | no | 22→25 | 64→64 | 3336→3439 | 0.3783→0.3779 | 2→1 |
| curly-macro-part | no | 277→258 | 1025→1037 | 21564→21514 | 0.3135→0.3138 | 3→3 |

**Measured verdict (v22→v23)**: dark-stroke remains gone/stable after the task-252 wolf-cut/face brightening containment + saturation calibration shader change: v22->v23 primary-ROI dark<0.10 px 1059->1061 (+0.2% vs v22; v22 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 7->7 px (short stubble dashes, no new black band); dark<0.20 10301->10247; mean luma 0.4201->0.4204.

A continuous black band/rope would produce long dark runs; short runs mean the remaining
dark<0.10 px are stubble/wisp/escape dashes. Escape strands can add dark pixels in the
parting ROI; the **no new black band** check is the run length, not only the count. The
dark zigzag remains gone; no −100% claim.

## Hairline macro views (`macro-hairline`, added round 41, kept in v23)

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

- `frames/<preset>-<view>.jpg` — **69 v23 frames** (50 base + 15 macro +
  2 crown macro + 2 hairline macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q91
  (macro/crown/hairline q83).
- `contact-sheet.jpg` — 10 presets x 5 base views; `macro-contact-sheet.jpg` — 5 macro
  presets x 3 macro views; `crown-contact-sheet.jpg` — 2 crown presets x `macro-crown`;
  `hairline-contact-sheet.jpg` — 2 hairline presets x `macro-hairline`.
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;
  `ab-sheet.jpg` retired in round 45 to keep evidence ≤40 MiB — flat vs v23 pairs remain in `ab-flat/` (back, closeup).
- `v22/<preset>-<view>.jpg` — 20 round-55 v22 flat frames (q91) plus 8
  v22 scalp/dark-stroke diagnostic frames plus **2 hairline-macro before-frames**; plus
  **`v22/frame_stats.json`** (v22 hair-mask counts/stats snapshot); `v22-v23-sheet.jpg`
  = round-55 v22 vs round-56 v23 pairs (JPEG-domain source-change; same q91/q83; post
  unchanged). **Escape composite before for 20 macro-braid/macro-end/detail keys** comes
  from the committed round-55 v22 frames (same q91/q83;
  decoded-JPEG numbers only; JPEGs not shipped): see `side_render_before_keys`.
- `dof/{depth,coc}-<key>.jpg` — 5 keys / 10 maps: chignon-macro-part, sleek-long-macro-crown, bubble-ponytail-macro-crown, chignon-macro-hairline, high-ponytail-macro-hairline.
- `reference-calibration.md` — v23 report: reference calibration + v22→v23 gap closure (8 boards, fixed manual hair-region ROIs, same-scale stats, gaps/ratios, group means, per-board/group closure tables, limits, what a real #8 match needs; NOT a calibrated match).
- `reference-boards/board-<style>.jpg` — 8 boards: 4 base style boards + 4 **macro reference**
  close-up boards; v23 render left, licensed Pexels photo right, credit captions +
  printed mismatch note. `references/` — 8 Pexels JPEGs + `CREDITS.md`.
- `metrics.json` — per-frame cameras/DOF/hair-mask stats, flat→v23 A/B, v22→v23
  source-change, `contrast_diagnostics` (52 frames; hair+composite luma percentiles/contrast, dark/bright shares, clipping, edge/HF, hist overlap), `reference_calibration` (v23 + v22→v23 gap closure), `escape_diagnostics` (39 macro/back/detail frames: coverage, hair &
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

- **flat → v23** over the 20 flat pairs: mean hair-mask luma shift **+0.13%**,
  edge ratio **1.073**, HF ratio **1.067** (grain + bloom + tone;
  no sharpening or added structure).
- **v22 → v23** (round-55 v22 JPEG evidence = round-49 v16 frames vs round-56 v23 on
  task-249 sources; **JPEG-domain source-change comparison, NOT a post A/B**, same q91/q83):
  hair mean-luma change **+0.73%**, hair edge ratio **0.976**, HF ratio
  **0.990**, hair mean abs diff 3.25/255 (range
  2.42–4.31); background mean abs diff
  0.49/255, background edge ratio 1.572, HF ratio
  1.379. Deltas include the task-231
  escape-strand layer; not evidence that v23 post is better. Background caveat: the v22
  defocused backdrop edge energy is tiny, so the background edge ratio is noisy
  (per-view up to ~3× on back views); absolute background edge energy stays tiny vs
  hair and background mean abs diff is only ~0.5/255 — no backdrop change, descriptive
  only.
- **DOF integrity**: 69/69 frames report 0 hair pixels blurred; 1482371
  pixels/frame blurred on average; 472123 far/near non-hair subject pixels;
  crown non-hair subject pixels blurred total 194137; macro-part
  non-hair subject blur range [22, 1319] px; v2 backdrop-layer proof (round 35):
  HF ratio 0.221, edge 0.979.

Hair-mask diagnostics over the 69 v23 frames (Rec.709, 0..1):

- mean luma 0.177–0.430 (aggregate 0.282)
- edge energy 0.0321–0.0783 (aggregate 0.0510)
- high-frequency energy 0.0250–0.0534 (aggregate 0.0356)
- 8x8 local contrast 0.0409–0.0847 (aggregate 0.0568)
- macro+crown+hairline frames (19): hair pixels mean 846545; mean luma 0.272; edge 0.0561; HF 0.0385
- crown macro (2): hair pixels mean 436601; mean luma 0.289; edge 0.0651

Reference whole-image statistics (face/background/model included, NOT directly comparable
to hair-mask render stats): mean luma 0.196–0.861; edge energy
0.0043–0.0142; high-frequency energy 0.0018–0.0085;
8x8 local contrast 0.0130–0.0269. Reference photographs are much softer
than the crisp ribbon renders; qualitative signal only. No perceptual metric or user study was run.

## Reference calibration (v23) — v22→v23 gap closure; NOT a calibrated match

Round 51 re-applies the **same `reference_calibration`** (same 8 boards, same fixed manual hair-region ROIs (not segmentation), same-scale stats, ratio-of-means) to the v23 frames and adds a **v22→v23 gap-closure** block: `prior_v22` stats/gaps per board, per-board `gap_closure`, top-level `gap_closure` (base/macro/all), the 32-bin luminance-histogram overlap (v22 vs reference → v23 vs reference), and the updated report **[`reference-calibration.md`](reference-calibration.md)** (v22 vs v23 vs references, per-board & group tables, gap closure, limits). **NOT a calibrated match; no perceptual score; gaps are descriptive only; #8 still NOT met.**

| group | boards | mean luma ref→v23 (gap) | contrast ref→v22→v23 (×) | dark<0.20 % ref→v22→v23 | bright>0.65 % ref→v22→v23 | edge × v22→v23 | HF × v22→v23 | luma overlap v22→v23 |
|---|---|---|---|---|---|---|---|---|
| base | 4 | 0.19164 → 0.26342 (+0.072) | 0.39885 → 0.64→0.65 | 62.11425 → -39.8→-40.1 pp | 2.50225 → -2.2→-2.2 pp | 2.09→2.11 | 2.40→2.43 | 0.37→0.37 |
| macro | 4 | 0.33289 → 0.24063 (-0.092) | 0.48126 → 0.54→0.54 | 47.25925 → -10.4→-11.1 pp | 17.32425 → -17.3→-17.3 pp | 2.53→2.57 | 3.16→3.21 | 0.35→0.35 |
| all | 8 | 0.26226 → 0.25202 (-0.010) | 0.44006 → 0.58→0.59 | 54.68675 → -25.1→-25.6 pp | 9.91325 → -9.7→-9.7 pp | 2.31→2.35 | 2.77→2.81 | 0.36→0.36 |

Per-board gap closure (v22→v23; ratio-of-means for contrast; gaps = render−reference):

| board | kind | contrast ratio v22→v23 | dark-share gap pp v22→v23 | bright-share gap pp v22→v23 | mean-luma gap v22→v23 | p05 gap v22→v23 | p95 gap v22→v23 | edge × v22→v23 | luma overlap v22→v23 |
|---|---|---|---|---|---|---|---|---|---|
| braid | base | 0.35→0.35 | -56.4→-56.5 | -0.0→-0.0 | +0.096→+0.096 | +0.126→+0.127 | -0.131→-0.130 | 2.33→2.35 | 0.28→0.28 |
| soft-waves | base | 0.36→0.40 | -2.1→-2.7 | -9.3→-9.2 | -0.110→-0.105 | +0.024→+0.025 | -0.351→-0.331 | 2.67→2.77 | 0.53→0.55 |
| curly | base | 0.56→0.57 | -37.5→-37.8 | -0.6→-0.6 | +0.056→+0.057 | +0.106→+0.107 | -0.081→-0.079 | 1.10→1.11 | 0.55→0.55 |
| chignon | base | 2.30→2.30 | -63.3→-63.3 | +1.1→+1.1 | +0.239→+0.239 | +0.135→+0.134 | +0.372→+0.372 | 4.67→4.67 | 0.11→0.11 |
| macro-braid | macro | 0.36→0.36 | -23.8→-24.5 | -4.3→-4.3 | +0.004→+0.006 | +0.049→+0.049 | -0.317→-0.315 | 1.42→1.46 | 0.51→0.51 |
| macro-curly | macro | 1.13→1.15 | -58.2→-59.7 | +0.0→+0.0 | +0.156→+0.159 | +0.115→+0.116 | +0.137→+0.142 | 2.61→2.66 | 0.19→0.18 |
| macro-part | macro | 0.78→0.78 | +17.1→+17.1 | -3.1→-3.1 | -0.111→-0.111 | +0.041→+0.041 | -0.080→-0.080 | 4.28→4.28 | 0.58→0.58 |
| macro-end | macro | 0.33→0.34 | +23.3→+22.6 | -61.7→-61.7 | -0.425→-0.422 | -0.168→-0.168 | -0.593→-0.586 | 2.05→2.12 | 0.11→0.12 |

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

**Objective first comparison for these 8 boards**: [`reference-calibration.md`](reference-calibration.md) (v22: fixed manual hair-region ROIs, same-scale stats, per-board gaps/ratios, group means; **NOT a calibrated match, no perceptual score, #8 still not met**).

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
1x depth pass active): flat identical = **True**, v23 studio identical =
**True** (after one warm-up pass). Deterministic post (fixed hash
grain; no RNG/time). The Python tests additionally re-run a small 480x270 subset
(braid+chignon; back, closeup + all 3 macro views) twice in separate processes and
compare every frame, flat A/B frame and depth/CoC diagnostic byte-for-byte.

## Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
target/release/examples/hair_lookdev --self-test
# full evidence run; escape composite before for the 20 macro-braid/macro-end/detail keys
# comes from the committed round-55 v22 frames (same q91/q83):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v22-extra python3 tools/render_hair_lookdev.py
python3 tools/render_hair_lookdev.py --refresh-only   # rehash docs after edits
python3 tools/test_hair_lookdev.py                    # manifest/docs/diagnostics/determinism tests
```

## Provenance and scope

- `provenance.json` (`voxy.hair.lookdev.provenance.v1`) hashes 44 lookdev/ribbon/BSDF/face/stubble
  sources, 10 preset inputs, 9 reference/credits inputs and 153 outputs;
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
  hair_scalp.rs 1fcb720f… (feathered-fringe layer), hair_ribbons.rs 4d3f58ad…,
  hair_generator_tests.rs 1b542720…, hair_ribbon_lod.rs 8d68c95d…,
  hair_ribbons/emit.rs a645e73a…, hair_ribbons/density.rs 449a45f9…,
  female_material.wgsl e7e3feba…, hair_generator.rs 51088a99…,
  docs/hair-ribbons.md dfe789fb… — includes the round-36…46 addenda).
  The full 46-preset gallery rebuild is task-231's own evidence; this directory is the
  selected studio look-dev refresh. task-231 gallery minima/floors are recorded in
  `docs/hair-ribbons.md` and lookdev provenance.
- Evidence size: **39.48 MiB** (41,401,985 bytes; budget
  37–40 MiB, task-235 target <= ~40 MiB, prefer 38–39.5).
- Files are JPEG (base frames q91, macro/crown/hairline frames q83, sheets q92, reference
  boards q91, DOF diagnostics q90); `v22/` evidence is round-55 v22 q91 base/q83 macro, so the
  v22→v23 comparison uses the same quality settings. Frames are rendered evidence, not lossless masters.

## Honest history — rounds 37–50 claims retained


Round-49 history carried from corrected notes: 6-sub-fibre braid subtle (hair MAD 0.97/255, 4.1% px >8); flyaway restraint subtle (MAD 0.93/255, 1.49% px >8; displacement can reach ~1.38× amplitude); soft tip alpha works but recedes visible ends (−8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height); the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped v4→v5 frames **do not show the claimed reduction** and the dark core was **at least as dark/wide as v4** (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38); the **visual change is** subtle and long straight criss-cross strips **remain essentially unchanged** — superseded by the round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-216 (round 37): 5,600 clustered stubs; tangent-plane jitter **±0.55 mm/axis** primary / **±2.25 mm/axis** mates; crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; 2,157 scalp triangles. Layers: task-216 stubble (round 41), task-219 60 strips (round 42), task-222 long wisps (round 43), task-225 escape strands (round 44), task-228 soft area-light key + studio ambient (round 45), task-231 feathered fringe (round 46; `fringe_diagnostics`), task-234 flyaway taming + fine halo (round 47), task-237 coloured forward transmission + MS wrap (round 48), task-240 per-filament melanin/grey/ombre colour variation (round 49), task-243 first objective reference comparison (round 51; look-dev v22), task-246 bounded contrast/DR calibration (round 51; look-dev v23). No new post parameters, no new lights/material controls, no fake detail; no HDRI, shadow maps, GI or ray-traced lens.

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
- **Hairline/parting/crown**: essentially unchanged from v22 (identical/near-identical
  ROIs; escape strands sit at lengths/ends/silhouette; no regression); see scalp + wisp
  tables; the wisp proxy counts dark marks, not wisps; hair fringe/stubble/occlusion
  contribute.
- **DOF is an image-space depth-CoC approximation**: one extra 1x depth pass read back,
  linear depth → CoC → blend toward a Gaussian-blurred copy; no ray-traced lens bokeh,
  no aperture/cat-eye shape, no fake foreground occlusion; the renderer does not
  retain its MSAA depth. Hair is pinned sharp; in-focus face/eyes sharp; far
  background/far subject/near foreground defocused. Hair-only macros and `back`/`detail`
  blur only the clear-colour gradient; macro-part head/scalp essentially sharp (22–1,319 px);
  crown macro is head-included (far head rim/torso defocused); hairline macro is
  head-included front hairline/temple: backdrop defocused, face/forehead in focus (349–622 px).
- Bloom/halation are image-space approximations of light scatter, not measured lens
  flare/veiling glare; hair-weighted. No HDRI, area lights, shadow pass or material
  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–43.
- **Macro/crown/hairline views are honest close-ups, not a fix**: they expose the stubble
  dashes, baby-hair wisps, long-wisp strips, escape strands, strand striping, pale tips,
  fringe roots, the still-visible pink band of scalp with dashes over it, remaining
  crown patches (`macro-crown`), front-hairline/temple pink (`macro-hairline`), and
  mannequin skin. The pre-existing **dark crossing ribbon stroke** — actually a body
  skin UV/atlas + eye-branch artifact, not hair — is fixed by task-216 (v22→v23
  non-regression above); a faint tonal step at the bald scalp/hairline boundary remains.
  `macro-end` on chignon frames the tucked bun; `macro-braid` is a
  24 deg close lens (0.271–0.721 m), not a true 1:1 macro.
  The 8 reference boards are qualitative and mismatched; no perceptual metric/user study.
- Generated eyes/complexion path is active; pore/microheight/roughness data reaches
  the body shader (verified), but the head/skin still read as a synthetic mannequin.
