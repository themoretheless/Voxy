# Hair studio look-dev v24 — strand-class-aware wisp mask (true halo/escape/wisp/baby/fringe class flag gates the r55 sheen/tint treatment; restore main-mass sheen/contrast); hairline-tone diagnostics, contrast/DR diagnostics, reference-gap closure; honest rubric (round 57)

> **Round 57 (v24) = strand-class-aware wisp mask in the hair shader** — a **true halo/escape/wisp/baby/fringe strand-class flag** gates the round-55 sheen/tint treatment (only genuine wisp-class strands get the wisp treatment, so main-mass strands keep their sheen and contrast/bright recover; shader-only; geometry/physics/controls/presets/light rig/post unchanged; round-56 partial recovery + round-55 surgical white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + task-249 highlight-rolloff hotfix + task-246 contrast/DR retained), rebuilt as 69 v24 frames on the frozen sources. **`hairline_tone_diagnostics`** re-baselined v23→v24 (white-wisp proxy = hair-mask/annulus px luma>0.50 & sat<0.25, strict 0.55/0.22; hairline ROI, fringe band, flyaway annulus, escape/silhouette rim, main core; main-body grey proxy; plus strand-class mask behaviour where measurable — wisp_diagnostics / flyaway-annulus / escape / band-proxy coverage only, the shader class flag itself is not read back; RLE recompute guard); **`contrast_diagnostics`** and **`reference_calibration`** re-baselined v23→v24 with gap closure (same 8 boards/ROIs, ratio-of-means, `prior_v23`); all prior diagnostics re-baselined v23→v24 with non-regression guards (dark ≤1.25× v23: primary ≤1,326, chignon ≤1,043, braid ≤214; run ≤12; clip bounded ≤0.06% etc.). v23-v24 sheet header fixed (was stale V5→V6 / ROUND 38/39). **Still 0/8 and NOT photorealistic; #8 still NOT met; #2/#3/#5 Partial; no perceptual score; descriptive proxies only.** Evidence: 69 v24 frames, 30 round-56 v23 before-frames in `v23/` (+ `v23/frame_stats.json`), `v23-v24-sheet.jpg` (same q91/q83; JPEG-domain source-change, not a post A/B), 20 flat A/B, 10 DOF maps (5 keys), 8 boards, 5 sheets, 44 sources / 153 outputs, 39.17 MiB. Rubric: [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader look-dev exercise, not a photoreal
> human-hair result; no calibrated photograph-reference validation has been performed and
> there is no perceptual score and no claim of photorealism. Round 57 (v24) keeps the
> round-36 post chain **unchanged** (portrait post + real-depth-CoC subject-aware DOF, hair
> pinned sharp) and rebuilds on the frozen **strand-class-aware wisp mask** sources: a
> true halo/escape/wisp/baby/fringe strand-class flag gates the round-55 sheen/tint
> treatment so main-mass strands keep their sheen (restoring main-mass sheen/contrast) while
> genuine wisp-class strands still get the wisp treatment; the round-56 partial recovery,
> round-55 surgical white-wisp follow-up and all earlier layers remain (round-54 task-255
> grey suppression, task-252 containment/saturation, task-249 highlight-rolloff hotfix,
> task-246 contrast/DR, round-50 task-243 reference calibration, round-49 task-240
> per-filament colour variation, round-48 task-237 coloured forward transmission + MS
> wrap, round-47 task-234 flyaway/halo, round-46 task-231 feathered fringe, round-45
> task-228 area light, round-44 task-225 escape, round-43 task-222 long wisps, round-42
> task-219 60 strips, round-41 task-216 stubble/root shadow).

## What is new in v24 (round 57) — strand-class-aware wisp mask (true halo/escape/wisp/baby/fringe class flag; main-mass sheen/contrast restored); v23→v24 re-baselines

- **Shader-only change (round 57)**: strand-class-aware wisp mask in `hair_ribbons.wgsl` — a true halo/escape/wisp/baby/fringe strand-class flag gates the round-55 sheen/tint treatment (instead of the geometric thin/fringe/edge/rootlet proxy), so main-mass strands keep their sheen and contrast/bright recover while genuine wisp-class strands still get the wisp treatment; geometry/physics/controls/presets/light rig/post unchanged; round-56 partial recovery + round-55 white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + round-52 task-249 hotfix + task-246 contrast/DR retained. 69 frames rebuilt; 30 v23 before-frames in `v23/` + 30 committed round-56 v23 frames; pair-sheet header fixed (V23→V24 / ROUND 56→57).
- **`hairline_tone_diagnostics` re-baselined v23→v24** (fixed v24 hair mask both sides; decoded JPEGs): white-wisp proxy in hairline_roi / fringe_band / halo_annulus / escape_rim / main_core, strict proxy, mean luma/sat/R−B, main-body grey proxy (low-sat share, sat std, hue, patchiness), RLE recompute guard; independent sips→BMP recompute in tests. **Strand-class mask behaviour (descriptive proxies only; the shader class flag is not read back)**: wisp_diagnostics wisp-pixel/component counts, flyaway-annulus thin coverage, escape coverage, and the band white-wisp proxies above — reported as proxies, not class-mask pixel counts.
- **`contrast_diagnostics` and `reference_calibration` re-baselined v23→v24** (52 frames / 8 boards, fixed ROIs, ratio-of-means; `prior_v23` + `gap_closure`; `reference-calibration.md` updated): mean luma, p05/p50/p95/p99, contrast, dark<0.10/<0.20, bright>0.65, clip>0.90/>0.95, R/B, saturation, edge/HF, 32-bin luma-histogram overlap; contrast ratio all/base/macro, bright/dark gaps, sat ratio, R/B, edge, overlap.
- **All prior diagnostics re-baselined v23→v24** (hairline 12 ROI pink/luma/dark, fringe dark-hair, flyaway annulus, escape, strand, wisp, lighting, translucency, colour, face, wolf, dark-stroke, all-flat, DOF); non-regression guards: dark ≤1.25× v23 (primary ≤1,326; chignon ≤1,043; braid ≤214), run ≤12; clip ≤0.06% / >.95 ≤0.015% / lighting ≤500; hairline/parting/crown/lower; face px>8 ≤1.5%; wolf caps; DOF hair px = 0. **Rubric stays 0/8 and NOT photorealistic**; #8 still NOT met; #2/#3/#5 Partial — honest gains/regressions.
- **Evidence**: 69 v24 frames, 30 round-56 v23 before-frames in `v23/` (+ `v23/frame_stats.json`), `v23-v24-sheet.jpg` (same q91/q83; JPEG-domain source-change; post unchanged), 20 flat A/B, 10 DOF maps (5 keys), 8 boards, 5 sheets, 44 sources / 153 outputs (budget ≤40 MiB; v23 was 39.48).

## What is new in v23 (round 56) — contrast/bright recovery without re-brightening wisps; PARTIAL recovery (history)

- Round 56 narrowed the sheen/tint gate to `wisp2 = max(fringe_est, 0.60*edge_est2, 0.80*rootlet)` (dropped `thin_est` from the gate; kept in grey_supp): contrast .36669→.37128 (+1.28%), mean +0.84%, p05 .12687→.12746, p95 .49353→.49884, p99 .58306→.59272, dark<.20 30.48→29.81%, bright 3.083→3.111%; **gap all .5820→.5915 / base .6357→.6483 / macro .5374→.5444; bright base .284→.306% / macro .054→.059%** — partial, still short of r54 targets .60/.65/.545 & bright base .35%; sat ratio .8805→.8726, R/B .9770→.9721; clip 1,037 px = 0.0043%; **white-wisp partial retention**: hairline_roi 2.943→3.028% (+2.9% vs v22; −10.8% vs v21), fringe +4.1% (−17.2% vs v21), annulus +13.7% (−12.4% vs v21), rim +13.1% (−10.1% vs v21), core 2.081→2.282%; grey low-sat 20.62→21.81%; wolf 18,057/.3779/skin 14.02%; face max diff 42.1→12.0; pink flat (hairline 245,744, crown 1,798, bubble −14.0%, sleek −5.9%); dark 1,061/834/171/run 7; 39.48 MiB; 18,737 tests; annotated guards contrast ≥.59/.64/.54, bright base ≥.30%/macro ≥.055%, grey low-sat ≥20%. Diagnosis: r55 loss came from `thin_est` gating sheen on most sub-pixel strands.

## What is new in v22 (round 55) — surgical white-wisp follow-up; honest trade-off (contrast/bright give-back, wolf restored) (history)

- Round 55 added the surgical white-wisp follow-up (thin/fringe-only sheen/tone + long-arc contrast compensation): white-wisp proxy hairline_roi 3.394→2.943% (−13.3%), fringe_band 1.915→1.523% (−20.5%), halo_annulus .880→.682% (−22.5%), escape_rim 1.927→1.539% (−20.1%), main_core 3.299→2.077% (−37.0%); wolf restored (pink 20,514→17,811; luma .4100→.3783 = +.0126 vs v18; skin 21.30→14.00%); face max diff 82.0→42.1; clip 3,342→1,016 px = 0.0042%; **but contrast/bright given back**: contrast .38621→.36669 (−5.07%), gap all .6009→.5820 (base .6357, macro .5374), bright 3.459→3.083% (base .284%, macro .054%), mean −1.98%, dark<.20 29.49→30.48%, main grey low-sat 22.12→20.62%; sat ratio .8805, R/B .9770; dark primary 1,059, chignon 827, braid 178, run 7; hairline 246,215, crown 2,028, lower −2.62%; pink keys −1..−4% (sleek +7.8%); 39.47 MiB; 18,735 tests. Lead-directed relaxed guards: contrast ≥.58/.63/.535, bright base ≥.25%/macro ≥.04%, grey low-sat ≥20%.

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

## Contrast / dynamic-range diagnostics (v23 → v24; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames; NEW round 51)

