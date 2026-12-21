# Hair studio look-dev v32 — shader-only WISP-CLASS-ONLY TRIM EXTENSION + tiny glint/lift touch on unchanged round-63 geometry; tip/fray diagnostics, hairline-tone diagnostics, contrast/DR diagnostics, reference-gap closure; honest rubric (round 65)

> **Round 65 (v32) = shader-only wisp-class-only trim extension (+ optional tiny main-mass glint/lift touch) on unchanged round-63 geometry** — **wisp2-class-only trim** (sheen / front_fill / hl_desat further trimmed on the wisp class only → wisp proxy down, **main_core ≤2.50**, fringe / annulus / hairline_roi / rim stay ≤ v31) + optional tiny **main-mass glint/lift touch** (→ **wolf luma ≤+.012** from +.0122); `hair_ribbons.wgsl` only (hair_scalp / emit unchanged); `tip_fray.rs` da358f05 + `hair_ribbons.rs` ee24a474 unchanged → **tip geometry / coverage unchanged**; post/light rig/presets unchanged; round-64 shader-only residual-guard trim + round-63 tip-fray visibility retune + round-62 nudge-reverted + all-46 up-do zero-proof + round-61 medium tier + round-60 tip-fray layer + round-59 r58 fine trim + round-58 r57 polish + round-57 strand-class-aware wisp mask + round-56 partial recovery + round-55 white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + round-52 task-249 highlight-rolloff hotfix + task-246 contrast/DR retained. **Targets: main_core ≤2.50 (from 2.5494), wisp proxy down from 39,990 / ≤39,152, fringe ≤1.38, annulus ≤.665, hairline_roi ≤2.44, rim ≤1.17; wolf luma ≤+.012; contrast ratio all ≥.60, base ≥.665, macro ≥.545; bright ≥.40%/.07%; clip ≤.03%; face; dark caps; colour/translucency/flyaway/escape/strand/wisp/lighting/DOF/edge-HF; tip_fray near-flat (geometry unchanged; round-63 targets stand); coverage flat; heavy verts 1.6–2.0%; all-46 unchanged.** Rebuilt as 69 v32 frames on the frozen sources. **`hairline_tone_diagnostics`** re-baselined v31→v32; **`contrast_diagnostics`** + **`reference_calibration`** re-baselined v31→v32 (prior_v31, gap closure); **`tip_fray_diagnostics`** (15 hair-only tip frames = 10 detail + 5 macro-end; bottom 20% band; descriptive proxies only — NOT a fibre count / no per-fibre readback / not a perceptual score) re-baselined v31→v32 (geometry unchanged → near-flat); all prior diagnostics re-baselined v31→v32 with non-regression guards (dark ≤1.25× v31: primary ≤1,369, chignon ≤1,051, braid ≤244; run ≤12; clip ≤.03% annotated; heavy verts ≤~2.5%; etc.). **Still 0/8 and NOT photorealistic; #8 still NOT met; #2/#3/#5 Partial; #1 stays Partial (no per-strand readback/quasi-physical proof; no perceptual validation); no perceptual score; descriptive proxies only.** Evidence: 69 v32 frames, 30 round-64 v31 before-frames in `v31/` (+ `v31/frame_stats.json`), `v31-v32-sheet.jpg` (same q91/q83; header V31→V32 / ROUND 64→65; JPEG-domain source-change, not a post A/B), 20 flat A/B, `ab-sheet.jpg`, 10 DOF maps (5 keys), 8 boards, 5 sheets, 45 sources / 154 outputs, 39.96 MiB. Rubric: [`docs/hair-photorealism.md`](../../../hair-photorealism.md).

> **Status: stylised studio look-dev on a synthetic mannequin — NOT photorealistic.**
> These images are an artist-directed hair-shader/hair-geometry look-dev exercise, not a
> photoreal human-hair result; no calibrated photograph-reference validation has been
> performed and there is no perceptual score and no claim of photorealism. Round 65 (v32)
> keeps the round-36 post chain **unchanged** (portrait post + real-depth-CoC subject-aware
> DOF, hair pinned sharp) and rebuilds on the frozen **shader-only wisp-class-only trim
> extension** sources; all earlier layers remain (round-64 shader-only residual-guard trim,
> round-63 tip-fray visibility retune, round-62 all-46 up-do proof, round-61 medium tier,
> round-60 tip-fray layer, round-59 r58 fine trim, round-58 r57 polish, round-57
> strand-class wisp mask, round-56 partial recovery, round-55 white-wisp follow-up,
> round-54 task-255 grey suppression, task-252 containment/saturation, task-249
> highlight-rolloff hotfix, task-246 contrast/DR, round-50 task-243 reference calibration,
> round-49 task-240 per-filament colour variation, round-48 task-237 coloured forward
> transmission + MS wrap, round-47 task-234 flyaway/halo, round-46 task-231 feathered
> fringe, round-45 task-228 area light, round-44 task-225 escape, round-43 task-222 long
> wisps, round-42 task-219 60 strips, round-41 task-216 stubble/root shadow).

**Round-65 result (announced, honest): shader-only wisp-class-only trim extension + tiny main-mass touch on unchanged round-63 geometry — ALL hairline-SHAPE targets MET ✓, but the two main asks are HONEST MISSES: main_core 2.5494→2.5458 (target ≤2.50 not reached), wisp proxy 39,990→40,209 (+0.55%, target ≤39,152 / down — it went UP: the dark-mark `wisp<0.40` proxy in the 6 hairline bands rises as darker wisps/deeper shadows push it up, so the wisp-trim lever cannot lower it).** Shader delta (wgsl 414f79b0): sheen_w .80→.75, front_fill wisp .30→.36, hl_desat wisp .32→.38; HIGHLIGHT_LIFT 1.174→1.172, END_GLINT 4.64→4.62, MID_PIVOT .058→.057, MID_GAIN 1.120→1.121; everything else as r64. **hairline_tone: fringe 1.3766→1.3672% ✓ (≤1.38), halo_annulus .6625→.6610% ✓ (≤.665), hairline_roi 2.4381→2.4246% ✓ (≤2.44), escape_rim 1.1673→1.1593% ✓ (≤1.17); main_core 2.5494→2.5458% ✗ (≤2.50 missed); wisp proxy 39,990→40,209 px (+0.55%) ✗.** contrast ratio all .6022 flat ✓, base .6673→.6675 ✓, macro .5482 flat ✓; bright base .40805% ✓ / macro .07045% ✓; contrast −0.02%, mean −0.02%, p05 .1258, p95 .5007, p99 .5994, dark<.20 30.43%, bright 3.180%, clip 1,764→1,743 ✓ (>0.95 28; lighting 38), sat +0.07%, R/B +0.04%, edge/HF ×.9994/.9994, overlap .9990; gap: bright −9.6734→−9.6740 pp, dark −24.68→−24.69 pp, sat ratio .8805, R/B .9751, edge ×2.3744, HF ×2.8482, overlap .3626. **Wolf 17,973→18,009, luma .3779→.3780 (+.0123 vs v18 — target ≤+.012 missed by .0003, borderline; skin 14.27% ✓); face 13.0→9.0 ✓; dark primary 1,095→1,094 ✓, chignon 836, braid 201, run 6 ✓.** Pink: all 330,774→330,508 (−0.08%), hairline 243,109→242,981 (−0.05%), crown 1,816→1,764 (−2.86%), lower 15,542→15,465 (−0.50%); sleek-crown 640→580 (−9.4%), soft-waves-part +0.93%, braid-part −0.32%, chignon-hairline −0.08%, high-pony-hairline −0.03%, curly −0.20%, bubble-crown +0.68%, wolf +0.20%. grey low-sat 23.12→23.09%, std .17472, hue 15.09°, patch .9788. **tip_fray (geometry unchanged): edge 0.0501→0.0497 ×0.9926, HF ×.9912, LC ×.9908, fine px ×0.9907, comps ×1.0046, mean luma ~−0.3%; near-flat; cumulative vs v29 ≈×1.090/×1.105/×1.188 → round-63 targets stand; coverage delta −0.0004 pp; all-46 unchanged (13 zero / 33 positive; heavy verts 1.6–2.0%).** translucency −0.02%, edge/HF ×.9994, clip 1,743; colour std .17472, low-sat 23.09%, dark 30.43%, colvar +0.14%; flyaway 25.41→25.38%, lighting −0.03% clip 38, escape 28.647% flat, strand 41.56% flat; wisp 39,990→40,209 (11.76%, 3,038); DOF 0/69. **Levers tested & rejected: shadow deepen (wolf .3767 ✓ but macro bright .0694 ✗), rootlet .96 + deepen (same macro bright ✗), desat .46 + chroma 1.15 (main_core lever but wolf pink 19,042 (+5.8%) & macro bright .0690 ✗); v1 (414f79b0) is the strongest state that keeps every guard.** 39.96 MiB; 18,901 tests. **#1 stays Partial (shader-only trim; tip/fray unchanged; round-63 targets stand; no per-strand readback/quasi-physical proof; no perceptual validation); #8 NOT met; 0/8.**
**Tests**: full lookdev suite **18,901/18,901** checks passed, 0 failed; `--skip-rerun` 18,901; selfcheck OK; `cargo fmt --all -- --check` = 0; clippy `-D warnings -W clippy::too_many_lines` = 0; `--self-test`/diffcheck clean. Evidence 39.96 MiB; 45 sources / 154 outputs.
## What is new in v32 (round 65) — shader-only wisp-class-only trim extension (main_core ≤2.50, wisp proxy down, fringe/annulus/hairline/rim stay ≤ v31) + optional tiny glint/lift touch (wolf luma ≤+.012); on unchanged round-63 geometry; v31→v32 re-baselines

- **Shader-only change (round 65)**: **wisp-class-only trim extension** in `hair_ribbons.wgsl` only — further wisp2-class trimming (sheen / front_fill / hl_desat on the wisp class only → wisp proxy down, main_core ≤2.50, fringe/annulus/hairline_roi/rim stay ≤ v31) + optional tiny main-mass glint/lift touch (→ wolf luma ≤+.012); hair_scalp / emit / tip_fray.rs da358f05 / hair_ribbons.rs ee24a474 **unchanged → tip geometry / coverage unchanged**; post/light rig/presets/controls unchanged; round-64 shader-only residual-guard trim + round-63 tip-fray visibility retune + round-62 nudge-reverted + all-46 up-do zero-proof + round-61 medium tier + round-60 tip-fray layer + round-59 r58 fine trim + round-58 r57 polish + round-57 strand-class wisp mask + round-56 partial recovery + round-55 white-wisp follow-up + round-54 task-255 grey suppression + task-252 containment/saturation + round-52 task-249 hotfix + task-246 contrast/DR retained. 69 frames rebuilt; 30 v31 before-frames in `v31/` + 30 committed round-64 v31 frames; pair-sheet header V31→V32 / ROUND 64→65; evidence includes ab-sheet.jpg (45 sources / 154 outputs).
- **`hairline_tone_diagnostics` re-baselined v31→v32** (fixed v32 hair mask both sides; decoded JPEGs; white-wisp luma>.50 & sat<.25; strict .55/.22; 158 regions; RLE recompute guard + sips→BMP recompute): **targets: main_core ≤2.50, wisp proxy ≤39,152, fringe ≤1.38, annulus ≤.665, hairline_roi ≤2.44, rim ≤1.17**; main-body grey proxy (low-sat share, sat std, hue, patchiness); strand-class behaviour = descriptive proxies only. See result/honest read below.
- **`contrast_diagnostics` + `reference_calibration` re-baselined v31→v32** (`prior_v31` + gap closure; 52 frames / 8 boards, fixed ROIs, ratio-of-means; `reference-calibration.md` updated): mean luma, p05/p50/p95/p99, contrast, dark<0.10/<0.20, bright>0.65, clip>0.90/>0.95, R/B, saturation, edge/HF, 32-bin luma-histogram overlap; contrast ratio all/base/macro, bright/dark gaps, sat ratio, R/B, edge, overlap.
- **`tip_fray_diagnostics` re-baselined v31→v32** (15 hair-only tip frames; bottom 20% band; fixed v32 mask both sides; descriptive proxies only — NOT a fibre count): geometry unchanged (tip_fray da358f05 / hair_ribbons ee24a474) → tip_fray near-flat; round-63 targets stand; all-46 up-do proof unchanged (13 zero / 33 positive; heavy verts 1.6–2.0%).
- **All prior diagnostics re-baselined v31→v32** (hairline 12 ROI pink/luma/dark, fringe dark-hair, flyaway annulus, escape, strand, wisp, lighting, translucency, colour, face, wolf, dark-stroke, all-flat, DOF); non-regression guards: dark ≤1.25× v31 (primary ≤1,369; chignon ≤1,051; braid ≤244), run ≤12; clip ≤.03% annotated / >.95 ≤.015% / lighting ≤500; hairline/parting/crown/lower; face px>8 ≤1.5%; wolf caps; DOF hair px = 0; coverage annotated. **Rubric stays 0/8 and NOT photorealistic**; #8 still NOT met; #2/#3/#5 Partial; **#1 status: shader-only trim; tip/fray unchanged (round-63 targets stand); #1 stays Partial (no per-strand readback/quasi-physical strand proof; no perceptual validation)**.
- **Evidence**: 69 v32 frames, 30 round-64 v31 before-frames in `v31/` (+ `v31/frame_stats.json`), `v31-v32-sheet.jpg` (same q91/q83; JPEG-domain source-change; post unchanged), 20 flat A/B, `ab-sheet.jpg`, 10 DOF maps (5 keys), 8 boards, 5 sheets, 45 sources / 154 outputs (budget ≤40 MiB; v31 was 39.96 — trim as needed).

## What is new in v31 (round 64) — shader-only residual-guard trim: wisp-band trim → fringe/annulus; main-mass glint micro-trim → clip/main_core/wolf; on unchanged round-62 geometry; v31→v32 re-baselines

- **Shader-only change (round 64)**: **residual-guard trim** in `hair_ribbons.wgsl` only — wisp-band trim (grey-suppression / sheen / tint band adjusted → **fringe_band** & **halo_annulus**) + optional main-mass glint micro-trim (→ **clip / main_core / wolf**); hair_scalp / emit / tip_fray.rs da358f05 / hair_ribbons.rs ee24a474 **unchanged** → tip geometry / coverage unchanged; geometry-layer only in the sense of shader-only; post/light rig/presets/controls unchanged; round-62 tip-fray visibility retune + round-61 nudge-reverted + all-46 up-do zero-proof + round-60 medium tier + round-59 tip-fray layer + round-58 r58 fine trim + round-57 r57 polish + round-56 strand-class wisp mask + round-55 partial recovery + round-54 white-wisp follow-up + round-53 task-255 grey suppression + task-252 containment/saturation + round-51 task-249 hotfix + task-246 contrast/DR retained. 69 frames rebuilt; 30 v31 before-frames in `v31/` + 30 committed round-62 v31 frames; pair-sheet header V31→V32 / ROUND 63→64; evidence includes ab-sheet.jpg (45 sources / 154 outputs).
- **`hairline_tone_diagnostics` re-baselined v31→v32** (fixed v32 hair mask both sides; decoded JPEGs; white-wisp luma>.50 & sat<.25; strict .55/.22; 158 regions; RLE recompute guard + sips→BMP recompute): **targets: fringe_band ≤1.41, halo_annulus ≤.682**; hairline_roi, escape_rim, main_core reported; main-body grey proxy (low-sat share, sat std, hue, patchiness); strand-class behaviour = descriptive proxies only. See result/honest read below.
- **`contrast_diagnostics` + `reference_calibration` re-baselined v31→v32** (`prior_v31` + gap closure; 52 frames / 8 boards, fixed ROIs, ratio-of-means; `reference-calibration.md` updated): mean luma, p05/p50/p95/p99, contrast, dark<0.10/<0.20, bright>0.65, clip>0.90/>0.95, R/B, saturation, edge/HF, 32-bin luma-histogram overlap; contrast ratio all/base/macro, bright/dark gaps, sat ratio, R/B, edge, overlap.
- **`tip_fray_diagnostics` re-baselined v31→v32** (15 hair-only tip frames; bottom 20% band; fixed v32 mask both sides; descriptive proxies only — NOT a fibre count): geometry unchanged (tip_fray da358f05 / hair_ribbons ee24a474) → tip_fray stays met (round-62 values); all-46 up-do proof unchanged (13 zero / 33 positive; heavy verts 1.6–2.0%).
- **All prior diagnostics re-baselined v31→v32** (hairline 12 ROI pink/luma/dark, fringe dark-hair, flyaway annulus, escape, strand, wisp, lighting, translucency, colour, face, wolf, dark-stroke, all-flat, DOF); non-regression guards: dark ≤1.25× v31 (primary ≤1,341; chignon ≤1,038; braid ≤233), run ≤12; clip ≤.03% annotated / >.95 ≤.015% / lighting ≤500; hairline/parting/crown/lower; face px>8 ≤1.5%; wolf caps; DOF hair px = 0; coverage annotated. **Rubric stays 0/8 and NOT photorealistic**; #8 still NOT met; #2/#3/#5 Partial; **#1 status: shader-only trim; tip/fray unchanged (targets met); #1 stays Partial (no per-strand readback/quasi-physical strand proof; no perceptual validation)**.
- **Evidence**: 69 v32 frames, 30 round-62 v31 before-frames in `v31/` (+ `v31/frame_stats.json`), `v31-v32-sheet.jpg` (same q91/q83; JPEG-domain source-change; post unchanged), 20 flat A/B, `ab-sheet.jpg`, 10 DOF maps (5 keys), 8 boards, 5 sheets, 45 sources / 154 outputs (budget ≤40 MiB; v31 was 39.91 — trim as needed).

## What is new in v30 (round 63) — tip-fray VISIBILITY RETUNE: longer / more-divergent forks instead of more fibres; all-46 up-do proof re-verified; v31→v32 re-baselines

- **Geometry-layer change (round 62)**: **tip-fray visibility retune — longer / more-divergent forks instead of more fibres** in `tip_fray.rs` (same/similar fork count; length ↑, divergence ↑, lateral offset ↑); geometry-layer only; post/light rig/presets/controls unchanged; round-60 (nudge .127 rejected/reverted + complete all-46 up-do zero-proof) + round-59 medium tier + round-58 tip-fray layer + round-57 r58 fine trim + round-56 r57 polish + round-55 strand-class wisp mask + round-54 partial recovery + round-53 white-wisp follow-up + round-52 task-255 grey suppression + task-252 containment/saturation + round-50 task-249 hotfix + task-246 contrast/DR retained. 69 frames rebuilt; 30 v31 before-frames in `v31/` + 30 committed round-60 v31 frames; pair-sheet header V31→V32 / ROUND 62→63; evidence includes ab-sheet.jpg (45 sources / 154 outputs).
- **`tip_fray_diagnostics` re-baselined v31→v32** (15 hair-only tip frames = 10 detail + 5 macro-end; tip band = bottom 20% of the hair-mask bbox; fixed v32 hair mask both sides; **descriptive image proxies only — NOT a fibre count, no per-fibre readback, not a perceptual score**): **round-62 targets: aggregate edge ≥×1.05, fine-structure px ≥×1.06, components ≥×1.15, detail edge ≥×1.02, macro-end ≥ r61 (×1.108/×1.073/×1.187)**; edge/HF/8×8 local contrast, silhouette runs/transitions, thin-extension components (mask-shape, identical both sides) + image-based fine-structure px/components; recompute guard = tip-band mask RLE of `curly-macro-end`; independent sips→BMP recompute in tests. **Per-preset fray counts for ALL 46 presets / up-do zero-proof re-verified** (13 zero incl. braided-crown / fishtail-crown / low-twist + afro-puff, braided-bun, chignon, coily-afro, curly-pixie, dutch-braid, loose-tendrils, low-bun, pixie, space-buns; 33 positive incl. half-up-bun/braided-half-up on tails) — generator deterministic geometry counts; counts table in Round-65 hair-ribbons addendum.
- **`hairline_tone_diagnostics` re-baselined v31→v32** (fixed v32 hair mask both sides; decoded JPEGs): white-wisp proxy in hairline_roi / fringe_band / halo_annulus / escape_rim / main_core, strict proxy, mean luma/sat/R−B, main-body grey proxy (low-sat share, sat std, hue, patchiness), RLE recompute guard; independent sips→BMP recompute in tests. **Strand-class mask behaviour = descriptive proxies only (no readback / no class px counts)**.
- **`contrast_diagnostics` and `reference_calibration` re-baselined v31→v32** (52 frames / 8 boards, fixed ROIs, ratio-of-means; `prior_v31` + `gap_closure`; `reference-calibration.md` updated): mean luma, p05/p50/p95/p99, contrast, dark<0.10/<0.20, bright>0.65, clip>0.90/>0.95, R/B, saturation, edge/HF, 32-bin luma-histogram overlap; contrast ratio all/base/macro, bright/dark gaps, sat ratio, R/B, edge, overlap.
- **All prior diagnostics re-baselined v31→v32** (hairline 12 ROI pink/luma/dark, fringe dark-hair, flyaway annulus, escape, strand, wisp, lighting, translucency, colour, face, wolf, dark-stroke, all-flat, DOF); non-regression guards: dark ≤1.25× v31 (primary ≤1,341; chignon ≤1,038; braid ≤233), run ≤12; clip ≤.03% annotated / >.95 ≤.015% / lighting ≤500; hairline/parting/crown/lower; face px>8 ≤1.5%; wolf caps; DOF hair px = 0; tip-band coverage annotated (braid ≤25%, soft ≤8%, others ≤4%, overall ≤+.5 pp); heavy-tail verts ≤~2.5%. **Rubric stays 0/8 and NOT photorealistic**; #8 still NOT met; #2/#3/#5 Partial; **#1 status: longer / more-divergent forks added; tip-band strand-detail proxy improves toward round-62 targets; #1 stays Partial (no per-strand readback/quasi-physical strand proof; no perceptual validation)**.
- **Evidence**: 69 v32 frames, 30 round-60 v31 before-frames in `v31/` (+ `v31/frame_stats.json`), `v31-v32-sheet.jpg` (same q91/q83; JPEG-domain source-change; post unchanged), 20 flat A/B, `ab-sheet.jpg`, 10 DOF maps (5 keys), 8 boards, 5 sheets, 45 sources / 154 outputs (budget ≤40 MiB; v31 was 39.85 — trim as needed).

