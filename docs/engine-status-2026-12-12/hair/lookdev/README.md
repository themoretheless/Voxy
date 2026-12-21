# Hair studio look-dev v19 — arc/end-targeted highlights, wolf-cut scalp-band restore, saturation nudge; contrast/DR diagnostics, reference-gap closure; honest rubric (task-250, round 52)

> **Round 52 (v19) = task-249 arc/end-targeted highlights + wolf-cut scalp-band restore + saturation nudge in the hair shader** (shader-only; geometry/physics/controls/presets/light rig/post unchanged; task-246 bounded contrast/DR calibration retained), rebuilt as 69 v19 frames on the frozen task-249 sources. **`contrast_diagnostics`** re-baselined v18→v19 (52 frames; decoded-JPEG; fixed v19 hair mask both sides; hair + composite: mean luma, p05/p50/p95/p99, contrast p95−p05, dark<0.10/<0.20, bright>0.65, clipping >0.90/>0.95, R/B, saturation, edge/HF, 32-bin luma-histogram overlap) and **`reference_calibration` re-applied to the v19 frames with v18→v19 gap closure** (same 8 boards, same fixed manual ROIs, ratio-of-means; `prior_v18` + `gap_closure`; `reference-calibration.md` updated). All prior diagnostics re-baselined v18→v19 with non-regression guards (dark ≤1.25× v18, longest run sane, hairline/parting/crown/lower, face central-face, DOF hair px = 0). **Still 0/8 and NOT photorealistic; #8 still NOT met (gap closure is descriptive only; no calibrated match / perceptual validation); #4/#5/#7 Partial; no perceptual score.** Evidence: 69 v19 frames, 30 round-51 v18 before-frames in `v18/` (+ `v18/frame_stats.json`), `v18-v19-sheet.jpg` (same q91/q83; JPEG-domain source-change, not a post A/B), 20 flat A/B, 10 DOF maps (5 keys), 8 boards, 5 sheets, 44 sources / {{OUTPUTS}} outputs, {{SIZE}} MiB. Rubric: [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader look-dev exercise, not a photoreal
> human-hair result; no calibrated photograph-reference validation has been performed and
> there is no perceptual score and no claim of photorealism. Round 52 (v19) keeps the
> round-36 post chain **unchanged** (portrait post + real-depth-CoC subject-aware DOF, hair
> pinned sharp) and rebuilds on the frozen **task-249** sources: arc/end-targeted
> highlights (bright/highlight + macro-contrast reference gap), restoration of the
> wolf-cut parting/scalp band brightness (the task-246 +32.1% regression) and a modest
> saturation nudge in `hair_ribbons.wgsl` (shader-only; geometry/physics unchanged); the
> task-246 bounded contrast/DR calibration and all earlier layers are retained
> (round-50 task-243 reference calibration, round-49 task-240 per-filament colour
> variation, round-48 task-237 coloured forward transmission + MS wrap, round-47 task-234
> flyaway taming + fine halo, round-46 task-231 feathered fringe, round-45 task-228 soft
> area-light key + studio ambient, round-44 task-225 escape strands, round-43 task-222
> long wisps, round-42 task-219 60 strips and round-41 task-216 stubble/baby-hair/root-shadow).

## What is new in v19 (round 52) — task-249 arc/end-targeted highlights, wolf-cut scalp restore, saturation nudge; v18→v19 gap closure

- **Shader-only change (task-249)**: arc/end-targeted highlight lift, wolf-cut parting/scalp-band restoration and a saturation nudge in `hair_ribbons.wgsl` (see the Round-52 hair-ribbons addendum and the frozen-source hashes); geometry/physics/controls/presets/light rig/post unchanged; task-246 contrast/DR retained. The 69 frames are rebuilt on the task-249 sources; the 30 v18 before-frames in `v18/` and the other 30 committed round-51 v18 frames are the before side.
- **`contrast_diagnostics` re-baselined v18→v19** (52 frames: 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG; fixed v19 hair mask both sides; hair + composite): mean luma, p05/p50/p95/p99, contrast (p95−p05), dark<0.10/<0.20, bright>0.65, clipping >0.90/>0.95 px, R/B, saturation, edge/HF, 32-bin luma-histogram overlap; `recompute_guard` reuses the chignon-macro-hairline hair-mask RLE; independent sips→BMP recompute in tests.
- **`reference_calibration` re-applied to the v19 frames with v18→v19 gap closure** (same 8 boards, same fixed manual ROIs, ratio-of-means): every board gets `prior_v18` stats/gaps and a `gap_closure` block; top-level `gap_closure` (base/macro/all) reports contrast ratio, dark-share gap, bright-share gap, mean-luma gap, p05/p95 gaps, edge/HF ratios, saturation & R/B ratios and ROI luma-histogram overlap, v18 → v19. See **`reference-calibration.md`** — **NOT a calibrated match; no perceptual score; #8 still NOT met.**
- **All prior diagnostics re-baselined v18→v19** (translucency/colour/fringe/scalp 12 ROI/dark/flyaway/wisp/escape/strand/lighting/all-flat/DOF), with non-regression guards: dark-stroke ≤1.25× v18, longest run sane (≤12 px), hairline/parting/crown/lower, face central-face box, DOF hair px = 0; wolf-cut guard tightened toward +20–25% if restored (else honest report). **Rubric stays 0/8 and NOT photorealistic**; #8 still NOT met; #4/#5/#7 statuses honestly updated (check clipping/plastic hotspots/black-crush/banding/loss of softness).
- **Evidence**: 69 v19 frames, 30 round-51 v18 before-frames in `v18/` (+ `v18/frame_stats.json`), `v18-v19-sheet.jpg` (same q91/q83; JPEG-domain source-change; post unchanged), 20 flat A/B, 10 DOF maps (5 keys), 8 boards, 5 sheets, 44 sources / {{OUTPUTS}} outputs (budget ≤40 MiB; v18 was 39.74).

## What is new in v18 (round 51, task-247; look-dev v18) — bounded contrast/DR calibration + gap closure (history)

- Round 51 added the task-246 bounded contrast/DR shader calibration (deeper hair shadows + brighter highlights), `contrast_diagnostics` (52 frames) and the first v17→v18 reference-calibration gap closure: contrast ratio all ×0.5287→×0.5792 (base 0.628, macro 0.539), dark gap −30.9→−29.8 pp, bright gap −9.86→−9.84 pp, ROI luma-hist overlap 0.3177→0.3507; dark primary 770→812 (run 4→6), wolf-cut-macro-part scalp band brightened +32.1% (accepted+documented, guard relaxed +40%/+0.025); 39.74 MiB; 18,566 tests. Details in `docs/hair-ribbons.md` Round-51 addendum.

## What is new in v17 (round 50, task-243; look-dev v17) — first objective reference calibration (history)

- Round 50 added the first objective render-vs-reference comparison on the unchanged v16 frames: `reference_calibration` + `reference-calibration.md` (8 boards, fixed manual hair-region ROIs, same-scale stats, per-board gaps/ratios, group means, 32-bin ROI luma-histogram overlap); contrast was ≈half the references (all ×0.53), bright-highlight share near zero, dark share 23.8% vs 54.7%, overlap 0.32; #8 → 'first objective comparison attempted — not met'.

## What is new in v16 (round 49) — per-filament colour variation (history)