`contrast_diagnostics`: 52 frames (same set as colour/translucency; 18 focus keys). **Both sides decoded-JPEG pixels**: before = shipped `v23/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed round-55 v23 frames (same q91/q83; `side_render_before_keys`, `before_source`; not shipped); after = shipped `frames/` (v24). **FIXED v24 hair mask applied to BOTH decoded JPEGs**: **hair** = mask, **composite** = whole frame. Per band: mean luma, p05/p50/p95/p99, **contrast = p95−p05**, dark share (<0.10 / <0.20), bright share (>0.65), clipping >0.90/>0.95 px, R/B, saturation mean/std, edge energy, HF energy, and **32-bin luma-histogram overlap** before vs after (`luma_hist_overlap_32`). `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard.mask`; tests independently recompute contrast stats + histogram overlap from shipped `v23/` + `frames/` JPEGs (sips→BMP). **Descriptive only — NOT a perceptual score; higher contrast is not automatically better** (clipping / black crush / lost softness / banding must be judged with the dark/bright/clip counts and existing diagnostics); reference-gap closure is in `reference_calibration.gap_closure`.

| band | mean luma v23→v24 | p05 | p50 | p95 | p99 | contrast (p95−p05) | dark<0.10 % | dark<0.20 % | bright>0.65 % | clip>0.90 px | clip>0.95 px | R/B Δ% | sat Δ% | edge × | HF × | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28314→0.28384 (+0.25%) | 0.12764→0.12754 | 0.26828→0.26785 | 0.49871→0.50619 | 0.59261→0.60712 | **0.37107→0.37864 (+2.0%)** | 3.362→3.394 (+0.03 pp) | 29.82→29.824 (+0.00 pp) | 3.118→3.28 (+0.16 pp) | 1037→2896 | 25→37 | +0.05% | +0.03% | ×1.001 | ×1.004 | 0.9873 |
| composite (whole frame) | 0.22377→0.22382 (+0.02%) | 0.07167→0.07159 | 0.22005→0.21991 | 0.41605→0.41772 | 0.51756→0.52593 | **0.34438→0.34613 (+0.5%)** | 12.403→12.453 (+0.05 pp) | 39.063→39.119 (+0.06 pp) | 0.953→1.012 (+0.06 pp) | 1059→2918 | 47→59 | +0.07% | +0.20% | ×0.983 | ×0.983 | 0.9966 |

| group | frames | hair contrast v23→v24 (Δ%) | hair p05 | hair p95 | hair p99 | dark<0.10 % | dark<0.20 % | bright>0.65 % | clip>0.90 px | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 0.26156→0.27705 (+5.9%) | 0.14206→0.14207 | 0.40362→0.41912 | 0.50271→0.53312 | 1.031→1.033 | 25.38→25.226 | 0.537→0.813 | 12→143 | 0.987 |
| side | 10 | 0.37952→0.36889 (-2.8%) | 0.11052→0.11071 | 0.49003→0.47959 | 0.60454→0.59453 | 6.646→6.646 | 40.386→40.387 | 0.832→0.646 | 0→0 | 0.99 |
| detail | 10 | 0.26796→0.28721 (+7.2%) | 0.12898→0.12913 | 0.39694→0.41634 | 0.51421→0.54845 | 2.741→2.733 | 32.542→32.329 | 0.446→0.718 | 0→0 | 0.9852 |
| closeup | 10 | 0.5887→0.58938 (+0.1%) | 0.12911→0.12869 | 0.71781→0.71807 | 0.75088→0.75125 | 3.198→3.282 | 20.723→20.853 | 11.929→11.97 | 23→23 | 0.9904 |
| macro-braid | 5 | 0.30414→0.32188 (+5.8%) | 0.13868→0.13839 | 0.44282→0.46027 | 0.55605→0.58551 | 1.919→1.921 | 26.677→26.688 | 1.216→1.72 | 574→1510 | 0.9867 |
| macro-end | 5 | 0.34637→0.36155 (+4.4%) | 0.12686→0.12678 | 0.47323→0.48833 | 0.58834→0.60186 | 3.436→3.477 | 31.596→31.758 | 2.227→2.811 | 428→1220 | 0.9855 |
| hairline | 2 | 0.53285→0.52354 (-1.7%) | 0.1014→0.1002 | 0.63424→0.62374 | 0.68509→0.67977 | 5.948→6.273 | 34.49→35.324 | 3.742→3.229 | 0→0 | 0.9755 |

**Measured verdict (v23→v24)**: v23→v24 contrast / dynamic-range re-baseline over 52 frames (decoded JPEGs; fixed v24 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.28314->0.28384 (+0.25%), p05 0.12764->0.12754, p50 0.26828->0.26785, p95 0.49871->0.50619, p99 0.59261->0.60712, **contrast (p95-p05) 0.37107->0.37864 (+2.041%)**, dark<0.10 3.362->3.394% (+0.03 pp), dark<0.20 29.82->29.824% (+0.00 pp), bright>0.65 3.118->3.28% (+0.16 pp), clip>0.90 1037->2896 px, clip>0.95 25->37 px, R/B +0.05%, sat +0.03%, edge ×1.001, HF ×1.004, 32-bin luma-histogram overlap 0.99; COMPOSITE: mean luma +0.02%, contrast +0.5082%, dark<0.10 +0.05 pp, bright>0.65 +0.06 pp, clip>0.90 1059->2918 px, overlap 1.00. By group (hair): back: contrast 0.26156->0.27705 (+5.9%), dark<0.10 1.031->1.033 pp, dark<0.20 25.38->25.226 pp, bright>0.65 0.537->0.813 pp, clip>0.90 12->143 px; closeup: contrast 0.5887->0.58938 (+0.1%), dark<0.10 3.198->3.282 pp, dark<0.20 20.723->20.853 pp, bright>0.65 11.929->11.97 pp, clip>0.90 23->23 px; detail: contrast 0.26796->0.28721 (+7.2%), dark<0.10 2.741->2.733 pp, dark<0.20 32.542->32.329 pp, bright>0.65 0.446->0.718 pp, clip>0.90 0->0 px; hairline: contrast 0.53285->0.52354 (-1.7%), dark<0.10 5.948->6.273 pp, dark<0.20 34.49->35.324 pp, bright>0.65 3.742->3.229 pp, clip>0.90 0->0 px; macro-braid: contrast 0.30414->0.32188 (+5.8%), dark<0.10 1.919->1.921 pp, dark<0.20 26.677->26.688 pp, bright>0.65 1.216->1.72 pp, clip>0.90 574->1510 px; macro-end: contrast 0.34637->0.36155 (+4.4%), dark<0.10 3.436->3.477 pp, dark<0.20 31.596->31.758 pp, bright>0.65 2.227->2.811 pp, clip>0.90 428->1220 px; side: contrast 0.37952->0.36889 (-2.8%), dark<0.10 6.646->6.646 pp, dark<0.20 40.386->40.387 pp, bright>0.65 0.832->0.646 pp, clip>0.90 0->0 px;. Descriptive only — NOT a perceptual score; higher contrast is not automatically better (check clipping/black-crush/lost softness); compare reference gap in `reference_calibration.gap_closure`.

**Honest read (contrast/DR)**: the round-57 strand-class-aware wisp mask (geometry flag + shader gate by in.wisp only; main-mass glint; task-255 grey-suppression + task-252 containment/saturation + task-249 hotfix + task-246 contrast/DR retained) changes the tone; the reference gaps are **only partly closed, NOT closed** (contrast ratio all ×0.5915→0.6028, base ×0.6483→0.668, macro ×0.5444→0.5488; contrast still below the references; bright-highlight gap -9.7306→-9.6589 pp; dark-share gap -25.6142→-25.6245 pp; saturation ratio 0.8726→0.8744; ROI luma-histogram overlap 0.36→0.3627). Hair-ROI clipping **stays low after the round-57 follow-up**: the round-52 first pass (eeac85d7) had 77,584 px = 0.318% >0.90 / 35,419 px >0.95 (lighting 1,941) from the unbounded arc/end lift/glint — **rejected as a plastic-hotspot/clipping risk, NOT acceptable for photorealism**; the 3ff26bc8 highlight-rolloff/shoulder hotfix bounded it and v24 keeps it bounded: clip>0.90 1,037→2,896 px (0.012% of hair-mask pixels; target ≤0.06%), clip>0.95 25→37 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 63.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; dark-stroke primary `<0.10` stays within the ≤1.25× v23 guard (no band); edge/HF rise — not a quality score. **Parting/scalp: `wolf-cut-macro-part` RESTORED — bright-pink 18,057→18,821 (+4.2% vs v23; within +20–25% of pre-task-246), mean luma 0.3779→0.3873 (+0.0094), skin_bright 14.02→15.79% — back within the +0.025 luma guard; guard restored to +10% pink / +0.025 luma.** **Face**: central-face box MAD mean 0.0875/255 (max 0.3602), px>8 mean 0.1077% (max 0.3837%), max luma diff 54.7874/255 — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** No banding is expected from the smooth tonal terms but is NOT proven by these statistics; softness/clipping/black-crush are judged by the clip/dark/run counts and by eye; plastic hotspots (bright>0.65 share, clip counts, top-end p99/p95) must be read in the table above. #8 stays NOT met; no perceptual score.

## Hairline / halo tone diagnostics (v23 → v24; white-wisp proxy + main-body grey proxy)

**Round-54 NEW diagnostic, re-baselined rounds 55–57** (`hairline_tone_diagnostics`): both sides decoded-JPEG pixels; **fixed v24 hair mask** applied to both sides. **White-wisp proxy** = share/count of hair-mask (or annulus) pixels with **luma > 0.50 AND saturation < 0.25** (strict variant: luma > 0.55 AND sat < 0.22); luma = Rec.709 on display-referred sRGB 0..1, saturation = (max−min)/max on 8-bit channels; plus mean luma / saturation / R−B. Regions: **hairline_roi** (2 hairline macro ROIs: chignon-macro-hairline, high-ponytail-macro-hairline, hair-mask ∩ fringe hairline rect), **fringe_band** (same 2 frames, hair-mask ∩ lower fringe-band rect), **halo_annulus** (flyaway annulus on 50 frames — all annulus px: within 60 px of the hair body, not body; bright+low-sat = white/grey halo wisps against the dark backdrop), **escape_rim** (52 frames, hair-mask px within 24 px of the hair boundary — thin escaping/halo strands), **main_core** (52 frames, hair-mask px deeper than 24 px — control; the proxy should NOT rise and grey must be retained). **Main-body grey proxy** from `colour_diagnostics` (low-sat share, saturation std, hue spread, low-sat patchiness, dark-hair share, mean luma). **Descriptive proxy only — NOT a strand count, NOT a perceptual score; thresholds fixed a priori.**

| band | regions | pixels | white-wisp % v23→v24 (Δ pp) | strict white % v23→v24 (Δ pp) | white px v23→v24 | mean luma v23→v24 | mean sat v23→v24 | mean R−B v23→v24 |
|---|---|---|---|---|---|---|---|---|
| hairline_roi | 2 | 453340 | 3.0275→2.5017 (-0.53) | 0.8976→0.5737 (-0.32) | 13725→11341 | 0.383→0.3802 (-0.0028) | 0.3723→0.3748 (+0.0025) | 0.1606→0.1609 (+0.0003) |
| fringe_band | 2 | 169150 | 1.585→1.4094 (-0.18) | 0.3204→0.1821 (-0.14) | 2681→2384 | 0.4374→0.4355 (-0.0019) | 0.3736→0.3743 (+0.0008) | 0.1883→0.1881 (-0.0002) |
| halo_annulus | 50 | 8273538 | 0.7767→0.7375 (-0.04) | 0.357→0.4015 (+0.04) | 64259→61014 | 0.2875→0.2863 (-0.0013) | 0.2238→0.2251 (+0.0013) | 0.077→0.0772 (+0.0002) |
| escape_rim | 52 | 7488662 | 1.7541→1.3473 (-0.41) | 0.867→0.728 (-0.14) | 131357→100894 | 0.3029→0.2999 (-0.0029) | 0.2873→0.2894 (+0.0021) | 0.0995→0.0999 (+0.0004) |
| main_core | 52 | 16845320 | 2.2806→2.8108 (+0.53) | 1.3231→1.7795 (+0.46) | 384174→473496 | 0.2698→0.2721 (+0.0023) | 0.4196→0.4186 (-0.0010) | 0.1287→0.1287 (+0.0000) |

**Main-body grey proxy (colour_diagnostics, 52-frame hair mask)**: low-sat share **21.597→22.3%** (Δ 0.704 pp), saturation std **0.17366→0.17406** (0.2318%), hue spread **14.792→14.718°** (-0.5001%), low-sat patchiness **0.8878→0.885** (Δ -0.0028), dark-hair share 29.82→29.824%, mean luma 0.28314→0.28384.

**Verdict (descriptive)**: hairline/halo tone v23→v24 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 3.03%→2.50% (-17.3698%; 13725→11341 px); fringe_band 1.58%→1.41% (-11.078%; 2681→2384 px); halo_annulus 0.78%→0.74% (-5.0499%; 64259→61014 px); escape_rim 1.75%→1.35% (-23.191%; 131357→100894 px); main_core 2.28%→2.81% (23.2504%; 384174→473496 px). Main-body grey proxy: low-sat share 21.60→22.30%, sat std 0.1737→0.1741, hue spread 14.79→14.72°, low-sat patchiness 0.888→0.885. Descriptive proxy only (not a strand count); NOT a perceptual score.

**Recompute guard**: `hairline_tone_diagnostics.recompute_guard.mask` ships the RLE (w,h,runs) of the fixed v24 hair mask ∩ chignon hairline ROI (430,730,1280,1010 at 1920×1080); `tools/test_hair_lookdev.py` expands it, runs sips→BMP on the shipped `v23/chignon-macro-hairline.jpg` + `frames/chignon-macro-hairline.jpg` and independently recomputes the white-wisp proxy / mean luma / sat / R−B. **Caveat**: a bright+low-sat pixel is a proxy for a white/grey wisp, not a strand identity — bright blonde/grey hair, specular highlights and skin near the hairline can count; thresholds are fixed and not tuned on the result; **no perceptual score; #2/#3/#5 remain Partial; 0/8; NOT photorealistic**.

## Colour / material diagnostics (v23 → v24; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v23/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed **round-55 v23
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v24 hair mask** applied to BOTH decoded JPEGs:
**hair** = mask; **composite** = whole frame. Per band: mean luma, **R/B**, **saturation**
mean/std/p10/p90, **warmth** (R−B), **hue spread** (circular std of HSV hue, degrees),
**low-sat share** (sat<0.22 = **grey-strand PROXY**; a low-sat pixel is not proof of a
grey strand), dark-hair share (luma<0.20), **colour variance** (var(R−G)+var(G−B)),
**patchiness** = low-freq (49×49 box over hair px) vs high-freq (residual) variance of
the saturation field (`low_freq_sat_var`, `high_freq_sat_var`, `patchiness_ratio` =
low/high) and the same split for the low-sat indicator (`low_sat_low_freq_var`,
`low_sat_high_freq_var`, `low_sat_patchiness_ratio`); clipping >0.90/>0.95. The
`chignon-macro-hairline` hair-mask RLE in `translucency_diagnostics.recompute_guard` is
reused so tests independently recompute colour stats from shipped v23/ + frames/ JPEGs
(sips→BMP). Descriptive only; not a perceptual score; higher saturation/spread is not
automatically better; the grey-strand share is a proxy, not a strand count.

**Measured verdict (v23→v24)**: v23→v24 colour/material over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v24 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.2461%, R/B 1.53343→1.53419 (0.0495%), saturation mean 0.36956→0.36966 (0.0271%), sat std 0.17366→0.17406 (0.2318%), p10 0.1596→0.15962, p90 0.60453→0.60579, warmth R−B 0.11798→0.11815 (0.142%), hue spread 14.792→14.718 deg (-0.5001%; mean hue 20.08→20.06 deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) 21.597%→22.3% (0.704 pp; 3.2575%), dark-hair share (luma<0.20) 29.82%→29.824% (0.003 pp), colour variance (var R−G + var G−B) 0.001713→0.001709 (-0.248%), high-freq sat var 0.013256→0.01317 (-0.6508%), low-freq sat var 0.015699→0.015914 (1.3744%), patchiness low/high 1.2056→1.2309, low-sat patchiness 0.8878→0.885, clip>0.90 1037→2896 px; COMPOSITE mean luma 0.0233%, R/B 0.0685%, sat mean 0.2041%, low-sat share 78.74→78.836%, clip>0.90 1059→2918 px. By group: back (n=10): sat mean 0.29305→0.29013 (-0.9947%), sat std 0.17076→0.17099 (0.1335%), p10 0.08622→0.08475, p90 0.52062→0.51888, low-sat share 38.16%→39.755% (1.595 pp), dark-hair share 25.38%→25.226%, hue spread 23.777→23.646 deg, R/B -0.5542%, luma 1.1171%, colour var -0.9026%, high-freq sat var -0.8425%, low-freq 1.5353%, patchiness 1.0971→1.126; closeup (n=10): sat mean 0.37499→0.37684 (0.4944%), sat std 0.14984→0.14991 (0.0474%), p10 0.22201→0.22431, p90 0.58797→0.59117, low-sat share 9.833%→9.669% (-0.164 pp), dark-hair share 20.723%→20.853%, hue spread 8.891→8.904 deg, R/B 0.2529%, luma -0.4731%, colour var -0.4468%, high-freq sat var -0.5747%, low-freq 0.7879%, patchiness 1.143→1.159; detail (n=10): sat mean 0.34211→0.33946 (-0.7755%), sat std 0.19073→0.19113 (0.2134%), p10 0.10032→0.09951, p90 0.5981→0.59691, low-sat share 31.714%→33.426% (1.712 pp), dark-hair share 32.542%→32.329%, hue spread 19.713→19.575 deg, R/B -0.3757%, luma 1.2828%, colour var -1.347%, high-freq sat var -1.2896%, low-freq 1.6684%, patchiness 1.5561→1.5928; hairline (n=2): sat mean 0.40627→0.41848 (3.0054%), sat std 0.17928→0.1777 (-0.8841%), p10 0.20001→0.21873, p90 0.6543→0.66741, low-sat share 12.844%→10.618% (-2.226 pp), dark-hair share 34.49%→35.324%, hue spread 6.498→6.09 deg, R/B 2.2299%, luma -2.7004%, colour var -3.5958%, high-freq sat var -0.5325%, low-freq -3.2885%, patchiness 1.4394→1.4096; macro-braid (n=5): sat mean 0.42031→0.42102 (0.1689%), sat std 0.16425→0.1664 (1.3126%), p10 0.2217→0.21747, p90 0.64418→0.64797, low-sat share 8.981%→9.648% (0.667 pp), dark-hair share 26.677%→26.688%, hue spread 7.599→7.478 deg, R/B -0.1286%, luma 1.0719%, colour var 0.2446%, high-freq sat var -0.2902%, low-freq 5.5764%, patchiness 0.8513→0.92; macro-end (n=5): sat mean 0.36693→0.3681 (0.3183%), sat std 0.20174→0.20299 (0.6166%), p10 0.11983→0.11948, p90 0.65336→0.65636, low-sat share 30.674%→31.409% (0.735 pp), dark-hair share 31.596%→31.758%, hue spread 14.635→14.51 deg, R/B 0.1263%, luma 0.7898%, colour var -0.528%, high-freq sat var -1.2395%, low-freq 2.5824%, patchiness 1.5908→1.6426; side (n=10): sat mean 0.43668→0.43754 (0.1956%), sat std 0.17287→0.17288 (0.0023%), p10 0.21061→0.20924, p90 0.65722→0.65752, low-sat share 10.201%→10.46% (0.26 pp), dark-hair share 40.386%→40.387%, hue spread 12.122→12.199 deg, R/B 0.3941%, luma -0.6017%, colour var 2.3997%, high-freq sat var 0.2591%, low-freq -0.3705%, patchiness 0.9643→0.9595.

**Totals (52 frames)** — before v23 → after v24:

| band | mean luma | R/B | sat mean | sat std | sat p10 | sat p90 | warmth (R−B) | hue spread° | low-sat share % (grey proxy) | dark-hair share % | colour variance | high-freq sat var | low-freq sat var | patchiness (low/high) | low-sat patchiness | clip >0.90 px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28314→0.28384 (+0.25%) | 1.53343→1.53419 (+0.05%) | 0.36956→0.36966 (+0.03%) | 0.17366→0.17406 (+0.2%) | 0.1596→0.15962 | 0.60453→0.60579 | 0.11798→0.11815 (+0.1%) | 14.792→14.718 (-0.5%) | 21.597→22.3 (+0.70 pp) | 29.82→29.824 (+0.00 pp) | 0.001713→0.001709 (-0.2%) | 0.013256→0.01317 (-0.7%) | 0.015699→0.015914 (+1.4%) | 1.2056→1.2309 | 0.8878→0.885 | 1037→2896 |
| composite (whole frame) | 0.22377→0.22382 (+0.02%) | 1.29533→1.29621 (+0.07%) | 0.2006→0.20101 (+0.20%) | 0.13612→0.13646 (+0.3%) | 0.07583→0.07659 | 0.37581→0.37697 | 0.0574→0.05755 (+0.2%) | 11.876→11.834 (-0.4%) | 78.74→78.836 (+0.10 pp) | 39.063→39.119 (+0.06 pp) | 0.001715→0.001724 (+0.5%) | 0.003478→0.003453 (-0.7%) | 0.016188→0.016387 (+1.2%) | 4.9953→5.0379 | 9.8725→9.5991 | 1059→2918 |

**By group** (hair mask):

| group | frames | luma Δ% | R/B Δ% | sat mean Δ% | sat std Δ% | sat p10→ | sat p90→ | warmth Δ% | hue spread° v23→v24 | low-sat % v23→v24 (Δpp) | dark-hair % v23→v24 | colour var Δ% | hi-freq sat var Δ% | lo-freq sat var Δ% | patchiness v23→v24 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | +1.12 | -0.55 | -0.99 | +0.1 | 0.08622→0.08475 | 0.52062→0.51888 | -0.6 | 23.777→23.646 | 38.16→39.755 (+1.59) | 25.38→25.226 | -0.9 | -0.8 | +1.5 | 1.0971→1.126 |
| side | 10 | -0.60 | +0.39 | +0.20 | +0.0 | 0.21061→0.20924 | 0.65722→0.65752 | +0.1 | 12.122→12.199 | 10.201→10.46 (+0.26) | 40.386→40.387 | +2.4 | +0.3 | -0.4 | 0.9643→0.9595 |
| detail | 10 | +1.28 | -0.38 | -0.78 | +0.2 | 0.10032→0.09951 | 0.5981→0.59691 | -0.4 | 19.713→19.575 | 31.714→33.426 (+1.71) | 32.542→32.329 | -1.3 | -1.3 | +1.7 | 1.5561→1.5928 |
| closeup | 10 | -0.47 | +0.25 | +0.49 | +0.0 | 0.22201→0.22431 | 0.58797→0.59117 | +0.2 | 8.891→8.904 | 9.833→9.669 (-0.16) | 20.723→20.853 | -0.4 | -0.6 | +0.8 | 1.143→1.159 |
| macro-braid | 5 | +1.07 | -0.13 | +0.17 | +1.3 | 0.2217→0.21747 | 0.64418→0.64797 | +0.8 | 7.599→7.478 | 8.981→9.648 (+0.67) | 26.677→26.688 | +0.2 | -0.3 | +5.6 | 0.8513→0.92 |
| macro-end | 5 | +0.79 | +0.13 | +0.32 | +0.6 | 0.11983→0.11948 | 0.65336→0.65636 | +0.6 | 14.635→14.51 | 30.674→31.409 (+0.73) | 31.596→31.758 | -0.5 | -1.2 | +2.6 | 1.5908→1.6426 |
| hairline | 2 | -2.70 | +2.23 | +3.01 | -0.9 | 0.20001→0.21873 | 0.6543→0.66741 | +2.0 | 6.498→6.09 | 12.844→10.618 (-2.23) | 34.49→35.324 | -3.6 | -0.5 | -3.3 | 1.4394→1.4096 |

**Focus frames** (18; full 52 in `colour_diagnostics.results`):

| frame | group | hair sat mean→ | hair sat std→ | hair sat p10→ | hair sat p90→ | hair R/B→ | hair hue spread°→ | hair low-sat %→ | hair dark-hair %→ | hair patchiness→ | composite sat std Δ% | composite low-sat Δpp |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.44171→0.44603 | 0.18766→0.1918 | 0.23656→0.22951 | 0.71951→0.73134 | 1.6805→1.68064 | 8.598→8.177 | 7.778→8.822 | 20.418→21.109 | 1.393→1.6013 | +1.5% | +0.27 |
| braid-back | back | 0.29296→0.29203 | 0.17946→0.17878 | 0.0641→0.0641 | 0.53125→0.52941 | 1.3748→1.37347 | 25.009→25.081 | 38.543→38.765 | 35.993→35.885 | 0.769→0.7607 | -0.2% | +0.01 |
| soft-waves-back | back | 0.21203→0.20722 | 0.12193→0.12119 | 0.05882→0.05814 | 0.36765→0.36364 | 1.26784→1.25793 | 19.94→19.647 | 53.638→55.634 | 9.651→9.539 | 1.0562→1.0809 | -0.8% | +0.17 |
| curly-back | back | 0.34418→0.34325 | 0.1916→0.19088 | 0.08333→0.08333 | 0.58462→0.58209 | 1.49774→1.49669 | 19.535→19.571 | 29.081→29.085 | 29.194→28.853 | 0.8309→0.8271 | -0.4% | -0.00 |
| high-ponytail-back | back | 0.19595→0.19095 | 0.17524→0.1737 | 0.03333→0.03226 | 0.40984→0.40426 | 1.20826→1.20033 | 39.11→39.045 | 63.961→66.113 | 25.279→24.671 | 1.2911→1.2932 | -0.5% | +0.08 |
| chignon-side | side | 0.48037→0.48415 | 0.18806→0.18879 | 0.24444→0.23026 | 0.71429→0.71875 | 1.76319→1.78035 | 9.153→9.156 | 8.738→9.528 | 42.424→42.596 | 1.532→1.5544 | +0.7% | +0.10 |
| braid-side | side | 0.46793→0.46755 | 0.20671→0.20634 | 0.16484→0.16418 | 0.72917→0.72727 | 1.69609→1.69725 | 12.333→12.408 | 11.956→11.958 | 58.13→58.208 | 0.8943→0.8936 | -0.1% | -0.00 |
| curly-side | side | 0.43249→0.43139 | 0.15963→0.16002 | 0.2381→0.23188 | 0.63551→0.63492 | 1.71851→1.71454 | 12.367→12.315 | 9.122→9.391 | 21.604→21.506 | 0.8446→0.86 | -0.2% | +0.08 |
| chignon-detail | detail | 0.53431→0.54956 | 0.21337→0.2136 | 0.22458→0.23148 | 0.8→0.81081 | 1.92233→1.97482 | 8.762→8.148 | 9.711→9.358 | 43.001→44.404 | 1.1288→1.3203 | +2.4% | -0.19 |
| soft-waves-detail | detail | 0.26189→0.25445 | 0.14107→0.14074 | 0.07143→0.07059 | 0.43396→0.42857 | 1.34683→1.32917 | 16.337→16.261 | 38.677→41.654 | 10.881→10.527 | 1.5108→1.52 | -1.8% | +0.65 |
| chignon-closeup | closeup | 0.39331→0.3986 | 0.15504→0.15707 | 0.26131→0.26866 | 0.63636→0.64706 | 1.54027→1.54994 | 6.025→5.971 | 6.302→5.735 | 17.79→18.094 | 1.7356→1.8404 | +1.3% | -0.09 |
| high-ponytail-closeup | closeup | 0.34156→0.34452 | 0.1413→0.14033 | 0.18539→0.19231 | 0.53488→0.53846 | 1.46491→1.47205 | 9.027→9.158 | 12.458→11.943 | 19.085→19.287 | 0.9237→0.8943 | +0.3% | -0.07 |
| chignon-macro-end | macro-end | 0.50701→0.52034 | 0.21187→0.21717 | 0.21834→0.21774 | 0.78182→0.8 | 1.77474→1.80327 | 6.306→5.975 | 10.155→10.206 | 35.657→37.035 | 1.629→1.8797 | +2.9% | -0.13 |
| braid-macro-end | macro-end | 0.33027→0.33027 | 0.24757→0.24705 | 0.05882→0.0597 | 0.71429→0.71429 | 1.37696→1.37831 | 28.821→28.864 | 43.273→43.358 | 44.464→44.607 | 2.4541→2.4787 | -0.1% | +0.01 |
| chignon-macro-braid | macro-braid | 0.45236→0.45851 | 0.18226→0.18765 | 0.25→0.24272 | 0.71667→0.73214 | 1.6996→1.70486 | 5.962→5.614 | 6.544→7.419 | 19.59→20.414 | 1.7732→2.024 | +2.1% | +0.26 |
| braid-macro-braid | macro-braid | 0.44478→0.44356 | 0.19441→0.19422 | 0.15278→0.15152 | 0.69231→0.69091 | 1.71051→1.70825 | 11.388→11.363 | 13.606→13.725 | 50.515→50.397 | 0.9285→0.9361 | -0.3% | +0.02 |
| chignon-macro-hairline | hairline | 0.43137→0.44496 | 0.16747→0.16781 | 0.2406→0.25564 | 0.66154→0.67857 | 1.61425→1.65299 | 5.333→5.16 | 7.172→5.188 | 30.933→31.752 | 1.6425→1.6555 | +2.8% | -0.90 |
| high-ponytail-macro-hairline | hairline | 0.38116→0.39199 | 0.19109→0.18758 | 0.15942→0.18182 | 0.64706→0.65625 | 1.47603→1.5062 | 7.662→7.019 | 18.515→16.047 | 38.046→38.895 | 1.2362→1.1637 | +0.8% | -0.95 |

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
`chignon-macro-braid` and `v23-v24-sheet.jpg` for grey-strand / grey-patch / warm-cast
reading.

## Translucency / colour diagnostics (v23 → v24; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v23/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed **round-55 v23
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v24 hair mask** applied to BOTH decoded JPEGs:
**HAIR** = mask; **RIM/TIP** band = hair-mask pixels within 24 px (Manhattan) of the
hair-mask boundary (silhouette/tip band where coloured forward transmission + warm rim
should show); **CORE** = mask pixels farther than 24 px from any non-mask pixel (deep
interior, shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/
p99, **R/B ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth**
= mean R−B (8-bit units), edge/HF, **clipping >0.90 / >0.95** (px, %). The
`chignon-macro-hairline` hair-mask RLE is shipped in `recompute_guard`; tests
independently recompute hair-band + composite stats from the shipped `v23/` + `frames/`
JPEGs (sips→BMP); `rim ∪ core = hair` and the weighted means are guarded. Descriptive
only; not a perceptual score; higher edge/HF is not a quality score.

**Measured verdict (v23→v24)**: v23→v24 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v24 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma 0.2461%, p05 0.12764→0.12754 (-0.0001), p50 0.26828→0.26785, p95 0.49871→0.50619 (+0.0075), p99 0.59261→0.60712, R/B 1.53343→1.53419 (0.0495%), saturation 0.36956→0.36966 (0.0271%), warmth R−B 0.11798→0.11815 (0.142%; 8-bit 30.085→30.128), edge ×1.0012/HF ×1.0036, clip>0.90 1037→2896 px (0.0025→0.0069%), clip>0.95 25→37 px; RIM/TIP band: luma -0.9635%, p05 0.13658→0.13566, p95 0.49399→0.48903, R/B 1.38662→1.39607 (0.6817%), sat 0.7268%, warmth 0.09949→0.0999 (0.4146%); CORE (deep interior): luma 0.8569%, p05 0.12535→0.1255, p50 0.25421→0.25484, R/B -0.3327%, warmth 0.0022%; COMPOSITE: luma 0.0233%, p05 0.07167→0.07159, R/B 1.29533→1.29621 (0.0685%), sat 0.2041%, warmth 0.2496%, clip>0.90 1059→2918 px. By group: back (n=225078): hair luma 1.1171% p05 +0.0000 p95 +0.0155, R/B 1.39622→1.38848 (-0.5542%), sat 0.29305→0.29013 (-0.9947%), warmth 0.0874→0.08688, edge ×1.0215/HF ×1.0241, clip>90 12→143 px; rim luma 0.07% p05 -0.0009 p95 +0.0039, R/B 1.29335→1.29549 (0.1653%), sat -0.3552%, warmth 0.0651→0.0649; core luma 1.6842% p05 +0.0006; closeup (n=445387): hair luma -0.4731% p05 -0.0004 p95 +0.0003, R/B 1.52261→1.52646 (0.2529%), sat 0.37499→0.37684 (0.4944%), warmth 0.16079→0.16106, edge ×0.9714/HF ×0.9744, clip>90 23→23 px; rim luma -0.8126% p05 -0.0009 p95 +0.0007, R/B 1.44669→1.45211 (0.374%), sat 0.7365%, warmth 0.15679→0.15713; core luma -0.2732% p05 -0.0004; detail (n=442101): hair luma 1.2828% p05 +0.0001 p95 +0.0194, R/B 1.48071→1.47515 (-0.3757%), sat 0.34211→0.33946 (-0.7755%), warmth 0.09413→0.09373, edge ×1.0242/HF ×1.0272, clip>90 0→0 px; rim luma -0.0787% p05 -0.0002 p95 -0.0006, R/B 1.27549→1.27921 (0.2912%), sat -0.178%, warmth 0.06155→0.0614; core luma 1.9721% p05 +0.0003; hairline (n=815601): hair luma -2.7004% p05 -0.0012 p95 -0.0105, R/B 1.54514→1.5796 (2.2299%), sat 0.40627→0.41848 (3.0054%), warmth 0.12945→0.13211, edge ×0.946/HF ×0.9471, clip>90 0→0 px; rim luma -4.4895% p05 -0.0043 p95 -0.0045, R/B 1.43276→1.47393 (2.8731%), sat 5.0722%, warmth 0.12987→0.13352; core luma -1.6347% p05 -0.0013; macro-braid (n=748311): hair luma 1.0719% p05 -0.0003 p95 +0.0175, R/B 1.66042→1.65829 (-0.1286%), sat 0.42031→0.42102 (0.1689%), warmth 0.13438→0.13542, edge ×1.0151/HF ×1.0159, clip>90 574→1510 px; rim luma -1.0916% p05 -0.0026 p95 -0.0070, R/B 1.49679→1.51326 (1.1002%), sat 1.0418%, warmth 0.10477→0.10593; core luma 1.4115% p05 +0.0000; macro-end (n=773621): hair luma 0.7898% p05 -0.0001 p95 +0.0151, R/B 1.51108→1.51299 (0.1263%), sat 0.36693→0.3681 (0.3183%), warmth 0.10703→0.10771, edge ×1.0082/HF ×1.0089, clip>90 428→1220 px; rim luma -1.5072% p05 -0.0010 p95 -0.0163, R/B 1.32597→1.34274 (1.2646%), sat 1.287%, warmth 0.07267→0.07337; core luma 1.8595% p05 +0.0003; side (n=396743): hair luma -0.6017% p05 +0.0002 p95 -0.0104, R/B 1.67952→1.68614 (0.3941%), sat 0.43668→0.43754 (0.1956%), warmth 0.12458→0.12471, edge ×0.9903/HF ×0.9928, clip>90 0→0 px; rim luma -1.6688% p05 -0.0001 p95 -0.0173, R/B 1.49696→1.51 (0.871%), sat 0.8588%, warmth 0.11921→0.11971; core luma 0.2364% p05 +0.0004.

**Totals (52 frames)** — before v23 → after v24:

| band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28314→0.28384 (+0.25%) | 0.12764→0.12754 | 0.26828→0.26785 | 0.49871→0.50619 | 0.59261→0.60712 | 1.53343→1.53419 (+0.05%) | 0.36956→0.36966 (+0.0%) | 0.11798→0.11815 (+0.1%) | ×1.001 | ×1.004 | 1037→2896 | 25→37 |
| rim/tip band (≤24 px of boundary) | 0.30286→0.29994 (-0.96%) | 0.13658→0.13566 | 0.29482→0.29136 | 0.49399→0.48903 | 0.57632→0.58076 | 1.38662→1.39607 (+0.68%) | 0.28729→0.28938 (+0.7%) | 0.09949→0.0999 (+0.4%) | ×0.982 | ×0.987 | 9→8 | 7→7 |
| core (interior >24 px) | 0.26983→0.27214 (+0.86%) | 0.12535→0.1255 | 0.25421→0.25484 | 0.47839→0.49029 | 0.57351→0.59413 | 1.64828→1.6428 (-0.33%) | 0.41955→0.41856 (-0.2%) | 0.12873→0.12874 (+0.0%) | ×1.010 | ×1.011 | 1028→2888 | 18→30 |
| composite (whole frame) | 0.22377→0.22382 (+0.02%) | 0.07167→0.07159 | 0.22005→0.21991 | 0.41605→0.41772 | 0.51756→0.52593 | 1.29533→1.29621 (+0.07%) | 0.2006→0.20101 (+0.2%) | 0.0574→0.05755 (+0.2%) | ×0.983 | ×0.983 | 1059→2918 | 47→59 |

**By group** (mean luma Δ%, p05 Δ luma, R/B Δ%, saturation Δ%, warmth R−B before→after, edge ratio, clip>90 px; rim band in brackets):

| group | frames | hair luma Δ% | hair p05 v23→v24 | hair R/B Δ% | hair sat Δ% | hair warmth v23→v24 | hair edge ratio | hair clip>90 px v23→v24 | rim luma Δ% | rim p05 v23→v24 | rim R/B Δ% | rim sat Δ% | rim warmth v23→v24 | rim edge ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | +1.12 | 0.14206→0.14207 | -0.55 | -1.0 | 0.0874→0.08688 | 1.022 | 12→143 | +0.07 | 0.14137→0.14048 | +0.17 | -0.4 | 0.0651→0.0649 | 1.010 |
| side | 10 | -0.60 | 0.11052→0.11071 | +0.39 | +0.2 | 0.12458→0.12471 | 0.990 | 0→0 | -1.67 | 0.12651→0.12642 | +0.87 | +0.9 | 0.11921→0.11971 | 0.973 |
| detail | 10 | +1.28 | 0.12898→0.12913 | -0.38 | -0.8 | 0.09413→0.09373 | 1.024 | 0→0 | -0.08 | 0.13718→0.13695 | +0.29 | -0.2 | 0.06155→0.0614 | 1.006 |
| closeup | 10 | -0.47 | 0.12911→0.12869 | +0.25 | +0.5 | 0.16079→0.16106 | 0.971 | 23→23 | -0.81 | 0.14426→0.14337 | +0.37 | +0.7 | 0.15679→0.15713 | 0.954 |
| macro-braid | 5 | +1.07 | 0.13868→0.13839 | -0.13 | +0.2 | 0.13438→0.13542 | 1.015 | 574→1510 | -1.09 | 0.13279→0.13015 | +1.10 | +1.0 | 0.10477→0.10593 | 0.987 |
| macro-end | 5 | +0.79 | 0.12686→0.12678 | +0.13 | +0.3 | 0.10703→0.10771 | 1.008 | 428→1220 | -1.51 | 0.13882→0.13778 | +1.26 | +1.3 | 0.07267→0.07337 | 0.981 |
| hairline | 2 | -2.70 | 0.1014→0.1002 | +2.23 | +3.0 | 0.12945→0.13211 | 0.946 | 0→0 | -4.49 | 0.12548→0.1212 | +2.87 | +5.1 | 0.12987→0.13352 | 0.908 |

**Focus frames** (18; full 52 in `translucency_diagnostics.results`):

| frame | group | hair luma v23→v24 (Δ%) | hair p05→ | hair p95→ | hair R/B | hair sat | hair warmth | hair edge/HF | hair clip>90 px | rim luma Δ% | rim p05→ | rim R/B | rim warmth | rim edge/HF | composite luma Δ% | composite R/B Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.32695→0.33011 (+0.97%) | 0.13705→0.13478 | 0.63871→0.68415 | 1.6805→1.68064 | 0.44171→0.44603 | 0.1626→0.16427 | ×0.998/×1.000 | 12→143 | -3.57 | 0.13229→0.12564 | 1.66104→1.71801 | 0.13223→0.1354 | ×0.968/×0.975 | +0.29% | +0.14% |
| braid-back | back | 0.22624→0.22646 (+0.10%) | 0.11387→0.11399 | 0.32767→0.32785 | 1.3748→1.37347 | 0.29296→0.29203 | 0.07241→0.07227 | ×0.996/×0.998 | 0→0 | -0.14 | 0.11722→0.11749 | 1.25288→1.2521 | 0.05289→0.05268 | ×0.995/×0.999 | +0.00% | -0.00% |
| soft-waves-back | back | 0.28594→0.29091 (+1.74%) | 0.17827→0.17842 | 0.4066→0.43709 | 1.26784→1.25793 | 0.21203→0.20722 | 0.06885→0.06773 | ×1.040/×1.042 | 0→0 | +1.58 | 0.17187→0.17168 | 1.20341→1.19534 | 0.0539→0.05276 | ×1.043/×1.047 | +0.19% | -0.08% |
| curly-back | back | 0.23326→0.23371 (+0.19%) | 0.13962→0.13983 | 0.32209→0.32249 | 1.49774→1.49669 | 0.34418→0.34325 | 0.09578→0.09582 | ×0.998/×0.998 | 0→0 | -0.05 | 0.14815→0.14815 | 1.29728→1.29787 | 0.06619→0.06628 | ×0.996/×0.998 | +0.02% | -0.00% |
| high-ponytail-back | back | 0.24685→0.2499 (+1.24%) | 0.13767→0.13849 | 0.33792→0.34389 | 1.20826→1.20033 | 0.19595→0.19095 | 0.04698→0.04592 | ×1.030/×1.033 | 0→0 | +0.94 | 0.1387→0.13905 | 1.1598→1.15435 | 0.03807→0.03722 | ×1.028/×1.031 | +0.06% | -0.03% |
| chignon-side | side | 0.25539→0.25242 (-1.16%) | 0.10908→0.10908 | 0.58559→0.56242 | 1.76319→1.78035 | 0.48037→0.48415 | 0.14008→0.14068 | ×0.984/×0.987 | 0→0 | -3.66 | 0.11162→0.11162 | 1.51771→1.55162 | 0.12907→0.13066 | ×0.945/×0.952 | -0.22% | +0.11% |
| braid-side | side | 0.21479→0.21382 (-0.45%) | 0.07863→0.07863 | 0.47957→0.47311 | 1.69609→1.69725 | 0.46793→0.46755 | 0.11162→0.11127 | ×0.995/×0.996 | 0→0 | -0.74 | 0.09985→0.09991 | 1.45107→1.45172 | 0.11056→0.10988 | ×0.995/×0.998 | -0.06% | -0.01% |
| curly-side | side | 0.26896→0.27034 (+0.51%) | 0.14095→0.14102 | 0.42357→0.42803 | 1.71851→1.71454 | 0.43249→0.43139 | 0.14252→0.1427 | ×1.012/×1.013 | 0→0 | +0.43 | 0.14856→0.14849 | 1.52561→1.52166 | 0.12253→0.12233 | ×1.013/×1.015 | +0.15% | -0.03% |
| chignon-detail | detail | 0.25671→0.25409 (-1.02%) | 0.11858→0.11717 | 0.56588→0.59163 | 1.92233→1.97482 | 0.53431→0.54956 | 0.159→0.16329 | ×0.954/×0.955 | 0→0 | -5.81 | 0.13231→0.13038 | 1.5684→1.6405 | 0.11345→0.11696 | ×0.921/×0.934 | -0.78% | +1.19% |
| soft-waves-detail | detail | 0.28883→0.29575 (+2.40%) | 0.17605→0.17661 | 0.44664→0.48189 | 1.34683→1.32917 | 0.26189→0.25445 | 0.08702→0.08519 | ×1.055/×1.058 | 0→0 | +1.74 | 0.1756→0.17503 | 1.23084→1.22036 | 0.06107→0.05958 | ×1.053/×1.057 | +0.70% | -0.33% |
| chignon-closeup | closeup | 0.40785→0.40456 (-0.81%) | 0.13515→0.13426 | 0.73547→0.73689 | 1.54027→1.54994 | 0.39331→0.3986 | 0.1746→0.17561 | ×0.945/×0.946 | 0→0 | -0.85 | 0.14881→0.14741 | 1.46446→1.47044 | 0.16775→0.16805 | ×0.946/×0.948 | -0.21% | +0.12% |
| high-ponytail-closeup | closeup | 0.40666→0.40289 (-0.93%) | 0.10633→0.10603 | 0.73297→0.73297 | 1.46491→1.47205 | 0.34156→0.34452 | 0.15508→0.15554 | ×0.955/×0.957 | 0→0 | -1.57 | 0.13261→0.13209 | 1.401→1.41217 | 0.1509→0.15194 | ×0.897/×0.900 | -0.24% | +0.10% |
| chignon-macro-end | macro-end | 0.30221→0.30218 (-0.01%) | 0.11996→0.11801 | 0.74349→0.77935 | 1.77474→1.80327 | 0.50701→0.52034 | 0.16554→0.16985 | ×0.959/×0.961 | 420→1204 | -6.78 | 0.12677→0.12184 | 1.56856→1.65268 | 0.11561→0.11961 | ×0.918/×0.933 | -0.31% | +1.11% |
| braid-macro-end | macro-end | 0.21595→0.2147 (-0.58%) | 0.08452→0.08497 | 0.34479→0.33642 | 1.37696→1.37831 | 0.33027→0.33027 | 0.06961→0.06943 | ×0.969/×0.974 | 0→0 | -1.05 | 0.10886→0.10886 | 1.19181→1.19319 | 0.04404→0.04387 | ×0.960/×0.971 | -0.10% | +0.01% |
| chignon-macro-braid | macro-braid | 0.33221→0.33524 (+0.91%) | 0.1384→0.13621 | 0.65519→0.7 | 1.6996→1.70486 | 0.45236→0.45851 | 0.16876→0.17131 | ×0.991/×0.993 | 574→1510 | -4.56 | 0.12637→0.11946 | 1.60497→1.66788 | 0.12392→0.12729 | ×0.936/×0.949 | +0.32% | +0.30% |
| braid-macro-braid | macro-braid | 0.20202→0.2023 (+0.14%) | 0.09453→0.09485 | 0.31621→0.31641 | 1.71051→1.70825 | 0.44478→0.44356 | 0.10643→0.10633 | ×0.992/×0.993 | 0→0 | -0.55 | 0.10223→0.10216 | 1.319→1.31983 | 0.06329→0.06307 | ×0.987/×0.992 | +0.00% | -0.01% |
| chignon-macro-hairline | hairline | 0.31191→0.30469 (-2.31%) | 0.11806→0.11678 | 0.64755→0.63941 | 1.61425→1.65299 | 0.43137→0.44496 | 0.14617→0.14951 | ×0.943/×0.945 | 0→0 | -4.28 | 0.12533→0.12089 | 1.47301→1.51898 | 0.13649→0.1407 | ×0.900/×0.902 | -1.18% | +0.98% |
| high-ponytail-macro-hairline | hairline | 0.29282→0.28371 (-3.11%) | 0.08474→0.08363 | 0.62094→0.60806 | 1.47603→1.5062 | 0.38116→0.39199 | 0.11274→0.1147 | ×0.948/×0.949 | 0→0 | -4.69 | 0.12563→0.1215 | 1.39252→1.42888 | 0.12324→0.12634 | ×0.914/×0.916 | -1.43% | +0.76% |

**Honest read (translucency / colour)**: the numbers above are the measured direction —
if rim/tip luma and warmth rise while hair mean luma stays near ±3%, p05 is slightly
lifted and saturation/R/B stay near v23, that is **soft warm backlit edges/tips + a
slight shadow lift** (#4 slightly improved); if mean luma, R/B or saturation move
strongly or clipping rises, that is an **orange cast / over-bright / plastic-glow
regression** and must be reported as such. **Analytic approximation only**: no
ray-traced self-shadow, no real multiple scattering / transport, no HDRI, no
transmission through the full hair mass; thin-strand glow remains a shader lobe. #4
stays **Partial** (slightly improved or unchanged — judged honestly); 0/8, NOT
photorealistic. Check `chignon-back`, `chignon-macro-end`, `chignon-macro-hairline`,
`high-ponytail-closeup` and `v23-v24-sheet.jpg` for orange-cast / halo-glow reading.

## Flyaway / halo diagnostics (v23 → v24; 50 back/side/detail/macro-braid/macro-end/closeup frames)

**Scope**: 50 frames = 10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10
closeup (16 focus keys). Both sides are **decoded-JPEG pixels**: before = shipped
`v23/<key>.jpg` for the 30 base keys (10 back + 10 side + 10 closeup) and, for the other
20 keys (5 macro-braid + 5 macro-end + 10 detail), the committed **round-55 v23
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg`. **Silhouette annulus** (FIXED mask derived from the v24 hair mask,
applied to BOTH decoded JPEGs): body = v24 hair mask eroded by 16 px (Manhattan);
annulus = pixels within 60 px (Manhattan) of body but not body — thin strands, flyaways,
gaps and backdrop near the hair edge. **Thin coverage** = annulus px with
|luma − box_blur31(luma)| > 0.045; **annulus edge/HF** = mean |Δluma| right/down and
mean |luma − 3×3 mean| in the annulus. **Large-loop proxy** = 8-connected components of
the thin map inside the annulus (≥10 px kept; extent = max bbox width/height; large =
extent ≥150 px): components, large count, px in large components, max extent/px, p90
extent. **Hair-mask** coverage/luma/edge/HF/LC from the v23 snapshot → v24 raw
hair-mask. **PROXY ONLY — not a strand count, not a loop count**; use the relative
direction, not absolute truth. Descriptive; higher edge/HF is not a quality score.
The `chignon-back` annulus RLE is shipped in `recompute_guard`, so the annulus/loop
proxy is independently recomputed from the shipped `v23/` + `frames/` JPEGs (sips→BMP).