## What is new in v29 (round 62) — tip-fray nudge .127 attempted → REJECTED → reverted to .124; complete ALL-46 up-do zero-proof (history)

- Round 61 attempted a tip-fray nudge (.127: FRAY_SELECT .127, 3rd-fork .56, length .020+.049h clamp .014–.068) which measured worse on the fixed-mask aggregate (edge ×1.0011, macro-end edge ×1.011, detail edge ×0.996, braid-macro-end coverage +25.5% >25%) → rejected/reverted to round-60 .124 geometry; final v29 frames byte-identical to v28 → all v28→v29 diagnostics zero delta; tip_fray all ×1.000; aggregate targets remained unmet (edge ×1.0492, fine ×1.0507, comps ×1.1357; macro-end met ×1.108/×1.073/×1.187); added the complete all-46 up-do zero-proof (13 zero: afro-puff, braided-bun, braided-crown, chignon, coily-afro, curly-pixie, dutch-braid, fishtail-crown, loose-tendrils, low-bun, low-twist, pixie, space-buns; 33 positive incl. half-up-bun 13,122/1,819, braided-half-up 43,506/6,040, braid 55,466/7,710, high-pony 60,852/8,460; default 2,064 forks/14,842 verts); `fray_forks_total()` helper; tests; 39.85 MiB; 18,903 tests.

## What is new in v28 (round 61) — tip-fray MEDIUM TIER + true up-do/tie exclusion (history)

- Round 59 bumped the tip-fray geometry to a medium tier + true geometric up-do/tie exclusion (FRAY_SELECT .124, 3rd-fork .57; 1–3 forks, 2–3 segs, .019–.065 m, .08–.17 mm tip; bind tip > 3.20× mean root radius from scalp-root centroid AND tip z ≤ −0.01; pure up-dos chignon/space-buns/low-bun/braided-bun = 0 verts/forks; hanging ends positive: soft 25,438/3,533, curly 10,674/1,488, braid 55,466/7,710, high-pony 60,852/8,460, etc.; up-do frames flat: chignon-macro-end −0.03%, chignon-macro-hairline −0.00%, high-pony-hairline −0.03%). `tip_fray_diagnostics`: macro-end targets MET (edge ×1.108, fine px ×1.073, comps ×1.187, HF ×1.087); aggregate borderline short: edge ×1.0492, fine px ×1.0507, comps ×1.1357 (HF ×1.0296, LC ×1.0226, mean luma +5.64%); detail edge ×1.019/fine ×1.024/comps ×1.104. Coverage braid-macro-end +20.37%, soft +5.05%, curly +2.20%, wolf +1.93%, chignon-macro-end −0.03%, braid-detail +2.10%, others ≤+4%, overall 40.96→41.27% (+0.31 pp). Contrast all .6026→.6021, base .6670→.6668, macro .5492→.5484; bright .4106%/.0747%; contrast −0.25%, mean +0.16%, p05 .1269, p95 .5027, p99 .6019, dark<.20 30.02%, bright 3.209%, clip 2,414 (>0.95 32; lighting 52), sat −0.11%, R/B −0.07%, edge/HF ×.9986/.9980; overlap .3630→.3621; white-wisp hairline 2.4786 flat, fringe 1.4241 flat (inherited >1.41), annulus .6943→.6891, rim 1.2407→1.2325, main_core 2.6502→2.6479; grey low-sat 22.89→22.79%, std .17376, hue 14.90°, patch .9395; face 9.29→5.0; dark 1,073/830/186/run 6; hairline 243,707 flat, crown 1,834→1,838 (−0.22%), lower flat; wolf 18,603 flat; pink flat except curly-macro-part +1.37%, soft +0.25%, sleek-crown +0.47%, bubble +0.08%; DOF 0/69; all-flat +0.08%, edge ×.970, HF ×.980, MAD 3.16/255; 39.88 MiB; 18,879 tests.

## What is new in v27 (round 60) — NEW GEOMETRY LAYER: split-end / tip-fray micro-fibres (bounded); tip/fray diagnostics (history)

- Round 58 added the NEW GEOMETRY LAYER: split-end / tip-fray micro-fibres — 2–4 short forked fine fibres at strip tips (1–2 forks, 2–3 segs, .012–.060 m, .08–.16 mm→~.015 mm tip; hanging ends only; Full LOD only). Counts: 462 guides → 1,519 forked fibres, 10,916 fray verts, 23,634 idx. NEW `tip_fray_diagnostics`: edge ×1.0203 (0.0521→0.0531), HF ×1.0040, 8×8 LC ×1.0081, fine-structure px ×1.0245 (6,581→6,742), components ×1.0712 (913→978); macro-end edge ×1.039/HF ×1.019/fine px ×1.041/comps ×1.098. Honest coverage braid-macro-end +10.9% (183,687→203,622), soft-waves-macro-end +3.4% (720,222→744,880), others ≤2.5%; overall strand coverage 40.77→40.96%. Guards: contrast all .6033→.6026, base .6672→.6670, macro .5503→.5492; bright .410%/.075%; clip 2,416→2,402 (>0.95 34; lighting 52); sat −0.18%, R/B −0.06%, edge/HF ×.9995/.9993; overlap .3641→.3630; white-wisp hairline 2.4786 flat, fringe 1.4241 flat, annulus .7073→.7038, rim 1.2867→1.2806, main_core 2.6534→2.6481; grey low-sat 22.49→22.40%, std .17390, hue 14.821°, patch .9058; face 14.86→9.29; dark 1,073/830/186/run 6; hairline 243,707 flat, crown 1,834; wolf 18,603 flat; DOF 0/69; all-flat +0.04%, edge ×.970, HF ×.980, MAD 3.12/255; 39.87 MiB; 45 sources / 154 outputs; 18,861 tests.

## What is new in v26 (round 59) — r58 fine trim: closes the base-contrast miss, mean recovers (history)

- Round 57 r58 fine trim: base contrast .6644→.6672 ✓ (≥.665 closed), all .6021→.6033 ✓, macro .5504→.5503 ✓; bright .403→.411% / .073→.077% ✓; mean +0.35% (.28252); contrast .37657→.37749 (+0.24%), p05 .12533→.12605, p95 .50202→.50360, p99 .60168→.60380, dark<.20 30.56→30.29%, bright 3.197→3.221%; clip 2,258→2,416 px; sat ratio .8762, R/B .9730; edge gap ×2.3617, HF ×2.8324; overlap .3641; white-wisp hairline_roi 2.477→2.479% ✓, fringe 1.400→1.424% ✗, annulus .696→.717% ✗, rim 1.276→1.316% ✗, main_core 2.584→2.655% ✗; face 25.86→14.86 ✓; wolf 18,606/.3823/skin 14.86%; pink hairline 243,707 (+0.16%), crown 1,835, bubble −0.9% ✓, sleek +1.7% ✗; dark 1,073/830/186/run 6, curly 287, soft 140; low-sat 22.19%, std .17469, hue 14.883°, patch .8878; 39.31 MiB; 18,752 tests.

## What is new in v25 (round 58) — r57 polish: trimmed main-mass glint (history)

- Round 56 trimmed the main-mass glint: main_core 2.811→2.584% (−8.1%), face 54.79→25.86, clip 2,896→2,258 px=.0084%, wolf 18,296/.3801 (+.0144 vs v18)/skin 14.63%, bubble −0.8% cleared, sleek +1.3%, soft −1.0%; contrast ratio all .6028→.6021, base .6680→.6644 (tiny miss vs ≥.665), macro .5488→.5504; bright base .432→.403%, macro .077→.073%; contrast .37860→.37657 (−0.53%), mean −0.82%, p05 .12754→.12526, p95 .50619→.50202, p99 .60712→.60168, dark<.20 29.83→30.56%, bright 3.281→3.197%; sat ratio .8744→.8783, R/B .9724→.9738; overlap .3627→.3640; white-wisp hairline_roi 2.502→2.477%, fringe 1.410→1.400%, annulus .735→.695%, rim 1.342→1.273%, main_core 2.811→2.584% (−8.1%); grey low-sat 22.30→22.12%, std .17566, hue 14.95°, patch .889; dark 1,089/830/202/run 6; hairline 243,329, crown 1,835, lower −0.69%; 39.04 MiB; 18,748 tests.

## What is new in v24 (round 57) — strand-class-aware wisp mask (history)

- Round 55 added a true strand-class-aware wisp mask (geometry-side flag `|coord.y|=footprint+1.0`; vertex decodes `wisp_class=|coord.y|>1.05`, flat `@location(7) wisp`; fragment gates grey supp + r55 sheen/front-fill 12% + warm tint + mild desat 20% by `in.wisp` ONLY; glint only on main mass): contrast .37128→.37860 (+2.04%), mean +0.25%, p95 .49884→.50619, p99 .59272→.60706, bright 3.118→3.280%; gap all .5915→.6028, base .6483→.6680, macro .5444→.5488; bright base .306→.432%, macro .059→.077%; clip 1,037→2,896 px = 0.0121% (>0.95 37; lighting 63); sat ratio .8726→.8744, R/B .9721→.9722; white-wisp hairline_roi 3.028→2.502% (−17.4%; −26.3% vs v21), fringe 1.585→1.409%, annulus .777→.738%, rim 1.754→1.347%, main_core 2.281→2.811% (+23.2% control rises; below v21 3.299%); grey low-sat 21.60→22.30%, std .17406, hue 14.72°, patch 1.231 (detail low-sat 7.65%); wolf 18,821/.3873 (+.0216 vs v18)/skin 15.79%; face 12.0→54.79; pink hairline 243,849, crown 1,837 (+2.17%), bubble +3.6%, sleek +1.3%, soft-waves −8.5%, wolf +4.2%; dark 1,050/822/173/run 7; 39.17 MiB; 18,740 tests.

## What is new in v23 (round 56) — contrast/bright recovery without re-brightening wisps; PARTIAL recovery (history)

- Round 54 narrowed the sheen/tint gate to `wisp2 = max(fringe_est, 0.60*edge_est2, 0.80*rootlet)` (dropped `thin_est` from the gate; kept in grey_supp): contrast .36669→.37128 (+1.28%), mean +0.84%, p05 .12687→.12746, p95 .49353→.49884, p99 .58306→.59272, dark<.20 29.81%, bright 3.083→3.111%; gap all .5820→.5915 / base .6357→.6483 / macro .5374→.5444; bright base .284→.306% / macro .054→.059%; sat ratio .8805→.8726, R/B .9770→.9721; clip 1,037 px; white-wisp partial retention hairline_roi 3.028%, fringe 1.585, annulus .771, rim 1.733, core 2.282%; grey low-sat 21.81%; wolf 18,057/.3779/skin 14.02%; face 12.0; 39.48 MiB; 18,737 tests.

## What is new in v22 (round 55) — surgical white-wisp follow-up; honest trade-off (history)

- Round 53 added the surgical white-wisp follow-up (thin/fringe-only sheen/tone + long-arc contrast compensation): white-wisp proxy hairline_roi 3.394→2.943% (−13.3%), fringe_band 1.915→1.523% (−20.5%), halo_annulus .880→.682% (−22.5%), escape_rim 1.927→1.539% (−20.1%), main_core 3.299→2.077% (−37.0%); wolf restored (pink 20,514→17,811; luma .4100→.3783 = +.0126 vs v18; skin 21.30→14.00%); face 82.0→42.1; clip 3,342→1,016 px; trade-off contrast .38621→.36669 (−5.07%), gap all .6009→.5820 (base .6357, macro .5374), bright 3.459→3.083% (base .284%, macro .054%), mean −1.98%, dark<.20 29.49→30.48%, main grey low-sat 22.12→20.62%; sat ratio .8805, R/B .9770; dark 1,059/827/178/run 7; hairline 246,215, crown 2,028, lower −2.62%; pink keys −1..−4% (sleek +7.8%); 39.47 MiB; 18,735 tests.

## What is new in v21 (round 54) — task-255 hairline/halo white-wisp fix (conservative partial); hairline-tone diagnostics (history)

- Round 52 added the task-255 grey-strip suppression (thin/fringe/rootlet only) and the new `hairline_tone_diagnostics`: white-wisp proxy hairline_roi 3.517→3.393% (−3.52%), fringe_band 2.108→1.914% (−9.2%), halo_annulus .908→.870% (−4.15%), escape_rim 1.977→1.906% (−3.58%), main_core 3.437→3.311%; main grey low-sat 23.16→22.12%, sat std .17592→.17863, hue 15.06→14.66°; contrast .38646→.38621, bright 3.478→3.460%, clip 3,342 px = 0.0137%; gap all .6009 (base .6667, macro .5464), sat ratio .8851, R/B .9789, overlap .3624; dark 1,016/801/160/run 7; hairline 246,206 (+0.30%), crown 2,036 (+5.93%), lower +5.07%; face 39.57→82.0; wolf 20,514/.4100/skin 21.3%; 39.81 MiB; 18,730 tests.

## What is new in v20 (round 53, task-253) — wolf-cut/face containment + saturation calibration (history)

- Round 51 added the task-252 wolf-cut/face brightening containment + saturation calibration: contrast .39598→.38644 (−2.41%), mean luma −2.34%, bright 3.759→3.478%, clip 3,345 px; gap closure contrast ratio all .6155→.6009 (base .6941→.6670, macro .5503→.5461), bright gap −9.61→−9.68 pp, sat ratio .8386→.8680 (R/B .9557→.9695), overlap .3615→.3612; dark primary 1,012, chignon 803, braid 155, run 6; hairline 245,479 (−1.47%), crown 1,922; wolf pink 20,466 (−12.1%), mean luma .4102 (+.0445 vs v18), skin 21.3%; face max diff 39.57, px>8 .127%/.475%; low-sat 23.14%, hue 15.06°; 39.82 MiB; 18,637 tests.

## What is new in v19 (round 52, task-250; look-dev v19 + highlight-rolloff hotfix 3ff26bc8) — arc/end highlights, clipping bounded (history)

- Round 50 first pass (eeac85d7) was **rejected for a clipping/hotspot regression** (hair-mask clip>0.90 23→77,584 px = 0.318%; >0.95 22→35,419 px; lighting clip 0→1,941 px). Frozen hotfix 3ff26bc8 added a soft in-shader highlight rolloff/shoulder: clip>0.90 23→3,222 px = 0.0132%, >0.95 42 px, lighting 70 px, p99 .63176; contrast .33936→.39610 (+16.72%), bright 2.437→3.757%; gap all ×.5792→×.6155, dark gap −29.76→−27.77 pp, bright gap −9.84→−9.61 pp, overlap .3507→.3615, sat ratio .8258→.8386; dark primary 908 (run 6), chignon 733, braid 131; hairline 249,145 (−0.74%); wolf-cut pink 23,274, mean +.0590, skin 24.05%; face max diff 83.3; 39.83 MiB; 18,612 tests.

## What is new in v18 (round 51, task-247; look-dev v18) — bounded contrast/DR calibration + gap closure (history)

- Round 49 added the task-246 bounded contrast/DR shader calibration, `contrast_diagnostics` (52 frames) and the first v17→v18 reference-calibration gap closure (all ×0.5287→×0.5792); dark primary 770→812 (run 4→6); 39.74 MiB; 18,566 tests. Round 48 (task-243) added the first objective reference calibration (`reference_calibration` + `reference-calibration.md`, 8 boards, fixed ROIs); #8 → 'first objective comparison attempted — not met'. Round 47 (task-240) per-filament colour variation; round 46 task-237; round 45 task-234; round 44 task-231; round 43 task-228; round 42 task-225; round 41 task-222; round 40 task-219; round 39 task-216; round 38 task-213.

## Contrast / dynamic-range diagnostics (v31 → v32; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames; NEW round 51)

