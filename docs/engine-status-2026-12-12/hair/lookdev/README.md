# Hair studio look-dev v22 — surgical white-wisp follow-up (thin/fringe-only sheen/tone + long-arc contrast compensation); hairline-tone diagnostics, contrast/DR diagnostics, reference-gap closure; honest rubric (round 55)

> **Round 55 (v22) = surgical white-wisp follow-up in the hair shader** (thin/fringe-only sheen/tone treatment; contrast compensated on long arcs; shader-only; geometry/physics/controls/presets/light rig/post unchanged; task-255 grey-suppression + task-252 containment/saturation + task-249 highlight-rolloff hotfix + task-246 contrast/DR retained), rebuilt as 69 v22 frames on the frozen sources. **`hairline_tone_diagnostics`** re-baselined v21→v22 (white-wisp proxy = hair-mask/annulus px luma>0.50 & sat<0.25, strict 0.55/0.22; hairline ROI, fringe band, flyaway annulus, escape/silhouette rim, main core; main-body grey proxy; RLE recompute guard); **`contrast_diagnostics`** and **`reference_calibration`** re-baselined v21→v22 with gap closure (same 8 boards/ROIs, ratio-of-means, `prior_v21`); all prior diagnostics re-baselined v21→v22 with non-regression guards (dark ≤1.25× v21, run sane, hairline/parting/crown/lower, face, DOF, clip bounded ≤0.06% etc.). **Still 0/8 and NOT photorealistic; #8 still NOT met; #2/#3/#5 Partial; no perceptual score; descriptive proxies only.** Evidence: 69 v22 frames, 30 round-54 v21 before-frames in `v21/` (+ `v21/frame_stats.json`), `v21-v22-sheet.jpg` (same q91/q83; JPEG-domain source-change, not a post A/B), 20 flat A/B, 10 DOF maps (5 keys), 8 boards, 5 sheets, 44 sources / 153 outputs, 39.47 MiB. Rubric: [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader look-dev exercise, not a photoreal
> human-hair result; no calibrated photograph-reference validation has been performed and
> there is no perceptual score and no claim of photorealism. Round 55 (v22) keeps the
> round-36 post chain **unchanged** (portrait post + real-depth-CoC subject-aware DOF, hair
> pinned sharp) and rebuilds on the frozen **round-55 white-wisp follow-up** sources: a
> surgical thin/fringe-only sheen/tone treatment (the neutral sheen/fill + peak whitening
> on thin/fringe wisps was the dominant remaining white-wisp source after round 54) with
> contrast compensation on long arcs. Round-54 task-255 grey-strip suppression
> (thin/fringe/rootlet only) and all earlier layers are retained (task-252 containment/
> saturation, task-249 highlight-rolloff hotfix, task-246 contrast/DR, round-50 task-243
> reference calibration, round-49 task-240 per-filament colour variation, round-48
> task-237 coloured forward transmission + MS wrap, round-47 task-234 flyaway/halo,
> round-46 task-231 feathered fringe, round-45 task-228 area light, round-44 task-225
> escape, round-43 task-222 long wisps, round-42 task-219 60 strips, round-41 task-216
> stubble/root shadow).

## What is new in v22 (round 55) — surgical white-wisp follow-up (thin/fringe-only sheen/tone + long-arc contrast compensation); v21→v22 re-baselines

- **Shader-only change (round 55)**: surgical white-wisp follow-up in `hair_ribbons.wgsl` — thin/fringe-only sheen/tone treatment (targets the neutral sheen/fill + peak whitening on thin/fringe wisps that were the dominant remaining white-wisp source), contrast compensated on long arcs; geometry/physics/controls/presets/light rig/post unchanged; task-255 grey-suppression (thin/fringe/rootlet only) + task-252 containment/saturation + task-249 hotfix + task-246 contrast/DR retained. 69 frames rebuilt; 30 v21 before-frames in `v21/` + 30 committed round-54 v21 frames.
- **`hairline_tone_diagnostics` re-baselined v21→v22** (fixed v22 hair mask both sides; decoded JPEGs): white-wisp proxy in hairline_roi / fringe_band / halo_annulus / escape_rim / main_core, strict proxy, mean luma/sat/R−B, main-body grey proxy (low-sat share, sat std, hue, patchiness), RLE recompute guard; independent sips→BMP recompute in tests.
- **`contrast_diagnostics` and `reference_calibration` re-baselined v21→v22** (52 frames / 8 boards, fixed ROIs, ratio-of-means; `prior_v21` + `gap_closure`; `reference-calibration.md` updated): mean luma, p05/p50/p95/p99, contrast, dark<0.10/<0.20, bright>0.65, clip>0.90/>0.95, R/B, saturation, edge/HF, 32-bin luma-histogram overlap; contrast ratio all/base/macro, bright/dark gaps, sat ratio, R/B, edge, overlap.
- **All prior diagnostics re-baselined v21→v22** (hairline 12 ROI pink/luma/dark, fringe dark-hair, flyaway annulus, escape, strand, wisp, lighting, translucency, colour, face, wolf, dark-stroke, all-flat, DOF); non-regression guards: dark ≤1.25× v21 (primary ≤1,270; chignon ≤1,001; braid ≤200), run ≤12; clip ≤0.06% / >.95 ≤0.015% / lighting ≤500; hairline/parting/crown/lower; face px>8 ≤1.5%; wolf caps; DOF hair px = 0. **Rubric stays 0/8 and NOT photorealistic**; #8 still NOT met; #2/#3/#5 Partial — honest gains/regressions.
**Round-55 trade-off (honest, explicit; lead-directed guard relaxation, not silent):** the surgical thin/fringe-only sheen/tone + long-arc contrast compensation cuts the white-wisp proxy (hairline_roi 3.394→2.943% −13.3%, fringe_band 1.915→1.523% −20.5%, halo_annulus .880→.682% −22.5%, escape_rim 1.927→1.539% −20.1%, main_core 3.299→2.077% −37.0%) and restores wolf-cut (pink 20,514→17,811 −13.2%, below the pre-246 18,997 baseline; mean luma .4100→.3783 = +.0126 vs v18; skin 21.30→14.00%), with face max diff 82.0→42.1, clip 3,342→1,016 px (0.0042%) and pink-class shifts reduced (most keys −1..−4%; sleek +7.8%) — **but it gives back contrast/bright**: contrast ratio all .6009→.5820, base .6667→.6357, macro .5464→.5374; bright 3.459→3.083% (base .284%, macro .054%); mean luma −1.98%, dark<.20 29.49→30.48%; main-grey low-sat 22.12→20.62%, sat std .17863→.17455, hue 14.84°; saturation mean +0.37% (ratio .8851→.8805), R/B .9789→.9770; overlap .3624→.3571. **Explicitly relaxed guards: contrast all ≥.58 / base ≥.63 / macro ≥.535; bright base ≥.25% / macro ≥.04%; grey low-sat ≥20%.** Still far below the references; #8 NOT met; 0/8; the white-wisp cut and retention fight directly (glint recovery re-brightens the same mid-arc wisps) — this is a wisp-effective compromise, not a calibrated match.
- **Evidence**: 69 v22 frames, 30 round-54 v21 before-frames in `v21/` (+ `v21/frame_stats.json`), `v21-v22-sheet.jpg` (same q91/q83; JPEG-domain source-change; post unchanged), 20 flat A/B, 10 DOF maps (5 keys), 8 boards, 5 sheets, 44 sources / 153 outputs (budget ≤40 MiB; v21 was 39.81).

## What is new in v21 (round 54) — task-255 hairline/halo white-wisp fix (conservative partial); hairline-tone diagnostics (history)

- Round 54 added the task-255 grey-strip suppression (thin/fringe/rootlet only; 40/40 frames byte-identical after dead-var cleanup) and the new `hairline_tone_diagnostics`: white-wisp proxy hairline_roi 3.517→3.393% (−3.52%), fringe_band 2.108→1.914% (−9.2%), halo_annulus .908→.870% (−4.15%), escape_rim 1.977→1.906% (−3.58%), main_core 3.437→3.311%; main grey low-sat 23.16→22.12%, sat std .17592→.17863, hue 15.06→14.66°; contrast .38646→.38621 (−0.06%), mean −0.32%, bright 3.478→3.460%, clip 3,345→3,342 px = 0.0137%; gap all .6009 (base .6667, macro .5464), bright gap −9.68 pp, sat ratio .8851, R/B .9789, overlap .3612→.3624; dark primary 1,016, chignon 801, braid 160, run 6→7; hairline 246,206 (+0.30%), crown 2,036 (+5.93%), lower +5.07% (pink-class shifts); face max diff 39.57→82.0 (px>8 .067%/.412%); wolf pink 20,514, luma .4100, skin 21.3%; 39.81 MiB; 18,730 tests.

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

## Contrast / dynamic-range diagnostics (v21 → v22; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames; NEW round 51)

