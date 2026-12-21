# Hair studio look-dev v20 — wolf-cut/face brightening containment + saturation calibration; contrast/DR diagnostics, reference-gap closure; honest rubric (task-253, round 53)

> **Round 53 (v20) = task-252 wolf-cut/face brightening containment + saturation calibration in the hair shader** (shader-only; geometry/physics/controls/presets/light rig/post unchanged; task-249 highlight-rolloff hotfix + task-246 bounded contrast/DR calibration retained), rebuilt as 69 v20 frames on the frozen task-252 sources. **`contrast_diagnostics`** re-baselined v19→v20 (52 frames; decoded-JPEG; fixed v20 hair mask both sides; hair + composite: mean luma, p05/p50/p95/p99, contrast p95−p05, dark<0.10/<0.20, bright>0.65, clipping >0.90/>0.95, R/B, saturation, edge/HF, 32-bin luma-histogram overlap) and **`reference_calibration` re-applied to the v20 frames with v19→v20 gap closure** (same 8 boards, same fixed manual ROIs, ratio-of-means; `prior_v19` + `gap_closure`; `reference-calibration.md` updated). All prior diagnostics re-baselined v19→v20 with non-regression guards (dark ≤1.25× v19, longest run sane, hairline/parting/crown/lower, face central-face, DOF hair px = 0, clip bounded). **Still 0/8 and NOT photorealistic; #8 still NOT met (gap closure is descriptive only; no calibrated match / perceptual validation); #4/#5/#7 Partial; no perceptual score.** Evidence: 69 v20 frames, 30 round-52 v19 before-frames in `v19/` (+ `v19/frame_stats.json`), `v19-v20-sheet.jpg` (same q91/q83; JPEG-domain source-change, not a post A/B), 20 flat A/B, 10 DOF maps (5 keys), 8 boards, 5 sheets, 44 sources / 153 outputs, 39.82 MiB. Rubric: [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader look-dev exercise, not a photoreal
> human-hair result; no calibrated photograph-reference validation has been performed and
> there is no perceptual score and no claim of photorealism. Round 53 (v20) keeps the
> round-36 post chain **unchanged** (portrait post + real-depth-CoC subject-aware DOF, hair
> pinned sharp) and rebuilds on the frozen **task-252** sources: contains the wolf-cut
> parting/scalp-band and face-crossing brightening (the task-249-hotfix residual: wolf mean
> luma +.059, face max diff 83.3), raises saturation toward the reference gap, and keeps
> the round-52 contrast/bright gain and low clipping. The task-249 highlight-rolloff
> hotfix (3ff26bc8) and task-246 bounded contrast/DR calibration are retained, as are all
> earlier layers (round-50 task-243 reference calibration, round-49 task-240 per-filament
> colour variation, round-48 task-237 coloured forward transmission + MS wrap, round-47
> task-234 flyaway taming + fine halo, round-46 task-231 feathered fringe, round-45
> task-228 soft area-light key + studio ambient, round-44 task-225 escape strands,
> round-43 task-222 long wisps, round-42 task-219 60 strips and round-41 task-216
> stubble/baby-hair/root-shadow).

## What is new in v20 (round 53) — task-252 wolf-cut/face containment + saturation calibration; v19→v20 gap closure

- **Shader-only change (task-252)**: wolf-cut/face brightening containment + saturation calibration in `hair_ribbons.wgsl` (see the Round-53 hair-ribbons addendum and the frozen-source hashes); geometry/physics/controls/presets/light rig/post unchanged; task-249 hotfix + task-246 contrast/DR retained. The 69 frames are rebuilt on the task-252 sources; the 30 v19 before-frames in `v19/` and the other 30 committed round-52 v19 frames are the before side.
- **`contrast_diagnostics` re-baselined v19→v20** (52 frames: 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG; fixed v20 hair mask both sides; hair + composite): mean luma, p05/p50/p95/p99, contrast (p95−p05), dark<0.10/<0.20, bright>0.65, clipping >0.90/>0.95 px, R/B, saturation, edge/HF, 32-bin luma-histogram overlap; `recompute_guard` reuses the chignon-macro-hairline hair-mask RLE; independent sips→BMP recompute in tests.
- **`reference_calibration` re-applied to the v20 frames with v19→v20 gap closure** (same 8 boards, same fixed manual ROIs, ratio-of-means): every board gets `prior_v19` stats/gaps and a `gap_closure` block; top-level `gap_closure` (base/macro/all) reports contrast ratio, dark-share gap, bright-share gap, mean-luma gap, p05/p95 gaps, edge/HF ratios, saturation & R/B ratios and ROI luma-histogram overlap, v19 → v20. See **`reference-calibration.md`** — **NOT a calibrated match; no perceptual score; #8 still NOT met.**
- **All prior diagnostics re-baselined v19→v20** (translucency/colour/fringe/scalp 12 ROI/dark/flyaway/wisp/escape/strand/lighting/all-flat/DOF), with non-regression guards: dark-stroke ≤1.25× v19, longest run sane (≤12 px), hairline/parting/crown/lower, face central-face box ≤1.5% px>8, DOF hair px = 0; clipping kept bounded (see contrast table); **wolf-cut/face containment and saturation reported honestly**. **Rubric stays 0/8 and NOT photorealistic**; #8 still NOT met; #4/#5/#7 statuses honestly updated (clip/hotspot, banding, saturation, grey proxy).
- **Evidence**: 69 v20 frames, 30 round-52 v19 before-frames in `v19/` (+ `v19/frame_stats.json`), `v19-v20-sheet.jpg` (same q91/q83; JPEG-domain source-change; post unchanged), 20 flat A/B, 10 DOF maps (5 keys), 8 boards, 5 sheets, 44 sources / 153 outputs (budget ≤40 MiB; v19 was 39.83).

## What is new in v19 (round 52, task-250; look-dev v19 + highlight-rolloff hotfix 3ff26bc8) — arc/end highlights, clipping bounded (history)

- Round 52 first pass (eeac85d7) was **rejected for a clipping/hotspot regression** (hair-mask clip>0.90 23→77,584 px = 0.318%; >0.95 22→35,419 px; lighting clip 0→1,941 px). The frozen hotfix (3ff26bc8) added a soft in-shader highlight rolloff/shoulder (knee .46, width .14): hair-mask clip>0.90 23→3,222 px = 0.0132%, >0.95 42 px, lighting 70 px, p99 .63176; contrast .33936→.39610 (+16.72%), bright 2.437→3.757%; gap closure all ×.5792→×.6155 (base .6941, macro .5503), dark gap −29.76→−27.77 pp, bright gap −9.84→−9.61 pp, overlap .3507→.3615, sat ratio .8258→.8386; dark primary 908 (run 6), chignon 733, braid 131; hairline 249,145 (−0.74%); wolf-cut pink 23,274 (−7.24%; +22.5% vs pre-246), mean luma .3657→.4247 (+.0590), skin_bright 6.42→24.05%; face px>8 .397%/1.032%, max diff 83.3; 39.83 MiB; 18,612 tests. Details in the Round-52 hair-ribbons addenda.

## What is new in v18 (round 51, task-247; look-dev v18) — bounded contrast/DR calibration + gap closure (history)

- Round 51 added the task-246 bounded contrast/DR shader calibration (deeper hair shadows + brighter highlights), `contrast_diagnostics` (52 frames) and the first v17→v18 reference-calibration gap closure: contrast ratio all ×0.5287→×0.5792 (base 0.628, macro 0.539), dark gap −30.9→−29.8 pp, bright gap −9.86→−9.84 pp, ROI luma-hist overlap 0.3177→0.3507; dark primary 770→812 (run 4→6), wolf-cut-macro-part scalp band brightened +32.1% (accepted+documented, guard relaxed +40%/+0.025); 39.74 MiB; 18,566 tests. Details in `docs/hair-ribbons.md` Round-51 addendum.

## What is new in v17 (round 50, task-243; look-dev v17) — first objective reference calibration (history)

- Round 50 added the first objective render-vs-reference comparison on the unchanged v16 frames: `reference_calibration` + `reference-calibration.md` (8 boards, fixed manual hair-region ROIs, same-scale stats, per-board gaps/ratios, group means, 32-bin ROI luma-histogram overlap); contrast was ≈half the references (all ×0.53), bright-highlight share near zero, dark share 23.8% vs 54.7%, overlap 0.32; #8 → 'first objective comparison attempted — not met'.

## What is new in v16 (round 49) — per-filament colour variation (history)