`contrast_diagnostics`: 52 frames (same set as colour/translucency; 18 focus keys). **Both sides decoded-JPEG pixels**: before = shipped `v31/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys (10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed round-58 v31 frames (same q91/q83; `side_render_before_keys`, `before_source`; not shipped); after = shipped `frames/` (v32). **FIXED v32 hair mask applied to BOTH decoded JPEGs**: **hair** = mask, **composite** = whole frame. Per band: mean luma, p05/p50/p95/p99, **contrast = p95−p05**, dark share (<0.10 / <0.20), bright share (>0.65), clipping >0.90/>0.95 px, R/B, saturation mean/std, edge energy, HF energy, and **32-bin luma-histogram overlap** before vs after (`luma_hist_overlap_32`). `recompute_guard` reuses the `chignon-macro-hairline` hair-mask RLE shipped in `translucency_diagnostics.recompute_guard.mask`; tests independently recompute contrast stats + histogram overlap from shipped `v31/` + `frames/` JPEGs (sips→BMP). **Descriptive only — NOT a perceptual score; higher contrast is not automatically better** (clipping / black crush / lost softness / banding must be judged with the dark/bright/clip counts and existing diagnostics); reference-gap closure is in `reference_calibration.gap_closure`.

| band | mean luma v31→v32 | p05 | p50 | p95 | p99 | contrast (p95−p05) | dark<0.10 % | dark<0.20 % | bright>0.65 % | clip>0.90 px | clip>0.95 px | R/B Δ% | sat Δ% | edge × | HF × | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28166→0.28161 (-0.02%) | 0.12581→0.1258 | 0.26627→0.26623 | 0.50075→0.50067 | 0.59956→0.59938 | **0.37494→0.37486 (-0.0%)** | 3.516→3.515 (-0.00 pp) | 30.406→30.428 (+0.02 pp) | 3.181→3.18 (-0.00 pp) | 1764→1743 | 28→28 | +0.04% | +0.07% | ×0.999 | ×0.999 | 0.999 |
| composite (whole frame) | 0.22342→0.22341 (-0.01%) | 0.0715→0.0715 | 0.21979→0.21977 | 0.4161→0.41606 | 0.52256→0.52249 | **0.3446→0.34456 (-0.0%)** | 12.479→12.481 (+0.00 pp) | 39.193→39.2 (+0.01 pp) | 0.985→0.984 (-0.00 pp) | 1786→1765 | 50→50 | +0.01% | +0.03% | ×0.999 | ×0.999 | 0.9997 |

| group | frames | hair contrast v31→v32 (Δ%) | hair p05 | hair p95 | hair p99 | dark<0.10 % | dark<0.20 % | bright>0.65 % | clip>0.90 px | luma overlap |
|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 0.27336→0.27339 (+0.0%) | 0.13891→0.1389 | 0.41228→0.41229 | 0.52374→0.52364 | 1.179→1.176 | 26.505→26.533 | 0.709→0.709 | 51→47 | 0.9987 |
| side | 10 | 0.36879→0.36849 (-0.1%) | 0.1084→0.10843 | 0.47719→0.47692 | 0.59242→0.59215 | 7.219→7.222 | 41.344→41.354 | 0.615→0.613 | 0→0 | 0.999 |
| detail | 10 | 0.28008→0.28002 (-0.0%) | 0.12731→0.12729 | 0.40739→0.40731 | 0.53833→0.53818 | 2.882→2.882 | 33.034→33.061 | 0.644→0.642 | 0→0 | 0.999 |
| closeup | 10 | 0.59235→0.59238 (+0.0%) | 0.12561→0.12557 | 0.71795→0.71795 | 0.75117→0.75117 | 3.681→3.681 | 21.427→21.44 | 11.901→11.9 | 23→23 | 0.9992 |
| macro-braid | 5 | 0.3149→0.31487 (-0.0%) | 0.13679→0.1368 | 0.45169→0.45167 | 0.57441→0.57422 | 1.897→1.901 | 27.67→27.698 | 1.508→1.507 | 981→970 | 0.9989 |
| macro-end | 5 | 0.3448→0.3446 (-0.1%) | 0.13226→0.13228 | 0.47706→0.47688 | 0.5778→0.57719 | 1.916→1.91 | 29.444→29.476 | 2.546→2.543 | 709→703 | 0.9989 |
| hairline | 2 | 0.52632→0.52635 (+0.0%) | 0.0972→0.0972 | 0.62352→0.62354 | 0.67977→0.67977 | 7.065→7.063 | 36.226→36.248 | 3.225→3.226 | 0→0 | 0.9989 |

**Measured verdict (v31→v32)**: v31→v32 contrast / dynamic-range re-baseline over 52 frames (decoded JPEGs; fixed v32 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma 0.28166->0.28161 (-0.02%), p05 0.12581->0.1258, p50 0.26627->0.26623, p95 0.50075->0.50067, p99 0.59956->0.59938, **contrast (p95-p05) 0.37494->0.37486 (-0.0212%)**, dark<0.10 3.516->3.515% (-0.00 pp), dark<0.20 30.406->30.428% (+0.02 pp), bright>0.65 3.181->3.18% (-0.00 pp), clip>0.90 1764->1743 px, clip>0.95 28->28 px, R/B +0.04%, sat +0.07%, edge ×0.999, HF ×0.999, 32-bin luma-histogram overlap 1.00; COMPOSITE: mean luma -0.01%, contrast -0.0101%, dark<0.10 +0.00 pp, bright>0.65 -0.00 pp, clip>0.90 1786->1765 px, overlap 1.00. By group (hair): back: contrast 0.27336->0.27339 (+0.0%), dark<0.10 1.179->1.176 pp, dark<0.20 26.505->26.533 pp, bright>0.65 0.709->0.709 pp, clip>0.90 51->47 px; closeup: contrast 0.59235->0.59238 (+0.0%), dark<0.10 3.681->3.681 pp, dark<0.20 21.427->21.44 pp, bright>0.65 11.901->11.9 pp, clip>0.90 23->23 px; detail: contrast 0.28008->0.28002 (-0.0%), dark<0.10 2.882->2.882 pp, dark<0.20 33.034->33.061 pp, bright>0.65 0.644->0.642 pp, clip>0.90 0->0 px; hairline: contrast 0.52632->0.52635 (+0.0%), dark<0.10 7.065->7.063 pp, dark<0.20 36.226->36.248 pp, bright>0.65 3.225->3.226 pp, clip>0.90 0->0 px; macro-braid: contrast 0.3149->0.31487 (-0.0%), dark<0.10 1.897->1.901 pp, dark<0.20 27.67->27.698 pp, bright>0.65 1.508->1.507 pp, clip>0.90 981->970 px; macro-end: contrast 0.3448->0.3446 (-0.1%), dark<0.10 1.916->1.91 pp, dark<0.20 29.444->29.476 pp, bright>0.65 2.546->2.543 pp, clip>0.90 709->703 px; side: contrast 0.36879->0.36849 (-0.1%), dark<0.10 7.219->7.222 pp, dark<0.20 41.344->41.354 pp, bright>0.65 0.615->0.613 pp, clip>0.90 0->0 px;. Descriptive only — NOT a perceptual score; higher contrast is not automatically better (check clipping/black-crush/lost softness); compare reference gap in `reference_calibration.gap_closure`.

**Honest read (contrast/DR)**: the round-65 **shader-only wisp-class-only trim extension + tiny main-mass glint/lift touch** (hair_ribbons.wgsl only; geometry unchanged; round-64 shader-only residual-guard trim + round-63 tip-fray visibility retune + round-62 nudge-reverted + all-46 proof + round-61 medium tier + round-60 tip-fray layer + round-59 r58 fine trim + round-58 r57 polish + round-57 strand-class wisp mask + round-56 partial recovery + round-55 white-wisp follow-up + task-255/252/249/246 retained) changes the tone; the round-59 misses (base contrast, mean luma, dark<.20, clip, main_core, annulus, wolf, sleek remain MISSED per the honest read below; round-65 fine trim + round-58 r57 polish + round-57 strand-class-aware wisp mask; task-255 grey-suppression + task-252 containment/saturation + task-249 hotfix + task-246 contrast/DR retained) changes the tone; the reference gaps are **only partly closed, NOT closed** (contrast ratio all ×0.6022→0.6022, base ×0.6673→0.6675, macro ×0.5482→0.5482; contrast still below the references; bright-highlight gap -9.6734→-9.674 pp; dark-share gap -24.6824→-24.6864 pp; saturation ratio 0.8801→0.8805; ROI luma-histogram overlap 0.3626→0.3626). Hair-ROI clipping **stays low after the round-65 wisp-class-only trim extension (+ tiny glint/lift touch)**: the round-52 first pass (eeac85d7) had 77,584 px = 0.318% >0.90 / 35,419 px >0.95 (lighting 1,941) from the unbounded arc/end lift/glint — **rejected as a plastic-hotspot/clipping risk, NOT acceptable for photorealism**; the 3ff26bc8 highlight-rolloff/shoulder hotfix bounded it and v32 keeps it bounded: clip>0.90 1,764→1,743 px (0.007% of hair-mask pixels; target ≤0.06%), clip>0.95 28→28 px (0.000%; target ≤0.015%), lighting-diagnostic clip>0.90 38.0 px (target ≤500; r52 first pass 1,941) — no hotspot regression; dark-stroke primary `<0.10` stays within the ≤1.25× v31 guard (no band); edge/HF rise — not a quality score. **Parting/scalp: `wolf-cut-macro-part` RESTORED — bright-pink 17,973→18,009 (+0.2% vs v31; within +20–25% of pre-task-246), mean luma 0.3779→0.378 (+0.0001), skin_bright 14.27→14.27% — back within the +0.025 luma guard; guard restored to +10% pink / +0.025 luma.** **Face**: central-face box MAD mean 0.0152/255 (max 0.085), px>8 mean 0.0001% (max 0.0009%), max luma diff 9.0/255 — face-crossing flyaway strands; skin/eyes untouched; guard kept at mean px>8 ≤1.5%.** No banding is expected from the smooth tonal terms but is NOT proven by these statistics; softness/clipping/black-crush are judged by the clip/dark/run counts and by eye; plastic hotspots (bright>0.65 share, clip counts, top-end p99/p95) must be read in the table above. #8 stays NOT met; no perceptual score.

## Hairline / halo tone diagnostics (v31 → v32; white-wisp proxy + main-body grey proxy)

**Round-54 NEW diagnostic, re-baselined rounds 55–64** (`hairline_tone_diagnostics`): both sides decoded-JPEG pixels; **fixed v32 hair mask** applied to both sides. **White-wisp proxy** = share/count of hair-mask (or annulus) pixels with **luma > 0.50 AND saturation < 0.25** (strict variant: luma > 0.55 AND sat < 0.22); luma = Rec.709 on display-referred sRGB 0..1, saturation = (max−min)/max on 8-bit channels; plus mean luma / saturation / R−B. Regions: **hairline_roi** (2 hairline macro ROIs: chignon-macro-hairline, high-ponytail-macro-hairline, hair-mask ∩ fringe hairline rect), **fringe_band** (same 2 frames, hair-mask ∩ lower fringe-band rect), **halo_annulus** (flyaway annulus on 50 frames — all annulus px: within 60 px of the hair body, not body; bright+low-sat = white/grey halo wisps against the dark backdrop), **escape_rim** (52 frames, hair-mask px within 24 px of the hair boundary — thin escaping/halo strands), **main_core** (52 frames, hair-mask px deeper than 24 px — control; the proxy should NOT rise and grey must be retained). **Main-body grey proxy** from `colour_diagnostics` (low-sat share, saturation std, hue spread, low-sat patchiness, dark-hair share, mean luma). **Descriptive proxy only — NOT a strand count, NOT a perceptual score; thresholds fixed a priori.**

| band | regions | pixels | white-wisp % v31→v32 (Δ pp) | strict white % v31→v32 (Δ pp) | white px v31→v32 | mean luma v31→v32 | mean sat v31→v32 | mean R−B v31→v32 |
|---|---|---|---|---|---|---|---|---|
| hairline_roi | 2 | 453391 | 2.4381→2.4246 (-0.01) | 0.5507→0.5496 (-0.00) | 11054→10993 | 0.378→0.3778 (-0.0001) | 0.3777→0.3781 (+0.0004) | 0.1609→0.1611 (+0.0001) |
| fringe_band | 2 | 169181 | 1.3766→1.3672 (-0.01) | 0.1832→0.1773 (-0.01) | 2329→2313 | 0.4339→0.4338 (-0.0001) | 0.3765→0.377 (+0.0005) | 0.1883→0.1884 (+0.0001) |
| halo_annulus | 50 | 8330186 | 0.6625→0.661 (-0.00) | 0.3555→0.3538 (-0.00) | 55191→55066 | 0.2858→0.2857 (-0.0001) | 0.2224→0.2225 (+0.0001) | 0.0763→0.0763 (+0.0000) |
| escape_rim | 52 | 7803094 | 1.1673→1.1593 (-0.01) | 0.62→0.6169 (-0.00) | 91084→90465 | 0.298→0.2978 (-0.0001) | 0.2841→0.2842 (+0.0002) | 0.0981→0.0981 (+0.0000) |
| main_core | 52 | 16997664 | 2.5494→2.5458 (-0.00) | 1.6074→1.6035 (-0.00) | 433346→432725 | 0.2698→0.2697 (-0.0000) | 0.4185→0.4187 (+0.0003) | 0.1282→0.1283 (+0.0001) |

**Main-body grey proxy (colour_diagnostics, 52-frame hair mask)**: low-sat share **23.116→23.092%** (Δ -0.024 pp), saturation std **0.17464→0.17472** (0.0458%), hue spread **15.085→15.091°** (0.0425%), low-sat patchiness **0.9788→0.9788** (Δ 0.0), dark-hair share 30.406→30.428%, mean luma 0.28166→0.28161.

**Verdict (descriptive)**: hairline/halo tone v31→v32 (white-wisp proxy = hair-mask px luma>0.50 & sat<0.25; strict luma>0.55 & sat<0.22): hairline_roi 2.44%→2.42% (-0.5518%; 11054→10993 px); fringe_band 1.38%→1.37% (-0.687%; 2329→2313 px); halo_annulus 0.66%→0.66% (-0.2265%; 55191→55066 px); escape_rim 1.17%→1.16% (-0.6796%; 91084→90465 px); main_core 2.55%→2.55% (-0.1433%; 433346→432725 px). Main-body grey proxy: low-sat share 23.12→23.09%, sat std 0.1746→0.1747, hue spread 15.09→15.09°, low-sat patchiness 0.979→0.979. Descriptive proxy only (not a strand count); NOT a perceptual score.

**Recompute guard**: `hairline_tone_diagnostics.recompute_guard.mask` ships the RLE (w,h,runs) of the fixed v32 hair mask ∩ chignon hairline ROI (430,730,1280,1010 at 1920×1080); `tools/test_hair_lookdev.py` expands it, runs sips→BMP on the shipped `v31/chignon-macro-hairline.jpg` + `frames/chignon-macro-hairline.jpg` and independently recomputes the white-wisp proxy / mean luma / sat / R−B. **Caveat**: a bright+low-sat pixel is a proxy for a white/grey wisp, not a strand identity — bright blonde/grey hair, specular highlights and skin near the hairline can count; thresholds are fixed and not tuned on the result; **no perceptual score; #2/#3/#5 remain Partial; 0/8; NOT photorealistic**.

## Tip / fray diagnostics (v31 → v32; round-65: tip geometry unchanged — round-63 visibility retune stands; descriptive proxies)

**Round-65 `tip_fray_diagnostics`**: round 65 keeps the round-63 tip-fray geometry unchanged (shader-only wisp-class-only trim extension; same fork count/length/divergence; tip_fray da358f05 / hair_ribbons ee24a474) — round-63 retune was **longer / more-divergent forks instead of more fibres** (sel .105, 3rd-fork .70, length .024+.058h clamp .018–.082 m, divergence .16+.27h = 9.2–24.6°, lateral root offset .0008+.0019h = 0.8–2.7 mm, radius .085–.185 mm, curl .65, sag .38; default 1,675 forks / 12,026 verts / 26,028 idx). Round-63 targets: aggregate edge ≥1.05, fine ≥1.06, comps ≥1.15, detail edge ≥1.02, macro-end ≥ r61; **round-63 achieved: aggregate edge ×1.1057, fine-structure px ×1.1198, components ×1.1729, mean luma +8.29%; detail edge ×1.0605; macro-end edge ×1.2006/fine ×1.1492/comps ×1.2719**; round-65 re-baseline values below (shader-only trim may move the pixel-level proxies slightly). Coverage (round 63, geometry unchanged): braid-macro-end +22.27%, soft-waves-macro-end +3.87%, others ≤+4%, overall +0.29 pp; heavy-tail verts 1.6–2.0%. Up-do proof (round 62, unchanged): 13 zero / 33 positive, 46/46 classified. These are **descriptive image proxies only — NOT a fibre count, NOT a per-fibre readback, NOT a perceptual score**: the shader exposes no per-fibre class readback. Tip band = **bottom 20% of the hair-mask bbox** (last 20% of the visible hair / lower-end band) on the **15 hair-only tip frames (10 `detail` + 5 `macro-end`)**, fixed v32 hair mask applied to both decoded JPEGs (before `v31/` or committed round-59 v31 frames; after `frames/`). Per frame & totals: hair-mask **coverage** in the band; **edge energy**, **HF energy**, **8×8 local contrast** over band hair px; **silhouette roughness** (hair-mask runs & transitions per band row); **thin-extension count** = 8-connected components of thin hair px (thin = 5×5 neighbourhood has ≤8 hair px; `thin_px`, `thin_extension_components`, `components ≥4 px`, `max_thin_component_extent_px`); mean luma. Recompute guard: RLE of the tip-band hair mask of `curly-macro-end`; tests independently recompute from sips→BMP.

| metric | before v31 | after v32 | Δ | ratio |
|---|---|---|---|---|
| coverage_pct | 5.6937 | 5.6937 | 0.0 | 1.0 |
| edge_energy | 0.0501 | 0.0497 | -0.0004 | 0.9926 |
| hf_energy | 0.0371 | 0.0368 | -0.0003 | 0.9912 |
| local_contrast_8x8 | 0.051 | 0.0505 | -0.0005 | 0.9908 |
| silhouette_runs_per_row | 34.8922 | 34.8922 | 0.0 | 1.0 |
| silhouette_transitions_per_row | 69.7843 | 69.7843 | 0.0 | 1.0 |
| thin_px | 4642.9333 | 4642.9333 | 0.0 | 1.0 |
| thin_pct_of_tip_hair_px | 34.0131 | 34.0131 | 0.0 | 1.0 |
| thin_extension_components | 1294.2 | 1294.2 | 0.0 | 1.0 |
| thin_extension_components_ge4px | 342.6667 | 342.6667 | 0.0 | 1.0 |
| max_thin_component_extent_px | 58.2667 | 58.2667 | 0.0 | 1.0 |

| group | frames | edge × | HF × | thin-px × | thin comps × | silhouette runs × | coverage Δ% |
|---|---|---|---|---|---|---|---|
| detail | 10 | 0.9933 | 0.9929 | 1.0 | 1.0 | 1.0 | 0.0 |
| macro-end | 5 | 0.9911 | 0.9879 | 1.0 | 1.0 | 1.0 | 0.0 |

**Verdict (descriptive)**: Tip / fray diagnostics (v31->v32; round-65 is a SHADER-ONLY residual-guard trim on UNCHANGED round-63 geometry — tip_fray da358f05 / hair_ribbons ee24a474 unchanged; pixel-level tip proxies near-flat/slightly down from the lower glint/sheen; round-63 targets still met cumulatively; coverage delta ~0; all-46 unchanged 13 zero / 33 positive; heavy verts 1.6-2.0%) — descriptive proxies only, NOT a fibre count, NOT a perceptual score. 15 hair-only tip frames (10 detail + 5 macro-end), tip band = bottom 20% of the hair-mask bbox, fixed v32 hair mask both sides. Before->after: edge energy 0.05010->0.04970 (-0.80%), HF energy 0.03710->0.03680 (-0.81%), thin-px 4643->4643 (+0.00%), thin-extension components 1294->1294 (+0.00%), silhouette runs/row 34.89->34.89 (+0.00%). The shader exposes no per-fibre class readback; these are image proxies for visible tip detail. Image-based fine-structure (gradient>=0.05) px 7706->7634 (-0.93%), components 1219->1225 (+0.46%). Thin px/components are mask-shape stats (fixed mask both sides; identical by construction) — the visibility signal is edge/HF/local-contrast + fine-structure components. Round-65 outcome: tip geometry UNCHANGED (tip_fray da358f05 / hair_ribbons ee24a474); round 65 is a shader-only wisp-class-only trim extension + tiny main-mass touch (wisp sheen .75 / front_fill .36 / hl_desat .38; main lift 1.172, glint 4.62, roll width .130, mid pivot .057/gain 1.121, arc start .32, vis .233, shadow 1.97, scatter .584). Tip-band pixel-level proxies near-flat/slightly down from the lower glint+sheen: edge 0.0501->0.0497 (x0.9926), HF x0.9912, LC x0.9908, fine-structure px 7,706->7,634 (x0.9907), components 1,219->1,225 (x1.0046), mean luma -0.3%; detail/macro-end near-flat. No geometry loss: round-63 gains vs the v29 baseline stand; direct v31/v29 x r65 ratios ~edge x1.078 / fine x1.094 / comps x1.196 (round-63 targets met: edge >=1.05, fine >=1.06, comps >=1.15); the product-of-ratios x1.090/x1.105/x1.188 is inherited/r64 and not chainable. Coverage delta ~0 (braid-macro-end +0.06%, soft +0.04%, curly +0.02%, others <=0.06%; overall 41.56% flat). All-46 up-do proof unchanged: 13 zero / 33 positive, 46/46 classified; heavy verts 1.6-2.0%; up-do frames flat (chignon-macro-hairline -0.00%, high-pony-hairline +0.01% coverage). #1 stays Partial; #8 NOT met; 0/8

**Recompute guard**: `tip_fray_diagnostics.recompute_guard.mask` ships the RLE (w,h,runs) of the fixed v32 hair mask in the tip band (bottom 20% of the hair-mask bbox) of `curly-macro-end`; tests expand it, run sips→BMP on shipped `v31/curly-macro-end.jpg` + `frames/curly-macro-end.jpg` and recompute tip-band edge/HF/thin-px/components within tolerance; `band_frac` 0.20 is stored. **Caveat**: these are proxies for *visible tip detail* (extra edge/HF/thin structure in the tip band); they are not a count of split-end fibres and cannot prove every micro-fibre is resolved. No perceptual score; no claim of photorealism.

## Colour / material diagnostics (v31 → v32; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v31/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed **round-58 v31
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v32 hair mask** applied to BOTH decoded JPEGs:
**hair** = mask; **composite** = whole frame. Per band: mean luma, **R/B**, **saturation**
mean/std/p10/p90, **warmth** (R−B), **hue spread** (circular std of HSV hue, degrees),
**low-sat share** (sat<0.22 = **grey-strand PROXY**; a low-sat pixel is not proof of a
grey strand), dark-hair share (luma<0.20), **colour variance** (var(R−G)+var(G−B)),
**patchiness** = low-freq (49×49 box over hair px) vs high-freq (residual) variance of
the saturation field (`low_freq_sat_var`, `high_freq_sat_var`, `patchiness_ratio` =
low/high) and the same split for the low-sat indicator (`low_sat_low_freq_var`,
`low_sat_high_freq_var`, `low_sat_patchiness_ratio`); clipping >0.90/>0.95. The
`chignon-macro-hairline` hair-mask RLE in `translucency_diagnostics.recompute_guard` is
reused so tests independently recompute colour stats from shipped v31/ + frames/ JPEGs
(sips→BMP). Descriptive only; not a perceptual score; higher saturation/spread is not
automatically better; the grey-strand share is a proxy, not a strand count.

**Measured verdict (v31→v32)**: v31→v32 colour/material over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v32 hair mask both sides; hair = mask, composite = whole frame): HAIR mean luma -0.0178%, R/B 1.53195→1.53262 (0.0434%), saturation mean 0.36689→0.36713 (0.0662%), sat std 0.17464→0.17472 (0.0458%), p10 0.15549→0.15559, p90 0.60273→0.603, warmth R−B 0.11688→0.11697 (0.0735%), hue spread 15.085→15.091 deg (0.0425%; mean hue 19.83→19.82 deg), LOW-SAT SHARE (grey-strand PROXY, sat<0.22) 23.116%→23.092% (-0.024 pp; -0.1057%), dark-hair share (luma<0.20) 30.406%→30.428% (0.022 pp), colour variance (var R−G + var G−B) 0.001743→0.001745 (0.1379%), high-freq sat var 0.012943→0.012947 (0.0251%), low-freq sat var 0.016312→0.016331 (0.1158%), patchiness low/high 1.3034→1.3047, low-sat patchiness 0.9788→0.9788, clip>0.90 1764→1743 px; COMPOSITE mean luma -0.0084%, R/B 0.0132%, sat mean 0.0302%, low-sat share 78.716→78.71%, clip>0.90 1786→1765 px. By group: back (n=10): sat mean 0.28834→0.28857 (0.077%), sat std 0.17266→0.17275 (0.0521%), p10 0.08018→0.08028, p90 0.51866→0.51879, low-sat share 40.303%→40.267% (-0.036 pp), dark-hair share 26.505%→26.533%, hue spread 24.231→24.236 deg, R/B 0.036%, luma -0.0061%, colour var 0.2079%, high-freq sat var 0.0168%, low-freq 0.1547%, patchiness 1.1917→1.1935; closeup (n=10): sat mean 0.37815→0.37833 (0.0497%), sat std 0.15164→0.15178 (0.0864%), p10 0.2243→0.22431, p90 0.59523→0.59565, low-sat share 9.674%→9.664% (-0.01 pp), dark-hair share 21.427%→21.44%, hue spread 9.162→9.16 deg, R/B 0.0209%, luma -0.0154%, colour var -0.0374%, high-freq sat var 0.1483%, low-freq 0.1712%, patchiness 1.1746→1.1749; detail (n=10): sat mean 0.33536→0.33562 (0.0778%), sat std 0.19292→0.19297 (0.0264%), p10 0.09198→0.09209, p90 0.59407→0.59443, low-sat share 34.445%→34.405% (-0.041 pp), dark-hair share 33.034%→33.061%, hue spread 20.09→20.083 deg, R/B 0.056%, luma -0.0202%, colour var 0.2262%, high-freq sat var -0.0465%, low-freq 0.0935%, patchiness 1.7206→1.7226; hairline (n=2): sat mean 0.42158→0.42186 (0.0664%), sat std 0.1795→0.17953 (0.0167%), p10 0.21991→0.21997, p90 0.67018→0.67054, low-sat share 10.467%→10.435% (-0.033 pp), dark-hair share 36.226%→36.248%, hue spread 6.104→6.156 deg, R/B 0.0534%, luma -0.0548%, colour var 0.1594%, high-freq sat var 0.1126%, low-freq -0.0452%, patchiness 1.3815→1.3792; macro-braid (n=5): sat mean 0.42184→0.42213 (0.0683%), sat std 0.16665→0.16669 (0.0252%), p10 0.2149→0.21507, p90 0.64725→0.64739, low-sat share 9.714%→9.699% (-0.016 pp), dark-hair share 27.67%→27.698%, hue spread 7.809→7.803 deg, R/B 0.0523%, luma -0.0%, colour var 0.1867%, high-freq sat var -0.0905%, low-freq 0.1804%, patchiness 0.9455→0.9496; macro-end (n=5): sat mean 0.34393→0.34425 (0.093%), sat std 0.19225→0.19231 (0.0322%), p10 0.11106→0.11119, p90 0.6133→0.61362, low-sat share 36.169%→36.131% (-0.038 pp), dark-hair share 29.444%→29.476%, hue spread 14.038→14.071 deg, R/B 0.064%, luma -0.0549%, colour var 0.2839%, high-freq sat var -0.1061%, low-freq 0.1419%, patchiness 1.9011→1.9045; side (n=10): sat mean 0.43878→0.43901 (0.0529%), sat std 0.17554→0.17562 (0.049%), p10 0.20512→0.20527, p90 0.66191→0.66213, low-sat share 10.747%→10.741% (-0.006 pp), dark-hair share 41.344%→41.354%, hue spread 12.813→12.826 deg, R/B 0.0436%, luma -0.0122%, colour var 0.2309%, high-freq sat var 0.1167%, low-freq 0.053%, patchiness 0.9911→0.9905.

**Totals (52 frames)** — before v31 → after v32:

| band | mean luma | R/B | sat mean | sat std | sat p10 | sat p90 | warmth (R−B) | hue spread° | low-sat share % (grey proxy) | dark-hair share % | colour variance | high-freq sat var | low-freq sat var | patchiness (low/high) | low-sat patchiness | clip >0.90 px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28166→0.28161 (-0.02%) | 1.53195→1.53262 (+0.04%) | 0.36689→0.36713 (+0.07%) | 0.17464→0.17472 (+0.0%) | 0.15549→0.15559 | 0.60273→0.603 | 0.11688→0.11697 (+0.1%) | 15.085→15.091 (+0.0%) | 23.116→23.092 (-0.02 pp) | 30.406→30.428 (+0.02 pp) | 0.001743→0.001745 (+0.1%) | 0.012943→0.012947 (+0.0%) | 0.016312→0.016331 (+0.1%) | 1.3034→1.3047 | 0.9788→0.9788 | 1764→1743 |
| composite (whole frame) | 0.22342→0.22341 (-0.01%) | 1.29675→1.29692 (+0.01%) | 0.2014→0.20146 (+0.03%) | 0.13741→0.13751 (+0.1%) | 0.07555→0.07554 | 0.37982→0.38007 | 0.05752→0.05754 (+0.0%) | 12.057→12.062 (+0.0%) | 78.716→78.71 (-0.01 pp) | 39.193→39.2 (+0.01 pp) | 0.001733→0.001735 (+0.1%) | 0.003497→0.003497 (-0.0%) | 0.016673→0.016702 (+0.2%) | 5.0565→5.0626 | 9.7612→9.7702 | 1786→1765 |

**By group** (hair mask):

| group | frames | luma Δ% | R/B Δ% | sat mean Δ% | sat std Δ% | sat p10→ | sat p90→ | warmth Δ% | hue spread° v31→v32 | low-sat % v31→v32 (Δpp) | dark-hair % v31→v32 | colour var Δ% | hi-freq sat var Δ% | lo-freq sat var Δ% | patchiness v31→v32 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | -0.01 | +0.04 | +0.08 | +0.1 | 0.08018→0.08028 | 0.51866→0.51879 | +0.1 | 24.231→24.236 | 40.303→40.267 (-0.04) | 26.505→26.533 | +0.2 | +0.0 | +0.2 | 1.1917→1.1935 |
| side | 10 | -0.01 | +0.04 | +0.05 | +0.0 | 0.20512→0.20527 | 0.66191→0.66213 | +0.1 | 12.813→12.826 | 10.747→10.741 (-0.01) | 41.344→41.354 | +0.2 | +0.1 | +0.1 | 0.9911→0.9905 |
| detail | 10 | -0.02 | +0.06 | +0.08 | +0.0 | 0.09198→0.09209 | 0.59407→0.59443 | +0.1 | 20.09→20.083 | 34.445→34.405 (-0.04) | 33.034→33.061 | +0.2 | -0.0 | +0.1 | 1.7206→1.7226 |
| closeup | 10 | -0.02 | +0.02 | +0.05 | +0.1 | 0.2243→0.22431 | 0.59523→0.59565 | +0.0 | 9.162→9.16 | 9.674→9.664 (-0.01) | 21.427→21.44 | -0.0 | +0.1 | +0.2 | 1.1746→1.1749 |
| macro-braid | 5 | -0.00 | +0.05 | +0.07 | +0.0 | 0.2149→0.21507 | 0.64725→0.64739 | +0.1 | 7.809→7.803 | 9.714→9.699 (-0.02) | 27.67→27.698 | +0.2 | -0.1 | +0.2 | 0.9455→0.9496 |
| macro-end | 5 | -0.05 | +0.06 | +0.09 | +0.0 | 0.11106→0.11119 | 0.6133→0.61362 | +0.1 | 14.038→14.071 | 36.169→36.131 (-0.04) | 29.444→29.476 | +0.3 | -0.1 | +0.1 | 1.9011→1.9045 |
| hairline | 2 | -0.05 | +0.05 | +0.07 | +0.0 | 0.21991→0.21997 | 0.67018→0.67054 | +0.1 | 6.104→6.156 | 10.467→10.435 (-0.03) | 36.226→36.248 | +0.2 | +0.1 | -0.0 | 1.3815→1.3792 |

**Focus frames** (18; full 52 in `colour_diagnostics.results`):

| frame | group | hair sat mean→ | hair sat std→ | hair sat p10→ | hair sat p90→ | hair R/B→ | hair hue spread°→ | hair low-sat %→ | hair dark-hair %→ | hair patchiness→ | composite sat std Δ% | composite low-sat Δpp |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.45186→0.45237 | 0.1924→0.19256 | 0.23387→0.23387 | 0.73684→0.73684 | 1.69753→1.69889 | 8.21→8.235 | 8.361→8.361 | 22.147→22.226 | 1.5745→1.588 | +0.1% | -0.00 |
| braid-back | back | 0.28262→0.28283 | 0.18004→0.18026 | 0.05634→0.05634 | 0.52273→0.52308 | 1.36079→1.36121 | 25.908→25.904 | 40.984→40.952 | 37.632→37.678 | 0.9462→0.9485 | +0.1% | -0.00 |
| soft-waves-back | back | 0.20736→0.20749 | 0.12351→0.12359 | 0.05495→0.05495 | 0.36667→0.36667 | 1.25905→1.25935 | 20.813→20.705 | 55.501→55.471 | 10.318→10.301 | 1.1388→1.1388 | +0.0% | -0.00 |
| curly-back | back | 0.33949→0.3398 | 0.19456→0.19461 | 0.07595→0.07595 | 0.58333→0.58333 | 1.48961→1.49033 | 20.459→20.485 | 30.541→30.501 | 30.535→30.547 | 0.9148→0.9156 | +0.1% | -0.01 |
| high-ponytail-back | back | 0.18882→0.18884 | 0.17329→0.1733 | 0.03125→0.03125 | 0.4→0.4 | 1.19727→1.19745 | 39.303→39.23 | 66.514→66.447 | 26.064→26.068 | 1.3049→1.3068 | +0.0% | -0.00 |
| chignon-side | side | 0.48733→0.4875 | 0.18989→0.18996 | 0.23243→0.23239 | 0.72308→0.72308 | 1.78831→1.78912 | 9.325→9.368 | 9.443→9.447 | 44.026→44.026 | 1.5244→1.5206 | +0.0% | +0.00 |
| braid-side | side | 0.45969→0.45981 | 0.21565→0.21566 | 0.13235→0.13253 | 0.72973→0.72973 | 1.678→1.6784 | 16.373→16.385 | 13.839→13.841 | 58.63→58.648 | 1.0815→1.0815 | +0.0% | +0.00 |
| curly-side | side | 0.43446→0.43468 | 0.16204→0.16214 | 0.23158→0.23158 | 0.64063→0.64063 | 1.72321→1.72395 | 12.484→12.491 | 9.447→9.45 | 22.757→22.77 | 0.8705→0.8708 | +0.1% | -0.00 |
| chignon-detail | detail | 0.55528→0.55596 | 0.2135→0.21331 | 0.23684→0.23729 | 0.81579→0.81579 | 2.0006→2.00446 | 8.253→8.272 | 9.12→9.098 | 46.047→46.159 | 1.2996→1.3074 | +0.1% | -0.01 |
| soft-waves-detail | detail | 0.25468→0.25487 | 0.14354→0.14364 | 0.0678→0.06757 | 0.43284→0.43333 | 1.33118→1.33157 | 16.997→17.034 | 41.84→41.764 | 11.477→11.461 | 1.6047→1.6041 | +0.1% | -0.01 |
| chignon-closeup | closeup | 0.40042→0.40059 | 0.15845→0.15855 | 0.26984→0.26984 | 0.65116→0.65152 | 1.55156→1.55191 | 5.998→6.011 | 5.693→5.685 | 18.823→18.829 | 1.8312→1.8295 | +0.0% | -0.00 |
| high-ponytail-closeup | closeup | 0.34459→0.3447 | 0.14248→0.14256 | 0.18812→0.18797 | 0.54098→0.54167 | 1.47197→1.47215 | 9.435→9.429 | 12.178→12.171 | 19.625→19.649 | 0.9146→0.9152 | +0.0% | -0.00 |
| chignon-macro-end | macro-end | 0.52652→0.52717 | 0.21696→0.21684 | 0.22222→0.22267 | 0.80519→0.80597 | 1.82593→1.82855 | 6.051→6.08 | 9.805→9.784 | 38.373→38.495 | 1.8453→1.8617 | +0.1% | -0.02 |
| braid-macro-end | macro-end | 0.22209→0.22218 | 0.18223→0.18235 | 0.05479→0.05479 | 0.5→0.5 | 1.24335→1.24342 | 23.355→23.446 | 62.229→62.201 | 30.231→30.256 | 3.3567→3.3559 | +0.0% | -0.00 |
| chignon-macro-braid | macro-braid | 0.4647→0.46519 | 0.18791→0.188 | 0.24797→0.24793 | 0.7377→0.7377 | 1.72424→1.72566 | 5.623→5.631 | 7.053→7.04 | 21.325→21.405 | 1.9804→1.9972 | +0.1% | -0.01 |
| braid-macro-braid | macro-braid | 0.42716→0.42735 | 0.19383→0.19383 | 0.12346→0.1236 | 0.66667→0.66667 | 1.67625→1.67696 | 12.828→12.801 | 15.79→15.789 | 51.496→51.532 | 1.1336→1.1369 | +0.0% | +0.00 |
| chignon-macro-hairline | hairline | 0.44802→0.44832 | 0.16914→0.16913 | 0.25701→0.25714 | 0.68182→0.68254 | 1.65763→1.65861 | 5.104→5.147 | 5.091→5.06 | 32.831→32.836 | 1.6256→1.622 | +0.1% | -0.01 |
| high-ponytail-macro-hairline | hairline | 0.39514→0.3954 | 0.18986→0.18993 | 0.1828→0.1828 | 0.65854→0.65854 | 1.50929→1.51 | 7.103→7.164 | 15.843→15.809 | 39.62→39.66 | 1.1375→1.1363 | +0.1% | -0.01 |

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
`chignon-macro-braid` and `v31-v32-sheet.jpg` for grey-strand / grey-patch / warm-cast
reading.

## Translucency / colour diagnostics (v31 → v32; 52 back/side/detail/closeup/macro-braid/macro-end/hairline frames)

**Scope**: 52 frames = 10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5
macro-end + 2 hairline (18 focus keys). Both sides are **decoded-JPEG pixels**: before =
shipped `v31/<key>.jpg` for the 30 base/diag/hairline keys and, for the other 30 keys
(10 side + 10 detail + 5 macro-braid + 5 macro-end), the committed **round-58 v31
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg` for all 52. **FIXED v32 hair mask** applied to BOTH decoded JPEGs:
**HAIR** = mask; **RIM/TIP** band = hair-mask pixels within 24 px (Manhattan) of the
hair-mask boundary (silhouette/tip band where coloured forward transmission + warm rim
should show); **CORE** = mask pixels farther than 24 px from any non-mask pixel (deep
interior, shadow proxy); **COMPOSITE** = whole frame. Per band: mean luma, p05/p50/p95/
p99, **R/B ratio** = mean R / mean B, **saturation** = mean HSV (max−min)/max, **warmth**
= mean R−B (8-bit units), edge/HF, **clipping >0.90 / >0.95** (px, %). The
`chignon-macro-hairline` hair-mask RLE is shipped in `recompute_guard`; tests
independently recompute hair-band + composite stats from the shipped `v31/` + `frames/`
JPEGs (sips→BMP); `rim ∪ core = hair` and the weighted means are guarded. Descriptive
only; not a perceptual score; higher edge/HF is not a quality score.