`contrast_diagnostics`: 52 frames (same set as colour/translucency; 18 focus keys). **Both sides decoded-JPEG pixels**: before = shipped `v21/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed round-53 v21 frames (same q91/q83; `side_render_before_keys`, `before_source`; not shipped); after = shipped `frames/` (v22). **FIXED v22 hair mask applied to BOTH decoded JPEGs**: **hair** = mask, **composite** = whole frame. Per band: mean luma, p05/p50/p95/p99, **contrast = p95−p05**, dark share (<0.10 / <0.20), bright share (>0.65), clipping >0.90/>0.95 px, R/B, saturation mean/std, edge energy, HF energy, and **32-bin luma-histogram overlap** before vs after (`luma_hist_overlap_32`). `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard.mask`; tests independently recompute contrast stats + histogram overlap from shipped `v21/` + `frames/` JPEGs (sips→BMP). **Descriptive only — NOT a perceptual score; higher contrast is not automatically better** (clipping / black crush / lost softness / banding must be judged with the dark/bright/clip counts and existing diagnostics); reference-gap closure is in `reference_calibration.gap_closure`.

| band | mean luma v21→v22 | p05 | p50 | p95 | p99 | contrast (p95−p05) | dark<0.10 % | dark<0.20 % | bright>0.65 % | clip>0.90 px | clip>0.95 px | R/B Δ% | sat Δ% | edge × | HF × | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28641→0.28072 (-1.98%) | 0.12795→0.12687 | 0.26963→0.26595 | 0.51417→0.49353 | 0.61163→0.58306 | **0.38622→0.36666 (-5.1%)** | 3.329→3.413 (+0.08 pp) | 29.483→30.475 (+0.99 pp) | 3.459→3.083 (-0.38 pp) | 3342→1016 | 36→24 | +0.49% | +0.37% | ×0.964 | ×0.963 | 0.9782 |
| composite (whole frame) | 0.22471→0.22326 (-0.65%) | 0.07167→0.07165 | 0.22028→0.21981 | 0.42193→0.41439 | 0.5304→0.51324 | **0.35027→0.34274 (-2.1%)** | 12.395→12.421 (+0.03 pp) | 38.985→39.21 (+0.23 pp) | 1.069→0.946 (-0.12 pp) | 3364→1038 | 58→46 | +0.08% | +0.16% | ×0.962 | ×0.962 | 0.9949 |

| group | frames | hair contrast v21→v22 (Δ%) | hair p05 | hair p95 | hair p99 | dark<0.10 % | dark<0.20 % | bright>0.65 % | clip>0.90 px | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 0.28563→0.25437 (-10.9%) | 0.14223→0.14062 | 0.42786→0.39498 | 0.53732→0.48708 | 1.025→1.082 | 24.98→26.541 | 0.999→0.505 | 340→13 | 0.965 |
| side | 10 | 0.38663→0.38 (-1.7%) | 0.11097→0.11027 | 0.4976→0.49027 | 0.61059→0.60411 | 6.573→6.72 | 40.012→40.482 | 0.948→0.821 | 0→0 | 0.9911 |
| detail | 10 | 0.28592→0.25713 (-10.1%) | 0.12931→0.12783 | 0.41523→0.38497 | 0.54334→0.49358 | 2.693→2.809 | 32.046→33.807 | 0.657→0.407 | 0→0 | 0.9666 |
| closeup | 10 | 0.58813→0.58864 (+0.1%) | 0.12941→0.12891 | 0.71754→0.71755 | 0.75097→0.75083 | 3.165→3.22 | 20.594→20.766 | 11.931→11.885 | 23→23 | 0.9954 |
| macro-braid | 5 | 0.34778→0.2987 (-14.1%) | 0.13913→0.13763 | 0.48691→0.43633 | 0.60384→0.54512 | 1.912→1.962 | 26.258→27.623 | 2.45→1.161 | 1658→553 | 0.9608 |
| macro-end | 5 | 0.36243→0.34112 (-5.9%) | 0.12714→0.12613 | 0.48957→0.46725 | 0.59759→0.57351 | 3.41→3.48 | 31.312→32.291 | 2.897→2.18 | 1321→427 | 0.9784 |
| hairline | 2 | 0.53461→0.53282 (-0.3%) | 0.10141→0.10116 | 0.63602→0.63397 | 0.6878→0.68509 | 5.971→5.985 | 34.481→34.592 | 3.907→3.731 | 0→0 | 0.9956 |

**Measured verdict (v21→v22)**: v21→v22 contrast / dynamic-range re-baseline over 52 frames (decoded JPEGs; fixed v22 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.28641->0.28072 (-1.98%), p05 0.12795->0.12687, p50 0.26963->0.26595, p95 0.51417->0.49353, p99 0.61163->0.58306, **contrast (p95-p05) 0.38622->0.36666 (-5.0652%)**, dark<0.10 3.329->3.413% (+0.08 pp), dark<0.20 29.483->30.475% (+0.99 pp), bright>0.65 3.459->3.083% (-0.38 pp), clip>0.90 3342->1016 px, clip>0.95 36->24 px, R/B +0.49%, sat +0.37%, edge ×0.964, HF ×0.963, 32-bin luma-histogram overlap 0.98; COMPOSITE: mean luma -0.65%, contrast -2.1489%, dark<0.10 +0.03 pp, bright>0.65 -0.12 pp, clip>0.90 3364->1038 px, overlap 0.99. By group (hair): back: contrast 0.28563->0.25437 (-10.9%), dark<0.10 1.025->1.082 pp, dark<0.20 24.98->26.541 pp, bright>0.65 0.999->0.505 pp, clip>0.90 340->13 px; closeup: contrast 0.58813->0.58864 (+0.1%), dark<0.10 3.165->3.22 pp, dark<0.20 20.594->20.766 pp, bright>0.65 11.931->11.885 pp, clip>0.90 23->23 px; detail: contrast 0.28592->0.25713 (-10.1%), dark<0.10 2.693->2.809 pp, dark<0.20 32.046->33.807 pp, bright>0.65 0.657->0.407 pp, clip>0.90 0->0 px; hairline: contrast 0.53461->0.53282 (-0.3%), dark<0.10 5.971->5.985 pp, dark<0.20 34.481->34.592 pp, bright>0.65 3.907->3.731 pp, clip>0.90 0->0 px; macro-braid: contrast 0.34778->0.2987 (-14.1%), dark<0.10 1.912->1.962 pp, dark<0.20 26.258->27.623 pp, bright>0.65 2.45->1.161 pp, clip>0.90 1658->553 px; macro-end: contrast 0.36243->0.34112 (-5.9%), dark<0.10 3.41->3.48 pp, dark<0.20 31.312->32.291 pp, bright>0.65 2.897->2.18 pp, clip>0.90 1321->427 px; side: contrast 0.38663->0.38 (-1.7%), dark<0.10 6.573->6.72 pp, dark<0.20 40.012->40.482 pp, bright>0.65 0.948->0.821 pp, clip>0.90 0->0 px;. Descriptive only — NOT a perceptual score; higher contrast is not automatically better (check clipping/black-crush/lost softness); compare reference gap in `reference_calibration.gap_closure`.

**Honest read (contrast/DR)**: the round-55 surgical white-wisp follow-up (thin/fringe-only sheen/tone + long-arc contrast compensation; task-255 grey-suppression + task-252 containment/saturation + task-249 hotfix + task-246 contrast/DR retained) changes the tone; the reference gaps are **only partly closed, NOT closed** (contrast ratio all ×0.6009→0.582, base ×0.6667→0.6357, macro ×0.5464→0.5374; contrast still below the references; bright-highlight gap -9.6814→-9.7443 pp; dark-share gap -25.8462→-25.1214 pp; saturation ratio 0.8851→0.8805; ROI luma-histogram overlap 0.3624→0.3571). Hair-ROI clipping **stays low after the round-55 follow-up**: the round-52 first pass (eeac85d7) had 77,584 px = 0.318% >0.90 / 35,419 px >0.95 (lighting 1,941) from the unbounded arc/end lift/glint — **rejected as a plastic-hotspot/clipping risk, NOT acceptable for photorealism**; the 3ff26bc8 highlight-rolloff/shoulder hotfix bounded it and v22 keeps it bounded: clip>0.90 3,342→1,016 px (0.004% of hair-mask pixels; target ≤0.06%), clip>0.95 36→24 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 22.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; dark-stroke primary `<0.10` stays within the ≤1.25× v21 guard (no band); edge/HF rise — not a quality score. **Parting/scalp: `wolf-cut-macro-part` RESTORED — bright-pink 20,514→17,811 (-13.2% vs v21; within +20–25% of pre-task-246), mean luma 0.41→0.3783 (-0.0317), skin_bright 21.3→14.0% — back within the +0.025 luma guard; guard restored to +10% pink / +0.025 luma.** **Face**: central-face box MAD mean 0.0993/255 (max 0.4679), px>8 mean 0.08% (max 0.3159%), max luma diff 42.1014/255 — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** No banding is expected from the smooth tonal terms but is NOT proven by these statistics; softness/clipping/black-crush are judged by the clip/dark/run counts and by eye; plastic hotspots (bright>0.65 share, clip counts, top-end p99/p95) must be read in the table above. #8 stays NOT met; no perceptual score.

## Hairline / halo tone diagnostics (v21 → v22; white-wisp proxy + main-body grey proxy)

**Round-55 NEW diagnostic** (`hairline_tone_diagnostics`): both sides decoded-JPEG pixels; **fixed v22 hair mask** applied to both sides. **White-wisp proxy** = share/count of hair-mask (or annulus) pixels with **luma > 0.50 AND saturation < 0.25** (strict variant: luma > 0.55 AND sat < 0.22); luma = Rec.709 on display-referred sRGB 0..1, saturation = (max−min)/max on 8-bit channels; plus mean luma / saturation / R−B. Regions: **hairline_roi** (2 hairline macro ROIs: chignon-macro-hairline, high-ponytail-macro-hairline, hair-mask ∩ fringe hairline rect), **fringe_band** (same 2 frames, hair-mask ∩ lower fringe-band rect), **halo_annulus** (flyaway annulus on 50 frames — all annulus px: within 60 px of the hair body, not body; bright+low-sat = white/grey halo wisps against the dark backdrop), **escape_rim** (52 frames, hair-mask px within 24 px of the hair boundary — thin escaping/halo strands), **main_core** (52 frames, hair-mask px deeper than 24 px — control; the proxy should NOT rise and grey must be retained). **Main-body grey proxy** from `colour_diagnostics` (low-sat share, saturation std, hue spread, low-sat patchiness, dark-hair share, mean luma). **Descriptive proxy only — NOT a strand count, NOT a perceptual score; thresholds fixed a priori.**

| band | regions | pixels | white-wisp % v21→v22 (Δ pp) | strict white % v21→v22 (Δ pp) | white px v21→v22 | mean luma v21→v22 | mean sat v21→v22 | mean R−B v21→v22 |
|---|---|---|---|---|---|---|---|---|
| hairline_roi | 2 | 453464 | 3.3939→2.9429 (-0.45) | 1.1414→0.836 (-0.31) | 15390→13345 | 0.3847→0.3827 (-0.0020) | 0.3734→0.3739 (+0.0005) | 0.1615→0.1612 (-0.0003) |
| fringe_band | 2 | 169200 | 1.9149→1.5225 (-0.39) | 0.5077→0.2825 (-0.23) | 3240→2576 | 0.4393→0.4371 (-0.0022) | 0.374→0.375 (+0.0010) | 0.1891→0.1888 (-0.0003) |
| halo_annulus | 50 | 8250522 | 0.8803→0.6823 (-0.20) | 0.4212→0.3044 (-0.12) | 72633→56293 | 0.288→0.2863 (-0.0017) | 0.2253→0.2252 (-0.0001) | 0.0775→0.0772 (-0.0004) |
| escape_rim | 52 | 7499597 | 1.9265→1.5392 (-0.39) | 0.9869→0.7493 (-0.24) | 144477→115432 | 0.3034→0.3002 (-0.0032) | 0.2887→0.2889 (+0.0001) | 0.1001→0.0995 (-0.0006) |
| main_core | 52 | 16903216 | 3.2985→2.0774 (-1.22) | 2.0162→1.1863 (-0.83) | 557559→351143 | 0.2743→0.2673 (-0.0070) | 0.4229→0.4251 (+0.0022) | 0.1308→0.1298 (-0.0010) |

**Main-body grey proxy (colour_diagnostics, 52-frame hair mask)**: low-sat share **22.122→20.622%** (Δ -1.5 pp), saturation std **0.17863→0.17455** (-2.2842%), hue spread **14.658→14.838°** (1.233%), low-sat patchiness **0.9098→0.9652** (Δ 0.0554), dark-hair share 29.483→30.475%, mean luma 0.28641→0.28072.

**Verdict (descriptive)**: hairline/halo tone v21→v22 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 3.39%→2.94% (-13.2878%; 15390→13345 px); fringe_band 1.91%→1.52% (-20.4938%; 3240→2576 px); halo_annulus 0.88%→0.68% (-22.4967%; 72633→56293 px); escape_rim 1.93%→1.54% (-20.1035%; 144477→115432 px); main_core 3.30%→2.08% (-37.0214%; 557559→351143 px). Main-body grey proxy: low-sat share 22.12→20.62%, sat std 0.1786→0.1746, hue spread 14.66→14.84°, low-sat patchiness 0.910→0.965. Descriptive proxy only (not a strand count); NOT a perceptual score.

**Recompute guard**: `hairline_tone_diagnostics.recompute_guard.mask` ships the RLE (w,h,runs) of the fixed v22 hair mask ∩ chignon hairline ROI (430,730,1280,1010 at 1920×1080); `tools/test_hair_lookdev.py` expands it, runs sips→BMP on the shipped `v21/chignon-macro-hairline.jpg` + `frames/chignon-macro-hairline.jpg` and independently recomputes the white-wisp proxy / mean luma / sat / R−B. **Caveat**: a bright+low-sat pixel is a proxy for a white/grey wisp, not a strand identity — bright blonde/grey hair, specular highlights and skin near the hairline can count; thresholds are fixed and not tuned on the result; **no perceptual score; #2/#3/#5 remain Partial; 0/8; NOT photorealistic**.

## Colour / material diagnostics (v21 → v22; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v21/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed **round-53 v21
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v22 hair mask** applied to BOTH decoded JPEGs:
**hair** = mask; **composite** = whole frame. Per band: mean luma, **R/B**, **saturation**
mean/std/p10/p90, **warmth** (R−B), **hue spread** (circular std of HSV hue, degrees),
**low-sat share** (sat<0.22 = **grey-strand PROXY**; a low-sat pixel is not proof of a
grey strand), dark-hair share (luma<0.20), **colour variance** (var(R−G)+var(G−B)),
**patchiness** = low-freq (49×49 box over hair px) vs high-freq (residual) variance of
the saturation field (`low_freq_sat_var`, `high_freq_sat_var`, `patchiness_ratio` =
low/high) and the same split for the low-sat indicator (`low_sat_low_freq_var`,
`low_sat_high_freq_var`, `low_sat_patchiness_ratio`); clipping >0.90/>0.95. The
`chignon-macro-hairline` hair-mask RLE in `translucency_diagnostics.recompute_guard` is
reused so tests independently recompute colour stats from shipped v21/ + frames/ JPEGs
(sips→BMP). Descriptive only; not a perceptual score; higher saturation/spread is not
automatically better; the grey-strand share is a proxy, not a strand count.

**Measured verdict (v21→v22)**: v21→v22 colour/material over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v22 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma -1.9848%, R/B 1.53677→1.5443 (0.4902%), saturation mean 0.37263→0.37401 (0.3709%), sat std 0.17863→0.17455 (-2.2842%), p10 0.15634→0.16051, p90 0.61553→0.60942, warmth R−B 0.11971→0.11884 (-0.7263%), hue spread 14.658→14.838 deg (1.233%; mean hue 20.17→20.17 deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) 22.122%→20.622% (-1.5 pp; -6.7796%), dark-hair share (luma<0.20) 29.483%→30.475% (0.992 pp), colour variance (var R−G + var G−B) 0.001765→0.001732 (-1.877%), high-freq sat var 0.013833→0.013308 (-3.8001%), low-freq sat var 0.016787→0.015915 (-5.1941%), patchiness low/high 1.235→1.2182, low-sat patchiness 0.9098→0.9652, clip>0.90 3342→1016 px; COMPOSITE mean luma -0.6473%, R/B 0.0774%, sat mean 0.1565%, low-sat share 78.826→78.528%, clip>0.90 3364→1038 px. By group: back (n=10): sat mean 0.29496→0.30011 (1.7474%), sat std 0.17519→0.17304 (-1.2261%), p10 0.0852→0.08637, p90 0.52946→0.52903, low-sat share 38.882%→36.141% (-2.741 pp), dark-hair share 24.98%→26.541%, hue spread 23.395→23.854 deg, R/B 1.1099%, luma -3.2472%, colour var -2.4481%, high-freq sat var -3.01%, low-freq -2.4035%, patchiness 1.1045→1.1189; closeup (n=10): sat mean 0.37734→0.37624 (-0.2891%), sat std 0.15473→0.14999 (-3.0685%), p10 0.21755→0.22343, p90 0.59838→0.58972, low-sat share 10.197%→9.677% (-0.52 pp), dark-hair share 20.594%→20.766%, hue spread 8.975→8.906 deg, R/B -0.0485%, luma -0.2304%, colour var -0.578%, high-freq sat var -4.9155%, low-freq -7.0149%, patchiness 1.1857→1.1575; detail (n=10): sat mean 0.34548→0.35009 (1.3335%), sat std 0.19544→0.19193 (-1.7969%), p10 0.09897→0.1006, p90 0.60971→0.606, low-sat share 32.201%→29.483% (-2.718 pp), dark-hair share 32.046%→33.807%, hue spread 19.406→19.856 deg, R/B 1.0038%, luma -3.3315%, colour var -2.8553%, high-freq sat var -3.8266%, low-freq -3.9936%, patchiness 1.5562→1.5562; hairline (n=2): sat mean 0.40978→0.4083 (-0.36%), sat std 0.18627→0.17762 (-4.6439%), p10 0.19374→0.2051, p90 0.66823→0.6543, low-sat share 13.596%→12.221% (-1.375 pp), dark-hair share 34.481%→34.592%, hue spread 6.786→6.239 deg, R/B 0.1181%, luma -0.4239%, colour var -3.3616%, high-freq sat var -3.2112%, low-freq -13.1317%, patchiness 1.5434→1.3908; macro-braid (n=5): sat mean 0.42224→0.42546 (0.7626%), sat std 0.1704→0.16436 (-3.5446%), p10 0.21307→0.22473, p90 0.65498→0.64841, low-sat share 10.117%→8.469% (-1.648 pp), dark-hair share 26.258%→27.623%, hue spread 7.622→7.617 deg, R/B 1.1622%, luma -4.2068%, colour var -5.6441%, high-freq sat var -4.8132%, low-freq -8.8532%, patchiness 0.9049→0.8657; macro-end (n=5): sat mean 0.36991→0.37031 (0.1092%), sat std 0.20657→0.20281 (-1.8221%), p10 0.11743→0.12007, p90 0.66457→0.65693, low-sat share 31.017%→30.245% (-0.773 pp), dark-hair share 31.312%→32.291%, hue spread 14.451→14.732 deg, R/B 0.515%, luma -2.6502%, colour var -2.3796%, high-freq sat var -3.6371%, low-freq -3.7186%, patchiness 1.6145→1.6209; side (n=10): sat mean 0.44188→0.43888 (-0.6791%), sat std 0.17777→0.17359 (-2.3497%), p10 0.20725→0.21083, p90 0.66977→0.66073, low-sat share 10.468%→10.134% (-0.334 pp), dark-hair share 40.012%→40.482%, hue spread 12.051→12.122 deg, R/B -0.2586%, luma -0.7847%, colour var -0.8296%, high-freq sat var -3.4406%, low-freq -5.9514%, patchiness 1.0071→0.9803.

**Totals (52 frames)** — before v21 → after v22:

| band | mean luma | R/B | sat mean | sat std | sat p10 | sat p90 | warmth (R−B) | hue spread° | low-sat share % (grey proxy) | dark-hair share % | colour variance | high-freq sat var | low-freq sat var | patchiness (low/high) | low-sat patchiness | clip >0.90 px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28641→0.28072 (-1.98%) | 1.53677→1.5443 (+0.49%) | 0.37263→0.37401 (+0.37%) | 0.17863→0.17455 (-2.3%) | 0.15634→0.16051 | 0.61553→0.60942 | 0.11971→0.11884 (-0.7%) | 14.658→14.838 (+1.2%) | 22.122→20.622 (-1.50 pp) | 29.483→30.475 (+0.99 pp) | 0.001765→0.001732 (-1.9%) | 0.013833→0.013308 (-3.8%) | 0.016787→0.015915 (-5.2%) | 1.235→1.2182 | 0.9098→0.9652 | 3342→1016 |
| composite (whole frame) | 0.22471→0.22326 (-0.65%) | 1.2966→1.2976 (+0.08%) | 0.20141→0.20172 (+0.16%) | 0.13839→0.13743 (-0.7%) | 0.07574→0.07609 | 0.37934→0.37925 | 0.05788→0.05763 (-0.4%) | 11.84→11.864 (+0.2%) | 78.826→78.528 (-0.30 pp) | 38.985→39.21 (+0.23 pp) | 0.001756→0.001728 (-1.6%) | 0.003623→0.003487 (-3.8%) | 0.016721→0.016524 (-1.2%) | 4.93→5.0869 | 9.5047→10.4478 | 3364→1038 |

**By group** (hair mask):

| group | frames | luma Δ% | R/B Δ% | sat mean Δ% | sat std Δ% | sat p10→ | sat p90→ | warmth Δ% | hue spread° v21→v22 | low-sat % v21→v22 (Δpp) | dark-hair % v21→v22 | colour var Δ% | hi-freq sat var Δ% | lo-freq sat var Δ% | patchiness v21→v22 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | -3.25 | +1.11 | +1.75 | -1.2 | 0.0852→0.08637 | 0.52946→0.52903 | -0.3 | 23.395→23.854 | 38.882→36.141 (-2.74) | 24.98→26.541 | -2.4 | -3.0 | -2.4 | 1.1045→1.1189 |
| side | 10 | -0.78 | -0.26 | -0.68 | -2.3 | 0.20725→0.21083 | 0.66977→0.66073 | -1.2 | 12.051→12.122 | 10.468→10.134 (-0.33) | 40.012→40.482 | -0.8 | -3.4 | -6.0 | 1.0071→0.9803 |
| detail | 10 | -3.33 | +1.00 | +1.33 | -1.8 | 0.09897→0.1006 | 0.60971→0.606 | -0.6 | 19.406→19.856 | 32.201→29.483 (-2.72) | 32.046→33.807 | -2.9 | -3.8 | -4.0 | 1.5562→1.5562 |
| closeup | 10 | -0.23 | -0.05 | -0.29 | -3.1 | 0.21755→0.22343 | 0.59838→0.58972 | -0.3 | 8.975→8.906 | 10.197→9.677 (-0.52) | 20.594→20.766 | -0.6 | -4.9 | -7.0 | 1.1857→1.1575 |
| macro-braid | 5 | -4.21 | +1.16 | +0.76 | -3.5 | 0.21307→0.22473 | 0.65498→0.64841 | -1.4 | 7.622→7.617 | 10.117→8.469 (-1.65) | 26.258→27.623 | -5.6 | -4.8 | -8.9 | 0.9049→0.8657 |
| macro-end | 5 | -2.65 | +0.52 | +0.11 | -1.8 | 0.11743→0.12007 | 0.66457→0.65693 | -1.3 | 14.451→14.732 | 31.017→30.245 (-0.77) | 31.312→32.291 | -2.4 | -3.6 | -3.7 | 1.6145→1.6209 |
| hairline | 2 | -0.42 | +0.12 | -0.36 | -4.6 | 0.19374→0.2051 | 0.66823→0.6543 | -0.2 | 6.786→6.239 | 13.596→12.221 (-1.38) | 34.481→34.592 | -3.4 | -3.2 | -13.1 | 1.5434→1.3908 |

**Focus frames** (18; full 52 in `colour_diagnostics.results`):

| frame | group | hair sat mean→ | hair sat std→ | hair sat p10→ | hair sat p90→ | hair R/B→ | hair hue spread°→ | hair low-sat %→ | hair dark-hair %→ | hair patchiness→ | composite sat std Δ% | composite low-sat Δpp |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.43952→0.44364 | 0.19658→0.18784 | 0.22289→0.23894 | 0.73333→0.72131 | 1.6555→1.68919 | 8.85→8.6 | 9.617→7.438 | 20.423→20.922 | 1.4691→1.4487 | -0.8% | -0.65 |
| braid-back | back | 0.29878→0.29559 | 0.18336→0.18097 | 0.06452→0.0641 | 0.54237→0.53571 | 1.38685→1.38032 | 24.623→24.976 | 37.994→38.302 | 35.69→36.71 | 0.7749→0.788 | -0.8% | +0.01 |
| soft-waves-back | back | 0.21251→0.21817 | 0.12386→0.12572 | 0.05952→0.05882 | 0.37168→0.37838 | 1.26784→1.27859 | 19.583→20.109 | 54.051→51.414 | 9.585→10.538 | 1.0635→1.0752 | +1.1% | -0.22 |
| curly-back | back | 0.35096→0.35044 | 0.19553→0.19487 | 0.08475→0.08333 | 0.59677→0.59375 | 1.5136→1.51155 | 19.461→19.771 | 28.484→28.752 | 28.716→31.191 | 0.8285→0.8533 | -0.3% | +0.05 |
| high-ponytail-back | back | 0.19741→0.20262 | 0.17827→0.17809 | 0.03409→0.03279 | 0.41509→0.41935 | 1.21039→1.21807 | 38.511→38.824 | 64.481→61.495 | 24.615→26.582 | 1.2717→1.3071 | +0.3% | -0.11 |
| chignon-side | side | 0.48536→0.48019 | 0.19663→0.18893 | 0.22754→0.24309 | 0.73134→0.71667 | 1.77053→1.76554 | 9.149→9.131 | 9.657→8.793 | 41.936→42.283 | 1.6749→1.5673 | -1.7% | -0.12 |
| braid-side | side | 0.47525→0.46911 | 0.21115→0.20807 | 0.16484→0.16216 | 0.74194→0.73077 | 1.7138→1.69853 | 12.269→12.353 | 11.906→12.065 | 57.878→58.145 | 0.9244→0.9056 | -1.3% | +0.02 |
| curly-side | side | 0.43853→0.43505 | 0.16346→0.16079 | 0.23585→0.23762 | 0.64706→0.63953 | 1.73399→1.72593 | 12.322→12.462 | 9.218→9.14 | 21.401→22.102 | 0.8567→0.8472 | -1.2% | -0.02 |
| chignon-detail | detail | 0.53918→0.53453 | 0.22267→0.21301 | 0.20958→0.22283 | 0.81667→0.8 | 1.92179→1.92842 | 9.003→8.76 | 10.749→9.836 | 42.697→43.206 | 1.1984→1.1723 | -2.1% | -0.34 |
| soft-waves-detail | detail | 0.26158→0.27141 | 0.14346→0.14541 | 0.07229→0.07143 | 0.4386→0.44737 | 1.34426→1.36566 | 16.086→16.653 | 39.835→36.503 | 10.524→11.985 | 1.474→1.5595 | +2.9% | -0.73 |
| chignon-closeup | closeup | 0.39616→0.39406 | 0.16228→0.15477 | 0.25714→0.26238 | 0.65217→0.63636 | 1.54411→1.54262 | 6.151→6.059 | 6.832→6.288 | 17.7→17.775 | 1.8319→1.7506 | -1.5% | -0.08 |
| high-ponytail-closeup | closeup | 0.34241→0.34239 | 0.14549→0.14139 | 0.17778→0.18478 | 0.54237→0.53659 | 1.46511→1.46648 | 9.182→9.073 | 12.869→12.371 | 18.933→19.036 | 0.9678→0.9346 | -0.7% | -0.07 |
| chignon-macro-end | macro-end | 0.50842→0.5077 | 0.22225→0.21184 | 0.20526→0.21739 | 0.7973→0.78261 | 1.75632→1.77883 | 6.495→6.198 | 11.86→10.227 | 35.42→35.972 | 1.7764→1.7016 | -2.1% | -0.87 |
| braid-macro-end | macro-end | 0.33691→0.33497 | 0.25219→0.24912 | 0.05952→0.0597 | 0.72973→0.71739 | 1.38957→1.38704 | 28.164→28.871 | 42.699→42.821 | 44.231→45.374 | 2.4647→2.4873 | -0.9% | +0.01 |
| chignon-macro-braid | macro-braid | 0.4488→0.45359 | 0.19324→0.18258 | 0.22632→0.25 | 0.73214→0.71875 | 1.66586→1.70605 | 6.389→5.932 | 9.091→6.469 | 19.55→19.998 | 1.9375→1.8396 | -1.1% | -0.92 |
| braid-macro-braid | macro-braid | 0.45344→0.44977 | 0.19853→0.19454 | 0.15294→0.15094 | 0.7069→0.69492 | 1.73501→1.72779 | 11.108→11.382 | 13.51→13.542 | 50.093→51.663 | 0.9395→0.9435 | -1.3% | +0.01 |
| chignon-macro-hairline | hairline | 0.43662→0.43255 | 0.17512→0.1661 | 0.23669→0.24352 | 0.67857→0.66154 | 1.62272→1.61864 | 5.531→5.198 | 7.813→6.757 | 30.945→31.014 | 1.7557→1.5962 | -2.9% | -0.45 |
| high-ponytail-macro-hairline | hairline | 0.38293→0.38405 | 0.19741→0.18913 | 0.15079→0.16667 | 0.65789→0.64706 | 1.47561→1.48335 | 8.041→7.28 | 19.379→17.684 | 38.016→38.17 | 1.3311→1.1853 | -2.1% | -0.64 |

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
`chignon-macro-braid` and `v21-v22-sheet.jpg` for grey-strand / grey-patch / warm-cast
reading.

## Translucency / colour diagnostics (v21 → v22; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v21/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed **round-53 v21
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v22 hair mask** applied to BOTH decoded JPEGs:
**HAIR** = mask; **RIM/TIP** band = hair-mask pixels within 24 px (Manhattan) of the
hair-mask boundary (silhouette/tip band where coloured forward transmission + warm rim
should show); **CORE** = mask pixels farther than 24 px from any non-mask pixel (deep
interior, shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/
p99, **R/B ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth**
= mean R−B (8-bit units), edge/HF, **clipping >0.90 / >0.95** (px, %). The
`chignon-macro-hairline` hair-mask RLE is shipped in `recompute_guard`; tests
independently recompute hair-band + composite stats from the shipped `v21/` + `frames/`
JPEGs (sips→BMP); `rim ∪ core = hair` and the weighted means are guarded. Descriptive
only; not a perceptual score; higher edge/HF is not a quality score.

**Measured verdict (v21→v22)**: v21→v22 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v22 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma -1.9848%, p05 0.12795→0.12687 (-0.0011), p50 0.26963→0.26595, p95 0.51417→0.49353 (-0.0206), p99 0.61163→0.58306, R/B 1.53677→1.5443 (0.4902%), saturation 0.37263→0.37401 (0.3709%), warmth R−B 0.11971→0.11884 (-0.7263%; 8-bit 30.526→30.305), edge ×0.9637/HF ×0.9633, clip>0.90 3342→1016 px (0.0081→0.0024%), clip>0.95 36→24 px; RIM/TIP band: luma -1.0519%, p05 0.1361→0.13528, p95 0.4987→0.48871, R/B 1.38902→1.39097 (0.1405%), sat 0.0418%, warmth 0.10005→0.09949 (-0.5544%); CORE (deep interior): luma -2.5351%, p05 0.12601→0.12473, p50 0.25644→0.25205, R/B 0.6851%, warmth -0.764%; COMPOSITE: luma -0.6473%, p05 0.07167→0.07165, R/B 1.2966→1.2976 (0.0774%), sat 0.1565%, warmth -0.4362%, clip>0.90 3364→1038 px. By group: back (n=225813): hair luma -3.2472% p05 -0.0016 p95 -0.0329, R/B 1.39593→1.41142 (1.1099%), sat 0.29496→0.30011 (1.7474%), warmth 0.08902→0.08875, edge ×0.9474/HF ×0.9463, clip>90 340→13 px; rim luma -1.7198% p05 -0.0009 p95 -0.0145, R/B 1.29711→1.2993 (0.1685%), sat 0.4444%, warmth 0.06599→0.06532; core luma -4.3516% p05 -0.0023; closeup (n=446905): hair luma -0.2304% p05 -0.0005 p95 +0.0000, R/B 1.526→1.52526 (-0.0485%), sat 0.37734→0.37624 (-0.2891%), warmth 0.16156→0.16104, edge ×0.9943/HF ×0.9943, clip>90 23→23 px; rim luma -0.115% p05 -0.0004 p95 -0.0002, R/B 1.44668→1.44738 (0.0488%), sat -0.0546%, warmth 0.1561→0.15611; core luma -0.2955% p05 -0.0005; detail (n=443112): hair luma -3.3315% p05 -0.0015 p95 -0.0303, R/B 1.48468→1.49958 (1.0038%), sat 0.34548→0.35009 (1.3335%), warmth 0.09609→0.09554, edge ×0.9428/HF ×0.9412, clip>90 0→0 px; rim luma -1.6433% p05 -0.0010 p95 -0.0121, R/B 1.28034→1.28169 (0.1055%), sat 0.1835%, warmth 0.0626→0.06188; core luma -4.3742% p05 -0.0018; hairline (n=817019): hair luma -0.4239% p05 -0.0003 p95 -0.0020, R/B 1.54917→1.551 (0.1181%), sat 0.40978→0.4083 (-0.36%), warmth 0.1305→0.13028, edge ×0.9952/HF ×0.9944, clip>90 0→0 px; rim luma -0.2614% p05 +0.0002 p95 -0.0016, R/B 1.43203→1.43996 (0.5538%), sat 1.0694%, warmth 0.12944→0.13108; core luma -0.4363% p05 -0.0004; macro-braid (n=749495): hair luma -4.2068% p05 -0.0015 p95 -0.0506, R/B 1.65735→1.67661 (1.1622%), sat 0.42224→0.42546 (0.7626%), warmth 0.13714→0.13521, edge ×0.9189/HF ×0.92, clip>90 1658→553 px; rim luma -2.4731% p05 -0.0012 p95 -0.0241, R/B 1.49965→1.50454 (0.3261%), sat -0.072%, warmth 0.1061→0.10439; core luma -4.4838% p05 -0.0016; macro-end (n=775355): hair luma -2.6502% p05 -0.0010 p95 -0.0223, R/B 1.51188→1.51966 (0.515%), sat 0.36991→0.37031 (0.1092%), warmth 0.10888→0.10743, edge ×0.9547/HF ×0.9559, clip>90 1321→427 px; rim luma -1.6093% p05 -0.0011 p95 -0.0146, R/B 1.33114→1.33159 (0.0335%), sat -0.4384%, warmth 0.07372→0.07251; core luma -3.2613% p05 -0.0009; side (n=398620): hair luma -0.7847% p05 -0.0007 p95 -0.0073, R/B 1.69014→1.68577 (-0.2586%), sat 0.44188→0.43888 (-0.6791%), warmth 0.12673→0.12527, edge ×0.9924/HF ×0.992, clip>90 0→0 px; rim luma -0.6257% p05 -0.0008 p95 -0.0055, R/B 1.49697→1.49862 (0.1105%), sat -0.1907%, warmth 0.11975→0.11938; core luma -0.8605% p05 -0.0007.

**Totals (52 frames)** — before v21 → after v22:

| band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28641→0.28072 (-1.98%) | 0.12795→0.12687 | 0.26963→0.26595 | 0.51417→0.49353 | 0.61163→0.58306 | 1.53677→1.5443 (+0.49%) | 0.37263→0.37401 (+0.4%) | 0.11971→0.11884 (-0.7%) | ×0.964 | ×0.963 | 3342→1016 | 36→24 |
| rim/tip band (≤24 px of boundary) | 0.30342→0.30023 (-1.05%) | 0.1361→0.13528 | 0.29439→0.29217 | 0.4987→0.48871 | 0.58602→0.56582 | 1.38902→1.39097 (+0.14%) | 0.28873→0.28886 (+0.0%) | 0.10005→0.09949 (-0.6%) | ×0.978 | ×0.979 | 8→8 | 7→7 |
| core (interior >24 px) | 0.27425→0.2673 (-2.54%) | 0.12601→0.12473 | 0.25644→0.25205 | 0.49595→0.47233 | 0.5951→0.56378 | 1.65289→1.66421 (+0.69%) | 0.42289→0.42508 (+0.5%) | 0.13084→0.12984 (-0.8%) | ×0.957 | ×0.956 | 3334→1008 | 29→17 |
| composite (whole frame) | 0.22471→0.22326 (-0.65%) | 0.07167→0.07165 | 0.22028→0.21981 | 0.42193→0.41439 | 0.5304→0.51324 | 1.2966→1.2976 (+0.08%) | 0.20141→0.20172 (+0.2%) | 0.05788→0.05763 (-0.4%) | ×0.962 | ×0.962 | 3364→1038 | 58→46 |

**By group** (mean luma Δ%, p05 Δ luma, R/B Δ%, saturation Δ%, warmth R−B before→after, edge ratio, clip>90 px; rim band in brackets):

| group | frames | hair luma Δ% | hair p05 v21→v22 | hair R/B Δ% | hair sat Δ% | hair warmth v21→v22 | hair edge ratio | hair clip>90 px v21→v22 | rim luma Δ% | rim p05 v21→v22 | rim R/B Δ% | rim sat Δ% | rim warmth v21→v22 | rim edge ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | -3.25 | 0.14223→0.14062 | +1.11 | +1.7 | 0.08902→0.08875 | 0.947 | 340→13 | -1.72 | 0.14012→0.13919 | +0.17 | +0.4 | 0.06599→0.06532 | 0.967 |
| side | 10 | -0.78 | 0.11097→0.11027 | -0.26 | -0.7 | 0.12673→0.12527 | 0.992 | 0→0 | -0.63 | 0.12701→0.12619 | +0.11 | -0.2 | 0.11975→0.11938 | 0.992 |
| detail | 10 | -3.33 | 0.12931→0.12783 | +1.00 | +1.3 | 0.09609→0.09554 | 0.943 | 0→0 | -1.64 | 0.13692→0.13588 | +0.11 | +0.2 | 0.0626→0.06188 | 0.972 |
| closeup | 10 | -0.23 | 0.12941→0.12891 | -0.05 | -0.3 | 0.16156→0.16104 | 0.994 | 23→23 | -0.12 | 0.14412→0.14373 | +0.05 | -0.1 | 0.1561→0.15611 | 0.996 |
| macro-braid | 5 | -4.21 | 0.13913→0.13763 | +1.16 | +0.8 | 0.13714→0.13521 | 0.919 | 1658→553 | -2.47 | 0.13127→0.13007 | +0.33 | -0.1 | 0.1061→0.10439 | 0.951 |
| macro-end | 5 | -2.65 | 0.12714→0.12613 | +0.52 | +0.1 | 0.10888→0.10743 | 0.955 | 1321→427 | -1.61 | 0.13849→0.13737 | +0.03 | -0.4 | 0.07372→0.07251 | 0.972 |
| hairline | 2 | -0.42 | 0.10141→0.10116 | +0.12 | -0.4 | 0.1305→0.13028 | 0.995 | 0→0 | -0.26 | 0.12342→0.12362 | +0.55 | +1.1 | 0.12944→0.13108 | 0.996 |

**Focus frames** (18; full 52 in `translucency_diagnostics.results`):

| frame | group | hair luma v21→v22 (Δ%) | hair p05→ | hair p95→ | hair R/B | hair sat | hair warmth | hair edge/HF | hair clip>90 px | rim luma Δ% | rim p05→ | rim R/B | rim warmth | rim edge/HF | composite luma Δ% | composite R/B Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.34016→0.32489 (-4.49%) | 0.13643→0.13565 | 0.73229→0.63585 | 1.6555→1.68919 | 0.43952→0.44364 | 0.16463→0.16303 | ×0.947/×0.944 | 340→13 | -1.84 | 0.12744→0.12594 | 1.66824→1.66822 | 0.13318→0.1308 | ×0.966/×0.964 | -1.97% | +0.44% |
| braid-back | back | 0.22744→0.22466 (-1.22%) | 0.11394→0.11384 | 0.32982→0.32542 | 1.38685→1.38032 | 0.29878→0.29559 | 0.0747→0.07278 | ×0.980/×0.982 | 0→0 | -0.87 | 0.11728→0.11641 | 1.26131→1.25592 | 0.05457→0.05312 | ×0.981/×0.983 | -0.06% | -0.03% |
| soft-waves-back | back | 0.29005→0.28058 (-3.27%) | 0.17842→0.17587 | 0.43317→0.38668 | 1.26784→1.27859 | 0.21251→0.21817 | 0.0698→0.06996 | ×0.941/×0.942 | 0→0 | -2.62 | 0.16956→0.16889 | 1.19878→1.20534 | 0.05323→0.05341 | ×0.943/×0.944 | -0.39% | +0.07% |
| curly-back | back | 0.23424→0.22989 (-1.86%) | 0.13979→0.13768 | 0.32352→0.31944 | 1.5136→1.51155 | 0.35096→0.35044 | 0.09857→0.09653 | ×0.987/×0.990 | 0→0 | -1.40 | 0.14835→0.14705 | 1.30493→1.30021 | 0.06794→0.06613 | ×0.992/×0.993 | -0.39% | -0.10% |
| high-ponytail-back | back | 0.24929→0.24375 (-2.22%) | 0.13854→0.13708 | 0.34304→0.33291 | 1.21039→1.21807 | 0.19741→0.20262 | 0.04789→0.04836 | ×0.959/×0.957 | 0→0 | -1.51 | 0.13797→0.13752 | 1.16219→1.1662 | 0.03883→0.03912 | ×0.968/×0.966 | -0.11% | +0.03% |
| chignon-side | side | 0.25702→0.25591 (-0.43%) | 0.10938→0.10908 | 0.5941→0.58596 | 1.77053→1.76554 | 0.48536→0.48019 | 0.14193→0.14063 | ×0.999/×0.999 | 0→0 | -0.56 | 0.1133→0.11249 | 1.50625→1.5171 | 0.12756→0.12886 | ×0.998/×0.996 | -0.06% | -0.06% |
| braid-side | side | 0.21565→0.21475 (-0.42%) | 0.07884→0.07854 | 0.48209→0.47957 | 1.7138→1.69853 | 0.47525→0.46911 | 0.11413→0.11189 | ×1.001/×1.002 | 0→0 | -0.40 | 0.10021→0.09964 | 1.45711→1.45172 | 0.1121→0.11059 | ×1.003/×1.005 | -0.05% | -0.12% |
| curly-side | side | 0.27094→0.26777 (-1.17%) | 0.14102→0.14015 | 0.43224→0.4225 | 1.73399→1.72593 | 0.43853→0.43505 | 0.14569→0.14294 | ×0.982/×0.982 | 0→0 | -0.98 | 0.14886→0.14803 | 1.53057→1.52728 | 0.12428→0.1225 | ×0.984/×0.983 | -0.39% | -0.24% |
| chignon-detail | detail | 0.26218→0.25527 (-2.64%) | 0.11888→0.11838 | 0.60847→0.56253 | 1.92179→1.92842 | 0.53918→0.53453 | 0.16223→0.1588 | ×0.955/×0.953 | 0→0 | -1.90 | 0.1325→0.13209 | 1.57571→1.5778 | 0.11451→0.11269 | ×0.967/×0.970 | -1.34% | -0.12% |
| soft-waves-detail | detail | 0.29406→0.28158 (-4.24%) | 0.17661→0.17296 | 0.471→0.42311 | 1.34426→1.36566 | 0.26158→0.27141 | 0.08799→0.08876 | ×0.930/×0.927 | 0→0 | -2.36 | 0.1745→0.17282 | 1.22763→1.23483 | 0.06061→0.06089 | ×0.954/×0.953 | -1.30% | +0.35% |
| chignon-closeup | closeup | 0.4074→0.40712 (-0.07%) | 0.13543→0.13515 | 0.7341→0.73492 | 1.54411→1.54262 | 0.39616→0.39406 | 0.17534→0.17483 | ×1.001/×1.002 | 0→0 | +0.18 | 0.14885→0.14885 | 1.4659→1.46601 | 0.16677→0.16706 | ×1.009/×1.010 | -0.01% | -0.02% |
| high-ponytail-closeup | closeup | 0.40631→0.40595 (-0.09%) | 0.1066→0.10633 | 0.73297→0.73297 | 1.46511→1.46648 | 0.34241→0.34239 | 0.15502→0.15519 | ×0.998/×0.998 | 0→0 | -0.04 | 0.13348→0.13296 | 1.39946→1.40177 | 0.14973→0.15033 | ×0.997/×0.997 | -0.02% | +0.02% |
| chignon-macro-end | macro-end | 0.31283→0.30065 (-3.89%) | 0.11996→0.11936 | 0.78693→0.74379 | 1.75632→1.77883 | 0.50842→0.5077 | 0.16844→0.16531 | ×0.947/×0.947 | 1317→418 | -2.39 | 0.12507→0.12405 | 1.57513→1.5823 | 0.11662→0.11497 | ×0.965/×0.968 | -2.55% | +0.45% |
| braid-macro-end | macro-end | 0.2165→0.21298 (-1.63%) | 0.08473→0.08417 | 0.347→0.33585 | 1.38957→1.38704 | 0.33691→0.33497 | 0.07172→0.0702 | ×0.959/×0.964 | 0→0 | -1.37 | 0.10873→0.10778 | 1.19366→1.19149 | 0.0445→0.04346 | ×0.966/×0.974 | -0.18% | -0.04% |
| chignon-macro-braid | macro-braid | 0.35001→0.33046 (-5.59%) | 0.13812→0.13708 | 0.75824→0.65241 | 1.66586→1.70605 | 0.4488→0.45359 | 0.17151→0.16896 | ×0.921/×0.922 | 1654→553 | -2.51 | 0.12287→0.1209 | 1.60755→1.61239 | 0.12478→0.12243 | ×0.957/×0.960 | -2.86% | +0.64% |
| braid-macro-braid | macro-braid | 0.20341→0.19982 (-1.76%) | 0.09454→0.09453 | 0.31955→0.31286 | 1.73501→1.72779 | 0.45344→0.44977 | 0.10969→0.1071 | ×0.958/×0.960 | 0→0 | -1.21 | 0.10216→0.10216 | 1.32805→1.32293 | 0.06503→0.06343 | ×0.979/×0.982 | -0.32% | -0.16% |
| chignon-macro-hairline | hairline | 0.31243→0.31142 (-0.32%) | 0.11779→0.11779 | 0.6484→0.64726 | 1.62272→1.61864 | 0.43662→0.43255 | 0.14789→0.14669 | ×0.997/×0.997 | 0→0 | +0.14 | 0.12336→0.12366 | 1.47733→1.47896 | 0.13671→0.13721 | ×1.002/×1.002 | -0.15% | -0.13% |
| high-ponytail-macro-hairline | hairline | 0.29391→0.29235 (-0.53%) | 0.08503→0.08452 | 0.62364→0.62068 | 1.47561→1.48335 | 0.38293→0.38405 | 0.11311→0.11388 | ×0.994/×0.993 | 0→0 | -0.64 | 0.12347→0.12358 | 1.38673→1.40096 | 0.12216→0.12494 | ×0.992/×0.991 | -0.21% | +0.21% |

**Honest read (translucency / colour)**: the numbers above are the measured direction —
if rim/tip luma and warmth rise while hair mean luma stays near ±3%, p05 is slightly
lifted and saturation/R/B stay near v21, that is **soft warm backlit edges/tips + a
slight shadow lift** (#4 slightly improved); if mean luma, R/B or saturation move
strongly or clipping rises, that is an **orange cast / over-bright / plastic-glow
regression** and must be reported as such. **Analytic approximation only**: no
ray-traced self-shadow, no real multiple scattering / transport, no HDRI, no
transmission through the full hair mass; thin-strand glow remains a shader lobe. #4
stays **Partial** (slightly improved or unchanged — judged honestly); 0/8, NOT
photorealistic. Check `chignon-back`, `chignon-macro-end`, `chignon-macro-hairline`,
`high-ponytail-closeup` and `v21-v22-sheet.jpg` for orange-cast / halo-glow reading.

## Flyaway / halo diagnostics (v21 → v22; 50 back/side/detail/macro-braid/macro-end/closeup frames)

**Scope**: 50 frames = 10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10
closeup (16 focus keys). Both sides are **decoded-JPEG pixels**: before = shipped
`v21/<key>.jpg` for the 30 base keys (10 back + 10 side + 10 closeup) and, for the other
20 keys (5 macro-braid + 5 macro-end + 10 detail), the committed **round-53 v21
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg`. **Silhouette annulus** (FIXED mask derived from the v22 hair mask,
applied to BOTH decoded JPEGs): body = v22 hair mask eroded by 16 px (Manhattan);
annulus = pixels within 60 px (Manhattan) of body but not body — thin strands, flyaways,
gaps and backdrop near the hair edge. **Thin coverage** = annulus px with
|luma − box_blur31(luma)| > 0.045; **annulus edge/HF** = mean |Δluma| right/down and
mean |luma − 3×3 mean| in the annulus. **Large-loop proxy** = 8-connected components of
the thin map inside the annulus (≥10 px kept; extent = max bbox width/height; large =
extent ≥150 px): components, large count, px in large components, max extent/px, p90
extent. **Hair-mask** coverage/luma/edge/HF/LC from the v21 snapshot → v22 raw
hair-mask. **PROXY ONLY — not a strand count, not a loop count**; use the relative
direction, not absolute truth. Descriptive; higher edge/HF is not a quality score.
The `chignon-back` annulus RLE is shipped in `recompute_guard`, so the annulus/loop
proxy is independently recomputed from the shipped `v21/` + `frames/` JPEGs (sips→BMP).