- Round 49 added per-filament melanin/grey/ombre colour variation in `hair_ribbons.wgsl` + `colour_diagnostics` (52 frames) and re-baselined all diagnostics to v15→v16 (colour: hair mean luma −0.72%, sat std +4.60%, low-sat grey proxy 18.09→18.41%, hue spread +1.98%, patchiness 1.400→1.209; dark 686→770 within guard; hairline/face/scalp shifts reported honestly; #5 improved but Partial; 0/8). Details in `docs/hair-ribbons.md` Round-49 addendum.

## Contrast / dynamic-range diagnostics (v19 → v20; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames; NEW round 51)

`contrast_diagnostics`: 52 frames (same set as colour/translucency; 18 focus keys). **Both sides decoded-JPEG pixels**: before = shipped `v19/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed round-52 v19 frames (same q91/q83; `side_render_before_keys`, `before_source`; not shipped); after = shipped `frames/` (v20). **FIXED v20 hair mask applied to BOTH decoded JPEGs**: **hair** = mask, **composite** = whole frame. Per band: mean luma, p05/p50/p95/p99, **contrast = p95−p05**, dark share (<0.10 / <0.20), bright share (>0.65), clipping >0.90/>0.95 px, R/B, saturation mean/std, edge energy, HF energy, and **32-bin luma-histogram overlap** before vs after (`luma_hist_overlap_32`). `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard.mask`; tests independently recompute contrast stats + histogram overlap from shipped `v19/` + `frames/` JPEGs (sips→BMP). **Descriptive only — NOT a perceptual score; higher contrast is not automatically better** (clipping / black crush / lost softness / banding must be judged with the dark/bright/clip counts and existing diagnostics); reference-gap closure is in `reference_calibration.gap_closure`.

| band | mean luma v19→v20 | p05 | p50 | p95 | p99 | contrast (p95−p05) | dark<0.10 % | dark<0.20 % | bright>0.65 % | clip>0.90 px | clip>0.95 px | R/B Δ% | sat Δ% | edge × | HF × | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.29422→0.28733 (-2.34%) | 0.13362→0.1289 | 0.27623→0.27053 | 0.5296→0.51534 | 0.63173→0.61328 | **0.39598→0.38644 (-2.4%)** | 2.649→3.206 (+0.56 pp) | 27.552→29.151 (+1.60 pp) | 3.759→3.478 (-0.28 pp) | 3222→3345 | 42→39 | +1.87% | +3.88% | ×0.974 | ×0.975 | 0.9744 |
| composite (whole frame) | 0.22662→0.22492 (-0.75%) | 0.07182→0.07169 | 0.22118→0.22045 | 0.42861→0.42247 | 0.54078→0.53125 | **0.35679→0.35078 (-1.7%)** | 12.231→12.37 (+0.14 pp) | 38.52→38.912 (+0.39 pp) | 1.144→1.074 (-0.07 pp) | 3244→3367 | 64→61 | +0.48% | +1.83% | ×0.973 | ×0.973 | 0.9938 |

| group | frames | hair contrast v19→v20 (Δ%) | hair p05 | hair p95 | hair p99 | dark<0.10 % | dark<0.20 % | bright>0.65 % | clip>0.90 px | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 0.3056→0.28604 (-6.4%) | 0.14738→0.14317 | 0.45298→0.42922 | 0.57081→0.53967 | 0.741→0.96 | 22.974→24.611 | 1.378→1.012 | 383→339 | 0.9715 |
| side | 10 | 0.39591→0.38682 (-2.3%) | 0.11652→0.11198 | 0.51243→0.49879 | 0.62827→0.61179 | 5.474→6.374 | 37.921→39.641 | 1.318→0.972 | 0→0 | 0.9746 |
| detail | 10 | 0.30262→0.28687 (-5.2%) | 0.1351→0.13048 | 0.43773→0.41735 | 0.57511→0.54631 | 2.072→2.565 | 29.733→31.632 | 0.877→0.676 | 0→0 | 0.9702 |
| closeup | 10 | 0.5827→0.5872 (+0.8%) | 0.13517→0.13033 | 0.71787→0.71754 | 0.75128→0.75094 | 2.49→3.039 | 19.446→20.381 | 12.071→11.944 | 23→23 | 0.984 |
| macro-braid | 5 | 0.36546→0.34845 (-4.7%) | 0.14585→0.14022 | 0.5113→0.48867 | 0.62928→0.6056 | 1.41→1.815 | 23.86→25.852 | 3.081→2.475 | 1755→1669 | 0.9636 |
| macro-end | 5 | 0.36539→0.36268 (-0.7%) | 0.13308→0.1279 | 0.49847→0.49057 | 0.61281→0.59977 | 2.604→3.292 | 29.332→31.033 | 3.043→2.922 | 1061→1314 | 0.9765 |
| hairline | 2 | 0.53408→0.53483 (+0.1%) | 0.10605→0.10142 | 0.64014→0.63624 | 0.69231→0.68813 | 4.957→5.895 | 32.997→34.38 | 4.211→3.915 | 0→0 | 0.9821 |

**Measured verdict (v19→v20)**: v19→v20 contrast / dynamic-range re-baseline over 52 frames (decoded JPEGs; fixed v20 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.29422->0.28733 (-2.34%), p05 0.13362->0.1289, p50 0.27623->0.27053, p95 0.5296->0.51534, p99 0.63173->0.61328, **contrast (p95-p05) 0.39598->0.38644 (-2.4093%)**, dark<0.10 2.649->3.206% (+0.56 pp), dark<0.20 27.552->29.151% (+1.60 pp), bright>0.65 3.759->3.478% (-0.28 pp), clip>0.90 3222->3345 px, clip>0.95 42->39 px, R/B +1.87%, sat +3.88%, edge ×0.974, HF ×0.975, 32-bin luma-histogram overlap 0.97; COMPOSITE: mean luma -0.75%, contrast -1.6849%, dark<0.10 +0.14 pp, bright>0.65 -0.07 pp, clip>0.90 3244->3367 px, overlap 0.99. By group (hair): back: contrast 0.3056->0.28604 (-6.4%), dark<0.10 0.741->0.96 pp, dark<0.20 22.974->24.611 pp, bright>0.65 1.378->1.012 pp, clip>0.90 383->339 px; closeup: contrast 0.5827->0.5872 (+0.8%), dark<0.10 2.49->3.039 pp, dark<0.20 19.446->20.381 pp, bright>0.65 12.071->11.944 pp, clip>0.90 23->23 px; detail: contrast 0.30262->0.28687 (-5.2%), dark<0.10 2.072->2.565 pp, dark<0.20 29.733->31.632 pp, bright>0.65 0.877->0.676 pp, clip>0.90 0->0 px; hairline: contrast 0.53408->0.53483 (+0.1%), dark<0.10 4.957->5.895 pp, dark<0.20 32.997->34.38 pp, bright>0.65 4.211->3.915 pp, clip>0.90 0->0 px; macro-braid: contrast 0.36546->0.34845 (-4.7%), dark<0.10 1.41->1.815 pp, dark<0.20 23.86->25.852 pp, bright>0.65 3.081->2.475 pp, clip>0.90 1755->1669 px; macro-end: contrast 0.36539->0.36268 (-0.7%), dark<0.10 2.604->3.292 pp, dark<0.20 29.332->31.033 pp, bright>0.65 3.043->2.922 pp, clip>0.90 1061->1314 px; side: contrast 0.39591->0.38682 (-2.3%), dark<0.10 5.474->6.374 pp, dark<0.20 37.921->39.641 pp, bright>0.65 1.318->0.972 pp, clip>0.90 0->0 px;. Descriptive only — NOT a perceptual score; higher contrast is not automatically better (check clipping/black-crush/lost softness); compare reference gap in `reference_calibration.gap_closure`.

**Honest read (contrast/DR)**: the task-252 wolf-cut/face brightening containment + saturation calibration (task-249 hotfix + task-246 contrast/DR retained) changes the tone; the reference gaps are **only partly closed, NOT closed** (contrast ratio all ×0.6155→0.6009, base ×0.6941→0.667, macro ×0.5503→0.5461; contrast still below the references; bright-highlight gap -9.608→-9.6768 pp; dark-share gap -27.7736→-26.1911 pp; saturation ratio 0.8386→0.868; ROI luma-histogram overlap 0.3615→0.3612). Hair-ROI clipping **stays low after task-252**: the round-52 first pass (eeac85d7) had 77,584 px = 0.318% >0.90 / 35,419 px >0.95 (lighting 1,941) from the unbounded arc/end lift/glint — **rejected as a plastic-hotspot/clipping risk, NOT acceptable for photorealism**; the 3ff26bc8 highlight-rolloff/shoulder hotfix bounded it and v20 keeps it bounded: clip>0.90 3,222→3,345 px (0.014% of hair-mask pixels; target ≤0.06%), clip>0.95 42→39 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 73.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; dark-stroke primary `<0.10` stays within the ≤1.25× v19 guard (no band); edge/HF rise — not a quality score. **Parting/scalp: `wolf-cut-macro-part` RESTORED — bright-pink 23,274→20,466 (-12.1% vs v19; within +20–25% of pre-task-246), mean luma 0.4247→0.4102 (-0.0145), skin_bright 24.05→21.3% — back within the +0.025 luma guard; guard restored to +10% pink / +0.025 luma.** **Face**: central-face box MAD mean 0.1516/255 (max 0.7637), px>8 mean 0.127% (max 0.4753%), max luma diff 39.5708/255 — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** No banding is expected from the smooth tonal terms but is NOT proven by these statistics; softness/clipping/black-crush are judged by the clip/dark/run counts and by eye; plastic hotspots (bright>0.65 share, clip counts, top-end p99/p95) must be read in the table above. #8 stays NOT met; no perceptual score.

## Colour / material diagnostics (v19 → v20; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v19/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed **round-52 v19
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v20 hair mask** applied to BOTH decoded JPEGs:
**hair** = mask; **composite** = whole frame. Per band: mean luma, **R/B**, **saturation**
mean/std/p10/p90, **warmth** (R−B), **hue spread** (circular std of HSV hue, degrees),
**low-sat share** (sat<0.22 = **grey-strand PROXY**; a low-sat pixel is not proof of a
grey strand), dark-hair share (luma<0.20), **colour variance** (var(R−G)+var(G−B)),
**patchiness** = low-freq (49×49 box over hair px) vs high-freq (residual) variance of
the saturation field (`low_freq_sat_var`, `high_freq_sat_var`, `patchiness_ratio` =
low/high) and the same split for the low-sat indicator (`low_sat_low_freq_var`,
`low_sat_high_freq_var`, `low_sat_patchiness_ratio`); clipping >0.90/>0.95. The
`chignon-macro-hairline` hair-mask RLE in `translucency_diagnostics.recompute_guard` is
reused so tests independently recompute colour stats from shipped v19/ + frames/ JPEGs
(sips→BMP). Descriptive only; not a perceptual score; higher saturation/spread is not
automatically better; the grey-strand share is a proxy, not a strand count.

**Measured verdict (v19→v20)**: v19→v20 colour/material over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v20 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma -2.3408%, R/B 1.49246→1.5204 (1.8722%), saturation mean 0.35097→0.3646 (3.8843%), sat std 0.15933→0.17591 (10.4094%), p10 0.15167→0.15152, p90 0.56298→0.6032, warmth R−B 0.11608→0.1174 (1.1401%), hue spread 14.191→15.059 deg (6.116%; mean hue 19.5→20.12 deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) 22.863%→23.142% (0.28 pp; 1.2245%), dark-hair share (luma<0.20) 27.552%→29.151% (1.599 pp), colour variance (var R−G + var G−B) 0.001585→0.001777 (12.0975%), high-freq sat var 0.011307→0.013946 (23.3375%), low-freq sat var 0.013044→0.015838 (21.4194%), patchiness low/high 1.1747→1.1583, low-sat patchiness 0.8897→0.8594, clip>0.90 3222→3345 px; COMPOSITE mean luma -0.7468%, R/B 0.4796%, sat mean 1.8316%, low-sat share 79.033→79.047%, clip>0.90 3244→3367 px. By group: back (n=10): sat mean 0.27799→0.28665 (3.1152%), sat std 0.15658→0.17155 (9.5667%), p10 0.08356→0.08259, p90 0.48574→0.51638, low-sat share 39.858%→40.502% (0.644 pp), dark-hair share 22.974%→24.611%, hue spread 22.665→23.924 deg, R/B 1.1802%, luma -2.9274%, colour var 17.3628%, high-freq sat var 23.3129%, low-freq 18.5942%, patchiness 1.1079→1.0544; closeup (n=10): sat mean 0.36167→0.37164 (2.7575%), sat std 0.13615→0.15204 (11.6732%), p10 0.21394→0.21135, p90 0.55002→0.58633, low-sat share 10.338%→10.698% (0.36 pp), dark-hair share 19.446%→20.381%, hue spread 8.651→9.322 deg, R/B 0.8463%, luma -1.0686%, colour var 4.2805%, high-freq sat var 24.9168%, low-freq 26.3026%, patchiness 1.0675→1.072; detail (n=10): sat mean 0.32387→0.33617 (3.7991%), sat std 0.17435→0.19204 (10.1433%), p10 0.09672→0.09572, p90 0.55464→0.59492, low-sat share 32.972%→33.816% (0.845 pp), dark-hair share 29.733%→31.632%, hue spread 18.801→19.871 deg, R/B 1.7929%, luma -2.9534%, colour var 15.3826%, high-freq sat var 23.9529%, low-freq 20.5389%, patchiness 1.4901→1.4669; hairline (n=2): sat mean 0.39186→0.40652 (3.7399%), sat std 0.16778→0.18599 (10.8568%), p10 0.1943→0.19064, p90 0.62019→0.66684, low-sat share 13.58%→14.045% (0.465 pp), dark-hair share 32.997%→34.38%, hue spread 6.15→6.965 deg, R/B 1.4773%, luma -1.7971%, colour var 8.2819%, high-freq sat var 18.7511%, low-freq 25.2433%, patchiness 1.4595→1.5307; macro-braid (n=5): sat mean 0.39474→0.41309 (4.6471%), sat std 0.15111→0.16889 (11.7704%), p10 0.20355→0.20568, p90 0.59529→0.64241, low-sat share 11.371%→11.104% (-0.266 pp), dark-hair share 23.86%→25.852%, hue spread 7.418→8.015 deg, R/B 2.8259%, luma -3.6512%, colour var 18.7156%, high-freq sat var 23.7343%, low-freq 26.5387%, patchiness 0.8246→0.8492; macro-end (n=5): sat mean 0.3445→0.36304 (5.3835%), sat std 0.18577→0.20348 (9.5344%), p10 0.11358→0.11538, p90 0.60399→0.65337, low-sat share 32.679%→31.93% (-0.749 pp), dark-hair share 29.332%→31.033%, hue spread 14.122→14.774 deg, R/B 2.513%, luma -2.2308%, colour var 14.2857%, high-freq sat var 20.3242%, low-freq 20.0563%, patchiness 1.5531→1.5588; side (n=10): sat mean 0.41354→0.43211 (4.4922%), sat std 0.15944→0.17574 (10.2195%), p10 0.19703→0.1996, p90 0.61343→0.65774, low-sat share 10.977%→10.999% (0.022 pp), dark-hair share 37.921%→39.641%, hue spread 11.677→12.402 deg, R/B 2.7949%, luma -2.476%, colour var 17.9665%, high-freq sat var 23.9775%, low-freq 19.9615%, patchiness 0.9622→0.9198.

**Totals (52 frames)** — before v19 → after v20:

| band | mean luma | R/B | sat mean | sat std | sat p10 | sat p90 | warmth (R−B) | hue spread° | low-sat share % (grey proxy) | dark-hair share % | colour variance | high-freq sat var | low-freq sat var | patchiness (low/high) | low-sat patchiness | clip >0.90 px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.29422→0.28733 (-2.34%) | 1.49246→1.5204 (+1.87%) | 0.35097→0.3646 (+3.88%) | 0.15933→0.17591 (+10.4%) | 0.15167→0.15152 | 0.56298→0.6032 | 0.11608→0.1174 (+1.1%) | 14.191→15.059 (+6.1%) | 22.863→23.142 (+0.28 pp) | 27.552→29.151 (+1.60 pp) | 0.001585→0.001777 (+12.1%) | 0.011307→0.013946 (+23.3%) | 0.013044→0.015838 (+21.4%) | 1.1747→1.1583 | 0.8897→0.8594 | 3222→3345 |
| composite (whole frame) | 0.22662→0.22492 (-0.75%) | 1.28692→1.29309 (+0.48%) | 0.19605→0.19965 (+1.83%) | 0.12716→0.13573 (+6.7%) | 0.07567→0.07542 | 0.36177→0.37334 | 0.05694→0.05737 (+0.8%) | 11.84→11.942 (+0.9%) | 79.033→79.047 (+0.01 pp) | 38.52→38.912 (+0.39 pp) | 0.001661→0.001726 (+3.9%) | 0.003023→0.003677 (+21.6%) | 0.01403→0.015949 (+13.7%) | 5.0433→4.6689 | 9.0117→8.8541 | 3244→3367 |

**By group** (hair mask):

| group | frames | luma Δ% | R/B Δ% | sat mean Δ% | sat std Δ% | sat p10→ | sat p90→ | warmth Δ% | hue spread° v19→v20 | low-sat % v19→v20 (Δpp) | dark-hair % v19→v20 | colour var Δ% | hi-freq sat var Δ% | lo-freq sat var Δ% | patchiness v19→v20 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | -2.93 | +1.18 | +3.12 | +9.6 | 0.08356→0.08259 | 0.48574→0.51638 | -0.0 | 22.665→23.924 | 39.858→40.502 (+0.64) | 22.974→24.611 | +17.4 | +23.3 | +18.6 | 1.1079→1.0544 |
| side | 10 | -2.48 | +2.79 | +4.49 | +10.2 | 0.19703→0.1996 | 0.61343→0.65774 | +2.1 | 11.677→12.402 | 10.977→10.999 (+0.02) | 37.921→39.641 | +18.0 | +24.0 | +20.0 | 0.9622→0.9198 |
| detail | 10 | -2.95 | +1.79 | +3.80 | +10.1 | 0.09672→0.09572 | 0.55464→0.59492 | +0.6 | 18.801→19.871 | 32.972→33.816 (+0.84) | 29.733→31.632 | +15.4 | +24.0 | +20.5 | 1.4901→1.4669 |
| closeup | 10 | -1.07 | +0.85 | +2.76 | +11.7 | 0.21394→0.21135 | 0.55002→0.58633 | +0.6 | 8.651→9.322 | 10.338→10.698 (+0.36) | 19.446→20.381 | +4.3 | +24.9 | +26.3 | 1.0675→1.072 |
| macro-braid | 5 | -3.65 | +2.83 | +4.65 | +11.8 | 0.20355→0.20568 | 0.59529→0.64241 | +1.4 | 7.418→8.015 | 11.371→11.104 (-0.27) | 23.86→25.852 | +18.7 | +23.7 | +26.5 | 0.8246→0.8492 |
| macro-end | 5 | -2.23 | +2.51 | +5.38 | +9.5 | 0.11358→0.11538 | 0.60399→0.65337 | +3.0 | 14.122→14.774 | 32.679→31.93 (-0.75) | 29.332→31.033 | +14.3 | +20.3 | +20.1 | 1.5531→1.5588 |
| hairline | 2 | -1.80 | +1.48 | +3.74 | +10.9 | 0.1943→0.19064 | 0.62019→0.66684 | +1.0 | 6.15→6.965 | 13.58→14.045 (+0.47) | 32.997→34.38 | +8.3 | +18.8 | +25.2 | 1.4595→1.5307 |

**Focus frames** (18; full 52 in `colour_diagnostics.results`):

| frame | group | hair sat mean→ | hair sat std→ | hair sat p10→ | hair sat p90→ | hair R/B→ | hair hue spread°→ | hair low-sat %→ | hair dark-hair %→ | hair patchiness→ | composite sat std Δ% | composite low-sat Δpp |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.40813→0.43457 | 0.16914→0.19574 | 0.21429→0.21875 | 0.65278→0.72619 | 1.58151→1.64444 | 7.908→9.188 | 10.834→10.167 | 18.464→20.258 | 1.3856→1.3669 | +10.8% | -0.24 |
| braid-back | back | 0.27934→0.2883 | 0.16524→0.17757 | 0.0641→0.06329 | 0.5→0.52542 | 1.35718→1.36863 | 24.171→25.198 | 39.732→39.499 | 33.411→35.342 | 0.7961→0.7591 | +3.0% | -0.01 |
| soft-waves-back | back | 0.20554→0.20565 | 0.11556→0.12028 | 0.05882→0.05797 | 0.35455→0.36 | 1.25753→1.25658 | 19.468→20.183 | 55.338→56.273 | 8.637→9.368 | 1.106→1.0023 | +1.1% | +0.08 |
| curly-back | back | 0.32773→0.34001 | 0.1755→0.19242 | 0.08333→0.08108 | 0.54545→0.58209 | 1.46723→1.48999 | 18.968→20.124 | 29.77→29.909 | 25.73→28.097 | 0.8641→0.7767 | +6.5% | +0.02 |
| high-ponytail-back | back | 0.18866→0.19122 | 0.15791→0.17312 | 0.03448→0.03175 | 0.38983→0.40625 | 1.20246→1.20179 | 37.475→39.048 | 64.98→66.182 | 22.79→24.356 | 1.3109→1.2547 | +2.6% | +0.04 |
| chignon-side | side | 0.44744→0.47469 | 0.17462→0.1943 | 0.21176→0.22078 | 0.66→0.72 | 1.67138→1.74201 | 8.685→9.604 | 10.41→9.971 | 38.551→41.217 | 1.6165→1.4824 | +7.3% | -0.08 |
| braid-side | side | 0.44317→0.464 | 0.18997→0.20662 | 0.16129→0.1625 | 0.67647→0.72549 | 1.64838→1.68847 | 11.932→12.387 | 12.276→12.142 | 56.554→57.638 | 0.821→0.845 | +5.7% | -0.02 |
| curly-side | side | 0.41102→0.42882 | 0.1473→0.16254 | 0.22078→0.22314 | 0.5942→0.63636 | 1.66031→1.70806 | 11.996→12.711 | 9.955→9.842 | 18.957→20.994 | 0.823→0.7977 | +6.9% | -0.05 |
| chignon-detail | detail | 0.49521→0.53593 | 0.19613→0.22377 | 0.1988→0.20455 | 0.73077→0.81481 | 1.79099→1.91025 | 7.651→9.138 | 11.704→11.14 | 39.512→42.545 | 1.2167→1.1574 | +11.5% | -0.30 |
| soft-waves-detail | detail | 0.24902→0.25315 | 0.13264→0.14041 | 0.07143→0.07042 | 0.41429→0.42708 | 1.32263→1.32916 | 15.963→16.701 | 42.245→42.051 | 9.087→10.204 | 1.4954→1.3581 | +3.6% | -0.04 |
| chignon-closeup | closeup | 0.37834→0.39184 | 0.13998→0.16027 | 0.25424→0.25325 | 0.59375→0.64407 | 1.5208→1.53778 | 5.471→6.426 | 7.019→7.096 | 16.282→17.466 | 1.6847→1.692 | +5.7% | +0.00 |
| high-ponytail-closeup | closeup | 0.3326→0.33815 | 0.13083→0.14223 | 0.17544→0.17391 | 0.5→0.52564 | 1.45606→1.46077 | 8.821→9.581 | 13.14→13.293 | 18.318→18.817 | 0.8957→0.9152 | +3.0% | +0.02 |
| chignon-macro-end | macro-end | 0.46704→0.50582 | 0.19849→0.22257 | 0.18981→0.20313 | 0.7193→0.7963 | 1.65898→1.74969 | 5.793→6.628 | 14.275→12.139 | 32.793→35.321 | 1.6968→1.7202 | +11.3% | -1.13 |
| braid-macro-end | macro-end | 0.31273→0.32702 | 0.22621→0.24484 | 0.05941→0.05882 | 0.65714→0.70732 | 1.35598→1.37268 | 28.241→28.787 | 43.786→43.541 | 42.527→43.906 | 2.3473→2.3821 | +6.2% | -0.02 |
| chignon-macro-braid | macro-braid | 0.41569→0.44479 | 0.16941→0.19195 | 0.21162→0.22374 | 0.65649→0.72581 | 1.58816→1.65708 | 5.839→6.513 | 11.237→9.459 | 17.691→19.412 | 1.7702→1.8587 | +10.7% | -0.65 |
| braid-macro-braid | macro-braid | 0.41772→0.43886 | 0.1771→0.19456 | 0.14706→0.14815 | 0.63636→0.6875 | 1.64597→1.69647 | 11.167→11.501 | 14.29→14.173 | 46.827→49.474 | 0.8599→0.8823 | +7.4% | -0.02 |
| chignon-macro-hairline | hairline | 0.41494→0.43436 | 0.1556→0.17558 | 0.23474→0.23404 | 0.625→0.67742 | 1.58281→1.61723 | 5.063→5.559 | 8.029→8.136 | 29.06→30.873 | 1.6916→1.77 | +9.2% | +0.02 |
| high-ponytail-macro-hairline | hairline | 0.36878→0.37867 | 0.17995→0.1964 | 0.15385→0.14724 | 0.61538→0.65625 | 1.45845→1.46896 | 7.237→8.371 | 19.131→19.955 | 36.934→37.887 | 1.2274→1.2913 | +6.7% | +0.31 |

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
`chignon-macro-braid` and `v19-v20-sheet.jpg` for grey-strand / grey-patch / warm-cast
reading.

## Translucency / colour diagnostics (v19 → v20; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v19/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed **round-52 v19
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v20 hair mask** applied to BOTH decoded JPEGs:
**HAIR** = mask; **RIM/TIP** band = hair-mask pixels within 24 px (Manhattan) of the
hair-mask boundary (silhouette/tip band where coloured forward transmission + warm rim
should show); **CORE** = mask pixels farther than 24 px from any non-mask pixel (deep
interior, shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/
p99, **R/B ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth**
= mean R−B (8-bit units), edge/HF, **clipping >0.90 / >0.95** (px, %). The
`chignon-macro-hairline` hair-mask RLE is shipped in `recompute_guard`; tests
independently recompute hair-band + composite stats from the shipped `v19/` + `frames/`
JPEGs (sips→BMP); `rim ∪ core = hair` and the weighted means are guarded. Descriptive
only; not a perceptual score; higher edge/HF is not a quality score.

**Measured verdict (v19→v20)**: v19→v20 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v20 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma -2.3408%, p05 0.13362→0.1289 (-0.0047), p50 0.27623→0.27053, p95 0.5296→0.51534 (-0.0143), p99 0.63173→0.61328, R/B 1.49246→1.5204 (1.8722%), saturation 0.35097→0.3646 (3.8843%), warmth R−B 0.11608→0.1174 (1.1401%; 8-bit 29.6→29.937), edge ×0.9742/HF ×0.9745, clip>0.90 3222→3345 px (0.008→0.0081%), clip>0.95 42→39 px; RIM/TIP band: luma -1.8209%, p05 0.14115→0.13696, p95 0.51139→0.49946, R/B 1.36367→1.38046 (1.2307%), sat 3.5055%, warmth 0.09746→0.0985 (1.0727%); CORE (deep interior): luma -2.713%, p05 0.13188→0.12698, p50 0.26358→0.2573, R/B 2.4337%, warmth 1.125%; COMPOSITE: luma -0.7468%, p05 0.07182→0.07169, R/B 1.28692→1.29309 (0.4796%), sat 1.8316%, warmth 0.7515%, clip>0.90 3244→3367 px. By group: back (n=225815): hair luma -2.9274% p05 -0.0042 p95 -0.0238, R/B 1.36438→1.38049 (1.1802%), sat 0.27799→0.28665 (3.1152%), warmth 0.0865→0.08648, edge ×0.9639/HF ×0.9636, clip>90 383→339 px; rim luma -2.2108% p05 -0.0033 p95 -0.0169, R/B 1.27387→1.28801 (1.11%), sat 3.6105%, warmth 0.06395→0.06445; core luma -3.5402% p05 -0.0049; closeup (n=446656): hair luma -1.0686% p05 -0.0048 p95 -0.0003, R/B 1.50529→1.51803 (0.8463%), sat 0.36167→0.37164 (2.7575%), warmth 0.15902→0.15998, edge ×0.9865/HF ×0.9869, clip>90 23→23 px; rim luma -0.8712% p05 -0.0045 p95 -0.0006, R/B 1.43408→1.44166 (0.5284%), sat 2.0413%, warmth 0.15425→0.15482; core luma -1.1895% p05 -0.0048; detail (n=443081): hair luma -2.9534% p05 -0.0046 p95 -0.0204, R/B 1.43984→1.46565 (1.7929%), sat 0.32387→0.33617 (3.7991%), warmth 0.09284→0.09343, edge ×0.9642/HF ×0.964, clip>90 0→0 px; rim luma -2.0333% p05 -0.0038 p95 -0.0137, R/B 1.26099→1.27188 (0.8634%), sat 3.497%, warmth 0.06076→0.06111; core luma -3.5734% p05 -0.0049; hairline (n=816743): hair luma -1.7971% p05 -0.0046 p95 -0.0039, R/B 1.52063→1.5431 (1.4773%), sat 0.39186→0.40652 (3.7399%), warmth 0.1282→0.12953, edge ×0.9969/HF ×0.9979, clip>90 0→0 px; rim luma -1.6096% p05 -0.0049 p95 -0.0019, R/B 1.41757→1.42844 (0.7665%), sat 2.4364%, warmth 0.12836→0.12863; core luma -1.882% p05 -0.0042; macro-braid (n=749684): hair luma -3.6512% p05 -0.0056 p95 -0.0226, R/B 1.58944→1.63435 (2.8259%), sat 0.39474→0.41309 (4.6471%), warmth 0.1325→0.13433, edge ×0.9555/HF ×0.957, clip>90 1755→1669 px; rim luma -3.0735% p05 -0.0057 p95 -0.0212, R/B 1.45081→1.48452 (2.3235%), sat 4.8771%, warmth 0.10156→0.1036; core luma -3.7751% p05 -0.0057; macro-end (n=775252): hair luma -2.2308% p05 -0.0052 p95 -0.0079, R/B 1.46139→1.49811 (2.513%), sat 0.3445→0.36304 (5.3835%), warmth 0.10375→0.10691, edge ×0.9822/HF ×0.9833, clip>90 1061→1314 px; rim luma -2.1229% p05 -0.0046 p95 -0.0155, R/B 1.30477→1.32412 (1.483%), sat 4.3025%, warmth 0.07104→0.07249; core luma -2.6423% p05 -0.0054; side (n=398353): hair luma -2.476% p05 -0.0045 p95 -0.0136, R/B 1.62174→1.66707 (2.7949%), sat 0.41354→0.43211 (4.4922%), warmth 0.12148→0.12407, edge ×0.9828/HF ×0.9832, clip>90 0→0 px; rim luma -1.9893% p05 -0.0040 p95 -0.0121, R/B 1.46087→1.48683 (1.7772%), sat 4.0323%, warmth 0.11583→0.11805; core luma -2.7652% p05 -0.0044.

**Totals (52 frames)** — before v19 → after v20:

| band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.29422→0.28733 (-2.34%) | 0.13362→0.1289 | 0.27623→0.27053 | 0.5296→0.51534 | 0.63173→0.61328 | 1.49246→1.5204 (+1.87%) | 0.35097→0.3646 (+3.9%) | 0.11608→0.1174 (+1.1%) | ×0.974 | ×0.975 | 3222→3345 | 42→39 |
| rim/tip band (≤24 px of boundary) | 0.30964→0.304 (-1.82%) | 0.14115→0.13696 | 0.2995→0.29489 | 0.51139→0.49946 | 0.60699→0.58739 | 1.36367→1.38046 (+1.23%) | 0.27398→0.28359 (+3.5%) | 0.09746→0.0985 (+1.1%) | ×0.978 | ×0.979 | 9→8 | 7→7 |
| core (interior >24 px) | 0.28285→0.27518 (-2.71%) | 0.13188→0.12698 | 0.26358→0.2573 | 0.51223→0.49728 | 0.61607→0.59709 | 1.59283→1.6316 (+2.43%) | 0.39822→0.41413 (+4.0%) | 0.12689→0.12832 (+1.1%) | ×0.972 | ×0.972 | 3213→3337 | 35→32 |
| composite (whole frame) | 0.22662→0.22492 (-0.75%) | 0.07182→0.07169 | 0.22118→0.22045 | 0.42861→0.42247 | 0.54078→0.53125 | 1.28692→1.29309 (+0.48%) | 0.19605→0.19965 (+1.8%) | 0.05694→0.05737 (+0.8%) | ×0.973 | ×0.973 | 3244→3367 | 64→61 |

**By group** (mean luma Δ%, p05 Δ luma, R/B Δ%, saturation Δ%, warmth R−B before→after, edge ratio, clip>90 px; rim band in brackets):

| group | frames | hair luma Δ% | hair p05 v19→v20 | hair R/B Δ% | hair sat Δ% | hair warmth v19→v20 | hair edge ratio | hair clip>90 px v19→v20 | rim luma Δ% | rim p05 v19→v20 | rim R/B Δ% | rim sat Δ% | rim warmth v19→v20 | rim edge ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | -2.93 | 0.14738→0.14317 | +1.18 | +3.1 | 0.0865→0.08648 | 0.964 | 383→339 | -2.21 | 0.14421→0.14092 | +1.11 | +3.6 | 0.06395→0.06445 | 0.973 |
| side | 10 | -2.48 | 0.11652→0.11198 | +2.79 | +4.5 | 0.12148→0.12407 | 0.983 | 0→0 | -1.99 | 0.13176→0.12774 | +1.78 | +4.0 | 0.11583→0.11805 | 0.979 |
| detail | 10 | -2.95 | 0.1351→0.13048 | +1.79 | +3.8 | 0.09284→0.09343 | 0.964 | 0→0 | -2.03 | 0.14186→0.13804 | +0.86 | +3.5 | 0.06076→0.06111 | 0.976 |
| closeup | 10 | -1.07 | 0.13517→0.13033 | +0.85 | +2.8 | 0.15902→0.15998 | 0.987 | 23→23 | -0.87 | 0.1498→0.14532 | +0.53 | +2.0 | 0.15425→0.15482 | 0.983 |
| macro-braid | 5 | -3.65 | 0.14585→0.14022 | +2.83 | +4.6 | 0.1325→0.13433 | 0.956 | 1755→1669 | -3.07 | 0.13737→0.13164 | +2.32 | +4.9 | 0.10156→0.1036 | 0.967 |
| macro-end | 5 | -2.23 | 0.13308→0.1279 | +2.51 | +5.4 | 0.10375→0.10691 | 0.982 | 1061→1314 | -2.12 | 0.14379→0.13917 | +1.48 | +4.3 | 0.07104→0.07249 | 0.983 |
| hairline | 2 | -1.80 | 0.10605→0.10142 | +1.48 | +3.7 | 0.1282→0.12953 | 0.997 | 0→0 | -1.61 | 0.12876→0.12389 | +0.77 | +2.4 | 0.12836→0.12863 | 0.993 |

**Focus frames** (18; full 52 in `translucency_diagnostics.results`):

| frame | group | hair luma v19→v20 (Δ%) | hair p05→ | hair p95→ | hair R/B | hair sat | hair warmth | hair edge/HF | hair clip>90 px | rim luma Δ% | rim p05→ | rim R/B | rim warmth | rim edge/HF | composite luma Δ% | composite R/B Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.35435→0.34078 (-3.83%) | 0.14319→0.13675 | 0.75779→0.73333 | 1.58151→1.64444 | 0.40813→0.43457 | 0.15808→0.16287 | ×0.968/×0.967 | 383→339 | -3.89 | 0.1336→0.12578 | 1.5816→1.65544 | 0.12611→0.13134 | ×0.968/×0.968 | -1.74% | +1.31% |
| braid-back | back | 0.2331→0.22823 (-2.09%) | 0.11955→0.11533 | 0.33678→0.33045 | 1.35718→1.36863 | 0.27934→0.2883 | 0.07181→0.07197 | ×0.986/×0.988 | 0→0 | -1.62 | 0.1223→0.11806 | 1.24314→1.24876 | 0.05226→0.05235 | ×0.992/×0.994 | -0.11% | +0.03% |
| soft-waves-back | back | 0.29857→0.29088 (-2.58%) | 0.18131→0.17883 | 0.46686→0.43572 | 1.25753→1.25658 | 0.20554→0.20565 | 0.06939→0.06735 | ×0.957/×0.956 | 0→0 | -2.29 | 0.17225→0.17168 | 1.19823→1.19668 | 0.05443→0.05279 | ×0.957/×0.958 | -0.31% | -0.02% |
| curly-back | back | 0.23978→0.23518 (-1.92%) | 0.14551→0.14096 | 0.32854→0.32384 | 1.46723→1.48999 | 0.32773→0.34001 | 0.09367→0.09524 | ×0.997/×0.999 | 0→0 | -1.45 | 0.15248→0.14896 | 1.28524→1.29423 | 0.06517→0.0659 | ×0.999/×1.001 | -0.40% | +0.24% |
| high-ponytail-back | back | 0.25489→0.24987 (-1.97%) | 0.14278→0.13912 | 0.35512→0.34366 | 1.20246→1.20179 | 0.18866→0.19122 | 0.04738→0.0462 | ×0.972/×0.971 | 0→0 | -1.52 | 0.14191→0.13884 | 1.15652→1.15811 | 0.03822→0.03791 | ×0.977/×0.976 | -0.09% | -0.00% |
| chignon-side | side | 0.26555→0.25814 (-2.79%) | 0.11444→0.10987 | 0.6158→0.59585 | 1.67138→1.74201 | 0.44744→0.47469 | 0.13368→0.13877 | ×0.983/×0.984 | 0→0 | -2.42 | 0.11806→0.11384 | 1.4564→1.49339 | 0.12109→0.12524 | ×0.976/×0.979 | -0.45% | +0.48% |
| braid-side | side | 0.2203→0.21657 (-1.69%) | 0.08363→0.07971 | 0.48967→0.48407 | 1.64838→1.68847 | 0.44317→0.464 | 0.1091→0.11161 | ×1.007/×1.008 | 0→0 | -1.14 | 0.10457→0.10154 | 1.43507→1.44805 | 0.10959→0.11072 | ×1.006/×1.007 | -0.21% | +0.22% |
| curly-side | side | 0.27966→0.27194 (-2.76%) | 0.14778→0.14235 | 0.4488→0.43319 | 1.66031→1.70806 | 0.41102→0.42882 | 0.13986→0.1424 | ×0.974/×0.974 | 0→0 | -2.17 | 0.15422→0.14995 | 1.49522→1.51716 | 0.121→0.12215 | ×0.978/×0.978 | -0.95% | +0.67% |
| chignon-detail | detail | 0.27063→0.26278 (-2.90%) | 0.12507→0.11909 | 0.61779→0.60964 | 1.79099→1.91025 | 0.49521→0.53593 | 0.15244→0.16123 | ×0.979/×0.978 | 0→0 | -3.47 | 0.13812→0.1328 | 1.50485→1.56829 | 0.10807→0.11353 | ×0.982/×0.987 | -1.52% | +2.54% |
| soft-waves-detail | detail | 0.30548→0.29534 (-3.32%) | 0.18167→0.17777 | 0.50768→0.47492 | 1.32263→1.32916 | 0.24902→0.25315 | 0.08646→0.08499 | ×0.945/×0.945 | 0→0 | -2.40 | 0.17708→0.17507 | 1.21873→1.22121 | 0.06011→0.05924 | ×0.954/×0.955 | -1.04% | +0.07% |
| chignon-closeup | closeup | 0.41203→0.40804 (-0.97%) | 0.14102→0.13628 | 0.73575→0.7341 | 1.5208→1.53778 | 0.37834→0.39184 | 0.17181→0.17401 | ×0.993/×0.993 | 0→0 | -1.00 | 0.15474→0.14995 | 1.44827→1.46093 | 0.16387→0.16561 | ×0.989/×0.989 | -0.24% | +0.22% |
| high-ponytail-closeup | closeup | 0.40945→0.40678 (-0.65%) | 0.11108→0.10716 | 0.73297→0.73297 | 1.45606→1.46077 | 0.3326→0.33815 | 0.15391→0.15402 | ×0.996/×0.996 | 0→0 | -0.67 | 0.13768→0.1339 | 1.39419→1.39682 | 0.1492→0.14894 | ×0.986/×0.986 | -0.15% | +0.05% |
| chignon-macro-end | macro-end | 0.32214→0.31328 (-2.75%) | 0.12616→0.11996 | 0.78576→0.78693 | 1.65898→1.74969 | 0.46704→0.50582 | 0.15848→0.16763 | ×0.976/×0.978 | 1058→1309 | -3.77 | 0.13121→0.12475 | 1.50434→1.56907 | 0.11033→0.11576 | ×0.985/×0.991 | -1.87% | +3.04% |
| braid-macro-end | macro-end | 0.22216→0.21731 (-2.18%) | 0.09034→0.08585 | 0.35903→0.34726 | 1.35598→1.37268 | 0.31273→0.32702 | 0.06841→0.06935 | ×0.979/×0.982 | 0→0 | -1.58 | 0.11446→0.11017 | 1.18673→1.18967 | 0.044→0.04388 | ×0.979/×0.985 | -0.24% | +0.09% |
| chignon-macro-braid | macro-braid | 0.36558→0.35055 (-4.11%) | 0.14464→0.13819 | 0.77829→0.75873 | 1.58816→1.65708 | 0.41569→0.44479 | 0.16464→0.1701 | ×0.961/×0.962 | 1753→1662 | -4.42 | 0.12934→0.12184 | 1.53336→1.59731 | 0.11913→0.12314 | ×0.965/×0.967 | -2.18% | +1.73% |
| braid-macro-braid | macro-braid | 0.21077→0.20457 (-2.94%) | 0.10136→0.09648 | 0.33014→0.32068 | 1.64597→1.69647 | 0.41772→0.43886 | 0.104→0.10606 | ×0.966/×0.969 | 0→0 | -1.76 | 0.10748→0.10324 | 1.30252→1.31401 | 0.06202→0.06276 | ×0.991/×0.994 | -0.53% | +0.33% |
| chignon-macro-hairline | hairline | 0.31849→0.31277 (-1.80%) | 0.12285→0.11779 | 0.65232→0.64869 | 1.58281→1.61723 | 0.41494→0.43436 | 0.1441→0.14706 | ×0.997/×0.998 | 0→0 | -1.50 | 0.12854→0.12352 | 1.45704→1.4744 | 0.13449→0.13617 | ×0.995/×0.997 | -0.89% | +0.87% |
| high-ponytail-macro-hairline | hairline | 0.29972→0.29433 (-1.80%) | 0.08925→0.08504 | 0.62795→0.62379 | 1.45845→1.46896 | 0.36878→0.37867 | 0.1123→0.11199 | ×0.997/×0.998 | 0→0 | -1.72 | 0.12899→0.12425 | 1.3781→1.38247 | 0.12222→0.12109 | ×0.992/×0.993 | -0.78% | +0.20% |

**Honest read (translucency / colour)**: the numbers above are the measured direction —
if rim/tip luma and warmth rise while hair mean luma stays near ±3%, p05 is slightly
lifted and saturation/R/B stay near v19, that is **soft warm backlit edges/tips + a
slight shadow lift** (#4 slightly improved); if mean luma, R/B or saturation move
strongly or clipping rises, that is an **orange cast / over-bright / plastic-glow
regression** and must be reported as such. **Analytic approximation only**: no
ray-traced self-shadow, no real multiple scattering / transport, no HDRI, no
transmission through the full hair mass; thin-strand glow remains a shader lobe. #4
stays **Partial** (slightly improved or unchanged — judged honestly); 0/8, NOT
photorealistic. Check `chignon-back`, `chignon-macro-end`, `chignon-macro-hairline`,
`high-ponytail-closeup` and `v19-v20-sheet.jpg` for orange-cast / halo-glow reading.

## Flyaway / halo diagnostics (v19 → v20; 50 back/side/detail/macro-braid/macro-end/closeup frames)

**Scope**: 50 frames = 10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10
closeup (16 focus keys). Both sides are **decoded-JPEG pixels**: before = shipped
`v19/<key>.jpg` for the 30 base keys (10 back + 10 side + 10 closeup) and, for the other
20 keys (5 macro-braid + 5 macro-end + 10 detail), the committed **round-52 v19
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg`. **Silhouette annulus** (FIXED mask derived from the v20 hair mask,
applied to BOTH decoded JPEGs): body = v20 hair mask eroded by 16 px (Manhattan);
annulus = pixels within 60 px (Manhattan) of body but not body — thin strands, flyaways,
gaps and backdrop near the hair edge. **Thin coverage** = annulus px with
|luma − box_blur31(luma)| > 0.045; **annulus edge/HF** = mean |Δluma| right/down and
mean |luma − 3×3 mean| in the annulus. **Large-loop proxy** = 8-connected components of
the thin map inside the annulus (≥10 px kept; extent = max bbox width/height; large =
extent ≥150 px): components, large count, px in large components, max extent/px, p90
extent. **Hair-mask** coverage/luma/edge/HF/LC from the v19 snapshot → v20 raw
hair-mask. **PROXY ONLY — not a strand count, not a loop count**; use the relative
direction, not absolute truth. Descriptive; higher edge/HF is not a quality score.
The `chignon-back` annulus RLE is shipped in `recompute_guard`, so the annulus/loop
proxy is independently recomputed from the shipped `v19/` + `frames/` JPEGs (sips→BMP).

**Measured verdict (v19→v20)**: v19→v20 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v20 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v19 snapshot → v20 raw): ANNULUS (silhouette ring: body = v20 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 26.517%→26.0982% (-0.4188 pp), thin px 2294753.0→2260332.0, edge ×0.974/HF ×0.9742; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 10488.0→10524.0, large 200.0→198.0 (px 1235675.0→1209531.0, ×0.9788), max extent 980.0→1046.0 px, max px 58858.0→56078.0, p90 extent 40.0→39.28 px; HAIR-MASK: coverage 21.9716%→21.9558% (-0.0159 pp), mean luma -2.3465%, edge ×0.9725, HF ×0.9728. By group: back (n=10): annulus thin coverage 22.501%→22.0162% (-0.4847 pp), annulus edge ×0.9695/HF ×0.9697; large-thin components 23.0→28.0 (px 134509.0→139340.0, ×1.0359); hair-mask coverage 10.902%→10.89% (-0.012 pp), luma -2.8888%, edge ×0.9621, HF ×0.9623; closeup (n=10): annulus thin coverage 24.7501%→24.4535% (-0.2966 pp), annulus edge ×0.9779/HF ×0.9779; large-thin components 49.0→50.0 (px 293324.0→284169.0, ×0.9688); hair-mask coverage 21.5529%→21.5401% (-0.0128 pp), luma -1.0349%, edge ×0.9849, HF ×0.9857; detail (n=10): annulus thin coverage 25.8789%→25.46% (-0.4188 pp), annulus edge ×0.9735/HF ×0.9737; large-thin components 36.0→29.0 (px 199122.0→175860.0, ×0.8832); hair-mask coverage 21.3839%→21.3677% (-0.0161 pp), luma -2.9296%, edge ×0.9629, HF ×0.963; macro-braid (n=5): annulus thin coverage 26.133%→25.2737% (-0.8593 pp), annulus edge ×0.963/HF ×0.9633; large-thin components 19.0→19.0 (px 110443.0→106956.0, ×0.9684); hair-mask coverage 36.171%→36.1538% (-0.0172 pp), luma -3.6336%, edge ×0.9606, HF ×0.9606; macro-end (n=5): annulus thin coverage 35.9919%→35.7002% (-0.2917 pp), annulus edge ×0.9805/HF ×0.9806; large-thin components 29.0→26.0 (px 210968.0→213116.0, ×1.0102); hair-mask coverage 37.4074%→37.3868% (-0.0206 pp), luma -2.2097%, edge ×0.9837, HF ×0.9845; side (n=10): annulus thin coverage 28.3927%→28.0744% (-0.3182 pp), annulus edge ×0.9762/HF ×0.9768; large-thin components 44.0→46.0 (px 287309.0→290090.0, ×1.0097); hair-mask coverage 19.2301%→19.2107% (-0.0193 pp), luma -2.5164%, edge ×0.9816, HF ×0.9822.

**Totals (50 frames)**:

| metric | before v19 | after v20 | change |
|---|---|---|---|
| hair-mask coverage % | 21.9716 | 21.9558 | -0.0159 pp |
| hair mean luma | 0.2935 | 0.2866 | -2.35% |
| hair edge energy ratio | — | — | ×0.973 |
| hair HF energy ratio | — | — | ×0.973 |
| annulus thin coverage % (|luma−blur31|>0.045) | 26.517 | 26.0982 | -0.42 pp |
| annulus thin px | 2294753.0 | 2260332.0 | -34421 |
| annulus edge / HF ratio | — | — | ×0.974 / ×0.974 |
| thin components (≥10 px) | 10488.0 | 10524.0 | +36 |
| large thin components (extent ≥150 px) | 200.0 | 198.0 | -2 |
| px in large thin components | 1235675.0 | 1209531.0 | -26144 (×0.98) |
| max thin-component extent px | 980.0 | 1046.0 | +66 |
| max thin-component px | 58858.0 | 56078.0 | -2780 |
| p90 thin-component extent px | 40.0 | 39.28 | -0.72 |

**By group**:

| group | frames | annulus thin % v19→v20 | annulus edge ratio | annulus HF ratio | large components v19→v20 | large px v19→v20 | max extent px v19→v20 | hair-mask cov % v19→v20 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 22.501→22.0162 (-0.48 pp) | 0.970 | 0.970 | 23.0→28.0 | 134509.0→139340.0 | 592.0→484.0 | 10.902→10.89 (-0.012 pp) | -2.89 | 0.962 | 0.962 |
| side | 10 | 28.3927→28.0744 (-0.32 pp) | 0.976 | 0.977 | 44.0→46.0 | 287309.0→290090.0 | 793.0→782.0 | 19.2301→19.2107 (-0.019 pp) | -2.52 | 0.982 | 0.982 |
| detail | 10 | 25.8789→25.46 (-0.42 pp) | 0.974 | 0.974 | 36.0→29.0 | 199122.0→175860.0 | 980.0→601.0 | 21.3839→21.3677 (-0.016 pp) | -2.93 | 0.963 | 0.963 |
| macro-braid | 5 | 26.133→25.2737 (-0.86 pp) | 0.963 | 0.963 | 19.0→19.0 | 110443.0→106956.0 | 650.0→655.0 | 36.171→36.1538 (-0.017 pp) | -3.63 | 0.961 | 0.961 |
| macro-end | 5 | 35.9919→35.7002 (-0.29 pp) | 0.981 | 0.981 | 29.0→26.0 | 210968.0→213116.0 | 868.0→1046.0 | 37.4074→37.3868 (-0.021 pp) | -2.21 | 0.984 | 0.985 |
| closeup | 10 | 24.7501→24.4535 (-0.30 pp) | 0.978 | 0.978 | 49.0→50.0 | 293324.0→284169.0 | 794.0→836.0 | 21.5529→21.5401 (-0.013 pp) | -1.03 | 0.985 | 0.986 |

**Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

| frame | group | annulus thin % v19→v20 | annulus edge ratio | annulus HF ratio | large components v19→v20 | large px v19→v20 | max extent v19→v20 | hair cov % v19→v20 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 27.0194→26.1277 (-0.89 pp) | 0.963 | 0.960 | 3→5 | 29118→26992 | 592→484 | 29.596→29.5625 | -3.76 | 0.966 | 0.965 |
| braid-back | back | 17.6474→17.6608 (+0.01 pp) | 0.978 | 0.978 | 2→3 | 7412→6944 | 305→258 | 4.3758→4.3668 | -2.06 | 0.984 | 0.986 |
| soft-waves-back | back | 25.9849→24.7492 (-1.24 pp) | 0.961 | 0.961 | 2→2 | 17665→15916 | 339→339 | 8.2836→8.2727 | -2.52 | 0.955 | 0.956 |
| curly-back | back | 26.6568→26.7659 (+0.11 pp) | 0.995 | 0.996 | 3→3 | 16785→19422 | 340→451 | 17.337→17.3277 | -1.92 | 0.997 | 1.000 |
| chignon-side | side | 25.858→25.6443 (-0.21 pp) | 0.974 | 0.974 | 5→5 | 23624→22931 | 433→430 | 14.2485→14.2177 | -2.82 | 0.981 | 0.982 |
| braid-side | side | 24.9074→25.2278 (+0.32 pp) | 1.000 | 1.000 | 3→4 | 20999→26557 | 663→663 | 13.0161→13.0073 | -1.77 | 1.007 | 1.008 |
| curly-side | side | 41.0673→40.5413 (-0.53 pp) | 0.978 | 0.978 | 2→2 | 60190→58744 | 793→782 | 27.5104→27.5049 | -2.72 | 0.974 | 0.974 |
| chignon-detail | detail | 36.1562→35.5076 (-0.65 pp) | 0.979 | 0.977 | 3→4 | 42226→38117 | 980→504 | 37.3948→37.3415 | -2.85 | 0.976 | 0.976 |
| soft-waves-detail | detail | 28.1592→26.8481 (-1.31 pp) | 0.956 | 0.956 | 5→3 | 17932→12163 | 198→227 | 21.8267→21.815 | -3.28 | 0.944 | 0.944 |
| chignon-macro-end | macro-end | 38.4491→37.6867 (-0.76 pp) | 0.978 | 0.976 | 5→4 | 50389→51461 | 868→1046 | 48.7802→48.733 | -2.70 | 0.977 | 0.978 |
| braid-macro-end | macro-end | 26.1019→26.044 (-0.06 pp) | 0.972 | 0.974 | 7→4 | 21796→17637 | 508→509 | 8.8811→8.873 | -2.20 | 0.983 | 0.985 |
| chignon-macro-braid | macro-braid | 30.5924→29.2768 (-1.32 pp) | 0.957 | 0.956 | 3→3 | 33323→30199 | 650→655 | 34.8198→34.7817 | -4.05 | 0.962 | 0.961 |
| braid-macro-braid | macro-braid | 20.9012→20.7404 (-0.16 pp) | 0.977 | 0.979 | 6→6 | 13699→18256 | 277→366 | 16.5587→16.5548 | -2.94 | 0.975 | 0.977 |
| chignon-closeup | closeup | 24.2881→24.0309 (-0.26 pp) | 0.987 | 0.986 | 2→3 | 23141→22117 | 430→332 | 15.1099→15.1051 | -0.95 | 0.992 | 0.994 |
| high-ponytail-closeup | closeup | 21.6084→21.5334 (-0.07 pp) | 0.986 | 0.986 | 5→5 | 24989→20403 | 399→259 | 14.3891→14.3778 | -0.64 | 0.993 | 0.995 |
| braid-detail | detail | 16.5242→16.6983 (+0.17 pp) | 0.985 | 0.985 | 2→3 | 3958→6684 | 170→329 | 7.1107→7.1035 | -2.24 | 0.983 | 0.985 |

**Honest read (flyaway/halo)**: the large-thin-component proxy and annulus thin/edge/HF
totals above are the measured direction — if large components / large px / max extent
fall while annulus thin coverage and hair-mask coverage rise, that is **fewer big wire
loops + more fine halo strands** (a modest #3 improvement); if the loop proxy does not
fall, or halo coverage is unchanged, say so. **PROXY ONLY**: thin components include
flyaway/halo dashes, specular edges and JPEG/DCT texture, so absolute counts are not
strand counts; same annulus mask both sides keeps the comparison consistent. **Flyaways
remain thin ribbon strips/sparse wisps, not a full fibre halo/frizz cloud**; natural
strays can be lost where loops were tamed — check `chignon-back` / back / side frames
and `v19-v20-sheet.jpg` for sparse-stick or bald-silhouette reading. #3 stays **Partial**
(improved or unchanged — judged honestly); 0/8, NOT photorealistic.

## Fringe / hairline diagnostics (v19 → v20; 2 hairline macros × 3 fixed JPEG ROIs)

**Scope**: 6 fixed JPEG-domain ROIs on `chignon-macro-hairline` and
`high-ponytail-macro-hairline`: the existing **hairline ROI** (same rects as
`scalp_coverage`: chignon 430,730–1280,1010; high-ponytail 450,640–1300,980), a
**fringe band** (hairline transition + upper forehead where fringe strands drape:
chignon 470,860–1260,980; high-ponytail 480,780–1280,920) and a **mid-forehead clean
band** (chignon 500,980–1240,1070; high-ponytail 500,920–1260,1040 — fringe may or may
not reach it; reported honestly). before = decoded `v19/<key>.jpg`, after = decoded
`frames/` JPEGs (same decoder). Per ROI: bright_pink / skin_bright / dark_hair class
counts (same thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean
|Δluma| over right/down neighbour pairs, **3×3 Laplacian energy** = mean
|4L−neighbours| over interior pixels. Hairline hair-mask coverage / luma / edge / HF
come from the v19 snapshot → v20 raw hair-mask. **Central-face box** (640,640–1060,900
at 1920×1080: eyes/nose/mouth/cheeks, below the brows — forehead above may receive fringe strands) MAD on the 10 closeup frames: face/eyes must be untouched. Descriptive
only; not a perceptual score.

**Measured verdict (v19→v20)**: v19→v20 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 249145→245479 px (1.4714% red.), 47.2761%→46.5805% of ROI (Δ-0.6956 pp), skin 32.2647%→31.8789%, dark hair 28.1607%→29.3106% (Δ1.1499 pp), mean luma 0.4242→0.4204 (-0.9%); hairline edge ×1.0009, 3×3 Laplacian ×1.0007; per key: chignon-hairline bright-pink 123879→121935 (+1.6% red.), pct 52.05%→51.23%, dark 25.36%→26.65%, edge ×1.001, Lap ×1.000; high-ponytail-hairline bright-pink 125266→123544 (+1.4% red.), pct 43.34%→42.75%, dark 30.47%→31.50%, edge ×1.001, Lap ×1.001; FRINGE BAND dark 33837→35748 px (+5.6%), mean luma -0.6%, edge ×1.0026, Lap ×1.0023; MID-FOREHEAD CLEAN BAND dark 872→963 px (+10.4% — report honestly; may rise if fringe reaches it), edge ×1.0077; hairline hair-mask coverage 39.3967%→39.3877% (-0.009 pp), hair luma -1.7805%, hair edge ×0.9957, HF ×0.997; central-face box (10 closeup frames): MAD luma 0.152/255 (max 0.764), px>8 0.127% (max 0.475%), mean luma 0.5728→0.5724 — face/eyes untouched if ~0.

**ROI results** (decoded-JPEG pixels):

| ROI | group | bright-pink px v19→v20 | bright-pink % v19→v20 | skin % v19→v20 | dark hair % v19→v20 | mean luma v19→v20 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 69315→68522 (-793) | 73.1171→72.2806 (-0.84 pp) | 54.5411→53.9525 | 10.2205→11.1308 (+0.91 pp) | 0.5165→0.5133 (-0.6%) | 1.003 | 1.003 |
| chignon-hairline | hairline | 123879→121935 (-1944) | 52.05→51.2332 (-0.82 pp) | 37.1193→36.5613 | 25.3613→26.6504 (+1.29 pp) | 0.4408→0.4364 (-1.0%) | 1.001 | 1.000 |
| chignon-mid-forehead | mid-forehead | 65738→65678 (-60) | 98.7057→98.6156 (-0.09 pp) | 93.6261→93.4069 | 0.1021→0.1051 (+0.00 pp) | 0.6352→0.6346 (-0.1%) | 1.016 | 1.018 |
| high-ponytail-fringe-band | fringe-band | 61117→60588 (-529) | 54.5688→54.0964 (-0.47 pp) | 32.533→32.2616 | 21.5607→22.4964 (+0.94 pp) | 0.4414→0.4387 (-0.6%) | 1.002 | 1.002 |
| high-ponytail-hairline | hairline | 125266→123544 (-1722) | 43.3446→42.7488 (-0.60 pp) | 28.2668→28.0228 | 30.4661→31.5014 (+1.04 pp) | 0.4075→0.4044 (-0.8%) | 1.001 | 1.001 |
| high-ponytail-mid-forehead | mid-forehead | 86597→86474 (-123) | 94.9529→94.818 (-0.13 pp) | 85.7982→85.6305 | 0.8816→0.9792 (+0.10 pp) | 0.6127→0.6121 (-0.1%) | 1.004 | 1.003 |

**Group totals (2 hairline macros each)**:

| group | ROIs | bright-pink px v19→v20 | reduction | bright-pink % v19→v20 | dark hair px v19→v20 | dark % v19→v20 | mean luma v19→v20 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|---|
| hairline | 2 | 249145→245479 (-3666) | +1.5% | 47.2761→46.5805 (-0.70 pp) | 148407→154467 (+6060) | 28.1607→29.3106 (+1.15 pp) | 0.4242→0.4204 (-0.0038) | 1.001 | 1.001 |
| fringe-band | 2 | 130432→129110 (-1322) | +1.0% | 63.0716→62.4323 (-0.64 pp) | 33837→35748 (+1911) | 16.3622→17.2863 (+0.92 pp) | 0.479→0.476 (-0.0030) | 1.003 | 1.002 |
| mid-forehead | 2 | 152335→152152 (-183) | +0.1% | 96.5368→96.4208 (-0.12 pp) | 872→963 (+91) | 0.5526→0.6103 (+0.06 pp) | 0.624→0.6234 (-0.0006) | 1.008 | 1.008 |

**Hairline hair-mask (2 macros, raw)**: coverage 39.3967%→39.3877% (-0.01 pp); hair mean luma -1.8%; edge ×0.996, HF ×0.997, LC ×0.995.

**Central-face box (10 closeup frames, 640–1060 × 640–900: eyes/nose/mouth/cheeks)**: MAD luma 0.1516/255 (max 0.7637), MAD RGB 0.1793/255, px>8 0.127% (max 0.4753%), max luma diff 39.5708/255, mean luma 0.5728→0.5724 — face/eyes untouched when ~0.

**Honest read (fringe)**: hairline pink — hairline-ROI bright-pink +1.5% relative (task-231 target ≥8–15%);
the fringe band dark/tone and the mid-forehead clean band show where the strands actually
drape — if the clean forehead band (mid-forehead) rises, that is reported as fringe reaching lower on the
forehead (not a zero-change claim); if it stays flat, the fringe is confined to the
hairline/upper forehead. The added hair pixels are real geometry but still **thin ribbon
strips / sparse wisps**, not a full feathered fringe/volume; check the hairline macro and
`v19-v20-sheet.jpg` / `hairline-contact-sheet.jpg` for wig/cap/over-dark or sparse-stick
reading. Hairline/parting geometry is unchanged; #2 hairline stays **Partial** (improved
only if the measured pink drop + edge/Laplacian + visual plausibility support it);
still **0/8, NOT photorealistic**.

## Lighting / highlight diagnostics (v19 → v20 re-baseline; 49 macro/back/detail/closeup frames; task-228 lighting retained, task-231 fringe added)

**Scope**: 49 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 back + 10 detail + 10 closeup. Both sides are **decoded-JPEG pixels**:
before = shipped `v19/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part +
2 crown + 2 hairline) and, for the other 20 keys (5 macro-braid + 5 macro-end + 10
detail), the committed **round-52 v19 frames** (same q91/q83;
numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
all 49. **Hair-mask stats** use the v20 hair-only/flat mask applied to both sides
(task-231 changes lighting only, so the mask applies to both); **composite** = whole
frame (no mask). Fields: mean/p50/p95/p99 luma, luma std, highlight clipping counts/pct
>0.85/>0.90/>0.95, top-5%/top-1% mean luma, highlight-band width (p99−p95), **hi-band
edge** = mean |Δluma| over right/down neighbour pairs where both pixels are in the top-10%
luma band (lower = softer highlight stripes), edge/HF/8×8 local contrast, mean saturation.
Descriptive only; not a perceptual score.

**Measured verdict (v19→v20)**: v19→v20 lighting/highlight over 49 frames (19 macro + 10 back + 10 detail + 10 closeup; decoded-JPEG pixels, hair mask = v20 mask): hair-mask mean luma 0.2994→0.2926 (-2.3%), p95 0.5339→0.5207, p99 0.6320→0.6152, luma std 0.1247→0.1222 (x0.980), highlight >0.90 70→73 px (0.009%→0.009%), >0.95 1→1 px (0.000%→0.000%), top5% mean 0.5940→0.5787 (-2.6%), hi-band width p99−p95 0.0981→0.0945, hi-band edge (softness) 0.04540→0.04310 (x0.949), edge x0.976, HF x0.978, LC x0.973, mean saturation 0.3438→0.3563; composite (whole frame, same 49 keys): mean luma 0.2297→0.2277 (-0.9%), p95 0.4425→0.4365, p99 0.5465→0.5375, >0.90 70→73 px, hi-band edge 0.03050→0.02900 (x0.951), edge x0.982, HF x0.974. By group: back (n=10): mean luma 0.2758→0.2677 (-2.9%), p95 0.4530→0.4292, >0.90 38→34 px (0.006%→0.005%), hi-band edge 0.05800→0.05360 (x0.924), edge x0.965, HF x0.964; closeup (n=10): mean luma 0.3916→0.3874 (-1.1%), p95 0.7179→0.7175, >0.90 2→2 px (0.000%→0.000%), hi-band edge 0.00410→0.00400 (x0.976), edge x0.988, HF x0.986; detail (n=10): mean luma 0.2593→0.2516 (-3.0%), p95 0.4377→0.4174, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.06370→0.05960 (x0.936), edge x0.965, HF x0.964; macro (n=19): mean luma 0.2845→0.2774 (-2.5%), p95 0.5303→0.5196, >0.90 159→169 px (0.019%→0.020%), hi-band edge 0.05080→0.04950 (x0.974), edge x0.984, HF x0.983.

**Hair-mask totals (49 frames)**:

| metric | before v19 | after v20 | change |
|---|---|---|---|
| mean luma | 0.2994 | 0.2926 | -2.3% |
| p95 luma | 0.5339 | 0.5207 | -0.0132 |
| p99 luma | 0.632 | 0.6152 | -0.0168 |
| luma std | 0.1247 | 0.1222 | ×0.980 |
| highlight >0.90 px | 70.0 | 73.0 | +3 px (0.0088%→0.009%) |
| highlight >0.95 px | 1.0 | 1.0 | +0 px (0.0001%→0.0001%) |
| top-5% mean luma | 0.594 | 0.5787 | -2.6% |
| highlight-band width p99−p95 | 0.0981 | 0.0945 | -0.0036 |
| hi-band edge (softness; lower=softer) | 0.0454 | 0.0431 | ×0.949 |
| edge energy | 0.0531 | 0.0518 | ×0.976 |
| HF energy | 0.0364 | 0.0356 | ×0.978 |
| 8×8 local contrast | 0.0585 | 0.0569 | ×0.973 |
| mean saturation | 0.3438 | 0.3563 | +0.0125 |

**Composite whole-frame (49 keys)**: mean luma 0.2297→0.2277 (-0.9%); p95 0.4425→0.4365; p99 0.5465→0.5375; luma std 0.1083→0.1066 (×0.984); >0.90 70.0→73.0 px (0.0034%→0.0035%); >0.95 1.0→1.0 px; top-5% mean 0.5067→0.4986 (-1.6%); hi-band edge 0.0305→0.029 (×0.951); edge ×0.982, HF ×0.974.

By group (hair-mask):

| group | frames | mean luma v19→v20 | p95 v19→v20 | p99 v19→v20 | luma std ratio | >0.90 px v19→v20 | >0.95 px v19→v20 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 0.2845→0.2774 (-2.5%) | 0.5303→0.5196 | 0.6314→0.6197 | 0.984 | 159.0→169.0 | 1.0→1.0 | -1.9 | 0.974 | 0.984 | 0.983 |
| back | 10 | 0.2758→0.2677 (-2.9%) | 0.453→0.4292 | 0.5708→0.5397 | 0.941 | 38.0→34.0 | 0.0→0.0 | -5.4 | 0.924 | 0.965 | 0.964 |
| detail | 10 | 0.2593→0.2516 (-3.0%) | 0.4377→0.4174 | 0.5751→0.5463 | 0.953 | 0.0→0.0 | 0.0→0.0 | -4.8 | 0.936 | 0.965 | 0.964 |
| closeup | 10 | 0.3916→0.3874 (-1.1%) | 0.7179→0.7175 | 0.7513→0.7509 | 1.009 | 2.0→2.0 | 2.0→2.0 | -0.1 | 0.976 | 0.988 | 0.986 |

**Focus frames** (lighting question; full 49 in `lighting_diagnostics.results`):

| frame | group | hair mean luma v19→v20 | Δ% | p95 v19→v20 | p99 v19→v20 | luma std ratio | >0.90 px v19→v20 | >0.95 px v19→v20 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio | composite mean Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-macro-part | macro | 0.2473→0.243 | -1.7 | 0.4752→0.4738 | 0.5752→0.5733 | 1.004 | 25→20 | 0→0 | -0.3 | 1.014 | 1.004 | 1.004 | -1.11 |
| chignon-macro-end | macro | 0.3221→0.3133 | -2.7 | 0.7858→0.7869 | 0.8634→0.8661 | 1.001 | 1058→1309 | 4→3 | +0.3 | 1.032 | 0.976 | 0.978 | -1.88 |
| braid-macro-braid | macro | 0.2108→0.2046 | -2.9 | 0.3301→0.3207 | 0.4232→0.3887 | 0.963 | 0→0 | 0→0 | -5.9 | 0.771 | 0.966 | 0.969 | -0.56 |
| braid-macro-end | macro | 0.2222→0.2173 | -2.2 | 0.359→0.3473 | 0.4828→0.4569 | 0.979 | 0→0 | 0→0 | -5.2 | 0.867 | 0.979 | 0.982 | -0.25 |
| chignon-closeup | closeup | 0.412→0.408 | -1.0 | 0.7358→0.7341 | 0.7643→0.7643 | 1.008 | 0→0 | 0→0 | -0.2 | 0.922 | 0.993 | 0.993 | -0.27 |
| high-ponytail-macro-hairline | macro | 0.2997→0.2943 | -1.8 | 0.628→0.6238 | 0.6837→0.6786 | 0.996 | 0→0 | 0→0 | -0.8 | 0.968 | 0.997 | 0.998 | -0.79 |
| soft-waves-macro-end | macro | 0.2581→0.2534 | -1.8 | 0.3744→0.359 | 0.5021→0.4778 | 0.966 | 0→0 | 0→0 | -5.0 | 0.896 | 0.976 | 0.978 | -0.84 |
| curly-macro-braid | macro | 0.2295→0.2235 | -2.6 | 0.3362→0.3271 | 0.4221→0.397 | 0.972 | 0→0 | 0→0 | -4.5 | 0.866 | 0.986 | 0.988 | -1.29 |
| chignon-back | back | 0.3544→0.3408 | -3.8 | 0.7578→0.7333 | 0.8587→0.8536 | 0.964 | 383→339 | 0→0 | -1.5 | 1.133 | 0.968 | 0.967 | -1.78 |
| braid-back | back | 0.2331→0.2282 | -2.1 | 0.3368→0.3304 | 0.4155→0.3832 | 0.976 | 0→0 | 0→0 | -4.6 | 0.785 | 0.986 | 0.988 | -0.10 |
| soft-waves-back | back | 0.2986→0.2909 | -2.6 | 0.4669→0.4357 | 0.6011→0.569 | 0.915 | 0→0 | 0→0 | -5.8 | 0.948 | 0.957 | 0.956 | -0.29 |
| chignon-macro-braid | macro | 0.3656→0.3506 | -4.1 | 0.7783→0.7587 | 0.8695→0.8662 | 0.964 | 1753→1662 | 16→14 | -1.1 | 1.122 | 0.961 | 0.962 | -2.20 |
| soft-waves-detail | detail | 0.3055→0.2953 | -3.3 | 0.5077→0.4749 | 0.6444→0.6066 | 0.911 | 0→0 | 0→0 | -6.1 | 0.957 | 0.945 | 0.945 | -1.07 |
| high-ponytail-closeup | closeup | 0.4095→0.4068 | -0.7 | 0.733→0.733 | 0.7643→0.7643 | 1.007 | 0→0 | 0→0 | +0.0 | 1.008 | 0.996 | 0.996 | -0.15 |
| braid-closeup | closeup | 0.4333→0.4305 | -0.6 | 0.7318→0.7318 | 0.761→0.761 | 1.008 | 3→3 | 3→3 | +0.0 | 1.000 | 0.993 | 0.996 | -0.19 |
| curly-closeup | closeup | 0.3678→0.3622 | -1.5 | 0.7106→0.7106 | 0.7453→0.7453 | 1.011 | 3→3 | 2→2 | +0.0 | 0.995 | 0.981 | 0.981 | -0.65 |

**Honest read (lighting — round-53 containment/saturation re-baseline, not a new lighting change)**: task-228
lighting is unchanged; the v19→v20 deltas are mostly the task-252 wolf-cut/face containment + saturation
calibration (deeper shadows / brighter highlights) plus retained fringe strands adding
fine hair edges/coverage locally at the hairline/temple. Measured: hair mean luma
-2.3%, p95 0.5339→0.5207, p99 0.632→0.6152, luma std ×0.980,
hi-band edge ×0.949, edge/HF ×0.976/×0.978, >0.90 70.0→73.0 px; composite mean -0.9%, edge ×0.982, HF ×0.974, hi-band edge ×0.951.
The hi-band edge/hi-band width (the highlight band = top-10% luma pixels) rise slightly because the fringe adds hair-strand detail
in the hairline/forehead frames — **not** because lighting got harder: task-228's own
evidence is round 45 (hi-band edge ×0.944, edge/HF ×0.956/×0.960, mean +0.1%).
**Still analytic shader lighting only: no HDRI, no area-light shadow maps, no GI,
no strand self-shadow / multiple scattering, no ray-traced lens** → #7 lighting
Partially improved (task-228), #4 shadow/translucency unchanged Partial; 0/8. Higher
edge/HF is not a quality score. Fringe/escape/wisp/scalp/dark/strand are re-measured
in the following sections.

## Escape / silhouette diagnostics (v19 → v20; 39 macro/back/detail frames; task-228 layer retained)

**Scope**: 39 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail` (hair-only lower detail).
`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats (Rec.709 mean luma; edge energy; HF energy; 8×8 local contrast) — before
from `v19/frame_stats.json` snapshot, after from v20 (same raw-RGBA domain for both).
`composite` = whole-frame `image_stats` on decoded JPEGs: after from shipped `frames/`
for all 39; before from shipped `v19/<key>.jpg` for the 19 keys with kept v19 before-
frames (10 back + 5 macro-part + 2 crown + 2 hairline) and, for the other 20 keys
(5 macro-braid + 5 macro-end + 10 detail), from the committed **round-52 v19 frames**
(same q91/q83; decoded JPEG numbers only; the 20 JPEGs are
not shipped — budget): those keys are listed in `side_render_before_keys` and their
`before_source` says so. Composite includes backdrop/skin; descriptive only.

**Measured verdict (v19→v20)**: v19→v20 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.17%→28.16% (-0.0% relative, -0.01 pp); hair-mask mean luma -2.7%, edge-energy ratio 0.974, HF ratio 0.974, 8x8 local-contrast ratio 0.970; composite (39 keys with before/after): mean luma -1.0%, edge ratio 0.972, HF ratio 0.972; by group: back (n=10) coverage 10.90%→10.89% (-0.1%), edge ratio 0.964, HF ratio 0.965; detail (n=10) coverage 21.38%→21.37% (-0.1%), edge ratio 0.965, HF ratio 0.965; macro (n=19) coverage 40.83%→40.82% (-0.0%), edge ratio 0.984, HF ratio 0.985. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.

**Totals (39 frames)**: hair-mask coverage **28.1714%→28.1579%** (-0.0% relative, -0.01 pp); hair mean luma 0.2756→0.2682 (-2.7%); hair edge-energy ratio **0.974**, HF ratio **0.974**, 8×8 local-contrast ratio 0.970; composite (39 keys): mean luma 0.2224→0.2202 (-0.97%), edge ratio **0.972**, HF ratio **0.972**, local-contrast ratio 0.970.

By group:

| group | frames | hair coverage % v19→v20 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 40.833→40.8201 (-0.0%) | -2.5 | 0.984 | 0.985 | 0.981 | -1.24 | 0.980 | 0.980 |
| back | 10 | 10.902→10.89 (-0.1%) | -2.9 | 0.964 | 0.965 | 0.959 | -0.49 | 0.965 | 0.965 |
| detail | 10 | 21.3839→21.3677 (-0.1%) | -2.9 | 0.965 | 0.965 | 0.959 | -0.86 | 0.965 | 0.964 |

**Focus frames** (escape/silhouette question):

| frame | group | hair coverage % v19→v20 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio | before source |
|---|---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.5587→16.5548 (-0.00 pp) | -2.9 | 0.975 | 0.977 | 0.969 | -0.56 | 0.964 | 0.966 | v19 side render |
| braid-macro-end | macro | 8.8811→8.873 (-0.01 pp) | -2.2 | 0.983 | 0.985 | 0.974 | -0.25 | 0.966 | 0.969 | v19 side render |
| soft-waves-macro-braid | macro | 48.56→48.5542 (-0.01 pp) | -4.1 | 0.942 | 0.942 | 0.940 | -2.48 | 0.933 | 0.936 | v19 side render |
| soft-waves-macro-end | macro | 34.7495→34.7527 (+0.00 pp) | -1.8 | 0.980 | 0.981 | 0.969 | -0.84 | 0.968 | 0.969 | v19 side render |
| curly-macro-braid | macro | 43.5561→43.5387 (-0.02 pp) | -2.6 | 0.988 | 0.991 | 0.981 | -1.29 | 0.983 | 0.985 | v19 side render |
| chignon-macro-braid | macro | 34.8198→34.7817 (-0.04 pp) | -4.1 | 0.962 | 0.961 | 0.960 | -2.20 | 0.958 | 0.958 | v19 side render |
| chignon-macro-end | macro | 48.7802→48.733 (-0.05 pp) | -2.7 | 0.977 | 0.978 | 0.972 | -1.88 | 0.971 | 0.970 | v19 side render |
| wolf-cut-macro-braid | macro | 37.3604→37.3396 (-0.02 pp) | -3.9 | 0.945 | 0.943 | 0.943 | -1.99 | 0.939 | 0.940 | v19 side render |
| soft-waves-back | back | 8.2836→8.2727 (-0.01 pp) | -2.5 | 0.955 | 0.956 | 0.945 | -0.29 | 0.956 | 0.957 | v19/ JPEG |
| soft-waves-detail | detail | 21.8267→21.815 (-0.01 pp) | -3.3 | 0.944 | 0.944 | 0.936 | -1.07 | 0.946 | 0.946 | v19 side render |
| chignon-back | back | 29.596→29.5625 (-0.03 pp) | -3.8 | 0.966 | 0.965 | 0.962 | -1.78 | 0.965 | 0.964 | v19/ JPEG |
| chignon-detail | detail | 37.3948→37.3415 (-0.05 pp) | -2.8 | 0.976 | 0.976 | 0.968 | -1.49 | 0.971 | 0.969 | v19 side render |
| high-ponytail-back | back | 3.8213→3.8189 (-0.00 pp) | -2.0 | 0.972 | 0.971 | 0.966 | -0.10 | 0.973 | 0.971 | v19/ JPEG |
| high-ponytail-detail | detail | 7.6111→7.6095 (-0.00 pp) | -2.3 | 0.969 | 0.967 | 0.964 | -0.25 | 0.970 | 0.970 | v19 side render |
| sleek-long-back | back | 10.3372→10.3303 (-0.01 pp) | -2.1 | 0.985 | 0.986 | 0.981 | -0.25 | 0.984 | 0.983 | v19/ JPEG |
| curly-back | back | 17.337→17.3277 (-0.01 pp) | -1.9 | 0.997 | 1.000 | 0.990 | -0.39 | 0.993 | 0.993 | v19/ JPEG |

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
(identical/near-identical to v19; no regression) — the escape layer does not change the
hairline-pink/wisp-band diagnostics. Higher edge/HF is not a quality score; composite
includes backdrop/skin.

## Wisp / hairline diagnostics (v19 → v20; task-228 long-wisp layer retained)

6 wisp-band proxy ROIs (1920×1080) on the 2 hairline macros — skin-dominated bands
where long wisps crossing the hairline show as dark marks on pale skin, plus the
hairline-crossing band. Classes as `scalp_coverage` (bright_pink / broad skin_bright /
dark_hair luma<0.28); **wisp proxy** = luma<0.40 px, 4-connected components (≥2 px),
longest horizontal run. **A dark-mark coverage/component proxy, NOT a wisp count**
(hair fringe, stubble and occlusion contribute). before = decoded v19 `v19/`, after =
decoded v20 `frames/` (both JPEG-decoded, same decoder).

**Measured verdict (v19→v20)**: v19→v20 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 32525→34533 (2008), wisp coverage 9.5144%→10.1018% (0.5874 pp), components 2872→2894 (22), longest horizontal wisp run 57→55 px, dark<0.28 2.8337%→3.0575% (0.2238 pp), bright-pink 88.0132%→87.3503% (-0.6629 pp), mean luma 0.5823→0.5798 (-0.0025); hairline macros: bright-pink mean 47.7%→47.0% (-0.7 pp), dark hair/stubble/wisp 27.9%→29.1% (+1.2 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

**Fringe re-baseline (round 51; geometry from round-46 task-231)**: task-231 adds the feathered fringe geometry (1,000
forward/down-draping strands at the front hairline/temple; 1,950 root long wisps + 700
baby hairs retained). The wisp-band proxy counts dark marks on skin, so hairline-crossing
and temple bands rise strongly and the 2 clean-forehead bands also rise (the fringe
drapes over the forehead) — **reported honestly, no zero-change claim**. NOT new
root-wisp geometry: the change is the fringe layer's strands crossing these bands.
wisp<0.40 px 32525→34533, components 2872→2894.

| wisp-band ROI | group | px | wisp<0.40 px v19→v20 | wisp % v19→v20 | components v19→v20 | longest run px | dark<0.28 % v19→v20 | bright-pink % v19→v20 | mean luma v19→v20 |
|---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-forehead | forehead | 87400 | 1172→1344 (+172) | 1.341→1.5378 (+0.20 pp) | 184→220 (+36) | 17→17 | 0.04→0.0492 | 98.1384→97.9062 | 0.63→0.6289 |
| high-ponytail-hairline-forehead | forehead | 86100 | 3271→3400 (+129) | 3.7991→3.9489 (+0.15 pp) | 444→439 (-5) | 37→37 | 0.4077→0.4727 | 94.7689→94.4437 | 0.6122→0.6113 |
| chignon-hairline-temple-right | temple | 25600 | 3481→4265 (+784) | 13.5977→16.6602 (+3.06 pp) | 524→582 (+58) | 6→8 | 0.3008→0.5469 | 74.9492→72.4023 | 0.5112→0.4981 |
| high-ponytail-hairline-temple-right | temple | 13750 | 3047→3318 (+271) | 22.16→24.1309 (+1.97 pp) | 462→452 (-10) | 7→7 | 2.3636→3.0836 | 57.0836→53.6945 | 0.4793→0.4708 |
| chignon-hairline-crossing | hairline-crossing | 55000 | 9984→10262 (+278) | 18.1527→18.6582 (+0.51 pp) | 386→385 (-1) | 57→55 | 8.7164→9.22 | 81.7091→81.1018 | 0.5498→0.5481 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 11570→11944 (+374) | 15.6351→16.1405 (+0.51 pp) | 872→816 (-56) | 28→28 | 5.5473→5.9014 | 83.1459→82.6986 | 0.559→0.5574 |

- **All 6 wisp-band ROIs** (6 ROIs): wisp px 32525→34533 (+2008), coverage 9.5144%→10.1018% (+0.59 pp), components 2872→2894 (+22), dark<0.28 2.8337%→3.0575%, bright-pink 88.0132%→87.3503%, mean luma 0.5823→0.5798.
- **Forehead bands** (2 ROIs): wisp px 4443→4744 (+301), coverage 2.5608%→2.7343% (+0.17 pp), components 628→659 (+31), dark<0.28 0.2225%→0.2594%, bright-pink 96.4663%→96.1879%, mean luma 0.6212→0.6202.
- **Temple bands** (2 ROIs): wisp px 6528→7583 (+1055), coverage 16.5896%→19.2706% (+2.68 pp), components 986→1034 (+48), dark<0.28 1.0216%→1.4333%, bright-pink 68.7065%→65.8653%, mean luma 0.5001→0.4886.
- **Hairline-crossing bands** (2 ROIs): wisp px 21554→22206 (+652), coverage 16.7085%→17.214% (+0.51 pp), components 1258→1201 (-57), dark<0.28 6.8984%→7.3163%, bright-pink 82.5333%→82.0178%, mean luma 0.5551→0.5534.

**Hairline / macro-part / crown coverage (`hairline_roi_cov`, from `scalp_coverage`)**:

| key | group | bright-pink % v19→v20 | dark hair/stubble/wisp % v19→v20 | mean luma v19→v20 |
|---|---|---|---|---|
| chignon-macro-hairline | hairline | 52.05→51.23 | 25.36→26.65 | 0.4408→0.4364 |
| high-ponytail-macro-hairline | hairline | 43.34→42.75 | 30.47→31.5 | 0.4075→0.4044 |
| chignon-macro-part | parting | 24.61→24.33 | 18.79→19.34 | 0.4221→0.4208 |
| braid-macro-part | parting | 23.73→21.48 | 15.99→16.9 | 0.4158→0.4136 |
| chignon-crown | crown-parting-view | 29.35→28.44 | 13.14→13.7 | 0.4388→0.4372 |
| sleek-long-macro-crown | crown | 0.81→0.66 | 21.11→21.61 | 0.3897→0.3874 |
| bubble-ponytail-macro-crown | crown | 1.58→1.45 | 52.89→54.0 | 0.309→0.3048 |

Round-43 long wisps (1,950, root-anchored at hairline/temple/parting/crown) are retained;
round 44 adds mid-guide escape strands. Wisp-band proxy counts dark marks/components,
not wisps; a rise can also come from fringe/stubble/occlusion — coverage proxy only.

## Strand-density / coverage diagnostics (v19 → v20; 19 macro frames)

`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats; before = `v19/frame_stats.json` snapshot, after = v20. Composite =
whole-frame `image_stats` on decoded JPEGs (before `v19/<key>.jpg`, after
`frames/<key>.jpg`) for the 9 macro keys with kept v19 before-frames.

**Measured verdict (v19→v20)**: v19→v20 over 19 macro frames: hair-mask coverage mean 40.83%→40.82% (-0.0% relative, -0.01 pp); hair-mask mean luma -2.5%, edge-energy ratio 0.984, HF ratio 0.985, 8x8 local-contrast ratio 0.981; composite whole-frame (9 keys with shipped v10 JPEGs): mean luma -1.0%, edge ratio 0.996, HF ratio 0.996. Per-view coverage: macro-braid 36.17%→36.15% (-0.0%); macro-crown 21.06%→21.04% (-0.1%); macro-end 37.41%→37.39% (-0.1%); macro-hairline 39.40%→39.39% (-0.0%); macro-part 57.41%→57.40% (-0.0%). Coverage counts hair-mask pixels only (hair-only render vs flat clear colour); it is a coverage proxy, not a strand count. Higher edge/HF is not a quality score — it reflects more/denser thinner strip boundaries plus grain.

| macro key | hair-mask coverage % v19→v20 | Δpp | hair mean luma v19→v20 | hair edge ratio | hair HF ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | 16.5587→16.5548 | -0.004 | 0.2107→0.2045 | 0.975 | 0.977 | n/a | n/a | n/a |
| soft-waves-macro-braid | 48.56→48.5542 | -0.006 | 0.3039→0.2914 | 0.942 | 0.942 | n/a | n/a | n/a |
| curly-macro-braid | 43.5561→43.5387 | -0.017 | 0.2292→0.2233 | 0.988 | 0.991 | n/a | n/a | n/a |
| chignon-macro-braid | 34.8198→34.7817 | -0.038 | 0.3653→0.3505 | 0.962 | 0.961 | n/a | n/a | n/a |
| wolf-cut-macro-braid | 37.3604→37.3396 | -0.021 | 0.3495→0.3359 | 0.945 | 0.943 | n/a | n/a | n/a |
| braid-macro-end | 8.8811→8.873 | -0.008 | 0.2226→0.2177 | 0.983 | 0.985 | n/a | n/a | n/a |
| soft-waves-macro-end | 34.7495→34.7527 | +0.003 | 0.2584→0.2538 | 0.980 | 0.981 | n/a | n/a | n/a |
| curly-macro-end | 52.4707→52.4556 | -0.015 | 0.2166→0.2118 | 0.998 | 1.000 | n/a | n/a | n/a |
| chignon-macro-end | 48.7802→48.733 | -0.047 | 0.3219→0.3132 | 0.977 | 0.978 | n/a | n/a | n/a |
| wolf-cut-macro-end | 42.1555→42.1195 | -0.036 | 0.3517→0.3444 | 0.983 | 0.982 | n/a | n/a | n/a |
| braid-macro-part | 50.35→50.3383 | -0.012 | 0.2528→0.2489 | 1.006 | 1.007 | -0.88% | 1.005 | 1.006 |
| soft-waves-macro-part | 54.0835→54.0818 | -0.002 | 0.2744→0.2692 | 0.998 | 0.998 | -1.16% | 0.998 | 0.998 |
| curly-macro-part | 62.3568→62.3579 | +0.001 | 0.2618→0.2567 | 1.003 | 1.004 | -1.27% | 1.004 | 1.004 |
| chignon-macro-part | 61.7352→61.7353 | +0.000 | 0.247→0.2427 | 1.003 | 1.004 | -1.11% | 1.004 | 1.003 |
| wolf-cut-macro-part | 58.503→58.5015 | -0.001 | 0.3267→0.3177 | 0.983 | 0.983 | -1.89% | 0.983 | 0.983 |
| sleek-long-macro-crown | 20.1041→20.1003 | -0.004 | 0.262→0.2577 | 0.997 | 0.997 | -0.36% | 0.998 | 0.997 |
| bubble-ponytail-macro-crown | 22.0085→21.9883 | -0.020 | 0.3305→0.3225 | 0.979 | 0.979 | -0.64% | 0.980 | 0.981 |
| chignon-macro-hairline | 41.6557→41.6506 | -0.005 | 0.3183→0.3126 | 0.996 | 0.997 | -0.91% | 0.996 | 0.997 |
| high-ponytail-macro-hairline | 37.1376→37.1248 | -0.013 | 0.2995→0.2942 | 0.996 | 0.997 | -0.79% | 0.995 | 0.996 |

**Macro totals (19 frames)**: hair-mask coverage **40.833%→40.8201%** (-0.0% relative, -0.01 pp); hair-mask mean luma 0.2844→0.2773 (-2.5%); hair edge-energy ratio **0.984**, HF ratio **0.985**, 8×8 local-contrast ratio 0.981. **Composite whole-frame** (9 keys): mean luma 0.2581→0.2555 (-1.01%), edge ratio 0.996, HF ratio 0.996.

**Honest read**: the escape-strand layer adds loose strands along lengths/ends; on the
19 macro frames the changes above are the measured direction (small); higher edge/HF is
not a quality score. Strand detail remains Partial (flat ribbon strips + sparse wisp/
escape geometry; braid still bundled).

## Crown/parting/hairline scalp-coverage diagnostics (12 fixed ROIs, v19 → v20)

ROIs (1920x1080): 2 crown macros — sleek-long (780,480,1040,840), bubble-ponytail
(800,440,1020,850); 2 hairline macros — chignon (430,730,1280,1010), high-ponytail
(450,640,1300,980); macro-part — chignon (560,880,920,1070), braid (520,860,900,1030),
soft-waves/wolf-cut/curly (518,864,922,1058); chignon-crown (740,700,960,830);
front-hairline/lower-part — chignon-lower (560,990,920,1070), braid-lower
(520,960,900,1030). before = decoded v19 JPEG in `v19/`, after = decoded v20 JPEG in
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

| key | group | ROI px | bright-pink px v19→v20 | bright-pink % v19→v20 | broad bright-skin % v19→v20 | mean luma v19→v20 | dark hair/stubble/wisp % v19→v20 | cover % v19→v20 | bright-pink red. |
|---|---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | crown | 93600 | 756→618 | 0.81→0.66 | 10.87→10.78 | 0.3897→0.3874 | 21.11→21.61 | 99.19→99.34 | 18.3% |
| bubble-ponytail-macro-crown | crown | 90200 | 1423→1304 | 1.58→1.45 | 6.37→6.3 | 0.309→0.3048 | 52.89→54.0 | 98.42→98.55 | 8.4% |
| chignon-macro-part | parting | 68400 | 16831→16641 | 24.61→24.33 | 21.73→21.72 | 0.4221→0.4208 | 18.79→19.34 | 75.39→75.67 | 1.1% |
| braid-macro-part | parting | 64600 | 15329→13875 | 23.73→21.48 | 12.31→12.18 | 0.4158→0.4136 | 15.99→16.9 | 76.27→78.52 | 9.5% |
| chignon-crown | crown-parting-view | 28600 | 8393→8134 | 29.35→28.44 | 25.34→25.35 | 0.4388→0.4372 | 13.14→13.7 | 70.65→71.56 | 3.1% |
| chignon-macro-hairline | hairline | 238000 | 123879→121935 | 52.05→51.23 | 37.12→36.56 | 0.4408→0.4364 | 25.36→26.65 | 47.95→48.77 | 1.6% |
| high-ponytail-macro-hairline | hairline | 289000 | 125266→123544 | 43.34→42.75 | 28.27→28.02 | 0.4075→0.4044 | 30.47→31.5 | 56.66→57.25 | 1.4% |
| chignon-macro-part-lower | front-hairline-lower | 28800 | 8113→8028 | 28.17→27.88 | 16.91→16.94 | 0.4117→0.4104 | 20.47→21.13 | 71.83→72.12 | 1.0% |
| braid-macro-part-lower | front-hairline-lower | 26600 | 8029→7420 | 30.18→27.89 | 12.82→12.63 | 0.4226→0.4207 | 14.51→15.29 | 69.82→72.11 | 7.6% |
| soft-waves-macro-part | parting | 78376 | 5972→6093 | 7.62→7.77 | 1.27→1.28 | 0.2841→0.2793 | 58.11→60.1 | 92.38→92.23 | -2.0% |
| wolf-cut-macro-part | parting | 78376 | 23274→20466 | 29.7→26.11 | 24.05→21.3 | 0.4247→0.4102 | 22.68→26.56 | 70.3→73.89 | 12.1% |
| curly-macro-part | parting | 78376 | 7857→7996 | 10.02→10.2 | 7.73→7.66 | 0.3175→0.3145 | 50.94→51.57 | 89.98→89.8 | -1.8% |

**Crown-macro (2 keys)**: bright-pink px 2179→1922 (+11.8% reduction); bright-pink 1.1855%→1.0457%; broad bright-skin 8.6632%→8.5849% (+0.9%); mean luma 0.3494→0.3461 (+0.9%); dark hair/stubble/wisp 36.7078%→37.5033%; cover 98.8145%→98.9543%.

**Hairline macros (2 keys)**: bright-pink px 249145→245479 (+1.5% reduction); bright-pink 47.2761%→46.5805%; broad bright-skin 32.2647%→31.8789% (+1.2%); mean luma 0.4242→0.4204 (+0.9%); dark hair/stubble/wisp 28.1607%→29.3106%; cover 52.7239%→53.4195%.

**Front-hairline/lower-part bands (2 keys)**: bright-pink px 16142→15448 (+4.3% reduction); bright-pink 29.1372%→27.8845%; broad bright-skin 14.9458%→14.8736% (+0.5%); mean luma 0.4172→0.4156 (+0.4%); dark hair/stubble/wisp 17.6083%→18.3231%; cover 70.8628%→72.1155%.

**Primary (9 keys)**: bright-pink px 308019→301499 (+2.1% reduction); bright-pink 33.1989%→32.4961%; broad bright-skin 24.1754%→23.9269% (+1.0%); mean luma 0.4064→0.404 (+0.6%); dark hair/stubble/wisp 27.2227%→28.1972%; cover 66.8011%→67.5039%.

**All 12 ROIs**: bright-pink px 345122→336054 (+2.6% reduction); bright-pink 29.677%→28.8972%; broad bright-skin 21.5147%→21.1268% (+1.8%); mean luma 0.3904→0.3866 (+1.0%); dark hair/stubble/wisp 30.5972%→31.8119%; cover 70.323%→71.1028%.

**Measured verdict (v19→v20)**: crown-macro bright-pink px 2179->1922 (-11.8% vs v19); hairline-macro bright-pink 249145->245479 (-1.5% vs v19; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 47.3%->46.6% of ROI, mean luma 0.4242->0.4204, dark hair/stubble 28.2%->29.3%); front-hairline/lower-part: chignon-lower 28.2%->27.9% (-1.0%), braid-lower 30.2%->27.9% (-7.6%); parting/crown-view: chignon-macro-part 24.6%->24.3% (-1.1%), braid-macro-part 23.7%->21.5% (-9.5%), chignon-crown 29.4%->28.4% (-3.1%); all 12 ROIs 345122->336054 (+2.6%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v20 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly..

These are objective pixel-class counts in fixed ROIs, not a perceptual score. The
**PRIMARY `pink_bright`** class is bright-pink/skin (R>0.48 & R−G>0.07 & G−B>0.045 &
B/R<0.80 & luma>0.40 & G/R<0.88); `skin_bright` is the broad sensitivity class;
`dark_hair` (luma<0.28) includes stubble/rootlets/wisps/escape strands. **Hairline/
parting: reduced, not fixed**; lower front hairline still pinkish; crown
reduced-not-fixed.

## Dark-stroke stability diagnostics (v19 → v20; the fix is retained)

Round-39 proved the thick dark zigzag at the parting was **NOT hair**: it was the skin
shader's iris branch + atlas sampling on mixed scalp/face UV-boundary triangles (plus
`shade_face` contact shading); with ALL ribbons+stubble hidden (`R39_HIDE=all`) the band
persisted on the bald body scalp. The task-216 fix (flat `eye_patch` vertex guard +
clamped `skin_texel` fallback in `female_material.wgsl`; contact absorption cap (contact cap 20/96) in
`hair_ribbons/density.rs` (old dense-contact loss ≤96 of 128 → old hair_visibility ≥0.25,
new floor 1−20/128 = **0.84375**) fixed it: decoded-JPEG primary dark<0.10 8,085→968
(−88.0%, round 39); round 40 968→1,035 (run 5→7); round 41 1,035→1,156 (run 7→6); round
42 1,156→1,075 (run 6→6); round 43 1,075→935 (run 6→6); then 935→844→841→686 (round 44–48),
686→770 (round 49), 770→770 (round 51, same frames); round 51 re-checks v19→v20
(before = v19 baseline; after = v20).

Primary ROI totals: <0.10 **908→1012** (+11.5% vs v19), <0.12 1924→2087, <0.20 9373→10064, mean luma 0.4225→0.4208; longest continuous dark run 6→6 px.

| key | primary | <0.10 v19→v20 | <0.12 v19→v20 | <0.20 v19→v20 | mean luma v19→v20 | longest continuous dark run px |
|---|---|---|---|---|---|---|
| chignon-macro-part | yes | 733→803 | 1412→1523 | 5245→5533 | 0.4221→0.4208 | 6→6 |
| braid-macro-part | yes | 131→155 | 361→394 | 2979→3270 | 0.4158→0.4136 | 2→2 |
| chignon-crown | yes | 44→54 | 151→170 | 1149→1261 | 0.4388→0.4372 | 4→4 |
| soft-waves-macro-part | no | 80→125 | 382→525 | 17414→19559 | 0.2841→0.2793 | 1→1 |
| wolf-cut-macro-part | no | 12→19 | 41→55 | 1964→2723 | 0.4247→0.4102 | 1→1 |
| curly-macro-part | no | 182→261 | 725→980 | 19381→21046 | 0.3175→0.3145 | 2→3 |

**Measured verdict (v19→v20)**: dark-stroke remains gone/stable after the task-252 wolf-cut/face brightening containment + saturation calibration shader change: v19->v20 primary-ROI dark<0.10 px 908->1012 (+11.5% vs v19; v19 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 9373->10064; mean luma 0.4225->0.4208.

A continuous black band/rope would produce long dark runs; short runs mean the remaining
dark<0.10 px are stubble/wisp/escape dashes. Escape strands can add dark pixels in the
parting ROI; the **no new black band** check is the run length, not only the count. The
dark zigzag remains gone; no −100% claim.

## Hairline macro views (`macro-hairline`, added round 41, kept in v20)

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

- `frames/<preset>-<view>.jpg` — **69 v20 frames** (50 base + 15 macro +
  2 crown macro + 2 hairline macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q91
  (macro/crown/hairline q83).
- `contact-sheet.jpg` — 10 presets x 5 base views; `macro-contact-sheet.jpg` — 5 macro
  presets x 3 macro views; `crown-contact-sheet.jpg` — 2 crown presets x `macro-crown`;
  `hairline-contact-sheet.jpg` — 2 hairline presets x `macro-hairline`.
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;
  `ab-sheet.jpg` retired in round 45 to keep evidence ≤40 MiB — flat vs v20 pairs remain in `ab-flat/` (back, closeup).
- `v19/<preset>-<view>.jpg` — 20 round-52 v19 flat frames (round-49 v16 frames, q91) plus 8
  v19 scalp/dark-stroke diagnostic frames plus **2 hairline-macro before-frames**; plus
  **`v19/frame_stats.json`** (v19 hair-mask counts/stats snapshot); `v19-v20-sheet.jpg`
  = round-52 v19 vs round-53 v20 pairs (JPEG-domain source-change; same q91/q83; post
  unchanged). **Escape composite before for 20 macro-braid/macro-end/detail keys** comes
  from the committed round-52 v19 frames (same q91/q83;
  decoded-JPEG numbers only; JPEGs not shipped): see `side_render_before_keys`.
- `dof/{depth,coc}-<key>.jpg` — 5 keys / 10 maps: chignon-macro-part, sleek-long-macro-crown, bubble-ponytail-macro-crown, chignon-macro-hairline, high-ponytail-macro-hairline.
- `reference-calibration.md` — v20 report: reference calibration + v19→v20 gap closure (8 boards, fixed manual hair-region ROIs, same-scale stats, gaps/ratios, group means, per-board/group closure tables, limits, what a real #8 match needs; NOT a calibrated match).
- `reference-boards/board-<style>.jpg` — 8 boards: 4 base style boards + 4 **macro reference**
  close-up boards; v20 render left, licensed Pexels photo right, credit captions +
  printed mismatch note. `references/` — 8 Pexels JPEGs + `CREDITS.md`.
- `metrics.json` — per-frame cameras/DOF/hair-mask stats, flat→v20 A/B, v19→v20
  source-change, `contrast_diagnostics` (52 frames; hair+composite luma percentiles/contrast, dark/bright shares, clipping, edge/HF, hist overlap), `reference_calibration` (v20 + v19→v20 gap closure), `escape_diagnostics` (39 macro/back/detail frames: coverage, hair &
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

- **flat → v20** over the 20 flat pairs: mean hair-mask luma shift **+0.29%**,
  edge ratio **1.071**, HF ratio **1.065** (grain + bloom + tone;
  no sharpening or added structure).
- **v19 → v20** (round-52 v19 JPEG evidence = round-49 v16 frames vs round-53 v20 on
  task-249 sources; **JPEG-domain source-change comparison, NOT a post A/B**, same q91/q83):
  hair mean-luma change **-1.99%**, hair edge ratio **0.944**, HF ratio
  **0.957**, hair mean abs diff 3.79/255 (range
  2.73–5.86); background mean abs diff
  0.50/255, background edge ratio 1.539, HF ratio
  1.358. Deltas include the task-231
  escape-strand layer; not evidence that v20 post is better. Background caveat: the v19
  defocused backdrop edge energy is tiny, so the background edge ratio is noisy
  (per-view up to ~3× on back views); absolute background edge energy stays tiny vs
  hair and background mean abs diff is only ~0.5/255 — no backdrop change, descriptive
  only.
- **DOF integrity**: 69/69 frames report 0 hair pixels blurred; 1482405
  pixels/frame blurred on average; 472982 far/near non-hair subject pixels;
  crown non-hair subject pixels blurred total 194149; macro-part
  non-hair subject blur range [22, 1367] px; v2 backdrop-layer proof (round 35):
  HF ratio 0.221, edge 0.979.

Hair-mask diagnostics over the 69 v20 frames (Rec.709, 0..1):

- mean luma 0.178–0.430 (aggregate 0.286)
- edge energy 0.0327–0.0788 (aggregate 0.0521)
- high-frequency energy 0.0249–0.0537 (aggregate 0.0363)
- 8x8 local contrast 0.0417–0.0852 (aggregate 0.0581)
- macro+crown+hairline frames (19): hair pixels mean 846445; mean luma 0.277; edge 0.0574; HF 0.0395
- crown macro (2): hair pixels mean 436375; mean luma 0.290; edge 0.0650

Reference whole-image statistics (face/background/model included, NOT directly comparable
to hair-mask render stats): mean luma 0.196–0.861; edge energy
0.0043–0.0142; high-frequency energy 0.0018–0.0085;
8x8 local contrast 0.0130–0.0269. Reference photographs are much softer
than the crisp ribbon renders; qualitative signal only. No perceptual metric or user study was run.

## Reference calibration (v20) — v19→v20 gap closure; NOT a calibrated match

Round 51 re-applies the **same `reference_calibration`** (same 8 boards, same fixed manual hair-region ROIs (not segmentation), same-scale stats, ratio-of-means) to the v20 frames and adds a **v19→v20 gap-closure** block: `prior_v19` stats/gaps per board, per-board `gap_closure`, top-level `gap_closure` (base/macro/all), the 32-bin luminance-histogram overlap (v19 vs reference → v20 vs reference), and the updated report **[`reference-calibration.md`](reference-calibration.md)** (v19 vs v20 vs references, per-board & group tables, gap closure, limits). **NOT a calibrated match; no perceptual score; gaps are descriptive only; #8 still NOT met.**

| group | boards | mean luma ref→v20 (gap) | contrast ref→v19→v20 (×) | dark<0.20 % ref→v19→v20 | bright>0.65 % ref→v19→v20 | edge × v19→v20 | HF × v19→v20 | luma overlap v19→v20 |
|---|---|---|---|---|---|---|---|---|
| base | 4 | 0.19164 → 0.26552 (+0.074) | 0.39885 → 0.69→0.67 | 62.11425 → -41.9→-40.6 pp | 2.50225 → -2.0→-2.1 pp | 2.20→2.14 | 2.53→2.47 | 0.38→0.38 |
| macro | 4 | 0.33289 → 0.24202 (-0.091) | 0.48126 → 0.55→0.55 | 47.25925 → -13.6→-11.8 pp | 17.32425 → -17.2→-17.3 pp | 2.61→2.58 | 3.26→3.22 | 0.34→0.35 |
| all | 8 | 0.26226 → 0.25377 (-0.008) | 0.44006 → 0.62→0.60 | 54.68675 → -27.8→-26.2 pp | 9.91325 → -9.6→-9.7 pp | 2.41→2.37 | 2.89→2.84 | 0.36→0.36 |

Per-board gap closure (v19→v20; ratio-of-means for contrast; gaps = render−reference):

| board | kind | contrast ratio v19→v20 | dark-share gap pp v19→v20 | bright-share gap pp v19→v20 | mean-luma gap v19→v20 | p05 gap v19→v20 | p95 gap v19→v20 | edge × v19→v20 | luma overlap v19→v20 |
|---|---|---|---|---|---|---|---|---|---|
| braid | base | 0.36→0.35 | -57.4→-56.8 | -0.0→-0.0 | +0.098→+0.097 | +0.128→+0.128 | -0.127→-0.130 | 2.42→2.38 | 0.28→0.28 |
| soft-waves | base | 0.48→0.43 | -3.9→-3.2 | -8.6→-9.0 | -0.095→-0.101 | +0.028→+0.026 | -0.275→-0.308 | 3.01→2.86 | 0.58→0.56 |
| curly | base | 0.62→0.59 | -40.6→-38.6 | -0.4→-0.5 | +0.067→+0.060 | +0.115→+0.109 | -0.049→-0.069 | 1.19→1.14 | 0.55→0.56 |
| chignon | base | 2.28→2.30 | -65.8→-63.7 | +1.2→+1.1 | +0.244→+0.240 | +0.140→+0.135 | +0.373→+0.372 | 4.64→4.66 | 0.10→0.11 |
| macro-braid | macro | 0.37→0.36 | -26.7→-25.2 | -4.3→-4.3 | +0.010→+0.007 | +0.051→+0.050 | -0.306→-0.312 | 1.54→1.49 | 0.50→0.51 |
| macro-curly | macro | 1.18→1.16 | -63.6→-61.0 | +0.0→+0.0 | +0.167→+0.161 | +0.123→+0.118 | +0.154→+0.145 | 2.74→2.70 | 0.17→0.18 |
| macro-part | macro | 0.77→0.78 | +15.1→+16.8 | -3.0→-3.0 | -0.107→-0.110 | +0.046→+0.041 | -0.080→-0.080 | 4.25→4.27 | 0.58→0.58 |
| macro-end | macro | 0.34→0.34 | +20.7→+22.1 | -61.7→-61.7 | -0.417→-0.421 | -0.161→-0.166 | -0.576→-0.585 | 2.15→2.10 | 0.13→0.12 |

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

**Objective first comparison for these 8 boards**: [`reference-calibration.md`](reference-calibration.md) (v19: fixed manual hair-region ROIs, same-scale stats, per-board gaps/ratios, group means; **NOT a calibrated match, no perceptual score, #8 still not met**).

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
1x depth pass active): flat identical = **True**, v20 studio identical =
**True** (after one warm-up pass). Deterministic post (fixed hash
grain; no RNG/time). The Python tests additionally re-run a small 480x270 subset
(braid+chignon; back, closeup + all 3 macro views) twice in separate processes and
compare every frame, flat A/B frame and depth/CoC diagnostic byte-for-byte.

## Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
target/release/examples/hair_lookdev --self-test
# full evidence run; escape composite before for the 20 macro-braid/macro-end/detail keys
# comes from the committed round-52 v19 frames (same q91/q83):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v19-extra python3 tools/render_hair_lookdev.py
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
  docs/hair-ribbons.md ffe25f47… — includes the round-36…46 addenda).
  The full 46-preset gallery rebuild is task-231's own evidence; this directory is the
  selected studio look-dev refresh. task-231 gallery minima/floors are recorded in
  `docs/hair-ribbons.md` and lookdev provenance.
- Evidence size: **39.82 MiB** (41,758,803 bytes; budget
  37–40 MiB, task-235 target <= ~40 MiB, prefer 38–39.5).
- Files are JPEG (base frames q91, macro/crown/hairline frames q83, sheets q92, reference
  boards q91, DOF diagnostics q90); `v19/` evidence is round-52 v19 q91 base/q83 macro, so the
  v19→v20 comparison uses the same quality settings. Frames are rendered evidence, not lossless masters.

## Honest history — rounds 37–50 claims retained


Round-49 history carried from corrected notes: 6-sub-fibre braid subtle (hair MAD 0.97/255, 4.1% px >8); flyaway restraint subtle (MAD 0.93/255, 1.49% px >8; displacement can reach ~1.38× amplitude); soft tip alpha works but recedes visible ends (−8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height); the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped v4→v5 frames **do not show the claimed reduction** and the dark core was **at least as dark/wide as v4** (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38); the **visual change is** subtle and long straight criss-cross strips **remain essentially unchanged** — superseded by the round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-216 (round 37): 5,600 clustered stubs; tangent-plane jitter **±0.55 mm/axis** primary / **±2.25 mm/axis** mates; crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; 2,157 scalp triangles. Layers: task-216 stubble (round 41), task-219 60 strips (round 42), task-222 long wisps (round 43), task-225 escape strands (round 44), task-228 soft area-light key + studio ambient (round 45), task-231 feathered fringe (round 46; `fringe_diagnostics`), task-234 flyaway taming + fine halo (round 47), task-237 coloured forward transmission + MS wrap (round 48), task-240 per-filament melanin/grey/ombre colour variation (round 49), task-243 first objective reference comparison (round 51; look-dev v19), task-246 bounded contrast/DR calibration (round 51; look-dev v20). No new post parameters, no new lights/material controls, no fake detail; no HDRI, shadow maps, GI or ray-traced lens.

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
- **Hairline/parting/crown**: essentially unchanged from v19 (identical/near-identical
  ROIs; escape strands sit at lengths/ends/silhouette; no regression); see scalp + wisp
  tables; the wisp proxy counts dark marks, not wisps; hair fringe/stubble/occlusion
  contribute.
- **DOF is an image-space depth-CoC approximation**: one extra 1x depth pass read back,
  linear depth → CoC → blend toward a Gaussian-blurred copy; no ray-traced lens bokeh,
  no aperture/cat-eye shape, no fake foreground occlusion; the renderer does not
  retain its MSAA depth. Hair is pinned sharp; in-focus face/eyes sharp; far
  background/far subject/near foreground defocused. Hair-only macros and `back`/`detail`
  blur only the clear-colour gradient; macro-part head/scalp essentially sharp (22–1,367 px);
  crown macro is head-included (far head rim/torso defocused); hairline macro is
  head-included front hairline/temple: backdrop defocused, face/forehead in focus (347–627 px).
- Bloom/halation are image-space approximations of light scatter, not measured lens
  flare/veiling glare; hair-weighted. No HDRI, area lights, shadow pass or material
  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–43.
- **Macro/crown/hairline views are honest close-ups, not a fix**: they expose the stubble
  dashes, baby-hair wisps, long-wisp strips, escape strands, strand striping, pale tips,
  fringe roots, the still-visible pink band of scalp with dashes over it, remaining
  crown patches (`macro-crown`), front-hairline/temple pink (`macro-hairline`), and
  mannequin skin. The pre-existing **dark crossing ribbon stroke** — actually a body
  skin UV/atlas + eye-branch artifact, not hair — is fixed by task-216 (v19→v20
  non-regression above); a faint tonal step at the bald scalp/hairline boundary remains.
  `macro-end` on chignon frames the tucked bun; `macro-braid` is a
  24 deg close lens (0.271–0.721 m), not a true 1:1 macro.
  The 8 reference boards are qualitative and mismatched; no perceptual metric/user study.
- Generated eyes/complexion path is active; pore/microheight/roughness data reaches
  the body shader (verified), but the head/skin still read as a synthetic mannequin.