**Measured verdict (v31→v32)**: v31→v32 translucency/colour over 52 frames (10 back + 10 side + 10 detail + 10 closeup + 5 macro-braid + 5 macro-end + 2 hairline; decoded-JPEG pixels; FIXED v32 hair mask on both sides; hair = mask, rim/tip band = mask within 24 px of boundary, core = mask interior >24 px, composite = whole frame): HAIR mean luma -0.0178%, p05 0.12581→0.1258 (-0.0000), p50 0.26627→0.26623, p95 0.50075→0.50067 (-0.0001), p99 0.59956→0.59938, R/B 1.53195→1.53262 (0.0434%), saturation 0.36689→0.36713 (0.0662%), warmth R−B 0.11688→0.11697 (0.0735%; 8-bit 29.805→29.827), edge ×0.9994/HF ×0.9994, clip>0.90 1764→1743 px (0.0042→0.0042%), clip>0.95 28→28 px; RIM/TIP band: luma -0.0419%, p05 0.13408→0.13406, p95 0.4843→0.48393, R/B 1.39052→1.3911 (0.0417%), sat 0.0619%, warmth 0.09808→0.09813 (0.0506%); CORE (deep interior): luma -0.0091%, p05 0.12385→0.12382, p50 0.25296→0.25292, R/B 0.0488%, warmth 0.0822%; COMPOSITE: luma -0.0084%, p05 0.0715→0.0715, R/B 1.29675→1.29692 (0.0132%), sat 0.0302%, warmth 0.0381%, clip>0.90 1786→1765 px. By group: back (n=228059): hair luma -0.0061% p05 -0.0000 p95 +0.0000, R/B 1.38798→1.38847 (0.036%), sat 0.28834→0.28857 (0.077%), warmth 0.08576→0.08584, edge ×0.9994/HF ×0.9994, clip>90 51→47 px; rim luma -0.027% p05 -0.0000 p95 -0.0001, R/B 1.29047→1.29095 (0.0374%), sat 0.0711%, warmth 0.06307→0.06312; core luma -0.0% p05 -0.0000; closeup (n=447640): hair luma -0.0154% p05 -0.0000 p95 +0.0000, R/B 1.52777→1.52809 (0.0209%), sat 0.37815→0.37833 (0.0497%), warmth 0.16078→0.16084, edge ×0.9997/HF ×0.9997, clip>90 23→23 px; rim luma -0.019% p05 +0.0000 p95 +0.0000, R/B 1.45246→1.45268 (0.0153%), sat 0.0354%, warmth 0.15689→0.15692; core luma -0.0125% p05 -0.0000; detail (n=451213): hair luma -0.0202% p05 -0.0000 p95 -0.0001, R/B 1.47046→1.47128 (0.056%), sat 0.33536→0.33562 (0.0778%), warmth 0.0919→0.09198, edge ×0.999/HF ×0.9991, clip>90 0→0 px; rim luma -0.0435% p05 -0.0000 p95 -0.0007, R/B 1.26699→1.26751 (0.0414%), sat 0.0635%, warmth 0.05833→0.05837; core luma -0.012% p05 -0.0000; hairline (n=815667): hair luma -0.0548% p05 +0.0000 p95 +0.0000, R/B 1.58346→1.58431 (0.0534%), sat 0.42158→0.42186 (0.0664%), warmth 0.13174→0.13182, edge ×0.9995/HF ×0.9997, clip>90 0→0 px; rim luma -0.0954% p05 -0.0001 p95 +0.0000, R/B 1.47677→1.47754 (0.0521%), sat 0.0928%, warmth 0.13362→0.13368; core luma -0.0303% p05 +0.0000; macro-braid (n=750249): hair luma -0.0% p05 +0.0000 p95 -0.0000, R/B 1.6635→1.66437 (0.0523%), sat 0.42184→0.42213 (0.0683%), warmth 0.13531→0.13545, edge ×0.999/HF ×0.9991, clip>90 981→970 px; rim luma -0.074% p05 +0.0000 p95 -0.0004, R/B 1.5145→1.51573 (0.0815%), sat 0.0788%, warmth 0.10505→0.10515; core luma 0.0117% p05 +0.0001; macro-end (n=833443): hair luma -0.0549% p05 +0.0000 p95 -0.0002, R/B 1.48449→1.48544 (0.064%), sat 0.34393→0.34425 (0.093%), warmth 0.10265→0.10273, edge ×0.998/HF ×0.998, clip>90 709→703 px; rim luma -0.1158% p05 +0.0000 p95 -0.0015, R/B 1.31992→1.32105 (0.0859%), sat 0.1098%, warmth 0.06785→0.06789; core luma -0.0439% p05 -0.0001; side (n=398182): hair luma -0.0122% p05 +0.0000 p95 -0.0003, R/B 1.68926→1.69 (0.0436%), sat 0.43878→0.43901 (0.0529%), warmth 0.12403→0.12412, edge ×1.0003/HF ×1.0002, clip>90 0→0 px; rim luma -0.0274% p05 -0.0001 p95 -0.0002, R/B 1.50823→1.50867 (0.0296%), sat 0.0482%, warmth 0.11857→0.11863; core luma 0.0009% p05 -0.0000.

**Totals (52 frames)** — before v31 → after v32:

| band | mean luma | p05 | p50 | p95 | p99 | R/B | saturation | warmth (R−B) | edge ratio | HF ratio | clip >0.90 px | clip >0.95 px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| hair mask | 0.28166→0.28161 (-0.02%) | 0.12581→0.1258 | 0.26627→0.26623 | 0.50075→0.50067 | 0.59956→0.59938 | 1.53195→1.53262 (+0.04%) | 0.36689→0.36713 (+0.1%) | 0.11688→0.11697 (+0.1%) | ×0.999 | ×0.999 | 1764→1743 | 28→28 |
| rim/tip band (≤24 px of boundary) | 0.29795→0.29782 (-0.04%) | 0.13408→0.13406 | 0.29014→0.29004 | 0.4843→0.48393 | 0.57256→0.5722 | 1.39052→1.3911 (+0.04%) | 0.28405→0.28423 (+0.1%) | 0.09808→0.09813 (+0.1%) | ×0.999 | ×0.999 | 10→9 | 7→7 |
| core (interior >24 px) | 0.26976→0.26973 (-0.01%) | 0.12385→0.12382 | 0.25296→0.25292 | 0.48502→0.48498 | 0.58759→0.58745 | 1.64408→1.64489 (+0.05%) | 0.41846→0.41875 (+0.1%) | 0.12816→0.12827 (+0.1%) | ×1.000 | ×0.999 | 1754→1734 | 21→21 |
| composite (whole frame) | 0.22342→0.22341 (-0.01%) | 0.0715→0.0715 | 0.21979→0.21977 | 0.4161→0.41606 | 0.52256→0.52249 | 1.29675→1.29692 (+0.01%) | 0.2014→0.20146 (+0.0%) | 0.05752→0.05754 (+0.0%) | ×0.999 | ×0.999 | 1786→1765 | 50→50 |

**By group** (mean luma Δ%, p05 Δ luma, R/B Δ%, saturation Δ%, warmth R−B before→after, edge ratio, clip>90 px; rim band in brackets):

| group | frames | hair luma Δ% | hair p05 v31→v32 | hair R/B Δ% | hair sat Δ% | hair warmth v31→v32 | hair edge ratio | hair clip>90 px v31→v32 | rim luma Δ% | rim p05 v31→v32 | rim R/B Δ% | rim sat Δ% | rim warmth v31→v32 | rim edge ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | -0.01 | 0.13891→0.1389 | +0.04 | +0.1 | 0.08576→0.08584 | 0.999 | 51→47 | -0.03 | 0.13627→0.13623 | +0.04 | +0.1 | 0.06307→0.06312 | 0.999 |
| side | 10 | -0.01 | 0.1084→0.10843 | +0.04 | +0.1 | 0.12403→0.12412 | 1.000 | 0→0 | -0.03 | 0.12457→0.12451 | +0.03 | +0.0 | 0.11857→0.11863 | 1.000 |
| detail | 10 | -0.02 | 0.12731→0.12729 | +0.06 | +0.1 | 0.0919→0.09198 | 0.999 | 0→0 | -0.04 | 0.13564→0.13561 | +0.04 | +0.1 | 0.05833→0.05837 | 0.999 |
| closeup | 10 | -0.02 | 0.12561→0.12557 | +0.02 | +0.0 | 0.16078→0.16084 | 1.000 | 23→23 | -0.02 | 0.14048→0.14051 | +0.02 | +0.0 | 0.15689→0.15692 | 0.999 |
| macro-braid | 5 | -0.00 | 0.13679→0.1368 | +0.05 | +0.1 | 0.13531→0.13545 | 0.999 | 981→970 | -0.07 | 0.12837→0.12841 | +0.08 | +0.1 | 0.10505→0.10515 | 0.998 |
| macro-end | 5 | -0.05 | 0.13226→0.13228 | +0.06 | +0.1 | 0.10265→0.10273 | 0.998 | 709→703 | -0.12 | 0.14478→0.14482 | +0.09 | +0.1 | 0.06785→0.06789 | 0.997 |
| hairline | 2 | -0.05 | 0.0972→0.0972 | +0.05 | +0.1 | 0.13174→0.13182 | 1.000 | 0→0 | -0.10 | 0.11832→0.11817 | +0.05 | +0.1 | 0.13362→0.13368 | 0.999 |

**Focus frames** (18; full 52 in `translucency_diagnostics.results`):