**Measured verdict (v21→v22)**: v21→v22 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v22 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v21 snapshot → v22 raw): ANNULUS (silhouette ring: body = v22 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 26.0255%→25.6778% (-0.3478 pp), thin px 2243437.0→2214818.0, edge ×0.9789/HF ×0.9789; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 10300.0→10542.0, large 188.0→191.0 (px 1188602.0→1159822.0, ×0.9758), max extent 1046.0→1032.0 px, max px 58538.0→57631.0, p90 extent 39.4→39.82 px; HAIR-MASK: coverage 21.9608%→21.9606% (-0.0002 pp), mean luma -2.0538%, edge ×0.962, HF ×0.9612. By group: back (n=10): annulus thin coverage 21.907%→21.47% (-0.437 pp), annulus edge ×0.9709/HF ×0.971; large-thin components 22.0→19.0 (px 122407.0→103714.0, ×0.8473); hair-mask coverage 10.893%→10.8899% (-0.003 pp), luma -3.2479%, edge ×0.945, HF ×0.9443; closeup (n=10): annulus thin coverage 24.4226%→24.3954% (-0.0273 pp), annulus edge ×0.9969/HF ×0.9966; large-thin components 47.0→51.0 (px 280198.0→288918.0, ×1.0311); hair-mask coverage 21.545%→21.5522% (0.0072 pp), luma -0.2508%, edge ×0.9941, HF ×0.9939; detail (n=10): annulus thin coverage 25.3756%→24.9654% (-0.4102 pp), annulus edge ×0.9734/HF ×0.9734; large-thin components 34.0→33.0 (px 182266.0→177005.0, ×0.9711); hair-mask coverage 21.3736%→21.3692% (-0.0044 pp), luma -3.336%, edge ×0.9407, HF ×0.9392; macro-braid (n=5): annulus thin coverage 25.1151%→24.1099% (-1.0051 pp), annulus edge ×0.9531/HF ×0.9537; large-thin components 18.0→20.0 (px 105330.0→104199.0, ×0.9893); hair-mask coverage 36.1566%→36.1446% (-0.012 pp), luma -4.1991%, edge ×0.9266, HF ×0.9247; macro-end (n=5): annulus thin coverage 35.5878%→35.0107% (-0.5771 pp), annulus edge ×0.973/HF ×0.9737; large-thin components 24.0→23.0 (px 220646.0→210667.0, ×0.9548); hair-mask coverage 37.4011%→37.3918% (-0.0093 pp), luma -2.6416%, edge ×0.9581, HF ×0.9581; side (n=10): annulus thin coverage 28.071%→27.9978% (-0.0733 pp), annulus edge ×0.9935/HF ×0.993; large-thin components 43.0→45.0 (px 277755.0→275319.0, ×0.9912); hair-mask coverage 19.2139%→19.2236% (0.0097 pp), luma -0.7735%, edge ×0.9918, HF ×0.9915.

**Totals (50 frames)**:

| metric | before v21 | after v22 | change |
|---|---|---|---|
| hair-mask coverage % | 21.9608 | 21.9606 | -0.0002 pp |
| hair mean luma | 0.2856 | 0.2798 | -2.05% |
| hair edge energy ratio | — | — | ×0.962 |
| hair HF energy ratio | — | — | ×0.961 |
| annulus thin coverage % (|luma−blur31|>0.045) | 26.0255 | 25.6778 | -0.35 pp |
| annulus thin px | 2243437.0 | 2214818.0 | -28619 |
| annulus edge / HF ratio | — | — | ×0.979 / ×0.979 |
| thin components (≥10 px) | 10300.0 | 10542.0 | +242 |
| large thin components (extent ≥150 px) | 188.0 | 191.0 | +3 |
| px in large thin components | 1188602.0 | 1159822.0 | -28780 (×0.98) |
| max thin-component extent px | 1046.0 | 1032.0 | -14 |
| max thin-component px | 58538.0 | 57631.0 | -907 |
| p90 thin-component extent px | 39.4 | 39.82 | +0.42 |

**By group**:

| group | frames | annulus thin % v21→v22 | annulus edge ratio | annulus HF ratio | large components v21→v22 | large px v21→v22 | max extent px v21→v22 | hair-mask cov % v21→v22 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 21.907→21.47 (-0.44 pp) | 0.971 | 0.971 | 22.0→19.0 | 122407.0→103714.0 | 574.0→618.0 | 10.893→10.8899 (-0.003 pp) | -3.25 | 0.945 | 0.944 |
| side | 10 | 28.071→27.9978 (-0.07 pp) | 0.994 | 0.993 | 43.0→45.0 | 277755.0→275319.0 | 782.0→800.0 | 19.2139→19.2236 (+0.010 pp) | -0.77 | 0.992 | 0.992 |
| detail | 10 | 25.3756→24.9654 (-0.41 pp) | 0.973 | 0.973 | 34.0→33.0 | 182266.0→177005.0 | 602.0→581.0 | 21.3736→21.3692 (-0.004 pp) | -3.34 | 0.941 | 0.939 |
| macro-braid | 5 | 25.1151→24.1099 (-1.01 pp) | 0.953 | 0.954 | 18.0→20.0 | 105330.0→104199.0 | 640.0→642.0 | 36.1566→36.1446 (-0.012 pp) | -4.20 | 0.927 | 0.925 |
| macro-end | 5 | 35.5878→35.0107 (-0.58 pp) | 0.973 | 0.974 | 24.0→23.0 | 220646.0→210667.0 | 1046.0→1032.0 | 37.4011→37.3918 (-0.009 pp) | -2.64 | 0.958 | 0.958 |
| closeup | 10 | 24.4226→24.3954 (-0.03 pp) | 0.997 | 0.997 | 47.0→51.0 | 280198.0→288918.0 | 800.0→799.0 | 21.545→21.5522 (+0.007 pp) | -0.25 | 0.994 | 0.994 |

**Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

| frame | group | annulus thin % v21→v22 | annulus edge ratio | annulus HF ratio | large components v21→v22 | large px v21→v22 | max extent v21→v22 | hair cov % v21→v22 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 26.1373→25.4395 (-0.70 pp) | 0.968 | 0.964 | 3→3 | 26607→26215 | 574→618 | 29.5625→29.5454 | -4.44 | 0.943 | 0.940 |
| braid-back | back | 17.6215→17.4939 (-0.13 pp) | 0.970 | 0.972 | 1→0 | 2114→0 | 176→137 | 4.3697→4.3614 | -1.19 | 0.978 | 0.981 |
| soft-waves-back | back | 24.6117→23.1331 (-1.48 pp) | 0.951 | 0.950 | 1→1 | 12540→8631 | 339→319 | 8.28→8.2791 | -3.28 | 0.941 | 0.942 |
| curly-back | back | 26.8067→26.8167 (+0.01 pp) | 0.993 | 0.993 | 3→2 | 19498→12835 | 374→259 | 17.3315→17.3253 | -1.84 | 0.988 | 0.990 |
| chignon-side | side | 25.6729→25.5934 (-0.08 pp) | 0.999 | 0.999 | 3→4 | 20875→24633 | 430→433 | 14.2211→14.2409 | -0.39 | 1.000 | 0.999 |
| braid-side | side | 25.0831→25.2684 (+0.19 pp) | 1.001 | 1.002 | 3→4 | 21647→23408 | 650→650 | 13.0137→13.0126 | -0.46 | 1.001 | 1.001 |
| curly-side | side | 40.7472→40.4493 (-0.30 pp) | 0.986 | 0.984 | 2→2 | 61394→60060 | 782→800 | 27.5116→27.506 | -1.18 | 0.980 | 0.980 |
| chignon-detail | detail | 35.3869→34.2207 (-1.17 pp) | 0.964 | 0.964 | 4→6 | 38176→38660 | 504→466 | 37.3449→37.3139 | -2.60 | 0.953 | 0.950 |
| soft-waves-detail | detail | 26.7258→25.3923 (-1.33 pp) | 0.958 | 0.956 | 4→2 | 15132→8489 | 213→193 | 21.8278→21.8204 | -4.25 | 0.928 | 0.926 |
| chignon-macro-end | macro-end | 37.5719→36.4693 (-1.10 pp) | 0.962 | 0.963 | 4→4 | 50913→47724 | 1046→1032 | 48.7337→48.7066 | -3.87 | 0.951 | 0.948 |
| braid-macro-end | macro-end | 25.8086→25.5667 (-0.24 pp) | 0.961 | 0.963 | 4→3 | 19862→17564 | 645→506 | 8.8778→8.8749 | -1.61 | 0.968 | 0.970 |
| chignon-macro-braid | macro-braid | 29.2138→27.9179 (-1.30 pp) | 0.955 | 0.955 | 3→4 | 30138→30870 | 640→642 | 34.782→34.7581 | -5.57 | 0.924 | 0.922 |
| braid-macro-braid | macro-braid | 20.8587→20.5007 (-0.36 pp) | 0.969 | 0.970 | 4→5 | 14208→19946 | 582→590 | 16.5614→16.552 | -1.77 | 0.966 | 0.967 |
| chignon-closeup | closeup | 24.0894→24.2592 (+0.17 pp) | 1.009 | 1.012 | 2→3 | 21354→22787 | 333→333 | 15.1083→15.1127 | -0.10 | 1.001 | 1.001 |
| high-ponytail-closeup | closeup | 21.441→21.5102 (+0.07 pp) | 0.997 | 0.997 | 5→5 | 24534→24395 | 414→298 | 14.38→14.3899 | -0.10 | 0.998 | 0.998 |
| braid-detail | detail | 16.6737→16.4896 (-0.18 pp) | 0.974 | 0.975 | 1→1 | 2166→2174 | 187→186 | 7.1092→7.1009 | -1.24 | 0.976 | 0.978 |

**Honest read (flyaway/halo)**: the large-thin-component proxy and annulus thin/edge/HF
totals above are the measured direction — if large components / large px / max extent
fall while annulus thin coverage and hair-mask coverage rise, that is **fewer big wire
loops + more fine halo strands** (a modest #3 improvement); if the loop proxy does not
fall, or halo coverage is unchanged, say so. **PROXY ONLY**: thin components include
flyaway/halo dashes, specular edges and JPEG/DCT texture, so absolute counts are not
strand counts; same annulus mask both sides keeps the comparison consistent. **Flyaways
remain thin ribbon strips/sparse wisps, not a full fibre halo/frizz cloud**; natural
strays can be lost where loops were tamed — check `chignon-back` / back / side frames
and `v21-v22-sheet.jpg` for sparse-stick or bald-silhouette reading. #3 stays **Partial**
(improved or unchanged — judged honestly); 0/8, NOT photorealistic.

## Fringe / hairline diagnostics (v21 → v22; 2 hairline macros × 3 fixed JPEG ROIs)

**Scope**: 6 fixed JPEG-domain ROIs on `chignon-macro-hairline` and
`high-ponytail-macro-hairline`: the existing **hairline ROI** (same rects as
`scalp_coverage`: chignon 430,730–1280,1010; high-ponytail 450,640–1300,980), a
**fringe band** (hairline transition + upper forehead where fringe strands drape:
chignon 470,860–1260,980; high-ponytail 480,780–1280,920) and a **mid-forehead clean
band** (chignon 500,980–1240,1070; high-ponytail 500,920–1260,1040 — fringe may or may
not reach it; reported honestly). before = decoded `v21/<key>.jpg`, after = decoded
`frames/` JPEGs (same decoder). Per ROI: bright_pink / skin_bright / dark_hair class
counts (same thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean
|Δluma| over right/down neighbour pairs, **3×3 Laplacian energy** = mean
|4L−neighbours| over interior pixels. Hairline hair-mask coverage / luma / edge / HF
come from the v21 snapshot → v22 raw hair-mask. **Central-face box** (640,640–1060,900
at 1920×1080: eyes/nose/mouth/cheeks, below the brows — forehead above may receive fringe strands) MAD on the 10 closeup frames: face/eyes must be untouched. Descriptive
only; not a perceptual score.

**Measured verdict (v21→v22)**: v21→v22 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 246206→246215 px (-0.0037% red.), 46.7184%→46.7201% of ROI (Δ0.0017 pp), skin 31.8524%→31.575%, dark hair 29.4691%→29.8271% (Δ0.358 pp), mean luma 0.42→0.4183 (-0.4%); hairline edge ×0.9936, 3×3 Laplacian ×0.9938; per key: chignon-hairline bright-pink 122103→122044 (+0.0% red.), pct 51.30%→51.28%, dark 26.79%→27.10%, edge ×0.991, Lap ×0.991; high-ponytail-hairline bright-pink 124103→124171 (-0.1% red.), pct 42.94%→42.97%, dark 31.67%→32.07%, edge ×0.995, Lap ×0.996; FRINGE BAND dark 36183→37074 px (+2.5%), mean luma -0.4%, edge ×0.993, Lap ×0.9935; MID-FOREHEAD CLEAN BAND dark 971→1008 px (+3.8% — report honestly; may rise if fringe reaches it), edge ×0.9985; hairline hair-mask coverage 39.3913%→39.401% (0.0097 pp), hair luma -0.429%, hair edge ×0.9947, HF ×0.994; central-face box (10 closeup frames): MAD luma 0.099/255 (max 0.468), px>8 0.080% (max 0.316%), mean luma 0.5724→0.5723 — face/eyes untouched if ~0.

**ROI results** (decoded-JPEG pixels):

| ROI | group | bright-pink px v21→v22 | bright-pink % v21→v22 | skin % v21→v22 | dark hair % v21→v22 | mean luma v21→v22 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 68575→68266 (-309) | 72.3365→72.0105 (-0.33 pp) | 53.9367→53.539 | 11.2205→11.5042 (+0.28 pp) | 0.513→0.5113 (-0.3%) | 0.991 | 0.992 |
| chignon-hairline | hairline | 122103→122044 (-59) | 51.3038→51.279 (-0.02 pp) | 36.5261→36.0718 | 26.792→27.1004 (+0.31 pp) | 0.436→0.434 (-0.5%) | 0.991 | 0.991 |
| chignon-mid-forehead | mid-forehead | 65725→65735 (+10) | 98.6862→98.7012 (+0.01 pp) | 93.3604→93.3423 | 0.1021→0.1066 (+0.00 pp) | 0.6345→0.6345 (+0.0%) | 1.004 | 1.003 |
| high-ponytail-fringe-band | fringe-band | 60943→60840 (-103) | 54.4134→54.3214 (-0.09 pp) | 32.2259→32.0393 | 22.8089→23.3643 (+0.56 pp) | 0.4381→0.4363 (-0.4%) | 0.995 | 0.995 |
| high-ponytail-hairline | hairline | 124103→124171 (+68) | 42.9422→42.9657 (+0.02 pp) | 28.0035→27.8716 | 31.6737→32.0727 (+0.40 pp) | 0.404→0.4025 (-0.4%) | 0.995 | 0.996 |
| high-ponytail-mid-forehead | mid-forehead | 86521→86554 (+33) | 94.8695→94.9057 (+0.04 pp) | 85.6151→85.4814 | 0.9901→1.0274 (+0.04 pp) | 0.612→0.6116 (-0.1%) | 0.996 | 0.995 |

**Group totals (2 hairline macros each)**:

| group | ROIs | bright-pink px v21→v22 | reduction | bright-pink % v21→v22 | dark hair px v21→v22 | dark % v21→v22 | mean luma v21→v22 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|---|
| hairline | 2 | 246206→246215 (+9) | -0.0% | 46.7184→46.7201 (+0.00 pp) | 155302→157189 (+1887) | 29.4691→29.8271 (+0.36 pp) | 0.42→0.4183 (-0.0017) | 0.994 | 0.994 |
| fringe-band | 2 | 129518→129106 (-412) | +0.3% | 62.6296→62.4304 (-0.20 pp) | 36183→37074 (+891) | 17.4966→17.9275 (+0.43 pp) | 0.4756→0.4738 (-0.0018) | 0.993 | 0.994 |
| mid-forehead | 2 | 152246→152289 (+43) | -0.0% | 96.4804→96.5076 (+0.03 pp) | 971→1008 (+37) | 0.6153→0.6388 (+0.02 pp) | 0.6233→0.6231 (-0.0002) | 0.999 | 0.998 |

**Hairline hair-mask (2 macros, raw)**: coverage 39.3913%→39.401% (+0.01 pp); hair mean luma -0.4%; edge ×0.995, HF ×0.994, LC ×0.994.

**Central-face box (10 closeup frames, 640–1060 × 640–900: eyes/nose/mouth/cheeks)**: MAD luma 0.0993/255 (max 0.4679), MAD RGB 0.1181/255, px>8 0.08% (max 0.3159%), max luma diff 42.1014/255, mean luma 0.5724→0.5723 — face/eyes untouched when ~0.

**Honest read (fringe)**: hairline pink — hairline-ROI bright-pink -0.0% relative (task-231 target ≥8–15%);
the fringe band dark/tone and the mid-forehead clean band show where the strands actually
drape — if the clean forehead band (mid-forehead) rises, that is reported as fringe reaching lower on the
forehead (not a zero-change claim); if it stays flat, the fringe is confined to the
hairline/upper forehead. The added hair pixels are real geometry but still **thin ribbon
strips / sparse wisps**, not a full feathered fringe/volume; check the hairline macro and
`v21-v22-sheet.jpg` / `hairline-contact-sheet.jpg` for wig/cap/over-dark or sparse-stick
reading. Hairline/parting geometry is unchanged; #2 hairline stays **Partial** (improved
only if the measured pink drop + edge/Laplacian + visual plausibility support it);
still **0/8, NOT photorealistic**.

## Lighting / highlight diagnostics (v21 → v22 re-baseline; 49 macro/back/detail/closeup frames; task-228 lighting retained, task-231 fringe added)

**Scope**: 49 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 back + 10 detail + 10 closeup. Both sides are **decoded-JPEG pixels**:
before = shipped `v21/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part +
2 crown + 2 hairline) and, for the other 20 keys (5 macro-braid + 5 macro-end + 10
detail), the committed **round-53 v21 frames** (same q91/q83;
numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
all 49. **Hair-mask stats** use the v22 hair-only/flat mask applied to both sides
(task-231 changes lighting only, so the mask applies to both); **composite** = whole
frame (no mask). Fields: mean/p50/p95/p99 luma, luma std, highlight clipping counts/pct
>0.85/>0.90/>0.95, top-5%/top-1% mean luma, highlight-band width (p99−p95), **hi-band
edge** = mean |Δluma| over right/down neighbour pairs where both pixels are in the top-10%
luma band (lower = softer highlight stripes), edge/HF/8×8 local contrast, mean saturation.
Descriptive only; not a perceptual score.

**Measured verdict (v21→v22)**: v21→v22 lighting/highlight over 49 frames (19 macro + 10 back + 10 detail + 10 closeup; decoded-JPEG pixels, hair mask = v22 mask): hair-mask mean luma 0.2918→0.2859 (-2.0%), p95 0.5197→0.4981, p99 0.6137→0.5839, luma std 0.1222→0.1164 (x0.953), highlight >0.90 73→22 px (0.009%→0.003%), >0.95 1→0 px (0.000%→0.000%), top5% mean 0.5774→0.5505 (-4.7%), hi-band width p99−p95 0.0940→0.0857, hi-band edge (softness) 0.04280→0.03820 (x0.892), edge x0.963, HF x0.963, LC x0.961, mean saturation 0.3635→0.3651; composite (whole frame, same 49 keys): mean luma 0.2275→0.2259 (-0.7%), p95 0.4360→0.4277, p99 0.5367→0.5183, >0.90 73→23 px, hi-band edge 0.02880→0.02550 (x0.885), edge x0.969, HF x0.964. By group: back (n=10): mean luma 0.2668→0.2581 (-3.3%), p95 0.4279→0.3950, >0.90 34→1 px (0.006%→0.000%), hi-band edge 0.05320→0.04450 (x0.837), edge x0.948, HF x0.945; closeup (n=10): mean luma 0.3867→0.3858 (-0.2%), p95 0.7175→0.7175, >0.90 2→2 px (0.000%→0.000%), hi-band edge 0.00400→0.00400 (x1.000), edge x0.995, HF x0.993; detail (n=10): mean luma 0.2505→0.2421 (-3.4%), p95 0.4153→0.3850, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.05910→0.05000 (x0.846), edge x0.943, HF x0.942; macro (n=19): mean luma 0.2767→0.2709 (-2.1%), p95 0.5189→0.4965, >0.90 168→55 px (0.020%→0.007%), hi-band edge 0.04920→0.04670 (x0.949), edge x0.966, HF x0.968.

**Hair-mask totals (49 frames)**:

| metric | before v21 | after v22 | change |
|---|---|---|---|
| mean luma | 0.2918 | 0.2859 | -2.0% |
| p95 luma | 0.5197 | 0.4981 | -0.0216 |
| p99 luma | 0.6137 | 0.5839 | -0.0298 |
| luma std | 0.1222 | 0.1164 | ×0.953 |
| highlight >0.90 px | 73.0 | 22.0 | -51 px (0.009%→0.0027%) |
| highlight >0.95 px | 1.0 | 0.0 | -1 px (0.0001%→0.0001%) |
| top-5% mean luma | 0.5774 | 0.5505 | -4.7% |
| highlight-band width p99−p95 | 0.094 | 0.0857 | -0.0083 |
| hi-band edge (softness; lower=softer) | 0.0428 | 0.0382 | ×0.892 |
| edge energy | 0.0517 | 0.0498 | ×0.963 |
| HF energy | 0.0355 | 0.0342 | ×0.963 |
| 8×8 local contrast | 0.0567 | 0.0545 | ×0.961 |
| mean saturation | 0.3635 | 0.3651 | +0.0016 |

**Composite whole-frame (49 keys)**: mean luma 0.2275→0.2259 (-0.7%); p95 0.436→0.4277; p99 0.5367→0.5183; luma std 0.1065→0.1038 (×0.975); >0.90 73.0→23.0 px (0.0035%→0.0011%); >0.95 1.0→1.0 px; top-5% mean 0.4979→0.4834 (-2.9%); hi-band edge 0.0288→0.0255 (×0.885); edge ×0.969, HF ×0.964.

By group (hair-mask):

| group | frames | mean luma v21→v22 | p95 v21→v22 | p99 v21→v22 | luma std ratio | >0.90 px v21→v22 | >0.95 px v21→v22 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 0.2767→0.2709 (-2.1%) | 0.5189→0.4965 | 0.6186→0.5945 | 0.950 | 168.0→55.0 | 1.0→0.0 | -4.1 | 0.949 | 0.966 | 0.968 |
| back | 10 | 0.2668→0.2581 (-3.3%) | 0.4279→0.395 | 0.5373→0.4871 | 0.900 | 34.0→1.0 | 0.0→0.0 | -8.8 | 0.837 | 0.948 | 0.945 |
| detail | 10 | 0.2505→0.2421 (-3.4%) | 0.4153→0.385 | 0.5433→0.4936 | 0.908 | 0.0→0.0 | 0.0→0.0 | -8.6 | 0.846 | 0.943 | 0.942 |
| closeup | 10 | 0.3867→0.3858 (-0.2%) | 0.7175→0.7175 | 0.751→0.7508 | 1.000 | 2.0→2.0 | 2.0→2.0 | -0.0 | 1.000 | 0.995 | 0.993 |

**Focus frames** (lighting question; full 49 in `lighting_diagnostics.results`):

| frame | group | hair mean luma v21→v22 | Δ% | p95 v21→v22 | p99 v21→v22 | luma std ratio | >0.90 px v21→v22 | >0.95 px v21→v22 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio | composite mean Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-macro-part | macro | 0.2429→0.2425 | -0.2 | 0.4733→0.4724 | 0.5733→0.5699 | 0.993 | 21→6 | 0→0 | -0.8 | 0.999 | 1.004 | 1.004 | -0.13 |
| chignon-macro-end | macro | 0.3128→0.3006 | -3.9 | 0.7869→0.7438 | 0.8661→0.848 | 0.924 | 1317→418 | 3→1 | -3.0 | 1.233 | 0.947 | 0.947 | -2.54 |
| braid-macro-braid | macro | 0.2034→0.1998 | -1.8 | 0.3195→0.3129 | 0.3866→0.3595 | 0.953 | 0→0 | 0→0 | -5.1 | 0.760 | 0.958 | 0.960 | -0.31 |
| braid-macro-end | macro | 0.2165→0.213 | -1.6 | 0.347→0.3359 | 0.453→0.4219 | 0.963 | 0→0 | 0→0 | -5.7 | 0.825 | 0.959 | 0.964 | -0.15 |
| chignon-closeup | closeup | 0.4074→0.4071 | -0.1 | 0.7341→0.7349 | 0.7643→0.7643 | 1.000 | 0→0 | 0→0 | +0.1 | 1.029 | 1.001 | 1.002 | -0.04 |
| high-ponytail-macro-hairline | macro | 0.2939→0.2923 | -0.5 | 0.6236→0.6207 | 0.6781→0.6753 | 0.993 | 0→0 | 0→0 | -0.5 | 0.984 | 0.994 | 0.993 | -0.19 |
| soft-waves-macro-end | macro | 0.2525→0.2492 | -1.3 | 0.3573→0.3464 | 0.4744→0.4503 | 0.962 | 0→0 | 0→0 | -4.6 | 0.907 | 0.971 | 0.974 | -0.65 |
| curly-macro-braid | macro | 0.2224→0.2177 | -2.1 | 0.3263→0.3186 | 0.3953→0.3721 | 0.953 | 0→0 | 0→0 | -4.5 | 0.817 | 0.967 | 0.970 | -0.97 |
| chignon-back | back | 0.3402→0.3249 | -4.5 | 0.7323→0.6359 | 0.8533→0.8077 | 0.877 | 340→13 | 0→0 | -8.9 | 1.088 | 0.947 | 0.944 | -1.94 |
| braid-back | back | 0.2274→0.2247 | -1.2 | 0.3298→0.3254 | 0.3826→0.3642 | 0.971 | 0→0 | 0→0 | -3.5 | 0.793 | 0.980 | 0.982 | -0.05 |
| soft-waves-back | back | 0.2901→0.2806 | -3.3 | 0.4332→0.3867 | 0.5651→0.5124 | 0.882 | 0→0 | 0→0 | -9.5 | 0.873 | 0.941 | 0.942 | -0.39 |
| chignon-macro-braid | macro | 0.35→0.3305 | -5.6 | 0.7582→0.6524 | 0.8661→0.8367 | 0.862 | 1654→553 | 11→1 | -7.4 | 1.209 | 0.921 | 0.922 | -2.88 |
| soft-waves-detail | detail | 0.2941→0.2816 | -4.3 | 0.471→0.4231 | 0.6032→0.5485 | 0.873 | 0→0 | 0→0 | -9.4 | 0.939 | 0.930 | 0.927 | -1.32 |
| high-ponytail-closeup | closeup | 0.4063→0.4059 | -0.1 | 0.733→0.733 | 0.7643→0.7643 | 1.000 | 0→0 | 0→0 | +0.0 | 0.998 | 0.998 | 0.998 | -0.04 |
| braid-closeup | closeup | 0.43→0.4295 | -0.1 | 0.7318→0.7318 | 0.761→0.761 | 1.000 | 3→3 | 3→3 | +0.0 | 1.000 | 0.997 | 0.997 | -0.04 |
| curly-closeup | closeup | 0.3614→0.36 | -0.4 | 0.7106→0.7106 | 0.7453→0.7453 | 1.000 | 3→3 | 2→2 | -0.0 | 1.000 | 0.991 | 0.989 | -0.16 |

**Honest read (lighting — round-55 containment/saturation re-baseline, not a new lighting change)**: task-228
lighting is unchanged; the v21→v22 deltas are mostly the round-55 surgical white-wisp follow-up (thin/fringe-only sheen/tone + long-arc contrast compensation)
calibration (deeper shadows / brighter highlights) plus retained fringe strands adding
fine hair edges/coverage locally at the hairline/temple. Measured: hair mean luma
-2.0%, p95 0.5197→0.4981, p99 0.6137→0.5839, luma std ×0.953,
hi-band edge ×0.892, edge/HF ×0.963/×0.963, >0.90 73.0→22.0 px; composite mean -0.7%, edge ×0.969, HF ×0.964, hi-band edge ×0.885.
The hi-band edge/hi-band width (the highlight band = top-10% luma pixels) rise slightly because the fringe adds hair-strand detail
in the hairline/forehead frames — **not** because lighting got harder: task-228's own
evidence is round 45 (hi-band edge ×0.944, edge/HF ×0.956/×0.960, mean +0.1%).
**Still analytic shader lighting only: no HDRI, no area-light shadow maps, no GI,
no strand self-shadow / multiple scattering, no ray-traced lens** → #7 lighting
Partially improved (task-228), #4 shadow/translucency unchanged Partial; 0/8. Higher
edge/HF is not a quality score. Fringe/escape/wisp/scalp/dark/strand are re-measured
in the following sections.

## Escape / silhouette diagnostics (v21 → v22; 39 macro/back/detail frames; task-228 layer retained)

**Scope**: 39 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail` (hair-only lower detail).
`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats (Rec.709 mean luma; edge energy; HF energy; 8×8 local contrast) — before
from `v21/frame_stats.json` snapshot, after from v22 (same raw-RGBA domain for both).
`composite` = whole-frame `image_stats` on decoded JPEGs: after from shipped `frames/`
for all 39; before from shipped `v21/<key>.jpg` for the 19 keys with kept v21 before-
frames (10 back + 5 macro-part + 2 crown + 2 hairline) and, for the other 20 keys
(5 macro-braid + 5 macro-end + 10 detail), from the committed **round-53 v21 frames**
(same q91/q83; decoded JPEG numbers only; the 20 JPEGs are
not shipped — budget): those keys are listed in `side_render_before_keys` and their
`before_source` says so. Composite includes backdrop/skin; descriptive only.

**Measured verdict (v21→v22)**: v21→v22 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.16%→28.16% (-0.0% relative, -0.00 pp); hair-mask mean luma -2.7%, edge-energy ratio 0.957, HF ratio 0.956, 8x8 local-contrast ratio 0.951; composite (39 keys with before/after): mean luma -0.9%, edge ratio 0.957, HF ratio 0.957; by group: back (n=10) coverage 10.89%→10.89% (-0.0%), edge ratio 0.947, HF ratio 0.947; detail (n=10) coverage 21.37%→21.37% (-0.0%), edge ratio 0.942, HF ratio 0.941; macro (n=19) coverage 40.83%→40.82% (-0.0%), edge ratio 0.969, HF ratio 0.968. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.

**Totals (39 frames)**: hair-mask coverage **28.1637%→28.1606%** (-0.0% relative, -0.00 pp); hair mean luma 0.2673→0.2601 (-2.7%); hair edge-energy ratio **0.957**, HF ratio **0.956**, 8×8 local-contrast ratio 0.951; composite (39 keys): mean luma 0.2200→0.2181 (-0.89%), edge ratio **0.957**, HF ratio **0.957**, local-contrast ratio 0.954.

By group:

| group | frames | hair coverage % v21→v22 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 40.8274→40.8248 (-0.0%) | -2.1 | 0.969 | 0.968 | 0.965 | -1.03 | 0.965 | 0.965 |
| back | 10 | 10.893→10.8899 (-0.0%) | -3.2 | 0.947 | 0.947 | 0.941 | -0.52 | 0.953 | 0.954 |
| detail | 10 | 21.3736→21.3692 (-0.0%) | -3.3 | 0.942 | 0.941 | 0.936 | -0.93 | 0.946 | 0.945 |

**Focus frames** (escape/silhouette question):

| frame | group | hair coverage % v21→v22 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio | before source |
|---|---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.5614→16.552 (-0.01 pp) | -1.8 | 0.966 | 0.967 | 0.959 | -0.31 | 0.956 | 0.959 | v21 side render |
| braid-macro-end | macro | 8.8778→8.8749 (-0.00 pp) | -1.6 | 0.968 | 0.970 | 0.958 | -0.15 | 0.945 | 0.947 | v21 side render |
| soft-waves-macro-braid | macro | 48.5552→48.5495 (-0.01 pp) | -6.3 | 0.881 | 0.876 | 0.873 | -3.72 | 0.868 | 0.869 | v21 side render |
| soft-waves-macro-end | macro | 34.7906→34.7945 (+0.00 pp) | -1.3 | 0.975 | 0.976 | 0.964 | -0.65 | 0.961 | 0.961 | v21 side render |
| curly-macro-braid | macro | 43.5427→43.5312 (-0.01 pp) | -2.1 | 0.972 | 0.973 | 0.965 | -0.97 | 0.967 | 0.969 | v21 side render |
| chignon-macro-braid | macro | 34.782→34.7581 (-0.02 pp) | -5.6 | 0.924 | 0.922 | 0.919 | -2.88 | 0.923 | 0.924 | v21 side render |
| chignon-macro-end | macro | 48.7337→48.7066 (-0.03 pp) | -3.9 | 0.951 | 0.948 | 0.943 | -2.54 | 0.947 | 0.946 | v21 side render |
| wolf-cut-macro-braid | macro | 37.3417→37.3324 (-0.01 pp) | -3.9 | 0.904 | 0.900 | 0.899 | -1.92 | 0.900 | 0.902 | v21 side render |
| soft-waves-back | back | 8.28→8.2791 (-0.00 pp) | -3.3 | 0.941 | 0.942 | 0.927 | -0.39 | 0.943 | 0.945 | v21/ JPEG |
| soft-waves-detail | detail | 21.8278→21.8204 (-0.01 pp) | -4.3 | 0.928 | 0.926 | 0.916 | -1.32 | 0.933 | 0.930 | v21 side render |
| chignon-back | back | 29.5625→29.5454 (-0.02 pp) | -4.4 | 0.943 | 0.940 | 0.937 | -1.94 | 0.948 | 0.946 | v21/ JPEG |
| chignon-detail | detail | 37.3449→37.3139 (-0.03 pp) | -2.6 | 0.953 | 0.950 | 0.945 | -1.32 | 0.953 | 0.950 | v21 side render |
| high-ponytail-back | back | 3.8207→3.8189 (-0.00 pp) | -2.2 | 0.958 | 0.956 | 0.951 | -0.10 | 0.968 | 0.964 | v21/ JPEG |
| high-ponytail-detail | detail | 7.6125→7.6132 (+0.00 pp) | -3.0 | 0.949 | 0.947 | 0.945 | -0.30 | 0.954 | 0.952 | v21 side render |
| sleek-long-back | back | 10.3331→10.3356 (+0.00 pp) | -2.8 | 0.966 | 0.967 | 0.961 | -0.30 | 0.967 | 0.970 | v21/ JPEG |
| curly-back | back | 17.3315→17.3253 (-0.01 pp) | -1.8 | 0.988 | 0.990 | 0.981 | -0.39 | 0.985 | 0.987 | v21/ JPEG |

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
(identical/near-identical to v21; no regression) — the escape layer does not change the
hairline-pink/wisp-band diagnostics. Higher edge/HF is not a quality score; composite
includes backdrop/skin.

## Wisp / hairline diagnostics (v21 → v22; task-228 long-wisp layer retained)

6 wisp-band proxy ROIs (1920×1080) on the 2 hairline macros — skin-dominated bands
where long wisps crossing the hairline show as dark marks on pale skin, plus the
hairline-crossing band. Classes as `scalp_coverage` (bright_pink / broad skin_bright /
dark_hair luma<0.28); **wisp proxy** = luma<0.40 px, 4-connected components (≥2 px),
longest horizontal run. **A dark-mark coverage/component proxy, NOT a wisp count**
(hair fringe, stubble and occlusion contribute). before = decoded v21 `v21/`, after =
decoded v22 `frames/` (both JPEG-decoded, same decoder).

**Measured verdict (v21→v22)**: v21→v22 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 34747→36317 (1570), wisp coverage 10.1644%→10.6237% (0.4593 pp), components 2890→2887 (-3), longest horizontal wisp run 55→55 px, dark<0.28 3.0987%→3.2075% (0.1088 pp), bright-pink 87.6259%→88.4303% (0.8044 pp), mean luma 0.5795→0.5777 (-0.0018); hairline macros: bright-pink mean 47.1%→47.1% (+0.0 pp), dark hair/stubble/wisp 29.2%→29.6% (+0.4 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

**Fringe re-baseline (round 51; geometry from round-46 task-231)**: task-231 adds the feathered fringe geometry (1,000
forward/down-draping strands at the front hairline/temple; 1,950 root long wisps + 700
baby hairs retained). The wisp-band proxy counts dark marks on skin, so hairline-crossing
and temple bands rise strongly and the 2 clean-forehead bands also rise (the fringe
drapes over the forehead) — **reported honestly, no zero-change claim**. NOT new
root-wisp geometry: the change is the fringe layer's strands crossing these bands.
wisp<0.40 px 34747→36317, components 2890→2887.

| wisp-band ROI | group | px | wisp<0.40 px v21→v22 | wisp % v21→v22 | components v21→v22 | longest run px | dark<0.28 % v21→v22 | bright-pink % v21→v22 | mean luma v21→v22 |
|---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-forehead | forehead | 87400 | 1368→1459 (+91) | 1.5652→1.6693 (+0.10 pp) | 220→226 (+6) | 17→17 | 0.0469→0.0606 | 97.968→98.2677 | 0.6287→0.6281 |
| high-ponytail-hairline-forehead | forehead | 86100 | 3426→3578 (+152) | 3.9791→4.1556 (+0.18 pp) | 443→433 (-10) | 37→37 | 0.4878→0.5238 | 94.6109→95.1498 | 0.6113→0.6105 |
| chignon-hairline-temple-right | temple | 25600 | 4405→5117 (+712) | 17.207→19.9883 (+2.78 pp) | 572→578 (+6) | 10→12 | 0.6367→0.8828 | 73.625→77.7266 | 0.4961→0.4849 |
| high-ponytail-hairline-temple-right | temple | 13750 | 3339→3616 (+277) | 24.2836→26.2982 (+2.01 pp) | 460→457 (-3) | 8→11 | 3.1491→3.6291 | 55.6→63.4255 | 0.4701→0.4622 |
| chignon-hairline-crossing | hairline-crossing | 55000 | 10257→10334 (+77) | 18.6491→18.7891 (+0.14 pp) | 383→393 (+10) | 55→55 | 9.2527→9.3182 | 81.1145→80.9545 | 0.548→0.5477 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 11952→12213 (+261) | 16.1514→16.5041 (+0.35 pp) | 812→800 (-12) | 28→28 | 6.0095→6.2311 | 82.9176→82.8986 | 0.5572→0.556 |

- **All 6 wisp-band ROIs** (6 ROIs): wisp px 34747→36317 (+1570), coverage 10.1644%→10.6237% (+0.46 pp), components 2890→2887 (-3), dark<0.28 3.0987%→3.2075%, bright-pink 87.6259%→88.4303%, mean luma 0.5795→0.5777.
- **Forehead bands** (2 ROIs): wisp px 4794→5037 (+243), coverage 2.7631%→2.9032% (+0.14 pp), components 663→659 (-4), dark<0.28 0.2657%→0.2905%, bright-pink 96.302%→96.7205%, mean luma 0.6201→0.6194.
- **Temple bands** (2 ROIs): wisp px 7744→8733 (+989), coverage 19.6798%→22.1931% (+2.51 pp), components 1032→1035 (+3), dark<0.28 1.5146%→1.8424%, bright-pink 67.3266%→72.7294%, mean luma 0.487→0.477.
- **Hairline-crossing bands** (2 ROIs): wisp px 22209→22547 (+338), coverage 17.2163%→17.4783% (+0.26 pp), components 1195→1193 (-2), dark<0.28 7.3922%→7.5473%, bright-pink 82.1488%→82.0698%, mean luma 0.5533→0.5525.

**Hairline / macro-part / crown coverage (`hairline_roi_cov`, from `scalp_coverage`)**:

| key | group | bright-pink % v21→v22 | dark hair/stubble/wisp % v21→v22 | mean luma v21→v22 |
|---|---|---|---|---|
| chignon-macro-hairline | hairline | 51.3→51.28 | 26.79→27.1 | 0.436→0.434 |
| high-ponytail-macro-hairline | hairline | 42.94→42.97 | 31.67→32.07 | 0.404→0.4025 |
| chignon-macro-part | parting | 25.38→24.67 | 19.43→19.74 | 0.4206→0.42 |
| braid-macro-part | parting | 22.85→22.57 | 17.03→17.41 | 0.4134→0.4128 |
| chignon-crown | crown-parting-view | 29.3→28.26 | 13.85→14.03 | 0.4369→0.4366 |
| sleek-long-macro-crown | crown | 0.66→0.71 | 21.74→22.29 | 0.3872→0.3862 |
| bubble-ponytail-macro-crown | crown | 1.57→1.51 | 54.14→54.41 | 0.3043→0.3035 |

Round-43 long wisps (1,950, root-anchored at hairline/temple/parting/crown) are retained;
round 44 adds mid-guide escape strands. Wisp-band proxy counts dark marks/components,
not wisps; a rise can also come from fringe/stubble/occlusion — coverage proxy only.

## Strand-density / coverage diagnostics (v21 → v22; 19 macro frames)

`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats; before = `v21/frame_stats.json` snapshot, after = v22. Composite =
whole-frame `image_stats` on decoded JPEGs (before `v21/<key>.jpg`, after
`frames/<key>.jpg`) for the 9 macro keys with kept v21 before-frames.

**Measured verdict (v21→v22)**: v21→v22 over 19 macro frames: hair-mask coverage mean 40.83%→40.82% (-0.0% relative, -0.00 pp); hair-mask mean luma -2.1%, edge-energy ratio 0.969, HF ratio 0.968, 8x8 local-contrast ratio 0.965; composite whole-frame (9 keys with shipped v10 JPEGs): mean luma -0.4%, edge ratio 0.996, HF ratio 0.995. Per-view coverage: macro-braid 36.16%→36.14% (-0.0%); macro-crown 21.05%→21.06% (+0.0%); macro-end 37.40%→37.39% (-0.0%); macro-hairline 39.39%→39.40% (+0.0%); macro-part 57.41%→57.41% (+0.0%). Coverage counts hair-mask pixels only (hair-only render vs flat clear colour); it is a coverage proxy, not a strand count. Higher edge/HF is not a quality score — it reflects more/denser thinner strip boundaries plus grain.

| macro key | hair-mask coverage % v21→v22 | Δpp | hair mean luma v21→v22 | hair edge ratio | hair HF ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | 16.5614→16.552 | -0.009 | 0.2034→0.1998 | 0.966 | 0.967 | n/a | n/a | n/a |
| soft-waves-macro-braid | 48.5552→48.5495 | -0.006 | 0.2903→0.2721 | 0.881 | 0.876 | n/a | n/a | n/a |
| curly-macro-braid | 43.5427→43.5312 | -0.011 | 0.2221→0.2175 | 0.972 | 0.973 | n/a | n/a | n/a |
| chignon-macro-braid | 34.782→34.7581 | -0.024 | 0.3498→0.3303 | 0.924 | 0.922 | n/a | n/a | n/a |
| wolf-cut-macro-braid | 37.3417→37.3324 | -0.009 | 0.3347→0.3218 | 0.904 | 0.900 | n/a | n/a | n/a |
| braid-macro-end | 8.8778→8.8749 | -0.003 | 0.2169→0.2134 | 0.968 | 0.970 | n/a | n/a | n/a |
| soft-waves-macro-end | 34.7906→34.7945 | +0.004 | 0.2529→0.2496 | 0.975 | 0.976 | n/a | n/a | n/a |
| curly-macro-end | 52.4717→52.4608 | -0.011 | 0.2109→0.2075 | 0.978 | 0.980 | n/a | n/a | n/a |
| chignon-macro-end | 48.7337→48.7066 | -0.027 | 0.3127→0.3006 | 0.951 | 0.948 | n/a | n/a | n/a |
| wolf-cut-macro-end | 42.1316→42.1221 | -0.009 | 0.3429→0.3299 | 0.934 | 0.932 | n/a | n/a | n/a |
| braid-macro-part | 50.3518→50.3622 | +0.010 | 0.2485→0.2479 | 1.001 | 1.001 | -0.13% | 1.001 | 1.001 |
| soft-waves-macro-part | 54.0876→54.0911 | +0.004 | 0.2684→0.2669 | 1.000 | 1.000 | -0.36% | 1.001 | 1.001 |
| curly-macro-part | 62.3629→62.3631 | +0.000 | 0.2564→0.2562 | 1.003 | 1.003 | -0.08% | 1.003 | 1.003 |
| chignon-macro-part | 61.7395→61.7412 | +0.002 | 0.2426→0.2422 | 1.004 | 1.004 | -0.13% | 1.004 | 1.004 |
| wolf-cut-macro-part | 58.5105→58.512 | +0.002 | 0.3175→0.3086 | 0.947 | 0.942 | -1.89% | 0.945 | 0.943 |
| sleek-long-macro-crown | 20.1025→20.107 | +0.004 | 0.2571→0.2568 | 1.009 | 1.009 | -0.04% | 1.008 | 1.008 |
| bubble-ponytail-macro-crown | 21.9942→22.0105 | +0.016 | 0.322→0.3212 | 1.004 | 1.003 | -0.08% | 1.004 | 1.004 |
| chignon-macro-hairline | 41.6531→41.658 | +0.005 | 0.3123→0.3112 | 0.997 | 0.996 | -0.15% | 0.998 | 0.998 |
| high-ponytail-macro-hairline | 37.1296→37.144 | +0.014 | 0.2938→0.2923 | 0.993 | 0.992 | -0.19% | 0.995 | 0.995 |

**Macro totals (19 frames)**: hair-mask coverage **40.8274%→40.8248%** (-0.0% relative, -0.00 pp); hair-mask mean luma 0.2766→0.2708 (-2.1%); hair edge-energy ratio **0.969**, HF ratio **0.968**, 8×8 local-contrast ratio 0.965. **Composite whole-frame** (9 keys): mean luma 0.2554→0.2545 (-0.35%), edge ratio 0.996, HF ratio 0.995.

**Honest read**: the escape-strand layer adds loose strands along lengths/ends; on the
19 macro frames the changes above are the measured direction (small); higher edge/HF is
not a quality score. Strand detail remains Partial (flat ribbon strips + sparse wisp/
escape geometry; braid still bundled).

## Crown/parting/hairline scalp-coverage diagnostics (12 fixed ROIs, v21 → v22)

ROIs (1920x1080): 2 crown macros — sleek-long (780,480,1040,840), bubble-ponytail
(800,440,1020,850); 2 hairline macros — chignon (430,730,1280,1010), high-ponytail
(450,640,1300,980); macro-part — chignon (560,880,920,1070), braid (520,860,900,1030),
soft-waves/wolf-cut/curly (518,864,922,1058); chignon-crown (740,700,960,830);
front-hairline/lower-part — chignon-lower (560,990,920,1070), braid-lower
(520,960,900,1030). before = decoded v21 JPEG in `v21/`, after = decoded v22 JPEG in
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

| key | group | ROI px | bright-pink px v21→v22 | bright-pink % v21→v22 | broad bright-skin % v21→v22 | mean luma v21→v22 | dark hair/stubble/wisp % v21→v22 | cover % v21→v22 | bright-pink red. |
|---|---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | crown | 93600 | 618→666 | 0.66→0.71 | 10.73→10.73 | 0.3872→0.3862 | 21.74→22.29 | 99.34→99.29 | -7.8% |
| bubble-ponytail-macro-crown | crown | 90200 | 1418→1362 | 1.57→1.51 | 6.26→6.3 | 0.3043→0.3035 | 54.14→54.41 | 98.43→98.49 | 3.9% |
| chignon-macro-part | parting | 68400 | 17358→16876 | 25.38→24.67 | 21.71→21.65 | 0.4206→0.42 | 19.43→19.74 | 74.62→75.33 | 2.8% |
| braid-macro-part | parting | 64600 | 14763→14577 | 22.85→22.57 | 12.14→12.14 | 0.4134→0.4128 | 17.03→17.41 | 77.15→77.43 | 1.3% |
| chignon-crown | crown-parting-view | 28600 | 8379→8083 | 29.3→28.26 | 25.29→25.29 | 0.4369→0.4366 | 13.85→14.03 | 70.7→71.74 | 3.5% |
| chignon-macro-hairline | hairline | 238000 | 122103→122044 | 51.3→51.28 | 36.53→36.07 | 0.436→0.434 | 26.79→27.1 | 48.7→48.72 | 0.0% |
| high-ponytail-macro-hairline | hairline | 289000 | 124103→124171 | 42.94→42.97 | 28.0→27.87 | 0.404→0.4025 | 31.67→32.07 | 57.06→57.03 | -0.1% |
| chignon-macro-part-lower | front-hairline-lower | 28800 | 8530→8299 | 29.62→28.82 | 16.93→16.91 | 0.41→0.4095 | 21.23→21.5 | 70.38→71.18 | 2.7% |
| braid-macro-part-lower | front-hairline-lower | 26600 | 7701→7507 | 28.95→28.22 | 12.68→12.65 | 0.4205→0.4199 | 15.37→15.7 | 71.05→71.78 | 2.5% |
| soft-waves-macro-part | parting | 78376 | 6570→6173 | 8.38→7.88 | 1.27→1.27 | 0.2781→0.2755 | 60.69→61.63 | 91.62→92.12 | 6.0% |
| wolf-cut-macro-part | parting | 78376 | 20514→17811 | 26.17→22.73 | 21.3→14.0 | 0.41→0.3783 | 26.68→30.63 | 73.83→77.27 | 13.2% |
| curly-macro-part | parting | 78376 | 8365→7828 | 10.67→9.99 | 7.65→7.67 | 0.3143→0.3135 | 51.65→51.88 | 89.33→90.01 | 6.4% |

**Crown-macro (2 keys)**: bright-pink px 2036→2028 (+0.4% reduction); bright-pink 1.1077%→1.1034%; broad bright-skin 8.5354%→8.555% (-0.2%); mean luma 0.3458→0.3449 (+0.3%); dark hair/stubble/wisp 37.6415%→38.0533%; cover 98.8923%→98.8966%.

**Hairline macros (2 keys)**: bright-pink px 246206→246215 (-0.0% reduction); bright-pink 46.7184%→46.7201%; broad bright-skin 31.8524%→31.575% (+0.9%); mean luma 0.42→0.4183 (+0.4%); dark hair/stubble/wisp 29.4691%→29.8271%; cover 53.2816%→53.2799%.

**Front-hairline/lower-part bands (2 keys)**: bright-pink px 16231→15806 (+2.6% reduction); bright-pink 29.2978%→28.5307%; broad bright-skin 14.8863%→14.8646% (+0.1%); mean luma 0.4153→0.4147 (+0.1%); dark hair/stubble/wisp 18.417%→18.7166%; cover 70.7022%→71.4693%.

**Primary (9 keys)**: bright-pink px 304973→303585 (+0.5% reduction); bright-pink 32.8706%→32.721%; broad bright-skin 23.8978%→23.7386% (+0.7%); mean luma 0.4037→0.4028 (+0.2%); dark hair/stubble/wisp 28.3401%→28.6981%; cover 67.1294%→67.279%.

**All 12 ROIs**: bright-pink px 340422→335397 (+1.5% reduction); bright-pink 29.2728%→28.8407%; broad bright-skin 21.1024%→20.4854% (+2.9%); mean luma 0.3863→0.3827 (+0.9%); dark hair/stubble/wisp 31.9798%→32.6105%; cover 70.7272%→71.1593%.

**Measured verdict (v21→v22)**: crown-macro bright-pink px 2036->2028 (-0.4% vs v21); hairline-macro bright-pink 246206->246215 (+0.0% vs v21; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 46.7%->46.7% of ROI, mean luma 0.4200->0.4183, dark hair/stubble 29.5%->29.8%); front-hairline/lower-part: chignon-lower 29.6%->28.8% (-2.7%), braid-lower 28.9%->28.2% (-2.5%); parting/crown-view: chignon-macro-part 25.4%->24.7% (-2.8%), braid-macro-part 22.9%->22.6% (-1.3%), chignon-crown 29.3%->28.3% (-3.5%); all 12 ROIs 340422->335397 (+1.5%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v22 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly..

These are objective pixel-class counts in fixed ROIs, not a perceptual score. The
**PRIMARY `pink_bright`** class is bright-pink/skin (R>0.48 & R−G>0.07 & G−B>0.045 &
B/R<0.80 & luma>0.40 & G/R<0.88); `skin_bright` is the broad sensitivity class;
`dark_hair` (luma<0.28) includes stubble/rootlets/wisps/escape strands. **Hairline/
parting: reduced, not fixed**; lower front hairline still pinkish; crown
reduced-not-fixed.

## Dark-stroke stability diagnostics (v21 → v22; the fix is retained)

Round-39 proved the thick dark zigzag at the parting was **NOT hair**: it was the skin
shader's iris branch + atlas sampling on mixed scalp/face UV-boundary triangles (plus
`shade_face` contact shading); with ALL ribbons+stubble hidden (`R39_HIDE=all`) the band
persisted on the bald body scalp. The task-216 fix (flat `eye_patch` vertex guard +
clamped `skin_texel` fallback in `female_material.wgsl`; contact absorption cap (contact cap 20/96) in
`hair_ribbons/density.rs` (old dense-contact loss ≤96 of 128 → old hair_visibility ≥0.25,
new floor 1−20/128 = **0.84375**) fixed it: decoded-JPEG primary dark<0.10 8,085→968
(−88.0%, round 39); round 40 968→1,035 (run 5→7); round 41 1,035→1,156 (run 7→6); round
42 1,156→1,075 (run 6→6); round 43 1,075→935 (run 6→6); then 935→844→841→686 (round 44–48),
686→770 (round 49), 770→770 (round 51, same frames); round 51 re-checks v21→v22
(before = v21 baseline; after = v22).

Primary ROI totals: <0.10 **1016→1059** (+4.2% vs v21), <0.12 2095→2133, <0.20 10107→10301, mean luma 0.4206→0.4201; longest continuous dark run 7→7 px.

| key | primary | <0.10 v21→v22 | <0.12 v21→v22 | <0.20 v21→v22 | mean luma v21→v22 | longest continuous dark run px |
|---|---|---|---|---|---|---|
| chignon-macro-part | yes | 801→827 | 1523→1548 | 5522→5624 | 0.4206→0.42 | 7→7 |
| braid-macro-part | yes | 160→178 | 395→401 | 3325→3380 | 0.4134→0.4128 | 2→3 |
| chignon-crown | yes | 55→54 | 177→184 | 1260→1297 | 0.4369→0.4366 | 4→4 |
| soft-waves-macro-part | no | 125→144 | 546→646 | 20179→21506 | 0.2781→0.2755 | 1→1 |
| wolf-cut-macro-part | no | 18→22 | 58→64 | 2808→3336 | 0.41→0.3783 | 1→2 |
| curly-macro-part | no | 265→277 | 977→1025 | 21201→21564 | 0.3143→0.3135 | 3→3 |

**Measured verdict (v21→v22)**: dark-stroke remains gone/stable after the task-252 wolf-cut/face brightening containment + saturation calibration shader change: v21->v22 primary-ROI dark<0.10 px 1016->1059 (+4.2% vs v21; v21 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 7->7 px (short stubble dashes, no new black band); dark<0.20 10107->10301; mean luma 0.4206->0.4201.

A continuous black band/rope would produce long dark runs; short runs mean the remaining
dark<0.10 px are stubble/wisp/escape dashes. Escape strands can add dark pixels in the
parting ROI; the **no new black band** check is the run length, not only the count. The
dark zigzag remains gone; no −100% claim.

## Hairline macro views (`macro-hairline`, added round 41, kept in v22)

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

- `frames/<preset>-<view>.jpg` — **69 v22 frames** (50 base + 15 macro +
  2 crown macro + 2 hairline macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q91
  (macro/crown/hairline q83).
- `contact-sheet.jpg` — 10 presets x 5 base views; `macro-contact-sheet.jpg` — 5 macro
  presets x 3 macro views; `crown-contact-sheet.jpg` — 2 crown presets x `macro-crown`;
  `hairline-contact-sheet.jpg` — 2 hairline presets x `macro-hairline`.
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;
  `ab-sheet.jpg` retired in round 45 to keep evidence ≤40 MiB — flat vs v22 pairs remain in `ab-flat/` (back, closeup).
- `v21/<preset>-<view>.jpg` — 20 round-53 v21 flat frames (q91) plus 8
  v21 scalp/dark-stroke diagnostic frames plus **2 hairline-macro before-frames**; plus
  **`v21/frame_stats.json`** (v21 hair-mask counts/stats snapshot); `v21-v22-sheet.jpg`
  = round-53 v21 vs round-55 v22 pairs (JPEG-domain source-change; same q91/q83; post
  unchanged). **Escape composite before for 20 macro-braid/macro-end/detail keys** comes
  from the committed round-53 v21 frames (same q91/q83;
  decoded-JPEG numbers only; JPEGs not shipped): see `side_render_before_keys`.
- `dof/{depth,coc}-<key>.jpg` — 5 keys / 10 maps: chignon-macro-part, sleek-long-macro-crown, bubble-ponytail-macro-crown, chignon-macro-hairline, high-ponytail-macro-hairline.
- `reference-calibration.md` — v22 report: reference calibration + v21→v22 gap closure (8 boards, fixed manual hair-region ROIs, same-scale stats, gaps/ratios, group means, per-board/group closure tables, limits, what a real #8 match needs; NOT a calibrated match).
- `reference-boards/board-<style>.jpg` — 8 boards: 4 base style boards + 4 **macro reference**
  close-up boards; v22 render left, licensed Pexels photo right, credit captions +
  printed mismatch note. `references/` — 8 Pexels JPEGs + `CREDITS.md`.
- `metrics.json` — per-frame cameras/DOF/hair-mask stats, flat→v22 A/B, v21→v22
  source-change, `contrast_diagnostics` (52 frames; hair+composite luma percentiles/contrast, dark/bright shares, clipping, edge/HF, hist overlap), `reference_calibration` (v22 + v21→v22 gap closure), `escape_diagnostics` (39 macro/back/detail frames: coverage, hair &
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

- **flat → v22** over the 20 flat pairs: mean hair-mask luma shift **+0.08%**,
  edge ratio **1.072**, HF ratio **1.067** (grain + bloom + tone;
  no sharpening or added structure).
- **v21 → v22** (round-53 v21 JPEG evidence = round-49 v16 frames vs round-55 v22 on
  task-249 sources; **JPEG-domain source-change comparison, NOT a post A/B**, same q91/q83):
  hair mean-luma change **-1.72%**, hair edge ratio **0.939**, HF ratio
  **0.951**, hair mean abs diff 3.85/255 (range
  2.48–7.08); background mean abs diff
  0.50/255, background edge ratio 1.570, HF ratio
  1.375. Deltas include the task-231
  escape-strand layer; not evidence that v22 post is better. Background caveat: the v21
  defocused backdrop edge energy is tiny, so the background edge ratio is noisy
  (per-view up to ~3× on back views); absolute background edge energy stays tiny vs
  hair and background mean abs diff is only ~0.5/255 — no backdrop change, descriptive
  only.
- **DOF integrity**: 69/69 frames report 0 hair pixels blurred; 1482379
  pixels/frame blurred on average; 471782 far/near non-hair subject pixels;
  crown non-hair subject pixels blurred total 194131; macro-part
  non-hair subject blur range [22, 1318] px; v2 backdrop-layer proof (round 35):
  HF ratio 0.221, edge 0.979.

Hair-mask diagnostics over the 69 v22 frames (Rec.709, 0..1):

- mean luma 0.177–0.429 (aggregate 0.281)
- edge energy 0.0312–0.0783 (aggregate 0.0506)
- high-frequency energy 0.0251–0.0533 (aggregate 0.0352)
- 8x8 local contrast 0.0403–0.0846 (aggregate 0.0563)
- macro+crown+hairline frames (19): hair pixels mean 846543; mean luma 0.271; edge 0.0556; HF 0.0382
- crown macro (2): hair pixels mean 436674; mean luma 0.289; edge 0.0653

Reference whole-image statistics (face/background/model included, NOT directly comparable
to hair-mask render stats): mean luma 0.196–0.861; edge energy
0.0043–0.0142; high-frequency energy 0.0018–0.0085;
8x8 local contrast 0.0130–0.0269. Reference photographs are much softer
than the crisp ribbon renders; qualitative signal only. No perceptual metric or user study was run.

## Reference calibration (v22) — v21→v22 gap closure; NOT a calibrated match

Round 51 re-applies the **same `reference_calibration`** (same 8 boards, same fixed manual hair-region ROIs (not segmentation), same-scale stats, ratio-of-means) to the v22 frames and adds a **v21→v22 gap-closure** block: `prior_v21` stats/gaps per board, per-board `gap_closure`, top-level `gap_closure` (base/macro/all), the 32-bin luminance-histogram overlap (v21 vs reference → v22 vs reference), and the updated report **[`reference-calibration.md`](reference-calibration.md)** (v21 vs v22 vs references, per-board & group tables, gap closure, limits). **NOT a calibrated match; no perceptual score; gaps are descriptive only; #8 still NOT met.**

| group | boards | mean luma ref→v22 (gap) | contrast ref→v21→v22 (×) | dark<0.20 % ref→v21→v22 | bright>0.65 % ref→v21→v22 | edge × v21→v22 | HF × v21→v22 | luma overlap v21→v22 |
|---|---|---|---|---|---|---|---|---|
| base | 4 | 0.19164 → 0.26198 (+0.070) | 0.39885 → 0.67→0.64 | 62.11425 → -40.3→-39.8 pp | 2.50225 → -2.1→-2.2 pp | 2.14→2.09 | 2.47→2.40 | 0.38→0.37 |
| macro | 4 | 0.33289 → 0.23887 (-0.094) | 0.48126 → 0.55→0.54 | 47.25925 → -11.4→-10.4 pp | 17.32425 → -17.3→-17.3 pp | 2.58→2.53 | 3.22→3.16 | 0.35→0.35 |
| all | 8 | 0.26226 → 0.25042 (-0.012) | 0.44006 → 0.60→0.58 | 54.68675 → -25.8→-25.1 pp | 9.91325 → -9.7→-9.7 pp | 2.36→2.31 | 2.84→2.77 | 0.36→0.36 |

Per-board gap closure (v21→v22; ratio-of-means for contrast; gaps = render−reference):

| board | kind | contrast ratio v21→v22 | dark-share gap pp v21→v22 | bright-share gap pp v21→v22 | mean-luma gap v21→v22 | p05 gap v21→v22 | p95 gap v21→v22 | edge × v21→v22 | luma overlap v21→v22 |
|---|---|---|---|---|---|---|---|---|---|
| braid | base | 0.35→0.35 | -56.6→-56.4 | -0.0→-0.0 | +0.097→+0.096 | +0.127→+0.126 | -0.130→-0.131 | 2.38→2.33 | 0.28→0.28 |
| soft-waves | base | 0.43→0.36 | -3.0→-2.1 | -9.0→-9.3 | -0.102→-0.110 | +0.025→+0.024 | -0.311→-0.351 | 2.85→2.67 | 0.56→0.53 |
| curly | base | 0.59→0.56 | -38.0→-37.5 | -0.5→-0.6 | +0.059→+0.056 | +0.107→+0.106 | -0.069→-0.081 | 1.14→1.10 | 0.56→0.55 |
| chignon | base | 2.30→2.30 | -63.5→-63.3 | +1.1→+1.1 | +0.240→+0.239 | +0.135→+0.135 | +0.372→+0.372 | 4.65→4.67 | 0.11→0.11 |
| macro-braid | macro | 0.36→0.36 | -24.8→-23.8 | -4.3→-4.3 | +0.006→+0.004 | +0.050→+0.049 | -0.313→-0.317 | 1.49→1.42 | 0.51→0.51 |
| macro-curly | macro | 1.16→1.13 | -60.3→-58.2 | +0.0→+0.0 | +0.160→+0.156 | +0.116→+0.115 | +0.144→+0.137 | 2.70→2.61 | 0.18→0.19 |
| macro-part | macro | 0.78→0.78 | +16.9→+17.1 | -3.0→-3.1 | -0.111→-0.111 | +0.041→+0.041 | -0.080→-0.080 | 4.27→4.28 | 0.58→0.58 |
| macro-end | macro | 0.34→0.33 | +22.5→+23.3 | -61.7→-61.7 | -0.422→-0.425 | -0.168→-0.168 | -0.586→-0.593 | 2.10→2.05 | 0.12→0.11 |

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

**Objective first comparison for these 8 boards**: [`reference-calibration.md`](reference-calibration.md) (v21: fixed manual hair-region ROIs, same-scale stats, per-board gaps/ratios, group means; **NOT a calibrated match, no perceptual score, #8 still not met**).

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
1x depth pass active): flat identical = **True**, v22 studio identical =
**True** (after one warm-up pass). Deterministic post (fixed hash
grain; no RNG/time). The Python tests additionally re-run a small 480x270 subset
(braid+chignon; back, closeup + all 3 macro views) twice in separate processes and
compare every frame, flat A/B frame and depth/CoC diagnostic byte-for-byte.

## Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
target/release/examples/hair_lookdev --self-test
# full evidence run; escape composite before for the 20 macro-braid/macro-end/detail keys
# comes from the committed round-53 v21 frames (same q91/q83):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v21-extra python3 tools/render_hair_lookdev.py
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
  docs/hair-ribbons.md da42e758… — includes the round-36…46 addenda).
  The full 46-preset gallery rebuild is task-231's own evidence; this directory is the
  selected studio look-dev refresh. task-231 gallery minima/floors are recorded in
  `docs/hair-ribbons.md` and lookdev provenance.
- Evidence size: **39.47 MiB** (41,384,744 bytes; budget
  37–40 MiB, task-235 target <= ~40 MiB, prefer 38–39.5).
- Files are JPEG (base frames q91, macro/crown/hairline frames q83, sheets q92, reference
  boards q91, DOF diagnostics q90); `v21/` evidence is round-53 v21 q91 base/q83 macro, so the
  v21→v22 comparison uses the same quality settings. Frames are rendered evidence, not lossless masters.

## Honest history — rounds 37–50 claims retained


Round-49 history carried from corrected notes: 6-sub-fibre braid subtle (hair MAD 0.97/255, 4.1% px >8); flyaway restraint subtle (MAD 0.93/255, 1.49% px >8; displacement can reach ~1.38× amplitude); soft tip alpha works but recedes visible ends (−8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height); the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped v4→v5 frames **do not show the claimed reduction** and the dark core was **at least as dark/wide as v4** (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38); the **visual change is** subtle and long straight criss-cross strips **remain essentially unchanged** — superseded by the round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-216 (round 37): 5,600 clustered stubs; tangent-plane jitter **±0.55 mm/axis** primary / **±2.25 mm/axis** mates; crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; 2,157 scalp triangles. Layers: task-216 stubble (round 41), task-219 60 strips (round 42), task-222 long wisps (round 43), task-225 escape strands (round 44), task-228 soft area-light key + studio ambient (round 45), task-231 feathered fringe (round 46; `fringe_diagnostics`), task-234 flyaway taming + fine halo (round 47), task-237 coloured forward transmission + MS wrap (round 48), task-240 per-filament melanin/grey/ombre colour variation (round 49), task-243 first objective reference comparison (round 51; look-dev v21), task-246 bounded contrast/DR calibration (round 51; look-dev v22). No new post parameters, no new lights/material controls, no fake detail; no HDRI, shadow maps, GI or ray-traced lens.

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
- **Hairline/parting/crown**: essentially unchanged from v21 (identical/near-identical
  ROIs; escape strands sit at lengths/ends/silhouette; no regression); see scalp + wisp
  tables; the wisp proxy counts dark marks, not wisps; hair fringe/stubble/occlusion
  contribute.
- **DOF is an image-space depth-CoC approximation**: one extra 1x depth pass read back,
  linear depth → CoC → blend toward a Gaussian-blurred copy; no ray-traced lens bokeh,
  no aperture/cat-eye shape, no fake foreground occlusion; the renderer does not
  retain its MSAA depth. Hair is pinned sharp; in-focus face/eyes sharp; far
  background/far subject/near foreground defocused. Hair-only macros and `back`/`detail`
  blur only the clear-colour gradient; macro-part head/scalp essentially sharp (22–1,318 px);
  crown macro is head-included (far head rim/torso defocused); hairline macro is
  head-included front hairline/temple: backdrop defocused, face/forehead in focus (349–621 px).
- Bloom/halation are image-space approximations of light scatter, not measured lens
  flare/veiling glare; hair-weighted. No HDRI, area lights, shadow pass or material
  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–43.
- **Macro/crown/hairline views are honest close-ups, not a fix**: they expose the stubble
  dashes, baby-hair wisps, long-wisp strips, escape strands, strand striping, pale tips,
  fringe roots, the still-visible pink band of scalp with dashes over it, remaining
  crown patches (`macro-crown`), front-hairline/temple pink (`macro-hairline`), and
  mannequin skin. The pre-existing **dark crossing ribbon stroke** — actually a body
  skin UV/atlas + eye-branch artifact, not hair — is fixed by task-216 (v21→v22
  non-regression above); a faint tonal step at the bald scalp/hairline boundary remains.
  `macro-end` on chignon frames the tucked bun; `macro-braid` is a
  24 deg close lens (0.271–0.721 m), not a true 1:1 macro.
  The 8 reference boards are qualitative and mismatched; no perceptual metric/user study.
- Generated eyes/complexion path is active; pore/microheight/roughness data reaches
  the body shader (verified), but the head/skin still read as a synthetic mannequin.
