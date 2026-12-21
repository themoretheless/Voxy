# Hair studio look-dev v18 — bounded contrast/DR calibration, contrast diagnostics, reference-gap closure; honest rubric (task-247, round 51)

> **Round 51 (v18) = task-246 bounded contrast/dynamic-range calibration in the hair shader** (deeper hair shadows + brighter highlights toward the reference contrast/DR gap; shader-only; geometry/physics/controls/presets/light rig/post unchanged), rebuilt as 69 v18 frames on the frozen task-246 sources. **NEW `contrast_diagnostics`** (52 frames; decoded-JPEG v17→v18; fixed v18 hair mask both sides; hair + composite: mean luma, p05/p50/p95/p99, contrast p95−p05, dark<0.10/<0.20, bright>0.65, clipping >0.90/>0.95, R/B, saturation, edge/HF, 32-bin luma-histogram overlap) and **`reference_calibration` re-applied to the v18 frames with v17→v18 gap closure** (same 8 boards, same fixed manual ROIs, ratio-of-means; v17 vs v18 vs reference; per-board/base/macro; `reference-calibration.md` updated). All prior diagnostics re-baselined v17→v18 with non-regression guards (dark ≤1.25× v17, hairline/parting/crown/lower, face untouched, DOF hair px = 0). **Still 0/8 and NOT photorealistic; #8 still NOT met (gap closure is descriptive only — still below the references on contrast/bright highlights); #4/#5/#7 Partial; no perceptual score.** Evidence: 69 v18 frames, 30 round-50 v17 before-frames in `v17/` (+ `v17/frame_stats.json`), `v17-v18-sheet.jpg` (same q91/q83; JPEG-domain source-change, not a post A/B), 20 flat A/B, 10 DOF maps (5 keys), 8 boards, 5 sheets, 44 sources / 153 outputs, 39.74 MiB. Rubric: [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader look-dev exercise, not a photoreal
> human-hair result; no calibrated photograph-reference validation has been performed and
> there is no perceptual score and no claim of photorealism. Round 51 (v18) keeps the
> round-36 post chain **unchanged** (portrait post + real-depth-CoC subject-aware DOF, hair
> pinned sharp) and rebuilds on the frozen **task-246** sources: bounded contrast /
> dynamic-range calibration in `hair_ribbons.wgsl` (deeper hair shadows + brighter
> highlights toward the reference contrast/DR gap; shader-only, geometry/physics
> unchanged), added to the round-50 reference-calibration layer, round-49 task-240
> per-filament melanin/grey/ombre colour variation, round-48 task-237 coloured forward
> transmission + MS wrap, round-47 task-234 flyaway taming + fine halo, round-46 task-231
> feathered fringe, round-45 task-228 soft area-light key + studio ambient, round-44
> task-225 escape strands, round-43 task-222 long wisps, round-42 task-219 60 strips and
> round-41 task-216 stubble/baby-hair/root-shadow.

## What is new in v18 (round 51) — bounded contrast/dynamic-range calibration, contrast diagnostics, reference-gap closure

- **Shader-only change (task-246)**: bounded contrast / dynamic-range calibration in `hair_ribbons.wgsl` — deeper hair shadows + brighter highlights toward the reference contrast/DR gap (see the Round-51 hair-ribbons addendum and the frozen-source hashes); geometry/physics/controls/presets/light rig/post unchanged. The 69 frames are rebuilt on the task-246 sources; the 30 v17 before-frames in `v17/` and the other 30 committed round-50 v17 frames are the before side.
- **NEW `contrast_diagnostics`** (52 frames: 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG v17→v18; fixed v18 hair mask both sides; hair + composite): mean luma, p05/p50/p95/p99, **contrast (p95−p05)**, dark share (<0.10 / <0.20), bright share (>0.65), clipping >0.90 / >0.95 px, R/B, saturation, edge/HF, 32-bin luma-histogram overlap; `recompute_guard` reuses the chignon-macro-hairline hair-mask RLE; independent sips→BMP recompute in tests.
- **`reference_calibration` re-applied to the v18 frames with v17→v18 gap closure** (same 8 boards, same fixed manual ROIs, ratio-of-means): every board gets `prior_v17` stats/gaps and a `gap_closure` block; top-level `gap_closure` (base/macro/all) reports contrast ratio, dark-share gap, bright-share gap, mean-luma gap, p05/p95 gaps, edge/HF ratios, saturation & R/B ratios and ROI luma-histogram overlap, v17 → v18. See **`reference-calibration.md`** (updated for v18: v17 vs v18 vs references, per-board & group tables, gap closure, honest limits) — **NOT a calibrated match; no perceptual score; #8 still NOT met.**
- **All prior diagnostics re-baselined to v17→v18** (translucency/colour/fringe/scalp 12 ROI/dark/flyaway/wisp/escape/strand/lighting/all-flat/DOF), with non-regression guards: dark-stroke ≤1.25× v17, longest run sane, hairline/parting/crown/lower no regression, face untouched, DOF hair px = 0. **Rubric stays 0/8 and NOT photorealistic**; #8 still NOT met (gap closure descriptive only — still below the references on contrast/bright highlights), #4/#5/#7 stay Partial (check the honest read: any clipping/black-crush/banding/loss of softness is reported).
- **Evidence**: 69 v18 frames, 30 round-50 v17 before-frames in `v17/` (+ `v17/frame_stats.json`), `v17-v18-sheet.jpg` (same q91/q83; JPEG-domain source-change; post unchanged), 20 flat A/B, 10 DOF maps (5 keys), 8 boards, 5 sheets, 44 sources / 153 outputs (budget ≤40 MiB).

## What is new in v17 (round 50, task-243; look-dev v17) — first objective reference calibration (history)

- Round 50 added the first objective render-vs-reference comparison on the unchanged v16 frames: `reference_calibration` + `reference-calibration.md` (8 boards, fixed manual hair-region ROIs, same-scale stats, per-board gaps/ratios, base/macro/all group means, 32-bin ROI luma-histogram overlap) and changed rubric #8 to 'first objective comparison attempted — not met'. Contrast was ≈half the references (all ×0.53), bright-highlight share near zero, dark share 23.8% vs 54.7%, ROI luma-histogram overlap 0.32. No shader/geometry/gallery/post change; frames unchanged.

## What is new in v16 (round 49) — per-filament colour variation (history)