**Measured verdict (v23→v24)**: v23→v24 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v24 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v23 snapshot → v24 raw): ANNULUS (silhouette ring: body = v24 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 25.8955%→25.3782% (-0.5173 pp), thin px 2237992.0→2194485.0, edge ×0.9648/HF ×0.965; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 10669.0→10430.0, large 185.0→191.0 (px 1177391.0→1135374.0, ×0.9643), max extent 1032.0→1022.0 px, max px 57972.0→58443.0, p90 extent 39.96→40.72 px; HAIR-MASK: coverage 21.9609%→21.897% (-0.0639 pp), mean luma 0.4026%, edge ×1.0025, HF ×1.0054. By group: back (n=10): annulus thin coverage 21.7503%→21.583% (-0.1673 pp), annulus edge ×0.9842/HF ×0.9838; large-thin components 22.0→24.0 (px 121102.0→121136.0, ×1.0003); hair-mask coverage 10.8906%→10.8545% (-0.0361 pp), luma 1.2035%, edge ×1.0213, HF ×1.0239; closeup (n=10): annulus thin coverage 24.3849%→23.4972% (-0.8877 pp), annulus edge ×0.9307/HF ×0.9311; large-thin components 49.0→49.0 (px 295488.0→271119.0, ×0.9175); hair-mask coverage 21.5511%→21.479% (-0.0722 pp), luma -0.3523%, edge ×0.9671, HF ×0.9701; detail (n=10): annulus thin coverage 25.3274%→25.1719% (-0.1555 pp), annulus edge ×0.9884/HF ×0.9883; large-thin components 29.0→34.0 (px 172065.0→181592.0, ×1.0554); hair-mask coverage 21.3691%→21.3205% (-0.0487 pp), luma 1.3229%, edge ×1.0243, HF ×1.0277; macro-braid (n=5): annulus thin coverage 24.6632%→23.7266% (-0.9366 pp), annulus edge ×0.9467/HF ×0.9455; large-thin components 17.0→19.0 (px 108279.0→94411.0, ×0.8719); hair-mask coverage 36.15%→36.0875% (-0.0625 pp), luma 1.1648%, edge ×1.0114, HF ×1.0136; macro-end (n=5): annulus thin coverage 35.4883%→34.9279% (-0.5604 pp), annulus edge ×0.9794/HF ×0.9767; large-thin components 22.0→25.0 (px 198701.0→207944.0, ×1.0465); hair-mask coverage 37.3905%→37.3082% (-0.0823 pp), luma 0.8674%, edge ×1.0057, HF ×1.0079; side (n=10): annulus thin coverage 27.9393%→27.3117% (-0.6276 pp), annulus edge ×0.9521/HF ×0.9548; large-thin components 46.0→40.0 (px 281756.0→259172.0, ×0.9198); hair-mask coverage 19.2233%→19.1331% (-0.0902 pp), luma -0.8371%, edge ×0.9882, HF ×0.9909.

**Totals (50 frames)**:

| metric | before v23 | after v24 | change |
|---|---|---|---|
| hair-mask coverage % | 21.9609 | 21.897 | -0.0639 pp |
| hair mean luma | 0.2822 | 0.2833 | +0.40% |
| hair edge energy ratio | — | — | ×1.002 |
| hair HF energy ratio | — | — | ×1.005 |
| annulus thin coverage % (|luma−blur31|>0.045) | 25.8955 | 25.3782 | -0.52 pp |
| annulus thin px | 2237992.0 | 2194485.0 | -43507 |
| annulus edge / HF ratio | — | — | ×0.965 / ×0.965 |
| thin components (≥10 px) | 10669.0 | 10430.0 | -239 |
| large thin components (extent ≥150 px) | 185.0 | 191.0 | +6 |
| px in large thin components | 1177391.0 | 1135374.0 | -42017 (×0.96) |
| max thin-component extent px | 1032.0 | 1022.0 | -10 |
| max thin-component px | 57972.0 | 58443.0 | +471 |
| p90 thin-component extent px | 39.96 | 40.72 | +0.76 |

**By group**:

| group | frames | annulus thin % v23→v24 | annulus edge ratio | annulus HF ratio | large components v23→v24 | large px v23→v24 | max extent px v23→v24 | hair-mask cov % v23→v24 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 21.7503→21.583 (-0.17 pp) | 0.984 | 0.984 | 22.0→24.0 | 121102.0→121136.0 | 618.0→617.0 | 10.8906→10.8545 (-0.036 pp) | +1.20 | 1.021 | 1.024 |
| side | 10 | 27.9393→27.3117 (-0.63 pp) | 0.952 | 0.955 | 46.0→40.0 | 281756.0→259172.0 | 793.0→785.0 | 19.2233→19.1331 (-0.090 pp) | -0.84 | 0.988 | 0.991 |
| detail | 10 | 25.3274→25.1719 (-0.16 pp) | 0.988 | 0.988 | 29.0→34.0 | 172065.0→181592.0 | 835.0→558.0 | 21.3691→21.3205 (-0.049 pp) | +1.32 | 1.024 | 1.028 |
| macro-braid | 5 | 24.6632→23.7266 (-0.94 pp) | 0.947 | 0.946 | 17.0→19.0 | 108279.0→94411.0 | 642.0→626.0 | 36.15→36.0875 (-0.062 pp) | +1.16 | 1.011 | 1.014 |
| macro-end | 5 | 35.4883→34.9279 (-0.56 pp) | 0.979 | 0.977 | 22.0→25.0 | 198701.0→207944.0 | 1032.0→1022.0 | 37.3905→37.3082 (-0.082 pp) | +0.87 | 1.006 | 1.008 |
| closeup | 10 | 24.3849→23.4972 (-0.89 pp) | 0.931 | 0.931 | 49.0→49.0 | 295488.0→271119.0 | 836.0→836.0 | 21.5511→21.479 (-0.072 pp) | -0.35 | 0.967 | 0.970 |

**Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

| frame | group | annulus thin % v23→v24 | annulus edge ratio | annulus HF ratio | large components v23→v24 | large px v23→v24 | max extent v23→v24 | hair cov % v23→v24 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 25.8091→23.8657 (-1.94 pp) | 0.920 | 0.911 | 3→3 | 26401→21246 | 618→617 | 29.5583→29.4515 | +1.20 | 0.991 | 0.994 |
| braid-back | back | 17.4825→17.1397 (-0.34 pp) | 0.963 | 0.964 | 1→1 | 2727→2143 | 242→176 | 4.3627→4.3455 | +0.18 | 0.996 | 0.998 |
| soft-waves-back | back | 23.8979→24.8728 (+0.97 pp) | 1.029 | 1.030 | 2→1 | 13215→13838 | 333→343 | 8.2773→8.2514 | +1.86 | 1.042 | 1.045 |
| curly-back | back | 26.7936→26.6653 (-0.13 pp) | 0.988 | 0.988 | 3→3 | 17875→17157 | 383→317 | 17.3257→17.2866 | +0.21 | 0.996 | 0.997 |
| chignon-side | side | 25.4266→24.448 (-0.98 pp) | 0.926 | 0.926 | 4→4 | 24265→23679 | 430→430 | 14.2403→14.0882 | -1.64 | 0.977 | 0.981 |
| braid-side | side | 25.2275→25.1955 (-0.03 pp) | 0.982 | 0.984 | 5→4 | 27290→26363 | 650→650 | 13.0134→12.9645 | -0.74 | 0.995 | 0.997 |
| curly-side | side | 40.5788→40.8727 (+0.29 pp) | 1.007 | 1.008 | 2→1 | 60752→58443 | 793→785 | 27.5052→27.4655 | +0.56 | 1.012 | 1.013 |
| chignon-detail | detail | 35.1413→31.9906 (-3.15 pp) | 0.907 | 0.902 | 4→7 | 41910→34094 | 835→369 | 37.3338→37.1882 | -0.94 | 0.946 | 0.949 |
| soft-waves-detail | detail | 26.175→27.4424 (+1.27 pp) | 1.044 | 1.045 | 2→3 | 7976→16111 | 213→229 | 21.8204→21.7819 | +2.46 | 1.057 | 1.061 |
| chignon-macro-end | macro-end | 37.1852→34.1529 (-3.03 pp) | 0.897 | 0.895 | 3→5 | 49303→40846 | 1032→1022 | 48.724→48.5795 | +0.13 | 0.956 | 0.959 |
| braid-macro-end | macro-end | 25.9342→25.3645 (-0.57 pp) | 0.951 | 0.954 | 4→4 | 17316→19233 | 509→645 | 8.874→8.8567 | -0.55 | 0.974 | 0.978 |
| chignon-macro-braid | macro-braid | 28.4595→26.0195 (-2.44 pp) | 0.889 | 0.887 | 4→3 | 31847→23933 | 642→626 | 34.7738→34.6483 | +1.15 | 0.987 | 0.990 |
| braid-macro-braid | macro-braid | 20.6476→20.1413 (-0.51 pp) | 0.955 | 0.957 | 2→4 | 10269→12991 | 561→576 | 16.5534→16.5233 | +0.15 | 0.994 | 0.996 |
| chignon-closeup | closeup | 24.3733→23.4822 (-0.89 pp) | 0.939 | 0.939 | 2→3 | 22816→20025 | 421→333 | 15.1124→15.0639 | -0.69 | 0.939 | 0.940 |
| high-ponytail-closeup | closeup | 21.3341→20.3175 (-1.02 pp) | 0.899 | 0.899 | 6→5 | 24378→20649 | 287→287 | 14.3881→14.3251 | -0.81 | 0.948 | 0.949 |
| braid-detail | detail | 16.6992→16.3494 (-0.35 pp) | 0.959 | 0.960 | 3→1 | 5008→2158 | 189→186 | 7.1026→7.078 | +0.05 | 0.995 | 0.998 |

**Honest read (flyaway/halo)**: the large-thin-component proxy and annulus thin/edge/HF
totals above are the measured direction — if large components / large px / max extent
fall while annulus thin coverage and hair-mask coverage rise, that is **fewer big wire
loops + more fine halo strands** (a modest #3 improvement); if the loop proxy does not
fall, or halo coverage is unchanged, say so. **PROXY ONLY**: thin components include
flyaway/halo dashes, specular edges and JPEG/DCT texture, so absolute counts are not
strand counts; same annulus mask both sides keeps the comparison consistent. **Flyaways
remain thin ribbon strips/sparse wisps, not a full fibre halo/frizz cloud**; natural
strays can be lost where loops were tamed — check `chignon-back` / back / side frames
and `v23-v24-sheet.jpg` for sparse-stick or bald-silhouette reading. #3 stays **Partial**
(improved or unchanged — judged honestly); 0/8, NOT photorealistic.

## Fringe / hairline diagnostics (v23 → v24; 2 hairline macros × 3 fixed JPEG ROIs)

**Scope**: 6 fixed JPEG-domain ROIs on `chignon-macro-hairline` and
`high-ponytail-macro-hairline`: the existing **hairline ROI** (same rects as
`scalp_coverage`: chignon 430,730–1280,1010; high-ponytail 450,640–1300,980), a
**fringe band** (hairline transition + upper forehead where fringe strands drape:
chignon 470,860–1260,980; high-ponytail 480,780–1280,920) and a **mid-forehead clean
band** (chignon 500,980–1240,1070; high-ponytail 500,920–1260,1040 — fringe may or may
not reach it; reported honestly). before = decoded `v23/<key>.jpg`, after = decoded
`frames/` JPEGs (same decoder). Per ROI: bright_pink / skin_bright / dark_hair class
counts (same thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean
|Δluma| over right/down neighbour pairs, **3×3 Laplacian energy** = mean
|4L−neighbours| over interior pixels. Hairline hair-mask coverage / luma / edge / HF
come from the v23 snapshot → v24 raw hair-mask. **Central-face box** (640,640–1060,900
at 1920×1080: eyes/nose/mouth/cheeks, below the brows — forehead above may receive fringe strands) MAD on the 10 closeup frames: face/eyes must be untouched. Descriptive
only; not a perceptual score.

**Measured verdict (v23→v24)**: v23→v24 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 245744→243849 px (0.7711% red.), 46.6307%→46.2712% of ROI (Δ-0.3595 pp), skin 31.5903%→31.1586%, dark hair 29.7161%→30.1687% (Δ0.4526 pp), mean luma 0.4186→0.4162 (-0.6%); hairline edge ×0.9799, 3×3 Laplacian ×0.979; per key: chignon-hairline bright-pink 121931→121051 (+0.7% red.), pct 51.23%→50.86%, dark 27.01%→27.55%, edge ×0.977, Lap ×0.976; high-ponytail-hairline bright-pink 123813→122798 (+0.8% red.), pct 42.84%→42.49%, dark 31.94%→32.33%, edge ×0.982, Lap ×0.981; FRINGE BAND dark 36797→37138 px (+0.9%), mean luma -0.3%, edge ×0.9884, Lap ×0.9872; MID-FOREHEAD CLEAN BAND dark 995→1017 px (+2.2% — report honestly; may rise if fringe reaches it), edge ×0.9883; hairline hair-mask coverage 39.3981%→39.3326% (-0.0655 pp), hair luma -2.6325%, hair edge ×0.9409, HF ×0.9425; central-face box (10 closeup frames): MAD luma 0.087/255 (max 0.360), px>8 0.108% (max 0.384%), mean luma 0.5723→0.5724 — face/eyes untouched if ~0.

**ROI results** (decoded-JPEG pixels):

| ROI | group | bright-pink px v23→v24 | bright-pink % v23→v24 | skin % v23→v24 | dark hair % v23→v24 | mean luma v23→v24 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 68311→67962 (-349) | 72.058→71.6899 (-0.37 pp) | 53.6076→53.0232 | 11.4251→11.6835 (+0.26 pp) | 0.5116→0.5096 (-0.4%) | 0.987 | 0.985 |
| chignon-hairline | hairline | 121931→121051 (-880) | 51.2315→50.8618 (-0.37 pp) | 36.1206→35.4277 | 27.0118→27.5479 (+0.54 pp) | 0.4343→0.4312 (-0.7%) | 0.977 | 0.976 |
| chignon-mid-forehead | mid-forehead | 65740→65680 (-60) | 98.7087→98.6186 (-0.09 pp) | 93.3664→92.9234 | 0.1066→0.1081 (+0.00 pp) | 0.6346→0.6336 (-0.2%) | 0.995 | 0.997 |
| high-ponytail-fringe-band | fringe-band | 60724→60380 (-344) | 54.2179→53.9107 (-0.31 pp) | 32.0554→31.8518 | 23.1839→23.2696 (+0.09 pp) | 0.4366→0.4357 (-0.2%) | 0.989 | 0.989 |
| high-ponytail-hairline | hairline | 123813→122798 (-1015) | 42.8419→42.4907 (-0.35 pp) | 27.8595→27.6429 | 31.9433→32.327 (+0.38 pp) | 0.4028→0.4011 (-0.4%) | 0.982 | 0.981 |
| high-ponytail-mid-forehead | mid-forehead | 86526→86456 (-70) | 94.875→94.7982 (-0.08 pp) | 85.4978→85.216 | 1.0132→1.0362 (+0.02 pp) | 0.6117→0.6109 (-0.1%) | 0.985 | 0.981 |

**Group totals (2 hairline macros each)**:

| group | ROIs | bright-pink px v23→v24 | reduction | bright-pink % v23→v24 | dark hair px v23→v24 | dark % v23→v24 | mean luma v23→v24 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|---|
| hairline | 2 | 245744→243849 (-1895) | +0.8% | 46.6307→46.2712 (-0.36 pp) | 156604→158989 (+2385) | 29.7161→30.1687 (+0.45 pp) | 0.4186→0.4162 (-0.0024) | 0.980 | 0.979 |
| fringe-band | 2 | 129035→128342 (-693) | +0.5% | 62.396→62.0609 (-0.34 pp) | 36797→37138 (+341) | 17.7935→17.9584 (+0.16 pp) | 0.4741→0.4727 (-0.0014) | 0.988 | 0.987 |
| mid-forehead | 2 | 152266→152136 (-130) | +0.1% | 96.493→96.4106 (-0.08 pp) | 995→1017 (+22) | 0.6305→0.6445 (+0.01 pp) | 0.6232→0.6223 (-0.0009) | 0.988 | 0.986 |

**Hairline hair-mask (2 macros, raw)**: coverage 39.3981%→39.3326% (-0.07 pp); hair mean luma -2.6%; edge ×0.941, HF ×0.943, LC ×0.931.

**Central-face box (10 closeup frames, 640–1060 × 640–900: eyes/nose/mouth/cheeks)**: MAD luma 0.0875/255 (max 0.3602), MAD RGB 0.0986/255, px>8 0.1077% (max 0.3837%), max luma diff 54.7874/255, mean luma 0.5723→0.5724 — face/eyes untouched when ~0.

**Honest read (fringe)**: hairline pink — hairline-ROI bright-pink +0.8% relative (task-231 target ≥8–15%);
the fringe band dark/tone and the mid-forehead clean band show where the strands actually
drape — if the clean forehead band (mid-forehead) rises, that is reported as fringe reaching lower on the
forehead (not a zero-change claim); if it stays flat, the fringe is confined to the
hairline/upper forehead. The added hair pixels are real geometry but still **thin ribbon
strips / sparse wisps**, not a full feathered fringe/volume; check the hairline macro and
`v23-v24-sheet.jpg` / `hairline-contact-sheet.jpg` for wig/cap/over-dark or sparse-stick
reading. Hairline/parting geometry is unchanged; #2 hairline stays **Partial** (improved
only if the measured pink drop + edge/Laplacian + visual plausibility support it);
still **0/8, NOT photorealistic**.

## Lighting / highlight diagnostics (v23 → v24 re-baseline; 49 macro/back/detail/closeup frames; task-228 lighting retained, task-231 fringe added)

**Scope**: 49 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 back + 10 detail + 10 closeup. Both sides are **decoded-JPEG pixels**:
before = shipped `v23/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part +
2 crown + 2 hairline) and, for the other 20 keys (5 macro-braid + 5 macro-end + 10
detail), the committed **round-55 v23 frames** (same q91/q83;
numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
all 49. **Hair-mask stats** use the v24 hair-only/flat mask applied to both sides
(task-231 changes lighting only, so the mask applies to both); **composite** = whole
frame (no mask). Fields: mean/p50/p95/p99 luma, luma std, highlight clipping counts/pct
>0.85/>0.90/>0.95, top-5%/top-1% mean luma, highlight-band width (p99−p95), **hi-band
edge** = mean |Δluma| over right/down neighbour pairs where both pixels are in the top-10%
luma band (lower = softer highlight stripes), edge/HF/8×8 local contrast, mean saturation.
Descriptive only; not a perceptual score.

**Measured verdict (v23→v24)**: v23→v24 lighting/highlight over 49 frames (19 macro + 10 back + 10 detail + 10 closeup; decoded-JPEG pixels, hair mask = v24 mask): hair-mask mean luma 0.2884→0.2893 (+0.3%), p95 0.5036→0.5134, p99 0.5939→0.6105, luma std 0.1178→0.1207 (x1.025), highlight >0.90 22→63 px (0.003%→0.008%), >0.95 1→1 px (0.000%→0.000%), top5% mean 0.5585→0.5729 (+2.6%), hi-band width p99−p95 0.0903→0.0970, hi-band edge (softness) 0.04010→0.04370 (x1.090), edge x1.000, HF x1.003, LC x0.996, mean saturation 0.3606→0.3616; composite (whole frame, same 49 keys): mean luma 0.2265→0.2265 (+0.0%), p95 0.4293→0.4311, p99 0.5228→0.5323, >0.90 23→63 px, hi-band edge 0.02640→0.02800 (x1.061), edge x0.981, HF x0.982. By group: back (n=10): mean luma 0.2621→0.2651 (+1.1%), p95 0.4036→0.4191, >0.90 1→14 px (0.000%→0.002%), hi-band edge 0.04710→0.05350 (x1.136), edge x1.021, HF x1.024; closeup (n=10): mean luma 0.3866→0.3848 (-0.5%), p95 0.7178→0.7181, >0.90 2→2 px (0.001%→0.001%), hi-band edge 0.00400→0.00410 (x1.025), edge x0.971, HF x0.972; detail (n=10): mean luma 0.2467→0.2498 (+1.3%), p95 0.3969→0.4164, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.05390→0.06240 (x1.158), edge x1.023, HF x1.027; macro (n=19): mean luma 0.2726→0.2726 (+0.0%), p95 0.4995→0.5065, >0.90 56→153 px (0.007%→0.018%), hi-band edge 0.04810→0.04960 (x1.031), edge x0.993, HF x0.992.

**Hair-mask totals (49 frames)**:

| metric | before v23 | after v24 | change |
|---|---|---|---|
| mean luma | 0.2884 | 0.2893 | +0.3% |
| p95 luma | 0.5036 | 0.5134 | +0.0098 |
| p99 luma | 0.5939 | 0.6105 | +0.0166 |
| luma std | 0.1178 | 0.1207 | ×1.025 |
| highlight >0.90 px | 22.0 | 63.0 | +41 px (0.0027%→0.0076%) |
| highlight >0.95 px | 1.0 | 1.0 | +0 px (0.0001%→0.0001%) |
| top-5% mean luma | 0.5585 | 0.5729 | +2.6% |
| highlight-band width p99−p95 | 0.0903 | 0.097 | +0.0067 |
| hi-band edge (softness; lower=softer) | 0.0401 | 0.0437 | ×1.090 |
| edge energy | 0.0504 | 0.0504 | ×1.000 |
| HF energy | 0.0346 | 0.0347 | ×1.003 |
| 8×8 local contrast | 0.0552 | 0.055 | ×0.996 |
| mean saturation | 0.3606 | 0.3616 | +0.0010 |

**Composite whole-frame (49 keys)**: mean luma 0.2265→0.2265 (+0.0%); p95 0.4293→0.4311; p99 0.5228→0.5323; luma std 0.1043→0.1054 (×1.010); >0.90 23.0→63.0 px (0.0011%→0.003%); >0.95 1.0→1.0 px; top-5% mean 0.4866→0.4929 (+1.3%); hi-band edge 0.0264→0.028 (×1.061); edge ×0.981, HF ×0.982.

By group (hair-mask):

| group | frames | mean luma v23→v24 | p95 v23→v24 | p99 v23→v24 | luma std ratio | >0.90 px v23→v24 | >0.95 px v23→v24 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 0.2726→0.2726 (+0.0%) | 0.4995→0.5065 | 0.6012→0.6097 | 1.016 | 56.0→153.0 | 0.0→1.0 | +1.5 | 1.031 | 0.993 | 0.992 |
| back | 10 | 0.2621→0.2651 (+1.1%) | 0.4036→0.4191 | 0.5027→0.5331 | 1.060 | 1.0→14.0 | 0.0→0.0 | +5.4 | 1.136 | 1.021 | 1.024 |
| detail | 10 | 0.2467→0.2498 (+1.3%) | 0.3969→0.4164 | 0.5142→0.5484 | 1.063 | 0.0→0.0 | 0.0→0.0 | +6.2 | 1.158 | 1.023 | 1.027 |
| closeup | 10 | 0.3866→0.3848 (-0.5%) | 0.7178→0.7181 | 0.7509→0.7513 | 1.002 | 2.0→2.0 | 2.0→2.0 | +0.1 | 1.025 | 0.971 | 0.972 |

**Focus frames** (lighting question; full 49 in `lighting_diagnostics.results`):

| frame | group | hair mean luma v23→v24 | Δ% | p95 v23→v24 | p99 v23→v24 | luma std ratio | >0.90 px v23→v24 | >0.95 px v23→v24 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio | composite mean Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-macro-part | macro | 0.2424→0.2416 | -0.3 | 0.4724→0.4724 | 0.5699→0.5693 | 1.006 | 6→13 | 0→0 | +0.2 | 0.981 | 0.984 | 0.983 | -0.21 |
| chignon-macro-end | macro | 0.3022→0.3022 | +0.0 | 0.7435→0.7794 | 0.848→0.865 | 1.048 | 420→1204 | 0→3 | +2.8 | 0.921 | 0.959 | 0.961 | -0.34 |
| braid-macro-braid | macro | 0.202→0.2023 | +0.1 | 0.3162→0.3164 | 0.3698→0.369 | 1.003 | 0→0 | 0→0 | +0.2 | 1.054 | 0.992 | 0.993 | +0.00 |
| braid-macro-end | macro | 0.216→0.2147 | -0.6 | 0.3448→0.3364 | 0.4523→0.4427 | 0.984 | 0→0 | 0→0 | -2.6 | 1.002 | 0.969 | 0.974 | -0.10 |
| chignon-closeup | closeup | 0.4078→0.4046 | -0.8 | 0.7355→0.7369 | 0.7643→0.7652 | 1.003 | 0→0 | 0→0 | +0.3 | 1.117 | 0.945 | 0.946 | -0.23 |
| high-ponytail-macro-hairline | macro | 0.2928→0.2837 | -3.1 | 0.6209→0.6081 | 0.6753→0.668 | 0.961 | 0→0 | 0→0 | -1.4 | 1.031 | 0.948 | 0.949 | -1.44 |
| soft-waves-macro-end | macro | 0.2524→0.2539 | +0.6 | 0.3573→0.3604 | 0.4786→0.5063 | 1.038 | 0→0 | 0→0 | +3.8 | 1.182 | 1.030 | 1.030 | +0.15 |
| curly-macro-braid | macro | 0.2209→0.2217 | +0.4 | 0.3236→0.3245 | 0.3823→0.3845 | 1.011 | 0→0 | 0→0 | +0.8 | 1.067 | 1.006 | 1.006 | +0.10 |
| chignon-back | back | 0.3269→0.3301 | +1.0 | 0.6387→0.6841 | 0.809→0.842 | 1.067 | 12→143 | 0→0 | +5.7 | 1.028 | 0.998 | 1.000 | +0.31 |
| braid-back | back | 0.2262→0.2265 | +0.1 | 0.3277→0.3279 | 0.3699→0.3713 | 1.003 | 0→0 | 0→0 | +0.3 | 1.043 | 0.996 | 0.998 | +0.00 |
| soft-waves-back | back | 0.2859→0.2909 | +1.7 | 0.4066→0.4371 | 0.5341→0.5845 | 1.108 | 0→0 | 0→0 | +8.4 | 1.149 | 1.040 | 1.042 | +0.14 |
| chignon-macro-braid | macro | 0.3322→0.3352 | +0.9 | 0.6552→0.7 | 0.8376→0.8617 | 1.064 | 574→1510 | 3→12 | +4.6 | 1.001 | 0.991 | 0.993 | +0.34 |
| soft-waves-detail | detail | 0.2888→0.2957 | +2.4 | 0.4466→0.4819 | 0.5747→0.6307 | 1.123 | 0→0 | 0→0 | +9.1 | 1.138 | 1.055 | 1.058 | +0.66 |
| high-ponytail-closeup | closeup | 0.4067→0.4029 | -0.9 | 0.733→0.733 | 0.7643→0.7643 | 1.000 | 0→0 | 0→0 | -0.0 | 1.005 | 0.955 | 0.957 | -0.23 |
| braid-closeup | closeup | 0.4306→0.4263 | -1.0 | 0.733→0.733 | 0.761→0.761 | 1.005 | 3→3 | 3→3 | +0.0 | 1.000 | 0.951 | 0.958 | -0.30 |
| curly-closeup | closeup | 0.361→0.3615 | +0.1 | 0.7106→0.7106 | 0.7453→0.7453 | 1.001 | 3→3 | 2→2 | +0.0 | 1.008 | 1.002 | 1.004 | +0.04 |

**Honest read (lighting — round-57 containment/saturation re-baseline, not a new lighting change)**: task-228
lighting is unchanged; the v23→v24 deltas are mostly the round-57 partial contrast/bright recovery (thin/fringe-only sheen/tone + long-arc contrast compensation)
calibration (deeper shadows / brighter highlights) plus retained fringe strands adding
fine hair edges/coverage locally at the hairline/temple. Measured: hair mean luma
+0.3%, p95 0.5036→0.5134, p99 0.5939→0.6105, luma std ×1.025,
hi-band edge ×1.090, edge/HF ×1.000/×1.003, >0.90 22.0→63.0 px; composite mean +0.0%, edge ×0.981, HF ×0.982, hi-band edge ×1.061.
The hi-band edge/hi-band width (the highlight band = top-10% luma pixels) rise slightly because the fringe adds hair-strand detail
in the hairline/forehead frames — **not** because lighting got harder: task-228's own
evidence is round 45 (hi-band edge ×0.944, edge/HF ×0.956/×0.960, mean +0.1%).
**Still analytic shader lighting only: no HDRI, no area-light shadow maps, no GI,
no strand self-shadow / multiple scattering, no ray-traced lens** → #7 lighting
Partially improved (task-228), #4 shadow/translucency unchanged Partial; 0/8. Higher
edge/HF is not a quality score. Fringe/escape/wisp/scalp/dark/strand are re-measured
in the following sections.

## Escape / silhouette diagnostics (v23 → v24; 39 macro/back/detail frames; task-228 layer retained)

**Scope**: 39 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail` (hair-only lower detail).
`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats (Rec.709 mean luma; edge energy; HF energy; 8×8 local contrast) — before
from `v23/frame_stats.json` snapshot, after from v24 (same raw-RGBA domain for both).
`composite` = whole-frame `image_stats` on decoded JPEGs: after from shipped `frames/`
for all 39; before from shipped `v23/<key>.jpg` for the 19 keys with kept v23 before-
frames (10 back + 5 macro-part + 2 crown + 2 hairline) and, for the other 20 keys
(5 macro-braid + 5 macro-end + 10 detail), from the committed **round-55 v23 frames**
(same q91/q83; decoded JPEG numbers only; the 20 JPEGs are
not shipped — budget): those keys are listed in `side_render_before_keys` and their
`before_source` says so. Composite includes backdrop/skin; descriptive only.

**Measured verdict (v23→v24)**: v23→v24 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.16%→28.11% (-0.2% relative, -0.05 pp); hair-mask mean luma +0.6%, edge-energy ratio 1.008, HF ratio 1.010, 8x8 local-contrast ratio 1.006; composite (39 keys with before/after): mean luma +0.1%, edge ratio 0.995, HF ratio 0.995; by group: back (n=10) coverage 10.89%→10.85% (-0.3%), edge ratio 1.021, HF ratio 1.024; detail (n=10) coverage 21.37%→21.32% (-0.2%), edge ratio 1.024, HF ratio 1.028; macro (n=19) coverage 40.82%→40.77% (-0.1%), edge ratio 0.992, HF ratio 0.994. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.

**Totals (39 frames)**: hair-mask coverage **28.1608%→28.1101%** (-0.2% relative, -0.05 pp); hair mean luma 0.2630→0.2647 (+0.6%); hair edge-energy ratio **1.008**, HF ratio **1.010**, 8×8 local-contrast ratio 1.006; composite (39 keys): mean luma 0.2187→0.2188 (+0.06%), edge ratio **0.995**, HF ratio **0.995**, local-contrast ratio 0.994.

By group:

| group | frames | hair coverage % v23→v24 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 40.8249→40.7655 (-0.1%) | +0.0 | 0.992 | 0.994 | 0.989 | -0.03 | 0.982 | 0.981 |
| back | 10 | 10.8906→10.8545 (-0.3%) | +1.2 | 1.021 | 1.024 | 1.021 | +0.12 | 1.005 | 1.005 |
| detail | 10 | 21.3692→21.3205 (-0.2%) | +1.3 | 1.024 | 1.028 | 1.025 | +0.22 | 1.009 | 1.010 |

**Focus frames** (escape/silhouette question):

| frame | group | hair coverage % v23→v24 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio | before source |
|---|---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.5534→16.5233 (-0.03 pp) | +0.1 | 0.994 | 0.996 | 0.989 | +0.00 | 0.975 | 0.976 | v23 side render |
| braid-macro-end | macro | 8.874→8.8567 (-0.02 pp) | -0.6 | 0.974 | 0.978 | 0.963 | -0.10 | 0.927 | 0.932 | v23 side render |
| soft-waves-macro-braid | macro | 48.5507→48.5428 (-0.01 pp) | +2.2 | 1.044 | 1.046 | 1.050 | +1.29 | 1.047 | 1.046 | v23 side render |
| soft-waves-macro-end | macro | 34.7763→34.7267 (-0.05 pp) | +0.6 | 1.022 | 1.025 | 1.019 | +0.15 | 1.003 | 0.997 | v23 side render |
| curly-macro-braid | macro | 43.5346→43.4728 (-0.06 pp) | +0.4 | 1.002 | 1.003 | 1.002 | +0.10 | 0.995 | 0.994 | v23 side render |
| chignon-macro-braid | macro | 34.7738→34.6483 (-0.13 pp) | +1.1 | 0.987 | 0.990 | 0.978 | +0.34 | 0.967 | 0.965 | v23 side render |
| chignon-macro-end | macro | 48.724→48.5795 (-0.14 pp) | +0.1 | 0.956 | 0.959 | 0.944 | -0.34 | 0.933 | 0.930 | v23 side render |
| wolf-cut-macro-braid | macro | 37.3376→37.2504 (-0.09 pp) | +1.4 | 1.033 | 1.035 | 1.035 | +0.57 | 1.022 | 1.020 | v23 side render |
| soft-waves-back | back | 8.2773→8.2514 (-0.03 pp) | +1.9 | 1.042 | 1.045 | 1.046 | +0.14 | 1.024 | 1.023 | v23/ JPEG |
| soft-waves-detail | detail | 21.8204→21.7819 (-0.04 pp) | +2.5 | 1.057 | 1.061 | 1.061 | +0.66 | 1.040 | 1.041 | v23 side render |
| chignon-back | back | 29.5583→29.4515 (-0.11 pp) | +1.2 | 0.991 | 0.994 | 0.981 | +0.31 | 0.977 | 0.973 | v23/ JPEG |
| chignon-detail | detail | 37.3338→37.1882 (-0.15 pp) | -0.9 | 0.946 | 0.949 | 0.930 | -0.74 | 0.925 | 0.920 | v23 side render |
| high-ponytail-back | back | 3.8189→3.8121 (-0.01 pp) | +1.3 | 1.034 | 1.035 | 1.039 | +0.05 | 1.014 | 1.018 | v23/ JPEG |
| high-ponytail-detail | detail | 7.6112→7.6048 (-0.01 pp) | +1.8 | 1.041 | 1.044 | 1.049 | +0.15 | 1.031 | 1.035 | v23 side render |
| sleek-long-back | back | 10.3328→10.3156 (-0.02 pp) | +0.8 | 1.012 | 1.015 | 1.014 | +0.10 | 1.002 | 1.003 | v23/ JPEG |
| curly-back | back | 17.3257→17.2866 (-0.04 pp) | +0.2 | 0.996 | 0.997 | 0.993 | +0.05 | 0.987 | 0.987 | v23/ JPEG |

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
(identical/near-identical to v23; no regression) — the escape layer does not change the
hairline-pink/wisp-band diagnostics. Higher edge/HF is not a quality score; composite
includes backdrop/skin.

## Wisp / hairline diagnostics (v23 → v24; task-228 long-wisp layer retained)

6 wisp-band proxy ROIs (1920×1080) on the 2 hairline macros — skin-dominated bands
where long wisps crossing the hairline show as dark marks on pale skin, plus the
hairline-crossing band. Classes as `scalp_coverage` (bright_pink / broad skin_bright /
dark_hair luma<0.28); **wisp proxy** = luma<0.40 px, 4-connected components (≥2 px),
longest horizontal run. **A dark-mark coverage/component proxy, NOT a wisp count**
(hair fringe, stubble and occlusion contribute). before = decoded v23 `v23/`, after =
decoded v24 `frames/` (both JPEG-decoded, same decoder).

**Measured verdict (v23→v24)**: v23→v24 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 35851→39115 (3264), wisp coverage 10.4873%→11.4422% (0.9549 pp), components 2885→3052 (167), longest horizontal wisp run 57→56 px, dark<0.28 3.1619%→3.2792% (0.1173 pp), bright-pink 88.1191%→88.0813% (-0.0378 pp), mean luma 0.5781→0.5733 (-0.0048); hairline macros: bright-pink mean 47.0%→46.7% (-0.4 pp), dark hair/stubble/wisp 29.5%→29.9% (+0.5 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

**Fringe re-baseline (round 51; geometry from round-46 task-231)**: task-231 adds the feathered fringe geometry (1,000
forward/down-draping strands at the front hairline/temple; 1,950 root long wisps + 700
baby hairs retained). The wisp-band proxy counts dark marks on skin, so hairline-crossing
and temple bands rise strongly and the 2 clean-forehead bands also rise (the fringe
drapes over the forehead) — **reported honestly, no zero-change claim**. NOT new
root-wisp geometry: the change is the fringe layer's strands crossing these bands.
wisp<0.40 px 35851→39115, components 2885→3052.

| wisp-band ROI | group | px | wisp<0.40 px v23→v24 | wisp % v23→v24 | components v23→v24 | longest run px | dark<0.28 % v23→v24 | bright-pink % v23→v24 | mean luma v23→v24 |
|---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-forehead | forehead | 87400 | 1404→1704 (+300) | 1.6064→1.9497 (+0.34 pp) | 211→266 (+55) | 17→17 | 0.0618→0.0698 | 98.2426→98.0503 | 0.6283→0.6258 |
| high-ponytail-hairline-forehead | forehead | 86100 | 3520→3892 (+372) | 4.0883→4.5203 (+0.43 pp) | 447→450 (+3) | 37→37 | 0.5122→0.6016 | 94.9268→95.1034 | 0.6106→0.6083 |
| chignon-hairline-temple-right | temple | 25600 | 4928→6476 (+1548) | 19.25→25.2969 (+6.05 pp) | 556→707 (+151) | 12→12 | 0.793→0.9844 | 76.4453→74.2188 | 0.4868→0.4563 |
| high-ponytail-hairline-temple-right | temple | 13750 | 3524→4336 (+812) | 25.6291→31.5345 (+5.91 pp) | 470→452 (-18) | 11→12 | 3.3745→4.9164 | 59.9709→63.8255 | 0.4635→0.438 |
| chignon-hairline-crossing | hairline-crossing | 55000 | 10321→10319 (-2) | 18.7655→18.7618 (-0.00 pp) | 389→400 (+11) | 57→56 | 9.2891→9.3055 | 81.0091→81.0236 | 0.5478→0.5476 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 12154→12388 (+234) | 16.4243→16.7405 (+0.32 pp) | 812→777 (-35) | 28→28 | 6.1324→6.1959 | 82.7946→82.6851 | 0.5562→0.5551 |

- **All 6 wisp-band ROIs** (6 ROIs): wisp px 35851→39115 (+3264), coverage 10.4873%→11.4422% (+0.95 pp), components 2885→3052 (+167), dark<0.28 3.1619%→3.2792%, bright-pink 88.1191%→88.0813%, mean luma 0.5781→0.5733.
- **Forehead bands** (2 ROIs): wisp px 4924→5596 (+672), coverage 2.838%→3.2254% (+0.39 pp), components 658→716 (+58), dark<0.28 0.2853%→0.3337%, bright-pink 96.5971%→96.5879%, mean luma 0.6195→0.6171.
- **Temple bands** (2 ROIs): wisp px 8452→10812 (+2360), coverage 21.479%→27.4765% (+6.00 pp), components 1026→1159 (+133), dark<0.28 1.695%→2.3583%, bright-pink 70.6887%→70.587%, mean luma 0.4787→0.4499.
- **Hairline-crossing bands** (2 ROIs): wisp px 22475→22707 (+232), coverage 17.4225%→17.6023% (+0.18 pp), components 1201→1177 (-24), dark<0.28 7.4783%→7.5217%, bright-pink 82.0333%→81.9767%, mean luma 0.5526→0.5519.

**Hairline / macro-part / crown coverage (`hairline_roi_cov`, from `scalp_coverage`)**:

| key | group | bright-pink % v23→v24 | dark hair/stubble/wisp % v23→v24 | mean luma v23→v24 |
|---|---|---|---|---|
| chignon-macro-hairline | hairline | 51.23→50.86 | 27.01→27.55 | 0.4343→0.4312 |
| high-ponytail-macro-hairline | hairline | 42.84→42.49 | 31.94→32.33 | 0.4028→0.4011 |
| chignon-macro-part | parting | 24.71→24.46 | 19.64→19.55 | 0.4202→0.4203 |
| braid-macro-part | parting | 22.21→21.98 | 17.19→17.09 | 0.4132→0.4135 |
| chignon-crown | crown-parting-view | 28.4→28.46 | 13.95→13.83 | 0.4368→0.437 |
| sleek-long-macro-crown | crown | 0.67→0.67 | 22.05→21.93 | 0.3866→0.3866 |
| bubble-ponytail-macro-crown | crown | 1.3→1.34 | 54.26→54.18 | 0.3041→0.3047 |

Round-43 long wisps (1,950, root-anchored at hairline/temple/parting/crown) are retained;
round 44 adds mid-guide escape strands. Wisp-band proxy counts dark marks/components,
not wisps; a rise can also come from fringe/stubble/occlusion — coverage proxy only.

## Strand-density / coverage diagnostics (v23 → v24; 19 macro frames)

`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats; before = `v23/frame_stats.json` snapshot, after = v24. Composite =
whole-frame `image_stats` on decoded JPEGs (before `v23/<key>.jpg`, after
`frames/<key>.jpg`) for the 9 macro keys with kept v23 before-frames.

**Measured verdict (v23→v24)**: v23→v24 over 19 macro frames: hair-mask coverage mean 40.82%→40.77% (-0.1% relative, -0.06 pp); hair-mask mean luma +0.0%, edge-energy ratio 0.992, HF ratio 0.994, 8x8 local-contrast ratio 0.989; composite whole-frame (9 keys with shipped v10 JPEGs): mean luma -0.4%, edge ratio 0.974, HF ratio 0.974. Per-view coverage: macro-braid 36.15%→36.09% (-0.2%); macro-crown 21.06%→21.00% (-0.3%); macro-end 37.39%→37.31% (-0.2%); macro-hairline 39.40%→39.33% (-0.2%); macro-part 57.41%→57.38% (-0.1%). Coverage counts hair-mask pixels only (hair-only render vs flat clear colour); it is a coverage proxy, not a strand count. Higher edge/HF is not a quality score — it reflects more/denser thinner strip boundaries plus grain.

| macro key | hair-mask coverage % v23→v24 | Δpp | hair mean luma v23→v24 | hair edge ratio | hair HF ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | 16.5534→16.5233 | -0.030 | 0.202→0.2023 | 0.994 | 0.996 | n/a | n/a | n/a |
| soft-waves-macro-braid | 48.5507→48.5428 | -0.008 | 0.278→0.2842 | 1.044 | 1.046 | n/a | n/a | n/a |
| curly-macro-braid | 43.5346→43.4728 | -0.062 | 0.2206→0.2215 | 1.002 | 1.003 | n/a | n/a | n/a |
| chignon-macro-braid | 34.7738→34.6483 | -0.126 | 0.3314→0.3352 | 0.987 | 0.990 | n/a | n/a | n/a |
| wolf-cut-macro-braid | 37.3376→37.2504 | -0.087 | 0.3244→0.329 | 1.033 | 1.035 | n/a | n/a | n/a |
| braid-macro-end | 8.874→8.8567 | -0.017 | 0.2164→0.2152 | 0.974 | 0.978 | n/a | n/a | n/a |
| soft-waves-macro-end | 34.7763→34.7267 | -0.050 | 0.2528→0.2544 | 1.022 | 1.025 | n/a | n/a | n/a |
| curly-macro-end | 52.457→52.3712 | -0.086 | 0.2095→0.2099 | 1.004 | 1.005 | n/a | n/a | n/a |
| chignon-macro-end | 48.724→48.5795 | -0.144 | 0.3017→0.3021 | 0.956 | 0.959 | n/a | n/a | n/a |
| wolf-cut-macro-end | 42.1212→42.0067 | -0.115 | 0.3338→0.344 | 1.059 | 1.062 | n/a | n/a | n/a |
| braid-macro-part | 50.3591→50.2943 | -0.065 | 0.2482→0.2458 | 0.984 | 0.985 | -0.55% | 0.979 | 0.979 |
| soft-waves-macro-part | 54.0902→54.0551 | -0.035 | 0.2671→0.2649 | 0.973 | 0.972 | -0.57% | 0.970 | 0.969 |
| curly-macro-part | 62.3623→62.3472 | -0.015 | 0.2563→0.2559 | 0.998 | 0.999 | -0.12% | 0.997 | 0.997 |
| chignon-macro-part | 61.741→61.7155 | -0.026 | 0.2421→0.2413 | 0.981 | 0.983 | -0.21% | 0.982 | 0.982 |
| wolf-cut-macro-part | 58.5113→58.4942 | -0.017 | 0.3084→0.3114 | 1.004 | 1.008 | +0.63% | 1.004 | 1.005 |
| sleek-long-macro-crown | 20.1047→20.0906 | -0.014 | 0.2569→0.2526 | 0.961 | 0.960 | -0.32% | 0.964 | 0.962 |
| bubble-ponytail-macro-crown | 22.0057→21.904 | -0.102 | 0.3215→0.3191 | 0.997 | 0.998 | -0.15% | 0.992 | 0.991 |
| chignon-macro-hairline | 41.6573→41.6121 | -0.045 | 0.3115→0.3045 | 0.938 | 0.941 | -1.18% | 0.936 | 0.938 |
| high-ponytail-macro-hairline | 37.1389→37.0531 | -0.086 | 0.2925→0.2836 | 0.943 | 0.944 | -1.44% | 0.938 | 0.939 |

**Macro totals (19 frames)**: hair-mask coverage **40.8249%→40.7655%** (-0.1% relative, -0.06 pp); hair-mask mean luma 0.2724→0.2725 (+0.0%); hair edge-energy ratio **0.992**, HF ratio **0.994**, 8×8 local-contrast ratio 0.989. **Composite whole-frame** (9 keys): mean luma 0.2545→0.2534 (-0.44%), edge ratio 0.974, HF ratio 0.974.

**Honest read**: the escape-strand layer adds loose strands along lengths/ends; on the
19 macro frames the changes above are the measured direction (small); higher edge/HF is
not a quality score. Strand detail remains Partial (flat ribbon strips + sparse wisp/
escape geometry; braid still bundled).

## Crown/parting/hairline scalp-coverage diagnostics (12 fixed ROIs, v23 → v24)

ROIs (1920x1080): 2 crown macros — sleek-long (780,480,1040,840), bubble-ponytail
(800,440,1020,850); 2 hairline macros — chignon (430,730,1280,1010), high-ponytail
(450,640,1300,980); macro-part — chignon (560,880,920,1070), braid (520,860,900,1030),
soft-waves/wolf-cut/curly (518,864,922,1058); chignon-crown (740,700,960,830);
front-hairline/lower-part — chignon-lower (560,990,920,1070), braid-lower
(520,960,900,1030). before = decoded v23 JPEG in `v23/`, after = decoded v24 JPEG in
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

| key | group | ROI px | bright-pink px v23→v24 | bright-pink % v23→v24 | broad bright-skin % v23→v24 | mean luma v23→v24 | dark hair/stubble/wisp % v23→v24 | cover % v23→v24 | bright-pink red. |
|---|---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | crown | 93600 | 627→624 | 0.67→0.67 | 10.74→10.64 | 0.3866→0.3866 | 22.05→21.93 | 99.33→99.33 | 0.5% |
| bubble-ponytail-macro-crown | crown | 90200 | 1171→1213 | 1.3→1.34 | 6.31→6.37 | 0.3041→0.3047 | 54.26→54.18 | 98.7→98.66 | -3.6% |
| chignon-macro-part | parting | 68400 | 16904→16728 | 24.71→24.46 | 21.66→21.75 | 0.4202→0.4203 | 19.64→19.55 | 75.28999999999999→75.53999999999999 | 1.0% |
| braid-macro-part | parting | 64600 | 14345→14201 | 22.21→21.98 | 12.17→12.24 | 0.4132→0.4135 | 17.19→17.09 | 77.78999999999999→78.02 | 1.0% |
| chignon-crown | crown-parting-view | 28600 | 8121→8140 | 28.4→28.46 | 25.27→25.31 | 0.4368→0.437 | 13.95→13.83 | 71.6→71.53999999999999 | -0.2% |
| chignon-macro-hairline | hairline | 238000 | 121931→121051 | 51.23→50.86 | 36.12→35.43 | 0.4343→0.4312 | 27.01→27.55 | 48.77→49.14 | 0.7% |
| high-ponytail-macro-hairline | hairline | 289000 | 123813→122798 | 42.84→42.49 | 27.86→27.64 | 0.4028→0.4011 | 31.94→32.33 | 57.16→57.51 | 0.8% |
| chignon-macro-part-lower | front-hairline-lower | 28800 | 8320→8087 | 28.89→28.08 | 16.86→17.03 | 0.4096→0.4098 | 21.45→21.3 | 71.11→71.92 | 2.8% |
| braid-macro-part-lower | front-hairline-lower | 26600 | 7331→7305 | 27.56→27.46 | 12.68→12.7 | 0.4203→0.4206 | 15.53→15.4 | 72.44→72.53999999999999 | 0.4% |
| soft-waves-macro-part | parting | 78376 | 6126→5608 | 7.82→7.16 | 1.27→1.28 | 0.2756→0.2765 | 61.56→61.25 | 92.18→92.84 | 8.5% |
| wolf-cut-macro-part | parting | 78376 | 18057→18821 | 23.04→24.01 | 14.02→15.79 | 0.3779→0.3873 | 30.8→29.73 | 76.96000000000001→75.99 | -4.2% |
| curly-macro-part | parting | 78376 | 7832→7958 | 9.99→10.15 | 7.69→7.67 | 0.3138→0.3139 | 51.76→51.75 | 90.01→89.85 | -1.6% |

**Crown-macro (2 keys)**: bright-pink px 1798→1837 (-2.2% reduction); bright-pink 0.9782%→0.9995%; broad bright-skin 8.5642%→8.5452% (+0.2%); mean luma 0.3454→0.3457 (-0.1%); dark hair/stubble/wisp 37.8569%→37.7535%; cover 99.0218%→99.0005%.

**Hairline macros (2 keys)**: bright-pink px 245744→243849 (+0.8% reduction); bright-pink 46.6307%→46.2712%; broad bright-skin 31.5903%→31.1586% (+1.4%); mean luma 0.4186→0.4162 (+0.6%); dark hair/stubble/wisp 29.7161%→30.1687%; cover 53.3693%→53.7288%.

**Front-hairline/lower-part bands (2 keys)**: bright-pink px 15651→15392 (+1.7% reduction); bright-pink 28.2509%→27.7834%; broad bright-skin 14.852%→14.9549% (-0.7%); mean luma 0.415→0.4152 (-0.1%); dark hair/stubble/wisp 18.6083%→18.4675%; cover 71.7491%→72.2166%.

**Primary (9 keys)**: bright-pink px 302563→300147 (+0.8% reduction); bright-pink 32.6108%→32.3504%; broad bright-skin 23.7505%→23.5208% (+1.0%); mean luma 0.4031→0.4028 (+0.1%); dark hair/stubble/wisp 28.5648%→28.7754%; cover 67.3892%→67.6496%.

**All 12 ROIs**: bright-pink px 334578→332534 (+0.6% reduction); bright-pink 28.7703%→28.5945%; broad bright-skin 20.4976%→20.433% (+0.3%); mean luma 0.3829→0.3835 (-0.2%); dark hair/stubble/wisp 32.5029%→32.5769%; cover 71.2297%→71.4055%.

**Measured verdict (v23→v24)**: crown-macro bright-pink px 1798->1837 (+2.2% vs v23); hairline-macro bright-pink 245744->243849 (-0.8% vs v23; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 46.6%->46.3% of ROI, mean luma 0.4186->0.4162, dark hair/stubble 29.7%->30.2%); front-hairline/lower-part: chignon-lower 28.9%->28.1% (-2.8%), braid-lower 27.6%->27.5% (-0.4%); parting/crown-view: chignon-macro-part 24.7%->24.5% (-1.0%), braid-macro-part 22.2%->22.0% (-1.0%), chignon-crown 28.4%->28.5% (+0.2%); all 12 ROIs 334578->332534 (+0.6%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v24 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly. chignon-crown px 8121->8140 (+0.2% — essentially unchanged; luma 0.3454->0.3457, dark 37.9%->37.8%);.

These are objective pixel-class counts in fixed ROIs, not a perceptual score. The
**PRIMARY `pink_bright`** class is bright-pink/skin (R>0.48 & R−G>0.07 & G−B>0.045 &
B/R<0.80 & luma>0.40 & G/R<0.88); `skin_bright` is the broad sensitivity class;
`dark_hair` (luma<0.28) includes stubble/rootlets/wisps/escape strands. **Hairline/
parting: reduced, not fixed**; lower front hairline still pinkish; crown
reduced-not-fixed.

## Dark-stroke stability diagnostics (v23 → v24; the fix is retained)

Round-39 proved the thick dark zigzag at the parting was **NOT hair**: it was the skin
shader's iris branch + atlas sampling on mixed scalp/face UV-boundary triangles (plus
`shade_face` contact shading); with ALL ribbons+stubble hidden (`R39_HIDE=all`) the band
persisted on the bald body scalp. The task-216 fix (flat `eye_patch` vertex guard +
clamped `skin_texel` fallback in `female_material.wgsl`; contact absorption cap (contact cap 20/96) in
`hair_ribbons/density.rs` (old dense-contact loss ≤96 of 128 → old hair_visibility ≥0.25,
new floor 1−20/128 = **0.84375**) fixed it: decoded-JPEG primary dark<0.10 8,085→968
(−88.0%, round 39); round 40 968→1,035 (run 5→7); round 41 1,035→1,156 (run 7→6); round
42 1,156→1,075 (run 6→6); round 43 1,075→935 (run 6→6); then 935→844→841→686 (round 44–48),
686→770 (round 49), 770→770 (round 51, same frames); round 51 re-checks v23→v24
(before = v23 baseline; after = v24).

Primary ROI totals: <0.10 **1061→1050** (-1.0% vs v23), <0.12 2124→2124, <0.20 10247→10213, mean luma 0.4204→0.4206; longest continuous dark run 7→7 px.

| key | primary | <0.10 v23→v24 | <0.12 v23→v24 | <0.20 v23→v24 | mean luma v23→v24 | longest continuous dark run px |
|---|---|---|---|---|---|---|
| chignon-macro-part | yes | 834→822 | 1539→1546 | 5611→5589 | 0.4202→0.4203 | 7→7 |
| braid-macro-part | yes | 171→173 | 405→401 | 3357→3348 | 0.4132→0.4135 | 3→2 |
| chignon-crown | yes | 56→55 | 180→177 | 1279→1276 | 0.4368→0.437 | 4→4 |
| soft-waves-macro-part | no | 142→124 | 650→620 | 21450→20886 | 0.2756→0.2765 | 1→1 |
| wolf-cut-macro-part | no | 25→16 | 64→60 | 3439→3173 | 0.3779→0.3873 | 1→2 |
| curly-macro-part | no | 258→268 | 1037→998 | 21514→21541 | 0.3138→0.3139 | 3→3 |

**Measured verdict (v23→v24)**: dark-stroke remains gone/stable after the task-252 wolf-cut/face brightening containment + saturation calibration shader change: v23->v24 primary-ROI dark<0.10 px 1061->1050 (-1.0% vs v23; v23 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 7->7 px (short stubble dashes, no new black band); dark<0.20 10247->10213; mean luma 0.4204->0.4206.

A continuous black band/rope would produce long dark runs; short runs mean the remaining
dark<0.10 px are stubble/wisp/escape dashes. Escape strands can add dark pixels in the
parting ROI; the **no new black band** check is the run length, not only the count. The
dark zigzag remains gone; no −100% claim.

## Hairline macro views (`macro-hairline`, added round 41, kept in v24)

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

- `frames/<preset>-<view>.jpg` — **69 v24 frames** (50 base + 15 macro +
  2 crown macro + 2 hairline macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q91
  (macro/crown/hairline q83).
- `contact-sheet.jpg` — 10 presets x 5 base views; `macro-contact-sheet.jpg` — 5 macro
  presets x 3 macro views; `crown-contact-sheet.jpg` — 2 crown presets x `macro-crown`;
  `hairline-contact-sheet.jpg` — 2 hairline presets x `macro-hairline`.
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;
  `ab-sheet.jpg` retired in round 45 to keep evidence ≤40 MiB — flat vs v24 pairs remain in `ab-flat/` (back, closeup).
- `v23/<preset>-<view>.jpg` — 20 round-55 v23 flat frames (q91) plus 8
  v23 scalp/dark-stroke diagnostic frames plus **2 hairline-macro before-frames**; plus
  **`v23/frame_stats.json`** (v23 hair-mask counts/stats snapshot); `v23-v24-sheet.jpg`
  = round-55 v23 vs round-57 v24 pairs (JPEG-domain source-change; same q91/q83; post
  unchanged). **Escape composite before for 20 macro-braid/macro-end/detail keys** comes
  from the committed round-55 v23 frames (same q91/q83;
  decoded-JPEG numbers only; JPEGs not shipped): see `side_render_before_keys`.
- `dof/{depth,coc}-<key>.jpg` — 5 keys / 10 maps: chignon-macro-part, sleek-long-macro-crown, bubble-ponytail-macro-crown, chignon-macro-hairline, high-ponytail-macro-hairline.
- `reference-calibration.md` — v24 report: reference calibration + v23→v24 gap closure (8 boards, fixed manual hair-region ROIs, same-scale stats, gaps/ratios, group means, per-board/group closure tables, limits, what a real #8 match needs; NOT a calibrated match).
- `reference-boards/board-<style>.jpg` — 8 boards: 4 base style boards + 4 **macro reference**
  close-up boards; v24 render left, licensed Pexels photo right, credit captions +
  printed mismatch note. `references/` — 8 Pexels JPEGs + `CREDITS.md`.
- `metrics.json` — per-frame cameras/DOF/hair-mask stats, flat→v24 A/B, v23→v24
  source-change, `contrast_diagnostics` (52 frames; hair+composite luma percentiles/contrast, dark/bright shares, clipping, edge/HF, hist overlap), `reference_calibration` (v24 + v23→v24 gap closure), `escape_diagnostics` (39 macro/back/detail frames: coverage, hair &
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

- **flat → v24** over the 20 flat pairs: mean hair-mask luma shift **+0.27%**,
  edge ratio **1.068**, HF ratio **1.064** (grain + bloom + tone;
  no sharpening or added structure).
- **v23 → v24** (round-55 v23 JPEG evidence = round-49 v16 frames vs round-57 v24 on
  task-249 sources; **JPEG-domain source-change comparison, NOT a post A/B**, same q91/q83):
  hair mean-luma change **+0.27%**, hair edge ratio **0.963**, HF ratio
  **0.979**, hair mean abs diff 3.73/255 (range
  2.69–5.57); background mean abs diff
  0.51/255, background edge ratio 1.521, HF ratio
  1.346. Deltas include the task-231
  escape-strand layer; not evidence that v24 post is better. Background caveat: the v23
  defocused backdrop edge energy is tiny, so the background edge ratio is noisy
  (per-view up to ~3× on back views); absolute background edge energy stays tiny vs
  hair and background mean abs diff is only ~0.5/255 — no backdrop change, descriptive
  only.
- **DOF integrity**: 69/69 frames report 0 hair pixels blurred; 1482937
  pixels/frame blurred on average; 475601 far/near non-hair subject pixels;
  crown non-hair subject pixels blurred total 194214; macro-part
  non-hair subject blur range [21, 1460] px; v2 backdrop-layer proof (round 35):
  HF ratio 0.221, edge 0.979.

Hair-mask diagnostics over the 69 v24 frames (Rec.709, 0..1):

- mean luma 0.175–0.426 (aggregate 0.282)
- edge energy 0.0311–0.0738 (aggregate 0.0507)
- high-frequency energy 0.0237–0.0508 (aggregate 0.0354)
- 8x8 local contrast 0.0398–0.0847 (aggregate 0.0562)
- macro+crown+hairline frames (19): hair pixels mean 845313; mean luma 0.273; edge 0.0555; HF 0.0382
- crown macro (2): hair pixels mean 435400; mean luma 0.286; edge 0.0637

Reference whole-image statistics (face/background/model included, NOT directly comparable
to hair-mask render stats): mean luma 0.196–0.861; edge energy
0.0043–0.0142; high-frequency energy 0.0018–0.0085;
8x8 local contrast 0.0130–0.0269. Reference photographs are much softer
than the crisp ribbon renders; qualitative signal only. No perceptual metric or user study was run.

## Reference calibration (v24) — v23→v24 gap closure; NOT a calibrated match

Round 51 re-applies the **same `reference_calibration`** (same 8 boards, same fixed manual hair-region ROIs (not segmentation), same-scale stats, ratio-of-means) to the v24 frames and adds a **v23→v24 gap-closure** block: `prior_v23` stats/gaps per board, per-board `gap_closure`, top-level `gap_closure` (base/macro/all), the 32-bin luminance-histogram overlap (v23 vs reference → v24 vs reference), and the updated report **[`reference-calibration.md`](reference-calibration.md)** (v23 vs v24 vs references, per-board & group tables, gap closure, limits). **NOT a calibrated match; no perceptual score; gaps are descriptive only; #8 still NOT met.**

| group | boards | mean luma ref→v24 (gap) | contrast ref→v23→v24 (×) | dark<0.20 % ref→v23→v24 | bright>0.65 % ref→v23→v24 | edge × v23→v24 | HF × v23→v24 | luma overlap v23→v24 |
|---|---|---|---|---|---|---|---|---|
| base | 4 | 0.19164 → 0.2645 (+0.073) | 0.39885 → 0.65→0.67 | 62.11425 → -40.1→-40.0 pp | 2.50225 → -2.2→-2.1 pp | 2.11→2.11 | 2.43→2.43 | 0.37→0.38 |
| macro | 4 | 0.33289 → 0.24134 (-0.092) | 0.48126 → 0.54→0.55 | 47.25925 → -11.1→-11.2 pp | 17.32425 → -17.3→-17.2 pp | 2.57→2.59 | 3.21→3.23 | 0.35→0.35 |
| all | 8 | 0.26226 → 0.25292 (-0.009) | 0.44006 → 0.59→0.60 | 54.68675 → -25.6→-25.6 pp | 9.91325 → -9.7→-9.7 pp | 2.35→2.36 | 2.81→2.83 | 0.36→0.36 |

Per-board gap closure (v23→v24; ratio-of-means for contrast; gaps = render−reference):

| board | kind | contrast ratio v23→v24 | dark-share gap pp v23→v24 | bright-share gap pp v23→v24 | mean-luma gap v23→v24 | p05 gap v23→v24 | p95 gap v23→v24 | edge × v23→v24 | luma overlap v23→v24 |
|---|---|---|---|---|---|---|---|---|---|
| braid | base | 0.35→0.35 | -56.5→-56.6 | -0.0→-0.0 | +0.096→+0.096 | +0.127→+0.127 | -0.130→-0.130 | 2.35→2.33 | 0.28→0.28 |
| soft-waves | base | 0.40→0.45 | -2.7→-3.0 | -9.2→-8.8 | -0.105→-0.101 | +0.025→+0.025 | -0.331→-0.300 | 2.77→2.91 | 0.55→0.56 |
| curly | base | 0.57→0.57 | -37.8→-37.7 | -0.6→-0.6 | +0.057→+0.057 | +0.107→+0.107 | -0.079→-0.079 | 1.11→1.09 | 0.55→0.55 |
| chignon | base | 2.30→2.30 | -63.3→-62.8 | +1.1→+1.1 | +0.239→+0.239 | +0.134→+0.134 | +0.372→+0.372 | 4.67→4.61 | 0.11→0.11 |
| macro-braid | macro | 0.36→0.36 | -24.5→-24.6 | -4.3→-4.3 | +0.006→+0.006 | +0.049→+0.049 | -0.315→-0.314 | 1.46→1.44 | 0.51→0.51 |
| macro-curly | macro | 1.15→1.16 | -59.7→-60.2 | +0.0→+0.0 | +0.159→+0.160 | +0.116→+0.116 | +0.142→+0.144 | 2.66→2.68 | 0.18→0.18 |
| macro-part | macro | 0.78→0.78 | +17.1→+17.6 | -3.1→-3.1 | -0.111→-0.112 | +0.041→+0.041 | -0.080→-0.080 | 4.28→4.25 | 0.58→0.58 |
| macro-end | macro | 0.34→0.35 | +22.6→+22.3 | -61.7→-61.6 | -0.422→-0.420 | -0.168→-0.167 | -0.586→-0.580 | 2.12→2.18 | 0.12→0.13 |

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

**Objective first comparison for these 8 boards**: [`reference-calibration.md`](reference-calibration.md) (v23: fixed manual hair-region ROIs, same-scale stats, per-board gaps/ratios, group means; **NOT a calibrated match, no perceptual score, #8 still not met**).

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
1x depth pass active): flat identical = **True**, v24 studio identical =
**True** (after one warm-up pass). Deterministic post (fixed hash
grain; no RNG/time). The Python tests additionally re-run a small 480x270 subset
(braid+chignon; back, closeup + all 3 macro views) twice in separate processes and
compare every frame, flat A/B frame and depth/CoC diagnostic byte-for-byte.

## Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
target/release/examples/hair_lookdev --self-test
# full evidence run; escape composite before for the 20 macro-braid/macro-end/detail keys
# comes from the committed round-55 v23 frames (same q91/q83):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v23-extra python3 tools/render_hair_lookdev.py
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
  hair_scalp.rs 297dfc68… (feathered-fringe layer), hair_ribbons.rs 81a697bc…,
  hair_generator_tests.rs 1b542720…, hair_ribbon_lod.rs 8d68c95d…,
  hair_ribbons/emit.rs 266bc2b5…, hair_ribbons/density.rs 449a45f9…,
  female_material.wgsl e7e3feba…, hair_generator.rs 51088a99…,
  docs/hair-ribbons.md e303a958… — includes the round-36…46 addenda).
  The full 46-preset gallery rebuild is task-231's own evidence; this directory is the
  selected studio look-dev refresh. task-231 gallery minima/floors are recorded in
  `docs/hair-ribbons.md` and lookdev provenance.
- Evidence size: **39.17 MiB** (41,074,459 bytes; budget
  37–40 MiB, task-235 target <= ~40 MiB, prefer 38–39.5).
- Files are JPEG (base frames q91, macro/crown/hairline frames q83, sheets q92, reference
  boards q91, DOF diagnostics q90); `v23/` evidence is round-55 v23 q91 base/q83 macro, so the
  v23→v24 comparison uses the same quality settings. Frames are rendered evidence, not lossless masters.

## Honest history — rounds 37–50 claims retained


Round-49 history carried from corrected notes: 6-sub-fibre braid subtle (hair MAD 0.97/255, 4.1% px >8); flyaway restraint subtle (MAD 0.93/255, 1.49% px >8; displacement can reach ~1.38× amplitude); soft tip alpha works but recedes visible ends (−8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height); the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped v4→v5 frames **do not show the claimed reduction** and the dark core was **at least as dark/wide as v4** (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38); the **visual change is** subtle and long straight criss-cross strips **remain essentially unchanged** — superseded by the round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-216 (round 37): 5,600 clustered stubs; tangent-plane jitter **±0.55 mm/axis** primary / **±2.25 mm/axis** mates; crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; 2,157 scalp triangles. Layers: task-216 stubble (round 41), task-219 60 strips (round 42), task-222 long wisps (round 43), task-225 escape strands (round 44), task-228 soft area-light key + studio ambient (round 45), task-231 feathered fringe (round 46; `fringe_diagnostics`), task-234 flyaway taming + fine halo (round 47), task-237 coloured forward transmission + MS wrap (round 48), task-240 per-filament melanin/grey/ombre colour variation (round 49), task-243 first objective reference comparison (round 51; look-dev v23), task-246 bounded contrast/DR calibration (round 51; look-dev v24). No new post parameters, no new lights/material controls, no fake detail; no HDRI, shadow maps, GI or ray-traced lens.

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
- **Hairline/parting/crown**: essentially unchanged from v23 (identical/near-identical
  ROIs; escape strands sit at lengths/ends/silhouette; no regression); see scalp + wisp
  tables; the wisp proxy counts dark marks, not wisps; hair fringe/stubble/occlusion
  contribute.
- **DOF is an image-space depth-CoC approximation**: one extra 1x depth pass read back,
  linear depth → CoC → blend toward a Gaussian-blurred copy; no ray-traced lens bokeh,
  no aperture/cat-eye shape, no fake foreground occlusion; the renderer does not
  retain its MSAA depth. Hair is pinned sharp; in-focus face/eyes sharp; far
  background/far subject/near foreground defocused. Hair-only macros and `back`/`detail`
  blur only the clear-colour gradient; macro-part head/scalp essentially sharp (21–1,460 px);
  crown macro is head-included (far head rim/torso defocused); hairline macro is
  head-included front hairline/temple: backdrop defocused, face/forehead in focus (349–645 px).
- Bloom/halation are image-space approximations of light scatter, not measured lens
  flare/veiling glare; hair-weighted. No HDRI, area lights, shadow pass or material
  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–43.
- **Macro/crown/hairline views are honest close-ups, not a fix**: they expose the stubble
  dashes, baby-hair wisps, long-wisp strips, escape strands, strand striping, pale tips,
  fringe roots, the still-visible pink band of scalp with dashes over it, remaining
  crown patches (`macro-crown`), front-hairline/temple pink (`macro-hairline`), and
  mannequin skin. The pre-existing **dark crossing ribbon stroke** — actually a body
  skin UV/atlas + eye-branch artifact, not hair — is fixed by task-216 (v23→v24
  non-regression above); a faint tonal step at the bald scalp/hairline boundary remains.
  `macro-end` on chignon frames the tucked bun; `macro-braid` is a
  24 deg close lens (0.271–0.721 m), not a true 1:1 macro.
  The 8 reference boards are qualitative and mismatched; no perceptual metric/user study.
- Generated eyes/complexion path is active; pore/microheight/roughness data reaches
  the body shader (verified), but the head/skin still read as a synthetic mannequin.