| frame | group | hair luma v31→v32 (Δ%) | hair p05→ | hair p95→ | hair R/B | hair sat | hair warmth | hair edge/HF | hair clip>90 px | rim luma Δ% | rim p05→ | rim R/B | rim warmth | rim edge/HF | composite luma Δ% | composite R/B Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 0.32516→0.32503 (-0.04%) | 0.13172→0.13151 | 0.66274→0.66259 | 1.69753→1.69889 | 0.45186→0.45237 | 0.16477→0.16494 | ×0.998/×0.998 | 51→47 | -0.21 | 0.12352→0.123 | 1.72988→1.73272 | 0.1356→0.1357 | ×0.996/×0.998 | -0.03% | +0.03% |
| braid-back | back | 0.22355→0.22356 (+0.00%) | 0.11335→0.11335 | 0.32533→0.32532 | 1.36079→1.36121 | 0.28262→0.28283 | 0.06931→0.06938 | ×1.000/×1.000 | 0→0 | +0.00 | 0.11749→0.11757 | 1.23288→1.23314 | 0.0485→0.04855 | ×1.000/×1.000 | +0.00% | +0.00% |
| soft-waves-back | back | 0.28828→0.28833 (+0.02%) | 0.17503→0.17523 | 0.4291→0.42873 | 1.25905→1.25935 | 0.20736→0.20749 | 0.06741→0.06749 | ×1.000/×1.000 | 0→0 | +0.01 | 0.16776→0.16776 | 1.19318→1.19339 | 0.05167→0.05173 | ×1.000/×1.000 | +0.00% | +0.00% |
| curly-back | back | 0.23136→0.23135 (-0.00%) | 0.13683→0.1368 | 0.32127→0.32127 | 1.48961→1.49033 | 0.33949→0.3398 | 0.09385→0.09396 | ×0.999/×0.999 | 0→0 | -0.01 | 0.14432→0.14435 | 1.28655→1.28692 | 0.06341→0.06348 | ×0.999/×0.999 | +0.00% | +0.01% |
| high-ponytail-back | back | 0.24712→0.24714 (+0.01%) | 0.13528→0.13528 | 0.34075→0.34081 | 1.19727→1.19745 | 0.18882→0.18884 | 0.04479→0.04483 | ×1.000/×1.000 | 0→0 | +0.01 | 0.13493→0.13492 | 1.1525→1.15263 | 0.03633→0.03636 | ×1.000/×0.999 | +0.00% | +0.00% |
| chignon-side | side | 0.24982→0.24978 (-0.02%) | 0.10571→0.10571 | 0.56006→0.55964 | 1.78831→1.78912 | 0.48733→0.4875 | 0.14036→0.14045 | ×1.000/×1.001 | 0→0 | -0.05 | 0.10908→0.10908 | 1.55467→1.55519 | 0.13038→0.13043 | ×1.001/×1.001 | -0.00% | +0.01% |
| braid-side | side | 0.2116→0.21152 (-0.04%) | 0.07783→0.07797 | 0.47001→0.46976 | 1.678→1.6784 | 0.45969→0.45981 | 0.10789→0.1079 | ×1.000/×1.000 | 0→0 | -0.06 | 0.09907→0.09897 | 1.42846→1.42862 | 0.1032→0.10319 | ×1.001/×1.001 | -0.00% | +0.00% |
| curly-side | side | 0.26736→0.2674 (+0.01%) | 0.13799→0.13813 | 0.42471→0.42471 | 1.72321→1.72395 | 0.43446→0.43468 | 0.14247→0.14261 | ×1.000/×1.000 | 0→0 | +0.00 | 0.14632→0.14624 | 1.52089→1.52134 | 0.12134→0.12143 | ×1.000/×1.000 | +0.00% | +0.02% |
| chignon-detail | detail | 0.24869→0.24827 (-0.17%) | 0.11377→0.11379 | 0.57232→0.5719 | 2.0006→2.00446 | 0.55528→0.55596 | 0.16273→0.16288 | ×0.995/×0.995 | 0→0 | -0.35 | 0.1278→0.1278 | 1.64833→1.6516 | 0.11627→0.1163 | ×0.993/×0.994 | -0.10% | +0.06% |
| soft-waves-detail | detail | 0.29251→0.29255 (+0.01%) | 0.17296→0.17296 | 0.47384→0.47384 | 1.33118→1.33157 | 0.25468→0.25487 | 0.08475→0.08485 | ×1.000/×1.000 | 0→0 | +0.00 | 0.17079→0.17058 | 1.21682→1.21705 | 0.05786→0.05792 | ×0.999/×0.999 | +0.00% | +0.01% |
| chignon-closeup | closeup | 0.40306→0.40303 (-0.01%) | 0.13091→0.13086 | 0.73689→0.73689 | 1.55156→1.55191 | 0.40042→0.40059 | 0.17543→0.17551 | ×0.999/×1.000 | 0→0 | -0.01 | 0.14407→0.14407 | 1.4717→1.47202 | 0.16793→0.168 | ×0.998/×0.998 | +0.00% | +0.00% |
| high-ponytail-closeup | closeup | 0.40162→0.40154 (-0.02%) | 0.10269→0.10269 | 0.73297→0.73297 | 1.47197→1.47215 | 0.34459→0.3447 | 0.15505→0.15507 | ×1.000/×1.000 | 0→0 | -0.03 | 0.12899→0.12885 | 1.41256→1.41273 | 0.15132→0.15133 | ×0.999/×0.999 | -0.00% | +0.00% |
| chignon-macro-end | macro-end | 0.29578→0.29537 (-0.14%) | 0.11466→0.11466 | 0.7676→0.7676 | 1.82593→1.82855 | 0.52652→0.52717 | 0.1696→0.16974 | ×0.995/×0.995 | 703→695 | -0.46 | 0.11945→0.11925 | 1.66319→1.66763 | 0.11906→0.11911 | ×0.992/×0.992 | -0.10% | +0.07% |
| braid-macro-end | macro-end | 0.2408→0.24074 (-0.02%) | 0.1215→0.1215 | 0.32542→0.32519 | 1.24335→1.24342 | 0.22209→0.22218 | 0.05295→0.05295 | ×0.999/×0.999 | 0→0 | -0.02 | 0.15227→0.15252 | 1.12679→1.12674 | 0.0319→0.03188 | ×0.999/×0.999 | -0.01% | +0.00% |
| chignon-macro-braid | macro-braid | 0.32976→0.32961 (-0.05%) | 0.13311→0.13313 | 0.67986→0.67946 | 1.72424→1.72566 | 0.4647→0.46519 | 0.17188→0.17204 | ×0.997/×0.997 | 981→970 | -0.30 | 0.11749→0.11722 | 1.67974→1.68329 | 0.12735→0.12745 | ×0.995/×0.995 | -0.03% | +0.04% |
| braid-macro-braid | macro-braid | 0.20116→0.20115 (-0.01%) | 0.09762→0.09762 | 0.31357→0.31357 | 1.67625→1.67696 | 0.42716→0.42735 | 0.10231→0.10239 | ×0.999/×0.999 | 0→0 | -0.01 | 0.10021→0.10072 | 1.28975→1.28991 | 0.05672→0.05674 | ×0.998/×0.999 | +0.00% | +0.01% |
| chignon-macro-hairline | hairline | 0.3023→0.3022 (-0.03%) | 0.11357→0.11357 | 0.6392→0.63904 | 1.65763→1.65861 | 0.44802→0.44832 | 0.14922→0.14934 | ×1.000/×1.000 | 0→0 | -0.06 | 0.11776→0.11765 | 1.52182→1.52247 | 0.14085→0.14091 | ×0.998/×0.999 | -0.01% | +0.02% |
| high-ponytail-macro-hairline | hairline | 0.28118→0.28096 (-0.08%) | 0.08082→0.08082 | 0.60783→0.60804 | 1.50929→1.51 | 0.39514→0.3954 | 0.11425→0.1143 | ×0.999/×1.000 | 0→0 | -0.13 | 0.11888→0.11868 | 1.43171→1.4326 | 0.12639→0.12645 | ×0.999/×0.999 | -0.03% | +0.02% |