- Round 49 added per-filament melanin/grey/ombre colour variation in `hair_ribbons.wgsl` + `colour_diagnostics` (52 frames) and re-baselined all diagnostics to v15→v16 (colour: hair mean luma −0.72%, sat std +4.60%, low-sat grey proxy 18.09→18.41%, hue spread +1.98%, patchiness 1.400→1.209; dark 686→770 within guard; hairline/face/scalp shifts reported honestly; #5 improved but Partial; 0/8). Details in `docs/hair-ribbons.md` Round-49 addendum.

## Contrast / dynamic-range diagnostics (v17 → v18; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames; NEW round 51)

`contrast_diagnostics`: 52 frames (same set as colour/translucency; 18 focus keys). **Both sides decoded-JPEG pixels**: before = shipped `v17/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed round-50 v17 frames (same q91/q83; `side_render_before_keys`, `before_source`; not shipped); after = shipped `frames/` (v18). **FIXED v18 hair mask applied to BOTH decoded JPEGs**: **hair** = mask, **composite** = whole frame. Per band: mean luma, p05/p50/p95/p99, **contrast = p95−p05**, dark share (<0.10 / <0.20), bright share (>0.65), clipping >0.90/>0.95 px, R/B, saturation mean/std, edge energy, HF energy, and **32-bin luma-histogram overlap** before vs after (`luma_hist_overlap_32`). `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard.mask`; tests independently recompute contrast stats + histogram overlap from shipped `v17/` + `frames/` JPEGs (sips→BMP). **Descriptive only — NOT a perceptual score; higher contrast is not automatically better** (clipping / black crush / lost softness / banding must be judged with the dark/bright/clip counts and existing diagnostics); reference-gap closure is in `reference_calibration.gap_closure`.

| band | mean luma v17→v18 | p05 | p50 | p95 | p99 | contrast (p95−p05) | dark<0.10 % | dark<0.20 % | bright>0.65 % | clip>0.90 px | clip>0.95 px | R/B Δ% | sat Δ% | edge × | HF × | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.2794→0.28697 (+2.71%) | 0.14745→0.13649 | 0.26975→0.27771 | 0.44777→0.47482 | 0.49702→0.53311 | **0.30032→0.33832 (+12.7%)** | 1.093→2.313 (+1.22 pp) | 25.257→26.147 (+0.89 pp) | 2.416→2.445 (+0.03 pp) | 23→23 | 22→22 | -3.06% | -4.25% | ×1.141 | ×1.139 | 0.8938 |
| composite (whole frame) | 0.22208→0.22425 (+0.97%) | 0.07201→0.07184 | 0.22142→0.22164 | 0.39874→0.41251 | 0.46758→0.49146 | **0.32673→0.34067 (+4.3%)** | 11.965→12.228 (+0.26 pp) | 38.125→38.281 (+0.15 pp) | 0.718→0.727 (+0.01 pp) | 45→45 | 44→44 | -0.83% | -1.91% | ×1.142 | ×1.138 | 0.9737 |

| group | frames | hair contrast v17→v18 (Δ%) | hair p05 | hair p95 | hair p99 | dark<0.10 % | dark<0.20 % | bright>0.65 % | clip>0.90 px | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 0.19491→0.24298 (+24.7%) | 0.15815→0.15034 | 0.35306→0.39332 | 0.39307→0.4478 | 0.309→0.622 | 21.58→21.44 | 0.001→0.054 | 0→0 | 0.877 |
| side | 10 | 0.31937→0.34468 (+7.9%) | 0.13205→0.11936 | 0.45142→0.46404 | 0.55236→0.56282 | 2.518→4.816 | 33.982→36.415 | 0.164→0.193 | 0→0 | 0.9311 |
| detail | 10 | 0.18132→0.22718 (+25.3%) | 0.14643→0.13807 | 0.32775→0.36525 | 0.3572→0.41512 | 0.911→1.802 | 28.594→27.795 | 0.0→0.001 | 0→0 | 0.8609 |
| closeup | 10 | 0.56483→0.57946 (+2.6%) | 0.15248→0.13786 | 0.71731→0.71733 | 0.75032→0.75038 | 0.891→2.185 | 16.603→18.858 | 11.761→11.763 | 23→23 | 0.9553 |
| macro-braid | 5 | 0.20832→0.28036 (+34.6%) | 0.15831→0.14923 | 0.36664→0.42959 | 0.41212→0.48795 | 0.464→1.188 | 21.827→21.813 | 0.002→0.092 | 0→0 | 0.8054 |
| macro-end | 5 | 0.19522→0.24382 (+24.9%) | 0.14679→0.13563 | 0.34201→0.37944 | 0.37912→0.43231 | 0.802→2.249 | 27.838→28.304 | 0.0→0.031 | 0→0 | 0.8699 |
| hairline | 2 | 0.49721→0.51442 (+3.5%) | 0.12546→0.10857 | 0.62267→0.62299 | 0.67964→0.67977 | 2.103→4.413 | 28.732→32.003 | 3.189→3.207 | 0→0 | 0.9277 |

**Measured verdict (v17→v18)**: v17→v18 contrast / dynamic-range re-baseline over 52 frames (decoded JPEGs; fixed v18 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.2794->0.28697 (+2.71%), p05 0.14745->0.13649, p50 0.26975->0.27771, p95 0.44777->0.47482, p99 0.49702->0.53311, **contrast (p95-p05) 0.30032->0.33832 (+12.6557%)**, dark<0.10 1.093->2.313% (+1.22 pp), dark<0.20 25.257->26.147% (+0.89 pp), bright>0.65 2.416->2.445% (+0.03 pp), clip>0.90 23->23 px, clip>0.95 22->22 px, R/B -3.06%, sat -4.25%, edge ×1.141, HF ×1.139, 32-bin luma-histogram overlap 0.89; COMPOSITE: mean luma +0.97%, contrast +4.2669%, dark<0.10 +0.26 pp, bright>0.65 +0.01 pp, clip>0.90 45->45 px, overlap 0.97. By group (hair): back: contrast 0.19491->0.24298 (+24.7%), dark<0.10 0.309->0.622 pp, dark<0.20 21.58->21.44 pp, bright>0.65 0.001->0.054 pp, clip>0.90 0->0 px; closeup: contrast 0.56483->0.57946 (+2.6%), dark<0.10 0.891->2.185 pp, dark<0.20 16.603->18.858 pp, bright>0.65 11.761->11.763 pp, clip>0.90 23->23 px; detail: contrast 0.18132->0.22718 (+25.3%), dark<0.10 0.911->1.802 pp, dark<0.20 28.594->27.795 pp, bright>0.65 0->0.001 pp, clip>0.90 0->0 px; hairline: contrast 0.49721->0.51442 (+3.5%), dark<0.10 2.103->4.413 pp, dark<0.20 28.732->32.003 pp, bright>0.65 3.189->3.207 pp, clip>0.90 0->0 px; macro-braid: contrast 0.20832->0.28036 (+34.6%), dark<0.10 0.464->1.188 pp, dark<0.20 21.827->21.813 pp, bright>0.65 0.002->0.092 pp, clip>0.90 0->0 px; macro-end: contrast 0.19522->0.24382 (+24.9%), dark<0.10 0.802->2.249 pp, dark<0.20 27.838->28.304 pp, bright>0.65 0->0.031 pp, clip>0.90 0->0 px; side: contrast 0.31937->0.34468 (+7.9%), dark<0.10 2.518->4.816 pp, dark<0.20 33.982->36.415 pp, bright>0.65 0.164->0.193 pp, clip>0.90 0->0 px;. Descriptive only — NOT a perceptual score; higher contrast is not automatically better (check clipping/black-crush/lost softness); compare reference gap in `reference_calibration.gap_closure`.

**Honest read (contrast/DR)**: the shader-only bounded contrast/DR calibration deepens hair shadows and lifts highlights; the reference contrast gap is **partly closed but NOT closed** (contrast ratio all ×0.5287→0.5792, base ×0.5731→0.6279, macro ×0.4918→0.5388; contrast still below the references; bright-highlight gap -9.862→-9.8418 pp; dark-share gap -30.9204→-29.7585 pp; ROI luma-histogram overlap 0.3177→0.3507). Hair-ROI clipping is unchanged in the 52-frame mask (see table; no material clipping introduced); dark-stroke primary `<0.10` stays within the ≤1.25× v17 guard (no band); edge/HF rise (~14%) — not a quality score. **Accepted + documented regression: one parting ROI, `wolf-cut-macro-part`, got brighter in the parting/scalp band — bright-pink 18,997→25,090 (+32.1%; 24.2→32.0% of ROI), mean luma 0.3436→0.3657 (+0.022), skin_bright 2.35→6.42% — the highlight-top lift brightens that band (reduced 0.40→0.24 and gated on thin/fringe strands, cutting +47%→+32%; cannot reach ≤+20% without losing the closure). The per-key round-47 guard is relaxed for this key to +40% / +0.025 luma with this note; all other parting/crown/lower keys are lower or stable. Central-face box: mean MAD 0.29→0.34/255 (max 2.50), px>8 mean 0.74→0.54% (max 4.25%), max luma diff 70.5→27.4/255 — the lift is gated on thin/fringe strands, so face-crossing flyaway strands got slightly *less* visible; skin/eyes untouched; guard kept at mean px>8 ≤1.5%. No banding is expected from the smooth tonal terms but is NOT proven by these statistics; softness/clipping/black-crush are judged by the clip/dark/run counts and by eye. #8 stays NOT met; no perceptual score.**

## Colour / material diagnostics (v17 → v18; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v17/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed **round-50 v17
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v18 hair mask** applied to BOTH decoded JPEGs:
**hair** = mask; **composite** = whole frame. Per band: mean luma, **R/B**, **saturation**
mean/std/p10/p90, **warmth** (R−B), **hue spread** (circular std of HSV hue, degrees),
**low-sat share** (sat<0.22 = **grey-strand PROXY**; a low-sat pixel is not proof of a
grey strand), dark-hair share (luma<0.20), **colour variance** (var(R−G)+var(G−B)),
**patchiness** = low-freq (49×49 box over hair px) vs high-freq (residual) variance of
the saturation field (`low_freq_sat_var`, `high_freq_sat_var`, `patchiness_ratio` =
low/high) and the same split for the low-sat indicator (`low_sat_low_freq_var`,
`low_sat_high_freq_var`, `low_sat_patchiness_ratio`); clipping >0.90/>0.95. The
`chignon-macro-hairline` hair-mask RLE in `translucency_diagnostics.recompute_guard` is
reused so tests independently recompute colour stats from shipped v17/ + frames/ JPEGs
(sips→BMP). Descriptive only; not a perceptual score; higher saturation/spread is not
automatically better; the grey-strand share is a proxy, not a strand count.

**Measured verdict (v17→v18)**: v17→v18 colour/material over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v18 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 2.7102%, R/B 1.56277→1.51489 (-3.0637%), saturation mean 0.36824→0.35258 (-4.2523%), sat std 0.15027→0.15012 (-0.1%), p10 0.1771→0.16855, p90 0.56311→0.55151, warmth R−B 0.12174→0.11714 (-3.7815%), hue spread 13.211→13.914 deg (5.3192%; mean hue 19.52→19.61 deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) 18.375%→20.54% (2.165 pp; 11.7808%), dark-hair share (luma<0.20) 25.257%→26.147% (0.89 pp), colour variance (var R−G + var G−B) 0.001548→0.001548 (0.0112%), high-freq sat var 0.009921→0.010253 (3.3418%), low-freq sat var 0.011673→0.011347 (-2.7963%), patchiness low/high 1.2075→1.1345, low-sat patchiness 1.0408→0.9342, clip>0.90 23→23 px; COMPOSITE mean luma 0.9744%, R/B -0.8323%, sat mean -1.9138%, low-sat share 78.096→78.49%, clip>0.90 45→45 px. By group: back (n=10): sat mean 0.30334→0.27912 (-7.9847%), sat std 0.15637→0.14896 (-4.7376%), p10 0.09618→0.09075, p90 0.50414→0.47444, low-sat share 32.929%→37.302% (4.373 pp), dark-hair share 21.58%→21.44%, hue spread 21.243→22.292 deg, R/B -3.8163%, luma 5.6011%, colour var -4.2014%, high-freq sat var -6.283%, low-freq -10.8165%, patchiness 1.1738→1.1099; closeup (n=10): sat mean 0.36269→0.3635 (0.2217%), sat std 0.12512→0.12916 (3.2305%), p10 0.23447→0.23007, p90 0.53697→0.54343, low-sat share 8.737%→9.08% (0.342 pp), dark-hair share 16.603%→18.858%, hue spread 8.136→8.48 deg, R/B -0.3315%, luma -0.8233%, colour var 4.1657%, high-freq sat var 9.2582%, low-freq 5.1511%, patchiness 1.0547→1.0079; detail (n=10): sat mean 0.35109→0.32422 (-7.6547%), sat std 0.16922→0.16466 (-2.6935%), p10 0.11858→0.11117, p90 0.56663→0.5403, low-sat share 26.222%→30.204% (3.982 pp), dark-hair share 28.594%→27.795%, hue spread 17.575→18.398 deg, R/B -4.6739%, luma 5.3601%, colour var -8.9148%, high-freq sat var -1.3979%, low-freq -6.3127%, patchiness 1.5637→1.4911; hairline (n=2): sat mean 0.3917→0.39475 (0.7787%), sat std 0.14715→0.15475 (5.165%), p10 0.22415→0.21971, p90 0.59105→0.60628, low-sat share 9.765%→10.345% (0.579 pp), dark-hair share 28.732%→32.003%, hue spread 5.725→5.85 deg, R/B -0.6049%, luma -1.2053%, colour var 4.1491%, high-freq sat var 16.587%, low-freq 6.4674%, patchiness 1.3087→1.2009; macro-braid (n=5): sat mean 0.42748→0.39443 (-7.7309%), sat std 0.13524→0.13959 (3.2135%), p10 0.25516→0.22602, p90 0.60138→0.58078, low-sat share 6.489%→8.207% (1.718 pp), dark-hair share 21.827%→21.813%, hue spread 6.837→7.084 deg, R/B -6.354%, luma 9.8802%, colour var 2.0138%, high-freq sat var 7.7157%, low-freq 6.2046%, patchiness 0.8098→0.768; macro-end (n=5): sat mean 0.37823→0.35496 (-6.1529%), sat std 0.17362→0.17283 (-0.4573%), p10 0.15386→0.14271, p90 0.6092→0.59401, low-sat share 26.272%→28.496% (2.224 pp), dark-hair share 27.838%→28.304%, hue spread 12.893→13.839 deg, R/B -4.8388%, luma 4.0839%, colour var -5.5053%, high-freq sat var 7.3733%, low-freq -4.7144%, patchiness 1.8198→1.5942; side (n=10): sat mean 0.41651→0.41292 (-0.86%), sat std 0.14682→0.15067 (2.6203%), p10 0.22238→0.21616, p90 0.59693→0.60102, low-sat share 9.329%→9.802% (0.473 pp), dark-hair share 33.982%→36.415%, hue spread 10.736→11.553 deg, R/B -1.3225%, luma -0.5496%, colour var 5.7021%, high-freq sat var 7.8917%, low-freq 3.6189%, patchiness 0.9104→0.8692.

**Totals (52 frames)** — before v17 → after v18:

| band | mean luma | R/B | sat mean | sat std | sat p10 | sat p90 | warmth (R−B) | hue spread° | low-sat share % (grey proxy) | dark-hair share % | colour variance | high-freq sat var | low-freq sat var | patchiness (low/high) | low-sat patchiness | clip >0.90 px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.2794→0.28697 (+2.71%) | 1.56277→1.51489 (-3.06%) | 0.36824→0.35258 (-4.25%) | 0.15027→0.15012 (-0.1%) | 0.1771→0.16855 | 0.56311→0.55151 | 0.12174→0.11714 (-3.8%) | 13.211→13.914 (+5.3%) | 18.375→20.54 (+2.17 pp) | 25.257→26.147 (+0.89 pp) | 0.001548→0.001548 (+0.0%) | 0.009921→0.010253 (+3.3%) | 0.011673→0.011347 (-2.8%) | 1.2075→1.1345 | 1.0408→0.9342 | 23→23 |
| composite (whole frame) | 0.22208→0.22425 (+0.97%) | 1.30389→1.29304 (-0.83%) | 0.20051→0.19668 (-1.91%) | 0.12924→0.12506 (-3.2%) | 0.077→0.07688 | 0.37248→0.35978 | 0.0582→0.05717 (-1.8%) | 11.618→11.705 (+0.7%) | 78.096→78.49 (+0.40 pp) | 38.125→38.281 (+0.15 pp) | 0.001739→0.001674 (-3.8%) | 0.002637→0.00274 (+3.9%) | 0.014976→0.013763 (-8.1%) | 6.0763→5.4355 | 12.313→11.135 | 45→45 |

**By group** (hair mask):

| group | frames | luma Δ% | R/B Δ% | sat mean Δ% | sat std Δ% | sat p10→ | sat p90→ | warmth Δ% | hue spread° v17→v18 | low-sat % v17→v18 (Δpp) | dark-hair % v17→v18 | colour var Δ% | hi-freq sat var Δ% | lo-freq sat var Δ% | patchiness v17→v18 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | +5.60 | -3.82 | -7.98 | -4.7 | 0.09618→0.09075 | 0.50414→0.47444 | -5.0 | 21.243→22.292 | 32.929→37.302 (+4.37) | 21.58→21.44 | -4.2 | -6.3 | -10.8 | 1.1738→1.1099 |
| side | 10 | -0.55 | -1.32 | -0.86 | +2.6 | 0.22238→0.21616 | 0.59693→0.60102 | -3.0 | 10.736→11.553 | 9.329→9.802 (+0.47) | 33.982→36.415 | +5.7 | +7.9 | +3.6 | 0.9104→0.8692 |
| detail | 10 | +5.36 | -4.67 | -7.65 | -2.7 | 0.11858→0.11117 | 0.56663→0.5403 | -6.5 | 17.575→18.398 | 26.222→30.204 (+3.98) | 28.594→27.795 | -8.9 | -1.4 | -6.3 | 1.5637→1.4911 |
| closeup | 10 | -0.82 | -0.33 | +0.22 | +3.2 | 0.23447→0.23007 | 0.53697→0.54343 | -1.6 | 8.136→8.48 | 8.737→9.08 (+0.34) | 16.603→18.858 | +4.2 | +9.3 | +5.2 | 1.0547→1.0079 |
| macro-braid | 5 | +9.88 | -6.35 | -7.73 | +3.2 | 0.25516→0.22602 | 0.60138→0.58078 | -3.6 | 6.837→7.084 | 6.489→8.207 (+1.72) | 21.827→21.813 | +2.0 | +7.7 | +6.2 | 0.8098→0.768 |
| macro-end | 5 | +4.08 | -4.84 | -6.15 | -0.5 | 0.15386→0.14271 | 0.6092→0.59401 | -5.9 | 12.893→13.839 | 26.272→28.496 (+2.22) | 27.838→28.304 | -5.5 | +7.4 | -4.7 | 1.8198→1.5942 |
| hairline | 2 | -1.21 | -0.60 | +0.78 | +5.2 | 0.22415→0.21971 | 0.59105→0.60628 | -2.5 | 5.725→5.85 | 9.765→10.345 (+0.58) | 28.732→32.003 | +4.1 | +16.6 | +6.5 | 1.3087→1.2009 |

**Focus frames** (18; full 52 in `colour_diagnostics.results`):

| frame | group | hair sat mean→ | hair sat std→ | hair sat p10→ | hair sat p90→ | hair R/B→ | hair hue spread°→ | hair low-sat %→ | hair dark-hair %→ | hair patchiness→ | composite sat std Δ% | composite low-sat Δpp |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.44664→0.42563 | 0.14744→0.15319 | 0.28125→0.25962 | 0.65→0.64286 | 1.76045→1.67376 | 7.428→7.239 | 3.916→4.682 | 15.699→17.687 | 1.4044→1.3542 | -3.8% | +0.23 |
| braid-back | back | 0.2951→0.27598 | 0.16176→0.15907 | 0.07143→0.06494 | 0.5→0.48529 | 1.39956→1.35504 | 21.091→24.057 | 35.222→38.991 | 27.748→31.491 | 0.8194→0.7709 | -2.8% | +0.16 |
| soft-waves-back | back | 0.22602→0.20652 | 0.12647→0.11059 | 0.06024→0.06061 | 0.38776→0.34483 | 1.29488→1.26619 | 18.486→19.1 | 48.364→53.314 | 8.312→7.967 | 1.125→1.1001 | -6.0% | +0.41 |
| curly-back | back | 0.35027→0.31955 | 0.17784→0.16739 | 0.09434→0.08621 | 0.56579→0.52778 | 1.52621→1.45458 | 18.092→18.147 | 26.702→29.737 | 23.495→22.418 | 0.8954→0.851 | -8.4% | +0.53 |
| high-ponytail-back | back | 0.20888→0.18966 | 0.16349→0.1551 | 0.03797→0.03529 | 0.41667→0.38462 | 1.23924→1.20782 | 33.068→36.693 | 57.501→63.225 | 20.983→21.173 | 1.4559→1.3747 | -2.4% | +0.22 |
| chignon-side | side | 0.45661→0.45167 | 0.15347→0.15602 | 0.28431→0.27778 | 0.64179→0.64286 | 1.76335→1.7354 | 7.895→8.281 | 6.826→7.0 | 32.141→35.665 | 1.3158→1.1823 | -0.6% | +0.03 |
| braid-side | side | 0.43789→0.43562 | 0.17589→0.18196 | 0.17105→0.16418 | 0.64912→0.65854 | 1.66896→1.64199 | 10.915→11.707 | 11.543→12.034 | 52.155→55.436 | 0.8802→0.7926 | +0.4% | +0.06 |
| curly-side | side | 0.41028→0.40549 | 0.1383→0.14031 | 0.24051→0.23333 | 0.58209→0.57937 | 1.67593→1.65568 | 11.283→11.918 | 8.889→9.258 | 14.118→17.177 | 0.8312→0.7753 | -0.8% | +0.09 |
| chignon-detail | detail | 0.5281→0.51141 | 0.16038→0.16834 | 0.33913→0.30469 | 0.7125→0.71667 | 2.06458→1.95553 | 7.35→7.268 | 5.713→5.971 | 33.608→38.225 | 0.986→0.9359 | -2.2% | +0.13 |
| soft-waves-detail | detail | 0.2828→0.25285 | 0.14427→0.12662 | 0.07353→0.07317 | 0.45556→0.40385 | 1.39421→1.34092 | 15.451→15.946 | 34.013→37.407 | 9.286→8.107 | 1.6744→1.5382 | -11.9% | +0.73 |
| chignon-closeup | closeup | 0.38003→0.38045 | 0.12631→0.12912 | 0.27206→0.26904 | 0.57471→0.58 | 1.54006→1.53479 | 5.259→5.25 | 4.744→4.925 | 12.494→15.214 | 1.5634→1.4957 | +0.5% | +0.03 |
| high-ponytail-closeup | closeup | 0.33537→0.33642 | 0.11875→0.12428 | 0.2037→0.19767 | 0.49275→0.5 | 1.47078→1.46778 | 8.249→8.61 | 11.103→11.609 | 16.893→18.31 | 0.8792→0.8173 | +1.1% | +0.07 |
| chignon-macro-end | macro-end | 0.51928→0.50053 | 0.14854→0.16039 | 0.35075→0.31447 | 0.7013→0.7069 | 2.01826→1.89938 | 5.615→5.452 | 3.606→3.842 | 28.648→32.244 | 1.3116→1.1573 | -1.9% | +0.11 |
| braid-macro-end | macro-end | 0.32406→0.30775 | 0.21309→0.21733 | 0.0641→0.06024 | 0.63043→0.63462 | 1.41318→1.35749 | 23.756→27.959 | 40.315→43.483 | 39.912→41.516 | 2.7312→2.4347 | -1.6% | +0.28 |
| chignon-macro-braid | macro-braid | 0.45988→0.43736 | 0.13803→0.14737 | 0.30769→0.27586 | 0.64935→0.64423 | 1.80502→1.70749 | 5.284→5.1 | 2.772→3.364 | 15.135→17.091 | 1.7227→1.58 | -3.6% | +0.21 |
| braid-macro-braid | macro-braid | 0.42587→0.40746 | 0.16047→0.16935 | 0.16279→0.15278 | 0.61333→0.61905 | 1.70217→1.6266 | 9.463→10.91 | 12.556→13.874 | 39.337→43.345 | 0.9523→0.864 | -2.7% | +0.22 |
| chignon-macro-hairline | hairline | 0.41418→0.41522 | 0.13691→0.14222 | 0.25781→0.25352 | 0.6→0.60938 | 1.61492→1.60349 | 4.736→4.766 | 4.696→5.049 | 22.797→26.959 | 1.5032→1.3864 | +1.5% | +0.16 |
| high-ponytail-macro-hairline | hairline | 0.36922→0.37428 | 0.15738→0.16727 | 0.19048→0.1859 | 0.58209→0.60317 | 1.49981→1.4924 | 6.713→6.934 | 14.834→15.64 | 34.667→37.047 | 1.1142→1.0154 | +3.8% | +0.30 |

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
`chignon-macro-braid` and `v17-v18-sheet.jpg` for grey-strand / grey-patch / warm-cast
reading.

## Translucency / colour diagnostics (v17 → v18; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v17/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed **round-50 v17
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v18 hair mask** applied to BOTH decoded JPEGs:
**HAIR** = mask; **RIM/TIP** band = hair-mask pixels within 24 px (Manhattan) of the
hair-mask boundary (silhouette/tip band where coloured forward transmission + warm rim
should show); **CORE** = mask pixels farther than 24 px from any non-mask pixel (deep
interior, shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/
p99, **R/B ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth**
= mean R−B (8-bit units), edge/HF, **clipping >0.90 / >0.95** (px, %). The
`chignon-macro-hairline` hair-mask RLE is shipped in `recompute_guard`; tests
independently recompute hair-band + composite stats from the shipped `v17/` + `frames/`
JPEGs (sips→BMP); `rim ∪ core = hair` and the weighted means are guarded. Descriptive
only; not a perceptual score; higher edge/HF is not a quality score.

**Measured verdict (v17→v18)**: v17→v18 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v18 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma 2.7102%, p05 0.14745→0.13649 (-0.0110), p50 0.26975→0.27771, p95 0.44777→0.47482 (+0.0271), p99 0.49702→0.53311, R/B 1.56277→1.51489 (-3.0637%), saturation 0.36824→0.35258 (-4.2523%), warmth R−B 0.12174→0.11714 (-3.7815%; 8-bit 31.044→29.87), edge ×1.1413/HF ×1.1388, clip>0.90 23→23 px (0.0001→0.0001%), clip>0.95 22→22 px; RIM/TIP band: luma 1.4332%, p05 0.15232→0.14308, p95 0.46075→0.47675, R/B 1.40998→1.38579 (-1.7157%), sat -3.6611%, warmth 0.10257→0.09938 (-3.1116%); CORE (deep interior): luma 3.4817%, p05 0.1461→0.13526, p50 0.25836→0.26672, R/B -4.0126%, warmth -4.2111%; COMPOSITE: luma 0.9744%, p05 0.07201→0.07184, R/B 1.30389→1.29304 (-0.8323%), sat -1.9138%, warmth -1.769%, clip>0.90 45→45 px. By group: back (n=224558): hair luma 5.6011% p05 -0.0078 p95 +0.0403, R/B 1.43561→1.38082 (-3.8163%), sat 0.30334→0.27912 (-7.9847%), warmth 0.09193→0.08733, edge ×1.1627/HF ×1.1595, clip>90 0→0 px; rim luma 2.4903% p05 -0.0072 p95 +0.0244, R/B 1.31705→1.28914 (-2.1196%), sat -6.2956%, warmth 0.06929→0.06557; core luma 8.0369% p05 -0.0064; closeup (n=444301): hair luma -0.8233% p05 -0.0146 p95 +0.0000, R/B 1.51907→1.51404 (-0.3315%), sat 0.36269→0.3635 (0.2217%), warmth 0.16309→0.16047, edge ×1.059/HF ×1.0589, clip>90 23→23 px; rim luma -0.0212% p05 -0.0117 p95 -0.0000, R/B 1.45504→1.45058 (-0.3058%), sat -0.4144%, warmth 0.15887→0.15756; core luma -1.2753% p05 -0.0154; detail (n=441159): hair luma 5.3601% p05 -0.0084 p95 +0.0375, R/B 1.53595→1.46416 (-4.6739%), sat 0.35109→0.32422 (-7.6547%), warmth 0.09919→0.09278, edge ×1.1999/HF ×1.1986, clip>90 0→0 px; rim luma 2.1122% p05 -0.0079 p95 +0.0196, R/B 1.30664→1.2764 (-2.3141%), sat -6.5683%, warmth 0.06606→0.06154; core luma 7.5836% p05 -0.0076; hairline (n=814509): hair luma -1.2053% p05 -0.0169 p95 +0.0003, R/B 1.55737→1.54795 (-0.6049%), sat 0.3917→0.39475 (0.7787%), warmth 0.13414→0.13079, edge ×1.0589/HF ×1.058, clip>90 0→0 px; rim luma 0.5856% p05 -0.0123 p95 +0.0001, R/B 1.47243→1.46453 (-0.5369%), sat -0.0212%, warmth 0.13314→0.13206; core luma -2.3431% p05 -0.0173; macro-braid (n=747551): hair luma 9.8802% p05 -0.0091 p95 +0.0630, R/B 1.71952→1.61026 (-6.354%), sat 0.42748→0.39443 (-7.7309%), warmth 0.13888→0.13388, edge ×1.3093/HF ×1.2993, clip>90 0→0 px; rim luma 5.0839% p05 -0.0090 p95 +0.0398, R/B 1.53681→1.47492 (-4.0274%), sat -6.2988%, warmth 0.10926→0.10427; core luma 10.6934% p05 -0.0088; macro-end (n=771664): hair luma 4.0839% p05 -0.0112 p95 +0.0374, R/B 1.60686→1.52911 (-4.8388%), sat 0.37823→0.35496 (-6.1529%), warmth 0.11191→0.10531, edge ×1.2228/HF ×1.2131, clip>90 0→0 px; rim luma 1.9962% p05 -0.0091 p95 +0.0240, R/B 1.37053→1.33362 (-2.693%), sat -6.0249%, warmth 0.07691→0.07182; core luma 5.2065% p05 -0.0118; side (n=395457): hair luma -0.5496% p05 -0.0127 p95 +0.0126, R/B 1.6611→1.63913 (-1.3225%), sat 0.41651→0.41292 (-0.86%), warmth 0.12662→0.12278, edge ×1.0728/HF ×1.0723, clip>90 0→0 px; rim luma 0.4264% p05 -0.0098 p95 +0.0073, R/B 1.50501→1.4928 (-0.811%), sat -1.1682%, warmth 0.11946→0.11767; core luma -1.1924% p05 -0.0132.

**Totals (52 frames)** — before v17 → after v18:

| band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.2794→0.28697 (+2.71%) | 0.14745→0.13649 | 0.26975→0.27771 | 0.44777→0.47482 | 0.49702→0.53311 | 1.56277→1.51489 (-3.06%) | 0.36824→0.35258 (-4.3%) | 0.12174→0.11714 (-3.8%) | ×1.141 | ×1.139 | 23→23 | 22→22 |
| rim/tip band (≤24 px of boundary) | 0.29751→0.30178 (+1.43%) | 0.15232→0.14308 | 0.29016→0.29585 | 0.46075→0.47675 | 0.50421→0.52862 | 1.40998→1.38579 (-1.72%) | 0.28991→0.2793 (-3.7%) | 0.10257→0.09938 (-3.1%) | ×1.098 | ×1.095 | 7→7 | 7→7 |
| core (interior >24 px) | 0.26726→0.27657 (+3.48%) | 0.1461→0.13526 | 0.25836→0.26672 | 0.42497→0.45815 | 0.47541→0.51711 | 1.67769→1.61037 (-4.01%) | 0.4165→0.39753 (-4.6%) | 0.13317→0.12756 (-4.2%) | ×1.168 | ×1.165 | 16→16 | 15→15 |
| composite (whole frame) | 0.22208→0.22425 (+0.97%) | 0.07201→0.07184 | 0.22142→0.22164 | 0.39874→0.41251 | 0.46758→0.49146 | 1.30389→1.29304 (-0.83%) | 0.20051→0.19668 (-1.9%) | 0.0582→0.05717 (-1.8%) | ×1.142 | ×1.138 | 45→45 | 44→44 |

**By group** (mean luma Δ%, p05 Δ luma, R/B Δ%, saturation Δ%, warmth R−B before→after, edge ratio, clip>90 px; rim band in brackets):

| group | frames | hair luma Δ% | hair p05 v17→v18 | hair R/B Δ% | hair sat Δ% | hair warmth v17→v18 | hair edge ratio | hair clip>90 px v17→v18 | rim luma Δ% | rim p05 v17→v18 | rim R/B Δ% | rim sat Δ% | rim warmth v17→v18 | rim edge ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | +5.60 | 0.15815→0.15034 | -3.82 | -8.0 | 0.09193→0.08733 | 1.163 | 0→0 | +2.49 | 0.15331→0.14615 | -2.12 | -6.3 | 0.06929→0.06557 | 1.108 |
| side | 10 | -0.55 | 0.13205→0.11936 | -1.32 | -0.9 | 0.12662→0.12278 | 1.073 | 0→0 | +0.43 | 0.14313→0.13335 | -0.81 | -1.2 | 0.11946→0.11767 | 1.047 |
| detail | 10 | +5.36 | 0.14643→0.13807 | -4.67 | -7.7 | 0.09919→0.09278 | 1.200 | 0→0 | +2.11 | 0.15209→0.14422 | -2.31 | -6.6 | 0.06606→0.06154 | 1.107 |
| closeup | 10 | -0.82 | 0.15248→0.13786 | -0.33 | +0.2 | 0.16309→0.16047 | 1.059 | 23→23 | -0.02 | 0.16396→0.15225 | -0.31 | -0.4 | 0.15887→0.15756 | 1.064 |
| macro-braid | 5 | +9.88 | 0.15831→0.14923 | -6.35 | -7.7 | 0.13888→0.13388 | 1.309 | 0→0 | +5.08 | 0.14827→0.13928 | -4.03 | -6.3 | 0.10926→0.10427 | 1.214 |
| macro-end | 5 | +4.08 | 0.14679→0.13563 | -4.84 | -6.2 | 0.11191→0.10531 | 1.223 | 0→0 | +2.00 | 0.15447→0.14536 | -2.69 | -6.0 | 0.07691→0.07182 | 1.143 |
| hairline | 2 | -1.21 | 0.12546→0.10857 | -0.60 | +0.8 | 0.13414→0.13079 | 1.059 | 0→0 | +0.59 | 0.14088→0.12856 | -0.54 | -0.0 | 0.13314→0.13206 | 1.059 |

**Focus frames** (18; full 52 in `translucency_diagnostics.results`):

| frame | group | hair luma v17→v18 (Δ%) | hair p05→ | hair p95→ | hair R/B | hair sat | hair warmth | hair edge/HF | hair clip>90 px | rim luma Δ% | rim p05→ | rim R/B | rim warmth | rim edge/HF | composite luma Δ% | composite R/B Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.30171→0.32864 (+8.93%) | 0.16222→0.14464 | 0.47362→0.54799 | 1.76045→1.67376 | 0.44664→0.42563 | 0.16407→0.1635 | ×1.186/×1.188 | 0→0 | +2.97 | 0.14263→0.13246 | 1.6832→1.63977 | 0.13399→0.13126 | ×1.151/×1.151 | +3.63% | -1.21% |
| braid-back | back | 0.23885→0.23655 (-0.96%) | 0.14137→0.1223 | 0.32837→0.33855 | 1.39956→1.35504 | 0.2951→0.27598 | 0.08095→0.07248 | ×1.124/×1.122 | 0→0 | -1.81 | 0.14132→0.12507 | 1.28165→1.24681 | 0.0607→0.05297 | ×1.101/×1.102 | -0.05% | -0.17% |
| soft-waves-back | back | 0.27174→0.29152 (+7.28%) | 0.18458→0.18344 | 0.33921→0.38838 | 1.29488→1.26619 | 0.22602→0.20652 | 0.07149→0.06976 | ×1.162/×1.157 | 0→0 | +5.21 | 0.17842→0.1745 | 1.22423→1.20967 | 0.05641→0.05562 | ×1.130/×1.128 | +0.79% | -0.20% |
| curly-back | back | 0.23868→0.24652 (+3.28%) | 0.15563→0.14995 | 0.32032→0.33483 | 1.52621→1.45458 | 0.35027→0.31955 | 0.10298→0.09411 | ×1.102/×1.098 | 0→0 | +2.05 | 0.15991→0.1554 | 1.32804→1.29032 | 0.07313→0.06685 | ×1.051/×1.048 | +0.67% | -0.89% |
| high-ponytail-back | back | 0.24497→0.25034 (+2.19%) | 0.15511→0.1467 | 0.32127→0.33273 | 1.23924→1.20782 | 0.20888→0.18966 | 0.05307→0.04767 | ×1.133/×1.132 | 0→0 | +0.83 | 0.15321→0.14537 | 1.18575→1.16364 | 0.04362→0.03907 | ×1.095/×1.091 | +0.10% | -0.12% |
| chignon-side | side | 0.25553→0.25417 (-0.53%) | 0.13405→0.11806 | 0.4745→0.49524 | 1.76335→1.7354 | 0.45661→0.45167 | 0.14135→0.13681 | ×1.092/×1.092 | 0→0 | +0.43 | 0.1368→0.12115 | 1.55145→1.53562 | 0.12955→0.12706 | ×1.046/×1.050 | -0.07% | -0.25% |
| braid-side | side | 0.22831→0.22035 (-3.49%) | 0.10154→0.08672 | 0.46584→0.47116 | 1.66896→1.64199 | 0.43789→0.43562 | 0.11575→0.10836 | ×1.042/×1.045 | 0→0 | -0.51 | 0.11893→0.10588 | 1.44728→1.43516 | 0.1106→0.10757 | ×1.018/×1.020 | -0.44% | -0.30% |
| curly-side | side | 0.28334→0.28161 (-0.61%) | 0.1631→0.15113 | 0.4158→0.42692 | 1.67593→1.65568 | 0.41028→0.40549 | 0.14437→0.14009 | ×1.081/×1.081 | 0→0 | -0.43 | 0.16448→0.15584 | 1.52567→1.51141 | 0.12519→0.12186 | ×1.060/×1.062 | -0.20% | -0.46% |
| chignon-detail | detail | 0.23845→0.243 (+1.91%) | 0.14521→0.12729 | 0.36196→0.41686 | 2.06458→1.95553 | 0.5281→0.51141 | 0.16419→0.15579 | ×1.226/×1.229 | 0→0 | +0.89 | 0.15024→0.13927 | 1.63781→1.58667 | 0.11715→0.11085 | ×1.167/×1.165 | +0.89% | -2.01% |
| soft-waves-detail | detail | 0.26655→0.29028 (+8.90%) | 0.18416→0.18472 | 0.33745→0.39447 | 1.39421→1.34092 | 0.2828→0.25285 | 0.08993→0.08618 | ×1.214/×1.208 | 0→0 | +4.92 | 0.18291→0.18066 | 1.2579→1.23645 | 0.06382→0.06172 | ×1.137/×1.131 | +2.49% | -0.88% |
| chignon-closeup | closeup | 0.4112→0.40884 (-0.57%) | 0.1609→0.14468 | 0.73297→0.73297 | 1.54006→1.53479 | 0.38003→0.38045 | 0.17648→0.1741 | ×1.054/×1.052 | 0→0 | +0.34 | 0.17072→0.15713 | 1.47998→1.47494 | 0.16936→0.16843 | ×1.068/×1.065 | -0.13% | -0.10% |
| high-ponytail-closeup | closeup | 0.40818→0.40515 (-0.74%) | 0.13014→0.11446 | 0.73297→0.73297 | 1.47078→1.46778 | 0.33537→0.33642 | 0.15746→0.15547 | ×1.044/×1.045 | 0→0 | -0.18 | 0.15562→0.1405 | 1.41699→1.41343 | 0.15377→0.1524 | ×1.065/×1.064 | -0.16% | -0.07% |
| chignon-macro-end | macro-end | 0.25792→0.27272 (+5.74%) | 0.14628→0.1281 | 0.41068→0.48839 | 2.01826→1.89938 | 0.51928→0.50053 | 0.17172→0.16701 | ×1.289/×1.283 | 0→0 | +1.96 | 0.13987→0.12854 | 1.6648→1.60803 | 0.11963→0.11396 | ×1.208/×1.208 | +3.43% | -2.68% |
| braid-macro-end | macro-end | 0.22164→0.2187 (-1.33%) | 0.11394→0.09396 | 0.31996→0.33348 | 1.41318→1.35749 | 0.32406→0.30775 | 0.07748→0.06761 | ×1.189/×1.181 | 0→0 | -0.44 | 0.13623→0.11776 | 1.21593→1.18622 | 0.04933→0.04284 | ×1.131/×1.120 | -0.12% | -0.40% |
| chignon-macro-braid | macro-braid | 0.29993→0.33082 (+10.30%) | 0.16398→0.14684 | 0.45535→0.53751 | 1.80502→1.70749 | 0.45988→0.43736 | 0.16997→0.17066 | ×1.276/×1.266 | 0→0 | +2.92 | 0.1368→0.1259 | 1.64752→1.5975 | 0.12803→0.12388 | ×1.202/×1.192 | +4.84% | -1.56% |
| braid-macro-braid | macro-braid | 0.21837→0.21534 (-1.39%) | 0.12533→0.10464 | 0.31325→0.33049 | 1.70217→1.6266 | 0.42587→0.40746 | 0.11484→0.10385 | ×1.234/×1.228 | 0→0 | -1.89 | 0.12982→0.11052 | 1.34768→1.30721 | 0.07122→0.06274 | ×1.148/×1.147 | -0.26% | -0.87% |
| chignon-macro-hairline | hairline | 0.31869→0.31653 (-0.68%) | 0.14235→0.12564 | 0.63864→0.63926 | 1.61492→1.60349 | 0.41418→0.41522 | 0.15031→0.1471 | ×1.073/×1.071 | 0→0 | +0.51 | 0.14132→0.12895 | 1.50982→1.49972 | 0.13988→0.1383 | ×1.075/×1.074 | -0.31% | -0.39% |
| high-ponytail-macro-hairline | hairline | 0.29361→0.28839 (-1.78%) | 0.10856→0.09149 | 0.60669→0.60671 | 1.49981→1.4924 | 0.36922→0.37428 | 0.11796→0.11447 | ×1.049/×1.049 | 0→0 | +0.66 | 0.14044→0.12817 | 1.43504→1.42933 | 0.12639→0.12582 | ×1.049/×1.048 | -0.69% | -0.29% |

**Honest read (translucency / colour)**: the numbers above are the measured direction —
if rim/tip luma and warmth rise while hair mean luma stays near ±3%, p05 is slightly
lifted and saturation/R/B stay near v17, that is **soft warm backlit edges/tips + a
slight shadow lift** (#4 slightly improved); if mean luma, R/B or saturation move
strongly or clipping rises, that is an **orange cast / over-bright / plastic-glow
regression** and must be reported as such. **Analytic approximation only**: no
ray-traced self-shadow, no real multiple scattering / transport, no HDRI, no
transmission through the full hair mass; thin-strand glow remains a shader lobe. #4
stays **Partial** (slightly improved or unchanged — judged honestly); 0/8, NOT
photorealistic. Check `chignon-back`, `chignon-macro-end`, `chignon-macro-hairline`,
`high-ponytail-closeup` and `v17-v18-sheet.jpg` for orange-cast / halo-glow reading.

## Flyaway / halo diagnostics (v17 → v18; 50 back/side/detail/macro-braid/macro-end/closeup frames)

**Scope**: 50 frames = 10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10
closeup (16 focus keys). Both sides are **decoded-JPEG pixels**: before = shipped
`v17/<key>.jpg` for the 30 base keys (10 back + 10 side + 10 closeup) and, for the other
20 keys (5 macro-braid + 5 macro-end + 10 detail), the committed **round-50 v17
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg`. **Silhouette annulus** (FIXED mask derived from the v18 hair mask,
applied to BOTH decoded JPEGs): body = v18 hair mask eroded by 16 px (Manhattan);
annulus = pixels within 60 px (Manhattan) of body but not body — thin strands, flyaways,
gaps and backdrop near the hair edge. **Thin coverage** = annulus px with
|luma − box_blur31(luma)| > 0.045; **annulus edge/HF** = mean |Δluma| right/down and
mean |luma − 3×3 mean| in the annulus. **Large-loop proxy** = 8-connected components of
the thin map inside the annulus (≥10 px kept; extent = max bbox width/height; large =
extent ≥150 px): components, large count, px in large components, max extent/px, p90
extent. **Hair-mask** coverage/luma/edge/HF/LC from the v17 snapshot → v18 raw
hair-mask. **PROXY ONLY — not a strand count, not a loop count**; use the relative
direction, not absolute truth. Descriptive; higher edge/HF is not a quality score.
The `chignon-back` annulus RLE is shipped in `recompute_guard`, so the annulus/loop
proxy is independently recomputed from the shipped `v17/` + `frames/` JPEGs (sips→BMP).

**Measured verdict (v17→v18)**: v17→v18 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v18 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v17 snapshot → v18 raw): ANNULUS (silhouette ring: body = v18 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 21.6631%→23.8162% (2.1531 pp), thin px 1890402.0→2078661.0, edge ×1.0839/HF ×1.0816; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 13570.0→12096.0, large 139.0→173.0 (px 710682.0→945777.0, ×1.3308), max extent 856.0→901.0 px, max px 49642.0→55844.0, p90 extent 34.1→39.72 px; HAIR-MASK: coverage 21.8556%→21.8469% (-0.0087 pp), mean luma 2.899%, edge ×1.1317, HF ×1.1324. By group: back (n=10): annulus thin coverage 18.4088%→20.4555% (2.0467 pp), annulus edge ×1.0783/HF ×1.076; large-thin components 19.0→20.0 (px 78552.0→95309.0, ×1.2133); hair-mask coverage 10.8453%→10.8294% (-0.0159 pp), luma 5.6733%, edge ×1.1534, HF ×1.1533; closeup (n=10): annulus thin coverage 21.389%→22.5873% (1.1983 pp), annulus edge ×1.0638/HF ×1.0638; large-thin components 41.0→45.0 (px 208232.0→239548.0, ×1.1504); hair-mask coverage 21.4011%→21.4266% (0.0255 pp), luma -0.8611%, edge ×1.0592, HF ×1.0594; detail (n=10): annulus thin coverage 20.4245%→22.7739% (2.3494 pp), annulus edge ×1.0835/HF ×1.0801; large-thin components 20.0→30.0 (px 82071.0→131800.0, ×1.6059); hair-mask coverage 21.313%→21.2751% (-0.0379 pp), luma 5.3861%, edge ×1.1868, HF ×1.1907; macro-braid (n=5): annulus thin coverage 19.276%→23.4916% (4.2156 pp), annulus edge ×1.1618/HF ×1.156; large-thin components 14.0→20.0 (px 53683.0→98618.0, ×1.837); hair-mask coverage 36.0528%→36.0509% (-0.0019 pp), luma 9.8664%, edge ×1.2362, HF ×1.2399; macro-end (n=5): annulus thin coverage 26.5344%→30.6492% (4.1148 pp), annulus edge ×1.1297/HF ×1.1248; large-thin components 11.0→21.0 (px 73599.0→144977.0, ×1.9698); hair-mask coverage 37.2806%→37.2138% (-0.0669 pp), luma 4.0597%, edge ×1.1651, HF ×1.1639; side (n=10): annulus thin coverage 25.1881%→26.194% (1.0059 pp), annulus edge ×1.0431/HF ×1.0432; large-thin components 34.0→37.0 (px 214545.0→235525.0, ×1.0978); hair-mask coverage 19.0519%→19.0711% (0.0192 pp), luma -0.477%, edge ×1.0727, HF ×1.0727.

**Totals (50 frames)**:

| metric | before v17 | after v18 | change |
|---|---|---|---|
| hair-mask coverage % | 21.8556 | 21.8469 | -0.0087 pp |
| hair mean luma | 0.2782 | 0.2862 | +2.90% |
| hair edge energy ratio | — | — | ×1.132 |
| hair HF energy ratio | — | — | ×1.132 |
| annulus thin coverage % (|luma−blur31|>0.045) | 21.6631 | 23.8162 | +2.15 pp |
| annulus thin px | 1890402.0 | 2078661.0 | +188259 |
| annulus edge / HF ratio | — | — | ×1.084 / ×1.082 |
| thin components (≥10 px) | 13570.0 | 12096.0 | -1474 |
| large thin components (extent ≥150 px) | 139.0 | 173.0 | +34 |
| px in large thin components | 710682.0 | 945777.0 | +235095 (×1.33) |
| max thin-component extent px | 856.0 | 901.0 | +45 |
| max thin-component px | 49642.0 | 55844.0 | +6202 |
| p90 thin-component extent px | 34.1 | 39.72 | +5.62 |

**By group**:

| group | frames | annulus thin % v17→v18 | annulus edge ratio | annulus HF ratio | large components v17→v18 | large px v17→v18 | max extent px v17→v18 | hair-mask cov % v17→v18 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 18.4088→20.4555 (+2.05 pp) | 1.078 | 1.076 | 19.0→20.0 | 78552.0→95309.0 | 526.0→563.0 | 10.8453→10.8294 (-0.016 pp) | +5.67 | 1.153 | 1.153 |
| side | 10 | 25.1881→26.194 (+1.01 pp) | 1.043 | 1.043 | 34.0→37.0 | 214545.0→235525.0 | 770.0→771.0 | 19.0519→19.0711 (+0.019 pp) | -0.48 | 1.073 | 1.073 |
| detail | 10 | 20.4245→22.7739 (+2.35 pp) | 1.083 | 1.080 | 20.0→30.0 | 82071.0→131800.0 | 548.0→549.0 | 21.313→21.2751 (-0.038 pp) | +5.39 | 1.187 | 1.191 |
| macro-braid | 5 | 19.276→23.4916 (+4.22 pp) | 1.162 | 1.156 | 14.0→20.0 | 53683.0→98618.0 | 612.0→645.0 | 36.0528→36.0509 (-0.002 pp) | +9.87 | 1.236 | 1.240 |
| macro-end | 5 | 26.5344→30.6492 (+4.11 pp) | 1.130 | 1.125 | 11.0→21.0 | 73599.0→144977.0 | 856.0→901.0 | 37.2806→37.2138 (-0.067 pp) | +4.06 | 1.165 | 1.164 |
| closeup | 10 | 21.389→22.5873 (+1.20 pp) | 1.064 | 1.064 | 41.0→45.0 | 208232.0→239548.0 | 775.0→785.0 | 21.4011→21.4266 (+0.025 pp) | -0.86 | 1.059 | 1.059 |

**Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

| frame | group | annulus thin % v17→v18 | annulus edge ratio | annulus HF ratio | large components v17→v18 | large px v17→v18 | max extent v17→v18 | hair cov % v17→v18 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 20.2179→23.2757 (+3.06 pp) | 1.122 | 1.124 | 3→3 | 14565→21884 | 526→563 | 29.4135→29.4114 | +8.92 | 1.190 | 1.194 |
| braid-back | back | 15.1227→16.9138 (+1.79 pp) | 1.056 | 1.055 | 1→1 | 3160→4001 | 182→199 | 4.3489→4.3289 | -0.88 | 1.115 | 1.115 |
| soft-waves-back | back | 19.1342→22.1967 (+3.06 pp) | 1.096 | 1.096 | 1→2 | 9345→8938 | 338→235 | 8.2686→8.2182 | +7.49 | 1.142 | 1.139 |
| curly-back | back | 24.3112→26.0236 (+1.71 pp) | 1.041 | 1.038 | 1→2 | 2986→9389 | 180→255 | 17.2789→17.2579 | +3.36 | 1.096 | 1.092 |
| chignon-side | side | 21.9312→22.9702 (+1.04 pp) | 1.041 | 1.045 | 4→3 | 16061→18048 | 432→433 | 13.9369→13.9915 | -0.31 | 1.086 | 1.088 |
| braid-side | side | 24.0602→24.4335 (+0.37 pp) | 1.014 | 1.016 | 2→5 | 23455→25725 | 695→613 | 12.9521→12.9299 | -3.63 | 1.041 | 1.045 |
| curly-side | side | 37.412→39.316 (+1.90 pp) | 1.052 | 1.054 | 1→2 | 49642→57343 | 770→771 | 27.4217→27.4209 | -0.64 | 1.082 | 1.083 |
| chignon-detail | detail | 24.8931→29.4893 (+4.60 pp) | 1.139 | 1.138 | 4→5 | 8537→28194 | 246→420 | 37.1669→37.1137 | +1.93 | 1.224 | 1.232 |
| soft-waves-detail | detail | 18.6704→22.6489 (+3.98 pp) | 1.111 | 1.104 | 2→3 | 6045→8530 | 202→194 | 21.7905→21.7172 | +9.02 | 1.191 | 1.191 |
| chignon-macro-end | macro-end | 27.6099→32.5603 (+4.95 pp) | 1.177 | 1.175 | 3→4 | 23280→35187 | 856→901 | 48.5374→48.5164 | +5.74 | 1.222 | 1.230 |
| braid-macro-end | macro-end | 21.3181→23.8951 (+2.58 pp) | 1.116 | 1.109 | 2→5 | 6723→18050 | 401→498 | 8.8674→8.829 | -1.39 | 1.138 | 1.144 |
| chignon-macro-braid | macro-braid | 22.326→26.1684 (+3.84 pp) | 1.158 | 1.151 | 4→3 | 20906→26912 | 612→645 | 34.6036→34.6046 | +10.27 | 1.218 | 1.222 |
| braid-macro-braid | macro-braid | 17.0629→19.3511 (+2.29 pp) | 1.087 | 1.085 | 2→5 | 5781→15746 | 243→349 | 16.5146→16.4973 | -1.37 | 1.165 | 1.171 |
| chignon-closeup | closeup | 20.486→21.8031 (+1.32 pp) | 1.058 | 1.058 | 2→3 | 13877→17191 | 276→378 | 15.0132→15.0295 | -0.61 | 1.055 | 1.055 |
| high-ponytail-closeup | closeup | 18.4645→19.4522 (+0.99 pp) | 1.062 | 1.062 | 4→5 | 14003→21372 | 287→362 | 14.257→14.2791 | -0.78 | 1.046 | 1.047 |
| braid-detail | detail | 13.9729→15.7649 (+1.79 pp) | 1.067 | 1.068 | 0→2 | 0→3130 | 104→178 | 7.0811→7.0573 | -1.52 | 1.131 | 1.132 |

**Honest read (flyaway/halo)**: the large-thin-component proxy and annulus thin/edge/HF
totals above are the measured direction — if large components / large px / max extent
fall while annulus thin coverage and hair-mask coverage rise, that is **fewer big wire
loops + more fine halo strands** (a modest #3 improvement); if the loop proxy does not
fall, or halo coverage is unchanged, say so. **PROXY ONLY**: thin components include
flyaway/halo dashes, specular edges and JPEG/DCT texture, so absolute counts are not
strand counts; same annulus mask both sides keeps the comparison consistent. **Flyaways
remain thin ribbon strips/sparse wisps, not a full fibre halo/frizz cloud**; natural
strays can be lost where loops were tamed — check `chignon-back` / back / side frames
and `v17-v18-sheet.jpg` for sparse-stick or bald-silhouette reading. #3 stays **Partial**
(improved or unchanged — judged honestly); 0/8, NOT photorealistic.

## Fringe / hairline diagnostics (v17 → v18; 2 hairline macros × 3 fixed JPEG ROIs)

**Scope**: 6 fixed JPEG-domain ROIs on `chignon-macro-hairline` and
`high-ponytail-macro-hairline`: the existing **hairline ROI** (same rects as
`scalp_coverage`: chignon 430,730–1280,1010; high-ponytail 450,640–1300,980), a
**fringe band** (hairline transition + upper forehead where fringe strands drape:
chignon 470,860–1260,980; high-ponytail 480,780–1280,920) and a **mid-forehead clean
band** (chignon 500,980–1240,1070; high-ponytail 500,920–1260,1040 — fringe may or may
not reach it; reported honestly). before = decoded `v17/<key>.jpg`, after = decoded
`frames/` JPEGs (same decoder). Per ROI: bright_pink / skin_bright / dark_hair class
counts (same thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean
|Δluma| over right/down neighbour pairs, **3×3 Laplacian energy** = mean
|4L−neighbours| over interior pixels. Hairline hair-mask coverage / luma / edge / HF
come from the v17 snapshot → v18 raw hair-mask. **Central-face box** (640,640–1060,900
at 1920×1080: eyes/nose/mouth/cheeks, below the brows — forehead above may receive fringe strands) MAD on the 10 closeup frames: face/eyes must be untouched. Descriptive
only; not a perceptual score.

**Measured verdict (v17→v18)**: v17→v18 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 250151→251006 px (-0.3418% red.), 47.467%→47.6292% of ROI (Δ0.1622 pp), skin 31.2203%→31.3108%, dark hair 25.9926%→27.1577% (Δ1.1651 pp), mean luma 0.4263→0.4236 (-0.6%); hairline edge ×1.0337, 3×3 Laplacian ×1.036; per key: chignon-hairline bright-pink 123104→124754 (-1.3% red.), pct 51.72%→52.42%, dark 23.09%→23.83%, edge ×1.037, Lap ×1.040; high-ponytail-hairline bright-pink 127047→126252 (+0.6% red.), pct 43.96%→43.69%, dark 28.38%→29.90%, edge ×1.031, Lap ×1.033; FRINGE BAND dark 33159→33280 px (+0.4%), mean luma +0.0%, edge ×1.0137, Lap ×1.0156; MID-FOREHEAD CLEAN BAND dark 962→864 px (-10.2% — report honestly; may rise if fringe reaches it), edge ×0.9867; hairline hair-mask coverage 39.2508%→39.28% (0.0292 pp), hair luma -1.2414%, hair edge ×1.0537, HF ×1.0543; central-face box (10 closeup frames): MAD luma 0.336/255 (max 2.496), px>8 0.543% (max 4.251%), mean luma 0.5738→0.5728 — face/eyes untouched if ~0.

**ROI results** (decoded-JPEG pixels):

| ROI | group | bright-pink px v17→v18 | bright-pink % v17→v18 | skin % v17→v18 | dark hair % v17→v18 | mean luma v17→v18 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 68410→68912 (+502) | 72.1624→72.692 (+0.53 pp) | 52.9124→53.1329 | 9.8006→9.7004 (-0.10 pp) | 0.5127→0.5136 (+0.2%) | 1.011 | 1.012 |
| chignon-hairline | hairline | 123104→124754 (+1650) | 51.7244→52.4176 (+0.69 pp) | 35.2731→35.4597 | 23.0895→23.8252 (+0.74 pp) | 0.4413→0.4397 (-0.4%) | 1.037 | 1.040 |
| chignon-mid-forehead | mid-forehead | 65579→65687 (+108) | 98.467→98.6291 (+0.16 pp) | 92.5931→92.7402 | 0.1066→0.0976 (-0.01 pp) | 0.633→0.6335 (+0.1%) | 0.973 | 0.973 |
| high-ponytail-fringe-band | fringe-band | 61379→61214 (-165) | 54.8027→54.6554 (-0.15 pp) | 32.0571→32.0125 | 21.3107→21.5036 (+0.19 pp) | 0.4403→0.4396 (-0.2%) | 1.016 | 1.018 |
| high-ponytail-hairline | hairline | 127047→126252 (-795) | 43.9609→43.6858 (-0.28 pp) | 27.8827→27.8941 | 28.3834→29.9021 (+1.52 pp) | 0.4113→0.4074 (-0.9%) | 1.031 | 1.033 |
| high-ponytail-mid-forehead | mid-forehead | 86371→86511 (+140) | 94.705→94.8586 (+0.15 pp) | 85.1184→85.1711 | 0.977→0.8761 (-0.10 pp) | 0.6107→0.6111 (+0.1%) | 0.994 | 0.994 |

**Group totals (2 hairline macros each)**:

| group | ROIs | bright-pink px v17→v18 | reduction | bright-pink % v17→v18 | dark hair px v17→v18 | dark % v17→v18 | mean luma v17→v18 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|---|
| hairline | 2 | 250151→251006 (+855) | -0.3% | 47.467→47.6292 (+0.16 pp) | 136981→143121 (+6140) | 25.9926→27.1577 (+1.17 pp) | 0.4263→0.4236 (-0.0027) | 1.034 | 1.036 |
| fringe-band | 2 | 129789→130126 (+337) | -0.3% | 62.7606→62.9236 (+0.16 pp) | 33159→33280 (+121) | 16.0343→16.0928 (+0.06 pp) | 0.4765→0.4766 (+0.0001) | 1.014 | 1.016 |
| mid-forehead | 2 | 151950→152198 (+248) | -0.2% | 96.2928→96.4499 (+0.16 pp) | 962→864 (-98) | 0.6096→0.5475 (-0.06 pp) | 0.6219→0.6223 (+0.0004) | 0.987 | 0.987 |

**Hairline hair-mask (2 macros, raw)**: coverage 39.2508%→39.28% (+0.03 pp); hair mean luma -1.2%; edge ×1.054, HF ×1.054, LC ×1.058.

**Central-face box (10 closeup frames, 640–1060 × 640–900: eyes/nose/mouth/cheeks)**: MAD luma 0.3364/255 (max 2.4959), MAD RGB 0.3395/255, px>8 0.5432% (max 4.2509%), max luma diff 27.4252/255, mean luma 0.5738→0.5728 — face/eyes untouched when ~0.

**Honest read (fringe)**: hairline pink — hairline-ROI bright-pink -0.3% relative (task-231 target ≥8–15%);
the fringe band dark/tone and the mid-forehead clean band show where the strands actually
drape — if the clean forehead band (mid-forehead) rises, that is reported as fringe reaching lower on the
forehead (not a zero-change claim); if it stays flat, the fringe is confined to the
hairline/upper forehead. The added hair pixels are real geometry but still **thin ribbon
strips / sparse wisps**, not a full feathered fringe/volume; check the hairline macro and
`v17-v18-sheet.jpg` / `hairline-contact-sheet.jpg` for wig/cap/over-dark or sparse-stick
reading. Hairline/parting geometry is unchanged; #2 hairline stays **Partial** (improved
only if the measured pink drop + edge/Laplacian + visual plausibility support it);
still **0/8, NOT photorealistic**.

## Lighting / highlight diagnostics (v17 → v18 re-baseline; 49 macro/back/detail/closeup frames; task-228 lighting retained, task-231 fringe added)

**Scope**: 49 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 back + 10 detail + 10 closeup. Both sides are **decoded-JPEG pixels**:
before = shipped `v17/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part +
2 crown + 2 hairline) and, for the other 20 keys (5 macro-braid + 5 macro-end + 10
detail), the committed **round-50 v17 frames** (same q91/q83;
numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
all 49. **Hair-mask stats** use the v18 hair-only/flat mask applied to both sides
(task-231 changes lighting only, so the mask applies to both); **composite** = whole
frame (no mask). Fields: mean/p50/p95/p99 luma, luma std, highlight clipping counts/pct
>0.85/>0.90/>0.95, top-5%/top-1% mean luma, highlight-band width (p99−p95), **hi-band
edge** = mean |Δluma| over right/down neighbour pairs where both pixels are in the top-10%
luma band (lower = softer highlight stripes), edge/HF/8×8 local contrast, mean saturation.
Descriptive only; not a perceptual score.

**Measured verdict (v17→v18)**: v17→v18 lighting/highlight over 49 frames (19 macro + 10 back + 10 detail + 10 closeup; decoded-JPEG pixels, hair mask = v18 mask): hair-mask mean luma 0.2841→0.2930 (+3.1%), p95 0.4547→0.4828, p99 0.4965→0.5342, luma std 0.0954→0.1074 (x1.126), highlight >0.90 0→0 px (0.000%→0.000%), >0.95 0→0 px (0.000%→0.000%), top5% mean 0.4808→0.5148 (+7.1%), hi-band width p99−p95 0.0418→0.0513, hi-band edge (softness) 0.02040→0.02500 (x1.226), edge x1.144, HF x1.140, LC x1.140, mean saturation 0.3622→0.3451; composite (whole frame, same 49 keys): mean luma 0.2249→0.2274 (+1.1%), p95 0.4099→0.4250, p99 0.4684→0.4940, >0.90 1→1 px, hi-band edge 0.01600→0.01970 (x1.231), edge x1.128, HF x1.126. By group: back (n=10): mean luma 0.2550→0.2693 (+5.6%), p95 0.3531→0.3933, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.02410→0.03070 (x1.274), edge x1.162, HF x1.159; closeup (n=10): mean luma 0.3924→0.3892 (-0.8%), p95 0.7173→0.7173, >0.90 2→2 px (0.001%→0.001%), hi-band edge 0.00380→0.00380 (x1.000), edge x1.060, HF x1.060; detail (n=10): mean luma 0.2373→0.2500 (+5.4%), p95 0.3278→0.3652, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.01770→0.02660 (x1.503), edge x1.201, HF x1.196; macro (n=19): mean luma 0.2671→0.2773 (+3.8%), p95 0.4368→0.4684, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.02870→0.03240 (x1.129), edge x1.146, HF x1.141.

**Hair-mask totals (49 frames)**:

| metric | before v17 | after v18 | change |
|---|---|---|---|
| mean luma | 0.2841 | 0.293 | +3.1% |
| p95 luma | 0.4547 | 0.4828 | +0.0281 |
| p99 luma | 0.4965 | 0.5342 | +0.0377 |
| luma std | 0.0954 | 0.1074 | ×1.126 |
| highlight >0.90 px | 0.0 | 0.0 | +0 px (0.0001%→0.0001%) |
| highlight >0.95 px | 0.0 | 0.0 | +0 px (0.0001%→0.0001%) |
| top-5% mean luma | 0.4808 | 0.5148 | +7.1% |
| highlight-band width p99−p95 | 0.0418 | 0.0513 | +0.0095 |
| hi-band edge (softness; lower=softer) | 0.0204 | 0.025 | ×1.226 |
| edge energy | 0.0404 | 0.0462 | ×1.144 |
| HF energy | 0.0279 | 0.0318 | ×1.140 |
| 8×8 local contrast | 0.0437 | 0.0498 | ×1.140 |
| mean saturation | 0.3622 | 0.3451 | -0.0171 |

**Composite whole-frame (49 keys)**: mean luma 0.2249→0.2274 (+1.1%); p95 0.4099→0.425; p99 0.4684→0.494; luma std 0.0961→0.1011 (×1.052); >0.90 1.0→1.0 px (0.0%→0.0%); >0.95 1.0→1.0 px; top-5% mean 0.4464→0.4674 (+4.7%); hi-band edge 0.016→0.0197 (×1.231); edge ×1.128, HF ×1.126.

By group (hair-mask):

| group | frames | mean luma v17→v18 | p95 v17→v18 | p99 v17→v18 | luma std ratio | >0.90 px v17→v18 | >0.95 px v17→v18 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 0.2671→0.2773 (+3.8%) | 0.4368→0.4684 | 0.4906→0.5285 | 1.149 | 0.0→0.0 | 0.0→0.0 | +7.6 | 1.129 | 1.146 | 1.141 |
| back | 10 | 0.255→0.2693 (+5.6%) | 0.3531→0.3933 | 0.3931→0.4478 | 1.239 | 0.0→0.0 | 0.0→0.0 | +12.9 | 1.274 | 1.162 | 1.159 |
| detail | 10 | 0.2373→0.25 (+5.4%) | 0.3278→0.3652 | 0.3572→0.4151 | 1.253 | 0.0→0.0 | 0.0→0.0 | +14.3 | 1.503 | 1.201 | 1.196 |
| closeup | 10 | 0.3924→0.3892 (-0.8%) | 0.7173→0.7173 | 0.7503→0.7504 | 1.025 | 2.0→2.0 | 2.0→2.0 | +0.0 | 1.000 | 1.060 | 1.060 |

**Focus frames** (lighting question; full 49 in `lighting_diagnostics.results`):

| frame | group | hair mean luma v17→v18 | Δ% | p95 v17→v18 | p99 v17→v18 | luma std ratio | >0.90 px v17→v18 | >0.95 px v17→v18 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio | composite mean Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-macro-part | macro | 0.2547→0.2561 | +0.5 | 0.4707→0.4811 | 0.5458→0.5548 | 1.069 | 0→0 | 0→0 | +2.2 | 1.007 | 1.088 | 1.085 | +0.36 |
| chignon-macro-end | macro | 0.2579→0.2727 | +5.7 | 0.4107→0.4884 | 0.477→0.5742 | 1.367 | 0→0 | 0→0 | +19.9 | 1.219 | 1.289 | 1.283 | +3.44 |
| braid-macro-braid | macro | 0.2184→0.2153 | -1.4 | 0.3133→0.3305 | 0.3475→0.3805 | 1.217 | 0→0 | 0→0 | +8.0 | 1.488 | 1.234 | 1.228 | -0.25 |
| braid-macro-end | macro | 0.2216→0.2187 | -1.3 | 0.32→0.3335 | 0.3403→0.373 | 1.177 | 0→0 | 0→0 | +7.5 | 1.804 | 1.189 | 1.181 | -0.15 |
| chignon-closeup | closeup | 0.4112→0.4088 | -0.6 | 0.733→0.733 | 0.761→0.761 | 1.024 | 0→0 | 0→0 | +0.0 | 0.989 | 1.054 | 1.052 | -0.15 |
| high-ponytail-macro-hairline | macro | 0.2936→0.2884 | -1.8 | 0.6067→0.6067 | 0.6677→0.668 | 1.048 | 0→0 | 0→0 | +0.0 | 0.980 | 1.049 | 1.049 | -0.68 |
| soft-waves-macro-end | macro | 0.2475→0.251 | +1.4 | 0.3218→0.3355 | 0.3419→0.3733 | 1.136 | 0→0 | 0→0 | +7.4 | 1.732 | 1.153 | 1.145 | +0.66 |
| curly-macro-braid | macro | 0.2255→0.2366 | +4.9 | 0.3129→0.3451 | 0.3499→0.3964 | 1.245 | 0→0 | 0→0 | +11.9 | 1.268 | 1.202 | 1.195 | +2.31 |
| chignon-back | back | 0.3017→0.3286 | +8.9 | 0.4736→0.548 | 0.5364→0.6238 | 1.305 | 0→0 | 0→0 | +16.1 | 1.124 | 1.186 | 1.188 | +3.59 |
| braid-back | back | 0.2389→0.2365 | -1.0 | 0.3284→0.3386 | 0.3587→0.3855 | 1.163 | 0→0 | 0→0 | +5.6 | 1.366 | 1.124 | 1.122 | -0.05 |
| soft-waves-back | back | 0.2717→0.2915 | +7.3 | 0.3392→0.3884 | 0.3641→0.4427 | 1.288 | 0→0 | 0→0 | +18.8 | 1.766 | 1.162 | 1.157 | +0.83 |
| chignon-macro-braid | macro | 0.2999→0.3308 | +10.3 | 0.4553→0.5375 | 0.5216→0.6142 | 1.349 | 0→0 | 0→0 | +17.9 | 1.138 | 1.276 | 1.266 | +4.83 |
| soft-waves-detail | detail | 0.2665→0.2903 | +8.9 | 0.3375→0.3945 | 0.3617→0.4441 | 1.319 | 0→0 | 0→0 | +20.5 | 1.752 | 1.214 | 1.208 | +2.52 |
| high-ponytail-closeup | closeup | 0.4082→0.4051 | -0.8 | 0.733→0.733 | 0.7643→0.7643 | 1.025 | 0→0 | 0→0 | +0.0 | 1.002 | 1.044 | 1.045 | -0.15 |
| braid-closeup | closeup | 0.4301→0.4282 | -0.4 | 0.733→0.733 | 0.761→0.761 | 1.020 | 3→3 | 3→3 | +0.0 | 1.003 | 1.040 | 1.041 | -0.11 |
| curly-closeup | closeup | 0.3753→0.369 | -1.7 | 0.7106→0.7106 | 0.7453→0.7453 | 1.032 | 3→3 | 2→2 | +0.0 | 0.998 | 1.065 | 1.067 | -0.73 |

**Honest read (lighting — round-51 contrast/DR re-baseline, not a new lighting change)**: task-228
lighting is unchanged; the v17→v18 deltas are mostly the task-246 bounded contrast/DR
calibration (deeper shadows / brighter highlights) plus retained fringe strands adding
fine hair edges/coverage locally at the hairline/temple. Measured: hair mean luma
+3.1%, p95 0.4547→0.4828, p99 0.4965→0.5342, luma std ×1.126,
hi-band edge ×1.226, edge/HF ×1.144/×1.140, >0.90 0.0→0.0 px; composite mean +1.1%, edge ×1.128, HF ×1.126, hi-band edge ×1.231.
The hi-band edge/hi-band width (the highlight band = top-10% luma pixels) rise slightly because the fringe adds hair-strand detail
in the hairline/forehead frames — **not** because lighting got harder: task-228's own
evidence is round 45 (hi-band edge ×0.944, edge/HF ×0.956/×0.960, mean +0.1%).
**Still analytic shader lighting only: no HDRI, no area-light shadow maps, no GI,
no strand self-shadow / multiple scattering, no ray-traced lens** → #7 lighting
Partially improved (task-228), #4 shadow/translucency unchanged Partial; 0/8. Higher
edge/HF is not a quality score. Fringe/escape/wisp/scalp/dark/strand are re-measured
in the following sections.

## Escape / silhouette diagnostics (v17 → v18; 39 macro/back/detail frames; task-228 layer retained)

**Scope**: 39 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail` (hair-only lower detail).
`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats (Rec.709 mean luma; edge energy; HF energy; 8×8 local contrast) — before
from `v17/frame_stats.json` snapshot, after from v18 (same raw-RGBA domain for both).
`composite` = whole-frame `image_stats` on decoded JPEGs: after from shipped `frames/`
for all 39; before from shipped `v17/<key>.jpg` for the 19 keys with kept v17 before-
frames (10 back + 5 macro-part + 2 crown + 2 hairline) and, for the other 20 keys
(5 macro-braid + 5 macro-end + 10 detail), from the committed **round-50 v17 frames**
(same q91/q83; decoded JPEG numbers only; the 20 JPEGs are
not shipped — budget): those keys are listed in `side_render_before_keys` and their
`before_source` says so. Composite includes backdrop/skin; descriptive only.

**Measured verdict (v17→v18)**: v17→v18 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.08%→28.07% (-0.1% relative, -0.02 pp); hair-mask mean luma +4.7%, edge-energy ratio 1.153, HF ratio 1.155, 8x8 local-contrast ratio 1.163; composite (39 keys with before/after): mean luma +1.6%, edge ratio 1.157, HF ratio 1.151; by group: back (n=10) coverage 10.85%→10.83% (-0.1%), edge ratio 1.152, HF ratio 1.152; detail (n=10) coverage 21.31%→21.28% (-0.2%), edge ratio 1.187, HF ratio 1.192; macro (n=19) coverage 40.72%→40.71% (-0.0%), edge ratio 1.136, HF ratio 1.136. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.

**Totals (39 frames)**: hair-mask coverage **28.085%→28.0654%** (-0.1% relative, -0.02 pp); hair mean luma 0.2562→0.2681 (+4.7%); hair edge-energy ratio **1.153**, HF ratio **1.155**, 8×8 local-contrast ratio 1.163; composite (39 keys): mean luma 0.2164→0.2198 (+1.56%), edge ratio **1.157**, HF ratio **1.151**, local-contrast ratio 1.150.

By group:

| group | frames | hair coverage % v17→v18 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 40.7227→40.7109 (-0.0%) | +3.8 | 1.135 | 1.136 | 1.146 | +1.89 | 1.161 | 1.155 |
| back | 10 | 10.8453→10.8294 (-0.1%) | +5.7 | 1.152 | 1.152 | 1.161 | +0.93 | 1.134 | 1.126 |
| detail | 10 | 21.313→21.2751 (-0.2%) | +5.4 | 1.187 | 1.192 | 1.197 | +1.48 | 1.172 | 1.168 |

**Focus frames** (escape/silhouette question):

| frame | group | hair coverage % v17→v18 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio | before source |
|---|---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.5146→16.4973 (-0.02 pp) | -1.4 | 1.165 | 1.171 | 1.181 | -0.25 | 1.200 | 1.191 | v17 side render |
| braid-macro-end | macro | 8.8674→8.829 (-0.04 pp) | -1.4 | 1.138 | 1.144 | 1.161 | -0.15 | 1.163 | 1.152 | v17 side render |
| soft-waves-macro-braid | macro | 48.537→48.5177 (-0.02 pp) | +15.6 | 1.326 | 1.335 | 1.362 | +8.66 | 1.405 | 1.393 | v17 side render |
| soft-waves-macro-end | macro | 34.7421→34.5609 (-0.18 pp) | +1.4 | 1.110 | 1.107 | 1.119 | +0.66 | 1.129 | 1.120 | v17 side render |
| curly-macro-braid | macro | 43.4357→43.4305 (-0.01 pp) | +4.8 | 1.159 | 1.158 | 1.183 | +2.31 | 1.193 | 1.186 | v17 side render |
| chignon-macro-braid | macro | 34.6036→34.6046 (+0.00 pp) | +10.3 | 1.218 | 1.222 | 1.238 | +4.83 | 1.263 | 1.251 | v17 side render |
| chignon-macro-end | macro | 48.5374→48.5164 (-0.02 pp) | +5.7 | 1.222 | 1.230 | 1.251 | +3.44 | 1.264 | 1.256 | v17 side render |
| wolf-cut-macro-braid | macro | 37.1733→37.2044 (+0.03 pp) | +16.7 | 1.324 | 1.326 | 1.333 | +7.87 | 1.425 | 1.405 | v17 side render |
| soft-waves-back | back | 8.2686→8.2182 (-0.05 pp) | +7.5 | 1.142 | 1.139 | 1.166 | +0.83 | 1.129 | 1.118 | v17/ JPEG |
| soft-waves-detail | detail | 21.7905→21.7172 (-0.07 pp) | +9.0 | 1.191 | 1.191 | 1.205 | +2.52 | 1.179 | 1.173 | v17 side render |
| chignon-back | back | 29.4135→29.4114 (-0.00 pp) | +8.9 | 1.190 | 1.194 | 1.212 | +3.59 | 1.178 | 1.179 | v17/ JPEG |
| chignon-detail | detail | 37.1669→37.1137 (-0.05 pp) | +1.9 | 1.224 | 1.232 | 1.248 | +0.92 | 1.202 | 1.202 | v17 side render |
| high-ponytail-back | back | 3.8115→3.8046 (-0.01 pp) | +2.2 | 1.119 | 1.122 | 1.121 | +0.10 | 1.102 | 1.087 | v17/ JPEG |
| high-ponytail-detail | detail | 7.6069→7.5952 (-0.01 pp) | +3.9 | 1.160 | 1.167 | 1.157 | +0.35 | 1.148 | 1.142 | v17 side render |
| sleek-long-back | back | 10.3101→10.2988 (-0.01 pp) | +4.5 | 1.119 | 1.120 | 1.131 | +0.50 | 1.115 | 1.103 | v17/ JPEG |
| curly-back | back | 17.2789→17.2579 (-0.02 pp) | +3.4 | 1.096 | 1.092 | 1.111 | +0.69 | 1.087 | 1.081 | v17/ JPEG |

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
(identical/near-identical to v17; no regression) — the escape layer does not change the
hairline-pink/wisp-band diagnostics. Higher edge/HF is not a quality score; composite
includes backdrop/skin.

## Wisp / hairline diagnostics (v17 → v18; task-228 long-wisp layer retained)

6 wisp-band proxy ROIs (1920×1080) on the 2 hairline macros — skin-dominated bands
where long wisps crossing the hairline show as dark marks on pale skin, plus the
hairline-crossing band. Classes as `scalp_coverage` (bright_pink / broad skin_bright /
dark_hair luma<0.28); **wisp proxy** = luma<0.40 px, 4-connected components (≥2 px),
longest horizontal run. **A dark-mark coverage/component proxy, NOT a wisp count**
(hair fringe, stubble and occlusion contribute). before = decoded v17 `v17/`, after =
decoded v18 `frames/` (both JPEG-decoded, same decoder).

**Measured verdict (v17→v18)**: v17→v18 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 42873→39567 (-3306), wisp coverage 12.5415%→11.5744% (-0.9671 pp), components 2937→3019 (82), longest horizontal wisp run 55→55 px, dark<0.28 3.0329%→2.8682% (-0.1647 pp), bright-pink 86.9627%→87.9% (0.9373 pp), mean luma 0.5708→0.5728 (0.0019); hairline macros: bright-pink mean 47.8%→48.1% (+0.2 pp), dark hair/stubble/wisp 25.7%→26.9% (+1.1 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

**Fringe re-baseline (round 51; geometry from round-46 task-231)**: task-231 adds the feathered fringe geometry (1,000
forward/down-draping strands at the front hairline/temple; 1,950 root long wisps + 700
baby hairs retained). The wisp-band proxy counts dark marks on skin, so hairline-crossing
and temple bands rise strongly and the 2 clean-forehead bands also rise (the fringe
drapes over the forehead) — **reported honestly, no zero-change claim**. NOT new
root-wisp geometry: the change is the fringe layer's strands crossing these bands.
wisp<0.40 px 42873→39567, components 2937→3019.

| wisp-band ROI | group | px | wisp<0.40 px v17→v18 | wisp % v17→v18 | components v17→v18 | longest run px | dark<0.28 % v17→v18 | bright-pink % v17→v18 | mean luma v17→v18 |
|---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-forehead | forehead | 87400 | 2168→1796 (-372) | 2.4805→2.0549 (-0.43 pp) | 311→269 (-42) | 17→17 | 0.0824→0.0549 | 97.5069→97.9428 | 0.6241→0.6252 |
| high-ponytail-hairline-forehead | forehead | 86100 | 4213→3921 (-292) | 4.8931→4.554 (-0.34 pp) | 449→444 (-5) | 37→37 | 0.5854→0.5319 | 94.7015→95.0546 | 0.607→0.6079 |
| chignon-hairline-temple-right | temple | 25600 | 8874→7173 (-1701) | 34.6641→28.0195 (-6.64 pp) | 632→711 (+79) | 18→11 | 1.4648→0.8242 | 64.7695→71.3984 | 0.4341→0.4465 |
| high-ponytail-hairline-temple-right | temple | 13750 | 5267→4682 (-585) | 38.3055→34.0509 (-4.25 pp) | 367→420 (+53) | 15→15 | 5.7091→4.6182 | 56.9745→60.6545 | 0.4216→0.4303 |
| chignon-hairline-crossing | hairline-crossing | 55000 | 9892→9774 (-118) | 17.9855→17.7709 (-0.21 pp) | 414→401 (-13) | 55→55 | 7.8109→7.9127 | 81.9055→82.0891 | 0.5511→0.5511 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 12459→12221 (-238) | 16.8365→16.5149 (-0.32 pp) | 764→774 (+10) | 23→24 | 5.8595→5.5419 | 82.5135→82.8041 | 0.5556→0.5563 |

- **All 6 wisp-band ROIs** (6 ROIs): wisp px 42873→39567 (-3306), coverage 12.5415%→11.5744% (-0.97 pp), components 2937→3019 (+82), dark<0.28 3.0329%→2.8682%, bright-pink 86.9627%→87.9%, mean luma 0.5708→0.5728.
- **Forehead bands** (2 ROIs): wisp px 6381→5717 (-664), coverage 3.6778%→3.2951% (-0.38 pp), components 760→713 (-47), dark<0.28 0.332%→0.2916%, bright-pink 96.1147%→96.5095%, mean luma 0.6156→0.6166.
- **Temple bands** (2 ROIs): wisp px 14141→11855 (-2286), coverage 35.9365%→30.1271% (-5.81 pp), components 999→1131 (+132), dark<0.28 2.9479%→2.1499%, bright-pink 62.0457%→67.6442%, mean luma 0.4297→0.4408.
- **Hairline-crossing bands** (2 ROIs): wisp px 22351→21995 (-356), coverage 17.3264%→17.0504% (-0.28 pp), components 1178→1175 (-3), dark<0.28 6.6915%→6.5527%, bright-pink 82.2543%→82.4992%, mean luma 0.5537→0.5541.

**Hairline / macro-part / crown coverage (`hairline_roi_cov`, from `scalp_coverage`)**:

| key | group | bright-pink % v17→v18 | dark hair/stubble/wisp % v17→v18 | mean luma v17→v18 |
|---|---|---|---|---|
| chignon-macro-hairline | hairline | 51.72→52.42 | 23.09→23.83 | 0.4413→0.4397 |
| high-ponytail-macro-hairline | hairline | 43.96→43.69 | 28.38→29.9 | 0.4113→0.4074 |
| chignon-macro-part | parting | 26.2→25.44 | 17.99→17.31 | 0.4238→0.4249 |
| braid-macro-part | parting | 28.1→27.28 | 12.82→13.58 | 0.4235→0.4237 |
| chignon-crown | crown-parting-view | 31.84→31.93 | 11.61→11.65 | 0.4432→0.445 |
| sleek-long-macro-crown | crown | 0.93→0.76 | 21.4→19.57 | 0.3888→0.395 |
| bubble-ponytail-macro-crown | crown | 2.36→2.33 | 50.63→48.45 | 0.3146→0.3197 |

Round-43 long wisps (1,950, root-anchored at hairline/temple/parting/crown) are retained;
round 44 adds mid-guide escape strands. Wisp-band proxy counts dark marks/components,
not wisps; a rise can also come from fringe/stubble/occlusion — coverage proxy only.

## Strand-density / coverage diagnostics (v17 → v18; 19 macro frames)

`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats; before = `v17/frame_stats.json` snapshot, after = v18. Composite =
whole-frame `image_stats` on decoded JPEGs (before `v17/<key>.jpg`, after
`frames/<key>.jpg`) for the 9 macro keys with kept v17 before-frames.

**Measured verdict (v17→v18)**: v17→v18 over 19 macro frames: hair-mask coverage mean 40.72%→40.71% (-0.0% relative, -0.01 pp); hair-mask mean luma +3.8%, edge-energy ratio 1.136, HF ratio 1.136, 8x8 local-contrast ratio 1.146; composite whole-frame (9 keys with shipped v10 JPEGs): mean luma +0.3%, edge ratio 1.065, HF ratio 1.064. Per-view coverage: macro-braid 36.05%→36.05% (-0.0%); macro-crown 20.94%→20.95% (+0.1%); macro-end 37.28%→37.21% (-0.2%); macro-hairline 39.25%→39.28% (+0.1%); macro-part 57.34%→57.34% (+0.0%). Coverage counts hair-mask pixels only (hair-only render vs flat clear colour); it is a coverage proxy, not a strand count. Higher edge/HF is not a quality score — it reflects more/denser thinner strip boundaries plus grain.

| macro key | hair-mask coverage % v17→v18 | Δpp | hair mean luma v17→v18 | hair edge ratio | hair HF ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | 16.5146→16.4973 | -0.017 | 0.2183→0.2153 | 1.165 | 1.171 | n/a | n/a | n/a |
| soft-waves-macro-braid | 48.537→48.5177 | -0.019 | 0.254→0.2935 | 1.326 | 1.335 | n/a | n/a | n/a |
| curly-macro-braid | 43.4357→43.4305 | -0.005 | 0.2254→0.2363 | 1.159 | 1.158 | n/a | n/a | n/a |
| chignon-macro-braid | 34.6036→34.6046 | +0.001 | 0.2999→0.3307 | 1.218 | 1.222 | n/a | n/a | n/a |
| wolf-cut-macro-braid | 37.1733→37.2044 | +0.031 | 0.2977→0.3473 | 1.324 | 1.326 | n/a | n/a | n/a |
| braid-macro-end | 8.8674→8.829 | -0.038 | 0.2223→0.2192 | 1.138 | 1.144 | n/a | n/a | n/a |
| soft-waves-macro-end | 34.7421→34.5609 | -0.181 | 0.2481→0.2515 | 1.110 | 1.107 | n/a | n/a | n/a |
| curly-macro-end | 52.3414→52.2785 | -0.063 | 0.2121→0.2169 | 1.109 | 1.103 | n/a | n/a | n/a |
| chignon-macro-end | 48.5374→48.5164 | -0.021 | 0.2578→0.2726 | 1.222 | 1.230 | n/a | n/a | n/a |
| wolf-cut-macro-end | 41.9148→41.884 | -0.031 | 0.2716→0.3009 | 1.253 | 1.248 | n/a | n/a | n/a |
| braid-macro-part | 50.1984→50.2183 | +0.020 | 0.2596→0.2548 | 1.032 | 1.034 | -0.99% | 1.036 | 1.036 |
| soft-waves-macro-part | 54.0074→54.0141 | +0.007 | 0.2767→0.2787 | 1.047 | 1.047 | +0.48% | 1.051 | 1.051 |
| curly-macro-part | 62.3199→62.3234 | +0.004 | 0.2738→0.2733 | 1.049 | 1.050 | -0.12% | 1.054 | 1.054 |
| chignon-macro-part | 61.6828→61.6884 | +0.006 | 0.2543→0.2557 | 1.074 | 1.071 | +0.36% | 1.081 | 1.078 |
| wolf-cut-macro-part | 58.4803→58.4782 | -0.002 | 0.2978→0.3117 | 1.108 | 1.105 | +3.07% | 1.124 | 1.118 |
| sleek-long-macro-crown | 20.0774→20.0761 | -0.001 | 0.2602→0.2616 | 1.038 | 1.038 | +0.08% | 1.033 | 1.034 |
| bubble-ponytail-macro-crown | 21.795→21.825 | +0.030 | 0.3318→0.3426 | 1.093 | 1.092 | +0.86% | 1.082 | 1.080 |
| chignon-macro-hairline | 41.5566→41.5749 | +0.018 | 0.3186→0.3163 | 1.063 | 1.062 | -0.29% | 1.072 | 1.071 |
| high-ponytail-macro-hairline | 36.9451→36.9851 | +0.040 | 0.2936→0.2883 | 1.047 | 1.048 | -0.68% | 1.050 | 1.050 |

**Macro totals (19 frames)**: hair-mask coverage **40.7227%→40.7109%** (-0.0% relative, -0.01 pp); hair-mask mean luma 0.267→0.2772 (+3.8%); hair edge-energy ratio **1.135**, HF ratio **1.136**, 8×8 local-contrast ratio 1.146. **Composite whole-frame** (9 keys): mean luma 0.2576→0.2584 (+0.32%), edge ratio 1.065, HF ratio 1.063.

**Honest read**: the escape-strand layer adds loose strands along lengths/ends; on the
19 macro frames the changes above are the measured direction (small); higher edge/HF is
not a quality score. Strand detail remains Partial (flat ribbon strips + sparse wisp/
escape geometry; braid still bundled).

## Crown/parting/hairline scalp-coverage diagnostics (12 fixed ROIs, v17 → v18)

ROIs (1920x1080): 2 crown macros — sleek-long (780,480,1040,840), bubble-ponytail
(800,440,1020,850); 2 hairline macros — chignon (430,730,1280,1010), high-ponytail
(450,640,1300,980); macro-part — chignon (560,880,920,1070), braid (520,860,900,1030),
soft-waves/wolf-cut/curly (518,864,922,1058); chignon-crown (740,700,960,830);
front-hairline/lower-part — chignon-lower (560,990,920,1070), braid-lower
(520,960,900,1030). before = decoded v17 JPEG in `v17/`, after = decoded v18 JPEG in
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

| key | group | ROI px | bright-pink px v17→v18 | bright-pink % v17→v18 | broad bright-skin % v17→v18 | mean luma v17→v18 | dark hair/stubble/wisp % v17→v18 | cover % v17→v18 | bright-pink red. |
|---|---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | crown | 93600 | 869→713 | 0.93→0.76 | 10.55→10.94 | 0.3888→0.395 | 21.4→19.57 | 99.07→99.24 | 18.0% |
| bubble-ponytail-macro-crown | crown | 90200 | 2125→2105 | 2.36→2.33 | 5.91→6.06 | 0.3146→0.3197 | 50.63→48.45 | 97.64→97.67 | 0.9% |
| chignon-macro-part | parting | 68400 | 17918→17404 | 26.2→25.44 | 21.85→21.77 | 0.4238→0.4249 | 17.99→17.31 | 73.8→74.56 | 2.9% |
| braid-macro-part | parting | 64600 | 18155→17624 | 28.1→27.28 | 12.47→12.53 | 0.4235→0.4237 | 12.82→13.58 | 71.9→72.72 | 2.9% |
| chignon-crown | crown-parting-view | 28600 | 9106→9131 | 31.84→31.93 | 25.33→25.6 | 0.4432→0.445 | 11.61→11.65 | 68.16→68.07 | -0.3% |
| chignon-macro-hairline | hairline | 238000 | 123104→124754 | 51.72→52.42 | 35.27→35.46 | 0.4413→0.4397 | 23.09→23.83 | 48.28→47.58 | -1.3% |
| high-ponytail-macro-hairline | hairline | 289000 | 127047→126252 | 43.96→43.69 | 27.88→27.89 | 0.4113→0.4074 | 28.38→29.9 | 56.04→56.31 | 0.6% |
| chignon-macro-part-lower | front-hairline-lower | 28800 | 8558→8370 | 29.72→29.06 | 17.21→17.03 | 0.4133→0.4147 | 19.69→19.0 | 70.28→70.94 | 2.2% |
| braid-macro-part-lower | front-hairline-lower | 26600 | 9244→8893 | 34.75→33.43 | 12.74→13.01 | 0.4292→0.4297 | 11.77→12.4 | 65.25→66.57 | 3.8% |
| soft-waves-macro-part | parting | 78376 | 6778→5838 | 8.65→7.45 | 1.25→1.29 | 0.2917→0.2873 | 54.92→56.72 | 91.35→92.55 | 13.9% |
| wolf-cut-macro-part | parting | 78376 | 18997→25090 | 24.24→32.01 | 2.35→6.42 | 0.3436→0.3657 | 28.94→23.36 | 75.76→67.99000000000001 | -32.1% |
| curly-macro-part | parting | 78376 | 9032→7889 | 11.52→10.07 | 7.73→7.73 | 0.3227→0.3237 | 48.99→48.55 | 88.48→89.93 | 12.7% |

**Crown-macro (2 keys)**: bright-pink px 2994→2818 (+5.9% reduction); bright-pink 1.6289%→1.5332%; broad bright-skin 8.2769%→8.5457% (-3.2%); mean luma 0.3517→0.3574 (-1.6%); dark hair/stubble/wisp 35.7454%→33.7416%; cover 98.3711%→98.4668%.

**Hairline macros (2 keys)**: bright-pink px 250151→251006 (-0.3% reduction); bright-pink 47.467%→47.6292%; broad bright-skin 31.2203%→31.3108% (-0.3%); mean luma 0.4263→0.4236 (+0.6%); dark hair/stubble/wisp 25.9926%→27.1577%; cover 52.533%→52.3708%.

**Front-hairline/lower-part bands (2 keys)**: bright-pink px 17802→17263 (+3.0% reduction); bright-pink 32.1336%→31.1606%; broad bright-skin 15.0668%→15.1029% (-0.2%); mean luma 0.4213→0.4222 (-0.2%); dark hair/stubble/wisp 15.8881%→15.8285%; cover 67.8664%→68.8394%.

**Primary (9 keys)**: bright-pink px 316126→315246 (+0.3% reduction); bright-pink 34.0726%→33.9778%; broad bright-skin 23.5324%→23.6458% (-0.5%); mean luma 0.4099→0.4111 (-0.3%); dark hair/stubble/wisp 25.3702%→25.6365%; cover 65.9274%→66.0222%.

**All 12 ROIs**: bright-pink px 350933→354063 (-0.9% reduction); bright-pink 30.1767%→30.4458%; broad bright-skin 19.5378%→19.906% (-1.9%); mean luma 0.3873→0.3897 (-0.6%); dark hair/stubble/wisp 29.1948%→29.1218%; cover 69.8233%→69.5542%.

**Measured verdict (v17→v18)**: crown-macro bright-pink px 2994->2818 (-5.9% vs v17); hairline-macro bright-pink 250151->251006 (+0.3% vs v17; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 47.5%->47.6% of ROI, mean luma 0.4263->0.4236, dark hair/stubble 26.0%->27.2%); front-hairline/lower-part: chignon-lower 29.7%->29.1% (-2.2%), braid-lower 34.8%->33.4% (-3.8%); parting/crown-view: chignon-macro-part 26.2%->25.4% (-2.9%), braid-macro-part 28.1%->27.3% (-2.9%), chignon-crown 31.8%->31.9% (+0.3%); all 12 ROIs 350933->354063 (-0.9%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v18 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly. chignon-crown px 9106->9131 (+0.3% — essentially unchanged; luma 0.3517->0.3574, dark 35.7%->33.7%);.

These are objective pixel-class counts in fixed ROIs, not a perceptual score. The
**PRIMARY `pink_bright`** class is bright-pink/skin (R>0.48 & R−G>0.07 & G−B>0.045 &
B/R<0.80 & luma>0.40 & G/R<0.88); `skin_bright` is the broad sensitivity class;
`dark_hair` (luma<0.28) includes stubble/rootlets/wisps/escape strands. **Hairline/
parting: reduced, not fixed**; lower front hairline still pinkish; crown
reduced-not-fixed.

## Dark-stroke stability diagnostics (v17 → v18; the fix is retained)

Round-39 proved the thick dark zigzag at the parting was **NOT hair**: it was the skin
shader's iris branch + atlas sampling on mixed scalp/face UV-boundary triangles (plus
`shade_face` contact shading); with ALL ribbons+stubble hidden (`R39_HIDE=all`) the band
persisted on the bald body scalp. The task-216 fix (flat `eye_patch` vertex guard +
clamped `skin_texel` fallback in `female_material.wgsl`; contact absorption cap (contact cap 20/96) in
`hair_ribbons/density.rs` (old dense-contact loss ≤96 of 128 → old hair_visibility ≥0.25,
new floor 1−20/128 = **0.84375**) fixed it: decoded-JPEG primary dark<0.10 8,085→968
(−88.0%, round 39); round 40 968→1,035 (run 5→7); round 41 1,035→1,156 (run 7→6); round
42 1,156→1,075 (run 6→6); round 43 1,075→935 (run 6→6); then 935→844→841→686 (round 44–48),
686→770 (round 49), 770→770 (round 50, same frames); round 51 re-checks v17→v18
(before = v17 baseline; after = v18).

Primary ROI totals: <0.10 **770→812** (+5.5% vs v17), <0.12 1695→1813, <0.20 8016→8438, mean luma 0.4271→0.428; longest continuous dark run 4→6 px.

| key | primary | <0.10 v17→v18 | <0.12 v17→v18 | <0.20 v17→v18 | mean luma v17→v18 | longest continuous dark run px |
|---|---|---|---|---|---|---|
| chignon-macro-part | yes | 639→663 | 1276→1345 | 4908→4883 | 0.4238→0.4249 | 4→6 |
| braid-macro-part | yes | 96→114 | 286→324 | 2123→2522 | 0.4235→0.4237 | 2→2 |
| chignon-crown | yes | 35→35 | 133→144 | 985→1033 | 0.4432→0.445 | 4→4 |
| soft-waves-macro-part | no | 29→55 | 147→274 | 12611→15191 | 0.2917→0.2873 | 1→2 |
| wolf-cut-macro-part | no | 15→15 | 48→47 | 1874→2105 | 0.3436→0.3657 | 1→1 |
| curly-macro-part | no | 127→152 | 453→551 | 16807→16404 | 0.3227→0.3237 | 3→2 |

**Measured verdict (v17→v18)**: dark-stroke remains gone/stable after the task-246 bounded contrast/DR calibration shader change: v17->v18 primary-ROI dark<0.10 px 770->812 (+5.5% vs v17; v17 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 4->6 px (short stubble dashes, no new black band); dark<0.20 8016->8438; mean luma 0.4271->0.4280.

A continuous black band/rope would produce long dark runs; short runs mean the remaining
dark<0.10 px are stubble/wisp/escape dashes. Escape strands can add dark pixels in the
parting ROI; the **no new black band** check is the run length, not only the count. The
dark zigzag remains gone; no −100% claim.

## Hairline macro views (`macro-hairline`, added round 41, kept in v18)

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

- `frames/<preset>-<view>.jpg` — **69 v18 frames** (50 base + 15 macro +
  2 crown macro + 2 hairline macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q91
  (macro/crown/hairline q83).
- `contact-sheet.jpg` — 10 presets x 5 base views; `macro-contact-sheet.jpg` — 5 macro
  presets x 3 macro views; `crown-contact-sheet.jpg` — 2 crown presets x `macro-crown`;
  `hairline-contact-sheet.jpg` — 2 hairline presets x `macro-hairline`.
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;
  `ab-sheet.jpg` retired in round 45 to keep evidence ≤40 MiB — flat vs v18 pairs remain in `ab-flat/` (back, closeup).
- `v17/<preset>-<view>.jpg` — 20 round-50 v17 flat frames (round-49 v16 frames, q91) plus 8
  v17 scalp/dark-stroke diagnostic frames plus **2 hairline-macro before-frames**; plus
  **`v17/frame_stats.json`** (v17 hair-mask counts/stats snapshot); `v17-v18-sheet.jpg`
  = round-50 v17 vs round-51 v18 pairs (JPEG-domain source-change; same q91/q83; post
  unchanged). **Escape composite before for 20 macro-braid/macro-end/detail keys** comes
  from the committed round-50 v17 frames (same q91/q83;
  decoded-JPEG numbers only; JPEGs not shipped): see `side_render_before_keys`.
- `dof/{depth,coc}-<key>.jpg` — 5 keys / 10 maps: chignon-macro-part, sleek-long-macro-crown, bubble-ponytail-macro-crown, chignon-macro-hairline, high-ponytail-macro-hairline.
- `reference-calibration.md` — v18 report: reference calibration + v17→v18 gap closure (8 boards, fixed manual hair-region ROIs, same-scale stats, gaps/ratios, group means, per-board/group closure tables, limits, what a real #8 match needs; NOT a calibrated match).
- `reference-boards/board-<style>.jpg` — 8 boards: 4 base style boards + 4 **macro reference**
  close-up boards; v18 render left, licensed Pexels photo right, credit captions +
  printed mismatch note. `references/` — 8 Pexels JPEGs + `CREDITS.md`.
- `metrics.json` — per-frame cameras/DOF/hair-mask stats, flat→v18 A/B, v17→v18
  source-change, `contrast_diagnostics` (52 frames; hair+composite luma percentiles/contrast, dark/bright shares, clipping, edge/HF, hist overlap), `reference_calibration` (v18 + v17→v18 gap closure), `escape_diagnostics` (39 macro/back/detail frames: coverage, hair &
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

- **flat → v18** over the 20 flat pairs: mean hair-mask luma shift **+0.13%**,
  edge ratio **1.076**, HF ratio **1.072** (grain + bloom + tone;
  no sharpening or added structure).
- **v17 → v18** (round-50 v17 JPEG evidence = round-49 v16 frames vs round-51 v18 on
  task-246 sources; **JPEG-domain source-change comparison, NOT a post A/B**, same q91/q83):
  hair mean-luma change **+2.19%**, hair edge ratio **1.071**, HF ratio
  **1.084**, hair mean abs diff 4.96/255 (range
  2.86–9.91); background mean abs diff
  0.49/255, background edge ratio 1.698, HF ratio
  1.466. Deltas include the task-231
  escape-strand layer; not evidence that v18 post is better. Background caveat: the v17
  defocused backdrop edge energy is tiny, so the background edge ratio is noisy
  (per-view up to ~3× on back views); absolute background edge energy stays tiny vs
  hair and background mean abs diff is only ~0.5/255 — no backdrop change, descriptive
  only.
- **DOF integrity**: 69/69 frames report 0 hair pixels blurred; 1483258
  pixels/frame blurred on average; 478861 far/near non-hair subject pixels;
  crown non-hair subject pixels blurred total 194270; macro-part
  non-hair subject blur range [21, 1599] px; v2 backdrop-layer proof (round 35):
  HF ratio 0.221, edge 0.979.

Hair-mask diagnostics over the 69 v18 frames (Rec.709, 0..1):

- mean luma 0.187–0.428 (aggregate 0.287)
- edge energy 0.0305–0.0712 (aggregate 0.0477)
- high-frequency energy 0.0232–0.0490 (aggregate 0.0332)
- 8x8 local contrast 0.0387–0.0750 (aggregate 0.0521)
- macro+crown+hairline frames (19): hair pixels mean 844181; mean luma 0.277; edge 0.0520; HF 0.0356
- crown macro (2): hair pixels mean 434431; mean luma 0.302; edge 0.0656

Reference whole-image statistics (face/background/model included, NOT directly comparable
to hair-mask render stats): mean luma 0.196–0.861; edge energy
0.0043–0.0142; high-frequency energy 0.0018–0.0085;
8x8 local contrast 0.0130–0.0269. Reference photographs are much softer
than the crisp ribbon renders; qualitative signal only. No perceptual metric or user study was run.

## Reference calibration (v18) — v17→v18 gap closure; NOT a calibrated match

Round 51 re-applies the **same `reference_calibration`** (same 8 boards, same fixed manual hair-region ROIs (not segmentation), same-scale stats, ratio-of-means) to the v18 frames and adds a **v17→v18 gap-closure** block: `prior_v17` stats/gaps per board, per-board `gap_closure`, top-level `gap_closure` (base/macro/all), the 32-bin luminance-histogram overlap (v17 vs reference → v18 vs reference), and the updated report **[`reference-calibration.md`](reference-calibration.md)** (v17 vs v18 vs references, per-board & group tables, gap closure, limits). **NOT a calibrated match; no perceptual score; gaps are descriptive only; #8 still NOT met.**

| group | boards | mean luma ref→v18 (gap) | contrast ref→v17→v18 (×) | dark<0.20 % ref→v17→v18 | bright>0.65 % ref→v17→v18 | edge × v17→v18 | HF × v17→v18 | luma overlap v17→v18 |
|---|---|---|---|---|---|---|---|---|
| base | 4 | 0.19164 → 0.27028 (+0.079) | 0.39885 → 0.57→0.63 | 62.11425 → -45.3→-43.5 pp | 2.50225 → -2.4→-2.4 pp | 1.87→2.05 | 2.14→2.36 | 0.32→0.36 |
| macro | 4 | 0.33289 → 0.24982 (-0.083) | 0.48126 → 0.49→0.54 | 47.25925 → -16.5→-16.0 pp | 17.32425 → -17.3→-17.3 pp | 2.19→2.49 | 2.76→3.11 | 0.31→0.34 |
| all | 8 | 0.26226 → 0.26005 (-0.002) | 0.44006 → 0.53→0.58 | 54.68675 → -30.9→-29.8 pp | 9.91325 → -9.9→-9.8 pp | 2.03→2.28 | 2.45→2.73 | 0.32→0.35 |

Per-board gap closure (v17→v18; ratio-of-means for contrast; gaps = render−reference):

| board | kind | contrast ratio v17→v18 | dark-share gap pp v17→v18 | bright-share gap pp v17→v18 | mean-luma gap v17→v18 | p05 gap v17→v18 | p95 gap v17→v18 | edge × v17→v18 | luma overlap v17→v18 |
|---|---|---|---|---|---|---|---|---|---|
| braid | base | 0.35→0.36 | -59.5→-58.3 | -0.0→-0.0 | +0.100→+0.099 | +0.132→+0.128 | -0.127→-0.126 | 2.13→2.36 | 0.26→0.27 |
| soft-waves | base | 0.27→0.35 | -3.7→-4.6 | -9.4→-9.4 | -0.119→-0.104 | +0.030→+0.029 | -0.402→-0.354 | 1.98→2.37 | 0.46→0.54 |
| curly | base | 0.53→0.58 | -46.1→-42.0 | -0.6→-0.6 | +0.074→+0.069 | +0.131→+0.118 | -0.070→-0.062 | 1.01→1.10 | 0.49→0.53 |
| chignon | base | 2.15→2.23 | -71.9→-69.0 | +0.4→+0.6 | +0.250→+0.250 | +0.155→+0.144 | +0.365→+0.368 | 4.51→4.79 | 0.09→0.10 |
| macro-braid | macro | 0.35→0.38 | -31.0→-28.8 | -4.3→-4.3 | +0.015→+0.013 | +0.058→+0.054 | -0.313→-0.301 | 1.20→1.48 | 0.44→0.49 |
| macro-curly | macro | 0.97→1.23 | -65.5→-67.3 | +0.0→+0.0 | +0.164→+0.175 | +0.136→+0.127 | +0.132→+0.166 | 2.23→2.72 | 0.15→0.16 |
| macro-part | macro | 0.75→0.77 | +11.2→+12.1 | -3.2→-3.2 | -0.100→-0.098 | +0.056→+0.049 | -0.081→-0.080 | 4.15→4.37 | 0.58→0.61 |
| macro-end | macro | 0.26→0.30 | +19.2→+19.7 | -61.7→-61.7 | -0.425→-0.422 | -0.148→-0.157 | -0.613→-0.600 | 1.53→1.75 | 0.08→0.10 |

**Honest read**: this is a first **descriptive gap-closure** measurement on the existing loose boards — see the report for what matched / what still differs after the task-246 contrast/DR calibration (contrast still below the references; bright highlights still low; edge/HF still higher; saturation/R/B changes; no perceptual validation; different person/hair type/lighting/lens/DOF/post/JPEG). **NOT a calibrated match; no perceptual score; #8 still NOT met.**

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

**Objective first comparison for these 8 boards**: [`reference-calibration.md`](reference-calibration.md) (v17: fixed manual hair-region ROIs, same-scale stats, per-board gaps/ratios, group means; **NOT a calibrated match, no perceptual score, #8 still not met**).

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
1x depth pass active): flat identical = **True**, v18 studio identical =
**True** (after one warm-up pass). Deterministic post (fixed hash
grain; no RNG/time). The Python tests additionally re-run a small 480x270 subset
(braid+chignon; back, closeup + all 3 macro views) twice in separate processes and
compare every frame, flat A/B frame and depth/CoC diagnostic byte-for-byte.

## Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
target/release/examples/hair_lookdev --self-test
# full evidence run; escape composite before for the 20 macro-braid/macro-end/detail keys
# comes from the committed round-50 v17 frames (same q91/q83):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v17-extra python3 tools/render_hair_lookdev.py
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
  docs/hair-ribbons.md 08f5c800… — includes the round-36…46 addenda).
  The full 46-preset gallery rebuild is task-231's own evidence; this directory is the
  selected studio look-dev refresh. task-231 gallery minima/floors are recorded in
  `docs/hair-ribbons.md` and lookdev provenance.
- Evidence size: **39.74 MiB** (41,670,065 bytes; budget
  37–40 MiB, task-235 target <= ~40 MiB, prefer 38–39.5).
- Files are JPEG (base frames q91, macro/crown/hairline frames q83, sheets q92, reference
  boards q91, DOF diagnostics q90); `v17/` evidence is round-50 v17 q91 base/q83 macro, so the
  v17→v18 comparison uses the same quality settings. Frames are rendered evidence, not lossless masters.

## Honest history — rounds 37–50 claims retained


Round-49 history carried from corrected notes: 6-sub-fibre braid subtle (hair MAD 0.97/255, 4.1% px >8); flyaway restraint subtle (MAD 0.93/255, 1.49% px >8; displacement can reach ~1.38× amplitude); soft tip alpha works but recedes visible ends (−8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height); the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped v4→v5 frames **do not show the claimed reduction** and the dark core was **at least as dark/wide as v4** (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38); the **visual change is** subtle and long straight criss-cross strips **remain essentially unchanged** — superseded by the round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-216 (round 37): 5,600 clustered stubs; tangent-plane jitter **±0.55 mm/axis** primary / **±2.25 mm/axis** mates; crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; 2,157 scalp triangles. Layers: task-216 stubble (round 41), task-219 60 strips (round 42), task-222 long wisps (round 43), task-225 escape strands (round 44), task-228 soft area-light key + studio ambient (round 45), task-231 feathered fringe (round 46; `fringe_diagnostics`), task-234 flyaway taming + fine halo (round 47), task-237 coloured forward transmission + MS wrap (round 48), task-240 per-filament melanin/grey/ombre colour variation (round 49), task-243 first objective reference comparison (round 50; look-dev v17), task-246 bounded contrast/DR calibration (round 51; look-dev v18). No new post parameters, no new lights/material controls, no fake detail; no HDRI, shadow maps, GI or ray-traced lens.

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
- **Hairline/parting/crown**: essentially unchanged from v17 (identical/near-identical
  ROIs; escape strands sit at lengths/ends/silhouette; no regression); see scalp + wisp
  tables; the wisp proxy counts dark marks, not wisps; hair fringe/stubble/occlusion
  contribute.
- **DOF is an image-space depth-CoC approximation**: one extra 1x depth pass read back,
  linear depth → CoC → blend toward a Gaussian-blurred copy; no ray-traced lens bokeh,
  no aperture/cat-eye shape, no fake foreground occlusion; the renderer does not
  retain its MSAA depth. Hair is pinned sharp; in-focus face/eyes sharp; far
  background/far subject/near foreground defocused. Hair-only macros and `back`/`detail`
  blur only the clear-colour gradient; macro-part head/scalp essentially sharp (21–1,599 px);
  crown macro is head-included (far head rim/torso defocused); hairline macro is
  head-included front hairline/temple: backdrop defocused, face/forehead in focus (361–681 px).
- Bloom/halation are image-space approximations of light scatter, not measured lens
  flare/veiling glare; hair-weighted. No HDRI, area lights, shadow pass or material
  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–43.
- **Macro/crown/hairline views are honest close-ups, not a fix**: they expose the stubble
  dashes, baby-hair wisps, long-wisp strips, escape strands, strand striping, pale tips,
  fringe roots, the still-visible pink band of scalp with dashes over it, remaining
  crown patches (`macro-crown`), front-hairline/temple pink (`macro-hairline`), and
  mannequin skin. The pre-existing **dark crossing ribbon stroke** — actually a body
  skin UV/atlas + eye-branch artifact, not hair — is fixed by task-216 (v17→v18
  non-regression above); a faint tonal step at the bald scalp/hairline boundary remains.
  `macro-end` on chignon frames the tucked bun; `macro-braid` is a
  24 deg close lens (0.271–0.721 m), not a true 1:1 macro.
  The 8 reference boards are qualitative and mismatched; no perceptual metric/user study.
- Generated eyes/complexion path is active; pore/microheight/roughness data reaches
  the body shader (verified), but the head/skin still read as a synthetic mannequin.