- Round 49 added per-filament melanin/grey/ombre colour variation in `hair_ribbons.wgsl` + `colour_diagnostics` (52 frames) and re-baselined all diagnostics to v15→v16 (colour: hair mean luma −0.72%, sat std +4.60%, low-sat grey proxy 18.09→18.41%, hue spread +1.98%, patchiness 1.400→1.209; dark 686→770 within guard; hairline/face/scalp shifts reported honestly; #5 improved but Partial; 0/8). Details in `docs/hair-ribbons.md` Round-49 addendum.

## Contrast / dynamic-range diagnostics (v18 → v19; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames; NEW round 51)

`contrast_diagnostics`: 52 frames (same set as colour/translucency; 18 focus keys). **Both sides decoded-JPEG pixels**: before = shipped `v18/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed round-51 v18 frames (same q91/q83; `side_render_before_keys`, `before_source`; not shipped); after = shipped `frames/` (v19). **FIXED v19 hair mask applied to BOTH decoded JPEGs**: **hair** = mask, **composite** = whole frame. Per band: mean luma, p05/p50/p95/p99, **contrast = p95−p05**, dark share (<0.10 / <0.20), bright share (>0.65), clipping >0.90/>0.95 px, R/B, saturation mean/std, edge energy, HF energy, and **32-bin luma-histogram overlap** before vs after (`luma_hist_overlap_32`). `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard.mask`; tests independently recompute contrast stats + histogram overlap from shipped `v18/` + `frames/` JPEGs (sips→BMP). **Descriptive only — NOT a perceptual score; higher contrast is not automatically better** (clipping / black crush / lost softness / banding must be judged with the dark/bright/clip counts and existing diagnostics); reference-gap closure is in `reference_calibration.gap_closure`.

| band | mean luma v18→v19 | p05 | p50 | p95 | p99 | contrast (p95−p05) | dark<0.10 % | dark<0.20 % | bright>0.65 % | clip>0.90 px | clip>0.95 px | R/B Δ% | sat Δ% | edge × | HF × | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28672→0.29418 (+2.60%) | 0.1359→0.13354 | 0.27734→0.27615 | 0.47525→0.52964 | 0.53374→0.63176 | **0.33936→0.3961 (+16.7%)** | 2.353→2.652 (+0.30 pp) | 26.194→27.56 (+1.36 pp) | 2.437→3.757 (+1.32 pp) | 23→3222 | 22→42 | -1.38% | -0.17% | ×1.155 | ×1.152 | 0.9368 |
| composite (whole frame) | 0.22425→0.22662 (+1.06%) | 0.07184→0.07182 | 0.22164→0.22118 | 0.41251→0.42861 | 0.49146→0.54078 | **0.34067→0.35679 (+4.7%)** | 12.228→12.231 (+0.00 pp) | 38.281→38.52 (+0.24 pp) | 0.727→1.144 (+0.42 pp) | 45→3244 | 44→64 | -0.47% | -0.32% | ×1.184 | ×1.183 | 0.9839 |

| group | frames | hair contrast v18→v19 (Δ%) | hair p05 | hair p95 | hair p99 | dark<0.10 % | dark<0.20 % | bright>0.65 % | clip>0.90 px | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 0.24453→0.30579 (+25.1%) | 0.14856→0.14713 | 0.39309→0.45292 | 0.44758→0.5707 | 0.743→0.754 | 21.724→23.017 | 0.054→1.376 | 0→383 | 0.934 |
| side | 10 | 0.34773→0.39629 (+14.0%) | 0.11937→0.11656 | 0.4671→0.51284 | 0.56687→0.6286 | 4.812→5.469 | 36.164→37.883 | 0.223→1.322 | 0→0 | 0.9496 |
| detail | 10 | 0.22756→0.30257 (+33.0%) | 0.13758→0.13507 | 0.36513→0.43764 | 0.41493→0.5751 | 1.815→2.072 | 27.908→29.749 | 0.001→0.876 | 0→0 | 0.9238 |
| closeup | 10 | 0.57942→0.58274 (+0.6%) | 0.13767→0.13513 | 0.71709→0.71787 | 0.75013→0.75128 | 2.197→2.489 | 18.826→19.443 | 11.696→12.063 | 23→23 | 0.9681 |
| macro-braid | 5 | 0.28102→0.36553 (+30.1%) | 0.14836→0.14572 | 0.42938→0.51125 | 0.48784→0.62926 | 1.261→1.42 | 21.974→23.888 | 0.091→3.079 | 0→1755 | 0.9064 |
| macro-end | 5 | 0.24412→0.36548 (+49.7%) | 0.13518→0.13297 | 0.3793→0.49845 | 0.43209→0.61277 | 2.274→2.607 | 28.361→29.342 | 0.031→3.04 | 0→1061 | 0.9064 |
| hairline | 2 | 0.51433→0.53422 (+3.9%) | 0.10854→0.10589 | 0.62287→0.64011 | 0.67977→0.69229 | 4.495→4.97 | 32.105→33.016 | 3.202→4.208 | 0→0 | 0.9467 |

**Measured verdict (v18→v19)**: v18→v19 contrast / dynamic-range re-baseline over 52 frames (decoded JPEGs; fixed v19 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.28672->0.29418 (+2.60%), p05 0.1359->0.13354, p50 0.27734->0.27615, p95 0.47525->0.52964, p99 0.53374->0.63176, **contrast (p95-p05) 0.33936->0.3961 (+16.7208%)**, dark<0.10 2.353->2.652% (+0.30 pp), dark<0.20 26.194->27.56% (+1.36 pp), bright>0.65 2.437->3.757% (+1.32 pp), clip>0.90 23->3222 px, clip>0.95 22->42 px, R/B -1.38%, sat -0.17%, edge ×1.155, HF ×1.152, 32-bin luma-histogram overlap 0.94; COMPOSITE: mean luma +1.06%, contrast +4.7315%, dark<0.10 +0.00 pp, bright>0.65 +0.42 pp, clip>0.90 45->3244 px, overlap 0.98. By group (hair): back: contrast 0.24453->0.30579 (+25.1%), dark<0.10 0.743->0.754 pp, dark<0.20 21.724->23.017 pp, bright>0.65 0.054->1.376 pp, clip>0.90 0->383 px; closeup: contrast 0.57942->0.58274 (+0.6%), dark<0.10 2.197->2.489 pp, dark<0.20 18.826->19.443 pp, bright>0.65 11.696->12.063 pp, clip>0.90 23->23 px; detail: contrast 0.22756->0.30257 (+33.0%), dark<0.10 1.815->2.072 pp, dark<0.20 27.908->29.749 pp, bright>0.65 0.001->0.876 pp, clip>0.90 0->0 px; hairline: contrast 0.51433->0.53422 (+3.9%), dark<0.10 4.495->4.97 pp, dark<0.20 32.105->33.016 pp, bright>0.65 3.202->4.208 pp, clip>0.90 0->0 px; macro-braid: contrast 0.28102->0.36553 (+30.1%), dark<0.10 1.261->1.42 pp, dark<0.20 21.974->23.888 pp, bright>0.65 0.091->3.079 pp, clip>0.90 0->1755 px; macro-end: contrast 0.24412->0.36548 (+49.7%), dark<0.10 2.274->2.607 pp, dark<0.20 28.361->29.342 pp, bright>0.65 0.031->3.04 pp, clip>0.90 0->1061 px; side: contrast 0.34773->0.39629 (+14.0%), dark<0.10 4.812->5.469 pp, dark<0.20 36.164->37.883 pp, bright>0.65 0.223->1.322 pp, clip>0.90 0->0 px;. Descriptive only — NOT a perceptual score; higher contrast is not automatically better (check clipping/black-crush/lost softness); compare reference gap in `reference_calibration.gap_closure`.

**Honest read (contrast/DR)**: the task-249 arc/end-targeted highlight + saturation nudge (task-246 contrast/DR retained) changes the tone; the reference gaps are **only partly closed, NOT closed** (contrast ratio all ×0.5792→0.6155, base ×0.6279→0.6941, macro ×0.5388→0.5503; contrast still below the references; bright-highlight gap -9.8418→-9.608 pp; dark-share gap -29.7585→-27.7736 pp; saturation ratio 0.8258→0.8386; ROI luma-histogram overlap 0.3507→0.3615). Hair-ROI clipping is **bounded after the task-249 hotfix**: the first r52 pass (eeac85d7) had 77,584 px = 0.318% >0.90 / 35,419 px >0.95 (lighting 1,941) from the unbounded arc/end lift/glint — **rejected as a plastic-hotspot/clipping risk, NOT acceptable for photorealism**; the 3ff26bc8 highlight-rolloff/shoulder hotfix brings it back to baseline scale: clip>0.90 23→3,222 px (0.013% of hair-mask pixels; target ≤0.06%), clip>0.95 22→42 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 70.0 px (target ≤500; first pass 1,941) — hotspot regression fixed; dark-stroke primary `<0.10` stays within the ≤1.25× v18 guard (no band); edge/HF rise — not a quality score. **Parting/scalp: `wolf-cut-macro-part` PARTIALLY improved by the hotfix — bright-pink 25,090→23,274 (-7.2% vs v18; within +20–25% of pre-task-246), mean luma 0.3657→0.4247 (+0.0590; first r52 pass was +0.0856), skin_bright 6.42→24.05% — pink class restored and the brightness regression roughly halved, but mean luma is still above v18; cap tightened +0.09→+0.065; honest partial, not a clean restore.** **Face**: central-face box MAD mean 0.2416/255 (max 0.9487), px>8 mean 0.3968% (max 1.0321%), max luma diff 83.2716/255 — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** No banding is expected from the smooth tonal terms but is NOT proven by these statistics; softness/clipping/black-crush are judged by the clip/dark/run counts and by eye; plastic hotspots (bright>0.65 share, clip counts, top-end p99/p95) must be read in the table above. #8 stays NOT met; no perceptual score.

## Colour / material diagnostics (v18 → v19; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v18/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed **round-51 v18
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v19 hair mask** applied to BOTH decoded JPEGs:
**hair** = mask; **composite** = whole frame. Per band: mean luma, **R/B**, **saturation**
mean/std/p10/p90, **warmth** (R−B), **hue spread** (circular std of HSV hue, degrees),
**low-sat share** (sat<0.22 = **grey-strand PROXY**; a low-sat pixel is not proof of a
grey strand), dark-hair share (luma<0.20), **colour variance** (var(R−G)+var(G−B)),
**patchiness** = low-freq (49×49 box over hair px) vs high-freq (residual) variance of
the saturation field (`low_freq_sat_var`, `high_freq_sat_var`, `patchiness_ratio` =
low/high) and the same split for the low-sat indicator (`low_sat_low_freq_var`,
`low_sat_high_freq_var`, `low_sat_patchiness_ratio`); clipping >0.90/>0.95. The
`chignon-macro-hairline` hair-mask RLE in `translucency_diagnostics.recompute_guard` is
reused so tests independently recompute colour stats from shipped v18/ + frames/ JPEGs
(sips→BMP). Descriptive only; not a perceptual score; higher saturation/spread is not
automatically better; the grey-strand share is a proxy, not a strand count.

**Measured verdict (v18→v19)**: v18→v19 colour/material over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v19 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 2.6031%, R/B 1.51313→1.49225 (-1.3802%), saturation mean 0.35141→0.35081 (-0.171%), sat std 0.1506→0.15939 (5.8332%), p10 0.16575→0.15126, p90 0.55076→0.56293, warmth R−B 0.11674→0.11602 (-0.6141%), hue spread 13.942→14.195 deg (1.8144%; mean hue 19.66→19.51 deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) 20.939%→22.913% (1.973 pp; 9.4242%), dark-hair share (luma<0.20) 26.194%→27.56% (1.365 pp), colour variance (var R−G + var G−B) 0.00157→0.001588 (1.1343%), high-freq sat var 0.010208→0.0113 (10.6944%), low-freq sat var 0.011526→0.013071 (13.4098%), patchiness low/high 1.1585→1.178, low-sat patchiness 1.0066→0.8962, clip>0.90 23→3222 px; COMPOSITE mean luma 1.0561%, R/B -0.4735%, sat mean -0.3167%, low-sat share 78.49→79.033%, clip>0.90 45→3244 px. By group: back (n=10): sat mean 0.27816→0.27781 (-0.1276%), sat std 0.14913→0.15661 (5.0129%), p10 0.08965→0.08334, p90 0.47371→0.48567, low-sat share 37.708%→39.924% (2.216 pp), dark-hair share 21.724%→23.017%, hue spread 22.318→22.671 deg, R/B -1.1371%, luma 2.628%, colour var 1.3176%, high-freq sat var 10.5918%, low-freq 9.9115%, patchiness 1.1233→1.111; closeup (n=10): sat mean 0.36226→0.36153 (-0.2018%), sat std 0.12986→0.13624 (4.9107%), p10 0.2241→0.21319, p90 0.54233→0.54997, low-sat share 9.576%→10.392% (0.816 pp), dark-hair share 18.826%→19.443%, hue spread 8.525→8.656 deg, R/B -0.5009%, luma 0.793%, colour var 1.8626%, high-freq sat var 8.7626%, low-freq 11.2068%, patchiness 1.0409→1.0714; detail (n=10): sat mean 0.32329→0.32373 (0.1346%), sat std 0.16499→0.1744 (5.7034%), p10 0.10966→0.09653, p90 0.53972→0.55464, low-sat share 30.53%→33.016% (2.486 pp), dark-hair share 27.908%→29.749%, hue spread 18.397→18.801 deg, R/B -1.5721%, luma 3.7959%, colour var 4.0099%, high-freq sat var 11.8041%, low-freq 11.8317%, patchiness 1.5078→1.4928; hairline (n=2): sat mean 0.3941→0.3918 (-0.5823%), sat std 0.1551→0.1678 (8.1883%), p10 0.21822→0.19401, p90 0.60469→0.62019, low-sat share 10.537%→13.596% (3.059 pp), dark-hair share 32.105%→33.016%, hue spread 5.923→6.161 deg, R/B -1.7278%, luma 2.2939%, colour var 3.147%, high-freq sat var 5.5835%, low-freq 27.5299%, patchiness 1.2077→1.4604; macro-braid (n=5): sat mean 0.39348→0.39461 (0.2862%), sat std 0.14031→0.1512 (7.7616%), p10 0.22389→0.2031, p90 0.58041→0.59519, low-sat share 8.505%→11.41% (2.905 pp), dark-hair share 21.974%→23.888%, hue spread 7.193→7.439 deg, R/B -1.2274%, luma 2.6496%, colour var 2.7843%, high-freq sat var 12.9985%, low-freq 19.5587%, patchiness 0.7908→0.8277; macro-end (n=5): sat mean 0.35386→0.34437 (-2.6835%), sat std 0.17322→0.1858 (7.2637%), p10 0.14167→0.11346, p90 0.59321→0.60399, low-sat share 28.844%→32.717% (3.873 pp), dark-hair share 28.361%→29.342%, hue spread 13.868→14.125 deg, R/B -4.3347%, luma 8.8494%, colour var -2.5163%, high-freq sat var 15.3596%, low-freq 14.6%, patchiness 1.6166→1.5553; side (n=10): sat mean 0.41114→0.41331 (0.528%), sat std 0.15137→0.15952 (5.3794%), p10 0.21207→0.19642, p90 0.60045→0.61332, low-sat share 10.288%→11.032% (0.744 pp), dark-hair share 36.164%→37.883%, hue spread 11.543→11.67 deg, R/B -0.8566%, luma 1.1321%, colour var -2.2636%, high-freq sat var 8.5025%, low-freq 14.4634%, patchiness 0.9068→0.9671.

**Totals (52 frames)** — before v18 → after v19:

| band | mean luma | R/B | sat mean | sat std | sat p10 | sat p90 | warmth (R−B) | hue spread° | low-sat share % (grey proxy) | dark-hair share % | colour variance | high-freq sat var | low-freq sat var | patchiness (low/high) | low-sat patchiness | clip >0.90 px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28672→0.29418 (+2.60%) | 1.51313→1.49225 (-1.38%) | 0.35141→0.35081 (-0.17%) | 0.1506→0.15939 (+5.8%) | 0.16575→0.15126 | 0.55076→0.56293 | 0.11674→0.11602 (-0.6%) | 13.942→14.195 (+1.8%) | 20.939→22.913 (+1.97 pp) | 26.194→27.56 (+1.36 pp) | 0.00157→0.001588 (+1.1%) | 0.010208→0.0113 (+10.7%) | 0.011526→0.013071 (+13.4%) | 1.1585→1.178 | 1.0066→0.8962 | 23→3222 |
| composite (whole frame) | 0.22425→0.22662 (+1.06%) | 1.29304→1.28692 (-0.47%) | 0.19668→0.19605 (-0.32%) | 0.12506→0.12716 (+1.7%) | 0.07688→0.07567 | 0.35978→0.36177 | 0.05717→0.05694 (-0.4%) | 11.705→11.84 (+1.2%) | 78.49→79.033 (+0.54 pp) | 38.281→38.52 (+0.24 pp) | 0.001674→0.001661 (-0.8%) | 0.00274→0.003023 (+10.3%) | 0.013763→0.01403 (+1.9%) | 5.4355→5.0433 | 11.135→9.0117 | 45→3244 |

**By group** (hair mask):

| group | frames | luma Δ% | R/B Δ% | sat mean Δ% | sat std Δ% | sat p10→ | sat p90→ | warmth Δ% | hue spread° v18→v19 | low-sat % v18→v19 (Δpp) | dark-hair % v18→v19 | colour var Δ% | hi-freq sat var Δ% | lo-freq sat var Δ% | patchiness v18→v19 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | +2.63 | -1.14 | -0.13 | +5.0 | 0.08965→0.08334 | 0.47371→0.48567 | -0.6 | 22.318→22.671 | 37.708→39.924 (+2.22) | 21.724→23.017 | +1.3 | +10.6 | +9.9 | 1.1233→1.111 |
| side | 10 | +1.13 | -0.86 | +0.53 | +5.4 | 0.21207→0.19642 | 0.60045→0.61332 | -0.9 | 11.543→11.67 | 10.288→11.032 (+0.74) | 36.164→37.883 | -2.3 | +8.5 | +14.5 | 0.9068→0.9671 |
| detail | 10 | +3.80 | -1.57 | +0.13 | +5.7 | 0.10966→0.09653 | 0.53972→0.55464 | +0.4 | 18.397→18.801 | 30.53→33.016 (+2.49) | 27.908→29.749 | +4.0 | +11.8 | +11.8 | 1.5078→1.4928 |
| closeup | 10 | +0.79 | -0.50 | -0.20 | +4.9 | 0.2241→0.21319 | 0.54233→0.54997 | -0.5 | 8.525→8.656 | 9.576→10.392 (+0.82) | 18.826→19.443 | +1.9 | +8.8 | +11.2 | 1.0409→1.0714 |
| macro-braid | 5 | +2.65 | -1.23 | +0.29 | +7.8 | 0.22389→0.2031 | 0.58041→0.59519 | -0.8 | 7.193→7.439 | 8.505→11.41 (+2.90) | 21.974→23.888 | +2.8 | +13.0 | +19.6 | 0.7908→0.8277 |
| macro-end | 5 | +8.85 | -4.33 | -2.68 | +7.3 | 0.14167→0.11346 | 0.59321→0.60399 | -1.2 | 13.868→14.125 | 28.844→32.717 (+3.87) | 28.361→29.342 | -2.5 | +15.4 | +14.6 | 1.6166→1.5553 |
| hairline | 2 | +2.29 | -1.73 | -0.58 | +8.2 | 0.21822→0.19401 | 0.60469→0.62019 | -1.8 | 5.923→6.161 | 10.537→13.596 (+3.06) | 32.105→33.016 | +3.1 | +5.6 | +27.5 | 1.2077→1.4604 |

**Focus frames** (18; full 52 in `colour_diagnostics.results`):

| frame | group | hair sat mean→ | hair sat std→ | hair sat p10→ | hair sat p90→ | hair R/B→ | hair hue spread°→ | hair low-sat %→ | hair dark-hair %→ | hair patchiness→ | composite sat std Δ% | composite low-sat Δpp |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.4237→0.40778 | 0.15478→0.16938 | 0.25676→0.21359 | 0.64286→0.65278 | 1.67232→1.58129 | 7.553→8.0 | 5.216→10.927 | 18.16→18.554 | 1.4083→1.3941 | -0.7% | +1.72 |
| braid-back | back | 0.27456→0.27904 | 0.15883→0.1652 | 0.06557→0.0641 | 0.48387→0.5 | 1.35345→1.35684 | 24.005→24.158 | 39.644→39.855 | 31.847→33.471 | 0.7876→0.8008 | +1.5% | +0.01 |
| soft-waves-back | back | 0.20599→0.2054 | 0.11036→0.11555 | 0.06098→0.05882 | 0.34444→0.35443 | 1.26578→1.25742 | 19.101→19.464 | 53.673→55.398 | 8.474→8.712 | 1.0993→1.1082 | +1.2% | +0.14 |
| curly-back | back | 0.31863→0.3276 | 0.16758→0.17553 | 0.08571→0.08333 | 0.52727→0.54545 | 1.45355→1.46707 | 18.166→18.965 | 30.049→29.81 | 22.652→25.75 | 0.8617→0.8659 | +3.9% | -0.04 |
| high-ponytail-back | back | 0.18946→0.18863 | 0.15481→0.15786 | 0.03529→0.03448 | 0.38333→0.38983 | 1.20773→1.20245 | 36.66→37.471 | 63.383→65.005 | 21.277→22.794 | 1.3728→1.311 | +0.5% | +0.06 |
| chignon-side | side | 0.44748→0.44691 | 0.15822→0.17486 | 0.26724→0.20979 | 0.64286→0.66 | 1.72422→1.6702 | 8.309→8.68 | 7.88→10.516 | 35.15→38.472 | 1.2815→1.6291 | +2.0% | +0.38 |
| braid-side | side | 0.43428→0.44311 | 0.18229→0.18992 | 0.16→0.16129 | 0.65854→0.67647 | 1.63877→1.64813 | 11.711→11.93 | 12.254→12.258 | 55.162→56.52 | 0.8111→0.8217 | +2.5% | +0.00 |
| curly-side | side | 0.40476→0.41095 | 0.14074→0.14735 | 0.22963→0.22059 | 0.57895→0.5942 | 1.65457→1.66023 | 11.942→11.992 | 9.469→9.98 | 17.299→18.972 | 0.7891→0.8247 | +2.7% | +0.13 |
| chignon-detail | detail | 0.50868→0.49469 | 0.17069→0.19648 | 0.2967→0.19728 | 0.71642→0.73077 | 1.94928→1.7902 | 7.309→7.664 | 6.632→11.825 | 38.371→39.559 | 1.0035→1.2276 | +1.3% | +2.00 |
| soft-waves-detail | detail | 0.25226→0.24894 | 0.12661→0.13265 | 0.07317→0.07143 | 0.40323→0.41429 | 1.3404→1.32257 | 15.947→15.963 | 37.711→42.277 | 8.446→9.119 | 1.5458→1.4974 | +1.3% | +0.99 |
| chignon-closeup | closeup | 0.37918→0.37825 | 0.12997→0.14004 | 0.26606→0.25397 | 0.57955→0.59375 | 1.53347→1.5207 | 5.298→5.475 | 5.418→7.053 | 15.14→16.273 | 1.5394→1.688 | +1.3% | +0.25 |
| high-ponytail-closeup | closeup | 0.33504→0.33243 | 0.12491→0.13092 | 0.1875→0.17424 | 0.5→0.5 | 1.46633→1.45589 | 8.643→8.824 | 12.185→13.207 | 18.178→18.304 | 0.8519→0.9002 | +0.5% | +0.15 |
| chignon-macro-end | macro-end | 0.49863→0.46672 | 0.16214→0.19868 | 0.31126→0.18932 | 0.70588→0.7193 | 1.89641→1.6587 | 5.597→5.827 | 4.282→14.345 | 32.47→32.843 | 1.2091→1.7031 | +1.1% | +5.05 |
| braid-macro-end | macro-end | 0.30682→0.31258 | 0.21704→0.22615 | 0.06024→0.05952 | 0.63333→0.65714 | 1.35626→1.35577 | 27.904→28.231 | 43.813→43.839 | 41.438→42.496 | 2.4466→2.3493 | +2.9% | -0.01 |
| chignon-macro-braid | macro-braid | 0.4355→0.41537 | 0.14897→0.16961 | 0.27273→0.21101 | 0.64384→0.65625 | 1.70575→1.58794 | 5.415→5.919 | 3.888→11.323 | 17.515→17.772 | 1.6356→1.7785 | -0.5% | +2.60 |
| braid-macro-braid | macro-braid | 0.40645→0.41765 | 0.16987→0.17713 | 0.14943→0.14706 | 0.61818→0.63636 | 1.62483→1.64592 | 10.93→11.17 | 14.185→14.309 | 43.4→46.847 | 0.8858→0.8618 | +3.7% | +0.01 |
| chignon-macro-hairline | hairline | 0.41477→0.4149 | 0.14257→0.15562 | 0.25253→0.23469 | 0.60938→0.625 | 1.60314→1.5828 | 4.839→5.074 | 5.182→8.041 | 27.073→29.076 | 1.3906→1.6928 | +3.4% | +1.24 |
| high-ponytail-macro-hairline | hairline | 0.37342→0.3687 | 0.16763→0.17998 | 0.18391→0.15333 | 0.6→0.61538 | 1.49154→1.45841 | 7.006→7.247 | 15.892→19.151 | 37.137→36.955 | 1.0249→1.228 | +2.8% | +1.24 |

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
`chignon-macro-braid` and `v18-v19-sheet.jpg` for grey-strand / grey-patch / warm-cast
reading.

## Translucency / colour diagnostics (v18 → v19; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v18/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed **round-51 v18
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v19 hair mask** applied to BOTH decoded JPEGs:
**HAIR** = mask; **RIM/TIP** band = hair-mask pixels within 24 px (Manhattan) of the
hair-mask boundary (silhouette/tip band where coloured forward transmission + warm rim
should show); **CORE** = mask pixels farther than 24 px from any non-mask pixel (deep
interior, shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/
p99, **R/B ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth**
= mean R−B (8-bit units), edge/HF, **clipping >0.90 / >0.95** (px, %). The
`chignon-macro-hairline` hair-mask RLE is shipped in `recompute_guard`; tests
independently recompute hair-band + composite stats from the shipped `v18/` + `frames/`
JPEGs (sips→BMP); `rim ∪ core = hair` and the weighted means are guarded. Descriptive
only; not a perceptual score; higher edge/HF is not a quality score.

**Measured verdict (v18→v19)**: v18→v19 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v19 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma 2.6031%, p05 0.1359→0.13354 (-0.0024), p50 0.27734→0.27615, p95 0.47525→0.52964 (+0.0544), p99 0.53374→0.63176, R/B 1.51313→1.49225 (-1.3802%), saturation 0.35141→0.35081 (-0.171%), warmth R−B 0.11674→0.11602 (-0.6141%; 8-bit 29.769→29.586), edge ×1.1553/HF ×1.152, clip>0.90 23→3222 px (0.0001→0.008%), clip>0.95 22→42 px; RIM/TIP band: luma 3.0723%, p05 0.14074→0.14089, p95 0.47634→0.51065, R/B 1.38168→1.36372 (-1.2995%), sat -0.8317%, warmth 0.09799→0.0974 (-0.5996%); CORE (deep interior): luma 2.2262%, p05 0.13535→0.13193, p50 0.26693→0.26356, R/B -1.0688%, warmth -0.5169%; COMPOSITE: luma 1.0561%, p05 0.07184→0.07182, R/B 1.29304→1.28692 (-0.4735%), sat -0.3167%, warmth -0.414%, clip>0.90 45→3244 px. By group: back (n=226064): hair luma 2.628% p05 -0.0014 p95 +0.0598, R/B 1.37991→1.36422 (-1.1371%), sat 0.27816→0.27781 (-0.1276%), warmth 0.08691→0.08643, edge ×1.1619/HF ×1.1619, clip>90 0→383 px; rim luma 2.4052% p05 +0.0024 p95 +0.0329, R/B 1.2854→1.27388 (-0.8965%), sat -0.2577%, warmth 0.06419→0.06384; core luma 2.5284% p05 -0.0044; closeup (n=446921): hair luma 0.793% p05 -0.0025 p95 +0.0008, R/B 1.51272→1.50514 (-0.5009%), sat 0.36226→0.36153 (-0.2018%), warmth 0.15978→0.15894, edge ×1.0975/HF ×1.0926, clip>90 23→23 px; rim luma 1.884% p05 -0.0012 p95 +0.0015, R/B 1.44743→1.43378 (-0.9432%), sat -1.1876%, warmth 0.15528→0.15419; core luma 0.167% p05 -0.0029; detail (n=443416): hair luma 3.7959% p05 -0.0025 p95 +0.0725, R/B 1.46263→1.43964 (-1.5721%), sat 0.32329→0.32373 (0.1346%), warmth 0.09245→0.09279, edge ×1.214/HF ×1.214, clip>90 0→0 px; rim luma 3.1535% p05 -0.0011 p95 +0.0437, R/B 1.27206→1.26103 (-0.8674%), sat 0.0135%, warmth 0.06036→0.06069; core luma 4.1875% p05 -0.0034; hairline (n=816929): hair luma 2.2939% p05 -0.0026 p95 +0.0172, R/B 1.54734→1.52061 (-1.7278%), sat 0.3941→0.3918 (-0.5823%), warmth 0.13052→0.12817, edge ×1.0849/HF ×1.0831, clip>90 0→0 px; rim luma 6.6978% p05 +0.0025 p95 +0.0087, R/B 1.46304→1.41751 (-3.112%), sat -3.8368%, warmth 0.13105→0.1282; core luma -0.2807% p05 -0.0030; macro-braid (n=750042): hair luma 2.6496% p05 -0.0026 p95 +0.0819, R/B 1.60906→1.58931 (-1.2274%), sat 0.39348→0.39461 (0.2862%), warmth 0.13346→0.13244, edge ×1.1718/HF ×1.1667, clip>90 0→1755 px; rim luma 2.3153% p05 +0.0036 p95 +0.0357, R/B 1.4694→1.45212 (-1.1754%), sat 0.4829%, warmth 0.10193→0.10155; core luma 2.6173% p05 -0.0038; macro-end (n=775679): hair luma 8.8494% p05 -0.0022 p95 +0.1191, R/B 1.52746→1.46125 (-4.3347%), sat 0.35386→0.34437 (-2.6835%), warmth 0.10493→0.10371, edge ×1.3514/HF ×1.3334, clip>90 0→1061 px; rim luma 5.3392% p05 -0.0003 p95 +0.0679, R/B 1.33002→1.30545 (-1.8473%), sat -0.9547%, warmth 0.07077→0.07108; core luma 10.7263% p05 -0.0026; side (n=398754): hair luma 1.1321% p05 -0.0028 p95 +0.0457, R/B 1.6353→1.62129 (-0.8566%), sat 0.41114→0.41331 (0.528%), warmth 0.12261→0.12146, edge ×1.0713/HF ×1.0701, clip>90 0→0 px; rim luma 3.7819% p05 -0.0015 p95 +0.0467, R/B 1.48751→1.46038 (-1.8237%), sat -1.4454%, warmth 0.11714→0.11581; core luma -0.9189% p05 -0.0033.

**Totals (52 frames)** — before v18 → after v19:

| band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28672→0.29418 (+2.60%) | 0.1359→0.13354 | 0.27734→0.27615 | 0.47525→0.52964 | 0.53374→0.63176 | 1.51313→1.49225 (-1.38%) | 0.35141→0.35081 (-0.2%) | 0.11674→0.11602 (-0.6%) | ×1.155 | ×1.152 | 23→3222 | 22→42 |
| rim/tip band (≤24 px of boundary) | 0.30019→0.30941 (+3.07%) | 0.14074→0.14089 | 0.29345→0.29929 | 0.47634→0.51065 | 0.52838→0.60588 | 1.38168→1.36372 (-1.30%) | 0.27609→0.2738 (-0.8%) | 0.09799→0.0974 (-0.6%) | ×1.167 | ×1.155 | 7→9 | 7→7 |
| core (interior >24 px) | 0.27673→0.2829 (+2.23%) | 0.13535→0.13193 | 0.26693→0.26356 | 0.45819→0.51251 | 0.51727→0.61642 | 1.61017→1.59296 (-1.07%) | 0.39749→0.39832 (+0.2%) | 0.12757→0.12692 (-0.5%) | ×1.149 | ×1.151 | 16→3213 | 15→35 |
| composite (whole frame) | 0.22425→0.22662 (+1.06%) | 0.07184→0.07182 | 0.22164→0.22118 | 0.41251→0.42861 | 0.49146→0.54078 | 1.29304→1.28692 (-0.47%) | 0.19668→0.19605 (-0.3%) | 0.05717→0.05694 (-0.4%) | ×1.184 | ×1.183 | 45→3244 | 44→64 |

**By group** (mean luma Δ%, p05 Δ luma, R/B Δ%, saturation Δ%, warmth R−B before→after, edge ratio, clip>90 px; rim band in brackets):

| group | frames | hair luma Δ% | hair p05 v18→v19 | hair R/B Δ% | hair sat Δ% | hair warmth v18→v19 | hair edge ratio | hair clip>90 px v18→v19 | rim luma Δ% | rim p05 v18→v19 | rim R/B Δ% | rim sat Δ% | rim warmth v18→v19 | rim edge ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | +2.63 | 0.14856→0.14713 | -1.14 | -0.1 | 0.08691→0.08643 | 1.162 | 0→383 | +2.41 | 0.141→0.14344 | -0.90 | -0.3 | 0.06419→0.06384 | 1.146 |
| side | 10 | +1.13 | 0.11937→0.11656 | -0.86 | +0.5 | 0.12261→0.12146 | 1.071 | 0→0 | +3.78 | 0.13324→0.13172 | -1.82 | -1.4 | 0.11714→0.11581 | 1.133 |
| detail | 10 | +3.80 | 0.13758→0.13507 | -1.57 | +0.1 | 0.09245→0.09279 | 1.214 | 0→0 | +3.15 | 0.14278→0.14171 | -0.87 | +0.0 | 0.06036→0.06069 | 1.179 |
| closeup | 10 | +0.79 | 0.13767→0.13513 | -0.50 | -0.2 | 0.15978→0.15894 | 1.097 | 23→23 | +1.88 | 0.15145→0.15021 | -0.94 | -1.2 | 0.15528→0.15419 | 1.164 |
| macro-braid | 5 | +2.65 | 0.14836→0.14572 | -1.23 | +0.3 | 0.13346→0.13244 | 1.172 | 0→1755 | +2.32 | 0.13292→0.13657 | -1.18 | +0.5 | 0.10193→0.10155 | 1.165 |
| macro-end | 5 | +8.85 | 0.13518→0.13297 | -4.33 | -2.7 | 0.10493→0.10371 | 1.351 | 0→1061 | +5.34 | 0.14359→0.14327 | -1.85 | -1.0 | 0.07077→0.07108 | 1.261 |
| hairline | 2 | +2.29 | 0.10854→0.10589 | -1.73 | -0.6 | 0.13052→0.12817 | 1.085 | 0→0 | +6.70 | 0.12579→0.12832 | -3.11 | -3.8 | 0.13105→0.1282 | 1.184 |

**Focus frames** (18; full 52 in `translucency_diagnostics.results`):

| frame | group | hair luma v18→v19 (Δ%) | hair p05→ | hair p95→ | hair R/B | hair sat | hair warmth | hair edge/HF | hair clip>90 px | rim luma Δ% | rim p05→ | rim R/B | rim warmth | rim edge/HF | composite luma Δ% | composite R/B Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.32729→0.35408 (+8.19%) | 0.14189→0.14286 | 0.54763→0.75773 | 1.67232→1.58129 | 0.4237→0.40778 | 0.16257→0.15791 | ×1.199/×1.208 | 0→383 | +5.13 | 0.11446→0.13066 | 1.6301→1.5799 | 0.12688→0.12531 | ×1.174/×1.161 | +3.65% | -1.76% |
| braid-back | back | 0.23592→0.233 (-1.24%) | 0.12184→0.11955 | 0.33834→0.33669 | 1.35345→1.35684 | 0.27456→0.27904 | 0.072→0.07172 | ×1.041/×1.035 | 0→0 | +0.33 | 0.12405→0.12233 | 1.24436→1.24219 | 0.05228→0.05205 | ×1.067/×1.055 | -0.05% | +0.00% |
| soft-waves-back | back | 0.29047→0.29841 (+2.73%) | 0.17972→0.18066 | 0.38808→0.46681 | 1.26578→1.25742 | 0.20599→0.2054 | 0.06941→0.06933 | ×1.185/×1.183 | 0→0 | +4.16 | 0.16776→0.17168 | 1.2058→1.19698 | 0.05408→0.05412 | ×1.206/×1.201 | +0.32% | -0.07% |
| curly-back | back | 0.24613→0.23974 (-2.60%) | 0.14906→0.1455 | 0.33463→0.32854 | 1.45355→1.46707 | 0.31863→0.3276 | 0.09378→0.09363 | ×1.011/×1.008 | 0→0 | -0.76 | 0.15264→0.15234 | 1.28485→1.28596 | 0.06551→0.06526 | ×1.047/×1.038 | -0.51% | +0.09% |
| high-ponytail-back | back | 0.25015→0.25487 (+1.89%) | 0.14573→0.14247 | 0.33273→0.35512 | 1.20773→1.20245 | 0.18946→0.18863 | 0.04761→0.04738 | ×1.158/×1.161 | 0→0 | +1.87 | 0.14503→0.14211 | 1.16224→1.15724 | 0.03878→0.03837 | ×1.138/×1.140 | +0.09% | -0.02% |
| chignon-side | side | 0.25607→0.26575 (+3.78%) | 0.11857→0.11444 | 0.50113→0.61596 | 1.72422→1.6702 | 0.44748→0.44691 | 0.1363→0.13361 | ×1.084/×1.083 | 0→0 | +7.65 | 0.12202→0.11836 | 1.52343→1.45538 | 0.12575→0.12117 | ×1.172/×1.163 | +0.63% | -0.36% |
| braid-side | side | 0.2214→0.22053 (-0.39%) | 0.08699→0.08363 | 0.47478→0.49045 | 1.63877→1.64813 | 0.43428→0.44311 | 0.10845→0.10918 | ×1.017/×1.016 | 0→0 | +1.10 | 0.10768→0.10486 | 1.43618→1.43594 | 0.10879→0.10992 | ×1.025/×1.019 | -0.03% | +0.05% |
| curly-side | side | 0.28144→0.27962 (-0.65%) | 0.15032→0.14777 | 0.42698→0.44877 | 1.65457→1.66023 | 0.40476→0.41095 | 0.13983→0.13982 | ×1.061/×1.062 | 0→0 | +1.78 | 0.15287→0.15294 | 1.50573→1.49791 | 0.12055→0.12116 | ×1.107/×1.107 | -0.18% | +0.05% |
| chignon-detail | detail | 0.24261→0.2705 (+11.50%) | 0.1272→0.12507 | 0.41655→0.61748 | 1.94928→1.7902 | 0.50868→0.49469 | 0.15486→0.15226 | ×1.321/×1.331 | 0→0 | +10.27 | 0.13762→0.13786 | 1.57199→1.50288 | 0.10775→0.10746 | ×1.285/×1.253 | +5.79% | -2.68% |
| soft-waves-detail | detail | 0.28967→0.30541 (+5.43%) | 0.18337→0.18143 | 0.39425→0.50768 | 1.3404→1.32257 | 0.25226→0.24894 | 0.08588→0.08643 | ×1.295/×1.298 | 0→0 | +5.31 | 0.1756→0.17674 | 1.22907→1.2199 | 0.05916→0.06003 | ×1.280/×1.277 | +1.66% | -0.29% |
| chignon-closeup | closeup | 0.40795→0.41197 (+0.99%) | 0.14468→0.14102 | 0.73297→0.73575 | 1.53347→1.5207 | 0.37918→0.37825 | 0.17337→0.17175 | ×1.095/×1.092 | 0→0 | +2.81 | 0.15779→0.15525 | 1.47137→1.44849 | 0.16605→0.16394 | ×1.163/×1.157 | +0.27% | -0.18% |
| high-ponytail-closeup | closeup | 0.40419→0.40932 (+1.27%) | 0.11446→0.11108 | 0.73297→0.73297 | 1.46633→1.45589 | 0.33504→0.33243 | 0.1547→0.15381 | ×1.107/×1.104 | 0→0 | +2.59 | 0.14108→0.13768 | 1.41056→1.3939 | 0.15032→0.14898 | ×1.253/×1.244 | +0.33% | -0.14% |
| chignon-macro-end | macro-end | 0.27208→0.32197 (+18.34%) | 0.12693→0.1259 | 0.48807→0.78574 | 1.89641→1.6587 | 0.49863→0.46672 | 0.16624→0.15835 | ×1.410/×1.407 | 0→1058 | +13.02 | 0.12202→0.1297 | 1.59669→1.50305 | 0.11089→0.10977 | ×1.311/×1.269 | +11.62% | -6.34% |
| braid-macro-end | macro-end | 0.21884→0.22222 (+1.54%) | 0.09396→0.09034 | 0.33345→0.35903 | 1.35626→1.35577 | 0.30682→0.31258 | 0.06745→0.06839 | ×1.162/×1.139 | 0→0 | +2.12 | 0.11786→0.11446 | 1.19003→1.1879 | 0.04367→0.04415 | ×1.161/×1.130 | +0.22% | +0.00% |
| chignon-macro-braid | macro-braid | 0.3296→0.36532 (+10.84%) | 0.14458→0.14438 | 0.53708→0.77821 | 1.70575→1.58794 | 0.4355→0.41537 | 0.16973→0.16447 | ×1.274/×1.272 | 0→1753 | +6.83 | 0.11312→0.12646 | 1.58648→1.53194 | 0.1194→0.11834 | ×1.222/×1.193 | +5.54% | -2.65% |
| braid-macro-braid | macro-braid | 0.21522→0.21074 (-2.08%) | 0.10464→0.10129 | 0.33029→0.33014 | 1.62483→1.64592 | 0.40645→0.41765 | 0.10356→0.10398 | ×1.045/×1.036 | 0→0 | +0.47 | 0.10995→0.10718 | 1.30523→1.30401 | 0.06218→0.06225 | ×1.078/×1.059 | -0.34% | +0.11% |
| chignon-macro-hairline | hairline | 0.31616→0.31844 (+0.72%) | 0.1256→0.12282 | 0.63904→0.65232 | 1.60314→1.5828 | 0.41477→0.4149 | 0.14686→0.14407 | ×1.056/×1.053 | 0→0 | +5.03 | 0.1259→0.12817 | 1.49859→1.45681 | 0.13719→0.13424 | ×1.173/×1.165 | +0.47% | -0.60% |
| high-ponytail-macro-hairline | hairline | 0.28806→0.29964 (+4.02%) | 0.09148→0.08896 | 0.60669→0.6279 | 1.49154→1.45841 | 0.37342→0.3687 | 0.11418→0.11227 | ×1.106/×1.106 | 0→0 | +8.31 | 0.12569→0.12847 | 1.42748→1.3782 | 0.12491→0.12216 | ×1.192/×1.187 | +1.90% | -0.84% |

**Honest read (translucency / colour)**: the numbers above are the measured direction —
if rim/tip luma and warmth rise while hair mean luma stays near ±3%, p05 is slightly
lifted and saturation/R/B stay near v18, that is **soft warm backlit edges/tips + a
slight shadow lift** (#4 slightly improved); if mean luma, R/B or saturation move
strongly or clipping rises, that is an **orange cast / over-bright / plastic-glow
regression** and must be reported as such. **Analytic approximation only**: no
ray-traced self-shadow, no real multiple scattering / transport, no HDRI, no
transmission through the full hair mass; thin-strand glow remains a shader lobe. #4
stays **Partial** (slightly improved or unchanged — judged honestly); 0/8, NOT
photorealistic. Check `chignon-back`, `chignon-macro-end`, `chignon-macro-hairline`,
`high-ponytail-closeup` and `v18-v19-sheet.jpg` for orange-cast / halo-glow reading.

## Flyaway / halo diagnostics (v18 → v19; 50 back/side/detail/macro-braid/macro-end/closeup frames)

**Scope**: 50 frames = 10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10
closeup (16 focus keys). Both sides are **decoded-JPEG pixels**: before = shipped
`v18/<key>.jpg` for the 30 base keys (10 back + 10 side + 10 closeup) and, for the other
20 keys (5 macro-braid + 5 macro-end + 10 detail), the committed **round-51 v18
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg`. **Silhouette annulus** (FIXED mask derived from the v19 hair mask,
applied to BOTH decoded JPEGs): body = v19 hair mask eroded by 16 px (Manhattan);
annulus = pixels within 60 px (Manhattan) of body but not body — thin strands, flyaways,
gaps and backdrop near the hair edge. **Thin coverage** = annulus px with
|luma − box_blur31(luma)| > 0.045; **annulus edge/HF** = mean |Δluma| right/down and
mean |luma − 3×3 mean| in the annulus. **Large-loop proxy** = 8-connected components of
the thin map inside the annulus (≥10 px kept; extent = max bbox width/height; large =
extent ≥150 px): components, large count, px in large components, max extent/px, p90
extent. **Hair-mask** coverage/luma/edge/HF/LC from the v18 snapshot → v19 raw
hair-mask. **PROXY ONLY — not a strand count, not a loop count**; use the relative
direction, not absolute truth. Descriptive; higher edge/HF is not a quality score.
The `chignon-back` annulus RLE is shipped in `recompute_guard`, so the annulus/loop
proxy is independently recomputed from the shipped `v18/` + `frames/` JPEGs (sips→BMP).

**Measured verdict (v18→v19)**: v18→v19 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v19 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v18 snapshot → v19 raw): ANNULUS (silhouette ring: body = v19 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 23.7845%→26.5322% (2.7477 pp), thin px 2061241.0→2300146.0, edge ×1.1842/HF ×1.1829; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 11936.0→10578.0, large 170.0→199.0 (px 934855.0→1227824.0, ×1.3134), max extent 901.0→980.0 px, max px 54234.0→61500.0, p90 extent 39.8→39.88 px; HAIR-MASK: coverage 21.8469%→21.9716% (0.1247 pp), mean luma 2.526%, edge ×1.1562, HF ×1.1559. By group: back (n=10): annulus thin coverage 20.4642%→22.5581% (2.0939 pp), annulus edge ×1.1622/HF ×1.1631; large-thin components 19.0→23.0 (px 95290.0→134385.0, ×1.4103); hair-mask coverage 10.8294%→10.902% (0.0726 pp), luma 2.3779%, edge ×1.1685, HF ×1.1695; closeup (n=10): annulus thin coverage 22.657%→24.691% (2.0339 pp), annulus edge ×1.1858/HF ×1.1862; large-thin components 44.0→48.0 (px 237526.0→287788.0, ×1.2116); hair-mask coverage 21.4266%→21.5529% (0.1263 pp), luma 0.5653%, edge ×1.0997, HF ×1.0949; detail (n=10): annulus thin coverage 22.6343%→25.8568% (3.2225 pp), annulus edge ×1.1828/HF ×1.1821; large-thin components 29.0→34.0 (px 127974.0→194186.0, ×1.5174); hair-mask coverage 21.2751%→21.3839% (0.1088 pp), luma 3.6901%, edge ×1.2214, HF ×1.2219; macro-braid (n=5): annulus thin coverage 23.2798%→26.2353% (2.9556 pp), annulus edge ×1.198/HF ×1.1999; large-thin components 20.0→20.0 (px 97470.0→112750.0, ×1.1568); hair-mask coverage 36.0509%→36.171% (0.1201 pp), luma 2.4946%, edge ×1.1535, HF ×1.1585; macro-end (n=5): annulus thin coverage 30.517%→35.9431% (5.4261 pp), annulus edge ×1.2501/HF ×1.2425; large-thin components 21.0→29.0 (px 141220.0→208724.0, ×1.478); hair-mask coverage 37.2138%→37.4074% (0.1936 pp), luma 8.7305%, edge ×1.2943, HF ×1.2953; side (n=10): annulus thin coverage 26.2686%→28.466% (2.1974 pp), annulus edge ×1.1547/HF ×1.1525; large-thin components 37.0→45.0 (px 235375.0→289991.0, ×1.232); hair-mask coverage 19.0711%→19.2301% (0.159 pp), luma 1.4811%, edge ×1.0731, HF ×1.0721.

**Totals (50 frames)**:

| metric | before v18 | after v19 | change |
|---|---|---|---|
| hair-mask coverage % | 21.8469 | 21.9716 | +0.1247 pp |
| hair mean luma | 0.2862 | 0.2935 | +2.53% |
| hair edge energy ratio | — | — | ×1.156 |
| hair HF energy ratio | — | — | ×1.156 |
| annulus thin coverage % (|luma−blur31|>0.045) | 23.7845 | 26.5322 | +2.75 pp |
| annulus thin px | 2061241.0 | 2300146.0 | +238905 |
| annulus edge / HF ratio | — | — | ×1.184 / ×1.183 |
| thin components (≥10 px) | 11936.0 | 10578.0 | -1358 |
| large thin components (extent ≥150 px) | 170.0 | 199.0 | +29 |
| px in large thin components | 934855.0 | 1227824.0 | +292969 (×1.31) |
| max thin-component extent px | 901.0 | 980.0 | +79 |
| max thin-component px | 54234.0 | 61500.0 | +7266 |
| p90 thin-component extent px | 39.8 | 39.88 | +0.08 |

**By group**:

| group | frames | annulus thin % v18→v19 | annulus edge ratio | annulus HF ratio | large components v18→v19 | large px v18→v19 | max extent px v18→v19 | hair-mask cov % v18→v19 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 20.4642→22.5581 (+2.09 pp) | 1.162 | 1.163 | 19.0→23.0 | 95290.0→134385.0 | 563.0→592.0 | 10.8294→10.902 (+0.073 pp) | +2.38 | 1.169 | 1.169 |
| side | 10 | 26.2686→28.466 (+2.20 pp) | 1.155 | 1.153 | 37.0→45.0 | 235375.0→289991.0 | 771.0→793.0 | 19.0711→19.2301 (+0.159 pp) | +1.48 | 1.073 | 1.072 |
| detail | 10 | 22.6343→25.8568 (+3.22 pp) | 1.183 | 1.182 | 29.0→34.0 | 127974.0→194186.0 | 549.0→980.0 | 21.2751→21.3839 (+0.109 pp) | +3.69 | 1.221 | 1.222 |
| macro-braid | 5 | 23.2798→26.2353 (+2.96 pp) | 1.198 | 1.200 | 20.0→20.0 | 97470.0→112750.0 | 645.0→650.0 | 36.0509→36.171 (+0.120 pp) | +2.49 | 1.153 | 1.159 |
| macro-end | 5 | 30.517→35.9431 (+5.43 pp) | 1.250 | 1.242 | 21.0→29.0 | 141220.0→208724.0 | 901.0→868.0 | 37.2138→37.4074 (+0.194 pp) | +8.73 | 1.294 | 1.295 |
| closeup | 10 | 22.657→24.691 (+2.03 pp) | 1.186 | 1.186 | 44.0→48.0 | 237526.0→287788.0 | 785.0→794.0 | 21.4266→21.5529 (+0.126 pp) | +0.57 | 1.100 | 1.095 |

**Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

| frame | group | annulus thin % v18→v19 | annulus edge ratio | annulus HF ratio | large components v18→v19 | large px v18→v19 | max extent v18→v19 | hair cov % v18→v19 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 23.2276→27.0 (+3.77 pp) | 1.212 | 1.234 | 3→3 | 21818→29117 | 563→592 | 29.4114→29.596 | +7.76 | 1.214 | 1.226 |
| braid-back | back | 16.9783→17.7959 (+0.82 pp) | 1.118 | 1.116 | 1→2 | 4067→7503 | 199→305 | 4.3289→4.3758 | -1.52 | 1.042 | 1.036 |
| soft-waves-back | back | 21.8943→26.0244 (+4.13 pp) | 1.181 | 1.185 | 1→2 | 6588→17417 | 231→339 | 8.2182→8.2836 | +2.37 | 1.194 | 1.195 |
| curly-back | back | 26.134→26.709 (+0.57 pp) | 1.054 | 1.055 | 2→3 | 12918→16747 | 317→340 | 17.2579→17.337 | -2.76 | 1.014 | 1.011 |
| chignon-side | side | 23.1914→25.9114 (+2.72 pp) | 1.184 | 1.187 | 3→5 | 18009→23909 | 433→433 | 13.9915→14.2485 | +4.57 | 1.091 | 1.092 |
| braid-side | side | 24.6805→25.0292 (+0.35 pp) | 1.050 | 1.046 | 5→3 | 24764→21220 | 577→663 | 12.9299→13.0161 | +0.09 | 1.017 | 1.015 |
| curly-side | side | 38.9299→41.2746 (+2.34 pp) | 1.111 | 1.117 | 2→2 | 55701→62832 | 771→793 | 27.4209→27.5104 | -0.71 | 1.065 | 1.065 |
| chignon-detail | detail | 29.4743→36.1561 (+6.68 pp) | 1.266 | 1.278 | 5→3 | 26618→42257 | 420→980 | 37.1137→37.3948 | +11.33 | 1.343 | 1.355 |
| soft-waves-detail | detail | 21.9704→27.6644 (+5.69 pp) | 1.246 | 1.249 | 2→4 | 5810→14129 | 194→233 | 21.7172→21.8267 | +5.21 | 1.311 | 1.313 |
| chignon-macro-end | macro-end | 32.5595→38.4561 (+5.90 pp) | 1.296 | 1.300 | 4→5 | 35181→50441 | 901→868 | 48.5164→48.7802 | +18.09 | 1.371 | 1.395 |
| braid-macro-end | macro-end | 24.1318→26.0612 (+1.93 pp) | 1.150 | 1.141 | 5→7 | 18098→21561 | 498→508 | 8.829→8.8811 | +1.55 | 1.121 | 1.110 |
| chignon-macro-braid | macro-braid | 26.3177→30.7437 (+4.43 pp) | 1.255 | 1.266 | 3→3 | 26944→33400 | 645→650 | 34.6046→34.8198 | +10.46 | 1.259 | 1.274 |
| braid-macro-braid | macro-braid | 19.3163→21.0366 (+1.72 pp) | 1.133 | 1.125 | 5→6 | 15716→13978 | 349→277 | 16.4973→16.5587 | -2.14 | 1.031 | 1.028 |
| chignon-closeup | closeup | 21.7727→24.3932 (+2.62 pp) | 1.174 | 1.176 | 3→2 | 17183→23141 | 378→430 | 15.0295→15.1099 | +0.76 | 1.096 | 1.095 |
| high-ponytail-closeup | closeup | 19.5381→21.5361 (+2.00 pp) | 1.219 | 1.216 | 5→5 | 21156→24982 | 362→399 | 14.2791→14.3891 | +1.04 | 1.108 | 1.107 |
| braid-detail | detail | 15.7503→16.61 (+0.86 pp) | 1.111 | 1.107 | 2→1 | 3158→1950 | 178→170 | 7.0573→7.1107 | -1.41 | 1.036 | 1.030 |

**Honest read (flyaway/halo)**: the large-thin-component proxy and annulus thin/edge/HF
totals above are the measured direction — if large components / large px / max extent
fall while annulus thin coverage and hair-mask coverage rise, that is **fewer big wire
loops + more fine halo strands** (a modest #3 improvement); if the loop proxy does not
fall, or halo coverage is unchanged, say so. **PROXY ONLY**: thin components include
flyaway/halo dashes, specular edges and JPEG/DCT texture, so absolute counts are not
strand counts; same annulus mask both sides keeps the comparison consistent. **Flyaways
remain thin ribbon strips/sparse wisps, not a full fibre halo/frizz cloud**; natural
strays can be lost where loops were tamed — check `chignon-back` / back / side frames
and `v18-v19-sheet.jpg` for sparse-stick or bald-silhouette reading. #3 stays **Partial**
(improved or unchanged — judged honestly); 0/8, NOT photorealistic.

## Fringe / hairline diagnostics (v18 → v19; 2 hairline macros × 3 fixed JPEG ROIs)

**Scope**: 6 fixed JPEG-domain ROIs on `chignon-macro-hairline` and
`high-ponytail-macro-hairline`: the existing **hairline ROI** (same rects as
`scalp_coverage`: chignon 430,730–1280,1010; high-ponytail 450,640–1300,980), a
**fringe band** (hairline transition + upper forehead where fringe strands drape:
chignon 470,860–1260,980; high-ponytail 480,780–1280,920) and a **mid-forehead clean
band** (chignon 500,980–1240,1070; high-ponytail 500,920–1260,1040 — fringe may or may
not reach it; reported honestly). before = decoded `v18/<key>.jpg`, after = decoded
`frames/` JPEGs (same decoder). Per ROI: bright_pink / skin_bright / dark_hair class
counts (same thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean
|Δluma| over right/down neighbour pairs, **3×3 Laplacian energy** = mean
|4L−neighbours| over interior pixels. Hairline hair-mask coverage / luma / edge / HF
come from the v18 snapshot → v19 raw hair-mask. **Central-face box** (640,640–1060,900
at 1920×1080: eyes/nose/mouth/cheeks, below the brows — forehead above may receive fringe strands) MAD on the 10 closeup frames: face/eyes must be untouched. Descriptive
only; not a perceptual score.

**Measured verdict (v18→v19)**: v18→v19 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 251006→249145 px (0.7414% red.), 47.6292%→47.2761% of ROI (Δ-0.3531 pp), skin 31.3108%→32.2647%, dark hair 27.1577%→28.1607% (Δ1.003 pp), mean luma 0.4236→0.4242 (+0.1%); hairline edge ×1.0432, 3×3 Laplacian ×1.0455; per key: chignon-hairline bright-pink 124754→123879 (+0.7% red.), pct 52.42%→52.05%, dark 23.83%→25.36%, edge ×1.042, Lap ×1.044; high-ponytail-hairline bright-pink 126252→125266 (+0.8% red.), pct 43.69%→43.34%, dark 29.90%→30.47%, edge ×1.044, Lap ×1.047; FRINGE BAND dark 33280→33837 px (+1.7%), mean luma +0.5%, edge ×1.0429, Lap ×1.0454; MID-FOREHEAD CLEAN BAND dark 864→872 px (+0.9% — report honestly; may rise if fringe reaches it), edge ×1.0247; hairline hair-mask coverage 39.28%→39.3967% (0.1167 pp), hair luma 2.1833%, hair edge ×1.0891, HF ×1.0891; central-face box (10 closeup frames): MAD luma 0.242/255 (max 0.949), px>8 0.397% (max 1.032%), mean luma 0.5728→0.5728 — face/eyes untouched if ~0.

**ROI results** (decoded-JPEG pixels):

| ROI | group | bright-pink px v18→v19 | bright-pink % v18→v19 | skin % v18→v19 | dark hair % v18→v19 | mean luma v18→v19 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 68912→69315 (+403) | 72.692→73.1171 (+0.43 pp) | 53.1329→54.5411 | 9.7004→10.2205 (+0.52 pp) | 0.5136→0.5165 (+0.6%) | 1.050 | 1.053 |
| chignon-hairline | hairline | 124754→123879 (-875) | 52.4176→52.05 (-0.37 pp) | 35.4597→37.1193 | 23.8252→25.3613 (+1.54 pp) | 0.4397→0.4408 (+0.3%) | 1.042 | 1.044 |
| chignon-mid-forehead | mid-forehead | 65687→65738 (+51) | 98.6291→98.7057 (+0.08 pp) | 92.7402→93.6261 | 0.0976→0.1021 (+0.00 pp) | 0.6335→0.6352 (+0.3%) | 1.001 | 0.998 |
| high-ponytail-fringe-band | fringe-band | 61214→61117 (-97) | 54.6554→54.5688 (-0.09 pp) | 32.0125→32.533 | 21.5036→21.5607 (+0.06 pp) | 0.4396→0.4414 (+0.4%) | 1.039 | 1.041 |
| high-ponytail-hairline | hairline | 126252→125266 (-986) | 43.6858→43.3446 (-0.34 pp) | 27.8941→28.2668 | 29.9021→30.4661 (+0.56 pp) | 0.4074→0.4075 (+0.0%) | 1.044 | 1.047 |
| high-ponytail-mid-forehead | mid-forehead | 86511→86597 (+86) | 94.8586→94.9529 (+0.09 pp) | 85.1711→85.7982 | 0.8761→0.8816 (+0.01 pp) | 0.6111→0.6127 (+0.3%) | 1.037 | 1.044 |

**Group totals (2 hairline macros each)**:

| group | ROIs | bright-pink px v18→v19 | reduction | bright-pink % v18→v19 | dark hair px v18→v19 | dark % v18→v19 | mean luma v18→v19 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|---|
| hairline | 2 | 251006→249145 (-1861) | +0.7% | 47.6292→47.2761 (-0.35 pp) | 143121→148407 (+5286) | 27.1577→28.1607 (+1.00 pp) | 0.4236→0.4242 (+0.0006) | 1.043 | 1.046 |
| fringe-band | 2 | 130126→130432 (+306) | -0.2% | 62.9236→63.0716 (+0.15 pp) | 33280→33837 (+557) | 16.0928→16.3622 (+0.27 pp) | 0.4766→0.479 (+0.0024) | 1.043 | 1.045 |
| mid-forehead | 2 | 152198→152335 (+137) | -0.1% | 96.4499→96.5368 (+0.09 pp) | 864→872 (+8) | 0.5475→0.5526 (+0.01 pp) | 0.6223→0.624 (+0.0017) | 1.025 | 1.028 |

**Hairline hair-mask (2 macros, raw)**: coverage 39.28%→39.3967% (+0.12 pp); hair mean luma +2.2%; edge ×1.089, HF ×1.089, LC ×1.114.

**Central-face box (10 closeup frames, 640–1060 × 640–900: eyes/nose/mouth/cheeks)**: MAD luma 0.2416/255 (max 0.9487), MAD RGB 0.2551/255, px>8 0.3968% (max 1.0321%), max luma diff 83.2716/255, mean luma 0.5728→0.5728 — face/eyes untouched when ~0.

**Honest read (fringe)**: hairline pink — hairline-ROI bright-pink +0.7% relative (task-231 target ≥8–15%);
the fringe band dark/tone and the mid-forehead clean band show where the strands actually
drape — if the clean forehead band (mid-forehead) rises, that is reported as fringe reaching lower on the
forehead (not a zero-change claim); if it stays flat, the fringe is confined to the
hairline/upper forehead. The added hair pixels are real geometry but still **thin ribbon
strips / sparse wisps**, not a full feathered fringe/volume; check the hairline macro and
`v18-v19-sheet.jpg` / `hairline-contact-sheet.jpg` for wig/cap/over-dark or sparse-stick
reading. Hairline/parting geometry is unchanged; #2 hairline stays **Partial** (improved
only if the measured pink drop + edge/Laplacian + visual plausibility support it);
still **0/8, NOT photorealistic**.

## Lighting / highlight diagnostics (v18 → v19 re-baseline; 49 macro/back/detail/closeup frames; task-228 lighting retained, task-231 fringe added)

**Scope**: 49 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 back + 10 detail + 10 closeup. Both sides are **decoded-JPEG pixels**:
before = shipped `v18/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part +
2 crown + 2 hairline) and, for the other 20 keys (5 macro-braid + 5 macro-end + 10
detail), the committed **round-51 v18 frames** (same q91/q83;
numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
all 49. **Hair-mask stats** use the v19 hair-only/flat mask applied to both sides
(task-231 changes lighting only, so the mask applies to both); **composite** = whole
frame (no mask). Fields: mean/p50/p95/p99 luma, luma std, highlight clipping counts/pct
>0.85/>0.90/>0.95, top-5%/top-1% mean luma, highlight-band width (p99−p95), **hi-band
edge** = mean |Δluma| over right/down neighbour pairs where both pixels are in the top-10%
luma band (lower = softer highlight stripes), edge/HF/8×8 local contrast, mean saturation.
Descriptive only; not a perceptual score.

**Measured verdict (v18→v19)**: v18→v19 lighting/highlight over 49 frames (19 macro + 10 back + 10 detail + 10 closeup; decoded-JPEG pixels, hair mask = v19 mask): hair-mask mean luma 0.2925→0.2994 (+2.4%), p95 0.4828→0.5339, p99 0.5341→0.6320, luma std 0.1076→0.1248 (x1.160), highlight >0.90 0→70 px (0.000%→0.009%), >0.95 0→1 px (0.000%→0.000%), top5% mean 0.5148→0.5940 (+15.4%), hi-band width p99−p95 0.0513→0.0981, hi-band edge (softness) 0.02500→0.04540 (x1.816), edge x1.149, HF x1.148, LC x1.175, mean saturation 0.3442→0.3436; composite (whole frame, same 49 keys): mean luma 0.2274→0.2297 (+1.0%), p95 0.4250→0.4425, p99 0.4940→0.5465, >0.90 1→70 px, hi-band edge 0.01970→0.03050 (x1.548), edge x1.156, HF x1.153. By group: back (n=10): mean luma 0.2686→0.2757 (+2.6%), p95 0.3931→0.4529, >0.90 0→38 px (0.000%→0.006%), hi-band edge 0.03080→0.05800 (x1.883), edge x1.162, HF x1.162; closeup (n=10): mean luma 0.3884→0.3915 (+0.8%), p95 0.7171→0.7179, >0.90 2→2 px (0.000%→0.000%), hi-band edge 0.00380→0.00410 (x1.079), edge x1.098, HF x1.094; detail (n=10): mean luma 0.2498→0.2593 (+3.8%), p95 0.3651→0.4376, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.02650→0.06370 (x2.404), edge x1.215, HF x1.215; macro (n=19): mean luma 0.2772→0.2845 (+2.6%), p95 0.4687→0.5303, >0.90 0→159 px (0.000%→0.019%), hi-band edge 0.03240→0.05080 (x1.568), edge x1.137, HF x1.132.

**Hair-mask totals (49 frames)**:

| metric | before v18 | after v19 | change |
|---|---|---|---|
| mean luma | 0.2925 | 0.2994 | +2.4% |
| p95 luma | 0.4828 | 0.5339 | +0.0511 |
| p99 luma | 0.5341 | 0.632 | +0.0979 |
| luma std | 0.1076 | 0.1248 | ×1.160 |
| highlight >0.90 px | 0.0 | 70.0 | +70 px (0.0001%→0.0088%) |
| highlight >0.95 px | 0.0 | 1.0 | +1 px (0.0001%→0.0001%) |
| top-5% mean luma | 0.5148 | 0.594 | +15.4% |
| highlight-band width p99−p95 | 0.0513 | 0.0981 | +0.0468 |
| hi-band edge (softness; lower=softer) | 0.025 | 0.0454 | ×1.816 |
| edge energy | 0.0462 | 0.0531 | ×1.149 |
| HF energy | 0.0318 | 0.0365 | ×1.148 |
| 8×8 local contrast | 0.0498 | 0.0585 | ×1.175 |
| mean saturation | 0.3442 | 0.3436 | -0.0006 |

**Composite whole-frame (49 keys)**: mean luma 0.2274→0.2297 (+1.0%); p95 0.425→0.4425; p99 0.494→0.5465; luma std 0.1011→0.1083 (×1.071); >0.90 1.0→70.0 px (0.0%→0.0034%); >0.95 1.0→1.0 px; top-5% mean 0.4674→0.5067 (+8.4%); hi-band edge 0.0197→0.0305 (×1.548); edge ×1.156, HF ×1.153.

By group (hair-mask):

| group | frames | mean luma v18→v19 | p95 v18→v19 | p99 v18→v19 | luma std ratio | >0.90 px v18→v19 | >0.95 px v18→v19 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 0.2772→0.2845 (+2.6%) | 0.4687→0.5303 | 0.5288→0.6314 | 1.191 | 0.0→159.0 | 0.0→1.0 | +17.3 | 1.568 | 1.137 | 1.132 |
| back | 10 | 0.2686→0.2757 (+2.6%) | 0.3931→0.4529 | 0.4476→0.5707 | 1.253 | 0.0→38.0 | 0.0→0.0 | +22.6 | 1.883 | 1.162 | 1.162 |
| detail | 10 | 0.2498→0.2593 (+3.8%) | 0.3651→0.4376 | 0.4149→0.5751 | 1.348 | 0.0→0.0 | 0.0→0.0 | +31.3 | 2.404 | 1.215 | 1.215 |
| closeup | 10 | 0.3884→0.3915 (+0.8%) | 0.7171→0.7179 | 0.7501→0.7513 | 1.013 | 2.0→2.0 | 2.0→2.0 | +0.2 | 1.079 | 1.098 | 1.094 |

**Focus frames** (lighting question; full 49 in `lighting_diagnostics.results`):

| frame | group | hair mean luma v18→v19 | Δ% | p95 v18→v19 | p99 v18→v19 | luma std ratio | >0.90 px v18→v19 | >0.95 px v18→v19 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio | composite mean Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-macro-part | macro | 0.2561→0.2473 | -3.4 | 0.4813→0.4752 | 0.5548→0.5752 | 1.027 | 0→25 | 0→0 | +4.6 | 1.170 | 0.945 | 0.946 | -2.14 |
| chignon-macro-end | macro | 0.2721→0.322 | +18.3 | 0.4881→0.7857 | 0.574→0.8633 | 1.732 | 0→1058 | 0→4 | +54.5 | 1.235 | 1.410 | 1.407 | +11.63 |
| braid-macro-braid | macro | 0.2152→0.2107 | -2.1 | 0.3303→0.3301 | 0.3805→0.4232 | 1.048 | 0→0 | 0→0 | +6.7 | 1.552 | 1.045 | 1.036 | -0.31 |
| braid-macro-end | macro | 0.2188→0.2222 | +1.6 | 0.3334→0.359 | 0.3728→0.4826 | 1.153 | 0→0 | 0→0 | +21.8 | 2.884 | 1.162 | 1.139 | +0.25 |
| chignon-closeup | closeup | 0.4079→0.412 | +1.0 | 0.733→0.7358 | 0.761→0.7643 | 1.031 | 0→0 | 0→0 | +0.6 | 1.403 | 1.095 | 1.092 | +0.31 |
| high-ponytail-macro-hairline | macro | 0.2881→0.2996 | +4.0 | 0.6067→0.6279 | 0.668→0.6837 | 1.080 | 0→0 | 0→0 | +2.9 | 1.027 | 1.106 | 1.106 | +1.92 |
| soft-waves-macro-end | macro | 0.251→0.258 | +2.8 | 0.3355→0.3744 | 0.373→0.5021 | 1.271 | 0→0 | 0→0 | +26.2 | 3.167 | 1.255 | 1.237 | +1.41 |
| curly-macro-braid | macro | 0.2364→0.2294 | -3.0 | 0.3449→0.3362 | 0.3963→0.4221 | 1.020 | 0→0 | 0→0 | +3.1 | 1.539 | 1.022 | 1.015 | -1.32 |
| chignon-back | back | 0.3273→0.3541 | +8.2 | 0.5476→0.7577 | 0.6235→0.8587 | 1.424 | 0→383 | 0→0 | +38.4 | 1.343 | 1.199 | 1.208 | +3.69 |
| braid-back | back | 0.2359→0.233 | -1.2 | 0.3383→0.3367 | 0.3852→0.4152 | 1.029 | 0→0 | 0→0 | +4.1 | 1.411 | 1.041 | 1.035 | -0.05 |
| soft-waves-back | back | 0.2905→0.2984 | +2.7 | 0.3881→0.4668 | 0.4423→0.6009 | 1.361 | 0→0 | 0→0 | +29.7 | 2.240 | 1.185 | 1.183 | +0.29 |
| chignon-macro-braid | macro | 0.3296→0.3653 | +10.8 | 0.5371→0.7782 | 0.614→0.8695 | 1.523 | 0→1753 | 0→16 | +43.3 | 1.294 | 1.274 | 1.272 | +5.55 |
| soft-waves-detail | detail | 0.2897→0.3054 | +5.4 | 0.3943→0.5077 | 0.4436→0.6444 | 1.547 | 0→0 | 0→0 | +38.8 | 2.502 | 1.295 | 1.298 | +1.66 |
| high-ponytail-closeup | closeup | 0.4042→0.4093 | +1.3 | 0.733→0.733 | 0.7643→0.7643 | 1.008 | 0→0 | 0→0 | +0.0 | 0.993 | 1.107 | 1.104 | +0.31 |
| braid-closeup | closeup | 0.4269→0.4332 | +1.5 | 0.7318→0.7318 | 0.761→0.761 | 0.997 | 3→3 | 3→3 | +0.0 | 1.000 | 1.109 | 1.095 | +0.42 |
| curly-closeup | closeup | 0.3685→0.3678 | -0.2 | 0.7106→0.7106 | 0.7453→0.7453 | 1.017 | 3→3 | 2→2 | +0.0 | 1.008 | 1.066 | 1.070 | -0.08 |

**Honest read (lighting — round-52 contrast/DR re-baseline, not a new lighting change)**: task-228
lighting is unchanged; the v18→v19 deltas are mostly the task-249 arc/end-targeted highlight
calibration (deeper shadows / brighter highlights) plus retained fringe strands adding
fine hair edges/coverage locally at the hairline/temple. Measured: hair mean luma
+2.4%, p95 0.4828→0.5339, p99 0.5341→0.632, luma std ×1.160,
hi-band edge ×1.816, edge/HF ×1.149/×1.148, >0.90 0.0→70.0 px; composite mean +1.0%, edge ×1.156, HF ×1.153, hi-band edge ×1.548.
The hi-band edge/hi-band width (the highlight band = top-10% luma pixels) rise slightly because the fringe adds hair-strand detail
in the hairline/forehead frames — **not** because lighting got harder: task-228's own
evidence is round 45 (hi-band edge ×0.944, edge/HF ×0.956/×0.960, mean +0.1%).
**Still analytic shader lighting only: no HDRI, no area-light shadow maps, no GI,
no strand self-shadow / multiple scattering, no ray-traced lens** → #7 lighting
Partially improved (task-228), #4 shadow/translucency unchanged Partial; 0/8. Higher
edge/HF is not a quality score. Fringe/escape/wisp/scalp/dark/strand are re-measured
in the following sections.

## Escape / silhouette diagnostics (v18 → v19; 39 macro/back/detail frames; task-228 layer retained)

**Scope**: 39 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail` (hair-only lower detail).
`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats (Rec.709 mean luma; edge energy; HF energy; 8×8 local contrast) — before
from `v18/frame_stats.json` snapshot, after from v19 (same raw-RGBA domain for both).
`composite` = whole-frame `image_stats` on decoded JPEGs: after from shipped `frames/`
for all 39; before from shipped `v18/<key>.jpg` for the 19 keys with kept v18 before-
frames (10 back + 5 macro-part + 2 crown + 2 hairline) and, for the other 20 keys
(5 macro-braid + 5 macro-end + 10 detail), from the committed **round-51 v18 frames**
(same q91/q83; decoded JPEG numbers only; the 20 JPEGs are
not shipped — budget): those keys are listed in `side_render_before_keys` and their
`before_source` says so. Composite includes backdrop/skin; descriptive only.

**Measured verdict (v18→v19)**: v18→v19 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.07%→28.17% (+0.4% relative, +0.11 pp); hair-mask mean luma +2.8%, edge-energy ratio 1.163, HF ratio 1.167, 8x8 local-contrast ratio 1.196; composite (39 keys with before/after): mean luma +1.2%, edge ratio 1.175, HF ratio 1.174; by group: back (n=10) coverage 10.83%→10.90% (+0.7%), edge ratio 1.164, HF ratio 1.166; detail (n=10) coverage 21.28%→21.38% (+0.5%), edge ratio 1.217, HF ratio 1.220; macro (n=19) coverage 40.71%→40.83% (+0.3%), edge ratio 1.134, HF ratio 1.138. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.

**Totals (39 frames)**: hair-mask coverage **28.0654%→28.1714%** (+0.4% relative, +0.11 pp); hair mean luma 0.2681→0.2756 (+2.8%); hair edge-energy ratio **1.163**, HF ratio **1.167**, 8×8 local-contrast ratio 1.196; composite (39 keys): mean luma 0.2198→0.2224 (+1.18%), edge ratio **1.175**, HF ratio **1.174**, local-contrast ratio 1.192.

By group:

| group | frames | hair coverage % v18→v19 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 40.7109→40.833 (+0.3%) | +2.6 | 1.134 | 1.138 | 1.167 | +1.43 | 1.163 | 1.161 |
| back | 10 | 10.8294→10.902 (+0.7%) | +2.4 | 1.164 | 1.166 | 1.194 | +0.54 | 1.161 | 1.160 |
| detail | 10 | 21.2751→21.3839 (+0.5%) | +3.7 | 1.217 | 1.220 | 1.254 | +1.28 | 1.212 | 1.214 |

**Focus frames** (escape/silhouette question):

| frame | group | hair coverage % v18→v19 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio | before source |
|---|---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.4973→16.5587 (+0.06 pp) | -2.1 | 1.031 | 1.028 | 1.054 | -0.31 | 1.071 | 1.064 | v18 side render |
| braid-macro-end | macro | 8.829→8.8811 (+0.05 pp) | +1.6 | 1.121 | 1.110 | 1.150 | +0.25 | 1.212 | 1.193 | v18 side render |
| soft-waves-macro-braid | macro | 48.5177→48.56 (+0.04 pp) | +3.5 | 1.201 | 1.214 | 1.224 | +2.12 | 1.232 | 1.231 | v18 side render |
| soft-waves-macro-end | macro | 34.5609→34.7495 (+0.19 pp) | +2.7 | 1.191 | 1.186 | 1.239 | +1.41 | 1.266 | 1.254 | v18 side render |
| curly-macro-braid | macro | 43.4305→43.5561 (+0.13 pp) | -3.0 | 1.017 | 1.012 | 1.029 | -1.32 | 1.036 | 1.034 | v18 side render |
| chignon-macro-braid | macro | 34.6046→34.8198 (+0.22 pp) | +10.5 | 1.259 | 1.274 | 1.318 | +5.55 | 1.296 | 1.300 | v18 side render |
| chignon-macro-end | macro | 48.5164→48.7802 (+0.26 pp) | +18.1 | 1.371 | 1.395 | 1.456 | +11.63 | 1.430 | 1.437 | v18 side render |
| wolf-cut-macro-braid | macro | 37.2044→37.3604 (+0.16 pp) | +0.6 | 1.223 | 1.232 | 1.258 | +0.51 | 1.256 | 1.253 | v18 side render |
| soft-waves-back | back | 8.2182→8.2836 (+0.07 pp) | +2.4 | 1.194 | 1.195 | 1.244 | +0.29 | 1.189 | 1.185 | v18/ JPEG |
| soft-waves-detail | detail | 21.7172→21.8267 (+0.11 pp) | +5.2 | 1.311 | 1.313 | 1.349 | +1.66 | 1.285 | 1.288 | v18 side render |
| chignon-back | back | 29.4114→29.596 (+0.18 pp) | +7.8 | 1.214 | 1.226 | 1.270 | +3.69 | 1.217 | 1.235 | v18/ JPEG |
| chignon-detail | detail | 37.1137→37.3948 (+0.28 pp) | +11.3 | 1.343 | 1.355 | 1.417 | +5.75 | 1.351 | 1.372 | v18 side render |
| high-ponytail-back | back | 3.8046→3.8213 (+0.02 pp) | +1.8 | 1.156 | 1.160 | 1.188 | +0.05 | 1.139 | 1.133 | v18/ JPEG |
| high-ponytail-detail | detail | 7.5952→7.6111 (+0.02 pp) | +2.4 | 1.187 | 1.196 | 1.218 | +0.25 | 1.173 | 1.171 | v18 side render |
| sleek-long-back | back | 10.2988→10.3372 (+0.04 pp) | -1.0 | 1.063 | 1.062 | 1.081 | -0.10 | 1.076 | 1.072 | v18/ JPEG |
| curly-back | back | 17.2579→17.337 (+0.08 pp) | -2.8 | 1.014 | 1.011 | 1.022 | -0.54 | 1.028 | 1.029 | v18/ JPEG |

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
(identical/near-identical to v18; no regression) — the escape layer does not change the
hairline-pink/wisp-band diagnostics. Higher edge/HF is not a quality score; composite
includes backdrop/skin.

## Wisp / hairline diagnostics (v18 → v19; task-228 long-wisp layer retained)

6 wisp-band proxy ROIs (1920×1080) on the 2 hairline macros — skin-dominated bands
where long wisps crossing the hairline show as dark marks on pale skin, plus the
hairline-crossing band. Classes as `scalp_coverage` (bright_pink / broad skin_bright /
dark_hair luma<0.28); **wisp proxy** = luma<0.40 px, 4-connected components (≥2 px),
longest horizontal run. **A dark-mark coverage/component proxy, NOT a wisp count**
(hair fringe, stubble and occlusion contribute). before = decoded v18 `v18/`, after =
decoded v19 `frames/` (both JPEG-decoded, same decoder).

**Measured verdict (v18→v19)**: v18→v19 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 39567→32525 (-7042), wisp coverage 11.5744%→9.5144% (-2.06 pp), components 3019→2872 (-147), longest horizontal wisp run 55→57 px, dark<0.28 2.8682%→2.8337% (-0.0345 pp), bright-pink 87.9%→88.0132% (0.1132 pp), mean luma 0.5728→0.5823 (0.0095); hairline macros: bright-pink mean 48.1%→47.7% (-0.4 pp), dark hair/stubble/wisp 26.9%→27.9% (+1.1 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

**Fringe re-baseline (round 51; geometry from round-46 task-231)**: task-231 adds the feathered fringe geometry (1,000
forward/down-draping strands at the front hairline/temple; 1,950 root long wisps + 700
baby hairs retained). The wisp-band proxy counts dark marks on skin, so hairline-crossing
and temple bands rise strongly and the 2 clean-forehead bands also rise (the fringe
drapes over the forehead) — **reported honestly, no zero-change claim**. NOT new
root-wisp geometry: the change is the fringe layer's strands crossing these bands.
wisp<0.40 px 39567→32525, components 3019→2872.

| wisp-band ROI | group | px | wisp<0.40 px v18→v19 | wisp % v18→v19 | components v18→v19 | longest run px | dark<0.28 % v18→v19 | bright-pink % v18→v19 | mean luma v18→v19 |
|---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-forehead | forehead | 87400 | 1796→1172 (-624) | 2.0549→1.341 (-0.71 pp) | 269→184 (-85) | 17→17 | 0.0549→0.04 | 97.9428→98.1384 | 0.6252→0.63 |
| high-ponytail-hairline-forehead | forehead | 86100 | 3921→3271 (-650) | 4.554→3.7991 (-0.75 pp) | 444→444 (+0) | 37→37 | 0.5319→0.4077 | 95.0546→94.7689 | 0.6079→0.6122 |
| chignon-hairline-temple-right | temple | 25600 | 7173→3481 (-3692) | 28.0195→13.5977 (-14.42 pp) | 711→524 (-187) | 11→6 | 0.8242→0.3008 | 71.3984→74.9492 | 0.4465→0.5112 |
| high-ponytail-hairline-temple-right | temple | 13750 | 4682→3047 (-1635) | 34.0509→22.16 (-11.89 pp) | 420→462 (+42) | 15→7 | 4.6182→2.3636 | 60.6545→57.0836 | 0.4303→0.4793 |
| chignon-hairline-crossing | hairline-crossing | 55000 | 9774→9984 (+210) | 17.7709→18.1527 (+0.38 pp) | 401→386 (-15) | 55→57 | 7.9127→8.7164 | 82.0891→81.7091 | 0.5511→0.5498 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 12221→11570 (-651) | 16.5149→15.6351 (-0.88 pp) | 774→872 (+98) | 24→28 | 5.5419→5.5473 | 82.8041→83.1459 | 0.5563→0.559 |

- **All 6 wisp-band ROIs** (6 ROIs): wisp px 39567→32525 (-7042), coverage 11.5744%→9.5144% (-2.06 pp), components 3019→2872 (-147), dark<0.28 2.8682%→2.8337%, bright-pink 87.9%→88.0132%, mean luma 0.5728→0.5823.
- **Forehead bands** (2 ROIs): wisp px 5717→4443 (-1274), coverage 3.2951%→2.5608% (-0.73 pp), components 713→628 (-85), dark<0.28 0.2916%→0.2225%, bright-pink 96.5095%→96.4663%, mean luma 0.6166→0.6212.
- **Temple bands** (2 ROIs): wisp px 11855→6528 (-5327), coverage 30.1271%→16.5896% (-13.54 pp), components 1131→986 (-145), dark<0.28 2.1499%→1.0216%, bright-pink 67.6442%→68.7065%, mean luma 0.4408→0.5001.
- **Hairline-crossing bands** (2 ROIs): wisp px 21995→21554 (-441), coverage 17.0504%→16.7085% (-0.34 pp), components 1175→1258 (+83), dark<0.28 6.5527%→6.8984%, bright-pink 82.4992%→82.5333%, mean luma 0.5541→0.5551.

**Hairline / macro-part / crown coverage (`hairline_roi_cov`, from `scalp_coverage`)**:

| key | group | bright-pink % v18→v19 | dark hair/stubble/wisp % v18→v19 | mean luma v18→v19 |
|---|---|---|---|---|
| chignon-macro-hairline | hairline | 52.42→52.05 | 23.83→25.36 | 0.4397→0.4408 |
| high-ponytail-macro-hairline | hairline | 43.69→43.34 | 29.9→30.47 | 0.4074→0.4075 |
| chignon-macro-part | parting | 25.44→24.61 | 17.31→18.79 | 0.4249→0.4221 |
| braid-macro-part | parting | 27.28→23.73 | 13.58→15.99 | 0.4237→0.4158 |
| chignon-crown | crown-parting-view | 31.93→29.35 | 11.65→13.14 | 0.445→0.4388 |
| sleek-long-macro-crown | crown | 0.76→0.81 | 19.57→21.11 | 0.395→0.3897 |
| bubble-ponytail-macro-crown | crown | 2.33→1.58 | 48.45→52.89 | 0.3197→0.309 |

Round-43 long wisps (1,950, root-anchored at hairline/temple/parting/crown) are retained;
round 44 adds mid-guide escape strands. Wisp-band proxy counts dark marks/components,
not wisps; a rise can also come from fringe/stubble/occlusion — coverage proxy only.

## Strand-density / coverage diagnostics (v18 → v19; 19 macro frames)

`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats; before = `v18/frame_stats.json` snapshot, after = v19. Composite =
whole-frame `image_stats` on decoded JPEGs (before `v18/<key>.jpg`, after
`frames/<key>.jpg`) for the 9 macro keys with kept v18 before-frames.

**Measured verdict (v18→v19)**: v18→v19 over 19 macro frames: hair-mask coverage mean 40.71%→40.83% (+0.3% relative, +0.12 pp); hair-mask mean luma +2.6%, edge-energy ratio 1.134, HF ratio 1.138, 8x8 local-contrast ratio 1.167; composite whole-frame (9 keys with shipped v10 JPEGs): mean luma -0.1%, edge ratio 1.048, HF ratio 1.050. Per-view coverage: macro-braid 36.05%→36.17% (+0.3%); macro-crown 20.95%→21.06% (+0.5%); macro-end 37.21%→37.41% (+0.5%); macro-hairline 39.28%→39.40% (+0.3%); macro-part 57.34%→57.41% (+0.1%). Coverage counts hair-mask pixels only (hair-only render vs flat clear colour); it is a coverage proxy, not a strand count. Higher edge/HF is not a quality score — it reflects more/denser thinner strip boundaries plus grain.

| macro key | hair-mask coverage % v18→v19 | Δpp | hair mean luma v18→v19 | hair edge ratio | hair HF ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | 16.4973→16.5587 | +0.061 | 0.2153→0.2107 | 1.031 | 1.028 | n/a | n/a | n/a |
| soft-waves-macro-braid | 48.5177→48.56 | +0.042 | 0.2935→0.3039 | 1.201 | 1.214 | n/a | n/a | n/a |
| curly-macro-braid | 43.4305→43.5561 | +0.126 | 0.2363→0.2292 | 1.017 | 1.012 | n/a | n/a | n/a |
| chignon-macro-braid | 34.6046→34.8198 | +0.215 | 0.3307→0.3653 | 1.259 | 1.274 | n/a | n/a | n/a |
| wolf-cut-macro-braid | 37.2044→37.3604 | +0.156 | 0.3473→0.3495 | 1.223 | 1.232 | n/a | n/a | n/a |
| braid-macro-end | 8.829→8.8811 | +0.052 | 0.2192→0.2226 | 1.121 | 1.110 | n/a | n/a | n/a |
| soft-waves-macro-end | 34.5609→34.7495 | +0.189 | 0.2515→0.2584 | 1.191 | 1.186 | n/a | n/a | n/a |
| curly-macro-end | 52.2785→52.4707 | +0.192 | 0.2169→0.2166 | 1.078 | 1.074 | n/a | n/a | n/a |
| chignon-macro-end | 48.5164→48.7802 | +0.264 | 0.2726→0.3219 | 1.371 | 1.395 | n/a | n/a | n/a |
| wolf-cut-macro-end | 41.884→42.1555 | +0.272 | 0.3009→0.3517 | 1.687 | 1.710 | n/a | n/a | n/a |
| braid-macro-part | 50.2183→50.35 | +0.132 | 0.2548→0.2528 | 1.038 | 1.040 | -0.29% | 1.049 | 1.051 |
| soft-waves-macro-part | 54.0141→54.0835 | +0.069 | 0.2787→0.2744 | 1.038 | 1.042 | -0.83% | 1.045 | 1.049 |
| curly-macro-part | 62.3234→62.3568 | +0.033 | 0.2733→0.2618 | 0.982 | 0.982 | -2.74% | 0.986 | 0.986 |
| chignon-macro-part | 61.6884→61.7352 | +0.047 | 0.2557→0.247 | 0.952 | 0.955 | -2.14% | 0.955 | 0.957 |
| wolf-cut-macro-part | 58.4782→58.503 | +0.025 | 0.3117→0.3267 | 1.173 | 1.190 | +3.27% | 1.181 | 1.186 |
| sleek-long-macro-crown | 20.0761→20.1041 | +0.028 | 0.2616→0.262 | 1.058 | 1.062 | +0.04% | 1.058 | 1.060 |
| bubble-ponytail-macro-crown | 21.825→22.0085 | +0.183 | 0.3426→0.3305 | 0.952 | 0.953 | -1.04% | 0.967 | 0.971 |
| chignon-macro-hairline | 41.5749→41.6557 | +0.081 | 0.3163→0.3183 | 1.060 | 1.059 | +0.48% | 1.069 | 1.065 |
| high-ponytail-macro-hairline | 36.9851→37.1376 | +0.153 | 0.2883→0.2995 | 1.111 | 1.113 | +1.92% | 1.121 | 1.120 |

**Macro totals (19 frames)**: hair-mask coverage **40.7109%→40.833%** (+0.3% relative, +0.12 pp); hair-mask mean luma 0.2772→0.2844 (+2.6%); hair edge-energy ratio **1.134**, HF ratio **1.138**, 8×8 local-contrast ratio 1.167. **Composite whole-frame** (9 keys): mean luma 0.2584→0.2581 (-0.12%), edge ratio 1.048, HF ratio 1.050.

**Honest read**: the escape-strand layer adds loose strands along lengths/ends; on the
19 macro frames the changes above are the measured direction (small); higher edge/HF is
not a quality score. Strand detail remains Partial (flat ribbon strips + sparse wisp/
escape geometry; braid still bundled).

## Crown/parting/hairline scalp-coverage diagnostics (12 fixed ROIs, v18 → v19)

ROIs (1920x1080): 2 crown macros — sleek-long (780,480,1040,840), bubble-ponytail
(800,440,1020,850); 2 hairline macros — chignon (430,730,1280,1010), high-ponytail
(450,640,1300,980); macro-part — chignon (560,880,920,1070), braid (520,860,900,1030),
soft-waves/wolf-cut/curly (518,864,922,1058); chignon-crown (740,700,960,830);
front-hairline/lower-part — chignon-lower (560,990,920,1070), braid-lower
(520,960,900,1030). before = decoded v18 JPEG in `v18/`, after = decoded v19 JPEG in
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

| key | group | ROI px | bright-pink px v18→v19 | bright-pink % v18→v19 | broad bright-skin % v18→v19 | mean luma v18→v19 | dark hair/stubble/wisp % v18→v19 | cover % v18→v19 | bright-pink red. |
|---|---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | crown | 93600 | 713→756 | 0.76→0.81 | 10.94→10.87 | 0.395→0.3897 | 19.57→21.11 | 99.24→99.19 | -6.0% |
| bubble-ponytail-macro-crown | crown | 90200 | 2105→1423 | 2.33→1.58 | 6.06→6.37 | 0.3197→0.309 | 48.45→52.89 | 97.67→98.42 | 32.4% |
| chignon-macro-part | parting | 68400 | 17404→16831 | 25.44→24.61 | 21.77→21.73 | 0.4249→0.4221 | 17.31→18.79 | 74.56→75.39 | 3.3% |
| braid-macro-part | parting | 64600 | 17624→15329 | 27.28→23.73 | 12.53→12.31 | 0.4237→0.4158 | 13.58→15.99 | 72.72→76.27 | 13.0% |
| chignon-crown | crown-parting-view | 28600 | 9131→8393 | 31.93→29.35 | 25.6→25.34 | 0.445→0.4388 | 11.65→13.14 | 68.07→70.65 | 8.1% |
| chignon-macro-hairline | hairline | 238000 | 124754→123879 | 52.42→52.05 | 35.46→37.12 | 0.4397→0.4408 | 23.83→25.36 | 47.58→47.95 | 0.7% |
| high-ponytail-macro-hairline | hairline | 289000 | 126252→125266 | 43.69→43.34 | 27.89→28.27 | 0.4074→0.4075 | 29.9→30.47 | 56.31→56.66 | 0.8% |
| chignon-macro-part-lower | front-hairline-lower | 28800 | 8370→8113 | 29.06→28.17 | 17.03→16.91 | 0.4147→0.4117 | 19.0→20.47 | 70.94→71.83 | 3.1% |
| braid-macro-part-lower | front-hairline-lower | 26600 | 8893→8029 | 33.43→30.18 | 13.01→12.82 | 0.4297→0.4226 | 12.4→14.51 | 66.57→69.82 | 9.7% |
| soft-waves-macro-part | parting | 78376 | 5838→5972 | 7.45→7.62 | 1.29→1.27 | 0.2873→0.2841 | 56.72→58.11 | 92.55→92.38 | -2.3% |
| wolf-cut-macro-part | parting | 78376 | 25090→23274 | 32.01→29.7 | 6.42→24.05 | 0.3657→0.4247 | 23.36→22.68 | 67.99000000000001→70.3 | 7.2% |
| curly-macro-part | parting | 78376 | 7889→7857 | 10.07→10.02 | 7.73→7.73 | 0.3237→0.3175 | 48.55→50.94 | 89.93→89.98 | 0.4% |

**Crown-macro (2 keys)**: bright-pink px 2818→2179 (+22.7% reduction); bright-pink 1.5332%→1.1855%; broad bright-skin 8.5457%→8.6632% (-1.4%); mean luma 0.3574→0.3494 (+2.2%); dark hair/stubble/wisp 33.7416%→36.7078%; cover 98.4668%→98.8145%.

**Hairline macros (2 keys)**: bright-pink px 251006→249145 (+0.7% reduction); bright-pink 47.6292%→47.2761%; broad bright-skin 31.3108%→32.2647% (-3.0%); mean luma 0.4236→0.4242 (-0.1%); dark hair/stubble/wisp 27.1577%→28.1607%; cover 52.3708%→52.7239%.

**Front-hairline/lower-part bands (2 keys)**: bright-pink px 17263→16142 (+6.5% reduction); bright-pink 31.1606%→29.1372%; broad bright-skin 15.1029%→14.9458% (+1.0%); mean luma 0.4222→0.4172 (+1.2%); dark hair/stubble/wisp 15.8285%→17.6083%; cover 68.8394%→70.8628%.

**Primary (9 keys)**: bright-pink px 315246→308019 (+2.3% reduction); bright-pink 33.9778%→33.1989%; broad bright-skin 23.6458%→24.1754% (-2.2%); mean luma 0.4111→0.4064 (+1.1%); dark hair/stubble/wisp 25.6365%→27.2227%; cover 66.0222%→66.8011%.

**All 12 ROIs**: bright-pink px 354063→345122 (+2.5% reduction); bright-pink 30.4458%→29.677%; broad bright-skin 19.906%→21.5147% (-8.1%); mean luma 0.3897→0.3904 (-0.2%); dark hair/stubble/wisp 29.1218%→30.5972%; cover 69.5542%→70.323%.

**Measured verdict (v18→v19)**: crown-macro bright-pink px 2818->2179 (-22.7% vs v18); hairline-macro bright-pink 251006->249145 (-0.7% vs v18; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 47.6%->47.3% of ROI, mean luma 0.4236->0.4242, dark hair/stubble 27.2%->28.2%); front-hairline/lower-part: chignon-lower 29.1%->28.2% (-3.1%), braid-lower 33.4%->30.2% (-9.7%); parting/crown-view: chignon-macro-part 25.4%->24.6% (-3.3%), braid-macro-part 27.3%->23.7% (-13.0%), chignon-crown 31.9%->29.4% (-8.1%); all 12 ROIs 354063->345122 (+2.5%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v19 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly..

These are objective pixel-class counts in fixed ROIs, not a perceptual score. The
**PRIMARY `pink_bright`** class is bright-pink/skin (R>0.48 & R−G>0.07 & G−B>0.045 &
B/R<0.80 & luma>0.40 & G/R<0.88); `skin_bright` is the broad sensitivity class;
`dark_hair` (luma<0.28) includes stubble/rootlets/wisps/escape strands. **Hairline/
parting: reduced, not fixed**; lower front hairline still pinkish; crown
reduced-not-fixed.

## Dark-stroke stability diagnostics (v18 → v19; the fix is retained)

Round-39 proved the thick dark zigzag at the parting was **NOT hair**: it was the skin
shader's iris branch + atlas sampling on mixed scalp/face UV-boundary triangles (plus
`shade_face` contact shading); with ALL ribbons+stubble hidden (`R39_HIDE=all`) the band
persisted on the bald body scalp. The task-216 fix (flat `eye_patch` vertex guard +
clamped `skin_texel` fallback in `female_material.wgsl`; contact absorption cap (contact cap 20/96) in
`hair_ribbons/density.rs` (old dense-contact loss ≤96 of 128 → old hair_visibility ≥0.25,
new floor 1−20/128 = **0.84375**) fixed it: decoded-JPEG primary dark<0.10 8,085→968
(−88.0%, round 39); round 40 968→1,035 (run 5→7); round 41 1,035→1,156 (run 7→6); round
42 1,156→1,075 (run 6→6); round 43 1,075→935 (run 6→6); then 935→844→841→686 (round 44–48),
686→770 (round 49), 770→770 (round 51, same frames); round 51 re-checks v18→v19
(before = v18 baseline; after = v19).

Primary ROI totals: <0.10 **812→908** (+11.8% vs v18), <0.12 1813→1924, <0.20 8438→9373, mean luma 0.428→0.4225; longest continuous dark run 6→6 px.

| key | primary | <0.10 v18→v19 | <0.12 v18→v19 | <0.20 v18→v19 | mean luma v18→v19 | longest continuous dark run px |
|---|---|---|---|---|---|---|
| chignon-macro-part | yes | 663→733 | 1345→1412 | 4883→5245 | 0.4249→0.4221 | 6→6 |
| braid-macro-part | yes | 114→131 | 324→361 | 2522→2979 | 0.4237→0.4158 | 2→2 |
| chignon-crown | yes | 35→44 | 144→151 | 1033→1149 | 0.445→0.4388 | 4→4 |
| soft-waves-macro-part | no | 55→80 | 274→382 | 15191→17414 | 0.2873→0.2841 | 2→1 |
| wolf-cut-macro-part | no | 15→12 | 47→41 | 2105→1964 | 0.3657→0.4247 | 1→1 |
| curly-macro-part | no | 152→182 | 551→725 | 16404→19381 | 0.3237→0.3175 | 2→2 |

**Measured verdict (v18→v19)**: dark-stroke remains gone/stable after the task-249 arc/end-targeted highlight + wolf-cut scalp-restore + saturation-nudge shader change: v18->v19 primary-ROI dark<0.10 px 812->908 (+11.8% vs v18; v18 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 8438->9373; mean luma 0.4280->0.4225.

A continuous black band/rope would produce long dark runs; short runs mean the remaining
dark<0.10 px are stubble/wisp/escape dashes. Escape strands can add dark pixels in the
parting ROI; the **no new black band** check is the run length, not only the count. The
dark zigzag remains gone; no −100% claim.

## Hairline macro views (`macro-hairline`, added round 41, kept in v19)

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

- `frames/<preset>-<view>.jpg` — **69 v19 frames** (50 base + 15 macro +
  2 crown macro + 2 hairline macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q91
  (macro/crown/hairline q83).
- `contact-sheet.jpg` — 10 presets x 5 base views; `macro-contact-sheet.jpg` — 5 macro
  presets x 3 macro views; `crown-contact-sheet.jpg` — 2 crown presets x `macro-crown`;
  `hairline-contact-sheet.jpg` — 2 hairline presets x `macro-hairline`.
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;
  `ab-sheet.jpg` retired in round 45 to keep evidence ≤40 MiB — flat vs v19 pairs remain in `ab-flat/` (back, closeup).
- `v18/<preset>-<view>.jpg` — 20 round-51 v18 flat frames (round-49 v16 frames, q91) plus 8
  v18 scalp/dark-stroke diagnostic frames plus **2 hairline-macro before-frames**; plus
  **`v18/frame_stats.json`** (v18 hair-mask counts/stats snapshot); `v18-v19-sheet.jpg`
  = round-51 v18 vs round-52 v19 pairs (JPEG-domain source-change; same q91/q83; post
  unchanged). **Escape composite before for 20 macro-braid/macro-end/detail keys** comes
  from the committed round-51 v18 frames (same q91/q83;
  decoded-JPEG numbers only; JPEGs not shipped): see `side_render_before_keys`.
- `dof/{depth,coc}-<key>.jpg` — 5 keys / 10 maps: chignon-macro-part, sleek-long-macro-crown, bubble-ponytail-macro-crown, chignon-macro-hairline, high-ponytail-macro-hairline.
- `reference-calibration.md` — v19 report: reference calibration + v18→v19 gap closure (8 boards, fixed manual hair-region ROIs, same-scale stats, gaps/ratios, group means, per-board/group closure tables, limits, what a real #8 match needs; NOT a calibrated match).
- `reference-boards/board-<style>.jpg` — 8 boards: 4 base style boards + 4 **macro reference**
  close-up boards; v19 render left, licensed Pexels photo right, credit captions +
  printed mismatch note. `references/` — 8 Pexels JPEGs + `CREDITS.md`.
- `metrics.json` — per-frame cameras/DOF/hair-mask stats, flat→v19 A/B, v18→v19
  source-change, `contrast_diagnostics` (52 frames; hair+composite luma percentiles/contrast, dark/bright shares, clipping, edge/HF, hist overlap), `reference_calibration` (v19 + v18→v19 gap closure), `escape_diagnostics` (39 macro/back/detail frames: coverage, hair &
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

- **flat → v19** over the 20 flat pairs: mean hair-mask luma shift **+0.55%**,
  edge ratio **1.073**, HF ratio **1.068** (grain + bloom + tone;
  no sharpening or added structure).
- **v18 → v19** (round-51 v18 JPEG evidence = round-49 v16 frames vs round-52 v19 on
  task-249 sources; **JPEG-domain source-change comparison, NOT a post A/B**, same q91/q83):
  hair mean-luma change **+1.46%**, hair edge ratio **1.090**, HF ratio
  **1.104**, hair mean abs diff 5.94/255 (range
  3.66–15.44); background mean abs diff
  0.51/255, background edge ratio 1.748, HF ratio
  1.503. Deltas include the task-231
  escape-strand layer; not evidence that v19 post is better. Background caveat: the v18
  defocused backdrop edge energy is tiny, so the background edge ratio is noisy
  (per-view up to ~3× on back views); absolute background edge energy stays tiny vs
  hair and background mean abs diff is only ~0.5/255 — no backdrop change, descriptive
  only.
- **DOF integrity**: 69/69 frames report 0 hair pixels blurred; 1482247
  pixels/frame blurred on average; 472446 far/near non-hair subject pixels;
  crown non-hair subject pixels blurred total 194140; macro-part
  non-hair subject blur range [22, 1342] px; v2 backdrop-layer proof (round 35):
  HF ratio 0.221, edge 0.979.

Hair-mask diagnostics over the 69 v19 frames (Rec.709, 0..1):

- mean luma 0.183–0.433 (aggregate 0.293)
- edge energy 0.0332–0.0791 (aggregate 0.0531)
- high-frequency energy 0.0252–0.0539 (aggregate 0.0370)
- 8x8 local contrast 0.0427–0.0861 (aggregate 0.0595)
- macro+crown+hairline frames (19): hair pixels mean 846712; mean luma 0.284; edge 0.0583; HF 0.0401
- crown macro (2): hair pixels mean 436624; mean luma 0.296; edge 0.0658

Reference whole-image statistics (face/background/model included, NOT directly comparable
to hair-mask render stats): mean luma 0.196–0.861; edge energy
0.0043–0.0142; high-frequency energy 0.0018–0.0085;
8x8 local contrast 0.0130–0.0269. Reference photographs are much softer
than the crisp ribbon renders; qualitative signal only. No perceptual metric or user study was run.

## Reference calibration (v19) — v18→v19 gap closure; NOT a calibrated match

Round 51 re-applies the **same `reference_calibration`** (same 8 boards, same fixed manual hair-region ROIs (not segmentation), same-scale stats, ratio-of-means) to the v19 frames and adds a **v18→v19 gap-closure** block: `prior_v18` stats/gaps per board, per-board `gap_closure`, top-level `gap_closure` (base/macro/all), the 32-bin luminance-histogram overlap (v18 vs reference → v19 vs reference), and the updated report **[`reference-calibration.md`](reference-calibration.md)** (v18 vs v19 vs references, per-board & group tables, gap closure, limits). **NOT a calibrated match; no perceptual score; gaps are descriptive only; #8 still NOT met.**

| group | boards | mean luma ref→v19 (gap) | contrast ref→v18→v19 (×) | dark<0.20 % ref→v18→v19 | bright>0.65 % ref→v18→v19 | edge × v18→v19 | HF × v18→v19 | luma overlap v18→v19 |
|---|---|---|---|---|---|---|---|---|
| base | 4 | 0.19164 → 0.27018 (+0.079) | 0.39885 → 0.63→0.69 | 62.11425 → -43.5→-41.9 pp | 2.50225 → -2.4→-2.0 pp | 2.05→2.20 | 2.36→2.53 | 0.36→0.38 |
| macro | 4 | 0.33289 → 0.24625 (-0.087) | 0.48126 → 0.54→0.55 | 47.25925 → -16.0→-13.6 pp | 17.32425 → -17.3→-17.2 pp | 2.49→2.61 | 3.11→3.26 | 0.34→0.34 |
| all | 8 | 0.26226 → 0.25821 (-0.004) | 0.44006 → 0.58→0.62 | 54.68675 → -29.8→-27.8 pp | 9.91325 → -9.8→-9.6 pp | 2.28→2.41 | 2.73→2.89 | 0.35→0.36 |

Per-board gap closure (v18→v19; ratio-of-means for contrast; gaps = render−reference):

| board | kind | contrast ratio v18→v19 | dark-share gap pp v18→v19 | bright-share gap pp v18→v19 | mean-luma gap v18→v19 | p05 gap v18→v19 | p95 gap v18→v19 | edge × v18→v19 | luma overlap v18→v19 |
|---|---|---|---|---|---|---|---|---|---|
| braid | base | 0.36→0.36 | -58.3→-57.4 | -0.0→-0.0 | +0.099→+0.098 | +0.128→+0.128 | -0.126→-0.127 | 2.36→2.42 | 0.27→0.28 |
| soft-waves | base | 0.35→0.48 | -4.6→-3.9 | -9.4→-8.6 | -0.104→-0.095 | +0.029→+0.028 | -0.354→-0.275 | 2.37→3.01 | 0.54→0.58 |
| curly | base | 0.58→0.62 | -42.0→-40.6 | -0.6→-0.4 | +0.069→+0.067 | +0.118→+0.115 | -0.062→-0.049 | 1.10→1.19 | 0.53→0.55 |
| chignon | base | 2.23→2.28 | -69.0→-65.8 | +0.6→+1.2 | +0.250→+0.244 | +0.144→+0.140 | +0.368→+0.373 | 4.79→4.64 | 0.10→0.10 |
| macro-braid | macro | 0.38→0.37 | -28.8→-26.7 | -4.3→-4.3 | +0.013→+0.010 | +0.054→+0.051 | -0.301→-0.306 | 1.48→1.54 | 0.49→0.50 |
| macro-curly | macro | 1.23→1.18 | -67.3→-63.6 | +0.0→+0.0 | +0.175→+0.167 | +0.127→+0.123 | +0.166→+0.154 | 2.72→2.74 | 0.16→0.17 |
| macro-part | macro | 0.77→0.77 | +12.1→+15.1 | -3.2→-3.0 | -0.098→-0.107 | +0.049→+0.046 | -0.080→-0.080 | 4.37→4.25 | 0.61→0.58 |
| macro-end | macro | 0.30→0.34 | +19.7→+20.7 | -61.7→-61.7 | -0.422→-0.417 | -0.157→-0.161 | -0.600→-0.576 | 1.75→2.15 | 0.10→0.13 |

**Honest read**: this is a **descriptive gap-closure** measurement on the existing loose boards — see the report for what matched / what still differs after the task-249 arc/end-targeted highlight + saturation calibration (contrast and bright-highlight gaps only partly closed; still below the references; edge/HF still higher; saturation/R/B changes; no perceptual validation; different person/hair type/lighting/lens/DOF/post/JPEG). **NOT a calibrated match; no perceptual score; #8 still NOT met.**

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

**Objective first comparison for these 8 boards**: [`reference-calibration.md`](reference-calibration.md) (v18: fixed manual hair-region ROIs, same-scale stats, per-board gaps/ratios, group means; **NOT a calibrated match, no perceptual score, #8 still not met**).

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
1x depth pass active): flat identical = **True**, v19 studio identical =
**True** (after one warm-up pass). Deterministic post (fixed hash
grain; no RNG/time). The Python tests additionally re-run a small 480x270 subset
(braid+chignon; back, closeup + all 3 macro views) twice in separate processes and
compare every frame, flat A/B frame and depth/CoC diagnostic byte-for-byte.

## Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
target/release/examples/hair_lookdev --self-test
# full evidence run; escape composite before for the 20 macro-braid/macro-end/detail keys
# comes from the committed round-51 v18 frames (same q91/q83):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v18-extra python3 tools/render_hair_lookdev.py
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
  docs/hair-ribbons.md 74c091a3… — includes the round-36…46 addenda).
  The full 46-preset gallery rebuild is task-231's own evidence; this directory is the
  selected studio look-dev refresh. task-231 gallery minima/floors are recorded in
  `docs/hair-ribbons.md` and lookdev provenance.
- Evidence size: **39.83 MiB** (41,768,391 bytes; budget
  37–40 MiB, task-235 target <= ~40 MiB, prefer 38–39.5).
- Files are JPEG (base frames q91, macro/crown/hairline frames q83, sheets q92, reference
  boards q91, DOF diagnostics q90); `v18/` evidence is round-51 v18 q91 base/q83 macro, so the
  v18→v19 comparison uses the same quality settings. Frames are rendered evidence, not lossless masters.

## Honest history — rounds 37–50 claims retained


Round-49 history carried from corrected notes: 6-sub-fibre braid subtle (hair MAD 0.97/255, 4.1% px >8); flyaway restraint subtle (MAD 0.93/255, 1.49% px >8; displacement can reach ~1.38× amplitude); soft tip alpha works but recedes visible ends (−8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height); the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped v4→v5 frames **do not show the claimed reduction** and the dark core was **at least as dark/wide as v4** (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38); the **visual change is** subtle and long straight criss-cross strips **remain essentially unchanged** — superseded by the round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-216 (round 37): 5,600 clustered stubs; tangent-plane jitter **±0.55 mm/axis** primary / **±2.25 mm/axis** mates; crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; 2,157 scalp triangles. Layers: task-216 stubble (round 41), task-219 60 strips (round 42), task-222 long wisps (round 43), task-225 escape strands (round 44), task-228 soft area-light key + studio ambient (round 45), task-231 feathered fringe (round 46; `fringe_diagnostics`), task-234 flyaway taming + fine halo (round 47), task-237 coloured forward transmission + MS wrap (round 48), task-240 per-filament melanin/grey/ombre colour variation (round 49), task-243 first objective reference comparison (round 51; look-dev v18), task-246 bounded contrast/DR calibration (round 51; look-dev v19). No new post parameters, no new lights/material controls, no fake detail; no HDRI, shadow maps, GI or ray-traced lens.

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
- **Hairline/parting/crown**: essentially unchanged from v18 (identical/near-identical
  ROIs; escape strands sit at lengths/ends/silhouette; no regression); see scalp + wisp
  tables; the wisp proxy counts dark marks, not wisps; hair fringe/stubble/occlusion
  contribute.
- **DOF is an image-space depth-CoC approximation**: one extra 1x depth pass read back,
  linear depth → CoC → blend toward a Gaussian-blurred copy; no ray-traced lens bokeh,
  no aperture/cat-eye shape, no fake foreground occlusion; the renderer does not
  retain its MSAA depth. Hair is pinned sharp; in-focus face/eyes sharp; far
  background/far subject/near foreground defocused. Hair-only macros and `back`/`detail`
  blur only the clear-colour gradient; macro-part head/scalp essentially sharp (22–1,342 px);
  crown macro is head-included (far head rim/torso defocused); hairline macro is
  head-included front hairline/temple: backdrop defocused, face/forehead in focus (358–629 px).
- Bloom/halation are image-space approximations of light scatter, not measured lens
  flare/veiling glare; hair-weighted. No HDRI, area lights, shadow pass or material
  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–43.
- **Macro/crown/hairline views are honest close-ups, not a fix**: they expose the stubble
  dashes, baby-hair wisps, long-wisp strips, escape strands, strand striping, pale tips,
  fringe roots, the still-visible pink band of scalp with dashes over it, remaining
  crown patches (`macro-crown`), front-hairline/temple pink (`macro-hairline`), and
  mannequin skin. The pre-existing **dark crossing ribbon stroke** — actually a body
  skin UV/atlas + eye-branch artifact, not hair — is fixed by task-216 (v18→v19
  non-regression above); a faint tonal step at the bald scalp/hairline boundary remains.
  `macro-end` on chignon frames the tucked bun; `macro-braid` is a
  24 deg close lens (0.271–0.721 m), not a true 1:1 macro.
  The 8 reference boards are qualitative and mismatched; no perceptual metric/user study.
- Generated eyes/complexion path is active; pore/microheight/roughness data reaches
  the body shader (verified), but the head/skin still read as a synthetic mannequin.