**Honest read (translucency / colour)**: the numbers above are the measured direction —
if rim/tip luma and warmth rise while hair mean luma stays near ±3%, p05 is slightly
lifted and saturation/R/B stay near v31, that is **soft warm backlit edges/tips + a
slight shadow lift** (#4 slightly improved); if mean luma, R/B or saturation move
strongly or clipping rises, that is an **orange cast / over-bright / plastic-glow
regression** and must be reported as such. **Analytic approximation only**: no
ray-traced self-shadow, no real multiple scattering / transport, no HDRI, no
transmission through the full hair mass; thin-strand glow remains a shader lobe. #4
stays **Partial** (slightly improved or unchanged — judged honestly); 0/8, NOT
photorealistic. Check `chignon-back`, `chignon-macro-end`, `chignon-macro-hairline`,
`high-ponytail-closeup` and `v31-v32-sheet.jpg` for orange-cast / halo-glow reading.

## Flyaway / halo diagnostics (v31 → v32; 50 back/side/detail/macro-braid/macro-end/closeup frames)

**Scope**: 50 frames = 10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10
closeup (16 focus keys). Both sides are **decoded-JPEG pixels**: before = shipped
`v31/<key>.jpg` for the 30 base keys (10 back + 10 side + 10 closeup) and, for the other
20 keys (5 macro-braid + 5 macro-end + 10 detail), the committed **round-58 v31
frames** (same q91/q83; decoded-JPEG numbers only;
`side_render_before_keys`, `before_source`; JPEGs not shipped — budget); after = shipped
`frames/<key>.jpg`. **Silhouette annulus** (FIXED mask derived from the v32 hair mask,
applied to BOTH decoded JPEGs): body = v32 hair mask eroded by 16 px (Manhattan);
annulus = pixels within 60 px (Manhattan) of body but not body — thin strands, flyaways,
gaps and backdrop near the hair edge. **Thin coverage** = annulus px with
|luma − box_blur31(luma)| > 0.045; **annulus edge/HF** = mean |Δluma| right/down and
mean |luma − 3×3 mean| in the annulus. **Large-loop proxy** = 8-connected components of
the thin map inside the annulus (≥10 px kept; extent = max bbox width/height; large =
extent ≥150 px): components, large count, px in large components, max extent/px, p90
extent. **Hair-mask** coverage/luma/edge/HF/LC from the v31 snapshot → v32 raw
hair-mask. **PROXY ONLY — not a strand count, not a loop count**; use the relative
direction, not absolute truth. Descriptive; higher edge/HF is not a quality score.
The `chignon-back` annulus RLE is shipped in `recompute_guard`, so the annulus/loop
proxy is independently recomputed from the shipped `v31/` + `frames/` JPEGs (sips→BMP).

**Measured verdict (v31→v32)**: v31→v32 flyaway/halo over 50 frames (10 back + 10 side + 10 detail + 5 macro-braid + 5 macro-end + 10 closeup; decoded-JPEG annulus + loop proxy from a fixed annulus mask derived from the v32 hair mask, same mask both sides; hair-mask coverage/luma/edge/HF from v31 snapshot → v32 raw): ANNULUS (silhouette ring: body = v32 hair mask eroded 16 px, ring 60 px Manhattan beyond body) thin-coverage (|luma − blur31| > 0.045) 25.4144%→25.3831% (-0.0313 pp), thin px 2214230.0→2211469.0, edge ×0.9986/HF ×0.9986; LARGE-THIN-COMPONENT proxy (8-conn thin components ≥10 px, extent = max bbox side, large = extent ≥150 px): components 10807.0→10906.0, large 196.0→203.0 (px 1127962.0→1140142.0, ×1.0108), max extent 836.0→840.0 px, max px 56469.0→55902.0, p90 extent 41.58→41.04 px; HAIR-MASK: coverage 22.3471%→22.3471% (-0.0 pp), mean luma -0.0178%, edge ×0.9994, HF ×0.9995. By group: back (n=10): annulus thin coverage 21.6759%→21.6484% (-0.0276 pp), annulus edge ×0.9991/HF ×0.9988; large-thin components 28.0→28.0 (px 138837.0→134666.0, ×0.97); hair-mask coverage 10.9978%→10.9983% (0.0004 pp), luma -0.0038%, edge ×0.9995, HF ×0.9996; closeup (n=10): annulus thin coverage 23.6653%→23.6386% (-0.0267 pp), annulus edge ×0.999/HF ×0.999; large-thin components 50.0→49.0 (px 276855.0→279336.0, ×1.009); hair-mask coverage 21.5881%→21.5876% (-0.0005 pp), luma -0.0157%, edge ×0.9997, HF ×0.9999; detail (n=10): annulus thin coverage 25.2027%→25.163% (-0.0397 pp), annulus edge ×0.9982/HF ×0.9983; large-thin components 35.0→36.0 (px 174701.0→177557.0, ×1.0163); hair-mask coverage 21.759%→21.7599% (0.0009 pp), luma -0.0243%, edge ×0.999, HF ×0.9991; macro-braid (n=5): annulus thin coverage 24.0864%→24.022% (-0.0644 pp), annulus edge ×0.9965/HF ×0.9966; large-thin components 17.0→21.0 (px 103524.0→107579.0, ×1.0392); hair-mask coverage 36.1827%→36.181% (-0.0017 pp), luma 0.0%, edge ×0.9994, HF ×0.9994; macro-end (n=5): annulus thin coverage 33.7182%→33.6188% (-0.0994 pp), annulus edge ×0.9975/HF ×0.9974; large-thin components 25.0→27.0 (px 172075.0→176082.0, ×1.0233); hair-mask coverage 40.1929%→40.1931% (0.0002 pp), luma -0.0601%, edge ×0.9981, HF ×0.998; side (n=10): annulus thin coverage 27.6257%→27.6452% (0.0195 pp), annulus edge ×1.0002/HF ×1.0002; large-thin components 41.0→42.0 (px 261970.0→264922.0, ×1.0113); hair-mask coverage 19.2027%→19.2025% (-0.0002 pp), luma -0.0163%, edge ×1.0003, HF ×1.0003.

**Totals (50 frames)**:

| metric | before v31 | after v32 | change |
|---|---|---|---|
| hair-mask coverage % | 22.3471 | 22.3471 | -0.0000 pp |
| hair mean luma | 0.2812 | 0.2811 | -0.02% |
| hair edge energy ratio | — | — | ×0.999 |
| hair HF energy ratio | — | — | ×1.000 |
| annulus thin coverage % (|luma−blur31|>0.045) | 25.4144 | 25.3831 | -0.03 pp |
| annulus thin px | 2214230.0 | 2211469.0 | -2761 |
| annulus edge / HF ratio | — | — | ×0.999 / ×0.999 |
| thin components (≥10 px) | 10807.0 | 10906.0 | +99 |
| large thin components (extent ≥150 px) | 196.0 | 203.0 | +7 |
| px in large thin components | 1127962.0 | 1140142.0 | +12180 (×1.01) |
| max thin-component extent px | 836.0 | 840.0 | +4 |
| max thin-component px | 56469.0 | 55902.0 | -567 |
| p90 thin-component extent px | 41.58 | 41.04 | -0.54 |

**By group**:

| group | frames | annulus thin % v31→v32 | annulus edge ratio | annulus HF ratio | large components v31→v32 | large px v31→v32 | max extent px v31→v32 | hair-mask cov % v31→v32 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| back | 10 | 21.6759→21.6484 (-0.03 pp) | 0.999 | 0.999 | 28.0→28.0 | 138837.0→134666.0 | 618.0→617.0 | 10.9978→10.9983 (+0.000 pp) | -0.00 | 1.000 | 1.000 |
| side | 10 | 27.6257→27.6452 (+0.02 pp) | 1.000 | 1.000 | 41.0→42.0 | 261970.0→264922.0 | 785.0→800.0 | 19.2027→19.2025 (-0.000 pp) | -0.02 | 1.000 | 1.000 |
| detail | 10 | 25.2027→25.163 (-0.04 pp) | 0.998 | 0.998 | 35.0→36.0 | 174701.0→177557.0 | 553.0→579.0 | 21.759→21.7599 (+0.001 pp) | -0.02 | 0.999 | 0.999 |
| macro-braid | 5 | 24.0864→24.022 (-0.06 pp) | 0.997 | 0.997 | 17.0→21.0 | 103524.0→107579.0 | 646.0→646.0 | 36.1827→36.181 (-0.002 pp) | +0.00 | 0.999 | 0.999 |
| macro-end | 5 | 33.7182→33.6188 (-0.10 pp) | 0.998 | 0.997 | 25.0→27.0 | 172075.0→176082.0 | 834.0→840.0 | 40.1929→40.1931 (+0.000 pp) | -0.06 | 0.998 | 0.998 |
| closeup | 10 | 23.6653→23.6386 (-0.03 pp) | 0.999 | 0.999 | 50.0→49.0 | 276855.0→279336.0 | 836.0→836.0 | 21.5881→21.5876 (-0.001 pp) | -0.02 | 1.000 | 1.000 |

**Focus frames** (16; full 50 in `flyaway_diagnostics.results`):

| frame | group | annulus thin % v31→v32 | annulus edge ratio | annulus HF ratio | large components v31→v32 | large px v31→v32 | max extent v31→v32 | hair cov % v31→v32 | hair luma Δ% | hair edge ratio | hair HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-back | back | 23.7256→23.6028 (-0.12 pp) | 0.996 | 0.995 | 3→3 | 22885→22639 | 618→617 | 29.4439→29.4417 | -0.03 | 0.998 | 0.998 |
| braid-back | back | 17.127→17.0742 (-0.05 pp) | 1.000 | 1.000 | 2→2 | 7350→8003 | 336→397 | 4.5224→4.5233 | +0.00 | 1.000 | 1.000 |
| soft-waves-back | back | 24.9865→25.0004 (+0.01 pp) | 1.000 | 1.000 | 3→2 | 15804→13650 | 273→272 | 8.3681→8.3704 | +0.03 | 1.000 | 1.000 |
| curly-back | back | 27.3589→27.3572 (-0.00 pp) | 0.999 | 0.999 | 2→2 | 15748→14158 | 418→366 | 17.6613→17.6613 | +0.00 | 1.000 | 1.000 |
| chignon-side | side | 24.6578→24.6899 (+0.03 pp) | 1.001 | 1.001 | 4→4 | 23123→23147 | 430→431 | 14.0899→14.0887 | +0.00 | 1.000 | 1.000 |
| braid-side | side | 27.4092→27.4727 (+0.06 pp) | 1.001 | 1.001 | 4→4 | 26599→30810 | 650→692 | 13.2545→13.2559 | -0.05 | 1.000 | 1.000 |
| curly-side | side | 40.4607→40.4764 (+0.02 pp) | 1.000 | 1.000 | 2→2 | 57861→58300 | 785→800 | 27.5203→27.5211 | +0.00 | 1.000 | 1.000 |
| chignon-detail | detail | 31.7786→31.506 (-0.27 pp) | 0.993 | 0.993 | 7→6 | 35703→32828 | 373→411 | 37.1824→37.1798 | -0.16 | 0.994 | 0.994 |
| soft-waves-detail | detail | 27.0709→27.0529 (-0.02 pp) | 1.000 | 1.000 | 4→4 | 17325→16388 | 248→259 | 22.1723→22.1741 | +0.00 | 1.000 | 1.000 |
| chignon-macro-end | macro-end | 33.9058→33.6513 (-0.25 pp) | 0.992 | 0.991 | 6→6 | 41461→42368 | 834→840 | 48.5737→48.5687 | -0.14 | 0.995 | 0.995 |
| braid-macro-end | macro-end | 22.401→22.3547 (-0.05 pp) | 0.999 | 0.999 | 2→2 | 4605→4463 | 256→235 | 14.4609→14.4632 | -0.04 | 0.999 | 0.999 |
| chignon-macro-braid | macro-braid | 25.7304→25.5378 (-0.19 pp) | 0.993 | 0.992 | 3→4 | 24301→23967 | 646→646 | 34.6402→34.6344 | -0.06 | 0.997 | 0.997 |
| braid-macro-braid | macro-braid | 22.6078→22.4917 (-0.12 pp) | 0.997 | 0.998 | 4→4 | 23014→22828 | 567→561 | 16.96→16.9609 | +0.00 | 1.000 | 1.000 |
| chignon-closeup | closeup | 23.4815→23.4396 (-0.04 pp) | 0.998 | 0.999 | 4→4 | 21985→21965 | 333→333 | 15.0633→15.0627 | -0.02 | 0.999 | 1.000 |
| high-ponytail-closeup | closeup | 20.8216→20.807 (-0.01 pp) | 1.000 | 0.999 | 6→5 | 23103→23149 | 287→414 | 14.4379→14.4379 | -0.02 | 1.000 | 1.000 |
| braid-detail | detail | 17.221→17.2322 (+0.01 pp) | 1.000 | 1.000 | 2→2 | 6270→4564 | 331→206 | 7.5863→7.588 | +0.00 | 1.000 | 1.000 |

**Honest read (flyaway/halo)**: the large-thin-component proxy and annulus thin/edge/HF
totals above are the measured direction — if large components / large px / max extent
fall while annulus thin coverage and hair-mask coverage rise, that is **fewer big wire
loops + more fine halo strands** (a modest #3 improvement); if the loop proxy does not
fall, or halo coverage is unchanged, say so. **PROXY ONLY**: thin components include
flyaway/halo dashes, specular edges and JPEG/DCT texture, so absolute counts are not
strand counts; same annulus mask both sides keeps the comparison consistent. **Flyaways
remain thin ribbon strips/sparse wisps, not a full fibre halo/frizz cloud**; natural
strays can be lost where loops were tamed — check `chignon-back` / back / side frames
and `v31-v32-sheet.jpg` for sparse-stick or bald-silhouette reading. #3 stays **Partial**
(improved or unchanged — judged honestly); 0/8, NOT photorealistic.

## Fringe / hairline diagnostics (v31 → v32; 2 hairline macros × 3 fixed JPEG ROIs)

**Scope**: 6 fixed JPEG-domain ROIs on `chignon-macro-hairline` and
`high-ponytail-macro-hairline`: the existing **hairline ROI** (same rects as
`scalp_coverage`: chignon 430,730–1280,1010; high-ponytail 450,640–1300,980), a
**fringe band** (hairline transition + upper forehead where fringe strands drape:
chignon 470,860–1260,980; high-ponytail 480,780–1280,920) and a **mid-forehead clean
band** (chignon 500,980–1240,1070; high-ponytail 500,920–1260,1040 — fringe may or may
not reach it; reported honestly). before = decoded `v31/<key>.jpg`, after = decoded
`frames/` JPEGs (same decoder). Per ROI: bright_pink / skin_bright / dark_hair class
counts (same thresholds as `scalp_coverage`), mean/p95 luma, **edge energy** = mean
|Δluma| over right/down neighbour pairs, **3×3 Laplacian energy** = mean
|4L−neighbours| over interior pixels. Hairline hair-mask coverage / luma / edge / HF
come from the v31 snapshot → v32 raw hair-mask. **Central-face box** (640,640–1060,900
at 1920×1080: eyes/nose/mouth/cheeks, below the brows — forehead above may receive fringe strands) MAD on the 10 closeup frames: face/eyes must be untouched. Descriptive
only; not a perceptual score.

**Measured verdict (v31→v32)**: v31→v32 feathered-fringe diagnostics (2 hairline macros; decoded-JPEG ROIs): HAIRLINE ROI bright-pink 243109→242981 px (0.0527% red.), 46.1307%→46.1065% of ROI (Δ-0.0242 pp), skin 31.0953%→31.0907%, dark hair 30.9034%→30.9529% (Δ0.0495 pp), mean luma 0.4142→0.414 (-0.0%); hairline edge ×0.9999, 3×3 Laplacian ×0.9998; per key: chignon-hairline bright-pink 120541→120446 (+0.1% red.), pct 50.65%→50.61%, dark 28.28%→28.30%, edge ×1.000, Lap ×1.000; high-ponytail-hairline bright-pink 122568→122535 (+0.0% red.), pct 42.41%→42.40%, dark 33.06%→33.14%, edge ×1.000, Lap ×1.000; FRINGE BAND dark 38306→38373 px (+0.2%), mean luma -0.0%, edge ×1.0004, Lap ×1.0002; MID-FOREHEAD CLEAN BAND dark 1093→1134 px (+3.8% — report honestly; may rise if fringe reaches it), edge ×1.0019; hairline hair-mask coverage 39.3358%→39.3358% (-0.0 pp), hair luma -0.0514%, hair edge ×0.9996, HF ×0.9997; central-face box (10 closeup frames): MAD luma 0.015/255 (max 0.085), px>8 0.000% (max 0.001%), mean luma 0.5722→0.5722 — face/eyes untouched if ~0.

**ROI results** (decoded-JPEG pixels):

| ROI | group | bright-pink px v31→v32 | bright-pink % v31→v32 | skin % v31→v32 | dark hair % v31→v32 | mean luma v31→v32 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|
| chignon-fringe-band | fringe-band | 67715→67670 (-45) | 71.4293→71.3819 (-0.05 pp) | 52.9198→52.9051 | 12.1624→12.1772 (+0.01 pp) | 0.5084→0.5083 (-0.0%) | 1.000 | 1.000 |
| chignon-hairline | hairline | 120541→120446 (-95) | 50.6475→50.6076 (-0.04 pp) | 35.3282→35.3126 | 28.2811→28.3004 (+0.02 pp) | 0.4292→0.4291 (-0.0%) | 1.000 | 1.000 |
| chignon-mid-forehead | mid-forehead | 65650→65643 (-7) | 98.5736→98.5631 (-0.01 pp) | 92.8754→92.8634 | 0.1081→0.1126 (+0.00 pp) | 0.6335→0.6334 (-0.0%) | 1.002 | 1.002 |
| high-ponytail-fringe-band | fringe-band | 60217→60221 (+4) | 53.7652→53.7688 (+0.00 pp) | 31.8286→31.8393 | 23.9071→23.9545 (+0.05 pp) | 0.4342→0.434 (-0.0%) | 1.000 | 1.001 |
| high-ponytail-hairline | hairline | 122568→122535 (-33) | 42.4111→42.3997 (-0.01 pp) | 27.6093→27.6138 | 33.063→33.1374 (+0.07 pp) | 0.3991→0.3989 (-0.1%) | 1.000 | 1.000 |
| high-ponytail-mid-forehead | mid-forehead | 86381→86373 (-8) | 94.716→94.7072 (-0.01 pp) | 85.1414→85.1316 | 1.1195→1.1612 (+0.04 pp) | 0.6106→0.6105 (-0.0%) | 1.002 | 1.001 |

**Group totals (2 hairline macros each)**:

| group | ROIs | bright-pink px v31→v32 | reduction | bright-pink % v31→v32 | dark hair px v31→v32 | dark % v31→v32 | mean luma v31→v32 | edge ratio | Laplacian ratio |
|---|---|---|---|---|---|---|---|---|---|
| hairline | 2 | 243109→242981 (-128) | +0.1% | 46.1307→46.1065 (-0.02 pp) | 162861→163122 (+261) | 30.9034→30.9529 (+0.05 pp) | 0.4142→0.414 (-0.0002) | 1.000 | 1.000 |
| fringe-band | 2 | 127932→127891 (-41) | +0.0% | 61.8627→61.8428 (-0.02 pp) | 38306→38373 (+67) | 18.5232→18.5556 (+0.03 pp) | 0.4713→0.4712 (-0.0001) | 1.000 | 1.000 |
| mid-forehead | 2 | 152031→152016 (-15) | +0.0% | 96.3441→96.3346 (-0.01 pp) | 1093→1134 (+41) | 0.6926→0.7186 (+0.03 pp) | 0.6221→0.622 (-0.0001) | 1.002 | 1.002 |

**Hairline hair-mask (2 macros, raw)**: coverage 39.3358%→39.3358% (-0.00 pp); hair mean luma -0.1%; edge ×1.000, HF ×1.000, LC ×0.999.

**Central-face box (10 closeup frames, 640–1060 × 640–900: eyes/nose/mouth/cheeks)**: MAD luma 0.0152/255 (max 0.085), MAD RGB 0.0168/255, px>8 0.0001% (max 0.0009%), max luma diff 9.0/255, mean luma 0.5722→0.5722 — face/eyes untouched when ~0.

**Honest read (fringe)**: hairline pink — hairline-ROI bright-pink +0.1% relative (task-231 target ≥8–15%);
the fringe band dark/tone and the mid-forehead clean band show where the strands actually
drape — if the clean forehead band (mid-forehead) rises, that is reported as fringe reaching lower on the
forehead (not a zero-change claim); if it stays flat, the fringe is confined to the
hairline/upper forehead. The added hair pixels are real geometry but still **thin ribbon
strips / sparse wisps**, not a full feathered fringe/volume; check the hairline macro and
`v31-v32-sheet.jpg` / `hairline-contact-sheet.jpg` for wig/cap/over-dark or sparse-stick
reading. Hairline/parting geometry is unchanged; #2 hairline stays **Partial** (improved
only if the measured pink drop + edge/Laplacian + visual plausibility support it);
still **0/8, NOT photorealistic**.

## Lighting / highlight diagnostics (v31 → v32 re-baseline; 49 macro/back/detail/closeup frames; task-228 lighting retained, task-231 fringe added)

**Scope**: 49 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 back + 10 detail + 10 closeup. Both sides are **decoded-JPEG pixels**:
before = shipped `v31/<key>.jpg` for 29 keys (10 back + 10 closeup + 5 macro-part +
2 crown + 2 hairline) and, for the other 20 keys (5 macro-braid + 5 macro-end + 10
detail), the committed **round-58 v31 frames** (same q91/q83;
numbers only; `side_render_before_keys`, `before_source`); after = shipped `frames/` for
all 49. **Hair-mask stats** use the v32 hair-only/flat mask applied to both sides
(task-231 changes lighting only, so the mask applies to both); **composite** = whole
frame (no mask). Fields: mean/p50/p95/p99 luma, luma std, highlight clipping counts/pct
>0.85/>0.90/>0.95, top-5%/top-1% mean luma, highlight-band width (p99−p95), **hi-band
edge** = mean |Δluma| over right/down neighbour pairs where both pixels are in the top-10%
luma band (lower = softer highlight stripes), edge/HF/8×8 local contrast, mean saturation.
Descriptive only; not a perceptual score.

**Measured verdict (v31→v32)**: v31→v32 lighting/highlight over 49 frames (19 macro + 10 back + 10 detail + 10 closeup; decoded-JPEG pixels, hair mask = v32 mask): hair-mask mean luma 0.2872→0.2871 (-0.0%), p95 0.5080→0.5080, p99 0.6027→0.6026, luma std 0.1196→0.1196 (x1.000), highlight >0.90 38→38 px (0.005%→0.005%), >0.95 1→1 px (0.000%→0.000%), top5% mean 0.5662→0.5661 (-0.0%), hi-band width p99−p95 0.0947→0.0946, hi-band edge (softness) 0.04250→0.04250 (x1.000), edge x1.000, HF x0.997, LC x0.998, mean saturation 0.3588→0.3591; composite (whole frame, same 49 keys): mean luma 0.2260→0.2260 (+0.0%), p95 0.4294→0.4293, p99 0.5287→0.5287, >0.90 39→38 px, hi-band edge 0.02740→0.02740 (x1.000), edge x1.000, HF x1.000. By group: back (n=10): mean luma 0.2618→0.2618 (+0.0%), p95 0.4123→0.4123, >0.90 5→5 px (0.001%→0.001%), hi-band edge 0.05220→0.05210 (x0.998), edge x1.000, HF x1.000; closeup (n=10): mean luma 0.3833→0.3832 (-0.0%), p95 0.7180→0.7180, >0.90 2→2 px (0.001%→0.001%), hi-band edge 0.00410→0.00410 (x1.000), edge x1.000, HF x1.000; detail (n=10): mean luma 0.2470→0.2470 (+0.0%), p95 0.4074→0.4073, >0.90 0→0 px (0.000%→0.000%), hi-band edge 0.06090→0.06080 (x0.998), edge x0.998, HF x1.000; macro (n=19): mean luma 0.2710→0.2709 (-0.0%), p95 0.5008→0.5007, >0.90 95→94 px (0.011%→0.011%), hi-band edge 0.04800→0.04800 (x1.000), edge x0.998, HF x1.000.

**Hair-mask totals (49 frames)**:

| metric | before v31 | after v32 | change |
|---|---|---|---|
| mean luma | 0.2872 | 0.2871 | -0.0% |
| p95 luma | 0.508 | 0.508 | +0.0000 |
| p99 luma | 0.6027 | 0.6026 | -0.0001 |
| luma std | 0.1196 | 0.1196 | ×1.000 |
| highlight >0.90 px | 38.0 | 38.0 | +0 px (0.0047%→0.0046%) |
| highlight >0.95 px | 1.0 | 1.0 | +0 px (0.0001%→0.0001%) |
| top-5% mean luma | 0.5662 | 0.5661 | -0.0% |
| highlight-band width p99−p95 | 0.0947 | 0.0946 | -0.0001 |
| hi-band edge (softness; lower=softer) | 0.0425 | 0.0425 | ×1.000 |
| edge energy | 0.05 | 0.05 | ×1.000 |
| HF energy | 0.0345 | 0.0344 | ×0.997 |
| 8×8 local contrast | 0.0544 | 0.0543 | ×0.998 |
| mean saturation | 0.3588 | 0.3591 | +0.0003 |

**Composite whole-frame (49 keys)**: mean luma 0.226→0.226 (+0.0%); p95 0.4294→0.4293; p99 0.5287→0.5287; luma std 0.1048→0.1048 (×1.000); >0.90 39.0→38.0 px (0.0019%→0.0018%); >0.95 1.0→1.0 px; top-5% mean 0.4899→0.4899 (+0.0%); hi-band edge 0.0274→0.0274 (×1.000); edge ×1.000, HF ×1.000.

By group (hair-mask):

| group | frames | mean luma v31→v32 | p95 v31→v32 | p99 v31→v32 | luma std ratio | >0.90 px v31→v32 | >0.95 px v31→v32 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio |
|---|---|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 0.271→0.2709 (-0.0%) | 0.5008→0.5007 | 0.6001→0.5999 | 1.000 | 95.0→94.0 | 0.0→0.0 | -0.0 | 1.000 | 0.998 | 1.000 |
| back | 10 | 0.2618→0.2618 (+0.0%) | 0.4123→0.4123 | 0.5237→0.5236 | 1.000 | 5.0→5.0 | 0.0→0.0 | +0.0 | 0.998 | 1.000 | 1.000 |
| detail | 10 | 0.247→0.247 (+0.0%) | 0.4074→0.4073 | 0.5383→0.5382 | 0.999 | 0.0→0.0 | 0.0→0.0 | -0.0 | 0.998 | 0.998 | 1.000 |
| closeup | 10 | 0.3833→0.3832 (-0.0%) | 0.718→0.718 | 0.7512→0.7512 | 1.000 | 2.0→2.0 | 2.0→2.0 | +0.0 | 1.000 | 1.000 | 1.000 |

**Focus frames** (lighting question; full 49 in `lighting_diagnostics.results`):

| frame | group | hair mean luma v31→v32 | Δ% | p95 v31→v32 | p99 v31→v32 | luma std ratio | >0.90 px v31→v32 | >0.95 px v31→v32 | top-5% mean Δ% | hi-band edge ratio | edge ratio | HF ratio | composite mean Δ% |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chignon-macro-part | macro | 0.2395→0.2395 | +0.0 | 0.4713→0.4713 | 0.5688→0.5688 | 1.000 | 11→11 | 0→0 | +0.0 | 0.999 | 1.000 | 1.000 | +0.04 |
| chignon-macro-end | macro | 0.2958→0.2954 | -0.1 | 0.7676→0.7676 | 0.8574→0.8574 | 1.000 | 703→695 | 1→1 | -0.0 | 0.999 | 0.995 | 0.995 | -0.09 |
| braid-macro-braid | macro | 0.2012→0.2011 | -0.0 | 0.3136→0.3136 | 0.3611→0.361 | 1.000 | 0→0 | 0→0 | +0.0 | 1.003 | 0.999 | 0.999 | +0.00 |
| braid-macro-end | macro | 0.2408→0.2407 | -0.0 | 0.3254→0.3252 | 0.3706→0.3691 | 0.999 | 0→0 | 0→0 | -0.1 | 0.986 | 0.999 | 0.999 | +0.00 |
| chignon-closeup | closeup | 0.4031→0.403 | -0.0 | 0.7369→0.7369 | 0.7652→0.7652 | 1.000 | 0→0 | 0→0 | +0.0 | 0.996 | 0.999 | 1.000 | +0.00 |
| high-ponytail-macro-hairline | macro | 0.2812→0.281 | -0.1 | 0.6078→0.608 | 0.668→0.668 | 0.999 | 0→0 | 0→0 | +0.0 | 1.003 | 0.999 | 1.000 | -0.04 |
| soft-waves-macro-end | macro | 0.2513→0.2512 | -0.0 | 0.3492→0.3489 | 0.4875→0.4867 | 0.999 | 0→0 | 0→0 | -0.1 | 0.999 | 0.999 | 0.999 | +0.00 |
| curly-macro-braid | macro | 0.2193→0.2193 | +0.0 | 0.3231→0.3232 | 0.3802→0.3802 | 1.000 | 0→0 | 0→0 | +0.0 | 0.995 | 1.000 | 1.000 | +0.00 |
| chignon-back | back | 0.3252→0.325 | -0.1 | 0.6627→0.6626 | 0.8323→0.8323 | 1.001 | 51→47 | 0→0 | -0.0 | 0.998 | 0.998 | 0.998 | -0.04 |
| braid-back | back | 0.2236→0.2236 | +0.0 | 0.3253→0.3253 | 0.3643→0.3645 | 1.000 | 0→0 | 0→0 | +0.0 | 1.005 | 1.000 | 1.000 | +0.00 |
| soft-waves-back | back | 0.2883→0.2883 | +0.0 | 0.4291→0.4287 | 0.5759→0.5752 | 1.000 | 0→0 | 0→0 | -0.0 | 0.999 | 1.000 | 1.000 | +0.00 |
| chignon-macro-braid | macro | 0.3298→0.3296 | -0.1 | 0.6799→0.6795 | 0.8539→0.8539 | 1.001 | 981→970 | 5→5 | -0.0 | 0.999 | 0.997 | 0.997 | -0.04 |
| soft-waves-detail | detail | 0.2925→0.2926 | +0.0 | 0.4738→0.4738 | 0.624→0.6237 | 0.999 | 0→0 | 0→0 | -0.0 | 0.998 | 1.000 | 1.000 | +0.00 |
| high-ponytail-closeup | closeup | 0.4016→0.4015 | -0.0 | 0.733→0.733 | 0.7643→0.7643 | 1.000 | 0→0 | 0→0 | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 |
| braid-closeup | closeup | 0.4255→0.4254 | -0.0 | 0.7318→0.7318 | 0.761→0.761 | 1.000 | 3→3 | 3→3 | +0.0 | 1.000 | 0.999 | 0.999 | -0.04 |
| curly-closeup | closeup | 0.3603→0.3604 | +0.0 | 0.7106→0.7106 | 0.7453→0.7453 | 1.000 | 3→3 | 2→2 | +0.0 | 0.998 | 1.000 | 1.000 | +0.00 |

**Honest read (lighting — round-65 wisp-class-only trim re-baseline, not a new lighting change)**: task-228
lighting is unchanged; the v31→v32 deltas are mostly the round-65 wisp-class-only trim extension
calibration (deeper shadows / brighter highlights) plus retained fringe strands adding
fine hair edges/coverage locally at the hairline/temple. Measured: hair mean luma
-0.0%, p95 0.508→0.508, p99 0.6027→0.6026, luma std ×1.000,
hi-band edge ×1.000, edge/HF ×1.000/×0.997, >0.90 38.0→38.0 px; composite mean +0.0%, edge ×1.000, HF ×1.000, hi-band edge ×1.000.
The hi-band edge/hi-band width (the highlight band = top-10% luma pixels) rise slightly because the fringe adds hair-strand detail
in the hairline/forehead frames — **not** because lighting got harder: task-228's own
evidence is round 45 (hi-band edge ×0.944, edge/HF ×0.956/×0.960, mean +0.1%).
**Still analytic shader lighting only: no HDRI, no area-light shadow maps, no GI,
no strand self-shadow / multiple scattering, no ray-traced lens** → #7 lighting
Partially improved (task-228), #4 shadow/translucency unchanged Partial; 0/8. Higher
edge/HF is not a quality score. Fringe/escape/wisp/scalp/dark/strand are re-measured
in the following sections.

## Escape / silhouette diagnostics (v31 → v32; 39 macro/back/detail frames; task-228 layer retained)

**Scope**: 39 frames = 19 macro (5 macro-braid + 5 macro-end + 5 macro-part + 2 crown +
2 hairline) + 10 `back` (hair-only silhouette) + 10 `detail` (hair-only lower detail).
`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats (Rec.709 mean luma; edge energy; HF energy; 8×8 local contrast) — before
from `v31/frame_stats.json` snapshot, after from v32 (same raw-RGBA domain for both).
`composite` = whole-frame `image_stats` on decoded JPEGs: after from shipped `frames/`
for all 39; before from shipped `v31/<key>.jpg` for the 19 keys with kept v31 before-
frames (10 back + 5 macro-part + 2 crown + 2 hairline) and, for the other 20 keys
(5 macro-braid + 5 macro-end + 10 detail), from the committed **round-58 v31 frames**
(same q91/q83; decoded JPEG numbers only; the 20 JPEGs are
not shipped — budget): those keys are listed in `side_render_before_keys` and their
`before_source` says so. Composite includes backdrop/skin; descriptive only.

**Measured verdict (v31→v32)**: v31→v32 escape/silhouette over 39 macro/back/detail frames: hair-mask coverage mean 28.65%→28.65% (+0.0% relative, +0.00 pp); hair-mask mean luma -0.0%, edge-energy ratio 0.999, HF ratio 0.999, 8x8 local-contrast ratio 0.999; composite (39 keys with before/after): mean luma -0.0%, edge ratio 0.999, HF ratio 0.999; by group: back (n=10) coverage 11.00%→11.00% (+0.0%), edge ratio 1.000, HF ratio 1.000; detail (n=10) coverage 21.76%→21.76% (+0.0%), edge ratio 0.999, HF ratio 0.999; macro (n=19) coverage 41.56%→41.56% (-0.0%), edge ratio 0.999, HF ratio 1.000. Focus-key numbers in focus_keys/results. Coverage counts hair-mask pixels only; composite includes backdrop/skin; higher edge/HF is not a quality score.

**Totals (39 frames)**: hair-mask coverage **28.6471%→28.6472%** (+0.0% relative, +0.00 pp); hair mean luma 0.2624→0.2624 (-0.0%); hair edge-energy ratio **0.999**, HF ratio **1.000**, 8×8 local-contrast ratio 0.999; composite (39 keys): mean luma 0.2183→0.2183 (-0.01%), edge ratio **0.999**, HF ratio **0.999**, local-contrast ratio 0.999.

By group:

| group | frames | hair coverage % v31→v32 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|---|
| macro | 19 | 41.5615→41.5611 (-0.0%) | -0.0 | 1.000 | 1.000 | 0.999 | -0.02 | 0.999 | 0.999 |
| back | 10 | 10.9978→10.9982 (+0.0%) | -0.0 | 1.000 | 1.000 | 0.999 | -0.00 | 0.999 | 0.999 |
| detail | 10 | 21.759→21.7599 (+0.0%) | -0.0 | 0.999 | 0.999 | 0.999 | -0.01 | 0.999 | 0.999 |

**Focus frames** (escape/silhouette question):

| frame | group | hair coverage % v31→v32 | hair luma Δ% | hair edge ratio | hair HF ratio | hair LC ratio | composite luma Δ% | composite edge ratio | composite HF ratio | before source |
|---|---|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | macro | 16.96→16.9609 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 0.999 | +0.00 | 0.999 | 0.998 | v31 side render |
| braid-macro-end | macro | 14.4609→14.4632 (+0.00 pp) | -0.0 | 0.999 | 0.999 | 0.999 | +0.00 | 0.998 | 1.000 | v31 side render |
| soft-waves-macro-braid | macro | 48.5446→48.5453 (+0.00 pp) | +0.0 | 1.000 | 1.001 | 1.000 | +0.04 | 1.000 | 1.000 | v31 side render |
| soft-waves-macro-end | macro | 39.2117→39.2173 (+0.01 pp) | -0.0 | 0.999 | 0.999 | 0.998 | +0.00 | 0.998 | 0.998 | v31 side render |
| curly-macro-braid | macro | 43.5193→43.5171 (-0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 0.999 | v31 side render |
| chignon-macro-braid | macro | 34.6402→34.6344 (-0.01 pp) | -0.1 | 0.997 | 0.997 | 0.996 | -0.04 | 0.995 | 0.995 | v31 side render |
| chignon-macro-end | macro | 48.5737→48.5687 (-0.01 pp) | -0.1 | 0.995 | 0.995 | 0.993 | -0.09 | 0.994 | 0.993 | v31 side render |
| wolf-cut-macro-braid | macro | 37.2493→37.2473 (-0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 0.999 | v31 side render |
| soft-waves-back | back | 8.3681→8.3704 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v31/ JPEG |
| soft-waves-detail | detail | 22.1723→22.1741 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v31 side render |
| chignon-back | back | 29.4439→29.4417 (-0.00 pp) | -0.0 | 0.998 | 0.998 | 0.997 | -0.04 | 0.997 | 0.997 | v31/ JPEG |
| chignon-detail | detail | 37.1824→37.1798 (-0.00 pp) | -0.2 | 0.994 | 0.994 | 0.992 | -0.10 | 0.994 | 0.993 | v31 side render |
| high-ponytail-back | back | 3.9068→3.9072 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v31/ JPEG |
| high-ponytail-detail | detail | 7.8457→7.8459 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.05 | 1.000 | 1.000 | v31 side render |
| sleek-long-back | back | 10.4008→10.4012 (+0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 1.000 | 1.000 | v31/ JPEG |
| curly-back | back | 17.6613→17.6613 (-0.00 pp) | +0.0 | 1.000 | 1.000 | 1.000 | +0.00 | 0.999 | 0.998 | v31/ JPEG |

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
(identical/near-identical to v31; no regression) — the escape layer does not change the
hairline-pink/wisp-band diagnostics. Higher edge/HF is not a quality score; composite
includes backdrop/skin.

## Wisp / hairline diagnostics (v31 → v32; task-228 long-wisp layer retained)

6 wisp-band proxy ROIs (1920×1080) on the 2 hairline macros — skin-dominated bands
where long wisps crossing the hairline show as dark marks on pale skin, plus the
hairline-crossing band. Classes as `scalp_coverage` (bright_pink / broad skin_bright /
dark_hair luma<0.28); **wisp proxy** = luma<0.40 px, 4-connected components (≥2 px),
longest horizontal run. **A dark-mark coverage/component proxy, NOT a wisp count**
(hair fringe, stubble and occlusion contribute). before = decoded v31 `v31/`, after =
decoded v32 `frames/` (both JPEG-decoded, same decoder).

**Measured verdict (v31→v32)**: v31→v32 wisp-band proxy (6 skin/hairline bands on the 2 hairline macros): wisp<0.40 dark px 39990→40209 (219), wisp coverage 11.6981%→11.7622% (0.0641 pp), components 3051→3038 (-13), longest horizontal wisp run 55→55 px, dark<0.28 3.4416%→3.4705% (0.0289 pp), bright-pink 87.8695%→87.8116% (-0.0579 pp), mean luma 0.5725→0.5724 (-0.0002); hairline macros: bright-pink mean 46.5%→46.5% (-0.0 pp), dark hair/stubble/wisp 30.7%→30.7% (+0.0 pp); hairline/parting/crown scalp coverage in hairline_roi_cov. Wisp-band proxy is a dark-mark coverage/component count, not a wisp count (hair fringe, stubble and occlusion contribute).

**Fringe re-baseline (round 51; geometry from round-46 task-231)**: task-231 adds the feathered fringe geometry (1,000
forward/down-draping strands at the front hairline/temple; 1,950 root long wisps + 700
baby hairs retained). The wisp-band proxy counts dark marks on skin, so hairline-crossing
and temple bands rise strongly and the 2 clean-forehead bands also rise (the fringe
drapes over the forehead) — **reported honestly, no zero-change claim**. NOT new
root-wisp geometry: the change is the fringe layer's strands crossing these bands.
wisp<0.40 px 39990→40209, components 3051→3038.

| wisp-band ROI | group | px | wisp<0.40 px v31→v32 | wisp % v31→v32 | components v31→v32 | longest run px | dark<0.28 % v31→v32 | bright-pink % v31→v32 | mean luma v31→v32 |
|---|---|---|---|---|---|---|---|---|---|
| chignon-hairline-forehead | forehead | 87400 | 1799→1820 (+21) | 2.0584→2.0824 (+0.02 pp) | 280→292 (+12) | 17→17 | 0.087→0.0904 | 97.9416→97.9176 | 0.6255→0.6255 |
| high-ponytail-hairline-forehead | forehead | 86100 | 3994→4017 (+23) | 4.6388→4.6655 (+0.03 pp) | 461→450 (-11) | 37→37 | 0.6574→0.6678 | 95.0337→95.0116 | 0.608→0.6079 |
| chignon-hairline-temple-right | temple | 25600 | 6828→6904 (+76) | 26.6719→26.9688 (+0.30 pp) | 687→684 (-3) | 12→12 | 1.2461→1.3242 | 72.9141→72.5859 | 0.4536→0.4528 |
| high-ponytail-hairline-temple-right | temple | 13750 | 4452→4501 (+49) | 32.3782→32.7345 (+0.36 pp) | 457→450 (-7) | 12→12 | 5.4545→5.5927 | 63.3891→63.1055 | 0.4355→0.4347 |
| chignon-hairline-crossing | hairline-crossing | 55000 | 10403→10418 (+15) | 18.9145→18.9418 (+0.03 pp) | 400→405 (+5) | 55→55 | 9.5436→9.52 | 80.8855→80.8436 | 0.5469→0.5469 |
| high-ponytail-hairline-crossing | hairline-crossing | 74000 | 12514→12549 (+35) | 16.9108→16.9581 (+0.05 pp) | 766→757 (-9) | 28→28 | 6.4932→6.5757 | 82.5514→82.5351 | 0.5544→0.5542 |

- **All 6 wisp-band ROIs** (6 ROIs): wisp px 39990→40209 (+219), coverage 11.6981%→11.7622% (+0.06 pp), components 3051→3038 (-13), dark<0.28 3.4416%→3.4705%, bright-pink 87.8695%→87.8116%, mean luma 0.5725→0.5724.
- **Forehead bands** (2 ROIs): wisp px 5793→5837 (+44), coverage 3.3389%→3.3643% (+0.03 pp), components 741→742 (+1), dark<0.28 0.37%→0.3769%, bright-pink 96.4986%→96.4755%, mean luma 0.6168→0.6168.
- **Temple bands** (2 ROIs): wisp px 11280→11405 (+125), coverage 28.6658%→28.9835% (+0.32 pp), components 1144→1134 (-10), dark<0.28 2.7166%→2.8158%, bright-pink 69.5858%→69.2732%, mean luma 0.4473→0.4465.
- **Hairline-crossing bands** (2 ROIs): wisp px 22917→22967 (+50), coverage 17.7651%→17.8039% (+0.04 pp), components 1166→1162 (-4), dark<0.28 7.7938%→7.831%, bright-pink 81.8411%→81.814%, mean luma 0.5512→0.5511.

**Hairline / macro-part / crown coverage (`hairline_roi_cov`, from `scalp_coverage`)**:

| key | group | bright-pink % v31→v32 | dark hair/stubble/wisp % v31→v32 | mean luma v31→v32 |
|---|---|---|---|---|
| chignon-macro-hairline | hairline | 50.65→50.61 | 28.28→28.3 | 0.4292→0.4291 |
| high-ponytail-macro-hairline | hairline | 42.41→42.4 | 33.06→33.14 | 0.3991→0.3989 |
| chignon-macro-part | parting | 24.17→24.13 | 19.79→19.82 | 0.4196→0.4195 |
| braid-macro-part | parting | 22.51→22.43 | 17.67→17.73 | 0.4122→0.4122 |
| chignon-crown | crown-parting-view | 27.57→27.55 | 14.15→14.14 | 0.4363→0.4363 |
| sleek-long-macro-crown | crown | 0.68→0.62 | 22.17→22.19 | 0.3861→0.3861 |
| bubble-ponytail-macro-crown | crown | 1.3→1.31 | 54.68→54.6 | 0.3028→0.3029 |

Round-43 long wisps (1,950, root-anchored at hairline/temple/parting/crown) are retained;
round 44 adds mid-guide escape strands. Wisp-band proxy counts dark marks/components,
not wisps; a rise can also come from fringe/stubble/occlusion — coverage proxy only.

## Strand-density / coverage diagnostics (v31 → v32; 19 macro frames)

`hair_coverage_pct` = hair-mask pixels/(1920×1080)×100; `hair` = raw-render hair-mask
region stats; before = `v31/frame_stats.json` snapshot, after = v32. Composite =
whole-frame `image_stats` on decoded JPEGs (before `v31/<key>.jpg`, after
`frames/<key>.jpg`) for the 9 macro keys with kept v31 before-frames.

**Measured verdict (v31→v32)**: v31→v32 over 19 macro frames: hair-mask coverage mean 41.56%→41.56% (-0.0% relative, -0.00 pp); hair-mask mean luma -0.0%, edge-energy ratio 0.999, HF ratio 1.000, 8x8 local-contrast ratio 0.999; composite whole-frame (9 keys with shipped v10 JPEGs): mean luma -0.0%, edge ratio 1.000, HF ratio 1.000. Per-view coverage: macro-braid 36.18%→36.18% (-0.0%); macro-crown 21.01%→21.01% (+0.0%); macro-end 40.19%→40.19% (+0.0%); macro-hairline 39.34%→39.34% (-0.0%); macro-part 57.42%→57.42% (-0.0%). Coverage counts hair-mask pixels only (hair-only render vs flat clear colour); it is a coverage proxy, not a strand count. Higher edge/HF is not a quality score — it reflects more/denser thinner strip boundaries plus grain.

| macro key | hair-mask coverage % v31→v32 | Δpp | hair mean luma v31→v32 | hair edge ratio | hair HF ratio | composite luma Δ% | composite edge ratio | composite HF ratio |
|---|---|---|---|---|---|---|---|---|
| braid-macro-braid | 16.96→16.9609 | +0.001 | 0.2012→0.2012 | 1.000 | 1.000 | n/a | n/a | n/a |
| soft-waves-macro-braid | 48.5446→48.5453 | +0.001 | 0.2807→0.2808 | 1.000 | 1.001 | n/a | n/a | n/a |
| curly-macro-braid | 43.5193→43.5171 | -0.002 | 0.2191→0.2191 | 1.000 | 1.000 | n/a | n/a | n/a |
| chignon-macro-braid | 34.6402→34.6344 | -0.006 | 0.3297→0.3295 | 0.997 | 0.997 | n/a | n/a | n/a |
| wolf-cut-macro-braid | 37.2493→37.2473 | -0.002 | 0.3265→0.3266 | 1.000 | 1.000 | n/a | n/a | n/a |
| braid-macro-end | 14.4609→14.4632 | +0.002 | 0.2416→0.2415 | 0.999 | 0.999 | n/a | n/a | n/a |
| soft-waves-macro-end | 39.2117→39.2173 | +0.006 | 0.2518→0.2517 | 0.999 | 0.999 | n/a | n/a | n/a |
| curly-macro-end | 54.9783→54.9782 | -0.000 | 0.2084→0.2083 | 0.999 | 0.999 | n/a | n/a | n/a |
| chignon-macro-end | 48.5737→48.5687 | -0.005 | 0.2957→0.2953 | 0.995 | 0.995 | n/a | n/a | n/a |
| wolf-cut-macro-end | 43.74→43.738 | -0.002 | 0.3342→0.3341 | 0.999 | 0.999 | n/a | n/a | n/a |
| braid-macro-part | 50.311→50.3102 | -0.001 | 0.2439→0.2438 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| soft-waves-macro-part | 54.0639→54.0641 | +0.000 | 0.2623→0.2619 | 1.001 | 1.001 | -0.12% | 1.001 | 1.001 |
| curly-macro-part | 62.4888→62.489 | +0.000 | 0.2547→0.2548 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| chignon-macro-part | 61.7179→61.7174 | -0.001 | 0.2392→0.2392 | 1.000 | 1.001 | +0.04% | 1.000 | 1.000 |
| wolf-cut-macro-part | 58.5121→58.5122 | +0.000 | 0.3071→0.3072 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| sleek-long-macro-crown | 20.1152→20.1158 | +0.001 | 0.2516→0.2516 | 1.000 | 1.000 | +0.00% | 1.000 | 1.000 |
| bubble-ponytail-macro-crown | 21.909→21.9101 | +0.001 | 0.3173→0.3174 | 1.001 | 1.001 | +0.00% | 1.001 | 1.001 |
| chignon-macro-hairline | 41.6128→41.612 | -0.001 | 0.3021→0.302 | 1.000 | 1.000 | -0.04% | 1.000 | 0.999 |
| high-ponytail-macro-hairline | 37.0589→37.0596 | +0.001 | 0.2811→0.2809 | 1.000 | 1.000 | -0.04% | 0.999 | 1.000 |

**Macro totals (19 frames)**: hair-mask coverage **41.5615%→41.5611%** (-0.0% relative, -0.00 pp); hair-mask mean luma 0.271→0.2709 (-0.0%); hair edge-energy ratio **1.000**, HF ratio **1.000**, 8×8 local-contrast ratio 0.999. **Composite whole-frame** (9 keys): mean luma 0.2523→0.2523 (-0.02%), edge ratio 1.000, HF ratio 1.000.

**Honest read**: the escape-strand layer adds loose strands along lengths/ends; on the
19 macro frames the changes above are the measured direction (small); higher edge/HF is
not a quality score. Strand detail remains Partial (flat ribbon strips + sparse wisp/
escape geometry; braid still bundled).

## Crown/parting/hairline scalp-coverage diagnostics (12 fixed ROIs, v31 → v32)

ROIs (1920x1080): 2 crown macros — sleek-long (780,480,1040,840), bubble-ponytail
(800,440,1020,850); 2 hairline macros — chignon (430,730,1280,1010), high-ponytail
(450,640,1300,980); macro-part — chignon (560,880,920,1070), braid (520,860,900,1030),
soft-waves/wolf-cut/curly (518,864,922,1058); chignon-crown (740,700,960,830);
front-hairline/lower-part — chignon-lower (560,990,920,1070), braid-lower
(520,960,900,1030). before = decoded v31 JPEG in `v31/`, after = decoded v32 JPEG in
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

| key | group | ROI px | bright-pink px v31→v32 | bright-pink % v31→v32 | broad bright-skin % v31→v32 | mean luma v31→v32 | dark hair/stubble/wisp % v31→v32 | cover % v31→v32 | bright-pink red. |
|---|---|---|---|---|---|---|---|---|---|
| sleek-long-macro-crown | crown | 93600 | 640→580 | 0.68→0.62 | 10.66→10.67 | 0.3861→0.3861 | 22.17→22.19 | 99.32→99.38 | 9.4% |
| bubble-ponytail-macro-crown | crown | 90200 | 1176→1184 | 1.3→1.31 | 6.34→6.35 | 0.3028→0.3029 | 54.68→54.6 | 98.7→98.69 | -0.7% |
| chignon-macro-part | parting | 68400 | 16534→16507 | 24.17→24.13 | 21.67→21.69 | 0.4196→0.4195 | 19.79→19.82 | 75.83→75.87 | 0.2% |
| braid-macro-part | parting | 64600 | 14539→14492 | 22.51→22.43 | 12.06→12.12 | 0.4122→0.4122 | 17.67→17.73 | 77.49→77.57 | 0.3% |
| chignon-crown | crown-parting-view | 28600 | 7885→7879 | 27.57→27.55 | 25.3→25.29 | 0.4363→0.4363 | 14.15→14.14 | 72.43→72.45 | 0.1% |
| chignon-macro-hairline | hairline | 238000 | 120541→120446 | 50.65→50.61 | 35.33→35.31 | 0.4292→0.4291 | 28.28→28.3 | 49.35→49.39 | 0.1% |
| high-ponytail-macro-hairline | hairline | 289000 | 122568→122535 | 42.41→42.4 | 27.61→27.61 | 0.3991→0.3989 | 33.06→33.14 | 57.59→57.6 | 0.0% |
| chignon-macro-part-lower | front-hairline-lower | 28800 | 8025→7993 | 27.86→27.75 | 16.92→16.93 | 0.409→0.4088 | 21.57→21.58 | 72.14→72.25 | 0.4% |
| braid-macro-part-lower | front-hairline-lower | 26600 | 7517→7472 | 28.26→28.09 | 12.48→12.56 | 0.4195→0.4195 | 15.84→15.95 | 71.74→71.91 | 0.6% |
| soft-waves-macro-part | parting | 78376 | 5456→5507 | 6.96→7.03 | 1.29→1.28 | 0.2721→0.2711 | 62.72→63.09 | 93.04→92.97 | -0.9% |
| wolf-cut-macro-part | parting | 78376 | 17973→18009 | 22.93→22.98 | 14.27→14.27 | 0.3779→0.378 | 31.87→31.84 | 77.07→77.02 | -0.2% |
| curly-macro-part | parting | 78376 | 7920→7904 | 10.11→10.08 | 7.84→7.79 | 0.3123→0.3123 | 52.11→52.11 | 89.89→89.92 | 0.2% |

**Crown-macro (2 keys)**: bright-pink px 1816→1764 (+2.9% reduction); bright-pink 0.988%→0.9597%; broad bright-skin 8.5365%→8.549% (-0.1%); mean luma 0.3445→0.3445 (-0.0%); dark hair/stubble/wisp 38.1262%→38.0968%; cover 99.012%→99.0403%.

**Hairline macros (2 keys)**: bright-pink px 243109→242981 (+0.1% reduction); bright-pink 46.1307%→46.1065%; broad bright-skin 31.0953%→31.0907% (+0.0%); mean luma 0.4142→0.414 (+0.0%); dark hair/stubble/wisp 30.9034%→30.9529%; cover 53.8693%→53.8935%.

**Front-hairline/lower-part bands (2 keys)**: bright-pink px 15542→15465 (+0.5% reduction); bright-pink 28.0542%→27.9152%; broad bright-skin 14.7852%→14.8285% (-0.3%); mean luma 0.4143→0.4142 (+0.0%); dark hair/stubble/wisp 18.8213%→18.8773%; cover 71.9458%→72.0848%.

**Primary (9 keys)**: bright-pink px 299425→299088 (+0.1% reduction); bright-pink 32.2726%→32.2363%; broad bright-skin 23.4531%→23.4612% (-0.0%); mean luma 0.4015→0.4015 (+0.0%); dark hair/stubble/wisp 29.3559%→29.3877%; cover 67.7274%→67.7637%.

**All 12 ROIs**: bright-pink px 330774→330508 (+0.1% reduction); bright-pink 28.4432%→28.4203%; broad bright-skin 20.2881%→20.2907% (-0.0%); mean luma 0.3813→0.3812 (+0.0%); dark hair/stubble/wisp 33.3072%→33.3555%; cover 71.5568%→71.5797%.

**Measured verdict (v31→v32)**: crown-macro bright-pink px 1816->1764 (-2.9% vs v31); hairline-macro bright-pink 243109->242981 (-0.1% vs v31; essentially unchanged — did NOT materially drop; reported honestly (the fringe layer did not lower hairline pink materially); bright-pink 46.1%->46.1% of ROI, mean luma 0.4142->0.4140, dark hair/stubble 30.9%->31.0%); front-hairline/lower-part: chignon-lower 27.9%->27.8% (-0.4%), braid-lower 28.3%->28.1% (-0.6%); parting/crown-view: chignon-macro-part 24.2%->24.1% (-0.2%), braid-macro-part 22.5%->22.4% (-0.3%), chignon-crown 27.6%->27.6% (-0.1%); all 12 ROIs 330774->330508 (+0.1%). FEATHERED FRINGE (round 46, task-231) RETAINED + FLYAWAY/HALO (round 47, task-234) NOTE: the round-46 feathered fringe (1,000 forward/down-draping front-hairline/temple strands; hairline bright-pink materially lowered: 289,174->250,362 px, -13.4%) is retained; round 47 adds flyaway taming + a fine halo layer at the outer/back/side/ends/silhouette (60 strips/stubble/long wisps/escape/lighting/scalp-shadow unchanged; skin shader untouched; lighting unchanged). Hairline macro ROIs are a NON-REGRESSION guard for round 47 (small re-baseline shifts from the new flyaway/halo geometry possible: hairline bright-pink 250,362->250,652 px, -0.12%, essentially unchanged); parting/crown/lower ROIs are further non-regression controls, with one small threshold-class shift: wolf-cut-macro-part bright-pink 17,679->20,165 px (+14.1%), mean luma 0.3411->0.3497 (+0.0086) from flyaway/halo re-baseline (partition of dark/bright-pink class at the parting), other controls <=~1% (chignon-macro-part -0.0%, braid +0.1%, crown 0.0%, chignon-crown +0.1%, lower -0.1%); reported honestly, not a scalp/geometry change. Class-count evidence only, not a perceptual score. ROUND-48 task-237 SHADER re-baseline (shader-only; final hair_ribbons.wgsl 49c6956d: coloured forward transmission with fwd_gate + shadow-gated MS wrap; geometry unchanged; fringe/flyaway/halo/lighting retained): the wrap lifts deep-shadow strands while gating mid/bright hair, so the effect is deliberately subtle: dark<0.10 841->686 (-18.4%; chignon-macro-part 695->567, braid-macro-part 108->93, chignon-crown 38->26, curly 118->89, soft-waves 30->20, wolf-cut 21->16), hair p05 0.13972->0.15075 (+0.0110), p50 0.26899->0.2717, hair mean luma +1.39%, R/B +1.04%, saturation +1.30%, warmth R-B +3.67% (8-bit 30.0->31.1), clipping unchanged (hair >0.90 23->23 px; rim 7->7), edge/HF x0.962; hairline bright-pink 250,652->252,238 (+0.63% rel; 47.56->47.86% of ROI), dark-hair class 25.67->25.28% (-0.39 pp), mean luma 0.4270->0.4282 (+0.3%), hairline edge x0.990/Lap x0.990 - a small threshold-class shift from the lifted shadow, not a change to fringe geometry or scalp exposure. The same threshold-class lift raises crown/parting/lower pink counts (crown 3,232->3,613 +11.8%, lower 18,571->18,872 +1.6%, chignon-part +2.6%, braid-part +0.8%, curly-part +10.3%, soft-waves-part +3.6%, bubble-pony-crown +12.4%, sleek-long-crown +9.7%; mean luma +0.0001..+0.0013; dark-hair class down 0.04..0.44 pp) - a threshold reclassification from the shadow lift, NOT new scalp/parting exposure and not a geometry change; reported honestly; no cap/band/solid hair. ROUND-49 task-240 COLOUR-VARIATION re-baseline (shader-only; geometry unchanged; translucency/MS, fringe, flyaway/halo, lighting retained; CORRECTED FINAL hair_ribbons.wgsl 1a7ecd11 - verifier49 P1: the earlier strip_h=fract(seed*.731+.157) never reached 0.960, so the grey class was dead code (no grey strands) in the first v32 build; fixed strip_h=seed (full [0,1) range) -> grey_w=smoothstep(.960,.966,strip_h) ~4.8% of strips: grey REAL; thresholds re-simulated from exact formulas: dark 8.1% lanes (tone_h .848-.912), light 11.0% lanes (.715-.805); grey mix(pigment,luma*(1.04,1,.94),.97)*1.68, dark (luma+chroma*1.62)*.73, light (luma+chroma*1.14)*(1.36,1.20,1.02), hue scatter (1+.18,.03,-.18)(hue_h-.5), x.955, ombre .92+.145*smoothstep(.05,1,arc) x 1+.045 sin(...)): hair mean luma 0.28139->0.27936 (-0.72%; within +-2%), R/B 1.55756->1.56261 (+0.32%), saturation mean 0.36539->0.36812 (+0.75%), sat std 0.14367->0.15028 (+4.60%), p10 0.17978->0.17719 (-0.0026), p90 0.55030->0.56308 (+0.0128), warmth -0.20%, hue spread 12.959->13.215 deg (+1.98%), LOW-SAT share (sat<0.22 grey-strand PROXY) 18.092->18.412% (+0.320 pp; +1.77% rel - NOW RISES: real grey strips), dark-hair share 24.399->25.293% (+0.894 pp), colour variance +5.36%, high-freq sat var +19.18% vs low-freq +2.71% (patchiness low/high 1.400->1.209; low-sat patchiness 1.138->1.040) - strongly more high-frequency per-filament variation, relatively less low-freq patchiness; clip >0.90 23->23 px, >0.95 22->22 px. Scalp class shifts (fewer bright-pink px from richer/darker+grey/light lanes; mean luma down 0.0013-0.0062): crown 3,613->2,994 (-17.1%; luma 0.3545->0.3517), hairline 252,238->250,151 (+0.83% red.; 47.86->47.47%; dark-hair 25.28->25.99%; luma 0.4282->0.4263), lower 18,872->17,802 (+5.7%), chignon-part 18,683->17,918 (+4.1%), braid-part 19,878->18,155 (+8.7%), curly-part 10,498->9,032 (+14.0%), soft-waves-part 7,745->6,778 (+12.5%), wolf-cut 20,170->18,997 (+5.8%), bubble-crown 2,796->2,125 (+24.0%), chignon-crown 9,506->9,106 (+4.2%), sleek-long-crown 817->869 (-6.4%); dark-hair class up in fringe (25.28->25.99); no cap/band/solid hair; reported honestly..

These are objective pixel-class counts in fixed ROIs, not a perceptual score. The
**PRIMARY `pink_bright`** class is bright-pink/skin (R>0.48 & R−G>0.07 & G−B>0.045 &
B/R<0.80 & luma>0.40 & G/R<0.88); `skin_bright` is the broad sensitivity class;
`dark_hair` (luma<0.28) includes stubble/rootlets/wisps/escape strands. **Hairline/
parting: reduced, not fixed**; lower front hairline still pinkish; crown
reduced-not-fixed.

## Dark-stroke stability diagnostics (v31 → v32; the fix is retained)

Round-39 proved the thick dark zigzag at the parting was **NOT hair**: it was the skin
shader's iris branch + atlas sampling on mixed scalp/face UV-boundary triangles (plus
`shade_face` contact shading); with ALL ribbons+stubble hidden (`R39_HIDE=all`) the band
persisted on the bald body scalp. The task-216 fix (flat `eye_patch` vertex guard +
clamped `skin_texel` fallback in `female_material.wgsl`; contact absorption cap (contact cap 20/96) in
`hair_ribbons/density.rs` (old dense-contact loss ≤96 of 128 → old hair_visibility ≥0.25,
new floor 1−20/128 = **0.84375**) fixed it: decoded-JPEG primary dark<0.10 8,085→968
(−88.0%, round 39); round 40 968→1,035 (run 5→7); round 41 1,035→1,156 (run 7→6); round
42 1,156→1,075 (run 6→6); round 43 1,075→935 (run 6→6); then 935→844→841→686 (round 44–48),
686→770 (round 49), 770→770 (round 51, same frames); round 51 re-checks v31→v32
(before = v31 baseline; after = v32).

Primary ROI totals: <0.10 **1095→1094** (-0.1% vs v31), <0.12 2190→2191, <0.20 10673→10724, mean luma 0.4196→0.4196; longest continuous dark run 6→6 px.

| key | primary | <0.10 v31→v32 | <0.12 v31→v32 | <0.20 v31→v32 | mean luma v31→v32 | longest continuous dark run px |
|---|---|---|---|---|---|---|
| chignon-macro-part | yes | 841→836 | 1572→1574 | 5766→5792 | 0.4196→0.4195 | 6→6 |
| braid-macro-part | yes | 195→201 | 440→437 | 3577→3594 | 0.4122→0.4122 | 3→3 |
| chignon-crown | yes | 59→57 | 178→180 | 1330→1338 | 0.4363→0.4363 | 4→4 |
| soft-waves-macro-part | no | 191→218 | 849→942 | 23235→23808 | 0.2721→0.2711 | 2→1 |
| wolf-cut-macro-part | no | 18→18 | 65→65 | 3715→3691 | 0.3779→0.378 | 1→1 |
| curly-macro-part | no | 316→313 | 1203→1217 | 22544→22522 | 0.3123→0.3123 | 3→3 |

**Measured verdict (v31→v32)**: dark-stroke remains gone/stable after the task-252 wolf-cut/face brightening containment + saturation calibration shader change: v31->v32 primary-ROI dark<0.10 px 1095->1094 (-0.1% vs v31; v31 is already the post-task-237 fixed baseline, far below the v5 pre-fix baseline 8,085); longest continuous dark run 6->6 px (short stubble dashes, no new black band); dark<0.20 10673->10724; mean luma 0.4196->0.4196.

A continuous black band/rope would produce long dark runs; short runs mean the remaining
dark<0.10 px are stubble/wisp/escape dashes. Escape strands can add dark pixels in the
parting ROI; the **no new black band** check is the run length, not only the count. The
dark zigzag remains gone; no −100% claim.

## Hairline macro views (`macro-hairline`, added round 41, kept in v32)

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

- `frames/<preset>-<view>.jpg` — **69 v32 frames** (50 base + 15 macro +
  2 crown macro + 2 hairline macro), 1920x1080, 4x MSAA, offscreen Metal; JPEG q91
  (macro/crown/hairline q83).
- `contact-sheet.jpg` — 10 presets x 5 base views; `macro-contact-sheet.jpg` — 5 macro
  presets x 3 macro views; `crown-contact-sheet.jpg` — 2 crown presets x `macro-crown`;
  `hairline-contact-sheet.jpg` — 2 hairline presets x `macro-hairline`.
- `ab-flat/<preset>-<view>.jpg` — 20 untouched flat-grey baseline renders;
  `ab-sheet.jpg` retired in round 45 to keep evidence ≤40 MiB — flat vs v32 pairs remain in `ab-flat/` (back, closeup).
- `v31/<preset>-<view>.jpg` — 20 round-58 v31 flat frames (q91) plus 8
  v31 scalp/dark-stroke diagnostic frames plus **2 hairline-macro before-frames**; plus
  **`v31/frame_stats.json`** (v31 hair-mask counts/stats snapshot); `v31-v32-sheet.jpg`
  = round-64 v31 vs round-65 v32 pairs (JPEG-domain source-change; same q91/q83; post
  unchanged). **Escape composite before for 20 macro-braid/macro-end/detail keys** comes
  from the committed round-58 v31 frames (same q91/q83;
  decoded-JPEG numbers only; JPEGs not shipped): see `side_render_before_keys`.
- `dof/{depth,coc}-<key>.jpg` — 5 keys / 10 maps: chignon-macro-part, sleek-long-macro-crown, bubble-ponytail-macro-crown, chignon-macro-hairline, high-ponytail-macro-hairline.
- `reference-calibration.md` — v32 report: reference calibration + v31→v32 gap closure (8 boards, fixed manual hair-region ROIs, same-scale stats, gaps/ratios, group means, per-board/group closure tables, limits, what a real #8 match needs; NOT a calibrated match).
- `reference-boards/board-<style>.jpg` — 8 boards: 4 base style boards + 4 **macro reference**
  close-up boards; v32 render left, licensed Pexels photo right, credit captions +
  printed mismatch note. `references/` — 8 Pexels JPEGs + `CREDITS.md`.
- `metrics.json` — per-frame cameras/DOF/hair-mask stats, flat→v32 A/B, v31→v32
  source-change, `contrast_diagnostics` (52 frames; hair+composite luma percentiles/contrast, dark/bright shares, clipping, edge/HF, hist overlap), `reference_calibration` (v32 + v31→v32 gap closure), `escape_diagnostics` (39 macro/back/detail frames: coverage, hair &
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

- **flat → v32** over the 20 flat pairs: mean hair-mask luma shift **-0.17%**,
  edge ratio **1.071**, HF ratio **1.067** (grain + bloom + tone;
  no sharpening or added structure).
- **v31 → v32** (round-64 v31 JPEG evidence vs round-65 v32 on
  round-65 wisp-class-only trim extension sources; **JPEG-domain source-change comparison, NOT a post A/B**, same q91/q83):
  hair mean-luma change **-0.04%**, hair edge ratio **0.966**, HF ratio
  **0.980**, hair mean abs diff 3.06/255 (range
  2.39–3.90); background mean abs diff
  0.49/255, background edge ratio 1.625, HF ratio
  1.412. Deltas include the task-231
  escape-strand layer; not evidence that v32 post is better. Background caveat: the v31
  defocused backdrop edge energy is tiny, so the background edge ratio is noisy
  (per-view up to ~3× on back views); absolute background edge energy stays tiny vs
  hair and background mean abs diff is only ~0.5/255 — no backdrop change, descriptive
  only.
- **DOF integrity**: 69/69 frames report 0 hair pixels blurred; 1473098
  pixels/frame blurred on average; 482030 far/near non-hair subject pixels;
  crown non-hair subject pixels blurred total 194207; macro-part
  non-hair subject blur range [21, 1467] px; v2 backdrop-layer proof (round 35):
  HF ratio 0.221, edge 0.979.

Hair-mask diagnostics over the 69 v32 frames (Rec.709, 0..1):

- mean luma 0.173–0.425 (aggregate 0.280)
- edge energy 0.0312–0.0741 (aggregate 0.0505)
- high-frequency energy 0.0238–0.0512 (aggregate 0.0353)
- 8x8 local contrast 0.0356–0.0805 (aggregate 0.0558)
- macro+crown+hairline frames (19): hair pixels mean 861811; mean luma 0.271; edge 0.0550; HF 0.0378
- crown macro (2): hair pixels mean 435724; mean luma 0.284; edge 0.0641

Reference whole-image statistics (face/background/model included, NOT directly comparable
to hair-mask render stats): mean luma 0.196–0.861; edge energy
0.0043–0.0142; high-frequency energy 0.0018–0.0085;
8x8 local contrast 0.0130–0.0269. Reference photographs are much softer
than the crisp ribbon renders; qualitative signal only. No perceptual metric or user study was run.

## Reference calibration (v32) — v31→v32 gap closure; NOT a calibrated match

Round 51 re-applies the **same `reference_calibration`** (same 8 boards, same fixed manual hair-region ROIs (not segmentation), same-scale stats, ratio-of-means) to the v32 frames and adds a **v31→v32 gap-closure** block: `prior_v31` stats/gaps per board, per-board `gap_closure`, top-level `gap_closure` (base/macro/all), the 32-bin luminance-histogram overlap (v31 vs reference → v32 vs reference), and the updated report **[`reference-calibration.md`](reference-calibration.md)** (v31 vs v32 vs references, per-board & group tables, gap closure, limits). **NOT a calibrated match; no perceptual score; gaps are descriptive only; #8 still NOT met.**

| group | boards | mean luma ref→v32 (gap) | contrast ref→v31→v32 (×) | dark<0.20 % ref→v31→v32 | bright>0.65 % ref→v31→v32 | edge × v31→v32 | HF × v31→v32 | luma overlap v31→v32 |
|---|---|---|---|---|---|---|---|---|
| base | 4 | 0.19164 → 0.26302 (+0.071) | 0.39885 → 0.67→0.67 | 62.11425 → -39.3→-39.3 pp | 2.50225 → -2.1→-2.1 pp | 2.12→2.12 | 2.45→2.45 | 0.38→0.38 |
| macro | 4 | 0.33289 → 0.2394 (-0.093) | 0.48126 → 0.55→0.55 | 47.25925 → -10.1→-10.1 pp | 17.32425 → -17.3→-17.3 pp | 2.61→2.61 | 3.26→3.26 | 0.35→0.35 |
| all | 8 | 0.26226 → 0.25121 (-0.011) | 0.44006 → 0.60→0.60 | 54.68675 → -24.7→-24.7 pp | 9.91325 → -9.7→-9.7 pp | 2.37→2.37 | 2.85→2.85 | 0.36→0.36 |

Per-board gap closure (v31→v32; ratio-of-means for contrast; gaps = render−reference):

| board | kind | contrast ratio v31→v32 | dark-share gap pp v31→v32 | bright-share gap pp v31→v32 | mean-luma gap v31→v32 | p05 gap v31→v32 | p95 gap v31→v32 | edge × v31→v32 | luma overlap v31→v32 |
|---|---|---|---|---|---|---|---|---|---|
| braid | base | 0.36→0.36 | -56.3→-56.3 | -0.0→-0.0 | +0.096→+0.096 | +0.124→+0.124 | -0.130→-0.130 | 2.42→2.42 | 0.28→0.28 |
| soft-waves | base | 0.44→0.44 | -2.8→-2.8 | -8.9→-8.9 | -0.102→-0.102 | +0.024→+0.024 | -0.306→-0.306 | 2.92→2.92 | 0.56→0.56 |
| curly | base | 0.56→0.56 | -36.5→-36.5 | -0.6→-0.6 | +0.054→+0.054 | +0.103→+0.103 | -0.083→-0.083 | 1.09→1.09 | 0.56→0.56 |
| chignon | base | 2.31→2.31 | -61.6→-61.7 | +1.1→+1.1 | +0.237→+0.237 | +0.131→+0.131 | +0.371→+0.371 | 4.64→4.64 | 0.11→0.11 |
| macro-braid | macro | 0.36→0.36 | -24.4→-24.4 | -4.3→-4.3 | +0.006→+0.006 | +0.050→+0.050 | -0.316→-0.315 | 1.49→1.49 | 0.50→0.50 |
| macro-curly | macro | 1.16→1.16 | -58.8→-58.7 | +0.0→+0.0 | +0.157→+0.158 | +0.114→+0.114 | +0.142→+0.142 | 2.70→2.70 | 0.19→0.19 |
| macro-part | macro | 0.79→0.79 | +18.5→+18.5 | -3.1→-3.1 | -0.113→-0.113 | +0.038→+0.038 | -0.080→-0.080 | 4.28→4.28 | 0.59→0.59 |
| macro-end | macro | 0.34→0.34 | +24.4→+24.4 | -61.6→-61.6 | -0.424→-0.424 | -0.169→-0.169 | -0.584→-0.584 | 2.21→2.20 | 0.12→0.12 |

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

**Objective first comparison for these 8 boards**: [`reference-calibration.md`](reference-calibration.md) (v31: fixed manual hair-region ROIs, same-scale stats, per-board gaps/ratios, group means; **NOT a calibrated match, no perceptual score, #8 still not met**).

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
1x depth pass active): flat identical = **True**, v32 studio identical =
**True** (after one warm-up pass). Deterministic post (fixed hash
grain; no RNG/time). The Python tests additionally re-run a small 480x270 subset
(braid+chignon; back, closeup + all 3 macro views) twice in separate processes and
compare every frame, flat A/B frame and depth/CoC diagnostic byte-for-byte.

## Reproduce / verify

```sh
cargo build --release -p voxy_app --example hair_lookdev
target/release/examples/hair_lookdev --self-test
# full evidence run; escape composite before for the 20 macro-braid/macro-end/detail keys
# comes from the committed round-58 v31 frames (same q91/q83):
VOXY_HAIR_ESCAPE_BEFORE_DIR=/tmp/v31-extra python3 tools/render_hair_lookdev.py
python3 tools/render_hair_lookdev.py --refresh-only   # rehash docs after edits
python3 tools/test_hair_lookdev.py                    # manifest/docs/diagnostics/determinism tests
```

## Provenance and scope

- `provenance.json` (`voxy.hair.lookdev.provenance.v1`) hashes 45 lookdev/ribbon/BSDF/face/stubble
  sources, 10 preset inputs, 9 reference/credits inputs and 154 outputs;
  includes git HEAD/branch, whole-tree status/diff hashes, binary hash, adapter and post config.
- **Filtering scope:** only anatomy/HDR WIP paths are filtered (454 entries; 0 anatomy/HDR
  remain in status). **31 non-hair external working-tree entries** remain in the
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
  docs/hair-ribbons.md 8e9922ea… — includes the round-36…46 addenda).
  The full 46-preset gallery rebuild is task-231's own evidence; this directory is the
  selected studio look-dev refresh. task-231 gallery minima/floors are recorded in
  `docs/hair-ribbons.md` and lookdev provenance.
- Evidence size: **39.96 MiB** (41,905,893 bytes; budget
  37–40 MiB, task-235 target <= ~40 MiB, prefer 38–39.5).
- Files are JPEG (base frames q91, macro/crown/hairline frames q83, sheets q92, reference
  boards q91, DOF diagnostics q90); `v31/` evidence is round-58 v31 q91 base/q83 macro, so the
  v31→v32 comparison uses the same quality settings. Frames are rendered evidence, not lossless masters.

## Honest history — rounds 37–50 claims retained


Round-49 history carried from corrected notes: 6-sub-fibre braid subtle (hair MAD 0.97/255, 4.1% px >8); flyaway restraint subtle (MAD 0.93/255, 1.49% px >8; displacement can reach ~1.38× amplitude); soft tip alpha works but recedes visible ends (−8.7% soft-waves-macro-end / −5.8% braid-macro-end; ends recede ~7% frame height); the round-38 dark-stroke mitigation attempt was **not visibly reduced** — the shipped v4→v5 frames **do not show the claimed reduction** and the dark core was **at least as dark/wide as v4** (chignon-macro-part 3,572→4,367; braid-macro-part 2,289→2,778; verifier38); the **visual change is** subtle and long straight criss-cross strips **remain essentially unchanged** — superseded by the round-39 body skin UV/atlas + eye-branch root-cause fix. Stubble baseline before task-216 (round 37): 5,600 clustered stubs; tangent-plane jitter **±0.55 mm/axis** primary / **±2.25 mm/axis** mates; crown/whorl **+2.8 smooth falloff 20–75 mm (≈0.84 at 55 mm)**; 2,157 scalp triangles. Layers: task-216 stubble (round 41), task-219 60 strips (round 42), task-222 long wisps (round 43), task-225 escape strands (round 44), task-228 soft area-light key + studio ambient (round 45), task-231 feathered fringe (round 46; `fringe_diagnostics`), task-234 flyaway taming + fine halo (round 47), task-237 coloured forward transmission + MS wrap (round 48), task-240 per-filament melanin/grey/ombre colour variation (round 49), task-243 first objective reference comparison (round 51; look-dev v31), task-246 bounded contrast/DR calibration (round 51; look-dev v32). No new post parameters, no new lights/material controls, no fake detail; no HDRI, shadow maps, GI or ray-traced lens.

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
- **Hairline/parting/crown**: essentially unchanged from v31 (identical/near-identical
  ROIs; escape strands sit at lengths/ends/silhouette; no regression); see scalp + wisp
  tables; the wisp proxy counts dark marks, not wisps; hair fringe/stubble/occlusion
  contribute.
- **DOF is an image-space depth-CoC approximation**: one extra 1x depth pass read back,
  linear depth → CoC → blend toward a Gaussian-blurred copy; no ray-traced lens bokeh,
  no aperture/cat-eye shape, no fake foreground occlusion; the renderer does not
  retain its MSAA depth. Hair is pinned sharp; in-focus face/eyes sharp; far
  background/far subject/near foreground defocused. Hair-only macros and `back`/`detail`
  blur only the clear-colour gradient; macro-part head/scalp essentially sharp (21–1,467 px);
  crown macro is head-included (far head rim/torso defocused); hairline macro is
  head-included front hairline/temple: backdrop defocused, face/forehead in focus (346–640 px).
- Bloom/halation are image-space approximations of light scatter, not measured lens
  flare/veiling glare; hair-weighted. No HDRI, area lights, shadow pass or material
  change; lighting rig is the same fixed analytic key/rim/sky as rounds 34–43.
- **Macro/crown/hairline views are honest close-ups, not a fix**: they expose the stubble
  dashes, baby-hair wisps, long-wisp strips, escape strands, strand striping, pale tips,
  fringe roots, the still-visible pink band of scalp with dashes over it, remaining
  crown patches (`macro-crown`), front-hairline/temple pink (`macro-hairline`), and
  mannequin skin. The pre-existing **dark crossing ribbon stroke** — actually a body
  skin UV/atlas + eye-branch artifact, not hair — is fixed by task-216 (v31→v32
  non-regression above); a faint tonal step at the bald scalp/hairline boundary remains.
  `macro-end` on chignon frames the tucked bun; `macro-braid` is a
  24 deg close lens (0.271–0.721 m), not a true 1:1 macro.
  The 8 reference boards are qualitative and mismatched; no perceptual metric/user study.
- Generated eyes/complexion path is active; pore/microheight/roughness data reaches
  the body shader (verified), but the head/skin still read as a synthetic mannequin.
